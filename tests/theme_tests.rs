use hk::state::CardMeta;
use hk::theme::{
    AppearanceMode, FontScale, Palette, RecStrategy, RecStrictness, Settings, ThemePreset,
    dominant_color_from_rgba, is_good_thumbnail, sample_dominant_color,
};
use rune::Pixels;
use rune::color::Color;

#[test]
fn all_themes_render_valid_light_and_dark_palettes() {
    assert_eq!(ThemePreset::ALL.len(), 15);
    for preset in ThemePreset::ALL {
        assert!(!preset.label().is_empty());
        assert!(!preset.subtitle().is_empty());
        for dark in [true, false] {
            let p = Palette::for_preset(dark, preset, true, true);
            assert_ne!(
                (p.canvas.r, p.canvas.g, p.canvas.b),
                (p.text.r, p.text.g, p.text.b),
                "canvas and text must differ for {:?} (dark={dark})",
                preset
            );
        }
    }
}

#[test]
fn secondary_text_and_accents_meet_contrast_floor_on_every_theme() {
    fn luminance(c: Color) -> f32 {
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }
    fn ratio(a: Color, b: Color) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }
    for preset in ThemePreset::ALL {
        for dark in [true, false] {
            let p = Palette::for_preset(dark, preset, true, true);
            for bg in [p.canvas, p.surface1, p.surface2, p.surface3] {
                assert!(
                    ratio(p.muted, bg) >= 4.4,
                    "muted contrast {:?} dark={dark}",
                    preset
                );
                assert!(
                    ratio(p.subtle, bg) >= 4.4,
                    "subtle contrast {:?} dark={dark}",
                    preset
                );
                assert!(
                    ratio(p.accent, bg) >= 4.4,
                    "accent contrast {:?} dark={dark}",
                    preset
                );
            }
            assert!(
                ratio(p.accent, p.accent_bg) >= 4.4,
                "accent on accent_bg {:?} dark={dark}",
                preset
            );
        }
    }
}

#[test]
fn appearance_and_font_scale_behave_as_expected() {
    assert!(AppearanceMode::System.is_dark(true));
    assert!(!AppearanceMode::System.is_dark(false));
    assert!(AppearanceMode::Dark.is_dark(false));
    assert!(!AppearanceMode::Light.is_dark(true));

    assert!(FontScale::Small.delta() < FontScale::Normal.delta());
    assert!(FontScale::Normal.delta() < FontScale::Large.delta());
}

#[test]
fn settings_defaults_and_serde_round_trip() {
    let def = Settings::default();
    assert_eq!(def.appearance, AppearanceMode::System);
    assert_eq!(def.theme, ThemePreset::Monochrome);
    assert!(def.show_thumbnails);
    assert!(def.floating_shadows);
    assert!(def.color_from_images);

    let json = serde_json::to_string(&def).unwrap();
    let decoded: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, def);

    let partial: Settings = serde_json::from_str(r#"{"theme":"Nord","hide_jobs":true}"#).unwrap();
    assert_eq!(partial.theme, ThemePreset::Nord);
    assert!(partial.hide_jobs);
    assert!(partial.show_thumbnails);
    assert!(partial.recommendations_enabled);
    assert_eq!(partial.rec_strategy, RecStrategy::Balanced);
    assert_eq!(partial.rec_strictness, RecStrictness::Balanced);
    assert!(partial.rec_use_reads);
    assert!(partial.rec_use_content);
    assert!(partial.rec_diversify);
    assert_eq!(partial.rec_window_days, 45);
}

#[test]
fn palette_mixing_and_role_colors() {
    let p = Palette::for_settings(true, &Settings::default());
    let mono = Palette::for_preset(true, ThemePreset::Monochrome, false, false);
    assert_eq!(mono.hash_color("alice"), mono.hash_color("bob"));
    assert!(!mono.shadows);

    let a = Color {
        r: 0.1,
        g: 0.2,
        b: 0.3,
        a: 1.0,
    };
    let b = Color {
        r: 0.8,
        g: 0.6,
        b: 0.4,
        a: 1.0,
    };
    let m0 = p.mix(a, b, -1.0);
    let m1 = p.mix(a, b, 2.0);
    assert!((m0.r - a.r).abs() < 1e-4);
    assert!((m1.r - b.r).abs() < 1e-4);

    let custom = Settings {
        theme: ThemePreset::Catppuccin,
        post_color: Some(2),
        comment_color: 4,
        reply_color: 1,
        ..Settings::default()
    };
    let cp = Palette::for_settings(true, &custom);
    assert_eq!(cp.post_color("example.com", None), cp.ramps[2]);
    assert_eq!(cp.comment_role_color(0), cp.ramps[4]);
    assert_eq!(cp.comment_role_color(1), cp.ramps[1]);
    assert_eq!(cp.op_color(), cp.ramps[5]);
}

#[test]
fn dominant_color_and_thumbnail_quality_checks() {
    let px = Pixels::from_rgba(
        2,
        2,
        vec![
            0, 0, 0, 255, 255, 255, 255, 255, 255, 110, 60, 255, 250, 100, 50, 255,
        ],
    );
    let vibrant = sample_dominant_color(&px).unwrap();
    assert!(vibrant.r > vibrant.b * 2.0);
    assert!(dominant_color_from_rgba(0, 0, &[]).is_none());

    let card = CardMeta {
        image: None,
        accent: Some(vibrant),
        accent_sampled: true,
        summary: None,
        summary_source: None,
        body: None,
        fetch_failed: false,
        done: true,
    };
    let p = Palette::for_preset(true, ThemePreset::TokyoNight, true, true);
    let derived = p.post_color("example.com", Some(&card));
    assert!(derived.r > 0.0 && derived.a == 1.0);

    let tiny = Pixels::from_rgba(32, 32, vec![255; 32 * 32 * 4]);
    let banner = Pixels::from_rgba(800, 100, vec![255; 800 * 100 * 4]);
    let good = Pixels::from_rgba(480, 270, vec![255; 480 * 270 * 4]);
    assert!(!is_good_thumbnail(&tiny));
    assert!(!is_good_thumbnail(&banner));
    assert!(is_good_thumbnail(&good));
}
