//! Extract the ADTS audio track, or the H.264 video track, from a complete MPEG-TS HLS
//! segment.

use bytes::Bytes;
use mpeg2ts_reader::StreamType;
use mpeg2ts_reader::demultiplex::{self, Demultiplex, FilterChangeset, FilterRequest, NullPacketFilter, PatPacketFilter, PmtPacketFilter};
use mpeg2ts_reader::packet::{Packet, Pid};
use mpeg2ts_reader::pes::{ElementaryStreamConsumer, PesContents, PesHeader, PesPacketFilter, PtsDts};

mpeg2ts_reader::packet_filter_switch! {
    Filter<AudioContext> {
        Pat: PatPacketFilter<AudioContext>,
        Pmt: PmtPacketFilter<AudioContext>,
        Audio: PesPacketFilter<AudioContext, AudioConsumer>,
        Ignore: NullPacketFilter<AudioContext>,
    }
}

#[derive(Default)]
pub struct AudioContext {
    changes: FilterChangeset<Filter>,
    audio_pid: Option<Pid>,
    audio: Vec<u8>,
    first_pts: Option<f64>,
    damaged: bool,
}

impl demultiplex::DemuxContext for AudioContext {
    type F = Filter;

    fn filter_changeset(&mut self) -> &mut FilterChangeset<Filter> {
        &mut self.changes
    }

    fn construct(&mut self, request: FilterRequest<'_, '_>) -> Filter {
        match request {
            FilterRequest::ByPid(Pid::PAT) => Filter::Pat(PatPacketFilter::default()),
            FilterRequest::Pmt { pid, program_number } => Filter::Pmt(PmtPacketFilter::new(pid, program_number)),
            FilterRequest::ByStream { stream_type: StreamType::ADTS, stream_info, .. }
                if *self.audio_pid.get_or_insert(stream_info.elementary_pid()) == stream_info.elementary_pid() =>
            {
                Filter::Audio(PesPacketFilter::new(AudioConsumer))
            }
            _ => Filter::Ignore(NullPacketFilter::default()),
        }
    }
}

pub struct AudioConsumer;

impl ElementaryStreamConsumer<AudioContext> for AudioConsumer {
    fn start_stream(&mut self, _: &mut AudioContext) {}

    fn begin_packet(&mut self, ctx: &mut AudioContext, header: PesHeader<'_>) {
        match header.contents() {
            PesContents::Parsed(Some(packet)) => {
                if ctx.first_pts.is_none() {
                    ctx.first_pts = match packet.pts_dts() {
                        Ok(PtsDts::PtsOnly(pts)) | Ok(PtsDts::Both { pts, .. }) => secs(pts),
                        _ => None,
                    };
                }
                ctx.audio.extend_from_slice(packet.payload());
            }
            _ => ctx.damaged = true,
        }
    }

    fn continue_packet(&mut self, ctx: &mut AudioContext, data: &[u8]) {
        ctx.audio.extend_from_slice(data);
    }

    fn end_packet(&mut self, _: &mut AudioContext) {}

    fn continuity_error(&mut self, ctx: &mut AudioContext) {
        ctx.damaged = true;
    }
}

pub(crate) fn unpack_audio_with_pts(segment: &[u8]) -> anyhow::Result<(Bytes, Option<f64>)> {
    let (packets, remainder) = segment.as_chunks::<{ Packet::SIZE }>();
    anyhow::ensure!(!packets.is_empty() && remainder.is_empty()
        && packets.iter().all(|packet| packet[0] == 0x47), "invalid MPEG-TS segment");
    let mut ctx = AudioContext::default();
    Demultiplex::new(&mut ctx).push(&mut ctx, segment);
    anyhow::ensure!(!ctx.damaged, "damaged MPEG-TS audio track");
    anyhow::ensure!(!ctx.audio.is_empty(), "no AAC frames in MPEG-TS segment");
    let mut offset = 0;
    while offset < ctx.audio.len() {
        let frame = super::adts_at(&ctx.audio, offset)
            .ok_or_else(|| anyhow::anyhow!("incomplete or invalid AAC frame in MPEG-TS segment"))?;
        offset = frame.next;
    }
    Ok((ctx.audio.into(), ctx.first_pts))
}

pub(crate) fn unpack_audio(segment: &[u8]) -> anyhow::Result<Bytes> {
    unpack_audio_with_pts(segment).map(|(audio, _)| audio)
}

mpeg2ts_reader::packet_filter_switch! {
    VideoFilter<VideoContext> {
        Pat: PatPacketFilter<VideoContext>,
        Pmt: PmtPacketFilter<VideoContext>,
        Video: PesPacketFilter<VideoContext, VideoConsumer>,
        Ignore: NullPacketFilter<VideoContext>,
    }
}

/// One picture's NAL units in a segment, with start codes, and its times (s).
#[derive(Debug, PartialEq)]
pub(crate) struct AccessUnit {
    pub pts: f64,
    /// When it's decoded: its `pts` when the stream doesn't say.
    pub dts: f64,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub struct VideoContext {
    changes: FilterChangeset<VideoFilter>,
    video_pid: Option<Pid>,
    units: Vec<AccessUnit>,
    damaged: bool,
}

impl demultiplex::DemuxContext for VideoContext {
    type F = VideoFilter;

    fn filter_changeset(&mut self) -> &mut FilterChangeset<VideoFilter> {
        &mut self.changes
    }

    fn construct(&mut self, request: FilterRequest<'_, '_>) -> VideoFilter {
        match request {
            FilterRequest::ByPid(Pid::PAT) => VideoFilter::Pat(PatPacketFilter::default()),
            FilterRequest::Pmt { pid, program_number } => VideoFilter::Pmt(PmtPacketFilter::new(pid, program_number)),
            FilterRequest::ByStream { stream_type: StreamType::H264, stream_info, .. }
                if *self.video_pid.get_or_insert(stream_info.elementary_pid()) == stream_info.elementary_pid() =>
            {
                VideoFilter::Video(PesPacketFilter::new(VideoConsumer))
            }
            _ => VideoFilter::Ignore(NullPacketFilter::default()),
        }
    }
}

/// Each PES packet is one picture, as YouTube's segments have it.
pub struct VideoConsumer;

/// A 90 kHz timestamp in seconds.
fn secs(t: Result<mpeg2ts_reader::pes::Timestamp, mpeg2ts_reader::pes::TimestampError>) -> Option<f64> {
    t.ok().map(|t| t.value() as f64 / 90_000.0)
}

impl ElementaryStreamConsumer<VideoContext> for VideoConsumer {
    fn start_stream(&mut self, _: &mut VideoContext) {}

    fn begin_packet(&mut self, ctx: &mut VideoContext, header: PesHeader<'_>) {
        let PesContents::Parsed(Some(packet)) = header.contents() else {
            ctx.damaged = true;
            return;
        };
        let times = match packet.pts_dts() {
            Ok(PtsDts::PtsOnly(pts)) => secs(pts).map(|pts| (pts, pts)),
            Ok(PtsDts::Both { pts, dts }) => secs(pts).zip(secs(dts)),
            _ => None,
        };
        let Some((pts, dts)) = times else {
            ctx.damaged = true;
            return;
        };
        ctx.units.push(AccessUnit { pts, dts, data: packet.payload().to_vec() });
    }

    fn continue_packet(&mut self, ctx: &mut VideoContext, data: &[u8]) {
        if let Some(unit) = ctx.units.last_mut() {
            unit.data.extend_from_slice(data);
        }
    }

    fn end_packet(&mut self, _: &mut VideoContext) {}

    fn continuity_error(&mut self, ctx: &mut VideoContext) {
        ctx.damaged = true;
    }
}

/// The H.264 pictures of a segment, in decode order.
pub(crate) fn unpack_video(segment: &[u8]) -> anyhow::Result<Vec<AccessUnit>> {
    let (packets, remainder) = segment.as_chunks::<{ Packet::SIZE }>();
    anyhow::ensure!(!packets.is_empty() && remainder.is_empty()
        && packets.iter().all(|packet| packet[0] == 0x47), "invalid MPEG-TS segment");
    // Without the packets whose adaptation field fills them, flagged as carrying data all
    // the same (YouTube's segments have a few): the demultiplexer warns of each, and
    // they hold no picture data. Their continuity counts come off every packet of their
    // stream after them, a packet without data (which repeats the count before it) too.
    let mut carrying = Vec::with_capacity(segment.len());
    let mut dropped = std::collections::HashMap::<u16, u8>::new();
    for packet in packets {
        let pid = u16::from_be_bytes([packet[1] & 0x1f, packet[2]]);
        let payload = packet[3] & 0x10 != 0;
        if payload && packet[3] & 0x20 != 0 && 5 + packet[4] as usize >= Packet::SIZE {
            let n = dropped.entry(pid).or_default();
            *n = n.wrapping_add(1);
            continue;
        }
        let mut packet = *packet;
        if let Some(&n) = dropped.get(&pid) {
            packet[3] = packet[3] & 0xf0 | (packet[3] & 0x0f).wrapping_sub(n) & 0x0f;
        }
        carrying.extend_from_slice(&packet);
    }
    let mut ctx = VideoContext::default();
    Demultiplex::new(&mut ctx).push(&mut ctx, &carrying);
    anyhow::ensure!(!ctx.damaged, "damaged MPEG-TS video track");
    anyhow::ensure!(!ctx.units.is_empty(), "no H.264 pictures in MPEG-TS segment");
    Ok(ctx.units)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CRC-32/MPEG-2, which a PAT and a PMT end with.
    fn crc(data: &[u8]) -> u32 {
        let mut crc = u32::MAX;
        for &b in data {
            crc ^= (b as u32) << 24;
            for _ in 0..8 {
                crc = if crc & 0x8000_0000 != 0 { crc << 1 ^ 0x04c1_1db7 } else { crc << 1 };
            }
        }
        crc
    }

    /// A transport packet of `pid` carrying `payload` (padded out with an adaptation field).
    fn packet(pid: u16, start: bool, counter: u8, payload: &[u8]) -> Vec<u8> {
        assert!(payload.len() <= 184);
        let mut p = vec![0x47, (start as u8) << 6 | (pid >> 8) as u8, pid as u8];
        let stuffing = 184 - payload.len();
        if stuffing == 0 {
            p.push(0x10 | counter);
        } else {
            p.push(0x30 | counter);
            p.push(stuffing as u8 - 1);
            if stuffing > 1 {
                p.push(0);
                p.extend(std::iter::repeat_n(0xff, stuffing - 2));
            }
        }
        p.extend_from_slice(payload);
        p
    }

    fn section(table: u8, id: u16, body: &[u8]) -> Vec<u8> {
        let len = 5 + body.len() + 4;
        let mut s = vec![table, 0xb0 | (len >> 8) as u8, len as u8, (id >> 8) as u8, id as u8, 0xc1, 0, 0];
        s.extend_from_slice(body);
        s.extend_from_slice(&crc(&s).to_be_bytes());
        let mut payload = vec![0];
        payload.extend(s);
        payload
    }

    fn timestamp(prefix: u8, t: u64) -> [u8; 5] {
        [prefix << 4 | ((t >> 29) & 0x0e) as u8 | 1, (t >> 22) as u8, ((t >> 14) & 0xfe) as u8 | 1, (t >> 7) as u8, ((t << 1) & 0xfe) as u8 | 1]
    }

    #[test]
    fn h264_pictures_come_out_with_their_times() {
        let pat = packet(0, true, 0, &section(0, 1, &[0, 1, 0xe0 | 0x10, 0x00]));
        // Program 1: PCR on 0x100, one H.264 stream there.
        let pmt = packet(0x1000, true, 0, &section(2, 1, &[0xe1, 0x00, 0xf0, 0x00, 0x1b, 0xe1, 0x00, 0xf0, 0x00]));
        // An IDR with both times; then a picture with only a PTS, spread over two packets
        // with one between them that its adaptation field fills (counted all the same).
        let idr = [0, 0, 0, 1, 0x09, 0xf0, 0, 0, 0, 1, 0x67, 0x4d, 0x40, 0x1e, 0, 0, 0, 1, 0x65, 0x88, 0x84];
        let mut first = vec![0, 0, 1, 0xe0, 0, 0, 0x80, 0xc0, 10];
        first.extend(timestamp(3, 3754));
        first.extend(timestamp(1, 0));
        first.extend_from_slice(&idr);
        let big: Vec<u8> = [0, 0, 0, 1, 0x09, 0xf0, 0, 0, 0, 1, 0x01].into_iter().chain(std::iter::repeat_n(0x5a, 250)).collect();
        let mut second = vec![0, 0, 1, 0xe0, 0, 0, 0x80, 0x80, 5];
        second.extend(timestamp(2, 7508));
        second.extend_from_slice(&big[..184 - second.len()]);
        let rest = big[184 - 14..].to_vec();
        // And after it a packet with no data, only a clock, which repeats the count.
        let mut clock = vec![0x47, 0x01, 0x00, 0x20 | 2, 183, 0x10];
        clock.extend(std::iter::repeat_n(0xff, Packet::SIZE - clock.len()));
        let segment: Vec<u8> = [pat, pmt, packet(0x100, true, 0, &first), packet(0x100, true, 1, &second), packet(0x100, false, 2, &[]), clock, packet(0x100, false, 3, &rest)].concat();
        let units = unpack_video(&segment).unwrap();
        assert_eq!(units.len(), 2);
        assert_eq!((units[0].pts, units[0].dts, units[0].data.as_slice()), (3754.0 / 90_000.0, 0.0, &idr[..]));
        assert_eq!((units[1].pts, units[1].dts), (7508.0 / 90_000.0, 7508.0 / 90_000.0));
        assert_eq!(units[1].data, big);
        // Not a segment at all.
        assert!(unpack_video(&segment[1..]).is_err());
    }

    #[test]
    fn a_missing_transport_packet_cannot_leave_a_partial_aac_frame() {
        // A 440 Hz sine at 44.1 kHz, encoded as stereo AAC in MPEG-TS.
        let segment = include_bytes!("testdata/aac.ts");
        let audio = unpack_audio(segment).unwrap();
        assert_eq!(audio.len(), 1379);

        // The last AAC frame spans two TS packets. Dropping the last packet leaves
        // a valid TS sync and continuity count, but fewer bytes than ADTS declares.
        assert!(unpack_audio(&segment[..segment.len() - Packet::SIZE]).is_err());
    }

    #[test]
    fn unpack_audio_with_pts_reads_first_pes_timestamp() {
        let segment = include_bytes!("testdata/aac.ts");
        let (audio, _) = unpack_audio_with_pts(segment).unwrap();
        assert_eq!(audio.len(), 1379);

        let pat = packet(0, true, 0, &section(0, 1, &[0, 1, 0xe0 | 0x10, 0x00]));
        let pmt = packet(0x1000, true, 0, &section(2, 1, &[0xe1, 0x00, 0xf0, 0x00, 0x0f, 0xe1, 0x01, 0xf0, 0x00]));
        // Minimal valid 7-byte ADTS header (44.1 kHz, stereo, frame length = 7, no CRC).
        let adts = [0xff, 0xf1, 0x50, 0x80, 0x00, 0xff, 0xfc];
        let mut pes = vec![0, 0, 1, 0xc0, 0, 0, 0x80, 0x80, 5];
        pes.extend(timestamp(2, 90_000 * 12 + 45_000));
        pes.extend_from_slice(&adts);
        let ts = [pat, pmt, packet(0x101, true, 0, &pes)].concat();
        let (bytes, pts) = unpack_audio_with_pts(&ts).unwrap();
        assert_eq!(bytes.as_ref(), &adts);
        assert_eq!(pts, Some(12.5));
    }
}
