#![forbid(unsafe_code)]

use hk::hn::{self, Client, Feed, Item};
use hk::state::*;
use hk::theme::*;
use rune::color::Color;
use rune::prefs::Prefs;
use rune::tok::{TextStyle, motion};
use rune::{
    App, AppSpec, Chrome, Cursor, Cx, El, Icon, ImageCache, Key, KeyEvent, ScrollSpec,
    SecretInput, SurfaceFit, TextEdit, Transition, Tx, col, el, icon, row, secret_input, spacer,
    text, text_input,
};
use std::sync::atomic::Ordering;







// Positioned `.cycle()` dots avoid an objc2 type-code panic in Rune's macOS `dot_cycle.rs:173`.
fn spinner(size: f32, color: Color) -> El {
    let scale = size / 16.0;
    let d = 2.4 * scale;
    let r = d * 0.5;
    SPINNER_DOT_POSITIONS
        .iter()
        .fold(el().size(size, size), |root, &(x, y, phase)| {
            root.child(
                el().size(d, d)
                    .radius(r)
                    .fill(color)
                    .absolute(x * scale, y * scale)
                    .cycle(spinner_cycle(phase)),
            )
        })
}

fn skeleton_bar(width: Option<f32>, height: f32, radius: f32, phase: f32, p: &Palette) -> El {
    let base = el()
        .h(height)
        .radius(radius)
        .fill(p.surface3)
        .cycle(skeleton_cycle(phase));
    match width {
        Some(w) => base.w_frac(w),
        None => base.w_full(),
    }
}

static HK_LOGO_ICON: Icon = Icon {
    name: "hk-logo",
    view: 24.0,
    body: r#"<path d="M5.8 5.8V18.2M18.2 5.8V18.2M5.8 13.4L12 7.8L18.2 13.4" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

fn hn_logo(size: f32, p: &Palette) -> El {
    let badge_bg = if p.dark { p.surface2 } else { p.text };
    let ink = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    let logo = el()
        .size(size, size)
        .radius((size * 0.28).round())
        .fill(badge_bg)
        .center()
        .child(icon(&HK_LOGO_ICON, size).color(ink));
    p.float_shadow(logo, 1, None)
}

fn upvote_chip(
    key: String,
    label: String,
    upvoted: bool,
    busy: bool,
    p: &Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let peach = p.ramps[5];
    let bg = if upvoted {
        p.mix(p.surface2, peach, if p.dark { 0.26 } else { 0.18 })
    } else {
        p.surface2
    };
    let fg = if upvoted { peach } else { p.muted };
    let hover_bg = p.hover_surface(bg, upvoted.then_some(peach));
    let press_bg = p.press_surface(bg, upvoted.then_some(peach));
    let chip = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .h(22.0)
        .px(7.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .fill(bg)
        .hover_fill(hover_bg)
        .press_fill(press_bg)
        .press_scale(0.95)
        .on_press(move |state: &mut State| on_press(state))
        .child(if busy {
            spinner(10.0, fg)
        } else {
            text(label).font(TYPE_META).color(fg)
        });
    p.float_shadow(chip, 1, upvoted.then_some(peach))
}

fn form_field(
    key: &str,
    placeholder: &str,
    edit: &TextEdit,
    multiline: bool,
    p: &Palette,
    on_edit: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
    on_submit: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let mut input = text_input(edit, TYPE_BODY)
        .key(key)
        .label(placeholder)
        .placeholder(placeholder, p.subtle)
        .color(p.text)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .on_edit(on_edit)
        .on_submit(on_submit);
    if !multiline {
        input = input.single_line();
    }
    let box_el = el()
        .w_full()
        .min_h(if multiline { 82.0 } else { 36.0 })
        .px(12.0)
        .py(if multiline { 10.0 } else { 8.0 })
        .radius(10.0)
        .fill(p.surface1)
        .child(input);
    p.float_shadow(box_el, 1, None)
}

fn view_login_panel(state: &State, panel_w: f32, p: &Palette) -> El {
    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, p.ramps[5], if p.dark { 0.08 } else { 0.06 }))
            .child(hn_logo(20.0, p))
            .child(text("Sign in to HN").font(TYPE_LABEL).color(p.text))
            .child(spacer())
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mut card = col()
        .w_full()
        .padding(18.0)
        .gap(12.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(
            text("Connect your Hacker News account")
                .font(TYPE_HEADING)
                .color(p.text)
                .wrap()
                .w_full(),
        )
        .child(
            text("Sign in to upvote stories, reply to threads, and submit new posts. Only the session cookie is kept locally — your password is never saved.")
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("USERNAME").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "login-username",
                    "pg",
                    &state.login_user,
                    false,
                    p,
                    |s| &mut s.login_user,
                    |s, _| s.submit_login(),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("PASSWORD").font(TYPE_SECTION).color(p.subtle))
                .child(p.float_shadow(
                    el().w_full()
                        .min_h(36.0)
                        .px(12.0)
                        .py(8.0)
                        .radius(10.0)
                        .fill(p.surface1)
                        .child(
                            secret_input(&state.login_pw, TYPE_BODY)
                                .key("login-password")
                                .label("Password")
                                .placeholder("••••••••", p.subtle)
                                .color(p.text)
                                .w_full()
                                .on_secret_edit(|s: &mut State| &mut s.login_pw)
                                .on_submit(|s: &mut State, _| s.submit_login()),
                        ),
                    1,
                    None,
                )),
        );

    if let Some(err) = &state.auth_error {
        card = card.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap().w_full());
    }
    if let Some(msg) = &state.auth_status {
        card = card.child(text(msg.as_str()).font(TYPE_META).color(p.ramps[3]).wrap().w_full());
    }

    let mut actions = row().w_full().gap(8.0).items_center().child(pill_button(
        "submit-login",
        if state.auth_busy { "Signing in…" } else { "Sign in" },
        true,
        Some(p.ramps[5]),
        p,
        |s, _| s.submit_login(),
    ));
    if state.auth_busy {
        actions = actions.child(spinner(14.0, p.ramps[5]));
    }
    card = card.child(actions);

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
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .padding(18.0)
                    .child(p.float_shadow(card, 2, None)),
            ),
        3,
        None,
    )
}

fn view_submit_panel(state: &State, panel_w: f32, p: &Palette) -> El {
    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, p.ramps[3], if p.dark { 0.08 } else { 0.06 }))
            .child(hn_logo(20.0, p))
            .child(text("New post").font(TYPE_LABEL).color(p.text))
            .child(spacer())
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mut card = col()
        .w_full()
        .padding(18.0)
        .gap(12.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(
            text("Submit to Hacker News")
                .font(TYPE_HEADING)
                .color(p.text)
                .wrap()
                .w_full(),
        )
        .child(
            text("Share a link or leave URL blank to create an Ask / text post.")
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("TITLE").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "submit-title",
                    "Show HN: Something cool",
                    &state.submit_title,
                    false,
                    p,
                    |s| &mut s.submit_title,
                    |s, _| s.submit_new_post(),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("URL (OPTIONAL)").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "submit-url",
                    "https://…",
                    &state.submit_url,
                    false,
                    p,
                    |s| &mut s.submit_url,
                    |s, _| s.submit_new_post(),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("TEXT (OPTIONAL)").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "submit-text",
                    "Add context for discussion…",
                    &state.submit_text,
                    true,
                    p,
                    |s| &mut s.submit_text,
                    |_, _| {},
                )),
        );

    if let Some(err) = &state.submit_error {
        card = card.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap().w_full());
    }
    if let Some(msg) = &state.submit_status {
        card = card.child(text(msg.as_str()).font(TYPE_META).color(p.ramps[3]).wrap().w_full());
    }

    let mut actions = row().w_full().gap(8.0).items_center().child(pill_button(
        "submit-post-btn",
        if state.submit_busy { "Submitting…" } else { "Submit post" },
        true,
        Some(p.ramps[3]),
        p,
        |s, _| s.submit_new_post(),
    ));
    if state.submit_busy {
        actions = actions.child(spinner(14.0, p.ramps[3]));
    }
    card = card.child(actions);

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
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(col().w_full().padding(18.0).child(p.float_shadow(card, 2, None))),
            ),
        3,
        None,
    )
}

fn setting_toggle_row(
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

fn theme_swatch_card(preset: ThemePreset, selected: bool, dark: bool, p: &Palette) -> El {
    let preview = Palette::for_preset(dark, preset, false, true);
    let dots = [0usize, 2, 3, 5, 7].into_iter().fold(row().gap(4.0), |r, i| {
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
    p.float_shadow(card, if selected { 2 } else { 1 }, selected.then_some(p.accent))
}

fn color_swatch_dot(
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
        .fill(if selected { p.tint(color, 0.34) } else { p.transparent })
        .hover_fill(p.tint(color, 0.24))
        .center()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            on_press(s);
        })
        .child(
            el().size(if selected { 16.0 } else { 14.0 }, if selected { 16.0 } else { 14.0 })
                .radius(8.0)
                .fill(color),
        );
    if selected {
        p.float_shadow(outer, 1, Some(color))
    } else {
        outer
    }
}

fn role_colors_card(state: &State, p: &Palette) -> El {
    let post_preview_color = state
        .settings
        .post_color
        .map(|i| p.ramps[i % p.ramps.len()])
        .unwrap_or(p.accent);
    let comment_preview_color = p.comment_role_color(0);
    let reply_preview_color = p.comment_role_color(1);

    let mut post_row = row().w_full().gap(4.0).items_center().flex_wrap().child(
        pill_button(
            "post-color-auto",
            "Auto",
            state.settings.post_color.is_none(),
            Some(p.accent),
            p,
            |s, tx| {
                tx.instant();
                s.update_settings(|st| st.post_color = None);
            },
        ),
    );
    for (idx, &c) in p.ramps.iter().enumerate() {
        post_row = post_row.child(color_swatch_dot(
            format!("post-color-{idx}"),
            c,
            state.settings.post_color == Some(idx),
            p,
            move |s| s.update_settings(|st| st.post_color = Some(idx)),
        ));
    }

    let comment_row = p
        .ramps
        .iter()
        .enumerate()
        .fold(row().w_full().gap(4.0).items_center().flex_wrap(), |r, (idx, &c)| {
            r.child(color_swatch_dot(
                format!("comment-color-{idx}"),
                c,
                state.settings.comment_color == idx,
                p,
                move |s| s.update_settings(|st| st.comment_color = idx),
            ))
        });

    let reply_row = p
        .ramps
        .iter()
        .enumerate()
        .fold(row().w_full().gap(4.0).items_center().flex_wrap(), |r, (idx, &c)| {
            r.child(color_swatch_dot(
                format!("reply-color-{idx}"),
                c,
                state.settings.reply_color == idx,
                p,
                move |s| s.update_settings(|st| st.reply_color = idx),
            ))
        });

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
                .child(el().w(2.0).h_full().radius(1.0).fill(p.tint(comment_preview_color, 0.55)))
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
            .child(text("POST, COMMENT & REPLY COLORS").font(TYPE_SECTION).color(p.subtle))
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

fn local_model_card(state: &State, p: &Palette) -> El {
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
        if state.ollama_busy { "Checking…" } else { "Detect models" },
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
        .child(text("LOCAL SUMMARIZER (OLLAMA)").font(TYPE_SECTION).color(p.subtle))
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
        card = card.child(text(status.as_str()).font(TYPE_META).color(p.muted).wrap().w_full());
    }
    p.float_shadow(card, 2, None)
}

fn recommendations_card(state: &State, p: &Palette) -> El {
    let strategy_row = RecStrategy::ALL.into_iter().fold(
        row().w_full().gap(6.0).flex_wrap(),
        |r, strategy| {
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
        },
    );

    let strictness_row = RecStrictness::ALL.into_iter().fold(
        row().w_full().gap(6.0).flex_wrap(),
        |r, level| {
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
        },
    );

    let window_row = [(14u32, "14 days", "rec-win-14"), (45, "45 days", "rec-win-45"), (90, "90 days", "rec-win-90")]
        .into_iter()
        .fold(row().w_full().gap(6.0).flex_wrap(), |r, (days, label, key)| {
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
        });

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
                    .child(text(stats_line).font(TYPE_META).color(p.subtle).wrap().grow(1.0).shrink())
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

fn view_settings_panel(state: &State, panel_w: f32, system_dark: bool, p: &Palette) -> El {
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
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mode_row = AppearanceMode::ALL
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

    let font_row = FontScale::ALL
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
        data_inner = data_inner.child(text(status.as_str()).font(TYPE_META).color(p.ramps[3]).wrap().w_full());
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
                    .child(text("Muted keywords or domains").font(TYPE_LABEL).color(p.text))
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
            if state.update_busy { "Checking…" } else { "Check updates" },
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
                .color(if state.update_info.is_some() { p.ramps[3] } else { p.muted })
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
            el().w_full()
                .pt(2.0)
                .center()
                .child(text(format!("HK · v{}", env!("CARGO_PKG_VERSION"))).font(TYPE_META).color(p.subtle)),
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
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(content),
            ),
        3,
        None,
    )
}

fn card_skeleton(key: String, thumb_h: f32, show_thumbs: bool, phase: f32, p: &Palette) -> El {
    let mut card = col()
        .key(key)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(10.0)
        .gap(10.0)
        .radius(14.0)
        .fill(p.surface1);
    if show_thumbs {
        card = card.child(
            el().key("skel-thumb")
                .w_full()
                .h(thumb_h)
                .radius(10.0)
                .fill(p.surface2)
                .cycle(skeleton_cycle(phase)),
        );
    }
    let card = card.child(
        row()
            .key("skel-meta")
            .w_full()
            .gap(10.0)
            .items_start()
                .child(
                    el().size(28.0, 28.0)
                        .radius(14.0)
                        .fill(p.surface3)
                        .cycle(skeleton_cycle(phase + 0.08)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(6.0)
                        .child(skeleton_bar(Some(0.92), 13.0, 5.0, phase + 0.1, p))
                        .child(skeleton_bar(Some(0.55), 11.0, 4.0, phase + 0.16, p)),
                ),
        );
    p.float_shadow(card, 2, None)
}

fn comment_skeletons(count: usize, p: &Palette) -> El {
    (0..count).fold(col().w_full().gap(10.0), |list, i| {
        let phase = i as f32 * 0.14;
        let item = col()
            .key(format!("comment-skel-{i}"))
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(p.surface2)
            .child(skeleton_bar(Some(0.32), 10.0, 4.0, phase, p))
            .child(skeleton_bar(None, 12.0, 5.0, phase + 0.06, p))
            .child(skeleton_bar(Some(0.76), 12.0, 5.0, phase + 0.12, p));
        list.child(p.float_shadow(item, 2, None))
    })
}

static FOR_YOU_ICON: Icon = Icon {
    name: "for-you",
    view: 24.0,
    body: r#"<path d="M10.4 3.4C11.2 8.1 13.9 10.8 18.6 11.6C13.9 12.4 11.2 15.1 10.4 19.8C9.6 15.1 6.9 12.4 2.2 11.6C6.9 10.8 9.6 8.1 10.4 3.4Z" fill="currentColor"/><path d="M18.6 2.8C19.0 4.6 19.9 5.5 21.7 5.9C19.9 6.3 19.0 7.2 18.6 9.0C18.2 7.2 17.3 6.3 15.5 5.9C17.3 5.5 18.2 4.6 18.6 2.8Z" fill="currentColor" opacity="0.72"/>"#,
};

fn for_you_nav(state: &State, compact: bool, p: &Palette) -> El {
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
        Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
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
            el().size(if compact { 18.0 } else { 22.0 }, if compact { 18.0 } else { 22.0 })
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
    p.float_shadow(card, if active { 2 } else { 1 }, (active && enabled).then_some(badge_accent))
}

fn nav_row(
    key: &str,
    label: &str,
    badge: Option<String>,
    active: bool,
    compact: bool,
    p: &Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let mut r = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(if compact { 23.0 } else { 32.0 })
        .px(10.0)
        .items_center()
        .radius(9.0)
        .fill(if active { p.accent_bg } else { p.transparent })
        .hover_fill(if active { p.accent_bg } else { p.surface2 })
        .press_fill(p.surface3)
        .motion(motion::SNAPPY)
        .on_press(move |state: &mut State, _tx: &mut Tx| {
            on_press(state);
        })
        .child(
            text(label)
                .font(TYPE_LABEL)
                .color(if active { p.accent } else { p.muted })
                .truncate()
                .shrink(),
        );
    if let Some(count) = badge {
        r = r.child(spacer()).child(
            text(count)
                .font(TYPE_META)
                .color(if active { p.accent } else { p.subtle }),
        );
    }
    if active {
        p.float_shadow(r, 1, Some(p.accent))
    } else {
        r
    }
}

fn pill_button(
    key: &str,
    label: &str,
    primary: bool,
    tint: Option<Color>,
    p: &Palette,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let accent = tint.unwrap_or(p.accent);
    let bg = if primary {
        p.mix(p.surface2, accent, if p.dark { 0.20 } else { 0.14 })
    } else {
        p.surface2
    };
    let hover_bg = p.hover_surface(bg, primary.then_some(accent));
    let press_bg = p.press_surface(bg, primary.then_some(accent));
    let btn = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_fit()
        .h(30.0)
        .px(12.0)
        .items_center()
        .radius(9.0)
        .fill(bg)
        .hover_fill(hover_bg)
        .press_fill(press_bg)
        .press_scale(0.96)
        .on_press(on_press)
        .child(
            text(label)
                .font(TYPE_LABEL)
                .color(if primary { accent } else { p.text }),
        );
    p.float_shadow(btn, 1, primary.then_some(accent))
}

fn avatar_el(
    domain: &str,
    slot: Option<&MediaSlot>,
    accent: Color,
    size: f32,
    radius: f32,
    p: &Palette,
) -> El {
    if let Some(px) = slot.and_then(MediaSlot::pixels) {
        let img = el()
            .size(size, size)
            .radius(radius)
            .clip_rounded(radius)
            .pixels_fit(px, SurfaceFit::Fill);
        return p.float_shadow(img, 1, None);
    }
    let initial = domain
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "•".to_owned());
    let badge = el()
        .size(size, size)
        .radius(radius)
        .fill(p.mix(p.surface2, accent, if p.dark { 0.20 } else { 0.14 }))
        .center()
        .child(
            text(initial)
                .font(TextStyle::new((size * 0.48).round(), 700.0))
                .color(accent),
        );
    p.float_shadow(badge, 1, Some(accent))
}

fn story_kicker(story: &Item) -> &str {
    let t = story.title.as_str();
    if t.starts_with("Ask HN:") {
        "ASK HN"
    } else if t.starts_with("Show HN:") {
        "SHOW HN"
    } else if t.starts_with("Tell HN:") {
        "TELL HN"
    } else if story.external_url().is_none() {
        "DISCUSSION"
    } else {
        story.domain()
    }
}

fn thumbnail_el(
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
        .child(row().w_full().items_center().child(badge_chip).child(spacer()))
        .child(spacer())
        .child(
            row()
                .w_full()
                .items_end()
                .child(spacer())
                .child(
                    text(initial)
                        .font(TextStyle::new(48.0, 800.0))
                        .color(p.tint(accent, if p.dark { 0.34 } else { 0.26 })),
                ),
        );
    p.float_shadow(tile, 0, active.then_some(accent))
}

fn story_card(index: usize, story: &Item, thumb_h: f32, state: &State, p: &Palette) -> El {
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
        .padding(if state.settings.compact_cards { 8.0 } else { 10.0 })
        .gap(if state.settings.compact_cards { 8.0 } else { 10.0 })
        .radius(14.0)
        .fill(card_bg)
        .hover_fill(card_hover)
        .press_fill(p.surface3)
        .on_press(move |state: &mut State, _tx: &mut Tx| {
            state.select_story(index);
        });
    if show_thumbs {
        card = card.child(thumbnail_el(story, meta, fav, accent, thumb_h, 10.0, active, p).key("thumb"));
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

fn spotlight_card(index: usize, story: &Item, state: &State, p: &Palette) -> El {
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
    header = header
        .child(spacer())
        .child(text(story_kicker(story)).font(TYPE_META).color(p.subtle).truncate());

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
            if state.settings.compact_cards { 150.0 } else { 220.0 },
            12.0,
            selected,
            p,
        ));
    }
    card = card
        .child(text(story.title.as_str()).font(title_style).color(p.text).wrap().max_lines(3).w_full())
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
                .child(text(format!("{} comments", story.descendants)).font(TYPE_META).color(p.subtle))
                .child(text(hn::relative_time(story.time, state.now_secs)).font(TYPE_META).color(p.subtle)),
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
                    if liked { "More like this ✓" } else { "More like this" },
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
    p.float_shadow(card, if selected { 3 } else { 2 }, selected.then_some(accent))
}

fn render_comment_node(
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
                .label(if is_collapsed { "Expand comment" } else { "Collapse comment" })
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
                format!("▾ Hide {count} {}", if count == 1 { "reply" } else { "replies" })
            } else {
                format!("▸ {count} {}", if count == 1 { "reply" } else { "replies" })
            };
            let toggle_bg = p.mix(p.surface3, c_accent, if p.dark { 0.14 } else { 0.10 });
            action_row = action_row.child(p.float_shadow(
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
            ));
        }
        if depth < MAX_REPLY_DEPTH {
            let reply_bg = if is_replying { p.accent_bg } else { p.surface3 };
            action_row = action_row.child(p.float_shadow(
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
            ));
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
                reply_box = reply_box.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap());
            }
            let cid = comment.id;
            let mut send_row = row().gap(8.0).items_center().child(pill_button(
                "send-reply",
                if state.reply_busy { "Sending…" } else { "Send reply" },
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
                        .fill(if is_op { c_accent } else { p.tint(c_accent, 0.72) }),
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
                .child(el().w(1.5).h_full().radius(0.75).fill(p.tint(c_accent, 0.50)))
                .child(col().grow(1.0).shrink().min_w(0.0).child(comment_skeletons(1, p)))
                .transition(Transition::opacity().springs(motion::pair::SNAP)),
        );
    } else if let Some(children) = state.replies.get(&comment.id)
        && !children.is_empty()
    {
        let child_list = children.iter().fold(col().grow(1.0).shrink().min_w(0.0).gap(8.0), |col_el, rep| {
            col_el.child(render_comment_node(rep, story_author, depth + 1, state, p))
        });
        thread = thread.child(
            row()
                .key(format!("replies-of-{}", comment.id))
                .w_full()
                .pl(12.0)
                .gap(10.0)
                .child(el().w(1.5).h_full().radius(0.75).fill(p.tint(c_accent, 0.50)))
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

fn view_side_panel(state: &State, compact: bool, panel_w: f32, p: &Palette) -> El {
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
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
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
    let mut article = col().w_full().gap(14.0);
    if has_good_thumb || (meta.is_none() && story.external_url().is_some()) {
        article = article.child(thumbnail_el(
            story,
            meta,
            fav,
            accent,
            if compact { 160.0 } else { 208.0 },
            10.0,
            false,
            p,
        ));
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
        .child(
            text(byline)
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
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
                    .child(text(why.as_str()).font(TYPE_META).color(p.text).wrap().w_full()),
                1,
                None,
            ),
        );
    }

    if let Some(summary) = meta.and_then(|m| m.summary.as_deref()) {
        let source = meta
            .and_then(|m| m.summary_source.as_deref())
            .unwrap_or("excerpt");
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
                            .child(text(source).font(TYPE_META).color(p.subtle))
                            .child(if state.settings.use_local_model
                                && source == "excerpt"
                                && story.external_url().is_some()
                            {
                                pill_button(
                                    "summarize-local",
                                    "Summarize",
                                    false,
                                    Some(accent),
                                    p,
                                    |s, _| {
                                        if let Some(st) = s.selected_story().cloned() {
                                            s.upgrade_summary_for_story(&st);
                                        }
                                    },
                                )
                            } else {
                                el()
                            }),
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

    if let Some(raw_text) = story.text.as_deref() {
        let decoded = hn::plain_text(raw_text);
        if !decoded.is_empty() {
            article = article.child(
                p.float_shadow(
                    el().w_full()
                        .padding(14.0)
                        .radius(12.0)
                        .fill(p.surface2)
                        .child(
                            text(decoded)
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
        }
    }

    let mut discussion_header = row()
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
            if state.comment_busy { "Posting…" } else { "Post comment" },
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
                    .child(pill_button("retry-comments", "Retry", false, None, p, |state, tx| {
                        tx.instant();
                        if let Some(id) = state.selected_story().map(|s| s.id) {
                            state.load_comments(id, true);
                        }
                    })),
                2,
                Some(p.danger),
            ),
        );
    } else if state.comments.is_empty() {
        if state.loading_comments {
            article = article.child(comment_skeletons(3, p));
        } else {
            let msg = if story.descendants == 0 {
                "No comments yet."
            } else {
                "No top-level comments available."
            };
            article = article.child(text(msg).font(TYPE_BODY).color(p.subtle).wrap().w_full());
        }
    } else {
        let mut comments = state.comments.iter().fold(col().w_full().gap(12.0), |list, comment| {
            list.child(render_comment_node(comment, &story.by, 0, state, p))
        });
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
                        if !far { state.load_more_comments() } else { false }
                    })
                    .child(col().w_full().padding(18.0).pb(28.0).child(article)),
            ),
        3,
        None,
    )
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let system_dark = cx.system_dark();
    let p = Palette::for_settings(system_dark, &state.settings);
    let [top, right, bottom, left] = cx.safe_area();
    let (win_w, _) = cx.window_size();
    let compact = win_w < 920.0;
    let sidebar_w = if compact { 136.0 } else { 176.0 };
    let panel_open = state.panel != PanelMode::None
        && (state.panel != PanelMode::Story || state.selected_story().is_some());
    let panel_w = if !panel_open {
        0.0
    } else if compact {
        300.0
    } else if win_w < 1180.0 {
        360.0
    } else {
        430.0
    };
    let pad = if compact { 8.0 } else { 12.0 };
    let feed_w = (win_w - sidebar_w - panel_w - pad * 3.0).max(260.0);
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

    let feeds = Feed::ALL
        .iter()
        .copied()
        .fold(col().w_full().gap(if compact { 1.0 } else { 2.0 }), |items, feed| {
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
        });

    let mut sidebar_body = col()
        .grow(1.0)
        .w_full()
        .pt(if compact { 0.0 } else { 8.0 })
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
                .child(nav_row("sign-out", "Sign out", None, false, compact, &p, |state| {
                    state.sign_out();
                })),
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
        sidebar_body = sidebar_body.child(
            el().px(if compact { 6.0 } else { 8.0 })
                .w_full()
                .child(pill_button(
                    "sidebar-update",
                    &label,
                    true,
                    Some(p.ramps[3]),
                    &p,
                    move |_, tx| {
                        let _ = tx.open_url(&url);
                    },
                )),
        );
    }

    if !compact {
        sidebar_body = sidebar_body.child(
            el().px(10.0).child(
                text("j/k move · esc close\nb save · r refresh")
                    .font(TYPE_META)
                    .color(p.subtle),
            ),
        );
    }

    let sidebar = p.float_shadow(
        col()
            .key("sidebar")
            .w(sidebar_w)
            .h_full()
            .radius(16.0)
            .fill(p.surface1)
            .child(
                el().key("titlebar-drag")
                    .w_full()
                    .h(48.0)
                    .window_drag(),
            )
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
                    .placeholder(if compact { "Search…" } else { "Search stories…" }, p.subtle)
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
            spinner(14.0, p.accent)
                .key("feed-spinner")
                .transition(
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
        feed_header_row.child(pill_button("refresh", "Refresh", false, None, &p, |state, _tx| {
            state.refresh();
        })),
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
                    .child(pill_button("retry", "Retry", false, None, &p, |state, tx| {
                        tx.instant();
                        state.refresh();
                    })),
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
                Mode::Bookmarks => "No saved stories yet. Bookmark any story to read it later.".to_owned(),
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
                Mode::Feed(_) => "No stories loaded. Press Refresh to fetch from Hacker News.".to_owned(),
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
        let has_spotlight = matches!(state.mode, Mode::Feed(Feed::Top) | Mode::ForYou)
            && visible_stories.len() > 1;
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
                    if !far { state.load_more_stories() } else { false }
                })
                .child(feed_content),
        );

    let mut root = row()
        .w_full()
        .h_full()
        .pt(top + pad)
        .pb(bottom + pad)
        .pl(left + pad)
        .pr(right + pad)
        .gap(pad)
        .fill(p.canvas)
        .child(sidebar)
        .child(feed_pane);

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
        root = root.child(panel_el);
    }

    root
}

fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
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

fn poll(state: &mut State, _: f64, tx: &mut Tx) -> bool {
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
                    if let Some(story) = state.stories.iter().find(|story| story.id == item_id).cloned() {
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
                                            .items_cached(&kids[..kids.len().min(REPLIES_LIMIT)], false)
                                            .unwrap_or_default();
                                        let _ = tx.send(StreamMsg::RepliesLoaded { parent_id, items });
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
                            format!("Ollama connected · {count} local {} ready", if count == 1 { "model" } else { "models" })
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
                            state.update_status = Some(format!("Update {} available", info.tag_name));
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

    if let Some(Err(error)) = state.writes.take() {
        state.stories_error = Some(format!("Could not save state: {error}"));
        changed = true;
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

fn main() {
    let spec = AppSpec {
        min_size: Some((720.0, 520.0)),
        setup: Some(|state: &mut State, waker| {
            state.preview_req.set_waker(waker.clone());
            state.writes.set_waker(waker.clone());
            state.image_cache = Some(ImageCache::new(waker.clone()));
            state.waker = Some(waker);
        }),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("HK", (1280.0, 820.0), || unreachable!(), view)
    };
    let app = App::new(spec).chrome(Chrome {
        full_size_content: true,
        traffic_lights: Some((26.0, 28.0)),
        drag_regions: false,
    });
    let handle = app.handle();
    app.init(|| State::from_prefs(Prefs::open(APP_ID)))
        .on_ready(move |_| {
            handle.update(|state, tx| {
                tx.instant();
                state.load_feed(Feed::Top, false);
                state.check_for_updates();
            })
        })
        .run();
}
