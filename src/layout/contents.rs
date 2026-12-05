//! Resolve contents and caption lists against the final pagination.
use super::{paginate, Article, Block, Glyph, Mark, Page, Style};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Contents,
    Figures,
    Tables,
    Bookmark,
}
impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Contents => "Contents",
            Self::Figures => "List of Figures",
            Self::Tables => "List of Tables",
            Self::Bookmark => "Bookmark",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Numbering {
    Arabic,
    Roman,
    UpperRoman,
}
impl Numbering {
    pub fn format(self, n: usize) -> String {
        if matches!(self, Self::Arabic) {
            return n.to_string();
        }
        let mut value = n;
        let mut result = String::new();
        for (v, s) in [
            (1000, "M"),
            (900, "CM"),
            (500, "D"),
            (400, "CD"),
            (100, "C"),
            (90, "XC"),
            (50, "L"),
            (40, "XL"),
            (10, "X"),
            (9, "IX"),
            (5, "V"),
            (4, "IV"),
            (1, "I"),
        ] {
            while value >= v {
                value -= v;
                result.push_str(s);
            }
        }
        if matches!(self, Self::Roman) {
            result.make_ascii_lowercase();
        }
        result
    }
}

pub struct Entry {
    pub kind: Kind,
    pub physical: usize,
    pub link: Option<usize>,
    pub link_page: bool,
    pub prefix: String,
    pub title: String,
    pub page: String,
}
impl Entry {
    pub fn line(&self, style: Style) -> Vec<Glyph> {
        let linked = Style {
            link: self.link,
            ..style
        };
        let mut line: Vec<_> = format!("{}{}", self.prefix, self.title)
            .chars()
            .map(|c| Glyph::new(c, if self.link_page { style } else { linked }))
            .collect();
        line.push(Glyph::new('\t', style));
        line.extend(
            self.page
                .chars()
                .map(|c| Glyph::new(c, if self.link_page { linked } else { style })),
        );
        line
    }
}

pub fn typeset(article: &mut Article) -> Result<Vec<Page>, &'static str> {
    fn set_title(entry: &mut Entry, text: &[Glyph]) {
        if !entry.title.is_empty() {
            return;
        }
        for glyph in text {
            if let Some(formula) = &glyph.formula {
                for mark in &formula.marks {
                    if let Mark::Text { text, .. } = &mark.mark {
                        entry.title.push_str(text);
                    }
                }
            } else {
                entry.title.push(glyph.c);
            }
        }
    }
    fn titles(blocks: &[Block], entries: &mut [Entry]) {
        for block in blocks {
            match block {
                Block::Entry(id, text) => set_title(&mut entries[*id], text),
                Block::Table(_, rows) => {
                    for row in rows {
                        if let super::TableRow::Caption(id, text) = row {
                            set_title(&mut entries[*id], text);
                        }
                    }
                }
                Block::FixedBox(_, _, b)
                | Block::WideTitle(b)
                | Block::Center(b)
                | Block::Float(b)
                | Block::List(b)
                | Block::Mini(_, b)
                | Block::Frame(b)
                | Block::LetterIndent(b) => titles(b, entries),
                _ => (),
            }
        }
    }
    titles(&article.blocks, &mut article.directory);
    for _ in 0..8 {
        let (mut pages, labels) = paginate(article)?;
        let mut changed = false;
        for (physical, (page, label)) in pages.iter_mut().zip(labels).enumerate() {
            page.retain(|mark| {
                if let Mark::Anchor(id) = mark.mark {
                    let item = &mut article.directory[id];
                    item.physical = physical;
                    if item.page != label {
                        item.page = label.clone();
                        changed = true;
                    }
                    false
                } else {
                    true
                }
            });
        }
        if !changed
            || !article
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Directory(..)))
        {
            return Ok(pages);
        }
    }
    Err("contents page numbers did not converge")
}

pub(super) const COLUMN_GAP: f64 = 18.;

pub(super) fn conference(a: &Article) -> Result<(Vec<Page>, Vec<String>), &'static str> {
    use super::{pack, rows_for, Cursor, Row};
    let geo = a.page;
    let gap = COLUMN_GAP;
    let width = (geo.text_width() - gap) / 2.;
    let size = a.font_size(r"\normalsize");
    let leading = size * 1.2 * a.stretch;
    let mut body = a.blocks.as_slice();
    let mut pages = Vec::new();
    let mut page = Vec::new();
    let mut header = 0.;
    if let Some(Block::WideTitle(title)) = body.first() {
        let (height, _, mut marks) = pack(
            rows_for(title, a, geo.left, geo.text_width(), 0., geo.text_height())?,
            leading,
        );
        for m in &mut marks {
            m.y = geo.height - geo.top - m.y;
        }
        page = marks;
        header = height + size;
        if header >= geo.text_height() {
            return Err("conference title exceeds the page height");
        }
        body = &body[1..];
    }
    let mut column = 0;
    let mut cursor = Cursor::default();
    let next_column =
        |column: &mut usize, page: &mut Page, pages: &mut Vec<Page>, header: &mut f64| {
            if *column == 0 {
                *column = 1;
            } else {
                *column = 0;
                if !page.is_empty() {
                    pages.push(std::mem::take(page));
                }
                *header = 0.;
            }
        };
    for row in rows_for(body, a, geo.left, width, 0., geo.text_height())? {
        match row {
            Row::Gap(g) => cursor.gap += g,
            Row::PageBreak { .. } => {
                next_column(&mut column, &mut page, &mut pages, &mut header);
                cursor = Cursor::default();
            }
            Row::Ink {
                height,
                baseline,
                marks,
            } => {
                let mut top = cursor.next_top(baseline, leading, size);
                while header + top + height > geo.text_height() {
                    if header == 0. && cursor.used == 0. && cursor.gap == 0. {
                        return Err("block is too tall for a column");
                    }
                    next_column(&mut column, &mut page, &mut pages, &mut header);
                    cursor = Cursor::default();
                    top = cursor.next_top(baseline, leading, size);
                }
                for mut m in marks {
                    m.x += column as f64 * (width + gap);
                    m.y = geo.height - geo.top - header - top - m.y;
                    page.push(m);
                }
                cursor.place(top, height, baseline);
            }
        }
    }
    if !page.is_empty() || pages.is_empty() {
        pages.push(page);
    }
    let labels = (1..=pages.len()).map(|n| n.to_string()).collect();
    Ok((pages, labels))
}
