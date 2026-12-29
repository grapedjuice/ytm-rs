//! What a launch asks the theme site, once: which installed themes have a newer version
//! there, offered in one dialog and then on their cards in Settings › Themes, and any theme
//! in use that came with the app before and has to be fetched now.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::Duration;

use egui::{Color32, RichText, Ui, vec2};

use super::dialogs::dialog_buttons_or;
use super::theme_store::{Event, Failure, id_in};
use super::{App, Dialog, dev_var, widgets};
use crate::preset::{self, Preset};
use crate::theme;
use crate::themes_site::{self, FetchError, Version};

/// How long after the launch the versions are asked for (app time, s).
const CHECK_AT: f64 = 5.0;
/// A theme's name in the dialog and the toasts is cut to this.
const MAX_NAME: usize = 60;

/// A newer version of an installed theme.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Update {
    slug: String,
    /// The installed theme's name.
    name: String,
    version: u64,
    /// What's new in it, if its maker said.
    changelog: String,
}

/// Whether the site may be asked for something nobody clicked on: a test run in the
/// background asks only a copy of the site's.
pub(super) fn may_ask_unasked() -> bool {
    themes_site::base().is_some() && (dev_var("YTM_BACKGROUND").is_none() || dev_var("YTM_THEMES_URL").is_some())
}

/// Whom a theme is by, as the site has it with a version.
fn maker(p: &Preset) -> Option<&str> {
    p.creators.first().map(String::as_str)
}

/// The installed themes that have a newer version among `versions`. One by someone else is
/// another theme that has taken the name since: not offered.
fn newer(installed: &[&Preset], versions: &[Version]) -> Vec<Update> {
    let update = |p: &&Preset| {
        let have = themes_site::version_of(&p.source, &p.id)?;
        let v = versions.iter().find(|v| v.slug == p.id && v.version > have && maker(p) == Some(v.by.as_str()))?;
        Some(Update { slug: p.id.clone(), name: themes_site::shown(&p.name, MAX_NAME), version: v.version, changelog: v.changelog.clone() })
    };
    installed.iter().filter_map(update).collect()
}

/// Puts the file `json` in the place of the installed theme `update` is for, if it is that
/// version of it. Otherwise the one installed stays as it was.
fn replace(dir: &Path, update: &Update, json: &str) -> Result<&'static Preset, Failure> {
    #[derive(serde::Deserialize)]
    struct File {
        id: String,
        creators: Vec<String>,
        source: String,
    }
    let ours = |f: &File| f.id == update.slug && themes_site::version_of(&f.source, &f.id).is_some_and(|v| v >= update.version) && f.creators.first().map(String::as_str) == preset::find(&f.id).and_then(maker);
    if !serde_json::from_str::<File>(json).is_ok_and(|f| ours(&f)) {
        log::warn!("themes: the file for {} is not version {} of it", update.slug, update.version);
        return Err(Failure::Invalid);
    }
    preset::install(dir, json).map_err(|e| {
        log::warn!("themes: {} not updated: {e:?}", update.slug);
        Failure::of(&e).unwrap_or(Failure::Invalid)
    })
}

/// The themes in use that came with the app before, and aren't here.
fn missing(theme: &str, look: Option<&str>) -> Vec<String> {
    let mut ids: Vec<String> = [Some(theme), look].into_iter().flatten().filter(|id| preset::is_retired(id) && !preset::is_installed(id)).map(str::to_owned).collect();
    ids.dedup();
    ids
}

/// Installs the theme `slug` fetched for a launch, unless it's no longer the one in use: a
/// theme picked while it was on its way stays.
fn restore(dir: &Path, slug: &str, json: &str, theme: &str, look: Option<&str>) -> Option<&'static Preset> {
    if theme != slug && look != Some(slug) {
        return None;
    }
    if id_in(json).as_deref() != Some(slug) {
        log::warn!("themes: the file for {slug} is not that theme's");
        return None;
    }
    preset::install(dir, json).inspect_err(|e| log::warn!("themes: {slug} not installed: {e:?}")).ok()
}

#[derive(Default)]
pub(super) struct Updates {
    /// What a launch asks for has been.
    restored: bool,
    checked: bool,
    /// The newer versions known of, until they're installed.
    found: Vec<Update>,
    /// The launch's question is still to be asked.
    ask: bool,
    /// The version each theme was last asked about, which isn't asked about again.
    seen: BTreeMap<String, u64>,
    /// Being downloaded, and how the ones done since went: told once none is left.
    updating: HashSet<String>,
    updated: Vec<String>,
    failed: Vec<(String, Failure)>,
}

impl Updates {
    /// With what was saved (`seen_text`), for the themes still installed.
    pub(super) fn load(saved: Option<String>) -> Self {
        let mut seen: BTreeMap<String, u64> = saved.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        seen.retain(|id, _| preset::is_installed(id));
        Self { seen, ..Self::default() }
    }

    pub(super) fn seen_text(&self) -> String {
        serde_json::to_string(&self.seen).unwrap_or_default()
    }

    /// The versions out there now, for a question about the new ones.
    fn heard(&mut self, found: Vec<Update>) {
        self.found = found;
        self.ask = true;
    }

    fn unseen(&self) -> impl Iterator<Item = &Update> {
        self.found.iter().filter(|u| self.seen.get(&u.slug).is_none_or(|v| u.version > *v))
    }

    pub(super) fn waits(&self) -> bool {
        self.ask && self.unseen().next().is_some()
    }

    /// The launch's one question, about every theme not asked about yet, unless something
    /// else is `open`: it waits for that.
    pub(super) fn next_question(&mut self, open: bool) -> Option<Dialog> {
        if open {
            return None;
        }
        let asked: Vec<Update> = self.unseen().cloned().collect();
        self.ask = false;
        (!asked.is_empty()).then_some(Dialog::ThemeUpdates(asked))
    }

    /// The question about `asked` was closed, whatever the answer.
    pub(super) fn saw(&mut self, asked: &[Update]) {
        for u in asked.iter().filter(|u| preset::is_installed(&u.slug)) {
            self.seen.insert(u.slug.clone(), u.version);
        }
    }

    /// Whether the installed theme `id` has a newer version to be had.
    pub(super) fn offered(&self, id: &str) -> bool {
        self.found.iter().any(|u| u.slug == id) && !self.updating.contains(id)
    }

    /// The installed themes changed: what's no longer newer than them isn't offered.
    pub(super) fn installed_changed(&mut self) {
        let have = |id: &str| preset::find(id).and_then(|p| themes_site::version_of(&p.source, id));
        self.found.retain(|u| have(&u.slug).is_some_and(|v| v < u.version));
        self.seen.retain(|id, _| preset::is_installed(id));
    }

    /// What to say of the updates, once the last of them is done.
    fn outcome(&mut self) -> Option<String> {
        if !self.updating.is_empty() {
            return None;
        }
        let (updated, failed) = (std::mem::take(&mut self.updated), std::mem::take(&mut self.failed));
        match (failed.as_slice(), updated.as_slice()) {
            ([], []) => None,
            ([], [name]) => Some(crate::tr!("themes-updated", name = name.as_str())),
            ([], names) => Some(crate::tr!("themes-updated-several", count = names.len())),
            // The ones that worked say nothing beside one that didn't.
            ([(name, why)], _) => Some(crate::tr!("themes-update-failed", name = name.as_str(), reason = why.say())),
            ([(_, why), ..], _) => Some(crate::tr!("themes-update-failed-several", count = failed.len(), reason = why.say())),
        }
    }
}

impl App {
    /// Every frame: what a launch asks the theme site, when it's time. Nothing is said of it
    /// when there's no answer: the next launch asks again.
    pub(super) fn tick_themes(&mut self, ctx: &egui::Context, now: f64) {
        if self.themes.updates.checked {
            return;
        }
        if !may_ask_unasked() {
            self.themes.updates.checked = true;
            return;
        }
        if !std::mem::replace(&mut self.themes.updates.restored, true) {
            for slug in missing(&self.theme_id, self.lyric_prefs.look.as_deref()) {
                log::info!("themes: {slug} no longer comes with the app, fetching it");
                let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
                self.backend.spawn(async move {
                    let file = themes_site::download(&slug, true).await;
                    let _ = tx.send(Event::Restored { slug, file });
                    backend.wake();
                });
            }
        }
        if now < CHECK_AT {
            ctx.request_repaint_after(Duration::from_secs_f64(CHECK_AT - now + 0.1));
            return;
        }
        self.themes.updates.checked = true;
        if !preset::installed().iter().any(|p| themes_site::version_of(&p.source, &p.id).is_some()) {
            return;
        }
        let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
        self.backend.spawn(async move {
            if let Ok(versions) = themes_site::versions().await {
                let _ = tx.send(Event::Versions(versions));
                backend.wake();
            }
        });
    }

    pub(super) fn theme_versions(&mut self, versions: &[Version]) {
        let found = newer(&preset::installed(), versions);
        log::info!("themes: {} of the installed ones have an update", found.len());
        self.themes.updates.heard(found);
    }

    /// A theme that came with the app before arrived. No theme is changed to here: it's the
    /// saved one still, which is drawn from now on.
    pub(super) fn theme_restored(&mut self, slug: &str, file: Result<String, FetchError>) {
        let json = match file {
            Ok(json) => json,
            Err(e) => return log::warn!("themes: {slug} not fetched: {e:?}"),
        };
        if restore(&self.themes_dir(), slug, &json, &self.theme_id, self.lyric_prefs.look.as_deref()).is_some() {
            log::info!("themes: {slug} is back");
            self.theme_replaced(slug);
            self.ask_picture(slug);
        }
    }

    /// Asks for the picture of a theme that's here now, is a newer version of itself, or has
    /// none noted: the list has only the most downloaded ones'. With no answer, one noted
    /// before stays.
    pub(super) fn ask_picture(&mut self, slug: &str) {
        self.themes.pictures_asked.insert(slug.to_owned());
        let (slug, tx, backend) = (slug.to_owned(), self.themes.tx.clone(), self.backend.clone());
        self.backend.spawn(async move {
            if let Some(image) = themes_site::picture(&slug).await {
                let _ = tx.send(Event::Picture { slug, image });
                backend.wake();
            }
        });
    }

    /// Downloads the newer versions of the themes `slugs`, one after another.
    pub(super) fn update_themes(&mut self, slugs: impl IntoIterator<Item = String>) {
        let updates = &mut self.themes.updates;
        let slugs: Vec<String> = slugs.into_iter().filter(|id| updates.offered(id)).collect();
        if slugs.is_empty() {
            return;
        }
        updates.updating.extend(slugs.iter().cloned());
        let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
        self.backend.spawn(async move {
            for slug in slugs {
                let file = themes_site::download(&slug, true).await;
                let _ = tx.send(Event::Updated { slug, file });
                backend.wake();
            }
        });
    }

    /// A newer version arrived: it takes the old one's place, in use or not.
    pub(super) fn theme_updated(&mut self, slug: &str, file: Result<String, FetchError>) {
        self.themes.updates.updating.remove(slug);
        // Not one removed, or installed again, meanwhile.
        if let Some(update) = self.themes.updates.found.iter().find(|u| u.slug == slug).cloned() {
            match file.map_err(Failure::from).and_then(|json| replace(&self.themes_dir(), &update, &json)) {
                Ok(p) => {
                    log::info!("themes: {slug} updated to version {}", update.version);
                    self.themes.updates.updated.push(themes_site::shown(&p.name, MAX_NAME));
                    self.theme_replaced(slug);
                    self.ask_picture(slug);
                }
                Err(why) => {
                    log::warn!("themes: {slug} not updated: {why:?}");
                    self.themes.updates.failed.push((update.name, why));
                }
            }
        }
        if let Some(said) = self.themes.updates.outcome() {
            self.toast(said);
        }
    }

    /// The question's text and buttons, under its heading; true once it's answered.
    pub(super) fn theme_updates_dialog(&mut self, ui: &mut Ui, asked: &[Update], accent: Color32) -> bool {
        let dim = |ui: &mut Ui, text: &str| ui.add(egui::Label::new(RichText::new(text).font(theme::regular(14.0)).color(theme::text_dim())).wrap());
        let later = crate::tr!("dialog-theme-updates-later");
        if let [u] = asked {
            dim(ui, crate::tr!("dialog-theme-update-body"));
            if !u.changelog.is_empty() {
                ui.add_space(12.0);
                dim(ui, &crate::tr!("dialog-theme-update-changelog", text = u.changelog.as_str()));
            }
            ui.add_space(22.0);
            let (ok, _, cancel) = dialog_buttons_or(ui, crate::tr!("dialog-theme-update"), None, later, true, accent);
            if ok {
                self.update_themes([u.slug.clone()]);
            }
            return ok || cancel;
        }
        let mut picked = None;
        let tall = (ui.ctx().content_rect().height() - 260.0).clamp(120.0, 340.0);
        egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).auto_shrink([false, true]).show(ui, |ui| {
            for (i, u) in asked.iter().enumerate() {
                if i > 0 {
                    ui.add_space(14.0);
                }
                ui.push_id(&u.slug, |ui| {
                    ui.horizontal(|ui| {
                        let button = widgets::pill_width(ui, crate::tr!("dialog-theme-update"), None);
                        ui.allocate_ui_with_layout(vec2((ui.available_width() - button - 28.0).max(60.0), 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(RichText::new(&u.name).font(theme::semibold(14.5)).color(theme::text())).wrap());
                            if !u.changelog.is_empty() {
                                ui.add_space(3.0);
                                ui.add(egui::Label::new(RichText::new(&u.changelog).font(theme::regular(13.0)).color(theme::text_dim())).wrap());
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(14.0);
                            let updates = &self.themes.updates;
                            if updates.offered(&u.slug) {
                                if widgets::pill(ui, crate::tr!("dialog-theme-update"), None, false).clicked() {
                                    picked = Some(u.slug.clone());
                                }
                            } else {
                                let text = if updates.updating.contains(&u.slug) { crate::tr!("dialog-theme-updating") } else { crate::tr!("dialog-theme-updated") };
                                ui.label(RichText::new(text).font(theme::regular(13.0)).color(theme::text_faint()));
                            }
                        });
                    });
                });
            }
        });
        if let Some(slug) = picked {
            self.update_themes([slug]);
        }
        ui.add_space(22.0);
        let (all, _, cancel) = dialog_buttons_or(ui, crate::tr!("dialog-theme-update-all"), None, later, true, accent);
        if all {
            self.update_themes(asked.iter().map(|u| u.slug.clone()));
        }
        // Updated one by one, there's nothing left to ask once the last is.
        all || cancel || asked.iter().all(|u| !self.themes.updates.found.iter().any(|f| f.slug == u.slug))
    }
}

/// The question's heading.
pub(super) fn updates_heading(asked: &[Update]) -> String {
    match asked {
        [u] => crate::tr!("dialog-theme-update-title", name = u.name.as_str()),
        _ => crate::tr!("dialog-theme-updates-title").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A theme's file as the site hands it out.
    fn file(id: &str, name: &str, by: &str, version: u64) -> String {
        serde_json::json!({ "id": id, "name": name, "creators": [by], "source": format!("Aeri themes: https://themes.example/theme/{id} v{version}") }).to_string()
    }

    fn out(slug: &str, version: u64, by: &str) -> Version {
        Version { slug: slug.into(), version, by: by.into(), changelog: "New glow".into() }
    }

    fn update(slug: &str, version: u64) -> Update {
        Update { slug: slug.into(), name: slug.into(), version, changelog: String::new() }
    }

    fn dir(test: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ytm-theme-updates-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_later_version_by_the_same_maker_is_an_update() {
        let theme = |source: &str, creators: &[&str]| Preset { id: "annie".into(), name: "Annie".into(), source: source.into(), creators: creators.iter().map(|c| (*c).to_owned()).collect(), ..Preset::default() };
        let v2 = "Aeri themes: https://themes.example/theme/annie v2";
        let found = |p: &Preset, v: Version| newer(&[p], &[out("other", 9, "someone"), v]);
        let mine = theme(v2, &["someone", "else"]);
        assert_eq!(found(&mine, out("annie", 3, "someone")), [Update { slug: "annie".into(), name: "Annie".into(), version: 3, changelog: "New glow".into() }]);
        // The same version, an earlier one, and the name in someone else's hands.
        for v in [out("annie", 2, "someone"), out("annie", 1, "someone"), out("annie", 3, "else"), out("annie", 3, "")] {
            assert!(found(&mine, v.clone()).is_empty(), "{v:?}");
        }
        // Not from the site, another theme's page, or by nobody.
        for p in [theme("Mine", &["someone"]), theme("Aeri themes: https://themes.example/theme/anna v2", &["someone"]), theme(v2, &[])] {
            assert!(found(&p, out("annie", 3, "someone")).is_empty(), "{}", p.source);
        }
    }

    /// The launch asks once about each version: closed, it's asked about again only when a
    /// later one is out, and is on offer all the while.
    #[test]
    fn a_version_turned_down_is_not_asked_about_again() {
        let (id, dir) = ("test-updates-seen", dir("seen"));
        preset::install(&dir, &file(id, "Seen", "someone", 1)).unwrap();
        let asked = |updates: &mut Updates, version| {
            updates.heard(vec![update(id, version)]);
            let waits = updates.waits();
            // Under the window about an update of the app, say: still to be asked after it.
            assert!(updates.next_question(true).is_none());
            assert_eq!(updates.waits(), waits);
            let question = updates.next_question(false);
            assert_eq!(waits, question.is_some());
            assert!(!updates.waits(), "asked twice in one launch");
            question.map(|q| match q {
                Dialog::ThemeUpdates(asked) => asked,
                _ => panic!("another question"),
            })
        };
        let mut updates = Updates::load(None);
        let shown = asked(&mut updates, 2).unwrap();
        updates.saw(&shown);
        let mut next = Updates::load(Some(updates.seen_text()));
        assert_eq!(asked(&mut next, 2), None);
        assert!(next.offered(id));
        assert_eq!(asked(&mut next, 3), Some(vec![update(id, 3)]));
        // Forgotten with the theme, and unreadable is nothing.
        assert!(preset::remove(&dir, id));
        next.installed_changed();
        assert!(next.seen.is_empty() && !next.offered(id));
        assert!(Updates::load(Some(updates.seen_text())).seen.is_empty());
        assert!(Updates::load(Some("not json".into())).seen.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An update is the same theme with a new file: nothing else about which is in use.
    #[test]
    fn an_update_replaces_the_theme_and_nothing_else() {
        let (id, dir) = ("test-updates-replace", dir("replace"));
        preset::install(&dir, &file(id, "Old", "someone", 1)).unwrap();
        let before = preset::active().id.clone();
        let p = replace(&dir, &update(id, 2), &file(id, "New", "someone", 2)).unwrap();
        assert_eq!((p.name.as_str(), preset::get(id).name.as_str()), ("New", "New"));
        assert!(before != id && preset::active().id != id);
        let mut updates = Updates { found: vec![update(id, 2), update(id, 3)], ..Updates::default() };
        updates.installed_changed();
        assert_eq!(updates.found, [update(id, 3)]);
        assert!(preset::remove(&dir, id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_update_keeps_the_old_theme() {
        let (id, dir) = ("test-updates-failed", dir("failed"));
        let old = file(id, "Old", "someone", 2);
        preset::install(&dir, &old).unwrap();
        let mut newer_format: serde_json::Value = serde_json::from_str(&file(id, "New", "someone", 3)).unwrap();
        newer_format["from_the_future"] = 1.into();
        let mut large: serde_json::Value = serde_json::from_str(&file(id, "New", "someone", 3)).unwrap();
        large["blurb"] = "a".repeat(preset::MAX_THEME_BYTES).into();
        for (json, why) in [
            (newer_format.to_string(), Failure::Newer),
            (large.to_string(), Failure::Invalid),
            ("<html>".to_owned(), Failure::Invalid),
            (file("test-updates-other", "New", "someone", 3), Failure::Invalid),
            (file(id, "New", "someone else", 3), Failure::Invalid),
            (file(id, "New", "someone", 2), Failure::Invalid),
        ] {
            assert_eq!(replace(&dir, &update(id, 3), &json).err(), Some(why));
            assert_eq!(preset::get(id).name, "Old");
            assert_eq!(std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap(), old);
        }
        assert!(!preset::is_installed("test-updates-other"));
        assert!(preset::remove(&dir, id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn updates_are_told_of_once_the_last_is_done() {
        let mut updates = Updates { updating: HashSet::from(["b".to_owned()]), updated: vec!["Annie".into()], ..Updates::default() };
        assert_eq!(updates.outcome(), None);
        updates.updating.clear();
        assert!(updates.outcome().unwrap().contains("Annie"));
        assert_eq!(updates.outcome(), None);
        // One that failed isn't lost behind one that didn't.
        updates.updated = vec!["Annie".into()];
        updates.failed = vec![("Burn".into(), Failure::Newer)];
        let said = updates.outcome().unwrap();
        assert!(said.contains("Burn") && said.contains(Failure::Newer.say()), "{said}");
    }

    /// Only themes the app came with are fetched unasked, and only while they're the ones in
    /// use: one picked before they arrive stays.
    #[test]
    fn a_theme_the_app_came_with_comes_back_unless_another_was_picked() {
        let dir = dir("restore");
        assert_eq!(missing("burn", Some("sustain")), ["burn", "sustain"]);
        assert_eq!(missing("burn", Some("burn")), ["burn"]);
        assert_eq!(missing("classic", Some("sustain")), ["sustain"]);
        assert!(missing("aeri", None).is_empty() && missing("midnight-drive", Some("gone")).is_empty());

        let json = file("burn", "Burn", "someone", 1);
        assert!(restore(&dir, "burn", &json, "classic", Some("sustain")).is_none());
        assert!(restore(&dir, "burn", &file("sustain", "Sustain", "someone", 1), "burn", None).is_none());
        assert!(restore(&dir, "burn", "<html>", "burn", None).is_none());
        assert!(!dir.exists() && !preset::is_installed("burn"));
        // For the lyrics alone too.
        assert!(restore(&dir, "burn", &json, "classic", Some("burn")).is_some());
        assert!(preset::remove(&dir, "burn"));
        assert!(restore(&dir, "burn", &json, "burn", None).is_some());
        assert!(missing("burn", Some("burn")).is_empty());
        assert!(preset::remove(&dir, "burn"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
