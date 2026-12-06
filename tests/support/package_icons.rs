//! Exercise the compiler with in-memory package responses and real PDF output.
use super::{compile, Options};
use crate::package_downloads::{Downloads, FetchError, Package, Resource};
use crate::registries::Registries;
use std::{cell::Cell, fs, path::Path};

#[path = "../layout/pdf.rs"]
mod pdf;

const MAPPING: &str = r#"\__fontawesome_def_icon:nnnnn{\faEnvelope}{envelope}{free0}{1}{"0061}
\__fontawesome_def_icon:nnnnn{\faGlobe}{globe}{free0}{2}{"0066}
\__fontawesome_def_icon:nnnnn{\faPhone}{phone}{free0}{3}{"0069}
\__fontawesome_def_icon:nnnnn{\faLinkedinIn}{linkedin-in}{brands0}{0}{"0061}
\__fontawesome_def_icon:nnnnn{\faField}{field}{free0}{4}{"0066}
\__fontawesome_def_icon:nnnnn{}{field-alt}{free0}{5}{"0069}"#;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn online(resource: &Resource, _: &Package, _: &Registries) -> Result<Vec<u8>, FetchError> {
    CALLS.set(CALLS.get() + 1);
    if resource.path.ends_with(".def") {
        Ok(MAPPING.as_bytes().to_vec())
    } else {
        Ok(include_bytes!("../fixtures/fonts/probe.otf").to_vec())
    }
}

fn disconnected(_: &Resource, _: &Package, _: &Registries) -> Result<Vec<u8>, FetchError> {
    CALLS.set(CALLS.get() + 1);
    Err(FetchError::Unavailable("test network unavailable".into()))
}

fn source(body: &str) -> String {
    format!(
        r"\documentclass[10pt]{{article}}\usepackage[margin=1in]{{geometry}}\pagestyle{{empty}}
\usepackage{{hyperref,fontawesome5}}\begin{{document}}{body}\end{{document}}"
    )
}

fn run(path: &Path, write_pdf: bool, downloads: &mut Downloads) -> Result<(), String> {
    let mut inputs = Vec::new();
    let result = compile(
        &Options {
            source: path,
            root: None,
            json: true,
            registries: vec![],
        },
        write_pdf,
        &mut inputs,
        downloads,
    );
    assert!(
        inputs.iter().all(|p| p
            .canonicalize()
            .unwrap()
            .starts_with(path.parent().unwrap().canonicalize().unwrap())),
        "remote resources are never filesystem dependencies"
    );
    result.map(|_| ()).map_err(|e| e.to_string())
}

macro_rules! icon_cases {
    ($( [$name:ident] => $body:literal; )*) => { $(
        #[test]
        fn $name() {
            let project=tempfile::tempdir().unwrap();
            let mut previous=None;
            for ext in ["tex","rv"] {
                let path=project.path().join(format!("icons.{ext}"));
                fs::write(&path, source($body)).unwrap();
                let mut downloads=Downloads::with_fetch(online);
                run(&path,true,&mut downloads).unwrap();
                assert!(downloads.warning.is_none());
                let bytes=fs::read(path.with_extension("pdf")).unwrap();
                if let Some(prev) = &previous { assert_eq!(prev,&bytes); }
                let pages=pdf::pages(bytes.clone());
                let heading=format!("## {}\n",stringify!($name));
                let expected=include_str!("../fixtures/layout/icons.layout").split_once(&heading).unwrap().1.split("\n## ").next().unwrap();
                assert_eq!(pages[0].trace.trim_end(),expected.trim_end());
                previous=Some(bytes);
            }
        }
    )* };
}

icon_cases! {
    [fa_envelope] => r"L\faEnvelope{}R";
    [fa_globe] => r"L\faGlobe{}R";
    [fa_linkedin_in] => r"L\faLinkedinIn{}R";
    [package_icon] => r"L\faIcon[regular]{field}\faField*{}R";
    [fa_phone] => r"L\faPhone{}R";
}

#[test]
fn disconnected_builds_preserve_links_page_references_and_retry_on_the_next_build() {
    let project = tempfile::tempdir().unwrap();
    for ext in ["tex", "rv"] {
        let path = project.path().join(format!("note.{ext}"));
        fs::write(
            &path,
            source(
                r"\tableofcontents\section{Field\faField}\label{field}
\href{https://example.org/}{\faPhone} \faIcon[regular]{field} \faField*. See page \pageref{field}.",
            ),
        )
        .unwrap();
        for write in [false, true] {
            CALLS.set(0);
            let mut downloads = Downloads::with_fetch(disconnected);
            run(&path, write, &mut downloads).unwrap();
            assert!(downloads.warning.unwrap().contains("using '?'"));
            assert_eq!(
                CALLS.get(),
                1,
                "the same failed mapping should be tried only once across all layout passes"
            );
            if !write {
                assert!(!path.with_extension("pdf").exists());
            }
        }
        let before = pdf::pages(fs::read(path.with_extension("pdf")).unwrap());
        let page = &before[0];
        assert!(page.trace.contains("https://example.org/") && page.trace.contains("See page 1."));
        assert_eq!(
            page.text
                .iter()
                .map(|t| t.label.matches('?').count())
                .sum::<usize>(),
            5
        );
        let link = page.text.iter().find(|t| t.label == "?").unwrap();
        assert!(link.size > 0. && link.x > 0. && link.y > 0. && link.face.contains("Times"));
        CALLS.set(0);
        let mut downloads = Downloads::with_fetch(online);
        run(&path, true, &mut downloads).unwrap();
        assert_eq!(CALLS.get(), 3, "one mapping and two distinct faces");
        let after = pdf::pages(fs::read(path.with_extension("pdf")).unwrap());
        assert!(
            after[0].trace.contains("SurveyProbe")
                && after[0].trace.contains("https://example.org/")
        );
        assert!(!after[0].trace.contains('?'));
        fs::remove_file(path.with_extension("pdf")).unwrap();
    }
}

#[test]
fn unavailable_face_replaces_only_affected_icons() {
    let p = tempfile::tempdir().unwrap();
    let path = p.path().join("faces.tex");
    fs::write(&path, source(r"\faPhone{} \faLinkedinIn{} \faLinkedinIn{}")).unwrap();
    let mut downloads = Downloads::with_fetch(|r, p, registries| {
        if r.path.contains("Brands") {
            disconnected(r, p, registries)
        } else {
            online(r, p, registries)
        }
    });
    CALLS.set(0);
    run(&path, true, &mut downloads).unwrap();
    assert_eq!(CALLS.get(), 3);
    let pages = pdf::pages(fs::read(path.with_extension("pdf")).unwrap());
    assert_eq!(pages[0].label("i").face, "SurveyProbe");
    assert_eq!(
        pages[0]
            .text
            .iter()
            .map(|t| t.label.matches('?').count())
            .sum::<usize>(),
        2
    );
}

#[test]
fn unknown_names_and_failed_verification_retain_the_previous_pdf() {
    let project = tempfile::tempdir().unwrap();
    let p = project.path().join("icons.tex");
    fs::write(&p, source("First")).unwrap();
    run(
        &p,
        true,
        &mut Downloads::with_fetch(|_, _, _| panic!("unused package")),
    )
    .unwrap();
    let old = fs::read(p.with_extension("pdf")).unwrap();
    fs::write(&p, source(r"\faIcon{absent}")).unwrap();
    assert!(run(&p, true, &mut Downloads::with_fetch(online))
        .unwrap_err()
        .contains("unknown fontawesome5 icon"));
    let mut invalid =
        Downloads::with_fetch(|_, _, _| Err(FetchError::Invalid("digest mismatch".into())));
    assert!(run(&p, true, &mut invalid)
        .unwrap_err()
        .contains("digest mismatch"));
    assert!(invalid.warning.is_none());
    assert_eq!(old, fs::read(p.with_extension("pdf")).unwrap());
}

#[test]
fn placeholder_survives_a_toc_entry_in_a_font_without_a_question_mark() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("test.otf"),
        include_bytes!("../fixtures/fonts/probe.otf"),
    )
    .unwrap();
    let path = dir.path().join("main.tex");
    fs::write(
        &path,
        source(r"\tableofcontents\section{a\faPhone{}a}").replace(
            r"\begin{document}",
            r"\usepackage{fontspec}\setmainfont{test.otf}\begin{document}",
        ),
    )
    .unwrap();
    run(&path, true, &mut Downloads::with_fetch(disconnected)).unwrap();
    let p = pdf::pages(fs::read(path.with_extension("pdf")).unwrap());
    assert_eq!(
        p[0].text
            .iter()
            .map(|t| t.label.matches('?').count())
            .sum::<usize>(),
        2
    );
}
