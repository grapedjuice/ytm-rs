//! Music videos as moving pictures: YouTube's H.264 in fragmented MP4, decoded on the CPU
//! ([`crate::h264`]) and handed to the UI in time with the audio.
//!
//! The audio engine stays the clock: a thread here fetches one fragment at a time from
//! where the song is, decodes it, and keeps a few frames ready. The UI takes whichever frame
//! is due. Nothing runs unless the listener turned video on.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::audio::AudioStatus;
use crate::h264::{Decoder, Kind, Planes};
use crate::innertube::VideoStream;
use crate::stream::{MAX_REFRESHES, VISIONOS_REFRESHES};

/// Frames kept ready: under half a second, about 30 MB at 720p.
const READY: usize = 12;
/// Decoded this far behind the clock, a frame isn't worth converting: it would never show.
const LATE: f64 = 0.05;
/// The clock this far before what's waiting to show is a seek back.
const SEEK_BACK: f64 = 0.5;

// ---------------------------------------------------------------------------- MP4

pub(crate) fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

pub(crate) fn be64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The complete boxes in `b`: type, contents.
pub(crate) fn boxes(b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let size = be32(b, at)? as usize;
        let body = b.get(at + 8..at + size).filter(|_| size >= 8)?;
        let kind = &b[at + 4..at + 8];
        at += size;
        Some((kind, body))
    })
}

/// The first box along `path`.
pub(crate) fn find<'a>(b: &'a [u8], path: &[&str]) -> Option<&'a [u8]> {
    let (head, rest) = path.split_first()?;
    let body = boxes(b).find(|(kind, _)| *kind == head.as_bytes())?.1;
    if rest.is_empty() { Some(body) } else { find(body, rest) }
}

/// What the start of the file says about all of it.
#[derive(Debug, PartialEq)]
pub struct Track {
    /// The decoder's setup, as length-prefixed-free NAL units with start codes.
    params: Vec<u8>,
    /// Bytes in each NAL unit's length prefix.
    nal_len: usize,
    timescale: u32,
    default_duration: u32,
    /// The presentation time of the first sample, in timescale units.
    start: i64,
    colors: Colors,
}

/// How a picture's numbers turn into colours, as its stream's header says: the range black
/// and white are at, and the matrix. A stream that doesn't say gets YouTube's own: TV range
/// (black at 16, white at 235) and BT.709, which its H.264 is at every size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Colors {
    full_range: bool,
    /// BT.601's matrix, as SD broadcasts have, rather than BT.709's.
    bt601: bool,
}

/// [`Colors`] as sums, in 65536ths: light from `y` less `black`, red from v, green from both,
/// blue from u.
#[derive(Clone, Copy)]
struct ToRgb {
    black: i32,
    y: i32,
    rv: i32,
    gu: i32,
    gv: i32,
    bu: i32,
}

impl Colors {
    fn to_rgb(self) -> ToRgb {
        let (kr, kb) = if self.bt601 { (0.299, 0.114) } else { (0.2126, 0.0722) };
        let kg = 1.0 - kr - kb;
        // TV range spreads 16..=235 (and colour's ±112) out over all of 0..=255.
        let (black, y, c) = if self.full_range { (0, 1.0, 1.0) } else { (16, 255.0 / 219.0, 255.0 / 224.0) };
        let f = |x: f64| (x * 65536.0).round() as i32;
        ToRgb { black, y: f(y), rv: f(2.0 * (1.0 - kr) * c), gu: f(2.0 * (1.0 - kb) * kb / kg * c), gv: f(2.0 * (1.0 - kr) * kr / kg * c), bu: f(2.0 * (1.0 - kb) * c) }
    }
}

impl ToRgb {
    #[inline]
    fn rgb(&self, y: i32, u: u8, v: u8) -> egui::Color32 {
        let l = (y - self.black) * self.y + 32768;
        let (u, v) = (u as i32 - 128, v as i32 - 128);
        let c = |x: i32| (x >> 16).clamp(0, 255) as u8;
        egui::Color32::from_rgb(c(l + self.rv * v), c(l - self.gu * u - self.gv * v), c(l + self.bu * u))
    }
}

/// What a sequence parameter set (an SPS NAL unit, header byte and all) says of colours, from
/// its video usability information; `None` if it's cut short.
fn sps_colors(nal: &[u8]) -> Option<Colors> {
    if nal.first()? & 0x1f != 7 {
        return None;
    }
    // Without the bytes that keep start codes out of it: a 3 after two zeros.
    let mut rbsp = Vec::with_capacity(nal.len());
    let mut zeros = 0;
    for &b in nal.get(1..)? {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        rbsp.push(b);
    }
    let mut r = Bits { b: &rbsp, at: 0 };
    let profile = r.bits(8)?;
    r.bits(16)?; // constraint flags, level
    r.ue()?; // id
    if matches!(profile, 100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135) {
        let chroma = r.ue()?;
        if chroma == 3 {
            r.bit()?;
        }
        r.ue()?; // bit depths
        r.ue()?;
        r.bit()?;
        if r.bit()? == 1 {
            // Scaling lists: read through for their length.
            for i in 0..if chroma == 3 { 12 } else { 8 } {
                if r.bit()? == 1 {
                    let (mut last, mut next) = (8, 8);
                    for _ in 0..if i < 6 { 16 } else { 64 } {
                        if next != 0 {
                            next = (last + r.se()? + 256) % 256;
                        }
                        if next != 0 {
                            last = next;
                        }
                    }
                }
            }
        }
    }
    r.ue()?; // frame number size
    match r.ue()? {
        0 => {
            r.ue()?;
        }
        1 => {
            r.bit()?;
            r.se()?;
            r.se()?;
            for _ in 0..r.ue()? {
                r.se()?;
            }
        }
        _ => {}
    }
    r.ue()?; // reference frames
    r.bit()?;
    r.ue()?; // size in macroblocks
    r.ue()?;
    if r.bit()? == 0 {
        r.bit()?;
    }
    r.bit()?;
    if r.bit()? == 1 {
        // Cropping.
        for _ in 0..4 {
            r.ue()?;
        }
    }
    // No VUI, or no video signal type in it: nothing said.
    if r.bit()? == 0 {
        return Some(Colors::default());
    }
    if r.bit()? == 1 && r.bits(8)? == 255 {
        r.bits(32)?; // the pixels' own aspect ratio
    }
    if r.bit()? == 1 {
        r.bit()?; // overscan
    }
    if r.bit()? == 0 {
        return Some(Colors::default());
    }
    r.bits(3)?; // video format
    let full_range = r.bit()? == 1;
    // Primaries and transfer, then the matrix: 5 and 6 are BT.601's, 1 (and unsaid) BT.709's.
    let matrix = if r.bit()? == 1 { r.bits(24)? & 0xff } else { 2 };
    Some(Colors { full_range, bt601: matches!(matrix, 5 | 6) })
}

/// Reads an SPS bit by bit.
struct Bits<'a> {
    b: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let byte = *self.b.get(self.at / 8)?;
        let bit = byte >> (7 - self.at % 8) & 1;
        self.at += 1;
        Some(bit as u32)
    }

    fn bits(&mut self, n: u32) -> Option<u32> {
        (0..n).try_fold(0, |v, _| Some(v << 1 | self.bit()?))
    }

    /// Exp-Golomb: as many zeros as bits to follow, a one, then those bits.
    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some(((1u64 << zeros) - 1 + self.bits(zeros)? as u64).min(u32::MAX as u64) as u32)
    }

    fn se(&mut self) -> Option<i32> {
        let k = self.ue()? as i64;
        Some(if k & 1 == 1 { (k + 1) / 2 } else { -(k / 2) } as i32)
    }
}

fn parse_track(moov: &[u8]) -> Option<Track> {
    let mdia = ["trak", "mdia"];
    let mdhd = find(moov, &[mdia[0], mdia[1], "mdhd"])?;
    let timescale = if mdhd[0] == 1 { be32(mdhd, 20)? } else { be32(mdhd, 12)? };
    let stsd = find(moov, &["trak", "mdia", "minf", "stbl", "stsd"])?;
    let at = stsd.windows(4).position(|w| w == b"avcC")? + 4;
    let c = stsd.get(at..)?;
    let nal_len = (*c.get(4)? & 3) as usize + 1;
    // The first SPS's: the one a stream starts with.
    let colors = c.get(6..8).and_then(|n| c.get(8..8 + u16::from_be_bytes([n[0], n[1]]) as usize)).and_then(sps_colors).unwrap_or_default();
    let mut params = Vec::new();
    let mut o = 6;
    let mut copy = |count: usize, o: &mut usize| -> Option<()> {
        for _ in 0..count {
            let n = u16::from_be_bytes([*c.get(*o)?, *c.get(*o + 1)?]) as usize;
            params.extend_from_slice(&[0, 0, 0, 1]);
            params.extend_from_slice(c.get(*o + 2..*o + 2 + n)?);
            *o += 2 + n;
        }
        Some(())
    };
    copy((*c.get(5)? & 31) as usize, &mut o)?;
    let pps = *c.get(o)? as usize;
    o += 1;
    copy(pps, &mut o)?;
    let default_duration = find(moov, &["mvex", "trex"]).and_then(|t| be32(t, 12)).unwrap_or(0);
    // With B-frames the first frame shows late; the edit list takes that back out.
    let start = find(moov, &["trak", "edts", "elst"]).and_then(|e| if e[0] == 1 { be64(e, 16).map(|v| v as i64) } else { be32(e, 12).map(|v| v as i32 as i64) }).filter(|v| *v > 0).unwrap_or(0);
    Some(Track { params, nal_len, timescale, default_duration, start, colors })
}

/// One piece of the file, from its index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fragment {
    offset: u64,
    size: u32,
    /// Seconds.
    start: f64,
}

/// The `sidx` box's fragments. `after`: the byte right after the box, where offsets count from.
fn parse_index(sidx: &[u8], after: u64) -> Option<Vec<Fragment>> {
    let v1 = *sidx.first()? == 1;
    let timescale = be32(sidx, 8)? as f64;
    let (mut time, first, mut at) = if v1 { (be64(sidx, 12)?, be64(sidx, 20)?, 28) } else { (be32(sidx, 12)? as u64, be32(sidx, 16)? as u64, 20) };
    let count = u16::from_be_bytes(sidx.get(at + 2..at + 4)?.try_into().ok()?) as usize;
    at += 4;
    let mut offset = after + first;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let size = be32(sidx, at)? & 0x7fff_ffff;
        out.push(Fragment { offset, size, start: time as f64 / timescale });
        offset += size as u64;
        time += be32(sidx, at + 4)? as u64;
        at += 12;
    }
    Some(out)
}

/// The most an index may take: the 65535 fragments its count goes to fit in it.
const INDEX_MAX: u64 = 1 << 20;

/// The last byte of a fragmented file's header, and the first and last of its index (what
/// [`VideoStream`] says of them), from how the file starts. The index itself may be cut off.
fn file_ranges(start: &[u8]) -> Option<(u64, (u64, u64))> {
    let (mut at, mut init_end) = (0, None);
    loop {
        let rest = start.get(usize::try_from(at).ok()?..)?;
        let size = u64::from(be32(rest, 0)?);
        let kind = rest.get(4..8)?;
        // (0 and 1 stand for "to the end" and a 64-bit size, which neither box has.)
        if size < 8 {
            return None;
        }
        let end = at + size - 1;
        match kind {
            b"moov" => init_end = Some(end),
            b"sidx" => return init_end.filter(|_| size <= INDEX_MAX).map(|init_end| (init_end, (at, end))),
            _ => {}
        }
        at += size;
    }
}

/// [`file_ranges`] of the file at `url`, for a player that doesn't say. `url` moves to its
/// second host when the first doesn't answer, as [`Download`]'s does.
pub async fn fetch_ranges(http: &reqwest::Client, url: &mut String, user_agent: &str) -> anyhow::Result<(u64, (u64, u64))> {
    // The header is under 1 KB, and only the first bytes of the index after it are needed.
    const START: usize = 4096;
    let get = async |url: &str| {
        let mut resp = http.get(format!("{url}&range=0-{}", START - 1)).header("User-Agent", user_agent).timeout(Duration::from_secs(30)).send().await?.error_for_status()?;
        let mut start = Vec::with_capacity(START);
        while start.len() < START
            && let Some(chunk) = resp.chunk().await?
        {
            start.extend_from_slice(&chunk[..chunk.len().min(START - start.len())]);
        }
        Ok(start)
    };
    // Errors leave the URL out: it carries the client's IP address and signatures (logs).
    let got = get(url).await.map_err(|e: reqwest::Error| anyhow::Error::from(e.without_url()));
    let next = got.as_ref().err().filter(|e| unresponsive(e)).and_then(|_| crate::stream::second_host(url));
    let start = match next {
        Some(next) => {
            log::warn!("video host unreachable or not answering, trying the other one YouTube named");
            *url = next;
            get(url).await.map_err(reqwest::Error::without_url)?
        }
        None => got?,
    };
    file_ranges(&start).ok_or_else(|| anyhow::anyhow!("no header and index at the start of the video"))
}

/// The fragment holding `secs`.
fn fragment_at(fragments: &[Fragment], secs: f64) -> usize {
    fragments.partition_point(|f| f.start <= secs).saturating_sub(1)
}

/// A frame's bytes in the fragment, and when it shows.
#[derive(Debug, PartialEq)]
struct Sample {
    at: usize,
    size: usize,
    /// Seconds.
    pts: f64,
}

/// The samples of a whole fragment (`moof` and `mdat` pairs), in decode order.
fn parse_fragment(b: &[u8], track: &Track) -> Vec<Sample> {
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(size) = be32(b, start).map(|s| s as usize) {
        if size < 8 || start + size > b.len() {
            break;
        }
        if &b[start + 4..start + 8] == b"moof" {
            parse_moof(&b[start + 8..start + size], start, track, &mut out);
        }
        start += size;
    }
    out
}

fn parse_moof(moof: &[u8], moof_at: usize, track: &Track, out: &mut Vec<Sample>) -> Option<()> {
    let traf = find(moof, &["traf"])?;
    let tfhd = find(traf, &["tfhd"])?;
    let flags = be32(tfhd, 0)? & 0xff_ffff;
    let mut o = 8;
    if flags & 0x1 != 0 {
        o += 8;
    }
    if flags & 0x2 != 0 {
        o += 4;
    }
    let default_duration = if flags & 0x8 != 0 {
        o += 4;
        be32(tfhd, o - 4)?
    } else {
        track.default_duration
    };
    let default_size = if flags & 0x10 != 0 { be32(tfhd, o)? } else { 0 };
    let tfdt = find(traf, &["tfdt"])?;
    let mut time = if tfdt[0] == 1 { be64(tfdt, 4)? as i64 } else { be32(tfdt, 4)? as i64 };
    let scale = track.timescale.max(1) as f64;
    // Counted from the start of the `moof`, as YouTube's and Apple's files say to.
    let mut at = moof_at;
    // Every run of samples: Apple's clips have two in each fragment, and a run without
    // an offset of its own carries on from the one before.
    for trun in boxes(traf).filter(|(kind, _)| *kind == b"trun").map(|(_, body)| body) {
        let flags = be32(trun, 0)? & 0xff_ffff;
        let count = be32(trun, 4)? as usize;
        let mut o = 8;
        if flags & 0x1 != 0 {
            at = (moof_at as i64 + be32(trun, o)? as i32 as i64) as usize;
            o += 4;
        }
        if flags & 0x4 != 0 {
            o += 4;
        }
        for _ in 0..count {
            let duration = if flags & 0x100 != 0 {
                o += 4;
                be32(trun, o - 4)?
            } else {
                default_duration
            };
            let size = if flags & 0x200 != 0 {
                o += 4;
                be32(trun, o - 4)?
            } else {
                default_size
            } as usize;
            if flags & 0x400 != 0 {
                o += 4;
            }
            let offset = if flags & 0x800 != 0 {
                o += 4;
                be32(trun, o - 4)? as i32 as i64
            } else {
                0
            };
            out.push(Sample { at, size, pts: (time + offset - track.start) as f64 / scale });
            at += size;
            time += duration as i64;
        }
    }
    Some(())
}

/// A sample's length-prefixed NAL units with start codes, as the decoder takes them.
fn annex_b(sample: &[u8], nal_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(sample.len() + 16);
    let mut i = 0;
    while i + nal_len <= sample.len() {
        let len = sample[i..i + nal_len].iter().fold(0usize, |n, b| n << 8 | *b as usize);
        i += nal_len;
        let Some(nal) = sample.get(i..i + len) else { break };
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(nal);
        i += len;
    }
    out
}

/// The NAL units of Annex B bytes, as HLS segments have them: each after a start code
/// (3 bytes, or 4 with the zero before it), without it.
fn split_annex_b(b: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= b.len() {
        if b[i..i + 3] == [0, 0, 1] {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let mut nal = &b[s..starts.get(k + 1).map_or(b.len(), |&n| n - 3)];
            // A unit never ends in a zero byte: those are the next start code's.
            while let [rest @ .., 0] = nal {
                nal = rest;
            }
            nal
        })
        .filter(|nal| !nal.is_empty())
        .collect()
}

/// An HLS segment's pictures as a fragment's samples: each NAL unit after its length in 4
/// bytes, as [`annex_b`] and [`disposable`] take them. `offset` (s) comes off their times.
fn hls_samples(units: &[crate::hls::AccessUnit], offset: f64) -> (Vec<u8>, Vec<Sample>) {
    let mut bytes = Vec::with_capacity(units.iter().map(|u| u.data.len() + 16).sum());
    let samples = units
        .iter()
        .map(|unit| {
            let at = bytes.len();
            for nal in split_annex_b(&unit.data) {
                bytes.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                bytes.extend_from_slice(nal);
            }
            Sample { at, size: bytes.len() - at, pts: unit.pts - offset }
        })
        .collect();
    (bytes, samples)
}

// ---------------------------------------------------------------------------- player

pub struct Frame {
    pub pts: f64,
    pub image: egui::ColorImage,
}

/// The glow's size: stretched across the window it's soft on its own.
pub const GLOW_SIZE: [usize; 2] = [32, 18];

/// The frame's colours at [`GLOW_SIZE`], as averages of a few pixels from each block.
pub fn glow_colors(frame: &egui::ColorImage) -> Vec<[f32; 3]> {
    let ([w, h], [gw, gh]) = (frame.size, GLOW_SIZE);
    let mut out = Vec::with_capacity(gw * gh);
    if w == 0 || h == 0 {
        return vec![[0.0; 3]; gw * gh];
    }
    for gy in 0..gh {
        for gx in 0..gw {
            let mut sum = [0.0f32; 3];
            for (ox, oy) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
                let (x, y) = ((gx * 4 + ox) * w / (gw * 4), (gy * 4 + oy) * h / (gh * 4));
                let c = frame.pixels[y * w + x];
                sum[0] += c.r() as f32 / 4.0;
                sum[1] += c.g() as f32 / 4.0;
                sum[2] += c.b() as f32 / 4.0;
            }
            out.push(sum);
        }
    }
    out
}

/// The part of a frame inside black bars that came with the video (a 4:3 video sent as 16:9,
/// a film letterboxed in it), as a fraction of the frame. `None` when the frame is too dark
/// at its edges to tell. Bars count only as wide on both sides, so a dark scene at one edge
/// doesn't crop the picture.
pub fn content_uv(frame: &egui::ColorImage) -> Option<egui::Rect> {
    let [w, h] = frame.size;
    if w < 32 || h < 32 || frame.pixels.len() < w * h {
        return None;
    }
    let dark = |c: egui::Color32| c.r().max(c.g()).max(c.b()) < 28;
    let col = |x: usize| (0..h).step_by((h / 48).max(1)).all(|y| dark(frame.pixels[y * w + x]));
    let row = |y: usize| (0..w).step_by((w / 64).max(1)).all(|x| dark(frame.pixels[y * w + x]));
    let (cap_x, cap_y) = (w / 4, h / 4);
    let left = (0..cap_x).take_while(|&x| col(x)).count();
    let right = (0..cap_x).take_while(|&x| col(w - 1 - x)).count();
    let top = (0..cap_y).take_while(|&y| row(y)).count();
    let bottom = (0..cap_y).take_while(|&y| row(h - 1 - y)).count();
    // Dark right across: a dark scene, not bars.
    if (left == cap_x && right == cap_x) || (top == cap_y && bottom == cap_y) {
        return None;
    }
    // A bar under 1% is the encoder's edge, not a bar. Past one, 2 px more for its soft edge.
    let bar = |a: usize, b: usize, size: usize| match a.min(b) {
        n if n * 100 < size => 0,
        n => (n + 2).min(size / 4),
    };
    let (x, y) = (bar(left, right, w), bar(top, bottom, h));
    Some(egui::Rect::from_min_max(
        egui::pos2(x as f32 / w as f32, y as f32 / h as f32),
        egui::pos2(1.0 - x as f32 / w as f32, 1.0 - y as f32 / h as f32),
    ))
}

#[derive(Default)]
struct Shared {
    frames: Mutex<VecDeque<Frame>>,
    /// Told when the UI takes frames (it looks every frame it draws), and when it stops:
    /// the decoding thread waits on it instead of looking every few milliseconds.
    taken: Condvar,
    stop: AtomicBool,
    failed: AtomicBool,
    /// Nothing shows it for now: the thread waits, whatever the clock does (`Player::rest`).
    resting: AtomicBool,
}

/// Without a word from the UI, a paused video's thread looks this often whether the clock
/// jumped (a seek the UI didn't draw a frame for).
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// The same for an animated cover, whose clock is the UI's alone: only in case.
const LOOP_LOOK_EVERY: Duration = Duration::from_secs(1);

impl Shared {
    /// Waits while `wait` holds for the frames, until the UI takes one, it stops, or
    /// `most` passes. Once only: the caller looks again (the clock may have jumped).
    fn nap(&self, wait: impl FnOnce(&VecDeque<Frame>) -> bool, most: Duration) {
        let frames = self.frames.lock().unwrap();
        // Under the lock, as `stop` and `took` tell under it too: no word goes missing.
        if self.stop.load(Ordering::Relaxed) || !wait(&frames) {
            return;
        }
        drop(self.taken.wait_timeout(frames, most).unwrap());
    }

    /// Waits for as long as it rests. Whether it did.
    fn rested(&self) -> bool {
        let resting = || self.resting.load(Ordering::Relaxed) && !self.stop.load(Ordering::Relaxed);
        if !resting() {
            return false;
        }
        drop(self.taken.wait_while(self.frames.lock().unwrap(), |_| resting()).unwrap());
        true
    }

    /// Sleeps for `dur`, waking early only when `stop` is set. Returns `true` if stopped.
    fn wait_stop(&self, dur: Duration) -> bool {
        let deadline = std::time::Instant::now() + dur;
        let mut frames = self.frames.lock().unwrap();
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return true;
            }
            let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) else {
                return false;
            };
            let (guard, res) = self.taken.wait_timeout(frames, left).unwrap();
            frames = guard;
            if res.timed_out() {
                return self.stop.load(Ordering::Relaxed);
            }
        }
    }

    /// The earliest frame still to show, or `last_out` with none waiting.
    fn showing_from(&self, last_out: f64) -> f64 {
        self.frames.lock().unwrap().front().map_or(last_out, |f| f.pts)
    }

    /// The UI looked for a frame: the thread sees to the room, or to a jumped clock.
    fn took(&self) {
        self.taken.notify_all();
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        // Taken and let go, so a thread between looking at `stop` and waiting has waited.
        drop(self.frames.lock().unwrap());
        self.taken.notify_all();
    }
}

/// Asks for the video's stream afresh, with a new URL, on the app's runtime. The URL is tied
/// to the address that resolved it, so the client that did comes along (a proxy may have
/// switched exits since the video started). It's told the URL that was refused.
pub type Refresh = Box<dyn Fn(&str) -> tokio::task::JoinHandle<anyhow::Result<(reqwest::Client, VideoStream)>> + Send>;

/// A video being decoded along with the audio. Stops when dropped.
pub struct Player {
    shared: Arc<Shared>,
    status: Arc<AudioStatus>,
    height: u32,
    live: bool,
}

impl Player {
    /// `hls_first`: whether visionOS's file URLs are refused partway here, so the video
    /// plays from its HLS segments; set when this finds that out itself.
    pub fn start(stream: VideoStream, status: Arc<AudioStatus>, refresh: Refresh, hls_first: Arc<AtomicBool>) -> Self {
        Self::start_with(Kind::for_videos(), crate::proxy::http_alone, stream, status, refresh, hls_first)
    }

    /// `http` makes the client for its requests, on its own thread.
    fn start_with(kind: Kind, http: fn() -> reqwest::Client, stream: VideoStream, status: Arc<AudioStatus>, refresh: Refresh, hls_first: Arc<AtomicBool>) -> Self {
        let height = stream.height;
        let live = stream.live;
        let shared = Arc::new(Shared::default());
        let (s, clock) = (shared.clone(), status.clone());
        std::thread::Builder::new()
            .name("video".into())
            .spawn(move || {
                // Stopped while asking for a fresh URL isn't a failure.
                if let Err(e) = run(kind, &stream, http(), &clock, &s, refresh, &hls_first)
                    && !s.stop.load(Ordering::Relaxed)
                {
                    log::warn!("video: {e:#}");
                    s.failed.store(true, Ordering::Relaxed);
                }
            })
            .expect("a thread for the video");
        Self { shared, status, height, live }
    }

    /// How tall the stream it plays is: the quality it plays at.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Whether this player decodes a live HLS broadcast rather than a seekable file.
    pub fn is_live(&self) -> bool {
        self.live
    }

    /// The frame to show now, if a newer one than the last is due.
    pub fn take_due(&self) -> Option<Frame> {
        let now = self.status.position_smooth().as_secs_f64();
        let mut frames = self.shared.frames.lock().unwrap();
        let mut due = None;
        while frames.front().is_some_and(|f| f.pts <= now) {
            due = frames.pop_front();
        }
        drop(frames);
        // Taken or not: a frame drawn is also when a seek or a resume shows.
        self.shared.took();
        due
    }

    /// Nothing shows it for now: no more is fetched or decoded until `resume`, which goes on
    /// where the clock is by then, sooner than one that starts over.
    pub fn rest(&self) {
        self.shared.resting.store(true, Ordering::Relaxed);
    }

    pub fn resting(&self) -> bool {
        self.shared.resting.load(Ordering::Relaxed)
    }

    pub fn resume(&self) {
        let now = self.status.position_smooth().as_secs_f64();
        // The pictures from before would flash by.
        let mut frames = self.shared.frames.lock().unwrap();
        frames.retain(|f| f.pts >= now - LATE);
        self.shared.resting.store(false, Ordering::Relaxed);
        drop(frames);
        self.shared.took();
    }

    /// It can't play: the picture stays.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop();
    }
}

/// The picture in `colors`. Not openh264's own `write_rgba8`, which takes every stream for
/// full range and BT.601: on YouTube's that lifts black to grey.
fn to_image(picture: Planes<'_>, colors: Colors) -> egui::ColorImage {
    let Planes { size: (w, h), y, u, v, strides: (ys, us, vs) } = picture;
    let m = colors.to_rgb();
    let mut pixels = vec![egui::Color32::BLACK; w * h];
    for (row, out) in pixels.chunks_exact_mut(w.max(1)).enumerate() {
        rgb_row(m, &y[row * ys..], &u[row / 2 * us..], &v[row / 2 * vs..], out);
    }
    egui::ColorImage { size: [w, h], source_size: egui::vec2(w as f32, h as f32), pixels }
}

/// One row of pixels, two at a time: each two share their colour (`u`, `v`). Written so
/// the compiler works out several pixels at once, which one at a time by index it doesn't:
/// at 1080p that took about as long as decoding the picture.
fn rgb_row(m: ToRgb, y: &[u8], u: &[u8], v: &[u8], out: &mut [egui::Color32]) {
    let w = out.len();
    for (((out, y), &u), &v) in out.as_chunks_mut::<2>().0.iter_mut().zip(y.as_chunks::<2>().0).zip(u).zip(v) {
        *out = [m.rgb(y[0] as i32, u, v), m.rgb(y[1] as i32, u, v)];
    }
    if w % 2 == 1 {
        out[w - 1] = m.rgb(y[w - 1] as i32, u[w / 2], v[w / 2]);
    }
}

/// The decoder's setup and the fragments, from the start of the file: its header, and the
/// index after it.
fn file_track(start: &[u8], stream: &VideoStream) -> anyhow::Result<(Track, Vec<Fragment>)> {
    let head = start.get(..=stream.init_end as usize).ok_or_else(|| anyhow::anyhow!("short header"))?;
    let index = start.get(stream.index.0 as usize..).ok_or_else(|| anyhow::anyhow!("short index"))?;
    let track = parse_track(find(head, &["moov"]).ok_or_else(|| anyhow::anyhow!("no moov"))?).ok_or_else(|| anyhow::anyhow!("not H.264 in MP4"))?;
    let fragments = find(index, &["sidx"]).and_then(|s| parse_index(s, stream.index.1 + 1)).filter(|f| !f.is_empty()).ok_or_else(|| anyhow::anyhow!("no index"))?;
    Ok((track, fragments))
}

/// 33-bit 90 kHz MPEG-TS timestamp wraparound period, in seconds.
const TS_WRAP: f64 = (1u64 << 33) as f64 / 90_000.0;
const TS_HALF_WRAP: f64 = TS_WRAP / 2.0;

/// Shortest signed delta `a - b` on the 33-bit 90 kHz MPEG-TS clock.
fn ts_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b) % TS_WRAP;
    if d > TS_HALF_WRAP {
        d -= TS_WRAP;
    } else if d < -TS_HALF_WRAP {
        d += TS_WRAP;
    }
    d
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LiveAnchor {
    media_ts: f64,
    audio_pos: f64,
    synced_to_audio: bool,
}

impl LiveAnchor {
    fn map(&self, raw_ts: f64) -> f64 {
        self.audio_pos + ts_diff(raw_ts, self.media_ts)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LiveAnchorStep {
    Decode { anchor: LiveAnchor, reset_decoder: bool },
    Rewind { seq: u64, anchor: LiveAnchor },
}

/// Segment sequence number corresponding to `clock` relative to a live audio sync anchor.
/// Allows negative offsets when heard playback trails emitted audio samples (e.g. Chromecast).
fn audio_target_seq(sync: crate::stream::LiveSync, clock: f64, target_duration_s: f64) -> u64 {
    let delta = ((clock - sync.audio_pos) / target_duration_s.max(1.0)).floor();
    if delta >= 0.0 {
        sync.seq.saturating_add(delta as u64)
    } else {
        sync.seq.saturating_sub((-delta) as u64)
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_live_anchor(
    prev: Option<LiveAnchor>,
    seq: u64,
    first: u64,
    unit_pts: f64,
    target_duration_s: f64,
    clock: f64,
    sync: Option<crate::stream::LiveSync>,
    reset_decoder: bool,
) -> LiveAnchorStep {
    let clock_fallback = || {
        let max_ahead = (target_duration_s * 3.0).max(3.0);
        if let Some(old) = prev.filter(|o| !o.synced_to_audio) {
            let m = old.map(unit_pts);
            if m >= clock - 2.0 && m <= clock + max_ahead {
                return LiveAnchorStep::Decode { anchor: old, reset_decoder };
            }
        }
        LiveAnchorStep::Decode {
            anchor: LiveAnchor { media_ts: unit_pts, audio_pos: clock, synced_to_audio: false },
            reset_decoder: reset_decoder || prev.is_some(),
        }
    };
    if let Some(s @ crate::stream::LiveSync { audio_pos, media_ts: Some(ts), .. }) = sync {
        let candidate = LiveAnchor { media_ts: ts, audio_pos, synced_to_audio: true };
        let mapped = candidate.map(unit_pts);
        let max_ahead = (target_duration_s * 1.5).max(3.0);
        let max_behind = (target_duration_s * 2.0).max(2.0);
        if mapped > clock + max_ahead {
            let audio_target = audio_target_seq(s, clock, target_duration_s);
            if audio_target >= first && audio_target < seq {
                LiveAnchorStep::Rewind { seq: audio_target, anchor: candidate }
            } else {
                clock_fallback()
            }
        } else if mapped < clock - max_behind {
            let audio_target = audio_target_seq(s, clock, target_duration_s);
            if audio_target > seq && audio_target - seq < crate::stream::MAX_LIVE_SEGMENTS as u64 {
                LiveAnchorStep::Rewind { seq: audio_target, anchor: candidate }
            } else {
                clock_fallback()
            }
        } else {
            match prev {
                Some(old) if old.synced_to_audio && (ts_diff(ts, old.media_ts) - (audio_pos - old.audio_pos)).abs() <= 0.75 => {
                    LiveAnchorStep::Decode { anchor: old, reset_decoder }
                }
                Some(_) => LiveAnchorStep::Decode { anchor: candidate, reset_decoder: true },
                None => LiveAnchorStep::Decode { anchor: candidate, reset_decoder },
            }
        }
    } else {
        let max_ahead = (target_duration_s * 3.0).max(3.0);
        if let Some(old) = prev
            && (clock - 2.0..=clock + max_ahead).contains(&old.map(unit_pts))
        {
            return LiveAnchorStep::Decode { anchor: old, reset_decoder };
        }
        LiveAnchorStep::Decode {
            anchor: LiveAnchor { media_ts: unit_pts, audio_pos: clock, synced_to_audio: false },
            reset_decoder: reset_decoder || prev.is_some(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LiveStep {
    Fetch { seq: u64, reset_decoder: bool },
    Wait,
    Ended,
}

fn pick_live_seq(
    next_seq: Option<u64>,
    first: u64,
    len: u64,
    ended: bool,
    target_duration_s: f64,
    clock: f64,
    sync: Option<crate::stream::LiveSync>,
) -> LiveStep {
    if len == 0 {
        return if ended { LiveStep::Ended } else { LiveStep::Wait };
    }
    let end = first + len;
    let audio_target = sync.map(|s| audio_target_seq(s, clock, target_duration_s));
    match next_seq {
        None => {
            let seq = match audio_target {
                Some(target) => target.clamp(first, end - 1),
                None => end - len.min(3),
            };
            LiveStep::Fetch { seq, reset_decoder: false }
        }
        Some(cur) => {
            let resumed = crate::stream::resumes_at(cur, first, len);
            if resumed != cur {
                return LiveStep::Fetch { seq: resumed, reset_decoder: true };
            }
            if cur < first {
                let seq = audio_target.map_or(first, |t| t.clamp(first, end - 1));
                return LiveStep::Fetch { seq, reset_decoder: true };
            }
            if let Some(t) = audio_target
                && t > cur + 2
                && t < end
            {
                return LiveStep::Fetch { seq: t, reset_decoder: true };
            }
            if cur >= end {
                if ended { LiveStep::Ended } else { LiveStep::Wait }
            } else {
                LiveStep::Fetch { seq: cur, reset_decoder: false }
            }
        }
    }
}

fn block_on_stop_aware<T>(rt: &tokio::runtime::Runtime, shared: &Shared, fut: impl std::future::Future<Output = T>) -> Option<T> {
    if shared.stop.load(Ordering::Relaxed) {
        return None;
    }
    let mut fut = std::pin::pin!(fut);
    rt.block_on(async {
        loop {
            if let Ok(done) = tokio::time::timeout(LOOK_EVERY, &mut fut).await {
                return Some(done);
            }
            if shared.stop.load(Ordering::Relaxed) {
                return None;
            }
        }
    })
}

fn put_up_live(picture: Planes<'_>, pts: f64, clock: f64, colors: Colors, shared: &Shared, reached: &mut Reached) -> ControlFlow<Halt> {
    reached.last_out = pts;
    if pts < clock - LATE || pts <= reached.skip_to {
        return ControlFlow::Continue(());
    }
    let frame = Frame { pts, image: to_image(picture, colors) };
    loop {
        if shared.stop.load(Ordering::Relaxed) {
            return ControlFlow::Break(Halt::Stop);
        }
        if shared.frames.lock().unwrap().len() < READY {
            break;
        }
        shared.nap(|f| f.len() >= READY, LOOK_EVERY);
    }
    shared.frames.lock().unwrap().push_back(frame);
    reached.pushed = pts;
    if let Some((since, from)) = reached.waiting_since.take() {
        log::info!("video: picture {:.0} ms after starting at {from:.1} s", since.elapsed().as_secs_f64() * 1000.0);
    }
    ControlFlow::Continue(())
}

/// Live HLS segments prefetched ahead of the one currently decoding.
const LIVE_AHEAD: usize = 2;
/// Backoff between consecutive live HLS playlist/segment failures.
const LIVE_RETRY_WAIT: Duration = Duration::from_secs(2);
/// Consecutive failures before giving up on a live HLS stream (7 waits x 2 s >= 14 s).
const LIVE_MAX_FAILURES: u32 = 8;

enum LiveItem {
    Segment { seq: u64, first: u64, target_duration_s: f64, reset_decoder: bool, data: bytes::Bytes },
    Ended,
    Failed(anyhow::Error),
}

struct LivePipeState {
    queue: VecDeque<LiveItem>,
    rewind_to: Option<u64>,
    closed: bool,
}

struct LivePipe {
    state: Mutex<LivePipeState>,
    cv: Condvar,
}

impl LivePipe {
    fn new() -> Self {
        Self { state: Mutex::new(LivePipeState { queue: VecDeque::new(), rewind_to: None, closed: false }), cv: Condvar::new() }
    }

    fn wait_room(&self, shared: &Shared) -> bool {
        let mut state = self.state.lock().unwrap();
        loop {
            if shared.stop.load(Ordering::Relaxed) || state.closed {
                return false;
            }
            if state.queue.len() < LIVE_AHEAD || state.rewind_to.is_some() {
                return true;
            }
            state = self.cv.wait_timeout(state, Duration::from_millis(50)).unwrap().0;
        }
    }

    fn push(&self, item: LiveItem) {
        let mut state = self.state.lock().unwrap();
        let stale = state.rewind_to.is_some() && matches!(item, LiveItem::Segment { .. });
        if !state.closed && !stale {
            state.queue.push_back(item);
            self.cv.notify_all();
        }
    }

    fn pop(&self, shared: &Shared) -> Option<LiveItem> {
        let mut state = self.state.lock().unwrap();
        loop {
            if shared.stop.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(item) = state.queue.pop_front() {
                self.cv.notify_all();
                return Some(item);
            }
            if state.closed {
                return None;
            }
            state = self.cv.wait_timeout(state, Duration::from_millis(50)).unwrap().0;
        }
    }

    fn rewind(&self, seq: u64) {
        let mut state = self.state.lock().unwrap();
        // Keep terminal Ended/Failed items so a rewind after the fetcher exits cannot deadlock pop().
        state.queue.retain(|item| !matches!(item, LiveItem::Segment { .. }));
        state.rewind_to = Some(seq);
        self.cv.notify_all();
    }

    fn take_rewind(&self) -> Option<u64> {
        self.state.lock().unwrap().rewind_to.take()
    }

    fn close(&self) {
        self.state.lock().unwrap().closed = true;
        self.cv.notify_all();
    }

    fn is_closed(&self) -> bool {
        self.state.lock().unwrap().closed
    }
}

fn run_live_hls(mut kind: Kind, stream: &VideoStream, mut http: reqwest::Client, status: &AudioStatus, shared: &Shared, refresh: Refresh) -> anyhow::Result<()> {
    let mut track = Track { params: Vec::new(), nal_len: 4, timescale: 90_000, default_duration: 0, start: 0, colors: Colors::default() };
    let mut colors_known = false;
    let mut decoder = new_decoder(&mut kind, &track)?;
    log::info!("video: live HLS {}x{}, decoded by {kind}", stream.width, stream.height);

    let pipe = LivePipe::new();
    let pipe = &pipe;
    std::thread::scope(|scope| {
        let fetcher = scope.spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    pipe.push(LiveItem::Failed(e.into()));
                    return;
                }
            };
            let mut media_url = stream.url.clone();
            let mut user_agent = stream.user_agent.clone();
            let renewal = Renewal { stream, refresh: &refresh, shared, count: Cell::new(0) };
            let mut next_seq: Option<u64> = None;
            let mut consecutive_playlist_failures = 0u32;
            let mut consecutive_seg_failures = 0u32;

            let wait_sync_until = std::time::Instant::now() + Duration::from_secs(5);
            while status.live_sync().is_none() && std::time::Instant::now() < wait_sync_until {
                if pipe.is_closed() || shared.wait_stop(Duration::from_millis(50)) {
                    return;
                }
            }

            'poll: while !shared.stop.load(Ordering::Relaxed) && !pipe.is_closed() {
                if !pipe.wait_room(shared) {
                    return;
                }
                let Some(got) = block_on_stop_aware(&rt, shared, crate::innertube::hls_live_playlist(&http, &media_url, &user_agent)) else {
                    return;
                };
                let playlist = match got {
                    Ok(p) => {
                        consecutive_playlist_failures = 0;
                        p
                    }
                    Err(e) => {
                        consecutive_playlist_failures += 1;
                        if (crate::stream::is_forbidden(&e) || matches!(consecutive_playlist_failures, 2 | 3 | 5 | 6))
                            && let Some((fresh_http, fresh)) = renewal.renew(&rt, &media_url, renewal.for_file())
                        {
                            media_url = fresh.url;
                            http = fresh_http;
                            user_agent = fresh.user_agent;
                            continue;
                        }
                        if consecutive_playlist_failures >= LIVE_MAX_FAILURES {
                            pipe.push(LiveItem::Failed(e.context("live HLS video playlist failed")));
                            return;
                        }
                        log::warn!("video: live HLS playlist failed ({e:#}); retrying");
                        if shared.wait_stop(LIVE_RETRY_WAIT) {
                            return;
                        }
                        continue;
                    }
                };
                let target_duration_s = playlist.target_duration_s;
                let playlist_at = std::time::Instant::now();
                let mut fetched_from_playlist = false;

                loop {
                    if shared.stop.load(Ordering::Relaxed) || pipe.is_closed() {
                        return;
                    }
                    if let Some(target) = pipe.take_rewind() {
                        next_seq = Some(target);
                    }
                    if !pipe.wait_room(shared) {
                        return;
                    }
                    if let Some(target) = pipe.take_rewind() {
                        next_seq = Some(target);
                    }
                    let clock = status.position_smooth().as_secs_f64();
                    match pick_live_seq(next_seq, playlist.media_sequence, playlist.segments.len() as u64, playlist.ended, target_duration_s, clock, status.live_sync()) {
                        LiveStep::Ended => {
                            pipe.push(LiveItem::Ended);
                            return;
                        }
                        LiveStep::Wait => {
                            let poll_wait = Duration::from_secs_f64((target_duration_s * 0.5).clamp(1.0, 4.0));
                            if !fetched_from_playlist {
                                let left = poll_wait.saturating_sub(playlist_at.elapsed());
                                if !left.is_zero() && shared.wait_stop(left) {
                                    return;
                                }
                            }
                            break;
                        }
                        LiveStep::Fetch { seq, reset_decoder } => {
                            let mut seg_url = playlist.segments[(seq - playlist.media_sequence) as usize].1.clone();
                            let mut tried_alt = false;
                            let segment = loop {
                                let fut = async {
                                    http.get(&seg_url)
                                        .header("User-Agent", &user_agent)
                                        .timeout(Duration::from_secs(15))
                                        .send()
                                        .await
                                        .and_then(reqwest::Response::error_for_status)
                                        .map_err(reqwest::Error::without_url)?
                                        .bytes()
                                        .await
                                        .map_err(reqwest::Error::without_url)
                                };
                                let Some(res) = block_on_stop_aware(&rt, shared, fut) else {
                                    return;
                                };
                                match res.map_err(anyhow::Error::from) {
                                    Ok(bytes) => break Some(bytes),
                                    Err(e) if !tried_alt && unresponsive(&e) && crate::stream::second_host(&seg_url).is_some() => {
                                        tried_alt = true;
                                        if let Some(alt) = crate::stream::second_host(&seg_url) {
                                            log::warn!("video: live host unreachable, trying the other one YouTube named");
                                            seg_url = alt;
                                            continue;
                                        }
                                        break None;
                                    }
                                    Err(e) if crate::stream::is_forbidden(&e) => {
                                        if let Some((fresh_http, fresh)) = renewal.renew(&rt, &seg_url, renewal.for_file()) {
                                            media_url = fresh.url;
                                            http = fresh_http;
                                            user_agent = fresh.user_agent;
                                        } else {
                                            consecutive_seg_failures += 1;
                                            if consecutive_seg_failures >= LIVE_MAX_FAILURES {
                                                pipe.push(LiveItem::Failed(e.context("live HLS video segment forbidden")));
                                                return;
                                            }
                                            if shared.wait_stop(LIVE_RETRY_WAIT) {
                                                return;
                                            }
                                        }
                                        break None;
                                    }
                                    Err(e) => {
                                        consecutive_seg_failures += 1;
                                        if consecutive_seg_failures >= LIVE_MAX_FAILURES {
                                            pipe.push(LiveItem::Failed(e.context("live HLS video segment failed")));
                                            return;
                                        }
                                        log::warn!("video: live HLS segment {seq} failed ({e:#}); retrying");
                                        if shared.wait_stop(LIVE_RETRY_WAIT) {
                                            return;
                                        }
                                        break None;
                                    }
                                }
                            };
                            let Some(segment) = segment else {
                                continue 'poll;
                            };
                            consecutive_seg_failures = 0;
                            renewal.count.set(0);
                            fetched_from_playlist = true;
                            next_seq = Some(seq + 1);
                            pipe.push(LiveItem::Segment { seq, first: playlist.media_sequence, target_duration_s, reset_decoder, data: segment });
                        }
                    }
                }
            }
        });

        let mut anchor: Option<LiveAnchor> = None;
        let start_clock = status.position_smooth().as_secs_f64();
        let mut reached = Reached::start(start_clock, start_clock);

        let decoded = (|| -> anyhow::Result<()> {
            while let Some(item) = pipe.pop(shared) {
                match item {
                    LiveItem::Failed(e) => return Err(e),
                    LiveItem::Ended => {
                        let clock = status.position_smooth().as_secs_f64();
                        if !decoder.drained() {
                            let put_up = |picture: Planes<'_>, pts| put_up_live(picture, pts, clock, track.colors, shared, &mut reached);
                            let _ = decoder.drain(put_up);
                        }
                        while !shared.wait_stop(LOOK_EVERY) {}
                        return Ok(());
                    }
                    LiveItem::Segment { seq, first, target_duration_s, reset_decoder, data } => {
                        let units = match crate::hls::unpack_video(&data) {
                            Ok(u) if !u.is_empty() => u,
                            Ok(_) => continue,
                            Err(e) => {
                                log::warn!("video: skipping damaged live HLS segment {seq} ({e:#})");
                                continue;
                            }
                        };
                        if !colors_known && let Some(colors) = units.iter().flat_map(|u| split_annex_b(&u.data)).find_map(sps_colors) {
                            (track.colors, colors_known) = (colors, true);
                        }

                        let clock = status.position_smooth().as_secs_f64();
                        let active_anchor = match resolve_live_anchor(anchor, seq, first, units[0].pts, target_duration_s, clock, status.live_sync(), reset_decoder) {
                            LiveAnchorStep::Rewind { seq: target_seq, anchor: cand } => {
                                anchor = Some(cand);
                                decoder = new_decoder(&mut kind, &track)?;
                                shared.frames.lock().unwrap().clear();
                                reached = Reached::start(clock, clock);
                                pipe.rewind(target_seq);
                                continue;
                            }
                            LiveAnchorStep::Decode { anchor: active_anchor, reset_decoder: need_reset } => {
                                anchor = Some(active_anchor);
                                if need_reset {
                                    decoder = new_decoder(&mut kind, &track)?;
                                    shared.frames.lock().unwrap().clear();
                                    reached = Reached::start(clock, clock);
                                }
                                active_anchor
                            }
                        };

                        let (bytes, mut samples) = hls_samples(&units, 0.0);
                        for (sample, unit) in samples.iter_mut().zip(&units) {
                            sample.pts = active_anchor.map(unit.pts);
                        }
                        'segment: loop {
                            for sample in &samples {
                                let Some(data) = bytes.get(sample.at..sample.at + sample.size) else { break };
                                let clock = status.position_smooth().as_secs_f64();
                                if (sample.pts < clock - LATE || sample.pts <= reached.skip_to) && disposable(data, 4) {
                                    continue;
                                }
                                let put_up = |picture: Planes<'_>, pts| put_up_live(picture, pts, clock, track.colors, shared, &mut reached);
                                match halted(decoder.send(&annex_b(data, 4), sample.pts, put_up)) {
                                    None => {}
                                    Some(Halt::Stop) => return Ok(()),
                                    Some(Halt::Seek(_)) => {}
                                    Some(Halt::Failed(e)) => {
                                        if kind != Kind::OpenH264 {
                                            log::warn!("video: {kind} failed on live segment {seq} ({e:#}); on with {}", Kind::OpenH264);
                                            kind = Kind::OpenH264;
                                            decoder = new_decoder(&mut kind, &track)?;
                                            reached.go_over_again(clock);
                                            continue 'segment;
                                        }
                                        return Err(e);
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
            Ok(())
        })();
        pipe.close();
        let _ = fetcher.join();
        decoded
    })
}

fn run(mut kind: Kind, stream: &VideoStream, http: reqwest::Client, status: &AudioStatus, shared: &Shared, refresh: Refresh, hls_first: &AtomicBool) -> anyhow::Result<()> {
    if stream.live {
        return run_live_hls(kind, stream, http, status, shared, refresh);
    }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    // One for all of the video's requests: once on the second host, each goes there.
    let url = RefCell::new(stream.url.clone());
    let http = RefCell::new(http);
    let user_agent = RefCell::new(stream.user_agent.clone());
    let renewal = Renewal { stream, refresh: &refresh, shared, count: Cell::new(0) };
    // The HLS master playlist of the latest URL the file came at: a refresh brings its own.
    let master = RefCell::new(stream.hls.clone());
    let download = |from: u64, to: u64| Download { rt: &rt, http: &http, url: &url, user_agent: &user_agent, master: &master, renewal: &renewal, from, to, resp: None, tries: 0 };
    // The video's HLS segments, as fragments (their starts) and URLs.
    let load_hls = |master: &str| -> anyhow::Result<(Vec<Fragment>, Vec<String>)> {
        let segments = rt.block_on(crate::innertube::hls_video(&http.borrow(), master, &user_agent.borrow(), stream.height))?;
        Ok(segments.into_iter().map(|(start, url)| (Fragment { offset: 0, size: 0, start }, url)).unzip())
    };
    // The header and the index after it, in one request: the file's first bytes, which
    // come even where the rest of it is refused.
    let (mut track, mut fragments) = match download(0, stream.index.1).all().and_then(|start| file_track(&start, stream)) {
        Ok(found) => found,
        Err(e) if stream.hls.is_some() && !shared.stop.load(Ordering::Relaxed) => {
            // The segments carry their own setup, before each picture everything after starts from.
            log::warn!("video: no header from the file ({e:#}); playing HLS");
            (Track { params: Vec::new(), nal_len: 4, timescale: 90_000, default_duration: 0, start: 0, colors: Colors::default() }, Vec::new())
        }
        Err(e) => return Err(e),
    };
    let header = !fragments.is_empty();
    if header {
        log::info!("video: {}x{}, {} fragments", stream.width, stream.height, fragments.len());
    }
    // Each segment's URL, while playing those.
    let mut hls: Option<Vec<String>> = None;
    // What comes off the segments' times to make them the file's: their pictures show a frame
    // later, where the file's edit list takes the delay B-frames make back out.
    let mut delay = header.then(|| track.start as f64 / track.timescale.max(1) as f64);
    // And should their clock not start at 0 as the playlist's does, how far off it is.
    let mut shift = None;
    let mut colors_known = header;
    if let Some(master) = stream.hls.as_deref()
        && (!header || hls_first.load(Ordering::Relaxed))
    {
        // (A playlist that reads has segments: `hls::media_playlist`.)
        match load_hls(master) {
            Ok((f, urls)) => {
                if header {
                    log::info!("video: visionOS file streams are refused here; playing HLS");
                }
                (fragments, hls) = (f, Some(urls));
            }
            Err(e) if !header => return Err(e),
            Err(e) => log::warn!("video: HLS: {e:#}; playing the file"),
        }
    }

    let mut decoder = new_decoder(&mut kind, &track)?;
    log::info!("video: decoded by {kind}");
    let mut next = fragment_at(&fragments, status.position_smooth().as_secs_f64());
    let mut reached = Reached::start(fragments[next].start, fragments[next].start);
    // What came up deeper in.
    let mut halt = None;
    'play: while !shared.stop.load(Ordering::Relaxed) {
        if shared.rested() && shared.stop.load(Ordering::Relaxed) {
            break;
        }
        let clock = status.position_smooth().as_secs_f64();
        let seek = match halt.take() {
            None => seek_target(&fragments, next, clock, shared.showing_from(reached.last_out)),
            Some(Halt::Seek(at)) => Some(at),
            Some(Halt::Stop) => break,
            Some(Halt::Failed(e)) => {
                log::warn!("video: {kind} failed at {:.1} s ({e:#}); on with {}", reached.last_out, Kind::OpenH264);
                kind = Kind::OpenH264;
                decoder = new_decoder(&mut kind, &track)?;
                // From the last picture that came out, not the last one that went in.
                next = fragment_at(&fragments, reached.last_out);
                reached.go_over_again(clock);
                None
            }
        };
        if let Some(at) = seek {
            next = at;
            reached = Reached::start(fragments[at].start, clock);
            decoder = new_decoder(&mut kind, &track)?;
            shared.frames.lock().unwrap().clear();
        }
        if next >= fragments.len() && !decoder.drained() {
            // The last pictures, which the decoder holds back until it's told there are no more.
            let put_up = |picture: Planes<'_>, pts| put_up(picture, pts, clock, track.colors, shared, status, &fragments, next - 1, &mut reached);
            halt = halted(decoder.drain(put_up));
            continue;
        }
        if next >= fragments.len() {
            // All decoded: only a seek back starts it again.
            shared.nap(|_| true, LOOK_EVERY);
            continue;
        }
        if shared.frames.lock().unwrap().len() >= READY {
            shared.nap(|f| f.len() >= READY, LOOK_EVERY);
            continue;
        }
        let f = fragments[next];
        next += 1;
        // Decoded as it arrives: each picture once its bytes are in, not after all of them.
        let mut dl = hls.is_none().then(|| download(f.offset, f.offset + f.size as u64 - 1));
        let (mut bytes, mut done) = (Vec::with_capacity(f.size as usize), 0);
        // An HLS segment's samples come whole, after their length in 4 bytes.
        let nal_len = if hls.is_some() { 4 } else { track.nal_len };
        loop {
            let (more, samples) = match (&mut dl, &mut hls) {
                (Some(dl), _) => match dl.more(&mut bytes) {
                    Ok(more) => (more, parse_fragment(&bytes, &track)),
                    // Refused even at fresh URLs: on from the same place in its segments.
                    Err(e) if crate::stream::is_forbidden(&e) && !shared.stop.load(Ordering::Relaxed) && let Some(latest) = master.borrow().clone() => {
                        let (segments, urls) = match load_hls(&latest) {
                            Ok(found) => found,
                            Err(hls_e) => return Err(e.context(format!("and HLS: {hls_e:#}"))),
                        };
                        // A refresh that failed says nothing of the next file.
                        if renewal.used_up(renewal.for_file()) && !hls_first.swap(true, Ordering::Relaxed) {
                            log::warn!("visionOS file streams are refused here partway; playing HLS from now on");
                        }
                        log::warn!("video: file refused at {:.1} s; playing HLS from there", f.start);
                        // What the decoder still holds back comes before that. (Should it fail
                        // here, or the clock jump, the pictures say where to go on.) Only up to
                        // this fragment: of its own, there may be some missing in between.
                        let clock = status.position_smooth().as_secs_f64();
                        let put_up = |picture: Planes<'_>, pts| {
                            if pts > f.start - 0.001 {
                                return ControlFlow::Continue(());
                            }
                            put_up(picture, pts, clock, track.colors, shared, status, &fragments, next - 1, &mut reached)
                        };
                        halt = halted(decoder.drain(put_up)).filter(|h| !matches!(h, Halt::Seek(_)));
                        if halt.is_some() {
                            (fragments, hls) = (segments, Some(urls));
                            continue 'play;
                        }
                        // Segment i is fragment i; should the two not line up, the one that has its start.
                        next = if segments.len() == fragments.len() { next - 1 } else { fragment_at(&segments, f.start + 0.05) };
                        (fragments, hls) = (segments, Some(urls));
                        // From that segment's first picture, which needs nothing before it.
                        decoder = new_decoder(&mut kind, &track)?;
                        reached.go_over_again(f.start);
                        continue 'play;
                    }
                    Err(e) => return Err(e),
                },
                (None, Some(urls)) => {
                    let segment = hls_segment(&rt, &http, &user_agent, &renewal, urls, next - 1)?;
                    let units = crate::hls::unpack_video(&segment)?;
                    let delay = *delay.get_or_insert(units[0].pts - units[0].dts);
                    let shift = *shift.get_or_insert_with(|| {
                        let off = units[0].dts - f.start;
                        if off.abs() <= 1.0 {
                            return 0.0;
                        }
                        log::info!("video: HLS times run {off:.3} s from the playlist's; taken off");
                        off
                    });
                    if !colors_known && let Some(colors) = units.iter().flat_map(|u| split_annex_b(&u.data)).find_map(sps_colors) {
                        (track.colors, colors_known) = (colors, true);
                    }
                    let (segment, samples) = hls_samples(&units, delay + shift);
                    bytes = segment;
                    (false, samples)
                }
                (None, None) => unreachable!("a fragment of the file is downloaded"),
            };
            while let Some(sample) = samples.get(done).filter(|s| s.at + s.size <= bytes.len()) {
                done += 1;
                let data = &bytes[sample.at..sample.at + sample.size];
                let clock = status.position_smooth().as_secs_f64();
                // Skipped through: on from the fragment the clock is in.
                if let Some(at) = seek_target(&fragments, next - 1, clock, shared.showing_from(reached.last_out)) {
                    halt = Some(Halt::Seek(at));
                    continue 'play;
                }
                // Catching up (starting, or after a seek): a picture nothing else is made
                // from needn't be decoded to get to the ones that show. About half the work.
                if (sample.pts < clock - LATE || sample.pts <= reached.skip_to) && disposable(data, nal_len) {
                    continue;
                }
                let put_up = |picture: Planes<'_>, pts| put_up(picture, pts, clock, track.colors, shared, status, &fragments, next - 1, &mut reached);
                halt = halted(decoder.send(&annex_b(data, nal_len), sample.pts, put_up));
                if halt.is_some() {
                    continue 'play;
                }
            }
            if !more {
                break;
            }
        }
    }
    Ok(())
}

/// Segment `i` of the video's HLS, whole. As [`Download`] does: the second host for one
/// that doesn't answer, three tries, and fresh URLs (the segments of a fresh playlist) for
/// refused ones.
fn hls_segment(rt: &tokio::runtime::Runtime, http: &RefCell<reqwest::Client>, user_agent: &RefCell<String>, renewal: &Renewal<'_>, urls: &mut Vec<String>, i: usize) -> anyhow::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        let got = rt.block_on(async {
            let request = http.borrow().get(&urls[i]).header("User-Agent", user_agent.borrow().as_str());
            request.timeout(Duration::from_secs(30)).send().await?.error_for_status()?.bytes().await
        });
        // Errors leave the URL out: it carries the client's IP address and signatures (logs).
        let e = match got.map_err(|e: reqwest::Error| anyhow::Error::from(e.without_url())) {
            Ok(segment) => {
                renewal.count.set(0);
                return Ok(segment.into());
            }
            Err(e) => e,
        };
        // Not a try lost: the first host was never going to answer. Each segment goes there.
        if unresponsive(&e) && crate::stream::second_host(&urls[i]).is_some() {
            log::warn!("video host unreachable or not answering, trying the other one YouTube named");
            for url in urls.iter_mut() {
                if let Some(next) = crate::stream::second_host(url) {
                    *url = next;
                }
            }
            continue;
        }
        if crate::stream::is_forbidden(&e) {
            let Some((fresh_http, fresh)) = renewal.renew(rt, &urls[i], MAX_REFRESHES) else { return Err(e) };
            let Some(master) = fresh.hls.as_deref() else { return Err(e) };
            let segments = match rt.block_on(crate::innertube::hls_video(&fresh_http, master, &fresh.user_agent, fresh.height)) {
                Ok(segments) => segments,
                Err(hls_e) => return Err(e.context(format!("and HLS: {hls_e:#}"))),
            };
            // What's decoded so far, and where each segment starts, are the first one's.
            if segments.len() != urls.len() {
                return Err(e.context("and the HLS video changed segments"));
            }
            *urls = segments.into_iter().map(|(_, url)| url).collect();
            *http.borrow_mut() = fresh_http;
            *user_agent.borrow_mut() = fresh.user_agent;
            continue;
        }
        tries += 1;
        if tries >= 3 {
            return Err(e);
        }
    }
}

/// A decoder for `track`: `kind`'s, or OpenH264 if that doesn't start, which `kind` is then.
fn new_decoder(kind: &mut Kind, track: &Track) -> anyhow::Result<Decoder> {
    match Decoder::new(*kind, &track.params) {
        Err(e) if *kind != Kind::OpenH264 => {
            log::warn!("video: {kind} didn't start ({e:#}); on with {}", Kind::OpenH264);
            *kind = Kind::OpenH264;
            Decoder::new(*kind, &track.params)
        }
        made => made,
    }
}

/// Where a video's pictures have got to, since it started or started over.
struct Reached {
    /// The last one out of the decoder: with none waiting to show, where the picture is.
    last_out: f64,
    /// The last one put up to show, and the one up to which they're shown already: going
    /// over to HLS or to another decoder partway through a fragment, its start is decoded
    /// again.
    pushed: f64,
    skip_to: f64,
    /// Since when, and from where, until there's a picture: for the log.
    waiting_since: Option<(std::time::Instant, f64)>,
}

impl Reached {
    /// Nothing yet of the fragment that starts at `fragment`, for the clock at `clock`.
    fn start(fragment: f64, clock: f64) -> Self {
        Self { last_out: fragment, pushed: f64::NEG_INFINITY, skip_to: f64::NEG_INFINITY, waiting_since: Some((std::time::Instant::now(), clock)) }
    }

    /// From the start of a fragment some of whose pictures may be up already, at `at`.
    fn go_over_again(&mut self, at: f64) {
        self.skip_to = self.pushed;
        self.waiting_since = Some((std::time::Instant::now(), at));
    }
}

/// Why no more of a stretch's pictures are wanted.
enum Halt {
    Stop,
    /// The clock jumped: over from this fragment.
    Seek(usize),
    /// The decoder did: on with OpenH264, from the last picture that came out.
    Failed(anyhow::Error),
}

fn halted(decoded: anyhow::Result<ControlFlow<Halt>>) -> Option<Halt> {
    match decoded {
        Ok(flow) => flow.break_value(),
        Err(e) => Some(Halt::Failed(e)),
    }
}

/// Puts up a picture out of the decoder once there's room for it, if it isn't too late for
/// `clock`, the time its bytes went in at. `current`: the fragment being decoded.
#[allow(clippy::too_many_arguments)]
fn put_up(picture: Planes<'_>, pts: f64, clock: f64, colors: Colors, shared: &Shared, status: &AudioStatus, fragments: &[Fragment], current: usize, reached: &mut Reached) -> ControlFlow<Halt> {
    reached.last_out = pts;
    if pts < clock - LATE || pts <= reached.skip_to {
        return ControlFlow::Continue(());
    }
    let frame = Frame { pts, image: to_image(picture, colors) };
    // Paused, or decoding ahead: wait with this frame for room.
    loop {
        let rested = shared.rested();
        if shared.stop.load(Ordering::Relaxed) {
            return ControlFlow::Break(Halt::Stop);
        }
        let now = status.position_smooth().as_secs_f64();
        if let Some(at) = seek_target(fragments, current, now, shared.showing_from(pts).min(pts)) {
            return ControlFlow::Break(Halt::Seek(at));
        }
        if rested && pts < now - LATE {
            return ControlFlow::Continue(());
        }
        if shared.frames.lock().unwrap().len() < READY {
            break;
        }
        shared.nap(|f| f.len() >= READY, LOOK_EVERY);
    }
    shared.frames.lock().unwrap().push_back(frame);
    reached.pushed = pts;
    if let Some((since, from)) = reached.waiting_since.take() {
        log::info!("video: picture {:.0} ms after starting at {from:.1} s", since.elapsed().as_secs_f64() * 1000.0);
    }
    ControlFlow::Continue(())
}

/// Where to start decoding over when the clock has jumped: back before what's waiting to
/// show, or on past the fragment being decoded, `current` (decoding the rest of it would
/// only make pictures too late to show, and each fragment starts with one of its own).
fn seek_target(fragments: &[Fragment], current: usize, clock: f64, showing_from: f64) -> Option<usize> {
    let at = fragment_at(fragments, clock);
    (clock < showing_from - SEEK_BACK || (at > current && current < fragments.len())).then_some(at)
}

/// Whether nothing is decoded from this sample's picture (`nal_ref_idc` 0 on all of its
/// slices): it can be left out when it wouldn't show anyway.
fn disposable(sample: &[u8], nal_len: usize) -> bool {
    let (mut i, mut slices) = (0, 0);
    while i + nal_len <= sample.len() {
        let len = sample[i..i + nal_len].iter().fold(0usize, |n, b| n << 8 | *b as usize);
        i += nal_len;
        let Some(&header) = sample.get(i) else { break };
        // Coded slices: 1, and 5 for the pictures everything after starts from.
        if matches!(header & 0x1f, 1 | 5) {
            if header >> 5 & 3 != 0 {
                return false;
            }
            slices += 1;
        }
        i += len;
    }
    slices > 0
}

/// Fresh URLs for a video whose URL is refused partway, as the audio gets them.
struct Renewal<'a> {
    stream: &'a VideoStream,
    refresh: &'a Refresh,
    shared: &'a Shared,
    /// Fresh URLs since any bytes came: past so many (`for_file`) another won't help either.
    count: Cell<u32>,
}

impl Renewal<'_> {
    /// How many fresh URLs the file gets, as the audio's does.
    fn for_file(&self) -> u32 {
        if self.stream.made_for.is_some() { VISIONOS_REFRESHES } else { MAX_REFRESHES }
    }

    /// Whether `most` fresh URLs were refused in a row.
    fn used_up(&self, most: u32) -> bool {
        self.count.get() >= most
    }

    /// The very same file at a fresh URL, for the `refused` one, and the client to fetch it with; `None` when there's none to be had, after `most` in a row, or once stopped.
    fn renew(&self, rt: &tokio::runtime::Runtime, refused: &str, most: u32) -> Option<(reqwest::Client, VideoStream)> {
        // `same_file` would turn any non-live stream of unknown size down.
        if !self.stream.live && self.stream.size.is_none() {
            log::warn!("video URL refused, and not refreshed: the file's size isn't known");
            return None;
        }
        if self.used_up(most) {
            log::warn!("video URL still refused after {} refreshes", self.count.get());
            return None;
        }
        let stopped = || self.shared.stop.load(Ordering::Relaxed);
        if stopped() {
            return None;
        }
        let mut task = (self.refresh)(refused);
        let fresh = rt.block_on(async {
            loop {
                if let Ok(done) = tokio::time::timeout(LOOK_EVERY, &mut task).await {
                    return Some(done.unwrap_or_else(|e| Err(e.into())));
                }
                if stopped() {
                    task.abort();
                    return None;
                }
            }
        })?;
        match fresh {
            Ok((http, fresh)) if self.stream.live => {
                if fresh.live && !fresh.url.is_empty() {
                    log::info!("live video playlist refreshed");
                    self.count.set(self.count.get() + 1);
                    Some((http, fresh))
                } else {
                    log::warn!("live video refresh: it's not a live stream now");
                    None
                }
            }
            // What's fetched so far, and the index, are the first one's.
            Ok((_, fresh)) if !same_file(self.stream, &fresh) => {
                log::warn!("video URL refresh: it's another file now");
                None
            }
            Ok((http, fresh)) => {
                log::info!("video URL refreshed after 403");
                self.count.set(self.count.get() + 1);
                Some((http, fresh))
            }
            Err(e) => {
                log::warn!("video URL refresh failed: {e:#}");
                None
            }
        }
    }
}

/// Whether two streams are the same bytes. One of unknown size can't be told.
fn same_file(a: &VideoStream, b: &VideoStream) -> bool {
    let file = |s: &VideoStream| (s.itag, s.size, s.init_end, s.index);
    a.size.is_some() && file(a) == file(b)
}

/// A range of the video, read as it arrives. One that breaks off goes on from where it got
/// to, three times. A host that can't be reached or answers nothing passes it to the
/// second host the URL names, as the audio does (#372). A URL that's refused is replaced
/// with a fresh one (#935).
struct Download<'a> {
    rt: &'a tokio::runtime::Runtime,
    http: &'a RefCell<reqwest::Client>,
    url: &'a RefCell<String>,
    /// The one `url` was made for.
    user_agent: &'a RefCell<String>,
    /// The HLS master playlist that came with `url`.
    master: &'a RefCell<Option<String>>,
    renewal: &'a Renewal<'a>,
    from: u64,
    to: u64,
    resp: Option<reqwest::Response>,
    tries: u32,
}

impl Download<'_> {
    /// Add what has arrived since to `buf`: false once all of it has.
    fn more(&mut self, buf: &mut Vec<u8>) -> anyhow::Result<bool> {
        loop {
            let at = self.from + buf.len() as u64;
            if at > self.to {
                return Ok(false);
            }
            let got = self.rt.block_on(async {
                if self.resp.is_none() {
                    let url = format!("{}&range={at}-{}", self.url.borrow(), self.to);
                    let request = self.http.borrow().get(&url).header("User-Agent", self.user_agent.borrow().as_str());
                    self.resp = Some(request.timeout(Duration::from_secs(30)).send().await?.error_for_status()?);
                }
                self.resp.as_mut().expect("just set").chunk().await
            });
            // Errors leave the URL out: it carries the client's IP address and signatures (logs).
            let got = got.map_err(|e: reqwest::Error| anyhow::Error::from(e.without_url()));
            match got {
                Ok(Some(chunk)) => {
                    self.renewal.count.set(0);
                    buf.extend_from_slice(&chunk);
                    return Ok(true);
                }
                // Ended short: ask for the rest.
                Ok(None) => self.resp = None,
                Err(e) => {
                    self.resp = None;
                    // Not a try lost: the first host was never going to answer.
                    let next = unresponsive(&e).then(|| crate::stream::second_host(&self.url.borrow())).flatten();
                    if let Some(next) = next {
                        log::warn!("video host unreachable or not answering, trying the other one YouTube named");
                        *self.url.borrow_mut() = next;
                        continue;
                    }
                    if crate::stream::is_forbidden(&e) {
                        let Some((http, fresh)) = self.renewal.renew(self.rt, &self.url.borrow(), self.renewal.for_file()) else { return Err(e) };
                        *self.http.borrow_mut() = http;
                        *self.url.borrow_mut() = fresh.url;
                        *self.user_agent.borrow_mut() = fresh.user_agent;
                        if fresh.hls.is_some() {
                            *self.master.borrow_mut() = fresh.hls;
                        }
                        continue;
                    }
                    self.tries += 1;
                    if self.tries >= 3 {
                        return Err(e);
                    }
                }
            }
        }
    }

    fn all(mut self) -> anyhow::Result<Vec<u8>> {
        let mut buf = Vec::new();
        while self.more(&mut buf)? {}
        Ok(buf)
    }
}

/// Refused, or nothing in the request's 30 s: worth the second host. A status (a 403 for
/// an expired URL) isn't the host's doing.
fn unresponsive(e: &anyhow::Error) -> bool {
    e.downcast_ref::<reqwest::Error>().is_some_and(|e| e.is_connect() || e.is_timeout())
}

// ---------------------------------------------------------------------------- looping clips

/// Frames of an animated cover kept ready: it needn't keep time with anything, and each is
/// a few MB.
const LOOP_READY: usize = 3;

/// `picture` at 1/`step` of its size, as [`to_image`] has its colours. Smaller in the
/// conversion itself: it costs as much as decoding at full size, and the cover shows no
/// more than its own size. Each pixel's light is the average of the 2×2 it starts.
fn scaled_image(picture: Planes<'_>, step: usize, colors: Colors) -> egui::ColorImage {
    let Planes { size: (w, h), y, u, v, strides: (ys, us, vs) } = picture;
    let step = step.max(1);
    let m = colors.to_rgb();
    let (ow, oh) = (w / step, h / step);
    let mut pixels = Vec::with_capacity(ow * oh);
    for oy in 0..oh {
        let sy = oy * step;
        let (row, below) = (&y[sy * ys..], &y[(sy + (step > 1) as usize) * ys..]);
        let (ur, vr) = (&u[sy / 2 * us..], &v[sy / 2 * vs..]);
        for ox in 0..ow {
            let sx = ox * step;
            let l = if step > 1 { (row[sx] as i32 + row[sx + 1] as i32 + below[sx] as i32 + below[sx + 1] as i32 + 2) >> 2 } else { row[sx] as i32 };
            pixels.push(m.rgb(l, ur[sx / 2], vr[sx / 2]));
        }
    }
    egui::ColorImage { size: [ow, oh], source_size: egui::vec2(ow as f32, oh as f32), pixels }
}

/// An animated cover: a clip looping on its own clock, which only runs while the music
/// plays. Stops when dropped.
pub struct Loop {
    shared: Arc<Shared>,
    /// Seconds of the clip shown, all laps together.
    clock: f64,
    last: Option<f64>,
    started: bool,
}

impl Loop {
    /// `side`: the cover's size in px, which picks the rendition and the frames' size.
    pub fn start(url: String, http: reqwest::Client, side: u32) -> Self {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::Builder::new()
            .name("cover clip".into())
            .spawn(move || {
                if let Err(e) = run_loop(&url, &http, side.max(64), &s) {
                    log::warn!("animated cover: {e:#}");
                    s.failed.store(true, Ordering::Relaxed);
                }
            })
            .expect("a thread for the cover clip");
        Self { shared, clock: 0.0, last: None, started: false }
    }

    /// The frame to show at `now` (s), if a newer one is due. Paused, the clip holds.
    pub fn take_due(&mut self, now: f64, playing: bool) -> Option<Frame> {
        let dt = self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.1));
        self.last = Some(now);
        let mut frames = self.shared.frames.lock().unwrap();
        // The first frame starts the clock, so a slow start doesn't skip the clip's opening.
        if playing && self.started {
            self.clock += dt;
        }
        let mut due = None;
        while frames.front().is_some_and(|f| f.pts <= self.clock || !self.started) {
            due = frames.pop_front();
            self.started = true;
        }
        // Decoding fell behind: carry on from where it is rather than racing to catch up.
        if let Some(f) = frames.front().filter(|f| self.clock - f.pts > 0.25) {
            self.clock = f.pts;
        }
        let took = due.is_some();
        drop(frames);
        if took {
            self.shared.took();
        }
        due
    }

    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

}

impl Drop for Loop {
    fn drop(&mut self) {
        self.shared.stop();
    }
}

/// A clip's frame times from its first frame, and how long one lap lasts: up to the last
/// frame's end, a frame's usual step after it.
fn loop_times(pts: &[f64]) -> (Vec<f64>, f64) {
    let mut sorted = pts.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (sorted.first().copied(), sorted.last().copied()) else { return (Vec::new(), 0.0) };
    // The step most frames are apart, counted by whole milliseconds and averaged.
    let mut counts: std::collections::HashMap<i64, (usize, f64)> = std::collections::HashMap::new();
    for w in sorted.windows(2) {
        let d = w[1] - w[0];
        let ms = (d * 1000.0).round() as i64;
        if ms > 0 {
            let c = counts.entry(ms).or_default();
            *c = (c.0 + 1, c.1 + d);
        }
    }
    let step = counts.into_values().max_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1))).map_or(1.0 / 30.0, |(n, sum)| sum / n as f64);
    (pts.iter().map(|p| p - first).collect(), last - first + step)
}

/// Waits for room for a frame (fewer than `ready` waiting); false once stopped.
fn room(shared: &Shared, ready: usize, most: Duration) -> bool {
    loop {
        if shared.stop.load(Ordering::Relaxed) {
            return false;
        }
        if shared.frames.lock().unwrap().len() < ready {
            return true;
        }
        shared.nap(|f| f.len() >= ready, most);
    }
}

fn run_loop(url: &str, http: &reqwest::Client, side: u32, shared: &Shared) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let clip = rt.block_on(crate::canvas::load(http, url, side))?;
    let track = parse_track(find(&clip.init, &["moov"]).ok_or_else(|| anyhow::anyhow!("no moov"))?).ok_or_else(|| anyhow::anyhow!("not H.264 in MP4"))?;
    // Every frame of the clip, as the decoder takes it: a cover's clip is short, and this
    // is a few MB at most.
    let samples: Vec<(Vec<u8>, f64)> = clip
        .segments
        .iter()
        .flat_map(|seg| parse_fragment(seg, &track).into_iter().filter_map(move |s| Some((annex_b(seg.get(s.at..s.at + s.size)?, track.nal_len), s.pts))))
        .collect();
    if samples.is_empty() {
        anyhow::bail!("no frames");
    }
    let (times, length) = loop_times(&samples.iter().map(|s| s.1).collect::<Vec<_>>());
    let samples: Vec<(Vec<u8>, f64)> = samples.into_iter().zip(times).map(|((data, _), t)| (data, t)).collect();
    log::info!("animated cover: {} frames, {length:.1} s", samples.len());
    let room = || room(shared, LOOP_READY, LOOP_LOOK_EVERY);
    for lap in 0u64.. {
        // A fresh decoder each lap: the clip starts on a key frame, with nothing held over.
        // (They're small: OpenH264 keeps up with them anywhere.)
        let mut decoder = Decoder::new(Kind::OpenH264, &track.params)?;
        let at = |pts: f64| lap as f64 * length + pts;
        let mut put_up = |picture: Planes<'_>, pts: f64| {
            let image = scaled_image(picture, (picture.size.0 / side as usize).max(1), track.colors);
            if !room() {
                return ControlFlow::Break(());
            }
            shared.frames.lock().unwrap().push_back(Frame { pts: at(pts), image });
            ControlFlow::Continue(())
        };
        for (data, pts) in &samples {
            if decoder.send(data, *pts, &mut put_up)?.is_break() {
                return Ok(());
            }
        }
        // The last few, which the decoder holds back for reordering.
        if decoder.drain(&mut put_up)?.is_break() {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    fn u32s(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    fn blank(pts: f64) -> Frame {
        Frame { pts, image: egui::ColorImage::filled([1, 1], egui::Color32::BLACK) }
    }

    /// A thread waiting for room with a long timeout, as the decoder does, reporting each
    /// frame it puts in, and when it ends.
    fn waiting_thread(shared: Arc<Shared>, ready: usize) -> std::sync::mpsc::Receiver<bool> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            while room(&shared, ready, Duration::from_secs(60)) {
                shared.frames.lock().unwrap().push_back(blank(0.0));
                tx.send(true).unwrap();
            }
            tx.send(false).unwrap();
        });
        rx
    }

    #[test]
    fn a_frame_taken_wakes_the_decoder_at_once() {
        let shared = Arc::new(Shared::default());
        let rx = waiting_thread(shared.clone(), 2);
        let wait = Duration::from_secs(5);
        assert!(rx.recv_timeout(wait).unwrap());
        assert!(rx.recv_timeout(wait).unwrap());
        // Full: it waits.
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        // Taken as the UI does: room again, well before its minute is up.
        let mut clip = Loop { shared: shared.clone(), clock: 0.0, last: None, started: false };
        assert!(clip.take_due(0.0, true).is_some());
        // Both were due (and taken): room for two.
        assert!(rx.recv_timeout(wait).unwrap());
        assert!(rx.recv_timeout(wait).unwrap());
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        // Dropped while it waits: it ends, again without waiting its minute out.
        drop(clip);
        assert!(!rx.recv_timeout(wait).unwrap());
    }

    #[test]
    fn a_player_dropped_while_its_thread_waits_ends_it() {
        let shared = Arc::new(Shared::default());
        shared.frames.lock().unwrap().extend([blank(10.0), blank(11.0)]);
        let rx = waiting_thread(shared.clone(), 2);
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        let status = Arc::new(AudioStatus::default());
        let player = Player { shared: shared.clone(), status, height: 0, live: false };
        // Nothing due yet (the clock is at 0), but the thread is told to look again.
        assert!(player.take_due().is_none());
        drop(player);
        assert!(!rx.recv_timeout(Duration::from_secs(5)).unwrap());
        assert!(shared.stop.load(Ordering::Relaxed));
    }

    /// A video host that refuses the connection: the range comes from the URL's second
    /// host (#372), and so do the requests after it. Retried on the first, it never would.
    #[test]
    fn an_unreachable_host_falls_back_to_the_second_one() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(mut socket) = socket else { return };
                let _ = socket.read(&mut [0; 4096]);
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc");
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // The first host's address listens on nothing; the second's is the server.
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "[::1]:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .build()
            .unwrap();
        let http = RefCell::new(http);
        let url = RefCell::new(format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2"));
        let refresh: Refresh = Box::new(|_| unreachable!("nothing was refused"));
        let renewal = Renewal { stream: &file_at(String::new(), 3), refresh: &refresh, shared: &Shared::default(), count: Cell::new(0) };
        let user_agent = RefCell::default();
        let master = RefCell::new(None);
        let download = || Download { rt: &rt, http: &http, url: &url, user_agent: &user_agent, master: &master, renewal: &renewal, from: 0, to: 2, resp: None, tries: 0 };
        assert_eq!(download().all().unwrap(), b"abc");
        assert!(url.borrow().contains("//rr2---sn-second.googlevideo.com:"));
        assert_eq!(download().all().unwrap(), b"abc");
    }

    fn file_at(url: String, size: u64) -> VideoStream {
        VideoStream { url, itag: 136, size: Some(size), width: 1280, height: 720, init_end: 99, index: (100, 199), user_agent: "agent 0".into(), hls: None, made_for: None, live: false }
    }

    /// Downloads a file of 1000 bytes whose `n`th URL (0: the first) is refused from byte
    /// `serves(n)` on, with `change` made to each fresh stream. Fresh ones are refused
    /// altogether to any client but the one that came with them, and each is to any user
    /// agent but its own. What came of it, and how many fresh URLs were asked for.
    fn download_refused(serves: fn(usize) -> usize, change: fn(&mut VideoStream)) -> (anyhow::Result<Vec<u8>>, usize) {
        download_refused_from(None, serves, change)
    }

    /// `download_refused`, of a file whose first URL was made for `made_for`.
    fn download_refused_from(made_for: Option<Arc<crate::innertube::MadeFor>>, serves: fn(usize) -> usize, change: fn(&mut VideoStream)) -> (anyhow::Result<Vec<u8>>, usize) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(mut socket) = socket else { return };
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut chunk = [0; 1024];
                    match socket.read(&mut chunk) {
                        Ok(n) if n > 0 => request.extend_from_slice(&chunk[..n]),
                        _ => break,
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let line = request.lines().next().unwrap_or_default().to_owned();
                let number = |after: &str| line.split_once(after).unwrap().1.split(|c: char| !c.is_ascii_digit()).next().unwrap().parse::<usize>().unwrap();
                let (from, until) = (number("range="), serves(number("/file")).min(number("-") + 1));
                let has = |header: &str| request.to_ascii_lowercase().contains(&format!("\r\n{header} {}\r\n", number("/file")));
                let own = has("user-agent: agent") && (number("/file") == 0 || has("x-resolved:"));
                let (status, body) = if own && from < until { ("200 OK", test_file()[from..until].to_vec()) } else { ("403 Forbidden", Vec::new()) };
                let _ = socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = socket.write_all(&body);
            }
        });
        // As the app's: another runtime than the one the download waits on.
        let app = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let refresh: Refresh = Box::new({
            let (base, asked, app) = (base.clone(), asked.clone(), app.handle().clone());
            move |refused| {
                let n = asked.fetch_add(1, Ordering::Relaxed) + 1;
                assert_eq!(refused, format!("{base}/file{}?ip=192.0.2.1", n - 1));
                let mut fresh = file_at(format!("{base}/file{n}?ip=192.0.2.1"), 1000);
                fresh.user_agent = format!("agent {n}");
                change(&mut fresh);
                let headers = reqwest::header::HeaderMap::from_iter([(reqwest::header::HeaderName::from_static("x-resolved"), n.into())]);
                let http = reqwest::Client::builder().no_proxy().default_headers(headers).build().unwrap();
                app.spawn(async move { Ok((http, fresh)) })
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let http = RefCell::new(reqwest::Client::builder().no_proxy().build().unwrap());
        let stream = VideoStream { made_for, ..file_at(format!("{base}/file0?ip=192.0.2.1"), 1000) };
        let (url, user_agent) = (RefCell::new(stream.url.clone()), RefCell::new(stream.user_agent.clone()));
        let renewal = Renewal { stream: &stream, refresh: &refresh, shared: &Shared::default(), count: Cell::new(0) };
        // In two requests, as a video's fragments are: the second goes on with what the first got.
        let master = RefCell::new(None);
        let part = |from, to| Download { rt: &rt, http: &http, url: &url, user_agent: &user_agent, master: &master, renewal: &renewal, from, to, resp: None, tries: 0 }.all();
        let got = part(0, 499).and_then(|start| Ok([start, part(500, 999)?].concat()));
        (got, asked.load(Ordering::Relaxed))
    }

    fn test_file() -> Vec<u8> {
        (0..1000).map(|i| (i % 251) as u8).collect()
    }

    /// Neither the URL nor the address in it.
    fn assert_no_url(e: &anyhow::Error) {
        for text in [format!("{e:#}"), format!("{e:?}")] {
            assert!(!text.contains("http://") && !text.contains("192.0.2.1") && !text.contains("/file"), "{text}");
        }
    }

    #[test]
    fn a_url_refused_partway_goes_on_from_a_fresh_one() {
        let (got, asked) = download_refused(|n| [400, 1000][n], |_| {});
        assert!(got.unwrap() == test_file(), "it has other bytes than the file's");
        assert_eq!(asked, 1);
        // Refused from the first byte, as the header would be.
        let (got, asked) = download_refused(|n| [0, 1000][n], |_| {});
        assert!(got.unwrap() == test_file(), "it has other bytes than the file's");
        assert_eq!(asked, 1);
    }

    #[test]
    fn a_video_refused_on_every_fresh_url_stops() {
        let (got, asked) = download_refused(|_| 400, |_| {});
        let e = got.unwrap_err();
        assert!(crate::stream::is_forbidden(&e), "{e:#}");
        assert_no_url(&e);
        assert_eq!(asked, MAX_REFRESHES as usize);
        // visionOS's file gets more, each made for a new visitor ID: the last may be the one.
        let visionos = || Some(Arc::new(crate::innertube::MadeFor::new("id".into(), "")));
        let (got, asked) = download_refused_from(visionos(), |_| 400, |_| {});
        assert!(crate::stream::is_forbidden(&got.unwrap_err()));
        assert_eq!(asked, VISIONOS_REFRESHES as usize);
        let (got, _) = download_refused_from(visionos(), |n| if n < VISIONOS_REFRESHES as usize { 400 } else { 1000 }, |_| {});
        assert!(got.unwrap() == test_file(), "it has other bytes than the file's");
    }

    /// The rest of the session goes to HLS only for a file refused at each fresh URL.
    #[test]
    fn a_refresh_that_fails_isnt_a_refusal() {
        let app = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let stream = VideoStream { made_for: Some(Arc::new(crate::innertube::MadeFor::new("id".into(), ""))), ..file_at(String::new(), 3) };
        let online = Arc::new(AtomicBool::new(false));
        let refresh: Refresh = Box::new({
            let (online, stream, app) = (online.clone(), stream.clone(), app.handle().clone());
            move |_| {
                let found = if online.load(Ordering::Relaxed) { Ok((reqwest::Client::new(), stream.clone())) } else { Err(anyhow::anyhow!("offline")) };
                app.spawn(async move { found })
            }
        });
        let renewal = Renewal { stream: &stream, refresh: &refresh, shared: &Shared::default(), count: Cell::new(0) };
        for _ in 0..VISIONOS_REFRESHES {
            assert!(renewal.renew(&rt, "", renewal.for_file()).is_none());
        }
        assert!(!renewal.used_up(renewal.for_file()));
        online.store(true, Ordering::Relaxed);
        for _ in 0..VISIONOS_REFRESHES {
            assert!(renewal.renew(&rt, "", renewal.for_file()).is_some());
        }
        assert!(renewal.renew(&rt, "", renewal.for_file()).is_none() && renewal.used_up(renewal.for_file()));
    }

    #[test]
    fn live_renewal_counts_successful_refreshes_against_limit() {
        let app = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let stream = VideoStream { live: true, size: None, url: "https://example.invalid/live.m3u8".into(), ..file_at(String::new(), 0) };
        let refresh: Refresh = Box::new({
            let (stream, app) = (stream.clone(), app.handle().clone());
            move |_| {
                let stream = stream.clone();
                app.spawn(async move { Ok((reqwest::Client::new(), stream)) })
            }
        });
        let renewal = Renewal { stream: &stream, refresh: &refresh, shared: &Shared::default(), count: Cell::new(0) };
        for _ in 0..MAX_REFRESHES {
            assert!(renewal.renew(&rt, "", renewal.for_file()).is_some());
        }
        assert!(renewal.used_up(renewal.for_file()));
        assert!(renewal.renew(&rt, "", renewal.for_file()).is_none());
        renewal.count.set(0);
        assert!(renewal.renew(&rt, "", renewal.for_file()).is_some());
    }

    #[test]
    fn bytes_from_a_fresh_url_make_room_for_more_of_them() {
        // Every other URL gets 200 bytes further, so each time it takes as many as are allowed.
        let (got, asked) = download_refused(|n| (n / 2 + 1) * 200, |_| {});
        assert!(got.unwrap() == test_file(), "it has other bytes than the file's");
        assert_eq!(asked, 8);
    }

    #[test]
    fn a_fresh_url_of_another_file_is_turned_down() {
        let changes: [fn(&mut VideoStream); 5] = [|s| s.itag = 298, |s| s.size = Some(1001), |s| s.size = None, |s| s.init_end = 98, |s| s.index = (100, 200)];
        for change in changes {
            let (got, asked) = download_refused(|n| [400, 1000][n], change);
            assert!(crate::stream::is_forbidden(&got.unwrap_err()));
            assert_eq!(asked, 1);
        }
    }

    #[test]
    fn a_file_of_unknown_size_isnt_asked_for_again() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let refresh: Refresh = Box::new(|_| unreachable!("no answer would do"));
        let stream = VideoStream { size: None, ..file_at(String::new(), 0) };
        assert!(Renewal { stream: &stream, refresh: &refresh, shared: &Shared::default(), count: Cell::new(0) }.renew(&rt, "", MAX_REFRESHES).is_none());
    }

    /// The player's thread leaves its connections alone while it naps. A song's request to
    /// the same host mustn't go out on one of them: it would wait for the nap to end.
    #[test]
    fn a_resting_player_doesnt_hold_up_the_audio() {
        use std::io::{Read, Write};
        const PART: usize = 100_000;
        const PARTS: usize = 6;
        let track = [boxed(b"mdhd", &u32s(&[0, 0, 0, 1000, 0, 0])), boxed(b"minf", &boxed(b"stbl", &boxed(b"stsd", b"avcC\x01\0\0\0\x03\0\0")))].concat();
        let head = boxed(b"moov", &boxed(b"trak", &boxed(b"mdia", &track)));
        let entries: Vec<u32> = (0..PARTS).flat_map(|_| [PART as u32, 1000, 0]).collect();
        let index = boxed(b"sidx", &[u32s(&[0, 1, 1000, 0, 0, PARTS as u32]), u32s(&entries)].concat());
        let (init_end, index_end) = (head.len() as u64 - 1, (head.len() + index.len()) as u64 - 1);
        let file = [head, index, boxed(b"mdat", &[0; PART - 8]).repeat(PARTS)].concat();

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file?a=1", listener.local_addr().unwrap());
        let size = file.len() as u64;
        let (tx, served) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let (Ok(mut socket), file, tx) = (socket, file.clone(), tx.clone()) else { return };
                // Kept open for further requests, as a video host does.
                std::thread::spawn(move || {
                    let mut request = [0; 4096];
                    while let Ok(n @ 1..) = socket.read(&mut request) {
                        let request = String::from_utf8_lossy(&request[..n]);
                        let (from, to) = request.split_once("range=").unwrap().1.split_once(' ').unwrap().0.split_once('-').unwrap();
                        let body = &file[from.parse().unwrap()..=to.parse().unwrap()];
                        std::thread::sleep(Duration::from_millis(20));
                        let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
                        let _ = socket.write_all(body);
                        let _ = tx.send(());
                    }
                });
            }
        });

        let stream = VideoStream { init_end, index: (init_end + 1, index_end), ..file_at(url.clone(), size) };
        let player = Player::start(stream, Arc::default(), Box::new(|_| unreachable!("nothing was refused")), Arc::default());
        for _ in 0..=PARTS {
            served.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        // It has all of the file: once it has read the last of it, it rests.
        std::thread::sleep(Duration::from_millis(100));
        let app = tokio::runtime::Runtime::new().unwrap();
        let audio = async { tokio::time::timeout(Duration::from_secs(5), crate::proxy::http().get(format!("{url}&range=0-9")).send()).await };
        assert!(app.block_on(audio).expect("the song's request got no answer").is_ok());
        assert!(!player.failed());
    }

    #[test]
    fn an_unreachable_video_hosts_error_has_no_url() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let http = RefCell::new(reqwest::Client::builder().no_proxy().build().unwrap());
        // Nothing listens there once it's let go.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let url = RefCell::new(format!("http://{closed}/file0?ip=192.0.2.1"));
        let refresh: Refresh = Box::new(|_| unreachable!("nothing was refused"));
        let renewal = Renewal { stream: &file_at(String::new(), 3), refresh: &refresh, shared: &Shared::default(), count: Cell::new(0) };
        let e = Download { rt: &rt, http: &http, url: &url, user_agent: &RefCell::default(), master: &RefCell::new(None), renewal: &renewal, from: 0, to: 2, resp: None, tries: 0 }.all().unwrap_err();
        assert_no_url(&e);
    }

    #[test]
    fn stopping_ends_the_wait_for_a_fresh_url() {
        let app = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let shared = Arc::new(Shared::default());
        // A player that never answers. What it holds goes when it's called off.
        let held = Arc::new(());
        let waiting = std::thread::spawn({
            let (shared, held, app) = (shared.clone(), held.clone(), app.handle().clone());
            move || {
                let refresh: Refresh = Box::new(move |_| {
                    let held = held.clone();
                    tx.send(()).unwrap();
                    app.spawn(async move {
                        let _held = held;
                        std::future::pending().await
                    })
                });
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                Renewal { stream: &file_at(String::new(), 3), refresh: &refresh, shared: &shared, count: Cell::new(0) }.renew(&rt, "", MAX_REFRESHES)
            }
        });
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let since = std::time::Instant::now();
        shared.stop();
        assert!(waiting.join().unwrap().is_none());
        assert!(since.elapsed() < Duration::from_secs(5), "{:?}", since.elapsed());
        while Arc::strong_count(&held) > 1 {
            assert!(since.elapsed() < Duration::from_secs(5), "the request goes on");
            std::thread::yield_now();
        }
    }

    #[test]
    fn the_header_and_index_are_found_from_how_the_file_starts() {
        let (ftyp, moov, sidx) = (boxed(b"ftyp", &[0; 16]), boxed(b"moov", &[0; 92]), boxed(b"sidx", &[0; 192]));
        let file = [ftyp.clone(), moov.clone(), sidx.clone(), boxed(b"moof", &[0; 8])].concat();
        assert_eq!(file_ranges(&file), Some((123, (124, 323))));
        // The index cut off, once its size is in.
        assert_eq!(file_ranges(&file[..132]), Some((123, (124, 323))));
        for cut in 0..132 {
            assert_eq!(file_ranges(&file[..cut]), None, "{cut}");
        }
        // No index, or none after a header.
        assert_eq!(file_ranges(&[ftyp.clone(), moov.clone(), boxed(b"moof", &[0; 8])].concat()), None);
        assert_eq!(file_ranges(&[ftyp.clone(), sidx, moov.clone()].concat()), None);
        // Sizes no such box has: too small to go on from, or past what would be fetched.
        for size in [0u32, 1, 7, INDEX_MAX as u32 + 1, u32::MAX] {
            let odd = [&size.to_be_bytes()[..], b"sidx", &[0; 32]].concat();
            assert_eq!(file_ranges(&[ftyp.clone(), moov.clone(), odd].concat()), None, "{size}");
        }
        assert_eq!(file_ranges(&[&u32::MAX.to_be_bytes()[..], b"moov", &[0; 32]].concat()), None);
        assert_eq!(file_ranges(&[0xff; 64]), None);
    }

    #[test]
    fn only_the_start_of_the_file_is_read_for_its_ranges() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/videoplayback?ip=192.0.2.1", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut asked = Vec::new();
            // A file sent on and on whatever range was asked for, then a refusal.
            for endless in [true, false] {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let n = socket.read(&mut request).unwrap();
                asked.push(String::from_utf8_lossy(&request[..n]).to_ascii_lowercase());
                if endless {
                    let file = [boxed(b"moov", &[0; 92]), boxed(b"sidx", &[0; 192]), vec![0; 1 << 16]].concat();
                    let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\n\r\n");
                    while socket.write_all(&file).is_ok() {}
                } else {
                    let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
                }
            }
            asked
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let get = || {
            let http = reqwest::Client::builder().no_proxy().build().unwrap();
            rt.block_on(fetch_ranges(&http, &mut url.clone(), "its own agent"))
        };
        assert_eq!(get().unwrap(), (99, (100, 299)));
        let refused = format!("{:#}", get().unwrap_err());
        assert!(refused.contains("403") && !refused.contains("192.0.2.1"), "{refused}");
        let asked = server.join().unwrap();
        assert!(asked[0].contains("&range=0-4095 ") && asked[0].contains("user-agent: its own agent\r\n"), "{}", asked[0]);
    }

    /// As above, for the request before any download: the stream then starts on the host
    /// that answered.
    #[test]
    fn the_ranges_come_from_the_second_host_when_the_first_is_unreachable() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(mut socket) = socket else { return };
                let _ = socket.read(&mut [0; 4096]);
                let file = [boxed(b"moov", &[0; 92]), boxed(b"sidx", &[0; 192])].concat();
                let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", file.len()).as_bytes());
                let _ = socket.write_all(&file);
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // The first host's address listens on nothing; the second's is the server, or neither is.
        let get = |second: &str| {
            let http = reqwest::Client::builder()
                .no_proxy()
                .resolve("rr4---sn-first.googlevideo.com", "[::1]:0".parse().unwrap())
                .resolve("rr2---sn-second.googlevideo.com", second.parse().unwrap())
                .build()
                .unwrap();
            let mut url = format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2");
            let got = rt.block_on(fetch_ranges(&http, &mut url, ""));
            assert!(url.contains("//rr2---sn-second.googlevideo.com:"), "{url}");
            got
        };
        assert_eq!(get("127.0.0.1:0").unwrap(), (99, (100, 299)));
        // Once only, and without the URL.
        let e = format!("{:#}", get("[::1]:0").unwrap_err());
        assert!(!e.contains("videoplayback"), "{e}");
    }

    /// Signed out, with yt-dlp in a folder of its own: an ordinary video's ranges are the ones
    /// its player gives, and videos visionOS refuses show a picture from yt-dlp's file, the
    /// same one each time it's asked.
    /// `cargo test -- --ignored videos_past_visionos_live --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn videos_past_visionos_live() {
        use crate::{innertube, ytdlp};
        let dir = std::env::temp_dir().join("ytm-rs-video-live");
        std::fs::create_dir_all(&dir).unwrap();
        let visitor = crate::ytmapi::Api::new(&dir).visitor_data(false).await.unwrap();
        let http = crate::proxy::http();
        let picture = async |stream: VideoStream| {
            let player = Player::start(stream, Arc::default(), Box::new(|_| unreachable!("nothing was refused")), Arc::default());
            for _ in 0..300 {
                if let Some(f) = player.take_due() {
                    return Some(f.image.size);
                }
                if player.failed() {
                    return None;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            None
        };

        let mut known = innertube::video_stream(&http, "dQw4w9WgXcQ", &visitor, 720).await.unwrap();
        assert_eq!(fetch_ranges(&http, &mut known.url, &known.user_agent).await.unwrap(), (known.init_end, known.index));
        println!("visionOS: {:?} {:?}", (known.init_end, known.index), picture(known).await);

        let listed = async |id: &str| {
            let s = ytdlp::resolve(&http, &dir, "", id, ytdlp::Format::File, &|| false).await?;
            let v = ytdlp::pick_video(&s.videos, 720).ok_or_else(|| anyhow::anyhow!("no H.264 video listed"))?;
            println!("{id}: yt-dlp lists {} videos, itag {} {}x{}, {:?} bytes", s.videos.len(), v.itag, v.width, v.height, v.size);
            ytdlp::wait_for_file(&http, &v.url, &v.user_agent, v.available_at, &|| false).await?;
            let mut url = v.url.clone();
            let (init_end, index) = fetch_ranges(&http, &mut url, &v.user_agent).await?;
            anyhow::Ok(VideoStream { url, itag: v.itag, size: v.size, width: v.width, height: v.height, init_end, index, user_agent: v.user_agent.clone(), hls: None, made_for: None, live: false })
        };
        let mut failed = Vec::new();
        for id in ["1Qq2NCtweGs", "9-dPp7Aqeio"] {
            println!("{id}: visionOS: {:?}", innertube::video_stream(&http, id, &visitor, 720).await.map(|v| v.height).map_err(|e| e.to_string()));
            let got = async {
                // Asked again, as after a 403, it's the same file at another URL.
                let (stream, again) = (listed(id).await?, listed(id).await?);
                anyhow::ensure!(stream.url != again.url && same_file(&stream, &again), "another file the second time");
                let ranges = (again.init_end, again.index);
                let shown = picture(again).await;
                anyhow::ensure!(shown.is_some(), "no picture");
                anyhow::Ok((ranges, shown))
            };
            match got.await {
                Ok(got) => println!("{id}: {got:?}"),
                Err(e) => failed.push(format!("{id}: {e:#}")),
            }
        }
        assert!(failed.is_empty(), "{failed:?}");
    }

    fn track() -> Track {
        Track { params: vec![], nal_len: 4, timescale: 1000, default_duration: 40, start: 80, colors: Colors::default() }
    }

    #[test]
    fn the_glow_follows_the_colours_where_they_are() {
        let (w, h) = (64, 36);
        let pixels = (0..w * h).map(|i| if i % w < w / 2 { egui::Color32::from_rgb(200, 0, 0) } else { egui::Color32::from_rgb(0, 0, 200) }).collect();
        let glow = glow_colors(&egui::ColorImage { size: [w, h], source_size: egui::vec2(w as f32, h as f32), pixels });
        assert_eq!(glow.len(), GLOW_SIZE[0] * GLOW_SIZE[1]);
        assert_eq!(glow[0], [200.0, 0.0, 0.0]);
        assert_eq!(glow[GLOW_SIZE[0] - 1], [0.0, 0.0, 200.0]);
    }

    /// `YTM_CLIP=<HLS URL> cargo test --release -- --ignored clip_timing_live --nocapture`:
    /// a clip's frame times, fragment by fragment.
    #[tokio::test]
    #[ignore]
    async fn clip_timing_live() {
        let url = std::env::var("YTM_CLIP").expect("YTM_CLIP");
        let clip = crate::canvas::load(&reqwest::Client::new(), &url, 400).await.unwrap();
        if let Ok(out) = std::env::var("YTM_CLIP_OUT") {
            std::fs::write(out, clip.segments.concat()).unwrap();
        }
        let track = parse_track(find(&clip.init, &["moov"]).unwrap()).unwrap();
        println!("timescale {} default_duration {} start {}", track.timescale, track.default_duration, track.start);
        let mvhd = find(&clip.init, &["moov", "mvhd"]).unwrap();
        println!("mvhd v{} timescale {} duration {}", mvhd[0], be32(mvhd, 12).unwrap(), be32(mvhd, 16).unwrap());
        if let Some(e) = find(&clip.init, &["moov", "trak", "edts", "elst"]) {
            println!("elst {:?}", &e[..e.len().min(40)]);
        }
        let mut all = Vec::new();
        for seg in &clip.segments {
            let mut start = 0;
            while let Some(size) = be32(seg, start).map(|s| s as usize) {
                if size < 8 || start + size > seg.len() {
                    break;
                }
                let kind = std::str::from_utf8(&seg[start + 4..start + 8]).unwrap_or("?").to_owned();
                if kind == "moof" {
                    let mut s = Vec::new();
                    parse_moof(&seg[start + 8..start + size], start, &track, &mut s);
                    let traf = find(&seg[start + 8..start + size], &["traf"]).unwrap();
                    let tfhd = find(traf, &["tfhd"]).unwrap();
                    let trun = find(traf, &["trun"]).unwrap();
                    let tfdt = find(traf, &["tfdt"]).unwrap();
                    let mut pts: Vec<f64> = s.iter().map(|x| x.pts).collect();
                    pts.sort_by(f64::total_cmp);
                    println!("moof: tfhd flags {:#x} trun flags {:#x} tfdt v{} {:?}  {} samples, pts {:.3}..{:.3}", be32(tfhd, 0).unwrap() & 0xffffff, be32(trun, 0).unwrap() & 0xffffff, tfdt[0], &tfdt[4..], s.len(), pts.first().unwrap_or(&0.0), pts.last().unwrap_or(&0.0));
                    all.extend(s);
                } else {
                    println!("box {kind} {size}");
                }
                start += size;
            }
        }
        let mut pts: Vec<f64> = all.iter().map(|s| s.pts).collect();
        pts.sort_by(f64::total_cmp);
        let gaps: Vec<f64> = pts.windows(2).map(|w| w[1] - w[0]).collect();
        let big: Vec<(usize, f64)> = gaps.iter().copied().enumerate().filter(|(_, g)| *g > 0.06).collect();
        let (times, length) = loop_times(&pts);
        println!("played: {:.3}..{:.3}, loops every {length:.3} s", times.iter().cloned().fold(f64::MAX, f64::min), times.iter().cloned().fold(0.0, f64::max));
        println!("{} frames, pts {:.3}..{:.3}; step min {:.4} max {:.4}; big steps {:?}", pts.len(), pts[0], pts[pts.len() - 1], gaps.iter().cloned().fold(f64::MAX, f64::min), gaps.iter().cloned().fold(0.0, f64::max), big);
    }

    /// `YTM_CLIP_FILE=<saved clip> YTM_CLIP_SIG=<out> cargo test --release -- --ignored clip_order_live --nocapture`:
    /// each frame the clip player would show, in order, as 16×16 averages of its light
    /// (one byte each), to match against ffmpeg's decode of the same file.
    #[test]
    #[ignore]
    fn clip_order_live() {
        let file = std::fs::read(std::env::var("YTM_CLIP_FILE").unwrap()).unwrap();
        let track = parse_track(find(&file, &["moov"]).unwrap()).unwrap();
        let samples: Vec<(Vec<u8>, f64)> = parse_fragment(&file, &track).into_iter().map(|s| (annex_b(&file[s.at..s.at + s.size], track.nal_len), s.pts)).collect();
        let (times, _) = loop_times(&samples.iter().map(|s| s.1).collect::<Vec<_>>());
        let mut decoder = Decoder::new(Kind::OpenH264, &track.params).unwrap();
        let mut out = Vec::new();
        let mut shown = Vec::new();
        let mut sig = |picture: Planes<'_>, t: f64| {
            let Planes { size: (w, h), y: light, strides: (ys, ..), .. } = picture;
            for by in 0..16 {
                for bx in 0..16 {
                    let (x0, x1, y0, y1) = (bx * w / 16, (bx + 1) * w / 16, by * h / 16, (by + 1) * h / 16);
                    let mut sum = 0u64;
                    for y in y0..y1 {
                        for x in x0..x1 {
                            sum += light[y * ys + x] as u64;
                        }
                    }
                    out.push((sum / ((x1 - x0) * (y1 - y0)) as u64) as u8);
                }
            }
            shown.push(t);
            ControlFlow::<()>::Continue(())
        };
        for ((data, _), t) in samples.iter().zip(&times) {
            let _ = decoder.send(data, *t, &mut sig);
        }
        let _ = decoder.drain(&mut sig);
        std::fs::write(std::env::var("YTM_CLIP_SIG").unwrap(), &out).unwrap();
        let backwards = shown.windows(2).filter(|w| w[1] < w[0]).count();
        println!("{} samples in, {} frames out; times going backwards {backwards}; first {:?}", samples.len(), shown.len(), &shown[..shown.len().min(6)]);
    }

    #[test]
    fn a_clip_keeps_its_own_times_and_loops_after_its_last_frame() {
        // Decode order, B-frames shown out of it, starting late as Apple's do.
        let frame = 1.0 / 30.0;
        let pts = [10.0, 13.0, 11.0, 12.0].map(|n| n * frame);
        let (times, length) = loop_times(&pts);
        for (t, w) in times.iter().zip([0.0, 3.0, 1.0, 2.0].map(|n| n * frame)) {
            assert!((t - w).abs() < 1e-9, "{times:?}");
        }
        assert!((length - 4.0 * frame).abs() < 1e-9);
        assert_eq!(loop_times(&[]).0, Vec::<f64>::new());
    }

    #[test]
    fn every_run_of_a_fragment_is_read() {
        // Two runs in one track fragment, as in Apple's clips: the second has no data
        // offset of its own and carries on in time and in the file from the first.
        let tfhd = boxed(b"tfhd", &u32s(&[0x8 | 0x10, 1, 1, 10]));
        let tfdt = boxed(b"tfdt", &u32s(&[0, 0]));
        let first = boxed(b"trun", &u32s(&[0x1, 2, 200]));
        let second = boxed(b"trun", &u32s(&[0, 3]));
        let traf = boxed(b"traf", &[tfhd, tfdt, first, second].concat());
        let moof = boxed(b"moof", &traf);
        let track = Track { params: vec![], nal_len: 4, timescale: 30, default_duration: 0, start: 0, colors: Colors::default() };
        let samples = parse_fragment(&moof, &track);
        assert_eq!(samples.len(), 5);
        assert_eq!(samples.iter().map(|s| s.at).collect::<Vec<_>>(), [200, 210, 220, 230, 240]);
        assert!((samples[4].pts - 4.0 / 30.0).abs() < 1e-9);
    }

    #[test]
    fn a_clip_frame_shrinks_with_the_colours_of_the_full_one() {
        let (w, h) = (64usize, 32usize);
        // Red on the left, blue on the right.
        let halves = |w: usize, h: usize, left: u8, right: u8| -> Vec<u8> { (0..w * h).map(|i| if i % w < w / 2 { left } else { right }).collect() };
        let (y, u, v) = (halves(w, h, 77, 74), halves(w / 2, h / 2, 104, 198), halves(w / 2, h / 2, 214, 104));
        let frame = Planes { size: (w, h), y: &y, u: &u, v: &v, strides: (w, w / 2, w / 2) };
        let full = to_image(frame, Colors::default());
        let half = scaled_image(frame, 2, Colors::default());
        assert_eq!(half.size, [w / 2, h / 2]);
        assert_eq!(scaled_image(frame, 1, Colors::default()).size, [w, h]);
        let near = |a: egui::Color32, b: egui::Color32| a.to_array().iter().zip(b.to_array()).all(|(x, y)| (*x as i32 - y as i32).abs() <= 4);
        for (x, y) in [(4, 4), (28, 10), (40, 12), (60, 28)] {
            assert!(near(half.pixels[(y / 2) * (w / 2) + x / 2], full.pixels[y * w + x]), "at {x},{y}");
        }
    }

    #[test]
    fn a_row_of_pixels_has_each_ones_own_light_and_the_colour_it_shares() {
        // Every light with colours all over, in rows of even and odd width, with the
        // decoder's padding after them.
        let y: Vec<u8> = (0..=255).chain([9; 16]).collect();
        let (u, v): (Vec<u8>, Vec<u8>) = (0..136).map(|i: u32| ((i * 37 % 256) as u8, (i * 91 % 256) as u8)).unzip();
        for colors in [Colors::default(), Colors { full_range: true, bt601: true }] {
            let m = colors.to_rgb();
            for w in [0, 1, 2, 7, 255, 256] {
                let mut row = vec![egui::Color32::BLACK; w];
                rgb_row(m, &y, &u, &v, &mut row);
                let one_by_one: Vec<_> = (0..w).map(|x| m.rgb(y[x] as i32, u[x / 2], v[x / 2])).collect();
                assert_eq!(row, one_by_one, "{w} wide");
            }
        }
    }

    // SPS NAL units from YouTube's H.264 (a 360p Main and a 1080p High stream), which say
    // TV range and BT.709.
    const SPS_360: [u8; 29] = [0x67, 0x4d, 0x40, 0x1e, 0xe8, 0x80, 0x50, 0x17, 0xfc, 0xb8, 0x0b, 0x50, 0x10, 0x10, 0x14, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xc8, 0x3c, 0x58, 0xb4, 0x48];
    const SPS_1080: [u8; 30] = [0x67, 0x64, 0x00, 0x28, 0xac, 0xd1, 0x00, 0x78, 0x02, 0x27, 0xe5, 0xc0, 0x5a, 0x80, 0x80, 0x80, 0xa0, 0x00, 0x00, 0x03, 0x00, 0x20, 0x00, 0x00, 0x06, 0x41, 0xe3, 0x06, 0x22, 0x40];

    /// Six seconds of 162×90 pictures, 25 a second in three fragments, made for these tests
    /// with x264, B-frames and all. Each has its number (0 to 149) along the top in binary:
    /// eight blocks of 20 px, white for a one, the lowest bit first.
    const NUMBERED: &[u8] = include_bytes!("testdata/numbered-h264.mp4");

    fn number(image: &egui::ColorImage) -> usize {
        assert_eq!(image.size, [162, 90]);
        (0..8).map(|bit| ((image.pixels[10 * 162 + 10 + 20 * bit].g() > 128) as usize) << bit).sum()
    }

    /// [`NUMBERED`] playing from a server of its own, with a clock the test sets.
    struct Numbered {
        player: Player,
        status: Arc<AudioStatus>,
        fragments: Vec<Fragment>,
        /// The first byte of each range that was asked for.
        asked: Arc<Mutex<Vec<u64>>>,
        /// The range starting here gets no answer for now.
        held: Arc<Mutex<Option<u64>>>,
    }

    impl Numbered {
        fn start(kind: Kind, at: f64) -> Self {
            use std::io::{Read, Write};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/file?a=1", listener.local_addr().unwrap());
            let asked: Arc<Mutex<Vec<u64>>> = Arc::default();
            let held: Arc<Mutex<Option<u64>>> = Arc::default();
            let (log, hold) = (asked.clone(), held.clone());
            std::thread::spawn(move || {
                for socket in listener.incoming() {
                    let Ok(mut socket) = socket else { return };
                    let (log, hold) = (log.clone(), hold.clone());
                    std::thread::spawn(move || {
                        let (mut request, mut byte) = (Vec::new(), [0]);
                        while let Ok(1) = socket.read(&mut byte) {
                            request.push(byte[0]);
                            if !request.ends_with(b"\r\n\r\n") {
                                continue;
                            }
                            let head = String::from_utf8(std::mem::take(&mut request)).unwrap();
                            let (from, to) = head.split_once("range=").unwrap().1.split_once(' ').unwrap().0.split_once('-').unwrap();
                            let body = &NUMBERED[from.parse().unwrap()..=to.parse().unwrap()];
                            let from = from.parse().unwrap();
                            log.lock().unwrap().push(from);
                            while *hold.lock().unwrap() == Some(from) {
                                std::thread::sleep(Duration::from_millis(1));
                            }
                            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
                            let _ = socket.write_all(body);
                        }
                    });
                }
            });
            let (init_end, index) = file_ranges(NUMBERED).unwrap();
            let stream = VideoStream { init_end, index, width: 162, height: 90, ..file_at(url, NUMBERED.len() as u64) };
            let (_, fragments) = file_track(NUMBERED, &stream).unwrap();
            let status: Arc<AudioStatus> = Arc::default();
            status.position_ms.store((at * 1000.0) as u64, Ordering::Relaxed);
            let http = || reqwest::Client::builder().no_proxy().build().unwrap();
            let player = Player::start_with(kind, http, stream, status.clone(), Box::new(|_| unreachable!("nothing was refused")), Arc::default());
            Self { player, status, fragments, asked, held }
        }

        fn seek(&self, at: f64) {
            self.status.position_ms.store((at * 1000.0) as u64, Ordering::Relaxed);
        }

        /// Seeks to `first`, and on to `then` while the player still waits for the first
        /// one's fragment.
        fn seek_twice(&self, first: f64, then: f64) {
            // Once nothing more is on its way: a decoder that fails has its fragment asked for
            // again too, which would pass for the seek to `first`.
            let since = std::time::Instant::now();
            while self.player.shared.frames.lock().unwrap().len() < READY {
                assert!(since.elapsed() < Duration::from_secs(20), "not ready to seek to {first} s");
                std::thread::sleep(Duration::from_millis(1));
            }
            let there = self.fragments[fragment_at(&self.fragments, first)].offset;
            let times = || self.asked.lock().unwrap().iter().filter(|from| **from == there).count();
            *self.held.lock().unwrap() = Some(there);
            let before = times();
            self.seek(first);
            let since = std::time::Instant::now();
            while times() == before {
                assert!(since.elapsed() < Duration::from_secs(20), "no seek to {first} s");
                std::thread::sleep(Duration::from_millis(1));
            }
            self.seek(then);
            *self.held.lock().unwrap() = None;
        }

        /// Puts the clock at `at` and waits for the picture that shows then: its number.
        fn shown_at(&self, at: f64) -> usize {
            self.seek(at);
            let since = std::time::Instant::now();
            while since.elapsed() < Duration::from_secs(20) {
                assert!(!self.player.failed());
                // (One from just before may still come first.)
                if let Some(f) = self.player.take_due()
                    && f.pts > at - 0.04
                {
                    return number(&f.image);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("no picture for {at} s");
        }
    }

    /// Each picture of [`NUMBERED`] as a decoder of this kind makes it, and a second after
    /// when it shows (so none is at 0, the time of one that lost its own).
    /// `delimited`: as in HLS segments, where a delimiter starts each picture, and the first
    /// of a segment brings the parameter sets too.
    fn decoded(kind: Kind, delimited: bool) -> anyhow::Result<Vec<(egui::ColorImage, f64)>> {
        let (init_end, index) = file_ranges(NUMBERED).unwrap();
        let (track, fragments) = file_track(NUMBERED, &VideoStream { init_end, index, ..file_at(String::new(), 0) })?;
        let mut decoder = Decoder::new(kind, &track.params)?;
        let mut out = Vec::new();
        let mut each = |picture: Planes<'_>, pts: f64| {
            out.push((to_image(picture, track.colors), pts));
            ControlFlow::<()>::Continue(())
        };
        for f in fragments {
            let bytes = &NUMBERED[f.offset as usize..][..f.size as usize];
            for (n, s) in parse_fragment(bytes, &track).into_iter().enumerate() {
                let mut picture = if delimited { vec![0, 0, 0, 1, 9, 0xf0] } else { Vec::new() };
                if delimited && n == 0 {
                    picture.extend(&track.params);
                }
                picture.extend(annex_b(&bytes[s.at..s.at + s.size], track.nal_len));
                let _ = decoder.send(&picture, s.pts + 1.0, &mut each)?;
            }
        }
        let _ = decoder.drain(&mut each)?;
        Ok(out)
    }

    #[test]
    fn every_picture_comes_out_of_the_decoder_with_its_own_time() {
        let numbers = |pictures: &[(egui::ColorImage, f64)]| pictures.iter().map(|(image, pts)| (number(image), ((pts - 1.0) * 25.0).round() as usize)).collect::<Vec<_>>();
        let all: Vec<_> = (0..150).map(|n| (n, n)).collect();
        let pictures = decoded(Kind::OpenH264, false).unwrap();
        assert_eq!(numbers(&pictures), all);
        assert_eq!(numbers(&decoded(Kind::OpenH264, true).unwrap()), all);
        #[cfg(windows)]
        match Decoder::new(Kind::Windows, &[]) {
            // (Some editions of Windows come without.)
            Err(e) if crate::h264::missing(&e) => println!("Windows' decoder isn't tested: {e:#}"),
            _ => {
                let windows = decoded(Kind::Windows, false).unwrap();
                assert_eq!(numbers(&windows), all);
                assert_eq!(numbers(&decoded(Kind::Windows, true).unwrap()), all);
                // Not quite the same: OpenH264 is a little off in some pixels of B-frames,
                // where Windows' decoder makes the very pictures ffmpeg does.
                for (n, ((ours, _), (theirs, _))) in pictures.iter().zip(&windows).enumerate() {
                    let off: u64 = ours.pixels.iter().zip(&theirs.pixels).map(|(a, b)| a.r().abs_diff(b.r()) as u64 + a.g().abs_diff(b.g()) as u64 + a.b().abs_diff(b.b()) as u64).sum();
                    let off = off as f64 / (3 * ours.pixels.len()) as f64;
                    assert!(off < 1.0, "picture {n} is {off:.2} off on average");
                }
            }
        }
    }

    /// The fastest there is here, OpenH264, and ones that leave it to OpenH264: not starting,
    /// at the first picture, in the first and the second fragment, and at the last picture.
    const KINDS: [Kind; 7] = [Kind::Failing(u32::MAX), Kind::OpenH264, Kind::Failing(0), Kind::Failing(1), Kind::Failing(30), Kind::Failing(77), Kind::Failing(149)];

    #[test]
    fn a_video_shows_each_picture_at_its_time() {
        for kind in KINDS {
            let video = Numbered::start(kind, 0.0);
            for n in 0..150 {
                assert_eq!(video.shown_at(n as f64 / 25.0 + 0.01), n, "{kind}");
            }
            // And back from the end.
            assert_eq!(video.shown_at(3.01), 75, "{kind}");
        }
    }

    #[test]
    fn a_seek_shows_the_picture_it_lands_on() {
        for kind in KINDS {
            // From the middle of a fragment, as switching to the video mid-song does.
            // (Each jump back is further than `SEEK_BACK`: a shorter one isn't taken for a seek.)
            let video = Numbered::start(kind, 3.3);
            assert_eq!(video.shown_at(3.33), 83, "{kind}");
            for at in [5.21, 0.45, 0.61, 2.61, 1.97, 4.01, 0.01] {
                assert_eq!(video.shown_at(at), (at * 25.0) as usize, "{kind}, at {at} s");
            }
            // Another while the player is still on its way: to an earlier fragment, a later one,
            // the one before, and further on in the same.
            for (first, then) in [(5.21, 1.33), (0.21, 4.73), (4.21, 3.41), (2.21, 3.33)] {
                video.seek_twice(first, then);
                assert_eq!(video.shown_at(then), (then * 25.0) as usize, "{kind}, {first} s, then {then} s");
            }
        }
    }

    /// Switched to the song and back: nothing is fetched meanwhile, and it goes on at the
    /// clock's picture, with none from before.
    #[test]
    fn a_video_that_rested_goes_on_where_the_clock_is() {
        for kind in [Kind::Failing(u32::MAX), Kind::OpenH264, Kind::Failing(30)] {
            // Further on in the same fragment, in a later one, and back.
            for (from, then) in [(0.41, 1.61), (0.41, 5.21), (4.41, 0.61)] {
                let video = Numbered::start(kind, from);
                video.shown_at(from);
                video.player.rest();
                // What was under way when it was told ends first.
                std::thread::sleep(LOOK_EVERY + Duration::from_millis(100));
                let asked = video.asked.lock().unwrap().len();
                video.seek(5.99);
                std::thread::sleep(Duration::from_millis(50));
                video.seek(then);
                std::thread::sleep(Duration::from_millis(50));
                assert_eq!(video.asked.lock().unwrap().len(), asked, "{kind}, {from} s to {then} s");
                video.player.resume();
                let since = std::time::Instant::now();
                let first = loop {
                    assert!(since.elapsed() < Duration::from_secs(20) && !video.player.failed(), "{kind}: no picture for {then} s");
                    if let Some(f) = video.player.take_due() {
                        break number(&f.image);
                    }
                    std::thread::sleep(Duration::from_millis(1));
                };
                // (Up to `LATE` before it still shows, as when it starts.)
                let due = (then * 25.0) as usize;
                assert!((due - 1..=due).contains(&first), "{kind}, {from} s to {then} s: {first}");
                // The header isn't asked for again.
                assert_eq!(video.asked.lock().unwrap().iter().filter(|from| **from == 0).count(), 1);
            }
        }
    }

    #[test]
    fn a_resting_video_thats_let_go_fetches_nothing_more() {
        // Decoded to its end, so it rests between fragments.
        let video = Numbered::start(Kind::OpenH264, 5.9);
        video.shown_at(5.97);
        std::thread::sleep(LOOK_EVERY);
        video.player.rest();
        std::thread::sleep(LOOK_EVERY + Duration::from_millis(100));
        let asked = video.asked.lock().unwrap().len();
        // The song has gone on elsewhere meanwhile.
        video.seek(0.41);
        drop(video.player);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(video.asked.lock().unwrap().len(), asked);
    }

    #[test]
    fn a_paused_video_keeps_its_picture() {
        let video = Numbered::start(Kind::Failing(u32::MAX), 0.0);
        assert_eq!(video.shown_at(1.01), 25);
        std::thread::sleep(Duration::from_millis(300));
        assert!(video.player.take_due().is_none());
        assert!(video.player.shared.frames.lock().unwrap().len() <= READY);
        assert_eq!(video.shown_at(1.05), 26);
    }

    #[test]
    fn a_streams_header_says_what_range_and_matrix_its_colours_are_in() {
        let tv_709 = Colors { full_range: false, bt601: false };
        assert_eq!(sps_colors(&SPS_360), Some(tv_709));
        assert_eq!(sps_colors(&SPS_1080), Some(tv_709));
        // The same header with its full-range bit set.
        let mut full = SPS_360;
        full[11] |= 0x20;
        assert_eq!(sps_colors(&full), Some(Colors { full_range: true, bt601: false }));
        // Cut off before it gets there; not an SPS at all.
        assert_eq!(sps_colors(&SPS_360[..8]), None);
        assert_eq!(sps_colors(&[0x68, 0xee, 0x3c, 0x80]), None);
    }

    #[test]
    fn tv_range_black_and_white_are_black_and_white() {
        let tv = Colors::default().to_rgb();
        assert_eq!(tv.rgb(16, 128, 128), egui::Color32::BLACK);
        assert_eq!(tv.rgb(235, 128, 128), egui::Color32::WHITE);
        assert_eq!(tv.rgb(126, 128, 128), egui::Color32::from_gray(128));
        // BT.709's pure red: Y 63, U 102, V 240.
        let [r, g, b, _] = tv.rgb(63, 102, 240).to_array();
        assert!(r >= 253 && g <= 2 && b <= 2, "{r} {g} {b}");
        // Full range is as it was.
        let full = Colors { full_range: true, bt601: true }.to_rgb();
        assert_eq!(full.rgb(0, 128, 128), egui::Color32::BLACK);
        assert_eq!(full.rgb(255, 128, 128), egui::Color32::WHITE);
    }

    #[test]
    fn nal_units_get_start_codes() {
        let sample = [0, 0, 0, 2, 9, 9, 0, 0, 0, 1, 7];
        assert_eq!(annex_b(&sample, 4), [0, 0, 0, 1, 9, 9, 0, 0, 0, 1, 7]);
        // Cut off: what's whole stays.
        assert_eq!(annex_b(&sample[..9], 4), [0, 0, 0, 1, 9, 9]);
    }

    #[test]
    fn hls_pictures_become_samples_as_the_file_has_them() {
        // An access unit delimiter, an SPS after a 4-byte start code, a slice after a 3-byte one.
        let idr = [0, 0, 0, 1, 9, 0xf0, 0, 0, 0, 1, 0x67, 0x4d, 0, 0, 1, 0x65, 0x88, 0];
        let p = [0, 0, 1, 0x01, 0x9a];
        assert_eq!(split_annex_b(&idr), [&[9, 0xf0][..], &[0x67, 0x4d], &[0x65, 0x88]]);
        let units = [crate::hls::AccessUnit { pts: 0.5, dts: 0.45, data: idr.to_vec() }, crate::hls::AccessUnit { pts: 0.55, dts: 0.5, data: p.to_vec() }];
        let (bytes, samples) = hls_samples(&units, 0.05);
        assert_eq!(bytes, [0, 0, 0, 2, 9, 0xf0, 0, 0, 0, 2, 0x67, 0x4d, 0, 0, 0, 2, 0x65, 0x88, 0, 0, 0, 2, 0x01, 0x9a]);
        assert_eq!(samples, [Sample { at: 0, size: 18, pts: 0.45 }, Sample { at: 18, size: 6, pts: 0.55 - 0.05 }]);
        // Back to start codes for the decoder; a slice nothing refers to can be left out.
        assert_eq!(annex_b(&bytes[18..], 4), [0, 0, 0, 1, 0x01, 0x9a]);
        assert!(disposable(&bytes[18..], 4) && !disposable(&bytes[..18], 4));
    }

    #[test]
    fn any_jump_outside_whats_decoded_starts_over_where_the_clock_is() {
        let fragments: Vec<Fragment> = (0..5).map(|i| Fragment { offset: i * 100, size: 100, start: i as f64 * 6.0 }).collect();
        // Playing along in fragment 1, frames ready from 7 s.
        assert_eq!(seek_target(&fragments, 1, 7.0, 7.0), None);
        // A skip of a few seconds on, into the next fragment: from there, not decoding
        // the rest of this one first.
        assert_eq!(seek_target(&fragments, 1, 12.5, 7.0), Some(2));
        // A few seconds back, inside what was decoded: over from that fragment.
        assert_eq!(seek_target(&fragments, 1, 4.0, 7.0), Some(0));
        // Just behind what's ready is no seek.
        assert_eq!(seek_target(&fragments, 1, 6.8, 7.0), None);
        // Past the last fragment, there's nothing further to go to.
        assert_eq!(seek_target(&fragments, 5, 29.0, 28.0), None);
    }

    #[test]
    fn only_pictures_nothing_is_made_from_can_be_left_out() {
        // Length-prefixed NAL units: a header byte each (ref_idc in bits 5-6, type below).
        let sample = |headers: &[u8]| headers.iter().flat_map(|&h| [0, 0, 0, 2, h, 0xAA]).collect::<Vec<u8>>();
        assert!(disposable(&sample(&[0x01]), 4)); // a B slice nothing refers to
        assert!(!disposable(&sample(&[0x21]), 4)); // a slice that's referred to
        assert!(!disposable(&sample(&[0x65]), 4)); // the picture a fragment starts from
        assert!(!disposable(&sample(&[0x06, 0x09]), 4)); // no picture at all
        assert!(!disposable(&sample(&[0x01, 0x41]), 4)); // one slice referred to
    }

    #[test]
    fn the_index_lists_fragments_from_after_itself() {
        // Version 0: id, timescale 1000, first pts 0, first offset 10, reserved, 2 references.
        let mut sidx = u32s(&[0, 1, 1000, 0, 10]);
        sidx.extend_from_slice(&[0, 0, 0, 2]);
        sidx.extend(u32s(&[500, 5000, 0, 700, 4000, 0]));
        let f = parse_index(&sidx, 100).unwrap();
        assert_eq!(f, [Fragment { offset: 110, size: 500, start: 0.0 }, Fragment { offset: 610, size: 700, start: 5.0 }]);
        assert_eq!(fragment_at(&f, 0.0), 0);
        assert_eq!(fragment_at(&f, 4.9), 0);
        assert_eq!(fragment_at(&f, 5.0), 1);
        assert_eq!(fragment_at(&f, 99.0), 1);
    }

    #[test]
    fn samples_show_in_display_order_with_the_first_at_zero() {
        // tfhd: no defaults. tfdt v0: base 0. trun: data offset, size and composition offset per sample.
        let tfhd = boxed(b"tfhd", &u32s(&[0, 1]));
        let tfdt = boxed(b"tfdt", &u32s(&[0, 0]));
        let flags = 0x1 | 0x200 | 0x800;
        let trun = boxed(b"trun", &u32s(&[flags, 2, 500, 10, 80, 20, 120]));
        let traf = boxed(b"traf", &[tfhd, tfdt, trun].concat());
        let moof = boxed(b"moof", &traf);
        let samples = parse_fragment(&moof, &track());
        // First: decode time 0 + 80 - start 80. Second: decode time 40 + 120 - 80.
        assert_eq!(samples, [Sample { at: 500, size: 10, pts: 0.0 }, Sample { at: 510, size: 20, pts: 0.08 }]);
    }

    #[test]
    fn a_fragment_cut_short_has_no_made_up_samples() {
        let moof = boxed(b"moof", &[0; 40]);
        assert!(parse_fragment(&moof[..20], &track()).is_empty());
        assert!(parse_fragment(&moof, &track()).is_empty());
    }

    /// A 160×90 frame, grey inside `inner` (in pixels) and black around it.
    fn framed(inner: egui::Rect) -> egui::ColorImage {
        let (w, h) = (160, 90);
        let pixels = (0..w * h).map(|i| if inner.contains(egui::pos2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)) { egui::Color32::from_gray(120) } else { egui::Color32::BLACK }).collect();
        egui::ColorImage { size: [w, h], source_size: egui::vec2(w as f32, h as f32), pixels }
    }

    #[test]
    fn a_4_3_video_sent_as_16_9_has_its_side_bars_found() {
        // 120 of 160 wide: 20 px bars each side, plus 2 for their edge.
        let uv = content_uv(&framed(egui::Rect::from_min_max(egui::pos2(20.0, 0.0), egui::pos2(140.0, 90.0)))).unwrap();
        assert!((uv.left() - 22.0 / 160.0).abs() < 1e-4 && (uv.right() - 138.0 / 160.0).abs() < 1e-4, "{uv:?}");
        assert_eq!((uv.top(), uv.bottom()), (0.0, 1.0));
    }

    #[test]
    fn darkness_at_one_edge_or_all_over_isnt_bars() {
        // Dark down the left only: a dark scene, so nothing is cut.
        let uv = content_uv(&framed(egui::Rect::from_min_max(egui::pos2(30.0, 0.0), egui::pos2(160.0, 90.0)))).unwrap();
        assert_eq!(uv, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));
        // All black: can't tell.
        assert_eq!(content_uv(&framed(egui::Rect::NOTHING)), None);
    }

    #[test]
    fn ts_diff_handles_33bit_mpeg_ts_wraparound() {
        assert!((ts_diff(10.5, 10.0) - 0.5).abs() < 1e-6);
        assert!((ts_diff(10.0, 10.5) + 0.5).abs() < 1e-6);
        assert!((ts_diff(2.0, TS_WRAP - 3.0) - 5.0).abs() < 1e-5);
        assert!((ts_diff(TS_WRAP - 3.0, 2.0) + 5.0).abs() < 1e-5);
    }

    #[test]
    fn live_video_picks_audio_synced_sequence_and_clamps_to_window() {
        let sync = |seq, audio_pos| Some(crate::stream::LiveSync { seq, audio_pos, media_ts: Some(1000.0) });
        assert_eq!(pick_live_seq(None, 10, 0, false, 5.0, 0.0, None), LiveStep::Wait);
        assert_eq!(pick_live_seq(None, 10, 0, true, 5.0, 0.0, None), LiveStep::Ended);
        // Without audio sync, starts near the live edge (last 3 segments).
        assert_eq!(pick_live_seq(None, 10, 10, false, 5.0, 0.0, None), LiveStep::Fetch { seq: 17, reset_decoder: false });
        // With audio sync, picks the matching sequence clamped into [first, end - 1].
        assert_eq!(pick_live_seq(None, 10, 10, false, 5.0, 11.0, sync(12, 0.0)), LiveStep::Fetch { seq: 14, reset_decoder: false });
        assert_eq!(pick_live_seq(None, 10, 5, false, 5.0, 100.0, sync(12, 0.0)), LiveStep::Fetch { seq: 14, reset_decoder: false });
        assert_eq!(pick_live_seq(None, 10, 5, false, 5.0, 0.0, sync(3, 0.0)), LiveStep::Fetch { seq: 10, reset_decoder: false });
        // Advances sequentially, waits at the live edge, ends once #EXT-X-ENDLIST arrives.
        assert_eq!(pick_live_seq(Some(14), 10, 5, false, 5.0, 10.0, sync(12, 0.0)), LiveStep::Fetch { seq: 14, reset_decoder: false });
        assert_eq!(pick_live_seq(Some(15), 10, 5, false, 5.0, 15.0, sync(12, 0.0)), LiveStep::Wait);
        assert_eq!(pick_live_seq(Some(15), 10, 5, true, 5.0, 15.0, sync(12, 0.0)), LiveStep::Ended);
        // Falls behind window or jumps far behind audio: resets decoder and catches up.
        assert_eq!(pick_live_seq(Some(8), 10, 5, false, 5.0, 12.0, sync(12, 0.0)), LiveStep::Fetch { seq: 14, reset_decoder: true });
        assert_eq!(pick_live_seq(Some(10), 10, 10, false, 5.0, 26.0, sync(10, 0.0)), LiveStep::Fetch { seq: 15, reset_decoder: true });
        // Broadcast restart (playlist sequence reset far below cur): jumps to latest edge and resets.
        assert_eq!(pick_live_seq(Some(100), 1, 5, false, 5.0, 0.0, None), LiveStep::Fetch { seq: 3, reset_decoder: true });
    }

    #[test]
    fn live_hls_video_decodes_arriving_segments_and_syncs_to_audio() {
        use std::io::{Read, Write};
        fn mpeg2_crc(data: &[u8]) -> u32 {
            let mut crc = u32::MAX;
            for &b in data {
                crc ^= (b as u32) << 24;
                for _ in 0..8 {
                    crc = if crc & 0x8000_0000 != 0 { crc << 1 ^ 0x04c1_1db7 } else { crc << 1 };
                }
            }
            crc
        }
        fn ts_pkt(pid: u16, start: bool, counter: u8, payload: &[u8]) -> Vec<u8> {
            let mut p = vec![0x47, (start as u8) << 6 | (pid >> 8) as u8, pid as u8];
            let stuffing = 184 - payload.len();
            if stuffing == 0 {
                p.push(0x10 | (counter & 0x0f));
            } else {
                p.push(0x30 | (counter & 0x0f));
                p.push(stuffing as u8 - 1);
                if stuffing > 1 {
                    p.push(0);
                    p.extend(std::iter::repeat_n(0xff, stuffing - 2));
                }
            }
            p.extend_from_slice(payload);
            p
        }
        fn psi_section(table: u8, id: u16, body: &[u8]) -> Vec<u8> {
            let len = 5 + body.len() + 4;
            let mut s = vec![table, 0xb0 | (len >> 8) as u8, len as u8, (id >> 8) as u8, id as u8, 0xc1, 0, 0];
            s.extend_from_slice(body);
            s.extend_from_slice(&mpeg2_crc(&s).to_be_bytes());
            let mut payload = vec![0];
            payload.extend(s);
            payload
        }
        fn ts_stamp(prefix: u8, t: u64) -> [u8; 5] {
            [prefix << 4 | ((t >> 29) & 0x0e) as u8 | 1, (t >> 22) as u8, ((t >> 14) & 0xfe) as u8 | 1, (t >> 7) as u8, ((t << 1) & 0xfe) as u8 | 1]
        }

        let (init_end, index) = file_ranges(NUMBERED).unwrap();
        let (track, fragments) = file_track(NUMBERED, &VideoStream { init_end, index, ..file_at(String::new(), 0) }).unwrap();
        assert!(fragments.len() >= 2);
        let base_ts = 1000.0;
        let build_seg = |f: Fragment| -> Vec<u8> {
            let mut out = Vec::new();
            out.extend(ts_pkt(0, true, 0, &psi_section(0, 1, &[0, 1, 0xf0, 0x00])));
            out.extend(ts_pkt(0x1000, true, 0, &psi_section(2, 1, &[0xe1, 0x00, 0xf0, 0x00, 0x1b, 0xe1, 0x00, 0xf0, 0x00])));
            let mut cc = 0u8;
            let bytes = &NUMBERED[f.offset as usize..][..f.size as usize];
            for (n, s) in parse_fragment(bytes, &track).into_iter().enumerate() {
                let mut au = vec![0, 0, 0, 1, 9, 0xf0];
                if n == 0 {
                    au.extend_from_slice(&track.params);
                }
                au.extend(annex_b(&bytes[s.at..s.at + s.size], track.nal_len));
                let pts_90k = ((base_ts + s.pts) * 90_000.0).round() as u64;
                let mut pes = vec![0, 0, 1, 0xe0, 0, 0, 0x80, 0xc0, 10];
                pes.extend(ts_stamp(3, pts_90k));
                pes.extend(ts_stamp(1, pts_90k));
                pes.extend_from_slice(&au);
                for (ci, chunk) in pes.chunks(184).enumerate() {
                    out.extend(ts_pkt(0x100, ci == 0, cc, chunk));
                    cc = cc.wrapping_add(1);
                }
            }
            out
        };
        let segs = Arc::new(vec![build_seg(fragments[0]), build_seg(fragments[1])]);
        let seg_dur = fragments[1].start - fragments[0].start;
        let polls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let segs_srv = segs.clone();
        let polls_srv = polls.clone();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(mut socket) = socket else { return };
                let mut req = Vec::new();
                while !req.ends_with(b"\r\n\r\n") {
                    let mut buf = [0u8; 512];
                    match socket.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let line = String::from_utf8_lossy(&req).lines().next().unwrap_or_default().to_owned();
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                let (ct, body): (&str, Vec<u8>) = if path == "/live.m3u8" {
                    let n = polls_srv.fetch_add(1, Ordering::Relaxed);
                    let mut m3u8 = format!("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:10\n#EXTINF:{seg_dur:.3},\nseg10.ts\n", seg_dur.ceil().max(1.0) as u32);
                    if n >= 1 {
                        m3u8.push_str(&format!("#EXTINF:{seg_dur:.3},\nseg11.ts\n"));
                    }
                    ("application/vnd.apple.mpegurl", m3u8.into_bytes())
                } else if path == "/seg10.ts" {
                    ("video/mp2t", segs_srv[0].clone())
                } else if path == "/seg11.ts" {
                    ("video/mp2t", segs_srv[1].clone())
                } else {
                    let _ = write!(socket, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                };
                let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = socket.write_all(&body);
            }
        });

        let live_shared = crate::stream::Shared::live(None);
        let live_buf = live_shared.live.clone().unwrap();
        live_buf.set_sync(crate::stream::LiveSync { seq: 10, audio_pos: 0.0, media_ts: Some(base_ts) });
        let status = Arc::new(AudioStatus::default());
        status.set_live(1, Some(live_buf));
        status.position_ms.store(0, Ordering::Relaxed);
        status.playing.store(false, Ordering::Relaxed);

        let stream = VideoStream {
            url: format!("http://{addr}/live.m3u8"),
            itag: 0,
            size: None,
            width: 162,
            height: 90,
            init_end: 0,
            index: (0, 0),
            user_agent: "agent".into(),
            hls: Some(format!("http://{addr}/master.m3u8")),
            made_for: None,
            live: true,
        };
        let player = Player::start_with(
            Kind::OpenH264,
            reqwest::Client::new,
            stream,
            status.clone(),
            Box::new(|_| panic!("unexpected refresh")),
            Arc::default(),
        );

        let wait_frame = |at_ms: u64, min_pts: f64| -> Frame {
            status.position_ms.store(at_ms, Ordering::Relaxed);
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                assert!(!player.failed(), "live video player failed");
                if let Some(f) = player.take_due()
                    && f.pts >= min_pts
                {
                    return f;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("timed out waiting for live frame at {at_ms} ms");
        };

        let first = wait_frame(0, 0.0);
        assert_eq!(number(&first.image), (first.pts * 25.0).round() as usize);
        let next_ms = 400u64;
        let second = wait_frame(next_ms, 0.3);
        assert_eq!(number(&second.image), (second.pts * 25.0).round() as usize);
        assert!(second.pts > first.pts && second.pts <= next_ms as f64 / 1000.0 + 0.05);
        drop(player);
    }

    #[test]
    fn live_anchor_rewinds_when_video_starts_ahead_of_audio() {
        let sync = crate::stream::LiveSync { seq: 100, audio_pos: 0.0, media_ts: Some(500.0) };
        let step = resolve_live_anchor(None, 102, 98, 510.0, 5.0, 0.0, Some(sync), false);
        assert_eq!(
            step,
            LiveAnchorStep::Rewind {
                seq: 100,
                anchor: LiveAnchor { media_ts: 500.0, audio_pos: 0.0, synced_to_audio: true },
            }
        );
    }

    #[test]
    fn live_video_selects_and_rewinds_before_read_ahead_audio_anchor() {
        let sync = crate::stream::LiveSync { seq: 102, audio_pos: 10.0, media_ts: Some(510.0) };
        // Heard clock trails emitted audio by ~8.4 s (e.g. Chromecast latency).
        assert_eq!(
            pick_live_seq(None, 98, 6, false, 5.0, 1.598, Some(sync)),
            LiveStep::Fetch { seq: 100, reset_decoder: false }
        );
        assert_eq!(
            resolve_live_anchor(None, 102, 98, 510.0, 5.0, 1.598, Some(sync), false),
            LiveAnchorStep::Rewind {
                seq: 100,
                anchor: LiveAnchor { media_ts: 510.0, audio_pos: 10.0, synced_to_audio: true },
            }
        );
    }

    #[test]
    fn live_anchor_falls_back_to_clock_after_long_pause_and_resyncs_when_audio_catches_up() {
        let old_sync = crate::stream::LiveSync { seq: 100, audio_pos: 0.0, media_ts: Some(500.0) };
        // After a long pause on a 6-segment window (110..116), video starts at seq 113 (ts 565) while audio plays seq 100 (ts 500).
        let first_step = resolve_live_anchor(None, 113, 110, 565.0, 5.0, 0.0, Some(old_sync), false);
        let fallback = LiveAnchor { media_ts: 565.0, audio_pos: 0.0, synced_to_audio: false };
        assert_eq!(first_step, LiveAnchorStep::Decode { anchor: fallback, reset_decoder: false });

        // Next segment continues smoothly under the clock fallback without resetting the decoder.
        let second_step = resolve_live_anchor(Some(fallback), 114, 110, 570.0, 5.0, 5.0, Some(old_sync), false);
        assert_eq!(second_step, LiveAnchorStep::Decode { anchor: fallback, reset_decoder: false });

        // Once audio catches up into the live window, video snaps back onto audio's sync anchor.
        let caught_up = crate::stream::LiveSync { seq: 115, audio_pos: 10.0, media_ts: Some(575.0) };
        let resync = resolve_live_anchor(Some(fallback), 115, 110, 575.0, 5.0, 10.0, Some(caught_up), false);
        assert_eq!(
            resync,
            LiveAnchorStep::Decode {
                anchor: LiveAnchor { media_ts: 575.0, audio_pos: 10.0, synced_to_audio: true },
                reset_decoder: true,
            }
        );
    }

    fn live_ts_segments(base_ts: f64) -> (Vec<Vec<u8>>, f64) {
        fn ts_pkt(pid: u16, pusi: bool, cc: u8, payload: &[u8]) -> [u8; 188] {
            let mut p = [0xffu8; 188];
            p[0] = 0x47;
            p[1] = if pusi { 0x40 } else { 0 } | ((pid >> 8) as u8 & 0x1f);
            p[2] = pid as u8;
            let room = 184;
            if payload.len() >= room {
                p[3] = 0x10 | (cc & 0x0f);
                p[4..].copy_from_slice(&payload[..room]);
            } else {
                let af = room - payload.len();
                p[3] = 0x30 | (cc & 0x0f);
                p[4] = (af - 1) as u8;
                if af >= 2 {
                    p[5] = 0;
                }
                p[4 + af..].copy_from_slice(payload);
            }
            p
        }
        fn mpeg2_crc(data: &[u8]) -> u32 {
            let mut crc = 0xffff_ffffu32;
            for &b in data {
                crc ^= (b as u32) << 24;
                for _ in 0..8 {
                    crc = if crc & 0x8000_0000 != 0 { (crc << 1) ^ 0x04c1_1db7 } else { crc << 1 };
                }
            }
            crc
        }
        fn psi_section(table_id: u8, id: u16, body: &[u8]) -> Vec<u8> {
            let len = (5 + body.len() + 4) as u16;
            let mut s = vec![table_id, 0xb0 | ((len >> 8) as u8 & 0x0f), len as u8, (id >> 8) as u8, id as u8, 0xc1, 0, 0];
            s.extend_from_slice(body);
            s.extend_from_slice(&mpeg2_crc(&s).to_be_bytes());
            let mut payload = vec![0];
            payload.extend(s);
            payload
        }
        fn ts_stamp(prefix: u8, t: u64) -> [u8; 5] {
            [prefix << 4 | ((t >> 29) & 0x0e) as u8 | 1, (t >> 22) as u8, ((t >> 14) & 0xfe) as u8 | 1, (t >> 7) as u8, ((t << 1) & 0xfe) as u8 | 1]
        }

        let (init_end, index) = file_ranges(NUMBERED).unwrap();
        let (track, fragments) = file_track(NUMBERED, &VideoStream { init_end, index, ..file_at(String::new(), 0) }).unwrap();
        assert!(fragments.len() >= 2);
        let build_seg = |f: Fragment| -> Vec<u8> {
            let mut out = Vec::new();
            out.extend(ts_pkt(0, true, 0, &psi_section(0, 1, &[0, 1, 0xf0, 0x00])));
            out.extend(ts_pkt(0x1000, true, 0, &psi_section(2, 1, &[0xe1, 0x00, 0xf0, 0x00, 0x1b, 0xe1, 0x00, 0xf0, 0x00])));
            let mut cc = 0u8;
            let bytes = &NUMBERED[f.offset as usize..][..f.size as usize];
            for (n, s) in parse_fragment(bytes, &track).into_iter().enumerate() {
                let mut au = vec![0, 0, 0, 1, 9, 0xf0];
                if n == 0 {
                    au.extend_from_slice(&track.params);
                }
                au.extend(annex_b(&bytes[s.at..s.at + s.size], track.nal_len));
                let pts_90k = ((base_ts + s.pts) * 90_000.0).round() as u64;
                let mut pes = vec![0, 0, 1, 0xe0, 0, 0, 0x80, 0xc0, 10];
                pes.extend(ts_stamp(3, pts_90k));
                pes.extend(ts_stamp(1, pts_90k));
                pes.extend_from_slice(&au);
                for (ci, chunk) in pes.chunks(184).enumerate() {
                    out.extend(ts_pkt(0x100, ci == 0, cc, chunk));
                    cc = cc.wrapping_add(1);
                }
            }
            out
        };
        (vec![build_seg(fragments[0]), build_seg(fragments[1])], fragments[1].start - fragments[0].start)
    }

    #[test]
    fn wait_stop_ignores_frame_wakeups_and_ends_on_stop() {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let h = std::thread::spawn(move || {
            let started = Instant::now();
            (s.wait_stop(Duration::from_millis(300)), started.elapsed())
        });
        let spam_until = Instant::now() + Duration::from_millis(120);
        while Instant::now() < spam_until {
            shared.took();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!h.is_finished(), "wait_stop woke up early on frame notifications");
        let (stopped, elapsed) = h.join().unwrap();
        assert!(!stopped);
        assert!(elapsed >= Duration::from_millis(250), "elapsed={elapsed:?}");

        let s = shared.clone();
        let h = std::thread::spawn(move || {
            let started = Instant::now();
            (s.wait_stop(Duration::from_secs(5)), started.elapsed())
        });
        std::thread::sleep(Duration::from_millis(30));
        shared.stop();
        let (stopped, elapsed) = h.join().unwrap();
        assert!(stopped);
        assert!(elapsed < Duration::from_secs(1), "elapsed={elapsed:?}");
    }

    #[test]
    fn live_hls_prefetches_next_segment_while_current_is_showing() {
        use std::io::{Read, Write};
        let base_ts = 1000.0;
        let (segs, seg_dur) = live_ts_segments(base_ts);
        let segs = Arc::new(segs);
        let seg11_asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let segs_srv = segs.clone();
        let seg11_srv = seg11_asked.clone();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(mut socket) = socket else { return };
                let mut req = Vec::new();
                while !req.ends_with(b"\r\n\r\n") {
                    let mut buf = [0u8; 512];
                    match socket.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let line = String::from_utf8_lossy(&req).lines().next().unwrap_or_default().to_owned();
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                let (ct, body): (&str, Vec<u8>) = if path == "/live.m3u8" {
                    let m3u8 = format!(
                        "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:10\n#EXTINF:{seg_dur:.3},\nseg10.ts\n#EXTINF:{seg_dur:.3},\nseg11.ts\n",
                        seg_dur.ceil().max(1.0) as u32
                    );
                    ("application/vnd.apple.mpegurl", m3u8.into_bytes())
                } else if path == "/seg10.ts" {
                    ("video/mp2t", segs_srv[0].clone())
                } else if path == "/seg11.ts" {
                    seg11_srv.fetch_add(1, Ordering::Relaxed);
                    ("video/mp2t", segs_srv[1].clone())
                } else {
                    let _ = write!(socket, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                };
                let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = socket.write_all(&body);
            }
        });

        let live_shared = crate::stream::Shared::live(None);
        let live_buf = live_shared.live.clone().unwrap();
        live_buf.set_sync(crate::stream::LiveSync { seq: 10, audio_pos: 0.0, media_ts: Some(base_ts) });
        let status = Arc::new(AudioStatus::default());
        status.set_live(1, Some(live_buf));
        status.position_ms.store(0, Ordering::Relaxed);
        status.playing.store(false, Ordering::Relaxed);

        let stream = VideoStream {
            url: format!("http://{addr}/live.m3u8"),
            itag: 0,
            size: None,
            width: 162,
            height: 90,
            init_end: 0,
            index: (0, 0),
            user_agent: "agent".into(),
            hls: Some(format!("http://{addr}/master.m3u8")),
            made_for: None,
            live: true,
        };
        let player = Player::start_with(
            Kind::OpenH264,
            reqwest::Client::new,
            stream,
            status,
            Box::new(|_| panic!("unexpected refresh")),
            Arc::default(),
        );

        let deadline = Instant::now() + Duration::from_secs(5);
        while seg11_asked.load(Ordering::Relaxed) == 0 && Instant::now() < deadline {
            assert!(!player.failed(), "live video player failed");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(seg11_asked.load(Ordering::Relaxed) >= 1, "seg11.ts was not prefetched while seg10.ts was showing");
        drop(player);
    }

    #[test]
    fn live_hls_survives_transient_playlist_errors_and_reloads_stale_playlist() {
        use std::io::{Read, Write};
        let base_ts = 1000.0;
        let (segs, seg_dur) = live_ts_segments(base_ts);
        let segs = Arc::new(segs);
        let polls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let segs_srv = segs.clone();
        let polls_srv = polls.clone();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(mut socket) = socket else { return };
                let mut req = Vec::new();
                while !req.ends_with(b"\r\n\r\n") {
                    let mut buf = [0u8; 512];
                    match socket.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let line = String::from_utf8_lossy(&req).lines().next().unwrap_or_default().to_owned();
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                if path == "/live.m3u8" {
                    let n = polls_srv.fetch_add(1, Ordering::Relaxed);
                    if n < 2 {
                        let _ = write!(socket, "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        continue;
                    }
                    let mut m3u8 = format!(
                        "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:10\n#EXTINF:{seg_dur:.3},\nseg10.ts\n",
                        seg_dur.ceil().max(1.0) as u32
                    );
                    if n >= 3 {
                        m3u8.push_str(&format!("#EXTINF:{seg_dur:.3},\nseg11.ts\n#EXT-X-ENDLIST\n"));
                    }
                    let body = m3u8.into_bytes();
                    let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = socket.write_all(&body);
                } else if path == "/seg10.ts" {
                    let body = &segs_srv[0];
                    let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = socket.write_all(body);
                } else if path == "/seg11.ts" {
                    let body = &segs_srv[1];
                    let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = socket.write_all(body);
                } else {
                    let _ = write!(socket, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
            }
        });

        let live_shared = crate::stream::Shared::live(None);
        let live_buf = live_shared.live.clone().unwrap();
        live_buf.set_sync(crate::stream::LiveSync { seq: 10, audio_pos: 0.0, media_ts: Some(base_ts) });
        let status = Arc::new(AudioStatus::default());
        status.set_live(1, Some(live_buf));
        status.position_ms.store(0, Ordering::Relaxed);
        status.playing.store(false, Ordering::Relaxed);

        let stream = VideoStream {
            url: format!("http://{addr}/live.m3u8"),
            itag: 0,
            size: None,
            width: 162,
            height: 90,
            init_end: 0,
            index: (0, 0),
            user_agent: "agent".into(),
            hls: Some(format!("http://{addr}/master.m3u8")),
            made_for: None,
            live: true,
        };
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let handle = rt.handle().clone();
        let player = Player::start_with(
            Kind::OpenH264,
            reqwest::Client::new,
            stream,
            status.clone(),
            Box::new(move |_| handle.spawn(async { Err(anyhow::anyhow!("no refresh in test")) })),
            Arc::default(),
        );

        let wait_frame = |at_ms: u64, min_pts: f64| -> Frame {
            status.position_ms.store(at_ms, Ordering::Relaxed);
            let deadline = Instant::now() + Duration::from_secs(12);
            while Instant::now() < deadline {
                assert!(!player.failed(), "live video player failed");
                if let Some(f) = player.take_due()
                    && f.pts >= min_pts
                {
                    return f;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("timed out waiting for live frame at {at_ms} ms");
        };

        let first = wait_frame(0, 0.0);
        let next_ms = ((seg_dur * 1000.0) as u64).max(400);
        let second = wait_frame(next_ms, (seg_dur - 0.1).max(0.3));
        assert!(second.pts > first.pts);
        assert!(polls.load(Ordering::Relaxed) >= 4);
        drop(player);
    }

    #[test]
    fn live_pipe_rewind_keeps_terminal_ended_item() {
        let shared = Shared::default();
        let pipe = LivePipe::new();
        pipe.push(LiveItem::Segment { seq: 10, first: 10, target_duration_s: 5.0, reset_decoder: false, data: bytes::Bytes::new() });
        pipe.push(LiveItem::Ended);

        pipe.rewind(9);

        assert_eq!(pipe.take_rewind(), Some(9));
        assert!(matches!(pipe.pop(&shared), Some(LiveItem::Ended)));
        pipe.close();
        assert!(pipe.pop(&shared).is_none());
    }

    #[test]
    fn live_anchor_skips_forward_when_segment_is_far_behind_audio() {
        let sync = crate::stream::LiveSync { seq: 105, audio_pos: 25.0, media_ts: Some(525.0) };
        let step = resolve_live_anchor(None, 100, 100, 500.0, 5.0, 25.0, Some(sync), false);
        assert_eq!(
            step,
            LiveAnchorStep::Rewind {
                seq: 105,
                anchor: LiveAnchor { media_ts: 525.0, audio_pos: 25.0, synced_to_audio: true },
            }
        );

        // When audio has not moved ahead of the segment, keep the clock fallback instead of looping on the same seq.
        let same_seq_sync = crate::stream::LiveSync { seq: 100, audio_pos: 25.0, media_ts: Some(525.0) };
        let fallback = resolve_live_anchor(None, 100, 100, 500.0, 5.0, 25.0, Some(same_seq_sync), false);
        assert_eq!(
            fallback,
            LiveAnchorStep::Decode {
                anchor: LiveAnchor { media_ts: 500.0, audio_pos: 25.0, synced_to_audio: false },
                reset_decoder: false,
            }
        );

        // If a broadcast restarted its numbering, a jump of 12+ segments falls back instead of refetching the same segment.
        let far_sync = crate::stream::LiveSync { seq: 112, audio_pos: 60.0, media_ts: Some(560.0) };
        let far_fallback = resolve_live_anchor(None, 100, 100, 500.0, 5.0, 60.0, Some(far_sync), false);
        assert_eq!(
            far_fallback,
            LiveAnchorStep::Decode {
                anchor: LiveAnchor { media_ts: 500.0, audio_pos: 60.0, synced_to_audio: false },
                reset_decoder: false,
            }
        );

        let edge_sync = crate::stream::LiveSync { seq: 111, audio_pos: 55.0, media_ts: Some(555.0) };
        let edge_skip = resolve_live_anchor(None, 100, 100, 500.0, 5.0, 55.0, Some(edge_sync), false);
        assert_eq!(
            edge_skip,
            LiveAnchorStep::Rewind {
                seq: 111,
                anchor: LiveAnchor { media_ts: 555.0, audio_pos: 55.0, synced_to_audio: true },
            }
        );
    }

    #[test]
    fn live_pipe_drops_segments_pushed_while_rewind_pending() {
        let shared = Shared::default();
        let pipe = LivePipe::new();
        pipe.rewind(105);
        pipe.push(LiveItem::Segment { seq: 101, first: 100, target_duration_s: 5.0, reset_decoder: false, data: bytes::Bytes::new() });
        pipe.push(LiveItem::Ended);

        assert_eq!(pipe.take_rewind(), Some(105));
        assert!(matches!(pipe.pop(&shared), Some(LiveItem::Ended)));
        pipe.close();
        assert!(pipe.pop(&shared).is_none());
    }
}
