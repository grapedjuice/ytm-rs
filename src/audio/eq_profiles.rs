//! Equalizer settings for the global fallback and individual output endpoints.

use std::collections::BTreeMap;

use super::eq::{Gains, MAX_DB};

const MAX_PROFILES: usize = 512;
const MAX_ID_BYTES: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub on: bool,
    #[serde(default)]
    pub gains: Gains,
}

impl Profile {
    fn within_limits(mut self) -> Self {
        self.gains = self.gains.map(|gain| {
            if gain.is_finite() {
                gain.clamp(-MAX_DB, MAX_DB)
            } else {
                0.0
            }
        });
        self
    }
}

/// The legacy global EQ remains the fallback; device profiles are keyed by stable endpoint
/// identities, never by enumeration position or display name alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profiles {
    pub fallback: Profile,
    devices: BTreeMap<String, StoredProfile>,
}

/// What the equalizer page's controls change.
#[derive(Clone, Debug, PartialEq)]
pub enum Editing {
    /// The remembered equalizer of the song playing.
    Song,
    Global,
    Device(String),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct StoredProfile {
    #[serde(flatten)]
    profile: Profile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

impl Profiles {
    pub fn load(saved: Option<&str>, fallback: Profile) -> Self {
        let mut profiles = Self {
            fallback: fallback.within_limits(),
            devices: BTreeMap::new(),
        };
        let Some(serde_json::Value::Object(entries)) =
            saved.and_then(|text| serde_json::from_str(text).ok())
        else {
            return profiles;
        };
        for (id, value) in entries.into_iter().take(MAX_PROFILES) {
            if id.is_empty() || id.len() > MAX_ID_BYTES {
                continue;
            }
            if let Ok(mut profile) = serde_json::from_value::<StoredProfile>(value) {
                profile.profile = profile.profile.within_limits();
                profile.name = profile
                    .name
                    .map(|name| name.trim().to_owned())
                    .filter(|name| !name.is_empty());
                profiles.devices.insert(id, profile);
            }
        }
        profiles
    }

    pub fn save_devices(&self) -> String {
        serde_json::to_string(&self.devices).unwrap_or_else(|e| {
            log::warn!("equalizer profiles not serialized: {e}");
            "{}".to_owned()
        })
    }

    pub fn resolve(&self, id: Option<&str>) -> Profile {
        id.and_then(|id| self.devices.get(id))
            .map(|stored| stored.profile)
            .unwrap_or(self.fallback)
    }

    /// The device profile `active` plays with: none while it follows the global one.
    pub fn applied_device<'a>(&self, active: Option<&'a str>) -> Option<&'a str> {
        active.filter(|id| self.has_device(id))
    }

    /// `pick` is what was chosen in the list ("" for the global profile). With nothing
    /// chosen the editor follows what is heard, so a device only gets a profile of its
    /// own once it is picked.
    pub fn editing(&self, pick: Option<&str>, active: Option<&str>, song: bool) -> Editing {
        match pick {
            Some("") => Editing::Global,
            Some(id) => Editing::Device(id.to_owned()),
            None if song => Editing::Song,
            None => self
                .applied_device(active)
                .map_or(Editing::Global, |id| Editing::Device(id.to_owned())),
        }
    }

    /// Puts `id` back on the global profile.
    pub fn remove_device(&mut self, id: &str) {
        self.devices.remove(id);
    }

    pub fn restore_device(&mut self, came_in: &Self, id: &str) {
        match came_in.devices.get(id) {
            Some(before) => {
                self.devices.insert(id.to_owned(), before.clone());
            }
            None => {
                self.devices.remove(id);
            }
        }
    }

    /// Undoes what changed in the profile `active` is heard with since `came_in`: those
    /// changes turned out to be for one song only.
    #[cfg(test)]
    pub fn take_back(&mut self, came_in: &Self, active: Option<&str>) {
        let Some(id) =
            active.filter(|id| self.has_device(id) || came_in.has_device(id))
        else {
            self.fallback = came_in.fallback;
            return;
        };
        if !came_in.devices.contains_key(id) {
            // Made during the song: the global profile was heard until then.
            self.fallback = came_in.fallback;
        }
        self.restore_device(came_in, id);
    }

    pub fn has_device(&self, id: &str) -> bool {
        self.devices.contains_key(id)
    }

    pub fn device_name(&self, id: &str) -> Option<&str> {
        self.devices
            .get(id)
            .and_then(|stored| stored.name.as_deref())
    }

    pub fn device_ids(&self) -> impl Iterator<Item = &str> {
        self.devices.keys().map(String::as_str)
    }

    pub fn set_device_named(&mut self, id: String, profile: Profile, name: Option<&str>) {
        if !id.is_empty() && id.len() <= MAX_ID_BYTES {
            let name = name
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .or_else(|| self.devices.get(&id).and_then(|stored| stored.name.clone()));
            self.devices.insert(
                id,
                StoredProfile {
                    profile: profile.within_limits(),
                    name,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(gain: f32, on: bool) -> Profile {
        Profile {
            on,
            gains: [gain; 10],
        }
    }

    #[test]
    fn known_devices_and_new_devices_resolve_independently() {
        let mut profiles = Profiles {
            fallback: profile(-2.0, false),
            ..Profiles::default()
        };
        profiles.set_device_named("speakers:id".into(), profile(3.0, true), None);
        profiles.set_device_named("headphones:id".into(), profile(6.0, false), None);

        assert_eq!(profiles.resolve(Some("speakers:id")), profile(3.0, true));
        assert_eq!(profiles.resolve(Some("headphones:id")), profile(6.0, false));
        assert_eq!(profiles.resolve(Some("new:id")), profile(-2.0, false));
        assert_eq!(profiles.resolve(None), profile(-2.0, false));
    }

    #[test]
    fn profile_resolution_does_not_depend_on_device_enumeration_order() {
        let first = Profiles::load(
            Some(
                r#"{"device-a":{"on":true,"gains":[1,1,1,1,1,1,1,1,1,1]},"device-b":{"on":true,"gains":[-4,-4,-4,-4,-4,-4,-4,-4,-4,-4]}}"#,
            ),
            Profile::default(),
        );
        let reversed = Profiles::load(
            Some(
                r#"{"device-b":{"on":true,"gains":[-4,-4,-4,-4,-4,-4,-4,-4,-4,-4]},"device-a":{"on":true,"gains":[1,1,1,1,1,1,1,1,1,1]}}"#,
            ),
            Profile::default(),
        );
        assert_eq!(
            first.resolve(Some("device-a")),
            reversed.resolve(Some("device-a"))
        );
        assert_eq!(
            first.resolve(Some("device-b")),
            reversed.resolve(Some("device-b"))
        );
    }

    #[test]
    fn duplicate_display_names_with_different_backend_ids_do_not_collide() {
        let mut profiles = Profiles {
            fallback: Profile::default(),
            ..Profiles::default()
        };
        profiles.set_device_named("wasapi:endpoint-a".into(), profile(2.0, true), None);
        profiles.set_device_named("wasapi:endpoint-b".into(), profile(5.0, true), None);

        assert_eq!(profiles.resolve(Some("wasapi:endpoint-a")).gains[0], 2.0);
        assert_eq!(profiles.resolve(Some("wasapi:endpoint-b")).gains[0], 5.0);
    }

    #[test]
    fn a_disconnected_device_keeps_its_profile_for_reconnection() {
        let mut profiles = Profiles {
            fallback: profile(0.0, false),
            ..Profiles::default()
        };
        profiles.set_device_named("headphones:id".into(), profile(7.0, true), None);

        assert_eq!(profiles.resolve(Some("other:id")), profile(0.0, false));
        assert_eq!(profiles.resolve(Some("headphones:id")), profile(7.0, true));
        assert_eq!(profiles.resolve(Some("headphones:id")), profile(7.0, true));
    }

    #[test]
    fn resolving_the_actual_default_and_explicit_endpoint_uses_that_endpoint() {
        let mut profiles = Profiles {
            fallback: profile(0.0, false),
            ..Profiles::default()
        };
        profiles.set_device_named("speaker:id".into(), profile(2.0, true), None);
        profiles.set_device_named("headphones:id".into(), profile(8.0, true), None);

        // The output layer resolves both "System default" and a selected card to the
        // endpoint actually opened before asking for its profile.
        let system_default = Some("headphones:id");
        let explicitly_selected = Some("speaker:id");
        assert_eq!(profiles.resolve(system_default).gains[0], 8.0);
        assert_eq!(profiles.resolve(explicitly_selected).gains[0], 2.0);
    }

    #[test]
    fn old_global_settings_migrate_as_the_fallback() {
        let old_global = profile(4.0, true);
        let profiles = Profiles::load(None, old_global);
        assert_eq!(profiles.fallback, old_global);
        assert_eq!(profiles.resolve(Some("first-seen:id")), old_global);
    }

    #[test]
    fn device_profiles_round_trip_without_changing_the_global_fallback() {
        let fallback = profile(-1.0, false);
        let mut profiles = Profiles {
            fallback,
            ..Profiles::default()
        };
        profiles.set_device_named(
            "headphones:id".into(),
            profile(9.0, true),
            Some("Studio Headphones"),
        );

        let loaded = Profiles::load(Some(&profiles.save_devices()), fallback);
        assert_eq!(loaded.fallback, fallback);
        assert_eq!(loaded.resolve(Some("headphones:id")), profile(9.0, true));
        assert_eq!(
            loaded.device_name("headphones:id"),
            Some("Studio Headphones")
        );
    }

    #[test]
    fn legacy_device_profiles_load_without_a_saved_display_name() {
        let legacy = r#"{"headphones:id":{"on":true,"gains":[1,1,1,1,1,1,1,1,1,1]}}"#;
        let loaded = Profiles::load(Some(legacy), Profile::default());
        assert_eq!(loaded.resolve(Some("headphones:id")), profile(1.0, true));
        assert_eq!(loaded.device_name("headphones:id"), None);
    }

    #[test]
    fn malformed_profiles_are_ignored_and_values_are_bounded() {
        let fallback = profile(1.0, true);
        let missing = Profiles::load(None, fallback);
        assert_eq!(missing.resolve(Some("unknown")), fallback);

        let malformed = Profiles::load(Some("not json"), fallback);
        assert_eq!(malformed.resolve(Some("unknown")), fallback);

        let bad_entry = Profiles::load(
            Some(r#"{"bad":{"on":"yes"},"good":{"on":true,"gains":[30,0,0,0,0,0,0,0,0,0]}}"#),
            fallback,
        );
        assert!(!bad_entry.has_device("bad"));
        assert_eq!(bad_entry.resolve(Some("good")).gains[0], MAX_DB);
    }

    #[test]
    fn the_editor_follows_what_is_heard_until_a_profile_is_picked() {
        let mut profiles = Profiles::default();
        assert_eq!(profiles.editing(None, Some("usb"), false), Editing::Global);
        assert_eq!(profiles.editing(None, Some("usb"), true), Editing::Song);
        profiles.set_device_named("usb".into(), profile(2.0, true), None);
        assert_eq!(
            profiles.editing(None, Some("usb"), false),
            Editing::Device("usb".into())
        );
        assert_eq!(profiles.editing(None, Some("hdmi"), false), Editing::Global);
        assert_eq!(profiles.editing(Some(""), Some("usb"), true), Editing::Global);
        assert_eq!(
            profiles.editing(Some("hdmi"), Some("usb"), false),
            Editing::Device("hdmi".into())
        );
    }

    #[test]
    fn a_device_can_go_back_to_the_global_profile() {
        let mut profiles = Profiles {
            fallback: profile(1.0, true),
            ..Profiles::default()
        };
        profiles.set_device_named("usb".into(), profile(5.0, true), None);
        profiles.remove_device("usb");
        assert!(!profiles.has_device("usb"));
        assert_eq!(profiles.resolve(Some("usb")), profile(1.0, true));

        let mut came_in = Profiles::default();
        came_in.set_device_named("usb".into(), profile(5.0, true), Some("USB"));
        let mut profiles = came_in.clone();
        profiles.remove_device("usb");
        came_in.remove_device("usb");
        profiles.take_back(&came_in, Some("usb"));
        assert!(!profiles.has_device("usb"), "remembering must not recreate a removed profile");
    }

    #[test]
    fn a_change_kept_for_one_song_leaves_the_global_profile_as_it_was() {
        let came_in = Profiles::default();
        let mut profiles = came_in.clone();
        profiles.fallback = profile(6.0, true);
        profiles.take_back(&came_in, None);
        assert_eq!(profiles, came_in);
        profiles.fallback = profile(6.0, true);
        profiles.take_back(&came_in, Some("no-profile"));
        assert_eq!(profiles, came_in);
    }

    #[test]
    fn a_change_kept_for_one_song_leaves_the_device_profile_as_it_was() {
        let mut came_in = Profiles::default();
        came_in.set_device_named("usb".into(), profile(2.0, true), Some("USB"));
        let mut profiles = came_in.clone();
        profiles.set_device_named("usb".into(), profile(9.0, true), None);
        // Global was picked and changed on purpose, while not heard: it stays.
        profiles.fallback = profile(-3.0, true);
        profiles.take_back(&came_in, Some("usb"));
        assert_eq!(profiles.resolve(Some("usb")), profile(2.0, true));
        assert_eq!(profiles.fallback, profile(-3.0, true));

        // A device profile made during the song goes, with the global change before it.
        let came_in = Profiles::default();
        let mut profiles = came_in.clone();
        profiles.fallback = profile(4.0, true);
        profiles.set_device_named("usb".into(), profile(7.0, true), None);
        profiles.take_back(&came_in, Some("usb"));
        assert_eq!(profiles, came_in);
    }
}
