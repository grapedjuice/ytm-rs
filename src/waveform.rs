//! The shape of the song playing, for the seek bar: how loud each moment of it is, measured
//! from its audio once all of it has downloaded. Nothing more is fetched for it.

use std::sync::Arc;
use std::time::Duration;

use rodio::Source;

use crate::stream::{self, Shared};

/// How many moments a song is cut into: about one for each two pixels of a wide seek bar.
const MOMENTS: usize = 1200;
/// What's measured at a time, until the song's length is known by its audio.
const WINDOW: Duration = Duration::from_millis(50);
/// Not for anything longer (a podcast, an hour's mix): decoding it takes a while, and a
/// moment of it would be too long to show anything.
const LONGEST: Duration = Duration::from_secs(20 * 60);

/// How loud a song is all along (RMS).
#[derive(Clone, Debug, PartialEq)]
pub struct Waveform {
    moments: Vec<f32>,
    /// The length of the audio it was measured from, in seconds.
    secs: f32,
}

impl Waveform {
    /// `windows`: how loud (RMS) each `WINDOW` of the song is, `secs` long in all.
    fn new(windows: &[f32], secs: f32) -> Option<Self> {
        let moments = spread(windows, MOMENTS.min(windows.len()));
        moments.iter().any(|m| *m > 1e-4).then_some(Self { moments, secs })
    }

    /// Whether it was made for a cut of this length (in seconds), and not for another one.
    pub fn fits(&self, secs: f32) -> bool {
        (self.secs - secs).abs() <= 3.0
    }

    /// How tall each of `n` bars is, side by side along the song: 1 for the loudest.
    pub fn bars(&self, n: usize) -> Vec<f32> {
        let mut bars = spread(&self.moments, n);
        let loudest = bars.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
        // Today's masters are loud from end to end: curved, a verse still stands lower than
        // its chorus.
        bars.iter_mut().for_each(|b| *b = (*b / loudest).powf(1.5));
        bars
    }
}

/// `values` as `n` of them over the same length: each the mean of those it takes the place of.
fn spread(values: &[f32], n: usize) -> Vec<f32> {
    let len = values.len();
    if len == 0 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let from = (i * len / n).min(len - 1);
            let to = ((i + 1) * len / n).clamp(from + 1, len);
            values[from..to].iter().sum::<f32>() / (to - from) as f32
        })
        .collect()
}

/// Measures the song in `shared`, all of which is in memory. `None` for one that's silent,
/// longer than `LONGEST`, or no longer kept whole. Takes a moment: not on the UI's thread.
pub fn measure(shared: Arc<Shared>) -> anyhow::Result<Option<Waveform>> {
    // Reading a live stream here would take its sound from the player. It has a shape once
    // it's over and a song like any other.
    anyhow::ensure!(!shared.is_live(), "it's live");
    if !shared.is_complete() || Duration::from_millis(shared.length_ms()) > LONGEST {
        return Ok(None);
    }
    let mut song = stream::decoder_in_memory(shared.clone())?;
    let per_second = song.sample_rate().get() as usize * song.channels().get() as usize;
    let window = (per_second as f32 * WINDOW.as_secs_f32()) as usize;
    let most = (LONGEST.as_secs_f32() / WINDOW.as_secs_f32()) as usize;
    let (mut windows, mut samples) = (Vec::new(), 0);
    loop {
        let (mut sum, mut n) = (0.0, 0);
        for s in song.by_ref().take(window) {
            sum += s * s;
            n += 1;
        }
        if n == 0 {
            break;
        }
        // Stopped partway, which says nothing about the song: measured again another time.
        anyhow::ensure!(!shared.cancelled(), "it stopped playing");
        if windows.len() == most {
            return Ok(None);
        }
        windows.push((sum / n as f32).sqrt());
        samples += n;
    }
    Ok(Waveform::new(&windows, samples as f32 / per_second as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono WAV, `loud(second)` as tall at each second.
    fn wav(secs: u32, loud: impl Fn(f32) -> f32) -> Arc<Shared> {
        let rate = 8_000u32;
        let audio: Vec<u8> = (0..secs * rate)
            .flat_map(|i| {
                let t = i as f32 / rate as f32;
                (((t * 440.0 * std::f32::consts::TAU).sin() * loud(t) * 32_000.0) as i16).to_le_bytes()
            })
            .collect();
        let mut file = Vec::new();
        file.extend(b"RIFF");
        file.extend((36 + audio.len() as u32).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend([1, 0, 1, 0]);
        file.extend(rate.to_le_bytes());
        file.extend((rate * 2).to_le_bytes());
        file.extend([2, 0, 16, 0]);
        file.extend(b"data");
        file.extend((audio.len() as u32).to_le_bytes());
        file.extend(audio);
        Shared::from_bytes(file, u64::from(secs) * 1000, None)
    }

    #[test]
    fn a_quiet_part_stands_lower_than_a_loud_one() {
        let song = measure(wav(8, |t| if (2.0..4.0).contains(&t) { 0.9 } else { 0.3 })).unwrap().unwrap();
        assert!(song.fits(8.0) && !song.fits(20.0));
        let bars = song.bars(8);
        assert_eq!(bars.len(), 8);
        for (second, bar) in bars.iter().enumerate() {
            if (2..4).contains(&second) {
                assert!(*bar > 0.95, "second {second}: {bar}");
            } else {
                assert!((0.1..0.3).contains(bar), "second {second}: {bar}");
            }
        }
    }

    #[test]
    fn opus_is_measured_too() {
        let song = Shared::from_bytes(include_bytes!("testdata/opus.webm").to_vec(), 1_010, None);
        let song = measure(song).unwrap().unwrap();
        assert!(song.fits(1.0));
        assert!(song.bars(10).iter().any(|b| *b > 0.5));
    }

    #[test]
    fn silence_and_long_ones_have_none() {
        assert_eq!(measure(wav(2, |_| 0.0)).unwrap(), None);
        let long = Shared::from_bytes(include_bytes!("testdata/opus.webm").to_vec(), 3_600_000, None);
        assert_eq!(measure(long).unwrap(), None);
    }

    #[test]
    fn a_live_stream_is_asked_again_another_time() {
        assert!(measure(Shared::live(None)).is_err());
    }

    #[test]
    fn more_bars_than_moments_repeat_them() {
        assert_eq!(spread(&[0.0, 1.0], 4), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(spread(&[0.0, 1.0, 1.0, 0.0], 2), [0.5, 0.5]);
        assert!(spread(&[], 3).is_empty());
    }
}
