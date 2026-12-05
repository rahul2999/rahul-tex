mod pdf;
mod specimens;

use super::Project;
use pdf::{pages, Page};
use std::fmt::Write;
use std::fs;

const PT: f64 = 72. / 72.27;

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 0.006,
        "expected {expected:.3} PDF pt, got {actual:.3}"
    );
}

fn document(class: &str, setup: &str, body: &str) -> String {
    format!(
        r"\documentclass{class}\usepackage[margin=1in]{{geometry}}\pagestyle{{empty}}{setup}
\begin{{document}}{body}
\end{{document}}"
    )
}

fn compile(project: &Project, source: &str) -> Vec<Page> {
    let mut expected = None;
    for ext in ["tex", "rv"] {
        let result = project.build(&format!("probe.{ext}"), source);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = fs::read(project.0.join("probe.pdf")).unwrap();
        if let Some(other) = &expected {
            assert!(
                other == &bytes,
                "the two extensions produced different PDFs"
            );
        }
        expected = Some(bytes);
    }
    pages(expected.unwrap())
}

fn article(body: &str) -> Page {
    let mut pages = compile(
        &Project::new(),
        &document("[10pt,letterpaper]{article}", "", body),
    );
    assert_eq!(pages.len(), 1);
    pages.pop().unwrap()
}

#[test]
fn signed_skips_have_physical_units_and_remain_inside_the_paragraph() {
    for (command, delta) in [
        (r"\vspace{9pt}", 9. * PT),
        (r"\vspace*{0.25in}", 18.),
        (r"\vspace{-2pt}", -2. * PT),
        (r"\vspace{2mm}", 2. * 72. / 25.4),
        (r"\smallskip", 3. * PT),
        (r"\medskip", 6. * PT),
        (r"\bigskip", 12. * PT),
    ] {
        for body in [
            format!(r"Red\par{command} Green"),
            format!(r"Red{command}\textbf{{Blue}}\\Green"),
        ] {
            let p = article(&body);
            let a = p.label("Red");
            near(a.y - p.label("Green").y, 12. * PT + delta);
            if body.contains("Blue") {
                near(a.y, p.label("Blue").y);
                assert!(p.label("Blue").x > a.x);
            }
        }
    }
}

#[test]
fn wrapped_paragraph_attaches_each_adjustment_to_its_own_line() {
    let project = Project::new();
    let doc = |extra: &str| {
        format!(
            r"\documentclass[10pt]{{article}}\usepackage[left=3.5in,right=3.5in]{{geometry}}\begin{{document}}
\texttt{{AAAAAAAAAAA BBBBBBBBBBB{extra} CCCCCCCCCCC DDDDDDDDDDD}}\end{{document}}"
        )
    };
    let a = compile(&project, &doc(""));
    let b = compile(&project, &doc(r"\vspace{7pt}\vspace{2pt}"));
    for (label, delta) in [
        ("AAAAAAAAAAA", 0.),
        ("BBBBBBBBBBB", 0.),
        ("CCCCCCCCCCC", 9. * PT),
        ("DDDDDDDDDDD", 9. * PT),
    ] {
        near(a[0].label(label).y - b[0].label(label).y, delta);
        near(a[0].label(label).x, b[0].label(label).x);
    }
}

#[test]
fn page_top_discards_ordinary_glue_and_preserves_anchored_glue() {
    for lead in ["", r"Previous\newpage ", r"Previous\clearpage "] {
        let project = Project::new();
        let first = |prefix: &str| {
            let src = document(
                "[10pt,letterpaper]{article}",
                "",
                &format!("{lead}{prefix}Here"),
            );
            compile(&project, &src).last().unwrap().label("Here").y
        };
        near(first(""), 792. - 72. - 10. * PT);
        near(first(r"\vspace{1cm}"), first(""));
        near(
            first(r"\vspace*{0pt}") - first(r"\vspace*{1cm}"),
            72. / 2.54,
        );
        assert!(first(r"\vspace*{5pt}") < first(""));
    }
}

#[test]
fn class_sizes_set_each_declaration_and_restore_the_surrounding_font() {
    let commands = [
        "tiny",
        "scriptsize",
        "footnotesize",
        "small",
        "normalsize",
        "large",
        "Large",
        "LARGE",
        "huge",
        "Huge",
    ];
    for (class, sizes) in [
        (10, [5., 7., 8., 9., 10., 12., 14.4, 17.28, 20.74, 24.88]),
        (11, [6., 8., 9., 10., 10.95, 12., 14.4, 17.28, 20.74, 24.88]),
        (
            12,
            [6., 8., 10., 10.95, 12., 14.4, 17.28, 20.74, 24.88, 24.88],
        ),
    ] {
        let mut body = String::new();
        for (i, name) in commands.iter().enumerate() {
            writeln!(body, r"{{\{name} Size{i}\par}}Base{i}\par").unwrap();
        }
        let p = compile(
            &Project::new(),
            &document(&format!("[{class}pt]{{article}}"), "", &body),
        );
        for (i, size) in sizes.iter().enumerate() {
            let mark = p[0].label(&format!("Size{i}"));
            let base = p[0].label(&format!("Base{i}"));
            near(mark.size, size * PT);
            near(base.size, sizes[4] * PT);
            near(mark.x, 72.);
            near(base.x, mark.x);
            assert!(mark.y > base.y);
        }
    }
}

#[test]
fn inline_faces_keep_a_common_baseline_and_restore_on_group_exit() {
    for (source, face) in [
        (r"\textbf{Middle}", "Times-Bold"),
        (r"{\bfseries Middle}", "Times-Bold"),
        (r"\textit{Middle}", "Times-Italic"),
        (r"{\itshape Middle}", "Times-Italic"),
        (r"\emph{Middle}", "Times-Italic"),
        (r"{\em Middle}", "Times-Italic"),
        (r"\texttt{Middle}", "Courier"),
        (r"\textsf{Middle}", "Helvetica"),
        (r"\textsf{\textbf{Middle}}", "Helvetica-Bold"),
        (r"\textbf{\textit{Middle}}", "Times-BoldItalic"),
    ] {
        let p = article(&format!("Left{source}Right"));
        let (l, m, r) = (p.label("Left"), p.label("Middle"), p.label("Right"));
        assert_eq!(m.face, face);
        assert_eq!(l.face, "Times-Roman");
        assert_eq!(r.face, l.face);
        near(l.y, m.y);
        near(m.y, r.y);
        assert!(l.x < m.x && m.x < r.x);
    }
}

#[test]
fn operators_and_explicit_math_spaces_preserve_their_measure() {
    for name in [
        "sin",
        "cos",
        "tan",
        "log",
        "ln",
        "exp",
        "det",
        "dim",
        "min",
        "max",
        "operatorname{lim}",
    ] {
        let source = document(
            "[10pt]{article}",
            r"\usepackage{amsmath}",
            &format!(r"$\{name} x$"),
        );
        let p = compile(&Project::new(), &source);
        let op = p[0].label(if name.starts_with("operator") {
            "lim"
        } else {
            name
        });
        let x = p[0].label("x");
        assert_eq!(op.face, "Times-Roman");
        near(x.y, op.y);
        assert!(x.x > op.x);
    }
    let marker = |space: &str| {
        let p = compile(
            &Project::new(),
            &document(
                "[10pt]{article}",
                r"\usepackage{amsmath}",
                &format!(r"$a{space}\text{{Mark}}$"),
            ),
        );
        p[0].label("Mark").x
    };
    let base = marker("");
    for (space, ems) in [(r"\,", 1. / 6.), (r"\quad", 1.), (r"\qquad", 2.)] {
        near(marker(space) - base, ems * 10. * PT);
    }
}

#[test]
fn every_matrix_environment_preserves_rows_columns_and_script_scale() {
    for name in [
        "matrix",
        "pmatrix",
        "bmatrix",
        "Bmatrix",
        "vmatrix",
        "Vmatrix",
        "smallmatrix",
        "aligned",
    ] {
        let body = format!(r"$\begin{{{name}}}A&B\\C&D\end{{{name}}}$");
        let p = compile(
            &Project::new(),
            &document("[10pt]{article}", r"\usepackage{amsmath}", &body),
        );
        let p = &p[0];
        let (a, b, c, d) = (p.label("A"), p.label("B"), p.label("C"), p.label("D"));
        near(a.y, b.y);
        near(c.y, d.y);
        assert!(a.y > c.y && a.x < b.x && c.x < d.x);
        near(
            a.size,
            if name == "smallmatrix" {
                7. * PT
            } else {
                10. * PT
            },
        );
        // The rows share column centers regardless of the ink widths of the letters.
        assert!((a.x - c.x).abs() < 3. && (b.x - d.x).abs() < 3., "{name}");
    }
}

#[test]
fn long_report_reflows_with_automatic_breaks_and_keeps_every_marker_once() {
    for (size, stretch, extra) in [(10, 1., false), (12, 1.4, true)] {
        let mut text = String::from(r"\tableofcontents ");
        for n in 0..9 {
            writeln!(text, r"\chapter{{Unit{n}}}\label{{unit{n}}}").unwrap();
            for i in 0..37 {
                writeln!(text,r"\textbf{{Mark{n}x{i}}} The small sample stays in reading order across automatic page boundaries.\par").unwrap();
            }
            writeln!(
                text,
                r"\begin{{enumerate}}\item Trace \ref{{unit{n}}}.\item Recorded.\end{{enumerate}}
\begin{{equation*}}\frac{{A}}{{\sqrt{{B}}}}\end{{equation*}}"
            )
            .unwrap();
        }
        let setup = format!(
            r"\geometry{{a5paper,margin=1in}}\usepackage{{amsmath,hyperref}}\setstretch{{{stretch}}}{}",
            if extra { r"\usepackage{parskip}" } else { "" }
        );
        let p = compile(
            &Project::new(),
            &document(&format!("[{size}pt]{{report}}"), &setup, &text),
        );
        assert!(p.len() >= 19);
        let mut markers = Vec::new();
        for page in &p {
            let mut last = page.height;
            for run in page.text.iter().filter(|r| r.label.starts_with("Mark")) {
                near(run.x, 72.);
                assert!(run.y >= 72. && run.y < last && run.x < page.width - 72.);
                markers.push(run.label.clone());
                last = run.y;
            }
        }
        let expected: Vec<_> = (0..9)
            .flat_map(|n| (0..37).map(move |i| format!("Mark{n}x{i}")))
            .collect();
        assert_eq!(markers, expected);
    }
}
#[test]
fn paragraph_glue_survives_explicit_vertical_spacing() {
    let project = Project::new();
    for (skip, delta) in [
        ("", 0.),
        (r"\vspace{0pt}", 0.),
        (r"\vspace{7pt}", 7.),
        (r"\vspace{-2pt}", -2.),
    ] {
        let d = document(
            "[10pt]{article}",
            r"\usepackage{parskip}",
            &format!(r"A\par{skip} B"),
        );
        let p = compile(&project, &d);
        near(
            p[0].label("A").y - p[0].label("B").y,
            (12. + 6. + delta) * PT,
        );
    }
}

#[test]
fn optional_break_lengths_move_the_following_line_or_row() {
    let layout = |prefix: &str, suffix: &str, extra: &str| {
        let s = document(
            "[10pt]{article}",
            r"\usepackage{amsmath,longtable}",
            &format!(r"{prefix}A\\{extra}B{suffix}"),
        );
        let p = compile(&Project::new(), &s);
        let (a, b) = (p[0].label("A"), p[0].label("B"));
        (a.x - b.x, a.y - b.y)
    };
    for (before, after) in [
        ("", ""),
        (r"\begin{center}", r"\end{center}"),
        (r"\begin{minipage}{.7\textwidth}", r"\end{minipage}"),
        (r"\begin{tabular}{|l|}", r"\end{tabular}"),
        (r"\begin{longtable}{l}", r"\end{longtable}"),
        (r"\begin{align*}", r"\end{align*}"),
        (r"$\begin{matrix}", r"\end{matrix}$"),
    ] {
        let normal = layout(before, after, "");
        for n in [-2, 0, 6] {
            let spaced = layout(before, after, &format!("[{n}pt]"));
            near(spaced.0, normal.0);
            near(spaced.1 - normal.1, f64::from(n) * PT);
        }
    }
}

#[test]
fn footnote_reservation_and_geometry_survive_a_long_table_and_nested_blocks() {
    let project = Project::new();
    let mut table = String::new();
    for n in 0..74 {
        writeln!(table, r"Cell{n}&Value\\").unwrap();
    }
    let doc = document(
        "[11pt]{report}",
        r"\usepackage{longtable,hyperref}\setstretch{1.2}",
        &format!(
            r"\section*{{Begin}}\begin{{itemize}}\item \textbf{{Item}}\footnote{{Footline}}\end{{itemize}}
\begin{{longtable}}{{lr}}First&Key\\\endfirsthead Repeated&Key\\\endhead More&Next\\\endfoot Last&Done\\\endlastfoot {table}\end{{longtable}}
\newgeometry{{margin=1.4in}}\section*{{Tail}}Exit\restoregeometry Rest"
        ),
    );
    let pages = compile(&project, &doc);
    let top = pages
        .iter()
        .position(|p| p.text.iter().any(|r| r.label == "Cell0"))
        .unwrap();
    let bottom = pages
        .iter()
        .position(|p| p.text.iter().any(|r| r.label == "Cell73"))
        .unwrap();
    assert!(bottom > top && top == 0);
    let foot = pages[0]
        .text
        .iter()
        .find(|r| r.label.contains("Footline"))
        .unwrap();
    assert!(pages[0].label("Item").y > pages[0].label("First").y);
    assert!(foot.y < pages[0].label("More").y - 5.);
    for (i, p) in pages[top..=bottom].iter().enumerate() {
        let head = p.label(if i == 0 { "First" } else { "Repeated" }).y;
        let tail = p.label(if top + i == bottom { "Last" } else { "More" }).y;
        for r in p.text.iter().filter(|r| r.label.starts_with("Cell")) {
            assert!(tail < r.y && r.y < head);
        }
    }
    let cells: Vec<_> = pages
        .iter()
        .flat_map(|p| p.text.iter())
        .filter(|r| r.label.starts_with("Cell"))
        .map(|r| r.label.clone())
        .collect();
    assert_eq!(
        cells,
        (0..74).map(|n| format!("Cell{n}")).collect::<Vec<_>>()
    );
    near(pages[bottom + 1].label("Exit").x, 1.4 * 72.);
    near(pages[bottom + 2].label("Rest").x, 72.);
}

#[test]
fn unsupported_elements_and_bad_lengths_preserve_the_reviewed_pdf() {
    let p = Project::new();
    let good = document("[10pt]{article}", "", "Original");
    let good_bytes = compile(&p, &good);
    assert_eq!(good_bytes[0].label("Original").x, 72.);
    let saved = fs::read(p.0.join("probe.pdf")).unwrap();
    for (setup, body, expected) in [
        ("", r"A\vspace{12px}B", "dimension"),
        ("", r"\vspace*{20in}Body", "too tall"),
        ("", r"A\\[bad]B", "dimension"),
        ("", r"\begin{unknown}A\end{unknown}", "environment"),
        (r"\usepackage{biblatex}", r"\printbibliography", "BibLaTeX"),
    ] {
        for ext in ["tex", "rv"] {
            let result = p.build(
                &format!("probe.{ext}"),
                &document("[10pt]{article}", setup, body),
            );
            let error = String::from_utf8_lossy(&result.stderr);
            assert!(
                !result.status.success() && error.contains(expected),
                "{error}"
            );
            assert_eq!(saved, fs::read(p.0.join("probe.pdf")).unwrap());
        }
    }
}
#[test]
fn center_and_alignment_use_the_available_measure_and_the_font_advance() {
    // Courier advances every glyph by 0.6 em. The paper width and the two
    // margins give both the center and the remaining line measure independently.
    for (left, right) in [(1., 1.), (1.5, 2.)] {
        let setup = format!(r"\geometry{{left={left}in,right={right}in}}");
        let body = r"\centerline{\texttt{MMMM}}\begin{tabular}{ll}\texttt{AAAA}&\texttt{BBB}\\\texttt{CC}&\texttt{D}\end{tabular}";
        let doc = document("[10pt,letterpaper]{article}", &setup, body);
        let p = compile(&Project::new(), &doc);
        let p = &p[0];
        let em = 10. * PT;
        near(
            p.label("MMMM").x,
            (72. * left + p.width - 72. * right - 4. * 0.6 * em) / 2.,
        );
        near(p.label("AAAA").x, 72. * left + 6. * PT);
        near(p.label("BBB").x, 72. * left + 18. * PT + 4. * 0.6 * em);
        near(p.label("CC").x, p.label("AAAA").x);
        near(p.label("D").x, p.label("BBB").x);
        near(p.label("AAAA").y, p.label("BBB").y);
        assert!(((p.label("AAAA").y - p.label("CC").y) - 12. * PT).abs() < 0.011);
    }
}

#[test]
fn a_trailing_skip_contributes_to_minipage_height() {
    let build = |skip: &str| {
        let p = article(&format!(
            r"\begin{{minipage}}[t]{{.5\textwidth}}A\par{skip}\end{{minipage}}\hrule height 1pt B"
        ));
        (p.label("A").y, p.label("B").y)
    };
    let normal = build("");
    let spaced = build(r"\vspace{9pt}");
    near(normal.0, spaced.0);
    assert!(
        (normal.1 - spaced.1 - 9. * PT).abs() < 0.011,
        "normal {normal:?}, spaced {spaced:?}"
    );
}

#[test]
fn replacing_a_forward_reference_keeps_its_line_adjustment() {
    let probe = |extra: &str| {
        let p = article(&format!(
            r"See \ref{{item}}{extra}\textbf{{End}}\\Next\section{{Title}}\label{{item}}Done"
        ));
        (p.label("End").y, p.label("Next").y)
    };
    let normal = probe("");
    let spaced = probe(r"\vspace{8pt}");
    near(normal.0, spaced.0);
    assert!((normal.1 - spaced.1 - 8. * PT).abs() < 0.011);
}
#[test]
fn report_class_line_spread_paragraph_skip_and_table_struts_compose() {
    for (stretch, array) in [(1.0, 1.0), (1.15, 1.2), (1.4, 1.5)] {
        let setup = format!(
            r"\usepackage{{parskip,array}}\setstretch{{{stretch}}}\renewcommand{{\arraystretch}}{{{array}}}"
        );
        let doc = document(
            "[12pt,a4paper]{report}",
            &setup,
            r"\chapter{Survey}\section{Units}First\\Second\par Third
\begin{tabular}{ll}North&West\\South&East\end{tabular}",
        );
        let pages = compile(&Project::new(), &doc);
        assert_eq!(pages.len(), 1);
        let p = &pages[0];
        let normal = 14.5 * PT;
        let separation = |a: &str, b: &str| p.label(a).y - p.label(b).y;
        for (up, down, distance) in [
            ("First", "Second", normal * stretch),
            ("Second", "Third", normal * stretch + normal * 0.5),
            ("North", "South", normal * stretch * array),
            ("West", "East", normal * stretch * array),
        ] {
            let observed = separation(up, down);
            // The difference of two rounded PDF coordinates allows one
            // hundredth of a PDF point of combined reading error.
            assert!(
                (observed - distance).abs() < 0.011,
                "{up} to {down}: expected {distance}, got {observed}"
            );
        }
    }
}
#[test]
fn preamble_and_body_table_settings_produce_the_same_scoped_rows() {
    let p = Project::new();
    let defaults = r"\renewcommand{\arraystretch}{1.4}\setlength\extrarowheight{3pt}\renewcommand{\contentsname}{Map}";
    let body = r"\tableofcontents\chapter{Test}\begin{tabular}{l}First\\Second\end{tabular}
{\renewcommand{\arraystretch}{2}\setlength{\extrarowheight}{7pt}\begin{tabular}{l}Third\\Fourth\end{tabular}}
\begin{tabular}{l}Fifth\\Sixth\end{tabular}";
    let pre = compile(&p, &document("[10pt]{report}", defaults, body));
    let local = compile(
        &p,
        &document("[10pt]{report}", "", &format!("{defaults}{body}")),
    );
    assert_eq!(pre.len(), local.len());
    for (a, b) in pre.iter().zip(&local) {
        assert_eq!(a.trace, b.trace);
    }
    pre[0].label("Map");
    let t = pre.last().unwrap();
    for (a, b, height) in [
        ("First", "Second", 1.4 * (12. + 3.)),
        ("Third", "Fourth", 2. * (12. + 7.)),
        ("Fifth", "Sixth", 1.4 * (12. + 3.)),
    ] {
        assert!((t.label(a).y - t.label(b).y - height * PT).abs() < 0.011);
    }
}
