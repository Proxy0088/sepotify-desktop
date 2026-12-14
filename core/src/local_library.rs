use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use sepotify_shared::{MoodType, Track};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "flac", "ogg", "wav", "aac", "opus"];

pub fn default_music_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(music) = dirs::audio_dir() {
        if music.exists() {
            folders.push(music);
        }
    }
    folders
}

pub fn scan_local_library(extra_folders: &[String]) -> Vec<Track> {
    let mut roots = default_music_folders();
    for f in extra_folders {
        let p = PathBuf::from(f);
        if p.exists() && !roots.contains(&p) {
            roots.push(p);
        }
    }

    let mut tracks = Vec::new();
    for root in roots {
        scan_dir_recursive(&root, &mut tracks);
    }
    tracks.sort_by(|a, b| b.date_added.cmp(&a.date_added));
    tracks
}

fn scan_dir_recursive(dir: &Path, out: &mut Vec<Track>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir_recursive(&path, out);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        if !AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }

        if let Some(track) = read_audio_file(&path) {
            out.push(track);
        }
    }
}

fn read_audio_file(path: &Path) -> Option<Track> {
    let path_str = path.to_string_lossy().to_string();
    let file_stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let date_added = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    let mut title = file_stem;
    let mut artist = "Unknown Artist".to_string();
    let mut album = "Local Music".to_string();
    let mut duration = 180;

    if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
        duration = tagged.properties().duration().as_secs().max(1) as i32;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title().filter(|s| !s.trim().is_empty()) {
                title = t.trim().to_string();
            }
            if let Some(a) = tag.artist().filter(|s| !s.trim().is_empty()) {
                artist = a.trim().to_string();
            }
            if let Some(al) = tag.album().filter(|s| !s.trim().is_empty()) {
                album = al.trim().to_string();
            }
        }
    }

    let id = format!("device-{:x}", fnv1a_hash(path_str.as_bytes()));
    Some(Track {
        id,
        title,
        artist,
        album,
        duration,
        url: path_str,
        cover_url: None,
        gradient_colors: vec![0xFF21232D, 0xFF171920, 0xFF0B0C11],
        mood: MoodType::Chill,
        is_liked: false,
        is_downloaded: true,
        collection: "Device".to_string(),
        date_added,
        is_national_net: false,
    })
}

fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
