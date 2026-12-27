//! Sing's download, on demand: ONNX Runtime (with DirectML on Windows) and the separation
//! model, into `<data>/sing/`. Each file is pinned to its SHA-256, written as `.part` and
//! renamed into place once it checks out, so a file that's there is a whole, checked one.
//!
//! ONNX Runtime and DirectML come from their NuGet packages. Those are large (DirectML's is
//! 200 MB) for the one library wanted from each, so only that file's bytes are fetched:
//! the zip's directory from its end, then the file's compressed bytes, by HTTP range.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::Model;

/// A file Sing needs.
#[derive(Clone, Copy)]
pub struct Asset {
    /// Its name in place.
    pub file: &'static str,
    pub url: &'static str,
    /// The file inside the zip at `url`; `None`: `url` is the file.
    pub entry: Option<&'static str>,
    pub size: u64,
    /// Bytes to download for it.
    pub download: u64,
    pub sha256: &'static str,
}

pub struct Runtime {
    /// Its folder in Sing's.
    pub dir: &'static str,
    pub assets: &'static [Asset],
}

macro_rules! nuget {
    ($id:literal, $version:literal) => {
        concat!("https://api.nuget.org/v3-flatcontainer/", $id, "/", $version, "/", $id, ".", $version, ".nupkg")
    };
}

// Each platform takes the ones it needs.
#[allow(dead_code)]
const ORT_DML: &str = nuget!("microsoft.ml.onnxruntime.directml", "1.24.4");
#[allow(dead_code)]
const ORT_CPU: &str = nuget!("microsoft.ml.onnxruntime", "1.24.4");
#[allow(dead_code)]
const DIRECTML: &str = nuget!("microsoft.ai.directml", "1.15.4");

#[cfg(all(windows, target_arch = "x86_64"))]
pub const RUNTIME: Option<Runtime> = Some(Runtime {
    dir: "onnxruntime-1.24.4-dml",
    assets: &[
        Asset { file: "onnxruntime.dll", url: ORT_DML, entry: Some("runtimes/win-x64/native/onnxruntime.dll"), size: 17_328_152, download: 6_039_111, sha256: "e7eedec6a6f26dc39dc948276a75ef6d2bee3fff944d874ceed0bbd3b97bff40" },
        Asset { file: "DirectML.dll", url: DIRECTML, entry: Some("bin/x64-win/DirectML.dll"), size: 18_527_776, download: 9_332_741, sha256: "9c9e6d822561c6c41b90e6994b3e8857cf1d66dbfb1e0c4c799c7c89b4e92da1" },
    ],
});
#[cfg(all(windows, target_arch = "aarch64"))]
pub const RUNTIME: Option<Runtime> = Some(Runtime {
    dir: "onnxruntime-1.24.4-dml",
    assets: &[
        Asset { file: "onnxruntime.dll", url: ORT_DML, entry: Some("runtimes/win-arm64/native/onnxruntime.dll"), size: 17_546_784, download: 5_908_897, sha256: "939fa0be435d253eadd9e394ee94ad6b6ac1878c83b64118bb4bda669eb0e28c" },
        Asset { file: "DirectML.dll", url: DIRECTML, entry: Some("bin/arm64-win/DirectML.dll"), size: 18_444_832, download: 9_202_115, sha256: "77b0db83ff903f2323f5caf538499d75af6038bbea23b7959f7d232d9a4ab9d4" },
    ],
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const RUNTIME: Option<Runtime> = Some(Runtime {
    dir: "onnxruntime-1.24.4",
    assets: &[Asset { file: "libonnxruntime.so", url: ORT_CPU, entry: Some("runtimes/linux-x64/native/libonnxruntime.so"), size: 22_159_232, download: 7_950_245, sha256: "d132535d051344ff5c64c9c200004150559049a81ed330eb4422c1962fb6b7e4" }],
});
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const RUNTIME: Option<Runtime> = Some(Runtime {
    dir: "onnxruntime-1.24.4",
    assets: &[Asset { file: "libonnxruntime.so", url: ORT_CPU, entry: Some("runtimes/linux-arm64/native/libonnxruntime.so"), size: 18_625_376, download: 6_977_175, sha256: "52b2a0e75e79468404284fec38ad5ee1a7a996232274f5e1b84f3e793fb07554" }],
});
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const RUNTIME: Option<Runtime> = Some(Runtime {
    dir: "onnxruntime-1.24.4",
    assets: &[Asset { file: "libonnxruntime.dylib", url: ORT_CPU, entry: Some("runtimes/osx-arm64/native/libonnxruntime.dylib"), size: 35_451_632, download: 9_742_969, sha256: "0db33e160224e480c17932799d1dfaea59853b8e722b57bf61932c87e03586f0" }],
});
#[cfg(not(any(all(windows, any(target_arch = "x86_64", target_arch = "aarch64")), all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")), all(target_os = "macos", target_arch = "aarch64"))))]
pub const RUNTIME: Option<Runtime> = None;

#[cfg(windows)]
pub const RUNTIME_LIB: &str = "onnxruntime.dll";
#[cfg(target_os = "macos")]
pub const RUNTIME_LIB: &str = "libonnxruntime.dylib";
#[cfg(not(any(windows, target_os = "macos")))]
pub const RUNTIME_LIB: &str = "libonnxruntime.so";

pub fn runtime_dir(dir: &Path) -> PathBuf {
    dir.join(RUNTIME.as_ref().map_or("onnxruntime", |r| r.dir))
}

pub fn model_path(dir: &Path, m: &Model) -> PathBuf {
    dir.join("models").join(m.file)
}

/// Everything Sing needs with the chosen model, and where each goes.
fn plan(dir: &Path) -> Vec<(PathBuf, Asset)> {
    plan_for(dir, super::current_model())
}

fn plan_for(dir: &Path, m: &Model) -> Vec<(PathBuf, Asset)> {
    let Some(rt) = RUNTIME.as_ref() else { return Vec::new() };
    let model = Asset { file: m.file, url: m.url, entry: None, size: m.size, download: m.size, sha256: m.sha256 };
    rt.assets.iter().map(|a| (runtime_dir(dir).join(a.file), *a)).chain([(model_path(dir, m), model)]).collect()
}

/// The file is there at its size (its hash is checked as it's downloaded, before its first
/// use in each session, and again by the next install).
fn in_place(p: &Path, a: &Asset) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.len() == a.size)
}

/// What's left to download, in bytes.
pub fn download_size() -> u64 {
    plan(&super::dir()).iter().filter(|(p, a)| !in_place(p, a)).map(|(_, a)| a.download).sum()
}

/// 0: not looked yet; 1: no; 2: yes.
static INSTALLED: AtomicU8 = AtomicU8::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static DONE: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(0);
static ERROR: Mutex<Option<String>> = Mutex::new(None);
/// Files whose SHA-256 was checked this session.
static CHECKED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
/// A file was found damaged (and deleted): the download is offered again to repair it.
static DAMAGED: AtomicBool = AtomicBool::new(false);
/// Sing's files are being removed: no install starts meanwhile.
static REMOVING: AtomicBool = AtomicBool::new(false);

/// Everything is in place for the chosen model (looked up once, then after each install,
/// removal or change of model).
pub fn installed() -> bool {
    match INSTALLED.load(Ordering::Relaxed) {
        0 => {
            let dir = super::dir();
            let plan = plan(&dir);
            let yes = !plan.is_empty() && plan.iter().all(|(p, a)| in_place(p, a));
            INSTALLED.store(if yes { 2 } else { 1 }, Ordering::Relaxed);
            yes
        }
        v => v == 2,
    }
}

/// Installed, as last looked (never looks itself: for the audio thread).
pub fn ready() -> bool {
    INSTALLED.load(Ordering::Relaxed) == 2
}

/// Look again next time (the files changed).
pub fn refresh() {
    INSTALLED.store(0, Ordering::Relaxed);
}

pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Bytes downloaded so far, of how many.
pub fn progress() -> (u64, u64) {
    (DONE.load(Ordering::Relaxed), TOTAL.load(Ordering::Relaxed))
}

/// Why the last install failed.
pub fn error() -> Option<String> {
    ERROR.lock().unwrap().clone()
}

pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// A file was damaged, so Sing has to be downloaded again.
pub fn damaged() -> bool {
    DAMAGED.load(Ordering::Relaxed)
}

fn sha256_of(p: &Path) -> std::io::Result<String> {
    let mut sha = Sha256::new();
    std::io::copy(&mut std::fs::File::open(p)?, &mut sha)?;
    Ok(format!("{:x}", sha.finalize()))
}

fn mark_checked(p: &Path) {
    CHECKED.lock().unwrap().get_or_insert_default().insert(p.to_owned());
}

/// Check `m`'s files against their SHA-256 before their first use this session (a worker
/// thread's job: it reads some 100 MB). A damaged one is deleted, and Sing counts as not
/// installed, so the download is offered again.
pub fn verify(m: &Model) -> anyhow::Result<()> {
    verify_in(&super::dir(), m)
}

fn verify_in(dir: &Path, m: &Model) -> anyhow::Result<()> {
    // A repair download may be putting them in place.
    anyhow::ensure!(!running(), "sing: its download is going");
    let mut bad = Vec::new();
    // Kept until the others are checked and Sing's state is up to date.
    let mut stuck = None;
    for (path, asset) in plan_for(dir, m) {
        if CHECKED.lock().unwrap().as_ref().is_some_and(|c| c.contains(&path)) {
            continue;
        }
        match sha256_of(&path) {
            Ok(sha) if sha == asset.sha256 => {
                mark_checked(&path);
                continue;
            }
            // Unreadable for now (a virus scanner has it open, say): not damaged.
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                stuck = Some(anyhow::Error::from(e).context(format!("sing: read {}", asset.file)));
                continue;
            }
            res => log::warn!("sing: {} is damaged ({}), it has to be downloaded again", asset.file, res.map_or_else(|e| e.to_string(), |sha| format!("its SHA-256 is {sha}"))),
        }
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            // Left in place at its size, it still counts as installed: said, not offered.
            Err(e) => stuck = Some(anyhow::Error::from(e).context(format!("sing: remove the damaged {}", asset.file))),
        }
        bad.push(asset.file);
    }
    if bad.is_empty() {
        return stuck.map_or(Ok(()), Err);
    }
    DAMAGED.store(true, Ordering::Relaxed);
    refresh();
    installed();
    // Songs waiting on a job this ended start again once Sing is repaired.
    super::CTL.renew();
    match stuck {
        Some(e) => Err(e),
        None => anyhow::bail!("sing: damaged: {}", bad.join(", ")),
    }
}

/// Claim the install: `false` if one is going already, Sing's files are being removed (or
/// Sing can't run here). The caller then runs [`run`].
pub fn begin() -> bool {
    if RUNTIME.is_none() || RUNNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    if REMOVING.load(Ordering::SeqCst) {
        RUNNING.store(false, Ordering::SeqCst);
        return false;
    }
    CANCEL.store(false, Ordering::Relaxed);
    *ERROR.lock().unwrap() = None;
    DONE.store(0, Ordering::Relaxed);
    TOTAL.store(download_size(), Ordering::Relaxed);
    true
}

/// Stop a download going (waiting until it has), and start none, while `remove` runs.
pub fn removing<T>(remove: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
    REMOVING.store(true, Ordering::SeqCst);
    cancel();
    let mut res = Err(std::io::Error::other("a download is still going"));
    // It stops within a moment: it watches for the cancel even while it waits on the network.
    for _ in 0..300 {
        if !RUNNING.load(Ordering::SeqCst) {
            res = remove();
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    *CHECKED.lock().unwrap() = None;
    DAMAGED.store(false, Ordering::Relaxed);
    refresh();
    REMOVING.store(false, Ordering::SeqCst);
    res
}

/// Download what's missing. After [`begin`].
pub async fn run(http: reqwest::Client) {
    let res = install(&http, &super::dir()).await;
    refresh();
    installed();
    match res {
        Ok(()) => {
            // A repair: songs whose job ended on the damage start a new one.
            if DAMAGED.swap(false, Ordering::Relaxed) {
                super::CTL.renew();
            }
            log::info!("sing: installed");
        }
        Err(_) if CANCEL.load(Ordering::Relaxed) => log::info!("sing: install cancelled"),
        Err(e) => {
            log::warn!("sing: install failed: {e:#}");
            *ERROR.lock().unwrap() = Some(format!("{e:#}"));
        }
    }
    RUNNING.store(false, Ordering::SeqCst);
}

async fn install(http: &reqwest::Client, dir: &Path) -> anyhow::Result<()> {
    for (path, asset) in plan(dir) {
        if in_place(&path, &asset) {
            // Damaged since (or not the pinned file): downloaded again.
            let p = path.clone();
            let sha = tokio::task::spawn_blocking(move || sha256_of(&p)).await??;
            if sha == asset.sha256 {
                mark_checked(&path);
                continue;
            }
            log::warn!("sing: {} isn't the file it should be, downloading it again", asset.file);
        }
        log::info!("sing: downloading {}", asset.file);
        std::fs::create_dir_all(path.parent().expect("a folder"))?;
        let part = path.with_extension("part");
        let res = fetch(http, &asset, &part).await;
        if let Err(e) = res {
            let _ = std::fs::remove_file(&part);
            return Err(e.context(format!("{} from {}", asset.file, asset.url)));
        }
        if let Err(e) = std::fs::rename(&part, &path) {
            let _ = std::fs::remove_file(&part);
            return Err(anyhow::Error::from(e).context(format!("put {} in place", asset.file)));
        }
        mark_checked(&path);
    }
    Ok(())
}

/// `f`, unless the install is cancelled first (it may be waiting on a slow server).
async fn or_cancel<T>(f: impl std::future::Future<Output = reqwest::Result<T>>) -> anyhow::Result<T> {
    let cancelled = async {
        while !CANCEL.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::select! {
        r = f => Ok(r?),
        () = cancelled => anyhow::bail!("cancelled"),
    }
}

/// One file, checked, into `part`.
async fn fetch(http: &reqwest::Client, a: &Asset, part: &Path) -> anyhow::Result<()> {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::fs::File::create(part)?);
    let mut sha = Sha256::new();
    let mut size = 0u64;
    match a.entry {
        None => {
            get(http, a.url, None, a.size, |chunk| {
                sha.update(chunk);
                size += chunk.len() as u64;
                out.write_all(chunk)
            })
            .await?;
        }
        Some(name) => {
            let tail = get_all(http, a.url, "-65536", 65_536).await?;
            let (cd_off, cd_size) = find_eocd(&tail)?;
            anyhow::ensure!(cd_size <= 4 << 20, "the package's directory is {cd_size} bytes");
            let cd = get_all(http, a.url, &format!("{cd_off}-{}", cd_off + cd_size - 1), cd_size).await?;
            let e = find_entry(&cd, name)?;
            anyhow::ensure!(e.size == a.size && e.comp == a.download, "{name} is {} bytes ({} packed), not {} ({})", e.size, e.comp, a.size, a.download);
            let local = get_all(http, a.url, &format!("{}-{}", e.local, e.local + 29), 30).await?;
            let start = e.local + data_offset(&local)?;
            let mut packed = Vec::with_capacity(e.comp as usize);
            get(http, a.url, Some(format!("{start}-{}", start + e.comp - 1)), e.comp, |chunk| {
                packed.extend_from_slice(chunk);
                Ok(())
            })
            .await?;
            let file = tokio::task::spawn_blocking(move || inflate(e.method, &packed, e.size)).await??;
            sha.update(&file);
            size = file.len() as u64;
            out.write_all(&file)?;
        }
    }
    out.flush()?;
    check(&format!("{:x}", sha.finalize()), size, a)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

/// The file's size and SHA-256 are the pinned ones.
fn check(sha: &str, size: u64, a: &Asset) -> anyhow::Result<()> {
    anyhow::ensure!(size == a.size, "{} is {size} bytes, not {}", a.file, a.size);
    anyhow::ensure!(sha == a.sha256, "{}'s SHA-256 is {sha}, not {}", a.file, a.sha256);
    Ok(())
}

/// A range of `url` (or all of it), chunk by chunk, counted in the progress. No more than
/// `limit` bytes are taken.
async fn get(http: &reqwest::Client, url: &str, range: Option<String>, limit: u64, mut sink: impl FnMut(&[u8]) -> std::io::Result<()>) -> anyhow::Result<()> {
    let mut req = http.get(url);
    if let Some(r) = &range {
        req = req.header(reqwest::header::RANGE, format!("bytes={r}"));
    }
    let mut resp = or_cancel(req.send()).await?.error_for_status()?;
    anyhow::ensure!(range.is_none() || resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the server sent all of the file, not the part asked for");
    let mut got = 0u64;
    while let Some(chunk) = or_cancel(resp.chunk()).await? {
        anyhow::ensure!(!CANCEL.load(Ordering::Relaxed), "cancelled");
        got += chunk.len() as u64;
        anyhow::ensure!(got <= limit, "the server sent more than {limit} bytes");
        sink(&chunk)?;
        DONE.fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    anyhow::ensure!(!CANCEL.load(Ordering::Relaxed), "cancelled");
    Ok(())
}

/// A small range, of at most `limit` bytes, not counted in the progress.
async fn get_all(http: &reqwest::Client, url: &str, range: &str, limit: u64) -> anyhow::Result<Vec<u8>> {
    let mut resp = or_cancel(http.get(url).header(reqwest::header::RANGE, format!("bytes={range}")).send()).await?.error_for_status()?;
    anyhow::ensure!(resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the server sent all of the file, not the part asked for");
    let mut out = Vec::new();
    while let Some(chunk) = or_cancel(resp.chunk()).await? {
        anyhow::ensure!(out.len() as u64 + chunk.len() as u64 <= limit, "the server sent more than {limit} bytes");
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

fn u16_at(b: &[u8], i: usize) -> anyhow::Result<u16> {
    Ok(u16::from_le_bytes(b.get(i..i + 2).ok_or_else(|| anyhow::anyhow!("a cut-off zip"))?.try_into()?))
}

fn u32_at(b: &[u8], i: usize) -> anyhow::Result<u32> {
    Ok(u32::from_le_bytes(b.get(i..i + 4).ok_or_else(|| anyhow::anyhow!("a cut-off zip"))?.try_into()?))
}

/// The central directory's offset and size, from the zip's end.
fn find_eocd(tail: &[u8]) -> anyhow::Result<(u64, u64)> {
    let i = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(|| anyhow::anyhow!("not a zip"))?;
    let (size, off) = (u32_at(tail, i + 12)?, u32_at(tail, i + 16)?);
    anyhow::ensure!(size != u32::MAX && off != u32::MAX && size > 0, "a zip64 file");
    Ok((off as u64, size as u64))
}

#[derive(Debug, PartialEq)]
struct Entry {
    method: u16,
    comp: u64,
    size: u64,
    /// Its local header's offset.
    local: u64,
}

fn find_entry(cd: &[u8], name: &str) -> anyhow::Result<Entry> {
    let mut p = 0;
    while cd.get(p..p + 4) == Some(b"PK\x01\x02") {
        let (nl, el, cl) = (u16_at(cd, p + 28)? as usize, u16_at(cd, p + 30)? as usize, u16_at(cd, p + 32)? as usize);
        if cd.get(p + 46..p + 46 + nl) == Some(name.as_bytes()) {
            let e = Entry { method: u16_at(cd, p + 10)?, comp: u32_at(cd, p + 20)? as u64, size: u32_at(cd, p + 24)? as u64, local: u32_at(cd, p + 42)? as u64 };
            anyhow::ensure!(e.comp != u32::MAX as u64 && e.size != u32::MAX as u64 && e.local != u32::MAX as u64, "a zip64 entry");
            return Ok(e);
        }
        p += 46 + nl + el + cl;
    }
    anyhow::bail!("{name} isn't in the package")
}

/// Where an entry's data starts, from its local header.
fn data_offset(local: &[u8]) -> anyhow::Result<u64> {
    anyhow::ensure!(local.get(..4) == Some(b"PK\x03\x04"), "not a zip entry");
    Ok(30 + u16_at(local, 26)? as u64 + u16_at(local, 28)? as u64)
}

fn inflate(method: u16, data: &[u8], size: u64) -> anyhow::Result<Vec<u8>> {
    match method {
        0 => Ok(data.to_vec()),
        8 => {
            let mut out = Vec::with_capacity(size as usize);
            flate2::read::DeflateDecoder::new(data).take(size + 1).read_to_end(&mut out)?;
            Ok(out)
        }
        m => anyhow::bail!("compression method {m}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data, deflate) in files {
            let m = if *deflate { zip::CompressionMethod::Deflated } else { zip::CompressionMethod::Stored };
            z.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(m)).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_file_is_read_out_of_a_zip_by_its_ranges() {
        let big: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let zip = zip_of(&[("readme.txt", b"hello", false), ("runtimes/win-x64/native/onnxruntime.dll", &big, true), ("other", b"x", true)]);
        let tail = &zip[zip.len().saturating_sub(65_536)..];
        let (off, size) = find_eocd(tail).unwrap();
        let cd = &zip[off as usize..(off + size) as usize];
        for (name, want) in [("runtimes/win-x64/native/onnxruntime.dll", &big[..]), ("readme.txt", b"hello")] {
            let e = find_entry(cd, name).unwrap();
            assert_eq!(e.size, want.len() as u64);
            let start = (e.local + data_offset(&zip[e.local as usize..e.local as usize + 30]).unwrap()) as usize;
            let got = inflate(e.method, &zip[start..start + e.comp as usize], e.size).unwrap();
            assert_eq!(got, want);
        }
        assert!(find_entry(cd, "missing").is_err());
        assert!(find_eocd(b"not a zip at all").is_err());
    }

    #[test]
    fn only_the_pinned_file_is_taken() {
        let a = Asset { file: "x", url: "", entry: None, size: 3, download: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" };
        let sha = |b: &[u8]| format!("{:x}", Sha256::digest(b));
        assert!(check(&sha(b"abc"), 3, &a).is_ok());
        assert!(check(&sha(b"abd"), 3, &a).is_err());
        assert!(check(&sha(b"abc"), 4, &a).is_err());
    }

    #[test]
    fn the_plan_puts_each_file_in_sing_s_folder() {
        let dir = Path::new("sing");
        let plan = plan(dir);
        if RUNTIME.is_none() {
            return assert!(plan.is_empty());
        }
        assert!(plan.iter().any(|(p, _)| *p == model_path(dir, super::super::current_model())));
        assert!(plan.iter().any(|(p, _)| *p == runtime_dir(dir).join(RUNTIME_LIB)));
        assert!(plan.iter().all(|(_, a)| a.sha256.len() == 64 && a.download > 0));
    }

    #[test]
    fn a_damaged_file_is_deleted_before_its_first_use() {
        let dir = std::env::temp_dir().join(format!("ytm-sing-verify-{}", std::process::id()));
        let plan = plan(&dir);
        if plan.is_empty() {
            return;
        }
        for (p, a) in &plan {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, a.file).unwrap();
        }
        assert!(verify_in(&dir, super::super::current_model()).is_err());
        assert!(damaged());
        assert!(plan.iter().all(|(p, _)| !p.exists()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The real download (some 70 MB): `cargo test sing_downloads -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn sing_downloads_into_a_folder() {
        let dir = std::env::temp_dir().join(format!("ytm-sing-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install(&reqwest::Client::new(), &dir).await.unwrap();
        for (p, a) in plan(&dir) {
            assert_eq!(std::fs::metadata(&p).unwrap().len(), a.size, "{}", p.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
