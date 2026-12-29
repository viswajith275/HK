use super::*;

pub(crate) fn render_comment_node(
    comment: &Item,
    story_author: &str,
    depth: usize,
    state: &State,
    p: &Palette,
) -> El {
    let is_op = !story_author.is_empty() && comment.by == story_author;
    let c_accent = if is_op {
        p.op_color()
    } else {
        p.comment_role_color(depth)
    };
    let author_ink = if is_op {
        c_accent
    } else {
        p.mix(p.text, c_accent, 0.55)
    };
    let is_collapsed = state.collapsed_comments.contains(&comment.id);
    let is_expanded = state.expanded_replies.contains(&comment.id);
    let is_loading_rep = state.loading_replies.contains(&comment.id);
    let comment_ago = hn::relative_time(comment.time, state.now_secs);
    let c_bg = if is_op {
        p.mix(p.surface2, c_accent, if p.dark { 0.11 } else { 0.08 })
    } else {
        p.mix(p.surface2, c_accent, if depth == 0 { 0.06 } else { 0.05 })
    };

    let c_upvoted = state.upvoted_ids.contains(&comment.id);
    let c_voting = state.voting_ids.contains(&comment.id);
    let is_replying = state.replying_to == Some(comment.id);
    let mut header = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(el().size(6.0, 6.0).radius(3.0).fill(c_accent))
        .child(text(comment.by.as_str()).font(TYPE_META).color(author_ink));
    if is_op {
        let op_ink = if p.dark { p.canvas } else { p.surface2 };
        header = header.child(
            p.float_shadow(
                el().px(6.0)
                    .py(1.5)
                    .radius(5.0)
                    .fill(c_accent)
                    .child(text("OP").font(TextStyle::new(9.5, 800.0)).color(op_ink)),
                1,
                Some(c_accent),
            ),
        );
    }
    header = header
        .child(text(comment_ago).font(TYPE_META).color(p.subtle))
        .child(spacer())
        .child(upvote_chip(
            format!("vote-comment-{}", comment.id),
            "▲".to_owned(),
            c_upvoted,
            c_voting,
            p,
            {
                let cid = comment.id;
                move |state| state.toggle_upvote(cid)
            },
        ))
        .child(
            el().key(format!("collapse-{}", comment.id))
                .role("button")
                .label(if is_collapsed {
                    "Expand comment"
                } else {
                    "Collapse comment"
                })
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(20.0, 20.0)
                .radius(5.0)
                .hover_fill(p.surface3)
                .center()
                .on_press({
                    let cid = comment.id;
                    move |state: &mut State| state.toggle_collapse_comment(cid)
                })
                .child(
                    text(if is_collapsed { "+" } else { "−" })
                        .font(TYPE_META)
                        .color(p.subtle),
                ),
        );

    let mut inner = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(10.0)
        .gap(6.0)
        .child(header);

    let d_font = state.settings.font_scale.delta();
    let body_font = TextStyle::new(13.5 + d_font, 400.0).lh(21.5 + d_font * 1.4);
    if !is_collapsed {
        let body = comment
            .text
            .as_deref()
            .map(hn::plain_text)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "[comment unavailable]".to_owned());
        inner = inner.child(
            text(body)
                .font(body_font)
                .color(p.text)
                .wrap_anywhere()
                .selectable(true)
                .w_full(),
        );

        let mut action_row = row().w_full().gap(8.0).items_center();
        if depth < MAX_REPLY_DEPTH && !comment.kids.is_empty() {
            let count = comment.kids.len();
            let toggle_label = if is_expanded {
                format!(
                    "▾ Hide {count} {}",
                    if count == 1 { "reply" } else { "replies" }
                )
            } else {
                format!("▸ {count} {}", if count == 1 { "reply" } else { "replies" })
            };
            let toggle_bg = p.mix(p.surface3, c_accent, if p.dark { 0.14 } else { 0.10 });
            action_row = action_row.child(
                p.float_shadow(
                    row()
                        .key(format!("replies-toggle-{}", comment.id))
                        .role("button")
                        .label(toggle_label.clone())
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .h(24.0)
                        .px(9.0)
                        .items_center()
                        .radius(7.0)
                        .fill(toggle_bg)
                        .hover_fill(p.hover_surface(toggle_bg, Some(c_accent)))
                        .press_fill(p.press_surface(toggle_bg, Some(c_accent)))
                        .on_press({
                            let cid = comment.id;
                            let kids = comment.kids.clone();
                            move |state: &mut State| state.toggle_replies(cid, kids.clone())
                        })
                        .child(text(toggle_label).font(TYPE_META).color(c_accent)),
                    1,
                    None,
                ),
            );
        }
        if depth < MAX_REPLY_DEPTH {
            let reply_bg = if is_replying { p.accent_bg } else { p.surface3 };
            action_row = action_row.child(
                p.float_shadow(
                    row()
                        .key(format!("reply-btn-{}", comment.id))
                        .role("button")
                        .label("Reply")
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .h(24.0)
                        .px(9.0)
                        .items_center()
                        .radius(7.0)
                        .fill(reply_bg)
                        .hover_fill(p.hover_surface(reply_bg, is_replying.then_some(p.accent)))
                        .press_fill(p.press_surface(reply_bg, is_replying.then_some(p.accent)))
                        .on_press({
                            let cid = comment.id;
                            move |state: &mut State| state.open_reply_box(cid)
                        })
                        .child(
                            text(if is_replying { "Cancel" } else { "Reply" })
                                .font(TYPE_META)
                                .color(if is_replying { p.accent } else { p.muted }),
                        ),
                    1,
                    None,
                ),
            );
        }
        if is_loading_rep {
            action_row = action_row.child(spinner(12.0, c_accent));
        }
        if depth < MAX_REPLY_DEPTH {
            inner = inner.child(action_row);
        }

        if is_replying {
            let mut reply_box = col()
                .key(format!("reply-box-{}", comment.id))
                .w_full()
                .pt(4.0)
                .gap(6.0)
                .child(form_field(
                    "reply-draft",
                    "Write a reply…",
                    &state.reply_draft,
                    true,
                    p,
                    |s| &mut s.reply_draft,
                    |_, _| {},
                ));
            if let Some(err) = &state.reply_error {
                reply_box =
                    reply_box.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap());
            }
            let cid = comment.id;
            let mut send_row = row().gap(8.0).items_center().child(pill_button(
                "send-reply",
                if state.reply_busy {
                    "Sending…"
                } else {
                    "Send reply"
                },
                true,
                Some(c_accent),
                p,
                move |s, _| s.post_reply(cid),
            ));
            if state.reply_busy {
                send_row = send_row.child(spinner(12.0, c_accent));
            }
            inner = inner.child(
                reply_box
                    .child(send_row)
                    .transition(
                        Transition::offset(0.0, -8.0)
                            .combined(Transition::opacity())
                            .springs(motion::pair::SNAP),
                    )
                    .enter_in_instant(),
            );
        }
    }

    let card = p
        .float_shadow(
            row()
                .key(format!("comment-{}", comment.id))
                .w_full()
                .radius(12.0)
                .clip_rounded(12.0)
                .fill(c_bg)
                .child(
                    el().w(if is_op { 3.5 } else { 2.5 })
                        .h_full()
                        .fill(if is_op {
                            c_accent
                        } else {
                            p.tint(c_accent, 0.72)
                        }),
                )
                .child(inner),
            2,
            is_op.then_some(c_accent),
        )
        .transition(
            Transition::offset(0.0, 8.0)
                .combined(Transition::opacity())
                .springs(motion::pair::SNAP),
        )
        .enter_in_instant();

    if is_collapsed || !is_expanded || depth >= MAX_REPLY_DEPTH {
        return card;
    }

    let mut thread = col().w_full().gap(8.0).child(card);
    if is_loading_rep {
        thread = thread.child(
            row()
                .key(format!("replies-loading-{}", comment.id))
                .w_full()
                .pl(12.0)
                .gap(10.0)
                .child(
                    el().w(1.5)
                        .h_full()
                        .radius(0.75)
                        .fill(p.tint(c_accent, 0.50)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .child(comment_skeletons(1, p)),
                )
                .transition(Transition::opacity().springs(motion::pair::SNAP)),
        );
    } else if let Some(children) = state.replies.get(&comment.id)
        && !children.is_empty()
    {
        let child_list = children.iter().fold(
            col().grow(1.0).shrink().min_w(0.0).gap(8.0),
            |col_el, rep| col_el.child(render_comment_node(rep, story_author, depth + 1, state, p)),
        );
        thread = thread.child(
            row()
                .key(format!("replies-of-{}", comment.id))
                .w_full()
                .pl(12.0)
                .gap(10.0)
                .child(
                    el().w(1.5)
                        .h_full()
                        .radius(0.75)
                        .fill(p.tint(c_accent, 0.50)),
                )
                .child(child_list)
                .transition(
                    Transition::offset(0.0, -8.0)
                        .combined(Transition::opacity())
                        .springs(motion::pair::SETTLE),
                )
                .enter_in_instant(),
        );
    }
    thread
}

pub(crate) fn view_side_panel(state: &State, compact: bool, panel_w: f32, p: &Palette) -> El {
    let Some(story) = state.selected_story() else {
        return el();
    };
    let saved = state.bookmarks.contains(&story.id);
    let copied = state.copied_story_id == Some(story.id);
    let meta = state.cards.get(&story.id);
    let fav = state.favicons.get(story.domain());
    let accent = p.post_color(story.domain(), meta);
    let ago = hn::relative_time(story.time, state.now_secs);
    let upvoted = state.upvoted_ids.contains(&story.id);
    let voting = state.voting_ids.contains(&story.id);
    let shown_score = story.score.saturating_add(u32::from(upvoted));
    let byline = if ago.is_empty() {
        format!(
            "{shown_score} points · by {} · {} comments",
            story.by, story.descendants
        )
    } else {
        format!(
            "{shown_score} points · by {} · {} comments · {ago}",
            story.by, story.descendants
        )
    };

    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, accent, if p.dark { 0.06 } else { 0.04 }))
            .child(avatar_el(story.domain(), fav, accent, 18.0, 4.0, p))
            .child(
                text(story.domain())
                    .font(TYPE_LABEL)
                    .color(accent)
                    .truncate()
                    .shrink(),
            )
            .child(spacer())
            .child(pill_button(
                "close-panel",
                "×",
                false,
                None,
                p,
                |state, _tx| {
                    state.close_panel();
                },
            )),
        1,
        None,
    );

    let mut actions = row().w_full().gap(6.0).flex_wrap().child(pill_button(
        "panel-vote-story",
        &if voting {
            "Voting…".to_owned()
        } else {
            format!("▲ {shown_score}")
        },
        upvoted,
        Some(p.ramps[5]),
        p,
        {
            let id = story.id;
            move |state, _| state.toggle_upvote(id)
        },
    ));
    if story.external_url().is_some() {
        actions = actions.child(pill_button(
            "open-article",
            "Open ↗",
            true,
            Some(accent),
            p,
            |state, tx| state.open_external(tx, true),
        ));
    }
    actions = actions
        .child(pill_button(
            "open-hn",
            "HN ↗",
            story.external_url().is_none(),
            Some(accent),
            p,
            |state, tx| state.open_external(tx, false),
        ))
        .child(pill_button(
            "copy-link",
            if copied { "Copied ✓" } else { "Copy" },
            false,
            Some(accent),
            p,
            |state, tx| state.copy_current_link(tx),
        ))
        .child(pill_button(
            "toggle-bookmark",
            if saved { "Saved ✓" } else { "Save" },
            false,
            Some(accent),
            p,
            |state, tx| {
                tx.instant();
                state.toggle_bookmark();
            },
        ));
    if state.settings.recommendations_enabled {
        let sid = story.id;
        let liked = state.more_like_ids.contains(&sid);
        actions = actions.child(pill_button(
            "panel-rec-more",
            if liked {
                "More like this ✓"
            } else {
                "More like this"
            },
            liked,
            Some(accent),
            p,
            move |state, tx| {
                tx.instant();
                state.toggle_more_like_this(sid);
            },
        ));
    }
    if state.mode == Mode::ForYou {
        let sid = story.id;
        actions = actions
            .child(pill_button(
                "panel-rec-less",
                "Less like this",
                false,
                Some(p.danger),
                p,
                move |state, tx| {
                    tx.instant();
                    state.hide_recommendation_item(sid, hk::recommend::Signal::LessLikeThis);
                },
            ))
            .child(pill_button(
                "panel-rec-dismiss",
                "Not interested",
                false,
                Some(p.danger),
                p,
                move |state, tx| {
                    tx.instant();
                    state.hide_recommendation_item(sid, hk::recommend::Signal::Dismiss);
                },
            ));
    }

    let has_good_thumb = meta
        .and_then(|m| m.image.as_ref())
        .and_then(MediaSlot::pixels)
        .is_some_and(is_good_thumbnail);
    let mut article = col().w_full().gap(if compact { 12.0 } else { 14.0 });
    if has_good_thumb || (meta.is_none() && story.external_url().is_some()) {
        article = article.child(
            thumbnail_el(
                story,
                meta,
                fav,
                accent,
                if compact { 160.0 } else { 208.0 },
                10.0,
                false,
                p,
            )
            .key("panel-thumb"),
        );
    }
    article = article
        .child(
            text(story.title.as_str())
                .font(if compact {
                    TYPE_TITLE_COMPACT
                } else {
                    TYPE_TITLE
                })
                .color(p.text)
                .wrap()
                .selectable(true)
                .w_full(),
        )
        .child(text(byline).font(TYPE_META).color(p.muted).wrap().w_full())
        .child(actions);

    if state.mode == Mode::ForYou
        && let Some(why) = state
            .recommendation_details
            .get(&story.id)
            .or_else(|| state.recommendation_reasons.get(&story.id))
    {
        article = article.child(
            p.float_shadow(
                col()
                    .key("why-for-you")
                    .w_full()
                    .padding(12.0)
                    .gap(4.0)
                    .radius(11.0)
                    .fill(p.mix(p.surface2, accent, if p.dark { 0.08 } else { 0.06 }))
                    .child(text("WHY FOR YOU").font(TYPE_SECTION).color(accent))
                    .child(
                        text(why.as_str())
                            .font(TYPE_META)
                            .color(p.text)
                            .wrap()
                            .w_full(),
                    ),
                1,
                None,
            ),
        );
    }

    if let Some(summary) = meta.and_then(|m| m.summary.as_deref()) {
        let source = meta
            .and_then(|m| m.summary_source.as_deref())
            .unwrap_or("excerpt");
        let is_model = hn::is_model_summary_source(source);
        article = article.child(
            p.float_shadow(
                col()
                    .key("summary-card")
                    .w_full()
                    .padding(14.0)
                    .gap(6.0)
                    .radius(12.0)
                    .fill(p.mix(p.surface2, accent, 0.07))
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .items_center()
                            .child(text("SUMMARY").font(TYPE_SECTION).color(accent))
                            .child(spacer())
                            .child(
                                text(source)
                                    .font(TYPE_META)
                                    .color(p.subtle)
                                    .truncate()
                                    .shrink(),
                            )
                            .child(
                                if state.settings.use_local_model
                                    && source != "post"
                                    && story.external_url().is_some()
                                {
                                    pill_button(
                                        "summarize-local",
                                        if is_model { "Refresh" } else { "Summarize" },
                                        false,
                                        Some(accent),
                                        p,
                                        move |s, _| {
                                            if let Some(st) = s.selected_story().cloned() {
                                                if is_model {
                                                    s.refresh_summary_for_story(&st);
                                                } else {
                                                    s.upgrade_summary_for_story(&st);
                                                }
                                            }
                                        },
                                    )
                                } else {
                                    el()
                                },
                            ),
                    )
                    .child(
                        text(summary)
                            .font(TYPE_BODY)
                            .color(p.text)
                            .wrap_anywhere()
                            .selectable(true)
                            .w_full(),
                    ),
                2,
                None,
            ),
        );
    } else if (state.loading_preview || meta.is_none()) && story.external_url().is_some() {
        article = article.child(
            p.float_shadow(
                col()
                    .key("summary-skel")
                    .w_full()
                    .padding(14.0)
                    .gap(8.0)
                    .radius(12.0)
                    .fill(p.surface2)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .child(text("SUMMARY").font(TYPE_SECTION).color(p.subtle))
                            .child(spacer())
                            .child(spinner(12.0, accent)),
                    )
                    .child(skeleton_bar(None, 11.0, 4.0, 0.0, p))
                    .child(skeleton_bar(Some(0.72), 11.0, 4.0, 0.1, p)),
                2,
                None,
            ),
        );
    }

    let post_shell = || {
        p.float_shadow(
            col()
                .key("post-body")
                .w_full()
                .padding(14.0)
                .gap(6.0)
                .radius(12.0)
                .fill(p.surface2)
                .child(text("FULL POST").font(TYPE_SECTION).color(p.subtle)),
            2,
            None,
        )
    };
    let self_text = story.text.as_deref().map(hn::plain_text);
    let external_body = meta
        .and_then(|m| m.body.as_deref())
        .filter(|body| !body.trim().is_empty());
    if let Some(decoded) = self_text.as_deref() {
        let message = if decoded.is_empty() {
            "This post has no text.".to_owned()
        } else {
            decoded.to_owned()
        };
        article = article.child(
            post_shell().child(
                text(message)
                    .font(TYPE_BODY)
                    .color(if decoded.is_empty() { p.muted } else { p.text })
                    .wrap_anywhere()
                    .selectable(true)
                    .w_full(),
            ),
        );
    } else if let Some(body) = external_body {
        article = article.child(
            post_shell().child(
                text(body)
                    .font(TYPE_BODY)
                    .color(p.text)
                    .wrap_anywhere()
                    .selectable(true)
                    .w_full(),
            ),
        );
    } else if story.external_url().is_some() {
        if state.loading_preview || meta.is_none() {
            article = article.child(
                post_shell()
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .child(
                                text("Fetching article text…")
                                    .font(TYPE_META)
                                    .color(p.subtle),
                            )
                            .child(spacer())
                            .child(spinner(12.0, accent)),
                    )
                    .child(skeleton_bar(None, 11.0, 4.0, 0.15, p))
                    .child(skeleton_bar(Some(0.84), 11.0, 4.0, 0.25, p))
                    .child(skeleton_bar(Some(0.6), 11.0, 4.0, 0.35, p)),
            );
        } else {
            let server_error = meta.is_some_and(|m| m.fetch_failed);
            let message = if server_error {
                "Full article text unavailable — the page request failed."
            } else {
                "No article text found in the page. Open the original to read it."
            };
            article = article.child(
                post_shell()
                    .child(text(message).font(TYPE_META).color(p.muted).wrap().w_full())
                    .child(pill_button(
                        "open-post-article",
                        "Open original ↗",
                        false,
                        Some(accent),
                        p,
                        |state, tx| state.open_external(tx, true),
                    )),
            );
        }
    } else {
        article = article.child(
            post_shell().child(
                text("This post has no text.")
                    .font(TYPE_BODY)
                    .color(p.muted)
                    .w_full(),
            ),
        );
    }

    let mut discussion_header = row()
        .key("discussion-header")
        .w_full()
        .pt(6.0)
        .items_center()
        .gap(8.0)
        .child(text("DISCUSSION").font(TYPE_SECTION).color(p.subtle))
        .child(spacer());
    if state.loading_comments {
        discussion_header = discussion_header
            .child(spinner(13.0, accent))
            .child(text("Loading…").font(TYPE_META).color(p.subtle));
    } else if !state.comments.is_empty() {
        let total = state.comment_ids.len().max(state.comments.len());
        let label = if total > state.comments.len() {
            format!("{} of {total}", state.comments.len())
        } else {
            format!("{} top-level", state.comments.len())
        };
        discussion_header = discussion_header.child(text(label).font(TYPE_META).color(p.subtle));
    }

    article = article.child(discussion_header);

    if let Some(tldr) = state.discussion_tldr.as_deref() {
        article = article.child(
            p.float_shadow(
                col()
                    .key("discussion-tldr")
                    .w_full()
                    .padding(12.0)
                    .gap(4.0)
                    .radius(11.0)
                    .fill(p.mix(p.surface2, accent, if p.dark { 0.07 } else { 0.05 }))
                    .child(text("TL;DR").font(TYPE_SECTION).color(accent))
                    .child(
                        text(tldr)
                            .font(TYPE_BODY)
                            .color(p.text)
                            .wrap_anywhere()
                            .selectable(true)
                            .w_full(),
                    ),
                1,
                None,
            ),
        );
    }

    if state.session.is_some() {
        let mut composer = col()
            .key("comment-composer")
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(p.surface2)
            .child(form_field(
                "comment-draft",
                "Write a comment…",
                &state.comment_draft,
                true,
                p,
                |s| &mut s.comment_draft,
                |_, _| {},
            ));
        if let Some(err) = &state.comment_error {
            composer = composer.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap());
        }
        if let Some(msg) = &state.comment_status {
            composer = composer.child(text(msg.as_str()).font(TYPE_META).color(p.ramps[3]).wrap());
        }
        let mut post_row = row().w_full().gap(8.0).items_center().child(pill_button(
            "post-comment",
            if state.comment_busy {
                "Posting…"
            } else {
                "Post comment"
            },
            true,
            Some(accent),
            p,
            |s, _| s.post_top_comment(),
        ));
        if state.comment_busy {
            post_row = post_row.child(spinner(12.0, accent));
        }
        article = article.child(p.float_shadow(composer.child(post_row), 2, None));
    } else {
        article = article.child(pill_button(
            "signin-to-comment",
            "Sign in to comment or upvote",
            false,
            Some(p.ramps[5]),
            p,
            |s, tx| {
                tx.instant();
                s.open_login(Some("Sign in to comment or upvote."));
            },
        ));
    }

    if let Some(error) = &state.comments_error {
        article = article.child(
            p.float_shadow(
                col()
                    .key("comments-error")
                    .w_full()
                    .padding(14.0)
                    .gap(8.0)
                    .radius(12.0)
                    .fill(p.surface2)
                    .child(
                        text(format!("Could not load comments: {error}"))
                            .font(TYPE_LABEL)
                            .color(p.danger)
                            .wrap_anywhere()
                            .w_full(),
                    )
                    .child(pill_button(
                        "retry-comments",
                        "Retry",
                        false,
                        None,
                        p,
                        |state, tx| {
                            tx.instant();
                            if let Some(id) = state.selected_story().map(|s| s.id) {
                                state.load_comments(id, true);
                            }
                        },
                    )),
                2,
                Some(p.danger),
            ),
        );
    } else if state.comments.is_empty() {
        if state.loading_comments {
            article = article.child(comment_skeletons(3, p).key("comments-skel"));
        } else {
            let msg = if story.descendants == 0 {
                "No comments yet."
            } else {
                "No top-level comments available."
            };
            article = article.child(
                col()
                    .key("comments-empty")
                    .w_full()
                    .child(text(msg).font(TYPE_BODY).color(p.subtle).wrap().w_full()),
            );
        }
    } else {
        let mut comments = state.comments.iter().fold(
            col().key("comments-list").w_full().gap(12.0),
            |list, comment| list.child(render_comment_node(comment, &story.by, 0, state, p)),
        );
        if state.loading_comments {
            comments = comments.child(comment_skeletons(2, p));
        } else if state.has_more_comments() {
            let remaining = state.comment_ids.len() - state.comments_offset;
            let label = format!("Load more ({remaining} left)");
            comments = comments.child(pill_button(
                "load-more-comments",
                &label,
                false,
                None,
                p,
                |state, _| {
                    state.load_more_comments();
                },
            ));
        }
        article = article.child(comments);
    }

    p.float_shadow(
        col()
            .key("reader-panel")
            .w(panel_w)
            .h_full()
            .min_h(0.0)
            .radius(16.0)
            .fill(p.surface1)
            .child(topbar)
            .child(
                col()
                    .key("reader")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .on_scroll_tail_gap_if(200.0, |state: &mut State, far| {
                        if !far {
                            state.load_more_comments()
                        } else {
                            false
                        }
                    })
                    .child(
                        col()
                            .w_full()
                            .padding(if compact { 14.0 } else { 18.0 })
                            .pb(28.0)
                            .child(article),
                    ),
            ),
        3,
        None,
    )
}
