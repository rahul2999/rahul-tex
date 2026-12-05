//! Read a binary EPS header and its baseline TIFF preview without executing PostScript.
use super::{Image, ImageData, Samples};
type Result<T> = std::result::Result<T, String>;

fn section(bytes: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    bytes
        .get(offset..offset.checked_add(len).ok_or("invalid EPS range")?)
        .ok_or_else(|| "truncated EPS or TIFF data".into())
}
struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}
impl Tiff<'_> {
    fn word(&self, p: usize) -> Result<u16> {
        let b = section(self.data, p, 2)?.try_into().unwrap();
        Ok(if self.little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    }
    fn long(&self, p: usize) -> Result<u32> {
        let b = section(self.data, p, 4)?.try_into().unwrap();
        Ok(if self.little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    }
    fn tag(&self, tag: u16) -> Result<Vec<u32>> {
        let offset = self.long(4)? as usize;
        let count = self.word(offset)? as usize;
        section(self.data, offset + 2, count * 12)?;
        for i in 0..count {
            let p = offset + 2 + i * 12;
            if self.word(p)? != tag {
                continue;
            }
            let size = match self.word(p + 2)? {
                3 => 2,
                4 => 4,
                _ => return Err("unsupported TIFF field type".into()),
            };
            let n = self.long(p + 4)? as usize;
            if n > 65536 {
                return Err("oversized TIFF preview field".into());
            }
            let start = if n * size <= 4 {
                p + 8
            } else {
                self.long(p + 8)? as usize
            };
            section(self.data, start, n * size)?;
            return (0..n)
                .map(|k| {
                    if size == 2 {
                        self.word(start + k * 2).map(u32::from)
                    } else {
                        self.long(start + k * 4)
                    }
                })
                .collect();
        }
        Ok(Vec::new())
    }
    fn scalar(&self, k: u16, default: u32) -> Result<u32> {
        match self.tag(k)?.as_slice() {
            [] => Ok(default),
            [v] => Ok(*v),
            _ => Err("expected a scalar TIFF field".into()),
        }
    }
}
pub(super) fn read(bytes: &[u8], limit: usize) -> Result<(Image, usize)> {
    if !bytes.starts_with(&[0xc5, 0xd0, 0xd3, 0xc6]) {
        return Err("EPS inclusion requires an embedded TIFF preview".into());
    }
    let range = |pos| -> Result<&[u8]> {
        let off = u32::from_le_bytes(section(bytes, pos, 4)?.try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(section(bytes, pos + 4, 4)?.try_into().unwrap()) as usize;
        section(bytes, off, size)
    };
    let ps = range(4)?;
    let natural = ps
        .split(|b| *b == b'\n' || *b == b'\r')
        .take(100)
        .find_map(|line| {
            let values = std::str::from_utf8(line.strip_prefix(b"%%BoundingBox:")?)
                .ok()?
                .split_whitespace()
                .map(str::parse::<f64>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .ok()?;
            let [x, y, r, t] = values.as_slice() else {
                return None;
            };
            Some((r - x, t - y))
        })
        .filter(|(w, h)| w.is_finite() && h.is_finite() && *w > 0. && *h > 0.)
        .ok_or("invalid EPS bounding box")?;
    let data = range(20)?;
    let little = match data.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return Err("missing EPS TIFF preview".into()),
    };
    let tif = Tiff { data, little };
    if tif.word(2)? != 42
        || tif.scalar(259, 1)? != 1
        || tif.scalar(274, 1)? != 1
        || tif.scalar(284, 1)? != 1
    {
        return Err("expected an uncompressed top-left TIFF preview".into());
    }
    let (width, height) = (tif.scalar(256, 0)?, tif.scalar(257, 0)?);
    let count = (width as usize)
        .checked_mul(height as usize)
        .filter(|n| *n > 0 && *n <= limit / 4)
        .ok_or("EPS preview exceeds image budget")?;
    let mode = tif.scalar(262, 99)?;
    let colors = match mode {
        0 | 1 | 3 => 1,
        2 => 3,
        _ => return Err("unsupported TIFF preview color space".into()),
    };
    let samples = tif.scalar(277, 1)? as usize;
    if !(colors..=colors + 1).contains(&samples)
        || !matches!(
            tif.tag(258)?.as_slice(),
            [8] | [8, 8] | [8, 8, 8] | [8, 8, 8, 8]
        )
    {
        return Err("expected 8-bit TIFF preview samples".into());
    }
    let alpha_mode = if samples > colors {
        tif.scalar(338, 0)?
    } else {
        0
    };
    if alpha_mode > 2 {
        return Err("unsupported TIFF extra samples".into());
    }
    let map = tif.tag(320)?;
    if mode == 3 && map.len() != 768 {
        return Err("invalid TIFF preview palette".into());
    }
    let offsets = tif.tag(273)?;
    let sizes = tif.tag(279)?;
    if offsets.len() != sizes.len() {
        return Err("invalid TIFF strip counts".into());
    }
    let mut raw = Vec::with_capacity(count * samples);
    for (&off, n) in offsets.iter().zip(sizes) {
        if n as usize > count * samples - raw.len() {
            return Err("oversized TIFF strip".into());
        }
        raw.extend_from_slice(section(data, off as usize, n as usize)?);
    }
    if raw.len() != count * samples {
        return Err("incomplete TIFF preview".into());
    }
    let gray = mode < 2;
    let mut pixels = Vec::with_capacity(count * if gray { 1 } else { 3 });
    let mut alpha = Vec::new();
    for px in raw.chunks_exact(samples) {
        let a = if alpha_mode != 0 { px[colors] } else { 255 };
        if alpha_mode != 0 {
            alpha.push(a);
        }
        let component = |v: u8| {
            if alpha_mode == 1 && a > 0 {
                ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
            } else {
                v
            }
        };
        match mode {
            0 => pixels.push(255 - component(px[0])),
            1 => pixels.push(component(px[0])),
            2 => pixels.extend(px[..3].iter().copied().map(component)),
            _ => {
                for k in 0..3 {
                    pixels.push(component((map[k * 256 + px[0] as usize] >> 8) as u8));
                }
            }
        }
    }
    if alpha.iter().all(|&a| a == 255) {
        alpha.clear();
    }
    let pixels = Samples::pack(pixels);
    let alpha = Samples::pack(alpha);
    let cost = pixels.bytes.len() + alpha.bytes.len();
    Ok((
        Image {
            natural,
            data: ImageData::Raster {
                width,
                height,
                gray,
                pixels,
                alpha,
            },
        },
        cost,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_eps_uses_the_declared_box_and_tiff_samples() {
        // A two-pixel grayscale strip. All scalar TIFF values fit inline.
        let fields = [(256, 2), (257, 1), (258, 8), (262, 1), (273, 86), (279, 2)];
        let mut preview = b"II".to_vec();
        preview.extend(42u16.to_le_bytes());
        preview.extend(8u32.to_le_bytes());
        preview.extend((fields.len() as u16).to_le_bytes());
        for (tag, value) in fields {
            preview.extend((tag as u16).to_le_bytes());
            preview.extend(4u16.to_le_bytes());
            preview.extend(1u32.to_le_bytes());
            preview.extend((value as u32).to_le_bytes());
        }
        preview.extend(0u32.to_le_bytes());
        preview.extend([10, 250]);
        let ps = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 2 1 22 11\n";
        let mut file = vec![0; 30];
        file[..4].copy_from_slice(&[0xc5, 0xd0, 0xd3, 0xc6]);
        for (index, value) in [
            (4, 30),
            (8, ps.len()),
            (20, 30 + ps.len()),
            (24, preview.len()),
        ] {
            file[index..index + 4].copy_from_slice(&(value as u32).to_le_bytes());
        }
        file.extend(ps);
        file.extend(preview);
        let (image, cost) = read(&file, 1024).unwrap();
        assert_eq!(image.natural, (20., 10.));
        let ImageData::Raster {
            width,
            height,
            gray,
            pixels,
            ..
        } = image.data
        else {
            panic!("expected raster preview")
        };
        assert_eq!((width, height, gray), (2, 1, true));
        assert_eq!(pixels.unpack(), [10, 250]);
        assert_eq!(cost, 2);
        assert!(read(&file, 4).is_err());
        assert!(read(&file[..file.len() - 1], 1024).is_err());
        assert!(read(ps, 1024).is_err());
    }
}
