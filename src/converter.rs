use usvg::{ Node, Options, Paint, Tree };

use crate::{
    Conversion,
    Error,
    Result,
    paint::{ alpha_attr, fmt_num, solid_color },
    path_data::to_android_path_data,
};

pub(crate) fn convert(svg: &str) -> Result<Conversion> {
    let options = Options::default();
    let resolvers = usvg::Resolvers::default();
    let tree = Tree::from_str(svg, &options, &resolvers)?;

    let size = tree.size();

    if
        !size.width().is_finite() ||
        !size.height().is_finite() ||
        size.width() <= 0.0 ||
        size.height() <= 0.0
    {
        return Err(Error::InvalidSize);
    }

    let mut state = State {
        xml: String::new(),
        warnings: Vec::new(),
    };

    state.xml.push_str(
        &format!(
            r#"<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="{}dp" android:height="{}dp" android:viewportWidth="{}" android:viewportHeight="{}">"#,
            fmt_num(size.width()),
            fmt_num(size.height()),
            fmt_num(size.width()),
            fmt_num(size.height())
        )
    );

    state.visit_group(tree.root(), 1.0);

    state.xml.push_str("</vector>");

    Ok(Conversion {
        xml: state.xml,
        warnings: state.warnings,
    })
}

struct State {
    xml: String,
    warnings: Vec<String>,
}

impl State {
    /// 递归遍历 Group，并累计父级透明度。
    fn visit_group(&mut self, group: &usvg::Group, parent_opacity: f32) {
        let group_opacity = group.opacity().get();
        let opacity = parent_opacity * group_opacity;

        if group_opacity < 0.9999 {
            self.warnings.push(
                format!(
                    "Group '{}' has opacity {}. Its opacity is approximated by multiplying child paint alpha. Overlapping paths may render differently.",
                    group.id(),
                    group_opacity
                )
            );
        }

        if group.clip_path().is_some() {
            self.warnings.push(
                format!("Group '{}' uses clipPath; clipping is not implemented.", group.id())
            );
        }

        if group.mask().is_some() {
            self.warnings.push(
                format!("Group '{}' uses mask; masks are not supported.", group.id())
            );
        }

        if !group.filters().is_empty() {
            self.warnings.push(
                format!("Group '{}' uses filters; filters are not supported.", group.id())
            );
        }

        for node in group.children() {
            match node {
                Node::Group(child) => {
                    self.visit_group(child, opacity);
                }

                Node::Path(path) => {
                    self.visit_path(path, opacity);
                }

                Node::Image(image) => {
                    self.warnings.push(
                        format!(
                            "Image node '{}' cannot be represented by VectorDrawable.",
                            image.id()
                        )
                    );
                }

                Node::Text(text) => {
                    self.warnings.push(
                        format!(
                            "Text node '{}' cannot be represented by VectorDrawable.",
                            text.id()
                        )
                    );
                }
            }
        }
    }

    fn visit_path(&mut self, path: &usvg::Path, group_opacity: f32) {
        if !path.is_visible() {
            return;
        }

        let transform = path.abs_transform();
        let data = to_android_path_data(path, transform);

        if data.is_empty() {
            return;
        }

        self.xml.push_str("<path");

        // Fill
        if let Some(fill) = path.fill() {
            match fill.paint() {
                Paint::Color(color) => {
                    self.xml.push_str(
                        &format!(r#" android:fillColor="{}""#, crate::paint::color_hex(*color))
                    );

                    let alpha = fill.opacity().get() * group_opacity;

                    if let Some(attr) = alpha_attr("fillAlpha", alpha) {
                        self.xml.push_str(&attr);
                    }

                    match fill.rule() {
                        usvg::FillRule::EvenOdd => {
                            self.xml.push_str(r#" android:fillType="evenOdd""#);
                        }
                        usvg::FillRule::NonZero => {}
                    }
                }

                paint => {
                    self.warnings.push(
                        format!(
                            "Path '{}' uses unsupported fill paint {:?}; fill omitted.",
                            path.id(),
                            paint
                        )
                    );
                }
            }
        } else {
            self.xml.push_str(r##" android:fillColor="#00000000""##);
        }

        // Stroke
        if let Some(stroke) = path.stroke() {
            if let Some(color) = solid_color(stroke.paint()) {
                self.xml.push_str(&format!(r#" android:strokeColor="{color}""#));

                let alpha = stroke.opacity().get() * group_opacity;

                if let Some(attr) = alpha_attr("strokeAlpha", alpha) {
                    self.xml.push_str(&attr);
                }

                self.xml.push_str(
                    &format!(r#" android:strokeWidth="{}""#, fmt_num(stroke.width().get()))
                );

                self.xml.push_str(
                    &format!(r#" android:strokeLineCap="{}""#, match stroke.linecap() {
                        usvg::LineCap::Butt => "butt",
                        usvg::LineCap::Round => "round",
                        usvg::LineCap::Square => "square",
                    })
                );

                self.xml.push_str(
                    &format!(r#" android:strokeLineJoin="{}""#, match stroke.linejoin() {
                        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => "miter",
                        usvg::LineJoin::Round => "round",
                        usvg::LineJoin::Bevel => "bevel",
                    })
                );

                self.xml.push_str(
                    &format!(
                        r#" android:strokeMiterLimit="{}""#,
                        fmt_num(stroke.miterlimit().get())
                    )
                );

                if let Some(dash) = stroke.dasharray() {
                    self.xml.push_str(
                        &format!(
                            r#" android:strokeDashArray="{}""#,
                            dash
                                .iter()
                                .map(|v| fmt_num(*v))
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    );

                    self.xml.push_str(
                        &format!(r#" android:strokeDashOffset="{}""#, fmt_num(stroke.dashoffset()))
                    );
                }
            } else {
                self.warnings.push(
                    format!("Path '{}' uses gradient/pattern stroke; stroke omitted.", path.id())
                );
            }
        }

        self.xml.push_str(&format!(r#" android:pathData="{}"/>"#, data));
    }
}
