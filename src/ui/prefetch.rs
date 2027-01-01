//! Covers just off the screen, loaded before they're scrolled to.
//!
//! While [`super::pages::page`] lays itself out, the covers it skips for being off screen are
//! noted ([`cover`], [`rows`]). Once everything on screen has asked for its own, the nearest of
//! them the page is scrolling to are loaded ([`finish`]).

use eframe::egui;
use egui::{Rect, Ui, Vec2, pos2, vec2};

use crate::model::{Thumb, Track, pick_thumb, sized_for};

/// How far off the screen a cover is loaded.
const NEAR: Vec2 = vec2(260.0, 480.0);
/// The most covers loading ahead at once: fewer than the downloads that run side by side
/// (`images::MAX_DOWNLOADS`), so one that comes on screen doesn't wait for these.
const MAX_LOADING: usize = 6;

/// A cover off the screen, `away` points from it.
#[derive(Clone)]
struct Wanted {
    away: f32,
    url: String,
    px: u32,
    wide: bool,
}

/// The page being laid out: which way it, and the shelf being laid out in it, scroll.
#[derive(Clone)]
struct Ahead {
    down: bool,
    right: bool,
    wanted: Vec<Wanted>,
}

/// `None` outside the page: covers elsewhere (the queue, now playing) aren't noted.
fn with<R>(ctx: &egui::Context, f: impl FnOnce(&mut Option<Ahead>) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default(egui::Id::unique("prefetch"))))
}

/// Whether the scroll area `id`, now at `offset`, last scrolled forward. It does until it's
/// first scrolled back, and keeps its way while it rests.
fn forward(ctx: &egui::Context, id: egui::Id, offset: f32) -> bool {
    ctx.data_mut(|d| {
        let last = d.get_temp_mut_or_insert_with(id, || (offset, true));
        if (offset - last.0).abs() > 0.5 {
            *last = (offset, offset > last.0);
        }
        last.1
    })
}

/// Start noting the covers off screen of the page `id`.
pub fn begin(ctx: &egui::Context, id: egui::Id) {
    let down = ctx.data(|d| d.get_temp::<(f32, bool)>(id)).is_none_or(|last| last.1);
    with(ctx, |a| *a = Some(Ahead { down, right: true, wanted: Vec::new() }));
}

/// `add` lays out the shelf `id`, scrolled sideways to `offset`.
pub fn shelf<R>(ctx: &egui::Context, id: egui::Id, offset: f32, add: impl FnOnce() -> R) -> R {
    let right = forward(ctx, id, offset);
    let set = |right| with(ctx, |a| if let Some(a) = a { a.right = right });
    set(right);
    let out = add();
    set(true);
    out
}

/// Note a cover of `px` pixels for an item at `rect`, if it's off screen but near, and ahead.
pub fn cover(ui: &Ui, rect: Rect, thumbs: &[Thumb], px: u32, wide: bool) {
    cover_within(ui, rect, thumbs, px, wide, NEAR);
}

/// Note the covers of a long list's rows up to a screenful away, most of which
/// `widgets::visible_rows` never builds: `track(i)` is row `i` of `n`, the first at `top`.
pub fn rows<'a>(ui: &Ui, top: f32, n: usize, track: impl Fn(usize) -> &'a Track) {
    let (clip, h) = (ui.clip_rect(), super::widgets::row_height(ui));
    let screen = clip.height().max(0.0);
    let row = |y: f32| (((y - top) / h).floor().max(0.0) as usize).min(n);
    let px = (crate::preset::active().app.row_look.thumb_px * ui.ctx().pixels_per_point()) as u32;
    for i in row(clip.top() - screen)..row(clip.bottom() + screen + h) {
        let rect = Rect::from_min_size(pos2(clip.left(), top + i as f32 * h), vec2(clip.width(), h));
        cover_within(ui, rect, &track(i).thumbs, px, false, vec2(0.0, screen));
    }
}

fn cover_within(ui: &Ui, rect: Rect, thumbs: &[Thumb], px: u32, wide: bool, near: Vec2) {
    let px = super::widgets::fetch_px(px);
    with(ui.ctx(), |a| {
        let Some(a) = a else { return };
        let Some(away) = away(ui.clip_rect(), rect, near, a.down, a.right) else { return };
        if let Some(t) = pick_thumb(thumbs, px.min(544)) {
            a.wanted.push(Wanted { away, url: t.url.clone(), px, wide });
        }
    });
}

/// How far `rect` is off `clip`, unless it's on it, further than `near`, or the other way
/// than it scrolls: what was scrolled past has mostly been loaded already.
fn away(clip: Rect, rect: Rect, near: Vec2, down: bool, right: bool) -> Option<f32> {
    let axis = |before: f32, after: f32, near: f32, forward: bool| match (before > 0.0, after > 0.0) {
        (false, false) => Some(0.0),
        (true, _) => (!forward && before <= near).then_some(before),
        (_, true) => (forward && after <= near).then_some(after),
    };
    let x = axis(clip.left() - rect.right(), rect.left() - clip.right(), near.x, right)?;
    let y = axis(clip.top() - rect.bottom(), rect.top() - clip.bottom(), near.y, down)?;
    (x + y > 0.0).then_some(x + y)
}

/// The page `id` is laid out, scrolled to `offset`: load the nearest covers noted, a few at a
/// time. Ones already loaded don't count toward that. Each that arrives draws a new frame,
/// which goes on with the next.
pub fn finish(ctx: &egui::Context, id: egui::Id, offset: f32) {
    forward(ctx, id, offset);
    let Some(Ahead { mut wanted, .. }) = with(ctx, Option::take) else { return };
    wanted.sort_by(|a, b| a.away.total_cmp(&b.away));
    let pending = |url: &str, px: u32| matches!(egui::Image::new(url).load_for_size(ctx, Vec2::splat(px as f32)), Ok(egui::load::TexturePoll::Pending { .. }));
    // Ones from earlier frames still take a download each, also once the page has turned
    // back or another is open.
    let id = egui::Id::unique("prefetch-loading");
    let mut loading: Vec<(String, u32)> = ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default(id)));
    loading.retain(|(url, px)| pending(url, *px));
    for w in wanted {
        if loading.len() >= MAX_LOADING {
            break;
        }
        let url = sized_for(&w.url, w.px, w.wide);
        if !loading.iter().any(|(l, _)| *l == url) && pending(&url, w.px) {
            loading.push((url, w.px));
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, loading));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::load::{SizeHint, SizedTexture, TextureLoadResult, TextureLoader, TexturePoll};
    use std::sync::{Arc, Mutex};

    /// Notes what's asked of it, in order. `loaded` is there, all else keeps loading.
    #[derive(Default)]
    struct Asked {
        urls: Mutex<Vec<String>>,
        loaded: Vec<String>,
    }

    impl TextureLoader for Asked {
        fn id(&self) -> &str { "prefetch::tests::Asked" }
        fn load(&self, _: &egui::Context, uri: &str, _: egui::TextureOptions, _: SizeHint) -> TextureLoadResult {
            let mut urls = self.urls.lock().unwrap();
            if !urls.iter().any(|u| u == uri) {
                urls.push(uri.to_owned());
            }
            if self.loaded.iter().any(|u| u == uri) {
                return Ok(TexturePoll::Ready { texture: SizedTexture::new(egui::TextureId::default(), Vec2::splat(1.0)) });
            }
            Ok(TexturePoll::Pending { size: None })
        }
        fn forget(&self, _: &str) {}
        fn forget_all(&self) {}
        fn byte_size(&self) -> usize { 0 }
    }

    fn thumb(i: usize) -> Thumb {
        Thumb { url: format!("https://example.com/{i}"), width: 400, height: 400 }
    }

    fn url(i: usize) -> String {
        thumb(i).url
    }

    /// Lay out a page 600 high at each of `offsets` in turn; what the last one asked for.
    fn asked(loaded: &[usize], offsets: &[f32], page: impl Fn(&Ui, f32)) -> Vec<String> {
        let ctx = egui::Context::default();
        let asked = Arc::new(Asked { loaded: loaded.iter().map(|&i| url(i)).collect(), ..Default::default() });
        ctx.add_texture_loader(asked.clone());
        let id = egui::Id::unique("page");
        for &offset in offsets {
            asked.urls.lock().unwrap().clear();
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                ui.set_clip_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)));
                begin(ui.ctx(), id);
                page(ui, -offset);
                finish(ui.ctx(), id, offset);
            });
            out.textures_delta.clear();
        }
        asked.urls.lock().unwrap().clone()
    }

    /// A column of 40 covers 100 apart.
    fn column(ui: &Ui, top: f32) {
        for i in 0..40 {
            cover(ui, Rect::from_min_size(pos2(0.0, top + i as f32 * 100.0), vec2(100.0, 90.0)), &[thumb(i)], 100, false);
        }
    }

    #[test]
    fn covers_come_nearest_first_the_way_the_page_scrolls() {
        let all: Vec<usize> = (0..40).collect();
        // Down, with 10 to 16 on screen or touching it.
        assert_eq!(asked(&all, &[0.0, 1000.0, 1000.0], column), [17, 18, 19, 20].map(url));
        // And back up: those below aren't asked for.
        assert_eq!(asked(&all, &[0.0, 2000.0, 1000.0, 1000.0], column), [9, 8, 7, 6, 5].map(url));
    }

    #[test]
    fn only_a_few_load_at_once_and_loaded_ones_do_not_count() {
        let dense = |ui: &Ui, top: f32| {
            for i in 0..100 {
                cover(ui, Rect::from_min_size(pos2(0.0, top + i as f32 * 20.0), vec2(20.0, 20.0)), &[thumb(i)], 20, false);
            }
        };
        assert_eq!(asked(&[], &[0.0], dense).len(), MAX_LOADING);
        assert_eq!(asked(&[31, 32, 33], &[0.0], dense).len(), MAX_LOADING + 3);
        // One cover on many songs takes one of the places, not all.
        let album = |ui: &Ui, top: f32| {
            for i in 0..50 {
                cover(ui, Rect::from_min_size(pos2(0.0, top + i as f32 * 20.0), vec2(20.0, 20.0)), &[thumb(i / 10)], 20, false);
            }
        };
        assert_eq!(asked(&[], &[0.0], album), [3, 4].map(url));
    }

    /// Ones asked for before the page turned back keep downloading, so they keep their places.
    #[test]
    fn covers_still_loading_count_after_the_page_turns_back() {
        let got = asked(&[], &[0.0, 2000.0, 1000.0, 1000.0], column);
        assert_eq!(got, [7, 8, 9, 10, 27, 28].map(url));
        // Had those loaded, the next ones the new way would be asked for.
        let loaded = [7, 8, 9, 10, 17, 18, 19, 20, 27, 28, 29, 30];
        assert_eq!(asked(&loaded, &[0.0, 2000.0, 1000.0, 1000.0], column), [9, 8, 7, 6, 5].map(url));
    }

    /// A playlist only builds about a row past the screen; its covers load a screenful ahead.
    #[test]
    fn a_long_list_loads_covers_of_rows_it_has_not_built() {
        let songs: Vec<Track> = (0..200).map(|i| Track { id: i.to_string(), thumbs: vec![thumb(i)], ..Default::default() }).collect();
        let all: Vec<usize> = (0..200).collect();
        let h = Mutex::new(0.0);
        let list = |ui: &Ui, top: f32| {
            *h.lock().unwrap() = super::super::widgets::row_height(ui);
            rows(ui, top, songs.len(), |i| &songs[i]);
        };
        let got = asked(&all, &[0.0, 3000.0, 3000.0], list);
        let h = *h.lock().unwrap();
        let first = (3600.0 / h).ceil() as usize;
        assert_eq!(got.first(), Some(&url(first)));
        assert!(got.len() as f32 >= (600.0 / h).floor(), "{} rows", got.len());
        // Its end, and a list shorter than the screen, have nothing past them.
        assert!(asked(&all, &[0.0, 200.0 * h - 600.0, 200.0 * h - 600.0], list).is_empty());
        assert!(asked(&all, &[0.0], |ui, top| rows(ui, top, 3, |i| &songs[i])).is_empty());
    }

    #[test]
    fn a_shelf_loads_the_way_it_scrolls_sideways() {
        let clip = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let at = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(100.0, 100.0));
        assert_eq!(away(clip, at(850.0, 0.0), NEAR, true, true), Some(50.0));
        assert_eq!(away(clip, at(850.0, 0.0), NEAR, true, false), None);
        assert_eq!(away(clip, at(-150.0, 0.0), NEAR, true, false), Some(50.0));
        assert_eq!(away(clip, at(400.0, 300.0), NEAR, true, true), None);
        // A shelf below the page is clipped to nothing: its clip ends above where it starts.
        let below = Rect::from_min_max(pos2(0.0, 700.0), pos2(800.0, 600.0));
        assert_eq!(away(below, at(0.0, 700.0), NEAR, true, true), Some(100.0));
    }

    /// Nothing is noted, or kept, for covers off screen outside the page.
    #[test]
    fn covers_outside_the_page_are_left_alone() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| column(ui, 0.0));
        out.textures_delta.clear();
        assert!(with(&ctx, |a| a.is_none()));
    }
}
