# HK TODO

## Foundation
- [x] Create the project backlog and lock the initial implementation direction to Rune.
- [x] Add a reproducible Rust app scaffold pinned to a Rune revision.
- [x] Establish initial dark design tokens, typography, spacing, borders, and motion rules.
- [x] Build the initial three-pane shell with feed, story selection, detail, and search field.
- [ ] Refine responsive pane behavior and verify Rune API usage in a successful build.
- [x] Add typed Hacker News feed/item decoding, search, and comment loading.
- [x] Connect live feed/search results to Rune state with loading and error states.
- [ ] Add CI builds for macOS, Windows, and Linux (X11 and Wayland).

## Hacker News data and reading
- [ ] Add typed Hacker News API models and resilient async client.
- [ ] Load Top, Best, New, Ask, Show, and Jobs feeds with loading, empty, retry, and offline states.
- [ ] Build virtualized story list, selection, sorting controls, and keyboard navigation.
- [ ] Load story details and threaded comments with collapse/expand and reply navigation.
- [ ] Add Algolia search with query, sort, and error states.
- [ ] Add external link preview and readable article mode.

## Accounts and actions
- [ ] Implement HN login/session handling and secure credential storage.
- [ ] Add voting, posting comments, story submission, favorites, and upvoted-story views.
- [x] Add persistent local bookmarks and a saved-story view.
- [ ] Add share/copy link and bookmark import/export.
- [ ] Add filters for hidden jobs and user-configured story exclusions.

## Polish and reliability
- [ ] Add settings for appearance, density, text size, feed behavior, and filters.
- [ ] Add accessibility labels, focus order, reduced-motion handling, and screen-reader checks.
- [ ] Add unit tests for decoding, filters, bookmarks, and account/network failures.
- [ ] Add Rune headless snapshots and scripted interaction coverage for primary flows.
- [ ] Verify native text input, window/menu behavior, blur fallback, and performance on all three OSes.
- [ ] Package signed/release builds and document install, privacy, and contribution steps.

## Current blockers
- [ ] Restore crates.io DNS/network access, resolve and pin dependencies, then compile the Rune shell.
- [ ] Validate layout, headless screenshots, and scripted interaction behavior once the app can build.
