//! A small PDF backend for standard fonts, vector decorations and URI annotations.
use crate::article::Article;
use crate::layout::{icon, Face, Mark, Page};
use std::fmt::Write;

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
fn icon_path(c: char) -> &'static str {
    match c {
        '✉' => "0.4 1.2 9.2 7 re S 0.6 8 m 5 4 l 9.4 8 l S",
        '🌐' => "5 0.5 m 11 0.5 11 9.5 5 9.5 c -1 9.5 -1 0.5 5 0.5 c S 5 0.5 m 2.4 3 2.4 7 5 9.5 c 7.6 7 7.6 3 5 0.5 c S 0.5 5 m 9.5 5 l S",
        '☎' => "1 8.5 m 1.6 9.5 2.5 9.7 3.1 9.2 c 4.5 7.1 l 3.6 5.9 l 4.5 4 5.9 2.9 7.1 2.8 c 8.1 4 l 9.8 2.4 l 9.4 0.7 8.2 0.1 7 0.5 c 3.6 1.6 0.5 5.2 1 8.5 c f",
        _ => "0.5 0.5 9 9 re S BT /F2 7 Tf 1 0 0 1 2 2 Tm (in) Tj ET",
    }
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
            Mark::Text { style, text, .. } => {
                stream.push_str("q\n");
                if style.link.is_some() && a.color_links {
                    let [r, g, b] = a.link_color.map(|v| f64::from(v) / 255.);
                    writeln!(stream, "{r:.4} {g:.4} {b:.4} rg {r:.4} {g:.4} {b:.4} RG").unwrap();
                }
                if let Some(c) = text.chars().next().filter(|&c| icon(c)) {
                    let s = style.size / 10.;
                    writeln!(
                        stream,
                        "{s:.3} 0 0 {s:.3} {x:.3} {y:.3} cm 0.65 w {}",
                        icon_path(c)
                    )
                    .unwrap();
                } else {
                    let font = match style.face {
                        Face::Roman => 1,
                        Face::Bold => 2,
                        Face::Italic => 3,
                        Face::Mono => 4,
                        Face::BoldItalic => 5,
                        Face::Symbol => 6,
                    };
                    writeln!(
                        stream,
                        "BT /F{font} {:.3} Tf 1 0 0 1 {x:.3} {y:.3} Tm {} Tj ET",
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

pub fn encode(pages: &[Page], a: &Article) -> Vec<u8> {
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::new(),
    ];
    for font in [
        "Times-Roman",
        "Times-Bold",
        "Times-Italic",
        "Courier",
        "Times-BoldItalic",
        "Symbol",
    ] {
        let encoding = if font == "Symbol" {
            ""
        } else {
            "/Encoding /WinAnsiEncoding"
        };
        objects.push(format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{font} {encoding} >>"
        ));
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
                    ));
                }
            }
        }
        let id = objects.len() + 1;
        write!(kids, "{id} 0 R ").unwrap();
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Annots [{annots}] >>",
            id + 1
        ));
        let stream = content(page, a);
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 {:.3} {:.3}] \
         /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R /F5 7 0 R /F6 8 0 R >> >> >>",
        pages.len(), a.width, a.height
    );
    objects.push(format!(
        "<< /Title {} /Author {} /Producer (Rahul TeX) >>",
        metadata(&a.title),
        metadata(&a.author)
    ));
    let info = objects.len();
    let mut doc = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(doc.len());
        writeln!(doc, "{} 0 obj\n{obj}\nendobj", i + 1).unwrap();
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
    doc.into_bytes()
}
