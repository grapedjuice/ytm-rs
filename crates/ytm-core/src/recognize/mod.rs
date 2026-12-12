//! "Recognize song": fingerprint audio, ask Shazam what it is, and let [`crate::CoreEngine`]
//! find it on YouTube Music.
//!
//! The Android app records a short clip from the microphone and passes its PCM here; the
//! pure-Rust parts live in the core so any client can identify a song the same way the
//! desktop app does.

mod shazam;
mod signature;

use std::time::Duration;

pub use shazam::Heard;
use signature::SAMPLE_RATE;

/// Why Shazam couldn't answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The request didn't reach Shazam.
    Offline,
    /// Shazam didn't answer, or answered something unreadable.
    NoAnswer,
    /// Shazam asked to wait this long.
    RateLimited(Duration),
}

/// Fingerprint `samples` (mono, `rate` Hz) and ask Shazam about them.
pub async fn identify(http: &reqwest::Client, samples: &[f32], rate: u32) -> Result<Option<Heard>, Problem> {
    let audio = to_16k(samples, rate);
    let sig = tokio::task::spawn_blocking(move || signature::Signature::from_samples(&audio)).await.map_err(|_| Problem::NoAnswer)?;
    log::info!("recognize: fingerprint with {} peaks", sig.peaks());
    shazam::identify(http, &sig).await
}

/// Mono samples at any rate, at 16 kHz. Band-limited first: the fingerprint's bands stop at
/// 5.5 kHz, and anything above 8 kHz left in would fold down into them.
fn to_16k(samples: &[f32], rate: u32) -> Vec<f32> {
    use rubato::Resampler;
    if rate == 0 || rate == SAMPLE_RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let resampled = rubato::Fft::<f32>::new(rate as usize, SAMPLE_RATE as usize, 1024, 1, rubato::FixedSync::Both).map_err(|e| e.to_string()).and_then(|mut fft| {
        let input = rubato::audioadapter_buffers::direct::InterleavedSlice::new(samples, 1, samples.len()).map_err(|e| e.to_string())?;
        fft.process_all(&input, samples.len(), None).map(|out| out.take_data()).map_err(|e| e.to_string())
    });
    resampled.unwrap_or_else(|e| {
        log::warn!("recognize: resampling {rate} Hz: {e}");
        linear_16k(samples, rate)
    })
}

/// Last resort when the band-limited resampler can't run. It can alias, but a wrong rate is
/// worse than a little noise in the fingerprint's top band.
fn linear_16k(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == 0 || rate == SAMPLE_RATE || samples.len() < 2 {
        return samples.to_vec();
    }
    let ratio = rate as f64 / SAMPLE_RATE as f64;
    let len = ((samples.len() as f64) / ratio).round() as usize;
    (0..len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let a = pos.floor() as usize;
            let b = (a + 1).min(samples.len() - 1);
            let t = (pos - a as f64) as f32;
            samples[a] * (1.0 - t) + samples[b] * t
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_to_16k() {
        let out = to_16k(&vec![0.25; 48_000], 48_000);
        assert!((out.len() as i64 - 16_000).abs() < 10, "{}", out.len());
        assert_eq!(to_16k(&vec![0.5; 100], 16_000).len(), 100);
    }

    #[test]
    fn resampling_leaves_no_alias() {
        let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        // The middle, without the filter's start and end.
        let mid = |s: &[f32]| s[s.len() / 4..s.len() * 3 / 4].to_vec();
        for rate in [22_050u32, 44_100, 44_101, 48_000, 96_000] {
            let tone = |hz: f32| -> Vec<f32> { (0..3 * rate).map(|i| 0.5 * (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin()).collect() };
            let low = tone(1000.0);
            let out = to_16k(&low, rate);
            assert!((out.len() as i64 - 48_000).abs() <= 20, "{rate} Hz: {} samples", out.len());
            let (a, b) = (rms(&mid(&low)), rms(&mid(&out)));
            assert!((b / a - 1.0).abs() < 0.1, "{rate} Hz: 1 kHz kept {b} of {a}");
            // Above what 16 kHz can hold, and still below the input's Nyquist.
            if rate > 24_000 {
                let high = tone(12_000.0);
                let out = to_16k(&high, rate);
                let (a, b) = (rms(&mid(&high)), rms(&mid(&out)));
                assert!(b < a * 0.05, "{rate} Hz: 12 kHz left {b} of {a}");
            }
        }
    }
}
