//! What the playing song's audio is: its codec, bitrate (or, for one that keeps every
//! sample, its bit depth) and sample rate, and where it came from, for Song info and the
//! pill on Now Playing.

/// The audio codec of a stream or file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Opus,
    Aac,
    Mp3,
    Flac,
    /// Apple Lossless, in an MP4.
    Alac,
    /// PCM as it is, in a WAV.
    Wav,
    Unknown,
}

impl Codec {
    /// By a file's extension (or a URL's path), for files whose bytes aren't there to say
    /// (`content`). An .m4a or .mp4 counts as AAC: which of AAC and ALAC it holds, only
    /// the file tells.
    pub fn from_ext(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "opus" | "ogg" | "oga" | "webm" | "weba" => Codec::Opus,
            "flac" => Codec::Flac,
            "wav" | "wave" => Codec::Wav,
            "alac" => Codec::Alac,
            "m4a" | "mp4" | "aac" | "m4b" => Codec::Aac,
            "mp3" => Codec::Mp3,
            _ => Codec::Unknown,
        }
    }

    /// Whether it keeps every sample: then it's the bit depth and the sample rate that say
    /// how good it is, and a bitrate says nothing.
    pub fn lossless(self) -> bool {
        matches!(self, Codec::Flac | Codec::Alac | Codec::Wav)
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
            Codec::Flac => Some("FLAC"),
            Codec::Alac => Some("ALAC"),
            Codec::Wav => Some("WAV"),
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
    /// One of the user's own sources, by the name it gave itself.
    Source { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamInfo {
    pub codec: Codec,
    /// YouTube's format number, where the stream is one of YouTube's.
    pub itag: Option<u32>,
    /// Average bitrate.
    pub kbps: Option<u32>,
    /// Bits a sample, where the file itself says (FLAC, ALAC, a WAV of whole-number
    /// samples): never by what anything else says of it.
    pub bit_depth: Option<u32>,
    /// The decoder's own rate, before any resampling for the output device. Only known
    /// once it plays, except where the file was read beforehand (one that keeps every
    /// sample, whose rate the pill shows).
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
        Self { codec, itag, kbps: kbps.filter(|&k| k > 0), bit_depth: None, sample_rate: None, origin }
    }

    /// A downloaded file's: what it is by what's in it (`content`: an .m4a may hold ALAC,
    /// an .ogg something other than Opus), by its extension only where its bytes don't
    /// say, with its average bitrate over `duration_ms`. Where that's not known (a file
    /// found in the folder), its header says. One that keeps every sample says its bit
    /// depth and sample rate too.
    pub fn downloaded(ext: &str, data: &[u8], duration_ms: u64) -> Self {
        let ext = ext.to_ascii_lowercase();
        let read = content(data);
        let duration_ms = if duration_ms > 0 { duration_ms } else { read.as_ref().map_or(0, |c| c.duration_ms) };
        let codec = read.as_ref().map_or_else(|| Codec::from_ext(&ext), |c| c.codec);
        let mut info = Self::new(codec, None, kbps(data.len() as u64, duration_ms, None), Origin::Downloaded { ext });
        if let Some(c) = read.filter(|c| c.codec.lossless()) {
            (info.bit_depth, info.sample_rate) = (c.bit_depth, c.sample_rate);
        }
        info
    }

    /// The pill's text. Codec and bitrate, e.g. "Opus · 130 kbps"; for a codec that keeps
    /// every sample, its bit depth and sample rate instead, e.g. "FLAC · 24-bit · 96 kHz".
    /// `None` when nothing of it is known.
    pub fn short(&self) -> Option<String> {
        join(self.parts(false))
    }

    /// With the sample rate in any case, e.g. "Opus · 130 kbps · 48 kHz".
    pub fn full(&self) -> Option<String> {
        join(self.parts(true))
    }

    /// A bit depth is never shown for a codec that doesn't keep every sample (it has
    /// none), nor a bitrate for one that does (it says nothing of it).
    fn parts(&self, rate: bool) -> Vec<String> {
        let lossless = self.codec.lossless();
        let mut out: Vec<String> = self.codec.name().map(str::to_owned).into_iter().collect();
        if lossless {
            out.extend(self.bit_depth.filter(|&b| b > 0).map(|b| crate::tr!("ui-audio-bits", bits = b)));
        } else {
            out.extend(self.kbps.filter(|&k| k > 0).map(|k| crate::tr!("ui-audio-kbps", kbps = k)));
        }
        if rate || lossless {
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
            Origin::Source { name } => crate::tr!("ui-audio-origin-source", name = name.as_str()),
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

/// What a file says of itself.
struct Content {
    codec: Codec,
    /// Bits a sample, for a codec that keeps every one of them as a whole number.
    bit_depth: Option<u32>,
    sample_rate: Option<u32>,
    /// 0 where its header doesn't say.
    duration_ms: u64,
}

/// What a file is, by its header alone and never by its name: `None` for one that isn't
/// a kind of audio file known here. A kind that is, holding a codec that isn't (Vorbis
/// in an Ogg or a WebM), is `Codec::Unknown`, not what its extension would have meant.
fn content(data: &[u8]) -> Option<Content> {
    use lofty::config::ParseOptions;
    use lofty::file::{AudioFile, FileType};
    let unknown = Content { codec: Codec::Unknown, bit_depth: None, sample_rate: None, duration_ms: 0 };
    // WebM: Opus where its track says so, in the track list at its start.
    if data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        let opus = data[..data.len().min(64 * 1024)].windows(6).any(|w| w == b"A_OPUS");
        return Some(Content { codec: if opus { Codec::Opus } else { Codec::Unknown }, ..unknown });
    }
    if data.starts_with(b"OggS") {
        // The first packet of the Ogg says what's in it: for FLAC, its marker, then the
        // stream's own header 17 bytes in (the rate in 20 bits, the channels in 3, the
        // bit depth less one in 5, and how many samples there are in 36).
        let packet = data.get(27 + *data.get(26)? as usize..)?;
        if packet.starts_with(b"\x7fFLAC") {
            let said = u64::from_be_bytes(packet.get(27..35)?.try_into().ok()?);
            let (rate, bits, samples) = ((said >> 44) as u32, ((said >> 36) & 0x1f) as u32 + 1, said & 0xf_ffff_ffff);
            return Some(Content { codec: Codec::Flac, bit_depth: Some(bits), sample_rate: Some(rate).filter(|&r| r > 0), duration_ms: if rate > 0 { samples * 1000 / rate as u64 } else { 0 } });
        }
    }
    // Only the audio's own header is wanted: no tags, no pictures.
    let options = ParseOptions::new().read_tags(false).read_cover_art(false);
    let probe = lofty::probe::Probe::new(std::io::Cursor::new(data)).options(options).guess_file_type().ok()?;
    let kind = probe.file_type()?;
    if kind == FileType::Mp4 {
        use lofty::mp4::{Mp4Codec, Mp4File};
        let file = Mp4File::read_from(&mut std::io::Cursor::new(data), options).ok()?;
        let p = file.properties();
        let codec = match p.codec() {
            Some(Mp4Codec::AAC) => Codec::Aac,
            Some(Mp4Codec::ALAC) => Codec::Alac,
            Some(Mp4Codec::MP3) => Codec::Mp3,
            Some(Mp4Codec::FLAC) => Codec::Flac,
            _ => Codec::Unknown,
        };
        return Some(Content { codec, bit_depth: p.bit_depth().map(u32::from).filter(|_| codec.lossless()), sample_rate: p.sample_rate().filter(|&r| r > 0), duration_ms: p.duration().as_millis() as u64 });
    }
    let codec = match kind {
        FileType::Opus => Codec::Opus,
        FileType::Flac => Codec::Flac,
        FileType::Mpeg => Codec::Mp3,
        FileType::Aac => Codec::Aac,
        FileType::Wav => Codec::Wav,
        _ => Codec::Unknown,
    };
    let file = probe.read().ok()?;
    let p = file.properties();
    // A WAV of floating-point samples has no bit depth to speak of: its 32 (or 64) bits
    // aren't 32-bit samples as a "32-bit" file's are.
    let whole = codec.lossless() && !(codec == Codec::Wav && wav_float(data));
    Some(Content { codec, bit_depth: p.bit_depth().map(u32::from).filter(|&b| whole && b > 0), sample_rate: p.sample_rate().filter(|&r| r > 0), duration_ms: p.duration().as_millis() as u64 })
}

/// Whether a WAV's samples are floating-point numbers, by its "fmt " chunk: format 3, or
/// the extended format whose own format is.
fn wav_float(data: &[u8]) -> bool {
    let mut at = 12usize;
    while let Some(head) = data.get(at..at.saturating_add(8)) {
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if &head[..4] == b"fmt " {
            let Some(fmt) = data.get(at + 8..) else { return false };
            return match fmt.get(..2) {
                Some([3, 0]) => true,
                Some([0xfe, 0xff]) => fmt.get(24..26) == Some(&[3, 0]),
                _ => false,
            };
        }
        at = at.saturating_add(8 + len + (len & 1));
    }
    false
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
    fn a_lossless_file_reads_its_bit_depth_and_rate() {
        let from = |codec, bits, rate| {
            let mut i = StreamInfo::new(codec, None, None, Origin::Source { name: "My server".into() });
            (i.bit_depth, i.sample_rate) = (bits, rate);
            i
        };
        let i = from(Codec::Flac, Some(24), Some(96_000));
        assert_eq!(i.short().as_deref(), Some("FLAC · 24-bit · 96 kHz"));
        assert_eq!(i.full().as_deref(), Some("FLAC · 24-bit · 96 kHz"));
        assert_eq!(i.origin_label(), "From My server");
        assert_eq!(from(Codec::Alac, Some(16), Some(44_100)).full().as_deref(), Some("ALAC · 16-bit · 44.1 kHz"));
        assert_eq!(from(Codec::Wav, Some(24), Some(48_000)).full().as_deref(), Some("WAV · 24-bit · 48 kHz"));
        // What the file doesn't say isn't made up: nothing reads as lossless by its name alone.
        assert_eq!(from(Codec::Flac, None, None).full().as_deref(), Some("FLAC"));
        assert_eq!(from(Codec::Flac, Some(0), Some(0)).full().as_deref(), Some("FLAC"));
        assert_eq!(from(Codec::Unknown, None, Some(44_100)).short(), None);
        // A source's lossy file reads as any other does.
        let mut lossy = StreamInfo::new(Codec::Aac, None, Some(256), Origin::Source { name: "My server".into() });
        lossy.sample_rate = Some(44_100);
        assert_eq!(lossy.full().as_deref(), Some("AAC · 256 kbps · 44.1 kHz"));
    }

    /// What it is and how it's kept, to the pill's text and Song info's.
    #[test]
    fn each_format_reads_as_what_it_is() {
        use Codec::*;
        // (what it's in, codec, kbps, bits, rate, the pill, Song info)
        type Row = (&'static str, Codec, Option<u32>, Option<u32>, Option<u32>, Option<&'static str>, Option<&'static str>);
        let table: &[Row] = &[
            ("WebM", Opus, Some(130), None, Some(48_000), Some("Opus · 130 kbps"), Some("Opus · 130 kbps · 48 kHz")),
            ("Ogg", Opus, Some(160), None, None, Some("Opus · 160 kbps"), Some("Opus · 160 kbps")),
            ("MP4", Aac, Some(256), None, Some(44_100), Some("AAC · 256 kbps"), Some("AAC · 256 kbps · 44.1 kHz")),
            ("MP3", Mp3, Some(320), None, Some(44_100), Some("MP3 · 320 kbps"), Some("MP3 · 320 kbps · 44.1 kHz")),
            ("FLAC", Flac, None, Some(16), Some(44_100), Some("FLAC · 16-bit · 44.1 kHz"), Some("FLAC · 16-bit · 44.1 kHz")),
            ("FLAC", Flac, None, Some(24), Some(96_000), Some("FLAC · 24-bit · 96 kHz"), Some("FLAC · 24-bit · 96 kHz")),
            ("FLAC", Flac, None, Some(24), Some(88_200), Some("FLAC · 24-bit · 88.2 kHz"), Some("FLAC · 24-bit · 88.2 kHz")),
            ("FLAC", Flac, None, Some(24), Some(192_000), Some("FLAC · 24-bit · 192 kHz"), Some("FLAC · 24-bit · 192 kHz")),
            ("Ogg", Flac, None, Some(16), Some(48_000), Some("FLAC · 16-bit · 48 kHz"), Some("FLAC · 16-bit · 48 kHz")),
            ("MP4", Alac, None, Some(16), Some(44_100), Some("ALAC · 16-bit · 44.1 kHz"), Some("ALAC · 16-bit · 44.1 kHz")),
            ("MP4", Alac, None, Some(24), Some(48_000), Some("ALAC · 24-bit · 48 kHz"), Some("ALAC · 24-bit · 48 kHz")),
            ("WAV", Wav, None, Some(16), Some(44_100), Some("WAV · 16-bit · 44.1 kHz"), Some("WAV · 16-bit · 44.1 kHz")),
            ("WAV", Wav, None, Some(24), Some(48_000), Some("WAV · 24-bit · 48 kHz"), Some("WAV · 24-bit · 48 kHz")),
            // Floating-point samples: no bit depth is claimed for them.
            ("WAV", Wav, None, None, Some(48_000), Some("WAV · 48 kHz"), Some("WAV · 48 kHz")),
            // One that keeps every sample never shows a bitrate, though its size gives one;
            ("FLAC", Flac, Some(1_411), Some(16), Some(44_100), Some("FLAC · 16-bit · 44.1 kHz"), Some("FLAC · 16-bit · 44.1 kHz")),
            ("WAV", Wav, Some(2_304), None, Some(48_000), Some("WAV · 48 kHz"), Some("WAV · 48 kHz")),
            // one that doesn't never shows a bit depth, whatever said it had one.
            ("MP4", Aac, Some(256), Some(16), Some(44_100), Some("AAC · 256 kbps"), Some("AAC · 256 kbps · 44.1 kHz")),
            ("MP3", Mp3, None, Some(24), Some(48_000), Some("MP3"), Some("MP3 · 48 kHz")),
            // Before it plays, a rate not read from the file yet is left out, not made up.
            ("FLAC", Flac, None, Some(16), None, Some("FLAC · 16-bit"), Some("FLAC · 16-bit")),
            ("FLAC", Flac, None, None, None, Some("FLAC"), Some("FLAC")),
            // A codec there's no name for here (Vorbis) is never called by another's.
            ("Ogg", Unknown, Some(192), None, Some(44_100), Some("192 kbps"), Some("192 kbps · 44.1 kHz")),
            ("Ogg", Unknown, None, None, None, None, None),
        ];
        for &(inside, codec, kbps, bits, rate, pill, full) in table {
            let mut i = StreamInfo::new(codec, None, kbps, Origin::Source { name: "My server".into() });
            (i.bit_depth, i.sample_rate) = (bits, rate);
            assert_eq!(i.short().as_deref(), pill, "{codec:?} in {inside}, {kbps:?} kbps, {bits:?} bits, {rate:?} Hz");
            assert_eq!(i.full().as_deref(), full, "{codec:?} in {inside}, {kbps:?} kbps, {bits:?} bits, {rate:?} Hz");
        }
    }

    /// A mono WAV, a tenth of a second of silence: `format` 1 for whole-number samples, 3
    /// for floating-point ones, `extended` for the long form of its header.
    fn wav(format: u16, bits: u16, rate: u32, extended: bool) -> Vec<u8> {
        let frame = bits / 8;
        let data = vec![0u8; (rate / 10) as usize * frame as usize];
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&(if extended { 0xfffe } else { format }).to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * frame as u32).to_le_bytes());
        fmt.extend_from_slice(&frame.to_le_bytes());
        fmt.extend_from_slice(&bits.to_le_bytes());
        if extended {
            fmt.extend_from_slice(&22u16.to_le_bytes());
            fmt.extend_from_slice(&bits.to_le_bytes());
            fmt.extend_from_slice(&4u32.to_le_bytes());
            fmt.extend_from_slice(&format.to_le_bytes());
            fmt.extend_from_slice(&[0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(20 + fmt.len() as u32 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        out.extend_from_slice(&fmt);
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        out
    }

    /// A saved file reads as what's in it, whatever it's called.
    #[test]
    fn a_file_is_told_by_what_is_in_it_not_by_its_name() {
        let pill = |ext: &str, data: &[u8]| StreamInfo::downloaded(ext, data, 0).short();
        let flac = include_bytes!("testdata/ramp-16-44.flac");
        for ext in ["flac", "m4a", "mp3", "opus", ""] {
            assert_eq!(pill(ext, flac).as_deref(), Some("FLAC · 16-bit · 44.1 kHz"), ".{ext}");
        }
        assert_eq!(pill("flac", include_bytes!("testdata/ramp-24-96.flac")).as_deref(), Some("FLAC · 24-bit · 96 kHz"));
        // Apple Lossless in an .m4a isn't AAC.
        for ext in ["m4a", "mp4", "alac"] {
            assert_eq!(pill(ext, include_bytes!("testdata/ramp-24-48.m4a")).as_deref(), Some("ALAC · 24-bit · 48 kHz"), ".{ext}");
        }
        // FLAC in an Ogg isn't Opus; nor is Vorbis, in an Ogg or a WebM, which has no name here.
        assert_eq!(pill("ogg", include_bytes!("testdata/flac-16-44.oga")).as_deref(), Some("FLAC · 16-bit · 44.1 kHz"));
        for (ext, vorbis) in [("ogg", &include_bytes!("testdata/vorbis.ogg")[..]), ("opus", include_bytes!("testdata/vorbis.ogg")), ("webm", include_bytes!("testdata/vorbis.webm"))] {
            let i = StreamInfo::downloaded(ext, vorbis, 200);
            assert_eq!(i.codec, Codec::Unknown, ".{ext}");
            assert!(!i.full().unwrap_or_default().contains("Opus"), ".{ext}: {:?}", i.full());
            assert_eq!(i.bit_depth, None);
        }
        // Opus is, in either.
        let webm = include_bytes!("testdata/opus.webm");
        assert_eq!(StreamInfo::downloaded("webm", webm, 1_010).codec, Codec::Opus);
        assert_eq!(StreamInfo::downloaded("m4a", &crate::opus::webm_to_ogg(webm).unwrap(), 1_010).codec, Codec::Opus);
        // A WAV of whole-number samples says how many bits each has;
        assert_eq!(pill("wav", &wav(1, 16, 44_100, false)).as_deref(), Some("WAV · 16-bit · 44.1 kHz"));
        assert_eq!(pill("wav", &wav(1, 24, 48_000, false)).as_deref(), Some("WAV · 24-bit · 48 kHz"));
        assert_eq!(pill("wav", &wav(1, 24, 96_000, true)).as_deref(), Some("WAV · 24-bit · 96 kHz"));
        assert_eq!(pill("wav", &wav(1, 32, 48_000, false)).as_deref(), Some("WAV · 32-bit · 48 kHz"));
        // one of floating-point samples doesn't pass its 32 bits off as that.
        assert_eq!(pill("wav", &wav(3, 32, 48_000, false)).as_deref(), Some("WAV · 48 kHz"));
        assert_eq!(pill("wav", &wav(3, 32, 48_000, true)).as_deref(), Some("WAV · 48 kHz"));
        assert_eq!(pill("wav", &wav(3, 64, 96_000, false)).as_deref(), Some("WAV · 96 kHz"));
        // What isn't audio at all goes by its name, as before.
        assert_eq!(StreamInfo::downloaded("m4a", b"not audio", 0).codec, Codec::Aac);
        assert_eq!(StreamInfo::downloaded("flac", &[0; 64], 0).codec, Codec::Flac);
    }

    #[test]
    fn codecs_by_extension_and_url() {
        assert_eq!(Codec::from_ext("M4A"), Codec::Aac);
        assert_eq!(Codec::from_ext("webm"), Codec::Opus);
        assert_eq!([Codec::from_ext("flac"), Codec::from_ext("FLAC")], [Codec::Flac; 2]);
        assert_eq!([Codec::from_ext("wav"), Codec::from_ext("Wave")], [Codec::Wav; 2]);
        assert_eq!(Codec::from_ext("alac"), Codec::Alac);
        assert_eq!(Codec::from_url("https://example.com/a/song.flac?token=1"), Codec::Flac);
        assert!(Codec::Flac.lossless() && Codec::Alac.lossless() && Codec::Wav.lossless());
        assert!(![Codec::Opus, Codec::Aac, Codec::Mp3, Codec::Unknown].iter().any(|c| c.lossless()));
        assert_eq!(Codec::from_url("https://host/ep/123.mp3?tracking=1"), Codec::Mp3);
        assert_eq!(Codec::from_url("https://host/episode"), Codec::Unknown);
        assert_eq!(Codec::from_url("https://host.example/ep"), Codec::Unknown);
    }

    #[test]
    fn a_downloaded_file_reads_by_its_extension_and_size() {
        let data = vec![0u8; 2_925_000];
        let i = StreamInfo::downloaded("OPUS", &data, 180_000);
        assert_eq!(i, StreamInfo { codec: Codec::Opus, itag: None, kbps: Some(130), bit_depth: None, sample_rate: None, origin: Origin::Downloaded { ext: "opus".into() } });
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
