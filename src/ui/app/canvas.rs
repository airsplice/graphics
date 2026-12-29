//! The designer's canvas, as design apps work: click a layer to select
//! it, Shift-click to add to the selection, drag across empty canvas to
//! select what the box touches; drag to move, drag a handle to resize
//! (Shift keeps the shape); edges and centres snap to the canvas and to
//! other layers, with a guide. With a tool picked, drag out a new layer.
//! Double-click text to edit it where it is.

use gpui::{CursorStyle, Modifiers, Pixels, Point};

use crate::graphic::{Frame, Layer, LayerKind};

use super::*;

/// A resize handle's size, in window pixels.
pub const HANDLE: f32 = 8.0;
/// How close an edge comes before it snaps, in window pixels.
const SNAP: f32 = 6.0;

/// What a press on the canvas does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pointer,
    Text,
    Rectangle,
    Ellipse,
    Line,
    Polygon,
    Star,
    Parallelogram,
    Image,
    Ticker,
    Clock,
}

impl Tool {
    /// Every kind of layer, as the add menu lists them.
    pub const LAYERS: [Tool; 10] = [Tool::Text, Tool::Rectangle, Tool::Ellipse, Tool::Line, Tool::Polygon, Tool::Star, Tool::Parallelogram, Tool::Image, Tool::Ticker, Tool::Clock];
    /// The shapes, behind the toolbar's shape button.
    pub const SHAPES: [Tool; 6] = [Tool::Rectangle, Tool::Ellipse, Tool::Line, Tool::Polygon, Tool::Star, Tool::Parallelogram];

    pub fn is_shape(self) -> bool {
        Self::SHAPES.contains(&self)
    }

    /// The kind of layer it draws.
    pub fn kind(self) -> Option<&'static str> {
        match self {
            Tool::Pointer => None,
            Tool::Text => Some("text"),
            Tool::Rectangle => Some("rectangle"),
            Tool::Ellipse => Some("ellipse"),
            Tool::Line => Some("line"),
            Tool::Polygon => Some("polygon"),
            Tool::Star => Some("star"),
            Tool::Parallelogram => Some("parallelogram"),
            Tool::Image => Some("image"),
            Tool::Ticker => Some("ticker"),
            Tool::Clock => Some("clock"),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::Pointer => "Select",
            Tool::Text => "Text",
            Tool::Rectangle => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Line => "Line",
            Tool::Polygon => "Polygon",
            Tool::Star => "Star",
            Tool::Parallelogram => "Parallelogram",
            Tool::Image => "Image",
            Tool::Ticker => "Ticker",
            Tool::Clock => "Clock",
        }
    }

    /// Its key, pressed when nothing is being typed.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Tool::Pointer => Some("v"),
            Tool::Text => Some("t"),
            Tool::Rectangle => Some("r"),
            Tool::Ellipse => Some("o"),
            Tool::Line => Some("l"),
            Tool::Image => Some("i"),
            Tool::Ticker => Some("k"),
            Tool::Clock => Some("c"),
            Tool::Polygon | Tool::Star | Tool::Parallelogram => None,
        }
    }

    /// What its button's tooltip says: its name and key.
    pub fn tip(self) -> String {
        match self.key() {
            Some(k) => format!("{} ({})", self.label(), k.to_uppercase()),
            None => self.label().to_string(),
        }
    }
}

/// A resize handle: the corners and the middle of each side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    pub const ALL: [Handle; 8] = [Handle::TopLeft, Handle::Top, Handle::TopRight, Handle::Right, Handle::BottomRight, Handle::Bottom, Handle::BottomLeft, Handle::Left];

    /// Where it is on `f`, as fractions across and down.
    pub fn at(self) -> (f32, f32) {
        match self {
            Handle::TopLeft => (0.0, 0.0),
            Handle::Top => (0.5, 0.0),
            Handle::TopRight => (1.0, 0.0),
            Handle::Right => (1.0, 0.5),
            Handle::BottomRight => (1.0, 1.0),
            Handle::Bottom => (0.5, 1.0),
            Handle::BottomLeft => (0.0, 1.0),
            Handle::Left => (0.0, 0.5),
        }
    }

    pub fn cursor(self) -> CursorStyle {
        match self {
            Handle::Top | Handle::Bottom => CursorStyle::ResizeUpDown,
            Handle::Left | Handle::Right => CursorStyle::ResizeLeftRight,
            Handle::TopLeft | Handle::BottomRight => CursorStyle::ResizeUpLeftDownRight,
            Handle::TopRight | Handle::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
        }
    }

    fn is_corner(self) -> bool {
        matches!(self, Handle::TopLeft | Handle::TopRight | Handle::BottomRight | Handle::BottomLeft)
    }
}

/// What the pointer is doing on the canvas, in canvas pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// The selected layers, from where each was, and the box around them
    /// as they show.
    Move { from: (f32, f32), frames: Vec<(usize, Frame)>, area: Frame },
    /// A layer's box from where it was; the layer as it was.
    Resize { layer: usize, handle: Handle, from: (f32, f32), frame: Frame, was: Box<Layer> },
    /// A box selecting what it touches, added to `base`.
    Marquee { from: (f32, f32), to: (f32, f32), base: Vec<usize> },
    /// A new layer being drawn out.
    Create { tool: Tool, from: (f32, f32), to: (f32, f32) },
    /// One end of a line, the other staying at `other`; the line as it was.
    LineEnd { layer: usize, other: (f32, f32), was: Box<Layer> },
    /// Selecting text being edited.
    Text,
}

/// A line an edge snapped to, in canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub vertical: bool,
    pub at: f32,
}

fn contains(f: Frame, (x, y): (f32, f32)) -> bool {
    x >= f.x && x <= f.x + f.w && y >= f.y && y <= f.y + f.h
}

fn touches(f: Frame, a: (f32, f32), b: (f32, f32)) -> bool {
    let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
    f.x <= x1 && f.x + f.w >= x0 && f.y <= y1 && f.y + f.h >= y0
}

/// A line's ends, if `l` is a line.
pub fn line_ends(l: &Layer) -> Option<[(f32, f32); 2]> {
    match &l.kind {
        LayerKind::Shape { form, .. } if form.is_line() => {
            let p = form.points(l.frame)?;
            Some([*p.first()?, *p.get(1)?])
        }
        _ => None,
    }
}

/// Whether the segment from `a` to `b` reaches into the box with corners
/// `p` and `q`.
fn crosses(a: (f32, f32), b: (f32, f32), p: (f32, f32), q: (f32, f32)) -> bool {
    let (x0, x1, y0, y1) = (p.0.min(q.0), p.0.max(q.0), p.1.min(q.1), p.1.max(q.1));
    // Clipped to the box across, then checked down (Liang-Barsky).
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (pk, qk) in [(-dx, a.0 - x0), (dx, x1 - a.0), (-dy, a.1 - y0), (dy, y1 - a.1)] {
        if pk == 0.0 {
            if qk < 0.0 {
                return false;
            }
        } else {
            let r = qk / pk;
            if pk < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// How far `p` is from the segment from `a` to `b`.
fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len = vx * vx + vy * vy;
    let t = if len > 0.0 { (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cy) = (a.0 + vx * t, a.1 + vy * t);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

/// `to` moved so the line from `from` runs at a multiple of 45 degrees.
fn at_45(from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    let step = std::f32::consts::FRAC_PI_4;
    let a = (dy.atan2(dx) / step).round() * step;
    let (c, s) = (a.cos(), a.sin());
    // Exactly flat or upright where it should be.
    let snap = |v: f32| if v.abs() < 1e-4 { 0.0 } else { v };
    (from.0 + snap(c) * len, from.1 + snap(s) * len)
}

/// The smallest frame around `frames`.
pub fn bounds(frames: impl IntoIterator<Item = Frame>) -> Option<Frame> {
    frames.into_iter().reduce(|a, b| {
        let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
        let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
        Frame { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    })
}

/// How far to move `edges` (positions along one axis) so the nearest one
/// lands on one of `targets`, if one is within `reach`; and where.
fn snap(edges: &[f32], targets: &[f32], reach: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for &e in edges {
        for &t in targets {
            let d = t - e;
            if d.abs() <= reach && best.is_none_or(|(b, _)| d.abs() < b.abs()) {
                best = Some((d, t));
            }
        }
    }
    best
}

impl Studio {
    /// Canvas pixels per window pixel, and the canvas's top left in the
    /// window, as last drawn.
    pub(in crate::ui) fn canvas_scale(&self) -> Option<(f32, Point<Pixels>)> {
        let b = self.canvas_bounds.get()?;
        let w = f32::from(b.size.width);
        (w > 0.0).then(|| (self.project.width as f32 / w, b.origin))
    }

    /// A window position in canvas pixels.
    pub(in crate::ui) fn canvas_point(&self, p: Point<Pixels>) -> Option<(f32, f32)> {
        let (k, origin) = self.canvas_scale()?;
        Some((f32::from(p.x - origin.x) * k, f32::from(p.y - origin.y) * k))
    }

    /// The selected layers, bottom first.
    pub(in crate::ui) fn selected(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.layer.into_iter().chain(self.also.iter().copied()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub(in crate::ui) fn is_selected(&self, ix: usize) -> bool {
        self.layer == Some(ix) || self.also.contains(&ix)
    }

    /// Select `ix` alone (none for no layer).
    pub(in crate::ui) fn select_only(&mut self, ix: Option<usize>) {
        self.layer = ix;
        self.also.clear();
    }

    /// Add `ix` to the selection, or take it out.
    pub(in crate::ui) fn toggle_selected(&mut self, ix: usize) {
        if self.is_selected(ix) {
            let rest: Vec<usize> = self.selected().into_iter().filter(|i| *i != ix).collect();
            self.layer = rest.last().copied();
            self.also = rest.into_iter().filter(|i| Some(*i) != self.layer).collect();
        } else {
            if let Some(l) = self.layer {
                self.also.push(l);
            }
            self.layer = Some(ix);
        }
    }

    /// The topmost layer under `at` that can be picked.
    fn layer_at(&self, at: (f32, f32)) -> Option<usize> {
        let t = self.current_template()?;
        // Thin layers (a flat line) take a few pixels either side.
        let reach = 3.0 * self.canvas_scale().map_or(1.0, |(k, _)| k);
        let padded = |f: Frame| {
            let (px, py) = (if f.w < reach * 2.0 { reach } else { 0.0 }, if f.h < reach * 2.0 { reach } else { 0.0 });
            Frame { x: f.x - px, y: f.y - py, w: f.w + px * 2.0, h: f.h + py * 2.0 }
        };
        t.layers
            .iter()
            .enumerate()
            .rev()
            .find(|(i, l)| {
                if l.hidden || l.locked {
                    return false;
                }
                // A line is picked along it, not across its box.
                match (line_ends(l), &l.kind) {
                    (Some([a, b]), LayerKind::Shape { stroke, .. }) => distance_to_segment(at, a, b) <= stroke.map_or(0.0, |s| s.width / 2.0) + reach,
                    _ => contains(padded(self.box_of(*i, l)), at),
                }
            })
            .map(|(i, _)| i)
    }

    /// The selected layer's handle under `at`, when one layer is selected.
    fn handle_at(&self, at: (f32, f32), k: f32) -> Option<(usize, Handle, Frame)> {
        if !self.also.is_empty() {
            return None;
        }
        let ix = self.layer?;
        let l = self.current_template()?.layers.get(ix).filter(|l| !l.locked && !l.hidden && line_ends(l).is_none())?;
        let f = self.box_of(ix, l);
        let reach = HANDLE * k;
        Handle::ALL.into_iter().find(|h| {
            let (fx, fy) = h.at();
            (at.0 - (f.x + f.w * fx)).abs() <= reach && (at.1 - (f.y + f.h * fy)).abs() <= reach
        })
        .map(|h| (ix, h, f))
    }

    /// The selected line's end under `at`: the line, its other end, and
    /// the line.
    fn line_end_at(&self, at: (f32, f32), k: f32) -> Option<(usize, (f32, f32), Layer)> {
        if !self.also.is_empty() {
            return None;
        }
        let ix = self.layer?;
        let l = self.current_template()?.layers.get(ix).filter(|l| !l.locked && !l.hidden)?;
        let [a, b] = line_ends(l)?;
        let reach = HANDLE * k;
        let near = |p: (f32, f32)| (at.0 - p.0).abs() <= reach && (at.1 - p.1).abs() <= reach;
        if near(a) {
            Some((ix, b, l.clone()))
        } else if near(b) {
            Some((ix, a, l.clone()))
        } else {
            None
        }
    }

    /// A press on the canvas.
    pub(in crate::ui) fn canvas_down(&mut self, p: Point<Pixels>, clicks: usize, mods: Modifiers, cx: &mut Context<Self>) {
        let (Some(at), Some((k, _))) = (self.canvas_point(p), self.canvas_scale()) else { return };
        // Layers are picked and moved where they were put, not where a
        // moment of the animation held on the canvas has them.
        if matches!(self.rehearsal, Some(Rehearsal::At(_))) {
            self.rehearsal = None;
            self.design_stale = true;
        }
        // Editing text: a press on it places the caret; elsewhere, done.
        if self.editing.is_some() {
            let frame = self.layer.and_then(|i| self.layer_box(i));
            let layout = self.editing.as_ref().and_then(|e| e.layout.clone());
            if let (Some(f), Some(l)) = (frame, layout)
                && contains(f, at)
            {
                let len = self.editing.as_ref().map_or(0, |e| e.text.len());
                let (i, downstream) = l.index_at(p - l.origin, len);
                self.text_mouse_down(i, downstream, clicks, mods.shift, cx);
                self.drag = Some(Drag::Text);
                return;
            }
            self.commit_editing(cx);
        }
        if self.tool != Tool::Pointer {
            self.drag = Some(Drag::Create { tool: self.tool, from: at, to: at });
            cx.notify();
            return;
        }
        if let Some((layer, other, was)) = self.line_end_at(at, k) {
            self.drag = Some(Drag::LineEnd { layer, other, was: Box::new(was) });
            cx.notify();
            return;
        }
        if let Some((layer, handle, frame)) = self.handle_at(at, k)
            && let Some(was) = self.current_template().and_then(|t| t.layers.get(layer)).cloned()
        {
            self.drag = Some(Drag::Resize { layer, handle, from: at, frame, was: Box::new(was) });
            cx.notify();
            return;
        }
        match self.layer_at(at) {
            Some(ix) => {
                let text = self.current_template().and_then(|t| t.layers.get(ix)).is_some_and(|l| matches!(l.kind, LayerKind::Text { .. }));
                if clicks >= 2 && text && !mods.shift {
                    self.select_only(Some(ix));
                    let caret = self.filled_index_at(ix, at).map(|i| self.raw_index(ix, i));
                    self.edit_text(caret, cx);
                    return;
                }
                if mods.shift || mods.secondary() {
                    self.toggle_selected(ix);
                } else if !self.is_selected(ix) {
                    self.select_only(Some(ix));
                } else {
                    // Pressed on one of several selected: it leads.
                    self.also.retain(|i| *i != ix);
                    if let Some(l) = self.layer.replace(ix) {
                        self.also.push(l);
                    }
                }
                let Some(t) = self.current_template() else { return };
                let frames: Vec<(usize, Frame)> = self.selected().into_iter().filter_map(|i| t.layers.get(i).filter(|l| !l.locked).map(|l| (i, l.frame))).collect();
                let Some(area) = bounds(frames.iter().filter_map(|(i, _)| self.layer_box(*i))) else { return };
                self.drag = Some(Drag::Move { from: at, frames, area });
            }
            None => {
                let base = if mods.shift { self.selected() } else { Vec::new() };
                if !mods.shift {
                    self.select_only(None);
                }
                self.drag = Some(Drag::Marquee { from: at, to: at, base });
            }
        }
        cx.notify();
    }

    /// The pointer moving over the canvas, a button held or not.
    pub(in crate::ui) fn canvas_move(&mut self, p: Point<Pixels>, mods: Modifiers, cx: &mut Context<Self>) {
        let (Some(at), Some((k, _))) = (self.canvas_point(p), self.canvas_scale()) else { return };
        let Some(drag) = self.drag.clone() else {
            let hover = self.layer_at(at);
            if hover != self.hover {
                self.hover = hover;
                cx.notify();
            }
            return;
        };
        let reach = SNAP * k;
        let (cw, ch) = (self.project.width as f32, self.project.height as f32);
        match drag {
            Drag::Text => {
                if let Some(l) = self.editing.as_ref().and_then(|e| e.layout.clone()) {
                    let len = self.editing.as_ref().map_or(0, |e| e.text.len());
                    let (i, downstream) = l.index_at(p - l.origin, len);
                    self.text_drag(i, downstream, cx);
                }
            }
            Drag::Move { from, frames, area } => {
                let (mut dx, mut dy) = (at.0 - from.0, at.1 - from.1);
                if mods.shift {
                    // Along one axis only.
                    if dx.abs() > dy.abs() { dy = 0.0 } else { dx = 0.0 }
                }
                let moving: Vec<usize> = frames.iter().map(|(i, _)| *i).collect();
                let b = area;
                let (xs, ys) = self.snap_targets(&moving, cw, ch);
                let mut guides = Vec::new();
                let moved = Frame { x: b.x + dx, y: b.y + dy, ..b };
                if let Some((d, t)) = snap(&[moved.x, moved.x + moved.w / 2.0, moved.x + moved.w], &xs, reach) {
                    dx += d;
                    guides.push(Guide { vertical: true, at: t });
                }
                if let Some((d, t)) = snap(&[moved.y, moved.y + moved.h / 2.0, moved.y + moved.h], &ys, reach) {
                    dy += d;
                    guides.push(Guide { vertical: false, at: t });
                }
                let (dx, dy) = (dx.round(), dy.round());
                self.guides = guides;
                self.set_frames(frames.iter().map(|(i, f)| (*i, Frame { x: f.x + dx, y: f.y + dy, ..*f })), cx);
            }
            Drag::Resize { layer, handle, from, frame, was } => {
                let (fx, fy) = handle.at();
                let (mut dx, mut dy) = (at.0 - from.0, at.1 - from.1);
                if fx == 0.5 {
                    dx = 0.0;
                }
                if fy == 0.5 {
                    dy = 0.0;
                }
                let (xs, ys) = self.snap_targets(&[layer], cw, ch);
                let mut guides = Vec::new();
                // The edges that move, snapped.
                let mut left = frame.x + if fx == 0.0 { dx } else { 0.0 };
                let mut right = frame.x + frame.w + if fx == 1.0 { dx } else { 0.0 };
                let mut top = frame.y + if fy == 0.0 { dy } else { 0.0 };
                let mut bottom = frame.y + frame.h + if fy == 1.0 { dy } else { 0.0 };
                if fx != 0.5 {
                    let edge = if fx == 0.0 { left } else { right };
                    if let Some((d, t)) = snap(&[edge], &xs, reach) {
                        if fx == 0.0 { left += d } else { right += d }
                        guides.push(Guide { vertical: true, at: t });
                    }
                }
                if fy != 0.5 {
                    let edge = if fy == 0.0 { top } else { bottom };
                    if let Some((d, t)) = snap(&[edge], &ys, reach) {
                        if fy == 0.0 { top += d } else { bottom += d }
                        guides.push(Guide { vertical: false, at: t });
                    }
                }
                let (mut w, mut h) = ((right - left).max(1.0), (bottom - top).max(1.0));
                if mods.shift && handle.is_corner() && frame.w > 0.0 && frame.h > 0.0 {
                    // Keep the shape: the larger change leads.
                    let ratio = frame.w / frame.h;
                    if (w / frame.w - 1.0).abs() >= (h / frame.h - 1.0).abs() { h = w / ratio } else { w = h * ratio }
                    guides.clear();
                }
                let x = if fx == 0.0 { frame.x + frame.w - w } else { frame.x };
                let y = if fy == 0.0 { frame.y + frame.h - h } else { frame.y };
                self.guides = guides;
                // Rounded where it was dragged; a side left alone stays as it was.
                let (x, w) = if fx == 0.5 { (frame.x, frame.w) } else { (x.round(), w.round().max(1.0)) };
                let (y, h) = if fy == 0.5 { (frame.y, frame.h) } else { (y.round(), h.round().max(1.0)) };
                let f = Frame { x, y, w, h };
                let mut l = (*was).clone();
                boxes::place(&mut l, frame, f);
                self.set_layer(layer, l, cx);
            }
            Drag::Marquee { from, base, .. } => {
                let mut picked = base.clone();
                if let Some(t) = self.current_template() {
                    for (i, l) in t.layers.iter().enumerate() {
                        // A line when the box crosses the line itself.
                        let hit = match line_ends(l) {
                            Some([a, b]) => crosses(a, b, from, at),
                            None => touches(self.box_of(i, l), from, at),
                        };
                        if !l.hidden && !l.locked && hit && !picked.contains(&i) {
                            picked.push(i);
                        }
                    }
                }
                self.layer = picked.last().copied();
                self.also = picked.iter().copied().filter(|i| Some(*i) != self.layer).collect();
                self.drag = Some(Drag::Marquee { from, to: at, base });
                cx.notify();
            }
            Drag::Create { tool, from, .. } => {
                let mut to = at;
                if mods.shift && tool == Tool::Line {
                    to = at_45(from, at);
                } else if mods.shift {
                    let s = (to.0 - from.0).abs().max((to.1 - from.1).abs());
                    to = (from.0 + s * (to.0 - from.0).signum(), from.1 + s * (to.1 - from.1).signum());
                }
                self.drag = Some(Drag::Create { tool, from, to });
                // The shape shows as it is drawn.
                self.design_stale = true;
                cx.notify();
            }
            Drag::LineEnd { layer, other, was } => {
                let mut p = if mods.shift { at_45(other, at) } else { at };
                if !mods.shift {
                    let (xs, ys) = self.snap_targets(&[layer], cw, ch);
                    let mut guides = Vec::new();
                    if let Some((d, t)) = snap(&[p.0], &xs, reach) {
                        p.0 += d;
                        guides.push(Guide { vertical: true, at: t });
                    }
                    if let Some((d, t)) = snap(&[p.1], &ys, reach) {
                        p.1 += d;
                        guides.push(Guide { vertical: false, at: t });
                    }
                    self.guides = guides;
                }
                let p = (p.0.round(), p.1.round());
                let mut l = (*was).clone();
                l.frame = Frame { x: p.0.min(other.0), y: p.1.min(other.1), w: (p.0 - other.0).abs(), h: (p.1 - other.1).abs() };
                if let LayerKind::Shape { form: crate::graphic::Form::Line { flip }, .. } = &mut l.kind {
                    *flip = (p.0 - other.0) * (p.1 - other.1) < 0.0;
                }
                self.set_layer(layer, l, cx);
            }
        }
    }

    /// Where edges snap to, across and down: the canvas's edges and
    /// middle, and every other layer's.
    fn snap_targets(&self, moving: &[usize], cw: f32, ch: f32) -> (Vec<f32>, Vec<f32>) {
        let mut xs = vec![0.0, cw / 2.0, cw];
        let mut ys = vec![0.0, ch / 2.0, ch];
        if let Some(t) = self.current_template() {
            for (i, l) in t.layers.iter().enumerate() {
                if moving.contains(&i) || l.hidden {
                    continue;
                }
                let f = self.box_of(i, l);
                xs.extend([f.x, f.x + f.w / 2.0, f.x + f.w]);
                ys.extend([f.y, f.y + f.h / 2.0, f.y + f.h]);
            }
        }
        (xs, ys)
    }

    /// Layers' frames while dragging: drawn now, kept when the drag ends.
    fn set_frames(&mut self, frames: impl IntoIterator<Item = (usize, Frame)>, cx: &mut Context<Self>) {
        let Some(id) = self.template.clone() else { return };
        let Some(t) = self.project.template(&id) else { return };
        let frames: Vec<(usize, Frame)> = frames.into_iter().filter(|(i, f)| t.layers.get(*i).is_some_and(|l| l.frame != *f)).collect();
        if !frames.is_empty() {
            self.edit_project(cx, |p| {
                if let Some(t) = p.templates.iter_mut().find(|t| t.id == id) {
                    for (i, f) in frames {
                        t.layers[i].frame = f;
                    }
                }
            });
            self.design_stale = true;
            cx.notify();
        }
    }

    /// A layer while it is resized: drawn now, kept when the drag ends.
    fn set_layer(&mut self, ix: usize, layer: Layer, cx: &mut Context<Self>) {
        let Some(id) = self.template.clone() else { return };
        let Some(l) = self.project.template(&id).and_then(|t| t.layers.get(ix)) else { return };
        if *l != layer {
            self.edit_project(cx, |p| {
                if let Some(l) = p.templates.iter_mut().find(|t| t.id == id).and_then(|t| t.layers.get_mut(ix)) {
                    *l = layer;
                }
            });
            self.design_stale = true;
            cx.notify();
        }
    }

    pub(in crate::ui) fn canvas_up(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        self.guides.clear();
        match drag {
            Drag::Text => {
                if let Some(e) = self.editing.as_mut() {
                    e.drag = None;
                }
            }
            Drag::Move { frames, .. } => {
                let moved = self.current_template().is_some_and(|t| frames.iter().any(|(i, f)| t.layers.get(*i).is_some_and(|l| l.frame != *f)));
                if moved {
                    self.changed(cx);
                }
            }
            Drag::Resize { layer, was, .. } => {
                if self.current_template().and_then(|t| t.layers.get(layer)).is_some_and(|l| *l != *was) {
                    self.changed(cx);
                }
            }
            Drag::Marquee { .. } => {}
            Drag::LineEnd { layer, was, .. } => {
                if self.current_template().and_then(|t| t.layers.get(layer)).is_some_and(|l| *l != *was) {
                    self.changed(cx);
                }
            }
            Drag::Create { tool, from, to } => {
                let Some(layer) = self.drawn_layer(tool, from, to) else { return };
                self.tool = Tool::Pointer;
                self.add_layer_value(layer, cx);
                if tool == Tool::Text {
                    // Typed over at once.
                    self.edit_text(None, cx);
                    if let Some(e) = self.editing.as_mut() {
                        e.select_all();
                    }
                }
            }
        }
        cx.notify();
    }

    /// The layer `tool` makes when dragged from `from` to `to` (or clicked
    /// there), in canvas pixels.
    pub(in crate::ui) fn drawn_layer(&self, tool: Tool, from: (f32, f32), to: (f32, f32)) -> Option<Layer> {
        let kind = tool.kind()?;
        let k = self.canvas_scale().map_or(1.0, |(k, _)| k);
        let (dx, dy) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
        let line = tool == Tool::Line;
        // A line can be drawn flat, or straight up.
        let drawn = if line { dx > 4.0 * k || dy > 4.0 * k } else { dx > 4.0 * k && dy > 4.0 * k };
        let mut layer = crate::graphic::presets::new_layer(kind, self.project.width, self.project.height);
        let least = if line { 0.0 } else { 1.0 };
        layer.frame = if drawn {
            Frame { x: from.0.min(to.0).round(), y: from.1.min(to.1).round(), w: dx.round().max(least), h: dy.round().max(least) }
        } else {
            // A click: the usual size, centred where it was.
            Frame { x: (from.0 - layer.frame.w / 2.0).round(), y: (from.1 - layer.frame.h / 2.0).round(), ..layer.frame }
        };
        match &mut layer.kind {
            // Drawn from bottom left to top right, or the other way.
            LayerKind::Shape { form: crate::graphic::Form::Line { flip }, .. } if drawn => *flip = (to.0 - from.0) * (to.1 - from.1) < 0.0,
            // Text drawn out wraps to the width drawn; clicked, it is as
            // wide as it is typed, centred where it was.
            LayerKind::Text { style, .. } if drawn => style.sizing = crate::graphic::Sizing::AutoHeight,
            _ => {}
        }
        Some(layer)
    }

    pub(in crate::ui) fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.tool = tool;
        if tool.is_shape() {
            self.shape_tool = tool;
        }
        cx.notify();
    }

    /// The zoom, window pixels per canvas pixel; none fits the canvas to
    /// the space.
    pub(in crate::ui) fn set_zoom(&mut self, zoom: Option<f32>, cx: &mut Context<Self>) {
        self.zoom = zoom.map(|z| z.clamp(0.05, 8.0));
        cx.notify();
    }

    /// The next zoom step in or out from what is shown.
    pub(in crate::ui) fn zoom_by(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        const STEPS: [f32; 10] = [0.1, 0.25, 0.33, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];
        let now = self.canvas_scale().map_or(1.0, |(k, _)| 1.0 / k);
        let next = if zoom_in { STEPS.iter().copied().find(|s| *s > now * 1.01) } else { STEPS.iter().rev().copied().find(|s| *s < now * 0.99) };
        if let Some(z) = next {
            self.set_zoom(Some(z), cx);
        }
    }

    /// A right-click on the canvas: what is under it is selected, for the
    /// menu to act on.
    pub(in crate::ui) fn canvas_right_down(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some(at) = self.canvas_point(p) else { return };
        match self.layer_at(at) {
            Some(ix) if !self.is_selected(ix) => self.select_only(Some(ix)),
            Some(_) => {}
            None => self.select_only(None),
        }
        cx.notify();
    }

    /// Move the selected layers by a few pixels.
    pub(in crate::ui) fn nudge(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        let sel = self.selected();
        if sel.is_empty() {
            return;
        }
        self.edit_template(cx, |t| {
            for i in &sel {
                if let Some(l) = t.layers.get_mut(*i).filter(|l| !l.locked) {
                    l.frame.x += dx;
                    l.frame.y += dy;
                }
            }
        });
    }

    /// Where in the filled text of layer `ix` (as the canvas shows it) a
    /// point is.
    fn filled_index_at(&mut self, ix: usize, at: (f32, f32)) -> Option<usize> {
        let layer: Layer = self.current_template()?.layers.get(ix)?.clone();
        let LayerKind::Text { style, .. } = &layer.kind else { return None };
        let (filled, _) = self.layer_fill(&layer);
        let b = self.box_of(ix, &layer);
        let g = self.measure.text_geometry(&filled, style, b.w, b.h);
        let l = CanvasText { geometry: g, scale: 1.0, origin: Point::default() };
        let p = gpui::point(Pixels::from(at.0 - b.x), Pixels::from(at.1 - b.y));
        Some(l.index_at(p, filled.len()).0)
    }

    /// A place in layer `ix`'s filled text, in its text as written: within
    /// a filled-in value, that placeholder's nearer edge.
    fn raw_index(&self, ix: usize, filled: usize) -> usize {
        let Some(layer) = self.current_template().and_then(|t| t.layers.get(ix)) else { return filled };
        let (_, spans) = self.layer_fill(layer);
        let mut shift: isize = 0;
        for s in &spans {
            if filled < s.out.start {
                break;
            }
            if filled <= s.out.end {
                return if filled - s.out.start <= s.out.end - filled { s.src.start } else { s.src.end };
            }
            shift += s.src.len() as isize - s.out.len() as isize;
        }
        (filled as isize + shift).max(0) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_picked_along_them_and_held_to_45_degrees() {
        assert!(distance_to_segment((5.0, 1.0), (0.0, 0.0), (10.0, 0.0)) - 1.0 < 1e-6);
        assert!((distance_to_segment((13.0, 4.0), (0.0, 0.0), (10.0, 0.0)) - 5.0).abs() < 1e-5, "past the end: from the end");
        let (x, y) = at_45((0.0, 0.0), (10.0, 1.0));
        assert!((x - 10.05).abs() < 1e-3 && y == 0.0, "level: {x} {y}");
        assert!(crosses((0.0, 0.0), (10.0, 10.0), (4.0, 4.0), (6.0, 5.0)));
        assert!(!crosses((0.0, 10.0), (10.0, 0.0), (0.0, 0.0), (2.0, 2.0)), "in its box, off the line");
        assert!(crosses((0.0, 5.0), (10.0, 5.0), (3.0, 0.0), (4.0, 9.0)), "a level line");
        let (x, y) = at_45((0.0, 0.0), (10.0, 9.0));
        assert!((x - y).abs() < 1e-4);
    }

    #[test]
    fn edges_snap_to_the_nearest_target_within_reach() {
        assert_eq!(snap(&[98.0, 148.0], &[0.0, 100.0, 960.0], 5.0), Some((2.0, 100.0)));
        assert_eq!(snap(&[90.0], &[0.0, 100.0], 5.0), None);
        let b = bounds([Frame { x: 10.0, y: 10.0, w: 10.0, h: 10.0 }, Frame { x: 50.0, y: 0.0, w: 5.0, h: 40.0 }]).unwrap();
        assert_eq!(b, Frame { x: 10.0, y: 0.0, w: 45.0, h: 40.0 });
        assert!(touches(Frame { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, (8.0, 8.0), (20.0, 20.0)));
        assert!(!touches(Frame { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, (11.0, 0.0), (20.0, 20.0)));
    }
}
