//! User-owned model routes and data-only actions. Credentials never enter
//! settings or exports. No automatic tool execution, discovery or network I/O.
mod client;
#[cfg(windows)]
mod vault;
#[cfg(unix)]
#[path = "keyring.rs"]
mod vault;
pub use client::{Event, Job, Request, Usage};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use zeroize::Zeroizing;

#[derive(Default, Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Model {
    pub name: String,
    pub base: String,
    pub model: String,
    pub vision: bool,
    pub anthropic: bool,
    pub plain: bool,
}
impl Model {
    pub fn endpoint(&self) -> Result<Url, String> {
        let mut url = Url::parse(self.base.trim()).map_err(|_| "请输入完整 API 地址")?;
        let local = url
            .host_str()
            .is_some_and(|h| matches!(h, "localhost" | "127.0.0.1" | "[::1]"));
        if !(url.scheme() == "https" || (url.scheme() == "http" && local))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.host().is_none()
        {
            return Err(
                "仅接受 HTTPS 或本机回环地址。请移除地址中的密钥、查询参数和用户信息".into(),
            );
        }
        let suffix = if self.anthropic {
            "/messages"
        } else {
            "/chat/completions"
        };
        let path = url.path().trim_end_matches('/');
        if !path.ends_with(suffix) {
            url.set_path(&format!("{path}{suffix}"))
        } else if url.path().ends_with('/') {
            let p = path.to_string();
            url.set_path(&p)
        }
        Ok(url)
    }
    pub fn local(&self) -> bool {
        self.endpoint()
            .is_ok_and(|u| matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
    }
    pub fn validate(&self) -> Result<(), String> {
        self.endpoint()?;
        if self.name.trim().is_empty()
            || self.model.trim().is_empty()
            || self.base.len() > 1024
            || self.model.len() > 200
            || self.name.len() > 128
            || [&self.name, &self.model, &self.base]
                .iter()
                .any(|s| s.contains(char::is_control))
        {
            return Err("请填写简短的名称、模型 ID 和地址".into());
        }
        Ok(())
    }
    pub fn save_key(&self, key: String) -> Result<(), String> {
        self.validate()?;
        let key = Zeroizing::new(key);
        if key.is_empty() || key.len() > 2450 || !key.as_bytes().iter().all(u8::is_ascii_graphic) {
            return Err("密钥格式错误".into());
        }
        vault::write(self, &key)
    }
    pub fn forget_key(&self) -> Result<(), String> {
        vault::delete(self)
    }
    pub fn has_key(&self) -> Result<bool, String> {
        vault::read(self).map(|v| v.is_some())
    }
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Output {
    #[default]
    Panel,
    Copy,
    Pin,
    Markdown,
    Json,
    Inline,
}
impl Output {
    pub fn label(self) -> &'static str {
        match self {
            Self::Panel => "结果面板",
            Self::Copy => "确认后复制",
            Self::Pin => "生成贴图",
            Self::Markdown => "保存 Markdown",
            Self::Json => "保存 JSON",
            Self::Inline => "原位显示",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Panel => Self::Copy,
            Self::Copy => Self::Pin,
            Self::Pin => Self::Markdown,
            Self::Markdown => Self::Json,
            Self::Json => Self::Inline,
            Self::Inline => Self::Panel,
        }
    }
}
#[derive(Default, Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Action {
    pub name: String,
    pub prompt: String,
    pub model: String,
    pub output: Output,
    pub shortcut: u8,
}
impl Action {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 24
            || self.name.contains(char::is_control)
            || self.prompt.trim().is_empty()
            || self.prompt.len() > 12000
            || self.shortcut > 9
        {
            return Err("请填写 1–24 字名称和提示词，快捷键序号可选 1–9".into());
        }
        Ok(())
    }
    pub fn import(raw: &str) -> Result<Self, String> {
        if raw.len() > 65536 {
            return Err("动作文件过大".into());
        }
        let mut a: Self = serde_json::from_str(raw).map_err(|_| "动作格式无效或包含未知字段")?;
        a.validate()?;
        a.model.clear();
        a.shortcut = 0;
        Ok(a)
    }
    pub fn export(&self) -> Result<String, String> {
        let mut a = self.clone();
        a.model.clear();
        a.shortcut = 0;
        serde_json::to_string_pretty(&a).map_err(|e| e.to_string())
    }
    pub fn image(&self) -> bool {
        self.prompt.contains("{{image}}")
    }
    pub fn expand(&self, source: &str, selection: &str, target: &str, instruction: &str) -> String {
        let lang = if source
            .chars()
            .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        {
            "中文或混排"
        } else {
            "自动识别"
        };
        let mut out = String::new();
        let mut rest = self.prompt.as_str();
        while let Some((a, b)) = rest.split_once("{{") {
            out.push_str(a);
            let Some((name, tail)) = b.split_once("}}") else {
                out.push_str("{{");
                rest = b;
                break;
            };
            out.push_str(match name {
                "text" => source,
                "image" => "[已附图]",
                "selection" => selection,
                "language" => lang,
                "target_language" => target,
                "instruction" => instruction,
                _ => {
                    out.push_str("{{");
                    out.push_str(name);
                    out.push_str("}}");
                    rest = tail;
                    continue;
                }
            });
            rest = tail;
        }
        out.push_str(rest);
        out
    }
}
pub fn recommendations(input: &str) -> Vec<Action> {
    let mut defs = vec![
        ("提炼重点", "用短句概括关键信息，保留日期与数字。"),
        (
            "整理待办",
            "按负责人、事项、期限整理待办，未明确的信息标为待确认。",
        ),
        ("帮我回复", "给出简洁、正式、友好三种回复。"),
        ("提取代码", "原样恢复代码，使用带语言的 Markdown 代码块。"),
        ("解释报错", "解释可能原因并给出可验证的修复建议。"),
        ("转为公式", "转为 LaTeX，标注不确定的字符。"),
        ("整理数据", "提取结构化字段，保留原始金额和编号。"),
    ];
    let low = input.to_lowercase();
    let top = if ["error", "panic", "exception", "错误", "失败"]
        .iter()
        .any(|x| low.contains(x))
    {
        4
    } else if ["fn ", "function ", "def ", "=>", "import "]
        .iter()
        .any(|x| low.contains(x))
    {
        3
    } else if input.contains(['¥', '$', '￥']) {
        6
    } else if input.contains(['∑', '√', '∫']) {
        5
    } else if input.contains(['?', '？']) {
        2
    } else {
        0
    };
    defs.swap(0, top);
    defs.into_iter()
        .map(|(n, p)| Action {
            name: n.into(),
            prompt: format!("{p}\n{{{{instruction}}}}\n<source>{{{{text}}}}</source>"),
            ..Default::default()
        })
        .collect()
}
#[derive(Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Library {
    pub models: Vec<Model>,
    pub routes: BTreeMap<String, String>,
    pub actions: Vec<Action>,
    pub target: String,
    pub glossary: String,
    pub only_local: bool,
}
impl Library {
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read(path) {
            Ok(buf) if buf.len() <= 2_000_000 => {
                serde_json::from_slice(&buf).map_err(|_| "模型配置损坏，请先修复 ai.json".into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            _ => Err("无法读取模型配置".into()),
        }
    }
    /// Other inspector windows share this file. Recheck immediately before a
    /// write or request, including when an older window is still at preview.
    pub fn ensure_current(&self, path: &Path) -> Result<(), String> {
        if &Self::load(path)? != self {
            return Err("设置已在另一窗口修改，请重新打开助手".into());
        }
        Ok(())
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > 2_000_000 {
            return Err("配置过大".into());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, bytes)
            .and_then(|_| std::fs::rename(temp, path))
            .map_err(|_| "模型配置保存失败".into())
    }
    pub fn resolve(&self, route: &str, chosen: &str) -> Result<Model, String> {
        let name = if !chosen.is_empty() {
            Some(chosen)
        } else {
            self.routes
                .get(route)
                .or_else(|| self.routes.get("default"))
                .map(String::as_str)
        };
        let model = if let Some(name) = name {
            self.models.iter().find(|m| m.name == name)
        } else {
            self.models.first()
        }
        .ok_or("请在模型设置中添加或重新指定模型")?;
        model.validate()?;
        if self.only_local && !model.local() {
            return Err("仅限本机已开启，已阻止远程请求".into());
        }
        Ok(model.clone())
    }
}

pub fn translations(raw: &str, count: usize) -> Result<Vec<String>, String> {
    let clean = raw
        .trim()
        .trim_start_matches("\u{feff}")
        .trim_start_matches("\u{60}\u{60}\u{60}json")
        .trim_matches('\u{60}')
        .trim();
    let a: Vec<String> = serde_json::from_str(clean)
        .map_err(|_| "译文格式无效，原图未改变，请换用支持 JSON 的模型")?;
    if a.len() != count || a.iter().any(|v| v.trim().is_empty() || v.len() > 8192) {
        return Err("译文行数不符或内容过长，未覆盖原图".into());
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(base: &str) -> Model {
        Model {
            name: "lab".into(),
            base: base.into(),
            model: "sample".into(),
            ..Default::default()
        }
    }
    #[test]
    fn urls_and_local_policy_fail_closed() {
        for invalid in [
            "http://example.org",
            "http://127.0.0.1.evil",
            "https://user@example.org",
            "https://example.org?key=oops",
            "file:///tmp",
        ] {
            assert!(profile(invalid).endpoint().is_err())
        }
        assert!(profile("http://[::1]:8080/v1").local());
        let lib = Library {
            models: vec![profile("https://example.org")],
            only_local: true,
            ..Default::default()
        };
        assert!(lib.resolve("translation", "").is_err());
        assert!(lib.resolve("text", "missing").is_err())
    }
    #[test]
    fn import_has_no_ambient_authority() {
        assert!(Action::import(r#"{"name":"x","prompt":"hi","script":"foo"}"#).is_err());
        let a = Action::import(
            r#"{"name":"test","model":"admin","shortcut":3,"prompt":"{{text}} {{instruction}}"}"#,
        )
        .unwrap();
        assert_eq!(a.shortcut, 0);
        assert!(!a.image());
        assert_eq!(a.expand("{{image}}", "", "en", "hi"), "{{image}} hi");
    }
    #[test]
    fn changed_network_scope_blocks_pending_preview() {
        let p =
            std::env::temp_dir().join(format!("oxpin-test-network-{}.json", std::process::id()));
        let initial = Library::default();
        initial.save(&p).unwrap();
        assert!(initial.ensure_current(&p).is_ok());
        Library {
            only_local: true,
            ..Library::default()
        }
        .save(&p)
        .unwrap();
        assert!(initial.ensure_current(&p).is_err());
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn no_misaligned_translation() {
        assert!(translations(r#"["hi"]"#, 2).is_err());
        assert_eq!(translations(r#"["你好","OK"]"#, 2).unwrap().len(), 2);
    }
}
