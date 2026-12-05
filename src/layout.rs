use crate::widths;

const PAGE_WIDTH: f64 = 612.0;
const MARGIN: f64 = 72.0;
const MEASURE: f64 = PAGE_WIDTH - 2.0 * MARGIN;
const FIRST_BASELINE: f64 = 710.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Face {
    Roman,
    Bold,
    Italic,
    Mono,
}

#[derive(Clone, Copy)]
pub struct Glyph {
    pub c: char,
    face: Face,
    pub raised: bool,
}

impl Glyph {
    pub fn new(c: char, face: Face) -> Self {
        Self {
            c,
            face,
            raised: false,
        }
    }
    pub fn math(c: char) -> Self {
        Self::new(
            c,
            if c.is_ascii_alphabetic() {
                Face::Italic
            } else {
                Face::Roman
            },
        )
    }
    fn size(self, base: f64) -> f64 {
        if self.raised {
            base * 0.7
        } else {
            base
        }
    }
    fn width(self, base: f64) -> f64 {
        let i = self.c as usize - 32;
        let units = match self.face {
            Face::Roman => widths::ROMAN[i],
            Face::Bold => widths::BOLD[i],
            Face::Italic => widths::ITALIC[i],
            Face::Mono => 600,
        };
        f64::from(units) * self.size(base) / 1000.0
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Paragraph,
    Heading,
    Display,
}
pub struct Block {
    pub kind: Kind,
    pub glyphs: Vec<Glyph>,
}
pub struct Run {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub face: Face,
    pub text: String,
}
pub type Page = Vec<Run>;

fn draw_line(page: &mut Page, line: &[Glyph], mut x: f64, y: f64, size: f64) {
    let mut glyphs = line.iter().copied().peekable();
    while let Some(first) = glyphs.next() {
        let start = x;
        let mut text = String::from(first.c);
        x += first.width(size);
        while let Some(g) = glyphs.next_if(|g| g.face == first.face && g.raised == first.raised) {
            text.push(g.c);
            x += g.width(size);
        }
        page.push(Run {
            x: start,
            y: if first.raised { y + size * 0.45 } else { y },
            size: first.size(size),
            face: first.face,
            text,
        });
    }
}

// Prefer the last inter-word space that fits. Split a word only when it spans an entire line.
fn line_length(glyphs: &[Glyph], size: f64) -> usize {
    let mut width = 0.0;
    let mut space = None;
    for (i, glyph) in glyphs.iter().enumerate() {
        if glyph.c == ' ' {
            space = Some(i);
        }
        width += glyph.width(size);
        if width > MEASURE {
            return space.unwrap_or(i);
        }
    }
    glyphs.len()
}

pub fn typeset(blocks: &[Block]) -> Result<Vec<Page>, &'static str> {
    let mut pages = Vec::new();
    let mut page = Page::new();
    let mut y = FIRST_BASELINE;
    for block in blocks {
        let (size, leading) = match block.kind {
            Kind::Heading => (20.0, 28.0),
            Kind::Paragraph => (12.0, 16.0),
            Kind::Display => (15.0, 22.0),
        };
        let mut remaining = block.glyphs.as_slice();
        while let Some(start) = remaining.iter().position(|g| g.c != ' ') {
            remaining = &remaining[start..];
            let n = line_length(remaining, size);
            if matches!(block.kind, Kind::Display) && n < remaining.len() {
                return Err("display equation is too wide for a page");
            }
            if y < MARGIN {
                pages.push(std::mem::take(&mut page));
                y = FIRST_BASELINE;
            }
            let line = &remaining[..n];
            let x = if matches!(block.kind, Kind::Display) {
                (PAGE_WIDTH - line.iter().map(|g| g.width(size)).sum::<f64>()) / 2.0
            } else {
                MARGIN
            };
            draw_line(&mut page, line, x, y, size);
            remaining = &remaining[n..];
            y -= leading;
        }
        y -= 8.0;
    }
    pages.push(page);
    Ok(pages)
}
