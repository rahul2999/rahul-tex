//! Resolve project-local BibTeX databases to numeric citations before layout.
mod bst;
mod database;
use crate::input::{Error, Input, Result};
use crate::layout::{Block, Glyph, Style};
use crate::structure::Structure;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Default)]
pub enum Order {
    #[default]
    Plain,
    Unsorted,
    Custom {
        path: PathBuf,
        program: Box<bst::Program>,
    },
}
impl Order {
    pub fn parse(input: &mut Input, at: usize) -> Result<Self> {
        match input.argument()?.trim() {
            "plain" if !input.project_has(std::path::Path::new("plain.bst"), at)? => {
                Ok(Self::Plain)
            }
            "unsrt" if !input.project_has(std::path::Path::new("unsrt.bst"), at)? => {
                Ok(Self::Unsorted)
            }
            name => {
                let mut path = PathBuf::from(name);
                if path.extension().is_none() {
                    path.set_extension("bst");
                }
                if name.is_empty() || path.extension().is_none_or(|ext| ext != "bst") {
                    return Err(Error::new(at, "expected a project-local .bst style"));
                }
                let (source, start) = input.project_text(&path, at).map_err(|e| {
                    Error::new(
                        at,
                        format!("unsupported bibliography style {name}: {}", e.message),
                    )
                })?;
                Ok(Self::Custom {
                    program: Box::new(bst::Program::parse(source, start)?),
                    path,
                })
            }
        }
    }
}

pub enum Formatted {
    Native(Vec<Block>),
    Generated {
        source: String,
        path: PathBuf,
        style: Style,
    },
}

struct Entry {
    kind: String,
    fields: HashMap<String, String>,
    at: usize,
}
struct Database {
    entries: HashMap<String, Entry>,
    order: Vec<String>,
    strings: HashMap<String, String>,
    value_budget: usize,
}

impl Default for Database {
    fn default() -> Self {
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
            value_budget: 8 << 20,
            strings: months
                .into_iter()
                .map(|m| (m[..3].to_ascii_lowercase(), m.to_owned()))
                .collect(),
        }
    }
}

#[derive(Default)]
pub struct Bibliography {
    requests: Vec<(String, usize)>,
    database: Option<(Vec<PathBuf>, usize, Style)>,
}

impl Bibliography {
    pub fn request(&mut self, key: &str, at: usize) {
        self.requests.push((key.to_owned(), at));
    }
    pub fn load(&mut self, input: &mut Input, at: usize, style: Style) -> Result<()> {
        if self.database.is_some() {
            return Err(Error::new(at, "duplicate bibliography declaration"));
        }
        let mut paths = Vec::new();
        for name in input.argument()?.split(',').map(str::trim) {
            if name.is_empty() {
                return Err(Error::new(at, "expected a bibliography database name"));
            }
            let mut path = PathBuf::from(name);
            if path.extension().is_none() {
                path.set_extension("bib");
            }
            if path.extension().is_none_or(|e| e != "bib") {
                return Err(Error::new(at, "expected a .bib database"));
            }
            paths.push(path);
        }
        self.database = Some((paths, at, style));
        Ok(())
    }

    pub fn finish(
        self,
        input: &mut Input,
        order: Order,
        structure: &mut Structure,
    ) -> Result<Option<Formatted>> {
        let Some((paths, at, style)) = self.database else {
            return Ok(None);
        };
        let mut db = Database::default();
        if let Order::Custom { program, .. } = &order {
            db.strings.extend(program.database_strings());
        }
        for path in paths {
            let (source, start) = input.project_text(&path, at)?;
            database::read(source, start, &mut db)?;
        }
        let mut selected = Vec::new();
        let mut seen = HashSet::new();
        let mut included_all = false;
        for (key, at) in &self.requests {
            if key == "*" {
                if included_all {
                    continue;
                }
                included_all = true;
                for key in &db.order {
                    if seen.insert(key.as_str()) {
                        selected.push(key.as_str());
                    }
                }
            } else {
                if !db.entries.contains_key(key) {
                    return Err(Error::new(*at, format!("undefined citation {key}")));
                }
                if seen.insert(key.as_str()) {
                    selected.push(key.as_str());
                }
            }
        }
        if let Order::Custom { path, program } = order {
            for key in &selected {
                let entry = &db.entries[*key];
                if !entry.field("crossref").is_empty() {
                    return Err(Error::new(
                        entry.at,
                        "inherited bibliography fields (crossref) are unsupported",
                    ));
                }
            }
            let source = program.render(&db, selected)?;
            return Ok(Some(Formatted::Generated {
                source,
                path,
                style,
            }));
        }
        if matches!(order, Order::Plain) {
            selected.sort_by_cached_key(|&key| db.entries[key].sort_key(key));
        }
        let mut blocks = Vec::new();
        for (index, key) in selected.into_iter().enumerate() {
            let entry = &db.entries[key];
            let number = index + 1;
            structure.bibliography_item(key.into(), number.to_string(), entry.at)?;
            blocks.push(Block::Item(Some(format!("[{number}]")), style.color));
            blocks.push(Block::Text(entry.format(style)?));
        }
        Ok(Some(Formatted::Native(blocks)))
    }
}

// BibTeX separates names with a free-standing "and" outside brace groups.
// A corporate author can protect its entire name, including commas and "and".
fn split_names(value: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut name = String::new();
    let mut depth = 0usize;
    for word in value.split_whitespace() {
        if depth == 0 && word.eq_ignore_ascii_case("and") {
            if !name.is_empty() {
                names.push(std::mem::take(&mut name));
            }
            continue;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
        let mut chars = word.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => {
                    chars.next();
                }
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => (),
            }
        }
    }
    if !name.is_empty() {
        names.push(name);
    }
    names
}

impl Entry {
    fn field(&self, key: &str) -> &str {
        self.fields.get(key).map_or("", String::as_str)
    }
    fn sort_key(&self, key: &str) -> (String, String, String, String) {
        let names = self.field("author");
        let names = if names.is_empty() {
            self.field("editor")
        } else {
            names
        };
        let groups = split_names(names)
            .into_iter()
            .map(|name| {
                if name.starts_with('{') || name.contains(',') {
                    return name;
                }
                let (first, last) = name.rsplit_once(' ').unwrap_or(("", &name));
                format!("{last}, {first}")
            })
            .collect::<Vec<_>>()
            .join(" ");
        (
            groups.replace(['{', '}'], "").to_ascii_lowercase(),
            self.field("year").to_owned(),
            self.field("title").to_ascii_lowercase(),
            key.to_owned(),
        )
    }

    fn format(&self, style: Style) -> Result<Vec<Glyph>> {
        let mut out = Vec::new();
        let mut sentence = |text: String, italic: bool| -> Result<()> {
            if text.trim().is_empty() {
                return Ok(());
            }
            let text = plain_text(&text, self.at)?;
            if text.is_empty() {
                return Ok(());
            }
            if !out.is_empty() {
                out.push(Glyph::new(' ', style));
            }
            let face = if italic {
                style.face.italic()
            } else {
                style.face
            };
            out.extend(text.chars().map(|c| Glyph::new(c, Style { face, ..style })));
            if !text.ends_with(['.', '?', '!']) {
                out.push(Glyph::new('.', style));
            }
            Ok(())
        };
        let names = |field: &str| {
            let parts = split_names(self.field(field))
                .into_iter()
                .map(|s| {
                    if s.starts_with('{') {
                        return s;
                    }
                    let words: Vec<_> = s.split(',').map(str::trim).collect();
                    match words.as_slice() {
                        [last, first] => format!("{first} {last}"),
                        [last, suffix, first] => format!("{first} {last}, {suffix}"),
                        _ => s.to_owned(),
                    }
                })
                .collect::<Vec<_>>();
            let plural = parts.len() > 1;
            let text = match parts.split_last() {
                Some((last, [])) => last.clone(),
                Some((last, others)) => format!("{} and {last}", others.join(", ")),
                None => String::new(),
            };
            (text, plural)
        };
        if !self.field("author").is_empty() {
            sentence(names("author").0, false)?;
        } else if !self.field("editor").is_empty() {
            let (editors, plural) = names("editor");
            let role = if plural { "editors" } else { "editor" };
            sentence(format!("{editors}, {role}"), false)?;
        }
        if !self.field("crossref").is_empty() {
            return Err(Error::new(
                self.at,
                "inherited bibliography fields (crossref) are unsupported",
            ));
        }
        let book = matches!(
            self.kind.as_str(),
            "book" | "manual" | "phdthesis" | "mastersthesis" | "techreport"
        );
        if !book
            && !matches!(
                self.kind.as_str(),
                "article"
                    | "inproceedings"
                    | "conference"
                    | "incollection"
                    | "misc"
                    | "unpublished"
            )
        {
            return Err(Error::new(
                self.at,
                format!("unsupported bibliography entry type {}", self.kind),
            ));
        }
        sentence(self.field("title").into(), book)?;
        let mut details = Vec::new();
        let journal = self.field("journal");
        if !journal.is_empty() {
            details.push(journal.to_owned());
        }
        if !self.field("booktitle").is_empty() {
            details.push(format!("In {}", self.field("booktitle")));
        }
        let mut volume = self.field("volume").to_owned();
        if !self.field("number").is_empty() {
            volume.push_str(&format!("({})", self.field("number")));
        }
        let pages = self.field("pages");
        if !pages.is_empty() {
            if volume.is_empty() {
                details.push(format!("pages {pages}"));
            } else {
                volume.push(':');
                volume.push_str(pages);
            }
        }
        if !volume.is_empty() {
            details.push(volume);
        }
        for field in [
            "publisher",
            "institution",
            "school",
            "address",
            "edition",
            "howpublished",
        ] {
            if !self.field(field).is_empty() {
                details.push(self.field(field).to_owned());
            }
        }
        let date = [self.field("month"), self.field("year")]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !date.is_empty() {
            details.push(date);
        }
        sentence(details.join(", "), false)?;
        sentence(self.field("note").into(), false)?;
        if out.is_empty() {
            return Err(Error::new(
                self.at,
                "bibliography entry has no printable fields",
            ));
        }
        Ok(out)
    }
}

fn plain_text(value: &str, at: usize) -> Result<String> {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '}' => (),
            '\\' => match chars.next() {
                Some(c @ ('&' | '%' | '#' | '_' | '$' | '{' | '}')) => out.push(c),
                _ => {
                    return Err(Error::new(
                        at,
                        "unsupported TeX command in bibliography field",
                    ))
                }
            },
            '~' => out.push(' '),
            c if c.is_whitespace() => out.push(' '),
            c if c.is_ascii_graphic() || c == '’' => out.push(c),
            _ => {
                return Err(Error::new(
                    at,
                    format!("unsupported bibliography character {ch:?}"),
                ))
            }
        }
    }
    Ok(out.split_whitespace().collect::<Vec<_>>().join(" "))
}
