//! On-demand download, SHA-256 verification, and lifecycle for local Automix ONNX models.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug)]
pub struct ModelSpec {
    pub file: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// MIT-licensed ONNX conversion of Beat This! (`small0`), 22.05 kHz log-mel -> beat/downbeat logits.
pub const BEAT_MODEL: ModelSpec = ModelSpec {
    file: "beat_this_small0.onnx",
    url: "https://huggingface.co/nilsbc/beat-this-onnx/resolve/main/beat_this_small0.onnx",
    bytes: 10_555_642,
    sha256: "53fda6e96afae7f44d898fa5f020272eda967a92839306bf7a3d0898fb8a0d9a",
};

/// MIT-licensed ONNX conversion of Open-Unmix UMX-HQ (`vocals`), 44.1 kHz stereo STFT -> vocal mag.
pub const VOCAL_MODEL: ModelSpec = ModelSpec {
    file: "umx_vocals.onnx",
    url: "https://huggingface.co/MixDirective/open-unmix-umxhq-vocals-onnx/resolve/main/model.onnx",
    bytes: 35_623_512,
    sha256: "f27742bb52b24cb039614dc76d0764e279df3eb2a9d6daa82c6daee3369ec747",
};

pub const MODELS: [ModelSpec; 2] = [BEAT_MODEL, VOCAL_MODEL];
pub const TOTAL_BYTES: u64 = BEAT_MODEL.bytes + VOCAL_MODEL.bytes;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelState {
    Missing,
    Downloading { downloaded: u64, total: u64 },
    Ready,
    Failed(String),
}

/// Directory holding local Automix model weights, kept outside `cache::DIRS` so routine
/// cache clears do not force the user to re-download the models.
pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("automix")
}

pub fn beat_model_path(data_dir: &Path) -> PathBuf {
    dir(data_dir).join(BEAT_MODEL.file)
}

pub fn vocal_model_path(data_dir: &Path) -> PathBuf {
    dir(data_dir).join(VOCAL_MODEL.file)
}

/// Fast stat check for UI/playback gating without hashing ~44 MiB on every frame.
pub fn ready(data_dir: &Path) -> bool {
    let base = dir(data_dir);
    MODELS.iter().all(|m| {
        fs::metadata(base.join(m.file))
            .is_ok_and(|meta| meta.is_file() && meta.len() == m.bytes)
    })
}

pub fn delete_models(data_dir: &Path) -> io::Result<()> {
    let base = dir(data_dir);
    for m in MODELS {
        let p = base.join(m.file);
        if p.exists() {
            fs::remove_file(&p)?;
        }
        let part = part_path(&p);
        if part.exists() {
            let _ = fs::remove_file(part);
        }
    }
    if base.exists() && fs::read_dir(&base).is_ok_and(|mut it| it.next().is_none()) {
        let _ = fs::remove_dir(base);
    }
    Ok(())
}

pub fn verify_file(path: &Path, expected_bytes: u64, expected_sha256: &str) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if !meta.is_file() || meta.len() != expected_bytes {
        return false;
    }
    let Ok(mut f) = File::open(path) else { return false };
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    hex_digest(hasher.finalize()) == expected_sha256
}

/// Download any missing or invalid Automix models into `automix/`, verifying byte count and
/// SHA-256 before moving each `.part` file into place.
pub async fn download_models<F>(
    http: &reqwest::Client,
    data_dir: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u64, u64),
{
    let base = dir(data_dir);
    fs::create_dir_all(&base).map_err(|e| format!("failed to prepare automix directory: {e}"))?;

    let mut completed_bytes: u64 = 0;
    on_progress(0, TOTAL_BYTES);

    for spec in MODELS {
        if cancel.load(Ordering::Acquire) {
            return Err("canceled".into());
        }
        let dest = base.join(spec.file);
        if verify_file(&dest, spec.bytes, spec.sha256) {
            completed_bytes += spec.bytes;
            on_progress(completed_bytes, TOTAL_BYTES);
            continue;
        }
        download_one(http, spec, &dest, cancel, |written| {
            on_progress(completed_bytes + written.min(spec.bytes), TOTAL_BYTES);
        })
        .await?;
        completed_bytes += spec.bytes;
        on_progress(completed_bytes, TOTAL_BYTES);
    }
    Ok(())
}

async fn download_one<F>(
    http: &reqwest::Client,
    spec: ModelSpec,
    dest: &Path,
    cancel: &AtomicBool,
    mut on_bytes: F,
) -> Result<(), String>
where
    F: FnMut(u64),
{
    let part = part_path(dest);
    let mut resp = http
        .get(spec.url)
        .send()
        .await
        .map_err(|e| format!("failed to fetch {}: {e}", spec.file))?;
    if !resp.status().is_success() {
        return Err(format!("{} download returned HTTP {}", spec.file, resp.status()));
    }

    let mut out = io::BufWriter::new(
        File::create(&part).map_err(|e| format!("failed to create {}: {e}", spec.file))?,
    );
    let mut hasher = Sha256::new();
    let mut written: u64 = 0;
    let mut last_notify = Instant::now();

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("{} download interrupted: {e}", spec.file)
        })?
    {
        if cancel.load(Ordering::Acquire) {
            drop(out);
            let _ = fs::remove_file(&part);
            return Err("canceled".into());
        }
        if let Err(e) = out.write_all(&chunk) {
            drop(out);
            let _ = fs::remove_file(&part);
            return Err(format!("failed writing {}: {e}", spec.file));
        }
        hasher.update(&chunk);
        written += chunk.len() as u64;
        if last_notify.elapsed() >= Duration::from_millis(80) {
            on_bytes(written);
            last_notify = Instant::now();
        }
    }

    out.flush().map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("failed flushing {}: {e}", spec.file)
    })?;
    drop(out);
    on_bytes(written);

    if written != spec.bytes {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "{} size mismatch (got {written} bytes, expected {})",
            spec.file, spec.bytes
        ));
    }
    let got_sha = hex_digest(hasher.finalize());
    if got_sha != spec.sha256 {
        let _ = fs::remove_file(&part);
        return Err(format!("{} checksum verification failed", spec.file));
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("failed to finalize {}: {e}", spec.file)
    })?;
    Ok(())
}

fn part_path(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

fn hex_digest(bytes: impl AsRef<[u8]>) -> String {
    use std::fmt::Write as _;
    let bytes = bytes.as_ref();
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "ytm_rs_automix_models_{tag}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn verify_and_ready_lifecycle() {
        let root = temp_dir("lifecycle");
        assert!(!ready(&root));

        let sample = b"hello automix";
        let f = dir(&root).join("test.bin");
        fs::create_dir_all(dir(&root)).unwrap();
        fs::write(&f, sample).unwrap();
        assert!(verify_file(
            &f,
            sample.len() as u64,
            &hex_digest(Sha256::digest(sample)),
        ));
        assert!(!verify_file(&f, sample.len() as u64, &"0".repeat(64)));
        assert!(!verify_file(&f, 999, &hex_digest(Sha256::digest(sample))));

        let part = part_path(&beat_model_path(&root));
        fs::write(&part, b"partial").unwrap();
        fs::write(beat_model_path(&root), b"abc").unwrap();
        // Wrong size: `ready` must remain false even if a file exists.
        assert!(!ready(&root));

        delete_models(&root).unwrap();
        assert!(!beat_model_path(&root).exists());
        assert!(!part.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
