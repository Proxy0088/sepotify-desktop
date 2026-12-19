use sepotify_core::local_library::scan_local_library as core_scan_local;
use sepotify_core::lyrics::get_lyrics as core_get_lyrics;
use sepotify_core::providers::{resolve_track_audio, search as core_search};
use sepotify_core::youtube::{fetch_youtube_popular_tracks, set_cf_worker_url};
use sepotify_core::proxy::LocalAudioProxy;
use sepotify_core::storage::{append_log, UserPreferencesStorage};
use sepotify_shared::{Track, TrackLyrics, UserPreferences};
use serde::Serialize;
use base64::Engine;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tauri::{Emitter, Manager, State, Window};
use tokio::sync::Mutex;

struct AppState {
    storage: UserPreferencesStorage,
    prefs: Mutex<UserPreferences>,
    proxy: Arc<LocalAudioProxy>,
    media_controls: StdMutex<Option<MediaControls>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolvedTrackResp {
    track: Track,
    proxied_url: String,
}

#[tauri::command]
async fn artwork_data(url: String) -> Result<String, String> {
    let parsed = reqwest::Url::parse(&url).map_err(|e| e.to_string())?;
    let host = parsed.host_str().unwrap_or_default();
    let allowed = ["ytimg.com", "googleusercontent.com", "ggpht.com", "scdn.co", "mzstatic.com", "images.unsplash.com"];
    if parsed.scheme() != "https" || !allowed.iter().any(|d| host == *d || host.ends_with(&format!(".{d}"))) {
        return Err("Unsupported artwork host".into());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build().map_err(|e| e.to_string())?;
    let mut response = client.get(parsed).send().await.map_err(|e| e.to_string())?
        .error_for_status().map_err(|e| e.to_string())?;
    let mime = response.headers().get("content-type").and_then(|v| v.to_str().ok())
        .unwrap_or("").split(';').next().unwrap_or("").to_string();
    if !matches!(mime.as_str(), "image/jpeg" | "image/png" | "image/webp" | "image/avif") {
        return Err("Unsupported artwork format".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > 5 * 1024 * 1024 {
            return Err("Artwork too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[tauri::command]
async fn load_preferences(state: State<'_, AppState>) -> Result<UserPreferences, String> {
    Ok(state.prefs.lock().await.clone())
}

#[tauri::command]
async fn save_preferences(state: State<'_, AppState>, prefs: UserPreferences) -> Result<(), String> {
    set_cf_worker_url(&prefs.cf_worker_url);
    state.storage.save(&prefs).map_err(|e| e.to_string())?;
    *state.prefs.lock().await = prefs;
    Ok(())
}

#[tauri::command]
async fn search_tracks(query: String, is_national_net: bool) -> Result<Vec<Track>, String> {
    Ok(core_search(&query, is_national_net).await)
}

#[tauri::command]
async fn get_youtube_recommended() -> Result<Vec<Track>, String> {
    Ok(fetch_youtube_popular_tracks().await)
}

#[tauri::command]
async fn resolve_and_proxy_track(
    state: State<'_, AppState>,
    track: Track,
    force_refresh: bool,
) -> Result<ResolvedTrackResp, String> {
    if force_refresh {
        state.proxy.invalidate_cache_key(&track.id).await;
    }
    let resolved = resolve_track_audio(&track, force_refresh).await;
    if resolved.url.is_empty() {
        return Err("Unable to resolve audio stream".to_string());
    }
    let proxied_url = state
        .proxy
        .proxied_url_with_key(&resolved.url, &resolved.id);
    Ok(ResolvedTrackResp {
        track: resolved,
        proxied_url,
    })
}

#[tauri::command]
async fn prefetch_track(track: Track) -> Result<(), String> {
    tokio::spawn(async move {
        let _ = resolve_track_audio(&track, false).await;
    });
    Ok(())
}

#[tauri::command]
async fn get_lyrics(artist: String, title: String, duration: i32) -> Result<Option<TrackLyrics>, String> {
    Ok(core_get_lyrics(&artist, &title, duration).await)
}

#[tauri::command]
async fn scan_local_library(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let folders = state.prefs.lock().await.custom_music_folders.clone();
    Ok(tokio::task::spawn_blocking(move || core_scan_local(&folders))
        .await
        .map_err(|e| e.to_string())?)
}

#[tauri::command]
async fn record_play(state: State<'_, AppState>, track: Track) -> Result<(), String> {
    if let Ok(mut guard) = state.media_controls.lock() {
        if let Some(ref mut mc) = *guard {
            let _ = mc.set_metadata(MediaMetadata {
                title: Some(&track.title),
                artist: Some(&track.artist),
                album: Some(&track.album),
                cover_url: track.cover_url.as_deref(),
                duration: Some(Duration::from_secs(track.duration.max(0) as u64)),
            });
            let _ = mc.set_playback(MediaPlayback::Playing { progress: None });
        }
    }
    let mut prefs = state.prefs.lock().await;
    UserPreferencesStorage::add_recent_track(&mut prefs, track);
    state.storage.save(&prefs).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_media_playback(state: State<'_, AppState>, is_playing: bool) {
    if let Ok(mut guard) = state.media_controls.lock() {
        if let Some(ref mut mc) = *guard {
            let pb = if is_playing {
                MediaPlayback::Playing { progress: None }
            } else {
                MediaPlayback::Paused { progress: None }
            };
            let _ = mc.set_playback(pb);
        }
    }
}

#[tauri::command]
async fn save_search_query(state: State<'_, AppState>, name: String) -> Result<(), String> {
    let mut prefs = state.prefs.lock().await;
    UserPreferencesStorage::add_recent_search(&mut prefs, &name);
    state.storage.save(&prefs).map_err(|e| e.to_string())
}

#[tauri::command]
async fn toggle_like(state: State<'_, AppState>, track_id: String) -> Result<bool, String> {
    let mut prefs = state.prefs.lock().await;
    let liked = UserPreferencesStorage::toggle_like(&mut prefs, &track_id);
    state.storage.save(&prefs).map_err(|e| e.to_string())?;
    Ok(liked)
}

#[tauri::command]
async fn toggle_download(state: State<'_, AppState>, track_id: String) -> Result<bool, String> {
    let mut prefs = state.prefs.lock().await;
    let saved = UserPreferencesStorage::toggle_download(&mut prefs, &track_id);
    state.storage.save(&prefs).map_err(|e| e.to_string())?;
    Ok(saved)
}

#[tauri::command]
async fn create_playlist(state: State<'_, AppState>, name: String) -> Result<(), String> {
    let mut prefs = state.prefs.lock().await;
    prefs.playlists_tracks_map_json.entry(name).or_default();
    state.storage.save(&prefs).map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_playlist(state: State<'_, AppState>, name: String) -> Result<(), String> {
    let mut prefs = state.prefs.lock().await;
    prefs.playlists_tracks_map_json.remove(&name);
    state.storage.save(&prefs).map_err(|e| e.to_string())
}

#[tauri::command]
async fn add_to_playlist(
    state: State<'_, AppState>,
    playlist_name: String,
    track: Track,
) -> Result<(), String> {
    let mut prefs = state.prefs.lock().await;
    let entry = prefs
        .playlists_tracks_map_json
        .entry(playlist_name)
        .or_default();
    if !entry.iter().any(|t| t.id == track.id) {
        entry.push(track);
    }
    state.storage.save(&prefs).map_err(|e| e.to_string())
}

#[tauri::command]
fn log_client_event(msg: String) {
    append_log(&format!("UI: {msg}"));
}

#[tauri::command]
fn window_minimize(window: Window) {
    let _ = window.minimize();
}

#[tauri::command]
fn window_toggle_maximize(window: Window) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
fn window_close(window: Window) {
    let _ = window.close();
}

#[tauri::command]
fn window_start_dragging(window: Window) {
    let _ = window.start_dragging();
}

fn main() {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let proxy = rt
        .block_on(LocalAudioProxy::start())
        .expect("local audio proxy");
    let storage = UserPreferencesStorage::default_app_data();
    let initial_prefs = storage.load();
    set_cf_worker_url(&initial_prefs.cf_worker_url);

    tauri::Builder::default()
        .manage(AppState {
            storage,
            prefs: Mutex::new(initial_prefs),
            proxy: Arc::new(proxy),
            media_controls: StdMutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            load_preferences,
            artwork_data,
            save_preferences,
            search_tracks,
            get_youtube_recommended,
            resolve_and_proxy_track,
            prefetch_track,
            get_lyrics,
            scan_local_library,
            record_play,
            set_media_playback,
            save_search_query,
            toggle_like,
            toggle_download,
            create_playlist,
            delete_playlist,
            add_to_playlist,
            log_client_event,
            window_minimize,
            window_toggle_maximize,
            window_close,
            window_start_dragging,
        ])
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    if let Ok(hwnd) = win.hwnd() {
                        let config = PlatformConfig {
                            dbus_name: "sepotify",
                            display_name: "Sepotify",
                            hwnd: Some(hwnd.0 as *mut std::ffi::c_void),
                        };
                        if let Ok(mut controls) = MediaControls::new(config) {
                            let handle = app.handle().clone();
                            let _ = controls.attach(move |ev: MediaControlEvent| {
                                let name = match ev {
                                    MediaControlEvent::Play => "play",
                                    MediaControlEvent::Pause => "pause",
                                    MediaControlEvent::Toggle => "toggle",
                                    MediaControlEvent::Next => "next",
                                    MediaControlEvent::Previous => "previous",
                                    _ => return,
                                };
                                let _ = handle.emit("media-key", name);
                            });
                            if let Ok(mut guard) = app.state::<AppState>().media_controls.lock() {
                                *guard = Some(controls);
                            }
                        }
                    }
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Sepotify Desktop");
}
