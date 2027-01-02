//! When the playing song's lyrics are asked for. On screen, at once. Otherwise a song
//! skipped within a moment never asks (the lyrics service gets nothing for it), one that
//! plays on asks after `SETTLE` of being heard so its lyrics are there when they're
//! opened, and with the window minimized or in the tray, or paused before it started,
//! nothing asks until the window is back or Play is pressed.

use std::time::{Duration, Instant};

use crate::lyrics::{LyricsSet, Provider, lacks};
use crate::model::Track;

/// How long a song is heard, its lyrics nowhere on screen, before they're asked for
/// anyway. Paused or buffering doesn't count.
pub const SETTLE: Duration = Duration::from_millis(2500);

/// An asked-for song's lyrics that haven't come yet are on their way for this long: the
/// same song wanted again meanwhile (its song version turned out to be itself, say) isn't
/// asked for twice. Longer than a lookup waits for a song's length (15 s).
const ON_THE_WAY: Duration = Duration::from_secs(30);

/// A playing song whose position hasn't moved for this long has stalled (its download
/// fell behind): not heard. The position moves every 100 ms or so while it plays.
pub const STALLED: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct LyricsAsk {
    /// The song whose lyrics are wanted and not asked for yet.
    pending: Option<Pending>,
    /// The song last asked for, while it's still the one wanted.
    asked: Option<Asked>,
    /// The window was hidden last frame.
    hidden: bool,
    /// The playing song's position last frame, and when it last moved.
    moved: Option<(Duration, Instant)>,
}

struct Asked {
    id: String,
    /// When it was last asked for.
    at: Instant,
    /// Its answers still to come (`got` counts one off): asked again before an earlier
    /// answer came, it waits for both. While one is out an empty answer held is an older
    /// one: the new one is still on its way.
    in_flight: u32,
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
        let kept = |a: &Asked| {
            let on_its_way = now.duration_since(a.at) < ON_THE_WAY;
            match held {
                Held::Lyrics => true,
                Held::Empty => a.in_flight > 0 && on_its_way,
                Held::Nothing => on_its_way,
            }
        };
        if self.asked.as_ref().is_some_and(|a| a.id == track.id && kept(a)) {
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
        self.ask(video_id, now);
    }

    /// `video_id`'s lyrics are asked for now: one more answer on its way.
    fn ask(&mut self, video_id: &str, now: Instant) {
        match &mut self.asked {
            Some(a) if a.id == video_id => {
                a.at = now;
                a.in_flight += 1;
            }
            asked => *asked = Some(Asked { id: video_id.to_owned(), at: now, in_flight: 1 }),
        }
    }

    /// An answer for `video_id`'s lyrics came: once none is still out, an empty answer
    /// held from now on is the last one, asked for again when the song's wanted again.
    pub fn got(&mut self, video_id: &str) {
        if let Some(a) = self.asked.as_mut().filter(|a| a.id == video_id) {
            a.in_flight = a.in_flight.saturating_sub(1);
        }
    }

    /// A song's lyrics wait to be asked for.
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether the song is heard: `playing` (not paused, nor buffering at its start), and
    /// its `position` moving, so it isn't stalled midway either.
    pub fn moving(&mut self, playing: bool, position: Duration, now: Instant) -> bool {
        if !playing {
            self.moved = None;
            return false;
        }
        match &mut self.moved {
            Some((at, when)) if *at == position => now.duration_since(*when) < STALLED,
            moved => {
                *moved = Some((position, now));
                true
            }
        }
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
            self.ask(&track.id, now);
            return Due::Now(track);
        }
        if seen.playing { Due::After(SETTLE - p.heard) } else { Due::Wait }
    }
}

/// Custom-lyrics edits (saves and resets) per song, numbered in the order they're made.
/// Lyrics asked for before a song's newest edit answer from before it: those, and an
/// older edit's own answer, are left out, so what was picked or reset last stays.
#[derive(Default)]
pub struct LyricEdits {
    last: u64,
    newest: std::collections::HashMap<String, u64>,
}

impl LyricEdits {
    /// Number a new edit of `video_id`'s lyrics.
    pub fn begin(&mut self, video_id: &str) -> u64 {
        self.last += 1;
        self.newest.insert(video_id.to_owned(), self.last);
        self.last
    }

    /// `video_id`'s newest edit (0 for none), sent with a request for its lyrics.
    pub fn of(&self, video_id: &str) -> u64 {
        self.newest.get(video_id).copied().unwrap_or(0)
    }

    /// An answer asked for at `edit` is up to date: no edit of `video_id` came after it.
    pub fn current(&self, video_id: &str, edit: u64) -> bool {
        edit >= self.of(video_id)
    }
}

/// The lyrics to show as `answer` comes for `video_id`'s, with `held` shown until now. When a
/// service that isn't `off` was switched on between their lookups, one of the two lacks it:
/// the other's are shown, whichever came first, with the sources only the first one has (a
/// service can fail the second time). Otherwise, or with either of them `custom`, `answer`.
pub fn joined(answer: LyricsSet, video_id: &str, held: Option<(String, LyricsSet)>, custom: bool, off: u8) -> LyricsSet {
    let Some((_, held)) = held.filter(|(id, _)| !custom && id == video_id) else { return answer };
    let (mut whole, lacking) = match (lacks(answer.not_asked, off), lacks(held.not_asked, off)) {
        (false, true) => (answer, held),
        (true, false) => (held, answer),
        _ => return answer,
    };
    let more: Vec<_> = lacking.sources.into_iter().filter(|l| whole.get(l.provider).is_none()).collect();
    whole.sources.extend(more);
    whole.sources.sort_by_key(|l| Provider::ALL.iter().position(|p| *p == l.provider).unwrap_or(usize::MAX));
    LyricsSet { not_asked: whole.not_asked, ..LyricsSet::new(whole.sources, whole.incomplete) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Lyrics, Sync, service};

    use Provider::{LocalSynced, LrclibSynced, UnisonPlain, UnisonSynced};

    /// Lyrics of these sources, each with a mark to tell its copy by.
    fn lyrics(sources: &[(Provider, &str)], not_asked: u8) -> LyricsSet {
        let of = |(provider, mark): &(Provider, &str)| Lyrics { lines: vec![], sync: Sync::Line, provider: *provider, language: Some((*mark).to_owned()), songwriters: vec![], unison: None };
        LyricsSet { not_asked, ..LyricsSet::new(sources.iter().map(of).collect(), false) }
    }

    /// From before LRCLib was switched on. NetEase is off.
    fn older() -> LyricsSet {
        lyrics(&[(UnisonSynced, "older"), (UnisonPlain, "older")], service::LRCLIB | service::NETEASE)
    }

    /// What `answer` for "a" leaves with `held` there: the sources, who wasn't asked, and
    /// whether it's incomplete.
    fn left(answer: LyricsSet, held: Option<(&str, LyricsSet)>, custom: bool, off: u8) -> (Vec<(Provider, String)>, u8, bool) {
        let set = joined(answer, "a", held.map(|(id, l)| (id.to_owned(), l)), custom, off);
        (set.sources.into_iter().map(|l| (l.provider, l.language.unwrap())).collect(), set.not_asked, set.incomplete)
    }

    #[test]
    fn answers_from_before_and_after_a_service_is_on_are_put_together_in_either_order() {
        type Marked<'a> = &'a [(Provider, &'a str)];
        let cases: [(Marked, Marked); 3] = [
            // The newer copy of a source both have, and what only the older one has.
            (&[(UnisonSynced, "newer"), (LrclibSynced, "newer")], &[(UnisonSynced, "newer"), (LrclibSynced, "newer"), (UnisonPlain, "older")]),
            // Unison failed or had none the second time.
            (&[(LrclibSynced, "newer")], &[(UnisonSynced, "older"), (LrclibSynced, "newer"), (UnisonPlain, "older")]),
            (&[], &[(UnisonSynced, "older"), (UnisonPlain, "older")]),
        ];
        for (newer, want) in cases {
            for incomplete in [false, true] {
                let newer = LyricsSet { incomplete, ..lyrics(newer, service::NETEASE) };
                let want = (want.iter().map(|(p, mark)| (*p, (*mark).to_owned())).collect(), service::NETEASE, incomplete);
                assert_eq!(left(newer.clone(), Some(("a", older())), false, service::NETEASE), want);
                assert_eq!(left(older(), Some(("a", newer)), false, service::NETEASE), want);
            }
        }
    }

    /// The answer alone, as before: for another song, with custom lyrics on either side (which
    /// no service was asked for, or only NetEase wasn't, saved before that was noted), and when
    /// both or neither lack a service that's on.
    #[test]
    fn any_other_answer_replaces_what_is_held() {
        let newer = || lyrics(&[(LrclibSynced, "newer")], service::NETEASE);
        let own = |not_asked| lyrics(&[(LocalSynced, "own")], not_asked);
        let (on, off_again) = (service::NETEASE, service::NETEASE | service::LRCLIB);
        for (answer, held, custom, off) in [
            (older(), ("b", newer()), false, on),
            (newer(), ("b", older()), false, on),
            (own(!0), ("a", newer()), true, on),
            (own(service::NETEASE), ("a", older()), true, on),
            (newer(), ("a", own(!0)), true, on),
            (older(), ("a", own(service::NETEASE)), true, on),
            (older(), ("a", newer()), false, off_again),
            (older(), ("a", lyrics(&[(LrclibSynced, "other")], service::UNISON)), false, 0),
        ] {
            let alone = left(answer.clone(), None, custom, off);
            assert_eq!(left(answer, Some(held), custom, off), alone);
        }
    }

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
    fn a_song_stalled_midway_isnt_heard() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        let at = |n| Duration::from_millis(n);
        assert!(ask.moving(true, at(0), t0));
        assert!(ask.moving(true, at(100), t0 + ms(100)));
        // The download fell behind: the position stands still.
        assert!(ask.moving(true, at(100), t0 + ms(400)));
        assert!(!ask.moving(true, at(100), t0 + ms(600)));
        assert!(!ask.moving(true, at(100), t0 + ms(5000)));
        // It caught up.
        assert!(ask.moving(true, at(200), t0 + ms(5100)));
        // Paused: not heard; played again, heard at once.
        assert!(!ask.moving(false, at(200), t0 + ms(6000)));
        assert!(ask.moving(true, at(200), t0 + ms(60_000)));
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
        ask.got("a");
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

    #[test]
    fn asked_elsewhere_over_an_old_empty_answer_isnt_asked_twice() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        assert_eq!(ask.poll(t0, ON_SCREEN), Due::Now(track("a")));
        ask.got("a");
        // Empty on screen, NetEase switched on: Settings asks. Played again before the answer
        // came, the empty one still shown is the old one: the new one is on its way.
        ask.asked_elsewhere("a", t0 + ms(1000));
        assert!(!ask.want(track("a"), Held::Empty, t0 + ms(1100)), "on its way");
        assert_eq!(ask.poll(t0 + ms(1200), ON_SCREEN), Due::Wait);
        // It came back empty too: played again, it's asked again.
        ask.got("a");
        assert!(ask.want(track("a"), Held::Empty, t0 + ms(2000)));
        assert_eq!(ask.poll(t0 + ms(2000), ON_SCREEN), Due::Now(track("a")));
        // Another song's answer doesn't count as this one's.
        ask.got("b");
        assert!(!ask.want(track("a"), Held::Empty, t0 + ms(2100)));
    }

    #[test]
    fn overlapping_asks_wait_for_the_last_answer() {
        let (mut ask, t0) = (LyricsAsk::default(), Instant::now());
        ask.want(track("a"), Held::Nothing, t0);
        assert_eq!(ask.poll(t0, ON_SCREEN), Due::Now(track("a")));
        // Settings asks again before the first answer came: two on their way.
        ask.asked_elsewhere("a", t0 + ms(500));
        // The first came back empty; the second is still out, so it isn't asked a third time.
        ask.got("a");
        assert!(!ask.want(track("a"), Held::Empty, t0 + ms(1000)), "second still on its way");
        assert_eq!(ask.poll(t0 + ms(1100), ON_SCREEN), Due::Wait);
        // The second came back empty too: wanted again, it's asked again.
        ask.got("a");
        assert!(ask.want(track("a"), Held::Empty, t0 + ms(2000)));
    }

    #[test]
    fn answers_from_before_a_newer_edit_are_left_out() {
        let mut e = super::LyricEdits::default();
        // Asked before anything was saved: up to date until an edit.
        let asked = e.of("a");
        assert!(e.current("a", asked));
        let save = e.begin("a");
        assert!(!e.current("a", asked), "a look from before the save doesn't undo it");
        assert!(e.current("a", save));
        let reset = e.begin("a");
        assert!(!e.current("a", save), "an older save doesn't undo the reset");
        assert!(e.current("a", reset));
        // Another song's edits don't touch this one's.
        e.begin("b");
        assert!(e.current("a", reset));
        assert_eq!(e.of("c"), 0);
    }
}
