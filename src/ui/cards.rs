use super::*;

static FOR_YOU_ICON: Icon = Icon {
    name: "for-you",
    view: 24.0,
    body: r#"<path d="M10.4 3.4C11.2 8.1 13.9 10.8 18.6 11.6C13.9 12.4 11.2 15.1 10.4 19.8C9.6 15.1 6.9 12.4 2.2 11.6C6.9 10.8 9.6 8.1 10.4 3.4Z" fill="currentColor"/><path d="M18.6 2.8C19.0 4.6 19.9 5.5 21.7 5.9C19.9 6.3 19.0 7.2 18.6 9.0C18.2 7.2 17.3 6.3 15.5 5.9C17.3 5.5 18.2 4.6 18.6 2.8Z" fill="currentColor" opacity="0.72"/>"#,
};

pub(crate) fn for_you_nav(state: &State, compact: bool, p: &Palette) -> El {
    let active = state.mode == Mode::ForYou;
    let enabled = state.settings.recommendations_enabled;
    let badge_accent = if p.preset == ThemePreset::Monochrome {
        p.accent
    } else {
        p.ramps[5]
    };
    let bg = if active {
        p.mix(p.surface2, badge_accent, if p.dark { 0.24 } else { 0.12 })
    } else if enabled {
        p.mix(p.surface2, badge_accent, if p.dark { 0.10 } else { 0.05 })
    } else {
        p.surface2
    };
    let hover_bg = p.hover_surface(bg, enabled.then_some(badge_accent));
    let press_bg = p.press_surface(bg, enabled.then_some(badge_accent));
    let ink = if active {
        badge_accent
    } else if enabled {
        p.text
    } else {
        p.subtle
    };
    let dot_bg = if active {
        if p.dark { p.surface1 } else { p.text }
    } else if enabled {
        p.mix(p.surface1, badge_accent, if p.dark { 0.24 } else { 0.12 })
    } else {
        p.surface2
    };
    let dot_ink = if active {
        Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }
    } else if enabled {
        badge_accent
    } else {
        p.subtle
    };
    let card = row()
        .key("for-you")
        .role("button")
        .label("For You")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(if compact { 28.0 } else { 36.0 })
        .px(10.0)
        .gap(8.0)
        .items_center()
        .radius(11.0)
        .fill(bg)
        .hover_fill(hover_bg)
        .press_fill(press_bg)
        .press_scale(0.97)
        .motion(motion::SNAPPY)
        .on_press(|state: &mut State, _tx: &mut Tx| {
            state.show_for_you();
        })
        .child(
            el().size(
                if compact { 18.0 } else { 22.0 },
                if compact { 18.0 } else { 22.0 },
            )
            .radius(if compact { 5.0 } else { 7.0 })
            .fill(dot_bg)
            .center()
            .child(icon(&FOR_YOU_ICON, if compact { 11.0 } else { 14.0 }).color(dot_ink)),
        )
        .child(
            text("For You")
                .font(TYPE_LABEL)
                .color(ink)
                .truncate()
                .shrink(),
        )
        .child(spacer())
        .child(
            text(if enabled { "" } else { "Off" })
                .font(TYPE_META)
                .color(p.subtle),
        );
    p.float_shadow(
        card,
        if active { 2 } else { 1 },
        (active && enabled).then_some(badge_accent),
    )
}

pub(crate) fn thumbnail_el(
    story: &Item,
    meta: Option<&CardMeta>,
    favicon: Option<&MediaSlot>,
    accent: Color,
    height: f32,
    radius: f32,
    active: bool,
    p: &Palette,
) -> El {
    if let Some(px) = meta
        .and_then(|m| m.image.as_ref())
        .and_then(MediaSlot::pixels)
        .filter(|px| is_good_thumbnail(px))
    {
        let img = el()
            .w_full()
            .h(height)
            .radius(radius)
            .clip_rounded(radius)
            .fill(p.surface2)
            .pixels_fit(px, SurfaceFit::Fill);
        return p.float_shadow(img, 0, active.then_some(accent));
    }
    if meta.is_none() && story.external_url().is_some() {
        let loading = el()
            .w_full()
            .h(height)
            .radius(radius)
            .fill(p.surface2)
            .center()
            .cycle(skeleton_cycle((story.id % 7) as f32 * 0.1))
            .child(spinner(16.0, p.subtle));
        return p.float_shadow(loading, 0, None);
    }

    let kicker = story_kicker(story);
    let grad_top = p.mix(p.surface2, accent, if p.dark { 0.16 } else { 0.18 });
    let grad_bot = p.mix(p.surface1, accent, if p.dark { 0.05 } else { 0.06 });
    let badge_chip = row()
        .gap(6.0)
        .items_center()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .fill(p.tint(p.surface1, if p.dark { 0.42 } else { 0.65 }))
        .child(avatar_el(story.domain(), favicon, accent, 16.0, 4.0, p))
        .child(
            text(kicker)
                .font(TYPE_SECTION)
                .color(accent)
                .truncate()
                .shrink(),
        );

    let initial = match kicker {
        "ASK HN" => "?".to_owned(),
        "SHOW HN" => "S".to_owned(),
        "DISCUSSION" | "news.ycombinator.com" => "Y".to_owned(),
        other => other
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "Y".to_owned()),
    };

    let tile = col()
        .w_full()
        .h(height)
        .radius(radius)
        .clip_rounded(radius)
        .fill(grad_bot)
        .gradient(grad_top, grad_bot)
        .padding(14.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(badge_chip)
                .child(spacer()),
        )
        .child(spacer())
        .child(
            row().w_full().items_end().child(spacer()).child(
                text(initial)
                    .font(TextStyle::new(48.0, 800.0))
                    .color(p.tint(accent, if p.dark { 0.34 } else { 0.26 })),
            ),
        );
    p.float_shadow(tile, 0, active.then_some(accent))
}

pub(crate) fn story_card(
    index: usize,
    story: &Item,
    thumb_h: f32,
    state: &State,
    p: &Palette,
) -> El {
    let active = state.selected == Some(index);
    let saved = state.bookmarks.contains(&story.id);
    let visited = state.read_ids.contains(&story.id);
    let meta = state.cards.get(&story.id);
    let fav = state.favicons.get(story.domain());
    let accent = p.post_color(story.domain(), meta);
    let card_bg = if active {
        p.mix(p.surface2, accent, if p.dark { 0.09 } else { 0.06 })
    } else {
        p.mix(p.surface1, accent, if p.dark { 0.03 } else { 0.02 })
    };
    let card_hover = p.mix(p.surface2, accent, 0.05);
    let upvoted = state.upvoted_ids.contains(&story.id);
    let voting = state.voting_ids.contains(&story.id);
    let shown_score = story.score.saturating_add(u32::from(upvoted));
    let ago = hn::relative_time(story.time, state.now_secs);
    let stats = if ago.is_empty() {
        format!("{} comments", story.descendants)
    } else {
        format!("{} comments · {ago}", story.descendants)
    };

    let mut channel_row = row().w_full().gap(6.0).items_center().child(
        text(story.domain())
            .font(TYPE_META)
            .color(accent)
            .truncate()
            .grow(1.0)
            .shrink(),
    );
    if saved || visited {
        channel_row = channel_row.child(spacer());
        if saved {
            channel_row = channel_row.child(text("Saved").font(TYPE_META).color(p.accent));
        } else if visited {
            channel_row = channel_row.child(text("Read").font(TYPE_META).color(p.subtle));
        }
    }

    let show_thumbs = state.settings.show_thumbnails;
    let d_font = state.settings.font_scale.delta();
    let card_font = TextStyle::new(13.5 + d_font * 0.7, 600.0)
        .lh(18.5 + d_font)
        .tracking(-0.1);
    let mut card = col()
        .key(format!("story-{}", story.id))
        .role("button")
        .label(story.title.clone())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(if state.settings.compact_cards {
            8.0
        } else {
            10.0
        })
        .gap(if state.settings.compact_cards {
            8.0
        } else {
            10.0
        })
        .radius(14.0)
        .fill(card_bg)
        .hover_fill(card_hover)
        .press_fill(p.surface3)
        .on_press(move |state: &mut State, _tx: &mut Tx| {
            state.select_story(index);
        });
    if show_thumbs {
        card = card
            .child(thumbnail_el(story, meta, fav, accent, thumb_h, 10.0, active, p).key("thumb"));
    }
    let mut card = card.child(
        row()
            .key("meta")
            .w_full()
            .gap(10.0)
            .items_start()
            .child(avatar_el(story.domain(), fav, accent, 28.0, 14.0, p))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        text(story.title.as_str())
                            .font(card_font)
                            .color(if visited && !active { p.muted } else { p.text })
                            .wrap()
                            .max_lines(2)
                            .w_full(),
                    )
                    .child(channel_row)
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .items_center()
                            .child(upvote_chip(
                                format!("vote-story-{}", story.id),
                                format!("▲ {shown_score}"),
                                upvoted,
                                voting,
                                p,
                                {
                                    let id = story.id;
                                    move |s| s.toggle_upvote(id)
                                },
                            ))
                            .child(
                                text(stats)
                                    .font(TYPE_META)
                                    .color(p.subtle)
                                    .truncate()
                                    .shrink(),
                            ),
                    ),
            ),
    );
    if state.mode == Mode::ForYou {
        let sid = story.id;
        let reason_text = state
            .recommendation_reasons
            .get(&sid)
            .map(String::as_str)
            .unwrap_or("Recommended locally");
        let liked = state.more_like_ids.contains(&sid);
        let more_btn = row()
            .key(format!("rec-more-{sid}"))
            .role("button")
            .label("More like this")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .h(20.0)
            .px(6.0)
            .items_center()
            .radius(5.0)
            .fill(if liked {
                p.mix(p.surface2, accent, if p.dark { 0.24 } else { 0.16 })
            } else {
                p.surface2
            })
            .hover_fill(p.hover_surface(p.surface2, Some(accent)))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.toggle_more_like_this(sid);
            })
            .child(
                text(if liked { "More ✓" } else { "More" })
                    .font(TYPE_META)
                    .color(if liked { accent } else { p.subtle }),
            );
        let less_btn = row()
            .key(format!("rec-less-{sid}"))
            .role("button")
            .label("Less like this")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .h(20.0)
            .px(6.0)
            .items_center()
            .radius(5.0)
            .fill(p.surface2)
            .hover_fill(p.surface3)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.hide_recommendation_item(sid, hk::recommend::Signal::LessLikeThis);
            })
            .child(text("Less").font(TYPE_META).color(p.subtle));
        let dismiss_btn = row()
            .key(format!("rec-dismiss-{sid}"))
            .role("button")
            .label("Dismiss")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .h(20.0)
            .px(6.0)
            .items_center()
            .radius(5.0)
            .fill(p.surface2)
            .hover_fill(p.hover_surface(p.surface2, Some(p.danger)))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.hide_recommendation_item(sid, hk::recommend::Signal::Dismiss);
            })
            .child(text("×").font(TYPE_META).color(p.subtle));
        card = card.child(
            row()
                .key("rec-footer")
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    text(reason_text)
                        .font(TYPE_META)
                        .color(accent)
                        .truncate()
                        .grow(1.0)
                        .shrink(),
                )
                .child(more_btn)
                .child(less_btn)
                .child(dismiss_btn),
        );
    }
    p.float_shadow(card, if active { 3 } else { 2 }, active.then_some(accent))
}

pub(crate) fn spotlight_card(index: usize, story: &Item, state: &State, p: &Palette) -> El {
    let accent = p.post_color(story.domain(), state.cards.get(&story.id));
    let meta = state.cards.get(&story.id);
    let favicon = state.favicons.get(story.domain());
    let selected = state.selected == Some(index);
    let saved = state.bookmarks.contains(&story.id);
    let visited = state.read_ids.contains(&story.id);
    let upvoted = state.upvoted_ids.contains(&story.id);
    let voting = state.voting_ids.contains(&story.id);
    let shown_score = story.score.saturating_add(u32::from(upvoted));
    let title_style = TextStyle::new(23.0 + state.settings.font_scale.delta(), 750.0)
        .lh(29.0 + state.settings.font_scale.delta());
    let kicker_label = if state.mode == Mode::ForYou {
        match state.recommendation_topics.get(&story.id) {
            Some(topic) => format!("OFTEN READ · {}", topic.to_ascii_uppercase()),
            None => "FOR YOU PICK".to_owned(),
        }
    } else {
        "SPOTLIGHT".to_owned()
    };
    let mut header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(kicker_label).font(TYPE_SECTION).color(accent));
    if saved {
        header = header.child(text("Saved").font(TYPE_META).color(p.accent));
    } else if visited {
        header = header.child(text("Read").font(TYPE_META).color(p.subtle));
    }
    header = header.child(spacer()).child(
        text(story_kicker(story))
            .font(TYPE_META)
            .color(p.subtle)
            .truncate(),
    );

    let mut card = col()
        .key(format!("spotlight-{}", story.id))
        .role("button")
        .label(story.title.clone())
        .focusable(true)
        .w_full()
        .gap(12.0)
        .padding(14.0)
        .radius(18.0)
        .fill(p.mix(p.surface1, accent, if p.dark { 0.07 } else { 0.04 }))
        .hover_fill(p.surface2)
        .press_fill(p.surface3)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State, _tx: &mut Tx| s.select_story(index))
        .child(header);
    if state.settings.show_thumbnails {
        card = card.child(thumbnail_el(
            story,
            meta,
            favicon,
            accent,
            if state.settings.compact_cards {
                150.0
            } else {
                220.0
            },
            12.0,
            selected,
            p,
        ));
    }
    card = card
        .child(
            text(story.title.as_str())
                .font(title_style)
                .color(p.text)
                .wrap()
                .max_lines(3)
                .w_full(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(upvote_chip(
                    format!("vote-spotlight-{}", story.id),
                    format!("▲ {shown_score}"),
                    upvoted,
                    voting,
                    p,
                    {
                        let id = story.id;
                        move |s| s.toggle_upvote(id)
                    },
                ))
                .child(
                    text(format!("{} comments", story.descendants))
                        .font(TYPE_META)
                        .color(p.subtle),
                )
                .child(
                    text(hn::relative_time(story.time, state.now_secs))
                        .font(TYPE_META)
                        .color(p.subtle),
                ),
        );
    if state.mode == Mode::ForYou {
        let sid = story.id;
        let liked = state.more_like_ids.contains(&sid);
        let reason_text = state
            .recommendation_details
            .get(&sid)
            .or_else(|| state.recommendation_reasons.get(&sid))
            .map(String::as_str)
            .unwrap_or("Picked based on your interests");
        card = card.child(
            row()
                .key("spotlight-rec-footer")
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    text(reason_text)
                        .font(TYPE_META)
                        .color(accent)
                        .truncate()
                        .grow(1.0)
                        .shrink(),
                )
                .child(pill_button(
                    &format!("spotlight-more-{sid}"),
                    if liked {
                        "More like this ✓"
                    } else {
                        "More like this"
                    },
                    liked,
                    Some(accent),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.toggle_more_like_this(sid);
                    },
                ))
                .child(pill_button(
                    &format!("spotlight-less-{sid}"),
                    "Less",
                    false,
                    Some(p.danger),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.hide_recommendation_item(sid, hk::recommend::Signal::LessLikeThis);
                    },
                ))
                .child(pill_button(
                    &format!("spotlight-dismiss-{sid}"),
                    "×",
                    false,
                    Some(p.danger),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.hide_recommendation_item(sid, hk::recommend::Signal::Dismiss);
                    },
                )),
        );
    }
    p.float_shadow(
        card,
        if selected { 3 } else { 2 },
        selected.then_some(accent),
    )
}
