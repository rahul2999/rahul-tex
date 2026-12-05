use crate::layout::{Block, Face, Glyph, Kind};

pub struct Error {
    pub offset: usize,
    pub message: String,
}
type Result<T> = std::result::Result<T, Error>;

struct Parser<'a> {
    source: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn error(&self, message: impl Into<String>) -> Error {
        Error {
            offset: self.pos,
            message: message.into(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.source[self.pos..].chars().next()
    }

    fn take(&mut self, literal: &str) -> bool {
        if !self.source[self.pos..].starts_with(literal) {
            return false;
        }
        self.pos += literal.len();
        true
    }

    fn expect(&mut self, literal: &str) -> Result<()> {
        if self.take(literal) {
            Ok(())
        } else {
            Err(self.error(format!("expected {literal}")))
        }
    }

    // A comment consumes its terminating newline. A blank line starts a new paragraph.
    fn whitespace(&mut self) -> (bool, usize) {
        let mut space = false;
        let mut newlines = 0;
        while let Some(c) = self.peek() {
            if self.take("%") {
                let rest = &self.source[self.pos..];
                self.pos += rest.find('\n').map_or(rest.len(), |i| i + 1);
            } else if c.is_ascii_whitespace() {
                space = true;
                newlines += usize::from(c == '\n');
                self.pos += 1;
            } else {
                break;
            }
        }
        (space, newlines)
    }

    fn command(&mut self) -> &'a str {
        self.pos += 1; // backslash
        let start = self.pos;
        if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                self.pos += 1;
            }
        } else if let Some(c) = self.peek() {
            self.pos += c.len_utf8();
        }
        &self.source[start..self.pos]
    }

    fn group(&mut self, face: Face, depth: usize, out: &mut Vec<Glyph>) -> Result<()> {
        if depth > 64 {
            return Err(self.error("text groups are nested too deeply"));
        }
        self.expect("{")?;
        loop {
            let (space, newlines) = self.whitespace();
            if newlines > 1 {
                return Err(self.error("paragraph break in inline text"));
            }
            if space {
                out.push(Glyph::new(' ', face));
            }
            if self.take("}") {
                return Ok(());
            }
            self.inline(face, depth, out)?;
        }
    }

    fn inline(&mut self, face: Face, depth: usize, out: &mut Vec<Glyph>) -> Result<()> {
        match self.peek() {
            Some('{') => self.group(face, depth + 1, out),
            Some('\\') => {
                let offset = self.pos;
                match self.command() {
                    "LaTeX" => {
                        self.expect("{}")?;
                        out.extend("LaTeX".chars().map(|c| Glyph::new(c, face)));
                    }
                    "texttt" => {
                        self.whitespace();
                        self.group(Face::Mono, depth + 1, out)?;
                    }
                    s @ ("%" | "$" | "#" | "&" | "_" | "{" | "}") => {
                        out.push(Glyph::new(s.as_bytes()[0] as char, face));
                    }
                    s => {
                        return Err(Error {
                            offset,
                            message: format!("unsupported command \\{s}"),
                        })
                    }
                }
                Ok(())
            }
            Some(c) if c.is_ascii_graphic() && !"}$#&_^~".contains(c) => {
                self.pos += 1;
                out.push(Glyph::new(c, face));
                Ok(())
            }
            Some(c) => Err(self.error(format!("unsupported text character {c:?}"))),
            None => Err(self.error("unexpected end of input")),
        }
    }

    fn equation(&mut self) -> Result<Vec<Glyph>> {
        let mut out = Vec::new();
        let mut has_base = false;
        loop {
            self.whitespace();
            if self.take("\\]") {
                return Ok(out);
            }
            if self.take("^") {
                if !has_base {
                    return Err(self.error("superscript needs a preceding base"));
                }
                let braced = self.take("{");
                loop {
                    let c = self
                        .peek()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .ok_or_else(|| self.error("expected a letter or digit in superscript"))?;
                    self.pos += 1;
                    let mut g = Glyph::math(c);
                    g.raised = true;
                    out.push(g);
                    if !braced || self.take("}") {
                        break;
                    }
                }
                has_base = false;
            } else if let Some(c) = self.peek() {
                if c.is_ascii_alphanumeric() || "().".contains(c) {
                    out.push(Glyph::math(c));
                    has_base = true;
                } else if "=+-*/".contains(c) {
                    out.extend([' ', c, ' '].map(Glyph::math));
                    has_base = false;
                } else {
                    return Err(self.error("unsupported syntax in display math"));
                }
                self.pos += 1;
            } else {
                return Err(self.error("unclosed display math"));
            }
        }
    }

    fn document(&mut self) -> Result<Vec<Block>> {
        self.whitespace();
        self.expect("\\documentclass")?;
        self.whitespace();
        self.expect("{article}")?;
        self.whitespace();
        self.expect("\\begin{document}")?;
        let mut blocks = Vec::new();
        let mut text = Vec::new();
        loop {
            let (space, newlines) = self.whitespace();
            let rest = &self.source[self.pos..];
            if newlines > 1
                || rest.starts_with("\\section*")
                || rest.starts_with("\\[")
                || rest.starts_with("\\end{document}")
            {
                if !text.is_empty() {
                    blocks.push(Block {
                        kind: Kind::Paragraph,
                        glyphs: std::mem::take(&mut text),
                    });
                }
            } else if space && !text.is_empty() {
                text.push(Glyph::new(' ', Face::Roman));
            }
            if self.take("\\end{document}") {
                self.whitespace();
                if self.peek().is_some() {
                    return Err(self.error("unexpected input after document"));
                }
                return Ok(blocks);
            }
            if self.take("\\section*") {
                self.whitespace();
                let mut glyphs = Vec::new();
                self.group(Face::Bold, 1, &mut glyphs)?;
                blocks.push(Block {
                    kind: Kind::Heading,
                    glyphs,
                });
            } else if self.take("\\[") {
                blocks.push(Block {
                    kind: Kind::Display,
                    glyphs: self.equation()?,
                });
            } else if self.peek().is_none() {
                return Err(self.error("expected \\end{document}"));
            } else {
                self.inline(Face::Roman, 0, &mut text)?;
            }
        }
    }
}

pub fn parse(source: &str) -> Result<Vec<Block>> {
    Parser { source, pos: 0 }.document()
}
