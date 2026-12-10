//! Save a playlist's track metadata in its original order.

use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::backend::Collection;
use crate::model::Track;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Format {
    Csv,
    Json,
}

impl Format {
    pub(crate) fn pick_path(self, title: &str) -> anyhow::Result<Option<PathBuf>> {
        let (label, extension) = match self {
            Self::Csv => ("CSV", "csv"),
            Self::Json => ("JSON", "json"),
        };
        let name = crate::downloads::safe_name(title, 100);
        let name = if name.is_empty() { crate::tr!("transfer-playlist") } else { &name };
        let path = crate::ui::picking(|| rfd::FileDialog::new()
            .set_title(crate::tr!("dialog-export-playlist"))
            .add_filter(label, &[extension])
            .set_file_name(format!("{name}.{extension}"))
            .save_file());
        if let Some(path) = &path {
            // Validate the name from the picker so its overwrite confirmation stays valid.
            anyhow::ensure!(
                path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case(extension)),
                crate::tr!("dialog-export-extension", extension = extension)
            );
        }
        Ok(path)
    }

    pub(crate) fn save(self, path: &Path, playlist: &Collection) -> anyhow::Result<()> {
        // Keep the old file if encoding or writing the export fails.
        let temp = path.with_file_name(format!(".ytm-export-{}.tmp", uuid::Uuid::new_v4()));
        let mut out = BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?);
        let result = (|| {
            match self {
                Self::Csv => write_csv(&mut out, &playlist.tracks)?,
                Self::Json => serde_json::to_writer_pretty(&mut out, &Playlist::from(playlist))?,
            }
            out.flush()?;
            drop(out);
            std::fs::rename(&temp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }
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
            write!(out, ",\"{}\"", field.replace('"', "\"\""))?;
        }
        write!(out, ",")?;
        if let Some(seconds) = row.duration_seconds {
            write!(out, "{seconds}")?;
        }
        write!(out, ",\"{}\",\"{}\"\r\n", row.video_id.replace('"', "\"\""), row.url.replace('"', "\"\""))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Link;

    #[test]
    fn csv_preserves_unicode_quotes_commas_and_line_breaks() {
        let tracks = [Track {
            id: "abc".into(),
            title: "東京, \"live\"\nEncore".into(),
            artists: ["Björk", "Sigur Rós"].map(|name| Link { name: name.into(), id: None }).to_vec(),
            duration: Some(125),
            ..Track::default()
        }];
        let mut bytes = Vec::new();
        write_csv(&mut bytes, &tracks).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            concat!(
                "\u{feff}position,title,artists,album,durationSeconds,videoId,url\r\n",
                "1,\"東京, \"\"live\"\"\nEncore\",\"Björk, Sigur Rós\",\"\",125,\"abc\",",
                "\"https://music.youtube.com/watch?v=abc\"\r\n"
            )
        );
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
