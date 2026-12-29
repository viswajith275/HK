<p align="center">
  <img src="assets/hk-logo.svg" width="88" height="88" alt="HK logo" />
</p>

<h1 align="center">HK</h1>

<p align="center">
  A fast, borderless Hacker News reader with private recommendations, built with Rust and <a href="https://github.com/anomalyco/rune">Rune</a>
</p>

---

## Screenshots

### Monochrome

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/monochrome-dark.png" alt="HK Monochrome Dark" /><br />
      <sub><strong>Monochrome — Dark</strong></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/monochrome-light.png" alt="HK Monochrome Light" /><br />
      <sub><strong>Monochrome — Light</strong></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/monochrome-settings-dark.png" alt="HK Settings (Monochrome Dark)" /><br />
      <sub><strong>Settings &amp; Themes (Monochrome Dark)</strong></sub>
    </td>
  </tr>
</table>

### More Themes

15 dual-mode themes, including new minimal Paper, Ink, and Sage palettes.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-catppuccin.png" alt="Catppuccin Macchiato theme" /><br />
      <sub><strong>Catppuccin</strong></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-hackernews.png" alt="Classic Hacker News theme" /><br />
      <sub><strong>Hacker News</strong></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-youtube.png" alt="YouTube Studio theme and theme gallery" /><br />
      <sub><strong>YouTube</strong> &amp; Theme Gallery</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-material.png" alt="Material 3 Light theme" /><br />
      <sub><strong>Material</strong> (Light)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-nord.png" alt="Nord theme" /><br />
      <sub><strong>Nord</strong></sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-rosepine.png" alt="Rosé Pine theme" /><br />
      <sub><strong>Rosé Pine</strong></sub>
    </td>
  </tr>
</table>

## Features

- **Feeds & Search:** Browse Top, Best, New, Ask HN, Show HN, Jobs, and search stories with sorting and infinite scroll.
- **Spotlight:** Highlights the top post on `Top` and a recurring-topic pick on `For You`.
- **For You:** On-device recommendations with semantic similarity always on, match reasons, `More like this` / `Less` / `Dismiss` feedback, and tuning controls in Settings.
- **Story Cards:** Multi-column cards with favicons, article thumbnails, and fallback gradient tiles.
- **Reader Panel:** Read posts and collapsible nested comment threads alongside the feed, copy links, open in browser, and see why a `For You` post was picked.
- **Themes & Colors:** 15 light/dark themes, thumbnail-matched accents, and customizable post, comment, and reply colors.
- **Display Settings:** Text size, compact cards, thumbnails, floating shadows, and reset to defaults.
- **Accounts & Posting:** Sign in with Hacker News, upvote/unvote, submit posts, comment, and reply inline.
- **Local AI Summaries:** Optional summaries through local Ollama with automatic fallback to article excerpts.
- **Library & Filters:** Bookmarks with export and clear-all, session upvotes, job hiding, keyword/domain muting, read history, and cache clearing.
- **Update Checker:** Checks GitHub Releases for newer versions.
- **Keyboard Navigation:** Full shortcut support for browsing and managing stories.

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `j` / `↓` | Next story |
| `k` / `↑` | Previous story |
| `l` / `→` | Next story |
| `h` / `←` | Previous story |
| `Esc` | Close inline reply box or side panel |
| `b` | Bookmark / unbookmark selected story |
| `r` / `Cmd+R` | Refresh current feed |
| `o` | Open article in browser |
| `c` | Open HN discussion in browser |

## Project Structure

- `src/app.rs` — app view, keyboard handling, and background poll wiring
- `src/ui/` — Rune UI components (`widgets`, `cards`, `auth`, `settings`, `reader`)
- `src/hn/` — Hacker News client, article parsing, and summarization
- `src/recommend/` — local recommendation store, semantic features, and ranking
- `src/state/` — app state, feed loading, previews, accounts, and actions
- `src/theme/` — design tokens, settings, palettes, and thumbnail color sampling
- `src/embed/` — BLINK embeddings and extractive summaries
- Unit tests live next to their modules as `tests.rs`; integration tests live in `tests/`.
- Assets for the on-device embedding model live in `assets/blink-8m/`.

## Build & Test

```sh
cargo test --offline
cargo build --offline --release
./target/release/hk
```

On Linux, building from source needs these development packages (Debian/Ubuntu names):

```sh
sudo apt-get install -y libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libgl1-mesa-dev libvulkan-dev libfontconfig1-dev pkg-config
```

## Contributing

Contributions are welcome:

1. Fork the repository and create a topic branch from `main`.
2. Keep `#![forbid(unsafe_code)]` intact and place new logic in the appropriate module (`hn`, `recommend`, `state`, `theme`, `embed`, `ui`, or `app`) with unit tests in the matching `tests.rs` file or integration tests in `tests/`.
3. Run the test suite and release build before opening a pull request:
   ```sh
   cargo test --offline
   cargo build --offline --release
   ```

## Privacy

- Passwords are entered in a zeroized masked `SecretInput` and are **never** written to disk or logged.
- Only the Hacker News `user` session cookie is stored locally in app `Prefs` (`dev.hk.desktop`) when signed in; clicking **Sign out** removes it immediately.
- External network requests are limited to Hacker News APIs/forms, article metadata/images, favicons, GitHub Releases (for update checks), and optional localhost Ollama (`127.0.0.1:11434`).

## License

MIT
