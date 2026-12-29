//! The quiz: name the song from a clip of it, or the line that comes next in its lyrics, with
//! the songs of an album or playlist. `hook_preview` plays the clips, the same ones Alt over a
//! song's row does.

use egui::{Rect, RichText, Sense, Ui, vec2};

use super::shuffle::{Rng, fisher_yates};
use super::widgets::{self, chip, pill};
use super::{Action, App, Page};
use crate::backend::Req;
use crate::destination::Destination;
use crate::lyrics::LyricsSet;
use crate::model::{Card, Target, Track};
use crate::theme::{self, icon};

const ROUNDS: usize = 10;
const CHOICES: usize = 4;
/// Songs tried in place of ones without lyrics, at most: each is a lookup.
const SPARE: usize = 20;
/// A line shorter than this ("Oh") says too little to go on from.
const PROMPT: usize = 8;
/// A clip that hasn't started after this long isn't coming (offline, a refused stream): the
/// preview doesn't say why.
const NO_SOUND: f64 = 10.0;

#[derive(Clone, Copy, Default, PartialEq)]
enum Mode {
    #[default]
    Song,
    Lyrics,
}

struct Round {
    song: Track,
    /// The line of its lyrics to go on from.
    line: String,
    /// What to pick from, with a second line of text under each. None until the lyrics came.
    choices: Vec<(String, String)>,
    right: usize,
    picked: Option<usize>,
}

impl Round {
    fn won(&self) -> bool {
        self.picked == Some(self.right)
    }
}

#[derive(Default)]
pub(super) struct Quiz {
    /// The album or playlist it's made from.
    title: String,
    songs: Vec<Track>,
    /// The one picked on the page, by id and title, while its songs load.
    waiting: Option<(String, String)>,
    failed: bool,
    mode: Mode,
    rounds: Vec<Round>,
    at: usize,
    /// Songs for the rounds whose own has no lyrics.
    spare: Vec<Track>,
    /// The song whose lyrics are on their way.
    asked: Option<String>,
    /// When this round's clip was first waited for, and whether it has been heard since.
    since: Option<f64>,
    heard: bool,
}

impl Quiz {
    fn go(&mut self, at: usize) {
        (self.at, self.since, self.heard) = (at, None, false);
    }

    /// Its lyrics are here: the round's question, or another song if there's none in them.
    fn lyrics(&mut self, id: &str, lines: &[String], rng: &mut Rng) {
        if self.asked.as_deref() != Some(id) {
            return;
        }
        self.asked = None;
        let Some(r) = self.rounds.get_mut(self.at).filter(|r| r.song.id == id && r.choices.is_empty()) else { return };
        if let Some((line, choices, right)) = next_line(lines, rng) {
            (r.line, r.right) = (line, right);
            r.choices = choices.into_iter().map(|c| (c, String::new())).collect();
        } else if let Some(song) = self.spare.pop() {
            r.song = song;
        } else {
            self.rounds.remove(self.at);
        }
    }
}

fn rng() -> Rng {
    Rng::new(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64))
}

/// Four of `n` things, `right` among them, in any order, and where it ended up.
fn deal_choices(right: usize, mut others: Vec<usize>, rng: &mut Rng) -> (Vec<usize>, usize) {
    fisher_yates(&mut others, rng);
    others.truncate(CHOICES - 1);
    others.push(right);
    fisher_yates(&mut others, rng);
    let at = others.iter().position(|&o| o == right).unwrap_or(0);
    (others, at)
}

/// Songs with different titles only: two versions of a song would both be right.
fn distinct(songs: &[Track]) -> Vec<&Track> {
    let mut titles = std::collections::HashSet::new();
    songs.iter().filter(|t| titles.insert(key(crate::transfer::plain_title(&t.title)))).collect()
}

/// The rounds of Name the song, every answer another song. None with too few to choose from.
fn song_rounds(songs: &[Track], rng: &mut Rng) -> Vec<Round> {
    let mut songs = distinct(songs);
    if songs.len() < CHOICES {
        return Vec::new();
    }
    fisher_yates(&mut songs, rng);
    (0..songs.len().min(ROUNDS))
        .map(|i| {
            let (picks, right) = deal_choices(i, (0..songs.len()).filter(|&o| o != i).collect(), rng);
            let choices = picks.into_iter().map(|p| (songs[p].title.clone(), songs[p].artist_line())).collect();
            Round { song: songs[i].clone(), line: String::new(), choices, right, picked: None }
        })
        .collect()
}

/// A line of the lyrics, and four to pick the one after it from: the others are sung
/// elsewhere in the song, and never right after that line.
fn next_line(lines: &[String], rng: &mut Rng) -> Option<(String, Vec<String>, usize)> {
    let lines: Vec<(&str, String)> = lines.iter().map(|l| (l.trim(), key(l))).filter(|(l, _)| !l.is_empty()).collect();
    let mut starts: Vec<usize> = (1..lines.len()).map(|i| i - 1).filter(|&i| lines[i].1 != lines[i + 1].1 && lines[i].0.chars().count() >= PROMPT).collect();
    fisher_yates(&mut starts, rng);
    starts.into_iter().find_map(|i| {
        let line = &lines[i].1;
        let mut seen: std::collections::HashSet<&str> = lines.windows(2).filter(|w| w[0].1 == *line).map(|w| w[1].1.as_str()).collect();
        seen.insert(line);
        let others: Vec<usize> = (0..lines.len()).filter(|&o| seen.insert(&lines[o].1)).collect();
        if others.len() < CHOICES - 1 {
            return None;
        }
        let (picks, right) = deal_choices(i + 1, others, rng);
        Some((lines[i].0.to_owned(), picks.into_iter().map(|p| lines[p].0.to_owned()).collect(), right))
    })
}

/// What tells titles and lines apart, whatever their case, accents and punctuation.
fn key(text: &str) -> String {
    match crate::transfer::norm(text) {
        // Nothing but symbols.
        key if key.is_empty() => text.trim().to_owned(),
        key => key,
    }
}

/// Whether clips can play: not over a jam's song or a phone's, nor on a speaker elsewhere,
/// which has no room for one beside its song.
fn can_play(app: &App) -> bool {
    !app.jam.active() && !app.phone_plays() && matches!(app.destination, Destination::Local(_))
}

pub(super) fn start(app: &mut App, title: String, mut songs: Vec<Track>) {
    songs.retain(|t| !app.hiding.hides(t) && !(app.hide_explicit && t.explicit));
    app.quiz = Quiz { title, songs, mode: app.quiz.mode, ..Default::default() };
    deal(app);
    if app.page != Page::Quiz {
        app.go(Page::Quiz);
    }
}

/// A new game.
fn deal(app: &mut App) {
    let (q, rng) = (&mut app.quiz, &mut rng());
    q.asked = None;
    q.go(0);
    match q.mode {
        Mode::Song => q.rounds = song_rounds(&q.songs, rng),
        Mode::Lyrics => {
            let mut songs = distinct(&q.songs);
            fisher_yates(&mut songs, rng);
            q.spare = songs.iter().skip(ROUNDS).take(SPARE).map(|&t| t.clone()).collect();
            q.rounds = songs.into_iter().take(ROUNDS).map(|t| Round { song: t.clone(), line: String::new(), choices: Vec::new(), right: 0, picked: None }).collect();
        }
    }
    // The song playing would come back after each clip.
    if q.mode == Mode::Song && !q.rounds.is_empty() && can_play(app) && (app.playing() || app.buffering) {
        app.set_playing(false);
    }
}

/// Lyrics came for a song: the quiz's, if it asked for them.
pub(super) fn lyrics_in(app: &mut App, id: &str, set: &LyricsSet) {
    if app.quiz.asked.as_deref() != Some(id) {
        return;
    }
    let shown = app.lyric_prefs.choose(id, set).and_then(|p| set.get(p));
    let lines: Vec<String> = shown.map(|l| l.lines.iter().filter(|l| !l.instrumental).map(crate::lyrics::line_words).collect()).unwrap_or_default();
    app.quiz.lyrics(id, &lines, &mut rng());
}

/// The song whose clip the page plays now.
pub(super) fn clip(app: &App) -> Option<Track> {
    if app.page != Page::Quiz || app.quiz.mode != Mode::Song || app.mini.busy() || !can_play(app) {
        return None;
    }
    app.quiz.rounds.get(app.quiz.at).map(|r| r.song.clone())
}

pub(super) fn page(app: &mut App, ui: &mut Ui, now: f64) {
    let avail = ui.available_width();
    let w = avail.min(640.0);
    ui.horizontal(|ui| {
        ui.add_space(((avail - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            super::pages::page_title(ui, tr!("quiz-title"));
            if app.quiz.title.is_empty() {
                pick(app, ui);
                return;
            }
            dim(ui, &app.quiz.title);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (mode, label) in [(Mode::Song, tr!("quiz-name-song")), (Mode::Lyrics, tr!("quiz-finish-lyrics"))] {
                    if chip(ui, label, app.quiz.mode == mode).clicked() && app.quiz.mode != mode {
                        app.quiz.mode = mode;
                        deal(app);
                    }
                }
                if chip(ui, tr!("quiz-other-list"), false).clicked() {
                    app.quiz = Quiz { mode: app.quiz.mode, ..Default::default() };
                }
            });
            ui.add_space(24.0);
            if app.quiz.rounds.is_empty() {
                dim(ui, if app.quiz.mode == Mode::Song { tr!("quiz-too-few") } else { tr!("quiz-no-lyrics") });
            } else if app.quiz.at >= app.quiz.rounds.len() {
                score(app, ui, now);
            } else if app.quiz.mode == Mode::Lyrics || can_play(app) {
                round(app, ui, now);
            } else {
                elsewhere(app, ui);
            }
        });
    });
}

fn elsewhere(app: &mut App, ui: &mut Ui) {
    dim(ui, tr!("quiz-elsewhere"));
    if app.jam.active() {
        ui.add_space(10.0);
        if pill(ui, tr!("nav-listen-together"), Some(icon::USERS), true).clicked() {
            app.actions.push(Action::Go(Page::Jam));
        }
    }
}

/// The library's playlists and albums, to pick the game's songs from.
fn pick(app: &mut App, ui: &mut Ui) {
    if let Some((id, title)) = app.quiz.waiting.clone() {
        // A long playlist's first page is enough to play with.
        // shortcut: the rest of it isn't in the game, wait for it all if that's missed.
        if let Some(songs) = app.opened(&id).map(|o| o.c.tracks.clone()).filter(|s| !s.is_empty()) {
            start(app, title, songs);
            return;
        }
        if app.lists.loading(&id) {
            widgets::loader(ui);
            return;
        }
        (app.quiz.waiting, app.quiz.failed) = (None, true);
    }
    dim(ui, tr!("quiz-pick"));
    ui.add_space(14.0);
    if !can_play(app) {
        elsewhere(app, ui);
        ui.add_space(20.0);
    }
    if app.quiz.failed {
        dim(ui, tr!("nav-load-failed"));
        ui.add_space(10.0);
    }
    if !app.logged_in {
        dim(ui, tr!("nav-sign-in-playlists"));
        return;
    }
    let Some(lib) = &app.library else {
        widgets::loader(ui);
        return;
    };
    let mut picked = None;
    for (heading, cards) in [(tr!("nav-playlists"), &lib.playlists), (tr!("nav-albums"), &lib.albums)] {
        if cards.is_empty() {
            continue;
        }
        ui.label(RichText::new(heading).font(theme::semibold(18.0)).color(theme::text()));
        ui.add_space(6.0);
        for c in cards {
            if list_row(ui, c) {
                picked = Some(c.clone());
            }
            ui.add_space(6.0);
        }
        ui.add_space(14.0);
    }
    if let Some(Card { title, target: Target::Playlist(id) | Target::Album(id), .. }) = &picked {
        app.quiz.waiting = Some((id.clone(), title.clone()));
        app.quiz.failed = false;
        app.visit_list(id, matches!(picked.as_ref().map(|c| &c.target), Some(Target::Album(_))));
    }
}

/// One of them. Whether it was picked.
fn list_row(ui: &mut Ui, c: &Card) -> bool {
    let (Target::Playlist(id) | Target::Album(id)) = &c.target else { return false };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let resp = widgets::named(resp, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(if resp.hovered() { 0.14 } else { 0.07 }));
    widgets::focus_ring(ui, &resp, rect, 10.0);
    let art = Rect::from_center_size(rect.left_center() + vec2(28.0, 0.0), vec2(40.0, 40.0));
    widgets::paint_list_cover(ui, art, &c.thumbs, id, theme::thumb_radius().min(6.0), 1.0);
    let at = egui::pos2(art.right() + 12.0, rect.center().y);
    let w = rect.right() - at.x - 12.0;
    widgets::text_at(ui, at - vec2(0.0, 19.0), &c.title, theme::semibold(14.0), theme::text(), w);
    widgets::text_at(ui, at + vec2(0.0, 2.0), &c.subtitle, theme::regular(13.0), theme::text_dim(), w);
    resp.clicked()
}

fn dim(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(theme::regular(14.0)).color(theme::text_dim())).wrap());
}

fn round(app: &mut App, ui: &mut Ui, now: f64) {
    let accent = app.accent_color();
    let q = &mut app.quiz;
    let (at, of) = (q.at, q.rounds.len());
    let won = q.rounds.iter().filter(|r| r.won()).count();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("quiz-round", n = at + 1, total = of)).font(theme::semibold(16.0)).color(theme::text()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(tr!("quiz-right", count = won)).font(theme::semibold(16.0)).color(theme::text_dim()));
        });
    });
    ui.add_space(12.0);
    let ready = if q.mode == Mode::Song { clip_row(app, ui, now) } else { line_row(app, ui) };
    if ready {
        choices(&mut app.quiz, ui, accent);
    }
}

/// The clip: on its way, playing, or over and there to hear again. Whether it can be answered.
fn clip_row(app: &mut App, ui: &mut Ui, now: f64) -> bool {
    let accent = app.accent_color();
    let q = &mut app.quiz;
    let sounds = app.hook_preview.sounds(&app.audio.status, &q.rounds[q.at].song.id);
    q.heard |= sounds;
    let silent = !q.heard && now - *q.since.get_or_insert(now) > NO_SOUND;
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        if silent {
            dim(ui, tr!("quiz-no-sound"));
        } else if sounds {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            widgets::equalizer(ui, rect, now, true, accent);
            dim(ui, tr!("quiz-listen"));
        } else if !q.heard {
            widgets::loader(ui);
        } else if pill(ui, tr!("quiz-again"), Some(icon::REPEAT), false).clicked() {
            app.hook_preview.again();
        }
    });
    ui.add_space(12.0);
    if silent {
        ui.horizontal(|ui| {
            // YouTube refuses a stream now and then, and gives it the next time.
            if pill(ui, tr!("quiz-retry"), Some(icon::REPEAT), true).clicked() {
                q.since = None;
                app.hook_preview.again();
            }
            // It doesn't count: the round goes.
            if pill(ui, tr!("quiz-next"), Some(icon::SKIP_FORWARD), false).clicked() {
                q.rounds.remove(q.at);
                q.go(q.at);
            }
        });
    }
    !silent
}

/// The song and the line to go on from, once its lyrics are here. Whether they are.
fn line_row(app: &mut App, ui: &mut Ui) -> bool {
    let q = &mut app.quiz;
    let r = &q.rounds[q.at];
    if r.choices.is_empty() {
        if q.asked.as_ref() != Some(&r.song.id) {
            q.asked = Some(r.song.id.clone());
            app.backend.request(Req::Lyrics { track: r.song.clone(), edit: app.lyric_edits.of(&r.song.id) });
        }
        widgets::loader(ui);
        return false;
    }
    dim(ui, &format!("{} · {}", r.song.title, r.song.artist_line()));
    ui.add_space(6.0);
    ui.add(egui::Label::new(RichText::new(&r.line).font(theme::bold(22.0)).color(theme::text())).wrap());
    ui.add_space(4.0);
    dim(ui, tr!("quiz-what-next"));
    ui.add_space(12.0);
    true
}

fn choices(q: &mut Quiz, ui: &mut Ui, accent: egui::Color32) {
    let (at, of) = (q.at, q.rounds.len());
    let r = &mut q.rounds[at];
    let picked = r.picked;
    for (i, c) in r.choices.iter().enumerate() {
        // Told apart by more than the color.
        let mark = picked.and_then(|p| if i == r.right { Some(icon::CHECK) } else if i == p { Some(icon::X) } else { None });
        if choice(ui, c, mark, picked.is_none(), accent) {
            r.picked = Some(i);
        }
        ui.add_space(8.0);
    }
    if picked.is_some() {
        ui.add_space(8.0);
        let next = if at + 1 == of { tr!("quiz-score") } else { tr!("quiz-next") };
        if pill(ui, next, Some(icon::SKIP_FORWARD), true).clicked() {
            q.go(at + 1);
        }
    }
}

/// One of the round's songs or lines. Whether it was picked.
fn choice(ui: &mut Ui, (text, under): &(String, String), mark: Option<char>, open: bool, accent: egui::Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), if open { Sense::click() } else { Sense::hover() });
    let resp = widgets::named(resp, &if under.is_empty() { text.clone() } else { format!("{text}, {under}") });
    let right = mark == Some(icon::CHECK);
    ui.painter().rect_filled(rect, theme::corner(12.0), theme::glass(if open && resp.hovered() { 0.14 } else { 0.07 }));
    if right || resp.has_focus() {
        let color = if right { accent } else { theme::text() };
        ui.painter().rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(2.0, color), egui::StrokeKind::Inside);
    }
    if let Some(glyph) = mark {
        widgets::icon_at(ui, rect.right_center() - vec2(26.0, 0.0), glyph, 18.0, if right { accent } else { theme::text_dim() });
    }
    let area = Rect::from_min_max(rect.min + vec2(18.0, if under.is_empty() { 19.0 } else { 10.0 }), rect.max - vec2(52.0, 0.0));
    widgets::text_at(ui, area.min, text, theme::semibold(15.0), theme::text(), area.width());
    if !under.is_empty() {
        widgets::text_at(ui, area.min + vec2(0.0, 21.0), under, theme::regular(13.0), theme::text_dim(), area.width());
    }
    resp.clicked()
}

fn score(app: &mut App, ui: &mut Ui, now: f64) {
    let won = app.quiz.rounds.iter().filter(|r| r.won()).count();
    ui.label(RichText::new(tr!("quiz-result", count = won, total = app.quiz.rounds.len())).font(theme::bold(26.0)).color(theme::text()));
    ui.add_space(16.0);
    if pill(ui, tr!("quiz-replay"), Some(icon::REPEAT), true).clicked() {
        deal(app);
        return;
    }
    ui.add_space(20.0);
    let rows = super::pages::Rows::new(app, now);
    let songs: Vec<Track> = app.quiz.rounds.iter().map(|r| r.song.clone()).collect();
    let dur_w = widgets::list_dur_w(&songs);
    for (i, t) in songs.iter().enumerate() {
        ui.push_id(i, |ui| {
            let o = widgets::RowOpts { dur_w, ..rows.opts(&app.liked, t, None, false) };
            let resp = widgets::track_row(ui, t, &o, &mut app.actions);
            if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                app.actions.push(rows.play(Action::Play(songs.clone(), i)));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn songs(titles: &[&str]) -> Vec<Track> {
        titles.iter().map(|t| Track { id: (*t).to_owned(), title: (*t).to_owned(), ..Default::default() }).collect()
    }

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_round_has_its_song_once_among_different_titles() {
        let titles: Vec<String> = (0..14).map(|i| format!("Song {i}")).collect();
        let mut list = songs(&titles.iter().map(String::as_str).collect::<Vec<_>>());
        // Another version of a song isn't a second right answer.
        list.extend(songs(&["Song 3 (Live)", "Söng 4 - 2011 Remaster"]));
        let mut places = HashSet::new();
        for seed in 1..200 {
            let game = song_rounds(&list, &mut Rng::new(seed));
            assert_eq!(game.len(), ROUNDS);
            assert_eq!(game.iter().map(|r| &r.song.id).collect::<HashSet<_>>().len(), ROUNDS);
            for r in &game {
                assert_eq!(r.choices[r.right].0, r.song.title);
                assert_eq!(r.choices.iter().map(|(t, _)| key(crate::transfer::plain_title(t))).collect::<HashSet<_>>().len(), CHOICES);
                places.insert(r.right);
            }
        }
        // The answer isn't always in the same place.
        assert_eq!(places.len(), CHOICES);
    }

    #[test]
    fn a_short_list_plays_as_many_rounds_as_it_has_songs() {
        assert_eq!(song_rounds(&songs(&["A", "B", "C", "D", "E"]), &mut Rng::new(1)).len(), 5);
        // Four songs, but three titles: nothing to choose from.
        assert!(song_rounds(&songs(&["A", "B", "C", "C (Live)"]), &mut Rng::new(1)).is_empty());
        // Titles without a letter are still told apart.
        assert_eq!(song_rounds(&songs(&["!", "?", "…", "***"]), &mut Rng::new(1)).len(), 4);
    }

    #[test]
    fn only_one_choice_is_ever_sung_after_the_line() {
        // The chorus goes on one way the first time and another the second.
        let text = lines("Paper boats on the kitchen floor\nNobody's home on the second floor\nCount the lamps along the bay\n\nWave at the lighthouse\nThe lighthouse waves back\nOh\nCount the lamps, along the bay!\nTell the harbor I'm okay");
        let sung: Vec<String> = text.iter().filter(|l| !l.is_empty()).map(|l| key(l)).collect();
        for seed in 1..300 {
            let (line, choices, right) = next_line(&text, &mut Rng::new(seed)).unwrap();
            assert_ne!(line, "Oh");
            let after: HashSet<&String> = sung.windows(2).filter(|w| w[0] == key(&line)).map(|w| &w[1]).collect();
            assert_eq!(choices.len(), CHOICES);
            for (i, c) in choices.iter().enumerate() {
                assert_eq!(after.contains(&key(c)), i == right, "{line} / {c}");
            }
            assert_eq!(choices.iter().map(|c| key(c)).collect::<HashSet<_>>().len(), CHOICES);
        }
    }

    #[test]
    fn a_song_without_enough_lyrics_makes_way_for_another() {
        let round = |t: &Track| Round { song: t.clone(), line: String::new(), choices: Vec::new(), right: 0, picked: None };
        let list = songs(&["A", "B", "C"]);
        let mut q = Quiz { mode: Mode::Lyrics, rounds: vec![round(&list[0]), round(&list[1])], spare: vec![list[2].clone()], asked: Some("A".to_owned()), ..Default::default() };
        // Another song's (the player's own) aren't the quiz's.
        q.lyrics("B", &[], &mut Rng::new(1));
        assert_eq!((q.rounds[0].song.id.as_str(), q.asked.as_deref()), ("A", Some("A")));
        q.lyrics("A", &lines("La la la la la\nLa la la la la"), &mut Rng::new(1));
        assert_eq!((q.rounds[0].song.id.as_str(), q.asked.as_deref()), ("C", None));
        q.asked = Some("C".to_owned());
        q.lyrics("C", &[], &mut Rng::new(1));
        // None left to try: the game is a round shorter.
        assert_eq!(q.rounds.iter().map(|r| r.song.id.as_str()).collect::<Vec<_>>(), ["B"]);
    }
}
