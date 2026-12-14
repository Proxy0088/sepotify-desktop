use crate::http::shared_client;
use regex::Regex;
use sepotify_shared::{LyricLine, TrackLyrics};
use serde_json::Value;
use std::sync::OnceLock;

static SYNCED_RE: OnceLock<Regex> = OnceLock::new();
static PAREN_RE: OnceLock<Regex> = OnceLock::new();
static BRACKET_RE: OnceLock<Regex> = OnceLock::new();
static TOPIC_RE: OnceLock<Regex> = OnceLock::new();
static OFFICIAL_RE: OnceLock<Regex> = OnceLock::new();
static NOISE_RE: OnceLock<Regex> = OnceLock::new();

pub fn normalize_artist(raw: &str) -> String {
    let paren = PAREN_RE.get_or_init(|| Regex::new(r"\(.*?\)").unwrap());
    let topic = TOPIC_RE.get_or_init(|| Regex::new(r"(?i)\s*-\s*Topic").unwrap());
    let official = OFFICIAL_RE.get_or_init(|| Regex::new(r"(?i)\s*Official.*").unwrap());

    let a = paren.replace_all(raw, "");
    let a = topic.replace_all(&a, "");
    let a = official.replace_all(&a, "").trim().to_string();
    if a.eq_ignore_ascii_case("weekend") || a.eq_ignore_ascii_case("the weekend") {
        "The Weeknd".to_string()
    } else {
        a
    }
}

pub fn normalize_title(raw: &str) -> String {
    let paren = PAREN_RE.get_or_init(|| Regex::new(r"\(.*?\)").unwrap());
    let bracket = BRACKET_RE.get_or_init(|| Regex::new(r"\[.*?\]").unwrap());
    let noise = NOISE_RE.get_or_init(|| {
        Regex::new(r"(?i)(official\s*(music\s*)?video|music\s*video|video\s*clip|lyric\s*video|lyrics?|audio|موزیک\s*ویدیو|ویدیو\s*کلیپ)").unwrap()
    });

    let t = paren.replace_all(raw, "");
    let t = bracket.replace_all(&t, "");
    noise.replace_all(&t, "").trim().to_string()
}

pub fn parse_synced_lines(synced: &str) -> Vec<LyricLine> {
    let re = SYNCED_RE.get_or_init(|| Regex::new(r"\[(\d{2}):(\d{2}(?:\.\d+)?)\](.*)").unwrap());
    let mut out = Vec::new();
    for raw in synced.lines() {
        if let Some(caps) = re.captures(raw) {
            let mins: f32 = caps.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(0.0);
            let secs: f32 = caps.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0.0);
            let text = caps.get(3).map(|m| m.as_str().trim()).unwrap_or("").to_string();
            if !text.is_empty() {
                let time_sec = mins * 60.0 + secs;
                let time_ms = (time_sec * 1000.0) as i64;
                out.push(LyricLine {
                    time_sec,
                    time_ms,
                    text,
                });
            }
        }
    }
    out
}

fn parse_candidate(obj: &Value) -> Option<TrackLyrics> {
    if obj.get("instrumental").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    let synced = obj
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("null"));
    let plain = obj
        .get("plainLyrics")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("null"))
        .map(str::to_string);

    if let Some(s) = synced {
        let lines = parse_synced_lines(s);
        if !lines.is_empty() {
            return Some(TrackLyrics {
                is_synced: true,
                lines,
                plain_lyrics: plain,
            });
        }
    }

    if let Some(p) = plain {
        let raw_lines: Vec<&str> = p.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if raw_lines.is_empty() {
            return None;
        }
        let lines = raw_lines
            .into_iter()
            .enumerate()
            .map(|(idx, txt)| LyricLine {
                time_sec: (idx * 4) as f32,
                time_ms: (idx * 4000) as i64,
                text: txt.to_string(),
            })
            .collect();
        return Some(TrackLyrics {
            is_synced: false,
            lines,
            plain_lyrics: Some(p),
        });
    }

    None
}

fn pick_best_from_search_results(
    arr: &[Value],
    target_artist: &str,
    duration_sec: i32,
) -> Option<TrackLyrics> {
    let mut best_score = i32::MIN;
    let mut best: Option<TrackLyrics> = None;
    let target_artist_lower = target_artist.to_lowercase();

    for item in arr {
        if item.get("instrumental").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let synced = item
            .get("syncedLyrics")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        let plain = item
            .get("plainLyrics")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if synced.is_empty() && plain.is_empty() {
            continue;
        }

        let item_duration = item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) as i32;
        let item_artist = item
            .get("artistName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();

        let mut score = 0;
        let has_sync = !synced.is_empty();
        if has_sync {
            score += 1500;
        }
        if duration_sec > 0 && item_duration > 0 {
            let diff = (item_duration - duration_sec).abs();
            score += match diff {
                0..=3 => 600,
                4..=8 => 350,
                9..=18 => 100,
                _ => -((diff * 20).min(800)),
            };
        }
        if !target_artist_lower.is_empty()
            && (item_artist.contains(&target_artist_lower)
                || target_artist_lower.contains(&item_artist))
        {
            score += 400;
        }
        if item.get("hasWordSync").and_then(|v| v.as_bool()).unwrap_or(false) {
            score += 200;
        }
        if has_sync {
            let lines = parse_synced_lines(synced);
            if let Some(first) = lines.first() {
                if (5.0..=38.0).contains(&first.time_sec) {
                    score += 200;
                } else if first.time_sec > 45.0 && (150..=320).contains(&duration_sec) {
                    score -= 300;
                }
            }
        }

        if score > best_score {
            if let Some(parsed) = parse_candidate(item) {
                best_score = score;
                best = Some(parsed);
            }
        }
    }

    best
}

async fn fetch_json(url: &str) -> Option<Value> {
    let resp = shared_client()
        .get(url)
        .header("User-Agent", "Sepotify/1.0 (Windows)")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

pub async fn get_lyrics(artist: &str, title: &str, duration_sec: i32) -> Option<TrackLyrics> {
    let clean_artist = normalize_artist(artist);
    let clean_title = normalize_title(title);
    let enc_artist = urlencoding::encode(&clean_artist);
    let enc_title = urlencoding::encode(&clean_title);

    // Tier 1: Direct lookup with duration
    if duration_sec > 0 {
        let url = format!(
            "https://lrclib.net/api/get?artist_name={enc_artist}&track_name={enc_title}&duration={duration_sec}"
        );
        if let Some(val) = fetch_json(&url).await {
            if let Some(cand) = parse_candidate(&val) {
                if cand.is_synced {
                    return Some(cand);
                }
            }
        }
    }

    // Tier 2: track_name + artist_name search
    let url2 = format!(
        "https://lrclib.net/api/search?track_name={enc_title}&artist_name={enc_artist}"
    );
    if let Some(Value::Array(arr)) = fetch_json(&url2).await {
        if let Some(best) = pick_best_from_search_results(&arr, &clean_artist, duration_sec) {
            return Some(best);
        }
    }

    // Tier 3: general q search
    let raw_q = format!("{clean_title} {clean_artist}");
    let q = urlencoding::encode(&raw_q);
    let url3 = format!("https://lrclib.net/api/search?q={q}");
    if let Some(Value::Array(arr)) = fetch_json(&url3).await {
        if let Some(best) = pick_best_from_search_results(&arr, &clean_artist, duration_sec) {
            return Some(best);
        }
    }

    // Tier 4: direct get without duration
    let url4 = format!(
        "https://lrclib.net/api/get?artist_name={enc_artist}&track_name={enc_title}"
    );
    if let Some(val) = fetch_json(&url4).await {
        if let Some(cand) = parse_candidate(&val) {
            return Some(cand);
        }
    }

    None
}
