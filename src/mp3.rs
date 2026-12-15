//! Downloads converted to MP3 (Settings › Downloads › File format): the song's own
//! stream is decoded as playback decodes it, gaps trimmed, and encoded again in pure Rust.
//! The encoder lives only here, so another one would be a change to this file alone.

use rodio::Source;

/// Constant bitrate, in kbps: a little above what the source streams carry, so the
/// second lossy step costs as little as it can.
const KBPS: u32 = 256;

/// Samples handed to the encoder at a time: 8 frames of stereo, a whole number of samples
/// for any channel count up to 6.
const CHUNK: usize = 1152 * 2 * 8;

/// Whether a file starts as MP3 does: its ID3v2 tag, or a Layer III frame header.
pub fn is_mp3(head: &[u8]) -> bool {
    // 11 sync bits, then the layer bits (01 = Layer III). AAC's ADTS frames, which also
    // start with sync bits, have layer 00.
    head.starts_with(b"ID3") || matches!(head, [0xff, b, ..] if b & 0xe6 == 0xe2)
}

/// Convert a downloaded song (Opus in WebM or Ogg, or AAC in MP4) to a constant-bitrate
/// MP3. The stream's first frame is an Info tag with the encoder's delay and padding, so
/// players trim them for gapless playback, and know the length and where to seek without
/// reading the whole file.
pub fn encode_mp3(audio: Vec<u8>) -> anyhow::Result<Vec<u8>> {
    let source = crate::stream::decoder(crate::stream::Shared::from_bytes(audio, 0, None), true)?;
    let (channels, rate) = (source.channels().get(), source.sample_rate().get());
    encode(source, channels, rate)
}

/// The MPEG-1 rate a song at `rate` is encoded at, if not its own. Only MPEG-1 Layer III
/// takes 256 kbps: at the MPEG-2 and 2.5 rates the encoder would cap it at 160 kbps (or
/// refuse a rate it has no frames for), so those songs are resampled first.
fn mpeg1_rate(rate: u32) -> Option<u32> {
    match rate {
        32_000 | 44_100 | 48_000 => None,
        22_050 | 11_025 => Some(44_100),
        _ => Some(48_000),
    }
}

/// Encode interleaved samples at `rate`, resampled first if it isn't an MPEG-1 rate.
fn encode(source: impl Iterator<Item = f32>, channels: u16, rate: u32) -> anyhow::Result<Vec<u8>> {
    match mpeg1_rate(rate) {
        None => encode_at(source, channels, rate),
        Some(to) => encode_at(resample(source.collect(), channels, rate, to)?.into_iter(), channels, to),
    }
}

/// The whole song at `to` Hz, from `from` Hz.
fn resample(samples: Vec<f32>, channels: u16, from: u32, to: u32) -> anyhow::Result<Vec<f32>> {
    use rubato::Resampler;
    let channels = usize::from(channels);
    let frames = samples.len() / channels.max(1);
    if frames == 0 {
        return Ok(samples);
    }
    let fail = |e: &dyn std::fmt::Display| anyhow::anyhow!("can't resample {from} Hz audio to {to} Hz: {e}");
    let mut fft = rubato::Fft::<f32>::new(from as usize, to as usize, 1024, channels, rubato::FixedSync::Both).map_err(|e| fail(&e))?;
    let input = rubato::audioadapter_buffers::direct::InterleavedSlice::new(&samples, channels, frames).map_err(|e| fail(&e))?;
    Ok(fft.process_all(&input, frames, None).map_err(|e| fail(&e))?.take_data())
}

fn encode_at(mut source: impl Iterator<Item = f32>, channels: u16, rate: u32) -> anyhow::Result<Vec<u8>> {
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig { bitrate_kbps: KBPS, vbr_quality: None });
    let (mut chunk, mut samples) = (Vec::with_capacity(CHUNK), 0);
    loop {
        chunk.clear();
        chunk.extend(source.by_ref().take(CHUNK));
        if chunk.is_empty() {
            break;
        }
        samples += chunk.len();
        encoder.push_pcm_f32(&chunk, channels, rate).map_err(|e| anyhow::anyhow!("can't encode {rate} Hz audio as MP3: {e}"))?;
    }
    anyhow::ensure!(samples > 0, "the song decoded to no audio");
    encoder.finish();
    let mut mp3 = Vec::new();
    while let Ok(packet) = encoder.next_packet() {
        mp3.extend_from_slice(&packet);
    }
    Ok(mp3)
}

#[cfg(test)]
mod tests {
    #[test]
    fn mp3_is_told_from_the_other_formats() {
        assert!(super::is_mp3(b"ID3\x03\x00"));
        // MPEG-1 Layer III, no CRC; and with one.
        assert!(super::is_mp3(&[0xff, 0xfb, 0x90, 0x64]));
        assert!(super::is_mp3(&[0xff, 0xfa, 0x90, 0x64]));
        // AAC in ADTS, MP4, Ogg, WebM.
        assert!(!super::is_mp3(&[0xff, 0xf1, 0x50, 0x80]));
        assert!(!super::is_mp3(b"\0\0\0\x18ftypdash"));
        assert!(!super::is_mp3(b"OggS"));
        assert!(!super::is_mp3(&[0x1a, 0x45, 0xdf, 0xa3]));
        assert!(!super::is_mp3(&[]));
    }

    /// A 24 kHz song is resampled to 48 kHz, so it gets MPEG-1's 256 kbps and not
    /// MPEG-2's 160 kbps cap, and still plays for as long as it lasts.
    #[test]
    fn a_24_khz_song_is_encoded_at_48_khz_256_kbps() {
        use rodio::Source;
        let tone: Vec<f32> = (0..24_000).flat_map(|i| [(i as f32 * 440.0 * std::f32::consts::TAU / 24_000.0).sin() * 0.5; 2]).collect();
        let mp3 = super::encode(tone.into_iter(), 2, 24_000).unwrap();
        // MPEG-1 Layer III, 256 kbps, 48 kHz.
        assert_eq!((mp3[0], mp3[1] & 0xfe, mp3[2] >> 4, (mp3[2] >> 2) & 3), (0xff, 0xfa, 0b1101, 0b01));
        assert_eq!(&mp3[36..40], b"Info");
        let mut d = crate::stream::decoder(crate::stream::Shared::from_bytes(mp3, 0, None), true).unwrap();
        assert_eq!((d.channels().get(), d.sample_rate().get()), (2, 48_000));
        let length = d.total_duration().unwrap();
        assert!(length.abs_diff(std::time::Duration::from_secs(1)) < std::time::Duration::from_millis(5), "{length:?}");
        let samples: Vec<f32> = d.by_ref().collect();
        assert!(samples.len().abs_diff(48_000 * 2) <= 2, "{} samples", samples.len());
        assert!(samples.iter().any(|s| s.abs() > 0.3), "not silence");
    }

    #[test]
    fn only_mpeg1_rates_are_kept() {
        for (from, to) in [(48_000, None), (44_100, None), (32_000, None), (24_000, Some(48_000)), (22_050, Some(44_100)), (11_025, Some(44_100)), (16_000, Some(48_000)), (96_000, Some(48_000))] {
            assert_eq!(super::mpeg1_rate(from), to, "{from} Hz");
        }
    }
}
