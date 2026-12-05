use super::*;
use crate::graphics::Extent;
use crate::input::{Error, Result as ParseResult};

pub struct SpanFormat {
    pub align: char,
    pub left_rule: bool,
    pub right_rule: bool,
}

pub struct Cell {
    pub blocks: Vec<Block>,
    pub text: Vec<Glyph>,
    pub row_span: usize,
    pub cell_width: Option<Extent>,
    pub span: usize,
    pub format: Option<SpanFormat>,
}
pub struct Columns {
    size: f64,
    pub widths: Vec<Option<Extent>>,
    align: Vec<char>,
    rules: Vec<usize>,
    pub long: bool,
    pub stretch: f64,
    pub extra: f64,
    pub target: Option<Extent>,
}
impl Columns {
    pub fn paragraph(&self, column: usize) -> bool {
        matches!(self.align.get(column), Some('p' | 'm' | 'X'))
    }
    pub fn flexible(&self) -> bool {
        self.align.contains(&'X')
    }
    pub fn parse(source: &str, em: f64, at: usize) -> ParseResult<Self> {
        let mut cols = Self {
            size: em,
            widths: vec![],
            align: vec![],
            rules: vec![],
            long: false,
            stretch: 1.,
            extra: 0.,
            target: None,
        };
        let mut it = source.chars().peekable();
        while let Some(c) = it.next() {
            if c.is_whitespace() {
                continue;
            }
            if c == '|' {
                cols.rules.push(cols.widths.len());
                continue;
            }
            let width = match c {
                'l' | 'r' | 'c' | 'X' => None,
                'p' | 'm' => {
                    while it.next_if(|c| c.is_whitespace()).is_some() {}
                    if it.next() != Some('{') {
                        return Err(Error::new(at, "expected a paragraph column width"));
                    }
                    let mut dim = String::new();
                    loop {
                        match it.next() {
                            Some('}') => break,
                            Some(ch) => dim.push(ch),
                            None => return Err(Error::new(at, "unclosed column width")),
                        }
                    }
                    Some(Extent::parse(&dim, em, at)?)
                }
                _ => {
                    return Err(Error::new(
                        at,
                        "supported table columns are l, c, r and p{width}",
                    ))
                }
            };
            cols.widths.push(width);
            cols.align.push(c);
        }
        if cols.widths.is_empty() {
            return Err(Error::new(at, "empty table column specification"));
        }
        Ok(cols)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    FirstHead,
    Head,
    Foot,
    LastFoot,
}
impl Section {
    pub fn from_command(s: &str) -> Option<Self> {
        Some(match s {
            r"\endfirsthead" => Self::FirstHead,
            r"\endhead" => Self::Head,
            r"\endfoot" => Self::Foot,
            r"\endlastfoot" => Self::LastFoot,
            _ => return None,
        })
    }
}

fn measure_rows(mut cursor: Cursor, rows: &[Row]) -> Cursor {
    for row in rows {
        match row {
            Row::Ink {
                height, baseline, ..
            } => {
                let top = cursor.stacked_top();
                cursor.place(top, *height, *baseline);
            }
            Row::Heading { before, .. } => cursor.before_heading(*before),
            Row::Gap(gap) => cursor.gap += gap,
            Row::ExplicitSpace(s) => cursor.gap += s.amount,
            Row::PageBreak { .. } => (),
        }
    }
    cursor
}

fn boxed(rows: Vec<Row>) -> Row {
    let (height, baseline, marks) = pack_rows(rows, Interline::Stacked);
    Row::Ink {
        line_size: None,
        height,
        baseline,
        marks,
    }
}

type Span = (usize, usize, std::ops::Range<usize>);

fn place_spans(
    rows: &mut Vec<Row>,
    cell_rows: &mut Vec<usize>,
    spans: &mut Vec<Span>,
) -> Result<(), &'static str> {
    if spans.is_empty() {
        cell_rows.clear();
        return Ok(());
    }
    let mut bottoms = Vec::with_capacity(rows.len());
    let mut cursor = Cursor::default();
    for row in rows.iter() {
        match row {
            Row::Ink {
                height, baseline, ..
            } => {
                let top = cursor.stacked_top();
                cursor.place(top, *height, *baseline);
            }
            Row::Heading { before, .. } => cursor.before_heading(*before),
            Row::Gap(gap) => cursor.gap += gap,
            Row::ExplicitSpace(s) => cursor.gap += s.amount,
            Row::PageBreak { .. } => return Err("page break inside a row span"),
        }
        bottoms.push(cursor.used);
    }
    let mut groups: Vec<std::ops::RangeInclusive<usize>> = Vec::new();
    for (ordinal, count, range) in spans.drain(..) {
        let first = cell_rows[ordinal];
        let last = *cell_rows
            .get(ordinal + count - 1)
            .ok_or("multirow span exceeds the table section")?;
        if let Row::Ink { marks, .. } = &mut rows[first] {
            for mark in &mut marks[range] {
                mark.y += (bottoms[last] - bottoms[first]) / 2.;
            }
        }
        if let Some(group) = groups.last_mut().filter(|g| first <= *g.end()) {
            *group = *group.start()..=last.max(*group.end());
        } else {
            groups.push(first..=last);
        }
    }
    for group in groups.into_iter().rev() {
        let start = *group.start();
        let span = boxed(rows.drain(group).collect());
        rows.insert(start, span);
    }
    cell_rows.clear();
    Ok(())
}

pub(super) fn layout(
    cols: &Columns,
    body: &[TableRow],
    a: &Article,
    x: f64,
    width: f64,
    page_height: f64,
    first_page_height: f64,
) -> Result<(f64, Vec<Row>), &'static str> {
    let pad = 6. * 72. / 72.27;
    let measure = |text: &[Glyph]| text.iter().map(Glyph::width).sum::<f64>();
    let mut widths = cols
        .widths
        .iter()
        .map(|ext| ext.map_or(0., |w| w.points(width)))
        .collect::<Vec<_>>();
    if widths.iter().any(|w| !w.is_finite()) {
        return Err("a relative column width needs a finite line width");
    }
    for entry in body {
        if let TableRow::Cells(cells, _) = entry {
            let mut i = 0;
            for cell in cells {
                if cell.span == 1 && cols.widths[i].is_none() && cols.align[i] != 'X' {
                    widths[i] = widths[i].max(measure(&cell.text));
                }
                i += cell.span;
            }
        }
    }
    if let Some(extent) = cols.target {
        let total = extent.points(width);
        let n = cols.align.iter().filter(|&&c| c == 'X').count();
        if n > 0 {
            let share =
                (total - widths.iter().sum::<f64>() - 2. * pad * widths.len() as f64) / n as f64;
            if share < 12. {
                return Err("fixed columns leave insufficient room for X columns");
            }
            for (w, c) in widths.iter_mut().zip(&cols.align) {
                if *c == 'X' {
                    *w = share;
                }
            }
        }
    }
    let mut edges = vec![0.];
    for &w in &widths {
        edges.push(edges.last().unwrap() + w + 2. * pad);
    }
    let natural = *edges.last().unwrap();
    if natural > width + 0.01 && cols.target.is_none() && cols.widths.iter().all(Option::is_none) {
        return Err("table is too wide for the available space");
    }
    let size = cols.size;
    let leading = baseline_skip(size) * a.stretch;
    let mut rows = Vec::new();
    let mut cell_rows = Vec::new();
    let mut spans = Vec::new();
    let mut sections: [Option<Vec<Row>>; 4] = Default::default();
    for row in body {
        match row {
            TableRow::Section(s) => {
                place_spans(&mut rows, &mut cell_rows, &mut spans)?;
                if sections[*s as usize]
                    .replace(std::mem::take(&mut rows))
                    .is_some()
                {
                    return Err("duplicate longtable head or foot");
                }
            }
            TableRow::Caption(id, text) => {
                let start = rows.len();
                // Longtable captions use a centered four-inch paragraph box.
                let measure = natural.min(4. * 72.);
                caption_rows(text, x + (natural - measure) / 2., measure, &mut rows)?;
                if let Some(Row::Ink {
                    marks,
                    height,
                    baseline: Some(base),
                    ..
                }) = rows.get_mut(start)
                {
                    let strut = (0.7 * leading + cols.extra) * cols.stretch;
                    let shift = (strut - *base).max(0.);
                    *base += shift;
                    *height += shift;
                    for mark in marks.iter_mut() {
                        mark.y += shift;
                    }
                    marks.push(Positioned {
                        x,
                        y: 0.,
                        mark: Mark::Anchor(*id),
                    });
                }
            }
            TableRow::Gap(n) => rows.push(Row::Gap(*n)),
            TableRow::Rule {
                color,
                before,
                thickness,
                after,
            } => rows.push(Row::Ink {
                line_size: None,
                height: before + thickness + after,
                baseline: None,
                marks: vec![Positioned {
                    x,
                    y: before + thickness / 2.,
                    mark: Mark::Rule {
                        width: natural,
                        thickness: *thickness,
                        color: *color,
                    },
                }],
            }),
            TableRow::PartialRules(rules, color, em) => {
                let mut marks = vec![];
                let mut thick = 0_f64;
                for rule in rules {
                    let left = edges[rule.columns.start] + rule.left_trim;
                    let right = edges[rule.columns.end] - rule.right_trim;
                    if right <= left {
                        return Err("partial rule trims exceed the column span");
                    }
                    thick = thick.max(rule.thickness);
                    if rule.thickness > 0. {
                        marks.push(Positioned {
                            x: x + left,
                            y: em * 0.17 + rule.thickness / 2.,
                            mark: Mark::Rule {
                                width: right - left,
                                thickness: rule.thickness,
                                color: *color,
                            },
                        });
                    }
                }
                rows.push(Row::Ink {
                    line_size: None,
                    height: em * 0.45 + thick,
                    baseline: None,
                    marks,
                });
            }
            TableRow::Cells(cells, row_extra) => {
                let ordinal = cell_rows.len();
                cell_rows.push(rows.len());
                let strut_height = (0.7 * leading + cols.extra) * cols.stretch;
                let strut_depth = 0.3 * leading * cols.stretch;
                let mut ascent = strut_height;
                let mut descent = strut_depth + row_extra;
                let mut col = 0;
                let mut marks = Vec::new();
                let mut rules = Vec::new();
                let mut middle = Vec::new();
                for cell in cells {
                    let end = col + cell.span;
                    let available = cell
                        .cell_width
                        .map_or(edges[end] - edges[col] - 2. * pad, |v| v.points(width));
                    let left = x + edges[col] + pad;
                    let align = cell.format.as_ref().map_or(cols.align[col], |f| f.align);
                    let mut parts = Vec::new();
                    if matches!(align, 'p' | 'm' | 'X') || cell.cell_width.is_some() {
                        parts = rows_for(&cell.blocks, a, left, available, a.parsep, page_height)?;
                        // A fixed-width column can contain an unbreakable word.
                        // Keep it as one box even when it protrudes into the padding.
                        if !cell.text.is_empty()
                            && cell.text.iter().all(|g| g.c.is_alphabetic() && !g.url_text)
                            && measure(&cell.text) > available
                        {
                            parts.push(line(&cell.text, left, available, false, false));
                        } else {
                            wrap(&cell.text, left, available, false, &mut parts)?;
                        }
                        // The final strut protects the last baseline of a multiline
                        // paragraph from the next row or horizontal rule.
                        if let Some(Row::Ink {
                            height,
                            baseline: Some(base),
                            ..
                        }) = parts.last_mut()
                        {
                            *height = (*height).max(*base + strut_depth);
                        }
                    } else {
                        let ink = measure(&cell.text);
                        let offset = match align {
                            'c' => (available - ink) / 2.,
                            'r' => available - ink,
                            _ => 0.,
                        };
                        parts.push(line(&cell.text, left + offset, ink, false, false));
                    }
                    let (height, baseline, content) = pack(parts, leading);
                    let baseline = baseline.unwrap_or(0.);
                    ascent = ascent.max(baseline);
                    descent = descent.max(height - baseline);
                    if align == 'm' {
                        middle.push((marks.len()..marks.len() + content.len(), height, baseline));
                    }
                    if cell.row_span > 1 {
                        spans.push((
                            ordinal,
                            cell.row_span,
                            marks.len()..marks.len() + content.len(),
                        ));
                    }
                    marks.extend(content.into_iter().map(|mut m| {
                        m.y -= baseline;
                        m
                    }));
                    if let Some(format) = &cell.format {
                        if format.left_rule {
                            rules.push(col);
                        }
                        if format.right_rule {
                            rules.push(end);
                        }
                    } else {
                        rules.extend(
                            cols.rules
                                .iter()
                                .copied()
                                .filter(|&edge| edge == end || (col == 0 && edge == 0)),
                        );
                    }
                    col = end;
                }
                for m in &mut marks {
                    m.y += ascent;
                }
                let height = ascent + descent;
                for (range, cell_height, baseline) in middle {
                    for mark in &mut marks[range] {
                        mark.y += (height - cell_height) / 2. + baseline - ascent;
                    }
                }
                rules.sort_unstable();
                rules.dedup();
                for edge in rules {
                    marks.push(Positioned {
                        x: x + edges[edge] - 0.2,
                        y: height,
                        mark: Mark::Rectangle {
                            width: 0.4,
                            height,
                            stroke: false,
                        },
                    });
                }
                rows.push(Row::Ink {
                    line_size: None,
                    height,
                    baseline: Some(ascent),
                    marks,
                });
            }
        }
    }
    place_spans(&mut rows, &mut cell_rows, &mut spans)?;
    if !cols.long
        && (cols.widths.iter().all(Option::is_none)
            || measure_rows(Cursor::default(), &rows).stacked_top() <= page_height)
    {
        return Ok((natural, vec![boxed(rows)]));
    }
    let [first, head, foot, last] = sections;
    let head = head.unwrap_or_default();
    let foot = foot.unwrap_or_default();
    let mut chunk = first.unwrap_or_else(|| head.clone());
    let last = last.unwrap_or_else(|| foot.clone());
    let mut result = Vec::new();
    let mut input = rows.as_slice();
    while !input.is_empty() {
        // A candidate page contains complete rows and its repeated foot.
        let available = if result.is_empty() {
            first_page_height
        } else {
            page_height
        };
        let mut count = 0;
        let mut cursor = measure_rows(Cursor::default(), &chunk);
        for row in input {
            let next = measure_rows(cursor, std::slice::from_ref(row));
            let footer = if count + 1 == input.len() {
                &last
            } else {
                &foot
            };
            if measure_rows(next, footer).stacked_top() > available {
                break;
            }
            cursor = next;
            count += 1;
        }
        let has_body = input[..count].iter().any(|row| {
            matches!(
                row,
                Row::Ink {
                    baseline: Some(_),
                    ..
                }
            )
        });
        if count == 0 || (!has_body && count < input.len() && available < page_height) {
            if available < page_height {
                result.push(Row::PageBreak { recto: false });
                continue;
            }
            return Err("longtable row and head or foot are too tall for a page");
        }
        chunk.extend_from_slice(&input[..count]);
        input = &input[count..];
        chunk.extend(if input.is_empty() { &last } else { &foot }.iter().cloned());
        // A longtable chunk sits directly in the page's vertical list.
        let (height, _, marks) = pack_rows(chunk, Interline::Stacked);
        result.push(Row::Ink {
            line_size: None,
            height,
            baseline: None,
            marks,
        });
        if !input.is_empty() {
            result.push(Row::PageBreak { recto: false });
        }
        chunk = head.clone();
    }
    if result.is_empty() {
        chunk.extend(last);
        result.push(boxed(chunk));
    }
    Ok((natural, result))
}
