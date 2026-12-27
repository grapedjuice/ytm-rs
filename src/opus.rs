//! Opus in WebM (YouTube's itag 251, about 130-160 kbps against AAC's 128), or in Ogg
//! (a song downloaded as .opus): Symphonia reads the container and `rusty-opus` (pure
//! Rust) decodes the packets. rodio's own decoder only knows Symphonia's codecs, and
//! Symphonia has no Opus.

use std::io::{Read, Seek, SeekFrom};
use std::num::NonZero;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusty_opus::OpusDecoder;
use symphonia::core::codecs::CODEC_TYPE_OPUS;
use symphonia::core::formats::{FormatOptions, FormatReader, Packet, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::units::{Time, TimeBase};
use symphonia::default::formats::{MkvReader, OggReader};

use crate::stream::StreamReader;

/// Opus always decodes at 48 kHz.
const RATE: u32 = 48_000;
/// The longest Opus packet: 120 ms at 48 kHz, per channel.
const MAX_FRAME: usize = 5760;
/// After a jump the decoder needs about 80 ms of audio to settle (RFC 7845 §4.6): a
/// seek starts that much earlier and drops it.
const PREROLL: Duration = Duration::from_millis(80);
/// Tail bytes kept as the reader reaches the end of the file, to read WebM's trailing
/// `DiscardPadding` element (which Symphonia's `MkvReader` skips).
const TAIL_BYTES: usize = 8192;

/// Keeps the last `TAIL_BYTES` of the stream as they are read, so the final packet's
/// `DiscardPadding` can be read at EOF without re-reading the file.
struct Tail {
    base: u64,
    bytes: Vec<u8>,
}

impl Tail {
    fn new(len: u64) -> Self {
        let base = len.saturating_sub(TAIL_BYTES as u64);
        Self { base, bytes: vec![0; (len - base) as usize] }
    }

    fn record(&mut self, pos: u64, data: &[u8]) {
        let end = pos.saturating_add(data.len() as u64);
        if end <= self.base {
            return;
        }
        let src_start = self.base.saturating_sub(pos) as usize;
        let dst_start = pos.saturating_sub(self.base) as usize;
        let n = (data.len() - src_start).min(self.bytes.len().saturating_sub(dst_start));
        self.bytes[dst_start..dst_start + n].copy_from_slice(&data[src_start..src_start + n]);
    }
}

/// The buffer as a Symphonia source: seekable, with its full length known.
struct Media {
    reader: StreamReader,
    len: u64,
    pos: u64,
    tail: Arc<Mutex<Tail>>,
}

impl Read for Media {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.reader.read(buf)?;
        if n > 0 {
            let start = self.pos;
            self.pos += n as u64;
            if self.pos > self.len.saturating_sub(TAIL_BYTES as u64) {
                self.tail.lock().unwrap().record(start, &buf[..n]);
            }
        }
        Ok(n)
    }
}

impl Seek for Media {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let p = self.reader.seek(pos)?;
        self.pos = p;
        Ok(p)
    }
}

impl MediaSource for Media {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

pub struct OpusSource {
    format: Box<dyn FormatReader>,
    /// WebM, whose end trim is read from `tail`; Ogg's reader trims the end itself.
    webm: bool,
    track: u32,
    time_base: Option<TimeBase>,
    /// The first packet's timestamp, which plain playback starts from.
    start_ts: u64,
    /// The encoder's pre-skip (per channel), dropped from the first packet's start.
    pre_skip: u64,
    decoder: OpusDecoder,
    channels: u16,
    /// Decoded samples (interleaved) not handed out yet, from `pos`.
    buf: Vec<f32>,
    pos: usize,
    /// Samples (interleaved) still to drop: the encoder's pre-skip, or the preroll before a seek target.
    skip: usize,
    duration: Option<Duration>,
    /// One-packet lookahead so we recognize the final packet and trim its `DiscardPadding`.
    pending: Option<Packet>,
    eof: bool,
    tail: Arc<Mutex<Tail>>,
}

impl OpusSource {
    /// Reads the WebM header and its seek index (YouTube puts both at the start), so
    /// it opens after the first block whether or not it'll be seeked. An Ogg file is
    /// whole already (a download).
    pub fn new(mut reader: StreamReader, len: u64, duration_ms: u64) -> anyhow::Result<Self> {
        let webm = !reader.block_at(0)?.starts_with(b"OggS");
        let tail = Arc::new(Mutex::new(Tail::new(len)));
        let mss = MediaSourceStream::new(Box::new(Media { reader, len, pos: 0, tail: tail.clone() }), Default::default());
        let format: Box<dyn FormatReader> = match webm {
            true => Box::new(MkvReader::try_new(mss, &FormatOptions::default())?),
            // Gapless: the last packet's `trim_end` is what the last page's granule cuts.
            false => Box::new(OggReader::try_new(mss, &FormatOptions { enable_gapless: true, ..Default::default() })?),
        };
        let track = format.tracks().iter().find(|t| t.codec_params.codec == CODEC_TYPE_OPUS).ok_or_else(|| anyhow::anyhow!("no Opus track"))?;
        // OpusHead (RFC 7845 §5.1): channel count at byte 9, pre-skip at 10-11.
        let head = track.codec_params.extra_data.as_deref().unwrap_or_default();
        let channels = head.get(9).map_or(2, |&c| c as u16);
        anyhow::ensure!(matches!(channels, 1 | 2), "{channels}-channel Opus isn't supported");
        let pre_skip = head.get(10..12).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
        let (track, time_base, start_ts) = (track.id, track.codec_params.time_base, track.codec_params.start_ts);
        Ok(Self {
            format,
            webm,
            track,
            time_base,
            start_ts,
            pre_skip: pre_skip as u64,
            decoder: OpusDecoder::new(RATE as i32, channels as usize).map_err(|e| anyhow::anyhow!("opus: {e:?}"))?,
            channels,
            buf: Vec::new(),
            pos: 0,
            skip: pre_skip * channels as usize,
            duration: (duration_ms > 0).then(|| Duration::from_millis(duration_ms)),
            pending: None,
            eof: false,
            tail,
        })
    }

    fn next_track_packet(&mut self) -> Option<Packet> {
        if self.eof {
            return None;
        }
        loop {
            match self.format.next_packet() {
                Ok(p) if p.track_id() == self.track => return Some(p),
                Ok(_) => continue,
                Err(_) => {
                    self.eof = true;
                    return None;
                }
            }
        }
    }

    /// Decode the next packet into `buf`; false at the end (or when the download failed).
    fn refill(&mut self) -> bool {
        loop {
            let packet = match self.pending.take() {
                Some(p) => p,
                None => match self.next_track_packet() {
                    Some(p) => p,
                    None => return false,
                },
            };
            self.pending = self.next_track_packet();
            let is_last = self.pending.is_none();
            let ch = self.channels as usize;
            self.buf.resize(MAX_FRAME * ch, 0.0);
            match self.decoder.decode(&packet.data, MAX_FRAME, &mut self.buf) {
                Ok(n) => {
                    let mut frames = n.saturating_sub(packet.trim_end as usize);
                    if is_last && self.webm {
                        let tail = self.tail.lock().unwrap();
                        let trim = discard_padding_frames(&tail.bytes, &packet.data);
                        frames = frames.saturating_sub(trim);
                    }
                    self.buf.truncate(frames * ch);
                    let drop = self.skip.min(self.buf.len());
                    self.skip -= drop;
                    self.pos = drop;
                    if self.pos < self.buf.len() {
                        return true;
                    }
                }
                // A damaged packet: skip it rather than end the song.
                Err(e) => log::debug!("opus: {e:?}"),
            }
        }
    }
}

impl Iterator for OpusSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.pos >= self.buf.len() && !self.refill() {
            return None;
        }
        self.pos += 1;
        Some(self.buf[self.pos - 1])
    }
}

impl rodio::Source for OpusSource {
    /// A span per decoded packet, as rodio's own decoders do. Without an end (`None`),
    /// the resampler after a player's queue keeps 48 kHz for the songs queued after
    /// this one, and a 44.1 kHz song then plays 9 % fast.
    fn current_span_len(&self) -> Option<usize> {
        Some((self.buf.len() - self.pos).max(self.channels as usize))
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(self.channels).unwrap_or(NonZero::<u16>::MIN)
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(RATE).unwrap_or(NonZero::<u32>::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let from = pos.saturating_sub(PREROLL);
        let to = SeekTo::Time { time: Time::from(from.as_secs_f64()), track_id: Some(self.track) };
        let seeked = self.format.seek(SeekMode::Accurate, to).map_err(|e| rodio::source::SeekError::Other(Arc::new(e)))?;
        // Where the packet it landed on starts, in samples from the first packet's start.
        let at = match self.time_base {
            Some(tb) => {
                let ts = seeked.actual_ts.saturating_sub(self.start_ts) as u128;
                let at = ((ts * tb.numer as u128 * RATE as u128 + tb.denom as u128 / 2) / tb.denom as u128) as u64;
                // WebM counts in whole milliseconds, rounded twice through its codec delay;
                // packets start on a 2.5 ms (120-sample) grid, as every Opus frame is a multiple of it.
                if self.webm { (at + 60) / 120 * 120 } else { at }
            }
            None => samples(from),
        };
        // Plain playback drops the pre-skip first, so `pos` is that much further in: drop up to it.
        let ahead = (samples(pos) + self.pre_skip).saturating_sub(at);
        // A fresh decoder: nothing from before the jump carries over.
        if let Ok(d) = OpusDecoder::new(RATE as i32, self.channels as usize) {
            self.decoder = d;
        }
        self.buf.clear();
        self.pos = 0;
        self.pending = None;
        self.eof = false;
        self.skip = ahead as usize * self.channels as usize;
        Ok(())
    }
}

/// A time as 48 kHz samples, to the nearest.
fn samples(t: Duration) -> u64 {
    ((t.as_nanos() * RATE as u128 + 500_000_000) / 1_000_000_000) as u64
}

/// Reads an EBML VINT: element ID (`keep_marker = true`, up to 4 bytes) or data size
/// (`keep_marker = false`, up to 8 bytes, rejecting unknown all-ones lengths).
fn ebml_vint(bytes: &[u8], keep_marker: bool) -> Option<(u64, usize)> {
    let first = *bytes.first()?;
    let len = first.leading_zeros() as usize + 1;
    let max_len = if keep_marker { 4 } else { 8 };
    if len > max_len || bytes.len() < len {
        return None;
    }
    let mask = if keep_marker { 0xFF } else if len == 8 { 0 } else { (1u8 << (8 - len)) - 1 };
    let val = bytes[1..len].iter().fold((first & mask) as u64, |v, &b| (v << 8) | b as u64);
    if !keep_marker && val == (1u64 << (7 * len)) - 1 {
        return None;
    }
    Some((val, len))
}

/// Parses one Matroska `BlockGroup` body (`0xA0`); returns trailing 48 kHz frames to trim
/// if its `Block` (`0xA1`) carries `last_packet`.
fn parse_block_group(mut body: &[u8], last_packet: &[u8]) -> Option<usize> {
    let (mut matched, mut discard_ns) = (false, None);
    while !body.is_empty() {
        let (id, id_len) = ebml_vint(body, true)?;
        let (len, sz_len) = ebml_vint(&body[id_len..], false)?;
        let len = usize::try_from(len).ok()?;
        let data = body.get(id_len + sz_len..id_len + sz_len + len)?;
        body = &body[id_len + sz_len + len..];
        match id {
            0xA1 => {
                // Block header: TrackNumber VINT (1..=4) + 2-byte timecode + 1-byte flags.
                if let Some((_, tn)) = ebml_vint(data, false)
                    && tn <= 4
                    && data.get(tn + 3..) == Some(last_packet)
                {
                    matched = true;
                }
            }
            0x75A2 if !data.is_empty() && data.len() <= 8 => {
                let sign = if data[0] & 0x80 != 0 { -1i64 } else { 0 };
                discard_ns = Some(data.iter().fold(sign, |v, &b| (v << 8) | b as i64));
            }
            _ => {}
        }
    }
    matched.then(|| match discard_ns {
        Some(ns) if ns > 0 => ((ns as u128 * RATE as u128 + 500_000_000) / 1_000_000_000) as usize,
        _ => 0,
    })
}

/// Extracts trailing 48 kHz frames to trim from the last Opus packet by locating its
/// Matroska `BlockGroup` (`0xA0`) in `tail` and reading `DiscardPadding` (`0x75A2`, ns).
fn discard_padding_frames(tail: &[u8], last_packet: &[u8]) -> usize {
    if last_packet.is_empty() {
        return 0;
    }
    for i in (0..tail.len()).rev() {
        if tail[i] != 0xA0 {
            continue;
        }
        let Some((len, sz_len)) = ebml_vint(&tail[i + 1..], false) else { continue };
        let Some(body) = usize::try_from(len).ok().and_then(|l| tail.get(i + 1 + sz_len..i + 1 + sz_len + l)) else { continue };
        if let Some(frames) = parse_block_group(body, last_packet) {
            return frames;
        }
    }
    0
}

/// YouTube's WebM Opus as an Ogg Opus file (RFC 7845) holding the same packets, which
/// other players and tag editors take as .opus. Granule positions count the samples
/// through each page, pre-skip included, and the last page's leaves out the end's
/// `DiscardPadding`, so the song still ends where it does. The tags packet is empty:
/// the tags are written after.
pub fn webm_to_ogg(webm: &[u8]) -> anyhow::Result<Vec<u8>> {
    use ogg::writing::{PacketWriteEndInfo, PacketWriter};
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(webm.to_vec())), Default::default());
    let mut format = MkvReader::try_new(mss, &FormatOptions::default())?;
    let track = format.tracks().iter().find(|t| t.codec_params.codec == CODEC_TYPE_OPUS).ok_or_else(|| anyhow::anyhow!("no Opus track"))?;
    let (track, head) = (track.id, track.codec_params.extra_data.clone().unwrap_or_default());
    anyhow::ensure!(head.len() >= 19 && head.starts_with(b"OpusHead"), "no Opus header");
    let mut packets = Vec::new();
    loop {
        match format.next_packet() {
            Ok(p) if p.track_id() == track => packets.push(p.data),
            Ok(_) => {}
            Err(symphonia::core::errors::Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        }
    }
    let last = packets.last().ok_or_else(|| anyhow::anyhow!("no audio"))?;
    // Within the last packet, so the last granule doesn't go back past the page before.
    let trim = (discard_padding_frames(&webm[webm.len().saturating_sub(TAIL_BYTES)..], last) as u64).min(packet_frames(last));
    // One stream in the file: any serial number will do.
    const SERIAL: u32 = 0x7974_6d72;
    let mut w = PacketWriter::new(Vec::with_capacity(webm.len()));
    w.write_packet(head.into_vec(), SERIAL, PacketWriteEndInfo::EndPage, 0)?;
    let vendor = b"Aeri";
    let tags = [&b"OpusTags"[..], &(vendor.len() as u32).to_le_bytes(), vendor, &0u32.to_le_bytes()].concat();
    w.write_packet(tags, SERIAL, PacketWriteEndInfo::EndPage, 0)?;
    let (n, mut granule) = (packets.len(), 0u64);
    for (i, p) in packets.into_iter().enumerate() {
        granule += packet_frames(&p);
        // A page each half second (25 packets of 20 ms), about 16 KB at 256 kbps: for
        // seeking, and so the end trim's read. Symphonia takes it from the last two pages,
        // which it looks for in the last 64 KB.
        let (end, at) = match i + 1 {
            k if k == n => (PacketWriteEndInfo::EndStream, granule.saturating_sub(trim)),
            k if k % 25 == 0 => (PacketWriteEndInfo::EndPage, granule),
            _ => (PacketWriteEndInfo::NormalPacket, granule),
        };
        w.write_packet(p.into_vec(), SERIAL, end, at)?;
    }
    Ok(w.into_inner())
}

/// How many 48 kHz samples (per channel) an Opus packet holds, from its TOC byte
/// (RFC 6716 §3.1).
fn packet_frames(packet: &[u8]) -> u64 {
    let Some(&toc) = packet.first() else { return 0 };
    let config = (toc >> 3) as usize;
    let frame = match config {
        0..=11 => [480, 960, 1920, 2880][config % 4],
        12..=15 => [480, 960][config % 2],
        _ => [120, 240, 480, 960][config % 4],
    };
    let frames = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => packet.get(1).map_or(0, |b| b & 0x3f) as u64,
    };
    frame * frames
}

#[cfg(test)]
mod tests {
    use super::discard_padding_frames;
    use std::time::{Duration, Instant};

    use symphonia::core::formats::{FormatOptions, FormatReader};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::default::formats::MkvReader;

    use rodio::Source;

    #[test]
    fn discard_padding_parses_real_webm_block_groups() {
        // Real tail layout from YouTube's WebM Opus streams (DiscardPadding before Block).
        let pkt = [0xAAu8; 505];
        let mut bg = vec![0x75, 0xA2, 0x84, 0x01, 0x22, 0xDE, 0xE4]; // 19,062,500 ns = 915 frames
        bg.extend_from_slice(&[0xA1, 0x41, 0xFD, 0x81, 0x00, 0x00, 0x00]); // Block: 4-byte hdr + 505 bytes
        bg.extend_from_slice(&pkt);
        let len = bg.len();
        let mut stream = vec![0x00, 0x11, 0x22, 0xA0, (0x40 | (len >> 8)) as u8, (len & 0xFF) as u8];
        stream.extend_from_slice(&bg);
        assert_eq!(discard_padding_frames(&stream, &pkt), 915);

        // 3-byte DiscardPadding (6,583,333 ns = 316 frames) after Block.
        let pkt2 = [0x55u8; 20];
        let mut bg2 = vec![0xA1, 0x80 | 24, 0x81, 0x00, 0x14, 0x00];
        bg2.extend_from_slice(&pkt2);
        bg2.extend_from_slice(&[0x75, 0xA2, 0x83, 0x64, 0x74, 0x25]);
        let mut stream2 = vec![0xA0, 0x80 | bg2.len() as u8];
        stream2.extend_from_slice(&bg2);
        assert_eq!(discard_padding_frames(&stream2, &pkt2), 316);

        // Negative DiscardPadding trims nothing.
        let mut bg3 = vec![0x75, 0xA2, 0x81, 0xF0, 0xA1, 0x80 | 24, 0x81, 0x00, 0x00, 0x00];
        bg3.extend_from_slice(&pkt2);
        let mut stream3 = vec![0xA0, 0x80 | bg3.len() as u8];
        stream3.extend_from_slice(&bg3);
        assert_eq!(discard_padding_frames(&stream3, &pkt2), 0);

        // Unrelated packet bytes containing 0x75 0xA2 must not false-match.
        let fake = [0xA0, 0x88, 0x75, 0xA2, 0x83, 0x64, 0x74, 0x25, 0x00, 0x00];
        assert_eq!(discard_padding_frames(&fake, &pkt2), 0);
    }

    /// 1.01 s of a stereo sine as ffmpeg's libopus writes it to WebM: 312 samples of
    /// pre-skip, 51 packets of 20 ms and a `DiscardPadding` of 168 samples on the last,
    /// as YouTube's streams have.
    const WEBM: &[u8] = include_bytes!("testdata/opus.webm");
    /// What ffmpeg decodes from it (per channel).
    const FRAMES: usize = 48_480;

    fn decode(file: Vec<u8>) -> Vec<f32> {
        crate::stream::decoder(crate::stream::Shared::from_bytes(file, 1_010, None), true).unwrap().collect()
    }

    #[test]
    fn packet_frames_reads_the_toc() {
        assert_eq!(super::packet_frames(&[0xFC]), 960, "CELT 20 ms, one frame");
        assert_eq!(super::packet_frames(&[0xFD]), 1920, "two frames");
        assert_eq!(super::packet_frames(&[0x1B, 0x83]), 3 * 2880, "SILK 60 ms, code 3 with 3 frames");
        assert_eq!(super::packet_frames(&[0x60]), 480, "hybrid 10 ms");
        assert_eq!(super::packet_frames(&[]), 0);
    }

    #[test]
    fn webm_becomes_ogg_opus_with_the_same_packets_and_length() {
        let ogg = super::webm_to_ogg(WEBM).unwrap();
        let mut r = ogg::reading::PacketReader::new(std::io::Cursor::new(&ogg));
        let head = r.read_packet_expected().unwrap();
        assert!(head.data.starts_with(b"OpusHead") && head.last_in_page() && head.absgp_page() == 0);
        let tags = r.read_packet_expected().unwrap();
        assert!(tags.data.starts_with(b"OpusTags") && tags.last_in_page() && tags.absgp_page() == 0);
        let mut audio = Vec::new();
        let mut last = None;
        while let Some(p) = r.read_packet().unwrap() {
            if p.last_in_page() && !p.last_in_stream() {
                assert_eq!(p.absgp_page(), 960 * audio.len() as u64 + 960, "a page's granule counts the samples through it");
            }
            last = Some((p.absgp_page(), p.last_in_stream()));
            audio.push(p.data);
        }
        assert_eq!(audio.len(), 51);
        assert_eq!(last, Some((312 + FRAMES as u64, true)), "the last granule leaves out the end's padding");

        let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(WEBM.to_vec())), Default::default());
        let mut webm = MkvReader::try_new(mss, &FormatOptions::default()).unwrap();
        let from: Vec<Box<[u8]>> = std::iter::from_fn(|| webm.next_packet().ok().map(|p| p.data)).collect();
        assert!(from.iter().map(|p| &p[..]).eq(audio.iter().map(|p| &p[..])), "the packets are copied as they are");
    }

    #[test]
    fn ogg_opus_plays_as_the_webm_did() {
        let webm = decode(WEBM.to_vec());
        assert_eq!(webm.len(), FRAMES * 2);
        let ogg = decode(super::webm_to_ogg(WEBM).unwrap());
        assert_eq!(ogg, webm, "same samples, pre-skip and end trimmed the same");

        let mut d = crate::stream::decoder(crate::stream::Shared::from_bytes(super::webm_to_ogg(WEBM).unwrap(), 1_010, None), true).unwrap();
        d.try_seek(Duration::from_millis(500)).unwrap();
        let left = d.count() / 2;
        assert!((left as i64 - 24_480).abs() < 960, "a seek lands at 0.5 s: {left} frames left");
    }

    /// 2.01 s of a stereo chirp (left 100 Hz rising, right 1500 Hz falling), so no stretch
    /// of it repeats and a seek that lands off by any number of samples shows. Made with
    /// `ffmpeg -f lavfi -i "aevalsrc=0.5*sin(2*PI*(100*t+300*t*t))|0.5*sin(2*PI*(1500*t-250*t*t)):s=48000:d=2.01" -c:a libopus -b:a 48k -f webm opus-chirp.webm`:
    /// 312 samples of pre-skip, as `WEBM`.
    const CHIRP: &[u8] = include_bytes!("testdata/opus-chirp.webm");

    /// Seeking anywhere gives what plain playback gives from that point, to the sample:
    /// at the start, inside the first 80 ms (pre-skip and preroll), mid-song and near the end.
    #[test]
    fn seek_lands_on_the_sample() {
        for (name, file) in [("webm", CHIRP.to_vec()), ("ogg", super::webm_to_ogg(CHIRP).unwrap())] {
            let full = crate::stream::decoder(crate::stream::Shared::from_bytes(file.clone(), 2_010, None), true).unwrap().collect::<Vec<f32>>();
            let frames = full.len() / 2;
            for ms in [0u64, 3, 50, 81, 500, 1_013, 1_337, 1_850] {
                let mut d = crate::stream::decoder(crate::stream::Shared::from_bytes(file.clone(), 2_010, None), true).unwrap();
                d.try_seek(Duration::from_millis(ms)).unwrap();
                let got: Vec<f32> = d.collect();
                let at = ms as usize * 48;
                assert_eq!(got.len(), full.len() - at * 2, "{name}: a seek to {ms} ms leaves the rest of the song");
                if ms < 80 {
                    // Within the preroll it decodes from the first packet, as plain playback does.
                    assert!(got == full[at * 2..], "{name}: a seek to {ms} ms isn't plain playback from there");
                    continue;
                }
                // Where the seeked audio matches plain playback best, within ±1000 samples, over
                // 50 ms from 100 ms in, once the fresh decoder has mostly settled.
                let (off, n) = (4_800, 2_400);
                let err = |lag: i64| -> f64 {
                    let from = (at + off) as i64 + lag;
                    got[off * 2..(off + n) * 2].iter().zip(&full[from as usize * 2..]).map(|(a, b)| ((a - b) as f64).powi(2)).sum()
                };
                let lag = (-1_000i64..=1_000).filter(|&l| (at + off + n) as i64 + l <= frames as i64).min_by(|&a, &b| err(a).total_cmp(&err(b))).unwrap();
                assert_eq!(lag, 0, "{name}: a seek to {ms} ms lands {lag} samples off");
                // A decoder started 80 ms early is close at once and settles within 200 ms
                // (measured: at most 0.065 off at first, under 1e-4 after).
                let diff: Vec<f32> = got.iter().zip(&full[at * 2..]).map(|(a, b)| (a - b).abs()).collect();
                let (first, rest) = diff.split_at(19_200.min(diff.len()));
                let worst = |d: &[f32]| d.iter().fold(0f32, |m, &x| m.max(x));
                assert!(worst(first) < 0.1, "{name}: a seek to {ms} ms starts up to {} off", worst(first));
                assert!(worst(rest) < 1e-3, "{name}: a seek to {ms} ms stays up to {} off", worst(rest));
            }
        }
    }

    /// The first `left` samples of a source, keeping its spans as they are.
    struct Head<S> {
        inner: S,
        left: usize,
    }

    impl<S: Source> Iterator for Head<S> {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            self.left = self.left.checked_sub(1)?;
            self.inner.next()
        }
    }

    impl<S: Source> Source for Head<S> {
        fn current_span_len(&self) -> Option<usize> {
            self.inner.current_span_len().map(|n| n.min(self.left))
        }
        fn channels(&self) -> rodio::ChannelCount {
            self.inner.channels()
        }
        fn sample_rate(&self) -> rodio::SampleRate {
            self.inner.sample_rate()
        }
        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }

    /// A 44.1 kHz song queued after an Opus one (48 kHz) plays at its own speed: the
    /// resampler has to see where the Opus song ends to pick up the new rate.
    /// `cargo test -- --ignored opus_then_aac_rate --nocapture`
    #[tokio::test]
    #[ignore]
    async fn opus_then_aac_rate() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-opus-test"));
        let vd = api.visitor_data(false).await.unwrap();
        let http = reqwest::Client::new();
        let s = crate::innertube::audio_stream(&http, "zuO2fClon98", &vd, crate::innertube::Want::Play).await.unwrap();
        let shared = crate::stream::Shared::new(s.size, s.duration_ms, s.loudness_db, s.opus, false);
        crate::stream::download(http.clone(), crate::stream::Media::File(s.url), crate::innertube::UA.to_owned(), shared.clone(), None).await;
        let opus = crate::stream::decoder(shared, true).unwrap();
        assert_eq!(opus.sample_rate().get(), 48_000);
        let (tx, rx) = rodio::queue::queue(false);
        tx.append(Head { inner: opus, left: 48_000 * 2 });
        // One second of 44.1 kHz stereo, all ones so it can be told apart from the song.
        let one_sec = rodio::buffer::SamplesBuffer::new(std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(44_100).unwrap(), vec![1.0f32; 44_100 * 2]);
        tx.append(one_sec);
        let out: Vec<f32> = rodio::source::UniformSourceIterator::new(rx, std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(48_000).unwrap()).collect();
        let second = out.iter().skip(48_000 * 2).filter(|&&x| (x - 1.0).abs() < 1e-3).count() / 2;
        println!("44.1 kHz second came out as {second} frames at 48 kHz");
        assert!((second as i64 - 48_000).abs() < 200, "played at the wrong rate: {second} frames, not 48000");
    }

    /// Signed out: plays a song's Opus stream end to end and seeks in it, against its AAC stream.
    /// `cargo test --release -- --ignored opus_stream_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn opus_stream_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-opus-test"));
        let vd = api.visitor_data(false).await.unwrap();
        let http = reqwest::Client::new();
        for id in ["zuO2fClon98", "N48TFWsBA-k"] {
            for opus in [true, false] {
                let want = if opus { crate::innertube::Want::Play } else { crate::innertube::Want::Aac };
                let s = crate::innertube::audio_stream(&http, id, &vd, want).await.unwrap();
                assert_eq!(s.opus, opus);
                let shared = crate::stream::Shared::new(s.size, s.duration_ms, s.loudness_db, s.opus, false);
                crate::stream::download(http.clone(), crate::stream::Media::File(s.url), crate::innertube::UA.to_owned(), shared.clone(), None).await;
                assert!(shared.error().is_none(), "{:?}", shared.error());
                let mut d = crate::stream::decoder(shared.clone(), true).unwrap();
                let (ch, rate) = (d.channels().get() as usize, d.sample_rate().get() as usize);
                let t = Instant::now();
                let (mut n, mut sq) = (0usize, 0f64);
                for x in d.by_ref() {
                    n += 1;
                    sq += (x as f64) * (x as f64);
                }
                let secs = n as f64 / (ch * rate) as f64;
                println!(
                    "{id} {}: {} kbps, {ch} ch {rate} Hz, {secs:.2} s decoded of {:.2} s, rms {:.4}, decoded in {:?}",
                    if opus { "opus" } else { "aac " },
                    s.size * 8 / s.duration_ms.max(1),
                    s.duration_ms as f64 / 1000.0,
                    (sq / n as f64).sqrt(),
                    t.elapsed()
                );
                assert!((secs - s.duration_ms as f64 / 1000.0).abs() < 0.5, "length off");
                // Seek to the middle: what's left should be the second half.
                let mut d = crate::stream::decoder(shared, true).unwrap();
                let half = Duration::from_millis(s.duration_ms / 2);
                d.try_seek(half).unwrap();
                let left = d.count() as f64 / (ch * rate) as f64;
                println!("    after seeking to {:.2} s: {left:.2} s left", half.as_secs_f64());
                assert!((left - (s.duration_ms as f64 / 1000.0 - half.as_secs_f64())).abs() < 0.5, "seek off");
            }
        }
    }
}
