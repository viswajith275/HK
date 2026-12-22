//! Local content-based recommendation store and ranker for the For You feed.
use crate::theme::{RecStrategy, RecStrictness, Settings};
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MAX_STORIES: i64 = 2_000;
const MAX_AGE_SECS: i64 = 60 * 60 * 24 * 120;
const MAX_DISCUSSION_CHARS: usize = 8_000;
const MAX_SUMMARY_CHARS: usize = 1_200;
const BM25_K1: f32 = 1.2;
const NEGATIVE_BETA: f32 = 0.65;

const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "with", "from", "this", "that", "are", "was", "you", "your", "into",
    "how", "what", "when", "why", "who", "whom", "have", "has", "had", "its", "will", "would",
    "could", "should", "can", "about", "after", "before", "being", "between", "both", "but",
    "not", "out", "all", "any", "did", "does", "done", "don", "each", "even", "few", "get",
    "got", "her", "here", "him", "his", "just", "like", "made", "make", "many", "may", "more",
    "most", "much", "new", "now", "off", "one", "only", "our", "ours", "over", "own", "same",
    "she", "some", "such", "than", "them", "then", "there", "these", "they", "their", "those",
    "through", "too", "two", "under", "use", "used", "using", "very", "via", "way", "were",
    "where", "which", "while", "won", "yet", "also", "been", "ask", "show", "tell", "com",
    "org", "net", "http", "https", "www", "html", "htm", "post", "article", "news", "year",
    "years", "time", "first", "back", "still", "need", "needs", "want", "good", "best", "really",
    "something", "anything", "everything", "nothing", "doesn", "didn", "isn", "aren",
    "wasn", "weren", "haven", "hasn", "hadn", "wouldn", "couldn", "shouldn", "let",
    "lets", "thing", "things", "day", "days", "week", "weeks", "month", "months", "people",
    "part", "well", "better", "without", "because", "against", "during", "since", "until",
];

const SHORT_TECH_TERMS: &[&str] = &[
    "ai", "ml", "db", "os", "ui", "ux", "js", "ts", "py", "go", "ci", "cd", "vr", "ar", "3d",
    "c", "io", "ip", "vm", "gc", "ir", "kv", "s3", "ec", "fp", "rl",
];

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
    fn as_str(self) -> &'static str {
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

    fn min_similarity(self) -> f32 {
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

    fn blend_weights(self) -> (f32, f32, f32) {
        match self.strategy {
            RecStrategy::Balanced => (0.72, 0.16, 0.12),
            RecStrategy::InterestMatch => (0.90, 0.05, 0.05),
            RecStrategy::FreshAndTop => (0.50, 0.25, 0.25),
            RecStrategy::Discovery => (0.62, 0.20, 0.18),
        }
    }

    fn half_life_secs(self) -> f32 {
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

pub struct Store {
    db: Connection,
}

impl Store {
    pub fn open(path: Option<&Path>) -> rusqlite::Result<Self> {
        let db = if let Some(path) = path {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            }
            Connection::open(path)?
        } else {
            Connection::open_in_memory()?
        };
        db.execute_batch("PRAGMA journal_mode=WAL;")?;
        let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > 3 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if version == 0 {
            db.execute_batch(
                "BEGIN;
                CREATE TABLE stories(
                    id INTEGER PRIMARY KEY,
                    title TEXT NOT NULL,
                    domain TEXT NOT NULL,
                    body TEXT NOT NULL,
                    updated INTEGER NOT NULL,
                    item_json TEXT,
                    author TEXT NOT NULL DEFAULT '',
                    kind TEXT NOT NULL DEFAULT 'story',
                    summary TEXT NOT NULL DEFAULT '',
                    discussion TEXT NOT NULL DEFAULT '',
                    score INTEGER NOT NULL DEFAULT 0,
                    descendants INTEGER NOT NULL DEFAULT 0,
                    story_time INTEGER
                );
                CREATE TABLE signals(
                    id INTEGER NOT NULL,
                    kind TEXT NOT NULL,
                    at INTEGER NOT NULL,
                    PRIMARY KEY(id, kind)
                );
                CREATE INDEX signals_kind ON signals(kind);
                PRAGMA user_version=3;
                COMMIT;",
            )?;
        } else {
            if version == 1 {
                db.execute_batch("ALTER TABLE stories ADD COLUMN item_json TEXT;")?;
            }
            if version < 3 {
                db.execute_batch(
                    "BEGIN;
                    ALTER TABLE stories ADD COLUMN author TEXT NOT NULL DEFAULT '';
                    ALTER TABLE stories ADD COLUMN kind TEXT NOT NULL DEFAULT 'story';
                    ALTER TABLE stories ADD COLUMN summary TEXT NOT NULL DEFAULT '';
                    ALTER TABLE stories ADD COLUMN discussion TEXT NOT NULL DEFAULT '';
                    ALTER TABLE stories ADD COLUMN score INTEGER NOT NULL DEFAULT 0;
                    ALTER TABLE stories ADD COLUMN descendants INTEGER NOT NULL DEFAULT 0;
                    ALTER TABLE stories ADD COLUMN story_time INTEGER;
                    PRAGMA user_version=3;
                    COMMIT;",
                )?;
            }
        }
        Ok(Self { db })
    }

    pub fn save_story(&mut self, story: &StoryText, now: i64) -> rusqlite::Result<()> {
        upsert_story_row(&self.db, story, None, now)?;
        self.prune(now)
    }

    pub fn save_item(&mut self, item: &crate::hn::Item, now: i64) -> rusqlite::Result<()> {
        let story = StoryText::from_item(item);
        let json = serde_json::to_string(item)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        upsert_story_row(&self.db, &story, Some(&json), now)?;
        self.prune(now)
    }

    pub fn save_items(&mut self, items: &[crate::hn::Item], now: i64) -> rusqlite::Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let tx = self.db.transaction()?;
        for item in items {
            let story = StoryText::from_item(item);
            let json = serde_json::to_string(item)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            upsert_story_row(&tx, &story, Some(&json), now)?;
        }
        prune_stories(&tx, now)?;
        tx.commit()
    }

    pub fn update_summary(&mut self, id: u64, summary: &str, now: i64) -> rusqlite::Result<()> {
        let trimmed: String = summary.trim().chars().take(MAX_SUMMARY_CHARS).collect();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.db.execute(
            "UPDATE stories SET summary=?2, updated=MAX(updated, ?3) WHERE id=?1 AND summary != ?2",
            params![id, trimmed, now],
        )?;
        Ok(())
    }

    /// Replace/merge discussion text cleanly without unbounded duplicate appending.
    pub fn set_discussion(&mut self, id: u64, text: &str, now: i64) -> rusqlite::Result<()> {
        let trimmed: String = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(MAX_DISCUSSION_CHARS)
            .collect();
        if trimmed.is_empty() {
            return Ok(());
        }
        let existing: Option<String> = self
            .db
            .query_row("SELECT discussion FROM stories WHERE id=?1", params![id], |r| r.get(0))
            .ok();
        let Some(prev) = existing else {
            return Ok(());
        };
        if prev == trimmed || (trimmed.len() < prev.len() && prev.contains(&trimmed)) {
            return Ok(());
        }
        let next = if prev.is_empty() || trimmed.contains(&prev) {
            trimmed
        } else {
            let existing_sentences: HashSet<&str> = prev.split(" | ").collect();
            let mut merged = prev.clone();
            for chunk in trimmed.split(" | ") {
                if !existing_sentences.contains(chunk) {
                    if !merged.is_empty() {
                        merged.push_str(" | ");
                    }
                    merged.push_str(chunk);
                    if merged.len() >= MAX_DISCUSSION_CHARS {
                        break;
                    }
                }
            }
            merged.chars().take(MAX_DISCUSSION_CHARS).collect()
        };
        self.db.execute(
            "UPDATE stories SET discussion=?2, updated=MAX(updated, ?3) WHERE id=?1",
            params![id, next, now],
        )?;
        Ok(())
    }

    pub fn cached_items(&self, limit: usize) -> rusqlite::Result<Vec<crate::hn::Item>> {
        let mut stmt = self.db.prepare(
            "SELECT item_json FROM stories WHERE item_json IS NOT NULL ORDER BY updated DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map([limit as i64], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|json| {
                serde_json::from_str(&json).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })
            })
            .collect()
    }

    pub fn record(&mut self, id: u64, signal: Signal, now: i64) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO signals(id, kind, at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id, kind) DO UPDATE SET at=excluded.at",
            params![id, signal.as_str(), now],
        )?;
        Ok(())
    }

    pub fn forget(&mut self, id: u64, signal: Signal) -> rusqlite::Result<()> {
        self.db.execute(
            "DELETE FROM signals WHERE id=?1 AND kind=?2",
            params![id, signal.as_str()],
        )?;
        Ok(())
    }

    pub fn signal_ids(&self, signal: Signal) -> rusqlite::Result<HashSet<u64>> {
        let mut stmt = self
            .db
            .prepare("SELECT id FROM signals WHERE kind=?1")?;
        stmt.query_map([signal.as_str()], |row| row.get::<_, u64>(0))?
            .collect()
    }

    pub fn stats(&self) -> rusqlite::Result<ProfileStats> {
        let stories: usize = self
            .db
            .query_row("SELECT COUNT(*) FROM stories", [], |r| r.get::<_, i64>(0))?
            as usize;
        let mut stats = ProfileStats {
            stories,
            ..ProfileStats::default()
        };
        let mut stmt = self
            .db
            .prepare("SELECT kind, COUNT(*) FROM signals GROUP BY kind")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let kind: String = row.get(0)?;
            let count = row.get::<_, i64>(1)? as usize;
            match kind.as_str() {
                "bookmark" => stats.bookmarks = count,
                "upvote" => stats.upvotes = count,
                "read" => stats.reads = count,
                "more" => stats.more_like = count,
                "dismiss" | "less" => stats.negatives += count,
                _ => {}
            }
        }
        Ok(stats)
    }

    pub fn candidates(&self, limit: usize) -> rusqlite::Result<Vec<StoryText>> {
        let mut stmt = self.db.prepare(
            "SELECT id, title, domain, body, author, kind, summary, discussion, score, descendants, story_time
             FROM stories ORDER BY updated DESC LIMIT ?1",
        )?;
        stmt.query_map([limit as i64], |r| {
            Ok(StoryText {
                id: r.get(0)?,
                title: r.get(1)?,
                domain: r.get(2)?,
                text: r.get(3)?,
                author: r.get(4)?,
                kind: r.get(5)?,
                summary: r.get(6)?,
                discussion: r.get(7)?,
                score: r.get::<_, i64>(8)?.max(0) as u32,
                descendants: r.get::<_, i64>(9)?.max(0) as u32,
                time: r.get::<_, Option<i64>>(10)?.map(|t| t.max(0) as u64),
            })
        })?
        .collect()
    }

    pub fn recommend(
        &self,
        candidates: &[StoryText],
        excluded: &HashSet<u64>,
        limit: usize,
    ) -> rusqlite::Result<Vec<Suggestion>> {
        self.recommend_with(candidates, excluded, limit, RankConfig::default())
    }

    pub fn recommend_with(
        &self,
        candidates: &[StoryText],
        excluded: &HashSet<u64>,
        limit: usize,
        cfg: RankConfig,
    ) -> rusqlite::Result<Vec<Suggestion>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let dismissed = self.signal_ids(Signal::Dismiss)?;
        let upvoted = self.signal_ids(Signal::Upvote)?;
        let bookmarked = self.signal_ids(Signal::Bookmark)?;
        let less_ids = self.signal_ids(Signal::LessLikeThis)?;

        // Load stored stories once so we can enrich candidates, deduplicate the corpus, and build profiles.
        let stored_rows = self.candidates(MAX_STORIES as usize)?;
        let mut story_map: HashMap<u64, StoryText> = stored_rows
            .into_iter()
            .map(|s| (s.id, s))
            .collect();
        for cand in candidates {
            story_map
                .entry(cand.id)
                .and_modify(|existing| {
                    if existing.summary.is_empty() && !cand.summary.is_empty() {
                        existing.summary = cand.summary.clone();
                    }
                    if existing.discussion.is_empty() && !cand.discussion.is_empty() {
                        existing.discussion = cand.discussion.clone();
                    }
                    if existing.text.is_empty() && !cand.text.is_empty() {
                        existing.text = cand.text.clone();
                    }
                    if existing.author.is_empty() && !cand.author.is_empty() {
                        existing.author = cand.author.clone();
                    }
                    if cand.score > existing.score {
                        existing.score = cand.score;
                    }
                    if cand.descendants > existing.descendants {
                        existing.descendants = cand.descendants;
                    }
                })
                .or_insert_with(|| cand.clone());
        }

        let mut stmt = self
            .db
            .prepare("SELECT id, kind, at FROM signals")?;
        let mut raw_signals = Vec::<(u64, String, i64)>::new();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            raw_signals.push((row.get(0)?, row.get(1)?, row.get(2)?));
        }

        let explicit_pos_count = raw_signals
            .iter()
            .filter(|(_, k, _)| k == "bookmark" || k == "upvote" || k == "more")
            .count();
        let read_scale = if explicit_pos_count >= 10 {
            0.55
        } else if explicit_pos_count >= 4 {
            0.8
        } else {
            1.0
        };

        let half_life = cfg.half_life_secs();
        let max_signal_age = cfg.window_days as i64 * 86_400;

        let mut pos_signals = Vec::<(u64, f32, &str)>::new();
        let mut neg_signals = Vec::<(u64, f32)>::new();
        for (id, kind, at) in &raw_signals {
            if !story_map.contains_key(id) {
                continue;
            }
            let age = if cfg.now_secs > 0 && *at > 0 {
                (cfg.now_secs - *at).max(0)
            } else {
                0
            };
            if cfg.now_secs > 0 && age > max_signal_age * 2 && kind == "read" {
                continue;
            }
            let decay = if cfg.now_secs > 0 && *at > 0 {
                (-(age as f32) * std::f32::consts::LN_2 / half_life).exp()
            } else {
                1.0
            };
            match kind.as_str() {
                "more" => pos_signals.push((*id, 2.4 * decay, "more")),
                "bookmark" => pos_signals.push((*id, 2.2 * decay, "bookmark")),
                "upvote" => pos_signals.push((*id, 1.6 * decay, "upvote")),
                "read" if cfg.use_reads => pos_signals.push((*id, 0.5 * read_scale * decay, "read")),
                "less" => neg_signals.push((*id, 1.8 * decay)),
                "dismiss" => neg_signals.push((*id, 0.65 * decay)),
                _ => {}
            }
        }
        if pos_signals.is_empty() {
            return Ok(Vec::new());
        }

        let mut raw_features = HashMap::<u64, HashMap<String, (f32, String)>>::with_capacity(story_map.len());
        let mut df = HashMap::<String, usize>::new();
        for (&id, story) in &story_map {
            let feats = extract_features(story, cfg.use_content);
            for feat in feats.keys() {
                *df.entry(feat.clone()).or_default() += 1;
            }
            raw_features.insert(id, feats);
        }

        let n_docs = story_map.len().max(1) as f32;
        let idf = |term: &str| -> f32 {
            let freq = *df.get(term).unwrap_or(&0) as f32;
            1.0 + ((n_docs + 1.0) / (freq + 1.0)).ln()
        };

        let mut vecs = HashMap::<u64, HashMap<String, f32>>::with_capacity(raw_features.len());
        let mut display_map = HashMap::<String, String>::new();
        for (id, feats) in raw_features {
            let mut v = HashMap::with_capacity(feats.len());
            let mut norm_sq = 0.0f32;
            for (feat, (w, label)) in feats {
                let val = w * idf(&feat);
                norm_sq += val * val;
                v.insert(feat.clone(), val);
                display_map.entry(feat).or_insert(label);
            }
            let norm = norm_sq.sqrt();
            if norm > 0.0 {
                for val in v.values_mut() {
                    *val /= norm;
                }
            }
            vecs.insert(id, v);
        }

        let build_centroid = |items: &[(u64, f32)]| -> HashMap<String, f32> {
            let mut centroid = HashMap::<String, f32>::new();
            let total_w: f32 = items.iter().map(|(_, w)| *w).sum();
            if total_w <= 0.0 {
                return centroid;
            }
            for &(id, weight) in items {
                if let Some(v) = vecs.get(&id) {
                    let scale = weight / total_w;
                    for (feat, &val) in v {
                        *centroid.entry(feat.clone()).or_default() += val * scale;
                    }
                }
            }
            centroid
        };

        let mut frequent_topics = HashMap::<String, (usize, f32)>::new();
        for &(sid, weight, _) in &pos_signals {
            if let Some(sv) = vecs.get(&sid) {
                for feat in sv.keys() {
                    if feat.starts_with("t:") || feat.starts_with("bi:") {
                        frequent_topics
                            .entry(feat.clone())
                            .and_modify(|(c, w)| {
                                *c += 1;
                                *w += weight;
                            })
                            .or_insert((1, weight));
                    }
                }
            }
        }

        let pos_weighted: Vec<(u64, f32)> = pos_signals.iter().map(|&(id, w, _)| (id, w)).collect();
        let pos_centroid = build_centroid(&pos_weighted);
        let neg_centroid = build_centroid(&neg_signals);
        let mut profile = HashMap::<String, f32>::new();
        let mut norm_sq = 0.0f32;
        for (feat, &pw) in &pos_centroid {
            let nw = neg_centroid.get(feat).copied().unwrap_or(0.0);
            let combined = pw - NEGATIVE_BETA * nw;
            if combined.abs() > 1e-4 {
                norm_sq += combined * combined;
                profile.insert(feat.clone(), combined);
            }
        }
        for (feat, &nw) in &neg_centroid {
            if !profile.contains_key(feat) {
                let combined = -NEGATIVE_BETA * nw;
                if combined.abs() > 1e-4 {
                    norm_sq += combined * combined;
                    profile.insert(feat.clone(), combined);
                }
            }
        }
        let prof_norm = norm_sq.sqrt();
        if prof_norm <= 0.0 {
            return Ok(Vec::new());
        }
        for val in profile.values_mut() {
            *val /= prof_norm;
        }

        let min_sim = cfg.min_similarity();
        let (w_sim, w_qual, w_fresh) = cfg.blend_weights();
        let freshness_half_life_h = 36.0f32;

        let mut scored = Vec::<ScoredCandidate>::new();
        let mut seen = HashSet::new();
        for cand in candidates {
            if !seen.insert(cand.id)
                || excluded.contains(&cand.id)
                || dismissed.contains(&cand.id)
                || upvoted.contains(&cand.id)
                || bookmarked.contains(&cand.id)
                || less_ids.contains(&cand.id)
            {
                continue;
            }
            let Some(story) = story_map.get(&cand.id) else {
                continue;
            };
            let Some(cvec) = vecs.get(&cand.id) else {
                continue;
            };
            if cvec.is_empty() {
                continue;
            }

            let mut sim = 0.0f32;
            let mut neg_sim = 0.0f32;
            let mut contribs = Vec::<(f32, &str, &str)>::new();
            for (feat, &cv) in cvec {
                if let Some(&pw) = profile.get(feat) {
                    let c = cv * pw;
                    sim += c;
                    if c > 0.0 {
                        let label = display_map
                            .get(feat)
                            .map(String::as_str)
                            .unwrap_or(feat.as_str());
                        contribs.push((c, feat.as_str(), label));
                    }
                }
                if let Some(&nw) = neg_centroid.get(feat) {
                    neg_sim += cv * nw;
                }
            }

            if sim < min_sim || contribs.is_empty() {
                continue;
            }
            if !neg_signals.is_empty() && neg_sim > sim * 1.15 && neg_sim > 0.2 {
                continue;
            }

            let quality = (0.65 * ((1.0 + story.score as f32).ln() / 6.5)
                + 0.35 * ((1.0 + story.descendants as f32).ln() / 5.5))
                .clamp(0.0, 1.0);
            let freshness = if cfg.now_secs > 0 {
                story
                    .time
                    .map(|t| {
                        let age_h = (cfg.now_secs - t as i64).max(0) as f32 / 3600.0;
                        (-age_h * std::f32::consts::LN_2 / freshness_half_life_h).exp()
                    })
                    .unwrap_or(0.35)
            } else {
                0.5
            };

            let best_source = pos_signals
                .iter()
                .filter_map(|&(sid, weight, kind)| {
                    let sv = vecs.get(&sid)?;
                    let overlap = cosine_sparse(cvec, sv) * weight;
                    (overlap > 0.0).then_some((overlap, sid, kind))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .and_then(|(_, sid, kind)| {
                    let title = story_map.get(&sid).map(|s| s.title.as_str())?;
                    Some((kind, title))
                });

            let final_score = w_sim * sim.min(1.0) + w_qual * quality + w_fresh * freshness;
            contribs.sort_by(|a, b| b.0.total_cmp(&a.0));
            let (reason, detail) = format_reason(&contribs, best_source);
            let recurring_topic = contribs
                .iter()
                .filter_map(|&(contrib, feat, label)| {
                    let &(doc_count, _) = frequent_topics.get(feat)?;
                    (doc_count >= 2 && (feat.starts_with("t:") || feat.starts_with("bi:")))
                        .then_some((doc_count as f32 * contrib, label.to_owned()))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, label)| label);
            scored.push(ScoredCandidate {
                id: cand.id,
                domain: normalize_domain(&story.domain),
                score: final_score,
                reason,
                detail,
                recurring_topic,
            });
        }

        scored.sort_by(|a, b| b.score.total_cmp(&a.score));

        if !cfg.diversify {
            return Ok(scored
                .into_iter()
                .take(limit)
                .map(|s| Suggestion {
                    id: s.id,
                    score: s.score,
                    reason: s.reason,
                    detail: s.detail,
                    recurring_topic: s.recurring_topic,
                })
                .collect());
        }

        // MMR-style greedy diversity reranking with per-domain repetition penalty.
        let lambda = if cfg.strategy == RecStrategy::Discovery {
            0.30
        } else {
            0.20
        };
        let domain_penalty = if cfg.strategy == RecStrategy::Discovery {
            0.14
        } else {
            0.09
        };
        let pool_cap = scored.len().min(limit * 4).max(limit);
        let mut pool: Vec<ScoredCandidate> = scored.into_iter().take(pool_cap).collect();
        let mut picked = Vec::<Suggestion>::with_capacity(limit.min(pool.len()));
        let mut domain_counts = HashMap::<String, usize>::new();

        while picked.len() < limit && !pool.is_empty() {
            let mut best_idx = 0usize;
            let mut best_mmr = f32::NEG_INFINITY;
            for (idx, item) in pool.iter().enumerate() {
                let max_dup = if let Some(iv) = vecs.get(&item.id) {
                    picked
                        .iter()
                        .filter_map(|p| vecs.get(&p.id))
                        .map(|pv| cosine_sparse(iv, pv))
                        .fold(0.0f32, f32::max)
                } else {
                    0.0
                };
                let seen_dom = *domain_counts.get(&item.domain).unwrap_or(&0) as f32;
                let dom_pen = if item.domain == "news.ycombinator.com" {
                    seen_dom * (domain_penalty * 0.4)
                } else {
                    seen_dom * domain_penalty
                };
                let mmr = item.score - lambda * max_dup - dom_pen;
                if mmr > best_mmr {
                    best_mmr = mmr;
                    best_idx = idx;
                }
            }
            let chosen = pool.swap_remove(best_idx);
            *domain_counts.entry(chosen.domain).or_default() += 1;
            picked.push(Suggestion {
                id: chosen.id,
                score: chosen.score,
                reason: chosen.reason,
                detail: chosen.detail,
                recurring_topic: chosen.recurring_topic,
            });
        }
        Ok(picked)
    }

    pub fn clear_signals(&mut self) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM signals", [])?;
        Ok(())
    }

    pub fn db_clear_reads(&mut self) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM signals WHERE kind='read'", [])?;
        Ok(())
    }

    pub fn db_clear_bookmarks(&mut self) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM signals WHERE kind='bookmark'", [])?;
        Ok(())
    }

    pub fn clear(&mut self) -> rusqlite::Result<()> {
        self.db
            .execute_batch("DELETE FROM signals; DELETE FROM stories;")
    }

    fn prune(&self, now: i64) -> rusqlite::Result<()> {
        prune_stories(&self.db, now)
    }
}

struct ScoredCandidate {
    id: u64,
    domain: String,
    score: f32,
    reason: String,
    detail: String,
    recurring_topic: Option<String>,
}

fn upsert_story_row(
    conn: &Connection,
    story: &StoryText,
    item_json: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO stories(id, title, domain, body, updated, item_json, author, kind, summary, discussion, score, descendants, story_time)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            domain = excluded.domain,
            body = CASE WHEN excluded.body != '' THEN excluded.body ELSE stories.body END,
            updated = excluded.updated,
            item_json = COALESCE(excluded.item_json, stories.item_json),
            author = CASE WHEN excluded.author != '' THEN excluded.author ELSE stories.author END,
            kind = CASE WHEN excluded.kind != '' THEN excluded.kind ELSE stories.kind END,
            summary = CASE WHEN excluded.summary != '' THEN excluded.summary ELSE stories.summary END,
            discussion = CASE WHEN excluded.discussion != '' THEN excluded.discussion ELSE stories.discussion END,
            score = MAX(stories.score, excluded.score),
            descendants = MAX(stories.descendants, excluded.descendants),
            story_time = COALESCE(excluded.story_time, stories.story_time)",
        params![
            story.id,
            story.title,
            story.domain,
            story.text,
            now,
            item_json,
            story.author,
            story.kind,
            story.summary,
            story.discussion,
            story.score as i64,
            story.descendants as i64,
            story.time.map(|t| t as i64),
        ],
    )?;
    Ok(())
}

fn prune_stories(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM stories
         WHERE id NOT IN (SELECT id FROM signals)
           AND (id NOT IN (SELECT id FROM stories ORDER BY updated DESC LIMIT ?1)
                OR updated < ?2)",
        params![MAX_STORIES, now - MAX_AGE_SECS],
    )?;
    Ok(())
}

fn cosine_sparse(a: &HashMap<String, f32>, b: &HashMap<String, f32>) -> f32 {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut dot = 0.0f32;
    for (k, &v) in small {
        if let Some(&ov) = large.get(k) {
            dot += v * ov;
        }
    }
    dot
}

fn bm25_tf(count: f32) -> f32 {
    (count * (BM25_K1 + 1.0)) / (count + BM25_K1)
}

fn add_field_terms(
    out: &mut HashMap<String, (f32, String)>,
    text: &str,
    field_weight: f32,
    add_bigrams: bool,
) {
    let tokens = tokenize(text);
    if tokens.is_empty() {
        return;
    }
    let mut counts = HashMap::<String, (usize, String)>::new();
    for (stem, display) in &tokens {
        counts
            .entry(stem.clone())
            .and_modify(|(c, _)| *c += 1)
            .or_insert_with(|| (1, display.clone()));
    }
    for (stem, (count, display)) in counts {
        let w = field_weight * bm25_tf(count as f32);
        let key = format!("t:{stem}");
        out.entry(key)
            .and_modify(|(existing, _)| *existing += w)
            .or_insert((w, display));
    }
    if add_bigrams && tokens.len() >= 2 {
        for pair in tokens.windows(2) {
            let key = format!("bi:{}_{}", pair[0].0, pair[1].0);
            let label = format!("{} {}", pair[0].1, pair[1].1);
            let w = field_weight * 0.45;
            out.entry(key)
                .and_modify(|(existing, _)| *existing += w)
                .or_insert((w, label));
        }
    }
}

fn extract_features(story: &StoryText, use_content: bool) -> HashMap<String, (f32, String)> {
    let mut out = HashMap::new();
    add_field_terms(&mut out, &story.title, 3.0, true);

    let dom = normalize_domain(&story.domain);
    if !dom.is_empty() && dom != "news.ycombinator.com" {
        out.insert(format!("dom:{dom}"), (2.6, dom.clone()));
        let root = root_domain(&dom);
        if root != dom {
            out.insert(format!("root:{root}"), (1.1, root.to_owned()));
        }
    }

    let author = story.author.trim().to_ascii_lowercase();
    if !author.is_empty() {
        out.insert(format!("by:{author}"), (1.4, format!("by {}", story.author.trim())));
    }

    let title_lower = story.title.to_ascii_lowercase();
    if title_lower.starts_with("ask hn") {
        out.insert("tag:ask".to_owned(), (0.9, "Ask HN".to_owned()));
    } else if title_lower.starts_with("show hn") {
        out.insert("tag:show".to_owned(), (0.9, "Show HN".to_owned()));
    } else if title_lower.starts_with("tell hn") {
        out.insert("tag:tell".to_owned(), (0.9, "Tell HN".to_owned()));
    }
    if title_lower.contains("[pdf]") {
        out.insert("tag:pdf".to_owned(), (0.7, "PDF".to_owned()));
    }
    if title_lower.contains("[video]") {
        out.insert("tag:video".to_owned(), (0.7, "Video".to_owned()));
    }

    if use_content {
        if !story.summary.is_empty() {
            add_field_terms(&mut out, &story.summary, 1.85, false);
        }
        if !story.text.is_empty() {
            add_field_terms(&mut out, &story.text, 1.45, false);
        }
        if !story.discussion.is_empty() {
            add_field_terms(&mut out, &story.discussion, 0.5, false);
        }
    }
    out
}

fn dedup_key(token: &str) -> String {
    let s = stem_word(token);
    s.strip_suffix('e').filter(|b| b.len() >= 3).unwrap_or(&s).to_owned()
}

fn join_natural(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} & {b}"),
        [rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    }
}

fn clip_title(title: &str, max_chars: usize) -> String {
    let trimmed = title.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    let slice: String = trimmed.chars().take(max_chars).collect();
    let cut = slice.rfind(' ').map_or(slice.as_str(), |p| &slice[..p]);
    format!("{}…", cut.trim_end())
}

fn format_reason(contribs: &[(f32, &str, &str)], source: Option<(&str, &str)>) -> (String, String) {
    let mut topic_labels = Vec::<String>::new();
    let mut source_labels = Vec::<String>::new();
    let mut seen_keys = HashSet::<String>::new();

    for &(_, feat, label) in contribs {
        if topic_labels.len() + source_labels.len() >= 3 {
            break;
        }
        if feat.starts_with("dom:")
            || feat.starts_with("root:")
            || feat.starts_with("by:")
            || feat.starts_with("tag:")
        {
            let norm = label.to_ascii_lowercase();
            if seen_keys.insert(norm) {
                source_labels.push(label.to_owned());
            }
        } else {
            let raw = label.to_ascii_lowercase();
            let keys: Vec<String> = raw.split_whitespace().map(dedup_key).collect();
            if keys.iter().any(|k| seen_keys.contains(k)) {
                continue;
            }
            for k in keys {
                seen_keys.insert(k);
            }
            topic_labels.push(raw);
        }
    }

    let verb = match source.map(|(k, _)| k) {
        Some("bookmark") => "saved",
        Some("upvote") => "upvoted",
        Some("more") => "liked",
        Some("read") => "read",
        _ => "liked",
    };

    let short_topics = &topic_labels[..topic_labels.len().min(2)];
    let reason = if let Some(first_src) = source_labels.first() {
        if short_topics.is_empty() {
            if let Some(author) = first_src.strip_prefix("by ") {
                format!("More by {author}")
            } else {
                format!("{} {first_src}", match verb {
                    "saved" => "Saved",
                    "upvoted" => "Upvoted",
                    "read" => "Read",
                    _ => "Liked",
                })
            }
        } else {
            let joined = join_natural(short_topics);
            format!("{joined} · {first_src}")
        }
    } else if !short_topics.is_empty() {
        let joined = join_natural(short_topics);
        match verb {
            "saved" => format!("Saved · {joined}"),
            "upvoted" => format!("Upvoted · {joined}"),
            "read" => format!("Read · {joined}"),
            "liked" => format!("Liked · {joined}"),
            _ => format!("About {joined}"),
        }
    } else {
        "For your interests".to_owned()
    };

    let detail = if let Some((kind, title)) = source {
        let action = match kind {
            "bookmark" => "saved",
            "upvote" => "upvoted",
            "more" => "liked",
            "read" => "read",
            _ => "liked",
        };
        let clipped = clip_title(title, 56);
        let mut parts = Vec::new();
        if !topic_labels.is_empty() {
            parts.push(join_natural(&topic_labels));
        }
        if !source_labels.is_empty() {
            parts.push(source_labels.join(", "));
        }
        if parts.is_empty() {
            format!("Because you {action} “{clipped}”")
        } else {
            format!("Because you {action} “{clipped}” · {}", parts.join(" · "))
        }
    } else {
        reason.clone()
    };

    (reason, detail)
}

fn normalize_domain(domain: &str) -> String {
    let d = domain.trim().to_ascii_lowercase();
    d.strip_prefix("www.").unwrap_or(&d).to_owned()
}

fn root_domain(domain: &str) -> &str {
    let parts: Vec<&str> = domain.split('.').collect();
    if parts.len() <= 2 {
        return domain;
    }
    let last2 = &parts[parts.len() - 2..];
    if matches!(last2[0], "co" | "org" | "ac" | "gov" | "edu" | "com") && parts.len() >= 3 {
        let idx = domain
            .rmatch_indices('.')
            .nth(2)
            .map_or(0, |(pos, _)| pos + 1);
        &domain[idx..]
    } else {
        let idx = domain
            .rmatch_indices('.')
            .nth(1)
            .map_or(0, |(pos, _)| pos + 1);
        &domain[idx..]
    }
}

fn tokenize(text: &str) -> Vec<(String, String)> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '+' && c != '#')
        .filter_map(|raw| {
            let trimmed = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '+' && c != '#');
            let lower = trimmed.to_ascii_lowercase();
            let clean = lower.trim_end_matches(|c: char| c == '+' || c == '#');
            if lower.is_empty() || STOP_WORDS.contains(&clean) {
                return None;
            }
            let keep = lower.len() >= 3
                || SHORT_TECH_TERMS.contains(&lower.as_str())
                || lower == "c++"
                || lower == "c#";
            if !keep || lower.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let stem = stem_word(&lower);
            if STOP_WORDS.contains(&stem.as_str()) {
                return None;
            }
            Some((stem, lower))
        })
        .collect()
}

fn stem_word(word: &str) -> String {
    if word.contains('+') || word.contains('#') || word.len() <= 4 {
        return word.to_owned();
    }
    if let Some(base) = word.strip_suffix("ies")
        && base.len() >= 2
    {
        return format!("{base}y");
    }
    if let Some(base) = word.strip_suffix("ing")
        && base.len() >= 3
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix("ers")
        && base.len() >= 3
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix("tions")
        && base.len() >= 3
    {
        return format!("{base}t");
    }
    if let Some(base) = word.strip_suffix("tion")
        && base.len() >= 3
    {
        return format!("{base}t");
    }
    if let Some(base) = word.strip_suffix("ed")
        && base.len() >= 3
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix("es")
        && base.len() >= 3
        && (base.ends_with('s') || base.ends_with('x') || base.ends_with("ch") || base.ends_with("sh"))
    {
        return base.to_owned();
    }
    if let Some(base) = word.strip_suffix('s')
        && !base.ends_with('s')
        && base.len() >= 3
    {
        return base.to_owned();
    }
    word.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story(id: u64, title: &str, domain: &str) -> StoryText {
        StoryText {
            id,
            title: title.into(),
            domain: domain.into(),
            ..StoryText::default()
        }
    }

    #[test]
    fn recommends_matching_unseen_story_and_clears_profile() {
        let mut db = Store::open(None).unwrap();
        db.save_story(
            &StoryText {
                id: 1,
                title: "Rust compiler internals".into(),
                domain: "rust-lang.org".into(),
                text: "Rust compiler borrow checker".into(),
                ..StoryText::default()
            },
            10,
        )
        .unwrap();
        db.record(1, Signal::Bookmark, 10).unwrap();
        let candidates = vec![StoryText {
            id: 2,
            title: "Rust compiler optimizations".into(),
            domain: "example.org".into(),
            text: "compiler optimization details".into(),
            ..StoryText::default()
        }];
        let res = db.recommend(&candidates, &HashSet::new(), 10).unwrap();
        assert_eq!(res.len(), 1);
        assert!(res[0].reason.to_ascii_lowercase().contains("saved"));
        assert!(res[0].reason.to_ascii_lowercase().contains("rust"));
        assert!(res[0].detail.contains("Because you saved “Rust compiler internals”"));
        db.record(2, Signal::Dismiss, 11).unwrap();
        assert!(
            db.recommend(&candidates, &HashSet::new(), 10)
                .unwrap()
                .is_empty()
        );
        db.clear_signals().unwrap();
        assert!(db.candidates(10).unwrap().len() == 1);
        assert!(
            db.recommend(&candidates, &HashSet::new(), 10)
                .unwrap()
                .is_empty()
        );
        db.clear().unwrap();
        assert!(db.candidates(10).unwrap().is_empty());
    }

    #[test]
    fn empty_profile_has_no_recommendations() {
        let db = Store::open(None).unwrap();
        let item = story(4, "Rust compiler", "example.org");
        assert!(
            db.recommend(&[item], &HashSet::new(), 5)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn migrates_v2_schema_to_v3() {
        let dir = std::env::temp_dir().join(format!("hk_rec_mig_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rec.sqlite3");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE stories(id INTEGER PRIMARY KEY, title TEXT NOT NULL, domain TEXT NOT NULL, body TEXT NOT NULL, updated INTEGER NOT NULL, item_json TEXT);
                 CREATE TABLE signals(id INTEGER NOT NULL, kind TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(id,kind));
                 INSERT INTO stories VALUES(1, 'SQLite internals', 'sqlite.org', 'btree', 10, NULL);
                 INSERT INTO signals VALUES(1, 'bookmark', 10);
                 PRAGMA user_version=2;",
            )
            .unwrap();
        }
        let db = Store::open(Some(&path)).unwrap();
        assert_eq!(db.stats().unwrap().bookmarks, 1);
        let loaded = db.candidates(5).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "SQLite internals");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_signal_and_content_settings_control_matching() {
        let mut db = Store::open(None).unwrap();
        let s1 = StoryText {
            id: 1,
            title: "Interesting article".into(),
            domain: "a.example".into(),
            summary: "Deep dive into WebGPU compute shaders and WGSL pipelines".into(),
            ..StoryText::default()
        };
        let s2 = StoryText {
            id: 2,
            title: "Graphics notes".into(),
            domain: "b.example".into(),
            summary: "Optimizing WebGPU compute shaders for desktop apps".into(),
            ..StoryText::default()
        };
        db.save_story(&s1, 100).unwrap();
        db.save_story(&s2, 100).unwrap();
        db.record(1, Signal::Read, 100).unwrap();

        let cfg_on = RankConfig {
            use_reads: true,
            use_content: true,
            now_secs: 100,
            ..RankConfig::default()
        };
        assert_eq!(
            db.recommend_with(&[s2.clone()], &HashSet::new(), 5, cfg_on)
                .unwrap()
                .len(),
            1
        );

        let cfg_no_reads = RankConfig {
            use_reads: false,
            ..cfg_on
        };
        assert!(
            db.recommend_with(&[s2.clone()], &HashSet::new(), 5, cfg_no_reads)
                .unwrap()
                .is_empty()
        );

        let cfg_no_content = RankConfig {
            use_content: false,
            ..cfg_on
        };
        assert!(
            db.recommend_with(&[s2], &HashSet::new(), 5, cfg_no_content)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn discussion_updates_deduplicate_instead_of_growing_forever() {
        let mut db = Store::open(None).unwrap();
        db.save_story(&story(1, "Topic", "example.com"), 10).unwrap();
        db.set_discussion(1, "Great point about allocator design", 11).unwrap();
        db.set_discussion(1, "Great point about allocator design", 12).unwrap();
        let loaded = db.candidates(5).unwrap();
        assert_eq!(loaded[0].discussion, "Great point about allocator design");
    }

    #[test]
    fn domain_diversity_and_negative_feedback_rank_better() {
        let mut db = Store::open(None).unwrap();
        let seed = StoryText {
            id: 1,
            title: "Rust async runtime internals".into(),
            domain: "blog.rust-lang.org".into(),
            author: "matklad".into(),
            ..StoryText::default()
        };
        let dislike = StoryText {
            id: 2,
            title: "Crypto token launch guide".into(),
            domain: "tokens.example".into(),
            ..StoryText::default()
        };
        db.save_story(&seed, 100).unwrap();
        db.save_story(&dislike, 100).unwrap();
        db.record(1, Signal::Bookmark, 100).unwrap();
        db.record(2, Signal::LessLikeThis, 100).unwrap();

        let candidates = vec![
            story(10, "Rust async patterns", "alpha.example"),
            story(11, "Rust async benchmarks", "alpha.example"),
            story(12, "Rust async scheduling", "beta.example"),
            story(13, "Crypto token launch tips", "tokens.example"),
        ];
        for c in &candidates {
            db.save_story(c, 100).unwrap();
        }
        let cfg = RankConfig {
            diversify: true,
            now_secs: 100,
            ..RankConfig::default()
        };
        let ranked = db.recommend_with(&candidates, &HashSet::new(), 4, cfg).unwrap();
        assert!(!ranked.iter().any(|s| s.id == 13));
        assert!(ranked.len() >= 2);
        let first_dom = candidates.iter().find(|c| c.id == ranked[0].id).unwrap().domain.as_str();
        let second_dom = candidates.iter().find(|c| c.id == ranked[1].id).unwrap().domain.as_str();
        assert_ne!(first_dom, second_dom);
    }

    #[test]
    fn reasons_exclude_stopwords_and_url_tlds() {
        let mut db = Store::open(None).unwrap();
        let a = story(1, "The new guide for using SQLite on org", "example.org");
        let b = story(2, "The new guide for using PostgreSQL on org", "other.org");
        db.save_story(&a, 10).unwrap();
        db.save_story(&b, 10).unwrap();
        db.record(1, Signal::Bookmark, 10).unwrap();
        let res = db.recommend(&[b], &HashSet::new(), 5).unwrap();
        for s in res {
            let lower = s.reason.to_ascii_lowercase();
            assert!(!lower.contains("org"));
            assert!(!lower.contains("the"));
            assert!(!lower.contains("for"));
            assert!(!lower.contains("using"));
        }
    }

    #[test]
    fn more_like_this_boosts_similar_and_sets_recurring_topic() {
        let mut db = Store::open(None).unwrap();
        let s1 = story(1, "SQLite query planner deep dive", "sqlite.org");
        let s2 = story(2, "SQLite WAL checkpoints explained", "blog.example");
        let cand = story(3, "SQLite index internals", "notes.example");
        let noise1 = story(4, "Gardening tips for spring tomatoes", "plants.example");
        let noise2 = story(5, "Sourdough bread hydration ratios", "baking.example");
        let noise3 = story(6, "Bicycle frame geometry basics", "bikes.example");
        for (idx, item) in [&s1, &s2, &cand, &noise1, &noise2, &noise3].iter().enumerate() {
            db.save_story(item, 100 + idx as i64).unwrap();
        }
        db.record(1, Signal::MoreLikeThis, 100).unwrap();
        db.record(2, Signal::Read, 101).unwrap();

        let ranked = db.recommend(&[cand, noise1], &HashSet::new(), 5).unwrap();
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].id, 3);
        assert_eq!(ranked[0].recurring_topic.as_deref(), Some("sqlite"));
        assert!(ranked[0].reason.to_ascii_lowercase().contains("liked"));
    }
}
