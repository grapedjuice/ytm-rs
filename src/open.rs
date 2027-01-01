//! Linux: open a link or a file with the desktop's opener, in the session the user is
//! really in. With Close to tray or "Keep on top on Wayland" the whole process is switched
//! to X11 (`settle_window_system`), and a child would inherit that: a Flatpak browser
//! started that way finds no display and can't start. The children get the environment
//! the app itself was started with.
// The spawn is Linux's (and the BSDs'); the rest is plain and tested everywhere.
#![cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]

use std::ffi::{OsStr, OsString};
use std::process::Command;

/// Where `settle_window_system` keeps the display it took the process off.
pub const WAYLAND_DISPLAY: &str = "YTM_WAYLAND_DISPLAY";
/// The values of `XDG_SESSION_TYPE` and `GDK_BACKEND` from before the switch (absent when they were unset).
pub const ORIG_XDG_SESSION_TYPE: &str = "YTM_ORIG_XDG_SESSION_TYPE";
pub const ORIG_GDK_BACKEND: &str = "YTM_ORIG_GDK_BACKEND";

/// What the session was before the process was switched to X11.
#[derive(Debug, PartialEq)]
pub struct Original {
    pub wayland_display: OsString,
    pub xdg_session_type: Option<OsString>,
    pub gdk_backend: Option<OsString>,
}

impl Original {
    /// `None` when the process was not switched.
    pub fn from_env(get: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        Some(Self {
            wayland_display: get(WAYLAND_DISPLAY)?,
            xdg_session_type: get(ORIG_XDG_SESSION_TYPE),
            gdk_backend: get(ORIG_GDK_BACKEND),
        })
    }
}

/// Give `cmd` the original session's environment (`None`: not switched, nothing changes).
/// WAYLAND_SOCKET is an fd that can't be handed on again, so it is left alone.
pub fn restore_session(cmd: &mut Command, original: Option<&Original>) {
    let Some(o) = original else { return };
    cmd.env("WAYLAND_DISPLAY", &o.wayland_display);
    for (key, value) in [("XDG_SESSION_TYPE", &o.xdg_session_type), ("GDK_BACKEND", &o.gdk_backend)] {
        match value {
            Some(v) => cmd.env(key, v),
            None => cmd.env_remove(key),
        };
    }
    // Ours, not the child's business.
    for key in [WAYLAND_DISPLAY, ORIG_XDG_SESSION_TYPE, ORIG_GDK_BACKEND] {
        cmd.env_remove(key);
    }
}

/// The opener's command for `target` (a link or a path), as the user's session would run it.
fn command(target: &OsStr, original: Option<&Original>) -> Command {
    let mut cmd = Command::new("xdg-open");
    cmd.arg(target);
    restore_session(&mut cmd, original);
    cmd
}

/// Whether nothing outside the app may be opened: in tests, which click through whole menus
/// and would open real folders, programs and file dialogs on the PC they run on. Asked by
/// everything that opens one.
pub fn blocked() -> bool {
    cfg!(test)
}

/// For tests: a junction at `link` to the folder `to`, made without a console window showing.
#[cfg(all(test, windows))]
pub fn junction(link: &std::path::Path, to: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(to).creation_flags(CREATE_NO_WINDOW).output().unwrap();
    assert!(made.status.success(), "{made:?}");
}

/// Open a link or a path with the desktop's opener.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn url(target: impl AsRef<OsStr>) -> std::io::Result<()> {
    use std::process::Stdio;
    if blocked() {
        return Ok(());
    }
    let original = Original::from_env(|k| std::env::var_os(k));
    let mut child = command(target.as_ref(), original.as_ref()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // So it doesn't stay a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Linux: links egui was asked to open (`ctx.open_url`, hyperlinks) are opened here, with
/// the original session's environment, instead of by eframe with ours. Held for the length
/// of a frame's `ui`: when it ends, whatever was asked for in it is taken from the output.
pub struct DrainLinks(pub egui::Context);

impl Drop for DrainLinks {
    fn drop(&mut self) {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let mut links = Vec::new();
            self.0.output_mut(|o| {
                o.commands.retain(|c| match c {
                    egui::OutputCommand::OpenUrl(u) => {
                        links.push(u.url.clone());
                        false
                    }
                    _ => true,
                })
            });
            for link in links {
                if let Err(e) = url(&link) {
                    log::warn!("couldn't open {link}: {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(cmd: &Command) -> Vec<(String, Option<String>)> {
        let mut v: Vec<_> = cmd
            .get_envs()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned())))
            .collect();
        v.sort();
        v
    }

    fn pair(k: &str, v: Option<&str>) -> (String, Option<String>) {
        (k.to_owned(), v.map(str::to_owned))
    }

    #[test]
    fn the_original_session_is_read_from_the_stash() {
        let stash = |k: &str| match k {
            WAYLAND_DISPLAY => Some("wayland-0".into()),
            ORIG_XDG_SESSION_TYPE => Some("wayland".into()),
            _ => None,
        };
        let o = Original::from_env(stash).unwrap();
        assert_eq!(o.wayland_display, "wayland-0");
        assert_eq!(o.xdg_session_type.as_deref(), Some(OsStr::new("wayland")));
        assert_eq!(o.gdk_backend, None);
        assert_eq!(Original::from_env(|_| None), None);
    }

    #[test]
    fn a_child_of_the_x11_switch_gets_the_original_session_back() {
        let o = Original { wayland_display: "wayland-0".into(), xdg_session_type: Some("wayland".into()), gdk_backend: None };
        let cmd = command(OsStr::new("https://example.com"), Some(&o));
        assert_eq!(cmd.get_program(), "xdg-open");
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["https://example.com"]);
        assert_eq!(
            env_of(&cmd),
            [
                pair("GDK_BACKEND", None),
                pair("WAYLAND_DISPLAY", Some("wayland-0")),
                pair("XDG_SESSION_TYPE", Some("wayland")),
                pair(ORIG_GDK_BACKEND, None),
                pair(ORIG_XDG_SESSION_TYPE, None),
                pair(WAYLAND_DISPLAY, None),
            ]
        );
    }

    #[test]
    fn a_set_original_gdk_backend_is_restored() {
        let o = Original { wayland_display: "wayland-1".into(), xdg_session_type: None, gdk_backend: Some("wayland,x11".into()) };
        let env = env_of(&command(OsStr::new("/tmp/a b"), Some(&o)));
        assert!(env.contains(&pair("GDK_BACKEND", Some("wayland,x11"))));
        assert!(env.contains(&pair("XDG_SESSION_TYPE", None)));
        assert!(env.contains(&pair("WAYLAND_DISPLAY", Some("wayland-1"))));
    }

    #[test]
    fn a_process_that_was_not_switched_changes_nothing() {
        assert!(env_of(&command(OsStr::new("https://example.com"), None)).is_empty());
    }
}
