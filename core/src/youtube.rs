use crate::http::{
    probe_client, shared_client, user_agent_for_stream_url, ANDROID_VR_UA, BROWSER_UA, IOS_YT_UA,
};
use async_trait::async_trait;
use futures::stream::{FuturesUnordered, StreamExt};
use rustypipe::client::{ClientType, RustyPipe};
use sepotify_shared::{MoodType, Track};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

const CACHE_TTL_SECS: u64 = 3 * 60 * 60;
const BOT_BLOCK_COOLDOWN_SECS: u64 = 2 * 60;

static YOUTUBE_1MB_CAPPED: AtomicBool = AtomicBool::new(false);
static CF_WORKER_URL: OnceLock<RwLock<String>> = OnceLock::new();

fn cf_worker_lock() -> &'static RwLock<String> {
    CF_WORKER_URL.get_or_init(|| {
        RwLock::new("https://sepotify-proxy.dadashtf.workers.dev".to_string())
    })
}

pub fn set_cf_worker_url(url: &str) {
    if let Ok(mut g) = cf_worker_lock().write() {
        *g = url.trim().trim_end_matches('/').to_string();
    }
}

pub fn cf_worker_proxy_url(target: &str) -> Option<String> {
    let base = cf_worker_lock().read().ok()?.clone();
    if base.is_empty() {
        return None;
    }
    Some(format!("{base}/?url={}", urlencoding::encode(target)))
}

pub fn mark_youtube_1mb_capped() {
    YOUTUBE_1MB_CAPPED.store(true, Ordering::Relaxed);
}

pub fn is_youtube_1mb_capped() -> bool {
    YOUTUBE_1MB_CAPPED.load(Ordering::Relaxed)
}

#[async_trait]
pub trait StreamSource: Send + Sync {
    fn name(&self) -> &'static str;
    async fn resolve_video_id(&self, video_id: &str) -> Option<String>;
}

#[derive(Clone)]
struct CachedStream {
    url: String,
    timestamp_secs: u64,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub async fn is_stream_playable(url: &str, user_agent: &str) -> bool {
    let p1_fut = probe_client()
        .get(url)
        .header("User-Agent", user_agent)
        .header("Range", "bytes=0-1")
        .send();

    if url.contains("googlevideo.com") {
        let p2_fut = probe_client()
            .get(url)
            .header("User-Agent", user_agent)
            .header("Range", "bytes=1048576-1064959")
            .send();
        let (res1, res2) = tokio::join!(p1_fut, p2_fut);
        let Ok(r) = res1 else {
            return false;
        };
        let status = r.status().as_u16();
        if status != 200 && status != 206 {
            return false;
        }
        let ct = r
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if ct.starts_with("text/") || ct.contains("json") || ct.contains("xml") {
            return false;
        }
        return matches!(
            res2,
            Ok(r2) if matches!(r2.status().as_u16(), 200 | 206 | 416)
        );
    }

    let Ok(r) = p1_fut.await else {
        return false;
    };
    let status = r.status().as_u16();
    if status != 200 && status != 206 {
        return false;
    }
    let ct = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    !(ct.starts_with("text/") || ct.contains("json") || ct.contains("xml"))
}

/// Primary `StreamSource` backed by `rustypipe` (pure Rust YouTube/YouTube Music Innertube client).
pub struct RustyPipeSource {
    client: RustyPipe,
}

impl RustyPipeSource {
    pub fn new() -> Self {
        Self {
            client: RustyPipe::new(),
        }
    }
}

#[async_trait]
impl StreamSource for RustyPipeSource {
    fn name(&self) -> &'static str {
        "rustypipe"
    }

    async fn resolve_video_id(&self, video_id: &str) -> Option<String> {
        // Try Ios first (no JS deobfuscation needed, fast startup), then Tv/Desktop/Android.
        let clients = [
            ClientType::Ios,
            ClientType::Tv,
            ClientType::Desktop,
            ClientType::Android,
        ];
        for client_type in clients {
            let Ok(player) = self.client.query().player_from_client(video_id, client_type).await else {
                continue;
            };
            let mut optimal: Option<(u32, String)> = None;
            let mut best_mp4: Option<(u32, String)> = None;
            let mut best_any: Option<(u32, String)> = None;

            for stream in &player.audio_streams {
                let url = stream.url.clone();
                if url.is_empty() {
                    continue;
                }
                let bitrate = stream.bitrate;
                let is_mp4 = stream.mime.starts_with("audio/mp4");
                if is_mp4 {
                    if (96_000..=165_000).contains(&bitrate)
                        && optimal.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true)
                    {
                        optimal = Some((bitrate, url.clone()));
                    }
                    if best_mp4.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                        best_mp4 = Some((bitrate, url.clone()));
                    }
                }
                if best_any.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                    best_any = Some((bitrate, url));
                }
            }

            let Some(chosen) = optimal.or(best_mp4).or(best_any).map(|(_, u)| u) else {
                continue;
            };

            if is_stream_playable(&chosen, user_agent_for_stream_url(&chosen)).await {
                crate::storage::append_log(&format!(
                    "RUSTYPIPE client={:?} c_param={}",
                    client_type,
                    chosen.split("c=").nth(1).and_then(|s| s.split('&').next()).unwrap_or("?")
                ));
                return Some(chosen);
            }
        }
        None
    }
}

struct InnertubeCfg {
    client_id: &'static str,
    client_name: &'static str,
    client_version: &'static str,
    user_agent: &'static str,
    os_name: &'static str,
    os_version: &'static str,
    android_sdk: Option<u32>,
    device_model: Option<&'static str>,
}

const INNERTUBE_CLIENTS: &[InnertubeCfg] = &[
    InnertubeCfg {
        client_id: "28",
        client_name: "ANDROID_VR",
        client_version: "1.60.19",
        user_agent: ANDROID_VR_UA,
        os_name: "Android",
        os_version: "12",
        android_sdk: Some(32),
        device_model: None,
    },
    InnertubeCfg {
        client_id: "5",
        client_name: "IOS",
        client_version: "20.10.4",
        user_agent: IOS_YT_UA,
        os_name: "iPhone",
        os_version: "18.3.2.22D82",
        android_sdk: None,
        device_model: Some("iPhone16,2"),
    },
];

/// Ported Kotlin `StreamResolver.resolveViaInnertube` (ANDROID_VR + IOS + probe verification).
pub struct InnertubeFallbackSource {
    last_bot_block: Arc<RwLock<u64>>,
}

#[async_trait]
impl StreamSource for InnertubeFallbackSource {
    fn name(&self) -> &'static str {
        "innertube"
    }

    async fn resolve_video_id(&self, video_id: &str) -> Option<String> {
        for cfg in INNERTUBE_CLIENTS {
            let mut client_obj = json!({
                "clientName": cfg.client_name,
                "clientVersion": cfg.client_version,
                "hl": "en",
                "gl": "US",
                "osName": cfg.os_name,
                "osVersion": cfg.os_version,
            });
            if let Some(sdk) = cfg.android_sdk {
                client_obj["androidSdkVersion"] = json!(sdk);
            }
            if let Some(model) = cfg.device_model {
                client_obj["deviceModel"] = json!(model);
            }
            let payload = json!({
                "videoId": video_id,
                "context": { "client": client_obj },
                "contentCheckOk": true,
                "racyCheckOk": true,
            });

            let resp = shared_client()
                .post("https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false")
                .header("Content-Type", "application/json")
                .header("User-Agent", cfg.user_agent)
                .header("X-YouTube-Client-Name", cfg.client_id)
                .header("X-YouTube-Client-Version", cfg.client_version)
                .json(&payload)
                .send()
                .await
                .ok();

            let Some(r) = resp else { continue };
            if !r.status().is_success() {
                continue;
            }
            let Ok(val) = r.json::<Value>().await else { continue };
            let status = val
                .pointer("/playabilityStatus/status")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if status != "OK" {
                if status == "LOGIN_REQUIRED" {
                    if let Ok(mut guard) = self.last_bot_block.write() {
                        *guard = now_secs();
                    }
                }
                continue;
            }

            let Some(formats) = val
                .pointer("/streamingData/adaptiveFormats")
                .and_then(|v| v.as_array())
            else {
                continue;
            };

            let mut optimal_mp4: Option<(i64, String)> = None;
            let mut best_mp4: Option<(i64, String)> = None;
            let mut best_any: Option<(i64, String)> = None;

            for f in formats {
                let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
                if !mime.starts_with("audio/") {
                    continue;
                }
                let url = f.get("url").and_then(|v| v.as_str()).unwrap_or("");
                if url.is_empty() {
                    continue;
                }
                let bitrate = f.get("bitrate").and_then(|v| v.as_i64()).unwrap_or(0);
                if mime.starts_with("audio/mp4") {
                    if (96_000..=165_000).contains(&bitrate)
                        && optimal_mp4.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true)
                    {
                        optimal_mp4 = Some((bitrate, url.to_string()));
                    }
                    if best_mp4.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                        best_mp4 = Some((bitrate, url.to_string()));
                    }
                }
                if best_any.as_ref().map(|(b, _)| bitrate > *b).unwrap_or(true) {
                    best_any = Some((bitrate, url.to_string()));
                }
            }

            if let Some(chosen) = optimal_mp4.or(best_mp4).or(best_any).map(|(_, u)| u) {
                if is_stream_playable(&chosen, cfg.user_agent).await {
                    return Some(chosen);
                }
            }
        }
        None
    }
}

pub struct InvidiousSource;

#[async_trait]
impl StreamSource for InvidiousSource {
    fn name(&self) -> &'static str {
        "invidious"
    }

    async fn resolve_video_id(&self, video_id: &str) -> Option<String> {
        let instances = [
            "https://yt.chocolatemoo53.com",
            "https://inv.nadeko.net",
            "https://invidious.nerdvpn.de",
            "https://yewtu.be",
            "https://invidious.f5.si",
        ];

        let mut futs = FuturesUnordered::new();
        for base in instances {
            let vid = video_id.to_string();
            futs.push(async move {
                let url = format!("{base}/api/v1/videos/{vid}?fields=adaptiveFormats");
                let resp = probe_client()
                    .get(&url)
                    .header("Accept", "application/json")
                    .header("User-Agent", BROWSER_UA)
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let json = resp.json::<Value>().await.ok()?;
                let formats = json.get("adaptiveFormats")?.as_array()?;
                let mut best_mp4: Option<(i64, String)> = None;
                let mut best_any: Option<(i64, String)> = None;
                for f in formats {
                    let typ = f.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if !typ.starts_with("audio/") {
                        continue;
                    }
                    let u = f.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    if u.is_empty() {
                        continue;
                    }
                    let br = f
                        .get("bitrate")
                        .and_then(|v| v.as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| v.as_i64()))
                        .unwrap_or(0);
                    if typ.starts_with("audio/mp4")
                        && best_mp4.as_ref().map(|(b, _)| br > *b).unwrap_or(true)
                    {
                        best_mp4 = Some((br, u.to_string()));
                    }
                    if best_any.as_ref().map(|(b, _)| br > *b).unwrap_or(true) {
                        best_any = Some((br, u.to_string()));
                    }
                }
                let candidate = best_mp4.or(best_any)?.1;
                if is_stream_playable(&candidate, BROWSER_UA).await {
                    Some(candidate)
                } else {
                    None
                }
            });
        }

        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(2500);
        while let Ok(Some(res)) = tokio::time::timeout_at(deadline, futs.next()).await {
            if res.is_some() {
                return res;
            }
        }
        None
    }
}

pub struct PipedSource;

#[async_trait]
impl StreamSource for PipedSource {
    fn name(&self) -> &'static str {
        "piped"
    }

    async fn resolve_video_id(&self, video_id: &str) -> Option<String> {
        let instances = [
            "https://api.piped.private.coffee",
            "https://pipedapi.kavin.rocks",
            "https://pipedapi.adminforge.de",
            "https://pipedapi.leptons.xyz",
        ];

        let mut futs = FuturesUnordered::new();
        for base in instances {
            let vid = video_id.to_string();
            futs.push(async move {
                let url = format!("{base}/streams/{vid}");
                let resp = probe_client()
                    .get(&url)
                    .header("Accept", "application/json")
                    .header("User-Agent", BROWSER_UA)
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let json = resp.json::<Value>().await.ok()?;
                let streams = json.get("audioStreams")?.as_array()?;
                let mut best_mp4: Option<(i64, String)> = None;
                let mut best_any: Option<(i64, String)> = None;
                for s in streams {
                    let u = s.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    if u.is_empty() {
                        continue;
                    }
                    let mime = s.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
                    let br = s.get("bitrate").and_then(|v| v.as_i64()).unwrap_or(0);
                    if mime.starts_with("audio/mp4")
                        && best_mp4.as_ref().map(|(b, _)| br > *b).unwrap_or(true)
                    {
                        best_mp4 = Some((br, u.to_string()));
                    }
                    if best_any.as_ref().map(|(b, _)| br > *b).unwrap_or(true) {
                        best_any = Some((br, u.to_string()));
                    }
                }
                let candidate = best_mp4.or(best_any)?.1;
                if is_stream_playable(&candidate, BROWSER_UA).await {
                    Some(candidate)
                } else {
                    None
                }
            });
        }

        let deadline2 = tokio::time::Instant::now() + std::time::Duration::from_millis(2500);
        while let Ok(Some(res)) = tokio::time::timeout_at(deadline2, futs.next()).await {
            if res.is_some() {
                return res;
            }
        }
        None
    }
}

pub struct CloudflareWorkerSource;

#[async_trait]
impl StreamSource for CloudflareWorkerSource {
    fn name(&self) -> &'static str {
        "cloudflare_worker"
    }

    async fn resolve_video_id(&self, video_id: &str) -> Option<String> {
        let Some(player_proxy_url) = cf_worker_proxy_url(
            "https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false",
        ) else {
            return None;
        };

        // Try IOS first, then ANDROID_VR via the Cloudflare Worker
        for cfg in [INNERTUBE_CLIENTS[1].client_id, INNERTUBE_CLIENTS[0].client_id] {
            let cfg_ref = INNERTUBE_CLIENTS.iter().find(|c| c.client_id == cfg)?;
            let mut client_obj = json!({
                "clientName": cfg_ref.client_name,
                "clientVersion": cfg_ref.client_version,
                "hl": "en",
                "gl": "US",
                "osName": cfg_ref.os_name,
                "osVersion": cfg_ref.os_version,
            });
            if let Some(sdk) = cfg_ref.android_sdk {
                client_obj["androidSdkVersion"] = json!(sdk);
            }
            if let Some(model) = cfg_ref.device_model {
                client_obj["deviceModel"] = json!(model);
            }
            let payload = json!({
                "videoId": video_id,
                "context": { "client": client_obj },
                "contentCheckOk": true,
                "racyCheckOk": true,
            });

            let Ok(r) = shared_client()
                .post(&player_proxy_url)
                .header("Content-Type", "application/json")
                .header("User-Agent", cfg_ref.user_agent)
                .header("X-YouTube-Client-Name", cfg_ref.client_id)
                .header("X-YouTube-Client-Version", cfg_ref.client_version)
                .json(&payload)
                .send()
                .await
            else {
                continue;
            };
            if !r.status().is_success() {
                continue;
            }
            let Ok(val) = r.json::<Value>().await else {
                continue;
            };
            if val.pointer("/playabilityStatus/status").and_then(|v| v.as_str()) != Some("OK") {
                continue;
            }
            let Some(formats) = val.pointer("/streamingData/adaptiveFormats").and_then(|v| v.as_array()) else {
                continue;
            };
            let mut best_mp4: Option<(i64, String)> = None;
            let mut best_any: Option<(i64, String)> = None;
            for f in formats {
                let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
                if !mime.starts_with("audio/") {
                    continue;
                }
                let url = f.get("url").and_then(|v| v.as_str()).unwrap_or("");
                if url.is_empty() {
                    continue;
                }
                let br = f.get("bitrate").and_then(|v| v.as_i64()).unwrap_or(0);
                if mime.starts_with("audio/mp4")
                    && best_mp4.as_ref().map(|(b, _)| br > *b).unwrap_or(true)
                {
                    best_mp4 = Some((br, url.to_string()));
                }
                if best_any.as_ref().map(|(b, _)| br > *b).unwrap_or(true) {
                    best_any = Some((br, url.to_string()));
                }
            }
            if let Some(chosen) = best_mp4.or(best_any).map(|(_, u)| u) {
                if let Some(proxied) = cf_worker_proxy_url(&chosen) {
                    if is_stream_playable(&proxied, cfg_ref.user_agent).await {
                        return Some(proxied);
                    }
                }
            }
        }
        None
    }
}

pub struct StreamResolver {
    sources: Vec<Arc<dyn StreamSource>>,
    last_bot_block: Arc<RwLock<u64>>,
    stream_cache: RwLock<HashMap<String, CachedStream>>,
    track_to_video_id: RwLock<HashMap<String, String>>,
}

static RESOLVER_INSTANCE: OnceLock<StreamResolver> = OnceLock::new();

impl StreamResolver {
    pub fn global() -> &'static Self {
        RESOLVER_INSTANCE.get_or_init(Self::new)
    }

    pub fn new() -> Self {
        let last_bot_block = Arc::new(RwLock::new(0));
        let sources: Vec<Arc<dyn StreamSource>> = vec![
            Arc::new(RustyPipeSource::new()),
            Arc::new(InnertubeFallbackSource {
                last_bot_block: last_bot_block.clone(),
            }),
            Arc::new(InvidiousSource),
            Arc::new(PipedSource),
            Arc::new(CloudflareWorkerSource),
        ];
        Self {
            sources,
            last_bot_block,
            stream_cache: RwLock::new(HashMap::new()),
            track_to_video_id: RwLock::new(HashMap::new()),
        }
    }

    pub fn clear_cache(&self) {
        YOUTUBE_1MB_CAPPED.store(false, Ordering::Relaxed);
        if let Ok(mut c) = self.stream_cache.write() {
            c.clear();
        }
        if let Ok(mut b) = self.last_bot_block.write() {
            *b = 0;
        }
    }

    fn track_key(artist: &str, title: &str) -> String {
        format!(
            "{}:::{}",
            artist.trim().to_lowercase(),
            title.trim().to_lowercase()
        )
    }

fn normalize_match_text(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ي' | 'ى' => 'ی',
            'ك' => 'ک',
            '\u{200c}' => ' ',
            _ if c.is_alphanumeric() => c.to_lowercase().next().unwrap_or(c),
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn meaningful_tokens(s: &str) -> Vec<String> {
    const NOISE: &[&str] = &[
        "official", "video", "audio", "lyrics", "lyric", "hd", "4k", "feat", "ft",
        "version", "the", "a", "an", "music", "visualizer",
    ];
    Self::normalize_match_text(s)
        .split_whitespace()
        .filter(|w| w.chars().count() >= 2 && !NOISE.contains(w))
        .map(str::to_string)
        .collect()
}

pub fn track_match_score(
    expected_artist: &str,
    expected_title: &str,
    cand_artist: &str,
    cand_title: &str,
) -> i32 {
    let exp_title_norm = Self::normalize_match_text(expected_title);
    let exp_artist_norm = Self::normalize_match_text(expected_artist);
    let cand_title_norm = Self::normalize_match_text(cand_title);
    let cand_combined = format!("{} {}", Self::normalize_match_text(cand_artist), cand_title_norm);

    let title_tokens = Self::meaningful_tokens(expected_title);
    let artist_tokens = Self::meaningful_tokens(expected_artist);

    let title_hits = title_tokens
        .iter()
        .filter(|t| cand_title_norm.contains(t.as_str()))
        .count();
    let artist_hits = artist_tokens
        .iter()
        .filter(|a| cand_combined.contains(a.as_str()))
        .count();

    if !title_tokens.is_empty() && title_hits == 0 {
        return 0;
    }
    if !artist_tokens.is_empty() && artist_hits == 0 {
        return 0;
    }

    let mut score = (title_hits as i32) * 10 + (artist_hits as i32) * 8;
    if !exp_title_norm.is_empty() && cand_title_norm.contains(&exp_title_norm) {
        score += 20;
    }
    if !exp_artist_norm.is_empty() && cand_combined.contains(&exp_artist_norm) {
        score += 15;
    }
    score
}

pub fn is_track_match(
    expected_artist: &str,
    expected_title: &str,
    cand_artist: &str,
    cand_title: &str,
) -> bool {
    Self::track_match_score(expected_artist, expected_title, cand_artist, cand_title) > 0
}

    pub async fn find_matching_video_ids(&self, artist: &str, title: &str) -> Vec<String> {
        let key = Self::track_key(artist, title);
        if let Ok(map) = self.track_to_video_id.read() {
            if let Some(vid) = map.get(&key) {
                return vec![vid.clone()];
            }
        }

        let query = format!("{artist} {title}").trim().to_string();
        let mut candidates: Vec<(i32, String)> = Vec::new();

        let rp = RustyPipe::new();
        if let Ok(res) = rp.query().music_search_tracks(&query).await {
            let items: Vec<_> = res.items.items.into_iter().take(10).collect();
            for item in &items {
                let cand_artist = item
                    .artists
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let score = Self::track_match_score(artist, title, &cand_artist, &item.name);
                if score > 0 {
                    candidates.push((score, item.id.clone()));
                }
            }
            candidates.sort_by(|a, b| b.0.cmp(&a.0));
            if candidates.is_empty() {
                for item in items.into_iter().take(3) {
                    candidates.push((1, item.id));
                }
            }
        }

        if !candidates.is_empty() {
            let mut out: Vec<String> = Vec::new();
            for (_, vid) in candidates {
                if !out.contains(&vid) {
                    out.push(vid);
                    if out.len() >= 3 {
                        break;
                    }
                }
            }
            return out;
        }

        if let Some(vid) = self.find_matching_video_id(artist, title).await {
            vec![vid]
        } else {
            Vec::new()
        }
    }

    pub async fn find_matching_video_id(&self, artist: &str, title: &str) -> Option<String> {
        let key = Self::track_key(artist, title);
        if let Ok(map) = self.track_to_video_id.read() {
            if let Some(vid) = map.get(&key) {
                return Some(vid.clone());
            }
        }

        let query = format!("{artist} {title}").trim().to_string();

        // 1. Prefer YouTube Music search so we match actual songs with artist + title metadata
        let rp = RustyPipe::new();
        if let Ok(res) = rp.query().music_search_tracks(&query).await {
            let items: Vec<_> = res.items.items.into_iter().take(10).collect();
            let best = items
                .iter()
                .filter_map(|item| {
                    let cand_artist = item
                        .artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let score = Self::track_match_score(artist, title, &cand_artist, &item.name);
                    if score > 0 {
                        Some((score, item.id.clone()))
                    } else {
                        None
                    }
                })
                .max_by_key(|(score, _)| *score);

            // If no same-script token matched (e.g. Latin "Hayedeh Jadoo" vs Persian "هایده جادو"),
            // trust YouTube Music's top music track result rather than falling back to unrelated providers.
            let chosen = best.map(|(_, vid)| vid).or_else(|| {
                items.into_iter().next().map(|item| item.id)
            });

            if let Some(vid) = chosen {
                if let Ok(mut map) = self.track_to_video_id.write() {
                    map.insert(key, vid.clone());
                }
                return Some(vid);
            }
        }

        // 2. Fallback: YouTube Innertube search with title verification
        let web_query = format!("{query} audio");
        let payload = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20240101.00.00",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "query": web_query
        });

        let resp = shared_client()
            .post("https://www.youtube.com/youtubei/v1/search")
            .header("Content-Type", "application/json")
            .header("User-Agent", BROWSER_UA)
            .json(&payload)
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let text = resp.text().await.ok()?;
        let vr_re = regex::Regex::new(
            r#""videoRenderer":\{"videoId":"([a-zA-Z0-9_-]{11})".*?"title":\{"runs":\[\{"text":"([^"]+)""#,
        )
        .ok()?;
        let found = vr_re
            .captures_iter(&text)
            .take(8)
            .filter_map(|c| {
                let vid = c.get(1)?.as_str().to_string();
                let cand_title = c.get(2)?.as_str();
                let score = Self::track_match_score(artist, title, "", cand_title);
                if score > 0 {
                    Some((score, vid))
                } else {
                    None
                }
            })
            .max_by_key(|(score, _)| *score)
            .map(|(_, vid)| vid);

        if let Some(ref vid) = found {
            if let Ok(mut map) = self.track_to_video_id.write() {
                map.insert(key, vid.clone());
            }
        }
        found
    }

    pub async fn resolve_via_audius(artist: &str, title: &str) -> Option<String> {
        let raw_q = format!("{artist} {title}");
        let q = urlencoding::encode(raw_q.trim());
        let url = format!(
            "https://discoveryprovider.audius.co/v1/tracks/search?query={q}&app_name=Sepotify"
        );
        let resp = shared_client()
            .get(&url)
            .header("Accept", "application/json")
            .header("User-Agent", BROWSER_UA)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let json = resp.json::<Value>().await.ok()?;
        let items = json.pointer("/data")?.as_array()?;
        for item in items.iter().take(5) {
            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let cand_title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let cand_artist = item
                .pointer("/user/name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !id.is_empty() && Self::is_track_match(artist, title, cand_artist, cand_title) {
                return Some(format!(
                    "https://discoveryprovider.audius.co/v1/tracks/{id}/stream?app_name=Sepotify"
                ));
            }
        }
        None
    }

    pub async fn resolve_stream_url(&self, identifier: &str, force_refresh: bool) -> Option<String> {
        let trimmed = identifier.trim().trim_start_matches("yt-");
        if trimmed.is_empty() {
            return None;
        }

        let mut candidate_ids: Vec<String> = vec![trimmed.to_string()];
        let mut parsed_artist = String::new();
        let mut parsed_title = String::new();

        if trimmed.starts_with("itunes-") || trimmed.contains("artist=") || trimmed.contains("title=")
        {
            let query_part = trimmed.split('?').nth(1).unwrap_or("");
            for pair in query_part.split('&') {
                let mut it = pair.splitn(2, '=');
                let k = it.next().unwrap_or("");
                let v = it.next().unwrap_or("");
                let decoded = urlencoding::decode(v).map(|s| s.into_owned()).unwrap_or_default();
                if k == "artist" {
                    parsed_artist = decoded;
                } else if k == "title" {
                    parsed_title = decoded;
                }
            }

            if force_refresh {
                if let Ok(mut map) = self.track_to_video_id.write() {
                    map.remove(&Self::track_key(&parsed_artist, &parsed_title));
                }
            }

            candidate_ids = self
                .find_matching_video_ids(&parsed_artist, &parsed_title)
                .await;
            if candidate_ids.is_empty() {
                if !parsed_title.is_empty() {
                    return Self::resolve_via_audius(&parsed_artist, &parsed_title).await;
                }
                return None;
            }
        }

        for video_id in candidate_ids {
            if !force_refresh {
                if let Ok(cache) = self.stream_cache.read() {
                    if let Some(entry) = cache.get(&video_id) {
                        if now_secs().saturating_sub(entry.timestamp_secs) < CACHE_TTL_SECS {
                            return Some(entry.url.clone());
                        }
                    }
                }
            } else if let Ok(mut cache) = self.stream_cache.write() {
                cache.remove(&video_id);
            }

            let recently_bot_blocked = self
                .last_bot_block
                .read()
                .map(|ts| now_secs().saturating_sub(*ts) < BOT_BLOCK_COOLDOWN_SECS)
                .unwrap_or(false);

            for src in &self.sources {
                if recently_bot_blocked && src.name() == "innertube" {
                    continue;
                }
                if let Some(url) = src.resolve_video_id(&video_id).await {
                    crate::storage::append_log(&format!("RESOLVED vid={video_id} via={}", src.name()));
                    if !parsed_title.is_empty() {
                        if let Ok(mut map) = self.track_to_video_id.write() {
                            map.insert(Self::track_key(&parsed_artist, &parsed_title), video_id.clone());
                        }
                    }
                    if let Ok(mut cache) = self.stream_cache.write() {
                        cache.insert(
                            video_id.clone(),
                            CachedStream {
                                url: url.clone(),
                                timestamp_secs: now_secs(),
                            },
                        );
                    }
                    return Some(url);
                }
            }

            if recently_bot_blocked {
                if let Some(url) = self.sources[0].resolve_video_id(&video_id).await {
                    if let Ok(mut cache) = self.stream_cache.write() {
                        cache.insert(
                            video_id,
                            CachedStream {
                                url: url.clone(),
                                timestamp_secs: now_secs(),
                            },
                        );
                    }
                    return Some(url);
                }
            }
        }

        if !parsed_title.is_empty() {
            return Self::resolve_via_audius(&parsed_artist, &parsed_title).await;
        }
        None
    }
}

fn track_item_to_track(item: rustypipe::model::TrackItem) -> Track {
    let artist = item
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let cover = item.cover.iter()
        .max_by_key(|c| u64::from(c.width) * u64::from(c.height))
        .map(|c| c.url.clone());
    Track {
        id: format!("yt-{}", item.id),
        title: item.name,
        artist: if artist.is_empty() {
            "YouTube Music".to_string()
        } else {
            artist
        },
        album: item
            .album
            .map(|a| a.name)
            .unwrap_or_else(|| "YouTube Music".to_string()),
        duration: item.duration.map(|d| d as i32).unwrap_or(180),
        url: format!("https://www.youtube.com/watch?v={}", item.id),
        cover_url: cover,
        gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
        mood: MoodType::Chill,
        is_liked: false,
        is_downloaded: false,
        collection: "YouTube Music".to_string(),
        date_added: 0,
        is_national_net: false,
    }
}

/// YouTube Music search fallback via `rustypipe` (pure Rust).
pub async fn search_youtube_music_songs(query: &str) -> Vec<Track> {
    let rp = RustyPipe::new();
    let Ok(res) = rp.query().music_search_tracks(query).await else {
        return Vec::new();
    };
    res.items
        .items
        .into_iter()
        .take(15)
        .map(track_item_to_track)
        .collect()
}

/// Fetches popular/trending YouTube Music tracks and shuffles them so every launch differs.
pub async fn fetch_youtube_popular_tracks() -> Vec<Track> {
    use rand::prelude::IndexedRandom;
    use rand::seq::SliceRandom;
    use std::collections::HashSet;

    let rp = RustyPipe::new();
    let mut tracks: Vec<Track> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    if let Ok(charts) = rp.query().music_charts(None).await {
        for item in charts
            .top_tracks
            .into_iter()
            .chain(charts.trending_tracks.into_iter())
        {
            let t = track_item_to_track(item);
            if seen_ids.insert(t.id.clone()) {
                tracks.push(t);
            }
        }
    }

    if tracks.is_empty() {
        const FALLBACK_QUERIES: &[&str] = &[
            "Top Global Songs",
            "YouTube Music Hits",
            "Billboard Hot 100",
            "Viral Hits",
            "Trending Pop Songs",
        ];
        let query = {
            let mut rng = rand::rng();
            FALLBACK_QUERIES
                .choose(&mut rng)
                .copied()
                .unwrap_or("Top Global Songs")
        };
        tracks = search_youtube_music_songs(query).await;
    }

    if !tracks.is_empty() {
        let mut rng = rand::rng();
        tracks.shuffle(&mut rng);
        tracks.truncate(15);
    }

    tracks
}
