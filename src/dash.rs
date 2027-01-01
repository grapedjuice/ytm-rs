//! FLAC from one of the user's own sources that comes as a DASH stream: a manifest (an MPD,
//! which is XML) that lists a song's audio as an init segment and fragments of MP4.
//!
//! Read here are the manifest (`parse`), the init segment (`Track`) and the fragments
//! (`Track::fragment`). The fragments are the buffer's blocks (`stream::Shared::fragmented`),
//! and `FlacSource` reads their frames in order and decodes them with Symphonia.
//!
//! All of it is a server's word: what it says is only taken as far as it's checked, counted
//! with sums that can't overflow, and held to the limits below before anything is laid out
//! by it. What isn't supported is refused by name, and the song then plays from elsewhere.
//! Where the addresses may lead is the caller's to say (`sources::may_fetch`); none of them
//! are in an error, since they may hold a token.

use std::num::NonZero;
use std::ops::Range;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use roxmltree::Node;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_FLAC, CodecParameters, Decoder, DecoderOptions};
use symphonia::core::checksum::Crc16Ansi;
use symphonia::core::formats::Packet;
use symphonia::core::io::Monitor;
use symphonia::default::codecs::FlacDecoder;
use url::Url;

use crate::stream::StreamReader;
use crate::video::{be32, be64};

/// The most segments a song may have: over two hours of them at 2 s each, and packagers
/// make them longer than that. The list of addresses is laid out by this.
const SEGMENTS: usize = 4096;
/// The longest address a segment may have, and the longest template one is made from.
const ADDRESS: usize = 4096;
/// The most parts of XML read from a manifest: several for every segment there may be.
const NODES: u32 = 50_000;
/// How deep a manifest's tags may go, how many attributes one may have and how many XML
/// namespaces all of it may name (`plain`): several times what any ordinary one has.
const DEPTH: usize = 32;
const ATTRIBUTES: usize = 64;
const NAMESPACES: usize = 32;
/// How many frames in a row may be damaged before the stream is given up on.
const DAMAGED: u32 = 10;
/// The most FLAC frames in one segment, far more than any song's has (a frame is about a
/// tenth of a second, and a twentieth or less in hi-res).
const FRAMES: usize = 65_536;
/// How far (seconds) what the manifest, its segments and the FLAC itself say of the song's
/// length may be apart.
const AGREE: f64 = 2.0;
const NANOS: u128 = 1_000_000_000;

/// What a manifest says of the audio that's played from it. (Its addresses may hold a token:
/// no `Debug`.)
pub struct Manifest {
    pub init: Url,
    /// Each segment's start (s, from the first one's) and its address.
    pub segments: Vec<(f64, String)>,
    /// How long the segments run together, and the last one alone (s).
    listed: f64,
    last: f64,
    /// How long the manifest says the whole runs (s), if it does.
    said: Option<f64>,
}

impl Manifest {
    /// How long the song runs: as the FLAC has it, where it says, or as the segments add
    /// up to. An error unless all that's said of it agrees.
    pub fn length(&self, track: &Track) -> anyhow::Result<Duration> {
        let mut length = self.listed;
        if let Some(said) = self.said {
            // Segments of one length each: the last is cut off where the song ends.
            if length > said && length - said < self.last {
                length = said;
            }
            anyhow::ensure!((length - said).abs() <= AGREE, "its manifest says it runs {said:.0} s, and lists {length:.0} s of it");
        }
        if track.total > 0 {
            let whole = track.total as f64 / track.rate as f64;
            anyhow::ensure!((length - whole).abs() <= AGREE, "its manifest lists {length:.0} s, and its audio says it runs {whole:.0} s");
            length = whole;
        }
        Ok(Duration::try_from_secs_f64(length)?)
    }
}

fn is(node: &Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| is(n, name))
}

/// A whole number an attribute says.
fn whole(text: &str, name: &str) -> anyhow::Result<u64> {
    text.trim().parse().map_err(|_| anyhow::anyhow!("its manifest's {name} isn't a number that can be used"))
}

/// A length as XML writes one ("PT3M45.5S"), in nanoseconds. Years and months, which have
/// no one length, only as none.
fn nanos(text: &str) -> Option<u64> {
    let (date, time) = text.trim().strip_prefix('P').map(|rest| rest.split_once('T').unwrap_or((rest, "")))?;
    let (mut sum, mut any) = (0u64, false);
    for (mut rest, units) in [(date, [('Y', 0), ('M', 0), ('D', 86_400)]), (time, [('H', 3600), ('M', 60), ('S', 1)])] {
        while !rest.is_empty() {
            let at = rest.find(|c: char| c.is_ascii_alphabetic())?;
            let unit = char::from(rest.as_bytes()[at]);
            let secs = units.iter().find(|(name, _)| *name == unit)?.1;
            let (count, part) = rest[..at].split_once('.').unwrap_or((&rest[..at], ""));
            if count.is_empty() || !count.bytes().chain(part.bytes()).all(|b| b.is_ascii_digit()) || (unit != 'S' && !part.is_empty()) {
                return None;
            }
            let count: u64 = count.parse().ok()?;
            if secs == 0 && count > 0 {
                return None;
            }
            let part: u64 = format!("{part:0<9.9}").parse().ok()?;
            sum = sum.checked_add(count.checked_mul(secs)?.checked_mul(NANOS as u64)?)?.checked_add(part)?;
            any = true;
            rest = &rest[at + 1..];
        }
    }
    any.then_some(sum)
}

/// A piece of an address template, with what's the same for every segment filled in.
enum Part {
    Text(String),
    /// The segment's number, in at least so many digits.
    Number(usize),
    /// Its start, likewise.
    Time(usize),
}

fn template(text: &str, id: &str, bandwidth: Option<&str>) -> anyhow::Result<Vec<Part>> {
    anyhow::ensure!(text.len().max(id.len()) <= ADDRESS, "its manifest's addresses are too long");
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('$') {
        parts.push(Part::Text(before.to_owned()));
        let (name, after) = after.split_once('$').ok_or_else(|| anyhow::anyhow!("its manifest's address template isn't closed"))?;
        rest = after;
        let (name, digits) = match name.split_once('%') {
            None => (name, None),
            Some((name, form)) => {
                let digits = form.strip_prefix('0').and_then(|f| f.strip_suffix('d')).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=20).contains(n));
                anyhow::ensure!(digits.is_some(), "its manifest's address template writes a number in a way that isn't supported");
                (name, digits)
            }
        };
        let wide = digits.unwrap_or(1);
        parts.push(match name {
            "" if digits.is_none() => Part::Text("$".to_owned()),
            "RepresentationID" if digits.is_none() => Part::Text(id.to_owned()),
            "Bandwidth" => Part::Text(format!("{:0wide$}", whole(bandwidth.unwrap_or_default(), "bandwidth")?)),
            "Number" => Part::Number(wide),
            "Time" => Part::Time(wide),
            _ => anyhow::bail!("its manifest's address template asks for something that isn't supported"),
        });
        // (The id may be named over and over.)
        let long: usize = parts.iter().map(|p| if let Part::Text(text) = p { text.len() } else { 1 }).sum();
        anyhow::ensure!(long <= ADDRESS, "its manifest's addresses are too long");
    }
    parts.push(Part::Text(rest.to_owned()));
    Ok(parts)
}

/// The address a template makes for a segment.
fn filled(parts: &[Part], number: u64, time: u64) -> String {
    parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.clone(),
            Part::Number(wide) => format!("{number:0wide$}"),
            Part::Time(wide) => format!("{time:0wide$}"),
        })
        .collect()
}

/// Whether a manifest is as simple as manifests are, by one pass over its text: nothing too
/// deep, with too many attributes or too many namespaces, and no DTD. The XML reader goes
/// deeper into the stack with every tag inside another, until that ends the app, and its work
/// on the other two grows far faster than they do. This reads comments, CDATA, processing
/// instructions and quotes as that does, so nothing hides in one; it needn't find other
/// mistakes, which that does. (What DLNA speakers say is held to it too.)
pub fn plain(xml: &str) -> Option<()> {
    let b = xml.as_bytes();
    let past = |from: usize, end: &str| Some(from + xml.get(from..)?.find(end)? + end.len());
    // Past the end of the tag that's open at `at`, and how many attributes and namespaces are
    // in it.
    let tag = |mut at: usize| {
        let (mut attributes, mut namespaces) = (0, 0);
        loop {
            match *b.get(at)? {
                b'>' => return Some((at + 1, attributes, namespaces)),
                quote @ (b'"' | b'\'') => at = past(at + 1, if quote == b'"' { "\"" } else { "'" })?,
                c => {
                    attributes += usize::from(c == b'=');
                    namespaces += usize::from(b[at..].starts_with(b"xmlns"));
                    at += 1;
                }
            }
        }
    };
    let (mut at, mut depth, mut namespaces) = (0, 0usize, 0);
    while let Some(next) = b[at..].iter().position(|c| *c == b'<') {
        at += next;
        let rest = &b[at..];
        at = if rest.starts_with(b"<!--") {
            past(at + 4, "-->")?
        } else if rest.starts_with(b"<![CDATA[") {
            past(at + 9, "]]>")?
        } else if rest.starts_with(b"<!") {
            return None;
        } else if rest.starts_with(b"<?xml ") {
            // (Its attributes are read as a tag's, quotes and all.)
            tag(at)?.0
        } else if rest.starts_with(b"<?") {
            past(at + 2, "?>")?
        } else {
            let (end, attributes, named) = tag(at)?;
            namespaces += named;
            if rest.starts_with(b"</") {
                depth = depth.saturating_sub(1);
            } else if b[end - 2] != b'/' {
                depth += 1;
            }
            if depth > DEPTH || attributes > ATTRIBUTES || namespaces > NAMESPACES {
                return None;
            }
            end
        };
    }
    Some(())
}

/// Reads an MPD fetched from `at` (where it was after redirects): where the audio of its
/// best FLAC is, every address one that `may` be fetched.
pub fn parse(xml: &str, at: &Url, may: &dyn Fn(&Url) -> bool) -> anyhow::Result<Manifest> {
    // (What's wrong with the XML isn't said: an address could be in it. No DTD is read.)
    let xml = xml.trim_start_matches('\u{feff}');
    plain(xml).ok_or_else(|| anyhow::anyhow!("its manifest can't be read (it's broken, or not as simple as one is)"))?;
    let options = roxmltree::ParsingOptions { nodes_limit: NODES, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, options).map_err(|_| anyhow::anyhow!("its manifest can't be read"))?;
    let mpd = doc.root_element();
    anyhow::ensure!(is(&mpd, "MPD"), "its manifest isn't a DASH one");
    anyhow::ensure!(mpd.attribute("type").is_none_or(|t| t == "static"), "its manifest is of a live stream");
    let linked = |n: Node| n.attributes().any(|a| a.name() == "href" && a.namespace() == Some("http://www.w3.org/1999/xlink"));
    anyhow::ensure!(!doc.descendants().any(linked), "its manifest has parts kept elsewhere (xlink), which isn't supported");
    let mut periods = mpd.children().filter(|n| is(n, "Period"));
    let period = periods.next().ok_or_else(|| anyhow::anyhow!("its manifest has no Period"))?;
    anyhow::ensure!(periods.next().is_none(), "its manifest has several Periods, which isn't supported");

    // The best FLAC in it: of the highest bitrate, then the highest rate.
    let mut best: Option<((u64, u64), Node, Node)> = None;
    for set in period.children().filter(|n| is(n, "AdaptationSet")) {
        for rep in set.children().filter(|n| is(n, "Representation")) {
            let said = |name: &str| rep.attribute(name).or(set.attribute(name));
            let flac = said("codecs").is_some_and(|c| c.trim().eq_ignore_ascii_case("flac"));
            if !flac || !said("mimeType").is_none_or(|m| m.trim().eq_ignore_ascii_case("audio/mp4")) {
                continue;
            }
            let number = |name: &str| said(name).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
            let quality = (number("bandwidth"), number("audioSamplingRate"));
            if best.is_none_or(|(b, ..)| quality > b) {
                best = Some((quality, set, rep));
            }
        }
    }
    let (_, set, rep) = best.ok_or_else(|| anyhow::anyhow!("its manifest has no FLAC in MP4"))?;
    for node in [rep, set, period, mpd] {
        anyhow::ensure!(child(node, "ContentProtection").is_none(), "its audio is encrypted");
        for other in ["SegmentBase", "SegmentList"] {
            anyhow::ensure!(child(node, other).is_none(), "its manifest lists its audio by {other}, which isn't supported");
        }
    }

    // Each thing is as the nearest level that says it has it.
    let templates: Vec<Node> = [rep, set, period].iter().filter_map(|n| child(*n, "SegmentTemplate")).collect();
    anyhow::ensure!(!templates.is_empty(), "its manifest has no SegmentTemplate");
    let said = |name: &str| templates.iter().find_map(|t| t.attribute(name));
    let number = |name: &str, unsaid: u64| said(name).map_or(Ok(unsaid), |n| whole(n, name));
    let timescale = number("timescale", 1)?;
    anyhow::ensure!((1..=u64::from(u32::MAX)).contains(&timescale), "its manifest's timescale isn't a number that can be used");
    let offset = number("presentationTimeOffset", 0)?;
    let first = number("startNumber", 1)?;
    let time_of = |node: Node, name: &str| node.attribute(name).map(|d| nanos(d).ok_or_else(|| anyhow::anyhow!("its manifest's {name} can't be read"))).transpose();
    let length = match time_of(period, "duration")? {
        Some(length) => Some(length),
        None => {
            let start = time_of(period, "start")?.unwrap_or(0);
            let end = time_of(mpd, "mediaPresentationDuration")?;
            end.map(|end| end.checked_sub(start).ok_or_else(|| anyhow::anyhow!("its manifest's Period starts after it ends"))).transpose()?
        }
    };

    // Each segment's start and length, in the timescale.
    let too_many = || anyhow::anyhow!("its manifest lists more than {SEGMENTS} segments");
    let out_of_range = || anyhow::anyhow!("its manifest's times or numbers are out of range");
    let mut times: Vec<(u64, u64)> = Vec::new();
    if let Some(timeline) = templates.iter().find_map(|t| child(*t, "SegmentTimeline")) {
        let runs: Vec<Node> = timeline.children().filter(|n| is(n, "S")).take(SEGMENTS + 1).collect();
        let mut at = 0u64;
        for (i, run) in runs.iter().enumerate() {
            let of = |node: &Node, name: &str| node.attribute(name).map(|n| whole(n, name)).transpose();
            anyhow::ensure!(run.attribute("n").is_none() && run.attribute("k").is_none(), "its manifest numbers its segments in a way that isn't supported");
            let start = of(run, "t")?.unwrap_or(at);
            let each = of(run, "d")?.filter(|d| *d > 0).ok_or_else(|| anyhow::anyhow!("its manifest has a segment of no length"))?;
            // (Rounded, the ones before needn't add up to the very unit.)
            anyhow::ensure!(i == 0 || start.abs_diff(at) <= timescale / 10, "its manifest has a gap in it");
            let repeats: i64 = run.attribute("r").map_or(Ok(0), |r| r.trim().parse()).map_err(|_| out_of_range())?;
            let (count, end) = if repeats >= 0 {
                (repeats as u64 + 1, u64::MAX)
            } else {
                // Again and again, up to the next that's listed, or the end.
                let end = match runs.get(i + 1) {
                    Some(next) => of(next, "t")?,
                    None => length.and_then(|ns| u64::try_from(u128::from(ns) * u128::from(timescale) / NANOS).ok()?.checked_add(offset)),
                };
                let end = end.filter(|end| *end > start).ok_or_else(|| anyhow::anyhow!("its manifest doesn't say how often a segment repeats"))?;
                ((end - start).div_ceil(each), end)
            };
            anyhow::ensure!(count <= (SEGMENTS - times.len()) as u64, too_many());
            at = start;
            for _ in 0..count {
                let until = at.checked_add(each).ok_or_else(out_of_range)?.min(end);
                times.push((at, until - at));
                at = until;
            }
        }
    } else {
        let each = number("duration", 0)?;
        anyhow::ensure!(each > 0, "its manifest doesn't say how long its segments are");
        let length = length.ok_or_else(|| anyhow::anyhow!("its manifest doesn't say how long it runs"))?;
        // A last bit no longer than a millisecond is the length's rounding, not a segment.
        let length = u128::from(length.saturating_sub(1_000_000).max(1));
        let mut count = (length * u128::from(timescale)).div_ceil(u128::from(each) * NANOS);
        if said("endNumber").is_some() {
            count = count.min(u128::from(number("endNumber", 0)?.checked_sub(first).ok_or_else(out_of_range)?) + 1);
        }
        anyhow::ensure!(count <= SEGMENTS as u128, too_many());
        for i in 0..count as u64 {
            times.push((each.checked_mul(i).and_then(|t| t.checked_add(offset)).ok_or_else(out_of_range)?, each));
        }
    }
    let (&(start, _), &(end, last)) = times.first().zip(times.last()).ok_or_else(|| anyhow::anyhow!("its manifest lists no segments"))?;

    // Where they are: each level's address is taken from the one above it.
    let refused = || anyhow::anyhow!("its manifest points somewhere a source may not");
    let mut base = at.clone();
    for node in [mpd, period, set, rep] {
        if let Some(to) = child(node, "BaseURL").and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty()) {
            anyhow::ensure!(to.len() <= ADDRESS, "its manifest's addresses are too long");
            base = base.join(to).map_err(|_| refused())?;
        }
    }
    let address = |to: &str| -> anyhow::Result<Url> {
        let url = base.join(to).map_err(|_| refused())?;
        anyhow::ensure!(url.as_str().len() <= ADDRESS, "its manifest's addresses are too long");
        anyhow::ensure!(may(&url), refused());
        Ok(url)
    };
    let (id, bandwidth) = (rep.attribute("id").unwrap_or_default(), rep.attribute("bandwidth"));
    let init = template(said("initialization").ok_or_else(|| anyhow::anyhow!("its manifest doesn't say where its init segment is"))?, id, bandwidth)?;
    let media = template(said("media").ok_or_else(|| anyhow::anyhow!("its manifest doesn't say where its segments are"))?, id, bandwidth)?;
    let varies = |parts: &[Part]| parts.iter().any(|p| !matches!(p, Part::Text(_)));
    anyhow::ensure!(!varies(&init), "its manifest has an init segment for every segment");
    anyhow::ensure!(times.len() == 1 || varies(&media), "its manifest gives all its segments one address");
    let secs = |t: u64| t as f64 / timescale as f64;
    let mut segments = Vec::with_capacity(times.len());
    for (i, (t, _)) in times.iter().enumerate() {
        let number = first.checked_add(i as u64).ok_or_else(out_of_range)?;
        segments.push((secs(t.saturating_sub(start)), address(&filled(&media, number, *t))?.into()));
    }
    Ok(Manifest { init: address(&filled(&init, 0, 0))?, segments, listed: secs(end.saturating_sub(start)) + secs(last), last: secs(last), said: length.map(|ns| ns as f64 / NANOS as f64) })
}

/// The boxes in `within` of `b`: what kind, and where what's in it is. Ends at one that
/// doesn't fit.
fn boxes(b: &[u8], within: Range<usize>) -> impl Iterator<Item = ([u8; 4], Range<usize>)> {
    let b = &b[..within.end.min(b.len())];
    let mut at = within.start;
    std::iter::from_fn(move || {
        let kind = b.get(at + 4..at + 8)?.try_into().ok()?;
        let (head, size) = match be32(b, at)? {
            // To the end; or larger than 32 bits can say.
            0 => (8, b.len() - at),
            1 => (16, usize::try_from(be64(b, at + 8)?).ok()?),
            size => (8, size as usize),
        };
        let end = at.checked_add(size).filter(|end| size >= head && *end <= b.len())?;
        let body = at + head..end;
        at = end;
        Some((kind, body))
    })
}

/// Where what's in the first box along `path` is.
fn inside(b: &[u8], within: Range<usize>, path: &[&[u8; 4]]) -> Option<Range<usize>> {
    path.iter().try_fold(within, |within, kind| boxes(b, within).find(|(k, _)| k == *kind).map(|(_, body)| body))
}

/// What the init segment says of the audio: the FLAC's own account of itself, which is what
/// is gone by, and what the fragments leave unsaid.
#[derive(Debug)]
pub struct Track {
    pub rate: u32,
    pub channels: u16,
    pub bits: u32,
    /// Samples in all, a channel (0: not said).
    total: u64,
    /// The most samples a frame may have, which is what the decoder has room for.
    most: u32,
    /// The FLAC's STREAMINFO, as the decoder takes it.
    streaminfo: [u8; 34],
    id: u32,
    timescale: u32,
    /// A frame's size in bytes where a fragment doesn't say.
    size: u32,
    /// When the first segment says it starts, once one was read: the others are placed from
    /// there.
    base: OnceLock<Option<u64>>,
}

impl Track {
    pub fn new(init: &[u8]) -> anyhow::Result<Self> {
        let unread = || anyhow::anyhow!("its init segment can't be read");
        let moov = inside(init, 0..init.len(), &[b"moov"]).ok_or_else(unread)?;
        let (mut found, mut encrypted) = (None, false);
        for (_, trak) in boxes(init, moov.clone()).filter(|(kind, _)| kind == b"trak") {
            let Some(stsd) = inside(init, trak.clone(), &[b"mdia", b"minf", b"stbl", b"stsd"]) else { continue };
            // (Its version, its flags and how many there are come first.)
            let Some((kind, entry)) = boxes(init, stsd.start + 8..stsd.end).next() else { continue };
            encrypted |= &kind == b"enca";
            if &kind == b"fLaC" {
                found = Some((trak, entry));
                break;
            }
        }
        anyhow::ensure!(found.is_some() || !encrypted, "its audio is encrypted");
        let (trak, entry) = found.ok_or_else(|| anyhow::anyhow!("its init segment has no FLAC in it"))?;
        // 28 bytes of what the FLAC says better, then boxes; in the one for FLAC a version,
        // then the header of a block of it and the block.
        let own = inside(init, entry.start + 28..entry.end, &[b"dfLa"]).and_then(|at| init.get(at.start + 4..at.end)).ok_or_else(unread)?;
        anyhow::ensure!(own.first().is_some_and(|kind| kind & 0x7f == 0) && own.get(1..4) == Some(&[0, 0, 34]), unread());
        let streaminfo: [u8; 34] = own.get(4..38).and_then(|b| b.try_into().ok()).ok_or_else(unread)?;
        let packed = be64(&streaminfo, 10).ok_or_else(unread)?;
        let (rate, channels, bits) = ((packed >> 44) as u32, ((packed >> 41) & 7) as u16 + 1, ((packed >> 36) & 31) as u32 + 1);
        anyhow::ensure!(rate >= 8000 && (8..=24).contains(&bits), "{bits}-bit FLAC at {rate} Hz isn't supported");

        // (Both start with two times, of 64 bits each in a version 1 of them.)
        let after_times = |at: Range<usize>| be32(&init[at.clone()], if init.get(at.start) == Some(&1) { 20 } else { 12 });
        let id = inside(init, trak.clone(), &[b"tkhd"]).and_then(after_times).ok_or_else(unread)?;
        let timescale = inside(init, trak, &[b"mdia", b"mdhd"]).and_then(after_times).filter(|t| *t > 0).ok_or_else(unread)?;
        let size = inside(init, moov, &[b"mvex"]).and_then(|at| boxes(init, at).filter(|(kind, _)| kind == b"trex").map(|(_, at)| &init[at]).find(|b| be32(b, 4) == Some(id)).and_then(|b| be32(b, 16)));
        Ok(Self {
            rate,
            channels,
            bits,
            total: packed & 0xf_ffff_ffff,
            most: u32::from(streaminfo[2]) << 8 | u32::from(streaminfo[3]),
            streaminfo,
            id,
            timescale,
            size: size.unwrap_or(0),
            base: OnceLock::new(),
        })
    }

    fn decoder(&self) -> anyhow::Result<FlacDecoder> {
        let mut params = CodecParameters::new();
        params.for_codec(CODEC_TYPE_FLAC).with_extra_data(self.streaminfo.into());
        Ok(FlacDecoder::try_new(&params, &DecoderOptions::default())?)
    }

    /// How many samples (a channel) the FLAC frame `data` starts with holds, if it starts
    /// with one of this track's: the decoder has room for those alone.
    fn frame(&self, data: &[u8]) -> Option<u32> {
        let h = data.get(..4)?;
        if h[0] != 0xff || h[1] & 0xfe != 0xf8 || h[3] & 1 != 0 {
            return None;
        }
        // Its number, or its first sample's, takes as many bytes as the first of them says.
        let mut at = 4 + match data.get(4)?.leading_ones() {
            0 => 1,
            n @ 2..=7 => n as usize,
            _ => return None,
        };
        let mut next = || {
            at += 1;
            data.get(at - 1).map(|&b| u32::from(b))
        };
        let block = match h[2] >> 4 {
            1 => 192,
            n @ 2..=5 => 576 << (n - 2),
            6 => next()? + 1,
            7 => ((next()? << 8) | next()?) + 1,
            n @ 8..=15 => 256 << (n - 8),
            _ => return None,
        };
        let rate = match h[2] & 15 {
            0 => self.rate,
            n @ 1..=11 => [88_200, 176_400, 192_000, 8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000][n as usize - 1],
            12 => next()? * 1000,
            13 => (next()? << 8) | next()?,
            14 => ((next()? << 8) | next()?) * 10,
            _ => return None,
        };
        let channels = match h[3] >> 4 {
            n @ 0..=7 => u16::from(n) + 1,
            8..=10 => 2,
            _ => return None,
        };
        let bits = match (h[3] >> 1) & 7 {
            0 => self.bits,
            1 => 8,
            2 => 12,
            4 => 16,
            5 => 20,
            6 => 24,
            _ => return None,
        };
        // How many samples its first channel starts from, which the decoder takes to be there.
        // (Where the others start is only known by decoding.) The header's checksum is between.
        let kind = (data.get(at + 1)? >> 1) & 63;
        let order = match kind {
            8..=12 => u32::from(kind) - 8,
            32.. => u32::from(kind) - 31,
            _ => 0,
        };
        (order <= block && block <= self.most && (rate, channels, bits) == (self.rate, self.channels, self.bits)).then_some(block)
    }

    /// Where a segment's FLAC frames are, each one seen to be one of this track's.
    pub fn fragment(&self, data: &[u8]) -> anyhow::Result<Fragment> {
        let unread = || anyhow::anyhow!("a segment can't be read");
        let mut out = Fragment { start: None, frames: Vec::new(), samples: 0 };
        let mut top = boxes(data, 0..data.len()).peekable();
        let mut end = 0;
        while let Some((kind, moof)) = top.next() {
            let here = std::mem::replace(&mut end, moof.end);
            if &kind != b"moof" {
                continue;
            }
            let after = top.peek().filter(|(kind, _)| kind == b"mdat").map(|(_, body)| body.start);
            for (_, traf) in boxes(data, moof).filter(|(kind, _)| kind == b"traf") {
                let tfhd = inside(data, traf.clone(), &[b"tfhd"]).map(|at| &data[at]).ok_or_else(unread)?;
                if be32(tfhd, 4) != Some(self.id) {
                    continue;
                }
                let flags = be32(tfhd, 0).ok_or_else(unread)?;
                // What may come before a frame's size there: an offset, which entry of the
                // init segment it goes by, and how long a frame lasts (which the frame says).
                let before = [(0x1, 8), (0x2, 4), (0x8, 4)].iter().filter(|(flag, _)| flags & flag != 0).map(|(_, size)| size).sum::<usize>();
                let size = if flags & 0x10 != 0 { be32(tfhd, 8 + before).ok_or_else(unread)? } else { self.size };
                if out.start.is_none() && let Some(tfdt) = inside(data, traf.clone(), &[b"tfdt"]).map(|at| &data[at]) {
                    out.start = if tfdt.first() == Some(&1) { be64(tfdt, 4) } else { be32(tfdt, 4).map(u64::from) };
                }
                let mut next = after;
                for (_, run) in boxes(data, traf).filter(|(kind, _)| kind == b"trun") {
                    let run = &data[run];
                    let (said, count) = be32(run, 0).zip(be32(run, 4)).ok_or_else(unread)?;
                    anyhow::ensure!(count as usize <= FRAMES - out.frames.len(), "a segment has too many frames");
                    let mut row = 8;
                    if said & 0x1 != 0 {
                        let offset = be32(run, row).ok_or_else(unread)? as i32;
                        row += 4;
                        // From the fragment's start. (Where it's from the start of the one
                        // file all of it was cut from, the audio is what follows.)
                        if flags & 0x1 == 0 {
                            next = here.checked_add_signed(offset as isize);
                        }
                    }
                    row += if said & 0x4 != 0 { 4 } else { 0 };
                    let wide = 4 * (said & 0xf00).count_ones() as usize;
                    let size_at = (said & 0x200 != 0).then_some(if said & 0x100 != 0 { 4 } else { 0 });
                    for _ in 0..count {
                        let size = size_at.map_or(Some(size), |at| be32(run, row + at)).ok_or_else(unread)?;
                        row += wide;
                        let from = next.ok_or_else(unread)?;
                        let end = from.checked_add(size as usize).ok_or_else(unread)?;
                        let samples = data.get(from..end).and_then(|frame| self.frame(frame)).ok_or_else(|| anyhow::anyhow!("a segment isn't the FLAC its init segment says"))?;
                        out.frames.push((from..end, samples));
                        out.samples += u64::from(samples);
                        next = Some(end);
                    }
                }
            }
        }
        anyhow::ensure!(!out.frames.is_empty(), "a segment has no audio in it");
        Ok(out)
    }

    /// Says when the first segment starts, once it's here.
    pub fn begins(&self, first: &Fragment) {
        let _ = self.base.set(first.start);
    }
}

/// What's in a segment.
#[derive(Debug)]
pub struct Fragment {
    /// When it says it starts, in the track's timescale.
    start: Option<u64>,
    /// Each FLAC frame: where it is, and how many samples (a channel) it holds.
    frames: Vec<(Range<usize>, u32)>,
    /// Those in all.
    pub samples: u64,
}

/// Whether a FLAC frame is whole, by the checksum it ends in.
fn whole_frame(frame: &[u8]) -> bool {
    let mut sum = Crc16Ansi::new(0);
    sum.process_buf_bytes(frame);
    sum.crc() == 0
}

pub struct FlacSource {
    reader: StreamReader,
    track: Arc<Track>,
    /// Each segment's start (s), from the manifest.
    starts: Arc<[f64]>,
    length: Duration,
    /// The segment being read, if one is, what's in it, and which frame is next.
    seg: Option<usize>,
    data: Bytes,
    frames: Vec<(Range<usize>, u32)>,
    next: usize,
    decoder: FlacDecoder,
    samples: Option<SampleBuffer<f32>>,
    /// Decoded samples (interleaved) not handed out yet, from `pos`.
    buf: Vec<f32>,
    pos: usize,
    /// Samples (interleaved) still to drop, up to a seek's target.
    skip: usize,
    /// Frames passed over since the last that decoded.
    damaged: u32,
    /// The stream was given up on (`DAMAGED`): what's left of it isn't played.
    over: bool,
}

impl FlacSource {
    /// Reads the first segment, so it opens once that's here. Not to seek (`seekable`) if it
    /// was read before: a long song may have let it go again, and it says nothing new.
    pub fn new(reader: StreamReader, track: Arc<Track>, starts: Arc<[f64]>, length: Duration, seekable: bool) -> anyhow::Result<Self> {
        let decoder = track.decoder()?;
        let mut this = Self { reader, track, starts, length, seg: None, data: Bytes::new(), frames: Vec::new(), next: 0, decoder, samples: None, buf: Vec::new(), pos: 0, skip: 0, damaged: 0, over: false };
        if !seekable || this.track.base.get().is_none() {
            this.load(0)?;
        }
        Ok(this)
    }

    /// Makes segment `k` the one being read, from its first frame; returns its first sample
    /// (a channel) and how many it holds, or an error when it won't arrive.
    fn load(&mut self, k: usize) -> anyhow::Result<(u64, u64)> {
        let data = self.reader.block_at(k)?;
        let fragment = self.track.fragment(&data)?;
        if k == 0 {
            self.track.begins(&fragment);
        }
        let start = self.first_sample(k, fragment.start);
        (self.seg, self.data, self.frames, self.next) = (Some(k), data, fragment.frames, 0);
        Ok((start, fragment.samples))
    }

    /// The sample segment `k` starts at: as it says (`said`), which is to the sample, unless
    /// that's nowhere near where the manifest has it (each was cut as a file of its own).
    fn first_sample(&self, k: usize, said: Option<u64>) -> u64 {
        let rate = self.track.rate as f64;
        let listed = self.starts[k] * rate;
        let next = self.starts.get(k + 1).copied().unwrap_or(self.length.as_secs_f64());
        let near = ((next - self.starts[k]) / 2.0).max(0.1) * rate;
        let since = said.zip(self.track.base.get().copied().flatten()).and_then(|(t, base)| t.checked_sub(base));
        let scale = u128::from(self.track.timescale);
        let said = since.and_then(|t| u64::try_from((u128::from(t) * u128::from(self.track.rate) + scale / 2) / scale).ok());
        said.filter(|s| (*s as f64 - listed).abs() <= near).unwrap_or(listed.round() as u64)
    }

    /// The next frame, moving on to the next segment at the end of this one.
    fn next_frame(&mut self) -> Option<Bytes> {
        loop {
            if let Some((at, _)) = self.frames.get(self.next) {
                self.next += 1;
                return Some(self.data.slice(at.clone()));
            }
            let k = self.seg.map_or(0, |k| k + 1);
            if k >= self.starts.len() {
                return None;
            }
            self.load(k).ok()?;
        }
    }

    /// Stops for good, as a download that fails does: the song goes on from elsewhere.
    fn give_up(&mut self, why: &str) -> bool {
        self.over = true;
        self.reader.give_up(why);
        false
    }

    /// Decode the next frame into `buf`; false at the end (or when the download failed).
    fn refill(&mut self) -> bool {
        self.buf.clear();
        self.pos = 0;
        loop {
            if self.over {
                return false;
            }
            let Some(frame) = self.next_frame() else { return false };
            // A damaged frame: skip it rather than end the song, but not one after another.
            if !whole_frame(&frame) {
                self.damaged += 1;
                if self.damaged >= DAMAGED {
                    return self.give_up("its frames are damaged, one after another");
                }
                continue;
            }
            let packet = Packet::new_from_slice(0, 0, 0, &frame);
            self.buf.clear();
            let Self { decoder, samples, buf, .. } = self;
            // The decoder counts on a frame being sound in ways that aren't all checked
            // above, and panics on one that isn't: one made up, whole by its checksum, must not
            // take the audio thread with it. There's one such in a stream at most (a panic is
            // logged, which takes its time): it's the end of it.
            let decoded = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let decoded = decoder.decode(&packet)?;
                let (spec, cap) = (*decoded.spec(), decoded.capacity() as u64);
                let sb = samples.get_or_insert_with(|| SampleBuffer::new(cap, spec));
                sb.copy_interleaved_ref(decoded);
                buf.extend_from_slice(sb.samples());
                symphonia::core::errors::Result::Ok(())
            }));
            match decoded {
                Ok(Ok(())) => {
                    self.damaged = 0;
                    let drop = self.skip.min(self.buf.len());
                    self.skip -= drop;
                    self.pos = drop;
                    if self.pos < self.buf.len() {
                        return true;
                    }
                }
                Ok(Err(_)) => {
                    self.damaged += 1;
                    if self.damaged >= DAMAGED {
                        return self.give_up("its frames can't be decoded, one after another");
                    }
                }
                Err(_) => return self.give_up("a frame in it can't be decoded"),
            }
        }
    }
}

impl Iterator for FlacSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.pos >= self.buf.len() && !self.refill() {
            return None;
        }
        self.pos += 1;
        Some(self.buf[self.pos - 1])
    }
}

impl rodio::Source for FlacSource {
    /// A span per decoded frame, as `OpusSource` does (see there for why it ends).
    fn current_span_len(&self) -> Option<usize> {
        Some((self.buf.len() - self.pos).max(self.track.channels as usize))
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(self.track.channels).unwrap_or(NonZero::<u16>::MIN)
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(self.track.rate).unwrap_or(NonZero::<u32>::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(self.length)
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let failed = |e: anyhow::Error| rodio::source::SeekError::Other(Arc::new(std::io::Error::other(e.to_string())));
        let target = u64::try_from((pos.as_nanos() * u128::from(self.track.rate) + NANOS / 2) / NANOS).unwrap_or(u64::MAX);
        let mut k = self.starts.partition_point(|&s| s <= pos.as_secs_f64()).saturating_sub(1);
        self.buf.clear();
        self.pos = 0;
        let (mut start, mut samples) = self.load(k).map_err(failed)?;
        // Segments needn't start just where the manifest says: the one before or after may
        // be the one that has it.
        while start > target && k > 0 {
            k -= 1;
            (start, samples) = self.load(k).map_err(failed)?;
        }
        while target.saturating_sub(start) >= samples && k + 1 < self.starts.len() {
            k += 1;
            (start, samples) = self.load(k).map_err(failed)?;
        }
        // Every frame decodes on its own: the ones before the spot are passed over, and the
        // one it's in is decoded and cut. (Past the end, there's none left.)
        let mut left = target.saturating_sub(start);
        while let Some(&(_, samples)) = self.frames.get(self.next).filter(|(_, samples)| u64::from(*samples) <= left) {
            left -= u64::from(samples);
            self.next += 1;
        }
        self.skip = if self.next < self.frames.len() { left as usize * self.track.channels as usize } else { 0 };
        Ok(())
    }
}

/// DASH streams of FLAC made up for tests, and a server for them.
#[cfg(test)]
pub(crate) mod made {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    /// A song of noise, its frames stored as they are (FLAC's "verbatim"): what's decoded has
    /// to be it, to the bit.
    #[derive(Clone, Copy, Debug)]
    pub struct Made {
        pub rate: u32,
        pub channels: u16,
        pub bits: u32,
        /// Samples (a channel) in a frame, in all, and in a segment.
        pub block: usize,
        pub frames: usize,
        pub per: usize,
        /// Whether its STREAMINFO says how many samples there are.
        pub total: bool,
        /// Whether each segment says when it starts.
        pub timed: bool,
        pub seed: u32,
    }

    fn boxed(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
        let body = parts.concat();
        [&(body.len() as u32 + 8).to_be_bytes()[..], kind, &body].concat()
    }

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    pub fn crc(data: &[u8], bits: u32, poly: u32) -> u32 {
        data.iter().fold(0, |crc, &b| (0..8).fold(crc ^ (u32::from(b) << (bits - 8)), |c, _| ((c << 1) ^ if (c >> (bits - 1)) & 1 == 1 { poly } else { 0 }) & ((1 << bits) - 1)))
    }

    impl Made {
        fn sample(&self, n: usize, channel: u16) -> i32 {
            let x = (n as u32).wrapping_mul(u32::from(self.channels)).wrapping_add(u32::from(channel)).wrapping_add(self.seed).wrapping_mul(0x9e37_79b1);
            ((x ^ (x >> 15)).wrapping_mul(0x85eb_ca77) as i32) >> (32 - self.bits)
        }

        /// What it decodes to from sample `from` (a channel) on, interleaved.
        pub fn samples(&self, from: usize) -> Vec<f32> {
            (from..self.frames).flat_map(|n| (0..self.channels).map(move |c| self.sample(n, c) as f32 / (1u32 << (self.bits - 1)) as f32)).collect()
        }

        pub fn segments(&self) -> usize {
            self.frames.div_ceil(self.per)
        }

        pub fn starts(&self) -> Vec<f64> {
            (0..self.segments()).map(|k| (k * self.per) as f64 / self.rate as f64).collect()
        }

        fn frame(&self, from: usize, to: usize) -> Vec<u8> {
            let number = (from / self.block) as u32;
            assert!(number < 0x800);
            let mut out = vec![0xff, 0xf8, 0x70, (self.channels as u8 - 1) << 4];
            if number < 0x80 {
                out.push(number as u8);
            } else {
                out.extend([0xc0 | (number >> 6) as u8, 0x80 | (number & 0x3f) as u8]);
            }
            out.extend(((to - from - 1) as u16).to_be_bytes());
            out.push(crc(&out, 8, 0x07) as u8);
            for c in 0..self.channels {
                out.push(0x02);
                for n in from..to {
                    out.extend(&(self.sample(n, c) << (32 - self.bits)).to_be_bytes()[..self.bits as usize / 8]);
                }
            }
            let crc = crc(&out, 16, 0x8005) as u16;
            out.extend(crc.to_be_bytes());
            out
        }

        pub fn init(&self) -> Vec<u8> {
            let total = if self.total { self.frames as u64 } else { 0 };
            let packed = (u64::from(self.rate) << 44) | (u64::from(self.channels - 1) << 41) | (u64::from(self.bits - 1) << 36) | total;
            let block = (self.block as u16).to_be_bytes();
            let dfla = boxed(b"dfLa", &[&[0; 4], &[0x80, 0, 0, 34], &block, &block, &[0; 6], &packed.to_be_bytes(), &[0; 16]]);
            let stsd = boxed(b"stsd", &[&words(&[0, 1]), &boxed(b"fLaC", &[&[0; 28], &dfla])]);
            let mdhd = boxed(b"mdhd", &[&words(&[0, 0, 0, self.rate, 0, 0])]);
            let mdia = boxed(b"mdia", &[&mdhd, &boxed(b"minf", &[&boxed(b"stbl", &[&stsd])])]);
            let trak = boxed(b"trak", &[&boxed(b"tkhd", &[&words(&[0, 0, 0, 1, 0])]), &mdia]);
            let trex = boxed(b"trex", &[&words(&[0, 1, 1, 0, 0, 0])]);
            [boxed(b"ftyp", &[b"iso5", &[0; 4]]), boxed(b"moov", &[&trak, &boxed(b"mvex", &[&trex])])].concat()
        }

        /// Segment `k`, counted from 0.
        pub fn segment(&self, k: usize) -> Vec<u8> {
            let (from, to) = (k * self.per, ((k + 1) * self.per).min(self.frames));
            let frames: Vec<Vec<u8>> = (from..to).step_by(self.block).map(|at| self.frame(at, (at + self.block).min(to))).collect();
            let tfdt = if self.timed { boxed(b"tfdt", &[&[1, 0, 0, 0], &(from as u64).to_be_bytes()]) } else { Vec::new() };
            let moof = |offset: u32| {
                let mut run = vec![0x201, frames.len() as u32, offset];
                run.extend(frames.iter().map(|f| f.len() as u32));
                boxed(b"moof", &[&boxed(b"mfhd", &[&words(&[0, k as u32 + 1])]), &boxed(b"traf", &[&boxed(b"tfhd", &[&words(&[0x2_0000, 1])]), &tfdt, &boxed(b"trun", &[&words(&run)])])])
            };
            let offset = moof(0).len() as u32 + 8;
            [boxed(b"styp", &[b"msdh", &[0; 4]]), moof(offset), boxed(b"mdat", &[&frames.concat()])].concat()
        }

        pub fn mpd(&self) -> String {
            let (whole, rest) = (self.frames / self.per, self.frames % self.per);
            let last = if rest > 0 { format!(r#"<S d="{rest}"/>"#) } else { String::new() };
            format!(
                r#"<?xml version="1.0"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT{}S"><Period><AdaptationSet mimeType="audio/mp4"><Representation id="0" codecs="flac" bandwidth="1000"><SegmentTemplate timescale="{}" initialization="init.mp4" media="seg-$Number$.m4s"><SegmentTimeline><S t="0" d="{}" r="{}"/>{last}</SegmentTimeline></SegmentTemplate></Representation></AdaptationSet></Period></MPD>"#,
                self.frames as f64 / self.rate as f64,
                self.rate,
                self.per,
                whole - 1
            )
        }

        /// What's served at `name`, beside the manifest.
        pub fn answer(&self, name: &str) -> Answer {
            let name = name.split('?').next().unwrap();
            match name.strip_prefix("seg-").and_then(|n| n.strip_suffix(".m4s")?.parse::<usize>().ok()) {
                Some(n) if (1..=self.segments()).contains(&n) => Answer::ok(self.segment(n - 1)),
                _ if name == "song.mpd" => Answer::ok(self.mpd().into_bytes()),
                _ if name == "init.mp4" => Answer::ok(self.init()),
                _ => Answer::status(404),
            }
        }
    }

    #[derive(Clone)]
    pub struct Answer {
        pub status: u16,
        pub to: Option<String>,
        pub body: Vec<u8>,
        /// The body again and again for as long as it's read, with no size said.
        pub endless: bool,
    }

    impl Answer {
        pub fn ok(body: Vec<u8>) -> Self {
            Self { status: 200, to: None, body, endless: false }
        }
        pub fn json(body: String) -> Self {
            Self::ok(body.into_bytes())
        }
        pub fn status(status: u16) -> Self {
            Self { status, ..Self::ok(Vec::new()) }
        }
        pub fn redirect(to: &str) -> Self {
            Self { status: 302, to: Some(to.into()), ..Self::ok(Vec::new()) }
        }
    }

    /// Answers on this computer, and keeps each request's head.
    pub struct Server {
        pub addr: SocketAddr,
        seen: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        pub fn start(answer: impl Fn(&str, SocketAddr) -> Answer + Send + Sync + 'static) -> Self {
            let on = TcpListener::bind("127.0.0.1:0").unwrap();
            let (addr, seen, answer) = (on.local_addr().unwrap(), Arc::new(Mutex::new(Vec::new())), Arc::new(answer));
            let kept = seen.clone();
            std::thread::spawn(move || {
                for conn in on.incoming().flatten() {
                    let (seen, answer) = (kept.clone(), answer.clone());
                    std::thread::spawn(move || Self::serve(conn, addr, &seen, &*answer));
                }
            });
            Self { addr, seen }
        }

        fn serve(mut conn: TcpStream, addr: SocketAddr, seen: &Mutex<Vec<String>>, answer: &dyn Fn(&str, SocketAddr) -> Answer) {
            let (mut head, mut byte) = (Vec::new(), [0]);
            while !head.ends_with(b"\r\n\r\n") {
                if !matches!(conn.read(&mut byte), Ok(1)) {
                    return;
                }
                head.push(byte[0]);
            }
            let head = String::from_utf8(head).unwrap();
            let target = head.split(' ').nth(1).unwrap().to_owned();
            seen.lock().unwrap().push(head);
            let a = answer(&target, addr);
            let mut out = format!("HTTP/1.1 {} Some\r\nConnection: close\r\n", a.status);
            if let Some(to) = &a.to {
                out += &format!("Location: {to}\r\n");
            }
            if !a.endless {
                out += &format!("Content-Length: {}\r\n", a.body.len());
            }
            let mut sent = conn.write_all((out + "\r\n").as_bytes()).and_then(|_| conn.write_all(&a.body));
            while a.endless && sent.is_ok() {
                sent = conn.write_all(&a.body);
            }
        }

        pub fn seen(&self) -> Vec<String> {
            self.seen.lock().unwrap().clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::made::{Answer, Made, Server};
    use super::*;
    use crate::stream::{self, Shared};
    use rodio::Source;

    const AT: &str = "https://music.example.com/a/song.mpd?key=t0ken";

    /// `parse`, for a source on the internet.
    fn read(xml: &str) -> anyhow::Result<Manifest> {
        parse(xml, &AT.parse().unwrap(), &|url| crate::sources::may_fetch(url, false))
    }

    /// A manifest with `template` (a `SegmentTemplate`) in its only representation.
    fn mpd(template: &str) -> String {
        format!(r#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT10S"><Period><AdaptationSet mimeType="audio/mp4"><Representation id="r1" codecs="flac" bandwidth="900">{template}</Representation></AdaptationSet></Period></MPD>"#)
    }

    /// One with a timeline of `runs`, in thousandths.
    fn timeline(runs: &str) -> String {
        mpd(&format!(r#"<SegmentTemplate timescale="1000" initialization="i" media="$Time$"><SegmentTimeline>{runs}</SegmentTimeline></SegmentTemplate>"#))
    }

    /// Each segment's start, and the last part of its address.
    fn listed(m: &Manifest) -> Vec<(f64, &str)> {
        m.segments.iter().map(|(t, url)| (*t, url.rsplit('/').next().unwrap())).collect()
    }

    /// What refuses `xml`, which never says an address.
    fn error(xml: &str) -> String {
        let e = match read(xml) {
            Ok(_) => panic!("taken: {}", xml.chars().take(600).collect::<String>()),
            Err(e) => format!("{e:#}"),
        };
        assert!(!e.contains("example") && !e.contains("t0ken") && !e.contains("://"), "{e}");
        e
    }

    #[test]
    fn a_dash_timeline_is_read() {
        let m = read(&timeline(r#"<S t="500" d="4000" r="1"/><S d="2000"/>"#)).unwrap();
        assert_eq!(listed(&m), [(0.0, "500"), (4.0, "4500"), (8.0, "8500")]);
        assert_eq!((m.init.as_str(), m.listed, m.said), ("https://music.example.com/a/i", 10.0, Some(10.0)));
        // Repeated up to the next one listed, and up to the end: the last is cut off there.
        assert_eq!(listed(&read(&timeline(r#"<S t="0" d="2000" r="-1"/><S t="4000" d="6000"/>"#)).unwrap()), [(0.0, "0"), (2.0, "2000"), (4.0, "4000")]);
        let m = read(&timeline(r#"<S t="0" d="4000" r="-1"/>"#)).unwrap();
        assert_eq!((listed(&m), m.listed), (vec![(0.0, "0"), (4.0, "4000"), (8.0, "8000")], 10.0));
        // Counted from where the stream itself starts.
        let late = timeline(r#"<S t="7000" d="4000" r="-1"/>"#).replace("timescale", r#"presentationTimeOffset="7000" timescale"#);
        assert_eq!(listed(&read(&late).unwrap()), [(0.0, "7000"), (4.0, "11000"), (8.0, "15000")]);
    }

    #[test]
    fn dash_segments_of_one_length_are_read() {
        let of = |more: &str| mpd(&format!(r#"<SegmentTemplate timescale="1000" duration="4000" initialization="i" media="$Number%03d$" {more}/>"#));
        let m = read(&of("")).unwrap();
        assert_eq!((listed(&m), m.listed), (vec![(0.0, "001"), (4.0, "002"), (8.0, "003")], 12.0));
        assert_eq!(listed(&read(&of(r#"startNumber="0""#)).unwrap()), [(0.0, "000"), (4.0, "001"), (8.0, "002")]);
        assert_eq!(listed(&read(&of(r#"startNumber="5" endNumber="6""#)).unwrap()), [(0.0, "005"), (4.0, "006")]);
        // A length rounded up by a hair isn't another segment, and a Period's own counts first.
        assert_eq!(read(&of("").replace("PT10S", "PT8.0004S")).unwrap().segments.len(), 2);
        assert_eq!(read(&of("").replace("<Period>", r#"<Period duration="PT0H0M3S">"#)).unwrap().segments.len(), 1);
        assert_eq!(read(&of("").replace("<Period>", r#"<Period start="PT3S">"#)).unwrap().segments.len(), 2);
        assert!(error(&of("").replace("PT10S", "P1Y")).contains("mediaPresentationDuration"));
        assert!(error(&of("").replace(r#"mediaPresentationDuration="PT10S""#, "")).contains("how long it runs"));
    }

    #[test]
    fn a_dash_template_takes_what_it_lacks_from_the_levels_above() {
        let xml = r#"<?xml version="1.0"?>
            <m:MPD xmlns:m="urn:mpeg:dash:schema:mpd:2011" mediaPresentationDuration="PT4S"><m:BaseURL>/root/</m:BaseURL>
            <m:Period><m:BaseURL>period/</m:BaseURL><m:SegmentTemplate timescale="10" startNumber="3" initialization="none" media="none"/>
            <m:AdaptationSet mimeType="audio/mp4" codecs="fLaC"><m:BaseURL>set/</m:BaseURL>
            <m:SegmentTemplate initialization="$RepresentationID$/$Bandwidth%06d$.init" media="$$-$RepresentationID$-$Number%02d$-$Time%05d$?a=1&amp;b=2"><m:SegmentTimeline><m:S d="20" r="1"/></m:SegmentTimeline></m:SegmentTemplate>
            <m:Representation id="low" bandwidth="100"/>
            <m:Representation id="high" bandwidth="900"><m:BaseURL>rep/</m:BaseURL></m:Representation>
            <m:Representation id="other" bandwidth="9999" codecs="mp4a.40.2"/>
            </m:AdaptationSet></m:Period></m:MPD>"#;
        let m = read(xml).unwrap();
        let root = "https://music.example.com/root/period/set/rep";
        assert_eq!(m.init.as_str(), format!("{root}/high/000900.init"));
        assert_eq!(m.segments, [(0.0, format!("{root}/$-high-03-00000?a=1&b=2")), (2.0, format!("{root}/$-high-04-00020?a=1&b=2"))]);
        // A whole address in one of them stands for all above it.
        assert_eq!(read(&xml.replace("set/<", "https://cdn.example.net/x/<")).unwrap().init.as_str(), "https://cdn.example.net/x/rep/high/000900.init");
    }

    #[test]
    fn dash_manifests_that_arent_supported_are_refused_by_name() {
        let ok = timeline(r#"<S t="0" d="5000" r="1"/>"#);
        assert!(read(&ok).is_ok());
        let with = |from: &str, to: &str| {
            assert!(ok.contains(from), "{from}");
            ok.replace(from, to)
        };
        for (xml, says) in [
            ("<html>Not found</html>".to_owned(), "isn't a DASH one"),
            ("not xml at https://example.com/t0ken".to_owned(), "can't be read"),
            (format!(r#"<!DOCTYPE MPD [<!ENTITY a "aaaa">]>{ok}"#), "can't be read"),
            (with(r#"type="static""#, r#"type="dynamic""#), "live"),
            (with("</Period>", "</Period><Period/>"), "several Periods"),
            (with("<Period>", r#"<Period xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="https://example.com/t0ken">"#), "xlink"),
            (with(r#"codecs="flac""#, r#"codecs="mp4a.40.2""#), "no FLAC"),
            (with("audio/mp4", "audio/webm"), "no FLAC"),
            (with("<SegmentTemplate", "<ContentProtection/><SegmentTemplate"), "encrypted"),
            (with("<Representation", r#"<ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011"/><Representation"#), "encrypted"),
            (with("<SegmentTemplate", "<SegmentBase/><SegmentTemplate"), "SegmentBase"),
            (mpd("<SegmentList/>"), "SegmentList"),
            (mpd(""), "no SegmentTemplate"),
            (with(r#"media="$Time$""#, ""), "where its segments are"),
            (with(r#"initialization="i""#, ""), "where its init segment is"),
            (with("$Time$", "$SubNumber$"), "isn't supported"),
            (with("$Time$", "$Time"), "isn't closed"),
            (with("$Time$", "one"), "one address"),
            (timeline(r#"<S t="0" d="4000"/><S t="9000" d="1000"/>"#), "gap"),
            (timeline(""), "no segments"),
        ] {
            let e = error(&xml);
            assert!(e.contains(says), "{says}: {e}");
        }
    }

    #[test]
    fn hostile_numbers_in_a_dash_manifest_are_refused() {
        for (xml, says) in [
            (timeline(r#"<S t="0" d="1" r="4096"/>"#), "more than 4096"),
            (timeline(r#"<S t="0" d="1" r="9223372036854775807"/>"#), "more than 4096"),
            (timeline(r#"<S t="0" d="1" r="-1"/>"#), "more than 4096"),
            (timeline(&r#"<S d="1"/>"#.repeat(4097)), "more than 4096"),
            (timeline(r#"<S t="18446744073709551615" d="1"/>"#), "out of range"),
            (timeline(r#"<S t="0" d="18446744073709551615" r="1"/>"#), "out of range"),
            (timeline(r#"<S t="0" d="1" r="99999999999999999999"/>"#), "out of range"),
            (timeline(r#"<S t="0" d="0"/>"#), "no length"),
            (timeline(r#"<S t="0" d="-5"/>"#), "isn't a number"),
            (timeline(r#"<S t="20000" d="1" r="-1"/>"#), "how often"),
            (timeline(r#"<S t="0" d="1"/>"#).replace("1000", "0"), "timescale"),
            (timeline(r#"<S t="0" d="1"/>"#).replace("1000", "4294967296"), "timescale"),
            (mpd(r#"<SegmentTemplate duration="0" initialization="i" media="$Number$"/>"#), "how long its segments"),
            (mpd(r#"<SegmentTemplate duration="1" timescale="4294967295" initialization="i" media="$Number$"/>"#), "more than 4096"),
            (mpd(r#"<SegmentTemplate duration="1" startNumber="18446744073709551615" initialization="i" media="$Number$"/>"#), "out of range"),
            (mpd(r#"<SegmentTemplate duration="1" startNumber="2" endNumber="1" initialization="i" media="$Number$"/>"#), "out of range"),
            (mpd(r#"<SegmentTemplate duration="1" initialization="i" media="$Number%099999999d$"/>"#), "isn't supported"),
            (mpd(r#"<SegmentTemplate duration="1" initialization="i" media="$Number%s$"/>"#), "isn't supported"),
            (mpd(&format!(r#"<SegmentTemplate duration="1" initialization="i" media="{}"/>"#, "$RepresentationID$".repeat(200))).replace("r1", &"x".repeat(4000)), "too long"),
            (timeline(r#"<S t="0" d="1"/>"#).replace("PT10S", "PT99999999999999999999S"), "can't be read"),
            (timeline(&"<x/>".repeat(60_000)), "can't be read"),
        ] {
            let e = error(&xml);
            assert!(e.contains(says), "{says}: {e}");
        }
    }

    /// What would take the XML reader's stack, or its time, is refused before it sees it.
    #[test]
    fn a_manifest_made_to_choke_on_is_refused_at_once() {
        let nested = |open: &dyn Fn(usize) -> String, n: usize| (0..n).map(open).chain((0..n).map(|_| "</a>".to_owned())).collect::<String>();
        let many = format!("<MPD {}/>", (0..190_000).map(|n| format!("a{n}='' ")).collect::<String>());
        let deep = nested(&|_| "<a>".to_owned(), 60_000);
        let named = nested(&|n| format!("<a xmlns:n{n}='u{n}'>"), 2000);
        let flat = format!("<MPD>{}</MPD>", (0..2000).map(|n| format!("<a xmlns:n{n}='u{n}'/>")).collect::<String>());
        // Hidden behind what looks like the end of a tag, a comment's start, a declaration.
        let hidden = [format!("<MPD a='>'>{deep}</MPD>"), format!("<MPD a='<!--'>{deep}<b a='-->'/></MPD>"), format!("<MPD><!-- <![CDATA[ -->{deep}<!-- ]]> --></MPD>"), format!("<MPD><?a \"?>{deep}<?b \"?></MPD>"), format!("<?xml version='1.0' encoding='?><!--'?><MPD>{deep}<!-- --></MPD>")];
        let all: Vec<String> = [many, deep, named, flat].into_iter().chain(hidden).collect();
        let started = std::time::Instant::now();
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || all.iter().enumerate().for_each(|(i, xml)| assert!(plain(xml).is_none() && read(xml).is_err(), "{i}")))
            .unwrap()
            .join()
            .unwrap();
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }

    #[test]
    fn an_ordinary_manifest_is_plain() {
        let ok = timeline(r#"<S t="0" d="5000" r="1"/>"#);
        for xml in [
            ok.clone(),
            SONG.mpd(),
            format!("<?xml version=\"1.0\" encoding='UTF-8'?>\n<!-- <a><a> > ' -->{ok}<!-- \" -->"),
            ok.replace("<Period>", "<?note it's > \" ?><ProgramInformation><Title><![CDATA[<a><a>'\"]]></Title></ProgramInformation><Period>"),
            ok.replace("<Period>", "<Period id='a > b \" c'>"),
            format!("\u{feff}{ok}"),
            // As deep as there's a need for, side by side as often as it likes.
            ok.replace("<Period>", &format!("<Period>{}{}{}", "<a>".repeat(30), "</a>".repeat(30), "<a b='c'></a><a/>".repeat(5000))),
        ] {
            assert!(read(&xml).is_ok(), "{:?}: {}", read(&xml).err(), xml.chars().take(400).collect::<String>());
        }
    }

    /// A source on the internet can't have this computer, or anything near it, asked.
    #[test]
    fn a_dash_manifest_leads_nowhere_its_source_may_not() {
        let ok = timeline(r#"<S t="0" d="10000"/>"#);
        for near in ["http://127.0.0.1:8080/", "http://localhost/", "http://192.168.1.1/", "http://10.0.0.1/", "http://169.254.169.254/", "http://[::1]/", "//127.0.0.1/", "http://2130706433/", "file:///c:/", "ftp://example.com/"] {
            let ways = [
                ok.replace("<Period>", &format!("<BaseURL>{near}</BaseURL><Period>")),
                ok.replace("<SegmentTemplate", &format!("<BaseURL>{near}</BaseURL><SegmentTemplate")),
                ok.replace(r#"media="$Time$""#, &format!(r#"media="{near}$Time$""#)),
                ok.replace(r#"initialization="i""#, &format!(r#"initialization="{near}i""#)),
            ];
            for xml in ways {
                assert_ne!(xml, ok);
                let e = error(&xml);
                assert!(e.contains("somewhere a source may not"), "{near}: {e}");
            }
        }
        // The number of a segment can make the address, too.
        let made = ok.replace(r#"media="$Time$""#, r#"media="http://$Number$/""#).replace("<SegmentTemplate", r#"<SegmentTemplate startNumber="2130706433""#);
        assert!(error(&made).contains("somewhere a source may not"));
        // One that's local itself may point at its own, though not at link-local addresses.
        let local = |to: &str| parse(&ok.replace("<Period>", &format!("<BaseURL>{to}</BaseURL><Period>")), &"http://127.0.0.1:1/song.mpd".parse().unwrap(), &|url| crate::sources::may_fetch(url, true));
        assert!(local("http://192.168.1.5/").is_ok() && local("http://169.254.169.254/").is_err());
    }

    const SONG: Made = Made { rate: 8000, channels: 2, bits: 24, block: 700, frames: 30_100, per: 4200, total: true, timed: true, seed: 7 };

    /// 16 and 24 bits, mono, stereo and more, with and without what may be left unsaid.
    fn songs() -> Vec<Made> {
        vec![SONG, Made { channels: 1, bits: 16, total: false, ..SONG }, Made { timed: false, ..SONG }, Made { channels: 6, timed: false, total: false, ..SONG }]
    }

    /// `song` from a server, as playback has it: the segments fetched behind the decoder.
    async fn opened(song: Made, head_only: bool) -> (Server, Arc<Shared>) {
        let on = Server::start(move |target, _| song.answer(&target[1..]));
        let dash = stream::probe_dash(&format!("http://{}/song.mpd", on.addr), true).await.unwrap();
        let shared = Shared::fragmented(dash.starts.clone(), dash.length, dash.track.clone(), head_only);
        tokio::spawn(stream::download_fragments(dash.urls, true, shared.clone(), None));
        (on, shared)
    }

    #[tokio::test]
    async fn dash_flac_decodes_to_the_sample_across_segments() {
        for song in songs() {
            let (_on, shared) = opened(song, false).await;
            let length = shared.length_ms();
            let (rate, channels, played) = tokio::task::spawn_blocking(move || {
                let d = stream::decoder(shared, false).unwrap();
                (d.sample_rate().get(), d.channels().get(), d.collect::<Vec<f32>>())
            })
            .await
            .unwrap();
            assert_eq!((rate, channels, length), (song.rate, song.channels, 3762), "{song:?}");
            assert_eq!(played.len(), song.frames * song.channels as usize, "{song:?}");
            assert!(played == song.samples(0), "{song:?}");
        }
    }

    #[tokio::test]
    async fn dash_flac_seeks_to_the_sample() {
        for song in songs() {
            let (_on, shared) = opened(song, false).await;
            tokio::task::spawn_blocking(move || {
                let mut d = stream::decoder(shared, false).unwrap();
                for to in [0, 1, 699, 700, 4199, 4200, 4201, 15_000, 29_400, 30_099, 12_601, 0] {
                    d.try_seek(Duration::from_secs_f64(to as f64 / song.rate as f64)).unwrap();
                    let some: Vec<f32> = d.by_ref().take(9000).collect();
                    let all = song.samples(to);
                    assert!(some == all[..all.len().min(9000)], "sought {to}: {song:?}");
                }
                // At the end and after it there's nothing left, and that's no error.
                for to in [30_100, 90_000] {
                    d.try_seek(Duration::from_secs_f64(to as f64 / song.rate as f64)).unwrap();
                    assert_eq!(d.next(), None, "sought {to}: {song:?}");
                }
            })
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn dash_flac_seeks_into_a_segment_not_fetched_yet() {
        let (on, shared) = opened(SONG, true).await;
        let played: Vec<f32> = tokio::task::spawn_blocking(move || {
            shared.warm_head(Duration::from_secs(5));
            assert!(!shared.is_complete());
            let mut d = stream::decoder(shared, false).unwrap();
            d.try_seek(Duration::from_secs(3)).unwrap();
            d.collect()
        })
        .await
        .unwrap();
        assert!(played == SONG.samples(24_000));
        assert!(on.seen().iter().any(|head| head.starts_with("GET /seg-8.")));
    }

    /// One an encoder and a packager made: the init segment and the four after it, in a row.
    #[test]
    fn a_packaged_dash_stream_is_read() {
        let all = include_bytes!("testdata/ramp-24-96-dash.mp4");
        let mut cuts: Vec<usize> = all.windows(4).enumerate().filter(|(_, w)| w == b"styp").map(|(i, _)| i - 4).collect();
        cuts.push(all.len());
        assert_eq!(cuts.len(), 5);
        let track = Track::new(&all[..cuts[0]]).unwrap();
        assert_eq!((track.rate, track.channels, track.bits, track.total), (96_000, 1, 24, 24_000));
        let mut decoder = track.decoder().unwrap();
        let mut played = Vec::new();
        for (k, cut) in cuts.windows(2).enumerate() {
            let data = &all[cut[0]..cut[1]];
            let fragment = track.fragment(data).unwrap();
            assert_eq!(fragment.start, Some(k as u64 * 6144));
            for (at, samples) in fragment.frames {
                assert!(whole_frame(&data[at.clone()]));
                let decoded = decoder.decode(&Packet::new_from_slice(0, 0, 0, &data[at])).unwrap();
                let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
                sb.copy_interleaved_ref(decoded);
                assert_eq!(sb.samples().len(), samples as usize);
                played.extend_from_slice(sb.samples());
            }
        }
        assert!(played.into_iter().eq((0..24_000).map(|n| (n - 24_000) as f32 / 8_388_608.0)));
    }

    #[test]
    fn a_dash_streams_length_has_to_agree_with_itself() {
        let (track, unsaid) = (Track::new(&SONG.init()).unwrap(), Track::new(&Made { total: false, ..SONG }.init()).unwrap());
        let m = || read(&SONG.mpd()).unwrap();
        let exact = Duration::from_secs_f64(30_100.0 / 8000.0);
        assert_eq!((m().length(&track).unwrap(), m().length(&unsaid).unwrap()), (exact, exact));
        assert!(Manifest { said: Some(240.0), ..m() }.length(&unsaid).is_err());
        assert!(Manifest { listed: 240.0, said: Some(240.0), ..m() }.length(&track).is_err());
        assert_eq!(Manifest { listed: 240.0, said: None, ..m() }.length(&unsaid).unwrap(), Duration::from_secs(240));
        // Ten-second segments that run past a song of 12 s: the last is cut off.
        assert_eq!(Manifest { listed: 20.0, last: 10.0, said: Some(12.0), ..m() }.length(&unsaid).unwrap(), Duration::from_secs(12));
    }

    #[test]
    fn an_encrypted_or_other_init_segment_is_refused() {
        let swap = |from: &[u8], to: &[u8]| {
            let mut init = SONG.init();
            let at = init.windows(from.len()).position(|w| w == from).unwrap();
            init[at..at + to.len()].copy_from_slice(to);
            Track::new(&init).unwrap_err().to_string()
        };
        assert!(swap(b"fLaC", b"enca").contains("encrypted"));
        assert!(swap(b"fLaC", b"mp4a").contains("no FLAC"));
        assert!(swap(b"dfLa", b"free").contains("can't be read"));
        assert!(Track::new(&Made { bits: 32, ..SONG }.init()).unwrap_err().to_string().contains("32-bit"));
        assert!(Track::new(b"<html>").is_err() && Track::new(b"").is_err());
    }

    /// Damage anywhere is an error or other audio, and never a panic.
    #[test]
    fn damaged_dash_segments_never_panic() {
        let song = Made { frames: 400, per: 400, block: 100, channels: 1, bits: 16, ..SONG };
        let (init, segment) = (song.init(), song.segment(0));
        let track = Track::new(&init).unwrap();
        assert_eq!(track.fragment(&segment).unwrap().samples, 400);
        for at in 0..init.len() {
            let _ = Track::new(&init[..at]);
            for flip in [1, 0x80, 0xff] {
                let mut bad = init.clone();
                bad[at] ^= flip;
                let _ = Track::new(&bad).map(|t| t.fragment(&segment).map(|_| ()));
            }
        }
        for at in 0..segment.len() {
            let _ = track.fragment(&segment[..at]);
            for flip in [1, 0x80, 0xff] {
                let mut bad = segment.clone();
                bad[at] ^= flip;
                let _ = track.fragment(&bad);
            }
        }
        // Frames that aren't this track's, which the decoder has no room for.
        assert!(track.fragment(&Made { block: 200, ..song }.segment(0)).is_err());
        assert!(track.fragment(&Made { channels: 2, ..song }.segment(0)).is_err());
    }

    /// `song` from a server that has the audio of some frames overwritten: all of those in the
    /// segments `bad`, or the last of each alone. `whole`: from
    /// so many bytes on, and with their checksums made right.
    async fn damaged(song: Made, bad: std::ops::RangeInclusive<usize>, last_alone: bool, whole: Option<usize>) -> (Server, Arc<Shared>) {
        let on = Server::start(move |target, _| {
            let mut answer = song.answer(&target[1..]);
            if bad.clone().any(|n| target == format!("/seg-{n}.m4s")) {
                let frames = Track::new(&song.init()).unwrap().fragment(&answer.body).unwrap().frames;
                let skip = if last_alone { frames.len() - 1 } else { 0 };
                for (at, _) in frames.into_iter().skip(skip) {
                    // After its header: subframes of the highest order there is, made of nothing.
                    let end = at.end - 2;
                    answer.body[at.start + whole.unwrap_or(8)..end].fill(0x7e);
                    if whole.is_some() {
                        let sum = super::made::crc(&answer.body[at.start..end], 16, 0x8005) as u16;
                        answer.body[end..at.end].copy_from_slice(&sum.to_be_bytes());
                    }
                }
            }
            answer
        });
        let dash = stream::probe_dash(&format!("http://{}/song.mpd", on.addr), true).await.unwrap();
        let shared = Shared::fragmented(dash.starts.clone(), dash.length, dash.track.clone(), false);
        tokio::spawn(stream::download_fragments(dash.urls, true, shared.clone(), None));
        (on, shared)
    }

    /// Damaged frames one after another end the stream as a download that fails does, where
    /// the last good one was, and a few of them don't.
    #[tokio::test]
    async fn dash_frames_damaged_one_after_another_end_the_stream() {
        // Six frames a segment: one segment is passed over, and two are more than `DAMAGED`.
        for (bad, ends) in [(3..=3, false), (3..=4, true)] {
            let (_on, shared) = damaged(SONG, bad, false, None).await;
            let told = Arc::new(std::sync::atomic::AtomicBool::new(false));
            shared.on_refused({
                let told = told.clone();
                move |_| told.store(true, std::sync::atomic::Ordering::Relaxed)
            });
            let (played, rest) = tokio::task::spawn_blocking({
                let shared = shared.clone();
                move || {
                    let mut d = stream::decoder(shared, false).unwrap();
                    (d.by_ref().collect::<Vec<f32>>(), (d.next(), d.current_span_len()))
                }
            })
            .await
            .unwrap();
            assert_eq!((rest, shared.error().is_some(), shared.failed_flag().load(std::sync::atomic::Ordering::Relaxed)), ((None, Some(2)), ends, ends));
            assert_eq!((shared.refusal_told(), told.load(std::sync::atomic::Ordering::Relaxed), shared.unreached()), (ends, ends, false));
            let (before, after) = (2 * SONG.per, 3 * SONG.per);
            assert!(played[..before * 2] == SONG.samples(0)[..before * 2]);
            assert!(played[before * 2..] == if ends { Vec::new() } else { SONG.samples(after) });
        }
    }

    /// One that's whole by its checksum, and that the decoder has no answer to, ends it.
    #[tokio::test]
    async fn a_dash_frame_made_to_break_the_decoder_ends_the_stream() {
        // Its last frame has fewer samples than its second channel says it starts from.
        let song = Made { frames: 8420, ..SONG };
        let (_on, shared) = damaged(song, 3..=3, true, Some(8 + 1 + 20 * 3)).await;
        let played = tokio::task::spawn_blocking({
            let shared = shared.clone();
            move || stream::decoder(shared, false).unwrap().collect::<Vec<f32>>()
        })
        .await
        .unwrap();
        assert!(played == song.samples(0)[..8400 * 2]);
        assert!(shared.error().is_some_and(|e| e.contains("a frame in it can't be decoded")), "{:?}", shared.error());
        // Where it's the first channel that says so, the segment isn't taken to begin with.
        let (_on, shared) = damaged(song, 3..=3, true, Some(8)).await;
        shared.finished().await;
        assert!(shared.error().is_some_and(|e| e.contains("isn't the FLAC")), "{:?}", shared.error());
    }

    /// A stream whose last frame is damaged ends as any does.
    #[tokio::test]
    async fn a_dash_stream_with_a_damaged_end_still_ends() {
        let (_on, shared) = damaged(SONG, 8..=8, true, None).await;
        tokio::task::spawn_blocking(move || {
            let mut d = stream::decoder(shared.clone(), false).unwrap();
            assert_eq!(d.by_ref().count(), (SONG.frames - SONG.block) * 2);
            assert_eq!((d.next(), d.current_span_len(), shared.error()), (None, Some(2), None));
        })
        .await
        .unwrap();
    }

    /// Until the first segment is here nothing else is fetched, and then everything is; a
    /// first one that fails, a stop, or a play that starts meanwhile leaves nothing waiting.
    #[tokio::test]
    async fn the_first_dash_segment_comes_alone() {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let serve = |fails: bool| {
            let go = Arc::new(AtomicBool::new(false));
            let on = Server::start({
                let go = go.clone();
                move |target, _| {
                    while target == "/seg-1.m4s" && !go.load(Relaxed) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    if fails && target == "/seg-1.m4s" { Answer::status(500) } else { SONG.answer(&target[1..]) }
                }
            });
            (on, go)
        };
        let segments = |on: &Server| on.seen().iter().filter(|head| head.starts_with("GET /seg-")).count();
        for head_only in [false, true] {
            let (on, go) = serve(false);
            let dash = stream::probe_dash(&format!("http://{}/song.mpd", on.addr), true).await.unwrap();
            let shared = Shared::fragmented(dash.starts.clone(), dash.length, dash.track.clone(), head_only);
            tokio::spawn(stream::download_fragments(dash.urls, true, shared.clone(), None));
            // Played from meanwhile: a prefetch that became the song too.
            let playing = tokio::task::spawn_blocking({
                let shared = shared.clone();
                move || stream::decoder(shared, false).unwrap().collect::<Vec<f32>>()
            });
            tokio::time::sleep(Duration::from_millis(200)).await;
            // (Held against it once all of it has ended: a test that stops here would hang.)
            let alone = segments(&on);
            go.store(true, Relaxed);
            assert!(tokio::time::timeout(Duration::from_secs(10), playing).await.expect("it hung").unwrap() == SONG.samples(0));
            assert_eq!((alone, segments(&on)), (1, SONG.segments()));
        }
        for stop in [false, true] {
            let (on, go) = serve(true);
            let dash = stream::probe_dash(&format!("http://{}/song.mpd", on.addr), true).await.unwrap();
            let shared = Shared::fragmented(dash.starts.clone(), dash.length, dash.track.clone(), false);
            let running = tokio::spawn(stream::download_fragments(dash.urls, true, shared.clone(), None));
            if stop {
                tokio::time::sleep(Duration::from_millis(100)).await;
                shared.cancel();
            } else {
                go.store(true, Relaxed);
            }
            tokio::time::timeout(Duration::from_secs(10), running).await.expect("a worker kept waiting").unwrap();
            go.store(true, Relaxed);
            assert_eq!((shared.error().is_some(), shared.cancelled()), (!stop, stop));
        }
    }

    #[tokio::test]
    async fn a_dash_manifest_past_its_most_is_refused() {
        let on = Server::start(|_, _| Answer::ok(vec![b' '; crate::sources::BODY_CAP + 1]));
        assert!(stream::probe_dash(&format!("http://{}/song.mpd", on.addr), true).await.is_err_and(|e| e.to_string().contains("more than")));
    }
}
