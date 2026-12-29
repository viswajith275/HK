use super::summary::{OllamaSummary, summary_prompt_body, truncate_at_sentence};
use super::*;
use crate::embed::{self, BlinkEmbedder};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Cache {
    pub(super) feed_ids: HashMap<Feed, (Instant, Vec<u64>)>,
    pub(super) searches: HashMap<String, (Instant, Vec<Item>)>,
    pub(super) items: HashMap<u64, Item>,
    pub(super) previews: HashMap<String, ArticlePreview>,
    pub(super) favicons: HashMap<String, Vec<u8>>,
    pub(super) ollama_model: Option<(Instant, Option<String>)>,
}

#[derive(Deserialize)]
pub(super) struct SearchResponse {
    #[serde(default)]
    pub(super) hits: Vec<SearchHit>,
}

#[derive(Deserialize)]
pub(super) struct SearchHit {
    #[serde(rename = "objectID")]
    pub(super) object_id: String,
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(default)]
    pub(super) url: Option<String>,
    #[serde(default)]
    pub(super) story_text: Option<String>,
    #[serde(default)]
    pub(super) author: Option<String>,
    #[serde(default)]
    pub(super) points: Option<u32>,
    #[serde(default)]
    pub(super) num_comments: Option<u32>,
    #[serde(default)]
    pub(super) created_at_i: Option<u64>,
}

#[derive(Deserialize)]
struct OllamaGenerate {
    #[serde(default)]
    response: String,
}

const REQUEST_ATTEMPTS: usize = 3;
const REQUEST_RETRY_DELAY_MS: u64 = 150;

pub(super) fn retry_transient<T>(
    mut request: impl FnMut() -> Result<T, reqwest::Error>,
) -> Result<T, reqwest::Error> {
    let mut delay = Duration::from_millis(REQUEST_RETRY_DELAY_MS);
    for attempt in 1..=REQUEST_ATTEMPTS {
        match request() {
            Ok(value) => return Ok(value),
            Err(error)
                if attempt < REQUEST_ATTEMPTS
                    && error.status().is_none_or(|status| {
                        status.is_server_error() || status.as_u16() == 429
                    }) =>
            {
                std::thread::sleep(delay);
                delay *= 2;
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!()
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::blocking::Client,
    local_http: reqwest::blocking::Client,
    // ponytail: single in-memory TTL cache mutex; move to per-table locks or disk cache if multi-session persistence is needed.
    pub(super) cache: Arc<Mutex<Cache>>,
}

impl Client {
    pub fn new() -> Result<Self, reqwest::Error> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(concat!("hk/", env!("CARGO_PKG_VERSION")))
            .pool_max_idle_per_host(16)
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .build()?;
        let local_http = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_millis(300))
            .timeout(Duration::from_secs(45))
            .build()?;
        Ok(Self {
            http,
            local_http,
            cache: Arc::new(Mutex::new(Cache::default())),
        })
    }

    fn web_http(&self) -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .user_agent(concat!("hk/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|error| error.to_string())
    }

    pub fn login(&self, username: &str, password: &str) -> Result<Session, String> {
        let acct = username.trim();
        if acct.is_empty() || password.is_empty() {
            return Err("Enter both username and password.".to_owned());
        }
        let web = self.web_http()?;
        let resp = web
            .post(format!("{HN_WEB}/login"))
            .form(&[("goto", "news"), ("acct", acct), ("pw", password)])
            .send()
            .map_err(|error| error.to_string())?;
        let cookie = parse_user_cookie(
            resp.headers()
                .get_all(reqwest::header::SET_COOKIE)
                .iter()
                .filter_map(|v| v.to_str().ok()),
        );
        if let Some(cookie) = cookie {
            return Ok(Session {
                username: acct.to_owned(),
                cookie,
            });
        }
        let body = resp.text().unwrap_or_default();
        if body.contains("Bad login") {
            Err("Invalid username or password.".to_owned())
        } else {
            Err("Login failed — Hacker News did not return a session cookie.".to_owned())
        }
    }

    pub fn vote(&self, session: &Session, item_id: u64, unvote: bool) -> Result<(), String> {
        let html = self.fetch_authed_page(&format!("{HN_WEB}/item?id={item_id}"), session)?;
        let how = if unvote { "un" } else { "up" };
        let path = extract_vote_path(&html, item_id, how).ok_or_else(|| {
            if unvote {
                "Could not find unvote token for this item.".to_owned()
            } else {
                "Could not find upvote token (item may already be upvoted or session expired)."
                    .to_owned()
            }
        })?;
        let resp = self
            .http
            .get(format!("{HN_WEB}/{path}"))
            .header(reqwest::header::COOKIE, &session.cookie)
            .send()
            .map_err(|error| error.to_string())?;
        if !resp.status().is_success() && !resp.status().is_redirection() {
            return Err(format!("Vote failed (HTTP {}).", resp.status().as_u16()));
        }
        Ok(())
    }

    pub fn post_comment(
        &self,
        session: &Session,
        parent_id: u64,
        text: &str,
    ) -> Result<(), String> {
        let body_text = text.trim();
        if body_text.is_empty() {
            return Err("Comment cannot be empty.".to_owned());
        }
        let html = self.fetch_authed_page(&format!("{HN_WEB}/item?id={parent_id}"), session)?;
        let hmac = extract_hidden_input(&html, "hmac")
            .ok_or_else(|| "Could not find comment token — please sign in again.".to_owned())?;
        let goto =
            extract_hidden_input(&html, "goto").unwrap_or_else(|| format!("item?id={parent_id}"));
        let web = self.web_http()?;
        let parent_str = parent_id.to_string();
        let resp = web
            .post(format!("{HN_WEB}/comment"))
            .header(reqwest::header::COOKIE, &session.cookie)
            .form(&[
                ("parent", parent_str.as_str()),
                ("goto", goto.as_str()),
                ("hmac", hmac.as_str()),
                ("text", body_text),
            ])
            .send()
            .map_err(|error| error.to_string())?;
        let status = resp.status();
        let body = resp.text().unwrap_or_default();
        if status.is_redirection() {
            return Ok(());
        }
        if status.is_success()
            && !body.contains("Unknown or expired link")
            && !body.contains("Please log in")
        {
            return Ok(());
        }
        Err("Comment rejected by Hacker News — try again or sign in again.".to_owned())
    }

    pub fn submit_post(
        &self,
        session: &Session,
        title: &str,
        url: &str,
        text: &str,
    ) -> Result<(), String> {
        let title = title.trim();
        let url = url.trim();
        let text = text.trim();
        if title.is_empty() {
            return Err("Title is required.".to_owned());
        }
        if url.is_empty() && text.is_empty() {
            return Err("Enter a URL or post text.".to_owned());
        }
        let html = self.fetch_authed_page(&format!("{HN_WEB}/submit"), session)?;
        let fnid = extract_hidden_input(&html, "fnid")
            .ok_or_else(|| "Could not find submit token — please sign in again.".to_owned())?;
        let fnop = extract_hidden_input(&html, "fnop").unwrap_or_else(|| "submit-page".to_owned());
        let web = self.web_http()?;
        let resp = web
            .post(format!("{HN_WEB}/r"))
            .header(reqwest::header::COOKIE, &session.cookie)
            .form(&[
                ("fnid", fnid.as_str()),
                ("fnop", fnop.as_str()),
                ("title", title),
                ("url", url),
                ("text", text),
            ])
            .send()
            .map_err(|error| error.to_string())?;
        let status = resp.status();
        let body = resp.text().unwrap_or_default();
        if status.is_redirection() {
            return Ok(());
        }
        if status.is_success()
            && !body.contains("Unknown or expired link")
            && !body.contains("Please log in")
            && !body.contains("That title")
        {
            return Ok(());
        }
        Err("Post rejected by Hacker News — check title/URL and try again.".to_owned())
    }

    fn fetch_authed_page(&self, url: &str, session: &Session) -> Result<String, String> {
        let resp = self
            .http
            .get(url)
            .header(reqwest::header::COOKIE, &session.cookie)
            .send()
            .map_err(|error| error.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Request failed (HTTP {}).", resp.status().as_u16()));
        }
        resp.text().map_err(|error| error.to_string())
    }

    pub fn feed_ids(&self, feed: Feed, force: bool) -> Result<Vec<u64>, String> {
        if !force
            && let Ok(cache) = self.cache.lock()
            && let Some((at, ids)) = cache.feed_ids.get(&feed)
            && at.elapsed() < FEED_TTL
        {
            return Ok(ids.clone());
        }
        let ids = retry_transient(|| {
            self.http
                .get(format!("{API}/{}.json", feed.endpoint()))
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .and_then(|response| response.json::<Vec<u64>>())
        })
        .map_err(|error| error.to_string())?;
        if let Ok(mut cache) = self.cache.lock() {
            cache.feed_ids.insert(feed, (Instant::now(), ids.clone()));
        }
        Ok(ids)
    }

    pub fn story_kids(&self, story_id: u64, force: bool) -> Result<Vec<u64>, String> {
        if !force
            && let Ok(cache) = self.cache.lock()
            && let Some(item) = cache.items.get(&story_id)
        {
            return Ok(item.kids.clone());
        }
        let Some(story) = self.item(story_id).map_err(|error| error.to_string())? else {
            return Ok(Vec::new());
        };
        let kids = story.kids.clone();
        if let Ok(mut cache) = self.cache.lock() {
            cache.items.insert(story_id, story);
        }
        Ok(kids)
    }

    pub fn cached_feed_ids(&self, feed: Feed) -> Option<Vec<u64>> {
        let cache = self.cache.lock().ok()?;
        let (at, ids) = cache.feed_ids.get(&feed)?;
        (at.elapsed() < FEED_TTL).then(|| ids.clone())
    }

    pub fn cached_preview(&self, url: &str) -> Option<ArticlePreview> {
        self.cache.lock().ok()?.previews.get(url).cloned()
    }

    pub fn cached_item(&self, id: u64) -> Option<Item> {
        self.cache.lock().ok()?.items.get(&id).cloned()
    }

    pub fn item(&self, id: u64) -> Result<Option<Item>, reqwest::Error> {
        retry_transient(|| {
            self.http
                .get(format!("{API}/item/{id}.json"))
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .and_then(|response| response.json::<Option<Item>>())
        })
    }

    // ponytail: bounded 8-thread fan-out over blocking reqwest; switch to async if concurrency grows past desktop feeds.
    pub fn items_cached(&self, ids: &[u64], use_cache: bool) -> Result<Vec<Item>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut cached_map = HashMap::new();
        let mut missing = Vec::new();
        if use_cache && let Ok(cache) = self.cache.lock() {
            for &id in ids {
                if let Some(item) = cache.items.get(&id) {
                    cached_map.insert(id, item.clone());
                } else {
                    missing.push(id);
                }
            }
        } else {
            missing.extend_from_slice(ids);
        }

        let mut first_error = None;
        let mut ok_count = cached_map.len();
        if !missing.is_empty() {
            let workers = missing.len().min(8);
            let fetched = std::thread::scope(|scope| {
                let handles = (0..workers)
                    .map(|worker| {
                        let missing = &missing;
                        scope.spawn(move || {
                            (worker..missing.len())
                                .step_by(workers)
                                .map(|idx| (missing[idx], self.item(missing[idx])))
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect::<Vec<_>>();
                handles.into_iter().try_fold(
                    Vec::with_capacity(missing.len()),
                    |mut all, handle| {
                        let mut chunk = handle
                            .join()
                            .map_err(|_| "A request worker failed".to_owned())?;
                        all.append(&mut chunk);
                        Ok::<_, String>(all)
                    },
                )
            })?;

            if let Ok(mut cache) = self.cache.lock() {
                if cache.items.len() + fetched.len() > MAX_CACHED_ITEMS {
                    cache.items.clear();
                }
                for (id, result) in fetched {
                    match result {
                        Ok(Some(item)) if !item.deleted && !item.dead => {
                            ok_count += 1;
                            cache.items.insert(id, item.clone());
                            cached_map.insert(id, item);
                        }
                        Ok(_) => ok_count += 1,
                        Err(error) => {
                            if first_error.is_none() {
                                first_error = Some(error.to_string());
                            }
                        }
                    }
                }
            }
        }

        if ok_count == 0
            && let Some(error) = first_error
        {
            return Err(error);
        }

        Ok(ids.iter().filter_map(|id| cached_map.remove(id)).collect())
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Item>, String> {
        let key = query.to_ascii_lowercase();
        if let Ok(cache) = self.cache.lock()
            && let Some((at, items)) = cache.searches.get(&key)
            && at.elapsed() < FEED_TTL
        {
            return Ok(items.clone());
        }
        let limit = limit.to_string();
        let hits = retry_transient(|| {
            self.http
                .get(SEARCH)
                .query(&[
                    ("query", query),
                    ("tags", "story"),
                    ("hitsPerPage", limit.as_str()),
                ])
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .and_then(|response| response.json::<SearchResponse>())
        })
        .map_err(|error| error.to_string())?
        .hits;
        let items: Vec<Item> = hits
            .into_iter()
            .filter_map(|hit| {
                Some(Item {
                    id: hit.object_id.parse().ok()?,
                    kind: "story".to_owned(),
                    title: hit.title.unwrap_or_default(),
                    url: hit.url.filter(|url| !url.trim().is_empty()),
                    text: hit.story_text.filter(|text| !text.trim().is_empty()),
                    by: hit.author.unwrap_or_default(),
                    score: hit.points.unwrap_or(0),
                    descendants: hit.num_comments.unwrap_or(0),
                    time: hit.created_at_i,
                    kids: Vec::new(),
                    deleted: false,
                    dead: false,
                })
            })
            .collect();
        if let Ok(mut cache) = self.cache.lock() {
            cache.searches.insert(key, (Instant::now(), items.clone()));
        }
        Ok(items)
    }

    pub fn fetch_bytes(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        self.fetch_bytes_with_timeout(url, max_bytes, None)
    }

    fn fetch_bytes_with_timeout(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Option<Duration>,
    ) -> Result<Vec<u8>, String> {
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err("Unsupported URL scheme".to_owned());
        }
        let mut request = self.http.get(url);
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        let response = request
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| error.to_string())?;
        let mut buf = Vec::with_capacity(max_bytes.min(64 * 1024));
        response
            .take(max_bytes as u64)
            .read_to_end(&mut buf)
            .map_err(|error| error.to_string())?;
        Ok(buf)
    }

    /// Fast single-fetch thumbnail + excerpt (no LLM call) for on-screen feed cards, cached by URL.
    pub fn fetch_card_preview(&self, article_url: &str, title: &str) -> ArticlePreview {
        if let Some(cached) = self.cached_preview(article_url) {
            return cached;
        }
        let mut preview = ArticlePreview::default();
        if let Ok(bytes) = self.fetch_bytes(article_url, MAX_HTML_BYTES) {
            let html = String::from_utf8_lossy(&bytes);
            preview.body = extract_article_body(&html);
            if let Some(excerpt) = extract_summary(&html, title) {
                preview.summary = Some(excerpt.clone());
                preview.summary_source = Some("excerpt".to_owned());
                preview.excerpt = Some(excerpt);
            }
            // Thumbnails are optional: cap the whole attempt so a slow image host delays the
            // article text by seconds at most. shortcut: one 3s budget, raise if thumbnails miss.
            let deadline = Instant::now() + Duration::from_secs(3);
            for img_url in extract_image_candidates(&html, article_url) {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                if let Ok(img) =
                    self.fetch_bytes_with_timeout(&img_url, MAX_IMAGE_BYTES, Some(remaining))
                    && img.len() >= 1024
                {
                    preview.image = Some(img);
                    break;
                }
            }
        } else {
            preview.fetch_failed = true;
        }
        // Don't cache transient failures so reopening the story can retry the request.
        if !preview.fetch_failed
            && let Ok(mut cache) = self.cache.lock()
        {
            if cache.previews.len() >= MAX_CACHED_PREVIEWS {
                cache.previews.clear();
            }
            cache
                .previews
                .insert(article_url.to_owned(), preview.clone());
        }
        preview
    }

    pub fn cache_count(&self) -> usize {
        self.cache.lock().map_or(0, |c| {
            c.feed_ids.len()
                + c.searches.len()
                + c.items.len()
                + c.previews.len()
                + c.favicons.len()
        })
    }

    pub fn clear_cache(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.feed_ids.clear();
            cache.searches.clear();
            cache.items.clear();
            cache.previews.clear();
            cache.favicons.clear();
            cache.ollama_model = None;
        }
    }

    pub fn list_ollama_models(&self) -> Result<Vec<String>, String> {
        let body = self
            .local_http
            .get(format!("{OLLAMA_BASE}/api/tags"))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|_| "Ollama not running at 127.0.0.1:11434".to_owned())?
            .text()
            .map_err(|e| e.to_string())?;
        Ok(parse_ollama_models(&body))
    }

    /// Queries GitHub's latest release endpoint (falling back to tags if no release exists yet).
    pub fn latest_release(&self) -> Result<Option<ReleaseInfo>, String> {
        let resp = self
            .http
            .get(GITHUB_LATEST_RELEASE)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| format!("Could not check updates: {e}"))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            let tags_resp = self
                .http
                .get(GITHUB_TAGS)
                .header("Accept", "application/vnd.github+json")
                .send()
                .map_err(|e| format!("Could not check updates: {e}"))?;
            if tags_resp.status() == reqwest::StatusCode::NOT_FOUND {
                return Ok(None);
            }
            let tags_resp = tags_resp
                .error_for_status()
                .map_err(|e| format!("Could not check updates: {e}"))?;
            #[derive(Deserialize)]
            struct Tag {
                name: String,
            }
            let tags = tags_resp
                .json::<Vec<Tag>>()
                .map_err(|e| format!("Invalid tags response: {e}"))?;
            return Ok(tags.into_iter().next().map(|t| ReleaseInfo {
                html_url: format!("{GITHUB_REPO}/releases/tag/{}", t.name),
                tag_name: t.name,
            }));
        }
        let info = resp
            .error_for_status()
            .map_err(|e| format!("Could not check updates: {e}"))?
            .json::<ReleaseInfo>()
            .map_err(|e| format!("Invalid release response: {e}"))?;
        Ok(Some(info))
    }

    pub fn fetch_article_preview_with(
        &self,
        article_url: &str,
        title: &str,
        use_local_model: bool,
        preferred_model: Option<&str>,
    ) -> ArticlePreview {
        self.fetch_article_preview_with_force(
            article_url,
            title,
            use_local_model,
            preferred_model,
            false,
        )
    }

    pub fn fetch_article_preview_with_force(
        &self,
        article_url: &str,
        title: &str,
        use_local_model: bool,
        preferred_model: Option<&str>,
        force: bool,
    ) -> ArticlePreview {
        let mut preview = self.fetch_card_preview(article_url, title);
        let cached_source = preview.summary_source.as_deref();
        let cached_is_model = cached_source.is_some_and(is_model_summary_source);
        let cached_current_model =
            cached_source.is_some_and(|source| is_current_model_summary(source, preferred_model));
        if (cached_is_model && !use_local_model) || (!force && cached_current_model) {
            return preview;
        }
        let body = preview
            .body
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty());
        let excerpt = preview.excerpt.clone();
        let fallback_text = body.or(excerpt
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty()));
        let Some(text) = fallback_text else {
            return preview;
        };
        let embedder = BlinkEmbedder;
        let mut changed = false;
        if use_local_model && let Some(body) = body {
            let prompt_body = summary_prompt_body(body);
            match self.summarize_with_ollama(title, &prompt_body, preferred_model) {
                OllamaSummary::Ready { source, summary } => {
                    preview.summary = Some(summary);
                    preview.summary_source = Some(source);
                    changed = true;
                }
                OllamaSummary::Rejected => {
                    if let Some(excerpt) = excerpt {
                        preview.summary = Some(excerpt);
                        preview.summary_source = Some("excerpt".to_owned());
                        changed = true;
                    } else if let Some(extractive) = embed::extractive_summary(&embedder, text, 4) {
                        preview.summary = Some(extractive);
                        preview.summary_source = Some("extractive".to_owned());
                        changed = true;
                    }
                }
                OllamaSummary::Unavailable => {
                    if let Some(extractive) = embed::extractive_summary(&embedder, text, 4) {
                        preview.summary = Some(extractive);
                        preview.summary_source = Some("extractive".to_owned());
                        changed = true;
                    }
                }
            }
        } else if let Some(extractive) = embed::extractive_summary(&embedder, text, 4) {
            preview.summary = Some(extractive);
            preview.summary_source = Some("extractive".to_owned());
            changed = true;
        }
        if changed && let Ok(mut cache) = self.cache.lock() {
            cache
                .previews
                .insert(article_url.to_owned(), preview.clone());
        }
        preview
    }

    fn ollama_model(&self) -> Option<String> {
        if let Ok(cache) = self.cache.lock()
            && let Some((at, model)) = &cache.ollama_model
            && at.elapsed() < OLLAMA_TTL
        {
            return model.clone();
        }
        let found = self
            .list_ollama_models()
            .ok()
            .and_then(|models| pick_ollama_model(&models));
        if let Ok(mut cache) = self.cache.lock() {
            cache.ollama_model = Some((Instant::now(), found.clone()));
        }
        found
    }

    fn summarize_with_ollama(
        &self,
        title: &str,
        body: &str,
        preferred_model: Option<&str>,
    ) -> OllamaSummary {
        let Some(model) = preferred_model
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .or_else(|| self.ollama_model())
        else {
            return OllamaSummary::Unavailable;
        };
        let clipped = truncate_at_sentence(body, 6000);
        let prompt = format!("Title: {title}\n\nArticle:\n{clipped}");
        let body = serde_json::json!({
            "model": model,
            "prompt": prompt,
            "system": SUMMARY_SYSTEM_PROMPT,
            "stream": false,
            "keep_alive": "30m",
            "options": {
                "temperature": 0,
                "seed": 42,
                "top_k": 1,
                "num_predict": 110,
                "num_ctx": 4096
            }
        });
        let resp: OllamaGenerate = match self
            .local_http
            .post(format!("{OLLAMA_BASE}/api/generate"))
            .json(&body)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(reqwest::blocking::Response::json)
        {
            Ok(resp) => resp,
            Err(_) => return OllamaSummary::Unavailable,
        };
        match clean_model_summary(&resp.response, title) {
            Some(summary) => OllamaSummary::Ready {
                source: model_summary_source(&model),
                summary,
            },
            None => OllamaSummary::Rejected,
        }
    }

    pub fn fetch_favicon(&self, host: &str) -> Option<Vec<u8>> {
        if host.is_empty() || host.contains('/') || host.contains('?') {
            return None;
        }
        if let Ok(cache) = self.cache.lock()
            && let Some(bytes) = cache.favicons.get(host)
        {
            return Some(bytes.clone());
        }
        let url = format!("https://www.google.com/s2/favicons?domain={host}&sz=32");
        let bytes = self.fetch_bytes(&url, MAX_FAVICON_BYTES).ok()?;
        if bytes.is_empty() {
            return None;
        }
        if let Ok(mut cache) = self.cache.lock() {
            if cache.favicons.len() >= MAX_CACHED_FAVICONS {
                cache.favicons.clear();
            }
            cache.favicons.insert(host.to_owned(), bytes.clone());
        }
        Some(bytes)
    }
}
