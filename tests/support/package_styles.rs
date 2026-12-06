use super::*;
use crate::{compile, diagnostic::Diagnostic, package_downloads::Downloads, Options};
use std::{cell::Cell, fs, path::Path};

const FIXTURE: &[u8] = include_bytes!("../fixtures/package-style.tar.xz");
thread_local! { static CALLS: Cell<usize> = const { Cell::new(0) }; }

fn sample(archive: Archive, budget: usize, _: &Registries) -> Result<Files, String> {
    CALLS.set(CALLS.get() + 1);
    match archive.name {
        "tools" => unpack(FIXTURE, budget),
        "jknapltx" => Ok(Files::from([(
            "tex/latex/jknapltx/sgmlcmpt.sty".into(),
            br"\NeedsTeXFormat{LaTeX2e}[1994/06/01]\newcommand{\symbolword}{Words}".to_vec(),
        )])),
        _ => Err("test mirror unavailable".into()),
    }
}

fn run(
    path: &Path,
    build: bool,
    fetch: fn(Archive, usize, &Registries) -> Result<Files, String>,
) -> Result<(), Diagnostic> {
    let mut downloads = Downloads::default();
    downloads.styles.fetch = fetch;
    let mut inputs = Vec::new();
    let result = compile(
        &Options {
            source: path,
            root: None,
            json: true,
            registries: vec![],
        },
        build,
        &mut inputs,
        &mut downloads,
    );
    assert!(inputs.iter().all(|p| p.is_file()));
    result.map(|_| ())
}

fn fixture_archive() -> Archive {
    Archive { name: "example", revision: 42, size: FIXTURE.len(), checksum:
        "17918b3e3dd97c35401658b69685bfa46668c396a55c35554e648e184503898d1e25e9fd92e1abdd454a1a5ff9fa6ec4a6330ee69f3d2e6d5a99e2d1eaa1f246" }
}

#[test]
fn index_resolves_style_to_its_owning_archive_and_exact_path() {
    let index = &registry().styles;
    assert_eq!(index["xspace"].archive.name, "tools");
    assert_eq!(index["xspace"].path, "tex/latex/tools/xspace.sty");
    assert_eq!(index["leftidx"].archive.name, "leftidx");
    for (name, style) in index {
        assert!(valid_component(name) && valid_component(style.archive.name));
        assert!(style.path.split('/').all(valid_component));
        assert_eq!(style.archive.checksum.len(), 128);
        assert!(style.archive.size > 0 && style.archive.revision > 0);
    }
}

#[test]
fn archive_integrity_limits_and_member_selection() {
    let archive = fixture_archive();
    assert!(archive.verify(FIXTURE));
    assert!(!archive.verify(&FIXTURE[1..]));
    let mut bad = FIXTURE.to_vec();
    bad[20] ^= 1;
    assert!(!archive.verify(&bad));
    assert!(unpack(&bad, SOURCE_LIMIT).is_err());
    assert!(unpack(FIXTURE, 8).is_err());
    let files = unpack(FIXTURE, SOURCE_LIMIT).unwrap();
    assert_eq!(files.len(), 3);
    assert!(files.contains_key("tex/latex/tools/words.def"));
}

#[test]
fn build_and_check_download_recursive_packages_options_and_inputs_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut reference = None;
    for ext in ["tex", "rv"] {
        let path = dir.path().join(format!("sample.{ext}"));
        fs::write(
            &path,
            r"\documentclass{article}\usepackage[brief]{xspace}
\usepackage{afterpage,sgmlcmpt,xspace}\begin{document}
\messageword{} \closing{}. Page \pageref{done}.\newpage\section{End}\label{done}\end{document}",
        )
        .unwrap();
        for build in [false, true] {
            CALLS.set(0);
            run(&path, build, sample).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(
                CALLS.get(),
                2,
                "one fetch per archive across repeated layout passes"
            );
        }
        let pdf = fs::read(path.with_extension("pdf")).unwrap();
        // Compare full PDF bytes to independently written local text.
        let plain = dir.path().join("expected.tex");
        fs::write(
            &plain,
            r"\documentclass{article}\begin{document}
\textbf{Brief Words} After. Page \pageref{done}.\newpage\section{End}\label{done}\end{document}",
        )
        .unwrap();
        run(&plain, true, sample).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(pdf, fs::read(plain.with_extension("pdf")).unwrap());
        if let Some(prev) = reference {
            assert_eq!(pdf, prev);
        }
        reference = Some(pdf);
    }
}

#[test]
fn local_and_native_packages_take_precedence_and_missing_styles_preserve_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.tex");
    let local = dir.path().join("xspace.sty");
    fs::write(&local, r"\newcommand{\message}{Local}").unwrap();
    fs::write(&path, r"\documentclass{article}\usepackage{xspace,graphicx}\begin{document}\message\end{document}").unwrap();
    let no_network = |_, _, _: &Registries| panic!("unexpected network call");
    run(&path, true, no_network).unwrap_or_else(|e| panic!("{e}"));
    let pdf = fs::read(path.with_extension("pdf")).unwrap();
    fs::remove_file(local).unwrap();
    for (name, expected) in [
        ("xspace", "test mirror unavailable"),
        ("private/missing", "private/missing.sty"),
        ("../outside", "project-relative"),
    ] {
        fs::write(&path, format!("\\documentclass{{article}}\n\\usepackage{{{name}}}\n\\begin{{document}}OK\\end{{document}}")).unwrap();
        let err = run(&path, true, |_, _, _| Err("test mirror unavailable".into())).unwrap_err();
        assert!(err.message.contains(expected), "{}", err.message);
        assert_eq!(err.location, Some((2, 1)));
        assert_eq!(fs::read(path.with_extension("pdf")).unwrap(), pdf);
    }
}

#[test]
fn downloaded_errors_link_the_request_to_the_offending_package_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.rv");
    fs::write(
        &path,
        "\\documentclass{article}\n\\usepackage{xspace}\n\\begin{document}End\\end{document}",
    )
    .unwrap();
    fs::write(dir.path().join("private.tex"), "project text").unwrap();
    for body in [
        r"\unknowncommand",
        r"\NeedsTeXFormat{LaTeX2e}[2099-01-01]",
        r"\NeedsTeXFormat{LaTeX2e}[invalid]",
        r"\input{../private}",
        r"\input{private}",
        r"\input{xspace.sty}",
    ] {
        let mut styles = Styles::default();
        styles.archives.insert(
            "tools",
            Files::from([(
                "tex/latex/tools/xspace.sty".into(),
                format!("% header\n{body}").into_bytes(),
            )]),
        );
        let mut downloads = Downloads::default();
        downloads.styles = styles;
        let err = compile(
            &Options {
                source: &path,
                root: None,
                json: true,
                registries: vec![],
            },
            false,
            &mut vec![],
            &mut downloads,
        )
        .unwrap_err();
        assert_eq!(err.path, path);
        assert_eq!(err.location, Some((2, 1)));
        assert!(
            err.message.contains("tools/tex/latex/tools/xspace.sty:2:1"),
            "{}",
            err.message
        );
    }
}

#[test]
fn custom_registries_verify_each_archive_and_stop_at_first_valid_copy() {
    use std::ffi::OsStr;
    let registries = Registries::configured(
        &[
            OsStr::new("https://first.test/ctan/"),
            OsStr::new("https://second.test/final/archive/"),
            OsStr::new("https://third.test"),
            OsStr::new("https://unused.test"),
        ],
        None,
    )
    .unwrap();
    let mut attempted = Vec::new();
    let archive = fixture_archive();
    let files = archive
        .fetch_with(SOURCE_LIMIT, &registries, |url, size| {
            assert_eq!(size, FIXTURE.len());
            attempted.push(url.to_owned());
            match attempted.len() {
                1 => Err("HTTP 404".into()),
                2 => Ok(vec![0; size]),
                3 => Ok(FIXTURE.to_vec()),
                _ => panic!("unexpected request"),
            }
        })
        .unwrap();
    assert!(files.contains_key("tex/latex/tools/words.def"));
    let path = "/systems/texlive/tlnet/archive/example.r42.tar.xz";
    assert_eq!(
        attempted,
        [
            format!("https://first.test/ctan{path}"),
            "https://second.test/final/archive/example.tar.xz".into(),
            format!("https://third.test{path}"),
        ]
    );
    let mut misses = 0;
    let err = archive
        .fetch_with(SOURCE_LIMIT, &registries, |_, _| {
            misses += 1;
            Ok(FIXTURE[1..].to_vec())
        })
        .unwrap_err();
    assert_eq!(misses, 4, "custom registries replace every default host");
    assert!(err.contains("size or SHA-512 mismatch"));
}

#[test]
fn defaults_use_retained_snapshot_when_ctan_moves_on() {
    let registries = Registries::default();
    let mut attempts = Vec::new();
    fixture_archive()
        .fetch_with(SOURCE_LIMIT, &registries, |url, _| {
            attempts.push(url.to_owned());
            if url.ends_with("/archive/example.r42.tar.xz") {
                Err("HTTP 404".into())
            } else {
                Ok(FIXTURE.to_vec())
            }
        })
        .unwrap();
    let mut expected: Vec<_> = registries
        .ctan_roots()
        .map(|root| format!("{root}/systems/texlive/tlnet/archive/example.r42.tar.xz"))
        .collect();
    expected.push(format!(
        "{}/archive/example.tar.xz",
        registry().snapshots[0]
    ));
    assert_eq!(attempts, expected);
}

#[test]
fn checks_and_builds_can_reuse_a_verified_archive_without_retrying_mirrors() {
    let temp = tempfile::tempdir().unwrap();
    let archive = fixture_archive();
    let settings = || {
        let mut settings = Registries::default();
        settings.set_cache_directory(temp.path());
        settings
    };
    let first = archive
        .fetch_with(SOURCE_LIMIT, &settings(), |url, _| {
            if url.ends_with("/example.tar.xz") {
                Ok(FIXTURE.to_vec())
            } else {
                Err("HTTP 404".into())
            }
        })
        .unwrap();
    let warm = archive
        .fetch_with(SOURCE_LIMIT, &settings(), |_, _| panic!("repeat download"))
        .unwrap();
    assert_eq!(warm, first);
    assert!(archive
        .fetch_with(1, &settings(), |_, _| panic!("repeat download"))
        .is_err());
    let mut skipped = Registries::default();
    skipped.set_cache_directory(&temp.path().join("missing-parent"));
    assert_eq!(
        archive
            .fetch_with(SOURCE_LIMIT, &skipped, |_, _| Ok(FIXTURE.to_vec()))
            .unwrap(),
        first
    );
}
