mod math;
use crate::article::{dimension, Article, Class, Macro};
use crate::input::{Error, Input, Result};
use crate::layout::{Block, Face, Glyph, Style};
use crate::structure::Target;
use std::collections::HashMap;

#[derive(Default)]
struct Flow {
    blocks: Vec<Block>,
    text: Vec<Glyph>,
}

impl Flow {
    fn flush(&mut self) {
        // End a paragraph by discarding its final glue node. Separate groups can
        // contribute distinct spaces, including after the last word on a filled line.
        if self.text.last().is_some_and(|g| g.c == ' ') {
            self.text.pop();
        }
        if !self.text.is_empty() {
            self.blocks
                .push(Block::Text(std::mem::take(&mut self.text)));
        }
    }
    fn block(&mut self, b: Block) {
        self.flush();
        self.blocks.push(b);
    }
    fn space(&mut self, style: Style) {
        if self.text.last().is_some_and(|g| g.c != '\t') {
            self.text.push(Glyph::new(' ', style));
        }
    }
}

#[derive(PartialEq, Eq)]
enum Boundary {
    End,
    Cell,
    Row,
}

struct Parser<'a> {
    input: &'a mut Input,
    article: Article,
    structure: crate::structure::Structure,
    enumerations: Vec<usize>,
    bibliography_item: usize,
    current_geometry: Option<crate::article::Geometry>,
    saved_geometry: HashMap<String, crate::article::Geometry>,
    generated_bibliography: bool,
    bib: crate::bibliography::Bibliography,
    macros: HashMap<String, Macro>,
}

impl Parser<'_> {
    fn read_color(&mut self, at: usize) -> Result<crate::color::Rgb> {
        let model = self.input.options()?;
        let value = self.input.argument()?;
        self.article.colors.resolve(&model, &value, at)
    }

    fn link_style(&mut self, uri: String, style: Style, at: usize) -> Result<Style> {
        if !["https://", "http://", "mailto:", "tel:"]
            .iter()
            .any(|s| uri.starts_with(s))
            || uri.chars().any(|c| c.is_control())
        {
            return Err(Error::new(at, "unsupported hyperlink target"));
        }
        let link = self.article.links.len();
        self.article.links.push(uri);
        let color = if self.article.color_links {
            Some(self.article.link_color)
        } else {
            style.color
        };
        Ok(Style {
            link: Some(link),
            color,
            ..style
        })
    }

    fn group(&mut self, flow: &mut Flow, style: Style, depth: usize) -> Result<()> {
        self.input.spaces();
        self.input.expect("{")?;
        self.nested(flow, style, "}", depth + 1)
    }
    fn nested(&mut self, flow: &mut Flow, style: Style, end: &str, depth: usize) -> Result<()> {
        let previous = self.structure.current.clone();
        let result = self.scope(flow, style, end, depth);
        self.structure.current = previous;
        result.map(|_| ())
    }

    fn field(
        &mut self,
        name: &str,
        flow: &mut Flow,
        style: Style,
        depth: usize,
        at: usize,
    ) -> Result<()> {
        if let Some(body) = self.article.fields.get(name) {
            self.input.push_group(body, at)?;
            self.nested(flow, style, "}", depth + 1)?;
            flow.flush();
        }
        Ok(())
    }

    fn title(&mut self, flow: &mut Flow, style: Style, depth: usize, at: usize) -> Result<()> {
        if !self.article.fields.contains_key(r"\title") {
            return Err(Error::new(at, "title page needs a title in the preamble"));
        }
        let mut title = Flow::default();
        for name in [r"\title", r"\subtitle", r"\author", r"\institute", r"\date"] {
            if self.article.fields.contains_key(name) {
                let face = if name == r"\title" {
                    Style {
                        size: style.size * 1.6,
                        ..style
                    }
                } else {
                    style
                };
                self.field(name, &mut title, face, depth, at)?;
                title.block(Block::Gap(4.));
            }
        }
        flow.block(Block::Center(title.blocks));
        Ok(())
    }

    fn heading(&mut self, flow: &mut Flow, style: Style, depth: usize, level: usize) -> Result<()> {
        let starred = self.input.eat("*");
        let numbered = !starred && (level < 3 || !self.article.class.chapters());
        if !starred {
            // Only the full title is displayed in the body.
            self.input.options()?;
        }
        if level == 0 {
            flow.block(Block::PageBreak {
                recto: self.article.recto_chapters,
            });
        }
        flow.block(Block::Gap(6.));
        let heading = Style {
            face: Face::Bold,
            size: self.article.size * [1.85, 1.65, 1.3, 1.1][level],
            ..style
        };
        if numbered {
            let number = self.structure.step(level, self.article.class.chapters());
            if level == 0 {
                flow.text.extend(
                    format!("Chapter {number}")
                        .chars()
                        .map(|c| Glyph::new(c, heading)),
                );
                flow.flush();
            } else {
                flow.text
                    .extend(number.chars().map(|c| Glyph::new(c, heading)));
                flow.space(heading);
            }
        }
        self.group(flow, heading, depth)?;
        flow.block(Block::Gap(6.));
        Ok(())
    }
    fn bibliography_heading(&mut self, flow: &mut Flow, style: Style) {
        flow.flush();
        let heading = if self.article.class.chapters() {
            flow.block(Block::PageBreak {
                recto: self.article.recto_chapters,
            });
            "Bibliography"
        } else {
            flow.block(Block::Gap(0.65 * style.size));
            "References"
        };
        let heading_style = Style {
            face: Face::Bold,
            size: style.size * 1.65,
            ..style
        };
        flow.text
            .extend(heading.chars().map(|c| Glyph::new(c, heading_style)));
        flow.flush();
    }

    fn partial_rule(
        &mut self,
        column_count: usize,
        em: f64,
        at: usize,
    ) -> Result<crate::layout::ColumnRule> {
        let width = self.input.options()?;
        let thickness = if width.is_empty() {
            0.03 * em
        } else {
            dimension(&width, em, at)?
        };
        let mut left = 0.;
        let mut right = 0.;
        self.input.spaces();
        if self.input.eat("(") {
            loop {
                self.input.spaces();
                if self.input.eat(")") {
                    break;
                }
                let side = self.input.pop()?;
                let trim = match self.input.text(side) {
                    "l" => &mut left,
                    "r" => &mut right,
                    _ => return Err(Error::new(side.at, "expected l or r in partial rule trim")),
                };
                self.input.spaces();
                *trim = if self.input.peek() == "{" {
                    dimension(&self.input.argument()?, em, at)?
                } else {
                    0.5 * em
                };
            }
        }
        if thickness < 0. || left < 0. || right < 0. {
            return Err(Error::new(at, "expected nonnegative rule dimensions"));
        }
        let range = self.input.argument()?;
        let columns = range
            .split_once('-')
            .and_then(|(a, b)| {
                let first = a.trim().parse::<usize>().ok()?;
                let last = b.trim().parse::<usize>().ok()?;
                (1 <= first && first <= last && last <= column_count).then(|| first - 1..last)
            })
            .ok_or_else(|| {
                Error::new(
                    at,
                    format!("expected a column range between 1 and {column_count}"),
                )
            })?;
        Ok(crate::layout::ColumnRule {
            columns,
            left_trim: left,
            right_trim: right,
            thickness,
        })
    }

    fn table(&mut self, style: Style, depth: usize, at: usize) -> Result<Block> {
        use crate::layout::TableRow;
        let columns: Vec<char> = self
            .input
            .argument()?
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if columns.is_empty() || !columns.iter().all(|c| matches!(c, 'l' | 'c' | 'r')) {
            return Err(Error::new(at, "supported table columns are l, c, and r"));
        }
        let mut rows = Vec::new();
        let mut cells = Vec::new();
        loop {
            self.input.spaces();
            if cells.is_empty() {
                let cmd = self.input.peek();
                if self.article.booktabs && cmd == r"\cmidrule" {
                    let mut rules = Vec::new();
                    while self.input.peek() == r"\cmidrule" {
                        let start = self.input.pop()?;
                        rules.push(self.partial_rule(columns.len(), style.size, start.at)?);
                        self.input.spaces();
                    }
                    rows.push(TableRow::PartialRules(rules, style.color, style.size));
                    continue;
                }
                if cmd == r"\hline" {
                    self.input.pop()?;
                    rows.push(TableRow::Rule {
                        color: style.color,
                        before: 0.,
                        thickness: 0.4,
                        after: 0.,
                    });
                    continue;
                }
                if self.article.booktabs
                    && matches!(
                        cmd,
                        r"\toprule" | r"\midrule" | r"\bottomrule" | r"\addlinespace"
                    )
                {
                    let token = self.input.pop()?;
                    let opt = self.input.options()?;
                    let cmd = self.input.text(token);
                    let default = match cmd {
                        r"\addlinespace" => 0.5,
                        r"\midrule" => 0.05,
                        _ => 0.08,
                    } * style.size;
                    let length = if opt.is_empty() {
                        default
                    } else {
                        dimension(&opt, style.size, token.at)?
                    };
                    if length < 0. {
                        return Err(Error::new(
                            token.at,
                            "expected nonnegative rule width or spacing",
                        ));
                    }
                    rows.push(if cmd == r"\addlinespace" {
                        TableRow::Gap(length)
                    } else {
                        TableRow::Rule {
                            color: style.color,
                            before: if cmd == r"\toprule" {
                                0.
                            } else {
                                0.17 * style.size
                            },
                            thickness: length,
                            after: if cmd == r"\bottomrule" {
                                0.
                            } else {
                                0.28 * style.size
                            },
                        }
                    });
                    continue;
                }
            }
            let mut cell = Flow::default();
            let previous = self.structure.current.clone();
            let boundary = self.scope(&mut cell, style, "tabular", depth + 1)?;
            self.structure.current = previous;
            if !cell.blocks.is_empty() {
                return Err(Error::new(at, "table cells require inline content"));
            }
            while cell.text.last().is_some_and(|g| g.c == ' ') {
                cell.text.pop();
            }
            if boundary == Boundary::End && cell.text.is_empty() && cells.is_empty() {
                break;
            }
            cells.push(cell.text);
            if cells.len() > columns.len() {
                return Err(Error::new(at, "too many cells in table row"));
            }
            if boundary != Boundary::Cell {
                rows.push(TableRow::Cells(std::mem::take(&mut cells)));
            }
            if boundary == Boundary::End {
                break;
            }
        }
        Ok(Block::Table(columns, rows))
    }

    fn scope(
        &mut self,
        flow: &mut Flow,
        style: Style,
        end: &str,
        depth: usize,
    ) -> Result<Boundary> {
        if !self.article.xcolor {
            return self.scope_inner(flow, style, end, depth);
        }
        self.article.colors.enter_group();
        let result = self.scope_inner(flow, style, end, depth);
        self.article.colors.leave_group();
        result
    }

    fn scope_inner(
        &mut self,
        flow: &mut Flow,
        mut style: Style,
        end: &str,
        depth: usize,
    ) -> Result<Boundary> {
        if depth > 64 {
            return Err(self
                .input
                .error("groups or environments are nested too deeply"));
        }
        loop {
            let t = self.input.pop()?;
            match self.input.text(t) {
                "}" if end == "}" => return Ok(Boundary::End),
                "\\end" => {
                    let name = self.input.argument()?;
                    if name == end {
                        return Ok(Boundary::End);
                    }
                    return Err(Error::new(t.at, format!("unexpected end of {name}")));
                }
                "{" => self.nested(flow, style, "}", depth + 1)?,
                " " => flow.space(style),
                "\n\n" | "\\par" => {
                    if !flow.text.is_empty() {
                        flow.block(Block::ParagraphBreak);
                    }
                }
                "&" if end == "tabular" => return Ok(Boundary::Cell),
                "\\\\" if end == "tabular" => return Ok(Boundary::Row),
                "\\\\" => flow.flush(),
                "\\input" => self.input.input_file(t.at, false)?,
                r"\include" => {
                    flow.block(Block::PageBreak { recto: false });
                    self.input.input_file(t.at, true)?;
                }
                "~" => flow.text.push(Glyph::new('\u{a0}', style)),
                "\\hfill" => flow.text.push(Glyph::new('\t', style)),
                "\\vspace" => flow.block(Block::Gap(dimension(
                    &self.input.argument()?,
                    style.size,
                    t.at,
                )?)),
                "\\hrule" => {
                    self.input.spaces();
                    let mut height = 0.4;
                    if self.input.keyword("height") {
                        self.input.spaces();
                        let mut dim = String::new();
                        while self.input.peek().len() == 1
                            && self
                                .input
                                .peek()
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'.')
                        {
                            let token = self.input.pop()?;
                            dim.push_str(self.input.text(token));
                        }
                        height = dimension(&dim, style.size, t.at)?;
                    }
                    if height <= 0. {
                        return Err(Error::new(t.at, "rule height must be positive"));
                    }
                    flow.block(Block::Rule(height, style.color));
                }
                r"\rotatebox" if self.article.graphics => {
                    if flow.text.iter().any(|g| g.c != ' ') {
                        return Err(Error::new(t.at, "image needs a separate paragraph"));
                    }
                    let opts = self.input.options()?;
                    let mut origin = crate::graphics::Origin::BASELINE_LEFT;
                    for opt in opts.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        match opt.split_once('=') {
                            Some((key, val)) if key.trim() == "origin" => {
                                origin = crate::graphics::Origin::parse(val, t.at)?
                            }
                            _ => {
                                return Err(Error::new(
                                    t.at,
                                    format!("unsupported rotatebox option {opt}"),
                                ))
                            }
                        }
                    }
                    let angle = self.input.argument()?;
                    let mut inner = Flow::default();
                    self.group(&mut inner, style, depth)?;
                    inner.flush();
                    if inner.blocks.len() != 1 {
                        return Err(Error::new(t.at, "rotatebox requires a single PNG graphic"));
                    }
                    let Some(Block::Image(id, mut size)) = inner.blocks.pop() else {
                        return Err(Error::new(t.at, "rotatebox requires a single PNG graphic"));
                    };
                    size.rotate(&angle, origin, t.at)?;
                    flow.block(Block::Image(id, size));
                }
                r"\includegraphics" if self.article.graphics => {
                    if flow.text.iter().any(|g| g.c != ' ') {
                        return Err(Error::new(t.at, "image needs a separate paragraph"));
                    }
                    let size =
                        crate::graphics::Size::parse(&self.input.options()?, style.size, t.at)?;
                    let name = self.input.argument()?;
                    let mut path = std::path::PathBuf::from(name.trim());
                    if path.extension().is_none() {
                        path.set_extension("png");
                    }
                    if !path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
                    {
                        return Err(Error::new(t.at, "supported image format is PNG"));
                    }
                    if !path.is_absolute() && !self.input.project_has(&path, t.at)? {
                        for dir in &self.article.graphics_paths {
                            let candidate = dir.join(&path);
                            if self.input.project_has(&candidate, t.at)? {
                                path = candidate;
                                break;
                            }
                        }
                    }
                    let file = self.input.project_file(&path, t.at)?;
                    let image = self.article.images.load(&file, t.at)?;
                    flow.block(Block::Image(image, size));
                }
                r"\maketitle" if !matches!(self.article.class, Class::Letter | Class::Beamer) => {
                    self.title(flow, style, depth, t.at)?
                }
                r"\titlepage" if self.article.class == Class::Beamer => {
                    self.title(flow, style, depth, t.at)?
                }
                r"\frametitle" if end == "frame" => {
                    flow.flush();
                    self.group(
                        flow,
                        Style {
                            face: Face::Bold,
                            size: style.size * 1.4,
                            ..style
                        },
                        depth,
                    )?;
                    flow.block(Block::Gap(5.));
                }
                r"\frame" if self.article.class == Class::Beamer && end == "document" => {
                    self.input.spaces();
                    self.input.expect("{")?;
                    let mut frame = Flow::default();
                    self.nested(&mut frame, style, "}", depth + 1)?;
                    frame.flush();
                    flow.block(Block::Frame(frame.blocks));
                }
                r"\opening" if end == "letter" => {
                    flow.block(Block::Gap(style.size));
                    self.group(flow, style, depth)?;
                    flow.block(Block::Gap(style.size));
                }
                r"\closing" if end == "letter" => {
                    flow.block(Block::Gap(style.size));
                    let mut closing = Flow::default();
                    self.group(&mut closing, style, depth)?;
                    closing.block(Block::Gap(style.size * 2.));
                    self.field(r"\signature", &mut closing, style, depth, t.at)?;
                    flow.block(Block::LetterIndent(closing.blocks));
                }
                r"\chapter" if self.article.class.chapters() => {
                    self.heading(flow, style, depth, 0)?
                }
                r"\section"
                    if matches!(
                        self.article.class,
                        Class::Article | Class::Report | Class::Book
                    ) =>
                {
                    self.heading(flow, style, depth, 1)?
                }
                r"\subsection"
                    if matches!(
                        self.article.class,
                        Class::Article | Class::Report | Class::Book
                    ) =>
                {
                    self.heading(flow, style, depth, 2)?
                }
                r"\subsubsection"
                    if matches!(
                        self.article.class,
                        Class::Article | Class::Report | Class::Book
                    ) =>
                {
                    self.heading(flow, style, depth, 3)?
                }
                r"\label" => self.structure.label(self.input.argument()?, t.at)?,
                cmd @ (r"\ref" | r"\eqref") => {
                    let parentheses = cmd == r"\eqref";
                    if parentheses {
                        flow.text.push(Glyph::new('(', style));
                    }
                    self.structure
                        .reference(Target::Heading(self.input.argument()?), t.at);
                    flow.text.push(Glyph::new('\0', style));
                    if parentheses {
                        flow.text.push(Glyph::new(')', style));
                    }
                }
                r"\bibliographystyle" => {
                    self.article.bib_order = crate::bibliography::Order::parse(self.input, t.at)?
                }
                r"\bibliography" if !self.generated_bibliography => {
                    self.bib.load(self.input, t.at, style)?;
                    self.bibliography_heading(flow, style);
                    flow.block(Block::Bibliography);
                }
                r"\nocite" => {
                    for key in self.input.argument()?.split(',').map(str::trim) {
                        if key.is_empty() {
                            return Err(Error::new(t.at, "expected a citation key"));
                        }
                        self.bib.request(key, t.at);
                    }
                }
                r"\cite" => {
                    let note = self.input.optional_tokens()?;
                    let keys = self.input.argument()?;
                    flow.text.push(Glyph::new('[', style));
                    for (i, key) in keys.split(',').map(str::trim).enumerate() {
                        if key.is_empty() {
                            return Err(Error::new(t.at, "expected a citation key"));
                        }
                        if i > 0 {
                            flow.text.push(Glyph::new(',', style));
                            flow.space(style);
                        }
                        self.bib.request(key, t.at);
                        self.structure
                            .reference(Target::Citation(key.to_owned()), t.at);
                        flow.text.push(Glyph::new('\0', style));
                    }
                    if !note.is_empty() {
                        flow.text.push(Glyph::new(',', style));
                        flow.space(style);
                        self.input.push_group(&note, t.at)?;
                        self.nested(flow, style, "}", depth + 1)?;
                    }
                    flow.text.push(Glyph::new(']', style));
                }
                r"\newblock" if end == "thebibliography" => {
                    if !flow.text.last().is_some_and(|g| g.c == ' ') {
                        flow.space(style);
                    }
                }
                r"\bibitem" if end == "thebibliography" => {
                    let label = self.input.options()?;
                    if !label
                        .bytes()
                        .all(|b| (b' '..=b'~').contains(&b) && !b"\\{}$^_#&%".contains(&b))
                    {
                        return Err(Error::new(t.at, "expected a plain-text bibliography label"));
                    }
                    let key = self.input.argument()?;
                    self.bibliography_item += 1;
                    let label = if label.is_empty() {
                        self.bibliography_item.to_string()
                    } else {
                        label
                    };
                    self.structure.bibliography_item(key, label.clone(), t.at)?;
                    flow.block(Block::Item(Some(format!("[{label}]")), style.color));
                }
                cmd @ (r"\newgeometry" | r"\restoregeometry" | r"\savegeometry"
                | r"\loadgeometry")
                    if self.article.geometry_loaded =>
                {
                    if end != "document" {
                        return Err(Error::new(
                            t.at,
                            "page geometry commands require document-level content",
                        ));
                    }
                    let preamble = self.article.page;
                    let layout = match cmd {
                        r"\newgeometry" => preamble.new_layout(
                            &self.input.argument()?,
                            self.article.size,
                            self.article.two_sided,
                            t.at,
                        )?,
                        r"\restoregeometry" => preamble,
                        r"\savegeometry" => {
                            self.saved_geometry.insert(
                                self.input.argument()?,
                                self.current_geometry.unwrap_or(preamble),
                            );
                            continue;
                        }
                        _ => {
                            let name = self.input.argument()?;
                            *self.saved_geometry.get(&name).ok_or_else(|| {
                                Error::new(t.at, format!("unknown saved geometry {name}"))
                            })?
                        }
                    };
                    self.current_geometry = Some(layout);
                    flow.block(Block::Geometry(layout));
                }
                r"\newpage" | r"\clearpage" => flow.block(Block::PageBreak { recto: false }),
                r"\textbf" | r"\textit" | r"\emph" | r"\texttt" => {
                    let face = match self.input.text(t) {
                        "\\textbf" => style.face.bold(),
                        "\\textit" => style.face.italic(),
                        r"\emph" => match style.face {
                            Face::Italic => Face::Roman,
                            Face::BoldItalic => Face::Bold,
                            face => face.italic(),
                        },
                        _ => Face::Mono,
                    };
                    self.group(flow, Style { face, ..style }, depth)?;
                }
                "\\Large" | "\\LARGE" | "\\small" | "\\normalsize" => {
                    style.size = self.article.font_size(self.input.text(t));
                    self.input.eat(" ");
                }
                "\\itshape" | "\\em" => {
                    style.face = if self.input.text(t) == r"\em"
                        && matches!(style.face, Face::Italic | Face::BoldItalic)
                    {
                        if style.face == Face::BoldItalic {
                            Face::Bold
                        } else {
                            Face::Roman
                        }
                    } else {
                        style.face.italic()
                    };
                    self.input.eat(" ");
                }
                "\\bfseries" => {
                    style.face = style.face.bold();
                    self.input.eat(" ");
                }
                "\\LaTeX" => {
                    self.input.expect("{")?;
                    self.input.expect("}")?;
                    flow.text
                        .extend("LaTeX".chars().map(|c| Glyph::new(c, style)));
                }
                cmd @ (r"\definecolor" | r"\colorlet") if self.article.xcolor => self
                    .article
                    .define_color(cmd == r"\colorlet", self.input, t.at)?,
                cmd @ (r"\color" | r"\textcolor") if self.article.xcolor => {
                    let scoped = cmd == r"\textcolor";
                    let color = Some(self.read_color(t.at)?);
                    if scoped {
                        self.group(flow, Style { color, ..style }, depth)?;
                    } else {
                        style.color = color;
                        self.input.eat(" ");
                    }
                }
                cmd @ (r"\url" | r"\nolinkurl") if self.article.url => {
                    let active = self.article.hyperref && cmd == r"\url";
                    let address = self.input.argument()?;
                    if address.is_empty()
                        || !address.bytes().all(|b| b.is_ascii_graphic() && b != b'\\')
                    {
                        return Err(Error::new(
                            t.at,
                            "expected a printable ASCII URL without spaces",
                        ));
                    }
                    let label = Style {
                        face: Face::Mono,
                        ..style
                    };
                    let label = if active {
                        self.link_style(address.clone(), label, t.at)?
                    } else {
                        label
                    };
                    flow.text
                        .extend(address.chars().map(|c| Glyph::url(c, label)));
                }
                "\\href" => {
                    let uri = self.input.link_target()?;
                    let link_style = self.link_style(uri, style, t.at)?;
                    self.group(flow, link_style, depth)?;
                }
                "\\faGlobe" | "\\faEnvelope" | "\\faPhone" | "\\faLinkedinIn" => {
                    let c = match self.input.text(t) {
                        "\\faGlobe" => '🌐',
                        "\\faEnvelope" => '✉',
                        "\\faPhone" => '☎',
                        _ => 'ⓘ',
                    };
                    flow.text.push(Glyph::new(c, style));
                }
                "\\[" => flow.block(Block::Display(self.math(
                    "\\]",
                    Style {
                        size: style.size * 1.25,
                        ..style
                    },
                    depth + 1,
                )?)),
                r"\(" => flow.text.extend(self.math(r"\)", style, depth + 1)?),
                "$" => flow.text.extend(self.math("$", style, depth + 1)?),
                "\\begin" => {
                    let env = self.input.argument()?;
                    let mut inner = Flow::default();
                    match env.as_str() {
                        "align" | "align*" | "equation" | "equation*" => {
                            flow.block(Block::Equations(self.equations(&env, style, depth + 1)?))
                        }
                        "frame" if self.article.class == Class::Beamer && end == "document" => {
                            self.input.spaces();
                            if matches!(self.input.peek(), "[" | "<") {
                                return Err(Error::new(
                                    t.at,
                                    "frame options and overlays are unsupported",
                                ));
                            }
                            if self.input.peek() == "{" {
                                self.group(
                                    &mut inner,
                                    Style {
                                        face: Face::Bold,
                                        size: style.size * 1.4,
                                        ..style
                                    },
                                    depth,
                                )?;
                                inner.block(Block::Gap(5.));
                            }
                            self.nested(&mut inner, style, "frame", depth + 1)?;
                            inner.flush();
                            flow.block(Block::Frame(inner.blocks));
                        }
                        "letter" if self.article.class == Class::Letter && end == "document" => {
                            flow.block(Block::PageBreak { recto: false });
                            let mut sender = Flow::default();
                            self.field(r"\address", &mut sender, style, depth, t.at)?;
                            self.field(r"\date", &mut sender, style, depth, t.at)?;
                            flow.block(Block::LetterIndent(sender.blocks));
                            flow.block(Block::Gap(style.size));
                            self.group(flow, style, depth)?;
                            flow.flush();
                            self.nested(flow, style, "letter", depth + 1)?;
                            flow.block(Block::PageBreak { recto: false });
                        }
                        "tabular" => flow.block(self.table(style, depth, t.at)?),
                        "center" => {
                            self.nested(&mut inner, style, "center", depth + 1)?;
                            inner.flush();
                            flow.block(Block::Center(inner.blocks));
                        }
                        "thebibliography" => {
                            self.input.group()?; // Widest label in the standard environment.
                            self.bibliography_item = 0;
                            self.bibliography_heading(flow, style);
                            self.nested(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            flow.block(Block::List(inner.blocks));
                        }
                        "itemize" | "enumerate" => {
                            if env == "enumerate" {
                                if self.enumerations.len() == 4 {
                                    return Err(Error::new(t.at, "enumerate exceeds four levels"));
                                }
                                self.enumerations.push(0);
                            }
                            self.nested(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            if env == "enumerate" {
                                self.enumerations.pop();
                            }
                            flow.block(Block::List(inner.blocks));
                        }
                        "minipage" => {
                            let align = self.input.options()?;
                            if align != "t" && !align.is_empty() {
                                return Err(Error::new(t.at, "expected top-aligned minipage"));
                            }
                            let w = self.input.argument()?;
                            let fraction = w
                                .trim()
                                .strip_suffix("\\textwidth")
                                .and_then(|v| {
                                    if v.trim().is_empty() {
                                        Some(1.)
                                    } else {
                                        v.trim().parse::<f64>().ok()
                                    }
                                })
                                .filter(|v| v.is_finite() && *v > 0. && *v <= 1.)
                                .ok_or_else(|| {
                                    Error::new(t.at, "expected a fraction of \\textwidth")
                                })?;
                            self.nested(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            flow.block(Block::Mini(fraction, inner.blocks));
                        }
                        _ => {
                            return Err(Error::new(t.at, format!("unsupported environment {env}")))
                        }
                    }
                }
                "\\item" if matches!(end, "itemize" | "enumerate") => {
                    if self.input.peek() == "["
                        || (self.article.class == Class::Beamer && self.input.peek() == "<")
                    {
                        return Err(Error::new(
                            t.at,
                            "custom item labels and overlays are unsupported",
                        ));
                    }
                    let label = if end == "enumerate" {
                        *self.enumerations.last_mut().expect("enumerate counter") += 1;
                        let (marker, reference) =
                            crate::structure::item_number(&self.enumerations, t.at)?;
                        self.structure.current = Some(reference);
                        Some(marker)
                    } else {
                        None
                    };
                    flow.block(Block::Item(label, style.color));
                }
                s if self.macros.contains_key(s) => self.macros[s].expand(self.input, t.at)?,
                "\\%" | "\\$" | "\\#" | "\\&" | "\\_" | "\\{" | "\\}" => flow
                    .text
                    .push(Glyph::new(self.input.text(t).as_bytes()[1] as char, style)),
                s if s.starts_with('\\') => {
                    return Err(Error::new(t.at, format!("unsupported command {s}")))
                }
                s => {
                    let c = s.chars().next().unwrap();
                    if (c.is_ascii_graphic() && !"}$#&_^~".contains(c)) || c == '’' {
                        flow.text.push(Glyph::new(c, style));
                    } else {
                        return Err(Error::new(
                            t.at,
                            format!("unsupported text character {c:?}"),
                        ));
                    }
                }
            }
        }
    }
}

pub fn parse(input: &mut Input) -> Result<Article> {
    let mut p = Parser {
        input,
        article: Article::default(),
        structure: Default::default(),
        enumerations: Vec::new(),
        bibliography_item: 0,
        current_geometry: None,
        saved_geometry: HashMap::new(),
        generated_bibliography: false,
        bib: Default::default(),
        macros: HashMap::new(),
    };
    p.article.preamble(p.input, &mut p.macros)?;
    let style = Style {
        latin_modern: p.article.latin_modern,
        face: Face::Roman,
        size: p.article.font_size("\\normalsize"),
        color: None,
        link: None,
    };
    let mut flow = Flow::default();
    p.scope(&mut flow, style, "document", 0)?;
    p.input.spaces();
    if !p.input.peek().is_empty() {
        return Err(p.input.error("unexpected input after document"));
    }
    flow.flush();
    let bib = std::mem::take(&mut p.bib);
    let order = std::mem::take(&mut p.article.bib_order);
    let entries = match bib.finish(p.input, order, &mut p.structure)? {
        None => None,
        Some(crate::bibliography::Formatted::Native(blocks)) => Some(blocks),
        Some(crate::bibliography::Formatted::Generated {
            source,
            path,
            style,
        }) => {
            p.input.generated_bibliography(&path, &source);
            p.input.spaces();
            let at = p.input.position();
            p.input.expect(r"\begin")?;
            if p.input.argument()? != "thebibliography" {
                return Err(Error::new(
                    at,
                    "style output must begin with thebibliography",
                ));
            }
            p.input.group()?;
            let mut document = std::mem::take(&mut p.structure);
            let mut items = Flow::default();
            p.generated_bibliography = true;
            p.bibliography_item = 0;
            p.nested(&mut items, style, "thebibliography", 0)?;
            p.input.spaces();
            if !p.input.peek().is_empty() {
                return Err(p
                    .input
                    .error("unexpected content after generated bibliography"));
            }
            items.flush();
            // Resolve references inside the generated list independently of the main document.
            let generated = std::mem::take(&mut p.structure);
            let citations = generated.citation_labels();
            generated.resolve(&mut items.blocks, None)?;
            for (key, label) in citations {
                document.bibliography_item(key, label, at)?;
            }
            p.structure = document;
            Some(items.blocks)
        }
    };
    p.structure.resolve(&mut flow.blocks, entries)?;
    p.article.blocks = flow.blocks;
    Ok(p.article)
}
