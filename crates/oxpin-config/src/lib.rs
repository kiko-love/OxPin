//! OxPin 配置模型、JSON 持久化与截图文件名。

use std::path::{Path, PathBuf};

use jiff::ZonedDateTime;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    /// 界面语言（BCP-47）。
    pub language: String,
    pub appearance: Appearance,
    /// 开机自启。
    pub run_after_boot: bool,
    /// 截图全局快捷键，如 `"F1"`、`"Ctrl+Shift+A"`。
    pub hotkey_capture: String,
    pub hotkey_exceptions: String,
    /// 兼容旧版显式开关，缺省时短暂预热后释放未使用的模型。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle_ocr: Option<bool>,
    /// 触发截图到冻结画面的延迟（毫秒）。
    pub capture_delay_ms: u32,
    /// 保存目录；`None` 时使用 `图片\OxPin`。
    pub save_dir: Option<PathBuf>,
    /// 文件名模板，`$yyyy-MM-dd_HH-mm-ss$` 会被替换为当前时间。
    pub save_filename_template: String,
    /// 保存后自动复制到剪贴板。
    pub auto_copy_clipboard: bool,
    pub hide_pins_on_capture: bool,
    pub magnifier: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: "zh-CN".into(),
            appearance: Appearance::System,
            run_after_boot: false,
            hotkey_capture: "F1".into(),
            hotkey_exceptions: String::new(),
            idle_ocr: None,
            capture_delay_ms: 0,
            save_dir: None,
            save_filename_template: "OxPin_$yyyy-MM-dd_HH-mm-ss$".into(),
            auto_copy_clipboard: true,
            hide_pins_on_capture: true,
            magnifier: true,
        }
    }
}

/// 配置文件路径：`%APPDATA%\OxPin\config.json`。
pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("OxPin").join("config.json"))
}

/// 加载配置；文件缺失或损坏时返回默认配置（`false` 表示未从磁盘加载）。
pub fn load_or_default() -> (Config, bool) {
    let Some(path) = config_path() else {
        return (Config::default(), false);
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return (Config::default(), false);
    };
    match parse_config(&text) {
        Ok(config) => (config, true),
        Err(err) => {
            eprintln!("[oxpin] 配置解析失败（{}），使用默认配置", err);
            (Config::default(), false)
        }
    }
}

fn parse_config(text: &str) -> serde_json::Result<Config> {
    // Windows 文本编辑器可能写入 UTF-8 BOM。
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))
}

/// 保存配置到磁盘，返回写入路径。
pub fn save(config: &Config) -> std::io::Result<PathBuf> {
    let path = config_path().unwrap_or_else(|| PathBuf::from("OxPin-config.json"));
    write_json(&path, config)?;
    Ok(path)
}

fn write_json(path: &Path, config: &Config) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(config).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

/// 渲染文件名模板。当前支持 `$yyyy-MM-dd_HH-mm-ss$`；
/// 未知占位符原样保留，避免静默产生意外文件名。
pub fn render_filename(template: &str) -> String {
    template.replace(
        "$yyyy-MM-dd_HH-mm-ss$",
        &ZonedDateTime::now()
            .strftime("%Y-%m-%d_%H-%M-%S")
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_ocr_honors_legacy_choices() {
        assert_eq!(parse_config("{}").unwrap().idle_ocr, None);
        for value in [false, true] {
            let raw = serde_json::json!({"idleOcr":value}).to_string();
            assert_eq!(parse_config(&raw).unwrap().idle_ocr, Some(value));
        }
    }

    #[test]
    fn default_config_serializes_roundtrip() {
        let cfg = Config::default();
        let text = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn filename_template_expands_timestamp() {
        let name = render_filename("OxPin_$yyyy-MM-dd_HH-mm-ss$");
        assert!(name.starts_with("OxPin_"), "{name}");
        assert!(!name.contains('$'), "占位符应被替换: {name}");
        assert_eq!(name.len(), "OxPin_2026-10-13_12-34-56".len());
    }

    #[test]
    fn filename_template_preserves_unknown_tokens() {
        assert_eq!(render_filename("shot_$unknown$"), "shot_$unknown$");
    }

    #[test]
    fn load_strips_utf8_bom() {
        let cfg = parse_config("\u{feff}{\"hotkeyCapture\":\"Ctrl+Alt+O\"}").unwrap();
        assert_eq!(cfg.hotkey_capture, "Ctrl+Alt+O");
    }

    #[test]
    fn corrupt_json_falls_back_to_default() {
        let bogus = "not json";
        let result: Result<Config, _> = serde_json::from_str(bogus);
        assert!(result.is_err());
    }
}

#[test]
fn existing_configs_get_v02_defaults() {
    let cfg: Config =
        serde_json::from_str(r#"{"hotkeyCapture":"Alt+F8","autoCopyClipboard":false}"#).unwrap();
    assert_eq!(cfg.hotkey_capture, "Alt+F8");
    assert!(cfg.hide_pins_on_capture && cfg.magnifier && !cfg.auto_copy_clipboard)
}
