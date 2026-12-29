//! The quiz: name the song from a clip of it, or the line left out of it, with the songs of
//! the listener's lists, most played ones or charts. `hook_preview` plays the clips.

use egui::{Rect, RichText, Sense, Ui, vec2};

use super::shuffle::{Rng, fisher_yates};
use super::widgets::{self, chip, pill};
use super::{Action, App, Page};
use crate::backend::Req;
use crate::destination::Destination;
use crate::hook::Clip;
use crate::lyrics::{Line, Lyrics, LyricsSet, Sync};
use crate::model::{Target, Track};
use crate::theme::{self, icon};

const ROUNDS: usize = 10;
const CHOICES: usize = 4;
/// Songs tried in place of ones without lyrics, at most: each is a lookup.
const SPARE: usize = 20;
/// A line shorter than this ("Oh") says too little to be guessed.
const PROMPT: usize = 8;
/// How long Name the song waits for lyrics to pick its clip by, rather than play the hook.
const LOOKUP: f64 = 3.0;
/// A right answer's points: these, up to as many again the sooner it came (none after
/// `FAST` seconds), and more for each right one in a row before it.
const POINTS: u32 = 500;
const FAST: f64 = 10.0;
const STREAK: u32 = 100;
/// The best games kept for each mode.
const BEST: usize = 5;
const GREEN: egui::Color32 = egui::Color32::from_rgb(52, 199, 116);
const RED: egui::Color32 = egui::Color32::from_rgb(255, 82, 82);
/// A clip that hasn't started after this long isn't coming (offline, a refused stream): the
/// preview doesn't say why.
const NO_SOUND: f64 = 10.0;
/// The playlists and albums a game is made from, at most: each is a request, and the app
/// keeps no more of them open.
const LISTS: usize = 8;
/// The songs each gives, at most, so the charts don't drown a short playlist.
const EACH: usize = 50;
/// How long to wait for them all.
const GATHER: f64 = 12.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
enum Mode {
    #[default]
    Song,
    Lyrics,
}

/// A game played to its end, among the best of its mode.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Best {
    mode: Mode,
    points: u32,
    won: usize,
    of: usize,
    /// What it was played from, and the day (since 1970-01-01).
    title: String,
    day: i64,
}

struct Round {
    song: Track,
    /// The part of it to play, or its hook, and what's heard once answered, if not the same.
    clip: Option<Clip>,
    reveal: Option<Clip>,
    /// The lines of its lyrics to show: the first, the missing one and the last.
    lines: Option<(usize, usize, usize)>,
    /// Those lines with a blank for the missing one, and as they're sung.
    blank: Option<Lyrics>,
    sung: Option<Lyrics>,
    /// Its lyrics were looked at: the clip can play.
    ready: bool,
    /// What to pick from, with a second line of text under each. None until the lyrics came.
    choices: Vec<(String, String)>,
    right: usize,
    picked: Option<usize>,
    points: u32,
}

impl Round {
    fn new(song: &Track) -> Self {
        Self { song: song.clone(), clip: None, reveal: None, lines: None, blank: None, sung: None, ready: false, choices: Vec::new(), right: 0, picked: None, points: 0 }
    }

    fn won(&self) -> bool {
        self.picked == Some(self.right)
    }
}

/// What's ticked on the page, kept until the app closes.
#[derive(Default)]
struct Picks {
    lists: std::collections::HashSet<String>,
    /// The songs played most.
    mine: bool,
    /// The charts.
    known: bool,
}

impl Picks {
    fn any(&self) -> bool {
        self.mine || self.known || !self.lists.is_empty()
    }
}

/// A game's songs on their way: what's still awaited, and what came.
struct Gather {
    title: String,
    lists: Vec<String>,
    mine: bool,
    known: bool,
    songs: Vec<Track>,
    until: f64,
}

impl Gather {
    fn add(&mut self, mut songs: Vec<Track>, rng: &mut Rng) {
        fisher_yates(&mut songs, rng);
        songs.truncate(EACH);
        self.songs.extend(songs);
    }
}

#[derive(Default)]
pub(super) struct Quiz {
    picks: Picks,
    gather: Option<Gather>,
    /// Made from the picks, so another game takes other songs of them.
    picked: bool,
    /// The album or playlist it's made from.
    title: String,
    songs: Vec<Track>,
    failed: bool,
    mode: Mode,
    rounds: Vec<Round>,
    at: usize,
    /// Songs for the rounds whose own has no lyrics.
    spare: Vec<Track>,
    /// The song whose lyrics are on their way.
    asked: Option<String>,
    asked_at: f64,
    /// When this round's clip was first waited for, and whether it has been heard since.
    since: Option<f64>,
    heard: bool,
    /// When the clip got to where it can be answered, and when it was.
    clock: Option<f64>,
    picked_at: f64,
    /// The lyrics as they're sung.
    view: super::karaoke::View,
    view_key: u64,
    sung_clock: super::lyric_prefs::Clock,
    /// The best games so far, the most points first, and whether this one's the best of its
    /// mode: None until it's over.
    best: Vec<Best>,
    record: Option<bool>,
}

impl Quiz {
    /// No game: back to the picks.
    fn clear(&mut self) {
        *self = Self { mode: self.mode, picks: std::mem::take(&mut self.picks), best: std::mem::take(&mut self.best), ..Default::default() };
    }

    /// With the best games of the runs before this one.
    pub(super) fn saved(best: Option<String>) -> Self {
        Self { best: best.and_then(|b| serde_json::from_str(&b).ok()).unwrap_or_default(), ..Default::default() }
    }

    pub(super) fn save(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string("quiz_best", serde_json::to_string(&self.best).unwrap_or_default());
    }

    /// The game is over: kept if it's one of the best of its mode.
    fn finish(&mut self, day: i64) {
        let (points, won, mode) = (self.points(), self.rounds.iter().filter(|r| r.won()).count(), self.mode);
        let others: Vec<u32> = self.best.iter().filter(|b| b.mode == mode).map(|b| b.points).collect();
        self.record = Some(points > 0 && others.iter().all(|&p| points > p));
        if points == 0 || others.iter().filter(|&&p| p >= points).count() >= BEST {
            return;
        }
        self.best.push(Best { mode, points, won, of: self.rounds.len(), title: self.title.clone(), day });
        self.best.sort_by_key(|b| std::cmp::Reverse(b.points));
        let mut kept = 0;
        self.best.retain(|b| {
            kept += usize::from(b.mode == mode);
            b.mode != mode || kept <= BEST
        });
    }

    fn go(&mut self, at: usize) {
        (self.at, self.since, self.heard, self.clock) = (at, None, false, None);
    }

    /// Its lyrics are here: the round's question, or another song if there's none in them.
    /// Name the song only needs them for a clip that doesn't sing the title.
    fn lyrics(&mut self, id: &str, lines: &[Timed], rng: &mut Rng) {
        if self.asked.as_deref() != Some(id) {
            return;
        }
        self.asked = None;
        let Some(r) = self.rounds.get_mut(self.at).filter(|r| r.song.id == id && !r.ready) else { return };
        if self.mode == Mode::Song {
            (r.clip, r.ready) = (untitled(lines, &r.song.title, rng), true);
        } else if missing_line(r, lines, rng) {
            r.ready = true;
        } else if let Some(song) = self.spare.pop() {
            *r = Round::new(&song);
        } else {
            self.rounds.remove(self.at);
        }
    }

    /// The right answers in a row up to the last one given.
    fn streak(&self) -> usize {
        let given = self.rounds.iter().take_while(|r| r.picked.is_some()).count();
        self.rounds[..given].iter().rev().take_while(|r| r.won()).count()
    }

    fn pick(&mut self, choice: usize, now: f64) {
        let streak = self.streak() as u32;
        // Nothing was heard yet: a guess that quick would be worth the most.
        let Some(took) = self.clock.map(|c| (now - c).max(0.0)) else { return };
        let Some(r) = self.rounds.get_mut(self.at).filter(|r| r.picked.is_none() && choice < r.choices.len()) else { return };
        r.picked = Some(choice);
        if r.won() {
            r.points = points(took, streak);
        }
        self.picked_at = now;
        // What's heard now starts over.
        if r.reveal.is_some() {
            (self.since, self.heard) = (None, false);
        }
    }

    fn points(&self) -> u32 {
        self.rounds.iter().map(|r| r.points).sum()
    }
}

fn points(secs: f64, streak: u32) -> u32 {
    POINTS + (POINTS as f64 * (1.0 - secs / FAST).clamp(0.0, 1.0)).round() as u32 + STREAK * streak.min(5)
}

/// A line that's sung, and when, in ms.
struct Timed {
    /// Its place in the lyrics.
    line: usize,
    text: String,
    key: String,
    start: i32,
    /// When the next one starts, or the music between.
    end: i32,
}

/// The lines sung, `later` ms after what the lyrics say.
fn timed(lines: &[Line], later: i32) -> Vec<Timed> {
    let end = |i: usize| lines.get(i + 1).map_or(lines[i].end(), |n| n.start);
    let sung = lines.iter().enumerate().filter(|(_, l)| !l.instrumental);
    sung.map(|(i, l)| (i, crate::lyrics::line_words(l).trim().to_owned(), l.start + later, end(i) + later))
        .filter(|(_, text, ..)| !text.is_empty())
        .map(|(line, text, start, end)| Timed { line, key: key(&text), text, start, end })
        .collect()
}

/// Whether a line has the song's title in it, which gives it away.
fn names(l: &Timed, title: &str) -> bool {
    let title = key(crate::transfer::plain_title(title));
    // A short one ("Me") is in other words too.
    if title.chars().count() < 4 { l.text.split_whitespace().any(|w| key(w) == title) } else { l.key.contains(&title) }
}

/// A part of the song where its title isn't sung. None if it never is, or everywhere: the
/// hook will do.
fn untitled(lines: &[Timed], title: &str, rng: &mut Rng) -> Option<Clip> {
    const LONG: i32 = crate::hook::PREVIEW_SECS as i32 * 1000;
    if !lines.iter().any(|l| names(l, title)) {
        return None;
    }
    let mut starts: Vec<i32> = lines.iter().map(|l| (l.start - 300).max(0)).collect();
    fisher_yates(&mut starts, rng);
    let from = starts.into_iter().find(|&from| {
        let heard: Vec<&Timed> = lines.iter().filter(|l| l.start < from + LONG && l.end > from + 300).collect();
        heard.len() >= 3 && heard.iter().all(|l| !names(l, title)) && heard.last().is_some_and(|l| l.end >= from + LONG * 2 / 3)
    })?;
    Some(Clip { from: from as u32, to: (from + LONG) as u32, gap: None })
}

/// Leaves a line out of the song for the round: the ones around it are shown and heard, and
/// the choices are sung elsewhere in it. Whether there was one to leave out.
fn missing_line(r: &mut Round, lines: &[Timed], rng: &mut Rng) -> bool {
    let mut at: Vec<usize> = (1..lines.len().saturating_sub(1))
        .filter(|&i| {
            let l = &lines[i];
            l.text.chars().count() >= PROMPT && (1000..=9000).contains(&(l.end - l.start)) && l.start - lines[i - 1].start <= 12_000 && !names(l, &r.song.title)
        })
        .collect();
    fisher_yates(&mut at, rng);
    for i in at {
        let gap = &lines[i];
        let first = (0..i).rev().take_while(|&k| gap.start - lines[k].start <= 14_000 && (k + 1 == i || gap.start - lines[k + 1].start < 6000)).last().unwrap_or(i - 1);
        let last = (i + 1..lines.len()).take_while(|&k| k == i + 1 || lines[k].start - gap.end < 4000).last().unwrap_or(i + 1);
        // Neither the answer nor what's plain to see it isn't.
        let around = || (first..=last).filter(|&k| k != i);
        if around().any(|k| lines[k].key == gap.key) {
            continue;
        }
        // What's sung after the same line elsewhere could be right too.
        let mut seen: std::collections::HashSet<&str> = around().map(|k| lines[k].key.as_str()).collect();
        seen.insert(&gap.key);
        seen.extend(lines.windows(2).filter(|w| w[0].key == lines[i - 1].key).map(|w| w[1].key.as_str()));
        let others: Vec<usize> = (0..lines.len()).filter(|&o| lines[o].text.chars().count() >= PROMPT && seen.insert(&lines[o].key)).collect();
        if others.len() < CHOICES - 1 {
            continue;
        }
        let (picks, right) = deal_choices(i, others, rng);
        let ms = |t: i32| t.max(0) as u32;
        let to = ms(lines[last].end.min(gap.end + 7000).max(gap.end + 1500));
        // Lyrics are a little late more often than early.
        let silent = (ms(gap.start - 150), ms(gap.end));
        r.clip = Some(Clip { from: ms(lines[first].start - 300), to, gap: Some(silent) });
        r.reveal = Some(Clip { from: ms(gap.start - 1500), to, gap: None });
        r.lines = Some((lines[first].line, gap.line, lines[last].line));
        (r.choices, r.right) = (picks.into_iter().map(|p| (lines[p].text.clone(), String::new())).collect(), right);
        return true;
    }
    false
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
            Round { choices, right, ..Round::new(songs[i]) }
        })
        .collect()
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
    app.quiz.clear();
    (app.quiz.title, app.quiz.songs) = (title, songs);
    deal(app);
    if app.page != Page::Quiz {
        app.go(Page::Quiz);
    }
}

/// A new game.
fn deal(app: &mut App) {
    let (q, rng) = (&mut app.quiz, &mut rng());
    (q.asked, q.record) = (None, None);
    q.go(0);
    match q.mode {
        Mode::Song => q.rounds = song_rounds(&q.songs, rng),
        Mode::Lyrics => {
            let mut songs = distinct(&q.songs);
            fisher_yates(&mut songs, rng);
            q.spare = songs.iter().skip(ROUNDS).take(SPARE).map(|&t| t.clone()).collect();
            q.rounds = songs.into_iter().take(ROUNDS).map(Round::new).collect();
        }
    }
    // The song playing would come back after each clip.
    if !q.rounds.is_empty() && can_play(app) && (app.playing() || app.buffering) {
        app.set_playing(false);
    }
}

/// Lyrics came for a song: the quiz's, if it asked for them.
pub(super) fn lyrics_in(app: &mut App, id: &str, set: &LyricsSet) {
    if app.quiz.asked.as_deref() != Some(id) {
        return;
    }
    // The source shown for it, or the first with times.
    let prefs = &app.lyric_prefs;
    let shown = prefs.choose(id, set).into_iter().chain(prefs.available(set)).find_map(|p| set.get(p).filter(|l| l.sync != Sync::None));
    let shown = shown.cloned();
    let lines = shown.as_ref().map(|l| timed(&l.lines, (prefs.song_offset(id, l.provider) * 1000.0) as i32)).unwrap_or_default();
    app.quiz.lyrics(id, &lines, &mut rng());
    let Some(r) = app.quiz.rounds.get_mut(app.quiz.at).filter(|r| r.song.id == id && r.sung.is_none()) else { return };
    if let (Some((first, gap, last)), Some(mut l)) = (r.lines, shown) {
        l.lines = l.lines[first..=last].to_vec();
        (l.songwriters, l.unison) = (Vec::new(), None);
        let mut blank = l.clone();
        let line = &mut blank.lines[gap - first];
        *line = Line { start: line.start, dur: line.dur, agent: line.agent.take(), text: "? ? ?".to_owned(), ..Default::default() };
        (r.blank, r.sung) = (Some(blank), Some(l));
    }
}

/// The song whose clip the page plays now, and which part of it.
pub(super) fn clip(app: &App) -> Option<(Track, Option<Clip>)> {
    if app.page != Page::Quiz || app.mini.busy() || !can_play(app) {
        return None;
    }
    app.quiz.rounds.get(app.quiz.at).filter(|r| r.ready).map(|r| (r.song.clone(), if r.picked.is_some() { r.reveal.or(r.clip) } else { r.clip }))
}

pub(super) fn page(app: &mut App, ui: &mut Ui, now: f64) {
    let avail = ui.available_width();
    let w = avail.min(640.0);
    ui.horizontal(|ui| {
        ui.add_space(((avail - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            super::pages::page_title(ui, tr!("quiz-title"));
            let game = !app.quiz.title.is_empty();
            dim(ui, if game { &app.quiz.title } else { tr!("quiz-pick") });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (mode, label) in [(Mode::Song, tr!("quiz-name-song")), (Mode::Lyrics, tr!("quiz-finish-lyrics"))] {
                    if chip(ui, label, app.quiz.mode == mode).clicked() && app.quiz.mode != mode {
                        app.quiz.mode = mode;
                        if game {
                            deal(app);
                        }
                    }
                }
                if game && chip(ui, tr!("quiz-other-list"), false).clicked() {
                    app.quiz.clear();
                }
            });
            if !game {
                ui.add_space(18.0);
                pick(app, ui, now);
                return;
            }
            ui.add_space(24.0);
            if app.quiz.rounds.is_empty() {
                dim(ui, if app.quiz.mode == Mode::Song { tr!("quiz-too-few") } else { tr!("quiz-no-lyrics") });
            } else if app.quiz.at >= app.quiz.rounds.len() {
                score(app, ui, now);
            } else if can_play(app) {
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

/// The library's playlists and albums, the songs played most and the charts, to tick what the
/// game is made from.
fn pick(app: &mut App, ui: &mut Ui, now: f64) {
    if app.quiz.gather.is_some() {
        gathering(app, ui, now);
        return;
    }
    if !can_play(app) {
        elsewhere(app, ui);
        ui.add_space(20.0);
    }
    if app.quiz.failed {
        dim(ui, tr!("quiz-nothing"));
        ui.add_space(10.0);
    }
    let accent = app.accent_color();
    let lists = lists(app);
    let picks = &mut app.quiz.picks;
    let mut play = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        play |= ui.add_enabled_ui(picks.any(), |ui| pill(ui, tr!("quiz-play"), Some(icon::PLAY), true).clicked()).inner;
        let all = !lists.is_empty() && lists.iter().all(|l| picks.lists.contains(&l.0));
        if !lists.is_empty() && chip(ui, tr!("quiz-all"), all).clicked() {
            picks.lists = if all { Default::default() } else { lists.iter().map(|l| l.0.clone()).collect() };
        }
    });
    ui.add_space(18.0);
    best(&app.quiz.best, app.quiz.mode, ui);
    heading(ui, tr!("quiz-more"));
    for (on, glyph, title, under) in [
        (&mut picks.mine, icon::CHART, tr!("quiz-mine"), tr!("quiz-mine-desc")),
        (&mut picks.known, icon::SPARKLES, tr!("quiz-known"), tr!("quiz-known-desc")),
    ] {
        *on ^= tick_row(ui, title, under, *on, accent, |ui, art| widgets::icon_at(ui, art.center(), glyph, 18.0, theme::text()));
    }
    ui.add_space(14.0);
    if !app.logged_in {
        dim(ui, tr!("nav-sign-in-playlists"));
    } else if let Some(lib) = &app.library {
        for (title, cards) in [(tr!("nav-playlists"), &lib.playlists), (tr!("nav-albums"), &lib.albums)] {
            if cards.is_empty() {
                continue;
            }
            let ids = || cards.iter().filter_map(|c| if let Target::Playlist(id) | Target::Album(id) = &c.target { Some(id) } else { None });
            ui.horizontal(|ui| {
                ui.set_min_height(34.0);
                ui.label(RichText::new(title).font(theme::semibold(18.0)).color(theme::text()));
                ui.add_space(6.0);
                let all = ids().all(|id| picks.lists.contains(id));
                if chip(ui, tr!("quiz-all-of"), all).clicked() {
                    for id in ids() {
                        if all {
                            picks.lists.remove(id);
                        } else {
                            picks.lists.insert(id.clone());
                        }
                    }
                }
            });
            ui.add_space(6.0);
            for c in cards {
                let (Target::Playlist(id) | Target::Album(id)) = &c.target else { continue };
                let on = picks.lists.contains(id);
                if tick_row(ui, &c.title, &c.subtitle, on, accent, |ui, art| widgets::paint_list_cover(ui, art, &c.thumbs, id, theme::thumb_radius().min(6.0), 1.0)) {
                    if on {
                        picks.lists.remove(id);
                    } else {
                        picks.lists.insert(id.clone());
                    }
                }
            }
            ui.add_space(14.0);
        }
        // The one at the top is far away by now.
        if lists.len() > 8 {
            play |= ui.add_enabled_ui(picks.any(), |ui| pill(ui, tr!("quiz-play"), Some(icon::PLAY), true).clicked()).inner;
        }
    } else {
        widgets::loader(ui);
    }
    if play {
        gather(app, now);
    }
}

/// The library's playlists and albums: id, title and whether it's an album.
fn lists(app: &App) -> Vec<(String, String, bool)> {
    let cards = app.library.iter().flat_map(|l| l.playlists.iter().chain(&l.albums));
    cards
        .filter_map(|c| match &c.target {
            Target::Playlist(id) => Some((id.clone(), c.title.clone(), false)),
            Target::Album(id) => Some((id.clone(), c.title.clone(), true)),
            _ => None,
        })
        .collect()
}

/// Ask for the songs of what's ticked.
fn gather(app: &mut App, now: f64) {
    let mut ticked: Vec<_> = lists(app).into_iter().filter(|l| app.quiz.picks.lists.contains(&l.0)).collect();
    let Picks { mine, known, .. } = app.quiz.picks;
    let mut names: Vec<String> = ticked.iter().map(|l| l.1.clone()).collect();
    if names.len() > 3 {
        names = vec![tr!("quiz-lists", count = ticked.len())];
    }
    names.extend(mine.then(|| tr!("quiz-mine").to_owned()));
    names.extend(known.then(|| tr!("quiz-known").to_owned()));
    // Others at the next game.
    fisher_yates(&mut ticked, &mut rng());
    ticked.truncate(LISTS);
    app.quiz.clear();
    app.quiz.gather = Some(Gather { title: names.join(", "), lists: ticked.iter().map(|l| l.0.clone()).collect(), mine, known, songs: Vec::new(), until: now + GATHER });
    for (id, _, album) in &ticked {
        app.visit_list(id, *album);
    }
    if mine && app.logged_in && app.history.is_none() {
        app.backend.request(Req::History);
    }
    if known && !charts_here(app) {
        app.backend.request(Req::Explore(app.preferred_artist_ids(), app.charts_country.clone()));
    }
}

fn charts_here(app: &App) -> bool {
    app.explore.as_ref().is_some_and(|e| e.asked == app.charts_country)
}

/// Take in the songs that came. All here, or some of them after a while: the game starts.
fn gathering(app: &mut App, ui: &mut Ui, now: f64) {
    let Some(mut g) = app.quiz.gather.take() else { return };
    let rng = &mut rng();
    if g.known && charts_here(app) {
        g.known = false;
        let charts = app.explore.as_ref().map(|e| (e.top.clone(), e.charts.clone()));
        let (top, cards) = charts.unwrap_or_default();
        g.add(top, rng);
        for c in cards {
            if let Target::Playlist(id) = c.target {
                app.visit_list(&id, false);
                g.lists.push(id);
            }
        }
    }
    if g.mine && let Some(mut songs) = super::recap::most_played(app, ui.ctx()) {
        // Little played in Aeri so far: what the account played last says more.
        let few = songs.len() < ROUNDS * 2 && app.logged_in;
        if !few || app.history.is_some() {
            g.mine = false;
            if few && let Some(h) = &app.history {
                songs.extend(h.tracks.iter().cloned());
            }
            g.add(songs, rng);
        }
    }
    // shortcut: a long playlist's first page only, wait for it all if the rest is missed.
    for id in std::mem::take(&mut g.lists) {
        match app.opened(&id).map(|o| &o.c.tracks).filter(|t| !t.is_empty()) {
            Some(tracks) => g.add(tracks.clone(), rng),
            None if app.lists.loading(&id) => g.lists.push(id),
            // It didn't load: the game does without it.
            None => {}
        }
    }
    if (g.mine || g.known || !g.lists.is_empty()) && now < g.until {
        app.quiz.gather = Some(g);
        widgets::loader(ui);
    } else if g.songs.is_empty() {
        app.quiz.failed = true;
    } else {
        start(app, g.title, g.songs);
        app.quiz.picked = true;
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::semibold(18.0)).color(theme::text()));
    ui.add_space(6.0);
}

/// Something to make the game from, ticked or not. Whether it was clicked.
fn tick_row(ui: &mut Ui, title: &str, under: &str, on: bool, accent: egui::Color32, art: impl FnOnce(&Ui, Rect)) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    ui.add_space(6.0);
    if !ui.is_rect_visible(rect) {
        return false;
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, title));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(if resp.hovered() || on { 0.14 } else { 0.07 }));
    if on {
        ui.painter().rect_stroke(rect, theme::corner(10.0), egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
        widgets::icon_at(ui, rect.right_center() - vec2(26.0, 0.0), icon::CHECK, 18.0, accent);
    }
    widgets::focus_ring(ui, &resp, rect, 10.0);
    let cover = Rect::from_center_size(rect.left_center() + vec2(28.0, 0.0), vec2(40.0, 40.0));
    art(ui, cover);
    let at = egui::pos2(cover.right() + 12.0, rect.center().y);
    let w = rect.right() - at.x - 52.0;
    widgets::text_at(ui, at - vec2(0.0, 19.0), title, theme::semibold(14.0), theme::text(), w);
    widgets::text_at(ui, at + vec2(0.0, 2.0), under, theme::regular(13.0), theme::text_dim(), w);
    resp.clicked()
}

fn dim(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(theme::regular(14.0)).color(theme::text_dim())).wrap());
}

/// How far along an effect of `secs` that began at `from` is, 1 once over.
fn along(ui: &Ui, now: f64, from: f64, secs: f64) -> f32 {
    let t = if theme::anim_off() { 1.0 } else { ((now - from) / theme::secs(secs)).clamp(0.0, 1.0) as f32 };
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    t
}

fn round(app: &mut App, ui: &mut Ui, now: f64) {
    let accent = app.accent_color();
    let q = &app.quiz;
    let (at, of, streak) = (q.at, q.rounds.len(), q.streak());
    let total = theme::anim(ui.ctx(), "quiz-total", q.points() as f32, 0.6).round() as u32;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("quiz-round", n = at + 1, total = of)).font(theme::semibold(16.0)).color(theme::text()));
        if streak > 1 {
            ui.label(RichText::new(tr!("quiz-streak", count = streak)).font(theme::bold(16.0)).color(accent));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(tr!("quiz-points", count = total)).font(theme::bold(20.0)).color(theme::text()));
        });
    });
    ui.add_space(6.0);
    let r = &q.rounds[at];
    // What answering now is worth beyond the least it is.
    let until = if r.picked.is_some() { q.picked_at } else { now };
    let left = 1.0 - (q.clock.map_or(0.0, |c| (until - c).max(0.0)) / FAST).min(1.0) as f32;
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(bar, 3.0, theme::glass(0.1));
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * left, 6.0)), 3.0, theme::lerp_color(RED, GREEN, left));
    if r.picked.is_none() && q.clock.is_some() && left > 0.0 {
        ui.ctx().request_repaint();
    }
    ui.add_space(12.0);
    if !r.ready {
        let id = r.song.id.clone();
        if q.asked.as_ref() != Some(&id) {
            let ask = Req::Lyrics { track: r.song.clone(), edit: app.lyric_edits.of(&id) };
            app.backend.request(ask);
            (app.quiz.asked, app.quiz.asked_at) = (Some(id), now);
        } else if q.mode == Mode::Song && now - q.asked_at > LOOKUP {
            app.quiz.rounds[at].ready = true;
        }
        widgets::loader(ui);
        return;
    }
    if clip_row(app, ui, now) && app.quiz.at == at {
        if app.quiz.mode == Mode::Lyrics {
            words(app, ui, now);
        }
        choices(&mut app.quiz, ui, now);
    }
}

/// The clip: on its way, playing, or over and there to hear again. Whether it can be answered.
fn clip_row(app: &mut App, ui: &mut Ui, now: f64) -> bool {
    let accent = app.accent_color();
    let q = &mut app.quiz;
    let r = &q.rounds[q.at];
    let sounds = app.hook_preview.sounds(&app.audio.status, &r.song.id);
    q.heard |= sounds;
    if sounds && q.clock.is_none() {
        // The missing line can't be known before the clip gets to it.
        let lead = r.clip.and_then(|c| c.gap.map(|g| g.0 - c.from)).unwrap_or(0);
        q.clock = Some(now + f64::from(lead) / 1000.0);
    }
    if r.picked.is_some() {
        let over = q.heard && !sounds;
        if verdict(q, ui, now, over) {
            app.hook_preview.again();
        }
        ui.add_space(12.0);
        return true;
    }
    let silent = !q.heard && now - *q.since.get_or_insert(now) > NO_SOUND;
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        if silent {
            dim(ui, tr!("quiz-no-sound"));
        } else if sounds {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            widgets::equalizer(ui, rect, now, true, accent);
            dim(ui, if q.mode == Mode::Song { tr!("quiz-listen") } else { tr!("quiz-what-next") });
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

/// The lyrics around the missing line, followed as they're sung, and the line itself once
/// it's answered. Between two clips they stay at that line.
fn words(app: &mut App, ui: &mut Ui, now: f64) {
    use std::hash::{Hash, Hasher};
    let accent = app.accent_color();
    let style = app.lyric_prefs.style(app.look());
    let q = &mut app.quiz;
    let r = &q.rounds[q.at];
    dim(ui, &format!("{} · {}", r.song.title, r.song.artist_line()));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let picked = r.picked.is_some();
    let (Some(lyrics), Some(clip)) = (if picked { &r.sung } else { &r.blank }, r.clip) else { return };
    let status = &app.audio.status;
    let playing = status.preview_at().filter(|_| app.hook_preview.sounds(status, &r.song.id));
    let (from, to) = clip.gap.unwrap_or((clip.from, clip.to));
    let pos = match playing {
        Some(at) => at.as_secs_f64() - status.lyric_latency().as_secs_f64(),
        None => f64::from(if picked { to - 100 } else if q.heard { from + 200 } else { clip.from }) / 1000.0,
    };
    let pos = q.sung_clock.tick(pos, playing.is_some(), now, 1.0);
    let mut key = std::collections::hash_map::DefaultHasher::new();
    (&r.song.id, picked, &app.theme_id).hash(&mut key);
    let key = key.finish();
    if q.view_key != key {
        q.view_key = key;
        q.view.reset();
    }
    let frame = super::karaoke::Frame {
        lyrics,
        key,
        roman: Vec::new(),
        trans: Vec::new(),
        roman_only: false,
        t: pos - app.lyric_prefs.offset(&r.song.id, lyrics.provider, lyrics.sync == Sync::Word),
        playing: playing.is_some(),
        now,
        rect,
        style,
        accent,
        centered: false,
        own: super::karaoke::Own { size: Some(20.0), anchor: Some(0.5), padding: Some(4.0), ink: theme::light().then_some(egui::Color32::BLACK), ..Default::default() },
        fullscreen: false,
        glass_chip: None,
        quick_scroll: false,
        // The lines around it are there to be read.
        soft: true,
        copy_menu: false,
    };
    let mut lines = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    lines.set_clip_rect(rect.intersect(ui.clip_rect()));
    if q.view.show(&mut lines, frame).animating {
        super::pace::repaint_after(ui.ctx(), std::time::Duration::from_millis(16));
    }
    // A line can't be clicked to go to it here.
    if ui.rect_contains_pointer(rect) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
    }
    ui.add_space(10.0);
}

fn choices(q: &mut Quiz, ui: &mut Ui, now: f64) {
    let keys = ui.ctx().memory(|m| m.focused().is_none());
    let pressed = |k: egui::Key| keys && ui.input(|i| i.key_pressed(k) && i.modifiers.is_none());
    let mut pick = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4].into_iter().position(pressed);
    let r = &q.rounds[q.at];
    let fx = r.picked.map_or(1.0, |_| along(ui, now, q.picked_at, 0.45));
    for (i, c) in r.choices.iter().enumerate() {
        let mark = r.picked.and_then(|p| if i == r.right { Some(true) } else if i == p { Some(false) } else { None });
        if choice(ui, i + 1, c, mark, r.picked.is_none() && q.clock.is_some(), fx, r.won()) {
            pick = Some(i);
        }
        ui.add_space(8.0);
    }
    if let Some(i) = pick {
        q.pick(i, now);
        ui.ctx().request_repaint();
    }
}

/// Whether the answer was right, what it brought, and the way on. Once the clip is `over`, it
/// can be heard again: whether that was asked for.
fn verdict(q: &mut Quiz, ui: &mut Ui, now: f64, over: bool) -> bool {
    let r = &q.rounds[q.at];
    let (won, gained) = (r.won(), r.points);
    let mut again = false;
    let mut next = ui.ctx().memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.is_none());
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        next |= pill(ui, if q.at + 1 == q.rounds.len() { tr!("quiz-score") } else { tr!("quiz-next") }, Some(icon::SKIP_FORWARD), true).clicked();
        if over {
            again = pill(ui, tr!("quiz-again"), Some(icon::REPEAT), false).clicked();
        }
        ui.add_space(8.0);
        let (text, color) = if won { (tr!("quiz-found"), GREEN) } else { (tr!("quiz-missed"), RED) };
        let said = ui.label(RichText::new(text).font(theme::bold(22.0)).color(color));
        if won {
            // The points come up beside it.
            let t = along(ui, now, q.picked_at, 0.6);
            let below = 24.0 * (1.0 - t).powi(3);
            widgets::text_at(ui, said.rect.right_top() + vec2(14.0, below), &tr!("quiz-gain", count = gained), theme::bold(22.0), theme::with_alpha(theme::text(), t), 200.0);
        }
    });
    if next {
        q.go(q.at + 1);
    }
    again
}

/// One of the round's songs or lines, `mark`ed right or wrong once answered. `fx`: how far
/// along the answer's effect is. Whether it was picked.
fn choice(ui: &mut Ui, n: usize, (text, under): &(String, String), mark: Option<bool>, open: bool, fx: f32, won: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if under.is_empty() { 46.0 } else { 58.0 }), if open { Sense::click() } else { Sense::hover() });
    let resp = widgets::named(resp, &if under.is_empty() { text.clone() } else { format!("{text}, {under}") });
    // The right one pops, the wrong one shakes.
    let rect = match mark {
        Some(true) if won => rect.expand(6.0 * (fx * std::f32::consts::PI).sin()),
        Some(false) => rect.translate(vec2(10.0 * (1.0 - fx) * (fx * 30.0).sin(), 0.0)),
        _ => rect,
    };
    let color = mark.map(|right| if right { GREEN } else { RED });
    ui.painter().rect_filled(rect, theme::corner(12.0), color.map_or(theme::glass(if open && resp.hovered() { 0.14 } else { 0.07 }), |c| theme::with_alpha(c, 0.22)));
    if color.is_some() || resp.has_focus() {
        ui.painter().rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(2.0, color.unwrap_or(theme::text())), egui::StrokeKind::Inside);
    }
    // Told apart by more than the color.
    if let Some(right) = mark {
        widgets::icon_at(ui, rect.right_center() - vec2(26.0, 0.0), if right { icon::CHECK } else { icon::X }, 20.0, if right { GREEN } else { RED });
    }
    let faded = !open && mark.is_none();
    widgets::text_at(ui, egui::pos2(rect.left() + 18.0, rect.center().y - 9.0), &n.to_string(), theme::semibold(14.0), theme::text_faint(), 20.0);
    let area = Rect::from_min_max(rect.min + vec2(44.0, if under.is_empty() { 13.0 } else { 10.0 }), rect.max - vec2(52.0, 0.0));
    widgets::text_at(ui, area.min, text, theme::semibold(15.0), if faded { theme::text_dim() } else { theme::text() }, area.width());
    if !under.is_empty() {
        widgets::text_at(ui, area.min + vec2(0.0, 21.0), under, theme::regular(13.0), theme::text_dim(), area.width());
    }
    resp.clicked()
}

/// The best games of the mode picked.
fn best(best: &[Best], mode: Mode, ui: &mut Ui) {
    if !best.iter().any(|b| b.mode == mode) {
        return;
    }
    heading(ui, tr!("quiz-best"));
    for b in best.iter().filter(|b| b.mode == mode) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("quiz-points", count = b.points)).font(theme::semibold(14.0)).color(theme::text()));
            let day = super::recap_cards::date(b.day);
            let about = format!("{} · {day} · {}", tr!("quiz-result", count = b.won, total = b.of), b.title);
            ui.add(egui::Label::new(RichText::new(about).font(theme::regular(13.0)).color(theme::text_dim())).truncate());
        });
    }
    ui.add_space(18.0);
}

fn score(app: &mut App, ui: &mut Ui, now: f64) {
    if app.quiz.record.is_none() {
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        app.quiz.finish(crate::recap::today(now_ms, crate::ytmapi::utc_offset_minutes()));
    }
    let won = app.quiz.rounds.iter().filter(|r| r.won()).count();
    let total = theme::anim(ui.ctx(), "quiz-total", app.quiz.points() as f32, 0.8).round() as u32;
    ui.label(RichText::new(tr!("quiz-points", count = total)).font(theme::bold(34.0)).color(app.accent_color()));
    dim(ui, &tr!("quiz-result", count = won, total = app.quiz.rounds.len()));
    if app.quiz.record == Some(true) {
        ui.add_space(4.0);
        ui.label(RichText::new(tr!("quiz-record")).font(theme::bold(20.0)).color(GREEN));
    }
    ui.add_space(16.0);
    if pill(ui, tr!("quiz-replay"), Some(icon::REPEAT), true).clicked() {
        if app.quiz.picked {
            gather(app, now);
        } else {
            deal(app);
        }
        return;
    }
    ui.add_space(20.0);
    best(&app.quiz.best, app.quiz.mode, ui);
    let rows = super::pages::Rows::new(app, now);
    let songs: Vec<Track> = app.quiz.rounds.iter().map(|r| r.song.clone()).collect();
    let marks: Vec<bool> = app.quiz.rounds.iter().map(Round::won).collect();
    let dur_w = widgets::list_dur_w(&songs);
    for (i, t) in songs.iter().enumerate() {
        ui.push_id(i, |ui| {
            let o = widgets::RowOpts { dur_w, ..rows.opts(&app.liked, t, None, false) };
            let resp = ui
                .horizontal(|ui| {
                    let (rect, mark) = ui.allocate_exact_size(vec2(26.0, 56.0), Sense::hover());
                    let (glyph, color, what) = if marks[i] { (icon::CHECK, GREEN, tr!("quiz-found")) } else { (icon::X, RED, tr!("quiz-missed")) };
                    mark.on_hover_text(what);
                    widgets::icon_at(ui, rect.center(), glyph, 20.0, color);
                    widgets::track_row(ui, t, &o, &mut app.actions)
                })
                .inner;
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

    /// Lines sung three seconds each.
    fn lines(text: &str) -> Vec<Timed> {
        let line = |(i, l): (usize, &str)| Timed { line: i, text: l.to_owned(), key: key(l), start: i as i32 * 3000, end: (i as i32 + 1) * 3000 };
        text.lines().enumerate().filter(|(_, l)| !l.is_empty()).map(line).collect()
    }

    #[test]
    fn a_long_list_gives_some_of_its_songs_and_a_short_one_all() {
        let mut g = Gather { title: String::new(), lists: Vec::new(), mine: false, known: false, songs: Vec::new(), until: 0.0 };
        let long: Vec<String> = (0..EACH * 2).map(|i| format!("Hit {i}")).collect();
        g.add(songs(&long.iter().map(String::as_str).collect::<Vec<_>>()), &mut Rng::new(1));
        g.add(songs(&["a", "b", "c"]), &mut Rng::new(1));
        assert_eq!(g.songs.len(), EACH + 3);
        assert_eq!(g.songs.iter().map(|t| &t.id).collect::<HashSet<_>>().len(), EACH + 3);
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

    const SONG: &str = "Paper boats on the kitchen floor\nNobody's home on the second floor\nCount the lamps along the bay\nWave at the lighthouse\nThe lighthouse waves back\nOh\nCount the lamps, along the bay!\nTell the harbor I'm okay\nSalt on the window, sand in the hall\nNobody hears the lighthouse call";

    #[test]
    fn the_missing_line_is_silent_and_nowhere_to_be_read() {
        for seed in 1..300 {
            let mut r = Round::new(&Track { title: "Lighthouse".to_owned(), ..Default::default() });
            let all = lines(SONG);
            assert!(missing_line(&mut r, &all, &mut Rng::new(seed)));
            let answer = &r.choices[r.right].0;
            // Not the title's, nor one too short, nor one shown.
            assert!(!key(answer).contains("lighthouse") && answer != "Oh", "{answer}");
            let (first, gap, last) = r.lines.unwrap();
            assert!(first < gap && gap < last);
            assert!(all[first..=last].iter().filter(|l| l.line != gap).all(|l| r.choices.iter().all(|c| l.key != key(&c.0))));
            assert_eq!(r.choices.iter().map(|c| key(&c.0)).collect::<HashSet<_>>().len(), CHOICES);
            let (clip, reveal) = (r.clip.unwrap(), r.reveal.unwrap());
            let (from, to) = clip.gap.unwrap();
            let sung = all.iter().find(|l| l.text == *answer && l.end as u32 == to).unwrap();
            assert!(from <= sung.start as u32 && clip.from < from && to < clip.to);
            // Heard once it's answered.
            assert!(reveal.gap.is_none() && reveal.from < from && to < reveal.to);
        }
    }

    #[test]
    fn a_clip_to_name_does_not_sing_the_title() {
        let song = lines("Lighthouse, lighthouse\nOne two three\nFour five six\nSeven eight nine\nTen eleven\nTwelve and on\nAnd on again\nLighthouse");
        for seed in 1..100 {
            let clip = untitled(&song, "Lighthouse (feat. Someone)", &mut Rng::new(seed)).unwrap();
            assert!(clip.from >= 2700 && clip.to <= 21_000, "{clip:?}");
        }
        // Sung all along, or never: the hook.
        assert_eq!(untitled(&lines("Go go go\nGo on now\nLet's go\nGo"), "Go", &mut Rng::new(1)), None);
        assert_eq!(untitled(&song, "Elsewhere", &mut Rng::new(1)), None);
        // A short title inside another word doesn't count.
        assert!(!names(&lines("Some time")[0], "Me"));
        assert!(names(&lines("Follow me!")[0], "Me"));
    }

    #[test]
    fn sooner_and_in_a_row_is_worth_more() {
        assert_eq!((points(0.0, 0), points(5.0, 0), points(60.0, 0)), (1000, 750, 500));
        let mut q = Quiz { rounds: song_rounds(&songs(&["A", "B", "C", "D", "E"]), &mut Rng::new(1)), ..Default::default() };
        for (at, wrong) in [(0, false), (1, false), (2, true), (3, false)] {
            q.go(at);
            q.pick(0, 99.0);
            assert_eq!(q.rounds[at].picked, None, "answered before a sound");
            q.clock = Some(100.0);
            let right = q.rounds[at].right;
            q.pick(if wrong { (right + 1) % CHOICES } else { right }, 105.0);
            // A second answer doesn't count.
            q.pick(right, 105.0);
        }
        assert_eq!(q.rounds.iter().map(|r| r.points).collect::<Vec<_>>(), [750, 850, 0, 750, 0]);
        assert_eq!((q.points(), q.streak()), (2350, 1));
    }

    #[test]
    fn the_best_games_are_kept_for_each_mode() {
        let mut q = Quiz::default();
        let mut play = |points: u32, mode: Mode| {
            q.mode = mode;
            q.rounds = vec![Round { points, picked: Some(0), ..Round::new(&Track::default()) }];
            q.finish(20_000);
            // Leaving the game doesn't lose them.
            let record = q.record;
            q.clear();
            (record.unwrap(), q.best.iter().filter(|b| b.mode == mode).map(|b| b.points).collect::<Vec<_>>(), q.best.len(), serde_json::to_string(&q.best).unwrap())
        };
        assert!(!play(0, Mode::Song).0);
        assert!(play(500, Mode::Song).0);
        assert!(play(400, Mode::Lyrics).0);
        // As good isn't better.
        assert!(!play(500, Mode::Song).0);
        for p in [100, 200, 300, 900] {
            play(p, Mode::Song);
        }
        let (_, best, all, json) = play(150, Mode::Song);
        assert_eq!((best, all), (vec![900, 500, 500, 300, 200], 6));
        assert_eq!(Quiz::saved(Some(json)).best.len(), 6);
        assert!(Quiz::saved(Some("?".to_owned())).best.is_empty() && Quiz::saved(None).best.is_empty());
    }

    #[test]
    fn a_song_without_enough_lyrics_makes_way_for_another() {
        let list = songs(&["A", "B", "C"]);
        let mut q = Quiz { mode: Mode::Lyrics, rounds: vec![Round::new(&list[0]), Round::new(&list[1])], spare: vec![list[2].clone()], asked: Some("A".to_owned()), ..Default::default() };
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
