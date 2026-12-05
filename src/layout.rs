use crate::{article::Article, widths};
mod breaks;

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
    pub latin_modern: bool,
    pub face: Face,
    pub size: f64,
    pub link: Option<usize>,
}
#[derive(Clone, Copy)]
pub struct Glyph {
    pub c: char,
    pub style: Style,
    pub raised: bool,
    in_math: bool,
}
pub fn icon(c: char) -> bool {
    crate::icons::lookup(c).is_some()
}
impl Glyph {
    pub fn new(c: char, style: Style) -> Self {
        Self {
            c,
            style,
            raised: false,
            in_math: false,
        }
    }
    pub fn math(c: char, mut style: Style) -> Self {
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
    fn size(self) -> f64 {
        self.style.size * if self.raised { 0.7 } else { 1. }
    }
    fn vertical_bounds(self) -> (f64, f64) {
        let (above, below) = match (self.c, crate::fonts::latin_modern(self.style)) {
            ('\t' | ' ', _) => (0, 0),
            (c, _) if icon(c) => (750, 100),
            ('≥', _) => (650, 0),
            (c, Some(font)) => {
                let i = crate::fonts::Font::index(c);
                (font.above[i], font.below[i])
            }
            (c, None) => (700, if "gjpqy()".contains(c) { 210 } else { 0 }),
        };
        let rise = if self.raised {
            self.style.size * 0.45
        } else {
            0.
        };
        (
            f64::from(above) * self.size() / 1000. + rise,
            (f64::from(below) * self.size() / 1000. - rise).max(0.),
        )
    }
    fn width(self) -> f64 {
        if let Some(icon) = crate::icons::lookup(self.c) {
            return icon.width * self.size() / 512.;
        }
        let units = match (self.c, crate::fonts::latin_modern(self.style)) {
            ('\t', _) => 0,
            ('≥', _) => 549,
            (c, Some(font)) => font.widths[crate::fonts::Font::index(c)],
            ('•', None) => 350,
            ('’', None) => 333,
            (c, None) => {
                let i = c as usize - 32;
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
        f64::from(units) * self.size() / 1000.
    }
}

pub enum Block {
    Text(Vec<Glyph>),
    Display(Vec<Glyph>),
    ParagraphBreak,
    Gap(f64),
    Rule(f64),
    List(Vec<Block>),
    Item,
    Mini(f64, Vec<Block>),
}
pub enum Mark {
    Text {
        style: Style,
        text: String,
        width: f64,
        word_spacing: f64,
    },
    Rule {
        width: f64,
        thickness: f64,
    },
}
pub struct Positioned {
    pub x: f64,
    pub y: f64,
    pub mark: Mark,
}
pub type Page = Vec<Positioned>;

// Coordinates inside a row are measured from its top edge, positive downwards.
enum Row {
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
    let mut glyphs = glyphs.iter().copied().peekable();
    while let Some(g) = glyphs.next() {
        if g.c == '\t' {
            x += glue;
            continue;
        }
        let mut text = String::from(g.c);
        let mut advance = g.width();
        if !icon(g.c) {
            while let Some(next) = glyphs.next_if(|n| {
                n.style == g.style && n.raised == g.raised && n.c != '\t' && !icon(n.c)
            }) {
                text.push(next.c);
                advance += next.width();
            }
        }
        advance += word_spacing * text.bytes().filter(|&c| c == b' ').count() as f64;
        let style = Style {
            size: g.size(),
            ..g.style
        };
        let y = baseline - if g.raised { g.style.size * 0.45 } else { 0. };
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

fn is_fill(b: &Block) -> bool {
    matches!(b, Block::Text(gs) if gs.iter().all(|g| matches!(g.c, ' ' | '\t')))
}
fn rows_for(
    blocks: &[Block],
    a: &Article,
    x: f64,
    width: f64,
    paragraph_gap: f64,
) -> Result<Vec<Row>, &'static str> {
    let mut rows = vec![];
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i] {
            Block::ParagraphBreak => {
                if matches!(blocks.get(i + 1), Some(Block::Text(_))) {
                    rows.push(Row::Gap(paragraph_gap));
                }
            }
            Block::Gap(g) => rows.push(Row::Gap(*g)),
            Block::Rule(h) => rows.push(Row::Ink {
                height: *h,
                baseline: None,
                marks: vec![Positioned {
                    x,
                    y: h / 2.,
                    mark: Mark::Rule {
                        width,
                        thickness: *h,
                    },
                }],
            }),
            Block::Item => return Err("unexpected list item"),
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
                    .position(|b| matches!(b, Block::Item))
                    .unwrap_or(contents.len());
                if start != 0 {
                    return Err("expected \\item at start of itemize");
                }
                rows.push(Row::Gap(a.list_gap + a.partopsep));
                for (idx, item) in contents
                    .split(|b| matches!(b, Block::Item))
                    .skip(1)
                    .enumerate()
                {
                    if idx > 0 {
                        rows.push(Row::Gap(a.item_gap));
                    }
                    let mut body =
                        rows_for(item, a, x + a.list_indent, width - a.list_indent, a.parsep)?;
                    if let Some(Row::Ink { marks, .. }) =
                        body.iter_mut().find(|r| matches!(r, Row::Ink { .. }))
                    {
                        let style = Style {
                            size: a.font_size("\\normalsize"),
                            latin_modern: a.latin_modern,
                            face: Face::Roman,
                            link: None,
                        };
                        let y = marks.first().map_or(a.size * 0.83, |m| m.y);
                        marks.insert(
                            0,
                            Positioned {
                                x: x + a.list_indent - a.font_size("\\normalsize") * 1.28,
                                y,
                                mark: Mark::Text {
                                    style,
                                    text: "•".into(),
                                    width: a.size * 0.5,
                                    word_spacing: 0.,
                                },
                            },
                        );
                    }
                    rows.extend(body);
                }
                rows.push(Row::Gap(a.list_gap));
            }
            Block::Mini(frac, contents) => {
                let left_width = width * frac;
                let leading = baseline_skip(a.font_size("\\normalsize")) * a.stretch;
                let (mut height, mut baseline, mut marks) = pack(
                    rows_for(contents, a, x, left_width, paragraph_gap)?,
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
    let height = a.height - a.top - a.bottom;
    let mut pages = vec![];
    let mut page = vec![];
    let mut cursor = Cursor::default();
    let topskip = a.font_size("\\normalsize");
    let leading = baseline_skip(topskip) * a.stretch;
    for row in rows_for(&a.blocks, a, a.left, a.width - a.left - a.right, 0.)? {
        match row {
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
                for mut m in marks {
                    m.y = a.height - a.top - top - m.y;
                    page.push(m);
                }
                cursor.place(top, h, baseline);
            }
        }
    }
    pages.push(page);
    Ok(pages)
}
