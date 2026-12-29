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
}
