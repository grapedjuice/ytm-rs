//! Links the app is launched with: jam links (`aeri://jam/CODE`,
//! `https://aerimusic.app/jam/?c=CODE`) and YouTube Music or YouTube links
//! (`link::parse`), which take a shared theme's link too (`aeri://theme/ID`). The scheme
//! and address from before the app was renamed (`SCHEMES`, `JAM_PAGES`) work as well.
//!
//! Clicking a link launches a new process with the URL as its argument. If another
//! instance is already running, the new one hands the link over a named pipe (a Unix
//! socket on Linux) and exits; the running instance queues it here and wakes the UI,
//! which drains the queue with `take()` (the same pattern as `tray.rs`).

use std::sync::Mutex;

use crate::jam::normalize_code as normalize;
use crate::link::Link;

/// The app's own URL schemes: its name, and the one it had before.
pub const SCHEMES: [&str; 2] = ["aeri", "ytm-rs"];
/// The website's page that share links go to, and where it was before.
const JAM_PAGES: [&str; 2] = ["aerimusic.app/jam", "grapedjuice.github.io/ytm-rs/jam"];

/// Whether a link's scheme (any case) is one of the app's own.
pub fn own_scheme(scheme: &str) -> bool {
    SCHEMES.iter().any(|s| scheme.eq_ignore_ascii_case(s))
}

static PENDING: Mutex<Vec<Link>> = Mutex::new(Vec::new());
/// The longest message a later launch hands over: a link with its playlist and start
/// time and the parameters a share button adds fits easily.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
const MAX_MSG: usize = 2048;
/// A plain later launch asked for the window (see `forward_show`).
static SHOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// What a plain later launch sends instead of a code.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
const SHOW_MSG: &str = "show";
/// What a launch at sign-in sends: the app is running already, so this one only leaves.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
const HERE_MSG: &str = "here";
/// Older versions' updater relaunches with this: the old copy may still be exiting, so
/// don't hand over to it. (Relaunches now wait for it to exit: see `update::wait_for_predecessor`.)
const RELAUNCH_FLAG: &str = "--relaunch";

/// The room code in a launch argument, if it is a jam link:
/// `aeri://jam/CODE[/]` (any case) or the https share link with `?c=CODE`.
pub fn parse(arg: &str) -> Option<String> {
    let arg = arg.trim().trim_matches('"');
    let (scheme, rest) = arg.split_once("://")?;
    let rest = rest.split('#').next().unwrap_or("");
    if own_scheme(scheme) {
        // `jam/CODE`, `jam/CODE/`, or `jam/?c=CODE`.
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let path = path.trim_end_matches('/');
        let (host, code) = path.split_once('/').unwrap_or((path, ""));
        if !host.eq_ignore_ascii_case("jam") {
            return None;
        }
        if !code.is_empty() {
            return normalize(code);
        }
        return query_param(query, "c").and_then(normalize);
    }
    if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") {
        let (path, query) = rest.split_once('?')?;
        let lower = path.to_ascii_lowercase();
        let path = lower.trim_end_matches('/').trim_end_matches("/index.html");
        if !JAM_PAGES.contains(&path) {
            return None;
        }
        return query_param(query, "c").and_then(normalize);
    }
    None
}

fn query_param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (k == name).then_some(v)
    })
}

/// The first link among the process arguments, and the message that hands it to a
/// running instance.
pub fn from_args() -> Option<(Link, String)> {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    args.iter().flat_map(|a| a.split_whitespace()).find_map(|word| {
        let link = crate::link::parse(word)?;
        let msg = message(&link, word);
        Some((link, msg))
    })
}

/// What tells a running instance, which may be an older version, of the link `word` is.
fn message(link: &Link, word: &str) -> String {
    match link {
        // Its bare code, which is all that older versions understand.
        Link::Jam(code) => code.clone(),
        // By the app's old scheme, the one they know.
        Link::Theme(id) => format!("ytm-rs://theme/{id}"),
        _ => word.to_owned(),
    }
}

/// What a message from a later launch links to: a jam's code, or a link as given.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn received(msg: &str) -> Option<Link> {
    let msg = msg.trim();
    normalize(msg).map(Link::Jam).or_else(|| crate::link::parse(msg))
}

/// Queue a link for the UI (e.g. from the launch arguments).
pub fn push(link: Link) {
    PENDING.lock().unwrap().push(link);
}

/// Links received since the last call, oldest first.
pub fn take() -> Vec<Link> {
    std::mem::take(&mut *PENDING.lock().unwrap())
}

/// Whether a later launch asked for the window since the last call.
pub fn take_show() -> bool {
    SHOW.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// A plain launch while another copy runs: bring that one's window up instead, so only
/// one copy uses (and refreshes) the Google session. Two copies refreshing it apart
/// leave one with old cookies, which Google treats as stolen and signs out. True if
/// a running copy took it. A launch at sign-in only leaves: the app's open already.
pub fn forward_show() -> bool {
    if std::env::args_os().any(|a| a == RELAUNCH_FLAG) {
        return false;
    }
    // Windows only lets a background process take the foreground when the one the user
    // just started allows it.
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    forward_to_running(if crate::autostart::launched() { HERE_MSG } else { SHOW_MSG })
}

/// Per-user pipe name. A dev profile (`YTM_DATA_DIR`) gets its own, so test runs
/// never talk to the installed copy.
#[cfg_attr(not(windows), allow(dead_code))]
fn pipe_name() -> String {
    let user: String = std::env::var("USERNAME")
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    format!(r"\\.\pipe\ytm-rs-jam-{user}{}", profile_suffix())
}

/// Empty, or `-HASH` of a dev profile's `YTM_DATA_DIR`.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn profile_suffix() -> String {
    match std::env::var_os("YTM_DATA_DIR") {
        Some(dir) => {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            dir.hash(&mut h);
            format!("-{:016x}", h.finish())
        }
        None => String::new(),
    }
}

/// Where the Linux socket lives: `$XDG_RUNTIME_DIR`, else a directory of our own in the
/// temp dir. Empty or relative counts as unset: either would put the socket in the
/// working directory. (`has_root` is the same as absolute on Linux, and testable on Windows.)
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn runtime_dir(xdg: Option<std::ffi::OsString>, tmp: &std::path::Path, uid: u32) -> std::path::PathBuf {
    match xdg.map(std::path::PathBuf::from) {
        Some(dir) if dir.has_root() => dir,
        _ => tmp.join(format!("ytm-rs-{uid}")),
    }
}

#[cfg(windows)]
pub use win::{forward_to_running, listen, register_protocol};

#[cfg(target_os = "linux")]
pub use unix::{forward_to_running, listen};

#[cfg(not(any(windows, target_os = "linux")))]
pub fn forward_to_running(_code: &str) -> bool {
    false
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn listen(_wake: impl Fn() + Send + 'static) {}

#[cfg(not(windows))]
pub fn register_protocol() {}

/// The Linux version of the pipe: a Unix socket in a directory only this user can use.
#[cfg(target_os = "linux")]
mod unix {
    use std::io::{BufRead, Read, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    use super::push;

    /// The socket's directory, or None if it isn't this user's alone. Anyone can create
    /// files in `/tmp`: a socket another user put there would take our launches (and
    /// jam codes), and the app would never open.
    fn dir() -> Option<PathBuf> {
        let uid = unsafe { libc::getuid() };
        let dir = super::runtime_dir(std::env::var_os("XDG_RUNTIME_DIR"), &std::env::temp_dir(), uid);
        // The temp-dir fallback may not exist yet. If it does, the check below decides.
        let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
        match private_dir(&dir, uid) {
            Ok(()) => Some(dir),
            Err(e) => {
                log::warn!("single-instance socket: {}: {e}", dir.display());
                None
            }
        }
    }

    /// A real directory (not a link) owned by `uid`, that no one else can get into.
    pub(super) fn private_dir(dir: &Path, uid: u32) -> std::io::Result<()> {
        let meta = std::fs::symlink_metadata(dir)?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
            return Err(std::io::Error::other("not a private directory of this user"));
        }
        Ok(())
    }

    /// The socket and its lock file in `dir`.
    pub(super) fn paths(dir: &Path) -> (PathBuf, PathBuf) {
        let name = format!("ytm-rs-jam{}", super::profile_suffix());
        (dir.join(format!("{name}.sock")), dir.join(format!("{name}.lock")))
    }

    /// Hand `code` to a running instance. True if one took it.
    pub fn forward_to_running(code: &str) -> bool {
        dir().is_some_and(|dir| forward_at(&dir, code))
    }

    pub(super) fn forward_at(dir: &Path, code: &str) -> bool {
        match UnixStream::connect(paths(dir).0) {
            Ok(mut stream) => stream.write_all(format!("{code}\n").as_bytes()).and_then(|()| stream.flush()).is_ok(),
            // Nobody is listening: no running copy, or a socket a crash left behind.
            Err(_) => false,
        }
    }

    /// Serve the socket on a background thread, like the Windows pipe: only the first
    /// instance gets it; any later one does nothing here.
    pub fn listen(wake: impl Fn() + Send + 'static) {
        if let Some(dir) = dir() {
            listen_at(&dir, wake);
        }
    }

    /// True if this instance now serves the socket in `dir`.
    pub(super) fn listen_at(dir: &Path, wake: impl Fn() + Send + 'static) -> bool {
        let (sock, lock) = paths(dir);
        // The lock, not the socket file, says who serves, and it goes with the process.
        // So a socket left by a crash is stale, and a copy started alongside a live one
        // leaves that one's socket alone.
        let lock = match std::fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(&lock) {
            Ok(lock) => lock,
            Err(e) => {
                log::warn!("single-instance lock: {e}");
                return false;
            }
        };
        if let Err(e) = lock.try_lock() {
            log::info!("single-instance socket not served by this instance: {e}");
            return false;
        }
        let _ = std::fs::remove_file(&sock);
        let listener = match UnixListener::bind(&sock) {
            Ok(listener) => listener,
            Err(e) => {
                log::warn!("single-instance socket: {e}");
                return false;
            }
        };
        let spawned = std::thread::Builder::new().name("deeplink".into()).spawn(move || {
            let _lock = lock;
            serve(listener, wake)
        });
        if let Err(e) = spawned {
            log::warn!("single-instance listener: {e}");
            return false;
        }
        true
    }

    fn serve(listener: UnixListener, wake: impl Fn()) {
        for stream in listener.incoming() {
            let stream = match stream {
                Ok(stream) => stream,
                Err(e) => {
                    log::warn!("single-instance socket: {e}");
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    continue;
                }
            };
            // A client that connects and sends nothing mustn't hold up the next launch.
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            // One line per launch, capped like the Windows pipe.
            let mut msg = String::new();
            if let Err(e) = std::io::BufReader::new(stream.take(super::MAX_MSG as u64 + 1)).read_line(&mut msg) {
                log::warn!("single-instance socket: {e}");
                continue;
            }
            let msg = msg.trim();
            if msg == super::HERE_MSG {
                continue;
            }
            if msg == super::SHOW_MSG {
                log::info!("another launch asked for the window");
                super::SHOW.store(true, std::sync::atomic::Ordering::Relaxed);
                wake();
                continue;
            }
            match super::received(msg) {
                Some(link) => {
                    log::info!("link received from another launch: {link:?}");
                    push(link);
                    wake();
                }
                None => log::warn!("single-instance socket: ignored an invalid message"),
            }
        }
    }
}

#[cfg(windows)]
mod win {
    use std::io::Write;

    use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE};
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, ReadFile};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
        PIPE_WAIT,
    };
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::HSTRING;

    use super::{pipe_name, push};

    /// Hand `code` to a running instance. True if one took it.
    pub fn forward_to_running(code: &str) -> bool {
        let name = pipe_name();
        // The server has one pipe instance; between clients it is briefly busy.
        for _ in 0..20 {
            match std::fs::OpenOptions::new().write(true).open(&name) {
                Ok(mut pipe) => {
                    return pipe.write_all(format!("{code}\n").as_bytes()).and_then(|_| pipe.flush()).is_ok();
                }
                // ERROR_PIPE_BUSY: another client is mid-handoff.
                Err(e) if e.raw_os_error() == Some(231) => std::thread::sleep(std::time::Duration::from_millis(50)),
                // No server (ERROR_FILE_NOT_FOUND) or anything else: nobody to hand to.
                Err(_) => return false,
            }
        }
        false
    }

    struct Pipe(HANDLE);
    // SAFETY: a pipe handle may be used from any thread.
    unsafe impl Send for Pipe {}
    impl Drop for Pipe {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Serve the pipe on a background thread: each code received is queued and
    /// `wake` called. Only the first instance gets the pipe; any later one (a plain
    /// second launch) does nothing here.
    pub fn listen(wake: impl Fn() + Send + 'static) {
        let name = pipe_name();
        let handle = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(name.as_str()),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                512,
                0,
                None,
            )
        };
        if handle.is_invalid() {
            // ERROR_ACCESS_DENIED here means another instance already serves it.
            log::info!("jam link pipe not served by this instance: {}", windows::core::Error::from_thread());
            return;
        }
        let pipe = Pipe(handle);
        let spawned = std::thread::Builder::new().name("deeplink".into()).spawn(move || serve(pipe, wake));
        if let Err(e) = spawned {
            log::warn!("jam link listener: {e}");
        }
    }

    fn serve(pipe: Pipe, wake: impl Fn()) {
        loop {
            let connected = unsafe { ConnectNamedPipe(pipe.0, None) };
            if let Err(e) = connected {
                // A client that connected between create/disconnect and this call.
                if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                    log::warn!("jam link pipe: {e}");
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    continue;
                }
            }
            let mut msg = Vec::new();
            let mut buf = [0u8; 64];
            loop {
                let mut n = 0u32;
                let ok = unsafe { ReadFile(pipe.0, Some(&mut buf), Some(&mut n), None) };
                if ok.is_err() || n == 0 {
                    break; // ERROR_BROKEN_PIPE: the client wrote and closed.
                }
                msg.extend_from_slice(&buf[..n as usize]);
                if msg.len() > super::MAX_MSG {
                    break;
                }
            }
            unsafe {
                let _ = DisconnectNamedPipe(pipe.0);
            }
            if String::from_utf8_lossy(&msg).trim() == super::HERE_MSG {
                continue;
            }
            if String::from_utf8_lossy(&msg).trim() == super::SHOW_MSG {
                log::info!("another launch asked for the window");
                super::SHOW.store(true, std::sync::atomic::Ordering::Relaxed);
                wake();
                continue;
            }
            match super::received(&String::from_utf8_lossy(&msg)) {
                Some(link) => {
                    log::info!("link received from another launch: {link:?}");
                    push(link);
                    wake();
                }
                None => log::warn!("jam link pipe: ignored an invalid message"),
            }
        }
    }

    /// Register the app's URL protocols (`SCHEMES`) for this user, pointing at this exe.
    /// Call only from an installed copy, so dev builds don't take the protocols over.
    pub fn register_protocol() {
        match std::env::current_exe() {
            Ok(exe) => {
                for scheme in super::SCHEMES {
                    if let Err(e) = register_at(HKEY_CURRENT_USER, &format!(r"Software\Classes\{scheme}"), scheme, &exe.to_string_lossy()) {
                        log::warn!("registering the {scheme}: protocol: {e}");
                    }
                }
            }
            Err(e) => log::warn!("registering the app's protocols: {e}"),
        }
    }

    pub(super) fn register_at(root: HKEY, key: &str, scheme: &str, exe: &str) -> windows::core::Result<()> {
        let set = |sub: &str, name: &str, value: &str| -> windows::core::Result<()> {
            let path = if sub.is_empty() { key.to_string() } else { format!(r"{key}\{sub}") };
            let data: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
            let name = HSTRING::from(name);
            unsafe {
                RegSetKeyValueW(
                    root,
                    &HSTRING::from(path),
                    if name.is_empty() { windows::core::PCWSTR::null() } else { windows::core::PCWSTR(name.as_ptr()) },
                    REG_SZ.0,
                    Some(data.as_ptr().cast()),
                    (data.len() * 2) as u32,
                )
            }
            .ok()
        };
        set("", "", &format!("URL:{scheme} Protocol"))?;
        set("", "URL Protocol", "")?;
        set("DefaultIcon", "", &format!("\"{exe}\",0"))?;
        set(r"shell\open\command", "", &format!("\"{exe}\" \"%1\""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_protocol() {
        assert_eq!(parse("aeri://jam/ABC234").as_deref(), Some("ABC234"));
        assert_eq!(parse("Aeri://JAM/aBc234/").as_deref(), Some("ABC234"));
        assert_eq!(parse("\"aeri://jam/?c=xyz789\"").as_deref(), Some("XYZ789"));
        assert_eq!(parse("ytm-rs://jam/ABC234").as_deref(), Some("ABC234"));
        assert_eq!(parse("ytm-rs://jam/JMAB-C234").as_deref(), Some("ABC234"));
        assert_eq!(parse("ytm-rs://jam/abc234/").as_deref(), Some("ABC234"));
        assert_eq!(parse("YTM-RS://JAM/aBc234").as_deref(), Some("ABC234"));
        assert_eq!(parse("\"ytm-rs://jam/ABC234\"").as_deref(), Some("ABC234"));
        assert_eq!(parse("ytm-rs://jam/?c=xyz789").as_deref(), Some("XYZ789"));
    }

    #[test]
    fn share_link() {
        assert_eq!(crate::jam::share_link("ABC234"), "https://aerimusic.app/jam/?c=ABC234");
        assert_eq!(parse("https://aerimusic.app/jam/?c=ABC234").as_deref(), Some("ABC234"));
        assert_eq!(parse("https://AeriMusic.app/jam?c=abc234").as_deref(), Some("ABC234"));
        assert_eq!(parse("https://aerimusic.app/jam/index.html?x=1&c=abc234#top").as_deref(), Some("ABC234"));
        assert_eq!(parse("https://grapedjuice.github.io/ytm-rs/jam/?c=ABC234").as_deref(), Some("ABC234"));
        assert_eq!(parse("https://grapedjuice.github.io/ytm-rs/jam?c=abc234").as_deref(), Some("ABC234"));
        assert_eq!(parse("https://grapedjuice.github.io/ytm-rs/jam/index.html?x=1&c=abc234#top").as_deref(), Some("ABC234"));
    }

    #[test]
    fn rejects() {
        for bad in [
            "",
            "%1",
            "ABC234",
            "ytm-rs://jam/",
            "ytm-rs://jam/ABC23",      // too short
            "ytm-rs://jam/ABC2345",    // too long
            "ytm-rs://jam/ABC0I1",     // 0, I, 1 are not in the alphabet
            "ytm-rs://jam/ABC234/xyz", // extra path
            "ytm-rs://room/ABC234",
            "aeri://jam/",
            "aeri://jam/ABC234/xyz",
            "aeri://room/ABC234",
            "aeris://jam/ABC234",
            "https://example.com/ytm-rs/jam/?c=ABC234",
            "https://aerimusic.app/?c=ABC234",
            "https://aerimusic.app/jam/",
            "https://aerimusic.app/ytm-rs/jam/?c=ABC234",
            "https://aerimusic.app.evil.example/jam/?c=ABC234",
            "https://grapedjuice.github.io/ytm-rs/?c=ABC234",
            "https://grapedjuice.github.io/ytm-rs/jam/",
            "--login",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn queue() {
        push(Link::Jam("ABC234".into()));
        push(Link::Jam("XYZ789".into()));
        assert_eq!(take(), [Link::Jam("ABC234".into()), Link::Jam("XYZ789".into())]);
        assert!(take().is_empty());
    }

    #[test]
    fn messages_from_later_launches() {
        // A jam's bare code, as every version sends it.
        assert_eq!(received("abc234\n"), Some(Link::Jam("ABC234".into())));
        // A song as it was linked, with its playlist and start time (#615).
        assert_eq!(
            received("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=PL0123456789&t=90&si=xyz\n"),
            Some(Link::Song { id: "dQw4w9WgXcQ".into(), list: Some("PL0123456789".into()), start: Some(90) })
        );
        assert_eq!(received("https://www.youtube.com/playlist?list=PL0123456789"), Some(crate::link::playlist("PL0123456789")));
        // A shared theme, by the app's own link or its page's.
        assert_eq!(received("ytm-rs://theme/midnight-drive\n"), Some(Link::Theme("midnight-drive".into())));
        assert_eq!(received("aeri://theme/midnight-drive\n"), Some(Link::Theme("midnight-drive".into())));
        assert_eq!(received("https://themes.example/theme/midnight-drive"), Some(Link::Theme("midnight-drive".into())));
        for other in ["", SHOW_MSG, "--autostart", "https://example.com/watch?v=dQw4w9WgXcQ", "ytm-rs://theme/..", "ytm-rs://room/ABC234"] {
            assert_eq!(received(other), None, "{other}");
        }
    }

    #[test]
    fn messages_to_the_running_copy() {
        let sent = |word: &str| message(&crate::link::parse(word).unwrap(), word);
        // As versions from before the app was renamed know them.
        assert_eq!(sent("aeri://jam/abc234"), "ABC234");
        assert_eq!(sent("https://aerimusic.app/jam/?c=ABC234"), "ABC234");
        assert_eq!(sent("aeri://theme/midnight-drive?from=site"), "ytm-rs://theme/midnight-drive");
        assert_eq!(sent("https://youtu.be/dQw4w9WgXcQ"), "https://youtu.be/dQw4w9WgXcQ");
    }

    #[test]
    fn socket_dir() {
        let tmp = std::path::Path::new("/tmp");
        assert_eq!(runtime_dir(Some("/run/user/1000".into()), tmp, 1000), std::path::Path::new("/run/user/1000"));
        // Unset, empty or relative: our own directory in the temp dir, never the working one.
        for xdg in [None, Some("".into()), Some("run".into())] {
            assert_eq!(runtime_dir(xdg, tmp, 1000), std::path::Path::new("/tmp/ytm-rs-1000"));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn single_instance_socket() {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::{UnixListener, UnixStream};
        let dir = std::env::temp_dir().join(format!("ytm-rs-deeplink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let uid = unsafe { libc::getuid() };
        let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();

        // Only a directory of ours alone is trusted.
        mode(0o755);
        assert!(unix::private_dir(&dir, uid).is_err());
        mode(0o700);
        assert!(unix::private_dir(&dir, uid).is_ok());
        assert!(unix::private_dir(&dir, uid.wrapping_add(1)).is_err());
        let link = dir.with_extension("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(unix::private_dir(&link, uid).is_err());
        std::fs::remove_file(&link).unwrap();

        // A socket a crash left behind: nobody takes the launch, and the next copy serves.
        let (sock, _) = unix::paths(&dir);
        drop(UnixListener::bind(&sock).unwrap());
        assert!(!unix::forward_at(&dir, SHOW_MSG));
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(unix::listen_at(&dir, move || {
            let _ = tx.send(());
        }));
        // A copy started alongside leaves the live socket alone.
        assert!(!unix::listen_at(&dir, || {}));

        // A client that connects and says nothing doesn't hold up the next launch.
        let _silent = UnixStream::connect(&sock).unwrap();
        assert!(unix::forward_at(&dir, SHOW_MSG));
        rx.recv_timeout(std::time::Duration::from_secs(10)).expect("the launch got through");
        assert!(take_show());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn register_under_scratch_key() {
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW};
        use windows::core::HSTRING;
        let key = format!(r"Software\ytm-rs-deeplink-test-{}", std::process::id());
        win::register_at(HKEY_CURRENT_USER, &key, "aeri", r"C:\x\ytm-rs.exe").unwrap();
        let read = |sub: &str, name: &str| -> String {
            let mut buf = [0u16; 256];
            let mut len = (buf.len() * 2) as u32;
            let path = if sub.is_empty() { key.clone() } else { format!(r"{key}\{sub}") };
            let r = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(path),
                    &HSTRING::from(name),
                    RRF_RT_REG_SZ,
                    None,
                    Some(buf.as_mut_ptr().cast()),
                    Some(&mut len),
                )
            };
            assert!(r.is_ok(), "{sub}\\{name}: {r:?}");
            String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)])
        };
        let results = (read("", ""), read("", "URL Protocol"), read("DefaultIcon", ""), read(r"shell\open\command", ""));
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key.as_str()));
            let _ = windows::Win32::System::Registry::RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(key.as_str()));
        }
        assert_eq!(results.0, "URL:aeri Protocol");
        assert_eq!(results.1, "");
        assert_eq!(results.2, r#""C:\x\ytm-rs.exe",0"#);
        assert_eq!(results.3, r#""C:\x\ytm-rs.exe" "%1""#);
    }
}
