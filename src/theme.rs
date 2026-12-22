use crate::state::CardMeta;
use rune::color::{self, Color};
use rune::{Cycle, Pixels};
use rune::tok::TextStyle;
use serde::{Deserialize, Serialize};

pub const TYPE_BRAND: TextStyle = TextStyle::new(15.5, 800.0).tracking(0.3);
pub const TYPE_TITLE: TextStyle = TextStyle::new(19.0, 700.0).lh(25.0).tracking(-0.3);
pub const TYPE_TITLE_COMPACT: TextStyle = TextStyle::new(16.5, 700.0).lh(21.5).tracking(-0.2);
pub const TYPE_SECTION: TextStyle = TextStyle::new(10.5, 600.0).tracking(0.8);
pub const TYPE_HEADING: TextStyle = TextStyle::new(15.0, 700.0).lh(20.0).tracking(-0.2);
pub const TYPE_BODY: TextStyle = TextStyle::new(13.5, 400.0).lh(21.5);
pub const TYPE_LABEL: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
pub const TYPE_META: TextStyle = TextStyle::new(11.5, 400.0).lh(15.0).features("'tnum' 1");

pub const SKELETON_STOPS: &[(f32, f32)] = &[(0.0, 0.35), (0.5, 0.80), (1.0, 0.35)];
pub const SPINNER_STOPS: &[(f32, f32)] = &[(0.0, 1.0), (0.5, 0.25), (1.0, 0.12)];

pub const fn skeleton_cycle(phase: f32) -> Cycle {
    Cycle {
        period: 1.4,
        phase,
        stops: SKELETON_STOPS,
        still: 0.55,
        fps: 18.0,
    }
}

pub const fn spinner_cycle(phase: f32) -> Cycle {
    Cycle {
        period: 0.9,
        phase,
        stops: SPINNER_STOPS,
        still: 0.6,
        fps: 24.0,
    }
}

pub const SPINNER_DOT_POSITIONS: &[(f32, f32, f32)] = &[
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
pub enum AppearanceMode {
    #[default]
    System,
    Dark,
    Light,
}

impl AppearanceMode {
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Dark => true,
            Self::Light => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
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
    pub const ALL: [Self; 15] = [
        Self::Catppuccin, Self::HackerNews, Self::YouTube, Self::GitHub,
        Self::Gruvbox, Self::Solarized, Self::Everforest, Self::Nord,
        Self::TokyoNight, Self::RosePine, Self::Material, Self::Monochrome,
        Self::Paper, Self::Ink, Self::Sage,
    ];

    pub fn label(self) -> &'static str {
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

    pub fn subtitle(self) -> &'static str {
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
pub enum FontScale {
    Small,
    #[default]
    Normal,
    Large,
}

impl FontScale {
    pub const ALL: [Self; 3] = [Self::Small, Self::Normal, Self::Large];

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Normal => "Normal",
            Self::Large => "Large",
        }
    }

    pub fn delta(self) -> f32 {
        match self {
            Self::Small => -1.5,
            Self::Normal => 0.0,
            Self::Large => 1.5,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecStrategy {
    #[default]
    Balanced,
    InterestMatch,
    FreshAndTop,
    Discovery,
}

impl RecStrategy {
    pub const ALL: [Self; 4] = [
        Self::Balanced,
        Self::InterestMatch,
        Self::FreshAndTop,
        Self::Discovery,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::InterestMatch => "Topic match",
            Self::FreshAndTop => "Fresh & top",
            Self::Discovery => "Discovery",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecStrictness {
    Broad,
    #[default]
    Balanced,
    Strict,
}

impl RecStrictness {
    pub const ALL: [Self; 3] = [Self::Broad, Self::Balanced, Self::Strict];

    pub fn label(self) -> &'static str {
        match self {
            Self::Broad => "Broad",
            Self::Balanced => "Balanced",
            Self::Strict => "Strict",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: AppearanceMode,
    pub theme: ThemePreset,
    pub floating_shadows: bool,
    pub color_from_images: bool,
    pub show_thumbnails: bool,
    pub compact_cards: bool,
    pub font_scale: FontScale,
    pub use_local_model: bool,
    pub local_model: Option<String>,
    pub post_color: Option<usize>,
    pub comment_color: usize,
    pub reply_color: usize,
    pub hide_jobs: bool,
    pub muted_terms: String,
    pub recommendations_enabled: bool,
    pub rec_strategy: RecStrategy,
    pub rec_strictness: RecStrictness,
    pub rec_use_reads: bool,
    pub rec_use_content: bool,
    pub rec_diversify: bool,
    pub rec_window_days: u32,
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
            comment_color: 0,
            reply_color: 7,
            hide_jobs: false,
            muted_terms: String::new(),
            recommendations_enabled: true,
            rec_strategy: RecStrategy::Balanced,
            rec_strictness: RecStrictness::Balanced,
            rec_use_reads: true,
            rec_use_content: true,
            rec_diversify: true,
            rec_window_days: 45,
        }
    }
}

pub struct Palette {
    pub canvas: Color,
    pub surface1: Color,
    pub surface2: Color,
    pub surface3: Color,
    pub text: Color,
    pub muted: Color,
    pub subtle: Color,
    pub accent: Color,
    pub accent_bg: Color,
    pub danger: Color,
    pub transparent: Color,
    pub ramps: [Color; 8],
    pub dark: bool,
    pub preset: ThemePreset,
    pub shadows: bool,
    pub color_from_images: bool,
    pub post_color_idx: Option<usize>,
    pub comment_color_idx: usize,
    pub reply_color_idx: usize,
}

impl Palette {
    pub fn for_preset(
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

    pub fn for_settings(system_dark: bool, s: &Settings) -> Self {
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

    pub fn hover_surface(&self, base: Color, accent: Option<Color>) -> Color {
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

    pub fn press_surface(&self, base: Color, accent: Option<Color>) -> Color {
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

    pub fn comment_role_color(&self, depth: usize) -> Color {
        let idx = if depth == 0 {
            self.comment_color_idx
        } else {
            self.reply_color_idx
        };
        self.ramps[idx % self.ramps.len()]
    }

    pub fn op_color(&self) -> Color {
        if self.preset == ThemePreset::Monochrome {
            return self.text;
        }
        if self.comment_color_idx == 4 || self.reply_color_idx == 4 {
            self.ramps[5]
        } else {
            self.ramps[4]
        }
    }

    pub fn float_shadow(&self, el: rune::El, level: u8, glow: Option<Color>) -> rune::El {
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
                1 => (2.0, 8.0, 0.44, 16.0, 0.28),
                2 => (6.0, 18.0, 0.56, 32.0, 0.34),
                3 => (12.0, 28.0, 0.68, 48.0, 0.42),
                _ => (4.0, 12.0, 0.48, 22.0, 0.28),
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
            .box_shadow(rune::Shadow {
                x: 0.0,
                y: 0.0,
                blur: a_blur,
                spread: 0.0,
                color: self.tint(base, a_a),
                inset: false,
            })
            .box_shadow(rune::Shadow {
                x: 0.0,
                y: k_y,
                blur: k_blur,
                spread: if level >= 2 && self.dark { -1.0 } else { 0.0 },
                color: self.tint(base, k_a),
                inset: false,
            });
        if let Some(g) = glow {
            out = out.box_shadow(rune::Shadow {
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

    pub fn tint(&self, c: Color, alpha: f32) -> Color {
        Color { r: c.r, g: c.g, b: c.b, a: alpha }
    }

    pub fn mix(&self, base: Color, accent: Color, amount: f32) -> Color {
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

    pub fn hash_color(&self, key: &str) -> Color {
        if self.preset == ThemePreset::Monochrome {
            return self.accent;
        }
        let hash = key
            .bytes()
            .fold(2166136261u32, |acc, b| acc.wrapping_mul(16777619) ^ b as u32);
        self.ramps[hash as usize % self.ramps.len()]
    }

    pub fn post_color(&self, domain: &str, meta: Option<&CardMeta>) -> Color {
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

pub fn dominant_color_from_rgba(w: u32, h: u32, data: &[u8]) -> Option<Color> {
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
pub fn sample_dominant_color(px: &Pixels) -> Option<Color> {
    if let Some(opt) = px.with_rgba(dominant_color_from_rgba) {
        return opt;
    }
    let (w, h, rgba) = px.to_rgba()?;
    dominant_color_from_rgba(w, h, &rgba)
}

pub fn is_good_thumbnail(px: &Pixels) -> bool {
    let (w, h) = px.size();
    if w < 200 || h < 120 {
        return false;
    }
    let ratio = w as f32 / h as f32;
    (0.35..=4.0).contains(&ratio)
}
