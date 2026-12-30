//! 冻结图、选区、画布和悬浮工具栏共享一个无边框窗口。
mod canvas;
mod ocr;
mod selection;
mod toolbar;

use crate::{CaptureTiming, Finish, theme};
use gpui_kit::*;
use oxpin_annotate::{Annotation, Style, Tool};
use oxpin_capture::{BgraFrame, CaptureFrame};
use selection::SelRect;
pub use selection::SnapRect;
use std::{sync::Arc, time::Instant};
use toolbar::Tools;

/// 标注完成后的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinishAction {
    Save,
    Copy,
}

/// 覆盖层 → 宿主 的完成事件；坐标为帧内物理像素。
#[derive(Debug, Clone)]
pub struct FinishSelection {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub action: FinishAction,
    pub annotations: Vec<Annotation>,
    image: Arc<RenderImage>,
    size: (u32, u32),
}

impl FinishSelection {
    pub fn crop(&self) -> Option<CaptureFrame> {
        CaptureFrame::crop_bgra(
            self.image.as_bytes(0)?,
            self.size,
            self.x,
            self.y,
            self.w,
            self.h,
        )
    }
}

struct Stroke {
    item: Annotation,
    painted: canvas::Painted,
}

pub(super) struct OverlayWindow {
    image: Arc<RenderImage>,
    size: (u32, u32),
    snap_tx: async_channel::Sender<(Instant, [i32; 2])>,
    pub(super) session: Instant,
    picker: selection::Picker,
    pending_click: Option<(Instant, f32)>,
    origin: Option<(f32, f32)>,
    selection: Option<SelRect>,
    tools: Option<Entity<Tools>>,
    strokes: Vec<Stroke>,
    active: Option<Annotation>,
    ocr: Option<ocr::Panel>,
    pub(super) quick_text: bool,
    focus: FocusHandle,
    _keys: Subscription,
    finish_tx: Finish,
    first: Option<CaptureTiming>,
    metrics: Option<Vec<u128>>,
    previous_frame: Option<Instant>,
}

impl OverlayWindow {
    pub fn new(
        frame: BgraFrame,
        finish_tx: Finish,
        snap_tx: async_channel::Sender<(Instant, [i32; 2])>,
        timing: CaptureTiming,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let size = (frame.width, frame.height);
        let pixels = image::RgbaImage::from_raw(frame.width, frame.height, frame.pixels)
            .expect("捕获后端必须提供完整的 BGRA8 缓冲");
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
        // 工具栏的按钮和设置窗口都可能持有焦点。仅在截图期间路由本应用的命令键。
        let owner = cx.weak_entity();
        let handle = window.window_handle();
        let keys = cx.intercept_keystrokes(move |event, w, cx| {
            let Some(view) = owner.upgrade() else {
                return;
            };
            let dispatch = |w: &mut Window, cx: &mut App| {
                view.update(cx, |ov, cx| ov.on_key(&event.keystroke, w, cx));
            };
            if w.window_handle().window_id() == handle.window_id() {
                dispatch(w, cx);
            } else {
                let _ = handle.update(cx, |_, w, cx| dispatch(w, cx));
            }
        });
        let mut view = Self {
            _keys: keys,
            image,
            size,
            snap_tx,
            session: timing.start,
            picker: selection::Picker::default(),
            pending_click: None,
            origin: None,
            selection: None,
            tools: None,
            strokes: vec![],
            active: None,
            ocr: None,
            quick_text: false,
            focus,
            finish_tx,
            first: std::env::var_os("OXPIN_METRICS").map(|_| timing),
            previous_frame: None,
            metrics: std::env::var_os("OXPIN_METRICS").map(|_| Vec::with_capacity(512)),
        };
        let scale = window.scale_factor();
        let pos = timing
            .cursor
            .map(|[x, y]| point(px(x as f32 / scale), px(y as f32 / scale)))
            .unwrap_or_else(|| window.mouse_position());
        view.request_snap(pos, scale);
        view
    }

    pub(super) fn retry_snap(&self, session: Instant) {
        if self.session == session
            && self.origin.is_none()
            && self.selection.is_none()
            && let Some(at) = self.picker.requested
        {
            let _ = self.snap_tx.try_send((session, at));
        }
    }

    fn request_snap(&mut self, pos: Point<Pixels>, scale: f32) {
        let point = [
            (f32::from(pos.x) * scale).round() as i32,
            (f32::from(pos.y) * scale).round() as i32,
        ];
        if self.picker.requested != Some(point) {
            self.pending_click = None;
            self.picker.requested = Some(point);
            // 长度为 1 的通道只保留最后一次指针位置，不阻塞输入线程。
            let _ = self.snap_tx.force_send((self.session, point));
        }
    }

    pub fn set_snap(&mut self, at: [i32; 2], regions: Vec<SnapRect>, cx: &mut Context<Self>) {
        if self.selection.is_some() {
            return;
        }
        let changed = self.picker.update(at, regions);
        if self.origin.is_some() {
            return;
        }
        if self.picker.requested == Some(at)
            && let Some((when, scale)) = self.pending_click.take()
            && when.elapsed() < std::time::Duration::from_millis(200)
            && let Some(hit) = self.picker.current()
        {
            self.select(hit.rect(scale), scale, cx);
            cx.notify();
        } else if changed {
            cx.notify();
        }
    }

    fn on_scroll(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() || self.origin.is_some() || self.selection.is_some() {
            return;
        }
        let steps = match e.delta {
            ScrollDelta::Lines(p) => p.y,
            ScrollDelta::Pixels(p) => f32::from(p.y) / 36.,
        };
        if self.picker.step(steps) {
            cx.notify();
        }
    }

    fn on_key(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() {
            match (key.key.as_str(), key.modifiers.control) {
                ("escape", _) => self.dismiss_text(w, cx),
                ("enter", true) => self.copy_text(w, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self
            .tools
            .as_ref()
            .is_some_and(|t| t.read(cx).editing_style(cx))
        {
            return;
        }
        match (key.key.as_str(), key.modifiers.control) {
            ("escape", _) => w.remove_window(),
            ("enter", _) => self.finish(FinishAction::Save, w),
            ("e", false) if !key.modifiers.alt => self.read_text(false, w, cx),
            ("c", true) if key.modifiers.shift => self.read_text(true, w, cx),
            ("c", true) => self.finish(FinishAction::Copy, w),
            ("z", true) => self.undo(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn on_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() {
            self.dismiss_text(w, cx);
            return;
        }
        self.previous_frame = None;
        w.focus(&self.focus, cx);
        let p = (f32::from(e.position.x), f32::from(e.position.y));
        if let Some(r) = self.selection
            && r.contains(p.0, p.1)
            && let Some(tools) = &self.tools
        {
            if e.click_count == 2 && !self.quick_text {
                self.finish(FinishAction::Copy, w);
                return;
            }
            let (tool, style) = tools.read(cx).brush(cx);
            let point = [
                (p.0 - r.x0) * w.scale_factor(),
                (p.1 - r.y0) * w.scale_factor(),
            ];
            self.active = Some(Annotation {
                id: self.strokes.len() as u64,
                tool,
                style,
                points: vec![point],
            });
        } else {
            // 按下时不立即吸附，松开时再区分单击和自由框选。
            self.pending_click = None;
            self.request_snap(e.position, w.scale_factor());
            self.origin = Some(p);
            self.selection = None;
            self.active = None;
            self.strokes.clear();
        }
        cx.notify();
    }

    fn sample(&mut self, pos: Point<Pixels>, scale: f32, force: bool) -> bool {
        let (Some(r), Some(item)) = (self.selection, &mut self.active) else {
            return false;
        };
        let point = [
            (f32::from(pos.x) - r.x0).clamp(0., r.width()) * scale,
            (f32::from(pos.y) - r.y0).clamp(0., r.height()) * scale,
        ];
        if let Some(last) = item.points.last() {
            let d = (point[0] - last[0]).powi(2) + (point[1] - last[1]).powi(2);
            if d == 0. || (!force && d < 1.) {
                return false;
            }
        }
        match item.tool {
            Tool::Rectangle | Tool::Ellipse | Tool::Arrow if item.points.len() == 2 => {
                item.points[1] = point
            }
            _ => item.points.push(point),
        }
        true
    }

    fn on_move(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.origin.is_some() || self.sample(e.position, w.scale_factor(), false) {
            cx.notify();
        } else if self.selection.is_none() {
            self.request_snap(e.position, w.scale_factor());
        }
    }

    fn on_up(&mut self, e: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        let scale = w.scale_factor();
        if let Some(origin) = self.origin.take() {
            let p = (f32::from(e.position.x), f32::from(e.position.y));
            let r = SelRect::from_two(origin, p);
            if self.tools.is_none() {
                let owner = cx.weak_entity();
                self.tools = Some(cx.new(|cx| Tools::new(owner, w, cx)));
            }
            if r.width() < 4. && r.height() < 4. {
                if let Some(hit) = self.picker.current().map(|s| s.rect(scale))
                    && hit.contains(p.0, p.1)
                {
                    self.select(hit, scale, cx);
                } else {
                    // 快速单击可能早于 UIA 返回。仅允许本次点击位置的短时结果生效。
                    self.pending_click = Some((Instant::now(), scale));
                }
            } else {
                self.select(r, scale, cx);
            }
        } else if let Some(r) = self.selection {
            self.sample(e.position, scale, true);
            if let Some(item) = self.active.take()
                && item.points.len() >= 2
            {
                self.strokes.push(Stroke {
                    painted: canvas::build(&item, r, scale),
                    item,
                });
                self.refresh_undo(cx);
            }
        }
        cx.notify();
    }

    fn select(&mut self, r: SelRect, scale: f32, cx: &mut Context<Self>) {
        let (x, y, width, height) = r.to_physical(scale, self.size.0, self.size.1);
        if width >= 2 && height >= 2 {
            self.selection = Some(
                SnapRect {
                    x,
                    y,
                    w: width as i32,
                    h: height as i32,
                }
                .rect(scale),
            );
            self.picker = selection::Picker::default();
            self.pending_click = None;
            self.refresh_undo(cx);
        }
    }

    fn refresh_undo(&self, cx: &mut Context<Self>) {
        if let Some(t) = &self.tools {
            t.update(cx, |t, cx| {
                t.can_undo = !self.strokes.is_empty();
                cx.notify();
            });
        }
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if self.active.take().is_some() || self.strokes.pop().is_some() {
            self.refresh_undo(cx);
            cx.notify();
        }
    }

    fn finish(&mut self, action: FinishAction, window: &mut Window) {
        if let Some(r) = self.selection.take() {
            let (x, y, w, h) = r.to_physical(window.scale_factor(), self.size.0, self.size.1);
            (self.finish_tx)(FinishSelection {
                x,
                y,
                w,
                h,
                action,
                image: self.image.clone(),
                size: self.size,
                annotations: self.strokes.drain(..).map(|s| s.item).collect(),
            });
            window.remove_window();
        }
    }
}

/// 仅在选区外描边，保留选区和周围的原始颜色。屏幕边缘向内收拢。
fn outline(r: SelRect, scale: f32, width: f32, height: f32) -> Div {
    let line = 2. / scale;
    let x = (r.x0 - line).max(0.);
    let y = (r.y0 - line).max(0.);
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px((r.x1 + line).min(width) - x))
        .h(px((r.y1 + line).min(height) - y))
        .border(px(line))
        .border_color(theme::snap())
}

impl Render for OverlayWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scale = window.scale_factor();
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        if let Some(timing) = self.first.take() {
            let first = timing.start.elapsed().as_micros();
            // 集中在后续帧写出，避免重定向 stderr 干扰首帧计时。
            window.on_next_frame(move |_, _| {
                eprintln!(
                    "[oxpin] capture={}us first-render={first}us next-frame={}us viewport={width}x{height} scale={scale}",
                    timing.capture.as_micros(), timing.start.elapsed().as_micros()
                );
            });
        }
        if (self.origin.is_some() || self.active.is_some())
            && let Some(times) = &mut self.metrics
        {
            let now = Instant::now();
            if let Some(last) = self.previous_frame.replace(now) {
                times.push((now - last).as_micros());
            }
        }
        // 画布与工具栏是兄弟节点，弹层点击不会穿透成重新框选。
        let mut surface = div()
            .absolute()
            .inset_0()
            .cursor_crosshair()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_down))
            .child(
                img(self.image.clone())
                    .object_fit(ObjectFit::Fill)
                    .size_full(),
            );
        let current = self.selection.or_else(|| {
            self.origin.map(|origin| {
                let p = window.mouse_position();
                SelRect::from_two(origin, (f32::from(p.x), f32::from(p.y))).clipped(width, height)
            })
        });
        if current.is_none()
            && let Some(s) = self.picker.current()
        {
            let r = s.rect(scale).clipped(width, height);
            surface = surface.child(outline(r, scale, width, height));
            if self.picker.multiple() {
                let y = if r.y0 > 32. {
                    r.y0 - 30.
                } else if r.y1 + 32. < height {
                    r.y1 + 5.
                } else {
                    r.y0 + 5.
                };
                surface = surface.child(
                    div()
                        .absolute()
                        .left(px((r.x1 - 174.).clamp(4., (width - 178.).max(4.))))
                        .w(px(174.))
                        .text_center()
                        .top(px(y))
                        .rounded_md()
                        .px_2()
                        .py_1()
                        .bg(rgba(0x19212cdb))
                        .text_color(white())
                        .text_size(px(12.))
                        .child(format!(
                            "{} × {}   ·   滚轮切换范围",
                            (r.width() * scale).round() as u32,
                            (r.height() * scale).round() as u32
                        )),
                );
            }
        }
        if let Some(r) = current {
            let (_, _, pw, ph) = r.to_physical(scale, self.size.0, self.size.1);
            surface = surface.child(outline(r, scale, width, height)).child(
                div()
                    .absolute()
                    .left(px((r.x1 - 98.).clamp(4., (width - 102.).max(4.))))
                    .w(px(98.))
                    .text_center()
                    .top(px((r.y0 - 32.).max(4.)))
                    .rounded_md()
                    .px_2()
                    .py_1()
                    .bg(rgba(0x14151aee))
                    .text_color(white())
                    .text_size(px(13.))
                    .child(format!("{pw} × {ph}")),
            );
            if self.selection.is_some() {
                let view = cx.entity();
                surface = surface.child(
                    gpui_kit::canvas(
                        |_, _, _| (),
                        move |_, _, w, cx| {
                            let ov = view.read(cx);
                            w.with_content_mask(Some(ContentMask { bounds: r.bounds() }), |w| {
                                for stroke in &ov.strokes {
                                    stroke.painted.paint(w);
                                }
                                if let Some(item) = &ov.active
                                    && item.points.len() >= 2
                                {
                                    canvas::build(item, r, scale).paint(w);
                                }
                            });
                        },
                    )
                    .absolute()
                    .inset_0(),
                );
            }
        }
        let mut root = div()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_move(cx.listener(Self::on_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_up))
            .child(surface);
        if self.quick_text && self.selection.is_some() {
            self.read_text(true, window, cx);
        }
        if self.quick_text && self.origin.is_none() {
            root = root.child(
                div()
                    .absolute()
                    .top(px(14.))
                    .left(px((width - 218.) / 2.))
                    .w(px(218.))
                    .rounded_md()
                    .py_1()
                    .text_sm()
                    .text_center()
                    .bg(rgba(0x19212ce6))
                    .text_color(white())
                    .child("框选后识别并复制文字"),
            );
        }
        if let (Some(r), Some(panel)) = (self.selection, &self.ocr) {
            root = root.child(self.text_panel(panel, r, width, height, cx));
        } else if let (Some(r), Some(tools)) = (self.selection, &self.tools) {
            let (x, y) = toolbar::position(r, width, height);
            root = root.child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(toolbar::WIDTH))
                    .h(px(toolbar::HEIGHT))
                    .child(tools.clone().cached(StyleRefinement::default().size_full())),
            );
        }
        root
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        if let Some(gaps) = &mut self.metrics
            && !gaps.is_empty()
        {
            gaps.sort_unstable();
            eprintln!(
                "[oxpin] drag-intervals={} median={}us p95={}us",
                gaps.len(),
                gaps[gaps.len() / 2],
                gaps[gaps.len() * 95 / 100]
            );
        }
    }
}

pub fn overlay_window_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui_kit::TitlebarOptions {
            title: Some("OxPin Overlay".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus: false,
        show: false,
        kind: gpui_kit::WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        window_background: gpui_kit::WindowBackgroundAppearance::Opaque,
        ..Default::default()
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod benchmark;

#[cfg(all(test, feature = "offscreen"))]
mod offscreen;
