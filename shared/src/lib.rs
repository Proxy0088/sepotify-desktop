use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MoodType {
    FeelsGood,
    Gaming,
    #[default]
    Chill,
    Focus,
}

impl MoodType {
    pub fn display_name(&self) -> &'static str {
        match self {
            MoodType::FeelsGood => "Feels good",
            MoodType::Gaming => "Gaming",
            MoodType::Chill => "Chill",
            MoodType::Focus => "Focus",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SearchMode {
    #[default]
    Online,
    NationalNet,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

/// Parity with `com.music.app.core.model.Track` JSON fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default = "default_duration")]
    pub duration: i32,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default = "default_gradient")]
    pub gradient_colors: Vec<u32>,
    #[serde(default)]
    pub mood: MoodType,
    #[serde(default)]
    pub is_liked: bool,
    #[serde(default)]
    pub is_downloaded: bool,
    #[serde(default = "default_collection")]
    pub collection: String,
    #[serde(default)]
    pub date_added: i64,
    #[serde(default)]
    pub is_national_net: bool,
}

fn default_duration() -> i32 {
    180
}

fn default_gradient() -> Vec<u32> {
    vec![0xFFE65100, 0xFFF57C00, 0xFF263238]
}

fn default_collection() -> String {
    "recents".to_string()
}

impl Track {
    pub fn duration_formatted(&self) -> String {
        let d = self.duration.max(0);
        format!("{}:{:02}", d / 60, d % 60)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_sec: f32,
    pub time_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackLyrics {
    pub is_synced: bool,
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: Option<String>,
}

/// Parity with `UserPreferencesRepository` keys & defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserPreferences {
    #[serde(default)]
    pub liked_track_ids: Vec<String>,
    #[serde(default)]
    pub downloaded_track_ids: Vec<String>,
    #[serde(default)]
    pub is_national_net: bool,
    #[serde(default = "default_true")]
    pub is_dark_theme: bool,
    #[serde(default = "default_lang")]
    pub app_language: String,
    #[serde(default)]
    pub user_libraries: Vec<String>,
    #[serde(default)]
    pub recent_played_tracks_json: Vec<Track>,
    #[serde(default)]
    pub recent_searches_json: Vec<String>,
    #[serde(default)]
    pub playlists_tracks_map_json: HashMap<String, Vec<Track>>,
    #[serde(default)]
    pub artist_play_counts_json: HashMap<String, i32>,
    #[serde(default)]
    pub custom_music_folders: Vec<String>,
    #[serde(default = "default_cf_worker_url")]
    pub cf_worker_url: String,
}

fn default_cf_worker_url() -> String {
    "https://sepotify-proxy.dadashtf.workers.dev".to_string()
}

fn default_true() -> bool {
    true
}

fn default_lang() -> String {
    "en".to_string()
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            liked_track_ids: Vec::new(),
            downloaded_track_ids: Vec::new(),
            is_national_net: false,
            is_dark_theme: true,
            app_language: "en".to_string(),
            user_libraries: Vec::new(),
            recent_played_tracks_json: Vec::new(),
            recent_searches_json: Vec::new(),
            playlists_tracks_map_json: HashMap::new(),
            artist_play_counts_json: HashMap::new(),
            custom_music_folders: Vec::new(),
            cf_worker_url: default_cf_worker_url(),
        }
    }
}
