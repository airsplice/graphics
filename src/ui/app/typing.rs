//! Typed fields: what each shows, keys typed into one, and applying what
//! was typed. A value that does not fit is refused, with the reason in
//! the status bar.

use gpui::KeyDownEvent;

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

    /// What a field shows: the typed text while typing in it.
    pub(in crate::ui) fn field_shown(&self, field: Field) -> (String, bool) {
        match &self.editing {
            Some(e) if e.field == field => (e.text.clone(), true),
            _ => (self.field_text(field), false),
        }
    }

    pub(in crate::ui) fn start_editing(&mut self, field: Field, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.editing = Some(Editing::new(field, self.field_text(field)));
        cx.notify();
    }

    /// Keys typed into the field being edited.
    pub(in crate::ui) fn editing_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
            return;
        }
        let Some(editing) = self.editing.as_mut() else { return };
        match editing.key(&ks.key, ks.modifiers.shift, ks.key_char.as_deref()) {
            Typed::Commit | Typed::Next => self.commit_editing(cx),
            Typed::Cancel => self.editing = None,
            Typed::Edited => {}
            Typed::Ignored => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Apply what was typed.
    pub(in crate::ui) fn commit_editing(&mut self, cx: &mut Context<Self>) {
        let Some(Editing { field, text }) = self.editing.take() else { return };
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
}
