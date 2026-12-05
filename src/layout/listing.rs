use super::{baseline_skip, line, Face, Glyph, Mark, Positioned, Row, Style};

pub(super) fn rows(
    lines: &[Vec<Glyph>],
    style: Style,
    label_size: f64,
    stretch: f64,
    numbers: bool,
    frame: bool,
    area: (f64, f64),
) -> Vec<Row> {
    let (x, width) = area;
    let mut rows = Vec::new();
    let rule = || Row::Ink {
        line_size: None,
        height: 0.4,
        baseline: None,
        marks: vec![Positioned {
            x,
            y: 0.2,
            mark: Mark::Rule {
                width,
                color: style.color,
                thickness: 0.4,
            },
        }],
    };
    let pad = 3. * 72. / 72.27;
    if frame {
        rows.push(rule());
        rows.push(Row::Gap(pad));
    }
    let label = Style {
        face: Face::Roman,
        size: label_size,
        ..style
    };
    let skip = baseline_skip(style.size) * stretch;
    for (n, glyphs) in lines.iter().enumerate() {
        let Row::Ink {
            mut marks,
            height,
            baseline,
            ..
        } = line(glyphs, x, width, false, false)
        else {
            unreachable!()
        };
        // A verbatim row includes a strut even when the source line is empty.
        let ink_ascent = baseline.unwrap_or_default();
        let ascent = (0.7 * skip).max(ink_ascent);
        let depth = (0.3 * skip).max(height - ink_ascent);
        for mark in &mut marks {
            mark.y += ascent - ink_ascent;
        }
        if numbers {
            let text = (n + 1).to_string();
            let width = text
                .chars()
                .map(|c| Glyph::new(c, label).width())
                .sum::<f64>();
            marks.push(Positioned {
                x: x - style.size - width,
                y: ascent,
                mark: Mark::Text {
                    style: label,
                    text,
                    width,
                    word_spacing: 0.,
                },
            });
        }
        rows.push(Row::Ink {
            height: ascent + depth,
            baseline: Some(ascent),
            line_size: Some(style.size),
            marks,
        });
    }
    if frame {
        rows.push(Row::Gap(pad));
        rows.push(rule());
    }
    rows
}
