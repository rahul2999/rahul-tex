//! Match project pins against the running binary. Git is only used by build.rs.
use crate::diagnostic::Diagnostic;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const PIN: &str = ".rahul-tex-version";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_PIN_BYTES: u64 = 4096;

pub fn check_project(
    source_dir: &Path,
    root: Option<&Path>,
    inputs: &mut Vec<PathBuf>,
) -> Result<(), Diagnostic> {
    for directory in source_dir.ancestors() {
        let path = directory.join(PIN);
        match fs::symlink_metadata(&path) {
            Ok(_) => {
                inputs.push(path.clone());
                return check_pin(&path, root.unwrap_or(directory));
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(Diagnostic::file("version", &path, err)),
        }
        if root == Some(directory) || (root.is_none() && directory.join(".git").exists()) {
            break;
        }
    }
    Ok(())
}

fn check_pin(path: &Path, boundary: &Path) -> Result<(), Diagnostic> {
    let read_error = |err| Diagnostic::file("version", path, err);
    let target = path.canonicalize().map_err(read_error)?;
    if !target.starts_with(boundary) || !fs::metadata(&target).map_err(read_error)?.is_file() {
        return Err(Diagnostic::file(
            "version",
            path,
            "version pin must be a regular file inside the project",
        ));
    }
    let mut bytes = Vec::new();
    File::open(target)
        .map_err(read_error)?
        .take(MAX_PIN_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(read_error)?;
    let pin = std::str::from_utf8(&bytes)
        .unwrap_or("")
        .trim_start_matches('\u{feff}')
        .trim();
    if bytes.len() as u64 > MAX_PIN_BYTES {
        return Err(Diagnostic::file(
            "version",
            path,
            "version pin exceeds 4096 bytes",
        ));
    }
    if pin == VERSION {
        return Ok(());
    }
    let message = if pin.starts_with(|c: char| c.is_ascii_digit())
        && pin
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
    {
        format!("Project requires Rahul TeX {pin}, but the installed compiler is {VERSION}. Use Rahul TeX {pin} to compile this project.")
    } else {
        format!("Expected one exact Rahul TeX version in {PIN}, such as {VERSION}.")
    };
    Err(Diagnostic {
        path: path.to_owned(),
        location: Some((1, 1)),
        category: "version",
        message,
    })
}
