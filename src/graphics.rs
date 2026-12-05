//! Decode a static PNG once and reuse its PDF image object at every placement.
use crate::article::dimension;
use crate::input::{Error, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub gray: bool,
    pub pixels: Vec<u8>,
    pub alpha: Vec<u8>,
    natural: (f64, f64),
}

#[derive(Default)]
pub struct Images {
    pub items: Vec<Image>,
    paths: HashMap<PathBuf, usize>,
    decoded: usize,
}

impl Images {
    pub fn load(&mut self, path: &Path, at: usize) -> Result<usize> {
        if let Some(id) = self.paths.get(path) {
            return Ok(*id);
        }
        const LIMIT: usize = 32 << 20;
        let fail = |message: String| Error::new(at, format!("{}: {message}", path.display()));
        let file = File::open(path).map_err(|e| fail(e.to_string()))?;
        if file.metadata().map_err(|e| fail(e.to_string()))?.len() > LIMIT as u64 {
            return Err(fail("PNG file exceeds 32 MiB".into()));
        }
        let mut decoder =
            png::Decoder::new_with_limits(BufReader::new(file), png::Limits { bytes: LIMIT });
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        decoder.set_ignore_text_chunk(true);
        decoder.set_ignore_iccp_chunk(true);
        let mut reader = decoder.read_info().map_err(|e| fail(e.to_string()))?;
        let info = reader.info();
        if info.animation_control.is_some() {
            return Err(fail("animated PNGs are unsupported".into()));
        }
        let (w, h) = (info.width, info.height);
        let size = reader
            .output_buffer_size()
            .filter(|&n| n <= LIMIT && n <= (64 << 20) - self.decoded)
            .ok_or_else(|| fail("decoded image budget exceeded".into()))?;
        let natural = match info.pixel_dims {
            Some(d) if d.unit == png::Unit::Meter && d.xppu > 0 && d.yppu > 0 => (
                f64::from(w) * 72. / (0.0254 * f64::from(d.xppu)),
                f64::from(h) * 72. / (0.0254 * f64::from(d.yppu)),
            ),
            _ => (f64::from(w), f64::from(h)),
        };
        let mut pixels = vec![0; size];
        let data = reader
            .next_frame(&mut pixels)
            .map_err(|e| fail(e.to_string()))?;
        reader.finish().map_err(|e| fail(e.to_string()))?;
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
        let id = self.items.len();
        self.items.push(Image {
            width: w,
            height: h,
            natural,
            gray,
            pixels,
            alpha,
        });
        self.paths.insert(path.to_owned(), id);
        self.decoded += size;
        Ok(id)
    }
}

#[derive(Clone, Copy)]
enum Extent {
    Points(f64),
    LineFraction(f64),
}
impl Extent {
    fn parse(s: &str, em: f64, at: usize) -> Result<Self> {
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
                .map(Self::LineFraction)
                .ok_or_else(|| Error::new(at, "invalid image width fraction"));
        }
        let v = dimension(val, em, at)?;
        if v <= 0. {
            return Err(Error::new(at, "image dimensions must be positive"));
        }
        Ok(Self::Points(v))
    }
    fn points(self, line: f64) -> f64 {
        match self {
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

#[derive(Default)]
struct Bounds {
    width: Option<Extent>,
    height: Option<Extent>,
    total_height: bool,
}

enum Operation {
    Resize(Bounds),
    Rotate(f64, Origin),
}

#[derive(Default)]
pub struct Size {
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
        let degrees = angle
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| Error::new(at, "expected a finite rotation angle in degrees"))?;
        self.operations
            .push(Operation::Rotate(degrees.rem_euclid(360.), origin));
        Ok(())
    }

    pub fn place(&self, image: &Image, line: f64) -> std::result::Result<Placement, &'static str> {
        let (width, height) = image.natural;
        let mut placement = Placement {
            width,
            height,
            depth: 0.,
            matrix: [width, 0., 0., height, 0., 0.],
        };
        for op in &self.operations {
            match op {
                Operation::Resize(bounds) => {
                    let w = bounds.width.map(|v| v.points(line) / placement.width);
                    let h = bounds.height.map(|v| {
                        v.points(line)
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

    fn rotate(&mut self, degrees: f64, origin: Origin) {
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
            width: 12,
            height: 8,
            gray: false,
            pixels: vec![],
            alpha: vec![],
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
            let placed = size.place(&image, 200.).unwrap();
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
    fn keeps_rgb_and_alpha_samples_and_reuses_the_image() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/documents/parts/signal.png");
        let mut images = Images::default();
        assert_eq!(images.load(&path, 0).unwrap(), 0);
        assert_eq!(images.load(&path, 0).unwrap(), 0);
        let image = &images.items[0];
        let colors = [[18, 81, 127, 255], [29, 160, 152, 180], [225, 160, 65, 90]];
        for y in 0..8 {
            for x in 0..12 {
                let sample = colors[(x / 4 + y / 4) % 3];
                let i = 12 * y + x;
                assert_eq!(image.pixels[3 * i..3 * i + 3], sample[..3]);
                assert_eq!(image.alpha[i], sample[3]);
            }
        }
    }
}
