use std::collections::{HashMap, HashSet};

use crate::model::{Target, Track};
use crate::remote::{PHONE_QUEUE_LIMIT, PhoneQueue, PhoneQueueState, video_id};

use super::App;

pub(super) struct PendingQueue {
    request: PhoneQueue,
    play: bool,
    generation: u64,
    previous: PhoneQueueState,
    tracks: crossbeam_channel::Receiver<HashMap<String, Track>>,
}

impl App {
    pub(super) fn phone_queue_state(&self) -> PhoneQueueState {
        let Some(index) = self.queue.index else { return PhoneQueueState::default() };
        let start = index.saturating_sub(PHONE_QUEUE_LIMIT / 4);
        let mut ids = Vec::new();
        let mut selected = None;
        for (i, entry) in self.queue.entries.iter().enumerate().skip(start).take(PHONE_QUEUE_LIMIT) {
            if video_id(&entry.track.id) {
                if i == index {
                    selected = Some(ids.len());
                }
                ids.push(entry.track.id.clone());
            }
        }
        let playlist_id = match &self.queue_source {
            Some(Target::Playlist(id)) => {
                let id = crate::ytm::list_id(id);
                let id = id.strip_prefix("VL").unwrap_or(id);
                ["PL", "OLAK5uy_", "RD", "UU", "LM"].iter().any(|prefix| id.starts_with(prefix)).then(|| id.to_owned())
            }
            _ => None,
        };
        PhoneQueueState { ids, index: selected, playlist_id }
    }

    pub(super) fn load_phone_queue(&mut self, request: PhoneQueue, play: bool) {
        let selected = &request.ids[request.index];
        if self.jam.active() || (!play && (self.current_id() != Some(selected.as_str()) || self.queue.entries.len() > PHONE_QUEUE_LIMIT)) {
            return;
        }
        let previous = self.phone_queue_state();
        if previous.ids == request.ids && previous.index == Some(request.index) && !play {
            return;
        }
        if play {
            self.drop_pending_play();
        }
        let known: HashMap<_, _> = self.queue.entries.iter()
            .filter(|entry| request.ids.contains(&entry.track.id))
            .map(|entry| (entry.track.id.clone(), entry.track.clone()))
            .collect();
        let ids = request.ids.clone();
        let selected = selected.clone();
        let api = self.backend.api();
        let auth = self.logged_in;
        let (tx, tracks) = crossbeam_channel::bounded(1);
        let backend = self.backend.clone();
        self.backend.spawn(async move {
            let mut known = known;
            let missing: HashSet<_> = ids.iter().map(String::as_str).filter(|id| !known.contains_key(*id)).collect();
            let missing: Vec<_> = missing.into_iter().collect();
            for chunk in missing.chunks(50) {
                if let Ok(tracks) = crate::ytm::queue_songs(&api, chunk, auth).await {
                    known.extend(tracks.into_iter().map(|track| (track.id.clone(), track)));
                }
            }
            if !known.contains_key(&selected)
                && let Ok(Some(track)) = crate::ytm::song(&api, &selected, auth).await
            {
                known.insert(track.id.clone(), track);
            }
            let _ = tx.send(known);
            backend.wake();
        });
        self.phone_queue_load = Some(PendingQueue { request, play, generation: self.generation, previous, tracks });
    }

    pub(super) fn finish_phone_queue(&mut self) {
        let Some(load) = &self.phone_queue_load else { return };
        let known = match load.tracks.try_recv() {
            Ok(tracks) => tracks,
            Err(crossbeam_channel::TryRecvError::Empty) => return,
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.phone_queue_load = None;
                return;
            }
        };
        let Some(load) = self.phone_queue_load.take() else { return };
        if self.jam.active() || load.generation != self.generation || load.previous != self.phone_queue_state() {
            return;
        }
        let Some(selected) = known.get(&load.request.ids[load.request.index]) else { return };
        if (self.hide_explicit && selected.explicit) || (!load.play && load.request.ids.iter().any(|id| !known.contains_key(id))) {
            return;
        }
        let index = load.request.ids[..load.request.index].iter().filter(|id| known.contains_key(*id)).count();
        let tracks: Vec<_> = load.request.ids.iter().filter_map(|id| known.get(id).cloned()).collect();
        self.queue.adopt(tracks, index, None);
        self.queue_source = None;
        if load.play {
            self.picked = true;
            self.play_current();
        } else {
            self.sync_staged();
            self.prefetch_next();
        }
    }
}
