//! Dragging layers on the designer's canvas: grab a layer to move it,
//! grab the selected layer's corner handle to resize it. A click on no
//! layer selects none.

use gpui::{Pixels, Point};

use crate::graphic::Frame;

use super::*;

/// The corner handle's size, in window pixels.
pub const HANDLE: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    Move,
    /// The bottom-right corner.
    Resize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub layer: usize,
    pub grab: Grab,
    /// Where it was grabbed, in canvas pixels.
    pub from: (f32, f32),
    pub frame: Frame,
}

impl Studio {
    /// Canvas pixels per window pixel, and the canvas's top left in the
    /// window, as last drawn.
    fn canvas_scale(&self) -> Option<(f32, Point<Pixels>)> {
        let b = self.canvas_bounds.get()?;
        let w = f32::from(b.size.width);
        (w > 0.0).then(|| (self.project.width as f32 / w, b.origin))
    }

    /// A window position in canvas pixels.
    pub(in crate::ui) fn canvas_point(&self, p: Point<Pixels>) -> Option<(f32, f32)> {
        let (k, origin) = self.canvas_scale()?;
        Some((f32::from(p.x - origin.x) * k, f32::from(p.y - origin.y) * k))
    }

    /// A press on the canvas: the selected layer's handle resizes it; a
    /// layer under the pointer (the topmost) is selected and moved.
    pub(in crate::ui) fn canvas_down(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some((x, y)) = self.canvas_point(p) else { return };
        let Some((k, _)) = self.canvas_scale() else { return };
        let Some(t) = self.current_template() else { return };
        let handle = HANDLE * k;
        if let Some(l) = self.layer.and_then(|l| t.layers.get(l).map(|layer| (l, layer.frame))) {
            let (ix, f) = l;
            if (x - (f.x + f.w)).abs() <= handle && (y - (f.y + f.h)).abs() <= handle {
                self.drag = Some(Drag { layer: ix, grab: Grab::Resize, from: (x, y), frame: f });
                cx.notify();
                return;
            }
        }
        let hit = t.layers.iter().enumerate().rev().find(|(_, l)| x >= l.frame.x && x <= l.frame.x + l.frame.w && y >= l.frame.y && y <= l.frame.y + l.frame.h).map(|(ix, l)| (ix, l.frame));
        match hit {
            Some((ix, frame)) => {
                self.layer = Some(ix);
                self.drag = Some(Drag { layer: ix, grab: Grab::Move, from: (x, y), frame });
            }
            None => self.layer = None,
        }
        cx.notify();
    }

    /// The pointer moving while a layer is held: it moves, or resizes,
    /// in whole pixels.
    pub(in crate::ui) fn canvas_move(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(d), Some((x, y))) = (self.drag, self.canvas_point(p)) else { return };
        let (dx, dy) = ((x - d.from.0).round(), (y - d.from.1).round());
        let frame = match d.grab {
            Grab::Move => Frame { x: d.frame.x + dx, y: d.frame.y + dy, ..d.frame },
            Grab::Resize => Frame { w: (d.frame.w + dx).max(1.0), h: (d.frame.h + dy).max(1.0), ..d.frame },
        };
        let Some(id) = self.template.clone() else { return };
        if let Some(l) = self.project.templates.iter_mut().find(|t| t.id == id).and_then(|t| t.layers.get_mut(d.layer))
            && l.frame != frame
        {
            l.frame = frame;
            // Kept when the drag ends; drawn now.
            self.design_stale = true;
            cx.notify();
        }
    }

    pub(in crate::ui) fn canvas_up(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.drag.take() {
            let moved = self.current_template().and_then(|t| t.layers.get(d.layer)).is_some_and(|l| l.frame != d.frame);
            if moved {
                self.changed(cx);
            }
            cx.notify();
        }
    }
}
