// Embed the app icon into the Windows executable (Explorer, taskbar, shortcuts).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    theme_presets();
    locales();
    lastfm_key();
    lyrics_key();
    // Recognize song's Core Audio tap is macOS 14.2 on: weakly, so the app still starts on
    // older macOS, which it checks before tapping.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            // Export `RTSSHooksCompatibility` from the executable so RTSS can read it.
            println!("cargo:rustc-link-arg=/EXPORT:RTSSHooksCompatibility,DATA");
        }
        winresource::WindowsResource::new()
            .set_icon("assets/icon/icon.ico")
            // Windows shows these as the program's name. Unset, they're the package's.
            .set("ProductName", "Aeri")
            .set("FileDescription", "Aeri")
            .set_manifest(MANIFEST)
            .compile()
            .expect("failed to embed Windows icon");
    }
}

// The segment heap returns freed memory to the OS far more readily than the default
// NT heap, which keeps the resident footprint down after bursts (images, JSON).
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>
    </windowsSettings>
  </application>
</assembly>
"#;

// The Last.fm API key and secret, from YTM_LASTFM_API_KEY and YTM_LASTFM_API_SECRET
// (GitHub secrets in release builds), masked; src/lastfm.rs unmasks them. A build
// without them gets `None`, and Last.fm is off.
fn lastfm_key() {
    println!("cargo:rerun-if-env-changed=YTM_LASTFM_API_KEY");
    println!("cargo:rerun-if-env-changed=YTM_LASTFM_API_SECRET");
    let var = |name| std::env::var(name).map(|v| v.trim().to_owned()).unwrap_or_default();
    let (key, secret) = (var("YTM_LASTFM_API_KEY"), var("YTM_LASTFM_API_SECRET"));
    let out = if key.is_empty() || secret.is_empty() { "None".to_owned() } else { masked(&format!("{key}\n{secret}")) };
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("lastfm_key.rs"), out).unwrap();
}

// The access key for the hosted lyrics proxy, from LYRICS_PROXY_KEY (a GitHub secret in
// release builds), masked; src/lyrics.rs unmasks it. A build without one gets `None`, and
// doesn't ask that proxy.
fn lyrics_key() {
    println!("cargo:rerun-if-env-changed=LYRICS_PROXY_KEY");
    let key = std::env::var_os("LYRICS_PROXY_KEY").unwrap_or_default().to_string_lossy().trim().to_owned();
    // The form the proxy takes: it wouldn't know a release by any other key. The value
    // stays out of the message, which ends up in the build's log.
    let valid = (32..=128).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    assert!(key.is_empty() || valid, "LYRICS_PROXY_KEY isn't a key: it takes 32 to 128 letters, digits, - and _");
    let out = if key.is_empty() { "None".to_owned() } else { masked(&key) };
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("lyrics_key.rs"), out).unwrap();
}

// `text` XORed with random bytes made for this build, and those bytes, as the source of a
// `Some((masked, pad))`: so it isn't a plain string in the binary.
fn masked(text: &str) -> String {
    use std::hash::{BuildHasher, RandomState};
    // RandomState is seeded from the OS, so each build has its own pad.
    let seed = RandomState::new();
    let pad: Vec<u8> = (0..text.len()).map(|i| seed.hash_one(i) as u8).collect();
    let masked: Vec<u8> = text.bytes().zip(&pad).map(|(a, b)| a ^ b).collect();
    format!("Some((&{masked:?}, &{pad:?}))")
}

// Embed every built-in theme (assets/themes/presets/<id>.json) as a table of id and text.
fn theme_presets() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/themes/presets");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    entries.sort();
    let mut out = String::from("&[\n");
    for p in entries {
        println!("cargo:rerun-if-changed={}", p.display());
        let id = p.file_stem().unwrap().to_string_lossy();
        out += &format!("    ({id:?}, include_str!({:?})),\n", p.display().to_string());
    }
    out += "]\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("theme_presets.rs"), out).unwrap();
}

// Embed every language's files (locales/<lang>/*.ftl) as a table of language, percent
// translated and texts. src/i18n.rs reads only the ones a run shows, so the percent, which
// takes them all, is worked out here. .github/scripts/translations.cjs counts the same way.
fn locales() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut langs: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    langs.sort();
    let english = message_ids(&dir.join("en-US"));
    let mut out = String::from("&[\n");
    for lang in langs {
        println!("cargo:rerun-if-changed={}", lang.display());
        let mut files: Vec<_> = std::fs::read_dir(&lang).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ftl")).collect();
        files.sort();
        // Rounded down, so 100 is only ever a complete language.
        let percent = message_ids(&lang).intersection(&english).count() * 100 / english.len();
        out += &format!("    ({:?}, {percent}, &[\n", lang.file_name().unwrap().to_string_lossy());
        for p in files {
            println!("cargo:rerun-if-changed={}", p.display());
            out += &format!("        include_str!({:?}),\n", p.display().to_string());
        }
        out += "    ]),\n";
    }
    out += "]\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("locales.rs"), out).unwrap();
}

// The ids a language's files define: a message starts a line with its id, and its other
// lines are indented.
fn message_ids(lang: &std::path::Path) -> std::collections::HashSet<String> {
    let mut ids = std::collections::HashSet::new();
    for p in std::fs::read_dir(lang).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ftl")) {
        for line in std::fs::read_to_string(&p).unwrap().lines() {
            if let Some((id, _)) = line.split_once('=') {
                let id = id.trim_end_matches(' ');
                if id.starts_with(|c: char| c.is_ascii_alphabetic()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    ids.insert(id.to_owned());
                }
            }
        }
    }
    ids
}
