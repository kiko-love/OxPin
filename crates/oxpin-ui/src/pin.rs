//! Floating references own only the cropped image, never the desktop frame.
use crate::{Finish, FinishAction, FinishSelection, UiEvent, native_id};
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{
    ActiveTheme, Icon, Selectable, Sizable,
    button::{Button, ButtonVariants},
    h_flex,
};
use gpui_kit::*;
use oxpin_capture::{BgraFrame, CaptureFrame, Screen};
use oxpin_system::floating;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub enum PinCommand {
    Toggle,
    Arrange,
    Unlock,
    Solo(isize),
    Closed(isize),
    Restore,
    Move(isize, [i32; 2]),
}

#[derive(Default)]
pub(crate) struct Manager {
    views: Vec<WeakEntity<Pin>>,
    hidden: bool,
    suspended: bool,
    solo: Option<isize>,
}
struct Pin {
    layers: Option<(Arc<RenderImage>, Vec<oxpin_annotate::Annotation>)>,
    selected: bool,
    layout: Option<([i32; 4], f32, bool)>,
    crop: Option<([f32; 2], [f32; 2])>,
    id: isize,
    frame: Arc<RenderImage>,
    size: (u32, u32),
    focus: FocusHandle,
    tx: async_channel::Sender<UiEvent>,
    finish: Finish,
    zoom: f32,
    opacity: u8,
    locked: bool,
    pass: bool,
    small: bool,
    hover: bool,
    group: u8,
    drag: Option<([i32; 2], [i32; 4])>,
    message: Option<String>,
    ocr: Option<Task<()>>,
}
fn fit((w, h): (u32, u32), scale: f32) -> [i32; 2] {
    [
        (w as f32 * scale).round().max(1.) as i32,
        (h as f32 * scale).round().max(1.) as i32,
    ]
}
fn drag_rect([x, y, w, h]: [i32; 4], from: [i32; 2], to: [i32; 2]) -> [i32; 4] {
    [x + to[0] - from[0], y + to[1] - from[1], w, h]
}
fn initial_zoom((w, h): (u32, u32), bounds: Screen) -> f32 {
    (bounds.w as f32 * 0.75 / w as f32)
        .min(bounds.h as f32 * 0.75 / h as f32)
        .min(1.)
}
pub(super) fn screen() -> Screen {
    let p = oxpin_system::RegionDetector::cursor_position().unwrap_or([0, 0]);
    Screen::monitors()
        .into_iter()
        .find(|m| m.contains(p))
        .unwrap_or_else(Screen::bounds)
}
impl Manager {
    pub async fn open(
        &mut self,
        frame: CaptureFrame,
        layers: Option<(CaptureFrame, Vec<oxpin_annotate::Annotation>)>,
        at: Option<[i32; 2]>,
        tx: async_channel::Sender<UiEvent>,
        finish: Finish,
        cx: &mut AsyncApp,
    ) {
        let size = (frame.width, frame.height);
        let area = screen();
        let zoom = if at.is_some() {
            1.
        } else {
            initial_zoom(size, area)
        };
        let [width, height] = fit(size, zoom);
        let shift = (self.views.len() % 6) as i32 * 20;
        let pos = [
            area.x + ((area.w - width) / 2 + shift).min(area.w - width),
            area.y + ((area.h - height) / 2 + shift).min(area.h - height),
            width,
            height,
        ];
        let pos = at.map(|[x, y]| [x, y, width, height]).unwrap_or(pos);
        let (img, layers) = cx
            .background_executor()
            .spawn(async move {
                (
                    crate::image_from_rgba(frame),
                    layers.map(|(base, items)| (crate::image_from_rgba(base), items)),
                )
            })
            .await;
        let request = cx.update(|cx| {
            let mut opt = crate::overlay::overlay_window_options(Bounds::new(
                point(px(0.), px(0.)),
                gpui_kit::size(px(width as f32), px(height as f32)),
            ));
            if let Some(title) = &mut opt.titlebar {
                title.title = Some("OxPin · 贴图".into());
            }
            opt.is_movable = true;
            if oxpin_capture::is_wayland() {
                opt.show = true;
                opt.focus = true;
                opt.kind = gpui_kit::WindowKind::Floating;
            }
            let tx = tx.clone();
            gpui_kit::open_window(opt, cx, move |w, cx| {
                cx.new(|cx| {
                    let mut pin = Pin::new(img, size, tx, finish, zoom, w, cx);
                    pin.layers = layers;
                    pin
                })
            })
        });
        match request.await {
            Ok((handle, view)) => {
                self.views.retain(|p| p.upgrade().is_some());
                if (self.hidden || self.solo.take().is_some()) && !self.suspended {
                    self.each(cx, |pin| floating::show(pin.id, true));
                }
                self.hidden = false;
                self.solo = None;
                self.views.push(view.downgrade());
                let _ = handle.update(cx, |_, w, cx| {
                    let id = view.read(cx).id;
                    floating::appearance(id, 255, false);
                    floating::place(id, pos, true);
                    if self.suspended {
                        floating::show(id, false)
                    }
                    w.refresh();
                });
            }
            Err(err) => {
                let _ = tx.try_send(UiEvent::Error(format!("贴图失败 · {err}")));
            }
        }
    }
    fn each(&mut self, cx: &mut AsyncApp, mut f: impl FnMut(&mut Pin)) {
        self.views.retain(|v| v.upgrade().is_some());
        for v in &self.views {
            let _ = v.update(cx, |pin, cx| {
                f(pin);
                cx.notify()
            });
        }
    }
    pub fn suspend(&mut self, on: bool, cx: &mut AsyncApp) {
        if self.suspended == on {
            return;
        }
        self.suspended = on;
        let visible = !on && !self.hidden;
        self.visibility(cx, visible);
    }
    fn visibility(&mut self, cx: &mut AsyncApp, visible: bool) {
        let solo = self.solo;
        self.each(cx, |p| {
            floating::show(p.id, visible && solo.is_none_or(|id| id == p.id))
        });
    }
    pub fn command(&mut self, cmd: PinCommand, cx: &mut AsyncApp) {
        match cmd {
            PinCommand::Closed(id) => {
                if self.solo == Some(id) {
                    self.solo = None;
                    self.visibility(cx, !self.hidden && !self.suspended);
                }
            }
            PinCommand::Solo(id) => {
                self.solo = (self.solo != Some(id)).then_some(id);
                self.visibility(cx, !self.hidden && !self.suspended);
            }
            PinCommand::Move(id, [x, y]) => self.each(cx, |p| {
                if p.selected
                    && !p.locked
                    && p.id != id
                    && let Some([l, t, w, h]) = floating::bounds(p.id)
                {
                    floating::place(p.id, [l + x, t + y, w, h], false);
                }
            }),
            PinCommand::Restore => self.each(cx, |p| {
                if !p.locked
                    && let Some((bounds, zoom, small)) = p.layout.take()
                {
                    p.zoom = zoom;
                    p.small = small;
                    floating::place(p.id, bounds, false);
                }
            }),
            PinCommand::Toggle => {
                self.solo = None;
                self.hidden = !self.hidden;
                let visible = !self.hidden && !self.suspended;
                self.each(cx, |p| floating::show(p.id, visible))
            }
            PinCommand::Unlock => self.each(cx, |p| {
                p.locked = false;
                p.pass = false;
                p.opacity = 255;
                floating::appearance(p.id, 255, false)
            }),
            PinCommand::Arrange => {
                let area = screen();
                self.views.retain(|v| v.upgrade().is_some());
                self.views
                    .sort_by_key(|v| cx.update(|cx| v.upgrade().map(|v| v.read(cx).group)));
                let mut selected = 0;
                let mut all = 0;
                self.each(cx, |p| {
                    if !p.locked {
                        all += 1;
                        selected += i32::from(p.selected);
                    }
                });
                let count = if selected > 0 { selected } else { all.max(1) };
                let cols = (count as f32 * area.w as f32 / area.h as f32)
                    .sqrt()
                    .ceil()
                    .min(count as f32) as i32;
                let cell = (area.w / cols, area.h / ((count + cols - 1) / cols));
                let mut i = 0;
                self.each(cx, |p| {
                    if !p.locked && (selected == 0 || p.selected) {
                        p.layout = floating::bounds(p.id).map(|r| (r, p.zoom, p.small));
                        p.small = false;
                        p.zoom = ((cell.0 - 16).max(1) as f32 / p.size.0 as f32)
                            .min((cell.1 - 16).max(1) as f32 / p.size.1 as f32)
                            .min(1.);
                        let [w, h] = fit(p.size, p.zoom);
                        floating::place(
                            p.id,
                            [
                                area.x + i % cols * cell.0 + (cell.0 - w) / 2,
                                area.y + i / cols * cell.1 + (cell.1 - h) / 2,
                                w,
                                h,
                            ],
                            false,
                        );
                        i += 1;
                    }
                });
            }
        }
    }
}
pub(super) fn board(
    image: Arc<RenderImage>,
    (width, height): (u32, u32),
    desktop: Screen,
    display: Screen,
) -> Option<(BgraFrame, crate::SnapRect)> {
    let (w, h) = (desktop.w, desktop.h);
    if width < 2
        || height < 2
        || width > w as u32
        || height > h as u32
        || w > 16384
        || h > 16384
        || w <= 0
        || h <= 0
        || w as i64 * h as i64 > 100_000_000
    {
        return None;
    }
    let [x, y] = desktop.local([display.x, display.y]);
    let center = |start: i32, extent: i32, content: i32, limit: i32| {
        if extent >= content {
            (start + (extent - content) / 2).clamp(0, limit - content)
        } else {
            (limit - content) / 2
        }
    };
    let rect = crate::SnapRect {
        x: center(x, display.w, width as i32, w),
        y: center(y, display.h, height as i32, h),
        w: width as i32,
        h: height as i32,
    };
    let mut pixels = [32, 27, 21, 255].repeat(w as usize * h as usize);
    for (j, row) in image
        .as_bytes(0)?
        .chunks_exact(width as usize * 4)
        .enumerate()
    {
        let i = ((rect.y as usize + j) * w as usize + rect.x as usize) * 4;
        pixels.get_mut(i..i + row.len())?.copy_from_slice(row);
    }
    Some((
        BgraFrame {
            width: w as u32,
            height: h as u32,
            pixels,
        },
        rect,
    ))
}
impl Pin {
    fn new(
        img: Arc<RenderImage>,
        size: (u32, u32),
        tx: async_channel::Sender<UiEvent>,
        finish: Finish,
        zoom: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        cx.on_release(|pin, _| {
            let _ = pin.tx.try_send(UiEvent::Pins(PinCommand::Closed(pin.id)));
        })
        .detach();
        Pin {
            layers: None,
            selected: false,
            layout: None,
            crop: None,
            id: native_id(w).unwrap_or_default(),
            frame: img,
            size,
            focus,
            tx,
            finish,
            zoom,
            opacity: 255,
            locked: false,
            pass: false,
            small: false,
            hover: false,
            group: 1,
            drag: None,
            message: None,
            ocr: None,
        }
    }

    fn resize(&self, anchor: [f32; 2]) {
        let Some([x, y, ow, oh]) = floating::bounds(self.id) else {
            return;
        };
        let [w, h] = fit(
            self.size,
            if self.small {
                144. / self.size.0.max(self.size.1) as f32
            } else {
                self.zoom
            },
        );
        floating::place(
            self.id,
            [
                x + ((ow - w) as f32 * anchor[0]) as i32,
                y + ((oh - h) as f32 * anchor[1]) as i32,
                w,
                h,
            ],
            false,
        );
    }
    fn wheel(&mut self, e: &ScrollEvent, w: &mut Window, cx: &mut Context<Self>) {
        let delta = match e.delta {
            ScrollDelta::Lines(p) => p.y,
            ScrollDelta::Pixels(p) => f32::from(p.y) / 40.,
        };
        if crate::shortcut(&e.modifiers) {
            self.opacity = (self.opacity as f32 + delta * 14.).clamp(32., 255.) as u8;
            floating::appearance(self.id, self.opacity, self.pass)
        } else if !self.locked {
            self.small = false;
            let size = w.viewport_size();
            self.zoom = (self.zoom * 1.12_f32.powf(delta)).clamp(
                16. / self.size.0.max(self.size.1) as f32,
                12f32.min(16384. / self.size.0.max(self.size.1) as f32),
            );
            self.resize([
                (f32::from(e.position.x) / f32::from(size.width)).clamp(0., 1.),
                (f32::from(e.position.y) / f32::from(size.height)).clamp(0., 1.),
            ]);
        }
        cx.notify()
    }
    fn snap(&self) {
        let Some([x, y, w, h]) = floating::bounds(self.id) else {
            return;
        };
        let m = screen();
        let align = |n: i32, start: i32, end: i32| {
            if (n - start).abs() < 14 {
                start
            } else if (n - end).abs() < 14 {
                end
            } else {
                n
            }
        };
        floating::place(
            self.id,
            [
                align(x, m.x, m.x + m.w - w),
                align(y, m.y, m.y + m.h - h),
                w,
                h,
            ],
            false,
        );
    }
    fn action(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        match key {
            "escape" if self.crop.is_some() => self.crop = None,
            "escape" | "x" => w.remove_window(),
            "h" | "a" | "u" => {
                let cmd = match key {
                    "h" => PinCommand::Solo(self.id),
                    "a" => PinCommand::Arrange,
                    _ => PinCommand::Restore,
                };
                let _ = self.tx.try_send(UiEvent::Pins(cmd));
            }
            "space" => {
                let _ = self.tx.try_send(UiEvent::EditPin(
                    self.layers
                        .as_ref()
                        .map_or_else(|| self.frame.clone(), |l| l.0.clone()),
                    self.size,
                    self.layers
                        .as_ref()
                        .map(|l| l.1.clone())
                        .unwrap_or_default(),
                ));
            }
            "l" => self.locked = !self.locked,
            "t" => {
                self.pass = !self.pass;
                floating::appearance(self.id, self.opacity, self.pass);
            }
            "0" if !self.locked => {
                self.zoom = 1.;
                self.small = false;
                self.resize([0.5; 2]);
            }
            "g" | "d" => (self.finish)(FinishSelection::whole(
                self.frame.clone(),
                self.size,
                FinishAction::Inspect(if key == "g" {
                    crate::Page::Table
                } else {
                    crate::Page::Privacy
                }),
            )),
            "y" | "r" => (self.finish)(FinishSelection::whole(
                self.frame.clone(),
                self.size,
                FinishAction::Inspect(if key == "r" {
                    crate::Page::Translate
                } else {
                    crate::Page::Chat
                }),
            )),
            "f" => (self.finish)(FinishSelection::whole(
                self.frame.clone(),
                self.size,
                FinishAction::Inspect(crate::Page::Text),
            )),
            "c" | "s" => (self.finish)(FinishSelection::whole(
                self.frame.clone(),
                self.size,
                if key == "c" {
                    FinishAction::Copy
                } else {
                    FinishAction::Save
                },
            )),
            "e" if self.ocr.is_none() => {
                let epoch = oxpin_system::hotkey::clipboard_epoch();
                let frame = self.frame.clone();
                let size = self.size;
                self.message = Some("识别中…".into());
                self.ocr = Some(cx.spawn(async move |this, cx| {
                    let text = cx
                        .background_executor()
                        .spawn(async move {
                            let crop = FinishSelection::whole(frame, size, FinishAction::Copy)
                                .crop()
                                .ok_or("读取失败")?;
                            oxpin_ocr::recognize(&crop.rgba, size.0, size.1)
                        })
                        .await;
                    let _ = this.update(cx, |p, cx| {
                        p.message = Some(match text {
                            Ok(_) if epoch != oxpin_system::hotkey::clipboard_epoch() => {
                                "剪贴板已更新，未覆盖".into()
                            }
                            Ok(text) => {
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                                "文字已复制".into()
                            }
                            Err(e) => e,
                        });
                        p.ocr = None;
                        cx.notify();
                    });
                }));
            }
            _ => {
                if let Ok(n @ 1..=9) = key.parse::<u8>() {
                    self.group = n
                }
            }
        }
        cx.notify()
    }
}
fn crop_bounds(a: [f32; 2], b: [f32; 2], view: [f32; 2], size: (u32, u32)) -> Option<[u32; 4]> {
    let axis = |i: usize, n: u32| {
        let map = |p: f32| ((p / view[i]).clamp(0., 1.) * n as f32).round() as u32;
        let start = map(a[i].min(b[i]));
        (start, map(a[i].max(b[i])) - start)
    };
    let (x, w) = axis(0, size.0);
    let (y, h) = axis(1, size.1);
    (w > 1 && h > 1).then_some([x, y, w, h])
}

impl Render for Pin {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .id("reference")
            .size_full()
            .track_focus(&self.focus)
            .bg(rgb(0xf4f5f7))
            .child(
                img(self.frame.clone())
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            )
            .on_hover(cx.listener(|p, on: &bool, _, cx| {
                p.hover = *on;
                if !on {
                    p.message = None
                }
                cx.notify()
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|p, _, _, cx| {
                    p.hover = !p.hover;
                    cx.notify()
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|p, e: &MouseDownEvent, w, cx| {
                    w.focus(&p.focus, cx);
                    if crate::shortcut(&e.modifiers) {
                        p.selected = !p.selected;
                        cx.notify();
                        return;
                    }
                    if e.modifiers.shift {
                        let pt = [f32::from(e.position.x), f32::from(e.position.y)];
                        p.crop = Some((pt, pt));
                        cx.notify();
                        return;
                    }
                    if p.locked {
                        return;
                    }
                    if e.click_count == 2 {
                        p.small = !p.small;
                        p.resize([0.5; 2]);
                        cx.notify()
                    } else {
                        p.drag = oxpin_system::RegionDetector::cursor_position()
                            .zip(floating::bounds(p.id))
                    }
                }),
            )
            .on_mouse_move(cx.listener(|p, e: &MouseMoveEvent, _, cx| {
                if let Some((_, end)) = &mut p.crop {
                    if e.dragging() {
                        *end = [e.position.x.into(), e.position.y.into()];
                    } else {
                        p.crop = None;
                    }
                    cx.notify();
                    return;
                }
                if !e.dragging() {
                    p.drag = None;
                    return;
                }
                if let Some((at, start)) = p.drag
                    && let Some(now) = oxpin_system::RegionDetector::cursor_position()
                {
                    let rect = drag_rect(start, at, now);
                    if p.selected
                        && let Some(old) = floating::bounds(p.id)
                    {
                        let delta = [rect[0] - old[0], rect[1] - old[1]];
                        let _ = p.tx.try_send(UiEvent::Pins(PinCommand::Move(p.id, delta)));
                    }
                    floating::place(p.id, rect, false);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|p, _, w, cx| {
                    if let Some((start, end)) = p.crop.take() {
                        let view = w.viewport_size();
                        if let Some([x, y, width, height]) =
                            crop_bounds(start, end, [view.width.into(), view.height.into()], p.size)
                        {
                            let mut job =
                                FinishSelection::whole(p.frame.clone(), p.size, FinishAction::Pin);
                            job.x = x as i32;
                            job.y = y as i32;
                            job.w = width;
                            job.h = height;
                            (p.finish)(job);
                        }
                        cx.notify();
                    }
                    if p.drag.take().is_some() && !p.selected {
                        p.snap()
                    }
                }),
            )
            .on_scroll(cx.listener(Self::wheel))
            .on_key_down(cx.listener(|p, k: &KeyDownEvent, w, cx| {
                let key = k.keystroke.key.as_str();
                if !matches!(key, "c" | "s") || crate::shortcut(&k.keystroke.modifiers) {
                    p.action(key, w, cx)
                }
            }));
        if self.hover && !self.pass && !self.selected {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(rgba(0x65799180)),
            );
        }
        if self.selected {
            root = root.child(
                div()
                    .absolute()
                    .size_full()
                    .border_2()
                    .border_color(rgb(0x2693ff)),
            );
        }
        if let Some(([x, y], [r, b])) = self.crop {
            return root.child(
                div()
                    .absolute()
                    .left(px(x.min(r)))
                    .top(px(y.min(b)))
                    .w(px((x - r).abs()))
                    .h(px((y - b).abs()))
                    .border_2()
                    .border_color(rgb(0x2693ff)),
            );
        }
        if self.hover && !self.pass {
            let width = f32::from(w.viewport_size().width);
            let mut bar = h_flex()
                .id("pin-controls")
                .occlude()
                .absolute()
                .top(px(5.))
                .right(px(5.))
                .rounded_lg()
                .bg(cx.theme().background)
                .border_1()
                .border_color(cx.theme().border)
                .gap(px(1.))
                .p_1()
                .shadow_md()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            for (key, glyph, tip, min) in [
                ("a", Glyph::LayoutGrid, "排列选中项 A · Ctrl 单击多选", 336.),
                ("u", Glyph::Undo2, "恢复排列 U", 304.),
                ("h", Glyph::Eye, "仅看此图 / 恢复 H", 270.),
                (
                    "space",
                    Glyph::Pencil,
                    "重新标注 Space · Shift 拖选裁剪副本",
                    200.,
                ),
                ("e", Glyph::ScanText, "识字并复制  E", 170.),
                ("r", Glyph::Languages, "原位翻译  R", 370.),
                ("y", Glyph::Sparkles, "智能动作与问答  Y", 400.),
                ("c", Glyph::Copy, "复制原尺寸  Ctrl+C", 140.),
                ("l", Glyph::Lock, "锁定位置  L", 108.),
                (
                    "t",
                    Glyph::MousePointer2Off,
                    "鼠标穿透  T · 托盘可解除",
                    235.,
                ),
                ("x", Glyph::X, "关闭  Esc", 44.),
            ] {
                if width >= min {
                    let icon = Icon::new(glyph).text_color(if self.locked && key == "l" {
                        cx.theme().sidebar_accent_foreground
                    } else {
                        cx.theme().foreground
                    });
                    bar = bar.child(
                        Button::new(key)
                            .with_size(px(26.))
                            .selected(self.locked && key == "l")
                            .accessibility_label(tip)
                            .ghost()
                            .tooltip(tip)
                            .icon(icon)
                            .on_click(cx.listener(move |p, _, w, cx| p.action(key, w, cx))),
                    );
                }
            }
            root = root.child(bar);
            if width >= 130. && f32::from(w.viewport_size().height) > 72. {
                root = root.child(
                    div()
                        .absolute()
                        .bottom(px(6.))
                        .left(px(6.))
                        .px_2()
                        .py_1()
                        .bg(cx.theme().background)
                        .border_1()
                        .border_color(cx.theme().border)
                        .shadow_sm()
                        .text_color(cx.theme().foreground)
                        .rounded_md()
                        .text_size(px(12.))
                        .max_w(px(width - 12.))
                        .truncate()
                        .child(self.message.clone().unwrap_or_else(|| {
                            if width < 248. {
                                return format!("{:.0}%  ·  组 {}", self.zoom * 100., self.group);
                            }
                            format!(
                                "缩放 {:.0}%   ·   不透明度 {}%   ·   组 {}",
                                self.zoom * 100.,
                                self.opacity as u32 * 100 / 255,
                                self.group
                            )
                        })),
                );
            }
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::crop_bounds;
    use super::{Screen, board, fit, initial_zoom};
    use crate::image_from_rgba as crate_image;
    #[test]
    fn crop_is_clipped_to_original_pixels() {
        assert_eq!(
            crop_bounds([110., 75.], [20., -5.], [100., 100.], (200, 200)),
            Some([40, 0, 160, 150])
        );
        assert_eq!(
            crop_bounds([1., 1.], [1., 1.], [100., 100.], (200, 200)),
            None
        );
    }

    #[test]
    fn drag_uses_physical_coordinates_across_displays() {
        assert_eq!(
            super::drag_rect([0, 100, 640, 480], [48, 131], [-720, 152]),
            [-768, 121, 640, 480]
        );
    }
    #[test]
    fn fit_does_not_crop_or_stretch() {
        let area = Screen {
            x: -1920,
            y: -60,
            w: 1920,
            h: 1080,
        };
        for size in [(3840, 2160), (220, 120), (720, 4000)] {
            let z = initial_zoom(size, area);
            let [w, h] = fit(size, z);
            assert!(w <= 1440 && h <= 810);
            assert!((w as f32 - size.0 as f32 * z).abs() <= 0.5);
            assert!((h as f32 - size.1 as f32 * z).abs() <= 0.5);
        }
    }
    #[test]
    fn board_uses_only_the_cropped_reference() {
        let img = crate_image(oxpin_capture::CaptureFrame {
            width: 16,
            height: 8,
            rgba: [128, 70, 10, 255].repeat(128),
        });
        let screen = Screen {
            x: -40,
            y: 0,
            w: 80,
            h: 32,
        };
        let (frame, r) = board(
            img,
            (16, 8),
            screen,
            Screen {
                x: 0,
                w: 40,
                ..screen
            },
        )
        .unwrap();
        let crop = oxpin_capture::CaptureFrame::crop_bgra(&frame.pixels, (80, 32), r.x, r.y, 16, 8)
            .unwrap();
        assert_eq!(crop.rgba, [128, 70, 10, 255].repeat(128));
        assert_eq!((r.x, r.y), (52, 12));
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[::core::prelude::v1::test]
#[ignore = "非激活贴图窗口，不接触系统剪贴板"]
fn hidden_pin_controls() {
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let complete = done.clone();
    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let (tx, rx) = async_channel::unbounded();
            let (save, out) = std::sync::mpsc::channel();
            let mut options = crate::overlay::overlay_window_options(Bounds::new(
                point(px(0.), px(0.)),
                size(px(440.), px(280.)),
            ));
            options.focus = false;
            options.show = false;
            let opened = gpui_kit::open_window(options, cx, move |w, cx| {
                let (width, height, rgba) = oxpin_annotate::text_frame(
                    "OxPin v0.2.0     ·     2026\n\n标注与贴图测试   /   预览",
                )
                .unwrap();
                let img = crate::image_from_rgba(CaptureFrame {
                    width,
                    height,
                    rgba,
                });
                cx.new(|cx| {
                    Pin::new(
                        img,
                        (width, height),
                        tx,
                        Arc::new(move |sel| save.send(sel).unwrap()),
                        1.,
                        w,
                        cx,
                    )
                })
            });
            cx.spawn(async move |cx| {
                let (h, v) = opened.await.unwrap();
                h.update(cx, |_, w, cx| {
                    v.update(cx, |p, cx| {
                        assert!(floating::bounds(p.id).is_some());
                        p.hover = true;
                        p.action("l", w, cx);
                        assert!(p.locked);
                        p.action("3", w, cx);
                        assert_eq!(p.group, 3);
                        p.action("t", w, cx);
                        assert!(p.pass);
                        p.action("t", w, cx);
                        p.action("c", w, cx);
                        let copy = out.try_recv().unwrap();
                        assert_eq!(copy.action, FinishAction::Copy);
                        assert_eq!(copy.crop().unwrap().width, p.size.0);
                        p.action("s", w, cx);
                        assert_eq!(out.try_recv().unwrap().action, FinishAction::Save);
                        p.action("space", w, cx);
                        assert!(matches!(rx.try_recv(), Ok(UiEvent::EditPin(..))));
                    });
                    w.refresh();
                    w.draw(cx).clear(cx);
                    let img = w.render_to_image().unwrap();
                    assert!(img.width() >= 200);
                    w.remove_window();
                })
                .unwrap();
                complete.store(true, std::sync::atomic::Ordering::Release);
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    assert!(done.load(std::sync::atomic::Ordering::Acquire));
}
