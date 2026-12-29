use hk::hn::{ArticlePreview, Feed, Item};
use hk::state::{Mode, PanelMode, SortBy, State, bookmarks_export_json, story_visible};
use rune::prefs::Prefs;

fn make_item(
    id: u64,
    kind: &str,
    title: &str,
    url: Option<&str>,
    score: u32,
    descendants: u32,
) -> Item {
    Item {
        id,
        kind: kind.to_owned(),
        title: title.to_owned(),
        by: "tester".to_owned(),
        url: url.map(str::to_owned),
        text: None,
        score,
        descendants,
        time: None,
        kids: Vec::new(),
        deleted: false,
        dead: false,
    }
}

#[test]
fn story_visibility_filters_jobs_and_muted_terms() {
    let job = make_item(
        1,
        "job",
        "Acme is hiring",
        Some("https://acme.example/jobs"),
        1,
        0,
    );
    let story = make_item(
        2,
        "story",
        "New Crypto Wallet Guide",
        Some("https://blog.example.org/post"),
        42,
        5,
    );

    assert!(!story_visible(&job, &Mode::Feed(Feed::Top), true, ""));
    assert!(story_visible(&job, &Mode::Feed(Feed::Jobs), true, ""));
    assert!(story_visible(&job, &Mode::Feed(Feed::Top), false, ""));

    assert!(!story_visible(
        &story,
        &Mode::Feed(Feed::Top),
        false,
        "crypto, pdf"
    ));
    assert!(!story_visible(
        &story,
        &Mode::Feed(Feed::Top),
        false,
        "EXAMPLE.ORG"
    ));

    let mut body_story = story.clone();
    body_story.text = Some("A detailed discussion of database systems".to_owned());
    assert!(!story_visible(
        &body_story,
        &Mode::Feed(Feed::Top),
        false,
        "database"
    ));
    assert!(story_visible(&story, &Mode::Feed(Feed::Top), false, "rust"));
}

#[test]
fn bookmarks_export_formats_json() {
    assert_eq!(bookmarks_export_json(&[10, 42]), "[10,42]");
    assert_eq!(bookmarks_export_json(&[]), "[]");
}

#[test]
fn sort_by_and_mode_titles() {
    assert_eq!(SortBy::Rank.label(), "Sort: Rank");
    assert_eq!(SortBy::Rank.next(), SortBy::Score);
    assert_eq!(SortBy::Score.next(), SortBy::Comments);
    assert_eq!(SortBy::Comments.next(), SortBy::Rank);

    assert_eq!(Mode::Feed(Feed::Top).title(), "Top");
    assert_eq!(Mode::Search("rust".to_owned()).title(), "Search: rust");
    assert_eq!(Mode::Bookmarks.title(), "Bookmarks");
    assert_eq!(Mode::Upvoted.title(), "Upvoted");
}

#[test]
fn state_sorting_pagination_and_panel_transitions() {
    let mut state = State::from_prefs(Prefs::memory());
    state.story_ids = vec![3, 1, 2, 4, 5];
    state.stories = vec![
        make_item(1, "story", "A", None, 10, 50),
        make_item(2, "story", "B", None, 99, 5),
        make_item(3, "story", "C", None, 25, 20),
    ];
    state.stories_offset = 3;
    assert!(state.has_more_stories());

    state.sort_by = SortBy::Score;
    state.sort_stories();
    assert_eq!(
        state.stories.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![2, 3, 1]
    );

    state.sort_by = SortBy::Comments;
    state.sort_stories();
    assert_eq!(
        state.stories.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![1, 3, 2]
    );

    state.sort_by = SortBy::Rank;
    state.sort_stories();
    assert_eq!(
        state.stories.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![3, 1, 2]
    );

    state.select_story(0);
    assert_eq!(state.panel, PanelMode::Story);
    assert!(state.scroll_reader_top);
    assert!(state.read_ids.contains(&3));

    state.open_settings();
    assert_eq!(state.panel, PanelMode::Settings);
    assert!(state.scroll_settings_top);

    state.session = None;
    state.open_submit();
    assert_eq!(state.panel, PanelMode::Login);

    state.close_panel();
    assert_eq!(state.panel, PanelMode::None);
    assert_eq!(state.selected, None);

    state.toggle_collapse_comment(42);
    assert!(state.collapsed_comments.contains(&42));
    state.toggle_collapse_comment(42);
    assert!(!state.collapsed_comments.contains(&42));
    assert!(!state.any_input_focused());
}

#[test]
fn unbookmark_forgets_bookmark_without_recording_less_like_this() {
    use hk::recommend::Signal;

    let mut state = State::from_prefs(Prefs::memory());
    state.stories = vec![make_item(
        99,
        "story",
        "Rust compiler borrow checker notes",
        Some("https://blog.rust-lang.org/borrow"),
        120,
        40,
    )];
    state.selected = Some(0);

    state.toggle_bookmark();
    let store = state.recommendation_store.as_ref().unwrap();
    assert!(store.signal_ids(Signal::Bookmark).unwrap().contains(&99));
    assert!(
        !store
            .signal_ids(Signal::LessLikeThis)
            .unwrap()
            .contains(&99)
    );

    state.toggle_bookmark();
    let store = state.recommendation_store.as_ref().unwrap();
    assert!(!store.signal_ids(Signal::Bookmark).unwrap().contains(&99));
    assert!(
        !store
            .signal_ids(Signal::LessLikeThis)
            .unwrap()
            .contains(&99)
    );
}

#[test]
fn hide_recommendation_item_updates_list_and_closes_panel() {
    use hk::recommend::Signal;

    let mut state = State::from_prefs(Prefs::memory());
    state.mode = Mode::ForYou;
    state.panel = PanelMode::Story;
    state.stories = vec![
        make_item(10, "story", "First", None, 10, 1),
        make_item(20, "story", "Second", None, 20, 2),
    ];
    state.story_ids = vec![10, 20];
    state.selected = Some(0);

    state.hide_recommendation_item(10, Signal::LessLikeThis);
    assert_eq!(
        state.stories.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![20]
    );
    assert_eq!(state.selected, None);
    assert_eq!(state.panel, PanelMode::None);
    assert!(
        state
            .recommendation_store
            .as_ref()
            .unwrap()
            .signal_ids(Signal::LessLikeThis)
            .unwrap()
            .contains(&10)
    );
}

#[test]
fn clear_bookmarks_removes_saved_items_and_bookmark_signals() {
    use hk::recommend::Signal;

    let mut state = State::from_prefs(Prefs::memory());
    state.mode = Mode::Bookmarks;
    state.panel = PanelMode::Story;
    state.stories = vec![make_item(55, "story", "Saved story", None, 40, 10)];
    state.story_ids = vec![55];
    state.bookmarks = vec![55];
    state.selected = Some(0);
    state.save_recommendation_story(&state.stories[0].clone());
    state.recommendation_feedback(55, Signal::Bookmark);
    assert_eq!(state.recommendation_stats.bookmarks, 1);

    state.clear_bookmarks();
    assert!(state.bookmarks.is_empty());
    assert!(state.stories.is_empty());
    assert!(state.story_ids.is_empty());
    assert_eq!(state.selected, None);
    assert_eq!(state.panel, PanelMode::None);
    assert_eq!(state.recommendation_stats.bookmarks, 0);
    assert!(
        !state
            .recommendation_store
            .as_ref()
            .unwrap()
            .signal_ids(Signal::Bookmark)
            .unwrap()
            .contains(&55)
    );
}

#[test]
fn toggle_more_like_this_persists_signal_and_clears_less_like_this() {
    use hk::recommend::Signal;

    let mut state = State::from_prefs(Prefs::memory());
    state.stories = vec![make_item(
        77,
        "story",
        "Distributed consensus notes",
        Some("https://systems.example/raft"),
        80,
        25,
    )];
    state.recommendation_feedback(77, Signal::LessLikeThis);

    state.toggle_more_like_this(77);
    let store = state.recommendation_store.as_ref().unwrap();
    assert!(state.more_like_ids.contains(&77));
    assert!(
        store
            .signal_ids(Signal::MoreLikeThis)
            .unwrap()
            .contains(&77)
    );
    assert!(
        !store
            .signal_ids(Signal::LessLikeThis)
            .unwrap()
            .contains(&77)
    );
    assert_eq!(state.recommendation_stats.more_like, 1);

    state.toggle_more_like_this(77);
    let store = state.recommendation_store.as_ref().unwrap();
    assert!(!state.more_like_ids.contains(&77));
    assert!(
        !store
            .signal_ids(Signal::MoreLikeThis)
            .unwrap()
            .contains(&77)
    );
    assert_eq!(state.recommendation_stats.more_like, 0);
}

#[test]
fn preserves_current_model_summary_and_allows_model_change_overwrite() {
    let mut state = State::from_prefs(Prefs::memory());
    let item = make_item(
        71,
        "story",
        "Compiler notes",
        Some("https://example.com/p"),
        10,
        1,
    );
    let store = state.recommendation_store.as_mut().unwrap();
    store.save_item(&item, 1).unwrap();
    let model_summary = "A clear model summary about compiler internals and optimization passes.";
    store
        .update_summary_with_source(71, model_summary, &hk::hn::model_summary_source("qwen"), 2)
        .unwrap();
    state.settings.local_model = Some("qwen".to_owned());

    let excerpt_preview = ArticlePreview {
        summary: Some(
            "A different short excerpt that should not replace the model output.".to_owned(),
        ),
        summary_source: Some("excerpt".to_owned()),
        ..ArticlePreview::default()
    };
    state.store_card_meta(71, excerpt_preview.clone());
    let card = state.cards.get(&71).unwrap();
    assert_eq!(card.summary.as_deref(), Some(model_summary));
    assert_eq!(
        card.summary_source.as_deref(),
        Some(hk::hn::model_summary_source("qwen").as_str())
    );
    assert_eq!(
        state
            .recommendation_store
            .as_ref()
            .unwrap()
            .summary(71)
            .unwrap()
            .unwrap()
            .0,
        model_summary
    );

    state.settings.local_model = Some("llama".to_owned());
    state.store_card_meta(71, excerpt_preview);
    let card = state.cards.get(&71).unwrap();
    assert_eq!(
        card.summary.as_deref(),
        Some("A different short excerpt that should not replace the model output.")
    );
    assert_eq!(card.summary_source.as_deref(), Some("excerpt"));
}
