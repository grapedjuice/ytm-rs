//! Shared pure-Rust YouTube Music core engine for `ytm-rs` Android targets
//! (Phone, Android TV, and Car Box).

pub mod art;
#[path = "backend_types.rs"]
pub mod backend;
pub mod innertube;
pub mod jsc;
pub mod link;
pub mod locale;
pub mod lyrics;
pub mod lyrics_cache;
pub mod model;
pub mod playlist_export;
pub mod proxy;
pub mod recognize;
pub mod vault;
pub mod webmusic;
pub mod ytm;
pub mod ytmapi;

use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context;

/// Minimal translation shim for core error messages.
#[macro_export]
macro_rules! tr {
    ("backend-proxy-region") => {
        "YouTube Music is not available in this network region"
    };
    ("backend-channel-account-changed") => {
        "Account changed before channel switch completed"
    };
    ("backend-channel-not-saved") => {
        "Could not save selected channel"
    };
    ("player-lyrics-original-retimed") => {
        "Original (retimed)"
    };
    ($key:expr) => {
        $key
    };
    ($key:expr, $($rest:tt)*) => {
        $key
    };
}

pub(crate) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub(crate) fn unix_secs() -> u64 {
    unix_ms() / 1000
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorePaths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CoreInfo {
    pub core_version: String,
    pub target_arch: String,
    pub data_dir: String,
    pub cache_dir: String,
    pub tokio_ready: bool,
    pub rustls_ready: bool,
}

pub struct ExploreFeed {
    pub new_albums: Vec<model::Card>,
    pub charts_playlists: Vec<model::Card>,
    pub charts_top: Vec<model::Track>,
    pub moods: Vec<ytm::MoodGroup>,
}

#[derive(Clone, Debug)]
pub struct SearchAll {
    /// YouTube Music's own Top result for the search, when it answered with one.
    pub top: Option<model::Card>,
    /// The spelling the search's own answer went by, or offers.
    pub spelling: Option<ytm::Spelling>,
    pub songs: Vec<model::Track>,
    pub videos: Vec<model::Track>,
    pub albums: Vec<model::Card>,
    pub artists: Vec<model::Card>,
    pub playlists: Vec<model::Card>,
    pub community: Vec<model::Card>,
}

#[derive(Clone, Debug)]
pub struct LibraryData {
    pub playlists: Vec<model::Card>,
    pub albums: Vec<model::Card>,
    pub artists: Vec<model::Card>,
    pub history: Vec<model::Track>,
}

#[derive(Clone, Debug)]
pub struct ResolvedStream {
    pub url: String,
    pub user_agent: String,
    pub is_hls: bool,
    pub duration_ms: u64,
    pub loudness_db: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct ResolvedVideoStream {
    pub video_url: String,
    pub video_user_agent: String,
    pub audio_url: Option<String>,
    pub audio_user_agent: Option<String>,
    pub is_hls: bool,
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub loudness_db: Option<f32>,
    pub available_heights: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct AccountInfo {
    pub name: String,
    pub avatar_url: Option<String>,
    pub signed_in: bool,
}

/// What "recognize song" made of a clip.
#[derive(Clone, Debug)]
pub struct RecognizedSong {
    /// What Shazam heard, when it heard anything.
    pub heard: Option<recognize::Heard>,
    /// A sure YouTube Music match, or else the top search hit, if any.
    pub track: Option<model::Track>,
    /// Whether `track` is a sure match rather than just the top hit.
    pub sure: bool,
    /// Why Shazam couldn't answer. `None` when it did.
    pub problem: Option<recognize::Problem>,
}

pub struct CoreEngine {
    paths: CorePaths,
    runtime: tokio::runtime::Runtime,
    http: reqwest::Client,
    api: Arc<ytmapi::Api>,
    solver: Arc<jsc::Solver>,
    lyrics: Arc<lyrics::Client>,
    premium: RwLock<Option<(u64, bool)>>,
}

impl CoreEngine {
    pub fn new(paths: CorePaths) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&paths.data_dir)
            .with_context(|| format!("failed to create data_dir at {}", paths.data_dir.display()))?;
        std::fs::create_dir_all(&paths.cache_dir)
            .with_context(|| format!("failed to create cache_dir at {}", paths.cache_dir.display()))?;

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("ytm-core-tokio")
            .build()
            .context("failed to build tokio runtime")?;

        let http = proxy::http();
        let api = Arc::new(ytmapi::Api::new(&paths.data_dir));
        let solver = Arc::new(jsc::Solver::new(&paths.data_dir));
        let lyrics = Arc::new(lyrics::Client::new(http.clone(), &paths.data_dir));

        Ok(Self {
            paths,
            runtime,
            http,
            api,
            solver,
            lyrics,
            premium: RwLock::new(None),
        })
    }

    pub fn info(&self) -> CoreInfo {
        let tokio_ready = self.runtime.block_on(async { true });
        CoreInfo {
            core_version: env!("CARGO_PKG_VERSION").to_owned(),
            target_arch: std::env::consts::ARCH.to_owned(),
            data_dir: self.paths.data_dir.to_string_lossy().into_owned(),
            cache_dir: self.paths.cache_dir.to_string_lossy().into_owned(),
            tokio_ready,
            rustls_ready: true,
        }
    }

    pub fn runtime(&self) -> &tokio::runtime::Runtime {
        &self.runtime
    }

    fn signed_in(&self) -> bool {
        self.api.account().is_some()
    }

    pub async fn home(&self, params: Option<&str>) -> anyhow::Result<ytm::HomePage> {
        ytm::home(&self.api, params, self.signed_in()).await
    }

    pub async fn home_more(&self, token: &str) -> anyhow::Result<ytm::HomePage> {
        ytm::home_more(&self.api, token, self.signed_in()).await
    }

    pub async fn explore(&self) -> anyhow::Result<ExploreFeed> {
        let auth = self.signed_in();
        let (charts, new, moods) = tokio::join!(
            ytm::charts(&self.api),
            ytm::new_albums(&self.api, auth),
            ytm::moods(&self.api, auth),
        );
        let charts = charts.unwrap_or(ytm::Charts {
            top: Vec::new(),
            playlists: Vec::new(),
            artists: Vec::new(),
        });
        Ok(ExploreFeed {
            new_albums: new.unwrap_or_default(),
            charts_playlists: charts.playlists,
            charts_top: charts.top,
            moods: moods.unwrap_or_default(),
        })
    }

    pub async fn mood(&self, params: &str) -> anyhow::Result<ytm::MoodPage> {
        ytm::mood(&self.api, params, self.signed_in()).await
    }

    pub async fn search(&self, query: &str) -> anyhow::Result<SearchAll> {
        let auth = self.signed_in();
        let (lead, songs, videos, albums, artists, playlists, community) = tokio::join!(
            ytm::search_lead(&self.api, query, auth),
            ytm::search_songs(&self.api, query, auth),
            ytm::search_videos(&self.api, query, auth),
            ytm::search_cards(&self.api, query, ytm::Filter::Albums, auth),
            ytm::search_cards(&self.api, query, ytm::Filter::Artists, auth),
            ytm::search_cards(&self.api, query, ytm::Filter::Playlists, auth),
            ytm::search_cards(&self.api, query, ytm::Filter::Community, auth),
        );
        // The search's own answer didn't load: the page is what the searches of each
        // kind found, as it was before the answer led it.
        let lead = lead.inspect_err(|e| log::warn!("the search's own answer didn't load: {e:#}")).unwrap_or_default();
        let top = lead.top;
        let spelling = lead.spelling;
        // A shelf is what the search's own answer ranked of its kind. Where the answer
        // ranked none, the shelf is that kind's own search.
        let albums = if lead.albums.is_empty() { albums.unwrap_or_default() } else { lead.albums };
        let artists = if lead.artists.is_empty() { artists.unwrap_or_default() } else { lead.artists };
        let (playlists, community) = if lead.playlists.is_empty() {
            (playlists.unwrap_or_default(), community.unwrap_or_default())
        } else {
            (lead.playlists, Vec::new())
        };
        Ok(SearchAll {
            top,
            spelling,
            songs: songs?,
            videos: videos.unwrap_or_default(),
            albums,
            artists,
            playlists,
            community,
        })
    }

    pub async fn suggestions(&self, query: &str) -> anyhow::Result<(Vec<ytm::Suggestion>, Vec<model::Card>)> {
        ytm::suggestions(&self.api, query, self.signed_in()).await
    }

    /// Fingerprint `samples` (mono PCM in -1..1) and ask Shazam what it is. A match is then
    /// looked up on YouTube Music by a signed-out search, so it doesn't land in the
    /// account's search history.
    pub async fn recognize_song(&self, samples: &[f32], sample_rate: u32) -> anyhow::Result<RecognizedSong> {
        let heard = match recognize::identify(&self.http, samples, sample_rate).await {
            Ok(heard) => heard,
            Err(problem) => {
                return Ok(RecognizedSong {
                    heard: None,
                    track: None,
                    sure: false,
                    problem: Some(problem),
                });
            }
        };
        let Some(heard) = heard else {
            return Ok(RecognizedSong {
                heard: None,
                track: None,
                sure: false,
                problem: None,
            });
        };
        let (track, sure) = match ytm::recognized_song(&self.api, &heard.title, &heard.artist).await {
            Ok(Ok(track)) => (Some(track), true),
            Ok(Err(top)) => (top, false),
            Err(e) => {
                log::warn!("recognize: YouTube Music search: {e:#}");
                (None, false)
            }
        };
        Ok(RecognizedSong {
            heard: Some(heard),
            track,
            sure,
            problem: None,
        })
    }

    pub async fn collection(&self, id: &str, is_album: bool) -> anyhow::Result<backend::Collection> {
        if is_album {
            ytm::album(&self.api, id).await
        } else {
            ytm::playlist(&self.api, id, self.signed_in(), None).await
        }
    }

    pub async fn artist(&self, id: &str) -> anyhow::Result<backend::ArtistPage> {
        ytm::artist(&self.api, id, self.signed_in()).await
    }

    pub async fn library(&self) -> anyhow::Result<LibraryData> {
        if !self.signed_in() {
            return Ok(LibraryData {
                playlists: Vec::new(),
                albums: Vec::new(),
                artists: Vec::new(),
                history: Vec::new(),
            });
        }
        let (playlists, albums, artists, history) = tokio::join!(
            ytm::saved_playlists(&self.api),
            ytm::saved_albums(&self.api),
            ytm::subscribed_artists(&self.api),
            ytm::history(&self.api),
        );
        Ok(LibraryData {
            playlists: playlists.unwrap_or_default(),
            albums: albums.unwrap_or_default(),
            artists: artists.unwrap_or_default(),
            history: history.unwrap_or_default(),
        })
    }

    pub async fn radio(&self, video_id: &str, mix: Option<&str>) -> anyhow::Result<Vec<model::Track>> {
        ytm::radio(&self.api, video_id, mix, self.signed_in(), 25).await
    }

    pub async fn related(&self, video_id: &str) -> anyhow::Result<Vec<model::Shelf>> {
        ytm::related(&self.api, video_id, self.signed_in()).await
    }

    async fn has_premium(&self, session: &webmusic::Session) -> bool {
        let epoch = self.api.epoch();
        if let Some((e, is_prem)) = *self.premium.read().unwrap()
            && e == epoch
        {
            return is_prem;
        }
        let is_prem = session.is_premium(&self.http).await.unwrap_or(false);
        *self.premium.write().unwrap() = Some((epoch, is_prem));
        is_prem
    }

    pub async fn resolve_stream(&self, video_id: &str) -> anyhow::Result<ResolvedStream> {
        // 1. Signed-in webmusic path (Premium 256kbps / RSS feeds / age-restricted)
        if let Some(session) = self.api.account()
            && self.has_premium(&session).await
        {
            match session
                .audio_stream(&self.http, &self.solver, video_id, innertube::Want::Play)
                .await
            {
                Ok(webmusic::Audio::YouTube(s)) => {
                    return Ok(ResolvedStream {
                        url: s.url,
                        user_agent: webmusic::UA.to_owned(),
                        is_hls: false,
                        duration_ms: s.duration_ms,
                        loudness_db: s.loudness_db,
                    });
                }
                Ok(webmusic::Audio::Feed(f)) => {
                    return Ok(ResolvedStream {
                        url: f.url,
                        user_agent: webmusic::UA.to_owned(),
                        is_hls: false,
                        duration_ms: f.duration_ms,
                        loudness_db: None,
                    });
                }
                Err(e) => {
                    log::warn!("webmusic stream failed for {video_id}, falling back: {e:#}");
                }
            }
        }

        // 2. visionOS direct AAC/Opus
        let vd = self.api.visitor_data(false).await?;
        if let Ok(s) = innertube::audio_stream(&self.http, video_id, &vd, innertube::Want::Play).await {
            return Ok(ResolvedStream {
                url: s.url,
                user_agent: innertube::UA.to_owned(),
                is_hls: false,
                duration_ms: s.duration_ms,
                loudness_db: s.loudness_db,
            });
        }

        // 3. iOS Producer fallback
        if let Ok(s) = innertube::ios_producer_audio_stream(&self.http, video_id, &vd).await {
            return Ok(ResolvedStream {
                url: s.url,
                user_agent: innertube::IOS_PRODUCER_UA.to_owned(),
                is_hls: false,
                duration_ms: s.duration_ms,
                loudness_db: s.loudness_db,
            });
        }

        // 4. HLS manifest fallback (fresh visitor data if needed)
        let (url, duration_ms, loudness_db) = match innertube::hls_manifest(&self.http, video_id, &vd).await {
            Ok(v) => v,
            Err(_) => {
                let fresh_vd = self.api.visitor_data(true).await?;
                innertube::hls_manifest(&self.http, video_id, &fresh_vd).await?
            }
        };
        Ok(ResolvedStream {
            url,
            user_agent: innertube::UA.to_owned(),
            is_hls: true,
            duration_ms,
            loudness_db,
        })
    }

    pub async fn resolve_video_stream(&self, video_id: &str, max_height: u32) -> anyhow::Result<ResolvedVideoStream> {
        let vd = self.api.visitor_data(false).await?;
        let vf = match innertube::video_formats(&self.http, video_id, &vd).await {
            Ok(v) => v,
            Err(_) => {
                let fresh_vd = self.api.visitor_data(true).await?;
                innertube::video_formats(&self.http, video_id, &fresh_vd).await?
            }
        };

        let mut available_heights: Vec<u32> = vf
            .variants
            .iter()
            .map(|v| v.height)
            .chain(vf.hls_heights.iter().copied())
            .collect();
        available_heights.sort_unstable_by(|a, b| b.cmp(a));
        available_heights.dedup();

        let cap = if max_height == 0 { 1080 } else { max_height };
        let picked = vf
            .variants
            .iter()
            .find(|v| v.height <= cap)
            .or_else(|| vf.variants.last());
        let picked_h = picked.map_or(0, |v| v.height);

        let best_hls_h = vf
            .hls_heights
            .iter()
            .copied()
            .find(|&h| h <= cap)
            .or_else(|| vf.hls_heights.last().copied())
            .unwrap_or(0);

        // Prefer HLS when available for Auto or any height it covers (avoids googlevideo progressive
        // throttling/1 MiB cutoff and enables native ABR), unless an explicit higher adaptive variant is needed.
        let prefer_hls = should_prefer_hls(max_height, vf.hls_master_url.is_some(), best_hls_h, picked_h);
        if !prefer_hls
            && let Some(vs) = picked
            && let Some(resolved) = self.build_adaptive_video_stream(video_id, vs, &vf, &available_heights).await
        {
            return Ok(resolved);
        }

        if let Some(hls_url) = vf.hls_master_url {
            let h = if best_hls_h > 0 { best_hls_h } else { 720 };
            return Ok(ResolvedVideoStream {
                video_url: hls_url,
                video_user_agent: innertube::UA.to_owned(),
                audio_url: None,
                audio_user_agent: None,
                is_hls: true,
                width: h * 16 / 9,
                height: h,
                duration_ms: vf.duration_ms,
                loudness_db: vf.loudness_db,
                available_heights,
            });
        }

        if let Some(vs) = picked
            && let Some(resolved) = self.build_adaptive_video_stream(video_id, vs, &vf, &available_heights).await
        {
            return Ok(resolved);
        }

        anyhow::bail!("no playable video stream available for {video_id}")
    }

    async fn build_adaptive_video_stream(
        &self,
        video_id: &str,
        vs: &innertube::VideoVariant,
        vf: &innertube::VideoFormats,
        available_heights: &[u32],
    ) -> Option<ResolvedVideoStream> {
        let (audio_url, audio_user_agent, audio_duration_ms, audio_loudness_db) = match &vf.audio {
            Some(a) => (a.url.clone(), innertube::UA.to_owned(), a.duration_ms, a.loudness_db),
            None => match self.resolve_stream(video_id).await {
                Ok(a) if !a.is_hls => (a.url, a.user_agent, a.duration_ms, a.loudness_db),
                _ => return None,
            },
        };
        Some(ResolvedVideoStream {
            video_url: vs.url.clone(),
            video_user_agent: innertube::UA.to_owned(),
            audio_url: Some(audio_url),
            audio_user_agent: Some(audio_user_agent),
            is_hls: false,
            width: vs.width,
            height: vs.height,
            duration_ms: audio_duration_ms.max(vf.duration_ms),
            loudness_db: audio_loudness_db.or(vf.loudness_db),
            available_heights: available_heights.to_vec(),
        })
    }

    /// Resolve a song's official music video (YouTube's `stands_for` link, Premium pair, or strict search).
    pub async fn find_music_video(&self, song: &model::Track) -> anyhow::Result<Option<ytm::MusicVideo>> {
        if let Some(id) = &song.stands_for {
            let video = model::Track {
                id: id.clone(),
                video: true,
                stands_for: None,
                ..song.clone()
            };
            return Ok(Some(ytm::MusicVideo { video, offset_ms: 0 }));
        }
        let premium = match self.api.account() {
            Some(session) => self.has_premium(&session).await,
            None => false,
        };
        if premium && let Ok(found) = ytm::paired_video(&self.api, &song.id).await {
            return Ok(found);
        }
        let found = ytm::searched_video(&self.api, song).await?;
        Ok(found.map(|video| ytm::MusicVideo { video, offset_ms: 0 }))
    }

    /// Resolve the song version of a music video (Premium pair or searched song).
    pub async fn find_song_version(&self, video: &model::Track) -> anyhow::Result<Option<model::Track>> {
        let premium = match self.api.account() {
            Some(session) => self.has_premium(&session).await,
            None => false,
        };
        if premium && let Ok(found) = ytm::paired_song(&self.api, &video.id).await {
            return Ok(found);
        }
        ytm::searched_song(&self.api, video, false).await
    }

    pub async fn fetch_lyrics(&self, track: &model::Track) -> anyhow::Result<lyrics::LyricsSet> {
        let (bare_song, main_artist) = ytm::lyrics_names(track);
        let artist_line = track.artist_line();
        let query = lyrics::Query {
            video_id: &track.id,
            song: &track.title,
            artist: &artist_line,
            album: track.album.as_ref().map(|a| a.name.as_str()),
            duration: track.duration,
            bare_song: &bare_song,
            main_artist: &main_artist,
        };
        let api = self.api.clone();
        let vid = track.id.clone();
        let yt = async move { ytm::lyrics(&api, &vid).await };
        self.lyrics.fetch(&query, yt).await
    }

    pub async fn process_cover_art(&self, url: &str) -> anyhow::Result<art::ArtPayload> {
        art::fetch_and_process(&self.http, url).await
    }

    pub async fn sign_in_with_cookie(&self, cookie: String) -> anyhow::Result<AccountInfo> {
        let session = webmusic::Session::new(cookie, 0, None);
        session.save(&self.paths.data_dir);
        self.api.sign_in(session);
        *self.premium.write().unwrap() = None;
        self.account_info().await
    }

    pub fn sign_out(&self) {
        self.api.sign_out();
        webmusic::Session::remove(&self.paths.data_dir);
        *self.premium.write().unwrap() = None;
    }

    pub async fn account_info(&self) -> anyhow::Result<AccountInfo> {
        if !self.signed_in() {
            return Ok(AccountInfo {
                name: String::new(),
                avatar_url: None,
                signed_in: false,
            });
        }
        match ytm::account(&self.api).await {
            Ok((name, avatar_url)) => Ok(AccountInfo {
                name: name.unwrap_or_else(|| "Signed in".to_owned()),
                avatar_url,
                signed_in: true,
            }),
            Err(e) => {
                if ytmapi::session_refused(&e) {
                    self.sign_out();
                    Ok(AccountInfo {
                        name: String::new(),
                        avatar_url: None,
                        signed_in: false,
                    })
                } else {
                    Err(e)
                }
            }
        }
    }

    pub async fn rate_track(&self, video_id: &str, liked: bool) -> anyhow::Result<()> {
        ytm::set_like(&self.api, video_id, liked).await
    }

    /// The signed-in account's current rating of a song (`None`: signed out, or the
    /// answer carried none). Lets a resumed song show its heart state from its fetched
    /// rating, as desktop #939 does, instead of always starting unliked.
    pub async fn song_rating(&self, video_id: &str) -> anyhow::Result<Option<ytm::SongRating>> {
        if !self.signed_in() {
            return Ok(None);
        }
        ytm::song_rating(&self.api, video_id).await
    }

    /// A playlist's track list rendered in the given format, whole and in order.
    /// Returns the playlist's title and the rendered contents.
    pub async fn export_playlist(&self, id: &str, format: playlist_export::Format) -> anyhow::Result<(String, String)> {
        let auth = self.signed_in();
        let epoch = self.api.epoch();
        let playlist = playlist_export::fetch(&self.api, id, auth, epoch).await?;
        let title = playlist.title.clone();
        let contents = match format {
            playlist_export::Format::Csv => String::from_utf8_lossy(&playlist_export::render_csv(&playlist)?).into_owned(),
            playlist_export::Format::Json => playlist_export::render_json(&playlist)?,
        };
        Ok((title, contents))
    }
}

fn should_prefer_hls(max_height: u32, has_hls: bool, best_hls_h: u32, picked_h: u32) -> bool {
    has_hls && (max_height == 0 || picked_h == 0 || best_hls_h >= picked_h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_engine_initializes_and_reports_info() {
        let base = std::env::temp_dir().join(format!("ytm-core-test-{}", std::process::id()));
        let paths = CorePaths {
            data_dir: base.join("data"),
            cache_dir: base.join("cache"),
        };
        let engine = CoreEngine::new(paths.clone()).expect("CoreEngine::new should succeed");
        let info = engine.info();
        assert_eq!(info.core_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.target_arch, std::env::consts::ARCH);
        assert!(info.tokio_ready);
        assert!(info.rustls_ready);
        assert!(paths.data_dir.is_dir());
        assert!(paths.cache_dir.is_dir());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn find_music_video_uses_stands_for_without_network() {
        let base = std::env::temp_dir().join(format!("ytm-core-mv-test-{}", std::process::id()));
        let paths = CorePaths {
            data_dir: base.join("data"),
            cache_dir: base.join("cache"),
        };
        let engine = CoreEngine::new(paths).expect("CoreEngine::new should succeed");
        let song = model::Track {
            id: "song123".to_owned(),
            title: "Test Song".to_owned(),
            stands_for: Some("vid999".to_owned()),
            ..model::Track::default()
        };
        let mv = engine
            .runtime()
            .block_on(engine.find_music_video(&song))
            .expect("find_music_video should succeed")
            .expect("stands_for should produce a MusicVideo");
        assert_eq!(mv.video.id, "vid999");
        assert!(mv.video.video);
        assert_eq!(mv.offset_ms, 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn should_prefer_hls_picks_hls_for_auto_and_covered_heights() {
        // Auto (0) always prefers HLS when present
        assert!(should_prefer_hls(0, true, 720, 1080));
        assert!(should_prefer_hls(0, true, 0, 1080));
        // Explicit quality covered by HLS prefers HLS
        assert!(should_prefer_hls(720, true, 720, 720));
        assert!(should_prefer_hls(1080, true, 1080, 1080));
        // Explicit 2160p when HLS tops out at 1080p uses adaptive
        assert!(!should_prefer_hls(2160, true, 1080, 2160));
        // No HLS falls back to adaptive
        assert!(!should_prefer_hls(0, false, 0, 1080));
    }
}
