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

    fn convert_svg(svg: &str) -> Conversion {
        convert(svg).expect("SVG conversion should succeed")
    }

    fn assert_contains(xml: &str, expected: &str) {
        assert!(
            xml.contains(expected),
            "\nExpected XML to contain:\n{}\n\nActual XML:\n{}",
            expected,
            xml
        );
    }

    fn assert_not_contains(xml: &str, unexpected: &str) {
        assert!(
            !xml.contains(unexpected),
            "\nExpected XML NOT to contain:\n{}\n\nActual XML:\n{}",
            unexpected,
            xml
        );
    }

    // 1. 非法 SVG 应返回错误
    #[test]
    fn invalid_svg_returns_error() {
        let result = convert("<svg><invalid");

        assert!(result.is_err());
    }

    // 2. 普通 Path 不应该产生透明度属性
    #[test]
    fn path_without_opacity_has_no_alpha_attribute() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <path
                    fill="#B39412"
                    d="M10 10 H90 V90 H10 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_not_contains(&result.xml, "android:fillAlpha");
        assert_not_contains(&result.xml, "android:strokeAlpha");
    }

    // 3. Path opacity 应转换成 fillAlpha
    #[test]
    fn path_opacity_becomes_fill_alpha() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <path
                    opacity="0.5"
                    fill="#B39412"
                    d="M10 10 H90 V90 H10 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:fillAlpha="0.5""##);
    }

    // 4. fill-opacity 应转换成 fillAlpha
    #[test]
    fn fill_opacity_becomes_fill_alpha() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <path
                    fill="#B39412"
                    fill-opacity="0.5"
                    d="M10 10 H90 V90 H10 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:fillAlpha="0.5""##);
    }

    // 5. stroke-opacity 应转换成 strokeAlpha
    #[test]
    fn stroke_opacity_becomes_stroke_alpha() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <path
                    fill="none"
                    stroke="#FF0000"
                    stroke-width="4"
                    stroke-opacity="0.5"
                    d="M10 10 L90 90"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:strokeAlpha="0.5""##);
    }

    // 6. Group opacity 应传递给子 Path
    #[test]
    fn group_opacity_becomes_child_alpha() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <g opacity="0.5">
                    <path
                        fill="#B39412"
                        d="M10 10 H90 V90 H10 Z"
                    />
                </g>
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:fillAlpha="0.5""##);
    }

    // 7. 嵌套 Group opacity 应累计
    #[test]
    fn nested_group_opacity_is_multiplied() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <g opacity="0.5">
                    <g opacity="0.5">
                        <path
                            fill="#B39412"
                            d="M10 10 H90 V90 H10 Z"
                        />
                    </g>
                </g>
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:fillAlpha="0.25""##);
    }

    // 8. Path opacity 与 fill-opacity 应叠加
    #[test]
    fn path_opacity_and_fill_opacity_are_multiplied() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <path
                    opacity="0.5"
                    fill-opacity="0.5"
                    fill="#B39412"
                    d="M10 10 H90 V90 H10 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:fillAlpha="0.25""##);
    }

    // 9. Group opacity 应同时影响 Fill 和 Stroke
    #[test]
    fn group_opacity_affects_fill_and_stroke() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <g opacity="0.5">
                    <path
                        fill="#B39412"
                        stroke="#FF0000"
                        stroke-width="4"
                        d="M10 10 H90 V90 H10 Z"
                    />
                </g>
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:fillAlpha="0.5""##);
        assert_contains(&result.xml, r##"android:strokeAlpha="0.5""##);
    }

    // 10. Group opacity 与 Stroke opacity 应叠加
    #[test]
    fn group_opacity_and_stroke_opacity_are_multiplied() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <g opacity="0.5">
                    <path
                        fill="none"
                        stroke="#FF0000"
                        stroke-width="4"
                        stroke-opacity="0.5"
                        d="M10 10 L90 90"
                    />
                </g>
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r##"android:strokeAlpha="0.25""##);
    }

    // 11. 基础 Linear Gradient
    #[test]
    fn linear_gradient_basic() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <defs>
                    <linearGradient id="gradient"
                        x1="0" y1="0"
                        x2="100" y2="0"
                        gradientUnits="userSpaceOnUse">
                        <stop offset="0" stop-color="#FF0000"/>
                        <stop offset="1" stop-color="#0000FF"/>
                    </linearGradient>
                </defs>

                <path
                    fill="url(#gradient)"
                    d="M0 0 H100 V100 H0 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r#"android:type="linear""#);
        assert_contains(&result.xml, r#"android:startX="0""#);
        assert_contains(&result.xml, r#"android:endX="100""#);
        assert_contains(&result.xml, "#FFFF0000");
        assert_contains(&result.xml, "#FF0000FF");
    }

    // 12. 多个 Gradient Stops
    #[test]
    fn linear_gradient_multiple_stops() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <defs>
                    <linearGradient id="gradient"
                        x1="0" y1="0"
                        x2="100" y2="0"
                        gradientUnits="userSpaceOnUse">
                        <stop offset="0" stop-color="#FF0000"/>
                        <stop offset="0.5" stop-color="#00FF00"/>
                        <stop offset="1" stop-color="#0000FF"/>
                    </linearGradient>
                </defs>

                <path
                    fill="url(#gradient)"
                    d="M0 0 H100 V100 H0 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_eq!(result.xml.matches("<item ").count(), 3);

        assert_contains(&result.xml, r#"android:offset="0""#);
        assert_contains(&result.xml, r#"android:offset="0.5""#);
        assert_contains(&result.xml, r#"android:offset="1""#);

        assert_contains(&result.xml, "#FFFF0000");
        assert_contains(&result.xml, "#FF00FF00");
        assert_contains(&result.xml, "#FF0000FF");
    }

    // 13. Gradient Stop opacity
    #[test]
    fn linear_gradient_stop_opacity() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <defs>
                    <linearGradient id="gradient"
                        x1="0" y1="0"
                        x2="100" y2="0"
                        gradientUnits="userSpaceOnUse">
                        <stop offset="0"
                              stop-color="#FF0000"
                              stop-opacity="0.5"/>
                        <stop offset="1"
                              stop-color="#0000FF"/>
                    </linearGradient>
                </defs>

                <path
                    fill="url(#gradient)"
                    d="M0 0 H100 V100 H0 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, "#80FF0000");
        assert_contains(&result.xml, "#FF0000FF");
    }

    // 14. Gradient 坐标
    #[test]
    fn linear_gradient_coordinates() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="200" height="100">
                <defs>
                    <linearGradient id="gradient"
                        x1="10" y1="20"
                        x2="150" y2="80"
                        gradientUnits="userSpaceOnUse">
                        <stop offset="0" stop-color="#FF0000"/>
                        <stop offset="1" stop-color="#0000FF"/>
                    </linearGradient>
                </defs>

                <path
                    fill="url(#gradient)"
                    d="M0 0 H200 V100 H0 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        assert_contains(&result.xml, r#"android:startX="10""#);
        assert_contains(&result.xml, r#"android:startY="20""#);
        assert_contains(&result.xml, r#"android:endX="150""#);
        assert_contains(&result.xml, r#"android:endY="80""#);
    }

    // 15. Gradient Transform + Path Transform
    #[test]
    fn linear_gradient_transform() {
        let svg =
            r##"
            <svg xmlns="http://www.w3.org/2000/svg"
                 width="100" height="100">
                <defs>
                    <linearGradient id="gradient"
                        x1="1" y1="2"
                        x2="3" y2="4"
                        gradientUnits="userSpaceOnUse"
                        gradientTransform="translate(10 20)">
                        <stop offset="0" stop-color="#FF0000"/>
                        <stop offset="1" stop-color="#0000FF"/>
                    </linearGradient>
                </defs>

                <path
                    transform="translate(5 7)"
                    fill="url(#gradient)"
                    d="M0 0 H100 V100 H0 Z"
                />
            </svg>
        "##;

        let result = convert_svg(svg);

        // GradientTransform: +10, +20
        // PathTransform: +5, +7
        // 最终坐标: +15, +27

        assert_contains(&result.xml, r#"android:startX="16""#);
        assert_contains(&result.xml, r#"android:startY="29""#);
        assert_contains(&result.xml, r#"android:endX="18""#);
        assert_contains(&result.xml, r#"android:endY="31""#);
    }

    #[test]
    fn test_output() {
        let svg =
            r##"
        <svg xmlns="http://www.w3.org/2000/svg"
            width="100"
            height="100"
            viewBox="0 0 100 100">

            <defs>
                <linearGradient
                    id="gradient"
                    x1="0%"
                    y1="50%"
                    x2="100%"
                    y2="50%"
                    gradientTransform="rotate(45)"
                    gradientUnits="objectBoundingBox">

                    <stop offset="0%" stop-color="#FF0000"/>
                    <stop offset="50%" stop-color="#00FF00"/>
                    <stop offset="100%" stop-color="#0000FF"/>
                </linearGradient>
            </defs>

            <rect
                x="0"
                y="0"
                width="100"
                height="50"
                fill="url(#gradient)" />
        </svg>"##;
        let result = convert_svg(svg);
        let output = result.xml;
        println!("\n\n{output}")
    }
}
