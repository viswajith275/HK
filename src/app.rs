use crate::TITLEBAR_H;
use crate::ui::*;
use hk::hn::{self, Feed, Item};
use hk::state::*;
use hk::theme::*;
use rune::tok::motion;
use rune::{
    Cx, El, Key, KeyEvent, ScrollSpec, SecretInput, Transition, Tx, col, el, row, spacer, text,
    text_input,
};
use std::sync::atomic::Ordering;

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let system_dark = cx.system_dark();
    let p = Palette::for_settings(system_dark, &state.settings);
    cx.caption_color(p.text);
    let insets = cx.chrome_insets();
    let [top, right, bottom, left] = cx.safe_area();
    let (win_w, _) = cx.window_size();
    let compact = win_w < 960.0;
    let sidebar_w = if compact { 140.0 } else { 176.0 };
    let panel_open = state.panel != PanelMode::None
        && (state.panel != PanelMode::Story || state.selected_story().is_some());
    // On narrow windows the reader takes the sidebar's place instead of squeezing the feed.
    let show_sidebar = !(panel_open && win_w < 1080.0);
    let panel_w = if !panel_open {
        0.0
    } else if win_w < 840.0 {
        318.0
    } else if win_w < 1180.0 {
        352.0
    } else if win_w < 1400.0 {
        400.0
    } else {
        440.0
    };
    let pad = if compact { 8.0 } else { 12.0 };
    let gap_count =
        (if show_sidebar { 1.0 } else { 0.0 }) + 1.0 + (if panel_open { 1.0 } else { 0.0 });
    let feed_w =
        (win_w - if show_sidebar { sidebar_w } else { 0.0 } - panel_w - pad * gap_count).max(260.0);
    let cols = if feed_w >= 860.0 {
        3
    } else if feed_w >= 540.0 {
        2
    } else {
        1
    };
    let base_thumb: f32 = if cols >= 3 {
        152.0
    } else if cols == 2 {
        162.0
    } else {
        196.0
    };
    let thumb_h = if state.settings.compact_cards {
        (base_thumb * 0.72).round()
    } else {
        base_thumb
    };

    let feeds = Feed::ALL.iter().copied().fold(
        col().w_full().gap(if compact { 1.0 } else { 2.0 }),
        |items, feed| {
            let active = state.mode == Mode::Feed(feed);
            items.child(nav_row(
                feed.label(),
                feed.label(),
                None,
                active,
                compact,
                &p,
                move |state| state.load_feed(feed, false),
            ))
        },
    );

    let mut sidebar_body = col()
        .grow(1.0)
        .w_full()
        .pt(if compact { 6.0 } else { 10.0 })
        .pb(if compact { 8.0 } else { 14.0 })
        .px(12.0)
        .gap(if compact { 6.0 } else { 18.0 })
        .child(
            row()
                .px(10.0)
                .gap(9.0)
                .items_center()
                .child(hn_logo(24.0, &p))
                .child(text("HK").font(TYPE_BRAND).color(p.text)),
        )
        .child(for_you_nav(state, compact, &p))
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("FEEDS").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(feeds),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("LIBRARY").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(nav_row(
                    "bookmarks",
                    "Bookmarks",
                    Some(state.bookmarks.len().to_string()),
                    state.mode == Mode::Bookmarks,
                    compact,
                    &p,
                    |state| state.show_bookmarks(),
                ))
                .child(nav_row(
                    "upvoted",
                    "Upvoted",
                    Some(state.upvoted_ids.len().to_string()),
                    state.mode == Mode::Upvoted,
                    compact,
                    &p,
                    |state| state.show_upvoted(),
                ))
                .child(nav_row(
                    "settings",
                    "Settings",
                    None,
                    state.panel == PanelMode::Settings,
                    compact,
                    &p,
                    |state| state.open_settings(),
                )),
        )
        .child(spacer());

    if let Some(session) = &state.session {
        sidebar_body = sidebar_body.child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("ACCOUNT").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(
                    row()
                        .px(10.0)
                        .gap(6.0)
                        .items_center()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(p.ramps[3]))
                        .child(
                            text(format!("@{}", session.username))
                                .font(TYPE_LABEL)
                                .color(p.text)
                                .truncate()
                                .shrink(),
                        ),
                )
                .child(nav_row(
                    "new-post",
                    "+ New post",
                    None,
                    state.panel == PanelMode::Submit,
                    compact,
                    &p,
                    |state| state.open_submit(),
                ))
                .child(nav_row(
                    "sign-out",
                    "Sign out",
                    None,
                    false,
                    compact,
                    &p,
                    |state| {
                        state.sign_out();
                    },
                )),
        );
    } else {
        sidebar_body = sidebar_body.child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("ACCOUNT").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(nav_row(
                    "sign-in",
                    "Sign in",
                    None,
                    state.panel == PanelMode::Login,
                    compact,
                    &p,
                    |state| state.open_login(None),
                )),
        );
    }

    if let Some(info) = &state.update_info {
        let url = info.html_url.clone();
        let label = if compact {
            format!("↑ {}", info.tag_name)
        } else {
            format!("Update {}", info.tag_name)
        };
        sidebar_body = sidebar_body.child(el().px(if compact { 6.0 } else { 8.0 }).w_full().child(
            pill_button(
                "sidebar-update",
                &label,
                true,
                Some(p.ramps[3]),
                &p,
                move |_, tx| {
                    let _ = tx.open_url(&url);
                },
            ),
        ));
    }

    let sidebar = p.float_shadow(
        col()
            .key("sidebar")
            .w(sidebar_w)
            .h_full()
            .radius(16.0)
            .fill(p.surface1)
            .child(sidebar_body),
        3,
        None,
    );

    let search = p.float_shadow(
        row()
            .grow(1.0)
            .shrink()
            .min_w(100.0)
            .max_w(280.0)
            .h(32.0)
            .px(12.0)
            .items_center()
            .radius(16.0)
            .fill(p.surface2)
            .child(
                text_input(&state.query, TYPE_LABEL)
                    .key("search")
                    .label("Search Hacker News")
                    .placeholder(
                        if compact {
                            "Search…"
                        } else {
                            "Search stories…"
                        },
                        p.subtle,
                    )
                    .single_line()
                    .color(p.text)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .on_edit(|state: &mut State| &mut state.query)
                    .on_submit(|state: &mut State, _| state.search()),
            ),
        1,
        None,
    );

    let mut feed_header_row = row()
        .key("feed-header")
        .w_full()
        .h(48.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .radius(14.0)
        .fill(p.surface1)
        .child(
            text(state.mode.title())
                .key("feed-title")
                .font(TYPE_HEADING)
                .color(p.text)
                .truncate()
                .shrink(),
        )
        .child(spacer().key("feed-spacer"))
        .child(search.key("feed-search"));
    if !compact {
        feed_header_row = feed_header_row.child(pill_button(
            "sort",
            state.sort_by.label(),
            false,
            None,
            &p,
            |state, _| state.cycle_sort(),
        ));
    }
    if state.mode == Mode::Bookmarks
        && (!state.bookmarks.is_empty() || state.recommendation_stats.bookmarks > 0)
    {
        feed_header_row = feed_header_row.child(pill_button(
            "bookmarks-clear-all",
            if state.clear_bookmarks_confirm {
                "Confirm clear?"
            } else {
                "Clear all"
            },
            state.clear_bookmarks_confirm,
            Some(p.danger),
            &p,
            |s, tx| {
                tx.instant();
                if s.clear_bookmarks_confirm {
                    s.clear_bookmarks();
                } else {
                    s.clear_bookmarks_confirm = true;
                }
            },
        ));
    }
    if state.loading_stories {
        feed_header_row = feed_header_row.child(
            spinner(14.0, p.accent).key("feed-spinner").transition(
                Transition::scale(0.6)
                    .combined(Transition::opacity())
                    .springs(motion::pair::SNAP),
            ),
        );
    }
    if !compact {
        feed_header_row = feed_header_row.child(pill_button(
            "header-new-post",
            "+ Post",
            false,
            Some(p.ramps[5]),
            &p,
            |state, tx| {
                tx.instant();
                state.open_submit();
            },
        ));
    }
    let feed_header = p.float_shadow(
        feed_header_row.child(pill_button(
            "refresh",
            "Refresh",
            false,
            None,
            &p,
            |state, _tx| {
                state.refresh();
            },
        )),
        2,
        None,
    );

    let mut feed_content = col()
        .key(format!("feed-{}", state.mode.title()))
        .w_full()
        .pt(14.0)
        .pb(28.0)
        .px(10.0)
        .gap(16.0)
        .transition(
            Transition::offset(0.0, 8.0)
                .combined(Transition::opacity())
                .springs(motion::pair::SNAP),
        )
        .enter_in_instant();
    if let Some(error) = &state.save_error {
        feed_content = feed_content.child(
            p.float_shadow(
                col()
                    .key("save-error")
                    .w_full()
                    .padding(12.0)
                    .gap(4.0)
                    .radius(12.0)
                    .fill(p.surface1)
                    .child(
                        text("Could not save local state")
                            .font(TYPE_LABEL)
                            .color(p.danger),
                    )
                    .child(
                        text(error.as_str())
                            .font(TYPE_META)
                            .color(p.muted)
                            .wrap_anywhere()
                            .w_full(),
                    ),
                1,
                Some(p.danger),
            ),
        );
    }
    if let Some(error) = &state.stories_error {
        feed_content = feed_content.child(
            p.float_shadow(
                col()
                    .key("stories-error")
                    .w_full()
                    .padding(16.0)
                    .gap(10.0)
                    .radius(14.0)
                    .fill(p.surface1)
                    .child(
                        text("Could not load stories")
                            .font(TYPE_HEADING)
                            .color(p.danger),
                    )
                    .child(
                        text(error.as_str())
                            .font(TYPE_META)
                            .color(p.muted)
                            .wrap_anywhere()
                            .w_full(),
                    )
                    .child(pill_button(
                        "retry",
                        "Retry",
                        false,
                        None,
                        &p,
                        |state, tx| {
                            tx.instant();
                            state.refresh();
                        },
                    )),
                2,
                Some(p.danger),
            ),
        );
    }

    let mut grid_rows = col()
        .key(format!("story-grid-{cols}"))
        .w_full()
        .gap(16.0)
        .transition(Transition::none())
        .instant_changes();
    let visible_stories: Vec<(usize, &Item)> = state
        .stories
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            story_visible(
                s,
                &state.mode,
                state.settings.hide_jobs,
                &state.muted_terms_edit.text,
            )
        })
        .collect();
    if state.stories.is_empty() && state.stories_error.is_none() {
        if state.loading_stories {
            let total_skel = cols * 3;
            let mut idx = 0;
            while idx < total_skel {
                let mut line = row()
                    .key(format!("skel-row-{idx}"))
                    .w_full()
                    .gap(16.0)
                    .items_start();
                for _ in 0..cols {
                    line = line.child(card_skeleton(
                        format!("story-skel-{idx}"),
                        thumb_h,
                        state.settings.show_thumbnails,
                        (idx as f32) * 0.08,
                        &p,
                    ));
                    idx += 1;
                }
                grid_rows = grid_rows.child(line);
            }
        } else {
            let stats = state.recommendation_stats;
            let pos = stats.positive_signals(state.settings.rec_use_reads);
            let empty = match state.mode {
                Mode::Bookmarks => {
                    "No saved stories yet. Bookmark any story to read it later.".to_owned()
                }
                Mode::Upvoted => "No upvoted items yet in this session.".to_owned(),
                Mode::ForYou if !state.settings.recommendations_enabled => {
                    "Local recommendations are turned off in Settings.".to_owned()
                }
                Mode::ForYou if pos == 0 => {
                    format!(
                        "No preference signals yet ({} stories indexed). Bookmark, upvote, or read a few stories to build your local For You feed.",
                        stats.stories
                    )
                }
                Mode::ForYou => {
                    format!(
                        "No strong matches yet across {} indexed stories ({pos} signals). Try setting Minimum relevance to Broad in Settings or browse more feeds.",
                        stats.stories
                    )
                }
                Mode::Search(_) => "No matching stories found.".to_owned(),
                Mode::Feed(_) => {
                    "No stories loaded. Press Refresh to fetch from Hacker News.".to_owned()
                }
            };
            let mut empty_col = col()
                .key("feed-empty")
                .w_full()
                .padding(16.0)
                .gap(10.0)
                .child(text(empty).font(TYPE_BODY).color(p.subtle).wrap().w_full());
            if state.mode == Mode::ForYou {
                empty_col = empty_col.child(pill_button(
                    "empty-for-you-settings",
                    "Recommendation settings",
                    false,
                    Some(p.accent),
                    &p,
                    |s, tx| {
                        tx.instant();
                        s.open_settings();
                    },
                ));
            }
            grid_rows = grid_rows.child(empty_col);
        }
    } else if visible_stories.is_empty() && state.stories_error.is_none() {
        grid_rows = grid_rows.child(
            el().key("feed-filtered-empty")
                .w_full()
                .padding(16.0)
                .child(
                    text("All loaded stories are hidden by your active filters in Settings.")
                        .font(TYPE_BODY)
                        .color(p.subtle)
                        .wrap()
                        .w_full(),
                ),
        );
    } else {
        let has_spotlight =
            matches!(state.mode, Mode::Feed(Feed::Top) | Mode::ForYou) && visible_stories.len() > 1;
        if has_spotlight {
            let &(orig_idx, story) = &visible_stories[0];
            grid_rows = grid_rows.child(spotlight_card(orig_idx, story, state, &p));
        }
        let start = usize::from(has_spotlight);
        let mut idx = start;
        while idx < visible_stories.len() {
            let mut line = row()
                .key(format!("feed-row-{idx}"))
                .w_full()
                .gap(16.0)
                .items_start();
            for col_i in 0..cols {
                if let Some(&(orig_idx, story)) = visible_stories.get(idx + col_i) {
                    line = line.child(story_card(orig_idx, story, thumb_h, state, &p));
                } else {
                    line = line.child(
                        el().key(format!("feed-pad-{idx}-{col_i}"))
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0),
                    );
                }
            }
            grid_rows = grid_rows.child(line);
            idx += cols;
        }
        if state.loading_stories {
            let mut skel_row = row()
                .key("feed-more-skel-row")
                .w_full()
                .gap(16.0)
                .items_start();
            for col_i in 0..cols {
                skel_row = skel_row.child(card_skeleton(
                    format!("more-skel-{col_i}"),
                    thumb_h,
                    state.settings.show_thumbnails,
                    col_i as f32 * 0.1,
                    &p,
                ));
            }
            grid_rows = grid_rows.child(skel_row);
        } else if state.has_more_stories() {
            let remaining = state.story_ids.len() - state.stories_offset;
            let label = format!("Load more ({remaining} left)");
            grid_rows = grid_rows.child(
                el().key("feed-load-more-wrap")
                    .w_full()
                    .pt(4.0)
                    .center()
                    .child(pill_button(
                        "load-more-stories",
                        &label,
                        false,
                        None,
                        &p,
                        |state, _| {
                            state.load_more_stories();
                        },
                    )),
            );
        }
    }
    feed_content = feed_content.child(grid_rows);

    let feed_pane = col()
        .key("feed-pane")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .gap(pad)
        .hold_landing_width()
        .child(feed_header)
        .child(
            col()
                .key("story-list")
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .on_scroll_tail_gap_if(180.0, |state: &mut State, far| {
                    if !far {
                        state.load_more_stories()
                    } else {
                        false
                    }
                })
                .child(feed_content),
        );

    let shortcut_hint = if compact {
        if cfg!(target_os = "macos") {
            "h/j/k/l · esc · ⌘R"
        } else {
            "h/j/k/l · esc · Ctrl+R"
        }
    } else if cfg!(target_os = "macos") {
        "h/j/k/l move · esc close · b save · ⌘R refresh"
    } else {
        "h/j/k/l move · esc close · b save · Ctrl+R refresh"
    };
    let titlebar = row()
        .key("titlebar")
        .w_full()
        .h(if insets.height > 0.0 {
            insets.height
        } else {
            TITLEBAR_H
        })
        .window_drag()
        .pl(if insets.leading > 0.0 {
            insets.leading + 12.0
        } else {
            14.0
        })
        .pr(if insets.trailing > 0.0 {
            insets.trailing + 12.0
        } else {
            14.0
        })
        .gap(8.0)
        .items_center()
        .fill(p.canvas)
        .child(hn_logo(18.0, &p))
        .child(text("HK").font(TYPE_LABEL).color(p.muted))
        .child(spacer())
        .child(text(shortcut_hint).font(TYPE_META).color(p.subtle));

    let mut content = row()
        .key("content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(top + pad)
        .pb(bottom + pad)
        .pl(left + pad)
        .pr(right + pad)
        .gap(pad);
    if show_sidebar {
        content = content.child(sidebar);
    }
    content = content.child(feed_pane);

    if panel_open {
        let panel_el = match state.panel {
            PanelMode::Story => view_side_panel(state, compact, panel_w, &p),
            PanelMode::Login => view_login_panel(state, panel_w, &p),
            PanelMode::Submit => view_submit_panel(state, panel_w, &p),
            PanelMode::Settings => view_settings_panel(state, panel_w, system_dark, &p),
            PanelMode::None => el(),
        }
        .transition(
            Transition::offset(28.0, 0.0)
                .combined(Transition::opacity())
                .springs(motion::pair::GLIDE),
        )
        .enter_in_instant();
        content = content.child(panel_el);
    }

    col()
        .key("window")
        .w_full()
        .h_full()
        .pt(insets.top)
        .fill(p.canvas)
        .child(titlebar)
        .child(content)
}

pub(crate) fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let mods = event.mods;
    if let Key::Escape = &event.key {
        if state.replying_to.is_some() {
            state.replying_to = None;
            state.reply_error = None;
            return true;
        }
        if state.panel != PanelMode::None {
            state.close_panel();
            return true;
        }
        return false;
    }
    if state.any_input_focused() {
        return false;
    }
    match &event.key {
        Key::Up if !mods.cmd && !mods.ctrl => {
            tx.instant();
            state.move_selection(-1);
            true
        }
        Key::Down if !mods.cmd && !mods.ctrl => {
            tx.instant();
            state.move_selection(1);
            true
        }
        Key::Left if !mods.cmd && !mods.ctrl => {
            tx.instant();
            state.move_selection(-1);
            true
        }
        Key::Right if !mods.cmd && !mods.ctrl => {
            tx.instant();
            state.move_selection(1);
            true
        }
        Key::Command('r') => {
            tx.instant();
            state.refresh();
            true
        }
        Key::Text(s) if !mods.cmd && !mods.ctrl && !mods.alt => match s.as_str() {
            "j" => {
                tx.instant();
                state.move_selection(1);
                true
            }
            "k" => {
                tx.instant();
                state.move_selection(-1);
                true
            }
            "h" => {
                tx.instant();
                state.move_selection(-1);
                true
            }
            "l" => {
                tx.instant();
                state.move_selection(1);
                true
            }
            "r" => {
                tx.instant();
                state.refresh();
                true
            }
            "b" => {
                tx.instant();
                state.toggle_bookmark();
                true
            }
            "o" => {
                state.open_external(tx, true);
                true
            }
            "c" => {
                state.open_external(tx, false);
                true
            }
            _ => false,
        },
        _ => false,
    }
}

pub(crate) fn poll(state: &mut State, _: f64, tx: &mut Tx) -> bool {
    let mut changed = false;

    if state.scroll_reader_top {
        state.scroll_reader_top = false;
        tx.scroll_to_instant("reader", 0.0, 0.0);
        changed = true;
    }

    if state.scroll_settings_top {
        state.scroll_settings_top = false;
        tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
        changed = true;
    }

    if let Some(key) = state.scroll_list_key.take() {
        tx.scroll_center_unless_visible_in("story-list", key);
        changed = true;
    }

    let stories_gen = state.stories_gen.load(Ordering::Relaxed);
    let comments_gen = state.comments_gen.load(Ordering::Relaxed);
    while let Ok(msg) = state.stream_rx.try_recv() {
        match msg {
            StreamMsg::FeedIdsLoaded { generation, ids } => {
                if generation != stories_gen {
                    continue;
                }
                state.story_ids = ids;
                if state.story_ids.is_empty() {
                    state.loading_stories = false;
                    changed = true;
                }
            }
            StreamMsg::StoriesPage {
                generation,
                items,
                next_offset,
                replace,
            } => {
                if generation != stories_gen {
                    continue;
                }
                state.now_secs = now_secs();
                state.request_favicons_for(&items);
                state.request_card_previews(&items, generation);
                state.save_recommendation_stories(&items);
                if replace {
                    state.stories = items;
                    state.selected = None;
                } else {
                    state.stories.extend(items);
                }
                state.stories_offset = next_offset;
                if state.sort_by != SortBy::Rank {
                    state.sort_stories();
                }
                state.loading_stories = false;
                changed = true;
            }
            StreamMsg::StoriesError { generation, error } => {
                if generation != stories_gen {
                    continue;
                }
                state.loading_stories = false;
                state.stories_error = Some(error);
                changed = true;
            }
            StreamMsg::CommentIdsLoaded {
                generation,
                story_id,
                ids,
            } => {
                if generation != comments_gen
                    || state.selected_story().is_none_or(|s| s.id != story_id)
                {
                    continue;
                }
                state.comment_ids = ids;
                changed = true;
            }
            StreamMsg::CommentsPage {
                generation,
                story_id,
                items,
                next_offset,
            } => {
                if generation != comments_gen
                    || state.selected_story().is_none_or(|s| s.id != story_id)
                {
                    continue;
                }
                state.save_recommendation_discussion(story_id, &items);
                state.comments.extend(items);
                state.update_discussion_tldr(story_id);
                state.comments_offset = next_offset;
                state.loading_comments = false;
                changed = true;
            }
            StreamMsg::CommentsError {
                generation,
                story_id,
                error,
            } => {
                if generation != comments_gen
                    || state.selected_story().is_none_or(|s| s.id != story_id)
                {
                    continue;
                }
                state.loading_comments = false;
                state.comments_error = Some(error);
                changed = true;
            }
            StreamMsg::RepliesLoaded { parent_id, items } => {
                state.loading_replies.remove(&parent_id);
                state.replies.insert(parent_id, items);
                changed = true;
            }
            StreamMsg::CardPreview {
                generation,
                story_id,
                preview,
            } => {
                if generation != stories_gen {
                    continue;
                }
                state.store_card_meta(story_id, preview);
                if state.selected_story().is_some_and(|s| s.id == story_id) {
                    state.loading_preview = false;
                }
                changed = true;
            }
            StreamMsg::Favicon { host, bytes } => {
                if let Some(cache) = &state.image_cache {
                    let img = cache.load(bytes);
                    state.favicons.insert(host, MediaSlot::Decoded(img));
                    changed = true;
                }
            }
            StreamMsg::LoginResult(result) => {
                state.auth_busy = false;
                match result {
                    Ok(session) => {
                        state.login_pw = SecretInput::empty();
                        state.auth_error = None;
                        state.auth_status = Some(format!("Signed in as @{}", session.username));
                        state.session = Some(session.clone());
                        state.persist_session(Some(session));
                        if state.selected_story().is_some() {
                            state.panel = PanelMode::Story;
                        }
                    }
                    Err(err) => {
                        state.auth_error = Some(err);
                    }
                }
                changed = true;
            }
            StreamMsg::VoteResult {
                item_id,
                unvote,
                result,
            } => {
                state.voting_ids.remove(&item_id);
                if let Err(err) = result {
                    if unvote {
                        state.upvoted_ids.insert(item_id);
                    } else {
                        state.upvoted_ids.remove(&item_id);
                    }
                    state.comment_error = Some(err);
                } else if unvote {
                    state.forget_recommendation_signal(item_id, hk::recommend::Signal::Upvote);
                } else {
                    if let Some(story) = state
                        .stories
                        .iter()
                        .find(|story| story.id == item_id)
                        .cloned()
                    {
                        state.save_recommendation_story(&story);
                    }
                    state.recommendation_feedback(item_id, hk::recommend::Signal::Upvote);
                }
                changed = true;
            }
            StreamMsg::CommentPosted {
                parent_id,
                is_reply,
                result,
            } => {
                if is_reply {
                    state.reply_busy = false;
                } else {
                    state.comment_busy = false;
                }
                match result {
                    Ok(()) => {
                        if is_reply {
                            state.reply_draft.text.clear();
                            state.replying_to = None;
                            state.reply_error = None;
                            state.expanded_replies.insert(parent_id);
                            state.replies.remove(&parent_id);
                            if let Ok(client) = state.client.clone()
                                && let Some(waker) = state.waker.clone()
                            {
                                let tx = state.stream_tx.clone();
                                state.loading_replies.insert(parent_id);
                                std::thread::spawn(move || {
                                    if let Ok(kids) = client.story_kids(parent_id, true) {
                                        let items = client
                                            .items_cached(
                                                &kids[..kids.len().min(REPLIES_LIMIT)],
                                                false,
                                            )
                                            .unwrap_or_default();
                                        let _ =
                                            tx.send(StreamMsg::RepliesLoaded { parent_id, items });
                                    }
                                    waker();
                                });
                            }
                        } else {
                            state.comment_draft.text.clear();
                            state.comment_error = None;
                            state.comment_status = Some("Posted! Refreshing thread…".to_owned());
                            state.load_comments(parent_id, true);
                        }
                    }
                    Err(err) => {
                        if is_reply {
                            state.reply_error = Some(err);
                        } else {
                            state.comment_error = Some(err);
                        }
                    }
                }
                changed = true;
            }
            StreamMsg::PostSubmitted(result) => {
                state.submit_busy = false;
                match result {
                    Ok(()) => {
                        state.submit_title.text.clear();
                        state.submit_url.text.clear();
                        state.submit_text.text.clear();
                        state.submit_error = None;
                        state.submit_status = Some("Post submitted to Hacker News!".to_owned());
                        state.load_feed(Feed::New, true);
                    }
                    Err(err) => {
                        state.submit_error = Some(err);
                    }
                }
                changed = true;
            }
            StreamMsg::OllamaModels(res) => {
                state.ollama_busy = false;
                match res {
                    Ok(models) => {
                        let count = models.len();
                        state.ollama_models = models;
                        state.ollama_status = Some(if count == 0 {
                            "Ollama connected, no local models installed yet.".to_owned()
                        } else {
                            format!(
                                "Ollama connected · {count} local {} ready",
                                if count == 1 { "model" } else { "models" }
                            )
                        });
                    }
                    Err(err) => {
                        state.ollama_models.clear();
                        state.ollama_status = Some(err);
                    }
                }
                changed = true;
            }
            StreamMsg::UpdateCheck(res) => {
                state.update_busy = false;
                match res {
                    Ok(Some(info)) => {
                        if hn::is_newer_version(&info.tag_name, env!("CARGO_PKG_VERSION")) {
                            state.update_status =
                                Some(format!("Update {} available", info.tag_name));
                            state.update_info = Some(info);
                        } else {
                            state.update_info = None;
                            state.update_status =
                                Some(format!("Up to date (v{})", env!("CARGO_PKG_VERSION")));
                        }
                    }
                    Ok(None) => {
                        state.update_info = None;
                        state.update_status =
                            Some(format!("Up to date (v{})", env!("CARGO_PKG_VERSION")));
                    }
                    Err(err) => {
                        state.update_status = Some(err);
                    }
                }
                changed = true;
            }
        }
    }

    if let Some(loaded) = state.preview_req.take() {
        state.store_card_meta(loaded.story_id, loaded.preview);
        if state
            .selected_story()
            .is_some_and(|story| story.id == loaded.story_id)
        {
            state.loading_preview = false;
        }
        changed = true;
    }

    if let Some(result) = state.writes.take() {
        match result {
            Ok(()) => {
                if state.save_error.take().is_some() {
                    changed = true;
                }
            }
            Err(error) => {
                state.save_error = Some(error);
                changed = true;
            }
        }
    }

    // Lazily sample dominant colors once async-decoded network thumbnails become ready.
    for meta in state.cards.values_mut() {
        if !meta.accent_sampled
            && let Some(px) = meta.image.as_ref().and_then(MediaSlot::pixels)
            && px.size().0 > 0
        {
            meta.accent_sampled = true;
            if let Some(sampled) = sample_dominant_color(px) {
                meta.accent = Some(sampled);
                changed = true;
            }
        }
    }

    changed
}
