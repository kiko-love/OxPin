//! 标注几何、画笔样式和 RGBA 栅格合成。
//!
//! 与 UI 框解耦：坐标统一使用**裁剪区域本地物理像素**（设备真值），
//! 显示端按 `1 / pixels_per_point` 缩放绘制，保存时由 [`compose`]
//! 直接合成到 RGBA 缓冲上（tiny-skia 抗锯齿）。

mod background;
mod effects;
mod lettering;
pub use lettering::{replace_line, text_frame};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// 标注工具。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Text,
    Number,
    Redact,
    Mosaic,
    Blur,
    Zoom,
    Line,
    Dash,
    Spotlight,
    Ruler,
    Eraser,
    Rectangle,
    Ellipse,
    Arrow,
    Pen,
    Highlighter,
}

/// 标注样式：RGBA 颜色（非预乘）+ 线宽（裁剪本地物理像素）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub color: [u8; 4],
    pub width: f32,
}

impl Style {
    /// 荧光笔默认加粗三倍并半透明，在渲染层处理。
    pub fn highlighter(mut self) -> Self {
        self.width *= 3.0;
        self.color[3] = 96;
        self
    }
}

/// 一条标注。
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub id: u64,
    pub label: String,
    pub tool: Tool,
    /// 笔画点序列：矩形/椭圆为 [对角1, 对角2]，箭头为 [尾, 头]，画笔为折线。
    pub points: Vec<[f32; 2]>,
    pub style: Style,
}

/// 标注层：顺序叠加 + 撤销。
#[derive(Debug, Default, Clone)]
pub struct Layer {
    items: Vec<Annotation>,
    next_id: u64,
}

impl Layer {
    pub fn add(&mut self, tool: Tool, points: Vec<[f32; 2]>, style: Style) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Annotation {
            label: String::new(),
            id,
            tool,
            points,
            style,
        });
        id
    }

    /// 撤销最后一条；空层返回 `false`。
    pub fn undo(&mut self) -> bool {
        self.items.pop().is_some()
    }

    pub fn items(&self) -> &[Annotation] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// 归一化对角点为 (min, max)。
pub fn normalize_rect(p0: [f32; 2], p1: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    (
        [p0[0].min(p1[0]), p0[1].min(p1[1])],
        [p0[0].max(p1[0]), p0[1].max(p1[1])],
    )
}

/// 计算箭头头部两侧倒钩点：`tip` 箭头尖，`tail` 箭头尾。
pub fn arrow_barbs(tip: [f32; 2], tail: [f32; 2], head_len: f32) -> ([f32; 2], [f32; 2]) {
    let (dx, dy) = (tail[0] - tip[0], tail[1] - tip[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (ux, uy) = (dx / len, dy / len);
    // 倒钩长度：随线宽缩放，短线收敛到可见下限。
    let bl = head_len.max(len.min(24.0) * 0.5);
    let bx = tip[0] + ux * bl;
    let by = tip[1] + uy * bl;
    let base = 0.5774_f32 * bl; // tan(30°)，保证倒钩在视觉上覆盖线宽
    let left = [bx - uy * base, by + ux * base];
    let right = [bx + uy * base, by - ux * base];
    (left, right)
}

/// 把折线笔迹展开为带宽度的一半偏移多边形顶点序列
/// （沿法线左右各一组，闭合后即笔迹实体的填充多边形）。
/// 相邻段用 Miter 简化拼接，拐角视觉由填充自然覆盖。
pub fn stroke_to_polygon(points: &[[f32; 2]], width: f32) -> Vec<[f32; 2]> {
    let half = width.max(1.0) / 2.0;
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut lefts = Vec::with_capacity(points.len());
    let mut rights = Vec::with_capacity(points.len());
    for (i, &p) in points.iter().enumerate() {
        // 取前后段平均方向（端点用单侧段方向）。
        let dir = match (points.get(i.wrapping_sub(1)), points.get(i + 1)) {
            (Some(&prev), Some(&next)) => {
                let (d0, d1) = (
                    [p[0] - prev[0], p[1] - prev[1]],
                    [next[0] - p[0], next[1] - p[1]],
                );
                let l0 = (d0[0] * d0[0] + d0[1] * d0[1]).sqrt().max(1e-6);
                let l1 = (d1[0] * d1[0] + d1[1] * d1[1]).sqrt().max(1e-6);
                [
                    (d0[0] / l0 + d1[0] / l1) * 0.5,
                    (d0[1] / l0 + d1[1] / l1) * 0.5,
                ]
            }
            (Some(&prev), None) | (None, Some(&prev)) => {
                let q = if points[i] == prev {
                    points[(i + 1).min(points.len() - 1)]
                } else {
                    prev
                };
                [p[0] - q[0], p[1] - q[1]]
            }
            (None, None) => [1.0, 0.0],
        };
        let l = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-6);
        let (nx, ny) = (-dir[1] / l, dir[0] / l);
        lefts.push([p[0] + nx * half, p[1] + ny * half]);
        rights.push([p[0] - nx * half, p[1] - ny * half]);
    }
    // 多边形 = 左链正序 + 右链倒序。
    let mut polygon = lefts;
    polygon.extend(rights.into_iter().rev());
    polygon
}

/// 椭圆多边形近似：`segments` 段折线闭合逼近（显示端 64 段足够平滑）。
pub fn ellipse_polygon(min: [f32; 2], max: [f32; 2], segments: u32) -> Vec<[f32; 2]> {
    let cx = (min[0] + max[0]) / 2.0;
    let cy = (min[1] + max[1]) / 2.0;
    let rx = (max[0] - min[0]) / 2.0;
    let ry = (max[1] - min[1]) / 2.0;
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    let n = segments.max(8);
    (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}

/// 把标注合成到裁剪区域 RGBA 缓冲（就地修改）。
///
/// `scale`：标注坐标 → 缓冲像素的缩放（通常 1.0；标注本身已是物理像素）。
pub fn compose(base: &mut [u8], width: u32, height: u32, items: &[Annotation]) {
    // Sampling tools must not carry protected pixels into adjacent regions.
    redact(base, width, height, items);
    let Some(mut pixmap) = PixmapMut::from_bytes(base, width, height) else {
        return;
    };
    for item in items {
        let style = if item.tool == Tool::Highlighter {
            item.style.highlighter()
        } else {
            item.style
        };
        let color = tiny_skia::Color::from_rgba(
            style.color[0] as f32 / 255.0,
            style.color[1] as f32 / 255.0,
            style.color[2] as f32 / 255.0,
            style.color[3] as f32 / 255.0,
        )
        .unwrap_or_else(|| tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        let paint = Paint {
            shader: tiny_skia::Shader::SolidColor(color),
            anti_alias: true,
            ..Paint::default()
        };
        let stroke = Stroke {
            width: style.width.max(1.0),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };

        match item.tool {
            Tool::Redact | Tool::Select | Tool::Eraser => {}
            Tool::Text
            | Tool::Number
            | Tool::Blur
            | Tool::Mosaic
            | Tool::Zoom
            | Tool::Spotlight
            | Tool::Ruler
            | Tool::Dash => effects::apply(pixmap.data_mut(), width, height, item),
            Tool::Rectangle => {
                if let (Some([x0, y0]), Some([x1, y1])) =
                    (item.points.first().copied(), item.points.get(1).copied())
                {
                    let (min, max) = normalize_rect([x0, y0], [x1, y1]);
                    let mut pb = PathBuilder::new();
                    if let Some(rect) =
                        tiny_skia::Rect::from_xywh(min[0], min[1], max[0] - min[0], max[1] - min[1])
                    {
                        pb.push_rect(rect);
                    }
                    if let Some(path) = pb.finish() {
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                }
            }
            Tool::Ellipse => {
                if let (Some([x0, y0]), Some([x1, y1])) =
                    (item.points.first().copied(), item.points.get(1).copied())
                {
                    let (min, max) = normalize_rect([x0, y0], [x1, y1]);
                    let mut pb = PathBuilder::new();
                    push_oval(&mut pb, min, max);
                    if let Some(path) = pb.finish() {
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                }
            }
            Tool::Arrow => {
                if let (Some(&tail), Some(&tip)) = (item.points.first(), item.points.last()) {
                    let mut pb = PathBuilder::new();
                    pb.move_to(tail[0], tail[1]);
                    pb.line_to(tip[0], tip[1]);
                    let (left, right) = arrow_barbs(tip, tail, style.width * 5.0 + 10.0);
                    pb.move_to(left[0], left[1]);
                    pb.line_to(tip[0], tip[1]);
                    pb.line_to(right[0], right[1]);
                    if let Some(path) = pb.finish() {
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                }
            }
            Tool::Pen | Tool::Highlighter | Tool::Line => {
                if item.points.len() >= 2 {
                    let mut pb = PathBuilder::new();
                    pb.move_to(item.points[0][0], item.points[0][1]);
                    for p in &item.points[1..] {
                        pb.line_to(p[0], p[1]);
                    }
                    if let Some(path) = pb.finish() {
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                }
            }
        }
    }
    // Redaction is a final overwrite, independent of layer order and opacity.
    redact(base, width, height, items);
}

pub fn redact(base: &mut [u8], width: u32, height: u32, items: &[Annotation]) {
    for item in items.iter().filter(|a| a.tool == Tool::Redact) {
        effects::apply(base, width, height, item);
    }
}

/// 用四段三次贝塞尔逼近椭圆（tiny-skia 无原生椭圆图元）。
fn push_oval(pb: &mut PathBuilder, min: [f32; 2], max: [f32; 2]) {
    let cx = (min[0] + max[0]) / 2.0;
    let cy = (min[1] + max[1]) / 2.0;
    let rx = (max[0] - min[0]) / 2.0;
    let ry = (max[1] - min[1]) / 2.0;
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    // 经典常数：单位圆 90° 弧的贝塞尔控制距离。
    const K: f32 = 0.552_284_8;
    let (kx, ky) = (rx * K, ry * K);
    pb.move_to(cx + rx, cy);
    pb.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
    pb.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
    pb.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(width: f32) -> Style {
        Style {
            color: [255, 0, 0, 255],
            width,
        }
    }

    #[test]
    fn normalize_rect_swaps_axes() {
        let (min, max) = normalize_rect([10.0, 20.0], [5.0, 8.0]);
        assert_eq!(min, [5.0, 8.0]);
        assert_eq!(max, [10.0, 20.0]);
    }

    #[test]
    fn arrow_barbs_are_symmetric_about_axis() {
        let tip = [100.0, 100.0];
        let tail = [0.0, 100.0]; // 水平向右
        let (left, right) = arrow_barbs(tip, tail, 12.0);
        // 轴线 y=100：两侧倒钩对称分布
        assert!((left[1] - 100.0).abs() - (right[1] - 100.0).abs() < 1e-3);
        assert!(left[1] < 100.0 && right[1] > 100.0);
        // 倒钩在 tip 左侧（朝向尾部）
        assert!(left[0] < tip[0] && right[0] < tip[0]);
    }

    #[test]
    fn arrow_barbs_degenerate_short_line() {
        let (left, right) = arrow_barbs([5.0, 5.0], [5.1, 5.0], 10.0);
        assert!(left[0].is_finite() && right[0].is_finite());
    }

    #[test]
    fn stroke_polygon_width_offsets() {
        // 水平线段：法线偏移 ±width/2
        let poly = stroke_to_polygon(&[[0.0, 0.0], [10.0, 0.0]], 4.0);
        assert_eq!(poly.len(), 4);
        let ys: Vec<f32> = poly.iter().map(|p| p[1]).collect();
        assert!(
            ys.iter()
                .all(|&y| (y - 2.0).abs() < 1e-3 || (y + 2.0).abs() < 1e-3)
        );
    }

    #[test]
    fn stroke_polygon_single_point_passes_through() {
        let poly = stroke_to_polygon(&[[1.0, 2.0]], 4.0);
        assert_eq!(poly, vec![[1.0, 2.0]]);
    }

    #[test]
    fn ellipse_polygon_covers_bbox() {
        let poly = ellipse_polygon([0.0, 0.0], [100.0, 50.0], 64);
        assert_eq!(poly.len(), 64);
        let xs: Vec<f32> = poly.iter().map(|p| p[0]).collect();
        let ys: Vec<f32> = poly.iter().map(|p| p[1]).collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) <= 100.0 + 1e-3);
        assert!(xs.iter().cloned().fold(f32::MAX, f32::min) >= -1e-3);
        assert!(ys.iter().cloned().fold(f32::MIN, f32::max) <= 50.0 + 1e-3);
        // 中心 x=50, y=25
        let (cx, cy) = (xs.iter().sum::<f32>() / 64.0, ys.iter().sum::<f32>() / 64.0);
        assert!((cx - 50.0).abs() < 1e-2 && (cy - 25.0).abs() < 1e-2);
    }

    #[test]
    fn ellipse_polygon_degenerate_empty() {
        assert!(ellipse_polygon([10.0, 10.0], [10.0, 10.0], 64).is_empty());
    }

    #[test]
    fn layer_add_and_undo() {
        let mut layer = Layer::default();
        assert!(!layer.undo());
        assert!(layer.is_empty());
        let id0 = layer.add(Tool::Pen, vec![[0.0, 0.0], [1.0, 1.0]], style(2.0));
        let id1 = layer.add(Tool::Rectangle, vec![[0.0, 0.0], [9.0, 9.0]], style(2.0));
        assert_eq!(id1, id0 + 1);
        assert_eq!(layer.items().len(), 2);
        assert!(layer.undo());
        assert_eq!(layer.items().len(), 1);
        assert!(layer.undo());
        assert!(layer.is_empty());
        assert!(!layer.undo());
    }

    #[test]
    fn compose_pen_draws_pixels() {
        let mut base = vec![255u8; 20 * 10 * 4]; // 白底
        let items = [Annotation {
            label: String::new(),
            id: 0,
            tool: Tool::Pen,
            points: vec![[0.0, 5.0], [20.0, 5.0]],
            style: Style {
                color: [255, 0, 0, 255],
                width: 2.0,
            },
        }];
        compose(&mut base, 20, 10, &items);
        // 线中心像素应为红色（抗锯齿下中心点应完全着色）
        let i = (5 * 20 + 10) * 4;
        assert!(
            base[i] > 200 && base[i + 1] < 60 && base[i + 2] < 60,
            "中心像素应为红色: {:?}",
            &base[i..i + 4]
        );
    }

    #[test]
    fn compose_highlighter_blends_with_alpha() {
        let mut base = vec![255u8; 20 * 10 * 4];
        let items = [Annotation {
            label: String::new(),
            id: 0,
            tool: Tool::Highlighter,
            points: vec![[0.0, 5.0], [20.0, 5.0]],
            style: Style {
                color: [255, 255, 0, 255],
                width: 2.0,
            }, // 实际 a 被改为 96
        }];
        compose(&mut base, 20, 10, &items);
        let i = (5 * 20 + 10) * 4;
        // 半透明黄盖在白底上：R 仍高、B 应下降、alpha 保持 255
        assert_eq!(base[i + 3], 255);
        assert!(
            base[i + 2] < 250,
            "蓝分量应被黄荧光压低: {:?}",
            &base[i..i + 4]
        );
        assert!(base[i] > 200);
    }

    #[test]
    fn compose_ignores_size_mismatch() {
        let mut base = vec![0u8; 4];
        compose(&mut base, 999, 999, &[]);
        // 不 panic 即可
    }
}
