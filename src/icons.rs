//! Resolve commands and glyphs from the fontawesome5 package's own mapping.
use crate::{
    fonts::opentype::Fonts,
    input::{Error, Input, Result},
    layout::{Glyph, Style},
    package_downloads::{Downloads, Package, Resource},
};
use std::collections::HashMap;

const PACKAGE: Package = Package {
    name: "fontawesome5",
    version: "5.15.4",
    ctan_path: "fonts/fontawesome5",
};

const MAPPING: Resource = Resource {
    path: "tex/fontawesome5-mapping.def",
    size: 107808,
    sha256: "975f9f521ab7bef0c68aae67c3c2182e9ce0d5a83371a45fa47f38080de13dd5",
};
const SOLID: Resource = Resource {
    path: "opentype/FontAwesome5Free-Solid-900.otf",
    size: 303808,
    sha256: "f1fb045e84c8cc504140741f5f543fbc924104a0dda339c725c8e2dd41c84a78",
};
const REGULAR: Resource = Resource {
    path: "opentype/FontAwesome5Free-Regular-400.otf",
    size: 55256,
    sha256: "bca39479b396b04a103ebfc4c02092c510dde1251d9bc24431772703fb90328b",
};
const BRANDS: Resource = Resource {
    path: "opentype/FontAwesome5Brands-Regular-400.otf",
    size: 183524,
    sha256: "684a1f2655cdeceb198a9a2aa9da8cce2f0ed1c6b24b715db3b5002ca2a43c38",
};

#[derive(Default)]
struct Mapping {
    commands: HashMap<String, String>,
    names: HashMap<String, (char, bool)>,
}

impl Mapping {
    fn parse(data: &[u8]) -> Option<Self> {
        let mut map = Self::default();
        for line in std::str::from_utf8(data).ok()?.lines() {
            let Some(row) = line.trim().strip_prefix(r"\__fontawesome_def_icon:nnnnn{") else {
                continue;
            };
            let mut fields = row.strip_suffix('}')?.split("}{");
            let (command, name, family) = (fields.next()?, fields.next()?, fields.next()?);
            fields.next()?;
            let code = u32::from_str_radix(fields.next()?.strip_prefix('"')?, 16).ok()?;
            let brand = family.starts_with("brands");
            if fields.next().is_some() || (!brand && !family.starts_with("free")) {
                return None;
            }
            if !command.is_empty() {
                map.commands.insert(command.to_owned(), name.to_owned());
            }
            map.names
                .insert(name.to_owned(), (char::from_u32(code)?, brand));
        }
        (!map.names.is_empty()).then_some(map)
    }
}

pub fn is_icon_command(command: &str) -> bool {
    command
        .strip_prefix(r"\fa")
        .and_then(|s| s.bytes().next())
        .is_some_and(|c| c.is_ascii_uppercase())
}

pub struct IconRequest {
    key: String,
    variant: String,
    alternate: bool,
}

impl IconRequest {
    pub fn parse(command: String, input: &mut Input) -> Result<Self> {
        let alternate = input.eat("*");
        let variant = input.options()?;
        let key = if command == r"\faIcon" {
            input.argument()?
        } else {
            command
        };
        Ok(Self {
            key,
            variant,
            alternate,
        })
    }
}

#[derive(Default)]
pub struct FontAwesome {
    map: Option<Mapping>,
    faces: HashMap<&'static str, usize>,
}

impl FontAwesome {
    fn font(
        &mut self,
        face: &'static Resource,
        downloads: &mut Downloads,
        fonts: &mut Fonts,
        at: usize,
    ) -> Result<Option<usize>> {
        if let Some(&id) = self.faces.get(face.path) {
            return Ok(Some(id));
        }
        let Some(bytes) = downloads
            .get(&PACKAGE, face)
            .map_err(|e| Error::new(at, e))?
        else {
            return Ok(None);
        };
        let id = fonts.load(
            format!("{}/{}", PACKAGE.name, face.path).into(),
            0,
            Some(bytes),
            at,
        )?;
        self.faces.insert(face.path, id);
        Ok(Some(id))
    }

    pub fn is_icon_font(&self, id: usize) -> bool {
        self.faces.values().any(|v| *v == id)
    }

    pub fn render(
        &mut self,
        request: IconRequest,
        downloads: &mut Downloads,
        fonts: &mut Fonts,
        style: Style,
        at: usize,
    ) -> Result<Glyph> {
        if !matches!(
            request.variant.as_str(),
            "" | "solid" | "regular" | "brands"
        ) {
            return Err(Error::new(
                at,
                format!("unsupported fontawesome5 style {}", request.variant),
            ));
        }
        if self.map.is_none() {
            let Some(bytes) = downloads
                .get(&PACKAGE, &MAPPING)
                .map_err(|e| Error::new(at, e))?
            else {
                return Ok(Glyph::new('?', style));
            };
            self.map = Some(
                Mapping::parse(bytes)
                    .ok_or_else(|| Error::new(at, "invalid fontawesome5 icon mapping"))?,
            );
        }
        let map = self.map.as_ref().unwrap();
        let mut name = map
            .commands
            .get(&request.key)
            .unwrap_or(&request.key)
            .clone();
        if request.alternate {
            name.push_str("-alt");
        }
        let &(code, brand) = map
            .names
            .get(&name)
            .ok_or_else(|| Error::new(at, format!("unknown fontawesome5 icon {}", request.key)))?;
        let face = if brand {
            &BRANDS
        } else if request.variant == "regular" {
            &REGULAR
        } else {
            &SOLID
        };
        let Some(mut id) = self.font(face, downloads, fonts, at)? else {
            return Ok(Glyph::new('?', style));
        };
        if !brand && request.variant == "regular" && !fonts.has_glyph(id, code) {
            let Some(solid) = self.font(&SOLID, downloads, fonts, at)? else {
                return Ok(Glyph::new('?', style));
            };
            id = solid;
        }
        Ok(Glyph::formula(
            fonts.shape(id, code.to_string(), style, at)?,
            style,
        ))
    }
}
