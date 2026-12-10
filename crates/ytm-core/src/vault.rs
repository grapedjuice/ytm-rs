//! App-private file-backed secret storage (mirrors desktop `vault.rs` fallback).

use std::path::{Path, PathBuf};

fn path(key: &str, dir: &Path) -> PathBuf {
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    dir.join(format!("{safe}.secret"))
}

pub fn get(key: &str, dir: &Path) -> Option<Vec<u8>> {
    std::fs::read(path(key, dir)).ok()
}

pub fn set(key: &str, dir: &Path, secret: &[u8]) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let dest = path(key, dir);
    let tmp = dest.with_extension("secret.tmp");
    std::fs::write(&tmp, secret)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, &dest)?;
    Ok(())
}

pub fn delete(key: &str, dir: &Path) {
    let _ = std::fs::remove_file(path(key, dir));
}
