use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lofty::flac::FlacFile;
use lofty::file::AudioFile as _;
use lofty::prelude::*;
use sha2::{Digest, Sha256};

pub mod library;

use crate::model::{Link, Thumb, Track};
use crate::stream::info::{Bitrate, Codec, Origin, StreamInfo};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub bit_depth: u8,
    pub channels: u8,
    pub tagged_title: bool,
    #[serde(default)]
    pub album_artist: Option<String>,
    #[serde(default)]
    pub disc: Option<u32>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replay_gain: Option<ReplayGain>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct ReplayGain {
    track: Option<f32>,
    album: Option<f32>,
}

impl ReplayGain {
    fn read(value: &str) -> Option<f32> {
        let text = value.trim();
        let number = text.strip_suffix("dB").or_else(|| text.strip_suffix("db")).or_else(|| text.strip_suffix("DB")).unwrap_or(text);
        number.trim().parse::<f32>().ok().filter(|v| v.is_finite())
    }

    fn loudness_db(&self) -> Option<f32> {
        // ReplayGain 2.0's gain is -18 LUFS minus the measured loudness.
        // The normalizer stores measured loudness minus -14 LUFS.
        // https://wiki.hydrogenaudio.org/index.php?title=ReplayGain_2.0_specification
        self.track.or(self.album).map(|gain| -4.0 - gain)
    }
}

impl AudioFile {
    pub fn name(&self) -> String {
        name(&self.path)
    }

    pub fn unchanged(&self, meta: &Metadata) -> bool {
        meta.is_file() && meta.len() == self.size && meta.modified().ok() == Some(self.modified)
    }

    pub fn info(&self) -> StreamInfo {
        StreamInfo {
            codec: Codec::Flac,
            bitrate: Bitrate::from_size(self.size, self.duration_ms),
            sample_rate: Some(self.sample_rate),
            channels: Some(self.channels.into()),
            bit_depth: Some(self.bit_depth),
            replay_gain: self.loudness_db().is_some(),
            origin: Origin::Local,
            ..Default::default()
        }
    }

    pub fn loudness_db(&self) -> Option<f32> {
        self.replay_gain.as_ref().and_then(ReplayGain::loudness_db)
    }

    pub fn has_replay_gain_metadata(&self) -> bool {
        self.replay_gain.is_some()
    }
}

fn name(path: &Path) -> String {
    path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn is_flac(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("flac"))
}

pub fn file_error(path: &Path, error: &std::io::Error) -> String {
    let name = name(path);
    if error.kind() == std::io::ErrorKind::NotFound {
        crate::tr!("local-file-missing-name", name = name)
    } else {
        crate::tr!("local-file-read-error", name = name)
    }
}

pub fn changed(file: &AudioFile) -> String {
    crate::tr!("local-file-changed", name = file.name())
}

pub fn id(path: &Path) -> String {
    format!("local:{:x}", Sha256::digest(path.as_os_str().as_encoded_bytes()))
}

pub fn is_id(id: &str) -> bool {
    id.starts_with("local:")
}

#[cfg(test)]
fn read(path: &Path) -> anyhow::Result<Track> {
    read_metadata(path, None)
}

pub fn read_with_cover(path: &Path, data: &Path) -> anyhow::Result<Track> {
    read_metadata(path, Some(data))
}

const COVER_URI: &str = "local-cover://";

pub fn is_cover(uri: &str) -> bool {
    uri.starts_with(COVER_URI)
}

pub fn cover_path(data: &Path, uri: &str) -> Option<PathBuf> {
    let key = uri.strip_prefix(COVER_URI)?;
    (key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| data.join("thumbs").join("local").join(key).with_extension("jpg"))
}

fn cache_cover(data: &Path, picture: &lofty::picture::Picture) -> anyhow::Result<Thumb> {
    let url = format!("{COVER_URI}{:x}", Sha256::digest(picture.data()));
    let path = cover_path(data, &url).unwrap();
    if !path.is_file() {
        let jpeg = crate::art::playlist_cover(picture.data())?;
        fs::create_dir_all(path.parent().unwrap())?;
        let temp = path.with_extension("jpg.tmp");
        static WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _write = WRITE.lock().unwrap();
        if !path.is_file() {
            fs::write(&temp, jpeg)?;
            fs::rename(temp, &path)?;
        }
    }
    Ok(Thumb { url, width: 1200, height: 1200 })
}

/// `path` without the `\\?\` prefix `canonicalize` gives it on Windows: Explorer doesn't
/// take that form, and it reads as noise where a path is shown.
pub fn plain(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(relative) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{relative}"));
        }
        if let Some(drive) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(drive);
        }
    }
    path.to_owned()
}

pub fn show_file(path: &Path) {
    crate::downloads::show_file(&plain(path));
}

fn read_metadata(path: &Path, data: Option<&Path>) -> anyhow::Result<Track> {
    let canonical = fs::canonicalize(path).map_err(|e| anyhow::anyhow!(file_error(path, &e)))?;
    let mut file = fs::File::open(&canonical).map_err(|e| anyhow::anyhow!(file_error(path, &e)))?;
    let meta = file.metadata().map_err(|e| anyhow::anyhow!(file_error(path, &e)))?;
    let options = lofty::config::ParseOptions::new().read_cover_art(data.is_some());
    let flac = FlacFile::read_from(&mut file, options)
        .map_err(|_| anyhow::anyhow!(crate::tr!("local-file-invalid", name = name(path))))?;
    let props = flac.properties();
    let local = AudioFile {
        size: meta.len(),
        modified: meta.modified().map_err(|e| anyhow::anyhow!(file_error(path, &e)))?,
        duration_ms: props.duration().as_millis() as u64,
        sample_rate: props.sample_rate(),
        bit_depth: props.bit_depth(),
        channels: props.channels(),
        tagged_title: false,
        album_artist: None,
        disc: None,
        year: None,
        replay_gain: None,
        path: canonical,
    };
    if !fs::metadata(&local.path).is_ok_and(|m| local.unchanged(&m)) {
        anyhow::bail!(changed(&local));
    }
    let tagged: lofty::file::TaggedFile = flac.into();
    let tag = tagged.primary_tag();
    let title = tag.and_then(Accessor::title).filter(|s| !s.trim().is_empty());
    let text = |key| tag.and_then(|t| t.get_string(key)).filter(|s| !s.trim().is_empty());
    let link = |name: &str| Link { name: name.trim().to_owned(), id: None };
    let artists = tag.into_iter().flat_map(|t| t.get_strings(ItemKey::TrackArtist))
        .filter(|s| !s.trim().is_empty()).map(link).collect();
    let thumbs = data.and_then(|dir| {
        let pictures = tag?.pictures();
        let picture = pictures.iter().find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront).or(pictures.first())?;
        cache_cover(dir, picture).map_err(|_| log::warn!("local cover for {} could not be cached", local.name())).ok()
    }).into_iter().collect();
    Ok(Track {
        thumbs,
        id: id(&local.path),
        title: title.as_deref().map_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), |s| s.trim().to_owned()),
        artists,
        album: text(ItemKey::AlbumTitle).map(link),
        track_nr: tag.and_then(Accessor::track).and_then(|n| n.try_into().ok()),
        duration: u32::try_from(local.duration_ms.div_ceil(1000)).ok(),
        local: Some(Box::new(AudioFile {
            tagged_title: title.is_some(),
            album_artist: text(ItemKey::AlbumArtist).map(str::to_owned),
            disc: tag.and_then(Accessor::disk),
            year: tag.and_then(Accessor::date).map(|date| date.year.into()),
            replay_gain: Some(ReplayGain {
                track: text(ItemKey::ReplayGainTrackGain).and_then(ReplayGain::read),
                album: text(ItemKey::ReplayGainAlbumGain).and_then(ReplayGain::read),
            }),
            ..local
        })),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;
    use rodio::Source;
    use super::*;

    // ffmpeg -f lavfi -i "sine=f=997:r=44100:d=0.25" -ac 2 -c:a flac -sample_fmt s16 src/testdata/local-16-44100.flac
    // ffmpeg -f lavfi -i "aevalsrc=0.5*sin(2*PI*997*t):s=96000:d=0.25" -ac 2 -c:a flac -sample_fmt s32 -bits_per_raw_sample 24 src/testdata/local-24-96000.flac
    const FIXTURES: [(&str, u32, u8); 2] = [
        ("local-16-44100.flac", 44_100, 16),
        ("local-24-96000.flac", 96_000, 24),
    ];

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata").join(name)
    }

    fn with_decoder(track: &Track, run: impl FnOnce(crate::stream::TrackDecoder)) {
        let file = track.local.as_deref().unwrap().clone();
        let shared = crate::stream::Shared::local(&track.id, &file);
        let reader = shared.clone();
        let worker = std::thread::spawn(move || {
            crate::stream::read_local(crate::stream::Media::Local(file.path.clone()), &file, &reader);
        });
        let decoder = crate::stream::decoder(Arc::clone(&shared), true).unwrap();
        run(decoder);
        shared.cancel();
        worker.join().unwrap();
    }

    #[test]
    fn flac_reads_real_source_properties_and_seeks_to_the_same_pcm() {
        for (name, rate, bits) in FIXTURES {
            let track = read(&fixture(name)).unwrap();
            let f = track.local.as_deref().unwrap();
            assert_eq!((f.sample_rate, f.bit_depth, f.channels, f.duration_ms), (rate, bits, 2, 250));
            let mut reference = Vec::new();
            with_decoder(&track, |mut d| {
                reference.extend(d.by_ref());
                assert_eq!(reference.len(), rate as usize / 4 * 2);
            });
            with_decoder(&track, |mut d| {
                d.try_seek(Duration::from_millis(125)).unwrap();
                let after = d.take(512).collect::<Vec<_>>();
                assert_eq!(after, reference[rate as usize / 8 * 2..][..512]);
            });
        }
    }

    #[test]
    fn a_plain_path_has_no_verbatim_prefix() {
        let here = fixture(FIXTURES[0].0);
        let canonical = fs::canonicalize(&here).unwrap();
        let shown = plain(&canonical);
        assert!(!shown.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(fs::canonicalize(&shown).unwrap(), canonical);
        #[cfg(windows)]
        {
            assert_eq!(plain(Path::new(r"\\?\C:\Music\a.flac")), PathBuf::from(r"C:\Music\a.flac"));
            assert_eq!(plain(Path::new(r"\\?\UNC\nas\music\a.flac")), PathBuf::from(r"\\nas\music\a.flac"));
        }
    }

    #[test]
    fn file_identity_and_metadata_survive_session_serialization() {
        let path = fixture(FIXTURES[0].0);
        let track = read(&path).unwrap();
        let again = read(&path.parent().unwrap().join("..").join("testdata").join(FIXTURES[0].0)).unwrap();
        assert_eq!(track.id, again.id);
        assert!(is_id(&track.id));
        assert!(track.youtube_id().is_none());
        let stored = serde_json::to_string(&track).unwrap();
        assert_eq!(serde_json::from_str::<Track>(&stored).unwrap(), track);
    }

    #[test]
    fn replay_gain_converts_from_the_replay_gain_reference_to_the_player_reference() {
        let track = ReplayGain::read(" -6.25 dB ");
        let album = ReplayGain::read("+3.00 dB");
        assert_eq!(ReplayGain { track, album }.loudness_db(), Some(2.25));
        assert_eq!(ReplayGain { track: None, album }.loudness_db(), Some(-7.0));
        assert_eq!(ReplayGain::read("NaN dB"), None);
        assert_eq!(ReplayGain::read("infinite"), None);
    }

    #[test]
    fn a_local_reader_rejects_a_size_change_during_playback() {
        use std::io::Read;
        let path = std::env::temp_dir().join(format!("ytm-local-changed-{}.flac", std::process::id()));
        fs::copy(fixture(FIXTURES[0].0), &path).unwrap();
        let track = read(&path).unwrap();
        let file = track.local.unwrap();
        let shared = crate::stream::Shared::local(&track.id, &file);
        let worker_buffer = shared.clone();
        let size = file.size;
        let worker = std::thread::spawn(move || {
            crate::stream::read_local(crate::stream::Media::Local(file.path.clone()), &file, &worker_buffer);
        });
        let mut reader = crate::stream::StreamReader::new(shared.clone());
        let mut marker = [0; 4];
        reader.read_exact(&mut marker).unwrap();
        assert_eq!(&marker, b"fLaC");
        fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(size + 1).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while shared.failure().is_none() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(shared.failure().is_some());
        assert!(reader.read_exact(&mut marker).is_err());
        drop(reader);
        worker.join().unwrap();
        fs::remove_file(path).unwrap();
    }
}
