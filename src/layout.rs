use crate::{article::Article, widths};
mod breaks;
pub(crate) mod math;

#[derive(Clone, Copy, PartialEq)]
pub enum Face {
    Roman,
    Bold,
    Italic,
    BoldItalic,
    Mono,
    Symbol,
}
impl Face {
    pub fn bold(self) -> Self {
        if matches!(self, Self::Italic | Self::BoldItalic) {
            Self::BoldItalic
        } else {
            Self::Bold
        }
    }
    pub fn italic(self) -> Self {
        if matches!(self, Self::Bold | Self::BoldItalic) {
            Self::BoldItalic
        } else {
            Self::Italic
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub color: Option<crate::color::Rgb>,
    pub latin_modern: bool,
    pub face: Face,
    pub size: f64,
    pub link: Option<usize>,
}
#[derive(Clone)]
pub struct Glyph {
    pub c: char,
    pub style: Style,
    in_math: bool,
    url_text: bool,
    formula: Option<std::rc::Rc<math::MathBox>>,
}
pub fn icon(c: char) -> bool {
    crate::icons::lookup(c).is_some()
}
impl Glyph {
    pub fn new(c: char, style: Style) -> Self {
        Self {
            c,
            style,
            in_math: false,
            url_text: false,
            formula: None,
        }
    }
    pub fn url(c: char, style: Style) -> Self {
        Self {
            url_text: true,
            ..Self::new(c, style)
        }
    }
    pub fn math(c: char, mut style: Style) -> Self {
        // The standard PDF Roman face has the WinAnsi plus-minus glyph.
        if c == '±' {
            style.latin_modern = false;
        }
        style.face = if c == '≥' {
            Face::Symbol
        } else if c.is_ascii_alphabetic() {
            Face::Italic
        } else {
            Face::Roman
        };
        Self {
            in_math: true,
            ..Self::new(c, style)
        }
    }
    pub fn formula(body: math::MathBox, style: Style) -> Self {
        Self {
            formula: Some(std::rc::Rc::new(body)),
            in_math: true,
            ..Self::new('\u{fffc}', style)
        }
    }
    fn vertical_bounds(&self) -> (f64, f64) {
        if let Some(b) = &self.formula {
            return (b.ascent, b.descent);
        }
        let (above, below) = match (self.c, crate::fonts::latin_modern(self.style)) {
            ('\t' | ' ' | '\u{a0}', _) => (0, 0),
            (c, _) if icon(c) => (750, 100),
            ('≥', _) => (650, 0),
            (c, Some(font)) => {
                let i = crate::fonts::Font::index(c);
                (font.above[i], font.below[i])
            }
            (c, None) => (700, if "gjpqy()".contains(c) { 210 } else { 0 }),
        };
        (
            f64::from(above) * self.style.size / 1000.,
            f64::from(below) * self.style.size / 1000.,
        )
    }
    fn width(&self) -> f64 {
        if let Some(b) = &self.formula {
            return b.width;
        }
        if let Some(icon) = crate::icons::lookup(self.c) {
            return icon.width * self.style.size / 512.;
        }
        let units = match (self.c, crate::fonts::latin_modern(self.style)) {
            ('\t', _) => 0,
            ('≥', _) => 549,
            ('±', _) => 564,
            (c, Some(font)) => font.widths[crate::fonts::Font::index(c)],
            ('•', None) => 350,
            ('’', None) => 333,
            (c, None) => {
                let i = crate::fonts::Font::index(c);
                match self.style.face {
                    Face::Roman => widths::ROMAN[i],
                    Face::Bold => widths::BOLD[i],
                    Face::Italic => widths::ITALIC[i],
                    Face::BoldItalic => widths::BOLD_ITALIC[i],
                    Face::Mono => 600,
                    Face::Symbol => 549,
                }
            }
        };
        f64::from(units) * self.style.size / 1000.
    }
}

pub struct ColumnRule {
    pub columns: std::ops::Range<usize>,
    pub left_trim: f64,
    pub right_trim: f64,
    pub thickness: f64,
}

pub enum TableRow {
    PartialRules(Vec<ColumnRule>, Option<crate::color::Rgb>, f64),
    Cells(Vec<Vec<Glyph>>),
    Rule {
        color: Option<crate::color::Rgb>,
        before: f64,
        thickness: f64,
        after: f64,
    },
    Gap(f64),
}

pub enum Block {
    Geometry(crate::article::Geometry),
    Bibliography,
    Equations(math::Alignment),
    Image(usize, crate::graphics::Size),
    Table(Vec<char>, Vec<TableRow>),
    PageBreak { recto: bool },
    Text(Vec<Glyph>),
    Display(Vec<Glyph>),
    ParagraphBreak,
    Gap(f64),
    Rule(f64, Option<crate::color::Rgb>),
    List(Vec<Block>),
    Frame(Vec<Block>),
    Center(Vec<Block>),
    LetterIndent(Vec<Block>),
    Item(Option<String>, Option<crate::color::Rgb>),
    Mini(f64, Vec<Block>),
}
#[derive(Clone)]
pub enum Mark {
    Rotated {
        placement: crate::graphics::Placement,
        marks: std::rc::Rc<Page>,
    },
    Delimiter {
        color: Option<crate::color::Rgb>,
        ch: char,
        scale_x: f64,
        scale_y: f64,
        width: f64,
    },
    Radical {
        color: Option<crate::color::Rgb>,
        size: f64,
        width: f64,
    },
    Image {
        id: usize,
        placement: crate::graphics::Placement,
    },
    Text {
        style: Style,
        text: String,
        width: f64,
        word_spacing: f64,
    },
    Rule {
        color: Option<crate::color::Rgb>,
        width: f64,
        thickness: f64,
    },
}
#[derive(Clone)]
pub struct Positioned {
    pub x: f64,
    pub y: f64,
    pub mark: Mark,
}
pub type Page = Vec<Positioned>;

// Coordinates inside a row are measured from its top edge, positive downwards.
enum Row {
    PageBreak {
        recto: bool,
    },
    Gap(f64),
    Ink {
        height: f64,
        baseline: Option<f64>,
        marks: Page,
    },
}
fn baseline_skip(size: f64) -> f64 {
    let pt = 72. / 72.27;
    let points = size / pt;
    let skip = if points <= 10.01 {
        12.
    } else if points <= 11.01 {
        13.6
    } else if points <= 12.01 {
        14.5
    } else if points <= 14.41 {
        18.
    } else if points <= 17.29 {
        22.
    } else {
        points * 1.2
    };
    skip * pt
}

fn line(glyphs: &[Glyph], x: f64, width: f64, centered: bool, justify: bool) -> Row {
    let natural: f64 = glyphs.iter().map(|g| g.width()).sum();
    let fills = glyphs.iter().filter(|g| g.c == '\t').count();
    let extra = (width - natural).max(0.);
    let glue = extra / fills.max(1) as f64;
    let spaces = glyphs.iter().filter(|g| g.c == ' ').count();
    let word_spacing = if spaces > 0 && fills == 0 && !centered && (justify || natural > width) {
        (width - natural) / spaces as f64
    } else {
        0.
    };
    let mut x = x + if centered { extra / 2. } else { 0. };
    let (baseline, depth) = glyphs
        .iter()
        .map(|g| g.vertical_bounds())
        .fold((0_f64, 0_f64), |(a, d), (above, below)| {
            (a.max(above), d.max(below))
        });
    let mut marks = Vec::new();
    let mut glyphs = glyphs.iter().peekable();
    while let Some(g) = glyphs.next() {
        if let Some(b) = &g.formula {
            marks.extend(b.marks.iter().cloned().map(|mut m| {
                m.x += x;
                m.y += baseline;
                m
            }));
            x += b.width;
            continue;
        }
        if g.c == '\t' {
            x += glue;
            continue;
        }
        let mut text = String::from(g.c);
        let mut advance = g.width();
        if !icon(g.c) {
            while let Some(next) = glyphs
                .next_if(|n| n.formula.is_none() && n.style == g.style && n.c != '\t' && !icon(n.c))
            {
                text.push(next.c);
                advance += next.width();
            }
        }
        advance += word_spacing * text.bytes().filter(|&c| c == b' ').count() as f64;
        let style = g.style;
        let y = baseline;
        marks.push(Positioned {
            x,
            y,
            mark: Mark::Text {
                style,
                text,
                width: advance,
                word_spacing,
            },
        });
        x += advance;
    }
    Row::Ink {
        height: baseline + depth,
        baseline: Some(baseline),
        marks,
    }
}

fn wrap(
    glyphs: &[Glyph],
    x: f64,
    width: f64,
    display: bool,
    rows: &mut Vec<Row>,
) -> Result<(), &'static str> {
    if width < 12. {
        return Err("text area is too narrow");
    }
    let Some(start) = glyphs.iter().position(|g| g.c != ' ') else {
        return Ok(());
    };
    let glyphs = &glyphs[start..];
    if glyphs.iter().map(|g| g.width()).sum::<f64>() <= width {
        rows.push(line(glyphs, x, width, display, false));
        return Ok(());
    }
    if display {
        return Err("display equation is too wide for a page");
    }
    if let Some(lines) = breaks::paragraph(glyphs, width) {
        for part in lines {
            let content = &glyphs[part.start..part.end];
            let mut with_hyphen;
            let content = if part.insert_hyphen {
                with_hyphen = content.to_vec();
                with_hyphen.push(Glyph::new('-', glyphs[part.end - 1].style));
                &with_hyphen
            } else {
                content
            };
            rows.push(line(content, x, width, false, part.end < glyphs.len()));
        }
        return Ok(());
    }
    // Emergency wrapping preserves every glyph when an indivisible token is
    // wider than the measure and no sequence of normal breaks can fit.
    let mut rest = glyphs;
    while let Some(start) = rest.iter().position(|g| g.c != ' ') {
        rest = &rest[start..];
        let mut measured = 0.;
        let mut last_space = None;
        let mut shrink = 0.;
        let mut n = rest.len();
        for (idx, g) in rest.iter().enumerate() {
            if g.c == ' ' {
                last_space = Some(idx);
                shrink += g.width() / 3.;
            }
            measured += g.width();
            if measured - shrink > width {
                n = last_space.unwrap_or(idx);
                if n == 0 {
                    return Err("glyph is too wide for the text area");
                }
                break;
            }
        }
        rows.push(line(&rest[..n], x, width, display, n < rest.len()));
        rest = &rest[n..];
    }
    Ok(())
}

// Interline glue depends on the actual ink on both sides of a baseline.
// A rule clears the preceding depth. Explicit vertical skips remain signed.
#[derive(Default)]
struct Cursor {
    used: f64,
    gap: f64,
    depth: Option<f64>,
}
impl Cursor {
    fn next_top(&self, baseline: Option<f64>, leading: f64, topskip: f64) -> f64 {
        let glue = match (self.depth, baseline) {
            (Some(depth), Some(ascent)) => {
                let available = leading - depth - ascent;
                if available < 0. {
                    72. / 72.27
                } else {
                    available
                }
            }
            (None, Some(ascent)) if self.used == 0. => (topskip - ascent).max(0.),
            _ => 0.,
        };
        (self.used + self.gap + glue).max(0.)
    }
    fn place(&mut self, top: f64, height: f64, baseline: Option<f64>) {
        self.used = top + height;
        self.gap = 0.;
        self.depth = baseline.map(|b| height - b);
    }
}

fn pack(rows: Vec<Row>, leading: f64) -> (f64, Option<f64>, Page) {
    let mut cursor = Cursor::default();
    // A top-aligned TeX box takes its reference point from the first node.
    // When it starts with vertical glue, that reference is the top of the box.
    let starts_with_glue = matches!(rows.first(), Some(Row::Gap(_)));
    let mut first = None;
    let mut marks = vec![];
    for row in rows {
        match row {
            Row::PageBreak { .. } => (),
            Row::Gap(g) => cursor.gap += g,
            Row::Ink {
                height,
                baseline,
                marks: line,
            } => {
                let top = cursor.next_top(baseline, leading, 0.);
                if marks.is_empty() {
                    first = if starts_with_glue {
                        Some(0.)
                    } else {
                        baseline.map(|b| top + b)
                    };
                }
                marks.extend(line.into_iter().map(|mut m| {
                    m.y += top;
                    m
                }));
                cursor.place(top, height, baseline);
            }
        }
    }
    (cursor.used, first, marks)
}

fn table(
    columns: &[char],
    contents: &[TableRow],
    a: &Article,
    x: f64,
    width: f64,
) -> Result<(f64, Row), &'static str> {
    let pad = 6. * 72. / 72.27;
    let mut widths = vec![0_f64; columns.len()];
    let measure = |cell: &[Glyph]| cell.iter().map(|g| g.width()).sum::<f64>();
    for row in contents {
        if let TableRow::Cells(cells) = row {
            for (w, cell) in widths.iter_mut().zip(cells) {
                *w = w.max(measure(cell));
            }
        }
    }
    let mut edges = vec![0.];
    for w in &widths {
        edges.push(edges.last().unwrap() + w + 2. * pad);
    }
    let natural = *edges.last().unwrap();
    if natural > width {
        return Err("table is too wide for the available space");
    }
    let size = a.font_size(r"\normalsize");
    let leading = baseline_skip(size) * a.stretch;
    let mut rows = Vec::new();
    for row in contents {
        match row {
            TableRow::PartialRules(rules, color, em) => {
                let mut marks = Vec::new();
                let mut thick = 0.0_f64;
                for rule in rules {
                    let start = edges[rule.columns.start] + rule.left_trim;
                    let end = edges[rule.columns.end] - rule.right_trim;
                    if end <= start {
                        return Err("partial rule trims exceed the column span");
                    }
                    thick = thick.max(rule.thickness);
                    if rule.thickness > 0. {
                        marks.push(Positioned {
                            x: x + start,
                            y: em * 0.17 + rule.thickness / 2.,
                            mark: Mark::Rule {
                                width: end - start,
                                thickness: rule.thickness,
                                color: *color,
                            },
                        });
                    }
                }
                rows.push(Row::Ink {
                    height: em * 0.45 + thick,
                    baseline: None,
                    marks,
                });
            }
            TableRow::Gap(n) => rows.push(Row::Gap(*n)),
            TableRow::Rule {
                color,
                before,
                thickness,
                after,
            } => rows.push(Row::Ink {
                height: before + thickness + after,
                baseline: None,
                marks: vec![Positioned {
                    x,
                    y: before + thickness / 2.,
                    mark: Mark::Rule {
                        color: *color,
                        width: natural,
                        thickness: *thickness,
                    },
                }],
            }),
            TableRow::Cells(cells) => {
                let mut left = x + pad;
                let mut marks = Vec::new();
                let mut ascent = size * 0.8;
                let mut descent = size * 0.3;
                for ((cell, w), align) in cells.iter().zip(&widths).zip(columns) {
                    let ink_width = measure(cell);
                    let extra = w - ink_width;
                    let cell_x = left
                        + match align {
                            'r' => extra,
                            'c' => extra / 2.,
                            _ => 0.,
                        };
                    if let Row::Ink {
                        height,
                        baseline: Some(b),
                        marks: line,
                        ..
                    } = line(cell, cell_x, ink_width, false, false)
                    {
                        ascent = ascent.max(b);
                        descent = descent.max(height - b);
                        marks.extend(line.into_iter().map(|mut m| {
                            m.y -= b;
                            m
                        }));
                    }
                    left += w + 2. * pad;
                }
                for mark in &mut marks {
                    mark.y += ascent;
                }
                rows.push(Row::Ink {
                    height: ascent + descent,
                    baseline: Some(ascent),
                    marks,
                });
            }
        }
    }
    let (height, baseline, marks) = pack(rows, leading);
    Ok((
        natural,
        Row::Ink {
            height,
            baseline,
            marks,
        },
    ))
}

/// Measure the horizontal contents at natural size before applying the rotation.
pub fn rotated_box(
    blocks: &[Block],
    a: &Article,
    degrees: f64,
    origin: crate::graphics::Origin,
) -> Result<math::MathBox, &'static str> {
    let mut body = math::MathBox::default();
    for block in blocks {
        let part = match block {
            Block::Text(text) => math::MathBox::from_glyphs(text),
            Block::Table(columns, rows) => {
                let (width, row) = table(columns, rows, a, 0., f64::INFINITY)?;
                let Row::Ink {
                    height, mut marks, ..
                } = row
                else {
                    unreachable!()
                };
                // Default tabular alignment centers the box on the math axis.
                let ascent = height * 0.5 + 0.25 * a.font_size(r"\normalsize");
                for m in &mut marks {
                    m.y -= ascent;
                }
                math::MathBox {
                    width,
                    ascent,
                    descent: height - ascent,
                    marks,
                }
            }
            _ => return Err("rotatebox requires inline text, a tabular or a graphic"),
        };
        body.place(part, body.width, 0.);
    }
    let mut placement = crate::graphics::Placement {
        width: body.width,
        height: body.ascent + body.descent,
        depth: body.descent,
        matrix: [1., 0., 0., 1., 0., 0.],
    };
    // Child marks are expressed in PDF coordinates relative to the original box bottom.
    for m in &mut body.marks {
        m.y = body.descent - m.y;
    }
    placement.rotate(degrees, origin);
    Ok(math::MathBox {
        width: placement.width,
        ascent: placement.height - placement.depth,
        descent: placement.depth,
        marks: vec![Positioned {
            x: 0.,
            y: placement.depth,
            mark: Mark::Rotated {
                placement,
                marks: std::rc::Rc::new(body.marks),
            },
        }],
    })
}

fn is_fill(b: &Block) -> bool {
    matches!(b, Block::Text(gs) if gs.iter().all(|g| matches!(g.c, ' ' | '\t')))
}
fn rows_for(
    blocks: &[Block],
    a: &Article,
    x: f64,
    width: f64,
    paragraph_gap: f64,
    page_height: f64,
) -> Result<Vec<Row>, &'static str> {
    let mut rows = vec![];
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i] {
            Block::Geometry(_) => return Err("unexpected nested page geometry"),
            Block::PageBreak { recto } => rows.push(Row::PageBreak { recto: *recto }),
            Block::ParagraphBreak => {
                if matches!(blocks.get(i + 1), Some(Block::Text(_))) {
                    rows.push(Row::Gap(paragraph_gap));
                }
            }
            Block::Gap(g) => rows.push(Row::Gap(*g)),
            Block::Rule(h, color) => rows.push(Row::Ink {
                height: *h,
                baseline: None,
                marks: vec![Positioned {
                    x,
                    y: h / 2.,
                    mark: Mark::Rule {
                        width,
                        color: *color,
                        thickness: *h,
                    },
                }],
            }),
            Block::Bibliography => return Err("unresolved bibliography"),
            Block::Item(..) => return Err("unexpected list item"),
            Block::Equations(equations) => equations.display(x, width, &mut rows)?,
            Block::Display(gs) => {
                rows.push(Row::Gap(4.));
                wrap(gs, x, width, true, &mut rows)?;
                rows.push(Row::Gap(4.));
            }
            Block::Text(gs) if !is_fill(&blocks[i]) => wrap(gs, x, width, false, &mut rows)?,
            Block::Text(_) => (),
            Block::List(contents) => {
                let start = contents
                    .iter()
                    .position(|b| matches!(b, Block::Item(..)))
                    .unwrap_or(contents.len());
                if start != 0 {
                    return Err("expected \\item at start of list");
                }
                rows.push(Row::Gap(a.list_gap + a.partopsep));
                let style = Style {
                    size: a.font_size("\\normalsize"),
                    latin_modern: a.latin_modern,
                    face: Face::Roman,
                    color: None,
                    link: None,
                };
                let label_indent = contents
                    .iter()
                    .filter_map(|b| match b {
                        Block::Item(Some(label), _) => Some(
                            label
                                .chars()
                                .map(|c| Glyph::new(c, style).width())
                                .sum::<f64>()
                                + style.size * 0.5,
                        ),
                        _ => None,
                    })
                    .fold(style.size * 2.5, f64::max);
                for (idx, item) in contents
                    .chunk_by(|_, next| !matches!(next, Block::Item(..)))
                    .enumerate()
                {
                    let Block::Item(label, color) = &item[0] else {
                        return Err("expected list item");
                    };
                    let item = &item[1..];
                    if idx > 0 {
                        rows.push(Row::Gap(a.item_gap));
                    }
                    let indent = if label.is_some() {
                        label_indent
                    } else {
                        a.list_indent
                    };
                    let mut body =
                        rows_for(item, a, x + indent, width - indent, a.parsep, page_height)?;
                    if !body.iter().any(|r| matches!(r, Row::Ink { .. })) {
                        body.insert(
                            0,
                            line(
                                &[Glyph::new(' ', style)],
                                x + indent,
                                width - indent,
                                false,
                                false,
                            ),
                        );
                    }
                    if let Some(Row::Ink { marks, .. }) =
                        body.iter_mut().find(|r| matches!(r, Row::Ink { .. }))
                    {
                        let text = label.as_deref().unwrap_or("•");
                        let marker_width = text
                            .chars()
                            .map(|c| Glyph::new(c, style).width())
                            .sum::<f64>();
                        let marker_x = if label.is_some() {
                            x + indent - style.size * 0.5 - marker_width
                        } else {
                            x + indent - style.size * 1.28
                        };
                        let y = marks.first().map_or(a.size * 0.83, |m| m.y);
                        marks.insert(
                            0,
                            Positioned {
                                x: marker_x,
                                y,
                                mark: Mark::Text {
                                    style: Style {
                                        color: *color,
                                        ..style
                                    },
                                    text: text.into(),
                                    width: marker_width,
                                    word_spacing: 0.,
                                },
                            },
                        );
                    }
                    rows.extend(body);
                }
                rows.push(Row::Gap(a.list_gap));
            }
            Block::Image(id, size) => {
                let placement = size.place(&a.images.items[*id], width)?;
                if placement.width > width + 1e-8 {
                    return Err("image exceeds the available width");
                }
                rows.push(Row::Ink {
                    height: placement.height,
                    baseline: Some(placement.height - placement.depth),
                    marks: vec![Positioned {
                        x,
                        y: placement.height,
                        mark: Mark::Image { id: *id, placement },
                    }],
                });
            }
            Block::Table(columns, contents) => {
                if matches!(contents.first(), Some(TableRow::Rule { .. }))
                    && i > 0
                    && matches!(&blocks[i - 1], Block::Text(_))
                {
                    rows.push(Row::Gap(0.5 * a.font_size(r"\normalsize")));
                }
                rows.push(table(columns, contents, a, x, width)?.1);
                if matches!(contents.last(), Some(TableRow::Rule { .. }))
                    && matches!(blocks.get(i + 1), Some(Block::Text(_)))
                {
                    rows.push(Row::Gap(0.5 * a.font_size(r"\normalsize")));
                }
            }
            Block::LetterIndent(contents) => {
                rows.extend(rows_for(
                    contents,
                    a,
                    x + width / 2.,
                    width / 2.,
                    paragraph_gap,
                    page_height,
                )?);
            }
            Block::Center(contents) => {
                let centered_image = matches!(contents.as_slice(), [Block::Image(..)]);
                let image_skip = (a.size - 2.) * 72. / 72.27;
                if centered_image && i > 0 {
                    rows.push(Row::Gap(image_skip));
                }
                let mut inner = rows_for(contents, a, x, width, paragraph_gap, page_height)?;
                for row in &mut inner {
                    if let Row::Ink { marks, .. } = row {
                        let left = marks.iter().map(|m| m.x).fold(f64::INFINITY, f64::min);
                        let right = marks
                            .iter()
                            .map(|m| {
                                m.x + match m.mark {
                                    Mark::Text { width, .. }
                                    | Mark::Delimiter { width, .. }
                                    | Mark::Radical { width, .. }
                                    | Mark::Rule { width, .. } => width,
                                    Mark::Image { placement, .. }
                                    | Mark::Rotated { placement, .. } => placement.width,
                                }
                            })
                            .fold(x, f64::max);
                        let shift = x + (width - (right - left)) / 2. - left;
                        for m in marks {
                            m.x += shift;
                        }
                    }
                }
                rows.extend(inner);
                if centered_image && i + 1 < blocks.len() {
                    rows.push(Row::Gap(image_skip));
                }
            }
            Block::Frame(contents) => {
                let leading = baseline_skip(a.font_size(r"\normalsize")) * a.stretch;
                let (height, _, marks) = pack(
                    rows_for(contents, a, x, width, paragraph_gap, page_height)?,
                    leading,
                );
                if marks.is_empty() {
                    return Err("empty presentation frame");
                }
                let available = page_height;
                if height > available {
                    return Err("presentation frame is too tall for one slide");
                }
                let mut marks = marks;
                for mark in &mut marks {
                    mark.y += (available - height) / 2.;
                }
                rows.push(Row::PageBreak { recto: false });
                rows.push(Row::Ink {
                    height: available,
                    baseline: None,
                    marks,
                });
                rows.push(Row::PageBreak { recto: false });
            }
            Block::Mini(frac, contents) => {
                let left_width = width * frac;
                let leading = baseline_skip(a.font_size("\\normalsize")) * a.stretch;
                let (mut height, mut baseline, mut marks) = pack(
                    rows_for(contents, a, x, left_width, paragraph_gap, page_height)?,
                    leading,
                );
                if blocks.get(i + 1).is_some_and(is_fill) {
                    if let Some(Block::Mini(right_frac, right)) = blocks.get(i + 2) {
                        if frac + right_frac <= 1.000001 {
                            let right_width = width * right_frac;
                            let (h, b, mut m) = pack(
                                rows_for(
                                    right,
                                    a,
                                    x + width - right_width,
                                    right_width,
                                    paragraph_gap,
                                    page_height,
                                )?,
                                leading,
                            );
                            let aligned = baseline.unwrap_or_default().max(b.unwrap_or_default());
                            let left_shift = aligned - baseline.unwrap_or_default();
                            let right_shift = aligned - b.unwrap_or_default();
                            for mark in &mut marks {
                                mark.y += left_shift;
                            }
                            for mark in &mut m {
                                mark.y += right_shift;
                            }
                            baseline = Some(aligned);
                            height = (height + left_shift).max(h + right_shift);
                            marks.extend(m);
                            i += 2;
                        }
                    }
                }
                rows.push(Row::Ink {
                    height,
                    baseline,
                    marks,
                });
            }
        }
        i += 1;
    }
    Ok(rows)
}

pub fn typeset(a: &Article) -> Result<Vec<Page>, &'static str> {
    let mut pages = Vec::new();
    let mut geometry = a.page;
    let mut rest = &a.blocks[..];
    while let Some(index) = rest.iter().position(|b| matches!(b, Block::Geometry(_))) {
        typeset_section(&rest[..index], a, geometry, &mut pages, false)?;
        let Block::Geometry(next) = rest[index] else {
            unreachable!()
        };
        geometry = next;
        rest = &rest[index + 1..];
    }
    typeset_section(rest, a, geometry, &mut pages, true)?;
    Ok(pages)
}

fn typeset_section(
    blocks: &[Block],
    a: &Article,
    geometry: crate::article::Geometry,
    pages: &mut Vec<Page>,
    last: bool,
) -> Result<(), &'static str> {
    let first_page = pages.len();
    let mut page = vec![];
    let mut cursor = Cursor::default();
    let topskip = a.font_size("\\normalsize");
    let leading = baseline_skip(topskip) * a.stretch;
    let height = geometry.text_height();
    let horizontal_shift = |page_index: usize| {
        if a.geometry_loaded && a.two_sided && page_index % 2 == 1 {
            geometry.right - geometry.left
        } else {
            0.
        }
    };
    for row in rows_for(blocks, a, geometry.left, geometry.text_width(), 0., height)? {
        match row {
            Row::PageBreak { recto } => {
                if !page.is_empty() {
                    pages.push(std::mem::take(&mut page));
                }
                if recto && !pages.len().is_multiple_of(2) {
                    pages.push(Vec::new());
                }
                cursor = Cursor::default();
            }
            Row::Gap(g) => cursor.gap += g,
            Row::Ink {
                height: h,
                baseline,
                marks,
            } => {
                if h > height {
                    return Err("block is too tall for a page");
                }
                let mut top = cursor.next_top(baseline, leading, topskip);
                if !page.is_empty() && top + h > height {
                    pages.push(std::mem::take(&mut page));
                    cursor = Cursor::default();
                    top = cursor.next_top(baseline, leading, topskip);
                }
                if top + h > height {
                    return Err("block is too tall for a page");
                }
                let shift = horizontal_shift(pages.len());
                for mut m in marks {
                    m.x += shift;
                    m.y = geometry.height - geometry.top - top - m.y;
                    page.push(m);
                }
                cursor.place(top, h, baseline);
            }
        }
    }
    if !page.is_empty() || (last && pages.is_empty()) {
        pages.push(page);
    }
    if a.number_pages {
        let style = Style {
            latin_modern: a.latin_modern,
            face: Face::Roman,
            size: topskip,
            color: None,
            link: None,
        };
        for (i, page) in pages.iter_mut().enumerate().skip(first_page) {
            let text = (i + 1).to_string();
            let width = text
                .chars()
                .map(|c| Glyph::new(c, style).width())
                .sum::<f64>();
            page.push(Positioned {
                x: geometry.left + horizontal_shift(i) + (geometry.text_width() - width) / 2.,
                y: if a.geometry_loaded {
                    geometry.bottom - 30. * 72. / 72.27
                } else {
                    geometry.bottom / 2.
                },
                mark: Mark::Text {
                    style,
                    text,
                    width,
                    word_spacing: 0.,
                },
            });
        }
    }
    Ok(())
}
