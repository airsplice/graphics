//! Themes for the samples: the colors and type every sample is built from,
//! by role, so any set of samples can be had in any theme.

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
    /// Straps, cards and bars.
    pub panel: Color,
    /// Main text, on panels and backdrops.
    pub text: Color,
    /// Second lines and labels.
    pub soft: Color,
    /// Lines, badges and bars that stand out.
    pub accent: Color,
    /// Text on the accent.
    pub on_accent: Color,
    /// A second accent: scores, times, the thing to look at.
    pub highlight: Color,
    /// A font family; empty for the system's sans serif.
    pub font: &'static str,
    /// Titles' weight, 100 to 900.
    pub title_weight: u16,
    /// Corner radius, in pixels on a 1080-line canvas.
    pub radius: f32,
}

pub const THEMES: [Theme; 10] = [
    Theme {
        name: "Midnight",
        back_from: c(0x141024ff),
        back_to: c(0x3a1f6bff),
        back_angle: 135.0,
        panel: c(0x1c1633e8),
        text: c(0xffffffff),
        soft: c(0xcfc8e8ff),
        accent: c(0x2ed3c2ff),
        on_accent: c(0x141024ff),
        highlight: c(0xffc457ff),
        font: "",
        title_weight: 800,
        radius: 14.0,
    },
    Theme {
        name: "Daylight",
        back_from: c(0xf4f7fbff),
        back_to: c(0xdde7f3ff),
        back_angle: 90.0,
        panel: c(0xffffffeb),
        text: c(0x15202eff),
        soft: c(0x4a5a6eff),
        accent: c(0x1f6feaff),
        on_accent: c(0xffffffff),
        highlight: c(0xd9480fff),
        font: "",
        title_weight: 700,
        radius: 10.0,
    },
    Theme {
        name: "Neon",
        back_from: c(0x07060dff),
        back_to: c(0x1a0b2eff),
        back_angle: 160.0,
        panel: c(0x0b0a14e6),
        text: c(0xffffffff),
        soft: c(0xb9b4d6ff),
        accent: c(0xff2bd6ff),
        on_accent: c(0x07060dff),
        highlight: c(0x27f2ffff),
        font: "",
        title_weight: 900,
        radius: 4.0,
    },
    Theme {
        name: "Mono",
        back_from: c(0x0d0d0dff),
        back_to: c(0x2a2a2aff),
        back_angle: 90.0,
        panel: c(0x111111eb),
        text: c(0xffffffff),
        soft: c(0xb3b3b3ff),
        accent: c(0xffffffff),
        on_accent: c(0x111111ff),
        highlight: c(0xe0e0e0ff),
        font: "",
        title_weight: 700,
        radius: 0.0,
    },
    Theme {
        name: "Sunset",
        back_from: c(0x2b0f3aff),
        back_to: c(0xa8323eff),
        back_angle: 120.0,
        panel: c(0x2a1030e6),
        text: c(0xfff6efff),
        soft: c(0xffd4c2ff),
        accent: c(0xff8a3dff),
        on_accent: c(0x2a1030ff),
        highlight: c(0xffd166ff),
        font: "",
        title_weight: 800,
        radius: 18.0,
    },
    Theme {
        name: "Forest",
        back_from: c(0x0d1f17ff),
        back_to: c(0x1f4d36ff),
        back_angle: 135.0,
        panel: c(0x10241be8),
        text: c(0xf2f7f2ff),
        soft: c(0xbfd6c6ff),
        accent: c(0x7ed957ff),
        on_accent: c(0x0d1f17ff),
        highlight: c(0xf2c14eff),
        font: "",
        title_weight: 700,
        radius: 12.0,
    },
    Theme {
        name: "Ocean",
        back_from: c(0x041b33ff),
        back_to: c(0x0b4f7aff),
        back_angle: 100.0,
        panel: c(0x06223de8),
        text: c(0xffffffff),
        soft: c(0xb5d7efff),
        accent: c(0x2bc4f0ff),
        on_accent: c(0x041b33ff),
        highlight: c(0xffffffff),
        font: "",
        title_weight: 700,
        radius: 8.0,
    },
    Theme {
        name: "Crimson",
        back_from: c(0x16181cff),
        back_to: c(0x30343bff),
        back_angle: 90.0,
        panel: c(0x1b1d22eb),
        text: c(0xffffffff),
        soft: c(0xc7cbd3ff),
        accent: c(0xd62839ff),
        on_accent: c(0xffffffff),
        highlight: c(0xffd23fff),
        font: "",
        title_weight: 800,
        radius: 2.0,
    },
    Theme {
        name: "Gold",
        back_from: c(0x0c0b09ff),
        back_to: c(0x2b2416ff),
        back_angle: 135.0,
        panel: c(0x12100ceb),
        text: c(0xf7f1e3ff),
        soft: c(0xcbbf9eff),
        accent: c(0xd4af37ff),
        on_accent: c(0x12100cff),
        highlight: c(0xf3d27aff),
        font: "Georgia",
        title_weight: 700,
        radius: 6.0,
    },
    Theme {
        name: "Pastel",
        back_from: c(0xfde7efff),
        back_to: c(0xe5e1fbff),
        back_angle: 135.0,
        panel: c(0xfffcfdeb),
        text: c(0x3a2e4dff),
        soft: c(0x6f6385ff),
        accent: c(0x8a5fd1ff),
        on_accent: c(0xffffffff),
        highlight: c(0xc94379ff),
        font: "",
        title_weight: 700,
        radius: 22.0,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_readable() {
        for t in THEMES {
            // Text on panels and on both ends of the backdrop.
            for (what, on) in [("panel", t.panel), ("backdrop start", t.back_from), ("backdrop end", t.back_to)] {
                assert!(contrast(t.text, on) >= 4.5, "{}: text on {what}: {}", t.name, contrast(t.text, on));
            }
            assert!(contrast(t.soft, t.panel) >= 3.0, "{}: second lines: {}", t.name, contrast(t.soft, t.panel));
            assert!(contrast(t.on_accent, t.accent) >= 3.0, "{}: text on the accent: {}", t.name, contrast(t.on_accent, t.accent));
            assert!(contrast(t.highlight, t.panel) >= 3.0, "{}: highlight on panels: {}", t.name, contrast(t.highlight, t.panel));
        }
        assert!((contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        let names: std::collections::BTreeSet<_> = THEMES.iter().map(|t| t.name).collect();
        assert_eq!(names.len(), THEMES.len(), "names are unique");
    }
}
