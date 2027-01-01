//! 冻结图、选区、画布和悬浮工具栏共享一个无边框窗口。
mod canvas;
mod editor;
mod geometry;
mod widgets;
pub(crate) use editor::render_image;
mod ocr;
#[cfg(target_os = "macos")]
mod screens;
mod selection;
mod toolbar;
#[cfg(any(unix, test))]
mod visual;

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
    Pin,
    Preview,
    Inspect(crate::Page),
    Translate([i32; 2]),
    Long(oxpin_capture::Screen, bool),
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
    pub(crate) fn whole(image: Arc<RenderImage>, size: (u32, u32), action: FinishAction) -> Self {
        Self {
            x: 0,
            y: 0,
            w: size.0,
            h: size.1,
            image,
            size,
            action,
            annotations: Vec::new(),
        }
    }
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
    edit: editor::Edit,
    pending_click: Option<(Instant, f32)>,
    origin: Option<(f32, f32)>,
    selection: Option<SelRect>,
    tools: Option<Entity<Tools>>,
    strokes: Vec<Stroke>,
    active: Option<Annotation>,
    ocr: Option<ocr::Panel>,
    barcode: bool,
    pub(super) quick_text: bool,
    pub(super) magnifier: bool,
    #[cfg(target_os = "macos")]
    owner_window: AnyWindowHandle,
    focus: FocusHandle,
    _keys: Subscription,
    finish_tx: Finish,
    first: Option<CaptureTiming>,
    metrics: Option<Vec<u128>>,
    previous_frame: Option<Instant>,
}

impl OverlayWindow {
    /// Wayland may grant a combined portal image or a buffer at a fractional
    /// output scale. Fit it without stretching and always export original pixels.
    pub(super) fn frame_scale(&self, w: &Window) -> f32 {
        // A spanning NSWindow can adopt the peer's backing scale. Input,
        // annotations and exported pixels must stay on the invocation grid.
        #[cfg(target_os = "macos")]
        {
            let density = oxpin_capture::capture_density();
            if density > 0. {
                return density;
            }
        }
        if oxpin_capture::is_wayland() {
            let v = w.viewport_size();
            let (width, height) = (f32::from(v.width), f32::from(v.height));
            if width > 0. && height > 0. {
                return (self.size.0 as f32 / width).max(self.size.1 as f32 / height);
            }
        }
        w.scale_factor()
    }

    pub fn new(
        frame: BgraFrame,
        finish_tx: Finish,
        snap_tx: async_channel::Sender<(Instant, [i32; 2])>,
        timing: CaptureTiming,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(target_os = "macos")]
        screens::attach(window, cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let size = (frame.width, frame.height);
        let image = render_image(frame);
        // 工具栏也可能持有焦点。仅路由当前截图窗口的按键。
        let owner = cx.weak_entity();
        let handle = window.window_handle();
        let keys = cx.intercept_keystrokes(move |event, w, cx| {
            let Some(view) = owner.upgrade() else {
                return;
            };
            if w.window_handle().window_id() == handle.window_id() {
                view.update(cx, |ov, cx| ov.on_key(&event.keystroke, w, cx));
            }
        });
        let mut view = Self {
            #[cfg(target_os = "macos")]
            owner_window: handle,
            _keys: keys,
            image,
            size,
            snap_tx,
            session: timing.start,
            picker: selection::Picker::default(),
            edit: editor::Edit {
                desktop: timing.desktop,
                cursor: timing.cursor.map(|p| timing.desktop.local(p)),
                ..Default::default()
            },
            pending_click: None,
            origin: None,
            selection: None,
            tools: None,
            strokes: vec![],
            active: None,
            ocr: None,
            barcode: false,
            quick_text: false,
            magnifier: true,
            focus,
            finish_tx,
            first: Some(timing),
            previous_frame: None,
            metrics: std::env::var_os("OXPIN_METRICS").map(|_| Vec::with_capacity(512)),
        };
        let scale = view.frame_scale(window);
        let pos = timing
            .cursor
            .map(|p| timing.desktop.local(p))
            .map(|[x, y]| point(px(x as f32 / scale), px(y as f32 / scale)))
            .unwrap_or_else(|| window.mouse_position());
        view.request_snap(pos, scale);
        if let Some(at) = view.picker.requested
            && let Some(raw) = view.image.as_bytes(0)
            && let Some(hit) = SnapRect::solid_control(at, raw, size)
        {
            view.picker.update(at, vec![hit]);
        }
        view
    }

    pub(super) fn start_pin_editor(&mut self, r: SnapRect, w: &mut Window, cx: &mut Context<Self>) {
        self.edit.pin_editor = true;
        self.install_tools(w, cx);
        self.select(r.rect(self.frame_scale(w)), self.frame_scale(w), cx)
    }
    pub(super) fn connect(
        &mut self,
        events: async_channel::Sender<crate::UiEvent>,
        displays: Vec<oxpin_capture::Screen>,
    ) {
        self.edit.events = Some(events);
        self.edit.displays = displays;
    }
    pub(super) fn refresh_frame(&self) {
        if let Some(tx) = &self.edit.events {
            let _ = tx.try_send(crate::UiEvent::Refresh);
        }
    }
    pub(super) fn replace(
        &mut self,
        frame: BgraFrame,
        timing: CaptureTiming,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scale = self.frame_scale(w);
        let rect = self
            .selected_rect(scale)
            .map(|r| r.desktop(self.edit.desktop));
        self.size = (frame.width, frame.height);
        let old = std::mem::replace(&mut self.image, render_image(frame));
        let _ = w.drop_image(old);
        self.session = timing.start;
        self.edit.desktop = timing.desktop;
        self.picker = Default::default();
        self.pending_click = None;
        self.edit.cursor = timing.cursor.map(|p| timing.desktop.local(p));
        self.edit.release = None;
        if let Some(r) = rect {
            self.selection = Some(r.from_desktop(timing.desktop).fit(self.size).rect(scale));
            self.rebuild(scale);
            self.changed(scale, cx)
        } else {
            self.request_snap(w.mouse_position(), scale);
        }
        cx.notify()
    }
    pub(super) fn retry_snap(&self, session: Instant) {
        if self.session == session
            && self.selection.is_none()
            && let Some(at) = self.picker.requested
        {
            let _ = self
                .snap_tx
                .force_send((session, self.edit.desktop.global(at)));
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
            let _ = self
                .snap_tx
                .force_send((self.session, self.edit.desktop.global(point)));
        }
    }

    pub fn set_snap(&mut self, at: [i32; 2], regions: Vec<SnapRect>, cx: &mut Context<Self>) {
        if self.selection.is_some() {
            return;
        }
        let bounds = self.edit.desktop;
        let at = bounds.local(at);
        let mut regions: Vec<SnapRect> = regions
            .into_iter()
            .map(|r| r.from_desktop(bounds))
            .collect();
        #[cfg(unix)]
        if self.picker.requested == Some(at)
            && let Some(pixels) = self.image.as_bytes(0)
            && let Some(hit) = visual::control(at, pixels, self.size)
        {
            let fallback = regions.len() < 2;
            match regions.first_mut() {
                // AX may include a focus ring inset even on a borderless NSButton.
                Some(r)
                    if r.x.abs_diff(hit.x) <= 2
                        && r.y.abs_diff(hit.y) <= 2
                        && (r.x + r.w).abs_diff(hit.x + hit.w) <= 2
                        && (r.y + r.h).abs_diff(hit.y + hit.h) <= 2 =>
                {
                    *r = hit
                }
                Some(r) if fallback && r.w > hit.w && r.h > hit.h => regions.insert(0, hit),
                None => regions.push(hit),
                _ => {}
            }
        }
        if regions.len() > 1
            && let Some(pixels) = self.image.as_bytes(0)
        {
            regions[0] = regions[0].align_flat_edges(at, pixels, self.size);
        }
        if self.picker.requested == Some(at)
            && let Some(hit) = self.picker.current()
            && hit.contains(at)
            && !self.picker.multiple()
            && !self.picker.window_only
            && regions.first().is_none_or(|parent| {
                parent.w > hit.w * 2 && parent.h > hit.h * 2 && parent.contains(at)
            })
        {
            regions.insert(0, hit);
        }
        let changed = self.picker.update(at, regions);
        if self.origin.is_some() {
            return;
        }
        if self.picker.requested == Some(at)
            && let Some(hit) = self.picker.current()
            && let Some((when, scale)) = self.pending_click.take()
            && when.elapsed() < std::time::Duration::from_millis(1100)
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

    fn translate(&mut self, w: &mut Window) {
        if let Some(r) = self.selection {
            let (x, y, _, _) = r.to_physical(self.frame_scale(w), self.size.0, self.size.1);
            let at = self.edit.desktop.global([x, y]);
            self.finish(FinishAction::Translate(at), w);
        }
    }
    fn retire(&self, w: &mut Window) {
        if let Some(id) = crate::native_id(w) {
            oxpin_system::floating::retire(id);
        }
        w.remove_window()
    }

    fn on_key(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() {
            match (key.key.as_str(), crate::shortcut(&key.modifiers)) {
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
        if self.edit.draft.is_some() {
            match key.key.as_str() {
                "escape" => self.context_back(w, cx),
                "enter" if crate::shortcut(&key.modifiers) => self.commit_text(w, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.edit.precise {
            self.size_key(key, w, cx);
            cx.stop_propagation();
            return;
        }
        let s = self.frame_scale(w);
        if (self.edit.drag.is_some() || self.active.is_some() || self.origin.is_some())
            && key.key != "escape"
        {
            return;
        }
        match (key.key.as_str(), crate::shortcut(&key.modifiers)) {
            ("escape", _) if self.edit.picking => self.context_back(w, cx),
            ("escape", _) => self.retire(w),
            ("enter", _) | ("s", true) => self.finish(FinishAction::Save, w),
            ("g", false) => self.finish(FinishAction::Inspect(crate::Page::Table), w),
            ("l", false) => self.finish(FinishAction::Inspect(crate::Page::Text), w),
            ("d", false) => self.finish(FinishAction::Inspect(crate::Page::Privacy), w),
            ("f", false) => self.translate(w),
            ("y", false) => self.finish(FinishAction::Inspect(crate::Page::Chat), w),
            ("q", false) => self.read_code(w, cx),
            ("j", false) => self.long(key.modifiers.shift, w, cx),
            ("o", false) => self.finish(FinishAction::Preview, w),
            ("e", false) if !key.modifiers.alt => self.read_text(false, w, cx),
            ("c", true) if key.modifiers.shift => self.read_text(true, w, cx),
            ("c", true) => self.finish(FinishAction::Copy, w),
            ("f3", _) | ("p", false) => self.pin(w, cx),
            ("c", false) => self.copy_color(w, cx),
            ("i", false) => {
                self.edit.picking = !self.edit.picking;
                cx.notify()
            }
            ("tab", _) => {
                self.picker.window_only = !self.picker.window_only;
                cx.notify()
            }
            ("r", false) if !self.edit.pin_editor => self.recall(w, cx),
            ("f5", _) if !self.edit.pin_editor => self.refresh_frame(),
            ("space", _) => {
                self.edit.space = true;
                cx.notify()
            }
            ("up" | "down" | "left" | "right", _) => self.nudge(key, s, cx),
            ("delete" | "backspace" | "[" | "]", _) | ("d", true) => {
                self.object_key(&key.key, s, cx)
            }
            ("z", true) => self.history(key.modifiers.shift, s, cx),
            ("y", true) => self.history(true, s, cx),
            ("v" | "t" | "m" | "a" | "n" | "b", false) => {
                if let Some(entity) = &self.tools {
                    self.edit.selected = None;
                    self.edit.picking = false;
                    cx.notify();
                    entity.update(cx, |t, cx| {
                        t.selected = false;
                        t.show_main_tools();
                        t.tool = match key.key.as_str() {
                            "t" => Tool::Text,
                            "m" => Tool::Mosaic,
                            "a" => Tool::Arrow,
                            "n" => Tool::Number,
                            "b" => Tool::Pen,
                            _ => Tool::Select,
                        };
                        cx.notify()
                    })
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
    pub(super) fn pin(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.edit.draft.is_some()
            || self.ocr.is_some()
            || self.edit.drag.is_some()
            || self.active.is_some()
        {
            return;
        }
        if self.selection.is_none()
            && let Some(hit) = self.picker.current()
        {
            self.install_tools(w, cx);
            self.select(hit.rect(self.frame_scale(w)), self.frame_scale(w), cx);
        }
        self.finish(FinishAction::Pin, w);
    }
    fn on_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.down(e, w, cx)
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
            tool if !matches!(tool, Tool::Highlighter | Tool::Pen) && item.points.len() == 2 => {
                item.points[1] = point
            }
            _ => item.points.push(point),
        }
        true
    }

    fn on_move(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() || self.edit.draft.is_some() {
            return;
        }
        let s = self.frame_scale(w);
        self.update_cursor(editor::physical(e.position, s), s, cx);
        if self.drag_to(e.position, s, cx) {
            return;
        }
        if self.edit.picking || self.selection.is_none() {
            cx.notify()
        }
        if self.origin.is_some() || self.sample(e.position, self.frame_scale(w), false) {
            cx.notify();
        } else if self.selection.is_none() {
            self.request_snap(e.position, self.frame_scale(w));
        }
    }

    fn on_up(&mut self, e: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        let scale = self.frame_scale(w);
        if self.origin.is_some() || matches!(self.edit.drag, Some(geometry::Drag::Frame { .. })) {
            self.edit.release = Some(editor::physical(e.position, scale));
        }
        if self.finish_drag(e.position, scale, cx) {
            return;
        }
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
                self.select(SelRect::from_drag(origin, p, scale), scale, cx);
            }
        } else if self.active.is_some() {
            self.sample(e.position, scale, true);
            self.end_stroke(scale, cx);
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
                t.can_undo = !self.edit.undo.is_empty();
                t.can_redo = !self.edit.redo.is_empty();
                t.selected = self.edit.selected.is_some();
                cx.notify();
            });
        }
    }

    fn long(&mut self, horizontal: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = self.selection else { return };
        let (x, y, width, height) = r.to_physical(self.frame_scale(w), self.size.0, self.size.1);
        if self.edit.pin_editor
            || !self.strokes.is_empty()
            || width.min(height) < 32
            || u64::from(width) * u64::from(height) > 12_000_000
        {
            self.barcode = false;
            self.ocr = Some(ocr::Panel::Error(
                "请在标注前选取屏幕区域。边长至少 32 像素，面积不超过 1200 万像素。".into(),
            ));
            cx.notify();
            return;
        }
        let [x, y] = self.edit.desktop.global([x, y]);
        self.finish(
            FinishAction::Long(
                oxpin_capture::Screen {
                    x,
                    y,
                    w: width as i32,
                    h: height as i32,
                },
                horizontal,
            ),
            w,
        )
    }

    fn finish(&mut self, action: FinishAction, window: &mut Window) {
        self.remember(self.frame_scale(window));
        if let Some(r) = self.selection.take() {
            let (x, y, w, h) = r.to_physical(self.frame_scale(window), self.size.0, self.size.1);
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
        let scale = self.frame_scale(window);
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        #[cfg(target_os = "macos")]
        let (width, height) = if self.edit.displays.len() > 1 {
            (self.size.0 as f32 / scale, self.size.1 as f32 / scale)
        } else {
            (width, height)
        };
        #[cfg(windows)]
        if self.first.is_some() && self.quick_text {
            // WinML and the initial swapchain contend on cold Windows VMs.
            window.on_next_frame(|_, cx| {
                cx.background_executor()
                    .spawn(async { oxpin_ocr::preload() })
                    .detach()
            });
        }
        if let Some(timing) = self.first.take()
            && self.metrics.is_some()
        {
            let first = timing.start.elapsed().as_micros();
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
            .cursor(self.canvas_cursor(scale))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_down))
            // Keep the overlay alive through the release. Closing on press
            // delivers WM_RBUTTONUP to the underlying browser or shell.
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, _, w, cx| this.context_back(w, cx)),
            )
            .child(
                img(self.image.clone())
                    .object_fit(ObjectFit::Fill)
                    .w(px(self.size.0 as f32 / scale))
                    .h(px(self.size.1 as f32 / scale)),
            );
        let current = self.selection.or_else(|| {
            self.origin.map(|origin| {
                let p = window.mouse_position();
                #[cfg(target_os = "macos")]
                let p = self
                    .edit
                    .cursor
                    .map(|[x, y]| point(px(x as f32 / scale), px(y as f32 / scale)))
                    .unwrap_or(p);
                SelRect::from_drag(origin, (f32::from(p.x), f32::from(p.y)), scale)
                    .clipped(width, height)
            })
        });
        if current.is_none()
            && let Some(s) = self.picker.current()
        {
            let r = s.rect(scale).clipped(width, height);
            surface = surface.child(outline(r, scale, width, height));
            if self.picker.multiple() {
                let (level, count) = self.picker.position();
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
                            "{} × {}   ·   滚轮 {level}/{count}",
                            (r.width() * scale).round() as u32,
                            (r.height() * scale).round() as u32
                        )),
                );
            }
        }
        if let Some(r) = current {
            let (_, _, pw, ph) = r.to_physical(scale, self.size.0, self.size.1);
            surface = surface.child(outline(r, scale, width, height));
            if self.selection.is_none() {
                surface = surface.child(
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
            }
            if self.selection.is_some() {
                if let Some(image) = &self.edit.bitmap {
                    surface = surface.child(
                        div()
                            .absolute()
                            .left(px(r.x0))
                            .top(px(r.y0))
                            .w(px(r.width()))
                            .h(px(r.height()))
                            .child(img(image.clone()).object_fit(ObjectFit::Fill).size_full()),
                    );
                }
                surface = self.label_preview(surface, r, scale);
                let view = cx.entity();
                surface = surface.child(
                    gpui_kit::canvas(
                        |_, _, _| (),
                        move |_, _, w, cx| {
                            let ov = view.read(cx);
                            w.with_content_mask(Some(ContentMask { bounds: r.bounds() }), |w| {
                                if ov.edit.bitmap.is_none() {
                                    for stroke in &ov.strokes {
                                        stroke.painted.paint(w);
                                    }
                                }
                                // Keep redactions opaque even while a new raster is pending.
                                for item in ov
                                    .strokes
                                    .iter()
                                    .map(|a| &a.item)
                                    .chain(ov.active.iter())
                                    .filter(|a| a.tool == Tool::Redact && a.points.len() >= 2)
                                {
                                    let (min, max) = item.bounds();
                                    let area = Bounds::new(
                                        point(
                                            px(r.x0 + min[0].floor() / scale),
                                            px(r.y0 + min[1].floor() / scale),
                                        ),
                                        size(
                                            px((max[0].ceil() - min[0].floor()) / scale),
                                            px((max[1].ceil() - min[1].floor()) / scale),
                                        ),
                                    );
                                    w.paint_quad(fill(area, rgb(0x161b23)));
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
            .on_key_up(cx.listener(|ov, k: &KeyUpEvent, _, cx| {
                if k.keystroke.key == "space" {
                    ov.edit.space = false;
                    cx.notify()
                }
            }))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_move(cx.listener(Self::on_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_up))
            .child(surface);
        root = self.widgets(root, window, cx);
        if self.quick_text && self.selection.is_some() {
            // Any display can paint first. Bind the asynchronous operation
            // and its eventual close to the editor, never to just one tile.
            #[cfg(target_os = "macos")]
            {
                self.quick_text = false;
                let owner = self.owner_window;
                let view = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = owner.update(cx, |_, w, cx| {
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |ov, cx| ov.read_text(true, w, cx));
                        }
                    });
                });
            }
            #[cfg(not(target_os = "macos"))]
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
            root = root.child(self.text_panel(panel, r, self.selection_viewport(r, scale), cx));
        } else if self.edit.draft.is_none()
            && self.active.is_none()
            && self.edit.drag.is_none()
            && let (Some(r), Some(tools)) = (self.selection, &self.tools)
        {
            let (x, y, tw, th) = toolbar::position(
                r,
                self.selection_viewport(r, scale),
                self.edit.release.map(|p| p.map(|v| v as f32 / scale)),
            );
            root = root.child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(tw))
                    .h(px(th))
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
