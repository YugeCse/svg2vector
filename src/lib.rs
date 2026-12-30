mod converter;
mod error;
mod path_data;
mod paint;
mod clipper;
mod tests;
mod clip_path_preprocessor;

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
