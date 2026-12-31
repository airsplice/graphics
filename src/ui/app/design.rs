//! The designer: templates, their layers, and each layer's settings.
//!
//! A template's fields are the placeholders its text uses: typing
//! `{Name}` into a layer adds a field Name, and a field no layer uses any
//! more goes. Each keeps its default.

use crate::graphic::presets::{self, Preset};
use crate::graphic::text::fields_in;
use crate::graphic::{Align, Clock, Easing, FieldDef, Fit, Layer, LayerKind, Motion, Paint, Rhythm, Shadow, Template, TickerItems, VAlign};

use super::*;

impl Studio {
    pub(in crate::ui) fn current_template(&self) -> Option<&Template> {
        self.template.as_deref().and_then(|id| self.project.template(id))
    }

    pub(in crate::ui) fn current_layer(&self) -> Option<&Layer> {
        self.current_template().and_then(|t| self.layer.and_then(|l| t.layers.get(l)))
    }

    /// Change the template in the designer.
    pub(in crate::ui) fn edit_template(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Template)) {
        let Some(id) = self.template.clone() else { return };
        if self.project.template(&id).is_none() {
            return;
        }
        let layers = self.edit_project(cx, |p| {
            let t = p.templates.iter_mut().find(|t| t.id == id)?;
            f(t);
            sync_fields(t);
            Some(t.layers.len())
        });
        self.layer = self.layer.filter(|l| *l < layers.unwrap_or(0));
        self.changed(cx);
    }

    /// Change the selected layer.
    pub(in crate::ui) fn edit_layer(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Layer)) {
        let Some(l) = self.layer else { return };
        self.edit_template(cx, |t| {
            if let Some(layer) = t.layers.get_mut(l) {
                f(layer);
            }
        });
    }

    pub(in crate::ui) fn select_template(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        // A moment of another template's animation means nothing here.
        if self.template.as_deref() != Some(id) {
            self.rehearsal = None;
        }
        self.template = Some(id.to_string());
        self.select_only(None);
        self.design_stale = true;
        cx.notify();
    }

    /// Select a layer from the list: alone, or with Shift or Cmd added to
    /// (or taken from) the selection.
    pub(in crate::ui) fn select_layer(&mut self, ix: Option<usize>, add: bool, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        match (ix, add) {
            (Some(i), true) => self.toggle_selected(i),
            _ => self.select_only(ix),
        }
        cx.notify();
    }

    /// The field values layer text is filled with in the designer: the
    /// template's defaults under the selected item's own, when it fills
    /// this template in.
    pub(in crate::ui) fn design_fields(&self) -> std::collections::BTreeMap<String, String> {
        let mut out = std::collections::BTreeMap::new();
        let Some(t) = self.current_template() else { return out };
        out.extend(t.fields.iter().map(|f| (f.name.clone(), f.default.clone())));
        if let Some(i) = self.item.and_then(|i| self.project.rundown.get(i)).filter(|i| i.template == t.id) {
            out.extend(i.fields.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    }

    /// A text layer's text as the canvas shows it, and where each
    /// placeholder's value is in it.
    pub(in crate::ui) fn layer_fill(&self, layer: &Layer) -> (String, Vec<crate::graphic::text::Span>) {
        match &layer.kind {
            LayerKind::Text { text, .. } => crate::graphic::text::fill_spans(text, &self.design_fields(), &self.feeds),
            _ => (String::new(), Vec::new()),
        }
    }

    pub(in crate::ui) fn new_template(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let id = self.project.next_template_id();
        let mut t = presets::template(preset, id.clone(), self.project.width, self.project.height);
        // Names stay unique: "Lower third 2".
        let base = t.name.clone();
        let mut n = 1;
        while self.project.templates.iter().any(|o| o.name == t.name) {
            n += 1;
            t.name = format!("{base} {n}");
        }
        self.edit_project(cx, |p| p.templates.push(t));
        self.template = Some(id);
        self.select_only(None);
        self.changed(cx);
    }

    pub(in crate::ui) fn rename_template(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if self.project.template(id).is_some_and(|t| t.name != name) {
            self.edit_project(cx, |p| {
                if let Some(t) = p.templates.iter_mut().find(|t| t.id == id) {
                    t.name = name.to_string();
                }
            });
            self.changed(cx);
        }
    }

    pub(in crate::ui) fn rename_layer(&mut self, ix: usize, name: &str, cx: &mut Context<Self>) {
        let name = name.trim().to_string();
        if self.current_template().and_then(|t| t.layers.get(ix)).is_some_and(|l| l.name != name) {
            self.edit_template(cx, |t| t.layers[ix].name = name);
        }
    }

    pub(in crate::ui) fn duplicate_template(&mut self, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some(mut t) = self.current_template().cloned() else { return };
        t.id = self.project.next_template_id();
        t.name = format!("{} copy", t.name);
        self.template = Some(t.id.clone());
        self.edit_project(cx, |p| p.templates.push(t));
        self.changed(cx);
    }

    /// Delete the template in the designer; refused while the rundown uses
    /// it.
    pub(in crate::ui) fn delete_template(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.template.clone() else { return };
        let used = self.project.rundown.iter().filter(|i| i.template == id).count();
        if used > 0 {
            self.set_notice(format!("{used} rundown {} this template; remove {} first", if used == 1 { "item uses" } else { "items use" }, if used == 1 { "it" } else { "them" }), true);
            cx.notify();
            return;
        }
        let at = self.project.templates.iter().position(|t| t.id == id).unwrap_or(0);
        self.edit_project(cx, |p| p.templates.retain(|t| t.id != id));
        self.template = self.project.templates.get(at.min(self.project.templates.len().saturating_sub(1))).map(|t| t.id.clone());
        self.select_only(None);
        self.changed(cx);
    }

    /// Add a layer of `kind` ("text", "shape", "image", "ticker", "clock")
    /// on top, and select it.
    pub(in crate::ui) fn add_layer(&mut self, kind: &str, cx: &mut Context<Self>) {
        let layer = presets::new_layer(kind, self.project.width, self.project.height);
        self.add_layer_value(layer, cx);
    }

    /// Add `layer` on top, named apart from the others, and select it.
    pub(in crate::ui) fn add_layer_value(&mut self, mut layer: Layer, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let mut at = 0;
        self.edit_template(cx, |t| {
            let base = layer.name.clone();
            let mut n = 1;
            while t.layers.iter().any(|l| l.name == layer.name) {
                n += 1;
                layer.name = format!("{base} {n}");
            }
            t.layers.push(layer);
            at = t.layers.len() - 1;
        });
        self.select_only(Some(at));
    }

    /// Delete the selected layers.
    pub(in crate::ui) fn delete_selected_layers(&mut self, cx: &mut Context<Self>) {
        let sel = self.selected();
        if sel.is_empty() {
            return;
        }
        self.commit_editing(cx);
        self.edit_template(cx, |t| {
            for i in sel.iter().rev() {
                if *i < t.layers.len() {
                    t.layers.remove(*i);
                }
            }
        });
        self.select_only(None);
    }

    /// Duplicate the selected layers, each just above itself, offset a
    /// little; the copies are selected.
    pub(in crate::ui) fn duplicate_selected_layers(&mut self, cx: &mut Context<Self>) {
        let sel = self.selected();
        let Some(t) = self.current_template() else { return };
        let copies: Vec<Layer> = sel.iter().filter_map(|i| t.layers.get(*i).cloned()).collect();
        if copies.is_empty() {
            return;
        }
        self.paste_layer_values(copies, 20.0, cx);
    }

    /// Put `layers` on top, offset by `by`, and select them.
    fn paste_layer_values(&mut self, layers: Vec<Layer>, by: f32, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let mut added = Vec::new();
        self.edit_template(cx, |t| {
            for mut l in layers {
                l.frame.x += by;
                l.frame.y += by;
                let base = l.name.clone();
                let mut n = 1;
                while t.layers.iter().any(|o| o.name == l.name) {
                    n += 1;
                    l.name = format!("{base} {n}");
                }
                t.layers.push(l);
                added.push(t.layers.len() - 1);
            }
        });
        self.layer = added.last().copied();
        self.also = added.iter().copied().filter(|i| Some(*i) != self.layer).collect();
    }

    /// The selected layers onto the clipboard, as the file writes them.
    pub(in crate::ui) fn copy_layers(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(t) = self.current_template() else { return };
        let layers: Vec<&Layer> = self.selected().into_iter().filter_map(|i| t.layers.get(i)).collect();
        if layers.is_empty() {
            return;
        }
        if let Ok(json) = serde_json::to_string(&LayerClip { airsplice_graphics_layers: layers.into_iter().cloned().collect() }) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(json));
        }
        if cut {
            self.delete_selected_layers(cx);
        }
    }

    /// Layers from the clipboard, if it holds some.
    pub(in crate::ui) fn paste_layers(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
        let Ok(clip) = serde_json::from_str::<LayerClip>(&text) else { return };
        if self.template.is_none() || clip.airsplice_graphics_layers.is_empty() {
            return;
        }
        // Over the originals when they are still there, else in place.
        let over = self.current_template().is_some_and(|t| clip.airsplice_graphics_layers.iter().any(|c| t.layers.iter().any(|l| l.frame == c.frame)));
        self.paste_layer_values(clip.airsplice_graphics_layers, if over { 20.0 } else { 0.0 }, cx);
    }

    /// Move layer `from` to `to` (both counted from the bottom), as a drag
    /// in the list does.
    pub(in crate::ui) fn move_layer_to(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from == to {
            return;
        }
        self.edit_template(cx, |t| {
            if from < t.layers.len() && to < t.layers.len() {
                let l = t.layers.remove(from);
                t.layers.insert(to, l);
            }
        });
        self.select_only(Some(to));
    }

    /// Restack the selected layers: to the top or bottom, or one step.
    pub(in crate::ui) fn arrange(&mut self, how: Arrange, cx: &mut Context<Self>) {
        let sel = self.selected();
        let Some(t) = self.current_template() else { return };
        if sel.is_empty() {
            return;
        }
        let n = t.layers.len();
        let mut order: Vec<usize> = (0..n).collect();
        match how {
            Arrange::Front => {
                order.retain(|i| !sel.contains(i));
                order.extend(&sel);
            }
            Arrange::Back => {
                let mut front: Vec<usize> = sel.clone();
                front.extend(order.iter().filter(|i| !sel.contains(i)));
                order = front;
            }
            Arrange::Forward => {
                for p in (0..n.saturating_sub(1)).rev() {
                    if sel.contains(&order[p]) && !sel.contains(&order[p + 1]) {
                        order.swap(p, p + 1);
                    }
                }
            }
            Arrange::Backward => {
                for p in 1..n {
                    if sel.contains(&order[p]) && !sel.contains(&order[p - 1]) {
                        order.swap(p, p - 1);
                    }
                }
            }
        }
        let primary = self.layer;
        self.edit_template(cx, |t| {
            let old = std::mem::take(&mut t.layers);
            t.layers = order.iter().map(|i| old[*i].clone()).collect();
        });
        let place = |i: usize| order.iter().position(|o| *o == i).unwrap_or(i);
        self.layer = primary.map(place);
        self.also = sel.iter().map(|i| place(*i)).filter(|i| Some(*i) != self.layer).collect();
    }

    /// Line the selected layers up on an edge or centre: of the selection
    /// when there are several, of the canvas when there is one.
    pub(in crate::ui) fn align_layers(&mut self, to: LineUp, cx: &mut Context<Self>) {
        let sel = self.selected();
        let Some(t) = self.current_template() else { return };
        // Each layer as it shows: text sized to itself by its text.
        let boxes: Vec<(usize, crate::graphic::Frame)> = sel.iter().filter_map(|i| t.layers.get(*i).map(|l| (*i, self.box_of(*i, l)))).collect();
        let area = if boxes.len() > 1 { canvas::bounds(boxes.iter().map(|(_, f)| *f)) } else { Some(crate::graphic::Frame { x: 0.0, y: 0.0, w: self.project.width as f32, h: self.project.height as f32 }) };
        let Some(b) = area else { return };
        self.edit_template(cx, |t| {
            for (i, f) in &boxes {
                let Some(l) = t.layers.get_mut(*i).filter(|l| !l.locked) else { continue };
                let (dx, dy) = match to {
                    LineUp::Left => (b.x - f.x, 0.0),
                    LineUp::Center => ((b.x + (b.w - f.w) / 2.0).round() - f.x, 0.0),
                    LineUp::Right => (b.x + b.w - f.w - f.x, 0.0),
                    LineUp::Top => (0.0, b.y - f.y),
                    LineUp::Middle => (0.0, (b.y + (b.h - f.h) / 2.0).round() - f.y),
                    LineUp::Bottom => (0.0, b.y + b.h - f.h - f.y),
                };
                l.frame.x += dx;
                l.frame.y += dy;
            }
        });
    }

    /// Space three or more selected layers evenly, across or down.
    pub(in crate::ui) fn distribute_layers(&mut self, across: bool, cx: &mut Context<Self>) {
        let sel = self.selected();
        let Some(t) = self.current_template() else { return };
        let mut frames: Vec<(usize, crate::graphic::Frame)> = sel.iter().filter_map(|i| t.layers.get(*i).map(|l| (*i, self.box_of(*i, l)))).collect();
        if frames.len() < 3 {
            return;
        }
        let key = |f: &crate::graphic::Frame| if across { f.x } else { f.y };
        frames.sort_by(|a, b| key(&a.1).total_cmp(&key(&b.1)));
        let size = |f: &crate::graphic::Frame| if across { f.w } else { f.h };
        let (first, last) = (frames[0].1, frames[frames.len() - 1].1);
        let span = key(&last) + size(&last) - key(&first);
        let gap = (span - frames.iter().map(|(_, f)| size(f)).sum::<f32>()) / (frames.len() - 1) as f32;
        let mut at = key(&first);
        let mut placed = Vec::new();
        for (i, f) in &frames {
            // How far it moves.
            placed.push((*i, at.round() - key(f)));
            at += size(f) + gap;
        }
        self.edit_template(cx, |t| {
            for (i, d) in &placed {
                if let Some(l) = t.layers.get_mut(*i) {
                    if across { l.frame.x += *d } else { l.frame.y += *d }
                }
            }
        });
    }

    pub(in crate::ui) fn toggle_hidden(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.edit_template(cx, |t| {
            if let Some(l) = t.layers.get_mut(ix) {
                l.hidden = !l.hidden;
            }
        });
    }

    pub(in crate::ui) fn toggle_locked(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.edit_template(cx, |t| {
            if let Some(l) = t.layers.get_mut(ix) {
                l.locked = !l.locked;
            }
        });
    }

    pub(in crate::ui) fn set_font(&mut self, family: &str, cx: &mut Context<Self>) {
        let family = family.to_string();
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.font = family;
            }
        });
    }

    pub(in crate::ui) fn set_weight(&mut self, weight: u16, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.weight = weight.clamp(100, 900);
            }
        });
    }

    /// Bold on (700) or off (400).
    pub(in crate::ui) fn toggle_bold(&mut self, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.weight = if s.weight >= 600 { 400 } else { 700 };
            }
        });
    }

    pub(in crate::ui) fn set_ticker_feed(&mut self, feed: &str, cx: &mut Context<Self>) {
        let feed = feed.to_string();
        self.edit_layer(cx, |l| {
            if let LayerKind::Ticker { items, .. } = &mut l.kind {
                let column = match items {
                    TickerItems::Feed(f) => f.split_once(':').map_or("A".to_string(), |(_, c)| c.to_string()),
                    TickerItems::Lines(_) => "A".to_string(),
                };
                *items = TickerItems::Feed(format!("{feed}:{column}"));
            }
        });
    }

    /// Justify the text of every selected layer with text in its box; the
    /// boxes stay where they are.
    pub(in crate::ui) fn set_align(&mut self, align: Align, cx: &mut Context<Self>) {
        let sel = self.selected();
        let boxes = self.text_boxes(&sel);
        self.edit_template(cx, |t| {
            for (i, b) in &boxes {
                if let Some(l) = t.layers.get_mut(*i) {
                    l.frame = *b;
                }
            }
            for i in &sel {
                if let Some(s) = t.layers.get_mut(*i).and_then(style_mut) {
                    s.align = align;
                }
            }
        });
    }

    pub(in crate::ui) fn set_valign(&mut self, valign: VAlign, cx: &mut Context<Self>) {
        let sel = self.selected();
        let boxes = self.text_boxes(&sel);
        self.edit_template(cx, |t| {
            for (i, b) in &boxes {
                if let Some(l) = t.layers.get_mut(*i) {
                    l.frame = *b;
                }
            }
            for i in &sel {
                if let Some(s) = t.layers.get_mut(*i).and_then(style_mut) {
                    s.valign = valign;
                }
            }
        });
    }

    pub(in crate::ui) fn toggle_italic(&mut self, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.italic = !s.italic;
            }
        });
    }

    pub(in crate::ui) fn toggle_shadow(&mut self, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            // Text takes a tight shadow that keeps its letters readable;
            // a shape a soft drop that lifts it off the picture.
            let new = match &l.kind {
                LayerKind::Shape { .. } => Shadow { color: crate::graphic::Color { a: 102, ..crate::graphic::Color::BLACK }, dx: 0.0, dy: 8.0, blur: 24.0 },
                _ => Shadow { color: crate::graphic::Color { a: 160, ..crate::graphic::Color::BLACK }, dx: 2.0, dy: 2.0, blur: 4.0 },
            };
            if let Some(s) = shadow_mut(l) {
                *s = match s {
                    Some(_) => None,
                    None => Some(new),
                };
            }
        });
    }

    /// Text drawn in capitals, or as typed.
    pub(in crate::ui) fn set_case(&mut self, case: crate::graphic::Case, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.case = case;
            }
        });
    }

    pub(in crate::ui) fn set_fit(&mut self, fit: Fit, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let LayerKind::Image { fit: f, .. } = &mut l.kind {
                *f = fit;
            }
        });
    }

    /// A shape filled with one color, or a gradient from it.
    /// A paint in one color, or a gradient, on every selected layer that
    /// has it.
    pub(in crate::ui) fn set_gradient(&mut self, (of, gradient): (PaintOf, bool), cx: &mut Context<Self>) {
        let sel = self.selected();
        self.edit_template(cx, |t| {
            for i in &sel {
                if let Some(p) = t.layers.get_mut(*i).and_then(|l| super::typing::paint_mut(l, of)) {
                    *p = gradient_or_solid(*p, gradient);
                }
            }
        });
    }

    /// A shape's form: what it is turned into keeps its colors.
    pub(in crate::ui) fn set_form(&mut self, to: crate::graphic::Form, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let LayerKind::Shape { form, stroke, fill, shadow, .. } = &mut l.kind {
                // The same kind again keeps its numbers.
                if std::mem::discriminant(form) == std::mem::discriminant(&to) {
                    return;
                }
                *form = to;
                // A line casts no shadow: one left on it would be kept in
                // the file, never drawn and with nowhere to take it off.
                if to.is_line() {
                    *shadow = None;
                }
                // A line is drawn with its outline: it takes the fill's color.
                if to.is_line() && stroke.is_none() {
                    *stroke = Some(crate::graphic::Stroke { paint: *fill, width: 4.0 });
                }
            }
        });
    }

    /// How a text's box follows it.
    pub(in crate::ui) fn set_sizing(&mut self, sizing: crate::graphic::Sizing, cx: &mut Context<Self>) {
        let Some(ix) = self.layer else { return };
        let Some(b) = self.layer_box(ix) else { return };
        self.edit_layer(cx, |l| {
            // Pinned where it shows now.
            l.frame = b;
            if let Some(s) = style_mut(l) {
                s.sizing = sizing;
            }
        });
    }

    pub(in crate::ui) fn toggle_stroke(&mut self, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let LayerKind::Shape { stroke, .. } = &mut l.kind {
                *stroke = match stroke {
                    Some(_) => None,
                    None => Some(crate::graphic::Stroke { paint: Paint::Solid(crate::graphic::Color::WHITE), width: 2.0 }),
                };
            }
        });
    }

    /// A ticker's items typed in, or from a feed.
    pub(in crate::ui) fn set_ticker_from_feed(&mut self, feed: bool, cx: &mut Context<Self>) {
        let first_feed = self.project.feeds.first().map(|f| format!("{}:A", f.name)).unwrap_or_default();
        self.edit_layer(cx, |l| {
            if let LayerKind::Ticker { items, .. } = &mut l.kind {
                *items = match (items.clone(), feed) {
                    (TickerItems::Lines(_), true) => TickerItems::Feed(first_feed),
                    (TickerItems::Feed(_), false) => TickerItems::Lines("First item\nSecond item".into()),
                    (same, _) => same,
                };
            }
        });
    }

    /// A clock showing the time of day (0), counting down (1) or up (2).
    pub(in crate::ui) fn set_clock(&mut self, kind: usize, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let LayerKind::Clock { clock, .. } = &mut l.kind {
                *clock = match kind {
                    0 => Clock::TimeOfDay { format: "HH:mm".into() },
                    1 => Clock::Countdown { seconds: 60.0, format: "m:ss".into() },
                    _ => Clock::CountUp { format: "m:ss".into() },
                };
            }
        });
    }

    pub(in crate::ui) fn set_motion(&mut self, way: Way, motion: Motion, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            let a = if way == Way::In { &mut l.animate_in } else { &mut l.animate_out };
            a.kind = motion;
            // A motion with no time to happen in gets the usual half second.
            if motion != Motion::Cut && a.duration <= 0.0 {
                a.duration = 0.5;
            }
        });
    }

    /// What the selected layer does while it is on air.
    pub(in crate::ui) fn set_rhythm(&mut self, rhythm: Rhythm, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            let a = &mut l.animate_on;
            // An amount in the other unit (pixels, or a part of the layer)
            // means nothing to this one: it starts from its usual. So does
            // one that had none.
            if rhythm != Rhythm::None && (a.amount == 0.0 || a.kind == Rhythm::None || a.kind.in_pixels() != rhythm.in_pixels()) {
                a.amount = rhythm.usual_amount();
            }
            if rhythm == Rhythm::Breathe {
                a.amount = a.amount.clamp(0.0, 1.0);
            }
            // And one with no time to happen in gets two seconds.
            if rhythm != Rhythm::None && a.period <= 0.0 {
                a.period = 2.0;
            }
            a.kind = rhythm;
        });
    }

    pub(in crate::ui) fn set_easing(&mut self, way: Way, easing: Easing, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if way == Way::In { l.animate_in.easing = easing } else { l.animate_out.easing = easing }
        });
    }

    pub(in crate::ui) fn choose_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    // Relative to the project file when it is beside or
                    // under it, so the project's folder can be moved.
                    let path = match this.doc(cx).file.as_deref().and_then(std::path::Path::parent) {
                        Some(folder) => crate::graphic::stored(folder, &path),
                        None => path,
                    };
                    this.edit_layer(cx, |l| {
                        if let LayerKind::Image { path: p, .. } = &mut l.kind {
                            *p = path;
                        }
                    })
                });
            }
        })
        .detach();
    }
}

/// How `arrange` restacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    Front,
    Forward,
    Backward,
    Back,
}

/// What `align_layers` lines up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineUp {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Layers on the clipboard: marked, so other text is not taken for them.
#[derive(serde::Serialize, serde::Deserialize)]
struct LayerClip {
    airsplice_graphics_layers: Vec<Layer>,
}

/// A layer's text style, if it has text.
/// A paint made a gradient (from its color to clear) or one color (where
/// its gradient started).
fn gradient_or_solid(p: Paint, gradient: bool) -> Paint {
    match (p, gradient) {
        (Paint::Solid(c), true) => Paint::Gradient { from: c, to: crate::graphic::Color { a: 0, ..c }, angle: 0.0 },
        (Paint::Gradient { from, .. }, false) => Paint::Solid(from),
        (same, _) => same,
    }
}

pub(in crate::ui) fn style_mut(l: &mut Layer) -> Option<&mut crate::graphic::TextStyle> {
    match &mut l.kind {
        LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => Some(style),
        _ => None,
    }
}

/// A layer's shadow, on or off: its text's, or a shape's. None for a
/// layer that casts none (a picture, or a line, which is only its stroke).
pub(in crate::ui) fn shadow_mut(l: &mut Layer) -> Option<&mut Option<Shadow>> {
    match &mut l.kind {
        LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => Some(&mut style.shadow),
        LayerKind::Shape { form, shadow, .. } if !form.is_line() => Some(shadow),
        _ => None,
    }
}

/// The shadow `l` casts, if it is on.
pub(in crate::ui) fn shadow_of(l: &Layer) -> Option<Shadow> {
    match &l.kind {
        LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => style.shadow,
        LayerKind::Shape { form, shadow, .. } if !form.is_line() => *shadow,
        _ => None,
    }
}

/// Make `t`'s fields the placeholders its text uses, in order, keeping
/// each one's default.
pub(in crate::ui) fn sync_fields(t: &mut Template) {
    let mut names: Vec<String> = Vec::new();
    for l in &t.layers {
        let text = match &l.kind {
            LayerKind::Text { text, .. } => text.as_str(),
            LayerKind::Ticker { items: TickerItems::Lines(lines), .. } => lines.as_str(),
            _ => continue,
        };
        for f in fields_in(text) {
            if !names.contains(&f) {
                names.push(f);
            }
        }
    }
    let old = std::mem::take(&mut t.fields);
    t.fields = names.into_iter().map(|name| old.iter().find(|f| f.name == name).cloned().unwrap_or(FieldDef { default: name.clone(), name, other: Default::default() })).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_follow_the_placeholders() {
        let mut t = presets::template(Preset::LowerThird, "t".into(), 1920, 1080);
        t.fields[0].default = "Ada".into();
        if let LayerKind::Text { text, .. } = &mut t.layers[3].kind {
            *text = "{Role} at {Company}".into();
        }
        sync_fields(&mut t);
        let names: Vec<_> = t.fields.iter().map(|f| (f.name.as_str(), f.default.as_str())).collect();
        assert_eq!(names, [("Name", "Ada"), ("Role", "Role"), ("Company", "Company")], "Title went; its default with it");
    }
}
