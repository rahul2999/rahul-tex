use super::{Flow, Parser};
use crate::input::{Error, Result};
use crate::layout::math::{Alignment, EquationRow, MathBox};
use crate::layout::{Glyph, Style};

enum End<'a> {
    Token(&'a str),
    Cell,
}

impl Parser<'_> {
    pub(super) fn math(&mut self, end: &str, style: Style, depth: usize) -> Result<Vec<Glyph>> {
        let content = self.math_sequence(End::Token(end), style, end == r"\]", depth)?;
        self.input.expect(end)?;
        Ok(content)
    }

    fn math_sequence(
        &mut self,
        end: End,
        mut style: Style,
        display: bool,
        depth: usize,
    ) -> Result<Vec<Glyph>> {
        let mut out = Vec::new();
        loop {
            self.input.spaces();
            let next = self.input.peek();
            if match end {
                End::Token(token) => next == token,
                End::Cell => matches!(
                    next,
                    "&" | r"\\" | r"\end" | r"\label" | r"\notag" | r"\nonumber"
                ),
            } {
                return Ok(out);
            }
            if next == r"\color" && self.article.xcolor {
                let t = self.input.pop()?;
                style.color = Some(self.read_color(t.at)?);
                continue;
            }
            if next == r"\ifnum" {
                let t = self.input.pop()?;
                self.input.numeric_conditional(&self.macros, t.at)?;
                continue;
            }
            if let Some(m) = self.macros.get(next) {
                let token = self.input.pop()?;
                m.expand(self.input, token.at)?;
                continue;
            }
            let atom = self.math_atom(style, display, depth)?;
            self.input.spaces();
            if !matches!(self.input.peek(), "^" | "_") {
                out.extend(atom);
                continue;
            }
            let mut upper = None;
            let mut lower = None;
            while matches!(self.input.peek(), "^" | "_") {
                let sub = self.input.eat("_");
                if !sub {
                    self.input.expect("^")?;
                }
                let slot = if sub { &mut lower } else { &mut upper };
                if slot.is_some() {
                    return Err(self.input.error("duplicate math script"));
                }
                let script_style = Style {
                    size: (style.size * 0.7).max(1.),
                    ..style
                };
                let arg = self.math_atom(script_style, false, depth + 1)?;
                if arg.is_empty() {
                    return Err(self.input.error("expected a nonempty math script"));
                }
                *slot = Some(MathBox::from_glyphs(&arg));
                self.input.spaces();
            }
            out.push(Glyph::formula(
                MathBox::scripts(MathBox::from_glyphs(&atom), upper, lower, style.size),
                style,
            ));
        }
    }

    fn math_atom(&mut self, style: Style, display: bool, depth: usize) -> Result<Vec<Glyph>> {
        if depth >= 64 {
            return Err(self.input.error("math nesting limit exceeded"));
        }
        self.input.spaces();
        let t = self.input.pop()?;
        let text = self.input.text(t);
        let glyph = match text {
            r"\textcolor" if self.article.xcolor => {
                let color = Some(self.read_color(t.at)?);
                self.input.spaces();
                self.input.expect("{")?;
                let content = self.math_sequence(
                    End::Token("}"),
                    Style { color, ..style },
                    display,
                    depth + 1,
                )?;
                self.input.expect("}")?;
                return Ok(content);
            }
            r"\rotatebox" if self.article.graphics => {
                let mut rotated = Flow::default();
                self.rotate_box(&mut rotated, style, depth, t.at)?;
                if !rotated.blocks.is_empty() || rotated.text.iter().any(|g| g.c == '\0') {
                    return Err(Error::new(
                        t.at,
                        "a rotated math atom requires text or a table without references",
                    ));
                }
                return Ok(rotated.text);
            }
            r"\text" if self.article.amsmath => {
                self.input.spaces();
                self.input.expect("{")?;
                let leading = self.input.eat(" ");
                let mut text = Flow::default();
                self.nested(&mut text, style, "}", depth + 1)?;
                if !text.blocks.is_empty() || text.text.iter().any(|g| g.c == '\0') {
                    return Err(Error::new(
                        t.at,
                        "math text requires inline content without references",
                    ));
                }
                if leading {
                    text.text.insert(0, Glyph::new(' ', style));
                }
                Glyph::formula(MathBox::from_glyphs(&text.text), style)
            }
            r"\operatorname" if self.article.amsmath => {
                let name = self.input.argument()?;
                crate::article::Article::check_operator(&name, t.at)?;
                self.math_operator(&name, style)
            }
            op if self.article.operators.contains_key(op) => {
                self.math_operator(&self.article.operators[op], style)
            }
            r"\sin" | r"\cos" | r"\tan" | r"\log" | r"\ln" | r"\exp" | r"\det" | r"\dim"
            | r"\min" | r"\max" => self.math_operator(&text[1..], style),
            "{" => {
                let body = self.math_sequence(End::Token("}"), style, display, depth + 1)?;
                self.input.expect("}")?;
                return Ok(body);
            }
            r"\frac" | r"\dfrac" | r"\tfrac" => {
                let large = text == r"\dfrac" || (display && text != r"\tfrac");
                let smaller = Style {
                    size: if large {
                        style.size
                    } else {
                        (style.size * 0.78).max(1.)
                    },
                    ..style
                };
                let top = self.math_atom(smaller, false, depth + 1)?;
                let bottom = self.math_atom(smaller, false, depth + 1)?;
                Glyph::formula(
                    MathBox::fraction(
                        MathBox::from_glyphs(&top),
                        MathBox::from_glyphs(&bottom),
                        style,
                    ),
                    style,
                )
            }
            r"\sqrt" => {
                self.input.spaces();
                let index = if self.input.eat("[") {
                    let small = Style {
                        size: (style.size * 0.55).max(1.),
                        ..style
                    };
                    let degree = self.math_sequence(End::Token("]"), small, false, depth + 1)?;
                    self.input.expect("]")?;
                    Some(MathBox::from_glyphs(&degree))
                } else {
                    None
                };
                let body = self.math_atom(style, display, depth + 1)?;
                Glyph::formula(
                    MathBox::radical(MathBox::from_glyphs(&body), index, style),
                    style,
                )
            }
            r"\begin" => {
                let env = self.input.argument()?;
                let fences = match env.as_str() {
                    "aligned" | "matrix" | "smallmatrix" => None,
                    "cases" if self.article.amsmath => Some(("{", "")),
                    "pmatrix" => Some(("(", ")")),
                    "bmatrix" => Some(("[", "]")),
                    "Bmatrix" => Some(("{", "}")),
                    "vmatrix" => Some(("|", "|")),
                    "Vmatrix" => Some(("||", "||")),
                    _ => {
                        return Err(Error::new(
                            t.at,
                            format!("unsupported math environment {env}"),
                        ))
                    }
                };
                let cell_style = if env == "smallmatrix" {
                    Style {
                        size: (style.size * 0.7).max(1.),
                        ..style
                    }
                } else {
                    style
                };
                let grid = self.equations(&env, cell_style, depth + 1)?.inline();
                Glyph::formula(
                    match fences {
                        Some((left, right)) => grid.fenced(left, right, style),
                        None => grid,
                    },
                    style,
                )
            }
            "=" | "+" | "-" | "*" | "/" | "<" | ">" => {
                return Ok([' ', text.as_bytes()[0] as char, ' ']
                    .map(|c| Glyph::math(c, style))
                    .into());
            }
            r"\quad" | r"\qquad" | r"\," => {
                let em = match text {
                    r"\quad" => 1.,
                    r"\qquad" => 2.,
                    _ => 1. / 6.,
                };
                Glyph::formula(
                    MathBox {
                        width: em * style.size,
                        ..Default::default()
                    },
                    style,
                )
            }
            r"\pm" => {
                return Ok([' ', '±', ' '].map(|c| Glyph::math(c, style)).into());
            }
            r"\geq" | r"\ge" => Glyph::math('≥', style),
            s if s.len() == 1
                && (s.as_bytes()[0].is_ascii_alphanumeric() || "().,[]!".contains(s)) =>
            {
                Glyph::math(s.as_bytes()[0] as char, style)
            }
            _ => return Err(Error::new(t.at, format!("unsupported math token {text:?}"))),
        };
        Ok(vec![glyph])
    }

    fn math_operator(&self, name: &str, style: Style) -> Glyph {
        let roman = Style {
            face: crate::layout::Face::Roman,
            ..style
        };
        let text: Vec<_> = name.chars().map(|c| Glyph::new(c, roman)).collect();
        let mut op = MathBox::from_glyphs(&text);
        if !matches!(
            self.input.next_nonspace(),
            "(" | "["
                | ")"
                | "]"
                | "^"
                | "_"
                | "="
                | "+"
                | "-"
                | "&"
                | r"\\"
                | r"\end"
                | r"\]"
                | r"\)"
                | "$"
                | "}"
        ) {
            op.width += style.size / 6.;
        }
        Glyph::formula(op, style)
    }

    pub(super) fn equations(&mut self, env: &str, style: Style, depth: usize) -> Result<Alignment> {
        let cases = env == "cases";
        let matrix = cases || env.ends_with("matrix");
        let aligned = matrix || matches!(env, "align" | "align*" | "aligned");
        let numbered = matches!(env, "equation" | "align");
        let mut rows = Vec::new();
        let mut cells = Vec::new();
        let mut cell = Vec::new();
        let mut label = None;
        let mut suppress = false;
        loop {
            cell.extend(self.math_sequence(End::Cell, style, !matrix, depth)?);
            let t = self.input.pop()?;
            match self.input.text(t) {
                "&" if cases && !cells.is_empty() => {
                    return Err(Error::new(t.at, "cases accepts at most two columns"))
                }
                "&" if aligned => cells.push(MathBox::from_glyphs(&std::mem::take(&mut cell))),
                r"\label" if numbered => {
                    if label.is_some() {
                        return Err(Error::new(t.at, "multiple labels on one equation"));
                    }
                    label = Some((self.input.argument()?, t.at));
                }
                r"\notag" | r"\nonumber" if numbered => suppress = true,
                ending @ (r"\end" | r"\\") => {
                    let last = ending == r"\end";
                    if last {
                        if self.input.argument()? != env {
                            return Err(Error::new(t.at, format!("expected end of {env}")));
                        }
                        if !rows.is_empty()
                            && cell.is_empty()
                            && cells.is_empty()
                            && label.is_none()
                            && !suppress
                        {
                            break;
                        }
                    } else if !aligned {
                        return Err(Error::new(t.at, "unexpected row break in equation"));
                    }
                    cells.push(MathBox::from_glyphs(&std::mem::take(&mut cell)));
                    if let Some((key, _)) = &label {
                        if let Some(id) = self.page_anchor(key) {
                            cells[0].place(MathBox::anchor(id), 0., 0.);
                        }
                    }
                    let number = if numbered && !suppress {
                        Some(
                            self.structure
                                .equation(self.article.class.chapters(), label.take())?,
                        )
                    } else {
                        if let Some((_, at)) = label {
                            return Err(Error::new(at, "label on an unnumbered equation"));
                        }
                        None
                    };
                    let after = if last {
                        0.
                    } else {
                        self.row_space(style, t.at)?
                    };
                    rows.push(EquationRow {
                        after,
                        cells: std::mem::take(&mut cells),
                        number,
                    });
                    suppress = false;
                    if last {
                        break;
                    }
                    self.input.spaces();
                }
                token => return Err(Error::new(t.at, format!("unexpected {token} in {env}"))),
            }
        }
        Ok(Alignment::new(rows, style, matrix, cases))
    }
}
