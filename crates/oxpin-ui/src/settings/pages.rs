use super::*;
use gpui_kit::prelude::FluentBuilder;

#[cfg(target_os = "linux")]
fn portal_hint(desktop: &str) -> &'static str {
    for name in desktop.split(':') {
        if name.eq_ignore_ascii_case("GNOME") {
            return "选择屏幕，按回车后框选";
        }
        if name.eq_ignore_ascii_case("KDE") {
            return "移开授权窗口，截取后点保存";
        }
    }
    "框选、标注与分享"
}

fn row(title: &'static str, hint: &'static str, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .gap_4()
        .justify_between()
        .child(
            v_flex()
                .flex_1()
                .gap_1()
                .child(div().font_medium().child(title))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(hint),
                ),
        )
        .child(control)
}

impl SettingsWindow {
    fn item<E: IntoElement>(
        cx: &Context<Self>,
        keywords: &'static [&'static str],
        render: impl Fn(&Self, &Context<Self>) -> E + 'static,
    ) -> SettingItem {
        let view = cx.weak_entity();
        SettingItem::render(move |_, _, cx| {
            view.update(cx, |this, cx| render(this, cx).into_any_element())
                .unwrap_or_else(|_| div().into_any_element())
        })
        .keywords(keywords.iter().copied())
    }

    pub(super) fn pages(cx: &Context<Self>) -> [SettingPage; 6] {
        let quick = Self::item(
            cx,
            &["快速截图", "快捷键", "开始截图", "OCR", "提取文字"],
            |this, cx| {
                let events = this.events.clone();
                let text_events = this.events.clone();
                let icon = h_flex()
                    .justify_center()
                    .size(px(46.))
                    .rounded_lg()
                    .bg(cx.theme().sidebar_accent)
                    .text_color(cx.theme().sidebar_accent_foreground)
                    .child(Icon::new(Glyph::ScanLine).size(px(25.)));
                let hint = "框选、标注与分享";
                #[cfg(target_os = "linux")]
                let hint = if oxpin_capture::is_wayland() {
                    portal_hint(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
                } else {
                    hint
                };
                let detail = v_flex()
                    .flex_1()
                    .gap_1()
                    .child(theme::heading("截取屏幕"))
                    .child(
                        h_flex()
                            .gap_2()
                            .when(!oxpin_capture::is_wayland(), |el| {
                                el.child(Kbd::label(this.cfg().hotkey_capture))
                            })
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(hint),
                            ),
                    );
                let capture = Button::new("capture-now")
                    .primary()
                    .icon(Icon::new(Glyph::Camera))
                    .label("开始截图")
                    .on_click(move |_, _, _| {
                        let _ = events.try_send(UiEvent::Capture(Instant::now()));
                    });
                h_flex()
                    .gap_3()
                    .w_full()
                    .child(icon)
                    .child(detail)
                    .child(
                        Button::new("quick-ocr")
                            .outline()
                            .icon(Icon::new(Glyph::ScanText))
                            .label("提取文字")
                            .tooltip("框选后在本机识别并复制")
                            .on_click(move |_, _, _| {
                                let _ = text_events.try_send(UiEvent::CaptureText(Instant::now()));
                            }),
                    )
                    .child(capture)
                    .when(cfg!(target_os = "linux"), |el| {
                        el.child(
                            Button::new("quit-app")
                                .label("退出")
                                .on_click(|_, _, cx| cx.quit()),
                        )
                    })
            },
        );
        let startup = Self::item(cx, &["开机自启", "登录", "启动"], |this, cx| {
            let toggle = Switch::new("startup")
                .accessibility_label("开机自启")
                .checked(this.autostart)
                .on_change(cx.listener(|this, on: &bool, w, cx| {
                    this.change(w, cx, |cfg| cfg.run_after_boot = *on);
                }));
            row("开机自启", "登录后在后台运行", toggle, cx)
        });
        let copy = Self::item(cx, &["剪贴板", "保存后自动复制"], |this, cx| {
            let toggle = Switch::new("auto-copy")
                .accessibility_label("保存后自动复制")
                .checked(this.cfg().auto_copy_clipboard)
                .on_change(cx.listener(|this, on: &bool, w, cx| {
                    this.change(w, cx, |cfg| cfg.auto_copy_clipboard = *on);
                }));
            row("保存后自动复制", "同时将保存的图片复制到剪贴板", toggle, cx)
        });
        let reset = Self::item(cx, &["重置", "恢复默认设置"], |_, cx| {
            let button = Button::new("reset")
                .label("恢复默认")
                .icon(Icon::new(Glyph::RotateCcw))
                .on_click(cx.listener(|_, _, window, cx| {
                    let view = cx.weak_entity();
                    window.open_alert_dialog(cx, move |dialog, _, _| {
                        let view = view.clone();
                        let hint =
                            "将重置热键、外观和保存偏好，并关闭开机自启。已保存的图片不会被删除。";
                        dialog
                            .confirm()
                            .centered()
                            .title("恢复所有默认设置？")
                            .description(hint)
                            .ok_text("恢复默认")
                            .cancel_text("取消")
                            .on_ok(move |_, w, cx| {
                                view.update(cx, |this, cx| this.reset(w, cx))
                                    .unwrap_or(false)
                            })
                    });
                }));
            row("恢复默认设置", "保留已保存的图片和截图历史", button, cx)
        });
        let system = SettingPage::new("系统")
            .icon(Glyph::Settings2)
            .group(SettingGroup::new().title("快速开始").item(quick))
            .group(SettingGroup::new().title("常规").item(startup).item(copy))
            .group(SettingGroup::new().title("恢复设置").item(reset));

        let capture = SettingPage::new("截图")
            .icon(Glyph::ScanLine)
            .group(
                SettingGroup::new()
                    .title("快捷键与延迟")
                    .item(Self::item(
                        cx,
                        &["截图快捷键", "热键", "录制"],
                        |this, cx| {
                            if oxpin_capture::is_wayland() {
                                return row("Wayland 快捷键","在系统键盘设置中添加自定义命令",v_flex().gap_1()
                                    .child("截图    oxpin --capture")
                                    .child("识字    oxpin --ocr")
                                    .child("贴图    oxpin --pin"),cx);
                            }
                            let label = if this.recording {
                                "按下组合键…".to_owned()
                            } else {
                                this.cfg().hotkey_capture
                            };
                            row(
                                "截图快捷键",
                                "点击后按下新快捷键，Esc 取消",
                                Button::new("record")
                                    .icon(Icon::new(Glyph::Keyboard))
                                    .label(label)
                                    .selected(this.recording)
                                    .on_click(cx.listener(|this, _, w, cx| {
                                        this.recording = true;
                                        w.focus(&this.recorder, cx);
                                        cx.notify();
                                    })),
                                cx,
                            )
                        },
                    ))
                    .item(Self::item(
                        cx,
                        &["OCR", "文字识别", "文字提取", "提取文字"],
                        |this, cx| {
                            let events = this.events.clone();
                            let button = Button::new("ocr-now")
                                .icon(Icon::new(Glyph::ScanText))
                                .label("提取文字")
                                .on_click(move |_, _, _| {
                                    let _ = events.try_send(UiEvent::CaptureText(Instant::now()));
                                });
                            let hint = if oxpin_capture::is_wayland() {"通过桌面快捷键或右侧按钮直接框选识字"}else if this.deps.text_hotkey.is_some() {
                                "框选后在本机识别，自动复制文字"
                            } else {
                                "热键已占用，点击按钮或在截图时按 E"
                            };
                            let control = h_flex()
                                .gap_2()
                                .children(this.deps.text_hotkey.map(Kbd::label))
                                .child(button);
                            row("截图识字", hint, control, cx)
                        },
                    ))
                    .item(Self::item(cx, &["暂停","冲突","排除"],|this,cx|{
                       v_flex().gap_2().child("按应用暂停快捷键")
                         .child(div().text_sm().text_color(cx.theme().muted_foreground).child("填写进程名可暂停全部快捷键，等号后可指定按键。多个应用用分号分隔。"))
                         .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&this.exceptions))).child(
                          Button::new("apply-rules").label("应用").on_click(cx.listener(|this,_,w,cx|{
                            let value=this.exceptions.read(cx).value().trim().to_owned();
                            if !oxpin_system::hotkey::validate_rules(&value) {
                                w.push_notification(Notification::error("请检查进程名与按键，如 Code.exe=F1,F3"),cx);
                            } else if this.change(w,cx,|cfg|cfg.hotkey_exceptions=value){
                                w.push_notification(Notification::success("快捷键规则已更新"),cx);
                            }
                          }))))
                    }))
                    .item(Self::item(cx, &["AI","模型","翻译","智能动作"],|_,cx|{
                        row("AI 模型与动作","自定义服务、任务模型和个人动作。默认关闭联网请求",
                            Button::new("open-models").label("配置模型").on_click(cx.listener(|s,_,_,_|{
                                let _=s.events.try_send(crate::UiEvent::Models);
                            })),cx)
                    }))
                    .item(Self::item(cx, &["预加载","识字","OCR"],|this,cx|{
                        #[cfg(unix)]
                        {let _=this;row("离线识字",if cfg!(target_os="macos"){"使用 macOS Vision 在本机识别"}else{"使用 Tesseract 在本机识别中英文"},div(),cx)}
                        #[cfg(windows)]
                        {
                        let modes=[Some(false),None,Some(true)];
                        let current=this.cfg().idle_ocr;
                        let desc=match current {
                            None=>"启动后短暂预热，释放未使用的模型",
                            Some(true)=>"优先首次响应，模型会保留在内存中",
                            Some(false)=>"首次识字时加载，启动占用更低",
                        };
                        let group=ButtonGroup::new("ocr-load").outline()
                            .children(["按需","均衡","常驻"].into_iter().enumerate().map(|(i,name)|
                                Button::new(("ocr-level",i)).label(name).selected(modes[i]==current)))
                            .on_click(cx.listener(move |s,selected:&Vec<usize>,w,cx|{
                                if let Some(&i)=selected.first() {
                                    s.change(w,cx,|c|c.idle_ocr=modes[i]);
                                }
                            }));
                        row("识字加速",desc,group,cx)}
                    }))
                    .item(Self::item(cx, &["截图延迟", "定时"], |this, cx| {
                        const DELAYS: [u32; 4] = [0, 100, 300, 1000];
                        let delay = this.cfg().capture_delay_ms;
                        let group = ButtonGroup::new("delays")
                            .outline()
                            .children(
                                ["立即", "100 ms", "300 ms", "1 s"]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, text)| {
                                        Button::new(("delay", i))
                                            .label(text)
                                            .selected(delay == DELAYS[i])
                                    }),
                            )
                            .on_click(cx.listener(|this, selected: &Vec<usize>, w, cx| {
                                if let Some(&index) = selected.first() {
                                    this.change(w, cx, |cfg| cfg.capture_delay_ms = DELAYS[index]);
                                }
                            }));
                        row("截图延迟", "触发后等待再捕获画面", group, cx)
                    })),
            )
            .group(
                SettingGroup::new().title("操作速查").items(
                    [
                        ("切换控件和窗口", "滚轮 ↑ ↓"),
                        ("撤销标注", "Ctrl + Z"),
                        ("纵向长截图", "J"),
                        ("横向长截图", "Shift + J"),
                        ("条码与二维码", "Q"),
                        ("原位翻译", "F"),
                        ("智能动作与问答", "Y"),
                        ("识别表格", "G"),
                        ("隐私遮盖", "D"),
                        ("定位文字", "L"),
                        ("导出预览", "O"),
                        ("提取并编辑文字", "E"),
                        ("识别并复制文字", "Ctrl + Shift + C"),
                        ("复制选区", "Ctrl + C"),
                        ("保存图片", "Enter"),
                        ("取消截图", "Esc"),
                    ]
                    .map(|(name, key)| {
                        SettingItem::render(move |_, _, _| {
                            h_flex()
                                .w_full()
                                .justify_between()
                                .child(name)
                                .child(Kbd::label(key))
                        })
                        .keywords([name, key])
                    }),
                ),
            );

        let save = SettingPage::new("保存").icon(Glyph::FolderOpen).group(
            SettingGroup::new()
                .title("PNG 图片")
                .item(Self::item(
                    cx,
                    &["保存目录", "路径", "文件夹"],
                    |this, _| {
                        v_flex()
                            .gap_2()
                            .child("保存目录")
                            .child(Input::new(&this.dir))
                    },
                ))
                .item(Self::item(
                    cx,
                    &["文件名模板", "预览", "时间"],
                    |this, cx| {
                        let preview =
                            oxpin_config::render_filename(&this.template.read(cx).value());
                        v_flex()
                            .gap_2()
                            .child("文件名模板")
                            .child(Input::new(&this.template))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("预览  {preview}.png")),
                            )
                    },
                ))
                .item(Self::item(
                    cx,
                    &[
                        "应用保存设置",
                        "保存目录",
                        "文件名模板",
                        "路径",
                        "时间",
                        "文件夹",
                        "预览",
                    ],
                    |_, cx| {
                        h_flex().justify_end().child(
                            Button::new("apply")
                                .primary()
                                .label("应用保存设置")
                                .on_click(cx.listener(|this, _, w, cx| this.save_paths(w, cx))),
                        )
                    },
                )),
        );

        let appearance = SettingPage::new("外观").icon(Glyph::Palette).group(
            SettingGroup::new().title("主题模式").item(Self::item(
                cx,
                &["外观", "主题", "跟随系统", "浅色", "深色"],
                |this, cx| {
                    let active = this.cfg().appearance;
                    h_flex().gap_3().w_full().children(
                        [
                            (Appearance::System, Glyph::Monitor, "跟随系统"),
                            (Appearance::Light, Glyph::Sun, "浅色"),
                            (Appearance::Dark, Glyph::Moon, "深色"),
                        ]
                        .into_iter()
                        .map(|(mode, icon, label)| {
                            let dark = match mode {
                                Appearance::System => {
                                    gpui_kit::component::ThemeMode::from(cx.window_appearance())
                                        .is_dark()
                                }
                                Appearance::Dark => true,
                                Appearance::Light => false,
                            };
                            let surface = rgb(if dark { 0x20242c } else { 0xffffff });
                            let canvas = rgb(if dark { 0x151920 } else { 0xeff3f8 });
                            let preview = h_flex()
                                .w_full()
                                .h(px(52.))
                                .p_1()
                                .bg(surface)
                                .rounded_md()
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(div().w(px(27.)).h_full().p_1().child(
                                    div().w_full().h(px(5.)).bg(cx.theme().primary).rounded_sm(),
                                ))
                                .child(div().flex_1().h_full().bg(canvas).rounded_sm());
                            theme::choice(Button::new(label), mode == active, cx)
                                .accessibility_label(label)
                                .flex_1()
                                .min_w_0()
                                .h(px(108.))
                                .child(
                                    v_flex().w_full().gap_2().child(preview).child(
                                        h_flex()
                                            .w_full()
                                            .gap_2()
                                            .child(Icon::new(icon))
                                            .child(div().flex_1().child(label))
                                            .children(
                                                (mode == active).then(|| Icon::new(Glyph::Check)),
                                            ),
                                    ),
                                )
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.change(w, cx, |cfg| cfg.appearance = mode);
                                }))
                        }),
                    )
                },
            )),
        );
        let about = SettingPage::new("关于").icon(Glyph::Info).group(
            SettingGroup::new().item(
                SettingItem::render(|_, _, cx| {
                    v_flex()
                        .items_center()
                        .py_8()
                        .gap_3()
                        .child(
                            Icon::new(Glyph::ScanLine)
                                .size(px(48.))
                                .text_color(cx.theme().primary),
                        )
                        .child(div().text_2xl().font_semibold().child("OxPin"))
                        .child("截图、标注与快速分享")
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "版本 {}   ·   GPUI Kit 1.2.0",
                                    env!("CARGO_PKG_VERSION")
                                )),
                        )
                })
                .keywords(["OxPin", "版本", "关于"]),
            ),
        );
        let pin = SettingPage::new("贴图与操作")
            .icon(Glyph::Pin)
            .group(
                SettingGroup::new()
                    .title("桌面贴图")
                    .item(Self::item(
                        cx,
                        &["贴图", "F3", "剪贴板"],
                        |this, cx| {
                            let tx = this.events.clone();
                            let button = Button::new("clipboard-pin")
                                .icon(Icon::new(Glyph::Pin))
                                .label("贴到桌面")
                                .on_click(move |_, _, _| {
                                    let _ = tx.try_send(UiEvent::PinClipboard);
                                });
                            row(
                                "剪贴板贴图",
                                if this.deps.pin_hotkey {
                                    "图片、文字或 #RRGGBB 颜色"
                                } else {
                                    "F3 已占用，可使用右侧按钮或托盘菜单"
                                },
                                h_flex()
                                    .gap_2()
                                    .children(this.deps.pin_hotkey.then(|| Kbd::label("F3")))
                                    .child(button),
                                cx,
                            )
                        },
                    ))
                    .item(Self::item(
                        cx,
                        &["隐藏", "显示", "贴图"],
                        |this, cx| {
                            let tx = this.events.clone();
                            row(
                                "隐藏或显示全部贴图",
                                if this.deps.hide_hotkey {
                                    "快捷键 Ctrl + Shift + F3"
                                } else {
                                    "快捷键不可用，可从托盘操作"
                                },
                                Button::new("pin-toggle").label("切换显示").on_click(
                                    move |_, _, _| {
                                        let _ =
                                            tx.try_send(UiEvent::Pins(crate::PinCommand::Toggle));
                                    },
                                ),
                                cx,
                            )
                        },
                    ))
                    .item(Self::item(cx, &["隐藏", "排除"], |this, cx| {
                        row(
                            "截图时隐藏贴图",
                            "结束截图后恢复之前的显示状态",
                            Switch::new("hide-pins")
                                .accessibility_label("截图时隐藏贴图")
                                .checked(this.cfg().hide_pins_on_capture)
                                .on_change(cx.listener(|this, on: &bool, w, cx| {
                                    this.change(w, cx, |c| c.hide_pins_on_capture = *on);
                                })),
                            cx,
                        )
                    })),
            )
            .group(
                SettingGroup::new()
                    .title("精确选取")
                    .item(Self::item(cx, &["放大镜", "取色"], |this, cx| {
                        row(
                            "像素放大镜",
                            "悬停或框选时显示 · C 复制 HEX，I 开启取色",
                            Switch::new("lens")
                                .accessibility_label("像素放大镜")
                                .checked(this.cfg().magnifier)
                                .on_change(cx.listener(|this, on: &bool, w, cx| {
                                    this.change(w, cx, |c| c.magnifier = *on);
                                })),
                            cx,
                        )
                    }))
                    .item(Self::item(
                        cx,
                        &["选区", "快捷键", "标注"],
                        |_, cx| {
                            row(
                                "移动与微调",
                                "空格拖动 · 方向键微调 · 点击尺寸输入宽高",
                                Kbd::label("R 恢复选区"),
                                cx,
                            )
                        },
                    ))
                    .item(Self::item(cx, &["贴图", "穿透", "操作"], |_, cx| {
                        row(
                            "贴图操作",
                            "滚轮缩放 · Ctrl + 滚轮调透明度 · T 穿透，托盘可解除",
                            Kbd::label("Space 标注"),
                            cx,
                        )
                    })),
            );
        [system, capture, pin, save, appearance, about]
    }
}
