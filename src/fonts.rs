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
    pub program: &'static [u8],
    pub segments: [usize; 3],
}

impl Font {
    pub fn index(c: char) -> usize {
        let code = match c {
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
