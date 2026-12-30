//! Typed fields: what each holds and applying a typed value, to the
//! project or to a copy of it (what the designer shows as you type). And
//! a text layer edited on the canvas: keys, the mouse, placeholders put in
//! from a menu, and the system's text input (accents, input methods, the
//! emoji picker) arriving through the input handler.

use std::ops::Range;
use std::rc::Rc;

use gpui::{Bounds, ClipboardItem, EntityInputHandler, KeyDownEvent, Pixels, Point, UTF16Selection, point, px, size};

use super::design::{shadow_mut, shadow_of, style_mut, sync_fields};
use crate::graphic::text::escape;
use crate::graphic::{Clock, Color, Form, Frame, Layer, LayerKind, Paint, Project, Rhythm, Template, TickerItems};

use super::*;

/// A number as typed: whole when it is whole.
pub(in crate::ui) fn num(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

/// Seconds as typed, to the hundredth: the nearest `f64` to what was
/// typed, so a file says `0.35` and not what an `f32` makes of it.
fn seconds(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

/// A value typed into a number field: units and a trailing % allowed.
fn number(text: &str, what: &str, min: f32, max: f32) -> Result<f32, String> {
    let t = text.trim().trim_end_matches(|c: char| c.is_alphabetic() || c == '%' || c == '°' || c == '/').trim();
    match t.parse::<f32>() {
        Ok(v) if v.is_finite() && v >= min && v <= max => Ok(v),
        _ => Err(format!("{what}: {min} to {max}")),
    }
}

/// What applying a field changed besides the project's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Applied {
    Project,
    /// A feed's name or sheet: the feeds are read again.
    Feeds,
}

impl Studio {
    /// The text a field holds.
    pub(in crate::ui) fn field_text(&self, field: Field) -> String {
        let layer = self.current_layer();
        let style = layer.and_then(|l| match &l.kind {
            LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => Some(style),
            _ => None,
        });
        let item = self.item.and_then(|i| self.project.rundown.get(i));
        let item_template = item.and_then(|i| self.project.template(&i.template));
        let anim = |w: Way| layer.map(|l| if w == Way::In { l.animate_in } else { l.animate_out });
        match field {
            Field::TemplateName => self.current_template().map(|t| t.name.clone()).unwrap_or_default(),
            Field::LayerName => layer.map(|l| l.name.clone()).unwrap_or_default(),
            Field::X | Field::Y | Field::W | Field::H => match self.layer.and_then(|i| self.layer_box(i)) {
                Some(b) => num(match field {
                    Field::X => b.x,
                    Field::Y => b.y,
                    Field::W => b.w,
                    _ => b.h,
                }),
                None => String::new(),
            },
            Field::Opacity => layer.map(|l| num(l.opacity * 100.0)).unwrap_or_default(),
            Field::Text => match layer.map(|l| &l.kind) {
                Some(LayerKind::Text { text, .. }) => text.clone(),
                _ => String::new(),
            },
            Field::FontSize => style.map(|s| num(s.size)).unwrap_or_default(),
            Field::Tracking => style.map(|s| num(s.tracking)).unwrap_or_default(),
            Field::Color(hue) => self.color(hue).map(Color::hex).unwrap_or_default(),
            Field::ShadowDx => layer.and_then(shadow_of).map(|s| num(s.dx)).unwrap_or_default(),
            Field::ShadowDy => layer.and_then(shadow_of).map(|s| num(s.dy)).unwrap_or_default(),
            Field::ShadowBlur => layer.and_then(shadow_of).map(|s| num(s.blur)).unwrap_or_default(),
            Field::Angle(of) => match layer.and_then(|l| paint_of(l, of)) {
                Some(Paint::Gradient { angle, .. }) => num(*angle),
                _ => String::new(),
            },
            Field::Radius | Field::StrokeWidth | Field::Sides | Field::Inner | Field::Slant => match layer.map(|l| &l.kind) {
                Some(LayerKind::Shape { form, radius, stroke, .. }) => {
                    match (field, form) {
                        (Field::Radius, _) => num(*radius),
                        (Field::StrokeWidth, _) => stroke.map(|s| num(s.width)).unwrap_or_default(),
                        (Field::Sides, Form::Polygon { sides }) | (Field::Sides, Form::Star { points: sides, .. }) => sides.to_string(),
                        (Field::Inner, Form::Star { inner, .. }) => num(inner * 100.0),
                        (Field::Slant, Form::Parallelogram { slant }) => num(*slant),
                        _ => String::new(),
                    }
                }
                _ => String::new(),
            },
            Field::TickerLines | Field::TickerColumn | Field::TickerSpeed | Field::TickerSeparator => match layer.map(|l| &l.kind) {
                Some(LayerKind::Ticker { items, speed, separator, .. }) => match (field, items) {
                    (Field::TickerLines, TickerItems::Lines(l)) => l.clone(),
                    (Field::TickerColumn, TickerItems::Feed(f)) => f.split_once(':').map_or(String::new(), |(_, c)| c.to_string()),
                    (Field::TickerSpeed, _) => num(*speed),
                    (Field::TickerSeparator, _) => separator.clone(),
                    _ => String::new(),
                },
                _ => String::new(),
            },
            Field::ClockFormat | Field::ClockSeconds => match layer.map(|l| &l.kind) {
                Some(LayerKind::Clock { clock, .. }) => match (field, clock) {
                    (Field::ClockFormat, Clock::TimeOfDay { format } | Clock::Countdown { format, .. } | Clock::CountUp { format }) => format.clone(),
                    (Field::ClockSeconds, Clock::Countdown { seconds, .. }) => num(*seconds as f32),
                    _ => String::new(),
                },
                _ => String::new(),
            },
            Field::Duration(w) => anim(w).map(|a| num(a.duration as f32)).unwrap_or_default(),
            Field::Delay(w) => anim(w).map(|a| num(a.delay as f32)).unwrap_or_default(),
            Field::OnAmount => layer.map(|l| num(l.animate_on.amount * 100.0)).unwrap_or_default(),
            Field::OnDistance => layer.map(|l| num(l.animate_on.amount)).unwrap_or_default(),
            Field::OnPeriod => layer.map(|l| num(l.animate_on.period as f32)).unwrap_or_default(),
            Field::OnDelay => layer.map(|l| num(l.animate_on.delay as f32)).unwrap_or_default(),
            Field::FieldDefault(i) => self.current_template().and_then(|t| t.fields.get(i)).map(|f| f.default.clone()).unwrap_or_default(),
            Field::ItemName => item.map(|i| i.name.clone()).unwrap_or_default(),
            Field::ItemLayer => item.map(|i| i.layer.to_string()).unwrap_or_default(),
            Field::ItemHold => item.and_then(|i| i.hold).filter(|h| *h > 0.0).map(|h| num(h as f32)).unwrap_or_default(),
            Field::ItemField(f) => match (item, item_template.and_then(|t| t.fields.get(f))) {
                (Some(i), Some(def)) => i.fields.get(&def.name).cloned().unwrap_or_else(|| def.default.clone()),
                _ => String::new(),
            },
            Field::FeedName(i) => self.project.feeds.get(i).map(|f| f.name.clone()).unwrap_or_default(),
            Field::FeedSheet(i) => self.project.feeds.get(i).map(|f| f.sheet.clone()).unwrap_or_default(),
            Field::OutputName => self.settings.name.clone(),
            Field::OscPort => self.settings.osc_port.to_string(),
            Field::OscAddress => self.settings.osc_address.clone(),
            Field::MscDevice => self.settings.msc_device.to_string(),
        }
    }

    /// A color of the selected layer.
    pub(in crate::ui) fn color(&self, hue: Hue) -> Option<Color> {
        layer_color(self.current_layer()?, hue)
    }

    /// The template in the designer, in `p`.
    fn template_in<'a>(&self, p: &'a mut Project) -> Option<&'a mut Template> {
        let id = self.template.as_deref()?;
        p.templates.iter_mut().find(|t| t.id == id)
    }

    /// Change the selected layer in `p`, then the template's fields follow
    /// its placeholders.
    fn layer_in(&self, p: &mut Project, f: impl FnOnce(&mut Layer)) {
        let Some(ix) = self.layer else { return };
        if let Some(t) = self.template_in(p) {
            if let Some(l) = t.layers.get_mut(ix) {
                f(l);
            }
            sync_fields(t);
        }
    }

    /// Apply `text` to `field` in `p`: what the project gets when it is
    /// set, or the copy the designer draws while it is typed.
    pub(in crate::ui) fn set_field(&self, p: &mut Project, field: Field, text: &str) -> Result<Applied, String> {
        let line = text.trim();
        let big = 100_000.0;
        match field {
            Field::TemplateName => {
                if line.is_empty() {
                    return Err("a template needs a name".into());
                }
                if let Some(t) = self.template_in(p) {
                    t.name = line.to_string();
                }
            }
            Field::LayerName => self.layer_in(p, |l| l.name = line.to_string()),
            Field::X | Field::Y | Field::W | Field::H => {
                // A line can be flat or upright; anything else has some size.
                let is_line = self.current_layer().is_some_and(|l| super::canvas::line_ends(l).is_some());
                let least = match field {
                    Field::W | Field::H if is_line => 0.0,
                    Field::W | Field::H => 1.0,
                    _ => -big,
                };
                let v = number(line, "pixels", least, big)?;
                let Some(from) = self.layer.and_then(|i| self.layer_box(i)) else { return Ok(Applied::Project) };
                let to = match field {
                    Field::X => Frame { x: v, ..from },
                    Field::Y => Frame { y: v, ..from },
                    Field::W => Frame { w: v, ..from },
                    _ => Frame { h: v, ..from },
                };
                self.layer_in(p, |l| super::boxes::place(l, from, to));
            }
            Field::Opacity => {
                let v = number(line, "opacity", 0.0, 100.0)? / 100.0;
                self.layer_in(p, |l| l.opacity = v);
            }
            Field::Text => {
                let t = text.to_string();
                self.layer_in(p, |l| {
                    if let LayerKind::Text { text, .. } = &mut l.kind {
                        *text = t;
                    }
                });
            }
            Field::FontSize => {
                let size = number(line, "size", 1.0, 2000.0)?;
                self.layer_in(p, |l| {
                    if let Some(s) = style_mut(l) {
                        s.size = size;
                    }
                });
            }
            Field::Tracking => {
                // Thousandths of an em: past these, letters sit on each
                // other or a word no longer reads as one.
                let v = number(line, "spacing", -200.0, 1000.0)?;
                self.layer_in(p, |l| {
                    if let Some(s) = style_mut(l) {
                        s.tracking = v;
                    }
                });
            }
            Field::Color(hue) => {
                let c = Color::parse(line).ok_or("a color: #RRGGBBAA (#RRGGBB is opaque)")?;
                self.layer_in(p, |l| set_color(l, hue, c));
            }
            Field::ShadowDx | Field::ShadowDy | Field::ShadowBlur => {
                let v = number(line, "pixels", if field == Field::ShadowBlur { 0.0 } else { -500.0 }, 500.0)?;
                self.layer_in(p, |l| {
                    if let Some(sh) = shadow_mut(l).and_then(|s| s.as_mut()) {
                        match field {
                            Field::ShadowDx => sh.dx = v,
                            Field::ShadowDy => sh.dy = v,
                            _ => sh.blur = v,
                        }
                    }
                });
            }
            Field::Angle(of) => {
                let v = number(line, "angle", -360.0, 360.0)?;
                self.layer_in(p, |l| {
                    if let Some(Paint::Gradient { angle, .. }) = paint_mut(l, of) {
                        *angle = v;
                    }
                });
            }
            Field::Radius | Field::StrokeWidth | Field::Sides | Field::Inner | Field::Slant => {
                let v = match field {
                    Field::Sides => number(line, "sides", 3.0, 100.0)?.round(),
                    Field::Inner => number(line, "inner corners", 5.0, 100.0)? / 100.0,
                    Field::Slant => number(line, "pixels", -big, big)?,
                    _ => number(line, "pixels", 0.0, 2000.0)?,
                };
                self.layer_in(p, |l| {
                    if let LayerKind::Shape { form, radius, stroke, .. } = &mut l.kind {
                        match (field, form) {
                            (Field::Radius, _) => *radius = v,
                            (Field::StrokeWidth, _) => {
                                if let Some(s) = stroke {
                                    s.width = v;
                                }
                            }
                            (Field::Sides, Form::Polygon { sides } | Form::Star { points: sides, .. }) => *sides = v as u32,
                            (Field::Inner, Form::Star { inner, .. }) => *inner = v,
                            (Field::Slant, Form::Parallelogram { slant }) => *slant = v,
                            _ => {}
                        }
                    }
                });
            }
            Field::TickerLines | Field::TickerColumn | Field::TickerSpeed | Field::TickerSeparator => {
                let speed = if field == Field::TickerSpeed { number(line, "speed", 1.0, 5000.0)? } else { 0.0 };
                let (text, line) = (text.to_string(), line.to_string());
                self.layer_in(p, |l| {
                    if let LayerKind::Ticker { items, speed: sp, separator, .. } = &mut l.kind {
                        match field {
                            Field::TickerLines => *items = TickerItems::Lines(text),
                            Field::TickerColumn => {
                                let feed = match items {
                                    TickerItems::Feed(f) => f.split_once(':').map_or(f.clone(), |(n, _)| n.to_string()),
                                    TickerItems::Lines(_) => String::new(),
                                };
                                *items = TickerItems::Feed(format!("{feed}:{line}"));
                            }
                            Field::TickerSpeed => *sp = speed,
                            _ => *separator = text,
                        }
                    }
                });
            }
            Field::ClockFormat | Field::ClockSeconds => {
                let secs = if field == Field::ClockSeconds { number(line, "seconds", 0.0, 359_999.0)? as f64 } else { 0.0 };
                if field == Field::ClockFormat && line.is_empty() {
                    return Err("a format, such as HH:mm".into());
                }
                let format = line.to_string();
                self.layer_in(p, |l| {
                    if let LayerKind::Clock { clock, .. } = &mut l.kind {
                        match (field, clock) {
                            (Field::ClockFormat, Clock::TimeOfDay { format: f } | Clock::Countdown { format: f, .. } | Clock::CountUp { format: f }) => *f = format,
                            (Field::ClockSeconds, Clock::Countdown { seconds, .. }) => *seconds = secs,
                            _ => {}
                        }
                    }
                });
            }
            Field::Duration(w) | Field::Delay(w) => {
                let v = seconds(number(line, "seconds", 0.0, 60.0)?);
                self.layer_in(p, |l| {
                    let a = if w == Way::In { &mut l.animate_in } else { &mut l.animate_out };
                    if matches!(field, Field::Duration(_)) { a.duration = v } else { a.delay = v }
                });
            }
            Field::OnAmount => {
                // A breathe fades at most all the way; a pulse can shrink
                // to nothing or grow to several times its size.
                let breathe = self.template_in(p).and_then(|t| t.layers.get(self.layer?)).is_some_and(|l| l.animate_on.kind == Rhythm::Breathe);
                let v = if breathe { number(line, "percent", 0.0, 100.0)? } else { number(line, "percent", -100.0, 500.0)? };
                self.layer_in(p, |l| l.animate_on.amount = (v as f64 / 100.0) as f32);
            }
            Field::OnDistance => {
                let v = number(line, "pixels", -big, big)?;
                self.layer_in(p, |l| l.animate_on.amount = v);
            }
            Field::OnPeriod => {
                let v = seconds(number(line, "seconds", 0.05, 600.0)?);
                self.layer_in(p, |l| l.animate_on.period = v);
            }
            Field::OnDelay => {
                let v = seconds(number(line, "seconds", 0.0, 60.0)?);
                self.layer_in(p, |l| l.animate_on.delay = v);
            }
            Field::FieldDefault(i) => {
                if let Some(f) = self.template_in(p).and_then(|t| t.fields.get_mut(i)) {
                    f.default = text.to_string();
                }
            }
            Field::ItemName | Field::ItemLayer | Field::ItemHold | Field::ItemField(_) => {
                let Some(ix) = self.item else { return Ok(Applied::Project) };
                let layer = if field == Field::ItemLayer { number(line, "layer", 1.0, 99.0)? as u32 } else { 1 };
                // 0, or nothing, is no out time: it stays on.
                let hold = if field == Field::ItemHold && !line.is_empty() { Some(number(line, "seconds", 0.0, 86_400.0)? as f64).filter(|h| *h > 0.0) } else { None };
                let name = p.rundown.get(ix).and_then(|i| p.template(&i.template)).and_then(|t| match field {
                    Field::ItemField(f) => t.fields.get(f).map(|d| d.name.clone()),
                    _ => None,
                });
                let Some(item) = p.rundown.get_mut(ix) else { return Ok(Applied::Project) };
                match field {
                    Field::ItemName => item.name = line.to_string(),
                    Field::ItemLayer => item.layer = layer,
                    Field::ItemHold => item.hold = hold,
                    _ => {
                        if let Some(name) = name {
                            item.fields.insert(name, text.to_string());
                        }
                    }
                }
            }
            Field::FeedName(i) | Field::FeedSheet(i) => {
                if field == Field::FeedName(i) && (line.is_empty() || line.contains(':') || line.contains('{') || line.contains('}')) {
                    return Err("a feed name, without : { or }".into());
                }
                let Some(feed) = p.feeds.get_mut(i) else { return Ok(Applied::Project) };
                if matches!(field, Field::FeedName(_)) { feed.name = line.to_string() } else { feed.sheet = line.to_string() }
                return Ok(Applied::Feeds);
            }
            Field::OutputName | Field::OscPort | Field::OscAddress | Field::MscDevice => return Err("not part of the project".into()),
        }
        Ok(Applied::Project)
    }

    /// Set `field` to `text`: kept, and one step to undo.
    pub(in crate::ui) fn apply_field(&mut self, field: Field, text: &str, cx: &mut Context<Self>) -> Result<(), String> {
        if matches!(field, Field::OutputName | Field::OscPort | Field::OscAddress | Field::MscDevice) {
            let line = text.trim();
            match field {
                Field::OutputName => self.set_settings(cx, |s| s.name = line.to_string()),
                Field::OscPort => {
                    let port = number(line, "port", 1.0, 65535.0)? as u16;
                    self.set_settings(cx, |s| s.osc_port = port);
                }
                Field::OscAddress => {
                    if !line.is_empty() && line.parse::<std::net::IpAddr>().is_err() {
                        return Err("an address of this computer, such as 127.0.0.1, or empty for every one".into());
                    }
                    self.set_settings(cx, |s| s.osc_address = line.to_string());
                }
                _ => {
                    let d = number(line, "device ID", 0.0, 127.0)? as u8;
                    if (112..127).contains(&d) {
                        return Err("device ID: 0 to 111, or 127 for every device".into());
                    }
                    self.set_settings(cx, |s| s.msc_device = d);
                }
            }
            self.apply_settings(cx);
            return Ok(());
        }
        let mut p = (*self.project).clone();
        let applied = self.set_field(&mut p, field, text)?;
        if p == *self.project {
            return Ok(());
        }
        self.edit_project(cx, |q| *q = p);
        if applied == Applied::Feeds {
            self.reload_feeds(cx);
        }
        let layers = self.current_template().map_or(0, |t| t.layers.len());
        self.layer = self.layer.filter(|l| *l < layers);
        self.changed(cx);
        Ok(())
    }

    /// The project as the designer and Preview draw it: with what is being
    /// typed in a field, and the text being edited on the canvas as written,
    /// placeholders and all.
    pub(in crate::ui) fn design_project(&self) -> std::borrow::Cow<'_, Project> {
        let mut out: Option<Project> = None;
        if let Some((field, text)) = &self.preview {
            let mut p = (*self.project).clone();
            if self.set_field(&mut p, *field, text).is_ok() {
                out = Some(p);
            }
        }
        if let Some(e) = &self.editing {
            let p = out.get_or_insert_with(|| (*self.project).clone());
            let raw = escape(&e.text);
            self.layer_in(p, |l| {
                if let LayerKind::Text { text, .. } = &mut l.kind {
                    *text = raw;
                }
            });
        }
        match out {
            Some(p) => std::borrow::Cow::Owned(p),
            None => std::borrow::Cow::Borrowed(&self.project),
        }
    }

    // Editing text on the canvas.

    /// Edit the selected text layer's text on the canvas, the caret at
    /// `at` (else at the end).
    pub(in crate::ui) fn edit_text(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(LayerKind::Text { text, .. }) = self.current_layer().map(|l| &l.kind) else { return };
        let mut e = Editing::new(Field::Text, text.clone());
        if let Some(at) = at {
            e.move_to(at);
        }
        self.also.clear();
        self.editing = Some(e);
        self.design_stale = true;
        cx.notify();
    }

    /// Done editing: the text is kept, as one step to undo.
    pub(in crate::ui) fn commit_editing(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.editing.take() else { return };
        self.design_stale = true;
        if e.text != self.field_text(e.field)
            && let Err(err) = self.apply_field(e.field, &e.text, cx)
        {
            self.set_notice(err, true);
        }
        cx.notify();
    }

    /// Keys while editing text on the canvas.
    pub(in crate::ui) fn editing_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let Some(editing) = self.editing.as_mut() else { return };
        // Keys an input method is composing with are its own.
        if editing.marked.is_some() {
            return;
        }
        match editing.key(&ks.key, Held::of(&ks.modifiers)) {
            Typed::Done => self.commit_editing(cx),
            Typed::Edited => self.design_stale = true,
            Typed::Ignored => return,
        }
        self.caret_since = self.now();
        cx.stop_propagation();
        cx.notify();
    }

    /// A press on the text being edited, at `at`: one click puts the caret
    /// there, two select a word (or a placeholder), three a paragraph;
    /// with Shift, the selection reaches to it. A drag from there selects
    /// by the same.
    pub(in crate::ui) fn text_mouse_down(&mut self, at: usize, downstream: bool, clicks: usize, shift: bool, cx: &mut Context<Self>) {
        let Some(e) = self.editing.as_mut() else { return };
        if shift {
            let anchor = if e.reversed { e.selection.end } else { e.selection.start };
            e.drag = Some(Drag { by: Unit::Char, from: anchor..anchor });
            e.drag_to(at);
        } else {
            let at = e.snap(at);
            let (by, from) = match clicks {
                0 | 1 => (Unit::Char, at..at),
                2 => (Unit::Word, e.word_at(at)),
                _ => (Unit::Paragraph, e.paragraph_at(at)),
            };
            e.move_to(at);
            e.drag = Some(Drag { by, from });
            e.drag_to(at);
        }
        if e.selection.is_empty() {
            e.downstream = downstream;
        }
        e.goal_x = None;
        self.caret_since = self.now();
        cx.notify();
    }

    pub(in crate::ui) fn text_drag(&mut self, at: usize, downstream: bool, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut().filter(|e| e.drag.is_some()) {
            e.drag_to(at);
            if e.selection.is_empty() {
                e.downstream = downstream;
            }
            cx.notify();
        }
    }

    /// Put `{name}` in at the caret.
    pub(in crate::ui) fn insert_field(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim().replace(['{', '}', ':'], "");
        if name.is_empty() {
            return;
        }
        if self.editing.is_none() {
            self.edit_text(None, cx);
        }
        if let Some(e) = self.editing.as_mut() {
            e.insert(&format!("{{{name}}}"));
            self.design_stale = true;
            cx.notify();
        }
    }

    /// Cut: the selected text being edited, else the selected layers.
    pub(in crate::ui) fn cut(&mut self, _: &CutText, _: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            if self.view == View::Design {
                self.copy_layers(true, cx);
            }
            return;
        }
        let Some(e) = self.editing.as_mut().filter(|e| !e.selection.is_empty()) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(e.selected().to_string()));
        e.cut();
        self.design_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn copy(&mut self, _: &CopyText, _: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            if self.view == View::Design {
                self.copy_layers(false, cx);
            }
            return;
        }
        if let Some(e) = self.editing.as_ref().filter(|e| !e.selection.is_empty()) {
            cx.write_to_clipboard(ClipboardItem::new_string(e.selected().to_string()));
        }
    }

    pub(in crate::ui) fn paste(&mut self, _: &PasteText, _: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_none() {
            if self.view == View::Design {
                self.paste_layers(cx);
            }
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
        if let Some(e) = self.editing.as_mut() {
            e.paste(&text);
            self.design_stale = true;
            cx.notify();
        }
    }

    /// Select All: the text being edited, else every layer.
    pub(in crate::ui) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            e.select_all();
        } else if self.view == View::Design {
            let n = self.current_template().map_or(0, |t| t.layers.len());
            let all: Vec<usize> = (0..n).filter(|i| self.current_template().is_some_and(|t| !t.layers[*i].locked && !t.layers[*i].hidden)).collect();
            self.layer = all.last().copied();
            self.also = all.into_iter().filter(|i| Some(*i) != self.layer).collect();
        }
        cx.notify();
    }

    pub(in crate::ui) fn character_palette(&mut self, _: &ShowCharacterPalette, window: &mut Window, _: &mut Context<Self>) {
        window.show_character_palette();
    }

    /// Where the text being edited is drawn, from the renderer: called
    /// when the canvas is drawn.
    pub(in crate::ui) fn lay_out_editing(&mut self, origin: Point<Pixels>, scale: f32) {
        let Some(layer) = self.current_layer().cloned() else { return };
        let LayerKind::Text { style, .. } = &layer.kind else { return };
        let Some(e) = self.editing.as_ref() else { return };
        let b = self.layer.map_or(layer.frame, |i| self.box_of(i, &layer));
        let geometry = self.measure.text_geometry(&e.text, style, b.w, b.h);
        let origin = origin + point(px(b.x * scale), px(b.y * scale));
        if let Some(e) = self.editing.as_mut() {
            e.layout = Some(Rc::new(CanvasText { geometry, scale, origin }));
        }
    }
}

/// A paint of `layer`: none when it has no such paint (an outline that
/// is off).
pub(in crate::ui) fn paint_of(layer: &Layer, of: PaintOf) -> Option<&Paint> {
    match (&layer.kind, of) {
        (LayerKind::Shape { fill, .. }, PaintOf::Fill) => Some(fill),
        (LayerKind::Shape { stroke: Some(s), .. }, PaintOf::Stroke) => Some(&s.paint),
        (LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. }, PaintOf::Text) => Some(&style.fill),
        _ => None,
    }
}

pub(in crate::ui) fn paint_mut(layer: &mut Layer, of: PaintOf) -> Option<&mut Paint> {
    match (&mut layer.kind, of) {
        (LayerKind::Shape { fill, .. }, PaintOf::Fill) => Some(fill),
        (LayerKind::Shape { stroke: Some(s), .. }, PaintOf::Stroke) => Some(&mut s.paint),
        (LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. }, PaintOf::Text) => Some(&mut style.fill),
        _ => None,
    }
}

/// A color of `layer`.
pub(in crate::ui) fn layer_color(layer: &Layer, hue: Hue) -> Option<Color> {
    match hue {
        Hue::Shadow => shadow_of(layer).map(|s| s.color),
        Hue::Paint(of) => paint_of(layer, of).map(|p| paint_end(p, false)),
        Hue::PaintTo(of) => match paint_of(layer, of) {
            Some(Paint::Gradient { to, .. }) => Some(*to),
            _ => None,
        },
    }
}

/// A place in `text` counted in UTF-16 code units, as the system's input
/// methods count, as a byte offset.
fn from_utf16(text: &str, at: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        if units >= at {
            return i;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn to_utf16(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].chars().map(char::len_utf16).sum()
}

fn range_from_utf16(text: &str, r: &Range<usize>) -> Range<usize> {
    from_utf16(text, r.start)..from_utf16(text, r.end.max(r.start))
}

fn range_to_utf16(text: &str, r: &Range<usize>) -> Range<usize> {
    to_utf16(text, r.start)..to_utf16(text, r.end)
}

/// The system's text input into the text being edited on the canvas.
impl EntityInputHandler for Studio {
    fn text_for_range(&mut self, range: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let e = self.editing.as_ref()?;
        let r = range_from_utf16(&e.text, &range);
        actual.replace(range_to_utf16(&e.text, &r));
        Some(e.text[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let e = self.editing.as_ref()?;
        Some(UTF16Selection { range: range_to_utf16(&e.text, &e.selection), reversed: e.reversed })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let e = self.editing.as_ref()?;
        e.marked.as_ref().map(|m| range_to_utf16(&e.text, m))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            e.marked = None;
        }
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.editing.as_mut() else { return };
        if let Some(r) = range {
            let r = range_from_utf16(&e.text, &r);
            e.marked = None;
            e.selection = r;
        }
        e.type_text(text);
        self.design_stale = true;
        self.caret_since = self.now();
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, selected: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.editing.as_mut() else { return };
        let range = range.map(|r| range_from_utf16(&e.text, &r));
        let selected = selected.map(|s| range_from_utf16(text, &s));
        e.compose(range, text, selected);
        self.design_stale = true;
        cx.notify();
    }

    fn bounds_for_range(&mut self, range: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let e = self.editing.as_ref()?;
        let l = e.layout.as_ref()?;
        let r = range_from_utf16(&e.text, &range);
        let (a, b) = (l.position(r.start, false), l.position(r.end, false));
        let width = if b.y == a.y { (b.x - a.x).max(px(1.)) } else { px(1.) };
        Some(Bounds::new(l.origin + a, size(width, l.line_height())))
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let e = self.editing.as_ref()?;
        let l = e.layout.as_ref()?;
        let (at, _) = l.index_at(point(p.x - l.origin.x, p.y - l.origin.y), e.text.len());
        Some(to_utf16(&e.text, at))
    }
}

/// Set one of a layer's colors.
pub(in crate::ui) fn set_color(l: &mut Layer, hue: Hue, c: Color) {
    match hue {
        Hue::Shadow => {
            if let Some(s) = shadow_mut(l).and_then(|s| s.as_mut()) {
                s.color = c;
            }
        }
        Hue::Paint(of) => {
            if let Some(p) = paint_mut(l, of) {
                set_paint_end(p, false, c);
            }
        }
        Hue::PaintTo(of) => {
            if let Some(p) = paint_mut(l, of) {
                set_paint_end(p, true, c);
            }
        }
    }
}

/// A paint's color, or one end of its gradient (`to` the end it goes to).
fn paint_end(p: &Paint, to: bool) -> Color {
    match *p {
        Paint::Solid(c) => c,
        Paint::Gradient { from, to: end, .. } => {
            if to {
                end
            } else {
                from
            }
        }
    }
}

fn set_paint_end(p: &mut Paint, to: bool, c: Color) {
    match p {
        Paint::Solid(col) if !to => *col = c,
        Paint::Gradient { to: end, .. } if to => *end = c,
        Paint::Gradient { from, .. } if !to => *from = c,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_and_read_as_typed() {
        assert_eq!((num(12.0), num(0.5), num(1.0 / 3.0)), ("12".to_string(), "0.5".to_string(), "0.33".to_string()));
        assert_eq!((number("12px", "x", 0.0, 99.0), number(" 50 % ", "x", 0.0, 99.0), number("2.5 s", "x", 0.0, 9.0), number("90°", "x", 0.0, 360.0)), (Ok(12.0), Ok(50.0), Ok(2.5), Ok(90.0)));
        assert!(number("abc", "x", 0.0, 1.0).is_err() && number("7", "x", 0.0, 1.0).is_err());
    }

    #[test]
    fn utf16_places_are_bytes_and_back() {
        let t = "a😀é";
        assert_eq!((from_utf16(t, 1), from_utf16(t, 3), from_utf16(t, 4), from_utf16(t, 99)), (1, 5, 7, 7));
        assert_eq!((to_utf16(t, 1), to_utf16(t, 5), to_utf16(t, 7)), (1, 3, 4));
    }
}
