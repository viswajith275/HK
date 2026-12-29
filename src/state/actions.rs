use super::*;

impl State {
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
        self.forced_summary_ids.clear();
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
