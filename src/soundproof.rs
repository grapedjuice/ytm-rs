//! Opt-in playback filtering against SoundProof's public, crowdsourced music dump.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::model::Track;

pub const SOURCE: &str = "https://github.com/NuclearBlox/SoundProof-Dumps";
pub const IMPORTED_SOURCE: &str = "https://github.com/xoundbyte/soul-over-ai";
const DUMP: &str = "https://raw.githubusercontent.com/NuclearBlox/SoundProof-Dumps/main/data/artists.json";
const CACHE: &str = "soundproof-artists.json";
const MAX_BYTES: usize = 24 * 1024 * 1024;
const FRESH: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Votes {
    ai: u32,
    human: u32,
}

impl Votes {
    fn passes(self, minimum: u32, percent: u32) -> bool {
        let total = u64::from(self.ai) + u64::from(self.human);
        total >= u64::from(minimum) && u64::from(self.ai) * 100 >= total * u64::from(percent)
    }
}

#[derive(Deserialize)]
struct Artist {
    name: String,
    platform: String,
    ai_votes: u32,
    human_votes: u32,
}

pub struct Index(HashMap<String, Votes>);

impl Index {
    pub(crate) fn parse(bytes: &[u8]) -> anyhow::Result<Self> {
        let rows: Vec<serde_json::Value> = serde_json::from_slice(bytes)?;
        let mut all: HashMap<String, Option<Votes>> = HashMap::new();
        // A malformed record should not make all the other votes unavailable.
        for artist in rows.into_iter().filter_map(|row| serde_json::from_value::<Artist>(row).ok()).filter(|a| a.platform == "music") {
            let name = name_key(&artist.name);
            if name.is_empty() {
                continue;
            }
            let votes = Votes { ai: artist.ai_votes, human: artist.human_votes };
            all.entry(name).and_modify(|old| {
                if old.is_some_and(|old| old != votes) {
                    *old = None;
                }
            }).or_insert(Some(votes));
        }
        let votes: HashMap<_, _> = all.into_iter().filter_map(|(name, votes)| Some((name, votes?))).collect();
        anyhow::ensure!(!votes.is_empty(), "SoundProof returned no music entries");
        Ok(Self(votes))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

/// Exact names after case, Unicode representation and whitespace normalization. The dump
/// contains artist names rather than platform IDs. Avoid substring or fuzzy matches.
fn name_key(name: &str) -> String {
    let name: String = name.nfkc().flat_map(char::to_lowercase).collect();
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub struct Filter {
    pub enabled: bool,
    pub minimum: u32,
    pub percent: u32,
    pub index: Option<Index>,
}

impl Default for Filter {
    fn default() -> Self {
        Self { enabled: false, minimum: 2, percent: 75, index: None }
    }
}

impl Filter {
    pub fn active(&self) -> bool {
        self.enabled && self.index.is_some()
    }

    pub fn blocks(&self, track: &Track) -> bool {
        self.active() && self.index.as_ref().is_some_and(|index| track.artists.iter().any(|artist| {
            index.0.get(&name_key(&artist.name)).is_some_and(|votes| votes.passes(self.minimum, self.percent))
        }))
    }
}

pub struct Loaded {
    pub index: Index,
    pub stale: bool,
}

fn read_cache(path: &Path) -> Option<Loaded> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_BYTES as u64 {
        return None;
    }
    let stale = meta.modified().ok().and_then(|t| t.elapsed().ok()).is_none_or(|age| age > FRESH);
    let index = Index::parse(&std::fs::read(path).ok()?).ok()?;
    Some(Loaded { index, stale })
}

pub async fn load(http: &reqwest::Client, dir: &Path, refresh: bool) -> anyhow::Result<Loaded> {
    let path = dir.join(CACHE);
    let cached = tokio::task::spawn_blocking({
        let path = path.clone();
        move || read_cache(&path)
    }).await?;
    let cached = match cached {
        Some(cached) if !refresh && !cached.stale => return Ok(cached),
        cached => cached,
    };
    match fetch(http, path).await {
        Ok(index) => Ok(Loaded { index, stale: false }),
        Err(err) => {
            log::info!("SoundProof dump: {err:#}");
            cached.map(|c| Loaded { stale: true, ..c }).ok_or(err)
        }
    }
}

async fn fetch(http: &reqwest::Client, path: PathBuf) -> anyhow::Result<Index> {
    let mut response = http.get(DUMP).timeout(Duration::from_secs(15)).send().await?.error_for_status()?;
    anyhow::ensure!(response.content_length().is_none_or(|n| n <= MAX_BYTES as u64), "SoundProof dump is too large");
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        anyhow::ensure!(body.len() + chunk.len() <= MAX_BYTES, "SoundProof dump is too large");
        body.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || {
        let index = Index::parse(&body)?;
        let tmp = path.with_extension("json.tmp");
        if let Err(err) = std::fs::write(&tmp, body).and_then(|()| std::fs::rename(&tmp, &path)) {
            log::warn!("couldn't keep SoundProof's dump: {err}");
        }
        Ok(index)
    }).await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_use_total_votes_and_an_inclusive_percentage() {
        assert!(!Votes { ai: 1, human: 0 }.passes(2, 75));
        assert!(!Votes { ai: 2, human: 1 }.passes(2, 75));
        assert!(Votes { ai: 3, human: 1 }.passes(4, 75));
        assert!(!Votes { ai: 3, human: 1 }.passes(5, 75));
    }

    #[test]
    fn a_vote_filter_matches_only_exact_unambiguous_music_names() {
        let data = br#"[
            {"name":"Artist A","platform":"music","ai_votes":3,"human_votes":1},
            {"name":"Artist B","platform":"art","ai_votes":4,"human_votes":0},
            {"name":"Artist C","platform":"music","ai_votes":4,"human_votes":0},
            {"name":"artist  c","platform":"music","ai_votes":0,"human_votes":4},
            {"name":"Parse error","platform":"music","ai_votes":-1,"human_votes":null}
        ]"#;
        let filter = Filter { enabled: true, index: Some(Index::parse(data).unwrap()), ..Default::default() };
        let track = |name: &str| Track { artists: vec![crate::model::Link { name: name.into(), id: None }], ..Default::default() };
        assert!(filter.blocks(&track("ＡＲＴＩＳＴ  A")));
        for name in ["Artist", "Artist A Tribute", "Artist B", "Artist C"] {
            assert!(!filter.blocks(&track(name)), "{name}");
        }
    }
}
