use super::*;

impl State {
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
}
