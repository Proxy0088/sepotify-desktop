use crate::audio::AudioController;
use crate::i18n::{fmt_time, to_persian_digits, EN, FA};
use crate::icons::*;
use crate::tauri_bridge::{invoke, invoke_void};
use leptos::prelude::*;
use leptos::task::spawn_local;
use sepotify_shared::{RepeatMode, SearchMode, Track, TrackLyrics, UserPreferences};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Home,
    Discover,
    Library,
    Songs,
    Albums,
    Artists,
    Playlists,
    Favorites,
    YouTubeMusic,
    MoreSources,
    NowPlaying,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveModal {
    None,
    Settings,
    Profile,
    Replay,
    CreatePlaylist,
    AddToPlaylist,
}

#[derive(Serialize)]
struct EmptyArgs {}

#[derive(Serialize)]
struct LogArgs {
    msg: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchArgs {
    query: String,
    is_national_net: bool,
}

#[derive(Serialize)]
struct PrefetchArgs {
    track: Track,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolveArgs {
    track: Track,
    force_refresh: bool,
}

#[derive(Deserialize)]
struct ResolvedTrackResp {
    pub track: Track,
    pub proxied_url: String,
}

#[derive(Serialize)]
struct LyricsArgs {
    artist: String,
    title: String,
    duration: i32,
}

#[derive(Serialize)]
struct PrefsArgs {
    prefs: UserPreferences,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackIdArgs {
    track_id: String,
}

#[derive(Serialize)]
struct RecordPlayArgs {
    track: Track,
}

#[derive(Serialize)]
struct PlaylistNameArgs {
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddToPlaylistArgs {
    playlist_name: String,
    track: Track,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RenamePlaylistArgs {
    old_name: String,
    new_name: String,
}

#[component]
pub fn App() -> impl IntoView {
    let prefs = RwSignal::new(UserPreferences::default());
    let local_tracks = RwSignal::new(Vec::<Track>::new());
    let recommended_tracks = RwSignal::new(Vec::<Track>::new());
    let loading_recommended = RwSignal::new(true);
    let online_results = RwSignal::new(Vec::<Track>::new());
    let is_searching = RwSignal::new(false);
    let search_error = RwSignal::new(Option::<String>::None);

    let nav = RwSignal::new(NavSection::Home);
    let search_mode = RwSignal::new(SearchMode::Online);
    let search_query = RwSignal::new(String::new());
    let selected_artist = RwSignal::new(Option::<String>::None);
    let selected_playlist = RwSignal::new(Option::<String>::None);

    let queue = RwSignal::new(Vec::<Track>::new());
    let current_index = RwSignal::new(Option::<usize>::None);
    let is_playing = RwSignal::new(false);
    let is_shuffle = RwSignal::new(false);
    let repeat_mode = RwSignal::new(RepeatMode::Off);
    let position_sec = RwSignal::new(0.0_f64);
    let duration_sec = RwSignal::new(0.0_f64);
    let volume = RwSignal::new(0.85_f64);

    let show_queue_panel = RwSignal::new(true);
    let show_lyrics_panel = RwSignal::new(false);
    let inspected_track = RwSignal::new(Option::<Track>::None);
    let current_lyrics = RwSignal::new(Option::<TrackLyrics>::None);
    let active_modal = RwSignal::new(ActiveModal::None);
    let playlist_target_track = RwSignal::new(Option::<Track>::None);
    let new_playlist_name = RwSignal::new(String::new());
    let toast_msg = RwSignal::new(Option::<String>::None);
    let eq_bars = RwSignal::new([3u8; 21]);

    let search_input_ref = NodeRef::<leptos::html::Input>::new();

    let show_toast = move |msg: String| {
        toast_msg.set(Some(msg));
        spawn_local(async move {
            let promise = js_sys::Promise::new(&mut |resolve, _| {
                if let Some(w) = web_sys::window() {
                    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 2400);
                }
            });
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
            toast_msg.set(None);
        });
    };

    let audio_ref = StoredValue::new(Option::<AudioController>::None);
    let playback_seq = RwSignal::new(0_u64);
    let retried_track_id = RwSignal::new(Option::<String>::None);
    let pending_resume_sec = RwSignal::new(Option::<f64>::None);

    let resolve_and_start = move |track: Track, force_refresh: bool| {
        if !force_refresh {
            retried_track_id.set(None);
            pending_resume_sec.set(None);
        }
        let seq = playback_seq.get_untracked() + 1;
        playback_seq.set(seq);
        let ctrl = audio_ref.get_value();
        if let Some(ref c) = ctrl {
            c.pause();
        }
        is_playing.set(false);

        spawn_local(async move {
            let res: Result<ResolvedTrackResp, String> = invoke(
                "resolve_and_proxy_track",
                &ResolveArgs {
                    track: track.clone(),
                    force_refresh,
                },
            )
            .await;

            if playback_seq.get_untracked() != seq {
                return;
            }

            match res {
                Ok(r) if !r.proxied_url.is_empty() => {
                    let resume_at = pending_resume_sec.get_untracked().unwrap_or(0.0);
                    pending_resume_sec.set(None);
                    if let Some(c) = ctrl {
                        c.play_url_at(&r.proxied_url, resume_at);
                        is_playing.set(true);
                    }
                    let _ = invoke_void("record_play", &RecordPlayArgs { track: r.track.clone() }).await;
                    if playback_seq.get_untracked() != seq {
                        return;
                    }
                    // Prefetch the next track in queue (matching Android's StreamResolver.prefetchTrack)
                    let next_opt = {
                        let q = queue.get_untracked();
                        let idx = current_index.get_untracked().unwrap_or(0);
                        q.get(idx + 1).cloned()
                    };
                    if let Some(next_t) = next_opt {
                        spawn_local(async move {
                            let _ = invoke_void("prefetch_track", &PrefetchArgs { track: next_t }).await;
                        });
                    }
                    // Fetch synced lyrics in background
                    current_lyrics.set(None);
                    if let Ok(lyr) = invoke::<LyricsArgs, Option<TrackLyrics>>(
                        "get_lyrics",
                        &LyricsArgs {
                            artist: r.track.artist.clone(),
                            title: r.track.title.clone(),
                            duration: r.track.duration,
                        },
                    )
                    .await
                    {
                        if playback_seq.get_untracked() == seq {
                            current_lyrics.set(lyr);
                        }
                    }
                }
                _ => {
                    if let Some(c) = ctrl {
                        c.pause();
                    }
                    is_playing.set(false);
                    show_toast("Unable to resolve audio stream".to_string());
                }
            }
        });
    };

    let play_track_in_queue = move |track: Track, list: Vec<Track>| {
        let mut q = if list.is_empty() {
            vec![track.clone()]
        } else {
            list
        };
        if !q.iter().any(|t| t.id == track.id) {
            q.insert(0, track.clone());
        }
        let idx = q.iter().position(|t| t.id == track.id).unwrap_or(0);
        queue.set(q);
        current_index.set(Some(idx));
        position_sec.set(0.0);
        duration_sec.set(track.duration as f64);

        // Update recents immediately in signal
        prefs.update(|p| {
            p.recent_played_tracks_json.retain(|t| t.id != track.id);
            p.recent_played_tracks_json.insert(0, track.clone());
            if p.recent_played_tracks_json.len() > 50 {
                p.recent_played_tracks_json.truncate(50);
            }
            let key = track.artist.trim().to_string();
            if !key.is_empty() {
                *p.artist_play_counts_json.entry(key).or_insert(0) += 1;
            }
        });

        resolve_and_start(track, false);
    };

    let next_track_action = move || {
        let q = queue.get_untracked();
        if q.is_empty() {
            return;
        }
        let cur = current_index.get_untracked().unwrap_or(0);
        let next_idx = match repeat_mode.get_untracked() {
            RepeatMode::One => cur,
            RepeatMode::All => (cur + 1) % q.len(),
            RepeatMode::Off => {
                if cur + 1 < q.len() {
                    cur + 1
                } else {
                    is_playing.set(false);
                    return;
                }
            }
        };
        current_index.set(Some(next_idx));
        let t = q[next_idx].clone();
        resolve_and_start(t, false);
    };

    let prev_track_action = move || {
        let q = queue.get_untracked();
        if q.is_empty() {
            return;
        }
        let cur = current_index.get_untracked().unwrap_or(0);
        let prev_idx = if cur > 0 {
            cur - 1
        } else if repeat_mode.get_untracked() == RepeatMode::All {
            q.len() - 1
        } else {
            0
        };
        current_index.set(Some(prev_idx));
        let t = q[prev_idx].clone();
        resolve_and_start(t, false);
    };

    // Initialize AudioController once
    if audio_ref.get_value().is_none() {
        let ctrl = AudioController::new(
            move |pos, dur| {
                position_sec.set(pos);
                if dur > 0.0 {
                    duration_sec.set(dur);
                }
            },
            move || {
                next_track_action();
            },
            move |code, msg| {
                let detail = if msg.is_empty() {
                    format!("Stream playback error (code {code})")
                } else {
                    format!("Stream error ({code}): {msg}")
                };
                spawn_local(async move {
                    let _ = invoke_void("log_client_event", &LogArgs { msg: detail.clone() }).await;
                });
                if code == 2 || code == 4 {
                    let cur = queue
                        .get_untracked()
                        .get(current_index.get_untracked().unwrap_or(0))
                        .cloned();
                    if let Some(t) = cur {
                        if retried_track_id.get_untracked().as_deref() != Some(t.id.as_str()) {
                            retried_track_id.set(Some(t.id.clone()));
                            let pos = position_sec.get_untracked();
                            if pos > 1.0 {
                                pending_resume_sec.set(Some(pos));
                            }
                            resolve_and_start(t, true);
                            return;
                        }
                    }
                }
                is_playing.set(false);
                let is_fa = prefs.get_untracked().app_language == "fa";
                let user_msg = if code == 2 {
                    if is_fa {
                        "یوتیوب استریم این آهنگ را روی آی‌پی فعلی محدود کرده است؛ سرور VPN را تغییر دهید"
                    } else {
                        "YouTube blocked this stream on your current VPN IP — try switching VPN server"
                    }
                    .to_string()
                } else if msg.is_empty() {
                    format!("Stream playback error (code {code})")
                } else {
                    format!("Stream error ({code}): {msg}")
                };
                show_toast(user_msg);
            },
        );
        ctrl.set_volume(0.85);
        audio_ref.set_value(Some(ctrl));

        if let Some(win) = web_sys::window() {
            let mut phase: f64 = 0.0;
            let viz_cb = Closure::<dyn FnMut()>::new(move || {
                if !is_playing.get_untracked() {
                    if eq_bars.get_untracked() != [3u8; 21] {
                        eq_bars.set([3u8; 21]);
                    }
                    return;
                }
                let mut bars = [3u8; 21];
                let got_fft = audio_ref
                    .get_value()
                    .map(|c| c.read_frequency_bars(&mut bars))
                    .unwrap_or(false);
                if !got_fft {
                    phase += 0.28;
                    const ENV: [f64; 11] = [1.0, 0.90, 0.78, 0.66, 0.54, 0.44, 0.34, 0.26, 0.18, 0.12, 0.08];
                    for i in 0..21 {
                        let dist = (i as isize - 10).unsigned_abs();
                        let wave = 0.5 + 0.5 * (phase + i as f64 * 0.55).sin();
                        let px = (3.0 + wave * ENV[dist] * 26.0).round().clamp(3.0, 38.0) as u8;
                        bars[i] = px;
                    }
                }
                eq_bars.set(bars);
            });
            let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
                viz_cb.as_ref().unchecked_ref(),
                45,
            );
            viz_cb.forget();
        }
    }

    // Initial data load from Tauri backend
    spawn_local(async move {
        if let Ok(loaded) = invoke::<EmptyArgs, UserPreferences>("load_preferences", &EmptyArgs {}).await {
            prefs.set(loaded);
        }
        if let Ok(scanned) = invoke::<EmptyArgs, Vec<Track>>("scan_local_library", &EmptyArgs {}).await {
            local_tracks.set(scanned);
        }
    });

    // Fetch popular YouTube tracks on every launch for "Recommended for you"
    spawn_local(async move {
        if let Ok(yt_list) = invoke::<EmptyArgs, Vec<Track>>("get_youtube_recommended", &EmptyArgs {}).await {
            recommended_tracks.set(yt_list);
        }
        loading_recommended.set(false);
    });

    // Apply theme & RTL direction to <html>
    Effect::new(move |_| {
        let p = prefs.get();
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            if let Some(root) = doc.document_element() {
                let _ = root.set_attribute("data-theme", if p.is_dark_theme { "dark" } else { "light" });
                let is_fa = p.app_language == "fa";
                let _ = root.set_attribute("lang", if is_fa { "fa" } else { "en" });
                let _ = root.set_attribute("dir", if is_fa { "rtl" } else { "ltr" });
            }
        }
    });

    // Keyboard shortcuts: Space = Play/Pause, Ctrl+F = Focus Search
    Effect::new(move |_| {
        if let Some(win) = web_sys::window() {
            let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
                let target_tag = ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .map(|el| el.tag_name().to_uppercase())
                    .unwrap_or_default();
                if ev.ctrl_key() && (ev.key() == "f" || ev.key() == "F") {
                    ev.prevent_default();
                    nav.set(NavSection::Discover);
                    if let Some(input) = search_input_ref.get() {
                        let _ = input.focus();
                    }
                    return;
                }
                if ev.key() == " " && target_tag != "INPUT" && target_tag != "TEXTAREA" {
                    ev.prevent_default();
                    if let Some(c) = audio_ref.get_value() {
                        if is_playing.get_untracked() {
                            c.pause();
                            is_playing.set(false);
                        } else {
                            c.play();
                            is_playing.set(true);
                        }
                    }
                }
            });
            let _ = win.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    });

    let run_search = move |q_str: String| {
        let trimmed = q_str.trim().to_string();
        if trimmed.is_empty() {
            online_results.set(Vec::new());
            return;
        }
        if search_mode.get_untracked() == SearchMode::Local {
            nav.set(NavSection::Discover);
            return;
        }
        is_searching.set(true);
        search_error.set(None);
        nav.set(NavSection::Discover);
        let ir_net = prefs.get_untracked().is_national_net;
        spawn_local(async move {
            let res: Result<Vec<Track>, String> = invoke(
                "search_tracks",
                &SearchArgs {
                    query: trimmed.clone(),
                    is_national_net: ir_net,
                },
            )
            .await;
            is_searching.set(false);
            match res {
                Ok(list) => {
                    online_results.set(list);
                    let _ = invoke_void("save_search_query", &PlaylistNameArgs { name: trimmed }).await;
                }
                Err(e) => {
                    search_error.set(Some(e));
                }
            }
        });
    };

    let toggle_like = move |track: Track| {
        let tid = track.id.clone();
        prefs.update(|p| {
            if let Some(pos) = p.liked_track_ids.iter().position(|id| id == &tid) {
                p.liked_track_ids.remove(pos);
            } else {
                p.liked_track_ids.push(tid.clone());
            }
        });
        spawn_local(async move {
            let _ = invoke_void("toggle_like", &TrackIdArgs { track_id: tid }).await;
        });
    };

    let toggle_save_id = move |track: Track| {
        let tid = track.id.clone();
        prefs.update(|p| {
            if let Some(pos) = p.downloaded_track_ids.iter().position(|id| id == &tid) {
                p.downloaded_track_ids.remove(pos);
            } else {
                p.downloaded_track_ids.push(tid.clone());
            }
        });
        spawn_local(async move {
            let _ = invoke_void("toggle_download", &TrackIdArgs { track_id: tid }).await;
        });
    };

    let active_track = Memo::new(move |_| {
        let q = queue.get();
        current_index.get().and_then(|i| q.get(i).cloned())
    });

    let strings = move || {
        if prefs.get().app_language == "fa" {
            &FA
        } else {
            &EN
        }
    };

    view! {
        <div class="win">
            // ── Sidebar (240px) ──
            <aside>
                <div class="logo">
                    <AuraLogo />
                    <span>"AURA"</span>
                </div>

                <button class=move || if nav.get() == NavSection::Home { "nav on" } else { "nav" }
                    on:click=move |_| { selected_artist.set(None); selected_playlist.set(None); nav.set(NavSection::Home); }>
                    <LucideIcon path=ICON_HOME />
                    <span>{move || strings().home}</span>
                </button>
                <button class=move || if nav.get() == NavSection::Discover { "nav on" } else { "nav" }
                    on:click=move |_| { selected_artist.set(None); selected_playlist.set(None); nav.set(NavSection::Discover); }>
                    <LucideIcon path=ICON_DISCOVER />
                    <span>{move || strings().discover}</span>
                </button>
                <button class=move || if nav.get() == NavSection::Library { "nav on" } else { "nav" }
                    on:click=move |_| { selected_artist.set(None); selected_playlist.set(None); nav.set(NavSection::Library); }>
                    <LucideIcon path=ICON_LIBRARY />
                    <span>{move || strings().library}</span>
                </button>

                <hr class="div" />

                <button class=move || if nav.get() == NavSection::Songs { "nav on" } else { "nav" }
                    on:click=move |_| nav.set(NavSection::Songs)>
                    <LucideIcon path=ICON_MUSIC />
                    <span>{move || strings().songs}</span>
                </button>
                <button class=move || if nav.get() == NavSection::Albums { "nav on" } else { "nav" }
                    on:click=move |_| nav.set(NavSection::Albums)>
                    <LucideIcon path=ICON_DISC />
                    <span>{move || strings().albums}</span>
                </button>
                <button class=move || if nav.get() == NavSection::Artists { "nav on" } else { "nav" }
                    on:click=move |_| { selected_artist.set(None); nav.set(NavSection::Artists); }>
                    <LucideIcon path=ICON_USER />
                    <span>{move || strings().artists}</span>
                </button>
                <button class=move || if nav.get() == NavSection::Playlists { "nav on" } else { "nav" }
                    on:click=move |_| { selected_playlist.set(None); nav.set(NavSection::Playlists); }>
                    <LucideIcon path=ICON_PLAYLIST />
                    <span>{move || strings().playlists}</span>
                </button>
                <button class=move || if nav.get() == NavSection::Favorites { "nav on" } else { "nav" }
                    on:click=move |_| nav.set(NavSection::Favorites)>
                    <LucideIcon path=ICON_HEART />
                    <span>{move || strings().favorites}</span>
                </button>

                <div class="label">{move || strings().online}</div>

                <button class=move || if nav.get() == NavSection::YouTubeMusic { "nav on" } else { "nav" }
                    on:click=move |_| {
                        search_mode.set(SearchMode::Online);
                        prefs.update(|p| p.is_national_net = false);
                        nav.set(NavSection::Discover);
                    }>
                    <LucideIcon path=ICON_GLOBE />
                    <span>{move || strings().youtube_music}</span>
                </button>
                <button class="nav off" disabled=true title="Soon">
                    <LucideIcon path=ICON_DISC />
                    <span>{move || strings().spotify}</span>
                    <em>{move || strings().soon}</em>
                </button>
                <button class=move || if nav.get() == NavSection::MoreSources { "nav on" } else { "nav" }
                    on:click=move |_| {
                        search_mode.set(SearchMode::Online);
                        prefs.update(|p| p.is_national_net = true);
                        nav.set(NavSection::Discover);
                    }>
                    <LucideIcon path=ICON_PLUS />
                    <span>{move || strings().more_sources}</span>
                </button>

                <div class="side-viz" aria-hidden="true">
                    {move || {
                        let bars = eq_bars.get();
                        bars.into_iter().map(|h| {
                            view! {
                                <span class="side-viz-bar" style=format!("height:{}px", h)></span>
                            }
                        }).collect_view()
                    }}
                </div>

                <div class="grow"></div>

                <button class=move || if nav.get() == NavSection::NowPlaying { "nav on" } else { "nav" }
                    on:click=move |_| nav.set(NavSection::NowPlaying)>
                    <LucideIcon path=ICON_MUSIC />
                    <span>{move || strings().now_playing}</span>
                </button>
            </aside>

            // ── Main Content + Right Queue Panel ──
            <div class=move || if show_queue_panel.get() || show_lyrics_panel.get() || inspected_track.get().is_some() { "main" } else { "main no-queue" }>
                // Top Bar (72px)
                <header class="topbar">
                    <form class="search-box" on:submit=move |ev| {
                        ev.prevent_default();
                        run_search(search_query.get_untracked());
                    }>
                        <LucideIcon path=ICON_SEARCH />
                        <input
                            node_ref=search_input_ref
                            type="text"
                            placeholder=move || strings().search_placeholder
                            prop:value=move || search_query.get()
                            on:input=move |ev| search_query.set(event_target_value(&ev))
                        />
                    </form>

                    <div class="seg" role="tablist">
                        <button
                            class=move || if search_mode.get() == SearchMode::Local { "on" } else { "" }
                            on:click=move |_| search_mode.set(SearchMode::Local)
                        >
                            <LucideIcon path=ICON_MONITOR size=16 />
                            <span>{move || strings().local}</span>
                        </button>
                        <button
                            class=move || if search_mode.get() != SearchMode::Local { "on" } else { "" }
                            on:click=move |_| search_mode.set(SearchMode::Online)
                        >
                            <LucideIcon path=ICON_GLOBE size=16 />
                            <span>{move || strings().online}</span>
                        </button>
                    </div>

                    <div class="sp"></div>

                    <button class="av-btn" title=move || strings().profile_title
                        on:click=move |_| active_modal.set(ActiveModal::Profile)>
                        <span>"S"</span>
                    </button>

                    <button class="icon-btn" title=move || strings().settings
                        on:click=move |_| active_modal.set(ActiveModal::Settings)>
                        <LucideIcon path=ICON_SETTINGS />
                    </button>

                    <div class="sep"></div>

                    <div class="win-btns">
                        <button class="icon-btn" on:click=move |_| {
                            spawn_local(async { let _ = invoke_void("window_minimize", &EmptyArgs {}).await; });
                        }>
                            <LucideIcon path=ICON_MINUS size=16 />
                        </button>
                        <button class="icon-btn" on:click=move |_| {
                            spawn_local(async { let _ = invoke_void("window_toggle_maximize", &EmptyArgs {}).await; });
                        }>
                            <LucideIcon path=ICON_SQUARE size=15 />
                        </button>
                        <button class="icon-btn" on:click=move |_| {
                            spawn_local(async { let _ = invoke_void("window_close", &EmptyArgs {}).await; });
                        }>
                            <LucideIcon path=ICON_X size=16 />
                        </button>
                    </div>
                </header>

                // Center Scrollable View
                <section class="c">
                    {move || {
                        let s = strings();
                        let p = prefs.get();
                        let is_fa = p.app_language == "fa";
                        let loc = local_tracks.get();

                        match nav.get() {
                            NavSection::Home => {
                                let recents = p.recent_played_tracks_json.clone();
                                let hero_track = active_track.get().or_else(|| recents.first().cloned()).or_else(|| loc.first().cloned());
                                let rec_list = recommended_tracks.get();
                                let recommended_pool = if rec_list.is_empty() { loc.clone() } else { rec_list.clone() };
                                let recommended: Vec<Track> = recommended_pool.iter().take(5).cloned().collect();
                                let is_rec_loading = loading_recommended.get() && rec_list.is_empty();
                                let recents_grid: Vec<Track> = recents.iter().take(5).cloned().collect();

                                view! {
                                    <div>
                                        <h1 class="page-title">{s.home}</h1>

                                        // Featured Playlist Hero (256px)
                                        <div class="hero">
                                            {hero_track.as_ref().and_then(|t| t.cover_url.clone()).map(|url| view! {
                                                <img class="hero-art" src=url alt="" />
                                            })}
                                            <div class="tx">
                                                <small>{s.featured_playlist}</small>
                                                <h2>
                                                    <bdi>{hero_track.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| "Sepotify".to_string())}</bdi>
                                                </h2>
                                                <p>
                                                    <bdi>{hero_track.as_ref().map(|t| t.artist.clone()).unwrap_or_else(|| s.empty_recents.to_string())}</bdi>
                                                </p>
                                                <div class="acts">
                                                    {
                                                        let hero_click_track = hero_track.clone();
                                                        let hero_pool = if !recents.is_empty() { recents.clone() } else { loc.clone() };
                                                        view! {
                                                            <button class="btn" on:click=move |_| {
                                                                if let Some(t) = hero_click_track.clone() {
                                                                    play_track_in_queue(t, hero_pool.clone());
                                                                } else {
                                                                    nav.set(NavSection::Discover);
                                                                }
                                                            }>
                                                                <LucideIcon path=ICON_PLAY size=16 filled=true />
                                                                <span>{s.play}</span>
                                                            </button>
                                                        }
                                                    }
                                                    <button class="btn sq" title=s.replay_title
                                                        on:click=move |_| active_modal.set(ActiveModal::Replay)>
                                                        <LucideIcon path=ICON_MORE size=18 />
                                                    </button>
                                                </div>
                                            </div>
                                        </div>

                                        // Recently Played
                                        <div class="head">
                                            <h3>{s.recently_played}</h3>
                                            <button class="head-link" on:click=move |_| nav.set(NavSection::Songs)>
                                                <span>{s.see_all}</span>
                                                <LucideIcon path=ICON_ARROW_RIGHT size=15 class="i rtl-flip" />
                                            </button>
                                        </div>
                                        {if recents_grid.is_empty() {
                                            view! {
                                                <div class="empty-state">
                                                    <p>{s.empty_recents}</p>
                                                    <button class="btn" on:click=move |_| nav.set(NavSection::Discover)>{s.go_discover}</button>
                                                </div>
                                            }.into_any()
                                        } else {
                                            let pool = recents.clone();
                                            view! {
                                                <div class="grid">
                                                    {recents_grid.into_iter().map(|t| {
                                                        let t_click = t.clone();
                                                        let q_pool = pool.clone();
                                                        view! {
                                                            <button class="card" on:click=move |_| play_track_in_queue(t_click.clone(), q_pool.clone())>
                                                                {if let Some(cov) = t.cover_url.clone() {
                                                                    view! { <img class="cv" src=cov alt="" /> }.into_any()
                                                                } else {
                                                                    view! { <div class="cv none"><LucideIcon path=ICON_DISC size=28 /></div> }.into_any()
                                                                }}
                                                                <b><bdi>{t.title.clone()}</bdi></b>
                                                                <small><bdi>{t.artist.clone()}</bdi></small>
                                                            </button>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}

                                        // Recommended for you (popular YouTube Music tracks refreshed on each launch)
                                        <div class="head">
                                            <h3>{s.recommended_for_you}</h3>
                                            {
                                                let all_rec = rec_list.clone();
                                                view! {
                                                    <button class="head-link" on:click=move |_| {
                                                        if !all_rec.is_empty() {
                                                            search_mode.set(SearchMode::Online);
                                                            online_results.set(all_rec.clone());
                                                        }
                                                        nav.set(NavSection::Discover);
                                                    }>
                                                        <span>{s.see_all}</span>
                                                        <LucideIcon path=ICON_ARROW_RIGHT size=15 class="i rtl-flip" />
                                                    </button>
                                                }
                                            }
                                        </div>
                                        {if is_rec_loading {
                                            view! {
                                                <div class="empty-state">
                                                    <p>{if is_fa { "در حال دریافت محبوب‌ترین آهنگ‌های یوتیوب..." } else { "Loading popular YouTube tracks..." }}</p>
                                                </div>
                                            }.into_any()
                                        } else if recommended.is_empty() {
                                            view! {
                                                <div class="empty-state">
                                                    <p>{s.empty_search}</p>
                                                </div>
                                            }.into_any()
                                        } else {
                                            let pool = recommended_pool.clone();
                                            view! {
                                                <div class="grid">
                                                    {recommended.into_iter().map(|t| {
                                                        let t_click = t.clone();
                                                        let q_pool = pool.clone();
                                                        view! {
                                                            <button class="card" on:click=move |_| play_track_in_queue(t_click.clone(), q_pool.clone())>
                                                                {if let Some(cov) = t.cover_url.clone() {
                                                                    view! { <img class="cv" src=cov alt="" /> }.into_any()
                                                                } else {
                                                                    view! { <div class="cv none"><LucideIcon path=ICON_DISC size=28 /></div> }.into_any()
                                                                }}
                                                                <b><bdi>{t.title.clone()}</bdi></b>
                                                                <small><bdi>{t.artist.clone()}</bdi></small>
                                                            </button>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>
                                }.into_any()
                            }

                            NavSection::Discover => {
                                let q_str = search_query.get().trim().to_lowercase();
                                let list = if search_mode.get() == SearchMode::Local {
                                    if q_str.is_empty() {
                                        loc.clone()
                                    } else {
                                        loc.iter().filter(|t| {
                                            t.title.to_lowercase().contains(&q_str) || t.artist.to_lowercase().contains(&q_str)
                                        }).cloned().collect()
                                    }
                                } else {
                                    online_results.get()
                                };

                                view! {
                                    <div>
                                        <div class="head" style="margin-top:0">
                                            <h1 class="page-title" style="margin-bottom:0">{s.discover}</h1>
                                            <button
                                                class=move || if prefs.get().is_national_net { "pill-toggle on" } else { "pill-toggle" }
                                                on:click=move |_| {
                                                    prefs.update(|pr| pr.is_national_net = !pr.is_national_net);
                                                    let cur = prefs.get_untracked();
                                                    spawn_local(async move {
                                                        let _ = invoke_void("save_preferences", &PrefsArgs { prefs: cur }).await;
                                                    });
                                                }
                                            >
                                                {move || format!("{}: {}", s.ir_net_shield, if prefs.get().is_national_net { s.on } else { s.off })}
                                            </button>
                                        </div>

                                        {if is_searching.get() {
                                            view! { <div class="empty-state"><p>{s.loading}</p></div> }.into_any()
                                        } else if let Some(err) = search_error.get() {
                                            view! { <div class="empty-state"><p>{err}</p></div> }.into_any()
                                        } else if list.is_empty() {
                                            view! { <div class="empty-state"><p>{s.empty_search}</p></div> }.into_any()
                                        } else {
                                            let pool = list.clone();
                                            view! {
                                                <div>
                                                    {list.into_iter().enumerate().map(|(i, t)| {
                                                        render_track_row(
                                                            i + 1,
                                                            t,
                                                            pool.clone(),
                                                            active_track.get(),
                                                            is_playing.get(),
                                                            &p,
                                                            is_fa,
                                                            play_track_in_queue,
                                                            toggle_like,
                                                            toggle_save_id,
                                                            move |tr| {
                                                                playlist_target_track.set(Some(tr));
                                                                active_modal.set(ActiveModal::AddToPlaylist);
                                                            },
                                                        )
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>
                                }.into_any()
                            }

                            NavSection::Songs | NavSection::Library => {
                                let list = if loc.is_empty() { p.recent_played_tracks_json.clone() } else { loc.clone() };
                                let pool = list.clone();
                                view! {
                                    <div>
                                        <h1 class="page-title">{if nav.get() == NavSection::Library { s.library } else { s.songs }}</h1>
                                        {if list.is_empty() {
                                            view! { <div class="empty-state"><p>{s.empty_recents}</p></div> }.into_any()
                                        } else {
                                            view! {
                                                <div>
                                                    {list.into_iter().enumerate().map(|(i, t)| {
                                                        render_track_row(
                                                            i + 1,
                                                            t,
                                                            pool.clone(),
                                                            active_track.get(),
                                                            is_playing.get(),
                                                            &p,
                                                            is_fa,
                                                            play_track_in_queue,
                                                            toggle_like,
                                                            toggle_save_id,
                                                            move |tr| {
                                                                playlist_target_track.set(Some(tr));
                                                                active_modal.set(ActiveModal::AddToPlaylist);
                                                            },
                                                        )
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>
                                }.into_any()
                            }

                            NavSection::Favorites => {
                                let pool: Vec<Track> = p.recent_played_tracks_json.iter()
                                    .chain(loc.iter())
                                    .filter(|t| p.liked_track_ids.contains(&t.id))
                                    .cloned()
                                    .collect();
                                let list = pool.clone();
                                view! {
                                    <div>
                                        <h1 class="page-title">{s.favorites}</h1>
                                        {if list.is_empty() {
                                            view! { <div class="empty-state"><p>{s.empty_recents}</p></div> }.into_any()
                                        } else {
                                            view! {
                                                <div>
                                                    {list.into_iter().enumerate().map(|(i, t)| {
                                                        render_track_row(
                                                            i + 1,
                                                            t,
                                                            pool.clone(),
                                                            active_track.get(),
                                                            is_playing.get(),
                                                            &p,
                                                            is_fa,
                                                            play_track_in_queue,
                                                            toggle_like,
                                                            toggle_save_id,
                                                            move |tr| {
                                                                playlist_target_track.set(Some(tr));
                                                                active_modal.set(ActiveModal::AddToPlaylist);
                                                            },
                                                        )
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>
                                }.into_any()
                            }

                            NavSection::Artists | NavSection::Albums => {
                                let mut grouped: std::collections::BTreeMap<String, Vec<Track>> = std::collections::BTreeMap::new();
                                for t in loc.iter().chain(p.recent_played_tracks_json.iter()) {
                                    let key = if nav.get() == NavSection::Artists { t.artist.clone() } else { t.album.clone() };
                                    grouped.entry(key).or_default().push(t.clone());
                                }
                                if let Some(sel) = selected_artist.get() {
                                    let list = grouped.get(&sel).cloned().unwrap_or_default();
                                    let pool = list.clone();
                                    view! {
                                        <div>
                                            <div class="head" style="margin-top:0">
                                                <h1 class="page-title" style="margin-bottom:0"><bdi>{sel}</bdi></h1>
                                                <button class="btn sec" on:click=move |_| selected_artist.set(None)>{s.see_all}</button>
                                            </div>
                                            {list.into_iter().enumerate().map(|(i, t)| {
                                                render_track_row(
                                                    i + 1, t, pool.clone(), active_track.get(), is_playing.get(), &p, is_fa,
                                                    play_track_in_queue, toggle_like, toggle_save_id,
                                                    move |tr| {
                                                        playlist_target_track.set(Some(tr));
                                                        active_modal.set(ActiveModal::AddToPlaylist);
                                                    },
                                                )
                                            }).collect_view()}
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div>
                                            <h1 class="page-title">{if nav.get() == NavSection::Artists { s.artists } else { s.albums }}</h1>
                                            <div class="grid">
                                                {grouped.into_iter().map(|(name, items)| {
                                                    let cov = items.iter().find_map(|x| x.cover_url.clone());
                                                    let n_click = name.clone();
                                                    let count_txt = format!("{} {}", items.len(), s.songs);
                                                    let count_disp = if is_fa { to_persian_digits(&count_txt) } else { count_txt };
                                                    view! {
                                                        <button class="card" on:click=move |_| selected_artist.set(Some(n_click.clone()))>
                                                            {if let Some(c) = cov {
                                                                view! { <img class="cv" src=c alt="" /> }.into_any()
                                                            } else {
                                                                view! { <div class="cv none"><LucideIcon path=ICON_USER size=28 /></div> }.into_any()
                                                            }}
                                                            <b><bdi>{name}</bdi></b>
                                                            <small>{count_disp}</small>
                                                        </button>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        </div>
                                    }.into_any()
                                }
                            }

                            NavSection::Playlists => {
                                if let Some(pl_name) = selected_playlist.get() {
                                    let list = p.playlists_tracks_map_json.get(&pl_name).cloned().unwrap_or_default();
                                    let pool = list.clone();
                                    let pl_del = pl_name.clone();
                                    view! {
                                        <div>
                                            <div class="head" style="margin-top:0">
                                                <h1 class="page-title" style="margin-bottom:0"><bdi>{pl_name}</bdi></h1>
                                                <div style="display:flex;gap:8px">
                                                    <button class="btn sec" on:click=move |_| selected_playlist.set(None)>{s.see_all}</button>
                                                    <button class="btn sec" on:click=move |_| {
                                                        let n = pl_del.clone();
                                                        prefs.update(|pr| { pr.playlists_tracks_map_json.remove(&n); });
                                                        selected_playlist.set(None);
                                                        spawn_local(async move {
                                                            let _ = invoke_void("delete_playlist", &PlaylistNameArgs { name: n }).await;
                                                        });
                                                    }>{s.delete}</button>
                                                </div>
                                            </div>
                                            {list.into_iter().enumerate().map(|(i, t)| {
                                                render_track_row(
                                                    i + 1, t, pool.clone(), active_track.get(), is_playing.get(), &p, is_fa,
                                                    play_track_in_queue, toggle_like, toggle_save_id,
                                                    move |tr| {
                                                        playlist_target_track.set(Some(tr));
                                                        active_modal.set(ActiveModal::AddToPlaylist);
                                                    },
                                                )
                                            }).collect_view()}
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div>
                                            <div class="head" style="margin-top:0">
                                                <h1 class="page-title" style="margin-bottom:0">{s.playlists}</h1>
                                                <button class="btn" on:click=move |_| active_modal.set(ActiveModal::CreatePlaylist)>
                                                    <LucideIcon path=ICON_PLUS size=16 />
                                                    <span>{s.new_playlist}</span>
                                                </button>
                                            </div>
                                            <div class="grid">
                                                {p.playlists_tracks_map_json.into_iter().map(|(name, items)| {
                                                    let cov = items.iter().find_map(|x| x.cover_url.clone());
                                                    let n_click = name.clone();
                                                    view! {
                                                        <button class="card" on:click=move |_| selected_playlist.set(Some(n_click.clone()))>
                                                            {if let Some(c) = cov {
                                                                view! { <img class="cv" src=c alt="" /> }.into_any()
                                                            } else {
                                                                view! { <div class="cv none"><LucideIcon path=ICON_PLAYLIST size=28 /></div> }.into_any()
                                                            }}
                                                            <b><bdi>{name}</bdi></b>
                                                            <small>{items.len()}</small>
                                                        </button>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        </div>
                                    }.into_any()
                                }
                            }

                            NavSection::NowPlaying => {
                                let cur = active_track.get();
                                view! {
                                    <div>
                                        <h1 class="page-title">{s.now_playing}</h1>
                                        {if let Some(t) = cur {
                                            view! {
                                                <div class="hero" style="height:auto;padding:24px;display:flex;gap:24px;align-items:center">
                                                    {if let Some(c) = t.cover_url.clone() {
                                                        view! { <img class="th" style="width:180px;height:180px;border-radius:12px" src=c alt="" /> }.into_any()
                                                    } else {
                                                        view! { <div class="th none" style="width:180px;height:180px;border-radius:12px"><LucideIcon path=ICON_DISC size=42 /></div> }.into_any()
                                                    }}
                                                    <div>
                                                        <h2 style="font-size:28px;line-height:36px"><bdi>{t.title.clone()}</bdi></h2>
                                                        <p><bdi>{t.artist.clone()}</bdi></p>
                                                    </div>
                                                </div>
                                            }.into_any()
                                        } else {
                                            view! { <div class="empty-state"><p>{s.empty_recents}</p></div> }.into_any()
                                        }}
                                    </div>
                                }.into_any()
                            }

                            _ => view! { <div></div> }.into_any()
                        }
                    }}
                </section>

                // Right Panel (320px): Next up Queue OR Synced Lyrics
                {move || {
                    let s = strings();
                    let is_fa = prefs.get().app_language == "fa";
                    if show_lyrics_panel.get() {
                        let lyr = current_lyrics.get();
                        let pos_ms = (position_sec.get() * 1000.0) as i64;
                        view! {
                            <aside class="panel">
                                <div class="ph">
                                    <h3>{s.lyrics}</h3>
                                    <button on:click=move |_| show_lyrics_panel.set(false)>{s.cancel}</button>
                                </div>
                                <div class="panel-list">
                                    {match lyr {
                                        None => view! { <div class="empty-state"><p>{s.no_lyrics}</p></div> }.into_any(),
                                        Some(data) => {
                                            let active_idx = data.lines.iter().rposition(|l| l.time_ms <= pos_ms);
                                            view! {
                                                <div>
                                                    {data.lines.into_iter().enumerate().map(|(i, line)| {
                                                        let is_act = active_idx == Some(i);
                                                        let seek_s = line.time_sec as f64;
                                                        view! {
                                                            <button class=if is_act { "lyrics-line active" } else { "lyrics-line" }
                                                                on:click=move |_| {
                                                                    if let Some(c) = audio_ref.get_value() {
                                                                        c.seek(seek_s);
                                                                        position_sec.set(seek_s);
                                                                    }
                                                                }>
                                                                <bdi>{line.text}</bdi>
                                                            </button>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </div>
                            </aside>
                        }.into_any()
                    } else if let Some(info_track) = inspected_track.get() {
                        let p_cur = prefs.get();
                        let is_liked = p_cur.liked_track_ids.contains(&info_track.id);
                        let is_saved = p_cur.downloaded_track_ids.contains(&info_track.id);
                        let dur_txt = if is_fa { to_persian_digits(&info_track.duration_formatted()) } else { info_track.duration_formatted() };
                        let artist_nav = info_track.artist.clone();
                        let t_like = info_track.clone();
                        let t_save = info_track.clone();
                        let t_pl = info_track.clone();
                        view! {
                            <aside class="panel">
                                <div class="ph">
                                    <h3>{s.now_playing}</h3>
                                    <button on:click=move |_| inspected_track.set(None)>{s.next_up}</button>
                                </div>
                                <div class="panel-list info-panel">
                                    {if let Some(cov) = info_track.cover_url.clone() {
                                        view! { <img class="info-cover" src=cov alt="" /> }.into_any()
                                    } else {
                                        view! { <div class="cv none" style="width:100%;aspect-ratio:1/1;border-radius:12px"><LucideIcon path=ICON_DISC size=42 /></div> }.into_any()
                                    }}
                                    <div>
                                        <b style="font-size:16px;display:block"><bdi>{info_track.title.clone()}</bdi></b>
                                        <button
                                            style="color:var(--t2);font-size:13px;margin-top:4px;text-align:start"
                                            on:click=move |_| {
                                                selected_artist.set(Some(artist_nav.clone()));
                                                nav.set(NavSection::Artists);
                                            }
                                        >
                                            <bdi>{info_track.artist.clone()}</bdi>
                                        </button>
                                    </div>
                                    <div class="info-meta-row">
                                        <span>{s.albums}</span>
                                        <b><bdi>{if info_track.album.is_empty() { "Single".to_string() } else { info_track.album.clone() }}</bdi></b>
                                    </div>
                                    <div class="info-meta-row">
                                        <span>{s.songs}</span>
                                        <b>{dur_txt}</b>
                                    </div>
                                    <div class="info-meta-row">
                                        <span>{s.online}</span>
                                        <b>{if info_track.collection.is_empty() { "Sepotify".to_string() } else { info_track.collection.clone() }}</b>
                                    </div>
                                    <div style="display:flex;gap:8px;margin-top:4px">
                                        <button
                                            class=if is_liked { "btn" } else { "btn sec" }
                                            style="flex:1;justify-content:center;padding:0 12px"
                                            on:click=move |_| toggle_like(t_like.clone())
                                        >
                                            <LucideIcon path=ICON_HEART size=16 filled=is_liked />
                                        </button>
                                        <button
                                            class="btn sec"
                                            style="flex:1;justify-content:center;padding:0 12px"
                                            on:click=move |_| toggle_save_id(t_save.clone())
                                        >
                                            <LucideIcon path=ICON_BOOKMARK size=16 filled=is_saved />
                                        </button>
                                        <button
                                            class="btn sec"
                                            style="flex:1;justify-content:center;padding:0 12px"
                                            on:click=move |_| {
                                                playlist_target_track.set(Some(t_pl.clone()));
                                                active_modal.set(ActiveModal::AddToPlaylist);
                                            }
                                        >
                                            <LucideIcon path=ICON_PLAYLIST size=16 />
                                        </button>
                                    </div>
                                </div>
                            </aside>
                        }.into_any()
                    } else if show_queue_panel.get() {
                        let q = queue.get();
                        let cur_idx = current_index.get();
                        let playing = is_playing.get();
                        view! {
                            <aside class="panel">
                                <div class="ph">
                                    <h3>{s.next_up}</h3>
                                    <button on:click=move |_| {
                                        queue.set(Vec::new());
                                        current_index.set(None);
                                    }>{s.clear}</button>
                                </div>
                                <div class="panel-list">
                                    {q.clone().into_iter().enumerate().map(|(i, t)| {
                                        let is_cur = cur_idx == Some(i);
                                        let t_click = t.clone();
                                        let q_all = q.clone();
                                        let num_txt = if is_fa { to_persian_digits(&(i + 1).to_string()) } else { (i + 1).to_string() };
                                        view! {
                                            <button class=if is_cur { "q on" } else { "q" }
                                                on:click=move |_| play_track_in_queue(t_click.clone(), q_all.clone())>
                                                {if is_cur {
                                                    view! {
                                                        <div class=if playing { "eq" } else { "eq paused" }>
                                                            <i></i><i></i><i></i>
                                                        </div>
                                                    }.into_any()
                                                } else {
                                                    view! { <span class="n">{num_txt}</span> }.into_any()
                                                }}
                                                {if let Some(c) = t.cover_url.clone() {
                                                    view! { <img class="th" src=c alt="" /> }.into_any()
                                                } else {
                                                    view! { <div class="th none"><LucideIcon path=ICON_DISC size=20 /></div> }.into_any()
                                                }}
                                                <div style="min-width:0">
                                                    <b><bdi>{t.title.clone()}</bdi></b>
                                                    <small><bdi>{t.artist.clone()}</bdi></small>
                                                </div>
                                                <button
                                                    class="icon-btn"
                                                    on:click=move |ev| {
                                                        ev.stop_propagation();
                                                        show_lyrics_panel.set(false);
                                                        inspected_track.set(Some(t.clone()));
                                                    }
                                                >
                                                    <LucideIcon path=ICON_MORE size=16 />
                                                </button>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </aside>
                        }.into_any()
                    } else {
                        view! { <span></span> }.into_any()
                    }
                }}
            </div>

            // ── Bottom Player Bar (88px) ──
            <footer class="bar">
                <div class="now">
                    {move || {
                        let cur = active_track.get();
                        let liked = cur.as_ref().map(|t| prefs.get().liked_track_ids.contains(&t.id)).unwrap_or(false);
                        view! {
                            {if let Some(cov) = cur.as_ref().and_then(|t| t.cover_url.clone()) {
                                view! { <img class="th" src=cov alt="" /> }.into_any()
                            } else {
                                view! { <div class="th none"><LucideIcon path=ICON_DISC size=22 /></div> }.into_any()
                            }}
                            <div class="now-meta">
                                <b><bdi>{cur.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| "AURA".to_string())}</bdi></b>
                                <small><bdi>{cur.as_ref().map(|t| t.artist.clone()).unwrap_or_default()}</bdi></small>
                            </div>
                            <button
                                class=if liked { "icon-btn heart liked" } else { "icon-btn heart" }
                                disabled=cur.is_none()
                                on:click=move |_| {
                                    if let Some(t) = active_track.get_untracked() {
                                        toggle_like(t);
                                    }
                                }
                            >
                                <LucideIcon path=ICON_HEART size=18 filled=liked />
                            </button>
                        }
                    }}
                </div>

                <div class="ctl">
                    <div class="btns">
                        <button
                            class="icon-btn"
                            style=move || if is_shuffle.get() { "color:var(--accent)" } else { "" }
                            on:click=move |_| is_shuffle.update(|v| *v = !*v)
                        >
                            <LucideIcon path=ICON_SHUFFLE />
                        </button>
                        <button class="icon-btn" on:click=move |_| prev_track_action()>
                            <LucideIcon path=ICON_PREV />
                        </button>
                        <button class="play" on:click=move |_| {
                            if let Some(c) = audio_ref.get_value() {
                                if is_playing.get_untracked() {
                                    c.pause();
                                    is_playing.set(false);
                                } else {
                                    c.play();
                                    is_playing.set(true);
                                }
                            }
                        }>
                            {move || if is_playing.get() {
                                view! { <LucideIcon path=ICON_PAUSE size=18 filled=true /> }.into_any()
                            } else {
                                view! { <LucideIcon path=ICON_PLAY size=18 filled=true /> }.into_any()
                            }}
                        </button>
                        <button class="icon-btn" on:click=move |_| next_track_action()>
                            <LucideIcon path=ICON_NEXT />
                        </button>
                        <button
                            class="icon-btn"
                            style=move || if repeat_mode.get() != RepeatMode::Off { "color:var(--accent)" } else { "" }
                            on:click=move |_| {
                                repeat_mode.update(|m| {
                                    *m = match *m {
                                        RepeatMode::Off => RepeatMode::All,
                                        RepeatMode::All => RepeatMode::One,
                                        RepeatMode::One => RepeatMode::Off,
                                    };
                                });
                            }
                        >
                            <LucideIcon path=ICON_REPEAT />
                        </button>
                    </div>

                    <div class="seek">
                        <span>{move || fmt_time(position_sec.get(), prefs.get().app_language == "fa")}</span>
                        <div class="tr" on:click=move |ev: web_sys::MouseEvent| {
                            if let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                                let rect = el.get_bounding_client_rect();
                                let w = rect.width().max(1.0);
                                let is_rtl = prefs.get_untracked().app_language == "fa";
                                let raw = ((ev.client_x() as f64 - rect.left()) / w).clamp(0.0, 1.0);
                                let ratio = if is_rtl { 1.0 - raw } else { raw };
                                let target = ratio * duration_sec.get_untracked();
                                if let Some(c) = audio_ref.get_value() {
                                    c.seek(target);
                                    position_sec.set(target);
                                }
                            }
                        }>
                            <i style=move || {
                                let d = duration_sec.get().max(1.0);
                                let pct = ((position_sec.get() / d) * 100.0).clamp(0.0, 100.0);
                                format!("width:{pct:.1}%")
                            }></i>
                        </div>
                        <span>{move || fmt_time(duration_sec.get(), prefs.get().app_language == "fa")}</span>
                    </div>
                </div>

                <div class="rt">
                    <LucideIcon path=ICON_VOLUME />
                    <div class="tr" on:click=move |ev: web_sys::MouseEvent| {
                        if let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                            let rect = el.get_bounding_client_rect();
                            let w = rect.width().max(1.0);
                            let is_rtl = prefs.get_untracked().app_language == "fa";
                            let raw = ((ev.client_x() as f64 - rect.left()) / w).clamp(0.0, 1.0);
                            let v = if is_rtl { 1.0 - raw } else { raw };
                            volume.set(v);
                            if let Some(c) = audio_ref.get_value() {
                                c.set_volume(v);
                            }
                        }
                    }>
                        <i style=move || format!("width:{:.0}%", volume.get() * 100.0)></i>
                    </div>
                    <button
                        class="icon-btn"
                        style=move || if show_lyrics_panel.get() { "color:var(--accent)" } else { "" }
                        title=move || strings().lyrics
                        on:click=move |_| show_lyrics_panel.update(|v| *v = !*v)
                    >
                        <LucideIcon path=ICON_MIC />
                    </button>
                    <button
                        class="icon-btn"
                        style=move || if show_queue_panel.get() { "color:var(--t1)" } else { "" }
                        title=move || strings().next_up
                        on:click=move |_| {
                            show_lyrics_panel.set(false);
                            show_queue_panel.update(|v| *v = !*v);
                        }
                    >
                        <LucideIcon path=ICON_QUEUE />
                    </button>
                </div>
            </footer>

            // ── Modals (Settings, Profile, Replay, Playlists) ──
            {move || {
                let s = strings();
                let p = prefs.get();
                match active_modal.get() {
                    ActiveModal::None => view! { <span></span> }.into_any(),
                    ActiveModal::Settings => view! {
                        <div class="modal-backdrop" on:click=move |_| active_modal.set(ActiveModal::None)>
                            <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                                <div class="modal-head">
                                    <h3>{s.settings}</h3>
                                    <button class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>
                                        <LucideIcon path=ICON_X size=16 />
                                    </button>
                                </div>
                                <div class="modal-body">
                                    <div class="setting-row">
                                        <div>
                                            <b>{s.ir_net_shield}</b>
                                            <small style="color:var(--t2);display:block">{s.ir_net_desc}</small>
                                        </div>
                                        <button
                                            class=if p.is_national_net { "pill-toggle on" } else { "pill-toggle" }
                                            on:click=move |_| {
                                                prefs.update(|pr| pr.is_national_net = !pr.is_national_net);
                                                let cur = prefs.get_untracked();
                                                spawn_local(async move {
                                                    let _ = invoke_void("save_preferences", &PrefsArgs { prefs: cur }).await;
                                                });
                                            }
                                        >{if p.is_national_net { s.on } else { s.off }}</button>
                                    </div>

                                    <div class="setting-row">
                                        <b>{s.appearance}</b>
                                        <button
                                            class="pill-toggle"
                                            on:click=move |_| {
                                                prefs.update(|pr| pr.is_dark_theme = !pr.is_dark_theme);
                                                let cur = prefs.get_untracked();
                                                spawn_local(async move {
                                                    let _ = invoke_void("save_preferences", &PrefsArgs { prefs: cur }).await;
                                                });
                                            }
                                        >{if p.is_dark_theme { s.dark } else { s.light }}</button>
                                    </div>

                                    <div class="setting-row">
                                        <b>{s.language}</b>
                                        <button
                                            class="pill-toggle"
                                            on:click=move |_| {
                                                prefs.update(|pr| {
                                                    pr.app_language = if pr.app_language == "fa" { "en".to_string() } else { "fa".to_string() };
                                                });
                                                let cur = prefs.get_untracked();
                                                spawn_local(async move {
                                                    let _ = invoke_void("save_preferences", &PrefsArgs { prefs: cur }).await;
                                                });
                                            }
                                        >{if p.app_language == "fa" { "فارسی" } else { "English" }}</button>
                                    </div>

                                    <div class="setting-row">
                                        <div style="flex:1;min-width:0">
                                            <b>{if p.app_language == "fa" { "پروکسی Cloudflare Worker" } else { "Cloudflare Worker Proxy" }}</b>
                                            <input
                                                type="text"
                                                class="text-input"
                                                style="margin-top:6px;width:100%"
                                                prop:value=move || prefs.get().cf_worker_url
                                                on:change=move |ev| {
                                                    let val = event_target_value(&ev);
                                                    prefs.update(|pr| pr.cf_worker_url = val);
                                                    let cur = prefs.get_untracked();
                                                    spawn_local(async move {
                                                        let _ = invoke_void("save_preferences", &PrefsArgs { prefs: cur }).await;
                                                    });
                                                }
                                            />
                                        </div>
                                    </div>

                                    <div class="setting-row disabled">
                                        <div>
                                            <b>{s.spider_vpn}</b>
                                            <small style="color:var(--t3);display:block">{s.vpn_unavailable}</small>
                                        </div>
                                        <button class="pill-toggle" disabled=true>{s.off}</button>
                                    </div>

                                    <button class="btn sec" on:click=move |_| {
                                        spawn_local(async move {
                                            if let Ok(scanned) = invoke::<EmptyArgs, Vec<Track>>("scan_local_library", &EmptyArgs {}).await {
                                                local_tracks.set(scanned);
                                            }
                                        });
                                    }>{s.rescan_local}</button>
                                </div>
                            </div>
                        </div>
                    }.into_any(),
                    ActiveModal::Profile => view! {
                        <div class="modal-backdrop" on:click=move |_| active_modal.set(ActiveModal::None)>
                            <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                                <div class="modal-head">
                                    <h3>{s.profile_title}</h3>
                                    <button class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>
                                        <LucideIcon path=ICON_X size=16 />
                                    </button>
                                </div>
                                <div class="modal-body">
                                    <div class="setting-row">
                                        <b>{s.favorites}</b>
                                        <span>{p.liked_track_ids.len()}</span>
                                    </div>
                                    <div class="setting-row">
                                        <b>{s.saved_id}</b>
                                        <span>{p.downloaded_track_ids.len()}</span>
                                    </div>
                                    <div class="setting-row">
                                        <b>{s.playlists}</b>
                                        <span>{p.playlists_tracks_map_json.len()}</span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    }.into_any(),
                    ActiveModal::Replay => view! {
                        <div class="modal-backdrop" on:click=move |_| active_modal.set(ActiveModal::None)>
                            <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                                <div class="modal-head">
                                    <h3>{s.replay_title}</h3>
                                    <button class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>
                                        <LucideIcon path=ICON_X size=16 />
                                    </button>
                                </div>
                                <div class="modal-body">
                                    {p.artist_play_counts_json.into_iter().map(|(artist, cnt)| view! {
                                        <div class="setting-row">
                                            <b><bdi>{artist}</bdi></b>
                                            <span>{cnt}</span>
                                        </div>
                                    }).collect_view()}
                                </div>
                            </div>
                        </div>
                    }.into_any(),
                    ActiveModal::CreatePlaylist => view! {
                        <div class="modal-backdrop" on:click=move |_| active_modal.set(ActiveModal::None)>
                            <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                                <div class="modal-head">
                                    <h3>{s.new_playlist}</h3>
                                    <button class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>
                                        <LucideIcon path=ICON_X size=16 />
                                    </button>
                                </div>
                                <div class="modal-body">
                                    <input
                                        class="search-box"
                                        style="width:100%"
                                        type="text"
                                        placeholder=s.new_playlist
                                        prop:value=move || new_playlist_name.get()
                                        on:input=move |ev| new_playlist_name.set(event_target_value(&ev))
                                    />
                                    <button class="btn" on:click=move |_| {
                                        let name = new_playlist_name.get_untracked().trim().to_string();
                                        if !name.is_empty() {
                                            prefs.update(|pr| {
                                                pr.playlists_tracks_map_json.entry(name.clone()).or_default();
                                            });
                                            new_playlist_name.set(String::new());
                                            active_modal.set(ActiveModal::None);
                                            spawn_local(async move {
                                                let _ = invoke_void("create_playlist", &PlaylistNameArgs { name }).await;
                                            });
                                        }
                                    }>{s.create}</button>
                                </div>
                            </div>
                        </div>
                    }.into_any(),
                    ActiveModal::AddToPlaylist => view! {
                        <div class="modal-backdrop" on:click=move |_| active_modal.set(ActiveModal::None)>
                            <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                                <div class="modal-head">
                                    <h3>{s.add_to_playlist}</h3>
                                    <button class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>
                                        <LucideIcon path=ICON_X size=16 />
                                    </button>
                                </div>
                                <div class="modal-body">
                                    {p.playlists_tracks_map_json.keys().cloned().collect::<Vec<_>>().into_iter().map(|pl| {
                                        let pl_name = pl.clone();
                                        view! {
                                            <button class="setting-row" on:click=move |_| {
                                                if let Some(tr) = playlist_target_track.get_untracked() {
                                                    let n = pl_name.clone();
                                                    prefs.update(|pr| {
                                                        let entry = pr.playlists_tracks_map_json.entry(n.clone()).or_default();
                                                        if !entry.iter().any(|x| x.id == tr.id) {
                                                            entry.push(tr.clone());
                                                        }
                                                    });
                                                    active_modal.set(ActiveModal::None);
                                                    spawn_local(async move {
                                                        let _ = invoke_void("add_to_playlist", &AddToPlaylistArgs {
                                                            playlist_name: n,
                                                            track: tr,
                                                        }).await;
                                                    });
                                                }
                                            }>
                                                <b><bdi>{pl}</bdi></b>
                                                <LucideIcon path=ICON_PLUS size=16 />
                                            </button>
                                        }
                                    }).collect_view()}
                                    <button class="btn sec" on:click=move |_| active_modal.set(ActiveModal::CreatePlaylist)>
                                        {s.new_playlist}
                                    </button>
                                </div>
                            </div>
                        </div>
                    }.into_any(),
                }
            }}

            {move || toast_msg.get().map(|msg| view! { <div class="toast">{msg}</div> })}
        </div>
    }
}

fn render_track_row(
    index: usize,
    track: Track,
    pool: Vec<Track>,
    current: Option<Track>,
    playing: bool,
    prefs: &UserPreferences,
    is_fa: bool,
    on_play: impl Fn(Track, Vec<Track>) + Copy + 'static,
    on_like: impl Fn(Track) + Copy + 'static,
    on_save: impl Fn(Track) + Copy + 'static,
    on_playlist: impl Fn(Track) + Copy + 'static,
) -> impl IntoView {
    let is_cur = current.as_ref().map(|c| c.id == track.id).unwrap_or(false);
    let is_liked = prefs.liked_track_ids.contains(&track.id);
    let is_saved = prefs.downloaded_track_ids.contains(&track.id);
    let num = if is_fa { to_persian_digits(&index.to_string()) } else { index.to_string() };
    let dur_str = if is_fa { to_persian_digits(&track.duration_formatted()) } else { track.duration_formatted() };

    let t_play = track.clone();
    let t_like = track.clone();
    let t_save = track.clone();
    let t_pl = track.clone();

    view! {
        <div class=if is_cur { "track-row on" } else { "track-row" }>
            <button style="display:contents" on:click=move |_| on_play(t_play.clone(), pool.clone())>
                {if is_cur {
                    view! {
                        <div class=if playing { "eq" } else { "eq paused" }>
                            <i></i><i></i><i></i>
                        </div>
                    }.into_any()
                } else {
                    view! { <span class="n">{num}</span> }.into_any()
                }}
                {if let Some(cov) = track.cover_url.clone() {
                    view! { <img class="th" src=cov alt="" /> }.into_any()
                } else {
                    view! { <div class="th none"><LucideIcon path=ICON_DISC size=20 /></div> }.into_any()
                }}
                <div style="min-width:0;text-align:start">
                    <b><bdi>{track.title.clone()}</bdi></b>
                    <small><bdi>{track.artist.clone()}</bdi></small>
                </div>
            </button>
            <div class="row-acts">
                <button
                    class="icon-btn"
                    style=if is_liked { "color:var(--accent)" } else { "" }
                    on:click=move |_| on_like(t_like.clone())
                >
                    <LucideIcon path=ICON_HEART size=16 filled=is_liked />
                </button>
                <button
                    class="icon-btn"
                    style=if is_saved { "color:var(--t1)" } else { "" }
                    on:click=move |_| on_save(t_save.clone())
                >
                    <LucideIcon path=ICON_BOOKMARK size=16 filled=is_saved />
                </button>
                <button class="icon-btn" on:click=move |_| on_playlist(t_pl.clone())>
                    <LucideIcon path=ICON_MORE size=16 />
                </button>
            </div>
            <span class="dur">{dur_str}</span>
        </div>
    }
}
