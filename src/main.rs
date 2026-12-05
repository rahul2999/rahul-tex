mod article;
mod bibliography;
mod color;
mod fonts;
mod graphics;
mod hyphenation;
mod icons;
mod input;
mod layout;
mod parser;
mod pdf;
mod structure;
mod widths;

use std::env;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str =
    "Usage: rahul-tex build [--project-root <directory>] <document.tex|document.rv>\nWrites a PDF beside the source file.\nUse --licenses for bundled asset notices.";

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

fn build(path: &Path, root: Option<&Path>) -> Result<PathBuf, String> {
    let ext = path.extension().and_then(OsStr::to_str).unwrap_or("");
    if !["tex", "rv"]
        .iter()
        .any(|item| ext.eq_ignore_ascii_case(item))
    {
        return Err(format!("{}: expected a .tex or .rv source", path.display()));
    }
    let source = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut input =
        input::Input::new(path, source, root).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut article = parser::parse(&mut input).map_err(|error| input.diagnostic(error))?;
    let output = path.with_extension("pdf");
    if let (Ok(input), Ok(existing)) = (path.canonicalize(), output.canonicalize()) {
        if input == existing {
            return Err(format!(
                "{}: source and output refer to the same file",
                output.display()
            ));
        }
    }
    let pages = layout::contents::typeset(&mut article)
        .map_err(|msg| format!("{}: {msg}", path.display()))?;
    save_pdf(&output, &pdf::encode(&pages, &article))
        .map_err(|e| format!("{}: {e}", output.display()))?;
    Ok(output)
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "--help" || arg == "-h" => println!("{USAGE}"),
        [arg] if arg == "--licenses" => print!(
            "{}\n{}\n{}\n{}\nUS English hyphenation patterns:\n{}\n{}",
            include_str!("../assets/latin-modern/NOTICE.md"),
            include_str!("../assets/latin-modern/GUST-FONT-LICENSE.TXT"),
            include_str!("../assets/icons/NOTICE.md"),
            include_str!("../assets/icons/LICENSE.txt"),
            hyphenation::notice(),
            concat!(
                include_str!("../assets/compression-licenses.txt"),
                "\n",
                include_str!("../assets/png-licenses.txt"),
                "\nJPEG decoder (MIT license)\n",
                include_str!("../vendor/jpeg-decoder/LICENSE-MIT"),
                "\n",
                include_str!("../assets/vector-licenses.txt")
            )
        ),
        [arg] if arg == "--version" => println!("rahul-tex {}", env!("CARGO_PKG_VERSION")),
        [cmd, args @ ..] if cmd == "build" => {
            let (path, root) = match args {
                [path] => (path, None),
                [flag, root, path] if flag == "--project-root" => (path, Some(Path::new(root))),
                [path, flag, root] if flag == "--project-root" => (path, Some(Path::new(root))),
                _ => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            };
            match build(Path::new(path), root) {
                Ok(out) => println!("{}", out.display()),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
