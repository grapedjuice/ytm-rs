//! Transition planning: selects beat-aligned, vocal-clash-free mix windows and curves.

use super::analysis::TrackAnalysis;

/// Maximum tempo ratio warp allowed during beat-matched handoff (±12%).
const MAX_TEMPO_WARP: f64 = 0.12;
const MIN_MIX_SECS: f64 = 3.0;
const MAX_MIX_SECS: f64 = 16.0;
const MAX_INTRO_SKIP_SECS: f64 = 16.0;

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
    /// Normalized transition progress `[0.35..0.65]` centered for the bass handoff crossover.
    pub bass_handoff_pos: f32,
    /// Final high-pass cutoff (Hz) swept on outgoing Track A mids/highs by transition end.
    pub a_hpf_hz_end: f32,
    /// Initial low-pass cutoff (Hz) on incoming Track B that opens smoothly to full band.
    pub b_lpf_hz_start: f32,
    /// True when Beat This! beat grids aligned and tempos matched musically.
    pub beat_matched: bool,
}

#[derive(Clone, Copy)]
struct TempoMatch {
    beat_matched: bool,
    b_start_speed: f32,
    bpm_a: Option<f64>,
}

/// Plan a DJ-style transition between Track A's analyzed tail and Track B's analyzed intro.
pub fn plan_transition(a: &TrackAnalysis, b: &TrackAnalysis) -> Option<MixPlan> {
    let audible_end_a = a.audible_end().clamp(a.window_start_sec, a.track_duration_sec);
    let audible_start_b = b.audible_start().clamp(0.0, b.track_duration_sec.min(b.window_end_sec));

    if audible_end_a < MIN_MIX_SECS + 1.0 || b.track_duration_sec < MIN_MIX_SECS + 1.0 {
        return None;
    }

    let tempo = select_tempo_match(a, b);
    let max_dur_from_lengths = (a.track_duration_sec * 0.30)
        .min(b.track_duration_sec * 0.30)
        .min(MAX_MIX_SECS);
    if max_dur_from_lengths < MIN_MIX_SECS {
        return None;
    }

    let durations = candidate_durations(tempo, a.beats_per_bar, max_dur_from_lengths);
    let in_candidates = collect_in_candidates(b, audible_start_b);

    let mut best: Option<(f64, MixPlan)> = None;

    for &dur in &durations {
        let out_candidates = collect_out_candidates(a, audible_end_a, dur);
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
                if in_b + span_b > b.window_end_sec.min(b.track_duration_sec) {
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
                );
                if best.as_ref().is_none_or(|(best_s, _)| score > *best_s) {
                    best = Some((
                        score,
                        build_plan(a, b, out_a, in_b, dur, tempo),
                    ));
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
        };
    };
    if a.beat_confidence < 0.35 || b.beat_confidence < 0.35 || bpm_b <= 0.0 {
        return TempoMatch {
            beat_matched: false,
            b_start_speed: 1.0,
            bpm_a: None,
        };
    }

    // Check 0.5x, 1.0x, and 2.0x metrical multipliers so half-time / double-time grooves pair.
    let mut best_ratio = 1.0f64;
    let mut best_err = f64::INFINITY;
    for mult in [1.0, 0.5, 2.0] {
        let eff_b = bpm_b * mult;
        let ratio = bpm_a / eff_b;
        let err = (ratio - 1.0).abs();
        if err < best_err {
            best_err = err;
            best_ratio = ratio;
        }
    }

    if best_err <= MAX_TEMPO_WARP {
        TempoMatch {
            beat_matched: true,
            b_start_speed: best_ratio as f32,
            bpm_a: Some(bpm_a),
        }
    } else {
        TempoMatch {
            beat_matched: false,
            b_start_speed: 1.0,
            bpm_a: None,
        }
    }
}

fn candidate_durations(tempo: TempoMatch, beats_per_bar: u32, max_dur: f64) -> Vec<f64> {
    let mut durs = Vec::new();
    if tempo.beat_matched
        && let Some(bpm_a) = tempo.bpm_a
    {
        let beat_sec = 60.0 / bpm_a;
        let bar_beats = beats_per_bar.clamp(3, 4) as f64;
        for bars in [4.0, 2.0, 3.0] {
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
        for d in [6.0, 4.5, 8.0, 3.5] {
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

fn collect_out_candidates(a: &TrackAnalysis, audible_end_a: f64, dur: f64) -> Vec<f64> {
    let earliest = (audible_end_a - dur - 24.0).max(a.window_start_sec);
    let latest = (audible_end_a - dur).max(earliest);
    let mut out = Vec::new();

    for &db in &a.downbeats {
        if db >= earliest && db <= latest {
            out.push(db);
        }
    }
    if out.len() < 3 {
        for &b in &a.beats {
            if b >= earliest && b <= latest && !out.iter().any(|&x| (x - b).abs() < 0.25) {
                out.push(b);
            }
        }
    }
    // Always include a clean anchor aligned directly against audible_end_a.
    let tail_anchor = (audible_end_a - dur).max(a.window_start_sec);
    if !out.iter().any(|&x| (x - tail_anchor).abs() < 0.25) {
        out.push(tail_anchor);
    }
    if out.len() < 4 {
        let steps = 5;
        let span = (latest - earliest).max(0.0);
        for i in 0..=steps {
            let t = earliest + span * (i as f64 / steps as f64);
            if !out.iter().any(|&x| (x - t).abs() < 0.35) {
                out.push(t);
            }
        }
    }
    out.sort_by(|x, y| x.total_cmp(y));
    out
}

fn collect_in_candidates(b: &TrackAnalysis, audible_start_b: f64) -> Vec<f64> {
    let max_in = (audible_start_b + MAX_INTRO_SKIP_SECS).min(b.track_duration_sec * 0.35);
    let mut ins = Vec::new();
    for &db in &b.downbeats {
        if db >= (audible_start_b - 0.15).max(0.0) && db <= max_in {
            ins.push(db);
        }
    }
    if ins.len() < 2 {
        for &beat in &b.beats {
            if beat >= (audible_start_b - 0.10).max(0.0)
                && beat <= max_in
                && !ins.iter().any(|&x| (x - beat).abs() < 0.25)
            {
                ins.push(beat);
            }
        }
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
) -> f64 {
    const SAMPLES: usize = 16;
    let speed_b = tempo.b_start_speed as f64;
    let mut clash_sum = 0.0f64;
    let mut clash_max = 0.0f64;
    let mut early_voc_b = 0.0f64;

    for i in 0..SAMPLES {
        let u = (i as f64 + 0.5) / SAMPLES as f64;
        let t_a = out_a + u * dur;
        let t_b = in_b + u * dur * speed_b;
        let va = a.vocal_at(t_a) as f64;
        let vb = b.vocal_at(t_b) as f64;
        let clash = va * vb;
        clash_sum += clash;
        clash_max = clash_max.max(clash);
        if u < 0.45 {
            early_voc_b += vb;
        }
    }
    let mean_clash = clash_sum / SAMPLES as f64;
    let mean_early_voc_b = early_voc_b / (SAMPLES as f64 * 0.45);
    let end_voc_a = a.mean_vocal_in((out_a + dur - 1.5).max(out_a), out_a + dur) as f64;

    let mut score = 0.0f64;

    // 1. Strongly penalize simultaneous singing and abruptly cutting a vocal phrase.
    score -= 4.5 * mean_clash;
    score -= 3.0 * clash_max;
    score -= 1.2 * end_voc_a;
    score -= 0.7 * mean_early_voc_b;

    // 2. Reward snapping both transition ends to Beat This! downbeats / beats.
    score += grid_alignment_bonus(a, out_a);
    score += grid_alignment_bonus(b, in_b);
    if tempo.beat_matched {
        score += 1.0 - ((tempo.b_start_speed - 1.0).abs() as f64) * 3.0;
    }

    // 3. Preserve song tail / intro: prefer mixing close to `audible_end_a` and early in Track B
    //    unless vocal clash makes an earlier instrumental bar much cleaner.
    let unused_a = (audible_end_a - (out_a + dur)).max(0.0);
    score -= (unused_a / 14.0).powi(2) * 1.3;
    let skip_b = (in_b - audible_start_b).max(0.0);
    score -= skip_b * 0.07;

    // 4. Prefer fuller 4-bar / 6-second mixes over cramped 3-second cuts when clean.
    score += (dur / 10.0).min(1.0) * 0.6;

    // 5. Penalize letting Track A finish out into silence too early mid-fade.
    let trailing_ratio = (a.mean_rms_in(out_a + dur * 0.5, out_a + dur)
        / a.rms_p90().max(1e-5)) as f64;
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

fn build_plan(
    a: &TrackAnalysis,
    b: &TrackAnalysis,
    out_a: f64,
    in_b: f64,
    dur: f64,
    tempo: TempoMatch,
) -> MixPlan {
    let speed_b = tempo.b_start_speed as f64;
    let dur_ms = (dur * 1000.0).round().clamp(3000.0, 16_000.0) as u32;

    // Shift bass crossover earlier if Track B enters with stronger bass early on.
    let a_bass = a.mean_bass_in(out_a, out_a + dur).max(1e-5);
    let b_bass_early = b.mean_bass_in(in_b, in_b + dur * 0.5 * speed_b);
    let b_bass_late = b.mean_bass_in(in_b + dur * 0.5 * speed_b, in_b + dur * speed_b);
    let bass_ratio = (b_bass_early / (b_bass_early + b_bass_late + 1e-5))
        .clamp(0.25, 0.75);
    let a_hold_bias = (a.mean_bass_in(out_a + dur * 0.5, out_a + dur) / a_bass).clamp(0.2, 0.8);
    let bass_handoff_pos = (0.50 + 0.12 * a_hold_bias - 0.12 * bass_ratio).clamp(0.35, 0.65);

    let (tempo_ramp_delay_ms, tempo_ramp_ms) = if (tempo.b_start_speed - 1.0).abs() > 0.002 {
        ((dur_ms as f32 * 0.85) as u32, 4500)
    } else {
        (0, 0)
    };

    MixPlan {
        out_ms: (out_a * 1000.0).round().max(0.0) as u64,
        in_ms: (in_b * 1000.0).round().max(0.0) as u64,
        duration_ms: dur_ms,
        b_start_speed: tempo.b_start_speed,
        tempo_ramp_delay_ms,
        tempo_ramp_ms,
        bass_handoff_pos,
        a_hpf_hz_end: if tempo.beat_matched { 360.0 } else { 240.0 },
        b_lpf_hz_start: if tempo.beat_matched { 3200.0 } else { 4200.0 },
        beat_matched: tempo.beat_matched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_track(
        start: f64,
        dur: f64,
        bpm: f64,
        vocal_ranges: &[(f64, f64)],
    ) -> TrackAnalysis {
        let mut beats = Vec::new();
        let mut downbeats = Vec::new();
        let step = 60.0 / bpm;
        let mut t = start + 0.5;
        let mut i = 0usize;
        while t < start + dur - 0.2 {
            beats.push(t);
            if i.is_multiple_of(4) {
                downbeats.push(t);
            }
            t += step;
            i += 1;
        }
        let n_50 = (dur * 50.0) as usize;
        let n_umx = (dur * 43.066) as usize;
        let mut vocal_activity = vec![0.0f32; n_umx];
        for (idx, v) in vocal_activity.iter_mut().enumerate() {
            let s = start + idx as f64 / 43.066;
            if vocal_ranges.iter().any(|&(lo, hi)| s >= lo && s <= hi) {
                *v = 0.95;
            }
        }
        TrackAnalysis {
            window_start_sec: start,
            window_end_sec: start + dur,
            track_duration_sec: start + dur,
            beats,
            downbeats,
            bpm: Some(bpm),
            beat_confidence: 0.95,
            beats_per_bar: 4,
            rms_50hz: vec![0.5; n_50],
            bass_50hz: vec![0.25; n_50],
            vocal_activity,
        }
    }

    #[test]
    fn plans_beat_matched_and_avoids_vocal_clash() {
        // Track A 180s..220s (124 BPM), singing ends at 204s followed by instrumental outro.
        let a = synthetic_track(180.0, 40.0, 124.0, &[(180.0, 204.0)]);
        // Track B 0s..40s (120 BPM), 12s instrumental intro then chorus vocals.
        let b = synthetic_track(0.0, 40.0, 120.0, &[(12.0, 40.0)]);

        let plan = plan_transition(&a, &b).expect("expected valid mix plan");
        assert!(plan.beat_matched);
        // Track B should start sped up ~124/120 = 1.0333x
        assert!((plan.b_start_speed - (124.0 / 120.0)).abs() < 0.01);
        // Should avoid starting mix right in the heavy singing zone of A + singing zone of B
        let out_sec = plan.out_ms as f64 / 1000.0;
        let in_sec = plan.in_ms as f64 / 1000.0;
        assert!(out_sec >= 200.0, "expected outro mix, got {out_sec}");
        assert!(in_sec <= 4.0, "expected clean intro cue, got {in_sec}");
    }

    #[test]
    fn handles_half_time_octave_equivalence_and_extreme_mismatch() {
        let a = synthetic_track(100.0, 40.0, 140.0, &[]);
        let b_half = synthetic_track(0.0, 40.0, 70.0, &[]);
        let p_half = plan_transition(&a, &b_half).unwrap();
        assert!(p_half.beat_matched);
        assert!((p_half.b_start_speed - 1.0).abs() < 0.01);

        let b_far = synthetic_track(0.0, 40.0, 95.0, &[]);
        let p_far = plan_transition(&a, &b_far).unwrap();
        assert!(!p_far.beat_matched);
        assert!((p_far.b_start_speed - 1.0).abs() < 1e-4);
    }

    #[test]
    fn skips_leading_digital_silence_on_track_b() {
        let a = synthetic_track(100.0, 40.0, 120.0, &[]);
        let mut b = synthetic_track(0.0, 40.0, 120.0, &[]);
        // First 3.0 seconds of B are silent.
        for v in &mut b.rms_50hz[..150] {
            *v = 0.0;
        }
        let plan = plan_transition(&a, &b).unwrap();
        assert!(plan.in_ms >= 2800, "expected silent intro skipped, got {}ms", plan.in_ms);
    }
}
