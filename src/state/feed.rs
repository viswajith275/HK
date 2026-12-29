use super::*;

impl State {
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
        self.discussion_tldr = None;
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
}
