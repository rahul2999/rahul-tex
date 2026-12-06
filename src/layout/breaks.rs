//! Choose a sequence of breaks for a whole paragraph. The first pass uses
//! word spaces and visible hyphens. The second also tries dictionary hyphens.
use super::{Face, Glyph};
use crate::hyphenation;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Space,
    VisibleHyphen,
    UrlPunctuation,
    DictionaryHyphen,
    End,
}

#[derive(Clone, Copy)]
struct Break {
    end: usize,
    next: usize,
    kind: Kind,
}
impl Break {
    fn hyphenated(self) -> bool {
        matches!(self.kind, Kind::VisibleHyphen | Kind::DictionaryHyphen)
    }
}

pub(super) struct Line {
    pub start: usize,
    pub end: usize,
    pub insert_hyphen: bool,
}

fn opportunities(text: &[Glyph], dictionary: bool) -> Vec<Break> {
    let mut breaks = vec![Break {
        end: 0,
        next: 0,
        kind: Kind::Space,
    }];
    let letter = |c: char| c.is_ascii_alphabetic() || crate::fonts::ligature_text(c).is_some();
    let mut i = 0;
    while i < text.len() {
        let start = i;
        let g = &text[i];
        i += 1;
        if g.c == ' ' {
            while i < text.len() && text[i].c == ' ' {
                i += 1;
            }
            if i < text.len() && start > 0 {
                breaks.push(Break {
                    end: start,
                    next: i,
                    kind: Kind::Space,
                });
            }
        } else if g.url_text
            && "/.?&#=_".contains(g.c)
            && i < text.len()
            && text[i].url_text
            && text[i].c != '/'
        {
            breaks.push(Break {
                end: i,
                next: i,
                kind: Kind::UrlPunctuation,
            });
        } else if g.c == '-' && !g.in_math && i < text.len() && text[i].c != ' ' {
            breaks.push(Break {
                end: i,
                next: i,
                kind: Kind::VisibleHyphen,
            });
        } else if dictionary && letter(g.c) {
            while i < text.len() && letter(text[i].c) {
                i += 1;
            }
            let word = &text[start..i];
            // Automatic hyphenation starts after the first word of a paragraph.
            if start == 0
                || word.len() < 2
                || g.style.face == Face::Mono
                || !word.iter().all(|c| !c.in_math && c.style == g.style)
                || word[1..].iter().any(|c| c.c.is_ascii_uppercase())
            {
                continue;
            }
            let mut lower = Vec::with_capacity(word.len());
            let mut boundaries = vec![0];
            for glyph in word {
                if let Some(sequence) = crate::fonts::ligature_text(glyph.c) {
                    lower.extend_from_slice(sequence.as_bytes());
                } else {
                    lower.push(glyph.c.to_ascii_lowercase() as u8);
                }
                boundaries.push(lower.len());
            }
            for byte in hyphenation::positions(&lower) {
                let Ok(pos) = boundaries.binary_search(&byte) else {
                    continue;
                };
                breaks.push(Break {
                    end: start + pos,
                    next: start + pos,
                    kind: Kind::DictionaryHyphen,
                });
            }
        }
    }
    breaks.push(Break {
        end: text.len(),
        next: text.len(),
        kind: Kind::End,
    });
    breaks
}

#[derive(Clone, Copy, Default)]
struct Measure {
    width: f64,
    stretch: f64,
    shrink: f64,
    fills: usize,
}

#[derive(Clone, Copy)]
struct Path {
    cost: f64,
    previous: usize,
    fitness: usize,
}

// Quantize the glue ratio before cubing it. This integer determines both
// the line penalty and the fitness class used to compare adjacent lines.
fn badness(ratio: f64) -> f64 {
    let scaled = (ratio.abs() * 297.).floor();
    if scaled > 1290. {
        10_000.
    } else {
        ((scaled.powi(3) + 131_072.) / 262_144.).floor()
    }
}

fn best_path(
    text: &[Glyph],
    sums: &[Measure],
    width: f64,
    breaks: &[Break],
    tolerance: f64,
    emergency_stretch: f64,
) -> Option<Vec<Line>> {
    // Keep the best route into each spacing class: a subsequent line can
    // favor a slightly costlier predecessor with more similar spacing.
    let mut routes = vec![[None; 4]; breaks.len()];
    routes[0][1] = Some(Path {
        cost: 0.,
        previous: 0,
        fitness: 1,
    });
    for (i, &from) in breaks.iter().enumerate() {
        let incoming = routes[i];
        if incoming.iter().all(Option::is_none) {
            continue;
        }
        let start = sums[from.next];
        for (j, &to) in breaks.iter().enumerate().skip(i + 1) {
            let end = sums[to.end];
            let natural = end.width - start.width;
            let stretch = end.stretch - start.stretch;
            let shrink = end.shrink - start.shrink;
            if natural - shrink > width + 1e-8 {
                break;
            }
            let hyphen = if to.kind == Kind::DictionaryHyphen {
                Glyph::new('-', text[to.end - 1].style).width()
            } else {
                0.
            };
            let delta = width - natural - hyphen;
            let unbounded_stretch = to.kind == Kind::End || end.fills > start.fills;
            let ratio = if (delta >= 0. && unbounded_stretch) || delta.abs() < 1e-8 {
                0.
            } else if delta < 0. {
                delta / shrink
            } else {
                delta / (stretch + emergency_stretch)
            };
            let badness = badness(ratio);
            if ratio < -1. || badness > tolerance {
                continue;
            }
            let fitness: usize = if ratio < 0. && badness > 12. {
                0
            } else if ratio <= 0. || badness <= 12. {
                1
            } else if badness <= 99. {
                2
            } else {
                3
            };
            let mut demerits = (10. + badness).powi(2);
            if to.hyphenated() {
                demerits += 50.0_f64.powi(2);
            }
            if from.hyphenated() && to.hyphenated() {
                demerits += 10_000.;
            }
            if from.hyphenated() && to.kind == Kind::End {
                demerits += 5_000.;
            }
            for (previous_fitness, route) in incoming.iter().enumerate() {
                if let Some(route) = route {
                    let change = if fitness.abs_diff(previous_fitness) > 1 {
                        10_000.
                    } else {
                        0.
                    };
                    let cost = route.cost + demerits + change;
                    if routes[j][fitness].is_none_or(|old| cost < old.cost) {
                        routes[j][fitness] = Some(Path {
                            cost,
                            previous: i,
                            fitness: previous_fitness,
                        });
                    }
                }
            }
        }
    }
    let mut j = breaks.len() - 1;
    let mut route = routes[j]
        .iter()
        .flatten()
        .min_by(|a, b| a.cost.total_cmp(&b.cost))
        .copied()?;
    let mut lines = Vec::new();
    while j > 0 {
        let i = route.previous;
        lines.push(Line {
            start: breaks[i].next,
            end: breaks[j].end,
            insert_hyphen: breaks[j].kind == Kind::DictionaryHyphen,
        });
        j = i;
        route = routes[j][route.fitness]?;
    }
    lines.reverse();
    Some(lines)
}

pub(super) fn paragraph(text: &[Glyph], width: f64) -> Option<Vec<Line>> {
    let mut running = Measure::default();
    let mut sums = vec![running];
    for g in text {
        let advance = g.width();
        running.width += advance;
        if g.c == ' ' {
            let (stretch, shrink) = g.glue();
            running.stretch += stretch;
            running.shrink += shrink;
        }
        if g.c == '\t' {
            running.fills += 1;
        }
        sums.push(running);
    }
    let plain = opportunities(text, false);
    if let Some(lines) = best_path(text, &sums, width, &plain, 100., 0.) {
        return Some(lines);
    }
    let with_hyphens = opportunities(text, true);
    best_path(text, &sums, width, &with_hyphens, 200., 0.).or_else(|| {
        best_path(
            text,
            &sums,
            width,
            &with_hyphens,
            10_000.,
            text[0].style.size,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::badness;

    #[test]
    fn glue_rounding_preserves_the_adjacent_line_fitness_threshold() {
        assert_eq!(badness(-0.501), 12.);
        assert_eq!(badness(-0.503), 13.);
        assert_eq!(badness(1.), 100.);
        assert_eq!(badness(f64::INFINITY), 10_000.);
    }
}
