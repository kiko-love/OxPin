//! 从冻结帧读取选区，只应用纯色遮盖后交给本地识别引擎。
use super::*;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Icon, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Textarea, TextareaState},
        spinner::Spinner,
        v_flex,
    },
};

pub(super) enum Panel {
    Reading { _task: Task<()> },
    Error(String),
    Ready(Entity<TextareaState>),
}

impl OverlayWindow {
    pub(super) fn read_text(&mut self, quick: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.extract(quick, false, w, cx)
    }
    pub(super) fn read_code(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.extract(false, true, w, cx)
    }
    fn extract(&mut self, quick: bool, code: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() || self.origin.is_some() || self.active.is_some() {
            return;
        }
        self.barcode = code;
        let scale = self.frame_scale(w);
        if self.selection.is_none()
            && let Some(hit) = self.picker.current()
        {
            if self.tools.is_none() {
                let owner = cx.weak_entity();
                self.tools = Some(cx.new(|cx| Tools::new(owner, w, cx)));
            }
            self.select(hit.rect(scale), scale, cx);
        }
        let Some(rect) = self.selection else {
            return;
        };
        self.quick_text = false;
        let size = self.size;
        let (x, y, width, height) = rect.to_physical(scale, size.0, size.1);
        let image = self.image.clone();
        let masks = self
            .strokes
            .iter()
            .filter(|a| code || a.item.tool == Tool::Redact)
            .map(|a| a.item.clone())
            .collect::<Vec<_>>();
        let epoch = oxpin_system::hotkey::clipboard_epoch();
        let work = cx.background_executor().spawn(async move {
            let mut crop = image
                .as_bytes(0)
                .and_then(|raw| CaptureFrame::crop_bgra(raw, size, x, y, width, height))
                .ok_or_else(|| "读取截图选区失败".to_owned())?;
            drop(image);
            if code {
                oxpin_annotate::compose(&mut crop.rgba, width, height, &masks);
                oxpin_output::decode(&crop)
            } else {
                oxpin_annotate::redact(&mut crop.rgba, width, height, &masks);
                #[cfg(target_os = "linux")]
                if quick && (96..=1920).contains(&width) && (64..=1080).contains(&height) {
                    let words = oxpin_ocr::layout::locate(&crop.rgba, width, height)?;
                    if words.is_empty() {
                        return Err("未找到可识别文字".into());
                    }
                    if (4..=64).contains(&words.len()) {
                        // Preserve blank cells and spreadsheet-safe values on paste.
                        let sheet = oxpin_output::sheet::Sheet::detect(&crop, &words);
                        if sheet.ruled && sheet.rows.len() >= 2 && sheet.rows[0].len() >= 2 {
                            return Ok(sheet.text(false, None, None));
                        }
                    }
                    return Ok(words
                        .into_iter()
                        .map(|b| b.text)
                        .collect::<Vec<_>>()
                        .join("\n"));
                }
                oxpin_ocr::recognize(&crop.rgba, width, height)
            }
        });
        // 关闭面板会取消回调，迟到的结果不能改写剪贴板或已重新框选的区域。
        // A shared editor can be painted in several windows. update_in resolves
        // the last window that rendered the entity, which may be a display tile.
        // Only the original window owns the session and dismisses all tiles.
        let owner = self.owner_window;
        let task = cx.spawn(async move |view, cx| {
            let result = work.await;
            let _ = owner.update(cx, |_, w, cx| {
                let _ = view.update(cx, |ov, cx| match result {
                    Ok(text) if quick && epoch == oxpin_system::hotkey::clipboard_epoch() => {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        w.remove_window();
                    }
                    Ok(text) => ov.show_text(text, w, cx),
                    Err(message) => {
                        ov.ocr = Some(Panel::Error(message));
                        cx.notify();
                    }
                });
            });
        });
        self.ocr = Some(Panel::Reading { _task: task });
        cx.notify();
    }

    pub(super) fn show_text(&mut self, text: String, w: &mut Window, cx: &mut Context<Self>) {
        let state = cx.new(|cx| TextareaState::new(w, cx).rows(6).default_value(text));
        state.update(cx, |s, cx| s.focus(w, cx));
        self.ocr = Some(Panel::Ready(state));
        cx.notify();
    }

    pub(super) fn dismiss_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.ocr = None;
        w.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn copy_text(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(Panel::Ready(state)) = &self.ocr {
            let text = state.read(cx).value().to_string();
            if !text.trim().is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                w.remove_window();
            }
        }
    }

    pub(super) fn text_panel(
        &self,
        panel: &Panel,
        r: SelRect,
        v: SelRect,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let bw = 420f32.min(v.width() - 16.);
        let bh = if matches!(panel, Panel::Ready(_)) {
            274.
        } else {
            124.
        };
        let local = SelRect::from_two((r.x0 - v.x0, r.y0 - v.y0), (r.x1 - v.x0, r.y1 - v.y0));
        let (x, y) = position(local, bw, bh, v.width(), v.height());
        let x = v.x0 + x.clamp(8., (v.width() - bw - 8.).max(8.));
        let y = v.y0 + y;
        let mut card = v_flex()
            .id("ocr-card")
            .occlude()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(bw))
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .border_1()
            .border_color(cx.theme().border)
            .p_3()
            .gap_3()
            .rounded_lg()
            .shadow_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(crate::theme::mark(
                        if self.barcode {
                            Glyph::QrCode
                        } else {
                            Glyph::ScanText
                        },
                        cx,
                    ))
                    .child(crate::theme::heading(if self.barcode {
                        "条码内容"
                    } else {
                        "提取文字"
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(if self.barcode {
                                "离线识别 · 不打开链接"
                            } else {
                                "本机识别"
                            }),
                    )
                    .child(
                        Button::new("ocr-close")
                            .ghost()
                            .small()
                            .tooltip("返回截图  Esc")
                            .icon(Icon::new(Glyph::X))
                            .on_click(cx.listener(|ov, _, w, cx| ov.dismiss_text(w, cx))),
                    ),
            );
        card = match panel {
            Panel::Reading { .. } => card.child(
                h_flex()
                    .gap_2()
                    .py_2()
                    .child(Spinner::new().small())
                    .child("正在识别选区…"),
            ),
            Panel::Error(message) => card.child(div().text_sm().child(message.clone())),
            Panel::Ready(text) => card
                .child(
                    Textarea::new(text)
                        .h(px(156.))
                        .aria_label("可编辑的识别结果"),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("选中后 Ctrl+C 复制选段"),
                        )
                        .child(
                            Button::new("copy-ocr")
                                .primary()
                                .icon(Icon::new(Glyph::Copy))
                                .label("复制全部   Ctrl+Enter")
                                .tooltip("复制并退出  Ctrl+Enter")
                                .on_click(cx.listener(|ov, _, w, cx| ov.copy_text(w, cx))),
                        ),
                ),
        };
        card
    }
}

fn position(r: SelRect, bw: f32, bh: f32, width: f32, height: f32) -> (f32, f32) {
    let x = if r.x1 + bw + 18. <= width {
        r.x1 + 10.
    } else if r.x0 >= bw + 18. {
        r.x0 - bw - 10.
    } else {
        (r.x1 - bw).clamp(8., (width - bw - 8.).max(8.))
    };
    let y = if x >= r.x1 || x + bw <= r.x0 {
        r.y0
    } else if r.y1 + bh + 18. <= height {
        r.y1 + 10.
    } else {
        r.y0 - bh - 10.
    };
    (x, y.clamp(8., (height - bh - 8.).max(8.)))
}

#[cfg(test)]
mod tests {
    use super::{SelRect, position};
    #[test]
    fn ocr_result_fits_and_prefers_not_to_cover_the_selection() {
        let r = SelRect::from_two((1300., 420.), (1850., 860.));
        let (x, y) = position(r, 420., 274., 1920., 1080.);
        assert!(x >= 0. && x + 420. < r.x0 && y + 274. < 1080.);
        assert_eq!(
            position(
                SelRect::from_two((0., 0.), (800., 600.)),
                420.,
                274.,
                800.,
                600.
            ),
            (372., 8.)
        );
    }
}
