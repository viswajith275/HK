use hk::hn::{
    Feed, Item, domain, extract_image_candidates, extract_og_image, extract_summary,
    is_newer_version, parse_ollama_models, plain_text, relative_time, resolve_url,
};

fn story(id: u64, title: &str, url: Option<&str>) -> Item {
    Item {
        id,
        kind: "story".to_owned(),
        title: title.to_owned(),
        by: "alice".to_owned(),
        url: url.map(str::to_owned),
        text: None,
        score: 10,
        descendants: 2,
        time: None,
        kids: Vec::new(),
        deleted: false,
        dead: false,
    }
}

#[test]
fn item_helpers_and_urls() {
    let ext = story(42, "Rust", Some("https://www.rust-lang.org/learn"));
    assert!(!ext.is_job());
    assert_eq!(ext.external_url(), Some("https://www.rust-lang.org/learn"));
    assert_eq!(ext.hn_url(), "https://news.ycombinator.com/item?id=42");
    assert_eq!(ext.domain(), "rust-lang.org");

    let ask = story(43, "Ask HN", Some("   "));
    assert_eq!(ask.external_url(), None);
    assert_eq!(ask.domain(), "news.ycombinator.com");

    let mut job = story(44, "Hiring", None);
    job.kind = "job".to_owned();
    assert!(job.is_job());
}

#[test]
fn feed_metadata_is_complete() {
    assert_eq!(Feed::ALL.len(), 6);
    assert_eq!(Feed::Top.label(), "Top");
    assert_eq!(Feed::Jobs.label(), "Jobs");
}

#[test]
fn html_and_entity_decoding() {
    let input = "First<p>It&#x27;s &lt;good&gt; &amp; &quot;clean&quot;.<br/>Next <a href=\"https://example.com\">a&#x2F;b</a>";
    assert_eq!(
        plain_text(input),
        "First\n\nIt's <good> & \"clean\".\nNext a/b"
    );
    assert_eq!(plain_text("a & b &amp; c"), "a & b & c");
    assert_eq!(plain_text("&#65;&#x42;&apos;"), "AB'");
}

#[test]
fn url_resolution_and_domain_extraction() {
    assert_eq!(
        resolve_url("https://example.com/dir/page.html", "/img/a.png"),
        Some("https://example.com/img/a.png".to_owned())
    );
    assert_eq!(
        resolve_url("https://example.com/dir/page.html", "sub/a.png"),
        Some("https://example.com/dir/sub/a.png".to_owned())
    );
    assert_eq!(
        resolve_url("https://example.com/a", "//cdn.example.com/x.jpg"),
        Some("https://cdn.example.com/x.jpg".to_owned())
    );
    assert_eq!(resolve_url("https://example.com", "javascript:alert(1)"), None);
    assert_eq!(resolve_url("https://example.com", ""), None);
    assert_eq!(domain(Some("https://www.example.com/a")), "example.com");
    assert_eq!(domain(None), "news.ycombinator.com");
}

#[test]
fn relative_time_formatting() {
    assert_eq!(relative_time(Some(1_000), 1_030), "just now");
    assert_eq!(relative_time(Some(1_000), 1_600), "10m ago");
    assert_eq!(relative_time(Some(1_000), 8_200), "2h ago");
    assert_eq!(relative_time(Some(1_000), 1_000 + 86_400 * 3), "3d ago");
    assert_eq!(relative_time(Some(1_000), 1_000 + 86_400 * 60), "2mo ago");
    assert_eq!(relative_time(Some(1_000), 1_000 + 86_400 * 400), "1y ago");
    assert_eq!(relative_time(None, 2_000), "");
}

#[test]
fn og_image_and_summary_extraction() {
    let html = r#"<html><head>
        <meta content="/assets/hero.png?v=1&amp;w=800" property="og:image">
        <meta property="og:description" content="Rust keeps GPU apps fast &amp; lightweight with native rendering and tiny memory usage.">
    </head></html>"#;
    assert_eq!(
        extract_og_image(html, "https://blog.example.com/posts/hello"),
        Some("https://blog.example.com/assets/hero.png?v=1&w=800".to_owned())
    );
    assert_eq!(
        extract_summary(html, "Other title"),
        Some("Rust keeps GPU apps fast & lightweight with native rendering and tiny memory usage.".to_owned())
    );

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
fn ollama_model_sorting_and_semver_comparison() {
    let tags = r#"{"models":[{"name":"llama3:8b","size":4700000000},{"name":"unknown","size":0},{"name":"qwen2.5:0.5b","size":390000000}]}"#;
    assert_eq!(
        parse_ollama_models(tags),
        vec!["qwen2.5:0.5b", "llama3:8b", "unknown"]
    );
    assert!(parse_ollama_models(r#"{"models":[]}"#).is_empty());

    assert!(is_newer_version("v0.2.0", "0.1.0"));
    assert!(is_newer_version("V1.0.0", "0.9.9"));
    assert!(is_newer_version("0.1.0", "0.1.0-rc1"));
    assert!(!is_newer_version("v0.1.0", "0.1.0"));
    assert!(!is_newer_version("v0.1.0-rc1", "0.1.0"));
    assert!(!is_newer_version("v0.0.9", "0.1.0"));
}
