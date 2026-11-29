//! Playout: what is on air, and the scene it makes at each moment.
//!
//! Items go on air on their playout layer (1 at the bottom). Taking an
//! item puts it on its layer; one already there goes out as the new one
//! comes in, and other layers stay. Taking out plays each graphic layer's
//! out animation, then it is gone. An item with a hold time goes out by
//! itself that long after it is fully in.
//!
//! Every function takes the time (`now`, in seconds) rather than reading a
//! clock, so playout is exact and testable. Fields are read from the
//! project each frame, so changing an item's field while it is on air
//! shows at once.

mod clock;

use std::collections::BTreeMap;

use crate::graphic::text::{Data, fill};
use crate::graphic::{Frame, Item, LayerKind, Motion, Project, TickerItems};
use crate::render::{Content, Drawn, Look, Scene};

pub use clock::format;

/// An item on air.
#[derive(Clone, Debug, PartialEq)]
pub struct OnAir {
    pub item: u32,
    /// When it was taken.
    pub taken: f64,
    /// When it was taken out, while it is going.
    pub out: Option<f64>,
}

/// Where an item on air is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    In,
    On,
    Out,
}

#[derive(Clone, Debug, Default)]
pub struct Playout {
    /// By playout layer: what is there, oldest first (those going out, then
    /// the one on air).
    layers: BTreeMap<u32, Vec<OnAir>>,
    /// The rundown entry Next takes (from 0).
    pub cued: Option<usize>,
    /// The rundown entry last taken (from 0).
    pub last: Option<usize>,
}

impl Playout {
    /// Take rundown entry `ix` (from 0) to air.
    pub fn take(&mut self, project: &Project, ix: usize, now: f64) {
        let Some(item) = project.rundown.get(ix) else { return };
        let on = self.layers.entry(item.layer).or_default();
        for o in on.iter_mut().filter(|o| o.out.is_none()) {
            o.out = Some(now);
        }
        on.push(OnAir { item: item.id, taken: now, out: None });
        self.last = Some(ix);
        self.cued = (ix + 1 < project.rundown.len()).then_some(ix + 1);
    }

    /// Take the cued entry, or the one after the last taken, or the first.
    pub fn next(&mut self, project: &Project, now: f64) {
        let ix = self.cued.or(self.last.map(|l| l + 1)).unwrap_or(0);
        if ix < project.rundown.len() {
            self.take(project, ix, now);
        }
    }

    /// Cue rundown entry `ix`: Next takes it.
    pub fn cue(&mut self, project: &Project, ix: usize) {
        if ix < project.rundown.len() {
            self.cued = Some(ix);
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
                let Some((item, t)) = project.item(o.item).and_then(|i| Some((i, project.template(&i.template)?))) else { continue };
                if let Some(hold) = item.hold
                    && now >= o.taken + t.in_length() + hold.max(0.0)
                {
                    o.out = Some(o.taken + t.in_length() + hold.max(0.0));
                    changed = true;
                }
            }
            let before = on.len();
            on.retain(|o| {
                let length = project.item(o.item).and_then(|i| project.template(&i.template)).map_or(0.0, |t| t.out_length());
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
    pub fn phase(&self, project: &Project, id: u32, now: f64) -> Option<Phase> {
        let o = self.layers.values().flatten().rfind(|o| o.item == id)?;
        if o.out.is_some() {
            return Some(Phase::Out);
        }
        let in_length = project.item(id).and_then(|i| project.template(&i.template)).map_or(0.0, |t| t.in_length());
        Some(if now < o.taken + in_length { Phase::In } else { Phase::On })
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    /// Whether the picture changes with time now: an animation running, a
    /// clock or a ticker on air.
    pub fn is_moving(&self, project: &Project, now: f64) -> bool {
        self.layers.values().flatten().any(|o| {
            let Some(t) = project.item(o.item).and_then(|i| project.template(&i.template)) else { return false };
            let animating = match o.out {
                Some(out) => now < out + t.out_length(),
                None => now < o.taken + t.in_length(),
            };
            animating || t.layers.iter().any(|l| matches!(l.kind, LayerKind::Ticker { .. } | LayerKind::Clock { .. }))
        })
    }

    /// The scene at `now`, on a `project`-sized canvas, with fields read
    /// from `data`. `local` is the time of day, in seconds since midnight,
    /// for clocks.
    pub fn scene(&self, project: &Project, data: &dyn Data, now: f64, local: f64) -> Scene {
        let mut scene = Scene::default();
        for o in self.layers.values().flatten() {
            let Some(item) = project.item(o.item) else { continue };
            scene.layers.extend(item_scene(project, item, data, now, local, o.taken, o.out));
        }
        scene
    }

    /// A template's look with no animation, as the designer shows it:
    /// `item`'s fields, or the template's defaults.
    pub fn still(project: &Project, template: &str, item: Option<&Item>, data: &dyn Data, local: f64) -> Scene {
        let Some(t) = project.template(template) else { return Scene::default() };
        let defaults = project.item_for(t);
        let item = item.cloned().unwrap_or(Item { template: t.id.clone(), ..defaults });
        // Fully in: as long after the take as it takes to come in.
        let now = t.in_length();
        Scene { layers: item_scene(project, &item, data, now, local, 0.0, None) }
    }
}

/// An item's layers as they are at `now`.
fn item_scene(project: &Project, item: &Item, data: &dyn Data, now: f64, local: f64, taken: f64, out: Option<f64>) -> Vec<Drawn> {
    let Some(t) = project.template(&item.template) else { return Vec::new() };
    // The template's defaults under the item's own values.
    let mut fields: BTreeMap<String, String> = t.fields.iter().map(|f| (f.name.clone(), f.default.clone())).collect();
    fields.extend(item.fields.iter().map(|(k, v)| (k.clone(), v.clone())));
    let canvas = (project.width as f32, project.height as f32);
    let mut out_layers = Vec::new();
    for layer in &t.layers {
        // How far in it is: 1 fully on.
        let (motion, amount) = match out {
            Some(at) => (layer.animate_out.kind, 1.0 - layer.animate_out.progress(now - at)),
            None => (layer.animate_in.kind, layer.animate_in.progress(now - taken)),
        };
        if amount <= 0.0 {
            continue;
        }
        let mut look = motion_look(motion, amount, layer.frame, canvas);
        look.opacity *= layer.opacity.clamp(0.0, 1.0);
        if look.opacity <= 0.0 {
            continue;
        }
        let content = match &layer.kind {
            LayerKind::Text { text, style } => Content::Text { text: fill(text, &fields, data), style: style.clone() },
            LayerKind::Shape { fill, radius, stroke } => Content::Shape { fill: *fill, radius: *radius, stroke: *stroke },
            LayerKind::Image { path, fit } => Content::Image { path: path.clone(), fit: *fit },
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::text::NoData;
    use crate::graphic::*;

    fn project() -> Project {
        let bar = Layer {
            name: "Bar".into(),
            kind: LayerKind::Shape { fill: Paint::Solid(Color::BLACK), radius: 0.0, stroke: None },
            frame: Frame { x: 100.0, y: 800.0, w: 800.0, h: 100.0 },
            opacity: 1.0,
            animate_in: Animation { kind: Motion::SlideLeft, duration: 1.0, delay: 0.0, easing: Easing::Linear },
            animate_out: Animation { kind: Motion::Fade, duration: 0.5, delay: 0.0, easing: Easing::Linear },
        };
        let name = Layer {
            name: "Name".into(),
            kind: LayerKind::Text { text: "{Name}".into(), style: TextStyle::default() },
            frame: Frame { x: 120.0, y: 810.0, w: 760.0, h: 80.0 },
            opacity: 1.0,
            animate_in: Animation { kind: Motion::Fade, duration: 0.5, delay: 0.5, easing: Easing::Linear },
            animate_out: Animation::default(),
        };
        let mut p = Project::default();
        p.templates.push(Template { id: "t1".into(), name: "Lower third".into(), layers: vec![bar, name], fields: vec![FieldDef { name: "Name".into(), default: "Name".into() }] });
        let mut a = p.item_for(&p.templates[0]);
        a.fields.insert("Name".into(), "Ada Lovelace".into());
        p.rundown.push(a);
        let mut b = p.item_for(&p.templates[0]);
        b.fields.insert("Name".into(), "Grace Hopper".into());
        p.rundown.push(b);
        p
    }

    fn text(scene: &Scene) -> Vec<String> {
        scene.layers.iter().filter_map(|d| match &d.content {
            Content::Text { text, .. } => Some(text.clone()),
            _ => None,
        }).collect()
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
        assert_eq!(po.phase(&p, 1, 10.5), Some(Phase::In));
        let s = po.scene(&p, &NoData, 10.75, 0.0);
        assert_eq!(text(&s), ["Ada Lovelace"]);
        assert!((s.layers[1].look.opacity - 0.5).abs() < 1e-6);
        assert_eq!(po.phase(&p, 1, 12.0), Some(Phase::On));
        assert!(!po.is_moving(&p, 12.0));
        po.take_out_all(20.0);
        let s = po.scene(&p, &NoData, 20.25, 0.0);
        assert_eq!(s.layers.len(), 1, "the name cuts out; the bar fades");
        assert!((s.layers[0].look.opacity - 0.5).abs() < 1e-6);
        po.tick(&p, 20.6);
        assert!(po.is_empty(), "gone once out");
    }

    #[test]
    fn a_take_replaces_what_is_on_its_layer_and_next_moves_on() {
        let mut p = project();
        let mut po = Playout::default();
        po.next(&p, 0.0);
        assert_eq!((po.last, po.cued), (Some(0), Some(1)));
        po.next(&p, 5.0);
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
        // Fields change live.
        p.rundown[0].fields.insert("Name".into(), "Ada".into());
        assert_eq!(text(&po.scene(&p, &NoData, 10.0, 0.0)), ["Ada"]);
        po.cue(&p, 0);
        assert_eq!(po.cued, Some(0));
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
        assert_eq!(po.phase(&p, 1, 3.1), Some(Phase::Out));
        po.tick(&p, 3.6);
        assert!(po.is_empty());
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
