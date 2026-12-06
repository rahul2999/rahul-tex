use super::{compile, document, Project};
use std::{fs, path::Path};

const MARKERS: &str = r"\NeedsTeXFormat{LaTeX2e}\ProvidesPackage{markers}
\providecommand{\optionword}{Default}\providecommand{\stamp}[1]{#1}
\DeclareOption{normal}{\renewcommand{\optionword}{Normal}}
\DeclareOption{wide}{\renewcommand{\optionword}{Wide}\renewcommand{\stamp}[1]{\textbf{#1}}}
\DeclareOption*{\PassOptionsToPackage{\CurrentOption}{marks-inner}}
\ExecuteOptions{normal}\ProcessOptions\relax
\RequirePackage{amsmath}\RequirePackageWithOptions{marks-inner}\endinput
\unknowncommand";
const INNER: &str = r"\ProvidesPackage{marks-inner}\providecommand{\innerword}{Normal}
\DeclareOption{wide}{\renewcommand{\innerword}{Wide inner}}
\DeclareOption{alternate}{\renewcommand{\innerword}{Alternate inner}}\ProcessOptions\relax";

const FIELD_CLASS: &str = r"\NeedsTeXFormat{LaTeX2e}\ProvidesClass{field}\DeclareOption*{\PassOptionsToClass{\CurrentOption}{fieldbase}}\ProcessOptions\relax\LoadClass{fieldbase}\newcommand{\sitename}{Harbor}";
const BASE_CLASS: &str = r"\ProvidesClass{fieldbase}\LoadClassWithOptions{article}";

fn source(group: &str, body: &str) -> String {
    match group {
        "text" => document(
            "[10pt]{article}",
            r"\usepackage{hyperref,xcolor,adjustbox,dirtree,tikz,fontawesome5}",
            body,
        ),
        "math" => document("[10pt]{article}", r"\usepackage{amsmath}", body),
        "tables" => document(
            "[10pt]{article}",
            r"\usepackage{array,booktabs,tabularx,longtable,multirow,graphicx,efbox,minted}",
            body,
        ),
        "structure" => document(
            "[12pt,oneside]{report}",
            r"\usepackage{parskip,hyperref}\pagestyle{plain}",
            body,
        ),
        "refs" => document("[10pt]{article}", r"\usepackage{natbib}", body),
        "documents" => body.to_owned(),
        _ => unreachable!(),
    }
}

fn run(group: &str, key: &str, body: &str, expected: &str) {
    let p = Project::new();
    if body.contains(r"\fa") {
        p.install_test_icon_package();
    }
    if body.contains("{field}") {
        fs::write(p.0.join("field.cls"), FIELD_CLASS).unwrap();
        fs::write(p.0.join("fieldbase.cls"), BASE_CLASS).unwrap();
    }
    if body.contains("signal.png") || body.contains("graphicspath") {
        let sample = include_bytes!("../fixtures/documents/parts/signal.png");
        fs::write(p.0.join("signal.png"), sample).unwrap();
        fs::create_dir(p.0.join("images")).unwrap();
        fs::write(p.0.join("images/spot.png"), sample).unwrap();
    }
    if body.contains("{words}") {
        fs::write(
            p.0.join("words.bib"),
            "@book{x,author={J. Elm},title={Field log},year={2000}}",
        )
        .unwrap();
    }
    if body.contains("{insert}") {
        fs::write(p.0.join("insert.tex"), r"\textbf{Insert}").unwrap();
    }
    if body.contains("{markers}") {
        fs::write(p.0.join("markers.sty"), MARKERS).unwrap();
        fs::write(p.0.join("marks-inner.sty"), INNER).unwrap();
    }
    let observed = compile(&p, &source(group, body))
        .into_iter()
        .map(|p| p.trace)
        .collect::<String>();
    let heading = format!("## {key}\n");
    let want = expected
        .split_once(&heading)
        .map(|(_, s)| s.split("\n## ").next().unwrap().trim_end())
        .unwrap_or("");
    if observed.trim_end() != want {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/layout-observed")
            .join(group);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{key}.layout"));
        fs::write(&path, &observed).unwrap();
        let n = want
            .lines()
            .zip(observed.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(want.lines().count().min(observed.lines().count()));
        panic!("{group}/{key} differs at record {}\nexpected: {}\nobserved: {}\nfull observed layout: {}",
            n+1,want.lines().nth(n).unwrap_or("<end>"),observed.lines().nth(n).unwrap_or("<end>"),path.display());
    }
}

macro_rules! element_cases {
    ($( [$first:ident] => $body:literal; )*) => {
        pub(super) const BODIES: &[&str] = &[$($body,)*];
        $(
            #[test]
            fn $first(){ super::run(GROUP,stringify!($first),$body,EXPECTED); }
        )*
    };
}

macro_rules! group {
    ($name:ident) => {
        mod $name {
            pub(super) const GROUP: &str = stringify!($name);
            const EXPECTED: &str =
                include_str!(concat!("../fixtures/layout/", stringify!($name), ".layout"));
            include!(concat!("specimens/", stringify!($name), ".rs"));
        }
    };
}
group!(text);
group!(math);
group!(tables);
group!(structure);
group!(refs);
group!(documents);
// Inventory exact control-word literals in the dispatchers. Match a complete
// quoted word so that diagnostics, prefixes and longer commands cannot count.
fn dispatched_words(source: &str) -> std::collections::BTreeSet<String> {
    source
        .match_indices('"')
        .filter_map(|(i, _)| {
            let s = source[i + 1..].strip_prefix('\\')?;
            let s = s.strip_prefix('\\').unwrap_or(s);
            let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
            (n > 0 && s[n..].starts_with('"')).then(|| s[..n].to_owned())
        })
        .collect()
}

#[test]
fn every_dispatched_element_has_a_compiled_specimen() {
    use std::collections::BTreeSet;
    let groups = [
        (text::GROUP, text::BODIES),
        (math::GROUP, math::BODIES),
        (tables::GROUP, tables::BODIES),
        (structure::GROUP, structure::BODIES),
        (refs::GROUP, refs::BODIES),
        (documents::GROUP, documents::BODIES),
    ];
    let corpus = groups
        .iter()
        .flat_map(|(g, bs)| bs.iter().map(|b| source(g, b)))
        .chain([MARKERS, INNER, FIELD_CLASS, BASE_CLASS].map(str::to_owned))
        .collect::<Vec<_>>()
        .join("\n");
    let commands: BTreeSet<_> = corpus
        .split('\\')
        .skip(1)
        .map(|rest| {
            rest.chars()
                .take_while(char::is_ascii_alphabetic)
                .collect::<String>()
        })
        .collect();
    let mut parsed = BTreeSet::new();
    for src in [
        include_str!("../../src/parser.rs"),
        include_str!("../../src/parser/math.rs"),
        include_str!("../../src/parser/listings.rs"),
        include_str!("../../src/layout/table.rs"),
        include_str!("../../src/article.rs"),
        include_str!("../../src/input.rs"),
        include_str!("../../src/graphics.rs"),
    ] {
        parsed.extend(dispatched_words(src));
    }
    // This deliberately rejected command has a separate negative test.
    parsed.remove("printbibliography");
    assert_eq!(
        parsed.difference(&commands).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "missing control-word specimens"
    );

    // Environments are plain strings in the two environment dispatch matches.
    for src in [
        include_str!("../../src/parser.rs"),
        include_str!("../../src/parser/math.rs"),
    ] {
        let mut indent = None;
        for line in src.lines() {
            let trimmed = line.trim_start();
            let level = line.len() - trimmed.len();
            if line.contains("match env.as_str() {") {
                indent = Some(level);
                continue;
            }
            let Some(start) = indent else { continue };
            if level == start && trimmed.starts_with('}') {
                indent = None;
                continue;
            }
            if level != start + 4 || !trimmed.starts_with('"') {
                continue;
            }
            for name in trimmed
                .split("=>")
                .next()
                .unwrap()
                .split(" if ")
                .next()
                .unwrap()
                .split('"')
                .skip(1)
                .step_by(2)
            {
                assert!(
                    corpus.contains(&format!(r"\begin{{{name}}}")),
                    "missing environment specimen: {name}"
                );
            }
        }
    }
}
