//! State shared by preamble files and the options of one active package.
use crate::input::{Error, Input, Result, Token};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Packages {
    pub loaded: HashMap<String, Vec<String>>,
    pub pending: HashMap<String, Vec<String>>,
}

impl Packages {
    pub fn pass(&mut self, input: &mut Input, at: usize) -> Result<()> {
        let options = option_list(&input.argument()?, at)?;
        let name = input.argument()?;
        let pending = self.pending.entry(name).or_default();
        for option in options {
            if !pending.contains(&option) {
                pending.push(option);
            }
        }
        Ok(())
    }
}

pub(super) fn option_list(value: &str, at: usize) -> Result<Vec<String>> {
    let mut result = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, ch) in value
        .char_indices()
        .chain(std::iter::once((value.len(), ',')))
    {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| Error::new(at, "unmatched option brace"))?
            }
            ',' if depth == 0 => {
                let opt = value[start..i].trim();
                if !opt.is_empty() && !result.iter().any(|o| o == opt) {
                    result.push(opt.to_owned());
                }
                start = i + 1;
            }
            _ => (),
        }
    }
    if depth != 0 {
        return Err(Error::new(at, "unclosed option brace"));
    }
    Ok(result)
}

#[derive(Default)]
pub(super) struct Options {
    pub requested: Vec<String>,
    pub processed: bool,
    pub fallback: Option<Vec<Token>>,
    pub handlers: Vec<(String, Vec<Token>)>,
}
impl Options {
    pub fn declaration(&mut self, input: &mut Input, at: usize) -> Result<()> {
        if input.eat("*") {
            self.fallback = Some(input.group()?);
            Ok(())
        } else {
            self.declare(input.argument()?, input.group()?, at)
        }
    }

    pub fn declare(&mut self, name: String, body: Vec<Token>, at: usize) -> Result<()> {
        if self.handlers.iter().any(|(n, _)| n == &name) {
            return Err(Error::new(at, format!("duplicate package option {name}")));
        }
        self.handlers.push((name, body));
        Ok(())
    }
    pub fn apply(&self, i: &mut Input, names: &[String], at: usize) -> Result<()> {
        for name in names.iter().rev() {
            let body = self
                .handlers
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, b)| b)
                .or(self.fallback.as_ref())
                .ok_or_else(|| Error::new(at, format!("unknown package option {name}")))?;
            i.prepend_option(body, name, at)?;
        }
        Ok(())
    }
    pub fn process(&mut self, i: &mut Input, supplied_order: bool, at: usize) -> Result<()> {
        if self.processed {
            return Err(Error::new(at, "package options already processed"));
        }
        self.processed = true;
        if supplied_order {
            return self.apply(i, &self.requested, at);
        }
        for name in self
            .requested
            .iter()
            .rev()
            .filter(|opt| !self.handlers.iter().any(|(n, _)| n == *opt))
        {
            let body = self
                .fallback
                .as_ref()
                .ok_or_else(|| Error::new(at, format!("unknown package option {name}")))?;
            i.prepend_option(body, name, at)?;
        }
        for (name, body) in self.handlers.iter().rev() {
            if self.requested.contains(name) {
                i.prepend_option(body, name, at)?;
            }
        }
        Ok(())
    }
}
