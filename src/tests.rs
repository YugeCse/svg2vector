#[cfg(test)]
mod tests {
    use crate::{ Conversion, convert };
    use crate::clipper::{ collect_clip_contours, flatten_path, intersect_paths, intersection };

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
     width="100" height="100"
     viewBox="0 0 100 100">

    <defs>
        <clipPath id="clip">
            <circle cx="50" cy="50" r="30"/>
        </clipPath>

        <linearGradient id="gradient"
                        x1="0" y1="0"
                        x2="1" y2="1">
            <stop offset="0%" stop-color="#FF0000"/>
            <stop offset="100%" stop-color="#0000FF"/>
        </linearGradient>
    </defs>

    <rect x="0" y="0"
          width="100" height="100"
          fill="url(#gradient)"
          clip-path="url(#clip)"/>

</svg>
    "##;
        let result = convert_svg(svg);
        let output = result.xml;
        println!("\n\n{output}")
    }

    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::core::overlay_rule::OverlayRule;
    use i_overlay::float::single::SingleFloatOverlay;

    #[test]
    fn test_rect_intersection() {
        let subject = [
            [0.0_f32, 0.0],
            [100.0, 0.0],
            [100.0, 100.0],
            [0.0, 100.0],
        ];

        let clip = [
            [20.0_f32, 20.0],
            [80.0, 20.0],
            [80.0, 80.0],
            [20.0, 80.0],
        ];

        let result = subject.overlay(&clip, OverlayRule::Intersect, FillRule::NonZero);

        println!("{:#?}", result);
    }

    #[test]
    fn test_circle_rect_intersection() {
        use i_overlay::core::fill_rule::FillRule;
        use i_overlay::core::overlay_rule::OverlayRule;
        use i_overlay::float::single::SingleFloatOverlay;

        let circle = [
            [80.0_f32, 50.0],
            [80.0, 66.56854],
            [66.56854, 80.0],
            [50.0, 80.0],
            [33.431458, 80.0],
            [20.0, 66.56854],
            [20.0, 50.0],
            [20.0, 33.431458],
            [33.431458, 20.0],
            [50.0, 20.0],
            [66.56854, 20.0],
            [80.0, 33.431458],
        ];

        let rect = [
            [0.0_f32, 0.0],
            [100.0, 0.0],
            [100.0, 100.0],
            [0.0, 100.0],
        ];

        let result = circle.overlay(&rect, OverlayRule::Intersect, FillRule::NonZero);

        println!("{:#?}", result);
    }

    #[test]
    fn test_rectangle_intersection() {
        use tiny_skia_path::PathBuilder;
        use i_overlay::core::fill_rule::FillRule;

        let mut subject_builder = PathBuilder::new();
        subject_builder.move_to(0.0, 0.0);
        subject_builder.line_to(100.0, 0.0);
        subject_builder.line_to(100.0, 100.0);
        subject_builder.line_to(0.0, 100.0);
        subject_builder.close();

        let mut clip_builder = PathBuilder::new();
        clip_builder.move_to(20.0, 20.0);
        clip_builder.line_to(80.0, 20.0);
        clip_builder.line_to(80.0, 80.0);
        clip_builder.line_to(20.0, 80.0);
        clip_builder.close();

        let subject = subject_builder.finish().unwrap();
        let clip = clip_builder.finish().unwrap();

        let result = intersect_paths(&subject, &clip, FillRule::NonZero).unwrap();

        let contours = flatten_path(&result);

        assert_eq!(contours.len(), 1);
        assert_eq!(contours[0].len(), 4);
    }

    #[test]
    fn test_circle_intersection() {
        use i_overlay::core::fill_rule::FillRule;
        use tiny_skia_path::PathBuilder;

        // Subject：100 × 100 矩形
        let mut subject_builder = PathBuilder::new();
        subject_builder.move_to(0.0, 0.0);
        subject_builder.line_to(100.0, 0.0);
        subject_builder.line_to(100.0, 100.0);
        subject_builder.line_to(0.0, 100.0);
        subject_builder.close();

        // Clip：中心 (50, 50)，半径 30 的圆。
        // 使用四段三次贝塞尔曲线构造圆。
        let k = 0.55228475 * 30.0;

        let mut clip_builder = PathBuilder::new();
        clip_builder.move_to(80.0, 50.0);

        clip_builder.cubic_to(80.0, 50.0 + k, 50.0 + k, 80.0, 50.0, 80.0);

        clip_builder.cubic_to(50.0 - k, 80.0, 20.0, 50.0 + k, 20.0, 50.0);

        clip_builder.cubic_to(20.0, 50.0 - k, 50.0 - k, 20.0, 50.0, 20.0);

        clip_builder.cubic_to(50.0 + k, 20.0, 80.0, 50.0 - k, 80.0, 50.0);

        clip_builder.close();

        let subject = subject_builder.finish().unwrap();
        let clip = clip_builder.finish().unwrap();

        let result = intersect_paths(&subject, &clip, FillRule::NonZero).expect(
            "circle intersection should produce a path"
        );

        let contours = flatten_path(&result);

        assert_eq!(contours.len(), 1);

        let contour = &contours[0];

        // 圆形离散后应包含多个点。
        assert!(contour.len() > 20);

        let min_x = contour
            .iter()
            .map(|p| p[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = contour
            .iter()
            .map(|p| p[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let min_y = contour
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = contour
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!((min_x - 20.0).abs() < 0.5);
        assert!((max_x - 80.0).abs() < 0.5);
        assert!((min_y - 20.0).abs() < 0.5);
        assert!((max_y - 80.0).abs() < 0.5);
    }

    #[test]
    fn test_intersection_with_hole() {
        use i_overlay::core::fill_rule::FillRule;

        let subject = vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]];

        // 外部矩形 + 内部矩形孔洞。
        // NonZero 规则下，内外轮廓需要相反方向。
        let clip = vec![
            vec![[10.0, 10.0], [90.0, 10.0], [90.0, 90.0], [10.0, 90.0]],
            vec![[30.0, 30.0], [30.0, 70.0], [70.0, 70.0], [70.0, 30.0]]
        ];

        let result = intersection(&subject, &clip, FillRule::NonZero);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 2);

        let outer = &result[0][0];
        let inner = &result[0][1];

        assert_eq!(outer.len(), 4);
        assert_eq!(inner.len(), 4);
    }

    #[test]
    fn test_multiple_shapes_intersection() {
        use i_overlay::core::fill_rule::FillRule;

        // 两个互不相连的矩形。
        let subject = vec![
            vec![[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]],
            vec![[60.0, 60.0], [90.0, 60.0], [90.0, 90.0], [60.0, 90.0]]
        ];

        // 一个覆盖两个矩形的裁剪区域。
        let clip = vec![vec![[10.0, 10.0], [80.0, 10.0], [80.0, 80.0], [10.0, 80.0]]];

        let result = intersection(&subject, &clip, FillRule::NonZero);

        assert_eq!(result.len(), 2);

        for shape in &result {
            assert_eq!(shape.len(), 1);
            assert_eq!(shape[0].len(), 4);
        }
    }

    #[test]
    fn test_flatten_path_with_transform() {
        use tiny_skia_path::{ PathBuilder, Transform };

        let mut builder = PathBuilder::new();
        builder.move_to(0.0, 0.0);
        builder.line_to(100.0, 0.0);
        builder.line_to(100.0, 100.0);
        builder.line_to(0.0, 100.0);
        builder.close();

        let path = builder.finish().unwrap();

        let transform = Transform::from_translate(20.0, 30.0);

        let contours = crate::clipper::flatten_path_with_transform(&path, transform, 0.25);

        assert_eq!(contours.len(), 1);

        let contour = &contours[0];

        let min_x = contour
            .iter()
            .map(|p| p[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = contour
            .iter()
            .map(|p| p[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let min_y = contour
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = contour
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!((min_x - 20.0).abs() < 0.001);
        assert!((max_x - 120.0).abs() < 0.001);
        assert!((min_y - 30.0).abs() < 0.001);
        assert!((max_y - 130.0).abs() < 0.001);
    }

    #[test]
    fn test_collect_clip_contours_with_nested_transforms() {
        let svg =
            r#"
<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
    <defs>
        <clipPath id="clip">
            <g clip-rule="evenodd">
                <path d="M0 0 H100 V100 H0 Z M25 25 H75 V75 H25 Z"/>
            </g>
        </clipPath>
    </defs>

    <g clip-path="url(#clip)">
        <rect width="100" height="100"/>
    </g>
</svg>
    "#;
        println!("SVG input:\n{svg}");
        let preprocessed_svg = crate::clip_path_preprocessor
            ::preprocess(svg)
            .map_err(|e| e.to_string())
            .unwrap();

        println!("Preprocessed SVG:\n{}", preprocessed_svg);

        let options = usvg::Options::default();
        let resolvers = usvg::Resolvers::default();

        let tree = usvg::Tree::from_str(&preprocessed_svg, &options, &resolvers).unwrap();
        println!("clip_paths count: {}", tree.clip_paths().len());
        println!("root children count: {}", tree.root().children().len());
        println!("root tree:\n{:#?}", tree.root());
        let clip = tree.clip_paths().first().expect("clipPath not found");

        // 检查轮廓数量
        let contours = collect_clip_contours(clip, tiny_skia_path::Transform::identity(), 0.25);

        assert_eq!(contours.len(), 2);

        let contour = &contours[0];

        let min_x = contour
            .iter()
            .map(|p| p[0])
            .fold(f32::INFINITY, f32::min);
        let min_y = contour
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let max_x = contour
            .iter()
            .map(|p| p[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let max_y = contour
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!((min_x - 0.0).abs() < 0.01);
        assert!((min_y - 0.0).abs() < 0.01);
        assert!((max_x - 100.0).abs() < 0.01);
        assert!((max_y - 100.0).abs() < 0.01);

        let inner = &contours[1];

        let inner_min_x = inner
            .iter()
            .map(|p| p[0])
            .fold(f32::INFINITY, f32::min);
        let inner_min_y = inner
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let inner_max_x = inner
            .iter()
            .map(|p| p[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let inner_max_y = inner
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!((inner_min_x - 25.0).abs() < 0.01);
        assert!((inner_min_y - 25.0).abs() < 0.01);
        assert!((inner_max_x - 75.0).abs() < 0.01);
        assert!((inner_max_y - 75.0).abs() < 0.01);
    }
}
