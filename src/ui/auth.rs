use super::*;

pub(crate) fn view_login_panel(state: &State, panel_w: f32, p: &Palette) -> El {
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
        card = card.child(
            text(err.as_str())
                .font(TYPE_META)
                .color(p.danger)
                .wrap()
                .w_full(),
        );
    }
    if let Some(msg) = &state.auth_status {
        card = card.child(
            text(msg.as_str())
                .font(TYPE_META)
                .color(p.ramps[3])
                .wrap()
                .w_full(),
        );
    }

    let mut actions = row().w_full().gap(8.0).items_center().child(pill_button(
        "submit-login",
        if state.auth_busy {
            "Signing in…"
        } else {
            "Sign in"
        },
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

pub(crate) fn view_submit_panel(state: &State, panel_w: f32, p: &Palette) -> El {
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
        card = card.child(
            text(err.as_str())
                .font(TYPE_META)
                .color(p.danger)
                .wrap()
                .w_full(),
        );
    }
    if let Some(msg) = &state.submit_status {
        card = card.child(
            text(msg.as_str())
                .font(TYPE_META)
                .color(p.ramps[3])
                .wrap()
                .w_full(),
        );
    }

    let mut actions = row().w_full().gap(8.0).items_center().child(pill_button(
        "submit-post-btn",
        if state.submit_busy {
            "Submitting…"
        } else {
            "Submit post"
        },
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
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(
                        col()
                            .w_full()
                            .padding(18.0)
                            .child(p.float_shadow(card, 2, None)),
                    ),
            ),
        3,
        None,
    )
}
