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

    pub fn sort_stories(&mut self) {
        let selected_id = self.selected_story().map(|s| s.id);
        match self.sort_by {
            SortBy::Rank => {
                let order: HashMap<u64, usize> = self
                    .story_ids
                    .iter()
                    .enumerate()
                    .map(|(i, &id)| (id, i))
                    .collect();
                self.stories
                    .sort_by_key(|s| order.get(&s.id).copied().unwrap_or(usize::MAX));
            }
            SortBy::Score => self.stories.sort_by(|a, b| b.score.cmp(&a.score)),
            SortBy::Comments => self
                .stories
                .sort_by(|a, b| b.descendants.cmp(&a.descendants)),
        }
        if let Some(id) = selected_id {
            self.selected = self.stories.iter().position(|s| s.id == id);
        }
    }

    pub fn cycle_sort(&mut self) {
        self.sort_by = self.sort_by.next();
        self.sort_stories();
    }

    pub fn mark_read(&mut self, id: u64) {
        if !self.read_ids.insert(id) {
            return;
        }
        if self.read_ids.len() > MAX_STORED_READ_IDS
            && let Some(&oldest) = self.read_ids.iter().next()
        {
            self.read_ids.remove(&oldest);
        }
        let ids: Vec<u64> = self.read_ids.iter().copied().collect();
        if let Some(story) = self.stories.iter().find(|story| story.id == id).cloned() {
            self.save_recommendation_story(&story);
            if let Some(store) = self.recommendation_store.as_mut() {
                let _ = store.record(id, Signal::Read, self.now_secs as i64);
            }
        }
        let prefs = Arc::clone(&self.prefs);
        self.writes.request(ids, move |ids| {
            prefs
                .lock()
                .map_err(|error| error.to_string())?
                .set(READ_IDS_KEY, &ids)
                .map_err(|error| error.to_string())
        });
    }

    pub fn refresh_recommendation_stats(&mut self) {
        if let Some(store) = self.recommendation_store.as_ref()
            && let Ok(stats) = store.stats()
        {
            self.recommendation_stats = stats;
        }
    }

    pub fn save_recommendation_story(&mut self, story: &Item) {
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.save_item(story, self.now_secs as i64) {
                self.recommendation_error = Some(error.to_string());
            }
            if self.bookmarks.contains(&story.id) {
                let _ = store.record(story.id, Signal::Bookmark, self.now_secs as i64);
            }
            if self.read_ids.contains(&story.id) {
                let _ = store.record(story.id, Signal::Read, self.now_secs as i64);
            }
            self.refresh_recommendation_stats();
            return;
        }
        if !self
            .recommendation_candidates
            .iter()
            .any(|item| item.id == story.id)
        {
            self.recommendation_candidates.push(story.clone());
            if self.recommendation_candidates.len() > 2000 {
                self.recommendation_candidates.remove(0);
            }
        }
    }

    pub fn save_recommendation_stories(&mut self, items: &[Item]) {
        if items.is_empty() {
            return;
        }
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.save_items(items, self.now_secs as i64) {
                self.recommendation_error = Some(error.to_string());
            }
            self.refresh_recommendation_stats();
            return;
        }
        for story in items {
            if !self
                .recommendation_candidates
                .iter()
                .any(|item| item.id == story.id)
            {
                self.recommendation_candidates.push(story.clone());
            }
        }
        if self.recommendation_candidates.len() > 2000 {
            let extra = self.recommendation_candidates.len() - 2000;
            self.recommendation_candidates.drain(0..extra);
        }
    }

    pub fn update_recommendation_summary(&mut self, id: u64, summary: &str) {
        if let Some(store) = self.recommendation_store.as_mut() {
            let _ = store.update_summary(id, summary, self.now_secs as i64);
        }
    }

    pub fn show_for_you(&mut self) {
        self.mode = Mode::ForYou;
        self.stories_error = None;
        self.stories.clear();
        self.story_ids.clear();
        self.selected = None;
        if !self.settings.recommendations_enabled {
            self.loading_stories = false;
            return;
        }
        let Some(store) = self.recommendation_store.as_ref() else {
            self.recommendation_error =
                Some("Local recommendation storage is unavailable.".to_owned());
            self.loading_stories = false;
            return;
        };
        if let Ok(stats) = store.stats() {
            self.recommendation_stats = stats;
        }
        let mut candidates = store.cached_items(2000).unwrap_or_default();
        for story in &self.recommendation_candidates {
            if !candidates.iter().any(|cached| cached.id == story.id) {
                candidates.push(story.clone());
            }
        }
        let excluded: HashSet<u64> = self
            .read_ids
            .iter()
            .copied()
            .chain(self.bookmarks.iter().copied())
            .chain(self.upvoted_ids.iter().copied())
            .chain(self.dismissed_ids.iter().copied())
            .collect();
        let story_texts: Vec<StoryText> = candidates
            .iter()
            .map(|s| {
                let mut st = StoryText::from_item(s);
                if let Some(meta) = self.cards.get(&s.id)
                    && let Some(sum) = meta.summary.as_deref()
                {
                    st.summary = sum.to_owned();
                }
                st
            })
            .collect();
        let cfg = RankConfig::from_settings(&self.settings, self.now_secs as i64);
        match store.recommend_with(&story_texts, &excluded, 60, cfg) {
            Ok(suggestions) => {
                self.recommendation_reasons = suggestions
                    .iter()
                    .map(|s| (s.id, s.reason.clone()))
                    .collect();
                self.recommendation_details = suggestions
                    .iter()
                    .map(|s| (s.id, s.detail.clone()))
                    .collect();
                self.recommendation_topics = suggestions
                    .iter()
                    .filter_map(|s| s.recurring_topic.clone().map(|t| (s.id, t)))
                    .collect();
                let mut ordered = suggestions;
                if let Some(pos) = ordered.iter().position(|s| s.recurring_topic.is_some())
                    && pos > 0
                {
                    let pick = ordered.remove(pos);
                    ordered.insert(0, pick);
                }
                self.story_ids = ordered.iter().map(|s| s.id).collect();
                self.stories = ordered
                    .iter()
                    .filter_map(|s| candidates.iter().find(|i| i.id == s.id).cloned())
                    .collect();
                let items = self.stories.clone();
                self.request_favicons_for(&items);
                self.request_card_previews(&items, self.next_stories_gen());
                self.loading_stories = false;
            }
            Err(error) => {
                self.recommendation_error = Some(error.to_string());
                self.stories_error = Some(error.to_string());
                self.loading_stories = false;
            }
        }
    }

    pub fn reset_recommendation_profile(&mut self) {
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.clear_signals() {
                self.recommendation_error = Some(error.to_string());
                return;
            }
        }
        self.dismissed_ids.clear();
        self.more_like_ids.clear();
        self.recommendation_reasons.clear();
        self.recommendation_details.clear();
        self.recommendation_topics.clear();
        self.refresh_recommendation_stats();
        self.cache_status =
            Some("Reset recommendation profile (cached stories and bookmarks kept).".to_owned());
        if self.mode == Mode::ForYou {
            self.show_for_you();
        }
    }

    pub fn clear_personalized_data(&mut self) {
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.clear() {
                self.recommendation_error = Some(error.to_string());
                return;
            }
        }
        self.bookmarks.clear();
        self.read_ids.clear();
        self.upvoted_ids.clear();
        self.dismissed_ids.clear();
        self.more_like_ids.clear();
        self.recommendation_reasons.clear();
        self.recommendation_details.clear();
        self.recommendation_topics.clear();
        self.recommendation_candidates.clear();
        self.recommendation_stats = ProfileStats::default();
        self.clear_bookmarks_confirm = false;
        self.spawn_prefs(|prefs| {
            let _ = prefs.remove(BOOKMARKS_KEY);
            let _ = prefs.remove(READ_IDS_KEY);
        });
        self.cache_status = Some(
            "Cleared bookmarks, reading history, cached stories, and recommendation signals."
                .to_owned(),
        );
        if self.mode == Mode::ForYou {
            self.show_for_you();
        }
    }

    pub fn recommendation_feedback(&mut self, id: u64, signal: Signal) {
        if signal == Signal::Dismiss {
            self.dismissed_ids.insert(id);
        } else if signal == Signal::MoreLikeThis {
            self.more_like_ids.insert(id);
        }
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.record(id, signal, self.now_secs as i64) {
                self.recommendation_error = Some(error.to_string());
            }
        }
        self.refresh_recommendation_stats();
    }

    pub fn forget_recommendation_signal(&mut self, id: u64, signal: Signal) {
        if signal == Signal::Dismiss {
            self.dismissed_ids.remove(&id);
        } else if signal == Signal::MoreLikeThis {
            self.more_like_ids.remove(&id);
        }
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.forget(id, signal) {
                self.recommendation_error = Some(error.to_string());
            }
        }
        self.refresh_recommendation_stats();
    }

    pub fn toggle_more_like_this(&mut self, id: u64) {
        if self.more_like_ids.contains(&id) {
            self.forget_recommendation_signal(id, Signal::MoreLikeThis);
        } else {
            if let Some(story) = self.stories.iter().find(|s| s.id == id).cloned() {
                self.save_recommendation_story(&story);
            }
            self.forget_recommendation_signal(id, Signal::LessLikeThis);
            self.recommendation_feedback(id, Signal::MoreLikeThis);
        }
    }

    pub fn hide_recommendation_item(&mut self, id: u64, signal: Signal) {
        self.recommendation_feedback(id, signal);
        if self.mode == Mode::ForYou {
            if let Some(pos) = self.stories.iter().position(|s| s.id == id) {
                self.stories.remove(pos);
                self.story_ids.retain(|&sid| sid != id);
                self.recommendation_reasons.remove(&id);
                self.recommendation_details.remove(&id);
                self.recommendation_topics.remove(&id);
                if let Some(sel) = self.selected {
                    if sel == pos {
                        self.selected = None;
                        if self.panel == PanelMode::Story {
                            self.panel = PanelMode::None;
                        }
                    } else if sel > pos {
                        self.selected = Some(sel - 1);
                    }
                }
            }
        }
    }

    pub fn save_recommendation_discussion(&mut self, id: u64, comments: &[Item]) {
        let text = comments
            .iter()
            .filter_map(|comment| comment.text.as_deref())
            .map(hn::plain_text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        if text.is_empty() {
            return;
        }
        if let Some(store) = self.recommendation_store.as_mut() {
            if let Err(error) = store.set_discussion(id, &text, self.now_secs as i64) {
                self.recommendation_error = Some(error.to_string());
            }
        }
    }

    pub fn load_feed(&mut self, feed: Feed, force: bool) {
        let same_feed = self.mode == Mode::Feed(feed) && !self.stories.is_empty();
        self.last_feed = feed;
        self.mode = Mode::Feed(feed);
        self.stories_error = None;
        if !same_feed || !force {
            self.story_ids.clear();
            self.stories_offset = 0;
            self.stories.clear();
            self.comment_ids.clear();
            self.comments_offset = 0;
            self.comments.clear();
            self.selected = None;
            self.loading_preview = false;
        }
        let generation = self.next_stories_gen();
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.stories_error = Some(error.clone());
                self.loading_stories = false;
                return;
            }
        };
        if !force && let Some(ids) = client.cached_feed_ids(feed) {
            self.story_ids = ids;
            self.loading_stories = false;
            let first_end = STORIES_PAGE.min(self.story_ids.len());
            let cached_page: Vec<Item> = self.story_ids[..first_end]
                .iter()
                .filter_map(|&id| client.cached_item(id))
                .collect();
            if cached_page.len() == first_end && !cached_page.is_empty() {
                self.stories_offset = first_end;
                self.request_favicons_for(&cached_page);
                self.request_card_previews(&cached_page, generation);
                self.stories = cached_page;
                if self.sort_by != SortBy::Rank {
                    self.sort_stories();
                }
                return;
            }
            self.load_stories_page(generation, force);
            return;
        }
        self.loading_stories = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        let replace = same_feed && force;
        std::thread::spawn(move || {
            match client.feed_ids(feed, force) {
                Ok(ids) => {
                    let end = STORIES_PAGE.min(ids.len());
                    let first_slice = ids[..end].to_vec();
                    let _ = tx.send(StreamMsg::FeedIdsLoaded { generation, ids });
                    match client.items_cached(&first_slice, !force) {
                        Ok(items) => {
                            let _ = tx.send(StreamMsg::StoriesPage {
                                generation,
                                items,
                                next_offset: end,
                                replace,
                            });
                        }
                        Err(error) => {
                            let _ = tx.send(StreamMsg::StoriesError { generation, error });
                        }
                    }
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::StoriesError { generation, error });
                }
            }
            waker();
        });
    }

    pub fn load_stories_page(&mut self, generation: u64, force: bool) {
        let start = self.stories_offset;
        let end = (start + STORIES_PAGE).min(self.story_ids.len());
        if start >= end {
            self.loading_stories = false;
            return;
        }
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.stories_error = Some(error.clone());
                self.loading_stories = false;
                return;
            }
        };
        let slice = self.story_ids[start..end].to_vec();
        self.loading_stories = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.items_cached(&slice, !force) {
                Ok(items) => {
                    let _ = tx.send(StreamMsg::StoriesPage {
                        generation,
                        items,
                        next_offset: end,
                        replace: false,
                    });
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::StoriesError { generation, error });
                }
            }
            waker();
        });
    }

    pub fn load_more_stories(&mut self) -> bool {
        if self.loading_stories || !self.has_more_stories() || self.stories_error.is_some() {
            return false;
        }
        let generation = self.stories_gen.load(Ordering::Relaxed);
        self.load_stories_page(generation, false);
        true
    }

    pub fn load_comments(&mut self, story_id: u64, force: bool) {
        self.comments_error = None;
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.expanded_replies.clear();
        self.collapsed_comments.clear();
        let generation = self.next_comments_gen();
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.comments_error = Some(error.clone());
                self.loading_comments = false;
                return;
            }
        };
        if !force && let Some(story) = client.cached_item(story_id) {
            let ids = story.kids;
            let end = COMMENTS_PAGE.min(ids.len());
            if end == 0 {
                self.comment_ids = ids;
                self.loading_comments = false;
                return;
            }
            let cached_page: Vec<Item> = ids[..end]
                .iter()
                .filter_map(|&id| client.cached_item(id))
                .collect();
            self.comment_ids = ids;
            if cached_page.len() == end {
                self.comments = cached_page;
                self.comments_offset = end;
                self.loading_comments = false;
                return;
            }
            self.load_comments_page(story_id, generation, force);
            return;
        }
        self.loading_comments = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.story_kids(story_id, force) {
                Ok(ids) => {
                    let end = COMMENTS_PAGE.min(ids.len());
                    let first_slice = ids[..end].to_vec();
                    let _ = tx.send(StreamMsg::CommentIdsLoaded {
                        generation,
                        story_id,
                        ids,
                    });
                    if first_slice.is_empty() {
                        let _ = tx.send(StreamMsg::CommentsPage {
                            generation,
                            story_id,
                            items: Vec::new(),
                            next_offset: 0,
                        });
                    } else {
                        match client.items_cached(&first_slice, !force) {
                            Ok(items) => {
                                let _ = tx.send(StreamMsg::CommentsPage {
                                    generation,
                                    story_id,
                                    items,
                                    next_offset: end,
                                });
                            }
                            Err(error) => {
                                let _ = tx.send(StreamMsg::CommentsError {
                                    generation,
                                    story_id,
                                    error,
                                });
                            }
                        }
                    }
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::CommentsError {
                        generation,
                        story_id,
                        error,
                    });
                }
            }
            waker();
        });
    }

    pub fn load_comments_page(&mut self, story_id: u64, generation: u64, force: bool) {
        let start = self.comments_offset;
        let end = (start + COMMENTS_PAGE).min(self.comment_ids.len());
        if start >= end {
            self.loading_comments = false;
            return;
        }
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.comments_error = Some(error.clone());
                self.loading_comments = false;
                return;
            }
        };
        let slice = self.comment_ids[start..end].to_vec();
        self.loading_comments = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.items_cached(&slice, !force) {
                Ok(items) => {
                    let _ = tx.send(StreamMsg::CommentsPage {
                        generation,
                        story_id,
                        items,
                        next_offset: end,
                    });
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::CommentsError {
                        generation,
                        story_id,
                        error,
                    });
                }
            }
            waker();
        });
    }

    pub fn load_more_comments(&mut self) -> bool {
        if self.loading_comments || !self.has_more_comments() || self.comments_error.is_some() {
            return false;
        }
        let Some(story_id) = self.selected_story().map(|s| s.id) else {
            return false;
        };
        let generation = self.comments_gen.load(Ordering::Relaxed);
        self.load_comments_page(story_id, generation, false);
        true
    }

    pub fn toggle_replies(&mut self, parent_id: u64, kids: Vec<u64>) {
        if self.expanded_replies.remove(&parent_id) {
            return;
        }
        self.expanded_replies.insert(parent_id);
        if self.replies.contains_key(&parent_id) || self.loading_replies.contains(&parent_id) {
            return;
        }
        let slice: Vec<u64> = kids.into_iter().take(REPLIES_LIMIT).collect();
        if slice.is_empty() {
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.loading_replies.insert(parent_id);
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let items = client.items_cached(&slice, true).unwrap_or_default();
            let _ = tx.send(StreamMsg::RepliesLoaded { parent_id, items });
            waker();
        });
    }

    pub fn toggle_collapse_comment(&mut self, comment_id: u64) {
        if !self.collapsed_comments.remove(&comment_id) {
            self.collapsed_comments.insert(comment_id);
        }
    }

    pub fn request_card_previews(&mut self, items: &[Item], generation: u64) {
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let mut jobs = Vec::new();
        for story in items {
            if self.requested_cards.contains(&story.id) {
                continue;
            }
            let Some(url) = story.external_url().map(str::to_owned) else {
                self.requested_cards.insert(story.id);
                let summary = story.text.as_deref().and_then(|raw| {
                    let cleaned = hn::plain_text(raw);
                    (cleaned.len() >= 80).then(|| {
                        let snippet: String = cleaned.chars().take(260).collect();
                        format!("{snippet}…")
                    })
                });
                self.cards.insert(
                    story.id,
                    CardMeta {
                        image: None,
                        accent: None,
                        accent_sampled: true,
                        summary,
                        summary_source: Some("post".to_owned()),
                        done: true,
                    },
                );
                continue;
            };
            self.requested_cards.insert(story.id);
            if let Some(cached) = client.cached_preview(&url) {
                self.store_card_meta(story.id, cached);
            } else {
                jobs.push((story.id, url, story.title.clone()));
            }
        }
        if jobs.is_empty() {
            return;
        }
        let tx = self.stream_tx.clone();
        let active_gen = Arc::clone(&self.stories_gen);
        std::thread::spawn(move || {
            let workers = jobs.len().min(2);
            std::thread::scope(|scope| {
                for worker in 0..workers {
                    let client = client.clone();
                    let tx = tx.clone();
                    let waker = waker.clone();
                    let active_gen = Arc::clone(&active_gen);
                    let jobs = &jobs;
                    scope.spawn(move || {
                        for idx in (worker..jobs.len()).step_by(workers) {
                            if active_gen.load(Ordering::Relaxed) != generation {
                                return;
                            }
                            let (story_id, ref url, ref title) = jobs[idx];
                            let preview = client.fetch_card_preview(url, title);
                            if active_gen.load(Ordering::Relaxed) != generation {
                                return;
                            }
                            let _ = tx.send(StreamMsg::CardPreview {
                                generation,
                                story_id,
                                preview,
                            });
                            if idx % 2 == 1 || idx + workers >= jobs.len() {
                                waker();
                            }
                        }
                    });
                }
            });
            waker();
        });
    }

    pub fn store_card_meta(&mut self, story_id: u64, preview: ArticlePreview) {
        let image = preview.image.and_then(|bytes| {
            self.image_cache
                .as_ref()
                .map(|c| MediaSlot::Decoded(c.load(bytes)))
        });
        let sampled_px = image.as_ref().and_then(MediaSlot::pixels);
        let accent_sampled = sampled_px.is_some();
        let sampled_accent = sampled_px.and_then(sample_dominant_color);
        let prev = self.cards.remove(&story_id);
        if preview.summary.is_some()
            && prev.as_ref().and_then(|m| m.summary.as_deref()) != preview.summary.as_deref()
            && let Some(summary) = preview.summary.as_deref()
        {
            self.update_recommendation_summary(story_id, summary);
        }
        let existing_img = prev.as_ref().and_then(|m| m.image.as_ref()).map(|m| {
            let MediaSlot::Decoded(i) = m;
            MediaSlot::Decoded(i.clone())
        });
        let existing_sampled = prev.as_ref().is_some_and(|m| m.accent_sampled);
        let existing_accent = prev.and_then(|m| m.accent);
        self.cards.insert(
            story_id,
            CardMeta {
                image: image.or(existing_img),
                accent: sampled_accent.or(existing_accent),
                accent_sampled: accent_sampled || existing_sampled,
                summary: preview.summary,
                summary_source: preview.summary_source,
                done: true,
            },
        );
    }

    pub fn upgrade_summary_for_story(&mut self, story: &Item) {
        let Some(url) = story.external_url().map(str::to_owned) else {
            self.loading_preview = false;
            return;
        };
        let already_model = self
            .cards
            .get(&story.id)
            .and_then(|m| m.summary_source.as_deref())
            .is_some_and(|s| s != "excerpt" && s != "post");
        if already_model {
            self.loading_preview = false;
            return;
        }
        let Ok(client) = &self.client else {
            self.loading_preview = false;
            return;
        };
        let client = client.clone();
        let title = story.title.clone();
        let use_local = self.settings.use_local_model;
        let preferred = self.settings.local_model.clone();
        self.loading_preview = !self.cards.get(&story.id).is_some_and(|m| m.done);
        self.preview_req.request(story.id, move |id| PreviewLoaded {
            story_id: id,
            preview: client.fetch_article_preview_with(
                &url,
                &title,
                use_local,
                preferred.as_deref(),
            ),
        });
    }

    pub fn request_favicons_for(&mut self, items: &[Item]) {
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let mut to_fetch = Vec::new();
        for story in items {
            if self.requested_favicons.len() >= MAX_FAVICON_REQUESTS {
                break;
            }
            let host = story.domain().to_owned();
            if self.requested_favicons.insert(host.clone()) {
                to_fetch.push(host);
            }
        }
        if to_fetch.is_empty() {
            return;
        }
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let mut sent = false;
            for host in to_fetch {
                if let Some(bytes) = client.fetch_favicon(&host) {
                    let _ = tx.send(StreamMsg::Favicon { host, bytes });
                    sent = true;
                }
            }
            if sent {
                waker();
            }
        });
    }

    pub fn search(&mut self) {
        let query = self.query.text.trim().to_owned();
        if query.is_empty() {
            self.load_feed(self.last_feed, false);
            return;
        }
        self.mode = Mode::Search(query.clone());
        self.story_ids.clear();
        self.stories_offset = 0;
        self.stories.clear();
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.selected = None;
        self.stories_error = None;
        self.loading_stories = true;
        let generation = self.next_stories_gen();
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.stories_error = Some(error.clone());
                self.loading_stories = false;
                return;
            }
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.search(&query, 18) {
                Ok(items) => {
                    let count = items.len();
                    let _ = tx.send(StreamMsg::StoriesPage {
                        generation,
                        items,
                        next_offset: count,
                        replace: true,
                    });
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::StoriesError { generation, error });
                }
            }
            waker();
        });
    }

    pub fn show_bookmarks(&mut self) {
        self.mode = Mode::Bookmarks;
        self.stories_error = None;
        let generation = self.next_stories_gen();
        self.story_ids = self.bookmarks.clone();
        self.stories_offset = 0;
        self.stories.clear();
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.selected = None;
        if self.story_ids.is_empty() {
            self.loading_stories = false;
            self.loading_comments = false;
            self.loading_preview = false;
            self.comments_error = None;
            return;
        }
        self.load_stories_page(generation, false);
    }

    pub fn show_upvoted(&mut self) {
        self.mode = Mode::Upvoted;
        self.stories_error = None;
        let generation = self.next_stories_gen();
        let mut ids: Vec<u64> = self.upvoted_ids.iter().copied().collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        self.story_ids = ids;
        self.stories_offset = 0;
        self.stories.clear();
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.selected = None;
        if self.story_ids.is_empty() {
            self.loading_stories = false;
            self.loading_comments = false;
            self.loading_preview = false;
            self.comments_error = None;
            return;
        }
        self.load_stories_page(generation, false);
    }

    pub fn apply_muted_terms(&mut self) {
        let terms = self.muted_terms_edit.text.trim().to_owned();
        self.update_settings(|st| st.muted_terms = terms);
    }

    pub fn refresh(&mut self) {
        match self.mode.clone() {
            Mode::Feed(feed) => self.load_feed(feed, true),
            Mode::Search(query) => {
                self.query.text = query;
                self.search();
            }
            Mode::Bookmarks => self.show_bookmarks(),
            Mode::Upvoted => self.show_upvoted(),
            Mode::ForYou => self.show_for_you(),
        }
    }

    pub fn select_story(&mut self, index: usize) {
        let Some(story) = self.stories.get(index).cloned() else {
            return;
        };
        self.selected = Some(index);
        self.panel = PanelMode::Story;
        self.copied_story_id = None;
        self.comment_error = None;
        self.comment_status = None;
        self.replying_to = None;
        self.reply_error = None;
        self.scroll_reader_top = true;
        self.scroll_list_key = Some(format!("story-{}", story.id));
        self.mark_read(story.id);
        self.load_comments(story.id, false);
        self.upgrade_summary_for_story(&story);
    }

    pub fn close_panel(&mut self) {
        self.panel = PanelMode::None;
        self.selected = None;
        self.loading_preview = false;
        self.replying_to = None;
    }

    pub fn open_login(&mut self, reason: Option<&str>) {
        self.panel = PanelMode::Login;
        self.auth_error = None;
        self.auth_status = reason.map(str::to_owned);
    }

    pub fn open_submit(&mut self) {
        if self.session.is_none() {
            self.open_login(Some("Sign in to create a new post."));
            return;
        }
        self.panel = PanelMode::Submit;
        self.submit_error = None;
        self.submit_status = None;
    }

    pub fn open_settings(&mut self) {
        self.panel = PanelMode::Settings;
        self.scroll_settings_top = true;
        if self.ollama_models.is_empty() && !self.ollama_busy {
            self.refresh_ollama_models();
        }
    }

    pub fn spawn_client(
        &self,
        work: impl FnOnce(Client) -> StreamMsg + Send + 'static,
    ) -> Result<(), &'static str> {
        let client = self
            .client
            .clone()
            .map_err(|_| "HTTP client unavailable.")?;
        let Some(waker) = self.waker.clone() else {
            return Err("");
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work(client));
            waker();
        });
        Ok(())
    }

    pub fn spawn_prefs(&self, work: impl FnOnce(&mut Prefs) + Send + 'static) {
        let prefs = Arc::clone(&self.prefs);
        std::thread::spawn(move || {
            if let Ok(mut guard) = prefs.lock() {
                work(&mut guard);
            }
        });
    }

    pub fn refresh_ollama_models(&mut self) {
        match self.spawn_client(|c| StreamMsg::OllamaModels(c.list_ollama_models())) {
            Ok(()) => {
                self.ollama_busy = true;
                self.ollama_status = Some("Checking local Ollama…".to_owned());
            }
            Err(msg) if !msg.is_empty() => self.ollama_status = Some(msg.to_owned()),
            Err(_) => {}
        }
    }

    pub fn check_for_updates(&mut self) {
        if self.update_busy {
            return;
        }
        match self.spawn_client(|c| StreamMsg::UpdateCheck(c.latest_release())) {
            Ok(()) => {
                self.update_busy = true;
                self.update_status = Some("Checking GitHub releases…".to_owned());
            }
            Err(msg) if !msg.is_empty() => self.update_status = Some(msg.to_owned()),
            Err(_) => {}
        }
    }

    pub fn clear_app_cache(&mut self) {
        let mut count = self.cards.len() + self.favicons.len();
        if let Ok(client) = &self.client {
            count += client.cache_count();
            client.clear_cache();
        }
        self.cards.clear();
        self.favicons.clear();
        self.requested_cards.clear();
        self.requested_favicons.clear();
        self.cache_status = Some(format!("Cleared {count} cached entries."));
    }

    pub fn update_settings(&mut self, mutate: impl FnOnce(&mut Settings)) {
        mutate(&mut self.settings);
        let snapshot = self.settings.clone();
        self.spawn_prefs(move |prefs| {
            let _ = prefs.set(SETTINGS_KEY, &snapshot);
        });
    }

    pub fn clear_bookmarks(&mut self) {
        self.bookmarks.clear();
        self.clear_bookmarks_confirm = false;
        if let Some(store) = self.recommendation_store.as_mut() {
            let _ = store.db_clear_bookmarks();
        }
        self.refresh_recommendation_stats();
        self.spawn_prefs(|prefs| {
            let _ = prefs.remove(BOOKMARKS_KEY);
        });
        self.cache_status = Some("Cleared all bookmarks.".to_owned());
        if self.mode == Mode::Bookmarks {
            self.story_ids.clear();
            self.stories.clear();
            self.stories_offset = 0;
            self.selected = None;
            if self.panel == PanelMode::Story {
                self.panel = PanelMode::None;
            }
            self.comment_ids.clear();
            self.comments_offset = 0;
            self.comments.clear();
            self.comments_error = None;
            self.loading_comments = false;
            self.loading_preview = false;
        } else if self.mode == Mode::ForYou {
            self.show_for_you();
        }
    }

    pub fn clear_read_history(&mut self) {
        self.read_ids.clear();
        if let Some(store) = self.recommendation_store.as_mut() {
            let _ = store.db_clear_reads();
        }
        self.refresh_recommendation_stats();
        self.spawn_prefs(|prefs| {
            let _ = prefs.remove(READ_IDS_KEY);
        });
    }

    pub fn persist_session(&self, session: Option<Session>) {
        self.spawn_prefs(move |prefs| match &session {
            Some(s) => {
                let _ = prefs.set(SESSION_KEY, s);
            }
            None => {
                let _ = prefs.remove(SESSION_KEY);
            }
        });
    }

    pub fn sign_out(&mut self) {
        self.session = None;
        self.upvoted_ids.clear();
        self.auth_status = Some("Signed out.".to_owned());
        self.auth_error = None;
        if self.panel == PanelMode::Submit {
            self.panel = PanelMode::Login;
        }
        self.persist_session(None);
    }

    pub fn submit_login(&mut self) {
        if self.auth_busy {
            return;
        }
        let user = self.login_user.text.trim().to_owned();
        let pw = self.login_pw.expose_secret(str::to_owned);
        if user.is_empty() || pw.is_empty() {
            self.auth_error = Some("Enter both username and password.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            self.auth_error = Some("HTTP client unavailable.".to_owned());
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.auth_busy = true;
        self.auth_error = None;
        self.auth_status = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let res = client.login(&user, &pw);
            let _ = tx.send(StreamMsg::LoginResult(res));
            waker();
        });
    }

    pub fn toggle_upvote(&mut self, item_id: u64) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to upvote stories and comments."));
            return;
        };
        if self.voting_ids.contains(&item_id) {
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let currently_upvoted = self.upvoted_ids.contains(&item_id);
        let unvote = currently_upvoted;
        if unvote {
            self.upvoted_ids.remove(&item_id);
        } else {
            self.upvoted_ids.insert(item_id);
        }
        self.voting_ids.insert(item_id);
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.vote(&session, item_id, unvote);
            let _ = tx.send(StreamMsg::VoteResult {
                item_id,
                unvote,
                result,
            });
            waker();
        });
    }

    pub fn post_top_comment(&mut self) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to post a comment."));
            return;
        };
        let Some(story_id) = self.selected_story().map(|s| s.id) else {
            return;
        };
        if self.comment_busy {
            return;
        }
        let body = self.comment_draft.text.trim().to_owned();
        if body.is_empty() {
            self.comment_error = Some("Write something before posting.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.comment_busy = true;
        self.comment_error = None;
        self.comment_status = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.post_comment(&session, story_id, &body);
            let _ = tx.send(StreamMsg::CommentPosted {
                parent_id: story_id,
                is_reply: false,
                result,
            });
            waker();
        });
    }

    pub fn open_reply_box(&mut self, comment_id: u64) {
        if self.session.is_none() {
            self.open_login(Some("Sign in to reply to comments."));
            return;
        }
        if self.replying_to == Some(comment_id) {
            self.replying_to = None;
            self.reply_error = None;
        } else {
            self.replying_to = Some(comment_id);
            self.reply_draft.text.clear();
            self.reply_error = None;
        }
    }

    pub fn post_reply(&mut self, parent_id: u64) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to reply to comments."));
            return;
        };
        if self.reply_busy {
            return;
        }
        let body = self.reply_draft.text.trim().to_owned();
        if body.is_empty() {
            self.reply_error = Some("Write a reply before sending.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.reply_busy = true;
        self.reply_error = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.post_comment(&session, parent_id, &body);
            let _ = tx.send(StreamMsg::CommentPosted {
                parent_id,
                is_reply: true,
                result,
            });
            waker();
        });
    }

    pub fn submit_new_post(&mut self) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to create a new post."));
            return;
        };
        if self.submit_busy {
            return;
        }
        let title = self.submit_title.text.trim().to_owned();
        let url = self.submit_url.text.trim().to_owned();
        let text = self.submit_text.text.trim().to_owned();
        if title.is_empty() {
            self.submit_error = Some("Title is required.".to_owned());
            return;
        }
        if url.is_empty() && text.is_empty() {
            self.submit_error = Some("Enter a URL or post text.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.submit_busy = true;
        self.submit_error = None;
        self.submit_status = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.submit_post(&session, &title, &url, &text);
            let _ = tx.send(StreamMsg::PostSubmitted(result));
            waker();
        });
    }

    pub fn any_input_focused(&self) -> bool {
        self.query.focused
            || self.login_user.focused
            || self.login_pw.is_focused()
            || self.submit_title.focused
            || self.submit_url.focused
            || self.submit_text.focused
            || self.comment_draft.focused
            || self.reply_draft.focused
            || self.muted_terms_edit.focused
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.stories.is_empty() {
            return;
        }
        let current = self.selected.unwrap_or(0) as isize;
        let next = if self.selected.is_none() {
            0
        } else {
            (current + delta).clamp(0, self.stories.len() as isize - 1)
        } as usize;
        self.select_story(next);
        if next + 2 >= self.stories.len() {
            self.load_more_stories();
        }
    }

    pub fn toggle_bookmark(&mut self) {
        let Some(sel) = self.selected else {
            return;
        };
        let Some(id) = self.stories.get(sel).map(|story| story.id) else {
            return;
        };
        if let Some(index) = self.bookmarks.iter().position(|saved| *saved == id) {
            self.bookmarks.remove(index);
            self.forget_recommendation_signal(id, Signal::Bookmark);
            if self.mode == Mode::Bookmarks {
                self.stories.remove(sel);
                self.story_ids.retain(|&saved| saved != id);
                self.stories_offset = self.stories_offset.min(self.story_ids.len());
                if self.stories.is_empty() {
                    self.selected = None;
                    self.comment_ids.clear();
                    self.comments_offset = 0;
                    self.comments.clear();
                    self.comments_error = None;
                    self.loading_comments = false;
                    self.loading_preview = false;
                } else {
                    let next_idx = sel.min(self.stories.len() - 1);
                    self.select_story(next_idx);
                }
            }
        } else {
            self.bookmarks.push(id);
            if let Some(story) = self.stories.get(sel).cloned() {
                self.save_recommendation_story(&story);
            }
            self.forget_recommendation_signal(id, Signal::LessLikeThis);
            self.recommendation_feedback(id, Signal::Bookmark);
        }
        let ids = self.bookmarks.clone();
        let prefs = Arc::clone(&self.prefs);
        self.writes.request(ids, move |ids| {
            prefs
                .lock()
                .map_err(|error| error.to_string())?
                .set(BOOKMARKS_KEY, &ids)
                .map_err(|error| error.to_string())
        });
    }

    pub fn open_external(&self, tx: &mut Tx, external_first: bool) {
        let Some(story) = self.selected_story() else {
            return;
        };
        let url = if external_first {
            story
                .external_url()
                .map(str::to_owned)
                .unwrap_or_else(|| story.hn_url())
        } else {
            story.hn_url()
        };
        let _ = tx.open_url(&url);
    }

    pub fn copy_current_link(&mut self, tx: &mut Tx) {
        let Some(story) = self.selected_story() else {
            return;
        };
        let url = story
            .external_url()
            .map(str::to_owned)
            .unwrap_or_else(|| story.hn_url());
        tx.copy(url);
        self.copied_story_id = Some(story.id);
    }
}
