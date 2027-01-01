//! 设置页由 Kit 管理导航、搜索、焦点和输入法。系统操作通过宿主注入。
mod pages;

use crate::{UiEvent, theme};
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Icon, Selectable, StyledExt, TitleBar, WindowExt,
        button::{Button, ButtonGroup, ButtonVariants},
        group_box::GroupBoxVariant,
        h_flex,
        input::{Input, InputEvent, InputState},
        kbd::Kbd,
        notification::Notification,
        setting::{SettingGroup, SettingItem, SettingPage, Settings},
        switch::Switch,
        v_flex,
    },
    *,
};
use oxpin_config::{Appearance, Config};
use std::{
    rc::Rc,
    sync::{Arc, RwLock},
    time::Instant,
};

type Register = Box<dyn Fn(&str) -> Result<(), String>>;
type Rules = Box<dyn Fn(&str, &str) -> Result<(), String>>;
pub struct SettingsDeps {
    pub apply_rules: Rules,
    pub pin_hotkey: bool,
    pub hide_hotkey: bool,
    pub text_hotkey: Option<&'static str>,
    pub register: Register,
    pub autostart_enabled: fn() -> Result<bool, String>,
    pub autostart_set: fn(bool) -> Result<(), String>,
}

pub struct SettingsWindow {
    config: Arc<RwLock<Config>>,
    deps: Rc<SettingsDeps>,
    events: async_channel::Sender<UiEvent>,
    dir: Entity<InputState>,
    exceptions: Entity<InputState>,
    template: Entity<InputState>,
    recorder: FocusHandle,
    recording: bool,
    autostart: bool,
}

impl SettingsWindow {
    pub fn options(cx: &App) -> WindowOptions {
        let mut titlebar = TitleBar::title_bar_options();
        titlebar.title = Some("OxPin 设置".into());
        WindowOptions {
            titlebar: Some(titlebar),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(906.), px(634.)),
                cx,
            ))),
            window_min_size: Some(size(px(720.), px(500.))),
            ..TitleBar::window_options()
        }
    }

    pub fn new(
        config: Arc<RwLock<Config>>,
        deps: Rc<SettingsDeps>,
        events: async_channel::Sender<UiEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(target_os = "linux")]
        {
            // There is no tray on X11. Keep a taskbar entry for settings and Exit.
            window.on_window_should_close(cx, |w, _| {
                w.minimize_window();
                false
            });
            if std::env::args().any(|arg| arg == "--background") {
                window.on_next_frame(|w, _| w.minimize_window());
            }
        }
        let cfg = config.read().unwrap_or_else(|p| p.into_inner()).clone();
        let dir = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("默认使用「图片 \\ OxPin」")
                .default_value(
                    cfg.save_dir
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                )
        });
        let exceptions = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Code.exe=F1,F3; game.exe")
                .default_value(cfg.hotkey_exceptions)
        });
        let template =
            cx.new(|cx| InputState::new(window, cx).default_value(cfg.save_filename_template));
        cx.subscribe_in(&template, window, |_, _, _: &InputEvent, _, cx| cx.notify())
            .detach();
        let recorder = cx.focus_handle();
        cx.on_blur(&recorder, window, |this, _, cx| {
            this.recording = false;
            cx.notify()
        })
        .detach();
        cx.observe_window_appearance(window, |this, _, cx| {
            if this.cfg().appearance == Appearance::System {
                theme::apply(Appearance::System, cx);
            }
        })
        .detach();
        let autostart = (deps.autostart_enabled)().unwrap_or(false);
        Self {
            config,
            deps,
            events,
            dir,
            template,
            exceptions,
            recorder,
            autostart,
            recording: false,
        }
    }

    fn cfg(&self) -> Config {
        self.config
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// 系统操作或写盘失败时回滚，保持控件、全局注册与文件一致。
    fn commit(
        &mut self,
        mut next: Config,
        resetting: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let old = self.cfg();
        let mut hotkey_changed = old.hotkey_capture != next.hotkey_capture;
        let startup_changed = self.autostart != next.run_after_boot;
        if hotkey_changed && let Err(err) = (self.deps.register)(&next.hotkey_capture) {
            if !resetting {
                window.push_notification(Notification::error(format!("快捷键不可用 · {err}")), cx);
                return false;
            }
            next.hotkey_capture.clone_from(&old.hotkey_capture);
            hotkey_changed = false;
        }
        let result = (|| {
            if startup_changed {
                (self.deps.autostart_set)(next.run_after_boot)?;
            }
            if let Err(err) = oxpin_config::save(&next) {
                if startup_changed {
                    (self.deps.autostart_set)(self.autostart)?;
                }
                return Err(err.to_string());
            }
            Ok(())
        })();
        if let Err(err) = result {
            if hotkey_changed && let Err(rollback) = (self.deps.register)(&old.hotkey_capture) {
                window.push_notification(Notification::error(rollback), cx);
            }
            window.push_notification(Notification::error(format!("设置未保存 · {err}")), cx);
            return false;
        }
        self.autostart = next.run_after_boot;
        if old.appearance != next.appearance {
            theme::apply(next.appearance, cx);
        }
        *self.config.write().unwrap_or_else(|p| p.into_inner()) = next;
        cx.notify();
        true
    }

    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Config),
    ) -> bool {
        let mut cfg = self.cfg();
        cfg.run_after_boot = self.autostart;
        edit(&mut cfg);
        self.commit(cfg, false, window, cx)
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recording || !self.recorder.is_focused(window) {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        let k = &event.keystroke;
        let key = k.key.as_str();
        if matches!(key, "control" | "alt" | "shift" | "platform" | "function") {
            return;
        }
        self.recording = false;
        cx.notify();
        if key == "escape" {
            return;
        }
        let mut spec = String::new();
        for (down, modifier) in [
            (k.modifiers.control, "Ctrl+"),
            (k.modifiers.alt, "Alt+"),
            (k.modifiers.shift, "Shift+"),
            (
                k.modifiers.platform,
                if cfg!(target_os = "macos") {
                    "Cmd+"
                } else if cfg!(target_os = "linux") {
                    "Super+"
                } else {
                    "Win+"
                },
            ),
        ] {
            if down {
                spec.push_str(modifier);
            }
        }
        spec.push_str(&key.to_ascii_uppercase());
        self.change(window, cx, |cfg| cfg.hotkey_capture = spec);
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let defaults = Config::default();
        if !self.commit(defaults.clone(), true, window, cx) {
            return false;
        }
        self.dir
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.exceptions
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.template.update(cx, |input, cx| {
            input.set_value(defaults.save_filename_template, window, cx)
        });
        let hotkey = self.cfg().hotkey_capture;
        if hotkey == defaults.hotkey_capture {
            window.push_notification(Notification::success("已恢复默认设置"), cx);
        } else {
            window.push_notification(
                Notification::warning(format!("设置已恢复。默认热键不可用，保留 {hotkey}")),
                cx,
            );
        }
        true
    }

    fn save_paths(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self.dir.read(cx).value().trim().to_owned();
        let template = self.template.read(cx).value().trim().to_owned();
        if template.is_empty() || template.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        {
            window.push_notification(
                Notification::error("请输入有效的文件名模板，不要包含路径或特殊符号"),
                cx,
            );
            return;
        }
        if self.change(window, cx, |cfg| {
            cfg.save_dir = (!dir.is_empty()).then(|| dir.into());
            cfg.save_filename_template = template;
        }) {
            window.push_notification(Notification::success("保存设置已应用"), cx);
        }
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Settings::new("oxpin-settings")
            .header_style(&StyleRefinement::default().text_size(px(16.)).px_5())
            .sidebar_width(px(204.))
            .sidebar_size_range(px(178.)..px(272.))
            .with_group_variant(GroupBoxVariant::Outline)
            .pages(Self::pages(cx));
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .track_focus(&self.recorder)
            .on_key_down(cx.listener(Self::on_key))
            .child(crate::theme::title("设置", cx))
            .child(div().flex_1().min_h_0().child(settings))
    }
}
