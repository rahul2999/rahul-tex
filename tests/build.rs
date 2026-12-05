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
