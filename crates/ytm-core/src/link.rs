//! Minimal link parsing needed by `ytm.rs` (without egui/desktop deeplink).

use crate::model::Target;

pub fn page(id: &str) -> Option<Target> {
    if !is_id(id) {
        return None;
    }
    let owned = id.to_owned();
    match id {
        _ if id.starts_with("MPRE") => Some(Target::Album(owned)),
        _ if id.starts_with("UC") => Some(Target::Artist(owned)),
        _ if id.starts_with("MPSP") => Some(Target::Playlist(owned)),
        _ => id.strip_prefix("VL").map(|list| Target::Playlist(list.to_owned())),
    }
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
