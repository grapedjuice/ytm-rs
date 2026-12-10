//! Bars for Automix: where a song's downbeats fall, from the Beat This! model (run on the
//! CPU, with no system libraries). The model files are fetched on first use, like Node.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use beat_this::{BeatThis, RtenRuntime};
use sha2::{Digest, Sha256};

/// Which beat model: the small one is a tenth the size and a little less sure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Large,
}

impl Size {
    pub const ALL: [Size; 2] = [Size::Small, Size::Large];

    fn beat_model(self) -> File {
        match self {
            Size::Small => File {
                name: "beat_this_small.onnx",
                url: "https://raw.githubusercontent.com/danigb/beat-this-rs/1ae768e78f1ad83b0ed3886241dc29ffde853c40/models/beat_this_small.onnx",
                sha256: "a5f8d39d989f31859454ba27afe61c5317ca95e4d9373e6853e5361b8937172f",
            },
            Size::Large => File {
                name: "beat_this.onnx",
                url: "https://github.com/danigb/beat-this-rs/releases/download/model-large/beat_this.onnx",
                sha256: "5f810debe53459b559127fb55bbad40035bb47cc567b20e501670f968c770f02",
            },
        }
    }
}

struct File {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
}

/// The log-mel front end, shared by both sizes.
const MEL: File = File {
    name: "mel_spectrogram.onnx",
    url: "https://raw.githubusercontent.com/danigb/beat-this-rs/1ae768e78f1ad83b0ed3886241dc29ffde853c40/models/mel_spectrogram.onnx",
    sha256: "fdd59e65c515331308e4c8841edf99972deca646bdf6197744c2a5b7755e3de9",
};

static LARGE: AtomicBool = AtomicBool::new(false);
/// Where the model files are kept, known once the fetch has been asked for.
static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static FETCHING: AtomicBool = AtomicBool::new(false);
/// Runs this app as the helper that analyzes a song (`child_main`).
pub const FLAG: &str = "--measure-bars";

pub fn set_size(size: Size) {
    LARGE.store(size == Size::Large, Ordering::Relaxed);
}

fn size() -> Size {
    if LARGE.load(Ordering::Relaxed) { Size::Large } else { Size::Small }
}

fn path(data_dir: &Path, f: &File) -> PathBuf {
    data_dir.join("beat-this").join(f.name)
}

/// Fetches the model files that aren't here yet, in the background. A failure is only
/// logged: Automix goes on without bars, and the next change of setting tries again.
pub fn fetch_later(backend: &crate::backend::Backend) {
    let data_dir = backend.data_dir();
    let _ = DIR.set(data_dir.to_owned());
    let size = size();
    let missing: Vec<File> = [MEL, size.beat_model()].into_iter().filter(|f| !path(data_dir, f).is_file()).collect();
    if missing.is_empty() || FETCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let (http, data_dir) = (backend.http(), data_dir.to_owned());
    // The caller is the UI's thread: no runtime of its own.
    backend.spawn(async move {
        for f in &missing {
            if let Err(e) = fetch(&http, &data_dir, f).await {
                log::warn!("beat-this: couldn't fetch {}: {e:#}", f.name);
                break;
            }
            log::info!("beat-this: {} ready", f.name);
        }
        FETCHING.store(false, Ordering::SeqCst);
    });
}

async fn fetch(http: &reqwest::Client, data_dir: &Path, f: &File) -> anyhow::Result<()> {
    // Slow connections included: the large model is 83 MB.
    let bytes = http.get(f.url).timeout(Duration::from_secs(900)).send().await?.error_for_status()?.bytes().await?;
    let got = format!("{:x}", Sha256::digest(&bytes));
    anyhow::ensure!(got == f.sha256, "{}'s SHA-256 is {got}, not {}", f.name, f.sha256);
    let dest = path(data_dir, f);
    std::fs::create_dir_all(dest.parent().unwrap_or(data_dir))?;
    let tmp = dest.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, &dest)?;
    Ok(())
}

/// A steady 4/4 grid: tempo, and where a downbeat falls (seconds into the audio analyzed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    pub bpm: f64,
    pub offset: f64,
}

impl Bars {
    /// How far (in beats, 0 to 0.5) this grid's beats fall from `g`'s, if their tempos are
    /// in step (half or double time counts), else None. The small model can lock onto the
    /// off-beats of a busy hi-hat: half a beat off.
    pub fn beats_off(&self, g: &super::beat::Grid) -> Option<f64> {
        if (super::beat::fold(g.bpm() / self.bpm) - 1.0).abs() > 0.03 {
            return None;
        }
        let x = ((self.offset - g.anchor) / g.period).rem_euclid(1.0);
        Some(x.min(1.0 - x))
    }

    /// Its beats are on `g`'s, within a fifth of a beat.
    pub fn agrees_with(&self, g: &super::beat::Grid) -> bool {
        self.beats_off(g).is_some_and(|off| off < 0.2)
    }
}

/// Bars of `mono` (any rate), or `None` while the model files aren't here, or when too few
/// beats are found. Takes seconds on a slow CPU: not for the audio thread. Done by a helper
/// process (this app, started with `FLAG`) that exits after: the model's working memory, half
/// a gigabyte the allocator would keep, goes with it.
pub fn measure(mono: &[f32], rate: u32) -> Option<Bars> {
    use std::io::Write;
    let data_dir = DIR.get()?;
    let size = size();
    if !path(data_dir, &MEL).is_file() || !path(data_dir, &size.beat_model()).is_file() {
        return None;
    }
    let run = || -> std::io::Result<std::process::Output> {
        let mut child = std::process::Command::new(std::env::current_exe()?)
            .arg(FLAG)
            .arg(data_dir)
            .arg(if size == Size::Large { "large" } else { "small" })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        // All of it before the helper answers: it reads to the end first.
        let mut input = Vec::with_capacity(4 + mono.len() * 4);
        input.extend(rate.to_le_bytes());
        input.extend(mono.iter().flat_map(|s| s.to_le_bytes()));
        child.stdin.take().expect("piped").write_all(&input)?;
        child.wait_with_output()
    };
    match run() {
        Ok(out) => parse_answer(&String::from_utf8_lossy(&out.stdout)),
        Err(e) => {
            log::warn!("beat-this: couldn't run the helper: {e}");
            None
        }
    }
}

/// The helper's answer, "bpm offset"; anything else is no bars.
fn parse_answer(text: &str) -> Option<Bars> {
    let mut it = text.split_whitespace().map(str::parse::<f64>);
    let (Some(Ok(bpm)), Some(Ok(offset))) = (it.next(), it.next()) else { return None };
    (bpm.is_finite() && bpm > 0.0 && offset.is_finite()).then_some(Bars { bpm, offset })
}

/// The helper (`FLAG`): the sample rate and the samples on stdin, little-endian (a u32, then
/// f32s), and "bpm offset" on stdout when there are bars.
pub fn child_main(data_dir: PathBuf, size: Option<std::ffi::OsString>) {
    use std::io::Read;
    let size = if size.is_some_and(|s| s == "large") { Size::Large } else { Size::Small };
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() || input.len() < 4 {
        return;
    }
    let rate = u32::from_le_bytes([input[0], input[1], input[2], input[3]]);
    let mono: Vec<f32> = input[4..].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    if let Some(b) = analyze(&data_dir, size, &mono, rate) {
        println!("{} {}", b.bpm, b.offset);
    }
}

/// `measure`, in this process.
fn analyze(data_dir: &Path, size: Size, mono: &[f32], rate: u32) -> Option<Bars> {
    let mut tracker = match BeatThis::new(&RtenRuntime, &path(data_dir, &MEL), &path(data_dir, &size.beat_model())) {
        Ok(t) => t,
        Err(e) => {
            log::warn!("beat-this: couldn't load the model: {e:#}");
            return None;
        }
    };
    match tracker.analyze_audio(mono, rate) {
        Ok(a) => {
            let (beats, downs): (Vec<f64>, Vec<f64>) = (a.beats.iter().map(|&t| f64::from(t)).collect(), a.downbeats.iter().map(|&t| f64::from(t)).collect());
            fit_grid(&beats, &downs)
        }
        Err(e) => {
            log::warn!("beat-this: {e:#}");
            None
        }
    }
}

/// A constant-tempo grid through `beats` (least squares), a downbeat at its `offset`.
/// Assumes a steady tempo, as produced music has.
pub fn fit_grid(beats: &[f64], downbeats: &[f64]) -> Option<Bars> {
    if beats.len() < 8 {
        return None;
    }
    // The period from the median 16-beat span: single intervals are quantized to 20 ms frames.
    let n = 16.min(beats.len() - 1);
    let mut spans: Vec<f64> = (n..beats.len()).map(|i| (beats[i] - beats[i - n]) / n as f64).collect();
    spans.sort_by(f64::total_cmp);
    let p0 = spans[spans.len() / 2];
    // Number the beats by stepping from the last accepted one (2+ steps are skipped beats or a
    // breakdown); a beat off the grid, like a detected off-beat, is dropped so it can't shift
    // the count of every later one.
    let number = |start: usize| {
        let (mut k, mut t) = (vec![0.0f64], vec![beats[start]]);
        for &b in &beats[start + 1..] {
            let x = (b - t[t.len() - 1]) / p0;
            let step = x.round();
            if step == 0.0 || (x - step).abs() > 0.25 {
                continue;
            }
            k.push(k[k.len() - 1] + step);
            t.push(b);
        }
        (k, t)
    };
    // A few starting beats, in case the first is itself off the grid.
    let (k, t) = (0..3.min(beats.len())).map(number).reduce(|a, b| if b.0.len() > a.0.len() { b } else { a })?;
    let len = k.len() as f64;
    let (mk, mt) = (k.iter().sum::<f64>() / len, t.iter().sum::<f64>() / len);
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (k, t) in k.iter().zip(&t) {
        sxy += (k - mk) * (t - mt);
        sxx += (k - mk).powi(2);
    }
    let period = sxy / sxx;
    if !period.is_finite() || period <= 0.0 {
        return None;
    }
    let a = mt - period * mk;
    let first = downbeats.first().copied().unwrap_or(beats[0]);
    Some(Bars { bpm: 60.0 / period, offset: (a + period * ((first - a) / period).round()).max(0.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_through_gaps_half_frames_and_off_beats() {
        let (period, first) = (60.0 / 128.0, 0.37);
        let mut seed = 12345u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(seed >> 8) / f64::from(1u32 << 24)
        };
        let mut beats = vec![];
        let mut k = 0;
        while first + f64::from(k) * period < 240.0 {
            let skip = k == 7 || k == 200 || (300..332).contains(&k); // missed beats, an 8-bar breakdown
            if !skip {
                let frame = (first + f64::from(k) * period) * 50.0 + (rand() - 0.5) * 0.6;
                beats.push(if k % 5 == 0 { (frame * 2.0).round() / 2.0 } else { frame.round() } / 50.0);
            }
            k += 1;
        }
        let downbeat = beats[0];
        // Spurious off-beats, one before the first real beat.
        beats.extend([first - 0.5 * period, first + 100.5 * period]);
        beats.sort_by(f64::total_cmp);
        let g = fit_grid(&beats, &[downbeat]).unwrap();
        assert!((g.bpm - 128.0).abs() < 0.01, "bpm {}", g.bpm);
        assert!((g.offset - first).abs() < 0.01, "offset {}", g.offset);
    }

    #[test]
    fn too_few_beats_make_no_grid() {
        assert_eq!(fit_grid(&[0.0, 0.5, 1.0], &[]), None);
    }

    #[test]
    fn the_offset_is_the_grid_beat_nearest_the_first_downbeat() {
        let beats: Vec<f64> = (0..40).map(|k| 1.0 + f64::from(k) * 0.5).collect();
        let g = fit_grid(&beats, &[3.02]).unwrap();
        assert!((g.bpm - 120.0).abs() < 1e-6 && (g.offset - 3.0).abs() < 1e-6);
    }

    #[test]
    fn bars_on_the_classic_beats_agree_and_half_a_beat_off_do_not() {
        use super::super::beat::Grid;
        let grid = Grid { anchor: 0.3, period: 0.5, strength: 5.0 };
        let on = Bars { bpm: 120.0, offset: 0.3 + 8.0 * 0.5 };
        let half_off = Bars { bpm: 120.0, offset: 0.3 + 8.0 * 0.5 + 0.25 };
        let near = Bars { bpm: 120.0, offset: 0.3 + 0.05 };
        assert!(on.agrees_with(&grid) && near.agrees_with(&grid));
        assert!((half_off.beats_off(&grid).unwrap() - 0.5).abs() < 1e-9 && !half_off.agrees_with(&grid));
        // At double time the beats still line up; a different tempo is no evidence either way.
        let double = Bars { bpm: 240.0, offset: 0.3 };
        assert!(double.agrees_with(&grid));
        assert_eq!(Bars { bpm: 90.0, offset: 0.3 }.beats_off(&grid), None);
    }

    #[test]
    fn the_helpers_answer_is_read_back() {
        assert_eq!(parse_answer("128.0009 0.5123\n"), Some(Bars { bpm: 128.0009, offset: 0.5123 }));
        assert_eq!(parse_answer(""), None);
        assert_eq!(parse_answer("NaN 1"), None);
        assert_eq!(parse_answer("garbage"), None);
    }

    #[test]
    fn the_files_are_named_and_hashed() {
        for f in [MEL, Size::Small.beat_model(), Size::Large.beat_model()] {
            assert!(f.url.ends_with(f.name) && f.sha256.len() == 64, "{}", f.name);
        }
    }

    /// Needs the model files fetched: `YTM_BEAT_DIR` is a data dir with `beat-this/` in it.
    #[test]
    #[ignore = "needs the model files"]
    fn the_model_finds_the_bars_of_a_drum_loop() {
        let dir = PathBuf::from(std::env::var("YTM_BEAT_DIR").expect("YTM_BEAT_DIR"));
        let rate = 22050u32;
        let (bpm, first) = (120.0f64, 0.8f64);
        let mut x = vec![0.0f32; rate as usize * 60];
        let mut hit = |at: f64, hz: f64, len: f64, gain: f32| {
            for i in 0..(len * f64::from(rate)) as usize {
                let j = (at * f64::from(rate)) as usize + i;
                let t = i as f64 / f64::from(rate);
                if let Some(s) = x.get_mut(j) {
                    *s += gain * ((t * hz * std::f64::consts::TAU).sin() * (-t * 30.0).exp()) as f32;
                }
            }
        };
        for k in 0..110 {
            let at = first + f64::from(k) * 60.0 / bpm;
            hit(at, if k % 4 == 0 { 55.0 } else { 70.0 }, 0.25, if k % 4 == 0 { 1.0 } else { 0.6 }); // kick, loudest on the one
            if k % 2 == 1 {
                hit(at, 220.0, 0.15, 0.5);
            }
        }
        for size in Size::ALL {
            set_size(size);
            let t = std::time::Instant::now();
            let g = analyze(&dir, size, &x, rate).expect("a grid");
            eprintln!("{size:?}: {g:?} in {:?}", t.elapsed());
            assert!((g.bpm - bpm).abs() < 0.5, "{size:?} bpm {}", g.bpm);
            let bar = 240.0 / bpm;
            let off = (g.offset - first).rem_euclid(bar);
            assert!(off.min(bar - off) < 0.05, "{size:?} offset {}", g.offset);
        }
    }
}
