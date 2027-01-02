//! Solves the challenges on signed-in stream URLs (the `sig` signature and the `n`
//! throttling parameter) with yt-dlp's EJS solver, run in an embedded QuickJS, so no
//! Node or yt-dlp process is involved.
//!
//! A player script is preprocessed once per player version and cached on disk, along
//! with its compiled bytecode (source and debug info stripped). Loading that takes a
//! fraction of parsing the 4 MB script, so the worker thread can exit soon after each
//! burst of solves and give QuickJS's ~20 MB back instead of holding it all session.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, Sender};
use rquickjs::{Context, Runtime, qjs};
use tokio::sync::oneshot;

/// yt-dlp/ejs 0.9.0 (Unlicense; the lib bundles meriyah 7.4.2, ISC, and astring 1.9.0, MIT).
const LIB: &str = include_str!("../assets/ejs/yt.solver.lib.min.js");
const CORE: &str = include_str!("../assets/ejs/yt.solver.core.js");
/// What the lib needs that QuickJS doesn't have: it copies syntax tree nodes, plain data.
const SHIM: &str = "globalThis.structuredClone ??= (x) => JSON.parse(JSON.stringify(x));";
/// Their version, which names the folder of the players they prepared: another's aren't
/// solved with.
const EJS: &str = "0.9.0";
/// A song's resolve and the next one's prefetch solve within seconds of each other.
const IDLE: Duration = Duration::from_secs(20);
/// YouTube rolls out new player versions every few days.
const PLAYER_TTL: Duration = Duration::from_secs(3600);
/// Far longer than preparing a player or a solve takes, even on a slow machine.
const JS_LIMIT: Duration = Duration::from_secs(60);

/// The player versions kept prepared on disk for each script (~4 MB each): YouTube goes
/// back and forth between two while it rolls one out.
const KEPT: usize = 2;

/// Which of a player version's scripts: a client is answered with challenges for its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    /// The web clients'.
    Web,
    /// The TV clients', whose signature timestamp has 8 digits.
    Tv,
}

impl Script {
    fn path(self) -> &'static str {
        match self {
            Self::Web => "player_ias.vflset/en_US/base.js",
            Self::Tv => "player_ias_tcl.vflset/en_US/base.js",
        }
    }

    /// The name of player `id`'s files, without their extension.
    fn stem(self, id: &str) -> String {
        match self {
            Self::Web => id.to_owned(),
            Self::Tv => format!("{id}-tv"),
        }
    }

    fn of_stem(stem: &str) -> Self {
        if stem.ends_with("-tv") { Self::Tv } else { Self::Web }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub id: String,
    pub sts: u32,
    script: Script,
}

type Reply<T> = oneshot::Sender<anyhow::Result<T>>;

struct Job {
    path: PathBuf,
    n: Option<String>,
    sig: Option<String>,
    reply: Reply<(Option<String>, Option<String>)>,
}

/// The current player of one script.
#[derive(Default)]
struct Slot {
    /// Held while the version is checked and prepared, which is so done once for all.
    preparing: tokio::sync::Mutex<()>,
    /// Set meanwhile once the version turns out to be a new one, which is downloaded and
    /// preprocessed: seconds, where the check alone is a moment.
    new_version: AtomicBool,
    player: Mutex<Option<(Player, Instant)>>,
    /// When preparing a player last failed: each song would otherwise download
    /// base.js (~2.5 MB) and preprocess it again.
    failed: Mutex<Option<Instant>>,
}

impl Slot {
    fn fresh(&self) -> Option<Player> {
        self.player.lock().unwrap().as_ref().filter(|(_, at)| at.elapsed() < PLAYER_TTL).map(|(p, _)| p.clone())
    }
}

/// `Slot::new_version` set, until dropped: whoever asked for the player may stop waiting.
struct NewVersion<'a>(&'a AtomicBool);

impl<'a> NewVersion<'a> {
    fn of(slot: &'a Slot) -> Self {
        slot.new_version.store(true, Ordering::Relaxed);
        Self(&slot.new_version)
    }
}

impl Drop for NewVersion<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

pub struct Solver {
    dir: PathBuf,
    worker: Mutex<Option<Sender<Job>>>,
    web: Slot,
    tv: Slot,
    turns: Turns,
}

impl Solver {
    pub fn new(data_dir: &Path) -> Self {
        let all = data_dir.join("ejs");
        remove_other_versions(&all);
        let dir = all.join(EJS);
        // Only what writes that never finished left behind.
        crate::cache::trim(&dir, ".sts", u64::MAX, |_| true, |_, _| false);
        Self { dir, worker: Mutex::new(None), web: Slot::default(), tv: Slot::default(), turns: Turns::default() }
    }

    fn slot(&self, script: Script) -> &Slot {
        match script {
            Script::Web => &self.web,
            Script::Tv => &self.tv,
        }
    }

    /// The current player version, preprocessed and ready to solve with.
    pub async fn player(&self, http: &reqwest::Client, script: Script) -> anyhow::Result<Player> {
        let slot = self.slot(script);
        let _preparing = slot.preparing.lock().await;
        if let Some(p) = slot.fresh() {
            return Ok(p);
        }
        if slot.failed.lock().unwrap().is_some_and(|at| at.elapsed() < Duration::from_secs(600)) {
            anyhow::bail!("the player couldn't be prepared a moment ago");
        }
        let res = self.prepare(http, script).await;
        match &res {
            Ok(p) => *slot.player.lock().unwrap() = Some((p.clone(), Instant::now())),
            Err(_) => *slot.failed.lock().unwrap() = Some(Instant::now()),
        }
        res
    }

    async fn prepare(&self, http: &reqwest::Client, script: Script) -> anyhow::Result<Player> {
        let iframe = http.get("https://www.youtube.com/iframe_api").send().await?.error_for_status()?.text().await?;
        let id = player_id(&iframe).ok_or_else(|| anyhow::anyhow!("no player version in iframe_api"))?;
        let stem = script.stem(&id);
        let (js, noted) = (self.dir.join(format!("{stem}.js")), self.dir.join(format!("{stem}.sts")));
        let sts = match kept(&js, &noted) {
            Some(sts) => {
                // How long ago tells which versions were used last (`remove_old`).
                let _ = std::fs::File::options().write(true).open(&noted).and_then(|f| f.set_modified(std::time::SystemTime::now()));
                sts
            }
            None => {
                let _new = NewVersion::of(self.slot(script));
                let t = Instant::now();
                let url = format!("https://www.youtube.com/s/player/{id}/{}", script.path());
                let base = http.get(url).send().await?.error_for_status()?.text().await?;
                let sts = signature_timestamp(&base).ok_or_else(|| anyhow::anyhow!("no signatureTimestamp in player {stem}"))?;
                let pre = self.turns.take(script, move |stop| preprocess(&base, stop)).await.map_err(|e| e.context(format!("preparing player {stem}")))?;
                keep(&js, &noted, &pre, sts)?;
                remove_old(&self.dir, script);
                log::info!("player {stem} preprocessed in {:?}", t.elapsed());
                sts
            }
        };
        Ok(Player { id, sts, script })
    }

    /// A player has been prepared, so solving won't wait for a download and preprocess
    /// (an expired one only re-checks the version; a new version is rare). Still so while
    /// its version is being checked, but not while a new one is prepared.
    pub fn ready(&self, script: Script) -> bool {
        let slot = self.slot(script);
        !slot.new_version.load(Ordering::Relaxed) && slot.player.lock().unwrap().is_some()
    }

    /// The player prepared last, at once, and whether its version is due a check. One a
    /// little old still solves: its timestamp goes with the request.
    pub fn prepared(&self, script: Script) -> Option<(Player, bool)> {
        self.slot(script).player.lock().unwrap().as_ref().map(|(p, at)| (p.clone(), at.elapsed() >= PLAYER_TTL))
    }

    /// Prepare the current player and load it into the worker ahead of the first song.
    pub async fn warm(&self, http: &reqwest::Client, script: Script) -> anyhow::Result<()> {
        let player = self.player(http, script).await?;
        self.solve(&player, None, None).await.map(|_| ())
    }

    pub async fn solve(&self, player: &Player, n: Option<String>, sig: Option<String>) -> anyhow::Result<(Option<String>, Option<String>)> {
        let stem = player.script.stem(&player.id);
        let path = self.dir.join(format!("{stem}.js"));
        let (reply, rx) = oneshot::channel();
        self.send(Job { path: path.clone(), n: n.clone(), sig: sig.clone(), reply })?;
        let res = match rx.await {
            Ok(res) => res,
            // The worker hit its idle timeout just as the job arrived; a new one takes it.
            Err(_) => {
                let (reply, rx) = oneshot::channel();
                self.send(Job { path, n, sig, reply })?;
                rx.await?
            }
        };
        // Which of YouTube's player versions it failed on: a new one can break the solver
        // (#411), and a report's log should say which (#455).
        res.map_err(|e| e.context(format!("player {stem}")))
    }

    /// Hand a job to the worker, starting it if it has exited.
    fn send(&self, mut job: Job) -> anyhow::Result<()> {
        let mut worker = self.worker.lock().unwrap();
        if let Some(tx) = worker.as_ref() {
            match tx.send(job) {
                Ok(()) => return Ok(()),
                Err(e) => job = e.0, // it went idle and exited
            }
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        std::thread::Builder::new().name("jsc".into()).spawn(move || {
            let mut loaded: Option<(PathBuf, Runtime, Context)> = None;
            loop {
                match rx.recv_timeout(IDLE) {
                    Ok(Job { path, n, sig, reply }) => {
                        if loaded.as_ref().is_none_or(|(p, ..)| *p != path) {
                            loaded = None;
                            match load(&path) {
                                Ok((rt, ctx)) => loaded = Some((path, rt, ctx)),
                                Err(e) => {
                                    let _ = reply.send(Err(e));
                                    continue;
                                }
                            }
                        }
                        let (_, rt, ctx) = loaded.as_ref().unwrap();
                        watchdog(rt);
                        let _ = reply.send(solve(ctx, n, sig));
                    }
                    Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
                }
            }
        })?;
        tx.send(job).map_err(|_| anyhow::anyhow!("solver thread failed to start"))?;
        *worker = Some(tx);
        Ok(())
    }
}

/// Asked while a script is prepared: whether to stop.
type Stop = Arc<dyn Fn() -> bool + Send + Sync>;

/// The turns the two scripts take at being prepared, one at a time: each takes some 250 MB
/// meanwhile. The web script goes first, since songs wait for it: the TV one, which is only
/// ever prepared behind them, stops for it and starts over.
#[derive(Default)]
struct Turns {
    turn: Arc<tokio::sync::Mutex<()>>,
    /// Web scripts being prepared or waiting for their turn.
    web: Arc<AtomicUsize>,
}

/// One of `Turns::web`, until dropped.
struct Web(Arc<AtomicUsize>);

impl Drop for Web {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Turns {
    /// Runs `job` when it's `script`'s turn, on a thread of its own: the other script's
    /// solves don't wait for it.
    async fn take<T: Send + 'static>(&self, script: Script, job: impl Fn(&Stop) -> anyhow::Result<T> + Send + Sync + 'static) -> anyhow::Result<T> {
        let job = Arc::new(job);
        let mut first = (script == Script::Web).then(|| {
            self.web.fetch_add(1, Ordering::Relaxed);
            Web(self.web.clone())
        });
        loop {
            // Held by the thread, which goes on should this be dropped.
            let turn = self.turn.clone().lock_owned().await;
            let stopped = Arc::new(AtomicBool::new(false));
            let stop: Stop = Arc::new({
                let (web, stopped) = (self.web.clone(), stopped.clone());
                move || {
                    let stop = script == Script::Tv && web.load(Ordering::Relaxed) > 0;
                    stopped.fetch_or(stop, Ordering::Relaxed);
                    stop
                }
            });
            let (reply, rx) = oneshot::channel();
            let job = job.clone();
            let first = first.take();
            std::thread::Builder::new().name("jsc-prepare".into()).spawn(move || {
                let done = job(&stop);
                // The 250 MB it took are freed, but can stay with the app for minutes.
                crate::trim::heap();
                // Before the turn, or the TV one would begin only to make way for it again.
                drop(first);
                drop(turn);
                let _ = reply.send(done);
            })?;
            match rx.await? {
                Err(_) if stopped.load(Ordering::Relaxed) => log::info!("the TV player script waits for the web one, which goes first"),
                done => return done,
            }
        }
    }
}

/// Removes what other versions of the solver prepared: before `EJS` it was in `all` itself.
fn remove_other_versions(all: &Path) {
    for f in std::fs::read_dir(all).into_iter().flatten().flatten().filter(|f| f.file_name() != EJS) {
        let _ = if f.file_type().is_ok_and(|t| t.is_dir()) { std::fs::remove_dir_all(f.path()) } else { std::fs::remove_file(f.path()) };
    }
}

/// The signature timestamp of the player prepared in `js`, noted once that was whole.
fn kept(js: &Path, noted: &Path) -> Option<u32> {
    std::fs::read_to_string(noted).ok()?.trim().parse().ok().filter(|_| js.exists())
}

/// Puts a prepared player where `kept` finds it. The script goes first, whole and on the
/// disk: whatever cuts this short, a crash or the power, the note never stands for less.
fn keep(js: &Path, noted: &Path, pre: &str, sts: u32) -> std::io::Result<()> {
    crate::cache::write_atomic(js, pre.as_bytes())?;
    std::fs::File::options().write(true).open(js)?.sync_all()?;
    crate::cache::write_atomic(noted, sts.to_string().as_bytes())
}

/// Removes `script`'s prepared players but the `KEPT` used last.
fn remove_old(dir: &Path, script: Script) {
    // A write under way may be the other script's.
    let files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_none_or(|e| e != "tmp")).collect();
    let stem = |p: &Path| p.file_stem().and_then(|s| s.to_str()).filter(|s| Script::of_stem(s) == script).map(str::to_owned);
    let mut players: Vec<_> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "sts"))
        .filter_map(|p| Some((std::fs::metadata(p).and_then(|m| m.modified()).ok()?, stem(p)?)))
        .collect();
    players.sort_by(|a, b| b.cmp(a));
    players.truncate(KEPT);
    for f in &files {
        if stem(f).is_some_and(|s| players.iter().all(|(_, kept)| *kept != s)) {
            let _ = std::fs::remove_file(f);
        }
    }
}

fn js_err(ctx: &rquickjs::Ctx, e: rquickjs::Error) -> anyhow::Error {
    if matches!(e, rquickjs::Error::Exception) {
        let ex = ctx.catch();
        let msg = ex.as_exception().map(|x| x.to_string()).or_else(|| ex.as_string().and_then(|s| s.to_string().ok()));
        anyhow::anyhow!("js: {}", msg.unwrap_or_else(|| "exception".into()))
    } else {
        anyhow::anyhow!("js: {e}")
    }
}

/// Stop what `rt` runs from now on after `JS_LIMIT`: YouTube's script hanging would
/// otherwise hold up every song's solve for good.
fn watchdog(rt: &Runtime) {
    let deadline = Instant::now() + JS_LIMIT;
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
}

/// Parse the player and extract its solver functions into a standalone script.
fn preprocess(base: &str, stop: &Stop) -> anyhow::Result<String> {
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    let (deadline, stop) = (Instant::now() + JS_LIMIT, stop.clone());
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline || stop())));
    let ctx = Context::full(&rt)?;
    ctx.with(|ctx| {
        let input = serde_json::json!({"type": "player", "player": base, "output_preprocessed": true, "requests": []});
        let src = format!("{SHIM}\n{LIB}\nfunction require(name) {{ return lib.lib[name]; }}\n{CORE}\nJSON.stringify(jsc.default({input}))");
        let out: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
        let v: serde_json::Value = serde_json::from_str(&out)?;
        v["preprocessed_player"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("solver returned no player: {out:.200}"))
    })
}

fn load(path: &Path) -> anyhow::Result<(Runtime, Context)> {
    let t = std::time::Instant::now();
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    let cached = path.with_extension("qbc");
    let fresh = match std::fs::read(&cached) {
        Ok(bc) => ctx.with(|ctx| run_bytecode(&ctx, &bc)).inspect_err(|e| log::info!("jsc: cached bytecode unusable ({e:#}); recompiling")).is_err(),
        Err(_) => true,
    };
    if fresh {
        let bc = compile(&std::fs::read_to_string(path)?)?;
        ctx.with(|ctx| run_bytecode(&ctx, &bc))?;
        let _ = crate::cache::write_atomic(&cached, &bc);
    }
    log::debug!("jsc: loaded solver in {:?}", t.elapsed());
    Ok((rt, ctx))
}

/// Compile the preprocessed solver (a function body that fills `_result`) to bytecode
/// that defines the global `_r`.
fn compile(pre: &str) -> anyhow::Result<Vec<u8>> {
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    // QuickJS's parser wants a NUL after the source.
    let src = format!("var _r = {{n: null, sig: null}};\n(function (_result) {{\n{pre}\n}})(_r);\n\0");
    ctx.with(|ctx| unsafe {
        let c = ctx.as_raw().as_ptr();
        let flags = (qjs::JS_EVAL_TYPE_GLOBAL | qjs::JS_EVAL_FLAG_COMPILE_ONLY) as i32;
        let f = qjs::JS_Eval(c, src.as_ptr().cast(), (src.len() - 1) as _, c"solver.js".as_ptr(), flags);
        if qjs::JS_IsException(f) {
            return Err(js_err(&ctx, rquickjs::Error::Exception));
        }
        let mut len = 0;
        let flags = (qjs::JS_WRITE_OBJ_BYTECODE | qjs::JS_WRITE_OBJ_STRIP_SOURCE | qjs::JS_WRITE_OBJ_STRIP_DEBUG) as i32;
        let buf = qjs::JS_WriteObject(c, &mut len, f, flags);
        qjs::JS_FreeValue(c, f);
        anyhow::ensure!(!buf.is_null(), "js: couldn't write bytecode");
        let out = std::slice::from_raw_parts(buf, len as usize).to_vec();
        qjs::js_free(c, buf.cast());
        Ok(out)
    })
}

/// Run bytecode from `compile` in `ctx`.
fn run_bytecode(ctx: &rquickjs::Ctx, bc: &[u8]) -> anyhow::Result<()> {
    unsafe {
        let c = ctx.as_raw().as_ptr();
        let f = qjs::JS_ReadObject(c, bc.as_ptr(), bc.len() as _, qjs::JS_READ_OBJ_BYTECODE as i32);
        if qjs::JS_IsException(f) {
            return Err(js_err(ctx, rquickjs::Error::Exception));
        }
        // Consumes `f`.
        let r = qjs::JS_EvalFunction(c, f);
        if qjs::JS_IsException(r) {
            return Err(js_err(ctx, rquickjs::Error::Exception));
        }
        qjs::JS_FreeValue(c, r);
    }
    Ok(())
}

fn solve(ctx: &Context, n: Option<String>, sig: Option<String>) -> anyhow::Result<(Option<String>, Option<String>)> {
    ctx.with(|ctx| {
        let run = |kind: &str, input: Option<String>| -> anyhow::Result<Option<String>> {
            let Some(input) = input else { return Ok(None) };
            let src = format!("_r.{kind}({})", serde_json::to_string(&input)?);
            let out: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
            Ok(Some(out))
        };
        Ok((run("n", n)?, run("sig", sig)?))
    })
}

/// `player\/5203c085\/` in iframe_api's script.
fn player_id(iframe: &str) -> Option<String> {
    iframe.match_indices("player").find_map(|(i, _)| {
        let rest = iframe[i + 6..].trim_start_matches(['\\', '/']);
        let id = rest.get(..8)?;
        (id.bytes().all(|b| b.is_ascii_hexdigit()) && rest[8..].starts_with(['\\', '/'])).then(|| id.to_owned())
    })
}

/// `signatureTimestamp:20732` (or `sts:20732`; the TV script's is 8 digits, `20802001`)
/// in the player script.
fn signature_timestamp(base: &str) -> Option<u32> {
    ["signatureTimestamp", "sts"].iter().find_map(|key| {
        base.match_indices(key).find_map(|(i, _)| {
            let rest = base[i + key.len()..].trim_start().strip_prefix(':')?.trim_start();
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            (5..=8).contains(&digits.len()).then(|| digits.parse().ok()).flatten()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_player_id_and_sts() {
        assert_eq!(player_id(r"var a='https:\/\/www.youtube.com\/s\/player\/5203c085\/www-widgetapi.vflset'").as_deref(), Some("5203c085"));
        assert_eq!(signature_timestamp("x={a:1,signatureTimestamp:20732,b:2}"), Some(20732));
        assert_eq!(signature_timestamp("sts:123,sts:20733"), Some(20733));
        // The TV script's.
        assert_eq!(signature_timestamp("x={signatureTimestamp:20802001,b:2}"), Some(20802001));
        assert_eq!(signature_timestamp("sts:208020011"), None);
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_two_players_used_last_are_kept_for_each_script() {
        let dir = std::env::temp_dir().join(format!("ytm-players-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let used = |stem: &str, at: u64| {
            for ext in ["js", "qbc", "sts"] {
                std::fs::write(dir.join(format!("{stem}.{ext}")), "1").unwrap();
            }
            let f = std::fs::File::options().write(true).open(dir.join(format!("{stem}.sts"))).unwrap();
            f.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + at)).unwrap();
        };
        for (stem, at) in [("aaaaaaaa", 1), ("bbbbbbbb", 2), ("aaaaaaaa-tv", 1), ("bbbbbbbb-tv", 2)] {
            used(stem, at);
        }
        // Two of each stay, and one script's don't count against the other's.
        remove_old(&dir, Script::Web);
        remove_old(&dir, Script::Tv);
        assert_eq!(files(&dir).len(), 12);
        // YouTube went back to the first, then on to a third: the second goes.
        used("aaaaaaaa-tv", 3);
        used("cccccccc-tv", 4);
        std::fs::write(dir.join("dddddddd-tv.js"), "left by a failed write").unwrap();
        remove_old(&dir, Script::Tv);
        let left = files(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let stems = ["aaaaaaaa-tv", "aaaaaaaa", "bbbbbbbb", "cccccccc-tv"];
        let mut want: Vec<String> = stems.iter().flat_map(|s| ["js", "qbc", "sts"].map(|e| format!("{s}.{e}"))).collect();
        want.sort();
        assert_eq!(left, want);
    }

    #[test]
    fn a_prepared_player_counts_once_its_whole() {
        let data = std::env::temp_dir().join(format!("ytm-keep-test-{}", std::process::id()));
        let dir = data.join("ejs").join(EJS);
        let (js, noted) = (dir.join("aaaaaaaa-tv.js"), dir.join("aaaaaaaa-tv.sts"));
        // The script can't be put there: nothing is noted.
        std::fs::create_dir_all(&js).unwrap();
        assert!(keep(&js, &noted, "1", 20802001).is_err());
        assert!(!noted.exists() && files(&dir) == ["aaaaaaaa-tv.js"]);
        std::fs::remove_dir(&js).unwrap();
        // A crash between the two, and a note whose script is gone.
        std::fs::write(&js, "1").unwrap();
        assert_eq!(kept(&js, &noted), None);
        std::fs::remove_file(&js).unwrap();
        std::fs::write(&noted, "20802001").unwrap();
        assert_eq!(kept(&js, &noted), None);
        keep(&js, &noted, "12", 20802002).unwrap();
        assert_eq!((kept(&js, &noted), std::fs::read_to_string(&js).unwrap().as_str()), (Some(20802002), "12"));
        // A crash's spare goes at the next launch, not one another write is still at.
        for (spare, age) in [("aaaaaaaa-tv.1.0.tmp", 600), ("aaaaaaaa-tv.2.0.tmp", 0)] {
            let f = std::fs::File::create(dir.join(spare)).unwrap();
            f.set_modified(std::time::SystemTime::now() - Duration::from_secs(age)).unwrap();
        }
        Solver::new(&data);
        remove_old(&dir, Script::Web);
        remove_old(&dir, Script::Tv);
        let left = files(&dir);
        std::fs::remove_dir_all(&data).unwrap();
        assert_eq!(left, ["aaaaaaaa-tv.2.0.tmp", "aaaaaaaa-tv.js", "aaaaaaaa-tv.sts"]);
    }

    /// An expired player is still there to solve with, one being checked too; `ready` and
    /// the other script go by their own.
    #[test]
    fn a_prepared_player_is_there_while_its_version_is_checked() {
        let s = Solver::new(Path::new("nowhere"));
        assert!(s.prepared(Script::Tv).is_none() && !s.ready(Script::Tv));
        let p = Player { id: "0badc0de".into(), sts: 20802001, script: Script::Tv };
        *s.tv.player.lock().unwrap() = Some((p.clone(), Instant::now()));
        assert_eq!(s.prepared(Script::Tv), Some((p.clone(), false)));
        assert!(s.ready(Script::Tv) && !s.ready(Script::Web) && s.prepared(Script::Web).is_none());
        let checking = s.tv.preparing.try_lock().unwrap();
        assert!(s.prepared(Script::Tv).is_some() && s.ready(Script::Tv));
        // Not once it's found to be a new one, which takes seconds.
        let new = NewVersion::of(&s.tv);
        assert!(s.prepared(Script::Tv).is_some() && !s.ready(Script::Tv));
        drop(new);
        assert!(s.ready(Script::Tv));
        drop(checking);
        // (A PC started less than an hour ago has no such time.)
        if let Some(old) = Instant::now().checked_sub(PLAYER_TTL) {
            *s.tv.player.lock().unwrap() = Some((p.clone(), old));
            assert_eq!(s.prepared(Script::Tv), Some((p, true)));
            assert!(s.tv.fresh().is_none());
        }
    }

    /// The hourly version check, here one that gets no answer, doesn't hold up high quality:
    /// the next song is fetched ahead just as the play that starts the check is reported.
    #[tokio::test]
    async fn a_prepared_player_is_ready_while_its_version_is_checked() {
        // (A PC started less than an hour ago has no such time.)
        let Some(old) = Instant::now().checked_sub(PLAYER_TTL) else { return };
        let s = Solver::new(Path::new("nowhere"));
        *s.web.player.lock().unwrap() = Some((Player { id: "0badc0de".into(), sts: 20802, script: Script::Web }, old));
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = reqwest::Proxy::all(format!("http://{}", silent.local_addr().unwrap())).unwrap();
        let http = reqwest::Client::builder().proxy(proxy).build().unwrap();
        let mut check = std::pin::pin!(s.player(&http, Script::Web));
        let _asked = tokio::select! {
            _ = &mut check => panic!("the check was answered"),
            asked = silent.accept() => asked.unwrap(),
        };
        assert!(s.web.preparing.try_lock().is_err());
        assert!(s.ready(Script::Web));
    }

    /// The core finds its libraries and they run in QuickJS: it gets as far as telling that
    /// this isn't a player. (The shorthand property is one the parser copies.)
    #[test]
    fn the_solver_runs_in_quickjs() {
        let never: Stop = Arc::new(|| false);
        let e = preprocess("var a = 1, b = {a};", &never).unwrap_err().to_string();
        assert!(e.contains("unexpected structure"), "{e}");
    }

    /// A song that needs the web script doesn't wait for the TV one, prepared behind it,
    /// and the two are never prepared at once.
    #[tokio::test]
    async fn the_web_script_goes_first_and_one_is_prepared_at_a_time() {
        let turns = Arc::new(Turns::default());
        let (running, most, begun) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        // Takes `ms`, unless it's told to stop.
        let job = |ms: u64| {
            let (running, most, begun) = (running.clone(), most.clone(), begun.clone());
            move |stop: &Stop| {
                begun.fetch_add(1, Ordering::Relaxed);
                most.fetch_max(running.fetch_add(1, Ordering::Relaxed) + 1, Ordering::Relaxed);
                let until = Instant::now() + Duration::from_millis(ms);
                let mut stopped = false;
                while !stopped && Instant::now() < until {
                    stopped = stop();
                    std::thread::sleep(Duration::from_millis(1));
                }
                running.fetch_sub(1, Ordering::Relaxed);
                anyhow::ensure!(!stopped, "interrupted");
                Ok(Instant::now())
            }
        };
        let tv = tokio::spawn({
            let (turns, job) = (turns.clone(), job(1000));
            async move { turns.take(Script::Tv, job).await }
        });
        while begun.load(Ordering::Relaxed) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let asked = Instant::now();
        let web = turns.take(Script::Web, job(50)).await.unwrap();
        assert!(web - asked < Duration::from_millis(900), "{:?}", web - asked);
        assert!(tv.await.unwrap().unwrap() > web);
        assert_eq!((most.load(Ordering::Relaxed), begun.load(Ordering::Relaxed)), (1, 3));
        // The TV one doesn't make way for a web one that's no longer waited for.
        assert!(tokio::time::timeout(Duration::from_millis(1), turns.take(Script::Web, job(50))).await.is_err());
        assert!(turns.take(Script::Tv, job(1)).await.is_ok());
        assert_eq!((most.load(Ordering::Relaxed), begun.load(Ordering::Relaxed)), (1, 5));
        // Nor is a failure of its own tried again.
        assert!(turns.take(Script::Tv, |_: &Stop| Err::<(), _>(anyhow::anyhow!("not a player"))).await.is_err());
    }

    /// glibc keeps memory that's freed below something still in use, so what preparing a
    /// player took would stay with the app until the next round of `trim_heap_periodically`.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[tokio::test]
    async fn the_memory_preparing_took_goes_back_at_once() {
        // 20 MB in small pieces, and one more after them that's still in use at the end.
        let job = |_: &Stop| {
            let pieces: Vec<_> = (0..20 << 10).map(|_| Box::new([1u8; 1000])).collect();
            let kept = Box::new([1u8; 1000]);
            Ok((pieces.iter().map(|p| p.as_ptr() as usize).collect::<Vec<_>>(), kept))
        };
        let (pieces, _kept) = Turns::default().take(Script::Web, job).await.unwrap();
        // Where each was, rather than what the app uses: the other tests move that too.
        // SAFETY: neither touches the memory asked about, and one byte is enough for one page.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
        let in_ram = |at: &&usize| {
            let mut state = 0u8;
            unsafe { libc::mincore((**at / page * page) as *mut _, 1, &mut state) == 0 && state & 1 == 1 }
        };
        let left = pieces.iter().filter(in_ram).count();
        assert!(left < pieces.len() / 2, "{left} of {} pieces are still in RAM", pieces.len());
    }

    #[test]
    fn what_another_version_prepared_is_removed() {
        let data = std::env::temp_dir().join(format!("ytm-ejs-test-{}", std::process::id()));
        let all = data.join("ejs");
        for dir in ["0.7.0", EJS] {
            std::fs::create_dir_all(all.join(dir)).unwrap();
            std::fs::write(all.join(dir).join("aaaaaaaa.js"), "1").unwrap();
        }
        std::fs::write(all.join("e03ac44d.js"), "1").unwrap();
        let solver = Solver::new(&data);
        let (left, kept) = (files(&all), files(&solver.dir));
        std::fs::remove_dir_all(&data).unwrap();
        assert_eq!((left, kept), (vec![EJS.to_owned()], vec!["aaaaaaaa.js".to_owned()]));
    }

    /// A solve that fails says which player version it was, for the log.
    #[tokio::test]
    async fn a_failed_solve_names_the_player() {
        let dir = std::env::temp_dir().join(format!("ytm-solver-test-{}", std::process::id()));
        let player = Player { id: "0badc0de".into(), sts: 0, script: Script::Tv };
        // No script for it in `dir`: the worker can't load it.
        let e = Solver::new(&dir).solve(&player, Some("abc".into()), None).await.unwrap_err();
        assert!(format!("{e:#}").contains("player 0badc0de-tv"), "{e:#}");
    }
}
