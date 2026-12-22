<p align="center">
  <img src="assets/hk-logo.svg" width="88" height="88" alt="HK logo" />
</p>

<h1 align="center">HK</h1>

<p align="center">
  A fast, borderless native Hacker News client built with Rust and <a href="https://github.com/anomalyco/rune">Rune</a>.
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

- **Feeds & Search:** Top, Best, New, Ask HN, Show HN, Jobs, and Algolia search with sorting (`Rank` / `Points` / `Discussed`) and on-demand infinite scroll.
- **Visual Cards & Responsive Grid:** Adaptive multi-column story cards (and compact sidebar at narrow widths) with favicons, high-resolution `og:image` / HTML `<img>` thumbnails, low-res/icon filtering, and soft accent-matched gradient tiles when no image exists.
- **Side-Panel Reader & Discussions:** Opens stories alongside the feed with automatic scroll-to-top, one-click link copying, external browser actions (article or HN thread), collapsible comment threads, on-demand nested replies (up to depth 3), and `OP` author highlights.
- **Image-Matched & Role Colors:** Saturation-weighted dominant color extracted from decoded thumbnails, plus per-role color swatches for **Posts** (`Auto` or manual), **Comments**, and **Replies** with live preview.
- **15 Dual-Mode Themes:** Monochrome (default), Hacker News, YouTube, GitHub, Catppuccin, Material, Tokyo Night, Nord, Rosé Pine, Gruvbox, Solarized, Everforest, Paper, Ink, and Sage — with `System` / `Dark` / `Light` modes and perceptual gamma color blending.
- **Display & Layout Controls:** Text size scaling (`Small` / `Normal` / `Large`), `Compact cards`, `Show thumbnails`, `Floating shadows`, `Image-matched colors`, and `Reset defaults`.
- **Accounts & Write Actions:** Cookie-only Hacker News sign-in (via zeroized `SecretInput`), upvote/unvote stories and comments, submit new posts, post top-level comments, and reply inline.
- **Local AI Summaries (Optional):** Connects to local Ollama (`127.0.0.1:11434`), automatically picking the smallest installed model (or a chosen model in Settings) and falling back cleanly to article excerpts.
- **Filters, Library & Cache:** Persistent `Bookmarks` (with JSON clipboard export), session `Upvoted` view, `Hide job posts` toggle, comma-separated keyword/domain muting, `Read` history tracking & clearing, in-memory API/preview/favicon caching, and one-click `Clear cache`.
- **Private For You Feed:** Optional on-device recommendations use locally stored story metadata, summaries, discussions, and weighted bookmarks, upvotes, reads, and negative feedback via a local BM25-style TF-IDF + Rocchio centroid ranker with domain diversity. Configure ranking focus, relevance threshold, history window, signal sources, and profile resets in Settings; personal signals never leave your device.
- **Update Checker:** Checks GitHub Releases (`viswajith275/HK`) on launch and on demand in Settings (`UPDATES & ABOUT`), showing an update indicator in the sidebar when a newer version is available and linking directly to the GitHub repository.
- **Smooth Native UI:** GPU-accelerated spring transitions, stepped skeleton shimmers, loading spinners, native platform scroll physics, and keyboard navigation.

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `j` / `↓` | Next story |
| `k` / `↑` | Previous story |
| `Esc` | Close inline reply box or side panel |
| `b` | Bookmark / unbookmark selected story |
| `r` / `Cmd+R` | Refresh current feed |
| `o` | Open article in browser |
| `c` | Open HN discussion in browser |

## Project Structure

- `src/lib.rs` — library crate exports (`hn`, `state`, `theme`)
- `src/hn.rs` — Hacker News Firebase API, Algolia search, web auth/posting, article metadata/image extraction, Ollama summarization, and GitHub release checks
- `src/theme.rs` — 15 dual-mode themes, typography tokens, perceptual gamma blending, dominant color sampling, and thumbnail quality checks
- `src/state.rs` — application state, pagination, sorting, filtering, bookmarks, and background task orchestration
- `src/main.rs` — Rune GPU UI layout, side panels, keyboard shortcuts, and app entrypoint
- `tests/` — unit and integration test suites (`hn_tests.rs`, `theme_tests.rs`, `state_tests.rs`)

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
2. Keep `#![forbid(unsafe_code)]` intact and place new logic in the appropriate module (`hn`, `theme`, `state`, or `main`) with tests in `tests/`.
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
