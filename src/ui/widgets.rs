use super::*;

// Positioned `.cycle()` dots avoid an objc2 type-code panic in Rune's macOS `dot_cycle.rs:173`.
pub(crate) fn spinner(size: f32, color: Color) -> El {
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

pub(crate) fn skeleton_bar(
    width: Option<f32>,
    height: f32,
    radius: f32,
    phase: f32,
    p: &Palette,
) -> El {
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

pub(crate) fn hn_logo(size: f32, p: &Palette) -> El {
    let badge_bg = if p.dark { p.surface2 } else { p.text };
    let ink = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    let logo = el()
        .size(size, size)
        .radius((size * 0.28).round())
        .fill(badge_bg)
        .center()
        .child(icon(&HK_LOGO_ICON, size).color(ink));
    p.float_shadow(logo, 1, None)
}

pub(crate) fn upvote_chip(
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

pub(crate) fn form_field(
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

pub(crate) fn card_skeleton(
    key: String,
    thumb_h: f32,
    show_thumbs: bool,
    phase: f32,
    p: &Palette,
) -> El {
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

pub(crate) fn comment_skeletons(count: usize, p: &Palette) -> El {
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

pub(crate) fn nav_row(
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
        r = r
            .child(spacer())
            .child(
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

pub(crate) fn pill_button(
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

pub(crate) fn avatar_el(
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

pub(crate) fn story_kicker(story: &Item) -> &str {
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
