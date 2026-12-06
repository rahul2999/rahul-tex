/// Read objects using their real byte offsets. Compressed streams and embedded
/// fonts may contain non-UTF-8 bytes or text that resembles an object boundary.
pub fn inspect_pdf(bytes: &[u8]) -> String {
    let marker = b"startxref\n";
    let start = bytes
        .windows(marker.len())
        .rposition(|w| w == marker)
        .unwrap()
        + marker.len();
    let xref: usize = std::str::from_utf8(&bytes[start..])
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut table = std::str::from_utf8(&bytes[xref..]).unwrap().lines();
    assert_eq!(table.next(), Some("xref"));
    let count: usize = table
        .next()
        .unwrap()
        .strip_prefix("0 ")
        .unwrap()
        .parse()
        .unwrap();
    table.next(); // free object zero
    let mut offsets: Vec<usize> = table
        .take(count - 1)
        .map(|entry| entry[..10].parse().unwrap())
        .collect();
    assert_eq!(offsets.len(), count - 1);
    offsets.push(xref);
    let mut text = String::new();
    for (number, pair) in offsets.windows(2).enumerate() {
        let obj = &bytes[pair[0]..pair[1]];
        assert!(obj.starts_with(format!("{} 0 obj\n", number + 1).as_bytes()));
        let Some(split) = obj.windows(8).position(|w| w == b"\nstream\n") else {
            text.push_str(std::str::from_utf8(obj).unwrap());
            continue;
        };
        let header = std::str::from_utf8(&obj[..split]).unwrap();
        text.push_str(header);
        text.push('\n');
        let length: usize = header
            .split_once("/Length ")
            .unwrap()
            .1
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let encoded = &obj[split + 8..split + 8 + length];
        let decoded = if header.contains("/FlateDecode") {
            miniz_oxide::inflate::decompress_to_vec_zlib(encoded).unwrap()
        } else {
            encoded.to_vec()
        };
        if ![
            "/Type1C",
            "/Subtype /Image",
            "/Subtype /OpenType",
            "/Length1 ",
        ]
        .iter()
        .any(|marker| header.contains(marker))
        {
            text.push_str(std::str::from_utf8(&decoded).unwrap());
            text.push('\n');
        }
    }
    text
}
