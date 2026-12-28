//! H.264 pictures out of the bytes music videos and animated covers come in, whichever
//! decoder makes them: OpenH264, on the CPU, built into the app.
//!
//! A picture's bytes go in with the time it shows at ([`Decoder::send`]), and finished
//! pictures come out in the order they show, often some pictures later: H.264 sends them in
//! the order they're made from each other. [`Decoder::drain`] gets the ones still held back.

use std::collections::BinaryHeap;
use std::ops::ControlFlow;

use openh264::OpenH264API;
use openh264::decoder::{DecodedYUV, DecoderConfig, Flush};
use openh264::formats::YUVSource;

/// A decoded picture, in the decoder's memory: its light at full size and its two colours at
/// half of it each way. Rows are `strides` apart, which may be more than they're wide.
#[derive(Clone, Copy)]
pub struct Planes<'a> {
    pub size: (usize, usize),
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
    pub strides: (usize, usize, usize),
}

impl<'a> Planes<'a> {
    fn of(yuv: &'a DecodedYUV<'_>) -> Self {
        Self { size: yuv.dimensions(), y: yuv.y(), u: yuv.u(), v: yuv.v(), strides: yuv.strides() }
    }
}

/// Times as sorted on the way out of the decoder, which returns pictures in display order.
#[derive(PartialEq)]
struct Pts(f64);
impl Eq for Pts {}
impl PartialOrd for Pts {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pts {
    // Smallest first out of the heap.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0)
    }
}

/// Decodes one stretch of a stream, from a picture that needs none before it. A jump to
/// another place takes a new one.
pub struct Decoder {
    openh264: openh264::decoder::Decoder,
    /// The times of the pictures that haven't come out.
    pending: BinaryHeap<Pts>,
}

impl Decoder {
    /// `params`: the stream's parameter sets (Annex B), or none where they come along with
    /// its pictures.
    pub fn new(params: &[u8]) -> anyhow::Result<Self> {
        // YouTube's H.264 has B-frames: flushing after every sample runs the decoder out of
        // picture buffers within a few frames.
        let config = DecoderConfig::new().flush_after_decode(Flush::NoFlush);
        let mut openh264 = openh264::decoder::Decoder::with_api_config(OpenH264API::from_source(), config)?;
        for nal in openh264::nal_units(params) {
            openh264.decode(nal)?;
        }
        Ok(Self { openh264, pending: BinaryHeap::new() })
    }

    /// Decodes the bytes of one picture (Annex B), which shows at `pts` (s). `each` gets the
    /// pictures finished by now, if any, with their times, until it breaks off. One that
    /// can't be decoded is left out.
    pub fn send<B>(&mut self, picture: &[u8], pts: f64, mut each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> ControlFlow<B> {
        self.pending.push(Pts(pts));
        if let Ok(Some(yuv)) = self.openh264.decode(picture)
            && let Some(Pts(pts)) = self.pending.pop()
        {
            each(Planes::of(&yuv), pts)?;
        }
        ControlFlow::Continue(())
    }

    /// The stream ends here: `each` gets the pictures still held back, as from
    /// [`Self::send`]. Nothing can be sent after this.
    pub fn drain<B>(&mut self, mut each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> ControlFlow<B> {
        for yuv in self.openh264.flush_remaining().unwrap_or_default() {
            let Some(Pts(pts)) = self.pending.pop() else { break };
            each(Planes::of(&yuv), pts)?;
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_leave_the_decoder_soonest_first() {
        let mut heap = BinaryHeap::new();
        for t in [0.08, 0.0, 0.16, 0.04] {
            heap.push(Pts(t));
        }
        let out: Vec<f64> = std::iter::from_fn(|| heap.pop().map(|p| p.0)).collect();
        assert_eq!(out, [0.0, 0.04, 0.08, 0.16]);
    }
}
