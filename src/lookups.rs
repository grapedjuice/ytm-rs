//! The user's sources asked for a song once, for everything that wants it: its prefetch,
//! its play and its gapless handoff. A source may take ten seconds and more to say where a
//! song is, longer than a play waits, and some answer only so many questions in a row: so
//! the asking is a task of its own, which whoever wants the song waits on for as long as
//! they like, and goes on for the next one who does.
//!
//! At most two run at a time: the playing song's, and that of the one to follow it.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::watch;

use crate::stream::Shared;

/// How long a lookup nobody waits on goes on, and what it found is kept: a prefetch lets go
/// as the song's turn comes, and its play takes over a moment later (after the song's music
/// video was looked up, say). Skipped past, it's over after that.
const GRACE: Duration = Duration::from_secs(5);

#[derive(Default)]
enum Outcome {
    #[default]
    Asking,
    /// Open and looked over, its download held at its start until something plays it.
    Found(Arc<Shared>),
    Taken,
    /// No source has the song.
    Nothing,
    /// Called off: another song's turn, or other sources.
    Stopped,
}

struct Lookup {
    video_id: String,
    /// The list of sources it asks (`sources::changes`).
    list: u64,
    outcome: Mutex<Outcome>,
    over: watch::Sender<bool>,
    /// How many wait on it.
    waiting: watch::Sender<usize>,
}

impl Lookup {
    fn is(&self, video_id: &str, list: u64) -> bool {
        self.video_id == video_id && self.list == list && !matches!(*self.outcome(), Outcome::Taken | Outcome::Stopped)
    }

    fn outcome(&self) -> MutexGuard<'_, Outcome> {
        self.outcome.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn stop(&self) {
        if let Outcome::Found(shared) = std::mem::replace(&mut *self.outcome(), Outcome::Stopped) {
            shared.cancel();
        }
        self.over.send_replace(true);
    }

    fn end(&self, found: Option<Arc<Shared>>) {
        let mut outcome = self.outcome();
        match (&*outcome, found) {
            (Outcome::Asking, found) => *outcome = found.map_or(Outcome::Nothing, Outcome::Found),
            // Called off as it finished.
            (_, Some(shared)) => shared.cancel(),
            (_, None) => {}
        }
        drop(outcome);
        self.over.send_replace(true);
    }

    fn take(&self) -> Option<Arc<Shared>> {
        let mut outcome = self.outcome();
        if !matches!(*outcome, Outcome::Found(_)) {
            return None;
        }
        match std::mem::replace(&mut *outcome, Outcome::Taken) {
            Outcome::Found(shared) => Some(shared),
            _ => None,
        }
    }

    /// Nobody has waited on it for `GRACE`.
    async fn unwanted(&self) {
        let mut waiting = self.waiting.subscribe();
        loop {
            let _ = waiting.wait_for(|n| *n == 0).await;
            if tokio::time::timeout(GRACE, waiting.wait_for(|n| *n > 0)).await.is_err() {
                return;
            }
        }
    }

    async fn stopped(&self) {
        let mut over = self.over.subscribe();
        loop {
            if matches!(*self.outcome(), Outcome::Stopped) {
                return;
            }
            let _ = over.changed().await;
        }
    }
}

#[derive(Default)]
struct Slots {
    playing: Option<Arc<Lookup>>,
    next: Option<Arc<Lookup>>,
    /// The playing one's, waited on for as long as it's the one playing (`keep`).
    kept: Option<Waiting>,
}

/// Which song a lookup is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Playing,
    Next,
}

#[derive(Clone, Default)]
pub struct Lookups(Arc<Mutex<Slots>>);

impl Lookups {
    fn slots(&self) -> MutexGuard<'_, Slots> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The lookup of `video_id` among the sources of `list`, for `slot`: the one running
    /// (or done, with something left to take), or one started with `ask`, and then the one
    /// there was in its place is over. `None` once what it's for is moot (`cancel`), and for
    /// the next song while the playing one, the same, has it looked up.
    pub fn join<F>(&self, slot: Slot, video_id: &str, list: u64, cancel: impl Fn() -> bool, ask: impl FnOnce() -> F) -> Option<Waiting>
    where
        F: Future<Output = Option<Arc<Shared>>> + Send + 'static,
    {
        let mut slots = self.slots();
        // Asked while nothing else can start one: an older prefetch can't end a newer one's.
        if cancel() {
            return None;
        }
        let place = match slot {
            Slot::Playing => {
                Self::promote(&mut slots, video_id, list);
                &mut slots.playing
            }
            Slot::Next if slots.playing.as_ref().is_some_and(|l| l.is(video_id, list)) => return None,
            Slot::Next => &mut slots.next,
        };
        if let Some(lookup) = place.as_ref().filter(|l| l.is(video_id, list)) {
            return Some(Waiting::on(lookup));
        }
        let lookup = Arc::new(Lookup { video_id: video_id.to_owned(), list, outcome: Mutex::default(), over: watch::Sender::new(false), waiting: watch::Sender::new(0) });
        let waiting = Waiting::on(&lookup);
        if let Some(old) = place.replace(lookup.clone()) {
            old.stop();
        }
        drop(slots);
        tokio::spawn(self.clone().run(lookup, ask()));
        Some(waiting)
    }

    async fn run(self, lookup: Arc<Lookup>, ask: impl Future<Output = Option<Arc<Shared>>>) {
        {
            tokio::pin!(ask);
            loop {
                tokio::select! {
                    found = &mut ask => break lookup.end(found),
                    () = lookup.stopped() => return,
                    () = lookup.unwanted() => if self.lapse(&lookup) {
                        log::info!("{}: not wanted any more, the sources aren't asked on", lookup.video_id);
                        return;
                    },
                }
            }
        }
        loop {
            tokio::select! {
                () = lookup.stopped() => return,
                () = lookup.unwanted() => if self.lapse(&lookup) { return },
            }
        }
    }

    /// Ends `lookup`, unless it's waited on again.
    fn lapse(&self, lookup: &Arc<Lookup>) -> bool {
        let mut slots = self.slots();
        if *lookup.waiting.borrow() > 0 {
            return false;
        }
        let Slots { playing, next, .. } = &mut *slots;
        for place in [playing, next] {
            place.take_if(|l| Arc::ptr_eq(l, lookup));
        }
        lookup.stop();
        true
    }

    fn promote(slots: &mut Slots, video_id: &str, list: u64) {
        if slots.playing.as_ref().is_some_and(|l| l.is(video_id, list)) {
            return;
        }
        slots.kept = None;
        if let Some(old) = slots.playing.take() {
            old.stop();
        }
        slots.playing = slots.next.take_if(|l| l.is(video_id, list));
    }

    /// The song `video_id` plays now: its lookup, as the next song's, is the playing one's,
    /// and that of the song before it is over. `None`: it isn't asked of the sources.
    pub fn play(&self, video_id: Option<&str>, list: u64) {
        let mut slots = self.slots();
        match video_id {
            Some(id) => Self::promote(&mut slots, id, list),
            None => {
                slots.kept = None;
                if let Some(old) = slots.playing.take() {
                    old.stop();
                }
            }
        }
    }

    /// The lookup of `video_id` that's running or has found it, for someone to wait on.
    pub fn running(&self, video_id: &str, list: u64) -> Option<Waiting> {
        let slots = self.slots();
        let lookup = [&slots.playing, &slots.next].into_iter().flatten().find(|l| l.is(video_id, list) && !matches!(*l.outcome(), Outcome::Nothing))?;
        Some(Waiting::on(lookup))
    }

    /// What the lookup of `video_id` in `slot` has found already, if it has.
    pub fn take_ready(&self, slot: Slot, video_id: &str, list: u64) -> Option<Arc<Shared>> {
        let slots = self.slots();
        let place = if slot == Slot::Playing { &slots.playing } else { &slots.next };
        place.as_ref().filter(|l| l.is(video_id, list))?.take()
    }

    /// Whether the playing song is `video_id` and is being looked for, or was found.
    pub fn is_playing(&self, video_id: &str, list: u64) -> bool {
        self.slots().playing.as_ref().is_some_and(|l| l.is(video_id, list))
    }

    /// `shared`, found for `video_id` and taken, isn't wanted by who took it after all: it's
    /// there for the song's play, if its lookup still is.
    pub fn put_back(&self, video_id: &str, list: u64, shared: Arc<Shared>) {
        let slots = self.slots();
        for lookup in [&slots.playing, &slots.next].into_iter().flatten().filter(|l| l.video_id == video_id && l.list == list) {
            let mut outcome = lookup.outcome();
            if matches!(*outcome, Outcome::Taken) {
                *outcome = Outcome::Found(shared);
                return;
            }
        }
        shared.cancel();
    }

    /// `put_back`, for the song that plays, which may yet be played from it again (picked up
    /// where it was, its other stream having stopped): kept as long as it plays.
    pub fn keep(&self, video_id: &str, list: u64, shared: Arc<Shared>) {
        let mut slots = self.slots();
        if let Some(lookup) = slots.playing.clone().filter(|l| l.video_id == video_id && l.list == list) {
            let mut outcome = lookup.outcome();
            if matches!(*outcome, Outcome::Taken) {
                *outcome = Outcome::Found(shared);
                drop(outcome);
                slots.kept = Some(Waiting::on(&lookup));
                return;
            }
        }
        drop(slots);
        self.put_back(video_id, list, shared);
    }

    /// The sources changed: none of them is asked on, and nothing found is used.
    pub fn clear(&self) {
        let mut slots = self.slots();
        slots.kept = None;
        let Slots { playing, next, .. } = &mut *slots;
        for old in [playing.take(), next.take()].into_iter().flatten() {
            old.stop();
        }
    }
}

/// Someone waiting on a lookup, which goes on while there is one.
pub struct Waiting(Arc<Lookup>);

impl Waiting {
    fn on(lookup: &Arc<Lookup>) -> Self {
        lookup.waiting.send_modify(|n| *n += 1);
        Self(lookup.clone())
    }

    /// Until the sources have answered, or it was called off.
    pub async fn over(&self) {
        let _ = self.0.over.subscribe().wait_for(|over| *over).await;
    }

    /// Whether it's a lookup of `video_id` among the sources of `list` that's still on.
    pub fn is(&self, video_id: &str, list: u64) -> bool {
        self.0.is(video_id, list)
    }

    /// Whether it found the song, and that's still there to take.
    pub fn found(&self) -> bool {
        matches!(*self.0.outcome(), Outcome::Found(_))
    }

    /// The song's file, for the first to take it.
    pub fn take(&self) -> Option<Arc<Shared>> {
        self.0.take()
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.waiting.send_modify(|n| *n -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    fn file() -> Arc<Shared> {
        Shared::from_bytes(vec![0; 64], 1000, None)
    }

    /// Sources that take `secs` to give a file, and count how often they're asked and how
    /// many are being asked at once.
    #[derive(Default, Clone)]
    struct Asked(Arc<(AtomicUsize, AtomicUsize)>);

    impl Asked {
        fn ask(&self, secs: u64) -> impl Future<Output = Option<Arc<Shared>>> + Send + use<> {
            struct Running(Asked);
            impl Drop for Running {
                fn drop(&mut self) {
                    self.0.0.1.fetch_sub(1, Relaxed);
                }
            }
            let asked = self.clone();
            async move {
                asked.0.0.fetch_add(1, Relaxed);
                asked.0.1.fetch_add(1, Relaxed);
                let _running = Running(asked);
                tokio::time::sleep(Duration::from_secs(secs)).await;
                Some(file())
            }
        }

        fn times(&self) -> usize {
            self.0.0.load(Relaxed)
        }

        fn running(&self) -> usize {
            self.0.1.load(Relaxed)
        }
    }

    async fn a_while(secs: u64) {
        tokio::time::sleep(Duration::from_secs(secs)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_song_is_asked_for_once_by_its_prefetch_its_handoff_and_its_play() {
        let (all, asked) = (Lookups::default(), Asked::default());
        let prefetch = all.join(Slot::Next, "a", 1, || false, || asked.ask(20)).unwrap();
        a_while(5).await;
        // Let go as its turn comes, and taken on a moment later.
        drop(prefetch);
        a_while(3).await;
        let staged = all.join(Slot::Next, "a", 1, || false, || asked.ask(20)).unwrap();
        a_while(1).await;
        let play = all.join(Slot::Playing, "a", 1, || false, || asked.ask(20)).unwrap();
        drop(staged);
        let t0 = tokio::time::Instant::now();
        play.over().await;
        assert!(t0.elapsed() <= Duration::from_secs(11), "started over: {:?}", t0.elapsed());
        assert!(all.join(Slot::Next, "a", 1, || false, || asked.ask(20)).is_none(), "the same song to follow isn't asked for beside it");
        assert!(play.take().is_some() && play.take().is_none());
        assert_eq!(asked.times(), 1);
        // Taken, it's asked for afresh.
        all.join(Slot::Playing, "a", 1, || false, || asked.ask(20)).unwrap();
        a_while(1).await;
        assert_eq!(asked.times(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn skipping_calls_off_what_nobody_wants() {
        let (all, asked) = (Lookups::default(), Asked::default());
        let first = all.join(Slot::Playing, "first", 1, || false, || asked.ask(60)).unwrap();
        a_while(1).await;
        // On through a list: each song's is over as the next one starts.
        let mut last = None;
        for i in 0..10 {
            let id = format!("song {i}");
            last = all.join(Slot::Playing, &id, 1, || false, || asked.ask(60));
            let _next = all.join(Slot::Next, &format!("song {}", i + 1), 1, || false, || asked.ask(60));
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert!(asked.running() <= 2, "{} at once", asked.running());
        }
        assert_eq!(asked.times(), 12, "each once: the next song's was taken on");
        tokio::time::timeout(Duration::from_millis(1), first.over()).await.expect("still waited for");
        assert!(first.take().is_none());
        // Nobody waits on the last ones: over too, in a moment.
        drop(last);
        a_while(6).await;
        assert_eq!(asked.running(), 0);
        assert!(all.running("song 9", 1).is_none());
        // One that's moot by then isn't started, nor ends another.
        let wanted = all.join(Slot::Next, "b", 1, || false, || asked.ask(1)).unwrap();
        assert!(all.join(Slot::Next, "a", 1, || true, || asked.ask(1)).is_none());
        wanted.over().await;
        assert!(wanted.take().is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn what_the_old_sources_found_isnt_used() {
        let (all, asked) = (Lookups::default(), Asked::default());
        let (a, b) = (all.join(Slot::Playing, "a", 1, || false, || asked.ask(1)).unwrap(), all.join(Slot::Next, "b", 1, || false, || asked.ask(60)).unwrap());
        a_while(2).await;
        all.clear();
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert!(a.take().is_none() && b.take().is_none() && asked.running() == 0);
        assert!(all.running("a", 1).is_none());
        // Nor is one asked by another list taken for this one's.
        let _old = all.join(Slot::Playing, "a", 1, || false, || asked.ask(60)).unwrap();
        a_while(1).await;
        assert!(all.running("a", 2).is_none());
        let _new = all.join(Slot::Playing, "a", 2, || false, || asked.ask(60)).unwrap();
        a_while(1).await;
        assert_eq!((asked.times(), asked.running()), (4, 1));
    }

    #[tokio::test(start_paused = true)]
    async fn what_was_found_waits_a_moment_for_whoever_plays_it() {
        let (all, asked) = (Lookups::default(), Asked::default());
        let prefetch = all.join(Slot::Next, "a", 1, || false, || asked.ask(1)).unwrap();
        prefetch.over().await;
        // Moot by the time it's taken: back it goes.
        let found = prefetch.take().unwrap();
        drop(prefetch);
        all.put_back("a", 1, found.clone());
        a_while(2).await;
        all.play(Some("a"), 1);
        assert!(all.is_playing("a", 1));
        assert!(Arc::ptr_eq(&all.take_ready(Slot::Playing, "a", 1).unwrap(), &found) && !found.cancelled());
        // Not taken, it's let go of.
        all.put_back("a", 1, found.clone());
        a_while(6).await;
        assert!(found.cancelled() && all.running("a", 1).is_none());
        assert_eq!(asked.times(), 1);
    }
}
