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
    Conference,
}
impl Class {
    pub fn chapters(self) -> bool {
        matches!(self, Self::Book | Self::Report)
    }
}
pub struct Article {
    pub bib_order: crate::bibliography::Order,
    pub class: Class,
    pub page_refs: crate::layout::contents::PageReferences,
    pub info: std::collections::BTreeMap<String, String>,
    pub fontspec: bool,
    pub icons: Option<crate::icons::FontAwesome>,
    pub fonts: std::cell::RefCell<crate::fonts::opentype::Fonts>,
    pub environments: HashMap<String, (Macro, Vec<Token>)>,
    pub fields: HashMap<String, Vec<Token>>,
    pub graphics: bool,
    pub internal_links: HashMap<usize, usize>,
    pub contents_name: String,
    pub footnotes: Vec<Vec<Block>>,

    pub efbox: bool,
    pub natbib: bool,
    pub adjustbox: bool,
    pub tabularx: bool,
    pub multirow: bool,
    pub biblatex: bool,
    pub small_captions: bool,
    pub bold_caption_label: bool,
    pub linktocpage: bool,
    pub tikz: bool,
    pub parskip: bool,
    pub longtable: bool,
    pub minted: bool,
    pub dirtree: bool,
    pub directory: Vec<crate::layout::contents::Entry>,

    pub graphics_paths: Vec<std::path::PathBuf>,
    pub colors: crate::color::Palette,
    pub xcolor: bool,
    pub hyperref: bool,
    pub url: bool,
    pub geometry_loaded: bool,
    pub page: Geometry,
    pub two_sided: bool,
    pub amsmath: bool,
    pub operators: HashMap<String, String>,
    pub booktabs: bool,
    pub images: crate::graphics::Images,
    pub number_pages: bool,
    pub recto_chapters: bool,
    pub title_page: bool,
    pub size: f64,
    pub latin_modern: bool,
    pub stretch: f64,
    pub table_stretch: f64,
    pub table_extra: f64,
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
            page_refs: Default::default(),
            info: Default::default(),
            fontspec: false,
            icons: None,
            fonts: Default::default(),
            environments: HashMap::new(),
            fields: HashMap::new(),
            recto_chapters: false,
            title_page: false,
            internal_links: HashMap::new(),
            contents_name: "Contents".into(),
            footnotes: Vec::new(),
            graphics: false,
            efbox: false,
            natbib: false,
            adjustbox: false,
            tabularx: false,
            multirow: false,
            biblatex: false,
            small_captions: false,
            bold_caption_label: false,
            linktocpage: false,
            tikz: false,
            parskip: false,
            longtable: false,
            minted: false,
            dirtree: false,
            directory: Vec::new(),
            graphics_paths: Vec::new(),
            colors: Default::default(),
            xcolor: false,
            hyperref: false,
            url: false,
            geometry_loaded: false,
            page: Geometry::default(),
            two_sided: false,
            amsmath: false,
            operators: HashMap::new(),
            booktabs: false,
            images: Default::default(),
            number_pages: false,
            size: 12.,
            latin_modern: false,
            stretch: 1.,
            table_stretch: 1.,
            table_extra: 0.,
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
        ("ex", em * 0.43),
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
    // First entry is the literal prefix; following entries delimit each argument.
    pattern: Vec<Vec<Token>>,
    default: Option<Vec<Token>>,
    pub body: Vec<Token>,
}

impl Macro {
    fn parameters(input: &mut Input, at: usize) -> Result<usize> {
        let count = input.options()?;
        if count.is_empty() {
            return Ok(0);
        }
        count
            .parse()
            .ok()
            .filter(|n| *n <= 9)
            .ok_or_else(|| Error::new(at, "invalid parameter count"))
    }

    fn command(input: &mut Input, count: usize) -> Result<Self> {
        input.spaces();
        let default = if count > 0 && input.peek() == "[" {
            Some(input.optional_tokens()?)
        } else {
            None
        };
        Ok(Self {
            pattern: vec![Vec::new(); count + 1],
            default,
            body: input.group()?,
        })
    }

    pub fn definition(input: &mut Input, at: usize) -> Result<(String, Self)> {
        input.spaces();
        let command = input.pop()?;
        let name = input.text(command).to_owned();
        if !name.starts_with('\\') || name.len() < 2 {
            return Err(Error::new(at, "expected control sequence after def"));
        }
        input.spaces();
        let mut pattern = vec![Vec::new()];
        while input.peek() != "{" {
            if input.eat("#") {
                if pattern.len() > 9 || !input.eat(&pattern.len().to_string()) {
                    return Err(Error::new(
                        at,
                        "expected consecutive macro parameters #1 through #9",
                    ));
                }
                pattern.push(Vec::new());
            } else {
                let t = input.pop()?;
                if input.text(t) == "}" {
                    return Err(Error::new(
                        t.at,
                        "unexpected closing brace in macro definition",
                    ));
                }
                pattern.last_mut().unwrap().push(t);
            }
        }
        Ok((
            name,
            Self {
                pattern,
                default: None,
                body: input.group()?,
            },
        ))
    }

    pub fn expand(&self, input: &mut Input, at: usize) -> Result<()> {
        if !input.eat_delimiter(&self.pattern[0]) {
            return Err(Error::new(at, "macro use does not match its definition"));
        }
        let mut args = Vec::new();
        for (index, delimiter) in self.pattern[1..].iter().enumerate() {
            if index == 0 && self.default.is_some() {
                input.spaces();
                args.push(if input.peek() == "[" {
                    input.optional_tokens()?
                } else {
                    self.default.clone().unwrap_or_default()
                });
            } else if delimiter.is_empty() {
                args.push(input.macro_argument()?);
            } else {
                args.push(input.delimited_argument(delimiter, at)?);
            }
        }
        input.expand(&self.body, &args, at)
    }
}

impl Article {
    pub fn pdf_info(&mut self, input: &mut Input, at: usize) -> Result<()> {
        let dictionary = input.argument()?;
        let mut chars = dictionary.chars().peekable();
        loop {
            while chars.next_if(|c| c.is_whitespace()).is_some() {}
            if chars.peek().is_none() {
                break;
            }
            if chars.next() != Some('/') {
                return Err(Error::new(at, "expected a PDF information key"));
            }
            let mut key = String::new();
            while let Some(c) = chars.next_if(char::is_ascii_alphabetic) {
                key.push(c);
            }
            while chars.next_if(|c| c.is_whitespace()).is_some() {}
            if chars.next() != Some('(') {
                return Err(Error::new(
                    at,
                    "expected a parenthesized PDF information string",
                ));
            }
            let mut value = String::new();
            let mut depth = 1;
            loop {
                let ch = chars
                    .next()
                    .ok_or_else(|| Error::new(at, "unterminated PDF information string"))?;
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    '\\' => {
                        let next = chars
                            .next()
                            .ok_or_else(|| Error::new(at, "unterminated PDF string escape"))?;
                        value.push(match next {
                            '(' | ')' | '\\' => next,
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            _ => return Err(Error::new(at, "unsupported PDF string escape")),
                        });
                        continue;
                    }
                    _ => (),
                }
                value.push(ch);
            }
            match key.as_str() {
                "Title" => self.title = value,
                "Author" => self.author = value,
                "Subject" | "Keywords" | "Creator" => {
                    self.info.insert(key, value);
                }
                _ => {
                    return Err(Error::new(
                        at,
                        format!("unsupported PDF information key /{key}"),
                    ))
                }
            }
        }
        Ok(())
    }

    pub fn set_length(&mut self, name: &str, value: &str, em: f64, at: usize) -> Result<()> {
        match name {
            r"\extrarowheight" => self.table_extra = dimension(value, em, at)?,
            r"\parindent" => {
                if dimension(value, em, at)? != 0. {
                    return Err(Error::new(
                        at,
                        "only zero paragraph indentation is supported",
                    ));
                }
            }
            _ => return Err(Error::new(at, "unsupported length register")),
        }
        Ok(())
    }

    pub fn renew_layout_command(
        &mut self,
        name: &str,
        input: &mut Input,
        at: usize,
    ) -> Result<bool> {
        match name {
            r"\contentsname" => self.contents_name = input.argument()?,
            r"\arraystretch" => {
                self.table_stretch = input
                    .argument()?
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n > 0. && *n <= 10.)
                    .ok_or_else(|| Error::new(at, "invalid arraystretch"))?
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub fn paragraph_gap(&self) -> f64 {
        if self.parskip {
            0.5 * crate::layout::baseline_skip(self.font_size(r"\normalsize"))
        } else {
            0.
        }
    }

    pub fn font_size(&self, command: &str) -> f64 {
        let sizes = match self.size as u8 {
            10 => [5., 7., 8., 9., 10., 12., 14.4, 17.28, 20.74, 24.88],
            11 => [6., 8., 9., 10., 10.95, 12., 14.4, 17.28, 20.74, 24.88],
            _ => [6., 8., 10., 10.95, 12., 14.4, 17.28, 20.74, 24.88, 24.88],
        };
        let index = match command {
            r"\tiny" => 0,
            r"\scriptsize" => 1,
            r"\footnotesize" => 2,
            r"\small" => 3,
            r"\large" => 5,
            r"\Large" => 6,
            r"\LARGE" => 7,
            r"\huge" => 8,
            r"\Huge" => 9,
            _ => 4,
        };
        sizes[index] * 72. / 72.27
    }
    pub fn preamble(
        &mut self,
        i: &mut Input,
        macros: &mut HashMap<String, Macro>,
        styles: &mut crate::package_styles::Styles,
    ) -> Result<()> {
        let mut packages = Packages::default();
        i.spaces();
        while i.peek() == r"\PassOptionsToPackage" {
            let t = i.pop()?;
            packages.pass(i, t.at)?;
            i.spaces();
        }
        i.expect("\\documentclass")?;
        let mut options = i.options()?;
        let mut class = i.argument()?;
        let mut class_options = Packages::default();
        while !matches!(
            class.as_str(),
            "article" | "book" | "report" | "letter" | "beamer" | "IEEEtran"
        ) {
            let at = i.position();
            if !i.local_class(&class, at)? {
                return Err(Error::new(
                    at,
                    format!("unsupported document class {class}"),
                ));
            }
            let mut declarations = Options {
                requested: option_list(&options, at)?,
                ..Default::default()
            };
            loop {
                i.spaces();
                let token = i.pop()?;
                match i.text(token).to_owned().as_str() {
                    r"\NeedsTeXFormat" if i.argument()? == "LaTeX2e" => {
                        i.options()?;
                    }
                    r"\ProvidesClass" => {
                        i.group()?;
                        i.options()?;
                    }
                    r"\DeclareOption" => declarations.declaration(i, token.at)?,
                    r"\ExecuteOptions" => {
                        let defaults = option_list(&i.argument()?, token.at)?;
                        declarations.apply(i, &defaults, token.at)?;
                    }
                    r"\ProcessOptions" => {
                        let starred = i.eat("*");
                        declarations.process(i, starred, token.at)?;
                    }
                    r"\relax" => (),
                    r"\PassOptionsToClass" => class_options.pass(i, token.at)?,
                    r"\def" => {
                        let (name, definition) = Macro::definition(i, token.at)?;
                        macros.insert(name, definition);
                    }
                    cmd @ (r"\LoadClass" | r"\LoadClassWithOptions") => {
                        let mut base_options = if cmd == r"\LoadClass" {
                            option_list(&i.options()?, token.at)?
                        } else {
                            Vec::new()
                        };
                        class = i.argument()?;
                        let mut forwarded =
                            class_options.pending.remove(&class).unwrap_or_default();
                        forwarded.append(&mut base_options);
                        if cmd == r"\LoadClassWithOptions" || !declarations.processed {
                            forwarded.extend(declarations.requested);
                        }
                        options = forwarded.join(",");
                        break;
                    }
                    _ => {
                        return Err(Error::new(
                            token.at,
                            "expected a base class declared with LoadClass",
                        ))
                    }
                }
            }
        }
        self.class = match class.as_str() {
            "article" => Class::Article,
            "book" => Class::Book,
            "report" => Class::Report,
            "letter" => Class::Letter,
            "beamer" => Class::Beamer,
            "IEEEtran" if options.split(',').any(|o| o.trim() == "conference") => Class::Conference,
            _ => return Err(i.error(format!("unsupported document class {class}"))),
        };
        self.number_pages = self.class.chapters();
        self.title_page = self.class.chapters();
        self.latin_modern = self.class.chapters();
        if self.class != Class::Article {
            self.size = 10.;
        }
        if self.class == Class::Beamer {
            self.size = 11.;
            self.page.width = 128. * 72. / 25.4;
            self.page.height = 96. * 72. / 25.4;
            self.page.left = 28.;
            self.page.right = 28.;
            self.page.top = 18.;
            self.page.bottom = 18.;
        }
        if self.class == Class::Conference {
            self.page.left = 48.;
            self.page.right = 48.;
            self.page.top = 54.;
            self.page.bottom = 72.;
        }
        let mut two_sided = class == "book";
        let mut open_right = class == "book";
        for opt in options.split(',').map(str::trim) {
            match opt {
                "" => (),
                "aspectratio=169" if self.class == Class::Beamer => {
                    self.page.width = 160. * 72. / 25.4;
                    self.page.height = 90. * 72. / 25.4;
                }
                "conference" if self.class == Class::Conference => (),
                "titlepage" | "notitlepage"
                    if matches!(self.class, Class::Article | Class::Report | Class::Book) =>
                {
                    self.title_page = opt == "titlepage";
                }
                "oneside" => two_sided = false,
                "twoside" if self.class.chapters() || self.class == Class::Article => {
                    two_sided = true
                }
                "openright" if self.class.chapters() => open_right = true,
                "openany" if self.class.chapters() => open_right = false,
                "10pt" => self.size = 10.,
                "11pt" => self.size = 11.,
                "12pt" => self.size = 12.,
                "a4paper" => {
                    self.page.width = 210. * 72. / 25.4;
                    self.page.height = 297. * 72. / 25.4;
                }
                "letterpaper" => {
                    self.page.width = 612.;
                    self.page.height = 792.;
                }
                _ => return Err(i.error(format!("unsupported {class} option {opt}"))),
            }
        }
        self.two_sided = two_sided;
        self.recto_chapters = two_sided && open_right;
        if self.class.chapters() {
            self.list_indent = 2.5 * self.font_size(r"\normalsize");
        }
        self.preamble_commands(i, macros, &mut packages, None, styles)?;
        if i.needs_latin1 && !i.latin1 {
            return Err(i.error(
                "source is not valid UTF-8; Latin-1 input requires the latin1 inputenc option",
            ));
        }
        self.page.validate(i.position())?;
        Ok(())
    }

    fn preamble_commands(
        &mut self,
        i: &mut Input,
        macros: &mut HashMap<String, Macro>,
        packages: &mut Packages,
        mut local: Option<&mut Options>,
        styles: &mut crate::package_styles::Styles,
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
                "\\input" => i.input_file(t.at, false, styles)?,
                "\\begin" if local.is_none() && i.argument()? == "document" => break,
                "\0endpackage" if local.is_some() => break,
                "\\relax" => (),
                r"\IEEEoverridecommandlockouts" if self.class == Class::Conference => (),
                r"\def" => {
                    let (name, body) = Macro::definition(i, t.at)?;
                    macros.insert(name, body);
                }
                r"\setmainfont" if self.fontspec => {
                    let name = i.argument()?;
                    self.fonts.get_mut().select(&name, i, t.at)?;
                }
                r"\pdfinfo" => self.pdf_info(i, t.at)?,
                r"\ifnum" => i.numeric_conditional(macros, t.at)?,
                r"\newenvironment" => {
                    i.eat("*");
                    let name = i.argument()?;
                    if name.is_empty()
                        || !name.bytes().all(|b| b.is_ascii_alphabetic() || b == b'*')
                        || matches!(
                            name.as_str(),
                            "document"
                                | "figure"
                                | "table"
                                | "tabular"
                                | "enumerate"
                                | "itemize"
                                | "center"
                        )
                        || self.environments.contains_key(&name)
                    {
                        return Err(Error::new(t.at, "invalid or duplicate environment name"));
                    }
                    let count = Macro::parameters(i, t.at)?;
                    let begin = Macro::command(i, count)?;
                    self.environments.insert(name, (begin, i.group()?));
                }
                "\0endclass" => (),
                "\\endinput" if local.is_some() || i.in_class(t.at) => i.end_file(t.at)?,
                "\\DeclareOption" if local.is_some() => {
                    local.as_deref_mut().unwrap().declaration(i, t.at)?;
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
                "\\NeedsTeXFormat" => packages::require_format(i, t.at)?,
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
                        if !i.local_package(name, t.at)? {
                            if self.builtin_package(i, t.at, name, &requested)? {
                                continue;
                            }
                            let (bundle, member, bytes) =
                                styles.load(name).map_err(|e| Error::new(t.at, e))?;
                            i.remote_source(bundle, member, bytes, t.at, true)?;
                        }
                        let mut options = Options {
                            requested,
                            ..Default::default()
                        };
                        self.preamble_commands(i, macros, packages, Some(&mut options), styles)?;
                        if !options.requested.is_empty() && !options.processed {
                            return Err(Error::new(
                                t.at,
                                format!("package {name} did not process its options"),
                            ));
                        }
                    }
                }
                "\\setlength" => {
                    let name = i.command_name()?;
                    let em = self.font_size(r"\normalsize");
                    self.set_length(&name, &i.argument()?, em, t.at)?;
                }
                "\\pagestyle" => match i.argument()?.as_str() {
                    "plain" => self.number_pages = true,
                    "empty" => self.number_pages = false,
                    _ => return Err(Error::new(t.at, "unsupported page style")),
                },
                "\\setstretch" | "\\linespread" => {
                    self.stretch = i
                        .argument()?
                        .parse()
                        .ok()
                        .filter(|n| (0.1..=8.).contains(n))
                        .ok_or_else(|| Error::new(t.at, "invalid line spacing"))?;
                }
                "\\geometry" if self.geometry_loaded => {
                    self.page.configure(&i.argument()?, self.size, true, t.at)?
                }
                "\\graphicspath" if self.graphics => {
                    i.spaces();
                    i.expect("{")?;
                    self.graphics_paths.clear();
                    loop {
                        i.spaces();
                        if i.eat("}") {
                            break;
                        }
                        let dir = std::path::PathBuf::from(i.argument()?);
                        if dir.is_absolute()
                            || dir.to_string_lossy().contains('\\')
                            || dir
                                .components()
                                .any(|c| c == std::path::Component::ParentDir)
                        {
                            return Err(Error::new(
                                t.at,
                                "expected a project-relative graphics directory",
                            ));
                        }
                        self.graphics_paths.push(dir);
                    }
                }
                cmd @ ("\\definecolor" | "\\colorlet") if cmd == r"\definecolor" || self.xcolor => {
                    self.define_color(cmd == r"\colorlet", i, t.at)?
                }
                "\\hypersetup" => self.hyper_options(&i.argument()?, t.at)?,
                "\\DeclareMathOperator" if self.amsmath => {
                    let name = i.argument()?;
                    let text = i.argument()?;
                    if !name.strip_prefix('\\').is_some_and(|s| {
                        !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic())
                    }) || self.operators.contains_key(&name)
                        || macros.contains_key(&name)
                    {
                        return Err(Error::new(t.at, "invalid or duplicate math operator"));
                    }
                    Self::check_operator(&text, t.at)?;
                    self.operators.insert(name, text);
                }
                cmd @ ("\\newcommand" | "\\providecommand" | "\\renewcommand") => {
                    i.eat("*");
                    let name = i.command_name()?;
                    let count = Macro::parameters(i, t.at)?;
                    if !name.strip_prefix('\\').is_some_and(|s| {
                        !s.is_empty()
                            && s.bytes().all(|c| {
                                c.is_ascii_alphabetic()
                                    || ((local.is_some() || i.in_class(t.at)) && c == b'@')
                            })
                    }) || (cmd == r"\newcommand" && macros.contains_key(&name))
                    {
                        return Err(Error::new(t.at, "invalid or duplicate command name"));
                    }
                    if count == 0
                        && cmd == r"\renewcommand"
                        && self.renew_layout_command(&name, i, t.at)?
                    {
                        continue;
                    }
                    let definition = Macro::command(i, count)?;
                    if cmd == r"\providecommand" && macros.contains_key(&name) {
                        continue;
                    }
                    if cmd == r"\renewcommand" && !macros.contains_key(&name) {
                        return Err(Error::new(
                            t.at,
                            format!("cannot renew undefined command {name}"),
                        ));
                    }
                    macros.insert(name, definition);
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

    fn builtin_package(
        &mut self,
        i: &mut Input,
        at: usize,
        name: &str,
        requested: &[String],
    ) -> Result<bool> {
        let opts = requested.join(",");
        let require = |valid: bool| {
            if valid {
                Ok(())
            } else {
                Err(Error::new(
                    at,
                    format!("unsupported package options: {name} [{opts}]"),
                ))
            }
        };
        let flag = match name {
            "graphicx" => Some(&mut self.graphics),
            "booktabs" => Some(&mut self.booktabs),
            "amsmath" => Some(&mut self.amsmath),
            "color" | "xcolor" => Some(&mut self.xcolor),
            "longtable" => Some(&mut self.longtable),
            "minted" => Some(&mut self.minted),
            "dirtree" => Some(&mut self.dirtree),
            "tabularx" => Some(&mut self.tabularx),
            "multirow" => Some(&mut self.multirow),
            "xurl" => Some(&mut self.url),
            "tikz" => Some(&mut self.tikz),
            "efbox" => Some(&mut self.efbox),
            "natbib" => Some(&mut self.natbib),
            "fontspec" => Some(&mut self.fontspec),
            "lmodern" => Some(&mut self.latin_modern),
            _ => None,
        };
        if let Some(flag) = flag {
            require(opts.is_empty())?;
            *flag = true;
            return Ok(true);
        }
        match name {
            "geometry" => {
                self.geometry_loaded = true;
                self.page.configure(&opts, self.size, true, at)?;
            }
            "hyperref" => {
                self.hyperref = true;
                self.url = true;
                self.hyper_options(&opts, at)?;
            }
            "adjustbox" => {
                require(opts.is_empty() || opts == "export")?;
                self.adjustbox = true;
            }
            "biblatex" => {
                require(
                    requested
                        .iter()
                        .all(|k| matches!(k.as_str(), "style=apa" | "backend=biber")),
                )?;
                self.biblatex = true;
            }
            "caption" => {
                require(
                    requested
                        .iter()
                        .all(|k| matches!(k.as_str(), "font=small" | "labelfont=bf")),
                )?;
                self.small_captions = requested.iter().any(|k| k == "font=small");
                self.bold_caption_label = requested.iter().any(|k| k == "labelfont=bf");
            }
            "parskip" => {
                require(opts.is_empty() || opts == "parfill")?;
                self.parskip = true;
                let gap = self.paragraph_gap();
                self.list_gap = gap;
                self.item_gap = gap;
                self.parsep = gap;
            }
            "url" => {
                require(opts.is_empty() || opts == "hyphens")?;
                self.url = true;
            }
            "inputenc" => {
                require(matches!(opts.as_str(), "" | "utf8" | "latin1"))?;
                if opts == "latin1" {
                    i.latin1 = true;
                }
            }
            "fontawesome5" => {
                require(opts.is_empty() || opts == "free")?;
                self.icons = Some(Default::default());
            }
            "array" | "float" | "multicol" | "cite" | "textcomp" | "amsfonts" | "amssymb"
            | "algorithmic" | "setspace" | "pdfpages" | "enumitem" => {
                require(opts.is_empty())?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn define_color(&mut self, alias: bool, input: &mut Input, at: usize) -> Result<()> {
        let name = input.argument()?;
        let model = if alias {
            String::new()
        } else {
            input.argument()?
        };
        let value = input.argument()?;
        self.colors.define(name, &model, &value, at)
    }

    pub fn check_operator(text: &str, at: usize) -> Result<()> {
        if text.is_empty()
            || !text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " -.".contains(c))
        {
            return Err(Error::new(at, "expected a plain math operator name"));
        }
        Ok(())
    }

    fn hyper_options(&mut self, opts: &str, at: usize) -> Result<()> {
        for option in option_list(opts, at)? {
            let (key, val) = option.split_once('=').unwrap_or((&option, "true"));
            let val = val.trim();
            let val = val
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .unwrap_or(val);
            match key.trim() {
                "pdftitle" => self.title = val.into(),
                "pdfauthor" => self.author = val.into(),
                "colorlinks" => {
                    self.color_links = val
                        .parse()
                        .map_err(|_| Error::new(at, "invalid colorlinks value"))?
                }
                "linktocpage" => {
                    self.linktocpage = val
                        .parse()
                        .map_err(|_| Error::new(at, "invalid linktocpage value"))?
                }
                "urlcolor" => self.link_color = self.colors.resolve("", val, at)?,
                "hidelinks" if val == "true" => self.color_links = false,
                _ => {
                    return Err(Error::new(
                        at,
                        format!("unsupported hyperlink setting {key}"),
                    ))
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct Geometry {
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            width: 612.,
            height: 792.,
            left: 72.,
            right: 72.,
            top: 72.,
            bottom: 72.,
        }
    }
}

impl Geometry {
    pub fn text_width(self) -> f64 {
        self.width - self.left - self.right
    }
    pub fn text_height(self) -> f64 {
        self.height - self.top - self.bottom
    }
    fn validate(self, at: usize) -> Result<()> {
        if self.text_width() < 32. || self.text_height() < 40. {
            return Err(Error::new(at, "page margins leave insufficient text area"));
        }
        Ok(())
    }

    // A new layout starts with geometry's 70% body, independent of the preamble.
    pub fn new_layout(self, opts: &str, em: f64, two_sided: bool, at: usize) -> Result<Self> {
        let left = self.width * if two_sided { 0.12 } else { 0.15 };
        let mut page = Self {
            left,
            right: self.width * 0.3 - left,
            top: self.height * 0.12,
            bottom: self.height * 0.18,
            ..self
        };
        page.configure(opts, em, false, at)?;
        page.validate(at)?;
        Ok(page)
    }

    pub fn configure(&mut self, opts: &str, em: f64, preamble: bool, at: usize) -> Result<()> {
        let mut landscape = self.width > self.height;
        let margin = |s: &str| {
            dimension(s, em, at).and_then(|v| {
                if v < 0. {
                    Err(Error::new(at, "negative page margin"))
                } else {
                    Ok(v)
                }
            })
        };
        for opt in option_list(opts, at)? {
            match opt.as_str() {
                "a4paper" | "a5paper" | "letterpaper" | "landscape" | "portrait" if !preamble => {
                    continue
                }
                "a4paper" => {
                    self.width = 210. * 72. / 25.4;
                    self.height = 297. * 72. / 25.4;
                }
                "a5paper" => {
                    self.width = 148. * 72. / 25.4;
                    self.height = 210. * 72. / 25.4;
                }
                "letterpaper" => {
                    self.width = 612.;
                    self.height = 792.;
                }
                "landscape" => landscape = true,
                "portrait" => landscape = false,
                _ => {
                    let (key, value) = opt.split_once('=').ok_or_else(|| {
                        Error::new(at, format!("unsupported geometry setting {opt}"))
                    })?;
                    let value = value.trim();
                    let val = value
                        .strip_prefix('{')
                        .and_then(|v| v.strip_suffix('}'))
                        .unwrap_or(value);
                    match key.trim() {
                        "margin" | "hmargin" | "vmargin" => {
                            let (a, b) = val.split_once(',').unwrap_or((val, val));
                            let pair = (margin(a)?, margin(b)?);
                            match key.trim() {
                                "hmargin" => (self.left, self.right) = pair,
                                "vmargin" => (self.top, self.bottom) = pair,
                                _ => {
                                    (self.left, self.right) = (pair.0, pair.0);
                                    (self.top, self.bottom) = (pair.1, pair.1);
                                }
                            }
                        }
                        "top" => self.top = margin(val)?,
                        "bottom" => self.bottom = margin(val)?,
                        "left" => self.left = margin(val)?,
                        "right" => self.right = margin(val)?,
                        other => {
                            return Err(Error::new(
                                at,
                                format!("unsupported geometry setting {other}"),
                            ))
                        }
                    }
                }
            }
        }
        if (self.width > self.height) != landscape {
            std::mem::swap(&mut self.width, &mut self.height);
        }
        Ok(())
    }
}
