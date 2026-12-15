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
/// MP3 at its own sample rate. The stream's first frame is an Info tag with the encoder's
/// delay and padding, so players trim them for gapless playback, and know the length
/// and where to seek without reading the whole file.
pub fn encode_mp3(audio: Vec<u8>) -> anyhow::Result<Vec<u8>> {
    let mut source = crate::stream::decoder(crate::stream::Shared::from_bytes(audio, 0, None), true)?;
    let (channels, rate) = (source.channels().get(), source.sample_rate().get());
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
}
