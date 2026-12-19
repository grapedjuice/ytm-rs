//! Audio out of a DASH manifest: an add-on hands over an MPD whose Dolby Atmos (E-AC-3
//! JOC) or hi-res FLAC rendition is fetched whole, decoded to stereo PCM, so the player
//! seeks and mixes it like any other file. Windows has no E-AC-3 decoder of its own and
//! symphonia doesn't carry one; filmcraft-ac3 does that decode here, symphonia the FLAC.

use std::time::Duration;

use filmcraft_ac3::{Decoder, parse_header};
use futures_util::StreamExt;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
/// A rendition bigger than this isn't a song; don't hold it in memory.
const MAX_BYTES: usize = 96 * 1024 * 1024;
/// Segments fetched at once from a CDN: the file is spread wide and six lanes
/// fill it fast.
const CDN_PARALLEL: usize = 6;
/// Segments fetched at once from a host that serves the audio itself. An add-on
/// that proxies its own renditions fronts a small upstream pool, and six lanes
/// of ~900 KB segments is exactly the burst it exhausts under — a player that
/// asks for one segment at a time is what those add-ons hold up with. Three
/// lanes measure a full ~35 MB rendition in well under half a minute on such a
/// host while still leaving it room to breathe.
const ADDON_PARALLEL: usize = 3;

pub struct Audio {
    /// Interleaved PCM. FLAC is float32 to retain its decoded 24-bit precision;
    /// Dolby keeps the existing signed 16-bit downmix.
    pub pcm: Vec<u8>,
    pub progressive: Option<(bytes::Bytes, Vec<String>, Vec<f64>)>,
    pub decoded_float: bool,
    /// Bytes fetched from the encoded rendition, as distinct from decoded PCM size.
    pub source_size: u64,
    pub sample_rate: u32,
    pub duration_ms: u64,
    pub bitrate_kbps: u32,
    /// Bits per sample as the manifest states them (24 for hi-res FLAC).
    pub bit_depth: u32,
    /// Bits per sample the encoded FLAC STREAMINFO declares, which bit-perfect
    /// eligibility trusts; `None` when the header didn't say.
    pub verified_bit_depth: Option<u32>,
    pub channels: u16,
    pub codec: &'static str,
    pub atmos: bool,
}

/// Fetch the manifest's Dolby (E-)AC-3 or FLAC rendition and decode it to stereo PCM.
pub async fn fetch(http: &reqwest::Client, mpd_url: &str) -> anyhow::Result<Audio> {
    fetch_with_hints(http, mpd_url, None, None, None).await
}

/// Add-on metadata fills in MPDs that omit format details; explicit MPD values
/// remain authoritative.
pub async fn fetch_with_hints(
    http: &reqwest::Client,
    mpd_url: &str,
    sample_rate: Option<u32>,
    bit_depth: Option<u32>,
    bitrate_kbps: Option<u32>,
) -> anyhow::Result<Audio> {
    let started = std::time::Instant::now();
    let response = http.get(mpd_url).timeout(FETCH_TIMEOUT).header("User-Agent", crate::hires::agent()).send().await.map_err(wire)?.error_for_status().map_err(wire)?;
    let base = response.url().clone();
    let text = response.text().await.map_err(wire)?;
    let manifest_fetch_ms = started.elapsed().as_millis();
    let parse_started = std::time::Instant::now();
    let plan = Plan::parse_with_hints(&text, base.as_str(), sample_rate, bit_depth, bitrate_kbps)?;
    log::debug!("DASH manifest ready: segments={} fetch_ms={} parse_ms={}", plan.segments.len(), manifest_fetch_ms, parse_started.elapsed().as_millis());
    // The host the rendition comes from decides the pace. A CDN spreads a file
    // wide enough for parallel lanes; an add-on serving its own audio (the MPD
    // host matching the add-on host that handed it out) is carrying every byte
    // through one small origin and gets the gentle walk.
    let lanes = if serves_own_audio(mpd_url) { ADDON_PARALLEL } else { CDN_PARALLEL };
    let init = get(http, &plan.init).await?;
    if plan.kind == Kind::Flac && plan.duration_ms > 0 && plan.starts.windows(2).all(|w| w[0] < w[1]) {
        let origin = plan.starts[0];
        let (channels, verified_bit_depth) = probe_flac_init(&init).unwrap_or((0, None));
        return Ok(Audio {
            pcm: Vec::new(), decoded_float: true, source_size: 0,
            sample_rate: plan.sample_rate, duration_ms: plan.duration_ms,
            bitrate_kbps: plan.bandwidth / 1000, bit_depth: plan.bit_depth,
            verified_bit_depth,
            channels,
            codec: "FLAC", atmos: false,
            progressive: Some((init, plan.segments, plan.starts.into_iter().map(|t| t - origin).collect())),
        });
    }
    let segments_started = std::time::Instant::now();
    let mut fetched_bytes = init.len();
    let mut stream = futures_util::stream::iter(plan.segments.into_iter().enumerate().map(|(idx, u)| {
        let http = http.clone();
        async move { (idx, get(&http, &u).await) }
    })).buffer_unordered(lanes);
    let mut parts: Vec<Option<bytes::Bytes>> = Vec::new();
    while let Some((idx, result)) = stream.next().await {
        let part = result?;
        if idx == 0 {
            log::debug!("DASH first audio segment ready: bytes={} elapsed_ms={}", part.len(), segments_started.elapsed().as_millis());
        }
        fetched_bytes = fetched_bytes.saturating_add(part.len());
        anyhow::ensure!(fetched_bytes <= MAX_BYTES, "the rendition is too large");
        if parts.len() <= idx { parts.resize_with(idx + 1, || None); }
        parts[idx] = Some(part);
    }
    let download_ms = segments_started.elapsed().as_millis().max(1);
    log::debug!("DASH segments ready: count={} bytes={} concurrency={} elapsed_ms={} throughput_kbps={}", parts.len(), fetched_bytes, lanes, download_ms, fetched_bytes as u128 * 8 / download_ms);
    let mut encoded = Vec::with_capacity(parts.len() + 1);
    encoded.push(init);
    for part in parts {
        encoded.push(part.ok_or_else(|| anyhow::anyhow!("a DASH segment was not received"))?);
    }
    let kind = plan.kind;
    let stated_rate = plan.sample_rate;
    let bit_depth = plan.bit_depth;
    let bandwidth = plan.bandwidth;
    // The decoders write the little-endian bytes the player reads straight off, so the
    // sample vector is never held alongside a byte copy of itself.
    let source_size = fetched_bytes as u64;
    let decode_started = std::time::Instant::now();
    let (pcm, sample_rate, src_channels, verified_bit_depth) = tokio::task::spawn_blocking(move || match kind {
        Kind::Dolby => {
            let mut bytes = Vec::with_capacity(source_size as usize);
            for part in encoded { bytes.extend_from_slice(&part); }
            decode(&bytes).map(|(pcm, rate)| (pcm, rate, 2, None))
        }
        Kind::Flac => decode_flac(encoded),
    }).await??;
    log::debug!("DASH decode complete: elapsed_ms={} pcm_bytes={}", decode_started.elapsed().as_millis(), pcm.len());
    anyhow::ensure!(!pcm.is_empty(), "the rendition decoded to nothing");
    let sample_rate = if sample_rate > 0 { sample_rate } else { stated_rate };
    anyhow::ensure!(sample_rate > 0, "the rendition states no sample rate");
    // FLAC's decoded float samples use eight bytes per stereo frame; Dolby's
    // existing i16 downmix uses four.
    let decoded_float = kind == Kind::Flac;
    let duration_ms = pcm.len() as u64 / if decoded_float { 8 } else { 4 } * 1000 / sample_rate as u64;
    Ok(Audio {
        pcm,
        progressive: None,
        decoded_float,
        source_size,
        sample_rate,
        duration_ms,
        bitrate_kbps: bandwidth / 1000,
        bit_depth,
        verified_bit_depth,
        channels: src_channels,
        codec: match kind {
            Kind::Dolby => "E-AC-3",
            Kind::Flac => "FLAC",
        },
        atmos: matches!(kind, Kind::Dolby),
    })
}

async fn get(http: &reqwest::Client, url: &str) -> anyhow::Result<bytes::Bytes> {
    // A segment 502/503/504 is the origin having a moment (an add-on proxying its
    // own audio, mid-rendition): asked again at once it usually answers, and one
    // retry turns a whole-rendition failure back into the two-second delay it
    // should have been. Anything else, or a second refusal, is a real failure.
    let mut attempt = 0;
    loop {
        let r = http.get(url).timeout(FETCH_TIMEOUT).header("User-Agent", crate::hires::agent()).send().await.map_err(wire)?;
        let status = r.status();
        if matches!(status.as_u16(), 502..=504) && attempt == 0 {
            attempt += 1;
            tokio::time::sleep(Duration::from_millis(500)).await;
            continue;
        }
        return r.error_for_status().map_err(wire)?.bytes().await.map_err(wire);
    }
}

/// Whether the MPD's host is one of the configured add-ons' own: such a host is
/// proxying the audio through the origin it also answers API calls on, rather
/// than handing out a CDN's links. The set is fed by `hires::note_media_host` as
/// links are seen, so a first-ever rendition from an unknown host takes the CDN
/// pace — right for the common case, and every later one walks gently.
fn serves_own_audio(mpd_url: &str) -> bool {
    let Some(host) = url::Url::parse(mpd_url).ok().and_then(|u| u.host_str().map(str::to_owned)) else { return false; };
    MEDIA_HOSTS.lock().unwrap_or_else(|p| p.into_inner()).contains(&host)
}

/// The hosts add-ons have been seen serving their own renditions from. Shared
/// process-wide because the add-on list lives in the backend and `dash::fetch`
/// only ever sees one URL.
static MEDIA_HOSTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Record that an add-on handed out a rendition served from its own host, so
/// `dash::fetch` paces that host's downloads accordingly. Called by the add-on
/// client as each stream answer arrives.
pub fn note_media_host(addon_base: &str, rendition_url: &str) {
    let (Some(addon), Some(media)) = (url::Url::parse(addon_base).ok(), url::Url::parse(rendition_url).ok()) else { return };
    let (Some(addon_host), Some(media_host)) = (addon.host_str(), media.host_str()) else { return };
    if addon_host == media_host {
        let mut hosts = MEDIA_HOSTS.lock().unwrap_or_else(|p| p.into_inner());
        if !hosts.iter().any(|h| h == media_host) {
            hosts.push(media_host.to_owned());
        }
    }
}

/// Manifest and segment URLs can carry a token: a failure names its kind, never the
/// URL the reqwest error would print.
fn wire(e: reqwest::Error) -> anyhow::Error {
    if let Some(s) = e.status() {
        anyhow::Error::new(e.without_url()).context(format!("the rendition answered HTTP {}", s.as_u16()))
    } else if e.is_timeout() {
        anyhow::anyhow!("the rendition timed out")
    } else if e.is_connect() {
        anyhow::anyhow!("the rendition host didn't connect")
    } else {
        anyhow::anyhow!("the rendition download failed")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dolby,
    Flac,
}

/// The rendition's segment addresses and format, read out of the MPD.
struct Plan {
    init: String,
    segments: Vec<String>,
    starts: Vec<f64>,
    duration_ms: u64,
    bandwidth: u32,
    kind: Kind,
    sample_rate: u32,
    bit_depth: u32,
}

impl Plan {
    fn parse(xml: &str, mpd_url: &str) -> anyhow::Result<Self> {
        Self::parse_with_hints(xml, mpd_url, None, None, None)
    }

    fn parse_with_hints(xml: &str, mpd_url: &str, rate_hint: Option<u32>, depth_hint: Option<u32>, bitrate_hint: Option<u32>) -> anyhow::Result<Self> {
        let doc = roxmltree::Document::parse(xml)?;
        let mpd = doc.root_element();
        anyhow::ensure!(mpd.tag_name().name() == "MPD", "not a DASH manifest");
        let base = url::Url::parse(mpd_url)?;
        let period = mpd.children().find(|n| n.has_tag_name("Period")).ok_or_else(|| anyhow::anyhow!("the manifest has no period"))?;
        let period_ms = duration_attr(mpd.attribute("mediaPresentationDuration")).or_else(|| duration_attr(period.attribute("duration"))).unwrap_or(0);
        // The rendition to play: E-AC-3 (JOC) first, plain AC-3 second, hi-res FLAC last.
        let mut reps: Vec<(roxmltree::Node, roxmltree::Node)> = period.children().filter(|n| n.has_tag_name("AdaptationSet")).flat_map(|a| a.children().filter(|n| n.has_tag_name("Representation")).map(move |r| (a, r))).filter(|(a, r)| {
            let mime = r.attribute("mimeType").or_else(|| a.attribute("mimeType")).unwrap_or("");
            mime.is_empty() || mime.starts_with("audio/")
        }).collect();
        let rank = |codecs: &str| match codecs {
            c if c.contains("ec-3") => 0,
            c if c.contains("ac-3") => 1,
            c if c.contains("flac") => 2,
            _ => 3,
        };
        reps.sort_by_key(|(_, r)| rank(r.attribute("codecs").unwrap_or("")));
        let (set, rep) = reps.into_iter().find(|(_, r)| rank(r.attribute("codecs").unwrap_or("")) < 3).ok_or_else(|| anyhow::anyhow!("the manifest has no Dolby or FLAC rendition"))?;
        let codecs = rep.attribute("codecs").unwrap_or("");
        let kind = if codecs.contains("ec-3") || codecs.contains("ac-3") { Kind::Dolby } else { Kind::Flac };
        let bandwidth = rep.attribute("bandwidth").and_then(|v| v.parse().ok()).or_else(|| bitrate_hint.map(|k| k.saturating_mul(1000))).unwrap_or(0);
        // The representation id carries `NAME,samplerate,bits` when the attributes don't.
        let id_field = |n: usize| rep.attribute("id").and_then(|id| id.split(',').nth(n)).and_then(|v| v.trim().parse::<u32>().ok());
        let sample_rate = rep.attribute("audioSamplingRate").or_else(|| set.attribute("audioSamplingRate")).and_then(|v| v.parse().ok()).or_else(|| id_field(1)).or(rate_hint).unwrap_or(match kind { Kind::Dolby => 48_000, Kind::Flac => 44_100 });
        let bit_depth = rep.attribute("audioBitsPerSample").or_else(|| set.attribute("audioBitsPerSample")).and_then(|v| v.parse().ok()).or_else(|| id_field(2)).or(depth_hint).unwrap_or(16);
        // SegmentTemplate and BaseURL may sit on any level from the representation up.
        fn up<'a, 'i>(n: roxmltree::Node<'a, 'i>, tag: &str) -> Option<roxmltree::Node<'a, 'i>> {
            let mut cur = Some(n);
            while let Some(c) = cur {
                if let Some(found) = c.children().find(|k| k.has_tag_name(tag)) {
                    return Some(found);
                }
                cur = c.parent();
            }
            None
        }
        let template = up(rep, "SegmentTemplate").ok_or_else(|| anyhow::anyhow!("the rendition has no segment template"))?;
        let base = {
            let mut cur = Some(rep);
            let mut found = None;
            while let Some(c) = cur {
                if let Some(b) = c.children().find(|k| k.has_tag_name("BaseURL")).and_then(|b| b.text()) {
                    found = Some(b.trim().to_owned());
                    break;
                }
                cur = c.parent();
            }
            match found {
                Some(b) => base.join(&b)?,
                None => base,
            }
        };
        let address = |pattern: &str, number: u64, time: u64| -> anyhow::Result<String> {
            let mut s = pattern.replace("$RepresentationID$", rep.attribute("id").unwrap_or(""));
            s = s.replace("$Bandwidth$", &bandwidth.to_string());
            s = s.replace("$Time$", &time.to_string());
            // $Number$ or $Number%05d$.
            while let Some(start) = s.find("$Number") {
                let end = s[start + 1..].find('$').map(|i| start + i + 2).ok_or_else(|| anyhow::anyhow!("unclosed $Number$"))?;
                let token = &s[start + 1..end - 1];
                let width = token.split('%').nth(1).and_then(|w| w.trim_start_matches('0').trim_end_matches('d').parse::<usize>().ok());
                let text = match width {
                    Some(w) => format!("{number:0w$}"),
                    None => number.to_string(),
                };
                s.replace_range(start..end, &text);
            }
            Ok(if url::Url::parse(&s).is_ok() { s } else { base.join(&s)?.into() })
        };
        let timescale: u64 = template.attribute("timescale").and_then(|v| v.parse().ok()).unwrap_or(1);
        let start: u64 = template.attribute("startNumber").and_then(|v| v.parse().ok()).unwrap_or(1);
        let init = address(template.attribute("initialization").ok_or_else(|| anyhow::anyhow!("no initialization segment"))?, start, 0)?;
        let media = template.attribute("media").ok_or_else(|| anyhow::anyhow!("no media template"))?;
        let mut segments = Vec::new();
        let mut starts = Vec::new();
        anyhow::ensure!(timescale > 0, "invalid DASH timescale");
        if let Some(timeline) = template.children().find(|n| n.has_tag_name("SegmentTimeline")) {
            let (mut time, mut number) = (0u64, start);
            for s in timeline.children().filter(|n| n.has_tag_name("S")) {
                if let Some(t) = s.attribute("t").and_then(|v| v.parse::<u64>().ok()) {
                    time = t;
                }
                let d: u64 = s.attribute("d").and_then(|v| v.parse().ok()).ok_or_else(|| anyhow::anyhow!("a segment has no duration"))?;
                anyhow::ensure!(d > 0, "invalid DASH segment duration");
                let r: i64 = s.attribute("r").and_then(|v| v.parse().ok()).unwrap_or(0);
                let count = if r < 0 {
                    // Repeats until the period ends.
                    ((period_ms as u128 * timescale as u128 / 1000).saturating_sub(time as u128) / d as u128) as u64
                } else {
                    r as u64 + 1
                };
                for _ in 0..count {
                    anyhow::ensure!(segments.len() < 100_000, "the rendition lists too many segments");
                    starts.push(time as f64 / timescale as f64);
                    segments.push(address(media, number, time)?);
                    time += d;
                    number += 1;
                }
            }
        } else if let Some(d) = template.attribute("duration").and_then(|v| v.parse::<u64>().ok()) {
            anyhow::ensure!(d > 0, "invalid DASH segment duration");
            let total = period_ms as u128 * timescale as u128 / 1000;
            let count = total.div_ceil(d as u128) as u64;
            anyhow::ensure!(count > 0 && count < 100_000, "the rendition's length is unknown");
            for i in 0..count {
                starts.push(i as f64 * d as f64 / timescale as f64);
                segments.push(address(media, start + i, i * d)?);
            }
        }
        anyhow::ensure!(!segments.is_empty(), "the rendition lists no segments");
        Ok(Self { init, segments, starts, duration_ms: period_ms, bandwidth, kind, sample_rate, bit_depth })
    }
}

/// `PT3M23.648S` and friends, in milliseconds.
fn duration_attr(v: Option<&str>) -> Option<u64> {
    let s = v?.strip_prefix("PT")?;
    let (mut ms, mut num) = (0u64, String::new());
    for c in s.chars() {
        match c {
            '0'..='9' | '.' => num.push(c),
            'H' => { ms += (num.parse::<f64>().ok()? * 3_600_000.0) as u64; num.clear(); }
            'M' => { ms += (num.parse::<f64>().ok()? * 60_000.0) as u64; num.clear(); }
            'S' => { ms += (num.parse::<f64>().ok()? * 1000.0) as u64; num.clear(); }
            _ => return None,
        }
    }
    Some(ms)
}

/// The E-AC-3 syncframes inside the fMP4's mdat boxes, decoded and downmixed to
/// interleaved stereo 16-bit little-endian PCM. Dependent substreams (the JOC objects
/// beyond the 5.1 bed) carry no program of their own and are skipped.
fn decode(bytes: &[u8]) -> anyhow::Result<(Vec<u8>, u32)> {
    let mut decoder = Decoder::new();
    let mut pcm: Vec<u8> = Vec::new();
    let mut rate = 0u32;
    for payload in mdat_payloads(bytes) {
        let mut i = 0usize;
        while i + 7 <= payload.len() {
            if payload[i] != 0x0B || payload[i + 1] != 0x77 {
                i += 1;
                continue;
            }
            let Ok(h) = parse_header(&payload[i..]) else { i += 1; continue };
            if h.frame_bytes == 0 || i + h.frame_bytes > payload.len() {
                i += 1;
                continue;
            }
            let frame = &payload[i..i + h.frame_bytes];
            i += h.frame_bytes;
            if !h.is_primary() {
                continue;
            }
            match decoder.decode(frame) {
                Ok(d) => {
                    if rate == 0 {
                        rate = d.header.sample_rate;
                    }
                    downmix(&d.channels, &mut pcm);
                }
                // Enhanced coupling / AHT and the like: this copy can't play, so the
                // caller falls back to the add-on's next one.
                Err(filmcraft_ac3::Error::Unsupported(why)) => anyhow::bail!("the Atmos stream uses {why}"),
                Err(_) => {}
            }
        }
    }
    anyhow::ensure!(rate > 0, "no Dolby syncframes in the rendition");
    Ok((pcm, rate))
}

/// A seekable view over the init segment and media fragments. Symphonia's MP4
/// reader can cross fragment boundaries without first copying the encoded track.
struct SegmentedBytes {
    parts: Vec<bytes::Bytes>,
    starts: Vec<u64>,
    len: u64,
    pos: u64,
}

impl SegmentedBytes {
    fn new(parts: Vec<bytes::Bytes>) -> Self {
        let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        let mut starts = Vec::with_capacity(parts.len() + 1);
        starts.push(0);
        for part in &parts {
            starts.push(starts.last().copied().unwrap_or_default() + part.len() as u64);
        }
        let len = starts.last().copied().unwrap_or_default();
        Self { parts, starts, len, pos: 0 }
    }
}

impl std::io::Read for SegmentedBytes {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() || self.pos >= self.len { return Ok(0); }
        let mut written = 0;
        while written < out.len() && self.pos < self.len {
            let idx = self.starts.partition_point(|&start| start <= self.pos).saturating_sub(1);
            let offset = (self.pos - self.starts[idx]) as usize;
            let part = &self.parts[idx];
            let count = (part.len() - offset).min(out.len() - written);
            out[written..written + count].copy_from_slice(&part[offset..offset + count]);
            written += count;
            self.pos += count as u64;
        }
        Ok(written)
    }
}

impl std::io::Seek for SegmentedBytes {
    fn seek(&mut self, from: std::io::SeekFrom) -> std::io::Result<u64> {
        let pos = match from {
            std::io::SeekFrom::Start(pos) => pos as i128,
            std::io::SeekFrom::Current(off) => self.pos as i128 + off as i128,
            std::io::SeekFrom::End(off) => self.len as i128 + off as i128,
        };
        if pos < 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.pos = pos as u64;
        Ok(self.pos)
    }
}

impl MediaSource for SegmentedBytes {
    fn is_seekable(&self) -> bool { true }
    fn byte_len(&self) -> Option<u64> { Some(self.len) }
}

/// Reads native channel count and the STREAMINFO bits-per-sample from a fragmented
/// MP4 init segment when available.
fn probe_flac_init(init: &bytes::Bytes) -> Option<(u16, Option<u32>)> {
    let mss = MediaSourceStream::new(Box::new(SegmentedBytes::new(vec![init.clone()])), Default::default());
    let mut hint = Hint::new();
    hint.mime_type("audio/mp4");
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).ok()?;
    let params = &probed.format.default_track()?.codec_params;
    let channels = params.channels.map(|c| c.count() as u16);
    // isomp4 fills in whichever field the FLAC-in-MP4 init exposed; 0 would mean
    // "not stated", not a depth, so it reads as unknown.
    let bits = params.bits_per_sample.or(params.bits_per_coded_sample).filter(|&b| b > 0);
    Some((channels?, bits))
}

/// The FLAC track inside the (fragmented) MP4, decoded to interleaved stereo float32
/// PCM. The encoded fragments stay separate and aren't copied into a second
/// whole-track buffer. Also returns the source's native channel count (0 if mixed)
/// and the STREAMINFO bits-per-sample when the init declared one.
fn decode_flac(parts: Vec<bytes::Bytes>) -> anyhow::Result<(Vec<u8>, u32, u16, Option<u32>)> {
    let mss = MediaSourceStream::new(Box::new(SegmentedBytes::new(parts)), Default::default());
    let mut hint = Hint::new();
    hint.mime_type("audio/mp4");
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())?;
    let mut format = probed.format;
    let track = format.default_track().ok_or_else(|| anyhow::anyhow!("the FLAC rendition has no track"))?;
    let track_id = track.id;
    // The encoded depth the FLAC STREAMINFO states it (the manifest's declared
    // number stays advisory, so a wrong one can't pass 16-bit samples as 24-bit).
    let encoded_bits = track.codec_params.bits_per_sample.or(track.codec_params.bits_per_coded_sample).filter(|&b| b > 0);
    // Don't seed the rate from `codec_params.sample_rate`: a fragmented MP4's init often
    // states the container timescale there (48 kHz), not the FLAC's true rate, and the
    // player would then pull 44.1 kHz samples at 48 kHz — a song that plays sped up.
    // The decoded frames' spec is authoritative, so read the rate from them.
    let mut rate = 0u32;
    let mut src_channels: Option<u16> = None;
    let mut mixed_channels = false;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let mut pcm: Vec<u8> = Vec::new();
    // Reused across frames, re-made only when a later frame needs more room.
    let mut buf: Option<SampleBuffer<f32>> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymphoniaError::ResetRequired) => continue,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged packet shouldn't lose the rest of the song.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        // The decoded frame's own spec is the ground truth for the rate; use it over the
        // container's declared value so the PCM's length and its rate always agree.
        rate = spec.rate;
        let channels = spec.channels.count();
        match src_channels {
            None => src_channels = Some(channels as u16),
            Some(prev) if prev != channels as u16 => mixed_channels = true,
            _ => {}
        }
        let sb = match &mut buf {
            Some(sb) if sb.capacity() >= decoded.capacity() as usize * channels => sb,
            slot => slot.insert(SampleBuffer::new(decoded.capacity() as u64, spec)),
        };
        sb.copy_interleaved_ref(decoded);
        let samples = sb.samples();
        if channels < 2 {
            for &s in samples {
                let v = s.to_le_bytes();
                pcm.extend_from_slice(&v);
                pcm.extend_from_slice(&v);
            }
        } else {
            for frame in samples.chunks_exact(channels) {
                pcm.extend_from_slice(&frame[0].to_le_bytes());
                pcm.extend_from_slice(&frame[1].to_le_bytes());
            }
        }
    }
    anyhow::ensure!(rate > 0, "the FLAC rendition states no sample rate");
    let ch = if mixed_channels { 0 } else { src_channels.unwrap_or(0) };
    Ok((pcm, rate, ch, encoded_bits))
}

/// Top-level mdat payloads of an (fragmented) MP4.
fn mdat_payloads(bytes: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 8 <= bytes.len() {
        let size = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let kind = &bytes[i + 4..i + 8];
        let (header, size) = match size {
            1 if i + 16 <= bytes.len() => (16, u64::from_be_bytes(bytes[i + 8..i + 16].try_into().unwrap()) as usize),
            0 => (8, bytes.len() - i),
            _ => (8, size),
        };
        if size < header || i + size > bytes.len() {
            break;
        }
        if kind == b"mdat" {
            out.push(&bytes[i + header..i + size]);
        }
        i += size;
    }
    out
}

/// The 5.1 bed (WAV order L R C LFE Ls Rs) folded to stereo, centre and surrounds
/// at -3 dB, LFE left out; smaller layouts keep their front pair.
fn downmix(channels: &[Vec<f32>], pcm: &mut Vec<u8>) {
    let n = channels.first().map_or(0, Vec::len);
    let sample = |s: f32| (s.clamp(-1.0, 1.0) * 32767.0) as i16;
    let mut push = |l: f32, r: f32| {
        pcm.extend_from_slice(&sample(l).to_le_bytes());
        pcm.extend_from_slice(&sample(r).to_le_bytes());
    };
    const C: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match channels.len() {
        0 => {}
        1 => for i in 0..n { push(channels[0][i], channels[0][i]); },
        2 => for i in 0..n { push(channels[0][i], channels[1][i]); },
        // L R C
        3 => for i in 0..n { push(channels[0][i] + C * channels[2][i], channels[1][i] + C * channels[2][i]); },
        // L R Ls Rs
        4 => for i in 0..n { push(channels[0][i] + C * channels[2][i], channels[1][i] + C * channels[3][i]); },
        // L R C Ls Rs
        5 => for i in 0..n { push(channels[0][i] + C * (channels[2][i] + channels[3][i]), channels[1][i] + C * (channels[2][i] + channels[4][i])); },
        // L R C LFE Ls Rs
        _ => for i in 0..n { push(channels[0][i] + C * (channels[2][i] + channels[4][i]), channels[1][i] + C * (channels[2][i] + channels[5][i])); },
    }
}

fn wav(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
    let data = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_durations() {
        assert_eq!(duration_attr(Some("PT3M23.648S")), Some(203_648));
        assert_eq!(duration_attr(Some("PT1H2M3S")), Some(3_723_000));
        assert_eq!(duration_attr(Some("PT0S")), Some(0));
        assert_eq!(duration_attr(None), None);
    }

    #[test]
    fn a_tidal_style_mpd() {
        let xml = r#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" mediaPresentationDuration="PT4S">
          <Period><AdaptationSet mimeType="audio/mp4">
            <Representation id="EAC3_JOC" codecs="ec-3" bandwidth="769208" audioSamplingRate="48000">
              <SegmentTemplate timescale="48000" startNumber="1" initialization="init.mp4" media="seg-$Number$.m4s">
                <SegmentTimeline><S d="192000" r="0"/></SegmentTimeline>
              </SegmentTemplate>
            </Representation>
          </AdaptationSet></Period>
        </MPD>"#;
        // Add-on MPDs often use opaque, extensionless ticket URLs.
        let plan = Plan::parse(xml, "https://cdn.example.com/album/stream").unwrap();
        assert_eq!(plan.init, "https://cdn.example.com/album/init.mp4");
        assert_eq!(plan.segments, vec!["https://cdn.example.com/album/seg-1.m4s"]);
        assert_eq!(plan.bandwidth, 769_208);
    }

    #[test]
    fn addon_format_hints_fill_manifest_gaps() {
        let xml = r#"<MPD mediaPresentationDuration="PT2S"><Period><AdaptationSet mimeType="audio/mp4">
          <Representation id="flac" codecs="flac"><SegmentTemplate timescale="1000" initialization="init" media="part-$Number$.m4s" duration="2000"/></Representation>
        </AdaptationSet></Period></MPD>"#;
        let plan = Plan::parse_with_hints(xml, "https://media.example/manifest", Some(96_000), Some(24), Some(2304)).unwrap();
        assert_eq!(plan.sample_rate, 96_000);
        assert_eq!(plan.bit_depth, 24);
        assert_eq!(plan.bandwidth, 2_304_000);
    }

    #[test]
    fn mdat_walk() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&16u32.to_be_bytes());
        bytes.extend_from_slice(b"moov");
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(&12u32.to_be_bytes());
        bytes.extend_from_slice(b"mdat");
        bytes.extend_from_slice(&[1, 2, 3, 4]);
        assert_eq!(mdat_payloads(&bytes), vec![&[1u8, 2, 3, 4][..]]);
    }

    #[test]
    fn flac_fragments_decode_without_the_rest_of_the_track() {
        // A generated 96 kHz, 24-bit signal below one 16-bit quantization step.
        let file = bytes::Bytes::from_static(include_bytes!("../tests/fixtures/dash-flac.mp4"));
        let mut fragments = Vec::new();
        let mut pos = 0;
        while pos + 8 <= file.len() {
            let size = u32::from_be_bytes(file[pos..pos + 4].try_into().unwrap()) as usize;
            if &file[pos + 4..pos + 8] == b"moof" {
                fragments.push(pos);
            }
            pos += size;
        }
        assert!(fragments.len() >= 3);
        for pair in fragments.windows(2) {
            let (pcm, rate, ch, bits) = decode_flac(vec![file.slice(..fragments[0]), file.slice(pair[0]..pair[1])]).unwrap();
            assert_eq!(rate, 96_000);
            assert!(ch > 0);
            // The fixture is 24-bit FLAC: the STREAMINFO depth the decoder reports.
            assert_eq!(bits, Some(24));
            assert!(!pcm.is_empty());
            assert_eq!(f32::from_le_bytes(pcm[..4].try_into().unwrap()), 2.0 / 8_388_608.0);
        }
    }

    #[test]
    fn segmented_mp4_reader_crosses_fragments_and_seeks() {
        use std::io::{Read, Seek, SeekFrom};
        let mut source = SegmentedBytes::new(vec![bytes::Bytes::from_static(b"init"), bytes::Bytes::from_static(b"-frag"), bytes::Bytes::from_static(b"-tail")]);
        let mut all = [0; 14];
        source.read_exact(&mut all).unwrap();
        assert_eq!(&all, b"init-frag-tail");
        source.seek(SeekFrom::Start(3)).unwrap();
        let mut crossing = [0; 5];
        source.read_exact(&mut crossing).unwrap();
        assert_eq!(&crossing, b"t-fra");
        assert_eq!(source.seek(SeekFrom::End(-4)).unwrap(), 10);
    }

    #[test]
    fn the_decoded_wav_plays_through_the_players_decoder() {
        let pcm: Vec<u8> = (0..480).flat_map(|i| [i as i16 * 10, -(i as i16) * 10]).flat_map(|s| s.to_le_bytes()).collect();
        let data = wav(&pcm, 48_000);
        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(&data[8..12], b"WAVE");
        assert_eq!(&data[12..16], b"fmt ");
        assert_eq!(&data[36..40], b"data");
        // Symphonia probe directly.
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::probe::Hint;
        let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(data.clone())), Default::default());
        let mut hint = Hint::new();
        hint.with_extension("wav");
        let probed = symphonia::default::get_probe().format(&hint, mss, &Default::default(), &Default::default());
        assert!(probed.is_ok(), "symphonia wav probe failed: {:?}", probed.err());
    }
}

/// Decodes one FLAC fragment at a time. FLAC frames do not depend on samples
/// from earlier fragments, so a seek can start with the fragment it needs.
pub struct Source {
    shared: std::sync::Arc<crate::stream::Shared>,
    reader: crate::stream::StreamReader,
    init: bytes::Bytes,
    starts: std::sync::Arc<[f64]>,
    rate: u32,
    source_channels: u16,
    /// The STREAMINFO depth of the init segment: the encoded truth eligibility
    /// checks against, as distinct from the manifest's declared number.
    bit_depth: Option<u32>,
    next: usize,
    pcm: Vec<u8>,
    offset: usize,
}

impl Source {
    pub fn new(shared: std::sync::Arc<crate::stream::Shared>, init: bytes::Bytes, starts: std::sync::Arc<[f64]>, rate: u32, seekable: bool) -> anyhow::Result<Self> {
        let reader = crate::stream::StreamReader::new(shared.clone());
        let (source_channels, bit_depth) = probe_flac_init(&init).unwrap_or((2, None));
        let mut source = Self { shared, reader, init, starts, rate, source_channels, bit_depth, next: 0, pcm: Vec::new(), offset: 0 };
        if !seekable {
            source.load()?;
        }
        Ok(source)
    }

    pub fn downmixed(&self) -> bool {
        self.source_channels != 2
    }

    pub fn encoded_bit_depth(&self) -> Option<u32> {
        self.bit_depth
    }

    pub(crate) fn warm_next(&mut self) -> std::io::Result<()> {
        if self.next < self.starts.len() {
            self.reader.block_at(self.next)?;
        }
        Ok(())
    }

    fn load(&mut self) -> anyhow::Result<()> {
        let part = self.reader.block_at(self.next)?;
        let (pcm, rate, src_channels, _) = decode_flac(vec![self.init.clone(), part])?;
        anyhow::ensure!(!pcm.is_empty(), "empty DASH audio fragment");
        self.rate = rate;
        self.source_channels = src_channels;
        self.pcm = pcm;
        self.offset = 0;
        self.next += 1;
        Ok(())
    }
}

impl Iterator for Source {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.offset >= self.pcm.len() {
            if self.next >= self.starts.len() {
                return None;
            }
            if self.load().is_err() {
                self.shared.dash_decode_failed();
                return None;
            }
        }
        let sample = f32::from_le_bytes(self.pcm[self.offset..self.offset + 4].try_into().ok()?);
        self.offset += 4;
        Some(sample)
    }
}

impl rodio::Source for Source {
    fn current_span_len(&self) -> Option<usize> {
        Some(((self.pcm.len() - self.offset) / 4).max(2))
    }

    fn channels(&self) -> rodio::ChannelCount {
        std::num::NonZeroU16::new(2).unwrap()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        std::num::NonZeroU32::new(self.rate).unwrap_or(std::num::NonZeroU32::MIN)
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(self.shared.duration_ms))
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        let seconds = pos.as_secs_f64();
        let idx = self.starts.partition_point(|&start| start <= seconds).saturating_sub(1);
        if self.pcm.is_empty() || self.next != idx + 1 {
            self.next = idx;
            self.load().map_err(|e| rodio::source::SeekError::Other(std::sync::Arc::new(std::io::Error::other(e))))?;
        }
        let frames = ((seconds - self.starts[idx]).max(0.0) * self.rate as f64) as usize;
        self.offset = frames.saturating_mul(8).min(self.pcm.len());
        Ok(())
    }
}
