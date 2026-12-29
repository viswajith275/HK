use super::*;

impl State {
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
                        body: None,
                        fetch_failed: false,
                        done: true,
                    },
                );
                continue;
            };
            self.requested_cards.insert(story.id);
            self.hydrate_card_summary(story.id);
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
        let forced = self.forced_summary_ids.remove(&story_id);
        let preferred = self.settings.local_model.clone();
        let prev_model = prev.as_ref().and_then(|meta| {
            let summary = meta.summary.as_deref()?;
            let source = meta.summary_source.as_deref()?;
            (!summary.trim().is_empty()
                && hn::is_current_model_summary(source, preferred.as_deref()))
            .then(|| (summary.to_owned(), source.to_owned()))
        });
        let stored_model = self.current_model_summary(story_id);
        let incoming_summary = preview.summary.filter(|summary| !summary.trim().is_empty());
        let incoming_source = preview.summary_source;
        let incoming_is_model = incoming_summary.is_some()
            && incoming_source
                .as_deref()
                .is_some_and(hn::is_model_summary_source);
        let kept_model = if forced || incoming_is_model {
            None
        } else {
            prev_model.or(stored_model)
        };
        let (summary, summary_source) = if let Some((summary, source)) = kept_model {
            (Some(summary), Some(source))
        } else if let Some(summary) = incoming_summary {
            (Some(summary), incoming_source)
        } else if let Some(meta) = prev.as_ref()
            && let Some(summary) = meta.summary.clone()
        {
            (Some(summary), meta.summary_source.clone())
        } else {
            (None, None)
        };
        if let Some(summary) = summary.as_deref() {
            let source = summary_source.as_deref().unwrap_or("");
            if self.stored_summary(story_id).as_ref().is_none_or(
                |(stored_summary, stored_source)| {
                    stored_summary != summary || stored_source != source
                },
            ) {
                self.update_recommendation_summary_with_source(story_id, summary, source);
            }
        }
        let existing_img = prev.as_ref().and_then(|m| m.image.as_ref()).map(|m| {
            let MediaSlot::Decoded(i) = m;
            MediaSlot::Decoded(i.clone())
        });
        let existing_sampled = prev.as_ref().is_some_and(|m| m.accent_sampled);
        let existing_accent = prev.as_ref().and_then(|m| m.accent);
        let existing_body = prev.and_then(|m| m.body);
        let fetch_failed =
            preview.fetch_failed && preview.body.is_none() && existing_body.is_none();
        self.cards.insert(
            story_id,
            CardMeta {
                image: image.or(existing_img),
                accent: sampled_accent.or(existing_accent),
                accent_sampled: accent_sampled || existing_sampled,
                summary,
                summary_source,
                body: preview.body.or(existing_body),
                fetch_failed,
                done: true,
            },
        );
    }

    pub fn upgrade_summary_for_story(&mut self, story: &Item) {
        self.request_story_summary(story, false);
    }

    pub fn refresh_summary_for_story(&mut self, story: &Item) {
        self.request_story_summary(story, true);
    }

    fn request_story_summary(&mut self, story: &Item, force: bool) {
        let Some(url) = story.external_url().map(str::to_owned) else {
            self.loading_preview = false;
            return;
        };
        let use_local = self.settings.use_local_model;
        if force && !use_local {
            self.loading_preview = false;
            return;
        }
        self.hydrate_card_summary(story.id);
        let preferred = self.settings.local_model.clone();
        let already_model = self.cards.get(&story.id).is_some_and(|meta| {
            meta.summary
                .as_deref()
                .is_some_and(|summary| !summary.trim().is_empty())
                && meta.summary_source.as_deref().is_some_and(|source| {
                    hn::is_current_model_summary(source, preferred.as_deref())
                })
        });
        if already_model && !force {
            self.loading_preview = false;
            return;
        }
        let Ok(client) = &self.client else {
            self.loading_preview = false;
            return;
        };
        let client = client.clone();
        let title = story.title.clone();
        if force {
            self.forced_summary_ids.insert(story.id);
        }
        self.loading_preview = !self.cards.get(&story.id).is_some_and(|m| m.done) || force;
        self.preview_req.request(story.id, move |id| PreviewLoaded {
            story_id: id,
            preview: client.fetch_article_preview_with_force(
                &url,
                &title,
                use_local,
                preferred.as_deref(),
                force,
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
}
