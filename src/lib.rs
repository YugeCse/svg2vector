mod converter;
mod error;
mod path_data;
mod paint;

pub use error::{ Error, Result };

/// Result of an SVG to VectorDrawable conversion.
#[derive(Debug, Clone)]
pub struct Conversion {
    /// Android VectorDrawable XML.
    pub xml: String,
    /// Non-fatal compatibility warnings.
    pub warnings: Vec<String>,
}

/// Convert an SVG string into Android VectorDrawable XML.
///
/// This first version supports solid-color paths, fill/stroke alpha,
/// path geometry, and transforms. Unsupported paint/effect features are
/// reported in `warnings` instead of being silently represented as solid paint.
pub fn convert(svg: &str) -> Result<Conversion> {
    converter::convert(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_opacity_becomes_fill_alpha() {
        let svg =
            r##"
        <svg xmlns="http://www.w3.org/2000/svg"
             width="100" height="100">
            <path opacity="0.5"
                  fill="#B39412"
                  d="M10 10 H90 V90 H10 Z"/>
        </svg>
    "##;

        let result = convert(svg).unwrap();

        println!("{}", result.xml);

        assert!(result.xml.contains(r##"android:fillAlpha="0.5""##));
    }

    #[test]
    fn path_without_opacity_has_no_alpha_attribute() {
        let svg =
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">
            <path d="M0 0 L10 10" fill="#ff0000"/>
        </svg>"##;
        let result = convert(svg).unwrap();
        assert!(!result.xml.contains("fillAlpha"));
    }

    #[test]
    fn invalid_svg_returns_error() {
        assert!(convert("<not-svg").is_err());
    }
}
