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

## Download

Grab the latest build for your platform from the [Releases](../../releases/latest) page.

| Platform | File | Notes |
| --- | --- | --- |
| Windows (x86_64) | `hk-<version>-windows-x86_64.exe` | Standalone executable. SmartScreen may warn on first run: **More info → Run anyway**. |
| macOS (Apple Silicon) | `hk-<version>-macos-arm64.dmg` | Drag **hk** to Applications. Ad-hoc signed, not notarized: right-click → **Open** on first launch. |
| Linux (x86_64) | `hk_<version>_amd64.deb` | `sudo apt install ./hk_<version>_amd64.deb` (Debian, Ubuntu and derivatives). |
| Linux (x86_64) | `hk-<version>-linux-x86_64.AppImage` | `chmod +x` the file and run it. Needs system GL/Vulkan, Wayland or X11, and fontconfig libraries. |

### Verify downloads

Every file has a matching `.sha256`, and the release includes a combined `SHA256SUMS`. Download the files you want plus `SHA256SUMS`, then:

```sh
# Linux
sha256sum -c SHA256SUMS --ignore-missing

# macOS
shasum -a 256 -c SHA256SUMS --ignore-missing
```

```powershell
# Windows (PowerShell): compare against the matching line in SHA256SUMS
Get-FileHash .\hk-<version>-windows-x86_64.exe -Algorithm SHA256
```

## Features

- **Feeds & Search:** Top, Best, New, Ask HN, Show HN, Jobs, and Algolia search with sorting (`Rank` / `Points` / `Discussed`) and on-demand infinite scroll.
- **Visual Cards & Side Panel:** High-resolution article thumbnails with fallback HTML `<img>` scanning, low-res filtering, and soft accent-matched gradient tiles when no image exists. Side panel hides empty thumbnail boxes.
- **Image-Matched & Role Colors:** Saturation-weighted dominant color extracted from decoded thumbnails (plus dedicated customizable colors for Posts, Comments, Replies, and highlighted `OP` replies).
- **15 Dual-Mode Themes:** Monochrome (default), Hacker News, YouTube, GitHub, Catppuccin, Material, Tokyo Night, Nord, Rosé Pine, Gruvbox, Solarized, Everforest, Paper, Ink, and Sage — with `System` / `Dark` / `Light` modes, perceptual gamma color blending, and layered floating shadows.
- **Accounts & Write Actions:** Sign in to Hacker News, upvote stories & comments, submit new posts, comment, and reply inline.
- **Local AI Summaries (Optional):** Automatically uses the smallest installed Ollama model on `127.0.0.1:11434` (or a model selected in Settings), falling back cleanly to article excerpts.
- **Filters & Library:** Persistent `Bookmarks` (with JSON clipboard export), session `Upvoted` view, `Hide job posts` toggle, comma-separated keyword/domain muting, read tracking, and one-click cache clearing.
- **Update Checker:** Checks GitHub Releases (`viswajith275/HK`) on launch and on demand in Settings, showing an unobtrusive update badge in the sidebar when a newer version is available.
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

Capture live-feed theme screenshots into `assets/screenshots/`:

```sh
./scripts/capture-screenshots.sh
```

On Linux, building from source needs these development packages (Debian/Ubuntu names):

```sh
sudo apt-get install -y libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libgl1-mesa-dev libvulkan-dev libfontconfig1-dev pkg-config
```

## Releasing

Releases are built by GitHub Actions and run **only when a `v*` tag is pushed**. Pushes to `main` and pull requests do not trigger a build.

```sh
git tag v0.1.1
git push origin v0.1.1
```

The workflow builds native packages for Windows (`.exe`), macOS Apple Silicon (`.dmg`) and Linux (`.deb`, `.AppImage`) with bundled app icons, writes a SHA-256 file for each, verifies the combined `SHA256SUMS`, and publishes everything to a GitHub Release with generated notes. Tags containing a hyphen (for example `v0.2.0-rc1`) are marked as pre-releases.

Package versions come from the tag, so keep `Cargo.toml` in sync with it.

## Privacy

- Passwords are entered in a zeroized masked `SecretInput` and are **never** written to disk or logged.
- Only the Hacker News `user` session cookie is stored locally in app `Prefs` (`dev.hk.desktop`) when signed in; clicking **Sign out** removes it immediately.
- External network requests are limited to Hacker News APIs/forms, article metadata/images, favicons, GitHub Releases (for update checks), and optional localhost Ollama (`127.0.0.1:11434`).

## License

MIT
