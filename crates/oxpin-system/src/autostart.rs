//! 通过当前用户的 HKCU Run 注册表项管理开机自启。

use std::path::Path;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "OxPin";

#[derive(Debug, thiserror::Error)]
pub enum AutostartError {
    #[error("注册表访问失败: {0}")]
    Registry(String),
    #[error("无法定位当前可执行文件路径")]
    ExePath,
}

/// 读取当前自启状态。
pub fn is_enabled() -> Result<bool, AutostartError> {
    let key = open_run_key()?;
    Ok(key.get_value::<String, _>(VALUE_NAME).is_ok())
}

/// 设置开机自启（写入/删除当前 exe 路径）。
pub fn set_enabled(enable: bool) -> Result<(), AutostartError> {
    let exe = std::env::current_exe().map_err(|_| AutostartError::ExePath)?;
    let exe = quoted(&exe);
    let key = open_run_key()?;
    if enable {
        key.set_value(VALUE_NAME, &exe)
            .map_err(|e| AutostartError::Registry(e.to_string()))
    } else {
        // 删除不存在的值不算错误（幂等）。
        match key.delete_value(VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AutostartError::Registry(e.to_string())),
        }
    }
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn open_run_key() -> Result<winreg::RegKey, AutostartError> {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)
        .map_err(|e| AutostartError::Registry(e.to_string()))
}
