use usvg::Transform;
use usvg::tiny_skia_path::{ Path, PathSegment };

use crate::paint::fmt_num;

fn point(p: usvg::tiny_skia_path::Point, t: Transform) -> String {
    let mut p = p;
    t.map_point(&mut p);

    format!("{} {}", fmt_num(p.x), fmt_num(p.y))
}

/// 将 tiny-skia Path 转换为 Android VectorDrawable pathData。
pub(crate) fn to_android_path_data(path: &Path, transform: Transform) -> String {
    let mut out = String::new();

    for segment in path.segments() {
        if !out.is_empty() {
            out.push(' ');
        }

        match segment {
            PathSegment::MoveTo(p) => {
                out.push_str("M ");
                out.push_str(&point(p, transform));
            }

            PathSegment::LineTo(p) => {
                out.push_str("L ");
                out.push_str(&point(p, transform));
            }

            PathSegment::QuadTo(p1, p) => {
                out.push_str("Q ");
                out.push_str(&point(p1, transform));
                out.push(' ');
                out.push_str(&point(p, transform));
            }

            PathSegment::CubicTo(p1, p2, p) => {
                out.push_str("C ");
                out.push_str(&point(p1, transform));
                out.push(' ');
                out.push_str(&point(p2, transform));
                out.push(' ');
                out.push_str(&point(p, transform));
            }

            PathSegment::Close => {
                out.push('Z');
            }
        }
    }

    out
}
