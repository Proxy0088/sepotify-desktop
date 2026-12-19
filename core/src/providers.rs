use crate::http::{probe_client, shared_client, DESKTOP_UA};
use crate::youtube::{search_youtube_music_songs, StreamResolver};
use regex::Regex;
use sepotify_shared::{MoodType, Track};
use serde_json::Value;
use std::collections::HashSet;

pub fn is_persian_text(text: &str) -> bool {
    text.chars().any(|c| {
        let code = c as u32;
        (0x0600..=0x06FF).contains(&code)
            || (0x0750..=0x077F).contains(&code)
            || (0x08A0..=0x08FF).contains(&code)
    })
}

fn decode_html_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}

pub fn verified_iran_tracks() -> Vec<Track> {
    vec![
        Track {
            id: "iran-verified-1".to_string(),
            title: "Bi To Hargez".to_string(),
            artist: "Shadmehr Aghili".to_string(),
            album: "Golden Hits".to_string(),
            duration: 254,
            url: "https://archive.org/download/ShadmehrAghili-BiToHargez_12/ShadmehrAghili-BiToHargez.mp3".to_string(),
            cover_url: Some("https://archive.org/services/img/ShadmehrAghili-BiToHargez_12".to_string()),
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::FeelsGood,
            is_liked: false,
            is_downloaded: false,
            collection: "National Net".to_string(),
            date_added: 0,
            is_national_net: true,
        },
        Track {
            id: "iran-verified-2".to_string(),
            title: "Kheyli Delam Azat Pore".to_string(),
            artist: "Mohsen Yeganeh".to_string(),
            album: "Rage Khab".to_string(),
            duration: 242,
            url: "https://archive.org/download/MohsenYeganeh-KheyliDelamAzatPore/MohsenYeganeh-KheyliDelamAzatPore.mp3".to_string(),
            cover_url: Some("https://archive.org/services/img/MohsenYeganeh-KheyliDelamAzatPore".to_string()),
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::Chill,
            is_liked: false,
            is_downloaded: false,
            collection: "National Net".to_string(),
            date_added: 0,
            is_national_net: true,
        },
        Track {
            id: "iran-verified-3".to_string(),
            title: "Ghorshaye Khab Avar".to_string(),
            artist: "Mohsen Yeganeh".to_string(),
            album: "Hobab".to_string(),
            duration: 218,
            url: "https://archive.org/download/MohsenYeganeh-GhorshayeKhabAvar/MohsenYeganeh-GhorshayeKhabAvar.mp3".to_string(),
            cover_url: Some("https://archive.org/services/img/MohsenYeganeh-GhorshayeKhabAvar".to_string()),
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::Focus,
            is_liked: false,
            is_downloaded: false,
            collection: "National Net".to_string(),
            date_added: 0,
            is_national_net: true,
        },
        Track {
            id: "iran-verified-4".to_string(),
            title: "Pare Parvaz".to_string(),
            artist: "Shadmehr Aghili".to_string(),
            album: "Pare Parvaz".to_string(),
            duration: 236,
            url: "https://archive.org/download/Shadmehr_Aghili_-_Pare_Parvaz/01_Pare_Parvaz.mp3".to_string(),
            cover_url: Some("https://archive.org/services/img/Shadmehr_Aghili_-_Pare_Parvaz".to_string()),
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::Chill,
            is_liked: false,
            is_downloaded: false,
            collection: "National Net".to_string(),
            date_added: 0,
            is_national_net: true,
        },
    ]
}

pub async fn search(query: &str, is_national_net: bool) -> Vec<Track> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    if is_national_net {
        let results = search_ir_net_all_sources(trimmed).await;
        if !results.is_empty() {
            return results;
        }
        let q = trimmed.to_lowercase();
        return verified_iran_tracks()
            .into_iter()
            .filter(|t| {
                t.title.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
            })
            .collect();
    }

    let itunes = search_itunes(trimmed, 15).await;
    if !itunes.is_empty() {
        return itunes;
    }

    search_youtube_music_songs(trimmed).await
}

pub async fn search_itunes(query: &str, limit: usize) -> Vec<Track> {
    let enc = urlencoding::encode(query.trim());
    let url = format!("https://itunes.apple.com/search?term={enc}&entity=song&limit={limit}");
    let resp = match shared_client()
        .get(&url)
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => {
            let Some(cf_url) = crate::youtube::cf_worker_proxy_url(&url) else {
                return Vec::new();
            };
            let Ok(r2) = shared_client()
                .get(&cf_url)
                .header("User-Agent", DESKTOP_UA)
                .send()
                .await
            else {
                return Vec::new();
            };
            if !r2.status().is_success() {
                return Vec::new();
            }
            r2
        }
    };
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(arr) = json.get("results").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    arr.iter()
        .filter_map(|item| {
            let track_id = item.get("trackId")?.as_i64()?;
            let title = item.get("trackName")?.as_str()?.trim().to_string();
            let artist = item.get("artistName")?.as_str()?.trim().to_string();
            if title.is_empty() || artist.is_empty() {
                return None;
            }
            let album = item
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("Single")
                .to_string();
            let cover = item
                .get("artworkUrl100")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.replace("100x100bb.jpg", "600x600bb.jpg"));
            let dur_ms = item
                .get("trackTimeMillis")
                .and_then(|v| v.as_i64())
                .unwrap_or(210_000);
            let duration = ((dur_ms / 1000) as i32).max(40);

            Some(Track {
                id: format!("itunes-{track_id}"),
                title,
                artist,
                album,
                duration,
                url: String::new(),
                cover_url: cover,
                gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
                mood: MoodType::Chill,
                is_liked: false,
                is_downloaded: false,
                collection: "Official Track".to_string(),
                date_added: 0,
                is_national_net: false,
            })
        })
        .collect()
}

pub async fn search_ir_net_all_sources(query: &str) -> Vec<Track> {
    let is_persian = is_persian_text(query);
    let (musicdel, musics_fa, saavn, audius, archive) = tokio::join!(
        search_musicdel(query),
        search_musics_fa(query, 10),
        search_saavn_open(query, 12),
        search_audius_open(query, 10),
        search_archive_org_audio(query, 4),
    );

    let ordered: Vec<Track> = if is_persian {
        musicdel
            .into_iter()
            .chain(musics_fa)
            .chain(saavn)
            .chain(audius)
            .chain(archive)
            .collect()
    } else {
        saavn
            .into_iter()
            .chain(audius)
            .chain(musicdel)
            .chain(musics_fa)
            .chain(archive)
            .collect()
    };

    let mut seen = HashSet::new();
    ordered
        .into_iter()
        .filter(|t| {
            let key = format!(
                "{}:::{}",
                t.title.trim().to_lowercase(),
                t.artist.trim().to_lowercase()
            );
            seen.insert(key)
        })
        .collect()
}

pub async fn search_musicdel(query: &str) -> Vec<Track> {
    let enc = urlencoding::encode(query.trim());
    let url = format!("https://musicdel.ir/wp-content/themes/musicdel2/api/suggest.php?q={enc}");
    let Ok(resp) = probe_client()
        .get(&url)
        .header("User-Agent", DESKTOP_UA)
        .header("Referer", "https://musicdel.ir/")
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(Value::Array(arr)) = resp.json::<Value>().await else {
        return Vec::new();
    };

    let prefix_re = Regex::new(r"(?i)^دانلود آهنگ\s*").unwrap();
    let thumb_re = Regex::new(r"-\d+x\d+(\.[a-zA-Z0-9]+)$").unwrap();
    let id_re = Regex::new(r"single-tracks/(\d+)").unwrap();

    let mut seen = HashSet::new();
    let mut tracks = Vec::new();

    for (i, item) in arr.iter().enumerate() {
        let post_url = item.get("u").and_then(|v| v.as_str()).unwrap_or("");
        let typ = item.get("tp").and_then(|v| v.as_str()).unwrap_or("");
        if post_url.is_empty()
            || typ == "artist"
            || post_url.contains("/artist/")
            || post_url.contains("/tag/")
            || !seen.insert(post_url.to_string())
        {
            continue;
        }
        let raw_title = item.get("t").and_then(|v| v.as_str()).unwrap_or("");
        let title = prefix_re.replace(raw_title, "").trim().to_string();
        let artist = item.get("a").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let raw_img = item.get("img").and_then(|v| v.as_str()).unwrap_or("");
        let cover_url = if raw_img.is_empty() {
            None
        } else {
            Some(thumb_re.replace(raw_img, "$1").to_string())
        };
        let id = id_re
            .captures(post_url)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| format!("{i}"));

        tracks.push(Track {
            id: format!("musicdel-{id}"),
            title: if title.is_empty() {
                "Single Track".to_string()
            } else {
                title
            },
            artist: if artist.is_empty() {
                "Artist".to_string()
            } else {
                artist
            },
            album: "MusicDel Original".to_string(),
            duration: 210,
            url: post_url.to_string(),
            cover_url,
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::Chill,
            is_liked: false,
            is_downloaded: false,
            collection: "National Net".to_string(),
            date_added: 0,
            is_national_net: true,
        });
    }

    tracks
}

pub async fn resolve_musicdel_mp3(post_url: &str) -> Option<String> {
    if post_url.to_lowercase().contains(".mp3") {
        return Some(post_url.to_string());
    }
    let resp = shared_client()
        .get(post_url)
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let html = resp.text().await.ok()?;
    let mp3_re = Regex::new(r#"(?i)https?://[^"'\s<>]+\.mp3"#).ok()?;
    let matches: Vec<&str> = mp3_re.find_iter(&html).map(|m| m.as_str()).collect();
    matches
        .iter()
        .copied()
        .find(|u| u.contains("320"))
        .or_else(|| matches.first().copied())
        .map(str::to_string)
}

pub async fn search_musics_fa(query: &str, limit: usize) -> Vec<Track> {
    let enc = urlencoding::encode(query.trim());
    let url = format!("https://musics-fa.com/wp-json/wp/v2/posts?search={enc}&per_page={limit}&_embed");
    let Ok(resp) = probe_client()
        .get(&url)
        .header("Accept", "application/json")
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(Value::Array(arr)) = resp.json::<Value>().await else {
        return Vec::new();
    };

    let mp3_re = Regex::new(r#"(?i)https?://[^"'\s<>]+\.mp3"#).unwrap();
    let tag_re = Regex::new(r"<[^>]+>").unwrap();
    let prefix_re = Regex::new(r"^(دانلود آهنگ جدید|دانلود آهنگ|دانلود موزیک|دانلود ریمیکس)\s*").unwrap();

    let mut tracks = Vec::new();
    for (i, post) in arr.iter().enumerate() {
        let id = post.get("id").and_then(|v| v.as_i64()).unwrap_or(i as i64);
        let content_html = post
            .pointer("/content/rendered")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let mp3s: Vec<&str> = mp3_re.find_iter(content_html).map(|m| m.as_str()).collect();
        if mp3s.is_empty() {
            continue;
        }
        let best_mp3 = mp3s
            .iter()
            .copied()
            .find(|u| u.contains("320"))
            .unwrap_or(mp3s[0]);

        let raw_title = decode_html_entities(
            post.pointer("/title/rendered")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        );
        let stripped = tag_re.replace_all(&raw_title, "").trim().to_string();
        let clean_title = prefix_re.replace(&stripped, "").trim().to_string();
        let file_name = best_mp3
            .rsplit('/')
            .next()
            .unwrap_or("")
            .split(".mp3")
            .next()
            .unwrap_or("")
            .replace("%20", " ");
        let artist = if let Some((left, _)) = file_name.split_once(" - ") {
            left.trim().to_string()
        } else {
            "Musics-Fa".to_string()
        };
        let cover_url = post
            .pointer("/_embedded/wp:featuredmedia/0/source_url")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("http"))
            .map(str::to_string);

        tracks.push(Track {
            id: format!("musicsfa-{id}"),
            title: if clean_title.is_empty() {
                "Musics-Fa Track".to_string()
            } else {
                clean_title
            },
            artist: if artist.is_empty() {
                "Musics-Fa".to_string()
            } else {
                artist
            },
            album: "Musics-Fa".to_string(),
            duration: 210,
            url: best_mp3.to_string(),
            cover_url,
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::Chill,
            is_liked: false,
            is_downloaded: false,
            collection: "Musics-Fa".to_string(),
            date_added: 0,
            is_national_net: true,
        });
    }
    tracks
}

pub async fn search_saavn_open(query: &str, limit: usize) -> Vec<Track> {
    let enc = urlencoding::encode(query.trim());
    let url = format!("https://jiosaavn-api-privatecvc2.vercel.app/search/songs?query={enc}&limit={limit}");
    let Ok(resp) = probe_client()
        .get(&url)
        .header("Accept", "application/json")
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(results) = json.pointer("/data/results").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    results
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let dl_arr = item.get("downloadUrl")?.as_array()?;
            let best_url = dl_arr
                .iter()
                .rev()
                .filter_map(|d| d.get("link").and_then(|v| v.as_str()))
                .find(|l| l.starts_with("http"))?
                .to_string();

            let cover_url = item
                .get("image")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .rev()
                        .filter_map(|img| img.get("link").and_then(|v| v.as_str()))
                        .find(|l| l.starts_with("http"))
                        .map(str::to_string)
                });

            let title = decode_html_entities(item.get("name").and_then(|v| v.as_str()).unwrap_or("Unknown"));
            let artist = decode_html_entities(item.get("primaryArtists").and_then(|v| v.as_str()).unwrap_or("Artist"));
            let album = decode_html_entities(item.pointer("/album/name").and_then(|v| v.as_str()).unwrap_or("Global Catalog"));
            let duration = item
                .get("duration")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()).or_else(|| v.as_i64().map(|n| n as i32)))
                .unwrap_or(180);
            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");

            Some(Track {
                id: if id.is_empty() { format!("saavn-{i}") } else { format!("saavn-{id}") },
                title,
                artist: if artist.is_empty() { "Artist".to_string() } else { artist },
                album: if album.is_empty() { "Global Catalog".to_string() } else { album },
                duration,
                url: best_url,
                cover_url,
                gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
                mood: MoodType::Chill,
                is_liked: false,
                is_downloaded: false,
                collection: "Saavn Open".to_string(),
                date_added: 0,
                is_national_net: true,
            })
        })
        .collect()
}

pub async fn search_audius_open(query: &str, limit: usize) -> Vec<Track> {
    let enc = urlencoding::encode(query.trim());
    let url = format!("https://discoveryprovider.audius.co/v1/tracks/search?query={enc}&app_name=Sepotify");
    let Ok(resp) = probe_client()
        .get(&url)
        .header("Accept", "application/json")
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(data) = json.get("data").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    data.iter()
        .take(limit)
        .filter_map(|item| {
            let id = item.get("id").and_then(|v| v.as_str())?.trim();
            if id.is_empty() {
                return None;
            }
            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("Unknown").trim().to_string();
            let artist = item
                .pointer("/user/name")
                .and_then(|v| v.as_str())
                .unwrap_or("Artist")
                .trim()
                .to_string();
            let duration = item.get("duration").and_then(|v| v.as_i64()).unwrap_or(180) as i32;
            let cover_url = item
                .pointer("/artwork/480x480")
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("http"))
                .or_else(|| {
                    item.pointer("/artwork/150x150")
                        .and_then(|v| v.as_str())
                        .filter(|s| s.starts_with("http"))
                })
                .map(str::to_string);

            Some(Track {
                id: format!("audius-{id}"),
                title,
                artist: if artist.is_empty() { "Artist".to_string() } else { artist },
                album: "Audius".to_string(),
                duration,
                url: format!("https://discoveryprovider.audius.co/v1/tracks/{id}/stream?app_name=Sepotify"),
                cover_url,
                gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
                mood: MoodType::Chill,
                is_liked: false,
                is_downloaded: false,
                collection: "Audius Open".to_string(),
                date_added: 0,
                is_national_net: true,
            })
        })
        .collect()
}

pub async fn search_archive_org_audio(query: &str, limit: usize) -> Vec<Track> {
    let enc = urlencoding::encode(query.trim());
    let url = format!(
        "https://archive.org/advancedsearch.php?q=({enc})+AND+mediatype:(audio)+AND+format:(VBR+MP3)&fl[]=identifier,title,creator&rows={limit}&output=json"
    );
    let Ok(resp) = probe_client()
        .get(&url)
        .header("Accept", "application/json")
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(docs) = json.pointer("/response/docs").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for doc in docs {
        let Some(identifier) = doc.get("identifier").and_then(|v| v.as_str()) else {
            continue;
        };
        let meta_url = format!("https://archive.org/metadata/{identifier}/files");
        let Ok(m_resp) = probe_client()
            .get(&meta_url)
            .header("Accept", "application/json")
            .header("User-Agent", DESKTOP_UA)
            .send()
            .await
        else {
            continue;
        };
        let Ok(m_json) = m_resp.json::<Value>().await else {
            continue;
        };
        let Some(files) = m_json.get("result").and_then(|v| v.as_array()) else {
            continue;
        };
        let Some(mp3) = files.iter().find(|f| {
            f.get("name")
                .and_then(|v| v.as_str())
                .map(|n| n.to_lowercase().ends_with(".mp3"))
                .unwrap_or(false)
        }) else {
            continue;
        };
        let mp3_name = mp3.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let duration = mp3
            .get("length")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            .map(|d| d as i32)
            .unwrap_or(180);
        let encoded_file = urlencoding::encode(mp3_name).replace('+', "%20");
        let stream_url = format!("https://archive.org/download/{identifier}/{encoded_file}");
        let title = doc
            .get("title")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(identifier)
            .to_string();
        let artist = match doc.get("creator") {
            Some(Value::Array(a)) => a.first().and_then(|v| v.as_str()).unwrap_or("Internet Archive"),
            Some(Value::String(s)) if !s.is_empty() => s.as_str(),
            _ => "Internet Archive",
        }
        .to_string();

        out.push(Track {
            id: format!("archive-{identifier}"),
            title,
            artist,
            album: "Internet Archive".to_string(),
            duration,
            url: stream_url,
            cover_url: Some(format!("https://archive.org/services/img/{identifier}")),
            gradient_colors: vec![0xFFE65100, 0xFFF57C00, 0xFF263238],
            mood: MoodType::Chill,
            is_liked: false,
            is_downloaded: false,
            collection: "Archive.org".to_string(),
            date_added: 0,
            is_national_net: true,
        });
    }
    out
}

/// Resolves a track's direct playable audio URL on demand (matches Kotlin `resolveTrackAudio`).
pub async fn resolve_track_audio(track: &Track, force_refresh: bool) -> Track {
    let lower = track.url.to_lowercase();
    let is_ephemeral_yt = lower.contains("youtube.com")
        || lower.contains("youtu.be")
        || lower.contains("googlevideo.com");
    if !force_refresh
        && !is_ephemeral_yt
        && (lower.ends_with(".mp3")
            || lower.contains(".mp3?")
            || lower.ends_with(".mp4")
            || lower.contains(".mp4?")
            || lower.ends_with(".m4a")
            || lower.contains(".m4a?")
            || lower.ends_with(".aac")
            || lower.ends_with(".ogg")
            || lower.ends_with(".flac")
            || lower.contains("discoveryprovider.audius.co/")
            || lower.contains("aac.saavncdn.com/")
            || lower.contains("archive.org/download/")
            || (!track.url.is_empty() && !lower.contains("musicdel.ir")))
    {
        return track.clone();
    }

    if lower.contains("musicdel.ir") || lower.contains("single-tracks") {
        if let Some(mp3) = resolve_musicdel_mp3(&track.url).await {
            let mut copy = track.clone();
            copy.url = mp3;
            return copy;
        }
        return track.clone();
    }

    let identifier = if track.id.starts_with("itunes-") {
        format!(
            "{}?artist={}&title={}",
            track.id,
            urlencoding::encode(&track.artist),
            urlencoding::encode(&track.title)
        )
    } else if track.id.starts_with("yt-") {
        track.id.trim_start_matches("yt-").to_string()
    } else {
        track.id.clone()
    };

    let prefer_uncapped = force_refresh || crate::youtube::is_youtube_1mb_capped();
    if !prefer_uncapped {
        if let Some(stream_url) = StreamResolver::global()
            .resolve_stream_url(&identifier, false)
            .await
        {
            let mut copy = track.clone();
            copy.url = stream_url;
            return copy;
        }
    }

    // Fallback to Audius / Saavn / MusicDel / Musics-Fa / Archive.org in parallel
    // (Also runs first on force_refresh after a mid-stream YouTube 403/1MB cap.)
    let q = format!("{} {}", track.artist, track.title);
    let q_trim = q.trim();
    let (audius_url, saavn_hits, md_hits, mf_hits, arch_hits) = tokio::join!(
        StreamResolver::resolve_via_audius(&track.artist, &track.title),
        search_saavn_open(q_trim, 5),
        search_musicdel(q_trim),
        search_musics_fa(q_trim, 5),
        search_archive_org_audio(q_trim, 5)
    );

    if let Some(url) = audius_url {
        let mut copy = track.clone();
        copy.url = url;
        return copy;
    }

    if let Some(hit) = saavn_hits.into_iter().find(|t| {
        !t.url.is_empty()
            && StreamResolver::is_track_match(&track.artist, &track.title, &t.artist, &t.title)
    }) {
        let mut copy = track.clone();
        copy.url = hit.url;
        return copy;
    }

    for hit in md_hits.into_iter().chain(mf_hits.into_iter()) {
        if StreamResolver::is_track_match(&track.artist, &track.title, &hit.artist, &hit.title) {
            let resolved_url = if hit.url.contains("musicdel.ir") || hit.url.contains("single-tracks") {
                resolve_musicdel_mp3(&hit.url).await.unwrap_or_default()
            } else {
                hit.url
            };
            if !resolved_url.is_empty() {
                let mut copy = track.clone();
                copy.url = resolved_url;
                return copy;
            }
        }
    }

    if let Some(hit) = arch_hits.into_iter().find(|t| {
        !t.url.is_empty()
            && StreamResolver::is_track_match(&track.artist, &track.title, &t.artist, &t.title)
    }) {
        let mut copy = track.clone();
        copy.url = hit.url;
        return copy;
    }

    if prefer_uncapped {
        let alt_id = if force_refresh && track.id.starts_with("yt-") && !track.title.is_empty() {
            format!(
                "yt-alt?artist={}&title={}",
                urlencoding::encode(&track.artist),
                urlencoding::encode(&track.title)
            )
        } else {
            identifier.clone()
        };
        if let Some(stream_url) = StreamResolver::global()
            .resolve_stream_url(&alt_id, force_refresh)
            .await
        {
            let mut copy = track.clone();
            copy.url = stream_url;
            return copy;
        }
    }

    track.clone()
}
