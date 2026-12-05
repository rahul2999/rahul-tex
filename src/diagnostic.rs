//! Machine-readable results for the CLI and editor.
use std::fmt::{self, Display, Write};
use std::path::{Path, PathBuf};

pub struct Diagnostic {
    pub path: PathBuf,
    pub location: Option<(usize, usize)>,
    pub category: &'static str,
    pub message: String,
}

impl Diagnostic {
    pub fn file(category: &'static str, path: &Path, message: impl Display) -> Self {
        Self {
            path: path.to_owned(),
            location: None,
            category,
            message: message.to_string(),
        }
    }

    fn json(&self) -> String {
        let position = self
            .location
            .map(|(line, column)| format!(",\"line\":{line},\"column\":{column}"))
            .unwrap_or_default();
        format!(
            "{{\"category\":{},\"file\":{},\"message\":{}{position}}}",
            quoted(self.category),
            quoted(&self.path.to_string_lossy()),
            quoted(&self.message)
        )
    }
}

impl Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if let Some((line, column)) = self.location {
            write!(f, ":{line}:{column}")?;
        }
        write!(f, ": {}", self.message)
    }
}

// There are only two response shapes. Escape every JSON control character,
// including those that may appear in a filename or a compiler diagnostic.
fn quoted(value: &str) -> String {
    let mut result = String::with_capacity(value.len() + 2);
    result.push('"');
    for c in value.chars() {
        match c {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            c if c < ' ' => write!(result, "\\u{:04x}", c as u32).unwrap(),
            c => result.push(c),
        }
    }
    result.push('"');
    result
}

pub fn json_result(result: &Result<Option<PathBuf>, Diagnostic>, inputs: &[PathBuf]) -> String {
    let files = inputs
        .iter()
        .map(|p| quoted(&p.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(",");
    let (ok, pdf, error) = match result {
        Ok(path) => (
            true,
            path.as_ref()
                .map_or_else(|| "null".to_owned(), |p| quoted(&p.to_string_lossy())),
            String::new(),
        ),
        Err(diagnostic) => (false, "null".to_owned(), diagnostic.json()),
    };
    format!("{{\"ok\":{ok},\"pdf\":{pdf},\"inputs\":[{files}],\"diagnostics\":[{error}]}}")
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn strings_escape_quotes_slashes_and_all_control_characters() {
        assert_eq!(
            quoted("a\"\\\n\r\t\u{0}\u{1f}é"),
            r#""a\"\\\n\r\t\u0000\u001fé""#
        );
    }
}
