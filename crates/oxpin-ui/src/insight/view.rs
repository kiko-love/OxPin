use super::*;
use gpui_kit::component::button::ButtonGroup;
use gpui_kit::prelude::FluentBuilder;

impl Desk {
    pub(super) fn button(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        let b = Button::new(id)
            .small()
            .label(label)
            .on_click(cx.listener(move |s, _, w, cx| s.action(id, w, cx)));
        let icon = match id {
            "words" => Some(Glyph::ScanText),
            "copy-picture" => Some(Glyph::Copy),
            "pin-lines" => Some(Glyph::Pin),
            "save-lines" => Some(Glyph::Download),
            "table" => Some(Glyph::Grid2x2),
            "privacy" => Some(Glyph::Shield),
            "translate" => Some(Glyph::Languages),
            "chat" => Some(Glyph::Sparkles),
            "models" => Some(Glyph::Settings2),
            "actions" => Some(Glyph::SlidersHorizontal),
            "approve" | "send" => Some(Glyph::ArrowUpRight),
            _ => None,
        };
        let b = if let Some(icon) = icon {
            b.icon(Icon::new(icon).small())
        } else {
            b
        };
        if matches!(
            id,
            "copy"
                | "copy-picture"
                | "mask-copy"
                | "xlsx"
                | "send"
                | "model-save"
                | "action-save"
                | "approve"
        ) {
            b.primary()
        } else if matches!(
            id,
            "protocol" | "plain" | "vision" | "local" | "send-image" | "attach" | "test"
        ) {
            b.outline()
        } else {
            b.ghost().selected(matches!(
                (self.page, id),
                (Page::Text, "words")
                    | (Page::Table, "table")
                    | (Page::Privacy, "privacy")
                    | (Page::Translate, "translate")
                    | (Page::Chat, "chat")
                    | (Page::Actions, "actions")
                    | (Page::Models, "models")
            ))
        }
    }
    pub(super) fn pick(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Privacy {
            if !self.hidden.insert(i) {
                self.hidden.remove(&i);
            }
        } else {
            if !self.picked.insert(i) {
                self.picked.remove(&i);
            }
            self.refresh_text(w, cx);
        }
        w.focus(&self.focus, cx);
        cx.notify();
    }
    fn image(&self, w: &Window, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let vw = (f32::from(w.viewport_size().width) - 442.).max(186.);
        let vh = (f32::from(w.viewport_size().height) - 220.).max(160.);
        let (iw, ih) = (self.frame.width as f32, self.frame.height as f32);
        let scale = (vw / iw).min(vh / ih).min(1.75) * self.zoom;
        let (width, height) = (iw * scale, ih * scale);
        let translated = self.page == Page::Translate && self.ai.rendered.is_some();
        let original = self.ai.compare || self.ai.original_view;
        let mut pane = div()
            .id("selection-image")
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .shadow_md()
            .child(
                img(if translated && !original {
                    self.ai
                        .rendered
                        .as_ref()
                        .map_or_else(|| self.original.clone(), |x| x.1.clone())
                } else {
                    self.original.clone()
                })
                .object_fit(ObjectFit::Fill)
                .size_full(),
            );
        let rect = |area: Area| {
            div()
                .absolute()
                .left(px(area.x as f32 * scale))
                .top(px(area.y as f32 * scale))
                .w(px(area.w as f32 * scale))
                .h(px(area.h as f32 * scale))
        };
        if self.page == Page::Table && self.ai.sheet_proposal.is_none() && self.ai.job.is_none() {
            let origin = std::rc::Rc::new(std::cell::Cell::new(px(0.)));
            let p = origin.clone();
            pane = pane.child(
                canvas(move |b, _, _| p.set(b.origin.x), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            );
            if let Some(row) = self.table.rows.first() {
                for c in row.iter().skip(1) {
                    pane = pane.child(
                        div()
                            .absolute()
                            .left(px(c.area.x as f32 * scale))
                            .w(px(1.))
                            .h_full()
                            .bg(rgba(0x217fed9c)),
                    );
                }
            }
            pane = pane
                .cursor(CursorStyle::ResizeLeftRight)
                .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                    let x = (f32::from(e.position().x - origin.get()) / scale).round() as u32;
                    s.table.toggle_separator(&s.frame, &s.blocks, x);
                    s.cell = None;
                    s.status = "已按原始文字重新分列".into();
                    cx.notify()
                }));
            if let Some(a) = self
                .hover
                .or_else(|| self.cell.and_then(|(i, j)| self.table.area(i, j)))
            {
                pane = pane.child(
                    rect(a)
                        .border_2()
                        .border_color(theme.primary)
                        .bg(rgba(0xff892531)),
                );
            }
        } else if self.page != Page::Table && !(translated && original) {
            for (i, block) in self.blocks.iter().enumerate() {
                let a = block.area.pad(
                    if self.page == Page::Privacy { 4 } else { 2 },
                    self.frame.width,
                    self.frame.height,
                );
                let mark = self.page == Page::Privacy && self.hidden.contains(&i);
                let selected = self.picked.contains(&i) && self.page != Page::Privacy;
                let linked = self.page == Page::Translate && self.hover == Some(block.area);
                let clean = matches!(self.page, Page::Translate | Page::Chat);
                let layer = rect(a)
                    .id(("block", i))
                    .cursor_pointer()
                    .rounded_xs()
                    .border_1()
                    .border_color(if selected || linked {
                        theme.primary
                    } else {
                        rgba(if clean { 0 } else { 0x3594ed80 }).into()
                    })
                    .bg(if mark {
                        rgba(0x18202dff)
                    } else if selected {
                        rgba(0xff913432)
                    } else if linked {
                        rgba(0xff913416)
                    } else {
                        rgba(if clean { 0 } else { 0x3594ed0d })
                    })
                    .hover(|s| {
                        s.border_color(theme.primary).bg(if mark {
                            rgba(0x18202dff)
                        } else {
                            rgba(0xff913425)
                        })
                    })
                    .on_click(cx.listener(move |s, _, w, cx| s.pick(i, w, cx)));
                pane = pane.child(layer);
            }
            if self.page == Page::Privacy {
                for a in &self.drawn {
                    pane = pane.child(
                        rect(a.pad(4, self.frame.width, self.frame.height)).bg(rgb(0x18202d)),
                    );
                }
                let origin = std::rc::Rc::new(std::cell::Cell::new(point(px(0.), px(0.))));
                let p = origin.clone();
                pane = pane.child(
                    canvas(move |b, _, _| p.set(b.origin), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                );
                let coords = move |pos: Point<Pixels>| {
                    let pt = pos - origin.get();
                    [
                        (f32::from(pt.x) / scale).round().clamp(0., iw) as u32,
                        (f32::from(pt.y) / scale).round().clamp(0., ih) as u32,
                    ]
                };
                let start = coords.clone();
                pane = pane
                    .cursor_crosshair()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseDownEvent, _, _| {
                            s.start = Some(start(e.position))
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseUpEvent, _, cx| {
                            if let Some([x, y]) = s.start.take() {
                                let [u, v] = coords(e.position);
                                if x.abs_diff(u) >= 4 && y.abs_diff(v) >= 4 {
                                    s.drawn.push(Area {
                                        x: x.min(u),
                                        y: y.min(v),
                                        w: x.abs_diff(u),
                                        h: y.abs_diff(v),
                                    });
                                    cx.notify()
                                }
                            }
                        }),
                    );
            }
        }
        v_flex()
            .flex_1()
            .min_w_0()
            .p_3()
            .gap_3()
            .bg(theme.muted)
            .border_r_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(format!("{} × {} px", self.frame.width, self.frame.height)),
                    )
                    .when(translated, |bar| {
                        bar.child(
                            ButtonGroup::new("translation-view")
                                .outline()
                                .child(
                                    Button::new("source")
                                        .small()
                                        .label("原图")
                                        .selected(original),
                                )
                                .child(
                                    Button::new("result")
                                        .small()
                                        .label("译图")
                                        .selected(!original),
                                )
                                .on_click(cx.listener(|s, chosen: &Vec<usize>, w, cx| {
                                    if let Some(&i) = chosen.first() {
                                        s.ai.original_view = i == 0;
                                        w.focus(&s.focus, cx);
                                        cx.notify()
                                    }
                                })),
                        )
                    })
                    .child(
                        h_flex()
                            .gap_1()
                            .child(self.button("minus", "−", cx))
                            .child(self.button("fit", "适应", cx))
                            .child(self.button("plus", "＋", cx)),
                    ),
            )
            .child(
                div()
                    .id("image-scroll")
                    .overflow_scroll()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .min_w(px(width))
                            .min_h(px(height))
                            .child(pane),
                    ),
            )
    }

    fn panel(&self, cx: &Context<Self>) -> Div {
        let b = |id, t| self.button(id, t, cx);
        let theme = cx.theme();
        let note = |s: &'static str| div().text_sm().text_color(theme.muted_foreground).child(s);
        let mut side = v_flex().w(px(384.)).flex_none().p_4().gap_3().min_h_0();
        match self.page {
            Page::Chat => return self.conversation(cx),
            Page::Translate => return self.translation(cx),
            Page::Models | Page::Actions => return side,
            Page::Table if self.ai.sheet_proposal.is_some() => return self.proposed(cx),
            Page::Text => {
                side = side
                    .child(
                        h_flex()
                            .justify_between()
                            .child(div().font_semibold().child("提取文字"))
                            .child(b("all", "恢复全部")),
                    )
                    .child(note("点选左侧文字块可多选。可在下方编辑或拖选部分文字。"))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(Textarea::new(&self.text).h(relative(1.))),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .justify_end()
                            .child(b("pin-text", "贴到桌面"))
                            .child(b("copy", "复制文字")),
                    );
            }
            Page::Table => {
                let rows = &self.table.rows;
                let cols = rows.first().map_or(0, Vec::len);
                let mut grid = v_flex().gap_px();
                for (i, row) in rows.iter().enumerate() {
                    let mut line = h_flex().gap_px();
                    for (j, cell) in row.iter().enumerate() {
                        if cell.span == 0 {
                            continue;
                        }
                        let active = self.cell == Some((i, j));
                        let a = self.table.area(i, j);
                        line = line.child(
                            div()
                                .id(("cell", i * 128 + j))
                                .px_2()
                                .py_1()
                                .flex_none()
                                .w(px((cell.span * 106 - 1) as f32))
                                .text_sm()
                                .truncate()
                                .cursor_pointer()
                                .border_1()
                                .border_color(if active { theme.primary } else { theme.border })
                                .bg(if active {
                                    theme.sidebar_accent
                                } else if i == 0 {
                                    theme.muted
                                } else {
                                    theme.background
                                })
                                .hover(|s| s.border_color(theme.primary))
                                .child(if cell.value.is_empty() {
                                    " ".to_owned()
                                } else {
                                    cell.value.clone()
                                })
                                .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                                    s.hover = if *over { a } else { None };
                                    cx.notify()
                                }))
                                .on_click(
                                    cx.listener(move |s, _, w, cx| s.select_cell(i, j, w, cx)),
                                ),
                        );
                    }
                    grid = grid.child(line);
                }
                side = side
                    .child(div().font_semibold().child(format!(
                        "{}   ·   {} 行  {} 列",
                        if self.table.ruled {
                            "网格表格"
                        } else {
                            "文本分列"
                        },
                        rows.len(),
                        cols
                    )))
                    .child(note("点原图增删列线会重置编辑。悬停核对，修改后点应用。"))
                    .child(
                        div()
                            .id("sheet")
                            .flex_1()
                            .min_h_0()
                            .overflow_scroll()
                            .child(grid),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(div().flex_1().min_w_0().child(Input::new(&self.field)))
                            .child(b("apply", "应用")),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(b("merge", "向右合并"))
                            .child(b("split", "拆分"))
                            .child(b("row", "复制行"))
                            .child(b("column", "复制列")),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_1()
                            .child(if self.ai.job.is_some() {
                                b("cancel", "停止")
                            } else {
                                b("review", "AI 校对")
                            })
                            .child(b("md", "MD"))
                            .child(b("tsv", "复制表格"))
                            .child(b("xlsx", "导出 Excel")),
                    );
            }
            Page::Privacy => {
                let mut list = v_flex().gap_2();
                for &(i, kind) in &self.risks {
                    let checked = self.hidden.contains(&i);
                    let a = self.blocks[i].area;
                    list = list.child(
                        Button::new(("risk", i))
                            .w_full()
                            .small()
                            .ghost()
                            .selected(checked)
                            .label(format!(
                                "{}  {}    ·    第 {} 块",
                                if checked { "✓" } else { "○" },
                                kind,
                                i + 1
                            ))
                            .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                                s.hover = over.then_some(a);
                                cx.notify()
                            }))
                            .on_click(cx.listener(move |s, _, w, cx| s.pick(i, w, cx))),
                    );
                }
                side=side.child(div().font_semibold().child(format!("隐私遮盖   ·   已选择 {} 处",self.hidden.len()+self.drawn.len())))
                    .child(note("本地规则可能漏检。点选文字或在左图拖动遮盖头像等区域，确认无遗漏后再分享。"))
                    .child(h_flex().gap_1().child(b("suggest","推荐项")).child(b("undo-mask","撤回框选")).child(b("clear-mask","清空")))
                    .child(div().id("risks").flex_1().min_h_0().overflow_y_scroll().child(list))
                    .child(b("sanitize","使用遮盖后的副本继续处理"))
                    .child(h_flex().justify_end().gap_1().child(b("mask-save","导出预览")).child(b("mask-copy","复制遮盖图")));
            }
        }
        side
    }
}
impl Render for Desk {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let b = |id, t| self.button(id, t, cx);
        let mut bar = h_flex()
            .gap_1()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(theme.border);
        if !self.ai.only_settings {
            bar = bar
                .child(b("words", "文字"))
                .child(b("table", "表格"))
                .child(b("privacy", "隐私遮盖"))
                .child(b("translate", "原位翻译"))
                .child(b("chat", "智能动作"));
        }
        bar = bar
            .child(div().flex_1())
            .child(b("models", "模型"))
            .child(b("actions", "自定义动作"));
        let body = if self.ai.pending.is_some() {
            self.approval(cx)
        } else if matches!(self.page, Page::Actions | Page::Models) {
            self.center(cx)
        } else {
            h_flex()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .child(self.image(w, cx))
                .child(self.panel(cx))
        };
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if !s.focus.is_focused(w) {
                    return;
                }
                let key = e.keystroke.key.as_str();
                if s.ai.pending.is_some() {
                    if key == "escape" {
                        s.action("cancel", w, cx);
                    } else if key == "enter" && e.keystroke.modifiers.control && !e.is_held {
                        s.action("approve", w, cx);
                    }
                    return;
                }
                if key == "escape" && s.ai.job.is_some() {
                    s.action("cancel", w, cx);
                    return;
                }
                if key == "space" && s.page == Page::Translate {
                    s.ai.compare = true;
                    cx.notify();
                    return;
                }
                if key == "escape" {
                    w.remove_window();
                    return;
                }
                if s.ai.job.is_some() || s.busy {
                    return;
                }
                if !s.ai.only_settings
                    && e.keystroke.modifiers.control
                    && let Ok(n) = key.parse::<u8>()
                    && n > 0
                    && let Some(action) =
                        s.ai.book.actions.iter().find(|v| v.shortcut == n).cloned()
                {
                    s.choose_action(action, w, cx);
                    return;
                }
                if s.ai.only_settings {
                    return;
                }
                let id = match key {
                    "1" => "words",
                    "2" => "table",
                    "3" => "privacy",
                    "4" => "translate",
                    "5" => "chat",
                    "6" => "models",
                    "7" => "actions",
                    "c" if s.page == Page::Chat && e.keystroke.modifiers.control => "answer-copy",
                    "p" if s.page == Page::Translate => "copy-picture",
                    "c" if s.page == Page::Translate
                        && e.keystroke.modifiers.control
                        && s.ai.rendered.is_some() =>
                    {
                        "copy-picture"
                    }
                    "s" if s.page == Page::Chat && s.ai.job.is_some() => "cancel",
                    "enter" if e.keystroke.modifiers.control => match s.page {
                        Page::Table => "xlsx",
                        Page::Privacy => "mask-copy",
                        Page::Translate | Page::Chat => "send",
                        Page::Models => "test",
                        Page::Actions => "action-save",
                        _ => "copy",
                    },
                    _ => return,
                };
                s.action(id, w, cx)
            }))
            .on_key_up(cx.listener(|s, e: &KeyUpEvent, _, cx| {
                if e.keystroke.key == "space" {
                    s.ai.compare = false;
                    cx.notify()
                }
            }))
            .child(
                TitleBar::new().child(
                    h_flex()
                        .gap_2()
                        .child(Icon::new(Glyph::ScanText).text_color(theme.primary))
                        .child(div().font_semibold().child("选区助手"))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child("OxPin"),
                        ),
                ),
            )
            .when(self.ai.pending.is_none(), |el| el.child(bar))
            .child(body)
            .child(
                h_flex()
                    .flex_none()
                    .px_4()
                    .h(px(36.))
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .when(self.busy || self.ai.job.is_some(), |v| {
                        v.child(Spinner::new().small())
                    })
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(self.status.clone()),
                    )
                    .child(div().text_xs().text_color(theme.muted_foreground).child(
                        if self.ai.job.is_some() {
                            "模型处理中".to_owned()
                        } else if self.ai.total > 0 {
                            format!("会话 {} tokens", self.ai.total)
                        } else {
                            "本地处理".into()
                        },
                    )),
            )
    }
}
