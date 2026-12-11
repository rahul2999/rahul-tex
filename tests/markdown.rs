use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::tempdir;

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rahul-tex"))
        .current_dir(root)
        .env("PATH", "")
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn report_build_matches_editable_latex_and_tracks_its_bibliography() {
    let root = tempdir().unwrap();
    let dir = root.path();
    fs::write(
        dir.join("report.MD"),
        include_bytes!("../examples/markdown/report.md"),
    )
    .unwrap();
    fs::write(
        dir.join("references.bib"),
        include_bytes!("../examples/markdown/references.bib"),
    )
    .unwrap();
    fs::write(dir.join("report.tex"), "handwritten").unwrap();
    let json = success(run(dir, &["check", "--json", "report.MD"]));
    assert!(
        json.contains(r#""pdf":null"#) && json.contains("references.bib"),
        "{json}"
    );
    assert!(!dir.join("report.pdf").exists());
    success(run(dir, &["build", "report.MD"]));
    let direct = fs::read(dir.join("report.pdf")).unwrap();
    assert!(direct.starts_with(b"%PDF-"));
    assert_eq!(
        fs::read_to_string(dir.join("report.tex")).unwrap(),
        "handwritten"
    );
    let tex = success(run(dir, &["export-tex", "report.MD"]));
    for fragment in [
        r"\section*{Survey response times}",
        r"\begin{tabular}{lr}",
        r"\cite{method}",
        r"\frac{2 + 4 + 6}{3}",
        r"\begin{verbatim}",
    ] {
        assert!(tex.contains(fragment), "{fragment}");
    }
    fs::write(dir.join("export.tex"), tex).unwrap();
    success(run(dir, &["build", "export.tex"]));
    assert_eq!(direct, fs::read(dir.join("export.pdf")).unwrap());
}

#[test]
fn literal_text_lists_links_and_code_survive_export() {
    let root = tempdir().unwrap();
    let dir = root.path();
    let source = r#"# Notes

0. First
1. Next
   - [x] Done

Café — **bold and *emphasis***. 100% of R&D, #1, ~ and ^.
See [web](https://example.org/~user?q=a_b&x=2#part) and [local](notes.md).

<div>literal</div>

~~~
    \input{private}
~~~

Inline code: `\path_{a}`. End.
"#;
    fs::write(dir.join("-memo.md"), source).unwrap();
    let tex = success(run(dir, &["export-tex", "--", "-memo.md"]));
    for fragment in [
        r"\setcounter{enumi}{-1}",
        r"\item{} [x] Done",
        r"\textbf{bold and \emph{emphasis}}",
        r"100\% of R\&D, \#1",
        r"\texttt{\textbackslash{}path\_\{a\}}",
        r"\href{https://example.org/~user?q=a\_b\&x=2\#part}{web}",
        r"    \input{private}",
    ] {
        assert!(tex.contains(fragment), "{fragment}\n{tex}");
    }
    success(run(dir, &["build", "--", "-memo.md"]));
}

#[test]
fn markdown_reports_source_locations_and_keeps_the_previous_pdf() {
    let root = tempdir().unwrap();
    let dir = root.path();
    fs::write(dir.join("notes.md"), "Good.").unwrap();
    success(run(dir, &["build", "notes.md"]));
    let previous = fs::read(dir.join("notes.pdf")).unwrap();
    for (body, message) in [
        (r"$$\input{private}$$", "unsupported Markdown math"),
        (
            "![figure](https://example.org/remote.png)",
            "project-relative image",
        ),
        (
            "~~~\n\\end{verbatim}\n~~~",
            "reserved LaTeX verbatim terminator",
        ),
        ("$x^^2$", "unsupported Markdown math"),
        ("$x^$", "math"),
    ] {
        fs::write(dir.join("notes.md"), format!("# Hello\n\n{body}\n")).unwrap();
        let result = run(dir, &["build", "--json", "notes.md"]);
        let json = String::from_utf8(result.stdout).unwrap();
        assert!(
            !result.status.success() && json.contains(message) && json.contains(r#""line":3"#),
            "{json}"
        );
        assert_eq!(previous, fs::read(dir.join("notes.pdf")).unwrap());
    }
    fs::write(dir.join("notes.md"), [0xff]).unwrap();
    let result = run(dir, &["export-tex", "notes.md"]);
    assert!(!result.status.success() && result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("UTF-8"));
}

#[test]
fn markdown_uses_project_inputs_version_pins_and_citation_groups() {
    let root = tempdir().unwrap();
    let dir = root.path();
    fs::create_dir(dir.join("chapters")).unwrap();
    fs::write(
        dir.join("chapters/report.md"),
        "![chart](chart.svg)\n\nSee [@one; @two].",
    )
    .unwrap();
    fs::write(dir.join("chart.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5"/></svg>"#).unwrap();
    fs::write(dir.join("references.bib"),"@book{one, title={One}, author={A. West}, year={2023}}\n@book{two, title={Two}, author={B. West}, year={2025}}").unwrap();
    let args = [
        "check",
        "--json",
        "--project-root",
        ".",
        "chapters/report.md",
    ];
    let json = success(run(dir, &args));
    assert!(
        json.contains("chart.svg") && json.contains("references.bib"),
        "{json}"
    );
    let tex = success(run(dir, &["export-tex", "chapters/report.md"]));
    assert!(tex.contains(r"\cite{one,two}"));
    fs::write(dir.join(".rahul-tex-version"), "9.8.7\n").unwrap();
    let result = run(dir, &args);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains(r#""category":"version""#));
}
