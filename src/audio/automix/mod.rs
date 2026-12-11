//! Automix orchestration: local beat/vocal analysis, transition planning, and DJ DSP.

pub mod analysis;
pub mod dsp;
pub mod features;
pub mod models;
pub mod planner;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::stream::Shared;

use analysis::{InferenceEngine, TrackAnalysis, WindowKind};
use models::{MixMode, PipelineConfig};
use planner::MixPlan;

#[derive(Default)]
struct AnalysisCache {
    entries: VecDeque<(String, WindowKind, MixMode, TrackAnalysis)>,
}

impl AnalysisCache {
    fn get(&self, id: &str, kind: WindowKind, mix_mode: MixMode) -> Option<TrackAnalysis> {
        self.entries
            .iter()
            .find(|(k_id, k_kind, k_mode, _)| k_id == id && *k_kind == kind && *k_mode == mix_mode)
            .map(|(_, _, _, a)| a.clone())
    }

    fn insert(&mut self, id: String, kind: WindowKind, mix_mode: MixMode, analysis: TrackAnalysis) {
        self.entries.retain(|(k_id, k_kind, k_mode, _)| {
            !(k_id == &id && *k_kind == kind && *k_mode == mix_mode)
        });
        self.entries.push_back((id, kind, mix_mode, analysis));
        while self.entries.len() > 8 {
            self.entries.pop_front();
        }
    }
}

/// Shared local analysis runtime & tiny metadata cache owned by the backend.
#[derive(Default)]
pub struct AutomixEngine {
    inference: InferenceEngine,
    cache: Mutex<AnalysisCache>,
}

impl AutomixEngine {
    pub fn unload_if_idle(&self) {
        self.inference.unload_if_idle();
    }

    pub fn unload_now(&self) {
        self.inference.unload_now();
        self.cache.lock().unwrap().entries.clear();
    }

    /// Analyze Track A and Track B locally under `cfg` and return a balanced DJ mix plan.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_pair(
        &self,
        data_dir: &Path,
        cfg: PipelineConfig,
        id_a: &str,
        shared_a: Arc<Shared>,
        dur_a: Duration,
        id_b: &str,
        shared_b: Arc<Shared>,
        dur_b: Duration,
        cancel: &dyn Fn() -> bool,
    ) -> Option<MixPlan> {
        if cancel() || !models::ready(data_dir) {
            return None;
        }
        let t0 = std::time::Instant::now();
        let (analysis_a, backend_a) = self.analyze_side(
            data_dir,
            cfg,
            WindowKind::Tail,
            id_a,
            shared_a,
            dur_a,
            cancel,
        )?;
        let (analysis_b, backend_b) = self.analyze_side(
            data_dir,
            cfg,
            WindowKind::Head,
            id_b,
            shared_b,
            dur_b,
            cancel,
        )?;
        let plan = planner::plan_transition(&analysis_a, &analysis_b, cfg.mix_mode);
        let backend_tag = if backend_b != "cached" {
            backend_b
        } else {
            backend_a
        };
        log::debug!(
            "automix: [{:?}/{:?}, {}] analyzed {id_a} (bpm={:?}, conf={:.2}) -> {id_b} (bpm={:?}, conf={:.2}) in {:?} -> {:?}",
            cfg.mix_mode,
            cfg.pipeline_mode,
            backend_tag,
            analysis_a.bpm,
            analysis_a.beat_confidence,
            analysis_b.bpm,
            analysis_b.beat_confidence,
            t0.elapsed(),
            plan.as_ref().map(|p| (
                p.out_ms,
                p.in_ms,
                p.duration_ms,
                p.b_start_speed,
                p.harm_match,
                p.vocal_duck_a
            ))
        );
        plan
    }

    #[allow(clippy::too_many_arguments)]
    fn analyze_side(
        &self,
        data_dir: &Path,
        cfg: PipelineConfig,
        kind: WindowKind,
        video_id: &str,
        shared: Arc<Shared>,
        dur: Duration,
        cancel: &dyn Fn() -> bool,
    ) -> Option<(TrackAnalysis, String)> {
        if let Some(hit) = self
            .cache
            .lock()
            .unwrap()
            .get(video_id, kind, cfg.mix_mode)
        {
            return Some((hit, "cached".to_owned()));
        }
        let is_tail = matches!(kind, WindowKind::Tail);
        let dur_sec = dur.as_secs_f64();
        let window_secs = if is_tail {
            cfg.mix_mode.tail_window_secs(dur_sec)
        } else {
            cfg.mix_mode.head_window_secs(dur_sec)
        };
        let beat_feat =
            features::decode_beat_window(shared.clone(), dur, is_tail, window_secs, cancel)?;
        let (analysis, backend_label) = match self.inference.analyze_window(
            data_dir,
            &shared,
            kind,
            beat_feat,
            cfg,
            cancel,
        ) {
            Ok(pair) => pair,
            Err(e) => {
                if !cancel() {
                    log::warn!("automix: {kind:?} analysis failed for {video_id}: {e}");
                }
                return None;
            }
        };
        self.cache.lock().unwrap().insert(
            video_id.to_owned(),
            kind,
            cfg.mix_mode,
            analysis.clone(),
        );
        Some((analysis, backend_label))
    }
}
