//! Local Beat This! and Open-Unmix inference + peak picking / vocal envelope extraction.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rten::{Model, ModelOptions, NodeId, ValueView};

use super::features::{
    self, AnalysisAudio, BEAT_FPS, BEAT_N_MELS, UMX_FPS, UMX_N_BINS,
};
use super::models;

const BT_CHUNK: usize = 1500;
const BT_BORDER: usize = 6;
const BT_STRIDE: usize = BT_CHUNK - 2 * BT_BORDER;

const UMX_CHUNK: usize = 430;
const UMX_HALO: usize = 86;

/// Unload mmap-backed ONNX sessions once idle for this long to keep playback memory light.
pub const IDLE_UNLOAD: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct TrackAnalysis {
    pub window_start_sec: f64,
    pub window_end_sec: f64,
    pub track_duration_sec: f64,
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
    pub bpm: Option<f64>,
    pub beat_confidence: f64,
    pub beats_per_bar: u32,
    pub rms_50hz: Vec<f32>,
    pub bass_50hz: Vec<f32>,
    pub vocal_activity: Vec<f32>,
}

impl TrackAnalysis {
    pub fn vocal_at(&self, song_sec: f64) -> f32 {
        sample_envelope(&self.vocal_activity, self.window_start_sec, UMX_FPS, song_sec)
    }

    pub fn mean_vocal_in(&self, from_sec: f64, to_sec: f64) -> f32 {
        mean_in(&self.vocal_activity, self.window_start_sec, UMX_FPS, from_sec, to_sec)
    }

    pub fn mean_rms_in(&self, from_sec: f64, to_sec: f64) -> f32 {
        mean_in(&self.rms_50hz, self.window_start_sec, BEAT_FPS, from_sec, to_sec)
    }

    pub fn mean_bass_in(&self, from_sec: f64, to_sec: f64) -> f32 {
        mean_in(&self.bass_50hz, self.window_start_sec, BEAT_FPS, from_sec, to_sec)
    }

    /// Reference loud level (90th percentile of RMS in this analysis window).
    pub fn rms_p90(&self) -> f32 {
        percentile(&self.rms_50hz, 0.90)
    }

    /// Earliest position in this window with audible music (`>= 4%` of p90 RMS).
    pub fn audible_start(&self) -> f64 {
        let thresh = (self.rms_p90() * 0.04).max(1e-4);
        if let Some(idx) = self.rms_50hz.iter().position(|&v| v >= thresh) {
            self.window_start_sec + idx as f64 / BEAT_FPS
        } else {
            self.window_start_sec
        }
    }

    /// Latest position in this window before trailing digital/outro silence (`>= 3%` of p90 RMS).
    pub fn audible_end(&self) -> f64 {
        let thresh = (self.rms_p90() * 0.03).max(1e-4);
        if let Some(idx) = self.rms_50hz.iter().rposition(|&v| v >= thresh) {
            (self.window_start_sec + (idx + 1) as f64 / BEAT_FPS).min(self.window_end_sec)
        } else {
            self.window_end_sec
        }
    }
}

struct Session {
    model: Model,
    input_id: NodeId,
    output_ids: Vec<NodeId>,
}

impl Session {
    fn load(path: &Path, input_name: &str, output_names: &[&str]) -> anyhow::Result<Self> {
        let opts = ModelOptions::with_all_ops();
        let model = match unsafe { opts.load_mmap(path) } {
            Ok(m) => m,
            Err(_) => opts.load_file(path)?,
        };
        let input_id = model
            .input_ids()
            .iter()
            .copied()
            .find(|&id| {
                model
                    .node_info(id)
                    .and_then(|i| i.name())
                    .is_some_and(|n| n == input_name)
            })
            .or_else(|| model.input_ids().first().copied())
            .ok_or_else(|| anyhow::anyhow!("model {:?} has no inputs", path.file_name()))?;
        let mut output_ids = Vec::with_capacity(output_names.len());
        for (idx, wanted) in output_names.iter().enumerate() {
            let id = model
                .output_ids()
                .iter()
                .copied()
                .find(|&id| {
                    model
                        .node_info(id)
                        .and_then(|i| i.name())
                        .is_some_and(|n| n == *wanted)
                })
                .or_else(|| model.output_ids().get(idx).copied())
                .ok_or_else(|| {
                    anyhow::anyhow!("model {:?} missing output {wanted}", path.file_name())
                })?;
            output_ids.push(id);
        }
        Ok(Self {
            model,
            input_id,
            output_ids,
        })
    }
}

struct LoadedModels {
    beat: Session,
    vocal: Session,
    last_used: Instant,
}

/// Manages mmap-backed ONNX models on demand and releases them after inactivity.
#[derive(Default)]
pub struct InferenceEngine {
    inner: Mutex<Option<LoadedModels>>,
}

impl InferenceEngine {
    pub fn unload_if_idle(&self) {
        let mut guard = self.inner.lock().unwrap();
        if let Some(m) = guard.as_ref()
            && m.last_used.elapsed() >= IDLE_UNLOAD
        {
            *guard = None;
            log::debug!("automix: unloaded idle ONNX sessions");
        }
    }

    pub fn unload_now(&self) {
        *self.inner.lock().unwrap() = None;
    }

    pub fn analyze(&self, data_dir: &Path, audio: &AnalysisAudio) -> anyhow::Result<TrackAnalysis> {
        let window_dur = audio.duration_sec();
        let mono_22 = features::to_mono_22050(&audio.stereo, audio.sample_rate);
        let mel = features::compute_beat_this_logmel(&mono_22);
        drop(mono_22);

        let stereo_44 = features::to_stereo_44100(&audio.stereo, audio.sample_rate);

        let mut guard = self.inner.lock().unwrap();
        if guard.is_none() {
            let beat_path = models::beat_model_path(data_dir);
            let vocal_path = models::vocal_model_path(data_dir);
            let beat = Session::load(&beat_path, "mel", &["beat_logits", "downbeat_logits"])?;
            let vocal = Session::load(&vocal_path, "magnitude", &["vocals_magnitude"])?;
            *guard = Some(LoadedModels {
                beat,
                vocal,
                last_used: Instant::now(),
            });
        }
        let loaded = guard.as_mut().unwrap();
        loaded.last_used = Instant::now();

        let (beats, downbeats) = run_beat_this(&loaded.beat, &mel, audio.start_sec)?;
        let (bpm, beat_confidence) = estimate_bpm_and_confidence(&beats);
        let beats_per_bar = infer_beats_per_bar(&beats, &downbeats);
        let vocal_activity = run_vocal_tracking(&loaded.vocal, &stereo_44)?;
        loaded.last_used = Instant::now();

        Ok(TrackAnalysis {
            window_start_sec: audio.start_sec,
            window_end_sec: audio.start_sec + window_dur,
            track_duration_sec: audio.track_duration_sec.max(audio.start_sec + window_dur),
            beats,
            downbeats,
            bpm,
            beat_confidence,
            beats_per_bar,
            rms_50hz: mel.rms_50hz,
            bass_50hz: mel.bass_50hz,
            vocal_activity,
        })
    }
}

fn run_beat_this(
    session: &Session,
    mel: &features::MelFeatures,
    offset_sec: f64,
) -> anyhow::Result<(Vec<f64>, Vec<f64>)> {
    if mel.frames == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let full_time = mel.frames;
    let starts = generate_bt_starts(full_time);
    let mut beat_logits = vec![-1000.0f32; full_time];
    let mut downbeat_logits = vec![-1000.0f32; full_time];

    // Iterate backwards so earlier overlapping segments take priority ("keep_first" merge).
    for &start in starts.iter().rev() {
        let (chunk_time, chunk_data) = extract_bt_chunk(mel, start);
        let view = ValueView::from_shape(&[1, chunk_time, BEAT_N_MELS], &chunk_data)
            .map_err(|e| anyhow::anyhow!("beat_this tensor view failed: {e}"))?;
        let outputs = session
            .model
            .run(vec![(session.input_id, view.into())], &session.output_ids, None)?;
        let beat_tensor = outputs[0]
            .as_tensor_view::<f32>()
            .ok_or_else(|| anyhow::anyhow!("beat output is not f32"))?;
        let downbeat_tensor = outputs[1]
            .as_tensor_view::<f32>()
            .ok_or_else(|| anyhow::anyhow!("downbeat output is not f32"))?;
        let beat_slice = beat_tensor.data().unwrap_or(&[]);
        let downbeat_slice = downbeat_tensor.data().unwrap_or(&[]);
        if chunk_time <= 2 * BT_BORDER || beat_slice.len() < chunk_time || downbeat_slice.len() < chunk_time {
            continue;
        }
        let valid_beat = &beat_slice[BT_BORDER..chunk_time - BT_BORDER];
        let valid_down = &downbeat_slice[BT_BORDER..chunk_time - BT_BORDER];
        let write_start = (start + BT_BORDER as i32) as usize;
        for (i, (&b, &d)) in valid_beat.iter().zip(valid_down.iter()).enumerate() {
            let dst = write_start + i;
            if dst < full_time {
                beat_logits[dst] = b;
                downbeat_logits[dst] = d;
            }
        }
    }

    let beat_frames = pick_peaks(&beat_logits);
    let downbeat_frames = pick_peaks(&downbeat_logits);
    let beats: Vec<f64> = beat_frames
        .into_iter()
        .map(|f| offset_sec + f as f64 / BEAT_FPS)
        .collect();
    let mut downbeats: Vec<f64> = downbeat_frames
        .into_iter()
        .map(|f| offset_sec + f as f64 / BEAT_FPS)
        .collect();
    snap_downbeats_to_beats(&beats, &mut downbeats);
    Ok((beats, downbeats))
}

fn generate_bt_starts(full_time: usize) -> Vec<i32> {
    let mut starts = Vec::new();
    let mut pos = -(BT_BORDER as i32);
    let limit = full_time as i32 - BT_BORDER as i32;
    while pos < limit {
        starts.push(pos);
        pos += BT_STRIDE as i32;
    }
    if full_time > BT_STRIDE
        && let Some(last) = starts.last_mut()
    {
        *last = full_time as i32 - (BT_CHUNK as i32 - BT_BORDER as i32);
    }
    starts
}

fn extract_bt_chunk(mel: &features::MelFeatures, start: i32) -> (usize, Vec<f32>) {
    let full_time = mel.frames;
    let actual_start = start.max(0) as usize;
    let actual_end = ((start + BT_CHUNK as i32) as usize).min(full_time);
    let pad_left = (-start).max(0) as usize;
    let n_frames = actual_end.saturating_sub(actual_start);
    let pad_right =
        0.max((start + BT_CHUNK as i32 - full_time as i32).min(BT_BORDER as i32)) as usize;
    let chunk_time = pad_left + n_frames + pad_right;
    let mut data = vec![0.0f32; chunk_time * BEAT_N_MELS];
    for t in actual_start..actual_end {
        let src = t * BEAT_N_MELS;
        let dst = (pad_left + (t - actual_start)) * BEAT_N_MELS;
        data[dst..dst + BEAT_N_MELS].copy_from_slice(&mel.mel[src..src + BEAT_N_MELS]);
    }
    (chunk_time, data)
}

/// 7-frame centered max-pool peak picking matching Beat This! `"minimal"` post-processing.
fn pick_peaks(logits: &[f32]) -> Vec<f32> {
    let n = logits.len();
    if n == 0 {
        return Vec::new();
    }
    let mut raw = Vec::new();
    for (i, &val) in logits.iter().enumerate() {
        if val <= 0.0 {
            continue;
        }
        let lo = i.saturating_sub(3);
        let hi = (i + 3).min(n - 1);
        let mut local_max = f32::NEG_INFINITY;
        for &v in &logits[lo..=hi] {
            if v > local_max {
                local_max = v;
            }
        }
        if (val - local_max).abs() <= f32::EPSILON {
            raw.push(i);
        }
    }
    deduplicate_peaks(&raw)
}

fn deduplicate_peaks(indices: &[usize]) -> Vec<f32> {
    if indices.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(indices.len());
    let mut acc = indices[0] as f32;
    let mut count = 1.0f32;
    for &idx in &indices[1..] {
        let cur = acc / count;
        if (idx as f32 - cur) <= 1.0 {
            acc += idx as f32;
            count += 1.0;
        } else {
            out.push(cur);
            acc = idx as f32;
            count = 1.0;
        }
    }
    out.push(acc / count);
    out
}

fn snap_downbeats_to_beats(beats: &[f64], downbeats: &mut Vec<f64>) {
    if beats.is_empty() || downbeats.is_empty() {
        return;
    }
    for db in downbeats.iter_mut() {
        let pos = beats.partition_point(|&b| b < *db);
        let best = match (pos.checked_sub(1), beats.get(pos).copied()) {
            (Some(lo), Some(hi)) => {
                if (*db - beats[lo]).abs() <= (hi - *db).abs() {
                    beats[lo]
                } else {
                    hi
                }
            }
            (Some(lo), None) => beats[lo],
            (None, Some(hi)) => hi,
            (None, None) => *db,
        };
        *db = best;
    }
    downbeats.sort_by(|a, b| a.total_cmp(b));
    downbeats.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
}

pub(super) fn estimate_bpm_and_confidence(beats: &[f64]) -> (Option<f64>, f64) {
    if beats.len() < 4 {
        return (None, 0.0);
    }
    let mut ibis: Vec<f64> = beats
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|&dt| (0.25..=1.60).contains(&dt))
        .collect();
    if ibis.len() < 3 {
        return (None, 0.0);
    }
    ibis.sort_by(|a, b| a.total_cmp(b));
    let median = ibis[ibis.len() / 2];
    let inliers: Vec<f64> = ibis
        .iter()
        .copied()
        .filter(|&dt| (dt - median).abs() <= median * 0.10)
        .collect();
    let ratio = inliers.len() as f64 / ibis.len() as f64;
    if inliers.is_empty() {
        return (None, 0.0);
    }
    let mean_inlier = inliers.iter().sum::<f64>() / inliers.len() as f64;
    let bpm = (60.0 / mean_inlier).clamp(35.0, 240.0);
    let coverage = (beats.len() as f64 / 12.0).min(1.0);
    let conf = (ratio * coverage).clamp(0.0, 1.0);
    (Some(bpm), conf)
}

pub(super) fn infer_beats_per_bar(beats: &[f64], downbeats: &[f64]) -> u32 {
    if beats.len() < 4 || downbeats.len() < 2 {
        return 4;
    }
    let mut counts = Vec::new();
    for pair in downbeats.windows(2) {
        let c = beats
            .iter()
            .filter(|&&b| b >= pair[0] - 0.02 && b < pair[1] - 0.02)
            .count();
        if (2..=6).contains(&c) {
            counts.push(c as u32);
        }
    }
    if counts.is_empty() {
        return 4;
    }
    counts.sort_unstable();
    counts[counts.len() / 2]
}

fn run_vocal_tracking(session: &Session, stereo_44100: &[f32]) -> anyhow::Result<Vec<f32>> {
    let total_frames = features::umx_frame_count(stereo_44100);
    if total_frames == 0 {
        return Ok(Vec::new());
    }
    let mut voc_energy = vec![0.0f32; total_frames];
    let mut mix_energy = vec![0.0f32; total_frames];

    // Vocal frequency range in 4096-pt 44.1 kHz FFT (~150 Hz to ~8000 Hz -> bins 14..744).
    const VOCAL_BIN_LO: usize = 14;
    const VOCAL_BIN_HI: usize = 744;

    let mut frame_pos = 0usize;
    while frame_pos < total_frames {
        let win_start = frame_pos.saturating_sub(UMX_HALO);
        let owned_end = (frame_pos + UMX_CHUNK).min(total_frames);
        let win_end = (owned_end + UMX_HALO).min(total_frames);
        let chunk_frames = win_end - win_start;
        let mag = features::compute_umx_chunk(stereo_44100, win_start, win_end);
        let view = ValueView::from_shape(&[1, 2, UMX_N_BINS, chunk_frames], &mag)
            .map_err(|e| anyhow::anyhow!("open-unmix tensor view failed: {e}"))?;
        let outputs = session
            .model
            .run(vec![(session.input_id, view.into())], &session.output_ids, None)?;
        let voc_tensor = outputs[0]
            .as_tensor_view::<f32>()
            .ok_or_else(|| anyhow::anyhow!("open-unmix output is not f32"))?;
        let voc = voc_tensor.data().unwrap_or(&[]);
        if voc.len() == mag.len() {
            let ch_stride = UMX_N_BINS * chunk_frames;
            let keep_start = frame_pos - win_start;
            let keep_end = owned_end - win_start;
            for local_t in keep_start..keep_end {
                let global_t = win_start + local_t;
                let mut v_sum = 0.0f32;
                let mut m_sum = 0.0f32;
                for ch in 0..2 {
                    let ch_off = ch * ch_stride;
                    for b in VOCAL_BIN_LO..VOCAL_BIN_HI {
                        let idx = ch_off + b * chunk_frames + local_t;
                        let vv = voc[idx];
                        let mm = mag[idx];
                        v_sum += vv * vv;
                        m_sum += mm * mm;
                    }
                }
                voc_energy[global_t] = v_sum.sqrt();
                mix_energy[global_t] = m_sum.sqrt();
            }
        }
        frame_pos = owned_end;
    }

    Ok(summarize_vocal_curve(&voc_energy, &mix_energy))
}

/// Convert raw frame vocal/mix RMS energies into a smooth `[0.0, 1.0]` vocal activity score.
pub(super) fn summarize_vocal_curve(voc_energy: &[f32], mix_energy: &[f32]) -> Vec<f32> {
    let n = voc_energy.len().min(mix_energy.len());
    if n == 0 {
        return Vec::new();
    }
    let p90_mix = percentile(mix_energy, 0.90).max(1e-6);
    let silence_floor = p90_mix * 0.04;
    let mut raw = vec![0.0f32; n];
    for i in 0..n {
        let mix = mix_energy[i];
        if mix < silence_floor {
            continue;
        }
        let ratio = (voc_energy[i] / (mix + 1e-6)).clamp(0.0, 1.0);
        // Smoothstep from 0.16 (background leakage) to 0.48 (clear foreground vocal).
        let t = ((ratio - 0.16) / 0.32).clamp(0.0, 1.0);
        raw[i] = t * t * (3.0 - 2.0 * t);
    }

    // 7-frame (~160 ms half-width) box smooth + slight hangover dilation prevents chopping phrases.
    const HALF: usize = 7;
    let mut smoothed = vec![0.0f32; n];
    for (i, slot) in smoothed.iter_mut().enumerate() {
        let lo = i.saturating_sub(HALF);
        let hi = (i + HALF).min(n - 1);
        let slice = &raw[lo..=hi];
        let avg = slice.iter().sum::<f32>() / slice.len() as f32;
        let peak = slice.iter().copied().fold(0.0f32, f32::max);
        *slot = (0.65 * avg + 0.35 * peak).clamp(0.0, 1.0);
    }
    smoothed
}

fn sample_envelope(values: &[f32], start_sec: f64, fps: f64, song_sec: f64) -> f32 {
    if values.is_empty() || fps <= 0.0 {
        return 0.0;
    }
    let idx_f = ((song_sec - start_sec) * fps).clamp(0.0, (values.len() - 1) as f64);
    let i0 = idx_f.floor() as usize;
    let i1 = (i0 + 1).min(values.len() - 1);
    let frac = (idx_f - i0 as f64) as f32;
    values[i0] * (1.0 - frac) + values[i1] * frac
}

fn mean_in(values: &[f32], start_sec: f64, fps: f64, from_sec: f64, to_sec: f64) -> f32 {
    if values.is_empty() || to_sec <= from_sec || fps <= 0.0 {
        return 0.0;
    }
    let i0 = (((from_sec - start_sec) * fps).floor().max(0.0) as usize).min(values.len() - 1);
    let i1 = (((to_sec - start_sec) * fps).ceil().max(0.0) as usize).min(values.len());
    if i1 <= i0 {
        return values[i0];
    }
    let slice = &values[i0..i1];
    slice.iter().sum::<f32>() / slice.len() as f32
}

fn percentile(values: &[f32], q: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let idx = (((sorted.len() - 1) as f32) * q.clamp(0.0, 1.0)).round() as usize;
    sorted[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_picker_and_downbeat_snap() {
        let mut beat = vec![-3.0f32; 160];
        let mut down = vec![-3.0f32; 160];
        beat[20] = 2.0;
        beat[45] = 2.5;
        beat[70] = 3.0;
        beat[95] = 2.2;
        down[46] = 1.5;

        let b_frames = pick_peaks(&beat);
        let d_frames = pick_peaks(&down);
        let b_sec: Vec<f64> = b_frames.into_iter().map(|f| f as f64 / 50.0).collect();
        let mut d_sec: Vec<f64> = d_frames.into_iter().map(|f| f as f64 / 50.0).collect();
        snap_downbeats_to_beats(&b_sec, &mut d_sec);
        assert_eq!(b_sec.len(), 4);
        assert_eq!(d_sec, vec![45.0 / 50.0]);
    }

    #[test]
    fn bpm_and_meter_estimation() {
        // 120 BPM = 0.5 s interval, 4/4 downbeats every 2.0 s.
        let beats: Vec<f64> = (0..16).map(|i| 0.5 + i as f64 * 0.5).collect();
        let downbeats: Vec<f64> = (0..4).map(|i| 0.5 + i as f64 * 2.0).collect();
        let (bpm, conf) = estimate_bpm_and_confidence(&beats);
        assert!((bpm.unwrap() - 120.0).abs() < 0.2);
        assert!(conf > 0.9);
        assert_eq!(infer_beats_per_bar(&beats, &downbeats), 4);
    }

    #[test]
    fn vocal_curve_suppresses_quiet_tails_and_highlights_vocals() {
        let mut mix = vec![1.0f32; 100];
        let mut voc = vec![0.05f32; 100];
        // Active vocal chorus in frames 20..50
        for v in &mut voc[20..50] {
            *v = 0.70;
        }
        // Very quiet end tail should not register as vocal even with high relative ratio
        for i in 80..100 {
            mix[i] = 0.01;
            voc[i] = 0.01;
        }
        let curve = summarize_vocal_curve(&voc, &mix);
        assert!(curve[5] < 0.1);
        assert!(curve[35] > 0.8);
        assert!(curve[92] < 0.1);
    }
}
