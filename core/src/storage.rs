use sepotify_shared::{Track, UserPreferences};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RECENT_TRACKS: usize = 50;
const MAX_RECENT_SEARCHES: usize = 20;

pub fn append_log(msg: &str) {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Sepotify");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("desktop.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 1_000_000 {
            let _ = std::fs::write(&path, "");
        }
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

pub struct UserPreferencesStorage {
    path: PathBuf,
}

impl UserPreferencesStorage {
    pub fn default_app_data() -> Self {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        Self::new(base.join("Sepotify").join("user_preferences.json"))
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> UserPreferences {
        match std::fs::read_to_string(&self.path) {
            Ok(raw) => serde_json::from_str::<UserPreferences>(&raw).unwrap_or_default(),
            Err(_) => UserPreferences::default(),
        }
    }

    /// Atomic write: write to temp file in same directory, then rename.
    pub fn save(&self, prefs: &UserPreferences) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let serialized = serde_json::to_string_pretty(prefs)?;
        std::fs::write(&tmp, serialized)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn add_recent_track(prefs: &mut UserPreferences, track: Track) {
        prefs.recent_played_tracks_json.retain(|t| t.id != track.id);
        prefs.recent_played_tracks_json.insert(0, track.clone());
        if prefs.recent_played_tracks_json.len() > MAX_RECENT_TRACKS {
            prefs.recent_played_tracks_json.truncate(MAX_RECENT_TRACKS);
        }
        let artist_key = track.artist.trim().to_string();
        if !artist_key.is_empty() {
            *prefs.artist_play_counts_json.entry(artist_key).or_insert(0) += 1;
        }
    }

    pub fn add_recent_search(prefs: &mut UserPreferences, query: &str) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        prefs
            .recent_searches_json
            .retain(|q| !q.eq_ignore_ascii_case(&trimmed));
        prefs.recent_searches_json.insert(0, trimmed);
        if prefs.recent_searches_json.len() > MAX_RECENT_SEARCHES {
            prefs.recent_searches_json.truncate(MAX_RECENT_SEARCHES);
        }
    }

    pub fn toggle_like(prefs: &mut UserPreferences, track_id: &str) -> bool {
        if let Some(pos) = prefs.liked_track_ids.iter().position(|id| id == track_id) {
            prefs.liked_track_ids.remove(pos);
            false
        } else {
            prefs.liked_track_ids.push(track_id.to_string());
            true
        }
    }

    pub fn toggle_download(prefs: &mut UserPreferences, track_id: &str) -> bool {
        if let Some(pos) = prefs.downloaded_track_ids.iter().position(|id| id == track_id) {
            prefs.downloaded_track_ids.remove(pos);
            false
        } else {
            prefs.downloaded_track_ids.push(track_id.to_string());
            true
        }
    }
}
