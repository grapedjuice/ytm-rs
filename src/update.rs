//! Automatic updates from GitHub releases.
//!
//! The installed app (Inno Setup, per-user) checks the latest release at startup and
//! every few hours, downloads a newer installer in the background, and runs it
//! silently when the app closes, or right away when the user picks "Restart to
//! update". The portable build (a `portable.txt` beside the exe) downloads the new
//! portable zip instead and swaps the exe in place as it closes. On Linux, a copy
//! put in place by `install.sh` (an `install.txt` beside the binary) downloads the new
//! tarball and renames the new binary over itself as it closes. On macOS, the copy
//! installed from the disk image downloads the new one and puts the app from it in
//! place of its own as it closes. A copy from the Linux .deb (a `deb.txt` beside the
//! binary, in /usr/lib/ytm-rs) can't replace itself: it only says a new version is out
//! ([`State::Available`]), and the new .deb installs over it. The Arch package (a
//! `pacman.txt` there instead) and the .rpm (an `rpm.txt`) do the same with the new
//! package. The AppImage (an
//! `appimage.txt` beside the binary inside it) downloads the new AppImage and puts it in
//! place of the file it was started from (`$APPIMAGE`) as it closes. A Flatpak (which
//! always has `/.flatpak-info`) only says so too, and is updated through Flatpak. Every platform has a portable build too (a
//! `portable.txt` marker; inside the app bundle on macOS), which updates from the
//! portable download. Dev builds never update themselves.
//!
//! Nothing waits a fixed time for the app to exit. The installer is run by a copy of
//! this exe staged in the updates folder ([`apply_main`]), which waits for this process
//! to exit, runs the installer, and starts the app again. A relaunch is passed this
//! process's id ([`start_after_exit`]) and waits for it to exit before going on.
//!
//! A download is checked against the SHA-256 GitHub's API gives for it before it's
//! unpacked or run, as is one kept from an earlier check. Without one it isn't installed.
//!
//! Release notes (the release's Markdown body) are kept per version: the one a check
//! finds, and any other on request ([`Updater::notes`]), for the update dialog, the
//! card shown after updating and Settings.
//!
//! Two channels, both picked from the list of releases: stable takes the newest
//! published release; nightly also takes the prereleases built from main every night
//! there are new changes (tagged `v<version>-nightly.<date>`, named after the version
//! they lead up to; see .github/scripts/nightly-version.sh), whichever is newer. A
//! nightly build knows its version from `YTM_VERSION`, set when it was built. Switching
//! back to stable from a nightly installs the latest stable release, though its version
//! is lower.
//!
//! Dev hooks: `YTM_UPDATE_FORCE=1` treats any build as installed; `YTM_UPDATE_AS=<ver>`
//! pretends to be that version; `YTM_UPDATE_FLATPAK=1` (Linux) acts as a Flatpak;
//! `YTM_UPDATE_DRYRUN=1` logs the install command
//! instead of running it; `YTM_UPDATE_FEED=<url>` reads the release (or the list of
//! releases) from there (its assets need a `digest`, as GitHub's have).
//!
//! GitHub's API allows 60 requests an hour without a token, shared by everyone on the
//! same IP address (a VPN, a proxy, a carrier's NAT). `YTM_GITHUB_TOKEN` sends a token
//! with them for 5,000 an hour ([`github_api`]); a check turned down for the limit
//! tries again when it ends ([`State::RateLimited`]).

use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

const ALL_RELEASES: &str = "https://api.github.com/repos/grapedjuice/aeri/releases";
const BY_TAG: &str = "https://api.github.com/repos/grapedjuice/aeri/releases/tags/v";
pub const RELEASES: &str = "https://github.com/grapedjuice/aeri/releases";

/// The first argument of the staged helper (see [`apply_main`]).
const APPLY_FLAG: &str = "--apply-update";
/// `--after=<pid>`: wait for that process to exit first (see [`wait_for_predecessor`]).
const AFTER_FLAG: &str = "--after=";
/// The staged helper, and the note it leaves when an install fails, in the updates folder.
#[cfg_attr(not(windows), allow(dead_code))]
const HELPER: &str = "update.exe";
const FAILED: &str = "install-failed.txt";

/// Release notes by version: `None` while fetching or when there are none.
type Notes = Arc<Mutex<std::collections::HashMap<String, Option<String>>>>;

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Downloading { version: String, percent: u8 },
    /// `installer` is the setup exe, or for the portable build the new ytm-rs.exe.
    Ready { version: String, installer: PathBuf },
    /// A newer version is out, for a copy that can't install it itself (the .deb, the
    /// Arch package, the .rpm, a Flatpak): `url` is its package (for a Flatpak, the release's page,
    /// unused).
    Available { version: String, url: String },
    /// GitHub's API turned the check down for its rate limit, until then.
    RateLimited { until: Instant },
    Failed(String),
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    dir: PathBuf,
    wake: Arc<dyn Fn() + Send + Sync>,
    notes: Notes,
    /// Total downloads of every release asset: None until asked, Some(None) while fetching.
    downloads: Arc<Mutex<Option<Option<u64>>>>,
    /// The nightly channel, rather than stable.
    nightly: Arc<AtomicBool>,
}

/// What a nightly's version has between the base version and its build number.
const NIGHTLY: &str = "-nightly.";

/// The version this was built as: the release workflow's (`YTM_VERSION`), which for a
/// nightly is the version it leads up to with its build number
/// (`0.4.1-nightly.20261126` from Cargo.toml's 0.4.0), or Cargo.toml's.
pub fn build_version() -> String {
    option_env!("YTM_VERSION").filter(|v| !v.is_empty()).unwrap_or(env!("CARGO_PKG_VERSION")).to_owned()
}

/// Whether the release workflow built this copy, a nightly included: only it sets `YTM_VERSION`.
pub fn release_build() -> bool {
    option_env!("YTM_VERSION").is_some_and(|v| !v.is_empty())
}

pub fn current_version() -> String {
    std::env::var("YTM_UPDATE_AS").unwrap_or_else(|_| build_version())
}

/// Whether `version` is a nightly build's.
pub fn is_nightly(version: &str) -> bool {
    version.contains(NIGHTLY)
}

/// Which update channel to use at launch: the saved one, unless this is a nightly build
/// launched right after a stable one (replacing a stable package with a nightly leaves
/// `update_channel` as `"stable"` from the old copy, which would offer a downgrade).
/// In a Flatpak, Flatpak picks the version, so it's whichever this build is.
pub fn launch_nightly(saved: Option<&str>, last_version: Option<&str>, current_version: &str, flatpak: bool) -> bool {
    let current_nightly = is_nightly(current_version);
    if flatpak {
        return current_nightly;
    }
    let Some(saved_nightly) = saved.map(|v| v == "nightly") else {
        return current_nightly;
    };
    if current_nightly && !saved_nightly && last_version.is_some_and(|v| !is_nightly(v)) {
        return true;
    }
    saved_nightly
}

/// Whether this copy was installed by the installer (which leaves its uninstaller
/// beside the exe, or on Linux `install.sh` its `install.txt`), or on macOS runs from
/// an app bundle that isn't the portable one, so it's safe to update in place.
pub fn installed() -> bool {
    if std::env::var_os("YTM_UPDATE_FORCE").is_some() {
        return true;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    if cfg!(target_os = "macos") {
        return bundle_of(&exe).is_some() && portable_dir().is_none();
    }
    if appimage_file().is_some() {
        return true;
    }
    let marker = if cfg!(windows) { "unins000.exe" } else { "install.txt" };
    exe.parent().is_some_and(|d| d.join(marker).exists())
}

/// Whether this copy was installed from the .deb, which marks it with `deb.txt` beside
/// the binary. Apt owns it, so it never replaces itself.
pub fn deb() -> bool {
    static DEB: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DEB.get_or_init(|| cfg!(target_os = "linux") && std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("deb.txt").exists())).unwrap_or(false))
}

/// Whether this copy was installed from the Arch package, which marks it with
/// `pacman.txt` beside the binary. Pacman owns it, so like the .deb it never replaces
/// itself.
pub fn pacman() -> bool {
    static PACMAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PACMAN.get_or_init(|| cfg!(target_os = "linux") && std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("pacman.txt").exists())).unwrap_or(false))
}

/// Whether this copy was installed from the .rpm, which marks it with `rpm.txt` beside
/// the binary. Dnf or zypper owns it, so like the .deb it never replaces itself.
pub fn rpm() -> bool {
    static RPM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *RPM.get_or_init(|| cfg!(target_os = "linux") && std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("rpm.txt").exists())).unwrap_or(false))
}

/// Whether this copy runs from the AppImage, which marks it with `appimage.txt` beside
/// the binary inside it.
pub fn appimage() -> bool {
    static APPIMAGE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *APPIMAGE.get_or_init(|| cfg!(target_os = "linux") && std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("appimage.txt").exists())).unwrap_or(false))
}

/// The AppImage file this copy was started from, which an update replaces: the binary
/// itself sits in the image, mounted read-only while it runs. Its runtime says where it
/// is in `APPIMAGE`. Without that (started from an unpacked image), or where it can't
/// replace the file (someone else's, or in a folder it can't write to, such as /opt),
/// it only says a new version is out, as the .deb does.
pub fn appimage_file() -> Option<PathBuf> {
    static FILE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        let file = appimage().then(|| std::env::var_os("APPIMAGE").map(PathBuf::from)).flatten()?;
        (file.is_absolute() && file.is_file() && replaceable(&file)).then_some(file)
    })
    .clone()
}

/// Whether this user can put a new file in `file`'s place: it's theirs (which a folder
/// like /tmp also asks), in a folder they can write to.
#[cfg(unix)]
fn replaceable(file: &Path) -> bool {
    use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
    // SAFETY: no arguments, can't fail.
    let mine = std::fs::symlink_metadata(file).is_ok_and(|m| m.uid() == unsafe { libc::geteuid() });
    let Some(Ok(dir)) = file.parent().map(|d| std::ffi::CString::new(d.as_os_str().as_bytes())) else { return false };
    // SAFETY: a NUL-terminated path that outlives the call.
    mine && unsafe { libc::access(dir.as_ptr(), libc::W_OK | libc::X_OK) == 0 }
}

#[cfg(not(unix))]
fn replaceable(_: &Path) -> bool {
    false
}

/// Whether this copy runs as a Flatpak. Flatpak owns it, so like the .deb it never
/// replaces itself, and there's no package to download either: Flatpak updates it.
pub fn flatpak() -> bool {
    static FLATPAK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLATPAK.get_or_init(|| cfg!(target_os = "linux") && in_flatpak(Path::new("/.flatpak-info"), std::env::var_os("YTM_UPDATE_FLATPAK").is_some()))
}

/// Every Flatpak sandbox has `/.flatpak-info` (`info`), outside one nothing does.
/// `FLATPAK_ID` isn't asked: it's set in the sandbox too, but can be passed on to
/// programs started outside it. `pretend` is the dev hook.
fn in_flatpak(info: &Path, pretend: bool) -> bool {
    pretend || info.is_file()
}

/// Whether a package manager owns this copy (the .deb, the Arch package, the .rpm or a
/// Flatpak), or it's an AppImage with no file to replace: it only says a new version is out.
pub fn packaged() -> bool {
    flatpak() || deb() || pacman() || rpm() || (appimage() && appimage_file().is_none())
}

/// What to do with the new version, for a copy a package manager owns. A Flatpak
/// comes first: one made from the .deb or the Arch package keeps its marker.
pub fn package_step() -> &'static str {
    if flatpak() {
        crate::tr!("window-package-flatpak")
    } else if pacman() {
        crate::tr!("window-package-instructions")
    } else if rpm() {
        crate::tr!("window-package-rpm")
    } else if appimage() {
        crate::tr!("window-package-appimage")
    } else {
        crate::tr!("window-package-download")
    }
}

/// On Linux, another copy installed the other way (one from install.sh beside the
/// .deb's, the Arch package's or the .rpm's, or the other way round), which would otherwise be left
/// behind: the menu and the `ytm-rs` command open the install.sh one. What it's from,
/// and the command that removes it.
pub fn other_copy() -> Option<(&'static str, &'static str)> {
    // An AppImage is a file of its own, beside whatever else is installed.
    if !cfg!(target_os = "linux") || appimage() {
        return None;
    }
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if packaged() {
        home.join(".local/lib/ytm-rs/install.txt").exists().then_some(("install.sh", "~/.local/lib/ytm-rs/install.sh --uninstall"))
    } else if !installed() {
        None
    } else if Path::new("/usr/lib/ytm-rs/deb.txt").exists() {
        Some((crate::tr!("settings-another-copy-deb"), "sudo apt remove ytm-rs"))
    } else if Path::new("/usr/lib/ytm-rs/pacman.txt").exists() {
        Some((crate::tr!("settings-another-copy-arch"), "sudo pacman -R ytm-rs"))
    } else {
        Path::new("/usr/lib/ytm-rs/rpm.txt").exists().then(|| (crate::tr!("settings-another-copy-rpm"), "sudo rpm -e ytm-rs"))
    }
}

/// A version as the .deb's file name has it: a nightly (`0.4.1-nightly.20261126`) as
/// `0.4.1+nightly.20261126`, the name copies before 0.4.1 look for. Inside, linux/deb.sh
/// gives the package `0.4.1~nightly.20261126`, which dpkg puts before 0.4.1.
pub fn deb_version(version: &str) -> String {
    version.replacen(NIGHTLY, "+nightly.", 1)
}

/// The Arch package's file, as linux/arch.sh names it: a nightly
/// (`0.4.1-nightly.20261126`) as `0.4.1.nightly.20261126`, the name copies before 0.4.1
/// look for. Inside, its pkgver is `0.4.1nightly.20261126`, which pacman puts before 0.4.1.
fn pacman_package(app: &str, version: &str, arch: &str) -> String {
    format!("{app}-{}-1-{arch}.pkg.tar.zst", version.replace('-', "."))
}

/// The .rpm's file, as linux/rpm.sh names it: a nightly (`0.4.1-nightly.20261126`) as
/// `0.4.1.nightly.20261126`, as the Arch package's. Inside, its version is
/// `0.4.1~nightly.20261126`, which rpm puts before 0.4.1.
fn rpm_package(app: &str, version: &str, arch: &str) -> String {
    format!("{app}-{}-1.{arch}.rpm", version.replace('-', "."))
}

/// The `.app` bundle a binary is in (`X.app/Contents/MacOS/ytm-rs`).
pub(crate) fn bundle_of(exe: &Path) -> Option<&Path> {
    exe.ancestors().nth(3).filter(|a| a.extension().is_some_and(|x| x == "app"))
}

/// What a release's files start with: the app's name, and the one it had before, which is
/// all that releases from then have. Copies from then look for the old one, so each file
/// is published under both (.github/scripts/release-files.sh).
const ASSET_APPS: [&str; 2] = ["aeri", "ytm-rs"];

/// How this copy was installed, which decides the file it updates from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// The setup exe, the disk image or install.sh.
    Installed,
    Portable,
    Deb,
    Pacman,
    Rpm,
    AppImage,
}

fn kind() -> Kind {
    let linux = cfg!(target_os = "linux");
    if linux && pacman() {
        Kind::Pacman
    } else if linux && rpm() {
        Kind::Rpm
    } else if linux && appimage() {
        Kind::AppImage
    } else if linux && deb() {
        Kind::Deb
    } else if portable_dir().is_some() {
        Kind::Portable
    } else {
        Kind::Installed
    }
}

/// The release asset a copy updates from, by the name `app` (one of `ASSET_APPS`).
fn asset_name(app: &str, kind: Kind, version: &str, os: &str, arch: &str) -> String {
    match kind {
        Kind::Pacman => return pacman_package(app, version, arch),
        Kind::Rpm => return rpm_package(app, version, arch),
        Kind::AppImage => return format!("{app}-{version}-linux-{arch}.AppImage"),
        Kind::Deb => {
            let arch = if arch == "x86_64" { "amd64" } else if arch == "aarch64" { "arm64" } else { arch };
            return format!("{app}_{}_{arch}.deb", deb_version(version));
        }
        Kind::Installed | Kind::Portable => {}
    }
    let portable = kind == Kind::Portable;
    if os == "linux" {
        let kind = if portable { "portable-" } else { "" };
        return format!("{app}-{kind}{version}-linux-{arch}.tar.gz");
    }
    // ARM64 Windows builds have their own assets; x64 keeps the original names.
    let (suffix, setup) = if os == "macos" {
        (format!("-macos-{arch}"), "dmg")
    } else {
        (if arch == "aarch64" { "-arm64" } else { "" }.to_owned(), "exe")
    };
    if portable { format!("{app}-portable-{version}{suffix}.zip") } else { format!("{app}-setup-{version}{suffix}.{setup}") }
}

/// The asset of `release` a copy updates from, by the app's name or else its old one.
fn find_asset<'a>(release: &'a serde_json::Value, kind: Kind, version: &str, os: &str, arch: &str) -> Option<&'a serde_json::Value> {
    let assets = release["assets"].as_array()?;
    ASSET_APPS.iter().find_map(|app| {
        let want = asset_name(app, kind, version, os, arch);
        assets.iter().find(|a| a["name"] == want.as_str())
    })
}

/// The portable build's folder: the download ships a `portable.txt` beside the exe
/// (on macOS inside the app bundle, where code signing allows it), which keeps
/// settings in `data` next to it (next to the bundle) and has updates replace it in place.
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if let Some(app) = bundle_of(&exe) {
        // Opened without being moved out of quarantine, macOS runs the app from a
        // random read-only copy; there's no folder beside it to keep data in.
        if app.to_string_lossy().contains("/AppTranslocation/") {
            return None;
        }
        if !app.join("Contents/Resources/portable.txt").exists() {
            return None;
        }
        return app.parent().map(Path::to_path_buf);
    }
    let dir = exe.parent()?.to_path_buf();
    dir.join("portable.txt").exists().then_some(dir)
}

/// Remove the exe a portable update replaced (it was still running then), and any
/// new one a failed swap left beside it.
pub fn clean_portable() {
    if portable_dir().is_some()
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::fs::remove_file(exe.with_extension("exe.old"));
        let _ = std::fs::remove_file(exe.with_extension("exe.new"));
    }
}

/// A relaunch (`--after=<pid>`) waits for the copy that started it to exit, so the two
/// never run at once. Before anything else, even the single-instance handoff.
pub fn wait_for_predecessor() {
    let pid = std::env::args_os().skip(1).find_map(|a| a.to_str()?.strip_prefix(AFTER_FLAG)?.parse().ok());
    if let Some(pid) = pid {
        wait_for_exit(pid);
    }
}

/// Start `exe` once this process has exited: it waits for this one
/// ([`wait_for_predecessor`]), so this process can take as long as it needs to close.
pub fn start_after_exit(exe: &Path) -> bool {
    start_after_exit_with_args(exe, &[])
}

/// Start again with extra arguments, after this process exits.
pub fn start_after_exit_with_args(exe: &Path, args: &[&str]) -> bool {
    let after = format!("{AFTER_FLAG}{}", std::process::id());
    #[cfg(target_os = "macos")]
    if let Some(app) = bundle_of(exe) {
        // Through Launch Services; `-n` starts a new copy while this one is still up.
        return spawn(Command::new("open").arg("-n").arg(app).arg("--args").arg(&after).args(args));
    }
    spawn(Command::new(exe).arg(after).args(args))
}

/// Wait for process `pid` to exit, however long it takes: going ahead early would run
/// two copies at once (or hand off to one that's closing).
#[cfg(windows)]
fn wait_for_exit(pid: u32) {
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetProcessTimes, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    // SAFETY: out-params of the right types, and a handle opened, waited on and closed
    // here. One that can't be opened belongs to a process that has already exited.
    unsafe {
        let started = |h: HANDLE| {
            let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
            let _ = GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user);
            (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime)
        };
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            // One started after this process has the id only because ours has exited.
            if started(h) <= started(GetCurrentProcess()) {
                let _ = WaitForSingleObject(h, INFINITE);
            }
            let _ = CloseHandle(h);
        }
    }
}

#[cfg(unix)]
fn wait_for_exit(pid: u32) {
    // Started straight from it (always, but for `open` on macOS), this process is its
    // child until it exits: as a zombie it would still answer `kill`. Through `open`,
    // it's gone once `kill` can't find it.
    let child = cfg!(not(target_os = "macos")) || std::os::unix::process::parent_id() == pid;
    // SAFETY: signal 0 only checks that the process exists.
    let alive = || if child { std::os::unix::process::parent_id() == pid } else { unsafe { libc::kill(pid as libc::pid_t, 0) == 0 } };
    while alive() {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The staged helper: when this process was started as one, apply the update and
/// return true (the caller exits). Arguments: the old process's id, the installer, the
/// folder to install to, `/ALLUSERS` or `/CURRENTUSER`, and `1` to start the app after.
pub fn apply_main() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_none_or(|a| a != APPLY_FLAG) {
        return false;
    }
    #[cfg(windows)]
    if let [pid, installer, dir, scope, relaunch] = &args[1..] {
        wait_for_exit(pid.to_str().and_then(|p| p.parse().ok()).unwrap_or(0));
        let installer = Path::new(installer);
        let updates = installer.parent().unwrap_or(Path::new("."));
        let arg = |name: &str, value: &std::ffi::OsStr| {
            let mut a = OsString::from(name);
            a.push(value);
            a
        };
        let status = Command::new(installer)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .arg(scope)
            .arg(arg("/DIR=", dir.as_os_str()))
            .arg(arg("/LOG=", updates.join("install.log").as_os_str()))
            .status();
        // The next launch logs it (this process has no log of its own).
        let failed = match status {
            Ok(s) if s.success() => None,
            Ok(s) => Some(format!("the installer exited with {s}")),
            Err(e) => Some(format!("couldn't run the installer: {e}")),
        };
        if let Some(why) = failed {
            let _ = std::fs::write(updates.join(FAILED), why);
        }
        // Even after a failure: the installer rolls back, so the old version is still there.
        // After this helper exits, so the next launch can delete it.
        let exe = Path::new(dir).join("ytm-rs.exe");
        if relaunch == "1" && exe.exists() {
            start_after_exit(&exe);
        }
    }
    true
}

/// Start a program that outlives this process; false if it couldn't be.
fn spawn(cmd: &mut Command) -> bool {
    cmd.stdin(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own process group, so it isn't taken down with this one.
        cmd.process_group(0);
    }
    cmd.spawn().inspect_err(|e| log::warn!("update: couldn't start {}: {e}", cmd.get_program().display())).is_ok()
}

/// `a` is newer than `b` (dotted numeric versions, a leading "v" ignored). A nightly
/// (`0.4.1-nightly.20261126`) is named after the version it leads up to, so it's older
/// than that release and newer than any lower version; nightlies of a version go by
/// build. Nightlies before 0.4.1 were named after the release before them
/// (`0.4.0-nightly.20261125`, built after 0.4.0), so they count as before it now:
/// only copies from before this run them, and they go on to the newer names
/// (`0.4.1-nightly.*` is newer than them by the old order too).
///
/// 2.0.x was a joke between 0.3.4 and 0.4.0, so it counts as 0.3.4.x: 2.0.2
/// and the 2.0.3 that brings it back go on to 0.4.0, and nothing goes back to them.
/// A real 2.0 would have to skip to 2.1.
pub fn newer(a: &str, b: &str) -> bool {
    let nums = |s: &str| s.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let base = |s: &str| match nums(s).as_slice() {
        [2, 0, rest @ ..] => [0, 3, 4].iter().chain(rest).copied().collect(),
        n => n.to_vec(),
    };
    let parse = |v: &str| {
        let v = v.trim_start_matches('v');
        match v.split_once(NIGHTLY) {
            Some((b, build)) => (base(b), Some(nums(build))),
            None => (base(v), None),
        }
    };
    let cmp = |a: &[u64], b: &[u64]| {
        (0..a.len().max(b.len())).map(|i| a.get(i).copied().unwrap_or(0).cmp(&b.get(i).copied().unwrap_or(0))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    };
    let (a, b) = (parse(a), parse(b));
    match cmp(&a.0, &b.0) {
        Ordering::Equal => match (a.1, b.1) {
            (Some(x), Some(y)) => cmp(&x, &y).is_gt(),
            (None, Some(_)) => true,
            _ => false,
        },
        o => o.is_gt(),
    }
}

/// The release to update to from what the feed returned: a single release, or the
/// list of them, from which the newest stable one, or on the nightly channel the newest
/// stable or nightly one. Other prereleases (test builds) are never picked.
fn pick_release(feed: serde_json::Value, nightly: bool) -> Option<serde_json::Value> {
    let serde_json::Value::Array(list) = feed else { return Some(feed) };
    let tag = |r: &serde_json::Value| r["tag_name"].as_str().unwrap_or_default().to_owned();
    list.into_iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter(|r| if r["prerelease"].as_bool().unwrap_or(false) { nightly && is_nightly(&tag(r)) } else { true })
        .reduce(|best, r| if newer(&tag(&r), &tag(&best)) { r } else { best })
}

/// Whether `tag` is the one to install over `current`: newer, or on the stable channel,
/// the stable release in place of a nightly build.
fn wanted(tag: &str, current: &str, nightly: bool) -> bool {
    newer(tag, current) || (!nightly && is_nightly(current) && !is_nightly(tag) && !tag.is_empty() && tag.trim_start_matches('v') != current)
}

impl Updater {
    pub fn new(data_dir: &Path, nightly: bool, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let dir = data_dir.join("updates");
        // What the last install's helper left behind.
        #[cfg(windows)]
        let _ = std::fs::remove_file(dir.join(HELPER));
        if let Ok(why) = std::fs::read_to_string(dir.join(FAILED)) {
            log::warn!("update: the last update didn't install: {why} (see {})", dir.join("install.log").display());
            let _ = std::fs::remove_file(dir.join(FAILED));
        }
        Self {
            state: Arc::new(Mutex::new(State::Idle)),
            dir,
            wake: Arc::new(wake),
            notes: Default::default(),
            downloads: Default::default(),
            nightly: Arc::new(AtomicBool::new(nightly)),
        }
    }

    /// Switch channel. What was found or downloaded for the other one is dropped; a
    /// check under way starts over on the new channel when it ends.
    pub fn set_nightly(&self, nightly: bool) {
        if self.nightly.swap(nightly, Relaxed) == nightly {
            return;
        }
        let mut state = self.state.lock().unwrap();
        if !matches!(*state, State::Checking | State::Downloading { .. }) {
            *state = State::Idle;
        }
        drop(state);
        (self.wake)();
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn set(&self, s: State) {
        *self.state.lock().unwrap() = s;
        (self.wake)();
    }

    /// Release notes (Markdown) for `version`, fetched in the background the first time
    /// they're asked for; `None` until they arrive, or if the release has none.
    pub fn notes(&self, version: &str) -> Option<String> {
        let version = version.trim_start_matches('v').to_owned();
        {
            let mut notes = self.notes.lock().unwrap();
            if let Some(n) = notes.get(&version) {
                return n.clone();
            }
            notes.insert(version.clone(), None);
        }
        let this = self.clone();
        std::thread::spawn(move || {
            let fetch = async {
                let http = client()?;
                let release: serde_json::Value = github_api(&http, &format!("{BY_TAG}{version}")).await?.json().await?;
                anyhow::Ok(release["body"].as_str().map(str::to_owned))
            };
            let body = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt.block_on(fetch).unwrap_or_else(|e| {
                    log::warn!("update: notes for {version}: {e:#}");
                    None
                }),
                Err(_) => None,
            };
            if body.is_some() {
                this.notes.lock().unwrap().insert(version.clone(), body);
                (this.wake)();
            }
        });
        None
    }

    /// How many times the app has been downloaded: every release asset's GitHub download
    /// count added up (installers, plus the copies the updater fetched). A file published
    /// under both names (`ASSET_APPS`) has a count for each, so none counts twice. Fetched in
    /// the background the first time it's asked for; `None` until it arrives.
    pub fn downloads(&self) -> Option<u64> {
        {
            let mut d = self.downloads.lock().unwrap();
            if let Some(n) = *d {
                return n;
            }
            *d = Some(None);
        }
        let this = self.clone();
        std::thread::spawn(move || {
            let fetch = async {
                let http = client()?;
                let mut total = 0;
                for page in 1.. {
                    let releases: Vec<serde_json::Value> = github_api(&http, &format!("{ALL_RELEASES}?per_page=100&page={page}")).await?.json().await?;
                    total += releases.iter().flat_map(|r| r["assets"].as_array().into_iter().flatten()).filter_map(|a| a["download_count"].as_u64()).sum::<u64>();
                    if releases.len() < 100 {
                        break;
                    }
                }
                anyhow::Ok(total)
            };
            let total = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(anyhow::Error::from).and_then(|rt| rt.block_on(fetch));
            match total {
                Ok(n) => {
                    *this.downloads.lock().unwrap() = Some(Some(n));
                    (this.wake)();
                }
                Err(e) => log::warn!("update: download count: {e:#}"),
            }
        });
        None
    }

    /// Check for a newer release and download it, in the background.
    pub fn check(&self) {
        if matches!(self.state(), State::Checking | State::Downloading { .. } | State::Ready { .. }) {
            return;
        }
        self.set(State::Checking);
        let this = self.clone();
        std::thread::spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => return this.set(State::Failed(e.to_string())),
            };
            loop {
                let nightly = this.nightly.load(Relaxed);
                let result = rt.block_on(this.run(nightly));
                // The channel changed while this ran: check again on the new one.
                if this.nightly.load(Relaxed) != nightly {
                    continue;
                }
                match result {
                    Ok(s) => this.set(s),
                    Err(e) => match e.downcast_ref::<RateLimited>() {
                        Some(&RateLimited(until)) => {
                            log::warn!("update check: GitHub's rate limit, trying again in {}s", until.saturating_duration_since(Instant::now()).as_secs());
                            this.set(State::RateLimited { until });
                        }
                        None => {
                            log::warn!("update check failed: {e:#}");
                            this.set(State::Failed(format!("{e:#}")));
                        }
                    },
                }
                break;
            }
        });
    }

    async fn run(&self, nightly: bool) -> anyhow::Result<State> {
        let http = client()?;
        // The list, on stable too: GitHub's latest release is the one copies before 2.0.3
        // read, so it can stay the 2.0.3 that brings 2.0.2 back to 0.x while 0.x goes on.
        let feed = std::env::var("YTM_UPDATE_FEED").unwrap_or_else(|_| format!("{ALL_RELEASES}?per_page=30"));
        let feed: serde_json::Value = github_api(&http, &feed).await?.json().await?;
        let release = pick_release(feed, nightly).ok_or_else(|| anyhow::anyhow!("no releases found"))?;
        let tag = release["tag_name"].as_str().unwrap_or_default();
        if let Some(body) = release["body"].as_str() {
            self.notes.lock().unwrap().insert(tag.trim_start_matches('v').to_owned(), Some(body.to_owned()));
        }
        let current = current_version();
        if !wanted(tag, &current, nightly) {
            log::info!("update: {current} is current (latest {tag}, {} channel)", if nightly { "nightly" } else { "stable" });
            return Ok(State::UpToDate);
        }
        let version = tag.trim_start_matches('v').to_owned();
        // A Flatpak downloads nothing, so it doesn't wait for an asset (and there's none
        // for every architecture it may run on): the link is to the release's page.
        if flatpak() {
            log::info!("update: {version} is out");
            return Ok(State::Available { url: format!("{RELEASES}/tag/{tag}"), version });
        }
        let portable = portable_dir().is_some();
        let (kind, os, arch) = (kind(), std::env::consts::OS, std::env::consts::ARCH);
        // A release published before its installer was built: nothing to install
        // yet, so this isn't an error. The next check picks it up.
        let Some(asset) = find_asset(&release, kind, &version, os, arch) else {
            log::info!("update: release {tag} has no {} yet", asset_name(ASSET_APPS[0], kind, &version, os, arch));
            return Ok(State::UpToDate);
        };
        let want = asset["name"].as_str().unwrap_or_default();
        let url = asset["browser_download_url"].as_str().ok_or_else(|| anyhow::anyhow!("asset has no URL"))?;
        if packaged() {
            log::info!("update: {version} is out");
            return Ok(State::Available { version, url: url.to_owned() });
        }
        // Nothing is installed that can't be checked, so without a hash it isn't downloaded.
        let sum = asset_sha256(asset).ok_or_else(|| anyhow::anyhow!("release {tag} gives no SHA-256 for {want}"))?;
        let size = asset["size"].as_u64().unwrap_or(0);
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(want);
        if std::fs::metadata(&path).map(|m| m.len()).ok() != Some(size) || size == 0 {
            log::info!("update: downloading {version} ({size} bytes)");
            self.set(State::Downloading { version: version.clone(), percent: 0 });
            let mut resp = http.get(url).send().await?.error_for_status()?;
            // Stream to a file beside, then rename, so a half-written file is never taken as ready.
            let part = path.with_extension("part");
            let mut file = std::io::BufWriter::new(std::fs::File::create(&part)?);
            let (mut got, mut shown) = (0u64, 0u8);
            while let Some(chunk) = resp.chunk().await? {
                std::io::Write::write_all(&mut file, &chunk)?;
                got += chunk.len() as u64;
                let percent = (got * 100).checked_div(size).map_or(0, |p| p.min(100) as u8);
                if percent != shown {
                    shown = percent;
                    self.set(State::Downloading { version: version.clone(), percent });
                }
            }
            std::io::Write::flush(&mut file)?;
            drop(file);
            if size > 0 && got != size {
                let _ = std::fs::remove_file(&part);
                anyhow::bail!("download incomplete ({got} of {size} bytes)");
            }
            std::fs::rename(&part, &path)?;
        }
        // Against the hash GitHub's API gives for the asset, a download kept from an
        // earlier check too: the right size doesn't say the file is the release's.
        let got = file_sha256(&path)?;
        if got != sum {
            let _ = std::fs::remove_file(&path);
            anyhow::bail!("{want}'s SHA-256 is {got}, not {sum}");
        }
        // Old downloads are no longer needed.
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p != path {
                    let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                }
            }
        }
        let unpacked = self.dir.join(format!("ytm-rs-{version}"));
        let ready = if cfg!(target_os = "macos") && !portable {
            open_dmg(&path, &unpacked)?
        } else if appimage_file().is_some() {
            // The AppImage is the whole app, nothing to unpack.
            path
        } else if portable || cfg!(unix) {
            unzip_exe(&path, &unpacked)?
        } else {
            path
        };
        log::info!("update: {version} ready at {}", ready.display());
        Ok(State::Ready { version, installer: ready })
    }

    /// Run the downloaded installer silently once this process has exited, then
    /// (if `relaunch`) start the updated app.
    pub fn install(&self, relaunch: bool) {
        let State::Ready { installer, .. } = self.state() else { return };
        // An AppImage's binary is in its image, gone once it exits: the image file is
        // what's replaced and started again.
        let exe = appimage_file().unwrap_or_else(|| std::env::current_exe().unwrap_or_default());
        if !self.apply(&installer, &exe, relaunch) && relaunch {
            // Nothing changed: start this version again.
            start_after_exit(&exe);
        }
    }

    /// Replace the app (and start it after, if `relaunch`); false if it couldn't be.
    #[cfg(unix)]
    fn apply(&self, installer: &Path, exe: &Path, relaunch: bool) -> bool {
        #[cfg(target_os = "macos")]
        if let (Some(new), Some(app)) = (bundle_of(installer), bundle_of(exe)) {
            return replace_bundle(new, app, relaunch);
        }
        replace_binary(installer, exe, relaunch)
    }

    #[cfg(windows)]
    fn apply(&self, installer: &Path, exe: &Path, relaunch: bool) -> bool {
        if portable_dir().is_some() {
            return swap_exe(installer, exe, relaunch);
        }
        // Update the copy that's running, where it is (an all-users install asks for
        // admin rights).
        let Some(dir) = exe.parent() else { return false };
        let scope = if all_users(dir) { "/ALLUSERS" } else { "/CURRENTUSER" };
        // A copy of this exe runs it, as this one can't be replaced while it runs.
        let helper = self.dir.join(HELPER);
        let mut cmd = Command::new(&helper);
        cmd.arg(APPLY_FLAG).arg(std::process::id().to_string()).arg(installer).arg(dir).arg(scope).arg(if relaunch { "1" } else { "0" });
        if std::env::var_os("YTM_UPDATE_DRYRUN").is_some() {
            log::info!("update (dry run): {cmd:?}");
            return true;
        }
        let _ = std::fs::remove_file(&helper);
        if let Err(e) = std::fs::copy(exe, &helper) {
            log::warn!("update: couldn't stage the updater: {e}");
            return false;
        }
        log::info!("update: installing {}", installer.display());
        spawn(&mut cmd)
    }
}

/// Whether the copy in `dir` is the all-users install: the installer records where it
/// put that one under HKLM (else it's under Program Files, where per-user ones aren't).
#[cfg(windows)]
fn all_users(dir: &Path) -> bool {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: an out-buffer of the size passed; the strings are static. The key is the
    // installer's AppId.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B7C4A-2D1F-4C8E-9B3A-7F5D1E2A9C40}_is1"),
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let recorded = String::from_utf16_lossy(&buf[..len]);
    let here = dir.to_string_lossy();
    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    (read.is_ok() && recorded.trim_end_matches('\\').eq_ignore_ascii_case(here.trim_end_matches('\\'))) || program_files.is_some_and(|p| dir.starts_with(p))
}

/// The portable update: Windows lets a running exe be renamed, so move this one aside
/// and put the new one in its place (the next launch deletes the old one). The new one
/// is copied beside it first, so the exe is only ever renamed: never missing or half
/// written.
#[cfg(windows)]
fn swap_exe(new: &Path, exe: &Path, relaunch: bool) -> bool {
    let (old, next) = (exe.with_extension("exe.old"), exe.with_extension("exe.new"));
    if std::env::var_os("YTM_UPDATE_DRYRUN").is_some() {
        log::info!("update (dry run): {} aside to {}, {} in its place", exe.display(), old.display(), new.display());
        return true;
    }
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::copy(new, &next) {
        let _ = std::fs::remove_file(&next);
        log::warn!("update: couldn't copy the new version: {e}");
        return false;
    }
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&next);
        log::warn!("update: couldn't move {} aside: {e}", exe.display());
        return false;
    }
    if let Err(e) = std::fs::rename(&next, exe) {
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(&next);
        log::warn!("update: couldn't put the new version in place: {e}");
        return false;
    }
    log::info!("update: replaced {}", exe.display());
    if relaunch {
        start_after_exit(exe);
    }
    true
}

/// Linux: rename the new binary over this one. The running process keeps its copy
/// open until it exits; the next launch runs the new one.
#[cfg(unix)]
fn replace_binary(new: &Path, exe: &Path, relaunch: bool) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let tmp = exe.with_file_name(".ytm-rs.new");
    if std::env::var_os("YTM_UPDATE_DRYRUN").is_some() {
        log::info!("update (dry run): {} over {}", new.display(), exe.display());
        return true;
    }
    let done = std::fs::copy(new, &tmp)
        .and_then(|_| std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)))
        .and_then(|_| std::fs::rename(&tmp, exe));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&tmp);
        log::warn!("update: couldn't replace {}: {e}", exe.display());
        return false;
    }
    log::info!("update: replaced {}", exe.display());
    if relaunch {
        start_after_exit(exe);
    }
    true
}

/// macOS: put the new app bundle where this one is, so its Info.plist and icon update
/// too. A running app's bundle can be moved; this process keeps running from the old
/// one until it exits.
#[cfg(target_os = "macos")]
fn replace_bundle(new: &Path, app: &Path, relaunch: bool) -> bool {
    let parent = app.parent().unwrap_or(Path::new("/"));
    let (tmp, old) = (parent.join(".ytm-rs.app.new"), parent.join(".ytm-rs.app.old"));
    if std::env::var_os("YTM_UPDATE_DRYRUN").is_some() {
        log::info!("update (dry run): {} in place of {}", new.display(), app.display());
        return true;
    }
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::remove_dir_all(&old);
    // ditto copies a bundle whole: symlinks, permissions, signature.
    let copied = std::process::Command::new("ditto").arg(new).arg(&tmp).status().is_ok_and(|s| s.success());
    if !copied {
        let _ = std::fs::remove_dir_all(&tmp);
        log::warn!("update: couldn't copy {} beside {}", new.display(), app.display());
        return false;
    }
    if let Err(e) = std::fs::rename(app, &old) {
        let _ = std::fs::remove_dir_all(&tmp);
        log::warn!("update: couldn't move {} aside: {e}", app.display());
        return false;
    }
    if let Err(e) = std::fs::rename(&tmp, app) {
        let _ = std::fs::rename(&old, app);
        let _ = std::fs::remove_dir_all(&tmp);
        log::warn!("update: couldn't put the new version in place: {e}");
        return false;
    }
    let _ = std::fs::remove_dir_all(&old);
    log::info!("update: replaced {}", app.display());
    if relaunch {
        start_after_exit(&app.join("Contents/MacOS/ytm-rs"));
    }
    true
}

/// macOS: the app from a downloaded installer disk image, copied out into `dir`.
fn open_dmg(dmg: &Path, dir: &Path) -> anyhow::Result<PathBuf> {
    let _ = std::fs::remove_dir_all(dir);
    let mnt = dir.join("mnt");
    std::fs::create_dir_all(&mnt)?;
    let attached = std::process::Command::new("hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-quiet", "-mountpoint"]).arg(&mnt).arg(dmg).status()?;
    anyhow::ensure!(attached.success(), "couldn't open {}", dmg.display());
    let copied = std::process::Command::new("ditto").arg(mnt.join("ytm-rs.app")).arg(dir.join("ytm-rs.app")).status();
    let _ = std::process::Command::new("hdiutil").args(["detach", "-quiet"]).arg(&mnt).status();
    let exe = dir.join("ytm-rs.app/Contents/MacOS/ytm-rs");
    anyhow::ensure!(copied.is_ok_and(|s| s.success()) && exe.exists(), "couldn't copy the app out of {}", dmg.display());
    Ok(exe)
}

/// The new binary from a downloaded update (the portable zip, or on Linux the
/// tarball), unpacked into `dir` with tar (on Windows, its own; macOS's reads zips).
fn unzip_exe(zip: &Path, dir: &Path) -> anyhow::Result<PathBuf> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    #[cfg(windows)]
    let mut cmd = {
        let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        std::process::Command::new(system.join(r"System32\tar.exe"))
    };
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("tar");
    cmd.arg("-xf").arg(zip).arg("-C").arg(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let status = cmd.status()?;
    #[cfg(windows)]
    let exe = dir.join("ytm-rs.exe");
    // Everything is in one top-level folder: the binary, or on macOS the app bundle.
    #[cfg(not(windows))]
    let exe = std::fs::read_dir(dir)?
        .flatten()
        .flat_map(|e| [e.path().join("ytm-rs"), e.path().join("ytm-rs.app/Contents/MacOS/ytm-rs")])
        .find(|p| p.is_file())
        .unwrap_or_else(|| dir.join("ytm-rs"));
    anyhow::ensure!(status.success() && exe.exists(), "couldn't unpack {}", zip.display());
    Ok(exe)
}

/// A release asset's SHA-256 as GitHub's API gives it (`"digest": "sha256:<hex>"`), in
/// lowercase hex.
pub(crate) fn asset_sha256(asset: &serde_json::Value) -> Option<String> {
    asset["digest"].as_str()?.strip_prefix("sha256:").map(str::to_ascii_lowercase)
}

fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

/// GitHub's API turned a request down for its rate limit, until then.
#[derive(Debug)]
pub(crate) struct RateLimited(pub Instant);

impl std::fmt::Display for RateLimited {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("GitHub's rate limit")
    }
}

impl std::error::Error for RateLimited {}

/// A GitHub token for a higher API rate limit. Not `GITHUB_TOKEN`: plenty of people have
/// one of those set for other tools, with more access than this needs.
const TOKEN_VAR: &str = "YTM_GITHUB_TOKEN";

/// GET `url`, with the token in `YTM_GITHUB_TOKEN` if it's for GitHub's API (never for a
/// download or another feed). A refusal for the rate limit is a [`RateLimited`] error.
pub(crate) async fn github_api(http: &reqwest::Client, url: &str) -> anyhow::Result<reqwest::Response> {
    let token = std::env::var(TOKEN_VAR).ok().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty() && url.starts_with("https://api.github.com/"));
    let mut req = http.get(url).timeout(Duration::from_secs(60));
    if let Some(t) = &token {
        req = req.bearer_auth(t);
    }
    let resp = req.send().await?;
    let status = resp.status();
    if let Some(wait) = rate_limit_wait(status, resp.headers(), SystemTime::now()) {
        return Err(RateLimited(Instant::now() + wait).into());
    }
    if status == reqwest::StatusCode::UNAUTHORIZED && token.is_some() {
        anyhow::bail!("GitHub didn't accept the token in {TOKEN_VAR}");
    }
    // A secondary limit can come without its headers: the body says so.
    if status == reqwest::StatusCode::FORBIDDEN {
        if resp.text().await.unwrap_or_default().contains("rate limit") {
            return Err(RateLimited(Instant::now() + Duration::from_secs(60)).into());
        }
        anyhow::bail!("{status} from {url}");
    }
    Ok(resp.error_for_status()?)
}

/// How long until a refusal for GitHub's rate limit ends, if this is one: `retry-after`
/// for a secondary limit, else `x-ratelimit-reset` once `x-ratelimit-remaining` is 0,
/// else a minute for a 429. Between a minute and an hour, whatever the clocks say.
fn rate_limit_wait(status: reqwest::StatusCode, headers: &reqwest::header::HeaderMap, now: SystemTime) -> Option<Duration> {
    if !matches!(status.as_u16(), 403 | 429) {
        return None;
    }
    let num = |name: &str| headers.get(name)?.to_str().ok()?.trim().parse::<u64>().ok();
    let wait = match num("retry-after") {
        Some(secs) => secs,
        None if num("x-ratelimit-remaining") == Some(0) => {
            num("x-ratelimit-reset").map_or(3600, |reset| reset.saturating_sub(now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()))
        }
        None if status == reqwest::StatusCode::TOO_MANY_REQUESTS => 60,
        None => return None,
    };
    Some(Duration::from_secs(wait.clamp(60, 3600)))
}

fn client() -> anyhow::Result<reqwest::Client> {
    Ok(crate::proxy::apply(reqwest::Client::builder()).user_agent(concat!("Aeri/", env!("CARGO_PKG_VERSION"))).connect_timeout(std::time::Duration::from_secs(10)).read_timeout(std::time::Duration::from_secs(30)).build()?)
}

#[cfg(test)]
mod tests {
    use super::{ASSET_APPS, Kind, asset_name, asset_sha256, deb_version, file_sha256, find_asset, in_flatpak, launch_nightly, newer, pacman_package, pick_release, rate_limit_wait, rpm_package, wanted};
    use reqwest::{StatusCode, header::HeaderMap};
    use serde_json::json;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn a_rate_limit_ends_when_github_says() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let headers = |pairs: &[(&'static str, &str)]| pairs.iter().map(|(k, v)| (reqwest::header::HeaderName::from_static(k), v.parse().unwrap())).collect::<HeaderMap>();
        let end = |status, pairs: &[(&'static str, &str)]| rate_limit_wait(status, &headers(pairs), now).map(|d| d.as_secs());
        let spent = [("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "1000600")];
        assert_eq!(end(StatusCode::FORBIDDEN, &spent), Some(600));
        assert_eq!(end(StatusCode::TOO_MANY_REQUESTS, &[("retry-after", "120")]), Some(120));
        assert_eq!(end(StatusCode::TOO_MANY_REQUESTS, &[]), Some(60));
        // A reset already past (a clock off), or far off, stays between a minute and an hour.
        assert_eq!(end(StatusCode::FORBIDDEN, &[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "999000")]), Some(60));
        assert_eq!(end(StatusCode::FORBIDDEN, &[("retry-after", "90000")]), Some(3600));
        // Another 403, or requests left: not by the headers (the body may still say so).
        assert_eq!(end(StatusCode::FORBIDDEN, &[]), None);
        assert_eq!(end(StatusCode::FORBIDDEN, &[("x-ratelimit-remaining", "12")]), None);
        assert_eq!(end(StatusCode::NOT_FOUND, &spent), None);
    }

    #[test]
    fn a_download_is_checked_against_the_assets_hash() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(asset_sha256(&json!({ "digest": format!("sha256:{}", abc.to_uppercase()) })).as_deref(), Some(abc));
        // Releases from before GitHub hashed assets, and another kind of hash.
        assert_eq!(asset_sha256(&json!({ "digest": null })), None);
        assert_eq!(asset_sha256(&json!({ "digest": "sha512:00" })), None);
        let file = std::env::temp_dir().join(format!("ytm-update-sum-{}", std::process::id()));
        std::fs::write(&file, "abc").unwrap();
        assert_eq!(file_sha256(&file).unwrap(), abc);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_flatpak_is_known_by_its_info_file() {
        let dir = std::env::temp_dir().join(format!("ytm-flatpak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let info = dir.join(".flatpak-info");
        assert!(!in_flatpak(&info, false));
        assert!(in_flatpak(&info, true));
        std::fs::write(&info, "[Application]
name=io.github.grapedjuice.ytm-rs
").unwrap();
        assert!(in_flatpak(&info, false));
        // A folder by that name isn't the file.
        std::fs::remove_file(&info).unwrap();
        std::fs::create_dir(&info).unwrap();
        assert!(!in_flatpak(&info, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The .deb's file name, which copies before 0.4.1 look for too (the version in it,
    /// `~nightly`, is linux/deb.sh's).
    #[test]
    fn deb_versions() {
        assert_eq!(deb_version("0.4.1"), "0.4.1");
        assert_eq!(deb_version("0.4.1-nightly.20261126"), "0.4.1+nightly.20261126");
        assert_eq!(deb_version("0.4.1-nightly.20261126.2"), "0.4.1+nightly.20261126.2");
    }

    /// The names linux/arch.sh gives its package, which the Arch copy looks for, as do
    /// copies before 0.4.1 (the pkgver in it, `0.4.1nightly.*`, is arch.sh's).
    #[test]
    fn pacman_packages() {
        assert_eq!(pacman_package("ytm-rs", "0.4.1", "x86_64"), "ytm-rs-0.4.1-1-x86_64.pkg.tar.zst");
        assert_eq!(pacman_package("ytm-rs", "0.4.1-nightly.20261126", "x86_64"), "ytm-rs-0.4.1.nightly.20261126-1-x86_64.pkg.tar.zst");
        assert_eq!(pacman_package("ytm-rs", "0.4.1-nightly.20261126.2", "x86_64"), "ytm-rs-0.4.1.nightly.20261126.2-1-x86_64.pkg.tar.zst");
    }

    /// The names linux/rpm.sh gives the .rpm, which the rpm copy looks for (the version
    /// in it, `0.4.1~nightly.*`, is rpm.sh's).
    #[test]
    fn rpm_packages() {
        assert_eq!(rpm_package("ytm-rs", "0.4.1", "x86_64"), "ytm-rs-0.4.1-1.x86_64.rpm");
        assert_eq!(rpm_package("ytm-rs", "0.4.1-nightly.20261126", "x86_64"), "ytm-rs-0.4.1.nightly.20261126-1.x86_64.rpm");
        assert_eq!(rpm_package("ytm-rs", "0.4.1-nightly.20261126.2", "x86_64"), "ytm-rs-0.4.1.nightly.20261126.2-1.x86_64.rpm");
    }

    /// Every file a release has, as copies from before the app was renamed look for it, for
    /// a release and a nightly: those must never change.
    const OLD_NAMES: [(Kind, &str, &str, &str, &str); 14] = [
        (Kind::Installed, "windows", "x86_64", "ytm-rs-setup-0.4.1.exe", "ytm-rs-setup-0.4.1-nightly.20261126.exe"),
        (Kind::Installed, "windows", "aarch64", "ytm-rs-setup-0.4.1-arm64.exe", "ytm-rs-setup-0.4.1-nightly.20261126-arm64.exe"),
        (Kind::Portable, "windows", "x86_64", "ytm-rs-portable-0.4.1.zip", "ytm-rs-portable-0.4.1-nightly.20261126.zip"),
        (Kind::Portable, "windows", "aarch64", "ytm-rs-portable-0.4.1-arm64.zip", "ytm-rs-portable-0.4.1-nightly.20261126-arm64.zip"),
        (Kind::Installed, "macos", "aarch64", "ytm-rs-setup-0.4.1-macos-aarch64.dmg", "ytm-rs-setup-0.4.1-nightly.20261126-macos-aarch64.dmg"),
        (Kind::Installed, "macos", "x86_64", "ytm-rs-setup-0.4.1-macos-x86_64.dmg", "ytm-rs-setup-0.4.1-nightly.20261126-macos-x86_64.dmg"),
        (Kind::Portable, "macos", "aarch64", "ytm-rs-portable-0.4.1-macos-aarch64.zip", "ytm-rs-portable-0.4.1-nightly.20261126-macos-aarch64.zip"),
        (Kind::Portable, "macos", "x86_64", "ytm-rs-portable-0.4.1-macos-x86_64.zip", "ytm-rs-portable-0.4.1-nightly.20261126-macos-x86_64.zip"),
        (Kind::Installed, "linux", "x86_64", "ytm-rs-0.4.1-linux-x86_64.tar.gz", "ytm-rs-0.4.1-nightly.20261126-linux-x86_64.tar.gz"),
        (Kind::Portable, "linux", "x86_64", "ytm-rs-portable-0.4.1-linux-x86_64.tar.gz", "ytm-rs-portable-0.4.1-nightly.20261126-linux-x86_64.tar.gz"),
        (Kind::AppImage, "linux", "x86_64", "ytm-rs-0.4.1-linux-x86_64.AppImage", "ytm-rs-0.4.1-nightly.20261126-linux-x86_64.AppImage"),
        (Kind::Deb, "linux", "x86_64", "ytm-rs_0.4.1_amd64.deb", "ytm-rs_0.4.1+nightly.20261126_amd64.deb"),
        (Kind::Pacman, "linux", "x86_64", "ytm-rs-0.4.1-1-x86_64.pkg.tar.zst", "ytm-rs-0.4.1.nightly.20261126-1-x86_64.pkg.tar.zst"),
        (Kind::Rpm, "linux", "x86_64", "ytm-rs-0.4.1-1.x86_64.rpm", "ytm-rs-0.4.1.nightly.20261126-1.x86_64.rpm"),
    ];

    #[test]
    fn the_old_file_names_stay() {
        for (kind, os, arch, stable, nightly) in OLD_NAMES {
            assert_eq!(asset_name("ytm-rs", kind, "0.4.1", os, arch), stable);
            assert_eq!(asset_name("ytm-rs", kind, "0.4.1-nightly.20261126", os, arch), nightly);
        }
    }

    #[test]
    fn appimage_asset_name_uses_aarch64() {
        assert_eq!(asset_name("aeri", Kind::AppImage, "0.5.1", "linux", "aarch64"), "aeri-0.5.1-linux-aarch64.AppImage");
        assert_eq!(
            asset_name("aeri", Kind::AppImage, "0.5.1-nightly.20261226", "linux", "aarch64"),
            "aeri-0.5.1-nightly.20261226-linux-aarch64.AppImage"
        );
    }

    /// The app's own name first, and the old one where a release has no other.
    #[test]
    fn a_release_is_read_by_either_name() {
        let release = |names: &[&str]| json!({ "assets": names.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>() });
        let old: Vec<&str> = OLD_NAMES.iter().flat_map(|n| [n.3, n.4]).collect();
        let new: Vec<String> = old.iter().map(|n| n.replacen("ytm-rs", "aeri", 1)).collect();
        let new: Vec<&str> = new.iter().map(String::as_str).collect();
        let (before, both) = (release(&old), release(&[old.clone(), new.clone()].concat()));
        assert_eq!(ASSET_APPS, ["aeri", "ytm-rs"]);
        for (kind, os, arch, stable, nightly) in OLD_NAMES {
            for (version, name) in [("0.4.1", stable), ("0.4.1-nightly.20261126", nightly)] {
                let found = |r: &serde_json::Value| find_asset(r, kind, version, os, arch).map(|a| a["name"].as_str().unwrap().to_owned());
                assert_eq!(found(&before).as_deref(), Some(name));
                assert_eq!(found(&both), Some(name.replacen("ytm-rs", "aeri", 1)));
                assert_eq!(found(&release(&new)), Some(name.replacen("ytm-rs", "aeri", 1)));
                // Never another kind's, nor another version's.
                let others: Vec<&str> = old.iter().copied().filter(|n| *n != name).collect();
                assert_eq!(found(&release(&others)), None);
            }
        }
        assert!(find_asset(&json!({}), Kind::Deb, "0.4.1", "linux", "x86_64").is_none());
    }

    #[test]
    fn version_order() {
        assert!(newer("v0.2.8", "0.2.7"));
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(newer("1.0", "0.99.99"));
        assert!(!newer("v0.2.7", "0.2.7"));
        assert!(!newer("v0.2.6", "0.2.7"));
        assert!(!newer("", "0.2.7"));
    }

    #[test]
    fn nightly_order() {
        // Before the version it leads up to, after the one before.
        assert!(newer("v0.4.1-nightly.20261126", "0.4.0"));
        assert!(!newer("v0.4.0", "0.4.1-nightly.20261126"));
        assert!(newer("v0.4.1", "0.4.1-nightly.20261126"));
        assert!(!newer("v0.4.1-nightly.20261126", "0.4.1"));
        assert!(newer("v0.4.1", "0.4.1-nightly.20261126.3"));
        // By build, then a second build the same day.
        assert!(newer("v0.4.1-nightly.20261127", "0.4.1-nightly.20261126"));
        assert!(newer("v0.4.1-nightly.20261126.2", "0.4.1-nightly.20261126"));
        assert!(newer("v0.4.1-nightly.20261126.10", "0.4.1-nightly.20261126.9"));
        assert!(newer("v0.4.1-nightly.20261127", "0.4.1-nightly.20261126.2"));
        assert!(!newer("v0.4.1-nightly.20261126", "0.4.1-nightly.20261126"));
        assert!(!newer("v0.4.1-nightly.20261126", "0.4.1-nightly.20261126.2"));
        // A higher version's nightly is newer, whatever the dates.
        assert!(newer("v0.5.0-nightly.20261101", "0.4.1-nightly.20261130"));
        assert!(newer("v0.5.0-nightly.20261101", "0.4.1"));
        assert!(!newer("v0.4.1", "0.5.0-nightly.20261101"));
        // The old naming (after 0.4.0) counts as before 0.4.0 now, and before any newly named one.
        assert!(newer("v0.4.1-nightly.20261126", "0.4.0-nightly.20261126"));
        assert!(newer("v0.4.0", "0.4.0-nightly.20261126"));
    }

    /// 2.0.x counts as 0.3.4.x: 2.0.2 and 2.0.3 go on to 0.4.x and its nightlies, and
    /// nothing goes back to them.
    #[test]
    fn two_point_oh() {
        for v in ["2.0.2", "2.0.3", "2.0.2-nightly.20261124"] {
            for later in ["v0.4.0", "v0.4.1-nightly.20261126", "v0.4.1", "v0.5.0-nightly.20261201"] {
                assert!(newer(later, v), "{later} over {v}");
                assert!(!newer(&format!("v{v}"), later.trim_start_matches('v')), "{v} over {later}");
            }
        }
        assert!(newer("v2.0.3", "2.0.2"));
        assert!(newer("v2.0.2", "0.3.4"));
        assert!(wanted("v0.4.1-nightly.20261126", "2.0.2", true));
        assert!(wanted("v0.4.0", "2.0.3", false));
        assert!(!wanted("v2.0.3", "0.4.1-nightly.20261126", true));
    }

    fn release(tag: &str, prerelease: bool) -> serde_json::Value {
        json!({ "tag_name": tag, "prerelease": prerelease, "draft": false })
    }

    /// What the feed would list, newest first: `extra`, then the releases up to now, with
    /// nightlies of the old naming, a test build and a draft.
    fn feed(extra: &[serde_json::Value]) -> serde_json::Value {
        let mut list = extra.to_vec();
        list.extend([
            release("test-wayland-tray-1", true),
            json!({ "tag_name": "v9.9.9", "prerelease": false, "draft": true }),
            release("v0.4.0-nightly.20261126", true),
            release("v0.4.0-nightly.20261125", true),
            release("v0.4.0", false),
            release("v2.0.3", false),
            release("v2.0.2-nightly.20261124", true),
            release("v2.0.2", false),
            release("v0.3.4-nightly.20261122", true),
            release("v0.3.4", false),
        ]);
        serde_json::Value::Array(list)
    }

    /// The release a copy on `current` would install from `feed`, if any.
    fn update(feed: &serde_json::Value, current: &str, nightly: bool) -> Option<String> {
        let tag = pick_release(feed.clone(), nightly)?["tag_name"].as_str()?.to_owned();
        wanted(&tag, current, nightly).then_some(tag)
    }

    #[test]
    fn channels() {
        let none = feed(&[]);
        // Stable never offers a nightly, a test build or a draft, nor goes back to 2.0.x.
        assert_eq!(pick_release(none.clone(), false).unwrap()["tag_name"], "v0.4.0");
        assert_eq!(update(&none, "0.4.0", false), None);
        // Until the first newly named nightly, the nightly channel has nothing over 0.4.0.
        assert_eq!(update(&none, "0.4.0", true), None);

        let one = feed(&[release("v0.4.1-nightly.20261127", true)]);
        assert_eq!(update(&one, "0.4.0", false), None);
        assert_eq!(update(&one, "0.4.0", true).as_deref(), Some("v0.4.1-nightly.20261127"));
        // From the old naming.
        assert_eq!(update(&one, "0.4.0-nightly.20261126", true).as_deref(), Some("v0.4.1-nightly.20261127"));
        assert_eq!(update(&one, "0.4.1-nightly.20261127", true), None);

        // A later day, and a second build the same day.
        let two = feed(&[release("v0.4.1-nightly.20261128", true), release("v0.4.1-nightly.20261127", true)]);
        assert_eq!(update(&two, "0.4.1-nightly.20261127", true).as_deref(), Some("v0.4.1-nightly.20261128"));
        let same_day = feed(&[release("v0.4.1-nightly.20261127.2", true), release("v0.4.1-nightly.20261127", true)]);
        assert_eq!(update(&same_day, "0.4.1-nightly.20261127", true).as_deref(), Some("v0.4.1-nightly.20261127.2"));
        assert_eq!(update(&same_day, "0.4.1-nightly.20261127.2", true), None);

        // 0.4.1 is released: nightly users get it, over its own nightlies still listed.
        let released = feed(&[release("v0.4.1", false), release("v0.4.1-nightly.20261128", true), release("v0.4.1-nightly.20261127", true)]);
        assert_eq!(pick_release(released.clone(), true).unwrap()["tag_name"], "v0.4.1");
        assert_eq!(update(&released, "0.4.1-nightly.20261128", true).as_deref(), Some("v0.4.1"));
        assert_eq!(update(&released, "0.4.1", true), None);
        assert_eq!(update(&released, "0.4.0", false).as_deref(), Some("v0.4.1"));
        // And then the next patch's nightlies.
        let next = feed(&[release("v0.4.2-nightly.20261130", true), release("v0.4.1", false), release("v0.4.1-nightly.20261128", true)]);
        assert_eq!(update(&next, "0.4.1", true).as_deref(), Some("v0.4.2-nightly.20261130"));
        assert_eq!(update(&next, "0.4.1-nightly.20261128", true).as_deref(), Some("v0.4.2-nightly.20261130"));
        assert_eq!(update(&next, "0.4.1", false), None);

        // Bumped by hand to 0.5.0: its nightlies go after 0.4.1's.
        let minor = feed(&[release("v0.5.0-nightly.20261201", true), release("v0.4.1-nightly.20261130", true)]);
        assert_eq!(update(&minor, "0.4.1-nightly.20261130", true).as_deref(), Some("v0.5.0-nightly.20261201"));
        let minor_out = feed(&[release("v0.5.0", false), release("v0.5.0-nightly.20261201", true)]);
        assert_eq!(update(&minor_out, "0.5.0-nightly.20261201", true).as_deref(), Some("v0.5.0"));
        assert_eq!(update(&minor_out, "0.4.1-nightly.20261130", true).as_deref(), Some("v0.5.0"));

        // Never back from a newly named nightly to 0.4.0 or an old-named one.
        assert_eq!(update(&none, "0.4.1-nightly.20261127", true), None);
        assert!(!wanted("v0.4.0-nightly.20261126", "0.4.1-nightly.20261127", true));
        assert!(!wanted("v0.4.0", "0.4.1-nightly.20261127", true));
    }

    /// Back on stable from a nightly: the latest stable release, though older, once.
    #[test]
    fn nightly_back_to_stable() {
        let f = feed(&[release("v0.4.1-nightly.20261127", true)]);
        assert_eq!(update(&f, "0.4.1-nightly.20261127", false).as_deref(), Some("v0.4.0"));
        // Then stays there: no loop between them.
        assert_eq!(update(&f, "0.4.0", false), None);
        // An old-named nightly too.
        assert_eq!(update(&f, "0.4.0-nightly.20261126", false).as_deref(), Some("v0.4.0"));
        // Once its version is out, that's the one.
        let released = feed(&[release("v0.4.1", false), release("v0.4.1-nightly.20261127", true)]);
        assert_eq!(update(&released, "0.4.1-nightly.20261127", false).as_deref(), Some("v0.4.1"));
        assert_eq!(update(&released, "0.4.1", false), None);
    }

    #[test]
    fn launch_channel_after_manual_nightly_install() {
        // Fresh installs follow the build's own channel.
        assert!(!launch_nightly(None, None, "0.4.1", false));
        assert!(launch_nightly(None, None, "0.4.2-nightly.20261209", false));

        // Replacing a stable package with a nightly: the old copy saved "stable", so stay on nightly.
        assert!(launch_nightly(Some("stable"), Some("0.4.1"), "0.4.2-nightly.20261209", false));

        // Explicitly switching from nightly back to stable in Settings stays stable across relaunch.
        assert!(!launch_nightly(Some("stable"), Some("0.4.2-nightly.20261209"), "0.4.2-nightly.20261209", false));

        // Explicitly switching from stable to nightly in Settings stays nightly across relaunch.
        assert!(launch_nightly(Some("nightly"), Some("0.4.1"), "0.4.1", false));

        // A nightly user updated to a stable release stays on nightly for the next nightly.
        assert!(launch_nightly(Some("nightly"), Some("0.4.1-nightly.20261128"), "0.4.1", false));

        // Flatpak always follows the installed build.
        assert!(!launch_nightly(Some("nightly"), Some("0.4.1"), "0.4.1", true));
        assert!(launch_nightly(Some("stable"), Some("0.4.2-nightly.20261209"), "0.4.2-nightly.20261209", true));
    }

    /// The updater as copies up to now have it (the order before nightlies were named
    /// after the next version): what they install from the feed now.
    mod before {
        use super::super::{NIGHTLY, is_nightly};
        use super::{feed, release};
        use std::cmp::Ordering;

        fn newer(a: &str, b: &str) -> bool {
            let nums = |s: &str| s.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
            let base = |s: &str| match nums(s).as_slice() {
                [2, 0, rest @ ..] => [0, 3, 4].iter().chain(rest).copied().collect(),
                n => n.to_vec(),
            };
            let parse = |v: &str| {
                let v = v.trim_start_matches('v');
                match v.split_once(NIGHTLY) {
                    Some((b, build)) => (base(b), Some(nums(build))),
                    None => (base(v), None),
                }
            };
            let cmp = |a: &[u64], b: &[u64]| {
                (0..a.len().max(b.len())).map(|i| a.get(i).copied().unwrap_or(0).cmp(&b.get(i).copied().unwrap_or(0))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
            };
            let (a, b) = (parse(a), parse(b));
            match cmp(&a.0, &b.0) {
                Ordering::Equal => match (a.1, b.1) {
                    (Some(x), Some(y)) => cmp(&x, &y).is_gt(),
                    (Some(_), None) => true,
                    _ => false,
                },
                o => o.is_gt(),
            }
        }

        fn pick_release(feed: serde_json::Value, nightly: bool) -> Option<serde_json::Value> {
            let serde_json::Value::Array(list) = feed else { return Some(feed) };
            let tag = |r: &serde_json::Value| r["tag_name"].as_str().unwrap_or_default().to_owned();
            list.into_iter()
                .filter(|r| !r["draft"].as_bool().unwrap_or(false))
                .filter(|r| if r["prerelease"].as_bool().unwrap_or(false) { nightly && is_nightly(&tag(r)) } else { true })
                .reduce(|best, r| if newer(&tag(&r), &tag(&best)) { r } else { best })
        }

        fn wanted(tag: &str, current: &str, nightly: bool) -> bool {
            newer(tag, current) || (!nightly && is_nightly(current) && !is_nightly(tag) && !tag.is_empty() && tag.trim_start_matches('v') != current)
        }

        fn update(feed: &serde_json::Value, current: &str, nightly: bool) -> Option<String> {
            let tag = pick_release(feed.clone(), nightly)?["tag_name"].as_str()?.to_owned();
            wanted(&tag, current, nightly).then_some(tag)
        }

        #[test]
        fn copies_from_before_go_on_to_the_new_names() {
            let one = feed(&[release("v0.4.1-nightly.20261127", true)]);
            // On an old-named nightly, or on 0.4.0 with the nightly channel picked.
            assert_eq!(update(&one, "0.4.0-nightly.20261126", true).as_deref(), Some("v0.4.1-nightly.20261127"));
            assert_eq!(update(&one, "0.4.0-nightly.20261125", true).as_deref(), Some("v0.4.1-nightly.20261127"));
            assert_eq!(update(&one, "0.4.0", true).as_deref(), Some("v0.4.1-nightly.20261127"));
            // Stable: still nothing but 0.4.0, and an old-named nightly switched to stable gets it.
            assert_eq!(update(&one, "0.4.0", false), None);
            assert_eq!(update(&one, "0.4.0-nightly.20261126", false).as_deref(), Some("v0.4.0"));
            // From 2.0.2 and 2.0.3, as before.
            assert_eq!(update(&one, "2.0.2", true).as_deref(), Some("v0.4.1-nightly.20261127"));
            assert_eq!(update(&one, "2.0.3", false).as_deref(), Some("v0.4.0"));
            // One left behind until after 0.4.1 is out picks one of its nightlies over it (the
            // old order has nightlies after their version): a step on the way, as that
            // nightly has the new order and goes on to 0.4.1.
            let released = feed(&[release("v0.4.1", false), release("v0.4.1-nightly.20261128", true)]);
            assert_eq!(update(&released, "0.4.0-nightly.20261126", true).as_deref(), Some("v0.4.1-nightly.20261128"));
            assert_eq!(super::update(&released, "0.4.1-nightly.20261128", true).as_deref(), Some("v0.4.1"));
            // Once those are gone from the feed, straight on to the next ones.
            let later = feed(&[release("v0.4.2-nightly.20261210", true), release("v0.4.1", false)]);
            assert_eq!(update(&later, "0.4.0-nightly.20261126", true).as_deref(), Some("v0.4.2-nightly.20261210"));
        }
    }
}
