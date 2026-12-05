//! Emit an uncompressed PDF with standard fonts, selectable text, and a classic xref table.
use crate::layout::{Face, Page};
use std::fmt::Write;

fn content(page: &Page) -> String {
    let mut stream = String::from("BT\n");
    for run in page {
        let font = match run.face {
            Face::Roman => 1,
            Face::Bold => 2,
            Face::Italic => 3,
            Face::Mono => 4,
        };
        writeln!(
            stream,
            "/F{font} {:.2} Tf\n1 0 0 1 {:.3} {:.3} Tm",
            run.size, run.x, run.y
        )
        .unwrap();
        stream.push('(');
        for c in run.text.chars() {
            if matches!(c, '(' | ')' | '\\') {
                stream.push('\\');
            }
            stream.push(c);
        }
        stream.push_str(") Tj\n");
    }
    stream.push_str("ET\n");
    stream
}

pub fn encode(pages: &[Page]) -> Vec<u8> {
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        String::new(),
    ];
    for font in ["Times-Roman", "Times-Bold", "Times-Italic", "Courier"] {
        objects.push(format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"
        ));
    }
    let mut kids = String::new();
    for page in pages {
        let id = objects.len() + 1;
        write!(kids, "{id} 0 R ").unwrap();
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>",
            id + 1
        ));
        let stream = content(page);
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{kids}] /Count {} /MediaBox [0 0 612 792] \
        /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> >> >>",
        pages.len()
    );
    let mut doc = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(doc.len());
        writeln!(doc, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let xref = doc.len();
    let count = offsets.len() + 1;
    writeln!(doc, "xref\n0 {count}\n0000000000 65535 f ").unwrap();
    for offset in offsets {
        writeln!(doc, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(
        doc,
        "trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF"
    )
    .unwrap();
    doc.into_bytes()
}
