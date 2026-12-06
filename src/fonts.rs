pub mod opentype;
// The same metrics are used to wrap lines and to describe the embedded fonts in the PDF.
use crate::layout::{Face, Style};
mod metrics;

/// WinAnsi characters outside the bundled Latin Modern subsets, with a base
/// letter for advances shared by accented and unaccented standard-font glyphs.
pub fn extended(c: char) -> Option<(u8, char)> {
    let base = match c {
        'À'..='Å' => 'A',
        'à'..='å' => 'a',
        'Ç' => 'C',
        'ç' => 'c',
        'È'..='Ë' => 'E',
        'è'..='ë' => 'e',
        'Ì'..='Ï' => 'I',
        'ì'..='ï' => 'i',
        'Ñ' => 'N',
        'ñ' => 'n',
        'Ò'..='Ö' => 'O',
        'ò'..='ö' => 'o',
        'Ù'..='Ü' => 'U',
        'ù'..='ü' => 'u',
        'Ý' => 'Y',
        'ý' | 'ÿ' => 'y',
        'Ø' => 'O',
        'ø' => 'o',
        'İ' => return Some((129, 'I')),
        'Ş' => return Some((142, 'S')),
        'ş' => return Some((141, 's')),
        '‘' => return Some((145, '\'')),
        '“' => return Some((147, '"')),
        '”' => return Some((148, '"')),
        '–' => return Some((150, '-')),
        '—' => return Some((151, '-')),
        '…' => return Some((133, '.')),
        _ => return None,
    };
    Some((c as u8, base))
}

pub struct Font {
    pub resource: usize,
    pub quad: f64,
    pub name: &'static str,
    pub descriptor: &'static str,
    pub widths: [u16; 123],
    pub above: [u16; 123],
    pub below: [u16; 123],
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
            'ﬀ'..='ﬄ' => 150 + (c as usize - 'ﬀ' as usize),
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
        Face::Roman if style.size >= 11. * 72. / 72.27 => 6,
        Face::Roman => 0,
        Face::Bold if style.size >= 11. * 72. / 72.27 => 5,
        Face::Bold => 1,
        Face::Italic => 2,
        Face::Mono => 3,
        Face::BoldItalic => 4,
        Face::Symbol | Face::Sans | Face::SansBold | Face::SansItalic | Face::SansBoldItalic => {
            return None
        }
    };
    Some(&metrics::FONTS[index])
}

pub fn ligature_text(c: char) -> Option<&'static str> {
    Some(match c {
        'ﬀ' => "ff",
        'ﬁ' => "fi",
        'ﬂ' => "fl",
        'ﬃ' => "ffi",
        'ﬄ' => "ffl",
        _ => return None,
    })
}
