use crate::input::{Error, Result};
use std::collections::HashMap;

pub type Rgb = [u8; 3];

#[derive(Default)]
pub struct Palette {
    preamble: HashMap<String, Rgb>,
    scopes: Vec<HashMap<String, Rgb>>,
}

impl Palette {
    pub fn enter_group(&mut self) {
        self.scopes.push(HashMap::new());
    }
    pub fn leave_group(&mut self) {
        self.scopes.pop();
    }

    fn named(&self, name: &str, at: usize) -> Result<Rgb> {
        if let Some(color) = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .or_else(|| self.preamble.get(name))
        {
            return Ok(*color);
        }
        Ok(match name {
            "black" => [0, 0, 0],
            "white" => [255, 255, 255],
            "red" => [255, 0, 0],
            "green" => [0, 255, 0],
            "blue" => [0, 0, 255],
            "cyan" => [0, 255, 255],
            "magenta" => [255, 0, 255],
            "yellow" => [255, 255, 0],
            "gray" => [128; 3],
            "darkgray" => [64; 3],
            "lightgray" => [191; 3],
            "brown" => [191, 128, 64],
            "lime" => [191, 255, 0],
            "olive" => [128, 128, 0],
            "orange" => [255, 128, 0],
            "pink" => [255, 191, 191],
            "purple" => [191, 0, 64],
            "teal" => [0, 128, 128],
            "violet" => [128, 0, 128],
            _ => return Err(Error::new(at, format!("undefined color {name}"))),
        })
    }

    pub fn resolve(&self, model: &str, value: &str, at: usize) -> Result<Rgb> {
        if !model.is_empty() && model != "named" {
            return components(model, value.trim(), at);
        }
        let mut parts = value.split('!').map(str::trim);
        let mut color = self.named(parts.next().unwrap_or(""), at)?;
        while let Some(fraction) = parts.next() {
            let weight = number(fraction, 100., at)? / 100.;
            let other = self.named(parts.next().unwrap_or("white"), at)?;
            color = std::array::from_fn(|i| {
                (f64::from(color[i]) * weight + f64::from(other[i]) * (1. - weight)).round() as u8
            });
        }
        Ok(color)
    }

    pub fn define(&mut self, name: String, model: &str, value: &str, at: usize) -> Result<()> {
        if name.trim().is_empty() || name.contains('!') {
            return Err(Error::new(at, "expected a color name"));
        }
        let color = self.resolve(model, value, at)?;
        self.scopes
            .last_mut()
            .unwrap_or(&mut self.preamble)
            .insert(name, color);
        Ok(())
    }
}

fn number(s: &str, max: f64, at: usize) -> Result<f64> {
    s.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| (0.0..=max).contains(v))
        .ok_or_else(|| {
            Error::new(
                at,
                format!("expected a color component between 0 and {max}"),
            )
        })
}

fn components(model: &str, value: &str, at: usize) -> Result<Rgb> {
    if model == "HTML" {
        if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::new(at, "invalid RGB color"));
        }
        let [_, r, g, b] = u32::from_str_radix(value, 16).unwrap().to_be_bytes();
        return Ok([r, g, b]);
    }
    let values: Vec<_> = value.split(',').map(str::trim).collect();
    let unit = |s: &str| number(s, 1., at);
    let byte = |v: f64| (v * 255.).round() as u8;
    match (model, values.as_slice()) {
        ("gray", [n]) => Ok([byte(unit(n)?); 3]),
        ("rgb", [r, g, b]) => Ok([byte(unit(r)?), byte(unit(g)?), byte(unit(b)?)]),
        ("RGB", [r, g, b]) => {
            let channel = |s: &str| {
                s.parse::<u8>()
                    .map_err(|_| Error::new(at, "expected an integer RGB component from 0 to 255"))
            };
            Ok([channel(r)?, channel(g)?, channel(b)?])
        }
        ("cmyk", [c, m, y, k]) => {
            let k = unit(k)?;
            let channel = |v: f64| byte(1. - (v + k).min(1.));
            Ok([channel(unit(c)?), channel(unit(m)?), channel(unit(y)?)])
        }
        _ => Err(Error::new(
            at,
            format!("unsupported color model or component count for {model}"),
        )),
    }
}
