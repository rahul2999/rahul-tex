use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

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
    let pdf = fs::read_to_string(project.0.join("hello.pdf")).unwrap();
    assert_eq!(
        pdf,
        fs::read_to_string(project.0.join("other.pdf")).unwrap()
    );
    assert!(pdf.starts_with("%PDF-1.4"));
    assert!(pdf.contains("(Hello, Rahul TeX) Tj"));
    assert!(pdf.contains("(.rv) Tj"));
    assert!(pdf.contains("(2) Tj"));
    let start: usize = pdf
        .split("startxref\n")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut entries = pdf[start..].lines();
    assert_eq!(entries.next(), Some("xref"));
    let count: usize = entries
        .next()
        .unwrap()
        .strip_prefix("0 ")
        .unwrap()
        .parse()
        .unwrap();
    entries.next();
    for id in 1..count {
        let offset: usize = entries.next().unwrap()[..10].parse().unwrap();
        assert!(pdf[offset..].starts_with(&format!("{id} 0 obj\n")));
    }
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
    let pdf = fs::read_to_string(project.0.join("résumé.pdf")).unwrap();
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
        TEX.replace("article", "book"),
        TEX.replace("Hello", "Héllo"),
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
    let pdf = fs::read_to_string(project.0.join("long.pdf")).unwrap();
    assert!(pdf.matches("/Type /Page ").count() > 1);
    assert_eq!(pdf.matches("several").count(), 2500);
}

#[test]
fn rejects_unknown_source_extension() {
    let project = Project::new();
    let result = project.build("hello.txt", TEX);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("expected a .tex or .rv source"));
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
        let pdf = fs::read_to_string(project.0.join("weather.pdf")).unwrap();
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
    let pdf = fs::read_to_string(project.0.join("notes.pdf")).unwrap();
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
    let pdf = fs::read_to_string(project.0.join("weather.pdf")).unwrap();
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
    let pdf = fs::read_to_string(project.0.join("links.pdf")).unwrap();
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
    let pdf = fs::read_to_string(project.0.join("spacing.pdf")).unwrap();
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
    let bytes = &builds[0];
    let pdf = String::from_utf8_lossy(bytes);
    assert!(pdf.contains("/BaseFont /LMRoman10-Regular"));
    assert!(pdf.contains("/BaseFont /LMRoman12-Bold"));
    assert!(!pdf.contains("/BaseFont /LMRoman10-Italic"));
    assert_eq!(pdf.matches("/FontFile ").count(), 2);
    let offset: usize = pdf
        .rsplit_once("startxref\n")
        .unwrap()
        .1
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut lines = std::str::from_utf8(&bytes[offset..]).unwrap().lines();
    assert_eq!(lines.next(), Some("xref"));
    let count: usize = lines
        .next()
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap()
        .parse()
        .unwrap();
    lines.next();
    for id in 1..count {
        let offset: usize = lines.next().unwrap()[..10].parse().unwrap();
        assert!(bytes[offset..].starts_with(format!("{id} 0 obj\n").as_bytes()));
    }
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
    let bytes = fs::read(project.0.join("sheet.pdf")).unwrap();
    let pdf = String::from_utf8_lossy(&bytes);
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
    let pdf = fs::read_to_string(project.0.join("bays.pdf")).unwrap();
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
    let pdf = fs::read_to_string(project.0.join("boxes.pdf")).unwrap();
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
        let pdf = fs::read_to_string(project.0.join("field.pdf")).unwrap();
        let lines: Vec<_> = pdf
            .lines()
            .filter_map(|line| line.split_once(" Tm (")?.1.strip_suffix(") Tj ET"))
            .collect();
        assert_eq!(lines, expected);
    }
}
