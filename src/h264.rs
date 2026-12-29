//! H.264 pictures out of the bytes music videos and animated covers come in, whichever
//! decoder makes them ([`Kind`]): Windows' own, or OpenH264, which is built into the app.
//! Both run on the CPU.
//!
//! A picture's bytes go in with the time it shows at ([`Decoder::send`]), and finished
//! pictures come out in the order they show, often some pictures later: H.264 sends them in
//! the order they're made from each other. [`Decoder::drain`] gets the ones still held back.

use std::collections::BinaryHeap;
use std::ops::ControlFlow;

use openh264::OpenH264API;
use openh264::decoder::{DecodedYUV, DecoderConfig, Flush};
use openh264::formats::YUVSource;

#[cfg(windows)]
mod media_foundation;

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

/// Which decoder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Windows' own, up to twice as fast on a processor with more than one core. It may be
    /// missing, and anything it does may fail: then OpenH264 takes over.
    #[cfg(windows)]
    Windows,
    /// Starts everywhere, and leaves out what it can't decode.
    OpenH264,
    /// [`Self::fastest`], or OpenH264 where that's missing, failing after so many pictures;
    /// with 0 it doesn't start.
    #[cfg(test)]
    Failing(u32),
}

impl Kind {
    /// The one for music videos: the fastest here. `YTM_VIDEO_DECODER=openh264` is for
    /// telling whether trouble with a video comes from Windows' decoder.
    pub fn for_videos() -> Self {
        #[cfg(windows)]
        if std::env::var("YTM_VIDEO_DECODER").is_ok_and(|v| v.eq_ignore_ascii_case("openh264")) {
            log::info!("video: YTM_VIDEO_DECODER asks for OpenH264");
            return Self::OpenH264;
        }
        Self::fastest()
    }

    fn fastest() -> Self {
        #[cfg(windows)]
        return Self::Windows;
        #[cfg(not(windows))]
        Self::OpenH264
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(windows)]
            Self::Windows => write!(f, "Windows' decoder ({} threads)", media_foundation::threads()),
            Self::OpenH264 => f.write_str("OpenH264"),
            #[cfg(test)]
            Self::Failing(left) => write!(f, "a decoder that fails after {left} pictures"),
        }
    }
}

/// Decodes one stretch of a stream, from a picture that needs none before it. A jump to
/// another place takes a new one, and so does going on after an error or after `each` broke
/// off.
pub struct Decoder {
    made: Made,
    drained: bool,
    /// How many more pictures it's good for ([`Kind::Failing`]).
    #[cfg(test)]
    left: u32,
}

enum Made {
    #[cfg(windows)]
    Windows(media_foundation::Decoder),
    OpenH264(OpenH264),
}

#[cfg(all(test, windows))]
pub use media_foundation::missing;

impl Decoder {
    /// `params`: the stream's parameter sets (Annex B), or none where they come along with
    /// its pictures.
    pub fn new(kind: Kind, params: &[u8]) -> anyhow::Result<Self> {
        let made = match kind {
            #[cfg(windows)]
            Kind::Windows => Made::Windows(media_foundation::Decoder::new(params)?),
            Kind::OpenH264 => Made::OpenH264(OpenH264::new(params)?),
            #[cfg(test)]
            Kind::Failing(0) => anyhow::bail!("made not to start"),
            #[cfg(test)]
            Kind::Failing(left) => return Ok(Self { left, ..Self::new(Kind::fastest(), params).or_else(|_| Self::new(Kind::OpenH264, params))? }),
        };
        Ok(Self {
            made,
            drained: false,
            #[cfg(test)]
            left: u32::MAX,
        })
    }

    /// Decodes the bytes of one picture (Annex B), which shows at `pts` (s). `each` gets the
    /// pictures finished by now, if any, with their times, until it breaks off. OpenH264
    /// leaves out one that can't be decoded, and has no errors.
    pub fn send<B>(&mut self, picture: &[u8], pts: f64, each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> anyhow::Result<ControlFlow<B>> {
        self.go_on(Some((picture, pts)), each)
    }

    /// The stream ends here: `each` gets the pictures still held back, as from
    /// [`Self::send`]. Nothing can be sent after this.
    pub fn drain<B>(&mut self, each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> anyhow::Result<ControlFlow<B>> {
        self.drained = true;
        self.go_on(None, each)
    }

    pub fn drained(&self) -> bool {
        self.drained
    }

    /// With the next picture's bytes and time, or none to come.
    fn go_on<B>(&mut self, next: Option<(&[u8], f64)>, mut each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> anyhow::Result<ControlFlow<B>> {
        #[cfg(test)]
        let mut failed = false;
        #[cfg(test)]
        let mut each = |picture: Planes<'_>, pts: f64| {
            failed |= self.left == 0;
            if failed {
                return ControlFlow::Continue(());
            }
            self.left -= 1;
            each(picture, pts)
        };
        let flow = match &mut self.made {
            #[cfg(windows)]
            Made::Windows(decoder) => decoder.go_on(next, &mut each)?,
            Made::OpenH264(decoder) => decoder.go_on(next, &mut each),
        };
        #[cfg(test)]
        anyhow::ensure!(!failed, "made to fail");
        Ok(flow)
    }
}

struct OpenH264 {
    decoder: openh264::decoder::Decoder,
    /// The times of the pictures that haven't come out.
    pending: BinaryHeap<Pts>,
}

impl OpenH264 {
    fn new(params: &[u8]) -> anyhow::Result<Self> {
        // YouTube's H.264 has B-frames: flushing after every sample runs the decoder out of
        // picture buffers within a few frames.
        let config = DecoderConfig::new().flush_after_decode(Flush::NoFlush);
        let mut decoder = openh264::decoder::Decoder::with_api_config(OpenH264API::from_source(), config)?;
        for nal in openh264::nal_units(params) {
            decoder.decode(nal)?;
        }
        Ok(Self { decoder, pending: BinaryHeap::new() })
    }

    fn go_on<B>(&mut self, next: Option<(&[u8], f64)>, mut each: impl FnMut(Planes<'_>, f64) -> ControlFlow<B>) -> ControlFlow<B> {
        let ready = match next {
            Some((picture, pts)) => {
                self.pending.push(Pts(pts));
                self.decoder.decode(picture).ok().flatten().into_iter().collect()
            }
            None => self.decoder.flush_remaining().unwrap_or_default(),
        };
        for yuv in ready {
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
