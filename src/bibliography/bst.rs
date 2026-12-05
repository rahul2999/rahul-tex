//! Project-local BibTeX styles are postfix programs. Keep their data stack,
//! per-entry variables and generated TeX separate from the document parser.
mod machine;
mod strings;
use super::Database;
use crate::input::{Error, Result};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Code = Rc<[Instruction]>;
#[derive(Clone)]
struct Instruction {
    at: usize,
    op: Op,
}
#[derive(Clone)]
enum Op {
    Word(String),
    Quote(String),
    Text(Rc<str>),
    Int(i32),
    Block(Code),
}
struct Reader<'a> {
    rest: &'a str,
    end: usize,
    remaining: usize,
}
impl Reader<'_> {
    fn code(&mut self, depth: usize) -> Result<Code> {
        let mut ops = Vec::new();
        if depth > 64 {
            return Err(Error::new(
                self.end - self.rest.len(),
                "BST nesting limit exceeded",
            ));
        }
        loop {
            self.rest = self.rest.trim_start();
            let at = self.end - self.rest.len();
            let Some(first) = self.rest.chars().next() else {
                if depth != 0 {
                    return Err(Error::new(at, "unclosed BST block"));
                }
                break;
            };
            self.rest = &self.rest[first.len_utf8()..];
            let op = match first {
                '%' => {
                    self.rest = self.rest.split_once('\n').map_or("", |(_, r)| r);
                    continue;
                }
                '}' if depth > 0 => break,
                '}' => return Err(Error::new(at, "unexpected closing BST brace")),
                '{' => Op::Block(self.code(depth + 1)?),
                '"' => {
                    let (s, rest) = self
                        .rest
                        .split_once('"')
                        .ok_or_else(|| Error::new(at, "unterminated BST string"))?;
                    if s.contains('\n') {
                        return Err(Error::new(at, "newline in BST string"));
                    }
                    self.rest = rest;
                    Op::Text(Rc::from(s))
                }
                _ => {
                    let n = self
                        .rest
                        .find(|c: char| c.is_whitespace() || "{}%\"'".contains(c))
                        .unwrap_or(self.rest.len());
                    let (tail, rest) = self.rest.split_at(n);
                    self.rest = rest;
                    match first {
                        '\'' if !tail.is_empty() => Op::Quote(tail.to_ascii_lowercase()),
                        '\'' => {
                            return Err(Error::new(at, "expected a name after apostrophe in BST"))
                        }
                        '#' => Op::Int(
                            tail.parse()
                                .map_err(|_| Error::new(at, "expected BST integer after #"))?,
                        ),
                        _ => Op::Word(format!("{first}{tail}").to_ascii_lowercase()),
                    }
                }
            };
            self.remaining = self
                .remaining
                .checked_sub(1)
                .ok_or_else(|| Error::new(at, "BST instruction limit exceeded"))?;
            ops.push(Instruction { at, op });
        }
        Ok(ops.into())
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Integer,
    String,
}
enum Action {
    Execute(String),
    Iterate(String, bool),
    Sort,
}
#[derive(Default)]
pub struct Program {
    functions: HashMap<String, Code>,
    macros: HashMap<String, Rc<str>>,
    fields: HashSet<String>,
    entry_vars: HashMap<String, Kind>,
    globals: HashMap<String, Kind>,
    actions: Vec<(usize, Action)>,
}
fn names(code: &Code, at: usize) -> Result<Vec<String>> {
    code.iter()
        .map(|i| match &i.op {
            Op::Word(w) => Ok(w.clone()),
            _ => Err(Error::new(at, "expected BST identifier")),
        })
        .collect()
}
impl Program {
    pub fn parse(source: &str, start: usize) -> Result<Self> {
        let code = Reader {
            rest: source,
            end: start + source.len(),
            remaining: 100_000,
        }
        .code(0)?;
        let mut program = Self::default();
        program.fields.insert("crossref".into());
        program.entry_vars.insert("sort.key$".into(), Kind::String);
        let mut iter = code.iter();
        let (mut entry, mut read) = (false, false);
        while let Some(Instruction { at, op }) = iter.next() {
            let at = *at;
            let Op::Word(command) = op else {
                return Err(Error::new(at, "expected a BST command"));
            };
            let mut group = || match iter.next().map(|i| &i.op) {
                Some(Op::Block(code)) => Ok(code.clone()),
                _ => Err(Error::new(
                    at,
                    format!("{command} expects a braced argument"),
                )),
            };
            let name = |code: Code| match &code[..] {
                [Instruction {
                    op: Op::Word(name), ..
                }] => Ok(name.clone()),
                _ => Err(Error::new(at, "expected one BST identifier")),
            };
            match command.as_str() {
                "entry" if !entry && !read => {
                    entry = true;
                    program.fields.extend(names(&group()?, at)?);
                    for kind in [Kind::Integer, Kind::String] {
                        for n in names(&group()?, at)? {
                            program.entry_vars.insert(n, kind);
                        }
                    }
                }
                "integers" | "strings" => {
                    let kind = if command == "strings" {
                        Kind::String
                    } else {
                        Kind::Integer
                    };
                    for n in names(&group()?, at)? {
                        program.globals.insert(n, kind);
                    }
                }
                "function" => {
                    let n = name(group()?)?;
                    if program.functions.insert(n.clone(), group()?).is_some() {
                        return Err(Error::new(at, format!("duplicate BST function {n}")));
                    }
                }
                "macro" if !read => {
                    let n = name(group()?)?;
                    let value = group()?;
                    let [Instruction {
                        op: Op::Text(text), ..
                    }] = &value[..]
                    else {
                        return Err(Error::new(at, "expected a literal BST macro string"));
                    };
                    program.macros.insert(n, text.clone());
                }
                "read" if entry && !read => read = true,
                "execute" => program.actions.push((at, Action::Execute(name(group()?)?))),
                "iterate" | "reverse" if read => program
                    .actions
                    .push((at, Action::Iterate(name(group()?)?, command == "reverse"))),
                "sort" if read => program.actions.push((at, Action::Sort)),
                _ => {
                    return Err(Error::new(
                        at,
                        format!("unsupported or misplaced BST command {command}"),
                    ))
                }
            }
        }
        if !read {
            return Err(Error::new(start, "BST style requires ENTRY and READ"));
        }
        Ok(program)
    }

    pub(super) fn database_strings(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.macros.iter().map(|(k, v)| (k.clone(), v.to_string()))
    }
    pub(super) fn render(&self, db: &Database, keys: Vec<&str>) -> Result<String> {
        machine::run(self, db, keys)
    }
}
