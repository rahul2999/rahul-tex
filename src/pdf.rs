//! A small PDF backend for standard fonts, vector decorations and URI annotations.
use crate::article::Article;
use crate::fonts::{latin_modern, Font};
use crate::layout::{icon, Face, Mark, Page};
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
fn content(page: &Page, a: &Article) -> String {
    let mut stream = String::new();
    for m in page {
        let (x, y) = (m.x, m.y);
        match &m.mark {
            Mark::Rule { width, thickness } => {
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
                if style.link.is_some() && a.color_links {
                    let [r, g, b] = a.link_color.map(|v| f64::from(v) / 255.);
                    writeln!(stream, "{r:.4} {g:.4} {b:.4} rg {r:.4} {g:.4} {b:.4} RG").unwrap();
                }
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
                    let font = latin_modern(*style).map_or_else(
                        || match style.face {
                            Face::Roman => 1,
                            Face::Bold => 2,
                            Face::Italic => 3,
                            Face::Mono => 4,
                            Face::BoldItalic => 5,
                            Face::Symbol => 6,
                        },
                        |f| f.resource,
                    );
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
    }
    stream
}

/// PDF embeds the three PFB payloads without their six-byte record headers.
fn embed_font(objects: &mut Vec<Vec<u8>>, font: &Font) -> usize {
    let [clear, encrypted, trailer] = font.segments;
    let size = clear + encrypted + trailer;
    let program_id = objects.len() + 1;
    let mut stream = format!(
        "<< /Length {size} /Length1 {clear} /Length2 {encrypted} /Length3 {trailer} >>\nstream\n"
    )
    .into_bytes();
    let mut start = 0;
    for len in font.segments {
        start += 6;
        stream.extend_from_slice(&font.program[start..start + len]);
        start += len;
    }
    stream.extend_from_slice(b"\nendstream");
    objects.push(stream);
    let descriptor_id = objects.len() + 1;
    let name = font.name;
    objects.push(
        format!(
            "<< /Type /FontDescriptor /FontName /{name} {} /FontFile {program_id} 0 R >>",
            font.descriptor
        )
        .into_bytes(),
    );
    let widths = font
        .widths
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 149 /Widths [{widths}] /FontDescriptor {descriptor_id} 0 R >>").into_bytes());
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
    let cmap_id = objects.len() + standard_fonts.len() + 1;
    let symbol_encoding = format!("/ToUnicode {cmap_id} 0 R");
    for font in standard_fonts {
        let encoding = if font == "Symbol" {
            symbol_encoding.as_str()
        } else {
            "/Encoding /WinAnsiEncoding"
        };
        objects.push(
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /{font} {encoding} >>").into_bytes(),
        );
    }
    objects.push(
        format!(
            "<< /Length {} >>\nstream\n{SYMBOL_MAP}endstream",
            SYMBOL_MAP.len()
        )
        .into_bytes(),
    );
    let mut resources = String::from("/F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R /F5 7 0 R /F6 8 0 R");
    let mut embedded = std::collections::BTreeMap::new();
    let mut uses_icons = false;
    for mark in pages.iter().flatten() {
        if let Mark::Text { style, text, .. } = &mark.mark {
            if text.chars().next().is_some_and(icon) {
                uses_icons = true;
            } else if let Some(font) = latin_modern(*style) {
                embedded.insert(font.resource, font);
            }
        }
    }
    for (resource, font) in embedded {
        write!(
            resources,
            " /F{resource} {} 0 R",
            embed_font(&mut objects, font)
        )
        .unwrap();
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
        let stream = content(page, a);
        objects.push(
            format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()).into_bytes(),
        );
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 {:.3} {:.3}] \
         /Resources << /Font << {resources} >> >> >>",
        pages.len(),
        a.width,
        a.height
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
