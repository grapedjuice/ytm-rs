//! Starting, talking to and stopping the Sing worker (`worker.rs`). One worker at a time,
//! shared by every song that needs vocals. A worker that crashes, hangs (a GPU reset) or
//! can't start on the GPU is replaced by one on the CPU, which is remembered.

use std::io::{BufReader, BufWriter};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};

use anyhow::Context;

use super::proto;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ep {
    Cpu,
    DirectMl,
    CoreMl,
}

impl Ep {
    /// The GPU path this platform has, if any.
    pub fn preferred() -> Ep {
        if cfg!(windows) {
            Ep::DirectMl
        } else if cfg!(target_os = "macos") {
            Ep::CoreMl
        } else {
            Ep::Cpu
        }
    }

    pub fn arg(self) -> &'static str {
        match self {
            Ep::Cpu => "cpu",
            Ep::DirectMl => "dml",
            Ep::CoreMl => "coreml",
        }
    }

    pub fn from_arg(s: &str) -> Option<Ep> {
        [Ep::Cpu, Ep::DirectMl, Ep::CoreMl].into_iter().find(|e| e.arg() == s)
    }

    pub fn code(self) -> u32 {
        self as u32
    }
}

/// A running worker.
pub trait Conn: Send {
    fn separate(&mut self, rate: u32, l: &[f32], r: &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)>;
}

type Spawn = Box<dyn FnMut(Ep) -> anyhow::Result<Box<dyn Conn>> + Send>;

pub struct Client {
    spawn: Spawn,
    conn: Option<Box<dyn Conn>>,
    preferred: Ep,
    /// The GPU failed: the CPU from now on. Saved by `on_fallback`.
    cpu: bool,
    on_fallback: Box<dyn FnMut() + Send>,
}

impl Client {
    pub fn new(spawn: Spawn, preferred: Ep, cpu: bool, on_fallback: Box<dyn FnMut() + Send>) -> Self {
        Self { spawn, conn: None, preferred, cpu: cpu || preferred == Ep::Cpu, on_fallback }
    }

    pub fn ep(&self) -> Ep {
        if self.cpu { Ep::Cpu } else { self.preferred }
    }

    pub fn running(&self) -> bool {
        self.conn.is_some()
    }

    /// Stop the worker, giving back all its memory. The next segment starts another.
    pub fn stop(&mut self) {
        self.conn = None;
    }

    fn fall_back(&mut self, e: &anyhow::Error) {
        log::warn!("sing: {} worker failed, using the CPU from now on: {e:#}", self.ep().arg());
        self.cpu = true;
        (self.on_fallback)();
    }

    /// A segment's vocal. A failing GPU worker is replaced by a CPU one; a failing CPU
    /// worker is restarted once.
    pub fn separate(&mut self, rate: u32, l: &[f32], r: &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
        let mut last = None;
        for _ in 0..3 {
            let ep = self.ep();
            if self.conn.is_none() {
                match (self.spawn)(ep) {
                    Ok(c) => self.conn = Some(c),
                    Err(e) if ep != Ep::Cpu => {
                        self.fall_back(&e);
                        last = Some(e);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            let Some(conn) = self.conn.as_mut() else { continue };
            match conn.separate(rate, l, r) {
                Ok(v) => return Ok(v),
                Err(e) => {
                    self.conn = None;
                    if ep != Ep::Cpu {
                        self.fall_back(&e);
                    } else {
                        log::warn!("sing: worker failed: {e:#}");
                    }
                    last = Some(e);
                }
            }
        }
        Err(last.unwrap_or_else(|| anyhow::anyhow!("sing: no worker")))
    }
}

/// The worker process, killed when dropped.
pub struct ChildConn {
    child: Arc<Mutex<Child>>,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl Drop for ChildConn {
    fn drop(&mut self) {
        let mut c = self.child.lock().unwrap_or_else(|e| e.into_inner());
        let _ = c.kill();
        let _ = c.wait();
    }
}

impl Conn for ChildConn {
    fn separate(&mut self, rate: u32, l: &[f32], r: &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
        proto::write_request(&mut self.stdin, rate, l, r).context("sing: write to the worker")?;
        proto::read_vocal(&mut self.stdout, l.len()).context("sing: read from the worker")
    }
}

/// CPU threads for a CPU worker: half the cores, 2 to 4.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(2, 4)
}

/// Start a worker on `ep` and wait for it to load its model. `killer` gets its process,
/// for a watchdog to kill a hung one (its pipes then end with an error).
pub fn spawn_child(ep: Ep, killer: &Mutex<Option<Arc<Mutex<Child>>>>) -> anyhow::Result<Box<dyn Conn>> {
    let dir = super::dir();
    let runtime = super::install::runtime_dir(&dir);
    let model = super::install::model_path(&dir, super::DEFAULT_MODEL);
    let exe = std::env::current_exe().context("sing: the app's own path")?;
    let log = std::fs::File::create(dir.join("worker.log")).map(Stdio::from).unwrap_or_else(|_| Stdio::null());
    let mut cmd = Command::new(exe);
    cmd.arg(super::worker::FLAG)
        .arg(&runtime)
        .arg(&model)
        .arg(super::DEFAULT_MODEL.id)
        .arg(ep.arg())
        .arg(threads().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    let mut child = cmd.spawn().context("sing: start the worker")?;
    let stdin = BufWriter::with_capacity(1 << 20, child.stdin.take().context("sing: worker stdin")?);
    let stdout = BufReader::with_capacity(1 << 20, child.stdout.take().context("sing: worker stdout")?);
    let child = Arc::new(Mutex::new(child));
    *killer.lock().unwrap() = Some(child.clone());
    let mut conn = ChildConn { child, stdin, stdout };
    let got = proto::read_ready(&mut conn.stdout).with_context(|| format!("sing: the {} worker didn't start", ep.arg()))?;
    if got != ep.code() {
        anyhow::bail!("sing: the worker started on {got}, not {}", ep.code());
    }
    log::info!("sing: worker running on {}", ep.arg());
    Ok(Box::new(conn))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A pretend worker: echoes the input halved, failing after `fail_after` segments.
    struct Fake {
        left: Option<usize>,
    }

    impl Conn for Fake {
        fn separate(&mut self, _rate: u32, l: &[f32], r: &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
            if let Some(n) = &mut self.left {
                if *n == 0 {
                    anyhow::bail!("crashed");
                }
                *n -= 1;
            }
            Ok((l.iter().map(|v| v * 0.5).collect(), r.iter().map(|v| v * 0.5).collect()))
        }
    }

    fn client(gpu: Option<Option<usize>>, cpu_fails: bool) -> (Client, Arc<Mutex<Vec<Ep>>>, Arc<AtomicUsize>) {
        let spawned = Arc::new(Mutex::new(Vec::new()));
        let fallbacks = Arc::new(AtomicUsize::new(0));
        let s = spawned.clone();
        let spawn: Spawn = Box::new(move |ep| {
            s.lock().unwrap().push(ep);
            match (ep, gpu) {
                (Ep::Cpu, _) if cpu_fails => anyhow::bail!("no CPU either"),
                (Ep::Cpu, _) => Ok(Box::new(Fake { left: None }) as Box<dyn Conn>),
                (_, None) => anyhow::bail!("DirectML: no device"),
                (_, Some(left)) => Ok(Box::new(Fake { left })),
            }
        });
        let f = fallbacks.clone();
        (Client::new(spawn, Ep::DirectMl, false, Box::new(move || _ = f.fetch_add(1, Ordering::Relaxed))), spawned, fallbacks)
    }

    #[test]
    fn a_working_gpu_worker_is_kept() {
        let (mut c, spawned, fallbacks) = client(Some(None), false);
        for _ in 0..3 {
            assert_eq!(c.separate(48_000, &[1.0], &[2.0]).unwrap(), (vec![0.5], vec![1.0]));
        }
        assert_eq!(*spawned.lock().unwrap(), [Ep::DirectMl]);
        assert_eq!(fallbacks.load(Ordering::Relaxed), 0);
        // Stopped (Sing off, idle): the next segment starts it again.
        c.stop();
        assert!(!c.running());
        c.separate(48_000, &[1.0], &[2.0]).unwrap();
        assert_eq!(*spawned.lock().unwrap(), [Ep::DirectMl, Ep::DirectMl]);
    }

    #[test]
    fn a_gpu_that_wont_start_falls_back_to_the_cpu() {
        let (mut c, spawned, fallbacks) = client(None, false);
        assert_eq!(c.separate(48_000, &[1.0], &[2.0]).unwrap(), (vec![0.5], vec![1.0]));
        assert_eq!(c.ep(), Ep::Cpu);
        assert_eq!(*spawned.lock().unwrap(), [Ep::DirectMl, Ep::Cpu]);
        assert_eq!(fallbacks.load(Ordering::Relaxed), 1);
        // And stays there after a stop.
        c.stop();
        c.separate(48_000, &[1.0], &[2.0]).unwrap();
        assert_eq!(*spawned.lock().unwrap(), [Ep::DirectMl, Ep::Cpu, Ep::Cpu]);
    }

    #[test]
    fn a_gpu_worker_crashing_mid_song_is_replaced_on_the_cpu() {
        let (mut c, spawned, fallbacks) = client(Some(Some(2)), false);
        for _ in 0..5 {
            // No segment is lost to the crash.
            assert_eq!(c.separate(48_000, &[1.0], &[2.0]).unwrap(), (vec![0.5], vec![1.0]));
        }
        assert_eq!(*spawned.lock().unwrap(), [Ep::DirectMl, Ep::Cpu]);
        assert_eq!(fallbacks.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_remembered_fallback_starts_on_the_cpu() {
        let s = Arc::new(Mutex::new(Vec::new()));
        let s2 = s.clone();
        let spawn: Spawn = Box::new(move |ep| {
            s2.lock().unwrap().push(ep);
            Ok(Box::new(Fake { left: None }) as Box<dyn Conn>)
        });
        let mut c = Client::new(spawn, Ep::DirectMl, true, Box::new(|| {}));
        c.separate(44_100, &[0.0], &[0.0]).unwrap();
        assert_eq!(*s.lock().unwrap(), [Ep::Cpu]);
    }

    #[test]
    fn nothing_working_is_an_error_not_a_loop() {
        let (mut c, spawned, _) = client(None, true);
        assert!(c.separate(48_000, &[1.0], &[2.0]).is_err());
        assert_eq!(*spawned.lock().unwrap(), [Ep::DirectMl, Ep::Cpu]);
    }
}
