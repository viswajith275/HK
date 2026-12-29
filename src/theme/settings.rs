use serde::{Deserialize, Serialize};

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
        Self::Catppuccin,
        Self::HackerNews,
        Self::YouTube,
        Self::GitHub,
        Self::Gruvbox,
        Self::Solarized,
        Self::Everforest,
        Self::Nord,
        Self::TokyoNight,
        Self::RosePine,
        Self::Material,
        Self::Monochrome,
        Self::Paper,
        Self::Ink,
        Self::Sage,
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
