use super::{Action, Code, Database, Kind, Op, Program};
use crate::bibliography::Entry;
use crate::input::{Error, Result};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
enum Value {
    Int(i32),
    Text(Rc<str>),
    Missing,
    Name(String),
    Block(Code),
}
impl Kind {
    fn default_value(self) -> Value {
        match self {
            Self::Integer => Value::Int(0),
            Self::String => Value::Text(Rc::from("")),
        }
    }
    fn accepts(self, v: &Value) -> bool {
        matches!(
            (self, v),
            (Self::Integer, Value::Int(_)) | (Self::String, Value::Text(_))
        )
    }
}
struct Row<'a> {
    key: &'a str,
    entry: &'a Entry,
    variables: HashMap<String, Value>,
}
impl Row<'_> {
    fn sort_key(&self) -> &str {
        if let Some(Value::Text(s)) = self.variables.get("sort.key$") {
            s
        } else {
            ""
        }
    }
}
struct Machine<'a> {
    program: &'a Program,
    rows: Vec<Row<'a>>,
    current: Option<usize>,
    globals: HashMap<String, Value>,
    stack: Vec<Value>,
    output: String,
    steps: usize,
    bytes: usize,
}
pub(super) fn run(program: &Program, db: &Database, keys: Vec<&str>) -> Result<String> {
    let rows = keys
        .into_iter()
        .map(|key| Row {
            key,
            entry: &db.entries[key],
            variables: HashMap::new(),
        })
        .collect();
    let mut vm = Machine {
        program,
        rows,
        current: None,
        globals: HashMap::new(),
        stack: Vec::new(),
        output: String::new(),
        steps: 500_000,
        bytes: 8 << 20,
    };
    for (at, action) in &program.actions {
        match action {
            Action::Execute(name) => vm.action(name, *at)?,
            Action::Iterate(name, reverse) => {
                for i in 0..vm.rows.len() {
                    vm.current = Some(if *reverse { vm.rows.len() - 1 - i } else { i });
                    vm.action(name, *at)?;
                }
                vm.current = None;
            }
            Action::Sort => {
                vm.steps = vm
                    .steps
                    .checked_sub(vm.rows.len().max(1))
                    .ok_or_else(|| Error::new(*at, "BST execution limit exceeded"))?;
                vm.rows.sort_by(|a, b| a.sort_key().cmp(b.sort_key()));
            }
        }
    }
    Ok(vm.output)
}

impl Machine<'_> {
    fn step(&mut self, at: usize, depth: usize) -> Result<()> {
        if depth > 64 || self.steps == 0 {
            return Err(Error::new(at, "BST execution limit exceeded"));
        }
        self.steps -= 1;
        if self.stack.len() > 1024 {
            return Err(Error::new(at, "BST stack limit exceeded"));
        }
        Ok(())
    }
    fn charge(&mut self, n: usize, at: usize) -> Result<()> {
        self.bytes = self
            .bytes
            .checked_sub(n)
            .ok_or_else(|| Error::new(at, "BST string/output limit exceeded"))?;
        Ok(())
    }
    fn push_text(&mut self, text: String, at: usize) -> Result<()> {
        self.charge(text.len(), at)?;
        self.stack.push(Value::Text(text.into()));
        Ok(())
    }
    fn pop(&mut self, at: usize) -> Result<Value> {
        self.stack
            .pop()
            .ok_or_else(|| Error::new(at, "BST stack underflow"))
    }
    fn string(&mut self, at: usize) -> Result<Rc<str>> {
        match self.pop(at)? {
            Value::Text(s) => {
                self.charge(s.len(), at)?;
                Ok(s)
            }
            _ => Err(Error::new(at, "BST expected a string")),
        }
    }
    fn int(&mut self, at: usize) -> Result<i32> {
        match self.pop(at)? {
            Value::Int(n) => Ok(n),
            _ => Err(Error::new(at, "BST expected an integer")),
        }
    }
    fn row_index(&self, at: usize) -> Result<usize> {
        self.current
            .ok_or_else(|| Error::new(at, "BST function needs a current entry"))
    }
    fn action(&mut self, name: &str, at: usize) -> Result<()> {
        self.call(name, at, 0)?;
        if !self.stack.is_empty() {
            return Err(Error::new(
                at,
                format!("BST {name} left values on the stack"),
            ));
        }
        Ok(())
    }
    fn code(&mut self, code: Code, depth: usize) -> Result<()> {
        for instr in code.iter() {
            self.step(instr.at, depth)?;
            match &instr.op {
                Op::Word(name) => self.call(name, instr.at, depth)?,
                Op::Quote(name) => self.stack.push(Value::Name(name.clone())),
                Op::Text(s) => self.stack.push(Value::Text(s.clone())),
                Op::Int(n) => self.stack.push(Value::Int(*n)),
                Op::Block(code) => self.stack.push(Value::Block(code.clone())),
            }
        }
        Ok(())
    }
    fn invoke(&mut self, function: Value, at: usize, depth: usize) -> Result<()> {
        match function {
            Value::Block(code) => self.code(code, depth + 1),
            Value::Name(name) => self.call(&name, at, depth + 1),
            _ => Err(Error::new(at, "BST expected a quoted function")),
        }
    }
    fn call(&mut self, name: &str, at: usize, depth: usize) -> Result<()> {
        self.step(at, depth)?;
        if let Some(code) = self.program.functions.get(name) {
            return self.code(code.clone(), depth + 1);
        }
        if let Some(text) = self.program.macros.get(name) {
            self.stack.push(Value::Text(text.clone()));
            return Ok(());
        }
        if self.program.fields.contains(name) {
            let i = self.row_index(at)?;
            if let Some(s) = self.rows[i].entry.fields.get(name) {
                let value = s.clone();
                self.push_text(value, at)?;
            } else {
                self.stack.push(Value::Missing);
            }
            return Ok(());
        }
        if let Some(kind) = self.program.entry_vars.get(name) {
            let i = self.row_index(at)?;
            self.stack.push(
                self.rows[i]
                    .variables
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| kind.default_value()),
            );
            return Ok(());
        }
        if let Some(kind) = self.program.globals.get(name) {
            self.stack.push(
                self.globals
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| kind.default_value()),
            );
            return Ok(());
        }
        match name {
            ":=" => {
                let Value::Name(target) = self.pop(at)? else {
                    return Err(Error::new(at, "BST assignment expects a variable name"));
                };
                let value = self.pop(at)?;
                let vars = if self
                    .program
                    .entry_vars
                    .get(&target)
                    .is_some_and(|k| k.accepts(&value))
                {
                    let i = self.row_index(at)?;
                    &mut self.rows[i].variables
                } else if self
                    .program
                    .globals
                    .get(&target)
                    .is_some_and(|k| k.accepts(&value))
                {
                    &mut self.globals
                } else {
                    return Err(Error::new(
                        at,
                        format!("invalid BST assignment to {target}"),
                    ));
                };
                vars.insert(target, value);
            }
            "write$" => {
                let s = self.string(at)?;
                self.charge(s.len(), at)?;
                self.output.push_str(&s);
            }
            "newline$" => {
                self.charge(1, at)?;
                self.output.push('\n');
            }
            "cite$" | "type$" => {
                let row = &self.rows[self.row_index(at)?];
                self.push_text(
                    if name == "cite$" {
                        row.key
                    } else {
                        &row.entry.kind
                    }
                    .into(),
                    at,
                )?;
            }
            "call.type$" => {
                let kind = self.rows[self.row_index(at)?].entry.kind.clone();
                let handler = if self.program.functions.contains_key(&kind) {
                    &kind
                } else {
                    "default.type"
                };
                self.call(handler, at, depth + 1)?;
            }
            "skip$" => (),
            "pop$" => {
                self.pop(at)?;
            }
            "duplicate$" => {
                let v = self.pop(at)?;
                self.stack.push(v.clone());
                self.stack.push(v);
            }
            "swap$" => {
                let b = self.pop(at)?;
                let a = self.pop(at)?;
                self.stack.push(b);
                self.stack.push(a);
            }
            "missing$" | "empty$" => {
                let v = self.pop(at)?;
                let test = match v {
                    Value::Missing => true,
                    Value::Text(s) => name == "empty$" && s.trim().is_empty(),
                    _ => return Err(Error::new(at, "BST expected a field or string")),
                };
                self.stack.push(Value::Int(i32::from(test)));
            }
            "if$" => {
                let no = self.pop(at)?;
                let yes = self.pop(at)?;
                let condition = self.int(at)?;
                self.invoke(if condition > 0 { yes } else { no }, at, depth)?;
            }
            "while$" => {
                let body = self.pop(at)?;
                let condition = self.pop(at)?;
                loop {
                    self.step(at, depth)?;
                    self.invoke(condition.clone(), at, depth)?;
                    if self.int(at)? <= 0 {
                        break;
                    }
                    self.invoke(body.clone(), at, depth)?;
                }
            }
            "*" => {
                let b = self.string(at)?;
                let a = self.string(at)?;
                self.push_text(format!("{a}{b}"), at)?;
            }
            "+" | "-" | "<" | ">" => {
                let b = self.int(at)?;
                let a = self.int(at)?;
                let n = match name {
                    "+" => a.checked_add(b),
                    "-" => a.checked_sub(b),
                    "<" => Some(i32::from(a < b)),
                    _ => Some(i32::from(a > b)),
                }
                .ok_or_else(|| Error::new(at, "BST integer overflow"))?;
                self.stack.push(Value::Int(n));
            }
            "=" => {
                let right = self.pop(at)?;
                let left = self.pop(at)?;
                let equal = match (left, right) {
                    (Value::Int(a), Value::Int(b)) => a == b,
                    (Value::Text(a), Value::Text(b)) => a == b,
                    _ => {
                        return Err(Error::new(
                            at,
                            "BST equality expects two integers or two strings",
                        ))
                    }
                };
                self.stack.push(Value::Int(i32::from(equal)));
            }
            "int.to.str$" => {
                let n = self.int(at)?;
                self.push_text(n.to_string(), at)?;
            }
            "int.to.chr$" => {
                let n = self.int(at)?;
                let c = u8::try_from(n)
                    .ok()
                    .filter(u8::is_ascii)
                    .ok_or_else(|| Error::new(at, "BST expected an ASCII character code"))?;
                self.push_text(char::from(c).to_string(), at)?;
            }
            "chr.to.int$" => {
                let s = self.string(at)?;
                if s.len() != 1 || !s.is_ascii() {
                    return Err(Error::new(at, "BST expected one ASCII character"));
                }
                self.stack.push(Value::Int(i32::from(s.as_bytes()[0])));
            }
            "add.period$" => {
                let s = self.string(at)?;
                let end = s.trim_end_matches('}');
                if end.is_empty() || end.ends_with(['.', '?', '!']) {
                    self.stack.push(Value::Text(s));
                } else {
                    self.push_text(format!("{s}."), at)?;
                }
            }
            "quote$" => self.stack.push(Value::Text(Rc::from("\""))),
            "format.name$" => {
                let format = self.string(at)?;
                let index = self.int(at)?;
                let list = self.string(at)?;
                self.push_text(super::strings::name(&list, index, &format, at)?, at)?;
            }
            "change.case$" => {
                let mode = self.string(at)?;
                let s = self.string(at)?;
                self.push_text(super::strings::change_case(&s, &mode, at)?, at)?;
            }
            "purify$" => {
                let s = self.string(at)?;
                self.push_text(
                    s.chars()
                        .filter_map(|c| {
                            if c.is_alphanumeric() {
                                Some(c)
                            } else if c.is_whitespace() || matches!(c, '-' | '~') {
                                Some(' ')
                            } else {
                                None
                            }
                        })
                        .collect(),
                    at,
                )?;
            }
            "substring$" => {
                let len = self.int(at)?;
                let start = self.int(at)?;
                let s = self.string(at)?;
                self.push_text(super::strings::substring(&s, start, len), at)?;
            }
            "text.prefix$" => {
                let n = self.int(at)?;
                let s = self.string(at)?;
                self.push_text(super::strings::prefix(&s, n), at)?;
            }
            "text.length$" => {
                let s = self.string(at)?;
                self.stack.push(Value::Int(
                    s.chars().filter(|c| !matches!(c, '{' | '}')).count() as i32,
                ));
            }
            "width$" => {
                let s = self.string(at)?;
                let width = crate::fonts::bibliography_width(&s)
                    .ok_or_else(|| Error::new(at, "unsupported character or width in BST label"))?;
                self.stack.push(Value::Int(width));
            }
            "preamble$" => self.stack.push(Value::Text(Rc::from(""))),
            "warning$" => {
                let warning = self.string(at)?;
                self.charge(warning.len(), at)?;
                eprintln!("bibliography warning: {warning}");
            }
            "num.names$" => {
                let s = self.string(at)?;
                self.stack
                    .push(Value::Int(super::super::split_names(&s).len() as i32));
            }
            "entry.max$" | "global.max$" => self.stack.push(Value::Int(65535)),
            _ => {
                return Err(Error::new(
                    at,
                    format!("unsupported BST function or field {name}"),
                ))
            }
        }
        Ok(())
    }
}
