//! Where layers are on the canvas. A layer is its frame, except text and
//! clocks sized to themselves: they take the box their text needs, pinned
//! where the frame says. Selection, handles, snapping, lining up and the
//! inspector's position and size all work on that box, so what is lined
//! up is the text people see.

use std::collections::HashMap;

use crate::graphic::{Frame, Layer, LayerKind, Project, Sizing, TextStyle, text_box};

use super::*;

/// The text style of a layer that can be sized to its text.
pub(in crate::ui) fn sized_style(l: &Layer) -> Option<&TextStyle> {
    match &l.kind {
        LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } => Some(style),
        _ => None,
    }
}

/// Layer `l`, whose box was `from`, given box `to`: moved, or resized.
/// Text sized to itself stays so where it can: a new width keeps text
/// sized down to its height; a new height fixes its box.
pub(in crate::ui) fn place(l: &mut Layer, from: Frame, to: Frame) {
    let sizing = sized_style(l).map(|s| s.sizing);
    let across = (to.w - from.w).abs() > 0.01;
    let down = (to.h - from.h).abs() > 0.01;
    if !across && !down {
        l.frame.x += to.x - from.x;
        l.frame.y += to.y - from.y;
        return;
    }
    let next = match sizing {
        Some(Sizing::AutoWidth) if down => Sizing::Fixed,
        Some(Sizing::AutoWidth) => Sizing::AutoHeight,
        Some(Sizing::AutoHeight) if down => Sizing::Fixed,
        Some(s) => s,
        None => Sizing::Fixed,
    };
    if next == Sizing::AutoHeight {
        // Its height still follows the text, from where it is now.
        l.frame = Frame { x: to.x, w: to.w, ..from };
    } else {
        l.frame = to;
    }
    if let Some(s) = super::design::style_mut(l) {
        s.sizing = next;
    }
}

impl Studio {
    /// Measure the text sized to itself in the template the designer
    /// draws from `project` (with what is typed and the selected item's
    /// values): called as the canvas is drawn.
    pub(super) fn measure_boxes(&mut self, project: &Project) {
        let mut out = HashMap::new();
        let Some(t) = self.template.as_deref().and_then(|id| project.template(id)).cloned() else {
            self.measured = out;
            return;
        };
        let local = Self::local_time();
        for (i, l) in t.layers.iter().enumerate() {
            let text = match &l.kind {
                LayerKind::Text { style, .. } if !style.sizing.is_fixed() => self.layer_fill(l).0,
                LayerKind::Clock { clock, style } if !style.sizing.is_fixed() => crate::playout::read_clock(clock, t.in_length(), local),
                _ => continue,
            };
            let Some(style) = sized_style(l) else { continue };
            if let Some(m) = self.measure.text_size(&text, style, l.frame.w) {
                out.insert(i, m);
            }
        }
        self.measured = out;
    }

    /// The boxes of the layers in `sel` that are sized to their text, as
    /// drawn. Their frames are put on these before their alignment
    /// changes, so what pins them (left, centre or right; top, middle or
    /// bottom) is where they are seen and nothing moves. This is an edit,
    /// done when the alignment is changed; drawing never writes the
    /// frame, as the file would then depend on this computer's fonts.
    pub(super) fn text_boxes(&self, sel: &[usize]) -> Vec<(usize, Frame)> {
        let Some(t) = self.current_template() else { return Vec::new() };
        sel.iter().filter_map(|i| t.layers.get(*i).filter(|l| sized_style(l).is_some_and(|s| !s.sizing.is_fixed())).map(|l| (*i, self.box_of(*i, l)))).collect()
    }

    /// Layer `ix`'s box, as last drawn, where it is now.
    pub(in crate::ui) fn box_of(&self, ix: usize, l: &Layer) -> Frame {
        match (sized_style(l), self.measured.get(&ix)) {
            (Some(style), Some(m)) if !style.sizing.is_fixed() => text_box(l.frame, style, *m),
            _ => l.frame,
        }
    }

    /// The box of layer `ix` of the template in the designer.
    pub(in crate::ui) fn layer_box(&self, ix: usize) -> Option<Frame> {
        self.current_template().and_then(|t| t.layers.get(ix)).map(|l| self.box_of(ix, l))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::{Align, Animation};

    fn text(sizing: Sizing) -> Layer {
        let style = TextStyle { sizing, align: Align::Center, ..TextStyle::default() };
        Layer {
            name: "T".into(),
            kind: LayerKind::Text { text: "x".into(), style },
            frame: Frame { x: 0.0, y: 0.0, w: 100.0, h: 50.0 },
            opacity: 1.0,
            animate_in: Animation::default(),
            animate_out: Animation::default(),
            animate_on: Default::default(),
            hidden: false,
            locked: false,
            other: Default::default(),
        }
    }

    fn sizing(l: &Layer) -> Sizing {
        sized_style(l).unwrap().sizing
    }

    #[test]
    fn moving_keeps_sizing_and_resizing_changes_it_as_design_apps_do() {
        let from = Frame { x: 30.0, y: 10.0, w: 40.0, h: 30.0 };
        let mut l = text(Sizing::AutoWidth);
        place(&mut l, from, Frame { x: 40.0, y: 15.0, ..from });
        assert_eq!((l.frame.x, l.frame.y, sizing(&l)), (10.0, 5.0, Sizing::AutoWidth), "moved by as much");
        let mut l = text(Sizing::AutoWidth);
        place(&mut l, from, Frame { w: 80.0, ..from });
        assert_eq!((l.frame, sizing(&l)), (Frame { w: 80.0, ..from }, Sizing::AutoHeight), "a width: wrapped, height still follows");
        place(&mut l, Frame { w: 80.0, ..from }, Frame { w: 80.0, h: 90.0, ..from });
        assert_eq!((l.frame.h, sizing(&l)), (90.0, Sizing::Fixed), "a height: fixed");
        let mut l = text(Sizing::AutoHeight);
        place(&mut l, from, Frame { x: 20.0, w: 50.0, ..from });
        assert_eq!((l.frame, sizing(&l)), (Frame { x: 20.0, w: 50.0, ..from }, Sizing::AutoHeight));
    }
}
