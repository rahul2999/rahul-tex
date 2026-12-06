mod article;
mod bibliography;
mod color;
mod diagnostic;
mod fonts;
mod graphics;
mod hyphenation;
mod icons;
mod input;
mod layout;
mod package_cache;
mod package_downloads;
#[cfg(test)]
#[path = "../tests/support/package_icons.rs"]
mod package_icon_tests;
mod package_styles;
mod parser;
mod pdf;
mod registries;
mod structure;
mod version;
mod widths;

use diagnostic::Diagnostic;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str =
    "Usage: rahul-tex <build|check> [--json] [--project-root <directory>] [--registry <https-url>]... <document.tex|document.rv>\nBuild writes a PDF beside the source. Check validates without writing a PDF.\nRepeat --registry to set the lookup order, or set RAHUL_TEX_REGISTRIES to comma-separated HTTPS registry URLs.\nUse --licenses for bundled asset notices.";

fn save_pdf(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // A sibling temporary file keeps the final rename on the same filesystem.
    for sequence in 0..1000 {
        let temp = path.with_extension(format!("{}.{}.pdf.tmp", std::process::id(), sequence));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        let write = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        let result = write.and_then(|()| fs::rename(&temp, path));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        return result;
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a temporary output file",
    ))
}

const ENTRY_LIMIT: usize = 16 * 1024 * 1024;

fn read_entry(path: &Path) -> io::Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    let too_large = || io::Error::new(io::ErrorKind::InvalidData, "main document exceeds 16 MiB");
    let size = file.metadata()?.len();
    if size > ENTRY_LIMIT as u64 {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(ENTRY_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > ENTRY_LIMIT {
        return Err(too_large());
    }
    Ok(bytes)
}

fn compile(
    options: &Options,
    write_pdf: bool,
    inputs: &mut Vec<PathBuf>,
    downloads: &mut package_downloads::Downloads,
) -> Result<Option<PathBuf>, Diagnostic> {
    let path = options.source;
    let ext = path.extension().and_then(OsStr::to_str).unwrap_or("");
    if !["tex", "rv"]
        .iter()
        .any(|item| ext.eq_ignore_ascii_case(item))
    {
        return Err(Diagnostic::file(
            "input",
            path,
            "expected a .tex or .rv source",
        ));
    }
    let (source_dir, root) =
        input::project_dirs(path, options.root).map_err(|e| Diagnostic::file("input", path, e))?;
    version::check_project(&source_dir, options.root.map(|_| root.as_path()), inputs)?;
    let source = read_entry(path).map_err(|e| Diagnostic::file("input", path, e))?;
    let mut previous = std::collections::BTreeMap::new();
    let mut pass = 0;
    let mut input = input::Input::new(path, source, source_dir, root)
        .map_err(|e| Diagnostic::file("input", path, e))?;
    let mut images = graphics::Images::default();
    let (article, pages) = loop {
        pass += 1;
        let parsed = parser::parse(&mut input, previous, downloads, images);
        if options.json {
            inputs.extend(input.source_files().map(Path::to_owned));
            inputs.sort_unstable();
            inputs.dedup();
        }
        let mut article = parsed.map_err(|error| input.diagnostic(error))?;
        let pages = layout::contents::typeset(&mut article)
            .map_err(|msg| Diagnostic::file("layout", path, msg))?;
        let refs = &article.page_refs;
        let mut next = std::collections::BTreeMap::new();
        for (key, &at) in &refs.uses {
            let page = match refs.anchors.get(key) {
                Some(&id) if !article.directory[id].page.is_empty() => {
                    article.directory[id].page.clone()
                }
                None if !refs.previous.contains_key(key) => String::new(),
                _ => {
                    return Err(input.diagnostic(input::Error::new(
                        at,
                        format!("unresolved page reference {key}"),
                    )))
                }
            };
            next.insert(key.clone(), page);
        }
        if next == refs.previous {
            break (article, pages);
        }
        if pass >= 8 {
            return Err(Diagnostic::file(
                "layout",
                path,
                "page references did not converge",
            ));
        }
        previous = next;
        images = article.images;
        input.rewind();
    };
    if !write_pdf {
        return Ok(None);
    }
    let output = path.with_extension("pdf");
    if let (Ok(source), Ok(existing)) = (path.canonicalize(), output.canonicalize()) {
        if source == existing {
            return Err(Diagnostic::file(
                "output",
                &output,
                "source and output refer to the same file",
            ));
        }
    }
    let bytes =
        pdf::encode(&pages, &article).map_err(|e| Diagnostic::file("output", &output, e))?;
    save_pdf(&output, &bytes).map_err(|e| Diagnostic::file("output", &output, e))?;
    Ok(Some(output))
}

struct Options<'a> {
    source: &'a Path,
    root: Option<&'a Path>,
    json: bool,
    registries: Vec<&'a OsStr>,
}

impl<'a> Options<'a> {
    fn parse(args: &'a [OsString]) -> Option<Self> {
        let mut args = args.iter();
        let mut root = None;
        let mut source = None;
        let mut json = false;
        let mut positional = false;
        let mut registries = Vec::new();
        while let Some(arg) = args.next() {
            if !positional && arg == "--" {
                positional = true;
            } else if !positional && arg == "--json" && !json {
                json = true;
            } else if !positional && arg == "--registry" {
                registries.push(args.next()?.as_os_str());
            } else if !positional && arg == "--project-root" && root.is_none() {
                root = Some(Path::new(args.next()?));
            } else {
                if source.is_some() || (!positional && arg.to_string_lossy().starts_with('-')) {
                    return None;
                }
                source = Some(Path::new(arg));
            }
        }
        Some(Self {
            source: source?,
            root,
            json,
            registries,
        })
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "--help" || arg == "-h" => println!("{USAGE}"),
        [arg] if arg == "--licenses" => print!(
            "{}\n{}\nUS English hyphenation patterns:\n{}\n{}",
            include_str!("../assets/latin-modern/NOTICE.md"),
            include_str!("../assets/latin-modern/GUST-FONT-LICENSE.TXT"),
            hyphenation::notice(),
            concat!(
                include_str!("../assets/compression-licenses.txt"),
                "\n",
                include_str!("../assets/png-licenses.txt"),
                "\nJPEG decoder (MIT license)\n",
                include_str!("../assets/jpeg-decoder-license.txt"),
                "\n",
                include_str!("../assets/vector-licenses.txt"),
                "\n",
                include_str!("../assets/font-library-licenses.txt"),
                "\n",
                include_str!("../assets/package-loader-licenses.txt")
            )
        ),
        [arg] if arg == "--version" => println!("rahul-tex {}", env!("CARGO_PKG_VERSION")),
        [cmd, args @ ..] if cmd == "build" || cmd == "check" => {
            let Some(options) = Options::parse(args) else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            let mut inputs = Vec::new();
            let mut downloads = package_downloads::Downloads::default();
            let result = registries::Registries::configured(
                &options.registries,
                env::var_os("RAHUL_TEX_REGISTRIES").as_deref(),
            )
            .map_err(|e| Diagnostic::file("configuration", options.source, e))
            .and_then(|mut registries| {
                if let Some(dir) = env::var_os("RAHUL_TEX_SESSION_CACHE") {
                    registries.set_cache_directory(Path::new(&dir));
                }
                downloads.styles.registries = registries;
                compile(&options, cmd == "build", &mut inputs, &mut downloads)
            });
            if let Some(message) = downloads.warning {
                eprintln!("warning: {message}");
            }
            if options.json {
                println!("{}", diagnostic::json_result(&result, &inputs));
            } else {
                match &result {
                    Ok(Some(pdf)) => println!("{}", pdf.display()),
                    Ok(None) => (),
                    Err(error) => eprintln!("{error}"),
                }
            }
            if result.is_err() {
                return ExitCode::FAILURE;
            }
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
