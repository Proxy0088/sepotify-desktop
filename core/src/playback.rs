use crate::providers::resolve_track_audio;
use rand::seq::SliceRandom;
use sepotify_shared::{RepeatMode, Track};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct PlaybackState {
    pub queue: Vec<Track>,
    pub current_index: Option<usize>,
    pub is_playing: bool,
    pub is_shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub failed_track_ids: HashSet<String>,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            current_index: None,
            is_playing: false,
            is_shuffle: false,
            repeat_mode: RepeatMode::Off,
            failed_track_ids: HashSet::new(),
        }
    }
}

impl PlaybackState {
    pub fn current_track(&self) -> Option<&Track> {
        self.current_index.and_then(|idx| self.queue.get(idx))
    }

    pub fn set_queue_and_select(&mut self, track: Track, queue: Vec<Track>) {
        self.failed_track_ids.clear();
        let mut q = if queue.is_empty() { vec![track.clone()] } else { queue };
        if !q.iter().any(|t| t.id == track.id) {
            q.insert(0, track.clone());
        }
        if self.is_shuffle && q.len() > 1 {
            let mut rng = rand::rng();
            let rest: Vec<Track> = q.into_iter().filter(|t| t.id != track.id).collect();
            let mut shuffled = rest;
            shuffled.shuffle(&mut rng);
            shuffled.insert(0, track);
            self.queue = shuffled;
            self.current_index = Some(0);
        } else {
            let idx = q.iter().position(|t| t.id == track.id).unwrap_or(0);
            self.queue = q;
            self.current_index = Some(idx);
        }
        self.is_playing = true;
    }

    pub fn toggle_shuffle(&mut self) {
        self.is_shuffle = !self.is_shuffle;
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat_mode = match self.repeat_mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.repeat_mode
    }

    pub fn next_index(&self) -> Option<usize> {
        let cur = self.current_index?;
        if self.queue.is_empty() {
            return None;
        }
        if self.repeat_mode == RepeatMode::One {
            return Some(cur);
        }
        if cur + 1 < self.queue.len() {
            Some(cur + 1)
        } else if self.repeat_mode == RepeatMode::All {
            Some(0)
        } else {
            None
        }
    }

    pub fn prev_index(&self) -> Option<usize> {
        let cur = self.current_index?;
        if self.queue.is_empty() {
            return None;
        }
        if cur > 0 {
            Some(cur - 1)
        } else if self.repeat_mode == RepeatMode::All {
            Some(self.queue.len() - 1)
        } else {
            Some(0)
        }
    }

    /// Resolves the active track, forcing one re-resolve if `force_refresh` is true.
    pub async fn resolve_current(&mut self, force_refresh: bool) -> Option<Track> {
        let idx = self.current_index?;
        let track = self.queue.get(idx)?.clone();
        let resolved = resolve_track_audio(&track, force_refresh).await;
        if let Some(slot) = self.queue.get_mut(idx) {
            *slot = resolved.clone();
        }
        if resolved.url.is_empty() {
            self.failed_track_ids.insert(resolved.id.clone());
            None
        } else {
            Some(resolved)
        }
    }

    /// Prefetches the next track URL in the background without changing `current_index`.
    pub async fn prefetch_next(&mut self) {
        let Some(next_idx) = self.next_index() else {
            return;
        };
        if next_idx == self.current_index.unwrap_or(usize::MAX) {
            return;
        }
        if let Some(t) = self.queue.get(next_idx).cloned() {
            if t.url.is_empty() {
                let resolved = resolve_track_audio(&t, false).await;
                if let Some(slot) = self.queue.get_mut(next_idx) {
                    *slot = resolved;
                }
            }
        }
    }

    /// Advances past failed tracks; stops if all tracks failed.
    pub fn advance_skipping_failed(&mut self) -> Option<usize> {
        let len = self.queue.len();
        for _ in 0..len {
            let next = self.next_index()?;
            self.current_index = Some(next);
            let tid = &self.queue[next].id;
            if !self.failed_track_ids.contains(tid) {
                return Some(next);
            }
        }
        self.is_playing = false;
        None
    }
}
