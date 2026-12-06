//! A small PDF backend for standard fonts, vector decorations and URI annotations.
use crate::article::Article;
use crate::fonts::{latin_modern, Font};
use crate::layout::{icon, Face, Mark, Page};
mod cff;
mod opentype;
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
            'ﬀ'..='ﬄ' => write!(escaped, "\\{:03o}", Font::index(c) + 32).unwrap(),
            '•' => escaped.push_str("\\225"),
            '\u{a0}' => escaped.push(' '),
            '±' => escaped.push_str("\\261"),
            '≥' => escaped.push_str("\\263"),
            c if crate::fonts::extended(c).is_some() => {
                write!(escaped, "\\{:03o}", crate::fonts::extended(c).unwrap().0).unwrap()
            }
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
        Face::Sans => 13,
        Face::SansBold => 14,
        Face::SansItalic => 15,
        Face::SansBoldItalic => 16,
    }
}

// PDF affine transforms map each box's local coordinates into its parent.
#[derive(Clone, Copy, PartialEq)]
struct Transform([f64; 6]);
impl Transform {
    const IDENTITY: Self = Self([1., 0., 0., 1., 0., 0.]);
    fn point(self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
    fn then_child(self, child: [f64; 6]) -> Self {
        let [a, b, c, d, _, _] = self.0;
        let [u, v, w, z, x, y] = child;
        let (e, f) = self.point(x, y);
        Self([
            a * u + c * v,
            b * u + d * v,
            a * w + c * z,
            b * w + d * z,
            e,
            f,
        ])
    }
}

fn visit(
    page: &Page,
    transform: Transform,
    leaf: &mut impl FnMut(&crate::layout::Positioned, Transform),
) {
    for mark in page {
        if let Mark::Rotated { placement, marks } = &mark.mark {
            let mut child = placement.matrix;
            child[4] += mark.x;
            child[5] += mark.y;
            visit(marks, transform.then_child(child), leaf);
        } else {
            leaf(mark, transform);
        }
    }
}

fn content(page: &Page) -> String {
    let mut stream = String::new();
    visit(page, Transform::IDENTITY, &mut |m, transform| {
        if transform != Transform::IDENTITY {
            let [a, b, c, d, e, f] = transform.0;
            writeln!(stream, "q {a:.8} {b:.8} {c:.8} {d:.8} {e:.3} {f:.3} cm").unwrap();
        }
        let (x, y) = (m.x, m.y);
        let color = match &m.mark {
            Mark::Shaped { style, .. } | Mark::Text { style, .. } => style.color,
            Mark::Circle { color, .. }
            | Mark::Rule { color, .. }
            | Mark::Delimiter { color, .. }
            | Mark::Radical { color, .. } => *color,
            Mark::PageStyle(_)
            | Mark::Anchor(_)
            | Mark::Note(_)
            | Mark::Rectangle { .. }
            | Mark::Image { .. } => None,
            Mark::Rotated { .. } => unreachable!(),
        };
        if let Some(color) = color {
            let [r, g, b] = color.map(|v| f64::from(v) / 255.);
            writeln!(stream, "q {r:.4} {g:.4} {b:.4} rg {r:.4} {g:.4} {b:.4} RG").unwrap();
        }
        match &m.mark {
            Mark::PageStyle(_) | Mark::Anchor(_) | Mark::Note(_) => (),
            Mark::Shaped { run, style } => {
                writeln!(stream, "BT /OT{} {:.4} Tf", run.font, style.size).unwrap();
                for cluster in run.glyphs.chunk_by(|a, b| a.cluster == b.cluster) {
                    let text = &run.text[cluster[0].cluster.clone()];
                    let actual = cluster.len() > 1 || cluster[0].actual_text;
                    if actual {
                        writeln!(stream, "/Span << /ActualText {} >> BDC", metadata(text)).unwrap();
                    }
                    for glyph in cluster {
                        writeln!(
                            stream,
                            "1 0 0 1 {:.4} {:.4} Tm <{:04X}> Tj",
                            x + glyph.x,
                            y + glyph.y,
                            glyph.cid
                        )
                        .unwrap();
                    }
                    if actual {
                        stream.push_str("EMC\n");
                    }
                }
                stream.push_str("ET\n");
            }
            Mark::Circle {
                radius: r, filled, ..
            } => {
                let (cx, cy) = (x + r, y + r);
                let k = r * 0.55228475;
                let (right, top) = (cx + r, cy + r);
                let op = if *filled { "f" } else { "S" };
                writeln!(stream,"q 0.4 w {right} {cy} m {right} {} {} {top} {cx} {top} c {} {top} {x} {} {x} {cy} c {x} {} {} {y} {cx} {y} c {} {y} {right} {} {right} {cy} c h {op} Q",cy+k,cx+k,cx-k,cy+k,cy-k,cx-k,cx+k,cy-k).unwrap();
            }
            Mark::Rectangle {
                width,
                height,
                stroke,
            } => {
                let op = if *stroke { "S" } else { "f" };
                writeln!(
                    stream,
                    "q 0.4 w {x:.3} {y:.3} {width:.3} {height:.3} re {op} Q"
                )
                .unwrap();
            }
            Mark::Rotated { .. } => unreachable!(),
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
        if transform != Transform::IDENTITY {
            stream.push_str("Q\n");
        }
    });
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
    encoded_stream(bytes, &format!("{attributes}{filter}"))
}

fn encoded_stream(bytes: &[u8], attributes: &str) -> Vec<u8> {
    let mut object = format!("<< /Length {}{attributes} >>\nstream\n", bytes.len()).into_bytes();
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
    let encoding = if codes.range(150..=154).next().is_some() {
        "<< /BaseEncoding /WinAnsiEncoding /Differences [150 /f_f /f_i /f_l /f_f_i /f_f_l] >>"
    } else {
        "/WinAnsiEncoding"
    };
    objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding {encoding} /FirstChar {first} /LastChar {last} /Widths [{widths}] /FontDescriptor {descriptor_id} 0 R >>").into_bytes());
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

pub fn encode(pages: &[Page], a: &Article) -> Result<Vec<u8>, String> {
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
        "",
        "",
        "",
        "",
        "",
        "",
        "Helvetica",
        "Helvetica-Bold",
        "Helvetica-Oblique",
        "Helvetica-BoldOblique",
    ];
    let mut standard = [false; 16];
    let mut extra_encoding = [false; 16];
    let mut resources = String::new();
    let mut embedded = BTreeMap::new();
    let mut uses_icons = false;
    let mut uses_radical = false;
    for page in pages {
        visit(page, Transform::IDENTITY, &mut |mark, _| {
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
                    let index = standard_resource(style.face) - 1;
                    standard[index] = true;
                    extra_encoding[index] |= text.contains(['İ', 'ş', 'Ş']);
                }
            }
        });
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
        } else if !extra_encoding[i] {
            "/Encoding /WinAnsiEncoding".to_owned()
        } else {
            "/Encoding << /BaseEncoding /WinAnsiEncoding /Differences [129 /Idotaccent 141 /scedilla /Scedilla] >>".to_owned()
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
    let fonts = a.fonts.borrow();
    for (id, font) in fonts
        .faces
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.unicode.is_empty())
    {
        let obj = opentype::embed(&mut objects, font)?;
        write!(resources, " /OT{id} {obj} 0 R").unwrap();
    }
    let mut images = String::new();
    let mut version = if fonts.faces.is_empty() { "1.4" } else { "1.6" };
    for (i, image) in a.images.items.iter().enumerate() {
        let raster_attrs = |width, height| {
            format!(" /Type /XObject /Subtype /Image /Width {width} /Height {height} /BitsPerComponent 8")
        };
        use crate::graphics::ImageData;
        let object = match &image.data {
            ImageData::Vector(form) => {
                version = version.max(form.version);
                let id = form.append(&mut objects);
                write!(images, " /Im{i} {id} 0 R").unwrap();
                continue;
            }
            ImageData::Raster {
                width,
                height,
                gray,
                pixels,
                alpha,
            } => {
                let attrs = raster_attrs(width, height);
                let mut mask = String::new();
                if !alpha.bytes.is_empty() {
                    objects.push(encoded_stream(
                        &alpha.bytes,
                        &format!("{attrs} /ColorSpace /DeviceGray{}", alpha.filter),
                    ));
                    mask = format!(" /SMask {} 0 R", objects.len());
                }
                let space = if *gray { "/DeviceGray" } else { "/DeviceRGB" };
                encoded_stream(
                    &pixels.bytes,
                    &format!("{attrs} /ColorSpace {space}{mask}{}", pixels.filter),
                )
            }
            ImageData::Jpeg {
                width,
                height,
                bytes,
                space,
                inverted,
            } => {
                let attrs = raster_attrs(width, height);
                let decode = if *inverted {
                    " /Decode [1 0 1 0 1 0 1 0]"
                } else {
                    ""
                };
                encoded_stream(
                    bytes,
                    &format!("{attrs} /Filter /DCTDecode /ColorSpace {space}{decode}"),
                )
            }
        };
        objects.push(object);
        write!(images, " /Im{i} {} 0 R", objects.len()).unwrap();
    }
    if !images.is_empty() {
        images = format!(" /XObject <<{images} >>");
    }
    let mut kids = String::new();
    let mut page_objects = Vec::new();
    for page in pages {
        let mut annots = String::new();
        visit(page, Transform::IDENTITY, &mut |m, transform| {
            let linked = match &m.mark {
                Mark::Text { style, width, .. } => Some((style, *width)),
                Mark::Shaped { style, run } => Some((style, run.width)),
                _ => None,
            };
            if let Some((style, width)) = linked {
                if let Some(link) = style.link {
                    let uri = &a.links[link];
                    write!(annots, "{} 0 R ", objects.len() + 1).unwrap();
                    let (left, right) = (m.x, m.x + width);
                    let bottom = m.y - style.size * 0.2;
                    let top = m.y + style.size * 0.93;
                    let corners = [(left, bottom), (left, top), (right, bottom), (right, top)]
                        .map(|(x, y)| transform.point(x, y));
                    let left = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                    let right = corners
                        .iter()
                        .map(|p| p.0)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let bottom = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
                    let top = corners
                        .iter()
                        .map(|p| p.1)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let action = if let Some(id) = a.internal_links.get(&link) {
                        format!("/Dest /section{id}")
                    } else {
                        format!("/A << /S /URI /URI {} >>", literal(uri))
                    };
                    objects.push(format!(
                        "<< /Type /Annot /Subtype /Link /Rect [{left:.3} {bottom:.3} {right:.3} {top:.3}] \
                         /Border [0 0 0] {action} >>"
                    ).into_bytes());
                }
            }
        });
        let id = objects.len() + 1;
        page_objects.push(id);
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
    if !a.internal_links.is_empty()
        || a.directory
            .iter()
            .any(|e| e.kind == crate::layout::contents::Kind::Bookmark)
    {
        let mut catalog = String::from("<< /Type /Catalog /Pages 2 0 R /Dests <<");
        for (i, entry) in a.directory.iter().enumerate() {
            write!(
                catalog,
                " /section{i} [{} 0 R /Fit]",
                page_objects[entry.physical]
            )
            .unwrap();
        }
        catalog.push_str(" >>");
        let bookmarks: Vec<_> = a
            .directory
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == crate::layout::contents::Kind::Bookmark)
            .collect();
        if !bookmarks.is_empty() {
            let root = objects.len() + 1;
            let count = bookmarks.len();
            objects.push(
                format!(
                    "<< /Type /Outlines /Count {count} /First {} 0 R /Last {} 0 R >>",
                    root + 1,
                    root + count
                )
                .into_bytes(),
            );
            for (j, (id, e)) in bookmarks.into_iter().enumerate() {
                let mut node = format!(
                    "<< /Title {} /Parent {root} 0 R /Dest /section{id}",
                    metadata(&e.title)
                );
                if j > 0 {
                    write!(node, " /Prev {} 0 R", root + j).unwrap();
                }
                if j + 1 < count {
                    write!(node, " /Next {} 0 R", root + j + 2).unwrap();
                }
                node.push_str(" >>");
                objects.push(node.into_bytes());
            }
            write!(catalog, " /Outlines {root} 0 R").unwrap();
        }
        catalog.push_str(" >>");
        objects[0] = catalog.into_bytes();
    }
    let mut extra_info = String::new();
    for (key, value) in &a.info {
        write!(extra_info, " /{key} {}", metadata(value)).unwrap();
    }
    let credits = if uses_icons {
        "/IconCredits (Icons adapted from Font Awesome Free 5.15.4 by Fonticons, Inc., https://fontawesome.com/, under CC BY 4.0, https://creativecommons.org/licenses/by/4.0/)"
    } else {
        ""
    };
    objects.push(
        format!(
            "<< /Title {} /Author {} /Producer {}{extra_info} {credits} >>",
            metadata(&a.title),
            metadata(&a.author),
            literal(env!("RAHUL_TEX_PDF_PRODUCER"))
        )
        .into_bytes(),
    );
    let info = objects.len();
    let mut doc = format!("%PDF-{version}\n").into_bytes();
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
    Ok(doc)
}
