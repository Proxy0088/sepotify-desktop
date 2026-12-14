pub mod http;
pub mod local_library;
pub mod lyrics;
pub mod playback;
pub mod providers;
pub mod proxy;
pub mod storage;
pub mod youtube;

#[cfg(test)]
mod tests {
    use super::lyrics::{normalize_artist, normalize_title, parse_synced_lines};
    use super::playback::PlaybackState;
    use super::providers::{is_persian_text, verified_iran_tracks};
    use super::storage::UserPreferencesStorage;
    use sepotify_shared::{MoodType, RepeatMode, Track, UserPreferences};

    fn sample_track(id: &str, url: &str) -> Track {
        Track {
            id: id.to_string(),
            title: format!("Title {id}"),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            duration: 200,
            url: url.to_string(),
            cover_url: None,
            gradient_colors: vec![0xFFE65100],
            mood: MoodType::Chill,
            is_liked: false,
            is_downloaded: false,
            collection: "test".to_string(),
            date_added: 0,
            is_national_net: false,
        }
    }

    #[test]
    fn test_persian_detection_and_iran_catalog() {
        assert!(is_persian_text("همایون شجریان"));
        assert!(!is_persian_text("The Weeknd"));
        assert_eq!(verified_iran_tracks().len(), 4);
    }

    #[test]
    fn test_lyrics_normalization_and_lrc_parser() {
        assert_eq!(normalize_artist("weekend - Topic"), "The Weeknd");
        assert_eq!(normalize_title("Blinding Lights (Official Video)"), "Blinding Lights");
        let lines = parse_synced_lines("[00:12.50]First line\n[01:05.00]Second line");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time_ms, 12500);
        assert_eq!(lines[1].text, "Second line");
    }

    #[test]
    fn test_playback_queue_repeat_and_skip_failed() {
        let mut pb = PlaybackState::default();
        let q = vec![
            sample_track("1", "https://example.com/1.mp3"),
            sample_track("2", ""),
            sample_track("3", "https://example.com/3.mp3"),
        ];
        pb.set_queue_and_select(q[0].clone(), q);
        pb.failed_track_ids.insert("2".to_string());
        assert_eq!(pb.advance_skipping_failed(), Some(2));
        assert_eq!(pb.cycle_repeat(), RepeatMode::All);
        assert_eq!(pb.next_index(), Some(0));
    }

    #[test]
    fn test_atomic_storage_roundtrip() {
        let tmp = std::env::temp_dir().join("sepotify_test_prefs.json");
        let _ = std::fs::remove_file(&tmp);
        let store = UserPreferencesStorage::new(tmp.clone());
        let mut prefs = UserPreferences::default();
        UserPreferencesStorage::toggle_like(&mut prefs, "t1");
        UserPreferencesStorage::add_recent_search(&mut prefs, "Azizam");
        store.save(&prefs).expect("save prefs");
        let loaded = store.load();
        assert_eq!(loaded.liked_track_ids, vec!["t1".to_string()]);
        assert_eq!(loaded.recent_searches_json, vec!["Azizam".to_string()]);
        let _ = std::fs::remove_file(&tmp);
    }
}
