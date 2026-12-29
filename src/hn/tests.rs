use super::client::{SearchResponse, retry_transient};
use super::*;
use std::time::Instant;

#[test]
fn decodes_hn_html_and_entities() {
    let input = "First line<p>It&#x27;s &lt;good&gt; &amp; &quot;clean&quot;.<br/>Next line <a href=\"https://example.com\">example&#x2F;path</a>";
    assert_eq!(
        plain_text(input),
        "First line\n\nIt's <good> & \"clean\".\nNext line example/path"
    );
    assert_eq!(plain_text("a & b &amp; c"), "a & b & c");
    assert_eq!(plain_text("&#65;&#x42;"), "AB");
}

#[test]
fn extracts_clean_domain() {
    assert_eq!(
        domain(Some("https://www.rust-lang.org/learn")),
        "rust-lang.org"
    );
    assert_eq!(
        domain(Some("http://blog.example.com/a/b")),
        "blog.example.com"
    );
    assert_eq!(domain(Some("")), "news.ycombinator.com");
    assert_eq!(domain(None), "news.ycombinator.com");
}

#[test]
fn formats_relative_time() {
    assert_eq!(relative_time(Some(1000), 1030), "just now");
    assert_eq!(relative_time(Some(1000), 1600), "10m ago");
    assert_eq!(relative_time(Some(1000), 8200), "2h ago");
    assert_eq!(relative_time(Some(1000), 1000 + 86_400 * 3), "3d ago");
    assert_eq!(relative_time(None, 2000), "");
}

#[test]
fn decodes_algolia_null_fields() {
    let raw = r#"{"hits":[{"objectID":"42","title":"Ask HN: Hi","url":null,"story_text":"Body","author":null,"points":null,"num_comments":null,"created_at_i":1700000000}]}"#;
    let resp: SearchResponse = serde_json::from_str(raw).unwrap();
    assert_eq!(resp.hits.len(), 1);
    assert_eq!(resp.hits[0].object_id, "42");
    assert_eq!(resp.hits[0].points, None);
}

#[test]
fn extracts_and_resolves_og_image() {
    let html = r#"<html><head>
            <meta content="/assets/hero.png?v=1&amp;w=800" property="og:image">
        </head></html>"#;
    assert_eq!(
        extract_og_image(html, "https://blog.example.com/posts/hello"),
        Some("https://blog.example.com/assets/hero.png?v=1&w=800".to_owned())
    );
    let tw = r#"<meta name='twitter:image' content='//cdn.example.com/pic.jpg'/>"#;
    assert_eq!(
        extract_og_image(tw, "https://example.com/a"),
        Some("https://cdn.example.com/pic.jpg".to_owned())
    );
    let bad = r#"<meta property="og:image" content="javascript:alert(1)">"#;
    assert_eq!(extract_og_image(bad, "https://example.com/a"), None);
    let fallback = r#"<html><body>
            <img src="/static/logo.png" width="48" height="48">
            <img src="/static/icon-menu.svg">
            <img src="/images/hero-photo.jpg" width="800" height="450">
        </body></html>"#;
    assert_eq!(
        extract_image_candidates(fallback, "https://example.com/post"),
        vec!["https://example.com/images/hero-photo.jpg"]
    );
}

#[test]
fn extracts_summary_from_meta_and_paragraphs() {
    let og = r#"<html><head><meta property="og:description" content="Rust keeps GPU apps fast &amp; lightweight with native rendering and tiny memory usage."></head></html>"#;
    assert_eq!(
        extract_summary(og, "Other title"),
        Some(
            "Rust keeps GPU apps fast & lightweight with native rendering and tiny memory usage."
                .to_owned()
        )
    );
    let paras = r#"<html><body><p>tiny</p><p>This article walks through building a native desktop reader with caching, prefetching, and clean summaries.</p></body></html>"#;
    assert_eq!(
            extract_summary(paras, "Title"),
            Some("This article walks through building a native desktop reader with caching, prefetching, and clean summaries.".to_owned())
        );
}

#[test]
fn picks_smallest_ollama_model() {
    let tags = r#"{"models":[{"name":"llama3:8b","size":4700000000},{"name":"qwen2.5:0.5b","size":390000000},{"name":"llama3.2:1b","size":1300000000}]}"#;
    assert_eq!(
        parse_ollama_models(tags),
        vec!["qwen2.5:0.5b", "llama3.2:1b", "llama3:8b"]
    );
    assert!(parse_ollama_models(r#"{"models":[]}"#).is_empty());
}

#[test]
fn clears_cache_cleanly() {
    let client = Client::new().unwrap();
    {
        let mut cache = client.cache.lock().unwrap();
        cache
            .feed_ids
            .insert(Feed::Top, (Instant::now(), vec![1, 2]));
        cache
            .favicons
            .insert("example.com".to_owned(), vec![1, 2, 3]);
    }
    assert_eq!(client.cache_count(), 2);
    client.clear_cache();
    assert_eq!(client.cache_count(), 0);
}

#[test]
fn caches_items_and_feeds() {
    let client = Client::new().unwrap();
    let sample = Item {
        id: 7,
        kind: "story".to_owned(),
        title: "Cached".to_owned(),
        by: "me".to_owned(),
        url: None,
        text: None,
        score: 10,
        descendants: 0,
        time: None,
        kids: Vec::new(),
        deleted: false,
        dead: false,
    };
    {
        let mut cache = client.cache.lock().unwrap();
        cache.items.insert(7, sample.clone());
        cache
            .feed_ids
            .insert(Feed::Top, (Instant::now(), vec![7, 8]));
    }
    assert_eq!(client.cached_feed_ids(Feed::Top).unwrap(), vec![7, 8]);
    assert_eq!(client.cached_item(7).unwrap().title, "Cached");
    assert_eq!(client.items_cached(&[7], true).unwrap()[0].title, "Cached");
}

#[test]
fn parses_hn_web_tokens_and_cookie() {
    let cookie = parse_user_cookie(["foo=bar", "user=alice&abc123; HttpOnly; Secure"].into_iter());
    assert_eq!(cookie.as_deref(), Some("user=alice&abc123"));
    assert_eq!(parse_user_cookie(["user=; Max-Age=0"].into_iter()), None);

    let form = r#"<form><input type="hidden" name="fnid" value="tok99"><input type="hidden" name="hmac" value="hm&amp;1"></form>"#;
    assert_eq!(extract_hidden_input(form, "fnid").as_deref(), Some("tok99"));
    assert_eq!(extract_hidden_input(form, "hmac").as_deref(), Some("hm&1"));

    let page =
        r#"<a id='up_42' href='vote?id=42&amp;how=up&amp;auth=sec&amp;goto=item%3Fid%3D42'>up</a>"#;
    assert_eq!(
        extract_vote_path(page, 42, "up").as_deref(),
        Some("vote?id=42&how=up&auth=sec&goto=item%3Fid%3D42")
    );
    assert_eq!(extract_vote_path(page, 42, "un"), None);
}

#[test]
fn decodes_item_kind_for_job_filtering() {
    let raw = r#"{"id":99,"type":"job","title":"Hiring Rust engineers","by":"acme"}"#;
    let item: Item = serde_json::from_str(raw).unwrap();
    assert!(item.is_job());
    let story: Item = serde_json::from_str(r#"{"id":100,"title":"Story"}"#).unwrap();
    assert!(!story.is_job());
}

#[test]
fn retries_transient_http_failures() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            if attempt == 0 {
                stream
                    .write_all(
                        b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .unwrap();
            } else {
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 7\r\nConnection: close\r\n\r\n[1,2,3]",
                    )
                    .unwrap();
            }
        }
    });
    let url = format!("http://{addr}/feed");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let ids = retry_transient(|| {
        client
            .get(&url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(|response| response.json::<Vec<u64>>())
    })
    .unwrap();
    assert_eq!(ids, vec![1, 2, 3]);
    server.join().unwrap();
}
