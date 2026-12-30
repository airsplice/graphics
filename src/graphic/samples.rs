//! Sample graphics, ready to use and change: sets for streamers, news,
//! sports, esports, podcasts, conferences and worship, each in any theme
//! (see `theme`), with a rundown that plays them in the order a show runs.
//! Full screens go on layer 1, so each replaces the last; straps, cards and
//! bugs stack above.
//!
//! They are made to the rules a network's graphics are made to, and tests
//! hold them to those:
//!
//! - A grid. The canvas is laid out at 1920 by 1080, every position and
//!   size a multiple of 4, and nothing to be read sits outside the
//!   title-safe area (5% in from each edge). Lower thirds stand on one
//!   line, bugs and clocks hang from one margin.
//! - Type that carries it. A condensed headline face, heavy and large,
//!   against small widely spaced capital labels; nothing on air under 24
//!   pixels; figures all one width. Text is centred in its bar by its
//!   capitals, not by its line.
//! - Depth. These are keyed over video: panels run from light to dark,
//!   have a line of light on their top edge and a soft shadow under them,
//!   and layers overlap (a tab rides a bar's edge) and do not just sit
//!   side by side. Text is always on a panel, at a contrast of 4.5 to 1
//!   or more.
//! - One neutral, one key color used sparingly, one highlight.
//!
//! Each set has a grammar of its own (what its shapes are, how its straps
//! are put together, how it moves), said above the function that makes
//! it, and no two templates anywhere are the same graphic reworded.
//! Backing shapes come in first, keys and tabs a moment later, text last
//! and over a short distance; everything goes out quicker than it came.
//! Every set has layers that go on moving while on air, where a designer
//! would put them: a live dot, a breaking tab, level bars, a score.

use super::theme::{THEMES, Theme};
use super::*;

/// A set of samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Streamer,
    News,
    Sports,
    Esports,
    Podcast,
    Conference,
    Worship,
}

impl Set {
    pub const ALL: [Set; 7] = [Set::Streamer, Set::News, Set::Sports, Set::Esports, Set::Podcast, Set::Conference, Set::Worship];

    pub fn label(self) -> &'static str {
        match self {
            Set::Streamer => "Streamer",
            Set::News => "News",
            Set::Sports => "Sports",
            Set::Esports => "Esports",
            Set::Podcast => "Podcast",
            Set::Conference => "Conference",
            Set::Worship => "Worship",
        }
    }
}

/// The streamer samples in the first theme.
pub fn streamer(width: u32, height: u32) -> Project {
    sample(Set::Streamer, &THEMES[0], width, height)
}

/// The title-safe area of the 1920 by 1080 layout: left, top, right,
/// bottom. Nothing to be read goes outside it.
pub const SAFE: [i32; 4] = [96, 54, 1824, 1026];

/// The grid every position and size on the 1920 by 1080 layout is a
/// multiple of.
pub const GRID: i32 = 4;

/// The smallest type on air, in pixels at 1080 lines.
pub const SMALLEST: f32 = 24.0;

/// How far below the middle of its line a face's capitals sit, as a part
/// of the font size: text is moved up by this so that capitals, which are
/// what the eye centres, are in the middle of their bar. Measured from the
/// faces the app carries; a test holds them to what is drawn.
pub fn cap_drop(font: &str) -> f32 {
    match font {
        "Barlow" | "Barlow Condensed" => 0.05,
        "Spectral" => -0.03,
        _ => 0.0,
    }
}

/// What makes the samples: a theme, scaled to a canvas laid out for
/// 1920 by 1080. Every color, the faces, the headlines' weight, the
/// labels' spacing and the corner radius come from the theme, so any set
/// can be had in any theme.
struct Kit<'a> {
    t: &'a Theme,
    k: f32,
    ky: f32,
}

/// How a layer comes in and how it goes out.
type Moves = (Animation, Animation);

impl Kit<'_> {
    /// A layer at `x, y, w, h` on the 1920 by 1080 layout. One line of
    /// text set in the middle of its box is moved so its capitals are in
    /// the middle.
    fn put(&self, name: &str, kind: LayerKind, [x, y, w, h]: [i32; 4], (animate_in, animate_out): Moves) -> Layer {
        let mut frame = Frame { x: x as f32 * self.k, y: y as f32 * self.ky, w: w as f32 * self.k, h: h as f32 * self.ky };
        if let LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. } = &kind
            && style.valign == VAlign::Middle
        {
            frame.y -= (cap_drop(&style.font) * style.size).round();
        }
        Layer { name: name.into(), kind, frame, opacity: 1.0, animate_in, animate_out, animate_on: Default::default(), hidden: false, locked: false, other: Default::default() }
    }

    fn style(&self, font: &str, size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { font: font.into(), size: size * self.ky, weight, fill: Paint::Solid(color), align, ..TextStyle::default() }
    }

    /// A headline: the display face at the theme's weight, as typed, set
    /// a little tight when it is large.
    fn head(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        let tracking = if size >= 80.0 { -10.0 } else { 0.0 };
        LayerKind::Text { text: text.into(), style: TextStyle { tracking, ..self.style(self.t.display, size, self.t.display_weight, color, align) } }
    }

    /// A headline in capitals, whatever is typed.
    fn caps(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        let tracking = if size >= 80.0 { -5.0 } else { 10.0 };
        LayerKind::Text { text: text.into(), style: TextStyle { tracking, case: Case::Upper, ..self.style(self.t.display, size, self.t.display_weight, color, align) } }
    }

    /// A small label: the text face in spaced capitals.
    fn label(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        LayerKind::Text { text: text.into(), style: TextStyle { tracking: self.t.label_tracking, case: Case::Upper, ..self.style(self.t.text_font, size, 600, color, align) } }
    }

    /// A second line or running text: the text face, medium.
    fn body(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        LayerKind::Text { text: text.into(), style: self.style(self.t.text_font, size, 500, color, align) }
    }

    /// Text in the serif: titles and running text of the quieter sets.
    fn serif(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        let tracking = if size >= 80.0 { -10.0 } else { 0.0 };
        LayerKind::Text { text: text.into(), style: TextStyle { tracking, ..self.style(self.t.serif, size, 500, color, align) } }
    }

    /// Numerals: the display face at its heaviest.
    fn figure(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        LayerKind::Text { text: text.into(), style: self.style(self.t.display, size, 800, color, align) }
    }

    /// A clock or timer in the display face.
    fn clock(&self, clock: Clock, size: f32, color: Color, align: Align) -> LayerKind {
        LayerKind::Clock { clock, style: self.style(self.t.display, size, self.t.display_weight.max(600), color, align) }
    }

    /// The theme's corner radius, `scale` times over.
    fn r(&self, scale: f32) -> f32 {
        self.t.radius * scale * self.ky
    }

    /// The soft shadow a panel stands on: straight down, wide and faint.
    fn drop(&self) -> Shadow {
        Shadow { color: self.t.shadow, dx: 0.0, dy: 8.0 * self.ky, blur: 24.0 * self.ky }
    }

    fn shape(&self, form: Form, fill: Paint, radius: f32) -> LayerKind {
        LayerKind::Shape { form, fill, radius, stroke: None, shadow: None }
    }

    /// A panel: lit from above (lighter at its top), on a soft shadow, so
    /// it parts from whatever picture is behind it.
    fn panel(&self, radius: f32) -> LayerKind {
        self.shape(Form::Rectangle, Paint::Gradient { from: self.t.panel_top, to: self.t.panel, angle: 90.0 }, radius).shadow(self.drop())
    }

    /// A panel that lies on another: no shadow of its own.
    fn inset(&self, radius: f32) -> LayerKind {
        self.shape(Form::Rectangle, Paint::Gradient { from: self.t.panel, to: self.t.panel_top, angle: 90.0 }, radius)
    }

    /// The key: the theme's accent, running to its deeper end.
    fn key(&self, radius: f32) -> LayerKind {
        self.shape(Form::Rectangle, Paint::Gradient { from: self.t.accent, to: self.t.accent_to, angle: 90.0 }, radius)
    }

    /// A flat rectangle, its corners rounded by `radius` layout pixels.
    fn rect(&self, fill: Color, radius: f32) -> LayerKind {
        self.shape(Form::Rectangle, Paint::Solid(fill), radius)
    }

    /// A rectangle with fully round ends, whatever the theme's radius.
    fn pill(&self, fill: Color) -> LayerKind {
        self.rect(fill, 540.0 * self.ky)
    }

    /// A circle, or an ellipse in a frame that is not square.
    fn disc(&self, fill: Color) -> LayerKind {
        self.shape(Form::Ellipse, Paint::Solid(fill), 0.0)
    }

    /// The line of light along a panel's top edge.
    fn edge(&self) -> LayerKind {
        self.rect(self.t.edge, 0.0)
    }

    /// Light with no body: a clear shape whose blurred shadow is all that
    /// shows, in `color`.
    fn glow(&self, form: Form, color: Color, blur: f32) -> LayerKind {
        self.shape(form, Paint::Solid(Color { a: 0, ..color }), 0.0).shadow(Shadow { color, dx: 0.0, dy: 0.0, blur: blur * self.ky })
    }

    /// A parallelogram's form, leaning right by `slant` layout pixels.
    fn lean(&self, slant: f32) -> Form {
        Form::Parallelogram { slant: slant * self.k }
    }

    /// A rectangle that runs from one color to another.
    fn blend(&self, from: Color, to: Color, angle: f32, radius: f32) -> LayerKind {
        self.shape(Form::Rectangle, Paint::Gradient { from, to, angle }, radius)
    }

    fn backdrop(&self) -> Layer {
        let t = self.t;
        self.put("Backdrop", self.blend(t.back_from, t.back_to, t.back_angle, 0.0), [0, 0, 1920, 1080], (fade(0.4), fade(0.3)))
    }

    /// `layer`, doing `kind` while it is on air: `amount` far (a part of
    /// its size or opacity, or layout pixels for a sway or a bob), `period`
    /// seconds there and back, from `delay` seconds after it has come in.
    fn on(&self, mut layer: Layer, kind: Rhythm, amount: f32, period: f64, delay: f64, repeat: Repeat) -> Layer {
        let amount = match kind {
            Rhythm::Sway => amount * self.k,
            Rhythm::Bob => amount * self.ky,
            _ => amount,
        };
        layer.animate_on = Cycle { kind, amount, period, delay, easing: Easing::EaseInOut, repeat };
        layer
    }

    /// A thin rule, drawn across from its left.
    fn rule(&self, name: &str, color: Color, frame: [i32; 4], delay: f64) -> Layer {
        self.put(name, self.rect(color, 0.0), frame, (anim(Motion::WipeRight, 0.35, delay), fade(0.15)))
    }
}

/// Small changes to a layer's kind, so a sample says what is unusual
/// about a layer and no more.
trait Tweak: Sized {
    fn weight(self, weight: u16) -> Self;
    fn italic(self) -> Self;
    fn track(self, tracking: f32) -> Self;
    /// Pinned to the top of its frame.
    fn top(self) -> Self;
    /// A shape in another form.
    fn form(self, form: Form) -> Self;
    fn shadow(self, shadow: Shadow) -> Self;
    /// An outline, `width` wide.
    fn line(self, color: Color, width: f32) -> Self;
}

impl Tweak for LayerKind {
    fn weight(mut self, weight: u16) -> Self {
        if let Some(s) = style_of(&mut self) {
            s.weight = weight;
        }
        self
    }
    fn italic(mut self) -> Self {
        if let Some(s) = style_of(&mut self) {
            s.italic = true;
        }
        self
    }
    fn track(mut self, tracking: f32) -> Self {
        if let Some(s) = style_of(&mut self) {
            s.tracking = tracking;
        }
        self
    }
    fn top(mut self) -> Self {
        if let Some(s) = style_of(&mut self) {
            s.valign = VAlign::Top;
        }
        self
    }
    fn form(mut self, to: Form) -> Self {
        if let LayerKind::Shape { form, .. } = &mut self {
            *form = to;
        }
        self
    }
    fn shadow(mut self, cast: Shadow) -> Self {
        match &mut self {
            LayerKind::Shape { shadow, .. } => *shadow = Some(cast),
            other => {
                if let Some(s) = style_of(other) {
                    s.shadow = Some(cast);
                }
            }
        }
        self
    }
    fn line(mut self, color: Color, width: f32) -> Self {
        if let LayerKind::Shape { stroke, .. } = &mut self {
            *stroke = Some(Stroke { paint: Paint::Solid(color), width });
        }
        self
    }
}

fn style_of(kind: &mut LayerKind) -> Option<&mut TextStyle> {
    match kind {
        LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. } => Some(style),
        _ => None,
    }
}

/// `c`, see-through by `a` of 255.
fn alpha(c: Color, a: u8) -> Color {
    Color { a, ..c }
}

fn anim(kind: Motion, duration: f64, delay: f64) -> Animation {
    Animation { kind, duration, delay, easing: Easing::EaseOut }
}

fn fade(duration: f64) -> Animation {
    Animation { kind: Motion::Fade, duration, delay: 0.0, easing: Easing::Linear }
}

/// A backing shape: in by `kind` first, and out the same way a moment
/// after the text on it has gone.
fn back(kind: Motion, delay: f64) -> Moves {
    (anim(kind, 0.35, delay), Animation { kind, duration: 0.2, delay: 0.1, easing: Easing::EaseIn })
}

/// A key or a tab: a quick wipe a moment after its backing, and gone
/// with it.
fn tab(kind: Motion, delay: f64) -> Moves {
    (anim(kind, 0.25, delay), Animation { kind: Motion::Fade, duration: 0.15, delay: 0.05, easing: Easing::Linear })
}

/// Text on a backing shape: fades in once the shape is there, and out
/// before it leaves.
fn words(delay: f64) -> Moves {
    (anim(Motion::Fade, 0.25, delay), fade(0.12))
}

/// Text revealed upwards from its baseline: titles on full screens.
fn rise(delay: f64) -> Moves {
    (anim(Motion::WipeUp, 0.4, delay), fade(0.15))
}

/// A small mark that grows from its centre: dots, badges, accents.
fn pop(delay: f64) -> Moves {
    (anim(Motion::Scale, 0.25, delay), fade(0.12))
}

/// The same motion in and out, all of a piece: bugs and bands that slide
/// on from an edge and back off it.
fn both(kind: Motion, delay: f64) -> Moves {
    (anim(kind, 0.35, delay), Animation { kind, duration: 0.25, delay: 0.0, easing: Easing::EaseIn })
}

fn field(name: &str, default: &str) -> FieldDef {
    FieldDef { name: name.into(), default: default.into(), other: Default::default() }
}

/// A template a sample set makes.
struct Made {
    id: &'static str,
    name: &'static str,
    layers: Vec<Layer>,
    fields: Vec<FieldDef>,
}

/// A rundown item to make: its template, name, layer, hold and field
/// values.
type Planned = (&'static str, &'static str, u32, Option<f64>, &'static [(&'static str, &'static str)]);

/// Set `set` in `theme`, for a `width` by `height` canvas.
pub fn sample(set: Set, theme: &Theme, width: u32, height: u32) -> Project {
    let kit = Kit { t: theme, k: width as f32 / 1920.0, ky: height as f32 / 1080.0 };
    let (made, plan) = match set {
        Set::Streamer => streamer_set(&kit),
        Set::News => news_set(&kit),
        Set::Sports => sports_set(&kit),
        Set::Esports => esports_set(&kit),
        Set::Podcast => podcast_set(&kit),
        Set::Conference => conference_set(&kit),
        Set::Worship => worship_set(&kit),
    };
    let templates = made
        .into_iter()
        .map(|m| {
            let mut layers = m.layers;
            super::presets::size_to_text(&mut layers);
            Template { id: m.id.into(), name: m.name.into(), layers, fields: m.fields, other: Default::default() }
        })
        .collect();
    let mut project = Project { width, height, templates, ..Project::default() };
    for (template, name, layer, hold, fields) in plan {
        let t = project.template(template).expect("a sample template").clone();
        let mut item = project.item_for(&t);
        item.name = name.into();
        item.layer = layer;
        item.hold = hold;
        for (k, v) in fields {
            item.fields.insert((*k).into(), (*v).into());
        }
        project.rundown.push(item);
    }
    project
}

/// Streamer: friendly and round, but finished. Pills, discs and soft
/// cards that sit in the corners around a game or a camera, each with a
/// small key shape riding its edge; full screens are one big word and a
/// card. Things pop and slide a short way.
fn streamer_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left};
    let r = k.r(1.5).max(12.0 * k.ky);
    let card = || k.panel(r);
    let pill = || k.panel(540.0 * k.ky);
    let star = |fill: Color| k.shape(Form::Star { points: 5, inner: 0.45 }, Paint::Solid(fill), 0.0);
    // Level bars, each rising and falling in its own time.
    let levels = |x: i32, y: i32| -> Vec<Layer> {
        [(0, 28, 0.9, 0.0), (1, 44, 0.7, 0.1), (2, 20, 1.1, 0.25), (3, 36, 0.8, 0.4)]
            .into_iter()
            .map(|(i, h, period, delay)| k.on(k.put(&format!("Level {}", i + 1), k.pill(t.on_accent), [x + 12 + i * 16, y + 60 - h, 8, h], pop(0.3 + i as f64 * 0.04)), Rhythm::Bob, 8.0, period, delay, Repeat::Loop))
            .collect()
    };
    let mut playing = vec![
        k.put("Card", card(), [1264, 824, 560, 136], both(Motion::SlideRight, 0.0)),
        k.put("Tile", k.key(r), [1284, 844, 96, 96], pop(0.2)),
    ];
    playing.extend(levels(1304, 864));
    playing.extend([
        k.put("Label", k.label("Now playing", 24.0, t.highlight, Left), [1404, 836, 400, 36], words(0.3)),
        k.put("Song", k.head("{Song}", 44.0, t.text, Left), [1404, 868, 400, 52], words(0.35)),
        k.put("Artist", k.body("{Artist}", 24.0, t.soft, Left), [1404, 916, 400, 32], words(0.4)),
    ]);
    let made = vec![
        Made {
            id: "starting",
            name: "Starting soon",
            layers: vec![
                k.backdrop(),
                k.put("Glow", k.glow(Form::Ellipse, t.accent, 280.0), [1160, 300, 560, 480], (fade(0.6), fade(0.2))),
                k.put("Label pill", k.key(540.0 * k.ky), [96, 300, 272, 56], back(Motion::WipeRight, 0.1)),
                k.put("Label", k.label("{Label}", 26.0, t.on_accent, Center), [96, 300, 272, 56], words(0.3)),
                k.put("Title", k.head("{Title}", 168.0, t.text, Left).top(), [96, 372, 960, 420], rise(0.2)),
                k.put("Handle pill", pill(), [96, 800, 480, 64], back(Motion::WipeRight, 0.4)),
                k.put("Handle dot", k.disc(t.highlight), [112, 816, 32, 32], pop(0.55)),
                k.put("Handle", k.body("{Handle}", 30.0, t.text, Left), [160, 800, 400, 64], words(0.55)),
                k.put("Timer card", card(), [1160, 300, 664, 480], (anim(Motion::Scale, 0.4, 0.0), fade(0.2))),
                k.put("Timer head", k.key(r), [1160, 300, 664, 96], back(Motion::WipeDown, 0.15)),
                k.put("Timer label", k.label("Starts in", 30.0, t.on_accent, Center), [1160, 300, 664, 96], words(0.35)),
                // The numerals swell a little, slowly: the screen is alive.
                k.on(k.put("Countdown", k.clock(Clock::Countdown { seconds: 300.0, format: "m:ss".into() }, 240.0, t.text, Center).weight(800), [1160, 420, 664, 300], words(0.4)), Rhythm::Pulse, 0.03, 2.0, 0.0, Repeat::Loop),
                k.put("Timer line", k.pill(t.highlight), [1412, 724, 160, 8], pop(0.55)),
            ],
            fields: vec![field("Label", "Going live"), field("Title", "Starting soon"), field("Handle", "@yourname")],
        },
        Made {
            id: "brb",
            name: "Be right back",
            layers: vec![
                k.backdrop(),
                k.put("Glow", k.glow(Form::Ellipse, t.accent, 280.0), [560, 340, 800, 400], (fade(0.6), fade(0.2))),
                k.put("Card", card(), [360, 280, 1200, 520], (anim(Motion::Scale, 0.4, 0.0), fade(0.2))),
                k.put("Badge", k.key(540.0 * k.ky).shadow(k.drop()), [848, 248, 224, 64], pop(0.2)),
                k.put("Badge label", k.label("Paused", 26.0, t.on_accent, Center), [848, 248, 224, 64], words(0.35)),
                k.put("Title", k.head("{Title}", 144.0, t.text, Center), [400, 348, 1120, 200], words(0.3)),
                k.put("Note", k.body("{Note}", 36.0, t.soft, Center), [400, 564, 1120, 56], words(0.4)),
                // Three dots that bob one after another: still here.
                k.on(k.put("Dot 1", k.disc(t.highlight), [904, 680, 24, 24], pop(0.5)), Rhythm::Bob, -16.0, 1.2, 0.0, Repeat::Loop),
                k.on(k.put("Dot 2", k.disc(t.highlight), [948, 680, 24, 24], pop(0.55)), Rhythm::Bob, -16.0, 1.2, 0.15, Repeat::Loop),
                k.on(k.put("Dot 3", k.disc(t.highlight), [992, 680, 24, 24], pop(0.6)), Rhythm::Bob, -16.0, 1.2, 0.3, Repeat::Loop),
            ],
            fields: vec![field("Title", "Be right back"), field("Note", "Grab a drink, back in a moment")],
        },
        Made {
            id: "ending",
            name: "Thanks for watching",
            layers: vec![
                k.backdrop(),
                k.put("Glow", k.glow(Form::Ellipse, t.accent, 280.0), [96, 240, 720, 400], (fade(0.6), fade(0.2))),
                k.put("Title", k.head("{Title}", 168.0, t.text, Left).top(), [96, 224, 1000, 420], rise(0.2)),
                k.put("Title line", k.pill(t.highlight), [96, 648, 160, 12], pop(0.45)),
                k.put("Handle", k.body("{Handle}", 40.0, t.soft, Left), [96, 692, 900, 56], words(0.5)),
                k.put("Next card", card(), [1224, 384, 600, 312], both(Motion::SlideRight, 0.1)),
                k.put("Next head", k.key(r), [1224, 384, 600, 80], back(Motion::WipeDown, 0.25)),
                k.put("Next label", k.label("Next stream", 28.0, t.on_accent, Left), [1264, 384, 520, 80], words(0.4)),
                k.put("Next stream", k.head("{Next stream}", 88.0, t.text, Left).top(), [1264, 484, 520, 200], words(0.45)),
            ],
            fields: vec![field("Title", "Thanks for watching"), field("Next stream", "Friday, 8 pm"), field("Handle", "@yourname")],
        },
        Made {
            id: "follower",
            name: "New follower",
            layers: vec![
                k.put("Card", pill(), [656, 56, 608, 112], both(Motion::SlideUp, 0.0)),
                // The badge and its star swell once as the alert lands.
                k.on(k.put("Badge", k.disc(t.highlight), [672, 72, 80, 80], pop(0.25)), Rhythm::Pulse, 0.08, 0.6, 0.0, Repeat::Once),
                k.on(k.put("Star", star(t.on_highlight), [692, 92, 40, 40], pop(0.3)), Rhythm::Pulse, 0.08, 0.6, 0.1, Repeat::Once),
                k.put("Label", k.label("New follower", 24.0, t.highlight, Left), [776, 68, 448, 40], words(0.3)),
                k.put("Name", k.head("{Name}", 48.0, t.text, Left), [776, 100, 448, 56], words(0.38)),
            ],
            fields: vec![field("Name", "Someone")],
        },
        Made {
            id: "subscriber",
            name: "New subscriber",
            layers: vec![
                k.put("Glow", k.glow(Form::Rectangle, t.accent, 80.0), [640, 72, 640, 144], (fade(0.5), fade(0.15))),
                k.put("Card", card(), [640, 56, 640, 176], (anim(Motion::Scale, 0.35, 0.0), fade(0.2))),
                k.put("Months tile", k.key(r), [656, 72, 144, 144], pop(0.2)),
                k.on(k.put("Months", k.figure("{Months}", 96.0, t.on_accent, Center), [656, 68, 144, 112], pop(0.3)), Rhythm::Pulse, 0.08, 0.6, 0.0, Repeat::Once),
                k.put("Months label", k.label("Months", 24.0, t.on_accent, Center).track(40.0), [656, 172, 144, 36], words(0.35)),
                k.put("Label", k.label("New subscriber", 24.0, t.highlight, Left), [832, 76, 432, 40], words(0.3)),
                k.put("Name", k.head("{Name}", 60.0, t.text, Left), [832, 112, 432, 68], words(0.38)),
                k.put("Note", k.body("{Note}", 26.0, t.soft, Left), [832, 180, 432, 36], words(0.45)),
            ],
            fields: vec![field("Name", "Someone"), field("Months", "3"), field("Note", "Thank you for the support")],
        },
        Made {
            id: "socials",
            name: "Socials",
            layers: vec![
                k.put("Tag", pill(), [96, 896, 496, 64], back(Motion::WipeRight, 0.0)),
                k.put("Badge", k.disc(t.accent), [104, 904, 48, 48], pop(0.2)),
                k.put("At", k.figure("@", 32.0, t.on_accent, Center), [104, 904, 48, 48], pop(0.25)),
                k.put("Handle", k.body("{Handle}", 30.0, t.text, Left), [168, 896, 400, 64], words(0.3)),
            ],
            fields: vec![field("Handle", "yourname everywhere")],
        },
        Made { id: "playing", name: "Now playing", layers: playing, fields: vec![field("Song", "Song title"), field("Artist", "Artist")] },
        Made {
            id: "webcam",
            name: "Webcam frame",
            layers: vec![
                k.put("Frame", k.rect(alpha(t.accent, 0), r).line(t.accent, 8.0 * k.ky), [1344, 56, 480, 272], (anim(Motion::Scale, 0.35, 0.0), fade(0.2))),
                k.put("Name tag", k.key(540.0 * k.ky).shadow(k.drop()), [1368, 300, 240, 48], pop(0.25)),
                k.put("Name", k.label("{Name}", 24.0, t.on_accent, Center).track(40.0), [1368, 300, 240, 48], words(0.35)),
            ],
            fields: vec![field("Name", "yourname")],
        },
        Made {
            id: "topic",
            name: "Topic",
            layers: vec![
                k.put("Card", card(), [96, 832, 880, 128], back(Motion::WipeRight, 0.0)),
                k.put("Side", k.key(r), [96, 832, 24, 128], tab(Motion::WipeDown, 0.1)),
                k.put("Label pill", k.rect(t.highlight, 540.0 * k.ky).shadow(k.drop()), [144, 808, 208, 44], pop(0.2)),
                k.put("Label", k.label("{Label}", 24.0, t.on_highlight, Center).track(60.0), [144, 808, 208, 44], words(0.3)),
                k.put("Topic", k.head("{Topic}", 60.0, t.text, Left), [144, 852, 808, 64], words(0.3)),
                k.put("Detail", k.body("{Detail}", 28.0, t.soft, Left), [144, 912, 808, 36], words(0.38)),
            ],
            fields: vec![field("Label", "Topic"), field("Topic", "What we're doing today"), field("Detail", "Come hang out")],
        },
        Made {
            id: "timer",
            name: "Stream timer",
            layers: vec![
                k.put("Tag", pill(), [96, 56, 272, 56], both(Motion::SlideUp, 0.0)),
                k.on(k.put("Dot", k.disc(t.highlight), [116, 72, 24, 24], pop(0.25)), Rhythm::Breathe, 0.6, 1.6, 0.0, Repeat::Loop),
                k.put("Label", k.label("Live", 24.0, t.highlight, Left), [152, 56, 72, 56], words(0.3)),
                k.put("Time", k.clock(Clock::CountUp { format: "H:mm:ss".into() }, 34.0, t.text, Left), [236, 56, 120, 56], words(0.3)),
            ],
            fields: vec![],
        },
        Made {
            id: "schedule",
            name: "Schedule ticker",
            layers: vec![
                k.put("Band", pill(), [96, 952, 1728, 64], both(Motion::SlideDown, 0.0)),
                k.put("Items", LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: k.style(t.text_font, 28.0, 500, t.text, Left), speed: 110.0 * k.k, separator: "     •     ".into() }, [352, 952, 1432, 64], words(0.1)),
                k.put("Cap", k.key(540.0 * k.ky), [96, 952, 240, 64], back(Motion::WipeRight, 0.1)),
                k.put("Label", k.label("{Label}", 24.0, t.on_accent, Center), [96, 952, 240, 64], words(0.3)),
            ],
            fields: vec![field("Label", "Schedule"), field("Items", "Mondays: chill games\nWednesdays: community night\nFridays: big stream, 8 pm\nBe kind in chat")],
        },
        Made {
            id: "chat",
            name: "Chat box frame",
            layers: vec![
                k.put("Box", k.rect(alpha(t.panel, 224), r).shadow(k.drop()), [1424, 384, 400, 448], both(Motion::SlideRight, 0.0)),
                k.put("Outline", k.rect(alpha(t.accent, 0), r).line(t.edge, 4.0 * k.ky), [1424, 384, 400, 448], both(Motion::SlideRight, 0.0)),
                k.put("Head", k.key(r), [1424, 384, 400, 56], both(Motion::SlideRight, 0.05)),
                k.put("Label", k.label("{Label}", 24.0, t.on_accent, Left), [1448, 384, 280, 56], words(0.3)),
                k.on(k.put("Dot", k.disc(t.on_accent), [1776, 400, 24, 24], pop(0.3)), Rhythm::Breathe, 0.6, 1.6, 0.0, Repeat::Loop),
            ],
            fields: vec![field("Label", "Chat")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("starting", "Starting soon", 1, None, &[]),
        ("webcam", "Webcam frame", 5, None, &[]),
        ("chat", "Chat box frame", 8, None, &[]),
        ("socials", "Socials", 3, None, &[]),
        ("timer", "Stream timer", 4, None, &[]),
        ("topic", "Topic: just chatting", 2, None, &[("Topic", "Just chatting")]),
        ("playing", "Now playing", 2, Some(10.0), &[]),
        ("follower", "New follower", 6, Some(5.0), &[("Name", "Viewer One")]),
        ("subscriber", "New subscriber", 6, Some(6.0), &[("Name", "Viewer Two"), ("Months", "12")]),
        ("schedule", "Schedule ticker", 7, None, &[]),
        ("brb", "Be right back", 1, None, &[]),
        ("topic", "Topic: Q and A", 2, None, &[("Label", "Q and A"), ("Topic", "Questions from chat"), ("Detail", "Ask away")]),
        ("ending", "Thanks for watching", 1, None, &[]),
    ];
    (made, plan)
}

/// News: authoritative and dense. Square blocks set flush left on one
/// margin, a key down the left of every strap, tabs that ride the top
/// edge of the bar they belong to, and a band across the foot of the
/// screen. Bars are drawn on from the left; nothing bounces.
fn news_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let r = k.r(0.25);
    let made = vec![
        Made {
            id: "name",
            name: "Name strap",
            layers: vec![
                k.put("Name bar", k.panel(r), [112, 836, 784, 76], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [112, 836, 784, 4], back(Motion::WipeRight, 0.0)),
                k.put("Title bar", k.key(r).shadow(k.drop()), [112, 912, 592, 48], back(Motion::WipeRight, 0.08)),
                k.put("Key", k.rect(t.highlight, 0.0), [96, 836, 16, 124], tab(Motion::WipeDown, 0.05)),
                k.put("Name", k.head("{Name}", 60.0, t.text, Left), [136, 836, 744, 76], words(0.25)),
                k.put("Title", k.label("{Title}", 26.0, t.on_accent, Left), [136, 912, 552, 48], words(0.33)),
            ],
            fields: vec![field("Name", "Name Surname"), field("Title", "Title, Organisation")],
        },
        Made {
            id: "breaking",
            name: "Breaking",
            layers: vec![
                k.put("Bar", k.panel(r), [96, 864, 1728, 96], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [96, 864, 1728, 4], back(Motion::WipeRight, 0.0)),
                // The line under the bar and the tab breathe in turn: it
                // is still happening.
                k.on(k.put("Key line", k.key(0.0), [96, 952, 1728, 8], tab(Motion::WipeRight, 0.1)), Rhythm::Breathe, 0.5, 1.6, 0.8, Repeat::Loop),
                k.on(k.put("Tab", k.rect(t.highlight, r).shadow(k.drop()), [96, 812, 272, 56], tab(Motion::WipeUp, 0.1)), Rhythm::Breathe, 0.25, 1.6, 0.0, Repeat::Loop),
                k.put("Label", k.caps("{Label}", 36.0, t.on_highlight, Center).track(40.0), [96, 812, 272, 56], words(0.25)),
                k.put("Headline", k.caps("{Headline}", 60.0, t.text, Left), [128, 864, 1664, 88], words(0.3)),
            ],
            fields: vec![field("Label", "BREAKING"), field("Headline", "The headline goes here")],
        },
        Made {
            id: "ticker",
            name: "Headlines ticker",
            layers: vec![
                k.put("Band", k.panel(0.0), [0, 960, 1920, 120], both(Motion::SlideDown, 0.0)),
                k.put("Edge", k.edge(), [0, 960, 1920, 4], both(Motion::SlideDown, 0.0)),
                k.put("Items", LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: k.style(t.text_font, 32.0, 500, t.text, Left), speed: 150.0 * k.k, separator: "     •     ".into() }, [320, 960, 1312, 64], words(0.3)),
                k.put("Cap", k.key(0.0), [0, 960, 296, 64], both(Motion::SlideLeft, 0.1)),
                k.on(k.put("Cap chip", k.rect(t.highlight, 0.0), [296, 960, 8, 64], tab(Motion::WipeDown, 0.3)), Rhythm::Breathe, 0.6, 2.0, 0.0, Repeat::Loop),
                k.put("Label", k.caps("{Label}", 34.0, t.on_accent, Left).track(40.0), [96, 960, 192, 64], words(0.3)),
                k.put("Clock cell", k.inset(0.0), [1632, 964, 288, 60], both(Motion::SlideRight, 0.1)),
                k.put("Clock rule", k.rect(t.highlight, 0.0), [1632, 964, 4, 60], tab(Motion::WipeDown, 0.3)),
                k.put("Clock", k.clock(Clock::TimeOfDay { format: "HH:mm".into() }, 38.0, t.text, Left), [1664, 960, 160, 64], words(0.35)),
            ],
            fields: vec![field("Label", "LATEST"), field("Items", "First headline\nSecond headline\nThird headline")],
        },
        Made {
            id: "location",
            name: "Location",
            layers: vec![
                k.put("Place bar", k.panel(r), [208, 56, 400, 48], back(Motion::WipeRight, 0.1)),
                k.put("Live tab", k.rect(t.highlight, r).shadow(k.drop()), [96, 56, 116, 48], back(Motion::WipeRight, 0.0)),
                // The dot beats while the place is live.
                k.on(k.put("Dot", k.disc(t.on_highlight), [108, 72, 16, 16], pop(0.25)), Rhythm::Pulse, 0.3, 1.2, 0.0, Repeat::Loop),
                k.put("Live", k.label("LIVE", 24.0, t.on_highlight, Left).track(60.0), [132, 56, 76, 48], words(0.25)),
                k.put("Place", k.caps("{Place}", 32.0, t.text, Left).track(30.0), [232, 56, 360, 48], words(0.3)),
                k.put("Key line", k.key(0.0), [96, 104, 512, 4], tab(Motion::WipeRight, 0.15)),
            ],
            fields: vec![field("Place", "City, Country")],
        },
        Made {
            id: "headline",
            name: "Full-screen headline",
            layers: vec![
                k.backdrop(),
                // A field of the key color cut on the diagonal, off the
                // right of the screen: where a picture would sit over
                // the presenter's shoulder.
                k.put("Field glow", k.glow(k.lean(200.0), t.accent, 120.0), [1040, 0, 400, 1080], (fade(0.6), fade(0.2))),
                k.put("Field", k.key(0.0), [1240, 0, 680, 1080], both(Motion::SlideRight, 0.0)),
                k.put("Field cut", k.key(0.0).form(k.lean(200.0)), [1040, 0, 400, 1080], both(Motion::SlideRight, 0.0)),
                k.put("Field band", k.rect(alpha(t.on_accent, 40), 0.0).form(k.lean(200.0)), [1240, 0, 320, 1080], both(Motion::SlideRight, 0.1)),
                k.put("Tab", k.rect(t.highlight, r), [96, 216, 240, 52], tab(Motion::WipeRight, 0.2)),
                k.put("Label", k.caps("{Label}", 34.0, t.on_highlight, Center).track(40.0), [96, 216, 240, 52], words(0.35)),
                k.put("Headline", k.caps("{Headline}", 136.0, t.text, Left).top(), [96, 296, 1000, 336], rise(0.3)),
                k.rule("Rule", t.highlight, [96, 660, 160, 8], 0.5),
                k.put("Summary", k.body("{Summary}", 40.0, t.soft, Left).top(), [96, 700, 944, 120], words(0.6)),
            ],
            fields: vec![field("Label", "TOP STORY"), field("Headline", "The headline goes here"), field("Summary", "One line on what happened")],
        },
        Made {
            id: "quote",
            name: "Quote",
            layers: vec![
                k.backdrop(),
                k.put("Card", k.panel(r), [240, 248, 1440, 520], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [240, 248, 1440, 4], back(Motion::WipeRight, 0.0)),
                k.put("Key", k.key(0.0), [240, 248, 16, 520], tab(Motion::WipeDown, 0.1)),
                // The mark breaks the card's top edge.
                k.put("Mark block", k.rect(t.highlight, r).shadow(k.drop()), [320, 200, 112, 96], tab(Motion::WipeUp, 0.15)),
                k.put("Mark", k.figure("“", 160.0, t.on_highlight, Center), [320, 232, 112, 96], pop(0.3)),
                k.put("Quote", k.serif("{Quote}", 60.0, t.text, Left).top(), [320, 344, 1280, 232], words(0.35)),
                k.rule("Rule", t.highlight, [320, 628, 96, 4], 0.5),
                k.put("Who", k.caps("{Who}", 40.0, t.text, Left).track(20.0), [320, 652, 880, 56], words(0.55)),
                k.put("Role", k.caps("{Role}", 28.0, t.soft, Left).weight(500).track(60.0), [320, 708, 880, 36], words(0.6)),
            ],
            fields: vec![field("Quote", "Words someone said, in full and as they said them, set large enough to read from across the room."), field("Who", "Name Surname"), field("Role", "Title, Organisation")],
        },
        Made {
            id: "clock",
            name: "Clock",
            layers: vec![
                k.put("Bar", k.panel(r), [1568, 56, 256, 48], back(Motion::WipeLeft, 0.0)),
                k.put("Cell", k.key(r), [1568, 56, 116, 48], tab(Motion::WipeLeft, 0.1)),
                k.put("Label", k.label("{Label}", 24.0, t.on_accent, Center).track(60.0), [1568, 56, 116, 48], words(0.25)),
                k.put("Clock", k.clock(Clock::TimeOfDay { format: "HH:mm".into() }, 36.0, t.text, Center), [1684, 56, 140, 48], words(0.3)),
                k.put("Key line", k.rect(t.highlight, 0.0), [1568, 104, 256, 4], tab(Motion::WipeLeft, 0.15)),
            ],
            fields: vec![field("Label", "LOCAL")],
        },
        Made {
            id: "two-way",
            name: "Two-way",
            layers: vec![
                k.put("Left bar", k.panel(r), [96, 884, 640, 76], back(Motion::WipeRight, 0.0)),
                k.put("Left edge", k.edge(), [96, 884, 640, 4], back(Motion::WipeRight, 0.0)),
                k.put("Left tab", k.key(r).shadow(k.drop()), [96, 844, 320, 44], tab(Motion::WipeUp, 0.1)),
                k.put("Left key", k.rect(t.highlight, 0.0), [96, 956, 640, 4], tab(Motion::WipeRight, 0.15)),
                k.put("Left place", k.label("{Left place}", 24.0, t.on_accent, Left), [120, 844, 280, 44], words(0.25)),
                k.put("Left name", k.head("{Left name}", 52.0, t.text, Left), [120, 884, 592, 72], words(0.3)),
                k.put("Right bar", k.panel(r), [1184, 884, 640, 76], back(Motion::WipeLeft, 0.0)),
                k.put("Right edge", k.edge(), [1184, 884, 640, 4], back(Motion::WipeLeft, 0.0)),
                k.put("Right tab", k.key(r).shadow(k.drop()), [1504, 844, 320, 44], tab(Motion::WipeUp, 0.1)),
                k.put("Right key", k.rect(t.highlight, 0.0), [1184, 956, 640, 4], tab(Motion::WipeLeft, 0.15)),
                k.put("Right place", k.label("{Right place}", 24.0, t.on_accent, Right), [1520, 844, 280, 44], words(0.25)),
                k.put("Right name", k.head("{Right name}", 52.0, t.text, Right), [1208, 884, 592, 72], words(0.3)),
            ],
            fields: vec![field("Left name", "Presenter Name"), field("Left place", "Studio"), field("Right name", "Reporter Name"), field("Right place", "City, Country")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("headline", "Opening headline", 1, None, &[]),
        ("clock", "Clock", 4, None, &[]),
        ("location", "Location", 3, None, &[]),
        ("ticker", "Headlines ticker", 5, None, &[]),
        ("name", "Presenter", 2, Some(6.0), &[("Name", "Presenter Name"), ("Title", "Presenter")]),
        ("breaking", "Breaking", 2, None, &[]),
        ("two-way", "Two-way with the reporter", 2, Some(8.0), &[]),
        ("name", "Reporter", 2, Some(6.0), &[("Name", "Reporter Name"), ("Title", "Reporting from the scene")]),
        ("quote", "Quote", 1, None, &[]),
    ];
    (made, plan)
}

/// Sports: bold condensed capitals and big numerals. Scores sit in cells
/// of the text color with the numerals cut out dark, each side has a chip
/// of its color, a number block stands taller than the bar beside it, and
/// tabs hang under or ride over what they flag. Things arrive fast and
/// from the side.
fn sports_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let r = k.r(0.25);
    let cell = |name: &str, frame: [i32; 4], delay: f64| k.put(name, k.rect(t.text, 0.0), frame, tab(Motion::WipeDown, delay));
    let mut stats = vec![
        k.backdrop(),
        k.put("Card", k.panel(r), [240, 152, 1440, 776], back(Motion::WipeDown, 0.0)),
        k.put("Edge", k.edge(), [240, 152, 1440, 4], back(Motion::WipeDown, 0.0)),
        k.put("Head", k.key(0.0), [240, 156, 1440, 120], back(Motion::WipeRight, 0.1)),
        k.put("Title", k.caps("{Title}", 72.0, t.on_accent, Left), [288, 156, 900, 120], words(0.3)),
        k.put("Home chip", k.rect(t.accent, 0.0).line(t.text, 4.0), [288, 316, 32, 32], pop(0.35)),
        k.put("Home", k.caps("{Home}", 44.0, t.text, Left), [336, 304, 480, 56], words(0.35)),
        k.put("Away chip", k.rect(t.highlight, 0.0), [1600, 316, 32, 32], pop(0.35)),
        k.put("Away", k.caps("{Away}", 44.0, t.text, Right), [1104, 304, 480, 56], words(0.35)),
    ];
    let mut stat_fields = vec![field("Title", "Match stats"), field("Home", "HOME"), field("Away", "AWAY")];
    // Each row: the two figures, what they count, and a bar each way from
    // the middle. The bars are drawn to these sample figures: stretch
    // them to yours.
    for (i, (what, home, away, hw, aw)) in [("Possession", "58%", "42%", 372, 268), ("Shots", "14", "9", 388, 252), ("On target", "6", "3", 428, 212), ("Corners", "7", "4", 408, 232)].into_iter().enumerate() {
        let (n, y, d) = (i + 1, 392 + i as i32 * 128, 0.4 + i as f64 * 0.08);
        stats.extend([
            k.put(&format!("Row {n} rule"), k.rect(alpha(t.soft, 60), 0.0), [288, y - 16, 1344, 2], words(d)),
            k.put(&format!("Home {n}"), k.figure(&format!("{{Home {n}}}"), 72.0, t.text, Left), [288, y, 240, 72], words(d)),
            k.put(&format!("Stat {n}"), k.label(&format!("{{Stat {n}}}"), 28.0, t.soft, Center), [660, y, 600, 72], words(d)),
            k.put(&format!("Away {n}"), k.figure(&format!("{{Away {n}}}"), 72.0, t.text, Right), [1392, y, 240, 72], words(d)),
            k.put(&format!("Home bar {n}"), k.key(0.0), [956 - hw, y + 80, hw, 12], (anim(Motion::WipeLeft, 0.5, d + 0.1), fade(0.15))),
            k.put(&format!("Away bar {n}"), k.rect(t.highlight, 0.0), [964, y + 80, aw, 12], (anim(Motion::WipeRight, 0.5, d + 0.1), fade(0.15))),
        ]);
        stat_fields.extend([field(&format!("Stat {n}"), what), field(&format!("Home {n}"), home), field(&format!("Away {n}"), away)]);
    }
    let made = vec![
        Made {
            id: "scorebug",
            name: "Scorebug",
            layers: vec![
                k.put("Bar", k.panel(r), [96, 56, 600, 64], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [96, 56, 600, 4], back(Motion::WipeRight, 0.0)),
                k.put("Home chip", k.key(0.0), [96, 56, 12, 64], tab(Motion::WipeDown, 0.1)),
                k.put("Home", k.caps("{Home}", 42.0, t.text, Left), [124, 56, 104, 64], words(0.25)),
                cell("Home cell", [232, 56, 72, 64], 0.15),
                // A score swells once as it lands, the away side's a beat
                // after the home side's.
                k.on(k.put("Home score", k.figure("{Home score}", 52.0, t.panel, Center), [232, 56, 72, 64], words(0.3)), Rhythm::Pulse, 0.08, 0.6, 0.0, Repeat::Once),
                k.put("Away chip", k.rect(t.highlight, 0.0), [308, 56, 12, 64], tab(Motion::WipeDown, 0.15)),
                k.put("Away", k.caps("{Away}", 42.0, t.text, Left), [336, 56, 104, 64], words(0.3)),
                cell("Away cell", [444, 56, 72, 64], 0.2),
                k.on(k.put("Away score", k.figure("{Away score}", 52.0, t.panel, Center), [444, 56, 72, 64], words(0.35)), Rhythm::Pulse, 0.08, 0.6, 0.2, Repeat::Once),
                k.put("Period", k.label("{Period}", 24.0, t.highlight, Center).track(40.0), [524, 56, 64, 64], words(0.35)),
                k.put("Clock", k.clock(Clock::CountUp { format: "mm:ss".into() }, 38.0, t.text, Center), [588, 56, 104, 64], words(0.35)),
                // The flag hangs under the bar and breathes while it flies.
                k.on(k.put("Flag", k.rect(t.highlight, r).shadow(k.drop()), [96, 120, 236, 40], tab(Motion::WipeDown, 0.3)), Rhythm::Breathe, 0.3, 1.4, 0.4, Repeat::Loop),
                k.put("Flag label", k.label("{Flag}", 24.0, t.on_highlight, Center).track(60.0), [96, 120, 236, 40], words(0.45)),
            ],
            fields: vec![field("Home", "HOM"), field("Home score", "0"), field("Away", "AWY"), field("Away score", "0"), field("Period", "1ST"), field("Flag", "ADVANTAGE")],
        },
        Made {
            id: "player",
            name: "Player strap",
            layers: vec![
                k.put("Bar", k.panel(r), [232, 840, 728, 120], back(Motion::WipeRight, 0.05)),
                k.put("Edge", k.edge(), [232, 840, 728, 4], back(Motion::WipeRight, 0.05)),
                k.put("Foot", k.rect(t.highlight, 0.0), [232, 952, 728, 8], tab(Motion::WipeRight, 0.15)),
                // The number block stands taller than the bar.
                k.put("Number block", k.key(r).shadow(k.drop()), [96, 816, 136, 144], back(Motion::WipeUp, 0.0)),
                k.put("Number", k.figure("{Number}", 112.0, t.on_accent, Center), [96, 816, 136, 144], words(0.2)),
                k.put("Player", k.caps("{Player}", 64.0, t.text, Left), [260, 844, 680, 68], words(0.25)),
                k.put("Position", k.label("{Position}", 26.0, t.soft, Left), [260, 908, 680, 36], words(0.32)),
            ],
            fields: vec![field("Number", "10"), field("Player", "Player Name"), field("Position", "Forward  •  Team")],
        },
        Made {
            id: "goal",
            name: "Goal",
            layers: vec![
                k.put("Band", k.panel(0.0), [0, 784, 1920, 176], both(Motion::SlideLeft, 0.0)),
                k.put("Band top", k.rect(t.highlight, 0.0), [0, 776, 1920, 8], both(Motion::SlideRight, 0.05)),
                k.put("Block", k.key(0.0).form(k.lean(48.0)), [0, 784, 760, 176], both(Motion::SlideLeft, 0.08)),
                // Two stripes beside the block run on while it is up.
                k.on(k.put("Stripe 1", k.rect(t.highlight, 0.0).form(k.lean(48.0)), [736, 784, 72, 176], both(Motion::SlideLeft, 0.14)), Rhythm::Sway, 12.0, 0.8, 0.0, Repeat::Loop),
                k.on(k.put("Stripe 2", k.rect(alpha(t.highlight, 120), 0.0).form(k.lean(48.0)), [784, 784, 72, 176], both(Motion::SlideLeft, 0.18)), Rhythm::Sway, 12.0, 0.8, 0.15, Repeat::Loop),
                // The word lands with a swell.
                k.on(k.put("Label", k.caps("{Label}", 152.0, t.on_accent, Left).weight(800), [96, 784, 620, 176], (anim(Motion::Scale, 0.3, 0.2), fade(0.12))), Rhythm::Pulse, 0.06, 0.5, 0.0, Repeat::Once),
                k.put("Player", k.caps("{Player}", 72.0, t.text, Left), [904, 800, 920, 80], words(0.35)),
                k.put("Minute", k.label("{Minute}", 30.0, t.highlight, Left), [904, 888, 920, 44], words(0.42)),
            ],
            fields: vec![field("Label", "GOAL!"), field("Player", "Player Name"), field("Minute", "23'  •  Home 1, Away 0")],
        },
        Made {
            id: "final",
            name: "Final score",
            layers: vec![
                k.backdrop(),
                k.put("Glow", k.glow(Form::Ellipse, t.accent, 240.0), [560, 340, 800, 300], (fade(0.6), fade(0.2))),
                k.put("Board", k.panel(r), [200, 280, 1520, 472], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [200, 280, 1520, 4], back(Motion::WipeRight, 0.0)),
                k.put("Home chip", k.key(0.0), [200, 280, 24, 368], tab(Motion::WipeDown, 0.15)),
                k.put("Away chip", k.rect(t.highlight, 0.0), [1696, 280, 24, 368], tab(Motion::WipeDown, 0.15)),
                k.put("Tab", k.rect(t.highlight, r).shadow(k.drop()), [776, 232, 368, 64], tab(Motion::WipeUp, 0.15)),
                k.put("Label", k.caps("{Label}", 44.0, t.on_highlight, Center).track(40.0), [776, 232, 368, 64], words(0.3)),
                k.put("Home", k.caps("{Home}", 104.0, t.text, Right), [248, 344, 432, 240], words(0.35)),
                cell("Home cell", [720, 344, 216, 240], 0.2),
                k.put("Home score", k.figure("{Home score}", 216.0, t.panel, Center), [720, 344, 216, 240], (anim(Motion::Scale, 0.3, 0.4), fade(0.12))),
                cell("Away cell", [984, 344, 216, 240], 0.25),
                k.put("Away score", k.figure("{Away score}", 216.0, t.panel, Center), [984, 344, 216, 240], (anim(Motion::Scale, 0.3, 0.5), fade(0.12))),
                k.put("Away", k.caps("{Away}", 104.0, t.text, Left), [1240, 344, 432, 240], words(0.35)),
                k.put("Foot", k.inset(0.0), [200, 648, 1520, 104], back(Motion::WipeRight, 0.1)),
                k.put("Venue", k.label("{Venue}", 30.0, t.soft, Center), [248, 648, 1424, 104], words(0.55)),
            ],
            fields: vec![field("Label", "FULL TIME"), field("Home", "HOME"), field("Home score", "0"), field("Away", "AWAY"), field("Away score", "0"), field("Venue", "Stadium name  •  Attendance 24,000")],
        },
        Made { id: "stats", name: "Match stats", layers: stats, fields: stat_fields },
        Made {
            id: "next",
            name: "Up next",
            layers: vec![
                k.put("Card", k.panel(r), [96, 768, 880, 192], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [96, 768, 880, 4], back(Motion::WipeRight, 0.0)),
                k.put("Foot", k.inset(0.0), [96, 896, 880, 64], back(Motion::WipeRight, 0.08)),
                k.put("Tab", k.rect(t.highlight, r).shadow(k.drop()), [96, 720, 224, 52], tab(Motion::WipeUp, 0.12)),
                k.put("Label", k.caps("{Label}", 34.0, t.on_highlight, Center).track(40.0), [96, 720, 224, 52], words(0.25)),
                k.put("Home chip", k.key(0.0), [96, 772, 12, 124], tab(Motion::WipeDown, 0.15)),
                k.put("Home", k.caps("{Home}", 72.0, t.text, Left), [136, 772, 336, 124], words(0.3)),
                k.put("V block", k.rect(t.text, 0.0), [504, 800, 64, 64], pop(0.3)),
                k.put("V", k.figure("V", 44.0, t.panel, Center), [504, 800, 64, 64], pop(0.35)),
                k.put("Away", k.caps("{Away}", 72.0, t.text, Right), [600, 772, 336, 124], words(0.3)),
                k.put("Away chip", k.rect(t.highlight, 0.0), [964, 772, 12, 124], tab(Motion::WipeDown, 0.15)),
                k.put("When", k.label("{When}", 28.0, t.text, Left), [136, 896, 400, 64], words(0.4)),
                k.put("Where", k.label("{Where}", 28.0, t.soft, Right), [536, 896, 400, 64], words(0.45)),
            ],
            fields: vec![field("Label", "UP NEXT"), field("Home", "Home"), field("Away", "Away"), field("When", "Saturday 15:00"), field("Where", "Stadium name")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("next", "Up next", 2, None, &[("Home", "Lions"), ("Away", "Hawks")]),
        ("scorebug", "Scorebug", 3, None, &[("Home", "LIO"), ("Away", "HAW")]),
        ("player", "Player strap", 2, Some(6.0), &[]),
        ("goal", "Goal", 4, Some(4.0), &[]),
        ("stats", "Match stats", 1, None, &[("Home", "Lions"), ("Away", "Hawks")]),
        ("final", "Final score", 1, None, &[("Home", "LIONS"), ("Away", "HAWKS"), ("Home score", "2"), ("Away score", "1")]),
    ];
    (made, plan)
}

/// Esports: aggressive and angular. Everything leans: parallelograms with
/// hard cuts, italic capitals, a glow of the key color behind what
/// matters, and screens split on the diagonal. Things slam in from the
/// sides.
fn esports_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let slab = |slant: f32| k.panel(0.0).form(k.lean(slant));
    let cut = |slant: f32| k.key(0.0).form(k.lean(slant));
    let hot = |slant: f32| k.rect(t.highlight, 0.0).form(k.lean(slant));
    let pip = |name: &str, x: i32, lit: bool, delay: f64| k.put(name, k.rect(if lit { t.highlight } else { alpha(t.soft, 90) }, 0.0).form(k.lean(8.0)), [x, 136, 40, 12], pop(delay));
    let made = vec![
        Made {
            id: "versus",
            name: "Versus",
            layers: vec![
                k.backdrop(),
                // The screen is split on the diagonal: the key color to
                // the left, the dark to the right.
                k.put("Left field", k.key(0.0), [0, 0, 320, 1080], both(Motion::SlideLeft, 0.0)),
                k.put("Left cut", cut(320.0), [0, 0, 1080, 1080], both(Motion::SlideLeft, 0.0)),
                k.put("Split glow", k.glow(k.lean(320.0), t.highlight, 80.0), [1008, 0, 344, 1080], (fade(0.5), fade(0.15))),
                k.put("Split", hot(320.0), [1008, 0, 344, 1080], both(Motion::SlideUp, 0.1)),
                k.put("Split shade", k.blend(t.back_from, t.back_to, 90.0, 0.0).form(k.lean(320.0)), [1032, 0, 344, 1080], both(Motion::SlideDown, 0.1)),
                k.put("Team 1", k.caps("{Team 1}", 168.0, t.on_accent, Left).italic().weight(800), [96, 280, 760, 200], both(Motion::SlideLeft, 0.2)),
                k.put("Tag 1", k.label("{Tag 1}", 30.0, t.on_accent, Left), [96, 476, 640, 44], words(0.45)),
                k.put("Team 2", k.caps("{Team 2}", 168.0, t.text, Right).italic().weight(800), [1064, 560, 760, 200], both(Motion::SlideRight, 0.2)),
                k.put("Tag 2", k.label("{Tag 2}", 30.0, t.soft, Right), [1184, 756, 640, 44], words(0.45)),
                // The badge in the middle beats.
                k.on(k.put("VS glow", k.glow(k.lean(40.0), t.highlight, 96.0), [848, 456, 224, 168], pop(0.35)), Rhythm::Breathe, 0.5, 1.6, 0.0, Repeat::Loop),
                k.on(k.put("VS block", hot(40.0), [848, 456, 224, 168], pop(0.35)), Rhythm::Pulse, 0.05, 1.6, 0.0, Repeat::Loop),
                k.put("VS", k.figure("VS", 120.0, t.on_highlight, Center).italic(), [848, 456, 224, 168], pop(0.45)),
                k.put("Event bar", slab(24.0), [96, 904, 720, 72], back(Motion::WipeRight, 0.3)),
                k.put("Event key", hot(24.0), [96, 904, 48, 72], tab(Motion::WipeRight, 0.4)),
                k.put("Event", k.label("{Event}", 28.0, t.text, Left), [168, 904, 620, 72], words(0.5)),
            ],
            fields: vec![field("Team 1", "TEAM ONE"), field("Tag 1", "Upper bracket"), field("Team 2", "TEAM TWO"), field("Tag 2", "Lower bracket"), field("Event", "Grand final  •  Best of three")],
        },
        Made {
            id: "scorebug",
            name: "Match bar",
            layers: vec![
                k.put("Glow", k.glow(k.lean(24.0), t.accent, 64.0), [824, 56, 272, 72], (fade(0.5), fade(0.15))),
                k.put("Left bar", slab(24.0), [432, 56, 520, 72], both(Motion::SlideLeft, 0.0)),
                k.put("Right bar", slab(24.0), [968, 56, 520, 72], both(Motion::SlideRight, 0.0)),
                k.put("Left key", cut(24.0), [432, 56, 40, 72], tab(Motion::WipeRight, 0.15)),
                k.put("Right key", hot(24.0), [1448, 56, 40, 72], tab(Motion::WipeLeft, 0.15)),
                k.put("Team 1", k.caps("{Team 1}", 44.0, t.text, Right).italic(), [488, 56, 320, 72], words(0.3)),
                k.put("Team 2", k.caps("{Team 2}", 44.0, t.text, Left).italic(), [1112, 56, 320, 72], words(0.3)),
                k.put("Centre", k.rect(t.text, 0.0).form(k.lean(24.0)).shadow(k.drop()), [824, 56, 272, 80], (anim(Motion::Scale, 0.3, 0.1), fade(0.12))),
                // Scores swell as they land, one after the other.
                k.on(k.put("Score 1", k.figure("{Score 1}", 72.0, t.panel, Center).italic(), [848, 56, 88, 80], words(0.35)), Rhythm::Pulse, 0.08, 0.6, 0.0, Repeat::Once),
                k.put("Dash", k.rect(t.panel, 0.0).form(k.lean(4.0)), [944, 92, 32, 8], pop(0.35)),
                k.on(k.put("Score 2", k.figure("{Score 2}", 72.0, t.panel, Center).italic(), [984, 56, 88, 80], words(0.4)), Rhythm::Pulse, 0.08, 0.6, 0.2, Repeat::Once),
                // Series pips: lit for a map won. Light the next by
                // giving it the lit one's fill.
                pip("Pip 1.1", 664, true, 0.45),
                pip("Pip 1.2", 712, false, 0.5),
                pip("Pip 1.3", 760, false, 0.55),
                pip("Pip 2.1", 1120, true, 0.45),
                pip("Pip 2.2", 1168, false, 0.5),
                pip("Pip 2.3", 1216, false, 0.55),
                k.put("Map tab", slab(12.0), [840, 136, 240, 40], tab(Motion::WipeDown, 0.3)),
                k.put("Map", k.label("{Map}", 24.0, t.highlight, Center).track(60.0), [840, 136, 240, 40], words(0.45)),
            ],
            fields: vec![field("Team 1", "TEAM ONE"), field("Score 1", "0"), field("Score 2", "0"), field("Team 2", "TEAM TWO"), field("Map", "MAP 1 OF 3")],
        },
        Made {
            id: "caster",
            name: "Caster strap",
            layers: vec![
                k.put("Glow", k.glow(k.lean(32.0), t.accent, 56.0), [96, 868, 96, 92], (fade(0.5), fade(0.15))),
                k.put("Bar", slab(32.0), [128, 868, 720, 92], both(Motion::SlideLeft, 0.0)),
                k.put("Key", cut(32.0), [96, 868, 96, 92], both(Motion::SlideLeft, 0.08)),
                k.put("Key cut", hot(32.0), [176, 868, 44, 92], both(Motion::SlideLeft, 0.14)),
                k.put("Role tab", hot(16.0).shadow(k.drop()), [232, 828, 320, 44], tab(Motion::WipeRight, 0.2)),
                k.put("Role", k.label("{Role}", 24.0, t.on_highlight, Left).track(60.0), [260, 828, 276, 44], words(0.35)),
                k.put("Name", k.caps("{Name}", 60.0, t.text, Left).italic(), [248, 868, 580, 92], words(0.3)),
            ],
            fields: vec![field("Name", "Caster Name"), field("Role", "Play by play")],
        },
        Made {
            id: "player",
            name: "Player cam tag",
            layers: vec![
                k.put("Bar", slab(20.0), [96, 904, 500, 56], both(Motion::SlideLeft, 0.0)),
                k.put("Team block", cut(20.0).shadow(k.drop()), [96, 896, 148, 64], both(Motion::SlideLeft, 0.08)),
                k.put("Team", k.caps("{Team}", 36.0, t.on_accent, Center).italic(), [100, 896, 132, 64], words(0.25)),
                k.put("Player", k.caps("{Player}", 40.0, t.text, Left).italic(), [264, 904, 320, 56], words(0.3)),
                k.put("Foot", hot(4.0), [236, 952, 360, 8], tab(Motion::WipeRight, 0.2)),
            ],
            fields: vec![field("Team", "ONE"), field("Player", "PlayerOne")],
        },
        Made {
            id: "break",
            name: "Break",
            layers: vec![
                k.backdrop(),
                k.put("Band glow", k.glow(k.lean(160.0), t.accent, 120.0), [0, 384, 1920, 312], (fade(0.6), fade(0.15))),
                k.put("Band", slab(160.0), [0, 384, 1920, 312], both(Motion::SlideLeft, 0.0)),
                // Three cuts at the band's end run on, one after another.
                k.on(k.put("Cut 1", cut(160.0), [1296, 384, 280, 312], both(Motion::SlideRight, 0.1)), Rhythm::Sway, -16.0, 1.2, 0.0, Repeat::Loop),
                k.on(k.put("Cut 2", hot(160.0), [1432, 384, 240, 312], both(Motion::SlideRight, 0.15)), Rhythm::Sway, -16.0, 1.2, 0.15, Repeat::Loop),
                k.on(k.put("Cut 3", cut(160.0), [1552, 384, 208, 312], both(Motion::SlideRight, 0.2)), Rhythm::Sway, -16.0, 1.2, 0.3, Repeat::Loop),
                k.put("Tab", hot(16.0).shadow(k.drop()), [176, 344, 240, 56], tab(Motion::WipeRight, 0.25)),
                k.put("Label", k.caps("{Label}", 36.0, t.on_highlight, Center).italic().track(40.0), [176, 344, 240, 56], words(0.4)),
                k.put("Title", k.caps("{Title}", 136.0, t.text, Left).italic().weight(800), [200, 404, 1100, 180], both(Motion::SlideLeft, 0.25)),
                k.put("Next", k.label("{Next}", 30.0, t.soft, Left), [200, 596, 760, 48], words(0.5)),
                k.put("Timer", k.clock(Clock::Countdown { seconds: 300.0, format: "m:ss".into() }, 72.0, t.highlight, Right).italic(), [960, 584, 300, 80], words(0.55)),
            ],
            fields: vec![field("Label", "BREAK"), field("Title", "Back soon"), field("Next", "Next  •  Map two")],
        },
        Made {
            id: "winner",
            name: "Winner",
            layers: vec![
                k.backdrop(),
                k.on(k.put("Glow", k.glow(k.lean(120.0), t.highlight, 200.0), [360, 380, 1200, 320], (fade(0.6), fade(0.15))), Rhythm::Breathe, 0.4, 2.4, 0.0, Repeat::Loop),
                k.put("Back slab", cut(120.0), [176, 352, 1568, 376], both(Motion::SlideRight, 0.0)),
                k.put("Slab", slab(120.0), [224, 376, 1472, 328], both(Motion::SlideLeft, 0.08)),
                k.put("Tab", hot(24.0).shadow(k.drop()), [376, 328, 320, 72], tab(Motion::WipeRight, 0.25)),
                k.on(k.put("Label", k.caps("{Label}", 48.0, t.on_highlight, Center).italic().track(60.0), [376, 328, 320, 72], words(0.4)), Rhythm::Pulse, 0.06, 0.6, 0.2, Repeat::Once),
                k.put("Team", k.caps("{Team}", 200.0, t.text, Center).italic().weight(800), [320, 400, 1280, 232], (anim(Motion::Scale, 0.35, 0.3), fade(0.12))),
                k.put("Detail", k.label("{Detail}", 32.0, t.highlight, Center), [320, 628, 1280, 52], words(0.55)),
            ],
            fields: vec![field("Label", "WINNER"), field("Team", "TEAM ONE"), field("Detail", "2 maps to 1")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("versus", "Versus", 1, None, &[]),
        ("scorebug", "Match bar", 3, None, &[]),
        ("caster", "Caster: play by play", 2, Some(6.0), &[]),
        ("caster", "Caster: analyst", 2, Some(6.0), &[("Name", "Analyst Name"), ("Role", "Analysis")]),
        ("player", "Player cam: PlayerOne", 4, None, &[]),
        ("player", "Player cam: PlayerTwo", 4, None, &[("Team", "TWO"), ("Player", "PlayerTwo")]),
        ("break", "Break", 1, None, &[]),
        ("winner", "Winner", 1, None, &[]),
    ];
    (made, plan)
}

/// Podcast and talk: warm and editorial. Serif names and titles against
/// small spaced labels, a disc that overlaps the end of every strap (the
/// microphone's roundness), thin rules, and cards that read like a page.
/// Things fade and settle; nothing slams.
fn podcast_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let r = k.r(1.0).max(8.0 * k.ky);
    let ring = |color: Color, width: f32| k.shape(Form::Ellipse, Paint::Solid(alpha(color, 0)), 0.0).line(color, width * k.ky);
    let orb = || k.shape(Form::Ellipse, Paint::Gradient { from: t.accent, to: t.accent_to, angle: 60.0 }, 0.0).shadow(k.drop());
    // A guest's strap, with its disc at the left end or the right.
    let guest = |left: bool| -> Vec<Layer> {
        let (side, wipe, slide) = if left { (Left, Motion::WipeRight, Motion::SlideLeft) } else { (Right, Motion::WipeLeft, Motion::SlideRight) };
        let x = |from_left: i32, w: i32| if left { 96 + from_left } else { 1824 - from_left - w };
        vec![
            k.put("Card", k.panel(r), [x(64, 720), 852, 720, 108], back(wipe, 0.05)),
            k.put("Edge", k.edge(), [x(64, 720), 852, 720, 4], back(wipe, 0.05)),
            k.put("Foot", k.rect(t.highlight, 0.0), [x(164, 96), 956, 96, 4], tab(wipe, 0.3)),
            k.put("Disc", orb(), [x(0, 136), 832, 136, 136], (anim(Motion::Scale, 0.35, 0.0), fade(0.15))),
            k.put("Ring", ring(t.on_accent, 4.0), [x(16, 104), 848, 104, 104], pop(0.15)),
            k.put("Dot", k.disc(t.on_accent), [x(52, 32), 884, 32, 32], pop(0.2)),
            k.put("Name", k.serif("{Name}", 52.0, t.text, side).weight(600), [x(164, 596), 856, 596, 64], (anim(slide, 0.3, 0.2), fade(0.12))),
            k.put("About", k.label("{About}", 24.0, t.soft, side), [x(164, 596), 916, 596, 36], words(0.3)),
        ]
    };
    let made = vec![
        Made {
            id: "title",
            name: "Episode title",
            layers: vec![
                k.backdrop(),
                k.put("Glow", k.glow(Form::Ellipse, t.accent, 240.0), [1240, 280, 520, 520], (fade(0.6), fade(0.2))),
                // The rings breathe out from the disc, one after another.
                k.on(k.put("Ring 2", ring(t.soft, 2.0), [1176, 216, 648, 648], pop(0.3)), Rhythm::Breathe, 0.6, 3.0, 0.5, Repeat::Loop),
                k.on(k.put("Ring 1", ring(t.soft, 2.0), [1256, 296, 488, 488], pop(0.2)), Rhythm::Breathe, 0.6, 3.0, 0.0, Repeat::Loop),
                k.put("Disc", orb(), [1336, 376, 328, 328], (anim(Motion::Scale, 0.4, 0.0), fade(0.2))),
                k.put("Number", k.serif("{Number}", 200.0, t.on_accent, Center).weight(600), [1336, 376, 328, 328], words(0.35)),
                k.put("Show", k.label("{Show}", 30.0, t.highlight, Left), [96, 264, 960, 48], words(0.2)),
                k.rule("Rule", t.soft, [96, 328, 960, 2], 0.25),
                k.put("Episode", k.serif("{Episode}", 128.0, t.text, Left).top(), [96, 352, 1040, 320], rise(0.3)),
                k.put("With", k.body("{With}", 40.0, t.soft, Left), [96, 700, 960, 56], words(0.55)),
            ],
            fields: vec![field("Show", "The Show"), field("Number", "1"), field("Episode", "The title of this episode"), field("With", "With Guest Name")],
        },
        Made { id: "guest-left", name: "Guest, left", layers: guest(true), fields: vec![field("Name", "Guest Name"), field("About", "What they do")] },
        Made { id: "guest-right", name: "Guest, right", layers: guest(false), fields: vec![field("Name", "Host Name"), field("About", "Host")] },
        Made {
            id: "topic",
            name: "Topic bar",
            layers: vec![
                k.put("Bar", k.panel(r), [96, 868, 1040, 92], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [96, 868, 1040, 4], back(Motion::WipeRight, 0.0)),
                k.put("Chapter tile", k.key(r), [96, 868, 112, 92], tab(Motion::WipeRight, 0.1)),
                k.put("Chapter", k.serif("{Chapter}", 56.0, t.on_accent, Center).weight(600), [96, 868, 112, 92], words(0.25)),
                k.put("Label", k.label("Topic", 24.0, t.highlight, Left), [240, 872, 240, 36], words(0.3)),
                k.put("Title", k.serif("{Title}", 40.0, t.text, Left), [240, 904, 872, 48], words(0.35)),
            ],
            fields: vec![field("Chapter", "01"), field("Title", "Chapter title")],
        },
        Made {
            id: "quote",
            name: "Quote card",
            layers: vec![
                k.put("Card", k.panel(r), [96, 616, 1200, 344], back(Motion::WipeUp, 0.0)),
                k.put("Edge", k.edge(), [96, 616, 1200, 4], back(Motion::WipeUp, 0.0)),
                k.put("Mark disc", orb(), [144, 568, 96, 96], pop(0.2)),
                k.put("Mark", k.serif("“", 120.0, t.on_accent, Center).weight(600), [144, 592, 96, 96], pop(0.3)),
                k.put("Quote", k.serif("{Quote}", 48.0, t.text, Left).italic().weight(400).top(), [144, 688, 1104, 180], words(0.35)),
                k.rule("Rule", t.highlight, [144, 884, 96, 4], 0.45),
                k.put("Who", k.label("{Who}", 26.0, t.soft, Left), [264, 868, 800, 36], words(0.5)),
            ],
            fields: vec![field("Quote", "The words they said that are worth reading as well as hearing, set large enough to take in."), field("Who", "Guest Name")],
        },
        Made {
            id: "sponsor",
            name: "Sponsor read",
            layers: vec![
                k.put("Card", k.panel(r), [1224, 584, 600, 376], both(Motion::SlideRight, 0.0)),
                k.put("Edge", k.edge(), [1224, 584, 600, 4], both(Motion::SlideRight, 0.0)),
                k.put("Label", k.label("{Label}", 24.0, t.highlight, Left), [1264, 608, 520, 40], words(0.3)),
                k.rule("Rule", t.soft, [1264, 656, 520, 2], 0.3),
                k.put("Sponsor", k.serif("{Sponsor}", 72.0, t.text, Left).weight(600), [1264, 672, 520, 96], words(0.35)),
                k.put("Offer", k.body("{Offer}", 28.0, t.soft, Left).top(), [1264, 776, 520, 80], words(0.42)),
                k.put("Code pill", k.key(540.0 * k.ky), [1264, 880, 320, 56], pop(0.45)),
                k.put("Code", k.label("{Code}", 26.0, t.on_accent, Center), [1264, 880, 320, 56], words(0.55)),
            ],
            fields: vec![field("Label", "Supported by"), field("Sponsor", "Sponsor Name"), field("Offer", "A line about the offer, as it is read out."), field("Code", "Code SHOW")],
        },
        Made {
            id: "on-air",
            name: "On air",
            layers: vec![
                k.put("Tag", k.panel(540.0 * k.ky), [96, 56, 376, 56], both(Motion::SlideUp, 0.0)),
                // The light beats inside a ring that breathes.
                k.on(k.put("Halo", k.glow(Form::Ellipse, t.highlight, 24.0), [116, 72, 24, 24], pop(0.25)), Rhythm::Breathe, 0.7, 1.6, 0.4, Repeat::Loop),
                k.on(k.put("Light", k.disc(t.highlight), [116, 72, 24, 24], pop(0.25)), Rhythm::Pulse, 0.2, 1.6, 0.0, Repeat::Loop),
                k.put("Label", k.label("{Label}", 24.0, t.text, Left), [156, 56, 188, 56], words(0.3)),
                k.put("Divider", k.rect(t.soft, 0.0), [352, 72, 2, 24], words(0.3)),
                k.put("Time", k.clock(Clock::CountUp { format: "mm:ss".into() }, 32.0, t.text, Center), [356, 56, 108, 56], words(0.35)),
            ],
            fields: vec![field("Label", "Recording")],
        },
        Made {
            id: "end",
            name: "End card",
            layers: vec![
                k.backdrop(),
                k.put("Glow", k.glow(Form::Ellipse, t.accent, 240.0), [700, 180, 520, 320], (fade(0.6), fade(0.2))),
                k.put("Disc", orb(), [896, 216, 128, 128], (anim(Motion::Scale, 0.4, 0.0), fade(0.2))),
                k.put("Ring", ring(t.on_accent, 4.0), [916, 236, 88, 88], pop(0.2)),
                k.put("Dot", k.disc(t.on_accent), [944, 264, 32, 32], pop(0.25)),
                k.put("Title", k.serif("{Title}", 128.0, t.text, Center), [160, 392, 1600, 168], rise(0.3)),
                k.rule("Rule", t.highlight, [912, 592, 96, 4], 0.5),
                k.put("Next", k.label("{Next}", 30.0, t.soft, Center), [160, 628, 1600, 48], words(0.55)),
                k.put("Where", k.body("{Where}", 36.0, t.text, Center), [160, 692, 1600, 56], words(0.6)),
            ],
            fields: vec![field("Title", "Thanks for listening"), field("Next", "New episodes every week"), field("Where", "Subscribe wherever you listen")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("title", "Episode title", 1, None, &[]),
        ("on-air", "On air", 3, None, &[]),
        ("guest-right", "Host", 2, Some(6.0), &[]),
        ("guest-left", "Guest", 2, Some(6.0), &[]),
        ("topic", "Topic 1", 2, None, &[("Title", "How it started")]),
        ("quote", "Quote", 2, Some(10.0), &[]),
        ("topic", "Topic 2", 2, None, &[("Chapter", "02"), ("Title", "What comes next")]),
        ("sponsor", "Sponsor read", 4, Some(20.0), &[]),
        ("end", "End card", 1, None, &[]),
    ];
    (made, plan)
}

/// Conference and corporate: restrained and typographic. Generous space,
/// hairline rules in place of boxes, a serif for titles and people, one
/// thin key line down the left of each graphic, and small spaced labels
/// in columns. Rules draw across; type fades.
fn conference_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let hair = alpha(t.soft, 120);
    let mut agenda = vec![
        k.backdrop(),
        k.put("Key line", k.key(0.0), [96, 120, 4, 840], tab(Motion::WipeDown, 0.0)),
        k.put("Label", k.label("{Label}", 28.0, t.highlight, Left), [144, 120, 800, 40], words(0.15)),
        k.put("Title", k.serif("{Title}", 104.0, t.text, Left), [144, 168, 1200, 136], rise(0.2)),
    ];
    let mut agenda_fields = vec![field("Label", "Agenda"), field("Title", "Today")];
    for (i, (time, what, who)) in [("09:00", "Doors and coffee", "Foyer"), ("09:30", "Opening keynote", "Main stage"), ("11:00", "Workshops", "Rooms 1 to 4"), ("13:00", "Lunch", "Terrace"), ("14:00", "Panel and questions", "Main stage")].into_iter().enumerate() {
        let (n, y, d) = (i + 1, 352 + i as i32 * 120, 0.35 + i as f64 * 0.08);
        agenda.extend([
            k.rule(&format!("Rule {n}"), hair, [144, y, 1680, 2], d),
            k.put(&format!("Time {n}"), k.body(&format!("{{Time {n}}}"), 48.0, t.highlight, Left).weight(600), [144, y + 4, 240, 116], words(d + 0.1)),
            k.put(&format!("Item {n}"), k.serif(&format!("{{Item {n}}}"), 52.0, t.text, Left), [400, y + 4, 960, 116], words(d + 0.15)),
            k.put(&format!("Where {n}"), k.label(&format!("{{Where {n}}}"), 26.0, t.soft, Right), [1376, y + 4, 448, 116], words(d + 0.2)),
        ]);
        agenda_fields.extend([field(&format!("Time {n}"), time), field(&format!("Item {n}"), what), field(&format!("Where {n}"), who)]);
    }
    agenda.push(k.rule("Rule 6", hair, [144, 952, 1680, 2], 0.8));
    let made = vec![
        Made {
            id: "session",
            name: "Session title",
            layers: vec![
                k.backdrop(),
                k.put("Key line", k.key(0.0), [96, 240, 4, 600], tab(Motion::WipeDown, 0.0)),
                k.put("Track", k.label("{Track}", 28.0, t.highlight, Left), [144, 240, 800, 40], words(0.15)),
                k.put("Time", k.body("{Time}", 40.0, t.text, Right).weight(600), [1424, 232, 400, 56], words(0.2)),
                k.rule("Top rule", hair, [144, 304, 1680, 2], 0.2),
                k.put("Session", k.serif("{Session}", 136.0, t.text, Left).top(), [144, 336, 1560, 340], rise(0.3)),
                k.rule("Foot rule", hair, [144, 712, 1680, 2], 0.45),
                k.put("Speaker", k.serif("{Speaker}", 52.0, t.text, Left).weight(600), [144, 736, 1000, 72], words(0.55)),
                k.put("Company", k.label("{Company}", 26.0, t.soft, Left), [144, 804, 1000, 36], words(0.6)),
                k.put("Event", k.label("{Event}", 26.0, t.soft, Right), [1224, 752, 600, 40], words(0.6)),
            ],
            fields: vec![field("Track", "Main stage"), field("Time", "10:30"), field("Session", "The title of the session, as printed"), field("Speaker", "Speaker Name"), field("Company", "Role, Company"), field("Event", "Event name 2026")],
        },
        Made {
            id: "speaker",
            name: "Speaker strap",
            layers: vec![
                k.put("Panel", k.panel(0.0), [96, 832, 1008, 128], back(Motion::WipeRight, 0.0)),
                k.put("Edge", k.edge(), [96, 832, 1008, 2], back(Motion::WipeRight, 0.0)),
                k.put("Key line", k.key(0.0), [96, 832, 4, 128], tab(Motion::WipeDown, 0.1)),
                k.put("Name", k.serif("{Name}", 56.0, t.text, Left).weight(600), [132, 840, 660, 72], words(0.25)),
                k.put("Role", k.label("{Role}", 24.0, t.soft, Left), [132, 908, 660, 36], words(0.32)),
                k.put("Divider", k.rect(hair, 0.0), [816, 856, 2, 80], tab(Motion::WipeDown, 0.25)),
                k.put("Company", k.label("{Company}", 26.0, t.highlight, Left).track(60.0), [848, 856, 232, 80], words(0.4)),
            ],
            fields: vec![field("Name", "Speaker Name"), field("Role", "Job title"), field("Company", "Company")],
        },
        Made { id: "agenda", name: "Agenda", layers: agenda, fields: agenda_fields },
        Made {
            id: "break",
            name: "Holding slide",
            layers: vec![
                k.backdrop(),
                k.rule("Top rule", hair, [560, 296, 800, 2], 0.1),
                k.put("Label", k.label("{Label}", 28.0, t.highlight, Center), [560, 316, 800, 48], words(0.2)),
                k.put("Title", k.serif("{Title}", 136.0, t.text, Center), [160, 380, 1600, 176], rise(0.25)),
                // The time left swells a little, slowly, and the marks
                // either side of it breathe in turn.
                k.on(k.put("Timer", LayerKind::Clock { clock: Clock::Countdown { seconds: 900.0, format: "mm:ss".into() }, style: k.style(t.text_font, 112.0, 600, t.highlight, Center) }, [660, 580, 600, 144], words(0.45)), Rhythm::Pulse, 0.02, 2.0, 0.0, Repeat::Loop),
                k.on(k.put("Mark left", k.rect(t.accent, 0.0).form(Form::Polygon { sides: 4 }), [620, 640, 24, 24], pop(0.5)), Rhythm::Breathe, 0.6, 2.0, 0.0, Repeat::Loop),
                k.on(k.put("Mark right", k.rect(t.accent, 0.0).form(Form::Polygon { sides: 4 }), [1276, 640, 24, 24], pop(0.5)), Rhythm::Breathe, 0.6, 2.0, 1.0, Repeat::Loop),
                k.rule("Foot rule", hair, [560, 756, 800, 2], 0.5),
                k.put("Next", k.body("{Next}", 36.0, t.soft, Center), [360, 780, 1200, 56], words(0.6)),
            ],
            fields: vec![field("Label", "Short break"), field("Title", "We resume in"), field("Next", "Next: workshops in rooms 1 to 4")],
        },
        Made {
            id: "qa",
            name: "Questions",
            layers: vec![
                k.put("Panel", k.panel(0.0), [96, 744, 800, 216], back(Motion::WipeUp, 0.0)),
                k.put("Edge", k.edge(), [96, 744, 800, 2], back(Motion::WipeUp, 0.0)),
                k.put("Key line", k.key(0.0), [96, 744, 4, 216], tab(Motion::WipeDown, 0.1)),
                // Two marks beside the label breathe in turn: questions are
                // open.
                k.on(k.put("Mark 1", k.rect(t.accent, 0.0).form(Form::Polygon { sides: 4 }), [832, 772, 16, 16], pop(0.3)), Rhythm::Breathe, 0.6, 2.0, 0.0, Repeat::Loop),
                k.on(k.put("Mark 2", k.rect(t.accent, 0.0).form(Form::Polygon { sides: 4 }), [856, 772, 16, 16], pop(0.35)), Rhythm::Breathe, 0.6, 2.0, 1.0, Repeat::Loop),
                k.put("Label", k.label("{Label}", 24.0, t.highlight, Left), [132, 760, 600, 40], words(0.25)),
                k.put("Ask", k.serif("{Ask}", 72.0, t.text, Left).weight(600), [132, 800, 740, 88], words(0.3)),
                k.rule("Rule", hair, [132, 896, 732, 2], 0.35),
                k.put("How", k.body("{How}", 30.0, t.soft, Left), [132, 904, 740, 48], words(0.42)),
            ],
            fields: vec![field("Label", "Q and A"), field("Ask", "Your questions"), field("How", "Ask at event.example/ask")],
        },
        Made {
            id: "thanks",
            name: "Sponsors",
            layers: vec![
                k.backdrop(),
                k.put("Key line", k.key(0.0), [96, 120, 4, 840], tab(Motion::WipeDown, 0.0)),
                k.put("Label", k.label("{Label}", 28.0, t.highlight, Left), [144, 120, 800, 40], words(0.15)),
                k.put("Title", k.serif("{Title}", 88.0, t.text, Left), [144, 168, 1600, 120], rise(0.2)),
                k.rule("Rule 1", hair, [144, 336, 1680, 2], 0.3),
                k.put("Tier 1", k.label("{Tier 1}", 26.0, t.soft, Left), [144, 352, 320, 160], words(0.4)),
                k.put("Sponsors 1", k.serif("{Sponsors 1}", 96.0, t.text, Left).weight(600), [480, 352, 1344, 160], words(0.45)),
                k.rule("Rule 2", hair, [144, 528, 1680, 2], 0.4),
                k.put("Tier 2", k.label("{Tier 2}", 26.0, t.soft, Left), [144, 544, 320, 128], words(0.5)),
                k.put("Sponsors 2", k.serif("{Sponsors 2}", 60.0, t.text, Left), [480, 544, 1344, 128], words(0.55)),
                k.rule("Rule 3", hair, [144, 688, 1680, 2], 0.5),
                k.put("Tier 3", k.label("{Tier 3}", 26.0, t.soft, Left), [144, 704, 320, 104], words(0.6)),
                k.put("Sponsors 3", k.serif("{Sponsors 3}", 40.0, t.text, Left), [480, 704, 1344, 104], words(0.65)),
                k.rule("Rule 4", hair, [144, 824, 1680, 2], 0.6),
                k.put("Note", k.body("{Note}", 30.0, t.soft, Left), [144, 848, 1600, 48], words(0.75)),
            ],
            fields: vec![
                field("Label", "With thanks"),
                field("Title", "Our sponsors"),
                field("Tier 1", "Headline"),
                field("Sponsors 1", "Sponsor One"),
                field("Tier 2", "Gold"),
                field("Sponsors 2", "Sponsor Two   Sponsor Three"),
                field("Tier 3", "Supporting"),
                field("Sponsors 3", "Sponsor Four   Sponsor Five   Sponsor Six   Sponsor Seven"),
                field("Note", "And to everyone who came"),
            ],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("break", "Doors: starting soon", 1, None, &[("Label", "Welcome"), ("Title", "We begin in"), ("Next", "First: opening keynote")]),
        ("agenda", "Agenda", 1, None, &[]),
        ("session", "Keynote", 1, None, &[("Session", "Opening keynote"), ("Time", "09:30")]),
        ("speaker", "Speaker", 2, Some(8.0), &[]),
        ("qa", "Questions", 2, None, &[]),
        ("break", "Break", 1, None, &[]),
        ("session", "Workshops", 1, None, &[("Track", "Rooms 1 to 4"), ("Time", "11:00"), ("Session", "Workshops"), ("Speaker", "Four rooms, four topics"), ("Company", "Pick one and head over")]),
        ("thanks", "Sponsors", 1, None, &[]),
    ];
    (made, plan)
}

/// Worship: calm and centred. Everything is set on the middle of the
/// screen in a serif, with a small diamond and a short rule as the only
/// ornament, soft wide panels with round corners, and light behind the
/// words. Things fade, slowly.
fn worship_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left};
    let r = k.r(1.0).max(8.0 * k.ky);
    let slow = |delay: f64| -> Moves { (anim(Motion::Fade, 0.6, delay), fade(0.3)) };
    let diamond = |color: Color| k.rect(color, 0.0).form(Form::Polygon { sides: 4 });
    // The ornament: a diamond with a short rule either side, centred on
    // `cx`.
    let ornament = |cx: i32, y: i32, color: Color, delay: f64| -> Vec<Layer> {
        vec![
            k.put("Rule left", k.rect(color, 0.0), [cx - 140, y + 6, 112, 4], (anim(Motion::WipeLeft, 0.5, delay), fade(0.3))),
            k.put("Diamond", diamond(color), [cx - 8, y, 16, 16], pop(delay)),
            k.put("Rule right", k.rect(color, 0.0), [cx + 28, y + 6, 112, 4], (anim(Motion::WipeRight, 0.5, delay), fade(0.3))),
        ]
    };
    let mut welcome = vec![
        k.backdrop(),
        // Light behind the words, breathing slowly, and a wider light
        // behind that a beat after.
        k.on(k.put("Far light", k.glow(Form::Ellipse, t.accent, 320.0), [480, 300, 960, 400], slow(0.0)), Rhythm::Breathe, 0.4, 3.0, 1.5, Repeat::Loop),
        k.on(k.put("Light", k.glow(Form::Ellipse, t.highlight, 200.0), [760, 440, 400, 120], slow(0.1)), Rhythm::Breathe, 0.4, 3.0, 0.0, Repeat::Loop),
        k.put("Label", k.label("{Label}", 28.0, t.highlight, Center).track(k.t.label_tracking + 80.0), [360, 312, 1200, 48], slow(0.3)),
        k.put("Title", k.serif("{Title}", 184.0, t.text, Center), [160, 372, 1600, 236], slow(0.4)),
    ];
    welcome.extend(ornament(960, 640, t.highlight, 0.7));
    welcome.push(k.put("Subtitle", k.serif("{Subtitle}", 48.0, t.soft, Center).italic().weight(400), [360, 684, 1200, 72], slow(0.9)));
    let mut scripture = vec![
        k.backdrop(),
        k.put("Light", k.glow(Form::Ellipse, t.accent, 320.0), [480, 300, 960, 400], slow(0.0)),
        k.put("Verse", k.serif("{Verse}", 64.0, t.text, Center), [280, 216, 1360, 480], slow(0.3)),
    ];
    scripture.extend(ornament(960, 736, t.highlight, 0.6));
    scripture.extend([
        k.put("Reference", k.label("{Reference}", 32.0, t.highlight, Center), [360, 780, 1200, 52], slow(0.8)),
        k.put("Version", k.label("{Version}", 24.0, t.soft, Center), [360, 836, 1200, 36], slow(0.9)),
    ]);
    let mut lyrics_full = vec![
        k.backdrop(),
        k.put("Light", k.glow(Form::Ellipse, t.accent, 320.0), [480, 300, 960, 400], slow(0.0)),
        k.put("Lines", k.serif("{Lines}", 84.0, t.text, Center), [160, 216, 1600, 560], slow(0.2)),
    ];
    lyrics_full.extend(ornament(960, 848, t.soft, 0.5));
    lyrics_full.push(k.put("Song", k.label("{Song}", 24.0, t.soft, Center), [360, 884, 1200, 36], slow(0.6)));
    let mut speaker = vec![
        k.put("Panel", k.panel(r), [520, 840, 880, 120], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
        k.put("Edge", k.edge(), [536, 840, 848, 2], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
        k.put("Name", k.serif("{Name}", 56.0, t.text, Center).weight(600), [544, 844, 832, 72], slow(0.2)),
        k.put("Role", k.label("{Role}", 24.0, t.soft, Center), [544, 912, 832, 36], slow(0.3)),
        k.put("Left mark", diamond(t.highlight), [552, 892, 16, 16], pop(0.35)),
        k.put("Right mark", diamond(t.highlight), [1352, 892, 16, 16], pop(0.35)),
    ];
    speaker.insert(0, k.put("Light", k.glow(Form::Rectangle, alpha(t.accent, 160), 64.0), [600, 872, 720, 72], slow(0.0)));
    let made = vec![
        Made { id: "welcome", name: "Welcome", layers: welcome, fields: vec![field("Label", "Sunday service"), field("Title", "Welcome"), field("Subtitle", "We're glad you're here")] },
        Made {
            id: "lyrics",
            name: "Lyrics, lower third",
            layers: vec![
                k.put("Panel", k.panel(r), [240, 808, 1440, 152], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Edge", k.edge(), [256, 808, 1408, 2], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Lines", k.serif("{Lines}", 48.0, t.text, Center), [280, 816, 1360, 136], slow(0.15)),
                k.put("Foot", k.rect(t.highlight, 0.0), [912, 956, 96, 4], (anim(Motion::WipeRight, 0.5, 0.3), fade(0.3))),
            ],
            fields: vec![field("Lines", "First line of the verse\nSecond line of the verse")],
        },
        Made { id: "lyrics-full", name: "Lyrics, full screen", layers: lyrics_full, fields: vec![field("Lines", "First line of the verse\nSecond line of the verse\nThird line of the verse\nFourth line of the verse"), field("Song", "Song title")] },
        Made { id: "scripture", name: "Scripture", layers: scripture, fields: vec![field("Verse", "The words of the passage, as read today, set large and centred with room to breathe, so that a long verse still reads easily from the back of the room."), field("Reference", "Book 1:1-3"), field("Version", "Translation")] },
        Made {
            id: "reference",
            name: "Reading strap",
            layers: vec![
                k.put("Panel", k.panel(r), [96, 848, 640, 112], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Edge", k.edge(), [112, 848, 608, 2], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Tile", k.key(r), [96, 848, 112, 112], (anim(Motion::Fade, 0.4, 0.1), fade(0.3))),
                k.put("Tile mark", diamond(t.on_accent), [136, 888, 32, 32], pop(0.3)),
                k.put("Label", k.label("{Label}", 24.0, t.highlight, Left), [240, 856, 472, 36], slow(0.2)),
                k.put("Reference", k.serif("{Reference}", 52.0, t.text, Left).weight(600), [240, 888, 472, 64], slow(0.3)),
            ],
            fields: vec![field("Label", "Reading"), field("Reference", "Book 1:1-12")],
        },
        Made { id: "speaker", name: "Speaker strap", layers: speaker, fields: vec![field("Name", "Speaker Name"), field("Role", "Message")] },
        Made {
            id: "giving",
            name: "Giving and notices",
            layers: vec![
                k.put("Card", k.panel(r), [1184, 560, 640, 400], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Edge", k.edge(), [1200, 560, 608, 2], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Label", k.label("{Label}", 24.0, t.highlight, Center), [1224, 584, 560, 40], slow(0.2)),
                k.put("Title", k.serif("{Title}", 64.0, t.text, Center).weight(600), [1224, 628, 560, 84], slow(0.3)),
                k.put("Mark", diamond(t.highlight), [1496, 724, 16, 16], pop(0.4)),
                k.put("Detail", k.serif("{Detail}", 30.0, t.soft, Center).top(), [1240, 756, 528, 88], slow(0.45)),
                k.put("How pill", k.key(540.0 * k.ky), [1304, 872, 400, 56], slow(0.5)),
                k.put("How", k.label("{How}", 24.0, t.on_accent, Center).track(40.0), [1304, 872, 400, 56], slow(0.6)),
            ],
            fields: vec![field("Label", "Giving"), field("Title", "Thank you"), field("Detail", "Your giving makes the work of this community possible."), field("How", "church.example/give")],
        },
        Made {
            id: "countdown",
            name: "Countdown",
            layers: vec![
                k.backdrop(),
                k.on(k.put("Far light", k.glow(Form::Ellipse, t.accent, 320.0), [480, 300, 960, 400], slow(0.0)), Rhythm::Breathe, 0.4, 3.0, 1.0, Repeat::Loop),
                k.put("Title", k.serif("{Title}", 56.0, t.soft, Center).italic().weight(400), [360, 300, 1200, 80], slow(0.2)),
                // The numerals swell a little with each breath of the light.
                k.on(k.put("Timer", LayerKind::Clock { clock: Clock::Countdown { seconds: 600.0, format: "m:ss".into() }, style: k.style(t.serif, 264.0, 500, t.text, Center) }, [460, 388, 1000, 320], slow(0.3)), Rhythm::Pulse, 0.02, 3.0, 0.0, Repeat::Loop),
                k.put("Rule left", k.rect(t.highlight, 0.0), [820, 742, 112, 4], (anim(Motion::WipeLeft, 0.5, 0.5), fade(0.3))),
                k.put("Diamond", diamond(t.highlight), [952, 736, 16, 16], pop(0.5)),
                k.put("Rule right", k.rect(t.highlight, 0.0), [988, 742, 112, 4], (anim(Motion::WipeRight, 0.5, 0.5), fade(0.3))),
                k.put("Note", k.label("{Note}", 28.0, t.soft, Center), [360, 780, 1200, 48], slow(0.6)),
            ],
            fields: vec![field("Title", "The service begins in"), field("Note", "Find a seat and say hello")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("countdown", "Countdown", 1, None, &[]),
        ("welcome", "Welcome", 1, None, &[]),
        ("lyrics-full", "Song, verse 1", 1, None, &[]),
        ("lyrics", "Song over camera, verse 1", 2, None, &[]),
        ("lyrics", "Song over camera, chorus", 2, None, &[("Lines", "First line of the chorus\nSecond line of the chorus")]),
        ("reference", "Reading", 2, Some(8.0), &[]),
        ("scripture", "Scripture", 1, None, &[]),
        ("speaker", "Speaker", 2, Some(8.0), &[]),
        ("giving", "Giving", 3, None, &[]),
        ("giving", "Notices", 3, None, &[("Label", "This week"), ("Title", "Coffee after"), ("Detail", "Stay for coffee in the hall after the service. All welcome."), ("How", "See you there")]),
    ];
    (made, plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::theme::{READABLE, contrast};

    #[test]
    fn every_set_in_every_theme_fits_and_fills_in() {
        for set in Set::ALL {
            for theme in &THEMES {
                for (w, h) in SIZES {
                    let p = sample(set, theme, w, h);
                    assert!(!p.templates.is_empty() && !p.rundown.is_empty(), "{set:?}");
                    let ids: std::collections::BTreeSet<_> = p.templates.iter().map(|t| &t.id).collect();
                    assert_eq!(ids.len(), p.templates.len(), "{set:?}: template ids are unique");
                    for t in &p.templates {
                        for l in &t.layers {
                            let fr = l.frame;
                            // Text may be a few pixels up, where its capitals are centred.
                            assert!(fr.x >= -0.5 && fr.y >= -0.5 && fr.x + fr.w <= w as f32 + 0.5 && fr.y + fr.h <= h as f32 + 0.5, "{set:?} {} {} at {w}x{h}: {fr:?}", t.name, l.name);
                            let text = match &l.kind {
                                LayerKind::Text { text, .. } => text.clone(),
                                LayerKind::Ticker { items: TickerItems::Lines(l), .. } => l.clone(),
                                _ => continue,
                            };
                            // Every placeholder is a field of the template.
                            for f in text::fields_in(&text) {
                                assert!(t.fields.iter().any(|d| d.name == f), "{set:?} {}: {f}", t.name);
                            }
                        }
                        // And every field is shown somewhere.
                        for f in &t.fields {
                            let shown = t.layers.iter().any(|l| match &l.kind {
                                LayerKind::Text { text, .. } | LayerKind::Ticker { items: TickerItems::Lines(text), .. } => text::fields_in(text).contains(&f.name),
                                _ => false,
                            });
                            assert!(shown, "{set:?} {}: nothing shows {}", t.name, f.name);
                        }
                    }
                    // Items fill in only fields their template has.
                    for i in &p.rundown {
                        let t = p.template(&i.template).expect("its template");
                        for f in i.fields.keys() {
                            assert!(t.fields.iter().any(|d| &d.name == f), "{set:?} {}: {f}", i.name);
                        }
                    }
                }
            }
        }
        assert_eq!(streamer(1920, 1080).templates.len(), 12);
    }

    type Built = Vec<(String, [i32; 4])>;

    /// What a layer is and roughly where, from its template's top left
    /// corner: the same for a graphic that was only moved or reworded.
    fn build(t: &Template, shapes_only: bool) -> Built {
        let (x0, y0) = t.layers.iter().fold((f32::MAX, f32::MAX), |(x, y), l| (x.min(l.frame.x), y.min(l.frame.y)));
        t.layers
            .iter()
            .filter_map(|l| {
                let what = match &l.kind {
                    LayerKind::Shape { form, .. } => form.label().to_string(),
                    _ if shapes_only => return None,
                    LayerKind::Text { style, .. } => format!("text {:?}", style.align),
                    LayerKind::Clock { .. } => "clock".into(),
                    LayerKind::Ticker { .. } => "ticker".into(),
                    LayerKind::Image { .. } => "image".into(),
                };
                let fr = l.frame;
                Some((what, [fr.x - x0, fr.y - y0, fr.w, fr.h].map(|v| (v / 40.0).round() as i32)))
            })
            .collect()
    }

    /// The samples are not one graphic made many times: no two templates
    /// anywhere are built alike, in a set no two put the same kinds of
    /// layer in the same places, and each set's name strap is made of
    /// different shapes from every other set's.
    #[test]
    fn no_two_samples_are_the_same_graphic() {
        let mut seen: Vec<(String, Built)> = Vec::new();
        let mut straps = Vec::new();
        for set in Set::ALL {
            let p = sample(set, &THEMES[0], 1920, 1080);
            let mut placed = Vec::new();
            for t in &p.templates {
                let name = format!("{set:?} {}", t.name);
                let b = build(t, false);
                if let Some((other, _)) = seen.iter().find(|(_, o)| *o == b) {
                    panic!("{name} is built as {other} is");
                }
                seen.push((name.clone(), b));
                let at: Vec<_> = t.layers.iter().map(|l| (std::mem::discriminant(&l.kind), [l.frame.x, l.frame.y, l.frame.w, l.frame.h].map(|v| (v / 40.0).round() as i32))).collect();
                assert!(!placed.contains(&at), "{name} sits where another of its set does");
                placed.push(at);
            }
            let strap = match set {
                Set::Streamer => "topic",
                Set::News => "name",
                Set::Sports => "player",
                Set::Esports => "caster",
                Set::Podcast => "guest-left",
                Set::Conference | Set::Worship => "speaker",
            };
            straps.push((set, build(p.template(strap).expect("the set's strap"), true)));
        }
        for (i, (a, shapes)) in straps.iter().enumerate() {
            assert!(shapes.len() >= 2, "{a:?}: a strap is more than one box");
            for (b, other) in &straps[i + 1..] {
                assert_ne!(shapes, other, "the straps of {a:?} and {b:?} are made of the same shapes");
            }
        }
    }

    /// Every set shows what layers can do while on air: each has at least
    /// two templates with an on-air animation and one whose layers start
    /// theirs at different times, and between them the sets use every
    /// kind, both repeats, and a pulse in several templates. None is on
    /// text to read.
    #[test]
    fn every_set_shows_on_air_animation() {
        let mut kinds = std::collections::BTreeSet::new();
        let mut repeats = std::collections::BTreeSet::new();
        let mut pulsing = 0;
        for set in Set::ALL {
            let p = sample(set, &THEMES[0], 1920, 1080);
            let (mut moving, mut staggered) = (0, false);
            for t in &p.templates {
                let on: Vec<&Layer> = t.layers.iter().filter(|l| !l.animate_on.is_none()).collect();
                moving += !on.is_empty() as usize;
                let starts: std::collections::BTreeSet<i64> = on.iter().map(|l| ((l.animate_in.length() + l.animate_on.delay) * 1000.0).round() as i64).collect();
                staggered |= on.len() >= 2 && starts.len() >= 2;
                pulsing += on.iter().any(|l| l.animate_on.kind == Rhythm::Pulse) as usize;
                for l in on {
                    let c = l.animate_on;
                    kinds.insert(c.kind.label());
                    repeats.insert(c.repeat == Repeat::Once);
                    assert!((0.4..=3.0).contains(&c.period), "{set:?} {} {}: {c:?}", t.name, l.name);
                    // Small marks and numerals move; words stay still, but
                    // for a score or a word that lands once with its tab.
                    if let LayerKind::Text { text, .. } = &l.kind {
                        assert!(c.repeat == Repeat::Once && c.kind == Rhythm::Pulse && c.amount <= 0.08, "{set:?} {} {}: text only swells once as it lands", t.name, l.name);
                        let mut typed = text.clone();
                        for p in text::placeholders(text).into_iter().rev() {
                            typed.replace_range(p, "");
                        }
                        assert!(text::fields_in(text).len() <= 1 && !typed.contains(' '), "{set:?} {} {}: a word or a figure, not a line", t.name, l.name);
                    }
                }
            }
            assert!(moving >= 2, "{set:?} has {moving} templates with an on-air animation");
            assert!(staggered, "{set:?} has a template whose on-air animations start apart");
        }
        assert_eq!(kinds.len(), Rhythm::ALL.len() - 1, "{kinds:?}");
        assert_eq!(repeats.len(), 2, "both once and looping");
        assert!(pulsing >= 3, "{pulsing} templates pulse");
    }

    /// Every color in every sample is one of its theme's, at whatever
    /// alpha, shadows and glows too, and every face is one of the theme's
    /// three: so any set can be had in any theme. No graphic uses more
    /// than two families.
    #[test]
    fn every_color_is_the_themes() {
        for set in Set::ALL {
            for th in &THEMES {
                let own = th.colors();
                let is_own = |c: Color, what: &str| assert!(own.iter().any(|o| (o.r, o.g, o.b) == (c.r, c.g, c.b)), "{set:?} in {}: {what} is {}", th.name, c.hex());
                let check = |p: &Paint, what: &str| match *p {
                    Paint::Solid(c) => is_own(c, what),
                    Paint::Gradient { from, to, .. } => {
                        is_own(from, what);
                        is_own(to, what);
                    }
                };
                for t in &sample(set, th, 1920, 1080).templates {
                    let mut families = std::collections::BTreeSet::new();
                    for l in &t.layers {
                        let what = format!("{} / {}", t.name, l.name);
                        match &l.kind {
                            LayerKind::Shape { fill, stroke, shadow, .. } => {
                                check(fill, &what);
                                if let Some(s) = stroke {
                                    check(&s.paint, &what);
                                }
                                if let Some(s) = shadow {
                                    is_own(s.color, &what);
                                }
                            }
                            LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. } => {
                                check(&style.fill, &what);
                                assert!([th.display, th.text_font, th.serif].contains(&style.font.as_str()), "{what}: {}", style.font);
                                families.insert(style.font.clone());
                            }
                            LayerKind::Image { .. } => {}
                        }
                    }
                    assert!(families.len() <= 2, "{set:?} {}: {families:?}", t.name);
                }
            }
        }
    }

    /// Each text of a template as it is drawn with the template's
    /// defaults and with every rundown item's values: the layer, the text
    /// and its box.
    fn drawn_texts(r: &mut crate::render::Renderer, p: &Project, t: &Template) -> Vec<(Layer, String, Frame)> {
        let defaults: std::collections::BTreeMap<String, String> = t.fields.iter().map(|f| (f.name.clone(), f.default.clone())).collect();
        let mut fills = vec![defaults.clone()];
        for i in p.rundown.iter().filter(|i| i.template == t.id) {
            let mut m = defaults.clone();
            m.extend(i.fields.clone());
            fills.push(m);
        }
        let mut out = Vec::new();
        for l in &t.layers {
            match &l.kind {
                LayerKind::Text { text, style } => {
                    for f in &fills {
                        let filled = text::fill(text, f, &text::NoData);
                        let b = r.text_frame(&filled, style, l.frame);
                        out.push((l.clone(), filled, b));
                    }
                }
                LayerKind::Clock { clock: Clock::TimeOfDay { format } | Clock::Countdown { format, .. } | Clock::CountUp { format }, style } => {
                    // As wide as it gets: every figure of its format.
                    let widest: String = format.chars().map(|c| if c.is_alphabetic() { '0' } else { c }).collect();
                    let b = r.text_frame(&widest, style, l.frame);
                    out.push((l.clone(), widest, b));
                }
                _ => {}
            }
        }
        out
    }

    /// Text sized to itself draws where the sample laid it out: with its
    /// defaults and every item's values, in every theme, it is no wider
    /// than the room it was given and takes no more lines than there is
    /// room for. (One line's box is a fifth taller than its letters and
    /// may stand past a bar that fits the letters.)
    #[test]
    fn sample_text_fits_where_it_was_laid_out() {
        let mut r = crate::render::Renderer::new();
        let mut over = Vec::new();
        for set in Set::ALL {
            for theme in &THEMES {
                let p = sample(set, theme, 1920, 1080);
                for t in &p.templates {
                    for (l, filled, b) in drawn_texts(&mut r, &p, t) {
                        let LayerKind::Text { style, .. } = &l.kind else { continue };
                        assert!(!style.sizing.is_fixed(), "{set:?} {} {}", t.name, l.name);
                        let line = style.size * 1.2;
                        let (lines, room) = ((b.h / line).round(), ((l.frame.h + line * 0.25) / line).floor().max(1.0));
                        if b.w > l.frame.w + 1.0 || lines > room {
                            over.push(format!("{set:?} {} / {} in {}: {filled:?} {b:?} in {:?}", t.name, l.name, theme.name, l.frame));
                        }
                    }
                }
            }
        }
        assert!(over.is_empty(), "{over:#?}");
    }

    /// Nothing on air is set smaller than 24 pixels at 1080 lines, at
    /// whatever size the canvas is.
    #[test]
    fn every_text_on_air_is_large_enough_to_read() {
        for set in Set::ALL {
            for (w, h) in SIZES {
                for t in &sample(set, &THEMES[0], w, h).templates {
                    for l in &t.layers {
                        if let LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. } = &l.kind {
                            assert!(style.size >= SMALLEST * h as f32 / 1080.0 - 0.01, "{set:?} {} / {}: {} pixels at {h} lines", t.name, l.name, style.size);
                        }
                    }
                }
            }
        }
    }

    /// Everything to be read is inside the title-safe area: each text as
    /// it is drawn (its own box, not the room it was given), every clock
    /// and every ticker's window.
    #[test]
    fn everything_to_read_is_inside_title_safe() {
        let mut r = crate::render::Renderer::new();
        let [left, top, right, bottom] = SAFE.map(|v| v as f32);
        let mut out = Vec::new();
        for set in Set::ALL {
            for theme in [&THEMES[0], &THEMES[2], &THEMES[8]] {
                let p = sample(set, theme, 1920, 1080);
                for t in &p.templates {
                    let mut boxes: Vec<(String, Frame)> = drawn_texts(&mut r, &p, t).into_iter().map(|(l, _, b)| (l.name, b)).collect();
                    boxes.extend(t.layers.iter().filter(|l| matches!(l.kind, LayerKind::Ticker { .. })).map(|l| (l.name.clone(), l.frame)));
                    for (name, b) in boxes {
                        // The box of a line is taller than its letters:
                        // a sixth of it above and below is air.
                        let air = b.h.min(400.0) * 0.1;
                        if b.x < left - 1.0 || b.x + b.w > right + 1.0 || b.y + air < top || b.y + b.h - air > bottom {
                            out.push(format!("{set:?} {} / {name} in {}: {b:?}", t.name, theme.name));
                        }
                    }
                }
            }
        }
        assert!(out.is_empty(), "{out:#?}");
    }

    /// Every layer is on the grid: positions and sizes are multiples of 4
    /// on the 1920 by 1080 layout. A rule or hairline under 8 pixels thick
    /// may sit on the half grid across its thickness, so that it can be
    /// centred on the mark it lines up with; and one line of text is
    /// placed on the grid and then moved up to centre its capitals, by
    /// `cap_drop` and no more.
    #[test]
    fn every_position_is_on_the_grid() {
        let on = |v: f32, step: i32| (v / step as f32 - (v / step as f32).round()).abs() < 1e-3;
        for set in Set::ALL {
            for t in &sample(set, &THEMES[0], 1920, 1080).templates {
                for l in &t.layers {
                    let mut f = l.frame;
                    let what = format!("{set:?} {} / {}: {:?}", t.name, l.name, l.frame);
                    match &l.kind {
                        LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. } => {
                            if style.valign == VAlign::Middle {
                                f.y += (cap_drop(&style.font) * style.size).round();
                            }
                            assert!([f.x, f.y, f.w, f.h].iter().all(|v| on(*v, GRID)), "{what}");
                        }
                        _ => {
                            let (across, down) = (if f.w < 8.0 { GRID / 2 } else { GRID }, if f.h < 8.0 { GRID / 2 } else { GRID });
                            assert!(on(f.x, across) && on(f.w, across) && on(f.y, down) && on(f.h, down), "{what}");
                        }
                    }
                }
            }
        }
    }

    /// Every text is on a panel, a key or a backdrop of its own (never
    /// straight over the picture), and reads on it at 4.5 to 1 or better,
    /// in every theme: the color of the text against the paint of the
    /// topmost solid shape under its middle, where it is.
    #[test]
    fn text_is_on_a_panel_and_reads_on_it_in_every_theme() {
        let mut r = crate::render::Renderer::new();
        let mut bad = Vec::new();
        for set in Set::ALL {
            for theme in &THEMES {
                let p = sample(set, theme, 1920, 1080);
                for t in &p.templates {
                    let mut texts: Vec<(Layer, Frame)> = drawn_texts(&mut r, &p, t).into_iter().map(|(l, _, b)| (l, b)).collect();
                    texts.extend(t.layers.iter().filter(|l| matches!(l.kind, LayerKind::Ticker { .. })).map(|l| (l.clone(), l.frame)));
                    for (layer, b) in texts {
                        let (LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. }) = &layer.kind else { continue };
                        let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
                        let at = t.layers.iter().position(|l| l.name == layer.name).expect("its layer");
                        let under = t.layers[..at].iter().rev().find_map(|l| match &l.kind {
                            LayerKind::Shape { fill, .. } if x >= l.frame.x && x <= l.frame.x + l.frame.w && y >= l.frame.y && y <= l.frame.y + l.frame.h => Some(fill.at(l.frame, x, y)).filter(|c| c.a >= 200),
                            _ => None,
                        });
                        let what = format!("{set:?} {} / {} in {}", t.name, layer.name, theme.name);
                        match under {
                            None => bad.push(format!("{what}: nothing behind it")),
                            Some(back) => {
                                let ink = style.fill.first();
                                if ink.a < 255 || contrast(ink, back) < READABLE {
                                    bad.push(format!("{what}: {} on {} is {:.2}", ink.hex(), back.hex(), contrast(ink, back)));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Panels part from the picture: every strap, bug and card that goes
    /// over video (a template with no backdrop) stands on a shadow.
    #[test]
    fn graphics_over_video_stand_on_a_shadow() {
        for set in Set::ALL {
            for t in &sample(set, &THEMES[0], 1920, 1080).templates {
                if t.layers.iter().any(|l| l.name == "Backdrop") {
                    continue;
                }
                let shadows = t.layers.iter().filter(|l| matches!(&l.kind, LayerKind::Shape { shadow: Some(s), .. } if s.blur > 0.0)).count();
                assert!(shadows >= 1, "{set:?} {}", t.name);
            }
        }
    }

    /// Text is centred in its bar by its capitals: `cap_drop` is where
    /// each face's capitals are drawn.
    #[test]
    fn capitals_are_centred_in_their_bars() {
        let mut r = crate::render::Renderer::new();
        for (family, weight) in [("Barlow", 600), ("Barlow Condensed", 700), ("Spectral", 500)] {
            for size in [28.0f32, 64.0, 160.0] {
                let style = TextStyle { font: family.into(), weight, size, ..TextStyle::default() };
                let nudge = (cap_drop(family) * size).round();
                let scene = crate::render::Scene { layers: vec![crate::render::Drawn { frame: Frame { x: 20.0, y: 100.0 - nudge, w: 800.0, h: 200.0 }, content: crate::render::Content::Text { text: "HEX".into(), style }, look: Default::default() }] };
                let p = r.render(&scene, 840, 400);
                let rows: Vec<u32> = (0..p.height).filter(|y| (0..p.width).any(|x| p.bgra[((y * p.width + x) * 4 + 3) as usize] > 128)).collect();
                let middle = (rows[0] + rows[rows.len() - 1] + 1) as f32 / 2.0;
                assert!((middle - 200.0).abs() <= 1.0 + size * 0.012, "{family} at {size}: capitals are centred on {middle}, the bar on 200");
            }
        }
    }
}
