//! Sing: turns the lead vocal down (0-100%) as a song plays, separated on this computer by
//! an MDX-Net model in a worker process (`worker.rs`), fetched on demand (`install.rs`).
//!
//! Nothing of it runs while it's off: the worker, ONNX Runtime and the model live in a child
//! process that's only started for Sing and stopped when it's turned off or left at 100%.
//! Each song's decoder is wrapped in a [`source::Sing`] that passes the song through
//! untouched until vocals for where it is are in; a thread per song decodes a second copy
//! ahead of playback and has the worker separate it (`source::feed`).

pub mod client;
pub mod fp16;
pub mod install;
pub mod proto;
pub mod source;
pub mod worker;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub use source::Sing;

/// MDX-Net models' rate and STFT hop.
pub const MODEL_RATE: u32 = 44_100;
pub const HOP: usize = 1024;

pub struct Model {
    pub id: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub n_fft: usize,
    pub dim_f: usize,
    pub dim_t: usize,
    pub compensate: f32,
    /// The model gives the vocal; otherwise the instrumental (the vocal is what's left).
    pub primary_vocals: bool,
}

impl Model {
    /// A segment, in samples at `MODEL_RATE`.
    pub fn seg_len(&self) -> usize {
        HOP * (self.dim_t - 1)
    }
}

macro_rules! uvr {
    ($file:literal) => {
        concat!("https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/", $file)
    };
}

/// The models Sing can use (UVR's model_data.json for their parameters), chosen in its card.
pub static MODELS: [Model; 2] = [
    // Takes out the lead vocal and keeps backing vocals and harmonies. A doubled or layered
    // lead can pass for backing and stay in.
    Model {
        id: "kara_2",
        file: "UVR_MDXNET_KARA_2.onnx",
        url: uvr!("UVR_MDXNET_KARA_2.onnx"),
        size: 52_786_726,
        sha256: "bf32e15105a09c0f7dddd2b67346146334d6f3ecb399ed7638eba2ab07cbf5f4",
        n_fft: 5120,
        dim_f: 2048,
        dim_t: 256,
        compensate: 1.065,
        primary_vocals: false,
    },
    // All vocals, backing ones too.
    Model {
        id: "kim_vocal_2",
        file: "Kim_Vocal_2.onnx",
        url: uvr!("Kim_Vocal_2.onnx"),
        size: 66_759_214,
        sha256: "ce74ef3b6a6024ce44211a07be9cf8bc6d87728cc852a68ab34eb8e58cde9c8b",
        n_fft: 7680,
        dim_f: 3072,
        dim_t: 256,
        compensate: 1.009,
        primary_vocals: true,
    },
];

/// All vocals: it works on every song, where the lead-only model misses some.
pub const DEFAULT_MODEL: u8 = 1;

pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

/// The model chosen.
pub fn current_model() -> &'static Model {
    &MODELS[CTL.model() as usize]
}

/// Choose the model by its id (an unknown one is ignored). Songs playing move over to it, and
/// the worker is started again with it for their next segment.
pub fn set_model(id: &str) {
    let Some(i) = MODELS.iter().position(|m| m.id == id) else { return };
    if CTL.set_model(i as u8) {
        log::info!("sing: using the {id} model");
        install::refresh();
        install::installed();
        stop_worker(false);
    }
}

/// Sing's folder in the app's data folder.
pub fn dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| crate::data_dir().join("sing")).clone()
}

/// Whether this platform can run Sing at all.
pub fn supported() -> bool {
    install::RUNTIME.is_some()
}

/// What the user set, read by every song's `Sing` as it plays.
pub static CTL: source::Ctl = source::Ctl::new();
/// Sing failed for good (no worker would start), for the UI.
static FAILED: Mutex<Option<String>> = Mutex::new(None);
/// Sing is on the CPU because the GPU failed, now or before.
static GPU_FAILED: AtomicBool = AtomicBool::new(false);
/// It failed, and the CPU hasn't finished a segment in its place yet.
static CPU_UNPROVEN: AtomicBool = AtomicBool::new(false);
/// The CPU has taken over from it, and the UI hasn't said so yet.
static FELL_BACK: AtomicBool = AtomicBool::new(false);

pub fn on() -> bool {
    CTL.on()
}

/// How much of the vocal is kept, 0-1.
pub fn set_level(v: f32) {
    CTL.set_level(v);
}

/// Turn Sing on or off. Off stops the worker at once, giving back its memory.
pub fn set_on(on: bool) {
    if on {
        *FAILED.lock().unwrap() = None;
        // Started here first: the audio thread, which sees `on` next, mustn't start it.
        engine();
        CTL.set_on(true);
    } else {
        CTL.set_on(false);
        stop_worker(true);
    }
}

/// The playing song can have Sing (not a podcast or a live stream).
pub fn track_ok() -> bool {
    CTL.track_ok()
}

/// The vocal is down now, and the limiter should catch what that brings out.
pub fn engaged() -> bool {
    CTL.engaged()
}

/// Sing is on below 100% for this song, but its vocal isn't in yet.
pub fn preparing() -> bool {
    CTL.preparing() && failed().is_none()
}

/// The playing song's vocals didn't line up with it, so it's left as it is.
pub fn out_of_step() -> bool {
    CTL.mismatch()
}

pub fn failed() -> Option<String> {
    FAILED.lock().unwrap().clone()
}

pub fn on_cpu_after_failure() -> bool {
    GPU_FAILED.load(Ordering::Relaxed)
}

/// Whether Sing has moved to the CPU since this was last asked.
pub fn take_fell_back() -> bool {
    FELL_BACK.swap(false, Ordering::Relaxed)
}

/// Go back to the GPU from the next segment on.
pub fn try_gpu_again() {
    log::info!("sing: trying the GPU again");
    if let Err(e) = std::fs::remove_file(cpu_fallback_file()) {
        log::warn!("sing: couldn't forget that the GPU failed: {e}");
    }
    let stopped = {
        let failed = FAILED.lock().unwrap();
        GPU_FAILED.store(false, Ordering::Relaxed);
        CPU_UNPROVEN.store(false, Ordering::Relaxed);
        failed.is_some()
    };
    // The CPU failed too: the song's feeder has given up, and only starts anew this way.
    if on() && stopped {
        set_on(false);
        set_on(true);
    }
}

/// The worker (and the shared client to it), started on the first segment.
struct Engine {
    client: Mutex<client::Client>,
    /// The worker's process, for the watchdog to kill a hung one.
    child: Mutex<Option<Arc<Mutex<std::process::Child>>>>,
    /// When the current segment went to the worker (ms since `start`), 0 = none.
    busy_since: AtomicU64,
    /// When the worker last finished a segment.
    last_used: Mutex<Instant>,
    start: Instant,
    jobs: crossbeam_channel::Sender<source::Job>,
    /// The model the running worker has loaded (`u8::MAX`: none yet).
    worker_model: AtomicU8,
    /// The model the segment going in is for: a worker started for it loads this one.
    job_model: AtomicU8,
    /// The worker was killed as Sing turned off: its connection is dropped before the next
    /// segment, not taken for a crash (which would move Sing to the processor until an update).
    killed: AtomicBool,
}

/// A worker taking longer than this on one segment is hung (a GPU reset, say).
const HUNG: Duration = Duration::from_secs(45);
/// A worker without work for this long is stopped (paused, or left at 100%).
const IDLE: Duration = Duration::from_secs(60);

fn cpu_fallback_file() -> PathBuf {
    dir().join("cpu-fallback")
}

/// Whether this version failed on the GPU before. Another one tries it again: a newer Sing
/// or graphics driver may do it, and on the CPU Sing can be slower than the song.
fn gpu_failed(file: &Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|v| v == crate::update::build_version())
}

fn note_gpu_failed(file: &Path) {
    let _ = std::fs::write(file, crate::update::build_version());
}

static ENGINE: LazyLock<Arc<Engine>> = LazyLock::new(|| {
    let (jobs, rx) = crossbeam_channel::unbounded::<source::Job>();
    let cpu = gpu_failed(&cpu_fallback_file());
    GPU_FAILED.store(cpu, Ordering::Relaxed);
    let engine = Arc::new_cyclic(|weak: &std::sync::Weak<Engine>| {
        let weak = weak.clone();
        let spawn = Box::new(move |ep| match weak.upgrade() {
            Some(e) => {
                let m = e.job_model.load(Ordering::Relaxed);
                let conn = client::spawn_child(ep, &MODELS[m as usize], &e.child)?;
                e.worker_model.store(m, Ordering::Relaxed);
                Ok(conn)
            }
            None => anyhow::bail!("sing: shutting down"),
        });
        let on_fallback = Box::new(|| {
            let _ = std::fs::create_dir_all(dir());
            note_gpu_failed(&cpu_fallback_file());
            GPU_FAILED.store(true, Ordering::Relaxed);
            CPU_UNPROVEN.store(true, Ordering::Relaxed);
        });
        Engine {
            client: Mutex::new(client::Client::new(spawn, client::Ep::preferred(), cpu, on_fallback)),
            child: Mutex::new(None),
            busy_since: AtomicU64::new(0),
            last_used: Mutex::new(Instant::now()),
            start: Instant::now(),
            jobs,
            worker_model: AtomicU8::new(u8::MAX),
            job_model: AtomicU8::new(CTL.model()),
            killed: AtomicBool::new(false),
        }
    });
    // Each song's feeder on a thread of its own: they wait on downloads and the worker.
    std::thread::Builder::new()
        .name("sing-jobs".into())
        .spawn(move || {
            for job in rx {
                let _ = std::thread::Builder::new().name("sing-feed".into()).spawn(move || source::feed(job));
            }
        })
        .expect("sing: start its thread");
    let e = engine.clone();
    std::thread::Builder::new().name("sing-watch".into()).spawn(move || watch(&e)).expect("sing: start its thread");
    engine
});

fn engine() -> &'static Arc<Engine> {
    &ENGINE
}

/// Stops the worker when it's not wanted, or hung.
fn watch(e: &Engine) {
    loop {
        std::thread::sleep(Duration::from_millis(500));
        CTL.log_notes();
        let busy = e.busy_since.load(Ordering::Relaxed);
        if busy > 0 && e.start.elapsed().saturating_sub(Duration::from_millis(busy)) > HUNG {
            log::warn!("sing: the worker hung, stopping it");
            if let Some(c) = e.child.lock().unwrap().as_ref() {
                let _ = c.lock().unwrap_or_else(|p| p.into_inner()).kill();
            }
            // Its pipe now fails, and the client counts that as a crash. Looked at again in
            // a while, should killing it not have ended the segment.
            e.busy_since.store((e.start.elapsed().as_millis() as u64).max(1), Ordering::Relaxed);
            continue;
        }
        let idle = e.last_used.lock().unwrap().elapsed() > IDLE;
        if (!on() || idle)
            && let Ok(mut c) = e.client.try_lock()
            && c.running()
        {
            log::info!("sing: stopping the worker ({})", if on() { "idle" } else { "off" });
            c.stop();
            *e.child.lock().unwrap() = None;
        }
    }
}

/// Stop the worker now if it's free. `kill`: one busy with a segment is killed too (Sing
/// turned off: nothing it's making is wanted); otherwise the watcher stops it right after.
fn stop_worker(kill: bool) {
    let Some(e) = LazyLock::get(&ENGINE) else { return };
    match e.client.try_lock() {
        Ok(mut c) => {
            if c.running() {
                log::info!("sing: stopping the worker (off)");
            }
            c.stop();
            *e.child.lock().unwrap() = None;
        }
        Err(_) if kill => {
            if let Some(c) = e.child.lock().unwrap().as_ref() {
                log::info!("sing: stopping the worker mid-segment (off)");
                e.killed.store(true, Ordering::SeqCst);
                let _ = c.lock().unwrap_or_else(|p| p.into_inner()).kill();
            }
        }
        Err(_) => {}
    }
}

/// A segment's vocal from the worker, starting it if needed. `wanted`: the song still wants
/// it (looked at again once the worker is free: another song's segment may have been in it).
fn separate(rate: u32, l: &[f32], r: &[f32], wanted: &dyn Fn() -> bool) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
    let e = engine();
    // Waited for without queuing: a song jumped in or left lets go of its segment at once,
    // even while another's is in a hung worker.
    let mut c = loop {
        match e.client.try_lock() {
            Ok(c) => break c,
            Err(std::sync::TryLockError::Poisoned(p)) => break p.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) if !wanted() => anyhow::bail!("sing: cancelled"),
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    if !wanted() {
        anyhow::bail!("sing: cancelled");
    }
    if e.killed.swap(false, Ordering::SeqCst) {
        c.stop();
    }
    if !on_cpu_after_failure() {
        c.try_gpu();
    }
    // Another model chosen since it started (a segment was in it as it was chosen).
    let model = CTL.model();
    if c.running() && e.worker_model.load(Ordering::Relaxed) != model {
        c.stop();
    }
    // Before a worker loads them, its files are checked (once a session). Damaged and
    // deleted, Sing offers its download again: not a failure of the worker.
    if !c.running()
        && let Err(err) = install::verify(&MODELS[model as usize])
    {
        if install::ready() && !install::running() {
            *FAILED.lock().unwrap() = Some(format!("{err:#}"));
        }
        return Err(err);
    }
    e.job_model.store(model, Ordering::Relaxed);
    let t = Instant::now();
    let res = loop {
        e.busy_since.store((e.start.elapsed().as_millis() as u64).max(1), Ordering::Relaxed);
        let res = c.separate(rate, l, r, wanted);
        let Err(err) = &res else { break res };
        // Stopped because it's no longer wanted: not a failure.
        if !wanted() {
            break res;
        }
        // Under the lock `try_gpu_again` takes: it came while the CPU had this segment, and the
        // GPU gets it now, or it finds the failure, and starts the song's vocals anew.
        let mut failed = FAILED.lock().unwrap();
        if on_cpu_after_failure() || !c.try_gpu() {
            *failed = Some(format!("{err:#}"));
            break res;
        }
    };
    log::debug!("sing: {:.1} s of song separated in {:.2} s", l.len() as f32 / rate as f32, t.elapsed().as_secs_f32());
    e.busy_since.store(0, Ordering::Relaxed);
    *e.last_used.lock().unwrap() = Instant::now();
    match &res {
        Err(_) => c.stop(),
        // Working again (on the processor, say): no longer failed.
        Ok(_) => {
            *FAILED.lock().unwrap() = None;
            if CPU_UNPROVEN.swap(false, Ordering::Relaxed) {
                FELL_BACK.store(true, Ordering::Relaxed);
            }
        }
    }
    res
}

/// Have a feeder start on a song's vocals (non-blocking: called from the audio thread).
fn start_job(job: source::Job) {
    let _ = engine().jobs.send(job);
}

/// Disk space Sing's files take.
pub fn disk_size() -> u64 {
    fn walk(p: &std::path::Path) -> u64 {
        std::fs::read_dir(p).map_or(0, |rd| {
            rd.flatten()
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => walk(&e.path()),
                    Ok(_) => e.metadata().map_or(0, |m| m.len()),
                    Err(_) => 0,
                })
                .sum()
        })
    }
    walk(&dir())
}

/// Turn Sing off and delete everything it downloaded.
pub fn uninstall() -> std::io::Result<()> {
    set_on(false);
    // A download going stops first, and none starts until it's all gone.
    install::removing(|| {
        // The worker's files are in use until it's gone.
        for _ in 0..20 {
            stop_worker(true);
            if LazyLock::get(&ENGINE).is_none_or(|e| e.client.try_lock().is_ok_and(|c| !c.running())) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        match std::fs::remove_dir_all(dir()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{gpu_failed, note_gpu_failed};

    #[test]
    fn a_gpu_that_failed_is_tried_again_by_another_version() {
        let file = std::env::temp_dir().join(format!("ytm-sing-cpu-fallback-{}", std::process::id()));
        assert!(!gpu_failed(&file));
        note_gpu_failed(&file);
        assert!(gpu_failed(&file));
        // Up to 0.5.2 the file was empty.
        for other in ["", "0.0.1"] {
            std::fs::write(&file, other).unwrap();
            assert!(!gpu_failed(&file), "{other:?}");
        }
        std::fs::remove_file(&file).unwrap();
    }
}
