use super::*;

#[derive(Clone, Debug, Default)]
pub struct StoryText {
    pub id: u64,
    pub title: String,
    pub domain: String,
    pub text: String,
    pub author: String,
    pub kind: String,
    pub summary: String,
    pub discussion: String,
    pub score: u32,
    pub descendants: u32,
    pub time: Option<u64>,
}

impl StoryText {
    pub fn from_item(item: &crate::hn::Item) -> Self {
        Self {
            id: item.id,
            title: item.title.clone(),
            domain: item.domain().to_owned(),
            text: item
                .text
                .as_deref()
                .map(crate::hn::plain_text)
                .unwrap_or_default(),
            author: item.by.clone(),
            kind: item.kind.clone(),
            summary: String::new(),
            discussion: String::new(),
            score: item.score,
            descendants: item.descendants,
            time: item.time,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Bookmark,
    Upvote,
    Read,
    MoreLikeThis,
    Dismiss,
    LessLikeThis,
}

impl Signal {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Bookmark => "bookmark",
            Self::Upvote => "upvote",
            Self::Read => "read",
            Self::MoreLikeThis => "more",
            Self::Dismiss => "dismiss",
            Self::LessLikeThis => "less",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub id: u64,
    pub score: f32,
    pub reason: String,
    pub detail: String,
    pub recurring_topic: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProfileStats {
    pub stories: usize,
    pub bookmarks: usize,
    pub upvotes: usize,
    pub reads: usize,
    pub more_like: usize,
    pub negatives: usize,
}

impl ProfileStats {
    pub fn positive_signals(self, use_reads: bool) -> usize {
        self.bookmarks + self.upvotes + self.more_like + if use_reads { self.reads } else { 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RankConfig {
    pub strategy: RecStrategy,
    pub strictness: RecStrictness,
    pub use_reads: bool,
    pub use_content: bool,
    pub diversify: bool,
    pub window_days: u32,
    pub now_secs: i64,
}

impl RankConfig {
    pub fn from_settings(settings: &Settings, now_secs: i64) -> Self {
        Self {
            strategy: settings.rec_strategy,
            strictness: settings.rec_strictness,
            use_reads: settings.rec_use_reads,
            use_content: settings.rec_use_content,
            diversify: settings.rec_diversify,
            window_days: settings.rec_window_days.clamp(7, 180),
            now_secs,
        }
    }

    pub(super) fn min_similarity(self) -> f32 {
        let base: f32 = match self.strictness {
            RecStrictness::Broad => 0.055,
            RecStrictness::Balanced => 0.095,
            RecStrictness::Strict => 0.16,
        };
        if self.strategy == RecStrategy::Discovery {
            (base * 0.8).max(0.04)
        } else {
            base
        }
    }

    pub(super) fn blend_weights(self) -> (f32, f32, f32) {
        match self.strategy {
            RecStrategy::Balanced => (0.72, 0.16, 0.12),
            RecStrategy::InterestMatch => (0.90, 0.05, 0.05),
            RecStrategy::FreshAndTop => (0.50, 0.25, 0.25),
            RecStrategy::Discovery => (0.62, 0.20, 0.18),
        }
    }

    pub(super) fn half_life_secs(self) -> f32 {
        let days = (self.window_days as f32 * 0.5).max(7.0);
        days * 86_400.0
    }
}

impl Default for RankConfig {
    fn default() -> Self {
        Self {
            strategy: RecStrategy::Balanced,
            strictness: RecStrictness::Balanced,
            use_reads: true,
            use_content: true,
            diversify: true,
            window_days: 45,
            now_secs: 0,
        }
    }
}
