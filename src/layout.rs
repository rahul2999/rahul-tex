use crate::{article::Article, widths};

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
    pub face: Face,
    pub size: f64,
    pub link: Option<usize>,
}
#[derive(Clone, Copy)]
pub struct Glyph {
    pub c: char,
    pub style: Style,
    pub raised: bool,
}
pub fn icon(c: char) -> bool {
    matches!(c, '🌐' | 'ⓘ' | '✉' | '☎')
}
impl Glyph {
    pub fn new(c: char, style: Style) -> Self {
        Self {
            c,
            style,
            raised: false,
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
        Self::new(c, style)
    }
    fn size(self) -> f64 {
        self.style.size * if self.raised { 0.7 } else { 1. }
    }
    fn width(self) -> f64 {
        let units = match self.c {
            '\t' => 0,
            '•' => 350,
            '’' => 333,
            '≥' => 549,
            c if icon(c) => 1000,
            c => {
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
    Ink { height: f64, marks: Page },
}
fn line(glyphs: &[Glyph], x: f64, width: f64, stretch: f64, centered: bool) -> Row {
    let natural: f64 = glyphs.iter().map(|g| g.width()).sum();
    let fills = glyphs.iter().filter(|g| g.c == '\t').count();
    let extra = (width - natural).max(0.);
    let glue = extra / fills.max(1) as f64;
    let mut x = x + if centered { extra / 2. } else { 0. };
    let size = glyphs.iter().map(|g| g.style.size).fold(0., f64::max);
    let baseline = size * 0.83;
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
            },
        });
        x += advance;
    }
    Row::Ink {
        height: size * (1.24 * stretch).max(1.04),
        marks,
    }
}

fn wrap(
    glyphs: &[Glyph],
    x: f64,
    width: f64,
    stretch: f64,
    display: bool,
    rows: &mut Vec<Row>,
) -> Result<(), &'static str> {
    if width < 12. {
        return Err("text area is too narrow");
    }
    let mut rest = glyphs;
    while let Some(start) = rest.iter().position(|g| g.c != ' ') {
        rest = &rest[start..];
        let mut measured = 0.;
        let mut last_space = None;
        let mut n = rest.len();
        for (idx, g) in rest.iter().enumerate() {
            if g.c == ' ' {
                last_space = Some(idx);
            }
            measured += g.width();
            if measured > width {
                if display {
                    return Err("display equation is too wide for a page");
                }
                n = last_space.unwrap_or(idx);
                if n == 0 {
                    return Err("glyph is too wide for the text area");
                }
                break;
            }
        }
        rows.push(line(&rest[..n], x, width, stretch, display));
        rest = &rest[n..];
    }
    Ok(())
}

fn pack(rows: Vec<Row>) -> (f64, Page) {
    let mut y = 0.;
    let mut marks = vec![];
    let mut gap: f64 = 0.;
    for row in rows {
        match row {
            Row::Gap(g) => gap += g,
            Row::Ink {
                height,
                marks: line,
            } => {
                y += gap.max(0.);
                gap = 0.;
                marks.extend(line.into_iter().map(|mut m| {
                    m.y += y;
                    m
                }));
                y += height;
            }
        }
    }
    (y + gap.max(0.), marks)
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
                wrap(gs, x, width, a.stretch, true, &mut rows)?;
                rows.push(Row::Gap(4.));
            }
            Block::Text(gs) if !is_fill(&blocks[i]) => {
                wrap(gs, x, width, a.stretch, false, &mut rows)?
            }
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
                            size: a.size,
                            face: Face::Roman,
                            link: None,
                        };
                        let y = marks.first().map_or(a.size * 0.83, |m| m.y);
                        marks.insert(
                            0,
                            Positioned {
                                x: x + a.list_indent - a.size * 0.85,
                                y,
                                mark: Mark::Text {
                                    style,
                                    text: "•".into(),
                                    width: a.size * 0.35,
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
                let (mut height, mut marks) =
                    pack(rows_for(contents, a, x, left_width, paragraph_gap)?);
                if blocks.get(i + 1).is_some_and(is_fill) {
                    if let Some(Block::Mini(right_frac, right)) = blocks.get(i + 2) {
                        if frac + right_frac <= 1.000001 {
                            let right_width = width * right_frac;
                            let (h, m) = pack(rows_for(
                                right,
                                a,
                                x + width - right_width,
                                right_width,
                                paragraph_gap,
                            )?);
                            height = height.max(h);
                            marks.extend(m);
                            i += 2;
                        }
                    }
                }
                rows.push(Row::Ink { height, marks });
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
    let mut used = 0.;
    let mut gap: f64 = 0.;
    for row in rows_for(&a.blocks, a, a.left, a.width - a.left - a.right, 8.)? {
        match row {
            Row::Gap(g) => gap += g,
            Row::Ink { height: h, marks } => {
                if h > height {
                    return Err("block is too tall for a page");
                }
                if !page.is_empty() && used + gap.max(0.) + h > height {
                    pages.push(std::mem::take(&mut page));
                    used = 0.;
                    gap = 0.;
                }
                used += gap.max(0.);
                gap = 0.;
                for mut m in marks {
                    m.y = a.height - a.top - used - m.y;
                    page.push(m);
                }
                used += h;
            }
        }
    }
    pages.push(page);
    Ok(pages)
}
