mod packages;
use crate::input::{Error, Input, Result, Token};
use crate::layout::Block;
use packages::{option_list, Options, Packages};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Article,
    Report,
    Book,
    Letter,
    Beamer,
}
impl Class {
    pub fn chapters(self) -> bool {
        matches!(self, Self::Book | Self::Report)
    }
}
pub struct Article {
    pub bib_order: crate::bibliography::Order,
    pub class: Class,
    pub fields: HashMap<String, Vec<Token>>,
    pub graphics: bool,
    pub booktabs: bool,
    pub images: crate::graphics::Images,
    pub number_pages: bool,
    pub recto_chapters: bool,
    pub width: f64,
    pub height: f64,
    pub size: f64,
    pub latin_modern: bool,
    pub stretch: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub item_gap: f64,
    pub list_gap: f64,
    pub list_indent: f64,
    pub parsep: f64,
    pub partopsep: f64,
    pub title: String,
    pub author: String,
    pub link_color: [u8; 3],
    pub color_links: bool,
    pub links: Vec<String>,
    pub blocks: Vec<Block>,
}

impl Default for Article {
    fn default() -> Self {
        Self {
            class: Class::Article,
            bib_order: Default::default(),
            fields: HashMap::new(),
            recto_chapters: false,
            graphics: false,
            booktabs: false,
            images: Default::default(),
            number_pages: false,
            width: 612.,
            height: 792.,
            size: 12.,
            latin_modern: false,
            stretch: 1.,
            left: 72.,
            right: 72.,
            top: 72.,
            bottom: 72.,
            item_gap: 3.,
            list_gap: 4.,
            list_indent: 16.,
            parsep: 0.,
            partopsep: 0.,
            title: String::new(),
            author: String::new(),
            link_color: [0, 0, 192],
            color_links: false,
            links: Vec::new(),
            blocks: Vec::new(),
        }
    }
}

pub fn dimension(s: &str, em: f64, at: usize) -> Result<f64> {
    let s = s.trim();
    for (unit, scale) in [
        ("cm", 72. / 2.54),
        ("mm", 72. / 25.4),
        ("in", 72.),
        ("pt", 72. / 72.27),
        ("em", em),
    ] {
        if let Some(n) = s.strip_suffix(unit) {
            if let Ok(n) = n.trim().parse::<f64>() {
                if n.is_finite() && n.abs() * scale <= 2000. {
                    return Ok(n * scale);
                }
            }
        }
    }
    Err(Error::new(at, format!("unsupported dimension {s}")))
}

// Split key/value settings only at top-level commas (metadata may contain braced commas).
fn settings(s: &str, at: usize) -> Result<Vec<(&str, &str)>> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut pairs = Vec::new();
    for (i, ch) in s.char_indices().chain(std::iter::once((s.len(), ','))) {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| Error::new(at, "unmatched option brace"))?
            }
            ',' if depth == 0 => {
                let part = s[start..i].trim();
                if !part.is_empty() {
                    let (key, val) = part
                        .split_once('=')
                        .ok_or_else(|| Error::new(at, "expected key=value"))?;
                    let val = val.trim();
                    pairs.push((
                        key.trim(),
                        val.strip_prefix('{')
                            .and_then(|v| v.strip_suffix('}'))
                            .unwrap_or(val),
                    ));
                }
                start = i + 1;
            }
            _ => (),
        }
    }
    if depth != 0 {
        return Err(Error::new(at, "unclosed option brace"));
    }
    Ok(pairs)
}

pub struct Macro {
    pub count: usize,
    pub body: Vec<Token>,
}

impl Macro {
    pub fn expand(&self, input: &mut Input, at: usize) -> Result<()> {
        let mut args = Vec::new();
        for _ in 0..self.count {
            args.push(input.group()?);
        }
        input.expand(&self.body, &args, at)
    }
}

impl Article {
    pub fn font_size(&self, command: &str) -> f64 {
        let sizes = match self.size as u8 {
            10 => [9., 10., 14.4, 17.28],
            11 => [10., 10.95, 14.4, 17.28],
            _ => [10.95, 12., 17.28, 20.74],
        };
        let index = match command {
            "\\small" => 0,
            "\\Large" => 2,
            "\\LARGE" => 3,
            _ => 1,
        };
        sizes[index] * 72. / 72.27
    }
    pub fn preamble(&mut self, i: &mut Input, macros: &mut HashMap<String, Macro>) -> Result<()> {
        let mut packages = Packages::default();
        i.spaces();
        while i.peek() == r"\PassOptionsToPackage" {
            let t = i.pop()?;
            packages.pass(i, t.at)?;
            i.spaces();
        }
        i.expect("\\documentclass")?;
        let options = i.options()?;
        let class = i.argument()?;
        self.class = match class.as_str() {
            "article" => Class::Article,
            "book" => Class::Book,
            "report" => Class::Report,
            "letter" => Class::Letter,
            "beamer" => Class::Beamer,
            _ => return Err(i.error(format!("unsupported document class {class}"))),
        };
        self.number_pages = self.class.chapters();
        if self.class != Class::Article {
            self.size = 10.;
        }
        if self.class == Class::Beamer {
            self.size = 11.;
            self.width = 128. * 72. / 25.4;
            self.height = 96. * 72. / 25.4;
            self.left = 28.;
            self.right = 28.;
            self.top = 18.;
            self.bottom = 18.;
        }
        let mut two_sided = class == "book";
        let mut open_right = class == "book";
        for opt in options.split(',').map(str::trim) {
            match opt {
                "" => (),
                "aspectratio=169" if self.class == Class::Beamer => {
                    self.width = 160. * 72. / 25.4;
                    self.height = 90. * 72. / 25.4;
                }
                "oneside" => two_sided = false,
                "twoside" if self.class.chapters() => two_sided = true,
                "openright" if self.class.chapters() => open_right = true,
                "openany" if self.class.chapters() => open_right = false,
                "10pt" => self.size = 10.,
                "11pt" => self.size = 11.,
                "12pt" => self.size = 12.,
                "a4paper" => {
                    self.width = 210. * 72. / 25.4;
                    self.height = 297. * 72. / 25.4;
                }
                "letterpaper" => {
                    self.width = 612.;
                    self.height = 792.;
                }
                _ => return Err(i.error(format!("unsupported {class} option {opt}"))),
            }
        }
        self.recto_chapters = two_sided && open_right;
        let mut colors = HashMap::from([
            ("blue".to_owned(), [0, 0, 255]),
            ("black".to_owned(), [0, 0, 0]),
        ]);
        self.preamble_commands(i, macros, &mut colors, &mut packages, None)?;
        if self.width - self.left - self.right < 32. || self.height - self.top - self.bottom < 40. {
            return Err(i.error("page margins leave insufficient text area"));
        }
        Ok(())
    }

    fn preamble_commands(
        &mut self,
        i: &mut Input,
        macros: &mut HashMap<String, Macro>,
        colors: &mut HashMap<String, [u8; 3]>,
        packages: &mut Packages,
        mut local: Option<&mut Options>,
    ) -> Result<()> {
        loop {
            i.spaces();
            let t = i.pop()?;
            match i.text(t).to_owned().as_str() {
                cmd @ ("\\title" | "\\author" | "\\date") => {
                    if self.class == Class::Beamer {
                        i.options()?;
                    }
                    self.fields.insert(cmd.into(), i.group()?);
                }
                cmd @ ("\\address" | "\\signature") if self.class == Class::Letter => {
                    self.fields.insert(cmd.into(), i.group()?);
                }
                cmd @ ("\\subtitle" | "\\institute") if self.class == Class::Beamer => {
                    i.options()?;
                    self.fields.insert(cmd.into(), i.group()?);
                }
                "\\input" => i.input_file(t.at, false)?,
                "\\begin" if local.is_none() && i.argument()? == "document" => break,
                "\0endpackage" if local.is_some() => break,
                "\\relax" => (),
                "\\endinput" if local.is_some() => i.end_file(t.at)?,
                "\\DeclareOption" if local.is_some() => {
                    if i.eat("*") {
                        local.as_deref_mut().unwrap().fallback = Some(i.group()?);
                        continue;
                    }
                    let name = i.argument()?;
                    local
                        .as_deref_mut()
                        .unwrap()
                        .declare(name, i.group()?, t.at)?;
                }
                "\\ExecuteOptions" if local.is_some() => {
                    let defaults = option_list(&i.argument()?, t.at)?;
                    local.as_deref().unwrap().apply(i, &defaults, t.at)?;
                }
                "\\ProcessOptions" if local.is_some() => {
                    let supplied_order = i.eat("*");
                    local
                        .as_deref_mut()
                        .unwrap()
                        .process(i, supplied_order, t.at)?;
                }
                "\\PassOptionsToPackage" => packages.pass(i, t.at)?,
                "\\NeedsTeXFormat" => {
                    if i.argument()? != "LaTeX2e" || !i.options()?.is_empty() {
                        return Err(Error::new(t.at, "unsupported LaTeX format requirement"));
                    }
                }
                "\\bibliographystyle" => {
                    self.bib_order = crate::bibliography::Order::parse(i, t.at)?
                }
                "\\ProvidesPackage" => {
                    i.group()?;
                    i.options()?;
                }
                cmd @ ("\\usepackage" | "\\RequirePackage" | "\\RequirePackageWithOptions") => {
                    let opts = if cmd == r"\RequirePackageWithOptions" {
                        local
                            .as_deref()
                            .ok_or_else(|| {
                                Error::new(t.at, "RequirePackageWithOptions needs a package")
                            })?
                            .requested
                            .join(",")
                    } else {
                        i.options()?
                    };
                    let names = i.argument()?;
                    for name in names.split(',').map(str::trim) {
                        let mut requested = packages.pending.remove(name).unwrap_or_default();
                        for option in option_list(&opts, t.at)? {
                            if !requested.contains(&option) {
                                requested.push(option);
                            }
                        }
                        if let Some(previous) = packages.loaded.get(name) {
                            if !requested.iter().all(|opt| previous.contains(opt)) {
                                return Err(Error::new(
                                    t.at,
                                    format!("option clash for package {name}"),
                                ));
                            }
                            continue;
                        }
                        packages.loaded.insert(name.to_owned(), requested.clone());
                        if i.local_package(name, t.at)? {
                            let mut options = Options {
                                requested,
                                ..Default::default()
                            };
                            self.preamble_commands(
                                i,
                                macros,
                                colors,
                                packages,
                                Some(&mut options),
                            )?;
                            if !options.requested.is_empty() && !options.processed {
                                return Err(Error::new(
                                    t.at,
                                    format!("package {name} did not process its options"),
                                ));
                            }
                            continue;
                        }
                        let opts = requested.join(",");
                        match name {
                            "graphicx" if opts.is_empty() => self.graphics = true,
                            "booktabs" if opts.is_empty() => self.booktabs = true,
                            "amsmath" if opts.is_empty() => (),
                            "geometry" => self.geometry(&opts, t.at)?,
                            "inputenc" if opts == "utf8" || opts.is_empty() => (),
                            "lmodern" if opts.is_empty() => self.latin_modern = true,
                            "setspace" | "url" | "hyperref" | "pdfpages" | "enumitem"
                            | "fontawesome5" if opts.is_empty() => {}
                            _ => return Err(Error::new(t.at, format!("unsupported package or options: {name} [{opts}]; place a compatible {name}.sty in the project"))),
                        }
                    }
                }
                "\\setlength" if i.argument()? == "\\parindent" => {
                    if dimension(&i.argument()?, self.size, t.at)? != 0. {
                        return Err(Error::new(
                            t.at,
                            "only zero paragraph indentation is supported",
                        ));
                    }
                }
                "\\pagestyle" => match i.argument()?.as_str() {
                    "plain" => self.number_pages = true,
                    "empty" => self.number_pages = false,
                    _ => return Err(Error::new(t.at, "unsupported page style")),
                },
                "\\setstretch" => {
                    self.stretch = i
                        .argument()?
                        .parse()
                        .ok()
                        .filter(|n| (0.1..=8.).contains(n))
                        .ok_or_else(|| Error::new(t.at, "invalid line spacing"))?;
                }
                "\\definecolor" => {
                    let name = i.argument()?;
                    if i.argument()? != "HTML" {
                        return Err(Error::new(t.at, "expected HTML color"));
                    }
                    let value = i.argument()?;
                    if value.len() != 6 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
                        return Err(Error::new(t.at, "invalid RGB color"));
                    }
                    let n = u32::from_str_radix(&value, 16).unwrap().to_be_bytes();
                    colors.insert(name, [n[1], n[2], n[3]]);
                }
                "\\hypersetup" => {
                    for (k, v) in settings(&i.argument()?, t.at)? {
                        match k {
                            "pdftitle" => self.title = v.into(),
                            "pdfauthor" => self.author = v.into(),
                            "colorlinks" => {
                                self.color_links = v
                                    .parse()
                                    .map_err(|_| Error::new(t.at, "invalid colorlinks value"))?
                            }
                            "urlcolor" => {
                                self.link_color = *colors
                                    .get(v)
                                    .ok_or_else(|| Error::new(t.at, "undefined link color"))?
                            }
                            _ => {
                                return Err(Error::new(
                                    t.at,
                                    format!("unsupported hyperlink setting {k}"),
                                ))
                            }
                        }
                    }
                }
                cmd @ ("\\newcommand" | "\\providecommand" | "\\renewcommand") => {
                    i.eat("*");
                    i.spaces();
                    let name = if i.peek() == "{" {
                        i.argument()?
                    } else {
                        let token = i.pop()?;
                        i.text(token).to_owned()
                    };
                    let count = i.options()?;
                    let count = if count.is_empty() {
                        0
                    } else {
                        count
                            .parse()
                            .ok()
                            .filter(|c| *c <= 9)
                            .ok_or_else(|| Error::new(t.at, "invalid parameter count"))?
                    };
                    if !name.strip_prefix('\\').is_some_and(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|c| c.is_ascii_alphabetic() || (local.is_some() && c == b'@'))
                    }) || (cmd == r"\newcommand" && macros.contains_key(&name))
                    {
                        return Err(Error::new(t.at, "invalid or duplicate command name"));
                    }
                    let body = i.group()?;
                    if cmd == r"\providecommand" && macros.contains_key(&name) {
                        continue;
                    }
                    if cmd == r"\renewcommand" && !macros.contains_key(&name) {
                        return Err(Error::new(
                            t.at,
                            format!("cannot renew undefined command {name}"),
                        ));
                    }
                    macros.insert(name, Macro { count, body });
                }
                "\\setlist" if i.options()? == "itemize" => {
                    for (k, v) in settings(&i.argument()?, t.at)? {
                        match k {
                            "leftmargin" if v == "*" => {
                                self.list_indent = self.font_size("\\normalsize") * 1.28
                            }
                            "leftmargin" => self.list_indent = dimension(v, self.size, t.at)?,
                            "itemsep" => self.item_gap = dimension(v, self.size, t.at)?,
                            "topsep" => self.list_gap = dimension(v, self.size, t.at)?,
                            "parsep" => self.parsep = dimension(v, self.size, t.at)?,
                            "partopsep" => self.partopsep = dimension(v, self.size, t.at)?,
                            _ => {
                                return Err(Error::new(
                                    t.at,
                                    format!("unsupported list setting {k}"),
                                ))
                            }
                        }
                    }
                }
                cmd if macros.contains_key(cmd) => macros[cmd].expand(i, t.at)?,
                cmd => {
                    return Err(Error::new(
                        t.at,
                        format!("unsupported preamble command {cmd}"),
                    ))
                }
            }
        }
        Ok(())
    }

    fn geometry(&mut self, opts: &str, at: usize) -> Result<()> {
        for (k, v) in settings(opts, at)? {
            let n = dimension(v, self.size, at)?;
            if n < 0. {
                return Err(Error::new(at, "negative page margin"));
            }
            match k {
                "margin" => {
                    self.left = n;
                    self.right = n;
                    self.top = n;
                    self.bottom = n;
                }
                "top" => self.top = n,
                "bottom" => self.bottom = n,
                "left" => self.left = n,
                "right" => self.right = n,
                _ => return Err(Error::new(at, format!("unsupported geometry setting {k}"))),
            }
        }
        Ok(())
    }
}
