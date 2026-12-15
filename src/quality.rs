//! What the playing song's audio is: its codec, bitrate and sample rate, and where it
//! came from, for Song info and the pill on Now Playing.

/// The audio codec of a stream or file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Opus,
    Aac,
    Mp3,
    Unknown,
}

impl Codec {
    /// By a file's extension (or a URL's path), for files that don't say otherwise.
    pub fn from_ext(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "opus" | "ogg" | "oga" | "webm" | "weba" => Codec::Opus,
            "m4a" | "mp4" | "aac" | "m4b" => Codec::Aac,
            "mp3" => Codec::Mp3,
            _ => Codec::Unknown,
        }
    }

    /// The extension at the end of `url`'s path, before any query.
    pub fn from_url(url: &str) -> Self {
        let path = url.split(['?', '#']).next().unwrap_or_default();
        let name = path.rsplit('/').next().unwrap_or_default();
        name.rsplit_once('.').map_or(Codec::Unknown, |(_, ext)| Self::from_ext(ext))
    }

    /// Codec names are the same in every language.
    fn name(self) -> Option<&'static str> {
        match self {
            Codec::Opus => Some("Opus"),
            Codec::Aac => Some("AAC"),
            Codec::Mp3 => Some("MP3"),
            Codec::Unknown => None,
        }
    }
}

/// Where the playing audio came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// YouTube Music's stream.
    Stream,
    /// The stream a Premium account gets (the web player's).
    Premium,
    /// A downloaded file, with its extension.
    Downloaded { ext: String },
    /// A podcast episode's own file, from its RSS feed.
    Podcast,
    /// A stream kept on disk when it last played (Settings › Storage), and whether it was
    /// Premium's.
    Cached { premium: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamInfo {
    pub codec: Codec,
    /// YouTube's format number, where the stream is one of YouTube's.
    pub itag: Option<u32>,
    /// Average bitrate.
    pub kbps: Option<u32>,
    /// The decoder's own rate, before any resampling for the output device. Only known
    /// once it plays.
    pub sample_rate: Option<u32>,
    pub origin: Origin,
}

/// The average bitrate of `bytes` over `duration_ms`, else `fallback_bps` (what the
/// stream's metadata says). `None` where neither is known.
pub fn kbps(bytes: u64, duration_ms: u64, fallback_bps: Option<u64>) -> Option<u32> {
    let avg = (bytes > 0 && duration_ms > 0).then(|| (bytes * 8 + duration_ms / 2) / duration_ms);
    avg.or_else(|| fallback_bps.map(|b| (b + 500) / 1000)).filter(|&k| k > 0).map(|k| k.min(u32::MAX as u64) as u32)
}

impl StreamInfo {
    pub fn new(codec: Codec, itag: Option<u32>, kbps: Option<u32>, origin: Origin) -> Self {
        Self { codec, itag, kbps: kbps.filter(|&k| k > 0), sample_rate: None, origin }
    }

    /// A downloaded file's: by its extension, with its average bitrate over `duration_ms`.
    /// Where that's not known (a file found in the folder), its header says.
    pub fn downloaded(ext: &str, data: &[u8], duration_ms: u64) -> Self {
        let ext = ext.to_ascii_lowercase();
        let duration_ms = if duration_ms > 0 { duration_ms } else { header_duration_ms(data).unwrap_or(0) };
        Self::new(Codec::from_ext(&ext), None, kbps(data.len() as u64, duration_ms, None), Origin::Downloaded { ext })
    }

    /// Codec and bitrate, e.g. "Opus · 130 kbps". `None` when neither is known.
    pub fn short(&self) -> Option<String> {
        join(self.parts(false))
    }

    /// With the sample rate too, e.g. "Opus · 130 kbps · 48 kHz".
    pub fn full(&self) -> Option<String> {
        join(self.parts(true))
    }

    fn parts(&self, rate: bool) -> Vec<String> {
        let mut out: Vec<String> = self.codec.name().map(str::to_owned).into_iter().collect();
        out.extend(self.kbps.filter(|&k| k > 0).map(|k| crate::tr!("ui-audio-kbps", kbps = k)));
        if rate {
            out.extend(self.sample_rate.filter(|&r| r > 0).map(|r| crate::tr!("ui-audio-khz", khz = khz(r))));
        }
        out
    }

    /// Where it came from, in plain words.
    pub fn origin_label(&self) -> String {
        match &self.origin {
            Origin::Stream => crate::tr!("ui-audio-origin-stream").to_owned(),
            Origin::Premium => crate::tr!("ui-audio-origin-premium").to_owned(),
            Origin::Downloaded { ext } => crate::tr!("ui-audio-origin-downloaded", ext = ext.as_str()),
            Origin::Podcast => crate::tr!("ui-audio-origin-podcast").to_owned(),
            Origin::Cached { premium: false } => crate::tr!("ui-audio-origin-cached").to_owned(),
            Origin::Cached { premium: true } => crate::tr!("ui-audio-origin-cached-premium").to_owned(),
        }
    }
}

fn join(parts: Vec<String>) -> Option<String> {
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// 48000 → "48", 44100 → "44.1".
fn khz(rate: u32) -> String {
    format!("{}", rate as f64 / 1000.0)
}

/// A file's length by its header alone: MP4's or Ogg's, which say it without reading
/// the audio.
fn header_duration_ms(data: &[u8]) -> Option<u64> {
    use lofty::prelude::*;
    let probe = lofty::probe::Probe::new(std::io::Cursor::new(data)).guess_file_type().ok()?;
    let ms = probe.read().ok()?.properties().duration().as_millis() as u64;
    (ms > 0).then_some(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_info_reads_codec_bitrate_and_rate() {
        let mut i = StreamInfo::new(Codec::Opus, Some(251), Some(130), Origin::Stream);
        i.sample_rate = Some(48_000);
        assert_eq!(i.short().as_deref(), Some("Opus · 130 kbps"));
        assert_eq!(i.full().as_deref(), Some("Opus · 130 kbps · 48 kHz"));
        i.sample_rate = Some(44_100);
        i.codec = Codec::Aac;
        assert_eq!(i.full().as_deref(), Some("AAC · 130 kbps · 44.1 kHz"));
        assert_eq!(i.origin_label(), "YouTube Music stream");
    }

    #[test]
    fn what_is_not_known_is_left_out_never_zero() {
        let mut i = StreamInfo::new(Codec::Aac, Some(234), None, Origin::Stream);
        assert_eq!(i.full().as_deref(), Some("AAC"));
        i.sample_rate = Some(44_100);
        assert_eq!(i.full().as_deref(), Some("AAC · 44.1 kHz"));
        assert_eq!(StreamInfo::new(Codec::Mp3, None, Some(0), Origin::Podcast).full().as_deref(), Some("MP3"));
        let mut none = StreamInfo::new(Codec::Unknown, None, None, Origin::Podcast);
        assert_eq!(none.short(), None);
        none.sample_rate = Some(0);
        assert_eq!(none.full(), None);
        assert_eq!(none.origin_label(), "Podcast");
    }

    #[test]
    fn average_bitrate_comes_before_the_metadata_one() {
        // 3 min of 130 kbps: 2_925_000 bytes.
        assert_eq!(kbps(2_925_000, 180_000, Some(160_000)), Some(130));
        assert_eq!(kbps(0, 180_000, Some(160_123)), Some(160));
        assert_eq!(kbps(2_925_000, 0, Some(128_000)), Some(128));
        assert_eq!(kbps(0, 0, None), None);
        assert_eq!(kbps(0, 0, Some(0)), None);
    }

    #[test]
    fn origins_read_in_plain_words() {
        assert_eq!(StreamInfo::new(Codec::Opus, Some(774), Some(256), Origin::Premium).origin_label(), "Premium stream");
        assert_eq!(StreamInfo::new(Codec::Opus, None, None, Origin::Downloaded { ext: "opus".into() }).origin_label(), "Downloaded (.opus)");
    }

    #[test]
    fn codecs_by_extension_and_url() {
        assert_eq!(Codec::from_ext("M4A"), Codec::Aac);
        assert_eq!(Codec::from_ext("webm"), Codec::Opus);
        assert_eq!(Codec::from_url("https://host/ep/123.mp3?tracking=1"), Codec::Mp3);
        assert_eq!(Codec::from_url("https://host/episode"), Codec::Unknown);
        assert_eq!(Codec::from_url("https://host.example/ep"), Codec::Unknown);
    }

    #[test]
    fn a_downloaded_file_reads_by_its_extension_and_size() {
        let data = vec![0u8; 2_925_000];
        let i = StreamInfo::downloaded("OPUS", &data, 180_000);
        assert_eq!(i, StreamInfo { codec: Codec::Opus, itag: None, kbps: Some(130), sample_rate: None, origin: Origin::Downloaded { ext: "opus".into() } });
        // No length known, nor a header to read it from: no bitrate rather than a wrong one.
        let i = StreamInfo::downloaded("m4a", &data, 0);
        assert_eq!((i.codec, i.kbps), (Codec::Aac, None));
    }

    #[test]
    fn a_downloaded_file_without_a_length_reads_it_from_its_header() {
        // A real Opus file: 1.01 s, as the app saves it.
        let ogg = crate::opus::webm_to_ogg(include_bytes!("testdata/opus.webm")).unwrap();
        let i = StreamInfo::downloaded("opus", &ogg, 0);
        assert_eq!(i.codec, Codec::Opus);
        let expect = kbps(ogg.len() as u64, 1_010, None);
        assert!(i.kbps.is_some() && i.kbps.unwrap().abs_diff(expect.unwrap()) <= 2, "{:?} vs {expect:?}", i.kbps);
    }
}
