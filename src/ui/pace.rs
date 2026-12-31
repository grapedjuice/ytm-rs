//! Frame pacing: no more frames than the screen can show.
//!
//! Vsync holds frames to the refresh rate, unless the graphics driver is set to force it
//! off (NVIDIA's "Vertical sync: Off"): then every input event is a frame, ~1000 fps
//! with a 1000 Hz mouse (issue #71).

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static STATE: Mutex<Option<Pace>> = Mutex::new(None);

struct Pace {
    last: Instant,
    gap: Option<Duration>,
    gap_checked: Instant,
    window: Instant,
    frames: u32,
    worst: Duration,
}

/// Waits out the rest of the gap since the last frame. The gap is a little under one
/// refresh, so a working vsync sets the pace and this never waits. Only where the app
/// can ask the refresh rate (Windows); elsewhere a guess could hold back a faster screen.
///
/// eframe has no hook after a frame is shown, so the wait comes after input is read:
/// input that arrives meanwhile shows a frame later, about what vsync costs anyway.
///
/// Dev hooks: YTM_FPS=<hz> holds each frame to exactly 1/<hz> s instead, as vsync does
/// on a visible window of that refresh rate (test windows sit off-screen, where Windows
/// gives them ~21 fps); YTM_FPS_LOG logs the rate reached every 5 s.
pub(super) fn frame(ctx: &egui::Context) {
    // A second pass in the same frame is no new frame.
    if ctx.current_pass_index() > 0 {
        return;
    }
    static DEV_HZ: OnceLock<Option<f64>> = OnceLock::new();
    let dev_hz = *DEV_HZ.get_or_init(|| std::env::var("YTM_FPS").ok().and_then(|v| v.parse().ok()));
    let gap = || match dev_hz {
        Some(hz) => Some(Duration::from_secs_f64(1.0 / hz)),
        None => crate::fullscreen::refresh_rate().map(|hz| Duration::from_secs_f64(0.9 / hz)),
    };
    let mut st = STATE.lock().unwrap();
    let now = Instant::now();
    let p = st.get_or_insert_with(|| Pace { last: now, gap: gap(), gap_checked: now, window: now, frames: 0, worst: Duration::ZERO });
    // The window may have moved to a screen with another refresh rate.
    if now - p.gap_checked >= Duration::from_secs(1) {
        p.gap = gap();
        p.gap_checked = now;
    }
    if let Some(next) = p.gap.map(|g| p.last + g)
        && next > now
    {
        std::thread::sleep(next - now);
    }
    let start = Instant::now();
    p.worst = p.worst.max(start - p.last);
    p.last = start;
    p.frames += 1;
    let span = p.last.duration_since(p.window).as_secs_f64();
    if span >= 5.0 {
        if std::env::var_os("YTM_FPS_LOG").is_some() {
            log::info!("fps {:.1}, longest frame {} ms", p.frames as f64 / span, p.worst.as_millis());
        }
        p.window = p.last;
        p.frames = 0;
        p.worst = Duration::ZERO;
    }
}

/// Asks for the next frame `gap` after this one began. A delay given to egui counts from
/// the moment it's asked, partway through the frame, so a whole frame's work and the
/// drawing would add to it and miss the screen's refresh.
pub(super) fn repaint_after(ctx: &egui::Context, gap: Duration) {
    let began = STATE.lock().unwrap().as_ref().map_or_else(Instant::now, |p| p.last);
    ctx.request_repaint_after(gap.saturating_sub(began.elapsed()));
}

/// [`playback_gap`] with nothing moving but the progress line and the time, its longest.
pub(super) const STILL_GAP: Duration = Duration::from_millis(100);

/// How long after one frame the next is due while a song plays, or Now playing opens or closes.
pub(super) fn playback_gap(high_refresh: bool, still: bool) -> Duration {
    if high_refresh {
        least_gap(true)
    } else if still {
        // Browsing with nothing moving but the progress line and the time: the line
        // moves a few pixels a second, about one a frame at 10 fps.
        STILL_GAP
    } else {
        // The progress line and the time glide with the extrapolated position
        // (`position_smooth`), which needs a frame to show each step: at 4 fps it stepped.
        // A line a few pixels a second needs no more than the now-playing view's 30.
        Duration::from_millis(33)
    }
}

/// The least time between frames nobody is clicking, typing or scrolling for. With "High
/// refresh rate" the screen sets the pace, through vsync or [`frame`]: waiting for a time of
/// our own as well would miss some of its refreshes. The 1 ms only stops a screen without
/// vsync from drawing as fast as it can; it's less than a refresh on any screen there is.
fn least_gap(high_refresh: bool) -> Duration {
    Duration::from_millis(if high_refresh { 1 } else { 16 })
}

/// How much longer a frame has to wait, `since` the last one. `acting`: the listener is
/// doing something that wants every frame.
pub(super) fn hold(high_refresh: bool, acting: bool, since: Duration) -> Option<Duration> {
    if acting { None } else { least_gap(high_refresh).checked_sub(since) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn off_keeps_the_lower_rates() {
        assert_eq!(playback_gap(false, false), MS(33));
        assert_eq!(playback_gap(false, true), MS(100));
        assert_eq!(hold(false, false, MS(6)), Some(MS(10)));
        assert_eq!(hold(false, false, MS(17)), None);
    }

    /// Frames begin one refresh apart: nothing of ours may ask one to wait past the next.
    #[test]
    fn high_refresh_leaves_the_pace_to_the_screen() {
        for hz in [60.0, 75.0, 120.0, 144.0, 165.0, 240.0, 360.0, 540.0, 750.0] {
            let refresh = Duration::from_secs_f64(1.0 / hz);
            assert_eq!(hold(true, false, refresh), None, "{hz} Hz");
            for still in [false, true] {
                assert!(playback_gap(true, still) < refresh, "{hz} Hz");
            }
        }
    }

    #[test]
    fn high_refresh_without_vsync_is_still_held() {
        assert_eq!(hold(true, false, Duration::ZERO), Some(MS(1)));
        assert_eq!(hold(true, false, Duration::from_micros(400)), Some(Duration::from_micros(600)));
    }

    #[test]
    fn a_click_or_scroll_never_waits() {
        for high_refresh in [false, true] {
            assert_eq!(hold(high_refresh, true, Duration::ZERO), None);
        }
    }

    /// The switch in Settings is the one the pacing goes by.
    #[test]
    fn the_setting_reaches_the_pacing() {
        assert!(include_str!("pages.rs").contains("toggle(ui, &mut app.high_refresh,"));
        let app = include_str!("mod.rs");
        for used in ["pace::playback_gap(self.high_refresh,", "&mut self.full_rate_frame), self.high_refresh)", "pace::hold(high_refresh,"] {
            assert!(app.contains(used), "{used}");
        }
    }
}
