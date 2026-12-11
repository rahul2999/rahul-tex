mod listings;
mod math;
use crate::article::{dimension, Article, Class, Macro};
use crate::input::{Error, Input, Result};
use crate::layout::{Block, Face, Glyph, Style};
use crate::structure::Target;
use std::collections::HashMap;

#[derive(Default)]
struct Flow {
    centered: bool,
    blocks: Vec<Block>,
    text: Vec<Glyph>,
}

impl Flow {
    fn flush(&mut self) {
        self.finish_line(None);
    }
    fn finish_line(&mut self, size: Option<f64>) {
        // End a paragraph by discarding its final glue node. Separate groups can
        // contribute distinct spaces, including after the last word on a filled line.
        if self.text.last().is_some_and(|g| g.c == ' ') {
            self.text.pop();
        }
        if !self.text.is_empty() {
            self.blocks
                .push(Block::Text(std::mem::take(&mut self.text), size));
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
    downloads: &'a mut crate::package_downloads::Downloads,
    article: Article,
    structure: crate::structure::Structure,
    enumerations: Vec<i64>,
    bibliography_item: usize,
    current_geometry: Option<crate::article::Geometry>,
    saved_geometry: HashMap<String, crate::article::Geometry>,
    footnote_number: usize,
    float: Option<crate::layout::contents::Kind>,
    generated_bibliography: bool,
    bib: crate::bibliography::Bibliography,
    macros: HashMap<String, Macro>,
    local_definitions: Vec<(String, Option<Macro>)>,
    environments: Vec<String>,
}

impl Parser<'_> {
    fn page_anchor(&mut self, key: &str) -> Option<usize> {
        if !self.article.page_refs.previous.contains_key(key) {
            return None;
        }
        let id = self.article.directory.len();
        self.article.directory.push(crate::layout::contents::Entry {
            icon_faces: Vec::new(),
            kind: crate::layout::contents::Kind::Label,
            physical: 0,
            link: None,
            link_page: false,
            number: String::new(),
            title: String::new(),
            level: 0,
            page: String::new(),
        });
        self.article.page_refs.anchors.insert(key.to_owned(), id);
        Some(id)
    }

    fn row_space(&mut self, style: Style, at: usize) -> Result<f64> {
        let option = self.input.options()?;
        if option.is_empty() {
            Ok(0.)
        } else {
            dimension(&option, style.em(), at)
        }
    }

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
        let lengths = (self.article.table_stretch, self.article.table_extra);
        let result = self.scope(flow, style, end, depth);
        (self.article.table_stretch, self.article.table_extra) = lengths;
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
        if self.article.title_page {
            let mut fields = Flow::default();
            for (name, size, gap) in [
                (r"\title", r"\LARGE", 0.),
                (r"\subtitle", r"\Large", 1.),
                (r"\author", r"\large", 3.),
                (r"\institute", r"\large", 1.),
                (r"\date", r"\large", 1.5),
            ] {
                if self.article.fields.contains_key(name) {
                    if gap > 0. {
                        fields.block(Block::Gap(gap * style.em() + self.article.paragraph_gap()));
                    }
                    let face = Style {
                        size: self.article.font_size(size),
                        ..style
                    };
                    self.field(name, &mut fields, face, depth, at)?;
                }
            }
            flow.block(Block::TitlePage(vec![Block::Center(fields.blocks)]));
            return Ok(());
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
                if name == r"\author" && self.article.class == Class::Conference {
                    let mut authors = Flow::default();
                    self.field(name, &mut authors, face, depth, at)?;
                    let mut groups = vec![Vec::new()];
                    for block in authors.blocks {
                        if matches!(block, Block::AuthorBreak) {
                            groups.push(Vec::new());
                        } else {
                            groups.last_mut().unwrap().push(block);
                        }
                    }
                    let mut groups = groups.into_iter();
                    while let Some(left) = groups.next() {
                        if let Some(right) = groups.next() {
                            title.block(Block::Mini(0.49, vec![Block::Center(left)]));
                            title.block(Block::Text(vec![Glyph::new('\t', face)], None));
                            title.block(Block::Mini(0.49, vec![Block::Center(right)]));
                        } else {
                            title.block(Block::Center(left));
                        }
                        title.block(Block::Gap(3.));
                    }
                } else {
                    self.field(name, &mut title, face, depth, at)?;
                }
                title.block(Block::Gap(4.));
            }
        }
        if self.article.class == Class::Conference {
            flow.block(Block::WideTitle(vec![Block::Center(title.blocks)]));
        } else {
            flow.block(Block::Center(title.blocks));
        }
        Ok(())
    }

    fn entry(
        &mut self,
        flow: &mut Flow,
        kind: crate::layout::contents::Kind,
        level: usize,
        number: String,
        title: String,
    ) {
        let id = self.article.directory.len();
        let link = if self.article.hyperref && kind != crate::layout::contents::Kind::Bookmark {
            let link = self.article.links.len();
            self.article.links.push(String::new());
            self.article.internal_links.insert(link, id);
            Some(link)
        } else {
            None
        };
        self.article.directory.push(crate::layout::contents::Entry {
            icon_faces: Vec::new(),
            kind,
            number,
            level,
            title,
            page: "1".into(),
            physical: 0,
            link,
            link_page: self.article.linktocpage,
        });
        let text = std::mem::take(&mut flow.text);
        flow.blocks.push(Block::Entry(id, text));
    }
    fn caption(&mut self, flow: &mut Flow, style: Style, depth: usize, at: usize) -> Result<()> {
        use crate::layout::contents::Kind;
        let kind = self
            .float
            .ok_or_else(|| Error::new(at, "caption requires a figure or table"))?;
        let figure = kind == Kind::Figures;
        let number = self
            .structure
            .caption(figure, self.article.class.chapters());
        let short = self.input.options()?;
        let style = if self.article.small_captions {
            Style {
                size: self.article.font_size(r"\small"),
                ..style
            }
        } else {
            style
        };
        let label_style = if self.article.bold_caption_label {
            Style {
                face: style.face.bold(),
                ..style
            }
        } else {
            style
        };
        flow.block(Block::Gap(10. * 72. / 72.27));
        let caption = if figure { "Figure" } else { "Table" };
        let label = format!("{caption} {number}: ");
        flow.text
            .extend(label.chars().map(|c| Glyph::new(c, label_style)));
        self.group(flow, style, depth)?;
        self.entry(flow, kind, 1, number, short);
        Ok(())
    }
    fn start_heading(&self, flow: &mut Flow, style: Style, level: usize) -> Style {
        if level == 0 {
            flow.block(Block::ClearPage {
                recto: self.article.recto_chapters,
            });
            flow.block(Block::ChapterStart);
        } else {
            let ex = 0.43 * self.article.font_size(r"\normalsize");
            flow.block(Block::HeadingSkip(if level == 1 { 3.5 } else { 3.25 } * ex));
        }
        Style {
            face: Face::Bold,
            size: self
                .article
                .font_size([r"\Huge", r"\Large", r"\large", r"\normalsize"][level]),
            ..style
        }
    }
    fn end_heading(&self, flow: &mut Flow, level: usize) {
        let ex = 0.43 * self.article.font_size(r"\normalsize");
        let after = match level {
            0 => 40. * 72. / 72.27 + self.article.paragraph_gap(),
            1 => 2.3 * ex,
            _ => 1.5 * ex,
        };
        flow.block(Block::HeadingEnd(after));
    }
    fn named_heading(&self, flow: &mut Flow, style: Style, text: &str) {
        let level = usize::from(!self.article.class.chapters());
        let face = self.start_heading(flow, style, level);
        flow.block(Block::Text(
            text.chars().map(|c| Glyph::new(c, face)).collect(),
            Some(face.size),
        ));
        self.end_heading(flow, level);
    }
    fn heading(&mut self, flow: &mut Flow, style: Style, depth: usize, level: usize) -> Result<()> {
        let starred = self.input.eat("*");
        let numbered = !starred && (level < 3 || !self.article.class.chapters());
        let short = if starred {
            String::new()
        } else {
            self.input.options()?
        };
        let mut number = String::new();
        let heading = self.start_heading(flow, style, level);
        if numbered {
            number = self.structure.step(level, self.article.class.chapters());
            if level == 0 {
                let chapter_style = Style {
                    size: self.article.font_size(r"\huge"),
                    ..heading
                };
                let kind = if self.structure.appendix {
                    "Appendix"
                } else {
                    "Chapter"
                };
                flow.text.extend(
                    format!("{kind} {number}")
                        .chars()
                        .map(|c| Glyph::new(c, chapter_style)),
                );
                flow.block(Block::Gap(20. * 72. / 72.27 + self.article.paragraph_gap()));
            } else {
                flow.text
                    .extend(number.chars().map(|c| Glyph::new(c, heading)));
                flow.space(heading);
                if self.article.class.chapters() {
                    // Section numbers are separated from their titles by a quad.
                    let space = Glyph::new(' ', heading);
                    flow.text
                        .push(Glyph::kern(heading.em() - space.width(), heading));
                }
            }
        }
        self.group(flow, heading, depth)?;
        if numbered {
            self.entry(
                flow,
                crate::layout::contents::Kind::Contents,
                level,
                number,
                short,
            );
        }
        self.end_heading(flow, level);
        Ok(())
    }
    fn bibliography_heading(&mut self, flow: &mut Flow, style: Style) {
        self.named_heading(
            flow,
            style,
            if self.article.class.chapters() {
                "Bibliography"
            } else {
                "References"
            },
        );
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

    fn rotate_box(&mut self, flow: &mut Flow, style: Style, depth: usize, at: usize) -> Result<()> {
        let start = self.structure.reference_count();
        let opts = self.input.options()?;
        let mut origin = crate::graphics::Origin::BASELINE_LEFT;
        for opt in opts.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match opt.split_once('=') {
                Some((key, val)) if key.trim() == "origin" => {
                    origin = crate::graphics::Origin::parse(val, at)?
                }
                _ => {
                    return Err(Error::new(
                        at,
                        format!("unsupported rotatebox option {opt}"),
                    ))
                }
            }
        }
        let angle = self.input.argument()?;
        let mut inner = Flow::default();
        self.group(&mut inner, style, depth)?;
        inner.flush();
        if let [Block::Image(id, size)] = inner.blocks.as_mut_slice() {
            if flow.text.iter().any(|g| g.c != ' ') {
                return Err(Error::new(at, "image needs a separate paragraph"));
            }
            size.rotate(&angle, origin, at)?;
            flow.block(Block::Image(*id, std::mem::take(size)));
        } else {
            if inner
                .blocks
                .iter()
                .any(|b| !matches!(b, Block::Text(..) | Block::Table(..)))
            {
                return Err(Error::new(
                    at,
                    "rotatebox requires inline text, a tabular or a graphic",
                ));
            }
            let degrees = crate::graphics::rotation_angle(&angle, at)?;
            let glyph = if self.structure.reference_count() == start {
                let body =
                    crate::layout::rotated_box(&inner.blocks, &self.article, degrees, origin)
                        .map_err(|msg| Error::new(at, msg))?;
                Glyph::formula(body, style)
            } else {
                self.structure
                    .defer_rotation(start, inner.blocks, degrees, origin, at);
                Glyph::new('\0', style)
            };
            flow.text.push(glyph);
        }
        Ok(())
    }

    fn table(&mut self, style: Style, depth: usize, at: usize, env: &str) -> Result<Block> {
        use crate::layout::table::{Cell, Columns, Section};
        use crate::layout::TableRow;
        let requested = if env == "tabularx" {
            Some(crate::graphics::Extent::parse(
                &self.input.argument()?,
                style.size,
                at,
            )?)
        } else {
            None
        };
        let mut columns = Columns::parse(&self.input.argument()?, style.size, at)?;
        columns.long = env == "longtable";
        columns.target = requested;
        columns.extra = self.article.table_extra;
        if requested.is_none() && columns.flexible() {
            return Err(Error::new(at, "X columns require tabularx"));
        }
        columns.stretch = self.article.table_stretch;
        let mut rows = Vec::new();
        let mut cells = Vec::new();
        loop {
            self.input.spaces();
            if cells.is_empty() {
                let cmd = self.input.peek();
                if env == "longtable" {
                    if let Some(section) = Section::from_command(cmd) {
                        self.input.pop()?;
                        rows.push(TableRow::Section(section));
                        continue;
                    }
                    if cmd == r"\caption" {
                        self.input.pop()?;
                        let outer = self.float.replace(crate::layout::contents::Kind::Tables);
                        let mut caption = Flow::default();
                        self.caption(&mut caption, style, depth, at)?;
                        self.float = outer;
                        if let Some(Block::Entry(id, text)) = caption.blocks.pop() {
                            rows.push(TableRow::Caption(id, text));
                        }
                        self.input.spaces();
                        while self.input.eat(r"\label") {
                            let key = self.input.argument()?;
                            if let Some(TableRow::Caption(id, _)) = rows.last() {
                                self.article.page_refs.anchors.insert(key.clone(), *id);
                            }
                            self.structure.label(key, at)?;
                            self.input.spaces();
                        }
                        if self.input.eat(r"\\") {
                            let extra = self.row_space(style, at)?;
                            if extra != 0. {
                                rows.push(TableRow::Gap(extra));
                            }
                        }
                        continue;
                    }
                }
                if cmd == r"\cline" {
                    self.input.pop()?;
                    let mut rule = self.partial_rule(columns.widths.len(), style.size, at)?;
                    rule.thickness = 0.4;
                    rows.push(TableRow::PartialRules(vec![rule], style.color, 0.));
                    continue;
                }
                if self.article.booktabs && cmd == r"\cmidrule" {
                    let mut rules = Vec::new();
                    while self.input.peek() == r"\cmidrule" {
                        let start = self.input.pop()?;
                        rules.push(self.partial_rule(
                            columns.widths.len(),
                            style.size,
                            start.at,
                        )?);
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
            let mut row_span = 1;
            let mut cell_width = None;
            if self.article.multirow && self.input.eat(r"\multirow") {
                row_span = self
                    .input
                    .argument()?
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=4096).contains(n))
                    .ok_or_else(|| Error::new(at, "invalid multirow span"))?;
                let width = self.input.argument()?;
                if !matches!(width.trim(), "*" | "=" | "0") {
                    cell_width = Some(crate::graphics::Extent::parse(&width, style.size, at)?);
                }
                self.group(&mut cell, style, depth)?;
            }
            let (span, format) = if self.input.eat(r"\multicolumn") {
                let span = self
                    .input
                    .argument()?
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0 && *n <= columns.widths.len())
                    .ok_or_else(|| Error::new(at, "invalid multicolumn span"))?;
                let options = self.input.argument()?;
                let code = match options.trim_matches('|') {
                    "l" => 'l',
                    "r" => 'r',
                    "c" => 'c',
                    _ => return Err(Error::new(at, "expected l, c or r for multicolumn")),
                };
                self.group(&mut cell, style, depth)?;
                (
                    span,
                    Some(crate::layout::table::SpanFormat {
                        align: code,
                        left_rule: options.starts_with('|'),
                        right_rule: options.ends_with('|'),
                    }),
                )
            } else {
                (1, None)
            };
            let boundary = self.scope(&mut cell, style, env, depth + 1)?;
            self.structure.current = previous;
            let column = cells.iter().map(|c: &Cell| c.span).sum::<usize>();
            if !cell.blocks.is_empty() && !columns.paragraph(column) && cell_width.is_none() {
                return Err(Error::new(at, "block content requires a paragraph column"));
            }
            while cell.text.last().is_some_and(|g| g.c == ' ') {
                cell.text.pop();
            }
            if boundary == Boundary::End
                && cell.text.is_empty()
                && cell.blocks.is_empty()
                && cells.is_empty()
            {
                break;
            }
            cells.push(Cell {
                blocks: cell.blocks,
                text: cell.text,
                span,
                format,
                row_span,
                cell_width,
            });
            if cells.iter().map(|c| c.span).sum::<usize>() > columns.widths.len() {
                return Err(Error::new(at, "too many cells in table row"));
            }
            if boundary != Boundary::Cell {
                let extra = if boundary == Boundary::Row {
                    self.row_space(style, at)?
                } else {
                    0.
                };
                rows.push(TableRow::Cells(std::mem::take(&mut cells), extra.max(0.)));
                if extra < 0. {
                    rows.push(TableRow::Gap(extra));
                }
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
        let marker = self.local_definitions.len();
        if self.article.xcolor {
            self.article.colors.enter_group();
        }
        let result = self.scope_inner(flow, style, end, depth);
        if self.article.xcolor {
            self.article.colors.leave_group();
        }
        for (name, previous) in self.local_definitions.drain(marker..).rev() {
            if let Some(previous) = previous {
                self.macros.insert(name, previous);
            } else {
                self.macros.remove(&name);
            }
        }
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
                r"\relax" => (),
                r"\def" => {
                    let (name, definition) = Macro::definition(self.input, t.at)?;
                    let prior = self.macros.insert(name.clone(), definition);
                    self.local_definitions.push((name, prior));
                }
                r"\ifnum" => self.input.numeric_conditional(&self.macros, t.at)?,
                "\0environment" if end == "\0environment" => return Ok(Boundary::End),
                "}" if end == "}" => return Ok(Boundary::End),
                "\\end" => {
                    let name = self.input.argument()?;
                    if self.environments.last() == Some(&name) {
                        self.environments.pop();
                        self.input
                            .close_environment(&self.article.environments[&name].1, t.at)?;
                        continue;
                    }
                    if name == end {
                        return Ok(Boundary::End);
                    }
                    return Err(Error::new(t.at, format!("unexpected end of {name}")));
                }
                "{" => self.nested(flow, style, "}", depth + 1)?,
                " " => {
                    if flow.text.last().is_some_and(|g| g.c != '\t') {
                        let space = match self.article.fonts.get_mut().space_width(style) {
                            Some(width) => Glyph::font_space(width, style),
                            None => Glyph::space_after(&flow.text, style),
                        };
                        flow.text.push(space);
                    }
                }
                r"\ " => flow.space(style),
                "\n\n" | "\\par" => {
                    if !flow.text.is_empty() {
                        flow.finish_line(Some(style.size));
                        flow.blocks.push(Block::ParagraphBreak);
                    }
                }
                "&" if matches!(end, "tabular" | "longtable" | "tabularx") => {
                    return Ok(Boundary::Cell)
                }
                "\\\\" if matches!(end, "tabular" | "longtable" | "tabularx") => {
                    return Ok(Boundary::Row)
                }
                "\\\\" => {
                    let extra = self.row_space(style, t.at)?;
                    flow.finish_line(Some(style.size));
                    if extra != 0. {
                        flow.block(Block::Gap(extra));
                    }
                }
                "\\input" => self.input.input_file(t.at, false, &self.downloads.styles)?,
                r"\include" => {
                    flow.block(Block::PageBreak { recto: false });
                    self.input.input_file(t.at, true, &self.downloads.styles)?;
                }
                "~" => flow.text.push(Glyph::new('\u{a0}', style)),
                "\\hfill" => flow.text.push(Glyph::new('\t', style)),
                cmd @ (r"\vspace" | r"\smallskip" | r"\medskip" | r"\bigskip") => {
                    let mut starred = false;
                    let pt = 72. / 72.27;
                    let amount = match cmd {
                        r"\smallskip" => 3. * pt,
                        r"\medskip" => 6. * pt,
                        r"\bigskip" => 12. * pt,
                        _ => {
                            starred = self.input.eat("*");
                            dimension(&self.input.argument()?, style.em(), t.at)?
                        }
                    };
                    let space = crate::layout::VerticalSpace { amount, starred };
                    if let Some(glyph) = flow.text.iter_mut().rfind(|g| g.c != ' ') {
                        glyph.adjust_after_line(space);
                    } else {
                        flow.block(Block::ExplicitSpace(space));
                    }
                }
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
                r"\hline" if self.float == Some(crate::layout::contents::Kind::Tables) => {
                    flow.block(Block::Rule(0.4, style.color))
                }
                r"\efbox" if self.article.efbox => {
                    let mut inner = Flow::default();
                    self.group(&mut inner, style, depth)?;
                    inner.flush();
                    if let [Block::Image(_, size)] = inner.blocks.as_mut_slice() {
                        size.framed = true;
                        flow.flush();
                        flow.blocks.extend(inner.blocks);
                    } else {
                        return Err(Error::new(t.at, "efbox requires one graphic"));
                    }
                }
                r"\rotatebox" if self.article.graphics => {
                    self.rotate_box(flow, style, depth, t.at)?
                }
                r"\includegraphics" if self.article.graphics => {
                    if flow.text.iter().any(|g| g.c != ' ') {
                        return Err(Error::new(t.at, "image needs a separate paragraph"));
                    }
                    let size =
                        crate::graphics::Size::parse(&self.input.options()?, style.size, t.at)?;
                    let name = self.input.argument()?;
                    let file =
                        self.input
                            .graphic_file(&name, &self.article.graphics_paths, t.at)?;
                    self.input.track_file(file.clone());
                    let image = self.article.images.load(&file, size.page, t.at)?;
                    flow.block(Block::Image(image, size));
                }
                cmd @ (r"\title" | r"\author" | r"\date") => {
                    let name = cmd.to_owned();
                    self.article.fields.insert(name, self.input.group()?);
                }
                r"\maketitle" if !matches!(self.article.class, Class::Letter | Class::Beamer) => {
                    self.title(flow, style, depth, t.at)?
                }
                r"\titlepage" if self.article.class == Class::Beamer => {
                    self.title(flow, style, depth, t.at)?
                }
                r"\IEEEauthorblockN" | r"\IEEEauthorblockA"
                    if self.article.class == Class::Conference =>
                {
                    flow.flush();
                    self.group(flow, style, depth)?;
                    flow.flush();
                }
                r"\and" if self.article.class == Class::Conference => {
                    flow.block(Block::AuthorBreak)
                }
                r"\textsuperscript" => {
                    let start = self.structure.reference_count();
                    let mut inner = Flow::default();
                    self.group(
                        &mut inner,
                        Style {
                            size: style.size * 0.7,
                            ..style
                        },
                        depth,
                    )?;
                    if self.structure.reference_count() != start {
                        return Err(Error::new(
                            t.at,
                            "references inside text superscripts are unsupported",
                        ));
                    }
                    if !inner.blocks.is_empty() {
                        return Err(Error::new(t.at, "expected inline superscript"));
                    }
                    let mut b = crate::layout::math::MathBox::default();
                    b.place(
                        crate::layout::math::MathBox::from_glyphs(&inner.text),
                        0.,
                        -style.size * 0.45,
                    );
                    flow.text.push(Glyph::formula(b, style));
                }
                r"\centerline" => {
                    let mut inner = Flow::default();
                    self.group(&mut inner, style, depth)?;
                    inner.flush();
                    flow.block(Block::Center(inner.blocks));
                }
                r"\tikz" if self.article.tikz => self.circle(flow, style, t.at)?,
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
                        Class::Article | Class::Report | Class::Book | Class::Conference
                    ) =>
                {
                    self.heading(flow, style, depth, 1)?
                }
                r"\subsection"
                    if matches!(
                        self.article.class,
                        Class::Article | Class::Report | Class::Book | Class::Conference
                    ) =>
                {
                    self.heading(flow, style, depth, 2)?
                }
                r"\subsubsection"
                    if matches!(
                        self.article.class,
                        Class::Article | Class::Report | Class::Book | Class::Conference
                    ) =>
                {
                    self.heading(flow, style, depth, 3)?
                }
                r"\label" => {
                    let key = self.input.argument()?;
                    self.structure.label(key.clone(), t.at)?;
                    if let Some(id) = self.page_anchor(&key) {
                        if flow.text.is_empty() {
                            flow.blocks.push(Block::Entry(id, Vec::new()));
                        } else {
                            flow.text.push(Glyph::formula(
                                crate::layout::math::MathBox::anchor(id),
                                style,
                            ));
                        }
                    }
                }
                r"\pageref" => {
                    let key = self.input.argument()?;
                    let refs = &mut self.article.page_refs;
                    let page = refs
                        .previous
                        .get(&key)
                        .filter(|v| !v.is_empty())
                        .map_or("1", String::as_str);
                    flow.text.extend(page.chars().map(|c| Glyph::new(c, style)));
                    refs.uses.insert(key, t.at);
                }
                r"\pdfinfo" => self.article.pdf_info(self.input, t.at)?,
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
                r"\cite" | r"\citep" | r"\nocite" | r"\bibliography" | r"\printbibliography"
                    if self.article.biblatex =>
                {
                    return Err(Error::new(
                        t.at,
                        "BibLaTeX citations and bibliography generation are unsupported",
                    ));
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
                cmd @ (r"\cite" | r"\citep") if cmd == r"\cite" || self.article.natbib => {
                    let parentheses = cmd == r"\citep";
                    let note = self.input.optional_tokens()?;
                    let keys = self.input.argument()?;
                    flow.text
                        .push(Glyph::new(if parentheses { '(' } else { '[' }, style));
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
                    flow.text
                        .push(Glyph::new(if parentheses { ')' } else { ']' }, style));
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
                r"\setlength" => {
                    let name = self.input.command_name()?;
                    self.article
                        .set_length(&name, &self.input.argument()?, style.em(), t.at)?;
                }
                r"\renewcommand" => {
                    let name = self.input.command_name()?;
                    if !self.article.renew_layout_command(&name, self.input, t.at)? {
                        return Err(Error::new(
                            t.at,
                            "unsupported command redefinition in document",
                        ));
                    }
                }
                r"\appendix" => self.structure.appendix(),
                r"\pagenumbering" if end == "document" => {
                    use crate::layout::contents::Numbering;
                    let number = match self.input.argument()?.as_str() {
                        "roman" => Numbering::Roman,
                        "Roman" => Numbering::UpperRoman,
                        "arabic" => Numbering::Arabic,
                        _ => return Err(Error::new(t.at, "unsupported page numbering")),
                    };
                    flow.block(Block::Numbering(number));
                }
                r"\tableofcontents" | r"\listoffigures" | r"\listoftables" if end == "document" => {
                    use crate::layout::contents::Kind;
                    let kind = match self.input.text(t) {
                        r"\tableofcontents" => Kind::Contents,
                        r"\listoffigures" => Kind::Figures,
                        _ => Kind::Tables,
                    };
                    let name = if kind == Kind::Contents {
                        &self.article.contents_name
                    } else {
                        kind.title()
                    };
                    self.named_heading(flow, style, name);
                    flow.block(Block::Directory(kind, style));
                }
                r"\addcontentsline" if end == "document" => {
                    use crate::layout::contents::Kind;
                    let kind = match self.input.argument()?.as_str() {
                        "toc" => Kind::Contents,
                        "lof" => Kind::Figures,
                        "lot" => Kind::Tables,
                        _ => return Err(Error::new(t.at, "unsupported contents list")),
                    };
                    let level = match self.input.argument()?.as_str() {
                        "chapter" | "part" => 0,
                        "subsection" => 2,
                        "subsubsection" => 3,
                        _ => 1,
                    };
                    let mut item = Flow::default();
                    self.group(&mut item, style, depth)?;
                    if !item.blocks.is_empty() || item.text.iter().any(|g| g.c == '\0') {
                        return Err(Error::new(t.at, "expected inline contents entry"));
                    }
                    flow.flush();
                    self.entry(
                        flow,
                        kind,
                        level,
                        String::new(),
                        item.text.iter().map(|g| g.c).collect(),
                    );
                }
                r"\pdfbookmark" if self.article.hyperref => {
                    let level = self.input.options()?;
                    if !level.is_empty() && level != "0" {
                        return Err(Error::new(
                            t.at,
                            "only top-level PDF bookmarks are supported",
                        ));
                    }
                    let title = self.input.argument()?;
                    let _name = self.input.argument()?;
                    flow.flush();
                    self.entry(
                        flow,
                        crate::layout::contents::Kind::Bookmark,
                        0,
                        String::new(),
                        title,
                    );
                }
                r"\thispagestyle" => {
                    let visible = match self.input.argument()?.as_str() {
                        "plain" => true,
                        "empty" => false,
                        _ => return Err(Error::new(t.at, "unsupported page style")),
                    };
                    flow.block(Block::PageStyle(visible));
                }
                r"\phantomsection" if self.article.hyperref => (),
                r"\protect" => (),
                cmd @ (r"\footnote" | r"\footnotemark" | r"\footnotetext") => {
                    if self.article.class == Class::Conference {
                        return Err(Error::new(
                            t.at,
                            "footnotes in conference columns are unsupported",
                        ));
                    }
                    let cmd = cmd.to_owned();
                    let option = self.input.options()?;
                    let number = if option.is_empty() {
                        if cmd != r"\footnotetext" {
                            self.footnote_number += 1;
                        }
                        self.footnote_number
                    } else {
                        option
                            .parse::<usize>()
                            .map_err(|_| Error::new(t.at, "invalid footnote number"))?
                    };
                    let small = Style {
                        size: self.article.font_size(r"\footnotesize"),
                        ..style
                    };
                    let mut marker = crate::layout::math::MathBox::default();
                    if cmd != r"\footnotetext" {
                        let digits = number
                            .to_string()
                            .chars()
                            .map(|c| {
                                Glyph::new(
                                    c,
                                    Style {
                                        size: style.size * 0.65,
                                        ..style
                                    },
                                )
                            })
                            .collect::<Vec<_>>();
                        marker.place(
                            crate::layout::math::MathBox::from_glyphs(&digits),
                            0.,
                            -style.size * 0.4,
                        );
                    }
                    if cmd != r"\footnotemark" {
                        let start = self.structure.reference_count();
                        let mut body = Flow::default();
                        body.text
                            .extend(format!("{number} ").chars().map(|c| Glyph::new(c, small)));
                        self.group(&mut body, small, depth)?;
                        if self.structure.reference_count() != start {
                            return Err(Error::new(
                                t.at,
                                "cross-references inside footnotes are unsupported",
                            ));
                        }
                        body.flush();
                        let id = self.article.footnotes.len();
                        self.article.footnotes.push(body.blocks);
                        marker.marks.push(crate::layout::Positioned {
                            x: 0.,
                            y: 0.,
                            mark: crate::layout::Mark::Note(id),
                        });
                    }
                    flow.text.push(Glyph::formula(marker, style));
                }
                r"\dirtree" if self.article.dirtree => {
                    self.directory_tree(flow, style, depth, t.at)?
                }
                r"\caption" => self.caption(flow, style, depth, t.at)?,
                r"\centering" if self.float.is_some() => {
                    flow.centered = true;
                    self.input.spaces();
                }
                r"\newpage" => flow.block(Block::PageBreak { recto: false }),
                r"\clearpage" => flow.block(Block::ClearPage { recto: false }),
                r"\textbf" | r"\textit" | r"\emph" | r"\texttt" | r"\textsf" => {
                    let face = match self.input.text(t) {
                        "\\textbf" => style.face.bold(),
                        "\\textit" => style.face.italic(),
                        r"\textsf" => style.face.sans(),
                        r"\emph" => match style.face {
                            Face::Italic => Face::Roman,
                            Face::BoldItalic => Face::Bold,
                            face => face.italic(),
                        },
                        _ => Face::Mono,
                    };
                    self.group(flow, Style { face, ..style }, depth)?;
                }
                r"\tiny" | r"\scriptsize" | r"\footnotesize" | r"\small" | r"\normalsize"
                | r"\large" | r"\Large" | r"\LARGE" | r"\huge" | r"\Huge" => {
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
                r"\dots" | r"\ldots" => flow.text.push(Glyph::new('…', style)),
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
                    let address = self
                        .input
                        .argument()?
                        .trim()
                        .replace(r"\#", "#")
                        .replace(r"\_", "_")
                        .replace(r"\%", "%")
                        .replace(r"\&", "&");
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
                    if let Some((begin, _)) = self.article.environments.get(&env) {
                        begin.expand(self.input, t.at)?;
                        self.environments.push(env);
                        self.nested(flow, style, "\0environment", depth + 1)?;
                        continue;
                    }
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
                        "abstract" | "IEEEkeywords" if self.article.class == Class::Conference => {
                            flow.flush();
                            let prefix = if env == "abstract" {
                                "Abstract—"
                            } else {
                                "Index Terms—"
                            };
                            let bold = Style {
                                face: Face::Bold,
                                ..style
                            };
                            flow.text
                                .extend(prefix.chars().map(|c| Glyph::new(c, bold)));
                            self.nested(flow, style, &env, depth + 1)?;
                            flow.block(Block::Gap(style.size * 0.5));
                        }
                        "adjustbox" if self.article.adjustbox => {
                            let specs = self.input.argument()?;
                            let mut width = None;
                            let mut center = false;
                            for option in specs.split(',').map(str::trim) {
                                if let Some(dim) = option.strip_prefix("minipage=") {
                                    width = Some(crate::graphics::Extent::parse(
                                        dim, style.size, t.at,
                                    )?);
                                } else if option == "center" {
                                    center = true;
                                } else {
                                    return Err(Error::new(t.at, "unsupported adjustbox option"));
                                }
                            }
                            let width = width.ok_or_else(|| {
                                Error::new(t.at, "adjustbox requires minipage width")
                            })?;
                            self.nested(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            flow.block(Block::FixedBox(width, center, inner.blocks));
                        }
                        "quote" => {
                            self.nested(&mut inner, style, &env, depth + 1)?;
                            inner.flush();
                            flow.block(Block::Quote(inner.blocks));
                        }
                        "verbatim" => self.listing_body(
                            flow,
                            style,
                            t.at,
                            "verbatim",
                            "text",
                            (false, false),
                        )?,
                        "minted" if self.article.minted => self.listing(flow, style, t.at)?,
                        "figure" | "table" => {
                            use crate::layout::contents::Kind;
                            let flags = self.input.options()?;
                            if !(flags.chars().all(|c| "htbp!".contains(c)) || flags == "H") {
                                return Err(Error::new(t.at, "unsupported float placement"));
                            }
                            if self.float.is_some() {
                                return Err(Error::new(t.at, "floats cannot be nested"));
                            }
                            self.float = Some(if env == "figure" {
                                Kind::Figures
                            } else {
                                Kind::Tables
                            });
                            self.nested(&mut inner, style, &env, depth + 1)?;
                            self.float = None;
                            inner.flush();
                            let blocks = if inner.centered {
                                vec![Block::Center(inner.blocks)]
                            } else {
                                inner.blocks
                            };
                            flow.block(Block::Float {
                                contents: blocks,
                                page_only: flags.contains('p')
                                    && flags.chars().all(|c| matches!(c, '!' | 'p')),
                                top: flags.is_empty() || flags.contains('t'),
                            });
                        }
                        "tabular" | "longtable" | "tabularx"
                            if env == "tabular"
                                || (env == "longtable" && self.article.longtable)
                                || (env == "tabularx" && self.article.tabularx) =>
                        {
                            flow.block(self.table(style, depth, t.at, &env)?)
                        }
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
                r"\setcounter" if end == "enumerate" => {
                    let name = self.input.argument()?;
                    let current =
                        ["enumi", "enumii", "enumiii", "enumiv"][self.enumerations.len() - 1];
                    if name != current {
                        return Err(Error::new(t.at, "expected the active enumerate counter"));
                    }
                    let value =
                        self.input.argument()?.trim().parse::<i32>().map_err(|_| {
                            Error::new(t.at, "expected an integer enumerate counter")
                        })?;
                    if current == "enumiii" && value > 3999 {
                        return Err(Error::new(t.at, "Roman enumerate start exceeds 3999"));
                    }
                    if value < -1 {
                        return Err(Error::new(
                            t.at,
                            "expected enumerate counter of -1 or greater",
                        ));
                    }
                    *self.enumerations.last_mut().expect("enumerate counter") = i64::from(value);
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
                command
                    if self.article.icons.is_some() && crate::icons::is_icon_command(command) =>
                {
                    let request = crate::icons::IconRequest::parse(command.to_owned(), self.input)?;
                    let icon = self.article.icons.as_mut().unwrap().render(
                        request,
                        self.downloads,
                        self.article.fonts.get_mut(),
                        style,
                        t.at,
                    )?;
                    flow.text.push(icon);
                }
                r"\textbackslash" | r"\textasciicircum" | r"\textasciitilde" => {
                    let c = match self.input.text(t) {
                        r"\textbackslash" => '\\',
                        r"\textasciicircum" => '^',
                        _ => '~',
                    };
                    flow.text.push(Glyph::new(c, style));
                }
                "\\%" | "\\$" | "\\#" | "\\&" | "\\_" | "\\{" | "\\}" => flow
                    .text
                    .push(Glyph::new(self.input.text(t).as_bytes()[1] as char, style)),
                s if s.starts_with('\\') => {
                    return Err(Error::new(t.at, format!("unsupported command {s}")))
                }
                s => {
                    let c = s.chars().next().unwrap();
                    let ordinary = |s: &str| {
                        let mut it = s.chars();
                        it.next().is_some_and(|c| {
                            !c.is_control() && !c.is_whitespace() && !"\\{}$#_^~&".contains(c)
                        }) && it.next().is_none()
                    };
                    if let Some(id) = self
                        .article
                        .fonts
                        .get_mut()
                        .for_style(style)
                        .filter(|_| ordinary(s))
                    {
                        let mut word = s.to_owned();
                        while ordinary(self.input.peek()) {
                            let next = self.input.pop()?;
                            word.push_str(self.input.text(next));
                        }
                        flow.text.push(Glyph::formula(
                            self.article.fonts.get_mut().shape(id, word, style, t.at)?,
                            style,
                        ));
                        continue;
                    }
                    if (c.is_ascii_graphic() && !"}$#_^~".contains(c))
                        || c == '’'
                        || crate::fonts::extended(c).is_some()
                    {
                        let c = if c == 'f'
                            && style.face != Face::Mono
                            && crate::fonts::latin_modern(style).is_some()
                        {
                            if self.input.eat("f") {
                                if self.input.eat("i") {
                                    'ﬃ'
                                } else if self.input.eat("l") {
                                    'ﬄ'
                                } else {
                                    'ﬀ'
                                }
                            } else if self.input.eat("i") {
                                'ﬁ'
                            } else if self.input.eat("l") {
                                'ﬂ'
                            } else {
                                c
                            }
                        } else {
                            c
                        };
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

pub fn parse(
    input: &mut Input,
    previous: std::collections::BTreeMap<String, String>,
    downloads: &mut crate::package_downloads::Downloads,
    images: crate::graphics::Images,
) -> Result<Article> {
    let mut p = Parser {
        input,
        downloads,
        article: Article {
            images,
            ..Article::default()
        },
        structure: Default::default(),
        enumerations: Vec::new(),
        bibliography_item: 0,
        current_geometry: None,
        saved_geometry: HashMap::new(),
        footnote_number: 0,
        float: None,
        generated_bibliography: false,
        bib: Default::default(),
        macros: HashMap::new(),
        local_definitions: Vec::new(),
        environments: Vec::new(),
    };
    p.article.page_refs.previous = previous;
    p.article
        .preamble(p.input, &mut p.macros, &mut p.downloads.styles)?;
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
        Some(crate::bibliography::Formatted::Native(block)) => Some(block),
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
            generated.resolve(&mut items.blocks, None, &p.article)?;
            for (key, label) in citations {
                document.bibliography_item(key, label, at)?;
            }
            p.structure = document;
            Some(Block::List(items.blocks))
        }
    };
    p.structure.resolve(&mut flow.blocks, entries, &p.article)?;
    p.article.blocks = crate::layout::place_page_floats(flow.blocks);
    Ok(p.article)
}
