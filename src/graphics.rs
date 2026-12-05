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

pub enum Size {
    Natural,
    Width(f64),
    Height(f64),
    LineFraction(f64),
}
impl Size {
    pub fn parse(options: &str, em: f64, at: usize) -> Result<Self> {
        if options.is_empty() {
            return Ok(Self::Natural);
        }
        let Some((key, value)) = options.split_once('=') else {
            return Err(Error::new(at, "expected image width or height"));
        };
        let value = value.trim();
        if key.trim() == "width" {
            if let Some(prefix) = value
                .strip_suffix(r"\linewidth")
                .or_else(|| value.strip_suffix(r"\textwidth"))
            {
                let fraction = if prefix.trim().is_empty() {
                    Some(1.)
                } else {
                    prefix.trim().parse::<f64>().ok()
                };
                return fraction
                    .filter(|f| f.is_finite() && *f > 0.)
                    .map(Self::LineFraction)
                    .ok_or_else(|| Error::new(at, "invalid image width fraction"));
            }
        }
        let n = dimension(value, em, at)?;
        if n <= 0. {
            return Err(Error::new(at, "image dimensions must be positive"));
        }
        match key.trim() {
            "width" => Ok(Self::Width(n)),
            "height" => Ok(Self::Height(n)),
            _ => Err(Error::new(at, "expected image width or height")),
        }
    }
    pub fn dimensions(&self, image: &Image, line: f64) -> (f64, f64) {
        let (w, h) = image.natural;
        let factor = match self {
            Self::Natural => 1.,
            Self::Width(n) => n / w,
            Self::Height(n) => n / h,
            Self::LineFraction(n) => n * line / w,
        };
        (w * factor, h * factor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
