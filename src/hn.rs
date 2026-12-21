use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const API: &str = "https://hacker-news.firebaseio.com/v0";
const SEARCH: &str = "https://hn.algolia.com/api/v1/search";
const HN_WEB: &str = "https://news.ycombinator.com";
const OLLAMA_BASE: &str = "http://127.0.0.1:11434";
const GITHUB_REPO: &str = "https://github.com/viswajith275/HK";
const GITHUB_LATEST_RELEASE: &str = "https://api.github.com/repos/viswajith275/HK/releases/latest";
const GITHUB_TAGS: &str = "https://api.github.com/repos/viswajith275/HK/tags?per_page=1";

/// Latest GitHub release metadata.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
}

pub fn is_newer_version(latest_tag: &str, current: &str) -> bool {
    let parse = |s: &str| -> (Vec<u64>, bool) {
        let trimmed = s.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = trimmed.split_once('-').map_or((trimmed, false), |(c, _)| (c, true));
        let nums = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect();
        (nums, pre)
    };
    let (mut l_nums, l_pre) = parse(latest_tag);
    let (mut c_nums, c_pre) = parse(current);
    let len = l_nums.len().max(c_nums.len());
    l_nums.resize(len, 0);
    c_nums.resize(len, 0);
    match l_nums.cmp(&c_nums) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => c_pre && !l_pre,
    }
}

/// Active Hacker News web session (only stores the session cookie, never the password).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub username: String,
    pub cookie: String,
}

const FEED_TTL: Duration = Duration::from_secs(120);
const OLLAMA_TTL: Duration = Duration::from_secs(60);

const MAX_HTML_BYTES: usize = 256 * 1024;
const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_FAVICON_BYTES: usize = 128 * 1024;
const MAX_CACHED_ITEMS: usize = 1000;
const MAX_CACHED_PREVIEWS: usize = 120;
const MAX_CACHED_FAVICONS: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feed {
    Top,
    Best,
    New,
    Ask,
    Show,
    Jobs,
}

impl Feed {
    pub const ALL: [Self; 6] = [
        Self::Top,
        Self::Best,
        Self::New,
        Self::Ask,
        Self::Show,
        Self::Jobs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Best => "Best",
            Self::New => "New",
            Self::Ask => "Ask HN",
            Self::Show => "Show HN",
            Self::Jobs => "Jobs",
        }
    }

    fn endpoint(self) -> &'static str {
        match self {
            Self::Top => "topstories",
            Self::Best => "beststories",
            Self::New => "newstories",
            Self::Ask => "askstories",
            Self::Show => "showstories",
            Self::Jobs => "jobstories",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    pub id: u64,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub score: u32,
    #[serde(default)]
    pub descendants: u32,
    #[serde(default)]
    pub time: Option<u64>,
    #[serde(default)]
    pub kids: Vec<u64>,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub dead: bool,
}

impl Item {
    pub fn is_job(&self) -> bool {
        self.kind == "job"
    }

    pub fn external_url(&self) -> Option<&str> {
        self.url.as_deref().filter(|url| !url.trim().is_empty())
    }

    pub fn hn_url(&self) -> String {
        format!("https://news.ycombinator.com/item?id={}", self.id)
    }

    pub fn domain(&self) -> &str {
        domain(self.external_url())
    }
}

#[derive(Clone, Debug, Default)]
pub struct ArticlePreview {
    pub image: Option<Vec<u8>>,
    pub summary: Option<String>,
    pub summary_source: Option<String>,
    pub excerpt: Option<String>,
}

#[derive(Default)]
struct Cache {
    feed_ids: HashMap<Feed, (Instant, Vec<u64>)>,
    searches: HashMap<String, (Instant, Vec<Item>)>,
    items: HashMap<u64, Item>,
    previews: HashMap<String, ArticlePreview>,
    favicons: HashMap<String, Vec<u8>>,
    ollama_model: Option<(Instant, Option<String>)>,
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    hits: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    #[serde(rename = "objectID")]
    object_id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    story_text: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    points: Option<u32>,
    #[serde(default)]
    num_comments: Option<u32>,
    #[serde(default)]
    created_at_i: Option<u64>,
}

#[derive(Deserialize)]
struct OllamaTags {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize)]
struct OllamaModel {
    name: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct OllamaGenerate {
    #[serde(default)]
    response: String,
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::blocking::Client,
    local_http: reqwest::blocking::Client,
    // ponytail: single in-memory TTL cache mutex; move to per-table locks or disk cache if multi-session persistence is needed.
    cache: Arc<Mutex<Cache>>,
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
            .timeout(Duration::from_secs(8))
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
        let goto = extract_hidden_input(&html, "goto")
            .unwrap_or_else(|| format!("item?id={parent_id}"));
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
        let ids = self
            .http
            .get(format!("{API}/{}.json", feed.endpoint()))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(|response| response.json::<Vec<u64>>())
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
        self.http
            .get(format!("{API}/item/{id}.json"))
            .send()?
            .error_for_status()?
            .json::<Option<Item>>()
    }

    // ponytail: bounded 8-thread fan-out over blocking reqwest; switch to async if concurrency grows past desktop feeds.
    pub fn items_cached(&self, ids: &[u64], use_cache: bool) -> Result<Vec<Item>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut cached_map = HashMap::new();
        let mut missing = Vec::new();
        if use_cache
            && let Ok(cache) = self.cache.lock()
        {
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
                handles
                    .into_iter()
                    .try_fold(Vec::with_capacity(missing.len()), |mut all, handle| {
                        let mut chunk = handle
                            .join()
                            .map_err(|_| "A request worker failed".to_owned())?;
                        all.append(&mut chunk);
                        Ok::<_, String>(all)
                    })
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

        Ok(ids
            .iter()
            .filter_map(|id| cached_map.remove(id))
            .collect())
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Item>, String> {
        let key = query.to_ascii_lowercase();
        if let Ok(cache) = self.cache.lock()
            && let Some((at, items)) = cache.searches.get(&key)
            && at.elapsed() < FEED_TTL
        {
            return Ok(items.clone());
        }
        let hits = self
            .http
            .get(SEARCH)
            .query(&[
                ("query", query),
                ("tags", "story"),
                ("hitsPerPage", &limit.to_string()),
            ])
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(|response| response.json::<SearchResponse>())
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
            cache
                .searches
                .insert(key, (Instant::now(), items.clone()));
        }
        Ok(items)
    }

    pub fn fetch_bytes(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err("Unsupported URL scheme".to_owned());
        }
        let response = self
            .http
            .get(url)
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
            for img_url in extract_image_candidates(&html, article_url) {
                if let Ok(img) = self.fetch_bytes(&img_url, MAX_IMAGE_BYTES)
                    && img.len() >= 1024
                {
                    preview.image = Some(img);
                    break;
                }
            }
            if let Some(excerpt) = extract_summary(&html, title) {
                preview.summary = Some(excerpt.clone());
                preview.summary_source = Some("excerpt".to_owned());
                preview.excerpt = Some(excerpt);
            }
        }
        if let Ok(mut cache) = self.cache.lock() {
            if cache.previews.len() >= MAX_CACHED_PREVIEWS {
                cache.previews.clear();
            }
            cache.previews.insert(article_url.to_owned(), preview.clone());
        }
        preview
    }

    pub fn cache_count(&self) -> usize {
        self.cache.lock().map_or(0, |c| {
            c.feed_ids.len() + c.searches.len() + c.items.len() + c.previews.len() + c.favicons.len()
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

    /// Lists locally installed Ollama models sorted smallest-first.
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

    /// Returns cached card preview and optionally upgrades summary using a local Ollama model.
    pub fn fetch_article_preview_with(
        &self,
        article_url: &str,
        title: &str,
        use_local_model: bool,
        preferred_model: Option<&str>,
    ) -> ArticlePreview {
        let mut preview = self.fetch_card_preview(article_url, title);
        if !use_local_model {
            return preview;
        }
        if preview.summary_source.as_deref() == Some("excerpt")
            && let Some(ref text) = preview.excerpt
            && let Some((model, model_summary)) =
                self.summarize_with_ollama(title, text, preferred_model)
        {
            preview.summary = Some(model_summary);
            preview.summary_source = Some(model);
            if let Ok(mut cache) = self.cache.lock() {
                cache.previews.insert(article_url.to_owned(), preview.clone());
            }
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
            .and_then(|models| models.into_iter().next());
        if let Ok(mut cache) = self.cache.lock() {
            cache.ollama_model = Some((Instant::now(), found.clone()));
        }
        found
    }

    fn summarize_with_ollama(
        &self,
        title: &str,
        text: &str,
        preferred_model: Option<&str>,
    ) -> Option<(String, String)> {
        let model = preferred_model
            .filter(|m| !m.trim().is_empty())
            .map(str::to_owned)
            .or_else(|| self.ollama_model())?;
        let clipped: String = text.chars().take(1800).collect();
        let prompt = format!(
            "Summarize this Hacker News link in 2 concise plain sentences. No preamble.\nTitle: {title}\nText: {clipped}"
        );
        let body = serde_json::json!({
            "model": model,
            "prompt": prompt,
            "stream": false,
            "options": { "num_predict": 96, "temperature": 0.2 }
        });
        let resp: OllamaGenerate = self
            .local_http
            .post(format!("{OLLAMA_BASE}/api/generate"))
            .json(&body)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .ok()?
            .json()
            .ok()?;
        let cleaned = resp.response.trim();
        (!cleaned.is_empty()).then(|| (model, cleaned.to_owned()))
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

pub fn parse_ollama_models(tags_json: &str) -> Vec<String> {
    let Ok(mut parsed) = serde_json::from_str::<OllamaTags>(tags_json) else {
        return Vec::new();
    };
    parsed
        .models
        .sort_by_key(|m| if m.size == 0 { u64::MAX } else { m.size });
    parsed.models.into_iter().map(|m| m.name).collect()
}

/// Extract a concise summary from `og:description`, `meta name="description"`, or leading `<p>` tags.
pub fn extract_summary(html: &str, title: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut meta_desc = None;
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find("<meta") {
        let start = cursor + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        cursor = end;

        let is_og = attr_value(tag, tag_lower, "property")
            .is_some_and(|v| v.eq_ignore_ascii_case("og:description"));
        let is_desc = attr_value(tag, tag_lower, "name")
            .is_some_and(|v| v.eq_ignore_ascii_case("description") || v.eq_ignore_ascii_case("twitter:description"));
        if (is_og || is_desc)
            && let Some(raw) = attr_value(tag, tag_lower, "content")
        {
            let cleaned = collapse_ws(&plain_text(raw));
            if cleaned.len() >= 40 && !cleaned.eq_ignore_ascii_case(title.trim()) {
                meta_desc = Some(truncate_summary(&cleaned, 340));
                if is_og {
                    break;
                }
            }
        }
    }
    if meta_desc.is_some() {
        return meta_desc;
    }

    // Fallback: collect up to 3 readable paragraphs.
    let mut paras = Vec::new();
    let mut p_cursor = 0usize;
    let mut total_len = 0usize;
    while let Some(rel) = lower[p_cursor..].find("<p") {
        let open = p_cursor + rel;
        let after_p = lower[open + 2..].chars().next().unwrap_or(' ');
        if after_p != '>' && !after_p.is_ascii_whitespace() {
            p_cursor = open + 2;
            continue;
        }
        let Some(gt_rel) = lower[open..].find('>') else {
            break;
        };
        let content_start = open + gt_rel + 1;
        let Some(close_rel) = lower[content_start..].find("</p>") else {
            break;
        };
        let content_end = content_start + close_rel;
        p_cursor = content_end + 4;
        let cleaned = collapse_ws(&plain_text(&html[content_start..content_end]));
        if cleaned.len() >= 40 {
            total_len += cleaned.len();
            paras.push(cleaned);
            if paras.len() >= 2 || total_len >= 280 {
                break;
            }
        }
    }
    if paras.is_empty() {
        None
    } else {
        Some(truncate_summary(&paras.join(" "), 340))
    }
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_summary(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let slice: String = s.chars().take(max_chars).collect();
    if let Some(pos) = slice.rfind(". ")
        && pos > max_chars / 2
    {
        return format!("{}.", &slice[..pos]);
    }
    let trimmed = slice
        .rfind(' ')
        .map_or(slice.as_str(), |pos| &slice[..pos])
        .trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '-'));
    format!("{trimmed}…")
}

/// Extract `og:image`, `twitter:image`, and clean article `<img>` candidates (skipping icons/logos/tiny tags).
pub fn extract_image_candidates(html: &str, base_url: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let push_unique = |list: &mut Vec<String>, candidate: String| {
        if !list.contains(&candidate) && list.len() < 4 {
            list.push(candidate);
        }
    };

    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find("<meta") {
        let start = cursor + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        cursor = end;

        let is_og = attr_value(tag, tag_lower, "property").is_some_and(|v| {
            v.eq_ignore_ascii_case("og:image") || v.eq_ignore_ascii_case("og:image:secure_url")
        });
        let is_twitter = attr_value(tag, tag_lower, "name").is_some_and(|v| {
            v.eq_ignore_ascii_case("twitter:image") || v.eq_ignore_ascii_case("twitter:image:src")
        });
        if (is_og || is_twitter)
            && let Some(raw) = attr_value(tag, tag_lower, "content")
            && let Some(resolved) = resolve_url(base_url, &plain_text(raw))
            && !is_junk_image_url(&resolved)
        {
            push_unique(&mut out, resolved);
        }
    }

    // Fallback: scan article <img> tags if meta image is absent or fails to load.
    let mut cursor = 0usize;
    while out.len() < 4
        && let Some(rel) = lower[cursor..].find("<img")
    {
        let start = cursor + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        cursor = end;

        let w = attr_value(tag, tag_lower, "width").and_then(|v| v.trim().parse::<u32>().ok());
        let h = attr_value(tag, tag_lower, "height").and_then(|v| v.trim().parse::<u32>().ok());
        if w.is_some_and(|n| n > 0 && n < 200) || h.is_some_and(|n| n > 0 && n < 120) {
            continue;
        }
        let raw_src = attr_value(tag, tag_lower, "src")
            .or_else(|| attr_value(tag, tag_lower, "data-src"));
        if let Some(raw) = raw_src
            && let Some(resolved) = resolve_url(base_url, &plain_text(raw))
            && !is_junk_image_url(&resolved)
        {
            push_unique(&mut out, resolved);
        }
    }
    out
}

fn is_junk_image_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let path = lower.split('?').next().unwrap_or(&lower);
    if path.ends_with(".svg") || path.ends_with(".ico") || lower.starts_with("data:") {
        return true;
    }
    const SKIP: &[&str] = &[
        "favicon", "logo", "avatar", "sprite", "pixel", "badge", "emoji", "tracking", "spacer",
        "1x1", "icon-", "/icon",
    ];
    SKIP.iter().any(|needle| lower.contains(needle))
}

#[cfg(test)]
pub fn extract_og_image(html: &str, base_url: &str) -> Option<String> {
    extract_image_candidates(html, base_url).into_iter().next()
}

fn attr_value<'a>(tag: &'a str, tag_lower: &str, name: &str) -> Option<&'a str> {
    let mut search = 0usize;
    while let Some(pos) = tag_lower[search..].find(name) {
        let idx = search + pos;
        let before_ok = idx == 0 || tag_lower.as_bytes()[idx - 1].is_ascii_whitespace();
        let after = idx + name.len();
        search = after;
        if !before_ok {
            continue;
        }
        let rest = tag[after..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(inner) = rest.strip_prefix('"') {
            return inner.split('"').next();
        }
        if let Some(inner) = rest.strip_prefix('\'') {
            return inner.split('\'').next();
        }
        return rest
            .split(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .next()
            .filter(|v| !v.is_empty());
    }
    None
}

pub fn parse_user_cookie<'a>(headers: impl Iterator<Item = &'a str>) -> Option<String> {
    for raw in headers {
        let pair = raw.split(';').next()?.trim();
        if pair.starts_with("user=") && pair.len() > 5 {
            return Some(pair.to_owned());
        }
    }
    None
}

pub fn extract_hidden_input(html: &str, name: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("<input") {
        let start = pos + rel;
        let end = lower[start..].find('>').map(|e| start + e + 1)?;
        pos = end;
        let tag = &html[start..end];
        let tag_lower = &lower[start..end];
        if attr_value(tag, tag_lower, "name") == Some(name)
            && let Some(val) = attr_value(tag, tag_lower, "value")
        {
            return Some(plain_text(val));
        }
    }
    None
}

pub fn extract_vote_path(html: &str, item_id: u64, how: &str) -> Option<String> {
    let needle = format!("vote?id={item_id}&how={how}&");
    let needle_esc = format!("vote?id={item_id}&amp;how={how}&amp;");
    let mut search = 0usize;
    while let Some(rel) = html[search..].find("vote?id=") {
        let start = search + rel;
        let rest = &html[start..];
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        let raw = &rest[..end];
        search = start + end.max(1);
        if raw.starts_with(&needle) || raw.starts_with(&needle_esc) {
            return Some(plain_text(raw));
        }
    }
    None
}

pub fn resolve_url(base: &str, candidate: &str) -> Option<String> {
    let c = candidate.trim();
    if c.is_empty() || c.chars().any(char::is_control) {
        return None;
    }
    let lower = c.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(c.to_owned());
    }
    if lower.starts_with("//") {
        let scheme = base.split_once("://").map_or("https", |(s, _)| s);
        return Some(format!("{scheme}:{c}"));
    }
    if c.contains(':') && !c.starts_with('/') {
        return None;
    }
    let (scheme, rest) = base.split_once("://")?;
    let origin_host = rest.split('/').next()?;
    if c.starts_with('/') {
        Some(format!("{scheme}://{origin_host}{c}"))
    } else {
        let path = rest.split_once('/').map_or("", |(_, p)| p);
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        if dir.is_empty() {
            Some(format!("{scheme}://{origin_host}/{c}"))
        } else {
            Some(format!("{scheme}://{origin_host}/{dir}/{c}"))
        }
    }
}

pub fn domain(url: Option<&str>) -> &str {
    let Some(url) = url.filter(|url| !url.trim().is_empty()) else {
        return "news.ycombinator.com";
    };
    let host = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or(url);
    host.strip_prefix("www.").unwrap_or(host)
}

pub fn relative_time(unix_secs: Option<u64>, now_secs: u64) -> String {
    let Some(then) = unix_secs else {
        return String::new();
    };
    let delta = now_secs.saturating_sub(then);
    if delta < 60 {
        "just now".to_owned()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3600)
    } else if delta < 86_400 * 30 {
        format!("{}d ago", delta / 86_400)
    } else if delta < 86_400 * 365 {
        format!("{}mo ago", delta / (86_400 * 30))
    } else {
        format!("{}y ago", delta / (86_400 * 365))
    }
}

/// Convert the limited HTML subset returned by the HN API into readable plain text.
pub fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                let mut tag = String::new();
                for inner in chars.by_ref() {
                    if inner == '>' {
                        break;
                    }
                    tag.push(inner);
                }
                let name = tag
                    .trim_start()
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(name.as_str(), "p" | "br" | "pre") && !out.is_empty() {
                    if name == "p" {
                        push_newline(&mut out, 2);
                    } else {
                        push_newline(&mut out, 1);
                    }
                }
            }
            '&' => {
                let mut entity = String::new();
                let mut closed = false;
                while let Some(&next) = chars.peek() {
                    if next == ';' {
                        chars.next();
                        closed = true;
                        break;
                    }
                    if entity.len() >= 10 || next.is_whitespace() || next == '&' || next == '<' {
                        break;
                    }
                    entity.push(next);
                    chars.next();
                }
                if closed && let Some(decoded) = decode_entity(&entity) {
                    out.push(decoded);
                } else {
                    out.push('&');
                    out.push_str(&entity);
                }
            }
            _ => out.push(ch),
        }
    }
    out.trim().to_owned()
}

fn push_newline(out: &mut String, count: usize) {
    let existing = out.chars().rev().take_while(|&c| c == '\n').count();
    for _ in existing..count {
        out.push('\n');
    }
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(domain(Some("https://www.rust-lang.org/learn")), "rust-lang.org");
        assert_eq!(domain(Some("http://blog.example.com/a/b")), "blog.example.com");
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
            Some("Rust keeps GPU apps fast & lightweight with native rendering and tiny memory usage.".to_owned())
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
            cache.feed_ids.insert(Feed::Top, (Instant::now(), vec![1, 2]));
            cache.favicons.insert("example.com".to_owned(), vec![1, 2, 3]);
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
            cache.feed_ids.insert(Feed::Top, (Instant::now(), vec![7, 8]));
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

        let page = r#"<a id='up_42' href='vote?id=42&amp;how=up&amp;auth=sec&amp;goto=item%3Fid%3D42'>up</a>"#;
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
}
