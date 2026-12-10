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
    Sans,
    SansBold,
    SansItalic,
    SansBoldItalic,
}
impl Face {
    pub fn sans(self) -> Self {
        match self {
            Self::Bold | Self::SansBold => Self::SansBold,
            Self::Italic | Self::SansItalic => Self::SansItalic,
            Self::BoldItalic | Self::SansBoldItalic => Self::SansBoldItalic,
            _ => Self::Sans,
        }
    }
    pub fn bold(self) -> Self {
        if matches!(self, Self::Sans | Self::SansBold) {
            return Self::SansBold;
        }
        if matches!(self, Self::SansItalic | Self::SansBoldItalic) {
            return Self::SansBoldItalic;
        }
        if matches!(self, Self::Italic | Self::BoldItalic) {
            Self::BoldItalic
        } else {
            Self::Bold
        }
    }
    pub fn italic(self) -> Self {
        if matches!(self, Self::Sans | Self::SansItalic) {
            return Self::SansItalic;
        }
        if matches!(self, Self::SansBold | Self::SansBoldItalic) {
            return Self::SansBoldItalic;
        }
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
impl Style {
    pub(crate) fn em(self) -> f64 {
        self.size * crate::fonts::latin_modern(self).map_or(1., |font| font.quad)
    }
}
#[derive(Clone, Copy)]
pub struct VerticalSpace {
    pub amount: f64,
    pub starred: bool,
}

#[derive(Clone)]
pub struct Glyph {
    pub c: char,
    pub style: Style,
    in_math: bool,
    url_text: bool,
    space_factor: u16,
    // Allocate adjustments only on glyphs followed by an explicit skip.
    pub after_line: Option<std::rc::Rc<Vec<VerticalSpace>>>,
    formula: Option<std::rc::Rc<math::MathBox>>,
}
impl Glyph {
    pub fn new(c: char, mut style: Style) -> Self {
        if crate::fonts::extended(c).is_some() {
            style.latin_modern = false;
        }
        Self {
            c,
            style,
            in_math: false,
            url_text: false,
            space_factor: 1000,
            after_line: None,
            formula: None,
        }
    }
    pub fn font_space(width: f64, style: Style) -> Self {
        Self {
            c: ' ',
            in_math: false,
            ..Self::kern(width, style)
        }
    }
    pub fn adjust_after_line(&mut self, space: VerticalSpace) {
        std::rc::Rc::make_mut(self.after_line.get_or_insert_with(Default::default)).push(space);
    }
    pub fn url(c: char, style: Style) -> Self {
        Self {
            url_text: true,
            ..Self::new(c, style)
        }
    }
    pub fn space_after(text: &[Glyph], style: Style) -> Self {
        let mut space = Self::new(' ', style);
        if !style.latin_modern || style.face == Face::Mono {
            return space;
        }
        let mut prior = text
            .iter()
            .rev()
            .skip_while(|g| matches!(g.c, ')' | ']' | '\'' | '’' | '”'));
        if let Some(last) = prior.next() {
            let factor = match last.c {
                '.' | '?' | '!' => 3000,
                ':' => 2000,
                ';' => 1500,
                ',' => 1250,
                _ => 1000,
            };
            if !prior.next().is_some_and(|g| g.c.is_ascii_uppercase()) || factor == 1000 {
                space.space_factor = factor;
            }
        }
        space
    }
    fn glue(&self) -> (f64, f64) {
        if self.c != ' ' {
            return (0., 0.);
        }
        let factor = f64::from(self.space_factor) / 1000.;
        let base = self.advance();
        (base * factor / 2., base / (3. * factor))
    }
    pub(crate) fn kern(width: f64, style: Style) -> Self {
        Self::formula(
            math::MathBox {
                width,
                ..Default::default()
            },
            style,
        )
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
    pub(crate) fn width(&self) -> f64 {
        let width = self.advance();
        if self.space_factor >= 2000 {
            width + width / 3.
        } else {
            width
        }
    }
    fn advance(&self) -> f64 {
        if let Some(b) = &self.formula {
            return b.width;
        }
        let units = match (self.c, crate::fonts::latin_modern(self.style)) {
            ('\t', _) => 0,
            ('≥', _) => 549,
            ('±', _) => 564,
            (c, Some(font)) => font.widths[crate::fonts::Font::index(c)],
            ('•', None) => 350,
            ('’', None) => 333,
            ('–', None) if self.style.face != Face::Mono => 500,
            ('—' | '…', None) if self.style.face != Face::Mono => 1000,
            ('‘', None) if self.style.face != Face::Mono => 333,
            ('“' | '”', None) if self.style.face != Face::Mono => match self.style.face {
                Face::Roman => 444,
                Face::Bold => 500,
                _ => 556,
            },
            (c, None) => {
                let i = crate::fonts::Font::index(
                    crate::fonts::extended(c).map_or(c, |(_, base)| base),
                );
                match self.style.face {
                    Face::Roman => widths::ROMAN[i],
                    Face::Bold => widths::BOLD[i],
                    Face::Italic => widths::ITALIC[i],
                    Face::BoldItalic => widths::BOLD_ITALIC[i],
                    Face::Mono => 600,
                    Face::Symbol => 549,
                    Face::Sans | Face::SansItalic => widths::SANS[i],
                    Face::SansBold | Face::SansBoldItalic => widths::SANS_BOLD[i],
                }
            }
        };
        f64::from(units) * self.style.size / 1000.
    }
}

pub mod table;
pub struct ColumnRule {
    pub columns: std::ops::Range<usize>,
    pub left_trim: f64,
    pub right_trim: f64,
    pub thickness: f64,
}

pub enum TableRow {
    PartialRules(Vec<ColumnRule>, Option<crate::color::Rgb>, f64),
    Cells(Vec<table::Cell>, f64),
    Caption(usize, Vec<Glyph>),
    Section(table::Section),
    Rule {
        color: Option<crate::color::Rgb>,
        before: f64,
        thickness: f64,
        after: f64,
    },
    Gap(f64),
}

pub mod contents;
mod listing;
pub enum Block {
    ChapterStart,
    HeadingSkip(f64),
    HeadingEnd(f64),
    TitlePage(Vec<Block>),
    FloatPages(Vec<Block>),
    WideTitle(Vec<Block>),
    Entry(usize, Vec<Glyph>),
    Directory(contents::Kind, Style),
    Numbering(contents::Numbering),
    PageStyle(bool),
    Float {
        contents: Vec<Block>,
        top: bool,
        page_only: bool,
    },
    Geometry(crate::article::Geometry),
    Bibliography,
    Equations(math::Alignment),
    Image(usize, crate::graphics::Size),
    Table(table::Columns, Vec<TableRow>),
    ClearPage {
        recto: bool,
    },
    PageBreak {
        recto: bool,
    },
    Text(Vec<Glyph>, Option<f64>),
    Listing {
        lines: Vec<Vec<Glyph>>,
        style: Style,
        numbers: bool,
        frame: bool,
    },
    Display(Vec<Glyph>),
    ParagraphBreak,
    ExplicitSpace(VerticalSpace),
    Gap(f64),
    Rule(f64, Option<crate::color::Rgb>),
    List(Vec<Block>),
    HangingList {
        entries: Vec<Vec<Glyph>>,
        style: Style,
    },
    Frame(Vec<Block>),
    AuthorBreak,
    Center(Vec<Block>),
    FixedBox(crate::graphics::Extent, bool, Vec<Block>),
    Quote(Vec<Block>),
    LetterIndent(Vec<Block>),
    Item(Option<String>, Option<crate::color::Rgb>),
    Mini(f64, Vec<Block>),
}
#[derive(Clone)]
pub enum Mark {
    Shaped {
        run: std::rc::Rc<crate::fonts::opentype::Run>,
        style: Style,
    },
    Circle {
        radius: f64,
        color: Option<crate::color::Rgb>,
        filled: bool,
    },
    Anchor(usize),
    PageStyle(bool),
    Note(usize),
    Rectangle {
        width: f64,
        height: f64,
        stroke: bool,
    },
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
#[derive(Clone)]
enum Row {
    Heading {
        before: f64,
        lines: usize,
    },
    PageBreak {
        recto: bool,
    },
    Gap(f64),
    ExplicitSpace(VerticalSpace),
    Ink {
        line_size: Option<f64>,
        height: f64,
        baseline: Option<f64>,
        marks: Page,
    },
}
pub(crate) fn baseline_skip(size: f64) -> f64 {
    let pt = 72. / 72.27;
    let points = size / pt;
    let skip = if points <= 7.01 {
        points + 1.
    } else if points <= 8.01 {
        9.5
    } else if points <= 9.01 {
        11.
    } else if points <= 10.01 {
        12.
    } else if points <= 11.01 {
        13.6
    } else if points <= 12.01 {
        14.5
    } else if points <= 14.41 {
        18.
    } else if points <= 17.29 {
        22.
    } else if points <= 20.75 {
        25.
    } else if points <= 24.89 {
        30.
    } else {
        points * 1.2
    };
    skip * pt
}

fn visual_order(glyphs: &[Glyph]) -> std::borrow::Cow<'_, [Glyph]> {
    fn shaped(g: &Glyph) -> Option<&crate::fonts::opentype::Run> {
        let body = g.formula.as_ref()?;
        match body.marks.as_slice() {
            [Positioned {
                mark: Mark::Shaped { run, .. },
                ..
            }] => Some(run),
            _ => None,
        }
    }
    if !glyphs.iter().any(|g| shaped(g).is_some_and(|r| r.rtl)) {
        return glyphs.into();
    }
    let mut text = String::new();
    let mut starts = Vec::with_capacity(glyphs.len());
    for glyph in glyphs {
        starts.push(text.len());
        if let Some(run) = shaped(glyph) {
            text.push_str(&run.text);
        } else {
            text.push(glyph.c);
        }
    }
    let bidi = unicode_bidi::BidiInfo::new(&text, None);
    let levels: Vec<_> = starts.iter().map(|i| bidi.levels[*i]).collect();
    unicode_bidi::BidiInfo::reorder_visual(&levels)
        .into_iter()
        .map(|i| glyphs[i].clone())
        .collect::<Vec<_>>()
        .into()
}

fn line(glyphs: &[Glyph], x: f64, width: f64, centered: bool, justify: bool) -> Row {
    let natural: f64 = glyphs.iter().map(|g| g.width()).sum();
    let fills = glyphs.iter().filter(|g| g.c == '\t').count();
    let extra = (width - natural).max(0.);
    let glue = extra / fills.max(1) as f64;
    let delta = width - natural;
    let capacity = |g: &Glyph| if delta < 0. { g.glue().1 } else { g.glue().0 };
    let ratio = if fills == 0 && !centered && (justify || delta < 0.) {
        let total: f64 = glyphs.iter().map(capacity).sum();
        if total > 0. {
            delta / total
        } else {
            0.
        }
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
    let visual = visual_order(glyphs);
    let mut glyphs = visual.iter().peekable();
    while let Some(g) = glyphs.next() {
        if let Some(b) = &g.formula {
            marks.extend(b.marks.iter().cloned().map(|mut m| {
                m.x += x;
                m.y += baseline;
                m
            }));
            x += b.width;
            if g.c == ' ' {
                x += ratio * capacity(g);
            }
            continue;
        }
        if g.c == '\t' {
            x += glue;
            continue;
        }
        let mut text = String::from(g.c);
        let mut advance = g.width();
        if g.space_factor == 1000 {
            while let Some(next) = glyphs.next_if(|n| {
                n.formula.is_none() && n.style == g.style && n.space_factor == 1000 && n.c != '\t'
            }) {
                text.push(next.c);
                advance += next.width();
            }
        }
        let spaces = text.bytes().filter(|&c| c == b' ').count();
        let mut word_spacing = 0.;
        if spaces > 0 {
            let glue = if g.c == ' ' {
                g.clone()
            } else {
                Glyph::new(' ', g.style)
            };
            let adjustment = ratio * capacity(&glue);
            advance += adjustment * spaces as f64;
            word_spacing = adjustment + glue.width() - glue.advance();
        }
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
        line_size: None,
        height: baseline + depth,
        baseline: Some(baseline),
        marks,
    }
}

fn push_text_line(
    glyphs: &[Glyph],
    x: f64,
    width: f64,
    centered: bool,
    justify: bool,
    rows: &mut Vec<Row>,
) {
    rows.push(line(glyphs, x, width, centered, justify));
    for space in glyphs
        .iter()
        .filter_map(|g| g.after_line.as_deref())
        .flatten()
    {
        rows.push(Row::ExplicitSpace(*space));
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
        push_text_line(glyphs, x, width, display, false, rows);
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
            push_text_line(content, x, width, false, part.end < glyphs.len(), rows);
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
                shrink += g.glue().1;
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
        push_text_line(&rest[..n], x, width, display, n < rest.len(), rows);
        rest = &rest[n..];
    }
    Ok(())
}

fn caption_rows(
    text: &[Glyph],
    x: f64,
    width: f64,
    rows: &mut Vec<Row>,
) -> Result<(), &'static str> {
    if !text.is_empty() && text.iter().map(Glyph::width).sum::<f64>() <= width {
        push_text_line(text, x, width, true, false, rows);
        Ok(())
    } else {
        wrap(text, x, width, false, rows)
    }
}

// Centered and hanging text uses natural word spaces. Break at the last
// fitting word, keeping an indivisible word together if it fits on a new line.
fn ragged_lines(glyphs: &[Glyph], width: f64) -> Vec<&[Glyph]> {
    let mut lines = Vec::new();
    let mut rest = glyphs;
    while let Some(start) = rest.iter().position(|g| g.c != ' ') {
        rest = &rest[start..];
        let mut advance = 0.;
        let mut space = None;
        let mut end = rest.len();
        for (n, g) in rest.iter().enumerate() {
            if g.c == ' ' {
                space = Some(n);
            }
            advance += g.width();
            if advance > width {
                end = space.unwrap_or(n.max(1));
                break;
            }
        }
        let part = &rest[..end];
        if let Some(last) = part.iter().rposition(|g| g.c != ' ') {
            lines.push(&part[..=last]);
        }
        rest = &rest[end..];
    }
    lines
}

fn text_leading(marks: &[Positioned], line_size: Option<f64>, fallback: f64, stretch: f64) -> f64 {
    if let Some(size) = line_size {
        return baseline_skip(size) * stretch;
    }
    let mut size = None;
    for m in marks {
        match m.mark {
            Mark::Shaped { style, .. } | Mark::Text { style, .. }
                if size.is_none_or(|s| s == style.size) =>
            {
                size = Some(style.size)
            }
            Mark::Anchor(_) | Mark::Note(_) | Mark::PageStyle(_) => (),
            _ => return fallback,
        }
    }
    size.map_or(fallback, |s| baseline_skip(s) * stretch)
}

// Interline glue depends on the actual ink on both sides of a baseline.
// A rule clears the preceding depth. Explicit vertical skips remain signed.
#[derive(Clone, Copy, Default)]
struct Cursor {
    used: f64,
    gap: f64,
    depth: Option<f64>,
}
impl Cursor {
    fn page_space(&mut self, space: VerticalSpace, topskip: f64) {
        if self.used == 0. {
            if !space.starred {
                return;
            }
            // A starred skip anchors a zero-height rule at the first baseline.
            self.used = topskip;
        }
        self.gap += space.amount;
    }
    // Table rows already include their struts and stack without interline glue.
    fn stacked_top(&self) -> f64 {
        (self.used + self.gap).max(0.)
    }
    fn next_top(&self, baseline: Option<f64>, leading: f64, topskip: f64) -> f64 {
        let glue = match (self.depth, baseline) {
            (Some(depth), Some(ascent)) => {
                let available = leading - depth - ascent;
                if available < -1e-8 {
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
    fn before_heading(&mut self, before: f64) {
        if self.used > 0. {
            self.gap = self.gap.max(before);
        }
    }
    fn place(&mut self, top: f64, height: f64, baseline: Option<f64>) {
        self.used = top + height;
        self.gap = 0.;
        self.depth = baseline.map(|b| height - b);
    }
}

enum Interline {
    Fixed(f64),
    Paragraph { normal: f64, stretch: f64 },
    Stacked,
}

fn pack(rows: Vec<Row>, leading: f64) -> (f64, Option<f64>, Page) {
    pack_rows(rows, Interline::Fixed(leading))
}

fn pack_rows(rows: Vec<Row>, interline: Interline) -> (f64, Option<f64>, Page) {
    let mut cursor = Cursor::default();
    // A top-aligned TeX box takes its reference point from the first node.
    // When it starts with vertical glue, that reference is the top of the box.
    let trailing_space: f64 = rows
        .iter()
        .rev()
        .take_while(|r| matches!(r, Row::ExplicitSpace(_) | Row::Gap(_)))
        .map(|r| match r {
            Row::ExplicitSpace(s) => s.amount,
            Row::Gap(g) if matches!(interline, Interline::Stacked) => *g,
            _ => 0.,
        })
        .sum();
    let starts_with_glue = matches!(rows.first(), Some(Row::Gap(_) | Row::ExplicitSpace(_)));
    let mut first = None;
    let mut marks = vec![];
    for row in rows {
        match row {
            Row::Heading { before, .. } => cursor.before_heading(before),
            Row::PageBreak { .. } => (),
            Row::Gap(g) => cursor.gap += g,
            Row::ExplicitSpace(s) => cursor.gap += s.amount,
            Row::Ink {
                height,
                baseline,
                marks: line,
                line_size,
            } => {
                let top = match interline {
                    Interline::Fixed(skip) => cursor.next_top(baseline, skip, 0.),
                    Interline::Paragraph { normal, stretch } => cursor.next_top(
                        baseline,
                        text_leading(&line, line_size, normal, stretch),
                        0.,
                    ),
                    Interline::Stacked => cursor.stacked_top(),
                };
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
    ((cursor.used + trailing_space).max(0.), first, marks)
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
            Block::Text(text, _) => math::MathBox::from_glyphs(text),
            Block::Table(columns, rows) => {
                let (width, mut rows) = table::layout(
                    columns,
                    rows,
                    a,
                    0.,
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::INFINITY,
                )?;
                let row = rows.pop().ok_or("empty rotated table")?;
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
    matches!(b, Block::Text(gs, _) if gs.iter().all(|g| matches!(g.c, ' ' | '\t')))
}
fn rows_for(
    blocks: &[Block],
    a: &Article,
    x: f64,
    width: f64,
    paragraph_gap: f64,
    page_height: f64,
) -> Result<Vec<Row>, &'static str> {
    rows_for_aligned(blocks, a, x, width, paragraph_gap, page_height, false)
}

fn center_rows(rows: &mut [Row], x: f64, width: f64) {
    for row in rows {
        if let Row::Ink { marks, .. } = row {
            let ink = marks.iter().filter(|m| {
                !matches!(m.mark, Mark::Anchor(_) | Mark::PageStyle(_) | Mark::Note(_))
            });
            let Some(left) = ink.clone().map(|m| m.x).reduce(f64::min) else {
                continue;
            };
            let right = ink
                .map(|m| {
                    m.x + match m.mark {
                        Mark::Circle { radius, .. } => 2. * radius,
                        Mark::PageStyle(_) | Mark::Anchor(_) | Mark::Note(_) => 0.,
                        Mark::Shaped { ref run, .. } => run.width,
                        Mark::Rectangle { width, .. } => width,
                        Mark::Text { width, .. }
                        | Mark::Delimiter { width, .. }
                        | Mark::Radical { width, .. }
                        | Mark::Rule { width, .. } => width,
                        Mark::Image { placement, .. } | Mark::Rotated { placement, .. } => {
                            placement.width
                        }
                    }
                })
                .fold(x, f64::max);
            let shift = x + (width - (right - left)).max(0.) / 2. - left;
            for m in marks {
                m.x += shift;
            }
        }
    }
}

fn rows_for_aligned(
    blocks: &[Block],
    a: &Article,
    x: f64,
    width: f64,
    paragraph_gap: f64,
    page_height: f64,
    centered: bool,
) -> Result<Vec<Row>, &'static str> {
    let mut heading_start = None;
    let mut heading_before_text = None;
    let mut rows = vec![];
    let mut i = 0;
    while i < blocks.len() {
        let block = &blocks[i];
        let start = rows.len();
        match block {
            Block::PageStyle(v) => rows.push(Row::Ink {
                line_size: None,
                height: 0.,
                baseline: None,
                marks: vec![Positioned {
                    x,
                    y: 0.,
                    mark: Mark::PageStyle(*v),
                }],
            }),
            Block::AuthorBreak => return Err("author separator outside a conference title"),
            Block::WideTitle(_) => return Err("conference title must precede the columns"),
            Block::Entry(id, text) => {
                let start = rows.len();
                let caption = matches!(
                    a.directory[*id].kind,
                    contents::Kind::Figures | contents::Kind::Tables
                );
                if caption {
                    caption_rows(text, x, width, &mut rows)?;
                } else {
                    wrap(text, x, width, false, &mut rows)?;
                }
                if let Some(Row::Ink { marks, .. }) = rows.get_mut(start) {
                    marks.push(Positioned {
                        x,
                        y: 0.,
                        mark: Mark::Anchor(*id),
                    });
                } else {
                    rows.push(Row::Ink {
                        line_size: None,
                        height: 0.,
                        baseline: None,
                        marks: vec![Positioned {
                            x,
                            y: 0.,
                            mark: Mark::Anchor(*id),
                        }],
                    });
                }
            }
            Block::Directory(kind, style) => {
                contents::directory_rows(a, *kind, *style, x, width, &mut rows)?;
            }
            Block::HeadingSkip(before) => {
                heading_start = Some(rows.len());
                rows.push(Row::Heading {
                    before: *before,
                    lines: 0,
                });
            }
            Block::HeadingEnd(after) => {
                let gap = if matches!(blocks.get(i + 1), Some(Block::HangingList { .. }))
                    && a.class.chapters()
                {
                    after - a.paragraph_gap()
                } else {
                    *after
                };
                rows.push(Row::Gap(gap));
                if let Some(start) = heading_start.take() {
                    let next = blocks[i + 1..]
                        .iter()
                        .find(|b| !matches!(b, Block::ExplicitSpace(_)));
                    if matches!(next, Some(Block::Text(..))) {
                        heading_before_text = Some(start);
                    }
                    let count = rows.len() - start - 1;
                    if let Row::Heading { lines, .. } = &mut rows[start] {
                        *lines = count;
                    }
                }
            }
            Block::ChapterStart => {
                let normal = a.font_size(r"\normalsize");
                rows.push(Row::Ink {
                    line_size: None,
                    height: normal,
                    baseline: Some(normal),
                    marks: vec![],
                });
                rows.push(Row::Gap(50. * 72. / 72.27 + a.paragraph_gap()));
            }
            Block::TitlePage(fields) => {
                let normal = a.font_size(r"\normalsize");
                let leading = baseline_skip(normal) * a.stretch;
                // The standard title page has one flexible skip above the
                // fields and two below (including the final page break).
                let prior = std::mem::take(&mut rows);
                let mut prior = prior.as_slice();
                while matches!(prior.first(), Some(Row::Gap(_))) {
                    prior = &prior[1..];
                }
                let (float_height, _, mut marks) = pack(prior.to_vec(), leading);
                let header = if prior.is_empty() {
                    0.
                } else {
                    float_height + 20. * 72. / 72.27
                };
                let title = rows_for(fields, a, x, width, 0., page_height)?;
                let (height, _, mut text) = pack_rows(
                    title,
                    Interline::Paragraph {
                        normal: leading,
                        stretch: a.stretch,
                    },
                );
                let first_leading =
                    text_leading(&text[..text.len().min(1)], None, leading, a.stretch);
                let first_ascent = text.first().map_or(0., |m| m.y);
                let fixed = header
                    + normal
                    + 60. * 72. / 72.27
                    + a.paragraph_gap()
                    + (first_leading - first_ascent).max(0.);
                let below = normal + leading;
                let top = fixed + ((page_height - fixed - height - below) / 3.).max(0.);
                for m in &mut text {
                    m.y += top;
                }
                marks.append(&mut text);
                marks.push(Positioned {
                    x,
                    y: 0.,
                    mark: Mark::PageStyle(false),
                });
                rows.push(Row::Ink {
                    line_size: None,
                    height: top + height,
                    baseline: None,
                    marks,
                });
            }
            Block::FloatPages(floats) => {
                if a.class == crate::article::Class::Conference {
                    return Err("float-only pages require single-column layout");
                }
                let leading = baseline_skip(a.font_size(r"\normalsize")) * a.stretch;
                let gap = 8. * 72. / 72.27;
                let mut group = Vec::new();
                let mut used = 0.;
                let emit = |group: &mut Vec<(f64, Page)>, used: f64, rows: &mut Vec<Row>| {
                    if group.is_empty() {
                        return;
                    }
                    let stretch = (page_height - used) / (2 * group.len()) as f64;
                    let mut y = stretch;
                    let mut marks = Vec::new();
                    for (h, mut part) in group.drain(..) {
                        for mark in &mut part {
                            mark.y += y;
                        }
                        marks.append(&mut part);
                        y += h + gap + 2. * stretch;
                    }
                    rows.push(Row::PageBreak { recto: false });
                    rows.push(Row::Ink {
                        height: page_height - stretch,
                        baseline: None,
                        marks,
                        line_size: None,
                    });
                    rows.push(Row::PageBreak { recto: false });
                };
                for block in floats {
                    let Block::Float { contents, .. } = block else {
                        unreachable!()
                    };
                    let inner = rows_for(contents, a, x, width, paragraph_gap, page_height)?;
                    if inner.iter().any(|r| matches!(r, Row::PageBreak { .. })) {
                        return Err("page break inside a page-only float");
                    }
                    let (h, _, marks) = pack(inner, leading);
                    if h > page_height {
                        return Err("float is too tall for a page");
                    }
                    if !group.is_empty() && used + gap + h > page_height {
                        emit(&mut group, used, &mut rows);
                        used = 0.;
                    }
                    if !group.is_empty() {
                        used += gap;
                    }
                    group.push((h, marks));
                    used += h;
                }
                emit(&mut group, used, &mut rows);
            }
            Block::Float {
                page_only: true, ..
            } => return Err("page-only floats require document-level placement"),
            Block::Float { contents, .. } => {
                let float_skip = if a.size >= 12. { 14. } else { 12. } * 72. / 72.27;
                let inner = rows_for(contents, a, x, width, paragraph_gap, page_height)?;
                let (height, baseline, marks) = pack(
                    inner.clone(),
                    baseline_skip(a.font_size(r"\normalsize")) * a.stretch,
                );
                rows.push(Row::Gap(float_skip));
                if height > page_height || inner.iter().any(|r| matches!(r, Row::PageBreak { .. }))
                {
                    rows.extend(inner);
                } else {
                    rows.push(Row::Ink {
                        line_size: None,
                        height,
                        baseline,
                        marks,
                    });
                }
                rows.push(Row::Gap(float_skip));
            }
            Block::Numbering(_) | Block::Geometry(_) => {
                return Err("unexpected nested page geometry")
            }
            Block::ClearPage { recto } | Block::PageBreak { recto } => {
                rows.push(Row::PageBreak { recto: *recto })
            }
            Block::ParagraphBreak => {
                let next = blocks[i + 1..]
                    .iter()
                    .find(|b| !matches!(b, Block::ExplicitSpace(_)));
                if matches!(next, Some(Block::Text(..))) {
                    rows.push(Row::Gap(paragraph_gap));
                }
            }
            Block::Gap(g) => rows.push(Row::Gap(*g)),
            Block::ExplicitSpace(s) => rows.push(Row::ExplicitSpace(*s)),
            Block::Rule(h, color) => rows.push(Row::Ink {
                line_size: None,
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
            Block::Listing {
                lines,
                style,
                numbers,
                frame,
            } => rows.extend(listing::rows(
                lines,
                *style,
                a.font_size(r"\tiny"),
                a.stretch,
                *numbers,
                *frame,
                (x, width),
            )),
            Block::Bibliography => return Err("unresolved bibliography"),
            Block::Item(..) => return Err("unexpected list item"),
            Block::Equations(equations) => equations.display(x, width, &mut rows)?,
            Block::Display(gs) => {
                rows.push(Row::Gap(4.));
                wrap(gs, x, width, true, &mut rows)?;
                rows.push(Row::Gap(4.));
            }
            Block::Text(gs, size) if !is_fill(&blocks[i]) => {
                let start = rows.len();
                if centered {
                    for part in ragged_lines(gs, width) {
                        push_text_line(part, x, width, false, false, &mut rows);
                    }
                } else {
                    wrap(gs, x, width, false, &mut rows)?;
                }
                if let Some(index) = heading_before_text.take() {
                    if let Some((offset, _)) = rows[start..]
                        .iter()
                        .enumerate()
                        .filter(|(_, row)| matches!(row, Row::Ink { .. }))
                        .nth(1)
                    {
                        if let Row::Heading { lines, .. } = &mut rows[index] {
                            // Keep the first pair of lines of a paragraph after a heading.
                            *lines = start - index - 1 + offset;
                        }
                    }
                }
                for row in &mut rows[start..] {
                    if let Row::Ink { line_size, .. } = row {
                        *line_size = *size;
                    }
                }
            }
            Block::Text(..) => (),
            Block::HangingList { entries, style } => {
                let indent = style.em();
                // The first line projects into the list margin. Subsequent
                // lines use the narrower measure, even after a page break.
                for (n, entry) in entries.iter().enumerate() {
                    if n > 0 {
                        rows.push(Row::Gap((a.size - 2.) * 72. / 72.27));
                    }
                    let mut text = Vec::with_capacity(entry.len() + 1);
                    text.push(Glyph::kern(-indent, *style));
                    text.extend_from_slice(entry);
                    wrap(&text, x + indent, width - indent, false, &mut rows)?;
                }
            }
            Block::List(contents) => {
                let start = contents
                    .iter()
                    .position(|b| matches!(b, Block::Item(..)))
                    .unwrap_or(contents.len());
                let before = &contents[..start];
                if before.iter().any(|b| {
                    !matches!(
                        b,
                        Block::Gap(_)
                            | Block::ExplicitSpace(_)
                            | Block::Rule(..)
                            | Block::ParagraphBreak
                    )
                }) {
                    return Err("expected \\item at start of list");
                }
                rows.extend(rows_for(before, a, x, width, paragraph_gap, page_height)?);
                let contents = &contents[start..];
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
                let column = (a.page.text_width() - contents::COLUMN_GAP) / 2.;
                let conference_column =
                    a.class == crate::article::Class::Conference && (width - column).abs() < 1e-8;
                let text = if conference_column {
                    a.page.text_width()
                } else {
                    width
                };
                let placement = size.place(&a.images.items[*id], width, text)?;
                let inset = if size.framed { 3.4 } else { 0. };
                // A half-text-width figure can extend into its share of the column gutter.
                let available = width
                    + if conference_column {
                        contents::COLUMN_GAP / 2.
                    } else {
                        0.
                    };
                if placement.width + 2. * inset > available + 1e-8 {
                    return Err("image exceeds the available width");
                }
                let x = x + size.alignment * (width - placement.width - 2. * inset);
                let height = placement.height + 2. * inset;
                let mut marks = vec![Positioned {
                    x: x + inset,
                    y: placement.height + inset,
                    mark: Mark::Image { id: *id, placement },
                }];
                if size.framed {
                    marks.push(Positioned {
                        x: x + 0.2,
                        y: height - 0.2,
                        mark: Mark::Rectangle {
                            width: placement.width + 2. * inset - 0.4,
                            height: height - 0.4,
                            stroke: true,
                        },
                    });
                }
                rows.push(Row::Ink {
                    line_size: None,
                    height,
                    baseline: Some(height - placement.depth - inset),
                    marks,
                });
            }
            Block::Table(columns, contents) => {
                if matches!(contents.first(), Some(TableRow::Rule { .. }))
                    && i > 0
                    && matches!(&blocks[i - 1], Block::Text(..))
                {
                    rows.push(Row::Gap(0.5 * a.font_size(r"\normalsize")));
                }
                rows.extend(
                    table::layout(columns, contents, a, x, width, page_height, page_height)?.1,
                );
                if matches!(contents.last(), Some(TableRow::Rule { .. }))
                    && matches!(blocks.get(i + 1), Some(Block::Text(..)))
                {
                    rows.push(Row::Gap(0.5 * a.font_size(r"\normalsize")));
                }
            }
            Block::Quote(contents) => {
                let inset = (2. * a.font_size(r"\normalsize")).min(width * 0.15);
                rows.push(Row::Gap(paragraph_gap));
                rows.extend(rows_for(
                    contents,
                    a,
                    x + inset,
                    width - 2. * inset,
                    paragraph_gap,
                    page_height,
                )?);
                rows.push(Row::Gap(paragraph_gap));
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
            Block::FixedBox(extent, center, contents) => {
                let inner = extent.points(width);
                let left = if *center { x + (width - inner) / 2. } else { x };
                rows.extend(rows_for(
                    contents,
                    a,
                    left,
                    inner,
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
                rows.extend(rows_for_aligned(
                    contents,
                    a,
                    x,
                    width,
                    paragraph_gap,
                    page_height,
                    true,
                )?);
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
                    line_size: None,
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
                    line_size: None,
                    height,
                    baseline,
                    marks,
                });
            }
        }
        if centered && !matches!(block, Block::Listing { .. } | Block::Center(_)) {
            center_rows(&mut rows[start..], x, width);
        }
        i += 1;
    }
    Ok(rows)
}

/// Move page-only floats after the text but before a clear-page or section boundary.
pub fn place_page_floats(blocks: Vec<Block>) -> Vec<Block> {
    if !blocks.iter().any(|b| {
        matches!(
            b,
            Block::Float {
                page_only: true,
                ..
            }
        )
    }) {
        return blocks;
    }
    let mut placed = Vec::with_capacity(blocks.len());
    let mut queue = Vec::new();
    let flush = |placed: &mut Vec<Block>, queue: &mut Vec<Block>| {
        if !queue.is_empty() {
            placed.push(Block::FloatPages(std::mem::take(queue)));
        }
    };
    for block in blocks {
        match block {
            Block::Float {
                page_only: true, ..
            } => queue.push(block),
            Block::ClearPage { .. }
            | Block::Geometry(_)
            | Block::Numbering(_)
            | Block::TitlePage(_) => {
                flush(&mut placed, &mut queue);
                placed.push(block);
            }
            _ => placed.push(block),
        }
    }
    flush(&mut placed, &mut queue);
    placed
}

fn paginate(a: &Article) -> Result<(Vec<Page>, Vec<String>), &'static str> {
    if a.class == crate::article::Class::Conference {
        return contents::conference(a);
    }
    let mut labels = Vec::new();
    let mut numbering = contents::Numbering::Arabic;
    let mut origin = 0;
    let mut pages = Vec::new();
    let mut geometry = a.page;
    let mut rest = &a.blocks[..];
    while let Some(index) = rest.iter().position(|b| {
        matches!(
            b,
            Block::Geometry(_) | Block::Numbering(_) | Block::TitlePage(_)
        )
    }) {
        if matches!(rest[index], Block::TitlePage(_)) {
            // Top floats preceding a title belong on that page. Finish any
            // preceding body material before laying out the cover.
            let start = rest[..index]
                .iter()
                .rposition(|b| !matches!(b, Block::Float { top: true, .. } | Block::ParagraphBreak))
                .map_or(0, |n| n + 1);
            typeset_section(
                &rest[..start],
                a,
                geometry,
                &mut pages,
                false,
                &mut labels,
                numbering,
                origin,
            )?;
            origin = pages.len();
            typeset_section(
                &rest[start..=index],
                a,
                geometry,
                &mut pages,
                false,
                &mut labels,
                numbering,
                origin,
            )?;
            if !a.two_sided {
                origin = pages.len();
            }
            rest = &rest[index + 1..];
            continue;
        }
        typeset_section(
            &rest[..index],
            a,
            geometry,
            &mut pages,
            false,
            &mut labels,
            numbering,
            origin,
        )?;
        match rest[index] {
            Block::Geometry(next) => geometry = next,
            Block::Numbering(next) => {
                numbering = next;
                origin = pages.len();
            }
            _ => unreachable!(),
        }
        rest = &rest[index + 1..];
    }
    typeset_section(
        rest,
        a,
        geometry,
        &mut pages,
        true,
        &mut labels,
        numbering,
        origin,
    )?;
    Ok((pages, labels))
}

// Measure the heading together with the opening lines or box that follows it.
fn heading_fits(
    mut cursor: Cursor,
    rows: &[Row],
    mut lines: usize,
    available: f64,
    leading: f64,
    stretch: f64,
    topskip: f64,
) -> bool {
    for (i, row) in rows.iter().enumerate() {
        match row {
            Row::PageBreak { .. } => break,
            Row::Heading {
                before,
                lines: count,
            } => {
                cursor.before_heading(*before);
                lines = i + 1 + count;
            }
            Row::Gap(g) => cursor.gap += g,
            Row::ExplicitSpace(s) => cursor.page_space(*s, topskip),
            Row::Ink {
                height,
                baseline,
                marks,
                line_size,
            } if *height > 0. => {
                let top = cursor.next_top(
                    *baseline,
                    text_leading(marks, *line_size, leading, stretch),
                    topskip,
                );
                cursor.place(top, *height, *baseline);
                if cursor.used > available {
                    return false;
                }
                if i >= lines {
                    break;
                }
            }
            Row::Ink { .. } => (),
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn typeset_section(
    blocks: &[Block],
    a: &Article,
    geometry: crate::article::Geometry,
    pages: &mut Vec<Page>,
    last: bool,
    labels: &mut Vec<String>,
    numbering: contents::Numbering,
    origin: usize,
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
    let mut pending = Vec::new();
    let mut note_height = 0.;
    let mut note_marks = Vec::<Positioned>::new();
    let close_page =
        |pages: &mut Vec<Page>, page: &mut Page, notes: &mut Vec<Positioned>, used: &mut f64| {
            let shift = horizontal_shift(pages.len());
            if *used > 0. {
                page.push(Positioned {
                    x: geometry.left + shift,
                    y: geometry.bottom + *used - 3.,
                    mark: Mark::Rule {
                        width: geometry.text_width() * 0.4,
                        thickness: 0.4,
                        color: None,
                    },
                });
            }
            for mut m in notes.drain(..) {
                m.x += shift;
                m.y = geometry.bottom + *used - m.y;
                page.push(m);
            }
            *used = 0.;
            pages.push(std::mem::take(page));
        };
    let mut rest = blocks;
    let mut prepared = Vec::new().into_iter();
    loop {
        let Some(row) = prepared.next() else {
            if rest.is_empty() {
                break;
            }
            if let Block::Table(cols, body) = &rest[0] {
                if cols.long {
                    let available = (height - cursor.used - cursor.gap - note_height).min(height);
                    let (_, chunks) = table::layout(
                        cols,
                        body,
                        a,
                        geometry.left,
                        geometry.text_width(),
                        height,
                        available,
                    )?;
                    prepared = chunks.into_iter();
                    rest = &rest[1..];
                    continue;
                }
            }
            let count = rest
                .iter()
                .position(|b| matches!(b, Block::Table(cols, _) if cols.long))
                .unwrap_or(rest.len());
            prepared = rows_for(
                &rest[..count],
                a,
                geometry.left,
                geometry.text_width(),
                a.paragraph_gap(),
                height,
            )?
            .into_iter();
            rest = &rest[count..];
            continue;
        };
        match row {
            Row::Heading { before, lines } => {
                cursor.before_heading(before);
                if !page.is_empty()
                    && !heading_fits(
                        cursor,
                        prepared.as_slice(),
                        lines,
                        height - note_height,
                        leading,
                        a.stretch,
                        topskip,
                    )
                {
                    close_page(pages, &mut page, &mut note_marks, &mut note_height);
                    cursor = Cursor::default();
                }
            }
            Row::PageBreak { recto } => {
                if !page.is_empty() {
                    close_page(pages, &mut page, &mut note_marks, &mut note_height);
                }
                if recto && !pages.len().is_multiple_of(2) {
                    pages.push(Vec::new());
                }
                cursor = Cursor::default();
            }
            Row::Gap(g) => cursor.gap += g,
            Row::ExplicitSpace(s) => cursor.page_space(s, topskip),
            Row::Ink {
                height: h,
                baseline,
                line_size,
                marks,
            } => {
                if h == 0.
                    && marks
                        .iter()
                        .all(|m| matches!(m.mark, Mark::Anchor(_) | Mark::PageStyle(_)))
                {
                    if page.is_empty() {
                        pending.extend(marks);
                    } else {
                        page.extend(marks);
                    }
                    continue;
                }
                if h > height {
                    return Err("block is too tall for a page");
                }
                let mut extra = 0.;
                let mut incoming = Vec::new();
                for mark in &marks {
                    if let Mark::Note(id) = mark.mark {
                        let rows = rows_for(
                            &a.footnotes[id],
                            a,
                            geometry.left,
                            geometry.text_width(),
                            0.,
                            height,
                        )?;
                        let (h, _, mut foot) = pack(rows, a.font_size(r"\footnotesize") * 1.2);
                        extra += 3.;
                        for m in &mut foot {
                            m.y += extra;
                        }
                        extra += h;
                        incoming.extend(foot);
                    }
                }
                let leading = text_leading(&marks, line_size, leading, a.stretch);
                let mut top = cursor.next_top(baseline, leading, topskip);
                if !page.is_empty()
                    && top
                        + h
                        + note_height
                        + extra
                        + if !incoming.is_empty() && note_height == 0. {
                            6.
                        } else {
                            0.
                        }
                        > height
                {
                    close_page(pages, &mut page, &mut note_marks, &mut note_height);
                    cursor = Cursor::default();
                    top = cursor.next_top(baseline, leading, topskip);
                }
                if !incoming.is_empty() && note_height == 0. {
                    note_height = 6.;
                }
                for mut m in incoming {
                    m.y += note_height;
                    note_marks.push(m);
                }
                note_height += extra;
                if top + h + note_height > height {
                    return Err("block is too tall for a page");
                }
                page.append(&mut pending);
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
    if page.is_empty() && !pages.is_empty() {
        pages.last_mut().unwrap().append(&mut pending);
    } else {
        page.append(&mut pending);
    }
    if !page.is_empty() || (last && pages.is_empty()) {
        close_page(pages, &mut page, &mut note_marks, &mut note_height);
    }
    labels.extend((first_page..pages.len()).map(|i| numbering.format(i + 1 - origin)));
    {
        let style = Style {
            latin_modern: a.latin_modern,
            face: Face::Roman,
            size: topskip,
            color: None,
            link: None,
        };
        for (i, page) in pages.iter_mut().enumerate().skip(first_page) {
            let mut visible = a.number_pages;
            page.retain(|m| {
                if let Mark::PageStyle(v) = m.mark {
                    visible = v;
                    false
                } else {
                    true
                }
            });
            if !visible {
                continue;
            }
            let text = labels[i].clone();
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
