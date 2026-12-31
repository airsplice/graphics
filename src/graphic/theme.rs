//! Themes for the samples: the colors and type every sample is built from,
//! by role, so any set of samples can be had in any theme. A theme is a
//! package and not a change of color: its panels have a top and a bottom
//! (they are never flat), an edge of light and a shadow of their own, its
//! key runs between two colors of one hue, and it says how heavy its
//! headlines are, how widely its small labels are spaced and how round its
//! corners are. Every one is a dominant neutral (near black or near
//! white, never pure), one saturated color for keys, and one highlight for
//! the thing to look at.

use super::Color;

const fn c(hex: u32) -> Color {
    Color { r: (hex >> 24) as u8, g: (hex >> 16) as u8, b: (hex >> 8) as u8, a: hex as u8 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    /// Full-screen backdrops: a gradient from one to the other at `angle`.
    pub back_from: Color,
    pub back_to: Color,
    pub back_angle: f32,
    /// Straps, cards and bars run from `panel_top` at their top edge to
    /// `panel` at their bottom: a few percent lighter above, as if lit.
    pub panel_top: Color,
    pub panel: Color,
    /// A thin line of light along a panel's top edge, with its alpha.
    pub edge: Color,
    /// Main text, on panels and backdrops.
    pub text: Color,
    /// Second lines and labels.
    pub soft: Color,
    /// Keys, tabs and bars that stand out: from `accent` to `accent_to`,
    /// one hue.
    pub accent: Color,
    pub accent_to: Color,
    /// Text on the accent.
    pub on_accent: Color,
    /// A second accent: scores, times, the thing to look at. Readable as
    /// text on panels and backdrops.
    pub highlight: Color,
    /// Text on the highlight.
    pub on_highlight: Color,
    /// The shadow under panels, with its alpha.
    pub shadow: Color,
    /// The headline face: names, titles, numerals.
    pub display: &'static str,
    /// Headlines' weight, 100 to 900.
    pub display_weight: u16,
    /// The face for second lines, labels and running text.
    pub text_font: &'static str,
    /// The face for sets that are set in a serif: worship, and titles at
    /// conferences and in podcasts.
    pub serif: &'static str,
    /// Small capital labels' letter spacing, in thousandths of an em.
    pub label_tracking: f32,
    /// Corner radius, in pixels on a 1080-line canvas.
    pub radius: f32,
}

impl Theme {
    /// Every color of the theme: what a sample may be painted in.
    pub fn colors(&self) -> [Color; 13] {
        [self.back_from, self.back_to, self.panel_top, self.panel, self.edge, self.text, self.soft, self.accent, self.accent_to, self.on_accent, self.highlight, self.on_highlight, self.shadow]
    }

    /// Whether its panels are dark with light text on them.
    pub fn is_dark(&self) -> bool {
        contrast(self.panel, Color::WHITE) > contrast(self.panel, Color::BLACK)
    }
}

pub const THEMES: [Theme; 10] = [
    // Network navy: deep blue panels, an electric blue key and amber for the thing to look at.
    Theme {
        name: "Midnight",
        back_from: c(0x070b1aff),
        back_to: c(0x14224cff),
        back_angle: 120.0,
        panel_top: c(0x1b2747ff),
        panel: c(0x0d1428ff),
        edge: c(0xffffff38),
        text: c(0xf4f7ffff),
        soft: c(0xa9b6d6ff),
        accent: c(0x2a62f5ff),
        accent_to: c(0x1c4fd8ff),
        on_accent: c(0xffffffff),
        highlight: c(0xffc233ff),
        on_highlight: c(0x161000ff),
        shadow: c(0x00000073),
        display: "Barlow Condensed",
        display_weight: 700,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 100.0,
        radius: 8.0,
    },
    // Morning show: near-white panels with ink text, a strong blue key and a red highlight.
    Theme {
        name: "Daylight",
        back_from: c(0xf3f6faff),
        back_to: c(0xdce5f0ff),
        back_angle: 90.0,
        panel_top: c(0xfcfdfeff),
        panel: c(0xedf1f6ff),
        edge: c(0xffffffff),
        text: c(0x0e1726ff),
        soft: c(0x44536aff),
        accent: c(0x0b5bd3ff),
        accent_to: c(0x0847a8ff),
        on_accent: c(0xffffffff),
        highlight: c(0xb81a26ff),
        on_highlight: c(0xffffffff),
        shadow: c(0x0a163052),
        display: "Barlow Condensed",
        display_weight: 700,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 90.0,
        radius: 6.0,
    },
    // Late night: black-violet panels with hard corners, magenta keys and cyan highlights, set heavy and wide.
    Theme {
        name: "Neon",
        back_from: c(0x05040cff),
        back_to: c(0x170a30ff),
        back_angle: 160.0,
        panel_top: c(0x191330ff),
        panel: c(0x0a0817ff),
        edge: c(0xff2bd670),
        text: c(0xffffffff),
        soft: c(0xb8b2daff),
        accent: c(0xff2bd6ff),
        accent_to: c(0xe01fc0ff),
        on_accent: c(0x0b0416ff),
        highlight: c(0x27f2ffff),
        on_highlight: c(0x04121aff),
        shadow: c(0x00000080),
        display: "Barlow Condensed",
        display_weight: 800,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 140.0,
        radius: 0.0,
    },
    // Black and white: charcoal panels, grey keys under white, square corners and widely spaced labels.
    Theme {
        name: "Mono",
        back_from: c(0x0b0b0cff),
        back_to: c(0x242426ff),
        back_angle: 90.0,
        panel_top: c(0x222225ff),
        panel: c(0x111113ff),
        edge: c(0xffffff30),
        text: c(0xffffffff),
        soft: c(0xb8b8bcff),
        accent: c(0xa0a0a6ff),
        accent_to: c(0x8a8a90ff),
        on_accent: c(0x0b0b0cff),
        highlight: c(0xffffffff),
        on_highlight: c(0x0b0b0cff),
        shadow: c(0x00000080),
        display: "Barlow Condensed",
        display_weight: 600,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 160.0,
        radius: 0.0,
    },
    // Warm evening: plum panels, an orange key and soft gold, round and heavy.
    Theme {
        name: "Sunset",
        back_from: c(0x240b2eff),
        back_to: c(0x8c2a3aff),
        back_angle: 120.0,
        panel_top: c(0x3d1839ff),
        panel: c(0x220c26ff),
        edge: c(0xffd16640),
        text: c(0xfff5ecff),
        soft: c(0xe9c2b4ff),
        accent: c(0xff7a2fff),
        accent_to: c(0xf0601cff),
        on_accent: c(0x1e0a14ff),
        highlight: c(0xffd166ff),
        on_highlight: c(0x2a1030ff),
        shadow: c(0x14041a80),
        display: "Barlow Condensed",
        display_weight: 800,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 80.0,
        radius: 16.0,
    },
    // Pitch green: dark green panels, a bright grass key and a gold highlight.
    Theme {
        name: "Forest",
        back_from: c(0x08170fff),
        back_to: c(0x17402cff),
        back_angle: 135.0,
        panel_top: c(0x163726ff),
        panel: c(0x0b1d14ff),
        edge: c(0xffffff2e),
        text: c(0xf1f7f1ff),
        soft: c(0xb4cdbcff),
        accent: c(0x7ed957ff),
        accent_to: c(0x63c73eff),
        on_accent: c(0x08170fff),
        highlight: c(0xf2c14eff),
        on_highlight: c(0x1a1405ff),
        shadow: c(0x00000073),
        display: "Barlow Condensed",
        display_weight: 700,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 100.0,
        radius: 10.0,
    },
    // Deep water: blue-black panels, a clear cyan key and a yellow highlight, lighter in weight.
    Theme {
        name: "Ocean",
        back_from: c(0x03182eff),
        back_to: c(0x0a4a72ff),
        back_angle: 100.0,
        panel_top: c(0x0c3657ff),
        panel: c(0x051c33ff),
        edge: c(0xafd3ec40),
        text: c(0xffffffff),
        soft: c(0xafd3ecff),
        accent: c(0x22c1eeff),
        accent_to: c(0x12a6d8ff),
        on_accent: c(0x03182eff),
        highlight: c(0xffd84dff),
        on_highlight: c(0x1e1600ff),
        shadow: c(0x00081473),
        display: "Barlow Condensed",
        display_weight: 600,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 120.0,
        radius: 8.0,
    },
    // Hard news: graphite panels, a red key and yellow for what is urgent, heavy with tight corners.
    Theme {
        name: "Crimson",
        back_from: c(0x121418ff),
        back_to: c(0x2b2f36ff),
        back_angle: 90.0,
        panel_top: c(0x25282eff),
        panel: c(0x14161aff),
        edge: c(0xffffff30),
        text: c(0xffffffff),
        soft: c(0xc4c9d2ff),
        accent: c(0xd81f33ff),
        accent_to: c(0xb01226ff),
        on_accent: c(0xffffffff),
        highlight: c(0xffd23fff),
        on_highlight: c(0x1a1300ff),
        shadow: c(0x00000080),
        display: "Barlow Condensed",
        display_weight: 800,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 110.0,
        radius: 2.0,
    },
    // Awards night: near-black panels, bronze keys under bright gold, with wide small capitals.
    Theme {
        name: "Gold",
        back_from: c(0x0b0a08ff),
        back_to: c(0x2a2314ff),
        back_angle: 135.0,
        panel_top: c(0x211c12ff),
        panel: c(0x100e0aff),
        edge: c(0xf3d27a4d),
        text: c(0xf7f1e3ff),
        soft: c(0xc9bd9cff),
        accent: c(0x86630fff),
        accent_to: c(0x6b4e0bff),
        on_accent: c(0xf7f1e3ff),
        highlight: c(0xf3d27aff),
        on_highlight: c(0x14100aff),
        shadow: c(0x00000080),
        display: "Barlow Condensed",
        display_weight: 600,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 180.0,
        radius: 4.0,
    },
    // Soft daytime: white panels with plum text, a violet key and a berry highlight, very round.
    Theme {
        name: "Pastel",
        back_from: c(0xfce8f0ff),
        back_to: c(0xe4e0faff),
        back_angle: 135.0,
        panel_top: c(0xfffcfeff),
        panel: c(0xf5f0fbff),
        edge: c(0xffffffff),
        text: c(0x2f2540ff),
        soft: c(0x5f5378ff),
        accent: c(0x7b4fc9ff),
        accent_to: c(0x6a3fb8ff),
        on_accent: c(0xffffffff),
        highlight: c(0xa8285cff),
        on_highlight: c(0xffffffff),
        shadow: c(0x3a2e4d4d),
        display: "Barlow Condensed",
        display_weight: 700,
        text_font: "Barlow",
        serif: "Spectral",
        label_tracking: 70.0,
        radius: 20.0,
    },
];

/// How much brighter one color is than another, as WCAG measures it: 1
/// (the same) to 21 (black and white). Alpha is ignored.
pub fn contrast(a: Color, b: Color) -> f32 {
    fn lum(c: Color) -> f32 {
        let ch = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.039_28 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The least contrast text to be read has with what is behind it.
pub const READABLE: f32 = 4.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_readable() {
        for t in THEMES {
            // Text, second lines and the highlight on both ends of a panel
            // and of the backdrop.
            for (what, on) in [("panel top", t.panel_top), ("panel", t.panel), ("backdrop start", t.back_from), ("backdrop end", t.back_to)] {
                for (ink, color) in [("text", t.text), ("second lines", t.soft), ("the highlight", t.highlight)] {
                    assert!(contrast(color, on) >= READABLE, "{}: {ink} on {what}: {}", t.name, contrast(color, on));
                }
            }
            for on in [t.accent, t.accent_to] {
                assert!(contrast(t.on_accent, on) >= READABLE, "{}: text on the accent: {}", t.name, contrast(t.on_accent, on));
            }
            assert!(contrast(t.on_highlight, t.highlight) >= READABLE, "{}: text on the highlight: {}", t.name, contrast(t.on_highlight, t.highlight));
        }
        assert!((contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        let names: std::collections::BTreeSet<_> = THEMES.iter().map(|t| t.name).collect();
        assert_eq!(names.len(), THEMES.len(), "names are unique");
    }

    /// A theme is a neutral, a key and a highlight: its neutrals are near
    /// black or near white and never pure, its panels are lit from above
    /// by a little, and its key stays in one hue.
    #[test]
    fn every_theme_is_a_designed_package() {
        let sat = |c: Color| {
            let (max, min) = (c.r.max(c.g).max(c.b) as f32, c.r.min(c.g).min(c.b) as f32);
            if max == 0.0 { 0.0 } else { (max - min) / max }
        };
        let hue = |c: Color| {
            let (r, g, b) = (c.r as f32, c.g as f32, c.b as f32);
            let (max, min) = (r.max(g).max(b), r.min(g).min(b));
            if max == min {
                return 0.0;
            }
            let h = if max == r { (g - b) / (max - min) } else if max == g { 2.0 + (b - r) / (max - min) } else { 4.0 + (r - g) / (max - min) };
            (h * 60.0).rem_euclid(360.0)
        };
        for t in THEMES {
            for neutral in [t.panel, t.panel_top, t.back_from, t.back_to] {
                assert!(neutral != Color::BLACK && neutral != Color::WHITE, "{}: neutrals are near black or near white, never pure", t.name);
            }
            assert_ne!(t.panel, t.panel_top, "{}: panels are not flat", t.name);
            let lift = contrast(t.panel_top, t.panel);
            assert!(lift > 1.02 && lift < 1.6, "{}: a panel is a little lighter at its top: {lift}", t.name);
            if sat(t.accent) > 0.2 {
                let apart = (hue(t.accent) - hue(t.accent_to)).abs();
                assert!(apart.min(360.0 - apart) <= 20.0, "{}: the key stays in one hue: {apart}", t.name);
            }
            assert!(t.shadow.a >= 64 && t.shadow.a <= 140 && t.edge.a > 0, "{}: a soft shadow and an edge", t.name);
            assert!((60.0..=200.0).contains(&t.label_tracking) && (500..=800).contains(&t.display_weight), "{}", t.name);
            for family in [t.display, t.text_font, t.serif] {
                assert!(crate::render::fonts::FAMILIES.contains(&family), "{}: {family} is carried by the app", t.name);
            }
        }
    }
}
