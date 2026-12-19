//! The Spotify transfer: its page (pick, running, review, done), the Settings section
//! that opens it, and the sidebar card that follows it while you browse.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;

use egui::{Align2, Color32, Rect, RichText, Sense, Ui, pos2, vec2};

use super::pages::{filter_show, page_title, setting_row, settings_card, settings_section as section};
use super::widgets::{self, icon_at, named, paint_cover, pill, text_at};
use super::{Action, App, LibTab, Page};
use crate::model::{Target, Thumb, Track as YtTrack};
use crate::theme::{self, icon};
use crate::transfer::spotify::{Entry, Source, Track};
use crate::transfer::sync::{Auto, Problem, Row};
use crate::transfer::{Account, Decision, Dest, Job, Phase, Search, Summary, Transfer, is_likes};

/// Spotify's green, for its badge.
const SPOTIFY: Color32 = Color32::from_rgb(30, 215, 96);

/// What's being set up on the start screen (kept while browsing elsewhere).
#[derive(Default)]
pub struct Setup {
    /// Library entries in the order they were selected.
    picked: Vec<Source>,
    pending: VecDeque<(Source, Dest)>,
    batch_epoch: u64,
    completed: Vec<CompletedTransfer>,
    link: String,
    /// Playlist name; follows the picked source until edited.
    name: String,
    name_for: Option<Source>,
    /// For Liked Songs (or a playlist called Likes): add to Liked Music instead of a playlist.
    to_liked: bool,
    /// Keep the playlists made in sync with Spotify afterwards.
    keep_synced: bool,
    /// Running list filter.
    tab: Tab,
    /// The candidate chosen for the doubt on screen: (doubt, candidate).
    pick: Option<(usize, usize)>,
    /// Phase changes already announced (toast, library refresh).
    seen: Option<Phase>,
    /// Dev hooks applied (YTM_TRANSFER_LINK / _START).
    dev: bool,
    /// When the transfer finished (app time); the sidebar card leaves a few seconds later.
    done_at: Option<f64>,
    /// The song shown in the review (its place in the review), when one was picked from the list.
    focus: Option<usize>,
    /// The review list shows the songs that matched instead of the ones to check.
    show_matched: bool,
    /// Height of the review card last frame, for the list beside it.
    card_h: f32,
    /// The song the review list last scrolled to.
    scrolled_to: Option<usize>,
    /// When the last review decision was made (app time), so a double click decides one song, not two.
    decided_at: f64,
    /// The song being matched (its place in the review). It follows onto every page
    /// until a song is picked or the review ends; the banner on the page says so.
    pub picking: Option<usize>,
    /// The query a Search button here opened, searched signed out: the account's search
    /// leaves some songs out entirely ("People-Vultures King Gizzard & The Lizard
    /// Wizard" lists only the band's other songs). It goes when the search is left,
    /// unless a match is being chosen for it: that follows onto every page.
    pub signed_out_query: Option<String>,
    /// The review is open; until then the song list stays up so the matches can be looked over.
    reviewing: bool,
    /// Expandable "Paste sp_dc cookie" input in the Spotify account section.
    cookie_import_open: bool,
    cookie_input: String,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    All,
    Matched,
    Look,
    Missing,
}

fn spotify_thumbs(art: &Option<String>) -> Vec<Thumb> {
    art.iter().map(|u| Thumb { url: u.clone(), width: 64, height: 64 }).collect()
}

/// The Spotify logo: a green rounded square with its three arcs.
fn badge(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, rect.width() * 0.27, SPOTIFY);
    let s = rect.width() / 24.0;
    let c = rect.center();
    let ink = Color32::from_rgb(11, 11, 11);
    for (i, (w, y, curve)) in [(14.0, -3.2, 2.0), (11.6, 0.6, 1.6), (9.0, 4.0, 1.2)].into_iter().enumerate() {
        let a = pos2(c.x - w / 2.0 * s, c.y + y * s);
        let b = pos2(c.x + w / 2.0 * s, c.y + (y + 1.2) * s);
        let mid = pos2(c.x, c.y + (y - curve) * s);
        let pts: Vec<egui::Pos2> = (0..=12)
            .map(|k| {
                let t = k as f32 / 12.0;
                let u = 1.0 - t;
                pos2(u * u * a.x + 2.0 * u * t * mid.x + t * t * b.x, u * u * a.y + 2.0 * u * t * mid.y + t * t * b.y)
            })
            .collect();
        ui.painter().add(egui::Shape::line(pts, egui::Stroke::new((2.3 - 0.25 * i as f32) * s, ink)));
    }
}

fn radio(ui: &Ui, center: egui::Pos2, on: f32, accent: Color32) {
    ui.painter().circle_stroke(center, 9.0, egui::Stroke::new(2.0, theme::lerp_color(theme::glass(0.35), accent, on)));
    if on > 0.0 {
        ui.painter().circle_filled(center, 5.0 * on, accent);
    }
}

/// A numbered step's heading, in capitals.
fn small_caps(ui: &mut Ui, step: u8, text: &str) {
    ui.label(RichText::new(format!("{step} · {}", text.to_uppercase())).font(theme::bold(11.5)).color(theme::text_faint()));
    ui.add_space(8.0);
}

fn dim(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::regular(13.0)).color(theme::text_dim()));
}

/// A tag like "VIDEO" or "LOCAL FILE".
fn tag(ui: &Ui, right: egui::Pos2, text: &str, fill: Color32) -> f32 {
    let g = widgets::galley(ui, text, theme::bold(10.5), theme::text(), 200.0);
    let rect = Rect::from_min_size(pos2(right.x - g.size().x - 14.0, right.y - 10.0), vec2(g.size().x + 14.0, 20.0));
    ui.painter().rect_filled(rect, theme::corner(5.0), fill);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, theme::text());
    rect.left()
}

fn big_button(ui: &mut Ui, label: &str, accent: Color32, enabled: bool, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 50.0), if enabled { Sense::click() } else { Sense::hover() });
    let resp = named(resp, label);
    let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.15);
    let fill = if enabled { theme::lerp_color(accent, Color32::WHITE, 0.12 * h) } else { theme::glass(0.10) };
    ui.painter().rect_filled(rect, 25.0, fill);
    let fg = if enabled { widgets::contrast(accent) } else { theme::text_faint() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, theme::bold(16.0), fg);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn breadcrumb(app: &mut App, ui: &mut Ui) {
    let g = widgets::galley(ui, &[crate::tr!("settings-title"), crate::tr!("settings-connections"), crate::tr!("transfer-title")].join(" › "), theme::regular(13.0), theme::text_dim(), 400.0);
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let resp = named(resp, crate::tr!("transfer-back-settings")).on_hover_cursor(egui::CursorIcon::PointingHand);
    let c = if resp.hovered() { theme::text() } else { theme::text_dim() };
    ui.painter().galley(rect.min, g, c);
    if resp.clicked() {
        app.settings_tab = super::pages::SettingsTab::Connections;
        app.settings_page = true;
        app.actions.push(Action::Go(Page::Settings));
    }
}

fn fmt_n(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn numbered(label: &str, count: usize) -> String {
    crate::tr!("transfer-numbered-label", label = label, count = fmt_n(count))
}

fn progress_of(count: usize, state: &str) -> String {
    crate::tr!("transfer-progress-of", count = fmt_n(count), state = state)
}

fn fmt_secs(s: u64) -> String {
    match s {
        0..60 => crate::tr!("transfer-seconds", count = s),
        _ if s.is_multiple_of(60) || s >= 600 => crate::tr!("transfer-minutes", count = (s + 30) / 60),
        _ => crate::tr!("transfer-minutes-seconds", minutes = s / 60, seconds = s % 60),
    }
}

// --------------------------------------------------------------------- the page

pub fn page(app: &mut App, ui: &mut Ui, now: f64) {
    let xfer = app.transfer.clone();
    xfer.ensure_account(&app.backend);
    let avail = ui.available_width();
    let w = avail.min(1080.0);
    ui.horizontal(|ui| {
        ui.add_space(((avail - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            let guard = xfer.job.lock().unwrap();
            let phase = guard.as_ref().map(|j| j.phase.clone());
            drop(guard);
            match phase {
                None => setup(app, ui),
                Some(Phase::Review) if app.xfer.reviewing => review(app, ui),
                Some(Phase::Done) => done(app, ui),
                Some(Phase::Failed(e)) => failed(app, ui, &e),
                Some(_) => running(app, ui, now),
            }
        });
    });
}

// ---------------------------------------------------------------- 1. pick what to copy

fn setup(app: &mut App, ui: &mut Ui) {
    let xfer = app.transfer.clone();
    let accent = app.accent_color();
    ui.add_space(6.0);
    breadcrumb(app, ui);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        badge(ui, r);
        ui.add_space(6.0);
        ui.label(RichText::new(crate::tr!("transfer-title")).font(theme::bold(30.0)).color(theme::text()));
    });
    ui.add_space(4.0);
    dim(ui, crate::tr!("transfer-intro"));
    ui.add_space(18.0);

    if !app.logged_in {
        settings_card(ui, |ui| {
            setting_row(ui, crate::tr!("transfer-youtube-sign-in"), Some(crate::tr!("transfer-youtube-account")), |ui| {
                if pill(ui, crate::tr!("transfer-go-settings"), None, true).clicked() {
                    app.settings_tab = super::pages::SettingsTab::Account;
                    app.settings_page = true;
                    app.actions.push(Action::Go(Page::Settings));
                }
            });
        });
        return;
    }

    // An earlier transfer that stopped part way.
    let resumable = xfer.resumable.lock().unwrap().clone();
    if let Some(r) = resumable {
        let mut go = None;
        settings_card(ui, |ui| {
            let desc = crate::tr!("transfer-resume-progress", done = fmt_n(r.searched), total = fmt_n(r.total));
            setting_row(ui, &crate::tr!("transfer-pick-up", name = r.name.as_str()), Some(&desc), |ui| {
                if pill(ui, crate::tr!("transfer-discard"), None, false).clicked() {
                    go = Some(false);
                }
                ui.add_space(8.0);
                if pill(ui, crate::tr!("transfer-resume"), None, true).clicked() {
                    go = Some(true);
                }
            });
        });
        if !app.xfer.dev && super::dev_var("YTM_TRANSFER_START") == Some("resume") {
            app.xfer.dev = true;
            go = Some(true);
        }
        match go {
            Some(true) => xfer.start(&app.backend, r.source, r.dest, true, false),
            Some(false) => xfer.discard_saved(&r.source),
            None => {}
        }
        ui.add_space(18.0);
    }

    synced(app, ui);

    let account = xfer.account.lock().unwrap().clone();
    let library: &[Entry] = match &account {
        Account::SignedIn { library, .. } => library,
        _ => &[],
    };
    // The pasted link, once looked up, is a choice like the library's.
    let link_entry = {
        if !app.xfer.link.trim().is_empty() {
            xfer.look_up(&app.backend, &app.xfer.link);
        }
        xfer.lookup.lock().unwrap().clone().filter(|(l, _)| *l == app.xfer.link.trim())
    };
    let pasted = link_entry.as_ref().and_then(|(_, r)| r.as_ref()?.as_ref().ok().cloned());
    let selected: Vec<&Entry> = app.xfer.picked.iter()
        .filter_map(|source| library.iter().find(|entry| &entry.source == source))
        .collect();
    let chosen = selected.first().copied().or(pasted.as_ref());
    let batch = selected.len() > 1;
    let selected_sources: Vec<_> = selected.iter().map(|entry| entry.source.clone()).collect();

    let wide = ui.available_width() > 820.0;
    let gap = 18.0;
    let left_w = if wide { (ui.available_width() - gap) * 0.58 } else { ui.available_width() };
    let mut start = false;
    let mut body = |ui: &mut Ui, col: usize| {
        if col == 0 {
            settings_card(ui, |ui| {
                ui.add_space(14.0);
                small_caps(ui, 1, crate::tr!("transfer-step-what"));
                match &account {
                    Account::SignedIn { .. } if library.is_empty() => dim(ui, crate::tr!("transfer-empty-library")),
                    Account::SignedIn { .. } => {
                        // Five rows show at a time; the rest scroll, so a big library doesn't
                        // stretch the page.
                        let row = 64.0 + ui.spacing().item_spacing.y;
                        let h = row * library.len().min(5) as f32 - ui.spacing().item_spacing.y;
                        // While they scroll, rows stop short of the scrollbar, which would
                        // otherwise lie over their checkboxes.
                        let scroll = ui.spacing().scroll;
                        let gutter = if library.len() > 5 { scroll.bar_width + scroll.bar_outer_margin + 4.0 } else { 0.0 };
                        egui::ScrollArea::vertical()
                            .id_salt("xfer-library")
                            .auto_shrink([false, true])
                            .min_scrolled_height(h)
                            .max_height(h)
                            .show_rows(ui, 64.0, library.len(), |ui, range| {
                                ui.set_max_width(ui.available_width() - gutter);
                                for e in &library[range] {
                                    if source_row(ui, e, selected_sources.contains(&e.source), true, accent) {
                                        toggle_source(&mut app.xfer.picked, &e.source);
                                    }
                                }
                            });
                    }
                    Account::Unknown | Account::Loading => {
                        ui.horizontal(|ui| {
                            widgets::loader(ui);
                            dim(ui, crate::tr!("transfer-loading-library"));
                        });
                    }
                    Account::SignedOut | Account::Failed(_) => {
                        dim(ui, crate::tr!("transfer-spotify-sign-in-desc"));
                    }
                }
                ui.add_space(14.0);
                dim(ui, crate::tr!("transfer-paste-link"));
                ui.add_space(6.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
                ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
                let inner = rect.shrink2(vec2(14.0, 4.0));
                let edit = ui.put(
                    inner,
                    egui::TextEdit::singleline(&mut app.xfer.link)
                        .hint_text(RichText::new("https://open.spotify.com/playlist/…").color(theme::text_faint()))
                        .font(theme::regular(14.0))
                        .frame(egui::Frame::NONE)
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(inner.width()),
                );
                if edit.changed() {
                    app.xfer.picked.clear();
                }
                match &link_entry {
                    Some((_, None)) => {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            widgets::loader(ui);
                            dim(ui, crate::tr!("transfer-looking-up"));
                        });
                    }
                    Some((_, Some(Err(e)))) => {
                        ui.add_space(8.0);
                        ui.label(RichText::new(e).font(theme::regular(13.0)).color(theme::RED));
                    }
                    Some((_, Some(Ok(e)))) => {
                        ui.add_space(8.0);
                        if source_row(ui, e, selected.is_empty(), false, accent) {
                            app.xfer.picked.clear();
                        }
                    }
                    None => {}
                }
                ui.add_space(14.0);
            });
        } else {
            settings_card(ui, |ui| {
                ui.add_space(14.0);
                small_caps(ui, 2, crate::tr!("transfer-spotify-account"));
                spotify_account_row(app, ui, &account, true);
                ui.add_space(10.0);
            });
            ui.add_space(gap);
            settings_card(ui, |ui| {
                ui.add_space(14.0);
                if batch {
                    small_caps(ui, 3, crate::tr!("transfer-step-where"));
                    dim(ui, crate::tr!("transfer-batch-destination"));
                } else {
                    destination(app, ui, chosen, accent);
                }
                keep_synced_row(app, ui);
                ui.add_space(14.0);
            });
            ui.add_space(gap);
            // Liked Songs are only readable signed in.
            let needs_sign_in = chosen.as_ref().is_some_and(|c| c.source == Source::Liked) && !matches!(account, Account::SignedIn { .. });
            let ready = chosen.is_some() && !needs_sign_in;
            let label = if batch {
                crate::tr!("transfer-start-batch", count = fmt_n(selected.len())).to_owned()
            } else {
                crate::tr!("transfer-start").to_owned()
            };
            if big_button(ui, &label, accent, ready, ui.available_width()) {
                start = true;
            }
            ui.add_space(8.0);
            let estimate = match chosen.and_then(|c| c.count) {
                _ if batch => crate::tr!("transfer-batch-sequence").to_owned(),
                _ if needs_sign_in => crate::tr!("transfer-sign-in-liked").to_owned(),
                Some(n) => {
                    let secs = (n as u64 / 20).max(5);
                    crate::tr!("transfer-estimate", time = fmt_secs(secs), count = fmt_n(n))
                }
                None if chosen.is_some() => crate::tr!("transfer-listen-while-running").to_owned(),
                None => crate::tr!("transfer-pick-playlist").to_owned(),
            };
            ui.vertical_centered(|ui| dim(ui, &estimate));
        }
    };
    if wide {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(left_w);
                body(ui, 0);
            });
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                body(ui, 1);
            });
        });
    } else {
        body(ui, 0);
        ui.add_space(gap);
        body(ui, 1);
    }
    // Dev hook: YTM_TRANSFER_START=liked|playlist starts as soon as something is chosen.
    if !app.xfer.dev
        && let Some(how) = super::dev_var("YTM_TRANSFER_START")
        && chosen.is_some()
    {
        app.xfer.dev = true;
        app.xfer.to_liked = how == "liked";
        start = true;
    }
    if start && batch {
        app.xfer.completed.clear();
        app.xfer.pending = selected.into_iter().map(batch_transfer).collect();
        app.xfer.batch_epoch = app.backend.api().epoch();
        start_next(app);
    } else if start && let Some(c) = chosen {
        app.xfer.completed.clear();
        // (YTM_TRANSFER_START=liked tests Liked Music with any playlist.)
        let liked = app.xfer.to_liked && (likes_like(c) || super::dev_var("YTM_TRANSFER_START") == Some("liked"));
        let dest = if liked { Dest::Liked } else { Dest::Playlist(app.xfer.name.trim().to_owned()) };
        start_transfer(app, c.source.clone(), dest);
    }
}

/// The switch under the destination: keep what's made in sync with Spotify.
fn keep_synced_row(app: &mut App, ui: &mut Ui) {
    ui.add_space(12.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, theme::glass(0.08));
    ui.add_space(10.0);
    let title = crate::tr!("sync-keep");
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    let text_w = rect.width() - 60.0;
    text_at(ui, pos2(rect.left(), rect.top() + 2.0), title, theme::semibold(14.5), theme::text(), text_w);
    let desc = crate::tr!("sync-keep-desc");
    let g = widgets::galley_wrapped(ui, desc, theme::regular(12.5), theme::text_dim(), text_w, 2);
    widgets::galley_tipped(ui, pos2(rect.left(), rect.top() + 22.0), g, theme::text_dim(), desc);
    let knob = Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(44.0, 26.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(knob), |ui| {
        super::pages::toggle(ui, &mut app.xfer.keep_synced, title);
    });
}

/// How long ago a check was, in words.
fn checked_ago(at: Option<u64>) -> String {
    let Some(at) = at else { return crate::tr!("sync-never-checked").to_owned() };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mins = now.saturating_sub(at) / 60;
    match mins {
        0..=1 => crate::tr!("sync-checked-now").to_owned(),
        2..=59 => crate::tr!("sync-checked-minutes", count = mins),
        60..=1439 => crate::tr!("sync-checked-hours", count = mins / 60),
        _ => crate::tr!("sync-checked-days", count = mins / 1440),
    }
}

/// The playlists kept in sync with Spotify: how each stands, and what can be done with it.
fn synced(app: &mut App, ui: &mut Ui) {
    let xfer = app.transfer.clone();
    let links = xfer.rows();
    if links.is_empty() {
        return;
    }
    let checking = xfer.checking();
    let api = app.backend.api();
    settings_card(ui, |ui| {
        ui.add_space(14.0);
        ui.label(RichText::new(crate::tr!("sync-title").to_uppercase()).font(theme::bold(11.5)).color(theme::text_faint()));
        ui.add_space(6.0);
        for link in &links {
            let own = Transfer::own(link, &api);
            let busy = checking.as_deref() == Some(link.key.as_str());
            let to_review = link.to_review;
            let gone = matches!(link.problem, Some(Problem::Unreadable | Problem::PlaylistGone));
            let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
            if row.hovered() {
                ui.painter().rect_filled(rect.expand2(vec2(6.0, 0.0)), theme::corner(12.0), theme::glass(0.035));
            }
            let img = Rect::from_min_size(pos2(rect.left() + 2.0, rect.center().y - 22.0), vec2(44.0, 44.0));
            if link.key == Source::Liked.key() {
                ui.painter().rect_filled(img, theme::corner(8.0), Color32::from_rgb(80, 56, 200));
                widgets::heart(ui, img.center(), 20.0, 1.0, Color32::WHITE, Color32::WHITE);
            } else {
                paint_cover(ui, img, &spotify_thumbs(&link.art), 8.0, 1.0);
            }

            // From the right: the menu, then the one thing this row needs done.
            let more_rect = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(30.0, 30.0));
            let more = widgets::more_button(ui, more_rect, row.id.with("more"), crate::tr!("ui-options"));
            let mut act = None;
            widgets::menu_popup(&more).show(|ui| act = link_menu(ui, link, own, false));
            let need = if busy {
                None
            } else if !own {
                Some((crate::tr!("sync-use-sign-in"), LinkAct::Adopt, false))
            } else if gone {
                Some((crate::tr!("sync-stop"), LinkAct::Stop, false))
            } else if link.problem == Some(Problem::SpotifySignIn) {
                Some((crate::tr!("transfer-sign-in-spotify"), LinkAct::SignIn, true))
            } else if to_review > 0 {
                Some((crate::tr!("sync-review"), LinkAct::Review, true))
            } else {
                None
            };
            let mut right = more_rect.left() - 8.0;
            if let Some((label, what, primary)) = need {
                let w = widgets::pill_width(ui, label, None);
                let at = Rect::from_min_size(pos2(right - w, rect.center().y - 17.0), vec2(w, 34.0));
                right = at.left() - 10.0;
                ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    if pill(ui, label, None, primary).clicked() {
                        act = Some(what);
                    }
                });
            } else if busy {
                let at = Rect::from_center_size(pos2(right - 12.0, rect.center().y), vec2(24.0, 24.0));
                right = at.left() - 10.0;
                ui.scope_builder(egui::UiBuilder::new().max_rect(at), widgets::loader);
            }

            let x = img.right() + 14.0;
            let tw = right - x;
            text_at(ui, pos2(x, rect.center().y - 19.0), &link.name, theme::title_font(theme::semibold(15.0)), theme::text(), tw);
            let (status, color) = if busy {
                (crate::tr!("sync-checking").to_owned(), theme::text_dim())
            } else if !own {
                (crate::tr!("sync-other-sign-in").to_owned(), WARN)
            } else if let Some(p) = link.problem {
                match p {
                    Problem::SpotifySignIn => (crate::tr!("sync-paused-sign-in").to_owned(), WARN),
                    Problem::Unreadable => (crate::tr!("sync-unreadable").to_owned(), theme::RED),
                    Problem::PlaylistGone => (crate::tr!("sync-playlist-gone").to_owned(), theme::RED),
                }
            } else if let Some(e) = &link.error {
                (e.clone(), theme::RED)
            } else if to_review > 0 {
                (crate::tr!("sync-to-review", count = to_review), WARN)
            } else {
                let state = match (link.last_added, link.last_removed) {
                    (0, 0) => crate::tr!("sync-up-to-date").to_owned(),
                    (added, 0) => crate::tr!("sync-added", count = added),
                    (0, removed) => crate::tr!("sync-removed", count = removed),
                    (added, removed) => format!("{} · {}", crate::tr!("sync-added", count = added), crate::tr!("sync-removed", count = removed)),
                };
                (format!("{state} · {} · {}", checked_ago(link.last_checked), numbered(crate::tr!("nav-songs"), link.songs)), theme::text_dim())
            };
            text_at(ui, pos2(x, rect.center().y + 2.0), &status, theme::regular(13.0), color, tw);

            match act {
                Some(LinkAct::Check) => xfer.check_link(&app.backend, &link.key),
                Some(LinkAct::Review) => {
                    app.xfer.completed.clear();
                    app.xfer.pending.clear();
                    xfer.review_link(&app.backend, &link.key);
                    reset_run(app);
                }
                Some(LinkAct::Adopt) => xfer.adopt_link(&link.key, &api),
                Some(LinkAct::Stop) => xfer.unlink(&link.key),
                Some(LinkAct::Remove(on)) => xfer.set_remove(&link.key, on),
                Some(LinkAct::SignIn) => app.start_spotify_sign_in(ui.ctx()),
                Some(LinkAct::Open) => match &link.playlist {
                    Some(id) => app.actions.push(Action::Open(Target::Playlist(id.clone()))),
                    None => app.actions.push(Action::Go(Page::Library(LibTab::Songs))),
                },
                None => {}
            }
        }
        ui.add_space(8.0);
    });
    ui.add_space(18.0);
}

/// "Needs you" in a synced playlist's row.
const WARN: Color32 = Color32::from_rgb(255, 207, 92);

#[derive(Clone, Copy)]
pub(super) enum LinkAct {
    Check,
    Review,
    Adopt,
    Stop,
    Open,
    SignIn,
    /// Whether songs removed on Spotify are removed here too.
    Remove(bool),
}

/// A synced playlist's menu. `here`: on its own page, where there's nothing to open.
fn link_menu(ui: &mut Ui, link: &Row, own: bool, here: bool) -> Option<LinkAct> {
    let mut act = None;
    widgets::menu_body(ui, 270.0);
    if own && widgets::menu_action(ui, Some(icon::REPEAT), crate::tr!("sync-check-now")) {
        act = Some(LinkAct::Check);
    }
    if here && link.to_review > 0 && widgets::menu_action(ui, Some(icon::LIST_MUSIC), &crate::tr!("sync-to-review", count = link.to_review)) {
        act = Some(LinkAct::Review);
    }
    if !here && link.playlist.is_some() && link.problem != Some(Problem::PlaylistGone) && widgets::menu_action(ui, Some(icon::LIST_MUSIC), crate::tr!("sync-open-playlist")) {
        act = Some(LinkAct::Open);
    }
    if link.liked && widgets::menu_action(ui, Some(icon::LIST_MUSIC), crate::tr!("transfer-open-liked")) {
        act = Some(LinkAct::Open);
    }
    // Liked Music only ever gains songs.
    if own && !link.liked {
        widgets::menu_divider(ui);
        if widgets::menu_choice(ui, crate::tr!("sync-remove"), link.remove) {
            act = Some(LinkAct::Remove(!link.remove));
        }
    }
    widgets::menu_divider(ui);
    if widgets::menu_action(ui, Some(icon::X), crate::tr!("sync-stop")) {
        act = Some(LinkAct::Stop);
    }
    act
}

/// "Synced from Spotify" on a synced playlist's own page, by its title; it opens the
/// playlist's sync menu. Review goes to the transfer page, where the review is.
pub(super) fn synced_tag(xfer: &std::sync::Arc<Transfer>, backend: &crate::backend::Backend, ui: &mut Ui, link: &Row, acts: &mut Vec<Action>) {
    let busy = xfer.checking().as_deref() == Some(link.key.as_str());
    let label = if busy { crate::tr!("sync-checking") } else { crate::tr!("sync-tag") };
    let g = ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(11.5), theme::text_dim());
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 22.0), Sense::click());
    let resp = named(resp, crate::tr!("sync-tag")).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(rect, 11.0, theme::glass(0.08 + 0.06 * h));
    badge(ui, Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(12.0, 12.0)));
    ui.painter().galley(pos2(rect.left() + 26.0, rect.center().y - g.size().y / 2.0), g, theme::text_dim());
    let mut act = None;
    widgets::menu_popup(&resp).show(|ui| act = link_menu(ui, link, true, true));
    match act {
        Some(LinkAct::Check) => xfer.check_link(backend, &link.key),
        Some(LinkAct::Remove(on)) => xfer.set_remove(&link.key, on),
        Some(LinkAct::Stop) => xfer.unlink(&link.key),
        Some(LinkAct::Review) => acts.push(Action::Go(Page::Transfer)),
        _ => {}
    }
}

fn toggle_source(selection: &mut Vec<Source>, source: &Source) {
    if let Some(index) = selection.iter().position(|entry| entry == source) {
        selection.remove(index);
    } else {
        selection.push(source.clone());
    }
}

fn batch_transfer(entry: &Entry) -> (Source, Dest) {
    let dest = if entry.source == Source::Liked {
        Dest::Liked
    } else {
        Dest::Playlist(crate::tr!("transfer-from-spotify", name = entry.name.as_str()))
    };
    (entry.source.clone(), dest)
}

fn start_transfer(app: &mut App, source: Source, dest: Dest) {
    app.transfer.start(&app.backend, source, dest, false, app.xfer.keep_synced);
    reset_run(app);
}

/// A new run starts with the running screen as it first shows.
fn reset_run(app: &mut App) {
    app.xfer.tab = Tab::All;
    app.xfer.pick = None;
    app.xfer.focus = None;
    app.xfer.scrolled_to = None;
    app.xfer.show_matched = false;
    app.xfer.seen = None;
}

fn start_next(app: &mut App) {
    if let Some((source, dest)) = app.xfer.pending.pop_front() {
        start_transfer(app, source, dest);
    }
}

/// Liked Songs, or a playlist called that: offered as Liked Music.
fn likes_like(e: &Entry) -> bool {
    e.source == Source::Liked || is_likes(&e.name)
}

fn source_row(ui: &mut Ui, e: &Entry, selected: bool, multiple: bool, accent: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let resp = if multiple {
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), selected, &e.name));
        resp
    } else {
        named(resp, &e.name)
    }.on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.15);
    ui.painter().rect_filled(rect, theme::corner(12.0), theme::glass(0.04 * h + 0.06 * s));
    if s > 0.0 {
        ui.painter().rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(1.5, theme::with_alpha(accent, s)), egui::StrokeKind::Inside);
    }
    let img = Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 24.0), vec2(48.0, 48.0));
    if e.source == Source::Liked {
        ui.painter().rect_filled(img, theme::corner(8.0), Color32::from_rgb(80, 56, 200));
        widgets::heart(ui, img.center(), 22.0, 1.0, Color32::WHITE, Color32::WHITE);
    } else {
        paint_cover(ui, img, &spotify_thumbs(&e.art), 8.0, 1.0);
    }
    let x = img.right() + 14.0;
    let tw = rect.right() - x - 44.0;
    text_at(ui, pos2(x, rect.center().y - 19.0), &e.name, theme::title_font(theme::semibold(15.0)), theme::text(), tw);
    let meta = match (&e.source, e.count) {
        (Source::Liked, Some(n)) => numbered(crate::tr!("nav-songs"), n),
        (Source::Liked, None) => crate::tr!("nav-liked-songs").to_owned(),
        (_, Some(n)) if !e.owner.is_empty() => format!("{} · {} · {}", crate::tr!("transfer-playlist"), e.owner, numbered(crate::tr!("nav-songs"), n)),
        (_, Some(n)) => format!("{} · {}", crate::tr!("transfer-playlist"), numbered(crate::tr!("nav-songs"), n)),
        _ if !e.owner.is_empty() => format!("{} · {}", crate::tr!("transfer-playlist"), e.owner),
        _ => crate::tr!("transfer-playlist").to_owned(),
    };
    text_at(ui, pos2(x, rect.center().y + 2.0), &meta, theme::regular(13.0), theme::text_dim(), tw);
    let center = pos2(rect.right() - 22.0, rect.center().y);
    if multiple {
        let check = Rect::from_center_size(center, vec2(17.0, 17.0));
        let stroke = egui::Stroke::new(1.0, if selected { accent } else { theme::text_faint() });
        ui.painter().rect_stroke(check, theme::corner(4.0), stroke, egui::StrokeKind::Inside);
        if selected {
            icon_at(ui, center, icon::CHECK, 13.0, accent);
        }
    } else {
        radio(ui, center, s, accent);
    }
    resp.clicked()
}

fn spotify_account_row(app: &mut App, ui: &mut Ui, account: &Account, compact: bool) {
    let xfer = app.transfer.clone();
    let busy = xfer.signing_in.load(Ordering::Relaxed);
    let (mut sign_in, mut sign_out) = (false, false);
    let (title, desc) = match account {
        Account::SignedIn { name, .. } if compact => (
            if name.is_empty() { crate::tr!("status-signed-in").to_owned() } else { name.clone() },
            crate::tr!("transfer-signed-in-plan").to_owned(),
        ),
        Account::SignedIn { name, .. } => {
            let who = if name.is_empty() { crate::tr!("status-signed-in").to_owned() } else { crate::tr!("transfer-signed-in-as", name = name.as_str()) };
            (crate::tr!("transfer-spotify-account").to_owned(), format!("{who}. {}", if cfg!(windows) { crate::tr!("transfer-credential-storage") } else { crate::tr!("transfer-credential-storage-system") }))
        }
        Account::Unknown | Account::Loading => (crate::tr!("transfer-spotify-account").to_owned(), crate::tr!("transfer-checking-sign-in").to_owned()),
        Account::SignedOut if compact => (crate::tr!("settings-not-signed-in").to_owned(), crate::tr!("transfer-private-sign-in").to_owned()),
        Account::SignedOut => (crate::tr!("transfer-spotify-account").to_owned(), format!("{}. {}", crate::tr!("settings-not-signed-in"), crate::tr!("transfer-private-sign-in"))),
        Account::Failed(e) => (crate::tr!("transfer-spotify-account").to_owned(), e.clone()),
    };
    let signed_in = matches!(account, Account::SignedIn { .. } | Account::Unknown | Account::Loading);
    setting_row(ui, &title, Some(&desc), |ui| {
        if busy {
            widgets::loader(ui);
        } else if signed_in {
            sign_out = pill(ui, if compact { crate::tr!("settings-change") } else { crate::tr!("settings-sign-out") }, None, false).clicked();
        } else {
            sign_in = pill(ui, crate::tr!("transfer-sign-in-spotify"), None, true).clicked();
        }
    });
    if busy {
        dim(ui, crate::tr!("settings-sign-in-finish"));
    }
    if !signed_in && !busy {
        super::pages::divider(ui);
        setting_row(ui, crate::tr!("settings-sign-in-with-cookies"), Some(crate::tr!("transfer-sp-dc-desc")), |ui| {
            if pill(ui, crate::tr!("transfer-paste-sp-dc"), None, false).clicked() {
                app.xfer.cookie_import_open = !app.xfer.cookie_import_open;
            }
        });
        if app.xfer.cookie_import_open {
            ui.add_space(4.0);
            if super::account::cookie_paste_box(
                ui,
                &mut app.xfer.cookie_input,
                crate::tr!("transfer-sp-dc-instructions"),
                crate::tr!("transfer-sp-dc-hint"),
                "https://open.spotify.com/",
                busy,
            ) {
                let sp_dc = super::account::normalize_spotify_sp_dc(&app.xfer.cookie_input);
                if !sp_dc.is_empty() {
                    xfer.set_cookie(Some(sp_dc), &app.backend);
                    app.xfer.cookie_input.clear();
                    app.xfer.cookie_import_open = false;
                }
            }
        }
    }
    if sign_out {
        app.xfer.pending.clear();
        xfer.set_cookie(None, &app.backend);
        app.xfer.picked.clear();
        // "Change" signs straight in again.
        if compact {
            sign_in = true;
        }
    }
    if sign_in {
        app.start_spotify_sign_in(ui.ctx());
    }
}

fn destination(app: &mut App, ui: &mut Ui, chosen: Option<&Entry>, accent: Color32) {
    // The name follows the picked playlist until it's typed over.
    let src = chosen.map(|c| c.source.clone());
    if app.xfer.name_for != src {
        if let Some(c) = chosen {
            app.xfer.name = crate::tr!("transfer-from-spotify", name = c.name.as_str());
            app.xfer.to_liked = likes_like(c);
        }
        app.xfer.name_for = src;
    }
    let liked_offer = chosen.is_some_and(likes_like);
    if liked_offer {
        small_caps(ui, 3, crate::tr!("transfer-step-where"));
        for (to_liked, title, desc) in [
            (true, crate::tr!("transfer-dest-liked"), crate::tr!("transfer-dest-liked-desc")),
            (false, crate::tr!("transfer-dest-new"), crate::tr!("transfer-private-playlist")),
        ] {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
            let resp = named(resp, title).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = theme::anim_bool(ui.ctx(), resp.id.with("on"), app.xfer.to_liked == to_liked, 0.15);
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
            ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.03 * h + 0.05 * on));
            radio(ui, pos2(rect.left() + 18.0, rect.center().y), on, accent);
            let x = rect.left() + 38.0;
            text_at(ui, pos2(x, rect.top() + 11.0), title, theme::semibold(14.5), theme::text(), rect.width() - 46.0);
            let g = widgets::galley_wrapped(ui, desc, theme::regular(12.5), theme::text_dim(), rect.width() - 46.0, 2);
            let pos = pos2(x, rect.top() + 31.0);
            widgets::galley_tipped(ui, pos, g, theme::text_dim(), desc);
            if resp.clicked() {
                app.xfer.to_liked = to_liked;
            }
        }
        if app.xfer.to_liked {
            return;
        }
        ui.add_space(10.0);
    } else {
        small_caps(ui, 3, crate::tr!("transfer-step-new-playlist"));
    }
    dim(ui, crate::tr!("dialog-name"));
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
    let inner = rect.shrink2(vec2(14.0, 4.0));
    ui.put(
        inner,
        egui::TextEdit::singleline(&mut app.xfer.name)
            .hint_text(RichText::new(crate::tr!("transfer-name-hint")).color(theme::text_faint()))
            .font(theme::regular(14.0))
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    ui.add_space(10.0);
    dim(ui, crate::tr!("dialog-private-desc"));
}

// ------------------------------------------------------------------- 2. running

fn running(app: &mut App, ui: &mut Ui, _now: f64) {
    let xfer = app.transfer.clone();
    let accent = app.accent_color();
    let guard = xfer.job.lock().unwrap();
    let Some(job) = guard.as_ref() else { return };

    ui.add_space(6.0);
    breadcrumb(app, ui);
    let title = match job.phase {
        Phase::Reading if job.name.is_empty() => crate::tr!("transfer-reading-spotify").to_owned(),
        Phase::Reading => crate::tr!("transfer-reading-name", name = job.name.as_str()),
        Phase::Saving => match &job.dest {
            Dest::Liked => crate::tr!("transfer-adding-liked").to_owned(),
            Dest::Playlist(_) => crate::tr!("transfer-creating-playlist").to_owned(),
        },
        _ => crate::tr!("transfer-copying-name", name = job.name.as_str()),
    };
    let (mut pause, mut cancel, mut check) = (false, false, false);
    let paused = job.paused;
    // Searching is done and some songs need a look: they wait until the user starts on them.
    let to_check = (job.phase == Phase::Review).then(|| job.doubts.iter().filter(|d| d.decision.is_none()).count());
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - if to_check.is_some() { 400.0 } else { 230.0 }).max(200.0));
            ui.add_space(4.0);
            ui.label(RichText::new(&title).font(theme::bold(28.0)).color(theme::text()));
            ui.add_space(2.0);
            dim(
                ui,
                if to_check.is_some() {
                    crate::tr!("transfer-review-ready")
                } else {
                    crate::tr!("transfer-progress-background")
                },
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            cancel = pill(ui, crate::tr!("ui-cancel"), None, false).clicked();
            ui.add_space(8.0);
            match to_check {
                Some(n) => {
                    let label = crate::tr!("transfer-check-count", count = fmt_n(n));
                    check = big_button(ui, &label, accent, true, 220.0);
                }
                None => pause = pill(ui, if paused { crate::tr!("transfer-resume") } else { crate::tr!("ui-pause") }, None, false).clicked(),
            }
        });
    });
    ui.add_space(16.0);
    if !app.xfer.pending.is_empty() {
        dim(ui, &crate::tr!("transfer-batch-pending", count = app.xfer.pending.len()));
        ui.add_space(8.0);
    }

    // ---- progress card
    let total = job.tracks.len();
    let searched = job.searched();
    let (big, of, frac, eta) = match job.phase {
        Phase::Reading => (fmt_n(job.read.0), progress_of(job.read.1, crate::tr!("transfer-read-from-spotify")), job.read.0 as f32 / job.read.1.max(1) as f32, None),
        Phase::Saving if job.waiting => ("…".to_owned(), crate::tr!("transfer-waiting-for-likes").to_owned(), 0.0, None),
        Phase::Saving if let Some((done, of)) = job.redo => (
            fmt_n(done),
            progress_of(of, crate::tr!("transfer-readding-reason")),
            done as f32 / of.max(1) as f32,
            Some(crate::tr!("transfer-checking-liked").to_owned()),
        ),
        Phase::Saving => (
            fmt_n(job.saving.0),
            match job.dest {
                Dest::Liked => progress_of(job.saving.1, crate::tr!("transfer-liked")),
                Dest::Playlist(_) => progress_of(job.saving.1, crate::tr!("transfer-added")),
            },
            job.saving.0 as f32 / job.saving.1.max(1) as f32,
            None,
        ),
        Phase::Checking => (fmt_n(searched), progress_of(total, crate::tr!("transfer-progress-searching")), 1.0, Some(crate::tr!("transfer-reviewing-doubtful").to_owned())),
        Phase::Review => (fmt_n(searched), progress_of(total, crate::tr!("transfer-progress-searching")), 1.0, None),
        _ => (fmt_n(searched), progress_of(total, crate::tr!("transfer-progress-searching")), searched as f32 / total.max(1) as f32, job.eta().map(|s| crate::tr!("transfer-remaining", time = fmt_secs(s)))),
    };
    let limited = app.backend.api().limited();
    let eta = if paused {
        Some(crate::tr!("transfer-paused").to_owned())
    } else if limited && job.phase.running() {
        // YouTube Music refused requests: everything waits a little, then carries on.
        Some(crate::tr!("transfer-rate-limited").to_owned())
    } else {
        eta
    };
    if limited {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
    settings_card(ui, |ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&big).font(theme::bold(34.0)).color(theme::text()));
            ui.add_space(4.0);
            ui.label(RichText::new(&of).font(theme::regular(15.0)).color(theme::text_dim()));
            if let Some(e) = &eta {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| dim(ui, e));
            }
        });
        ui.add_space(10.0);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
        ui.painter().rect_filled(bar, 4.0, theme::glass(0.12));
        let shown = theme::anim(ui.ctx(), "xfer-bar", frac.clamp(0.0, 1.0), 0.3);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * shown, bar.height())), 4.0, accent);
        ui.add_space(12.0);
        // Steps
        let steps = [
            (Phase::Reading, match job.read_secs {
                Some(s) => format!("{} · {}", crate::tr!("transfer-read-from-spotify"), crate::tr!("transfer-seconds", count = format!("{s:.1}"))),
                None => crate::tr!("transfer-read-from-spotify").to_owned(),
            }),
            (Phase::Searching, crate::tr!("transfer-search-youtube").to_owned()),
            (Phase::Checking, crate::tr!("transfer-check-doubtful").to_owned()),
            (Phase::Saving, match &job.dest {
                Dest::Liked => crate::tr!("transfer-dest-liked").to_owned(),
                Dest::Playlist(_) => crate::tr!("transfer-create-playlist").to_owned(),
            }),
        ];
        let order = |p: &Phase| match p {
            Phase::Reading => 0,
            Phase::Searching => 1,
            Phase::Checking | Phase::Review => 2,
            _ => 3,
        };
        let at = order(&job.phase);
        ui.horizontal_wrapped(|ui| {
            for (i, (p, label)) in steps.iter().enumerate() {
                let k = order(p);
                if i > 0 {
                    ui.label(RichText::new("—").font(theme::regular(13.0)).color(theme::text_faint()));
                }
                let (text, font, color) = if k < at {
                    (format!("✓ {label}"), theme::regular(13.0), theme::text())
                } else if k == at {
                    (label.clone(), theme::semibold(13.0), theme::text())
                } else {
                    (label.clone(), theme::regular(13.0), theme::text_dim())
                };
                ui.label(RichText::new(text).font(font).color(color));
            }
        });
        ui.add_space(14.0);
    });
    ui.add_space(14.0);

    // ---- counts
    let found = job.count(|r| matches!(r, Search::Found(_)));
    let unsure = job.count(|r| matches!(r, Search::Unsure(_)));
    let missing = job.count(|r| *r == Search::Missing);
    let dups = duplicates(job);
    let stats = [
        (fmt_n(found), crate::tr!("transfer-matched"), false),
        (fmt_n(unsure), crate::tr!("transfer-needs-review"), unsure > 0),
        (fmt_n(missing), crate::tr!("transfer-not-found-yet"), false),
        (fmt_n(dups), crate::tr!("transfer-duplicates"), false),
    ];
    stat_row(ui, &stats, accent);
    ui.add_space(16.0);
    if check {
        app.xfer.reviewing = true;
    }
    if total == 0 {
        drop(guard);
        apply_controls(app, pause, cancel, paused);
        return;
    }

    // ---- filter tabs and the song list
    let mut tab = app.xfer.tab;
    ui.horizontal(|ui| {
        for (t, label) in [
            (Tab::All, crate::tr!("transfer-all").to_owned()),
            (Tab::Matched, numbered(crate::tr!("transfer-matched"), found)),
            (Tab::Look, numbered(crate::tr!("transfer-needs-review"), unsure)),
            (Tab::Missing, numbered(crate::tr!("transfer-not-found"), missing)),
        ] {
            if widgets::chip(ui, &label, tab == t).clicked() {
                tab = t;
            }
        }
    });
    app.xfer.tab = tab;
    ui.add_space(10.0);
    let rows: Vec<usize> = (0..total)
        .filter(|&i| match tab {
            Tab::All => true,
            Tab::Matched => matches!(job.results[i], Search::Found(_)),
            Tab::Look => matches!(job.results[i], Search::Unsure(_)),
            Tab::Missing => job.results[i] == Search::Missing,
        })
        .collect();
    let mut acts = Vec::new();
    egui::Frame::new().fill(theme::glass_panel(0.04)).corner_radius(theme::panel_radius()).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        list_header(ui);
        if rows.is_empty() {
            ui.add_space(10.0);
            dim(ui, crate::tr!("nav-empty"));
            ui.add_space(10.0);
        }
        widgets::visible_rows(ui, rows.len(), |ui, k| {
            let i = rows[k];
            song_row(ui, i, &job.tracks[i], &job.results[i], accent, &mut acts);
        });
    });
    drop(guard);
    app.actions.extend(acts);
    apply_controls(app, pause, cancel, paused);
}

fn apply_controls(app: &mut App, pause: bool, cancel: bool, paused: bool) {
    if pause {
        app.transfer.set_paused(!paused);
    }
    if cancel {
        app.xfer.pending.clear();
        app.transfer.cancel();
        app.toast(crate::tr!("transfer-cancelled"));
    }
}

fn duplicates(job: &Job) -> usize {
    let mut seen = std::collections::HashSet::new();
    job.results.iter().filter_map(Search::track).filter(|t| !seen.insert(t.id.as_str())).count()
}

fn stat_row(ui: &mut Ui, stats: &[(String, &str, bool)], accent: Color32) {
    let n = stats.len() as f32;
    let gap = 12.0;
    let w = (ui.available_width() - gap * (n - 1.0)) / n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (value, label, ring) in stats {
            let (rect, _) = ui.allocate_exact_size(vec2(w, 66.0), Sense::hover());
            ui.painter().rect_filled(rect, theme::corner(12.0), theme::glass_panel(0.06));
            if *ring {
                ui.painter().rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(1.5, accent), egui::StrokeKind::Inside);
            }
            ui.painter().text(pos2(rect.left() + 16.0, rect.top() + 12.0), Align2::LEFT_TOP, value, theme::bold(22.0), theme::text());
            text_at(ui, pos2(rect.left() + 16.0, rect.top() + 41.0), label, theme::regular(12.5), theme::text_dim(), w - 24.0);
        }
    });
}

/// Column positions of the song list: number, Spotify, arrow, YouTube Music, status.
fn columns(rect: Rect) -> (f32, f32, f32, f32, f32) {
    let status_w = 140.0;
    let num = rect.left() + 8.0;
    let sp = rect.left() + 52.0;
    let half = (rect.width() - 52.0 - 28.0 - status_w - 24.0) / 2.0;
    let arrow = sp + half + 12.0;
    let yt = arrow + 28.0;
    let status = rect.right() - status_w;
    (num, sp, arrow, yt, status.max(yt + 40.0))
}

fn list_header(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let (num, sp, _, yt, status) = columns(rect);
    let c = theme::text_faint();
    let f = theme::bold(11.0);
    for (x, t) in [(num, "#"), (sp, "SPOTIFY"), (yt, "YOUTUBE MUSIC"), (status, &crate::tr!("settings-status").to_uppercase())] {
        ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, t, f.clone(), c);
    }
}

fn song_row(ui: &mut Ui, i: usize, sp: &Track, result: &Search, accent: Color32, acts: &mut Vec<super::Action>) {
    // Same height as the rows `visible_rows` expects.
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    let (num, spx, arrow, ytx, status) = columns(rect);
    let half = arrow - spx - 12.0;
    if resp.hovered() {
        ui.painter().rect_filled(rect, theme::corner(8.0), theme::glass(0.04));
    }
    ui.painter().text(pos2(num, rect.center().y), Align2::LEFT_CENTER, fmt_n(i + 1), theme::regular(12.5), theme::text_faint());
    let img = Rect::from_min_size(pos2(spx, rect.center().y - 19.0), vec2(38.0, 38.0));
    paint_cover(ui, img, &spotify_thumbs(&sp.art), theme::thumb_radius(), 1.0);
    let tw = half - 50.0;
    text_at(ui, pos2(img.right() + 10.0, rect.top() + 9.0), &sp.name, theme::title_font(theme::semibold(13.5)), theme::text(), tw);
    let artist = if sp.local { format!("{} · {}", sp.artist_line(), crate::tr!("transfer-local-file")) } else { sp.artist_line() };
    text_at(ui, pos2(img.right() + 10.0, rect.top() + 29.0), &artist, theme::regular(12.0), theme::text_dim(), tw);
    icon_at(ui, pos2(arrow + 10.0, rect.center().y), icon::CHEVRON_RIGHT, 16.0, theme::text_faint());
    let yw = status - ytx - 16.0;
    let (label, dot, fg) = match result {
        Search::Pending => (crate::tr!("transfer-searching"), theme::glass(0.2), theme::text_dim()),
        Search::Found(_) => (crate::tr!("transfer-matched"), theme::text(), theme::text()),
        Search::Unsure(_) => (crate::tr!("transfer-needs-review"), accent, accent),
        Search::Missing => (crate::tr!("transfer-not-found"), theme::text_faint(), theme::text_dim()),
        Search::Skipped => (crate::tr!("transfer-skipped"), theme::text_faint(), theme::text_dim()),
    };
    match result.track() {
        Some(t) => {
            let img = Rect::from_min_size(pos2(ytx, rect.center().y - 19.0), vec2(38.0, 38.0));
            paint_cover(ui, img, &t.thumbs, theme::thumb_radius(), 1.0);
            let r = ui.interact(img, ui.scope_id().with(("prev", i)), Sense::click());
            if named(r.clone(), crate::tr!("transfer-play-match")).on_hover_text(crate::tr!("ui-play")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(Action::Play(vec![t.clone()], 0));
            }
            if r.hovered() {
                ui.painter().rect_filled(img, theme::thumb_radius(), theme::shade(0.45));
                widgets::play_triangle(ui, img.center(), 7.0, Color32::WHITE);
            }
            text_at(ui, pos2(img.right() + 10.0, rect.top() + 9.0), &t.title, theme::title_font(theme::semibold(13.5)), theme::text(), yw - 48.0);
            let meta = match &t.album {
                Some(a) => format!("{} • {}", t.artist_line(), a.name),
                None => t.artist_line(),
            };
            text_at(ui, pos2(img.right() + 10.0, rect.top() + 29.0), &meta, theme::regular(12.0), theme::text_dim(), yw - 48.0);
        }
        None => {
            let t = if *result == Search::Pending { "" } else { crate::tr!("transfer-no-result") };
            ui.painter().text(pos2(ytx, rect.center().y), Align2::LEFT_CENTER, t, theme::regular(13.0), theme::text_faint());
        }
    }
    ui.painter().circle_filled(pos2(status + 4.0, rect.center().y), 4.0, dot);
    ui.painter().text(pos2(status + 16.0, rect.center().y), Align2::LEFT_CENTER, label, theme::semibold(13.0), fg);
}

// -------------------------------------------------------------------- 3. review

fn review(app: &mut App, ui: &mut Ui) {
    let xfer = app.transfer.clone();
    let accent = app.accent_color();
    let guard = xfer.job.lock().unwrap();
    let Some(job) = guard.as_ref() else { return };
    let total = job.doubts.len();
    let left = job.doubts.iter().filter(|d| d.decision.is_none()).count();
    // The song on screen: one picked from the list, else the first not decided yet.
    let Some(at) = app.xfer.focus.filter(|&k| k < total).or_else(|| job.current_doubt()) else { return };
    let d = &job.doubts[at];
    let sp = &job.tracks[d.index];
    // The current pick: what the search chose (if anything), among the candidates.
    let current = job.results[d.index].track().and_then(|t| d.candidates.iter().position(|c| c.id == t.id));
    let current_label = job.results[d.index].track().filter(|_| current.is_none()).cloned();
    let decided_pick = match d.decision {
        Some(Decision::Pick(k)) => Some(k),
        _ => None,
    };
    let picked = app.xfer.pick.filter(|(k, _)| *k == at).map(|(_, c)| c).or(decided_pick).or(current);
    let query = match sp.artists.first() {
        Some(a) if !a.is_empty() => format!("{} {a}", sp.name),
        _ => sp.name.clone(),
    };
    let mut search = false;

    ui.add_space(6.0);
    breadcrumb(app, ui);
    let mut finish = false;
    let mut list = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 300.0).max(200.0));
            ui.add_space(4.0);
            let title = match left {
                0 => crate::tr!("transfer-reviewed").to_owned(),
                n => crate::tr!("transfer-check-count", count = fmt_n(n)),
            };
            ui.label(RichText::new(title).font(theme::bold(28.0)).color(theme::text()));
            ui.add_space(2.0);
            dim(ui, crate::tr!("transfer-review-intro"));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            finish = pill(ui, crate::tr!("transfer-keep-rest"), None, false).clicked();
            ui.add_space(8.0);
            if pill(ui, crate::tr!("transfer-all-songs"), Some(icon::CHEVRON_LEFT), false).on_hover_text(crate::tr!("transfer-back-matches")).clicked() {
                list = true;
            }
        });
    });
    ui.add_space(12.0);
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(bar, 3.0, theme::glass(0.12));
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * (total - left) as f32 / total.max(1) as f32, 6.0)), 3.0, accent);
    ui.add_space(14.0);

    let mut decision = None;
    let mut back = false;
    let mut focus_to: Option<usize> = None;
    let mut edit: Option<usize> = None;
    let mut acts = Vec::new();
    let wide = ui.available_width() > 820.0;
    let queue_w = if wide { 260.0 } else { 0.0 };
    ui.horizontal_top(|ui| {
        if wide {
            ui.vertical(|ui| {
                ui.set_width(queue_w);
                let card_h = if app.xfer.card_h > 0.0 { app.xfer.card_h } else { 560.0 };
                egui::Frame::new().fill(theme::glass_panel(0.04)).corner_radius(theme::panel_radius()).inner_margin(10).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // The same height as the card beside it, whatever's in the list.
                    ui.set_height(card_h - 20.0);
                    let matched: Vec<usize> = (0..job.results.len()).filter(|&i| matches!(job.results[i], Search::Found(_))).collect();
                    ui.horizontal(|ui| {
                        if widgets::chip(ui, &numbered(crate::tr!("transfer-needs-review"), total), !app.xfer.show_matched).clicked() {
                            app.xfer.show_matched = false;
                        }
                        if widgets::chip(ui, &numbered(crate::tr!("transfer-matched"), matched.len()), app.xfer.show_matched).clicked() {
                            app.xfer.show_matched = true;
                        }
                    });
                    ui.add_space(8.0);
                    const ROW: f32 = 46.0;
                    let list_h = ui.available_height();
                    let n = if app.xfer.show_matched { matched.len() } else { total };
                    let mut area = egui::ScrollArea::vertical().id_salt(("xfer-queue", app.xfer.show_matched)).auto_shrink([false, false]).max_height(list_h);
                    // Keep the song on screen in view when it changes.
                    if !app.xfer.show_matched && app.xfer.scrolled_to != Some(at) {
                        app.xfer.scrolled_to = Some(at);
                        let spacing = ui.spacing().item_spacing.y;
                        area = area.vertical_scroll_offset((at as f32 * (ROW + spacing) - list_h / 2.0 + ROW / 2.0).max(0.0));
                    }
                    area.show_rows(ui, ROW, n, |ui, range| {
                        for r in range {
                            let (i, mark, on) = if app.xfer.show_matched {
                                let i = matched[r];
                                (i, "", job.doubts.get(at).is_some_and(|d| d.index == i))
                            } else {
                                let mark = match job.doubts[r].decision {
                                    Some(Decision::Skip) => crate::tr!("transfer-skipped"),
                                    Some(_) => "✓",
                                    None => "",
                                };
                                (job.doubts[r].index, mark, r == at)
                            };
                            let t = &job.tracks[i];
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                            let resp = named(resp, &t.name).on_hover_cursor(egui::CursorIcon::PointingHand);
                            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                            ui.painter().rect_filled(rect, theme::corner(8.0), theme::glass(if on { 0.08 } else { 0.04 * h }));
                            let img = Rect::from_min_size(pos2(rect.left() + 6.0, rect.center().y - 17.0), vec2(34.0, 34.0));
                            paint_cover(ui, img, &spotify_thumbs(&t.art), 4.0, 1.0);
                            let mw = if mark.is_empty() { 0.0 } else { 54.0 };
                            let tw = rect.right() - img.right() - 16.0 - mw;
                            text_at(ui, pos2(img.right() + 10.0, rect.top() + 6.0), &t.name, theme::title_font(theme::semibold(13.0)), theme::text(), tw);
                            text_at(ui, pos2(img.right() + 10.0, rect.top() + 25.0), &t.artist_line(), theme::regular(12.0), theme::text_dim(), tw);
                            if !mark.is_empty() {
                                ui.painter().text(pos2(rect.right() - 6.0, rect.center().y), Align2::RIGHT_CENTER, mark, theme::regular(12.0), theme::text_dim());
                            }
                            if resp.clicked() {
                                if app.xfer.show_matched {
                                    edit = Some(i);
                                } else {
                                    focus_to = Some(r);
                                }
                            }
                        }
                    });
                });
            });
            ui.add_space(18.0);
        }
        let card = ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            settings_card(ui, |ui| {
                ui.add_space(18.0);
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
                let img = Rect::from_min_size(head.min, vec2(64.0, 64.0));
                paint_cover(ui, img, &spotify_thumbs(&sp.art), 8.0, 1.0);
                let x = img.right() + 16.0;
                let tw = head.right() - x;
                let state = d.decision.map(|decision| match decision {
                    Decision::Skip => crate::tr!("transfer-skipped"),
                    Decision::Keep => crate::tr!("transfer-review-kept"),
                    Decision::Pick(_) => crate::tr!("transfer-review-picked"),
                }).map_or_else(String::new, |label| format!(" · {label}"));
                ui.painter().text(pos2(x, head.top() + 1.0), Align2::LEFT_TOP, format!("{}{state}", crate::tr!("transfer-on-spotify-index", current = fmt_n(at + 1), total = fmt_n(total))).to_uppercase(), theme::bold(11.5), theme::text_faint());
                text_at(ui, pos2(x, head.top() + 17.0), &sp.name, theme::title_font(theme::bold(21.0)), theme::text(), tw);
                let r = text_at(ui, pos2(x, head.top() + 45.0), &sp.artist_line(), theme::regular(14.0), theme::text_dim(), tw - 100.0);
                if sp.local {
                    let gx = if sp.artists.is_empty() { x } else { r.right() + 10.0 };
                    let label = crate::tr!("transfer-local-file").to_uppercase();
                    let g = widgets::galley(ui, &label, theme::bold(10.5), theme::text(), 200.0);
                    tag(ui, pos2(gx + g.size().x + 14.0, head.top() + 54.0), &label, theme::glass(0.14));
                }
                ui.add_space(10.0);
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, theme::glass_panel(0.10));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::tr!("transfer-pick-youtube-match").to_uppercase()).font(theme::bold(11.5)).color(theme::text_faint()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        search = pill(ui, crate::tr!("transfer-search-youtube"), Some(icon::SEARCH), false).on_hover_text(crate::tr!("transfer-find-yourself")).clicked();
                    });
                });
                ui.add_space(8.0);
                // A fixed height, the same for every song, so the buttons under the list stay
                // put; longer lists scroll inside it.
                let room = (ui.ctx().content_rect().height() - 560.0).clamp(52.0 * 3.5, 52.0 * 8.0);
                egui::ScrollArea::vertical()
                    .id_salt(("xfer-cands", at))
                    .auto_shrink([false, false])
                    .min_scrolled_height(room)
                    .max_height(room)
                    .show(ui, |ui| {
                        if let Some(t) = &current_label {
                            // The first search's pick isn't among the new results: show it too.
                            let _ = candidate_row(ui, t, false, true, false, accent, &mut acts);
                        }
                        if d.loading {
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                widgets::loader(ui);
                                dim(ui, crate::tr!("transfer-searching-versions"));
                            });
                        } else if d.candidates.is_empty() && current_label.is_none() {
                            dim(ui, crate::tr!("transfer-no-match"));
                        }
                        for (k, c) in d.candidates.iter().enumerate() {
                            if candidate_row(ui, c, d.videos[k], current == Some(k), picked == Some(k), accent, &mut acts) {
                                app.xfer.pick = Some((at, k));
                            }
                        }
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if pill(ui, crate::tr!("transfer-skip-song"), None, false).on_hover_text(crate::tr!("transfer-skip-tip")).clicked() {
                        decision = Some(Decision::Skip);
                    }
                    ui.add_space(4.0);
                    if at > 0 && pill(ui, crate::tr!("player-previous-song"), Some(icon::CHEVRON_LEFT), false).clicked() {
                        back = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let has_current = current.is_some() || current_label.is_some();
                        let (label, choice) = match picked {
                            Some(k) if Some(k) != current => (crate::tr!("transfer-use-selected"), Decision::Pick(k)),
                            _ if has_current => (crate::tr!("transfer-keep-current"), Decision::Keep),
                            _ => (crate::tr!("transfer-leave-out"), Decision::Skip),
                        };
                        if big_button(ui, label, accent, true, 200.0) {
                            decision = Some(choice);
                        }
                    });
                });
                ui.add_space(14.0);
            });
        });
        app.xfer.card_h = card.response.rect.height();
    });
    // After deciding, the next song still to check (after this one, then from the top).
    let next_open = |from: usize| (from + 1..total).chain(0..from).find(|&k| job.doubts[k].decision.is_none());
    let next = next_open(at);
    drop(guard);
    app.actions.extend(acts);
    if list {
        app.xfer.reviewing = false;
        return;
    }
    if search {
        // The search page picks for this song until it's left.
        app.xfer.picking = Some(at);
        app.xfer.pick = None;
        app.xfer.signed_out_query = Some(query.clone());
        app.actions.push(Action::Go(Page::Search(query)));
        return;
    }
    if let Some(k) = focus_to {
        app.xfer.focus = Some(k);
        app.xfer.pick = None;
        return;
    }
    if let Some(i) = edit {
        app.xfer.focus = xfer.edit_match(&app.backend, i);
        app.xfer.pick = None;
        app.xfer.show_matched = false;
        return;
    }
    let now = ui.input(|i| i.time);
    if (back || decision.is_some() || finish) && now - app.xfer.decided_at < 0.4 {
        return;
    }
    if back || decision.is_some() {
        app.xfer.decided_at = now;
    }
    if back {
        app.xfer.focus = Some(at - 1);
        app.xfer.pick = None;
    } else if let Some(d) = decision {
        app.xfer.focus = next;
        xfer.decide(at, d);
        app.xfer.pick = None;
    } else if finish {
        xfer.finish_review();
    }
}

/// Above every page but the transfer's while choosing a match: which Spotify song it's
/// for, and the way back. Returns whether a match is being chosen.
pub fn pick_banner(app: &mut App, ui: &mut Ui) -> bool {
    let Some(at) = app.xfer.picking else { return false };
    let song = {
        let guard = app.transfer.job.lock().unwrap();
        guard.as_ref().filter(|j| j.phase == Phase::Review).and_then(|j| j.tracks.get(j.doubts.get(at)?.index).cloned())
    };
    let Some(sp) = song else {
        // The review ended meanwhile (cancelled, or finished elsewhere).
        app.xfer.picking = None;
        return false;
    };
    let accent = app.accent_color();
    let mut back = false;
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(theme::with_alpha(accent, 0.12))
        .stroke(egui::Stroke::new(1.0, theme::with_alpha(accent, 0.35)))
        .corner_radius(theme::panel_radius())
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (img, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                paint_cover(ui, img, &spotify_thumbs(&sp.art), 6.0, 1.0);
                ui.add_space(8.0);
                let text_w = (ui.available_width() - 200.0).max(120.0);
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    ui.label(RichText::new(crate::tr!("transfer-choosing-for").to_uppercase()).font(theme::bold(11.5)).color(theme::text_faint()));
                    ui.add(egui::Label::new(RichText::new(format!("{} · {}", sp.name, sp.artist_line())).font(theme::title_font(theme::semibold(15.0))).color(theme::text())).truncate());
                    // Only the search page's covers play; elsewhere the whole row picks.
                    dim(ui, if matches!(app.page, Page::Search(_)) { crate::tr!("transfer-pick-or-play") } else { crate::tr!("transfer-pick-song") });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    back = pill(ui, crate::tr!("transfer-back"), Some(icon::CHEVRON_LEFT), false).clicked();
                });
            });
        });
    ui.add_space(6.0);
    if back {
        app.actions.push(Action::Go(Page::Transfer));
    }
    true
}

/// A song was chosen on the search page: it becomes the match, and the review moves on.
pub fn use_pick(app: &mut App, t: YtTrack) {
    let Some(at) = app.xfer.picking.take() else { return };
    app.transfer.decide_with(at, t);
    // Back on the next song still to check (after this one, then from the top).
    app.xfer.focus = app.transfer.job.lock().unwrap().as_ref().and_then(|j| {
        let n = j.doubts.len();
        (at + 1..n).chain(0..at.min(n)).find(|&k| j.doubts[k].decision.is_none())
    });
    app.xfer.pick = None;
    app.go(Page::Transfer);
}

impl Setup {
    /// A page was gone to. Choosing a match follows onto every page (the banner, and a
    /// song row that picks instead of playing), with the signed-out search it was opened
    /// with, until the transfer's own page is back (its Back pill, or the sidebar): the
    /// review picks there again. Without a match being chosen, that search belongs to the
    /// search page alone.
    pub fn page_shown(&mut self, page: &Page) {
        if *page == Page::Transfer {
            self.picking = None;
        }
        if !matches!(page, Page::Search(_)) && self.picking.is_none() {
            self.signed_out_query = None;
        }
    }
}

/// One candidate; returns true when it was picked.
fn candidate_row(ui: &mut Ui, t: &YtTrack, video: bool, current: bool, selected: bool, accent: Color32, acts: &mut Vec<Action>) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let resp = named(resp, &t.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.15);
    ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.04 * h + 0.05 * s));
    if s > 0.0 {
        ui.painter().rect_stroke(rect, theme::corner(10.0), egui::Stroke::new(1.5, theme::with_alpha(accent, s)), egui::StrokeKind::Inside);
    }
    radio(ui, pos2(rect.left() + 20.0, rect.center().y), s, accent);
    let img = Rect::from_min_size(pos2(rect.left() + 40.0, rect.center().y - 20.0), vec2(40.0, 40.0));
    paint_cover(ui, img, &t.thumbs, theme::thumb_radius(), 1.0);
    let play = ui.interact(img, resp.id.with("play"), Sense::click());
    if play.hovered() {
        ui.painter().rect_filled(img, theme::thumb_radius(), theme::shade(0.45));
        widgets::play_triangle(ui, img.center(), 8.0, Color32::WHITE);
    }
    let play = named(play, crate::tr!("ui-play")).on_hover_text(crate::tr!("ui-play")).on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut right = rect.right() - 12.0;
    if let Some(d) = t.duration {
        ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, super::fmt_time(d), theme::regular(13.0), theme::text_dim());
        right -= if d >= 3600 { 66.0 } else { 52.0 };
    }
    right = tag(ui, pos2(right, rect.center().y), &if video { crate::tr!("ui-video") } else { crate::tr!("ui-song") }.to_uppercase(), theme::glass(if video { 0.16 } else { 0.10 })) - 8.0;
    if current {
        right = tag(ui, pos2(right, rect.center().y), &crate::tr!("transfer-current-pick").to_uppercase(), theme::with_alpha(accent, 0.35)) - 8.0;
    }
    let x = img.right() + 12.0;
    let tw = right - x - 8.0;
    text_at(ui, pos2(x, rect.top() + 7.0), &t.title, theme::title_font(theme::semibold(14.5)), theme::text(), tw);
    let mut meta = t.artist_line();
    if let Some(a) = &t.album {
        meta = format!("{meta} • {}", a.name);
    } else if let Some(p) = t.plays {
        meta = format!("{meta} • {}", crate::tr!("transfer-views", count = crate::i18n::count(p)));
    }
    text_at(ui, pos2(x, rect.top() + 28.0), &meta, theme::regular(13.0), theme::text_dim(), tw);
    if play.clicked() {
        acts.push(Action::Play(vec![t.clone()], 0));
        return false;
    }
    resp.clicked()
}

// ---------------------------------------------------------------------- 4. done

/// Keep the completion details before the queue replaces the active job.
struct CompletedTransfer {
    name: String,
    dest: Dest,
    summary: Summary,
    cover: Vec<Thumb>,
    matched: usize,
    missed: Vec<(Track, NotAdded)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NotAdded {
    Missing,
    Skipped,
}

impl NotAdded {
    fn label(self) -> &'static str {
        match self {
            Self::Missing => crate::tr!("transfer-not-on-youtube"),
            Self::Skipped => crate::tr!("transfer-skipped-review"),
        }
    }
}

impl CompletedTransfer {
    fn from_job(job: &Job) -> Option<Self> {
        Some(Self::new(&job.name, &job.dest, job.summary.as_ref()?, &job.tracks, &job.results))
    }

    fn new(name: &str, dest: &Dest, summary: &Summary, tracks: &[Track], results: &[Search]) -> Self {
        Self {
            name: name.to_owned(),
            dest: dest.clone(),
            summary: summary.clone(),
            cover: results.iter().find_map(|r| r.track().map(|t| t.thumbs.clone())).unwrap_or_default(),
            matched: results.iter().filter(|r| r.track().is_some()).count(),
            missed: tracks
                .iter()
                .zip(results)
                .filter_map(|(track, result)| match result {
                    Search::Missing => Some((track.clone(), NotAdded::Missing)),
                    Search::Skipped => Some((track.clone(), NotAdded::Skipped)),
                    _ => None,
                })
                .collect(),
        }
    }

    fn missing(&self) -> usize {
        self.missed.iter().filter(|(_, reason)| *reason == NotAdded::Missing).count()
    }
}

fn done(app: &mut App, ui: &mut Ui) {
    let accent = app.accent_color();
    if app.xfer.completed.is_empty() {
        return;
    }
    ui.add_space(6.0);
    breadcrumb(app, ui);
    ui.add_space(16.0);
    let mut actions = Vec::new();
    let (mut copy, mut search) = (None, None);
    let another = if let [result] = app.xfer.completed.as_slice() {
        let another = done_header(ui, result, accent, &mut actions);
        done_missed(ui, &result.missed, &mut copy, &mut search);
        another
    } else {
        done_batch(ui, &app.xfer.completed, &mut actions, &mut copy, &mut search)
    };
    app.actions.extend(actions);
    if let Some(text) = copy {
        ui.ctx().copy_text(text);
        app.toast(crate::tr!("transfer-list-copied"));
    }
    if let Some(q) = search {
        app.xfer.signed_out_query = Some(q.clone());
        app.actions.push(Action::Go(Page::Search(q)));
    }
    if another {
        app.transfer.dismiss();
        app.xfer.completed.clear();
        app.xfer.picked.clear();
        app.xfer.link.clear();
        app.xfer.name_for = None;
    }
}

fn done_batch(ui: &mut Ui, results: &[CompletedTransfer], actions: &mut Vec<Action>, copy: &mut Option<String>, search: &mut Option<String>) -> bool {
    page_title(ui, crate::tr!("transfer-batch-complete"));
    ui.add_space(12.0);
    let another = pill(ui, crate::tr!("transfer-another"), None, false).clicked();
    for (index, result) in results.iter().enumerate() {
        ui.push_id(index, |ui| {
            ui.add_space(18.0);
            ui.label(RichText::new(&result.name).font(theme::title_font(theme::bold(20.0))).color(theme::text()));
            ui.horizontal_wrapped(|ui| {
                dim(ui, &numbered(crate::tr!("transfer-matched"), result.matched));
                let missing = result.missing();
                dim(ui, &numbered(crate::tr!("transfer-not-found"), missing));
                let skipped = result.missed.len() - missing;
                if skipped > 0 {
                    dim(ui, &numbered(crate::tr!("transfer-skipped-review"), skipped));
                }
            });
            ui.horizontal_wrapped(|ui| done_links(ui, result, actions));
            if !result.missed.is_empty() {
                ui.add_space(8.0);
                done_missed(ui, &result.missed, copy, search);
            }
        });
    }
    another
}

fn done_header(ui: &mut Ui, result: &CompletedTransfer, accent: Color32, actions: &mut Vec<Action>) -> bool {
    let mut another = false;
    let sum = &result.summary;
    let title = match &result.dest {
        Dest::Liked => crate::tr!("nav-liked-songs"),
        Dest::Playlist(title) => title,
    };
    let secs = sum.elapsed.as_secs();
    let time = crate::tr!("transfer-finished-time", time = fmt_secs(secs));
    let line = match &result.dest {
        Dest::Liked if sum.already > 0 => format!("{} · {} · {time}", numbered(crate::tr!("transfer-liked"), sum.added), numbered(crate::tr!("transfer-already-liked"), sum.already)),
        Dest::Liked => format!("{} · {time}", numbered(crate::tr!("transfer-liked"), sum.added)),
        Dest::Playlist(_) => format!("{} · {} · {time}", numbered(crate::tr!("transfer-private-playlists"), sum.playlists.len()), numbered(crate::tr!("nav-songs"), sum.added)),
    };
    ui.horizontal(|ui| {
        let (img, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
        if result.dest == Dest::Liked {
            ui.painter().rect_filled(img, theme::corner(10.0), Color32::from_rgb(80, 56, 200));
            widgets::heart(ui, img.center(), 48.0, 1.0, Color32::WHITE, Color32::WHITE);
        } else {
            paint_cover(ui, img, &result.cover, 10.0, 1.0);
        }
        ui.add_space(18.0);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 330.0).max(200.0));
            ui.add_space(22.0);
            ui.label(RichText::new(crate::tr!("transfer-complete").to_uppercase()).font(theme::bold(13.0)).color(accent));
            ui.add_space(2.0);
            ui.label(RichText::new(title).font(theme::title_font(theme::bold(32.0))).color(theme::text()));
            ui.add_space(2.0);
            ui.label(RichText::new(&line).font(theme::regular(14.0)).color(theme::text_dim()));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            another = pill(ui, crate::tr!("transfer-another"), None, false).clicked();
            ui.add_space(8.0);
            if sum.playlists.len() <= 1 {
                done_links(ui, result, actions);
            }
        });
    });
    if sum.playlists.len() > 1 {
        ui.horizontal_wrapped(|ui| done_links(ui, result, actions));
    }
    ui.add_space(20.0);
    let missing = result.missing();
    let skipped = result.missed.len() - missing;
    let mut stats = vec![(fmt_n(sum.added), if result.dest == Dest::Liked { crate::tr!("transfer-liked") } else { crate::tr!("transfer-added") }, false)];
    if result.dest == Dest::Liked {
        stats.push((fmt_n(sum.already), crate::tr!("transfer-already-liked"), false));
    }
    stats.extend([(fmt_n(sum.duplicates), crate::tr!("transfer-duplicates"), false), (fmt_n(skipped), crate::tr!("transfer-skipped-review"), false), (fmt_n(missing), crate::tr!("transfer-not-on-youtube"), false)]);
    stat_row(ui, &stats, accent);
    ui.add_space(20.0);

    another
}

fn done_links(ui: &mut Ui, result: &CompletedTransfer, actions: &mut Vec<Action>) {
    if result.dest == Dest::Liked {
        if pill(ui, crate::tr!("transfer-open-liked"), Some(icon::PLAY), true).clicked() {
            actions.push(Action::Go(Page::Library(LibTab::Songs)));
        }
    } else {
        let playlists = &result.summary.playlists;
        for (index, id) in playlists.iter().enumerate() {
            let label = if playlists.len() > 1 {
                crate::tr!("transfer-open-playlist-part", part = index + 1)
            } else {
                crate::tr!("transfer-open-playlist").to_owned()
            };
            if pill(ui, &label, Some(icon::PLAY), true).clicked() {
                actions.push(Action::Open(Target::Playlist(id.clone())));
            }
        }
    }
}

fn done_missed(ui: &mut Ui, missed: &[(Track, NotAdded)], copy: &mut Option<String>, search: &mut Option<String>) {
    if !missed.is_empty() {
        egui::Frame::new().fill(theme::glass_panel(0.04)).corner_radius(theme::panel_radius()).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(numbered(crate::tr!("transfer-not-added"), missed.len()).to_uppercase()).font(theme::bold(11.5)).color(theme::text_faint()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, crate::tr!("transfer-copy-list"), None, false).clicked() {
                        *copy = Some(missed.iter().map(|(t, _)| format!("{} - {}", t.name, t.artist_line())).collect::<Vec<_>>().join("\n"));
                    }
                });
            });
            ui.add_space(6.0);
            widgets::visible_rows(ui, missed.len(), |ui, k| {
                let (t, why) = &missed[k];
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
                let img = Rect::from_min_size(pos2(rect.left() + 4.0, rect.center().y - 18.0), vec2(36.0, 36.0));
                paint_cover(ui, img, &spotify_thumbs(&t.art), 4.0, 1.0);
                let tw = rect.width() - 340.0;
                text_at(ui, pos2(img.right() + 12.0, rect.top() + 9.0), &t.name, theme::title_font(theme::semibold(13.5)), theme::text(), tw);
                text_at(ui, pos2(img.right() + 12.0, rect.top() + 29.0), &t.artist_line(), theme::regular(12.0), theme::text_dim(), tw);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if pill(&mut child, crate::tr!("settings-search"), Some(icon::SEARCH), false).clicked() {
                    *search = Some(format!("{} {}", t.name, t.artist_line()));
                }
                child.add_space(14.0);
                child.label(RichText::new(why.label()).font(theme::regular(13.0)).color(theme::text_dim()));
            });
        });
    }
}

fn failed(app: &mut App, ui: &mut Ui, e: &str) {
    let xfer = app.transfer.clone();
    ui.add_space(6.0);
    breadcrumb(app, ui);
    page_title(ui, crate::tr!("transfer-stopped"));
    ui.add_space(10.0);
    // Only this transfer's own progress (one that failed before saving any has none).
    let source = xfer.job.lock().unwrap().as_ref().map(|j| j.source.clone());
    let resumable = xfer.resumable.lock().unwrap().clone().filter(|r| Some(&r.source) == source.as_ref());
    let (mut retry, mut close) = (false, false);
    settings_card(ui, |ui| {
        setting_row(ui, crate::tr!("transfer-error"), Some(e), |ui| {
            close = pill(ui, crate::tr!("transfer-start-over"), None, false).clicked();
            if resumable.is_some() {
                ui.add_space(8.0);
                retry = pill(ui, crate::tr!("ui-try-again"), None, true).clicked();
            }
        });
    });
    if retry && let Some(r) = resumable {
        xfer.dismiss();
        xfer.start(&app.backend, r.source, r.dest, true, false);
        app.xfer.seen = None;
    } else if close {
        app.xfer.pending.clear();
        app.xfer.completed.clear();
        xfer.dismiss();
    }
}

// ------------------------------------------------------------ settings, sidebar

/// Settings › Import.
pub fn settings_section(app: &mut App, ui: &mut Ui) {
    let xfer = app.transfer.clone();
    xfer.ensure_account(&app.backend);
    let account = xfer.account.lock().unwrap().clone();
    let mut open = false;
    section(ui, crate::tr!("transfer-import"), None, None, |ui| {
        if !filter_show(ui, &format!("{} {}", crate::tr!("transfer-title"), crate::tr!("transfer-intro"))) {
            return;
        }
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, 78.0), Sense::hover());
        let b = Rect::from_min_size(pos2(rect.left(), rect.center().y - 22.0), vec2(44.0, 44.0));
        badge(ui, b);
        let x = b.right() + 16.0;
        let tw = rect.right() - x - 120.0;
        ui.painter().text(pos2(x, rect.center().y - 10.0), Align2::LEFT_CENTER, crate::tr!("transfer-title"), theme::semibold(14.5), theme::text());
        let intro = crate::tr!("transfer-intro");
        let g = widgets::galley_wrapped(ui, intro, theme::regular(12.5), theme::text_dim(), tw, 2);
        let pos = pos2(x, rect.center().y + 2.0);
        widgets::galley_tipped(ui, pos, g, theme::text_dim(), intro);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
        open = pill(&mut child, crate::tr!("settings-open"), None, true).clicked();
        super::pages::divider(ui);
        spotify_account_row(app, ui, &account, false);
        super::pages::divider(ui);
        let title = crate::tr!("sync-auto");
        setting_row(ui, title, Some(crate::tr!("sync-auto-desc")), |ui| {
            let auto = xfer.auto();
            let btn = super::pages::dropdown_button(ui, auto.label(), 190.0, title);
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 190.0);
                for choice in Auto::ALL {
                    if super::pages::option_row(ui, choice.label(), choice == auto).clicked() {
                        xfer.set_auto(choice);
                        ui.close();
                    }
                }
            });
        });
    });
    if open {
        app.actions.push(Action::Go(Page::Transfer));
    }
}

/// Whether the sidebar shows the transfer card: while it runs, waits or failed, and for
/// a few seconds after it finishes (the summary stays on the transfer page).
pub fn sidebar_visible(app: &App, now: f64) -> bool {
    match app.transfer.job.lock().unwrap().as_ref().map(|j| &j.phase) {
        // No transfer: a synced playlist that needs a look.
        None => app.page != Page::Transfer && app.transfer.needs_you(&app.backend.api()).is_some(),
        Some(Phase::Done) => app.xfer.done_at.is_none_or(|t| now - t < DONE_LINGER),
        Some(_) => true,
    }
}

/// Seconds the "Done" card stays in the sidebar.
const DONE_LINGER: f64 = 6.0;

/// The card above Settings in the sidebar while a transfer runs, waits or just finished.
pub fn sidebar_card(app: &mut App, ui: &mut Ui, collapsed: bool, fade: f32, icon_x: f32) {
    let synced = app.transfer.needs_you(&app.backend.api());
    let (frac, status, needs_review) = {
        let guard = app.transfer.job.lock().unwrap();
        let Some(job) = guard.as_ref() else {
            drop(guard);
            if let Some(row) = synced {
                synced_card(app, ui, &row, collapsed, fade, icon_x);
            }
            return;
        };
        let (frac, status) = match &job.phase {
            Phase::Reading => (0.0, crate::tr!("transfer-reading").to_owned()),
            Phase::Searching => {
                let f = job.searched() as f32 / job.tracks.len().max(1) as f32;
                (f, if job.paused { crate::tr!("transfer-paused").to_owned() } else { format!("{}%", (f * 100.0) as u32) })
            }
            Phase::Checking => (1.0, crate::tr!("transfer-checking").to_owned()),
            Phase::Review => (1.0, crate::tr!("transfer-review").to_owned()),
            Phase::Saving => match job.redo {
                Some((done, of)) => (done as f32 / of.max(1) as f32, crate::tr!("transfer-readding").to_owned()),
                None => (job.saving.0 as f32 / job.saving.1.max(1) as f32, crate::tr!("transfer-adding").to_owned()),
            },
            Phase::Done => (1.0, crate::tr!("ui-done").to_owned()),
            Phase::Failed(_) => (0.0, crate::tr!("transfer-stopped-status").to_owned()),
        };
        (frac, status, matches!(job.phase, Phase::Review))
    };
    let accent = app.accent_color();
    ui.add_space(6.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
    let mut resp = named(resp, crate::tr!("transfer-short-title")).on_hover_cursor(egui::CursorIcon::PointingHand);
    if collapsed {
        resp = resp.on_hover_text(crate::tr!("transfer-sidebar-status", status = status.as_str()));
    } else if needs_review {
        resp = resp.on_hover_text(crate::tr!("transfer-sidebar-review-tip"));
    }
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    ui.painter().rect_filled(rect, theme::corner(12.0), theme::glass(0.06 + 0.04 * h));
    ui.painter().rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(1.0, theme::glass(0.10)), egui::StrokeKind::Inside);
    let b = Rect::from_center_size(pos2(rect.left() + icon_x, rect.top() + 22.0), vec2(20.0, 20.0));
    badge(ui, b);
    if fade > 0.0 {
        let c = theme::with_alpha(theme::text(), fade);
        let st = ui.painter().text(pos2(rect.right() - 12.0, rect.top() + 22.0), Align2::RIGHT_CENTER, &status, theme::regular(12.0), theme::with_alpha(if needs_review { accent } else { theme::text_dim() }, fade));
        text_at(ui, pos2(rect.left() + 48.0, rect.top() + 14.0), crate::tr!("transfer-short-title"), theme::semibold(13.0), c, st.left() - rect.left() - 56.0);
    }
    let bar = Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 14.0), pos2(rect.right() - 12.0, rect.bottom() - 10.0));
    ui.painter().rect_filled(bar, 2.0, theme::glass(0.14));
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * frac.clamp(0.0, 1.0), bar.height())), 2.0, accent);
    if resp.clicked() {
        app.actions.push(Action::Go(Page::Transfer));
    }
}

/// The sidebar card for a synced playlist that needs the user: songs to review, or a
/// problem only they can put right.
fn synced_card(app: &mut App, ui: &mut Ui, row: &Row, collapsed: bool, fade: f32, icon_x: f32) {
    let status = if row.to_review > 0 { crate::tr!("sync-to-review", count = row.to_review) } else { crate::tr!("sync-needs-you").to_owned() };
    ui.add_space(6.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let mut resp = named(resp, &row.name).on_hover_cursor(egui::CursorIcon::PointingHand);
    if collapsed {
        resp = resp.on_hover_text(format!("{} · {status}", row.name));
    }
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    ui.painter().rect_filled(rect, theme::corner(12.0), theme::glass(0.06 + 0.04 * h));
    ui.painter().rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(1.0, theme::glass(0.10)), egui::StrokeKind::Inside);
    badge(ui, Rect::from_center_size(pos2(rect.left() + icon_x, rect.center().y), vec2(20.0, 20.0)));
    if fade > 0.0 {
        let w = rect.width() - 60.0;
        text_at(ui, pos2(rect.left() + 48.0, rect.top() + 9.0), &row.name, theme::title_font(theme::semibold(13.0)), theme::with_alpha(theme::text(), fade), w);
        text_at(ui, pos2(rect.left() + 48.0, rect.top() + 28.0), &status, theme::regular(12.0), theme::with_alpha(WARN, fade), w);
    }
    if resp.clicked() {
        app.actions.push(Action::Go(Page::Transfer));
    }
}

/// Once a frame: tell the user when the transfer needs them or finished.
/// The transfer, with a pasted Spotify playlist's link filled in (the page looks it up).
pub fn open_playlist(app: &mut App, id: &str) {
    app.xfer.link = format!("https://open.spotify.com/playlist/{id}");
    app.go(Page::Transfer);
}

pub fn poll(app: &mut App, ctx: &egui::Context, now: f64) {
    if app.logged_in {
        app.transfer.ensure_schedule(&app.backend);
    }
    for notice in app.transfer.take_notices() {
        app.toast(notice);
    }
    // Dev hook: YTM_TRANSFER_LINK=<link> fills in the playlist link.
    if !app.xfer.dev
        && app.xfer.link.is_empty()
        && let Some(l) = super::dev_var("YTM_TRANSFER_LINK")
    {
        app.xfer.link = l.to_owned();
    }
    let (phase, name, doubts, completed) = {
        let guard = app.transfer.job.lock().unwrap();
        match guard.as_ref() {
            Some(j) => {
                let completed = if j.phase == Phase::Done && app.xfer.seen != Some(Phase::Done) {
                    CompletedTransfer::from_job(j)
                } else {
                    None
                };
                (Some(j.phase.clone()), j.name.clone(), j.doubts.len(), completed)
            }
            None => (None, String::new(), 0, None),
        }
    };
    if let Some(t) = app.xfer.done_at.filter(|_| phase == Some(Phase::Done)) {
        // Redraw once more when the card is due to leave.
        if now - t < DONE_LINGER {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(DONE_LINGER - (now - t) + 0.05));
        }
    }
    if phase == app.xfer.seen {
        return;
    }
    if let Some(result) = completed {
        app.xfer.completed.push(result);
    }
    app.xfer.done_at = (phase == Some(Phase::Done)).then_some(now);
    if phase != Some(Phase::Review) {
        app.xfer.reviewing = false;
    }
    let on_page = app.page == Page::Transfer;
    match &phase {
        Some(Phase::Review) if !on_page => app.toast(crate::tr!("transfer-review-notice", count = fmt_n(doubts))),
        Some(Phase::Done) => {
            // Liked Music and the sidebar's playlists changed.
            app.request_library();
            app.request_liked(true);
            if !on_page {
                app.toast(crate::tr!("transfer-complete-notice", name = name.as_str()));
            }
        }
        Some(Phase::Failed(_)) if !on_page => app.toast(crate::tr!("transfer-failed-notice")),
        _ => {}
    }
    if phase == Some(Phase::Done) && !app.xfer.pending.is_empty() {
        if app.logged_in && app.backend.api().epoch() == app.xfer.batch_epoch {
            if on_page {
                app.toast(crate::tr!("transfer-complete-notice", name = name.as_str()));
            }
            start_next(app);
            return;
        }
        app.xfer.pending.clear();
    }
    app.xfer.seen = phase;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_match_follows_onto_pages_until_the_transfer_is_back() {
        let mut setup = Setup { picking: Some(2), signed_out_query: Some("song".into()), ..Setup::default() };
        setup.page_shown(&Page::Search("song".into()));
        setup.page_shown(&Page::Album("MPRE1".into()));
        setup.page_shown(&Page::Home);
        assert_eq!((setup.picking, setup.signed_out_query.as_deref()), (Some(2), Some("song")));
        // Back to transfer: the pick's over, and the banner doesn't come back elsewhere.
        setup.page_shown(&Page::Transfer);
        assert_eq!((setup.picking, setup.signed_out_query.as_deref()), (None, None));
        setup.page_shown(&Page::Home);
        assert_eq!(setup.picking, None);
        // Not choosing: the signed-out search goes on leaving the search page.
        let mut setup = Setup { signed_out_query: Some("song".into()), ..Setup::default() };
        setup.page_shown(&Page::Search("song".into()));
        assert_eq!(setup.signed_out_query.as_deref(), Some("song"));
        setup.page_shown(&Page::Home);
        assert_eq!(setup.signed_out_query, None);
    }

    #[test]
    fn batch_done_shows_the_previous_playlists_missing_songs() {
        let mut tracks = vec![
            Track { name: "Found song".into(), artists: vec![], local: false, art: None, duration: None, uri: None },
            Track { name: "Song from the first playlist".into(), artists: vec![], local: false, art: None, duration: None, uri: None },
        ];
        let found = Search::Found(YtTrack::default());
        let summary = Summary { added: 1, duplicates: 0, already: 0, playlists: vec!["first-id".into()], elapsed: std::time::Duration::ZERO };
        let first = CompletedTransfer::new("First playlist", &Dest::Playlist("First destination".into()), &summary, &tracks, &[found.clone(), Search::Missing]);
        tracks[1].name = "Song skipped in the last playlist".into();
        let last = CompletedTransfer::new(
            "Last playlist",
            &Dest::Playlist("Last destination".into()),
            &Summary { playlists: vec!["last-id".into(), "last-part-two".into()], ..summary },
            &tracks,
            &[found, Search::Skipped],
        );
        assert_eq!(first.summary.playlists, ["first-id"]);
        assert_eq!(last.summary.playlists, ["last-id", "last-part-two"]);
        assert_eq!(first.missed[0].1, NotAdded::Missing);
        assert_eq!(last.missed[0].1, NotAdded::Skipped);

        let results = [first, last];
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx, "", &[]);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 800.0))), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            done_batch(ui, &results, &mut Vec::new(), &mut None, &mut None);
        });
        output.textures_delta.clear();
        let labels: Vec<_> = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.text()),
            _ => None,
        }).collect();
        for label in [
            "First playlist",
            "Last playlist",
            "Song from the first playlist",
            "Song skipped in the last playlist",
            "Open playlist",
            "Open part 1",
            "Open part 2",
        ] {
            assert!(labels.contains(&label), "missing {label:?} in {labels:?}");
        }
        for (label, count) in [(crate::tr!("transfer-matched"), 1), (crate::tr!("transfer-not-found"), 1), (crate::tr!("transfer-not-found"), 0)] {
            let label = numbered(label, count);
            assert!(labels.contains(&label.as_str()), "missing {label:?} in {labels:?}");
        }
    }

    #[test]
    fn selecting_again_removes_a_playlist_without_reordering_the_rest() {
        let first = Source::Playlist("first".into());
        let second = Source::Playlist("second".into());
        let mut selection = Vec::new();
        toggle_source(&mut selection, &second);
        toggle_source(&mut selection, &first);
        toggle_source(&mut selection, &Source::Liked);
        toggle_source(&mut selection, &first);
        toggle_source(&mut selection, &first);
        assert_eq!(selection, vec![second, Source::Liked, first]);
    }

    #[test]
    fn only_spotify_liked_songs_go_to_liked_music_in_a_batch() {
        let entry = Entry {
            source: Source::Liked,
            name: "Liked Songs".into(),
            owner: String::new(),
            count: None,
            art: None,
        };
        assert_eq!(batch_transfer(&entry), (Source::Liked, Dest::Liked));

        let playlist = Entry { source: Source::Playlist("playlist".into()), ..entry };
        assert!(matches!(batch_transfer(&playlist), (Source::Playlist(_), Dest::Playlist(_))));
    }
}
