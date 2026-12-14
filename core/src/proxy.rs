use crate::http::{shared_client, user_agent_for_stream_url};
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use rand::Rng;
use serde::Deserialize;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;

#[derive(Clone)]
pub struct ProxyState {
    pub token: String,
}

#[derive(Deserialize)]
pub struct StreamQuery {
    pub token: String,
    pub target: String,
}

pub struct LocalAudioProxy {
    pub addr: SocketAddr,
    pub token: String,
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

    pub async fn start() -> std::io::Result<Self> {
        let mut rng = rand::rng();
        let token: String = (0..24)
            .map(|_| format!("{:x}", rng.random::<u8>()))
            .collect();

        let state = Arc::new(ProxyState {
            token: token.clone(),
        });

        let app = Router::new()
            .route("/stream", get(handle_stream).options(handle_options))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;

        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        Ok(Self { addr, token })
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
    headers: HeaderMap,
) -> Response {
    if q.token != state.token {
        return with_cors((StatusCode::UNAUTHORIZED, "Invalid proxy token").into_response());
    }

    let range_header = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let resp = if q.target.starts_with("http://") || q.target.starts_with("https://") {
        proxy_remote_http(&q.target, range_header.as_deref()).await
    } else {
        proxy_local_file(Path::new(&q.target), range_header.as_deref()).await
    };
    with_cors(resp)
}

async fn proxy_remote_http(target: &str, range_header: Option<&str>) -> Response {
    let ua = user_agent_for_stream_url(target);
    let mut req = shared_client().get(target).header("User-Agent", ua);
    if let Some(r) = range_header {
        req = req.header("Range", r);
    }

    let Ok(upstream) = req.send().await else {
        return (StatusCode::BAD_GATEWAY, "Upstream stream unreachable").into_response();
    };

    let status = StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::OK);
    let mut builder = Response::builder().status(status);
    builder = builder.header(header::ACCEPT_RANGES, "bytes");

    for h in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
    ] {
        if let Some(v) = upstream.headers().get(&h) {
            builder = builder.header(h, v);
        }
    }

    let stream = upstream.bytes_stream();
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Body error").into_response())
}

async fn proxy_local_file(path: &Path, range_header: Option<&str>) -> Response {
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return (StatusCode::NOT_FOUND, "Local file not found").into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Metadata error").into_response();
    };
    let total_len = meta.len();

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
