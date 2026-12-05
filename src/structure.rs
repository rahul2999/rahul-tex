//! Section counters and references are resolved before line breaking.
use crate::input::{Error, Result};
use crate::layout::{Block, Glyph};
use std::collections::HashMap;

pub enum Target {
    Heading(String),
    Citation(String),
}

#[derive(Default)]
pub struct Structure {
    counters: [usize; 4],
    equation_number: usize,
    pub current: Option<String>,
    labels: HashMap<String, String>,
    references: Vec<(Target, usize)>,
    citations: HashMap<String, String>,
}

impl Structure {
    pub fn step(&mut self, level: usize, chapters: bool) -> String {
        if level == 0 {
            self.equation_number = 0;
        }
        self.counters[level] += 1;
        self.counters[level + 1..].fill(0);
        let first = usize::from(!chapters);
        let number = self.counters[first..=level]
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(".");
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
        let number = self
            .current
            .clone()
            .ok_or_else(|| Error::new(at, "label needs a numbered heading or item"))?;
        self.define_label(key, number, at)
    }
    fn define_label(&mut self, key: String, number: String, at: usize) -> Result<()> {
        if self.labels.insert(key.clone(), number).is_some() {
            return Err(Error::new(at, format!("duplicate label {key}")));
        }
        Ok(())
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

    pub fn resolve(self, blocks: &mut [Block], mut entries: Option<Vec<Block>>) -> Result<()> {
        if self.references.is_empty() && entries.is_none() {
            return Ok(());
        }
        // The parser emits one reserved NUL glyph per reference, in reading order.
        // Keep its style so references wrap and measure like their final digits.
        let mut numbers = Vec::with_capacity(self.references.len());
        for (key, at) in self.references {
            numbers.push(match key {
                Target::Heading(name) => self
                    .labels
                    .get(&name)
                    .ok_or_else(|| Error::new(at, format!("undefined reference {name}")))?,
                Target::Citation(name) => self
                    .citations
                    .get(&name)
                    .ok_or_else(|| Error::new(at, format!("undefined citation {name}")))?,
            });
        }
        fn substitute<'a>(glyphs: &mut Vec<Glyph>, numbers: &mut impl Iterator<Item = &'a String>) {
            if !glyphs.iter().any(|g| g.c == '\0') {
                return;
            }
            let mut resolved = Vec::with_capacity(glyphs.len());
            for g in glyphs.drain(..) {
                if g.c == '\0' {
                    resolved.extend(
                        numbers
                            .next()
                            .expect("reference glyph")
                            .chars()
                            .map(|c| Glyph::new(c, g.style)),
                    );
                } else {
                    resolved.push(g);
                }
            }
            *glyphs = resolved;
        }
        fn replace<'a>(
            blocks: &mut [Block],
            numbers: &mut impl Iterator<Item = &'a String>,
            entries: &mut Option<Vec<Block>>,
        ) {
            for block in blocks {
                match block {
                    Block::Bibliography => {
                        *block = Block::List(entries.take().expect("loaded bibliography"))
                    }
                    Block::Text(glyphs) => substitute(glyphs, numbers),
                    Block::Table(_, rows) => {
                        for row in rows {
                            if let crate::layout::TableRow::Cells(cells) = row {
                                for cell in cells {
                                    substitute(cell, numbers);
                                }
                            }
                        }
                    }
                    Block::LetterIndent(children)
                    | Block::Frame(children)
                    | Block::Center(children)
                    | Block::List(children)
                    | Block::Mini(_, children) => replace(children, numbers, entries),
                    _ => {}
                }
            }
        }
        replace(blocks, &mut numbers.into_iter(), &mut entries);
        Ok(())
    }
}

pub fn item_number(levels: &[usize], at: usize) -> Result<(String, String)> {
    let mut reference = String::new();
    let mut marker = String::new();
    for (depth, &number) in levels.iter().enumerate() {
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
