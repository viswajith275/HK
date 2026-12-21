use hk::hn::{Feed, Item};
use hk::state::{
    Mode, PanelMode, SortBy, State, bookmarks_export_json, story_visible,
};
use rune::prefs::Prefs;

fn make_item(id: u64, kind: &str, title: &str, url: Option<&str>, score: u32, descendants: u32) -> Item {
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
    let job = make_item(1, "job", "Acme is hiring", Some("https://acme.example/jobs"), 1, 0);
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

    assert!(!story_visible(&story, &Mode::Feed(Feed::Top), false, "crypto, pdf"));
    assert!(!story_visible(&story, &Mode::Feed(Feed::Top), false, "EXAMPLE.ORG"));

    let mut body_story = story.clone();
    body_story.text = Some("A detailed discussion of database systems".to_owned());
    assert!(!story_visible(&body_story, &Mode::Feed(Feed::Top), false, "database"));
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
    let mut state = State::from_prefs(Prefs::open("dev.hk.test"));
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
    assert_eq!(state.stories.iter().map(|s| s.id).collect::<Vec<_>>(), vec![2, 3, 1]);

    state.sort_by = SortBy::Comments;
    state.sort_stories();
    assert_eq!(state.stories.iter().map(|s| s.id).collect::<Vec<_>>(), vec![1, 3, 2]);

    state.sort_by = SortBy::Rank;
    state.sort_stories();
    assert_eq!(state.stories.iter().map(|s| s.id).collect::<Vec<_>>(), vec![3, 1, 2]);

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
