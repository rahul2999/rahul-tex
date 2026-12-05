//! Token positions survive argument substitution so errors still point into the input.
#[derive(Clone, Copy)]
pub(crate) struct Token<'a> {
    pub text: &'a str,
    pub at: usize,
}

pub struct Error {
    pub offset: usize,
    pub message: String,
}
impl Error {
    pub fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) struct Input<'a> {
    stack: Vec<Token<'a>>,
    eof: usize,
    expansion_budget: usize,
}

impl<'a> Input<'a> {
    pub fn new(source: &'a str) -> Self {
        let mut tokens: Vec<Token> = Vec::new();
        let mut chars = source.char_indices().peekable();
        let mut newlines = 0;
        while let Some((at, c)) = chars.next() {
            if c == '%' {
                for (_, ch) in chars.by_ref() {
                    if ch == '\n' {
                        break;
                    }
                }
                continue;
            }
            if c.is_ascii_whitespace() {
                newlines += usize::from(c == '\n');
                if let Some(last) = tokens.last_mut().filter(|t| matches!(t.text, " " | "\n\n")) {
                    if newlines >= 2 {
                        last.text = "\n\n";
                    }
                } else {
                    tokens.push(Token { text: " ", at });
                }
                continue;
            }
            newlines = 0;
            if c == '\\' {
                if chars.peek().is_some_and(|(_, c)| c.is_ascii_alphabetic()) {
                    while chars.next_if(|(_, c)| c.is_ascii_alphabetic()).is_some() {}
                } else {
                    chars.next();
                }
            }
            let end = chars.peek().map_or(source.len(), |(i, _)| *i);
            tokens.push(Token {
                text: &source[at..end],
                at,
            });
        }
        tokens.reverse();
        Self {
            stack: tokens,
            eof: source.len(),
            expansion_budget: 1_000_000,
        }
    }
    pub fn peek(&self) -> &'a str {
        self.stack.last().map_or("", |t| t.text)
    }
    pub fn error(&self, msg: impl Into<String>) -> Error {
        Error::new(self.stack.last().map_or(self.eof, |t| t.at), msg)
    }
    pub fn pop(&mut self) -> Result<Token<'a>> {
        self.stack
            .pop()
            .ok_or_else(|| self.error("unexpected end of document"))
    }
    pub fn eat(&mut self, text: &str) -> bool {
        if self.peek() != text {
            return false;
        }
        self.stack.pop();
        true
    }
    pub fn expect(&mut self, text: &str) -> Result<()> {
        if self.eat(text) {
            Ok(())
        } else {
            Err(self.error(format!("expected {text}")))
        }
    }
    pub fn keyword(&mut self, word: &str) -> bool {
        if !word.is_ascii() || self.stack.len() < word.len() {
            return false;
        }
        if !self
            .stack
            .iter()
            .rev()
            .take(word.len())
            .zip(word.bytes())
            .all(|(t, c)| t.text.as_bytes() == [c])
        {
            return false;
        }
        self.stack.truncate(self.stack.len() - word.len());
        true
    }
    pub fn spaces(&mut self) {
        while matches!(self.peek(), " " | "\n\n") {
            self.stack.pop();
        }
    }
    pub fn group(&mut self) -> Result<Vec<Token<'a>>> {
        self.spaces();
        self.expect("{")?;
        let mut depth = 1;
        let mut tokens = Vec::new();
        loop {
            let t = self.pop()?;
            match t.text {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => (),
            }
            tokens.push(t);
        }
        Ok(tokens)
    }
    pub fn argument(&mut self) -> Result<String> {
        Ok(self.group()?.iter().map(|t| t.text).collect())
    }
    pub fn options(&mut self) -> Result<String> {
        self.spaces();
        let mut options = String::new();
        if self.eat("[") {
            while !self.eat("]") {
                options.push_str(self.pop()?.text);
            }
        }
        Ok(options)
    }
    pub fn expand(&mut self, body: &[Token<'a>], args: &[Vec<Token<'a>>], at: usize) -> Result<()> {
        let mut emitted = Vec::new();
        let mut iter = body.iter();
        while let Some(t) = iter.next() {
            let chunk = if t.text == "#" {
                let arg = iter
                    .next()
                    .and_then(|t| t.text.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| args.get(i))
                    .ok_or_else(|| Error::new(t.at, "invalid macro parameter"))?;
                arg.as_slice()
            } else {
                std::slice::from_ref(t)
            };
            self.expansion_budget = self
                .expansion_budget
                .checked_sub(chunk.len().max(1))
                .ok_or_else(|| Error::new(at, "macro expansion limit exceeded"))?;
            emitted.extend_from_slice(chunk);
        }
        self.stack.extend(emitted.into_iter().rev());
        Ok(())
    }
}
