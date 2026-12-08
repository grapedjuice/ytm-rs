//! On-demand download, SHA-256 verification, pipeline configuration, and optional hardware
//! acceleration runtime lifecycle for Automix.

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

/// Controls how much of Track A and Track B Automix analyzes and considers when placing mixes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MixMode {
    /// Analyzes ending 75% of Track A and starting 75% of Track B, balanced around crossing
    /// after ~50% of Track A into the first ~25% of Track B.
    #[default]
    FullDj,
    /// Analyzes ending 33% of Track A and starting 33% of Track B for midway transitions.
    MidWay,
    /// Analyzes only the ending outro of Track A and early intro of Track B.
    SongContext,
}

impl MixMode {
    pub const ALL: [Self; 3] = [Self::FullDj, Self::MidWay, Self::SongContext];

    pub fn key(self) -> &'static str {
        match self {
            Self::FullDj => "full-dj",
            Self::MidWay => "mid-way",
            Self::SongContext => "song-context",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s {
            "mid-way" => Self::MidWay,
            "song-context" => Self::SongContext,
            _ => Self::FullDj,
        }
    }

    /// Length of the ending window of Track A to analyze (seconds).
    pub fn tail_window_secs(self, track_dur_sec: f64) -> f64 {
        let dur = track_dur_sec.max(0.0);
        match self {
            Self::FullDj => (dur * 0.75).min(300.0).min(dur),
            Self::MidWay => (dur * 0.33).min(180.0).min(dur),
            Self::SongContext => dur.min(45.0),
        }
    }

    /// Length of the starting window of Track B to analyze (seconds).
    pub fn head_window_secs(self, track_dur_sec: f64) -> f64 {
        let dur = track_dur_sec.max(0.0);
        match self {
            Self::FullDj => (dur * 0.75).min(240.0).min(dur),
            Self::MidWay => (dur * 0.33).min(180.0).min(dur),
            Self::SongContext => dur.min(30.0),
        }
    }
}

/// Controls CPU core count and inter-chunk yielding during local Automix inference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PipelineMode {
    /// Uses fewer threads and yields gently between inference chunks for minimal background CPU.
    Efficient,
    /// Uses half of available threads with brief yields between chunks.
    #[default]
    Balanced,
    /// Uses all available threads with zero inter-chunk delay for fastest planning.
    Performance,
}

impl PipelineMode {
    pub const ALL: [Self; 3] = [Self::Efficient, Self::Balanced, Self::Performance];

    pub fn key(self) -> &'static str {
        match self {
            Self::Efficient => "efficient",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s {
            "efficient" => Self::Efficient,
            "performance" => Self::Performance,
            _ => Self::Balanced,
        }
    }

    pub fn default_threads(self, available: u32) -> u32 {
        let avail = available.max(1);
        match self {
            Self::Efficient => (avail / 4).clamp(1, 2).min(avail),
            Self::Balanced => (avail / 2).clamp(1, avail.min(6)),
            Self::Performance => avail,
        }
    }

    pub fn chunk_pause(self) -> Duration {
        match self {
            Self::Efficient => Duration::from_millis(35),
            Self::Balanced => Duration::from_millis(10),
            Self::Performance => Duration::ZERO,
        }
    }
}

/// Hardware concurrency exposed to the user in Settings and used for inference pools.
pub fn max_threads() -> u32 {
    std::thread::available_parallelism()
        .map_or(4, |n| n.get() as u32)
        .max(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PipelineConfig {
    pub mix_mode: MixMode,
    pub pipeline_mode: PipelineMode,
    /// `0` means Auto (derived from `pipeline_mode`), otherwise clamped to `1..=max_threads()`.
    pub threads: u32,
    /// Opt-in hardware acceleration via dynamically loaded ONNX Runtime.
    pub hw_accel: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            mix_mode: MixMode::FullDj,
            pipeline_mode: PipelineMode::Balanced,
            threads: 0,
            hw_accel: false,
        }
    }
}

impl PipelineConfig {
    pub fn effective_threads(self) -> usize {
        let cap = max_threads();
        if self.threads == 0 {
            self.pipeline_mode.default_threads(cap) as usize
        } else {
            self.threads.clamp(1, cap) as usize
        }
    }

    pub fn chunk_pause(self) -> Duration {
        self.pipeline_mode.chunk_pause()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelState {
    Missing,
    Downloading { downloaded: u64, total: u64 },
    Ready,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HwRuntimeState {
    Missing,
    Downloading { downloaded: u64, total: u64 },
    Ready,
    Failed(String),
    Unsupported,
}

#[derive(Clone, Copy, Debug)]
enum ArchiveKind {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    Zip,
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    Tgz,
}

#[derive(Clone, Copy, Debug)]
pub struct HwRuntimeSpec {
    pub url: &'static str,
    pub archive_name: &'static str,
    pub archive_bytes: u64,
    pub archive_sha256: &'static str,
    pub primary_lib: &'static str,
    kind: ArchiveKind,
}

pub fn hw_runtime_spec() -> Option<HwRuntimeSpec> {
    #[cfg(all(target_os = "windows", any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        return Some(HwRuntimeSpec {
            url: "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime.directml/1.24.4/microsoft.ml.onnxruntime.directml.1.24.4.nupkg",
            archive_name: "microsoft.ml.onnxruntime.directml.1.24.4.nupkg",
            archive_bytes: 12_458_649,
            archive_sha256: "57e9f11b73437bef7a309496135d4c1f96b1a8e9ddba60013fa27bfc1d788681",
            primary_lib: "onnxruntime.dll",
            kind: ArchiveKind::Zip,
        });
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return Some(HwRuntimeSpec {
            url: "https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/onnxruntime-osx-arm64-1.24.4.tgz",
            archive_name: "onnxruntime-osx-arm64-1.24.4.tgz",
            archive_bytes: 30_937_282,
            archive_sha256: "93787795f47e1eee369182e43ed51b9e5da0878ab0346aecf4258979b8bba989",
            primary_lib: "libonnxruntime.dylib",
            kind: ArchiveKind::Tgz,
        });
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        return Some(HwRuntimeSpec {
            url: "https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/onnxruntime-linux-x64-1.24.4.tgz",
            archive_name: "onnxruntime-linux-x64-1.24.4.tgz",
            archive_bytes: 8_155_822,
            archive_sha256: "3a211fbea252c1e66290658f1b735b772056149f28321e71c308942cdb54b47",
            primary_lib: "libonnxruntime.so",
            kind: ArchiveKind::Tgz,
        });
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        return Some(HwRuntimeSpec {
            url: "https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/onnxruntime-linux-aarch64-1.24.4.tgz",
            archive_name: "onnxruntime-linux-aarch64-1.24.4.tgz",
            archive_bytes: 7_181_958,
            archive_sha256: "866109a9248d057671a039b9d725be4bd86888e3754140e6701ec621be9d4d7e",
            primary_lib: "libonnxruntime.so",
            kind: ArchiveKind::Tgz,
        });
    }
    #[allow(unreachable_code)]
    None
}

pub fn hw_runtime_total_bytes() -> u64 {
    hw_runtime_spec().map_or(0, |s| s.archive_bytes)
}

pub fn hw_runtime_provider_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "DirectML (GPU)"
    }
    #[cfg(target_os = "macos")]
    {
        "CoreML"
    }
    #[cfg(target_os = "linux")]
    {
        "GPU / ONNX Runtime"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        "ONNX Runtime"
    }
}

/// Directory holding local Automix model weights, kept outside `cache::DIRS` so routine
/// cache clears do not force the user to re-download the models.
pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("automix")
}

pub fn runtime_dir(data_dir: &Path) -> PathBuf {
    dir(data_dir).join("runtime")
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

/// Returns the ONNX Runtime shared library path if available via `ORT_DYLIB_PATH` or `automix/runtime/`.
pub fn hw_runtime_lib_path(data_dir: &Path) -> Option<PathBuf> {
    if let Some(env_path) = std::env::var_os("ORT_DYLIB_PATH") {
        let p = PathBuf::from(env_path);
        if fs::metadata(&p).is_ok_and(|m| m.is_file() && m.len() > 0) {
            return Some(p);
        }
    }
    let spec = hw_runtime_spec()?;
    let primary = runtime_dir(data_dir).join(spec.primary_lib);
    if fs::metadata(&primary).is_ok_and(|m| m.is_file() && m.len() > 0) {
        #[cfg(target_os = "windows")]
        if !runtime_dir(data_dir)
            .join("onnxruntime_providers_shared.dll")
            .is_file()
        {
            return None;
        }
        return Some(primary);
    }
    None
}

pub fn initial_hw_runtime_state(data_dir: &Path) -> HwRuntimeState {
    if hw_runtime_lib_path(data_dir).is_some() {
        HwRuntimeState::Ready
    } else if hw_runtime_spec().is_some() {
        HwRuntimeState::Missing
    } else {
        HwRuntimeState::Unsupported
    }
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

pub fn delete_hw_runtime(data_dir: &Path) -> io::Result<()> {
    let rt = runtime_dir(data_dir);
    if rt.exists() {
        fs::remove_dir_all(&rt)?;
    }
    let base = dir(data_dir);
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
        download_verified_file(
            http,
            spec.url,
            spec.file,
            spec.bytes,
            spec.sha256,
            &dest,
            cancel,
            |written| {
                on_progress(completed_bytes + written.min(spec.bytes), TOTAL_BYTES);
            },
        )
        .await?;
        completed_bytes += spec.bytes;
        on_progress(completed_bytes, TOTAL_BYTES);
    }
    Ok(())
}

/// Download, SHA-256 verify, and extract the platform ONNX Runtime library into `automix/runtime/`.
pub async fn download_hw_runtime<F>(
    http: &reqwest::Client,
    data_dir: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u64, u64),
{
    let spec = hw_runtime_spec()
        .ok_or_else(|| "hardware acceleration runtime is unavailable on this platform".to_owned())?;
    let rt_dir = runtime_dir(data_dir);
    fs::create_dir_all(&rt_dir)
        .map_err(|e| format!("failed to prepare runtime directory: {e}"))?;

    on_progress(0, spec.archive_bytes);
    let archive_dest = rt_dir.join(spec.archive_name);
    download_verified_file(
        http,
        spec.url,
        spec.archive_name,
        spec.archive_bytes,
        spec.archive_sha256,
        &archive_dest,
        cancel,
        |written| on_progress(written.min(spec.archive_bytes), spec.archive_bytes),
    )
    .await?;

    let extract_res = match spec.kind {
        ArchiveKind::Zip => extract_windows_zip(&archive_dest, &rt_dir),
        ArchiveKind::Tgz => extract_posix_tgz(&archive_dest, &rt_dir, spec.primary_lib),
    };
    let _ = fs::remove_file(&archive_dest);
    extract_res?;
    on_progress(spec.archive_bytes, spec.archive_bytes);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn download_verified_file<F>(
    http: &reqwest::Client,
    url: &str,
    label: &str,
    expected_bytes: u64,
    expected_sha256: &str,
    dest: &Path,
    cancel: &AtomicBool,
    mut on_bytes: F,
) -> Result<(), String>
where
    F: FnMut(u64),
{
    let part = part_path(dest);
    let mut resp = http
        .get(url)
        .send()
        .await
        .map_err(|e| format!("failed to fetch {label}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{label} download returned HTTP {}", resp.status()));
    }

    let mut out = io::BufWriter::new(
        File::create(&part).map_err(|e| format!("failed to create {label}: {e}"))?,
    );
    let mut hasher = Sha256::new();
    let mut written: u64 = 0;
    let mut last_notify = Instant::now();

    while let Some(chunk) = resp.chunk().await.map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("{label} download interrupted: {e}")
    })? {
        if cancel.load(Ordering::Acquire) {
            drop(out);
            let _ = fs::remove_file(&part);
            return Err("canceled".into());
        }
        if let Err(e) = out.write_all(&chunk) {
            drop(out);
            let _ = fs::remove_file(&part);
            return Err(format!("failed writing {label}: {e}"));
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
        format!("failed flushing {label}: {e}")
    })?;
    drop(out);
    on_bytes(written);

    if written != expected_bytes {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "{label} size mismatch (got {written} bytes, expected {expected_bytes})"
        ));
    }
    let got_sha = hex_digest(hasher.finalize());
    if got_sha != expected_sha256 {
        let _ = fs::remove_file(&part);
        return Err(format!("{label} checksum verification failed"));
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("failed to finalize {label}: {e}")
    })?;
    Ok(())
}

fn extract_windows_zip(archive_path: &Path, rt_dir: &Path) -> Result<(), String> {
    let arch_dir = if cfg!(target_arch = "aarch64") {
        "win-arm64"
    } else {
        "win-x64"
    };
    let entries = [
        (format!("runtimes/{arch_dir}/native/onnxruntime.dll"), "onnxruntime.dll"),
        (
            format!("runtimes/{arch_dir}/native/onnxruntime_providers_shared.dll"),
            "onnxruntime_providers_shared.dll",
        ),
    ];

    let f = File::open(archive_path).map_err(|e| format!("open runtime archive: {e}"))?;
    let mut zip =
        zip::ZipArchive::new(f).map_err(|e| format!("invalid runtime archive: {e}"))?;

    for (zip_name, out_name) in entries {
        let mut entry = zip
            .by_name(&zip_name)
            .map_err(|e| format!("missing {zip_name} in runtime archive: {e}"))?;
        let dest = rt_dir.join(out_name);
        let part = part_path(&dest);
        {
            let mut out = File::create(&part)
                .map_err(|e| format!("create {out_name}: {e}"))?;
            io::copy(&mut entry, &mut out)
                .map_err(|e| {
                    let _ = fs::remove_file(&part);
                    format!("extract {out_name}: {e}")
                })?;
        }
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        fs::rename(&part, &dest).map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("finalize {out_name}: {e}")
        })?;
    }
    Ok(())
}

fn extract_posix_tgz(
    archive_path: &Path,
    rt_dir: &Path,
    primary_lib: &str,
) -> Result<(), String> {
    let f = File::open(archive_path).map_err(|e| format!("open runtime archive: {e}"))?;
    let gz = flate2::read::GzDecoder::new(f);
    let mut tar = tar::Archive::new(gz);
    let mut extracted = false;

    for entry in tar
        .entries()
        .map_err(|e| format!("read runtime tar entries: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("read tar entry: {e}"))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let Ok(path) = entry.path() else { continue };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let is_match = name == primary_lib
            || (primary_lib == "libonnxruntime.dylib"
                && name.starts_with("libonnxruntime.")
                && name.ends_with(".dylib"))
            || (primary_lib == "libonnxruntime.so" && name.starts_with("libonnxruntime.so"));
        if !is_match {
            continue;
        }

        let dest = rt_dir.join(primary_lib);
        let part = part_path(&dest);
        {
            let mut out = File::create(&part)
                .map_err(|e| format!("create {primary_lib}: {e}"))?;
            io::copy(&mut entry, &mut out).map_err(|e| {
                let _ = fs::remove_file(&part);
                format!("extract {primary_lib}: {e}")
            })?;
        }
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        fs::rename(&part, &dest).map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("finalize {primary_lib}: {e}")
        })?;
        extracted = true;
        break;
    }

    if !extracted {
        return Err(format!("missing {primary_lib} inside ONNX Runtime archive"));
    }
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

    #[test]
    fn pipeline_mode_and_mix_mode_windows() {
        assert_eq!(MixMode::from_key(MixMode::FullDj.key()), MixMode::FullDj);
        assert_eq!(MixMode::from_key(MixMode::MidWay.key()), MixMode::MidWay);
        assert_eq!(
            MixMode::from_key(MixMode::SongContext.key()),
            MixMode::SongContext
        );

        assert!((MixMode::FullDj.tail_window_secs(200.0) - 150.0).abs() < 1e-6);
        assert!((MixMode::FullDj.head_window_secs(200.0) - 150.0).abs() < 1e-6);
        assert!((MixMode::MidWay.tail_window_secs(200.0) - 66.0).abs() < 1e-6);
        assert!((MixMode::MidWay.head_window_secs(200.0) - 66.0).abs() < 1e-6);
        assert!((MixMode::SongContext.tail_window_secs(200.0) - 45.0).abs() < 1e-6);
        assert!((MixMode::SongContext.head_window_secs(200.0) - 30.0).abs() < 1e-6);

        assert_eq!(PipelineMode::Efficient.default_threads(8), 2);
        assert_eq!(PipelineMode::Balanced.default_threads(8), 4);
        assert_eq!(PipelineMode::Performance.default_threads(8), 8);

        let cfg = PipelineConfig {
            mix_mode: MixMode::FullDj,
            pipeline_mode: PipelineMode::Efficient,
            threads: 3,
            hw_accel: false,
        };
        assert_eq!(cfg.effective_threads(), 3.min(max_threads() as usize));
    }

    #[test]
    fn tgz_extraction_writes_primary_library() {
        let root = temp_dir("tgz");
        let rt_dir = runtime_dir(&root);
        fs::create_dir_all(&rt_dir).unwrap();
        let archive = root.join("test.tgz");

        {
            let f = File::create(&archive).unwrap();
            let gz = flate2::write::GzEncoder::new(f, flate2::Compression::fast());
            let mut builder = tar::Builder::new(gz);
            let payload = b"dummy so payload";
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, "ort/lib/libonnxruntime.so.1.24.4", &payload[..])
                .unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }

        extract_posix_tgz(&archive, &rt_dir, "libonnxruntime.so").unwrap();
        assert_eq!(
            fs::read(rt_dir.join("libonnxruntime.so")).unwrap(),
            b"dummy so payload"
        );
        delete_hw_runtime(&root).unwrap();
        assert!(!rt_dir.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
