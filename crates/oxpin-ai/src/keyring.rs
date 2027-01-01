use super::*;
use sha2::{Digest, Sha256};

fn target(m: &Model) -> Result<String, String> {
    let id = Sha256::digest(format!("{}\n{}\n{}", m.name, m.endpoint()?, m.model).as_bytes());
    Ok(base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        id,
    ))
}
pub(super) fn write(m: &Model, value: &str) -> Result<(), String> {
    oxpin_native::secret(&target(m)?, Some(value), false).map(|_| ())
}
pub(super) fn read(m: &Model) -> Result<Option<Zeroizing<String>>, String> {
    oxpin_native::secret(&target(m)?, None, true)
}
pub(super) fn delete(m: &Model) -> Result<(), String> {
    oxpin_native::secret(&target(m)?, None, false).map(|_| ())
}
