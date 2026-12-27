//! Secrets (the Google and Spotify sign-ins) in the OS credential store: Windows
//! Credential Manager, encrypted to the signed-in Windows user, on macOS the login
//! Keychain, or on Linux the Secret Service (GNOME Keyring, KWallet).
//!
//! A credential holds at most 2,560 bytes and a Google cookie is close to that, so a
//! secret is split over numbered entries: `name`, `name #2`, `name #3`, …
//! Linux without a Secret Service running, a Keychain or a Credential Manager that
//! refuses, and other systems keep the secret in a file only this user can read, in
//! the data folder.

use std::path::Path;

const SERVICE: &str = "ytm-rs";

/// The credential names for `name`, scoped to the data folder when it isn't the
/// default one (`YTM_DATA_DIR` dev profiles, tests), so those never share or touch
/// the real sign-ins.
fn key(name: &str, data_dir: &Path) -> String {
    let default = directories::ProjectDirs::from("", "", "ytm-rs").map(|d| d.data_dir().to_path_buf());
    if default.as_deref() == Some(data_dir) {
        name.to_owned()
    } else {
        format!("{name} ({})", data_dir.display())
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod store {
    /// Credential Manager's limit on one secret. Secrets written in parts are read back
    /// by this size everywhere, so those saved in parts by earlier versions still load.
    const CHUNK: usize = 2560;
    /// How much of a secret one entry holds when written. The Keychain and the Secret
    /// Service have no such limit, and on macOS every entry asks for access on its own
    /// (after each update, since the app is signed ad hoc), so there the whole secret
    /// goes in one entry: one prompt instead of one per part.
    #[cfg(windows)]
    const WRITE_CHUNK: usize = CHUNK;
    #[cfg(not(windows))]
    const WRITE_CHUNK: usize = usize::MAX;
    /// One store operation at a time: writes and deletes from several threads at once
    /// can be lost (stale parts were left behind in testing).
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[cfg(test)]
    pub fn tests_entry(key: &str, part: usize) -> keyring::Entry {
        entry(key, part).unwrap()
    }

    fn entry(key: &str, part: usize) -> keyring::Result<keyring::Entry> {
        let user = if part == 0 { key.to_owned() } else { format!("{key} #{}", part + 1) };
        keyring::Entry::new(super::SERVICE, &user)
    }

    pub fn get(key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for part in 0.. {
            match entry(key, part)?.get_secret() {
                Ok(bytes) => {
                    let full = bytes.len() == CHUNK;
                    out.extend(bytes);
                    if !full {
                        break;
                    }
                }
                Err(keyring::Error::NoEntry) if part == 0 => return Ok(None),
                Err(keyring::Error::NoEntry) => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Some(out))
    }

    pub fn set(key: &str, secret: &[u8]) -> anyhow::Result<()> {
        let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // A secret of an exact multiple of CHUNK ends with an empty part, so reading knows
        // where it stops. Written whole (WRITE_CHUNK), one of exactly CHUNK bytes makes the
        // reader look for a second part, which isn't there: `delete_from` below removes
        // any an earlier version left.
        let mut parts: Vec<&[u8]> = secret.chunks(WRITE_CHUNK).collect();
        if (WRITE_CHUNK == CHUNK && secret.len().is_multiple_of(CHUNK)) || secret.is_empty() {
            parts.push(&[]);
        }
        for (i, part) in parts.iter().enumerate() {
            entry(key, i)?.set_secret(part)?;
        }
        delete_from(key, parts.len())
    }

    pub fn delete(key: &str) -> anyhow::Result<()> {
        let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        delete_from(key, 0)
    }

    /// Delete parts `first..` (left over from a longer secret).
    fn delete_from(key: &str, first: usize) -> anyhow::Result<()> {
        for part in first.. {
            match entry(key, part)?.delete_credential() {
                Ok(()) => {}
                Err(keyring::Error::NoEntry) => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
}

mod file {
    use std::path::{Path, PathBuf};

    /// What the file holds. Its mode keeps other users out where files have one; on
    /// Windows they don't, so there it's encrypted to the signed-in Windows user, as the
    /// Credential Manager's entries are: another account or another PC can't read it.
    #[cfg(not(windows))]
    fn seal(secret: &[u8]) -> anyhow::Result<Vec<u8>> {
        Ok(secret.to_vec())
    }

    #[cfg(not(windows))]
    fn unseal(sealed: Vec<u8>) -> anyhow::Result<Vec<u8>> {
        Ok(sealed)
    }

    #[cfg(windows)]
    fn seal(secret: &[u8]) -> anyhow::Result<Vec<u8>> {
        protect(secret, true)
    }

    #[cfg(windows)]
    fn unseal(sealed: Vec<u8>) -> anyhow::Result<Vec<u8>> {
        protect(&sealed, false)
    }

    /// Encrypt (or decrypt) with the Windows user's own key. Never asks anything.
    #[cfg(windows)]
    fn protect(data: &[u8], encrypt: bool) -> anyhow::Result<Vec<u8>> {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};
        let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(data.len())?, pbData: data.as_ptr().cast_mut() };
        let mut output = CRYPT_INTEGER_BLOB::default();
        // SAFETY: `input` points at `data` for the length of the call and is only read.
        // `output` is Windows' own allocation, copied out and freed once here.
        unsafe {
            if encrypt {
                CryptProtectData(&input, windows::core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)?;
            } else {
                CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)?;
            }
            if output.pbData.is_null() {
                return Ok(Vec::new());
            }
            let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(output.pbData.cast())));
            Ok(bytes)
        }
    }

    /// No store here: the secret is a file named after its key, in the data folder.
    fn path(key: &str, dir: &Path) -> PathBuf {
        let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        dir.join(format!("{safe}.secret"))
    }

    pub fn get(key: &str, dir: &Path) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(path(key, dir)) {
            Ok(b) => Ok(Some(unseal(b)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn set(key: &str, dir: &Path, secret: &[u8]) -> anyhow::Result<()> {
        use std::io::Write;
        let sealed = seal(secret)?;
        // Beside it and renamed over it: the sign-in is saved again with every cookie
        // Google sends, and a crash in the middle of writing it in place left an empty
        // or half file, which loads as signed out.
        let path = path(key, dir);
        let tmp = path.with_extension("secret.tmp");
        let _one = one_at_a_time();
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let saved = options
            .open(&tmp)
            .and_then(|mut f| {
                f.write_all(&sealed)?;
                f.sync_all()
            })
            .and_then(|()| std::fs::rename(&tmp, &path));
        if saved.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(saved?)
    }

    pub fn delete(key: &str, dir: &Path) -> anyhow::Result<()> {
        let _one = one_at_a_time();
        // And one a crash left half saved beside it. Both go, whichever fails.
        let gone = |p: PathBuf| match std::fs::remove_file(p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
        let file = gone(path(key, dir));
        let half = gone(path(key, dir).with_extension("secret.tmp"));
        Ok(file.and(half)?)
    }

    /// One save or delete at a time: two saves would write the same file beside it,
    /// and a delete could take it from under a save.
    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The store: Windows Credential Manager, the Keychain on macOS or the Secret Service
/// on Linux when it takes the secret, otherwise the file in `dir`.
mod either {
    use std::path::Path;

    /// Tests leave the desktop's keyring alone unless asked (`YTM_TEST_KEYRING=1`): a
    /// locked one doesn't refuse, it waits on its unlock prompt, and the test run with it.
    /// The Credential Manager never asks anything, so on Windows they use it.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub fn use_store() -> bool {
        !cfg!(test) || cfg!(windows) || std::env::var_os("YTM_TEST_KEYRING").is_some()
    }

    /// Secrets the Keychain refused since the app started. Each try at one asks for the
    /// login password again, and the Google sign-in is saved every few minutes, so after a
    /// refusal it's left alone until the next start and the file is used.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub struct Refused(std::sync::Mutex<std::collections::BTreeSet<String>>);

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    impl Refused {
        pub const fn new() -> Self {
            Self(std::sync::Mutex::new(std::collections::BTreeSet::new()))
        }

        pub fn has(&self, key: &str) -> bool {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).contains(key)
        }

        /// Only on macOS: the other stores don't ask per secret, and may be back at the next try.
        pub fn note(&self, key: &str) {
            if cfg!(target_os = "macos") {
                self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(key.to_owned());
            }
        }
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    static REFUSED: Refused = Refused::new();

    /// Whether the store may hold a secret it failed to hand over. On Linux it's often not
    /// there at all, and what was saved is in the file.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn may_hold(e: &anyhow::Error) -> bool {
        !cfg!(target_os = "linux") || locked(e)
    }

    /// Whether it's the Secret Service that's locked. One with no default keyring gives the
    /// same error around another: it has looked in all the others by then, and found nothing.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub fn locked(e: &anyhow::Error) -> bool {
        matches!(e.downcast_ref(), Some(keyring::Error::NoStorageAccess(e)) if format!("{e:?}") != "NoResult")
    }

    /// An error: there may be one, but it can't be read.
    pub fn get(key: &str, dir: &Path) -> anyhow::Result<Option<Vec<u8>>> {
        // The file first: `set` removes it whenever the store takes a save, so one that's
        // there holds a save the store refused, newer than what the store kept (Google's
        // rotated cookies, while the keyring had a hiccup). The next save that reaches the
        // store moves it back there; doing that here could race a save and undo it.
        let in_file = super::file::get(key, dir);
        if let Ok(Some(s)) = in_file {
            return Ok(Some(s));
        }
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        if use_store() {
            anyhow::ensure!(!REFUSED.has(key), "the Keychain refused it before");
            match super::store::get(key) {
                Ok(Some(s)) => return Ok(Some(s)),
                Ok(None) => {}
                Err(e) => {
                    REFUSED.note(key);
                    if may_hold(&e) {
                        return Err(e);
                    }
                    log::debug!("credential store unavailable: {e:#}");
                }
            }
        }
        in_file
    }

    pub fn set(key: &str, dir: &Path, secret: &[u8]) -> anyhow::Result<()> {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        if use_store() && !REFUSED.has(key) {
            match super::store::set(key, secret) {
                // Saved in the keyring: drop any copy an earlier run left in a file.
                Ok(()) => return super::file::delete(key, dir),
                Err(e) => {
                    REFUSED.note(key);
                    log::info!("no credential store, keeping {key:?} in a file: {e:#}");
                }
            }
        }
        super::file::set(key, dir, secret)
    }

    pub fn delete(key: &str, dir: &Path) -> anyhow::Result<()> {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        if use_store()
            && let Err(e) = super::store::delete(key)
        {
            log::debug!("credential store unavailable: {e:#}");
        }
        super::file::delete(key, dir)
    }
}

use either as backend;

/// The secret saved under `name`, if any. An error: there may be one, but it can't be read.
pub fn read(name: &str, data_dir: &Path) -> anyhow::Result<Option<Vec<u8>>> {
    backend::get(&key(name, data_dir), data_dir)
}

/// The secret saved under `name`, if any that can be read.
pub fn get(name: &str, data_dir: &Path) -> Option<Vec<u8>> {
    read(name, data_dir).unwrap_or_else(|e| {
        log::warn!("couldn't read {name} from the credential store: {e:#}");
        None
    })
}

pub fn set(name: &str, data_dir: &Path, secret: &[u8]) -> anyhow::Result<()> {
    backend::set(&key(name, data_dir), data_dir, secret)
}

pub fn delete(name: &str, data_dir: &Path) {
    if let Err(e) = backend::delete(&key(name, data_dir), data_dir) {
        log::warn!("couldn't delete {name} from the credential store: {e:#}");
    }
}

#[cfg(all(test, any(windows, target_os = "linux", target_os = "macos")))]
mod answers {
    /// Named as the Secret Service's own are, which are made in a crate of the keyring's.
    #[derive(Debug)]
    enum Answer {
        Locked,
        NoResult,
        Prompt,
    }

    impl std::fmt::Display for Answer {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("no secret")
        }
    }

    impl std::error::Error for Answer {}

    #[test]
    fn no_default_keyring_isnt_a_locked_one() {
        let locked = |e: keyring::Error| super::either::locked(&e.into());
        assert!(locked(keyring::Error::NoStorageAccess(Box::new(Answer::Locked))));
        assert!(locked(keyring::Error::NoStorageAccess(Box::new(Answer::Prompt))));
        assert!(!locked(keyring::Error::NoStorageAccess(Box::new(Answer::NoResult))));
        assert!(!locked(keyring::Error::PlatformFailure(Box::new(Answer::Locked))));
        assert!(!locked(keyring::Error::NoEntry));
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn round_trip_across_chunks() {
        let key = &format!("ytm-rs vault test {}", std::process::id());
        for len in [0, 10, 2560, 2561, 6000, 100] {
            let secret: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            super::store::set(key, &secret).unwrap();
            assert_eq!(super::store::get(key).unwrap().unwrap(), secret, "{len} bytes");
        }
        super::store::delete(key).unwrap();
        assert!(super::store::get(key).unwrap().is_none());
    }

    /// A secret the Credential Manager refused is kept in a file, which nobody can read
    /// as it lies there, and comes back whole.
    #[test]
    fn a_file_secret_is_encrypted() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-vault-file-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for len in [0, 10, 2560, 6000] {
            let secret: Vec<u8> = (0..len).map(|i| b"SAPISID=abc; "[i % 13]).collect();
            super::file::set("test", &dir, &secret).unwrap();
            let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
            assert_eq!(files.len(), 1, "only the secret's file is left");
            let stored = std::fs::read(&files[0]).unwrap();
            assert!(!stored.windows(7).any(|w| w == b"SAPISID"), "{len} bytes saved in plain text");
            assert_eq!(super::file::get("test", &dir).unwrap().unwrap(), secret, "{len} bytes");
        }
        // One that isn't this user's (copied from another PC, or damaged) doesn't load.
        let file = std::fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        std::fs::write(&file, b"not encrypted to this user").unwrap();
        assert!(super::file::get("test", &dir).is_err());
        super::file::delete("test", &dir).unwrap();
        assert!(super::file::get("test", &dir).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A save the Credential Manager refused went to a file, and the store kept the one
    /// before. The file's is the one that loads, and once the store takes a save again
    /// the file goes.
    #[test]
    fn a_save_the_store_refused_wins_over_its_older_copy() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-vault-refused-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = &super::key("test", &dir);
        super::store::set(key, b"old session").unwrap();
        super::file::set(key, &dir, b"rotated session").unwrap();
        assert_eq!(super::get("test", &dir).unwrap(), b"rotated session", "the store's older copy loaded");
        super::set("test", &dir, b"next session").unwrap();
        assert_eq!(super::store::get(key).unwrap().unwrap(), b"next session");
        assert!(super::file::get(key, &dir).unwrap().is_none(), "the file stayed after the store took a save");
        super::delete("test", &dir);
        assert!(super::get("test", &dir).is_none());
        assert!(super::store::get(key).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, windows))]
mod stress {
    #[test]
    #[ignore]
    fn parallel_stress() {
        let pid = std::process::id();
        let handles: Vec<_> = (0..4)
            .map(|t| {
                std::thread::spawn(move || {
                    for round in 0..15 {
                        let key = format!("ytm-rs stress {pid} {t}");
                        super::store::set(&key, &vec![7u8; 6000]).unwrap();
                        super::store::set(&key, &[7u8; 100]).unwrap();
                        assert_eq!(super::store::get(&key).unwrap().unwrap().len(), 100, "round {round}");
                        super::store::delete(&key).unwrap();
                        for part in 0..3 {
                            assert!(matches!(super::store::tests_entry(&key, part).get_secret(), Err(keyring::Error::NoEntry)), "thread {t} round {round} part {part} left");
                        }
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod unix_tests {
    #[test]
    fn round_trip_in_keyring_or_file() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-vault-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for len in [0, 10, 2560, 2561, 6000, 100] {
            let secret: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            super::set("test", &dir, &secret).unwrap();
            assert_eq!(super::get("test", &dir).unwrap(), secret, "{len} bytes");
        }
        let in_keyring = super::either::use_store() && super::store::get(&super::key("test", &dir)).ok().flatten().is_some();
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).collect();
        // Exactly one copy: in the keyring, or in an owner-only file.
        if in_keyring {
            assert!(files.is_empty(), "keyring secret also left in a file");
        } else {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].metadata().unwrap().permissions().mode() & 0o777, 0o600);
        }
        eprintln!("stored in {}", if in_keyring { "the credential store" } else { "a file" });
        super::delete("test", &dir);
        assert!(super::get("test", &dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A secret the Keychain refused isn't tried there again, so it asks once and not at
    /// every save. Others still are, and so is every secret on Linux.
    #[test]
    fn a_refused_secret_is_left_alone_on_macos() {
        let refused = super::either::Refused::new();
        assert!(!refused.has("google session"));
        refused.note("google session");
        assert_eq!(refused.has("google session"), cfg!(target_os = "macos"));
        assert!(!refused.has("spotify sp_dc"));
    }

    /// Saving over a secret in a file replaces the file whole: what's there stays as it
    /// was until the new one is complete, so a crash mid-save can't leave half of it.
    #[test]
    fn a_file_secret_is_replaced_whole() {
        use std::io::Read;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ytm-rs-vault-file-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        super::file::set("test", &dir, b"old session").unwrap();
        let file = std::fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        // Open as a load would be when the save comes in.
        let mut before = std::fs::File::open(&file).unwrap();
        super::file::set("test", &dir, b"new session, longer").unwrap();
        let mut seen = String::new();
        before.read_to_string(&mut seen).unwrap();
        assert_eq!(seen, "old session", "the file was rewritten in place");
        assert_eq!(super::file::get("test", &dir).unwrap().unwrap(), b"new session, longer");
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files, std::slice::from_ref(&file), "only the secret's file is left");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A save the keyring refused went to a file, and the keyring kept the one before.
    /// The file's is the one that loads, and once the keyring takes a save again the file
    /// goes. In the desktop's keyring, so only when asked: `YTM_TEST_KEYRING=1 cargo test vault`
    #[test]
    fn a_save_the_keyring_refused_wins_over_its_older_copy() {
        if !super::either::use_store() {
            eprintln!("YTM_TEST_KEYRING not set: skipped");
            return;
        }
        let dir = std::env::temp_dir().join(format!("ytm-rs-vault-refused-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = &super::key("test", &dir);
        if super::store::set(key, b"old session").is_err() {
            eprintln!("no credential store here, skipped");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        super::file::set(key, &dir, b"rotated session").unwrap();
        assert_eq!(super::get("test", &dir).unwrap(), b"rotated session", "the keyring's older copy loaded");
        super::set("test", &dir, b"next session").unwrap();
        assert_eq!(super::store::get(key).unwrap().unwrap(), b"next session");
        assert!(super::file::get(key, &dir).unwrap().is_none(), "the file stayed after the keyring took a save");
        assert_eq!(super::get("test", &dir).unwrap(), b"next session");
        super::delete("test", &dir);
        assert!(super::get("test", &dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A secret an earlier version saved in parts still loads, and the next save puts it
    /// in one entry and removes the old parts. In the desktop's keyring, so only when asked:
    /// `YTM_TEST_KEYRING=1 cargo test vault`
    #[test]
    fn parts_from_earlier_versions() {
        if !super::either::use_store() {
            eprintln!("YTM_TEST_KEYRING not set: skipped");
            return;
        }
        let key = &format!("ytm-rs vault parts test {}", std::process::id());
        let old: Vec<u8> = (0..2660).map(|i| (i % 251) as u8).collect();
        let (first, second) = old.split_at(2560);
        let part = |i| super::store::tests_entry(key, i);
        if part(0).set_secret(first).is_err() {
            eprintln!("no credential store here, skipped");
            return;
        }
        part(1).set_secret(second).unwrap();
        assert_eq!(super::store::get(key).unwrap().unwrap(), old);
        let new = vec![7u8; 3000];
        super::store::set(key, &new).unwrap();
        assert_eq!(super::store::get(key).unwrap().unwrap(), new);
        assert!(matches!(part(1).get_secret(), Err(keyring::Error::NoEntry)), "old second part left");
        super::store::delete(key).unwrap();
        assert!(super::store::get(key).unwrap().is_none());
    }
}
