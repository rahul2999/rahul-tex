//! Embed the shaped glyph IDs as a searchable Identity-H CID font.
use super::stream_object;
use crate::fonts::opentype::Font;
use rustybuzz::ttf_parser as ttf;
use std::fmt::Write;

pub fn embed(objects: &mut Vec<Vec<u8>>, font: &Font) -> Result<usize, String> {
    let face = ttf::Face::parse(&font.data, font.index).map_err(|_| "invalid selected font")?;
    let subset = subsetter::subset(&font.data, font.index, &font.glyphs)
        .map_err(|e| format!("could not subset {}: {e}", font.name))?;
    let cff = face.tables().cff.is_some();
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
    let units = |n: i32| (f64::from(n) * 1000. / f64::from(face.units_per_em())).round() as i32;
    let bb = face.global_bounding_box();
    let file = if cff { "FontFile3" } else { "FontFile2" };
    objects.push(format!("<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [{} {} {} {}] /Ascent {} /Descent {} /CapHeight {} /ItalicAngle {} /StemV 80 /{file} {program} 0 R >>",
        units(bb.x_min.into()), units(bb.y_min.into()), units(bb.x_max.into()), units(bb.y_max.into()),
        units(face.ascender().into()), units(face.descender().into()), units(face.capital_height().unwrap_or(face.ascender()).into()),face.italic_angle()).into_bytes());
    let descriptor = objects.len();
    let widths: Vec<_> = font
        .glyphs
        .remapped_gids()
        .map(|gid| {
            units(
                face.glyph_hor_advance(ttf::GlyphId(gid))
                    .unwrap_or(0)
                    .into(),
            )
            .to_string()
        })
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
