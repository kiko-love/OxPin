//! 全局热键：注册、动态重注册与轮询。

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};

#[derive(Debug, thiserror::Error)]
pub enum HotkeyError {
    #[error("无法解析快捷键: {0}")]
    Parse(String),
    #[error("热键注册失败: {0}")]
    Register(String),
}

/// 解析 `"F1"`、`"Ctrl+Shift+A"`、`"Alt+9"` 形式的快捷键。
/// 修饰键支持 `Ctrl` / `Shift` / `Alt` / `Win`（不区分大小写）。
pub fn parse_hotkey(spec: &str) -> Result<HotKey, HotkeyError> {
    let mut modifiers = Modifiers::empty();
    let mut key: Option<Code> = None;
    for part in spec.split('+') {
        let p = part.trim();
        match p.to_ascii_uppercase().as_str() {
            "CTRL" | "CONTROL" => modifiers |= Modifiers::CONTROL,
            "SHIFT" => modifiers |= Modifiers::SHIFT,
            "ALT" => modifiers |= Modifiers::ALT,
            "WIN" | "SUPER" | "META" | "CMD" | "COMMAND" => modifiers |= Modifiers::META,
            _ => {
                let code = parse_key(p).ok_or_else(|| HotkeyError::Parse(spec.into()))?;
                if key.is_some() {
                    return Err(HotkeyError::Parse(spec.into()));
                }
                key = Some(code);
            }
        }
    }
    Ok(HotKey::new(
        Some(modifiers).filter(|m| !m.is_empty()),
        key.ok_or_else(|| HotkeyError::Parse(spec.into()))?,
    ))
}

fn parse_key(s: &str) -> Option<Code> {
    let u = s.to_ascii_uppercase();
    // F1 - F24
    if let Some(num) = u.strip_prefix('F')
        && let Ok(n @ 1..=24) = num.parse::<u8>()
    {
        return Some(F_CODES[n as usize - 1]);
    }
    // A - Z / 0 - 9
    let mut chars = u.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() {
            return Some(LETTER_CODES[(c as u8 - b'A') as usize]);
        }
        if c.is_ascii_digit() {
            return Some(DIGIT_CODES[(c as u8 - b'0') as usize]);
        }
    }
    None
}

const F_CODES: [Code; 24] = [
    Code::F1,
    Code::F2,
    Code::F3,
    Code::F4,
    Code::F5,
    Code::F6,
    Code::F7,
    Code::F8,
    Code::F9,
    Code::F10,
    Code::F11,
    Code::F12,
    Code::F13,
    Code::F14,
    Code::F15,
    Code::F16,
    Code::F17,
    Code::F18,
    Code::F19,
    Code::F20,
    Code::F21,
    Code::F22,
    Code::F23,
    Code::F24,
];

const LETTER_CODES: [Code; 26] = [
    Code::KeyA,
    Code::KeyB,
    Code::KeyC,
    Code::KeyD,
    Code::KeyE,
    Code::KeyF,
    Code::KeyG,
    Code::KeyH,
    Code::KeyI,
    Code::KeyJ,
    Code::KeyK,
    Code::KeyL,
    Code::KeyM,
    Code::KeyN,
    Code::KeyO,
    Code::KeyP,
    Code::KeyQ,
    Code::KeyR,
    Code::KeyS,
    Code::KeyT,
    Code::KeyU,
    Code::KeyV,
    Code::KeyW,
    Code::KeyX,
    Code::KeyY,
    Code::KeyZ,
];

const DIGIT_CODES: [Code; 10] = [
    Code::Digit0,
    Code::Digit1,
    Code::Digit2,
    Code::Digit3,
    Code::Digit4,
    Code::Digit5,
    Code::Digit6,
    Code::Digit7,
    Code::Digit8,
    Code::Digit9,
];

/// 全局热键管理器。必须在主线程创建（其内部窗口依赖该线程的消息泵）；
/// 设置页可通过 [`HotkeyManager::set_capture`] 动态更换热键。
pub struct HotkeyManager {
    #[cfg(not(target_os = "macos"))]
    manager: GlobalHotKeyManager,
    #[cfg(target_os = "macos")]
    manager: std::rc::Rc<GlobalHotKeyManager>,
    current: Option<HotKey>,
    paused: bool,
}

impl HotkeyManager {
    /// 注册截图热键。
    pub fn new(capture_spec: &str) -> Result<Self, HotkeyError> {
        let manager =
            GlobalHotKeyManager::new().map_err(|e| HotkeyError::Register(e.to_string()))?;
        #[cfg(target_os = "macos")]
        let manager = std::rc::Rc::new(manager);
        let mut this = Self {
            manager,
            current: None,
            paused: false,
        };
        this.set_capture(capture_spec)?;
        Ok(this)
    }

    /// Carbon permits only one installation of the same event handler on
    /// the application target. Share its registration across all shortcuts.
    #[cfg(target_os = "macos")]
    pub fn additional(&self, spec: &str) -> Result<Self, HotkeyError> {
        let mut binding = Self {
            manager: self.manager.clone(),
            current: None,
            paused: false,
        };
        binding.set_capture(spec)?;
        Ok(binding)
    }

    /// 更换截图热键：先注册新键，再释放旧键。新旧相同时为无操作。
    pub fn set_capture(&mut self, spec: &str) -> Result<HotKey, HotkeyError> {
        let hotkey = parse_hotkey(spec)?;
        if self.paused {
            self.manager
                .register(hotkey)
                .map_err(|e| HotkeyError::Register(e.to_string()))?;
            self.paused = false;
            self.current = Some(hotkey);
            return Ok(hotkey);
        }
        if self.current == Some(hotkey) {
            return Ok(hotkey);
        }
        self.manager
            .register(hotkey)
            .map_err(|e| HotkeyError::Register(e.to_string()))?;
        if let Some(old) = self.current
            && let Err(err) = self.manager.unregister(old)
        {
            let _ = self.manager.unregister(hotkey);
            return Err(HotkeyError::Register(err.to_string()));
        }
        self.current = Some(hotkey);
        Ok(hotkey)
    }

    pub fn apply_exceptions(&mut self, rules: &str, exe: &str) -> Result<(), HotkeyError> {
        let Some(key) = self.current else {
            return Ok(());
        };
        let pause = excluded(rules, exe, key);
        if pause != self.paused {
            if pause {
                self.manager.unregister(key)
            } else {
                self.manager.register(key)
            }
            .map_err(|e| HotkeyError::Register(e.to_string()))?;
            self.paused = pause;
        }
        Ok(())
    }

    /// 当前生效的截图热键。
    pub fn capture(&self) -> Option<HotKey> {
        self.current
    }

    /// 非阻塞轮询：截图热键是否被触发。
    pub fn poll_capture(&self) -> bool {
        loop {
            match GlobalHotKeyEvent::receiver().try_recv() {
                Ok(ev) if Some(ev.id()) == self.current.map(|h| h.id()) => return true,
                Ok(_) => continue,
                Err(_) => return false,
            }
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for HotkeyManager {
    fn drop(&mut self) {
        if !self.paused
            && let Some(key) = self.current.take()
        {
            let _ = self.manager.unregister(key);
        }
    }
}

fn excluded(rules: &str, exe: &str, key: HotKey) -> bool {
    !exe.is_empty()
        && rules.split([';', '；']).any(|rule| {
            let (name, keys) = rule.trim().split_once('=').unwrap_or((rule.trim(), "*"));
            name.trim().eq_ignore_ascii_case(exe)
                && (keys.trim() == "*"
                    || keys
                        .split([',', '，'])
                        .any(|s| parse_hotkey(s).ok() == Some(key)))
        })
}

pub fn validate_rules(rules: &str) -> bool {
    rules
        .split([';', '；'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .all(|rule| {
            let (name, keys) = rule.split_once('=').unwrap_or((rule, "*"));
            !name.trim().is_empty()
                && (!cfg!(windows) || name.trim().to_ascii_lowercase().ends_with(".exe"))
                && !name.contains(['/', '\\'])
                && (keys.trim() == "*" || keys.split([',', '，']).all(|s| parse_hotkey(s).is_ok()))
        })
}

#[cfg(unix)]
pub use oxpin_native::{epoch as clipboard_epoch, foreground as foreground_exe};
#[cfg(windows)]
pub fn foreground_exe() -> Option<String> {
    use windows::{
        Win32::{Foundation::CloseHandle, System::Threading::*, UI::WindowsAndMessaging::*},
        core::PWSTR,
    };
    let mut name = [0u16; 1024];
    let mut len = name.len() as u32;
    let mut pid = 0;
    // SAFETY: request the file name only, close the handle even when the window exits.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let query = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        query.ok()?;
    }
    Some(
        String::from_utf16_lossy(&name[..len as usize])
            .rsplit('\\')
            .next()?
            .to_owned(),
    )
}

#[cfg(windows)]
pub fn clipboard_epoch() -> u32 {
    // SAFETY: no clipboard access or ownership transfer.
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclusions_are_per_application_and_hotkey() {
        let rules = "Code.exe=F1,Ctrl+Alt+T; demo.exe";
        assert!(validate_rules(rules));
        assert!(!validate_rules("code.exe=Ctrl+"));
        let f1 = parse_hotkey("F1").unwrap();
        let f3 = parse_hotkey("F3").unwrap();
        assert!(excluded(rules, "code.EXE", f1));
        assert!(!excluded(rules, "code.exe", f3));
        assert!(!excluded(rules, "decode.exe", f1));
        assert!(excluded(rules, "demo.exe", f3));
    }

    #[test]
    fn parses_plain_fkey() {
        let hk = parse_hotkey("F1").unwrap();
        assert_eq!(hk, HotKey::new(None, Code::F1));
    }

    #[test]
    fn parses_modifiers_case_insensitive() {
        let hk = parse_hotkey("ctrl+shift+a").unwrap();
        assert_eq!(
            hk,
            HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyA)
        );
    }

    #[test]
    fn command_is_the_platform_modifier() {
        assert_eq!(
            parse_hotkey("Cmd+K").unwrap(),
            parse_hotkey("Super+K").unwrap()
        );
    }

    #[test]
    fn parses_digit_and_alt() {
        let hk = parse_hotkey("Alt+9").unwrap();
        assert_eq!(hk, HotKey::new(Some(Modifiers::ALT), Code::Digit9));
    }

    #[test]
    fn rejects_empty_and_garbage() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("Ctrl").is_err());
        assert!(parse_hotkey("Ctrl++").is_err());
        assert!(parse_hotkey("F25").is_err());
        assert!(parse_hotkey("Ctrl+Shift").is_err());
        assert!(parse_hotkey("F1+F2").is_err());
    }

    #[test]
    fn modifiers_only_shortcut_uses_plain_modifiers_value() {
        // Ctrl 单修饰 + 主键是合法形态；纯修饰无主键非法。
        assert!(parse_hotkey("Ctrl+A").is_ok());
    }
}
