//! Transition planning: selects beat-aligned, vocal-clash-free mix windows and curves
//! tailored to `MixMode` (`FullDj`, `MidWay`, or `SongContext`).

use super::analysis::TrackAnalysis;
use super::models::MixMode;

/// Maximum tempo ratio warp allowed during beat-matched handoff (±12%).
const MAX_TEMPO_WARP: f64 = 0.12;
const MIN_MIX_SECS: f64 = 3.0;
const MAX_MIX_SECS_OUTRO: f64 = 16.0;
const MAX_MIX_SECS_DJ: f64 = 20.0;
const MAX_INTRO_SKIP_OUTRO_SECS: f64 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct MixPlan {
    /// Track A position (ms) where the transition starts.
    pub out_ms: u64,
    /// Track B cue position (ms) aligned to sample #0 of Track B's fade-in.
    pub in_ms: u64,
    /// Overlap crossfade length (ms).
    pub duration_ms: u32,
    /// Track B initial playback speed ratio (1.0 when unmatched).
    pub b_start_speed: f32,
    /// Delay (ms) from Track B mix start before Track B tempo eases back toward 1.0x.
    pub tempo_ramp_delay_ms: u32,
    /// Duration (ms) of the smooth tempo ease back to 1.0x.
    pub tempo_ramp_ms: u32,
    /// Normalized transition progress `[0.30..0.70]` centered for the bass handoff crossover.
    pub bass_handoff_pos: f32,
    /// Final high-pass cutoff (Hz) swept on outgoing Track A mids/highs by transition end.
    pub a_hpf_hz_end: f32,
    /// Initial low-pass cutoff (Hz) on incoming Track B that opens smoothly to full band.
    pub b_lpf_hz_start: f32,
    /// Normalized progress `[0.25..0.55]` where outgoing Track A holds rhythmic presence before filtering out.
    pub a_hold_frac: f32,
    /// Normalized progress `[0.18..0.38]` over which incoming Track B highs/percussion bloom to full presence.
    pub b_rise_frac: f32,
    /// Mid-band (`~1.25 kHz`) vocal presence ducking depth `[0.0..0.45]` on Track A during early Track B vocals.
    pub vocal_duck_a: f32,
    /// Tonal/harmonic chroma compatibility `[0.0..1.0]` across the overlap window.
    pub harm_match: f32,
    /// True when Beat This! beat grids aligned and tempos matched musically.
    pub beat_matched: bool,
}

#[derive(Clone, Copy)]
struct TempoMatch {
    beat_matched: bool,
    b_start_speed: f32,
    bpm_a: Option<f64>,
    mult: f64,
}

/// Plan a DJ-style transition between Track A and Track B according to `mix_mode`.
pub fn plan_transition(
    a: &TrackAnalysis,
    b: &TrackAnalysis,
    mix_mode: MixMode,
) -> Option<MixPlan> {
    let audible_end_a = a.audible_end().clamp(a.window_start_sec, a.track_duration_sec);
    let audible_start_b = b.audible_start().clamp(0.0, b.track_duration_sec.min(b.window_end_sec));

    if audible_end_a < MIN_MIX_SECS + 1.0 || b.track_duration_sec < MIN_MIX_SECS + 1.0 {
        return None;
    }

    let tempo = select_tempo_match(a, b);
    let mode_cap = match mix_mode {
        MixMode::FullDj | MixMode::MidWay => MAX_MIX_SECS_DJ,
        MixMode::SongContext => MAX_MIX_SECS_OUTRO,
    };
    let max_dur_from_lengths = (a.track_duration_sec * 0.30)
        .min(b.track_duration_sec * 0.30)
        .min(mode_cap);
    if max_dur_from_lengths < MIN_MIX_SECS {
        return None;
    }

    let durations = candidate_durations(tempo, a.beats_per_bar, mix_mode, max_dur_from_lengths);
    let in_candidates = collect_in_candidates(b, audible_start_b, mix_mode);

    let mut best: Option<(f64, MixPlan)> = None;

    for &dur in &durations {
        let out_candidates = collect_out_candidates(a, audible_end_a, dur, mix_mode);
        for &out_a in &out_candidates {
            if out_a + dur > audible_end_a + 0.15 {
                continue;
            }
            // Ensure Track A isn't completely silent through the bulk of its outgoing overlap.
            if a.mean_rms_in(out_a, out_a + dur * 0.65) < a.rms_p90() * 0.05 {
                continue;
            }
            for &in_b in &in_candidates {
                let span_b = dur * tempo.b_start_speed as f64;
                let max_b_end = match mix_mode {
                    MixMode::FullDj => (b.track_duration_sec * 0.75 + span_b * 0.5).min(b.window_end_sec),
                    MixMode::MidWay => (b.track_duration_sec * 0.33 + span_b * 0.5).min(b.window_end_sec),
                    MixMode::SongContext => b.window_end_sec.min(b.track_duration_sec),
                };
                if in_b + span_b > max_b_end.min(b.track_duration_sec) {
                    continue;
                }
                let score = score_pair(
                    a,
                    b,
                    out_a,
                    in_b,
                    dur,
                    audible_end_a,
                    audible_start_b,
                    tempo,
                    mix_mode,
                );
                if best.as_ref().is_none_or(|(best_s, _)| score > *best_s) {
                    best = Some((score, build_plan(a, b, out_a, in_b, dur, tempo)));
                }
            }
        }
    }

    best.map(|(_, plan)| plan)
}

fn select_tempo_match(a: &TrackAnalysis, b: &TrackAnalysis) -> TempoMatch {
    let (Some(bpm_a), Some(bpm_b)) = (a.bpm, b.bpm) else {
        return TempoMatch {
            beat_matched: false,
            b_start_speed: 1.0,
            bpm_a: None,
            mult: 1.0,
        };
    };
    if a.beat_confidence < 0.35 || b.beat_confidence < 0.35 || bpm_b <= 0.0 {
        return TempoMatch {
            beat_matched: false,
            b_start_speed: 1.0,
            bpm_a: None,
            mult: 1.0,
        };
    }

    // Check 0.5x, 1.0x, and 2.0x metrical multipliers so half-time / double-time grooves pair.
    let mut best_ratio = 1.0f64;
    let mut best_mult = 1.0f64;
    let mut best_err = f64::INFINITY;
    for mult in [1.0, 0.5, 2.0] {
        let eff_b = bpm_b * mult;
        let ratio = bpm_a / eff_b;
        let err = (ratio - 1.0).abs();
        if err < best_err {
            best_err = err;
            best_ratio = ratio;
            best_mult = mult;
        }
    }

    if best_err <= MAX_TEMPO_WARP {
        TempoMatch {
            beat_matched: true,
            b_start_speed: best_ratio as f32,
            bpm_a: Some(bpm_a),
            mult: best_mult,
        }
    } else {
        TempoMatch {
            beat_matched: false,
            b_start_speed: 1.0,
            bpm_a: None,
            mult: 1.0,
        }
    }
}

fn candidate_durations(
    tempo: TempoMatch,
    beats_per_bar: u32,
    mix_mode: MixMode,
    max_dur: f64,
) -> Vec<f64> {
    let mut durs = Vec::new();
    if tempo.beat_matched
        && let Some(bpm_a) = tempo.bpm_a
    {
        let beat_sec = 60.0 / bpm_a;
        let bar_beats = beats_per_bar.clamp(3, 4) as f64;
        let bars_list: &[f64] = match mix_mode {
            MixMode::FullDj => &[8.0, 4.0, 6.0, 2.0],
            MixMode::MidWay => &[6.0, 4.0, 8.0, 2.0],
            MixMode::SongContext => &[4.0, 2.0, 3.0],
        };
        for &bars in bars_list {
            let d = bars * bar_beats * beat_sec;
            if d >= MIN_MIX_SECS && d <= max_dur {
                durs.push(d);
            }
        }
        if durs.is_empty() {
            for beats in [8.0, 4.0] {
                let d = beats * beat_sec;
                if d >= MIN_MIX_SECS && d <= max_dur {
                    durs.push(d);
                }
            }
        }
    }
    if durs.is_empty() {
        let fallbacks: &[f64] = match mix_mode {
            MixMode::FullDj => &[10.0, 8.0, 14.0, 6.0, 4.5],
            MixMode::MidWay => &[8.0, 6.0, 10.0, 4.5],
            MixMode::SongContext => &[6.0, 4.5, 8.0, 3.5],
        };
        for &d in fallbacks {
            if d <= max_dur && d >= MIN_MIX_SECS {
                durs.push(d);
            }
        }
    }
    if durs.is_empty() {
        durs.push(max_dur.max(MIN_MIX_SECS));
    }
    durs
}

fn collect_out_candidates(
    a: &TrackAnalysis,
    audible_end_a: f64,
    dur: f64,
    mix_mode: MixMode,
) -> Vec<f64> {
    let min_allowed = match mix_mode {
        MixMode::FullDj => (a.track_duration_sec * 0.25).max(a.window_start_sec),
        MixMode::MidWay => (a.track_duration_sec * 0.67).max(a.window_start_sec),
        MixMode::SongContext => (audible_end_a - dur - 28.0).max(a.window_start_sec),
    };
    let latest = (audible_end_a - dur).max(min_allowed);
    let mut out = Vec::new();

    for &db in &a.downbeats {
        if db >= min_allowed && db <= latest {
            out.push(db);
        }
    }
    if out.len() < 4 {
        for &b in &a.beats {
            if b >= min_allowed && b <= latest && !out.iter().any(|&x| (x - b).abs() < 0.25) {
                out.push(b);
            }
        }
    }

    // Thin dense downbeat grids while preserving candidate diversity across the search window.
    if out.len() > 64 {
        let step = (out.len() / 56).max(1);
        out = out.into_iter().step_by(step).collect();
    }

    // Always include a clean outro anchor aligned directly against `audible_end_a`.
    let tail_anchor = (audible_end_a - dur).max(min_allowed);
    if !out.iter().any(|&x| (x - tail_anchor).abs() < 0.25) {
        out.push(tail_anchor);
    }
    if out.len() < 4 {
        let steps = 5;
        let span = (latest - min_allowed).max(0.0);
        for i in 0..=steps {
            let t = min_allowed + span * (i as f64 / steps as f64);
            if !out.iter().any(|&x| (x - t).abs() < 0.35) {
                out.push(t);
            }
        }
    }
    out.sort_by(|x, y| x.total_cmp(y));
    out
}

fn collect_in_candidates(
    b: &TrackAnalysis,
    audible_start_b: f64,
    mix_mode: MixMode,
) -> Vec<f64> {
    let max_in = match mix_mode {
        MixMode::FullDj => (b.track_duration_sec * 0.75).min(b.window_end_sec),
        MixMode::MidWay => (b.track_duration_sec * 0.33).min(b.window_end_sec),
        MixMode::SongContext => {
            (audible_start_b + MAX_INTRO_SKIP_OUTRO_SECS)
                .min(b.track_duration_sec * 0.35)
                .min(b.window_end_sec)
        }
    };
    let mut ins = Vec::new();
    for &db in &b.downbeats {
        if db >= (audible_start_b - 0.15).max(0.0) && db <= max_in {
            ins.push(db);
        }
    }
    if ins.len() < 3 {
        for &beat in &b.beats {
            if beat >= (audible_start_b - 0.10).max(0.0)
                && beat <= max_in
                && !ins.iter().any(|&x| (x - beat).abs() < 0.25)
            {
                ins.push(beat);
            }
        }
    }
    if ins.len() > 48 {
        let step = (ins.len() / 42).max(1);
        ins = ins.into_iter().step_by(step).collect();
    }
    if !ins.iter().any(|&x| (x - audible_start_b).abs() < 0.25) {
        ins.push(audible_start_b);
    }
    ins.sort_by(|x, y| x.total_cmp(y));
    ins
}

#[allow(clippy::too_many_arguments)]
fn score_pair(
    a: &TrackAnalysis,
    b: &TrackAnalysis,
    out_a: f64,
    in_b: f64,
    dur: f64,
    audible_end_a: f64,
    audible_start_b: f64,
    tempo: TempoMatch,
    mix_mode: MixMode,
) -> f64 {
    const SAMPLES: usize = 16;
    let speed_b = tempo.b_start_speed as f64;
    let mut clash_sum = 0.0f64;
    let mut clash_max = 0.0f64;
    let mut early_voc_b = 0.0f64;
    let mut total_voc_a = 0.0f64;

    for i in 0..SAMPLES {
        let u = (i as f64 + 0.5) / SAMPLES as f64;
        let t_a = out_a + u * dur;
        let t_b = in_b + u * dur * speed_b;
        let va = a.vocal_at(t_a) as f64;
        let vb = b.vocal_at(t_b) as f64;
        let clash = va * vb;
        clash_sum += clash;
        clash_max = clash_max.max(clash);
        total_voc_a += va;
        if u < 0.45 {
            early_voc_b += vb;
        }
    }
    let mean_clash = clash_sum / SAMPLES as f64;
    let mean_voc_a = total_voc_a / SAMPLES as f64;
    let mean_early_voc_b = early_voc_b / (SAMPLES as f64 * 0.45);
    let end_voc_a = a.mean_vocal_in((out_a + dur - 1.5).max(out_a), out_a + dur) as f64;

    let mut score = 0.0f64;

    // 1. Strongly penalize simultaneous singing and abruptly cutting an active vocal phrase.
    score -= 4.5 * mean_clash;
    score -= 3.2 * clash_max;
    score -= 1.4 * end_voc_a;
    score -= 0.8 * mean_early_voc_b;

    // Reward entering an instrumental or calm breakdown phrase cleanly.
    let rms_p90_a = a.rms_p90().max(1e-5) as f64;
    let rms_before_a = a.mean_rms_in((out_a - 6.0).max(a.window_start_sec), out_a) as f64;
    let rms_after_a = a.mean_rms_in(out_a, out_a + dur.min(6.0)) as f64;
    let breakdown_drop = ((rms_before_a - rms_after_a) / rms_p90_a).clamp(0.0, 0.5);
    score += breakdown_drop * 1.1 + (1.0 - mean_voc_a).max(0.0) * 0.7;

    // 2. Reward snapping both transition ends to Beat This! downbeats / phrase boundaries
    //    plus harmonic key/timbre compatibility across the blend.
    let a_db = near_any(&a.downbeats, out_a, 0.06);
    let b_db = near_any(&b.downbeats, in_b, 0.06);
    score += grid_alignment_bonus(a, out_a);
    score += grid_alignment_bonus(b, in_b);
    if a_db && b_db {
        score += 0.9;
    }
    let phrase_a = a.phrase_boundary_strength(out_a);
    let phrase_b = b.phrase_boundary_strength(in_b);
    score += phrase_a * 1.6 + phrase_b * 1.0;

    let harm = chroma_cosine(
        a.mean_chroma_in(out_a, out_a + dur),
        b.mean_chroma_in(in_b, in_b + dur * speed_b),
    ) as f64;
    score += harm * 1.35;

    if tempo.beat_matched {
        score += 1.2 - ((tempo.b_start_speed - 1.0).abs() as f64) * 3.0;
    }

    // 3. Mode-specific placement balance so Full DJ targets >=50% A -> <=25% B while
    //    allowing Mid Way and Song Context to serve their respective zones cleanly.
    let dur_a = a.track_duration_sec.max(1.0);
    let dur_b = b.track_duration_sec.max(1.0);
    let out_frac = (out_a / dur_a).clamp(0.0, 1.0);
    let in_frac = (in_b / dur_b).clamp(0.0, 1.0);
    let skip_b = (in_b - audible_start_b).max(0.0);

    match mix_mode {
        MixMode::FullDj => {
            if out_frac < 0.50 {
                // Discourage cutting Track A before its halfway point unless heavily warranted.
                let under = (0.50 - out_frac) / 0.25;
                score -= under * under * 2.8;
            } else if out_frac <= 0.88 {
                // Balanced sweet spot past 50% playback (`[0.50 .. 0.88]`, gentle peak around ~0.68).
                let center_dist = (out_frac - 0.68) / 0.18;
                score += 1.25 - center_dist * center_dist * 0.35;
            } else {
                // Squeeze toward the final seconds only when no earlier clean break exists.
                let over = (out_frac - 0.88) / 0.12;
                score -= over * over * 1.9;
            }

            if in_frac <= 0.25 {
                // Track B's first ~25% intro target: gentle bias toward clean early downbeats.
                score += 0.9 - (in_frac / 0.25) * 0.45;
            } else {
                // Progressive cue-skip cost between 25% and 75%.
                let extra = (in_frac - 0.25) / 0.50;
                score -= extra * extra * 1.8;
            }
        }
        MixMode::MidWay => {
            if out_frac <= 0.88 {
                let center_dist = (out_frac - 0.77) / 0.12;
                score += 1.0 - center_dist * center_dist * 0.35;
            } else {
                let over = (out_frac - 0.88) / 0.12;
                score -= over * over * 1.4;
            }
            if in_frac <= 0.25 {
                score -= skip_b * 0.025;
            } else {
                score -= 0.4 + ((in_frac - 0.25) / 0.10).max(0.0) * 0.8;
            }
        }
        MixMode::SongContext => {
            let unused_a = (audible_end_a - (out_a + dur)).max(0.0);
            score -= (unused_a / 14.0).powi(2) * 1.3;
            score -= skip_b * 0.07;
        }
    }

    // 4. Prefer fuller multi-bar transitions over cramped short fades when equally clean.
    score += (dur / 12.0).min(1.0) * 0.7;

    // 5. Penalize letting Track A finish out into silence too early mid-fade.
    let trailing_ratio = a.mean_rms_in(out_a + dur * 0.5, out_a + dur) as f64 / rms_p90_a;
    if trailing_ratio < 0.12 {
        score -= (0.12 - trailing_ratio) * 6.0;
    }

    score
}

fn grid_alignment_bonus(t: &TrackAnalysis, sec: f64) -> f64 {
    if near_any(&t.downbeats, sec, 0.06) {
        2.0
    } else if near_any(&t.beats, sec, 0.06) {
        0.8
    } else {
        0.0
    }
}

fn near_any(pts: &[f64], target: f64, tol: f64) -> bool {
    let idx = pts.partition_point(|&p| p < target);
    let prev = idx.checked_sub(1).is_some_and(|i| (pts[i] - target).abs() <= tol);
    let next = pts.get(idx).is_some_and(|&p| (p - target).abs() <= tol);
    prev || next
}

fn chroma_cosine(a: [f32; 12], b: [f32; 12]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(&x, &y)| x * y).sum();
    dot.clamp(0.0, 1.0)
}

fn build_plan(
    a: &TrackAnalysis,
    b: &TrackAnalysis,
    out_a: f64,
    in_b: f64,
    dur: f64,
    tempo: TempoMatch,
) -> MixPlan {
    // Refine local tempo speed ratio over the specific transition window to avoid bar-8 drift.
    let b_start_speed = if tempo.beat_matched {
        if let (Some(loc_a), Some(loc_b)) = (
            a.local_bpm_near(out_a, out_a + dur),
            b.local_bpm_near(in_b, in_b + dur * tempo.b_start_speed as f64),
        ) {
            let ratio = loc_a / (loc_b * tempo.mult).max(1.0);
            if (ratio - 1.0).abs() <= MAX_TEMPO_WARP {
                ratio as f32
            } else {
                tempo.b_start_speed
            }
        } else {
            tempo.b_start_speed
        }
    } else {
        1.0
    };
    let speed_b = b_start_speed as f64;
    let dur_ms = (dur * 1000.0).round().clamp(3000.0, 20_000.0) as u32;

    // Shift bass crossover earlier if Track B enters with strong early kick/bass.
    let a_bass = a.mean_bass_in(out_a, out_a + dur).max(1e-5);
    let b_bass_early = b.mean_bass_in(in_b, in_b + dur * 0.5 * speed_b);
    let b_bass_late = b.mean_bass_in(in_b + dur * 0.5 * speed_b, in_b + dur * speed_b);
    let bass_ratio = (b_bass_early / (b_bass_early + b_bass_late + 1e-5)).clamp(0.25, 0.75);
    let a_hold_bias = (a.mean_bass_in(out_a + dur * 0.5, out_a + dur) / a_bass).clamp(0.2, 0.8);
    let bass_handoff_pos = (0.50 + 0.14 * a_hold_bias - 0.14 * bass_ratio).clamp(0.32, 0.68);

    // Vocal-aware shaping: when Track B brings vocals early, clear Track A's mid-band space sooner.
    let b_early_voc = b.mean_vocal_in(in_b, in_b + dur * 0.45 * speed_b);
    let a_late_voc = a.mean_vocal_in(out_a + dur * 0.30, out_a + dur);
    let overlap_risk = (b_early_voc * (0.45 + 0.55 * a_late_voc)).clamp(0.0, 1.0);

    let a_hold_frac = if overlap_risk > 0.25 {
        (0.42 - overlap_risk * 0.15).clamp(0.25, 0.42)
    } else {
        (0.45 + 0.08 * a_hold_bias).clamp(0.42, 0.54)
    };
    let b_rise_frac = if b_early_voc > 0.30 { 0.30 } else { 0.22 };
    let vocal_duck_a = (overlap_risk * 0.55).clamp(0.0, 0.45);
    let harm_match = chroma_cosine(
        a.mean_chroma_in(out_a, out_a + dur),
        b.mean_chroma_in(in_b, in_b + dur * speed_b),
    );

    // Sweeps tuned strongly enough to sculpt a genuine club blend instead of a flat fade.
    let a_hpf_hz_end = if tempo.beat_matched {
        760.0 + vocal_duck_a * 480.0
    } else {
        480.0 + vocal_duck_a * 320.0
    };
    let b_lpf_hz_start = if tempo.beat_matched {
        if b_early_voc > 0.35 { 1350.0 } else { 880.0 }
    } else {
        1650.0
    };

    // Hold locked match throughout the entire overlap, then smoothly ease Track B back to 1.0x.
    let (tempo_ramp_delay_ms, tempo_ramp_ms) = if (b_start_speed - 1.0).abs() > 0.002 {
        (dur_ms, 5500)
    } else {
        (0, 0)
    };

    MixPlan {
        out_ms: (out_a * 1000.0).round().max(0.0) as u64,
        in_ms: (in_b * 1000.0).round().max(0.0) as u64,
        duration_ms: dur_ms,
        b_start_speed,
        tempo_ramp_delay_ms,
        tempo_ramp_ms,
        bass_handoff_pos,
        a_hpf_hz_end,
        b_lpf_hz_start,
        a_hold_frac,
        b_rise_frac,
        vocal_duck_a,
        harm_match,
        beat_matched: tempo.beat_matched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_track(
        window_start: f64,
        window_dur: f64,
        track_dur: f64,
        bpm: f64,
        vocal_ranges: &[(f64, f64)],
    ) -> TrackAnalysis {
        let mut beats = Vec::new();
        let mut downbeats = Vec::new();
        let step = 60.0 / bpm;
        let mut t = window_start + 0.5;
        let mut i = 0usize;
        while t < window_start + window_dur - 0.2 {
            beats.push(t);
            if i.is_multiple_of(4) {
                downbeats.push(t);
            }
            t += step;
            i += 1;
        }
        let n_50 = (window_dur * 50.0) as usize;
        let n_umx = (window_dur * 43.066) as usize;
        let mut vocal_activity = vec![0.0f32; n_umx];
        for (idx, v) in vocal_activity.iter_mut().enumerate() {
            let s = window_start + idx as f64 / 43.066;
            if vocal_ranges.iter().any(|&(lo, hi)| s >= lo && s <= hi) {
                *v = 0.95;
            }
        }
        TrackAnalysis {
            window_start_sec: window_start,
            window_end_sec: window_start + window_dur,
            track_duration_sec: track_dur,
            beats,
            downbeats,
            bpm: Some(bpm),
            beat_confidence: 0.95,
            beats_per_bar: 4,
            rms_50hz: vec![0.5; n_50],
            bass_50hz: vec![0.25; n_50],
            chroma_5hz: Vec::new(),
            vocal_activity,
        }
    }

    #[test]
    fn prefers_harmonic_and_phrase_boundary_alignments() {
        let mut a = synthetic_track(50.0, 150.0, 200.0, 120.0, &[]);
        // Phrase breakdown drop right around 120s (60%)
        for i in (70 * 50)..a.rms_50hz.len() {
            a.rms_50hz[i] = 0.28;
            a.bass_50hz[i] = 0.10;
        }
        a.chroma_5hz = (0..(150 * 5)).flat_map(|_| {
            let mut c = [0.0f32; 12];
            c[0] = 1.0;
            c
        }).collect();

        let mut b = synthetic_track(0.0, 150.0, 200.0, 125.0, &[(36.0, 150.0)]);
        b.chroma_5hz = (0..(150 * 5)).flat_map(|_| {
            let mut c = [0.0f32; 12];
            c[0] = 1.0;
            c
        }).collect();

        let plan = plan_transition(&a, &b, MixMode::FullDj).unwrap();
        assert!(plan.beat_matched);
        assert!((plan.b_start_speed - (120.0 / 125.0)).abs() < 0.01);
        assert_eq!(plan.tempo_ramp_delay_ms, plan.duration_ms);
        assert!(plan.harm_match > 0.9);
        assert!(plan.a_hpf_hz_end >= 700.0);
        assert!(plan.b_lpf_hz_start <= 1500.0);
    }

    #[test]
    fn plans_beat_matched_and_avoids_vocal_clash() {
        let a = synthetic_track(180.0, 40.0, 220.0, 124.0, &[(180.0, 204.0)]);
        let b = synthetic_track(0.0, 40.0, 200.0, 120.0, &[(12.0, 40.0)]);

        let plan = plan_transition(&a, &b, MixMode::SongContext).expect("expected valid mix plan");
        assert!(plan.beat_matched);
        assert!((plan.b_start_speed - (124.0 / 120.0)).abs() < 0.01);
        let out_sec = plan.out_ms as f64 / 1000.0;
        let in_sec = plan.in_ms as f64 / 1000.0;
        assert!(out_sec >= 200.0, "expected outro mix, got {out_sec}");
        assert!(in_sec <= 4.0, "expected clean intro cue, got {in_sec}");
    }

    #[test]
    fn full_dj_mode_mixes_after_halfway_into_early_intro() {
        // 200 s tracks -> ending 75% of A (50..200 s), starting 75% of B (0..150 s).
        // Track A has vocals except clean breakdown at 112..138 s (56%..69%).
        // Track B has an 18 s instrumental intro (0..18 s, 0%..9%), then vocals everywhere after.
        let a = synthetic_track(50.0, 150.0, 200.0, 120.0, &[(50.0, 112.0), (138.0, 200.0)]);
        let b = synthetic_track(0.0, 150.0, 200.0, 120.0, &[(18.0, 150.0)]);

        let plan = plan_transition(&a, &b, MixMode::FullDj).expect("expected Full DJ plan");
        let out_sec = plan.out_ms as f64 / 1000.0;
        let in_sec = plan.in_ms as f64 / 1000.0;
        assert!(
            (100.0..=140.0).contains(&out_sec),
            "Full DJ should transition in the post-50% breakdown (got {out_sec}s)"
        );
        assert!(
            in_sec <= 50.0,
            "Full DJ should mix into Track B's first ~25% (got {in_sec}s)"
        );
    }

    #[test]
    fn mid_way_and_song_context_respect_search_bounds() {
        // 200 s tracks -> Mid Way searches >= 67% (134..200 s) on A, <= 33% (0..66 s) on B.
        let a_mid = synthetic_track(134.0, 66.0, 200.0, 120.0, &[(134.0, 152.0), (170.0, 200.0)]);
        let b_mid = synthetic_track(0.0, 66.0, 200.0, 120.0, &[(22.0, 66.0)]);
        let p_mid = plan_transition(&a_mid, &b_mid, MixMode::MidWay).unwrap();
        let out_mid = p_mid.out_ms as f64 / 1000.0;
        assert!((134.0..=170.0).contains(&out_mid), "MidWay out={out_mid}");
        assert!((p_mid.in_ms as f64 / 1000.0) <= 66.0);

        let a_song = synthetic_track(155.0, 45.0, 200.0, 120.0, &[(155.0, 178.0)]);
        let b_song = synthetic_track(0.0, 30.0, 200.0, 120.0, &[(16.0, 30.0)]);
        let p_song = plan_transition(&a_song, &b_song, MixMode::SongContext).unwrap();
        let out_song = p_song.out_ms as f64 / 1000.0;
        assert!(out_song >= 175.0, "SongContext out={out_song}");
    }

    #[test]
    fn handles_half_time_octave_equivalence_and_extreme_mismatch() {
        let a = synthetic_track(100.0, 40.0, 140.0, 140.0, &[]);
        let b_half = synthetic_track(0.0, 40.0, 140.0, 70.0, &[]);
        let p_half = plan_transition(&a, &b_half, MixMode::SongContext).unwrap();
        assert!(p_half.beat_matched);
        assert!((p_half.b_start_speed - 1.0).abs() < 0.01);

        let b_far = synthetic_track(0.0, 40.0, 140.0, 95.0, &[]);
        let p_far = plan_transition(&a, &b_far, MixMode::SongContext).unwrap();
        assert!(!p_far.beat_matched);
        assert!((p_far.b_start_speed - 1.0).abs() < 1e-4);
    }

    #[test]
    fn skips_leading_digital_silence_on_track_b() {
        let a = synthetic_track(100.0, 40.0, 140.0, 120.0, &[]);
        let mut b = synthetic_track(0.0, 40.0, 140.0, 120.0, &[]);
        for v in &mut b.rms_50hz[..150] {
            *v = 0.0;
        }
        let plan = plan_transition(&a, &b, MixMode::SongContext).unwrap();
        assert!(plan.in_ms >= 2800, "expected silent intro skipped, got {}ms", plan.in_ms);
    }
}
