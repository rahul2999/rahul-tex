//! Resolve contents and caption lists against the final pagination.
use super::{paginate, Article, Block, Glyph, Mark, Page, Style};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Contents,
    Figures,
    Tables,
    Bookmark,
    Label,
}
impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Contents => "Contents",
            Self::Figures => "List of Figures",
            Self::Tables => "List of Tables",
            Self::Bookmark => "Bookmark",
            Self::Label => "Page label",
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

/// Only references actually used by the document trigger another layout pass.
#[derive(Default)]
pub struct PageReferences {
    pub previous: std::collections::BTreeMap<String, String>,
    pub uses: std::collections::BTreeMap<String, usize>,
    pub anchors: std::collections::HashMap<String, usize>,
}

pub struct Entry {
    pub kind: Kind,
    pub physical: usize,
    pub link: Option<usize>,
    pub link_page: bool,
    pub number: String,
    pub level: usize,
    pub title: String,
    pub icon_faces: Vec<(usize, usize)>, // byte offset in title and package face ID
    pub page: String,
}
pub(super) fn directory_rows(
    a: &Article,
    kind: Kind,
    style: Style,
    x: f64,
    width: f64,
    rows: &mut Vec<super::Row>,
) -> Result<(), &'static str> {
    let mut chapter = None;
    let em = style.em();
    for entry in a.directory.iter().filter(|entry| entry.kind == kind) {
        let major = kind == Kind::Contents && entry.level == usize::from(!a.class.chapters());
        if major {
            rows.push(super::Row::Gap(em));
        } else if matches!(kind, Kind::Figures | Kind::Tables) {
            let group = entry.number.rsplit_once('.').map(|(prefix, _)| prefix);
            if chapter.is_some() && chapter != group {
                rows.push(super::Row::Gap(10. * 72. / 72.27));
            }
            chapter = group;
        }
        let level = if major { 0 } else { entry.level };
        let (indent, number_box) = match level {
            0 => (0., 1.5),
            1 => (1.5, 2.3),
            2 => (3.8, 3.2),
            _ => (7., 4.1),
        };
        let style = Style {
            face: if major { style.face.bold() } else { style.face },
            ..style
        };
        let linked = Style {
            link: entry.link,
            ..style
        };
        let title_style = if entry.link_page { style } else { linked };
        let page_style = if entry.link_page { linked } else { style };
        let number: Vec<_> = entry
            .number
            .chars()
            .map(|c| Glyph::new(c, title_style))
            .collect();
        let label_width: f64 = number.iter().map(Glyph::width).sum();
        let hang = if number.is_empty() {
            0.
        } else {
            (number_box * em).max(label_width + 0.25 * em)
        };
        let left = x + indent * em;
        let measure = width - indent * em;
        let mut title = Vec::new();
        let mut fonts = a.fonts.borrow_mut();
        let face = fonts.for_style(title_style);
        // A substituted icon stays printable even if the selected OpenType face
        // has no question mark. Keep it outside the shaped runs in this entry.
        let use_standard_question =
            entry.title.contains('?') && face.is_some_and(|id| !fonts.has_glyph(id, '?'));
        let ordinary_text = |c| c != ' ' && !(use_standard_question && c == '?');
        let mut icons = entry.icon_faces.iter().copied().peekable();
        let mut chars = entry.title.char_indices().peekable();
        while let Some((pos, c)) = chars.next() {
            let icon = icons.next_if(|(offset, _)| *offset == pos);
            let id = if let Some((_, id)) = icon {
                Some(id)
            } else if !ordinary_text(c) {
                title.push(Glyph::new(c, title_style));
                continue;
            } else {
                face
            };
            if let Some(id) = id {
                let mut end = pos + c.len_utf8();
                // A package icon is one glyph, even when it touches ordinary text.
                if icon.is_none() {
                    while let Some((next, c)) = chars.next_if(|(i, ch)| {
                        ordinary_text(*ch) && !icons.peek().is_some_and(|(offset, _)| offset == i)
                    }) {
                        end = next + c.len_utf8();
                    }
                }
                let shaped = fonts
                    .shape(id, entry.title[pos..end].to_owned(), title_style, 0)
                    .map_err(|_| "cannot shape the contents entry with the selected font")?;
                title.push(Glyph::formula(shaped, title_style));
            } else {
                if !(c.is_ascii_graphic()
                    || matches!(c, '’' | '•' | '±' | '≥')
                    || crate::fonts::extended(c).is_some())
                {
                    return Err("unsupported character in contents entry");
                }
                title.push(Glyph::new(c, title_style));
            }
        }
        let page: Vec<_> = entry
            .page
            .chars()
            .map(|c| Glyph::new(c, page_style))
            .collect();
        let page_width: f64 = page.iter().map(Glyph::width).sum();
        let body_width = measure - hang - (2.55 * em).max(page_width);
        if body_width < em {
            return Err("contents entry is too narrow");
        }
        let mut parts = super::ragged_lines(&title, body_width);
        if parts.is_empty() {
            parts.push(&[]);
        }
        for (i, part) in parts.iter().enumerate() {
            let mut glyphs = Vec::new();
            if i == 0 {
                glyphs.extend_from_slice(&number);
                glyphs.push(Glyph::kern(hang - label_width, style));
            } else {
                glyphs.push(Glyph::kern(hang, style));
            }
            glyphs.extend_from_slice(part);
            if i + 1 == parts.len() {
                let used: f64 = glyphs.iter().map(Glyph::width).sum();
                let mut space = (measure - used - page_width).max(0.);
                if !major {
                    let dot = Glyph::new('.', style);
                    let pitch = dot.width() + 0.5 * em;
                    let reserved = (1.55 * em - page_width).max(0.);
                    while space >= reserved + pitch {
                        glyphs.push(Glyph::kern(pitch - dot.width(), style));
                        glyphs.push(dot.clone());
                        space -= pitch;
                    }
                }
                glyphs.push(Glyph::kern(space, style));
                glyphs.extend_from_slice(&page);
            }
            rows.push(super::line(&glyphs, left, measure, false, false));
        }
    }
    Ok(())
}

pub fn typeset(article: &mut Article) -> Result<Vec<Page>, &'static str> {
    fn set_title(entry: &mut Entry, text: &[Glyph], icons: Option<&crate::icons::FontAwesome>) {
        if !entry.title.is_empty() {
            return;
        }
        for glyph in text {
            if let Some(formula) = &glyph.formula {
                for mark in &formula.marks {
                    match &mark.mark {
                        Mark::Text { text, .. } => entry.title.push_str(text),
                        Mark::Shaped { run, .. } => {
                            if icons.is_some_and(|icons| icons.is_icon_font(run.font)) {
                                entry.icon_faces.push((entry.title.len(), run.font));
                            }
                            entry.title.push_str(&run.text);
                        }
                        _ => (),
                    }
                }
            } else if let Some(letters) = crate::fonts::ligature_text(glyph.c) {
                entry.title.push_str(letters);
            } else {
                entry.title.push(glyph.c);
            }
        }
        // The body heading/caption carries its printed label. Lists use their
        // own number column and an optional short title, including for captions.
        let label = match entry.kind {
            Kind::Figures => format!("Figure {}: ", entry.number),
            Kind::Tables => format!("Table {}: ", entry.number),
            Kind::Contents if entry.level > 0 => format!("{} ", entry.number),
            _ => return,
        };
        if entry.title.starts_with(&label) {
            entry.title.drain(..label.len());
            for (offset, _) in &mut entry.icon_faces {
                *offset -= label.len();
            }
        }
    }
    fn titles(blocks: &[Block], entries: &mut [Entry], icons: Option<&crate::icons::FontAwesome>) {
        for block in blocks {
            match block {
                Block::Entry(id, text) => set_title(&mut entries[*id], text, icons),
                Block::Table(_, rows) => {
                    for row in rows {
                        if let super::TableRow::Caption(id, text) = row {
                            set_title(&mut entries[*id], text, icons);
                        }
                    }
                }
                Block::FixedBox(_, _, b)
                | Block::FloatPages(b)
                | Block::TitlePage(b)
                | Block::WideTitle(b)
                | Block::Center(b)
                | Block::Float { contents: b, .. }
                | Block::List(b)
                | Block::Mini(_, b)
                | Block::Frame(b)
                | Block::LetterIndent(b) => titles(b, entries, icons),
                _ => (),
            }
        }
    }
    titles(
        &article.blocks,
        &mut article.directory,
        article.icons.as_ref(),
    );
    for _ in 0..8 {
        let (mut pages, labels) = paginate(article)?;
        let mut changed = false;
        let mut seen = vec![false; article.directory.len()];
        for (physical, (page, label)) in pages.iter_mut().zip(labels).enumerate() {
            page.retain(|mark| {
                if let Mark::Anchor(id) = mark.mark {
                    if std::mem::replace(&mut seen[id], true) {
                        return false;
                    }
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
            Row::Heading { before, .. } => cursor.before_heading(before),
            Row::Gap(g) => cursor.gap += g,
            Row::ExplicitSpace(s) => cursor.page_space(s, size),
            Row::PageBreak { .. } => {
                next_column(&mut column, &mut page, &mut pages, &mut header);
                cursor = Cursor::default();
            }
            Row::Ink {
                height,
                baseline,
                marks,
                line_size,
            } => {
                let leading = super::text_leading(&marks, line_size, leading, a.stretch);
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
