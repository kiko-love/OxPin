//! Per-user credential scoped to exact model profile and normalized endpoint.
use super::*;
use sha2::{Digest, Sha256};
use windows::{
    Win32::Security::Credentials::*,
    core::{PCWSTR, PWSTR},
};
fn target(m: &Model) -> Result<Vec<u16>, String> {
    let id = Sha256::digest(format!("{}\n{}\n{}", m.name, m.endpoint()?, m.model).as_bytes());
    let id = base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, id);
    Ok(format!("OxPin/AI/{id}\0").encode_utf16().collect())
}
fn missing(e: &windows::core::Error) -> bool {
    e.code() == windows::core::HRESULT::from_win32(1168)
}
pub(super) fn write(m: &Model, value: &str) -> Result<(), String> {
    let mut name = target(m)?;
    let mut user: Vec<_> = "OxPin\0".encode_utf16().collect();
    let item = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        CredentialBlobSize: value.len() as u32,
        CredentialBlob: value.as_ptr().cast_mut(),
        ..Default::default()
    };
    // SAFETY: the strings, target and input blob live until this synchronous call returns.
    unsafe { CredWriteW(&item, 0) }.map_err(|_| "无法写入 Windows 凭据管理器".into())
}
pub(super) fn read(m: &Model) -> Result<Option<Zeroizing<String>>, String> {
    let name = target(m)?;
    let mut item = std::ptr::null_mut();
    // SAFETY: copy the returned blob while its parent is live, free it once.
    unsafe {
        if let Err(e) = CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut item) {
            return if missing(&e) {
                Ok(None)
            } else {
                Err("凭据管理器不可用".into())
            };
        }
        if item.is_null() {
            return Ok(None);
        }
        let c = &*item;
        let key = if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
            None
        } else {
            std::str::from_utf8(std::slice::from_raw_parts(
                c.CredentialBlob,
                c.CredentialBlobSize as usize,
            ))
            .ok()
            .map(|k| Zeroizing::new(k.to_owned()))
        };
        CredFree(item.cast());
        Ok(key)
    }
}
pub(super) fn delete(m: &Model) -> Result<(), String> {
    let name = target(m)?;
    // SAFETY: the NUL terminated name remains valid throughout the call.
    match unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) } {
        Ok(()) => Ok(()),
        Err(e) if missing(&e) => Ok(()),
        Err(_) => Err("无法删除模型密钥".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_endpoint_invalidates_key() {
        let mut m = Model {
            base: "https://example.org/v1".into(),
            ..Default::default()
        };
        let a = target(&m).unwrap();
        m.base = "https://example.org/v2".into();
        assert_ne!(a, target(&m).unwrap());
    }
}
