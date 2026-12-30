//! Playout: what is on air, and the scene it makes at each moment.
//!
//! Items go on air on their playout layer (1 at the bottom). Taking an
//! item puts it on its layer; one already there goes out as the new one
//! comes in, and other layers stay, unless the item clears them all (a
//! full-screen). Taking out plays each graphic layer's out animation, then
//! it is gone. An item with a hold time goes out by itself that long after
//! it is fully in. Between coming in and going out a layer can play an
//! on-air animation, once or round and round, which goes on through its
//! out so that taking the graphic out never makes it jump.
//!
//! A graphic on air keeps what it was taken with, its template and its
//! field values: editing the item or the template changes what the next
//! take shows, and Update puts both as they are now into the graphic on
//! air, in place, without playing it in again. So a drag half done in the
//! designer, or an undo, never shows on program.
//!
//! Every function takes the time (`now`, in seconds) rather than reading a
//! clock, so playout is exact and testable.

mod clock;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::graphic::text::{Data, fill};
use crate::graphic::{Cycle, Frame, Item, LayerKind, Motion, OnTake, Project, Rhythm, Template, TickerItems};
use crate::render::{Content, Drawn, Look, Scene};

pub use clock::{format, read as read_clock};

/// An item on air.
#[derive(Clone, Debug, PartialEq)]
pub struct OnAir {
    pub item: u32,
    /// When it was taken.
    pub taken: f64,
    /// When it was taken out, while it is going.
    pub out: Option<f64>,
    /// The item's field values it was taken (or last updated) with.
    pub fields: BTreeMap<String, String>,
    /// Its template as it was then; none if the project had none by that
    /// name, which draws nothing.
    pub template: Option<Arc<Template>>,
}

/// Where an item on air is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    In,
    On,
    Out,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playout {
    /// By playout layer: what is there, oldest first (those going out, then
    /// the one on air).
    layers: BTreeMap<u32, Vec<OnAir>>,
}

impl Playout {
    /// Take rundown entry `ix` (from 0) to air.
    pub fn take(&mut self, project: &Project, ix: usize, now: f64) {
        let Some(item) = project.rundown.get(ix) else { return };
        self.take_item(item, project.template(&item.template), now);
    }

    /// Take `item` to air, as it is given: its layer, what it does to the
    /// others, its field values, and `template` as it is now.
    pub fn take_item(&mut self, item: &Item, template: Option<&Template>, now: f64) {
        match item.on_take {
            OnTake::Replace => self.take_out_layer(item.layer, now),
            OnTake::Clear => self.take_out_all(now),
        }
        self.layers.entry(item.layer).or_default().push(OnAir { item: item.id, taken: now, out: None, fields: item.fields.clone(), template: template.cloned().map(Arc::new) });
    }

    /// Put rundown entry `ix`'s field values and its template into its
    /// graphic on air, in place. Whether it was on air with others.
    pub fn update(&mut self, project: &Project, ix: usize) -> bool {
        let Some(item) = project.rundown.get(ix) else { return false };
        self.update_item(item, project.template(&item.template))
    }

    /// Put `item`'s field values, as given, and `template` into its
    /// graphic on air, in place. Whether it was on air with others.
    pub fn update_item(&mut self, item: &Item, template: Option<&Template>) -> bool {
        let mut changed = false;
        for o in self.layers.values_mut().flatten().filter(|o| o.item == item.id && o.out.is_none()) {
            if o.fields != item.fields {
                o.fields = item.fields.clone();
                changed = true;
            }
            if o.template.as_deref() != template {
                o.template = template.cloned().map(Arc::new);
                changed = true;
            }
        }
        changed
    }

    /// Whether item `id` is on air with values or a template other than
    /// it has now: Update would change it.
    pub fn outdated(&self, project: &Project, id: u32) -> bool {
        let Some(item) = project.item(id) else { return false };
        let template = project.template(&item.template);
        self.layers.values().flatten().any(|o| o.item == id && o.out.is_none() && (o.fields != item.fields || o.template.as_deref() != template))
    }

    /// Take out what was taken last, of what is on air.
    pub fn take_out_latest(&mut self, now: f64) {
        if let Some(o) = self.layers.values_mut().flatten().filter(|o| o.out.is_none()).max_by(|a, b| a.taken.total_cmp(&b.taken)) {
            o.out = Some(now);
        }
    }

    /// Take out what is on playout layer `layer`.
    pub fn take_out_layer(&mut self, layer: u32, now: f64) {
        for o in self.layers.get_mut(&layer).into_iter().flatten().filter(|o| o.out.is_none()) {
            o.out = Some(now);
        }
    }

    /// Take out item `id`, wherever it is.
    pub fn take_out_item(&mut self, id: u32, now: f64) {
        for o in self.layers.values_mut().flatten().filter(|o| o.item == id && o.out.is_none()) {
            o.out = Some(now);
        }
    }

    pub fn take_out_all(&mut self, now: f64) {
        for o in self.layers.values_mut().flatten().filter(|o| o.out.is_none()) {
            o.out = Some(now);
        }
    }

    /// Clear at once, with no out animations.
    pub fn clear(&mut self) {
        self.layers.clear();
    }

    /// Move time on: holds run out, and graphics that have gone out are let
    /// go. Whether anything changed.
    pub fn tick(&mut self, project: &Project, now: f64) -> bool {
        let mut changed = false;
        for on in self.layers.values_mut() {
            for o in on.iter_mut().filter(|o| o.out.is_none()) {
                let Some((item, t)) = project.item(o.item).and_then(|i| Some((i, o.template.as_deref()?))) else { continue };
                // No out time, or 0 (from older files), stays on.
                if let Some(hold) = item.hold.filter(|h| *h > 0.0)
                    && now >= o.taken + t.in_length() + hold
                {
                    o.out = Some(o.taken + t.in_length() + hold);
                    changed = true;
                }
            }
            let before = on.len();
            on.retain(|o| {
                let length = o.template.as_ref().map_or(0.0, |t| t.out_length());
                // Items deleted from the rundown go at once.
                project.item(o.item).is_some() && o.out.is_none_or(|out| now < out + length)
            });
            changed |= on.len() != before;
        }
        self.layers.retain(|_, on| !on.is_empty());
        changed
    }

    /// What is on air (not going out), by layer.
    pub fn on_air(&self) -> Vec<(u32, u32)> {
        self.layers.iter().filter_map(|(l, on)| on.iter().rev().find(|o| o.out.is_none()).map(|o| (*l, o.item))).collect()
    }

    /// Where item `id` is, if it is on air or going out.
    pub fn phase(&self, id: u32, now: f64) -> Option<Phase> {
        let o = self.layers.values().flatten().rfind(|o| o.item == id)?;
        if o.out.is_some() {
            return Some(Phase::Out);
        }
        let in_length = o.template.as_ref().map_or(0.0, |t| t.in_length());
        Some(if now < o.taken + in_length { Phase::In } else { Phase::On })
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    /// Whether the picture changes with time now: an animation running
    /// (in, out, or a layer's own while it is on air), a clock or a ticker
    /// on air. An on-air animation that plays once stops counting when it
    /// has gone round.
    pub fn is_moving(&self, project: &Project, now: f64) -> bool {
        self.layers.values().flatten().any(|o| {
            let Some(t) = project.item(o.item).and(o.template.as_deref()) else { return false };
            let animating = match o.out {
                Some(out) => now < out + t.out_length(),
                None => now < o.taken + t.in_length(),
            };
            animating || t.moves_on_air(now - o.taken) || t.layers.iter().any(|l| matches!(l.kind, LayerKind::Ticker { .. } | LayerKind::Clock { .. }))
        })
    }

    /// The scene at `now`, on a `project`-sized canvas, with fields read
    /// from `data`. `local` is the time of day, in seconds since midnight,
    /// for clocks.
    pub fn scene(&self, project: &Project, data: &dyn Data, now: f64, local: f64) -> Scene {
        let mut scene = Scene::default();
        for o in self.layers.values().flatten() {
            let Some(item) = project.item(o.item) else { continue };
            let Some(t) = o.template.as_deref() else { continue };
            let item = Item { fields: o.fields.clone(), ..item.clone() };
            scene.layers.extend(item_scene(project, t, &item, data, now, local, o.taken, o.out, true));
        }
        scene
    }

    /// What program will show once rundown entry `ix` is taken and has
    /// come in: what is on air now and not going out, with `ix` in place
    /// of whatever is on its layer (or alone, if it clears the rest).
    /// Clocks and tickers already on air are as they are on program; `ix`
    /// is as it is when it has just come in.
    pub fn after_take(&self, project: &Project, ix: usize, data: &dyn Data, now: f64, local: f64) -> Scene {
        let mut next = self.clone();
        for on in next.layers.values_mut() {
            on.retain(|o| o.out.is_none());
        }
        if let Some(item) = project.rundown.get(ix) {
            if item.on_take == OnTake::Clear {
                next.layers.clear();
            }
            let in_length = project.template(&item.template).map_or(0.0, |t| t.in_length());
            next.layers.insert(item.layer, vec![OnAir { item: item.id, taken: now - in_length, out: None, fields: item.fields.clone(), template: project.template(&item.template).cloned().map(Arc::new) }]);
        }
        next.scene(project, data, now, local)
    }

    /// A template `t` seconds into playing it once: in, on for a while
    /// (`Template::on_length`: a second, or as long as its layers' on-air
    /// animations take to go round once), out.
    pub fn rehearse(project: &Project, template: &str, item: Option<&Item>, data: &dyn Data, t: f64, local: f64) -> Scene {
        let Some(tm) = project.template(template) else { return Scene::default() };
        let defaults = project.item_for(tm);
        let item = item.cloned().unwrap_or(Item { template: tm.id.clone(), ..defaults });
        let out = tm.in_length() + tm.on_length();
        Scene { layers: item_scene(project, tm, &item, data, t.max(0.0), local, 0.0, (t >= out).then_some(out), true) }
    }

    /// A template's look with no animation, as the designer shows it:
    /// `item`'s fields, or the template's defaults. Each layer is where
    /// it was put: on-air animations are not played.
    pub fn still(project: &Project, template: &str, item: Option<&Item>, data: &dyn Data, local: f64) -> Scene {
        let Some(t) = project.template(template) else { return Scene::default() };
        let defaults = project.item_for(t);
        let item = item.cloned().unwrap_or(Item { template: t.id.clone(), ..defaults });
        // Fully in: as long after the take as it takes to come in.
        let now = t.in_length();
        Scene { layers: item_scene(project, t, &item, data, now, local, 0.0, None, false) }
    }
}

/// An item's layers as they are at `now`, drawn from template `t`; with
/// their on-air animations when `on_air`.
#[allow(clippy::too_many_arguments)]
fn item_scene(project: &Project, t: &Template, item: &Item, data: &dyn Data, now: f64, local: f64, taken: f64, out: Option<f64>, on_air: bool) -> Vec<Drawn> {
    // The template's defaults under the item's own values.
    let mut fields: BTreeMap<String, String> = t.fields.iter().map(|f| (f.name.clone(), f.default.clone())).collect();
    fields.extend(item.fields.iter().map(|(k, v)| (k.clone(), v.clone())));
    let canvas = (project.width as f32, project.height as f32);
    let mut out_layers = Vec::new();
    for layer in t.layers.iter().filter(|l| !l.hidden) {
        // How far in it is: 1 fully on.
        let (motion, amount) = match out {
            Some(at) => (layer.animate_out.kind, 1.0 - layer.animate_out.progress(now - at)),
            None => (layer.animate_in.kind, layer.animate_in.progress(now - taken)),
        };
        if amount <= 0.0 {
            continue;
        }
        // A line moves and wipes across as far as its outline reaches.
        let reach = match &layer.kind {
            LayerKind::Shape { form, stroke: Some(s), .. } if form.is_line() => {
                let p = s.width.max(0.0) / 2.0 + 1.0;
                Frame { x: layer.frame.x - p, y: layer.frame.y - p, w: layer.frame.w + p * 2.0, h: layer.frame.h + p * 2.0 }
            }
            _ => layer.frame,
        };
        let mut look = motion_look(motion, amount, reach, canvas);
        // Its on-air animation runs from when it has come in, and on
        // through its out: timed from the take alone, so taking it out
        // does not move it.
        if on_air {
            cycle_look(&mut look, &layer.animate_on, now - taken - layer.animate_in.length());
        }
        look.opacity *= layer.opacity.clamp(0.0, 1.0);
        if look.opacity <= 0.0 {
            continue;
        }
        let content = match &layer.kind {
            LayerKind::Text { text, style } => Content::Text { text: fill(text, &fields, data), style: style.clone() },
            LayerKind::Shape { form, fill, radius, stroke, shadow } => Content::Shape { form: *form, fill: *fill, radius: *radius, stroke: *stroke, shadow: *shadow },
            LayerKind::Image { path, fit } => Content::Image { path: crate::graphic::resolve(data.folder().as_deref(), path), fit: *fit },
            LayerKind::Ticker { items, style, speed, separator } => {
                let items = match items {
                    // Filled first: a field can hold several lines.
                    TickerItems::Lines(lines) => fill(lines, &fields, data).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
                    TickerItems::Feed(reference) => match reference.split_once(':') {
                        Some((feed, r)) => data.values(feed.trim(), r.trim()).into_iter().filter(|v| !v.trim().is_empty()).collect(),
                        None => Vec::new(),
                    },
                };
                Content::Ticker { items, separator: separator.clone(), style: style.clone(), speed: *speed, elapsed: (now - taken).max(0.0) }
            }
            LayerKind::Clock { clock, style } => Content::Text { text: clock::read(clock, now - taken, local), style: style.clone() },
        };
        out_layers.push(Drawn { frame: layer.frame, content, look });
    }
    out_layers
}

/// How a motion has a layer `amount` of the way in (1 fully on): slides
/// come from and go to the canvas's edges, wipes reveal from one side.
pub fn motion_look(motion: Motion, amount: f32, frame: Frame, (cw, ch): (f32, f32)) -> Look {
    let a = amount.clamp(0.0, 1.0);
    let away = 1.0 - a;
    let mut look = Look::default();
    match motion {
        Motion::Cut => {}
        Motion::Fade => look.opacity = a,
        Motion::SlideLeft => look.dx = -(frame.x + frame.w) * away,
        Motion::SlideRight => look.dx = (cw - frame.x) * away,
        Motion::SlideUp => look.dy = -(frame.y + frame.h) * away,
        Motion::SlideDown => look.dy = (ch - frame.y) * away,
        Motion::WipeRight => look.clip = Some(Frame { w: frame.w * a, ..frame }),
        Motion::WipeLeft => look.clip = Some(Frame { x: frame.x + frame.w * away, w: frame.w * a, ..frame }),
        Motion::WipeDown => look.clip = Some(Frame { h: frame.h * a, ..frame }),
        Motion::WipeUp => look.clip = Some(Frame { y: frame.y + frame.h * away, h: frame.h * a, ..frame }),
        Motion::Scale => look.scale = a,
    }
    look
}

/// Put a layer's on-air animation, `t` seconds after the layer has come
/// in, on top of `look`: sizes and opacities multiply and moves add, so
/// it goes with whatever the in or out animation is doing.
pub fn cycle_look(look: &mut Look, cycle: &Cycle, t: f64) {
    let far = cycle.swing(t);
    if far == 0.0 {
        return;
    }
    match cycle.kind {
        Rhythm::None => {}
        Rhythm::Pulse => look.scale *= (1.0 + cycle.amount * far).max(0.0),
        Rhythm::Breathe => look.opacity *= 1.0 - cycle.amount.clamp(0.0, 1.0) * far,
        Rhythm::Sway => look.dx += cycle.amount * far,
        Rhythm::Bob => look.dy += cycle.amount * far,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::text::NoData;
    use crate::graphic::*;

    fn project() -> Project {
        let bar = Layer {
            name: "Bar".into(),
            kind: LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(Color::BLACK), radius: 0.0, stroke: None, shadow: None },
            frame: Frame { x: 100.0, y: 800.0, w: 800.0, h: 100.0 },
            opacity: 1.0,
            animate_in: Animation { kind: Motion::SlideLeft, duration: 1.0, delay: 0.0, easing: Easing::Linear },
            animate_out: Animation { kind: Motion::Fade, duration: 0.5, delay: 0.0, easing: Easing::Linear },
            animate_on: Default::default(),
            hidden: false,
            locked: false,
            other: Default::default(),
        };
        let name = Layer {
            name: "Name".into(),
            kind: LayerKind::Text { text: "{Name}".into(), style: TextStyle::default() },
            frame: Frame { x: 120.0, y: 810.0, w: 760.0, h: 80.0 },
            opacity: 1.0,
            animate_in: Animation { kind: Motion::Fade, duration: 0.5, delay: 0.5, easing: Easing::Linear },
            animate_out: Animation::default(),
            animate_on: Default::default(),
            hidden: false,
            locked: false,
            other: Default::default(),
        };
        let mut p = Project::default();
        p.templates.push(Template { id: "t1".into(), name: "Lower third".into(), layers: vec![bar, name], fields: vec![FieldDef { name: "Name".into(), default: "Name".into(), other: Default::default() }], other: Default::default() });
        let mut a = p.item_for(&p.templates[0]);
        a.fields.insert("Name".into(), "Ada Lovelace".into());
        p.rundown.push(a);
        let mut b = p.item_for(&p.templates[0]);
        b.fields.insert("Name".into(), "Grace Hopper".into());
        p.rundown.push(b);
        p
    }

    #[test]
    fn a_pictures_relative_path_is_from_the_project_files_folder() {
        struct Folder(Option<std::path::PathBuf>);
        impl Data for Folder {
            fn value(&self, _: &str, _: &str) -> Option<String> {
                None
            }
            fn values(&self, _: &str, _: &str) -> Vec<String> {
                Vec::new()
            }
            fn folder(&self) -> Option<std::path::PathBuf> {
                self.0.clone()
            }
        }
        let mut p = project();
        for path in ["logos/a.png", "/elsewhere/b.png"] {
            let layer = Layer { kind: LayerKind::Image { path: path.into(), fit: Fit::Contain }, ..p.templates[0].layers[0].clone() };
            p.templates[0].layers.push(layer);
        }
        let mut on = Playout::default();
        on.take(&p, 0, 0.0);
        let pictures = |data: &dyn Data| -> Vec<std::path::PathBuf> {
            on.scene(&p, data, 5.0, 0.0).layers.iter().filter_map(|d| if let Content::Image { path, .. } = &d.content { Some(path.clone()) } else { None }).collect()
        };
        assert_eq!(pictures(&Folder(Some("/shows/election".into()))), [std::path::PathBuf::from("/shows/election/logos/a.png"), "/elsewhere/b.png".into()], "the absolute one as it was");
        assert_eq!(pictures(&NoData), [std::path::PathBuf::from("logos/a.png"), "/elsewhere/b.png".into()], "no file yet: as written");
    }

    fn text(scene: &Scene) -> Vec<String> {
        scene.layers.iter().filter_map(|d| match &d.content {
            Content::Text { text, .. } => Some(text.clone()),
            _ => None,
        }).collect()
    }

    #[test]
    fn a_rehearsal_comes_in_stays_and_goes_out() {
        let p = project();
        let at = |t: f64| Playout::rehearse(&p, "t1", None, &NoData, t, 0.0).layers.len();
        let t = p.template("t1").unwrap();
        assert_eq!(at(0.0), 0, "nothing in yet");
        assert_eq!(at(t.in_length() + 0.5), 2, "fully in");
        assert_eq!(at(t.in_length() + 1.0 + t.out_length() + 0.1), 0, "gone");
    }

    #[test]
    fn items_come_in_and_go_out_with_their_animations() {
        let p = project();
        let mut po = Playout::default();
        po.take(&p, 0, 10.0);
        // Halfway through the slide; the name has not started fading in.
        let s = po.scene(&p, &NoData, 10.5, 0.0);
        assert_eq!(s.layers.len(), 1);
        assert_eq!(s.layers[0].look.dx, -450.0, "halfway in from the left edge");
        assert_eq!(po.phase(1, 10.5), Some(Phase::In));
        let s = po.scene(&p, &NoData, 10.75, 0.0);
        assert_eq!(text(&s), ["Ada Lovelace"]);
        assert!((s.layers[1].look.opacity - 0.5).abs() < 1e-6);
        assert_eq!(po.phase(1, 12.0), Some(Phase::On));
        assert!(!po.is_moving(&p, 12.0));
        po.take_out_all(20.0);
        let s = po.scene(&p, &NoData, 20.25, 0.0);
        assert_eq!(s.layers.len(), 1, "the name cuts out; the bar fades");
        assert!((s.layers[0].look.opacity - 0.5).abs() < 1e-6);
        po.tick(&p, 20.6);
        assert!(po.is_empty(), "gone once out");
    }

    /// The tests' project with the bar pulsing by a tenth every 2 s,
    /// from half a second after it is in (1.5 s after the take).
    fn pulsing(repeat: Repeat) -> Project {
        let mut p = project();
        p.templates[0].layers[0].animate_on = Cycle { kind: Rhythm::Pulse, amount: 0.1, period: 2.0, delay: 0.5, easing: Easing::Linear, repeat };
        p
    }

    #[test]
    fn a_layer_plays_its_on_air_animation_once_it_is_in() {
        let p = pulsing(Repeat::Loop);
        let mut po = Playout::default();
        po.take(&p, 0, 10.0);
        let bar = |po: &Playout, now: f64| po.scene(&p, &NoData, now, 0.0).layers[0].look;
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // Coming in, and until its delay is over, it is as it was.
        assert_eq!(bar(&po, 10.5).scale, 1.0);
        assert_eq!(bar(&po, 11.0), Look::default(), "fully in");
        assert_eq!(bar(&po, 11.5), Look::default(), "it starts from the layer as it is");
        assert!(bar(&po, 11.51).scale - 1.0 < 0.002, "and without a jump");
        // There in a second, back in another, and round again.
        assert!(near(bar(&po, 12.0).scale, 1.05), "{:?}", bar(&po, 12.0));
        assert!(near(bar(&po, 12.5).scale, 1.1));
        assert!(near(bar(&po, 13.0).scale, 1.05));
        assert!(near(bar(&po, 13.5).scale, 1.0));
        assert!(near(bar(&po, 14.5).scale, 1.1) && near(bar(&po, 3612.5).scale, 1.1), "for as long as it is on");
        // The same time, the same look: nothing is remembered.
        assert_eq!(bar(&po, 12.25), bar(&po.clone(), 12.25));
        // The name has none, and the designer's still plays none.
        assert_eq!(po.scene(&p, &NoData, 12.5, 0.0).layers[1].look, Look::default());
        assert!(Playout::still(&p, "t1", None, &NoData, 0.0).layers.iter().all(|d| d.look == Look::default()));
    }

    #[test]
    fn an_on_air_animation_goes_on_through_the_out_without_a_jump() {
        let p = pulsing(Repeat::Loop);
        let mut po = Playout::default();
        po.take(&p, 0, 10.0);
        let before = po.scene(&p, &NoData, 12.0, 0.0).layers[0].look;
        po.take_out_all(12.0);
        // The moment it is taken out it is as it was the moment before.
        assert_eq!(po.scene(&p, &NoData, 12.0, 0.0).layers[0].look, before);
        // Halfway through its half-second fade the pulse has moved on,
        // and the two are put together.
        let l = po.scene(&p, &NoData, 12.25, 0.0).layers[0].look;
        assert!((l.opacity - 0.5).abs() < 1e-5 && (l.scale - 1.075).abs() < 1e-5, "{l:?}");
        // Each kind changes its own part of the look, on top of what is there.
        let mut look = Look { dx: 10.0, dy: -4.0, scale: 0.5, opacity: 0.5, clip: None };
        let cycle = |kind| Cycle { kind, amount: 0.5, period: 2.0, delay: 0.0, easing: Easing::Linear, repeat: Repeat::Loop };
        cycle_look(&mut look, &cycle(Rhythm::Pulse), 1.0);
        cycle_look(&mut look, &cycle(Rhythm::Breathe), 1.0);
        cycle_look(&mut look, &Cycle { amount: 20.0, ..cycle(Rhythm::Sway) }, 0.5);
        cycle_look(&mut look, &Cycle { amount: -20.0, ..cycle(Rhythm::Bob) }, 1.5);
        assert_eq!(look, Look { dx: 20.0, dy: -14.0, scale: 0.75, opacity: 0.25, clip: None });
        let was = look;
        cycle_look(&mut look, &cycle(Rhythm::None), 1.0);
        cycle_look(&mut look, &cycle(Rhythm::Pulse), 2.0);
        assert_eq!(look, was, "none, and one back where it started, change nothing");
    }

    #[test]
    fn an_on_air_animation_played_once_stops_and_a_looping_one_keeps_the_picture_moving() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        let once = pulsing(Repeat::Once);
        let mut po = Playout::default();
        po.take(&once, 0, 10.0);
        let bar = |p: &Project, po: &Playout, now: f64| po.scene(p, &NoData, now, 0.0).layers[0].look;
        assert!(near(bar(&once, &po, 12.5).scale, 1.1), "once round");
        assert_eq!(bar(&once, &po, 13.5), Look::default(), "back where it was");
        assert_eq!(bar(&once, &po, 14.5), Look::default(), "and not again");
        // Frames are wanted until it has gone round, its delay included,
        // and not after.
        assert!(po.is_moving(&once, 11.2), "waiting to start");
        assert!(po.is_moving(&once, 13.4));
        assert!(!po.is_moving(&once, 13.5) && !po.is_moving(&once, 60.0));
        // A looping one wants them for as long as it is on air.
        let looping = pulsing(Repeat::Loop);
        let mut po = Playout::default();
        po.take(&looping, 0, 10.0);
        assert!(po.is_moving(&looping, 12.0) && po.is_moving(&looping, 3600.0));
        po.take_out_all(3600.0);
        po.tick(&looping, 3601.0);
        assert!(!po.is_moving(&looping, 3601.0), "until it is gone");
        // One that goes nowhere, takes no time or is hidden asks for none.
        for change in [(|l: &mut Layer| l.animate_on.amount = 0.0) as fn(&mut Layer), |l| l.animate_on.period = 0.0, |l| l.hidden = true] {
            let mut p = pulsing(Repeat::Loop);
            change(&mut p.templates[0].layers[0]);
            let mut po = Playout::default();
            po.take(&p, 0, 10.0);
            assert!(!po.is_moving(&p, 12.0));
            assert!(po.scene(&p, &NoData, 12.5, 0.0).layers.iter().all(|d| d.look == Look::default()));
        }
    }

    #[test]
    fn a_rehearsal_stays_on_long_enough_for_an_on_air_animation_to_go_round() {
        let mut p = pulsing(Repeat::Loop);
        // The bar is in at 1 s, as the whole template is; its pulse has
        // gone round 2.5 s after that.
        let t = p.template("t1").unwrap();
        assert_eq!((t.in_length(), t.on_length()), (1.0, 2.5));
        let bar = |p: &Project, t: f64| Playout::rehearse(p, "t1", None, &NoData, t, 0.0).layers[0].look;
        assert!((bar(&p, 2.5).scale - 1.1).abs() < 1e-5 && bar(&p, 2.5).opacity == 1.0, "on air, pulsing");
        assert!((bar(&p, 3.75).opacity - 0.5).abs() < 1e-5, "going out from 3.5 s");
        // With none, or one a layer that is in early has done with, a second.
        p.templates[0].layers[0].animate_on = Cycle::default();
        assert_eq!(p.templates[0].on_length(), 1.0);
        p.templates[0].layers[0].animate_in.duration = 0.25;
        p.templates[0].layers[0].animate_on = Cycle { kind: Rhythm::Bob, amount: 10.0, period: 0.5, ..Cycle::default() };
        assert_eq!((p.templates[0].in_length(), p.templates[0].on_length()), (1.0, 1.0));
    }

    #[test]
    fn a_take_replaces_what_is_on_its_layer() {
        let mut p = project();
        let mut po = Playout::default();
        po.take(&p, 0, 0.0);
        po.take(&p, 1, 5.0);
        assert_eq!(po.on_air(), vec![(1, 2)]);
        assert_eq!(text(&po.scene(&p, &NoData, 5.75, 0.0)), ["Grace Hopper"], "the first's name cuts out as the second comes in");
        // Another layer stays.
        p.rundown[0].layer = 2;
        po.take(&p, 0, 6.0);
        po.tick(&p, 7.0);
        assert_eq!(po.on_air(), vec![(1, 2), (2, 1)]);
        po.take_out_layer(1, 8.0);
        po.tick(&p, 9.0);
        assert_eq!(po.on_air(), vec![(2, 1)]);
        // An edit waits for Update, which changes it in place.
        p.rundown[0].fields.insert("Name".into(), "Ada".into());
        assert_eq!(text(&po.scene(&p, &NoData, 10.0, 0.0)), ["Ada Lovelace"], "on air keeps what it was taken with");
        assert!(po.outdated(&p, 1) && !po.outdated(&p, 2));
        assert!(po.update(&p, 0));
        assert_eq!(text(&po.scene(&p, &NoData, 10.0, 0.0)), ["Ada"]);
        assert_eq!(po.phase(1, 10.0), Some(Phase::On), "not played in again");
        assert!(!po.outdated(&p, 1) && !po.update(&p, 0), "nothing more to update");
        assert!(!po.update(&p, 1), "an item not on air is not updated");
    }

    #[test]
    fn a_template_edit_waits_for_update_or_the_next_take() {
        let mut p = project();
        let mut po = Playout::default();
        po.take(&p, 0, 0.0);
        let on = po.scene(&p, &NoData, 10.0, 0.0);
        assert_eq!(on.layers.len(), 2);
        // A drag in the designer, a layer hidden, and a longer way out.
        let t = &mut p.templates[0];
        t.layers[0].frame.x += 300.0;
        t.layers[1].hidden = true;
        let out_was = t.out_length();
        t.layers[0].animate_out.duration += 5.0;
        assert_eq!(po.scene(&p, &NoData, 10.0, 0.0), on, "program is as it was taken");
        assert!(po.outdated(&p, 1), "Update would change it");
        // It goes out the way it came: by the template it was taken with.
        let mut out = po.clone();
        out.take_out_all(20.0);
        assert!(out.tick(&p, 20.0 + out_was + 0.01) && out.is_empty(), "gone after its own out time, not the edited one");
        // Update puts the template as it is now in place.
        assert!(po.update(&p, 0));
        let now = po.scene(&p, &NoData, 10.0, 0.0);
        assert_eq!((now.layers.len(), now.layers[0].frame.x), (1, on.layers[0].frame.x + 300.0));
        assert_eq!(po.phase(1, 10.0), Some(Phase::On), "not played in again");
        assert!(!po.outdated(&p, 1));
        // A template deleted while its graphic is on air leaves it there.
        p.templates.clear();
        assert_eq!(po.scene(&p, &NoData, 10.0, 0.0), now);
    }

    #[test]
    fn an_item_that_clears_takes_every_other_layer_out() {
        let mut p = project();
        p.rundown[1].layer = 2;
        let mut po = Playout::default();
        po.take(&p, 0, 0.0);
        po.take(&p, 1, 1.0);
        assert_eq!(po.on_air(), vec![(1, 1), (2, 2)], "layers stack");
        p.rundown[0].on_take = OnTake::Clear;
        let preview = po.after_take(&p, 0, &NoData, 5.0, 0.0);
        assert_eq!(text(&preview), ["Ada Lovelace"], "Preview shows it alone");
        po.take(&p, 0, 5.0);
        po.tick(&p, 10.0);
        assert_eq!(po.on_air(), vec![(1, 1)], "the other layer went out");
    }

    #[test]
    fn out_takes_out_what_was_taken_last() {
        let mut p = project();
        p.rundown[1].layer = 2;
        let mut po = Playout::default();
        po.take(&p, 1, 0.0);
        po.take(&p, 0, 1.0);
        po.take_out_latest(2.0);
        po.tick(&p, 9.0);
        assert_eq!(po.on_air(), vec![(2, 2)], "the one taken last went");
        po.take_out_latest(10.0);
        po.tick(&p, 19.0);
        assert!(po.is_empty());
        po.take_out_latest(20.0);
    }

    #[test]
    fn holds_take_items_out_by_themselves() {
        let mut p = project();
        p.rundown[0].hold = Some(2.0);
        let mut po = Playout::default();
        po.take(&p, 0, 0.0);
        assert!(!po.tick(&p, 2.9));
        // In for 1 s, held for 2: going out from 3 s.
        assert!(po.tick(&p, 3.1));
        assert_eq!(po.phase(1, 3.1), Some(Phase::Out));
        po.tick(&p, 3.6);
        assert!(po.is_empty());
    }

    #[test]
    fn preview_is_program_as_it_will_be_once_taken() {
        let p = crate::graphic::samples::streamer(1920, 1080);
        let at = |id: &str| p.rundown.iter().position(|i| i.template == id).unwrap();
        let in_length = |ix: usize| p.template(&p.rundown[ix].template).unwrap().in_length();
        let mut po = Playout::default();
        let mut now = 0.0;
        // Each take: what preview showed just before it is what program
        // shows once it has come in.
        let take = |po: &mut Playout, ix: usize, now: &mut f64, what: &str| {
            let done = *now + in_length(ix);
            let preview = po.after_take(&p, ix, &NoData, done, 0.0);
            po.take(&p, ix, *now);
            po.tick(&p, done);
            assert_eq!(po.after_take(&p, ix, &NoData, done, 0.0), po.scene(&p, &NoData, done, 0.0), "{what}: taking it again changes nothing");
            assert_eq!(preview, po.scene(&p, &NoData, done, 0.0), "{what}");
            *now = done + 5.0;
            po.tick(&p, *now);
        };
        take(&mut po, at("starting"), &mut now, "onto an empty program");
        take(&mut po, at("webcam"), &mut now, "over what is on another layer");
        take(&mut po, at("topic"), &mut now, "a third layer");
        take(&mut po, at("playing"), &mut now, "in place of what is on its layer");
        assert_eq!(po.on_air().len(), 3);
        po.take_out_all(now);
        now += 10.0;
        po.tick(&p, now);
        take(&mut po, at("brb"), &mut now, "after all out");
        assert_eq!(po.on_air().len(), 1);
        // What is going out is not in preview: it will have gone.
        po.take_out_all(now);
        let going = po.after_take(&p, at("socials"), &NoData, now, 0.0);
        let alone = Playout::default().after_take(&p, at("socials"), &NoData, now, 0.0);
        assert_eq!(going, alone);
    }

    #[test]
    fn a_ticker_takes_one_item_a_line_of_its_filled_in_text() {
        let p = crate::graphic::samples::streamer(1920, 1080);
        let s = Playout::still(&p, "schedule", None, &NoData, 0.0);
        let items = s.layers.iter().find_map(|d| match &d.content {
            Content::Ticker { items, .. } => Some(items.clone()),
            _ => None,
        });
        assert_eq!(items.map(|i| i.len()), Some(4), "the field's four lines are four items");
    }

    #[test]
    fn motions() {
        let f = Frame { x: 100.0, y: 50.0, w: 200.0, h: 100.0 };
        let canvas = (1920.0, 1080.0);
        assert_eq!(motion_look(Motion::SlideRight, 0.0, f, canvas).dx, 1820.0, "just past the right edge");
        assert_eq!(motion_look(Motion::SlideDown, 0.5, f, canvas).dy, 515.0);
        assert_eq!(motion_look(Motion::WipeLeft, 0.25, f, canvas).clip, Some(Frame { x: 250.0, w: 50.0, ..f }));
        assert_eq!(motion_look(Motion::WipeUp, 1.0, f, canvas).clip, Some(f));
        assert_eq!(motion_look(Motion::Scale, 0.5, f, canvas).scale, 0.5);
        assert_eq!(motion_look(Motion::Cut, 1.0, f, canvas), Look::default());
    }

    #[test]
    fn the_designer_sees_a_template_fully_in() {
        let p = project();
        let s = Playout::still(&p, "t1", None, &NoData, 0.0);
        assert_eq!(text(&s), ["Name"], "the field's default");
        assert!(s.layers.iter().all(|d| d.look == Look::default()));
    }
}
