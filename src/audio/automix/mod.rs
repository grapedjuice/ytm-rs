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

use analysis::{InferenceEngine, TrackAnalysis};
use features::ANALYSIS_WINDOW_SECS;
use planner::MixPlan;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowKind {
    Tail,
    Head,
}

#[derive(Default)]
struct AnalysisCache {
    entries: VecDeque<(String, WindowKind, TrackAnalysis)>,
}

impl AnalysisCache {
    fn get(&self, id: &str, kind: WindowKind) -> Option<TrackAnalysis> {
        self.entries
            .iter()
            .find(|(k_id, k_kind, _)| k_id == id && *k_kind == kind)
            .map(|(_, _, a)| a.clone())
    }

    fn insert(&mut self, id: String, kind: WindowKind, analysis: TrackAnalysis) {
        self.entries.retain(|(k_id, k_kind, _)| !(k_id == &id && *k_kind == kind));
        self.entries.push_back((id, kind, analysis));
        while self.entries.len() > 6 {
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

    /// Analyze Track A's tail and Track B's intro locally and return an aligned DJ mix plan.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_pair(
        &self,
        data_dir: &Path,
        id_a: &str,
        shared_a: Arc<Shared>,
        dur_a: Duration,
        id_b: &str,
        shared_b: Arc<Shared>,
        dur_b: Duration,
    ) -> Option<MixPlan> {
        if !models::ready(data_dir) {
            return None;
        }
        let t0 = std::time::Instant::now();
        let analysis_a = self.analyze_tail(data_dir, id_a, shared_a, dur_a)?;
        let analysis_b = self.analyze_head(data_dir, id_b, shared_b, dur_b)?;
        let plan = planner::plan_transition(&analysis_a, &analysis_b);
        log::debug!(
            "automix: analyzed {id_a} (bpm={:?}, conf={:.2}) -> {id_b} (bpm={:?}, conf={:.2}) in {:?} -> {:?}",
            analysis_a.bpm,
            analysis_a.beat_confidence,
            analysis_b.bpm,
            analysis_b.beat_confidence,
            t0.elapsed(),
            plan.as_ref().map(|p| (p.out_ms, p.in_ms, p.duration_ms, p.b_start_speed))
        );
        plan
    }

    fn analyze_tail(
        &self,
        data_dir: &Path,
        video_id: &str,
        shared: Arc<Shared>,
        dur: Duration,
    ) -> Option<TrackAnalysis> {
        if let Some(hit) = self.cache.lock().unwrap().get(video_id, WindowKind::Tail) {
            return Some(hit);
        }
        let audio = features::decode_tail(shared, dur, ANALYSIS_WINDOW_SECS)?;
        let analysis = match self.inference.analyze(data_dir, &audio) {
            Ok(a) => a,
            Err(e) => {
                log::warn!("automix: tail analysis failed for {video_id}: {e}");
                return None;
            }
        };
        drop(audio);
        self.cache
            .lock()
            .unwrap()
            .insert(video_id.to_owned(), WindowKind::Tail, analysis.clone());
        Some(analysis)
    }

    fn analyze_head(
        &self,
        data_dir: &Path,
        video_id: &str,
        shared: Arc<Shared>,
        dur: Duration,
    ) -> Option<TrackAnalysis> {
        if let Some(hit) = self.cache.lock().unwrap().get(video_id, WindowKind::Head) {
            return Some(hit);
        }
        let audio = features::decode_head(shared, dur, ANALYSIS_WINDOW_SECS)?;
        let analysis = match self.inference.analyze(data_dir, &audio) {
            Ok(a) => a,
            Err(e) => {
                log::warn!("automix: head analysis failed for {video_id}: {e}");
                return None;
            }
        };
        drop(audio);
        self.cache
            .lock()
            .unwrap()
            .insert(video_id.to_owned(), WindowKind::Head, analysis.clone());
        Some(analysis)
    }
}
