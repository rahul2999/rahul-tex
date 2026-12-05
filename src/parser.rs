use crate::article::{dimension, Article, Macro};
use crate::input::{Error, Input, Result};
use crate::layout::{Block, Face, Glyph, Style};
use std::collections::HashMap;

#[derive(Default)]
struct Flow {
    blocks: Vec<Block>,
    text: Vec<Glyph>,
}

impl Flow {
    fn flush(&mut self) {
        while self.text.last().is_some_and(|g| g.c == ' ') {
            self.text.pop();
        }
        if !self.text.is_empty() {
            self.blocks
                .push(Block::Text(std::mem::take(&mut self.text)));
        }
    }
    fn block(&mut self, b: Block) {
        self.flush();
        self.blocks.push(b);
    }
    fn space(&mut self, style: Style) {
        if self.text.last().is_some_and(|g| !matches!(g.c, ' ' | '\t')) {
            self.text.push(Glyph::new(' ', style));
        }
    }
}

struct Parser<'a> {
    input: Input<'a>,
    article: Article,
    macros: HashMap<String, Macro<'a>>,
}

impl Parser<'_> {
    fn group(&mut self, flow: &mut Flow, style: Style, depth: usize) -> Result<()> {
        self.input.spaces();
        self.input.expect("{")?;
        self.scope(flow, style, "}", depth + 1)
    }
    fn math(&mut self, end: &str, style: Style) -> Result<Vec<Glyph>> {
        let mut out = vec![];
        let mut has_base = false;
        let mut braces = 0usize;
        loop {
            self.input.spaces();
            let t = self.input.pop()?;
            if t.text == end && braces == 0 {
                return Ok(out);
            }
            match t.text {
                "{" => braces += 1,
                "}" if braces > 0 => braces -= 1,
                "^" if has_base => {
                    let braced = self.input.eat("{");
                    loop {
                        let t = self.input.pop()?;
                        let c = t
                            .text
                            .chars()
                            .next()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .ok_or_else(|| {
                                Error::new(t.at, "expected an alphanumeric superscript")
                            })?;
                        let mut g = Glyph::math(c, style);
                        g.raised = true;
                        out.push(g);
                        if !braced || self.input.eat("}") {
                            break;
                        }
                    }
                    has_base = false;
                }
                "=" | "+" | "-" | "*" | "/" => {
                    for c in [' ', t.text.chars().next().unwrap(), ' '] {
                        out.push(Glyph::math(c, style));
                    }
                    has_base = false;
                }
                "\\geq" => {
                    out.push(Glyph::math('≥', style));
                    has_base = false;
                }
                s if s.len() == 1
                    && (s.as_bytes()[0].is_ascii_alphanumeric() || "().".contains(s)) =>
                {
                    out.push(Glyph::math(s.as_bytes()[0] as char, style));
                    has_base = true;
                }
                _ => return Err(Error::new(t.at, "unsupported syntax in math")),
            }
        }
    }

    fn scope(&mut self, flow: &mut Flow, mut style: Style, end: &str, depth: usize) -> Result<()> {
        if depth > 64 {
            return Err(self
                .input
                .error("groups or environments are nested too deeply"));
        }
        loop {
            let t = self.input.pop()?;
            match t.text {
                "}" if end == "}" => return Ok(()),
                "\\end" => {
                    let name = self.input.argument()?;
                    if name == end {
                        return Ok(());
                    }
                    return Err(Error::new(t.at, format!("unexpected end of {name}")));
                }
                "{" => self.scope(flow, style, "}", depth + 1)?,
                " " => flow.space(style),
                "\n\n" | "\\par" => {
                    if !flow.text.is_empty() {
                        flow.block(Block::ParagraphBreak);
                    }
                }
                "\\\\" => flow.flush(),
                "\\hfill" => flow.text.push(Glyph::new('\t', style)),
                "\\vspace" => flow.block(Block::Gap(dimension(
                    &self.input.argument()?,
                    style.size,
                    t.at,
                )?)),
                "\\hrule" => {
                    self.input.spaces();
                    let mut height = 0.4;
                    if self.input.keyword("height") {
                        self.input.spaces();
                        let mut dim = String::new();
                        while self.input.peek().len() == 1
                            && self
                                .input
                                .peek()
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'.')
                        {
                            dim.push_str(self.input.pop()?.text);
                        }
                        height = dimension(&dim, style.size, t.at)?;
                    }
                    if height <= 0. {
                        return Err(Error::new(t.at, "rule height must be positive"));
                    }
                    flow.block(Block::Rule(height));
                }
                "\\section" => {
                    self.input.expect("*")?;
                    flow.flush();
                    flow.blocks.push(Block::Gap(6.));
                    self.group(
                        flow,
                        Style {
                            face: Face::Bold,
                            size: self.article.size * 1.65,
                            ..style
                        },
                        depth,
                    )?;
                    flow.flush();
                    flow.blocks.push(Block::Gap(6.));
                }
                "\\textbf" | "\\textit" | "\\texttt" => {
                    let face = match t.text {
                        "\\textbf" => style.face.bold(),
                        "\\textit" => style.face.italic(),
                        _ => Face::Mono,
                    };
                    self.group(flow, Style { face, ..style }, depth)?;
                }
                "\\Large" | "\\LARGE" | "\\small" | "\\normalsize" => {
                    style.size = self.article.size
                        * match t.text {
                            "\\Large" => 1.44,
                            "\\LARGE" => 1.728,
                            "\\small" => 0.91,
                            _ => 1.,
                        };
                    self.input.eat(" ");
                }
                "\\bfseries" => {
                    style.face = style.face.bold();
                    self.input.eat(" ");
                }
                "\\LaTeX" => {
                    self.input.expect("{")?;
                    self.input.expect("}")?;
                    flow.text
                        .extend("LaTeX".chars().map(|c| Glyph::new(c, style)));
                }
                "\\href" => {
                    let uri = self.input.argument()?;
                    if !["https://", "http://", "mailto:", "tel:"]
                        .iter()
                        .any(|s| uri.starts_with(s))
                        || uri.chars().any(|c| c.is_control())
                    {
                        return Err(Error::new(t.at, "unsupported hyperlink target"));
                    }
                    let link = self.article.links.len();
                    self.article.links.push(uri);
                    self.group(
                        flow,
                        Style {
                            link: Some(link),
                            ..style
                        },
                        depth,
                    )?;
                }
                "\\faGlobe" | "\\faEnvelope" | "\\faPhone" | "\\faLinkedinIn" => {
                    let c = match t.text {
                        "\\faGlobe" => '🌐',
                        "\\faEnvelope" => '✉',
                        "\\faPhone" => '☎',
                        _ => 'ⓘ',
                    };
                    flow.text.push(Glyph::new(c, style));
                }
                "\\[" => flow.block(Block::Display(self.math(
                    "\\]",
                    Style {
                        size: style.size * 1.25,
                        ..style
                    },
                )?)),
                "$" => flow.text.extend(self.math("$", style)?),
                "\\begin" => {
                    let env = self.input.argument()?;
                    let mut inner = Flow::default();
                    match env.as_str() {
                        "itemize" => {
                            self.scope(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            flow.block(Block::List(inner.blocks));
                        }
                        "minipage" => {
                            let align = self.input.options()?;
                            if align != "t" && !align.is_empty() {
                                return Err(Error::new(t.at, "expected top-aligned minipage"));
                            }
                            let w = self.input.argument()?;
                            let fraction = w
                                .trim()
                                .strip_suffix("\\textwidth")
                                .and_then(|v| {
                                    if v.trim().is_empty() {
                                        Some(1.)
                                    } else {
                                        v.trim().parse::<f64>().ok()
                                    }
                                })
                                .filter(|v| v.is_finite() && *v > 0. && *v <= 1.)
                                .ok_or_else(|| {
                                    Error::new(t.at, "expected a fraction of \\textwidth")
                                })?;
                            self.scope(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            flow.block(Block::Mini(fraction, inner.blocks));
                        }
                        _ => {
                            return Err(Error::new(t.at, format!("unsupported environment {env}")))
                        }
                    }
                }
                "\\item" if end == "itemize" => flow.block(Block::Item),
                s if self.macros.contains_key(s) => {
                    let m = &self.macros[s];
                    let mut args = Vec::new();
                    for _ in 0..m.count {
                        args.push(self.input.group()?);
                    }
                    self.input.expand(&m.body, &args, t.at)?;
                }
                "\\%" | "\\$" | "\\#" | "\\&" | "\\_" | "\\{" | "\\}" => flow
                    .text
                    .push(Glyph::new(t.text.as_bytes()[1] as char, style)),
                s if s.starts_with('\\') => {
                    return Err(Error::new(t.at, format!("unsupported command {s}")))
                }
                s => {
                    let c = s.chars().next().unwrap();
                    if (c.is_ascii_graphic() && !"}$#&_^~".contains(c)) || c == '’' {
                        flow.text.push(Glyph::new(c, style));
                    } else {
                        return Err(Error::new(
                            t.at,
                            format!("unsupported text character {c:?}"),
                        ));
                    }
                }
            }
        }
    }
}

pub fn parse(source: &str) -> Result<Article> {
    let mut p = Parser {
        input: Input::new(source),
        article: Article::default(),
        macros: HashMap::new(),
    };
    p.article.preamble(&mut p.input, &mut p.macros)?;
    let style = Style {
        face: Face::Roman,
        size: p.article.size,
        link: None,
    };
    let mut flow = Flow::default();
    p.scope(&mut flow, style, "document", 0)?;
    p.input.spaces();
    if !p.input.peek().is_empty() {
        return Err(p.input.error("unexpected input after document"));
    }
    flow.flush();
    p.article.blocks = flow.blocks;
    Ok(p.article)
}
