use super::*;
use hk::hn::Client;

pub(crate) fn setting_toggle_row(
    key: &str,
    label: &str,
    enabled: bool,
    p: &Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .w_full()
        .items_center()
        .child(text(label).font(TYPE_LABEL).color(p.text))
        .child(spacer())
        .child(pill_button(
            key,
            if enabled { "On" } else { "Off" },
            enabled,
            Some(p.accent),
            p,
            move |s, tx| {
                tx.instant();
                on_press(s);
            },
        ))
}

pub(crate) fn theme_swatch_card(
    preset: ThemePreset,
    selected: bool,
    dark: bool,
    p: &Palette,
) -> El {
    let preview = Palette::for_preset(dark, preset, false, true);
    let dots = [0usize, 2, 3, 5, 7]
        .into_iter()
        .fold(row().gap(4.0), |r, i| {
            r.child(el().size(9.0, 9.0).radius(4.5).fill(preview.ramps[i]))
        });
    let base_bg = if selected {
        p.mix(p.surface2, p.accent, if p.dark { 0.14 } else { 0.10 })
    } else {
        p.surface1
    };
    let card = col()
        .key(format!("theme-{}", preset.label()))
        .role("button")
        .label(preset.label())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(10.0)
        .gap(7.0)
        .radius(12.0)
        .fill(base_bg)
        .hover_fill(p.hover_surface(base_bg, selected.then_some(p.accent)))
        .press_fill(p.press_surface(base_bg, selected.then_some(p.accent)))
        .press_scale(0.97)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            s.update_settings(|st| st.theme = preset);
        })
        .child(
            row()
                .w_full()
                .h(22.0)
                .radius(7.0)
                .clip_rounded(7.0)
                .child(el().grow(1.0).h_full().fill(preview.canvas))
                .child(el().grow(1.0).h_full().fill(preview.surface2))
                .child(el().grow(1.0).h_full().fill(preview.accent)),
        )
        .child(dots)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    text(preset.label())
                        .font(TYPE_LABEL)
                        .color(if selected { p.accent } else { p.text })
                        .truncate()
                        .shrink(),
                )
                .child(spacer())
                .child(
                    text(if selected { "✓" } else { "" })
                        .font(TYPE_META)
                        .color(p.accent),
                ),
        )
        .child(
            text(preset.subtitle())
                .font(TYPE_META)
                .color(if selected { p.muted } else { p.subtle })
                .truncate(),
        );
    p.float_shadow(
        card,
        if selected { 2 } else { 1 },
        selected.then_some(p.accent),
    )
}

pub(crate) fn color_swatch_dot(
    key: String,
    color: Color,
    selected: bool,
    p: &Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let outer = el()
        .key(key)
        .role("button")
        .label("Color swatch")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(24.0, 24.0)
        .radius(12.0)
        .fill(if selected {
            p.tint(color, 0.34)
        } else {
            p.transparent
        })
        .hover_fill(p.tint(color, 0.24))
        .center()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            on_press(s);
        })
        .child(
            el().size(
                if selected { 16.0 } else { 14.0 },
                if selected { 16.0 } else { 14.0 },
            )
            .radius(8.0)
            .fill(color),
        );
    if selected {
        p.float_shadow(outer, 1, Some(color))
    } else {
        outer
    }
}

pub(crate) fn role_colors_card(state: &State, p: &Palette) -> El {
    let post_preview_color = state
        .settings
        .post_color
        .map(|i| p.ramps[i % p.ramps.len()])
        .unwrap_or(p.accent);
    let comment_preview_color = p.comment_role_color(0);
    let reply_preview_color = p.comment_role_color(1);

    let mut post_row = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .flex_wrap()
        .child(pill_button(
            "post-color-auto",
            "Auto",
            state.settings.post_color.is_none(),
            Some(p.accent),
            p,
            |s, tx| {
                tx.instant();
                s.update_settings(|st| st.post_color = None);
            },
        ));
    for (idx, &c) in p.ramps.iter().enumerate() {
        post_row = post_row.child(color_swatch_dot(
            format!("post-color-{idx}"),
            c,
            state.settings.post_color == Some(idx),
            p,
            move |s| s.update_settings(|st| st.post_color = Some(idx)),
        ));
    }

    let comment_row = p.ramps.iter().enumerate().fold(
        row().w_full().gap(4.0).items_center().flex_wrap(),
        |r, (idx, &c)| {
            r.child(color_swatch_dot(
                format!("comment-color-{idx}"),
                c,
                state.settings.comment_color == idx,
                p,
                move |s| s.update_settings(|st| st.comment_color = idx),
            ))
        },
    );

    let reply_row = p.ramps.iter().enumerate().fold(
        row().w_full().gap(4.0).items_center().flex_wrap(),
        |r, (idx, &c)| {
            r.child(color_swatch_dot(
                format!("reply-color-{idx}"),
                c,
                state.settings.reply_color == idx,
                p,
                move |s| s.update_settings(|st| st.reply_color = idx),
            ))
        },
    );

    let preview = col()
        .w_full()
        .pt(4.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .radius(9.0)
                .items_center()
                .fill(p.mix(p.surface1, post_preview_color, 0.12))
                .child(el().size(8.0, 8.0).radius(4.0).fill(post_preview_color))
                .child(text("Post").font(TYPE_META).color(post_preview_color))
                .child(text("Story card & header").font(TYPE_META).color(p.muted)),
        )
        .child(
            row()
                .w_full()
                .radius(9.0)
                .clip_rounded(9.0)
                .fill(p.mix(p.surface1, comment_preview_color, 0.08))
                .child(el().w(3.0).h_full().fill(comment_preview_color))
                .child(
                    row()
                        .padding(8.0)
                        .gap(6.0)
                        .items_center()
                        .child(text("Comment").font(TYPE_META).color(comment_preview_color))
                        .child(text("Top-level thread").font(TYPE_META).color(p.muted)),
                ),
        )
        .child(
            row()
                .w_full()
                .pl(14.0)
                .gap(8.0)
                .child(
                    el().w(2.0)
                        .h_full()
                        .radius(1.0)
                        .fill(p.tint(comment_preview_color, 0.55)),
                )
                .child(
                    row()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .radius(9.0)
                        .clip_rounded(9.0)
                        .fill(p.mix(p.surface1, reply_preview_color, 0.08))
                        .child(el().w(2.5).h_full().fill(reply_preview_color))
                        .child(
                            row()
                                .padding(8.0)
                                .gap(6.0)
                                .items_center()
                                .child(text("Reply").font(TYPE_META).color(reply_preview_color))
                                .child(text("Nested response").font(TYPE_META).color(p.muted)),
                        ),
                ),
        );

    p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(
                text("POST, COMMENT & REPLY COLORS")
                    .font(TYPE_SECTION)
                    .color(p.subtle),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Posts").font(TYPE_LABEL).color(p.text))
                    .child(post_row),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Comments").font(TYPE_LABEL).color(p.text))
                    .child(comment_row),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Replies").font(TYPE_LABEL).color(p.text))
                    .child(reply_row),
            )
            .child(preview),
        2,
        None,
    )
}

pub(crate) fn local_model_card(state: &State, p: &Palette) -> El {
    let mut model_pills = row().w_full().gap(6.0).flex_wrap().child(pill_button(
        "model-auto",
        "Auto (smallest)",
        state.settings.local_model.is_none(),
        Some(p.ramps[2]),
        p,
        |s, tx| {
            tx.instant();
            s.update_settings(|st| st.local_model = None);
        },
    ));
    for model in &state.ollama_models {
        let name = model.clone();
        let active = state.settings.local_model.as_deref() == Some(model.as_str());
        model_pills = model_pills.child(pill_button(
            &format!("model-{model}"),
            model,
            active,
            Some(p.ramps[2]),
            p,
            move |s, tx| {
                tx.instant();
                let chosen = name.clone();
                s.update_settings(|st| st.local_model = Some(chosen));
            },
        ));
    }

    let mut action_row = row().w_full().gap(8.0).items_center().child(pill_button(
        "detect-models",
        if state.ollama_busy {
            "Checking…"
        } else {
            "Detect models"
        },
        false,
        None,
        p,
        |s, _| s.refresh_ollama_models(),
    ));
    if state.ollama_busy {
        action_row = action_row.child(spinner(12.0, p.ramps[2]));
    }

    let mut card = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(
            text("LOCAL SUMMARIZER (OLLAMA)")
                .font(TYPE_SECTION)
                .color(p.subtle),
        )
        .child(setting_toggle_row(
            "opt-local-model",
            "Use local AI summaries",
            state.settings.use_local_model,
            p,
            |s| s.update_settings(|st| st.use_local_model = !st.use_local_model),
        ))
        .child(model_pills)
        .child(action_row);
    if let Some(status) = &state.ollama_status {
        card = card.child(
            text(status.as_str())
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        );
    }
    p.float_shadow(card, 2, None)
}

pub(crate) fn recommendations_card(state: &State, p: &Palette) -> El {
    let strategy_row =
        RecStrategy::ALL
            .into_iter()
            .fold(row().w_full().gap(6.0).flex_wrap(), |r, strategy| {
                let active = state.settings.rec_strategy == strategy;
                let key = match strategy {
                    RecStrategy::Balanced => "rec-strat-balanced",
                    RecStrategy::InterestMatch => "rec-strat-topic",
                    RecStrategy::FreshAndTop => "rec-strat-fresh",
                    RecStrategy::Discovery => "rec-strat-discovery",
                };
                r.child(pill_button(
                    key,
                    strategy.label(),
                    active,
                    Some(p.accent),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.update_settings(|st| st.rec_strategy = strategy);
                        if s.mode == Mode::ForYou {
                            s.show_for_you();
                        }
                    },
                ))
            });

    let strictness_row =
        RecStrictness::ALL
            .into_iter()
            .fold(row().w_full().gap(6.0).flex_wrap(), |r, level| {
                let active = state.settings.rec_strictness == level;
                let key = match level {
                    RecStrictness::Broad => "rec-strict-broad",
                    RecStrictness::Balanced => "rec-strict-balanced",
                    RecStrictness::Strict => "rec-strict-strict",
                };
                r.child(pill_button(
                    key,
                    level.label(),
                    active,
                    Some(p.accent),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.update_settings(|st| st.rec_strictness = level);
                        if s.mode == Mode::ForYou {
                            s.show_for_you();
                        }
                    },
                ))
            });

    let window_row = [
        (14u32, "14 days", "rec-win-14"),
        (45, "45 days", "rec-win-45"),
        (90, "90 days", "rec-win-90"),
    ]
    .into_iter()
    .fold(
        row().w_full().gap(6.0).flex_wrap(),
        |r, (days, label, key)| {
            let active = state.settings.rec_window_days == days;
            r.child(pill_button(
                key,
                label,
                active,
                Some(p.accent),
                p,
                move |s, tx| {
                    tx.instant();
                    s.update_settings(|st| st.rec_window_days = days);
                    if s.mode == Mode::ForYou {
                        s.show_for_you();
                    }
                },
            ))
        },
    );

    let stats = state.recommendation_stats;
    let stats_line = if stats.more_like > 0 {
        format!(
            "{} indexed · {} saved · {} upvoted · {} liked · {} read",
            stats.stories, stats.bookmarks, stats.upvotes, stats.more_like, stats.reads
        )
    } else {
        format!(
            "{} indexed · {} saved · {} upvoted · {} read",
            stats.stories, stats.bookmarks, stats.upvotes, stats.reads
        )
    };

    p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("FOR YOU").font(TYPE_SECTION).color(p.subtle))
            .child(setting_toggle_row(
                "opt-recommendations",
                "Local recommendations",
                state.settings.recommendations_enabled,
                p,
                |s| {
                    s.update_settings(|st| {
                        st.recommendations_enabled = !st.recommendations_enabled
                    });
                    if s.mode == Mode::ForYou {
                        s.show_for_you();
                    }
                },
            ))
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Ranking focus").font(TYPE_LABEL).color(p.text))
                    .child(strategy_row),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Minimum relevance").font(TYPE_LABEL).color(p.text))
                    .child(strictness_row),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("History window").font(TYPE_LABEL).color(p.text))
                    .child(window_row),
            )
            .child(setting_toggle_row(
                "opt-rec-reads",
                "Use reading history",
                state.settings.rec_use_reads,
                p,
                |s| {
                    s.update_settings(|st| st.rec_use_reads = !st.rec_use_reads);
                    if s.mode == Mode::ForYou {
                        s.show_for_you();
                    }
                },
            ))
            .child(setting_toggle_row(
                "opt-rec-content",
                "Use summaries & comments",
                state.settings.rec_use_content,
                p,
                |s| {
                    s.update_settings(|st| st.rec_use_content = !st.rec_use_content);
                    if s.mode == Mode::ForYou {
                        s.show_for_you();
                    }
                },
            ))
            .child(setting_toggle_row(
                "opt-rec-diversify",
                "Limit repeated domains",
                state.settings.rec_diversify,
                p,
                |s| {
                    s.update_settings(|st| st.rec_diversify = !st.rec_diversify);
                    if s.mode == Mode::ForYou {
                        s.show_for_you();
                    }
                },
            ))
            .child(
                row()
                    .w_full()
                    .pt(2.0)
                    .gap(8.0)
                    .items_center()
                    .child(
                        text(stats_line)
                            .font(TYPE_META)
                            .color(p.subtle)
                            .wrap()
                            .grow(1.0)
                            .shrink(),
                    )
                    .child(pill_button(
                        "reset-rec-profile",
                        "Reset profile",
                        false,
                        Some(p.danger),
                        p,
                        |s, tx| {
                            tx.instant();
                            s.reset_recommendation_profile();
                        },
                    )),
            ),
        2,
        None,
    )
}

pub(crate) fn view_settings_panel(
    state: &State,
    panel_w: f32,
    system_dark: bool,
    p: &Palette,
) -> El {
    let preview_dark = state.settings.appearance.is_dark(system_dark);
    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, p.accent, if p.dark { 0.08 } else { 0.05 }))
            .child(el().size(10.0, 10.0).radius(5.0).fill(p.accent))
            .child(text("Settings").font(TYPE_LABEL).color(p.text))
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

    let mode_row =
        AppearanceMode::ALL
            .into_iter()
            .fold(row().w_full().gap(6.0).flex_wrap(), |r, mode| {
                let active = state.settings.appearance == mode;
                r.child(pill_button(
                    match mode {
                        AppearanceMode::System => "mode-system",
                        AppearanceMode::Dark => "mode-dark",
                        AppearanceMode::Light => "mode-light",
                    },
                    mode.label(),
                    active,
                    Some(p.accent),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.update_settings(|st| st.appearance = mode);
                    },
                ))
            });

    let appearance_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("APPEARANCE").font(TYPE_SECTION).color(p.subtle))
            .child(mode_row),
        2,
        None,
    );

    let mut theme_grid = col().w_full().gap(10.0);
    let mut i = 0;
    while i < ThemePreset::ALL.len() {
        let mut r = row().w_full().gap(10.0).items_start();
        for preset in &ThemePreset::ALL[i..(i + 2).min(ThemePreset::ALL.len())] {
            r = r.child(theme_swatch_card(
                *preset,
                state.settings.theme == *preset,
                preview_dark,
                p,
            ));
        }
        theme_grid = theme_grid.child(r);
        i += 2;
    }

    let themes_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("COLOR THEME").font(TYPE_SECTION).color(p.subtle))
            .child(theme_grid),
        2,
        None,
    );

    let font_row =
        FontScale::ALL
            .into_iter()
            .fold(row().w_full().gap(6.0).flex_wrap(), |r, scale| {
                let active = state.settings.font_scale == scale;
                r.child(pill_button(
                    match scale {
                        FontScale::Small => "font-small",
                        FontScale::Normal => "font-normal",
                        FontScale::Large => "font-large",
                    },
                    scale.label(),
                    active,
                    Some(p.accent),
                    p,
                    move |s, tx| {
                        tx.instant();
                        s.update_settings(|st| st.font_scale = scale);
                    },
                ))
            });

    let layout_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("DISPLAY & CARDS").font(TYPE_SECTION).color(p.subtle))
            .child(setting_toggle_row(
                "opt-shadows",
                "Floating shadows",
                state.settings.floating_shadows,
                p,
                |s| s.update_settings(|st| st.floating_shadows = !st.floating_shadows),
            ))
            .child(setting_toggle_row(
                "opt-img-colors",
                "Image-matched colors",
                state.settings.color_from_images,
                p,
                |s| s.update_settings(|st| st.color_from_images = !st.color_from_images),
            ))
            .child(setting_toggle_row(
                "opt-thumbs",
                "Show thumbnails",
                state.settings.show_thumbnails,
                p,
                |s| s.update_settings(|st| st.show_thumbnails = !st.show_thumbnails),
            ))
            .child(setting_toggle_row(
                "opt-compact",
                "Compact cards",
                state.settings.compact_cards,
                p,
                |s| s.update_settings(|st| st.compact_cards = !st.compact_cards),
            ))
            .child(
                col()
                    .w_full()
                    .pt(4.0)
                    .gap(6.0)
                    .child(text("TEXT SIZE").font(TYPE_SECTION).color(p.subtle))
                    .child(font_row),
            ),
        2,
        None,
    );

    let cache_count = state.cards.len()
        + state.favicons.len()
        + state.client.as_ref().map_or(0, Client::cache_count);
    let mut data_inner = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(text("DATA & CACHE").font(TYPE_SECTION).color(p.subtle))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(pill_button(
                    "clear-cache",
                    &format!("Clear cache ({cache_count})"),
                    false,
                    Some(p.ramps[4]),
                    p,
                    |s, tx| {
                        tx.instant();
                        s.clear_app_cache();
                    },
                ))
                .child(pill_button(
                    "clear-history",
                    &format!("Clear read ({})", state.read_ids.len()),
                    false,
                    None,
                    p,
                    |s, tx| {
                        tx.instant();
                        s.clear_read_history();
                    },
                ))
                .child(pill_button(
                    "clear-bookmarks",
                    &if state.clear_bookmarks_confirm {
                        "Confirm: clear bookmarks".to_owned()
                    } else {
                        format!("Clear bookmarks ({})", state.bookmarks.len())
                    },
                    state.clear_bookmarks_confirm,
                    Some(p.danger),
                    p,
                    |s, tx| {
                        tx.instant();
                        if s.clear_bookmarks_confirm {
                            s.clear_bookmarks();
                        } else if s.bookmarks.is_empty() && s.recommendation_stats.bookmarks == 0 {
                            s.cache_status = Some("No bookmarks to clear.".to_owned());
                        } else {
                            s.clear_bookmarks_confirm = true;
                            s.cache_status = Some(
                                "Click again to remove all saved bookmarks and bookmark signals."
                                    .to_owned(),
                            );
                        }
                    },
                ))
                .child(pill_button(
                    "clear-personalized",
                    if state.clear_personalized_confirm { "Confirm: delete personal data" } else { "Clear personalized data" },
                    state.clear_personalized_confirm,
                    Some(p.danger),
                    p,
                    |s, tx| {
                        tx.instant();
                        if s.clear_personalized_confirm { s.clear_personalized_confirm = false; s.clear_personalized_data(); }
                        else { s.clear_personalized_confirm = true; s.cache_status = Some("This removes bookmarks, read history, cached stories, and recommendation signals. Settings and sign-in stay.".to_owned()); }
                    },
                ))
                .child(pill_button(
                    "export-bookmarks",
                    "Export bookmarks",
                    false,
                    Some(p.accent),
                    p,
                    |s, tx| {
                        let json = bookmarks_export_json(&s.bookmarks);
                        tx.copy(json);
                        s.cache_status =
                            Some(format!("Copied {} bookmark IDs to clipboard.", s.bookmarks.len()));
                    },
                ))
                .child(pill_button(
                    "reset-settings",
                    "Reset defaults",
                    false,
                    Some(p.danger),
                    p,
                    |s, tx| {
                        tx.instant();
                        s.muted_terms_edit.text.clear();
                        s.update_settings(|st| *st = Settings::default());
                    },
                )),
        );
    if let Some(status) = &state.cache_status {
        data_inner = data_inner.child(
            text(status.as_str())
                .font(TYPE_META)
                .color(p.ramps[3])
                .wrap()
                .w_full(),
        );
    }
    let data_card = p.float_shadow(data_inner, 2, None);

    let filters_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("FILTERS").font(TYPE_SECTION).color(p.subtle))
            .child(setting_toggle_row(
                "opt-hide-jobs",
                "Hide job posts",
                state.settings.hide_jobs,
                p,
                |s| s.update_settings(|st| st.hide_jobs = !st.hide_jobs),
            ))
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(
                        text("Muted keywords or domains")
                            .font(TYPE_LABEL)
                            .color(p.text),
                    )
                    .child(form_field(
                        "muted-terms",
                        "crypto, pdf, example.com",
                        &state.muted_terms_edit,
                        false,
                        p,
                        |s| &mut s.muted_terms_edit,
                        |s, _| s.apply_muted_terms(),
                    ))
                    .child(
                        row()
                            .w_full()
                            .pt(2.0)
                            .items_center()
                            .child(text("Comma-separated").font(TYPE_META).color(p.subtle))
                            .child(spacer())
                            .child(pill_button(
                                "apply-filters",
                                "Apply",
                                false,
                                Some(p.accent),
                                p,
                                |s, _| s.apply_muted_terms(),
                            )),
                    ),
            ),
        2,
        None,
    );

    let mut updates_actions = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_center()
        .child(pill_button(
            "check-updates",
            if state.update_busy {
                "Checking…"
            } else {
                "Check updates"
            },
            false,
            Some(p.accent),
            p,
            |s, tx| {
                tx.instant();
                s.check_for_updates();
            },
        ))
        .child(pill_button(
            "open-github",
            "GitHub Repo",
            false,
            None,
            p,
            |_, tx| {
                let _ = tx.open_url(GITHUB_REPO);
            },
        ));
    if let Some(info) = &state.update_info {
        let url = info.html_url.clone();
        updates_actions = updates_actions.child(pill_button(
            "download-update",
            &format!("Download {}", info.tag_name),
            true,
            Some(p.ramps[3]),
            p,
            move |_, tx| {
                let _ = tx.open_url(&url);
            },
        ));
    }
    if state.update_busy {
        updates_actions = updates_actions.child(spinner(12.0, p.accent));
    }
    let mut updates_inner = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("UPDATES & ABOUT").font(TYPE_SECTION).color(p.subtle))
                .child(spacer())
                .child(
                    text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .font(TYPE_META)
                        .color(p.subtle),
                ),
        )
        .child(updates_actions);
    if let Some(status) = &state.update_status {
        updates_inner = updates_inner.child(
            text(status.as_str())
                .font(TYPE_META)
                .color(if state.update_info.is_some() {
                    p.ramps[3]
                } else {
                    p.muted
                })
                .wrap()
                .w_full(),
        );
    }
    let updates_card = p.float_shadow(updates_inner, 2, None);

    let content = col()
        .w_full()
        .padding(16.0)
        .pb(28.0)
        .gap(12.0)
        .child(appearance_card)
        .child(themes_card)
        .child(role_colors_card(state, p))
        .child(local_model_card(state, p))
        .child(recommendations_card(state, p))
        .child(filters_card)
        .child(layout_card)
        .child(data_card)
        .child(updates_card)
        .child(
            el().w_full().pt(2.0).center().child(
                text(format!("HK · v{}", env!("CARGO_PKG_VERSION")))
                    .font(TYPE_META)
                    .color(p.subtle),
            ),
        );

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
                    .key("settings-scroll")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(content),
            ),
        3,
        None,
    )
}
