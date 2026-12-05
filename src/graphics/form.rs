//! An imported PDF Form XObject and its private resource objects.
//! Reference offsets refer only to serialized PDF tokens, never to stream bytes.
use std::io::Write;

#[derive(Default)]
pub(super) struct Body {
    pub bytes: Vec<u8>,
    pub refs: Vec<(usize, usize)>,
}

impl Body {
    pub fn reference(&mut self, index: usize) {
        self.refs.push((self.bytes.len(), index));
    }

    pub fn finish_stream(&mut self, data: &[u8], compress: bool) {
        let encoded = if compress {
            miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
        } else {
            Vec::new()
        };
        let bytes = if compress && encoded.len() + 22 < data.len() {
            self.bytes.extend_from_slice(b" /Filter /FlateDecode");
            encoded.as_slice()
        } else {
            data
        };
        write!(self.bytes, " /Length {} >>\nstream\n", bytes.len()).unwrap();
        self.bytes.extend_from_slice(bytes);
        self.bytes.extend_from_slice(b"\nendstream");
    }
}

pub struct Form {
    pub(super) objects: Vec<Body>,
    pub(crate) version: &'static str,
}
impl Form {
    pub(super) fn size(&self) -> usize {
        self.objects
            .iter()
            .map(|b| b.bytes.len() + b.refs.len() * 16)
            .sum()
    }

    pub(crate) fn append(&self, objects: &mut Vec<Vec<u8>>) -> usize {
        let first = objects.len() + 1;
        for body in &self.objects {
            let mut data = Vec::with_capacity(body.bytes.len() + body.refs.len() * 8);
            let mut start = 0;
            for &(end, local_id) in &body.refs {
                data.extend_from_slice(&body.bytes[start..end]);
                write!(data, "{} 0 R", first + local_id).unwrap();
                start = end;
            }
            data.extend_from_slice(&body.bytes[start..]);
            objects.push(data);
        }
        first
    }
}
