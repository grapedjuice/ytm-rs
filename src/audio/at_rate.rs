//! The mixer's output at the device's or speaker's own rate, through the filter songs are
//! resampled with. The mixer's rate is set when the app starts, so a device picked later can
//! run at another, and AirPlay and Chromecast take 44.1 kHz. rodio would draw straight lines
//! between samples there: noise over the treble, and what's too high for a slow device folds
//! back down.

use super::tempo::Kernel;

/// Frames played before letting go of them.
const DRAIN: usize = 1024;

pub struct AtRate<S> {
    inner: S,
    rate: rodio::SampleRate,
    /// `None`: `inner` is at that rate already, and goes through as it is.
    filter: Option<Filter>,
}

struct Filter {
    kernel: Kernel,
    /// Frames of `inner`, interleaved, and where in them the next one out is.
    buf: Vec<f32>,
    at: f64,
}

impl<S: rodio::Source> AtRate<S> {
    pub fn new(inner: S, rate: rodio::SampleRate) -> Self {
        let filter = (inner.sample_rate() != rate).then(|| {
            let ratio = inner.sample_rate().get() as f64 / rate.get() as f64;
            let kernel = Kernel::new(ratio);
            let (ch, history) = (inner.channels().get() as usize, kernel.history);
            // All it'll hold, so nothing allocates on the device's thread.
            let mut buf = Vec::with_capacity((2 * history + DRAIN + ratio.ceil() as usize + 2) * ch);
            buf.resize(history * ch, 0.0);
            Filter { kernel, buf, at: history as f64 }
        });
        Self { inner, rate, filter }
    }

    pub fn rate(&self) -> rodio::SampleRate {
        self.rate
    }

    /// The next frame, one sample a channel. Silence where `inner` has none. `inner` is
    /// always read by whole frames.
    pub fn frame(&mut self, out: &mut [f32]) {
        let ch = out.len();
        let Some(f) = &mut self.filter else {
            out.iter_mut().for_each(|s| *s = self.inner.next().unwrap_or(0.0));
            return;
        };
        let need = (f.at as usize + f.kernel.half + 1) * ch;
        while f.buf.len() < need {
            f.buf.push(self.inner.next().unwrap_or(0.0));
        }
        f.kernel.mix(&f.buf, f.at, out);
        f.at += f.kernel.ratio;
        let done = (f.at as usize).saturating_sub(f.kernel.history);
        if done >= DRAIN {
            f.buf.drain(..done * ch);
            f.at -= done as f64;
        }
    }

    pub fn into_inner(self) -> S {
        self.inner
    }
}
