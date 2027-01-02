//! Read the signed-in YouTube Music ratings shown by the player and visible song rows.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use egui::{Color32, Context, Id, Key, LayerId, Order, PointerButton, Rect, Response, Sense, Ui, pos2, vec2};

use crate::backend::{Backend, Req};
use crate::model::Track;
use crate::theme;
use crate::ytm::SongRating;

use super::lists::LIKED_MUSIC;
use super::{Action, App, widgets};

const MAX_READS: usize = 3;
const READ_GAP: f64 = 0.2;
const RETRY_DELAY: f64 = 2.0;
/// Ratings kept for rows that have scrolled away.
const KEEP: usize = 2000;
/// Seconds before coming back to the window asks for the ratings on show again.
const REFRESH_AFTER: f64 = 600.0;
pub(super) const MIN_UNLIKE_MS: f32 = 200.0;
pub(super) const MAX_UNLIKE_MS: f32 = 3000.0;
pub(super) const DEFAULT_UNLIKE_MS: f32 = 600.0;
/// How long the pointer rests on a heart before its song's like count is asked for: going
/// down a list doesn't ask for every row.
const LIKES_REST: f64 = 0.3;
const UNLIKE_MS: &str = "ratings_unlike_hold_ms";

pub(super) struct Settings {
    pub player_button: bool,
    pub list_icons: bool,
    pub dim_disliked: bool,
    pub skip_disliked: bool,
    pub confirm_unlike: bool,
    pub unlike_hold_ms: f32,
    pub unlike_notices: bool,
    pub dislike_notices: bool,
}

impl Settings {
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Self {
        let on = |key| get(key).is_none_or(|v| v == "1");
        let number = |key| get(key).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
        let hold = number(UNLIKE_MS).or_else(|| number("ratings_unlike_hold_seconds").map(|s| s * 1000.0));
        Self {
            player_button: on("ratings_player_button"),
            list_icons: on("ratings_list_icons"),
            dim_disliked: on("ratings_dim_disliked"),
            skip_disliked: get("ratings_skip_disliked").is_some_and(|v| v == "1"),
            confirm_unlike: on("ratings_confirm_unlike"),
            unlike_hold_ms: hold.map_or(DEFAULT_UNLIKE_MS, |v| v.round().clamp(MIN_UNLIKE_MS, MAX_UNLIKE_MS)),
            unlike_notices: on("ratings_unlike_notices"),
            dislike_notices: on("ratings_dislike_notices"),
        }
    }

    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        for (key, on) in [
            ("ratings_player_button", self.player_button),
            ("ratings_list_icons", self.list_icons),
            ("ratings_dim_disliked", self.dim_disliked),
            ("ratings_skip_disliked", self.skip_disliked),
            ("ratings_confirm_unlike", self.confirm_unlike),
            ("ratings_unlike_notices", self.unlike_notices),
            ("ratings_dislike_notices", self.dislike_notices),
        ] {
            storage.set_string(key, if on { "1" } else { "0" }.to_owned());
        }
        storage.set_string(UNLIKE_MS, self.unlike_hold_ms.to_string());
    }

    pub fn share_unlike_settings(&self, ctx: &Context, account: u64) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("unlike-gesture-settings"), (self.confirm_unlike, f64::from(self.unlike_hold_ms) / 1000.0, account)));
    }
}

#[derive(Clone, Copy)]
enum HoldPhase {
    Pressed(f64),
    Returning { since: f64, from: f32 },
    Accepted(f64),
}

#[derive(Clone, Copy)]
enum HoldInput {
    Pointer,
    Keyboard,
}

#[derive(Clone, Copy)]
struct UnlikeHold {
    target: Id,
    last_pass: u64,
    input: HoldInput,
    phase: HoldPhase,
    progress: f32,
    hint_until: f64,
}

impl UnlikeHold {
    fn update(&mut self, now: f64, seconds: f64, down: bool, released_here: bool, clicked: bool) -> bool {
        match self.phase {
            HoldPhase::Pressed(start) => {
                let elapsed = ((now - start) / seconds).clamp(0.0, 1.0) as f32;
                if elapsed >= 1.0 && (down || released_here) {
                    self.phase = HoldPhase::Accepted(now);
                    self.progress = 1.0;
                    return true;
                }
                if down {
                    self.progress = elapsed;
                } else {
                    if clicked {
                        self.hint_until = now + 3.0;
                    }
                    if released_here {
                        self.progress = elapsed;
                    }
                    self.phase = HoldPhase::Returning { since: now, from: self.progress };
                }
            }
            HoldPhase::Accepted(_) if !down => {
                self.phase = HoldPhase::Returning { since: now, from: 1.0 };
            }
            HoldPhase::Returning { since, from } => {
                self.progress = from * (1.0 - ((now - since) / theme::secs(1.0)).clamp(0.0, 1.0) as f32);
                if clicked {
                    self.hint_until = now + 3.0;
                }
            }
            HoldPhase::Accepted(_) => {}
        }
        false
    }
}

pub(super) struct LikeGesture {
    pub activate: bool,
    pub progress: f32,
    pub hint: bool,
}

// The input owner and target are both part of the identity. A new button or selection
// starts from zero, even when it occupies the same place as the previous one.
// The palette keeps focus in its search field and forwards the initial Enter press.
pub(super) fn like_gesture(
    ui: &Ui,
    response: &Response,
    target: impl std::hash::Hash + std::fmt::Debug,
    liked: bool,
    selected_enter_press: Option<bool>,
) -> LikeGesture {
    let ctx = ui.ctx();
    let (enabled, seconds, account) = ctx.data(|d| d.get_temp::<(bool, f64, u64)>(Id::unique("unlike-gesture-settings"))).unwrap_or_default();
    let target = response.id.with((target, account));
    let state = Id::unique("unlike-gesture");
    let pass = ctx.cumulative_pass_nr();
    let (now, mouse_down, mouse_pressed, mouse_released, key_down, key_pressed, key_released) = ui.input(|i| {
        let keys = [Key::Enter, Key::Space];
        let keys = if selected_enter_press.is_some() { &keys[..1] } else { &keys[..] };
        (
            i.time, i.pointer.primary_down(), i.pointer.button_pressed(PointerButton::Primary), i.pointer.button_released(PointerButton::Primary),
            keys.iter().any(|&key| i.key_down(key)),
            selected_enter_press.unwrap_or_else(|| i.events.iter().any(|event| {
                matches!(event, egui::Event::Key { key, pressed: true, repeat: false, .. } if keys.contains(key))
            })),
            keys.iter().any(|&key| i.key_released(key)),
        )
    });
    let focused = response.enabled() && (response.has_focus() || selected_enter_press.is_some());
    let pointer = response.enabled() && response.contains_pointer();
    let start = if pointer && mouse_down && mouse_pressed && response.is_pointer_button_down_on() {
        // The row's drag grip would otherwise take over when egui's ordinary click times out.
        if enabled && liked {
            ctx.stop_dragging();
        }
        Some(HoldInput::Pointer)
    } else if focused && key_down && key_pressed {
        Some(HoldInput::Keyboard)
    } else {
        None
    };
    let input_state = |input| match input {
        HoldInput::Pointer => (pointer && mouse_down, pointer && mouse_released),
        HoldInput::Keyboard => (focused && key_down, focused && key_released),
    };
    let clicked = response.clicked_by(PointerButton::Primary) || (focused && key_released);
    let regular_click = response.clicked();
    let (activate, progress, hint) = ctx.data_mut(|d| {
        let existing = d.get_temp::<UnlikeHold>(state).filter(|hold| hold.target == target && pass - hold.last_pass <= 1);
        if !enabled || !liked {
            // A completed hold already drew the outline. Keep that look while the
            // player's ordinary unlike animation catches up with the new state.
            let completed = existing.filter(|_| enabled && start.is_none());
            let finish_press = completed.is_some_and(|hold| {
                let (down, released) = input_state(hold.input);
                matches!(hold.phase, HoldPhase::Accepted(_)) && (down || released)
            });
            let progress = if finish_press {
                1.0
            } else {
                completed.map_or(0.0, |hold| match hold.phase {
                    HoldPhase::Accepted(at) if now - at < 0.35 => 1.0,
                    HoldPhase::Returning { since, from: 1.0 } if now - since < 0.35 => 1.0,
                    _ => 0.0,
                })
            };
            if progress == 0.0 && existing.is_some() {
                d.remove::<UnlikeHold>(state);
            } else if let Some(mut hold) = existing {
                hold.last_pass = pass;
                d.insert_temp(state, hold);
            }
            return (regular_click && !finish_press, progress, false);
        }
        let mut hold = if let Some(input) = start {
            UnlikeHold { target, last_pass: pass, input, phase: HoldPhase::Pressed(now), progress: 0.0, hint_until: 0.0 }
        } else if let Some(hold) = existing {
            hold
        } else if clicked {
            UnlikeHold { target, last_pass: pass, input: HoldInput::Pointer, phase: HoldPhase::Returning { since: now, from: 0.0 }, progress: 0.0, hint_until: now + 3.0 }
        } else {
            return (false, 0.0, false);
        };
        let (down, released_here) = input_state(hold.input);
        let activate = hold.update(now, seconds, down, released_here, clicked);
        hold.last_pass = pass;
        let hint = now < hold.hint_until;
        let progress = hold.progress;
        if progress != 0.0 || hint || matches!(hold.phase, HoldPhase::Pressed(_)) {
            d.insert_temp(state, hold);
        } else {
            d.remove::<UnlikeHold>(state);
        }
        (activate, progress, hint)
    });
    if start.is_some() || progress > 0.0 || hint || activate {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    LikeGesture { activate, progress, hint }
}

pub(super) fn unlike_hint(ui: &Ui, response: &Response) {
    let ctx = ui.ctx();
    let layer = LayerId::new(Order::Tooltip, response.id.with("unlike-hint"));
    let painter = ctx.layer_painter(layer);
    let anchor = ctx.layer_transform_to_global(response.layer_id).map_or(response.rect, |transform| transform * response.rect);
    let screen = ctx.content_rect();
    let text = theme::text();
    let g = painter.layout_no_wrap(crate::tr!("settings-ratings-hold-to-remove").to_owned(), theme::semibold(12.0), text);
    let size = g.size() + vec2(16.0, 8.0);
    let left = (anchor.center().x - size.x / 2.0).min(screen.right() - size.x - 4.0).max(screen.left() + 4.0);
    let top = (anchor.top() - size.y - 4.0).max(screen.top() + 4.0);
    let rect = Rect::from_min_size(pos2(left, top), size);
    painter.rect_filled(rect, theme::corner(7.0), theme::menu_fill_solid());
    painter.galley(rect.min + vec2(8.0, 4.0), g, text);
    ctx.move_to_top(layer);
}

pub(super) fn unlike_heart(ui: &Ui, center: egui::Pos2, size: f32, fill: f32, outline: Color32, color: Color32, progress: f32) {
    let gray = theme::with_alpha(theme::text_dim(), f32::from(outline.a()) / 255.0);
    widgets::heart(ui, center, size, fill * (1.0 - progress), theme::lerp_color(outline, gray, progress), theme::lerp_color(color, gray, progress));
}

/// The heart the pointer is on, kept in egui's data while it's there: most hearts are drawn
/// without the app at hand.
#[derive(Clone, Default)]
struct HeartHover {
    /// The song whose heart was drawn under the pointer since the last look.
    on: Option<String>,
    rest: Option<HeartRest>,
}

/// The pointer's stay on one song's heart.
#[derive(Clone)]
struct HeartRest {
    id: String,
    since: f64,
    /// Asked for during this stay: a lookup that failed isn't repeated until the next.
    asked: bool,
    likes: Option<u64>,
}

impl HeartRest {
    /// The stay goes on when it's still the same song's heart, else a new one starts.
    fn follow(last: Option<Self>, id: String, now: f64) -> Self {
        last.filter(|rest| rest.id == id).unwrap_or(Self { id, since: now, asked: false, likes: None })
    }

    /// Seconds until the count is to be asked for, or `None` once it has been.
    fn wait(&self, now: f64) -> Option<f64> {
        (!self.asked).then(|| (self.since + LIKES_REST - now).max(0.0))
    }
}

fn heart_hover_id() -> Id {
    Id::unique("heart-likes")
}

pub(super) fn likes_text(likes: u64) -> String {
    crate::tr!("player-likes", shown = crate::i18n::count(likes))
}

/// The tooltip of a heart that rates `video_id`: how many like it once that's known, until
/// then `fallback`. None over "hold to remove" (`hint`).
pub(super) fn likes_tip(response: &Response, video_id: &str, fallback: Option<&str>, hint: bool) {
    let mut likes = None;
    if response.hovered() {
        let new = response.ctx.data_mut(|d| {
            let hover = d.get_temp_mut_or_default::<HeartHover>(heart_hover_id());
            hover.on = Some(video_id.to_owned());
            let rest = hover.rest.as_ref().filter(|rest| rest.id == video_id);
            likes = rest.and_then(|rest| rest.likes);
            rest.is_none()
        });
        // The app looks at the start of the next frame.
        if new {
            response.ctx.request_repaint();
        }
    }
    if hint {
        return;
    }
    if let Some(likes) = likes {
        response.clone().on_hover_text(likes_text(likes));
    } else if let Some(fallback) = fallback {
        response.clone().on_hover_text(fallback);
    }
}

enum Entry {
    Reading { round: u64, retry_on_failure: bool },
    RetryAt(f64),
    Ready(Option<SongRating>),
    Confirmed(SongRating),
}

/// Answers are kept after their rows scroll away, so scrolling back doesn't ask again,
/// up to [`KEEP`] of them. Requests for scrolled-away tracks still count toward the limit
/// until they finish.
#[derive(Default)]
pub(super) struct Ratings {
    entries: HashMap<String, Entry>,
    in_flight: HashSet<u64>,
    round: u64,
    next_read: f64,
    playing: Option<(String, u64)>,
    refreshed_at: f64,
}

impl Ratings {
    pub fn reset(&mut self) {
        self.entries.clear();
        self.in_flight.clear();
        self.next_read = 0.0;
        self.playing = None;
    }

    /// When the window regains focus, refresh both rating sources at most every
    /// [`REFRESH_AFTER`]. The caller reloads Liked Music when this returns true.
    pub fn refresh_if_stale(&mut self, now: f64) -> bool {
        if now - self.refreshed_at >= REFRESH_AFTER {
            self.refresh();
            self.refreshed_at = now;
            return true;
        }
        false
    }

    pub fn invalidate(&mut self, id: &str) {
        self.entries.remove(id);
    }

    pub fn confirm(&mut self, id: &str, rating: SongRating) {
        // An older read can still finish, but its round no longer matches this entry.
        self.entries.insert(id.to_owned(), Entry::Confirmed(rating));
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
    }

    /// `id`'s rating, read back after a change shown for it didn't go (a music video left
    /// as it was by an unlike of both versions): over what was shown. No rating read: read
    /// again when shown.
    pub fn read_back(&mut self, id: &str, rating: Option<SongRating>) {
        match rating {
            Some(rating) => self.confirm(id, rating),
            None => self.invalidate(id),
        }
    }

    pub fn get(&self, id: &str) -> Option<SongRating> {
        match self.entries.get(id) {
            Some(Entry::Ready(rating)) => *rating,
            Some(Entry::Confirmed(rating)) => Some(*rating),
            _ => None,
        }
    }

    /// Whether `id` should show as liked. A rating changed here, or a like or dislike read
    /// back, overrides the Liked Music cache, which may not have finished loading. A read
    /// with no rating doesn't: Liked Music lists a liked music video under its song
    /// version, which itself reads as unrated.
    pub fn is_liked(&self, id: &str, liked: &HashSet<String>) -> bool {
        match self.entries.get(id) {
            Some(Entry::Confirmed(rating) | Entry::Ready(Some(rating @ (SongRating::Like | SongRating::Dislike)))) => *rating == SongRating::Like,
            _ => liked.contains(id),
        }
    }

    /// What a song row shows for `id`. As with [`Self::is_liked`], a read with no rating
    /// leaves Liked Music's heart showing.
    pub fn shown(&self, id: &str, liked: &HashSet<String>) -> Option<SongRating> {
        match self.entries.get(id) {
            Some(Entry::Ready(Some(SongRating::Indifferent))) if liked.contains(id) => None,
            _ => self.get(id),
        }
    }

    pub fn finish(&mut self, video_id: String, round: u64, rating: Option<SongRating>, now: f64) {
        self.in_flight.remove(&round);
        if let Some(&Entry::Reading { round: current, retry_on_failure }) = self.entries.get(&video_id)
            && round == current
        {
            let entry = if rating.is_none() && retry_on_failure {
                Entry::RetryAt(now + RETRY_DELAY)
            } else {
                Entry::Ready(rating)
            };
            self.entries.insert(video_id, entry);
        }
    }

    fn request(&mut self, backend: &Backend, video_id: String, now: f64, retry_on_failure: bool) {
        self.round += 1;
        self.in_flight.insert(self.round);
        self.entries.insert(video_id.clone(), Entry::Reading { round: self.round, retry_on_failure });
        self.next_read = now + READ_GAP;
        backend.request(Req::SongRating { video_id, round: self.round });
    }

    fn sync(&mut self, backend: &Backend, ctx: &Context, now: f64, wanted: &[String]) {
        if self.entries.len() > KEEP {
            self.entries.retain(|id, entry| matches!(entry, Entry::Reading { .. }) || wanted.contains(id));
        }
        if self.in_flight.len() >= MAX_READS {
            return;
        }
        // The overlay reports one upload at a time. The player goes first and large
        // lists only ask for rows on screen, spaced out even when scrolling.
        let mut next_retry = f64::INFINITY;
        let next = wanted.iter().find_map(|id| match self.entries.get(id) {
            None => Some((id, true)),
            Some(Entry::RetryAt(at)) if *at <= now => Some((id, false)),
            Some(Entry::RetryAt(at)) => {
                next_retry = next_retry.min(*at);
                None
            }
            _ => None,
        });
        if let Some((id, retry_on_failure)) = next {
            if now >= self.next_read {
                self.request(backend, id.clone(), now, retry_on_failure);
                ctx.request_repaint_after(Duration::from_secs_f64(READ_GAP));
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(self.next_read - now));
            }
        } else if next_retry.is_finite() {
            ctx.request_repaint_after(Duration::from_secs_f64(next_retry.max(self.next_read) - now));
        }
    }
}

#[derive(Clone, Default)]
struct Rows {
    enabled: bool,
    icons: bool,
    dim: bool,
    ratings: HashMap<String, SongRating>,
    wanted: HashSet<String>,
    visible: Vec<String>,
}

impl Rows {
    fn rating(&self, id: &str, liked: bool) -> Option<SongRating> {
        // Liked Music is already loaded from the account. Show its hearts while
        // the individual requests catch up, and prefer the newer answer when it arrives.
        self.ratings.get(id).copied().or(liked.then_some(SongRating::Like))
    }
}

fn rows_id() -> Id {
    Id::unique("song-ratings")
}

pub(super) fn rating_id(track: &Track) -> &str {
    track.stands_for.as_deref().unwrap_or(&track.id)
}

pub(super) fn rated_track(track: &Track) -> Track {
    let mut track = track.clone();
    if let Some(video) = track.stands_for.take() {
        track.id = video;
        track.video = true;
    }
    track
}

pub(super) fn row(ui: &Ui, track: &Track, liked: bool, hovered: bool) -> (Option<SongRating>, bool, bool) {
    let (rating, icons, dim, added) = ui.data_mut(|d| {
        let rows = d.get_temp_mut_or_default::<Rows>(rows_id());
        if !rows.enabled || track.id.is_empty() {
            return (None, false, false, false);
        }
        let id = rating_id(track);
        let rating = rows.rating(id, liked);
        if rows.icons && hovered && rating.is_none() {
            rows.visible.insert(0, id.to_owned());
        } else {
            rows.visible.push(id.to_owned());
        }
        (rating, rows.icons, rows.dim && rating == Some(SongRating::Dislike), !rows.wanted.contains(id))
    });
    if added {
        ui.ctx().request_repaint();
    }
    (rating, icons, dim)
}

pub(super) fn player_button(app: &mut App, ui: &Ui, rect: Rect, track: &Track, size: f32, visible: bool) {
    let disliked = app.heard_disliked();
    let name = if disliked { crate::tr!("ui-remove-dislike") } else { crate::tr!("ui-dislike-song") };
    let resp = widgets::named(ui.interact(rect, ui.scope_id().with("dislike"), Sense::click()), name)
        .on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let a = theme::anim_bool(ui.ctx(), resp.id.with("show"), visible || disliked || resp.has_focus(), 0.15);
    ui.painter().circle_filled(rect.center(), rect.width() / 2.0, theme::glass(0.1 * h));
    let color = if disliked { theme::RED } else { theme::lerp_color(theme::text_dim(), theme::text(), h) };
    super::vector::dislike(ui, rect.center(), size, disliked, theme::with_alpha(color, a));
    widgets::focus_ring(ui, &resp, rect, rect.width() / 2.0);
    if resp.clicked() {
        app.actions.push(if disliked { Action::RemoveDislike(track.id.clone()) } else { Action::Dislike(track.clone()) });
    }
}

impl App {
    /// Once a frame, before the hearts are drawn: the like count for the one the last frame
    /// had the pointer on, asked for when it isn't known.
    pub(super) fn sync_heart_likes(&mut self, ctx: &Context, now: f64) {
        let Some(hover) = ctx.data_mut(|d| d.remove_temp::<HeartHover>(heart_hover_id())) else { return };
        let Some(id) = hover.on else { return };
        let mut rest = HeartRest::follow(hover.rest, id, now);
        if !self.likes.contains_key(&rest.id)
            && crate::jam::is_video_id(&rest.id)
            && let Some(wait) = rest.wait(now)
        {
            if wait > 0.0 {
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
            } else {
                rest.asked = true;
                self.request_watch_info(rest.id.clone());
            }
        }
        rest.likes = self.likes.get(&rest.id).copied().flatten();
        ctx.data_mut(|d| d.insert_temp(heart_hover_id(), HeartHover { on: None, rest: Some(rest) }));
    }

    // Run during painting, so a logic-only tick cannot consume the visible
    // tracks before the next frame has a chance to report them again.
    pub(super) fn sync_ratings(&mut self, ctx: &Context, now: f64) {
        let settings = &self.rating_settings;
        let visible = ctx.data_mut(|d| std::mem::take(&mut d.get_temp_mut_or_default::<Rows>(rows_id()).visible));
        let enabled = self.logged_in && (settings.list_icons || settings.dim_disliked);
        let mut wanted = Vec::new();
        let playing = self.playing_id().filter(|id| self.logged_in && !id.is_empty()).map(str::to_owned);
        let listed = self.current_id().filter(|id| self.logged_in && !id.is_empty() && Some(*id) != playing.as_deref()).map(str::to_owned);
        let changed = playing.as_deref().map(|id| (id, self.generation)) != self.ratings.playing.as_ref().map(|(id, g)| (id.as_str(), *g));
        if changed {
            self.ratings.playing = playing.clone().map(|id| (id, self.generation));
            for id in [&playing, &listed].into_iter().flatten() {
                if !matches!(self.ratings.entries.get(id), Some(Entry::Confirmed(_))) {
                    self.ratings.entries.remove(id);
                }
            }
        }
        let liked_whole = self.lists.get(LIKED_MUSIC).is_some_and(|o| o.complete);
        let playing = self.ratings.playing.as_ref().map(|(id, _)| id.as_str());
        let always = player_reads(&mut wanted, playing, listed.as_deref(), settings.player_button || self.remote_enabled, &self.liked, liked_whole);
        if enabled {
            wanted.extend(visible);
        }
        // A liked song can't also be disliked: its rating is known without asking, which
        // spares a request for every row of Liked Music.
        let fetch: Vec<String> = wanted
            .iter()
            .enumerate()
            .filter(|(i, id)| *i < always || !self.liked.contains(*id))
            .map(|(_, id)| id.clone())
            .collect();
        self.ratings.sync(&self.backend, ctx, now, &fetch);
        let mut ratings: HashMap<_, _> = wanted.iter().filter_map(|id| Some((id.clone(), self.ratings.shown(id, &self.liked)?))).collect();
        ratings.extend(self.pending_unlikes().iter().map(|id| (id.clone(), SongRating::Indifferent)));
        ctx.data_mut(|d| d.insert_temp(rows_id(), Rows {
            enabled,
            icons: settings.list_icons,
            dim: settings.dim_disliked,
            ratings,
            wanted: wanted.into_iter().collect(),
            visible: Vec::new(),
        }));
    }
}

/// The player's songs whose ratings are wanted, put first in `wanted`; returns how many of
/// them are asked even when liked. What's playing always is, for the dislike button or a
/// remote. Otherwise only a heart that Liked Music can't tell is asked for: a song not in
/// it while not all of it is here, as when one resumes before it loads (#933).
fn player_reads(wanted: &mut Vec<String>, playing: Option<&str>, listed: Option<&str>, button: bool, liked: &HashSet<String>, liked_whole: bool) -> usize {
    let unknown = |id: &str| !liked_whole && !liked.contains(id);
    let mut always = 0;
    if let Some(id) = playing
        && (button || unknown(id))
    {
        wanted.push(id.to_owned());
        always = usize::from(button);
    }
    if let Some(id) = listed.filter(|id| unknown(id)) {
        wanted.push(id.to_owned());
    }
    always
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlike_duration_defaults_to_600_ms_and_stays_in_range() {
        let defaults = Settings::load(|_| None);
        assert!(defaults.confirm_unlike);
        assert!(defaults.unlike_notices);
        assert_eq!(defaults.unlike_hold_ms, 600.0);
        for (saved, expected) in [("0", 200.0), ("450", 450.0), ("3000", 3000.0), ("6000", 3000.0), ("NaN", 600.0)] {
            let settings = Settings::load(|key| (key == UNLIKE_MS).then(|| saved.to_owned()));
            assert_eq!(settings.unlike_hold_ms, expected);
        }
        assert_eq!(Settings::load(|key| (key == "ratings_unlike_hold_seconds").then(|| "2".to_owned())).unlike_hold_ms, 2000.0);
        assert!(!Settings::load(|key| (key == "ratings_unlike_notices").then(|| "0".to_owned())).unlike_notices);
    }

    #[test]
    fn an_unlike_hold_scales_to_the_setting_and_restores_in_one_second() {
        for seconds in [0.2, 1.5, 3.0] {
            let target = Id::unique("song");
            let mut hold = UnlikeHold { target, last_pass: 0, input: HoldInput::Pointer, phase: HoldPhase::Pressed(0.0), progress: 0.0, hint_until: 0.0 };
            assert!(!hold.update(seconds / 2.0, seconds, true, false, false));
            assert_eq!(hold.progress, 0.5);
            assert!(!hold.update(seconds / 2.0, seconds, false, true, true));
            assert!(hold.hint_until > seconds / 2.0);
            assert!(!hold.update(seconds / 2.0 + 0.5, seconds, false, false, false));
            assert_eq!(hold.progress, 0.25);
            assert!(!hold.update(seconds / 2.0 + 1.0, seconds, false, false, false));
            assert_eq!(hold.progress, 0.0);
            hold.phase = HoldPhase::Pressed(10.0);
            assert!(hold.update(10.0 + seconds + 0.001, seconds, true, false, false));
            assert_eq!(hold.progress, 1.0);
            assert!(!hold.update(10.0 + seconds + 0.1, seconds, true, false, false));
        }
    }

    #[test]
    fn ordinary_likes_click_and_changing_the_target_requires_a_new_hold() {
        use egui::{Event, Modifiers, RawInput};

        let ctx = Context::default();
        Settings::load(|_| None).share_unlike_settings(&ctx, 0);
        let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(44.0, 34.0));
        let center = rect.center();
        let frame = |time, target: &str, liked, events| {
            let input = RawInput { time: Some(time), events, ..Default::default() };
            let mut result = None;
            ctx.run_ui(input, |ui| {
                let response = ui.interact(rect, Id::unique("rating-button"), Sense::click());
                result = Some(like_gesture(ui, &response, target, liked, None));
            })
            .textures_delta
            .clear();
            result.unwrap()
        };
        let press = |pressed| Event::PointerButton { pos: center, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(0.0, "first", false, vec![Event::PointerMoved(center)]);
        frame(0.1, "first", false, vec![press(true)]);
        assert!(frame(0.2, "first", false, vec![press(false)]).activate);
        frame(0.3, "first", true, vec![press(true)]);
        let quick = frame(0.4, "first", true, vec![press(false)]);
        assert!(quick.hint);
        assert!(!quick.activate);
        frame(0.5, "first", true, vec![press(true)]);
        assert!(frame(1.0, "first", true, vec![]).progress > 0.0);
        assert_eq!(frame(2.0, "second", true, vec![]).progress, 0.0);
        assert!(!frame(3.6, "first", true, vec![]).activate);
        assert!(!frame(3.7, "second", true, vec![press(false)]).activate);
        frame(4.0, "second", true, vec![press(true)]);
        assert!(!frame(4.59, "second", true, vec![]).activate);
        assert!(frame(4.61, "second", true, vec![]).activate);
        assert!(!frame(4.7, "second", false, vec![press(false)]).activate);
    }

    #[test]
    fn a_heart_asks_for_its_likes_once_the_pointer_has_rested_on_it() {
        let mut rest = HeartRest::follow(None, "first".into(), 10.0);
        assert!(rest.wait(10.0).is_some_and(|wait| wait > 0.29));
        // Another song's heart: the wait starts over.
        rest = HeartRest::follow(Some(rest), "second".into(), 10.25);
        assert!(rest.wait(10.25).is_some_and(|wait| wait > 0.29));
        rest = HeartRest::follow(Some(rest), "second".into(), 10.5);
        assert!(rest.wait(10.5).is_some_and(|wait| wait > 0.0));
        rest = HeartRest::follow(Some(rest), "second".into(), 10.6);
        assert_eq!(rest.wait(10.6), Some(0.0));
        // Asked: not again however long it stays, even when nothing came back.
        rest.asked = true;
        rest = HeartRest::follow(Some(rest), "second".into(), 60.0);
        assert_eq!(rest.wait(60.0), None);
        // Left and come back to: that's another stay.
        assert_eq!(HeartRest::follow(None, "second".into(), 61.0).wait(62.0), Some(0.0));
    }

    #[test]
    fn a_heart_tells_its_likes_or_what_it_said_before() {
        use egui::{Event, Pos2, RawInput, Shape};

        let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(30.0, 30.0));
        // The tooltip of the heart that rates "song", with `known` the last count looked up.
        let tip = |known: Option<(&str, Option<u64>)>, fallback: Option<&str>, hint: bool| {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx, "", &[]);
            let mut shown = Vec::new();
            for (i, events) in [vec![Event::PointerMoved(rect.center())], vec![], vec![], vec![]].into_iter().enumerate() {
                if let Some((id, likes)) = known {
                    let rest = HeartRest { id: id.to_owned(), since: 0.0, asked: true, likes };
                    ctx.data_mut(|d| d.insert_temp(heart_hover_id(), HeartHover { on: None, rest: Some(rest) }));
                }
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), time: Some(i as f64), events, ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    let response = ui.interact(rect, Id::unique("heart"), Sense::click());
                    likes_tip(&response, "song", fallback, hint);
                });
                output.textures_delta.clear();
                shown = output.shapes.iter().filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                }).collect();
            }
            let hover = ctx.data(|d| d.get_temp::<HeartHover>(heart_hover_id()));
            assert_eq!(hover.and_then(|h| h.on).as_deref(), Some("song"), "the app is told which heart it is");
            shown
        };
        let count = vec![likes_text(69_700)];
        let label = vec!["Like".to_owned()];
        assert_eq!(tip(Some(("song", Some(69_700))), Some("Like"), false), count);
        assert_eq!(tip(Some(("song", Some(69_700))), None, false), count);
        // Hidden, not known yet, or another song's.
        assert_eq!(tip(Some(("song", None)), Some("Like"), false), label);
        assert_eq!(tip(None, Some("Like"), false), label);
        assert_eq!(tip(Some(("other", Some(5))), Some("Like"), false), label);
        assert!(tip(None, None, false).is_empty());
        assert!(tip(Some(("song", Some(69_700))), Some("Like"), true).is_empty(), "over hold to remove");
    }

    #[test]
    fn skipping_after_a_dislike_is_opt_in() {
        assert!(!Settings::load(|_| None).skip_disliked);
        for value in ["0", "1"] {
            let settings = Settings::load(|key| (key == "ratings_skip_disliked").then(|| value.to_owned()));
            assert_eq!(settings.skip_disliked, value == "1");
        }
    }

    #[test]
    fn a_music_video_left_alone_by_an_unlike_shows_as_it_was_read() {
        let liked: HashSet<String> = ["video".to_owned()].into();
        let mut ratings = Ratings::default();
        // Unliking both versions shows both unrated at once.
        ratings.confirm("video", SongRating::Indifferent);
        ratings.read_back("video", Some(SongRating::Dislike));
        assert_eq!(ratings.get("video"), Some(SongRating::Dislike));
        assert_eq!(ratings.shown("video", &liked), Some(SongRating::Dislike));
        assert!(!ratings.is_liked("video", &liked));
        // Read with no rating: nothing assumed for it any more, so it's read again.
        ratings.confirm("video", SongRating::Indifferent);
        ratings.read_back("video", None);
        assert!(!ratings.entries.contains_key("video"));
        assert!(ratings.is_liked("video", &liked), "Liked Music's word until it's read");
    }

    #[test]
    fn a_rating_from_before_an_edit_cannot_replace_a_new_read() {
        let mut ratings = Ratings::default();
        ratings.entries.insert("song".into(), Entry::Reading { round: 1, retry_on_failure: true });
        ratings.in_flight.insert(1);
        ratings.invalidate("song");
        ratings.entries.insert("song".into(), Entry::Reading { round: 2, retry_on_failure: true });
        ratings.in_flight.insert(2);
        ratings.finish("song".into(), 1, Some(SongRating::Dislike), 0.0);
        assert!(ratings.get("song").is_none());
        assert_eq!(ratings.in_flight.len(), 1);
        ratings.finish("song".into(), 2, Some(SongRating::Indifferent), 0.0);
        assert_eq!(ratings.get("song"), Some(SongRating::Indifferent));
        assert!(ratings.in_flight.is_empty());
    }

    #[test]
    fn a_confirmed_write_replaces_a_read_even_when_its_reply_arrives_later() {
        use SongRating::*;

        for (written, read) in [(Dislike, Some(Indifferent)), (Dislike, None), (Indifferent, Some(Dislike))] {
            let mut ratings = Ratings::default();
            ratings.entries.insert("video".into(), Entry::Reading { round: 1, retry_on_failure: true });
            ratings.in_flight.insert(1);
            ratings.confirm("audio", Dislike);
            ratings.confirm("video", written);
            assert_eq!(ratings.get("video"), Some(written));
            ratings.finish("video".into(), 1, read, 0.0);
            assert_eq!(ratings.get("video"), Some(written));
            assert_eq!(ratings.get("audio"), Some(Dislike));
            assert!(ratings.in_flight.is_empty());
            ratings.refresh();
            assert_eq!(ratings.get("video"), None);
        }
    }

    #[test]
    fn a_row_keeps_the_heart_of_a_liked_video_read_as_unrated() {
        let mut ratings = Ratings::default();
        let liked = HashSet::from(["video".to_owned()]);
        ratings.entries.insert("video".into(), Entry::Reading { round: 1, retry_on_failure: false });
        ratings.finish("video".into(), 1, Some(SongRating::Indifferent), 0.0);
        assert_eq!(ratings.shown("video", &liked), None, "Liked Music's heart shows");
        assert_eq!(ratings.shown("video", &HashSet::new()), Some(SongRating::Indifferent));
        ratings.confirm("video", SongRating::Indifferent);
        assert_eq!(ratings.shown("video", &liked), Some(SongRating::Indifferent), "unliked here");
    }

    #[test]
    fn row_rating_shows_liked_music_first_and_prefers_the_fresh_answer() {
        let mut rows = Rows::default();
        assert_eq!(rows.rating("song", true), Some(SongRating::Like));
        rows.ratings.insert("song".into(), SongRating::Dislike);
        assert_eq!(rows.rating("song", true), Some(SongRating::Dislike));
        rows.ratings.insert("song".into(), SongRating::Indifferent);
        assert_eq!(rows.rating("song", true), Some(SongRating::Indifferent));
    }

    #[test]
    fn ratings_is_liked_prefers_known_rating_over_liked_set() {
        let mut ratings = Ratings::default();
        let liked = HashSet::from(["cached".to_owned()]);
        assert!(ratings.is_liked("cached", &liked));
        assert!(!ratings.is_liked("resumed", &liked));

        // Resumed song whose rating comes back as Like before or without Liked Music loading.
        ratings.entries.insert("resumed".into(), Entry::Reading { round: 1, retry_on_failure: true });
        ratings.finish("resumed".into(), 1, Some(SongRating::Like), 0.0);
        assert!(ratings.is_liked("resumed", &liked));

        // A confirmed unlike or dislike overrides a stale entry in the Liked Music set.
        ratings.confirm("cached", SongRating::Indifferent);
        assert!(!ratings.is_liked("cached", &liked));
        ratings.confirm("cached", SongRating::Dislike);
        assert!(!ratings.is_liked("cached", &liked));
    }

    #[test]
    fn a_liked_video_read_as_unrated_stays_liked_through_its_song_version() {
        // Liked Music lists a liked music video under its song version (stands_for), and the
        // video's own read comes back unrated.
        let mut ratings = Ratings::default();
        let liked = HashSet::from(["video".to_owned()]);
        for read in [Some(SongRating::Indifferent), None] {
            ratings.entries.insert("video".into(), Entry::Reading { round: 1, retry_on_failure: false });
            ratings.finish("video".into(), 1, read, 0.0);
            assert!(ratings.is_liked("video", &liked));
        }
        ratings.entries.insert("video".into(), Entry::Reading { round: 2, retry_on_failure: false });
        ratings.finish("video".into(), 2, Some(SongRating::Dislike), 0.0);
        assert!(!ratings.is_liked("video", &liked));
    }

    #[test]
    fn a_failed_dislike_shows_what_it_was_again() {
        // Disliking confirms at once; failing, the rating is read again and Liked Music shows
        // meanwhile.
        let mut ratings = Ratings::default();
        let liked = HashSet::from(["song".to_owned()]);
        ratings.confirm("song", SongRating::Dislike);
        assert!(!ratings.is_liked("song", &liked));
        ratings.invalidate("song");
        assert_eq!(ratings.get("song"), None);
        assert!(ratings.is_liked("song", &liked));
    }

    #[test]
    fn the_player_asks_for_a_heart_only_when_liked_music_cannot_tell() {
        let liked = HashSet::from(["liked".to_owned()]);
        let reads = |playing, listed, button, whole| {
            let mut wanted = Vec::new();
            let always = player_reads(&mut wanted, playing, listed, button, &liked, whole);
            (wanted, always)
        };
        // The dislike button (or a remote) wants what's playing, liked or not.
        assert_eq!(reads(Some("liked"), None, true, true), (vec!["liked".to_owned()], 1));
        // Otherwise a liked song needs no read.
        assert_eq!(reads(Some("liked"), Some("liked"), false, false), (vec![], 0));
        // Nor does any song once all of Liked Music is here.
        assert_eq!(reads(Some("other"), Some("other"), false, true), (vec![], 0));
        // A song not (yet) in it is asked for: playing, or resumed with the queue.
        assert_eq!(reads(Some("other"), Some("next"), false, false), (vec!["other".to_owned(), "next".to_owned()], 0));
        assert_eq!(reads(None, Some("next"), true, false), (vec!["next".to_owned()], 0));
    }

    #[test]
    fn coming_back_to_the_window_asks_again_only_after_a_while() {
        let mut ratings = Ratings::default();
        let mut focused = false;
        let mut refresh = |ratings: &mut Ratings, now, is_focused| {
            super::super::window_refocused(&mut focused, is_focused) && ratings.refresh_if_stale(now)
        };
        assert!(!refresh(&mut ratings, 0.0, true));
        assert!(!refresh(&mut ratings, REFRESH_AFTER - 1.0, false));
        assert!(refresh(&mut ratings, REFRESH_AFTER, true));
        ratings.confirm("song", SongRating::Dislike);
        assert!(!refresh(&mut ratings, REFRESH_AFTER + 4.0, false));
        assert!(!refresh(&mut ratings, REFRESH_AFTER + 5.0, true));
        assert_eq!(ratings.get("song"), Some(SongRating::Dislike));
        assert!(!refresh(&mut ratings, 2.0 * REFRESH_AFTER, true));
        assert!(!refresh(&mut ratings, 2.0 * REFRESH_AFTER, false));
        assert!(refresh(&mut ratings, 2.0 * REFRESH_AFTER, true));
        assert_eq!(ratings.get("song"), None);
    }

    #[test]
    fn a_missing_rating_is_retried_once() {
        let mut ratings = Ratings::default();
        ratings.entries.insert("song".into(), Entry::Reading { round: 1, retry_on_failure: true });
        ratings.finish("song".into(), 1, None, 10.0);
        assert!(matches!(ratings.entries["song"], Entry::RetryAt(at) if at == 10.0 + RETRY_DELAY));
        ratings.entries.insert("song".into(), Entry::Reading { round: 2, retry_on_failure: false });
        ratings.finish("song".into(), 2, None, 13.0);
        assert!(matches!(ratings.entries["song"], Entry::Ready(None)));
    }

    #[test]
    fn hovering_an_unrated_row_reveals_a_heart_that_likes_without_playing() {
        use egui::{Color32, Event, Modifiers, PointerButton, Pos2, RawInput, Shape, vec2};
        use SongRating::*;

        let track = Track { id: "audio".into(), title: "Song".into(), stands_for: Some("video".into()), ..Default::default() };
        let opts = widgets::RowOpts { number: None, playlist_number: None, show_album: false, plays_col: false, plays: None, dur_w: 0.0, current: false, playing: false, accent: Color32::RED, time: 0.0, liked: false, added: None, playlist: None, smart_shuffle: false, pick: false, selected: None, focused: None, remove: None, queue_remove: None, album_artists: false, replays: false, hidden: false, artist_col: false };
        let look = &crate::preset::active().app.row_look;
        // The neutral rating is only known after the account's reply.
        for (rating, icons) in [(None, true), (Some(Indifferent), true), (Some(Like), true), (Some(Dislike), true), (Some(Indifferent), false)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx, "", &[]);
            let ratings = rating.into_iter().map(|rating| ("video".to_owned(), rating)).collect();
            ctx.data_mut(|d| d.insert_temp(rows_id(), Rows { enabled: true, icons, ratings, ..Default::default() }));

            let mut time = 0.0;
            let mut frame = |events| {
                time += 0.1;
                let mut slot = Pos2::ZERO;
                let mut row_middle = Pos2::ZERO;
                let mut played = false;
                let mut acts = Vec::new();
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 400.0))), time: Some(time), events, ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    row_middle = ui.cursor().min + vec2(100.0, look.height / 2.0);
                    slot = ui.cursor().min + vec2(ui.available_width() - 41.0 - look.pad - 14.0, look.height / 2.0);
                    played = widgets::track_row(ui, &track, &opts, &mut acts).clicked();
                });
                output.textures_delta.clear();
                // The heart is a texture of its own, the thumbs-down another.
                let textures = ctx.tex_manager();
                let heart = output.shapes.iter().any(|s| {
                    matches!(&s.shape, Shape::Mesh(m) if m.calc_bounds().center().distance(slot) < 1.0
                        && textures.read().meta(m.texture_id).is_some_and(|m| m.name.starts_with("icon-heart")))
                });
                (slot, row_middle, heart, played, acts)
            };

            let (slot, row_middle, heart, _, _) = frame(vec![]);
            assert_eq!(heart, icons && rating == Some(Like), "idle {rating:?}");
            let (_, _, heart, _, _) = frame(vec![Event::PointerMoved(row_middle)]);
            assert_eq!(heart, icons && matches!(rating, Some(Like | Indifferent)), "hovered {rating:?}");
            frame(vec![Event::PointerMoved(slot)]);
            let click = |pressed| Event::PointerButton { pos: slot, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            frame(vec![click(true)]);
            let (_, _, _, played, acts) = frame(vec![click(false)]);
            match (rating, icons) {
                (Some(Indifferent), true) => assert!(matches!(&acts[..], [Action::Like(t, true)] if t.id == "video" && t.stands_for.is_none())),
                (Some(Like), true) => assert!(matches!(&acts[..], [Action::RemoveLike(t)] if t.id == "video" && t.stands_for.is_none())),
                (Some(Dislike), true) => assert!(matches!(&acts[..], [Action::RemoveDislike(id)] if id == "video")),
                _ => assert!(acts.is_empty()),
            }
            assert_eq!(played, rating.is_none() || !icons);
        }
    }
}
