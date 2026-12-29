use i_overlay::{
    core::{ fill_rule::FillRule, overlay_rule::OverlayRule },
    float::single::SingleFloatOverlay,
};

use tiny_skia_path::{ Path, PathBuilder, PathSegment, Point };

/// 一个封闭轮廓。
pub(crate) type Contour = Vec<[f32; 2]>;

/// 多个轮廓。
pub(crate) type Contours = Vec<Contour>;

/// Boolean 运算结果。
///
/// 第一层：Shape
/// 第二层：Shape 中的轮廓（包含 Hole）
/// 第三层：轮廓中的点
pub(crate) type ClippedShapes = Vec<Contours>;

/// 默认曲线离散化精度。
const DEFAULT_TOLERANCE: f32 = 0.25;

/// 最大递归深度。
const MAX_SUBDIVISION_DEPTH: u32 = 16;

type Point2 = [f32; 2];

/// 将 tiny-skia Path 转换为 i_overlay 轮廓。
pub fn flatten_path(path: &Path) -> Contours {
    flatten_path_with_tolerance(path, DEFAULT_TOLERANCE)
}

/// 自定义精度的 Path 离散化。
pub fn flatten_path_with_tolerance(path: &Path, tolerance: f32) -> Contours {
    let tolerance = if tolerance.is_finite() && tolerance > 0.0 {
        tolerance
    } else {
        DEFAULT_TOLERANCE
    };

    let mut contours = Vec::new();
    let mut current_contour = Vec::new();

    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => {
                finish_contour(&mut contours, &mut current_contour);
                push_point(&mut current_contour, point);
            }

            PathSegment::LineTo(point) => {
                push_point(&mut current_contour, point);
            }

            PathSegment::QuadTo(control, end) => {
                if let Some(start) = current_contour.last().copied() {
                    flatten_quad(
                        start,
                        [control.x, control.y],
                        [end.x, end.y],
                        tolerance,
                        0,
                        &mut current_contour
                    );
                }
            }

            PathSegment::CubicTo(control1, control2, end) => {
                if let Some(start) = current_contour.last().copied() {
                    flatten_cubic(
                        start,
                        [control1.x, control1.y],
                        [control2.x, control2.y],
                        [end.x, end.y],
                        tolerance,
                        0,
                        &mut current_contour
                    );
                }
            }

            PathSegment::Close => {
                finish_contour(&mut contours, &mut current_contour);
            }
        }
    }

    // SVG 填充轮廓即使没有 Close，也需要隐式闭合。
    finish_contour(&mut contours, &mut current_contour);

    contours
}

/// 将 Path 应用 Transform 后，再转换为轮廓。
///
/// 返回的轮廓坐标已经处于变换后的坐标系。
pub fn flatten_path_with_transform(
    path: &Path,
    transform: tiny_skia_path::Transform,
    tolerance: f32
) -> Contours {
    let Some(transformed_path) = path.clone().transform(transform) else {
        return Vec::new();
    };

    flatten_path_with_tolerance(&transformed_path, tolerance)
}

/// 在同一个目标坐标系中计算两个 Path 的交集。
///
/// subject_transform 和 clip_transform 必须分别将两个 Path
/// 转换到同一个坐标系。
pub fn intersect_paths_with_transforms(
    subject: &Path,
    subject_transform: tiny_skia_path::Transform,
    clip: &Path,
    clip_transform: tiny_skia_path::Transform,
    fill_rule: FillRule
) -> Option<Path> {
    let subject = flatten_path_with_transform(subject, subject_transform, DEFAULT_TOLERANCE);

    let clip = flatten_path_with_transform(clip, clip_transform, DEFAULT_TOLERANCE);

    let result = intersection(&subject, &clip, fill_rule);

    build_path(&result)
}

/// 添加有效且不重复的点。
fn push_point(contour: &mut Contour, point: Point) {
    if !point.x.is_finite() || !point.y.is_finite() {
        return;
    }

    push_point2(contour, [point.x, point.y]);
}

fn push_point2(contour: &mut Contour, point: Point2) {
    if !point[0].is_finite() || !point[1].is_finite() {
        return;
    }

    if contour.last().is_some_and(|last| { last[0] == point[0] && last[1] == point[1] }) {
        return;
    }

    contour.push(point);
}

/// 完成一个轮廓。
///
/// i_overlay 会自动闭合输入轮廓，
/// 因此不需要重复添加首点。
fn finish_contour(contours: &mut Contours, current: &mut Contour) {
    if current.len() >= 3 {
        if current.first() == current.last() {
            current.pop();
        }

        if current.len() >= 3 {
            contours.push(std::mem::take(current));
            return;
        }
    }

    current.clear();
}

/// 二次贝塞尔曲线离散化。
fn flatten_quad(
    start: Point2,
    control: Point2,
    end: Point2,
    tolerance: f32,
    depth: u32,
    output: &mut Vec<Point2>
) {
    if depth >= MAX_SUBDIVISION_DEPTH || point_line_distance(control, start, end) <= tolerance {
        push_point2(output, end);
        return;
    }

    // De Casteljau 二分。
    let p01 = midpoint(start, control);
    let p12 = midpoint(control, end);
    let p012 = midpoint(p01, p12);

    flatten_quad(start, p01, p012, tolerance, depth + 1, output);

    flatten_quad(p012, p12, end, tolerance, depth + 1, output);
}

/// 三次贝塞尔曲线离散化。
fn flatten_cubic(
    start: Point2,
    control1: Point2,
    control2: Point2,
    end: Point2,
    tolerance: f32,
    depth: u32,
    output: &mut Vec<Point2>
) {
    if
        depth >= MAX_SUBDIVISION_DEPTH ||
        (point_line_distance(control1, start, end) <= tolerance &&
            point_line_distance(control2, start, end) <= tolerance)
    {
        push_point2(output, end);
        return;
    }

    // De Casteljau 二分。
    let p01 = midpoint(start, control1);
    let p12 = midpoint(control1, control2);
    let p23 = midpoint(control2, end);

    let p012 = midpoint(p01, p12);
    let p123 = midpoint(p12, p23);

    let p0123 = midpoint(p012, p123);

    flatten_cubic(start, p01, p012, p0123, tolerance, depth + 1, output);

    flatten_cubic(p0123, p123, p23, end, tolerance, depth + 1, output);
}

/// 计算点到线段所在直线的距离。
fn point_line_distance(point: Point2, start: Point2, end: Point2) -> f32 {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];

    let length_squared = dx * dx + dy * dy;

    if length_squared <= f32::EPSILON {
        return distance(point, start);
    }

    let cross = (point[0] - start[0]) * dy - (point[1] - start[1]) * dx;

    cross.abs() / length_squared.sqrt()
}

/// 两点距离。
fn distance(a: Point2, b: Point2) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];

    (dx * dx + dy * dy).sqrt()
}

/// 两点中点。
fn midpoint(a: Point2, b: Point2) -> Point2 {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

/// 对两个轮廓集合执行交集。
///
/// 注意：
/// - subject 和 clip 使用相同的 FillRule。
/// - 输入轮廓会被视为封闭区域。
/// - 返回值保留 Shape 与 Hole 的层级。
pub(crate) fn intersection(
    subject: &Contours,
    clip: &Contours,
    fill_rule: FillRule
) -> ClippedShapes {
    if subject.is_empty() || clip.is_empty() {
        return Vec::new();
    }

    let subject = valid_contours(subject);
    let clip = valid_contours(clip);

    if subject.is_empty() || clip.is_empty() {
        return Vec::new();
    }

    subject.overlay(&clip, OverlayRule::Intersect, fill_rule)
}

/// 过滤无效轮廓。
fn valid_contours(contours: &Contours) -> Contours {
    contours
        .iter()
        .filter(|contour| {
            contour.len() >= 3 &&
                contour.iter().all(|point| { point[0].is_finite() && point[1].is_finite() })
        })
        .cloned()
        .collect()
}

/// 将 i_overlay 结果重新构建成 tiny-skia Path。
pub(crate) fn build_path(shapes: &ClippedShapes) -> Option<Path> {
    let mut builder = PathBuilder::new();

    for shape in shapes {
        for contour in shape {
            if contour.len() < 3 {
                continue;
            }

            let first = contour[0];

            builder.move_to(first[0], first[1]);

            for point in &contour[1..] {
                builder.line_to(point[0], point[1]);
            }

            builder.close();
        }
    }

    builder.finish()
}

/// 直接对两个 tiny-skia Path 执行交集。
pub(crate) fn intersect_paths(subject: &Path, clip: &Path, fill_rule: FillRule) -> Option<Path> {
    let subject_contours = flatten_path(subject);
    let clip_contours = flatten_path(clip);

    let result = intersection(&subject_contours, &clip_contours, fill_rule);

    build_path(&result)
}

pub fn collect_clip_contours(
    clip: &usvg::ClipPath,
    parent_transform: tiny_skia_path::Transform,
    tolerance: f32
) -> Contours {
    let transform = parent_transform.pre_concat(clip.transform());

    let mut contours = Vec::new();

    collect_group_contours(clip.root(), transform, tolerance, &mut contours);

    contours
}

pub fn collect_group_contours(
    group: &usvg::Group,
    parent_transform: tiny_skia_path::Transform,
    tolerance: f32,
    output: &mut Contours
) {
    let transform = parent_transform.pre_concat(group.transform());

    for child in group.children() {
        match child {
            usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }

                let flattened = flatten_path_with_transform(path.data(), transform, tolerance);

                output.extend(flattened);
            }

            usvg::Node::Group(child_group) => {
                collect_group_contours(child_group, transform, tolerance, output);
            }

            usvg::Node::Text(text) => {
                collect_group_contours(text.flattened(), transform, tolerance, output);
            }

            _ => {}
        }
    }
}
