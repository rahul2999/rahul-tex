//! Font Awesome 5 artwork in its original 512-unit coordinate system.
pub struct Icon {
    pub path: &'static str,
    pub width: f64,
}

pub fn lookup(c: char) -> Option<Icon> {
    let (path, width) = match c {
        '✉' => (include_str!("../assets/icons/envelope.path"), 512.),
        '🌐' => (include_str!("../assets/icons/globe.path"), 496.),
        '☎' => (include_str!("../assets/icons/phone.path"), 512.),
        'ⓘ' => (include_str!("../assets/icons/linkedin-in.path"), 448.),
        _ => return None,
    };
    Some(Icon { path, width })
}
