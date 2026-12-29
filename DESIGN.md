# HK Design System

A calm, colorful, borderless desktop reading & posting desk for Hacker News on Windows, Linux, and macOS. Built on **Catppuccin Macchiato** (dark) and **Catppuccin Latte** (light) over soft layered floating shadows — readable mid-contrast pastels that feel lively without distracting glare.

## Brand & Identity

- **Name:** `HK`
- **Logo:** `24×24` rounded square (`radius 7 pt`) in theme brand color (`#f5a97f` dark / `#fe640b` light on Catppuccin) with bold `HK` monogram and soft tinted floating shadow.
- **Window chrome:** a 40pt themed titlebar band uses Rune's cross-platform `Titlebar` (macOS traffic lights leading, Windows caption buttons trailing, Linux own-frame caption buttons per desktop layout) and keeps app content clear of `Cx::chrome_insets`. The band is the window drag region; shortcut hints use each platform's primary modifier (`⌘` on macOS, `Ctrl` elsewhere).
- **Responsive layout:** wide windows keep sidebar, feed, and reader; below 1080pt the reader replaces the sidebar so the feed and article stay readable; compact spacing applies below 960pt. Every story renders a **FULL POST** card before discussion (extracted article body, self-post text, loading skeleton, or an open-original fallback).

## Visual Principles

- **Borderless floating depth:** zero borders or divider lines anywhere. Every pane, card, button, field, and comment floats over the recessed `canvas` using paired ambient + directional key shadows (`Palette::float_shadow`).
- **Colorful yet readable:** Catppuccin Macchiato/Latte provide clear hue separation across feeds, authors, thumbnails, and actions (`▲` peach upvotes, green status/submit, blue active navigation) while staying soft enough for long reading sessions.
- **Image-led calm accents:** post accents extract saturation-weighted hues from thumbnails and soften them (`22%` toward `#a5adcb` dark / `30%` toward `#4c4f69` light).

## Color Tokens

### Dark — Catppuccin Macchiato

| Token | Value | Usage |
| --- | --- | --- |
| `canvas` | `#181926` | Crust backdrop behind floating panes & cards |
| `surface1` | `#1e2030` | Mantle floating sidebar, top bar, side panel, resting cards |
| `surface2` | `#24273a` | Base active cards, comments, summary, inputs, buttons |
| `surface3` | `#363a4f` | Surface0 hover/pressed controls, skeletons |
| `text` | `#cad3f5` | Primary ink |
| `muted` | `#a5adcb` | Secondary metadata, inactive nav, read titles |
| `subtle` | `#6e738d` | Timestamps, section labels, hints |
| `accent` | `#8aadf4` | Active nav, default selection |
| `accent_bg` | `#2e3754` | Active sidebar pill |
| `danger` | `#ed8796` | Errors |

### Light — Catppuccin Latte

| Token | Value | Usage |
| --- | --- | --- |
| `canvas` | `#dce0e8` | Crust backdrop |
| `surface1` | `#eff1f5` | Base floating panes & resting cards |
| `surface2` | `#f8f9fc` | Elevated cards, comments, summary, controls |
| `surface3` | `#ccd0da` | Surface0 hover/pressed controls, skeletons |
| `text` | `#4c4f69` | Primary ink |
| `muted` | `#5c5f77` | Secondary metadata |
| `subtle` | `#7c7f93` | Timestamps, hints |
| `accent` | `#1e66f5` | Active nav & selection |
| `accent_bg` | `#d5e0fa` | Active sidebar pill |
| `danger` | `#d20f39` | Errors |

### Identity Ramp (Fallback Domains, Authors, Actions)

| Hue | Macchiato (Dark) | Latte (Light) | Role |
| --- | --- | --- | --- |
| Blue | `#8aadf4` | `#1e66f5` | Selection, navigation |
| Sky | `#91d7e3` | `#209fb5` | Authors / domains |
| Teal | `#8bd5ca` | `#179299` | Authors / domains |
| Green | `#a6da95` | `#40a02b` | Signed-in dot, Submit post, confirmations |
| Yellow | `#eed49f` | `#df8e1d` | Authors / domains |
| Peach | `#f5a97f` | `#fe640b` | `HK` logo, `▲` upvotes, `+ Post`, Sign in |
| Red | `#ed8796` | `#d20f39` | Errors |
| Mauve | `#c6a0f6` | `#8839ef` | Authors / domains |

## Shadow Elevation (`Palette::float_shadow`)

- **Level 0** (thumbnails, fallback tiles): subtle ambient + key shadow.
- **Level 1** (pills, `▲` vote chips, inputs, search, active nav, logo, `OP` pill, reply toggle): crisp lift.
- **Level 2** (story cards, comment cards, summary, composer, login/submit cards, skeletons, `feed-header`): soft floating card elevation.
- **Level 3** (floating `sidebar`, `reader-panel`, selected story card): deep ambient + directional elevation with subtle tinted outer glow on selection.

## Interactive Account & Write Flows

- **Sign in:** floating side panel with username + zeroized masked `SecretInput` password (`POST /login`, stores only the session cookie in `Prefs`, never the password).
- **Create post:** `+ Post` header button or sidebar `+ New post` opens floating composer (`TITLE`, `URL`, `TEXT` → `POST /r` with scraped `fnid`/`fnop`).
- **Upvote:** `▲ <score>` chips on cards, side panel, and comments toggle upvote/unvote optimistically with rollback on error (`GET /vote?...&auth=...`).
- **Comment & Reply:** floating top-level composer under `DISCUSSION` and inline `Reply` box on any comment (`POST /comment` with scraped `hmac`), auto-refreshing the thread on success.
