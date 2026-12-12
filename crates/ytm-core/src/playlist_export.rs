//! Save a playlist's track metadata in its original order.
//!
//! Ported from desktop `src/playlist_export.rs` (#882), minus the file dialog: the
//! caller (Android) gets the rendered text back and saves or shares it itself.

use std::collections::HashSet;
use std::io::Write;

use serde::Serialize;

use crate::backend::Collection;
use crate::model::Track;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Csv,
    Json,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

/// The whole playlist, page by page, or as much of a mix as it plays. Unlike
/// [`crate::ytm::playlist`], a page with no songs on it (only unavailable ones) doesn't end
/// it while it points to another; a page that comes back a second time does, with an
/// error, so it can't go on forever. Signed in as someone else since `epoch`, the account
/// the export was asked for on, it stops: the caller drops what it has. Every page goes
/// as that account, taken with the check, never as one signed in after it.
pub async fn fetch(api: &crate::ytmapi::Api, id: &str, auth: bool, epoch: u64) -> anyhow::Result<Collection> {
    let account = api.account_at(epoch)?;
    let (mut playlist, mut token, limit) = crate::ytm::playlist_start_as(api, id, account.as_deref(), auth, None).await?;
    let mut seen = HashSet::new();
    while playlist.tracks.len() < limit
        && api.epoch() == epoch
        && let Some(t) = token.take()
    {
        anyhow::ensure!(seen.insert(t.clone()), "this playlist's pages repeat; the export stopped instead of going on forever");
        let (more, ids, next) = crate::ytm::playlist_more_as(api, &t, account.as_deref().filter(|_| auth)).await?;
        playlist.tracks.extend(more);
        playlist.set_ids.extend(ids);
        token = next;
    }
    playlist.tracks.truncate(limit);
    playlist.set_ids.truncate(limit);
    Ok(playlist)
}

/// The playlist rendered as CSV (with a BOM, so spreadsheet apps read it as UTF-8).
pub fn render_csv(playlist: &Collection) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    write_csv(&mut out, &playlist.tracks)?;
    Ok(out)
}

/// The playlist rendered as pretty JSON.
pub fn render_json(playlist: &Collection) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(&Playlist::from(playlist))?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row<'a> {
    position: usize,
    title: &'a str,
    artists: Vec<&'a str>,
    album: Option<&'a str>,
    duration_seconds: Option<u32>,
    video_id: &'a str,
    url: String,
}

fn rows(tracks: &[Track]) -> impl Iterator<Item = Row<'_>> {
    tracks.iter().enumerate().map(|(index, track)| Row {
        position: index + 1,
        title: &track.title,
        artists: track.artists.iter().map(|artist| artist.name.as_str()).collect(),
        album: track.album.as_ref().map(|album| album.name.as_str()),
        duration_seconds: track.duration,
        video_id: &track.id,
        url: format!("https://music.youtube.com/watch?v={}", track.id),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Playlist<'a> {
    name: &'a str,
    id: &'a str,
    description: Option<&'a str>,
    track_count: usize,
    tracks: Vec<Row<'a>>,
}

impl<'a> From<&'a Collection> for Playlist<'a> {
    fn from(playlist: &'a Collection) -> Self {
        Self {
            name: &playlist.title,
            id: crate::ytm::list_id(&playlist.id),
            description: playlist.description.as_deref(),
            track_count: playlist.tracks.len(),
            tracks: rows(&playlist.tracks).collect(),
        }
    }
}

fn write_csv(mut out: impl Write, tracks: &[Track]) -> std::io::Result<()> {
    // Excel recognizes UTF-8 on open when there is a BOM.
    out.write_all("\u{feff}position,title,artists,album,durationSeconds,videoId,url\r\n".as_bytes())?;
    for row in rows(tracks) {
        write!(out, "{}", row.position)?;
        for field in [row.title, &row.artists.join(", "), row.album.unwrap_or("")] {
            write!(out, ",\"{}{}\"", if formula_like(field) { "'" } else { "" }, field.replace('"', "\"\""))?;
        }
        write!(out, ",")?;
        if let Some(seconds) = row.duration_seconds {
            write!(out, "{seconds}")?;
        }
        write!(out, ",\"{}\",\"{}\"\r\n", row.video_id.replace('"', "\"\""), row.url.replace('"', "\"\""))?;
    }
    Ok(())
}

/// Whether a spreadsheet would read the cell as a formula (`=SUM(…)`, `+1`, `-2`, `@x`, or
/// one after a tab or line break). A `'` before it keeps it text. The video id and link
/// stay as they are: an id can start with `-`, but holds only letters, digits, `-` and `_`.
fn formula_like(cell: &str) -> bool {
    cell.starts_with(['=', '+', '-', '@', '\t', '\r', '\n'])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Link;

    #[test]
    fn csv_preserves_unicode_quotes_commas_and_line_breaks() {
        let tracks = [Track {
            id: "abc".into(),
            title: "Tokyo, \"live\"\nEncore".into(),
            artists: ["Bjork", "Sigur Ros"].map(|name| Link { name: name.into(), id: None }).to_vec(),
            duration: Some(125),
            ..Track::default()
        }];
        let mut bytes = Vec::new();
        write_csv(&mut bytes, &tracks).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            concat!(
                "\u{feff}position,title,artists,album,durationSeconds,videoId,url\r\n",
                "1,\"Tokyo, \"\"live\"\"\nEncore\",\"Bjork, Sigur Ros\",\"\",125,\"abc\",",
                "\"https://music.youtube.com/watch?v=abc\"\r\n"
            )
        );
    }

    #[test]
    fn csv_keeps_formulas_as_text() {
        let tracks = [Track {
            id: "-x".into(),
            title: "=HYPERLINK(\"http://x\")".into(),
            artists: ["+1", "Plain"].map(|name| Link { name: name.into(), id: None }).to_vec(),
            album: Some(Link { name: "@me".into(), id: None }),
            ..Track::default()
        }];
        let mut bytes = Vec::new();
        write_csv(&mut bytes, &tracks).unwrap();
        let csv = String::from_utf8(bytes).unwrap();
        assert_eq!(
            csv.lines().nth(1).unwrap(),
            "1,\"'=HYPERLINK(\"\"http://x\"\")\",\"'+1, Plain\",\"'@me\",,\"-x\",\"https://music.youtube.com/watch?v=-x\""
        );
        assert!(!formula_like("Song - Remix") && formula_like("-2") && formula_like("\tx") && formula_like("\n=1"));
    }

    #[test]
    fn rows_keep_every_position_and_repeated_video_in_a_long_list() {
        let tracks: Vec<_> = (0..250).map(|i| Track { id: (i % 7).to_string(), ..Track::default() }).collect();
        let exported = serde_json::to_value(rows(&tracks).collect::<Vec<_>>()).unwrap();
        let exported = exported.as_array().unwrap();
        assert_eq!(exported.len(), 250);
        for (index, row) in exported.iter().enumerate() {
            assert_eq!(row["position"], index + 1);
            assert_eq!(row["videoId"], (index % 7).to_string());
            assert!(row["durationSeconds"].is_null());
        }
    }
}
