//! Section counters and references are resolved before line breaking.
use crate::input::{Error, Result};
use crate::layout::{Block, Glyph};
use std::collections::HashMap;

pub enum Target {
    Heading(String),
    Citation(String),
    Rotation {
        content: Vec<Block>,
        nested: Vec<(Target, usize)>,
        degrees: f64,
        origin: crate::graphics::Origin,
    },
}

enum Value {
    Number(String),
    Box(crate::layout::math::MathBox),
}

#[derive(Default)]
pub struct Structure {
    counters: [usize; 4],
    equation_number: usize,
    float_numbers: [usize; 2],
    pub appendix: bool,
    pub current: Option<String>,
    labels: HashMap<String, String>,
    references: Vec<(Target, usize)>,
    citations: HashMap<String, String>,
}

impl Structure {
    pub fn step(&mut self, level: usize, chapters: bool) -> String {
        if level == 0 {
            self.equation_number = 0;
            self.float_numbers = [0; 2];
        }
        self.counters[level] += 1;
        self.counters[level + 1..].fill(0);
        let first = usize::from(!chapters);
        let number = self.counters[first..=level]
            .iter()
            .enumerate()
            .map(|(i, n)| {
                if i == 0 && self.appendix {
                    alphabetic(*n)
                } else {
                    n.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(".");
        self.current = Some(number.clone());
        number
    }

    pub fn appendix(&mut self) {
        self.counters = [0; 4];
        self.appendix = true;
        self.current = None;
    }
    pub fn caption(&mut self, figure: bool, chapters: bool) -> String {
        let counter = &mut self.float_numbers[usize::from(!figure)];
        *counter += 1;
        let chapter = self.counters[0];
        let number = if chapters && chapter > 0 {
            let prefix = if self.appendix {
                alphabetic(chapter)
            } else {
                chapter.to_string()
            };
            format!("{prefix}.{counter}")
        } else {
            counter.to_string()
        };
        self.current = Some(number.clone());
        number
    }
    pub fn equation(&mut self, chapters: bool, label: Option<(String, usize)>) -> Result<String> {
        self.equation_number += 1;
        let n = if chapters && self.counters[0] > 0 {
            format!("{}.{}", self.counters[0], self.equation_number)
        } else {
            self.equation_number.to_string()
        };
        if let Some((key, at)) = label {
            self.define_label(key, n.clone(), at)?;
        }
        Ok(n)
    }

    pub fn label(&mut self, key: String, at: usize) -> Result<()> {
        let number = self.current.clone().unwrap_or_default();
        self.define_label(key, number, at)
    }
    fn define_label(&mut self, key: String, number: String, at: usize) -> Result<()> {
        if self.labels.insert(key.clone(), number).is_some() {
            return Err(Error::new(at, format!("duplicate label {key}")));
        }
        Ok(())
    }

    pub fn reference_count(&self) -> usize {
        self.references.len()
    }

    pub fn defer_rotation(
        &mut self,
        start: usize,
        content: Vec<Block>,
        degrees: f64,
        origin: crate::graphics::Origin,
        at: usize,
    ) {
        let nested = self.references.split_off(start);
        self.reference(
            Target::Rotation {
                content,
                nested,
                degrees,
                origin,
            },
            at,
        );
    }

    pub fn reference(&mut self, key: Target, at: usize) {
        self.references.push((key, at));
    }

    pub fn bibliography_item(&mut self, key: String, number: String, at: usize) -> Result<()> {
        if self.citations.insert(key.clone(), number).is_some() {
            return Err(Error::new(at, format!("duplicate bibliography key {key}")));
        }
        Ok(())
    }

    pub fn citation_labels(&self) -> HashMap<String, String> {
        self.citations.clone()
    }

    pub fn resolve(
        mut self,
        blocks: &mut [Block],
        entries: Option<Block>,
        article: &crate::article::Article,
    ) -> Result<()> {
        if self.references.is_empty() && entries.is_none() {
            return Ok(());
        }
        let targets = std::mem::take(&mut self.references);
        self.resolve_content(blocks, targets, entries, article)
    }

    // A rotation containing forward references must use the final glyph widths.
    fn resolve_content(
        &self,
        blocks: &mut [Block],
        targets: Vec<(Target, usize)>,
        mut entries: Option<Block>,
        article: &crate::article::Article,
    ) -> Result<()> {
        let mut values = Vec::with_capacity(targets.len());
        for (target, at) in targets {
            let value = match target {
                Target::Heading(name) => Value::Number(
                    self.labels
                        .get(&name)
                        .ok_or_else(|| Error::new(at, format!("undefined reference {name}")))?
                        .clone(),
                ),
                Target::Citation(name) => Value::Number(
                    self.citations
                        .get(&name)
                        .ok_or_else(|| Error::new(at, format!("undefined citation {name}")))?
                        .clone(),
                ),
                Target::Rotation {
                    mut content,
                    nested,
                    degrees,
                    origin,
                } => {
                    self.resolve_content(&mut content, nested, None, article)?;
                    Value::Box(
                        crate::layout::rotated_box(&content, article, degrees, origin)
                            .map_err(|msg| Error::new(at, msg))?,
                    )
                }
            };
            values.push(value);
        }
        fn substitute(glyphs: &mut Vec<Glyph>, values: &mut impl Iterator<Item = Value>) {
            if !glyphs.iter().any(|g| g.c == '\0') {
                return;
            }
            let mut resolved = Vec::with_capacity(glyphs.len());
            for g in glyphs.drain(..) {
                if g.c == '\0' {
                    match values.next().expect("reference glyph") {
                        Value::Number(n) => {
                            resolved.extend(n.chars().map(|c| Glyph::new(c, g.style)))
                        }
                        Value::Box(body) => resolved.push(Glyph::formula(body, g.style)),
                    }
                    if let Some(last) = resolved.last_mut() {
                        last.after_line = g.after_line;
                    }
                } else {
                    resolved.push(g);
                }
            }
            *glyphs = resolved;
        }
        fn replace(
            blocks: &mut [Block],
            values: &mut impl Iterator<Item = Value>,
            entries: &mut Option<Block>,
        ) {
            for block in blocks {
                match block {
                    Block::Bibliography => *block = entries.take().expect("loaded bibliography"),
                    Block::Text(glyphs, _) | Block::Entry(_, glyphs) => substitute(glyphs, values),
                    Block::Table(_, rows) => {
                        for row in rows {
                            if let crate::layout::TableRow::Caption(_, text) = row {
                                substitute(text, values);
                            }
                            if let crate::layout::TableRow::Cells(cells, _) = row {
                                for cell in cells {
                                    replace(&mut cell.blocks, values, entries);
                                    substitute(&mut cell.text, values);
                                }
                            }
                        }
                    }
                    Block::FixedBox(_, _, children)
                    | Block::TitlePage(children)
                    | Block::WideTitle(children)
                    | Block::Float {
                        contents: children, ..
                    }
                    | Block::LetterIndent(children)
                    | Block::Frame(children)
                    | Block::Center(children)
                    | Block::List(children)
                    | Block::Mini(_, children) => replace(children, values, entries),
                    _ => {}
                }
            }
        }
        replace(blocks, &mut values.into_iter(), &mut entries);
        Ok(())
    }
}

pub(crate) fn alphabetic(mut number: usize) -> String {
    let mut digits = Vec::new();
    while number > 0 {
        number -= 1;
        digits.push((b'A' + (number % 26) as u8) as char);
        number /= 26;
    }
    digits.into_iter().rev().collect()
}
pub fn item_number(levels: &[i64], at: usize) -> Result<(String, String)> {
    let mut reference = String::new();
    let mut marker = String::new();
    for (depth, &number) in levels.iter().enumerate() {
        let number =
            usize::try_from(number).map_err(|_| Error::new(at, "invalid enumerate counter"))?;
        let value = match depth {
            0 => number.to_string(),
            1 | 3 if (1..=26).contains(&number) => {
                let start = if depth == 1 { b'a' } else { b'A' };
                char::from(start + number as u8 - 1).to_string()
            }
            2 => {
                let mut value = String::new();
                let mut n = number;
                for (unit, numeral) in [
                    (1000, "m"),
                    (900, "cm"),
                    (500, "d"),
                    (400, "cd"),
                    (100, "c"),
                    (90, "xc"),
                    (50, "l"),
                    (40, "xl"),
                    (10, "x"),
                    (9, "ix"),
                    (5, "v"),
                    (4, "iv"),
                    (1, "i"),
                ] {
                    value.push_str(&numeral.repeat(n / unit));
                    n %= unit;
                }
                value
            }
            _ => return Err(Error::new(at, "alphabetical item number out of range")),
        };
        marker = match depth {
            1 => format!("({value})"),
            _ => format!("{value}."),
        };
        if depth == 2 {
            reference.push(')');
        }
        if depth == 1 && levels.len() > 2 {
            reference.push('(');
        }
        reference.push_str(&value);
    }
    Ok((marker, reference))
}
