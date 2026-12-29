//! Alt held over a song row plays a bit of its hook (`hook::start`), the song playing
//! paused meanwhile and playing on after. Let go of Alt, or point elsewhere, and it stops.
//! The Recap's story plays its top song the same way, on to the end, and the quiz its clips.

use std::sync::atomic::Ordering;

use crate::audio::AudioCmd;
use crate::backend::Req;
use crate::hook::Clip;
use crate::model::Track;

use super::App;

/// How long the pointer rests on a row before its preview is asked for: passing over
/// rows on the way somewhere doesn't start one each.
const REST: f64 = 0.2;

/// The song row Alt is over, this frame.
fn row_id() -> egui::Id {
    egui::Id::unique("hook-preview-row")
}

/// The song whose preview is playing, for its row to show it.
fn playing_id() -> egui::Id {
    egui::Id::unique("hook-preview-playing")
}

#[derive(Default)]
pub(super) struct HookPreview {
    /// The row the pointer is on with Alt down, and since when.
    resting: Option<(String, f64)>,
    /// The song previewed (or on its way), till the pointer or Alt leaves it: one that
    /// ran its course doesn't start again meanwhile. Whether it's the story's, and which part
    /// of the song it is, if not its hook.
    on: Option<(String, bool, Option<Clip>)>,
}

impl HookPreview {
    /// Whether `id`'s preview is the one being heard.
    pub(super) fn sounds(&self, status: &crate::audio::AudioStatus, id: &str) -> bool {
        self.on.as_ref().is_some_and(|(on, ..)| on == id) && status.previewing.load(Ordering::Relaxed)
    }

    /// Plays the one that ran its course again, while it's still wanted.
    pub(super) fn again(&mut self) {
        self.on = None;
    }
}

/// From a song row: `pointed` with Alt down, it asks for `t`'s preview. Whether its
/// preview is playing.
pub(super) fn row(ui: &egui::Ui, t: &Track, pointed: bool) -> bool {
    if pointed && ui.input(|i| i.modifiers.alt) {
        ui.ctx().data_mut(|d| d.insert_temp(row_id(), t.clone()));
    }
    ui.ctx().data(|d| d.get_temp::<String>(playing_id())).is_some_and(|id| id == t.id)
}

/// This close to its end, the story's song isn't worth going on with: it could be over before
/// the player has loaded it, and its last seconds would be heard twice.
const NEARLY_OVER: std::time::Duration = std::time::Duration::from_secs(5);

/// The story is over: the song it plays (`song`) is the player's to go on with, if there's no
/// queue. Where in it that is, for `play_list_carrying`, which the preview plays on till.
pub(super) fn hand_over(app: &mut App, song: &Track) -> Option<std::time::Duration> {
    // A queue that's paused, restored or played out is still the listener's: it stays as it is.
    if !app.queue.entries.is_empty() {
        return None;
    }
    let on = app.hook_preview.on.as_ref().is_some_and(|(on, whole, _)| *whole && *on == song.id);
    // What the listener asked for since takes over by itself.
    let asked = app.buffering || app.play_on_its_way();
    let at = app.audio.status.preview_alone_at().filter(|_| on && app.recap.story_sound && !asked)?;
    if song.duration.is_some_and(|d| d > 0 && at + NEARLY_OVER > std::time::Duration::from_secs(d.into())) {
        return None;
    }
    app.hook_preview.on = None;
    Some(at)
}

/// Once a frame, before the rows are drawn: starts or stops the preview for the row the
/// last frame had Alt over. Not in a jam, where pausing would pause everyone.
pub(super) fn tick(app: &mut App, ctx: &egui::Context) {
    let row = ctx.data_mut(|d| d.remove_temp::<Track>(row_id())).filter(|_| !app.jam.active() && !app.phone_plays());
    let now = ctx.input(|i| i.time);
    let alt = super::shell::alt_alone(ctx);
    let story = super::recap::story_song(app).filter(|_| app.recap.story_sound);
    let quiz = super::quiz::clip(app);
    // Its song's row, in the queue say, would give the answer away.
    let secret = quiz.is_some();
    let st = &mut app.hook_preview;
    match &row {
        Some(t) if st.resting.as_ref().is_some_and(|(id, _)| *id == t.id) => {}
        Some(t) => st.resting = Some((t.id.clone(), now)),
        None => st.resting = None,
    }
    let rested = st.resting.as_ref().map_or(0.0, |(_, since)| now - since);
    let want = quiz.map(|(t, clip)| (t, false, clip)).or_else(|| story.map(|t| (t, true, None))).or_else(|| row.filter(|_| alt && rested >= REST).map(|t| (t, false, None)));
    if want.as_ref().map(|(t, whole, clip)| (&t.id, whole, clip)) != st.on.as_ref().map(|(id, whole, clip)| (id, whole, clip)) {
        if st.on.take().is_some() {
            app.audio.status.preview_seq.fetch_add(1, Ordering::Relaxed);
            app.audio.send(AudioCmd::EndPreview);
        }
        if let Some((t, whole, clip)) = want {
            let seq = app.audio.status.preview_seq.fetch_add(1, Ordering::Relaxed) + 1;
            log::info!("hook preview of {} asked for", t.id);
            // One still fading out isn't this one being heard.
            app.audio.status.previewing.store(false, Ordering::Relaxed);
            st.on = Some((t.id.clone(), whole, clip));
            app.backend.request(Req::HookPreview { track: t, seq, whole, clip });
        }
    }
    let playing = st.on.as_ref().map(|(id, ..)| id.clone()).filter(|_| !secret && app.audio.status.previewing.load(Ordering::Relaxed));
    ctx.data_mut(|d| match playing {
        Some(id) => {
            d.insert_temp(playing_id(), id);
        }
        None => {
            d.remove_temp::<String>(playing_id());
        }
    });
    if st.on.is_some() {
        // Its row's bars move, and its end (or Alt let go) is noticed.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    } else if st.resting.is_some() && rested < REST {
        ctx.request_repaint_after_secs((REST - rested) as f32);
    }
}
