use usvg::{ Node, Options, Paint, Tree };

use crate::{
    Conversion,
    Error,
    Result,
    paint::{ alpha_attr, fmt_num },
    path_data::to_android_path_data,
};

pub(crate) fn convert(svg: &str) -> Result<Conversion> {
    let options = Options::default();
    let resolvers = usvg::Resolvers::default();
    let preprocessed_svg = crate::clip_path_preprocessor
        ::preprocess(svg)
        .map_err(Error::InvalidSvg)?;

    let tree = Tree::from_str(&preprocessed_svg, &options, &resolvers)?;
    println!("{:#?}", tree);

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
            r#"<vector xmlns:android="http://schemas.android.com/apk/res/android" xmlns:aapt="http://schemas.android.com/aapt" android:width="{}dp" android:height="{}dp" android:viewportWidth="{}" android:viewportHeight="{}">"#,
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
        let data = to_android_path_data(path.data(), transform);

        if data.is_empty() {
            return;
        }

        // 暂存 Gradient Stroke，保证最终绘制顺序是 Fill -> Stroke。
        let mut gradient_stroke_xml = String::new();

        let mut attrs = format!(r#" android:pathData="{}""#, data);
        let mut children = String::new();

        // Fill
        if let Some(fill) = path.fill() {
            let fill_alpha = fill.opacity().get() * group_opacity;

            match fill.paint() {
                Paint::Color(color) => {
                    attrs.push_str(
                        &format!(r#" android:fillColor="{}""#, crate::paint::color_hex(*color))
                    );

                    if let Some(alpha) = alpha_attr("fillAlpha", fill_alpha) {
                        attrs.push_str(&alpha);
                    }
                }

                Paint::LinearGradient(gradient) => {
                    if let Some(alpha) = alpha_attr("fillAlpha", fill_alpha) {
                        attrs.push_str(&alpha);
                    }

                    self.write_linear_gradient(&mut children, gradient.as_ref(), transform);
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

            match fill.rule() {
                usvg::FillRule::EvenOdd => {
                    attrs.push_str(r#" android:fillType="evenOdd""#);
                }
                usvg::FillRule::NonZero => {}
            }
        } else {
            attrs.push_str(r##" android:fillColor="#00000000""##);
        }

        // Stroke
        if let Some(stroke) = path.stroke() {
            match stroke.paint() {
                Paint::Color(color) => {
                    attrs.push_str(
                        &format!(r#" android:strokeColor="{}""#, crate::paint::color_hex(*color))
                    );

                    let alpha = stroke.opacity().get() * group_opacity;

                    if let Some(attr) = alpha_attr("strokeAlpha", alpha) {
                        attrs.push_str(&attr);
                    }

                    attrs.push_str(
                        &format!(r#" android:strokeWidth="{}""#, fmt_num(stroke.width().get()))
                    );

                    attrs.push_str(
                        &format!(r#" android:strokeLineCap="{}""#, match stroke.linecap() {
                            usvg::LineCap::Butt => "butt",
                            usvg::LineCap::Round => "round",
                            usvg::LineCap::Square => "square",
                        })
                    );

                    attrs.push_str(
                        &format!(r#" android:strokeLineJoin="{}""#, match stroke.linejoin() {
                            usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => "miter",
                            usvg::LineJoin::Round => "round",
                            usvg::LineJoin::Bevel => "bevel",
                        })
                    );

                    attrs.push_str(
                        &format!(
                            r#" android:strokeMiterLimit="{}""#,
                            fmt_num(stroke.miterlimit().get())
                        )
                    );

                    if let Some(dash) = stroke.dasharray() {
                        attrs.push_str(
                            &format!(
                                r#" android:strokeDashArray="{}""#,
                                dash
                                    .iter()
                                    .map(|v| fmt_num(*v))
                                    .collect::<Vec<_>>()
                                    .join(",")
                            )
                        );

                        attrs.push_str(
                            &format!(
                                r#" android:strokeDashOffset="{}""#,
                                fmt_num(stroke.dashoffset())
                            )
                        );
                    }
                }

                Paint::LinearGradient(gradient) => {
                    self.write_gradient_stroke(
                        &mut gradient_stroke_xml,
                        path,
                        stroke,
                        gradient.as_ref(),
                        group_opacity
                    );
                }

                paint => {
                    self.warnings.push(
                        format!(
                            "Path '{}' uses unsupported stroke paint {:?}; stroke omitted.",
                            path.id(),
                            paint
                        )
                    );
                }
            }
        }

        // 是否需要输出原始 Path。
        // Gradient Stroke 已经展开成独立的 Fill Path，不需要原始 Path 承担 Stroke。
        let has_fill = path.fill().is_some();
        let has_solid_stroke = path
            .stroke()
            .is_some_and(|stroke| { matches!(stroke.paint(), Paint::Color(_)) });

        // 先输出原始 Path（Fill / 普通纯色 Stroke）。
        if has_fill || has_solid_stroke {
            self.xml.push_str("<path");
            self.xml.push_str(&attrs);

            if children.is_empty() {
                self.xml.push_str("/>");
            } else {
                self.xml.push('>');
                self.xml.push_str(&children);
                self.xml.push_str("</path>");
            }
        }

        // 再输出 Gradient Stroke 展开的轮廓。
        self.xml.push_str(&gradient_stroke_xml);
    }

    /// 输出 Android VectorDrawable Linear Gradient。
    fn write_linear_gradient(
        &mut self,
        output: &mut String,
        gradient: &usvg::LinearGradient,
        path_transform: usvg::Transform
    ) {
        // Gradient 坐标先应用 gradientTransform，
        // 再应用 Path 的绝对变换。
        let gradient_transform = gradient.transform();

        let mut start = usvg::tiny_skia_path::Point::from_xy(gradient.x1(), gradient.y1());

        let mut end = usvg::tiny_skia_path::Point::from_xy(gradient.x2(), gradient.y2());

        gradient_transform.map_point(&mut start);
        gradient_transform.map_point(&mut end);

        path_transform.map_point(&mut start);
        path_transform.map_point(&mut end);

        output.push_str(r#"<aapt:attr name="android:fillColor"><gradient android:type="linear""#);

        output.push_str(
            &format!(
                r#" android:startX="{}" android:startY="{}" android:endX="{}" android:endY="{}""#,
                fmt_num(start.x),
                fmt_num(start.y),
                fmt_num(end.x),
                fmt_num(end.y)
            )
        );

        let tile_mode = match gradient.spread_method() {
            usvg::SpreadMethod::Pad => "clamp",
            usvg::SpreadMethod::Reflect => "mirror",
            usvg::SpreadMethod::Repeat => "repeat",
        };

        output.push_str(&format!(r#" android:tileMode="{}">"#, tile_mode));

        for stop in gradient.stops() {
            let color = stop.color();
            let alpha = (stop.opacity().get() * 255.0).round() as u8;

            let color_argb = format!(
                "#{:02X}{:02X}{:02X}{:02X}",
                alpha,
                color.red,
                color.green,
                color.blue
            );

            output.push_str(
                &format!(
                    r#"<item android:offset="{}" android:color="{}"/>"#,
                    fmt_num(stop.offset().get()),
                    color_argb
                )
            );
        }

        output.push_str("</gradient></aapt:attr>");
    }

    /// 将 Gradient Stroke 展开为 Fill Path，再应用原始 LinearGradient。
    fn write_gradient_stroke(
        &mut self,
        output: &mut String,
        path: &usvg::Path,
        stroke: &usvg::Stroke,
        gradient: &usvg::LinearGradient,
        group_opacity: f32
    ) {
        let transform = path.abs_transform();

        // 根据 Path Transform 计算路径处理精度。
        let resolution_scale = usvg::tiny_skia_path::PathStroker::compute_resolution_scale(
            &transform
        );

        // 1. 先处理虚线。
        let dashed_path = if let Some(dash_array) = stroke.dasharray() {
            let Some(dash) = usvg::tiny_skia_path::StrokeDash::new(
                dash_array.to_vec(),
                stroke.dashoffset()
            ) else {
                self.warnings.push(
                    format!(
                        "Path '{}' has an invalid gradient stroke dash configuration.",
                        path.id()
                    )
                );
                return;
            };

            let Some(dashed) = path.data().dash(&dash, resolution_scale) else {
                self.warnings.push(format!("Path '{}' gradient stroke dashing failed.", path.id()));
                return;
            };

            Some(dashed)
        } else {
            None
        };

        // 没有 dasharray 时使用原始 Path；
        // 有 dasharray 时使用切分后的 Path。
        let source_path = dashed_path.as_ref().unwrap_or(path.data());

        // 2. 将 Stroke 展开为封闭轮廓。
        let skia_stroke = stroke.to_tiny_skia();

        let Some(outline) = source_path.stroke(&skia_stroke, resolution_scale) else {
            self.warnings.push(format!("Path '{}' gradient stroke expansion failed.", path.id()));
            return;
        };

        // 3. 转换轮廓 Path。
        let data = to_android_path_data(&outline, transform);

        if data.is_empty() {
            return;
        }

        let mut attrs = format!(r#" android:pathData="{}""#, data);

        // Stroke opacity × Group opacity。
        let alpha = stroke.opacity().get() * group_opacity;

        if let Some(attr) = alpha_attr("fillAlpha", alpha) {
            attrs.push_str(&attr);
        }

        let mut children = String::new();

        // 4. 复用现有 Gradient 导出逻辑。
        self.write_linear_gradient(&mut children, gradient, transform);

        // 5. 输出展开后的轮廓。
        output.push_str("<path");
        output.push_str(&attrs);
        output.push('>');
        output.push_str(&children);
        output.push_str("</path>");
    }
}
