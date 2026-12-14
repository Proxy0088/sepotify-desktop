use sepotify_core::http::shared_client;
use sepotify_core::providers::{resolve_track_audio, search};
use sepotify_core::proxy::LocalAudioProxy;

struct SpikeCase {
    query: &'static str,
    ir_net: bool,
    label: &'static str,
}

#[tokio::main]
async fn main() {
    let proxy = LocalAudioProxy::start()
        .await
        .expect("failed to start local audio proxy");
    println!("Local audio proxy listening on http://{}", proxy.addr);

    let cases = [
        SpikeCase { query: "The Weeknd Blinding Lights", ir_net: false, label: "EN Online 1" },
        SpikeCase { query: "Eminem Mockingbird", ir_net: false, label: "EN Online 2" },
        SpikeCase { query: "Ed Sheeran Azizam", ir_net: false, label: "EN/FA Online 3" },
        SpikeCase { query: "Daft Punk Instant Crush", ir_net: false, label: "EN Online 4" },
        SpikeCase { query: "Adele Rolling in the Deep", ir_net: false, label: "EN Online 5" },
        SpikeCase { query: "همایون شجریان", ir_net: true, label: "FA IR Net 1" },
        SpikeCase { query: "محسن چاوشی", ir_net: true, label: "FA IR Net 2" },
        SpikeCase { query: "شادمهر عقیلی", ir_net: true, label: "FA IR Net 3" },
        SpikeCase { query: "Eminem", ir_net: true, label: "EN IR Net 4" },
        SpikeCase { query: "Lofi chill", ir_net: true, label: "EN IR Net 5" },
    ];

    let mut passed = 0usize;
    for (idx, case) in cases.iter().enumerate() {
        println!("\n[{}/10] {} -> query='{}' (ir_net={})", idx + 1, case.label, case.query, case.ir_net);
        let results = search(case.query, case.ir_net).await;
        if results.is_empty() {
            println!("  FAIL: search returned 0 results");
            continue;
        }
        let first = &results[0];
        println!("  Search hit: '{}' by '{}' (id={})", first.title, first.artist, first.id);

        let resolved = resolve_track_audio(first, false).await;
        if resolved.url.is_empty() {
            println!("  FAIL: stream resolution returned empty url");
            continue;
        }
        println!("  Resolved stream: {}", &resolved.url[..resolved.url.len().min(72)]);

        let proxied = proxy.proxied_url(&resolved.url);

        // 1. Test playback start (first 64KB)
        let start_resp = shared_client()
            .get(&proxied)
            .header("Range", "bytes=0-65535")
            .send()
            .await;

        let Ok(r1) = start_resp else {
            println!("  FAIL: proxy start request error");
            continue;
        };
        let status1 = r1.status().as_u16();
        let bytes1 = r1.bytes().await.map(|b| b.len()).unwrap_or(0);

        // 2. Test seeking (offset 64KB..128KB)
        let seek_resp = shared_client()
            .get(&proxied)
            .header("Range", "bytes=65536-131071")
            .send()
            .await;

        let Ok(r2) = seek_resp else {
            println!("  FAIL: proxy seek request error");
            continue;
        };
        let status2 = r2.status().as_u16();
        let bytes2 = r2.bytes().await.map(|b| b.len()).unwrap_or(0);

        if (status1 == 200 || status1 == 206) && bytes1 > 0 && (status2 == 206 || status2 == 200) && bytes2 > 0 {
            println!("  PASS: start=HTTP {status1} ({bytes1}B), seek=HTTP {status2} ({bytes2}B)");
            passed += 1;
        } else {
            println!("  FAIL: start=HTTP {status1} ({bytes1}B), seek=HTTP {status2} ({bytes2}B)");
        }
    }

    println!("\n=== SPIKE SUMMARY: {passed}/10 songs searched, resolved, streamed & seeked ===");
    if passed == 0 {
        std::process::exit(1);
    }
}
