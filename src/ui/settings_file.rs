//! Settings › Advanced › Export settings and Import settings: the listener's preferences
//! in a file of their own, e.g. to take to another computer. Only the preferences listed
//! here go in or come back: never the sign-in, account, cookies, tokens or anything
//! else from the vault, and not what belongs to this computer (the window's place, the
//! audio device, the downloads folder, opening at sign-in).

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::App;

/// What a settings file says it is: the app's old name, which older versions look for too.
const APP: &str = "ytm-rs settings";
/// What one may say as well.
const APP_NOW: &str = "Aeri settings";
const VERSION: u32 = 1;
/// No file of preferences comes close; a bigger one isn't read.
pub const MAX_BYTES: u64 = 1 << 20;

/// The preferences a settings file holds, by their key in the app's saved settings.
pub const KEYS: &[&str] = &[
    // Playback
    "autoplay", "autoplay_related", "double_click_to_play", "queue_up_next", "keep_queued_on_play", "hide_disconnected_outputs", "smart_shuffle", "smart_shuffle_enabled", "smart_shuffle_every", "shuffle_mode", "shuffle_unplayed_albums", "normalize", "log_volume", "volume_step", "pause_fade", "skip_silence",
    "pick_up_queue", "resume_on_open", "keep_screen_on", "high_quality", "backup_stream", "music_premium", "play_songs", "show_video", "video_quality",
    "video_fill", "ambient_light", "animated_covers", "sponsorblock", "gapless", "crossfade", "crossfade_secs", "crossfade_style",
    "crossfade_skips", "eq", "eq_gains", "eq_no_clip", "crossfeed", "mono", "balance", "tempo", "podcast_speed", "keep_pitch", "reverb_room", "sing_on", "sing_level", "sing_model",
    // Content
    "hide_search_videos", "personal_search", "home_videos", "home_video_widescreen", "hide_explicit", "playlist_suggestions", "podcasts", "comments", "restricted_mode", "content_language", "content_country",
    "hidden_home_sections", "hidden_tracks", "hidden_song_titles", "hidden_artists", "start_page", "youtube_links",
    // Likes and dislikes
    "ratings_player_button", "ratings_list_icons", "ratings_dim_disliked", "ratings_skip_disliked", "ratings_confirm_unlike",
    "ratings_unlike_notices", "ratings_dislike_notices", "ratings_unlike_hold_ms",
    // Downloads
    "download_liked", "keep_downloaded_playlists", "kept_cleanup", "download_folder_per_list", "download_folder_per_artist", "download_lyrics", "download_format", "download_opus_only", "download_opus_as_ogg", "sources_downloads",
    // Storage
    "audio_cache", "audio_cache_gb", "listening_history",
    // Look
    "language", "appearance", "custom_accent", "theme", "font", "accent_controls", "anim_bg", "bg_speed", "bg_brightness",
    "anim_speed", "flat_bg", "flat_color", "glass_on", "classic_titlebar", "reactive_bg", "visualizer", "dim_bright",
    "high_refresh", "smooth_scroll", "always_show_scrollbars", "compact_collection_actions", "rubber_band", "seek_knob_always", "waveform_seek_bar", "quality_badge", "centered_search_bar", "artist_column", "playlist_track_numbers", "hide_covers", "time_left", "sidebar_collapsed", "np_art", "np_queue_beside", "np_playlist", "np_look", "np_rest", "queue_playlists", "lyrics_hide_bar", "lyrics_hide_title",
    // Lyrics
    "show_roman", "roman_only", "show_trans", "quick_lyric_scroll", "lyrics_full_rate", "lyric_providers", "lyric_lang", "lyric_fallback_lang", "lyric_skip_languages", "lyric_skip_romanization", "lyric_offset",
    "lyric_trim_word", "lyric_trim_line", "lyric_scale", "lyric_weight", "lyric_deco_scale", "lyric_look", "lyric_font",
    // Window, mini player, tray
    "close_to_tray", "tray_click_plays", "window_on_top", "song_notifications", "media_controls", "auto_mini_on_focus_loss", "mini_pinned",
    "mini_all_spaces", "mini_over_fullscreen", "mini_lyrics", "mini_translation", "mini_next_line", "mini_lyrics_autohide", "mini_scroll_action", "mini_cover_bg", "mini_pill_extended", "mini_pill_snap", "mini_cover_blur",
    "mini_cover_opacity", "mini_pill_opacity", "mini_scale",
    // Updates and Discord
    "auto_update", "update_channel", "discord_enabled", "discord",
];

/// The preferences saved as a number. The rest are saved as 1 or 0, apart from
/// `TEXT` and the few that `fits` names.
const NUMBERS: &[&str] = &[
    "smart_shuffle_every", "volume_step", "video_quality", "crossfade_secs", "balance", "bg_speed", "bg_brightness", "lyric_offset", "lyric_trim_word",
    "lyric_trim_line", "lyric_scale", "lyric_deco_scale", "mini_cover_blur", "mini_cover_opacity", "mini_pill_opacity", "mini_scale",
    "ratings_unlike_hold_ms", "audio_cache_gb", "sing_level", "podcast_speed",
];
/// The preferences saved as a word or a short line of text.
const TEXT: &[&str] = &[
    "shuffle_mode", "normalize", "crossfade_style", "crossfeed", "reverb_room", "content_language", "content_country", "start_page", "download_lyrics",
    "download_format", "language", "appearance", "custom_accent", "theme", "font", "lyric_providers", "lyric_lang", "lyric_fallback_lang", "lyric_skip_languages", "lyric_skip_romanization", "lyric_weight",
    "lyric_look", "lyric_font", "np_look", "mini_scroll_action", "update_channel", "sing_model",
];
/// No text preference comes close to this long.
const MAX_TEXT: usize = 1000;

/// Whether `v` is the kind of value the app saves for `k`.
pub(super) fn fits(k: &str, v: &str) -> bool {
    let number = |v: &str| v.parse::<f64>().is_ok_and(f64::is_finite);
    match k {
        "eq_gains" => v.split(',').all(number),
        "hidden_home_sections" | "hidden_tracks" | "hidden_song_titles" | "hidden_artists" | "discord" => serde_json::from_str::<serde_json::Value>(v).is_ok(),
        "flat_color" => crate::preset::hex(v).is_some(),
        "anim_speed" => v == "off" || number(v),
        _ if NUMBERS.contains(&k) => number(v),
        _ if TEXT.contains(&k) => v.len() <= MAX_TEXT && !v.chars().any(char::is_control),
        _ => v == "1" || v == "0",
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct File {
    app: String,
    version: u32,
    settings: BTreeMap<String, String>,
}

/// The preferences `get` has, as a settings file's text.
pub fn export(get: impl Fn(&str) -> Option<String>) -> String {
    let settings = KEYS.iter().filter_map(|k| Some(((*k).to_owned(), get(k)?))).collect();
    serde_json::to_string_pretty(&File { app: APP.to_owned(), version: VERSION, settings }).unwrap_or_default()
}

/// Why a file couldn't be imported.
#[derive(Debug, PartialEq)]
pub enum Bad {
    /// Not a settings file of this app's: another file, or one damaged.
    NotSettings,
    /// From a newer version of the app.
    Newer,
    /// A settings file with none of the preferences in it.
    Empty,
    /// The file couldn't be read, or is far too big for one.
    Unreadable,
    /// A preference with a value the app wouldn't have saved, by its key.
    Value(String),
}

impl Bad {
    fn say(&self) -> String {
        match self {
            Bad::NotSettings => crate::tr!("status-settings-not-a-settings-file").to_owned(),
            Bad::Newer => crate::tr!("status-settings-from-newer-app").to_owned(),
            Bad::Empty => crate::tr!("status-settings-file-empty").to_owned(),
            Bad::Unreadable => crate::tr!("status-settings-file-unreadable").to_owned(),
            Bad::Value(key) => crate::tr!("status-settings-bad-value", setting = key.as_str()),
        }
    }
}

/// What a picker's thread hands over.
pub enum Picked {
    /// Where to export to.
    Export(PathBuf),
    /// A file's preferences, read and checked.
    Import(Result<BTreeMap<String, String>, Bad>),
}

/// A file's preferences, read and checked: no more than a byte past `MAX_BYTES` is read.
pub fn read(path: &std::path::Path) -> Result<BTreeMap<String, String>, Bad> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).and_then(|f| f.take(MAX_BYTES + 1).read_to_string(&mut text)).map_err(|_| Bad::Unreadable)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(Bad::Unreadable);
    }
    parse(&text)
}

impl App {
    /// Settings › Advanced › Export: where to, picked on its own thread.
    pub(super) fn pick_settings_export(&self, ctx: &egui::Context) {
        let (slot, ctx) = (self.settings_file.clone(), ctx.clone());
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().set_title(crate::tr!("settings-export-settings-title")).set_file_name("Aeri settings.json").add_filter("JSON", &["json"]);
            if let Some(path) = super::picking(|| dialog.save_file()) {
                *slot.lock().unwrap() = Some(Picked::Export(path));
                ctx.request_repaint();
            }
        });
    }

    /// Settings › Advanced › Import: the file picked and read on its own thread.
    pub(super) fn pick_settings_import(&self, ctx: &egui::Context) {
        let (slot, ctx) = (self.settings_file.clone(), ctx.clone());
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().set_title(crate::tr!("settings-import-settings-title")).add_filter("JSON", &["json"]);
            if let Some(path) = super::picking(|| dialog.pick_file()) {
                *slot.lock().unwrap() = Some(Picked::Import(read(&path)));
                ctx.request_repaint();
            }
        });
    }

    /// Export to, or import from, the file a picker handed over. An import that's
    /// fine is saved and the app starts again with it; anything wrong with the file
    /// changes nothing and says why.
    pub(super) fn settings_file_picked(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let Some(picked) = self.settings_file.lock().unwrap().take() else { return };
        let Some(storage) = frame.storage_mut() else { return };
        match picked {
            Picked::Export(path) => {
                // What's on screen now, not what was last saved.
                eframe::App::save(self, storage);
                let text = export(|k| storage.get_string(k));
                match std::fs::write(&path, text) {
                    Ok(()) => self.toast(crate::tr!("status-settings-exported")),
                    Err(e) => {
                        log::warn!("settings: couldn't export: {e}");
                        self.toast(crate::tr!("status-settings-export-failed", error = e.to_string()));
                    }
                }
            }
            Picked::Import(Err(bad)) => self.toast(bad.say()),
            Picked::Import(Ok(mut settings)) => {
                from_elsewhere(&mut settings);
                for (k, v) in &settings {
                    storage.set_string(k, v.clone());
                }
                storage.flush();
                // Saving again as the app closes mustn't put the old ones back.
                self.imported = Some(settings);
                self.toast(crate::tr!("status-settings-imported"));
                self.restart(ctx);
            }
        }
    }
}

/// Mark imported settings as none the paired phones know of, if there's something in them that's
/// kept the same with those: what's missing was deleted by nobody, and mustn't go from a phone.
fn from_elsewhere(settings: &mut BTreeMap<String, String>) {
    let kept_the_same = ["hidden_tracks", "hidden_song_titles", "hidden_artists", "eq", "eq_gains", "eq_no_clip", "normalize"];
    if kept_the_same.iter().any(|k| settings.contains_key(*k)) {
        settings.insert(crate::aerilink::STAMP.to_owned(), crate::aerilink::IMPORTED.to_string());
    }
}

/// The preferences a settings file's text holds. Anything else in it, such as a key
/// that isn't a preference, is left out; a preference with a value the app wouldn't
/// have saved fails the whole file.
pub fn parse(text: &str) -> Result<BTreeMap<String, String>, Bad> {
    let file: File = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Bad::NotSettings)?;
    if ![APP, APP_NOW].contains(&file.app.as_str()) {
        return Err(Bad::NotSettings);
    }
    if file.version > VERSION {
        return Err(Bad::Newer);
    }
    let legacy_swipe = file.settings.get("mini_swipe_to_corner").cloned();
    let mut settings: BTreeMap<String, String> = file.settings.into_iter().filter(|(k, _)| KEYS.contains(&k.as_str())).collect();
    if !settings.contains_key("mini_scroll_action")
        && let Some(v) = legacy_swipe
    {
        match v.as_str() {
            "1" => {
                settings.insert("mini_scroll_action".to_owned(), "swipe".to_owned());
            }
            "0" => {
                settings.insert("mini_scroll_action".to_owned(), "volume".to_owned());
            }
            _ => return Err(Bad::Value("mini_swipe_to_corner".to_owned())),
        }
    }
    if let Some((k, _)) = settings.iter().find(|(k, v)| !fits(k, v)) {
        return Err(Bad::Value(k.clone()));
    }
    match settings.is_empty() {
        true => Err(Bad::Empty),
        false => Ok(settings),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_holds_preferences_and_never_the_account_or_this_computers() {
        let saved: BTreeMap<&str, &str> = BTreeMap::from([
            ("theme", "midnight"),
            ("lyric_skip_languages", "de,ro"),
            ("lyric_skip_romanization", "bn"),
            ("eq_gains", "1,2,3"),
            ("lyric_pins", "{\"song\":\"pinned\"}"),
            ("lyric_song_offsets", "{\"song\":0.5}"),
            ("mini_x11", "1"),
            ("account_cache", "{\"name\":\"Me\"}"),
            ("recent_searches", "[\"quiet song\"]"),
            ("session", "secret"),
            ("window", "(maximized:true)"),
            ("download_dir", "D:\\Music"),
            ("download_default", "Aeri"),
            ("download_move_asked", "1"),
            ("output_device", "speakers"),
            ("autostart", "tray"),
            ("jam_name", "Me"),
            ("remote_enabled", "1"),
            ("remote_playlists_enabled", "1"),
            ("link_enabled", "1"),
            ("pinned_a", "wasapi:desk-card"),
            ("pinned_a_name", "Desk Speakers"),
            ("pinned_b", "wasapi:usb-headset"),
            ("pinned_b_name", "USB Headset"),
        ]);
        let text = export(|k| saved.get(k).map(|v| (*v).to_owned()));
        for kept_out in ["account_cache", "recent_searches", "quiet song", "session", "window", "download_dir", "download_default", "download_move_asked", "output_device", "autostart", "jam_name", "remote_enabled", "remote_playlists_enabled", "link_enabled", "secret", "Me", "lyric_pins", "pinned", "lyric_song_offsets", "mini_x11", "desk-card", "Desk Speakers", "usb-headset", "USB Headset"] {
            assert!(!text.contains(kept_out), "{kept_out} is in the file");
        }
        let back = parse(&text).unwrap();
        assert_eq!(back, BTreeMap::from([("eq_gains".to_owned(), "1,2,3".to_owned()), ("theme".to_owned(), "midnight".to_owned()), ("lyric_skip_languages".to_owned(), "de,ro".to_owned()), ("lyric_skip_romanization".to_owned(), "bn".to_owned())]));
    }

    #[test]
    fn no_key_outside_the_preferences_is_ever_imported() {
        let text = r#"{"app":"ytm-rs settings","version":1,"settings":{"theme":"midnight","account_cache":"x","session":"y","volume":"1.0","lastfm_session":"z"}}"#;
        assert_eq!(parse(text).unwrap(), BTreeMap::from([("theme".to_owned(), "midnight".to_owned())]));
        let never = [
            "account_cache", "session", "window", "egui", "download_dir", "download_default", "download_move_asked", "output_device", "output_device_name", "autostart", "jam_name",
            "remote_enabled", "remote_playlists_enabled", "link_enabled", "kept_downloaded", "pinned_playlists", "last_add_playlist", "volume", "resume_points", "lyric_pins", "lyric_song_offsets",
            "mini_x11", "pinned_a", "pinned_a_name", "pinned_b", "pinned_b_name",
        ];
        for k in KEYS {
            assert!(!never.contains(k), "{k}");
        }
    }

    #[test]
    fn imported_settings_are_none_a_phone_knows_of() {
        // A number in the file is of another computer's, or of long ago.
        let text = r#"{"app":"ytm-rs settings","version":1,"settings":{"hidden_tracks":"[]","link_stamp":"7"}}"#;
        let mut settings = parse(text).unwrap();
        assert!(!settings.contains_key("link_stamp"));
        from_elsewhere(&mut settings);
        assert_eq!(settings["link_stamp"].parse(), Ok(crate::aerilink::IMPORTED));
        let mut settings = BTreeMap::from([("theme".to_owned(), "midnight".to_owned())]);
        from_elsewhere(&mut settings);
        assert_eq!(settings.len(), 1);
    }

    #[test]
    fn a_file_by_either_of_the_apps_names_is_imported() {
        for app in ["ytm-rs settings", "Aeri settings"] {
            let text = serde_json::json!({ "app": app, "version": 1, "settings": { "theme": "ytm-rs" } }).to_string();
            let settings = parse(&text).unwrap();
            // The theme by its old id is the app's own, once the app starts again with it.
            assert_eq!(super::super::saved_theme(None, &|k| settings.get(k).cloned()), "aeri", "{app}");
        }
        // Written so that older versions take it too.
        assert!(export(|k| (k == "theme").then(|| "aeri".to_owned())).contains(r#""app": "ytm-rs settings""#));
    }

    #[test]
    fn a_bad_file_is_an_error_not_a_change() {
        assert_eq!(parse(""), Err(Bad::NotSettings));
        assert_eq!(parse("not json {"), Err(Bad::NotSettings));
        assert_eq!(parse(r#"{"theme":"midnight"}"#), Err(Bad::NotSettings));
        assert_eq!(parse(r#"{"app":"other","version":1,"settings":{"theme":"x"}}"#), Err(Bad::NotSettings));
        assert_eq!(parse(r#"{"app":"ytm-rs settings","version":1,"settings":{"theme":1}}"#), Err(Bad::NotSettings));
        assert_eq!(parse(r#"{"app":"ytm-rs settings","version":1,"settings":[]}"#), Err(Bad::NotSettings));
        assert_eq!(parse(r#"{"app":"ytm-rs settings","version":2,"settings":{"theme":"x"}}"#), Err(Bad::Newer));
        assert_eq!(parse(r#"{"app":"ytm-rs settings","version":1,"settings":{"session":"x"}}"#), Err(Bad::Empty));
        // A value the app wouldn't have saved fails the file, and names the setting.
        let with = |k: &str, v: &str| {
            let settings = serde_json::json!({ "theme": "x", k: v });
            parse(&serde_json::json!({ "app": APP, "version": VERSION, "settings": settings }).to_string())
        };
        for (k, v) in [
            ("autoplay", "yes"),
            ("smart_shuffle_every", "lots"),
            ("crossfade_secs", "NaN"),
            ("balance", "lots"),
            ("eq_gains", "1,x,3"),
            ("discord", "{not json"),
            ("flat_color", "red"),
            ("anim_speed", "fast"),
            ("theme", "a\nb"),
        ] {
            assert_eq!(with(k, v), Err(Bad::Value(k.to_owned())), "{k}");
        }
        assert_eq!(with("lyric_providers", &"x".repeat(MAX_TEXT + 1)), Err(Bad::Value("lyric_providers".to_owned())));
        let fine = [
            ("autoplay", "0"),
            ("shuffle_mode", "random"),
            ("smart_shuffle_every", "5"),
            ("crossfade_secs", "5"),
            ("bg_speed", "1.25"),
            ("eq_gains", "0,-3.5,2"),
            ("discord", "{}"),
            ("flat_color", "#1a2b3c"),
            ("anim_speed", "off"),
            ("language", ""),
        ];
        for (k, v) in fine {
            assert!(with(k, v).is_ok(), "{k}");
        }
        // Saved by an editor with a byte-order mark, it still reads.
        assert!(parse("\u{feff}{\"app\":\"ytm-rs settings\",\"version\":1,\"settings\":{\"theme\":\"x\"}}").is_ok());
    }

    #[test]
    fn a_podcast_speed_goes_out_and_comes_back() {
        let text = export(|k| (k == "podcast_speed").then(|| 1.5f32.to_string()));
        assert_eq!(parse(&text), Ok(BTreeMap::from([("podcast_speed".to_owned(), "1.5".to_owned())])));
        assert_eq!(parse(&text.replace("1.5", "fast")), Err(Bad::Value("podcast_speed".to_owned())));
    }

    #[test]
    fn every_preference_is_one_the_app_saves() {
        let sources = [include_str!("mod.rs"), include_str!("ratings.rs"), include_str!("mini.rs"), include_str!("lyric_prefs.rs")].concat();
        for k in KEYS {
            assert!(sources.contains(&format!("\"{k}\"")), "{k} isn't one of the app's settings");
        }
        let mut seen = std::collections::HashSet::new();
        assert!(KEYS.iter().all(|k| seen.insert(k)), "a key listed twice");
        // Every kind named is a preference here, and every 1-or-0 one is saved as a flag.
        for k in NUMBERS.iter().chain(TEXT) {
            assert!(KEYS.contains(k), "{k}");
        }
        let special = ["eq_gains", "hidden_home_sections", "hidden_tracks", "hidden_song_titles", "hidden_artists", "discord", "flat_color", "anim_speed"];
        for k in KEYS.iter().filter(|k| !NUMBERS.contains(k) && !TEXT.contains(k) && !special.contains(k)) {
            let flag = [format!("\"{k}\", b("), format!("\"{k}\", if self."), format!("(\"{k}\", self.")];
            // A number is saved as `self.x.to_string()`, which the last of these would take for a flag.
            let saved = |l: &str| !l.contains(".to_string()") && flag.iter().any(|f| l.contains(f.as_str()));
            assert!(sources.lines().any(saved), "{k} isn't saved as 1 or 0");
        }
    }

    #[test]
    fn keeping_played_songs_goes_with_the_settings() {
        assert!(KEYS.contains(&"audio_cache") && KEYS.contains(&"audio_cache_gb"));
        assert!(fits("audio_cache", "1") && !fits("audio_cache", "yes"));
        assert!(fits("audio_cache_gb", "5") && !fits("audio_cache_gb", "lots"));
        let app = include_str!("mod.rs");
        assert!(app.contains("storage.set_string(\"audio_cache\", b(self.audio_cache))"));
        assert!(app.contains("storage.set_string(\"audio_cache_gb\", self.audio_cache_gb.to_string())"));
    }

    #[test]
    fn a_file_too_big_is_never_read_whole() {
        let path = std::env::temp_dir().join(format!("ytm-settings-big-{}.json", std::process::id()));
        std::fs::write(&path, " ".repeat(MAX_BYTES as usize + 10)).unwrap();
        let got = read(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(got, Err(Bad::Unreadable));
    }
}
