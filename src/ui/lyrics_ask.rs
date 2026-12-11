//! When the playing song's lyrics are asked for. On screen, at once. Otherwise a song
//! skipped within a moment never asks (the lyrics service gets nothing for it), one that
//! plays on asks after `SETTLE` so its lyrics are there when they're opened, and with the
//! window minimized or in the tray, or paused before it started, nothing asks until the
//! window is back or Play is pressed.

use std::time::{Duration, Instant};

use crate::model::Track;

/// How long a song plays, its lyrics nowhere on screen, before they're asked for anyway.
pub const SETTLE: Duration = Duration::from_millis(2500);

/// An asked-for song's lyrics that haven't come yet are on their way for this long: the
/// same song wanted again meanwhile (its song version turned out to be itself, say) isn't
/// asked for twice. Longer than a lookup waits for a song's length (15 s).
const ON_THE_WAY: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct LyricsAsk {
    /// The song whose lyrics are wanted and not asked for yet, since when.
    pending: Option<(Track, Instant)>,
    /// The song last asked for, and when, while it's still the one wanted.
    asked: Option<(String, Instant)>,
    /// The window was hidden last frame.
    hidden: bool,
}

/// What the window shows this frame.
#[derive(Clone, Copy, Default)]
pub struct Seen {
    /// Lyrics are on screen: now playing on its lyrics (or a video's line), or the mini
    /// player in its lyrics mode.
    pub on_screen: bool,
    /// Minimized, or hidden in the tray.
    pub hidden: bool,
    /// A song is playing or loading, not paused.
    pub playing: bool,
}

#[derive(Debug, PartialEq)]
pub enum Due {
    /// Ask for this song's lyrics now.
    Now(Track),
    /// Look again after this long.
    After(Duration),
    /// Nothing to ask for until something changes (a frame comes with it).
    Wait,
}

impl LyricsAsk {
    /// `track` is the one playing now. False when its lyrics are wanted already: waiting to
    /// be asked for, or asked for and loaded (`loaded`) or on their way.
    pub fn want(&mut self, track: Track, loaded: bool, now: Instant) -> bool {
        if self.pending.as_ref().is_some_and(|(t, _)| t.id == track.id) {
            return false;
        }
        if self.asked.as_ref().is_some_and(|(id, at)| *id == track.id && (loaded || now.duration_since(*at) < ON_THE_WAY)) {
            return false;
        }
        self.asked = None;
        self.pending = Some((track, now));
        true
    }

    /// Every frame: the song to ask for now, or when to look again.
    pub fn poll(&mut self, now: Instant, seen: Seen) -> Due {
        let restored = std::mem::replace(&mut self.hidden, seen.hidden) && !seen.hidden;
        let Some((_, since)) = &self.pending else { return Due::Wait };
        if seen.hidden {
            return Due::Wait;
        }
        let waited = now.duration_since(*since);
        if seen.on_screen || (seen.playing && (restored || waited >= SETTLE)) {
            let (track, _) = self.pending.take().expect("pending was checked above");
            self.asked = Some((track.id.clone(), now));
            return Due::Now(track);
        }
        if seen.playing { Due::After(SETTLE - waited) } else { Due::Wait }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track { id: id.into(), ..Default::default() }
    }

    const PLAYING: Seen = Seen { on_screen: false, hidden: false, playing: true };
    const ON_SCREEN: Seen = Seen { on_screen: true, hidden: false, playing: true };
    const HIDDEN: Seen = Seen { on_screen: false, hidden: true, playing: true };
    const PAUSED: Seen = Seen { on_screen: false, hidden: false, playing: false };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn lyrics_on_screen_are_asked_for_at_once() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        assert!(ask.want(track("a"), false, t0));
        assert_eq!(ask.poll(t0, ON_SCREEN), Due::Now(track("a")));
        assert_eq!(ask.poll(t0 + ms(10), ON_SCREEN), Due::Wait);
    }

    #[test]
    fn off_screen_a_song_asks_after_settling_and_skipped_ones_never() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), false, t0);
        assert_eq!(ask.poll(t0, PLAYING), Due::After(SETTLE));
        assert_eq!(ask.poll(t0 + ms(1000), PLAYING), Due::After(ms(1500)));
        // Skipped before it settled: "a" is never asked for, and "b" starts its own wait.
        ask.want(track("b"), false, t0 + ms(2000));
        assert_eq!(ask.poll(t0 + ms(2600), PLAYING), Due::After(ms(1900)));
        ask.want(track("c"), false, t0 + ms(3000));
        assert_eq!(ask.poll(t0 + ms(5400), PLAYING), Due::After(ms(100)));
        assert_eq!(ask.poll(t0 + ms(5500), PLAYING), Due::Now(track("c")));
        assert_eq!(ask.poll(t0 + ms(9000), PLAYING), Due::Wait);
    }

    #[test]
    fn opening_the_lyrics_while_settling_asks_at_once() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), false, t0);
        assert_eq!(ask.poll(t0 + ms(500), PLAYING), Due::After(ms(2000)));
        assert_eq!(ask.poll(t0 + ms(600), ON_SCREEN), Due::Now(track("a")));
    }

    #[test]
    fn hidden_nothing_is_asked_until_the_window_is_back() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.poll(t0, HIDDEN);
        ask.want(track("a"), false, t0);
        assert_eq!(ask.poll(t0 + ms(100), HIDDEN), Due::Wait);
        // Songs come and go in the tray: none of them asks.
        ask.want(track("b"), false, t0 + ms(60_000));
        assert_eq!(ask.poll(t0 + ms(600_000), HIDDEN), Due::Wait);
        // Back, playing, the song had long started: at once, even only a moment after a new one.
        ask.want(track("c"), false, t0 + ms(600_000));
        assert_eq!(ask.poll(t0 + ms(600_100), PLAYING), Due::Now(track("c")));
    }

    #[test]
    fn paused_at_the_start_waits_for_play_or_the_lyrics() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), false, t0);
        assert_eq!(ask.poll(t0 + ms(60_000), PAUSED), Due::Wait);
        // Play: the song had waited long enough.
        assert_eq!(ask.poll(t0 + ms(61_000), PLAYING), Due::Now(track("a")));
        // Paused, the lyrics opened: at once.
        ask.want(track("b"), false, t0 + ms(70_000));
        assert_eq!(ask.poll(t0 + ms(70_100), PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(70_200), Seen { on_screen: true, ..PAUSED }), Due::Now(track("b")));
        // The window back with the song still paused: it waits on.
        ask.poll(t0 + ms(80_000), HIDDEN);
        ask.want(track("c"), false, t0 + ms(80_000));
        assert_eq!(ask.poll(t0 + ms(90_000), PAUSED), Due::Wait);
    }

    #[test]
    fn the_same_song_wanted_again_is_not_asked_twice() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), false, t0);
        assert!(!ask.want(track("a"), false, t0 + ms(100)), "still waiting");
        assert_eq!(ask.poll(t0 + ms(200), ON_SCREEN), Due::Now(track("a")));
        assert!(!ask.want(track("a"), false, t0 + ms(300)), "on its way");
        assert!(!ask.want(track("a"), true, t0 + ms(600_000)), "loaded");
        // Not loaded long after it was asked for (the answer went missing): asked again.
        assert!(ask.want(track("a"), false, t0 + ms(600_000)));
        // Another song in between: "a" is asked for again when it comes back.
        ask.poll(t0 + ms(600_000), ON_SCREEN);
        ask.want(track("b"), false, t0 + ms(600_100));
        assert!(ask.want(track("a"), true, t0 + ms(600_200)));
    }
}
