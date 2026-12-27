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
    /// first one shows straight away; with `instant` (animations off) every change does.
    fn show(&mut self, item: &T, same: impl Fn(&T, &T) -> bool, now: f64, instant: bool) {
        match self.layers.last_mut() {
            Some(top) if same(&top.item, item) => top.item = item.clone(),
            Some(_) if !instant => self.layers.push(Layer { item: item.clone(), added: now, since: None }),
            _ => self.layers = vec![Layer { item: item.clone(), added: f64::NEG_INFINITY, since: Some(f64::NEG_INFINITY) }],
        }
        if self.layers.len() > MAX_LAYERS {
            self.layers.drain(..self.layers.len() - MAX_LAYERS);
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
    let id = egui::Id::unique(("cover-fade", key));
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let secs = FADE_SECS / f64::from(theme::anim_speed());
    let pass = ctx.cumulative_pass_nr();
    // Not drawn last pass (Now Playing just opened, the mini player just came up): what it
    // showed then is stale, and fading from it would bring back an old song's cover.
    let mut layers = ctx.data(|d| d.get_temp::<Layers<Arc<Track>>>(id)).filter(|l| l.pass + 1 >= pass).unwrap_or_default();
    layers.pass = pass;
    // A new picture for the same song (a bigger one, found partway in) comes in as a cover
    // of its own: swapped into the old one's place, nothing would show while it loads.
    let same = |a: &Arc<Track>, b: &Arc<Track>| a.id == b.id && a.thumbs == b.thumbs;
    if layers.layers.last().is_none_or(|l| l.item.id != song.id || l.item.thumbs != song.thumbs) {
        layers.show(&Arc::new(song.clone()), same, now, theme::anim_off());
    }
    layers.wait_over(now);
    let base = ui.opacity();
    let alphas = layers.alphas(now, secs);
    let mut top_shown = false;
    for (layer, a) in layers.layers.iter().zip(alphas) {
        // Drawn even while it's loading (unseen), so it loads.
        ui.set_opacity(base * a);
        top_shown = paint(ui, &layer.item);
    }
    ui.set_opacity(base);
    if top_shown {
        layers.loaded(now);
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

    /// The first cover shows at once; the next starts hidden until it has loaded, then
    /// fades in, and once it's in the old one is let go.
    #[test]
    fn next_cover_fades_in_once_loaded() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0, false);
        assert_eq!(l.alphas(0.0, 0.5), vec![1.0]);
        l.show(&"b", same, 1.0, false);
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
        l.show(&"a", same, 0.0, false);
        l.show(&"a", same, 1.0, false);
        assert_eq!(l.layers.len(), 1);
    }

    /// A cover that never loads fades in anyway after a while.
    #[test]
    fn slow_cover_stops_waiting() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0, false);
        l.show(&"b", same, 1.0, false);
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
        l.show(&"a", same, 0.0, false);
        l.show(&"b", same, 1.0, false);
        l.loaded(1.0);
        let before = l.alphas(1.2, 0.5);
        l.show(&"c", same, 1.2, false);
        l.settle(1.2, 0.5);
        let after = l.alphas(1.2, 0.5);
        assert_eq!(&after[..2], &before[..], "b keeps fading in under c");
        assert_eq!(after[2], 0.0);
        for (i, s) in ["d", "e", "f", "g"].iter().enumerate() {
            l.show(s, same, 1.3 + i as f64 * 0.01, false);
        }
        assert_eq!(l.layers.len(), MAX_LAYERS);
        assert_eq!(l.layers.last().unwrap().item, "g");
    }

    /// With animations off the new cover replaces the old in the same frame.
    #[test]
    fn instant_when_animations_are_off() {
        let mut l = Layers::default();
        l.show(&"a", same, 0.0, true);
        l.show(&"b", same, 1.0, true);
        assert_eq!(l.layers.len(), 1);
        assert_eq!(l.alphas(1.0, 0.5), vec![1.0]);
    }
}
