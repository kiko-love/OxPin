use super::*;
use oxpin_annotate::normalize_rect;

pub struct Painted {
    paths: Vec<gpui_kit::Path>,
    color: Rgba,
}

impl Painted {
    pub fn paint(&self, window: &mut Window) {
        for path in &self.paths {
            window.paint_path(path.clone(), self.color);
        }
    }
}

pub fn build(item: &Annotation, rect: SelRect, scale: f32) -> Painted {
    let mut paths = Vec::with_capacity(2);
    let style = if item.tool == Tool::Highlighter {
        item.style.highlighter()
    } else {
        item.style
    };
    let to_window = |local: [f32; 2]| {
        point(
            px(rect.x0 + local[0] / scale),
            px(rect.y0 + local[1] / scale),
        )
    };
    let [r, g, b, a] = style.color;
    let color = rgba(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32));
    let width = px(style.width.max(1.) / scale);

    let build_path = |points: &[[f32; 2]]| -> Option<gpui_kit::Path> {
        if points.len() < 2 {
            return None;
        }
        let mut pb = gpui_kit::PathBuilder::stroke(width);
        pb.move_to(to_window(points[0]));
        for p in &points[1..] {
            pb.line_to(to_window(*p));
        }
        pb.build().ok()
    };

    match item.tool {
        Tool::Select | Tool::Eraser | Tool::Text | Tool::Number => {}
        Tool::Rectangle
        | Tool::Mosaic
        | Tool::Redact
        | Tool::Blur
        | Tool::Zoom
        | Tool::Spotlight => {
            if let (Some(&p0), Some(&p1)) = (item.points.first(), item.points.get(1)) {
                let (min, max) = normalize_rect(p0, p1);
                let outline = [
                    [min[0], min[1]],
                    [max[0], min[1]],
                    [max[0], max[1]],
                    [min[0], max[1]],
                    [min[0], min[1]],
                ];
                if let Some(path) = build_path(&outline) {
                    paths.push(path);
                }
            }
        }
        Tool::Ellipse => {
            if let (Some(&p0), Some(&p1)) = (item.points.first(), item.points.get(1)) {
                let (min, max) = normalize_rect(p0, p1);
                let mut outline = oxpin_annotate::ellipse_polygon(min, max, 64);
                if let Some(&first) = outline.first() {
                    outline.push(first);
                }
                if let Some(path) = build_path(&outline) {
                    paths.push(path);
                }
            }
        }
        Tool::Arrow => {
            if let (Some(&tail), Some(&tip)) = (item.points.first(), item.points.last()) {
                let (left, right) =
                    oxpin_annotate::arrow_barbs(tip, tail, style.width * 5.0 + 10.0);
                for points in [&[tail, tip][..], &[left, tip, right][..]] {
                    if let Some(path) = build_path(points) {
                        paths.push(path);
                    }
                }
            }
        }
        Tool::Pen | Tool::Highlighter | Tool::Line | Tool::Dash | Tool::Ruler => {
            if item.points.len() >= 2
                && let Some(path) = build_path(&item.points)
            {
                paths.push(path);
            }
        }
    }

    Painted { paths, color }
}
