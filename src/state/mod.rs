use crate::embed::{self, BlinkEmbedder};
use crate::hn::{self, ArticlePreview, Client, Feed, Item, ReleaseInfo, Session};
use crate::recommend::{ProfileStats, RankConfig, Signal, Store, StoryText};
use crate::theme::{Settings, sample_dominant_color};
use rune::color::Color;
use rune::prefs::Prefs;
use rune::{Image, ImageCache, Latest, Pixels, SecretInput, TextEdit, Tx, Waker};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_ID: &str = "dev.hk.desktop";
pub const GITHUB_REPO: &str = "https://github.com/viswajith275/HK";
pub const BOOKMARKS_KEY: &str = "bookmarks";
pub const READ_IDS_KEY: &str = "read_ids";
pub const SESSION_KEY: &str = "hn_session";
pub const SETTINGS_KEY: &str = "settings";
pub const STORIES_PAGE: usize = 9;
pub const COMMENTS_PAGE: usize = 8;
pub const REPLIES_LIMIT: usize = 6;
pub const MAX_REPLY_DEPTH: usize = 3;
pub const MAX_FAVICON_REQUESTS: usize = 120;
pub const MAX_STORED_READ_IDS: usize = 400;

pub fn story_visible(story: &Item, mode: &Mode, hide_jobs: bool, muted_terms: &str) -> bool {
    if hide_jobs && !matches!(mode, Mode::Feed(Feed::Jobs)) && story.is_job() {
        return false;
    }
    if muted_terms.trim().is_empty() {
        return true;
    }
    let searchable = format!(
        "{} {} {}",
        story.title,
        story.domain(),
        story.text.as_deref().unwrap_or("")
    )
    .to_ascii_lowercase();
    !muted_terms
        .split(',')
        .map(|term| term.trim().to_ascii_lowercase())
        .filter(|term| !term.is_empty())
        .any(|term| searchable.contains(&term))
}

pub fn bookmarks_export_json(ids: &[u64]) -> String {
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    Rank,
    Score,
    Comments,
}

impl SortBy {
    pub fn next(self) -> Self {
        match self {
            Self::Rank => Self::Score,
            Self::Score => Self::Comments,
            Self::Comments => Self::Rank,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rank => "Sort: Rank",
            Self::Score => "Sort: Points",
            Self::Comments => "Sort: Discussed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Feed(Feed),
    Search(String),
    Bookmarks,
    Upvoted,
    ForYou,
}

impl Mode {
    pub fn title(&self) -> String {
        match self {
            Self::Feed(feed) => feed.label().to_owned(),
            Self::Search(query) => format!("Search: {query}"),
            Self::Bookmarks => "Bookmarks".to_owned(),
            Self::Upvoted => "Upvoted".to_owned(),
            Self::ForYou => "For You".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelMode {
    None,
    Story,
    Login,
    Submit,
    Settings,
}

pub enum StreamMsg {
    FeedIdsLoaded {
        generation: u64,
        ids: Vec<u64>,
    },
    StoriesPage {
        generation: u64,
        items: Vec<Item>,
        next_offset: usize,
        replace: bool,
    },
    StoriesError {
        generation: u64,
        error: String,
    },
    CommentIdsLoaded {
        generation: u64,
        story_id: u64,
        ids: Vec<u64>,
    },
    CommentsPage {
        generation: u64,
        story_id: u64,
        items: Vec<Item>,
        next_offset: usize,
    },
    CommentsError {
        generation: u64,
        story_id: u64,
        error: String,
    },
    RepliesLoaded {
        parent_id: u64,
        items: Vec<Item>,
    },
    CardPreview {
        generation: u64,
        story_id: u64,
        preview: ArticlePreview,
    },
    Favicon {
        host: String,
        bytes: Vec<u8>,
    },
    LoginResult(Result<Session, String>),
    VoteResult {
        item_id: u64,
        unvote: bool,
        result: Result<(), String>,
    },
    CommentPosted {
        parent_id: u64,
        is_reply: bool,
        result: Result<(), String>,
    },
    PostSubmitted(Result<(), String>),
    OllamaModels(Result<Vec<String>, String>),
    UpdateCheck(Result<Option<ReleaseInfo>, String>),
}

pub struct PreviewLoaded {
    pub story_id: u64,
    pub preview: ArticlePreview,
}

pub enum MediaSlot {
    Decoded(Image),
}

impl MediaSlot {
    pub fn pixels(&self) -> Option<&Pixels> {
        let Self::Decoded(img) = self;
        img.size().is_some().then_some(img.pixels())
    }
}

pub struct CardMeta {
    pub image: Option<MediaSlot>,
    pub accent: Option<Color>,
    pub accent_sampled: bool,
    pub summary: Option<String>,
    pub summary_source: Option<String>,
    pub body: Option<String>,
    pub fetch_failed: bool,
    pub done: bool,
}

pub struct State {
    pub mode: Mode,
    pub last_feed: Feed,
    pub sort_by: SortBy,
    pub story_ids: Vec<u64>,
    pub stories_offset: usize,
    pub stories: Vec<Item>,
    pub comment_ids: Vec<u64>,
    pub comments_offset: usize,
    pub comments: Vec<Item>,
    pub discussion_tldr: Option<String>,
    pub replies: HashMap<u64, Vec<Item>>,
    pub expanded_replies: HashSet<u64>,
    pub loading_replies: HashSet<u64>,
    pub collapsed_comments: HashSet<u64>,
    pub query: TextEdit,
    pub bookmarks: Vec<u64>,
    pub read_ids: HashSet<u64>,
    pub recommendation_store: Option<Store>,
    pub recommendation_error: Option<String>,
    pub recommendation_stats: ProfileStats,
    pub recommendation_candidates: Vec<Item>,
    pub recommendation_reasons: HashMap<u64, String>,
    pub recommendation_details: HashMap<u64, String>,
    pub recommendation_topics: HashMap<u64, String>,
    pub more_like_ids: HashSet<u64>,
    pub dismissed_ids: HashSet<u64>,
    pub clear_bookmarks_confirm: bool,
    pub clear_personalized_confirm: bool,
    pub copied_story_id: Option<u64>,
    pub selected: Option<usize>,
    pub panel: PanelMode,
    pub settings: Settings,
    pub session: Option<Session>,
    pub upvoted_ids: HashSet<u64>,
    pub voting_ids: HashSet<u64>,
    pub login_user: TextEdit,
    pub login_pw: SecretInput,
    pub auth_busy: bool,
    pub auth_error: Option<String>,
    pub auth_status: Option<String>,
    pub submit_title: TextEdit,
    pub submit_url: TextEdit,
    pub submit_text: TextEdit,
    pub submit_busy: bool,
    pub submit_error: Option<String>,
    pub submit_status: Option<String>,
    pub comment_draft: TextEdit,
    pub comment_busy: bool,
    pub comment_error: Option<String>,
    pub comment_status: Option<String>,
    pub replying_to: Option<u64>,
    pub reply_draft: TextEdit,
    pub reply_busy: bool,
    pub reply_error: Option<String>,
    pub muted_terms_edit: TextEdit,
    pub loading_stories: bool,
    pub loading_comments: bool,
    pub loading_preview: bool,
    pub ollama_models: Vec<String>,
    pub ollama_busy: bool,
    pub ollama_status: Option<String>,
    pub update_busy: bool,
    pub update_info: Option<ReleaseInfo>,
    pub update_status: Option<String>,
    pub cache_status: Option<String>,
    pub save_error: Option<String>,
    pub stories_error: Option<String>,
    pub comments_error: Option<String>,
    pub scroll_reader_top: bool,
    pub scroll_settings_top: bool,
    pub scroll_list_key: Option<String>,
    pub stories_gen: Arc<AtomicU64>,
    pub comments_gen: Arc<AtomicU64>,
    pub stream_tx: mpsc::Sender<StreamMsg>,
    pub stream_rx: mpsc::Receiver<StreamMsg>,
    pub preview_req: Latest<PreviewLoaded>,
    pub writes: Latest<Result<(), String>>,
    pub image_cache: Option<ImageCache>,
    pub waker: Option<Waker>,
    pub favicons: HashMap<String, MediaSlot>,
    pub requested_favicons: HashSet<String>,
    pub cards: HashMap<u64, CardMeta>,
    pub requested_cards: HashSet<u64>,
    forced_summary_ids: HashSet<u64>,
    pub prefs: Arc<Mutex<Prefs>>,
    pub client: Result<Client, String>,
    pub now_secs: u64,
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl State {
    pub fn from_prefs(prefs: Prefs) -> Self {
        let bookmarks = prefs.get::<Vec<u64>>(BOOKMARKS_KEY).unwrap_or_default();
        let settings = prefs.get::<Settings>(SETTINGS_KEY).unwrap_or_default();
        let muted_terms_edit = TextEdit::new(&settings.muted_terms);
        let session = prefs.get::<Session>(SESSION_KEY);
        let recommendation_store = Store::open(
            prefs
                .path()
                .and_then(|path| path.parent())
                .map(|dir| dir.join("recommendations.sqlite3"))
                .as_deref(),
        )
        .ok();
        let recommendation_stats = recommendation_store
            .as_ref()
            .and_then(|s| s.stats().ok())
            .unwrap_or_default();
        let dismissed_ids = recommendation_store
            .as_ref()
            .and_then(|s| s.signal_ids(Signal::Dismiss).ok())
            .unwrap_or_default();
        let more_like_ids = recommendation_store
            .as_ref()
            .and_then(|s| s.signal_ids(Signal::MoreLikeThis).ok())
            .unwrap_or_default();
        let read_ids: HashSet<u64> = prefs
            .get::<Vec<u64>>(READ_IDS_KEY)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let (stream_tx, stream_rx) = mpsc::channel();
        Self {
            mode: Mode::Feed(Feed::Top),
            last_feed: Feed::Top,
            sort_by: SortBy::Rank,
            story_ids: Vec::new(),
            stories_offset: 0,
            stories: Vec::new(),
            comment_ids: Vec::new(),
            comments_offset: 0,
            comments: Vec::new(),
            discussion_tldr: None,
            replies: HashMap::new(),
            expanded_replies: HashSet::new(),
            loading_replies: HashSet::new(),
            collapsed_comments: HashSet::new(),
            query: TextEdit::new(""),
            bookmarks,
            read_ids,
            recommendation_store,
            recommendation_error: None,
            recommendation_stats,
            recommendation_candidates: Vec::new(),
            recommendation_reasons: HashMap::new(),
            recommendation_details: HashMap::new(),
            recommendation_topics: HashMap::new(),
            more_like_ids,
            dismissed_ids,
            clear_bookmarks_confirm: false,
            clear_personalized_confirm: false,
            copied_story_id: None,
            selected: None,
            panel: PanelMode::None,
            settings,
            session,
            upvoted_ids: HashSet::new(),
            voting_ids: HashSet::new(),
            login_user: TextEdit::new(""),
            login_pw: SecretInput::empty(),
            auth_busy: false,
            auth_error: None,
            auth_status: None,
            submit_title: TextEdit::new(""),
            submit_url: TextEdit::new(""),
            submit_text: TextEdit::new(""),
            submit_busy: false,
            submit_error: None,
            submit_status: None,
            comment_draft: TextEdit::new(""),
            comment_busy: false,
            comment_error: None,
            comment_status: None,
            replying_to: None,
            reply_draft: TextEdit::new(""),
            reply_busy: false,
            reply_error: None,
            muted_terms_edit,
            loading_stories: false,
            loading_comments: false,
            loading_preview: false,
            ollama_models: Vec::new(),
            ollama_busy: false,
            ollama_status: None,
            update_busy: false,
            update_info: None,
            update_status: None,
            cache_status: None,
            save_error: None,
            stories_error: None,
            comments_error: None,
            scroll_reader_top: false,
            scroll_settings_top: false,
            scroll_list_key: None,
            stories_gen: Arc::new(AtomicU64::new(0)),
            comments_gen: Arc::new(AtomicU64::new(0)),
            stream_tx,
            stream_rx,
            preview_req: Latest::default(),
            writes: Latest::default(),
            image_cache: None,
            waker: None,
            favicons: HashMap::new(),
            requested_favicons: HashSet::new(),
            cards: HashMap::new(),
            requested_cards: HashSet::new(),
            forced_summary_ids: HashSet::new(),
            prefs: Arc::new(Mutex::new(prefs)),
            client: Client::new().map_err(|error| error.to_string()),
            now_secs: now_secs(),
        }
    }

    pub fn next_stories_gen(&self) -> u64 {
        self.stories_gen.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn next_comments_gen(&self) -> u64 {
        self.comments_gen.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn selected_story(&self) -> Option<&Item> {
        self.selected.and_then(|i| self.stories.get(i))
    }

    pub fn has_more_stories(&self) -> bool {
        !matches!(self.mode, Mode::Search(_) | Mode::ForYou)
            && self.stories_offset < self.story_ids.len()
    }

    pub fn has_more_comments(&self) -> bool {
        self.comments_offset < self.comment_ids.len()
    }
}

mod account;
mod actions;
mod feed;
mod previews;
mod recommend;
