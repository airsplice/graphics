//! Typed fields: what each shows, keys typed into one, and applying what
//! was typed. A value that does not fit is refused, with the reason in
//! the status bar.

use std::ops::Range;
use std::rc::Rc;

use gpui::{Bounds, ClipboardItem, EntityInputHandler, KeyDownEvent, Pixels, Point, UTF16Selection, point, px, size};

use super::design::style_mut;
use crate::graphic::{Clock, Color, LayerKind, Paint, TickerItems};

use super::*;

/// A number as typed: whole when it is whole.
fn num(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

impl Studio {
    /// The text a field holds when not being typed in.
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
            Field::X => layer.map(|l| num(l.frame.x)).unwrap_or_default(),
            Field::Y => layer.map(|l| num(l.frame.y)).unwrap_or_default(),
            Field::W => layer.map(|l| num(l.frame.w)).unwrap_or_default(),
            Field::H => layer.map(|l| num(l.frame.h)).unwrap_or_default(),
            Field::Opacity => layer.map(|l| num(l.opacity * 100.0)).unwrap_or_default(),
            Field::Text => match layer.map(|l| &l.kind) {
                Some(LayerKind::Text { text, .. }) => text.clone(),
                _ => String::new(),
            },
            Field::Font => style.map(|s| s.font.clone()).unwrap_or_default(),
            Field::FontSize => style.map(|s| num(s.size)).unwrap_or_default(),
            Field::Weight => style.map(|s| s.weight.to_string()).unwrap_or_default(),
            Field::Color(hue) => self.color(hue).map(Color::hex).unwrap_or_default(),
            Field::ShadowDx => style.and_then(|s| s.shadow).map(|s| num(s.dx)).unwrap_or_default(),
            Field::ShadowDy => style.and_then(|s| s.shadow).map(|s| num(s.dy)).unwrap_or_default(),
            Field::ShadowBlur => style.and_then(|s| s.shadow).map(|s| num(s.blur)).unwrap_or_default(),
            Field::Radius | Field::StrokeWidth | Field::Angle => match layer.map(|l| &l.kind) {
                Some(LayerKind::Shape { fill, radius, stroke }) => match field {
                    Field::Radius => num(*radius),
                    Field::StrokeWidth => stroke.map(|s| num(s.width)).unwrap_or_default(),
                    _ => match fill {
                        Paint::Gradient { angle, .. } => num(*angle),
                        Paint::Solid(_) => String::new(),
                    },
                },
                _ => String::new(),
            },
            Field::ImagePath => match layer.map(|l| &l.kind) {
                Some(LayerKind::Image { path, .. }) => path.display().to_string(),
                _ => String::new(),
            },
            Field::TickerLines | Field::TickerFeed | Field::TickerSpeed | Field::TickerSeparator => match layer.map(|l| &l.kind) {
                Some(LayerKind::Ticker { items, speed, separator, .. }) => match (field, items) {
                    (Field::TickerLines, TickerItems::Lines(l)) => l.clone(),
                    (Field::TickerFeed, TickerItems::Feed(f)) => f.clone(),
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
            Field::FieldDefault(i) => self.current_template().and_then(|t| t.fields.get(i)).map(|f| f.default.clone()).unwrap_or_default(),
            Field::ItemName => item.map(|i| i.name.clone()).unwrap_or_default(),
            Field::ItemLayer => item.map(|i| i.layer.to_string()).unwrap_or_default(),
            Field::ItemHold => item.and_then(|i| i.hold).map(|h| num(h as f32)).unwrap_or_default(),
            Field::ItemField(f) => match (item, item_template.and_then(|t| t.fields.get(f))) {
                (Some(i), Some(def)) => i.fields.get(&def.name).cloned().unwrap_or_else(|| def.default.clone()),
                _ => String::new(),
            },
            Field::FeedName(i) => self.project.feeds.get(i).map(|f| f.name.clone()).unwrap_or_default(),
            Field::FeedSheet(i) => self.project.feeds.get(i).map(|f| f.sheet.clone()).unwrap_or_default(),
            Field::OutputName => self.settings.name.clone(),
            Field::OscPort => self.settings.osc_port.to_string(),
            Field::MscDevice => self.settings.msc_device.to_string(),
        }
    }

    /// A color of the selected layer.
    pub(in crate::ui) fn color(&self, hue: Hue) -> Option<Color> {
        let layer = self.current_layer()?;
        match (&layer.kind, hue) {
            (LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. }, Hue::Text) => Some(style.color),
            (LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. }, Hue::Shadow) => style.shadow.map(|s| s.color),
            (LayerKind::Shape { fill: Paint::Solid(c), .. }, Hue::Fill) => Some(*c),
            (LayerKind::Shape { fill: Paint::Gradient { from, .. }, .. }, Hue::Fill | Hue::GradientFrom) => Some(*from),
            (LayerKind::Shape { fill: Paint::Gradient { to, .. }, .. }, Hue::GradientTo) => Some(*to),
            (LayerKind::Shape { stroke: Some(s), .. }, Hue::Stroke) => Some(s.color),
            _ => None,
        }
    }

    /// The field being typed in, if it is `field`.
    pub(in crate::ui) fn editing_in(&self, field: Field) -> Option<&Editing> {
        self.editing.as_ref().filter(|e| e.field == field)
    }

    /// Type in `field`, the caret at the end of its text.
    #[cfg(test)]
    pub(in crate::ui) fn start_editing(&mut self, field: Field, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.editing = Some(Editing::new(field, self.field_text(field)));
        cx.notify();
    }

    /// Keys typed into the field being edited.
    pub(in crate::ui) fn editing_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let Some(editing) = self.editing.as_mut() else { return };
        // Keys an input method is composing with are its own.
        if editing.marked.is_some() {
            return;
        }
        match editing.key(&ks.key, Held::of(&ks.modifiers)) {
            Typed::Commit => self.commit_editing(cx),
            Typed::Next => self.tab(false, cx),
            Typed::Prev => self.tab(true, cx),
            Typed::Cancel => self.editing = None,
            Typed::Edited => {}
            Typed::Ignored => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Tab: apply what was typed, then type in the next field drawn (or
    /// the one before), all of it selected.
    fn tab(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(from) = self.editing.as_ref().map(|e| e.field) else { return };
        self.commit_editing(cx);
        let order = &self.field_order;
        if let Some(i) = order.iter().position(|f| *f == from) {
            let n = order.len();
            let to = order[if back { (i + n - 1) % n } else { (i + 1) % n }];
            self.editing = Some(Editing::selecting_all(to, self.field_text(to)));
        }
        cx.notify();
    }

    /// A press in a field, at `at` in its text: one click puts the caret
    /// there, two select a word, three a paragraph; with Shift, the
    /// selection reaches to it. A drag from there selects by the same.
    pub(in crate::ui) fn field_mouse_down(&mut self, field: Field, at: usize, downstream: bool, clicks: usize, shift: bool, cx: &mut Context<Self>) {
        let same = self.editing_in(field).is_some();
        if !same {
            self.commit_editing(cx);
            self.editing = Some(Editing::new(field, self.field_text(field)));
        }
        let Some(e) = self.editing.as_mut() else { return };
        if shift && same {
            let anchor = if e.reversed { e.selection.end } else { e.selection.start };
            e.drag = Some(Drag { by: Unit::Char, from: anchor..anchor });
            e.drag_to(at);
        } else {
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
        cx.notify();
    }

    /// Whether a drag is selecting in `field`.
    pub(in crate::ui) fn dragging_in(&self, field: Field) -> bool {
        self.editing_in(field).is_some_and(|e| e.drag.is_some())
    }

    pub(in crate::ui) fn field_drag(&mut self, at: usize, downstream: bool, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            e.drag_to(at);
            if e.selection.is_empty() {
                e.downstream = downstream;
            }
            cx.notify();
        }
    }

    pub(in crate::ui) fn field_mouse_up(&mut self) {
        if let Some(e) = self.editing.as_mut() {
            e.drag = None;
        }
    }

    /// A field was drawn: where Tab goes, and for the one being typed in,
    /// where its text is and how far it is scrolled.
    pub(in crate::ui) fn field_drawn(&mut self, field: Field, layout: Rc<FieldLayout>, scroll: Option<Pixels>) {
        if !self.field_order.contains(&field) {
            self.field_order.push(field);
        }
        if let Some(e) = self.editing.as_mut().filter(|e| e.field == field) {
            e.layout = Some(layout);
            if let Some(s) = scroll {
                e.scroll = s;
            }
        }
    }

    pub(in crate::ui) fn cut(&mut self, _: &CutText, _: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.editing.as_mut().filter(|e| !e.selection.is_empty()) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(e.selected().to_string()));
        e.cut();
        cx.notify();
    }

    pub(in crate::ui) fn copy(&mut self, _: &CopyText, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_ref().filter(|e| !e.selection.is_empty()) {
            cx.write_to_clipboard(ClipboardItem::new_string(e.selected().to_string()));
        }
    }

    pub(in crate::ui) fn paste(&mut self, _: &PasteText, _: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
        if let Some(e) = self.editing.as_mut() {
            e.paste(&text);
            cx.notify();
        }
    }

    pub(in crate::ui) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            e.select_all();
            cx.notify();
        }
    }

    pub(in crate::ui) fn character_palette(&mut self, _: &ShowCharacterPalette, window: &mut Window, _: &mut Context<Self>) {
        window.show_character_palette();
    }

    /// Apply what was typed.
    pub(in crate::ui) fn commit_editing(&mut self, cx: &mut Context<Self>) {
        let Some(Editing { field, text, .. }) = self.editing.take() else { return };
        if text == self.field_text(field) {
            if self.invalid == Some(field) {
                self.invalid = None;
            }
            cx.notify();
            return;
        }
        match self.apply_field(field, &text, cx) {
            Ok(()) => {
                if self.invalid == Some(field) {
                    self.invalid = None;
                }
            }
            Err(e) => {
                self.invalid = Some(field);
                self.set_notice(e, true);
            }
        }
        cx.notify();
    }

    fn apply_field(&mut self, field: Field, text: &str, cx: &mut Context<Self>) -> Result<(), String> {
        fn number(text: &str, what: &str, min: f32, max: f32) -> Result<f32, String> {
            match text.trim().trim_end_matches(['%', 's', 'x']).trim().parse::<f32>() {
                Ok(v) if v.is_finite() && v >= min && v <= max => Ok(v),
                _ => Err(format!("{what}: {min} to {max}")),
            }
        }
        let line = text.trim();
        let big = 100_000.0;
        match field {
            Field::TemplateName => {
                if line.is_empty() {
                    return Err("a template needs a name".into());
                }
                let name = line.to_string();
                self.edit_template(cx, |t| t.name = name);
            }
            Field::LayerName => {
                let name = line.to_string();
                self.edit_layer(cx, |l| l.name = name);
            }
            Field::X | Field::Y | Field::W | Field::H => {
                let v = number(line, "pixels", if matches!(field, Field::W | Field::H) { 1.0 } else { -big }, big)?;
                self.edit_layer(cx, |l| match field {
                    Field::X => l.frame.x = v,
                    Field::Y => l.frame.y = v,
                    Field::W => l.frame.w = v,
                    _ => l.frame.h = v,
                });
            }
            Field::Opacity => {
                let v = number(line, "opacity", 0.0, 100.0)? / 100.0;
                self.edit_layer(cx, |l| l.opacity = v);
            }
            Field::Text => {
                let t = text.to_string();
                self.edit_layer(cx, |l| {
                    if let LayerKind::Text { text, .. } = &mut l.kind {
                        *text = t;
                    }
                });
            }
            Field::Font | Field::FontSize | Field::Weight => {
                let size = if field == Field::FontSize { number(line, "size", 1.0, 2000.0)? } else { 0.0 };
                let weight = if field == Field::Weight { number(line, "weight", 100.0, 900.0)? as u16 } else { 0 };
                let font = line.to_string();
                self.edit_layer(cx, |l| {
                    if let Some(s) = style_mut(l) {
                        match field {
                            Field::Font => s.font = font,
                            Field::FontSize => s.size = size,
                            _ => s.weight = weight,
                        }
                    }
                });
            }
            Field::Color(hue) => {
                let c = Color::parse(line).ok_or("a color: #RRGGBB, or #RRGGBBAA with alpha")?;
                self.edit_layer(cx, |l| set_color(l, hue, c));
            }
            Field::ShadowDx | Field::ShadowDy | Field::ShadowBlur => {
                let v = number(line, "pixels", if field == Field::ShadowBlur { 0.0 } else { -500.0 }, 500.0)?;
                self.edit_layer(cx, |l| {
                    if let Some(sh) = style_mut(l).and_then(|s| s.shadow.as_mut()) {
                        match field {
                            Field::ShadowDx => sh.dx = v,
                            Field::ShadowDy => sh.dy = v,
                            _ => sh.blur = v,
                        }
                    }
                });
            }
            Field::Radius | Field::StrokeWidth | Field::Angle => {
                let v = if field == Field::Angle { number(line, "angle", -360.0, 360.0)? } else { number(line, "pixels", 0.0, 2000.0)? };
                self.edit_layer(cx, |l| {
                    if let LayerKind::Shape { fill, radius, stroke } = &mut l.kind {
                        match field {
                            Field::Radius => *radius = v,
                            Field::StrokeWidth => {
                                if let Some(s) = stroke {
                                    s.width = v;
                                }
                            }
                            _ => {
                                if let Paint::Gradient { angle, .. } = fill {
                                    *angle = v;
                                }
                            }
                        }
                    }
                });
            }
            Field::ImagePath => {
                let path = std::path::PathBuf::from(line);
                self.edit_layer(cx, |l| {
                    if let LayerKind::Image { path: p, .. } = &mut l.kind {
                        *p = path;
                    }
                });
            }
            Field::TickerLines | Field::TickerFeed | Field::TickerSpeed | Field::TickerSeparator => {
                if field == Field::TickerFeed && !line.is_empty() && !line.contains(':') {
                    return Err("a feed and column: Headlines:A".into());
                }
                let speed = if field == Field::TickerSpeed { number(line, "speed", 1.0, 5000.0)? } else { 0.0 };
                let value = if field == Field::TickerSeparator { text.to_string() } else { line.to_string() };
                let lines = text.to_string();
                self.edit_layer(cx, |l| {
                    if let LayerKind::Ticker { items, speed: sp, separator, .. } = &mut l.kind {
                        match field {
                            Field::TickerLines => *items = TickerItems::Lines(lines),
                            Field::TickerFeed => *items = TickerItems::Feed(value),
                            Field::TickerSpeed => *sp = speed,
                            _ => *separator = value,
                        }
                    }
                });
            }
            Field::ClockFormat | Field::ClockSeconds => {
                let secs = if field == Field::ClockSeconds { number(line, "seconds", 0.0, 359_999.0)? as f64 } else { 0.0 };
                let format = line.to_string();
                if field == Field::ClockFormat && format.is_empty() {
                    return Err("a format, such as HH:mm".into());
                }
                self.edit_layer(cx, |l| {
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
                let v = number(line, "seconds", 0.0, 60.0)? as f64;
                self.edit_layer(cx, |l| {
                    let a = if w == Way::In { &mut l.animate_in } else { &mut l.animate_out };
                    if matches!(field, Field::Duration(_)) { a.duration = v } else { a.delay = v }
                });
            }
            Field::FieldDefault(i) => {
                let v = text.to_string();
                self.edit_template(cx, |t| {
                    if let Some(f) = t.fields.get_mut(i) {
                        f.default = v;
                    }
                });
            }
            Field::ItemName | Field::ItemLayer | Field::ItemHold | Field::ItemField(_) => {
                let Some(ix) = self.item else { return Ok(()) };
                let layer = if field == Field::ItemLayer { number(line, "layer", 1.0, 99.0)? as u32 } else { 1 };
                let hold = if field == Field::ItemHold && !line.is_empty() { Some(number(line, "seconds", 0.0, 86_400.0)? as f64) } else { None };
                let name = self.item.and_then(|i| self.project.rundown.get(i)).and_then(|i| self.project.template(&i.template)).and_then(|t| match field {
                    Field::ItemField(f) => t.fields.get(f).map(|d| d.name.clone()),
                    _ => None,
                });
                let Some(item) = self.project.rundown.get_mut(ix) else { return Ok(()) };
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
                self.changed(cx);
            }
            Field::FeedName(i) | Field::FeedSheet(i) => {
                if field == Field::FeedName(i) && (line.is_empty() || line.contains(':') || line.contains('{') || line.contains('}')) {
                    return Err("a feed name, without : { or }".into());
                }
                let Some(feed) = self.project.feeds.get_mut(i) else { return Ok(()) };
                if matches!(field, Field::FeedName(_)) { feed.name = line.to_string() } else { feed.sheet = line.to_string() }
                self.reload_feeds();
                self.changed(cx);
            }
            Field::OutputName | Field::OscPort | Field::MscDevice => {
                match field {
                    Field::OutputName => self.settings.name = line.to_string(),
                    Field::OscPort => self.settings.osc_port = number(line, "port", 1.0, 65535.0)? as u16,
                    _ => {
                        let d = number(line, "device ID", 0.0, 127.0)? as u8;
                        if (112..127).contains(&d) {
                            return Err("device ID: 0 to 111, or 127 for every device".into());
                        }
                        self.settings.msc_device = d;
                    }
                }
                self.apply_settings(cx);
            }
        }
        Ok(())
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

/// The system's text input (typing, accents, input methods, the emoji
/// picker) into the field being typed in.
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
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, selected: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.editing.as_mut() else { return };
        let range = range.map(|r| range_from_utf16(&e.text, &r));
        let selected = selected.map(|s| range_from_utf16(text, &s));
        e.compose(range, text, selected);
        cx.notify();
    }

    fn bounds_for_range(&mut self, range: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let e = self.editing.as_ref()?;
        let l = e.layout.as_ref()?;
        let r = range_from_utf16(&e.text, &range);
        let (a, b) = (l.position(r.start, false), l.position(r.end, false));
        let width = if b.y == a.y { (b.x - a.x).max(px(1.)) } else { px(1.) };
        Some(Bounds::new(l.origin + a, size(width, l.line_height)))
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let e = self.editing.as_ref()?;
        let l = e.layout.as_ref()?;
        let (at, _) = l.index_at(point(p.x - l.origin.x, p.y - l.origin.y), e.text.len());
        Some(to_utf16(&e.text, at))
    }
}

/// Set one of a layer's colors.
fn set_color(l: &mut crate::graphic::Layer, hue: Hue, c: Color) {
    match (&mut l.kind, hue) {
        (LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. }, Hue::Text) => style.color = c,
        (LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. }, Hue::Shadow) => {
            if let Some(s) = style.shadow.as_mut() {
                s.color = c;
            }
        }
        (LayerKind::Shape { fill: Paint::Solid(col), .. }, Hue::Fill) => *col = c,
        (LayerKind::Shape { fill: Paint::Gradient { from, .. }, .. }, Hue::Fill | Hue::GradientFrom) => *from = c,
        (LayerKind::Shape { fill: Paint::Gradient { to, .. }, .. }, Hue::GradientTo) => *to = c,
        (LayerKind::Shape { stroke: Some(s), .. }, Hue::Stroke) => s.color = c,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_typed() {
        assert_eq!((num(12.0), num(0.5), num(1.0 / 3.0)), ("12".to_string(), "0.5".to_string(), "0.33".to_string()));
    }

    #[test]
    fn utf16_places_are_bytes_and_back() {
        let t = "a😀é";
        // a: 1 unit, 1 byte; 😀: 2 units, 4 bytes; é: 1 unit, 2 bytes.
        assert_eq!((from_utf16(t, 1), from_utf16(t, 3), from_utf16(t, 4), from_utf16(t, 99)), (1, 5, 7, 7));
        assert_eq!((to_utf16(t, 1), to_utf16(t, 5), to_utf16(t, 7)), (1, 3, 4));
    }
}
