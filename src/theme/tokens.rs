use rune::Cycle;
use rune::tok::TextStyle;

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
