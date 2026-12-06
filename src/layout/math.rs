//! Mathematical boxes have a width and ink extents above and below a baseline.
//! Inside a box y increases downwards, as it does in the line layout.
use super::{line, Face, Glyph, Mark, Page, Positioned, Row, Style};

#[derive(Default)]
pub(crate) struct MathBox {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    pub marks: Page,
}

impl MathBox {
    pub fn anchor(id: usize) -> Self {
        Self {
            marks: vec![Positioned {
                x: 0.,
                y: 0.,
                mark: Mark::Anchor(id),
            }],
            ..Default::default()
        }
    }

    pub fn from_glyphs(glyphs: &[Glyph]) -> Self {
        let width = glyphs.iter().map(Glyph::width).sum();
        let Row::Ink {
            height,
            baseline: Some(ascent),
            mut marks,
            ..
        } = line(glyphs, 0., width, false, false)
        else {
            unreachable!()
        };
        for m in &mut marks {
            m.y -= ascent;
        }
        Self {
            width,
            ascent,
            descent: height - ascent,
            marks,
        }
    }

    pub(crate) fn place(&mut self, other: Self, x: f64, y: f64) {
        self.width = self.width.max(x + other.width);
        self.ascent = self.ascent.max(other.ascent - y);
        self.descent = self.descent.max(other.descent + y);
        self.marks.extend(other.marks.into_iter().map(|mut mark| {
            mark.x += x;
            mark.y += y;
            mark
        }));
    }

    pub fn fraction(top: Self, bottom: Self, style: Style) -> Self {
        let em = style.size;
        let width = top.width.max(bottom.width) + 0.24 * em;
        let axis = -0.25 * em;
        let thickness = 0.045 * em;
        let clearance = 0.16 * em + thickness / 2.;
        let mut result = Self {
            width,
            ..Default::default()
        };
        let (x, y) = ((width - top.width) / 2., axis - clearance - top.descent);
        result.place(top, x, y);
        let (x, y) = (
            (width - bottom.width) / 2.,
            axis + clearance + bottom.ascent,
        );
        result.place(bottom, x, y);
        result.marks.push(Positioned {
            x: 0.,
            y: axis,
            mark: Mark::Rule {
                color: style.color,
                width,
                thickness,
            },
        });
        result
    }

    pub fn radical(body: Self, index: Option<Self>, style: Style) -> Self {
        let thickness = 0.045 * style.size;
        let top = -body.ascent - 0.13 * style.size;
        let size = ((body.descent - top) / 0.92).max(style.size);
        let hook_width = 0.55 * size;
        let bar_start = 0.49 * size;
        let width = hook_width + body.width + thickness;
        let mut result = Self {
            width,
            ascent: -top + thickness / 2.,
            descent: (top + 0.96 * size).max(0.),
            marks: vec![
                Positioned {
                    x: 0.,
                    y: top + 0.91 * size,
                    mark: Mark::Radical {
                        color: style.color,
                        size,
                        width: hook_width,
                    },
                },
                Positioned {
                    x: bar_start,
                    y: top,
                    mark: Mark::Rule {
                        color: style.color,
                        width: width - bar_start,
                        thickness,
                    },
                },
            ],
        };
        result.place(body, hook_width, 0.);
        let Some(index) = index else { return result };
        let overlap = (0.18 * size).min(index.width);
        let offset = index.width - overlap;
        let y = top + 0.42 * size - index.descent;
        let mut indexed = Self::default();
        indexed.place(index, 0., y);
        indexed.place(result, offset, 0.);
        indexed
    }

    pub fn fenced(self, left: &str, right: &str, style: Style) -> Self {
        let em = style.size;
        let height = (self.ascent + self.descent + 0.2 * em).max(em);
        let scale_y = height / 0.86;
        let scale_x = (0.85 * em + 0.08 * height).min(1.8 * em);
        let advance = if left == "{" {
            0.5
        } else if left.starts_with('|') {
            0.2
        } else {
            0.35
        };
        let side = advance * scale_x * left.len() as f64;
        let gap = 0.12 * em;
        let top = -0.25 * em - height / 2.;
        let mut result = Self {
            ascent: -top,
            descent: height + top,
            ..Self::default()
        };
        let right_x = side + self.width + 2. * gap;
        result.place(self, side + gap, 0.);
        for (symbols, x) in [(left, 0.), (right, right_x)] {
            for (i, ch) in symbols.chars().enumerate() {
                result.marks.push(Positioned {
                    x: x + i as f64 * advance * scale_x,
                    y: top + 0.68 * scale_y,
                    mark: Mark::Delimiter {
                        color: style.color,
                        ch,
                        scale_x,
                        scale_y,
                        width: advance * scale_x,
                    },
                });
            }
        }
        result.width = if right.is_empty() {
            right_x - gap
        } else {
            right_x + side
        };
        result
    }

    pub fn scripts(base: Self, upper: Option<Self>, lower: Option<Self>, em: f64) -> Self {
        let x = base.width;
        let mut rise = (0.45 * em).max(base.ascent - 0.3 * em);
        let mut drop = (0.24 * em).max(base.descent + 0.1 * em);
        if let (Some(up), Some(down)) = (&upper, &lower) {
            let missing = (up.descent + down.ascent + 0.12 * em - rise - drop).max(0.);
            rise += missing / 2.;
            drop += missing / 2.;
        }
        let mut result = base;
        if let Some(up) = upper {
            result.place(up, x, -rise);
        }
        if let Some(down) = lower {
            result.place(down, x, drop);
        }
        result
    }
}

pub(crate) struct EquationRow {
    pub cells: Vec<MathBox>,
    pub after: f64,
    pub number: Option<String>,
}

pub(crate) struct Alignment {
    lines: Vec<(MathBox, Option<MathBox>, f64)>,
    width: f64,
    tag_space: f64,
    em: f64,
}

impl Alignment {
    pub fn new(rows: Vec<EquationRow>, style: Style, matrix: bool, left_aligned: bool) -> Self {
        let em = style.size;
        let mut widths = Vec::<f64>::new();
        for row in &rows {
            widths.resize(widths.len().max(row.cells.len()), 0.);
            for (width, cell) in widths.iter_mut().zip(&row.cells) {
                *width = width.max(cell.width);
            }
        }
        let gaps = widths.len().saturating_sub(1);
        let width = widths.iter().sum::<f64>() + if matrix { gaps } else { gaps / 2 } as f64 * em;
        let mut lines = Vec::new();
        let mut tag_space = 0_f64;
        for row in rows {
            let mut line = MathBox::default();
            let mut left = 0.;
            for (i, cell) in row.cells.into_iter().enumerate() {
                if i > 0 && (matrix || i % 2 == 0) {
                    left += em;
                }
                let offset = if left_aligned {
                    0.
                } else if matrix {
                    (widths[i] - cell.width) / 2.
                } else if i % 2 == 0 {
                    widths[i] - cell.width
                } else {
                    0.
                };
                line.place(cell, left + offset, 0.);
                left += widths[i];
            }
            if matrix {
                line.width = width;
                line.ascent = line.ascent.max(0.7 * em);
                line.descent = line.descent.max(0.2 * em);
            }
            let tag = row.number.map(|n| {
                let glyphs: Vec<_> = format!("({n})")
                    .chars()
                    .map(|c| {
                        Glyph::new(
                            c,
                            Style {
                                face: Face::Roman,
                                ..style
                            },
                        )
                    })
                    .collect();
                MathBox::from_glyphs(&glyphs)
            });
            if let Some(tag) = &tag {
                tag_space = tag_space.max(tag.width + 0.6 * em);
            }
            lines.push((line, tag, row.after));
        }
        Self {
            lines,
            width,
            tag_space,
            em,
        }
    }

    pub fn inline(self) -> MathBox {
        let mut stack = MathBox::default();
        let mut y = 0.;
        let mut after = 0.;
        for (i, (line, _, extra)) in self.lines.into_iter().enumerate() {
            if i > 0 {
                y = stack.descent + 0.45 * self.em + line.ascent + after;
            }
            stack.place(line, 0., y);
            after = extra;
        }
        stack.descent = (stack.descent + after).max(0.);
        let middle = (stack.descent - stack.ascent) / 2.;
        let mut centered = MathBox::default();
        centered.place(stack, 0., -middle - 0.25 * self.em);
        centered
    }

    pub(super) fn display(
        &self,
        x: f64,
        width: f64,
        rows: &mut Vec<Row>,
    ) -> Result<(), &'static str> {
        if self.width + self.tag_space > width {
            return Err("aligned equation is too wide for this line");
        }
        let left = ((width - self.width) / 2.).min(width - self.width - self.tag_space);
        rows.push(Row::Gap(4.));
        for (i, (line, tag, extra)) in self.lines.iter().enumerate() {
            if i > 0 {
                rows.push(Row::Gap(self.em * 0.35));
            }
            let ascent = line.ascent.max(tag.as_ref().map_or(0., |t| t.ascent));
            let descent = line.descent.max(tag.as_ref().map_or(0., |t| t.descent));
            let mut marks = Vec::new();
            for (b, offset) in
                std::iter::once((line, left)).chain(tag.iter().map(|t| (t, width - t.width)))
            {
                marks.extend(b.marks.iter().cloned().map(|mut m| {
                    m.x += x + offset;
                    m.y += ascent;
                    m
                }));
            }
            rows.push(Row::Ink {
                line_size: None,
                height: ascent + descent,
                baseline: Some(ascent),
                marks,
            });
            if *extra != 0. {
                rows.push(Row::Gap(*extra));
            }
        }
        rows.push(Row::Gap(4.));
        Ok(())
    }
}
