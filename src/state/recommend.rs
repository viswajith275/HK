use super::*;

impl State {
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
        self.update_recommendation_summary_with_source(id, summary, "");
    }

    pub fn update_recommendation_summary_with_source(
        &mut self,
        id: u64,
        summary: &str,
        source: &str,
    ) {
        if let Some(store) = self.recommendation_store.as_mut() {
            let _ = store.update_summary_with_source(id, summary, source, self.now_secs as i64);
        }
    }

    pub(super) fn stored_summary(&self, id: u64) -> Option<(String, String)> {
        self.recommendation_store
            .as_ref()?
            .summary(id)
            .ok()
            .flatten()
    }

    pub(super) fn current_model_summary(&self, id: u64) -> Option<(String, String)> {
        let (summary, source) = self.stored_summary(id)?;
        (!summary.trim().is_empty()
            && hn::is_current_model_summary(&source, self.settings.local_model.as_deref()))
        .then_some((summary, source))
    }

    pub(super) fn hydrate_card_summary(&mut self, story_id: u64) {
        let Some((summary, source)) = self.stored_summary(story_id) else {
            return;
        };
        let preferred = self.settings.local_model.clone();
        let stored_current = hn::is_current_model_summary(&source, preferred.as_deref());
        let entry = self.cards.entry(story_id).or_insert_with(|| CardMeta {
            image: None,
            accent: None,
            accent_sampled: true,
            summary: None,
            summary_source: None,
            body: None,
            fetch_failed: false,
            done: false,
        });
        let entry_current = entry
            .summary
            .as_deref()
            .is_some_and(|summary| !summary.trim().is_empty())
            && entry
                .summary_source
                .as_deref()
                .is_some_and(|source| hn::is_current_model_summary(source, preferred.as_deref()));
        if entry.summary.is_none() || (stored_current && !entry_current) {
            entry.summary = Some(summary);
            entry.summary_source = Some(source);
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
        if self.selected_story().is_some_and(|story| story.id == id) {
            self.discussion_tldr = embed::extractive_summary(&BlinkEmbedder, &text, 4);
        }
    }

    pub fn update_discussion_tldr(&mut self, story_id: u64) {
        if self
            .selected_story()
            .is_none_or(|story| story.id != story_id)
        {
            return;
        }
        let text = self
            .comments
            .iter()
            .filter_map(|comment| comment.text.as_deref())
            .map(hn::plain_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        self.discussion_tldr = (!text.trim().is_empty())
            .then(|| embed::extractive_summary(&BlinkEmbedder, &text, 4))
            .flatten();
    }
}
