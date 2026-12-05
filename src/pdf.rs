//! A small PDF backend for standard fonts, vector decorations and URI annotations.
use crate::article::Article;
use crate::fonts::{latin_modern, Font};
use crate::layout::{icon, Face, Mark, Page};
mod cff;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::io::Write as IoWrite;

fn literal(s: &str) -> String {
    let mut escaped = String::from("(");
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                escaped.push('\\');
                escaped.push(c);
            }
            '’' => escaped.push_str("\\222"),
            '•' => escaped.push_str("\\225"),
            '\u{a0}' => escaped.push(' '),
            '±' => escaped.push_str("\\261"),
            '≥' => escaped.push_str("\\263"),
            _ => escaped.push(c),
        }
    }
    escaped.push(')');
    escaped
}
fn metadata(s: &str) -> String {
    let mut hex = String::from("<FEFF");
    for unit in s.encode_utf16() {
        write!(hex, "{unit:04X}").unwrap();
    }
    hex.push('>');
    hex
}
fn standard_resource(face: Face) -> usize {
    match face {
        Face::Roman => 1,
        Face::Bold => 2,
        Face::Italic => 3,
        Face::Mono => 4,
        Face::BoldItalic => 5,
        Face::Symbol => 6,
    }
}

fn content(page: &Page) -> String {
    let mut stream = String::new();
    for m in page {
        let (x, y) = (m.x, m.y);
        let color = match &m.mark {
            Mark::Text { style, .. } => style.color,
            Mark::Rule { color, .. }
            | Mark::Delimiter { color, .. }
            | Mark::Radical { color, .. } => *color,
            Mark::Image { .. } => None,
        };
        if let Some(color) = color {
            let [r, g, b] = color.map(|v| f64::from(v) / 255.);
            writeln!(stream, "q {r:.4} {g:.4} {b:.4} rg {r:.4} {g:.4} {b:.4} RG").unwrap();
        }
        match &m.mark {
            Mark::Delimiter {
                ch,
                scale_x,
                scale_y,
                ..
            } => {
                writeln!(
                    stream,
                    "BT /F1 1 Tf {scale_x:.3} 0 0 {scale_y:.3} {x:.3} {y:.3} Tm {} Tj ET",
                    literal(&ch.to_string())
                )
                .unwrap();
            }
            Mark::Radical { size, .. } => {
                writeln!(
                    stream,
                    "BT /Radical {size:.3} Tf 1 0 0 1 {x:.3} {y:.3} Tm (R) Tj ET"
                )
                .unwrap();
            }
            Mark::Image { id, placement } => {
                let [a, b, c, d, e, f] = placement.matrix;
                let (x, y) = (x + e, y + f);
                if b == 0. && c == 0. {
                    writeln!(stream, "q {a:.3} 0 0 {d:.3} {x:.3} {y:.3} cm /Im{id} Do Q").unwrap();
                } else {
                    writeln!(
                        stream,
                        "q {a:.3} {b:.3} {c:.3} {d:.3} {x:.3} {y:.3} cm /Im{id} Do Q"
                    )
                    .unwrap();
                }
            }
            Mark::Rule {
                width, thickness, ..
            } => {
                writeln!(
                    stream,
                    "q {thickness:.3} w {x:.3} {y:.3} m {:.3} {y:.3} l S Q",
                    x + width
                )
                .unwrap();
            }
            Mark::Text {
                style,
                text,
                word_spacing,
                ..
            } => {
                stream.push_str("q\n");
                if let Some(icon) = text.chars().next().and_then(crate::icons::lookup) {
                    let scale = style.size / 512.;
                    let top = y + 448. * scale;
                    writeln!(
                        stream,
                        "{scale:.8} 0 0 -{scale:.8} {x:.3} {top:.3} cm\n{}",
                        icon.path
                    )
                    .unwrap();
                } else {
                    let font = latin_modern(*style)
                        .map_or_else(|| standard_resource(style.face), |f| f.resource);
                    let spacing = if *word_spacing == 0. {
                        String::new()
                    } else {
                        format!("{word_spacing:.5} Tw ")
                    };
                    writeln!(
                        stream,
                        "BT {spacing}/F{font} {:.3} Tf 1 0 0 1 {x:.3} {y:.3} Tm {} Tj ET",
                        style.size,
                        literal(text)
                    )
                    .unwrap();
                }
                stream.push_str("Q\n");
            }
        }
        if color.is_some() {
            stream.push_str("Q\n");
        }
    }
    stream
}

/// Keep small streams raw if a zlib header and PDF filter would cost more.
fn stream_object(data: &[u8], attributes: &str) -> Vec<u8> {
    const FILTER: &str = " /Filter /FlateDecode";
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
    let (bytes, filter) = if compressed.len() + FILTER.len() < data.len() {
        (compressed.as_slice(), FILTER)
    } else {
        (data, "")
    };
    let mut object = format!(
        "<< /Length {}{attributes}{filter} >>\nstream\n",
        bytes.len()
    )
    .into_bytes();
    object.extend_from_slice(bytes);
    object.extend_from_slice(b"\nendstream");
    object
}

fn embed_font(objects: &mut Vec<Vec<u8>>, font: &Font, codes: &BTreeSet<u8>) -> usize {
    let name = cff::subset_name(font, codes);
    let program = cff::program(font, codes, &name);
    let program_id = objects.len() + 1;
    objects.push(stream_object(&program, " /Subtype /Type1C"));
    let descriptor_id = objects.len() + 1;
    objects.push(
        format!(
            "<< /Type /FontDescriptor /FontName /{name} {} /FontFile3 {program_id} 0 R >>",
            font.descriptor
        )
        .into_bytes(),
    );
    let first = *codes.first().expect("used font has glyphs");
    let last = *codes.last().unwrap();
    let widths = font.widths[usize::from(first - 32)..=usize::from(last - 32)]
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding /FirstChar {first} /LastChar {last} /Widths [{widths}] /FontDescriptor {descriptor_id} 0 R >>").into_bytes());
    objects.len()
}

// A scalable, searchable radical. Its upper horizontal joins the rule over the
// radicand at 0.91 em, independently of fonts installed on the PDF viewer.
fn radical_font(objects: &mut Vec<Vec<u8>>) -> usize {
    let glyph = b"550 0 0 -25 562 932 d1\n18 420 m 128 485 l 240 65 l 478 930 l 550 930 l 550 890 l 507 890 l 251 -20 l 212 -20 l 101 436 l 35 396 l h f";
    objects.push(stream_object(glyph, ""));
    let program = objects.len();
    let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /RahulTeXRadical def /CMapType 2 def\n1 begincodespacerange <00> <FF> endcodespacerange\n1 beginbfchar <52> <221A> endbfchar\nendcmap CMapName currentdict /CMap defineresource pop end end";
    objects.push(stream_object(cmap, ""));
    let mapping = objects.len();
    objects.push(format!("<< /Type /Font /Subtype /Type3 /FontBBox [0 -25 562 932] /FontMatrix [0.001 0 0 0.001 0 0] /Resources << >> /FirstChar 82 /LastChar 82 /Widths [550] /Encoding << /Type /Encoding /Differences [82 /radical] >> /CharProcs << /radical {program} 0 R >> /ToUnicode {mapping} 0 R >>").into_bytes());
    objects.len()
}

pub fn encode(pages: &[Page], a: &Article) -> Vec<u8> {
    let mut objects = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(), Vec::new()];
    // The supported Symbol operator uses a non-Unicode PDF character code.
    const SYMBOL_MAP: &str = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
        /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
        /CMapName /RahulTeXSymbol def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
        1 beginbfchar\n<B3> <2265>\nendbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend end\n";
    let standard_fonts = [
        "Times-Roman",
        "Times-Bold",
        "Times-Italic",
        "Courier",
        "Times-BoldItalic",
        "Symbol",
    ];
    let mut standard = [false; 6];
    let mut resources = String::new();
    let mut embedded = BTreeMap::new();
    let mut uses_icons = false;
    let mut uses_radical = false;
    for mark in pages.iter().flatten() {
        if matches!(mark.mark, Mark::Delimiter { .. }) {
            standard[0] = true;
        }
        if matches!(mark.mark, Mark::Radical { .. }) {
            uses_radical = true;
        }
        if let Mark::Text { style, text, .. } = &mark.mark {
            if text.chars().next().is_some_and(icon) {
                uses_icons = true;
            } else if let Some(font) = latin_modern(*style) {
                let (_, codes) = embedded
                    .entry(font.resource)
                    .or_insert_with(|| (font, BTreeSet::new()));
                codes.extend(text.chars().map(|c| (Font::index(c) + 32) as u8));
            } else {
                standard[standard_resource(style.face) - 1] = true;
            }
        }
    }
    for (i, font) in standard_fonts
        .iter()
        .enumerate()
        .filter(|(i, _)| standard[*i])
    {
        let encoding = if *font == "Symbol" {
            objects.push(
                format!(
                    "<< /Length {} >>\nstream\n{SYMBOL_MAP}endstream",
                    SYMBOL_MAP.len()
                )
                .into_bytes(),
            );
            format!("/ToUnicode {} 0 R", objects.len())
        } else {
            "/Encoding /WinAnsiEncoding".to_owned()
        };
        objects.push(
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /{font} {encoding} >>").into_bytes(),
        );
        write!(resources, " /F{} {} 0 R", i + 1, objects.len()).unwrap();
    }
    if uses_radical {
        write!(resources, " /Radical {} 0 R", radical_font(&mut objects)).unwrap();
    }
    for (resource, (font, codes)) in embedded {
        write!(
            resources,
            " /F{resource} {} 0 R",
            embed_font(&mut objects, font, &codes)
        )
        .unwrap();
    }
    let mut images = String::new();
    for (i, image) in a.images.items.iter().enumerate() {
        let attrs = format!(
            " /Type /XObject /Subtype /Image /Width {} /Height {} /BitsPerComponent 8",
            image.width, image.height
        );
        let mut mask = String::new();
        if !image.alpha.is_empty() {
            objects.push(stream_object(
                &image.alpha,
                &format!("{attrs} /ColorSpace /DeviceGray"),
            ));
            mask = format!(" /SMask {} 0 R", objects.len());
        }
        let space = if image.gray {
            "/DeviceGray"
        } else {
            "/DeviceRGB"
        };
        objects.push(stream_object(
            &image.pixels,
            &format!("{attrs} /ColorSpace {space}{mask}"),
        ));
        write!(images, " /Im{i} {} 0 R", objects.len()).unwrap();
    }
    if !images.is_empty() {
        images = format!(" /XObject <<{images} >>");
    }
    let mut kids = String::new();
    for page in pages {
        let mut annots = String::new();
        for m in page {
            if let Mark::Text { style, width, .. } = &m.mark {
                if let Some(link) = style.link {
                    let uri = &a.links[link];
                    write!(annots, "{} 0 R ", objects.len() + 1).unwrap();
                    let (left, right) = (m.x, m.x + width);
                    let bottom = m.y - style.size * 0.2;
                    let top = m.y + style.size * 0.93;
                    let target = literal(uri);
                    objects.push(format!(
                        "<< /Type /Annot /Subtype /Link /Rect [{left:.3} {bottom:.3} {right:.3} {top:.3}] \
                         /Border [0 0 0] /A << /S /URI /URI {target} >> >>"
                    ).into_bytes());
                }
            }
        }
        let id = objects.len() + 1;
        write!(kids, "{id} 0 R ").unwrap();
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Annots [{annots}] >>",
                id + 1
            )
            .into_bytes(),
        );
        objects.push(stream_object(content(page).as_bytes(), ""));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 {:.3} {:.3}] \
         /Resources << /Font << {resources} >>{images} >> >>",
        pages.len(),
        a.page.width,
        a.page.height
    )
    .into_bytes();
    let credits = if uses_icons {
        "/IconCredits (Icons adapted from Font Awesome Free 5.15.4 by Fonticons, Inc., https://fontawesome.com/, under CC BY 4.0, https://creativecommons.org/licenses/by/4.0/)"
    } else {
        ""
    };
    objects.push(
        format!(
            "<< /Title {} /Author {} /Producer (Rahul TeX) {credits} >>",
            metadata(&a.title),
            metadata(&a.author)
        )
        .into_bytes(),
    );
    let info = objects.len();
    let mut doc = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(doc.len());
        writeln!(doc, "{} 0 obj", i + 1).unwrap();
        doc.extend(obj);
        doc.extend_from_slice(b"\nendobj\n");
    }
    let xref = doc.len();
    let count = offsets.len() + 1;
    writeln!(doc, "xref\n0 {count}\n0000000000 65535 f ").unwrap();
    for off in offsets {
        writeln!(doc, "{off:010} 00000 n ").unwrap();
    }
    writeln!(
        doc,
        "trailer\n<< /Size {count} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF"
    )
    .unwrap();
    doc
}
