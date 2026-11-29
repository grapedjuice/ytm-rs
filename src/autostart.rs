//! Settings › General › Open when you sign in (#504): the system starts the app with
//! [`FLAG`] when the user signs in, and the app opens in a window, minimized or in the
//! tray, as the setting says. The system only knows to start it; how it opens is read
//! from the settings at launch, so changing that needs no new entry.
//!
//! Windows: a value under `HKCU\…\CurrentVersion\Run`. Linux: an entry in
//! `~/.config/autostart`, the desktops' shared place for it. macOS: a launch agent in
//! `~/Library/LaunchAgents`. In a Flatpak the app can't write either, so the setting
//! isn't offered there.

use std::path::{Path, PathBuf};

/// What the system starts the app with, so it knows the user didn't.
pub const FLAG: &str = "--autostart";

/// How the app opens when the system starts it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    #[default]
    Off,
    Window,
    Minimized,
    Tray,
}

impl Start {
    pub const ALL: [Self; 4] = [Self::Off, Self::Window, Self::Minimized, Self::Tray];

    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Window => "window",
            Self::Minimized => "minimized",
            Self::Tray => "tray",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL.into_iter().find(|s| s.key() == key).unwrap_or_default()
    }
}

/// Whether the system started this launch (see [`FLAG`]).
pub fn launched() -> bool {
    std::env::args_os().skip(1).any(|a| a == FLAG)
}

/// Whether the app can put itself in the system's list here.
pub fn supported() -> bool {
    !crate::update::flatpak()
}

/// Have the system start this copy when the user signs in, or no longer. Copies share
/// the one entry, so the last one that set it is the one that starts.
pub fn set(on: bool) -> anyhow::Result<()> {
    let exe = exe()?;
    log::info!("open when signing in: {}", if on { "on" } else { "off" });
    imp::set(on, &exe)
}

/// The file to start: the AppImage rather than the binary mounted from it for this run,
/// and Nix's wrapper rather than the binary it sets up GTK for.
fn exe() -> anyhow::Result<PathBuf> {
    let exe = if crate::update::appimage() {
        std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|f| f.is_absolute())
            .ok_or_else(|| anyhow::anyhow!("can't tell where the AppImage is"))?
    } else {
        let exe = std::env::current_exe()?;
        match exe.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix('.')?.strip_suffix("-wrapped")) {
            Some(name) if exe.with_file_name(name).is_file() => exe.with_file_name(name),
            _ => exe,
        }
    };
    // Neither an Exec line nor a plist string can hold one.
    if exe.to_string_lossy().contains(['\n', '\r']) {
        anyhow::bail!("its path has a line break in it");
    }
    Ok(exe)
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    use windows::core::{HSTRING, PCWSTR};

    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "ytm-rs";

    pub fn set(on: bool, exe: &Path) -> anyhow::Result<()> {
        let (key, name) = (HSTRING::from(KEY), HSTRING::from(NAME));
        if !on {
            let res = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name) };
            // Already gone is what was asked for.
            if res.is_err() && res != ERROR_FILE_NOT_FOUND {
                res.ok()?;
            }
            return Ok(());
        }
        let data: Vec<u16> = super::command_line(exe).encode_wide().chain(Some(0)).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, PCWSTR(name.as_ptr()), REG_SZ.0, Some(data.as_ptr().cast()), (data.len() * 2) as u32) }.ok()?;
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::{Path, PathBuf};

    pub fn set(on: bool, exe: &Path) -> anyhow::Result<()> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or_else(|| anyhow::anyhow!("no home folder"))?;
        super::write_or_remove(&config.join("autostart").join("ytm-rs.desktop"), on.then(|| super::desktop_entry(exe)))
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::{Path, PathBuf};

    pub fn set(on: bool, exe: &Path) -> anyhow::Result<()> {
        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| anyhow::anyhow!("no home folder"))?;
        let file = home.join("Library/LaunchAgents/io.github.grapedjuice.ytm-rs.plist");
        let args = match crate::update::bundle_of(exe) {
            // Unmoved out of quarantine, it runs from a random copy that's gone next time.
            Some(app) if on && app.to_string_lossy().contains("/AppTranslocation/") => {
                anyhow::bail!("move the app to Applications first")
            }
            // Through Launch Services, as the app and in the background, like Login Items.
            Some(app) => vec!["/usr/bin/open".into(), "-g".into(), "-a".into(), app.display().to_string(), "--args".into(), super::FLAG.into()],
            None => vec![exe.display().to_string(), super::FLAG.into()],
        };
        super::write_or_remove(&file, on.then(|| super::launch_agent(&args)))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    pub fn set(_: bool, _: &std::path::Path) -> anyhow::Result<()> {
        anyhow::bail!("not supported here")
    }
}

/// Windows' command line: the path quoted, as it may have spaces.
#[cfg_attr(not(windows), allow(dead_code))]
fn command_line(exe: &Path) -> std::ffi::OsString {
    let mut line = std::ffi::OsString::from("\"");
    line.push(exe);
    line.push(format!("\" {FLAG}"));
    line
}

/// A file with this content, or none. Written beside it and moved into place, so the
/// desktop never reads half of one.
#[cfg_attr(windows, allow(dead_code))]
fn write_or_remove(file: &Path, content: Option<String>) -> anyhow::Result<()> {
    match content {
        Some(content) if std::fs::read_to_string(file).is_ok_and(|c| c == content) => {}
        Some(content) => {
            std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
            let part = file.with_extension("part");
            std::fs::write(&part, content)?;
            std::fs::rename(&part, file)?;
        }
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        },
    }
    Ok(())
}

/// The autostart entry. `Exec` quotes the path, with the characters the desktop entry
/// spec says to escape inside quotes escaped, and then every backslash doubled again, as
/// the file's own escaping is read first.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn desktop_entry(exe: &Path) -> String {
    let mut quoted = String::new();
    for c in exe.display().to_string().chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        // `%` starts a field code anywhere in Exec.
        if c == '%' {
            quoted.push('%');
        }
        quoted.push(c);
    }
    let quoted = quoted.replace('\\', "\\\\");
    format!("[Desktop Entry]\nType=Application\nName=YT Music\nIcon=ytm-rs\nExec=\"{quoted}\" {FLAG}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n")
}

/// The launch agent: run at sign-in, once.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent(args: &[String]) -> String {
    let args: String = args
        .iter()
        .map(|a| format!("\t\t<string>{}</string>\n", a.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>Label</key>\n\t<string>io.github.grapedjuice.ytm-rs</string>\n\
         \t<key>ProgramArguments</key>\n\t<array>\n{args}\t</array>\n\
         \t<key>RunAtLoad</key>\n\t<true/>\n\
         </dict>\n</plist>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        for s in Start::ALL {
            assert_eq!(Start::from_key(s.key()), s);
        }
        assert_eq!(Start::from_key(""), Start::Off);
        assert_eq!(Start::from_key("later"), Start::Off);
    }

    #[test]
    fn the_desktop_entry_quotes_the_path() {
        let entry = desktop_entry(Path::new("/home/a b/Apps/YT $Music\\100%.AppImage"));
        assert!(entry.contains(r#"Exec="/home/a b/Apps/YT \\$Music\\\\100%%.AppImage" --autostart"#), "{entry}");
        assert!(entry.starts_with("[Desktop Entry]\n"));
    }

    #[test]
    fn the_command_line_quotes_the_path() {
        assert_eq!(command_line(Path::new(r"C:\Program Files\ytm-rs\ytm-rs.exe")), r#""C:\Program Files\ytm-rs\ytm-rs.exe" --autostart"#);
    }

    #[test]
    fn the_launch_agent_escapes_the_path() {
        let plist = launch_agent(&["/usr/bin/open".into(), "-g".into(), "-a".into(), "/Applications/R&B <3.app".into(), "--args".into(), FLAG.into()]);
        let args = "\t<array>\n\t\t<string>/usr/bin/open</string>\n\t\t<string>-g</string>\n\t\t<string>-a</string>\n\t\t<string>/Applications/R&amp;B &lt;3.app</string>\n\t\t<string>--args</string>\n\t\t<string>--autostart</string>\n\t</array>\n";
        assert!(plist.contains(args), "{plist}");
    }

    #[test]
    fn an_entry_is_written_and_removed() {
        let dir = std::env::temp_dir().join(format!("ytm-autostart-{}", std::process::id()));
        let file = dir.join("autostart/ytm-rs.desktop");
        write_or_remove(&file, Some("x".into())).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
        write_or_remove(&file, None).unwrap();
        assert!(!file.exists());
        // Off twice is fine.
        write_or_remove(&file, None).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
