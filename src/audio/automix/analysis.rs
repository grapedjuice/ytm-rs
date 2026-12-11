//! Local Beat This! and Open-Unmix inference (pure-Rust `rten` with bounded thread pools,
//! plus optional dynamic ONNX Runtime hardware acceleration) and vocal/beat envelope extraction.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ort::environment::Environment;
use ort::ep;
use ort::session::builder::SessionBuilder;
use ort::session::Session as OrtSession;
use ort::value::TensorRef;
use rten::{Model, ModelOptions, NodeId, RunOptions, ThreadPool as RtenPool, ValueView};

use super::features::{
    self, BEAT_FPS, BEAT_N_MELS, CHROMA_BINS, CHROMA_FPS, UMX_FPS, UMX_N_BINS,
    WindowBeatFeatures,
};
use super::models::{self, MixMode, PipelineConfig};

const BT_CHUNK: usize = 1500;
const BT_BORDER: usize = 6;
const BT_STRIDE: usize = BT_CHUNK - 2 * BT_BORDER;

const UMX_RTEN_CHUNK: usize = 430;
const UMX_ORT_CHUNK: usize = 340;
const UMX_HALO: usize = 86;
/// Fixed UMX temporal chunk width on GPU EPs (`86 + 340 + 86 = 512`) to prevent per-shape shader recompilation.
const UMX_ORT_PAD_FRAMES: usize = UMX_ORT_CHUNK + 2 * UMX_HALO;

/// Neutral vocal score assigned to unanalyzed middle gaps in wide `FullDj` / `MidWay` windows
/// so verified instrumental spots win cleanly without scanning multi-minute non-candidate middles.
const UNSCANNED_VOCAL_PRIOR: f32 = 0.25;

/// Unload mmap-backed / GPU ONNX sessions once idle for this long to keep playback memory light.
pub const IDLE_UNLOAD: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowKind {
    Tail,
    Head,
}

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
    pub chroma_5hz: Vec<f32>,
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

    /// Normalized 12-pitch-class tonal profile averaged over `[from_sec .. to_sec]`.
    pub fn mean_chroma_in(&self, from_sec: f64, to_sec: f64) -> [f32; CHROMA_BINS] {
        let mut out = [0.0f32; CHROMA_BINS];
        let total = self.chroma_5hz.len() / CHROMA_BINS;
        if total == 0 || to_sec <= from_sec {
            return out;
        }
        let i0 = (((from_sec - self.window_start_sec) * CHROMA_FPS).floor().max(0.0) as usize)
            .min(total - 1);
        let i1 = (((to_sec - self.window_start_sec) * CHROMA_FPS).ceil().max(0.0) as usize)
            .clamp(i0 + 1, total);
        for frame in self.chroma_5hz[i0 * CHROMA_BINS..i1 * CHROMA_BINS].chunks_exact(CHROMA_BINS) {
            for (dst, &v) in out.iter_mut().zip(frame) {
                *dst += v;
            }
        }
        let norm = out.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 1e-8 {
            for v in &mut out {
                *v /= norm;
            }
        }
        out
    }

    /// Structural phrase-change score `[0.0 .. 1.0]` comparing the 4 bars before vs after `song_sec`.
    pub fn phrase_boundary_strength(&self, song_sec: f64) -> f64 {
        let span = self
            .bpm
            .map(|b| (4.0 * 4.0 * 60.0 / b).clamp(5.0, 10.0))
            .unwrap_or(7.5);
        let p90 = self.rms_p90().max(1e-5) as f64;
        let rms_prev = self.mean_rms_in((song_sec - span).max(self.window_start_sec), song_sec) as f64;
        let rms_next = self.mean_rms_in(song_sec, (song_sec + span).min(self.window_end_sec)) as f64;
        let bass_prev = self.mean_bass_in((song_sec - span).max(self.window_start_sec), song_sec) as f64;
        let bass_next = self.mean_bass_in(song_sec, (song_sec + span).min(self.window_end_sec)) as f64;
        let voc_prev = self.mean_vocal_in((song_sec - span).max(self.window_start_sec), song_sec) as f64;
        let voc_next = self.mean_vocal_in(song_sec, (song_sec + span).min(self.window_end_sec)) as f64;
        let rms_delta = (rms_prev - rms_next).abs() / p90;
        let bass_delta = (bass_prev - bass_next).abs() / p90;
        let voc_delta = (voc_prev - voc_next).abs();
        (rms_delta * 0.65 + bass_delta * 0.55 + voc_delta * 0.50).clamp(0.0, 1.0)
    }

    /// Refined local BPM around `[from_sec .. to_sec]` using sub-frame beat intervals to prevent drift.
    pub fn local_bpm_near(&self, from_sec: f64, to_sec: f64) -> Option<f64> {
        let lo = from_sec - 4.0;
        let hi = to_sec + 4.0;
        let i0 = self.beats.partition_point(|&b| b < lo);
        let i1 = self.beats.partition_point(|&b| b <= hi);
        if i1.saturating_sub(i0) >= 6 {
            let (bpm, conf) = estimate_bpm_and_confidence(&self.beats[i0..i1]);
            if conf >= 0.55 {
                return bpm;
            }
        }
        self.bpm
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

struct RtenSession {
    model: Model,
    input_id: NodeId,
    output_ids: Vec<NodeId>,
}

impl RtenSession {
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

struct LoadedRten {
    beat: RtenSession,
    vocal: RtenSession,
    threads: usize,
    pool: Arc<RtenPool>,
}

struct LoadedOrt {
    beat: OrtSession,
    vocal: OrtSession,
    threads: usize,
    provider: &'static str,
}

enum EngineBackend {
    Rten(Box<LoadedRten>),
    Ort(LoadedOrt),
}

impl EngineBackend {
    fn is_ort(&self) -> bool {
        matches!(self, Self::Ort(_))
    }

    fn matches(&self, use_ort: bool, threads: usize) -> bool {
        match self {
            Self::Rten(r) => !use_ort && r.threads == threads,
            Self::Ort(o) => use_ort && o.threads == threads,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Rten(r) => format!("rten CPU ({}t)", r.threads),
            Self::Ort(o) => format!("{} ({}t)", o.provider, o.threads),
        }
    }
}

struct LoadedModels {
    backend: EngineBackend,
    last_used: Instant,
}

struct OrtEnvHolder {
    lib_path: PathBuf,
    env: Environment,
}

/// Manages local `rten` and optional `ort` sessions, bounded thread pools, and idle unloading.
#[derive(Default)]
pub struct InferenceEngine {
    ort_env: Mutex<Option<OrtEnvHolder>>,
    inner: Mutex<Option<LoadedModels>>,
}

impl InferenceEngine {
    pub fn unload_if_idle(&self) {
        if let Ok(mut guard) = self.inner.try_lock()
            && let Some(m) = guard.as_ref()
            && m.last_used.elapsed() >= IDLE_UNLOAD
        {
            *guard = None;
            log::debug!("automix: unloaded idle ONNX sessions");
        }
    }

    pub fn unload_now(&self) {
        *self.inner.lock().unwrap() = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn analyze_window(
        &self,
        data_dir: &Path,
        shared: &std::sync::Arc<crate::stream::Shared>,
        kind: WindowKind,
        beat_feat: WindowBeatFeatures,
        cfg: PipelineConfig,
        cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<(TrackAnalysis, String)> {
        if cancel() {
            anyhow::bail!("canceled");
        }

        let threads = cfg.effective_threads();
        let pause = cfg.chunk_pause();
        let mut guard = self.inner.lock().unwrap();
        let ort_lib = if cfg.hw_accel {
            models::hw_runtime_lib_path(data_dir)
        } else {
            None
        };
        let want_ort = ort_lib.is_some();

        let needs_reload = guard
            .as_ref()
            .is_none_or(|m| !m.backend.matches(want_ort, threads));
        if needs_reload {
            *guard = None;
            let backend = self.load_backend(data_dir, ort_lib.as_deref(), threads)?;
            *guard = Some(LoadedModels {
                backend,
                last_used: Instant::now(),
            });
        }

        let loaded = guard.as_mut().unwrap();
        loaded.last_used = Instant::now();
        let backend_label = loaded.backend.label();

        let (beats, downbeats) = run_beat_this(
            &mut loaded.backend,
            &beat_feat.mel,
            beat_feat.start_sec,
            pause,
            cancel,
        )?;
        loaded.last_used = Instant::now();

        if cancel() {
            anyhow::bail!("canceled");
        }

        let (bpm, beat_confidence) = estimate_bpm_and_confidence(&beats);
        let beats_per_bar = infer_beats_per_bar(&beats, &downbeats);

        let window_start = beat_feat.start_sec;
        let window_end = beat_feat.start_sec + beat_feat.window_dur_sec;
        let track_dur = beat_feat.track_duration_sec.max(window_end);

        let spans = select_vocal_spans(
            kind,
            window_start,
            window_end,
            track_dur,
            &beat_feat.mel,
            &downbeats,
            cfg.mix_mode,
        );
        // Release heavy Stage-1 mel tensor before allocating Stage-2 stereo segments.
        let WindowBeatFeatures { mel, .. } = beat_feat;
        let features::MelFeatures {
            rms_50hz,
            bass_50hz,
            chroma_5hz,
            ..
        } = mel;

        let vocal_activity = run_vocal_spans(
            &mut loaded.backend,
            shared,
            window_start,
            window_end,
            &spans,
            pause,
            cancel,
        )?;
        loaded.last_used = Instant::now();

        Ok((
            TrackAnalysis {
                window_start_sec: window_start,
                window_end_sec: window_end,
                track_duration_sec: track_dur,
                beats,
                downbeats,
                bpm,
                beat_confidence,
                beats_per_bar,
                rms_50hz,
                bass_50hz,
                chroma_5hz,
                vocal_activity,
            },
            backend_label,
        ))
    }

    fn load_backend(
        &self,
        data_dir: &Path,
        ort_lib: Option<&Path>,
        threads: usize,
    ) -> anyhow::Result<EngineBackend> {
        let beat_path = models::beat_model_path(data_dir);
        let vocal_path = models::vocal_model_path(data_dir);

        if let Some(dll_path) = ort_lib {
            match self.try_load_ort(dll_path, &beat_path, &vocal_path, threads) {
                Ok(ort_backend) => return Ok(EngineBackend::Ort(ort_backend)),
                Err(e) => {
                    log::warn!("automix: ORT load failed ({e}), falling back to rten CPU");
                }
            }
        }

        let beat = RtenSession::load(&beat_path, "mel", &["beat_logits", "downbeat_logits"])?;
        let vocal = RtenSession::load(&vocal_path, "magnitude", &["vocals_magnitude"])?;
        let pool = Arc::new(RtenPool::with_num_threads(threads));
        Ok(EngineBackend::Rten(Box::new(LoadedRten {
            beat,
            vocal,
            threads,
            pool,
        })))
    }

    fn try_load_ort(
        &self,
        dll_path: &Path,
        beat_path: &Path,
        vocal_path: &Path,
        threads: usize,
    ) -> anyhow::Result<LoadedOrt> {
        let mut env_guard = self.ort_env.lock().unwrap();
        let need_init = env_guard
            .as_ref()
            .is_none_or(|h| h.lib_path != dll_path);
        if need_init {
            let env = ort::init_from(dll_path)
                .map_err(|e| anyhow::anyhow!("init ONNX Runtime {dll_path:?}: {e}"))?
                .build()
                .map_err(|e| anyhow::anyhow!("build ONNX Runtime env: {e}"))?;
            *env_guard = Some(OrtEnvHolder {
                lib_path: dll_path.to_path_buf(),
                env,
            });
        }
        let env = &env_guard.as_ref().unwrap().env;
        let (beat, provider_b) = build_ort_session(env, beat_path, threads)?;
        let (vocal, provider_v) = build_ort_session(env, vocal_path, threads)?;
        let provider = if provider_b == provider_v {
            provider_b
        } else {
            "ONNX Runtime"
        };
        Ok(LoadedOrt {
            beat,
            vocal,
            threads,
            provider,
        })
    }
}

fn make_ort_builder(env: &Environment, threads: usize) -> anyhow::Result<SessionBuilder> {
    let b = OrtSession::builder(env)
        .map_err(|e| anyhow::anyhow!("ort builder: {e}"))?
        .with_intra_threads(threads)
        .map_err(|e| anyhow::anyhow!("ort threads: {e}"))?
        .with_inter_threads(1)
        .map_err(|e| anyhow::anyhow!("ort inter-threads: {e}"))?;
    Ok(b)
}

fn build_ort_session(
    env: &Environment,
    model_path: &Path,
    threads: usize,
) -> anyhow::Result<(OrtSession, &'static str)> {
    #[cfg(target_os = "windows")]
    if let Ok(b) = make_ort_builder(env, threads) {
        let dml = (|| -> ort::Result<OrtSession> {
            b.with_parallel_execution(false)?
                .with_memory_pattern(false)?
                .with_execution_providers([ep::DirectML::default().build()])?
                .commit_from_file(model_path)
        })();
        if let Ok(sess) = dml {
            return Ok((sess, "DirectML (GPU)"));
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(b) = make_ort_builder(env, threads) {
        let coreml = (|| -> ort::Result<OrtSession> {
            b.with_execution_providers([ep::CoreML::default().build()])?
                .commit_from_file(model_path)
        })();
        if let Ok(sess) = coreml {
            return Ok((sess, "CoreML"));
        }
    }
    #[cfg(target_os = "linux")]
    if let Ok(b) = make_ort_builder(env, threads) {
        let gpu = (|| -> ort::Result<OrtSession> {
            b.with_execution_providers([
                ep::CUDA::default().build(),
                ep::WebGPU::default().build(),
            ])?
            .commit_from_file(model_path)
        })();
        if let Ok(sess) = gpu {
            return Ok((sess, "GPU (ORT)"));
        }
    }

    let sess = make_ort_builder(env, threads)?
        .commit_from_file(model_path)
        .map_err(|e| anyhow::anyhow!("ort load {model_path:?}: {e}"))?;
    Ok((sess, "ORT CPU"))
}

fn run_beat_this(
    backend: &mut EngineBackend,
    mel: &features::MelFeatures,
    offset_sec: f64,
    pause: Duration,
    cancel: &dyn Fn() -> bool,
) -> anyhow::Result<(Vec<f64>, Vec<f64>)> {
    if mel.frames == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let full_time = mel.frames;
    let starts = generate_bt_starts(full_time);
    let mut beat_logits = vec![-1000.0f32; full_time];
    let mut downbeat_logits = vec![-1000.0f32; full_time];
    let fixed_ort_shape = backend.is_ort();

    // Iterate backwards so earlier overlapping segments take priority ("keep_first" merge).
    for (step_idx, &start) in starts.iter().rev().enumerate() {
        if cancel() {
            anyhow::bail!("canceled");
        }
        if step_idx > 0 && !pause.is_zero() {
            std::thread::sleep(pause);
            if cancel() {
                anyhow::bail!("canceled");
            }
        }

        let (chunk_time, mut chunk_data) = extract_bt_chunk(mel, start);
        if chunk_time <= 2 * BT_BORDER {
            continue;
        }
        let infer_time = if fixed_ort_shape && chunk_time < BT_CHUNK {
            chunk_data.resize(BT_CHUNK * BEAT_N_MELS, 0.0);
            BT_CHUNK
        } else {
            chunk_time
        };

        let (beat_vec, down_vec) = match backend {
            EngineBackend::Rten(rten) => {
                let view = ValueView::from_shape(&[1, infer_time, BEAT_N_MELS], &chunk_data)
                    .map_err(|e| anyhow::anyhow!("beat_this tensor view failed: {e}"))?;
                let opts = RunOptions::default().with_thread_pool(Some(Arc::clone(&rten.pool)));
                let outputs = rten.beat.model.run(
                    vec![(rten.beat.input_id, view.into())],
                    &rten.beat.output_ids,
                    Some(opts),
                )?;
                let b = outputs[0]
                    .as_tensor_view::<f32>()
                    .and_then(|t| t.data().map(|d| d.to_vec()))
                    .ok_or_else(|| anyhow::anyhow!("beat output is not f32"))?;
                let d = outputs[1]
                    .as_tensor_view::<f32>()
                    .and_then(|t| t.data().map(|d| d.to_vec()))
                    .ok_or_else(|| anyhow::anyhow!("downbeat output is not f32"))?;
                (b, d)
            }
            EngineBackend::Ort(ort_b) => {
                let tensor = TensorRef::from_array_view((
                    [1usize, infer_time, BEAT_N_MELS],
                    chunk_data.as_slice(),
                ))
                .map_err(|e| anyhow::anyhow!("ort beat tensor: {e}"))?;
                let outputs = ort_b
                    .beat
                    .run(ort::inputs!["mel" => tensor])
                    .map_err(|e| anyhow::anyhow!("ort beat run: {e}"))?;
                let (_, b) = outputs["beat_logits"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| anyhow::anyhow!("ort beat extract: {e}"))?;
                let (_, d) = outputs["downbeat_logits"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| anyhow::anyhow!("ort downbeat extract: {e}"))?;
                (b.to_vec(), d.to_vec())
            }
        };

        if beat_vec.len() < chunk_time || down_vec.len() < chunk_time {
            continue;
        }
        let valid_beat = &beat_vec[BT_BORDER..chunk_time - BT_BORDER];
        let valid_down = &down_vec[BT_BORDER..chunk_time - BT_BORDER];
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

/// Choose coalesced Stage-2 vocal analysis time spans `[start_sec .. end_sec]` for `kind`.
/// For compact windows (`<= 50 s`) the full window is evaluated; for wide `FullDj` / `MidWay`
/// windows we evaluate Track B's continuous intro plus diverse phrase-boundary candidates so
/// multi-minute middle bodies do not run full Open-Unmix unproductively.
fn select_vocal_spans(
    kind: WindowKind,
    window_start: f64,
    window_end: f64,
    track_dur: f64,
    mel: &features::MelFeatures,
    downbeats: &[f64],
    mix_mode: MixMode,
) -> Vec<(f64, f64)> {
    let win_dur = (window_end - window_start).max(0.0);
    if win_dur <= 1.0 {
        return Vec::new();
    }
    if matches!(mix_mode, MixMode::SongContext) || win_dur <= 52.0 {
        return vec![(window_start, window_end)];
    }

    let rms_p90 = percentile(&mel.rms_50hz, 0.90).max(1e-5);
    let audible_thresh = (rms_p90 * 0.04).max(1e-4);
    let audible_start = mel
        .rms_50hz
        .iter()
        .position(|&v| v >= audible_thresh)
        .map_or(window_start, |idx| window_start + idx as f64 / BEAT_FPS);
    let audible_end = mel
        .rms_50hz
        .iter()
        .rposition(|&v| v >= rms_p90 * 0.03)
        .map_or(window_end, |idx| {
            (window_start + (idx + 1) as f64 / BEAT_FPS).min(window_end)
        });

    let mut raw: Vec<(f64, f64)> = Vec::new();
    match (kind, mix_mode) {
        (WindowKind::Tail, MixMode::FullDj) => {
            // Always analyze the ending tail outro.
            raw.push(((audible_end - 18.0).max(window_start), audible_end));

            // Prioritize Track A >= 50% playback (`[0.50 .. 0.88]` of track duration).
            let post50_lo = (track_dur * 0.48).max(window_start);
            let post50_hi = (track_dur * 0.88).min(audible_end - 4.0);
            pick_interesting_spans(
                &mut raw,
                mel,
                window_start,
                downbeats,
                post50_lo,
                post50_hi,
                3,
                16.0,
                (-2.0, 14.0),
                window_start,
                window_end,
            );

            // Also include 1 standout earlier drop in `[0.25 .. 0.48]`.
            let early_lo = (track_dur * 0.25).max(window_start);
            let early_hi = (track_dur * 0.48).min(audible_end);
            pick_interesting_spans(
                &mut raw,
                mel,
                window_start,
                downbeats,
                early_lo,
                early_hi,
                1,
                14.0,
                (-2.0, 13.0),
                window_start,
                window_end,
            );
        }
        (WindowKind::Head, MixMode::FullDj) => {
            // Continuously analyze Track B's first ~25% intro target (capped cleanly at 34s).
            let intro_end = (track_dur * 0.27)
                .clamp((audible_start + 18.0).min(window_end), (audible_start + 34.0).min(window_end))
                .min(window_end);
            raw.push((audible_start, intro_end));

            // Sample up to 2 standout entry points across `[0.27 .. 0.75]` in case intro is heavy vocal.
            let mid_lo = intro_end;
            let mid_hi = (track_dur * 0.75).min(window_end);
            pick_interesting_spans(
                &mut raw,
                mel,
                window_start,
                downbeats,
                mid_lo,
                mid_hi,
                2,
                16.0,
                (-1.5, 11.5),
                window_start,
                window_end,
            );
        }
        (WindowKind::Tail, MixMode::MidWay) => {
            raw.push(((audible_end - 22.0).max(window_start), audible_end));
            pick_interesting_spans(
                &mut raw,
                mel,
                window_start,
                downbeats,
                window_start,
                (audible_end - 12.0).max(window_start),
                2,
                16.0,
                (-2.0, 14.0),
                window_start,
                window_end,
            );
        }
        (WindowKind::Head, MixMode::MidWay) => {
            let intro_end = (audible_start + 26.0).min(window_end);
            raw.push((audible_start, intro_end));
            pick_interesting_spans(
                &mut raw,
                mel,
                window_start,
                downbeats,
                intro_end,
                window_end,
                2,
                14.0,
                (-1.5, 11.5),
                window_start,
                window_end,
            );
        }
        (_, MixMode::SongContext) => raw.push((window_start, window_end)),
    }

    coalesce_spans(raw, window_start, window_end, 3.0)
}

#[allow(clippy::too_many_arguments)]
fn pick_interesting_spans(
    out: &mut Vec<(f64, f64)>,
    mel: &features::MelFeatures,
    win_start: f64,
    downbeats: &[f64],
    zone_lo: f64,
    zone_hi: f64,
    count: usize,
    min_spacing: f64,
    (pad_before, pad_after): (f64, f64),
    clamp_lo: f64,
    clamp_hi: f64,
) {
    if count == 0 || zone_hi <= zone_lo + 4.0 {
        return;
    }
    let rms_p90 = percentile(&mel.rms_50hz, 0.90).max(1e-5);
    let mut anchors: Vec<f64> = downbeats
        .iter()
        .copied()
        .filter(|&d| d >= zone_lo && d <= zone_hi)
        .collect();
    if anchors.len() < count {
        let steps = count * 2 + 1;
        for i in 0..steps {
            let t = zone_lo + (zone_hi - zone_lo) * (i as f64 / steps as f64);
            if !anchors.iter().any(|&a| (a - t).abs() < 2.0) {
                anchors.push(t);
            }
        }
    }

    // Score each candidate downbeat for structural contrast (phrase drops / calmer passages).
    let mut scored: Vec<(f64, f64)> = anchors
        .into_iter()
        .filter_map(|t| {
            let prev = mean_in(&mel.rms_50hz, win_start, BEAT_FPS, t - 6.0, t) as f64;
            let next = mean_in(&mel.rms_50hz, win_start, BEAT_FPS, t, t + 8.0) as f64;
            if next < rms_p90 as f64 * 0.05 {
                return None;
            }
            let drop = (prev - next).abs() / rms_p90 as f64;
            let calm = 1.0 - (next / rms_p90 as f64).min(1.0);
            Some((drop * 0.9 + calm * 0.5, t))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut chosen: Vec<f64> = Vec::with_capacity(count);
    for (_, t) in scored {
        if chosen.iter().all(|&c| (c - t).abs() >= min_spacing) {
            chosen.push(t);
            out.push(((t + pad_before).max(clamp_lo), (t + pad_after).min(clamp_hi)));
            if chosen.len() >= count {
                break;
            }
        }
    }
}

fn coalesce_spans(
    mut spans: Vec<(f64, f64)>,
    clamp_lo: f64,
    clamp_hi: f64,
    merge_gap: f64,
) -> Vec<(f64, f64)> {
    spans.retain(|&(s, e)| e > s);
    for (s, e) in &mut spans {
        *s = s.clamp(clamp_lo, clamp_hi);
        *e = e.clamp(clamp_lo, clamp_hi);
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in spans {
        if let Some(last) = merged.last_mut()
            && s <= last.1 + merge_gap
        {
            last.1 = last.1.max(e);
        } else {
            merged.push((s, e));
        }
    }
    merged
}

fn run_vocal_spans(
    backend: &mut EngineBackend,
    shared: &std::sync::Arc<crate::stream::Shared>,
    window_start: f64,
    window_end: f64,
    spans: &[(f64, f64)],
    pause: Duration,
    cancel: &dyn Fn() -> bool,
) -> anyhow::Result<Vec<f32>> {
    let win_dur = (window_end - window_start).max(0.0);
    let total_umx_frames = ((win_dur * UMX_FPS).round() as usize).max(1);
    if spans.is_empty() {
        return Ok(vec![UNSCANNED_VOCAL_PRIOR; total_umx_frames]);
    }

    let segments = features::decode_umx_spans(shared.clone(), spans, cancel);
    if cancel() {
        anyhow::bail!("canceled");
    }
    if segments.is_empty() {
        return Ok(vec![UNSCANNED_VOCAL_PRIOR; total_umx_frames]);
    }

    let mut seg_curves: Vec<(f64, Vec<f32>, Vec<f32>)> = Vec::with_capacity(segments.len());
    let mut all_mix: Vec<f32> = Vec::new();

    for (seg_start, stereo_44) in segments {
        if cancel() {
            anyhow::bail!("canceled");
        }
        let (voc_e, mix_e) = run_umx_segment(backend, &stereo_44, pause, cancel)?;
        all_mix.extend_from_slice(&mix_e);
        seg_curves.push((seg_start, voc_e, mix_e));
    }

    let global_p90_mix = percentile(&all_mix, 0.90).max(1e-6);
    let mut out = vec![UNSCANNED_VOCAL_PRIOR; total_umx_frames];

    for (seg_start, voc_e, mix_e) in seg_curves {
        let curve = summarize_vocal_curve_with_p90(&voc_e, &mix_e, global_p90_mix);
        for (i, &val) in curve.iter().enumerate() {
            let t = seg_start + i as f64 / UMX_FPS;
            if t < window_start || t > window_end {
                continue;
            }
            let dst = ((t - window_start) * UMX_FPS).round() as usize;
            if let Some(slot) = out.get_mut(dst) {
                *slot = val;
            }
        }
    }

    Ok(out)
}

fn run_umx_segment(
    backend: &mut EngineBackend,
    stereo_44100: &[f32],
    pause: Duration,
    cancel: &dyn Fn() -> bool,
) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
    let total_frames = features::umx_frame_count(stereo_44100);
    if total_frames == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut voc_energy = vec![0.0f32; total_frames];
    let mut mix_energy = vec![0.0f32; total_frames];

    const VOCAL_BIN_LO: usize = 14;
    const VOCAL_BIN_HI: usize = 744;

    let is_ort = backend.is_ort();
    let owned_step = if is_ort { UMX_ORT_CHUNK } else { UMX_RTEN_CHUNK };
    let mut frame_pos = 0usize;
    let mut step_idx = 0usize;

    while frame_pos < total_frames {
        if cancel() {
            anyhow::bail!("canceled");
        }
        if step_idx > 0 && !pause.is_zero() {
            std::thread::sleep(pause);
            if cancel() {
                anyhow::bail!("canceled");
            }
        }
        step_idx += 1;

        let win_start = frame_pos.saturating_sub(UMX_HALO);
        let owned_end = (frame_pos + owned_step).min(total_frames);
        let win_end = (owned_end + UMX_HALO).min(total_frames);
        let chunk_frames = win_end - win_start;
        let mag = features::compute_umx_chunk(stereo_44100, win_start, win_end);

        let (voc_buf, infer_frames) = if is_ort && chunk_frames != UMX_ORT_PAD_FRAMES {
            let mut padded = vec![0.0f32; 2 * UMX_N_BINS * UMX_ORT_PAD_FRAMES];
            for ch in 0..2 {
                for b in 0..UMX_N_BINS {
                    let src_off = (ch * UMX_N_BINS + b) * chunk_frames;
                    let dst_off = (ch * UMX_N_BINS + b) * UMX_ORT_PAD_FRAMES;
                    padded[dst_off..dst_off + chunk_frames]
                        .copy_from_slice(&mag[src_off..src_off + chunk_frames]);
                }
            }
            let v = run_umx_inference(backend, &padded, UMX_ORT_PAD_FRAMES)?;
            (v, UMX_ORT_PAD_FRAMES)
        } else {
            let v = run_umx_inference(backend, &mag, chunk_frames)?;
            (v, chunk_frames)
        };

        let expected_len = 2 * UMX_N_BINS * infer_frames;
        if voc_buf.len() == expected_len {
            let voc_ch_stride = UMX_N_BINS * infer_frames;
            let mag_ch_stride = UMX_N_BINS * chunk_frames;
            let keep_start = frame_pos - win_start;
            let keep_end = owned_end - win_start;
            for local_t in keep_start..keep_end {
                let global_t = win_start + local_t;
                let mut v_sum = 0.0f32;
                let mut m_sum = 0.0f32;
                for ch in 0..2 {
                    let v_ch = ch * voc_ch_stride;
                    let m_ch = ch * mag_ch_stride;
                    for b in VOCAL_BIN_LO..VOCAL_BIN_HI {
                        let vv = voc_buf[v_ch + b * infer_frames + local_t];
                        let mm = mag[m_ch + b * chunk_frames + local_t];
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

    Ok((voc_energy, mix_energy))
}

fn run_umx_inference(
    backend: &mut EngineBackend,
    input: &[f32],
    chunk_frames: usize,
) -> anyhow::Result<Vec<f32>> {
    match backend {
        EngineBackend::Rten(rten) => {
            let view = ValueView::from_shape(&[1, 2, UMX_N_BINS, chunk_frames], input)
                .map_err(|e| anyhow::anyhow!("open-unmix tensor view failed: {e}"))?;
            let opts = RunOptions::default().with_thread_pool(Some(Arc::clone(&rten.pool)));
            let outputs = rten.vocal.model.run(
                vec![(rten.vocal.input_id, view.into())],
                &rten.vocal.output_ids,
                Some(opts),
            )?;
            let data = outputs[0]
                .as_tensor_view::<f32>()
                .and_then(|t| t.data().map(|d| d.to_vec()))
                .ok_or_else(|| anyhow::anyhow!("open-unmix output is not f32"))?;
            Ok(data)
        }
        EngineBackend::Ort(ort_b) => {
            let tensor =
                TensorRef::from_array_view(([1usize, 2, UMX_N_BINS, chunk_frames], input))
                    .map_err(|e| anyhow::anyhow!("ort umx tensor: {e}"))?;
            let outputs = ort_b
                .vocal
                .run(ort::inputs!["magnitude" => tensor])
                .map_err(|e| anyhow::anyhow!("ort umx run: {e}"))?;
            let (_, data) = outputs["vocals_magnitude"]
                .try_extract_tensor::<f32>()
                .map_err(|e| anyhow::anyhow!("ort umx extract: {e}"))?;
            Ok(data.to_vec())
        }
    }
}

/// 7-frame centered max-pool peak picking + quadratic sub-frame interpolation for ~2 ms precision.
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
    let merged = deduplicate_peaks(&raw);
    merged
        .into_iter()
        .map(|f| {
            let idx = f.round() as usize;
            if idx > 0 && idx + 1 < n && (f - idx as f32).abs() < 0.05 {
                let y0 = logits[idx - 1];
                let y1 = logits[idx];
                let y2 = logits[idx + 1];
                let denom = y0 - 2.0 * y1 + y2;
                if denom < -1e-5 {
                    let delta = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
                    return (f + delta).clamp(0.0, (n - 1) as f32);
                }
            }
            f
        })
        .collect()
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

/// Convert raw frame vocal/mix RMS energies into a smooth `[0.0, 1.0]` vocal activity score.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn summarize_vocal_curve(voc_energy: &[f32], mix_energy: &[f32]) -> Vec<f32> {
    let p90_mix = percentile(mix_energy, 0.90).max(1e-6);
    summarize_vocal_curve_with_p90(voc_energy, mix_energy, p90_mix)
}

fn summarize_vocal_curve_with_p90(
    voc_energy: &[f32],
    mix_energy: &[f32],
    p90_mix: f32,
) -> Vec<f32> {
    let n = voc_energy.len().min(mix_energy.len());
    if n == 0 {
        return Vec::new();
    }
    let silence_floor = p90_mix * 0.04;
    let mut raw = vec![0.0f32; n];
    for i in 0..n {
        let mix = mix_energy[i];
        if mix < silence_floor {
            continue;
        }
        let ratio = (voc_energy[i] / (mix + 1e-6)).clamp(0.0, 1.0);
        let t = ((ratio - 0.16) / 0.32).clamp(0.0, 1.0);
        raw[i] = t * t * (3.0 - 2.0 * t);
    }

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
        for v in &mut voc[20..50] {
            *v = 0.70;
        }
        for i in 80..100 {
            mix[i] = 0.01;
            voc[i] = 0.01;
        }
        let curve = summarize_vocal_curve(&voc, &mix);
        assert!(curve[5] < 0.1);
        assert!(curve[35] > 0.8);
        assert!(curve[92] < 0.1);
    }

    #[test]
    fn coalesce_merges_overlapping_spans() {
        let merged = coalesce_spans(
            vec![(10.0, 20.0), (22.0, 35.0), (80.0, 95.0)],
            0.0,
            100.0,
            3.0,
        );
        assert_eq!(merged, vec![(10.0, 35.0), (80.0, 95.0)]);
    }
}
