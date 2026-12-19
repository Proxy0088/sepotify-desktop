use hickory_resolver::config::ResolverConfig;
use hickory_resolver::name_server::TokioConnectionProvider;
use hickory_resolver::Resolver;
use reqwest::Client;
use std::net::IpAddr;
use std::sync::OnceLock;
use std::time::Duration;

pub const BROWSER_UA: &str = "Mozilla/5.0 (Linux; Android 13) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36";
pub const DESKTOP_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
pub const IOS_YT_UA: &str = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
pub const ANDROID_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12; Quest 3) gzip";

static SHARED_CLIENT: OnceLock<Client> = OnceLock::new();
static PROBE_CLIENT: OnceLock<Client> = OnceLock::new();

/// Shared HTTP client honoring the Windows system proxy and using rustls.
pub fn shared_client() -> &'static Client {
    SHARED_CLIENT.get_or_init(|| {
        Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(8)
            .build()
            .expect("failed to build shared reqwest client")
    })
}

/// Short-timeout probe client for racing Invidious/Piped and stream Range checks.
pub fn probe_client() -> &'static Client {
    PROBE_CLIENT.get_or_init(|| {
        Client::builder()
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(6))
            .build()
            .expect("failed to build probe reqwest client")
    })
}

/// DNS-over-HTTPS lookup via Cloudflare / Google DoH (`hickory-resolver`),
/// mirroring `VpnResilientHttp`'s DoH fallback.
pub async fn resolve_doh(host: &str) -> Vec<IpAddr> {
    let resolver = Resolver::builder_with_config(
        ResolverConfig::cloudflare_https(),
        TokioConnectionProvider::default(),
    )
    .build();

    if let Ok(lookup) = resolver.lookup_ip(host).await {
        let ips: Vec<IpAddr> = lookup.iter().collect();
        if !ips.is_empty() {
            return ips;
        }
    }

    let google = Resolver::builder_with_config(
        ResolverConfig::google_https(),
        TokioConnectionProvider::default(),
    )
    .build();

    google
        .lookup_ip(host)
        .await
        .map(|l| l.iter().collect())
        .unwrap_or_default()
}

/// Matches native Innertube User-Agent on googlevideo.com URLs to avoid HTTP 403.
pub fn user_agent_for_stream_url(url: &str) -> &'static str {
    if url.contains("googlevideo.com")
        && (url.contains("c=IOS") || url.contains("c%3DIOS"))
    {
        IOS_YT_UA
    } else if url.contains("googlevideo.com")
        && (url.contains("c=ANDROID_VR") || url.contains("c%3DANDROID_VR"))
    {
        ANDROID_VR_UA
    } else {
        BROWSER_UA
    }
}
