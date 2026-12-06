//! Shape selectable text with a project or system OpenType face. Font discovery
//! runs only when a document explicitly requests a system family.
use crate::input::{Error, Input, Result};
use crate::layout::{math::MathBox, Face, Mark, Positioned, Style};
use harfrust::{font::Blob, Buffer, Direction, ShapeOptions, ShaperFont};
use read_fonts::{types::NameId, TableProvider};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use subsetter::GlyphRemapper;

const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;

const LATIN_MODERN: [(&str, &[u8]); 4] = [
    (
        "lmroman10-regular.otf",
        include_bytes!("../../assets/latin-modern/lmroman10-regular.otf"),
    ),
    (
        "lmroman10-bold.otf",
        include_bytes!("../../assets/latin-modern/lmroman10-bold.otf"),
    ),
    (
        "lmroman10-italic.otf",
        include_bytes!("../../assets/latin-modern/lmroman10-italic.otf"),
    ),
    (
        "lmroman10-bolditalic.otf",
        include_bytes!("../../assets/latin-modern/lmroman10-bolditalic.otf"),
    ),
];

pub struct Font {
    pub data: Blob,
    pub shaping: harfrust::Font,
    pub index: u32,
    pub name: String,
    pub glyphs: GlyphRemapper,
    pub unicode: BTreeMap<u16, String>,
    cache: HashMap<(u64, String), (Rc<Run>, f64, f64)>,
    space_em: f64,
}

#[derive(Default)]
pub struct Fonts {
    pub faces: Vec<Font>,
    files: Vec<(PathBuf, u32)>,
    selected: Option<[usize; 4]>,
    database: Option<fontdb::Database>,
}

pub struct Run {
    pub text: String,
    pub font: usize,
    pub glyphs: Vec<PlacedGlyph>,
    pub width: f64,
    pub rtl: bool,
}

pub struct PlacedGlyph {
    pub cid: u16,
    pub x: f64,
    pub y: f64,
    pub cluster: std::ops::Range<usize>,
    pub actual_text: bool,
}

impl Fonts {
    pub(crate) fn load(
        &mut self,
        path: PathBuf,
        index: u32,
        bundled: Option<&[u8]>,
        at: usize,
    ) -> Result<usize> {
        if let Some(id) = self
            .files
            .iter()
            .position(|(p, i)| *i == index && p == &path)
        {
            return Ok(id);
        }
        let mut data = Vec::new();
        let remaining = (MAX_FONT_BYTES * 2)
            .saturating_sub(self.faces.iter().map(|f| f.data.len() as u64).sum());
        let limit = remaining.min(MAX_FONT_BYTES);
        if let Some(bytes) = bundled {
            data.extend_from_slice(bytes);
        } else {
            std::fs::File::open(&path)
                .and_then(|f| f.take(limit + 1).read_to_end(&mut data))
                .map_err(|e| Error::new(at, format!("cannot read font {}: {e}", path.display())))?;
        }
        if data.len() as u64 > limit {
            return Err(Error::new(at, "font byte limit exceeded"));
        }
        let data = Blob::from(data);
        let shaping = harfrust::Font::new(data.clone(), index)
            .ok_or_else(|| Error::new(at, "invalid OpenType font"))?;
        let face = shaping.tables();
        if !(16..=16384).contains(&shaping.metrics().raw_units_per_em) {
            return Err(Error::new(at, "invalid OpenType font metrics"));
        }
        // fsType permits editable and preview/print subsets, including their combination.
        let flags = face.os2().ok().map(|table| table.fs_type());
        if !flags.is_some_and(|bits| bits & 0x300 == 0 && matches!(bits & 15, 0 | 4 | 8 | 12)) {
            return Err(Error::new(
                at,
                "font does not permit embedded outline subsets",
            ));
        }
        if face.fvar().is_ok() || (face.cff().is_err() && face.glyf().is_err()) {
            return Err(Error::new(
                at,
                "expected a static TrueType or CFF OpenType face",
            ));
        }
        let name = shaping
            .names()
            .get(NameId::POSTSCRIPT_NAME)
            .and_then(|name| name.english_or_first())
            .map(|localized| localized.name().to_string())
            .unwrap_or_else(|| "ProjectFont".into());
        let shaper = ShaperFont::new(&shaping);
        let space_em = shaper
            .default_nominal_glyph(u32::from(' '))
            .map_or(0.25, |g| {
                f64::from(shaper.default_glyph_h_advance(g)) / f64::from(shaping.units_per_em())
            });
        let id = self.files.len();
        self.files.push((path, index));
        self.faces.push(Font {
            data,
            shaping,
            space_em,
            cache: HashMap::new(),
            index,
            name,
            glyphs: GlyphRemapper::new(),
            unicode: BTreeMap::new(),
        });
        Ok(id)
    }

    pub fn select(&mut self, name: &str, input: &mut Input, at: usize) -> Result<()> {
        let path = Path::new(name);
        let regular = if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("otf") || e.eq_ignore_ascii_case("ttf"))
        {
            let bundled = LATIN_MODERN.iter().find(|(file, _)| *file == name);
            let (path, bytes) = if let Some((_, bytes)) = bundled.filter(|_| !path.is_absolute()) {
                if input.project_has(path, at)? {
                    (input.project_file(path, at)?, None)
                } else {
                    (path.to_owned(), Some(*bytes))
                }
            } else {
                (input.project_file(path, at)?, None)
            };
            if bytes.is_none() {
                input.track_file(path.clone());
            }
            let id = self.load(path, 0, bytes, at)?;
            [id; 4]
        } else if name == "Latin Modern Roman" {
            let mut ids = [0; 4];
            for (id, (file, bytes)) in ids.iter_mut().zip(LATIN_MODERN) {
                *id = self.load(file.into(), 0, Some(bytes), at)?;
            }
            ids
        } else {
            let db = self.database.get_or_insert_with(|| {
                let mut db = fontdb::Database::new();
                db.load_system_fonts();
                db
            });
            let mut files = Vec::new();
            for (weight, style) in [
                (fontdb::Weight::NORMAL, fontdb::Style::Normal),
                (fontdb::Weight::BOLD, fontdb::Style::Normal),
                (fontdb::Weight::NORMAL, fontdb::Style::Italic),
                (fontdb::Weight::BOLD, fontdb::Style::Italic),
            ] {
                let query = fontdb::Query {
                    families: &[fontdb::Family::Name(name)],
                    weight,
                    style,
                    ..Default::default()
                };
                let id = db
                    .query(&query)
                    .ok_or_else(|| Error::new(at, format!("font family {name:?} not found")))?;
                let entry = db.face(id).unwrap();
                let fontdb::Source::File(path) = &entry.source else {
                    return Err(Error::new(at, "expected a system font file"));
                };
                files.push((path.clone(), entry.index));
            }
            let mut ids = [0; 4];
            for (id, (path, index)) in ids.iter_mut().zip(files) {
                *id = self.load(path, index, None, at)?;
            }
            ids
        };
        self.selected = Some(regular);
        Ok(())
    }

    pub fn has_glyph(&self, id: usize, code: char) -> bool {
        let face = &self.faces[id];
        face.shaping.charmap().map_unicode(code).is_some()
    }

    pub fn for_style(&self, style: Style) -> Option<usize> {
        let slot = match style.face {
            Face::Roman => 0,
            Face::Bold => 1,
            Face::Italic => 2,
            Face::BoldItalic => 3,
            _ => return None,
        };
        Some(self.selected?[slot])
    }

    pub fn space_width(&self, style: Style) -> Option<f64> {
        Some(self.faces[self.for_style(style)?].space_em * style.size)
    }

    pub fn shape(&mut self, id: usize, text: String, style: Style, at: usize) -> Result<MathBox> {
        let font = &mut self.faces[id];
        let key = (style.size.to_bits(), text);
        if let Some((run, ascent, descent)) = font.cache.get(&key) {
            return Ok(MathBox {
                width: run.width,
                ascent: *ascent,
                descent: *descent,
                marks: vec![Positioned {
                    x: 0.,
                    y: 0.,
                    mark: Mark::Shaped {
                        run: run.clone(),
                        style,
                    },
                }],
            });
        }
        let text = &key.1;
        let shaper = ShaperFont::new(&font.shaping);
        let scale = style.size / f64::from(font.shaping.units_per_em());
        let bidi = unicode_bidi::BidiInfo::new(text, None);
        let para = &bidi.paragraphs[0];
        let (_, runs) = bidi.visual_runs(para, para.range.clone());
        let rtl = bidi.has_rtl();
        let mut glyphs = Vec::new();
        let (mut x, mut above, mut below) = (0., 0_f64, 0_f64);
        for range in runs {
            let span = &text[range.clone()];
            let mut buffer = Buffer::new();
            buffer.push_str(span);
            buffer.set_direction(if bidi.levels[range.start].is_rtl() {
                Direction::RightToLeft
            } else {
                Direction::LeftToRight
            });
            buffer.guess_segment_properties();
            harfrust::shape(&shaper, &mut buffer, ShapeOptions::new())
                .map_err(|err| Error::new(at, format!("font shaping failed: {err:?}")))?;
            if !buffer.allocation_successful() {
                return Err(Error::new(at, "font shaping buffer exhausted"));
            }
            let mut bounds: Vec<usize> = buffer
                .glyph_infos()
                .iter()
                .map(|i| i.cluster as usize)
                .collect();
            bounds.push(span.len());
            bounds.sort_unstable();
            bounds.dedup();
            for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
                let gid = info.glyph_id as u16;
                let start = info.cluster as usize;
                let end = bounds[bounds.partition_point(|v| *v <= start)];
                if gid == 0 {
                    return Err(Error::new(
                        at,
                        format!(
                            "font {} lacks a glyph for {:?}",
                            font.name,
                            &span[start..end]
                        ),
                    ));
                }
                let cid = font.glyphs.remap(gid);
                let logical = &span[start..end];
                let mapped = font
                    .unicode
                    .entry(cid)
                    .or_insert_with(|| logical.to_owned());
                let actual_text = mapped != logical;
                let y = f64::from(pos.y_offset) * scale;
                if let Some(bb) = shaper.glyph_extents(harfrust::GlyphId::new(info.glyph_id)) {
                    above = above.max(f64::from(bb.y_bearing) * scale + y);
                    below =
                        below.max(-(f64::from(bb.y_bearing) + f64::from(bb.height)) * scale - y);
                }
                glyphs.push(PlacedGlyph {
                    cid,
                    actual_text,
                    x: x + f64::from(pos.x_offset) * scale,
                    y,
                    cluster: range.start + start..range.start + end,
                });
                x += f64::from(pos.x_advance) * scale;
            }
        }
        let run = Rc::new(Run {
            text: text.to_owned(),
            font: id,
            glyphs,
            width: x,
            rtl,
        });
        if font.cache.len() < 4096 && text.len() <= 128 {
            font.cache.insert(key, (run.clone(), above, below));
        }
        Ok(MathBox {
            width: x,
            ascent: above,
            descent: below,
            marks: vec![Positioned {
                x: 0.,
                y: 0.,
                mark: Mark::Shaped { run, style },
            }],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_embedding_obeys_outline_and_subsetting_permissions() {
        let mut data = include_bytes!("../../tests/fixtures/fonts/probe.ttf").to_vec();
        let face = read_fonts::FontRef::new(&data).unwrap();
        let record = face
            .table_directory()
            .table_records()
            .iter()
            .find(|r| r.tag() == harfrust::Tag::new(b"OS/2"))
            .unwrap();
        let flags = record.offset() as usize + 8;
        for (bits, allowed) in [
            (0u16, true),
            (4, true),
            (8, true),
            (12, true),
            (2, false),
            (1, false),
            (0x104, false),
            (0x208, false),
        ] {
            data[flags..flags + 2].copy_from_slice(&bits.to_be_bytes());
            let result = Fonts::default().load("probe.ttf".into(), 0, Some(&data), 0);
            assert_eq!(result.is_ok(), allowed, "fsType {bits:#x}");
        }
    }
}
