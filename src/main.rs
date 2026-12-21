#![forbid(unsafe_code)]

mod hn;

use hn::{ArticlePreview, Client, Feed, Item, Session};
use rune::color::{self, Color};
use rune::prefs::Prefs;
use rune::tok::{TextStyle, motion};
use rune::{
    App, AppSpec, Chrome, Cursor, Cx, Cycle, El, Image, ImageCache, Key, KeyEvent, Latest, Pixels,
    ScrollSpec, SecretInput, Shadow, SurfaceFit, TextEdit, Transition, Tx, Waker, col, el, row,
    secret_input, spacer, text, text_input,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

const APP_ID: &str = "dev.hk.desktop";
const BOOKMARKS_KEY: &str = "bookmarks";
const READ_IDS_KEY: &str = "read_ids";
const SESSION_KEY: &str = "hn_session";
const SETTINGS_KEY: &str = "settings";
const STORIES_PAGE: usize = 9;
const COMMENTS_PAGE: usize = 8;
const REPLIES_LIMIT: usize = 6;
const MAX_REPLY_DEPTH: usize = 3;
const MAX_FAVICON_REQUESTS: usize = 120;
const MAX_STORED_READ_IDS: usize = 400;

const TYPE_BRAND: TextStyle = TextStyle::new(15.5, 800.0).tracking(0.3);
const TYPE_TITLE: TextStyle = TextStyle::new(19.0, 700.0).lh(25.0).tracking(-0.3);
const TYPE_TITLE_COMPACT: TextStyle = TextStyle::new(16.5, 700.0).lh(21.5).tracking(-0.2);
const TYPE_SECTION: TextStyle = TextStyle::new(10.5, 600.0).tracking(0.8);
const TYPE_HEADING: TextStyle = TextStyle::new(15.0, 700.0).lh(20.0).tracking(-0.2);
const TYPE_BODY: TextStyle = TextStyle::new(13.5, 400.0).lh(21.5);
const TYPE_LABEL: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
const TYPE_META: TextStyle = TextStyle::new(11.5, 400.0).lh(15.0).features("'tnum' 1");

const SKELETON_STOPS: &[(f32, f32)] = &[(0.0, 0.35), (0.5, 0.80), (1.0, 0.35)];
const SPINNER_STOPS: &[(f32, f32)] = &[(0.0, 1.0), (0.5, 0.25), (1.0, 0.12)];

const fn skeleton_cycle(phase: f32) -> Cycle {
    Cycle {
        period: 1.4,
        phase,
        stops: SKELETON_STOPS,
        still: 0.55,
        fps: 18.0,
    }
}

const fn spinner_cycle(phase: f32) -> Cycle {
    Cycle {
        period: 0.9,
        phase,
        stops: SPINNER_STOPS,
        still: 0.6,
        fps: 24.0,
    }
}

const SPINNER_DOT_POSITIONS: &[(f32, f32, f32)] = &[
    (6.8, 1.3, 0.000),
    (10.7, 2.9, 0.125),
    (12.3, 6.8, 0.250),
    (10.7, 10.7, 0.375),
    (6.8, 12.3, 0.500),
    (2.9, 10.7, 0.625),
    (1.3, 6.8, 0.750),
    (2.9, 2.9, 0.875),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum AppearanceMode {
    #[default]
    System,
    Dark,
    Light,
}

impl AppearanceMode {
    const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Dark => true,
            Self::Light => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum ThemePreset {
    Catppuccin,
    HackerNews,
    YouTube,
    GitHub,
    Gruvbox,
    #[default]
    Solarized,
    Everforest,
    Nord,
    TokyoNight,
    RosePine,
    Material,
    Monochrome,
    Paper,
    Ink,
    Sage,
}

impl ThemePreset {
    const ALL: [Self; 15] = [
        Self::Catppuccin, Self::HackerNews, Self::YouTube, Self::GitHub,
        Self::Gruvbox, Self::Solarized, Self::Everforest, Self::Nord,
        Self::TokyoNight, Self::RosePine, Self::Material, Self::Monochrome,
        Self::Paper, Self::Ink, Self::Sage,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Catppuccin => "Catppuccin",
            Self::HackerNews => "Hacker News",
            Self::YouTube => "YouTube",
            Self::GitHub => "GitHub",
            Self::Gruvbox => "Gruvbox",
            Self::Solarized => "Solarized",
            Self::Everforest => "Everforest",
            Self::Nord => "Nord",
            Self::TokyoNight => "Tokyo Night",
            Self::RosePine => "Rosé Pine",
            Self::Material => "Material",
            Self::Monochrome => "Monochrome",
            Self::Paper => "Paper",
            Self::Ink => "Ink",
            Self::Sage => "Sage",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Catppuccin => "Calm pastels",
            Self::HackerNews => "Classic Y-orange",
            Self::YouTube => "Studio cinema",
            Self::GitHub => "Clean ink",
            Self::Gruvbox => "Warm retro",
            Self::Solarized => "Editorial cream",
            Self::Everforest => "Calm sage",
            Self::Nord => "Arctic slate",
            Self::TokyoNight => "Deep indigo",
            Self::RosePine => "Warm muted",
            Self::Material => "Tonal M3",
            Self::Monochrome => "Pure neutral",
            Self::Paper => "Quiet editorial",
            Self::Ink => "Minimal contrast",
            Self::Sage => "Soft natural",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum FontScale {
    Small,
    #[default]
    Normal,
    Large,
}

impl FontScale {
    const ALL: [Self; 3] = [Self::Small, Self::Normal, Self::Large];

    fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Normal => "Normal",
            Self::Large => "Large",
        }
    }

    fn delta(self) -> f32 {
        match self {
            Self::Small => -1.5,
            Self::Normal => 0.0,
            Self::Large => 1.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    appearance: AppearanceMode,
    theme: ThemePreset,
    floating_shadows: bool,
    color_from_images: bool,
    show_thumbnails: bool,
    compact_cards: bool,
    font_scale: FontScale,
    use_local_model: bool,
    local_model: Option<String>,
    post_color: Option<usize>,
    comment_color: usize,
    reply_color: usize,
    hide_jobs: bool,
    muted_terms: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: AppearanceMode::System,
            theme: ThemePreset::Monochrome,
            floating_shadows: true,
            color_from_images: true,
            show_thumbnails: true,
            compact_cards: false,
            font_scale: FontScale::Normal,
            use_local_model: true,
            local_model: None,
            post_color: None,
            comment_color: 0, // blue
            reply_color: 7,   // mauve / purple
            hide_jobs: false,
            muted_terms: String::new(),
        }
    }
}

fn story_visible(story: &Item, mode: &Mode, hide_jobs: bool, muted_terms: &str) -> bool {
    if hide_jobs && !matches!(mode, Mode::Feed(Feed::Jobs)) && story.is_job() {
        return false;
    }
    if muted_terms.trim().is_empty() {
        return true;
    }
    let searchable = format!("{} {} {}", story.title, story.domain(), story.text.as_deref().unwrap_or("")).to_ascii_lowercase();
    !muted_terms
        .split(',')
        .map(|term| term.trim().to_ascii_lowercase())
        .filter(|term| !term.is_empty())
        .any(|term| searchable.contains(&term))
}

fn bookmarks_export_json(ids: &[u64]) -> String {
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_owned())
}

struct Palette {
    canvas: Color,
    surface1: Color,
    surface2: Color,
    surface3: Color,
    text: Color,
    muted: Color,
    subtle: Color,
    accent: Color,
    accent_bg: Color,
    danger: Color,
    transparent: Color,
    ramps: [Color; 8],
    dark: bool,
    preset: ThemePreset,
    shadows: bool,
    color_from_images: bool,
    post_color_idx: Option<usize>,
    comment_color_idx: usize,
    reply_color_idx: usize,
}

impl Palette {
    fn for_preset(
        dark: bool,
        preset: ThemePreset,
        shadows: bool,
        color_from_images: bool,
    ) -> Self {
        let hex = |s| color::hex(s).unwrap_or_default();
        let transparent = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
        let (canvas, surface1, surface2, surface3, text, muted, subtle, accent, accent_bg, danger, ramps) =
            match (preset, dark) {
                (ThemePreset::Paper, true) => ("#25231f", "#302e29", "#393730", "#48453c", "#eee9dc", "#c3bcad", "#918a7d", "#d6b779", "#49402e", "#d98272", ["#8aa9bb", "#82aaa2", "#91a88b", "#a7a878", "#d6b779", "#cf9872", "#d98272", "#ad91ac"]),
                (ThemePreset::Paper, false) => ("#e9e4d8", "#f4f0e6", "#fffdf7", "#ded8ca", "#302f2b", "#625f57", "#827e74", "#876b3e", "#e9dfca", "#a4473f", ["#426b85", "#39776f", "#4c7564", "#64733e", "#876b3e", "#9a5a36", "#a4473f", "#76557e"]),
                (ThemePreset::Ink, true) => ("#101214", "#171a1d", "#1e2226", "#2b3035", "#e7e9eb", "#a7adb3", "#747c84", "#8ab4d6", "#273743", "#df827b", ["#8ab4d6", "#83b9b2", "#8cb9a1", "#a9bb88", "#d5b77c", "#d29a76", "#df827b", "#b7a0cf"]),
                (ThemePreset::Ink, false) => ("#e6e8e9", "#f2f3f3", "#ffffff", "#d9dddf", "#24282b", "#555e63", "#747e84", "#386b87", "#dce7ec", "#a4443f", ["#386b87", "#34766d", "#46775c", "#65763e", "#8a6c32", "#995a35", "#a4443f", "#71587d"]),
                (ThemePreset::Sage, true) => ("#202622", "#29312b", "#313b34", "#404b43", "#e3e9df", "#b1bbae", "#818d80", "#9fbc91", "#354b3b", "#db8880", ["#8cacc0", "#83b8a4", "#82b59a", "#9fbc91", "#c9b77e", "#cf987e", "#db8880", "#b99bb7"]),
                (ThemePreset::Sage, false) => ("#e6e9df", "#f0f3e9", "#fbfcf7", "#d9dfd2", "#303a32", "#5e6c60", "#7c897c", "#557b5b", "#dce8d9", "#a44c49", ["#426b85", "#39766d", "#3e7659", "#557b5b", "#8b7138", "#9b5b39", "#a44c49", "#765a7c"]),
                // Catppuccin Macchiato (dark) / Latte (light)
                (ThemePreset::Catppuccin, true) => (
                    "#181926", "#1e2030", "#24273a", "#363a4f", "#cad3f5", "#a5adcb", "#6e738d",
                    "#8aadf4", "#2e3754", "#ed8796",
                    ["#8aadf4", "#91d7e3", "#8bd5ca", "#a6da95", "#eed49f", "#f5a97f", "#ed8796", "#c6a0f6"],
                ),
                (ThemePreset::Catppuccin, false) => (
                    "#dce0e8", "#eff1f5", "#f8f9fc", "#ccd0da", "#4c4f69", "#5c5f77", "#7c7f93",
                    "#1e66f5", "#d5e0fa", "#d20f39",
                    ["#1e66f5", "#209fb5", "#179299", "#40a02b", "#df8e1d", "#fe640b", "#d20f39", "#8839ef"],
                ),
                // Classic Hacker News — warm parchment & Y-orange
                (ThemePreset::HackerNews, true) => (
                    "#161412", "#1e1b18", "#27231f", "#342f2a", "#ebe4d8", "#b3aa9c", "#827a6d",
                    "#ff7b29", "#3b2619", "#e06c65",
                    ["#6c95eb", "#64b5c7", "#6aa892", "#9ab567", "#e0b35e", "#ff7b29", "#e06c65", "#b08bd4"],
                ),
                (ThemePreset::HackerNews, false) => (
                    "#e8e6dc", "#f6f6ef", "#fdfdf9", "#e2dfd3", "#24221e", "#5e5b52", "#828076",
                    "#ff6600", "#ffe6d4", "#c93b2b",
                    ["#2b6cb0", "#1b7a8f", "#2f7f67", "#4f772d", "#a66f14", "#ff6600", "#c93b2b", "#7a5195"],
                ),
                // YouTube Studio — deep cinema charcoal & red
                (ThemePreset::YouTube, true) => (
                    "#0f0f0f", "#181818", "#212121", "#303030", "#f1f1f1", "#aaaaaa", "#717171",
                    "#ff4e45", "#381817", "#ff4e45",
                    ["#3ea6ff", "#4cc3d9", "#4db6a1", "#6ec277", "#e5be5c", "#ff0033", "#ff4e45", "#b48ff0"],
                ),
                (ThemePreset::YouTube, false) => (
                    "#e8e8e8", "#f4f4f4", "#ffffff", "#e0e0e0", "#0f0f0f", "#606060", "#828282",
                    "#cc0000", "#fae0e0", "#cc0000",
                    ["#065fd4", "#007a94", "#0e7d6c", "#2d7a36", "#9a6c00", "#cc0000", "#c42b1c", "#6c42b5"],
                ),
                // GitHub Dark Default / Light Default
                (ThemePreset::GitHub, true) => (
                    "#0d1117", "#161b22", "#1c2128", "#2d333b", "#e6edf3", "#8b949e", "#6e7681",
                    "#58a6ff", "#1f3552", "#f85149",
                    ["#58a6ff", "#56d4dd", "#3fb950", "#7ee787", "#e3b341", "#f0883e", "#f85149", "#bc8cff"],
                ),
                (ThemePreset::GitHub, false) => (
                    "#eaeef2", "#f6f8fa", "#ffffff", "#dde3ea", "#1f2328", "#57606a", "#6e7781",
                    "#0969da", "#d6e6fa", "#cf222e",
                    ["#0969da", "#0e7d91", "#1a7f37", "#2da44e", "#9a6700", "#bc4c00", "#cf222e", "#8250df"],
                ),
                // Gruvbox Dark / Light — warm retro earth tones
                (ThemePreset::Gruvbox, true) => (
                    "#1d2021", "#282828", "#32302f", "#3c3836", "#ebdbb2", "#bdae93", "#928374",
                    "#fe8019", "#422d1d", "#fb4934",
                    ["#83a598", "#8ec07c", "#689d6a", "#b8bb26", "#fabd2f", "#fe8019", "#fb4934", "#d3869b"],
                ),
                (ThemePreset::Gruvbox, false) => (
                    "#e4d7b2", "#f2e5bc", "#fbf1c7", "#d5c4a1", "#3c3836", "#665c54", "#7c6f64",
                    "#af3a03", "#eed2bd", "#9d0006",
                    ["#076678", "#427b58", "#4b7b67", "#79740e", "#b57614", "#af3a03", "#9d0006", "#8f3f71"],
                ),
                // Solarized Dark / Light — editorial cream & deep teal
                (ThemePreset::Solarized, true) => (
                    "#00212b", "#002b36", "#073642", "#0f4654", "#cde0df", "#93a1a1", "#657b83",
                    "#268bd2", "#0d3e57", "#dc322f",
                    ["#268bd2", "#2aa198", "#3aa892", "#859900", "#b58900", "#cb4b16", "#dc322f", "#6c71c4"],
                ),
                (ThemePreset::Solarized, false) => (
                    "#e7e1cd", "#eee8d5", "#fdf6e3", "#ddd6c0", "#39484e", "#586e75", "#7a8c90",
                    "#268bd2", "#cfe3ef", "#dc322f",
                    ["#268bd2", "#1c857d", "#2d7f6e", "#6d7d00", "#9c7400", "#cb4b16", "#dc322f", "#5e63b8"],
                ),
                // Everforest Dark / Light — calm sage forest
                (ThemePreset::Everforest, true) => (
                    "#232a2e", "#2d353b", "#343f44", "#3d484d", "#d3c6aa", "#9da9a0", "#7a8478",
                    "#a7c080", "#3c4837", "#e67e80",
                    ["#7fbbb3", "#83c092", "#75b39c", "#a7c080", "#dbbc7f", "#e69875", "#e67e80", "#d699b6"],
                ),
                (ThemePreset::Everforest, false) => (
                    "#e5e0cf", "#f0ecdc", "#fdf6e3", "#dcd7c4", "#465056", "#647075", "#859289",
                    "#5f8134", "#dce6cc", "#b84448",
                    ["#3a8494", "#35876d", "#2d8072", "#5f8134", "#a87e22", "#be5f28", "#b84448", "#9d5d7e"],
                ),
                // Monochrome — pure graphite & silver minimal
                (ThemePreset::Monochrome, true) => (
                    "#0e0e10", "#161619", "#1f1f24", "#2b2b32", "#e4e4e7", "#a1a1aa", "#71717a",
                    "#d4d4d8", "#2d2d35", "#a1a1aa",
                    ["#e4e4e7", "#d4d4d8", "#c4c4cc", "#b4b4bd", "#a1a1aa", "#d4d4d8", "#b8b8c2", "#9a9aa6"],
                ),
                (ThemePreset::Monochrome, false) => (
                    "#e4e4e7", "#f4f4f5", "#ffffff", "#d4d4d8", "#18181b", "#52525b", "#71717a",
                    "#27272a", "#dfdfe4", "#3f3f46",
                    ["#18181b", "#27272a", "#3f3f46", "#52525b", "#3a3a42", "#27272a", "#4a4a54", "#5a5a66"],
                ),
                // Material You / Material 3 tonal slate-indigo
                (ThemePreset::Material, true) => (
                    "#111318", "#191c22", "#22262f", "#2f3440", "#e2e2e9", "#c4c6d0", "#8e9099",
                    "#adc6ff", "#2d4475", "#ffb4ab",
                    ["#adc6ff", "#80d4f0", "#79dbba", "#a9d988", "#f2c97d", "#ffb68e", "#ffb4ab", "#d8b9ff"],
                ),
                (ThemePreset::Material, false) => (
                    "#e7e8ee", "#f3f3fa", "#ffffff", "#dde1ec", "#1a1b20", "#44474e", "#74777f",
                    "#3c5ba9", "#d8e2ff", "#ba1a1a",
                    ["#3c5ba9", "#00687d", "#006b58", "#3d6a22", "#825500", "#9c441c", "#ba1a1a", "#6b4fa2"],
                ),
                // Tokyo Night / Day
                (ThemePreset::TokyoNight, true) => (
                    "#13141c", "#1a1b26", "#24283b", "#323752", "#c0caf5", "#9aa5ce", "#5f688a",
                    "#7aa2f7", "#283457", "#f7768e",
                    ["#7aa2f7", "#7dcfff", "#73daca", "#9ece6a", "#e0af68", "#ff9e64", "#f7768e", "#bb9af7"],
                ),
                (ThemePreset::TokyoNight, false) => (
                    "#d5d6db", "#e1e2e7", "#f0f1f5", "#c4c8da", "#29304d", "#4b526d", "#6c7391",
                    "#2e7de9", "#c6d4f2", "#d12456",
                    ["#2e7de9", "#007197", "#118c74", "#587539", "#8c6c3e", "#b15c00", "#d12456", "#7847bd"],
                ),
                // Nord Polar Night / Snow Storm
                (ThemePreset::Nord, true) => (
                    "#242933", "#2e3440", "#3b4252", "#434c5e", "#eceff4", "#d8dee9", "#818fa6",
                    "#88c0d0", "#384e5e", "#bf616a",
                    ["#81a1c1", "#88c0d0", "#8fbcbb", "#a3be8c", "#ebcb8b", "#d08770", "#bf616a", "#b48ead"],
                ),
                (ThemePreset::Nord, false) => (
                    "#dde2ea", "#eceff4", "#f7f9fc", "#d0d7e2", "#2e3440", "#4c566a", "#6e7a8f",
                    "#5e81ac", "#d2deec", "#bf616a",
                    ["#5e81ac", "#4d8596", "#528280", "#668052", "#99793a", "#a65c42", "#a84852", "#7d5b76"],
                ),
                // Rosé Pine Main / Dawn
                (ThemePreset::RosePine, true) => (
                    "#14121d", "#191724", "#211f30", "#2e2b42", "#e0def4", "#a9a4c2", "#6e6a86",
                    "#c4a7e7", "#352b4f", "#eb6f92",
                    ["#c4a7e7", "#9ccfd8", "#589eb0", "#8cb89f", "#f6c177", "#ea9a97", "#eb6f92", "#b492e0"],
                ),
                (ThemePreset::RosePine, false) => (
                    "#eee6dd", "#faf4ed", "#fffaf3", "#e6ddd3", "#575279", "#797593", "#9893a5",
                    "#907aa9", "#e4dced", "#b4637a",
                    ["#907aa9", "#56949f", "#286983", "#548269", "#ea9d34", "#d7827e", "#b4637a", "#7d629c"],
                ),
            };
        Self {
            canvas: hex(canvas),
            surface1: hex(surface1),
            surface2: hex(surface2),
            surface3: hex(surface3),
            text: hex(text),
            muted: hex(muted),
            subtle: hex(subtle),
            accent: hex(accent),
            accent_bg: hex(accent_bg),
            danger: hex(danger),
            transparent,
            ramps: ramps.map(hex),
            dark,
            preset,
            shadows,
            color_from_images,
            post_color_idx: None,
            comment_color_idx: 0,
            reply_color_idx: 7,
        }
    }

    fn for_settings(system_dark: bool, s: &Settings) -> Self {
        let mut p = Self::for_preset(
            s.appearance.is_dark(system_dark),
            s.theme,
            s.floating_shadows,
            s.color_from_images,
        );
        p.post_color_idx = s.post_color;
        p.comment_color_idx = s.comment_color % p.ramps.len();
        p.reply_color_idx = s.reply_color % p.ramps.len();
        p
    }

    /// Theme-aware hover color (brightens in dark mode, gently deepens in light mode).
    fn hover_surface(&self, base: Color, accent: Option<Color>) -> Color {
        if self.dark {
            match accent {
                Some(a) => self.mix(base, a, 0.10),
                None => self.mix(base, self.text, 0.05),
            }
        } else {
            match accent {
                Some(a) => self.mix(base, a, 0.18),
                None => self.mix(base, self.text, 0.08),
            }
        }
    }

    fn press_surface(&self, base: Color, accent: Option<Color>) -> Color {
        if self.dark {
            match accent {
                Some(a) => self.mix(base, a, 0.16),
                None => self.surface3,
            }
        } else {
            match accent {
                Some(a) => self.mix(base, a, 0.28),
                None => self.mix(base, self.text, 0.14),
            }
        }
    }

    fn comment_role_color(&self, depth: usize) -> Color {
        let idx = if depth == 0 {
            self.comment_color_idx
        } else {
            self.reply_color_idx
        };
        self.ramps[idx % self.ramps.len()]
    }

    /// Dedicated highlight color for OP (original poster) comments, distinct from comments/replies.
    fn op_color(&self) -> Color {
        if self.preset == ThemePreset::Monochrome {
            return self.text;
        }
        if self.comment_color_idx == 4 || self.reply_color_idx == 4 {
            self.ramps[5]
        } else {
            self.ramps[4]
        }
    }

    /// Multi-layer ambient + key drop shadow for a borderless floating feel.
    fn float_shadow(&self, el: El, level: u8, glow: Option<Color>) -> El {
        if !self.shadows {
            return el;
        }
        let base = if self.dark {
            Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }
        } else {
            color::hex("#161b2e").unwrap_or_default()
        };
        let (k_y, k_blur, k_a, a_blur, a_a) = if self.dark {
            match level {
                1 => (2.0, 8.0, 0.44, 16.0, 0.28),   // pills, avatars, small controls
                2 => (6.0, 18.0, 0.56, 32.0, 0.34),  // cards, comments, search, summary
                3 => (12.0, 28.0, 0.68, 48.0, 0.42), // floating panes & selected card
                _ => (4.0, 12.0, 0.48, 22.0, 0.28),  // thumbnails & fallback tiles
            }
        } else {
            match level {
                1 => (1.0, 5.0, 0.08, 10.0, 0.04),
                2 => (5.0, 16.0, 0.11, 28.0, 0.06),
                3 => (10.0, 28.0, 0.14, 46.0, 0.08),
                _ => (3.0, 10.0, 0.09, 18.0, 0.05),
            }
        };
        let mut out = el
            .box_shadow(Shadow {
                x: 0.0,
                y: 0.0,
                blur: a_blur,
                spread: 0.0,
                color: self.tint(base, a_a),
                inset: false,
            })
            .box_shadow(Shadow {
                x: 0.0,
                y: k_y,
                blur: k_blur,
                spread: if level >= 2 && self.dark { -1.0 } else { 0.0 },
                color: self.tint(base, k_a),
                inset: false,
            });
        if let Some(g) = glow {
            out = out.box_shadow(Shadow {
                x: 0.0,
                y: 2.0,
                blur: if level >= 3 { 22.0 } else { 12.0 },
                spread: -1.0,
                color: self.tint(g, if self.dark { 0.12 } else { 0.18 }),
                inset: false,
            });
        }
        out
    }

    fn tint(&self, c: Color, alpha: f32) -> Color {
        Color {
            r: c.r,
            g: c.g,
            b: c.b,
            a: alpha,
        }
    }

    fn mix(&self, base: Color, accent: Color, amount: f32) -> Color {
        let t = amount.clamp(0.0, 1.0);
        // Blend in perceptual gamma space so dark-mode tints and hovers don't jump in luminance.
        let blend = |a: f32, b: f32| {
            let ga = a.clamp(0.0, 1.0).powf(1.0 / 2.2);
            let gb = b.clamp(0.0, 1.0).powf(1.0 / 2.2);
            (ga * (1.0 - t) + gb * t).powf(2.2)
        };
        Color {
            r: blend(base.r, accent.r),
            g: blend(base.g, accent.g),
            b: blend(base.b, accent.b),
            a: 1.0,
        }
    }

    fn hash_color(&self, key: &str) -> Color {
        if self.preset == ThemePreset::Monochrome {
            return self.accent;
        }
        let hash = key
            .bytes()
            .fold(2166136261u32, |acc, b| acc.wrapping_mul(16777619) ^ b as u32);
        self.ramps[hash as usize % self.ramps.len()]
    }

    /// Readable accent derived from explicit user swatch, thumbnail image, or theme ramp.
    fn post_color(&self, domain: &str, meta: Option<&CardMeta>) -> Color {
        if let Some(idx) = self.post_color_idx {
            return self.ramps[idx % self.ramps.len()];
        }
        if self.preset == ThemePreset::Monochrome || !self.color_from_images {
            return if self.preset == ThemePreset::Monochrome {
                self.accent
            } else {
                self.hash_color(domain)
            };
        }
        if let Some(vibrant) = meta.and_then(|m| m.accent) {
            if self.dark {
                let peak = vibrant.r.max(vibrant.g).max(vibrant.b);
                let lifted = if peak < 0.28 && peak > 0.001 {
                    let s = (0.28 / peak).min(3.0);
                    Color {
                        r: (vibrant.r * s).clamp(0.0, 1.0),
                        g: (vibrant.g * s).clamp(0.0, 1.0),
                        b: (vibrant.b * s).clamp(0.0, 1.0),
                        a: 1.0,
                    }
                } else {
                    vibrant
                };
                let harmonized = self.mix(lifted, self.accent, 0.20);
                self.mix(harmonized, self.text, 0.14)
            } else {
                self.mix(vibrant, self.text, 0.30)
            }
        } else {
            self.hash_color(domain)
        }
    }
}

fn dominant_color_from_rgba(w: u32, h: u32, data: &[u8]) -> Option<Color> {
    if w == 0 || h == 0 || data.len() < 4 {
        return None;
    }
    let step_x = (w / 20).max(1) as usize;
    let step_y = (h / 20).max(1) as usize;
    let (mut rs, mut gs, mut bs, mut weight_sum) = (0f64, 0f64, 0f64, 0f64);
    let (mut frs, mut fgs, mut fbs, mut fn_) = (0f64, 0f64, 0f64, 0f64);
    let mut y = 0usize;
    while y < h as usize {
        let mut x = 0usize;
        while x < w as usize {
            let i = (y * w as usize + x) * 4;
            if let (Some(&r8), Some(&g8), Some(&b8), Some(&a8)) =
                (data.get(i), data.get(i + 1), data.get(i + 2), data.get(i + 3))
                && a8 > 128
            {
                let r = color::srgb_decode(r8 as f32 / 255.0);
                let g = color::srgb_decode(g8 as f32 / 255.0);
                let b = color::srgb_decode(b8 as f32 / 255.0);
                frs += r as f64;
                fgs += g as f64;
                fbs += b as f64;
                fn_ += 1.0;

                let mx = r.max(g).max(b);
                let mn = r.min(g).min(b);
                let sat = mx - mn;
                // Favor colorful mid-tones over near-black shadows or blown-out whites.
                if mx > 0.04 && mn < 0.88 && sat > 0.05 {
                    let lum = 0.5 * (mx + mn);
                    let mid = 1.0 - (lum - 0.45).abs().min(0.45);
                    let wgt = (sat * sat * (0.4 + mid)) as f64;
                    rs += r as f64 * wgt;
                    gs += g as f64 * wgt;
                    bs += b as f64 * wgt;
                    weight_sum += wgt;
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    if weight_sum > 0.0 {
        Some(Color {
            r: (rs / weight_sum) as f32,
            g: (gs / weight_sum) as f32,
            b: (bs / weight_sum) as f32,
            a: 1.0,
        })
    } else if fn_ > 0.0 {
        Some(Color {
            r: (frs / fn_) as f32,
            g: (fgs / fn_) as f32,
            b: (fbs / fn_) as f32,
            a: 1.0,
        })
    } else {
        None
    }
}

/// Sample the most vibrant/saturated color from thumbnail pixels (works for both RGBA and mip-backed decoded images).
fn sample_dominant_color(px: &Pixels) -> Option<Color> {
    if let Some(opt) = px.with_rgba(dominant_color_from_rgba) {
        return opt;
    }
    let (w, h, rgba) = px.to_rgba()?;
    dominant_color_from_rgba(w, h, &rgba)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortBy {
    Rank,
    Score,
    Comments,
}

impl SortBy {
    fn next(self) -> Self {
        match self {
            Self::Rank => Self::Score,
            Self::Score => Self::Comments,
            Self::Comments => Self::Rank,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Rank => "Sort: Rank",
            Self::Score => "Sort: Points",
            Self::Comments => "Sort: Discussed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Mode {
    Feed(Feed),
    Search(String),
    Bookmarks,
    Upvoted,
}

impl Mode {
    fn title(&self) -> String {
        match self {
            Self::Feed(feed) => feed.label().to_owned(),
            Self::Search(query) => format!("Search: {query}"),
            Self::Bookmarks => "Bookmarks".to_owned(),
            Self::Upvoted => "Upvoted".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelMode {
    None,
    Story,
    Login,
    Submit,
    Settings,
}

enum StreamMsg {
    FeedIdsLoaded {
        generation: u64,
        ids: Vec<u64>,
    },
    StoriesPage {
        generation: u64,
        items: Vec<Item>,
        next_offset: usize,
        replace: bool,
    },
    StoriesError {
        generation: u64,
        error: String,
    },
    CommentIdsLoaded {
        generation: u64,
        story_id: u64,
        ids: Vec<u64>,
    },
    CommentsPage {
        generation: u64,
        story_id: u64,
        items: Vec<Item>,
        next_offset: usize,
    },
    CommentsError {
        generation: u64,
        story_id: u64,
        error: String,
    },
    RepliesLoaded {
        parent_id: u64,
        items: Vec<Item>,
    },
    CardPreview {
        generation: u64,
        story_id: u64,
        preview: ArticlePreview,
    },
    Favicon {
        host: String,
        bytes: Vec<u8>,
    },
    LoginResult(Result<Session, String>),
    VoteResult {
        item_id: u64,
        unvote: bool,
        result: Result<(), String>,
    },
    CommentPosted {
        parent_id: u64,
        is_reply: bool,
        result: Result<(), String>,
    },
    PostSubmitted(Result<(), String>),
    OllamaModels(Result<Vec<String>, String>),
}

struct PreviewLoaded {
    story_id: u64,
    preview: ArticlePreview,
}

enum MediaSlot {
    Decoded(Image),
    Direct(Pixels),
}

impl MediaSlot {
    fn pixels(&self) -> Option<&Pixels> {
        match self {
            Self::Decoded(img) => (img.size().is_some()).then_some(img.pixels()),
            Self::Direct(px) => Some(px),
        }
    }
}

struct CardMeta {
    image: Option<MediaSlot>,
    accent: Option<Color>,
    accent_sampled: bool,
    summary: Option<String>,
    summary_source: Option<String>,
    done: bool,
}

struct State {
    mode: Mode,
    last_feed: Feed,
    sort_by: SortBy,
    story_ids: Vec<u64>,
    stories_offset: usize,
    stories: Vec<Item>,
    comment_ids: Vec<u64>,
    comments_offset: usize,
    comments: Vec<Item>,
    replies: HashMap<u64, Vec<Item>>,
    expanded_replies: HashSet<u64>,
    loading_replies: HashSet<u64>,
    collapsed_comments: HashSet<u64>,
    query: TextEdit,
    bookmarks: Vec<u64>,
    read_ids: HashSet<u64>,
    copied_story_id: Option<u64>,
    selected: Option<usize>,
    panel: PanelMode,
    settings: Settings,
    session: Option<Session>,
    upvoted_ids: HashSet<u64>,
    voting_ids: HashSet<u64>,
    login_user: TextEdit,
    login_pw: SecretInput,
    auth_busy: bool,
    auth_error: Option<String>,
    auth_status: Option<String>,
    submit_title: TextEdit,
    submit_url: TextEdit,
    submit_text: TextEdit,
    submit_busy: bool,
    submit_error: Option<String>,
    submit_status: Option<String>,
    comment_draft: TextEdit,
    comment_busy: bool,
    comment_error: Option<String>,
    comment_status: Option<String>,
    replying_to: Option<u64>,
    reply_draft: TextEdit,
    reply_busy: bool,
    reply_error: Option<String>,
    muted_terms_edit: TextEdit,
    loading_stories: bool,
    loading_comments: bool,
    loading_preview: bool,
    ollama_models: Vec<String>,
    ollama_busy: bool,
    ollama_status: Option<String>,
    cache_status: Option<String>,
    stories_error: Option<String>,
    comments_error: Option<String>,
    scroll_reader_top: bool,
    scroll_settings_top: bool,
    scroll_list_key: Option<String>,
    stories_gen: Arc<AtomicU64>,
    comments_gen: Arc<AtomicU64>,
    stream_tx: mpsc::Sender<StreamMsg>,
    stream_rx: mpsc::Receiver<StreamMsg>,
    preview_req: Latest<PreviewLoaded>,
    writes: Latest<Result<(), String>>,
    image_cache: Option<ImageCache>,
    waker: Option<Waker>,
    favicons: HashMap<String, MediaSlot>,
    requested_favicons: HashSet<String>,
    cards: HashMap<u64, CardMeta>,
    requested_cards: HashSet<u64>,
    prefs: Arc<Mutex<Prefs>>,
    client: Result<Client, String>,
    now_secs: u64,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl State {
    fn next_stories_gen(&self) -> u64 {
        self.stories_gen.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn next_comments_gen(&self) -> u64 {
        self.comments_gen.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn selected_story(&self) -> Option<&Item> {
        self.selected.and_then(|i| self.stories.get(i))
    }

    fn has_more_stories(&self) -> bool {
        !matches!(self.mode, Mode::Search(_)) && self.stories_offset < self.story_ids.len()
    }

    fn has_more_comments(&self) -> bool {
        self.comments_offset < self.comment_ids.len()
    }

    fn sort_stories(&mut self) {
        let selected_id = self.selected_story().map(|s| s.id);
        match self.sort_by {
            SortBy::Rank => {
                let order: HashMap<u64, usize> = self
                    .story_ids
                    .iter()
                    .enumerate()
                    .map(|(i, &id)| (id, i))
                    .collect();
                self.stories
                    .sort_by_key(|s| order.get(&s.id).copied().unwrap_or(usize::MAX));
            }
            SortBy::Score => self.stories.sort_by(|a, b| b.score.cmp(&a.score)),
            SortBy::Comments => self
                .stories
                .sort_by(|a, b| b.descendants.cmp(&a.descendants)),
        }
        if let Some(id) = selected_id {
            self.selected = self.stories.iter().position(|s| s.id == id);
        }
    }

    fn cycle_sort(&mut self) {
        self.sort_by = self.sort_by.next();
        self.sort_stories();
    }

    fn mark_read(&mut self, id: u64) {
        if !self.read_ids.insert(id) {
            return;
        }
        if self.read_ids.len() > MAX_STORED_READ_IDS
            && let Some(&oldest) = self.read_ids.iter().next()
        {
            self.read_ids.remove(&oldest);
        }
        let ids: Vec<u64> = self.read_ids.iter().copied().collect();
        let prefs = Arc::clone(&self.prefs);
        self.writes.request(ids, move |ids| {
            prefs
                .lock()
                .map_err(|error| error.to_string())?
                .set(READ_IDS_KEY, &ids)
                .map_err(|error| error.to_string())
        });
    }

    fn load_feed(&mut self, feed: Feed, force: bool) {
        let same_feed = self.mode == Mode::Feed(feed) && !self.stories.is_empty();
        self.last_feed = feed;
        self.mode = Mode::Feed(feed);
        self.stories_error = None;
        if !same_feed || !force {
            self.story_ids.clear();
            self.stories_offset = 0;
            self.stories.clear();
            self.comment_ids.clear();
            self.comments_offset = 0;
            self.comments.clear();
            self.selected = None;
            self.loading_preview = false;
        }
        let generation = self.next_stories_gen();
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.stories_error = Some(error.clone());
                self.loading_stories = false;
                return;
            }
        };
        if !force
            && let Some(ids) = client.cached_feed_ids(feed)
        {
            self.story_ids = ids;
            self.loading_stories = false;
            let first_end = STORIES_PAGE.min(self.story_ids.len());
            let cached_page: Vec<Item> = self.story_ids[..first_end]
                .iter()
                .filter_map(|&id| client.cached_item(id))
                .collect();
            if cached_page.len() == first_end && !cached_page.is_empty() {
                self.stories_offset = first_end;
                self.request_favicons_for(&cached_page);
                self.request_card_previews(&cached_page, generation);
                self.stories = cached_page;
                if self.sort_by != SortBy::Rank {
                    self.sort_stories();
                }
                return;
            }
            self.load_stories_page(generation, force);
            return;
        }
        self.loading_stories = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        let replace = same_feed && force;
        std::thread::spawn(move || {
            match client.feed_ids(feed, force) {
                Ok(ids) => {
                    let end = STORIES_PAGE.min(ids.len());
                    let first_slice = ids[..end].to_vec();
                    let _ = tx.send(StreamMsg::FeedIdsLoaded { generation, ids });
                    match client.items_cached(&first_slice, !force) {
                        Ok(items) => {
                            let _ = tx.send(StreamMsg::StoriesPage {
                                generation,
                                items,
                                next_offset: end,
                                replace,
                            });
                        }
                        Err(error) => {
                            let _ = tx.send(StreamMsg::StoriesError { generation, error });
                        }
                    }
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::StoriesError { generation, error });
                }
            }
            waker();
        });
    }

    fn load_stories_page(&mut self, generation: u64, force: bool) {
        let start = self.stories_offset;
        let end = (start + STORIES_PAGE).min(self.story_ids.len());
        if start >= end {
            self.loading_stories = false;
            return;
        }
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.stories_error = Some(error.clone());
                self.loading_stories = false;
                return;
            }
        };
        let slice = self.story_ids[start..end].to_vec();
        self.loading_stories = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.items_cached(&slice, !force) {
                Ok(items) => {
                    let _ = tx.send(StreamMsg::StoriesPage {
                        generation,
                        items,
                        next_offset: end,
                        replace: false,
                    });
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::StoriesError { generation, error });
                }
            }
            waker();
        });
    }

    fn load_more_stories(&mut self) -> bool {
        if self.loading_stories || !self.has_more_stories() || self.stories_error.is_some() {
            return false;
        }
        let generation = self.stories_gen.load(Ordering::Relaxed);
        self.load_stories_page(generation, false);
        true
    }

    fn load_comments(&mut self, story_id: u64, force: bool) {
        self.comments_error = None;
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.expanded_replies.clear();
        self.collapsed_comments.clear();
        let generation = self.next_comments_gen();
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.comments_error = Some(error.clone());
                self.loading_comments = false;
                return;
            }
        };
        if !force
            && let Some(story) = client.cached_item(story_id)
        {
            let ids = story.kids;
            let end = COMMENTS_PAGE.min(ids.len());
            if end == 0 {
                self.comment_ids = ids;
                self.loading_comments = false;
                return;
            }
            let cached_page: Vec<Item> = ids[..end]
                .iter()
                .filter_map(|&id| client.cached_item(id))
                .collect();
            self.comment_ids = ids;
            if cached_page.len() == end {
                self.comments = cached_page;
                self.comments_offset = end;
                self.loading_comments = false;
                return;
            }
            self.load_comments_page(story_id, generation, force);
            return;
        }
        self.loading_comments = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.story_kids(story_id, force) {
                Ok(ids) => {
                    let end = COMMENTS_PAGE.min(ids.len());
                    let first_slice = ids[..end].to_vec();
                    let _ = tx.send(StreamMsg::CommentIdsLoaded {
                        generation,
                        story_id,
                        ids,
                    });
                    if first_slice.is_empty() {
                        let _ = tx.send(StreamMsg::CommentsPage {
                            generation,
                            story_id,
                            items: Vec::new(),
                            next_offset: 0,
                        });
                    } else {
                        match client.items_cached(&first_slice, !force) {
                            Ok(items) => {
                                let _ = tx.send(StreamMsg::CommentsPage {
                                    generation,
                                    story_id,
                                    items,
                                    next_offset: end,
                                });
                            }
                            Err(error) => {
                                let _ = tx.send(StreamMsg::CommentsError {
                                    generation,
                                    story_id,
                                    error,
                                });
                            }
                        }
                    }
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::CommentsError {
                        generation,
                        story_id,
                        error,
                    });
                }
            }
            waker();
        });
    }

    fn load_comments_page(&mut self, story_id: u64, generation: u64, force: bool) {
        let start = self.comments_offset;
        let end = (start + COMMENTS_PAGE).min(self.comment_ids.len());
        if start >= end {
            self.loading_comments = false;
            return;
        }
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.comments_error = Some(error.clone());
                self.loading_comments = false;
                return;
            }
        };
        let slice = self.comment_ids[start..end].to_vec();
        self.loading_comments = true;
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.items_cached(&slice, !force) {
                Ok(items) => {
                    let _ = tx.send(StreamMsg::CommentsPage {
                        generation,
                        story_id,
                        items,
                        next_offset: end,
                    });
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::CommentsError {
                        generation,
                        story_id,
                        error,
                    });
                }
            }
            waker();
        });
    }

    fn load_more_comments(&mut self) -> bool {
        if self.loading_comments || !self.has_more_comments() || self.comments_error.is_some() {
            return false;
        }
        let Some(story_id) = self.selected_story().map(|s| s.id) else {
            return false;
        };
        let generation = self.comments_gen.load(Ordering::Relaxed);
        self.load_comments_page(story_id, generation, false);
        true
    }

    fn toggle_replies(&mut self, parent_id: u64, kids: Vec<u64>) {
        if self.expanded_replies.remove(&parent_id) {
            return;
        }
        self.expanded_replies.insert(parent_id);
        if self.replies.contains_key(&parent_id) || self.loading_replies.contains(&parent_id) {
            return;
        }
        let slice: Vec<u64> = kids.into_iter().take(REPLIES_LIMIT).collect();
        if slice.is_empty() {
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.loading_replies.insert(parent_id);
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let items = client.items_cached(&slice, true).unwrap_or_default();
            let _ = tx.send(StreamMsg::RepliesLoaded { parent_id, items });
            waker();
        });
    }

    fn toggle_collapse_comment(&mut self, comment_id: u64) {
        if !self.collapsed_comments.remove(&comment_id) {
            self.collapsed_comments.insert(comment_id);
        }
    }

    fn request_card_previews(&mut self, items: &[Item], generation: u64) {
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let mut jobs = Vec::new();
        for story in items {
            if self.requested_cards.contains(&story.id) {
                continue;
            }
            let Some(url) = story.external_url().map(str::to_owned) else {
                self.requested_cards.insert(story.id);
                let summary = story.text.as_deref().and_then(|raw| {
                    let cleaned = hn::plain_text(raw);
                    (cleaned.len() >= 80).then(|| {
                        let snippet: String = cleaned.chars().take(260).collect();
                        format!("{snippet}…")
                    })
                });
                self.cards.insert(
                    story.id,
                    CardMeta {
                        image: None,
                        accent: None,
                        accent_sampled: true,
                        summary,
                        summary_source: Some("post".to_owned()),
                        done: true,
                    },
                );
                continue;
            };
            self.requested_cards.insert(story.id);
            if let Some(cached) = client.cached_preview(&url) {
                self.store_card_meta(story.id, cached);
            } else {
                jobs.push((story.id, url, story.title.clone()));
            }
        }
        if jobs.is_empty() {
            return;
        }
        let tx = self.stream_tx.clone();
        let active_gen = Arc::clone(&self.stories_gen);
        std::thread::spawn(move || {
            let workers = jobs.len().min(2);
            std::thread::scope(|scope| {
                for worker in 0..workers {
                    let client = client.clone();
                    let tx = tx.clone();
                    let waker = waker.clone();
                    let active_gen = Arc::clone(&active_gen);
                    let jobs = &jobs;
                    scope.spawn(move || {
                        for idx in (worker..jobs.len()).step_by(workers) {
                            if active_gen.load(Ordering::Relaxed) != generation {
                                return;
                            }
                            let (story_id, ref url, ref title) = jobs[idx];
                            let preview = client.fetch_card_preview(url, title);
                            if active_gen.load(Ordering::Relaxed) != generation {
                                return;
                            }
                            let _ = tx.send(StreamMsg::CardPreview {
                                generation,
                                story_id,
                                preview,
                            });
                            if idx % 2 == 1 || idx + workers >= jobs.len() {
                                waker();
                            }
                        }
                    });
                }
            });
            waker();
        });
    }

    fn store_card_meta(&mut self, story_id: u64, preview: ArticlePreview) {
        let image = preview
            .image
            .and_then(|bytes| self.image_cache.as_ref().map(|c| MediaSlot::Decoded(c.load(bytes))));
        let sampled_px = image.as_ref().and_then(MediaSlot::pixels);
        let accent_sampled = sampled_px.is_some();
        let sampled_accent = sampled_px.and_then(sample_dominant_color);
        let prev = self.cards.remove(&story_id);
        let existing_img = prev.as_ref().and_then(|m| m.image.as_ref()).map(|m| match m {
            MediaSlot::Decoded(i) => MediaSlot::Decoded(i.clone()),
            MediaSlot::Direct(p) => MediaSlot::Direct(p.clone()),
        });
        let existing_sampled = prev.as_ref().is_some_and(|m| m.accent_sampled);
        let existing_accent = prev.and_then(|m| m.accent);
        self.cards.insert(
            story_id,
            CardMeta {
                image: image.or(existing_img),
                accent: sampled_accent.or(existing_accent),
                accent_sampled: accent_sampled || existing_sampled,
                summary: preview.summary,
                summary_source: preview.summary_source,
                done: true,
            },
        );
    }

    fn upgrade_summary_for_story(&mut self, story: &Item) {
        let Some(url) = story.external_url().map(str::to_owned) else {
            self.loading_preview = false;
            return;
        };
        let already_model = self
            .cards
            .get(&story.id)
            .and_then(|m| m.summary_source.as_deref())
            .is_some_and(|s| s != "excerpt" && s != "post");
        if already_model {
            self.loading_preview = false;
            return;
        }
        let Ok(client) = &self.client else {
            self.loading_preview = false;
            return;
        };
        let client = client.clone();
        let title = story.title.clone();
        let use_local = self.settings.use_local_model;
        let preferred = self.settings.local_model.clone();
        self.loading_preview = !self.cards.get(&story.id).is_some_and(|m| m.done);
        self.preview_req.request(story.id, move |id| PreviewLoaded {
            story_id: id,
            preview: client.fetch_article_preview_with(
                &url,
                &title,
                use_local,
                preferred.as_deref(),
            ),
        });
    }

    fn request_favicons_for(&mut self, items: &[Item]) {
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let mut to_fetch = Vec::new();
        for story in items {
            if self.requested_favicons.len() >= MAX_FAVICON_REQUESTS {
                break;
            }
            let host = story.domain().to_owned();
            if self.requested_favicons.insert(host.clone()) {
                to_fetch.push(host);
            }
        }
        if to_fetch.is_empty() {
            return;
        }
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let mut sent = false;
            for host in to_fetch {
                if let Some(bytes) = client.fetch_favicon(&host) {
                    let _ = tx.send(StreamMsg::Favicon { host, bytes });
                    sent = true;
                }
            }
            if sent {
                waker();
            }
        });
    }

    fn search(&mut self) {
        let query = self.query.text.trim().to_owned();
        if query.is_empty() {
            self.load_feed(self.last_feed, false);
            return;
        }
        self.mode = Mode::Search(query.clone());
        self.story_ids.clear();
        self.stories_offset = 0;
        self.stories.clear();
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.selected = None;
        self.stories_error = None;
        self.loading_stories = true;
        let generation = self.next_stories_gen();
        let client = match &self.client {
            Ok(client) => client.clone(),
            Err(error) => {
                self.stories_error = Some(error.clone());
                self.loading_stories = false;
                return;
            }
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            match client.search(&query, 18) {
                Ok(items) => {
                    let count = items.len();
                    let _ = tx.send(StreamMsg::StoriesPage {
                        generation,
                        items,
                        next_offset: count,
                        replace: true,
                    });
                }
                Err(error) => {
                    let _ = tx.send(StreamMsg::StoriesError { generation, error });
                }
            }
            waker();
        });
    }

    fn show_bookmarks(&mut self) {
        self.mode = Mode::Bookmarks;
        self.stories_error = None;
        let generation = self.next_stories_gen();
        self.story_ids = self.bookmarks.clone();
        self.stories_offset = 0;
        self.stories.clear();
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.selected = None;
        if self.story_ids.is_empty() {
            self.loading_stories = false;
            self.loading_comments = false;
            self.loading_preview = false;
            self.comments_error = None;
            return;
        }
        self.load_stories_page(generation, false);
    }

    fn show_upvoted(&mut self) {
        self.mode = Mode::Upvoted;
        self.stories_error = None;
        let generation = self.next_stories_gen();
        let mut ids: Vec<u64> = self.upvoted_ids.iter().copied().collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        self.story_ids = ids;
        self.stories_offset = 0;
        self.stories.clear();
        self.comment_ids.clear();
        self.comments_offset = 0;
        self.comments.clear();
        self.selected = None;
        if self.story_ids.is_empty() {
            self.loading_stories = false;
            self.loading_comments = false;
            self.loading_preview = false;
            self.comments_error = None;
            return;
        }
        self.load_stories_page(generation, false);
    }

    fn apply_muted_terms(&mut self) {
        let terms = self.muted_terms_edit.text.trim().to_owned();
        self.update_settings(|st| st.muted_terms = terms);
    }

    fn refresh(&mut self) {
        match self.mode.clone() {
            Mode::Feed(feed) => self.load_feed(feed, true),
            Mode::Search(query) => {
                self.query.text = query;
                self.search();
            }
            Mode::Bookmarks => self.show_bookmarks(),
            Mode::Upvoted => self.show_upvoted(),
        }
    }

    fn select_story(&mut self, index: usize) {
        let Some(story) = self.stories.get(index).cloned() else {
            return;
        };
        self.selected = Some(index);
        self.panel = PanelMode::Story;
        self.copied_story_id = None;
        self.comment_error = None;
        self.comment_status = None;
        self.replying_to = None;
        self.reply_error = None;
        self.scroll_reader_top = true;
        self.scroll_list_key = Some(format!("story-{}", story.id));
        self.mark_read(story.id);
        self.load_comments(story.id, false);
        self.upgrade_summary_for_story(&story);
    }

    fn close_panel(&mut self) {
        self.panel = PanelMode::None;
        self.selected = None;
        self.loading_preview = false;
        self.replying_to = None;
    }

    fn open_login(&mut self, reason: Option<&str>) {
        self.panel = PanelMode::Login;
        self.auth_error = None;
        self.auth_status = reason.map(str::to_owned);
    }

    fn open_submit(&mut self) {
        if self.session.is_none() {
            self.open_login(Some("Sign in to create a new post."));
            return;
        }
        self.panel = PanelMode::Submit;
        self.submit_error = None;
        self.submit_status = None;
    }

    fn open_settings(&mut self) {
        self.panel = PanelMode::Settings;
        self.scroll_settings_top = true;
        if self.ollama_models.is_empty() && !self.ollama_busy {
            self.refresh_ollama_models();
        }
    }

    fn refresh_ollama_models(&mut self) {
        let Ok(client) = self.client.clone() else {
            self.ollama_status = Some("HTTP client unavailable.".to_owned());
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.ollama_busy = true;
        self.ollama_status = Some("Checking local Ollama…".to_owned());
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let res = client.list_ollama_models();
            let _ = tx.send(StreamMsg::OllamaModels(res));
            waker();
        });
    }

    fn clear_app_cache(&mut self) {
        let mut count = self.cards.len() + self.favicons.len();
        if let Ok(client) = &self.client {
            count += client.cache_count();
            client.clear_cache();
        }
        self.cards.clear();
        self.favicons.clear();
        self.requested_cards.clear();
        self.requested_favicons.clear();
        self.cache_status = Some(format!("Cleared {count} cached entries."));
    }

    fn update_settings(&mut self, mutate: impl FnOnce(&mut Settings)) {
        mutate(&mut self.settings);
        let snapshot = self.settings.clone();
        let prefs = Arc::clone(&self.prefs);
        std::thread::spawn(move || {
            if let Ok(mut guard) = prefs.lock() {
                let _ = guard.set(SETTINGS_KEY, &snapshot);
            }
        });
    }

    fn clear_read_history(&mut self) {
        self.read_ids.clear();
        let prefs = Arc::clone(&self.prefs);
        std::thread::spawn(move || {
            if let Ok(mut guard) = prefs.lock() {
                let _ = guard.remove(READ_IDS_KEY);
            }
        });
    }

    fn persist_session(&self, session: Option<Session>) {
        let prefs = Arc::clone(&self.prefs);
        std::thread::spawn(move || {
            if let Ok(mut guard) = prefs.lock() {
                match &session {
                    Some(s) => {
                        let _ = guard.set(SESSION_KEY, s);
                    }
                    None => {
                        let _ = guard.remove(SESSION_KEY);
                    }
                }
            }
        });
    }

    fn sign_out(&mut self) {
        self.session = None;
        self.upvoted_ids.clear();
        self.auth_status = Some("Signed out.".to_owned());
        self.auth_error = None;
        if self.panel == PanelMode::Submit {
            self.panel = PanelMode::Login;
        }
        self.persist_session(None);
    }

    fn submit_login(&mut self) {
        if self.auth_busy {
            return;
        }
        let user = self.login_user.text.trim().to_owned();
        let pw = self.login_pw.expose_secret(str::to_owned);
        if user.is_empty() || pw.is_empty() {
            self.auth_error = Some("Enter both username and password.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            self.auth_error = Some("HTTP client unavailable.".to_owned());
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.auth_busy = true;
        self.auth_error = None;
        self.auth_status = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let res = client.login(&user, &pw);
            let _ = tx.send(StreamMsg::LoginResult(res));
            waker();
        });
    }

    fn toggle_upvote(&mut self, item_id: u64) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to upvote stories and comments."));
            return;
        };
        if self.voting_ids.contains(&item_id) {
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let unvote = self.upvoted_ids.contains(&item_id);
        if unvote {
            self.upvoted_ids.remove(&item_id);
        } else {
            self.upvoted_ids.insert(item_id);
        }
        self.voting_ids.insert(item_id);
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.vote(&session, item_id, unvote);
            let _ = tx.send(StreamMsg::VoteResult {
                item_id,
                unvote,
                result,
            });
            waker();
        });
    }

    fn post_top_comment(&mut self) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to post a comment."));
            return;
        };
        let Some(story_id) = self.selected_story().map(|s| s.id) else {
            return;
        };
        if self.comment_busy {
            return;
        }
        let body = self.comment_draft.text.trim().to_owned();
        if body.is_empty() {
            self.comment_error = Some("Write something before posting.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.comment_busy = true;
        self.comment_error = None;
        self.comment_status = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.post_comment(&session, story_id, &body);
            let _ = tx.send(StreamMsg::CommentPosted {
                parent_id: story_id,
                is_reply: false,
                result,
            });
            waker();
        });
    }

    fn open_reply_box(&mut self, comment_id: u64) {
        if self.session.is_none() {
            self.open_login(Some("Sign in to reply to comments."));
            return;
        }
        if self.replying_to == Some(comment_id) {
            self.replying_to = None;
            self.reply_error = None;
        } else {
            self.replying_to = Some(comment_id);
            self.reply_draft.text.clear();
            self.reply_error = None;
        }
    }

    fn post_reply(&mut self, parent_id: u64) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to reply to comments."));
            return;
        };
        if self.reply_busy {
            return;
        }
        let body = self.reply_draft.text.trim().to_owned();
        if body.is_empty() {
            self.reply_error = Some("Write a reply before sending.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.reply_busy = true;
        self.reply_error = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.post_comment(&session, parent_id, &body);
            let _ = tx.send(StreamMsg::CommentPosted {
                parent_id,
                is_reply: true,
                result,
            });
            waker();
        });
    }

    fn submit_new_post(&mut self) {
        let Some(session) = self.session.clone() else {
            self.open_login(Some("Sign in to create a new post."));
            return;
        };
        if self.submit_busy {
            return;
        }
        let title = self.submit_title.text.trim().to_owned();
        let url = self.submit_url.text.trim().to_owned();
        let text = self.submit_text.text.trim().to_owned();
        if title.is_empty() {
            self.submit_error = Some("Title is required.".to_owned());
            return;
        }
        if url.is_empty() && text.is_empty() {
            self.submit_error = Some("Enter a URL or post text.".to_owned());
            return;
        }
        let Ok(client) = self.client.clone() else {
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.submit_busy = true;
        self.submit_error = None;
        self.submit_status = None;
        let tx = self.stream_tx.clone();
        std::thread::spawn(move || {
            let result = client.submit_post(&session, &title, &url, &text);
            let _ = tx.send(StreamMsg::PostSubmitted(result));
            waker();
        });
    }

    fn any_input_focused(&self) -> bool {
        self.query.focused
            || self.login_user.focused
            || self.login_pw.is_focused()
            || self.submit_title.focused
            || self.submit_url.focused
            || self.submit_text.focused
            || self.comment_draft.focused
            || self.reply_draft.focused
            || self.muted_terms_edit.focused
    }

    fn move_selection(&mut self, delta: isize) {
        if self.stories.is_empty() {
            return;
        }
        let current = self.selected.unwrap_or(0) as isize;
        let next = if self.selected.is_none() {
            0
        } else {
            (current + delta).clamp(0, self.stories.len() as isize - 1)
        } as usize;
        self.select_story(next);
        if next + 2 >= self.stories.len() {
            self.load_more_stories();
        }
    }

    fn toggle_bookmark(&mut self) {
        let Some(sel) = self.selected else {
            return;
        };
        let Some(id) = self.stories.get(sel).map(|story| story.id) else {
            return;
        };
        if let Some(index) = self.bookmarks.iter().position(|saved| *saved == id) {
            self.bookmarks.remove(index);
            if self.mode == Mode::Bookmarks {
                self.stories.remove(sel);
                self.story_ids.retain(|&saved| saved != id);
                self.stories_offset = self.stories_offset.min(self.story_ids.len());
                if self.stories.is_empty() {
                    self.selected = None;
                    self.comment_ids.clear();
                    self.comments_offset = 0;
                    self.comments.clear();
                    self.comments_error = None;
                    self.loading_comments = false;
                    self.loading_preview = false;
                } else {
                    let next_idx = sel.min(self.stories.len() - 1);
                    self.select_story(next_idx);
                }
            }
        } else {
            self.bookmarks.push(id);
        }
        let ids = self.bookmarks.clone();
        let prefs = Arc::clone(&self.prefs);
        self.writes.request(ids, move |ids| {
            prefs
                .lock()
                .map_err(|error| error.to_string())?
                .set(BOOKMARKS_KEY, &ids)
                .map_err(|error| error.to_string())
        });
    }

    fn open_external(&self, tx: &mut Tx, external_first: bool) {
        let Some(story) = self.selected_story() else {
            return;
        };
        let url = if external_first {
            story
                .external_url()
                .map(str::to_owned)
                .unwrap_or_else(|| story.hn_url())
        } else {
            story.hn_url()
        };
        let _ = tx.open_url(&url);
    }

    fn copy_current_link(&mut self, tx: &mut Tx) {
        let Some(story) = self.selected_story() else {
            return;
        };
        let url = story
            .external_url()
            .map(str::to_owned)
            .unwrap_or_else(|| story.hn_url());
        tx.copy(url);
        self.copied_story_id = Some(story.id);
    }
}

// Positioned `.cycle()` dots avoid an objc2 type-code panic in Rune's macOS `dot_cycle.rs:173`.
fn spinner(size: f32, color: Color) -> El {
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

fn skeleton_bar(width: Option<f32>, height: f32, radius: f32, phase: f32, p: &Palette) -> El {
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

/// Crisp geometric HK emblem (rounded mark in theme brand color with floating shadow).
fn hn_logo(size: f32, p: &Palette) -> El {
    let badge_bg = p.ramps[5];
    let ink = if p.dark { p.canvas } else { p.surface2 };
    let logo = el()
        .size(size, size)
        .radius((size * 0.28).round())
        .fill(badge_bg)
        .center()
        .child(
            text("HK")
                .font(TextStyle::new((size * 0.44).round(), 800.0).tracking(-0.3))
                .color(ink),
        );
    p.float_shadow(logo, 1, Some(badge_bg))
}

fn upvote_chip(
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

fn form_field(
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

fn view_login_panel(state: &State, panel_w: f32, p: &Palette) -> El {
    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, p.ramps[5], if p.dark { 0.08 } else { 0.06 }))
            .child(hn_logo(20.0, p))
            .child(text("Sign in to HN").font(TYPE_LABEL).color(p.text))
            .child(spacer())
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mut card = col()
        .w_full()
        .padding(18.0)
        .gap(12.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(
            text("Connect your Hacker News account")
                .font(TYPE_HEADING)
                .color(p.text)
                .wrap()
                .w_full(),
        )
        .child(
            text("Sign in to upvote stories, reply to threads, and submit new posts. Only the session cookie is kept locally — your password is never saved.")
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("USERNAME").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "login-username",
                    "pg",
                    &state.login_user,
                    false,
                    p,
                    |s| &mut s.login_user,
                    |s, _| s.submit_login(),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("PASSWORD").font(TYPE_SECTION).color(p.subtle))
                .child(p.float_shadow(
                    el().w_full()
                        .min_h(36.0)
                        .px(12.0)
                        .py(8.0)
                        .radius(10.0)
                        .fill(p.surface1)
                        .child(
                            secret_input(&state.login_pw, TYPE_BODY)
                                .key("login-password")
                                .label("Password")
                                .placeholder("••••••••", p.subtle)
                                .color(p.text)
                                .w_full()
                                .on_secret_edit(|s: &mut State| &mut s.login_pw)
                                .on_submit(|s: &mut State, _| s.submit_login()),
                        ),
                    1,
                    None,
                )),
        );

    if let Some(err) = &state.auth_error {
        card = card.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap().w_full());
    }
    if let Some(msg) = &state.auth_status {
        card = card.child(text(msg.as_str()).font(TYPE_META).color(p.ramps[3]).wrap().w_full());
    }

    let mut actions = row().w_full().gap(8.0).items_center().child(pill_button(
        "submit-login",
        if state.auth_busy { "Signing in…" } else { "Sign in" },
        true,
        Some(p.ramps[5]),
        p,
        |s, _| s.submit_login(),
    ));
    if state.auth_busy {
        actions = actions.child(spinner(14.0, p.ramps[5]));
    }
    card = card.child(actions);

    p.float_shadow(
        col()
            .key("reader-panel")
            .w(panel_w)
            .h_full()
            .min_h(0.0)
            .radius(16.0)
            .fill(p.surface1)
            .child(topbar)
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .padding(18.0)
                    .child(p.float_shadow(card, 2, None)),
            ),
        3,
        None,
    )
}

fn view_submit_panel(state: &State, panel_w: f32, p: &Palette) -> El {
    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, p.ramps[3], if p.dark { 0.08 } else { 0.06 }))
            .child(hn_logo(20.0, p))
            .child(text("New post").font(TYPE_LABEL).color(p.text))
            .child(spacer())
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mut card = col()
        .w_full()
        .padding(18.0)
        .gap(12.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(
            text("Submit to Hacker News")
                .font(TYPE_HEADING)
                .color(p.text)
                .wrap()
                .w_full(),
        )
        .child(
            text("Share a link or leave URL blank to create an Ask / text post.")
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("TITLE").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "submit-title",
                    "Show HN: Something cool",
                    &state.submit_title,
                    false,
                    p,
                    |s| &mut s.submit_title,
                    |s, _| s.submit_new_post(),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("URL (OPTIONAL)").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "submit-url",
                    "https://…",
                    &state.submit_url,
                    false,
                    p,
                    |s| &mut s.submit_url,
                    |s, _| s.submit_new_post(),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("TEXT (OPTIONAL)").font(TYPE_SECTION).color(p.subtle))
                .child(form_field(
                    "submit-text",
                    "Add context for discussion…",
                    &state.submit_text,
                    true,
                    p,
                    |s| &mut s.submit_text,
                    |_, _| {},
                )),
        );

    if let Some(err) = &state.submit_error {
        card = card.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap().w_full());
    }
    if let Some(msg) = &state.submit_status {
        card = card.child(text(msg.as_str()).font(TYPE_META).color(p.ramps[3]).wrap().w_full());
    }

    let mut actions = row().w_full().gap(8.0).items_center().child(pill_button(
        "submit-post-btn",
        if state.submit_busy { "Submitting…" } else { "Submit post" },
        true,
        Some(p.ramps[3]),
        p,
        |s, _| s.submit_new_post(),
    ));
    if state.submit_busy {
        actions = actions.child(spinner(14.0, p.ramps[3]));
    }
    card = card.child(actions);

    p.float_shadow(
        col()
            .key("reader-panel")
            .w(panel_w)
            .h_full()
            .min_h(0.0)
            .radius(16.0)
            .fill(p.surface1)
            .child(topbar)
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(col().w_full().padding(18.0).child(p.float_shadow(card, 2, None))),
            ),
        3,
        None,
    )
}

fn setting_toggle_row(
    key: &str,
    label: &str,
    enabled: bool,
    p: &Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .w_full()
        .items_center()
        .child(text(label).font(TYPE_LABEL).color(p.text))
        .child(spacer())
        .child(pill_button(
            key,
            if enabled { "On" } else { "Off" },
            enabled,
            Some(p.accent),
            p,
            move |s, tx| {
                tx.instant();
                on_press(s);
            },
        ))
}

fn theme_swatch_card(preset: ThemePreset, selected: bool, dark: bool, p: &Palette) -> El {
    let preview = Palette::for_preset(dark, preset, false, true);
    let dots = [0usize, 2, 3, 5, 7].into_iter().fold(row().gap(4.0), |r, i| {
        r.child(el().size(9.0, 9.0).radius(4.5).fill(preview.ramps[i]))
    });
    let base_bg = if selected {
        p.mix(p.surface2, p.accent, if p.dark { 0.14 } else { 0.10 })
    } else {
        p.surface1
    };
    let card = col()
        .key(format!("theme-{}", preset.label()))
        .role("button")
        .label(preset.label())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(10.0)
        .gap(7.0)
        .radius(12.0)
        .fill(base_bg)
        .hover_fill(p.hover_surface(base_bg, selected.then_some(p.accent)))
        .press_fill(p.press_surface(base_bg, selected.then_some(p.accent)))
        .press_scale(0.97)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            s.update_settings(|st| st.theme = preset);
        })
        .child(
            row()
                .w_full()
                .h(22.0)
                .radius(7.0)
                .clip_rounded(7.0)
                .child(el().grow(1.0).h_full().fill(preview.canvas))
                .child(el().grow(1.0).h_full().fill(preview.surface2))
                .child(el().grow(1.0).h_full().fill(preview.accent)),
        )
        .child(dots)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    text(preset.label())
                        .font(TYPE_LABEL)
                        .color(if selected { p.accent } else { p.text })
                        .truncate()
                        .shrink(),
                )
                .child(spacer())
                .child(
                    text(if selected { "✓" } else { "" })
                        .font(TYPE_META)
                        .color(p.accent),
                ),
        )
        .child(
            text(preset.subtitle())
                .font(TYPE_META)
                .color(if selected { p.muted } else { p.subtle })
                .truncate(),
        );
    p.float_shadow(card, if selected { 2 } else { 1 }, selected.then_some(p.accent))
}

fn color_swatch_dot(
    key: String,
    color: Color,
    selected: bool,
    p: &Palette,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let outer = el()
        .key(key)
        .role("button")
        .label("Color swatch")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(24.0, 24.0)
        .radius(12.0)
        .fill(if selected { p.tint(color, 0.34) } else { p.transparent })
        .hover_fill(p.tint(color, 0.24))
        .center()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            on_press(s);
        })
        .child(
            el().size(if selected { 16.0 } else { 14.0 }, if selected { 16.0 } else { 14.0 })
                .radius(8.0)
                .fill(color),
        );
    if selected {
        p.float_shadow(outer, 1, Some(color))
    } else {
        outer
    }
}

fn role_colors_card(state: &State, p: &Palette) -> El {
    let post_preview_color = state
        .settings
        .post_color
        .map(|i| p.ramps[i % p.ramps.len()])
        .unwrap_or(p.accent);
    let comment_preview_color = p.comment_role_color(0);
    let reply_preview_color = p.comment_role_color(1);

    let mut post_row = row().w_full().gap(4.0).items_center().flex_wrap().child(
        pill_button(
            "post-color-auto",
            "Auto",
            state.settings.post_color.is_none(),
            Some(p.accent),
            p,
            |s, tx| {
                tx.instant();
                s.update_settings(|st| st.post_color = None);
            },
        ),
    );
    for (idx, &c) in p.ramps.iter().enumerate() {
        post_row = post_row.child(color_swatch_dot(
            format!("post-color-{idx}"),
            c,
            state.settings.post_color == Some(idx),
            p,
            move |s| s.update_settings(|st| st.post_color = Some(idx)),
        ));
    }

    let comment_row = p
        .ramps
        .iter()
        .enumerate()
        .fold(row().w_full().gap(4.0).items_center().flex_wrap(), |r, (idx, &c)| {
            r.child(color_swatch_dot(
                format!("comment-color-{idx}"),
                c,
                state.settings.comment_color == idx,
                p,
                move |s| s.update_settings(|st| st.comment_color = idx),
            ))
        });

    let reply_row = p
        .ramps
        .iter()
        .enumerate()
        .fold(row().w_full().gap(4.0).items_center().flex_wrap(), |r, (idx, &c)| {
            r.child(color_swatch_dot(
                format!("reply-color-{idx}"),
                c,
                state.settings.reply_color == idx,
                p,
                move |s| s.update_settings(|st| st.reply_color = idx),
            ))
        });

    let preview = col()
        .w_full()
        .pt(4.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .radius(9.0)
                .items_center()
                .fill(p.mix(p.surface1, post_preview_color, 0.12))
                .child(el().size(8.0, 8.0).radius(4.0).fill(post_preview_color))
                .child(text("Post").font(TYPE_META).color(post_preview_color))
                .child(text("Story card & header").font(TYPE_META).color(p.muted)),
        )
        .child(
            row()
                .w_full()
                .radius(9.0)
                .clip_rounded(9.0)
                .fill(p.mix(p.surface1, comment_preview_color, 0.08))
                .child(el().w(3.0).h_full().fill(comment_preview_color))
                .child(
                    row()
                        .padding(8.0)
                        .gap(6.0)
                        .items_center()
                        .child(text("Comment").font(TYPE_META).color(comment_preview_color))
                        .child(text("Top-level thread").font(TYPE_META).color(p.muted)),
                ),
        )
        .child(
            row()
                .w_full()
                .pl(14.0)
                .gap(8.0)
                .child(el().w(2.0).h_full().radius(1.0).fill(p.tint(comment_preview_color, 0.55)))
                .child(
                    row()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .radius(9.0)
                        .clip_rounded(9.0)
                        .fill(p.mix(p.surface1, reply_preview_color, 0.08))
                        .child(el().w(2.5).h_full().fill(reply_preview_color))
                        .child(
                            row()
                                .padding(8.0)
                                .gap(6.0)
                                .items_center()
                                .child(text("Reply").font(TYPE_META).color(reply_preview_color))
                                .child(text("Nested response").font(TYPE_META).color(p.muted)),
                        ),
                ),
        );

    p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("POST, COMMENT & REPLY COLORS").font(TYPE_SECTION).color(p.subtle))
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Posts").font(TYPE_LABEL).color(p.text))
                    .child(post_row),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Comments").font(TYPE_LABEL).color(p.text))
                    .child(comment_row),
            )
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Replies").font(TYPE_LABEL).color(p.text))
                    .child(reply_row),
            )
            .child(preview),
        2,
        None,
    )
}

fn local_model_card(state: &State, p: &Palette) -> El {
    let mut model_pills = row().w_full().gap(6.0).flex_wrap().child(pill_button(
        "model-auto",
        "Auto (smallest)",
        state.settings.local_model.is_none(),
        Some(p.ramps[2]),
        p,
        |s, tx| {
            tx.instant();
            s.update_settings(|st| st.local_model = None);
        },
    ));
    for model in &state.ollama_models {
        let name = model.clone();
        let active = state.settings.local_model.as_deref() == Some(model.as_str());
        model_pills = model_pills.child(pill_button(
            &format!("model-{model}"),
            model,
            active,
            Some(p.ramps[2]),
            p,
            move |s, tx| {
                tx.instant();
                let chosen = name.clone();
                s.update_settings(|st| st.local_model = Some(chosen));
            },
        ));
    }

    let mut action_row = row().w_full().gap(8.0).items_center().child(pill_button(
        "detect-models",
        if state.ollama_busy { "Checking…" } else { "Detect models" },
        false,
        None,
        p,
        |s, _| s.refresh_ollama_models(),
    ));
    if state.ollama_busy {
        action_row = action_row.child(spinner(12.0, p.ramps[2]));
    }

    let mut card = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(text("LOCAL SUMMARIZER (OLLAMA)").font(TYPE_SECTION).color(p.subtle))
        .child(setting_toggle_row(
            "opt-local-model",
            "Use local AI summaries",
            state.settings.use_local_model,
            p,
            |s| s.update_settings(|st| st.use_local_model = !st.use_local_model),
        ))
        .child(model_pills)
        .child(action_row);
    if let Some(status) = &state.ollama_status {
        card = card.child(text(status.as_str()).font(TYPE_META).color(p.muted).wrap().w_full());
    }
    p.float_shadow(card, 2, None)
}

fn view_settings_panel(state: &State, panel_w: f32, system_dark: bool, p: &Palette) -> El {
    let preview_dark = state.settings.appearance.is_dark(system_dark);
    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, p.accent, if p.dark { 0.08 } else { 0.05 }))
            .child(el().size(10.0, 10.0).radius(5.0).fill(p.accent))
            .child(text("Settings").font(TYPE_LABEL).color(p.text))
            .child(spacer())
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mode_row = AppearanceMode::ALL
        .into_iter()
        .fold(row().w_full().gap(6.0).flex_wrap(), |r, mode| {
            let active = state.settings.appearance == mode;
            r.child(pill_button(
                match mode {
                    AppearanceMode::System => "mode-system",
                    AppearanceMode::Dark => "mode-dark",
                    AppearanceMode::Light => "mode-light",
                },
                mode.label(),
                active,
                Some(p.accent),
                p,
                move |s, tx| {
                    tx.instant();
                    s.update_settings(|st| st.appearance = mode);
                },
            ))
        });

    let appearance_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("APPEARANCE").font(TYPE_SECTION).color(p.subtle))
            .child(mode_row),
        2,
        None,
    );

    let mut theme_grid = col().w_full().gap(10.0);
    let mut i = 0;
    while i < ThemePreset::ALL.len() {
        let mut r = row().w_full().gap(10.0).items_start();
        for preset in &ThemePreset::ALL[i..(i + 2).min(ThemePreset::ALL.len())] {
            r = r.child(theme_swatch_card(
                *preset,
                state.settings.theme == *preset,
                preview_dark,
                p,
            ));
        }
        theme_grid = theme_grid.child(r);
        i += 2;
    }

    let themes_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("COLOR THEME").font(TYPE_SECTION).color(p.subtle))
            .child(theme_grid),
        2,
        None,
    );

    let font_row = FontScale::ALL
        .into_iter()
        .fold(row().w_full().gap(6.0).flex_wrap(), |r, scale| {
            let active = state.settings.font_scale == scale;
            r.child(pill_button(
                match scale {
                    FontScale::Small => "font-small",
                    FontScale::Normal => "font-normal",
                    FontScale::Large => "font-large",
                },
                scale.label(),
                active,
                Some(p.accent),
                p,
                move |s, tx| {
                    tx.instant();
                    s.update_settings(|st| st.font_scale = scale);
                },
            ))
        });

    let layout_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("DISPLAY & CARDS").font(TYPE_SECTION).color(p.subtle))
            .child(setting_toggle_row(
                "opt-shadows",
                "Floating shadows",
                state.settings.floating_shadows,
                p,
                |s| s.update_settings(|st| st.floating_shadows = !st.floating_shadows),
            ))
            .child(setting_toggle_row(
                "opt-img-colors",
                "Image-matched colors",
                state.settings.color_from_images,
                p,
                |s| s.update_settings(|st| st.color_from_images = !st.color_from_images),
            ))
            .child(setting_toggle_row(
                "opt-thumbs",
                "Show thumbnails",
                state.settings.show_thumbnails,
                p,
                |s| s.update_settings(|st| st.show_thumbnails = !st.show_thumbnails),
            ))
            .child(setting_toggle_row(
                "opt-compact",
                "Compact cards",
                state.settings.compact_cards,
                p,
                |s| s.update_settings(|st| st.compact_cards = !st.compact_cards),
            ))
            .child(
                col()
                    .w_full()
                    .pt(4.0)
                    .gap(6.0)
                    .child(text("TEXT SIZE").font(TYPE_SECTION).color(p.subtle))
                    .child(font_row),
            ),
        2,
        None,
    );

    let cache_count = state.cards.len()
        + state.favicons.len()
        + state.client.as_ref().map_or(0, Client::cache_count);
    let mut data_inner = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(14.0)
        .fill(p.surface2)
        .child(text("DATA & CACHE").font(TYPE_SECTION).color(p.subtle))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(pill_button(
                    "clear-cache",
                    &format!("Clear cache ({cache_count})"),
                    false,
                    Some(p.ramps[4]),
                    p,
                    |s, tx| {
                        tx.instant();
                        s.clear_app_cache();
                    },
                ))
                .child(pill_button(
                    "clear-history",
                    &format!("Clear read ({})", state.read_ids.len()),
                    false,
                    None,
                    p,
                    |s, tx| {
                        tx.instant();
                        s.clear_read_history();
                    },
                ))
                .child(pill_button(
                    "export-bookmarks",
                    "Export bookmarks",
                    false,
                    Some(p.accent),
                    p,
                    |s, tx| {
                        let json = bookmarks_export_json(&s.bookmarks);
                        tx.copy(json);
                        s.cache_status =
                            Some(format!("Copied {} bookmark IDs to clipboard.", s.bookmarks.len()));
                    },
                ))
                .child(pill_button(
                    "reset-settings",
                    "Reset defaults",
                    false,
                    Some(p.danger),
                    p,
                    |s, tx| {
                        tx.instant();
                        s.muted_terms_edit.text.clear();
                        s.update_settings(|st| *st = Settings::default());
                    },
                )),
        );
    if let Some(status) = &state.cache_status {
        data_inner = data_inner.child(text(status.as_str()).font(TYPE_META).color(p.ramps[3]).wrap().w_full());
    }
    let data_card = p.float_shadow(data_inner, 2, None);

    let filters_card = p.float_shadow(
        col()
            .w_full()
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.surface2)
            .child(text("FILTERS").font(TYPE_SECTION).color(p.subtle))
            .child(setting_toggle_row(
                "opt-hide-jobs",
                "Hide job posts",
                state.settings.hide_jobs,
                p,
                |s| s.update_settings(|st| st.hide_jobs = !st.hide_jobs),
            ))
            .child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(text("Muted keywords or domains").font(TYPE_LABEL).color(p.text))
                    .child(form_field(
                        "muted-terms",
                        "crypto, pdf, example.com",
                        &state.muted_terms_edit,
                        false,
                        p,
                        |s| &mut s.muted_terms_edit,
                        |s, _| s.apply_muted_terms(),
                    ))
                    .child(
                        row()
                            .w_full()
                            .pt(2.0)
                            .items_center()
                            .child(text("Comma-separated").font(TYPE_META).color(p.subtle))
                            .child(spacer())
                            .child(pill_button(
                                "apply-filters",
                                "Apply",
                                false,
                                Some(p.accent),
                                p,
                                |s, _| s.apply_muted_terms(),
                            )),
                    ),
            ),
        2,
        None,
    );

    let content = col()
        .w_full()
        .padding(16.0)
        .pb(28.0)
        .gap(12.0)
        .child(appearance_card)
        .child(themes_card)
        .child(role_colors_card(state, p))
        .child(local_model_card(state, p))
        .child(filters_card)
        .child(layout_card)
        .child(data_card)
        .child(
            el().w_full()
                .pt(2.0)
                .center()
                .child(text("HK").font(TYPE_META).color(p.subtle)),
        );

    p.float_shadow(
        col()
            .key("reader-panel")
            .w(panel_w)
            .h_full()
            .min_h(0.0)
            .radius(16.0)
            .fill(p.surface1)
            .child(topbar)
            .child(
                col()
                    .key("settings-scroll")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(content),
            ),
        3,
        None,
    )
}

fn card_skeleton(key: String, thumb_h: f32, show_thumbs: bool, phase: f32, p: &Palette) -> El {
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

fn comment_skeletons(count: usize, p: &Palette) -> El {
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

fn nav_row(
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
        r = r.child(spacer()).child(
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

fn pill_button(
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

fn avatar_el(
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

fn is_good_thumbnail(px: &Pixels) -> bool {
    let (w, h) = px.size();
    if w < 200 || h < 120 {
        return false;
    }
    let ratio = w as f32 / h as f32;
    (0.35..=4.0).contains(&ratio)
}

fn story_kicker(story: &Item) -> &str {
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

fn thumbnail_el(
    story: &Item,
    meta: Option<&CardMeta>,
    favicon: Option<&MediaSlot>,
    accent: Color,
    height: f32,
    radius: f32,
    active: bool,
    p: &Palette,
) -> El {
    if let Some(px) = meta
        .and_then(|m| m.image.as_ref())
        .and_then(MediaSlot::pixels)
        .filter(|px| is_good_thumbnail(px))
    {
        let img = el()
            .w_full()
            .h(height)
            .radius(radius)
            .clip_rounded(radius)
            .fill(p.surface2)
            .pixels_fit(px, SurfaceFit::Fill);
        return p.float_shadow(img, 0, active.then_some(accent));
    }
    if meta.is_none() && story.external_url().is_some() {
        let loading = el()
            .w_full()
            .h(height)
            .radius(radius)
            .fill(p.surface2)
            .center()
            .cycle(skeleton_cycle((story.id % 7) as f32 * 0.1))
            .child(spinner(16.0, p.subtle));
        return p.float_shadow(loading, 0, None);
    }

    // Blended image-free gradient tile (no summary text, no low-res image).
    let kicker = story_kicker(story);
    let grad_top = p.mix(p.surface2, accent, if p.dark { 0.16 } else { 0.18 });
    let grad_bot = p.mix(p.surface1, accent, if p.dark { 0.05 } else { 0.06 });
    let badge_chip = row()
        .gap(6.0)
        .items_center()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .fill(p.tint(p.surface1, if p.dark { 0.42 } else { 0.65 }))
        .child(avatar_el(story.domain(), favicon, accent, 16.0, 4.0, p))
        .child(
            text(kicker)
                .font(TYPE_SECTION)
                .color(accent)
                .truncate()
                .shrink(),
        );

    let initial = match kicker {
        "ASK HN" => "?".to_owned(),
        "SHOW HN" => "S".to_owned(),
        "DISCUSSION" | "news.ycombinator.com" => "Y".to_owned(),
        other => other
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "Y".to_owned()),
    };

    let tile = col()
        .w_full()
        .h(height)
        .radius(radius)
        .clip_rounded(radius)
        .fill(grad_bot)
        .gradient(grad_top, grad_bot)
        .padding(14.0)
        .child(row().w_full().items_center().child(badge_chip).child(spacer()))
        .child(spacer())
        .child(
            row()
                .w_full()
                .items_end()
                .child(spacer())
                .child(
                    text(initial)
                        .font(TextStyle::new(48.0, 800.0))
                        .color(p.tint(accent, if p.dark { 0.34 } else { 0.26 })),
                ),
        );
    p.float_shadow(tile, 0, active.then_some(accent))
}

fn story_card(index: usize, story: &Item, thumb_h: f32, state: &State, p: &Palette) -> El {
    let active = state.selected == Some(index);
    let saved = state.bookmarks.contains(&story.id);
    let visited = state.read_ids.contains(&story.id);
    let meta = state.cards.get(&story.id);
    let fav = state.favicons.get(story.domain());
    let accent = p.post_color(story.domain(), meta);
    let card_bg = if active {
        p.mix(p.surface2, accent, if p.dark { 0.09 } else { 0.06 })
    } else {
        p.mix(p.surface1, accent, if p.dark { 0.03 } else { 0.02 })
    };
    let card_hover = p.mix(p.surface2, accent, 0.05);
    let upvoted = state.upvoted_ids.contains(&story.id);
    let voting = state.voting_ids.contains(&story.id);
    let shown_score = story.score.saturating_add(u32::from(upvoted));
    let ago = hn::relative_time(story.time, state.now_secs);
    let stats = if ago.is_empty() {
        format!("{} comments", story.descendants)
    } else {
        format!("{} comments · {ago}", story.descendants)
    };

    let mut channel_row = row().w_full().gap(6.0).items_center().child(
        text(story.domain())
            .font(TYPE_META)
            .color(accent)
            .truncate()
            .grow(1.0)
            .shrink(),
    );
    if saved || visited {
        channel_row = channel_row.child(spacer());
        if saved {
            channel_row = channel_row.child(text("Saved").font(TYPE_META).color(p.accent));
        } else if visited {
            channel_row = channel_row.child(text("Read").font(TYPE_META).color(p.subtle));
        }
    }

    let show_thumbs = state.settings.show_thumbnails;
    let d_font = state.settings.font_scale.delta();
    let card_font = TextStyle::new(13.5 + d_font * 0.7, 600.0)
        .lh(18.5 + d_font)
        .tracking(-0.1);
    let mut card = col()
        .key(format!("story-{}", story.id))
        .role("button")
        .label(story.title.clone())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(if state.settings.compact_cards { 8.0 } else { 10.0 })
        .gap(if state.settings.compact_cards { 8.0 } else { 10.0 })
        .radius(14.0)
        .fill(card_bg)
        .hover_fill(card_hover)
        .press_fill(p.surface3)
        .on_press(move |state: &mut State, _tx: &mut Tx| {
            state.select_story(index);
        });
    if show_thumbs {
        card = card.child(thumbnail_el(story, meta, fav, accent, thumb_h, 10.0, active, p).key("thumb"));
    }
    let card = card.child(
        row()
            .key("meta")
            .w_full()
            .gap(10.0)
            .items_start()
            .child(avatar_el(story.domain(), fav, accent, 28.0, 14.0, p))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        text(story.title.as_str())
                            .font(card_font)
                            .color(if visited && !active { p.muted } else { p.text })
                            .wrap()
                            .max_lines(2)
                            .w_full(),
                    )
                        .child(channel_row)
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .items_center()
                                .child(upvote_chip(
                                    format!("vote-story-{}", story.id),
                                    format!("▲ {shown_score}"),
                                    upvoted,
                                    voting,
                                    p,
                                    {
                                        let id = story.id;
                                        move |s| s.toggle_upvote(id)
                                    },
                                ))
                                .child(
                                    text(stats)
                                        .font(TYPE_META)
                                        .color(p.subtle)
                                        .truncate()
                                        .shrink(),
                                ),
                        ),
                ),
        );
    let card = p.float_shadow(card, if active { 3 } else { 2 }, active.then_some(accent));
    card
}

fn spotlight_card(index: usize, story: &Item, state: &State, p: &Palette) -> El {
    let accent = p.post_color(story.domain(), state.cards.get(&story.id));
    let meta = state.cards.get(&story.id);
    let favicon = state.favicons.get(story.domain());
    let selected = state.selected == Some(index);
    let title_style = TextStyle::new(23.0 + state.settings.font_scale.delta(), 750.0)
        .lh(29.0 + state.settings.font_scale.delta());
    p.float_shadow(
        col().key(format!("spotlight-{}", story.id)).w_full().gap(12.0)
            .padding(14.0).radius(18.0)
            .fill(p.mix(p.surface1, accent, if p.dark { 0.07 } else { 0.04 }))
            .hover_fill(p.surface2).cursor(Cursor::Pointer)
            .on_press(move |s: &mut State, _tx: &mut Tx| s.select_story(index))
            .child(row().w_full().gap(8.0).items_center()
                .child(text("SPOTLIGHT").font(TYPE_SECTION).color(accent))
                .child(spacer())
                .child(text(story_kicker(story)).font(TYPE_META).color(p.subtle).truncate()))
            .child(thumbnail_el(story, meta, favicon, accent, if state.settings.compact_cards { 150.0 } else { 220.0 }, 12.0, selected, p))
            .child(text(story.title.as_str()).font(title_style).color(p.text).wrap().max_lines(3).w_full())
            .child(row().w_full().gap(8.0).items_center()
                .child(text(format!("▲ {} points", story.score)).font(TYPE_META).color(accent))
                .child(text(format!("{} comments", story.descendants)).font(TYPE_META).color(p.subtle))
                .child(text(hn::relative_time(story.time, state.now_secs)).font(TYPE_META).color(p.subtle))),
        2, selected.then_some(accent),
    )
}

fn render_comment_node(
    comment: &Item,
    story_author: &str,
    depth: usize,
    state: &State,
    p: &Palette,
) -> El {
    let is_op = !story_author.is_empty() && comment.by == story_author;
    let c_accent = if is_op {
        p.op_color()
    } else {
        p.comment_role_color(depth)
    };
    let author_ink = if is_op {
        c_accent
    } else {
        p.mix(p.text, c_accent, 0.55)
    };
    let is_collapsed = state.collapsed_comments.contains(&comment.id);
    let is_expanded = state.expanded_replies.contains(&comment.id);
    let is_loading_rep = state.loading_replies.contains(&comment.id);
    let comment_ago = hn::relative_time(comment.time, state.now_secs);
    let c_bg = if is_op {
        p.mix(p.surface2, c_accent, if p.dark { 0.11 } else { 0.08 })
    } else {
        p.mix(p.surface2, c_accent, if depth == 0 { 0.06 } else { 0.05 })
    };

    let c_upvoted = state.upvoted_ids.contains(&comment.id);
    let c_voting = state.voting_ids.contains(&comment.id);
    let is_replying = state.replying_to == Some(comment.id);
    let mut header = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(el().size(6.0, 6.0).radius(3.0).fill(c_accent))
        .child(text(comment.by.as_str()).font(TYPE_META).color(author_ink));
    if is_op {
        let op_ink = if p.dark { p.canvas } else { p.surface2 };
        header = header.child(
            p.float_shadow(
                el().px(6.0)
                    .py(1.5)
                    .radius(5.0)
                    .fill(c_accent)
                    .child(text("OP").font(TextStyle::new(9.5, 800.0)).color(op_ink)),
                1,
                Some(c_accent),
            ),
        );
    }
    header = header
        .child(text(comment_ago).font(TYPE_META).color(p.subtle))
        .child(spacer())
        .child(upvote_chip(
            format!("vote-comment-{}", comment.id),
            "▲".to_owned(),
            c_upvoted,
            c_voting,
            p,
            {
                let cid = comment.id;
                move |state| state.toggle_upvote(cid)
            },
        ))
        .child(
            el().key(format!("collapse-{}", comment.id))
                .role("button")
                .label(if is_collapsed { "Expand comment" } else { "Collapse comment" })
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(20.0, 20.0)
                .radius(5.0)
                .hover_fill(p.surface3)
                .center()
                .on_press({
                    let cid = comment.id;
                    move |state: &mut State| state.toggle_collapse_comment(cid)
                })
                .child(
                    text(if is_collapsed { "+" } else { "−" })
                        .font(TYPE_META)
                        .color(p.subtle),
                ),
        );

    let mut inner = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(10.0)
        .gap(6.0)
        .child(header);

    let d_font = state.settings.font_scale.delta();
    let body_font = TextStyle::new(13.5 + d_font, 400.0).lh(21.5 + d_font * 1.4);
    if !is_collapsed {
        let body = comment
            .text
            .as_deref()
            .map(hn::plain_text)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "[comment unavailable]".to_owned());
        inner = inner.child(
            text(body)
                .font(body_font)
                .color(p.text)
                .wrap_anywhere()
                .selectable(true)
                .w_full(),
        );

        let mut action_row = row().w_full().gap(8.0).items_center();
        if depth < MAX_REPLY_DEPTH && !comment.kids.is_empty() {
            let count = comment.kids.len();
            let toggle_label = if is_expanded {
                format!("▾ Hide {count} {}", if count == 1 { "reply" } else { "replies" })
            } else {
                format!("▸ {count} {}", if count == 1 { "reply" } else { "replies" })
            };
            let toggle_bg = p.mix(p.surface3, c_accent, if p.dark { 0.14 } else { 0.10 });
            action_row = action_row.child(p.float_shadow(
                row()
                    .key(format!("replies-toggle-{}", comment.id))
                    .role("button")
                    .label(toggle_label.clone())
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .h(24.0)
                    .px(9.0)
                    .items_center()
                    .radius(7.0)
                    .fill(toggle_bg)
                    .hover_fill(p.hover_surface(toggle_bg, Some(c_accent)))
                    .press_fill(p.press_surface(toggle_bg, Some(c_accent)))
                    .on_press({
                        let cid = comment.id;
                        let kids = comment.kids.clone();
                        move |state: &mut State| state.toggle_replies(cid, kids.clone())
                    })
                    .child(text(toggle_label).font(TYPE_META).color(c_accent)),
                1,
                None,
            ));
        }
        if depth < MAX_REPLY_DEPTH {
            let reply_bg = if is_replying { p.accent_bg } else { p.surface3 };
            action_row = action_row.child(p.float_shadow(
                row()
                    .key(format!("reply-btn-{}", comment.id))
                    .role("button")
                    .label("Reply")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .h(24.0)
                    .px(9.0)
                    .items_center()
                    .radius(7.0)
                    .fill(reply_bg)
                    .hover_fill(p.hover_surface(reply_bg, is_replying.then_some(p.accent)))
                    .press_fill(p.press_surface(reply_bg, is_replying.then_some(p.accent)))
                    .on_press({
                        let cid = comment.id;
                        move |state: &mut State| state.open_reply_box(cid)
                    })
                    .child(
                        text(if is_replying { "Cancel" } else { "Reply" })
                            .font(TYPE_META)
                            .color(if is_replying { p.accent } else { p.muted }),
                    ),
                1,
                None,
            ));
        }
        if is_loading_rep {
            action_row = action_row.child(spinner(12.0, c_accent));
        }
        if depth < MAX_REPLY_DEPTH {
            inner = inner.child(action_row);
        }

        if is_replying {
            let mut reply_box = col()
                .key(format!("reply-box-{}", comment.id))
                .w_full()
                .pt(4.0)
                .gap(6.0)
                .child(form_field(
                    "reply-draft",
                    "Write a reply…",
                    &state.reply_draft,
                    true,
                    p,
                    |s| &mut s.reply_draft,
                    |_, _| {},
                ));
            if let Some(err) = &state.reply_error {
                reply_box = reply_box.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap());
            }
            let cid = comment.id;
            let mut send_row = row().gap(8.0).items_center().child(pill_button(
                "send-reply",
                if state.reply_busy { "Sending…" } else { "Send reply" },
                true,
                Some(c_accent),
                p,
                move |s, _| s.post_reply(cid),
            ));
            if state.reply_busy {
                send_row = send_row.child(spinner(12.0, c_accent));
            }
            inner = inner.child(
                reply_box
                    .child(send_row)
                    .transition(
                        Transition::offset(0.0, -8.0)
                            .combined(Transition::opacity())
                            .springs(motion::pair::SNAP),
                    )
                    .enter_in_instant(),
            );
        }
    }

    let card = p
        .float_shadow(
            row()
                .key(format!("comment-{}", comment.id))
                .w_full()
                .radius(12.0)
                .clip_rounded(12.0)
                .fill(c_bg)
                .child(
                    el().w(if is_op { 3.5 } else { 2.5 })
                        .h_full()
                        .fill(if is_op { c_accent } else { p.tint(c_accent, 0.72) }),
                )
                .child(inner),
            2,
            is_op.then_some(c_accent),
        )
        .transition(
            Transition::offset(0.0, 8.0)
                .combined(Transition::opacity())
                .springs(motion::pair::SNAP),
        )
        .enter_in_instant();

    if is_collapsed || !is_expanded || depth >= MAX_REPLY_DEPTH {
        return card;
    }

    let mut thread = col().w_full().gap(8.0).child(card);
    if is_loading_rep {
        thread = thread.child(
            row()
                .key(format!("replies-loading-{}", comment.id))
                .w_full()
                .pl(12.0)
                .gap(10.0)
                .child(el().w(1.5).h_full().radius(0.75).fill(p.tint(c_accent, 0.50)))
                .child(col().grow(1.0).shrink().min_w(0.0).child(comment_skeletons(1, p)))
                .transition(Transition::opacity().springs(motion::pair::SNAP)),
        );
    } else if let Some(children) = state.replies.get(&comment.id)
        && !children.is_empty()
    {
        let child_list = children.iter().fold(col().grow(1.0).shrink().min_w(0.0).gap(8.0), |col_el, rep| {
            col_el.child(render_comment_node(rep, story_author, depth + 1, state, p))
        });
        thread = thread.child(
            row()
                .key(format!("replies-of-{}", comment.id))
                .w_full()
                .pl(12.0)
                .gap(10.0)
                .child(el().w(1.5).h_full().radius(0.75).fill(p.tint(c_accent, 0.50)))
                .child(child_list)
                .transition(
                    Transition::offset(0.0, -8.0)
                        .combined(Transition::opacity())
                        .springs(motion::pair::SETTLE),
                )
                .enter_in_instant(),
        );
    }
    thread
}

fn view_side_panel(state: &State, compact: bool, panel_w: f32, p: &Palette) -> El {
    let Some(story) = state.selected_story() else {
        return el();
    };
    let saved = state.bookmarks.contains(&story.id);
    let copied = state.copied_story_id == Some(story.id);
    let meta = state.cards.get(&story.id);
    let fav = state.favicons.get(story.domain());
    let accent = p.post_color(story.domain(), meta);
    let ago = hn::relative_time(story.time, state.now_secs);
    let upvoted = state.upvoted_ids.contains(&story.id);
    let voting = state.voting_ids.contains(&story.id);
    let shown_score = story.score.saturating_add(u32::from(upvoted));
    let byline = if ago.is_empty() {
        format!(
            "{shown_score} points · by {} · {} comments",
            story.by, story.descendants
        )
    } else {
        format!(
            "{shown_score} points · by {} · {} comments · {ago}",
            story.by, story.descendants
        )
    };

    let topbar = p.float_shadow(
        row()
            .key("panel-topbar")
            .w_full()
            .h(48.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .corners([16.0, 16.0, 0.0, 0.0])
            .fill(p.mix(p.surface2, accent, if p.dark { 0.06 } else { 0.04 }))
            .child(avatar_el(story.domain(), fav, accent, 18.0, 4.0, p))
            .child(
                text(story.domain())
                    .font(TYPE_LABEL)
                    .color(accent)
                    .truncate()
                    .shrink(),
            )
            .child(spacer())
            .child(pill_button("close-panel", "×", false, None, p, |state, _tx| {
                state.close_panel();
            })),
        1,
        None,
    );

    let mut actions = row().w_full().gap(6.0).flex_wrap().child(pill_button(
        "panel-vote-story",
        &if voting {
            "Voting…".to_owned()
        } else {
            format!("▲ {shown_score}")
        },
        upvoted,
        Some(p.ramps[5]),
        p,
        {
            let id = story.id;
            move |state, _| state.toggle_upvote(id)
        },
    ));
    if story.external_url().is_some() {
        actions = actions.child(pill_button(
            "open-article",
            "Open ↗",
            true,
            Some(accent),
            p,
            |state, tx| state.open_external(tx, true),
        ));
    }
    actions = actions
        .child(pill_button(
            "open-hn",
            "HN ↗",
            story.external_url().is_none(),
            Some(accent),
            p,
            |state, tx| state.open_external(tx, false),
        ))
        .child(pill_button(
            "copy-link",
            if copied { "Copied ✓" } else { "Copy" },
            false,
            Some(accent),
            p,
            |state, tx| state.copy_current_link(tx),
        ))
        .child(pill_button(
            "toggle-bookmark",
            if saved { "Saved ✓" } else { "Save" },
            false,
            Some(accent),
            p,
            |state, tx| {
                tx.instant();
                state.toggle_bookmark();
            },
        ));

    let has_good_thumb = meta
        .and_then(|m| m.image.as_ref())
        .and_then(MediaSlot::pixels)
        .is_some_and(is_good_thumbnail);
    let mut article = col().w_full().gap(14.0);
    if has_good_thumb || (meta.is_none() && story.external_url().is_some()) {
        article = article.child(thumbnail_el(
            story,
            meta,
            fav,
            accent,
            if compact { 160.0 } else { 208.0 },
            10.0,
            false,
            p,
        ));
    }
    article = article
        .child(
            text(story.title.as_str())
                .font(if compact {
                    TYPE_TITLE_COMPACT
                } else {
                    TYPE_TITLE
                })
                .color(p.text)
                .wrap()
                .selectable(true)
                .w_full(),
        )
        .child(
            text(byline)
                .font(TYPE_META)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(actions);

    if let Some(summary) = meta.and_then(|m| m.summary.as_deref()) {
        let source = meta
            .and_then(|m| m.summary_source.as_deref())
            .unwrap_or("excerpt");
        article = article.child(
            p.float_shadow(
                col()
                    .key("summary-card")
                    .w_full()
                    .padding(14.0)
                    .gap(6.0)
                    .radius(12.0)
                    .fill(p.mix(p.surface2, accent, 0.07))
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .items_center()
                            .child(text("SUMMARY").font(TYPE_SECTION).color(accent))
                            .child(spacer())
                            .child(text(source).font(TYPE_META).color(p.subtle))
                            .child(if state.settings.use_local_model
                                && source == "excerpt"
                                && story.external_url().is_some()
                            {
                                pill_button(
                                    "summarize-local",
                                    "Summarize",
                                    false,
                                    Some(accent),
                                    p,
                                    |s, _| {
                                        if let Some(st) = s.selected_story().cloned() {
                                            s.upgrade_summary_for_story(&st);
                                        }
                                    },
                                )
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(summary)
                            .font(TYPE_BODY)
                            .color(p.text)
                            .wrap_anywhere()
                            .selectable(true)
                            .w_full(),
                    ),
                2,
                None,
            ),
        );
    } else if (state.loading_preview || meta.is_none()) && story.external_url().is_some() {
        article = article.child(
            p.float_shadow(
                col()
                    .key("summary-skel")
                    .w_full()
                    .padding(14.0)
                    .gap(8.0)
                    .radius(12.0)
                    .fill(p.surface2)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .child(text("SUMMARY").font(TYPE_SECTION).color(p.subtle))
                            .child(spacer())
                            .child(spinner(12.0, accent)),
                    )
                    .child(skeleton_bar(None, 11.0, 4.0, 0.0, p))
                    .child(skeleton_bar(Some(0.72), 11.0, 4.0, 0.1, p)),
                2,
                None,
            ),
        );
    }

    if let Some(raw_text) = story.text.as_deref() {
        let decoded = hn::plain_text(raw_text);
        if !decoded.is_empty() {
            article = article.child(
                p.float_shadow(
                    el().w_full()
                        .padding(14.0)
                        .radius(12.0)
                        .fill(p.surface2)
                        .child(
                            text(decoded)
                                .font(TYPE_BODY)
                                .color(p.text)
                                .wrap_anywhere()
                                .selectable(true)
                                .w_full(),
                        ),
                    2,
                    None,
                ),
            );
        }
    }

    let mut discussion_header = row()
        .w_full()
        .pt(6.0)
        .items_center()
        .gap(8.0)
        .child(text("DISCUSSION").font(TYPE_SECTION).color(p.subtle))
        .child(spacer());
    if state.loading_comments {
        discussion_header = discussion_header
            .child(spinner(13.0, accent))
            .child(text("Loading…").font(TYPE_META).color(p.subtle));
    } else if !state.comments.is_empty() {
        let total = state.comment_ids.len().max(state.comments.len());
        let label = if total > state.comments.len() {
            format!("{} of {total}", state.comments.len())
        } else {
            format!("{} top-level", state.comments.len())
        };
        discussion_header = discussion_header.child(text(label).font(TYPE_META).color(p.subtle));
    }

    article = article.child(discussion_header);

    if state.session.is_some() {
        let mut composer = col()
            .key("comment-composer")
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(p.surface2)
            .child(form_field(
                "comment-draft",
                "Write a comment…",
                &state.comment_draft,
                true,
                p,
                |s| &mut s.comment_draft,
                |_, _| {},
            ));
        if let Some(err) = &state.comment_error {
            composer = composer.child(text(err.as_str()).font(TYPE_META).color(p.danger).wrap());
        }
        if let Some(msg) = &state.comment_status {
            composer = composer.child(text(msg.as_str()).font(TYPE_META).color(p.ramps[3]).wrap());
        }
        let mut post_row = row().w_full().gap(8.0).items_center().child(pill_button(
            "post-comment",
            if state.comment_busy { "Posting…" } else { "Post comment" },
            true,
            Some(accent),
            p,
            |s, _| s.post_top_comment(),
        ));
        if state.comment_busy {
            post_row = post_row.child(spinner(12.0, accent));
        }
        article = article.child(p.float_shadow(composer.child(post_row), 2, None));
    } else {
        article = article.child(pill_button(
            "signin-to-comment",
            "Sign in to comment or upvote",
            false,
            Some(p.ramps[5]),
            p,
            |s, tx| {
                tx.instant();
                s.open_login(Some("Sign in to comment or upvote."));
            },
        ));
    }

    if let Some(error) = &state.comments_error {
        article = article.child(
            p.float_shadow(
                col()
                    .w_full()
                    .padding(14.0)
                    .gap(8.0)
                    .radius(12.0)
                    .fill(p.surface2)
                    .child(
                        text(format!("Could not load comments: {error}"))
                            .font(TYPE_LABEL)
                            .color(p.danger)
                            .wrap_anywhere()
                            .w_full(),
                    )
                    .child(pill_button("retry-comments", "Retry", false, None, p, |state, tx| {
                        tx.instant();
                        if let Some(id) = state.selected_story().map(|s| s.id) {
                            state.load_comments(id, true);
                        }
                    })),
                2,
                Some(p.danger),
            ),
        );
    } else if state.comments.is_empty() {
        if state.loading_comments {
            article = article.child(comment_skeletons(3, p));
        } else {
            let msg = if story.descendants == 0 {
                "No comments yet."
            } else {
                "No top-level comments available."
            };
            article = article.child(text(msg).font(TYPE_BODY).color(p.subtle).wrap().w_full());
        }
    } else {
        let mut comments = state.comments.iter().fold(col().w_full().gap(12.0), |list, comment| {
            list.child(render_comment_node(comment, &story.by, 0, state, p))
        });
        if state.loading_comments {
            comments = comments.child(comment_skeletons(2, p));
        } else if state.has_more_comments() {
            let remaining = state.comment_ids.len() - state.comments_offset;
            let label = format!("Load more ({remaining} left)");
            comments = comments.child(pill_button(
                "load-more-comments",
                &label,
                false,
                None,
                p,
                |state, _| {
                    state.load_more_comments();
                },
            ));
        }
        article = article.child(comments);
    }

    p.float_shadow(
        col()
            .key("reader-panel")
            .w(panel_w)
            .h_full()
            .min_h(0.0)
            .radius(16.0)
            .fill(p.surface1)
            .child(topbar)
            .child(
                col()
                    .key("reader")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .on_scroll_tail_gap_if(200.0, |state: &mut State, far| {
                        if !far { state.load_more_comments() } else { false }
                    })
                    .child(col().w_full().padding(18.0).pb(28.0).child(article)),
            ),
        3,
        None,
    )
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let system_dark = cx.system_dark();
    let p = Palette::for_settings(system_dark, &state.settings);
    let [top, right, bottom, left] = cx.safe_area();
    let (win_w, _) = cx.window_size();
    let compact = win_w < 920.0;
    let sidebar_w = if compact { 136.0 } else { 176.0 };
    let panel_open = state.panel != PanelMode::None
        && (state.panel != PanelMode::Story || state.selected_story().is_some());
    let panel_w = if !panel_open {
        0.0
    } else if compact {
        300.0
    } else if win_w < 1180.0 {
        360.0
    } else {
        430.0
    };
    let pad = if compact { 8.0 } else { 12.0 };
    let feed_w = (win_w - sidebar_w - panel_w - pad * 3.0).max(260.0);
    let cols = if feed_w >= 860.0 {
        3
    } else if feed_w >= 540.0 {
        2
    } else {
        1
    };
    let base_thumb: f32 = if cols >= 3 {
        152.0
    } else if cols == 2 {
        162.0
    } else {
        196.0
    };
    let thumb_h = if state.settings.compact_cards {
        (base_thumb * 0.72).round()
    } else {
        base_thumb
    };

    let feeds = Feed::ALL
        .iter()
        .copied()
        .fold(col().w_full().gap(if compact { 1.0 } else { 2.0 }), |items, feed| {
            let active = state.mode == Mode::Feed(feed);
            items.child(nav_row(
                feed.label(),
                feed.label(),
                None,
                active,
                compact,
                &p,
                move |state| state.load_feed(feed, false),
            ))
        });

    let mut sidebar_body = col()
        .grow(1.0)
        .w_full()
        .pt(if compact { 0.0 } else { 8.0 })
        .pb(if compact { 8.0 } else { 14.0 })
        .px(12.0)
        .gap(if compact { 6.0 } else { 18.0 })
        .child(
            row()
                .px(10.0)
                .gap(9.0)
                .items_center()
                .child(hn_logo(24.0, &p))
                .child(text("HK").font(TYPE_BRAND).color(p.text)),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("FEEDS").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(feeds),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("LIBRARY").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(nav_row(
                    "bookmarks",
                    "Bookmarks",
                    Some(state.bookmarks.len().to_string()),
                    state.mode == Mode::Bookmarks,
                    compact,
                    &p,
                    |state| state.show_bookmarks(),
                ))
                .child(nav_row(
                    "upvoted",
                    "Upvoted",
                    Some(state.upvoted_ids.len().to_string()),
                    state.mode == Mode::Upvoted,
                    compact,
                    &p,
                    |state| state.show_upvoted(),
                ))
                .child(nav_row(
                    "settings",
                    "Settings",
                    None,
                    state.panel == PanelMode::Settings,
                    compact,
                    &p,
                    |state| state.open_settings(),
                )),
        )
        .child(spacer());

    if let Some(session) = &state.session {
        sidebar_body = sidebar_body.child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("ACCOUNT").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(
                    row()
                        .px(10.0)
                        .gap(6.0)
                        .items_center()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(p.ramps[3]))
                        .child(
                            text(format!("@{}", session.username))
                                .font(TYPE_LABEL)
                                .color(p.text)
                                .truncate()
                                .shrink(),
                        ),
                )
                .child(nav_row(
                    "new-post",
                    "+ New post",
                    None,
                    state.panel == PanelMode::Submit,
                    compact,
                    &p,
                    |state| state.open_submit(),
                ))
                .child(nav_row("sign-out", "Sign out", None, false, compact, &p, |state| {
                    state.sign_out();
                })),
        );
    } else {
        sidebar_body = sidebar_body.child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    el().px(10.0)
                        .child(text("ACCOUNT").font(TYPE_SECTION).color(p.subtle)),
                )
                .child(nav_row(
                    "sign-in",
                    "Sign in",
                    None,
                    state.panel == PanelMode::Login,
                    compact,
                    &p,
                    |state| state.open_login(None),
                )),
        );
    }

    if !compact {
        sidebar_body = sidebar_body.child(
            el().px(10.0).child(
                text("j/k move · esc close\nb save · r refresh")
                    .font(TYPE_META)
                    .color(p.subtle),
            ),
        );
    }

    let sidebar = p.float_shadow(
        col()
            .key("sidebar")
            .w(sidebar_w)
            .h_full()
            .radius(16.0)
            .fill(p.surface1)
            .child(
                el().key("titlebar-drag")
                    .w_full()
                    .h(48.0)
                    .window_drag(),
            )
            .child(sidebar_body),
        3,
        None,
    );

    let search = p.float_shadow(
        row()
            .grow(1.0)
            .shrink()
            .min_w(100.0)
            .max_w(280.0)
            .h(32.0)
            .px(12.0)
            .items_center()
            .radius(16.0)
            .fill(p.surface2)
            .child(
                text_input(&state.query, TYPE_LABEL)
                    .key("search")
                    .label("Search Hacker News")
                    .placeholder(if compact { "Search…" } else { "Search stories…" }, p.subtle)
                    .single_line()
                    .color(p.text)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .on_edit(|state: &mut State| &mut state.query)
                    .on_submit(|state: &mut State, _| state.search()),
            ),
        1,
        None,
    );

    let mut feed_header_row = row()
        .key("feed-header")
        .w_full()
        .h(48.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .radius(14.0)
        .fill(p.surface1)
        .child(
            text(state.mode.title())
                .key("feed-title")
                .font(TYPE_HEADING)
                .color(p.text)
                .truncate()
                .shrink(),
        )
        .child(spacer().key("feed-spacer"))
        .child(search.key("feed-search"));
    if !compact {
        feed_header_row = feed_header_row.child(pill_button(
            "sort",
            state.sort_by.label(),
            false,
            None,
            &p,
            |state, _| state.cycle_sort(),
        ));
    }
    if state.loading_stories {
        feed_header_row = feed_header_row.child(
            spinner(14.0, p.accent)
                .key("feed-spinner")
                .transition(
                    Transition::scale(0.6)
                        .combined(Transition::opacity())
                        .springs(motion::pair::SNAP),
                ),
        );
    }
    if !compact {
        feed_header_row = feed_header_row.child(pill_button(
            "header-new-post",
            "+ Post",
            false,
            Some(p.ramps[5]),
            &p,
            |state, tx| {
                tx.instant();
                state.open_submit();
            },
        ));
    }
    let feed_header = p.float_shadow(
        feed_header_row.child(pill_button("refresh", "Refresh", false, None, &p, |state, _tx| {
            state.refresh();
        })),
        2,
        None,
    );

    let mut feed_content = col()
        .key(format!("feed-{}", state.mode.title()))
        .w_full()
        .pt(14.0)
        .pb(28.0)
        .px(10.0)
        .gap(16.0)
        .transition(
            Transition::offset(0.0, 8.0)
                .combined(Transition::opacity())
                .springs(motion::pair::SNAP),
        )
        .enter_in_instant();
    if let Some(error) = &state.stories_error {
        feed_content = feed_content.child(
            p.float_shadow(
                col()
                    .key("stories-error")
                    .w_full()
                    .padding(16.0)
                    .gap(10.0)
                    .radius(14.0)
                    .fill(p.surface1)
                    .child(
                        text("Could not load stories")
                            .font(TYPE_HEADING)
                            .color(p.danger),
                    )
                    .child(
                        text(error.as_str())
                            .font(TYPE_META)
                            .color(p.muted)
                            .wrap_anywhere()
                            .w_full(),
                    )
                    .child(pill_button("retry", "Retry", false, None, &p, |state, tx| {
                        tx.instant();
                        state.refresh();
                    })),
                2,
                Some(p.danger),
            ),
        );
    }

    let mut grid_rows = col()
        .key(format!("story-grid-{cols}"))
        .w_full()
        .gap(16.0)
        .transition(Transition::none())
        .instant_changes();
    let visible_stories: Vec<(usize, &Item)> = state
        .stories
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            story_visible(
                s,
                &state.mode,
                state.settings.hide_jobs,
                &state.muted_terms_edit.text,
            )
        })
        .collect();
    if state.stories.is_empty() && state.stories_error.is_none() {
        if state.loading_stories {
            let total_skel = cols * 3;
            let mut idx = 0;
            while idx < total_skel {
                let mut line = row()
                    .key(format!("skel-row-{idx}"))
                    .w_full()
                    .gap(16.0)
                    .items_start();
                for _ in 0..cols {
                    line = line.child(card_skeleton(
                        format!("story-skel-{idx}"),
                        thumb_h,
                        state.settings.show_thumbnails,
                        (idx as f32) * 0.08,
                        &p,
                    ));
                    idx += 1;
                }
                grid_rows = grid_rows.child(line);
            }
        } else {
            let empty = match state.mode {
                Mode::Bookmarks => "No saved stories yet. Bookmark any story to read it later.",
                Mode::Upvoted => "No upvoted items yet in this session.",
                Mode::Search(_) => "No matching stories found.",
                Mode::Feed(_) => "No stories loaded. Press Refresh to fetch from Hacker News.",
            };
            grid_rows = grid_rows.child(
                el().key("feed-empty")
                    .w_full()
                    .padding(16.0)
                    .child(text(empty).font(TYPE_BODY).color(p.subtle).wrap().w_full()),
            );
        }
    } else if visible_stories.is_empty() && state.stories_error.is_none() {
        grid_rows = grid_rows.child(
            el().key("feed-filtered-empty")
                .w_full()
                .padding(16.0)
                .child(
                    text("All loaded stories are hidden by your active filters in Settings.")
                        .font(TYPE_BODY)
                        .color(p.subtle)
                        .wrap()
                        .w_full(),
                ),
        );
    } else {
        let has_spotlight = visible_stories.len() > 1;
        if has_spotlight {
            let &(orig_idx, story) = &visible_stories[0];
            grid_rows = grid_rows.child(spotlight_card(orig_idx, story, state, &p));
        }
        let start = usize::from(has_spotlight);
        let mut idx = start;
        while idx < visible_stories.len() {
            let mut line = row()
                .key(format!("feed-row-{idx}"))
                .w_full()
                .gap(16.0)
                .items_start();
            for col_i in 0..cols {
                if let Some(&(orig_idx, story)) = visible_stories.get(idx + col_i) {
                    line = line.child(story_card(orig_idx, story, thumb_h, state, &p));
                } else {
                    line = line.child(
                        el().key(format!("feed-pad-{idx}-{col_i}"))
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0),
                    );
                }
            }
            grid_rows = grid_rows.child(line);
            idx += cols;
        }
        if state.loading_stories {
            let mut skel_row = row()
                .key("feed-more-skel-row")
                .w_full()
                .gap(16.0)
                .items_start();
            for col_i in 0..cols {
                skel_row = skel_row.child(card_skeleton(
                    format!("more-skel-{col_i}"),
                    thumb_h,
                    state.settings.show_thumbnails,
                    col_i as f32 * 0.1,
                    &p,
                ));
            }
            grid_rows = grid_rows.child(skel_row);
        } else if state.has_more_stories() {
            let remaining = state.story_ids.len() - state.stories_offset;
            let label = format!("Load more ({remaining} left)");
            grid_rows = grid_rows.child(
                el().key("feed-load-more-wrap")
                    .w_full()
                    .pt(4.0)
                    .center()
                    .child(pill_button(
                        "load-more-stories",
                        &label,
                        false,
                        None,
                        &p,
                        |state, _| {
                            state.load_more_stories();
                        },
                    )),
            );
        }
    }
    feed_content = feed_content.child(grid_rows);

    let feed_pane = col()
        .key("feed-pane")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .gap(pad)
        .hold_landing_width()
        .child(feed_header)
        .child(
            col()
                .key("story-list")
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .on_scroll_tail_gap_if(180.0, |state: &mut State, far| {
                    if !far { state.load_more_stories() } else { false }
                })
                .child(feed_content),
        );

    let mut root = row()
        .w_full()
        .h_full()
        .pt(top + pad)
        .pb(bottom + pad)
        .pl(left + pad)
        .pr(right + pad)
        .gap(pad)
        .fill(p.canvas)
        .child(sidebar)
        .child(feed_pane);

    if panel_open {
        let panel_el = match state.panel {
            PanelMode::Story => view_side_panel(state, compact, panel_w, &p),
            PanelMode::Login => view_login_panel(state, panel_w, &p),
            PanelMode::Submit => view_submit_panel(state, panel_w, &p),
            PanelMode::Settings => view_settings_panel(state, panel_w, system_dark, &p),
            PanelMode::None => el(),
        }
        .transition(
            Transition::offset(28.0, 0.0)
                .combined(Transition::opacity())
                .springs(motion::pair::GLIDE),
        )
        .enter_in_instant();
        root = root.child(panel_el);
    }

    root
}

fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let mods = event.mods;
    if let Key::Escape = &event.key {
        if state.replying_to.is_some() {
            state.replying_to = None;
            state.reply_error = None;
            return true;
        }
        if state.panel != PanelMode::None {
            state.close_panel();
            return true;
        }
        return false;
    }
    if state.any_input_focused() {
        return false;
    }
    match &event.key {
        Key::Up if !mods.cmd && !mods.ctrl => {
            tx.instant();
            state.move_selection(-1);
            true
        }
        Key::Down if !mods.cmd && !mods.ctrl => {
            tx.instant();
            state.move_selection(1);
            true
        }
        Key::Command('r') => {
            tx.instant();
            state.refresh();
            true
        }
        Key::Text(s) if !mods.cmd && !mods.ctrl && !mods.alt => match s.as_str() {
            "j" => {
                tx.instant();
                state.move_selection(1);
                true
            }
            "k" => {
                tx.instant();
                state.move_selection(-1);
                true
            }
            "r" => {
                tx.instant();
                state.refresh();
                true
            }
            "b" => {
                tx.instant();
                state.toggle_bookmark();
                true
            }
            "o" => {
                state.open_external(tx, true);
                true
            }
            "c" => {
                state.open_external(tx, false);
                true
            }
            _ => false,
        },
        _ => false,
    }
}

fn poll(state: &mut State, _: f64, tx: &mut Tx) -> bool {
    let mut changed = false;

    if state.scroll_reader_top {
        state.scroll_reader_top = false;
        tx.scroll_to_instant("reader", 0.0, 0.0);
        changed = true;
    }

    if state.scroll_settings_top {
        state.scroll_settings_top = false;
        tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
        changed = true;
    }

    if let Some(key) = state.scroll_list_key.take() {
        tx.scroll_center_unless_visible_in("story-list", key);
        changed = true;
    }

    let stories_gen = state.stories_gen.load(Ordering::Relaxed);
    let comments_gen = state.comments_gen.load(Ordering::Relaxed);
    while let Ok(msg) = state.stream_rx.try_recv() {
        match msg {
            StreamMsg::FeedIdsLoaded { generation, ids } => {
                if generation != stories_gen {
                    continue;
                }
                state.story_ids = ids;
                if state.story_ids.is_empty() {
                    state.loading_stories = false;
                    changed = true;
                }
            }
            StreamMsg::StoriesPage {
                generation,
                items,
                next_offset,
                replace,
            } => {
                if generation != stories_gen {
                    continue;
                }
                state.now_secs = now_secs();
                state.request_favicons_for(&items);
                state.request_card_previews(&items, generation);
                if replace {
                    state.stories = items;
                    state.selected = None;
                } else {
                    state.stories.extend(items);
                }
                state.stories_offset = next_offset;
                if state.sort_by != SortBy::Rank {
                    state.sort_stories();
                }
                state.loading_stories = false;
                changed = true;
            }
            StreamMsg::StoriesError { generation, error } => {
                if generation != stories_gen {
                    continue;
                }
                state.loading_stories = false;
                state.stories_error = Some(error);
                changed = true;
            }
            StreamMsg::CommentIdsLoaded {
                generation,
                story_id,
                ids,
            } => {
                if generation != comments_gen
                    || state.selected_story().is_none_or(|s| s.id != story_id)
                {
                    continue;
                }
                state.comment_ids = ids;
                changed = true;
            }
            StreamMsg::CommentsPage {
                generation,
                story_id,
                items,
                next_offset,
            } => {
                if generation != comments_gen
                    || state.selected_story().is_none_or(|s| s.id != story_id)
                {
                    continue;
                }
                state.comments.extend(items);
                state.comments_offset = next_offset;
                state.loading_comments = false;
                changed = true;
            }
            StreamMsg::CommentsError {
                generation,
                story_id,
                error,
            } => {
                if generation != comments_gen
                    || state.selected_story().is_none_or(|s| s.id != story_id)
                {
                    continue;
                }
                state.loading_comments = false;
                state.comments_error = Some(error);
                changed = true;
            }
            StreamMsg::RepliesLoaded { parent_id, items } => {
                state.loading_replies.remove(&parent_id);
                state.replies.insert(parent_id, items);
                changed = true;
            }
            StreamMsg::CardPreview {
                generation,
                story_id,
                preview,
            } => {
                if generation != stories_gen {
                    continue;
                }
                state.store_card_meta(story_id, preview);
                if state.selected_story().is_some_and(|s| s.id == story_id) {
                    state.loading_preview = false;
                }
                changed = true;
            }
            StreamMsg::Favicon { host, bytes } => {
                if let Some(cache) = &state.image_cache {
                    let img = cache.load(bytes);
                    state.favicons.insert(host, MediaSlot::Decoded(img));
                    changed = true;
                }
            }
            StreamMsg::LoginResult(result) => {
                state.auth_busy = false;
                match result {
                    Ok(session) => {
                        state.login_pw = SecretInput::empty();
                        state.auth_error = None;
                        state.auth_status = Some(format!("Signed in as @{}", session.username));
                        state.session = Some(session.clone());
                        state.persist_session(Some(session));
                        if state.selected_story().is_some() {
                            state.panel = PanelMode::Story;
                        }
                    }
                    Err(err) => {
                        state.auth_error = Some(err);
                    }
                }
                changed = true;
            }
            StreamMsg::VoteResult {
                item_id,
                unvote,
                result,
            } => {
                state.voting_ids.remove(&item_id);
                if let Err(err) = result {
                    // Roll back optimistic toggle.
                    if unvote {
                        state.upvoted_ids.insert(item_id);
                    } else {
                        state.upvoted_ids.remove(&item_id);
                    }
                    state.comment_error = Some(err);
                }
                changed = true;
            }
            StreamMsg::CommentPosted {
                parent_id,
                is_reply,
                result,
            } => {
                if is_reply {
                    state.reply_busy = false;
                } else {
                    state.comment_busy = false;
                }
                match result {
                    Ok(()) => {
                        if is_reply {
                            state.reply_draft.text.clear();
                            state.replying_to = None;
                            state.reply_error = None;
                            state.expanded_replies.insert(parent_id);
                            state.replies.remove(&parent_id);
                            if let Ok(client) = state.client.clone()
                                && let Some(waker) = state.waker.clone()
                            {
                                let tx = state.stream_tx.clone();
                                state.loading_replies.insert(parent_id);
                                std::thread::spawn(move || {
                                    if let Ok(kids) = client.story_kids(parent_id, true) {
                                        let items = client
                                            .items_cached(&kids[..kids.len().min(REPLIES_LIMIT)], false)
                                            .unwrap_or_default();
                                        let _ = tx.send(StreamMsg::RepliesLoaded { parent_id, items });
                                    }
                                    waker();
                                });
                            }
                        } else {
                            state.comment_draft.text.clear();
                            state.comment_error = None;
                            state.comment_status = Some("Posted! Refreshing thread…".to_owned());
                            state.load_comments(parent_id, true);
                        }
                    }
                    Err(err) => {
                        if is_reply {
                            state.reply_error = Some(err);
                        } else {
                            state.comment_error = Some(err);
                        }
                    }
                }
                changed = true;
            }
            StreamMsg::PostSubmitted(result) => {
                state.submit_busy = false;
                match result {
                    Ok(()) => {
                        state.submit_title.text.clear();
                        state.submit_url.text.clear();
                        state.submit_text.text.clear();
                        state.submit_error = None;
                        state.submit_status = Some("Post submitted to Hacker News!".to_owned());
                        state.load_feed(Feed::New, true);
                    }
                    Err(err) => {
                        state.submit_error = Some(err);
                    }
                }
                changed = true;
            }
            StreamMsg::OllamaModels(res) => {
                state.ollama_busy = false;
                match res {
                    Ok(models) => {
                        let count = models.len();
                        state.ollama_models = models;
                        state.ollama_status = Some(if count == 0 {
                            "Ollama connected, no local models installed yet.".to_owned()
                        } else {
                            format!("Ollama connected · {count} local {} ready", if count == 1 { "model" } else { "models" })
                        });
                    }
                    Err(err) => {
                        state.ollama_models.clear();
                        state.ollama_status = Some(err);
                    }
                }
                changed = true;
            }
        }
    }

    if let Some(loaded) = state.preview_req.take() {
        state.store_card_meta(loaded.story_id, loaded.preview);
        if state
            .selected_story()
            .is_some_and(|story| story.id == loaded.story_id)
        {
            state.loading_preview = false;
        }
        changed = true;
    }

    if let Some(Err(error)) = state.writes.take() {
        state.stories_error = Some(format!("Could not save state: {error}"));
        changed = true;
    }

    // Lazily sample dominant colors once async-decoded network thumbnails become ready.
    for meta in state.cards.values_mut() {
        if !meta.accent_sampled
            && let Some(px) = meta.image.as_ref().and_then(MediaSlot::pixels)
            && px.size().0 > 0
        {
            meta.accent_sampled = true;
            if let Some(sampled) = sample_dominant_color(px) {
                meta.accent = Some(sampled);
                changed = true;
            }
        }
    }

    changed
}

fn solid_icon(r: u8, g: u8, b: u8) -> Pixels {
    let mut buf = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16u8 {
        for x in 0..16u8 {
            let shade = ((x as u16 + y as u16) * 2) as u8;
            buf.extend_from_slice(&[
                r.saturating_add(shade / 3),
                g.saturating_add(shade / 4),
                b.saturating_add(shade / 2),
                255,
            ]);
        }
    }
    Pixels::from_rgba(16, 16, buf)
}

fn sample_thumb(c0: [f32; 3], c1: [f32; 3]) -> Pixels {
    let (w, h) = (480u32, 270u32);
    let mut buf = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            let t = (fx * 0.65 + fy * 0.35).clamp(0.0, 1.0);
            let wave = ((fx * 6.28).sin() * 0.5 + 0.5) * 0.14;
            let ch = |i: usize| ((c0[i] * (1.0 - t) + c1[i] * t + wave * 40.0).clamp(0.0, 255.0)) as u8;
            buf.extend_from_slice(&[ch(0), ch(1), ch(2), 255]);
        }
    }
    Pixels::from_rgba(w, h, buf)
}

fn sample_stories(now: u64) -> (Vec<Item>, Vec<Item>) {
    let stories = vec![
        Item {
            id: 101,
            kind: "story".to_owned(),
            title: "Building a native GPU reading desk in Rust without Chromium".to_owned(),
            by: "viswajith".to_owned(),
            url: Some("https://www.rust-lang.org/learn".to_owned()),
            text: Some("Short note from the author.<p>Pure black background, vivid colors sampled directly from thumbnails, and on-demand reply threads.".to_owned()),
            score: 412,
            descendants: 128,
            time: Some(now.saturating_sub(3 * 3600)),
            kids: vec![201, 202],
            deleted: false,
            dead: false,
        },
        Item {
            id: 102,
            kind: "story".to_owned(),
            title: "Show HN: Fast SQLite backups over object storage".to_owned(),
            by: "alice".to_owned(),
            url: Some("https://blog.example.com/sqlite-wal".to_owned()),
            text: None,
            score: 219,
            descendants: 54,
            time: Some(now.saturating_sub(7 * 3600)),
            kids: Vec::new(),
            deleted: false,
            dead: false,
        },
        Item {
            id: 103,
            kind: "story".to_owned(),
            title: "Ask HN: What tools quietly made your workday calmer this year?".to_owned(),
            by: "mira".to_owned(),
            url: None,
            text: None,
            score: 164,
            descendants: 91,
            time: Some(now.saturating_sub(86_400)),
            kids: Vec::new(),
            deleted: false,
            dead: false,
        },
        Item {
            id: 104,
            kind: "story".to_owned(),
            title: "Understanding modern GPU text rendering and subpixel contrast".to_owned(),
            by: "devon".to_owned(),
            url: Some("https://gfx.example.org/text".to_owned()),
            text: None,
            score: 305,
            descendants: 72,
            time: Some(now.saturating_sub(5 * 3600)),
            kids: Vec::new(),
            deleted: false,
            dead: false,
        },
        Item {
            id: 105,
            kind: "story".to_owned(),
            title: "Why simple caches beat clever distributed state for desktop apps".to_owned(),
            by: "maya".to_owned(),
            url: Some("https://notes.example.net/cache".to_owned()),
            text: None,
            score: 189,
            descendants: 43,
            time: Some(now.saturating_sub(11 * 3600)),
            kids: Vec::new(),
            deleted: false,
            dead: false,
        },
        Item {
            id: 106,
            kind: "story".to_owned(),
            title: "A field guide to calm, keyboard-first interfaces".to_owned(),
            by: "leo".to_owned(),
            url: Some("https://design.example.io/keys".to_owned()),
            text: None,
            score: 141,
            descendants: 29,
            time: Some(now.saturating_sub(18 * 3600)),
            kids: Vec::new(),
            deleted: false,
            dead: false,
        },
    ];
    let comments = vec![
        Item {
            id: 201,
            kind: "comment".to_owned(),
            title: String::new(),
            by: "pat".to_owned(),
            url: None,
            text: Some("Threaded reply guides and vivid thumbnail accents pop cleanly on pure black.".to_owned()),
            score: 0,
            descendants: 0,
            time: Some(now.saturating_sub(2 * 3600)),
            kids: vec![301, 302],
            deleted: false,
            dead: false,
        },
        Item {
            id: 202,
            kind: "comment".to_owned(),
            title: String::new(),
            by: "sam".to_owned(),
            url: None,
            text: Some("Copy link, sorting, read badges, and collapsible replies make scanning threads effortless.".to_owned()),
            score: 0,
            descendants: 0,
            time: Some(now.saturating_sub(42 * 60)),
            kids: Vec::new(),
            deleted: false,
            dead: false,
        },
    ];
    (stories, comments)
}

fn insert_sample_card(
    state: &mut State,
    id: u64,
    px: Pixels,
    summary: Option<&str>,
    source: Option<&str>,
) {
    let accent = sample_dominant_color(&px);
    state.cards.insert(
        id,
        CardMeta {
            image: Some(MediaSlot::Direct(px)),
            accent,
            accent_sampled: true,
            summary: summary.map(str::to_owned),
            summary_source: source.map(str::to_owned),
            done: true,
        },
    );
}

fn populate_cards(state: &mut State, open_first: bool) {
    let now = 1_766_200_000;
    state.now_secs = now;
    let (stories, comments) = sample_stories(now);
    state.bookmarks = vec![102];
    state.read_ids.clear();
    state.read_ids.insert(104);
    state.settings = Settings::default();
    state.story_ids = (101..125).collect();
    state.stories_offset = stories.len();
    state.stories = stories;
    state.comment_ids = (201..213).collect();
    state.comments_offset = comments.len();
    state.comments = comments;
    state.selected = open_first.then_some(0);
    state.panel = if open_first { PanelMode::Story } else { PanelMode::None };
    state.session = Some(Session {
        username: "viswajith".to_owned(),
        cookie: "user=demo".to_owned(),
    });
    state.upvoted_ids.insert(101);
    state.expanded_replies.insert(201);
    state.replies.insert(
        201,
        vec![
            Item {
                id: 301,
                kind: "comment".to_owned(),
                title: String::new(),
                by: "viswajith".to_owned(),
                url: None,
                text: Some("Thanks! OP replies also get a subtle badge so answers stand out.".to_owned()),
                score: 0,
                descendants: 0,
                time: Some(now.saturating_sub(90 * 60)),
                kids: Vec::new(),
                deleted: false,
                dead: false,
            },
            Item {
                id: 302,
                kind: "comment".to_owned(),
                title: String::new(),
                by: "elena".to_owned(),
                url: None,
                text: Some("And replies only load when expanded — zero wasted requests.".to_owned()),
                score: 0,
                descendants: 0,
                time: Some(now.saturating_sub(50 * 60)),
                kids: Vec::new(),
                deleted: false,
                dead: false,
            },
        ],
    );

    insert_sample_card(
        state,
        101,
        sample_thumb([82.0, 148.0, 255.0], [72.0, 232.0, 206.0]),
        Some("Catppuccin Macchiato pastels over soft floating shadows — calm, colorful, readable, with login, upvotes, comments, and post creation."),
        Some("excerpt"),
    );
    insert_sample_card(
        state,
        102,
        sample_thumb([255.0, 140.0, 66.0], [244.0, 198.0, 72.0]),
        Some("Incremental SQLite WAL snapshots streamed directly to S3-compatible buckets with low memory overhead."),
        Some("excerpt"),
    );
    state.cards.insert(
        103,
        CardMeta {
            image: None,
            accent: None,
            accent_sampled: true,
            summary: None,
            summary_source: Some("post".to_owned()),
            done: true,
        },
    );
    insert_sample_card(
        state,
        104,
        sample_thumb([196.0, 122.0, 255.0], [255.0, 96.0, 144.0]),
        None,
        None,
    );
    insert_sample_card(
        state,
        105,
        sample_thumb([62.0, 224.0, 186.0], [148.0, 228.0, 88.0]),
        None,
        None,
    );
    insert_sample_card(
        state,
        106,
        sample_thumb([84.0, 210.0, 255.0], [122.0, 148.0, 255.0]),
        None,
        None,
    );
    state.favicons.insert("rust-lang.org".to_owned(), MediaSlot::Direct(solid_icon(255, 140, 66)));
    state.favicons.insert("blog.example.com".to_owned(), MediaSlot::Direct(solid_icon(244, 198, 72)));
    state.favicons.insert("news.ycombinator.com".to_owned(), MediaSlot::Direct(solid_icon(247, 118, 142)));
    state.favicons.insert("gfx.example.org".to_owned(), MediaSlot::Direct(solid_icon(196, 122, 255)));
    state.favicons.insert("notes.example.net".to_owned(), MediaSlot::Direct(solid_icon(62, 224, 186)));
    state.favicons.insert("design.example.io".to_owned(), MediaSlot::Direct(solid_icon(84, 210, 255)));
}

fn scene_populated(state: &mut State) {
    populate_cards(state, true);
}

fn scene_grid(state: &mut State) {
    populate_cards(state, false);
}

fn scene_loading(state: &mut State) {
    state.bookmarks.clear();
    state.stories.clear();
    state.comments.clear();
    state.selected = None;
    state.loading_stories = true;
}

fn scene_error(state: &mut State) {
    state.bookmarks.clear();
    state.selected = None;
    state.panel = PanelMode::None;
    state.stories_error = Some("dns error: failed to lookup address information".to_owned());
}

fn scene_login(state: &mut State) {
    populate_cards(state, false);
    state.session = None;
    state.upvoted_ids.clear();
    state.panel = PanelMode::Login;
}

fn scene_submit(state: &mut State) {
    populate_cards(state, false);
    state.panel = PanelMode::Submit;
}

fn scene_settings(state: &mut State) {
    populate_cards(state, false);
    state.settings = Settings::default();
    state.panel = PanelMode::Settings;
}

fn scene_mono(state: &mut State) {
    populate_cards(state, false);
    state.settings = Settings {
        theme: ThemePreset::Monochrome,
        appearance: AppearanceMode::Dark,
        color_from_images: false,
        ..Settings::default()
    };
    state.panel = PanelMode::Settings;
}

fn scene_material(state: &mut State) {
    populate_cards(state, true);
    state.settings = Settings {
        theme: ThemePreset::Material,
        appearance: AppearanceMode::Light,
        ..Settings::default()
    };
    state.panel = PanelMode::Story;
}

fn scene_hn(state: &mut State) {
    populate_cards(state, true);
    state.settings = Settings {
        theme: ThemePreset::HackerNews,
        appearance: AppearanceMode::Light,
        ..Settings::default()
    };
    state.panel = PanelMode::Story;
}

fn scene_yt(state: &mut State) {
    populate_cards(state, false);
    state.settings = Settings {
        theme: ThemePreset::YouTube,
        appearance: AppearanceMode::Dark,
        ..Settings::default()
    };
    state.panel = PanelMode::Settings;
}

fn scene_mono_dark(state: &mut State) {
    populate_cards(state, true);
    state.settings = Settings {
        theme: ThemePreset::Monochrome,
        appearance: AppearanceMode::Dark,
        color_from_images: false,
        ..Settings::default()
    };
    state.panel = PanelMode::Story;
}

fn scene_mono_light(state: &mut State) {
    populate_cards(state, true);
    state.settings = Settings {
        theme: ThemePreset::Monochrome,
        appearance: AppearanceMode::Light,
        color_from_images: false,
        ..Settings::default()
    };
    state.panel = PanelMode::Story;
}

fn scene_nord(state: &mut State) {
    populate_cards(state, true);
    state.settings = Settings {
        theme: ThemePreset::Nord,
        appearance: AppearanceMode::Dark,
        ..Settings::default()
    };
    state.panel = PanelMode::Story;
}

fn scene_rose(state: &mut State) {
    populate_cards(state, true);
    state.settings = Settings {
        theme: ThemePreset::RosePine,
        appearance: AppearanceMode::Dark,
        ..Settings::default()
    };
    state.panel = PanelMode::Story;
}

fn main() {
    let spec = AppSpec {
        min_size: Some((720.0, 520.0)),
        scenes: &[
            ("populated", scene_populated),
            ("grid", scene_grid),
            ("loading", scene_loading),
            ("error", scene_error),
            ("login", scene_login),
            ("submit", scene_submit),
            ("settings", scene_settings),
            ("mono", scene_mono),
            ("mono-dark", scene_mono_dark),
            ("mono-light", scene_mono_light),
            ("material", scene_material),
            ("hn", scene_hn),
            ("yt", scene_yt),
            ("nord", scene_nord),
            ("rose", scene_rose),
        ],
        setup: Some(|state: &mut State, waker| {
            state.preview_req.set_waker(waker.clone());
            state.writes.set_waker(waker.clone());
            state.image_cache = Some(ImageCache::new(waker.clone()));
            state.waker = Some(waker);
        }),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("HK", (1280.0, 820.0), || unreachable!(), view)
    };
    let app = App::new(spec).chrome(Chrome {
        full_size_content: true,
        traffic_lights: Some((26.0, 28.0)),
        drag_regions: false,
    });
    let handle = app.handle();
    app.init(|| {
        let prefs = Prefs::open(APP_ID);
        let bookmarks = prefs.get::<Vec<u64>>(BOOKMARKS_KEY).unwrap_or_default();
        let settings = prefs.get::<Settings>(SETTINGS_KEY).unwrap_or_default();
        let muted_terms_edit = TextEdit::new(&settings.muted_terms);
        let session = prefs.get::<Session>(SESSION_KEY);
        let read_ids: HashSet<u64> = prefs
            .get::<Vec<u64>>(READ_IDS_KEY)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let (stream_tx, stream_rx) = mpsc::channel();
        State {
            mode: Mode::Feed(Feed::Top),
            last_feed: Feed::Top,
            sort_by: SortBy::Rank,
            story_ids: Vec::new(),
            stories_offset: 0,
            stories: Vec::new(),
            comment_ids: Vec::new(),
            comments_offset: 0,
            comments: Vec::new(),
            replies: HashMap::new(),
            expanded_replies: HashSet::new(),
            loading_replies: HashSet::new(),
            collapsed_comments: HashSet::new(),
            query: TextEdit::new(""),
            bookmarks,
            read_ids,
            copied_story_id: None,
            selected: None,
            panel: PanelMode::None,
            settings,
            session,
            upvoted_ids: HashSet::new(),
            voting_ids: HashSet::new(),
            login_user: TextEdit::new(""),
            login_pw: SecretInput::empty(),
            auth_busy: false,
            auth_error: None,
            auth_status: None,
            submit_title: TextEdit::new(""),
            submit_url: TextEdit::new(""),
            submit_text: TextEdit::new(""),
            submit_busy: false,
            submit_error: None,
            submit_status: None,
            comment_draft: TextEdit::new(""),
            comment_busy: false,
            comment_error: None,
            comment_status: None,
            replying_to: None,
            reply_draft: TextEdit::new(""),
            reply_busy: false,
            reply_error: None,
            muted_terms_edit,
            loading_stories: false,
            loading_comments: false,
            loading_preview: false,
            ollama_models: Vec::new(),
            ollama_busy: false,
            ollama_status: None,
            cache_status: None,
            stories_error: None,
            comments_error: None,
            scroll_reader_top: false,
            scroll_settings_top: false,
            scroll_list_key: None,
            stories_gen: Arc::new(AtomicU64::new(0)),
            comments_gen: Arc::new(AtomicU64::new(0)),
            stream_tx,
            stream_rx,
            preview_req: Latest::default(),
            writes: Latest::default(),
            image_cache: None,
            waker: None,
            favicons: HashMap::new(),
            requested_favicons: HashSet::new(),
            cards: HashMap::new(),
            requested_cards: HashSet::new(),
            prefs: Arc::new(Mutex::new(prefs)),
            client: Client::new().map_err(|error| error.to_string()),
            now_secs: now_secs(),
        }
    })
    .on_ready(move |_| {
        handle.update(|state, tx| {
            tx.instant();
            state.load_feed(Feed::Top, false);
        })
    })
    .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_vibrant_color_ignoring_black_white_background() {
        let px = Pixels::from_rgba(
            2,
            2,
            vec![
                0, 0, 0, 255,
                255, 255, 255, 255,
                255, 110, 60, 255,
                250, 100, 50, 255,
            ],
        );
        let vibrant = sample_dominant_color(&px).unwrap();
        assert!(vibrant.r > vibrant.b * 2.0);
        let p = Palette::for_settings(true, &Settings::default());
        assert_eq!(p.hash_color("alice"), p.hash_color("alice"));
        let mono = Palette::for_preset(true, ThemePreset::Monochrome, false, false);
        assert_eq!(mono.hash_color("alice"), mono.hash_color("bob"));
        assert!(!mono.shadows);
        assert_eq!(ThemePreset::ALL.len(), 15);
        let def = Settings::default();
        assert_eq!(def.appearance, AppearanceMode::System);
        assert!(def.show_thumbnails);
        assert!(def.floating_shadows);
        assert!(def.color_from_images);
        assert_eq!(def.theme, ThemePreset::Monochrome);
    }

    #[test]
    fn rejects_low_quality_thumbnails() {
        let tiny = Pixels::from_rgba(32, 32, vec![255; 32 * 32 * 4]);
        let banner = Pixels::from_rgba(800, 100, vec![255; 800 * 100 * 4]);
        let good = Pixels::from_rgba(480, 270, vec![255; 480 * 270 * 4]);
        assert!(!is_good_thumbnail(&tiny));
        assert!(!is_good_thumbnail(&banner));
        assert!(is_good_thumbnail(&good));
    }

    #[test]
    fn filters_jobs_and_muted_terms() {
        let job = Item {
            id: 1,
            kind: "job".to_owned(),
            title: "Acme is hiring".to_owned(),
            by: "acme".to_owned(),
            url: Some("https://acme.example/jobs".to_owned()),
            text: None,
            score: 1,
            descendants: 0,
            time: None,
            kids: Vec::new(),
            deleted: false,
            dead: false,
        };
        let story = Item {
            id: 2,
            kind: "story".to_owned(),
            title: "New Crypto Wallet Guide".to_owned(),
            by: "bob".to_owned(),
            url: Some("https://blog.example.org/post".to_owned()),
            text: None,
            score: 42,
            descendants: 5,
            time: None,
            kids: Vec::new(),
            deleted: false,
            dead: false,
        };
        assert!(!story_visible(&job, &Mode::Feed(Feed::Top), true, ""));
        assert!(story_visible(&job, &Mode::Feed(Feed::Jobs), true, ""));
        assert!(story_visible(&job, &Mode::Feed(Feed::Top), false, ""));
        assert!(!story_visible(&story, &Mode::Feed(Feed::Top), false, "crypto, pdf"));
        assert!(!story_visible(&story, &Mode::Feed(Feed::Top), false, "example.org"));
        let mut body_story = story.clone();
        body_story.text = Some("A detailed discussion of database systems".to_owned());
        assert!(!story_visible(&body_story, &Mode::Feed(Feed::Top), false, "database"));
        assert!(story_visible(&story, &Mode::Feed(Feed::Top), false, "rust"));
    }

    #[test]
    fn exports_bookmarks_json() {
        assert_eq!(bookmarks_export_json(&[10, 42]), "[10,42]");
        assert_eq!(bookmarks_export_json(&[]), "[]");
    }
}
