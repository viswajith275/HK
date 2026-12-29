use super::features::*;
use super::*;

pub struct Store {
    pub(super) db: Connection,
    embedder: Arc<dyn Embedder>,
}

impl Store {
    pub fn open(path: Option<&Path>) -> rusqlite::Result<Self> {
        Self::open_with_embedder(path, Arc::new(crate::embed::BlinkEmbedder))
    }

    pub fn open_with_embedder(
        path: Option<&Path>,
        embedder: Arc<dyn Embedder>,
    ) -> rusqlite::Result<Self> {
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
        if version > 5 {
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
                    summary_source TEXT NOT NULL DEFAULT '',
                    discussion TEXT NOT NULL DEFAULT '',
                    score INTEGER NOT NULL DEFAULT 0,
                    descendants INTEGER NOT NULL DEFAULT 0,
                    story_time INTEGER,
                    embedding BLOB
                );
                CREATE TABLE signals(
                    id INTEGER NOT NULL,
                    kind TEXT NOT NULL,
                    at INTEGER NOT NULL,
                    PRIMARY KEY(id, kind)
                );
                CREATE INDEX signals_kind ON signals(kind);
                CREATE TABLE rec_meta(
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                PRAGMA user_version=5;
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
            if version < 4 {
                db.execute_batch(
                    "BEGIN;
                    ALTER TABLE stories ADD COLUMN embedding BLOB;
                    CREATE TABLE IF NOT EXISTS rec_meta(
                        key TEXT PRIMARY KEY,
                        value TEXT NOT NULL
                    );
                    PRAGMA user_version=4;
                    COMMIT;",
                )?;
            }
            if version < 5 {
                db.execute_batch(
                    "BEGIN;
                    ALTER TABLE stories ADD COLUMN summary_source TEXT NOT NULL DEFAULT '';
                    PRAGMA user_version=5;
                    COMMIT;",
                )?;
            }
        }
        let mut store = Self { db, embedder };
        store.sync_embedding_fingerprint()?;
        Ok(store)
    }

    fn sync_embedding_fingerprint(&mut self) -> rusqlite::Result<()> {
        let fingerprint = self.embedder.fingerprint().to_owned();
        let stored: Option<String> = self
            .db
            .query_row(
                "SELECT value FROM rec_meta WHERE key='embedding_model'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if stored.as_deref() != Some(fingerprint.as_str()) {
            self.db.execute("UPDATE stories SET embedding = NULL", [])?;
            self.db.execute(
                "INSERT INTO rec_meta(key, value) VALUES('embedding_model', ?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![fingerprint],
            )?;
        }
        Ok(())
    }

    pub fn save_story(&mut self, story: &StoryText, now: i64) -> rusqlite::Result<()> {
        let embedding = embed_story(self.embedder.as_ref(), story);
        upsert_story_row(&self.db, story, None, embedding.as_deref(), now)?;
        self.prune(now)
    }

    pub fn save_item(&mut self, item: &crate::hn::Item, now: i64) -> rusqlite::Result<()> {
        let story = StoryText::from_item(item);
        let embedding = embed_story(self.embedder.as_ref(), &story);
        let json = serde_json::to_string(item)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        upsert_story_row(&self.db, &story, Some(&json), embedding.as_deref(), now)?;
        self.prune(now)
    }

    pub fn save_items(&mut self, items: &[crate::hn::Item], now: i64) -> rusqlite::Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let embedder = Arc::clone(&self.embedder);
        let tx = self.db.transaction()?;
        for item in items {
            let story = StoryText::from_item(item);
            let embedding = embed_story(embedder.as_ref(), &story);
            let json = serde_json::to_string(item)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            upsert_story_row(&tx, &story, Some(&json), embedding.as_deref(), now)?;
        }
        prune_stories(&tx, now)?;
        tx.commit()
    }

    pub fn summary(&self, id: u64) -> rusqlite::Result<Option<(String, String)>> {
        let row: Option<(String, String)> = self
            .db
            .query_row(
                "SELECT summary, summary_source FROM stories WHERE id=?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        Ok(row.filter(|(summary, _)| !summary.trim().is_empty()))
    }

    pub fn update_summary(&mut self, id: u64, summary: &str, now: i64) -> rusqlite::Result<()> {
        self.update_summary_with_source(id, summary, "", now)
    }

    pub fn update_summary_with_source(
        &mut self,
        id: u64,
        summary: &str,
        source: &str,
        now: i64,
    ) -> rusqlite::Result<()> {
        let trimmed: String = summary.trim().chars().take(MAX_SUMMARY_CHARS).collect();
        if trimmed.is_empty() {
            return Ok(());
        }
        let source = source.trim();
        self.db.execute(
            "UPDATE stories SET summary=?2, summary_source=?3, updated=MAX(updated, ?4)
             WHERE id=?1 AND (summary != ?2 OR summary_source != ?3)",
            params![id, trimmed, source, now],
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
            .query_row(
                "SELECT discussion FROM stories WHERE id=?1",
                params![id],
                |r| r.get(0),
            )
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
        let mut stmt = self.db.prepare("SELECT id FROM signals WHERE kind=?1")?;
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
        let mut story_map: HashMap<u64, StoryText> =
            stored_rows.into_iter().map(|s| (s.id, s)).collect();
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

        let mut stmt = self.db.prepare("SELECT id, kind, at FROM signals")?;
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
                "read" if cfg.use_reads => {
                    pos_signals.push((*id, 0.5 * read_scale * decay, "read"))
                }
                "less" => neg_signals.push((*id, 1.8 * decay)),
                "dismiss" => neg_signals.push((*id, 0.65 * decay)),
                _ => {}
            }
        }
        if pos_signals.is_empty() {
            return Ok(Vec::new());
        }

        let mut raw_features =
            HashMap::<u64, HashMap<String, (f32, String)>>::with_capacity(story_map.len());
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

        let mut embeddings = self.stored_embeddings()?;
        for (id, story) in &story_map {
            if !embeddings.contains_key(id)
                && let Some(blob) = embed_story(self.embedder.as_ref(), story)
                && let Some(vector) = blob_to_embedding(&blob)
            {
                embeddings.insert(*id, vector);
            }
        }
        let dense_profile = if !embeddings.is_empty() {
            dense_centroid(&embeddings, &pos_weighted).and_then(|mut pos| {
                if let Some(neg) = dense_centroid(&embeddings, &neg_signals) {
                    for (p, n) in pos.iter_mut().zip(&neg) {
                        *p -= NEGATIVE_BETA * n;
                    }
                }
                let norm = pos.iter().map(|v| v * v).sum::<f32>().sqrt();
                (norm > 1e-6).then(|| {
                    for value in &mut pos {
                        *value /= norm;
                    }
                    pos
                })
            })
        } else {
            None
        };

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

            let dense_sim = dense_profile
                .as_ref()
                .and_then(|profile| embeddings.get(&cand.id).map(|v| cosine_dense(profile, v)));
            let blended = dense_sim.map_or(sim, |dense| 0.5 * sim + 0.5 * dense);
            if blended < min_sim || (contribs.is_empty() && dense_sim.is_none()) {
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

            let dense_only = contribs.is_empty();
            let best_source = pos_signals
                .iter()
                .filter_map(|&(sid, weight, kind)| {
                    let sparse = vecs.get(&sid).map_or(0.0, |sv| cosine_sparse(cvec, sv)) * weight;
                    let dense = if dense_only {
                        embeddings
                            .get(&sid)
                            .zip(embeddings.get(&cand.id))
                            .map_or(0.0, |(sv, cv)| cosine_dense(cv, sv) * weight)
                    } else {
                        0.0
                    };
                    let overlap = if dense_only {
                        dense.max(sparse)
                    } else {
                        sparse
                    };
                    (overlap > 0.0).then_some((overlap, sid, kind))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .and_then(|(_, sid, kind)| {
                    let title = story_map.get(&sid).map(|s| s.title.as_str())?;
                    Some((kind, title))
                });

            let final_score = w_sim * blended.min(1.0) + w_qual * quality + w_fresh * freshness;
            contribs.sort_by(|a, b| b.0.total_cmp(&a.0));
            let (mut reason, mut detail) = format_reason(&contribs, best_source);
            if contribs.is_empty()
                && let Some((_, title)) = best_source
            {
                let similar = format!("Similar to “{}”", clip_title(title, 56));
                reason = similar.clone();
                detail = similar;
            }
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
        self.db
            .execute("DELETE FROM signals WHERE kind='read'", [])?;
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

    fn stored_embeddings(&self) -> rusqlite::Result<HashMap<u64, Vec<f32>>> {
        let mut stmt = self
            .db
            .prepare("SELECT id, embedding FROM stories WHERE embedding IS NOT NULL")?;
        let mut out = HashMap::new();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let id: u64 = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            if let Some(vector) = blob_to_embedding(&blob) {
                out.insert(id, vector);
            }
        }
        Ok(out)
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

fn embed_story(embedder: &dyn Embedder, story: &StoryText) -> Option<Vec<u8>> {
    let text = format!("{} {}", story.title, story.domain);
    let vector = embedder.embed(text.trim())?;
    (vector.len() == embed::DIM).then(|| embedding_to_blob(&vector))
}

fn embedding_to_blob(vector: &[f32]) -> Vec<u8> {
    let mut blob = Vec::with_capacity(vector.len() * 4);
    for value in vector {
        blob.extend_from_slice(&value.to_le_bytes());
    }
    blob
}

fn blob_to_embedding(blob: &[u8]) -> Option<Vec<f32>> {
    if blob.len() != embed::DIM * 4 {
        return None;
    }
    Some(
        blob.chunks_exact(4)
            .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .collect(),
    )
}

fn dense_centroid(embeddings: &HashMap<u64, Vec<f32>>, items: &[(u64, f32)]) -> Option<Vec<f32>> {
    let total_w: f32 = items
        .iter()
        .filter(|(id, _)| embeddings.contains_key(id))
        .map(|(_, weight)| *weight)
        .sum();
    if total_w <= 0.0 {
        return None;
    }
    let mut centroid = vec![0.0_f32; embed::DIM];
    for &(id, weight) in items {
        if let Some(vector) = embeddings.get(&id) {
            let scale = weight / total_w;
            for (slot, &value) in centroid.iter_mut().zip(vector) {
                *slot += value * scale;
            }
        }
    }
    Some(centroid)
}

fn upsert_story_row(
    conn: &Connection,
    story: &StoryText,
    item_json: Option<&str>,
    embedding: Option<&[u8]>,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO stories(id, title, domain, body, updated, item_json, author, kind, summary, discussion, score, descendants, story_time, embedding)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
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
            story_time = COALESCE(excluded.story_time, stories.story_time),
            embedding = COALESCE(excluded.embedding, stories.embedding)",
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
            embedding,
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
