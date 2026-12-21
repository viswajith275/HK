# HK TODO

## Foundation
- [x] Create the project backlog and lock the initial implementation direction to Rune.
- [x] Add a reproducible Rust app scaffold pinned to a Rune revision.
- [x] Establish design tokens, typography, spacing, floating shadows, and motion rules (`DESIGN.md`).
- [x] Build the three-pane shell with floating sidebar, card grid feed, side panel, and search field.
- [x] Refine responsive pane behavior (`1280×820` desktop & `720×520` compact breakpoints, `0` overlaps).
- [x] Add typed Hacker News feed/item decoding, search, and comment loading.
- [x] Connect live feed/search results to Rune state with loading, skeleton, and error states.
- [x] Add CI workflow for macOS, Linux (X11 and Wayland), and Windows (`.github/workflows/ci.yml`).

## Hacker News data and reading
- [x] Add typed Hacker News API models and resilient threaded client with TTL cache and timeouts.
- [x] Load Top, Best, New, Ask, Show, and Jobs feeds with loading, empty, retry, and offline states.
- [x] Build on-demand infinite-scroll story list, selection, sorting controls, and keyboard navigation.
- [x] Load story details and threaded comments with collapse/expand, OP highlights, and inline replies.
- [x] Add Algolia search with query, sorting, and error states.
- [x] Add external link previews, thumbnail fallback scanning, low-res filtering, and optional local Ollama summaries (`Open ↗` launches browser; embedded WebView removed by request).

## Accounts and actions
- [x] Implement HN login/session handling with zeroized `SecretInput` password entry and session-cookie-only storage.
- [x] Add upvoting, posting comments, inline replies, story submission, bookmarks, and session `Upvoted` view.
- [x] Add persistent local bookmarks and a saved-story view.
- [x] Add copy link and bookmark JSON clipboard export.
- [x] Add filters for hiding job posts and user-configured muted keywords/domains.

## Polish and reliability
- [x] Add settings for appearance (`System`/`Dark`/`Light`), 12 dual-mode themes, role colors (`Posts`/`Comments`/`Replies`), shadows, thumbnails, density, text size, local model, cache clearing, and filters.
- [x] Add accessibility labels, focusable controls, and native Rune Reduce Motion support.
- [x] Add unit tests for decoding, HTML entities, URL/image extraction, Ollama model selection, cache clearing, token parsing, job/keyword filters, and bookmark export.
- [x] Add Rune headless preview scenes (`populated`, `grid`, `loading`, `error`, `login`, `submit`, `settings`, `mono`, `material`, `hn`, `yt`) and scripted interaction checks.
- [ ] Run and verify native text input, window/menu behavior, and performance on Windows and Linux runners (CI workflow added; needs runner execution).
- [x] Document install, features, keyboard shortcuts, and privacy in `README.md`.
- [ ] Package signed/notarized release binaries.

## Status
- Crates resolved and verified previously in offline builds; latest filter/`Upvoted`/export edits in `/Users/viswajith/Developer/HK` should be verified locally with `cargo test --offline && cargo build --offline` (this session's shell runner cwd is pinned to the old `/Users/viswajith/Developer/hackernews` path).
