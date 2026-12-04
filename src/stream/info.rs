use crate::backend::Source;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Codec {
    Opus,
    AacLc,
    Mp3,
    Flac,
    #[default]
    Unknown,
}

impl Codec {
    pub fn from_format(itag: Option<u64>, mime: &str) -> Self {
        let mime = mime.to_ascii_lowercase();
        let has_codec = |name| mime.split(|c: char| !c.is_ascii_alphanumeric() && c != '.').any(|part| part == name);
        if matches!(itag, Some(251 | 774)) || has_codec("opus") {
            Self::Opus
        } else if matches!(itag, Some(140 | 141 | 234)) || has_codec("mp4a.40.2") {
            Self::AacLc
        } else if mime == "mp3" || mime.split(';').next() == Some("audio/mpeg") {
            Self::Mp3
        } else {
            Self::Unknown
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bitrate {
    Average(u32),
    Estimated(u32),
    #[default]
    Unknown,
}

impl Bitrate {
    pub fn from_size(bytes: u64, duration_ms: u64) -> Self {
        (u128::from(bytes) * 8_000).checked_div(u128::from(duration_ms))
            .and_then(|bps| u32::try_from(bps).ok())
            .filter(|&bps| bps != 0)
            .map_or(Self::Unknown, Self::Estimated)
    }

    pub fn kbps(self) -> Option<u32> {
        match self {
            Self::Average(bps) | Self::Estimated(bps) => Some((bps / 1000) + u32::from(bps % 1000 >= 500)),
            Self::Unknown => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    Stream(Source),
    Download,
    Local,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    HlsAfterFile,
    BotCheck,
    PremiumRequired,
    PremiumCheckFailed,
    SolverPending,
    SolverDeferred,
    SolverTimedOut,
    SolverFailed,
    HighQualityFailed,
    HighQualityDecodeFailed,
    HighQualityUnavailable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamInfo {
    pub codec: Codec,
    pub itag: Option<u64>,
    pub drc: bool,
    pub bitrate: Bitrate,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub bit_depth: Option<u8>,
    pub replay_gain: bool,
    pub origin: Origin,
    pub fallback: Option<Fallback>,
    /// A standard stream found while the high-quality player was still preparing.
    pub pending_high_quality: bool,
}

impl StreamInfo {
    pub fn high_quality(self) -> bool {
        matches!(self.itag, Some(774 | 141))
    }

    pub fn youtube(format: &serde_json::Value, size: u64, duration_ms: u64) -> Self {
        let itag = format["itag"].as_u64();
        let average = format["averageBitrate"].as_u64().and_then(|bps| u32::try_from(bps).ok()).filter(|&bps| bps != 0);
        Self {
            codec: Codec::from_format(itag, format["mimeType"].as_str().unwrap_or_default()),
            itag,
            drc: format["isDrc"] == true,
            bitrate: average.map_or_else(|| Bitrate::from_size(size, duration_ms), Bitrate::Average),
            ..Self::default()
        }
    }

    pub fn decoded(mut self, source: &impl rodio::Source) -> Self {
        self.sample_rate = Some(source.sample_rate().get());
        self.channels = Some(source.channels().get());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn codec_comes_from_the_itag_or_reported_format() {
        assert_eq!(Codec::from_format(Some(774), ""), Codec::Opus);
        assert_eq!(Codec::from_format(None, "audio/webm; codecs=\"opus\""), Codec::Opus);
        assert_eq!(Codec::from_format(Some(234), ""), Codec::AacLc);
        assert_eq!(Codec::from_format(None, "audio/mp4; codecs=\"mp4a.40.2\""), Codec::AacLc);
        assert_eq!(Codec::from_format(None, "audio/mpeg"), Codec::Mp3);
        assert_eq!(Codec::from_format(Some(139), "mp4a.40.5"), Codec::Unknown);
        assert_eq!(Codec::from_format(None, "mp4a.40.29"), Codec::Unknown);
    }

    #[test]
    fn average_takes_precedence_and_peak_is_never_an_average() {
        let format = json!({"itag": 774, "averageBitrate": 256_340, "bitrate": 280_000});
        let info = StreamInfo::youtube(&format, 160_000, 10_000);
        assert_eq!(info.bitrate, Bitrate::Average(256_340));
        assert_eq!(info.bitrate.kbps(), Some(256));
        let peak_only = json!({"bitrate": 280_000});
        assert_eq!(StreamInfo::youtube(&peak_only, 160_000, 10_000).bitrate, Bitrate::Estimated(128_000));
        assert_eq!(StreamInfo::youtube(&peak_only, 0, 0), StreamInfo::default());
    }

    #[test]
    fn downloaded_file_bitrate_is_an_estimate() {
        assert_eq!(Bitrate::from_size(960_000, 60_000), Bitrate::Estimated(128_000));
        assert_eq!(Bitrate::from_size(960_000, 0), Bitrate::Unknown);
    }
}
