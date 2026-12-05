//! Validate project images once and reuse the same PDF object at every placement.
mod eps;
mod form;
mod pdf_page;
mod svg;
use crate::article::dimension;
use crate::input::{Error, Result};
pub use form::Form;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
const LIMIT: usize = 32 << 20;
use std::path::{Path, PathBuf};

pub struct Image {
    pub data: ImageData,
    natural: (f64, f64),
}

#[derive(Default)]
pub struct Samples {
    pub bytes: Vec<u8>,
    pub filter: &'static str,
}
impl Samples {
    fn pack(mut data: Vec<u8>) -> Self {
        const FILTER: &str = " /Filter /FlateDecode";
        if data.len() > FILTER.len() {
            let bytes = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
            if bytes.len() + FILTER.len() < data.len() {
                return Self {
                    bytes,
                    filter: FILTER,
                };
            }
        }
        data.shrink_to_fit();
        Self {
            bytes: data,
            filter: "",
        }
    }
    #[cfg(test)]
    fn unpack(&self) -> Vec<u8> {
        if self.filter.is_empty() {
            self.bytes.clone()
        } else {
            miniz_oxide::inflate::decompress_to_vec_zlib(&self.bytes).unwrap()
        }
    }
}
pub enum ImageData {
    Vector(Form),
    Raster {
        width: u32,
        height: u32,
        gray: bool,
        pixels: Samples,
        alpha: Samples,
    },
    Jpeg {
        width: u32,
        height: u32,
        bytes: Vec<u8>,
        space: &'static str,
        inverted: bool,
    },
}

#[derive(Default)]
pub struct Images {
    pub items: Vec<Image>,
    paths: HashMap<(PathBuf, usize), usize>,
    retained: usize,
}

impl Images {
    pub fn load(&mut self, path: &Path, page: Option<usize>, at: usize) -> Result<usize> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let pdf = ext.eq_ignore_ascii_case("pdf");
        if page.is_some() && !pdf {
            return Err(Error::new(at, "page is only supported for PDF graphics"));
        }
        let key = (path.to_owned(), page.unwrap_or(1));
        if let Some(id) = self.paths.get(&key) {
            return Ok(*id);
        }
        let fail = |message: String| Error::new(at, format!("{}: {message}", path.display()));
        let file = File::open(path).map_err(|e| fail(e.to_string()))?;
        let limit = LIMIT.min((64 << 20) - self.retained);
        if file.metadata().map_err(|e| fail(e.to_string()))?.len() > LIMIT as u64 {
            return Err(fail("image file exceeds 32 MiB".into()));
        }
        let mut reader = BufReader::new(file);
        let jpeg_name = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg"));
        let is_jpeg = jpeg_name
            || reader
                .fill_buf()
                .map_err(|e| fail(e.to_string()))?
                .starts_with(&[0xff, 0xd8]);
        let (image, cost) = if pdf || ext.eq_ignore_ascii_case("svg") {
            let mut bytes = Vec::new();
            reader
                .take(limit as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| fail(e.to_string()))?;
            let input_size = bytes.len();
            if input_size > limit {
                return Err(fail("image budget exceeded".into()));
            }
            let (form, natural) = if pdf {
                pdf_page::read(bytes, key.1, limit)
            } else {
                svg::read(&bytes, limit)
            }
            .map_err(fail)?;
            let cost = input_size.max(form.size());
            if cost > limit {
                return Err(fail("image budget exceeded".into()));
            }
            (
                Image {
                    data: ImageData::Vector(form),
                    natural,
                },
                cost,
            )
        } else if ext.eq_ignore_ascii_case("eps") {
            let mut bytes = Vec::new();
            reader
                .take(LIMIT as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| fail(e.to_string()))?;
            if bytes.len() > LIMIT {
                return Err(fail("image file exceeds 32 MiB".into()));
            }
            let result = eps::read(&bytes, LIMIT).map_err(fail)?;
            eprintln!(
                "{}: using embedded TIFF preview for EPS graphic",
                path.display()
            );
            result
        } else if is_jpeg {
            read_jpeg(reader, limit).map_err(fail)?
        } else {
            read_png(reader, LIMIT).map_err(fail)?
        };
        if cost > limit {
            return Err(fail("image budget exceeded".into()));
        }
        let id = self.items.len();
        self.items.push(image);
        self.paths.insert(key, id);
        self.retained += cost;
        Ok(id)
    }
}

fn read_png(file: BufReader<File>, limit: usize) -> std::result::Result<(Image, usize), String> {
    let mut decoder = png::Decoder::new_with_limits(file, png::Limits { bytes: LIMIT });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    if info.animation_control.is_some() {
        return Err("animated PNGs are unsupported".into());
    }
    let (w, h) = (info.width, info.height);
    let size = reader
        .output_buffer_size()
        .filter(|&n| n <= limit)
        .ok_or_else(|| "decoded image budget exceeded".to_owned())?;
    let natural = match info.pixel_dims {
        Some(d) if d.unit == png::Unit::Meter && d.xppu > 0 && d.yppu > 0 => (
            f64::from(w) * 72. / (0.0254 * f64::from(d.xppu)),
            f64::from(h) * 72. / (0.0254 * f64::from(d.yppu)),
        ),
        _ => (f64::from(w), f64::from(h)),
    };
    let mut pixels = vec![0; size];
    let data = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    reader.finish().map_err(|e| e.to_string())?;
    use png::ColorType::*;
    let gray = matches!(data.color_type, Grayscale | GrayscaleAlpha);
    let mut alpha = Vec::new();
    if matches!(data.color_type, GrayscaleAlpha | Rgba) {
        let channels = data.color_type.samples();
        let count = size / channels;
        alpha.reserve(count);
        for i in 0..count {
            let src = i * channels;
            alpha.push(pixels[src + channels - 1]);
            pixels.copy_within(src..src + channels - 1, i * (channels - 1));
        }
        pixels.truncate(size - count);
        if alpha.iter().all(|&a| a == 255) {
            alpha = Vec::new();
        }
    }
    let pixels = Samples::pack(pixels);
    let alpha = Samples::pack(alpha);
    let retained = pixels.bytes.len() + alpha.bytes.len();
    Ok((
        Image {
            natural,
            data: ImageData::Raster {
                width: w,
                height: h,
                gray,
                pixels,
                alpha,
            },
        },
        retained,
    ))
}

fn read_jpeg(file: impl Read, limit: usize) -> std::result::Result<(Image, usize), String> {
    use jpeg_decoder::{CodingProcess, Decoder, PixelFormat};
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("image budget exceeded".into());
    }
    let mut source = bytes.as_slice();
    let mut decoder = Decoder::new(&mut source);
    decoder.set_max_decoding_buffer_size(limit);
    decoder
        .read_info()
        .map_err(|e| format!("invalid JPEG: {e}"))?;
    let info = decoder.info().ok_or("missing JPEG frame")?;
    if info.coding_process == CodingProcess::Lossless {
        return Err("expected a DCT-compressed JPEG".into());
    }
    let space = match info.pixel_format {
        PixelFormat::L8 => "/DeviceGray",
        PixelFormat::RGB24 => "/DeviceRGB",
        PixelFormat::CMYK32 => "/DeviceCMYK",
        _ => return Err("expected an 8-bit JPEG".into()),
    };
    let size = usize::from(info.width)
        .checked_mul(usize::from(info.height))
        .and_then(|n| n.checked_mul(info.pixel_format.pixel_bytes()))
        .filter(|&n| n <= limit)
        .ok_or("decoded image budget exceeded")?;
    decoder.decode().map_err(|e| format!("invalid JPEG: {e}"))?;
    drop(decoder);
    let consumed = bytes.len() - source.len();
    bytes.truncate(consumed);
    let (density, adobe) = jpeg_metadata(&bytes);
    let width = u32::from(info.width);
    let height = u32::from(info.height);
    let natural = (
        f64::from(width) * 72. / density.0,
        f64::from(height) * 72. / density.1,
    );
    let cost = size.max(bytes.len());
    Ok((
        Image {
            natural,
            data: ImageData::Jpeg {
                width,
                height,
                bytes,
                space,
                inverted: adobe && info.pixel_format == PixelFormat::CMYK32,
            },
        },
        cost,
    ))
}

// JFIF density is per axis. An Adobe APP14 marker identifies inverted CMYK samples.
fn jpeg_metadata(bytes: &[u8]) -> ((f64, f64), bool) {
    let mut rest = &bytes[2..];
    let mut density = (72., 72.);
    let mut adobe = false;
    while rest.first() == Some(&0xff) {
        while let Some(tail) = rest.strip_prefix(&[0xff]) {
            rest = tail;
        }
        let [marker, hi, lo, ..] = *rest else { break };
        if matches!(marker, 0xda | 0xd9) {
            break;
        }
        let end = 1 + usize::from(u16::from_be_bytes([hi, lo]));
        let Some(payload) = rest.get(3..end) else {
            break;
        };
        if marker == 0xe0 && payload.starts_with(b"JFIF\0") && payload.len() >= 12 {
            let units = match payload[7] {
                1 => 1.,
                2 => 2.54,
                _ => 0.,
            };
            let x = f64::from(u16::from_be_bytes([payload[8], payload[9]])) * units;
            let y = f64::from(u16::from_be_bytes([payload[10], payload[11]])) * units;
            if x > 0. && y > 0. {
                density = (x, y);
            }
        }
        adobe |= marker == 0xee && payload.len() >= 12 && payload.starts_with(b"Adobe");
        rest = &rest[end..];
    }
    (density, adobe)
}

#[derive(Clone, Copy)]
pub(crate) enum Extent {
    Points(f64),
    LineFraction(f64),
    TextFraction(f64),
}
impl Extent {
    pub(crate) fn parse(s: &str, em: f64, at: usize) -> Result<Self> {
        let val = s.trim();
        if let Some(prefix) = val
            .strip_suffix(r"\linewidth")
            .or_else(|| val.strip_suffix(r"\textwidth"))
        {
            let fraction = if prefix.trim().is_empty() {
                Some(1.)
            } else {
                prefix.trim().parse::<f64>().ok()
            };
            return fraction
                .filter(|n| n.is_finite() && *n > 0.)
                .map(|n| {
                    if val.ends_with(r"\textwidth") {
                        Self::TextFraction(n)
                    } else {
                        Self::LineFraction(n)
                    }
                })
                .ok_or_else(|| Error::new(at, "invalid image width fraction"));
        }
        let v = dimension(val, em, at)?;
        if v <= 0. {
            return Err(Error::new(at, "image dimensions must be positive"));
        }
        Ok(Self::Points(v))
    }
    pub(crate) fn points(self, line: f64) -> f64 {
        self.in_box(line, line)
    }
    fn in_box(self, line: f64, text: f64) -> f64 {
        match self {
            Self::TextFraction(n) => n * text,
            Self::Points(n) => n,
            Self::LineFraction(n) => n * line,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Origin {
    horizontal: f64,
    vertical: Option<f64>, // None means the TeX baseline.
}
impl Origin {
    pub const BASELINE_LEFT: Self = Self {
        horizontal: 0.,
        vertical: None,
    };

    pub fn parse(value: &str, at: usize) -> Result<Self> {
        let mut horizontal = None;
        let mut vertical = None;
        for ch in value.trim().chars() {
            match ch {
                'c' => (),
                'l' | 'r' if horizontal.is_none() => {
                    horizontal = Some(if ch == 'l' { 0. } else { 1. })
                }
                't' | 'b' | 'B' if vertical.is_none() => {
                    vertical = Some(match ch {
                        't' => Some(1.),
                        'b' => Some(0.),
                        _ => None,
                    });
                }
                _ => return Err(Error::new(at, "invalid graphic rotation origin")),
            }
        }
        if value.trim().is_empty() {
            return Err(Error::new(at, "empty graphic rotation origin"));
        }
        Ok(Self {
            horizontal: horizontal.unwrap_or(0.5),
            vertical: vertical.unwrap_or(Some(0.5)),
        })
    }
}

pub fn rotation_angle(angle: &str, at: usize) -> Result<f64> {
    let degrees = angle
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| Error::new(at, "expected a finite rotation angle in degrees"))?;
    Ok(degrees.rem_euclid(360.))
}

#[derive(Default)]
struct Bounds {
    width: Option<Extent>,
    height: Option<Extent>,
    total_height: bool,
}

enum Operation {
    Scale(f64),
    Resize(Bounds),
    Rotate(f64, Origin),
}

#[derive(Default)]
pub struct Size {
    pub page: Option<usize>,
    pub framed: bool,
    pub alignment: f64,
    operations: Vec<Operation>,
    keep_aspect: bool,
}

impl Size {
    pub fn parse(options: &str, em: f64, at: usize) -> Result<Self> {
        let mut size = Self::default();
        let mut origin = Origin::BASELINE_LEFT;
        for opt in options.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (key, val) = opt.split_once('=').unwrap_or((opt, "true"));
            match key.trim() {
                "width" | "height" | "totalheight" => {
                    if !matches!(size.operations.last(), Some(Operation::Resize(_))) {
                        size.operations.push(Operation::Resize(Bounds::default()));
                    }
                    let Some(Operation::Resize(bounds)) = size.operations.last_mut() else {
                        unreachable!()
                    };
                    let extent = Extent::parse(val, em, at)?;
                    if key.trim() == "width" {
                        bounds.width = Some(extent);
                    } else {
                        bounds.height = Some(extent);
                        bounds.total_height = key.trim() == "totalheight";
                    }
                }
                "left" | "center" | "right" if val == "true" => {
                    size.alignment = match key.trim() {
                        "right" => 1.,
                        "center" => 0.5,
                        _ => 0.,
                    }
                }
                "scale" => {
                    let factor = val
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && *v > 0.)
                        .ok_or_else(|| Error::new(at, "expected a positive image scale"))?;
                    size.operations.push(Operation::Scale(factor));
                }
                "page" => {
                    size.page = Some(
                        val.trim()
                            .parse::<usize>()
                            .ok()
                            .filter(|&n| n > 0)
                            .ok_or_else(|| Error::new(at, "expected a positive PDF page number"))?,
                    )
                }
                "origin" => origin = Origin::parse(val, at)?,
                "angle" => size.rotate(val, origin, at)?,
                "keepaspectratio" => {
                    size.keep_aspect = val
                        .trim()
                        .parse()
                        .map_err(|_| Error::new(at, "invalid keepaspectratio value"))?
                }
                other => return Err(Error::new(at, format!("unsupported image option {other}"))),
            }
        }
        Ok(size)
    }

    pub fn rotate(&mut self, angle: &str, origin: Origin, at: usize) -> Result<()> {
        let degrees = rotation_angle(angle, at)?;
        self.operations.push(Operation::Rotate(degrees, origin));
        Ok(())
    }

    pub fn place(
        &self,
        image: &Image,
        line: f64,
        text: f64,
    ) -> std::result::Result<Placement, &'static str> {
        let (width, height) = image.natural;
        let mut placement = Placement {
            width,
            height,
            depth: 0.,
            matrix: [width, 0., 0., height, 0., 0.],
        };
        for op in &self.operations {
            match op {
                Operation::Scale(factor) => placement.scale(*factor, *factor),
                Operation::Resize(bounds) => {
                    let w = bounds.width.map(|v| v.in_box(line, text) / placement.width);
                    let h = bounds.height.map(|v| {
                        v.in_box(line, text)
                            / if bounds.total_height {
                                placement.height
                            } else {
                                placement.height - placement.depth
                            }
                    });
                    if w.into_iter().chain(h).any(|v| !v.is_finite() || v <= 0.) {
                        return Err("image has no positive extent to scale; use totalheight for a rotated image below the baseline");
                    }
                    let (sx, sy) = match (w, h) {
                        (Some(x), Some(y)) if !self.keep_aspect => (x, y),
                        (Some(x), Some(y)) => (x.min(y), x.min(y)),
                        (Some(s), None) | (None, Some(s)) => (s, s),
                        _ => unreachable!(),
                    };
                    placement.scale(sx, sy);
                }
                Operation::Rotate(degrees, origin) => placement.rotate(*degrees, *origin),
            }
            if !placement.width.is_finite()
                || !placement.height.is_finite()
                || placement.width <= 0.
                || placement.height <= 0.
            {
                return Err("invalid transformed image dimensions");
            }
        }
        Ok(placement)
    }
}

// PDF unit-square transform relative to the lower left of the enclosing TeX box.
#[derive(Clone, Copy)]
pub struct Placement {
    pub width: f64,
    pub height: f64, // Total extent, including the part below the baseline.
    pub depth: f64,
    pub matrix: [f64; 6],
}
impl Placement {
    fn scale(&mut self, sx: f64, sy: f64) {
        self.width *= sx;
        self.height *= sy;
        self.depth *= sy;
        for [x, y] in self.matrix.as_chunks_mut::<2>().0 {
            *x *= sx;
            *y *= sy;
        }
    }

    pub(crate) fn rotate(&mut self, degrees: f64, origin: Origin) {
        let (sin, cos) = match degrees {
            0. => return,
            90. => (1., 0.),
            180. => (0., -1.),
            270. => (-1., 0.),
            _ => degrees.to_radians().sin_cos(),
        };
        let (w, h) = (self.width, self.height);
        let pivot_x = w * origin.horizontal;
        let pivot_y = origin.vertical.map_or(self.depth, |fraction| fraction * h);
        let min_x = (w * cos).min(0.) + (-h * sin).min(0.);
        let min_y = (w * sin).min(0.) + (h * cos).min(0.);
        let bottom = min_y + pivot_y * (1. - cos) - pivot_x * sin - self.depth;
        let top = bottom + w * sin.abs() + h * cos.abs();
        // The enclosing box includes the baseline even when all ink lies on one side.
        self.depth = (-bottom).max(0.);
        self.height = top.max(0.) + self.depth;
        let [a, b, c, d, e, f] = self.matrix;
        self.matrix = [
            a * cos - b * sin,
            a * sin + b * cos,
            c * cos - d * sin,
            c * sin + d * cos,
            e * cos - f * sin - min_x,
            e * sin + f * cos - min_y + bottom + self.depth,
        ];
        self.width = w * cos.abs() + h * sin.abs();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_transforms_respect_option_order_baselines_and_rotation_origins() {
        let image = Image {
            data: ImageData::Raster {
                width: 12,
                height: 8,
                gray: false,
                pixels: Samples::default(),
                alpha: Samples::default(),
            },
            natural: (12., 8.),
        };
        let pt = 72. / 72.27;
        for (options, width, above, below) in [
            ("width=60pt,height=30pt,angle=90", 30., 60., 0.),
            ("width=60pt,height=30pt,angle=-90", 30., 0., 60.),
            ("width=60pt,height=30pt,origin=lt,angle=180", 60., 60., 0.),
            ("width=60pt,height=30pt,origin=l,angle=90", 30., 75., 0.),
            (
                "width=60pt,height=30pt,origin=c,angle=-30",
                66.9615,
                42.9904,
                12.9904,
            ),
            ("angle=90,width=60pt", 60., 90., 0.),
            ("angle=-90,totalheight=45pt", 30., 0., 45.),
            (
                "angle=450,width=30pt,height=30pt,keepaspectratio",
                20.,
                30.,
                0.,
            ),
        ] {
            let size = Size::parse(options, 12., 0).unwrap();
            let placed = size.place(&image, 200., 200.).unwrap();
            for (actual, expected) in [
                (placed.width, width),
                (placed.height - placed.depth, above),
                (placed.depth, below),
            ] {
                assert!(
                    (actual / pt - expected).abs() < 0.001,
                    "{options}: got {actual}, expected {expected} pt"
                );
            }
        }
    }

    #[test]
    fn document_budget_counts_stored_color_and_alpha_streams() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/documents/parts/signal.png");
        let mut images = Images::default();
        images.load(&path, None, 0).unwrap();
        let cost = images.retained;
        assert!(cost < 12 * 8 * 4);
        let mut exact = Images {
            retained: (64 << 20) - cost,
            ..Images::default()
        };
        exact.load(&path, None, 0).unwrap();
        assert_eq!(exact.retained, 64 << 20);
        let mut short = Images {
            retained: (64 << 20) - cost + 1,
            ..Images::default()
        };
        assert!(short.load(&path, None, 0).is_err());
        assert!(short.items.is_empty());
    }

    #[test]
    fn keeps_rgb_and_alpha_samples_and_reuses_the_image() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/documents/parts/signal.png");
        let mut images = Images::default();
        assert_eq!(images.load(&path, None, 0).unwrap(), 0);
        assert_eq!(images.load(&path, None, 0).unwrap(), 0);
        let image = &images.items[0];
        let ImageData::Raster { pixels, alpha, .. } = &image.data else {
            panic!("expected PNG")
        };
        let pixels = pixels.unpack();
        let alpha = alpha.unpack();
        let colors = [[18, 81, 127, 255], [29, 160, 152, 180], [225, 160, 65, 90]];
        for y in 0..8 {
            for x in 0..12 {
                let sample = colors[(x / 4 + y / 4) % 3];
                let i = 12 * y + x;
                assert_eq!(pixels[3 * i..3 * i + 3], sample[..3]);
                assert_eq!(alpha[i], sample[3]);
            }
        }
    }
}
