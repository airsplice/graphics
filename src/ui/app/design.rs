//! The designer: templates, their layers, and each layer's settings.
//!
//! A template's fields are the placeholders its text uses: typing
//! `{Name}` into a layer adds a field Name, and a field no layer uses any
//! more goes. Each keeps its default.

use crate::graphic::presets::{self, Preset};
use crate::graphic::text::fields_in;
use crate::graphic::{Align, Clock, Easing, FieldDef, Fit, Layer, LayerKind, Motion, Paint, Shadow, Template, TickerItems, VAlign};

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
        let Some(t) = self.project.templates.iter_mut().find(|t| t.id == id) else { return };
        f(t);
        sync_fields(t);
        self.layer = self.layer.filter(|l| *l < t.layers.len());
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
        self.template = Some(id.to_string());
        self.layer = None;
        self.design_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn select_layer(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.layer = ix;
        cx.notify();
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
        self.project.templates.push(t);
        self.template = Some(id);
        self.layer = None;
        self.changed(cx);
    }

    pub(in crate::ui) fn duplicate_template(&mut self, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some(mut t) = self.current_template().cloned() else { return };
        t.id = self.project.next_template_id();
        t.name = format!("{} copy", t.name);
        self.template = Some(t.id.clone());
        self.project.templates.push(t);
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
        self.project.templates.retain(|t| t.id != id);
        self.template = self.project.templates.get(at.min(self.project.templates.len().saturating_sub(1))).map(|t| t.id.clone());
        self.layer = None;
        self.changed(cx);
    }

    /// Add a layer of `kind` ("text", "shape", "image", "ticker", "clock")
    /// on top, and select it.
    pub(in crate::ui) fn add_layer(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let layer = presets::new_layer(kind, self.project.width, self.project.height);
        let mut at = 0;
        self.edit_template(cx, |t| {
            t.layers.push(layer);
            at = t.layers.len() - 1;
        });
        self.layer = Some(at);
    }

    pub(in crate::ui) fn delete_layer(&mut self, cx: &mut Context<Self>) {
        let Some(l) = self.layer else { return };
        self.edit_template(cx, |t| {
            if l < t.layers.len() {
                t.layers.remove(l);
            }
        });
        self.layer = None;
    }

    /// Move the selected layer up (towards the top, `by` 1) or down.
    pub(in crate::ui) fn move_layer(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(l) = self.layer else { return };
        let mut to = l;
        self.edit_template(cx, |t| {
            let target = l as isize + by;
            if target >= 0 && (target as usize) < t.layers.len() {
                t.layers.swap(l, target as usize);
                to = target as usize;
            }
        });
        self.layer = Some(to);
    }

    pub(in crate::ui) fn set_align(&mut self, align: Align, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.align = align;
            }
        });
    }

    pub(in crate::ui) fn set_valign(&mut self, valign: VAlign, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let Some(s) = style_mut(l) {
                s.valign = valign;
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
            if let Some(s) = style_mut(l) {
                s.shadow = match s.shadow {
                    Some(_) => None,
                    None => Some(Shadow { color: crate::graphic::Color { a: 160, ..crate::graphic::Color::BLACK }, dx: 2.0, dy: 2.0, blur: 4.0 }),
                };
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
    pub(in crate::ui) fn set_gradient(&mut self, gradient: bool, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let LayerKind::Shape { fill, .. } = &mut l.kind {
                *fill = match (*fill, gradient) {
                    (Paint::Solid(c), true) => Paint::Gradient { from: c, to: crate::graphic::Color { a: 0, ..c }, angle: 0.0 },
                    (Paint::Gradient { from, .. }, false) => Paint::Solid(from),
                    (same, _) => same,
                };
            }
        });
    }

    pub(in crate::ui) fn toggle_stroke(&mut self, cx: &mut Context<Self>) {
        self.edit_layer(cx, |l| {
            if let LayerKind::Shape { stroke, .. } = &mut l.kind {
                *stroke = match stroke {
                    Some(_) => None,
                    None => Some(crate::graphic::Stroke { color: crate::graphic::Color::WHITE, width: 2.0 }),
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

/// A layer's text style, if it has text.
pub(in crate::ui) fn style_mut(l: &mut Layer) -> Option<&mut crate::graphic::TextStyle> {
    match &mut l.kind {
        LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => Some(style),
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
    t.fields = names.into_iter().map(|name| old.iter().find(|f| f.name == name).cloned().unwrap_or(FieldDef { default: name.clone(), name })).collect();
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
