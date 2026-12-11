//! When the playing song's lyrics are asked for. On screen, at once. Otherwise a song
//! skipped within a moment never asks (the lyrics service gets nothing for it), one that
//! plays on asks after `SETTLE` of being heard so its lyrics are there when they're
//! opened, and with the window minimized or in the tray, or paused before it started,
//! nothing asks until the window is back or Play is pressed.

use std::time::{Duration, Instant};

use crate::model::Track;

/// How long a song is heard, its lyrics nowhere on screen, before they're asked for
/// anyway. Paused or buffering doesn't count.
pub const SETTLE: Duration = Duration::from_millis(2500);

/// An asked-for song's lyrics that haven't come yet are on their way for this long: the
/// same song wanted again meanwhile (its song version turned out to be itself, say) isn't
/// asked for twice. Longer than a lookup waits for a song's length (15 s).
const ON_THE_WAY: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct LyricsAsk {
    /// The song whose lyrics are wanted and not asked for yet.
    pending: Option<Pending>,
    /// The song last asked for, and when, while it's still the one wanted.
    asked: Option<(String, Instant)>,
    /// The window was hidden last frame.
    hidden: bool,
}

struct Pending {
    track: Track,
    /// How long it's been heard so far.
    heard: Duration,
    /// The last frame it was heard at: the time since then counts at the next one that
    /// hears it too.
    tick: Option<Instant>,
    /// The window was hidden while it waited: it asks as soon as it's heard with the
    /// window back.
    back: bool,
}

/// What the window shows this frame.
#[derive(Clone, Copy, Default)]
pub struct Seen {
    /// Lyrics are on screen: now playing on its lyrics (or a video's line), or the mini
    /// player in its lyrics mode.
    pub on_screen: bool,
    /// Minimized, or hidden in the tray.
    pub hidden: bool,
    /// The song is heard: playing, not paused and not buffering.
    pub playing: bool,
}

/// What the app holds for the song wanted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// Its lyrics.
    Lyrics,
    /// Its answer came back empty: no lyrics, or a lookup that failed (offline, say).
    Empty,
    /// Nothing yet.
    Nothing,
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
    /// be asked for, or asked for and held (`held`) or on their way. An empty answer is
    /// asked for again, once each time the song's wanted: the lookup may have failed.
    pub fn want(&mut self, track: Track, held: Held, now: Instant) -> bool {
        if self.pending.as_ref().is_some_and(|p| p.track.id == track.id) {
            return false;
        }
        let kept = |at: Instant| match held {
            Held::Lyrics => true,
            Held::Empty => false,
            Held::Nothing => now.duration_since(at) < ON_THE_WAY,
        };
        if self.asked.as_ref().is_some_and(|(id, at)| *id == track.id && kept(*at)) {
            return false;
        }
        self.asked = None;
        self.pending = Some(Pending { track, heard: Duration::ZERO, tick: None, back: self.hidden });
        true
    }

    /// `video_id`'s lyrics were just asked for elsewhere (Settings, as NetEase is switched
    /// on): not asked for again when it's due, or wanted again.
    pub fn asked_elsewhere(&mut self, video_id: &str, now: Instant) {
        if self.pending.as_ref().is_some_and(|p| p.track.id == video_id) {
            self.pending = None;
        }
        self.asked = Some((video_id.to_owned(), now));
    }

    /// Every frame: the song to ask for now, or when to look again.
    pub fn poll(&mut self, now: Instant, seen: Seen) -> Due {
        self.hidden = seen.hidden;
        let Some(p) = &mut self.pending else { return Due::Wait };
        if seen.hidden {
            p.back = true;
            p.tick = None;
            return Due::Wait;
        }
        if seen.playing {
            if let Some(tick) = p.tick {
                p.heard += now.saturating_duration_since(tick);
            }
            p.tick = Some(now);
        } else {
            p.tick = None;
        }
        if seen.on_screen || (seen.playing && (p.back || p.heard >= SETTLE)) {
            let track = self.pending.take().expect("pending was checked above").track;
            self.asked = Some((track.id.clone(), now));
            return Due::Now(track);
        }
        if seen.playing { Due::After(SETTLE - p.heard) } else { Due::Wait }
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
    /// Paused, or buffering: not heard.
    const PAUSED: Seen = Seen { on_screen: false, hidden: false, playing: false };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn lyrics_on_screen_are_asked_for_at_once() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        assert!(ask.want(track("a"), Held::Nothing, t0));
        assert_eq!(ask.poll(t0, ON_SCREEN), Due::Now(track("a")));
        assert_eq!(ask.poll(t0 + ms(10), ON_SCREEN), Due::Wait);
    }

    #[test]
    fn off_screen_a_song_asks_after_settling_and_skipped_ones_never() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        assert_eq!(ask.poll(t0, PLAYING), Due::After(SETTLE));
        assert_eq!(ask.poll(t0 + ms(1000), PLAYING), Due::After(ms(1500)));
        // Skipped before it settled: "a" is never asked for, and "b" starts its own wait.
        ask.want(track("b"), Held::Nothing, t0 + ms(2000));
        assert_eq!(ask.poll(t0 + ms(2000), PLAYING), Due::After(SETTLE));
        assert_eq!(ask.poll(t0 + ms(2600), PLAYING), Due::After(ms(1900)));
        ask.want(track("c"), Held::Nothing, t0 + ms(3000));
        assert_eq!(ask.poll(t0 + ms(3000), PLAYING), Due::After(SETTLE));
        assert_eq!(ask.poll(t0 + ms(5400), PLAYING), Due::After(ms(100)));
        assert_eq!(ask.poll(t0 + ms(5500), PLAYING), Due::Now(track("c")));
        assert_eq!(ask.poll(t0 + ms(9000), PLAYING), Due::Wait);
    }

    #[test]
    fn opening_the_lyrics_while_settling_asks_at_once() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        ask.poll(t0, PLAYING);
        assert_eq!(ask.poll(t0 + ms(500), PLAYING), Due::After(ms(2000)));
        assert_eq!(ask.poll(t0 + ms(600), ON_SCREEN), Due::Now(track("a")));
    }

    #[test]
    fn paused_time_doesnt_count_toward_settling() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        ask.poll(t0, PLAYING);
        assert_eq!(ask.poll(t0 + ms(1000), PLAYING), Due::After(ms(1500)));
        // Paused for a minute: no time counts, and nothing to look again for.
        assert_eq!(ask.poll(t0 + ms(1100), PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(61_000), PAUSED), Due::Wait);
        // Play: it goes on from the second it had been heard.
        assert_eq!(ask.poll(t0 + ms(61_000), PLAYING), Due::After(ms(1500)));
        assert_eq!(ask.poll(t0 + ms(62_000), PLAYING), Due::After(ms(500)));
        assert_eq!(ask.poll(t0 + ms(62_500), PLAYING), Due::Now(track("a")));
    }

    #[test]
    fn buffering_before_it_plays_doesnt_count_toward_settling() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        // A slow start: five seconds of buffering, and nothing asked.
        assert_eq!(ask.poll(t0, PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(5000), PAUSED), Due::Wait);
        // It starts: the wait starts with it.
        assert_eq!(ask.poll(t0 + ms(5000), PLAYING), Due::After(SETTLE));
        assert_eq!(ask.poll(t0 + ms(7000), PLAYING), Due::After(ms(500)));
        // Buffering again midway: that doesn't count either.
        assert_eq!(ask.poll(t0 + ms(7100), PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(9000), PLAYING), Due::After(ms(500)));
        assert_eq!(ask.poll(t0 + ms(9500), PLAYING), Due::Now(track("a")));
    }

    #[test]
    fn hidden_nothing_is_asked_until_the_window_is_back() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.poll(t0, HIDDEN);
        ask.want(track("a"), Held::Nothing, t0);
        assert_eq!(ask.poll(t0 + ms(100), HIDDEN), Due::Wait);
        // Songs come and go in the tray: none of them asks.
        ask.want(track("b"), Held::Nothing, t0 + ms(60_000));
        assert_eq!(ask.poll(t0 + ms(600_000), HIDDEN), Due::Wait);
        // Back, playing, the song had long started: at once, even only a moment after a new one.
        ask.want(track("c"), Held::Nothing, t0 + ms(600_000));
        assert_eq!(ask.poll(t0 + ms(600_100), PLAYING), Due::Now(track("c")));
        // Back while it buffers: as soon as it's heard.
        ask.poll(t0 + ms(700_000), HIDDEN);
        ask.want(track("d"), Held::Nothing, t0 + ms(700_000));
        assert_eq!(ask.poll(t0 + ms(700_100), PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(701_000), PLAYING), Due::Now(track("d")));
    }

    #[test]
    fn paused_at_the_start_waits_for_play_or_the_lyrics() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        assert_eq!(ask.poll(t0 + ms(60_000), PAUSED), Due::Wait);
        // Play: the minute paused doesn't count, it settles like any other.
        assert_eq!(ask.poll(t0 + ms(61_000), PLAYING), Due::After(SETTLE));
        assert_eq!(ask.poll(t0 + ms(63_500), PLAYING), Due::Now(track("a")));
        // Paused, the lyrics opened: at once.
        ask.want(track("b"), Held::Nothing, t0 + ms(70_000));
        assert_eq!(ask.poll(t0 + ms(70_100), PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(70_200), Seen { on_screen: true, ..PAUSED }), Due::Now(track("b")));
        // The window back with the song still paused: it waits on, then asks on Play.
        ask.poll(t0 + ms(80_000), HIDDEN);
        ask.want(track("c"), Held::Nothing, t0 + ms(80_000));
        assert_eq!(ask.poll(t0 + ms(90_000), PAUSED), Due::Wait);
        assert_eq!(ask.poll(t0 + ms(95_000), PLAYING), Due::Now(track("c")));
    }

    #[test]
    fn the_same_song_wanted_again_is_not_asked_twice() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        assert!(!ask.want(track("a"), Held::Nothing, t0 + ms(100)), "still waiting");
        assert_eq!(ask.poll(t0 + ms(200), ON_SCREEN), Due::Now(track("a")));
        assert!(!ask.want(track("a"), Held::Nothing, t0 + ms(300)), "on its way");
        assert!(!ask.want(track("a"), Held::Lyrics, t0 + ms(600_000)), "loaded");
        // Not loaded long after it was asked for (the answer went missing): asked again.
        assert!(ask.want(track("a"), Held::Nothing, t0 + ms(600_000)));
        // Another song in between: "a" is asked for again when it comes back.
        ask.poll(t0 + ms(600_000), ON_SCREEN);
        ask.want(track("b"), Held::Nothing, t0 + ms(600_100));
        assert!(ask.want(track("a"), Held::Lyrics, t0 + ms(600_200)));
    }

    #[test]
    fn an_empty_answer_is_asked_for_again_when_the_song_is_wanted_again() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        assert_eq!(ask.poll(t0, ON_SCREEN), Due::Now(track("a")));
        // Offline, it came back empty at once. Played again (back online): asked again, once.
        assert!(ask.want(track("a"), Held::Empty, t0 + ms(1000)));
        assert_eq!(ask.poll(t0 + ms(1000), ON_SCREEN), Due::Now(track("a")));
        assert_eq!(ask.poll(t0 + ms(1100), ON_SCREEN), Due::Wait);
        // The same play's frames never ask on their own; lyrics that came keep.
        assert!(!ask.want(track("a"), Held::Lyrics, t0 + ms(2000)));
        assert_eq!(ask.poll(t0 + ms(2100), ON_SCREEN), Due::Wait);
    }

    #[test]
    fn asked_elsewhere_isnt_asked_again() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        // Settings asked as NetEase was switched on: the wait for "a" is over.
        ask.asked_elsewhere("a", t0 + ms(100));
        assert_eq!(ask.poll(t0 + ms(200), ON_SCREEN), Due::Wait);
        assert!(!ask.want(track("a"), Held::Nothing, t0 + ms(300)), "on its way");
        // Asked for while nothing waited: still on its way, then held.
        ask.asked_elsewhere("a", t0 + ms(60_000));
        assert!(!ask.want(track("a"), Held::Nothing, t0 + ms(60_100)));
        assert!(!ask.want(track("a"), Held::Lyrics, t0 + ms(600_000)));
    }
}
