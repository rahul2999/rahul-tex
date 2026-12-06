//! Observe the published PDF, in page order and PDF points (origin at bottom left).
use hayro_syntax::content::{ops::TypedInstruction as Op, TypedIter};
use hayro_syntax::object::String as PdfString;
use hayro_syntax::object::{Array, Dict, Name, Rect, Stream};
use hayro_syntax::Pdf;
use std::{collections::HashMap, fmt::Write};

#[derive(Clone, Copy)]
struct Matrix([f64; 6]);

impl Matrix {
    const IDENTITY: Self = Self([1., 0., 0., 1., 0., 0.]);

    fn point(self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    fn concat(self, other: Matrix) -> Self {
        let [a, b, c, d, _, _] = self.0;
        let [g, h, i, j, k, l] = other.0;
        let (x, y) = self.point(k, l);
        Self([
            a * g + c * h,
            b * g + d * h,
            a * i + c * j,
            b * i + d * j,
            x,
            y,
        ])
    }
}

#[derive(Clone)]
struct State {
    transform: Matrix,
    font: String,
    cid_key: Option<String>,
    size: f64,
    word_space: f64,
    color: [f64; 3],
}

pub struct Text {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub face: String,
}

pub struct Page {
    pub width: f64,
    pub height: f64,
    pub text: Vec<Text>,
    pub trace: String,
}

impl Page {
    pub fn label(&self, label: &str) -> &Text {
        let mut hits = self.text.iter().filter(|v| v.label == label);
        let hit = hits
            .next()
            .unwrap_or_else(|| panic!("missing {label:?}\n{}", self.trace));
        assert!(hits.next().is_none(), "ambiguous label {label:?}");
        hit
    }
}

// Record named destinations by physical page so object numbering can change.
fn navigation(pdf: &Pdf) -> String {
    let catalog: Dict = pdf.xref().get(pdf.xref().root_id()).unwrap();
    let mut out = String::new();
    let Some(dests) = catalog.get::<Dict>(b"Dests") else {
        return out;
    };
    let page_refs: Vec<_> = pdf
        .pages()
        .iter()
        .map(|p| p.raw().obj_id().unwrap())
        .collect();
    for (key, _) in dests.entries() {
        let target = dests
            .get::<Array>(key.as_ref())
            .unwrap()
            .raw_iter()
            .next()
            .unwrap()
            .as_obj_ref()
            .unwrap();
        let index = page_refs
            .iter()
            .position(|id| *id == target.into())
            .expect("destination page");
        writeln!(out, "destination {} page {}", key.as_str(), index + 1).unwrap();
    }
    if let Some(root) = catalog.get::<Dict>(b"Outlines") {
        let mut node = root.get::<Dict>(b"First");
        let mut seen = std::collections::HashSet::new();
        while let Some(item) = node {
            assert!(seen.insert(item.obj_id().unwrap()), "cyclic PDF outline");
            let title = item.get::<PdfString>(b"Title").unwrap();
            let utf16 = title.as_bytes().strip_prefix(&[0xfe, 0xff]).unwrap();
            let (pairs, remainder) = utf16.as_chunks::<2>();
            assert!(remainder.is_empty());
            let units: Vec<_> = pairs.iter().copied().map(u16::from_be_bytes).collect();
            writeln!(
                out,
                "bookmark {:?} -> {}",
                String::from_utf16(&units).unwrap(),
                item.get::<Name>(b"Dest").unwrap().as_str()
            )
            .unwrap();
            node = item.get::<Dict>(b"Next");
        }
    }
    out
}

fn stream_data(stream: &Stream) -> Vec<u8> {
    let raw = stream.raw_data();
    if let Some(filter) = stream.dict().get::<Name>(b"Filter") {
        assert_eq!(filter.as_str(), "FlateDecode");
        miniz_oxide::inflate::decompress_to_vec_zlib(&raw).unwrap()
    } else {
        raw.to_vec()
    }
}

// Resolve the Identity-H codes in the published PDF through its ToUnicode map.
// A ligature can map one glyph to several UTF-16 code units.
fn unicode_map(dict: &Dict) -> HashMap<u16, String> {
    let stream = dict.get::<Stream>(b"ToUnicode").unwrap();
    let data = stream_data(&stream);
    let map = std::str::from_utf8(&data).unwrap();
    let mut entries = HashMap::new();
    for block in map.split("beginbfchar").skip(1) {
        let (pairs, _) = block.split_once("endbfchar").unwrap();
        for line in pairs.trim().lines() {
            let (cid, value) = line.trim().split_once(' ').unwrap();
            let hex = value.trim_matches(['<', '>']);
            let (digits, tail) = hex.as_bytes().as_chunks::<4>();
            assert!(tail.is_empty());
            let units: Vec<_> = digits
                .iter()
                .map(|digits| {
                    u16::from_str_radix(std::str::from_utf8(digits).unwrap(), 16).unwrap()
                })
                .collect();
            entries.insert(
                u16::from_str_radix(cid.trim_matches(['<', '>']), 16).unwrap(),
                String::from_utf16(&units).unwrap(),
            );
        }
    }
    entries
}

// The writer can choose to deflate each page independently. Use the page tree
// and stream lengths so an embedded font, image or imported page is never read as body text.
pub fn pages(bytes: Vec<u8>) -> Vec<Page> {
    let pdf = Pdf::new(bytes).unwrap();
    pdf.pages()
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let bounds = page.media_box();
            let mut out = Page {
                width: bounds.x1 - bounds.x0,
                height: bounds.y1 - bounds.y0,
                text: vec![],
                trace: String::new(),
            };
            writeln!(out.trace, "page {:.2} x {:.2}", out.width, out.height).unwrap();
            if index == 0 {
                out.trace.push_str(&navigation(&pdf));
            }
            let resource = page
                .raw()
                .get::<Stream>(b"Contents")
                .expect("page content stream");
            let data = stream_data(&resource);
            let mut maps = HashMap::new();
            let mut ops = TypedIter::new(&data);
            let mut state = State {
                transform: Matrix::IDENTITY,
                font: String::new(),
                cid_key: None,
                size: 0.,
                word_space: 0.,
                color: [0.; 3],
            };
            let mut stack = Vec::new();
            let mut text_matrix = Matrix::IDENTITY;
            while let Some(op) = ops.next() {
                match op {
                    Op::SaveState(_) => stack.push(state.clone()),
                    Op::RestoreState(_) => state = stack.pop().expect("balanced graphics state"),
                    Op::BeginText(_) => text_matrix = Matrix::IDENTITY,
                    Op::TextFont(v) => {
                        let dict = page.resources().get_font(v.0).expect("font resource");
                        let name = dict
                            .get::<Name>(b"BaseFont")
                            .or_else(|| dict.get::<Name>(b"Subtype"))
                            .unwrap();
                        state.font = name.as_str().split('+').next_back().unwrap().to_owned();
                        state.cid_key = dict
                            .get::<Name>(b"Encoding")
                            .filter(|n| n.as_str() == "Identity-H")
                            .map(|_| {
                                let key = v.0.as_str().to_owned();
                                maps.entry(key.clone())
                                    .or_insert_with(|| unicode_map(&dict));
                                key
                            });
                        state.size = v.1.as_f64();
                    }
                    Op::WordSpacing(v) => state.word_space = v.0.as_f64(),
                    Op::NonStrokeColorDeviceRgb(v) => {
                        state.color = [v.0.as_f64(), v.1.as_f64(), v.2.as_f64()]
                    }
                    Op::Transform(v) => {
                        state.transform = state
                            .transform
                            .concat(Matrix([v.0, v.1, v.2, v.3, v.4, v.5].map(|n| n.as_f64())));
                        writeln!(out.trace, "matrix {:.4?}", state.transform.0).unwrap();
                    }
                    Op::SetTextMatrix(v) => {
                        text_matrix = Matrix([v.0, v.1, v.2, v.3, v.4, v.5].map(|n| n.as_f64()))
                    }
                    Op::ShowText(v) => {
                        let [a, b, c, d, x, y] = state.transform.concat(text_matrix).0;
                        let label: String = if let Some(key) = &state.cid_key {
                            let (codes, tail) = v.0.as_bytes().as_chunks::<2>();
                            assert!(tail.is_empty());
                            codes
                                .iter()
                                .map(|c| maps[key][&u16::from_be_bytes(*c)].as_str())
                                .collect()
                        } else {
                            v.0.as_bytes().iter().map(|b| char::from(*b)).collect()
                        };
                        write!(
                            out.trace,
                            "text {x:.2} {y:.2} {} {:.2} {label:?}",
                            state.font, state.size
                        )
                        .unwrap();
                        if [a, b, c, d] != [1., 0., 0., 1.] {
                            write!(out.trace, " axes {a:.3} {b:.3} {c:.3} {d:.3}").unwrap();
                        }
                        if state.word_space.abs() > 0.001 {
                            write!(out.trace, " space {:.3}", state.word_space).unwrap();
                        }
                        if state.color != [0.; 3] {
                            write!(out.trace, " rgb {:?}", state.color).unwrap();
                        }
                        out.trace.push('\n');
                        out.text.push(Text {
                            label,
                            x,
                            y,
                            face: state.font.clone(),
                            size: state.size,
                        });
                    }
                    Op::XObject(v) => {
                        let m = state.transform.0;
                        writeln!(
                            out.trace,
                            "place {} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                            v.0.as_str(),
                            m[0],
                            m[1],
                            m[2],
                            m[3],
                            m[4],
                            m[5]
                        )
                        .unwrap();
                    }
                    Op::EndText(_) => (),
                    // Preserve actual rule/path coordinates, paint operators and transforms.
                    other => {
                        writeln!(out.trace, "draw {other}").unwrap();
                    }
                }
            }
            assert!(stack.is_empty());
            if let Some(links) = page.raw().get::<Array>(b"Annots") {
                for link in links.iter::<Dict>() {
                    let r = link.get::<Rect>(b"Rect").unwrap();
                    let target = if let Some(name) = link.get::<Name>(b"Dest") {
                        name.as_str().to_string()
                    } else {
                        let action = link.get::<Dict>(b"A").unwrap();
                        assert_eq!(action.get::<Name>(b"S").unwrap().as_str(), "URI");
                        let uri = action.get::<PdfString>(b"URI").unwrap();
                        std::str::from_utf8(uri.as_bytes()).unwrap().to_owned()
                    };
                    writeln!(
                        out.trace,
                        "link {:.2} {:.2} {:.2} {:.2} -> {target}",
                        r.x0, r.y0, r.x1, r.y1
                    )
                    .unwrap();
                }
            }
            out
        })
        .collect()
}
