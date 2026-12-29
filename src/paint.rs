use usvg::{Paint, Color};

pub(crate) fn color_hex(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.red, color.green, color.blue)
}

pub(crate) fn solid_color(paint: &Paint) -> Option<String> {
    match paint {
        Paint::Color(color) => Some(color_hex(*color)),
        _ => None,
    }
}

pub(crate) fn alpha_attr(name: &str, alpha: f32) -> Option<String> {
    if (alpha - 1.0).abs() < 0.0001 {
        None
    } else {
        Some(format!(r#" android:{name}="{}""#, fmt_num(alpha)))
    }
}

pub(crate) fn fmt_num(value: f32) -> String {
    let mut s = format!("{value:.4}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    if s == "-0" { "0".to_owned() } else { s }
}
