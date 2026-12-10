use super::*;

impl Parser<'_> {
    pub(super) fn circle(&mut self, flow: &mut Flow, style: Style, at: usize) -> Result<()> {
        self.input.spaces();
        let command = self.input.pop()?;
        let filled = match self.input.text(command) {
            r"\draw" => false,
            r"\fill" => true,
            _ => return Err(Error::new(at, "expected an inline draw or fill command")),
        };
        let paint = self.input.options()?;
        let color = if paint.is_empty() {
            style.color
        } else {
            Some(self.article.colors.resolve("", paint.trim(), at)?)
        };
        let mut spec = String::new();
        while !self.input.eat(";") {
            let t = self.input.pop()?;
            spec.push_str(self.input.text(t));
            if spec.len() > 256 {
                return Err(Error::new(at, "unsupported inline drawing path"));
            }
        }
        let (point, radius) = spec
            .split_once("circle")
            .ok_or_else(|| Error::new(at, "expected a circle path"))?;
        let pair = point
            .trim()
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .and_then(|s| s.split_once(','));
        if !pair.is_some_and(|(x, y)| {
            [x, y]
                .iter()
                .all(|s| s.trim().parse::<f64>().is_ok_and(f64::is_finite))
        }) {
            return Err(Error::new(at, "invalid circle center"));
        }
        let dim = radius
            .trim()
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .ok_or_else(|| Error::new(at, "expected a circle radius"))?;
        let radius = dimension(dim, style.size, at)?;
        if radius <= 0. {
            return Err(Error::new(at, "expected a positive circle radius"));
        }
        let body = crate::layout::math::MathBox {
            width: 2. * radius,
            ascent: 2. * radius,
            descent: 0.,
            marks: vec![crate::layout::Positioned {
                x: 0.,
                y: 0.,
                mark: crate::layout::Mark::Circle {
                    radius,
                    color,
                    filled,
                },
            }],
        };
        flow.text.push(Glyph::formula(body, style));
        Ok(())
    }
    pub(super) fn directory_tree(
        &mut self,
        flow: &mut Flow,
        style: Style,
        depth: usize,
        at: usize,
    ) -> Result<()> {
        let tokens = self.input.group()?;
        let space = |s: &str| matches!(s, " " | "\n\n");
        let mut pos = 0;
        let mut previous = 0;
        while pos < tokens.len() {
            while pos < tokens.len() && space(self.input.text(tokens[pos])) {
                pos += 1;
            }
            if pos == tokens.len() {
                break;
            }
            if self.input.text(tokens[pos]) != "." {
                return Err(Error::new(at, "expected a directory tree depth"));
            }
            pos += 1;
            let start = pos;
            while pos < tokens.len()
                && self
                    .input
                    .text(tokens[pos])
                    .bytes()
                    .all(|b| b.is_ascii_digit())
            {
                pos += 1;
            }
            let raw: String = tokens[start..pos]
                .iter()
                .map(|&t| self.input.text(t))
                .collect();
            let level = raw
                .parse::<usize>()
                .ok()
                .filter(|&n| n >= 1 && n <= previous + 1 && n <= 32)
                .ok_or_else(|| Error::new(at, "invalid directory tree depth"))?;
            previous = level;
            while pos < tokens.len() && space(self.input.text(tokens[pos])) {
                pos += 1;
            }
            let start = pos;
            while pos < tokens.len()
                && !(self.input.text(tokens[pos]) == "."
                    && (pos + 1 == tokens.len() || space(self.input.text(tokens[pos + 1]))))
            {
                pos += 1;
            }
            if pos == start || pos == tokens.len() {
                return Err(Error::new(
                    at,
                    "expected a directory tree name followed by a period",
                ));
            }
            let label = &tokens[start..pos];
            pos += 1;
            flow.flush();
            let mono = Style {
                face: Face::Mono,
                ..style
            };
            if level > 1 {
                flow.text.extend(
                    format!("{}|-- ", "\u{a0}\u{a0}".repeat(level - 2))
                        .chars()
                        .map(|c| Glyph::new(c, mono)),
                );
            }
            self.input.push_group(label, at)?;
            self.nested(flow, mono, "}", depth + 1)?;
            flow.flush();
        }
        Ok(())
    }

    pub(super) fn listing(&mut self, flow: &mut Flow, style: Style, at: usize) -> Result<()> {
        let options = self.input.options()?;
        let mut numbers = false;
        let mut frame = false;
        for opt in options.split(',').map(str::trim) {
            match opt {
                "" => (),
                "linenos" => numbers = true,
                "frame=lines" => frame = true,
                _ => return Err(Error::new(at, format!("unsupported listing option {opt}"))),
            }
        }
        let language = self.input.argument()?;
        if !matches!(language.as_str(), "text" | "java") {
            return Err(Error::new(
                at,
                "supported listing languages are text and java",
            ));
        }
        self.listing_body(flow, style, at, "minted", &language, (numbers, frame))
    }

    pub(super) fn listing_body(
        &mut self,
        flow: &mut Flow,
        style: Style,
        at: usize,
        env: &str,
        language: &str,
        (numbers, frame): (bool, bool),
    ) -> Result<()> {
        let text = self.input.listing(at, env)?;
        let mono = Style {
            face: Face::Mono,
            ..style
        };
        let mut comment = false;
        let mut lines = Vec::new();
        for line in text.lines() {
            let line = line.replace('\t', "    ");
            if !line.chars().all(|c| {
                c.is_ascii_graphic()
                    || c == ' '
                    || (env == "verbatim" && crate::fonts::extended(c).is_some())
            }) {
                return Err(Error::new(at, "expected printable ASCII in listing"));
            }
            let mut glyphs = Vec::new();
            if language == "java" {
                java_line(&line, &mut comment, mono, &mut glyphs);
            } else {
                spelling(&line, mono, &mut glyphs);
            }
            lines.push(glyphs);
        }
        flow.block(Block::Listing {
            lines,
            style: mono,
            numbers,
            frame,
        });
        Ok(())
    }
}
fn spelling(s: &str, style: Style, out: &mut Vec<Glyph>) {
    out.extend(
        s.chars()
            .map(|c| Glyph::new(if c == ' ' { '\u{a0}' } else { c }, style)),
    );
}
fn java_line(mut s: &str, comment: &mut bool, style: Style, out: &mut Vec<Glyph>) {
    while !s.is_empty() {
        let bytes = s.as_bytes();
        let (n, color) = if *comment || s.starts_with("/*") {
            let skip = if *comment { 0 } else { 2 };
            let end = s[skip..].find("*/").map(|n| skip + n + 2);
            *comment = end.is_none();
            (end.unwrap_or(s.len()), Some([74, 102, 83]))
        } else if s.starts_with("//") {
            (s.len(), Some([74, 102, 83]))
        } else if matches!(bytes[0], b'"' | b'\'') {
            let mut i = 1;
            while i < bytes.len() {
                let ch = bytes[i];
                i += 1;
                if ch == bytes[0] {
                    break;
                }
                if ch == b'\\' && i < bytes.len() {
                    i += 1;
                }
            }
            (i, Some([145, 67, 39]))
        } else if bytes[0].is_ascii_alphabetic() || bytes[0] == b'_' {
            let n = bytes
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                .count();
            let keyword = matches!(
                &s[..n],
                "public"
                    | "private"
                    | "protected"
                    | "static"
                    | "final"
                    | "class"
                    | "interface"
                    | "package"
                    | "import"
                    | "void"
                    | "int"
                    | "boolean"
                    | "new"
                    | "return"
                    | "if"
                    | "else"
                    | "for"
                    | "while"
                    | "try"
                    | "catch"
                    | "throw"
                    | "throws"
                    | "true"
                    | "false"
                    | "null"
                    | "this"
                    | "extends"
                    | "implements"
            );
            (
                n,
                if keyword {
                    Some([52, 72, 150])
                } else {
                    style.color
                },
            )
        } else {
            (1, style.color)
        };
        spelling(&s[..n], Style { color, ..style }, out);
        s = &s[n..];
    }
}
