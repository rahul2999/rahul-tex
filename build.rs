use std::env;
use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("--git-dir=.git")
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim_end().to_owned())
}

fn watch_git_file(name: &str) {
    if let Some(path) = git(&["rev-parse", "--git-path", name]) {
        // A packed branch may acquire a loose ref on the next commit.
        if let Some(existing) = Path::new(&path).ancestors().find(|p| p.exists()) {
            println!("cargo::rerun-if-changed={}", existing.display());
        }
    }
}

fn dev_commit() -> Option<String> {
    if !env::var("CARGO_PKG_VERSION_PRE")
        .ok()?
        .split('.')
        .any(|id| id == "dev")
        || !Path::new(".git").exists()
    {
        return None;
    }
    watch_git_file("HEAD");
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch_git_file(&branch);
        // Packing loose refs also changes the ref path watched above.
        if let Some(packed) = git(&["rev-parse", "--git-path", "packed-refs"]) {
            if Path::new(&packed).is_file() {
                println!("cargo::rerun-if-changed={packed}");
            }
        }
    }
    let sha = git(&["rev-parse", "--verify", "HEAD^{commit}"])?;
    (matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit())).then_some(sha)
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut producer = format!("Rahul TeX {version}");
    if let Some(commit) = dev_commit() {
        producer.push_str(&format!(" git {commit}"));
    }
    println!("cargo::rustc-env=RAHUL_TEX_PDF_PRODUCER={producer}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Reserve 8 MiB for the CLI's main thread so the parser can reach its
        // nesting limit even in debug builds. Windows commits pages on demand.
        println!("cargo::rustc-link-arg-bin=rahul-tex=/STACK:8388608");
    }
}
