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

/// Convert a downloaded song (Opus in WebM or Ogg, or AAC in MP4; or whatever a file of
/// one of the user's sources is, FLAC at 96 kHz say, resampled to a rate MP3 has) to a
/// constant-bitrate MP3. The stream's first frame is an Info tag with the encoder's delay and padding, so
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

/// `resample`, of samples as they come, handed on a chunk at a time: the same samples
/// out, to the last one, without the song ever being in memory whole.
fn resample_each(mut source: impl Iterator<Item = f32>, channels: u16, from: u32, to: u32, mut each: impl FnMut(&[f32]) -> anyhow::Result<()>) -> anyhow::Result<()> {
    use rubato::Resampler;
    use rubato::audioadapter_buffers::direct::InterleavedSlice;
    let channels = usize::from(channels).max(1);
    let fail = |e: &dyn std::fmt::Display| anyhow::anyhow!("can't resample {from} Hz audio to {to} Hz: {e}");
    let mut fft = rubato::Fft::<f32>::new(from as usize, to as usize, 1024, channels, rubato::FixedSync::Both).map_err(|e| fail(&e))?;
    let (chunk, most) = (fft.input_frames_next(), fft.output_frames_max());
    let (mut input, mut out) = (Vec::with_capacity(chunk * channels), vec![0.0; most * channels]);
    // Frames taken in; frames of the resampler's own delay still to drop from its
    // start; and frames made, after those.
    let (mut taken, mut delay, mut made) = (0usize, fft.output_delay(), 0usize);
    // One pass of the resampler over `partial` frames of `input` (none: a full chunk),
    // and what it made, less the delay.
    let pass = |fft: &mut rubato::Fft<f32>, input: &[f32], out: &mut [f32], partial: Option<usize>, delay: &mut usize| -> anyhow::Result<std::ops::Range<usize>> {
        let frames = input.len() / channels;
        let from = InterleavedSlice::new(input, channels, frames).map_err(|e| fail(&e))?;
        let mut to = InterleavedSlice::new_mut(out, channels, most).map_err(|e| fail(&e))?;
        let indexing = rubato::Indexing { input_offset: 0, output_offset: 0, active_channels_mask: None, partial_len: partial };
        let (_, n) = fft.process_into_buffer(&from, &mut to, Some(&indexing)).map_err(|e| fail(&e))?;
        let dropped = n.min(*delay);
        *delay -= dropped;
        Ok(dropped * channels..n * channels)
    };
    let mut next = source.next();
    while next.is_some() {
        input.clear();
        while input.len() < chunk * channels && let Some(sample) = next {
            input.push(sample);
            next = source.next();
        }
        let frames = input.len() / channels;
        input.truncate(frames * channels);
        if frames == 0 {
            break;
        }
        taken += frames;
        // The last of it, a whole chunk or not, goes in as the end of the song does.
        let kept = pass(&mut fft, &input, &mut out, next.is_none().then_some(frames), &mut delay)?;
        made += kept.len() / channels;
        if next.is_some() {
            each(&out[kept])?;
        } else {
            // Not past the length the song comes to at the new rate.
            let wanted = (fft.resample_ratio() * taken as f64).ceil() as usize;
            let over = made.saturating_sub(wanted);
            made -= over;
            each(&out[kept.start..kept.end - over * channels])?;
        }
    }
    // What's still inside the resampler is pushed out with silence.
    let wanted = (fft.resample_ratio() * taken as f64).ceil() as usize;
    input.clear();
    input.resize(chunk * channels, 0.0);
    while taken > 0 && made < wanted {
        let kept = pass(&mut fft, &input, &mut out, Some(0), &mut delay)?;
        let frames = (kept.len() / channels).min(wanted - made);
        made += frames;
        each(&out[kept.start..kept.start + frames * channels])?;
    }
    Ok(())
}

/// `encode_mp3`, of a file on disk (FLAC, ALAC, WAV, AAC or MP3: one of the user's
/// sources gave it) to a file on disk: decoded, resampled and encoded a chunk at a
/// time, so an hour at 192 kHz takes no more memory than a minute. The same MP3 as
/// `encode_mp3` makes of the same audio, but for a song that would peak over full scale
/// once it's resampled (what's above half the new rate is filtered out of it, which
/// moves its peaks): that one is turned down as a whole by as much, found by a pass
/// over it first, where the encoder would cut the peaks off.
pub fn encode_mp3_file(from: &std::path::Path, to: &std::path::Path) -> anyhow::Result<()> {
    use std::io::Write;
    let source = crate::stream::file_decoder(from)?;
    let (channels, rate) = (source.channels().get(), source.sample_rate().get());
    let at = mpeg1_rate(rate);
    let gain = match at {
        Some(to) => {
            let mut peak = 0f32;
            resample_each(crate::stream::file_decoder(from)?, channels, rate, to, |chunk| {
                peak = chunk.iter().fold(peak, |m, s| m.max(s.abs()));
                Ok(())
            })?;
            if peak > 1.0 { peak.recip() } else { 1.0 }
        }
        None => 1.0,
    };
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig { bitrate_kbps: KBPS, vbr_quality: None });
    let out_rate = at.unwrap_or(rate);
    let mut samples = 0usize;
    let mut scaled = Vec::new();
    let mut push = |chunk: &[f32]| -> anyhow::Result<()> {
        samples += chunk.len();
        let chunk = if gain == 1.0 {
            chunk
        } else {
            scaled.clear();
            scaled.extend(chunk.iter().map(|s| s * gain));
            &scaled
        };
        encoder.push_pcm_f32(chunk, channels, out_rate).map_err(|e| anyhow::anyhow!("can't encode {out_rate} Hz audio as MP3: {e}"))
    };
    match at {
        Some(to) => resample_each(source, channels, rate, to, &mut push)?,
        None => {
            let (mut source, mut chunk) = (source, Vec::with_capacity(CHUNK));
            loop {
                chunk.clear();
                chunk.extend(source.by_ref().take(CHUNK));
                if chunk.is_empty() {
                    break;
                }
                push(&chunk)?;
            }
        }
    }
    anyhow::ensure!(samples > 0, "the song decoded to no audio");
    encoder.finish();
    let mut file = std::io::BufWriter::new(std::fs::File::create(to)?);
    while let Ok(packet) = encoder.next_packet() {
        file.write_all(&packet)?;
    }
    file.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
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

    /// A 24-bit 96 kHz FLAC, as one of the user's sources may give, becomes a 48 kHz MP3
    /// of the same length that isn't clipped, and holds nothing above what 48 kHz can.
    #[test]
    fn a_24_bit_96_khz_file_is_converted_at_48_khz() {
        use rodio::Source;
        let flac = include_bytes!("testdata/ramp-24-96.flac");
        let from = crate::stream::decoder(crate::stream::Shared::from_bytes(flac.to_vec(), 0, None), true).unwrap();
        let (channels, length) = (from.channels().get(), from.total_duration().unwrap());
        assert_eq!(from.sample_rate().get(), 96_000);
        let peak_in = from.fold(0f32, |m, s| m.max(s.abs()));
        let dir = std::env::temp_dir().join(format!("ytm-rs-mp3-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("from.flac"), dir.join("to.mp3"));
        std::fs::write(&from, flac).unwrap();
        super::encode_mp3_file(&from, &to).unwrap();
        let mp3 = std::fs::read(&to).unwrap();
        // The same MP3, to the byte, as the song converted in memory.
        assert!(mp3 == super::encode_mp3(flac.to_vec()).unwrap());
        assert_eq!((mp3[0], mp3[1] & 0xfe, mp3[2] >> 4, (mp3[2] >> 2) & 3), (0xff, 0xfa, 0b1101, 0b01));
        let mut d = crate::stream::decoder(crate::stream::Shared::from_bytes(mp3, 0, None), true).unwrap();
        assert_eq!((d.channels().get(), d.sample_rate().get()), (channels, 48_000));
        assert!(d.total_duration().unwrap().abs_diff(length) < std::time::Duration::from_millis(5));
        let samples: Vec<f32> = d.by_ref().collect();
        let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!(peak <= 1.0 && peak <= peak_in * 1.5 + 0.01, "peak {peak}, from {peak_in}");
        // A tone above half of 48 kHz, which would fold back if it weren't filtered out
        // first: resampled, next to nothing is left of it.
        let high: Vec<f32> = (0..96_000).map(|i| (i as f32 * 30_000.0 * std::f32::consts::TAU / 96_000.0).sin() * 0.5).collect();
        let out = super::resample(high, 1, 96_000, 48_000).unwrap();
        assert_eq!(out.len(), 48_000);
        let rms = (out[4_800..43_200].iter().map(|s| s * s).sum::<f32>() / 38_400.0).sqrt();
        assert!(rms < 0.01, "{rms} left of a 30 kHz tone");

        // A chunk at a time, the resampler gives what it gives of the song whole: for
        // a length that's a whole number of its chunks, one that isn't, and one
        // shorter than a chunk; in stereo and mono; up and down.
        for (frames, channels, from, to) in [(96_000, 2, 96_000, 48_000), (100_003, 2, 192_000, 48_000), (700, 1, 88_200, 48_000), (50_000, 1, 24_000, 48_000), (2_048 * 2, 2, 96_000, 48_000)] {
            let song: Vec<f32> = (0..frames * channels as usize).map(|i| ((i as f32 * 0.013).sin() + (i as f32 * 0.71).sin()) * 0.4).collect();
            let whole = super::resample(song.clone(), channels, from, to).unwrap();
            let mut chunked = Vec::new();
            super::resample_each(song.into_iter(), channels, from, to, |chunk| {
                chunked.extend_from_slice(chunk);
                Ok(())
            })
            .unwrap();
            assert!(chunked == whole, "{frames} frames of {channels} from {from} to {to}: {} samples and {}", chunked.len(), whole.len());
        }

        // A file as loud as one gets, which peaks over that once it's resampled, is
        // turned down as a whole, not cut off at the top.
        let loud: Vec<u8> = (0..96_000i32).flat_map(|i| if (i / 3) % 2 == 0 { i16::MAX } else { i16::MIN }.to_le_bytes()).collect();
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\0\x77\x01\0\0\xee\x02\0\x02\0\x10\0data".to_vec();
        wav.extend_from_slice(&(loud.len() as u32).to_le_bytes());
        wav.extend_from_slice(&loud);
        let size = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        std::fs::write(&from, &wav).unwrap();
        let over = super::resample(crate::stream::file_decoder(&from).unwrap().collect(), 1, 96_000, 48_000).unwrap().iter().fold(0f32, |m, s| m.max(s.abs()));
        assert!(over > 1.05, "the fixture peaks at {over}");
        super::encode_mp3_file(&from, &to).unwrap();
        let quiet = std::fs::read(&to).unwrap();
        assert!(quiet != super::encode_mp3(wav).unwrap(), "turned down");
        let decoded: Vec<f32> = crate::stream::decoder(crate::stream::Shared::from_bytes(quiet, 0, None), true).unwrap().collect();
        assert_eq!(decoded.len(), 48_000, "as long as it was, to the sample");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Converts the file `YTM_MP3_FROM` names, to see how long a large one takes and
    /// how much memory (which whatever runs this measures): `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn converts_the_file_named_in_the_environment() {
        use rodio::Source;
        let Some(from) = std::env::var_os("YTM_MP3_FROM").map(std::path::PathBuf::from) else { return };
        let to = from.with_extension("converted.mp3");
        let started = std::time::Instant::now();
        super::encode_mp3_file(&from, &to).unwrap();
        eprintln!("{} bytes to {} bytes of MP3 in {:?}", std::fs::metadata(&from).unwrap().len(), std::fs::metadata(&to).unwrap().len(), started.elapsed());
        let d = crate::stream::file_decoder(&to).unwrap();
        eprintln!("the MP3 runs {:?} at {} Hz", d.total_duration(), d.sample_rate().get());
        let _ = std::fs::remove_file(&to);
    }

    #[test]
    fn only_mpeg1_rates_are_kept() {
        for (from, to) in [(48_000, None), (44_100, None), (32_000, None), (24_000, Some(48_000)), (22_050, Some(44_100)), (11_025, Some(44_100)), (16_000, Some(48_000)), (96_000, Some(48_000))] {
            assert_eq!(super::mpeg1_rate(from), to, "{from} Hz");
        }
    }
}
