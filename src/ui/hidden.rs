//! Songs and artists hidden from their menus (Hide song, Hide artist): playback skips
//! their songs, and autoplay, radio and Smart shuffle don't add them to the queue.
//! Matched by id, never by name, so another artist of the same name isn't caught.

use std::collections::{BTreeMap, HashSet};

use crate::model::{Link, Track};

/// The channel ids one artist goes by. YouTube has two for most: their music's, which songs
/// link to, and their official channel's, which their page may be opened by and subscribes to.
pub fn artist_ids(page: &str, name: &str, channel: Option<&str>, top: &[Track]) -> Vec<String> {
    let songs = top.iter().flat_map(|t| &t.artists).filter(|l| l.name == name).filter_map(|l| l.id.as_deref());
    let mut ids: Vec<String> = Vec::new();
    for id in [page].into_iter().chain(channel).chain(songs) {
        if !ids.iter().any(|i| i == id) {
            ids.push(id.to_owned());
        }
    }
    ids
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hidden {
    /// Song ids. Saved as before artists could be hidden (`hidden_tracks`), so an older
    /// version still reads them.
    pub songs: HashSet<String>,
    /// A hidden song's title, by its id, for the list in Settings. Songs hidden before
    /// titles were kept have none.
    pub titles: BTreeMap<String, String>,
    /// Artist channel ids, each with the artist's name for the list in Settings, and which
    /// of the ids hidden together (see `artist_ids`) stands for them all.
    pub artists: BTreeMap<String, (String, String)>,
}

impl Hidden {
    /// From the saved `hidden_tracks`, `hidden_song_titles` and `hidden_artists`; what
    /// doesn't read is left empty.
    pub fn load(songs: Option<String>, titles: Option<String>, artists: Option<String>) -> Self {
        fn read<T: serde::de::DeserializeOwned + Default>(json: Option<String>) -> T {
            json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
        }
        Self { songs: read(songs), titles: read(titles), artists: read(artists) }
    }

    /// The JSON saved under `hidden_tracks`, `hidden_song_titles` and `hidden_artists`.
    pub fn saved(&self) -> [String; 3] {
        let json = |v: serde_json::Result<String>| v.unwrap_or_default();
        [json(serde_json::to_string(&self.songs)), json(serde_json::to_string(&self.titles)), json(serde_json::to_string(&self.artists))]
    }

    /// Whether `t` is skipped: hidden itself, or by any of its artists.
    pub fn hides(&self, t: &Track) -> bool {
        self.songs.contains(&t.id) || self.by_artist(t)
    }

    /// Whether `t` is by a hidden artist: lists leave it out too. (A song hidden itself
    /// stays in them, to be unhidden from its menu.)
    pub fn by_artist(&self, t: &Track) -> bool {
        !self.artists.is_empty() && t.artists.iter().any(|a| a.id.as_deref().is_some_and(|id| self.artist(id)))
    }

    pub fn song(&self, id: &str) -> bool {
        self.songs.contains(id)
    }

    pub fn artist(&self, id: &str) -> bool {
        self.artists.contains_key(id)
    }

    pub fn set_song(&mut self, t: &Track, hide: bool) {
        if hide {
            self.songs.insert(t.id.clone());
            self.titles.insert(t.id.clone(), t.title.clone());
        } else {
            self.unhide_song(&t.id);
        }
    }

    pub fn unhide_song(&mut self, id: &str) {
        self.songs.remove(id);
        self.titles.remove(id);
    }

    /// Whether a list is a hidden artist's own, asked for as such: it's `by` one, or every
    /// song in it is by the same one. Their songs are listed and played there.
    pub fn owns<'a>(&self, by: &[Link], mut tracks: impl Iterator<Item = &'a Track>) -> bool {
        if self.artists.is_empty() {
            return false;
        }
        if by.iter().any(|a| a.id.as_deref().is_some_and(|id| self.artist(id))) {
            return true;
        }
        // The hidden artists on every song so far, by the id that stands for each.
        let mains = |t: &'a Track| t.artists.iter().filter_map(|a| Some(self.artists.get(a.id.as_deref()?)?.1.as_str()));
        let Some(first) = tracks.next() else { return false };
        let mut shared: Vec<&str> = mains(first).collect();
        !shared.is_empty()
            && tracks.all(|t| {
                shared.retain(|main| mains(t).any(|m| m == *main));
                !shared.is_empty()
            })
    }

    /// Hide an artist by all of `ids`; or unhide them. Either way any id hidden with one of
    /// those goes along, so the artist stays one in the list in Settings.
    pub fn set_artist(&mut self, ids: &[String], name: &str, hide: bool) {
        let mains: HashSet<String> = ids.iter().filter_map(|id| Some(self.artists.get(id)?.1.clone())).collect();
        if hide {
            self.artists.values_mut().filter(|(_, main)| mains.contains(main)).for_each(|(_, main)| main.clone_from(&ids[0]));
            self.artists.extend(ids.iter().map(|id| (id.clone(), (name.to_owned(), ids[0].clone()))));
        } else {
            self.artists.retain(|_, (_, main)| !mains.contains(main));
        }
    }

    /// Each hidden artist once: an id, and the name. (By any id whose main one isn't here: a
    /// paired phone may have sent them apart.)
    pub fn artist_list(&self) -> Vec<(&String, &str)> {
        self.artists.iter().filter(|(id, (_, main))| *id == main || !self.artists.contains_key(main)).map(|(id, (name, _))| (id, name.as_str())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Hidden, artist_ids};
    use crate::model::{Link, Track};

    fn track(id: &str, artists: &[(&str, Option<&str>)]) -> Track {
        Track { id: id.into(), title: format!("Song {id}"), artists: artists.iter().map(|(name, id)| Link { name: (*name).into(), id: id.map(Into::into) }).collect(), ..Default::default() }
    }

    #[test]
    fn hides_a_song_by_its_id_or_by_any_of_its_artists() {
        let mut h = Hidden::default();
        let solo = track("a", &[("Artist", Some("UC1"))]);
        let feat = track("b", &[("Other", Some("UC2")), ("Artist", Some("UC1"))]);
        let same_name = track("c", &[("Artist", Some("UC3"))]);
        let no_id = track("d", &[("Artist", None)]);
        assert!(![&solo, &feat, &same_name, &no_id].iter().any(|t| h.hides(t)));
        h.set_artist(&["UC1".into()], "Artist", true);
        assert!(h.hides(&solo) && h.hides(&feat));
        // Another artist by the same name, or a name with no id, isn't caught.
        assert!(!h.hides(&same_name) && !h.hides(&no_id));
        h.set_song(&same_name, true);
        assert!(h.hides(&same_name) && !h.by_artist(&same_name) && h.titles["c"] == "Song c");
        h.set_artist(&["UC1".into()], "Artist", false);
        h.set_song(&same_name, false);
        assert_eq!(h, Hidden::default());
    }

    /// A page opened by the official channel's id hides the songs, which link to the music's.
    #[test]
    fn an_artist_is_hidden_by_every_id_they_go_by_as_one() {
        let top = vec![track("a", &[("Artist", Some("UCmusic")), ("Guest", Some("UCguest"))])];
        let ids = artist_ids("UCofficial", "Artist", Some("UCofficial"), &top);
        assert_eq!(ids, ["UCofficial", "UCmusic"]);
        let mut h = Hidden::default();
        h.set_artist(&ids, "Artist", true);
        assert!(h.hides(&top[0]) && h.artist("UCofficial") && !h.artist("UCguest"));
        assert_eq!(h.artist_list().len(), 1);
        // Unhidden from a song's menu, which knows one of them.
        h.set_artist(&["UCmusic".into()], "Artist", false);
        assert_eq!(h, Hidden::default());
    }

    /// Hidden from a song's menu first, which knows only the music's id.
    #[test]
    fn hiding_an_artists_other_id_keeps_them_one_in_the_list() {
        let mut h = Hidden::default();
        h.set_artist(&["UCmusic".into()], "Artist", true);
        h.set_artist(&["UCofficial".into(), "UCmusic".into()], "Artist", true);
        assert!(h.artist("UCofficial") && h.artist("UCmusic"));
        assert_eq!(h.artist_list(), [(&"UCofficial".to_owned(), "Artist")]);
        // Hidden again by the one that isn't the main, the other still goes with it.
        h.set_artist(&["UCmusic".into()], "Artist", true);
        assert_eq!(h.artist_list().len(), 1);
        h.set_artist(&["UCofficial".into()], "Artist", false);
        assert_eq!(h, Hidden::default());
    }

    #[test]
    fn a_list_is_a_hidden_artists_own_when_its_by_them_or_all_its_songs_are() {
        let mut h = Hidden::default();
        let theirs = [track("a", &[("Artist", Some("UC1"))]), track("b", &[("Guest", Some("UC2")), ("Artist", Some("UC1"))])];
        let mixed = [theirs[0].clone(), track("c", &[("Guest", Some("UC2"))])];
        let by = [Link { name: "Artist".into(), id: Some("UC1".into()) }];
        assert!(!h.owns(&by, theirs.iter()));
        h.set_artist(&["UC1".into()], "Artist", true);
        assert!(h.owns(&[], theirs.iter()) && !h.owns(&[], mixed.iter()) && !h.owns(&[], [].iter()));
        // Their album, though one of its songs names only someone else.
        assert!(h.owns(&by, mixed.iter()));
        // A playlist of two hidden artists is neither's own.
        h.set_artist(&["UC3".into()], "Another", true);
        let both = [theirs[0].clone(), track("d", &[("Another", Some("UC3"))])];
        assert!(h.owns(&[], theirs.iter()) && !h.owns(&[], both.iter()));
    }

    #[test]
    fn reads_what_it_saved_and_songs_hidden_before_artists_could_be() {
        let mut h = Hidden::default();
        h.set_song(&track("a", &[]), true);
        h.set_artist(&["UC1".into()], "Artist", true);
        let [songs, titles, artists] = h.saved();
        assert_eq!(Hidden::load(Some(songs), Some(titles), Some(artists)), h);
        // An older version saved only the song ids.
        let old = Hidden::load(Some(r#"["x","y"]"#.into()), None, None);
        assert!(old.song("x") && old.song("y") && old.titles.is_empty() && old.artists.is_empty());
        assert_eq!(Hidden::load(Some("not json".into()), Some("{".into()), None), Hidden::default());
    }
}
