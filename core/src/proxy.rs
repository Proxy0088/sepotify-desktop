use crate::http::{shared_client, user_agent_for_stream_url};
use crate::storage::append_log;
use crate::youtube::mark_youtube_1mb_capped;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use rand::Rng;
use serde::Deserialize;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::TcpListener;

const MAX_AUDIO_CACHE_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Clone)]
pub struct ProxyState {
    pub token: String,
    pub cache_dir: PathBuf,
}

#[derive(Deserialize)]
pub struct StreamQuery {
    pub token: String,
    pub target: String,
    #[serde(default)]
    pub key: Option<String>,
}

pub struct LocalAudioProxy {
    pub addr: SocketAddr,
    pub token: String,
    pub cache_dir: PathBuf,
}

impl LocalAudioProxy {
    pub fn proxied_url(&self, target: &str) -> String {
        format!(
            "http://{}/stream?token={}&target={}",
            self.addr,
            urlencoding::encode(&self.token),
            urlencoding::encode(target)
        )
    }

    pub fn proxied_url_with_key(&self, target: &str, key: &str) -> String {
        format!(
            "http://{}/stream?token={}&target={}&key={}",
            self.addr,
            urlencoding::encode(&self.token),
            urlencoding::encode(target),
            urlencoding::encode(key)
        )
    }

    pub async fn invalidate_cache_key(&self, key: &str) {
        let safe = sanitize_cache_key(key);
        if safe.is_empty() {
            return;
        }
        let _ = tokio::fs::remove_file(self.cache_dir.join(format!("{safe}.complete"))).await;
        let _ = tokio::fs::remove_file(self.cache_dir.join(format!("{safe}.bin"))).await;
    }

    pub async fn start() -> std::io::Result<Self> {
        let mut rng = rand::rng();
        let token: String = (0..24)
            .map(|_| format!("{:x}", rng.random::<u8>()))
            .collect();

        let cache_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Sepotify")
            .join("audio_cache");
        let _ = tokio::fs::create_dir_all(&cache_dir).await;

        let state = Arc::new(ProxyState {
            token: token.clone(),
            cache_dir: cache_dir.clone(),
        });

        let app = Router::new()
            .route("/stream", get(handle_stream).head(handle_stream).options(handle_options))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;

        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        Ok(Self {
            addr,
            token,
            cache_dir,
        })
    }
}

fn sanitize_cache_key(key: &str) -> String {
    key.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(96)
        .collect()
}

async fn enforce_cache_limit(cache_dir: PathBuf) {
    let Ok(mut rd) = tokio::fs::read_dir(&cache_dir).await else {
        return;
    };
    let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
    let mut total: u64 = 0;
    while let Ok(Some(ent)) = rd.next_entry().await {
        let path = ent.path();
        if path.extension().and_then(|e| e.to_str()) == Some("bin") {
            if let Ok(meta) = ent.metadata().await {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                total += len;
                entries.push((path, len, mtime));
            }
        }
    }
    if total <= MAX_AUDIO_CACHE_BYTES {
        return;
    }
    entries.sort_by_key(|(_, _, t)| *t);
    for (bin_path, len, _) in entries {
        if total <= MAX_AUDIO_CACHE_BYTES {
            break;
        }
        let _ = tokio::fs::remove_file(&bin_path).await;
        let _ = tokio::fs::remove_file(bin_path.with_extension("complete")).await;
        let _ = tokio::fs::remove_file(bin_path.with_extension("meta")).await;
        total = total.saturating_sub(len);
    }
}

async fn handle_options() -> Response {
    Response::builder()
        .status(StatusCode::NO_CONTENT)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::ACCESS_CONTROL_ALLOW_METHODS, "GET, HEAD, OPTIONS")
        .header(header::ACCESS_CONTROL_ALLOW_HEADERS, "Range, Content-Type")
        .header("Access-Control-Allow-Private-Network", "true")
        .header(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            "Content-Range, Content-Length, Accept-Ranges",
        )
        .body(Body::empty())
        .unwrap()
}

fn with_cors(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        "Range, Content-Type".parse().unwrap(),
    );
    h.insert("Access-Control-Allow-Private-Network", "true".parse().unwrap());
    h.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        "Content-Range, Content-Length, Accept-Ranges"
            .parse()
            .unwrap(),
    );
    resp
}

async fn handle_stream(
    State(state): State<Arc<ProxyState>>,
    Query(q): Query<StreamQuery>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    if q.token != state.token {
        return with_cors((StatusCode::UNAUTHORIZED, "Invalid proxy token").into_response());
    }

    let range_header = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let host_preview = q
        .target
        .split('/')
        .nth(2)
        .unwrap_or(&q.target);
    append_log(&format!(
        "PROXY {} host={} range={:?}",
        method, host_preview, range_header
    ));

    let safe_key = q
        .key
        .as_deref()
        .map(sanitize_cache_key)
        .filter(|s| !s.is_empty());

    let resp = if q.target.starts_with("http://") || q.target.starts_with("https://") {
        if let Some(ref sk) = safe_key {
            let bin_path = state.cache_dir.join(format!("{sk}.bin"));
            let done_path = state.cache_dir.join(format!("{sk}.complete"));
            if done_path.exists() && bin_path.exists() {
                let ct = tokio::fs::read_to_string(state.cache_dir.join(format!("{sk}.meta")))
                    .await
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| valid_audio_ct(None, &q.target));
                return with_cors(
                    proxy_local_file_with_ct(&bin_path, &ct, range_header.as_deref()).await,
                );
            }
        }
        let cache_ctx = safe_key.map(|sk| (state.cache_dir.clone(), sk));
        proxy_remote_http(
            &q.target,
            range_header.as_deref(),
            method == Method::HEAD,
            cache_ctx,
        )
        .await
    } else {
        proxy_local_file(Path::new(&q.target), range_header.as_deref()).await
    };
    with_cors(resp)
}

fn parse_byte_range(range_header: Option<&str>) -> (u64, Option<u64>, bool) {
    if let Some(spec) = range_header.and_then(|r| r.strip_prefix("bytes=")) {
        let mut parts = spec.splitn(2, '-');
        let start = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let end = parts
            .next()
            .and_then(|s| if s.is_empty() { None } else { s.parse::<u64>().ok() });
        (start, end, true)
    } else {
        (0, None, false)
    }
}

fn parse_total_from_content_range(cr: Option<&str>) -> Option<u64> {
    let s = cr?;
    let slash = s.rsplit('/').next()?;
    slash.trim().parse::<u64>().ok()
}

fn valid_audio_ct(ct: Option<&str>, target: &str) -> String {
    if let Some(s) = ct {
        let l = s.to_lowercase();
        if l.starts_with("audio/") || l.starts_with("video/") {
            return s.to_string();
        }
    }
    let lower_t = target.to_lowercase();
    if lower_t.contains(".mp3") {
        "audio/mpeg".to_string()
    } else if lower_t.contains(".ogg") || lower_t.contains(".opus") {
        "audio/ogg".to_string()
    } else {
        "audio/mp4".to_string()
    }
}

/// Proxies googlevideo.com via bounded 512KB chunked Range requests, because
/// YouTube CDN returns HTTP 403 on open-ended (`bytes=0-`) or non-Range GETs.
async fn proxy_chunked_remote(
    target: &str,
    range_header: Option<&str>,
    is_head: bool,
) -> Response {
    const CHUNK_SIZE: u64 = 512 * 1024;
    const FIRST_CHUNK_SIZE: u64 = 256 * 1024;
    let ua = user_agent_for_stream_url(target);
    let (start, req_end, is_ranged) = parse_byte_range(range_header);
    let first_end = if is_head {
        start + 1
    } else {
        req_end
            .map(|e| e.min(start + FIRST_CHUNK_SIZE - 1))
            .unwrap_or(start + FIRST_CHUNK_SIZE - 1)
    };

    let Ok(first_resp) = shared_client()
        .get(target)
        .header("User-Agent", ua)
        .header("Range", format!("bytes={start}-{first_end}"))
        .send()
        .await
    else {
        return (StatusCode::BAD_GATEWAY, "Upstream stream unreachable").into_response();
    };

    if !first_resp.status().is_success() && first_resp.status() != StatusCode::PARTIAL_CONTENT {
        if first_resp.status() == StatusCode::FORBIDDEN && start >= 1_048_576 && target.contains("googlevideo.com") {
            mark_youtube_1mb_capped();
        }
        append_log(&format!(
            "PROXY_CHUNK first_resp status={} range=bytes={start}-{first_end}",
            first_resp.status()
        ));
        return (
            StatusCode::from_u16(first_resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY),
            "Upstream rejected chunk",
        )
            .into_response();
    }

    let ct = valid_audio_ct(
        first_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        target,
    );
    let total_len = parse_total_from_content_range(
        first_resp
            .headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok()),
    )
    .or_else(|| {
        first_resp
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .map(|len| start + len)
    });

    if is_head {
        let mut builder = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, ct)
            .header(header::ACCEPT_RANGES, "bytes");
        if let Some(tot) = total_len {
            builder = builder.header(header::CONTENT_LENGTH, tot.to_string());
        }
        return builder.body(Body::empty()).unwrap();
    }

    let Ok(first_bytes) = first_resp.bytes().await else {
        return (StatusCode::BAD_GATEWAY, "Failed reading initial chunk").into_response();
    };

    let tot = total_len.unwrap_or_else(|| start + first_bytes.len() as u64);
    let actual_end = req_end
        .unwrap_or_else(|| tot.saturating_sub(1))
        .min(tot.saturating_sub(1));
    let resp_len = actual_end.saturating_sub(start) + 1;
    let next_start = start + first_bytes.len() as u64;

    let stream = futures::stream::unfold(
        (Some(first_bytes), next_start, actual_end, target.to_string(), ua),
        |(pending, offset, end, url, ua)| async move {
            if let Some(bytes) = pending {
                if !bytes.is_empty() {
                    return Some((Ok::<_, std::io::Error>(bytes), (None, offset, end, url, ua)));
                }
            }
            if offset > end {
                return None;
            }
            let chunk_end = (offset + CHUNK_SIZE - 1).min(end);
            let mut last_err = String::new();
            for attempt in 0..3 {
                if attempt > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(250 * attempt as u64)).await;
                }
                match shared_client()
                    .get(&url)
                    .header("User-Agent", ua)
                    .header("Range", format!("bytes={offset}-{chunk_end}"))
                    .send()
                    .await
                {
                    Ok(resp) => {
                        let resp = if resp.status() == StatusCode::FORBIDDEN && url.contains("googlevideo.com") {
                            let sep = if url.contains('?') { '&' } else { '?' };
                            let ranged_url = format!("{url}{sep}range={offset}-{chunk_end}");
                            match shared_client().get(&ranged_url).header("User-Agent", ua).send().await {
                                Ok(r2) if r2.status().is_success() || r2.status() == StatusCode::PARTIAL_CONTENT => r2,
                                _ => resp,
                            }
                        } else {
                            resp
                        };
                        if !resp.status().is_success() && resp.status() != StatusCode::PARTIAL_CONTENT {
                            let st = resp.status();
                            last_err = format!("Upstream HTTP {st}");
                            append_log(&format!("PROXY_CHUNK attempt={attempt} {last_err} bytes={offset}-{chunk_end}"));
                            if st == StatusCode::FORBIDDEN {
                                break;
                            }
                            continue;
                        }
                        match resp.bytes().await {
                            Ok(bytes) => {
                                if bytes.is_empty() {
                                    return None;
                                }
                                let next_off = offset + bytes.len() as u64;
                                return Some((Ok(bytes), (None, next_off, end, url, ua)));
                            }
                            Err(e) => {
                                last_err = format!("bytes err: {e}");
                                append_log(&format!("PROXY_CHUNK attempt={attempt} {last_err}"));
                            }
                        }
                    }
                    Err(e) => {
                        last_err = format!("send err: {e}");
                        append_log(&format!("PROXY_CHUNK attempt={attempt} {last_err}"));
                    }
                }
            }
            append_log(&format!("PROXY_CHUNK GAVE UP bytes={offset}-{chunk_end}: {last_err}"));
            if offset >= 1_048_576 && url.contains("googlevideo.com") && last_err.contains("403") {
                mark_youtube_1mb_capped();
            }
            Some((
                Err(std::io::Error::new(std::io::ErrorKind::Other, last_err)),
                (None, end + 1, end, url, ua),
            ))
        },
    );

    let mut builder = Response::builder()
        .status(if is_ranged {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header(header::CONTENT_TYPE, ct)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, resp_len.to_string());

    if is_ranged {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{actual_end}/{tot}"),
        );
    }

    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Body error").into_response())
}

async fn proxy_remote_http(
    target: &str,
    range_header: Option<&str>,
    is_head: bool,
    cache_ctx: Option<(PathBuf, String)>,
) -> Response {
    let ua = user_agent_for_stream_url(target);
    let mut req = shared_client().get(target).header("User-Agent", ua);
    if let Some(r) = range_header {
        req = req.header("Range", r);
    }

    let upstream = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            append_log(&format!("PROXY_REMOTE send err: {e}"));
            return (StatusCode::BAD_GATEWAY, "Upstream stream unreachable").into_response();
        }
    };

    if upstream.status() == StatusCode::FORBIDDEN || upstream.status() == StatusCode::RANGE_NOT_SATISFIABLE {
        append_log(&format!("PROXY_REMOTE {} -> falling back to chunked", upstream.status()));
        return proxy_chunked_remote(target, range_header, is_head).await;
    }

    let status = StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::OK);
    let mut builder = Response::builder().status(status);
    builder = builder.header(header::ACCEPT_RANGES, "bytes");

    let ct = valid_audio_ct(
        upstream
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        target,
    );
    builder = builder.header(header::CONTENT_TYPE, ct.clone());

    for h in [header::CONTENT_LENGTH, header::CONTENT_RANGE] {
        if let Some(v) = upstream.headers().get(&h) {
            builder = builder.header(h, v);
        }
    }

    if is_head {
        return builder.body(Body::empty()).unwrap();
    }

    let (start, req_end, _) = parse_byte_range(range_header);
    let should_cache = start == 0
        && req_end.is_none()
        && (status == StatusCode::OK || status == StatusCode::PARTIAL_CONTENT);

    if should_cache {
        if let Some((cache_dir, sk)) = cache_ctx {
            let part_path = cache_dir.join(format!("{sk}.part"));
            let bin_path = cache_dir.join(format!("{sk}.bin"));
            let meta_path = cache_dir.join(format!("{sk}.meta"));
            let done_path = cache_dir.join(format!("{sk}.complete"));
            let file_opt = tokio::fs::File::create(&part_path).await.ok();
            let upstream_stream = upstream.bytes_stream();
            let tee_stream = futures::stream::unfold(
                (upstream_stream, file_opt, false),
                move |(mut st, mut f_opt, mut had_err)| {
                    let cache_dir = cache_dir.clone();
                    let part_path = part_path.clone();
                    let bin_path = bin_path.clone();
                    let meta_path = meta_path.clone();
                    let done_path = done_path.clone();
                    let ct = ct.clone();
                    async move {
                        use futures::StreamExt;
                        match st.next().await {
                            Some(Ok(bytes)) => {
                                if let Some(ref mut f) = f_opt {
                                    if f.write_all(&bytes).await.is_err() {
                                        had_err = true;
                                        f_opt = None;
                                    }
                                }
                                Some((Ok(bytes), (st, f_opt, had_err)))
                            }
                            Some(Err(e)) => {
                                let _ = tokio::fs::remove_file(&part_path).await;
                                Some((Err(e), (st, None, true)))
                            }
                            None => {
                                if !had_err {
                                    if let Some(mut f) = f_opt.take() {
                                        if f.flush().await.is_ok() {
                                            drop(f);
                                            if tokio::fs::rename(&part_path, &bin_path).await.is_ok() {
                                                let _ = tokio::fs::write(&meta_path, &ct).await;
                                                let _ = tokio::fs::write(&done_path, b"1").await;
                                                tokio::spawn(enforce_cache_limit(cache_dir));
                                            }
                                        }
                                    }
                                } else {
                                    let _ = tokio::fs::remove_file(&part_path).await;
                                }
                                None
                            }
                        }
                    }
                },
            );
            return builder
                .body(Body::from_stream(tee_stream))
                .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Body error").into_response());
        }
    }

    let stream = upstream.bytes_stream();
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Body error").into_response())
}

async fn proxy_local_file(path: &Path, range_header: Option<&str>) -> Response {
    let content_type = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("mp3") => "audio/mpeg",
        Some("m4a") | Some("aac") => "audio/mp4",
        Some("flac") => "audio/flac",
        Some("ogg") | Some("opus") => "audio/ogg",
        Some("wav") => "audio/wav",
        _ => "application/octet-stream",
    };
    proxy_local_file_with_ct(path, content_type, range_header).await
}

async fn proxy_local_file_with_ct(
    path: &Path,
    content_type: &str,
    range_header: Option<&str>,
) -> Response {
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return (StatusCode::NOT_FOUND, "Local file not found").into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Metadata error").into_response();
    };
    let total_len = meta.len();

    if let Some(range) = range_header {
        if let Some(spec) = range.strip_prefix("bytes=") {
            let mut parts = spec.splitn(2, '-');
            let start = parts.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            let end = parts
                .next()
                .and_then(|s| if s.is_empty() { None } else { s.parse::<u64>().ok() })
                .unwrap_or_else(|| total_len.saturating_sub(1))
                .min(total_len.saturating_sub(1));

            if start <= end && start < total_len {
                let len = end - start + 1;
                if file.seek(std::io::SeekFrom::Start(start)).await.is_ok() {
                    let limited = file.take(len);
                    let stream = tokio_util_stream(limited);
                    return Response::builder()
                        .status(StatusCode::PARTIAL_CONTENT)
                        .header(header::CONTENT_TYPE, content_type)
                        .header(header::ACCEPT_RANGES, "bytes")
                        .header(header::CONTENT_LENGTH, len.to_string())
                        .header(
                            header::CONTENT_RANGE,
                            format!("bytes {start}-{end}/{total_len}"),
                        )
                        .body(Body::from_stream(stream))
                        .unwrap();
                }
            }
        }
    }

    let stream = tokio_util_stream(file);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total_len.to_string())
        .body(Body::from_stream(stream))
        .unwrap()
}

fn tokio_util_stream<R: tokio::io::AsyncRead + Send + Unpin + 'static>(
    mut reader: R,
) -> impl futures::Stream<Item = Result<axum::body::Bytes, std::io::Error>> + Send {
    futures::stream::poll_fn(move |cx| {
        let mut buf = vec![0u8; 32 * 1024];
        let mut read_buf = tokio::io::ReadBuf::new(&mut buf);
        match std::pin::Pin::new(&mut reader).poll_read(cx, &mut read_buf) {
            std::task::Poll::Ready(Ok(())) => {
                let n = read_buf.filled().len();
                if n == 0 {
                    std::task::Poll::Ready(None)
                } else {
                    std::task::Poll::Ready(Some(Ok(axum::body::Bytes::copy_from_slice(
                        read_buf.filled(),
                    ))))
                }
            }
            std::task::Poll::Ready(Err(e)) => std::task::Poll::Ready(Some(Err(e))),
            std::task::Poll::Pending => std::task::Poll::Pending,
        }
    })
}
