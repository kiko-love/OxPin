use super::*;
use crate::{UiEvent, native_id};
use async_channel::Sender;
use oxpin_capture::Screen;
use oxpin_output::{Change, Scroll};
use oxpin_system::floating::{self, ScrollTarget};

struct Controller {
    area: Screen,
    horizontal: bool,
    target: ScrollTarget,
    focus: FocusHandle,
    events: Sender<UiEvent>,
    session: Option<Scroll>,
    image: Arc<RenderImage>,
    detail: Option<Arc<RenderImage>>,
    dimensions: (u32, u32),
    paused: bool,
    automatic: bool,
    idle: u8,
    note: String,
    drag: Option<(f32, i32)>,
    offset: Option<i32>,
    pending: Option<Command>,
}
#[derive(Clone, Copy)]
enum Command {
    Read,
    Adjust(i32),
    Undo,
    Copy,
    Export,
    Translate,
}

pub(crate) async fn open(
    frame: CaptureFrame,
    area: Screen,
    horizontal: bool,
    events: Sender<UiEvent>,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let task = cx.background_executor().spawn(async move {
        let session = Scroll::new(frame, horizontal)?;
        let img = image_from_rgba(session.document().preview(420));
        Ok::<_, String>((session, img))
    });
    cx.background_executor()
        .timer(Duration::from_millis(170))
        .await;
    let (session, image) = task.await?;
    let bounds = crate::pin::screen();
    let dimensions = session.document().size();
    let request = cx.update(|cx| {
        let mut options = crate::overlay::overlay_window_options(Bounds::new(
            point(px(0.), px(0.)),
            size(px(336.), px(364.)),
        ));
        if let Some(bar) = options.titlebar.as_mut() {
            bar.title = Some("OxPin · 长截图".into())
        }
        gpui_kit::open_window(options, cx, move |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let scale = w.scale_factor();
                let (width, height) =
                    ((336. * scale).round() as i32, (364. * scale).round() as i32);
                let right = bounds.x + bounds.w - width - 8;
                let bottom = bounds.y + bounds.h - height - 8;
                let x = if area.x + area.w + 12 <= right {
                    area.x + area.w + 12
                } else if area.x - width - 12 > bounds.x {
                    area.x - width - 12
                } else {
                    right
                };
                let y = if area.y + area.h + 10 <= bottom {
                    area.y + area.h + 10
                } else {
                    area.y.clamp(bounds.y, bottom.max(bounds.y))
                };
                let center = [area.x + area.w / 2, area.y + area.h / 2];
                let target = [
                    center,
                    [area.x + area.w / 4, center[1]],
                    [area.x + area.w / 4, area.y + area.h / 4],
                ]
                .into_iter()
                .find(|&[u, v]| u < x || u >= x + width || v < y || v >= y + height)
                .and_then(ScrollTarget::at);
                let overlap = x < area.x + area.w
                    && x + width > area.x
                    && y < area.y + area.h
                    && y + height > area.y;
                let id = native_id(w).unwrap_or_default();
                let safe = !overlap || floating::exclude_from_capture(id);
                floating::place(id, [x, y, width, height], true);
                let target = target.filter(|_| safe);
                if target.is_none() {
                    let _ = events.try_send(UiEvent::Error(
                        "无法安全排除面板或锁定滚动窗口，请缩小范围".into(),
                    ));
                    w.remove_window();
                }
                cx.spawn(async move |view, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(145))
                            .await;
                        if view
                            .update(cx, |v: &mut Controller, cx| v.tick(cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                Controller {
                    area,
                    horizontal,
                    target: target.unwrap_or_default(),
                    focus,
                    events,
                    session: Some(session),
                    image,
                    detail: None,
                    dimensions,
                    paused: target.is_none(),
                    automatic: false,
                    idle: 0,
                    note: "在选区中缓慢滚动，向回滚即可退回".into(),
                    drag: None,
                    offset: None,
                    pending: None,
                }
            })
        })
    });
    request.await.map(|_| ()).map_err(|err| err.to_string())
}

impl Controller {
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.session.is_none() {
            return;
        }
        let cmd = if let Some(cmd) = self.pending.take() {
            cmd
        } else if self.paused {
            return;
        } else if !self.target.same_window() {
            self.stop("目标窗口已变化，请恢复窗口再继续", cx);
            return;
        } else {
            Command::Read
        };
        if matches!(cmd, Command::Translate) {
            if let Some(session) = self.session.as_ref() {
                let doc = session.document().clone();
                let tx = self.events.clone();
                cx.background_executor()
                    .spawn(async move {
                        let event = match doc.flatten() {
                            Ok(f) => UiEvent::Inspect(f, crate::Page::Translate),
                            Err(e) => UiEvent::Error(e),
                        };
                        let _ = tx.try_send(event);
                    })
                    .detach();
            }
            return;
        }
        if matches!(cmd, Command::Export) {
            if let Some(session) = self.session.as_ref() {
                let _ = self
                    .events
                    .try_send(UiEvent::Export(session.document().clone()));
            }
            return;
        }
        let Some(mut session) = self.session.take() else {
            return;
        };
        let (area, target) = (self.area, self.target);
        cx.spawn(async move |view, cx| {
            let (session, result, img) = cx
                .background_executor()
                .spawn(async move {
                    let result = (|| -> Result<(bool, String), String> {
                        match cmd {
                            Command::Copy => {
                                return copy_png(session.document()).map(|msg| (false, msg));
                            }
                            Command::Adjust(n) => {
                                session.adjust(n)?;
                                return Ok((true, "接缝已更新".into()));
                            }
                            Command::Undo => {
                                session.undo();
                                return Ok((true, "已撤回，滚回上个位置后继续".into()));
                            }
                            Command::Read => {}
                            Command::Translate | Command::Export => unreachable!(),
                        }
                        let read = || -> Result<CaptureFrame, String> {
                            if !target.same_window() {
                                return Err("目标窗口已变化，未追加".into());
                            }
                            let mut capture =
                                oxpin_capture::capture_region(area).map_err(|e| e.to_string())?;
                            if !target.same_window() {
                                return Err("目标窗口已变化，未追加".into());
                            }
                            for p in capture.pixels.as_chunks_mut::<4>().0 {
                                p.swap(0, 2)
                            }
                            Ok(CaptureFrame {
                                width: capture.width,
                                height: capture.height,
                                rgba: capture.pixels,
                            })
                        };
                        let mut change = session.push(read()?)?;
                        // Controls can erase and repaint their background in two
                        // different presents. Retry once against the last trusted
                        // viewport. Do not advance on a partially painted frame.
                        if change == Change::Uncertain {
                            std::thread::sleep(Duration::from_millis(48));
                            change = session.push(read()?)?;
                        }
                        match change {
                            Change::Still => Ok((false, String::new())),
                            Change::Moved(d) => Ok((
                                true,
                                format!(
                                    "{}  {} px",
                                    if d > 0 { "已拼接" } else { "已回退" },
                                    d.abs()
                                ),
                            )),
                            Change::Uncertain => Err("未找到可靠接缝，稍微往回滚或拖动微调".into()),
                        }
                    })();
                    let img = matches!(result, Ok((true, _)))
                        .then(|| image_from_rgba(session.document().preview(420)));
                    (session, result, img)
                })
                .await;
            let _ = view.update(cx, |v, cx| {
                v.dimensions = session.document().size();
                if v.drag.is_none() {
                    v.offset = session.offset();
                }
                v.session = Some(session);
                if let Some(img) = img {
                    v.image = img
                }
                match result {
                    Err(err) => v.stop(&err, cx),
                    Ok((changed, note)) => {
                        if !note.is_empty() {
                            v.note = note;
                            cx.notify()
                        }
                        if v.automatic && !v.paused && matches!(cmd, Command::Read) {
                            if changed {
                                v.idle = 0
                            } else {
                                v.idle = v.idle.saturating_add(1)
                            }
                            if v.idle >= 4 {
                                v.stop("画面未移动，已自动暂停", cx)
                            } else if !v.target.advance(v.horizontal) {
                                v.stop("无法继续自动滚动，可改为手动", cx)
                            }
                        }
                    }
                }
            });
        })
        .detach()
    }
    fn stop(&mut self, msg: &str, cx: &mut Context<Self>) {
        self.note = msg.to_owned();
        self.paused = true;
        self.automatic = false;
        cx.notify();
    }
    fn dispatch(&mut self, cmd: Command, cx: &mut Context<Self>) {
        self.paused = true;
        self.automatic = false;
        self.pending = Some(cmd);
        self.tick(cx);
        cx.notify();
    }
    fn action(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        match key {
            "escape" => w.remove_window(),
            "space" | "pause" => {
                self.detail = None;
                self.paused = !self.paused;
                self.automatic = false;
                self.note = if self.paused {
                    "已暂停 · 可微调接缝"
                } else {
                    "继续滚动选区"
                }
                .into();
            }
            "a" => {
                self.detail = None;
                self.automatic = !self.automatic;
                self.paused = false;
                self.idle = 0;
                self.note = if self.automatic {
                    "正在自动滚动 · 空格暂停"
                } else {
                    "已切回手动滚动"
                }
                .into();
            }
            "u" => self.dispatch(Command::Undo, cx),
            "left" | "right" => {
                if let Some(d) = self.offset {
                    self.dispatch(Command::Adjust(d + if key == "left" { -1 } else { 1 }), cx)
                }
            }
            "f" => self.dispatch(Command::Translate, cx),
            "c" => self.dispatch(Command::Copy, cx),
            "enter" => self.dispatch(Command::Export, cx),
            _ => return,
        }
        cx.notify()
    }
    fn button(&self, key: &'static str, label: &'static str, cx: &Context<Self>) -> Button {
        let b = Button::new(key)
            .small()
            .label(label)
            .on_click(cx.listener(move |v, _, w, cx| v.action(key, w, cx)));
        if key == "enter" {
            b.primary().h(px(26.)).icon(Icon::new(Glyph::Check))
        } else {
            b.ghost().selected(key == "a" && self.automatic)
        }
    }
}
impl Render for Controller {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let b = |id, label| self.button(id, label, cx);
        let (width, height) = self.dimensions;
        let seam = h_flex()
            .id("seam")
            .gap_2()
            .rounded_md()
            .bg(theme.muted)
            .px_2()
            .h(px(30.))
            .justify_center()
            .child(Icon::new(Glyph::SlidersHorizontal).text_color(theme.primary))
            .child(self.offset.map_or_else(
                || "滚动后可微调接缝".to_owned(),
                |n| format!("拖动调整接缝    {n:+} px"),
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, e: &MouseDownEvent, _, cx| {
                    if let Some(d) = v.offset {
                        v.drag = Some((e.position.x.into(), d));
                        v.stop("拖动查看接缝 · Shift 加速 · 松开应用", cx)
                    }
                }),
            )
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                if let Some((x, d)) = v.drag
                    && e.dragging()
                {
                    let scale = if e.modifiers.shift { 4. } else { 1. };
                    let delta = d + ((f32::from(e.position.x) - x) * scale).round() as i32;
                    v.offset = Some(delta);
                    v.detail = v
                        .session
                        .as_ref()
                        .and_then(|s| s.seam_preview(delta))
                        .map(image_from_rgba);
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    if v.drag.take().is_some()
                        && let Some(delta) = v.offset
                    {
                        v.detail = None;
                        v.dispatch(Command::Adjust(delta), cx)
                    }
                }),
            );
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .p_3()
            .gap_2()
            .bg(theme.background)
            .text_color(theme.foreground)
            .border_1()
            .border_color(theme.border)
            .text_sm()
            .on_key_down(
                cx.listener(|v, e: &KeyDownEvent, w, cx| v.action(&e.keystroke.key, w, cx)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(theme::mark(
                        if self.horizontal {
                            Glyph::ArrowRight
                        } else {
                            Glyph::ArrowDown
                        },
                        cx,
                    ))
                    .child(div().font_semibold().child(if self.horizontal {
                        "横向长截图"
                    } else {
                        "纵向长截图"
                    }))
                    .child(
                        div()
                            .flex_1()
                            .text_color(theme.muted_foreground)
                            .child(format!("{width} × {height}")),
                    )
                    .child(b("escape", "关闭")),
            )
            .child(
                div()
                    .h(px(166.))
                    .w_full()
                    .flex_none()
                    .overflow_hidden()
                    .bg(theme.muted)
                    .rounded_lg()
                    .flex()
                    .justify_center()
                    .items_center()
                    .child(
                        img(self.detail.as_ref().unwrap_or(&self.image).clone())
                            .w(px(294.))
                            .h(px(154.))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if self.paused {
                        theme.sidebar_accent_foreground
                    } else {
                        theme.muted_foreground
                    })
                    .child(self.note.clone()),
            )
            .child(seam)
            .child(
                h_flex()
                    .justify_between()
                    .child(b(
                        "a",
                        if self.automatic {
                            "改手动"
                        } else {
                            "自动滚动"
                        },
                    ))
                    .child(b("pause", if self.paused { "继续" } else { "暂停" }))
                    .child(b("u", "撤回"))
                    .child(b("left", "−1"))
                    .child(b("right", "+1")),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(b("f", "翻译"))
                    .child(b("c", "复制图片"))
                    .child(b("enter", "完成并导出")),
            )
    }
}
