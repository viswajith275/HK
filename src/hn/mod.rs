use serde::{Deserialize, Serialize};
use std::time::Duration;

mod client;
mod html;
mod summary;
#[cfg(test)]
mod tests;

pub use client::Client;
pub use html::{
    domain, extract_hidden_input, extract_image_candidates, extract_og_image, extract_vote_path,
    parse_user_cookie, plain_text, relative_time, resolve_url,
};
pub use summary::{
    clean_model_summary, extract_article_body, extract_summary, is_current_model_summary,
    is_model_summary_source, model_summary_source, parse_ollama_models, pick_ollama_model,
};

const API: &str = "https://hacker-news.firebaseio.com/v0";
const SEARCH: &str = "https://hn.algolia.com/api/v1/search";
const HN_WEB: &str = "https://news.ycombinator.com";
const OLLAMA_BASE: &str = "http://127.0.0.1:11434";
const GITHUB_REPO: &str = "https://github.com/viswajith275/HK";
const GITHUB_LATEST_RELEASE: &str = "https://api.github.com/repos/viswajith275/HK/releases/latest";
const GITHUB_TAGS: &str = "https://api.github.com/repos/viswajith275/HK/tags?per_page=1";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
}

pub fn is_newer_version(latest_tag: &str, current: &str) -> bool {
    let parse = |s: &str| -> (Vec<u64>, bool) {
        let trimmed = s.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = trimmed
            .split_once('-')
            .map_or((trimmed, false), |(c, _)| (c, true));
        let nums = core
            .split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect();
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
pub const SUMMARY_PROMPT_VERSION: &str = "v2";
const SUMMARY_SYSTEM_PROMPT: &str = "You summarize articles in two concise plain-text sentences for Hacker News readers. Start directly with the summary. Never repeat the title. No markdown, no lists, no preamble.";

const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;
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

#[derive(Clone, Debug, Deserialize, Serialize)]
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
    pub body: Option<String>,
    /// True only when the page request itself failed (network or HTTP error).
    pub fetch_failed: bool,
}
