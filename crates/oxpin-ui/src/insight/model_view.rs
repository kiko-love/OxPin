use super::assistant::{PRESETS, ROUTES};
use super::*;
use crate::theme;
use gpui_kit::prelude::FluentBuilder;
use oxpin_ai::{Action, Model};

impl Desk {
    fn hint(&self, text: impl Into<SharedString>, cx: &App) -> Div {
        div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(text.into())
    }
    pub(super) fn center(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme();
        let b = |id, text| self.button(id, text, cx);
        let a = &self.ai;
        let models = self.page == Page::Models;
        let name = if models {
            "模型服务"
        } else {
            "我的动作"
        };
        let mut rail = v_flex()
            .w(px(217.))
            .flex_none()
            .p_3()
            .gap_3()
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border)
            .child(
                h_flex()
                    .justify_between()
                    .child(theme::heading(name))
                    .child(if models {
                        b("model-new", "新增")
                    } else {
                        b("action-new", "新增")
                    }),
            );
        let item = |icon: Glyph, name: String, active: bool| {
            h_flex()
                .gap_2()
                .w_full()
                .text_color(if active {
                    t.sidebar_accent_foreground
                } else {
                    t.foreground
                })
                .child(Icon::new(icon).size(px(15.)))
                .child(div().min_w_0().flex_1().truncate().child(name))
                .when(active, |v| v.child(Icon::new(Glyph::Check).small()))
        };
        let mut list = v_flex().gap_1();
        if models {
            for (i, m) in a.book.models.iter().enumerate() {
                let p = m.clone();
                list = list.child(
                    Button::new(("model", i))
                        .w_full()
                        .ghost()
                        .selected(a.profile == Some(i))
                        .tooltip(m.name.clone())
                        .child(item(
                            if m.local() {
                                Glyph::Monitor
                            } else {
                                Glyph::Globe
                            },
                            m.name.clone(),
                            a.profile == Some(i),
                        ))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.ai.load_model(Some(i), p.clone(), w, cx);
                            cx.notify()
                        })),
                )
            }
            let mut previous_local = None;
            for (i, (name, base)) in PRESETS.into_iter().enumerate() {
                let preset = Model {
                    name: name.into(),
                    base: base.into(),
                    anthropic: name == "Claude",
                    ..Default::default()
                };
                let local = preset.local();
                if previous_local.replace(local) != Some(local) {
                    list = list.child(div().mt_3().ml_2().child(self.hint(
                        if local {
                            "本机服务"
                        } else {
                            "在线服务"
                        },
                        cx,
                    )));
                }
                list = list.child(
                    Button::new(("preset", i))
                        .small()
                        .ghost()
                        .w_full()
                        .h(px(30.))
                        .child(item(
                            if local { Glyph::Monitor } else { Glyph::Globe },
                            name.to_owned(),
                            false,
                        ))
                        .tooltip(format!("填入 {name} 服务地址"))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.ai.load_model(None, preset.clone(), w, cx);
                            cx.notify()
                        })),
                );
            }
        } else {
            for (i, act) in a.book.actions.iter().enumerate() {
                let p = act.clone();
                list = list.child(
                    Button::new(("action", i))
                        .w_full()
                        .ghost()
                        .selected(a.action_index == Some(i))
                        .tooltip(act.name.clone())
                        .child(item(
                            Glyph::Zap,
                            act.name.clone(),
                            a.action_index == Some(i),
                        ))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.ai.load_action(Some(i), p.clone(), w, cx);
                            cx.notify()
                        })),
                )
            }
            list = list.child(div().mt_4().mb_1().child(self.hint("从模板开始", cx)));
            for (i, act) in oxpin_ai::recommendations("").into_iter().enumerate() {
                list = list.child(
                    Button::new(("template", i))
                        .small()
                        .ghost()
                        .w_full()
                        .h(px(30.))
                        .child(item(Glyph::FileText, act.name.clone(), false))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.ai.load_action(None, act.clone(), w, cx);
                            cx.notify()
                        })),
                );
            }
        }
        rail = rail.child(
            div()
                .id("model-list")
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .child(list),
        );
        let labeled = |label: &'static str, input: &Entity<InputState>| {
            h_flex()
                .gap_2()
                .child(div().w(px(88.)).text_sm().child(label))
                .child(div().flex_1().min_w_0().child(Input::new(input)))
        };
        let mut form = v_flex().gap_3().p_6().w_full().max_w(px(820.));
        if models {
            form = form
                .child(
                    h_flex()
                        .justify_between()
                        .child(theme::heading(if a.profile.is_some() {
                            "编辑模型"
                        } else {
                            "添加模型"
                        }))
                        .child(b(
                            "local",
                            if a.book.only_local {
                                "仅限本机 ✓"
                            } else {
                                "允许在线服务"
                            },
                        )),
                )
                .child(self.hint(
                    "从左侧选择服务自动填入地址，或填写兼容接口。发送内容前会请你确认。",
                    cx,
                ))
                .child(labeled("配置名称", &a.name))
                .child(labeled("API 地址", &a.base))
                .child(labeled("模型 ID", &a.model))
                .child(labeled("密钥", &a.key))
                .child(self.hint(
                    "密钥存于 Windows 凭据管理器。修改名称、地址或模型后需重新填写。",
                    cx,
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .child(b(
                            "protocol",
                            if a.anthropic {
                                "Claude 原生"
                            } else {
                                "OpenAI 兼容"
                            },
                        ))
                        .child(b(
                            "vision",
                            if a.vision {
                                "图片已开启"
                            } else {
                                "仅文字"
                            },
                        ))
                        .child(b(
                            "plain",
                            if a.plain {
                                "普通响应"
                            } else {
                                "流式响应"
                            },
                        )),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .justify_end()
                        .when(a.profile.is_some(), |row| {
                            row.child(b("forget", "移除密钥"))
                                .child(b("model-remove", "移除配置"))
                        })
                        .child(div().flex_1())
                        .child(b("test", "测试连接"))
                        .child(b("model-save", "保存配置")),
                )
                .child(
                    div()
                        .mt_2()
                        .pt_3()
                        .border_t_1()
                        .border_color(t.border)
                        .font_semibold()
                        .child("按任务选择模型"),
                )
                .child(self.hint("点名称切换已保存的模型。默认使用列表中的第一个配置。", cx));
            for (i, (k, title)) in ROUTES.into_iter().enumerate() {
                let label = a.book.routes.get(k).map_or("跟随默认", String::as_str);
                let label = if k == "default" && !a.book.routes.contains_key(k) {
                    "列表首项"
                } else {
                    label
                };
                form = form.child(
                    h_flex().justify_between().child(title).child(
                        Button::new(("route", i))
                            .small()
                            .label(format!("{label}    ⇄"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.status =
                                    s.ai.cycle(k)
                                        .map_or_else(|e| e, |_| "已更新任务模型".into());
                                cx.notify()
                            })),
                    ),
                )
            }
        } else {
            let model = if a.action_model.is_empty() {
                "跟随默认"
            } else {
                a.action_model.as_str()
            };
            form=form.child(theme::heading("自定义智能动作"))
                .child(self.hint("仅处理你指定的输入。动作无法执行系统命令，也不能自行获取密钥。",cx))
                .child(labeled("动作名称",&a.title))
                .child(h_flex().gap_2().child(self.hint("助手内快捷键   Ctrl +",cx)).child(div().w(px(68.)).child(Input::new(&a.shortcut))).child(self.hint("可留空",cx)))
                .child(div().font_semibold().child("提示词"))
                .child(Textarea::new(&a.prompt).h(px(110.)))
                .child(self.hint("{{text}} 识字结果    {{selection}} 选中文字    {{image}} 完整选区图片",cx))
                .child(self.hint("{{language}} 原语言    {{target_language}} 目标语言    {{instruction}} 临时要求",cx))
                .child(h_flex().gap_2().child(b("action-model","切换模型")).child(self.hint(model.to_string(),cx)).child(b("action-output",a.output.label())))
                .child(h_flex().gap_1().justify_end().child(b("import","粘贴 JSON")).child(b("export","复制 JSON")).when(a.action_index.is_some(), |row| row.child(b("action-remove","移除"))).child(b("action-save","保存动作")));
        }
        h_flex()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .child(rail)
            .child(
                div()
                    .id("model-form")
                    .flex_1()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(form),
            )
    }

    pub(super) fn approval(&self, cx: &Context<Self>) -> Div {
        let Some(req) = &self.ai.pending else {
            return div();
        };
        let theme = cx.theme();
        let names = format!("{}    /    {}", req.model.name, req.model.model);
        let dest = req
            .model
            .endpoint()
            .map(|u| u.to_string())
            .unwrap_or_default();
        let mut text = req
            .history
            .iter()
            .map(|(q, a)| format!("用户   {q}\n助手   {a}\n"))
            .collect::<Vec<_>>()
            .join("\n");
        text.push_str(&req.prompt);
        let place = if req.model.local() {
            "本机地址"
        } else {
            "远程地址"
        };
        let info = format!(
            "{} 张图片   ·   {} 轮历史   ·   {} 字",
            req.images.len(),
            req.history.len(),
            text.chars().count()
        );
        let mut preview = v_flex().gap_3().p_4().child(div().text_sm().child(text));
        for (i, f) in req.images.iter().enumerate() {
            preview = preview
                .child(self.hint(
                    format!("附件 {}　{} × {} 像素", i + 1, f.width, f.height),
                    cx,
                ))
                .child(
                    img(if i == 0 {
                        self.original.clone()
                    } else {
                        self.ai.extras[i - 1].preview.clone()
                    })
                    .h(px(138.))
                    .w_full()
                    .object_fit(ObjectFit::Contain),
                );
        }
        v_flex()
            .mx_6()
            .my_3()
            .gap_3()
            .flex_1()
            .min_h_0()
            .child(
                h_flex()
                    .gap_2()
                    .child(theme::mark(Glyph::Shield, cx))
                    .child(theme::heading("确认发送内容"))
                    .child(theme::badge(place, cx)),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(div().font_semibold().min_w_0().truncate().child(names))
                    .child(self.hint(info, cx)),
            )
            .child(self.hint(dest, cx))
            .child(
                div()
                    .id("payload")
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.muted)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(preview),
            )
            .child(
                h_flex()
                    .justify_between()
                    .child(self.hint("请核对隐私信息。发送可能产生服务费用。", cx))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(self.button("cancel", "取消", cx))
                            .child(self.button("approve", "确认发送", cx)),
                    ),
            )
    }

    pub(super) fn translation(&self, cx: &Context<Self>) -> Div {
        let a = &self.ai;
        let b = |id, text| self.button(id, text, cx);
        let mut panel =
            v_flex()
                .w(px(384.))
                .flex_none()
                .p_4()
                .gap_2()
                .min_h_0()
                .child(
                    h_flex()
                        .justify_between()
                        .child(h_flex().gap_2().child(theme::heading("原位翻译")).child(
                            theme::badge(
                                if self.picked.is_empty() {
                                    format!("全部 {} 段", self.blocks.len())
                                } else {
                                    format!("已选 {} 段", self.picked.len())
                                },
                                cx,
                            ),
                        ))
                        .child(b("all", "恢复全部")),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .child(self.hint("译为", cx))
                        .child(div().flex_1().child(Input::new(&a.target)))
                        .child(b("save-language", "记住设置")),
                )
                .child(Input::new(&a.glossary));
        let mut rows = v_flex().gap_2();
        for (i, block) in self.blocks.iter().enumerate() {
            let selected = self.picked.contains(&i);
            let area = block.area;
            let accent = cx.theme().primary;
            let mut row = v_flex()
                .id(("pair", i))
                .px_3()
                .py_2()
                .cursor_pointer()
                .hover(move |s| s.border_color(accent))
                .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                    s.hover = over.then_some(area);
                    cx.notify();
                }))
                .gap_1()
                .rounded_md()
                .border_1()
                .border_color(if selected || a.editing == Some(i) {
                    cx.theme().primary
                } else {
                    cx.theme().border
                })
                .when(selected || a.editing == Some(i), |row| {
                    row.bg(cx.theme().sidebar_accent)
                })
                .child(self.hint(block.text.clone(), cx));
            if let Some(value) = a.lines.get(&i) {
                row = row
                    .child(
                        h_flex()
                            .gap_2()
                            .items_start()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_semibold()
                                    .child(value.clone()),
                            )
                            .child(
                                Icon::new(Glyph::Pencil)
                                    .small()
                                    .text_color(cx.theme().muted_foreground),
                            ),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.ai.editing = Some(i);
                        let value = s.ai.lines[&i].clone();
                        s.ai.edit.update(cx, |e, cx| {
                            e.set_value(value, w, cx);
                            e.focus(w, cx)
                        });
                        cx.notify()
                    }));
            } else {
                row = row.on_click(cx.listener(move |s, _, w, cx| s.pick(i, w, cx)));
            }
            rows = rows.child(row);
        }
        panel = panel.child(
            div()
                .id("pairs")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(rows),
        );
        if a.editing.is_some() {
            panel = panel.child(
                h_flex()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(Input::new(&a.edit)))
                    .child(b("update-line", "应用")),
            );
        }
        if a.rendered.is_some() {
            panel = panel.child(
                h_flex()
                    .gap_1()
                    .child(b("copy-lines", "复制译文"))
                    .child(b("pin-lines", "贴回原位"))
                    .child(b("save-lines", "导出"))
                    .child(div().flex_1())
                    .child(b("copy-picture", "复制译图")),
            );
        }
        panel
            .child(self.hint(
                if a.rendered.is_some() {
                    "在左图点选文字，可只重译选中的段落。"
                } else {
                    "点选文字段落，未选择时翻译全部。"
                },
                cx,
            ))
            .child(self.send_bar(
                if self.picked.is_empty() {
                    if a.rendered.is_some() {
                        "重新翻译"
                    } else {
                        "翻译全部"
                    }
                } else {
                    "翻译所选"
                },
                cx,
            ))
    }

    fn send_bar(&self, label: &'static str, cx: &Context<Self>) -> Div {
        let a = &self.ai;
        if a.job.is_none() && a.book.models.is_empty() {
            return h_flex()
                .gap_2()
                .justify_between()
                .child(self.hint("先连接本机或在线模型", cx))
                .child(self.button("models", "配置模型", cx));
        }
        let name = self
            .active_model()
            .map_or_else(|_| "选择模型".into(), |m| m.name);
        h_flex()
            .justify_between()
            .gap_2()
            .child(
                Button::new("current-model")
                    .ghost()
                    .small()
                    .h(px(30.))
                    .tooltip(name.clone())
                    .child(
                        h_flex()
                            .gap_1()
                            .child(Icon::new(Glyph::Settings2).small())
                            .child(div().max_w(px(126.)).truncate().child(name))
                            .child(Icon::new(Glyph::ChevronDown).small()),
                    )
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.action(
                            if s.ai.book.models.is_empty()
                                || s.page == Page::Translate
                                || s.ai
                                    .picked_action
                                    .as_ref()
                                    .is_some_and(|a| !a.model.is_empty())
                            {
                                "models"
                            } else {
                                "choose-model"
                            },
                            w,
                            cx,
                        )
                    })),
            )
            .child(if a.job.is_some() {
                self.button("cancel", "停止", cx)
            } else {
                self.button("send", label, cx)
            })
    }
    pub fn choose_action(&mut self, a: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.ai.send_image = a.image();
        self.ai.extras.clear();
        self.ai.picked_action = Some(a);
        self.page = Page::Chat;
        w.focus(&self.focus, cx);
        cx.notify();
    }
    pub(super) fn conversation(&self, cx: &Context<Self>) -> Div {
        let a = &self.ai;
        let b = |id, text| self.button(id, text, cx);
        let t = cx.theme();
        let mut list = h_flex().flex_wrap().items_start().gap(px(6.));
        for (i, act) in a.book.actions.iter().chain(&a.suggestions).enumerate() {
            let active = a.picked_action.as_ref() == Some(act);
            let compact = !a.book.actions.is_empty();
            let suggestion = i >= a.book.actions.len();
            if i == 0 || i == a.book.actions.len() {
                let section = if i < a.book.actions.len() {
                    "我的动作"
                } else {
                    "建议操作"
                };
                list = list.child(div().w_full().mt_1().child(self.hint(section, cx)));
            }
            let glyph = if i < a.book.actions.len() {
                Glyph::Zap
            } else if act.name.contains("代码") || act.name.contains("报错") {
                Glyph::Braces
            } else if act.name.contains("数据") {
                Glyph::Grid2x2
            } else if act.name.contains("待办") {
                Glyph::ListChecks
            } else if act.name.contains("回复") {
                Glyph::MessageSquare
            } else if act.name.contains("公式") {
                Glyph::Hash
            } else {
                Glyph::FileText
            };
            let label = if act.shortcut == 0 {
                act.name.clone()
            } else {
                format!("{}     Ctrl + {}", act.name, act.shortcut)
            };
            let action = act.clone();
            list = list.child(
                theme::choice(Button::new(("run", i)), active, cx)
                    .small()
                    .justify_start()
                    .w(relative(if compact && suggestion { 0.32 } else { 0.49 }))
                    .h(px(if compact { 32. } else { 38. }))
                    .overflow_hidden()
                    .when(act.name.chars().count() > 6, |b| b.tooltip(label.clone()))
                    .accessibility_label(label)
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .child(Icon::new(glyph).size(px(16.)).text_color(
                                if active || i < a.book.actions.len() {
                                    t.sidebar_accent_foreground
                                } else {
                                    t.muted_foreground
                                },
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(13.))
                                    .child(act.name.clone()),
                            )
                            .when(act.shortcut > 0, |row| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(t.muted_foreground)
                                        .child(format!("Ctrl+{}", act.shortcut)),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if active {
                            s.ai.picked_action = None;
                            s.ai.send_image = false;
                            s.ai.extras.clear();
                            cx.notify()
                        } else {
                            s.choose_action(action.clone(), w, cx)
                        }
                    })),
            );
        }
        let mut panel = v_flex()
            .w(px(384.))
            .flex_none()
            .p_4()
            .gap_2()
            .min_h_0()
            .child(
                h_flex()
                    .justify_between()
                    .child(theme::heading(
                        a.picked_action
                            .as_ref()
                            .map_or("截图问答".to_owned(), |v| v.name.clone()),
                    ))
                    .child(b("reset-chat", "新会话")),
            );
        if a.answer.is_empty() {
            panel = panel
                .child(self.hint(
                    if a.picked_action.is_some() {
                        "再次点击可取消选择。发送前可核对内容。"
                    } else {
                        "选择一个动作，或在下方直接提问。"
                    },
                    cx,
                ))
                .child(
                    div()
                        .id("recommend")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(list),
                );
        } else {
            let mut thread = v_flex().gap_2();
            for (i, (q, answer)) in a.history.iter().enumerate() {
                let question = q.lines().next().unwrap_or("问答").to_owned();
                thread = thread.child(div().text_sm().font_semibold().child(question));
                if i + 1 != a.history.len() || answer != &a.answer {
                    thread = thread.child(self.hint(answer.clone(), cx));
                }
            }
            if !a.history.is_empty() {
                panel = panel.child(
                    div()
                        .id("history")
                        .max_h(px(65.))
                        .overflow_y_scroll()
                        .child(thread),
                );
            }
            panel = panel
                .child(
                    div().flex_1().min_h_0().child(
                        Textarea::new(&a.result)
                            .readonly(a.job.is_some())
                            .h(relative(1.)),
                    ),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .child(b("answer-copy", "复制"))
                        .child(b("answer-code", "代码"))
                        .child(b("answer-pin", "贴图"))
                        .child(b("answer-md", "MD"))
                        .child(b("answer-json", "JSON")),
                );
        }
        if !self.risks.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(t.sidebar_accent_foreground)
                    .child("检测到敏感内容，建议先遮盖再发送。"),
            )
        }
        panel
            .child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(t.border)
                    .child(Textarea::new(&a.question).h(px(62.))),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(b(
                        "send-image",
                        if a.send_image {
                            "附原图 ✓"
                        } else {
                            "仅文字"
                        },
                    ))
                    .child(b("attach", "剪贴板图片"))
                    .child(div().flex_1())
                    .child(b("actions", "编辑动作")),
            )
            .child(self.send_bar("核对并发送", cx))
    }
    pub fn proposed(&self, cx: &Context<Self>) -> Div {
        let mut rows = v_flex().gap_2();
        let mut count = 0;
        if let Some(values) = &self.ai.sheet_proposal {
            for (i, r) in values.iter().enumerate() {
                for (j, v) in r.iter().enumerate() {
                    let Some(c) = self.table.rows.get(i).and_then(|row| row.get(j)) else {
                        continue;
                    };
                    if &c.value == v {
                        continue;
                    }
                    count += 1;
                    rows = rows.child(
                        div()
                            .rounded_md()
                            .p_2()
                            .bg(cx.theme().muted)
                            .child(
                                self.hint(format!("{} 行 {} 列    {}", i + 1, j + 1, c.value), cx),
                            )
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(div().flex_1().child(v.clone()))
                                    .child(
                                        Button::new(("accept", i * 128 + j))
                                            .small()
                                            .label("采纳")
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                if let Some(p) = &s.ai.sheet_proposal {
                                                    s.table.rows[i][j].value.clone_from(&p[i][j]);
                                                    s.cell = None;
                                                    cx.notify()
                                                }
                                            })),
                                    ),
                            ),
                    );
                }
            }
        }
        v_flex()
            .w(px(384.))
            .min_h_0()
            .gap_3()
            .p_4()
            .child(format!("校对建议    {count} 处"))
            .child(self.hint("保留原数字、编号和空单元格。其余改动需要逐项采纳。", cx))
            .child(
                div()
                    .id("suggestions")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(rows),
            )
            .child(self.button("reject-sheet", "返回表格并放弃未采纳项", cx))
    }
}
