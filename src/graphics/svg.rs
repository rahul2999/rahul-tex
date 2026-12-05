//! Translate static SVG shapes into the PDF drawing coordinate system.
use super::form::{Body, Form};
use roxmltree::{Document, Node, ParsingOptions};
use std::{collections::HashMap, fmt::Write};
use svgtypes::{
    Align, AspectRatio, Color, Length, LengthUnit, SimplePathSegment, SimplifyingPathParser,
    Transform, ViewBox,
};

type Result<T> = std::result::Result<T, String>;
const NS: &str = "http://www.w3.org/2000/svg";

fn length(raw: &str, reference: f64) -> Result<f64> {
    let Length { number, unit } = raw
        .trim()
        .parse()
        .map_err(|_| format!("invalid SVG length '{raw}'"))?;
    let scale = match unit {
        LengthUnit::None | LengthUnit::Px => 1.,
        LengthUnit::Pt => 96. / 72.,
        LengthUnit::In => 96.,
        LengthUnit::Cm => 96. / 2.54,
        LengthUnit::Mm => 96. / 25.4,
        LengthUnit::Pc => 16.,
        LengthUnit::Percent => reference / 100.,
        _ => return Err(format!("unsupported SVG length '{raw}'")),
    };
    let value = number * scale;
    if !value.is_finite() {
        return Err("nonfinite SVG length".into());
    }
    Ok(value)
}

fn viewport(root: Node) -> Result<(ViewBox, f64, f64)> {
    let view = root
        .attribute("viewBox")
        .map(str::parse::<ViewBox>)
        .transpose()
        .map_err(|e| e.to_string())?;
    let width = root
        .attribute("width")
        .map(|s| length(s, view.map_or(300., |v| v.w)))
        .transpose()?;
    let height = root
        .attribute("height")
        .map(|s| length(s, view.map_or(150., |v| v.h)))
        .transpose()?;
    let w = width.unwrap_or_else(|| view.map_or(300., |v| height.map_or(v.w, |h| h * v.w / v.h)));
    let h = height.unwrap_or_else(|| view.map_or(150., |v| width.map_or(v.h, |w| w * v.h / v.w)));
    if !(w > 0. && h > 0. && w.is_finite() && h.is_finite()) {
        return Err("invalid SVG viewport".into());
    }
    Ok((view.unwrap_or(ViewBox::new(0., 0., w, h)), w, h))
}

fn view_matrix(view: ViewBox, w: f64, h: f64, ratio: AspectRatio) -> [f64; 6] {
    use Align::*;
    let (mut sx, mut sy) = (w / view.w, h / view.h);
    if ratio.align != None {
        sx = if ratio.slice { sx.max(sy) } else { sx.min(sy) };
        sy = sx;
    }
    let ax = match ratio.align {
        XMidYMin | XMidYMid | XMidYMax => 0.5,
        XMaxYMin | XMaxYMid | XMaxYMax => 1.,
        _ => 0.,
    };
    let ay = match ratio.align {
        XMinYMid | XMidYMid | XMaxYMid => 0.5,
        XMinYMax | XMidYMax | XMaxYMax => 1.,
        _ => 0.,
    };
    [
        sx / w,
        0.,
        0.,
        -sy / h,
        (ax * (w - sx * view.w) - sx * view.x) / w,
        1. - (ay * (h - sy * view.h) - sy * view.y) / h,
    ]
}

fn paint(s: &str) -> Result<Option<Color>> {
    if s == "none" {
        return Ok(None);
    }
    s.parse::<Color>()
        .map(Some)
        .map_err(|_| format!("unsupported SVG paint '{s}'"))
}
#[derive(Clone)]
struct Style {
    fill: Option<Color>,
    stroke: Option<Color>,
    evenodd: bool,
    width: f64,
    cap: u8,
    join: u8,
    font: &'static str,
    font_size: f64,
    fill_alpha: f64,
    stroke_alpha: f64,
    opacity: f64,
    displayed: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            fill: Some(Color::black()),
            stroke: None,
            evenodd: false,
            width: 1.,
            cap: 0,
            join: 0,
            font: "Times-Roman",
            font_size: 16.,
            fill_alpha: 1.,
            stroke_alpha: 1.,
            opacity: 1.,
            displayed: true,
        }
    }
}
fn opacity(s: &str) -> Result<f64> {
    let v = s.trim().parse::<f64>().map_err(|_| "invalid SVG opacity")?;
    if !v.is_finite() {
        return Err("invalid SVG opacity".into());
    }
    Ok(v.clamp(0., 1.))
}
impl Style {
    fn apply(&mut self, key: &str, value: &str, reference: f64) -> Result<()> {
        if value == "inherit" {
            return Ok(());
        }
        match key {
            "fill" => self.fill = paint(value)?,
            "stroke" => self.stroke = paint(value)?,
            "stroke-width" => self.width = length(value, reference)?,
            "fill-rule" => {
                self.evenodd = match value {
                    "evenodd" => true,
                    "nonzero" => false,
                    _ => return Err("invalid SVG fill-rule".into()),
                }
            }
            "stroke-linecap" => {
                self.cap = match value {
                    "butt" => 0,
                    "round" => 1,
                    "square" => 2,
                    _ => return Err("invalid SVG line cap".into()),
                }
            }
            "stroke-linejoin" => {
                self.join = match value {
                    "miter" => 0,
                    "round" => 1,
                    "bevel" => 2,
                    _ => return Err("invalid SVG line join".into()),
                }
            }
            "opacity" => self.opacity = opacity(value)?,
            "display" => self.displayed = value != "none",
            "fill-opacity" => self.fill_alpha = opacity(value)?,
            "stroke-opacity" => self.stroke_alpha = opacity(value)?,
            "font-size" => self.font_size = length(value, self.font_size)?,
            "font-family" => {
                self.font = match value.trim_matches(['\'', '"']) {
                    "serif" | "Times" | "Times New Roman" => "Times-Roman",
                    "sans-serif" | "Arial" | "Helvetica" => "Helvetica",
                    "monospace" | "Courier" | "Courier New" => "Courier",
                    _ => return Err(format!("unsupported SVG font family '{value}'")),
                }
            }
            "text-anchor" if value == "start" => (),
            _ => return Err(format!("unsupported SVG property '{key}'")),
        }
        if self.width < 0. || self.font_size <= 0. {
            return Err(format!("invalid SVG {key}"));
        }
        Ok(())
    }

    fn operator(&self) -> &'static str {
        match (
            self.fill.is_some(),
            self.stroke.is_some() && self.width > 0.,
            self.evenodd,
        ) {
            (true, true, true) => "B*",
            (true, true, false) => "B",
            (true, false, true) => "f*",
            (true, false, false) => "f",
            (false, true, _) => "S",
            _ => "n",
        }
    }
}

struct Drawing<'a, 'doc> {
    ids: HashMap<&'a str, Node<'a, 'doc>>,
    content: String,
    view: ViewBox,
    limit: usize,
    visits: usize,
    fonts: Vec<&'static str>,
    alpha: Vec<(u8, u8)>,
}
impl Drawing<'_, '_> {
    fn set_paint(&mut self, s: &Style) {
        for (color, op) in [(s.fill, "rg"), (s.stroke, "RG")] {
            if let Some(c) = color {
                writeln!(
                    self.content,
                    "{:.5} {:.5} {:.5} {op}",
                    f64::from(c.red) / 255.,
                    f64::from(c.green) / 255.,
                    f64::from(c.blue) / 255.
                )
                .unwrap();
            }
        }
        let alphas = (
            (s.fill_alpha * f64::from(s.fill.map_or(255, |c| c.alpha))).round() as u8,
            (s.stroke_alpha * f64::from(s.stroke.map_or(255, |c| c.alpha))).round() as u8,
        );
        if alphas != (255, 255) {
            let id = self
                .alpha
                .iter()
                .position(|&p| p == alphas)
                .unwrap_or_else(|| {
                    self.alpha.push(alphas);
                    self.alpha.len() - 1
                });
            writeln!(self.content, "/A{id} gs").unwrap();
        }
        if s.stroke.is_some() {
            writeln!(self.content, "{} w {} J {} j 4 M", s.width, s.cap, s.join).unwrap();
        }
    }

    fn path(&mut self, data: &str) -> Result<()> {
        let mut last = (0., 0.);
        for item in SimplifyingPathParser::from(data) {
            use SimplePathSegment::*;
            match item.map_err(|e| format!("invalid SVG path: {e}"))? {
                MoveTo { x, y } => {
                    writeln!(self.content, "{x} {y} m").unwrap();
                    last = (x, y);
                }
                LineTo { x, y } => {
                    writeln!(self.content, "{x} {y} l").unwrap();
                    last = (x, y);
                }
                CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    writeln!(self.content, "{x1} {y1} {x2} {y2} {x} {y} c").unwrap();
                    last = (x, y);
                }
                Quadratic { x1, y1, x, y } => {
                    let (a, b, c, d) = (
                        (last.0 + 2. * x1) / 3.,
                        (last.1 + 2. * y1) / 3.,
                        (x + 2. * x1) / 3.,
                        (y + 2. * y1) / 3.,
                    );
                    writeln!(self.content, "{a} {b} {c} {d} {x} {y} c").unwrap();
                    last = (x, y);
                }
                ClosePath => self.content.push_str("h\n"),
            }
            if self.content.len() > self.limit {
                return Err("SVG drawing budget exceeded".into());
            }
        }
        Ok(())
    }

    fn rounded_rect(&mut self, x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) {
        // The tangent length for a cubic approximation of a quarter ellipse.
        const K: f64 = 0.552_284_749_830_793_6;
        let (r, b) = (x + w, y + h);
        let (left, right, top, bottom) = (x + rx, r - rx, y + ry, b - ry);
        let (dx, dy) = (K * rx, K * ry);
        let p = &mut self.content;
        writeln!(p, "{left} {y} m {right} {y} l").unwrap();
        writeln!(p, "{} {y} {r} {} {r} {top} c", right + dx, top - dy).unwrap();
        writeln!(
            p,
            "{r} {bottom} l {r} {} {} {b} {right} {b} c",
            bottom + dy,
            right + dx
        )
        .unwrap();
        writeln!(
            p,
            "{left} {b} l {} {b} {x} {} {x} {bottom} c",
            left - dx,
            bottom + dy
        )
        .unwrap();
        writeln!(
            p,
            "{x} {top} l {x} {} {} {y} {left} {y} c h",
            top - dy,
            left - dx
        )
        .unwrap();
    }

    fn shape(&mut self, n: Node, tag: &str, s: &Style) -> Result<()> {
        let view = self.view;
        let x = |key, default| length(n.attribute(key).unwrap_or(default), view.w);
        let y = |key, default| length(n.attribute(key).unwrap_or(default), view.h);
        self.set_paint(s);
        match tag {
            "path" => self.path(n.attribute("d").unwrap_or(""))?,
            "rect" => {
                let (x0, y0, w, h) = (
                    x("x", "0")?,
                    y("y", "0")?,
                    x("width", "0")?,
                    y("height", "0")?,
                );
                if w < 0. || h < 0. {
                    return Err("invalid SVG rectangle".into());
                }
                if w == 0. || h == 0. {
                    return Ok(());
                }
                let rx = x("rx", n.attribute("ry").unwrap_or("0"))?.min(w / 2.);
                let ry = y("ry", n.attribute("rx").unwrap_or("0"))?.min(h / 2.);
                if rx < 0. || ry < 0. {
                    return Err("invalid SVG corner radius".into());
                }
                if rx == 0. || ry == 0. {
                    writeln!(self.content, "{x0} {y0} {w} {h} re").unwrap();
                } else {
                    self.rounded_rect(x0, y0, w, h, rx, ry);
                }
            }
            "ellipse" | "circle" => {
                let (cx, cy) = (x("cx", "0")?, y("cy", "0")?);
                let (rx, ry) = if tag == "circle" {
                    let r = length(
                        n.attribute("r").unwrap_or("0"),
                        self.view.w.hypot(self.view.h) / 2f64.sqrt(),
                    )?;
                    (r, r)
                } else {
                    (x("rx", "0")?, y("ry", "0")?)
                };
                if rx < 0. || ry < 0. {
                    return Err("invalid SVG radius".into());
                }
                if rx == 0. || ry == 0. {
                    return Ok(());
                }
                self.rounded_rect(cx - rx, cy - ry, 2. * rx, 2. * ry, rx, ry);
            }
            "line" => writeln!(
                self.content,
                "{} {} m {} {} l",
                x("x1", "0")?,
                y("y1", "0")?,
                x("x2", "0")?,
                y("y2", "0")?
            )
            .unwrap(),
            "polygon" | "polyline" => {
                let mut numbers =
                    svgtypes::NumberListParser::from(n.attribute("points").unwrap_or(""));
                let mut op = "m";
                while let Some(v) = numbers.next() {
                    let x = v.map_err(|e| e.to_string())?;
                    let y = numbers
                        .next()
                        .ok_or("unpaired SVG point")?
                        .map_err(|e| e.to_string())?;
                    writeln!(self.content, "{x} {y} {op}").unwrap();
                    op = "l";
                    if self.content.len() > self.limit {
                        return Err("SVG drawing budget exceeded".into());
                    }
                }
                if tag == "polygon" {
                    self.content.push_str("h\n");
                }
            }
            "text" => {
                let (tx, ty) = (x("x", "0")?, y("y", "0")?);
                if n.children().any(|c| c.is_element()) {
                    return Err("unsupported SVG text layout".into());
                }
                let label = n
                    .text()
                    .unwrap_or("")
                    .split_ascii_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !label.bytes().all(|b| (32..=126).contains(&b)) {
                    return Err("SVG text requires printable ASCII".into());
                }
                let op = match s.operator() {
                    "B" | "B*" => 2,
                    "S" => 1,
                    "f" | "f*" => 0,
                    _ => return Ok(()),
                };
                if !self.fonts.contains(&s.font) {
                    self.fonts.push(s.font);
                }
                write!(
                    self.content,
                    "BT /{} {} Tf {op} Tr 1 0 0 -1 {tx} {ty} Tm (",
                    s.font, s.font_size
                )
                .unwrap();
                for ch in label.chars() {
                    if matches!(ch, '(' | ')' | '\\') {
                        self.content.push('\\');
                    }
                    self.content.push(ch);
                }
                self.content.push_str(") Tj ET\n");
                return Ok(());
            }
            _ => return Err(format!("unsupported SVG element <{tag}>")),
        }
        writeln!(self.content, "{}", s.operator()).unwrap();
        Ok(())
    }

    fn node(&mut self, n: Node, parent: &Style, depth: usize) -> Result<()> {
        let tag = n.tag_name().name();
        if matches!(tag, "title" | "desc" | "metadata" | "defs") {
            return Ok(());
        }
        self.visits += 1;
        if depth > 64 || self.visits > 100_000 || self.content.len() > self.limit {
            return Err("SVG drawing budget exceeded".into());
        }
        if n.tag_name().namespace().is_some_and(|v| v != NS) {
            return Err(format!("unsupported SVG namespace for <{tag}>"));
        }
        let mut s = parent.clone();
        s.opacity = 1.;
        let reference = self.view.w.hypot(self.view.h) / 2f64.sqrt();
        for a in n.attributes() {
            if a.namespace().is_some_and(|ns| ns != NS) {
                continue;
            }
            match a.name() {
                "style"
                | "id"
                | "version"
                | "transform"
                | "x"
                | "y"
                | "x1"
                | "x2"
                | "y1"
                | "y2"
                | "r"
                | "rx"
                | "ry"
                | "cx"
                | "cy"
                | "width"
                | "height"
                | "viewBox"
                | "preserveAspectRatio"
                | "d"
                | "points"
                | "href"
                | "role"
                | "class" => (),
                k if k.starts_with("data-") || k.starts_with("aria-") => (),
                k => s.apply(k, a.value(), reference)?,
            }
        }
        for decl in n
            .attribute("style")
            .unwrap_or("")
            .split(';')
            .filter(|v| !v.trim().is_empty())
        {
            let (key, value) = decl.split_once(':').ok_or("invalid SVG style")?;
            s.apply(key.trim(), value.trim(), reference)?;
        }
        if !s.displayed || s.opacity == 0. {
            return Ok(());
        }
        if s.opacity < 1. {
            if matches!(tag, "g" | "use" | "svg") || (s.fill.is_some() && s.stroke.is_some()) {
                return Err(
                    "unsupported SVG group opacity; use fill-opacity or stroke-opacity".into(),
                );
            }
            s.fill_alpha *= s.opacity;
            s.stroke_alpha *= s.opacity;
        }
        self.content.push_str("q\n");
        if let Some(raw) = n.attribute("transform") {
            let Transform { a, b, c, d, e, f } =
                raw.parse().map_err(|_| "invalid SVG transform")?;
            writeln!(self.content, "{a} {b} {c} {d} {e} {f} cm").unwrap();
        }
        match tag {
            "g" | "svg" if tag == "g" || depth == 0 => {
                for child in n.children().filter(|c| c.is_element()) {
                    self.node(child, &s, depth + 1)?;
                }
            }
            "use" => {
                let href = n
                    .attribute("href")
                    .or_else(|| n.attribute(("http://www.w3.org/1999/xlink", "href")))
                    .unwrap_or("");
                let id = href
                    .strip_prefix('#')
                    .ok_or("SVG use requires a local #id")?;
                let target = *self
                    .ids
                    .get(id)
                    .ok_or_else(|| format!("unknown SVG reference #{id}"))?;
                let tx = length(n.attribute("x").unwrap_or("0"), self.view.w)?;
                let ty = length(n.attribute("y").unwrap_or("0"), self.view.h)?;
                writeln!(self.content, "1 0 0 1 {tx} {ty} cm").unwrap();
                self.node(target, &s, depth + 1)?;
            }
            _ => self.shape(n, tag, &s)?,
        }
        self.content.push_str("Q\n");
        Ok(())
    }
}

pub(super) fn read(bytes: &[u8], limit: usize) -> Result<(Form, (f64, f64))> {
    let xml = std::str::from_utf8(bytes).map_err(|_| "SVG must be UTF-8")?;
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|e| format!("invalid SVG: {e}"))?;
    if doc
        .descendants()
        .any(|n| n.has_tag_name("style") || n.pi().is_some_and(|pi| pi.target == "xml-stylesheet"))
    {
        return Err("unsupported SVG stylesheet".into());
    }
    let root = doc.root_element();
    if !root.has_tag_name("svg") {
        return Err("expected an SVG root element".into());
    }
    let (view, w, h) = viewport(root)?;
    let ratio = root
        .attribute("preserveAspectRatio")
        .map(str::parse)
        .transpose()
        .map_err(|_| "invalid SVG preserveAspectRatio")?
        .unwrap_or_default();
    let [a, b, c, d, e, f] = view_matrix(view, w, h, ratio);
    let ids = root
        .descendants()
        .filter_map(|n| n.attribute("id").map(|id| (id, n)))
        .collect();
    let mut drawing = Drawing {
        ids,
        view,
        content: format!("{a} {b} {c} {d} {e} {f} cm\n"),
        limit,
        visits: 0,
        fonts: Vec::new(),
        alpha: Vec::new(),
    };
    drawing.node(root, &Style::default(), 0)?;
    let mut dict = String::from("<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources <<");
    if !drawing.fonts.is_empty() {
        dict.push_str(" /Font <<");
        for font in drawing.fonts {
            write!(
                dict,
                " /{font} << /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"
            )
            .unwrap();
        }
        dict.push_str(" >>");
    }
    if !drawing.alpha.is_empty() {
        dict.push_str(" /ExtGState <<");
        for (i, (fill, stroke)) in drawing.alpha.iter().enumerate() {
            write!(
                dict,
                " /A{i} << /ca {:.5} /CA {:.5} >>",
                f64::from(*fill) / 255.,
                f64::from(*stroke) / 255.
            )
            .unwrap();
        }
        dict.push_str(" >>");
    }
    dict.push_str(" >>");
    let mut body = Body {
        bytes: dict.into_bytes(),
        ..Default::default()
    };
    body.finish_stream(drawing.content.as_bytes(), true);
    // SVG CSS pixels are 1/96 inch and PDF points are 1/72 inch.
    Ok((
        Form {
            objects: vec![body],
            version: "1.4",
        },
        (w * 0.75, h * 0.75),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewbox_fits_the_physical_viewport_before_pdf_placement() {
        let xml = r#"<svg width="2in" height="72pt" viewBox="10 20 40 40"/>"#;
        let document = Document::parse(xml).unwrap();
        let (view, w, h) = viewport(document.root_element()).unwrap();
        assert_eq!((w, h), (192., 96.));
        for (ratio, expected) in [
            (AspectRatio::default(), [0.0125, 0., 0., -0.025, 0.125, 1.5]),
            ("none".parse().unwrap(), [0.025, 0., 0., -0.025, -0.25, 1.5]),
        ] {
            for (actual, want) in view_matrix(view, w, h, ratio).into_iter().zip(expected) {
                assert!((actual - want).abs() < 1e-12);
            }
        }
    }
}
