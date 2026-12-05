use crate::input::{Error, Result};

// Split only at top level so a corporate name in braces stays one token.
fn parts(s: &str, split: impl Fn(char) -> bool) -> Vec<&str> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut pieces = Vec::new();
    for (i, ch) in s.char_indices() {
        if depth == 0 && split(ch) {
            pieces.push(s[start..i].trim());
            start = i + ch.len_utf8();
        }
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => (),
        }
    }
    pieces.push(s[start..].trim());
    pieces
}
fn words(s: &str) -> Vec<&str> {
    parts(s, |c| c.is_whitespace() || c == '~')
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect()
}
fn lower(word: &&str) -> bool {
    !word.starts_with('{')
        && word
            .chars()
            .find(char::is_ascii_alphabetic)
            .is_some_and(|c| c.is_ascii_lowercase())
}
fn group(s: &str, at: usize) -> Result<(&str, &str)> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return Ok((&s[..i], &s[i + 1..])),
            '}' => depth -= 1,
            _ => (),
        }
    }
    Err(Error::new(at, "unclosed BST name format group"))
}

pub(super) fn name(list: &str, index: i32, mut template: &str, at: usize) -> Result<String> {
    if template.len() > 4096 || list.len() > 65536 {
        return Err(Error::new(at, "BST name formatting limit exceeded"));
    }
    let people = super::super::split_names(list);
    let person = usize::try_from(index)
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|i| people.get(i))
        .ok_or_else(|| Error::new(at, "BST name index out of range"))?;
    let comma = parts(person, |c| c == ',');
    let family = words(comma[0]);
    if family.is_empty() || comma.len() > 3 {
        return Err(Error::new(at, "invalid BibTeX name"));
    }
    let before_last = &family[..family.len() - 1];
    let von_start = before_last.iter().position(lower);
    let last_start = before_last.iter().rposition(lower).map(|i| i + 1);
    let (first, von, last, junior) = if comma.len() == 1 {
        let f = von_start.unwrap_or(before_last.len());
        let l = last_start.unwrap_or(before_last.len());
        (
            family[..f].to_vec(),
            &family[f..l],
            &family[l..],
            Vec::new(),
        )
    } else {
        let l = last_start.unwrap_or(0);
        (
            words(comma[comma.len() - 1]),
            &family[..l],
            &family[l..],
            if comma.len() == 3 {
                words(comma[1])
            } else {
                Vec::new()
            },
        )
    };
    let mut out = String::new();
    while let Some((prefix, rest)) = template.split_once('{') {
        out.push_str(prefix);
        let (pattern, tail) = group(rest, at)?;
        template = tail;
        let i = pattern
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(|| Error::new(at, "expected a name part in BST format"))?;
        let letter = pattern.as_bytes()[i] as char;
        let tokens = match letter.to_ascii_lowercase() {
            'f' => first.as_slice(),
            'v' => von,
            'l' => last,
            'j' => junior.as_slice(),
            _ => return Err(Error::new(at, "unsupported BST name part")),
        };
        let whole = pattern[i + 1..].starts_with(letter);
        let mut suffix = &pattern[i + 1 + usize::from(whole)..];
        let separator = if let Some(rest) = suffix.strip_prefix('{') {
            let (sep, s) = group(rest, at)?;
            suffix = s;
            sep
        } else if whole {
            " "
        } else {
            ". "
        };
        if tokens.is_empty() {
            continue;
        }
        out.push_str(&pattern[..i]);
        for (j, t) in tokens.iter().enumerate() {
            if j > 0 {
                out.push_str(separator);
            }
            if whole {
                out.push_str(t);
            } else {
                for (k, part) in t.split('-').enumerate() {
                    if k > 0 {
                        out.push_str(".-");
                    }
                    if let Some(initial) = part.chars().find(char::is_ascii_alphabetic) {
                        out.push(initial);
                    }
                }
            }
        }
        out.push_str(suffix.strip_suffix("~~").unwrap_or(suffix));
        if suffix.ends_with("~~") {
            out.push('~');
        }
        if out.len() > 65536 {
            return Err(Error::new(at, "BST name formatting limit exceeded"));
        }
    }
    out.push_str(template);
    Ok(out)
}

pub(super) fn change_case(text: &str, mode: &str, at: usize) -> Result<String> {
    let mode = mode.to_ascii_lowercase();
    if !matches!(mode.as_str(), "l" | "u" | "t") {
        return Err(Error::new(at, "invalid BST change.case$ mode"));
    }
    let mut depth = 0usize;
    let mut keep = true;
    let mut colon = false;
    let mut out = String::new();
    for c in text.chars() {
        let result = if depth > 0 {
            c
        } else {
            match mode.as_str() {
                "u" => c.to_ascii_uppercase(),
                "t" if keep => c,
                _ => c.to_ascii_lowercase(),
            }
        };
        out.push(result);
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => (),
        }
        keep = depth == 0 && colon && c.is_whitespace();
        colon = depth == 0 && (c == ':' || (colon && c.is_whitespace()));
    }
    Ok(out)
}

pub(super) fn substring(text: &str, start: i32, len: i32) -> String {
    let chars: Vec<_> = text.chars().collect();
    let n = i64::try_from(chars.len()).unwrap();
    let start = i64::from(start);
    let len = i64::from(len.max(0));
    let (a, b) = if start > 0 {
        (start - 1, start - 1 + len)
    } else {
        (n + start + 1 - len, n + start + 1)
    };
    if start == 0 || start > n || start < -n {
        return String::new();
    }
    chars[a.clamp(0, n) as usize..b.clamp(0, n) as usize]
        .iter()
        .collect()
}

pub(super) fn prefix(text: &str, n: i32) -> String {
    let mut out = String::new();
    let mut remaining = n;
    let mut depth = 0usize;
    for c in text.chars() {
        if remaining <= 0 {
            break;
        }
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => remaining -= 1,
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n('}', depth));
    out
}
