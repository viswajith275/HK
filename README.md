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

12 handcrafted dual-mode themes (24 Light &amp; Dark palettes) included out of the box.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/theme-catppuccin.png" alt="Catppuccin Macchiato theme" /><br />
      <sub><strong>Catppuccin</strong> (default)</sub>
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
- **Visual Cards & Side Panel:** High-resolution article thumbnails with fallback HTML `<img>` scanning, low-res filtering, and soft accent-matched gradient tiles when no image exists. Side panel hides empty thumbnail boxes.
- **Image-Matched & Role Colors:** Saturation-weighted dominant color extracted from decoded thumbnails (plus dedicated customizable colors for Posts, Comments, Replies, and highlighted `OP` replies).
- **12 Dual-Mode Themes:** Catppuccin (default), Hacker News, YouTube, GitHub, Gruvbox, Solarized, Everforest, Nord, Tokyo Night, Rosé Pine, Material, and Monochrome — with `System` / `Dark` / `Light` modes and layered floating shadows.
- **Accounts & Write Actions:** Sign in to Hacker News, upvote stories & comments, submit new posts, comment, and reply inline.
- **Local AI Summaries (Optional):** Automatically uses the smallest installed Ollama model on `127.0.0.1:11434` (or a model selected in Settings), falling back cleanly to article excerpts.
- **Filters & Library:** Persistent `Bookmarks` (with JSON clipboard export), session `Upvoted` view, `Hide job posts` toggle, comma-separated keyword/domain muting, read tracking, and one-click cache clearing.
- **Smooth Native UI:** GPU-accelerated spring transitions, stepped skeleton shimmers, native platform scroll physics, and keyboard navigation.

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

## Build & Test

```sh
cargo test --offline
cargo build --offline --release
./target/release/hk
```

Headless preview scenes (`populated`, `grid`, `loading`, `error`, `login`, `submit`, `settings`, `mono`, `mono-dark`, `mono-light`, `material`, `hn`, `yt`, `nord`, `rose`):

```sh
./target/debug/hk --scene mono-dark --chrome --snap preview.png --size 1280x820 --theme dark
```

## Privacy

- Passwords are entered in a zeroized masked `SecretInput` and are **never** written to disk or logged.
- Only the Hacker News `user` session cookie is stored locally in app `Prefs` (`dev.hk.desktop`) when signed in; clicking **Sign out** removes it immediately.
- External fetches are strictly limited to Hacker News APIs/forms, article metadata/images, favicons, and optional localhost Ollama (`127.0.0.1:11434`).

## License

MIT
