//! Picking a color: hue, saturation and value as the picker shows them,
//! changed by dragging its square and sliders. What is dragged shows at
//! once on the canvas and is kept, as one step to undo, when let go.

use crate::graphic::{Color, TextStyle};

use super::*;

/// What part of the picker is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Saturation across, value down.
    Square,
    Hue,
    Alpha,
}

/// A color as hue (0 to 360), saturation and value (0 to 1), and alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub a: f32,
}

impl Hsv {
    pub fn of(c: Color) -> Self {
        let (r, g, b) = (c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        Hsv { h, s: if max == 0.0 { 0.0 } else { d / max }, v: max, a: c.a as f32 / 255.0 }
    }

    pub fn color(self) -> Color {
        let (h, s, v) = (self.h.rem_euclid(360.0), self.s.clamp(0.0, 1.0), self.v.clamp(0.0, 1.0));
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match (h / 60.0) as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Color { r: to(r), g: to(g), b: to(b), a: (self.a.clamp(0.0, 1.0) * 255.0).round() as u8 }
    }
}

impl Studio {
    /// The color `hue` as the picker shows it: as it is being dragged, else
    /// as the layer has it, keeping the hue last picked for a grey.
    pub(in crate::ui) fn hsv(&self, hue: Hue) -> Option<Hsv> {
        let c = match &self.preview {
            Some((Field::Color(h), text)) if *h == hue => Color::parse(text),
            _ => None,
        }
        .or_else(|| self.color(hue))?;
        let mut hsv = Hsv::of(c);
        if (hsv.s == 0.0 || hsv.v == 0.0)
            && let Some(h) = self.hues.get(&hue)
        {
            hsv.h = *h;
        }
        Some(hsv)
    }

    /// A press or drag on part of the picker, at `(x, y)` across and down
    /// it (0 to 1).
    pub(in crate::ui) fn pick_color(&mut self, hue: Hue, part: Part, (x, y): (f32, f32), cx: &mut Context<Self>) {
        let Some(mut hsv) = self.hsv(hue) else { return };
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        match part {
            Part::Square => {
                hsv.s = x;
                hsv.v = 1.0 - y;
            }
            Part::Hue => hsv.h = x * 360.0,
            Part::Alpha => hsv.a = x,
        }
        self.hues.insert(hue, hsv.h);
        self.picking = Some((hue, part));
        self.preview = Some((Field::Color(hue), hsv.color().hex()));
        self.design_stale = true;
        cx.notify();
    }

    /// Let go of the picker: the color is kept.
    pub(in crate::ui) fn pick_color_end(&mut self, cx: &mut Context<Self>) {
        let Some((hue, _)) = self.picking.take() else { return };
        if let Some((f, text)) = self.preview.take().filter(|(f, _)| *f == Field::Color(hue))
            && let Err(e) = self.apply_field(f, &text, cx)
        {
            self.set_notice(e, true);
        }
        self.design_stale = true;
        cx.notify();
    }

    /// Set color `hue` at once, as a swatch does.
    pub(in crate::ui) fn set_color_now(&mut self, hue: Hue, c: Color, cx: &mut Context<Self>) {
        if let Err(e) = self.apply_field(Field::Color(hue), &c.hex(), cx) {
            self.set_notice(e, true);
        }
        cx.notify();
    }

    /// The colors the project uses, most used first: for swatches.
    pub(in crate::ui) fn project_colors(&self) -> Vec<Color> {
        use crate::graphic::{LayerKind, Paint};
        let mut counts: Vec<(Color, usize)> = Vec::new();
        let mut add = |c: Color| match counts.iter_mut().find(|(o, _)| *o == c) {
            Some((_, n)) => *n += 1,
            None => counts.push((c, 1)),
        };
        for t in &self.show.project.templates {
            for l in &t.layers {
                match &l.kind {
                    LayerKind::Text { style: TextStyle { fill: Paint::Solid(c), .. }, .. } | LayerKind::Ticker { style: TextStyle { fill: Paint::Solid(c), .. }, .. } | LayerKind::Clock { style: TextStyle { fill: Paint::Solid(c), .. }, .. } => add(*c),
                    LayerKind::Text { style: TextStyle { fill: Paint::Gradient { from, to, .. }, .. }, .. } | LayerKind::Ticker { style: TextStyle { fill: Paint::Gradient { from, to, .. }, .. }, .. } | LayerKind::Clock { style: TextStyle { fill: Paint::Gradient { from, to, .. }, .. }, .. } => {
                        add(*from);
                        add(*to);
                    }
                    LayerKind::Shape { fill: Paint::Solid(c), .. } => add(*c),
                    LayerKind::Shape { fill: Paint::Gradient { from, to, .. }, .. } => {
                        add(*from);
                        add(*to);
                    }
                    LayerKind::Image { .. } => {}
                }
            }
        }
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        counts.into_iter().map(|(c, _)| c).take(16).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_go_to_hsv_and_back() {
        for hex in ["#ff0000", "#00ff00", "#0000ff", "#2ed3c2", "#808080", "#000000", "#ffffff", "#d4af37cc"] {
            let c = Color::parse(hex).unwrap();
            assert_eq!(Hsv::of(c).color(), c, "{hex}");
        }
        let red = Hsv::of(Color::parse("#ff0000").unwrap());
        assert_eq!((red.h, red.s, red.v), (0.0, 1.0, 1.0));
    }
}
