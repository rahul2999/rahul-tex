//! Token positions survive argument substitution so errors still point into the input.
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) struct Token {
    length: usize,
    pub at: usize,
}

#[derive(Debug)]
pub struct Error {
    pub offset: usize,
    pub message: String,
}
impl Error {
    pub fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

// Tokens use offsets so appending an input file cannot invalidate macro bodies.
const SPACE: usize = 0;
const PARAGRAPH: usize = usize::MAX;
const GROUP_END: usize = usize::MAX - 2;
const ENV_END: usize = usize::MAX - 4;
const CLASS_END: usize = usize::MAX - 5;
const PACKAGE_END: usize = usize::MAX - 3;
const CLEAR_PAGE: usize = usize::MAX - 1;
const INPUT_BUDGET: usize = 4 * 1024 * 1024;

struct ActiveFile {
    parent_tokens: usize,
    path: PathBuf,
    chapter_include: bool,
}

struct RemoteSource {
    bundle: &'static str,
    member: String,
    requested_at: usize,
}

struct Source {
    remote: Option<RemoteSource>,
    generated: bool,
    path: PathBuf,
    start: usize,
}

pub(crate) struct Input {
    stack: Vec<Token>,
    text: String,
    sources: Vec<Source>,
    auxiliary: Vec<PathBuf>,
    root: PathBuf,
    source_dir: PathBuf,
    pub latin1: bool,
    pub needs_latin1: bool,
    // Remaining parent tokens at each file entry, used to detect active cycles.
    active: Vec<ActiveFile>,
    eof: usize,
    main_len: usize,
    input_budget: usize,
    expansion_budget: usize,
}

pub(crate) fn project_dirs(
    path: &Path,
    root: Option<&Path>,
) -> std::io::Result<(PathBuf, PathBuf)> {
    let source_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let root = root.unwrap_or(&source_dir).canonicalize()?;
    if !source_dir.starts_with(&root) || !root.is_dir() {
        return Err(std::io::Error::other(
            "project root must contain the main document",
        ));
    }
    Ok((source_dir, root))
}

impl Input {
    pub fn new(
        path: &Path,
        bytes: Vec<u8>,
        source_dir: PathBuf,
        root: PathBuf,
    ) -> std::io::Result<Self> {
        let (text, needs_latin1) = match String::from_utf8(bytes) {
            Ok(text) => (text, false),
            Err(err) => (err.into_bytes().into_iter().map(char::from).collect(), true),
        };
        let stack = Self::lex(&text, 0, false);
        Ok(Self {
            stack,
            auxiliary: Vec::new(),
            source_dir,
            needs_latin1,
            latin1: false,
            root,
            eof: text.len(),
            main_len: text.len(),
            text,
            sources: vec![Source {
                generated: false,
                remote: None,
                path: path.to_owned(),
                start: 0,
            }],
            active: vec![ActiveFile {
                parent_tokens: 0,
                path: path.canonicalize()?,
                chapter_include: false,
            }],
            input_budget: INPUT_BUDGET,
            expansion_budget: 1_000_000,
        })
    }

    pub fn rewind(&mut self) {
        self.text.truncate(self.main_len);
        self.stack = Self::lex(&self.text, 0, false);
        self.eof = self.main_len;
        self.sources.truncate(1);
        self.active.truncate(1);
        self.auxiliary.clear();
        self.latin1 = false;
        self.input_budget = INPUT_BUDGET;
        self.expansion_budget = 1_000_000;
    }

    pub fn track_file(&mut self, path: PathBuf) {
        if !self.auxiliary.contains(&path) {
            self.auxiliary.push(path);
        }
    }

    pub fn source_files(&self) -> impl Iterator<Item = &Path> {
        self.sources
            .iter()
            .filter(|source| !source.generated && source.remote.is_none())
            .map(|source| source.path.as_path())
            .chain(self.auxiliary.iter().map(PathBuf::as_path))
    }

    pub fn diagnostic(&self, error: Error) -> crate::diagnostic::Diagnostic {
        let file = &self.sources[self.sources.partition_point(|f| f.start <= error.offset) - 1];
        let prefix = &self.text[file.start..error.offset];
        let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
        let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        if let Some(remote) = &file.remote {
            return self.diagnostic(Error::new(
                remote.requested_at,
                format!(
                    "TeX Live {}/{}:{line}:{column}: {}",
                    remote.bundle, remote.member, error.message
                ),
            ));
        }
        crate::diagnostic::Diagnostic {
            path: file.path.clone(),
            location: Some((line, column)),
            category: "source",
            message: error.message,
        }
    }

    fn candidate(&self, path: &Path, at: usize) -> Result<PathBuf> {
        let local = self.source_dir.join(path);
        if self.source_dir == self.root
            || local
                .try_exists()
                .map_err(|e| Error::new(at, e.to_string()))?
        {
            Ok(local)
        } else {
            Ok(self.root.join(path))
        }
    }
    pub fn project_has(&self, relative: &Path, at: usize) -> Result<bool> {
        self.candidate(relative, at)?
            .try_exists()
            .map_err(|e| Error::new(at, e.to_string()))
    }

    pub fn graphic_file(&self, name: &str, dirs: &[PathBuf], at: usize) -> Result<PathBuf> {
        let path = Path::new(name.trim());
        if path.as_os_str().is_empty() || path.is_absolute() || name.contains('\\') {
            return Err(Error::new(at, "expected a literal relative image path"));
        }
        let extensions = ["png", "jpg", "jpeg", "pdf", "svg", "eps"];
        let candidates = if let Some(ext) = path.extension() {
            if !extensions.iter().any(|s| ext.eq_ignore_ascii_case(s)) {
                return Err(Error::new(
                    at,
                    "supported image formats are PNG, JPEG, PDF, SVG and EPS previews",
                ));
            }
            vec![path.to_owned()]
        } else {
            extensions
                .iter()
                .map(|ext| path.with_extension(ext))
                .collect()
        };
        for candidate in &candidates {
            for dir in std::iter::once(Path::new("")).chain(dirs.iter().map(PathBuf::as_path)) {
                let file = dir.join(candidate);
                if self.project_has(&file, at)? {
                    let resolved = self.resolve_project_file(&file, at)?;
                    if resolved
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
                        && self.sources[0]
                            .path
                            .with_extension("pdf")
                            .canonicalize()
                            .is_ok_and(|output| output == resolved)
                    {
                        if path.extension().is_none() {
                            continue;
                        }
                        return Err(Error::new(
                            at,
                            "cannot include the document's own output PDF",
                        ));
                    }
                    return Ok(resolved);
                }
            }
        }
        if path.extension().is_none() {
            return Err(Error::new(
                at,
                format!("image {name} not found (tried .png, .jpg, .jpeg, .pdf, .svg and .eps)"),
            ));
        }
        self.project_file(path, at)
    }

    pub fn project_file(&self, path: &Path, at: usize) -> Result<PathBuf> {
        if path.is_absolute()
            || path.as_os_str().is_empty()
            || path.to_string_lossy().contains('\\')
        {
            return Err(Error::new(at, "expected a literal relative project path"));
        }
        self.resolve_project_file(path, at)
    }

    // Joined graphics directories can contain native separators on Windows.
    fn resolve_project_file(&self, path: &Path, at: usize) -> Result<PathBuf> {
        let read_error =
            |err: std::io::Error| Error::new(at, format!("input {}: {err}", path.display()));
        let resolved = self
            .candidate(path, at)?
            .canonicalize()
            .map_err(read_error)?;
        if !resolved.starts_with(&self.root)
            || !fs::metadata(&resolved).map_err(read_error)?.is_file()
        {
            return Err(Error::new(
                at,
                "input must be a regular file inside the project directory",
            ));
        }
        Ok(resolved)
    }

    pub fn input_file(
        &mut self,
        at: usize,
        chapter_include: bool,
        styles: &crate::package_styles::Styles,
    ) -> Result<()> {
        if chapter_include && self.active.iter().any(|f| f.chapter_include) {
            return Err(Error::new(
                at,
                "nested chapter includes are unsupported; use input",
            ));
        }
        let name = self.argument()?;
        let origin = &self.sources[self.sources.partition_point(|f| f.start <= at) - 1];
        if let Some(remote) = &origin.remote {
            let name = name.trim();
            if chapter_include || !name.split('/').all(crate::package_styles::valid_component) {
                return Err(Error::new(
                    at,
                    "expected a relative file in the downloaded package",
                ));
            }
            let (dir, _) = remote.member.rsplit_once('/').unwrap();
            let mut member = format!("{dir}/{name}");
            if !name.rsplit('/').next().unwrap().contains('.') {
                member.push_str(".tex");
            }
            let bundle = remote.bundle;
            let bytes = styles
                .file(bundle, &member)
                .map_err(|e| Error::new(at, e))?;
            return self.remote_source(bundle, &member, bytes, at, false);
        }
        let mut path = PathBuf::from(name.trim());
        if path.as_os_str().is_empty() || path.is_absolute() || name.contains('\\') {
            return Err(Error::new(at, "expected a literal relative input path"));
        }
        if path.extension().is_none() {
            path.set_extension("tex");
        }
        if !matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("tex" | "rv")
        ) {
            return Err(Error::new(at, "expected a .tex or .rv input file"));
        }
        self.load_source(&path, at, chapter_include)
    }

    pub fn local_package(&mut self, name: &str, at: usize) -> Result<bool> {
        self.local_definition(name, "sty", PACKAGE_END, at)
    }

    pub fn in_class(&self, at: usize) -> bool {
        self.sources[self.sources.partition_point(|f| f.start <= at) - 1]
            .path
            .extension()
            .is_some_and(|ext| ext == "cls")
    }

    pub fn numeric_conditional(
        &mut self,
        macros: &std::collections::HashMap<String, crate::article::Macro>,
        at: usize,
    ) -> Result<()> {
        fn integer(
            i: &mut Input,
            macros: &std::collections::HashMap<String, crate::article::Macro>,
        ) -> Result<i64> {
            i.spaces();
            while let Some(def) = macros.get(i.peek()) {
                let token = i.pop()?;
                def.expand(i, token.at)?;
                i.spaces();
            }
            let negative = i.eat("-");
            if !negative {
                i.eat("+");
            }
            let mut digits = String::new();
            while i.peek().len() == 1 && i.peek().as_bytes()[0].is_ascii_digit() {
                let token = i.pop()?;
                digits.push_str(i.text(token));
            }
            let n = digits
                .parse::<i64>()
                .map_err(|_| i.error("expected a signed integer in ifnum"))?;
            i.eat(" ");
            Ok(if negative { -n } else { n })
        }
        let a = integer(self, macros)?;
        let op = self.pop()?;
        let b = integer(self, macros)?;
        let take_true = match self.text(op) {
            "=" => a == b,
            "<" => a < b,
            ">" => a > b,
            _ => return Err(Error::new(op.at, "expected <, = or > in ifnum")),
        };
        let mut depth = 0;
        let mut first = true;
        let mut selected = Vec::new();
        loop {
            let token = self
                .pop()
                .map_err(|_| Error::new(at, "missing fi after ifnum"))?;
            match self.text(token) {
                r"\ifnum" => depth += 1,
                r"\fi" if depth == 0 => break,
                r"\fi" => depth -= 1,
                r"\else" if depth == 0 && first => {
                    first = false;
                    self.eat(" ");
                    continue;
                }
                r"\else" if depth == 0 => {
                    return Err(Error::new(token.at, "duplicate else in ifnum"))
                }
                _ => (),
            }
            if first == take_true {
                selected.push(token);
            }
        }
        self.eat(" ");
        self.prepend(&selected, at)
    }

    pub fn local_class(&mut self, name: &str, at: usize) -> Result<bool> {
        self.local_definition(name, "cls", CLASS_END, at)
    }

    fn local_definition(&mut self, name: &str, ext: &str, end: usize, at: usize) -> Result<bool> {
        if !name.split('/').all(crate::package_styles::valid_component) {
            return Err(Error::new(
                at,
                "expected a project-relative package or class name",
            ));
        }
        let path = PathBuf::from(format!("{name}.{ext}"));
        if !self.project_has(&path, at)? {
            return Ok(false);
        }
        self.stack.push(Token { at, length: end });
        self.load_source(&path, at, false)?;
        Ok(true)
    }

    pub fn end_file(&mut self, at: usize) -> Result<()> {
        let file = self
            .active
            .last()
            .filter(|_| self.active.len() > 1)
            .ok_or_else(|| Error::new(at, "endinput outside an included file"))?;
        self.stack.truncate(file.parent_tokens);
        Ok(())
    }

    pub fn prepend_option(&mut self, body: &[Token], option: &str, at: usize) -> Result<()> {
        if !body.iter().any(|t| self.text(*t) == r"\CurrentOption") {
            return self.prepend(body, at);
        }
        if self.sources.len() >= 4096 {
            return Err(Error::new(at, "input file limit exceeded"));
        }
        self.text.push('\n');
        let start = self.text.len();
        let file = &self.sources[self.sources.partition_point(|f| f.start <= at) - 1];
        self.sources.push(Source {
            generated: true,
            remote: None,
            path: PathBuf::from(format!("{} (package option)", file.path.display())),
            start,
        });
        self.text.push_str(option);
        let mut value = Self::lex(option, start, false);
        value.reverse();
        for token in body.iter().rev() {
            if self.text(*token) == r"\CurrentOption" {
                self.prepend(&value, at)?;
            } else {
                self.prepend(std::slice::from_ref(token), at)?;
            }
        }
        Ok(())
    }

    pub fn prepend(&mut self, body: &[Token], at: usize) -> Result<()> {
        self.expansion_budget = self
            .expansion_budget
            .checked_sub(body.len())
            .ok_or_else(|| Error::new(at, "expansion limit exceeded"))?;
        self.stack.extend(body.iter().rev());
        Ok(())
    }

    fn load_source(&mut self, path: &Path, at: usize, chapter_include: bool) -> Result<()> {
        let resolved = self.project_file(path, at)?;
        if self.active.iter().any(|file| file.path == resolved) {
            return Err(Error::new(
                at,
                format!("input cycle involving {}", path.display()),
            ));
        }
        if self.active.len() >= 64 || self.sources.len() >= 4096 {
            return Err(Error::new(at, "input file limit exceeded"));
        }
        let start = self.read_source(&resolved, at)?;
        self.active.push(ActiveFile {
            parent_tokens: self.stack.len(),
            path: resolved,
            chapter_include,
        });
        if chapter_include {
            self.stack.push(Token {
                at,
                length: CLEAR_PAGE,
            });
        }
        self.stack.extend(Self::lex(
            &self.text[start..],
            start,
            path.extension()
                .is_some_and(|ext| ext == "sty" || ext == "cls"),
        ));
        Ok(())
    }

    pub fn generated_bibliography(&mut self, path: &Path, source: &str) {
        self.text.push('\n');
        let start = self.text.len();
        self.sources.push(Source {
            generated: true,
            remote: None,
            path: PathBuf::from(format!("{} (generated bibliography)", path.display())),
            start,
        });
        self.text.push_str(source);
        self.eof = self.text.len();
        self.stack.extend(Self::lex(source, start, false));
    }

    pub fn project_text(&mut self, path: &Path, at: usize) -> Result<(&str, usize)> {
        let resolved = self.project_file(path, at)?;
        let start = self.read_source(&resolved, at)?;
        Ok((&self.text[start..], start))
    }

    fn read_source(&mut self, resolved: &Path, at: usize) -> Result<usize> {
        if self.sources.len() >= 4096 {
            return Err(Error::new(at, "input file limit exceeded"));
        }
        let read_error =
            |err: std::io::Error| Error::new(at, format!("input {}: {err}", resolved.display()));
        let mut bytes = Vec::new();
        File::open(resolved)
            .map_err(read_error)?
            .take(self.input_budget as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(read_error)?;
        self.append_source(resolved, bytes, at, None)
    }

    pub fn remote_source(
        &mut self,
        bundle: &'static str,
        member: &str,
        bytes: &[u8],
        at: usize,
        package: bool,
    ) -> Result<()> {
        let path = PathBuf::from(format!("TeX Live/{bundle}/{member}"));
        if self.active.len() >= 64 || self.sources.len() >= 4096 {
            return Err(Error::new(at, "input file limit exceeded"));
        }
        if self.active.iter().any(|file| file.path == path) {
            return Err(Error::new(at, format!("input cycle involving {member}")));
        }
        let origin = &self.sources[self.sources.partition_point(|f| f.start <= at) - 1];
        let requested_at = origin
            .remote
            .as_ref()
            .map_or(at, |remote| remote.requested_at);
        let remote = RemoteSource {
            bundle,
            member: member.to_owned(),
            requested_at,
        };
        let start = self.append_source(&path, bytes.to_vec(), at, Some(remote))?;
        if package {
            self.stack.push(Token {
                at,
                length: PACKAGE_END,
            });
        }
        self.active.push(ActiveFile {
            parent_tokens: self.stack.len(),
            path,
            chapter_include: false,
        });
        self.stack
            .extend(Self::lex(&self.text[start..], start, true));
        Ok(())
    }

    fn append_source(
        &mut self,
        path: &Path,
        bytes: Vec<u8>,
        at: usize,
        remote: Option<RemoteSource>,
    ) -> Result<usize> {
        self.input_budget = self
            .input_budget
            .checked_sub(bytes.len())
            .ok_or_else(|| Error::new(at, "input byte limit exceeded"))?;
        let mut body = match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(err) if self.latin1 => err.into_bytes().into_iter().map(char::from).collect(),
            Err(_) => return Err(Error::new(at, "source is not valid UTF-8")),
        };
        if !body.is_empty() && !body.ends_with('\n') {
            body.push('\n');
        }
        self.text.push('\n'); // Separate file ranges even when a source is empty.
        let start = self.text.len();
        self.sources.push(Source {
            generated: false,
            remote,
            path: path.to_owned(),
            start,
        });
        self.text.push_str(&body);
        Ok(start)
    }

    fn lex(source: &str, base: usize, package: bool) -> Vec<Token> {
        let letter = |c: char| c.is_ascii_alphabetic() || (package && c == '@');
        let mut tokens: Vec<Token> = Vec::new();
        let mut chars = source.char_indices().peekable();
        let mut newlines = 0;
        let mut url_argument = false;
        let mut url_depth = 0usize;
        while let Some((at, c)) = chars.next() {
            if c == '%' && url_depth == 0 {
                for (_, ch) in chars.by_ref() {
                    if ch == '\n' {
                        break;
                    }
                }
                continue;
            }
            if c.is_ascii_whitespace() {
                newlines += usize::from(c == '\n');
                if let Some(last) = tokens
                    .last_mut()
                    .filter(|t| matches!(t.length, SPACE | PARAGRAPH))
                {
                    if newlines >= 2 {
                        last.length = PARAGRAPH;
                    }
                } else {
                    tokens.push(Token {
                        length: SPACE,
                        at: base + at,
                    });
                }
                continue;
            }
            newlines = 0;
            if c == '\\' {
                if chars.peek().is_some_and(|(_, c)| letter(*c)) {
                    while chars.next_if(|(_, c)| letter(*c)).is_some() {}
                } else {
                    chars.next();
                }
            }
            let end = chars.peek().map_or(source.len(), |(i, _)| *i);
            let token = &source[at..end];
            if url_depth > 0 {
                match token {
                    "{" => url_depth += 1,
                    "}" => url_depth -= 1,
                    _ => (),
                }
            } else {
                if url_argument && token == "{" {
                    url_depth = 1;
                }
                // Percent is literal inside a braced URL or the target of href.
                url_argument = matches!(token, r"\url" | r"\nolinkurl" | r"\href");
            }
            tokens.push(Token {
                length: end - at,
                at: base + at,
            });
        }
        tokens.reverse();
        tokens
    }
    pub fn text(&self, token: Token) -> &str {
        match token.length {
            SPACE => " ",
            PARAGRAPH => "\n\n",
            GROUP_END => "}",
            ENV_END => "\0environment",
            CLASS_END => "\0endclass",
            PACKAGE_END => "\0endpackage",
            CLEAR_PAGE => r"\clearpage",
            len => &self.text[token.at..token.at + len],
        }
    }
    pub fn peek(&self) -> &str {
        self.stack.last().map_or("", |&t| self.text(t))
    }
    pub fn next_nonspace(&self) -> &str {
        self.stack
            .iter()
            .rev()
            .map(|&t| self.text(t))
            .find(|s| !matches!(*s, " " | "\n\n"))
            .unwrap_or("")
    }
    pub fn position(&self) -> usize {
        self.stack.last().map_or(self.eof, |t| t.at)
    }
    pub fn error(&self, msg: impl Into<String>) -> Error {
        Error::new(self.position(), msg)
    }
    pub fn pop(&mut self) -> Result<Token> {
        while self.active.len() > 1 && self.active.last().unwrap().parent_tokens >= self.stack.len()
        {
            self.active.pop();
        }
        self.stack
            .pop()
            .ok_or_else(|| self.error("unexpected end of document"))
    }
    pub fn eat(&mut self, text: &str) -> bool {
        if self.peek() != text {
            return false;
        }
        self.pop().expect("matched token");
        true
    }
    pub fn expect(&mut self, text: &str) -> Result<()> {
        if self.eat(text) {
            Ok(())
        } else {
            Err(self.error(format!("expected {text}")))
        }
    }
    pub fn keyword(&mut self, word: &str) -> bool {
        if !word.is_ascii() || self.stack.len() < word.len() {
            return false;
        }
        if !self
            .stack
            .iter()
            .rev()
            .take(word.len())
            .zip(word.bytes())
            .all(|(t, c)| self.text(*t).as_bytes() == [c])
        {
            return false;
        }
        for _ in word.bytes() {
            self.pop().expect("matched keyword");
        }
        true
    }
    pub fn spaces(&mut self) {
        while matches!(self.peek(), " " | "\n\n") {
            self.pop().expect("matched whitespace");
        }
    }
    pub fn group(&mut self) -> Result<Vec<Token>> {
        self.spaces();
        self.expect("{")?;
        let mut depth = 1;
        let mut tokens = Vec::new();
        loop {
            let t = self.pop()?;
            match self.text(t) {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => (),
            }
            tokens.push(t);
        }
        Ok(tokens)
    }
    /// Read verbatim lines from this source without expanding or executing their contents.
    pub fn listing(&mut self, at: usize, env: &str) -> Result<String> {
        let file_end = self
            .sources
            .iter()
            .find(|f| f.start > at)
            .map_or(self.text.len(), |f| f.start - 1);
        let src = &self.text[at..file_end];
        let start = src
            .find('\n')
            .ok_or_else(|| Error::new(at, "expected a listing on the next line"))?
            + 1;
        let terminator = format!(r"\end{{{env}}}");
        let mut end = start;
        for line in src[start..].split_inclusive('\n') {
            if line.trim() == terminator {
                let marker = at + end + line.find('\\').unwrap();
                let body = src[start..end].to_owned();
                while self
                    .stack
                    .last()
                    .is_some_and(|t| t.at >= at && t.at < marker)
                {
                    self.pop()?;
                }
                if self.position() != marker {
                    return Err(Error::new(at, "verbatim listing must be literal source"));
                }
                self.expect(r"\end")?;
                if self.argument()? != env {
                    return Err(Error::new(at, "invalid listing terminator"));
                }
                return Ok(body);
            }
            end += line.len();
        }
        Err(Error::new(at, format!("unterminated {env} listing")))
    }
    pub fn link_target(&mut self) -> Result<String> {
        Ok(self
            .group()?
            .into_iter()
            .map(|t| match self.text(t) {
                s @ (r"\%" | r"\#" | r"\&" | r"\_" | r"\$" | r"\{" | r"\}") => &s[1..],
                s => s,
            })
            .collect())
    }

    pub fn command_name(&mut self) -> Result<String> {
        self.spaces();
        if self.peek() == "{" {
            self.argument()
        } else {
            let token = self.pop()?;
            Ok(self.text(token).to_owned())
        }
    }

    pub fn argument(&mut self) -> Result<String> {
        Ok(self.group()?.into_iter().map(|t| self.text(t)).collect())
    }
    pub fn optional_tokens(&mut self) -> Result<Vec<Token>> {
        self.spaces();
        let mut tokens = Vec::new();
        if self.eat("[") {
            let mut depth = 0usize;
            loop {
                let t = self.pop()?;
                match self.text(t) {
                    "]" if depth == 0 => break,
                    "{" => depth += 1,
                    "}" => {
                        depth = depth.checked_sub(1).ok_or_else(|| {
                            Error::new(t.at, "unmatched brace in optional argument")
                        })?
                    }
                    _ => (),
                }
                tokens.push(t);
            }
        }
        Ok(tokens)
    }
    pub fn options(&mut self) -> Result<String> {
        Ok(self
            .optional_tokens()?
            .into_iter()
            .map(|t| self.text(t))
            .collect())
    }
    pub fn close_environment(&mut self, body: &[Token], at: usize) -> Result<()> {
        self.stack.push(Token {
            at,
            length: ENV_END,
        });
        self.prepend(body, at)
    }

    pub fn eat_delimiter(&mut self, delimiter: &[Token]) -> bool {
        if self.stack.len() < delimiter.len()
            || !self
                .stack
                .iter()
                .rev()
                .zip(delimiter)
                .all(|(a, b)| self.text(*a) == self.text(*b))
        {
            return false;
        }
        for _ in delimiter {
            self.pop().expect("matched delimiter");
        }
        true
    }

    pub fn delimited_argument(&mut self, delimiter: &[Token], at: usize) -> Result<Vec<Token>> {
        let mut tokens = Vec::new();
        let (mut depth, mut pieces) = (0, 0);
        loop {
            if depth == 0 && self.eat_delimiter(delimiter) {
                break;
            }
            let t = self
                .pop()
                .map_err(|_| Error::new(at, "missing macro argument delimiter"))?;
            if depth == 0 {
                pieces += 1;
            }
            match self.text(t) {
                "{" => depth += 1,
                "}" if depth == 0 => {
                    return Err(Error::new(at, "missing macro argument delimiter"))
                }
                "}" => depth -= 1,
                _ => (),
            }
            tokens.push(t);
        }
        // One braced argument loses its outer braces, as in an undelimited argument.
        if pieces == 1 && tokens.first().is_some_and(|t| self.text(*t) == "{") {
            tokens.pop();
            tokens.remove(0);
        }
        Ok(tokens)
    }

    pub fn macro_argument(&mut self) -> Result<Vec<Token>> {
        self.spaces();
        if self.peek() == "{" {
            self.group()
        } else if matches!(
            self.peek(),
            "" | "}" | "\0endclass" | "\0endpackage" | "\0environment"
        ) {
            Err(self.error("expected a macro argument"))
        } else {
            Ok(vec![self.pop()?])
        }
    }

    pub fn push_group(&mut self, tokens: &[Token], at: usize) -> Result<()> {
        self.expansion_budget = self
            .expansion_budget
            .checked_sub(tokens.len() + 1)
            .ok_or_else(|| Error::new(at, "expansion limit exceeded"))?;
        self.stack.push(Token {
            at,
            length: GROUP_END,
        });
        self.stack.extend(tokens.iter().rev());
        Ok(())
    }
    pub fn expand(&mut self, body: &[Token], args: &[Vec<Token>], at: usize) -> Result<()> {
        let mut emitted = Vec::new();
        let mut iter = body.iter();
        while let Some(t) = iter.next() {
            let chunk = if self.text(*t) == "#" {
                let next = iter
                    .next()
                    .ok_or_else(|| Error::new(t.at, "invalid macro parameter"))?;
                if self.text(*next) == "#" {
                    std::slice::from_ref(next)
                } else {
                    let arg = self
                        .text(*next)
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|i| args.get(i))
                        .ok_or_else(|| Error::new(t.at, "invalid macro parameter"))?;
                    arg.as_slice()
                }
            } else {
                std::slice::from_ref(t)
            };
            self.expansion_budget = self
                .expansion_budget
                .checked_sub(chunk.len().max(1))
                .ok_or_else(|| Error::new(at, "macro expansion limit exceeded"))?;
            emitted.extend_from_slice(chunk);
        }
        self.stack.extend(emitted.into_iter().rev());
        Ok(())
    }
}
