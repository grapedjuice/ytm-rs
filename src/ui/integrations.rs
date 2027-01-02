//! Discord, Last.fm, ListenBrainz, remote control, the system media controls, the app icon, updates and the tray.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::backend;

use super::{App, dev_var, notes, updatable};

/// The lyrics for the remote control's clients.
#[derive(Default)]
pub(super) struct RemoteLyrics {
    sent: Option<LyricsSent>,
    /// What's held back until its romanization comes, and since when.
    held: Option<(LyricsSent, Instant)>,
}

/// What the lyrics last sent were made from: anything else here, and they go out again.
#[derive(PartialEq)]
struct LyricsSent {
    id: String,
    title: String,
    source: Option<crate::lyrics::Provider>,
    edit: u64,
    shift: i32,
    /// Which answer to a request for a romanization is in them, if any.
    answer: Option<u64>,
    romanized: bool,
    /// `Remote::lyrics_asked` then.
    asked: usize,
}

/// How long lyrics are held back for their romanization, so a client doesn't show the
/// original first.
const ROMANIZATION_WAIT: Duration = Duration::from_secs(3);

impl App {
    pub(super) fn set_discord_enabled(&mut self, enabled: bool) {
        self.discord_enabled = enabled;
        if enabled {
            if self.discord.is_none() {
                self.discord = crate::discord::Discord::spawn();
            }
        } else {
            if let Some(discord) = self.discord.take() {
                discord.set(None);
            }
            self.discord_sent = None;
        }
    }

    /// What's playing, as Discord would get it, paused or not. Nothing for a song that only
    /// exists on a paired phone (`can_be_named`).
    pub(super) fn discord_presence(&self) -> Option<crate::discord::Presence> {
        let t = self.playing_track().filter(|t| can_be_named(t))?;
        let now = crate::unix_ms() as i64;
        // In real time: a song at 2x is over in half its length.
        let speed = self.audio.status.speed() as f64;
        let start_ms = now - (self.audio.status.position().as_millis() as f64 / speed) as i64;
        let live = self.is_live();
        let dur = if live { 0 } else { (self.audio.status.duration().map_or(0.0, |d| d.as_millis() as f64) / speed) as i64 };
        Some(crate::discord::Presence {
            video_id: t.id.clone(),
            title: t.title.clone(),
            artist: t.artist_line(),
            // Not an uploaded song's artist or album: only its uploader can open those.
            artist_id: t.first_artist_id().filter(|id| !crate::ytm::uploaded(id)).map(str::to_owned),
            album: t.album.as_ref().map(|a| a.name.clone()),
            album_id: t.album.as_ref().and_then(|a| a.id.clone()).filter(|id| !crate::ytm::uploaded(id)),
            art: backend::art_url(t),
            artist_pic: t.first_artist_id().and_then(|id| self.artist_pics.get(id).cloned().flatten()),
            app_icon: self.app_icon,
            start_ms,
            end_ms: (dur > 0).then_some(start_ms + dur),
            paused: !self.playing() || self.buffering,
            live,
            jam: self.jam.code().map(crate::jam::share_link),
        })
    }

    /// Mirror playback into Discord. Cheap enough to run every frame: it only sends when
    /// the card would look different, as on a new song, play/pause, a seek or new settings.
    pub(super) fn sync_discord(&mut self, ctx: &egui::Context) {
        if self.discord.is_none() {
            return;
        }
        self.want_artist_pic();
        let Some(d) = &self.discord else { return };
        // A name is sent once it's typed, not a letter at a time: Discord limits how often
        // the card may change.
        let typing = ctx.memory(|m| m.has_focus(super::presence::name_id()));
        let prefs = &self.discord_prefs;
        let typed;
        let prefs = if typing {
            let name = self.discord_sent.as_ref().and_then(|c| c.name.clone()).unwrap_or_default();
            typed = crate::discord::Prefs { app_name: name, ..prefs.clone() };
            &typed
        } else {
            prefs
        };
        let want = self.discord_presence().filter(|p| !p.paused || prefs.when_paused).map(|p| crate::discord::Card::new(&p, prefs));
        let same = match (&want, &self.discord_sent) {
            (Some(a), Some(b)) => a.same(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same {
            d.set(want.clone());
            self.discord_sent = want;
        }
    }

    /// Look up the playing artist's picture once, when the card's badge shows it.
    fn want_artist_pic(&mut self) {
        let p = &self.discord_prefs;
        if p.badge != crate::discord::BadgeShows::Artist || !p.art || p.hide_details {
            return;
        }
        let Some(a) = self.playing_track().and_then(|t| t.artists.iter().find(|a| a.id.is_some())) else { return };
        let id = a.id.clone().unwrap_or_default();
        if !self.artist_pics.contains_key(&id) {
            let name = a.name.clone();
            self.artist_pics.insert(id.clone(), None);
            self.backend.request(backend::Req::ArtistPicture { id, name });
        }
    }

    /// The window's title, which the taskbar and Alt+Tab show: the current song, or the
    /// app's name with none. Named like a browser's picture in picture while the mini
    /// player is the video, and suffixed with "Mini player" in audio mode, so Wayland
    /// window rules (such as KDE rules) can match it for continuous properties. Note
    /// that rules checked only when a window first opens (such as niri's
    /// `open-floating`) won't re-run when the existing window switches to mini mode.
    pub(super) fn sync_title(&mut self, ctx: &egui::Context) {
        let want = if self.mini.active() && super::mini::video_active() {
            crate::tr!("player-pip").to_owned()
        } else {
            let mini = self.mini.active().then(|| crate::tr!("settings-mini-player"));
            window_title(self.current().map(|t| (t.title.as_str(), t.artist_line())), mini)
        };
        if want != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(want.clone()));
            self.window_title = want;
        }
    }

    /// A notification when a new song starts while the window is hidden, minimized or
    /// behind other windows (the mini player on show counts as seen). Not for the song
    /// picked in the app, nor the same song again (Repeat one).
    pub(super) fn sync_song_notification(&mut self, ctx: &egui::Context) {
        if !self.song_notifications || !self.playing() || self.buffering || !crate::notify::available() {
            return;
        }
        if self.notified.as_ref().is_some_and(|(g, _)| *g == self.generation) {
            return;
        }
        let Some(t) = self.current().cloned() else { return };
        let again = self.notified.as_ref().is_some_and(|(_, id)| *id == t.id);
        self.notified = Some((self.generation, t.id.clone()));
        let focused = ctx.input(|i| i.viewport().focused) != Some(false);
        let seen = !self.window_hidden && (focused || self.mini.showing());
        if again || seen {
            return;
        }
        if self.notifier.is_none() {
            self.notifier = crate::notify::Notifier::spawn();
        }
        let Some(n) = self.notifier.clone() else { return };
        let song = crate::notify::Song {
            title: t.title.clone(),
            artist: t.artist_line(),
            cover: None,
        };
        let art = if crate::covers::hidden() { None } else { backend::art_url(&t) };
        let (id, generation) = (t.id, self.generation);
        n.expect(generation);
        let dir = self.backend.data_dir().join("notification-cover");
        let http = self.backend.http();
        self.backend.spawn(async move {
            let cover = match art {
                Some(url) => async {
                    let bytes = http.get(&url).timeout(Duration::from_secs(5)).send().await?.error_for_status()?.bytes().await?;
                    // A new name per song: Windows keeps showing an older picture by its path.
                    let _ = std::fs::remove_dir_all(&dir);
                    std::fs::create_dir_all(&dir)?;
                    let path = dir.join(format!("{}.jpg", file_safe(&id)));
                    std::fs::write(&path, &bytes)?;
                    anyhow::Ok(path)
                }
                .await
                .inspect_err(|e| log::debug!("notification cover: {e:#}"))
                .ok(),
                None => None,
            };
            // Covers may have been hidden while it downloaded.
            let cover = cover.filter(|_| !crate::covers::hidden());
            n.show(generation, crate::notify::Song { cover, ..song });
        });
    }

    /// Mirror playback to remote clients (a Stream Deck plugin or similar), and keep the
    /// socket open only while the setting is on. Runs every frame; clients are told only
    /// when the snapshot changes.
    pub(super) fn sync_remote(&mut self, ctx: &egui::Context) {
        if !self.remote_enabled {
            if self.remote.is_running() {
                self.remote.stop();
            }
            return;
        }
        if !self.remote.is_running() {
            let wake = ctx.clone();
            self.remote.start(move || wake.request_repaint());
        }
        let up_next = self.remote.up_next(self.queue.entries.iter().map(|e| &e.track), self.queue.index);
        let track = self.playing_track();
        self.remote.publish(crate::remote::Snapshot {
            id: track.map(|t| t.id.clone()),
            index: self.queue.index,
            title: track.map(|t| t.title.clone()).unwrap_or_default(),
            artist: track.map(|t| t.artist_line()).unwrap_or_default(),
            album: track.and_then(|t| t.album.as_ref().map(|a| a.name.clone())),
            cover_url: track.and_then(backend::art_url),
            playing: self.playing(),
            liked: self.heard_liked(),
            disliked: self.heard_disliked(),
            repeat: match self.queue.repeat {
                super::Repeat::Off => crate::remote::RepeatMode::Off,
                super::Repeat::All => crate::remote::RepeatMode::All,
                super::Repeat::One => crate::remote::RepeatMode::One,
            },
            shuffle: self.queue.shuffled(),
            volume: (self.audio.volume() * 100.0).round() / 100.0,
            position: self.audio.status.position().as_secs(),
            duration: self.audio.status.duration().map(|d| d.as_secs()).unwrap_or(0),
            up_next,
        });
        // The window may be hidden, and nothing else would move the position along. Only
        // for a client: with none connected, nobody sees it.
        if self.playing() && self.remote.has_clients() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.remote.wants_lyrics() {
            self.sync_remote_lyrics(ctx);
        }
    }

    /// Give the remote control's clients that asked for them the lyrics shown for the
    /// playing song, in the timing set for them, and romanized when that's shown in place
    /// of the lines. Runs every frame; they're written out only when one of those changes.
    fn sync_remote_lyrics(&mut self, ctx: &egui::Context) {
        // Nothing goes out before the lyrics are in, or it's known there are none.
        let Some((id, _)) = self.lyrics.as_ref().filter(|(id, _)| self.playing_id() == Some(id.as_str())) else { return };
        let Some(track) = self.playing_track() else { return };
        let lyrics = self.lyric_choice();
        let shift = lyrics.map_or(0, |l| (self.lyric_prefs.offset(id, l.provider, l.sync == crate::lyrics::Sync::Word) * 1000.0).round() as i32);
        let romanize = lyrics.filter(|l| self.roman_only && self.romanize_lyrics(l));
        let answer = romanize.and_then(|l| self.romanization_in(id, l));
        let now = LyricsSent {
            id: id.clone(),
            title: track.title.clone(),
            source: lyrics.map(|l| l.provider),
            edit: self.lyric_edits.of(id),
            shift,
            answer: answer.map(|a| a.generation),
            romanized: romanize.is_some(),
            asked: self.remote.lyrics_asked(),
        };
        let state = &self.remote_lyrics;
        if state.sent.as_ref() == Some(&now) {
            return;
        }
        if answer.is_none() && romanize.is_some_and(|l| super::playback::needs_extras(l, "", true, false)) {
            let since = state.held.as_ref().filter(|(what, _)| *what == now).map(|(_, since)| *since);
            let left = ROMANIZATION_WAIT.saturating_sub(since.map_or(Duration::ZERO, |s| s.elapsed()));
            if !left.is_zero() {
                ctx.request_repaint_after(left);
                if since.is_none() {
                    self.remote_lyrics.held = Some((now, Instant::now()));
                }
                return;
            }
        }
        let romanized = romanize.map(|l| super::nowplaying::romanized(l, answer.map(|a| &a.extras)));
        self.remote.publish_lyrics(crate::remote::Lyrics {
            id: id.clone(),
            title: track.title.clone(),
            artist: track.artist_line(),
            lyrics: romanized.as_ref().or(lyrics).map(|l| crate::lyrics::to_word_lrc(l, shift)).unwrap_or_default(),
        });
        self.remote_lyrics = RemoteLyrics { sent: Some(now), held: None };
    }

    /// Tell Last.fm and ListenBrainz what's playing, and scrobble it once it has played
    /// half its length or 4 minutes (songs under 30 s don't count). Runs every frame, like
    /// Discord's.
    pub(super) fn sync_scrobbles(&mut self) {
        let result = self.lastfm_result.lock().unwrap().take();
        if let Some(r) = result {
            match r {
                Ok(name) => {
                    self.toast(crate::tr!("settings-lastfm-connected", name = name.as_str()));
                    // Only when nothing was listening already, so this play isn't sent twice.
                    if self.listenbrainz_user.is_none() {
                        self.scrobble = None;
                    }
                    self.lastfm_user = Some(name);
                }
                Err(e) => self.toast(crate::tr!("backend-error", operation = "Last.fm", error = e.to_string())),
            }
        }
        // Wait until the window shows, so the notice isn't spent in the tray.
        if !self.window_hidden && crate::lastfm::take_revoked() && self.lastfm_user.take().is_some() {
            self.toast(crate::tr!("settings-lastfm-signed-out"));
        }
        let result = self.listenbrainz_result.lock().unwrap().take();
        if let Some(r) = result {
            match r {
                Ok(name) => {
                    self.toast(crate::tr!("settings-listenbrainz-connected", name = name.as_str()));
                    if self.lastfm_user.is_none() {
                        self.scrobble = None;
                    }
                    self.listenbrainz_user = Some(name);
                    self.listenbrainz_token.clear();
                }
                Err(e) => self.toast(crate::tr!("backend-error", operation = "ListenBrainz", error = e.to_string())),
            }
        }
        let (lastfm, listenbrainz) = (self.lastfm_user.is_some(), self.listenbrainz_user.is_some());
        if !lastfm && !listenbrainz {
            return;
        }
        // A song's music video picked on its switch is still that song.
        let Some(t) = self.heard_song().filter(|_| counts_here(self.playing(), self.buffering, self.phone_plays())) else { return };
        let pos = self.audio.status.position();
        let dur = Duration::from_millis(self.audio.status.duration_ms.load(Ordering::Relaxed));
        let Some(due) = scrobble_due(self.is_live(), dur, pos) else { return };
        let now = crate::unix_secs() as i64;
        let play = crate::lastfm::Scrobble {
            artist: t.artists.first().map(|a| a.name.clone()).unwrap_or_default(),
            // The song's own title, without the translation YouTube adds ("夜に駆ける (Yoru ni Kakeru)").
            track: crate::lyrics::scrobble_title(&t.title),
            album: t.album.as_ref().map(|a| a.name.clone()),
            duration: Some(dur.as_secs() as u32).filter(|&d| d > 0),
            // When it started, in real time.
            timestamp: now - (pos.as_secs_f64() / self.audio.status.speed() as f64) as i64,
        };
        if play.artist.is_empty() {
            return;
        }
        let listen = crate::listenbrainz::Listen {
            artist: t.artist_line(),
            track: play.track.clone(),
            album: play.album.clone(),
            duration: play.duration,
            timestamp: play.timestamp,
            video_id: t.id.clone(),
        };
        let http = self.backend.http();
        if self.scrobble.is_none_or(|(g, _)| g != self.generation) {
            // A play that starts past the mark (last session's song picked up, a long track
            // where it was left) was counted when it got there before.
            self.scrobble = Some((self.generation, due));
            if lastfm {
                self.backend.spawn(crate::lastfm::now_playing(&http, &play));
            }
            if listenbrainz {
                self.backend.spawn(crate::listenbrainz::now_playing(&http, &listen));
            }
            return;
        }
        if due && self.scrobble.is_some_and(|(_, done)| !done) {
            self.scrobble = Some((self.generation, true));
            if lastfm {
                self.backend.spawn(crate::lastfm::scrobble(&http, play));
            }
            if listenbrainz {
                self.backend.spawn(crate::listenbrainz::listen(&http, listen));
            }
        }
    }

    /// How long until the playing song has played enough to scrobble, while it hasn't yet:
    /// the hidden window wakes for it then (`sync_scrobbles`).
    pub(super) fn scrobble_wait(&self) -> Option<Duration> {
        if (self.lastfm_user.is_none() && self.listenbrainz_user.is_none()) || !counts_here(self.playing(), self.buffering, self.phone_plays()) || self.is_live() {
            return None;
        }
        let (generation, done) = self.scrobble?;
        if generation != self.generation || done {
            return None;
        }
        let dur = Duration::from_millis(self.audio.status.duration_ms.load(Ordering::Relaxed));
        if dur < Duration::from_secs(30) {
            return None;
        }
        let left = (dur / 2).min(Duration::from_secs(240)).saturating_sub(self.audio.status.position());
        // The song's position moves at its speed; a little after, so it's past the mark.
        Some(left.div_f64(f64::from(self.audio.status.speed()).max(0.1)) + Duration::from_millis(50))
    }

    pub(super) fn lastfm_sign_in(&mut self) {
        if self.lastfm_busy.swap(true, Ordering::Relaxed) {
            return;
        }
        let (busy, result, http, backend) = (self.lastfm_busy.clone(), self.lastfm_result.clone(), self.backend.http(), self.backend.clone());
        self.backend.spawn(async move {
            let r = crate::lastfm::sign_in(&http).await.map_err(|e| format!("{e:#}"));
            *result.lock().unwrap() = Some(r);
            busy.store(false, Ordering::Relaxed);
            backend.wake();
        });
    }

    pub(super) fn lastfm_sign_out(&mut self) {
        crate::lastfm::sign_out();
        self.lastfm_user = None;
        if self.listenbrainz_user.is_none() {
            self.scrobble = None;
        }
    }

    /// Check the pasted token with the typed server (ListenBrainz when empty), then keep it.
    pub(super) fn listenbrainz_connect(&mut self) {
        if self.listenbrainz_busy.swap(true, Ordering::Relaxed) {
            return;
        }
        let (server, token) = (self.listenbrainz_server.trim().to_owned(), self.listenbrainz_token.trim().to_owned());
        let (busy, result, http, backend) = (self.listenbrainz_busy.clone(), self.listenbrainz_result.clone(), self.backend.http(), self.backend.clone());
        self.backend.spawn(async move {
            let r = crate::listenbrainz::connect(&http, &server, &token).await.map_err(|e| format!("{e:#}"));
            *result.lock().unwrap() = Some(r);
            busy.store(false, Ordering::Relaxed);
            backend.wake();
        });
    }

    pub(super) fn listenbrainz_sign_out(&mut self) {
        crate::listenbrainz::sign_out();
        self.listenbrainz_user = None;
        if self.lastfm_user.is_none() {
            self.scrobble = None;
        }
    }

    /// Switch the window, tray and shortcuts to another icon.
    pub(crate) fn set_app_icon(&mut self, ctx: &egui::Context, id: &'static str) {
        if id == self.app_icon {
            return;
        }
        self.app_icon = id;
        let v = crate::appicon::get(id);
        crate::appicon::save(self.backend.data_dir(), id);
        if cfg!(windows) {
            crate::appicon::set_window_icon(v);
        } else if let Some(icon) = v.icon_data() {
            // winit ignores the window icon on macOS; the Dock takes the application's.
            #[cfg(target_os = "macos")]
            {
                let _ = ctx;
                crate::dock_icon::set(&icon);
            }
            #[cfg(not(target_os = "macos"))]
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
        }
        crate::appicon::sync_shortcuts(id, self.backend.data_dir());
        // `tray_window` makes it again with the new icon.
        self.tray = None;
        log::info!("app icon: {id}");
    }

    /// Automatic update checks: shortly after launch, then every six hours.
    pub(super) fn tick_updates(&mut self, ctx: &egui::Context, now: f64) {
        use crate::update::{State, Updater};
        if self.updater.is_none() {
            let c = ctx.clone();
            self.updater = Some(Updater::new(self.backend.data_dir(), self.update_nightly, move || c.request_repaint()));
        }
        let Some(u) = self.updater.clone() else { return };
        // After a check GitHub turned down for its rate limit (a manual one too), again when the limit ends.
        let next = match u.state() {
            State::RateLimited { until } => now + until.saturating_duration_since(std::time::Instant::now()).as_secs_f64(),
            _ => self.update_checked.map_or(8.0, |t| t + 6.0 * 3600.0),
        };
        let due = now >= next && !matches!(u.state(), State::Ready { .. });
        let enabled = self.auto_update && updatable() && dev_var("YTM_BACKGROUND").is_none_or(|_| dev_var("YTM_UPDATE_FORCE").is_some() || dev_var("YTM_UPDATE_FEED").is_some());
        if enabled && due {
            self.update_checked = Some(now);
            u.check();
        } else if enabled && !matches!(u.state(), State::Ready { .. }) {
            // An idle app doesn't repaint on its own: wake up when the next check is due.
            ctx.request_repaint_after(Duration::from_secs_f64((next - now).max(0.5) + 0.1));
        }
        let state = u.state();
        if let Some(version) = to_announce(&state, self.update_announced, self.update_seen.as_deref(), self.dialog.is_some()) {
            self.update_announced = true;
            if matches!(state, State::Available { .. }) {
                self.update_seen = Some(version.clone());
            }
            self.notes_dialog = Some(notes::NotesDialog { version, ready: true });
        }
    }

    /// Switch between the stable and nightly update channels, and look for an update
    /// on the new one if updates are automatic.
    pub(super) fn set_update_nightly(&mut self, nightly: bool) {
        if nightly == self.update_nightly {
            return;
        }
        self.update_nightly = nightly;
        log::info!("update channel: {}", if nightly { "nightly" } else { "stable" });
        if let Some(u) = &self.updater {
            u.set_nightly(nightly);
            if self.auto_update && updatable() {
                u.check();
            }
        }
    }

    /// Close the app so the downloaded update installs, then relaunch it.
    pub(super) fn restart_to_update(&mut self, ctx: &egui::Context) {
        self.restart_for_update = true;
        self.quit(ctx);
    }

    /// Close and start again, e.g. so a new proxy setting takes effect.
    pub(super) fn restart(&mut self, ctx: &egui::Context) {
        self.restart_app = true;
        self.quit(ctx);
    }

    /// Settings › General › Open when you sign in. The system's entry is written again
    /// for every choice but Off, so it starts this copy; how it opens is read at launch.
    pub(super) fn set_autostart(&mut self, start: crate::autostart::Start) {
        use crate::autostart::Start;
        match crate::autostart::set(start != Start::Off) {
            Ok(()) => {
                self.autostart = start;
                self.autostart_error = None;
                // The tray is where it opens: × should keep it there too.
                if start == Start::Tray {
                    self.close_to_tray = true;
                }
            }
            Err(e) => {
                log::warn!("open when signing in: {e:#}");
                self.autostart_error = Some(crate::tr!("settings-autostart-failed", error = format!("{e:#}")));
            }
        }
    }

    /// Close the app for real, even with "Close to tray" on.
    pub(super) fn quit(&mut self, ctx: &egui::Context) {
        self.exiting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// "Close to tray": while it's on there's a tray icon, and × hides the window
    /// behind it. The icon brings the window back or quits. eframe keeps running
    /// `logic` while the window is hidden.
    ///
    /// On Wayland a window can't hide itself, so × minimizes it instead. It can't
    /// bring itself back either: the compositor is only asked for attention, and the
    /// window counts as hidden until it has focus again.
    ///
    /// On Linux the desktop may have no tray (`tray_visible`): × closes the app then.
    pub(super) fn tray_window(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        // Turning the setting off and on again tries again after a failure.
        self.tray_failed &= self.close_to_tray;
        self.tray_wait &= self.close_to_tray;
        let want = self.close_to_tray && !self.exiting && !self.tray_failed;
        if want && self.tray.is_none() {
            let (c, audio) = (ctx.clone(), self.audio.clone());
            let wake = move || c.request_repaint();
            let show = wake.clone();
            let turn = move |by: f32| {
                let vol = audio.volume();
                let to = (vol + by).clamp(0.0, 1.0);
                if to != vol {
                    audio.set_volume(to);
                    show();
                }
            };
            self.tray_error = None;
            match crate::tray::Tray::new(crate::appicon::get(self.app_icon), self.tray_wait, wake, turn) {
                Ok(t) => {
                    self.tray = Some(t);
                    self.tray_wait = true;
                }
                // Without an icon there'd be no way back: × just closes.
                Err(e) => {
                    log::warn!("tray icon unavailable: {e:#}");
                    if let Some(u) = e.downcast_ref::<crate::tray::Unsupported>() {
                        // It can't work here: off, with the reason under the setting.
                        self.close_to_tray = false;
                        self.tray_error = Some(u.0.clone());
                    } else {
                        self.tray_failed = true;
                    }
                }
            }
        } else if !want && self.tray.is_some() {
            self.tray = None;
            if self.in_tray && !self.exiting {
                self.show_window(ctx);
            }
        }
        // A launch at sign-in: into the tray once it's there, else minimized.
        if let Some(start) = self.start_hidden.take() {
            if start == crate::autostart::Start::Tray && self.tray_visible() {
                ctx.send_viewport_cmd(hide_command(is_wayland(frame)));
                self.in_tray = true;
                self.tray_left_focus = false;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        if self.tray.is_none() {
            return;
        }
        let wayland = is_wayland(frame);
        if wayland && self.in_tray && back_from_tray(ctx.input(|i| i.viewport().focused) != Some(false), &mut self.tray_left_focus) {
            self.in_tray = false;
        }
        let hide = |app: &mut Self| {
            ctx.send_viewport_cmd(hide_command(wayland));
            app.in_tray = true;
            app.tray_left_focus = false;
        };
        let show = |app: &mut Self| app.bring_back(ctx, wayland);
        if close_hides(ctx.input(|i| i.viewport().close_requested()), self.exiting, self.tray_visible()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            hide(self);
        }
        // Minimized counts as hidden: "Show" is what brings it back.
        let shown = |app: &Self| !app.in_tray && ctx.input(|i| i.viewport().minimized) != Some(true);
        let toggle_window = |app: &mut Self| {
            if shown(app) { hide(app) } else { show(app) }
        };
        for cmd in crate::tray::take() {
            match cmd {
                crate::tray::Cmd::Click if !self.tray_click_plays => {
                    if tray_click_toggles(&mut self.tray_toggled, std::time::Instant::now(), crate::tray::double_click_time()) {
                        toggle_window(self);
                    }
                }
                // Playing or pausing waits to see it isn't a double-click, which shows or hides the window.
                crate::tray::Cmd::Click if self.tray_click.take().is_some() => toggle_window(self),
                crate::tray::Cmd::Click => self.tray_click = Some(std::time::Instant::now()),
                crate::tray::Cmd::Toggle => toggle_window(self),
                // As the media keys do.
                crate::tray::Cmd::PlayPause => self.toggle(),
                crate::tray::Cmd::Next => self.next(),
                crate::tray::Cmd::Prev => self.prev(),
                crate::tray::Cmd::Recognize => super::recognize::toggle(self),
                crate::tray::Cmd::Quit => self.quit(ctx),
            }
        }
        if self.tray_click.is_some_and(|at| tray_click_due(ctx, at, crate::tray::double_click_time())) {
            self.tray_click = None;
            if self.queue.index.is_some() {
                self.toggle();
            } else {
                toggle_window(self);
            }
        }
        #[cfg(not(windows))]
        crate::tray::VOLUME_STEP.store(self.volume_step, std::sync::atomic::Ordering::Relaxed);
        let shown = shown(self);
        // "Pause" while a song is starting too, as the media controls have it.
        let playing = self.playing() || self.buffering;
        let song = self.current().map(|t| (t.title.clone(), t.artist_line()));
        if let Some(t) = &mut self.tray {
            t.set_shown(shown);
            t.set_now(song.as_ref().map(|(title, artist)| (title.as_str(), artist.as_str())), playing);
        }
    }

    /// Whether a tray icon is there to bring a hidden window back.
    pub(super) fn tray_visible(&self) -> bool {
        self.tray.as_ref().is_some_and(|t| t.visible())
    }

    /// macOS: the red button and ⌘W hide the window and the music plays on, as Mac apps
    /// do, tray icon or not; the Dock icon brings it back. Settings… and Quit come from the
    /// menu bar (see `crate::macos`). With the tray icon on, `tray_window` hides it already.
    #[cfg(target_os = "macos")]
    pub(super) fn mac_window(&mut self, ctx: &egui::Context) {
        if self.tray.is_none() && !self.exiting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.in_tray = true;
        }
        for cmd in crate::macos::take() {
            match cmd {
                crate::macos::Cmd::Settings => {
                    // The mini player is this window without its pages: back to the full
                    // window first, or Settings opens where it can't be seen.
                    if self.mini.target() {
                        self.mini.request(false);
                        ctx.request_repaint();
                    }
                    self.show_window(ctx);
                    self.go(super::Page::Settings);
                }
                crate::macos::Cmd::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                crate::macos::Cmd::Reopen => self.show_window(ctx),
                crate::macos::Cmd::Quit => self.quit(ctx),
            }
        }
    }

    /// The window back for the tray's Show or a later launch. Wayland ignores Visible,
    /// un-minimizing and Focus, so there it can only ask for attention (see `tray_window`).
    pub(super) fn bring_back(&mut self, ctx: &egui::Context, wayland: bool) {
        if wayland {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        } else {
            self.in_tray = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// The system-wide shortcut for the window: in front, it goes to the tray (with the
    /// tray icon on) or the taskbar; hidden, minimized or behind another app, it comes
    /// to the front.
    pub(super) fn toggle_window(&mut self, ctx: &egui::Context) {
        let (focused, minimized) = ctx.input(|i| (i.viewport().focused, i.viewport().minimized));
        if self.in_tray || minimized == Some(true) || focused != Some(true) {
            return self.show_window(ctx);
        }
        if self.tray_visible() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.in_tray = true;
            self.tray_left_focus = false;
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    /// Hidden (minimized or in the tray) for a while: give back the memory that only
    /// drawing needs. The pictures' textures and their downloaded copies go, the blur's
    /// textures shrink, then Windows is asked to page out what's left unused. Shown again,
    /// the covers come back from the disk cache. `YTM_TRIM_AFTER=<secs>` changes the wait.
    /// Not while the song-recognition card is up: it's a window of its own, shown with the
    /// app's hidden, and its cover would go blank.
    pub(super) fn trim_hidden(&mut self, ctx: &egui::Context) {
        if !self.window_hidden || self.recognize.phase().is_some() {
            self.hidden_since = None;
            self.trim = super::Trim::No;
            return;
        }
        // Not the pass's time: no pass runs for a minimized window, so that one stands still.
        let since = *self.hidden_since.get_or_insert_with(std::time::Instant::now);
        match self.trim {
            super::Trim::No => {
                let after = dev_var("YTM_TRIM_AFTER").and_then(|v| v.parse().ok()).unwrap_or(crate::trim::AFTER.as_secs_f64());
                let left = after - since.elapsed().as_secs_f64();
                if left > 0.0 {
                    ctx.request_repaint_after(Duration::from_secs_f64(left));
                    return;
                }
                ctx.forget_all_images();
                super::comments::forget_gifs();
                let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
                self.trim = super::Trim::start(minimized, self.occluded);
                if self.trim == super::Trim::Paint {
                    // eframe paints nothing for a hidden window, and the textures would only
                    // go with the next painted frame: when it's back.
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                }
                ctx.request_repaint();
            }
            super::Trim::Page => {
                crate::trim::working_set();
                self.trim = super::Trim::Done;
            }
            super::Trim::Paint | super::Trim::Done => {}
        }
    }

    /// Bring the window back (from the tray, or minimized) and to the front.
    pub(super) fn show_window(&mut self, ctx: &egui::Context) {
        self.in_tray = false;
        self.occlusion.recheck();
        self.focus_mini_switch_at = None;
        if self.focus_mini_active {
            self.focus_mini_active = false;
            self.focus_mini_interacted = false;
            self.mini.request(false);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    /// Download the media controls' cover through our own client, into a file.
    pub(super) fn fetch_media_cover(&self, video_id: String, url: String) {
        let (slot, b) = (self.media_cover.clone(), self.backend.clone());
        let dir = self.backend.data_dir().join("media-cover");
        self.backend.spawn(async move {
            let res = async {
                let bytes = b.http().get(&url).send().await?.error_for_status()?.bytes().await?;
                // A new name per song, so Windows doesn't show a cached older cover.
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(format!("{}.jpg", file_safe(&video_id)));
                std::fs::write(&path, &bytes)?;
                anyhow::Ok(path)
            }
            .await;
            match res {
                Ok(path) => {
                    *slot.lock().unwrap() = Some((video_id, format!("file://{}", path.display())));
                    b.wake();
                }
                Err(e) => log::debug!("media cover: {e:#}"),
            }
        });
    }
}

/// "Title – Artist" for a song, the app's name without one; suffixed with the mini
/// player label when open in audio mode.
fn window_title(song: Option<(&str, String)>, mini: Option<&str>) -> String {
    let base = match song {
        Some((title, artist)) if !artist.is_empty() => format!("{title} – {artist}"),
        Some((title, _)) if !title.is_empty() => title.to_owned(),
        _ => "Aeri".to_owned(),
    };
    match mini {
        Some(label) if !label.is_empty() => format!("{base} – {label}"),
        _ => base,
    }
}

pub(super) fn is_wayland(frame: &eframe::Frame) -> bool {
    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    frame.display_handle().is_ok_and(|h| matches!(h.as_raw(), RawDisplayHandle::Wayland(_)))
}

/// `Visible(false)` does nothing on Wayland; minimizing is what's left.
fn hide_command(wayland: bool) -> egui::ViewportCommand {
    if wayland { egui::ViewportCommand::Minimized(true) } else { egui::ViewportCommand::Visible(false) }
}

/// Whether × hides the window instead of closing the app: not without an icon to bring it
/// back with, nor when closing for real.
fn close_hides(requested: bool, exiting: bool, icon: bool) -> bool {
    requested && !exiting && icon
}

/// Wayland doesn't say when a minimized window comes back (from the taskbar, say),
/// but it gets focus again. `left_focus` needs the focus lost first, since the window
/// still has it for a moment after being minimized.
fn back_from_tray(focused: bool, left_focus: &mut bool) -> bool {
    if !focused {
        *left_focus = true;
        return false;
    }
    std::mem::take(left_focus)
}

/// A song's ID as a file name: only letters, digits, `-` and `_`, so one that isn't a
/// YouTube ID can't point outside the folder.
fn file_safe(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect()
}

/// Whether a tray click made `at` has waited out `wait` (the double-click time). Until
/// then it asks for a repaint when it will have, on every pass: one asked for in the pass
/// the tray's wake runs gets lost, as egui only passes on a delay shorter than the one
/// already due, and a paused app in the tray has nothing else to wake it (#661).
fn tray_click_due(ctx: &egui::Context, at: std::time::Instant, wait: std::time::Duration) -> bool {
    let left = wait.saturating_sub(at.elapsed());
    if !left.is_zero() {
        ctx.request_repaint_after(left);
    }
    left.is_zero()
}

/// Whether a tray click at `now` shows or hides the window: not within `wait` (the
/// double-click time) of the `last` one that did, so a double-click does it only once.
fn tray_click_toggles(last: &mut Option<std::time::Instant>, now: std::time::Instant, wait: std::time::Duration) -> bool {
    if last.is_some_and(|at| now.saturating_duration_since(at) <= wait) {
        return false;
    }
    *last = Some(now);
    true
}

/// The update to open the window about now: not over a dialog (`open`), which one press of
/// Escape would close along with it, but once that's closed.
fn to_announce(state: &crate::update::State, announced: bool, seen: Option<&str>, open: bool) -> Option<String> {
    use crate::update::State;
    match state {
        _ if announced || open => None,
        State::Ready { version, .. } => Some(version.clone()),
        // A packaged copy (.deb, .rpm, Arch, Flatpak): once per version, not every launch (the sidebar keeps saying so).
        State::Available { version, .. } if seen != Some(version) => Some(version.clone()),
        _ => None,
    }
}

/// Whether `pos` of a track of length `dur` can be reported to Last.fm / ListenBrainz,
/// and whether it has played far enough to scrobble (half its length or 4 minutes, for
/// songs of at least 30 s). Live streams are skipped outright — no "now playing" and no
/// scrobble.
fn scrobble_due(live: bool, dur: Duration, pos: Duration) -> Option<bool> {
    if live {
        return None;
    }
    Some(dur >= Duration::from_secs(30) && pos >= (dur / 2).min(Duration::from_secs(240)))
}

/// Whether what plays is this computer's to scrobble. What a phone plays is shown here as if
/// it were, but the phone tells Last.fm and ListenBrainz of it.
fn counts_here(playing: bool, buffering: bool, on_phone: bool) -> bool {
    playing && !buffering && !on_phone
}

/// Whether other services may be told of `t`. A song that only exists on a paired phone comes
/// without an id, and is shown here under the phone's name, which is nobody else's business.
pub(super) fn can_be_named(t: &crate::model::Track) -> bool {
    !t.id.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_only_on_the_phone_isnt_told_to_other_services() {
        let song = |id: &str| crate::model::Track { id: id.into(), title: "A song on Pocket".into(), ..Default::default() };
        assert!(!can_be_named(&song("")));
        assert!(can_be_named(&song("dQw4w9WgXcQ")), "whatever its title is");
    }

    #[test]
    fn what_a_phone_plays_isnt_scrobbled_here() {
        assert!(counts_here(true, false, false));
        assert!(!counts_here(true, false, true));
        assert!(!counts_here(false, false, false) && !counts_here(true, true, false));
    }

    /// The repaint delays egui asks the window for after the tray's wake, once an idle app
    /// (paused, in the tray) runs `pass` in the pass that sees the click and the ones after.
    fn asked_after_tray_wake(pass: impl Fn(&egui::Context, usize)) -> Vec<std::time::Duration> {
        use std::sync::{Arc, Mutex};
        let ctx = egui::Context::default();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let a = asked.clone();
        ctx.set_request_repaint_callback(move |info| a.lock().unwrap().push(info.delay));
        let run = |n| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| pass(ui.ctx(), n));
            out.textures_delta.clear();
        };
        // Settle until nothing asks for a repaint any more.
        for _ in 0..20 {
            asked.lock().unwrap().clear();
            run(usize::MAX);
            if asked.lock().unwrap().is_empty() {
                break;
            }
        }
        assert!(asked.lock().unwrap().is_empty(), "never idle");
        ctx.request_repaint();
        for n in 0..3 {
            run(n);
        }
        asked.lock().unwrap().clone()
    }

    /// A tray click waits out the double-click time before it plays or pauses, and the
    /// app has to be woken then even when nothing else repaints (paused, in the tray) (#661).
    #[test]
    fn a_waiting_tray_click_wakes_the_app_when_it_is_due() {
        let (at, wait) = (std::time::Instant::now(), std::time::Duration::from_secs(60));
        let asked = asked_after_tray_wake(|ctx, n| assert!(n == usize::MAX || !tray_click_due(ctx, at, wait)));
        assert!(asked.iter().any(|d| !d.is_zero() && *d <= wait), "asked: {asked:?}");
    }

    #[test]
    fn a_tray_double_click_toggles_the_window_once() {
        let (start, wait) = (std::time::Instant::now(), std::time::Duration::from_millis(500));
        let mut last = None;
        let mut click = |ms| tray_click_toggles(&mut last, start + std::time::Duration::from_millis(ms), wait);
        assert!(click(0));
        assert!(!click(300));
        // Counted from the click that toggled, not the ignored one.
        assert!(click(600));
        assert!(!click(700));
    }

    #[test]
    fn window_title_is_the_song() {
        assert_eq!(window_title(Some(("Get Lucky", "Daft Punk".to_owned())), None), "Get Lucky – Daft Punk");
        assert_eq!(window_title(Some(("Get Lucky", String::new())), None), "Get Lucky");
        assert_eq!(window_title(Some(("", String::new())), None), "Aeri");
        assert_eq!(window_title(None, None), "Aeri");
        assert_eq!(window_title(Some(("Get Lucky", "Daft Punk".to_owned())), Some("Mini player")), "Get Lucky – Daft Punk – Mini player");
        assert_eq!(window_title(Some(("Get Lucky", String::new())), Some("Mini player")), "Get Lucky – Mini player");
        assert_eq!(window_title(Some(("", String::new())), Some("Mini player")), "Aeri – Mini player");
        assert_eq!(window_title(None, Some("Mini player")), "Aeri – Mini player");
        assert_eq!(window_title(Some(("Get Lucky", "Daft Punk".to_owned())), Some("")), "Get Lucky – Daft Punk");
    }

    /// The vendored winit's side of it, on a real window. Win+M minimizes it with no word of
    /// it to winit, unlike Win+Down.
    #[cfg(windows)]
    #[test]
    #[allow(deprecated)]
    fn a_window_hidden_while_minimized_comes_back_at_its_size() {
        use winit::{
            dpi::PhysicalSize, event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows, window::Window,
        };
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{IsIconic, SW_MINIMIZE, ShowWindow}};

        let events = EventLoop::builder().with_any_thread(true).with_dpi_aware(false).build().unwrap();
        let size = PhysicalSize::new(640, 400);
        let window = events.create_window(Window::default_attributes().with_decorations(false).with_active(false).with_inner_size(size)).unwrap();
        let hwnd = HWND(u64::from(window.id()) as *mut _);
        // SAFETY: the test's own window, on its own thread.
        unsafe { _ = ShowWindow(hwnd, SW_MINIMIZE) };
        window.set_visible(false);
        assert!(unsafe { IsIconic(hwnd) }.as_bool(), "hiding it must not end the minimizing");
        window.set_visible(true);
        window.set_minimized(false);
        assert_eq!(window.inner_size(), size);
    }

    #[test]
    fn wayland_minimizes_because_it_cannot_hide() {
        assert_eq!(hide_command(true), egui::ViewportCommand::Minimized(true));
        assert_eq!(hide_command(false), egui::ViewportCommand::Visible(false));
    }

    #[test]
    fn closing_hides_only_behind_an_icon() {
        assert!(close_hides(true, false, true));
        assert!(!close_hides(true, false, false));
        assert!(!close_hides(true, true, true));
        assert!(!close_hides(false, false, true));
    }

    #[test]
    fn stays_in_tray_until_focus_is_lost_and_regained() {
        let mut left = false;
        // Still focused just after minimizing: not back yet.
        assert!(!back_from_tray(true, &mut left));
        assert!(!back_from_tray(false, &mut left));
        assert!(!back_from_tray(false, &mut left));
        assert!(back_from_tray(true, &mut left));
        // Once only.
        assert!(!back_from_tray(true, &mut left));
    }

    #[test]
    fn an_update_waits_for_the_dialog_on_screen() {
        use crate::update::State;
        let ready = State::Ready { version: "9.0.0".into(), installer: Default::default() };
        let available = State::Available { version: "9.0.0".into(), url: String::new() };
        for state in [&ready, &available] {
            assert_eq!(to_announce(state, false, None, true), None);
            assert_eq!(to_announce(state, false, None, false).as_deref(), Some("9.0.0"));
            assert_eq!(to_announce(state, true, None, false), None);
        }
        assert_eq!(to_announce(&available, false, Some("9.0.0"), false), None);
        assert_eq!(to_announce(&available, false, Some("8.0.0"), false).as_deref(), Some("9.0.0"));
        assert_eq!(to_announce(&State::Checking, false, None, false), None);
    }

    #[test]
    fn live_streams_never_report_or_scrobble() {
        let s = Duration::from_secs;
        assert_eq!(scrobble_due(true, s(0), s(0)), None);
        assert_eq!(scrobble_due(true, s(600), s(300)), None);
        assert_eq!(scrobble_due(false, s(0), s(600)), Some(false));
        assert_eq!(scrobble_due(false, s(29), s(29)), Some(false));
        assert_eq!(scrobble_due(false, s(180), s(89)), Some(false));
        assert_eq!(scrobble_due(false, s(180), s(90)), Some(true));
        assert_eq!(scrobble_due(false, s(600), s(239)), Some(false));
        assert_eq!(scrobble_due(false, s(600), s(240)), Some(true));
    }
}
