//! Embed the shaped glyph IDs as a searchable Identity-H CID font.
use super::stream_object;
use crate::fonts::opentype::Font;
use harfrust::GlyphId;
use std::fmt::Write;

pub fn embed(objects: &mut Vec<Vec<u8>>, font: &Font) -> Result<usize, String> {
    let face = &font.shaping;
    let subset = subsetter::subset(&font.data, font.index, &font.glyphs)
        .map_err(|e| format!("could not subset {}: {e}", font.name))?;
    let cff = face.tables().cff_data().is_some();
    let attrs = if cff {
        " /Subtype /OpenType".to_string()
    } else {
        format!(" /Length1 {}", subset.len())
    };
    objects.push(stream_object(&subset, &attrs));
    let program = objects.len();
    let hash = subset.iter().fold(2166136261_u32, |v, b| {
        (v ^ u32::from(*b)).wrapping_mul(16777619)
    });
    let tag: String = (0..6)
        .map(|n| char::from(b'A' + ((hash >> (5 * n)) % 26) as u8))
        .collect();
    let safe_name: String = font
        .name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let name = format!("{tag}+{safe_name}");
    // PDF descriptors and CID widths use a 1000-unit em for every embedded face.
    let metrics = face.metrics().scaled_f32(1000.);
    let glyphs = face.glyph_metrics().scaled_f32(1000.);
    let bb = metrics.bounds();
    let line = metrics.h_line().ok_or("font lacks horizontal metrics")?;
    let cap_height = metrics.cap_height().unwrap_or(line.ascender);
    let italic_angle = face
        .style_metrics()
        .italic_angle
        .map_or(0., |angle| angle.to_f64());
    let file = if cff { "FontFile3" } else { "FontFile2" };
    objects.push(format!("<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [{} {} {} {}] /Ascent {} /Descent {} /CapHeight {} /ItalicAngle {} /StemV 80 /{file} {program} 0 R >>",
        bb.x_min.round(), bb.y_min.round(), bb.x_max.round(), bb.y_max.round(),
        line.ascender.round(), line.descender.round(), cap_height.round(), italic_angle).into_bytes());
    let descriptor = objects.len();
    let widths: Vec<_> = font
        .glyphs
        .remapped_gids()
        .map(|gid| (glyphs.h_advance(GlyphId::new(gid.into())).round() as i32).to_string())
        .collect();
    let kind = if cff { "CIDFontType0" } else { "CIDFontType2" };
    let identity = if cff { "" } else { "/CIDToGIDMap /Identity" };
    objects.push(format!("<< /Type /Font /Subtype /{kind} /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /W [0 [{}]] {identity} >>",widths.join(" ")).into_bytes());
    let descendant = objects.len();
    let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /RahulUnicode def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
    let pairs: Vec<_> = font.unicode.iter().collect();
    for chunk in pairs.chunks(100) {
        writeln!(cmap, "{} beginbfchar", chunk.len()).unwrap();
        for (cid, text) in chunk {
            write!(cmap, "<{cid:04X}> <").unwrap();
            for unit in text.encode_utf16() {
                write!(cmap, "{unit:04X}").unwrap();
            }
            cmap.push_str(">\n");
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    objects.push(stream_object(cmap.as_bytes(), ""));
    let mapping = objects.len();
    objects.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{descendant} 0 R] /ToUnicode {mapping} 0 R >>").into_bytes());
    Ok(objects.len())
}
