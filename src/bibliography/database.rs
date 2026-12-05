//! Read BibTeX records and values without interpreting a style program.
use super::{Database, Entry};
use crate::input::{Error, Result};
use std::collections::HashMap;

struct Reader<'a> {
    rest: &'a str,
    end: usize,
}

impl Reader<'_> {
    fn at(&self) -> usize {
        self.end - self.rest.len()
    }
    fn error(&self, msg: &str) -> Error {
        Error::new(self.at(), msg)
    }
    fn eat(&mut self, c: char) -> bool {
        if let Some(rest) = self.rest.strip_prefix(c) {
            self.rest = rest;
            true
        } else {
            false
        }
    }
    fn space(&mut self) {
        loop {
            self.rest = self.rest.trim_start();
            if !self.rest.starts_with('%') {
                break;
            }
            self.rest = self.rest.split_once('\n').map_or("", |(_, rest)| rest);
        }
    }
    fn expect(&mut self, c: char) -> Result<()> {
        self.space();
        if self.eat(c) {
            Ok(())
        } else {
            Err(self.error(&format!("expected {c} in bibliography")))
        }
    }
    fn word(&mut self) -> Result<String> {
        self.space();
        let n = self
            .rest
            .find(|c: char| c.is_whitespace() || ",={}()#\"%".contains(c))
            .unwrap_or(self.rest.len());
        if n == 0 {
            return Err(self.error("expected a bibliography identifier"));
        }
        let (word, rest) = self.rest.split_at(n);
        self.rest = rest;
        Ok(word.into())
    }

    // Braces protect nested text even inside a quoted string. Escaped braces
    // and quotes are literal field content.
    fn literal(&mut self, close: char) -> Result<String> {
        let mut level = 0;
        let mut escaped = false;
        for (i, c) in self.rest.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if c == close && level == 0 {
                let value = self.rest[..i].to_owned();
                self.rest = &self.rest[i + c.len_utf8()..];
                return Ok(value);
            }
            if c == '{' {
                level += 1;
            }
            if c == '}' {
                if level == 0 {
                    return Err(Error::new(self.at() + i, "unmatched brace in bibliography"));
                }
                level -= 1;
            }
        }
        Err(self.error("unclosed bibliography value"))
    }

    fn value(&mut self, db: &mut Database) -> Result<String> {
        let mut value = String::new();
        loop {
            self.space();
            let at = self.at();
            let part = if self.eat('{') {
                self.literal('}')?
            } else if self.eat('"') {
                self.literal('"')?
            } else {
                let word = self.word()?;
                if word.bytes().all(|b| b.is_ascii_digit()) {
                    word
                } else {
                    db.strings
                        .get(&word.to_ascii_lowercase())
                        .ok_or_else(|| {
                            Error::new(at, format!("unknown bibliography string {word}"))
                        })?
                        .clone()
                }
            };
            db.value_budget = db
                .value_budget
                .checked_sub(part.len())
                .ok_or_else(|| Error::new(at, "bibliography value expansion limit exceeded"))?;
            value.push_str(&part);
            self.space();
            if !self.eat('#') {
                break;
            }
        }
        Ok(value)
    }
}

pub(super) fn read(source: &str, start: usize, db: &mut Database) -> Result<()> {
    let mut r = Reader {
        rest: source,
        end: start + source.len(),
    };
    loop {
        r.space();
        if r.rest.is_empty() {
            return Ok(());
        }
        if !r.eat('@') {
            r.rest = r.rest.find('@').map_or("", |i| &r.rest[i..]);
            continue;
        }
        let at = r.at() - 1;
        let kind = r.word()?.to_ascii_lowercase();
        r.space();
        let close = if r.eat('(') {
            ')'
        } else {
            r.expect('{')?;
            '}'
        };
        if kind == "comment" {
            r.literal(close)?;
            continue;
        }
        if kind == "preamble" {
            return Err(Error::new(at, "bibliography preambles are unsupported"));
        }
        let key = r.word()?;
        if kind == "string" {
            r.expect('=')?;
            let value = r.value(db)?;
            db.strings.insert(key.to_ascii_lowercase(), value);
            r.eat(',');
            r.expect(close)?;
            continue;
        }
        r.expect(',')?;
        let mut fields = HashMap::new();
        loop {
            r.space();
            if r.eat(close) {
                break;
            }
            let field_at = r.at();
            let field = r.word()?.to_ascii_lowercase();
            r.expect('=')?;
            let value = r.value(db)?;
            if fields.insert(field.clone(), value).is_some() {
                return Err(Error::new(
                    field_at,
                    format!("duplicate bibliography field {field}"),
                ));
            }
            if r.eat(close) {
                break;
            }
            r.expect(',')?;
        }
        if db.entries.contains_key(&key) {
            return Err(Error::new(at, format!("duplicate bibliography key {key}")));
        }
        db.order.push(key.clone());
        db.entries.insert(key, Entry { kind, fields, at });
    }
}
