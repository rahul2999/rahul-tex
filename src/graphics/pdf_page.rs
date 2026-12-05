//! Import one page as a Form, copying only its rendering resources.
use super::form::{Body, Form};
use hayro_syntax::object::{Dict, MaybeRef, ObjRef, Object, Stream};
use hayro_syntax::page::Rotation;
use hayro_syntax::{Filter, Pdf};
use std::collections::HashMap;
use std::io::Write;

type Result<T> = std::result::Result<T, String>;

struct Resources<'a> {
    pdf: &'a Pdf,
    ids: HashMap<ObjRef, usize>,
    pending: Vec<ObjRef>,
    limit: usize,
}

fn name(out: &mut Vec<u8>, value: &[u8]) {
    out.push(b'/');
    for &b in value {
        if (33..=126).contains(&b) && !b"#%/()<>[]{}".contains(&b) {
            out.push(b);
        } else {
            write!(out, "#{b:02X}").unwrap();
        }
    }
}

impl<'a> Resources<'a> {
    fn value(&mut self, body: &mut Body, item: MaybeRef<Object<'a>>, depth: usize) -> Result<()> {
        if depth > 64 || body.bytes.len() + 16 * body.refs.len() > self.limit {
            return Err("PDF resource budget exceeded".into());
        }
        match item {
            MaybeRef::Ref(r) => {
                if self.ids.len() >= 65536 {
                    return Err("too many PDF resource objects".into());
                }
                let index = *self.ids.entry(r).or_insert_with(|| {
                    self.pending.push(r);
                    self.pending.len()
                });
                body.reference(index);
            }
            MaybeRef::NotRef(obj) => match obj {
                Object::Null(_) => body.bytes.extend_from_slice(b"null"),
                Object::Boolean(val) => write!(body.bytes, "{val}").unwrap(),
                Object::Number(n) => write!(body.bytes, "{n}").unwrap(),
                Object::Name(n) => name(&mut body.bytes, &n),
                Object::String(s) => {
                    body.bytes.push(b'<');
                    for b in s.as_bytes() {
                        write!(body.bytes, "{b:02X}").unwrap();
                    }
                    body.bytes.push(b'>');
                }
                Object::Array(array) => {
                    body.bytes.push(b'[');
                    for value in array.raw_iter() {
                        self.value(body, value, depth + 1)?;
                        body.bytes.push(b' ');
                    }
                    body.bytes.push(b']');
                }
                Object::Dict(dict) => {
                    self.dict(body, &dict, depth, false)?;
                    body.bytes.extend_from_slice(b" >>");
                }
                Object::Stream(stream) => {
                    if depth != 0 || stream.dict().contains_key(b"F") {
                        return Err("unsupported nested or external PDF stream".into());
                    }
                    self.dict(body, stream.dict(), depth, true)?;
                    body.finish_stream(&stream.raw_data(), false);
                }
            },
        }
        Ok(())
    }

    fn dict(&mut self, body: &mut Body, dict: &Dict<'a>, depth: usize, stream: bool) -> Result<()> {
        body.bytes.extend_from_slice(b"<<");
        let mut entries: Vec<_> = dict.entries().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in entries {
            // Page annotations, actions, attachments and application metadata aren't drawing resources.
            if matches!(
                &*key,
                b"Metadata" | b"PieceInfo" | b"AF" | b"AA" | b"OpenAction" | b"Annots"
            ) || (stream && &*key == b"Length")
            {
                continue;
            }
            if &*key == b"Ref" && stream {
                return Err("external-reference PDF graphics are unsupported".into());
            }
            body.bytes.push(b' ');
            name(&mut body.bytes, &key);
            body.bytes.push(b' ');
            self.value(body, value, depth + 1)?;
        }
        Ok(())
    }
}

fn join_streams(streams: Vec<Stream<'_>>, limit: usize) -> Result<Vec<u8>> {
    let mut joined = Vec::new();
    for stream in streams {
        if stream.dict().contains_key(b"F") {
            return Err("external PDF content streams are unsupported".into());
        }
        let room = limit
            .checked_sub(joined.len())
            .ok_or("PDF page content budget exceeded")?;
        let raw = stream.raw_data();
        let data = match stream.filters().as_slice() {
            [] if !stream.dict().contains_key(b"Filter") => raw,
            [Filter::FlateDecode] if !stream.dict().contains_key(b"DecodeParms") => {
                miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&raw, room)
                    .map_err(|_| "invalid or oversized Flate PDF page content")?
                    .into()
            }
            [Filter::Ascii85Decode] | [Filter::AsciiHexDecode] => stream
                .decoded_data()
                .map_err(|_| "invalid encoded PDF page content")?,
            _ => return Err("unsupported filter in a multi-stream PDF page".into()),
        };
        if data.len() > room {
            return Err("PDF page content budget exceeded".into());
        }
        // PDF interprets a Contents array as the exact concatenation of its streams.
        joined.extend_from_slice(&data);
    }
    Ok(joined)
}

pub(super) fn read(bytes: Vec<u8>, number: usize, limit: usize) -> Result<(Form, (f64, f64))> {
    let pdf = Pdf::new(bytes).map_err(|e| format!("cannot read PDF ({e:?})"))?;
    let pages = pdf.pages();
    let page = pages
        .get(number - 1)
        .ok_or_else(|| format!("PDF page {number} does not exist ({} pages)", pages.len()))?;
    let bbox = page.intersected_crop_box();
    let (x, y, r, t) = (bbox.x0, bbox.y0, bbox.x1, bbox.y1);
    let (w, h) = (r - x, t - y);
    let unit = page.raw().get::<f32>(b"UserUnit").unwrap_or(1.) as f64;
    if ![x, y, r, t, unit].iter().all(|n| n.is_finite()) || w <= 0. || h <= 0. || unit <= 0. {
        return Err("invalid PDF page dimensions".into());
    }
    let (size, matrix) = match page.rotation() {
        Rotation::None => ((w, h), [1. / w, 0., 0., 1. / h, -x / w, -y / h]),
        Rotation::Horizontal => ((h, w), [0., -1. / w, 1. / h, 0., -y / h, r / w]),
        Rotation::Flipped => ((w, h), [-1. / w, 0., 0., -1. / h, r / w, t / h]),
        Rotation::FlippedHorizontal => ((h, w), [0., 1. / w, -1. / h, 0., t / h, -x / w]),
    };
    let mut root = Body::default();
    let [a, b, c, d, e, f] = matrix;
    write!(root.bytes,"<< /Type /XObject /Subtype /Form /BBox [{x} {y} {r} {t}] /Matrix [{a} {b} {c} {d} {e} {f}] /Resources <<").unwrap();
    let mut graph = Resources {
        pdf: &pdf,
        ids: HashMap::new(),
        pending: Vec::new(),
        limit,
    };
    let res = page.resources();
    for (key, dict) in [
        ("Font", &res.fonts),
        ("XObject", &res.x_objects),
        ("ExtGState", &res.ext_g_states),
        ("ColorSpace", &res.color_spaces),
        ("Pattern", &res.patterns),
        ("Shading", &res.shadings),
        ("Properties", &res.properties),
    ] {
        if !dict.is_empty() {
            write!(root.bytes, " /{key} ").unwrap();
            graph.value(&mut root, MaybeRef::NotRef(Object::Dict(dict.clone())), 0)?;
        }
    }
    root.bytes.extend_from_slice(b" >>");
    if let Some(group) = page.raw().get_raw::<Object>(b"Group") {
        root.bytes.extend_from_slice(b" /Group ");
        graph.value(&mut root, group, 0)?;
    }
    if let Some(stream) = page.raw().get::<Stream>(b"Contents") {
        if stream.dict().contains_key(b"F") {
            return Err("external PDF content streams are unsupported".into());
        }
        for key in [b"Filter".as_slice(), b"DecodeParms"] {
            if let Some(val) = stream.dict().get_raw::<Object>(key) {
                root.bytes.push(b' ');
                name(&mut root.bytes, key);
                root.bytes.push(b' ');
                graph.value(&mut root, val, 0)?;
            }
        }
        root.finish_stream(&stream.raw_data(), false);
    } else if let Some(array) = page.raw().get::<hayro_syntax::object::Array>(b"Contents") {
        let streams: Vec<_> = array.iter::<Stream>().collect();
        if streams.len() != array.raw_iter().count() {
            return Err("invalid PDF page content stream".into());
        }
        root.finish_stream(&join_streams(streams, limit)?, true);
    } else if page.raw().contains_key(b"Contents") {
        return Err("invalid PDF page contents".into());
    } else {
        root.finish_stream(&[], false);
    }

    let mut used = root.bytes.len() + root.refs.len() * 16;
    let mut form = vec![root];
    while let Some(&id) = graph.pending.get(form.len() - 1) {
        graph.limit = limit
            .checked_sub(used)
            .ok_or("PDF resource budget exceeded")?;
        let obj = graph
            .pdf
            .xref()
            .get::<Object>(id.into())
            .ok_or("missing PDF resource object")?;
        let mut body = Body::default();
        graph.value(&mut body, MaybeRef::NotRef(obj), 0)?;
        used += body.bytes.len() + body.refs.len() * 16;
        if used > limit {
            return Err("PDF resource budget exceeded".into());
        }
        form.push(body);
    }
    use hayro_syntax::PdfVersion::*;
    let version = match pdf.version() {
        Pdf20 => "2.0",
        Pdf17 => "1.7",
        Pdf16 => "1.6",
        Pdf15 => "1.5",
        _ => "1.4",
    };
    Ok((
        Form {
            objects: form,
            version,
        },
        (size.0 * unit, size.1 * unit),
    ))
}
