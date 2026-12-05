//! The same metrics are used to wrap lines and to describe the embedded fonts in the PDF.
use crate::layout::{Face, Style};
mod metrics;

pub struct Font {
    pub resource: usize,
    pub name: &'static str,
    pub descriptor: &'static str,
    pub widths: [u16; 118],
    pub above: [u16; 118],
    pub below: [u16; 118],
    pub glyphs: &'static [u8],
}

pub fn bibliography_width(s: &str) -> Option<i32> {
    s.bytes().try_fold(0_i32, |sum, c| {
        if c.is_ascii_whitespace() && c != b' ' {
            return Some(sum);
        }
        if !(32..=126).contains(&c) {
            return None;
        }
        sum.checked_add(i32::from(metrics::FONTS[0].widths[usize::from(c - 32)]))
    })
}

impl Font {
    pub fn index(c: char) -> usize {
        let code = match c {
            '\u{a0}' => 32,
            '’' => 146,
            '•' => 149,
            _ => c as usize,
        };
        code - 32
    }
}

pub fn latin_modern(style: Style) -> Option<&'static Font> {
    if !style.latin_modern {
        return None;
    }
    let index = match style.face {
        Face::Roman => 0,
        Face::Bold if style.size >= 12. => 5,
        Face::Bold => 1,
        Face::Italic => 2,
        Face::Mono => 3,
        Face::BoldItalic => 4,
        Face::Symbol => return None,
    };
    Some(&metrics::FONTS[index])
}
