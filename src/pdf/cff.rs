//! A single-font CFF1 program with a custom charset and independent Type 2
//! charstrings. The bundled data already contains expanded subroutines.
use crate::fonts::Font;
use std::collections::BTreeSet;

pub(super) fn subset_name(font: &Font, codes: &BTreeSet<u8>) -> String {
    // Generate a reproducible PDF subset tag from the face and its encoding.
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in font.name.bytes().chain(codes.iter().copied()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    let tag: String = (0..6)
        .map(|_| {
            let letter = b'A' + (hash % 26) as u8;
            hash /= 26;
            char::from(letter)
        })
        .collect();
    format!("{tag}+{}", font.name)
}

/// Write a CFF INDEX. Offsets start at one and include a terminal offset.
fn index(out: &mut Vec<u8>, entries: &[&[u8]]) {
    out.extend_from_slice(&(entries.len() as u16).to_be_bytes());
    if entries.is_empty() {
        return;
    }
    let end = 1 + entries.iter().map(|e| e.len()).sum::<usize>();
    let bytes = if end <= 255 {
        1
    } else if end <= 65535 {
        2
    } else {
        4
    };
    out.push(bytes as u8);
    let mut offset = 1_u32;
    out.extend_from_slice(&offset.to_be_bytes()[4 - bytes..]);
    for entry in entries {
        offset += entry.len() as u32;
        out.extend_from_slice(&offset.to_be_bytes()[4 - bytes..]);
    }
    for entry in entries {
        out.extend_from_slice(entry);
    }
}

fn operand(out: &mut Vec<u8>, value: usize) {
    out.push(29); // DICT longint, independent of the final offset.
    out.extend_from_slice(&(value as i32).to_be_bytes());
}

pub(super) fn program(font: &Font, codes: &BTreeSet<u8>, name: &str) -> Vec<u8> {
    let data = font.glyphs;
    let private_len = u16::from_be_bytes([data[8], data[9]]) as usize;
    let private = &data[10..10 + private_len];
    let mut records = &data[10 + private_len..];
    let mut programs = Vec::new();
    let mut charset = vec![0]; // format 0: standard string IDs, in glyph order.
    let ligatures = (150..=154).take(if font.widths[118] == 0 { 0 } else { 5 });
    for code in std::iter::once(0)
        .chain(32..=126)
        .chain([146, 149])
        .chain(ligatures)
    {
        let sid = &records[..2];
        let len = u16::from_be_bytes([records[2], records[3]]) as usize;
        if code == 0 || codes.contains(&code) {
            programs.push(&records[4..4 + len]);
            if code != 0 {
                charset.extend_from_slice(sid);
            }
        }
        records = &records[4 + len..];
    }
    debug_assert!(records.is_empty());
    let mut strings = Vec::new();
    index(&mut strings, &programs);

    let mut out = vec![1, 0, 4, 4];
    index(&mut out, &[name.as_bytes()]);
    let mut top = Vec::new();
    let (coordinates, _) = data[..8].as_chunks::<2>();
    for coordinate in coordinates {
        top.push(28); // DICT shortint
        top.extend_from_slice(coordinate);
    }
    top.push(5); // FontBBox

    // Longint operands keep the dictionary length constant while its offsets are measured.
    let top_dict = |charset_at, strings_at, private_at| {
        let mut dict = top.clone();
        operand(&mut dict, charset_at);
        dict.push(15); // charset
        operand(&mut dict, strings_at);
        dict.push(17); // CharStrings
        operand(&mut dict, private_len);
        operand(&mut dict, private_at);
        dict.push(18); // Private
        dict
    };
    let mut measured = Vec::new();
    index(&mut measured, &[&top_dict(0, 0, 0)]);
    let mut names = Vec::new();
    if codes.range(150..=154).next().is_some() {
        index(&mut names, &[b"f_f", b"f_i", b"f_l", b"f_f_i", b"f_f_l"]);
    } else {
        index(&mut names, &[]);
    }
    let charset_at = out.len() + measured.len() + names.len() + 2;
    let strings_at = charset_at + charset.len();
    let private_at = strings_at + strings.len();
    index(&mut out, &[&top_dict(charset_at, strings_at, private_at)]);
    out.extend(names);
    index(&mut out, &[]); // Global Subr INDEX
    out.extend(charset);
    out.extend(strings);
    out.extend_from_slice(private);
    out
}
