mod layout;
mod support;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use support::inspect_pdf;

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "rahul-tex tests-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn pdf(&self, filename: &str) -> String {
        inspect_pdf(&fs::read(self.0.join(filename)).unwrap())
    }

    fn build(&self, filename: &str, source: &str) -> Output {
        let path = self.0.join(filename);
        fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
            .env("PATH", "")
            .arg("build")
            .arg(path)
            .output()
            .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const TEX: &str = include_str!("../examples/hello.tex");
const RV: &str = include_str!("../examples/hello.rv");

#[test]
fn both_examples_compile_to_the_same_pdf_without_external_commands() {
    let project = Project::new();
    assert_eq!(TEX, RV);
    for (name, source) in [("hello.tex", TEX), ("other.rv", RV)] {
        let result = project.build(name, source);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let bytes = fs::read(project.0.join("hello.pdf")).unwrap();
    assert_eq!(bytes, fs::read(project.0.join("other.pdf")).unwrap());
    assert!(bytes.starts_with(b"%PDF-1.4"));
    let pdf = inspect_pdf(&bytes);
    let mut producer = format!("Rahul TeX {}", env!("CARGO_PKG_VERSION"));
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    if env!("CARGO_PKG_VERSION_PRE")
        .split('.')
        .any(|id| id == "dev")
        && checkout.join(".git").exists()
    {
        if let Ok(git) = Command::new("git")
            .current_dir(checkout)
            .args(["rev-parse", "--verify", "HEAD^{commit}"])
            .output()
        {
            if git.status.success() {
                producer.push_str(&format!(
                    " git {}",
                    String::from_utf8(git.stdout).unwrap().trim_end()
                ));
            }
        }
    }
    assert!(
        pdf.contains(&format!("/Producer ({producer})")),
        "expected {producer}"
    );
    assert!(pdf.contains("(Hello, Rahul TeX) Tj"));
    assert!(pdf.contains("(.rv) Tj"));
    assert!(pdf.contains("(2) Tj"));
}

#[test]
fn failure_preserves_previous_pdf_and_reports_location() {
    let project = Project::new();
    let name = "notes with spaces.rv";
    assert!(project.build(name, RV).status.success());
    let previous = fs::read(project.0.join("notes with spaces.pdf")).unwrap();
    let result = project.build(name, &RV.replace(r"\section*", r"\unknown"));
    assert!(!result.status.success());
    let error = String::from_utf8(result.stderr).unwrap();
    assert!(
        error.contains(r"notes with spaces.rv:4:1: unsupported command \unknown"),
        "{error}"
    );
    assert_eq!(
        previous,
        fs::read(project.0.join("notes with spaces.pdf")).unwrap()
    );
}

#[test]
fn edits_and_pdf_delimiters_are_reflected_in_output() {
    let project = Project::new();
    let name = "résumé.tex";
    let source = TEX
        .replace("Hello, Rahul TeX", r"A (new) heading \& 100\%")
        .replace("mc^2", "ab^{12}");
    assert!(project.build(name, &source).status.success());
    let pdf = project.pdf("résumé.pdf");
    assert!(pdf.contains(r"(A \(new\) heading & 100%) Tj"));
    assert!(pdf.contains("(12) Tj"));
    assert!(!pdf.contains("Hello, Rahul TeX"));
}

#[test]
fn malformed_input_fails_without_publishing_a_pdf() {
    let project = Project::new();
    for source in [
        TEX.replace(r"\end{document}", ""),
        TEX.replace(r"\]", ""),
        TEX.replace(r"\texttt{.rv}", r"\texttt{.rv"),
        TEX.replace("mc^2", "mc^{}"),
        TEX.replace("article", "unknownclass"),
        TEX.replace("Hello", "猫"),
    ] {
        let result = project.build("invalid.tex", &source);
        assert!(!result.status.success());
        assert!(!project.0.join("invalid.pdf").exists());
    }
}

#[test]
fn long_documents_wrap_and_paginate() {
    let project = Project::new();
    let body = "several words ".repeat(2500);
    let source =
        format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}");
    assert!(project.build("long.rv", &source).status.success());
    let pdf = project.pdf("long.pdf");
    assert!(pdf.matches("/Type /Page ").count() > 1);
    assert_eq!(pdf.matches("several").count(), 2500);
}

#[test]
fn rejects_unknown_source_extension() {
    let project = Project::new();
    let result = project.build("hello.txt", TEX);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("expected a .tex, .rv or .md source"));
}

#[cfg(unix)]
#[test]
fn source_link_to_output_is_never_overwritten() {
    let project = Project::new();
    let output = project.0.join("notes.pdf");
    fs::write(&output, TEX).unwrap();
    let input = project.0.join("notes.tex");
    std::os::unix::fs::symlink(&output, &input).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
        .arg("build")
        .arg(&input)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(output).unwrap(), TEX);
}

/// Return the PDF text origin in page coordinates for an entire label.
fn text_origin(pdf: &str, label: &str) -> (f64, f64) {
    let suffix = format!(" Tm ({label}) Tj ET");
    let coords = pdf
        .lines()
        .find_map(|line| {
            line.strip_suffix(&suffix)?
                .split_once(" Tf 1 0 0 1 ")
                .map(|(_, xy)| xy)
        })
        .unwrap_or_else(|| panic!("missing text label {label}"));
    let (x, y) = coords.split_once(' ').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

#[test]
fn article_class_options_and_geometry_set_the_page_and_text_size() {
    let project = Project::new();
    for (ext, paper, size, pdf_size, box_size) in [
        ("tex", "a4paper", 11, "10.909", "595.276 841.890"),
        ("rv", "letterpaper", 10, "9.963", "612.000 792.000"),
    ] {
        let source = format!(
            r"\documentclass[{paper},{size}pt]{{article}}
\usepackage[margin=1in,left=2in]{{geometry}}
\begin{{document}}Observations\end{{document}}"
        );
        let result = project.build(&format!("weather.{ext}"), &source);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let pdf = project.pdf("weather.pdf");
        assert!(pdf.contains(&format!("/MediaBox [0 0 {box_size}]")));
        assert!(pdf.contains(&format!("/F1 {pdf_size} Tf")));
        assert_eq!(text_origin(&pdf, "Observations").0, 144.);
    }
}

#[test]
fn macros_substitute_nested_arguments_and_preserve_style_scope() {
    let project = Project::new();
    let result = project.build(
        "notes.rv",
        r"\documentclass[12pt]{article}
\newcommand{\unit}{metres}
\newcommand{\pair}[2]{{\bfseries #2} / #1}
\begin{document}\pair{\textit{\unit}}{Depth} ordinary\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("notes.pdf");
    for (font, label) in [(2, "Depth"), (3, "metres"), (1, " ordinary")] {
        assert!(
            pdf.lines().any(|l| l.starts_with(&format!("BT /F{font} "))
                && l.ends_with(&format!(" Tm ({label}) Tj ET"))),
            "{label}"
        );
    }
}

#[test]
fn top_aligned_minipages_place_lists_side_by_side_then_resume_full_width() {
    let project = Project::new();
    let result = project.build(
        "weather.tex",
        r"\documentclass{article}
\begin{document}
\begin{minipage}[t]{.4\textwidth}
\begin{itemize}\item Rain\item Wind\end{itemize}
\end{minipage}\hfill
\begin{minipage}[t]{.4\textwidth}
\begin{itemize}\item Mist\end{itemize}
\end{minipage}
\hrule height 1pt
Sunshine
\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("weather.pdf");
    let (west, first) = text_origin(&pdf, "Rain");
    let (east, second) = text_origin(&pdf, "Mist");
    assert!(east - west > 200.);
    assert_eq!(first, second);
    let (left, bottom) = text_origin(&pdf, "Sunshine");
    assert!(left < west && bottom < text_origin(&pdf, "Wind").1);
    assert_eq!(pdf.matches(r"(\225) Tj").count(), 3);
    assert!(pdf.contains("0.996 w "));
}

#[test]
fn colored_links_preserve_their_targets_and_braced_metadata() {
    let project = Project::new();
    let result = project.build(
        "links.rv",
        r"\documentclass{article}
\definecolor{leaf}{HTML}{008040}
\hypersetup{colorlinks=true,urlcolor=leaf,pdftitle={A,B},pdfauthor={Z}}
\begin{document}
\href{https://example.org/map(2)}{Map} $x \geq 2$
\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("links.pdf");
    assert!(pdf.contains("/Subtype /Link /Rect ["));
    assert!(pdf.contains(r"/S /URI /URI (https://example.org/map\(2\))"));
    assert!(pdf.contains("0.0000 0.5020 0.2510 rg"));
    assert!(pdf.contains("/Title <FEFF0041002C0042> /Author <FEFF005A>"));
    assert!(pdf.contains(r"(\263) Tj"));
}

#[test]
fn errors_in_options_packages_and_environments_preserve_the_last_build() {
    let project = Project::new();
    let name = "invalid.rv";
    assert!(project.build(name, RV).status.success());
    let previous = fs::read(project.0.join("invalid.pdf")).unwrap();
    for (preamble, body, message) in [
        (
            r"\documentclass[folio]{article}",
            "word",
            "unsupported article option",
        ),
        (
            r"\documentclass{article}\usepackage{fictional}",
            "word",
            "unsupported package",
        ),
        (
            r"\documentclass{article}",
            r"\begin{itemize}\item one",
            "unexpected end",
        ),
        (
            r"\documentclass{article}\newcommand{\looped}{\looped}",
            r"\looped",
            "macro expansion limit",
        ),
    ] {
        let source = format!("{preamble}\n\\begin{{document}}\n{body}\n\\end{{document}}");
        let result = project.build(name, &source);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains(message));
        assert_eq!(previous, fs::read(project.0.join("invalid.pdf")).unwrap());
    }
}

#[test]
fn paragraph_spacing_inside_an_item_is_distinct_from_a_line_break() {
    let project = Project::new();
    let result = project.build(
        "spacing.tex",
        r"\documentclass{article}
\setlist[itemize]{parsep=15pt}
\begin{document}\begin{itemize}\item Amber\\Blue

Cyan\end{itemize}\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("spacing.pdf");
    let first = text_origin(&pdf, "Amber").1;
    let second = text_origin(&pdf, "Blue").1;
    let third = text_origin(&pdf, "Cyan").1;
    assert!(((second - third) - (first - second) - 15. * 72. / 72.27).abs() < 0.01);
}

#[test]
fn latin_modern_embeds_only_used_faces_and_keeps_binary_xref_offsets() {
    let project = Project::new();
    let source = r"\documentclass[11pt]{article}
\usepackage{lmodern}
\begin{document}Tides {\Large\textbf{Tables}}\end{document}";
    let mut builds = Vec::new();
    for ext in ["rv", "tex"] {
        let result = project.build(&format!("tides.{ext}"), source);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        builds.push(fs::read(project.0.join("tides.pdf")).unwrap());
    }
    assert_eq!(builds[0], builds[1]);
    // Two complete faces previously cost more than 230 KB for this fixture.
    assert!(builds[0].len() < 10_000);
    let pdf = inspect_pdf(&builds[0]);
    assert!(pdf.contains("+LMRoman10-Regular"));
    assert!(pdf.contains("+LMRoman12-Bold"));
    assert!(!pdf.contains("+LMRoman10-Italic"));
    assert_eq!(pdf.matches("/FontFile3 ").count(), 2);
    assert_eq!(pdf.matches("/Subtype /Type1C").count(), 2);
}

#[test]
fn justified_spaces_shrink_to_keep_a_short_line_together() {
    let project = Project::new();
    let result = project.build(
        "sheet.tex",
        r"\documentclass[10pt]{article}
\usepackage[left=4in,right=3.94in]{geometry}
\usepackage{lmodern}
\begin{document}\texttt{aa aa aa}\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("sheet.pdf");
    let line = pdf
        .lines()
        .find(|l| l.ends_with(" Tm (aa aa aa) Tj ET"))
        .unwrap();
    assert!(line.starts_with("BT -") && line.contains(" Tw "));
}

#[test]
fn compact_leading_and_signed_vertical_space_follow_article_dimensions() {
    let project = Project::new();
    let result = project.build(
        "bays.rv",
        r"\documentclass[11pt]{article}
\setstretch{0.8}
\begin{document}Amber\\Blue\par\vspace{-2pt}Indigo\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("bays.pdf");
    let amber = text_origin(&pdf, "Amber").1;
    let blue = text_origin(&pdf, "Blue").1;
    let indigo = text_origin(&pdf, "Indigo").1;
    let pt = 72. / 72.27;
    assert!((amber - blue - 13.6 * 0.8 * pt).abs() < 0.002);
    assert!((blue - indigo - (13.6 * 0.8 - 2.) * pt).abs() < 0.002);
}

#[test]
fn a_top_aligned_minipage_uses_its_leading_vertical_glue() {
    let project = Project::new();
    let source = r"\documentclass[11pt]{article}
\begin{document}
Above\par\begin{minipage}[t]{.5\textwidth}\vspace{6pt}West\end{minipage}
\hfill\begin{minipage}[t]{.4\textwidth}\vspace{9pt}East\end{minipage}
\end{document}";
    assert!(project.build("boxes.tex", source).status.success());
    let pdf = project.pdf("boxes.pdf");
    let (left, west) = text_origin(&pdf, "West");
    let (right, east) = text_origin(&pdf, "East");
    assert!(left < right);
    assert!((west - east - 3. * 72. / 72.27).abs() < 0.002);
}

#[test]
fn paragraph_breaks_balance_spacing_and_insert_discretionary_hyphens() {
    let project = Project::new();
    for (ext, width, sentence, expected) in [
        (
            "tex",
            213.,
            "Place the telescope on the wooden stand and record the stars before dawn.",
            [
                "Place the telescope on the wooden stand and record",
                "the stars before dawn.",
            ],
        ),
        (
            "rv",
            218.,
            "The cartographer measured the coastline near the southern peninsula.",
            [
                "The cartographer measured the coastline near the south-",
                "ern peninsula.",
            ],
        ),
    ] {
        // Letter paper is 612 PDF points wide; preserve the specified text width.
        let right_inches = (612. - 72. - width) / 72.;
        let source = format!(
            r"\documentclass[10pt]{{article}}
\usepackage[left=1in,right={right_inches}in]{{geometry}}
\begin{{document}}{sentence}\end{{document}}"
        );
        let result = project.build(&format!("field.{ext}"), &source);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let pdf = project.pdf("field.pdf");
        let lines: Vec<_> = pdf
            .lines()
            .filter_map(|line| line.split_once(" Tm (")?.1.strip_suffix(") Tj ET"))
            .collect();
        assert_eq!(lines, expected);
    }
}

#[test]
fn subsets_collect_characters_across_pages_without_reembedding_the_face() {
    let project = Project::new();
    let many_lines = "A\\par ".repeat(110);
    let source = format!(
        r"\documentclass{{article}}\usepackage{{lmodern}}
\begin{{document}}{many_lines}Z\end{{document}}"
    );
    let result = project.build("pages.tex", &source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("pages.pdf");
    assert!(pdf.matches("/Type /Page ").count() > 1);
    assert_eq!(pdf.matches("/Subtype /Type1C").count(), 1);
    assert!(pdf.contains("/FirstChar 65 /LastChar 90"));
    assert!(pdf.contains("/Filter /FlateDecode"));
    assert_eq!(pdf.matches("(A) Tj").count(), 110);
    assert_eq!(pdf.matches("(Z) Tj").count(), 1);
}

#[test]
fn document_fixtures_compile_identically_as_tex_and_rv() {
    let project = Project::new();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/documents");
    fs::create_dir(project.0.join("parts")).unwrap();
    for file in fs::read_dir(fixtures.join("parts")).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), project.0.join("parts").join(file.file_name())).unwrap();
    }
    fs::copy(
        fixtures.join("field-notes.sty"),
        project.0.join("field-notes.sty"),
    )
    .unwrap();
    for (case, pages, expected) in [
        (
            "article",
            1,
            &["1.1 Route", "Revisit item 1a in section 1."][..],
        ),
        (
            "report",
            2,
            &["See section 1.1.", "The reading at West pier was stable."],
        ),
        (
            "research",
            1,
            &[
                "equation \\(2\\)",
                "method of [2, 1].",
                "Dana Avery.",
                "Mira Zhou.",
                "Reading the tide",
                "Harbor Press, 2022.",
            ],
        ),
        (
            "matrix",
            1,
            &[
                "Coastal methods",
                "calibration follows [R2020, R2022].",
                "Harbor Press.",
                "Station calibration.",
            ],
        ),
        (
            "packages",
            1,
            &[
                "North pier survey",
                "for both stations",
                "north_pier_sample_12",
                "/URI (https://example.org/field_log?site=A%20B#north)",
            ],
        ),
        (
            "plates",
            4,
            &[
                "Station plan",
                "Quarter turn",
                "Oblique view",
                "Side entrance",
            ],
        ),
        (
            "signals",
            1,
            &[
                "Harbor signal card",
                "(inbound) Tj",
                "(Birch) Tj",
                "/DCTDecode",
            ],
        ),
        ("vectors", 1, &["ENTRANCE", "North pier", "South pier"]),
        (
            "piers",
            1,
            &["Pier identification", "North pier", "South pier"],
        ),
        ("book", 3, &["Chapter 2", "The route began in chapter 1."]),
        (
            "letter",
            1,
            &["Dear colleague,", "The survey is ready.", "Field team"],
        ),
        ("slides", 2, &["Harbor survey", "Findings", "Stable water"]),
        (
            "cv",
            1,
            &["Experience", "Field notes", "https://example.org/field"],
        ),
        (
            "paper",
            1,
            &[
                "Earlier surveys agree [1, 2].",
                "References",
                "[1]",
                "Tide readings",
            ],
        ),
        (
            "template",
            1,
            &["Visit log", "Field station Harbor.", "Field station North."],
        ),
        ("graphics", 1, &["Signal chart", "End of chart."]),
        ("data", 1, &["Pier", "Depth", "North", "End of section 1."]),
    ] {
        let source = fs::read_to_string(fixtures.join(format!("{case}.tex"))).unwrap();
        for ext in ["tex", "rv"] {
            let result = project.build(&format!("{case}-{ext}.{ext}"), &source);
            assert!(
                result.status.success(),
                "{case}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        let bytes = fs::read(project.0.join(format!("{case}-tex.pdf"))).unwrap();
        assert_eq!(
            bytes,
            fs::read(project.0.join(format!("{case}-rv.pdf"))).unwrap()
        );
        let pdf = inspect_pdf(&bytes);
        assert_eq!(pdf.matches("/Type /Page /Parent").count(), pages, "{case}");
        for needle in expected {
            assert!(pdf.contains(needle), "{case}: {needle}");
        }
        if case == "graphics" {
            assert_eq!(
                pdf.matches("/Subtype /Image").count(),
                2,
                "shared RGB object and alpha mask"
            );
            assert_eq!(pdf.matches("/Im0 Do").count(), 2);
            assert!(pdf.contains("144.000 0 0 96.000"));
            assert!(pdf.contains("54.000 0 0 36.000"));
        }
        if case == "slides" {
            assert!(pdf.contains("/MediaBox [0 0 453.543 255.118]"));
        }
        if case == "data" {
            assert_eq!(text_origin(&pdf, "North").0, text_origin(&pdf, "South").0);
            assert!(text_origin(&pdf, "17").0 < text_origin(&pdf, "4").0);
            assert_eq!(text_origin(&pdf, "North").1, text_origin(&pdf, "17").1);
        }
        if case == "paper" {
            assert!(text_origin(&pdf, "i").1 < text_origin(&pdf, "x").1);
            assert!(text_origin(&pdf, "2").1 > text_origin(&pdf, "y").1);
        }
    }
}

#[test]
fn included_file_errors_report_the_child_location_and_preserve_pdf() {
    let project = Project::new();
    let child = project.0.join("nested.rv");
    let source = r"\documentclass{article}\begin{document}\input{nested.rv}\end{document}";
    fs::write(&child, "Good text.").unwrap();
    assert!(project.build("root.tex", source).status.success());
    let original = fs::read(project.0.join("root.pdf")).unwrap();
    for (content, message) in [
        (
            "\n\\unknown",
            r"nested.rv:2:1: unsupported command \unknown",
        ),
        (r"\input{root}", "nested.rv:1:1: input cycle"),
        (r"\input{absent}", "nested.rv:1:1: input absent.tex:"),
        (
            r"\ref{missing}",
            "nested.rv:1:1: undefined reference missing",
        ),
        (
            r"\cite{missing}",
            "nested.rv:1:1: undefined citation missing",
        ),
        (r"\section{First}\label{x}\label{x}", "duplicate label x"),
        (r"\begin{tabular}{r}A&B\end{tabular}", "too many cells"),
    ] {
        fs::write(&child, content).unwrap();
        let result = project.build("root.tex", source);
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(message),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(fs::read(project.0.join("root.pdf")).unwrap(), original);
    }
}

#[test]
fn includes_run_only_when_executed_and_repeated_inputs_are_valid() {
    let project = Project::new();
    fs::write(project.0.join("note.tex"), "Pier.").unwrap();
    let source = r"\documentclass{article}
\newcommand{\unused}{\input{missing}}
\newcommand{\readnote}{\input{note}}
\begin{document}
% \input{missing}
\section{Visit}\label{s}
\readnote{} \readnote{}
\begin{tabular}{lr}See & \ref{s}\end{tabular}
\end{document}";
    let result = project.build("root.rv", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("root.pdf");
    assert_eq!(pdf.matches("Pier.").count(), 2);
    assert!(pdf.contains("(1) Tj"));
}

#[cfg(unix)]
#[test]
fn an_input_symlink_cannot_read_a_source_outside_the_project() {
    let project = Project::new();
    let other = Project::new();
    fs::write(other.0.join("other.tex"), "Outside").unwrap();
    std::os::unix::fs::symlink(other.0.join("other.tex"), project.0.join("linked.tex")).unwrap();
    let result = project.build(
        "root.tex",
        r"\documentclass{article}\begin{document}\input{linked}\end{document}",
    );
    assert!(String::from_utf8_lossy(&result.stderr).contains("inside the project directory"));
    assert!(!project.0.join("root.pdf").exists());
}

#[test]
fn unused_pdf_fonts_and_the_symbol_map_are_omitted() {
    let project = Project::new();
    assert!(project
        .build(
            "plain.tex",
            r"\documentclass{article}\begin{document}Plain.\end{document}"
        )
        .status
        .success());
    let pdf = project.pdf("plain.pdf");
    assert_eq!(pdf.matches("/BaseFont /").count(), 1);
    assert!(pdf.contains("/BaseFont /Times-Roman"));
    assert!(!pdf.contains("begincmap"));
}

#[test]
fn malformed_image_preserves_the_last_build() {
    let project = Project::new();
    let source = r"\documentclass{article}\usepackage{graphicx}\begin{document}\includegraphics{badge}\end{document}";
    let path = project.0.join("badge.png");
    fs::write(&path, include_bytes!("fixtures/documents/parts/signal.png")).unwrap();
    assert!(project.build("image.tex", source).status.success());
    let previous = fs::read(project.0.join("image.pdf")).unwrap();
    fs::write(&path, b"truncated").unwrap();
    let result = project.build("image.tex", source);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("badge.png"));
    assert_eq!(fs::read(project.0.join("image.pdf")).unwrap(), previous);
}

#[test]
fn align_rows_share_columns_and_fraction_rule_separates_its_operands() {
    let project = Project::new();
    let source = r"\documentclass{article}\usepackage{amsmath}
\begin{document}
See \eqref{last}.
\begin{align}
a &= \frac{N}{D} \label{first}\\
long &= \sqrt{H} \notag\\
x &= \frac{\sqrt{V}}{W} \label{last}
\end{align}
\end{document}";
    let result = project.build("geometry.rv", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("geometry.pdf");
    assert!(pdf.contains(r"(See \(2\).) Tj"));
    let equations: Vec<_> = pdf
        .lines()
        .filter_map(|s| {
            s.strip_suffix(" Tm ( = ) Tj ET")?
                .rsplit_once(" 1 0 0 1 ")
                .map(|(_, xy)| xy.split_whitespace().next().unwrap())
        })
        .collect();
    assert_eq!(equations.len(), 3);
    assert!(equations.iter().all(|x| *x == equations[0]));
    let numerator = text_origin(&pdf, "N");
    let denominator = text_origin(&pdf, "D");
    let tag1 = text_origin(&pdf, r"\(1\)");
    let tag2 = text_origin(&pdf, r"\(2\)");
    assert_eq!(tag1.0, tag2.0);
    assert!(tag1.1 > text_origin(&pdf, "H").1 && text_origin(&pdf, "H").1 > tag2.1);
    let (start, end) = pdf
        .lines()
        .find_map(|s| {
            let parts: Vec<_> = s.split_ascii_whitespace().collect();
            if parts.len() != 11 || parts[2] != "w" || parts[5] != "m" {
                return None;
            }
            let y: f64 = parts[4].parse().ok()?;
            (y > denominator.1 && y < numerator.1).then(|| {
                (
                    parts[3].parse::<f64>().unwrap(),
                    parts[6].parse::<f64>().unwrap(),
                )
            })
        })
        .expect("fraction bar between numerator and denominator");
    assert!(start < numerator.0 && end > denominator.0);
    assert_eq!(pdf.matches("/Subtype /Type3").count(), 1);
    assert_eq!(pdf.matches("<52> <221A>").count(), 1);
}

#[test]
fn grouped_math_supports_nested_scripts_roots_and_starred_alignments() {
    let project = Project::new();
    let source = r"\documentclass{article}\usepackage{amsmath}
\begin{document}
\(x_i^2=\frac{-b\pm\sqrt{b^2-4ac}}{2a}\)
\[\begin{aligned}a&=b\\c&=d\end{aligned}\]
\begin{align*}e&=f\\g&=h\end{align*}
\begin{equation}Q=1\label{q}\end{equation}
Number \eqref{q}.
\end{document}";
    let result = project.build("math.tex", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("math.pdf");
    assert!(pdf.contains(r"(Number \(1\).)"));
    assert!(pdf.contains(r"\261"));
    assert!(text_origin(&pdf, "i").1 < text_origin(&pdf, "x").1);
    assert!(text_origin(&pdf, "2").1 > text_origin(&pdf, "x").1);
}

#[test]
fn databases_resolve_late_citations_multifile_order_and_nocite() {
    let project = Project::new();
    fs::write(
        project.0.join("alpha.bib"),
        r#"@string{press = "South" # " Press"}
@book{hill, author={Hill, Jane}, title={Maps for {A} Pier}, publisher=press, year=2022}
@misc{north, title="North mark",month=jan,year=2019}"#,
    )
    .unwrap();
    fs::write(
        project.0.join("zulu.bib"),
        r#"@article(zee,author="Zee, Alex",title={Wind log},journal={Charts},year=2024)"#,
    )
    .unwrap();
    let body = r"\documentclass{article}
\bibliographystyle{unsrt}
\begin{document}
Visit \cite[p. 4]{zee}.
\bibliography{alpha,zulu.bib}
Then \cite{hill,zee}.\nocite{*}
\end{document}";
    let result = project.build("refs.rv", body);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("refs.pdf");
    assert!(pdf.contains("Visit [1, p. 4]."));
    assert!(pdf.contains("Then [2, 1]."));
    assert!(pdf.find("Alex Zee.").unwrap() < pdf.find("Jane Hill.").unwrap());
    assert!(pdf.contains("South Press, 2022.") && pdf.contains("January 2019."));
    assert_eq!(pdf.matches("Wind log").count(), 1);
}

#[test]
fn bad_math_and_databases_report_errors_without_replacing_the_pdf() {
    let project = Project::new();
    let wrap = |body: &str| {
        format!(
            r"\documentclass{{article}}\usepackage{{amsmath}}\begin{{document}}{body}\end{{document}}"
        )
    };
    assert!(project
        .build("saved.tex", &wrap("Working."))
        .status
        .success());
    let previous = fs::read(project.0.join("saved.pdf")).unwrap();
    fs::write(
        project.0.join("bad.bib"),
        "@book{a,title={One}}\n@book{a,title={Two}}",
    )
    .unwrap();
    for (body, error) in [
        (r"\[\frac{1}\]", "math token"),
        (r"\(\sqrt{x\)", "math token"),
        (r"\begin{align}a&=b\end{equation}", "expected end of align"),
        (
            r"\begin{equation}x^2^3\end{equation}",
            "duplicate math script",
        ),
        (
            r"\begin{align}x&=1\label{x}\notag\end{align}",
            "unnumbered equation",
        ),
        (
            r"\bibliographystyle{custom}\bibliography{bad}",
            "unsupported bibliography style",
        ),
        (
            r"\cite{a}\bibliography{bad}",
            "bad.bib:2:1: duplicate bibliography key a",
        ),
        (r"\cite{x}\bibliography{absent}", "absent.bib"),
    ] {
        let result = project.build("saved.tex", &wrap(body));
        let diagnostic = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && diagnostic.contains(error),
            "{diagnostic}"
        );
        assert_eq!(fs::read(project.0.join("saved.pdf")).unwrap(), previous);
    }
    fs::write(project.0.join("bad.bib"), "@book{a,title={Open}").unwrap();
    let result = project.build("saved.tex", &wrap(r"\cite{a}\bibliography{bad}"));
    assert!(
        !result.status.success() && String::from_utf8_lossy(&result.stderr).contains("bad.bib:")
    );
    assert_eq!(fs::read(project.0.join("saved.pdf")).unwrap(), previous);
}

#[test]
fn bibliography_preserves_group_authors_and_formats_multiline_names() {
    let project = Project::new();
    fs::write(
        project.0.join("names.bib"),
        r"@book{atlas,
  editor={Hill, Jane
          and   {Maps and Charts, Ltd.}}, title={Atlas}, year=2025}
@misc{guide, author={West, Jr., Alex}, title={Guide}}",
    )
    .unwrap();
    let result = project.build(
        "authors.tex",
        r"\documentclass{article}\begin{document}
See \cite{guide,atlas}.\bibliography{names}\end{document}",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("authors.pdf");
    assert!(pdf.contains("See [2, 1]."));
    assert!(pdf.contains("Jane Hill and Maps and Charts, Ltd., editors."));
    assert!(pdf.contains("Alex West, Jr."));
}

#[test]
fn matrices_nest_and_root_indices_stay_above_the_operand() {
    let p = Project::new();
    for env in [
        "matrix",
        "smallmatrix",
        "pmatrix",
        "bmatrix",
        "Bmatrix",
        "vmatrix",
        "Vmatrix",
    ] {
        let source = format!(
            r"\documentclass{{article}}\usepackage{{amsmath}}\begin{{document}}
\[\begin{{{env}}} A & \sqrt[3]{{Q}} \\ C & \begin{{matrix}} \sqrt[n]{{R}} \\ D \end{{matrix}}\end{{{env}}}\]\end{{document}}"
        );
        let r = p.build("grid.rv", &source);
        assert!(
            r.status.success(),
            "{env}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        let pdf = p.pdf("grid.pdf");
        let (ix, iy) = text_origin(&pdf, "3");
        let (x, y) = text_origin(&pdf, "Q");
        assert!(ix < x && iy > y, "{env}");
        assert!((text_origin(&pdf, "A").0 - text_origin(&pdf, "C").0).abs() < 1.);
        assert!(text_origin(&pdf, "A").1 > text_origin(&pdf, "C").1);
        assert!(text_origin(&pdf, "R").1 > text_origin(&pdf, "D").1);
    }
}

#[test]
fn package_lists_forward_options_and_run_dependencies_once_in_source_order() {
    let p = Project::new();
    fs::write(
        p.0.join("words.sty"),
        r"\ProvidesPackage{words}
\providecommand*\term{Default}
\DeclareOption{short}{\renewcommand{\term}{Brief}}
\DeclareOption{long}{\renewcommand{\term}{Extended}}
\ExecuteOptions{long}
\ProcessOptions*\relax
\endinput
\ignored",
    )
    .unwrap();
    fs::write(
        p.0.join("pass.sty"),
        r"\DeclareOption*{\PassOptionsToPackage{\CurrentOption}{words}}
\ProcessOptions*\relax
\RequirePackage{words}",
    )
    .unwrap();
    fs::write(
        p.0.join("tail.sty"),
        r"\providecommand{\term}{Wrong}
\newcommand{\closing}{Done}",
    )
    .unwrap();
    let src = r"\documentclass{article}\PassOptionsToPackage{long,short}{pass}
\usepackage{pass,words,tail}\begin{document}\term{} \closing{}.\end{document}";
    let r = p.build("settings.tex", src);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(p.pdf("settings.pdf").contains("Brief Done."));
    let old = fs::read(p.0.join("settings.pdf")).unwrap();
    for (s, message) in [
        (
            src.replace("long,short", "unknown"),
            "unknown package option unknown",
        ),
        (
            src.replace(
                r"\begin{document}",
                r"\usepackage[other]{words}\begin{document}",
            ),
            "option clash for package words",
        ),
        (
            src.replace("pass,words,tail", "pass,absent,tail"),
            "absent.sty",
        ),
    ] {
        let r = p.build("settings.tex", &s);
        assert!(
            !r.status.success() && String::from_utf8_lossy(&r.stderr).contains(message),
            "{}",
            String::from_utf8_lossy(&r.stderr)
        );
        assert_eq!(fs::read(p.0.join("settings.pdf")).unwrap(), old);
    }
}

#[test]
fn custom_style_runs_functions_macros_loops_and_reverse_iteration() {
    let p = Project::new();
    fs::write(
        p.0.join("sample.bib"),
        r#"@book{a, title=series, author={de Vries, Ana}, year=2022}
@book{b, title={West}, author={Moore, Kai}, year=2021}"#,
    )
    .unwrap();
    fs::write(
        p.0.join("sample.bst"),
        r#"ENTRY {title author year} {} {}
MACRO {series} {"East"}
INTEGERS { n }
FUNCTION {begin.list} { "\begin{thebibliography}{99}" write$ newline$ }
FUNCTION {end.list} { "\end{thebibliography}" write$ newline$ }
FUNCTION {render} {
  "\bibitem{" cite$ * "}" * write$
  #0 'n := { n #2 < } { n #1 + 'n := } while$
  n int.to.str$ write$ " " write$
  author #1 "{f.~}{vv~}{ll}" format.name$ write$
  " / " write$ title write$ newline$
}
READ
EXECUTE {begin.list}
REVERSE {render}
EXECUTE {end.list}"#,
    )
    .unwrap();
    let src = r"\documentclass{article}\begin{document}Use \cite{a,b}.
\bibliography{sample}\bibliographystyle{sample}\end{document}";
    let r = p.build("refs.rv", src);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let pdf = p.pdf("refs.pdf");
    assert!(pdf.contains("Use [2, 1]."));
    assert!(pdf.contains("2 K. Moore / West"));
    assert!(pdf.contains("2 A. de Vries / East"));
}

#[test]
fn style_failures_report_the_source_and_preserve_the_previous_pdf() {
    let p = Project::new();
    fs::write(p.0.join("refs.bib"), "@misc{x,title={Mark}}").unwrap();
    assert!(p
        .build(
            "main.tex",
            r"\documentclass{article}\begin{document}Previous.\end{document}"
        )
        .status
        .success());
    let old = fs::read(p.0.join("main.pdf")).unwrap();
    let source = r"\documentclass{article}\begin{document}See \cite{x}.
\bibliographystyle{broken}\bibliography{refs}\end{document}";
    for (program, msg) in [
        ("FUNCTION {render} { unsupported.op$ }", "broken.bst:3:"),
        ("FUNCTION {render} { pop$ }", "BST stack underflow"),
        (
            "FUNCTION {render} { { #1 } { skip$ } while$ }",
            "BST execution limit exceeded",
        ),
        (
            r#"FUNCTION {render} { "\begin{thebibliography}{9}" write$ "\bibitem{x}\bad" write$ "\end{thebibliography}" write$ }"#,
            "generated bibliography",
        ),
        ("FUNCTION {render} {", "unclosed BST block"),
    ] {
        fs::write(
            p.0.join("broken.bst"),
            format!("ENTRY {{title}} {{}} {{}}\nREAD\n{program}\nITERATE {{render}}\n"),
        )
        .unwrap();
        let r = p.build("main.tex", source);
        assert!(
            !r.status.success() && String::from_utf8_lossy(&r.stderr).contains(msg),
            "{}",
            String::from_utf8_lossy(&r.stderr)
        );
        assert_eq!(fs::read(p.0.join("main.pdf")).unwrap(), old);
    }
}

#[test]
fn malformed_matrices_and_indices_keep_the_previous_pdf() {
    let p = Project::new();
    let doc = |math: &str| {
        format!(r"\documentclass{{article}}\begin{{document}}\[{math}\]\end{{document}}")
    };
    assert!(p.build("old.rv", &doc(r"\sqrt[3]{a}")).status.success());
    let old = fs::read(p.0.join("old.pdf")).unwrap();
    for math in [
        r"\sqrt[3{x}",
        r"\begin{matrix}a&b\end{pmatrix}",
        r"\begin{matrix}a&\end{document}",
    ] {
        let r = p.build("old.rv", &doc(math));
        assert!(!r.status.success());
        assert_eq!(fs::read(p.0.join("old.pdf")).unwrap(), old);
    }
}

#[test]
fn booktabs_rules_follow_the_package_and_keep_their_requested_widths() {
    let p = Project::new();
    let doc = r"\documentclass{article}\usepackage{booktabs}\begin{document}
\begin{tabular}{lr}\toprule[1pt] Pier & Depth \\
\midrule[0.5pt] North & 12 \\ \addlinespace[3pt] South & 16 \\ \bottomrule[1pt]\end{tabular}
Next paragraph.\end{document}";
    let r = p.build("table.tex", doc);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let pdf = p.pdf("table.pdf");
    assert_eq!(pdf.matches("0.996 w ").count(), 2);
    assert_eq!(pdf.matches("0.498 w ").count(), 1);
    let old = fs::read(p.0.join("table.pdf")).unwrap();
    let r = p.build("table.tex", &doc.replace(r"\usepackage{booktabs}", ""));
    assert!(!r.status.success());
    assert_eq!(fs::read(p.0.join("table.pdf")).unwrap(), old);
}

#[cfg(unix)]
#[test]
fn project_styles_and_packages_use_the_same_file_boundary_as_input() {
    use std::os::unix::fs::symlink;
    let project = Project::new();
    let outside = Project::new();
    for (ext, cmd) in [
        ("sty", r"\usepackage{linked}"),
        ("bst", r"\bibliographystyle{linked}"),
    ] {
        let name = format!("linked.{ext}");
        fs::write(outside.0.join(&name), "Outside").unwrap();
        symlink(outside.0.join(&name), project.0.join(&name)).unwrap();
        let doc =
            format!(r"\documentclass{{article}}{cmd}\begin{{document}}Hello.\end{{document}}");
        let r = project.build("link.rv", &doc);
        assert!(
            !r.status.success()
                && String::from_utf8_lossy(&r.stderr).contains("inside the project directory")
        );
        assert!(!project.0.join("link.pdf").exists());
    }
}

#[test]
fn url_package_preserves_percent_escapes_and_hyperref_adds_only_requested_links() {
    let project = Project::new();
    let uri = "https://example.org/track_a?q=A%20B&dock=2#north";
    let body = format!(
        r"\documentclass{{article}}\usepackage{{url}}\begin{{document}}\url{{{uri}}}% comment
 Visible.\end{{document}}"
    );
    let check = project.build("url.rv", &body);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("url.pdf");
    assert!(pdf.contains(uri) && pdf.contains("Visible.") && !pdf.contains("/Subtype /Link"));
    let linked = body.replace(
        r"\begin{document}",
        r"\usepackage[colorlinks,urlcolor=red]{hyperref}\begin{document}\nolinkurl{local_id} ",
    );
    let check = project.build("url.rv", &linked);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("url.pdf");
    assert_eq!(pdf.matches("/Subtype /Link").count(), 1);
    assert!(pdf.contains(&format!("/URI ({uri})")) && pdf.contains("local_id"));
}

#[test]
fn wrapped_urls_preserve_the_visible_address_and_each_link_target() {
    let project = Project::new();
    let uri = "https://example.org/north_pier/archive/survey?season=early%20spring&dock=2#north";
    let source = format!(
        r"\documentclass{{article}}\usepackage[margin=220pt]{{geometry}}
\usepackage{{hyperref}}\pagestyle{{empty}}\begin{{document}}\url{{{uri}}}\end{{document}}"
    );
    let check = project.build("wrapped.tex", &source);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("wrapped.pdf");
    let annotations = pdf.matches("/Subtype /Link").count();
    assert!(annotations > 1);
    assert_eq!(pdf.matches(&format!("/URI ({uri})")).count(), annotations);
    let visible: String = pdf
        .lines()
        .filter_map(|line| line.split_once(" Tm (")?.1.strip_suffix(") Tj ET"))
        .collect();
    assert_eq!(visible, uri);

    let source = r"\documentclass{article}\usepackage{hyperref}\begin{document}
\href{https://example.org/q?x=A%20B&y=1#end}{Raw}
\href{https://example.org/q?x=A\%20B\&y=1\#end}{Escaped}\end{document}";
    let check = project.build("links.rv", source);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert_eq!(
        project
            .pdf("links.pdf")
            .matches("/URI (https://example.org/q?x=A%20B&y=1#end)")
            .count(),
        2
    );
}

#[test]
fn color_models_mix_and_restore_across_groups_math_and_links() {
    let project = Project::new();
    let doc = r"\documentclass{article}\usepackage{xcolor,amsmath}
\definecolor{ocean}{RGB}{0,64,128}
\usepackage[colorlinks,urlcolor=ocean]{hyperref}\begin{document}
{\color{ocean}Outer{\definecolor{ocean}{HTML}{FF0000}\textcolor{ocean}{Inner}}Back}
\textcolor{ocean}{Again} End.
\textcolor[rgb]{1,0,0}{\(\frac{1}{\sqrt{z}}\)}
\colorlet{blend}{red!50!blue}\textcolor{blend}{Mixed}
\textcolor[gray]{0.5}{Neutral}
\textcolor[cmyk]{1,0,0,0}{Cyan}
\href{https://example.org}{\textcolor{green}{Override}}
\end{document}";
    let check = project.build("color.tex", doc);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("color.pdf");
    let lines: Vec<_> = pdf.lines().collect();
    let preceding = |label: &str| {
        let i = lines
            .iter()
            .position(|l| l.contains(&format!("({label}) Tj")))
            .unwrap();
        lines[i - 2]
    };
    assert!(preceding("Inner").contains("1.0000 0.0000 0.0000 rg"));
    for word in ["Outer", "Back", "Again"] {
        assert!(preceding(word).contains("0.0000 0.2510 0.5020 rg"));
    }
    assert!(preceding("Mixed").contains("0.5020 0.0000 0.5020 rg"));
    assert!(preceding("Neutral").contains("0.5020 0.5020 0.5020 rg"));
    assert!(preceding("Cyan").contains("0.0000 1.0000 1.0000 rg"));
    assert!(preceding("Override").contains("0.0000 1.0000 0.0000 rg"));
    assert!(lines
        .windows(2)
        .any(|pair| pair[0].contains("1.0000 0.0000 0.0000 RG")
            && pair[1].starts_with("BT /Radical")));
}

#[test]
fn graphics_directories_and_bounding_boxes_work_together() {
    let project = Project::new();
    fs::create_dir(project.0.join("images")).unwrap();
    fs::write(
        project.0.join("images/patch.png"),
        include_bytes!("fixtures/documents/parts/signal.png"),
    )
    .unwrap();
    let doc = r"\documentclass{article}\usepackage{graphicx}\graphicspath{{missing/}{images}}
\begin{document}\includegraphics[width=60pt,height=18pt,keepaspectratio]{patch}\par
\includegraphics[height=18pt,width=60pt]{patch.png}\end{document}";
    let check = project.build("bounded.rv", doc);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("bounded.pdf");
    assert!(pdf.contains("26.899 0 0 17.933"));
    assert!(pdf.contains("59.776 0 0 17.933"));
    assert_eq!(pdf.matches("/Im0 Do").count(), 2);
}

#[test]
fn partial_table_rules_share_a_row_and_span_the_requested_columns() {
    let project = Project::new();
    let doc = r"\documentclass{article}\usepackage{booktabs}\begin{document}
\begin{tabular}{llll}A & B & C & D \\
\cmidrule[1pt](r{2pt}){1-1}\cmidrule[1pt](l{3pt}r){2-3}
E & F & G & H \\\end{tabular}\end{document}";
    let check = project.build("rules.tex", doc);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("rules.pdf");
    let lines = pdf
        .lines()
        .filter(|l| l.starts_with("q 0.996 w "))
        .map(|l| {
            let args: Vec<_> = l.split_whitespace().collect();
            (
                args[3].parse::<f64>().unwrap(),
                args[4].parse::<f64>().unwrap(),
                args[6].parse::<f64>().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 2);
    let (first, y, end) = lines[0];
    let (second, y2, last) = lines[1];
    assert_eq!(y, y2);
    assert!(first < text_origin(&pdf, "A").0 && end < second && second < text_origin(&pdf, "B").0);
    assert!((second - end - 5. * 72. / 72.27).abs() < 0.002);
    assert!(text_origin(&pdf, "C").0 < last && last < text_origin(&pdf, "D").0);
    assert!(text_origin(&pdf, "A").1 > y && y > text_origin(&pdf, "E").1);
}

#[test]
fn named_math_operators_are_upright_and_math_text_keeps_its_words() {
    let project = Project::new();
    let doc = r"\documentclass{article}\usepackage{amsmath}\DeclareMathOperator{\rank}{rank}
\begin{document}\[\rank(M)=\operatorname{dim}(V)\quad\text{between \textbf{high} and low}\]\end{document}";
    let check = project.build("operator.tex", doc);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let pdf = project.pdf("operator.pdf");
    for token in ["rank", "dim", "between ", " and low"] {
        assert!(
            pdf.lines()
                .any(|l| l.contains("/F1 ") && l.contains(&format!("({token}) Tj"))),
            "{token}"
        );
    }
    assert!(pdf
        .lines()
        .any(|l| l.contains("/F2 ") && l.contains("(high) Tj")));
    assert!(pdf
        .lines()
        .any(|l| l.contains("/F3 ") && l.contains("(M) Tj")));
}

#[test]
fn failed_package_commands_keep_the_previous_pdf() {
    let project = Project::new();
    let before =
        r"\documentclass{article}\usepackage{amsmath,xcolor,graphicx,geometry,booktabs,hyperref}";
    let build = |pre: &str, body: &str| {
        project.build(
            "saved.tex",
            &format!(r"{before}{pre}\begin{{document}}{body}\end{{document}}"),
        )
    };
    assert!(build("", "Good.").status.success());
    let previous = fs::read(project.0.join("saved.pdf")).unwrap();
    let nested = format!("{}x{}", r"\(\text{".repeat(75), r"}\)".repeat(75));
    for (pre, body, message) in [
        (r"\geometry{hmargin={1cm,2cm,3cm}}", "Good.", "dimension"),
        (r"\graphicspath{{../outside/}}", "Good.", "project-relative"),
        ("", r"\textcolor[rgb]{NaN,0,0}{X}", "color component"),
        ("", r"\textcolor{notDefined}{X}", "undefined color"),
        ("", r"\url{javascript:alert}", "hyperlink target"),
        (
            "",
            r"\begin{tabular}{l}\cmidrule{1-2}X\end{tabular}",
            "column range",
        ),
        (
            "",
            r"\includegraphics[width=1cm,keepaspectratio=maybe]{absent}",
            "keepaspectratio",
        ),
        ("", nested.as_str(), "nest"),
    ] {
        let result = build(pre, body);
        let err = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && err.contains(message),
            "{body}: {err}"
        );
        assert_eq!(fs::read(project.0.join("saved.pdf")).unwrap(), previous);
    }
}

#[test]
fn geometry_switches_reflow_text_and_restore_page_settings_without_empty_pages() {
    let p = Project::new();
    let source = r"\documentclass{article}\usepackage[a5paper,margin=20mm]{geometry}
\begin{document}\restoregeometry Alpha
\newgeometry{margin=60mm,top=20mm,bottom=20mm,landscape,letterpaper}
\savegeometry{narrow}Delta Echo Foxtrot Golf Hotel India Juliett Kilo
\newpage November
\newgeometry{left=10mm}Partial
\loadgeometry{narrow}Again
\restoregeometry AlphaRestored
\restoregeometry\end{document}";
    let result = p.build("geometry.rv", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = p.pdf("geometry.pdf");
    assert!(pdf.contains("/MediaBox [0 0 419.528 595.276]"));
    let mm = 72. / 25.4;
    assert_eq!(pdf.matches("/Type /Page /Parent").count(), 6);
    assert_eq!(
        text_origin(&pdf, "Alpha"),
        text_origin(&pdf, "AlphaRestored")
    );
    for word in ["November", "Again"] {
        assert!((text_origin(&pdf, word).0 - 60. * mm).abs() < 0.01);
    }
    assert!((text_origin(&pdf, "Partial").0 - 10. * mm).abs() < 0.01);
    let initial_top = text_origin(&pdf, "Alpha").1;
    let partial_top = text_origin(&pdf, "Partial").1;
    assert!((initial_top - partial_top - (210. * 0.12 - 20.) * mm).abs() < 0.01);
    let runs: Vec<_> = pdf
        .lines()
        .filter_map(|line| line.split_once(" Tm (")?.1.strip_suffix(") Tj ET"))
        .collect();
    let narrow = &runs[runs.iter().position(|s| s.starts_with("Delta")).unwrap()
        ..runs.iter().position(|s| *s == "November").unwrap()];
    assert!(narrow.len() >= 3);
    assert_eq!(
        narrow.join(" ").replace("- ", ""),
        "Delta Echo Foxtrot Golf Hotel India Juliett Kilo"
    );
}

#[test]
fn automatic_page_breaks_inherit_the_current_geometry_across_input_files() {
    let project = Project::new();
    let mut part = String::from(r"\newgeometry{left=30mm,right=20mm,top=90mm,bottom=95mm}");
    for line in 1..=18 {
        part.push_str(&format!(r"Reading{line}\par "));
    }
    fs::write(project.0.join("readings.tex"), part).unwrap();
    let source = r"\documentclass{article}\usepackage[a5paper,margin=18mm]{geometry}
\begin{document}Before\input{readings}\restoregeometry After\end{document}";
    let result = project.build("plate.rv", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("plate.pdf");
    let mm = 72. / 25.4;
    let mut tops = 1;
    let mut previous = f64::INFINITY;
    for line in 1..=18 {
        let (x, y) = text_origin(&pdf, &format!("Reading{line}"));
        assert!((x - 30. * mm).abs() < 0.001);
        assert!((95. * mm..=120. * mm).contains(&y));
        if y > previous {
            tops += 1;
        }
        previous = y;
    }
    assert!(tops >= 3);
    assert_eq!(pdf.matches("/Type /Page /Parent").count(), tops + 2);
    assert_eq!(text_origin(&pdf, "Before"), text_origin(&pdf, "After"));
}

#[test]
fn geometry_mirrors_the_active_margins_by_physical_page() {
    let p = Project::new();
    let source = r"\documentclass[twoside]{article}\usepackage[left=10mm,right=24mm]{geometry}
\begin{document}Odd\newpage Even\newgeometry{left=15mm,right=21mm}NextOdd\newpage NextEven\end{document}";
    let result = p.build("booklet.tex", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = p.pdf("booklet.pdf");
    for (word, mm) in [
        ("Odd", 10.),
        ("Even", 24.),
        ("NextOdd", 15.),
        ("NextEven", 21.),
    ] {
        assert!((text_origin(&pdf, word).0 - mm * 72. / 25.4).abs() < 0.001);
    }
}

#[test]
fn geometry_and_rotation_errors_preserve_the_previous_pdf() {
    let p = Project::new();
    fs::write(
        p.0.join("key.png"),
        include_bytes!("fixtures/documents/parts/signal.png"),
    )
    .unwrap();
    assert!(p.build("survey.tex", TEX).status.success());
    let old = fs::read(p.0.join("survey.pdf")).unwrap();
    for (body, expected) in [
        (r"\newgeometry{margin=6in}", "insufficient text area"),
        (r"\loadgeometry{absent}", "unknown saved geometry"),
        (
            r"\begin{minipage}{0.5\textwidth}\newgeometry{margin=10mm}\end{minipage}",
            "document-level",
        ),
        (r"\includegraphics[angle=NaN]{key}", "finite rotation angle"),
        (
            r"\includegraphics[origin=z,angle=90]{key}",
            "rotation origin",
        ),
        (
            r"\rotatebox{20}{Two\par paragraphs}",
            "requires inline text",
        ),
        (
            r"\includegraphics[angle=-90,height=40pt]{key}",
            "totalheight",
        ),
        (
            r"\includegraphics[height=12in,angle=90]{key}",
            "exceeds the available width",
        ),
    ] {
        let doc = format!(
            r"\documentclass{{article}}\usepackage{{graphicx,geometry}}\begin{{document}}{body}\end{{document}}"
        );
        let result = p.build("survey.tex", &doc);
        let diagnostic = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && diagnostic.contains(expected),
            "{body}: {diagnostic}"
        );
        assert_eq!(old, fs::read(p.0.join("survey.pdf")).unwrap());
    }
}

#[test]
fn rotated_text_tables_and_links_keep_their_reference_values_and_bounds() {
    let p = Project::new();
    let doc = r"\documentclass{article}\usepackage{graphicx,booktabs,hyperref}
\begin{document}Before \rotatebox{90}{\href{https://example.org/map}{\textbf{Northbound}}} after.
\par Nested \rotatebox{30}{\rotatebox{-30}{Section \ref{port}}} text.
\par \rotatebox[origin=c]{-90}{\begin{tabular}{lr}
\toprule Berth & \rotatebox{90}{Depth}\\\midrule Quay & \ref{port}\\
Jetty & \cite{pilot}\\\bottomrule\end{tabular}}
\section{Port}\label{port}
\(x_{\rotatebox{15}{dock}}\)
\begin{thebibliography}{1}\bibitem{pilot}Harbor pilot.\end{thebibliography}
\end{document}";
    let r = p.build("turns.rv", doc);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let pdf = p.pdf("turns.pdf");
    assert!(pdf.contains("(Section 1) Tj") && pdf.contains("([1]) Tj"));
    for label in ["Northbound", "Depth", "Quay", "Jetty", "dock"] {
        assert!(pdf.contains(&format!("({label}) Tj")));
    }
    assert_eq!(pdf.matches("/Subtype /Link").count(), 1);
    let (_, raw) = pdf.split_once("/Subtype /Link /Rect [").unwrap();
    let rect: Vec<f64> = raw
        .split(']')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect();
    let before = text_origin(&pdf, "Before ");
    let after = text_origin(&pdf, " after.");
    assert!((after.1 - before.1).abs() < 0.01);
    assert!(
        rect[0] > before.0 && rect[2] < after.0 + 4.,
        "{rect:?} between {before:?} and {after:?}"
    );
    assert!(rect[3] - rect[1] > 3. * (rect[2] - rect[0]) && (rect[1] - before.1).abs() < 0.1);
    assert!(!pdf.contains("/Subtype /Image"));
}

#[test]
fn rotated_table_is_measured_after_rotation() {
    let p = Project::new();
    let mut code = String::from(
        r"\documentclass{article}\usepackage[margin=160pt]{geometry}\usepackage{graphicx}\begin{document}",
    );
    let table = r"\begin{tabular}{lll}Observations from the quay & Observations from the quay & Observations from the quay\\\end{tabular}";
    code.push_str(&format!(r"\rotatebox{{90}}{{{table}}}\end{{document}}"));
    let r = p.build("wide.tex", &code);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let good = fs::read(p.0.join("wide.pdf")).unwrap();
    let r = p.build("wide.tex", &code.replace("{90}", "{0}"));
    assert!(!r.status.success());
    assert_eq!(good, fs::read(p.0.join("wide.pdf")).unwrap());
}

#[test]
fn jpeg_search_density_color_spaces_and_reuse_preserve_compressed_bytes() {
    let p = Project::new();
    fs::create_dir(p.0.join("images")).unwrap();
    let gray = include_bytes!("fixtures/images/gray.jpeg");
    let cmyk = include_bytes!("fixtures/images/cmyk.jpg");
    let rgb = include_bytes!("fixtures/documents/parts/channel-key.jpg");
    fs::write(p.0.join("images/target.jpeg"), gray).unwrap();
    fs::write(p.0.join("images/ink.JPG"), cmyk).unwrap();
    fs::write(p.0.join("images/bands.jpg"), rgb).unwrap();
    let source = r"\documentclass{article}\usepackage{graphicx}\graphicspath{{images/}}
\begin{document}\includegraphics{target}\par\includegraphics{target.jpeg}
\par\includegraphics{ink.JPG}\par\includegraphics[angle=90]{bands.jpg}\end{document}";
    let r = p.build("density.tex", source);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let pdf = p.pdf("density.pdf");
    assert_eq!(pdf.matches("/DCTDecode").count(), 3);
    for space in [
        "/DeviceGray",
        "/DeviceRGB",
        "/DeviceCMYK /Decode [1 0 1 0 1 0 1 0]",
    ] {
        assert!(pdf.contains(&format!("/Filter /DCTDecode /ColorSpace {space}")));
    }
    assert_eq!(pdf.matches("q 8.000 0 0 8.000").count(), 2);
    assert!(pdf.contains("0.000 72.000 -24.000 0.000"));
    let bytes = fs::read(p.0.join("density.pdf")).unwrap();
    for input in [gray.as_slice(), cmyk.as_slice(), rgb.as_slice()] {
        assert_eq!(
            bytes.windows(input.len()).filter(|w| *w == input).count(),
            1
        );
    }
    fs::write(p.0.join("images/bands.jpg"), &rgb[..rgb.len() / 2]).unwrap();
    let r = p.build("density.tex", source);
    assert!(!r.status.success() && String::from_utf8_lossy(&r.stderr).contains("bands.jpg"));
    assert_eq!(bytes, fs::read(p.0.join("density.pdf")).unwrap());
}

#[test]
fn vector_resources_retain_their_dimensions_and_survive_pdf_reimport() {
    let p = Project::new();
    fs::write(
        p.0.join("card.PDF"),
        include_bytes!("fixtures/documents/parts/pier-cards.pdf"),
    )
    .unwrap();
    fs::write(
        p.0.join("map.SVG"),
        include_bytes!("fixtures/documents/parts/inlet.svg"),
    )
    .unwrap();
    let source = r"\documentclass{article}\usepackage{graphicx}\pagestyle{empty}
\begin{document}\includegraphics{map.SVG}\par\includegraphics{card.PDF}
\par\includegraphics[page=2,angle=90]{card.PDF}\par\includegraphics[page=1]{card.PDF}\end{document}";
    let result = p.build("figures.rv", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = p.pdf("figures.pdf");
    assert!(fs::read(p.0.join("figures.pdf"))
        .unwrap()
        .starts_with(b"%PDF-1.5"));
    assert_eq!(pdf.matches("/Subtype /Form").count(), 3);
    assert!(!pdf.contains("/Subtype /Image"));
    assert!(pdf.contains("180.000 0 0 66.000")); // 240 by 88 CSS pixels
    assert!(pdf.contains("180.000 0 0 64.000")); // selected CropBox
    assert!(pdf.contains("0.000 180.000 -64.000 0.000")); // after intrinsic page rotation
    assert_eq!(pdf.matches("/Im1 Do").count(), 2);
    let result = p.build("outer.tex", r"\documentclass{article}\usepackage{graphicx}\begin{document}\includegraphics[width=100pt]{figures.pdf}\end{document}");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let reimported = p.pdf("outer.pdf");
    for label in ["ENTRANCE", "North pier", "South pier"] {
        assert_eq!(reimported.matches(label).count(), 1);
    }
    assert_eq!(reimported.matches("/Subtype /Form").count(), 4);
}

#[test]
fn vector_graphics_failures_preserve_the_last_pdf() {
    let p = Project::new();
    fs::write(
        p.0.join("cards.pdf"),
        include_bytes!("fixtures/documents/parts/pier-cards.pdf"),
    )
    .unwrap();
    fs::write(
        p.0.join("map.svg"),
        include_bytes!("fixtures/documents/parts/inlet.svg"),
    )
    .unwrap();
    fs::write(p.0.join("bad.pdf"), b"not a PDF").unwrap();
    let build = |graphic: &str| {
        p.build("map.tex", &format!(r"\documentclass{{article}}\usepackage{{graphicx}}\begin{{document}}\includegraphics{graphic}\end{{document}}"))
    };
    // Rebuilding an extensionless SVG with the document's basename must still select the SVG.
    assert!(build("{map}").status.success());
    let last = fs::read(p.0.join("map.pdf")).unwrap();
    assert!(build("{map}").status.success());
    assert_eq!(fs::read(p.0.join("map.pdf")).unwrap(), last);
    for (graphic, diagnostic) in [
        ("[page=0]{cards.pdf}", "positive PDF page number"),
        ("[page=3]{cards.pdf}", "page 3 does not exist"),
        ("[page=1]{map.svg}", "only supported for PDF"),
        ("{map.pdf}", "own output PDF"),
        ("{bad.pdf}", "cannot read PDF"),
    ] {
        let result = build(graphic);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(diagnostic),
            "{stderr}"
        );
        assert_eq!(fs::read(p.0.join("map.pdf")).unwrap(), last);
    }
    for (xml, diagnostic) in [
        ("<svg><path></svg>", "invalid SVG"),
        ("<svg><use href='outside.svg#node'/></svg>", "local #id"),
        (
            "<svg><use id='loop' href='#loop'/></svg>",
            "budget exceeded",
        ),
        (
            "<svg><image href='outside.png'/></svg>",
            "unsupported SVG element",
        ),
        (
            "<svg><rect fill='url(#gradient)'/></svg>",
            "unsupported SVG paint",
        ),
    ] {
        fs::write(p.0.join("bad.svg"), xml).unwrap();
        let result = build("{bad.svg}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(diagnostic),
            "{stderr}"
        );
        assert_eq!(fs::read(p.0.join("map.pdf")).unwrap(), last);
    }
}

#[test]
fn report_directories_captions_and_footnotes_resolve_in_one_build() {
    let project = Project::new();
    let doc = r"\documentclass{report}\usepackage{hyperref}
\begin{document}\pagenumbering{roman}\tableofcontents\listoffigures
\pagenumbering{arabic}\pdfbookmark[0]{Trailhead}{start}
\chapter{Distances}\label{start}\begin{figure}[H]North\caption[Profile]{Elevation profile}\label{fig:north}\end{figure}
Trail marker\footnote{Measured at dawn.} See Figure \ref{fig:north}.
\appendix\chapter{Map legend}\end{document}";
    for name in ["walk.tex", "walk.rv"] {
        let run = project.build(name, doc);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let pdf = project.pdf("walk.pdf");
        for expected in [
            "Contents",
            "List of Figures",
            "Profile",
            r"Elevation pro\227le", // fi ligature in the embedded face
            "Measured at dawn.",
            "/Title <FEFF0054007200610069006C0068006500610064>",
            "/Outlines",
            "/Dests",
            "1.1",
            "Map legend",
        ] {
            assert!(pdf.contains(expected), "{expected}");
        }
    }
}

#[test]
fn multirow_and_flexible_columns_keep_cell_text_in_order() {
    let project = Project::new();
    let doc = r"\documentclass{article}\usepackage{array,tabularx,multirow,adjustbox}
\begin{document}\begin{adjustbox}{minipage=220pt,center}
\setlength\extrarowheight{2pt}\begin{tabularx}{200pt}{|m{35pt}|X|}
\multirow{2}{*}{Water} & First reading at sunrise.\\
\cline{2-2} & Second reading at noon.\\
\multicolumn{2}{c}{Combined reading}\\\hline
\end{tabularx}\end{adjustbox}\end{document}";
    let result = project.build("gauge.rv", doc);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("gauge.pdf");
    for text in ["Water", "sunrise.", "noon.", "Combined reading"] {
        assert!(pdf.contains(text), "{text}");
    }
    assert!(pdf.contains(" re f"));
    assert_eq!(pdf.matches("/Type /Page ").count(), 1);
    let result = project.build("gauge.rv", &doc.replace("multirow{2}", "multirow{4}"));
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("span exceeds"));
    assert_eq!(project.pdf("gauge.pdf"), pdf);
}

#[test]
fn longtable_repeats_header_and_footer_and_keeps_final_row() {
    let project = Project::new();
    let rows = (1..=105)
        .map(|n| format!(r"Pass {n} & depth {}\\", n + 10))
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!(
        r"\documentclass{{article}}\usepackage{{longtable}}\begin{{document}}
\begin{{longtable}}{{|l|p{{85pt}}|}}
Opening & Depth\\\endfirsthead
Continued & Depth\\\endhead
More & below\\\endfoot
Final & measurement\\\endlastfoot
{rows}\end{{longtable}}\end{{document}}"
    );
    let result = project.build("depth.tex", &source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("depth.pdf");
    let pages = pdf.matches("/Type /Page ").count();
    assert!(pages >= 2);
    assert_eq!(pdf.matches("(Continued)").count(), pages - 1);
    assert_eq!(pdf.matches("(More)").count(), pages - 1);
    assert_eq!(pdf.matches("(Opening)").count(), 1);
    assert_eq!(pdf.matches("(Final)").count(), 1);
    assert!(pdf.contains("(Pass 105)"));
}

#[test]
fn listings_treat_tex_special_characters_as_literal_data() {
    let project = Project::new();
    let source = r"\documentclass{article}\usepackage{minted,dirtree}
\begin{document}\dirtree{.1 Orchard. .2 Plums.}
\begin{minted}[linenos,frame=lines]{java}
public int count = 6 % 4; // # and \unknown
\end{minted}
\begin{minted}{text}
a_b # literal
\end{minted}
\end{document}";
    let result = project.build("list.rv", source);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = project.pdf("list.pdf");
    for word in [
        "Orchard", "Plums", "public", "count", "unknown", "literal", "/Courier",
    ] {
        assert!(pdf.contains(word), "{word}");
    }
    assert!(!project
        .build("bad.tex", &source.replace("{java}", "{unknown}"))
        .status
        .success());
}

#[test]
fn conference_title_spans_two_columns_in_both_input_formats() {
    let project = Project::new();
    let doc = r"\documentclass[conference]{IEEEtran}\title{Contours}
\author{\IEEEauthorblockN{River Lab}\IEEEauthorblockA{Survey Unit}}
\begin{document}\maketitle\begin{abstract}Survey description.\end{abstract}
\begin{IEEEkeywords}contours\end{IEEEkeywords}
LeftMarker\newpage RightMarker\end{document}";
    let mut expected = None;
    for name in ["paper.tex", "paper.rv"] {
        let result = project.build(name, doc);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = fs::read(project.0.join("paper.pdf")).unwrap();
        let pdf = inspect_pdf(&bytes);
        assert_eq!(pdf.matches("/Type /Page ").count(), 1);
        for text in [
            "Contours",
            "River Lab",
            "Survey Unit",
            "Abstract",
            "Index Terms",
            "LeftMarker",
            "RightMarker",
        ] {
            assert!(pdf.contains(text), "{text}");
        }
        if let Some(first) = expected {
            assert_eq!(first, bytes);
        }
        expected = Some(bytes);
    }
}

#[test]
fn explicit_project_root_finds_shared_inputs_and_prefers_nearby_files() {
    let project = Project::new();
    let nested = project.0.join("edition");
    fs::create_dir(&nested).unwrap();
    fs::write(project.0.join("shared.tex"), "Shared text.").unwrap();
    fs::write(project.0.join("caption.tex"), "Other caption.").unwrap();
    fs::write(nested.join("caption.tex"), "Local caption.").unwrap();
    fs::write(nested.join("draft.rv"),b"\\documentclass{article}\\usepackage[latin1]{inputenc}\\begin{document}Caf\xe9. \\input{shared} \\input{caption}\\end{document}").unwrap();
    let build = |root: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
            .env("PATH", "")
            .arg("build")
            .arg("--project-root")
            .arg(root)
            .arg(nested.join("draft.rv"))
            .output()
            .unwrap()
    };
    assert!(!build(&nested).status.success());
    assert!(build(&project.0).status.success());
    let pdf = project.pdf("edition/draft.pdf");
    assert!(pdf.contains(r"Caf\351"));
    assert!(pdf.contains("Shared text."));
    assert!(pdf.contains("Local caption."));
    assert!(!pdf.contains("Other caption."));
    let outside = Project::new();
    let error = build(&outside.0);
    assert!(!error.status.success());
    assert!(String::from_utf8_lossy(&error.stderr).contains("contain the main document"));
}

#[test]
fn author_year_citations_decode_bibliography_accents() {
    let project = Project::new();
    fs::write(
        project.0.join("trees.bib"),
        r#"@book{oak, author={Ren{\'e} Vale}, title={Branch angles}, year={2021}}\n@book{elm,author={Ren{\'e} Vale}, title={Leaf sizes}, year={2021}}"#,
    )
    .unwrap();
    let doc = r"\documentclass{article}\usepackage{natbib}\begin{document}Result \citep{oak,elm}.\bibliographystyle{apalike}\bibliography{trees}\end{document}";
    let run = project.build("trees.rv", doc);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let pdf = project.pdf("trees.pdf");
    assert!(pdf.contains("Vale, 2021a"));
    assert!(pdf.contains("Vale, 2021b"));
    assert!(pdf.contains("Branch angles"));
    assert!(pdf.contains(r"Ren\351"));
}

#[test]
fn build_and_check_enforce_the_project_pin_for_both_formats() {
    let project = Project::new();
    let edition = project.0.join("edition");
    fs::create_dir(&edition).unwrap();
    fs::write(project.0.join(".git"), "repository boundary").unwrap();
    let pin = project.0.join(".rahul-tex-version");
    let version = env!("CARGO_PKG_VERSION");
    for ext in ["tex", "rv"] {
        let main = edition.join(format!("report.{ext}"));
        let pdf = main.with_extension("pdf");
        fs::write(&main, TEX).unwrap();
        let run = |command: &str, args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
                .env("PATH", "")
                .arg(command)
                .args(args)
                .arg(&main)
                .output()
                .unwrap()
        };
        fs::write(&pin, format!("\u{feff}{version}\r\n")).unwrap();
        assert!(run("build", &[]).status.success());
        let good = fs::read(&pdf).unwrap();
        let checked = run("check", &["--json"]);
        assert!(checked.status.success());
        assert!(String::from_utf8(checked.stdout)
            .unwrap()
            .contains(".rahul-tex-version"));
        fs::write(&pin, "999.0.0").unwrap();
        for cmd in ["build", "check"] {
            let result = run(cmd, &["--json"]);
            assert_eq!(result.status.code(), Some(1));
            assert!(result.stderr.is_empty());
            let json = String::from_utf8(result.stdout).unwrap();
            for field in [
                r#""ok":false"#,
                r#""pdf":null"#,
                r#""category":"version""#,
                r#""line":1,"column":1"#,
                ".rahul-tex-version",
                "999.0.0",
                version,
            ] {
                assert!(json.contains(field), "{json}");
            }
            let plain = run(cmd, &[]);
            assert_eq!(plain.status.code(), Some(1));
            assert!(String::from_utf8(plain.stderr)
                .unwrap()
                .contains(".rahul-tex-version:1:1:"));
            assert_eq!(fs::read(&pdf).unwrap(), good);
        }
        // An explicit root bounds discovery. A nearer pin wins inside a larger project.
        assert!(run("check", &["--project-root", edition.to_str().unwrap()])
            .status
            .success());
        let nearer = edition.join(".rahul-tex-version");
        fs::write(&nearer, version).unwrap();
        assert!(
            run("check", &["--project-root", project.0.to_str().unwrap()])
                .status
                .success()
        );
        fs::remove_file(&nearer).unwrap();
    }
}

#[test]
fn version_lookup_stops_at_git_and_reports_invalid_pins() {
    let project = Project::new();
    fs::write(project.0.join(".rahul-tex-version"), "999.0.0").unwrap();
    let nested = project.0.join("nested");
    fs::create_dir(&nested).unwrap();
    fs::create_dir(nested.join(".git")).unwrap();
    let main = nested.join("main.rv");
    fs::write(&main, RV).unwrap();
    let check = || {
        Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
            .arg("check")
            .arg(&main)
            .output()
            .unwrap()
    };
    assert!(check().status.success());
    let pin = nested.join(".rahul-tex-version");
    for bad in [b"".as_slice(), b"1.0.0\n2.0.0", b"^0.1.0", &[0xff]] {
        fs::write(&pin, bad).unwrap();
        let result = check();
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8(result.stderr)
            .unwrap()
            .contains("one exact Rahul TeX version"));
    }
    fs::write(&pin, vec![b' '; 4097]).unwrap();
    assert_eq!(check().status.code(), Some(1));
    fs::remove_file(&pin).unwrap();
    fs::create_dir(pin).unwrap();
    assert_eq!(check().status.code(), Some(1));
}

#[test]
fn check_validates_both_source_formats_without_touching_output() {
    let project = Project::new();
    for (file, source) in [("notes.tex", TEX), ("notes.rv", RV)] {
        fs::write(project.0.join(file), source).unwrap();
        let invoke = || {
            Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
                .current_dir(&project.0)
                .args(["check", "--project-root", ".", "--json", file])
                .env("PATH", "")
                .output()
                .unwrap()
        };
        let good = invoke();
        assert!(good.status.success());
        assert!(good.stderr.is_empty());
        let expected =
            format!("{{\"ok\":true,\"pdf\":null,\"inputs\":[\"{file}\"],\"diagnostics\":[]}}\n");
        assert_eq!(String::from_utf8(good.stdout).unwrap(), expected);
        let pdf = project.0.join("notes.pdf");
        assert!(!pdf.exists());
        fs::write(&pdf, b"previous output").unwrap();
        assert!(invoke().status.success());
        fs::write(
            project.0.join(file),
            source.replace(r"\section*", r"\unknown"),
        )
        .unwrap();
        let bad = invoke();
        assert_eq!(bad.status.code(), Some(1));
        let report = String::from_utf8(bad.stdout).unwrap();
        assert!(report.contains(r#""category":"source""#));
        assert!(report.contains(r#""line":4,"column":1"#));
        assert!(report.contains(r"unsupported command \\unknown"));
        assert_eq!(fs::read(&pdf).unwrap(), b"previous output");
        fs::remove_file(pdf).unwrap();
    }
}

#[test]
fn editor_build_returns_the_written_path_and_check_reports_layout_errors() {
    let project = Project::new();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
            .current_dir(&project.0)
            .args(args)
            .env("PATH", "")
            .output()
            .unwrap()
    };
    fs::write(project.0.join("-entry.rv"), TEX).unwrap();
    let result = cli(&["build", "--json", "--", "-entry.rv"]);
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains(r#""pdf":"-entry.pdf""#));
    let bytes = fs::read(project.0.join("-entry.pdf")).unwrap();
    fs::write(project.0.join("-entry.rv"),r"\documentclass{article}\begin{document}\begin{tabular}{l}AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\end{tabular}\end{document}").unwrap();
    let fail = cli(&["check", "--json", "--", "-entry.rv"]);
    assert_eq!(fail.status.code(), Some(1));
    assert!(String::from_utf8(fail.stdout)
        .unwrap()
        .contains(r#""category":"layout""#));
    assert_eq!(bytes, fs::read(project.0.join("-entry.pdf")).unwrap());
    assert_eq!(cli(&["check", "--json"]).status.code(), Some(2));
}
fn text_pages(pdf: &str) -> Vec<&str> {
    pdf.split(" 0 obj\n")
        .filter(|object| object.contains(" Tm ("))
        .collect()
}

#[test]
fn chapter_layout_uses_the_class_size_leading_and_actual_page_height() {
    let project = Project::new();
    for (size, stretch, huge_skip) in [(10, 1., 30.), (12, 1.25, 30.)] {
        let source = format!(
            r"\documentclass[{size}pt,a4paper]{{report}}
\usepackage[margin=1in]{{geometry}}\usepackage{{parskip}}\setstretch{{{stretch}}}
\title{{\Large North\\South}}\author{{Survey team}}\date{{Autumn}}
\begin{{document}}\maketitle\chapter*{{Preface}}First sentence.\end{{document}}"
        );
        let mut results = Vec::new();
        for ext in ["tex", "rv"] {
            let run = project.build(&format!("atlas.{ext}"), &source);
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
            results.push(fs::read(project.0.join("atlas.pdf")).unwrap());
        }
        assert_eq!(results[0], results[1]);
        let pdf = inspect_pdf(&results[0]);
        let pages = text_pages(&pdf);
        assert_eq!(pages.len(), 2);
        assert!(!pages[0].contains(" Tm (1)"));
        assert!(pages[1].contains(" Tm (1)"));
        let pt = 72. / 72.27;
        let cover = text_origin(pages[0], "North").1;
        assert!((300.0..600.0).contains(&cover));
        let title_skip = if size == 10 { 18. } else { 22. };
        assert!(
            (cover - text_origin(pages[0], "South").1 - title_skip * stretch * pt).abs() < 0.01
        );
        let normal_skip = if size == 10 { 12. } else { 14.5 };
        let heading = text_origin(pages[1], "Preface");
        assert!((heading.0 - 72.).abs() < 0.01);
        let offset = (f64::from(size) + 50. + normal_skip / 2. + huge_skip * stretch) * pt;
        assert!((841.89 - 72. - heading.1 - offset).abs() < 0.01);
        let gap = heading.1 - text_origin(pages[1], "First sentence.").1;
        assert!((gap - (40. + normal_skip / 2. + normal_skip * stretch) * pt).abs() < 0.01);
    }
}

#[test]
fn directories_separate_numbers_short_titles_leaders_and_page_links() {
    let p = Project::new();
    let source = r"\documentclass[12pt]{book}\usepackage{hyperref}
\begin{document}\tableofcontents\listoftables\chapter[Short]{Long heading}
\section{Shore}\subsection{Tide}\begin{table}[H]Measurements\caption[Depth]{Depth in metres}\end{table}
\end{document}";
    assert!(p.build("coast.rv", source).status.success());
    let pdf = p.pdf("coast.pdf");
    let pages = text_pages(&pdf);
    let toc = pages
        .iter()
        .find(|page| page.contains(" Tm (Contents)"))
        .unwrap();
    let a = text_origin(toc, "Short").0;
    let b = text_origin(toc, "Shore").0;
    let c = text_origin(toc, "Tide").0;
    assert!(a < b && b < c);
    assert!(toc.contains(" Tm (1.1)") && toc.contains(" Tm (.)") && !toc.contains("Long heading"));
    let list = pages
        .iter()
        .find(|page| page.contains(" Tm (List of Tables)"))
        .unwrap();
    assert!(list.contains(" Tm (1.1)") && list.contains(" Tm (Depth)"));
    assert!(!list.contains("Table 1.1:") && pdf.contains("/Subtype /Link"));
}

#[test]
fn headings_stay_with_text_and_longtables_use_the_space_left_on_a_page() {
    let p = Project::new();
    let source = r"\documentclass[10pt,letterpaper]{article}
\usepackage[top=4.5in,bottom=4.5in]{geometry}
\begin{document}Opening\par\vspace{100pt}\section*{Landmarks}Following.\end{document}";
    assert!(p.build("marks.tex", source).status.success());
    let pdf = p.pdf("marks.pdf");
    let pages = text_pages(&pdf);
    assert_eq!(pages.len(), 2);
    assert!(
        !pages[0].contains("Landmarks")
            && pages[1].contains("Landmarks")
            && pages[1].contains("Following.")
    );
    // Vary the remaining height so that the heading, or only one line after
    // the heading, would fit at the bottom of the opening page.
    for gap in (38..104).step_by(4) {
        let source = format!(
            r"\documentclass[10pt,letterpaper]{{article}}
\usepackage[left=3.5in,right=3.5in,top=4.5in,bottom=4.5in]{{geometry}}
\begin{{document}}Opening\par\vspace{{{gap}pt}}\section*{{Landmarks}}
\texttt{{AAAAAAAAAAAA BBBBBBBBBBBB CCCCCCCCCCCC}}\end{{document}}"
        );
        assert!(p.build("marks.tex", &source).status.success());
        let pdf = p.pdf("marks.pdf");
        let pages = text_pages(&pdf);
        let heading = pages
            .iter()
            .find(|page| page.contains("Landmarks"))
            .unwrap();
        assert!(
            heading.contains("AAAAAAAAAAAA") && heading.contains("BBBBBBBBBBBB"),
            "gap {gap}"
        );
    }
    let rows: String = (0..36).map(|i| format!("Layer {i}\\\\\n")).collect();
    let table = format!(
        r"\documentclass[10pt,letterpaper]{{article}}\usepackage{{longtable}}
\usepackage[top=4in,bottom=4in]{{geometry}}
\begin{{document}}Opening\\Next\\Third\\Fourth
\begin{{longtable}}{{l}}\hline First head\\\endfirsthead Later head\\\endhead
More\\\endfoot Done\\\endlastfoot {rows}\end{{longtable}}\end{{document}}"
    );
    assert!(p.build("layers.rv", &table).status.success());
    let pdf = p.pdf("layers.pdf");
    let pages = text_pages(&pdf);
    assert!(pages.len() > 1 && pages[0].contains("Opening") && pages[0].contains("(Layer 0)"));
    assert!(pages[0].contains("First head") && pages[0].contains("More"));
    assert!(pages[1].contains("Later head") && pages.last().unwrap().contains("Done"));
    for n in 0..36 {
        assert_eq!(pdf.matches(&format!(" Tm (Layer {n})")).count(), 1);
    }
}

#[test]
fn punctuation_glue_and_fixed_width_cells_follow_the_surrounding_type() {
    let p = Project::new();
    let source = r"\documentclass[12pt,notitlepage]{report}\usepackage{parskip}
\title{Log}\begin{document}\maketitle
Mild. \textbf{Wide}\\Mild.\ \textbf{Normal}
\begin{tabular}{|p{32pt}|}\hline\textbf{Portability}\\\hline
Up down up down\\\hline Last\\\hline\end{tabular}\end{document}";
    assert!(p.build("cells.rv", source).status.success());
    let pdf = p.pdf("cells.pdf");
    assert_eq!(text_pages(&pdf).len(), 1);
    let extra = text_origin(&pdf, "Wide").0 - text_origin(&pdf, "Normal").0;
    assert!((1.2..1.4).contains(&extra), "sentence glue {extra}");
    assert!(pdf.contains(" Tm (Portability)"));
    assert!(pdf.contains("LMRoman12-Regular"));
    let gap = text_origin(&pdf, "down").1 - text_origin(&pdf, "Last").1;
    assert!(gap >= 14.4, "final cell baseline gap {gap}");
}
#[test]
fn spanning_cells_override_the_vertical_rules_for_their_own_row() {
    let p = Project::new();
    for (alignment, extra_rules) in [("r", 0), ("|c", 1), ("l|", 1), ("|c|", 2)] {
        let doc = format!(
            r"\documentclass{{article}}\begin{{document}}
\begin{{tabular}}{{|l|r|}}North & East\\\multicolumn{{2}}{{{alignment}}}{{Both}}\\
South & West\end{{tabular}}\end{{document}}"
        );
        assert!(p.build("bearings.tex", &doc).status.success());
        assert_eq!(
            p.pdf("bearings.pdf").matches(" re f Q").count(),
            6 + extra_rules
        );
    }
}

#[test]
fn paragraph_ending_style_sets_the_distance_between_baselines() {
    let project = Project::new();
    for (source, skip) in [
        (r"{\Large Quartz}\par", 12.),
        (r"{\Large Quartz\par}", 18.),
        (r"{\footnotesize Quartz\par}", 9.5),
    ] {
        let doc = format!(
            r"\documentclass[10pt]{{article}}\usepackage{{lmodern}}\setstretch{{1.15}}
\begin{{document}}Start\par {source} End\end{{document}}"
        );
        let run = project.build("sizes.rv", &doc);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let pdf = project.pdf("sizes.pdf");
        let delta = text_origin(&pdf, "Start").1 - text_origin(&pdf, "Quartz").1;
        assert!((delta - skip * 1.15 * 72. / 72.27).abs() < 0.01, "{delta}");
    }
}

#[test]
fn centered_figures_preserve_literal_lines_and_their_number_column() {
    let project = Project::new();
    let run = project.build(
        "listing.tex",
        r"\documentclass{article}
\usepackage[margin=3.5in]{geometry}\usepackage{minted,float}
\begin{document}\begin{figure}[H]\centering
\begin{minted}[linenos,frame=lines]{text}
Red
  Green

Blue line extending beyond the text measure with its spaces intact
\end{minted}
\end{figure}\end{document}",
    );
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let pdf = project.pdf("listing.pdf");
    let (x, y) = text_origin(&pdf, "Red");
    let (green, next) = text_origin(&pdf, "  Green");
    let (blue, last) = text_origin(
        &pdf,
        "Blue line extending beyond the text measure with its spaces intact",
    );
    assert_eq!((x, green, blue), (252., 252., 252.));
    let (number, blank) = text_origin(&pdf, "3");
    assert!(number < x && (y - next - (next - blank)).abs() < 0.01);
    assert!((next - blank - (blank - last)).abs() < 0.01);
}

#[test]
fn author_year_bibliographies_hang_continuation_lines() {
    let project = Project::new();
    fs::write(project.0.join("waves.bib"), r"@book{dune,author={Elm},title={Observations from a very long walk along the sand dunes in the morning and evening},year={2003}}").unwrap();
    let run = project.build(
        "waves.rv",
        r"\documentclass[12pt]{report}
\usepackage[left=1in,right=5in]{geometry}\usepackage{natbib}
\begin{document}\nocite{dune}\bibliographystyle{apalike}\bibliography{waves}\end{document}",
    );
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let pdf = project.pdf("waves.pdf");
    assert_eq!(text_origin(&pdf, "Elm. ").0, 72.);
    let indent = 72. + 12. * 72. / 72.27 * 0.979154;
    assert!(pdf
        .lines()
        .any(|l| l.contains(&format!("1 0 0 1 {indent:.3} "))));
}

#[test]
fn short_longtable_captions_center_on_the_table() {
    let project = Project::new();
    let doc = r"\documentclass{article}\usepackage[margin=1in]{geometry}\usepackage{longtable}
\begin{document}\begin{longtable}{p{3in}}\hline Reeds\\\hline
\caption{Wetlands}\end{longtable}\end{document}";
    assert!(project.build("reed.rv", doc).status.success());
    let pdf = project.pdf("reed.pdf");
    let (left, row) = text_origin(&pdf, "Reeds");
    let (caption, baseline) = text_origin(&pdf, "Table 1: Wetlands");
    assert!(caption > left + 40. && baseline < row);
}

#[test]
fn opentype_fonts_shape_and_embed_selectable_clusters_in_both_containers() {
    for (ext, data, subtype) in [
        (
            "ttf",
            include_bytes!("fixtures/fonts/probe.ttf").as_slice(),
            "/CIDFontType2",
        ),
        (
            "otf",
            include_bytes!("fixtures/fonts/probe.otf").as_slice(),
            "/CIDFontType0",
        ),
    ] {
        let project = Project::new();
        fs::write(project.0.join(format!("probe.{ext}")), data).unwrap();
        let source = format!(
            r"\documentclass{{article}}\usepackage{{fontspec}}\setmainfont{{probe.{ext}}}\begin{{document}}fi ببب\end{{document}}"
        );
        let mut last = None;
        for source_ext in ["tex", "rv"] {
            let output = project.build(&format!("main.{source_ext}"), &source);
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let bytes = fs::read(project.0.join("main.pdf")).unwrap();
            let pdf = inspect_pdf(&bytes);
            assert!(
                pdf.contains(subtype) && pdf.contains("/Identity-H") && pdf.contains("/ToUnicode")
            );
            assert!(
                pdf.contains("<0001> <00660069>"),
                "fi should be a single selectable ligature"
            );
            assert_eq!(pdf.matches("> <0628>").count(), 3);
            // Each Arabic letter takes a different contextual form. Visual order
            // is final, medial, initial. The fixture advances are 525, 500, 475.
            assert!(pdf.contains("/W [0 [300 425 525 500 475]]"), "{pdf}");
            assert_eq!(pdf.matches("> Tj").count(), 4);
            if let Some(last) = last {
                assert_eq!(last, bytes);
            }
            last = Some(bytes);
        }
        let invalid = project.build("main.rv", &source.replace("fi ببب", "Ω"));
        assert!(!invalid.status.success());
        assert!(String::from_utf8_lossy(&invalid.stderr).contains("lacks a glyph"));
        assert_eq!(last.unwrap(), fs::read(project.0.join("main.pdf")).unwrap());
        let output = Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
            .args(["check", "--json"])
            .arg(project.0.join("main.tex"))
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("probe.{ext}")));
    }
}

#[test]
fn macro_arguments_conditionals_and_class_cycles_report_source_errors() {
    let project = Project::new();
    let doc = r"\documentclass{article}\def\pair(#1,#2){#2/#1}\def\n{4}
\newenvironment{entry}[1][normal]{#1: }{.}
\begin{document}\begin{entry}\ifnum\n>3 \pair({a,b},c)\else\undefined\fi\end{entry}
\begin{entry}[alt]\ifnum 2<1 Bad\else\ifnum 2=2 Good\else Bad\fi\fi\end{entry}\end{document}";
    for ext in ["tex", "rv"] {
        let r = project.build(&format!("main.{ext}"), doc);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        let pdf = project.pdf("main.pdf");
        assert!(
            pdf.contains("normal: c/a,b.") && pdf.contains("alt: Good."),
            "{pdf}"
        );
    }
    let previous = fs::read(project.0.join("main.pdf")).unwrap();
    for (source, message) in [
        (doc.replace(r"\pair({a,b},c)", r"\pair(a)"), "delimiter"),
        (doc.replace(r"\def\n{4}", r"\def\n{abc}"), "integer"),
        (doc.replace(r"\def\n{4}", r"\def\n#2{abc}"), "consecutive"),
        (doc.replace(r"\end{entry}", r"\end{bad}"), "unexpected end"),
    ] {
        let output = project.build("main.tex", &source);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read(project.0.join("main.pdf")).unwrap(), previous);
    }
    fs::write(
        project.0.join("loop.cls"),
        r"\ProvidesClass{loop}\LoadClass{loop}",
    )
    .unwrap();
    let output = project.build("main.rv", &doc.replace("{article}", "{loop}"));
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("input cycle"));
}

#[test]
fn pdf_information_strings_are_escaped_and_the_compiler_owns_provenance() {
    let project = Project::new();
    let doc = r"\documentclass{article}\pdfinfo{/Subject (A \(test\)) /Keywords (x,y)}\begin{document}Body\end{document}";
    assert!(project.build("main.rv", doc).status.success());
    assert!(project
        .pdf("main.pdf")
        .contains("/Subject <FEFF00410020002800740065007300740029>"));
    assert!(project
        .pdf("main.pdf")
        .contains("/Keywords <FEFF0078002C0079>"));
    let invalid = project.build("main.rv", &doc.replace("/Subject", "/Producer"));
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("/Producer"));
}

#[test]
fn page_references_follow_automatic_breaks_and_fail_cleanly_for_missing_labels() {
    let project = Project::new();
    let body = "A survey paragraph with a unique reading.\\par\n".repeat(2400);
    let doc = format!(
        r"\documentclass{{article}}\begin{{document}}See final page \pageref{{last}}.\par {body}End\label{{last}}.\end{{document}}"
    );
    let r = project.build("pages.tex", &doc);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let bytes = fs::read(project.0.join("pages.pdf")).unwrap();
    let pdf = inspect_pdf(&bytes);
    let count: usize = pdf
        .split("/Count ")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(count > 50);
    assert!(pdf.contains(&format!("See final page {count}.")));
    let wrong = project.build("pages.tex", &doc.replace(r"\label{last}", r"\label{other}"));
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("unresolved page reference last"));
    assert_eq!(bytes, fs::read(project.0.join("pages.pdf")).unwrap());
}

#[test]
fn icon_package_declarations_and_project_styles_work_without_downloads() {
    let p = Project::new();
    let doc =
        r"\documentclass{article}\usepackage{fontawesome5}\begin{document}Plain\end{document}";
    assert!(p.build("note.tex", doc).status.success());
    let old = fs::read(p.0.join("note.pdf")).unwrap();
    for (bad, message) in [
        (
            doc.replace(r"\usepackage{fontawesome5}", "")
                .replace("Plain", r"\faPhone"),
            "unsupported command",
        ),
        (
            doc.replace("Plain", r"\faIcon[invalid]{field}"),
            "unsupported fontawesome5 style",
        ),
    ] {
        let result = p.build("note.tex", &bad);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains(message));
        assert_eq!(old, fs::read(p.0.join("note.pdf")).unwrap());
    }
    fs::write(
        p.0.join("fontawesome5.sty"),
        r"\ProvidesPackage{fontawesome5}\newcommand{\faField}{Local label}",
    )
    .unwrap();
    assert!(p
        .build("note.tex", &doc.replace("Plain", r"\faField"))
        .status
        .success());
    assert!(p.pdf("note.pdf").contains("Local label"));
}

#[test]
fn registry_options_override_environment_for_build_and_check() {
    let project = Project::new();
    for source in ["sample.tex", "sample.rv"] {
        let path = project.0.join(source);
        fs::write(
            &path,
            r"\documentclass{article}\begin{document}Sample\end{document}",
        )
        .unwrap();
        for command in ["build", "check"] {
            let invoke = |flags: &[&str]| {
                Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
                    .env("RAHUL_TEX_REGISTRIES", "https://a.test,http://invalid.test")
                    .args([command, "--json"])
                    .args(flags)
                    .arg("--")
                    .arg(&path)
                    .output()
                    .unwrap()
            };
            let ok = invoke(&[
                "--registry",
                "https://mirror-one.test/CTAN",
                "--registry",
                "https://mirror-two.test",
            ]);
            assert!(ok.status.success());
            let saved = fs::read(path.with_extension("pdf")).unwrap();
            let failure = invoke(&[]);
            assert_eq!(failure.status.code(), Some(1));
            let message = String::from_utf8(failure.stdout).unwrap();
            assert!(
                message.contains("\"category\":\"configuration\"")
                    && message.contains("HTTPS CTAN registry root")
            );
            assert_eq!(fs::read(path.with_extension("pdf")).unwrap(), saved);
        }
    }
}

#[test]
fn graphics_are_tracked_and_decoded_once_across_layout_passes() {
    let project = Project::new();
    let figure = project.0.join("two-pixels.eps");
    let original = include_bytes!("fixtures/two-pixels.eps");
    let source = r"\documentclass{article}\usepackage{graphicx}
\begin{document}Page \pageref{end}.\par\includegraphics{two-pixels}
\newpage\section{Other}\label{end}\includegraphics{two-pixels.eps}\end{document}";
    for ext in ["tex", "rv"] {
        fs::write(&figure, original).unwrap();
        let entry = project.0.join(format!("main.{ext}"));
        fs::write(&entry, source).unwrap();
        let run = |kind: &str| {
            let result = Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
                .args([kind, "--json"])
                .arg(&entry)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stdout)
            );
            let warnings = String::from_utf8_lossy(&result.stderr);
            assert_eq!(warnings.matches("using embedded TIFF preview").count(), 1);
            assert_eq!(
                String::from_utf8_lossy(&result.stdout)
                    .matches("two-pixels.eps")
                    .count(),
                1
            );
        };
        run("check");
        run("build");
        let pdf = project.0.join("main.pdf");
        let first = fs::read(&pdf).unwrap();
        let mut changed = original.to_vec();
        *changed.last_mut().unwrap() = 45;
        fs::write(&figure, changed).unwrap();
        run("build");
        assert_ne!(first, fs::read(pdf).unwrap());
    }
}

#[test]
fn main_document_size_boundary_applies_to_build_and_check() {
    let project = Project::new();
    let limit = 16 * 1024 * 1024;
    let mut bytes = TEX.as_bytes().to_vec();
    bytes.extend_from_slice(b"\n%");
    bytes.resize(limit, b'x');
    for name in ["main.tex", "main.rv"] {
        let entry = project.0.join(name);
        fs::write(&entry, &bytes).unwrap();
        let run = |kind: &str| {
            Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
                .args([kind, "--json"])
                .arg(&entry)
                .output()
                .unwrap()
        };
        assert!(run("check").status.success());
        assert!(run("build").status.success());
        let pdf = project.0.join("main.pdf");
        let previous = fs::read(&pdf).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&entry)
            .unwrap()
            .set_len(limit as u64 + 1)
            .unwrap();
        for command in ["check", "build"] {
            let result = run(command);
            assert_eq!(result.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&result.stdout).contains("main document exceeds 16 MiB")
            );
        }
        assert_eq!(fs::read(pdf).unwrap(), previous);
    }
}
