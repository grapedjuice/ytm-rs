//! The playing song's cover dissolving into the next one's, in the player bar, Now Playing
//! and the mini player, instead of swapping in a single frame. Each new cover fades in
//! over the ones before it, and those go only once it fully covers them: skipping
//! several songs in a row never shows a cover snapping away mid-fade.

use std::sync::Arc;

use egui::Ui;

use crate::model::Track;
use crate::theme;

/// How long a cover takes to fade in, at the theme's own animation speed. About as long
/// as the background's colours take to start moving, so the two read as one change.
const FADE_SECS: f64 = 0.5;

/// How long a new cover may take to load before it fades in anyway (over its placeholder):
/// a cover that never loads mustn't keep the last song's up.
const LOAD_WAIT_SECS: f64 = 0.8;

/// Covers drawn at once at most; skips faster than the fade drop the oldest.
const MAX_LAYERS: usize = 4;

/// One cover in the stack: since when it has been fading in (`None`: still loading, so
/// not shown yet), and since when it's been waiting.
#[derive(Clone)]
struct Layer<T> {
    item: T,
    added: f64,
    since: Option<f64>,
}

/// The covers on screen, oldest first: each drawn over the ones before it.
#[derive(Clone)]
struct Layers<T> {
    layers: Vec<Layer<T>>,
    /// The pass it was last drawn in.
    pass: u64,
}

impl<T> Default for Layers<T> {
    fn default() -> Self {
        Self { layers: Vec::new(), pass: 0 }
    }
}

impl<T: Clone> Layers<T> {
    /// `item` is what should show now (`same` tells whether it's the newest's song). A
    /// first one shows straight away.
    fn show(&mut self, item: &T, same: impl Fn(&T, &T) -> bool, now: f64) {
        match self.layers.last_mut() {
            Some(top) if same(&top.item, item) => top.item = item.clone(),
            Some(_) => self.layers.push(Layer { item: item.clone(), added: now, since: None }),
            None => self.layers = vec![Layer { item: item.clone(), added: f64::NEG_INFINITY, since: Some(f64::NEG_INFINITY) }],
        }
        while self.layers.len() > MAX_LAYERS {
            // One skipped before it had loaded goes first: it never showed. The oldest is what
            // the rest are seen over, and without it one that isn't there would be.
            let unseen = self.layers[..self.layers.len() - 1].iter().position(|l| l.since.is_none());
            self.layers.remove(unseen.unwrap_or(0));
        }
    }

    /// The newest cover has loaded (or waited long enough): it starts fading in.
    fn loaded(&mut self, now: f64) {
        if let Some(top) = self.layers.last_mut().filter(|l| l.since.is_none()) {
            top.since = Some(now);
        }
    }

    /// Starts the newest fading in if it's waited too long to load.
    fn wait_over(&mut self, now: f64) {
        if self.layers.last().is_some_and(|l| l.since.is_none() && now - l.added >= LOAD_WAIT_SECS) {
            self.loaded(now);
        }
    }

    /// How opaque each cover draws, oldest first. The oldest always fully: what's under it
    /// is the cover's empty slot, which mustn't show between two covers.
    fn alphas(&self, now: f64, secs: f64) -> Vec<f32> {
        self.layers
            .iter()
            .enumerate()
            .map(|(i, l)| match l.since {
                _ if i == 0 => 1.0,
                None => 0.0,
                Some(t) => theme::ease_in_out(((now - t) / secs.max(1e-3)) as f32),
            })
            .collect()
    }

    /// Drops the covers wholly hidden under a newer one.
    fn settle(&mut self, now: f64, secs: f64) {
        if let Some(top) = self.alphas(now, secs).iter().rposition(|&a| a >= 1.0) {
            self.layers.drain(..top);
        }
    }

    fn fading(&self) -> bool {
        self.layers.len() > 1
    }
}

/// One cover's part in the mix on screen, for covers that aren't solid all over.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// How much of the mix it is, all of them making 1.
    share: f32,
    /// How much the ones drawn over it are.
    over: f32,
}

impl Part {
    /// The only cover there is.
    pub const WHOLE: Part = Part { share: 1.0, over: 0.0 };

    /// How opaque to draw it where the covers together are `solid` (0 to 1). Drawn there as
    /// opaque as on its own, an old cover would show through the new one's own see-through
    /// part, up to a quarter of it, until the fade is over and it's gone in one frame.
    pub fn alpha(self, solid: f32) -> f32 {
        let left = 1.0 - solid * self.over;
        if left <= 1e-4 { 0.0 } else { (solid * self.share / left).clamp(0.0, 1.0) }
    }
}

/// The covers' parts, from how opaque each is over the ones before it, oldest first.
fn parts(alphas: &[f32]) -> Vec<Part> {
    let (mut over, mut left) = (0.0, 1.0);
    let mut out: Vec<Part> = alphas
        .iter()
        .rev()
        .map(|&a| {
            let part = Part { share: a * left, over };
            over += part.share;
            left *= 1.0 - a;
            part
        })
        .collect();
    out.reverse();
    out
}

/// [`show`] for a cover that's see-through in places: each is drawn with its [`Part`], and
/// whether it's the newest. The fade waits `delay` once the cover is there, and takes `secs`.
pub fn mix(ctx: &egui::Context, key: &str, song: &Track, (delay, secs): (f64, f64), mut paint: impl FnMut(&Track, Part, bool) -> bool) {
    if crate::covers::hidden() {
        paint(song, Part::WHOLE, true);
        return;
    }
    let now = ctx.input(|i| i.time);
    // With animations off it still waits for the new cover to load, then changes at once.
    let (delay, secs) = if theme::anim_off() { (0.0, 0.0) } else { (delay, secs) };
    step(ctx, key, song, (delay, secs), |layers| {
        let parts = parts(&layers.alphas(now, secs));
        let mut top_shown = false;
        for (i, (layer, part)) in layers.layers.iter().zip(parts).enumerate() {
            top_shown = paint(&layer.item, part, i + 1 == layers.layers.len());
        }
        top_shown
    });
}

/// Draws `song`'s cover with `paint` (true once its picture shows), fading in over the
/// covers of the songs before it. `key` tells one place's covers from another's; places
/// that take over from each other (Now Playing's layouts, as lyrics come and go) share
/// one, so a fade carries on across the switch.
pub fn show(ui: &mut Ui, key: &str, song: &Track, mut paint: impl FnMut(&mut Ui, &Track) -> bool) {
    // Every song's tile is the same see-through one: two at once would only show darker.
    if crate::covers::hidden() {
        paint(ui, song);
        return;
    }
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let secs = FADE_SECS / f64::from(theme::anim_speed());
    step(&ctx, key, song, (0.0, secs), |layers| {
        let base = ui.opacity();
        let alphas = layers.alphas(now, secs);
        let mut top_shown = false;
        for (layer, a) in layers.layers.iter().zip(alphas) {
            // Drawn even while it's loading (unseen), so it loads.
            ui.set_opacity(base * a);
            top_shown = paint(ui, &layer.item);
        }
        ui.set_opacity(base);
        top_shown
    });
}

/// A frame of the covers at `key`, `song`'s the newest: `draw` draws them, and says whether
/// the newest's picture shows. From then on it fades in, after `delay`, over `secs`.
fn step(ctx: &egui::Context, key: &str, song: &Track, (delay, secs): (f64, f64), draw: impl FnOnce(&Layers<Arc<Track>>) -> bool) {
    let id = egui::Id::unique(("cover-fade", key));
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    // Not drawn last pass (Now Playing just opened, the mini player just came up): what it
    // showed then is stale, and fading from it would bring back an old song's cover.
    let mut layers = ctx.data(|d| d.get_temp::<Layers<Arc<Track>>>(id)).filter(|l| l.pass + 1 >= pass).unwrap_or_default();
    layers.pass = pass;
    // A new picture for the same song (a bigger one, found partway in) comes in as a cover
    // of its own: swapped into the old one's place, nothing would show while it loads.
    let same = |a: &Arc<Track>, b: &Arc<Track>| a.id == b.id && a.thumbs == b.thumbs;
    if layers.layers.last().is_none_or(|l| l.item.id != song.id || l.item.thumbs != song.thumbs) {
        layers.show(&Arc::new(song.clone()), same, now);
    }
    layers.wait_over(now);
    if draw(&layers) {
        layers.loaded(now + delay);
    }
    layers.settle(now, secs);
    if layers.fading() {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, layers));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: &&str, b: &&str) -> bool {
        a == b
    }

    /// Skipping on and on before any cover has loaded keeps the one on screen under them.
    #[test]
    fn quick_skips_keep_the_cover_on_screen() {
        let mut l = Layers::default();
        for (i, song) in ["seen", "b", "c", "d", "e", "f"].iter().enumerate() {
            l.show(song, same, i as f64 * 0.1);
        }
        assert_eq!(l.layers.len(), MAX_LAYERS);
        assert_eq!(l.layers[0].item, "seen");
        assert_eq!(l.layers.last().unwrap().item, "f");
    }

    /// Where covers are see-through (`solid`), the old one gives way to the new one all the
    /// way: at the fade's end nothing of it is left to go in one frame. Together they stay
    /// as solid as one is alone, all through it.
    #[test]
    fn a_see_through_cover_fades_without_a_jump() {
        for solid in [0.1f32, 0.5, 0.8, 1.0] {
            for i in 0..=20 {
                let k = i as f32 / 20.0;
                let p = parts(&[1.0, k]);
                let (old, new) = (p[0].alpha(solid), p[1].alpha(solid));
                // What's drawn first shows through what's drawn over it.
                let old_seen = old * (1.0 - new);
                assert!((new - solid * k).abs() < 1e-4 && (old_seen - solid * (1.0 - k)).abs() < 1e-4, "solid {solid}, {k} of the way: {old_seen} and {new}");
            }
        }
        // Three at once, skipped mid-fade.
        let p = parts(&[1.0, 0.6, 0.25]);
        let shares: Vec<f32> = p.iter().map(|p| p.share).collect();
        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-5 && (shares[2] - 0.25).abs() < 1e-5, "{shares:?}");
    }

    /// The first cover shows at once; the next starts hidden until it has loaded, then
    /// fades in, and once it's in the old one is let go.
    #[test]
    fn next_cover_fades_in_once_loaded() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0);
        assert_eq!(l.alphas(0.0, 0.5), vec![1.0]);
        l.show(&"b", same, 1.0);
        assert_eq!(l.alphas(1.1, 0.5), vec![1.0, 0.0], "not shown while it loads");
        l.loaded(1.2);
        let mid = l.alphas(1.45, 0.5)[1];
        assert!(mid > 0.0 && mid < 1.0, "halfway: {mid}");
        assert_eq!(l.alphas(1.45, 0.5)[0], 1.0, "the old cover stays whole under it");
        l.settle(1.8, 0.5);
        assert_eq!(l.layers.len(), 1);
        assert_eq!(l.layers[0].item, "b");
    }

    /// The same song again (a cover found for it since) keeps its place: no fade.
    #[test]
    fn same_song_does_not_fade() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0);
        l.show(&"a", same, 1.0);
        assert_eq!(l.layers.len(), 1);
    }

    /// A cover that never loads fades in anyway after a while.
    #[test]
    fn slow_cover_stops_waiting() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0);
        l.show(&"b", same, 1.0);
        l.wait_over(1.5);
        assert!(l.layers[1].since.is_none());
        l.wait_over(1.0 + LOAD_WAIT_SECS);
        assert!(l.layers[1].since.is_some());
    }

    /// Skips faster than the fade: every cover partway in keeps its opacity as the next
    /// one comes over it, so nothing on screen jumps; the stack stays bounded.
    #[test]
    fn rapid_skips_never_jump() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0);
        l.show(&"b", same, 1.0);
        l.loaded(1.0);
        let before = l.alphas(1.2, 0.5);
        l.show(&"c", same, 1.2);
        l.settle(1.2, 0.5);
        let after = l.alphas(1.2, 0.5);
        assert_eq!(&after[..2], &before[..], "b keeps fading in under c");
        assert_eq!(after[2], 0.0);
        for (i, s) in ["d", "e", "f", "g"].iter().enumerate() {
            l.show(s, same, 1.3 + i as f64 * 0.01);
        }
        assert_eq!(l.layers.len(), MAX_LAYERS);
        assert_eq!(l.layers.last().unwrap().item, "g");
    }

    /// With animations off (no time to fade over) the old cover stays until the new one has
    /// loaded, which then replaces it with nothing in between.
    #[test]
    fn changes_at_once_when_animations_are_off() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0);
        l.show(&"b", same, 1.0);
        assert_eq!(l.alphas(1.3, 0.0), vec![1.0, 0.0], "the old one stays while it loads");
        l.loaded(1.3);
        assert_eq!(l.alphas(1.316, 0.0), vec![1.0, 1.0]);
        l.settle(1.316, 0.0);
        assert_eq!(l.layers.len(), 1);
        assert_eq!(l.layers[0].item, "b");
    }
}
