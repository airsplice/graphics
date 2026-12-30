//! Sample graphics, ready to use and change: sets for streamers, news,
//! sports, esports, podcasts, conferences and worship, each in any theme
//! (see `theme`), with a rundown that plays them in the order a show runs.
//! Full screens go on layer 1, so each replaces the last; straps, cards and
//! bugs stack above.
//!
//! Each set has a look of its own (what its shapes are, how its straps
//! are put together, how it moves), said above the function that makes
//! it, and no two templates anywhere are the same graphic reworded: a
//! test holds that. Backing shapes come in first, text a moment later,
//! and everything goes out quicker than it came. Every set has layers
//! that go on moving while on air, to show what that can do.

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

/// What makes the samples: a theme, scaled to a canvas laid out for
/// 1920 by 1080. Every color, the font, the titles' weight and the corner
/// radius come from the theme, so any set can be had in any theme.
struct Kit<'a> {
    t: &'a Theme,
    k: f32,
    ky: f32,
}

/// How a layer comes in and how it goes out.
type Moves = (Animation, Animation);

impl Kit<'_> {
    /// A layer at `x, y, w, h` on the 1920 by 1080 layout.
    fn put(&self, name: &str, kind: LayerKind, [x, y, w, h]: [i32; 4], (animate_in, animate_out): Moves) -> Layer {
        let frame = Frame { x: x as f32 * self.k, y: y as f32 * self.ky, w: w as f32 * self.k, h: h as f32 * self.ky };
        Layer { name: name.into(), kind, frame, opacity: 1.0, animate_in, animate_out, animate_on: Default::default(), hidden: false, locked: false, other: Default::default() }
    }

    fn style(&self, size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { font: self.t.font.into(), size: size * self.ky, weight, fill: Paint::Solid(color), align, ..TextStyle::default() }
    }

    /// The first line of a graphic, in the theme's title weight.
    fn head(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        LayerKind::Text { text: text.into(), style: self.style(size, self.t.title_weight, color, align) }
    }

    /// A second line or a label: medium weight.
    fn body(&self, text: &str, size: f32, color: Color, align: Align) -> LayerKind {
        LayerKind::Text { text: text.into(), style: self.style(size, 500, color, align) }
    }

    /// A big title on a backdrop: the theme's weight, with a soft shadow
    /// on dark themes (on light ones a shadow only greys the edges of dark
    /// text).
    fn big(&self, text: &str, size: f32, align: Align) -> LayerKind {
        let dark = super::theme::contrast(self.t.back_from, Color::BLACK) < super::theme::contrast(self.t.back_from, Color::WHITE);
        let shadow = dark.then_some(Shadow { color: Color { a: 120, ..Color::BLACK }, dx: 0.0, dy: 3.0 * self.ky, blur: 8.0 * self.ky });
        LayerKind::Text { text: text.into(), style: TextStyle { shadow, ..self.style(size, self.t.title_weight, self.t.text, align) } }
    }

    fn clock(&self, clock: Clock, size: f32, weight: u16, color: Color, align: Align) -> LayerKind {
        LayerKind::Clock { clock, style: self.style(size, weight, color, align) }
    }

    /// The theme's corner radius, `scale` times over.
    fn r(&self, scale: f32) -> f32 {
        self.t.radius * scale * self.ky
    }

    /// A rectangle, its corners rounded by `radius` layout pixels.
    fn rect(&self, fill: Color, radius: f32) -> LayerKind {
        LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(fill), radius, stroke: None, shadow: None }
    }

    /// A rectangle with fully round ends, whatever the theme's radius.
    fn pill(&self, fill: Color) -> LayerKind {
        self.rect(fill, 540.0 * self.ky)
    }

    /// A circle, or an ellipse in a frame that is not square.
    fn disc(&self, fill: Color) -> LayerKind {
        LayerKind::Shape { form: Form::Ellipse, fill: Paint::Solid(fill), radius: 0.0, stroke: None, shadow: None }
    }

    /// A block with slanted ends, leaning right by `slant` layout pixels.
    fn slant(&self, fill: Color, slant: f32) -> LayerKind {
        LayerKind::Shape { form: Form::Parallelogram { slant: slant * self.k }, fill: Paint::Solid(fill), radius: 0.0, stroke: None, shadow: None }
    }

    /// An outline with nothing inside it.
    fn outline(&self, form: Form, color: Color, width: f32, radius: f32) -> LayerKind {
        LayerKind::Shape { form, fill: Paint::Solid(Color { a: 0, ..color }), radius, stroke: Some(Stroke { paint: Paint::Solid(color), width: width * self.ky }), shadow: None }
    }

    /// A rectangle that runs from one color to another.
    fn blend(&self, from: Color, to: Color, angle: f32, radius: f32) -> LayerKind {
        LayerKind::Shape { form: Form::Rectangle, fill: Paint::Gradient { from, to, angle }, radius, stroke: None, shadow: None }
    }

    fn backdrop(&self) -> Layer {
        let t = self.t;
        self.put("Backdrop", self.blend(t.back_from, t.back_to, t.back_angle, 0.0), [0, 0, 1920, 1080], (fade(0.5), fade(0.35)))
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
        self.put(name, self.rect(color, 0.0), frame, (anim(Motion::WipeRight, 0.4, delay), fade(0.2)))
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
    (anim(kind, 0.4, delay), Animation { kind, duration: 0.25, delay: 0.1, easing: Easing::EaseIn })
}

/// Text on a backing shape: fades in once the shape is there, and out
/// before it leaves.
fn words(delay: f64) -> Moves {
    (anim(Motion::Fade, 0.3, delay), fade(0.15))
}

/// Text revealed upwards from its baseline: titles on full screens.
fn rise(delay: f64) -> Moves {
    (anim(Motion::WipeUp, 0.45, delay), fade(0.2))
}

/// A small mark that grows from its centre: dots, badges, accents.
fn pop(delay: f64) -> Moves {
    (anim(Motion::Scale, 0.3, delay), fade(0.15))
}

/// The same motion in and out, all of a piece: bugs and bands that slide
/// on from an edge and back off it.
fn both(kind: Motion, delay: f64) -> Moves {
    (anim(kind, 0.4, delay), Animation { kind, duration: 0.3, delay: 0.0, easing: Easing::EaseIn })
}

/// `kind`'s text pinned to the top of its frame, or to its bottom.
fn pinned(mut kind: LayerKind, valign: VAlign) -> LayerKind {
    if let LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } = &mut kind {
        style.valign = valign;
    }
    kind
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

/// Streamer: friendly and round. Pills, discs and soft cards that sit in
/// the corners around a game or a camera, and full screens split in two.
fn streamer_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left};
    let made = vec![
        Made {
            id: "starting",
            name: "Starting soon",
            layers: vec![
                k.backdrop(),
                k.put("Label pill", k.pill(t.accent), [140, 356, 240, 46], back(Motion::WipeRight, 0.1)),
                k.put("Label", k.head("{Label}", 22.0, t.on_accent, Center), [140, 356, 240, 46], words(0.35)),
                k.put("Title", k.big("{Title}", 112.0, Left), [140, 420, 960, 150], rise(0.25)),
                k.put("Handle", k.body("{Handle}", 40.0, t.soft, Left), [140, 590, 900, 60], words(0.55)),
                k.put("Timer card", k.rect(t.panel, k.r(2.0)), [1200, 330, 580, 420], back(Motion::SlideRight, 0.0)),
                k.put("Timer label", k.body("STARTS IN", 26.0, t.soft, Center), [1200, 372, 580, 40], words(0.4)),
                // The numerals swell a little, slowly: the screen is alive.
                k.on(k.put("Countdown", k.clock(Clock::Countdown { seconds: 300.0, format: "m:ss".into() }, 170.0, t.title_weight, t.highlight, Center), [1200, 426, 580, 220], words(0.45)), Rhythm::Pulse, 0.03, 2.0, 0.0, Repeat::Loop),
                k.put("Timer line", k.pill(t.accent), [1340, 676, 300, 8], pop(0.6)),
            ],
            fields: vec![field("Label", "GOING LIVE"), field("Title", "Starting soon"), field("Handle", "@yourname")],
        },
        Made {
            id: "brb",
            name: "Be right back",
            layers: vec![
                k.backdrop(),
                k.put("Card", k.rect(t.panel, k.r(2.5)), [460, 290, 1000, 500], (anim(Motion::Scale, 0.45, 0.0), fade(0.25))),
                k.put("Title", k.head("{Title}", 92.0, t.text, Center), [500, 370, 920, 130], words(0.3)),
                k.put("Note", k.body("{Note}", 36.0, t.soft, Center), [500, 520, 920, 60], words(0.45)),
                // Three dots that bob one after another: still here.
                k.on(k.put("Dot 1", k.disc(t.accent), [905, 660, 26, 26], pop(0.55)), Rhythm::Bob, -14.0, 1.2, 0.0, Repeat::Loop),
                k.on(k.put("Dot 2", k.disc(t.accent), [947, 660, 26, 26], pop(0.6)), Rhythm::Bob, -14.0, 1.2, 0.15, Repeat::Loop),
                k.on(k.put("Dot 3", k.disc(t.accent), [989, 660, 26, 26], pop(0.65)), Rhythm::Bob, -14.0, 1.2, 0.3, Repeat::Loop),
            ],
            fields: vec![field("Title", "Be right back"), field("Note", "Grab a drink, back in a moment")],
        },
        Made {
            id: "ending",
            name: "Thanks for watching",
            layers: vec![
                k.backdrop(),
                k.put("Side", k.rect(t.accent, 0.0), [0, 0, 640, 1080], both(Motion::SlideLeft, 0.0)),
                k.put("Next label", k.body("NEXT STREAM", 28.0, t.on_accent, Left), [96, 440, 480, 44], words(0.4)),
                k.put("Next stream", k.head("{Next stream}", 60.0, t.on_accent, Left), [96, 490, 500, 90], words(0.5)),
                k.put("Side line", k.pill(t.on_accent), [96, 606, 120, 6], pop(0.65)),
                k.put("Title", pinned(k.big("{Title}", 96.0, Left), VAlign::Bottom), [740, 330, 1080, 260], rise(0.3)),
                k.put("Handle", k.body("{Handle}", 40.0, t.soft, Left), [740, 620, 1000, 60], words(0.6)),
            ],
            fields: vec![field("Title", "Thanks for watching"), field("Next stream", "Friday, 8 pm"), field("Handle", "@yourname")],
        },
        Made {
            id: "follower",
            name: "New follower",
            layers: vec![
                k.put("Card", k.pill(t.panel), [660, 60, 600, 110], both(Motion::SlideUp, 0.0)),
                // The badge and its star swell once as the alert lands.
                k.on(k.put("Badge", k.disc(t.highlight), [680, 80, 70, 70], pop(0.3)), Rhythm::Pulse, 0.08, 0.6, 0.0, Repeat::Once),
                k.on(k.put("Star", LayerKind::Shape { form: Form::Star { points: 5, inner: 0.45 }, fill: Paint::Solid(alpha(t.panel, 255)), radius: 0.0, stroke: None, shadow: None }, [697, 96, 36, 36], pop(0.35)), Rhythm::Pulse, 0.08, 0.6, 0.0, Repeat::Once),
                k.put("Label", k.body("NEW FOLLOWER", 22.0, t.accent, Left), [774, 74, 460, 34], words(0.35)),
                k.put("Name", k.head("{Name}", 40.0, t.text, Left), [774, 104, 460, 54], words(0.45)),
            ],
            fields: vec![field("Name", "Someone")],
        },
        Made {
            id: "socials",
            name: "Socials",
            layers: vec![
                k.put("Tag", k.pill(t.panel), [96, 886, 480, 60], back(Motion::WipeRight, 0.0)),
                k.put("Badge", k.disc(t.accent), [104, 894, 44, 44], pop(0.25)),
                k.put("At", k.head("@", 28.0, t.on_accent, Center), [104, 894, 44, 44], pop(0.25)),
                k.put("Handle", k.body("{Handle}", 30.0, t.text, Left), [164, 886, 400, 60], words(0.3)),
            ],
            fields: vec![field("Handle", "yourname everywhere")],
        },
        Made {
            id: "playing",
            name: "Now playing",
            layers: vec![
                k.put("Card", k.rect(t.panel, k.r(1.2)), [1344, 730, 480, 130], both(Motion::SlideRight, 0.0)),
                k.put("Cover", k.blend(t.accent, t.highlight, 45.0, k.r(0.8)), [1360, 746, 98, 98], pop(0.3)),
                // Bars that beat out of step, as a level meter does.
                k.on(k.put("Bar 1", k.rect(alpha(t.panel, 255), 0.0), [1386, 775, 10, 40], words(0.4)), Rhythm::Pulse, 0.08, 0.9, 0.0, Repeat::Loop),
                k.on(k.put("Bar 2", k.rect(alpha(t.panel, 255), 0.0), [1404, 767, 10, 56], words(0.4)), Rhythm::Pulse, 0.08, 0.9, 0.3, Repeat::Loop),
                k.on(k.put("Bar 3", k.rect(alpha(t.panel, 255), 0.0), [1422, 780, 10, 30], words(0.4)), Rhythm::Pulse, 0.08, 0.9, 0.6, Repeat::Loop),
                k.put("Label", k.body("NOW PLAYING", 20.0, t.accent, Left), [1478, 744, 330, 30], words(0.35)),
                k.put("Song", k.head("{Song}", 32.0, t.text, Left), [1478, 772, 330, 44], words(0.4)),
                k.put("Artist", k.body("{Artist}", 24.0, t.soft, Left), [1478, 816, 330, 34], words(0.45)),
            ],
            fields: vec![field("Song", "Song title"), field("Artist", "Artist")],
        },
        Made {
            id: "webcam",
            name: "Webcam frame",
            layers: vec![
                k.put("Frame", k.outline(Form::Rectangle, t.accent, 6.0, k.r(1.3)), [1384, 60, 440, 260], (anim(Motion::Fade, 0.4, 0.0), fade(0.25))),
                k.put("Name tag", k.pill(t.accent), [1408, 298, 220, 44], back(Motion::WipeRight, 0.25)),
                k.put("Name", k.head("{Name}", 24.0, t.on_accent, Center), [1408, 298, 220, 44], words(0.45)),
            ],
            fields: vec![field("Name", "yourname")],
        },
        Made {
            id: "topic",
            name: "Topic",
            layers: vec![
                k.put("Card", k.rect(t.panel, k.r(1.2)), [96, 80, 540, 132], back(Motion::WipeRight, 0.0)),
                k.put("Label tab", k.pill(t.accent), [120, 60, 140, 40], pop(0.3)),
                k.put("Label", k.head("{Label}", 20.0, t.on_accent, Center), [120, 60, 140, 40], pop(0.3)),
                k.put("Topic", k.head("{Topic}", 36.0, t.text, Left), [126, 112, 490, 50], words(0.3)),
                k.put("Detail", k.body("{Detail}", 26.0, t.soft, Left), [126, 162, 490, 38], words(0.4)),
            ],
            fields: vec![field("Label", "TOPIC"), field("Topic", "What we're doing today"), field("Detail", "Come hang out")],
        },
        Made {
            id: "timer",
            name: "Stream timer",
            layers: vec![
                k.put("Pill", k.pill(t.panel), [1544, 886, 280, 60], both(Motion::SlideRight, 0.0)),
                // The live dot beats for as long as the stream is up.
                k.on(k.put("Live dot", k.disc(t.highlight), [1566, 907, 18, 18], pop(0.3)), Rhythm::Pulse, 0.08, 1.2, 0.0, Repeat::Loop),
                k.put("Live for", k.clock(Clock::CountUp { format: "LIVE H:mm:ss".into() }, 26.0, 500, t.text, Left), [1598, 886, 214, 60], words(0.3)),
            ],
            fields: Vec::new(),
        },
        Made {
            id: "schedule",
            name: "Schedule ticker",
            layers: vec![
                k.put("Band", k.pill(t.panel), [96, 966, 1728, 54], both(Motion::SlideDown, 0.0)),
                k.put("Label pill", k.pill(t.accent), [96, 966, 200, 54], both(Motion::SlideDown, 0.0)),
                k.put("Label", k.head("{Label}", 22.0, t.on_accent, Center), [96, 966, 200, 54], both(Motion::SlideDown, 0.0)),
                k.put("Items", LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: k.style(26.0, 500, t.text, Left), speed: 120.0 * k.k, separator: "   •   ".into() }, [316, 966, 1480, 54], both(Motion::SlideDown, 0.0)),
            ],
            fields: vec![field("Label", "SCHEDULE"), field("Items", "Mondays: chill games\nWednesdays: community night\nFridays: big stream, 8 pm\nBe kind in chat")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("starting", "Starting soon", 1, None, &[]),
        ("webcam", "Webcam frame", 5, None, &[]),
        ("socials", "Socials", 3, None, &[]),
        ("timer", "Stream timer", 4, None, &[]),
        ("topic", "Topic: just chatting", 2, None, &[("Topic", "Just chatting")]),
        ("playing", "Now playing", 2, Some(10.0), &[]),
        ("follower", "New follower", 6, Some(5.0), &[("Name", "Viewer One")]),
        ("schedule", "Schedule ticker", 7, None, &[]),
        ("brb", "Be right back", 1, None, &[]),
        ("topic", "Topic: Q and A", 2, None, &[("Label", "Q AND A"), ("Topic", "Questions from chat"), ("Detail", "Ask away")]),
        ("ending", "Thanks for watching", 1, None, &[]),
    ];
    (made, plan)
}

/// News: square and solid. Two-tier straps with a tab, bars flush to
/// their labels, hard wipes, no rounding to speak of.
fn news_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let made = vec![
        Made {
            id: "name",
            name: "Name strap",
            layers: vec![
                k.put("Bar", k.rect(t.panel, 0.0), [120, 812, 820, 88], back(Motion::WipeRight, 0.0)),
                k.put("Name", k.head("{Name}", 52.0, t.text, Left), [148, 812, 770, 88], words(0.25)),
                k.put("Tab", k.rect(t.accent, 0.0), [120, 900, 520, 48], back(Motion::WipeDown, 0.2)),
                k.put("Title", k.body("{Title}", 28.0, t.on_accent, Left), [148, 900, 470, 48], words(0.4)),
            ],
            fields: vec![field("Name", "Name Surname"), field("Title", "Title, Organisation")],
        },
        Made {
            id: "breaking",
            name: "Breaking",
            layers: vec![
                // The tab swells once as it lands, and is then still.
                k.on(k.put("Label tab", k.rect(t.accent, 0.0), [96, 792, 270, 56], back(Motion::WipeUp, 0.0)), Rhythm::Pulse, 0.06, 0.5, 0.0, Repeat::Once),
                k.on(k.put("Label", k.head("{Label}", 30.0, t.on_accent, Center), [96, 792, 270, 56], words(0.2)), Rhythm::Pulse, 0.06, 0.5, 0.1, Repeat::Once),
                k.put("Bar", k.rect(t.panel, 0.0), [96, 848, 1728, 112], back(Motion::WipeRight, 0.1)),
                k.put("Under line", k.rect(t.accent, 0.0), [96, 960, 1728, 6], back(Motion::WipeRight, 0.2)),
                k.put("Headline", k.head("{Headline}", 54.0, t.text, Left), [130, 848, 1660, 112], words(0.4)),
            ],
            fields: vec![field("Label", "BREAKING"), field("Headline", "The headline goes here")],
        },
        Made {
            id: "ticker",
            name: "Headlines ticker",
            layers: vec![
                k.put("Top line", k.rect(t.accent, 0.0), [0, 1012, 1920, 4], both(Motion::SlideDown, 0.0)),
                k.put("Band", k.rect(t.panel, 0.0), [0, 1016, 1920, 64], both(Motion::SlideDown, 0.0)),
                k.put("Label box", k.rect(t.accent, 0.0), [0, 1016, 250, 64], both(Motion::SlideDown, 0.0)),
                k.put("Label", k.head("{Label}", 26.0, t.on_accent, Center), [0, 1016, 250, 64], both(Motion::SlideDown, 0.0)),
                k.put("Items", LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: k.style(28.0, 500, t.text, Left), speed: 120.0 * k.k, separator: "   |   ".into() }, [274, 1016, 1646, 64], both(Motion::SlideDown, 0.0)),
            ],
            fields: vec![field("Label", "LATEST"), field("Items", "First headline\nSecond headline\nThird headline")],
        },
        Made {
            id: "location",
            name: "Location",
            layers: vec![
                k.put("Live box", k.rect(t.accent, 0.0), [96, 60, 140, 52], back(Motion::WipeRight, 0.0)),
                // The dot fades and returns: this is live.
                k.on(k.put("Live dot", k.disc(t.on_accent), [112, 78, 16, 16], pop(0.2)), Rhythm::Breathe, 0.7, 1.6, 0.0, Repeat::Loop),
                k.put("Live", k.head("LIVE", 26.0, t.on_accent, Left), [140, 60, 90, 52], words(0.2)),
                k.put("Place box", k.rect(t.panel, 0.0), [236, 60, 380, 52], back(Motion::WipeRight, 0.15)),
                k.put("Place", k.body("{Place}", 26.0, t.text, Left), [256, 60, 350, 52], words(0.35)),
            ],
            fields: vec![field("Place", "City, Country")],
        },
        Made {
            id: "headline",
            name: "Full-screen headline",
            layers: vec![
                k.backdrop(),
                k.put("Label tab", k.rect(t.accent, 0.0), [140, 170, 260, 54], back(Motion::WipeRight, 0.1)),
                k.put("Label", k.head("{Label}", 28.0, t.on_accent, Center), [140, 170, 260, 54], words(0.3)),
                k.put("Tall bar", k.rect(t.accent, 0.0), [140, 330, 16, 400], back(Motion::WipeDown, 0.15)),
                k.put("Headline", pinned(k.big("{Headline}", 104.0, Left), VAlign::Bottom), [200, 330, 1560, 280], rise(0.3)),
                k.put("Summary", k.body("{Summary}", 40.0, t.soft, Left), [200, 650, 1560, 60], words(0.6)),
            ],
            fields: vec![field("Label", "TOP STORY"), field("Headline", "The headline goes here"), field("Summary", "One line on what happened")],
        },
        Made {
            id: "quote",
            name: "Quote",
            layers: vec![
                k.backdrop(),
                k.put("Card", k.rect(t.panel, 0.0), [240, 200, 1440, 680], back(Motion::WipeDown, 0.1)),
                k.put("Card edge", k.rect(t.accent, 0.0), [240, 200, 1440, 10], back(Motion::WipeRight, 0.0)),
                k.put("Mark", k.head("“", 220.0, t.accent, Left), [316, 236, 200, 264], pop(0.35)),
                k.put("Quote", pinned(k.body("{Quote}", 60.0, t.text, Left), VAlign::Top), [320, 440, 1280, 290], words(0.45)),
                k.rule("Rule", t.accent, [320, 762, 90, 5], 0.6),
                k.put("Who", k.head("{Who}", 38.0, t.highlight, Left), [320, 784, 1200, 56], words(0.7)),
            ],
            fields: vec![field("Quote", "Words someone said, in full, as they said them."), field("Who", "Name Surname")],
        },
        Made {
            id: "clock",
            name: "Clock",
            layers: vec![
                k.put("Box", k.rect(t.panel, 0.0), [1664, 60, 160, 56], back(Motion::WipeDown, 0.0)),
                k.put("Time", k.clock(Clock::TimeOfDay { format: "HH:mm".into() }, 30.0, t.title_weight, t.text, Center), [1664, 60, 160, 56], words(0.25)),
                k.put("Under line", k.rect(t.accent, 0.0), [1664, 116, 160, 5], back(Motion::WipeRight, 0.2)),
            ],
            fields: Vec::new(),
        },
        Made {
            id: "two-way",
            name: "Two-way",
            layers: vec![
                k.put("Left tab", k.rect(t.accent, 0.0), [96, 846, 280, 44], back(Motion::WipeUp, 0.2)),
                k.put("Left place", k.body("{Left place}", 24.0, t.on_accent, Left), [116, 846, 250, 44], words(0.4)),
                k.put("Left bar", k.rect(t.panel, 0.0), [96, 890, 600, 70], back(Motion::WipeRight, 0.0)),
                k.put("Left name", k.head("{Left name}", 38.0, t.text, Left), [116, 890, 560, 70], words(0.25)),
                k.put("Right tab", k.rect(t.accent, 0.0), [1544, 846, 280, 44], back(Motion::WipeUp, 0.3)),
                k.put("Right place", k.body("{Right place}", 24.0, t.on_accent, Right), [1554, 846, 250, 44], words(0.5)),
                k.put("Right bar", k.rect(t.panel, 0.0), [1224, 890, 600, 70], back(Motion::WipeLeft, 0.1)),
                k.put("Right name", k.head("{Right name}", 38.0, t.text, Right), [1244, 890, 560, 70], words(0.35)),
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

/// Sports: blocks and numerals. Team-color chips, a number block, score
/// cells in the accent, tables with the numbers ranged right.
fn sports_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    // One team's row of the scorebug: a color chip, its name, its score.
    let bug_row = |name: &str, y: i32, chip: Color, delay: f64| {
        vec![
            k.put(&format!("{name} chip"), k.rect(chip, 0.0), [96, y, 12, 52], back(Motion::WipeRight, delay)),
            k.put(&format!("{name} box"), k.rect(t.panel, 0.0), [108, y, 170, 52], back(Motion::WipeRight, delay)),
            k.put(name, k.head(&format!("{{{name}}}"), 30.0, t.text, Left), [126, y, 146, 52], words(delay + 0.3)),
            k.put(&format!("{name} score box"), k.rect(t.accent, 0.0), [278, y, 70, 52], back(Motion::WipeRight, delay + 0.1)),
            k.put(&format!("{name} score"), k.head(&format!("{{{name} score}}"), 32.0, t.on_accent, Center), [278, y, 70, 52], words(delay + 0.35)),
        ]
    };
    let mut scorebug = bug_row("Home", 60, t.accent, 0.0);
    scorebug.extend(bug_row("Away", 112, t.highlight, 0.08));
    scorebug.push(k.put("Clock box", k.rect(t.panel, 0.0), [352, 60, 150, 104], back(Motion::WipeRight, 0.2)));
    scorebug.push(k.put("Game clock", k.clock(Clock::Countdown { seconds: 20.0 * 60.0, format: "mm:ss".into() }, 34.0, t.title_weight, t.highlight, Center), [352, 66, 150, 52], words(0.45)));
    scorebug.push(k.put("Period", k.body("{Period}", 24.0, t.soft, Center), [352, 118, 150, 38], words(0.5)));
    // One team's row of the final score: its name on a bar, its score in
    // a cell that swells once, one team after the other.
    let final_row = |name: &str, y: i32, chip: Color, delay: f64| {
        vec![
            k.put(&format!("{name} bar"), k.rect(t.panel, 0.0), [140, y, 1400, 190], back(Motion::WipeRight, delay)),
            k.put(&format!("{name} chip"), k.rect(chip, 0.0), [140, y, 16, 190], back(Motion::WipeDown, delay + 0.1)),
            k.put(name, k.head(&format!("{{{name}}}"), 92.0, t.text, Left), [200, y, 1300, 190], words(delay + 0.3)),
            k.on(k.put(&format!("{name} score box"), k.rect(t.accent, 0.0), [1540, y, 240, 190], back(Motion::WipeRight, delay + 0.15)), Rhythm::Pulse, 0.04, 0.6, delay * 2.0, Repeat::Once),
            k.on(k.put(&format!("{name} score"), k.head(&format!("{{{name} score}}"), 140.0, t.on_accent, Center), [1540, y, 240, 190], pop(delay + 0.45)), Rhythm::Pulse, 0.04, 0.6, delay * 2.0, Repeat::Once),
        ]
    };
    let mut final_score = vec![k.backdrop(), k.put("Label tab", k.rect(t.accent, 0.0), [140, 170, 300, 60], back(Motion::WipeRight, 0.1)), k.put("Label", k.head("{Label}", 30.0, t.on_accent, Center), [140, 170, 300, 60], words(0.3))];
    final_score.extend(final_row("Home", 290, t.accent, 0.15));
    final_score.extend(final_row("Away", 500, t.highlight, 0.3));
    final_score.push(k.put("Venue", k.body("{Venue}", 36.0, t.soft, Left), [140, 730, 1500, 54], words(0.8)));
    // The stats table: a label ranged left, its number ranged right, a
    // rule under each.
    let mut stats = vec![
        k.backdrop(),
        k.put("Side", k.rect(t.accent, 0.0), [0, 0, 620, 1080], both(Motion::SlideLeft, 0.0)),
        k.put("Number", k.head("{Number}", 300.0, t.on_accent, Left), [90, 230, 480, 362], words(0.35)),
        k.put("Player", pinned(k.head("{Player}", 56.0, t.on_accent, Left), VAlign::Top), [96, 652, 470, 150], words(0.5)),
        k.put("Team", k.body("{Team}", 30.0, t.on_accent, Left), [96, 604, 470, 44], words(0.45)),
        k.put("Title", k.head("{Title}", 40.0, t.text, Left), [720, 200, 1000, 60], rise(0.3)),
        k.rule("Title rule", t.accent, [720, 274, 1060, 5], 0.35),
    ];
    for (i, label) in ["Goals", "Assists", "Shots", "Minutes"].into_iter().enumerate() {
        let (y, delay) = (310 + i as i32 * 124, 0.45 + i as f64 * 0.08);
        stats.push(k.put(&format!("{label} label"), k.body(label, 40.0, t.soft, Left), [720, y + 20, 700, 64], words(delay)));
        stats.push(k.put(label, k.head(&format!("{{{label}}}"), 64.0, t.highlight, Right), [1480, y + 8, 300, 88], words(delay + 0.05)));
        stats.push(k.rule(&format!("{label} rule"), alpha(t.soft, 90), [720, y + 106, 1060, 2], delay));
    }
    let made = vec![
        Made {
            id: "scorebug",
            name: "Scorebug",
            layers: scorebug,
            fields: vec![field("Home", "HOME"), field("Home score", "0"), field("Away", "AWAY"), field("Away score", "0"), field("Period", "1st")],
        },
        Made {
            id: "player",
            name: "Player strap",
            layers: vec![
                k.put("Number block", k.rect(t.accent, 0.0), [120, 810, 140, 140], back(Motion::WipeRight, 0.0)),
                k.put("Number", k.head("{Number}", 84.0, t.on_accent, Center), [120, 810, 140, 140], pop(0.25)),
                k.put("Bar", k.rect(t.panel, 0.0), [260, 810, 700, 140], back(Motion::WipeRight, 0.1)),
                k.put("Stripe", k.rect(t.highlight, 0.0), [260, 944, 700, 6], back(Motion::WipeRight, 0.25)),
                k.put("Player", k.head("{Player}", 50.0, t.text, Left), [292, 824, 640, 66], words(0.35)),
                k.put("Detail", k.body("{Position}, {Team}", 30.0, t.soft, Left), [292, 888, 640, 46], words(0.45)),
            ],
            fields: vec![field("Number", "10"), field("Player", "Player Name"), field("Position", "Forward"), field("Team", "Team")],
        },
        Made {
            id: "goal",
            name: "Goal",
            layers: vec![
                k.put("Band", k.rect(t.accent, 0.0), [0, 400, 1920, 210], back(Motion::WipeRight, 0.0)),
                // The word swells once as it hits.
                k.on(k.put("Goal", k.head("{Label}", 150.0, t.on_accent, Left), [140, 410, 1300, 190], pop(0.2)), Rhythm::Pulse, 0.05, 0.5, 0.0, Repeat::Once),
                k.put("Strip", k.rect(t.panel, 0.0), [0, 610, 1920, 76], back(Motion::WipeRight, 0.15)),
                k.put("Scorer", k.head("{Player}", 44.0, t.text, Left), [140, 610, 1100, 76], words(0.45)),
                k.put("Minute", k.head("{Minute}", 44.0, t.highlight, Right), [1380, 610, 400, 76], words(0.5)),
            ],
            fields: vec![field("Label", "GOAL!"), field("Player", "Player Name"), field("Minute", "23'")],
        },
        Made {
            id: "final",
            name: "Final score",
            layers: final_score,
            fields: vec![field("Label", "FULL TIME"), field("Home", "HOME"), field("Home score", "0"), field("Away", "AWAY"), field("Away score", "0"), field("Venue", "Stadium name")],
        },
        Made {
            id: "stats",
            name: "Player stats",
            layers: stats,
            fields: vec![field("Number", "10"), field("Player", "Player Name"), field("Team", "Team"), field("Title", "This season"), field("Goals", "0"), field("Assists", "0"), field("Shots", "0"), field("Minutes", "90")],
        },
        Made {
            id: "next",
            name: "Up next",
            layers: vec![
                k.backdrop(),
                k.put("Label", k.head("{Label}", 34.0, t.accent, Left), [140, 196, 700, 50], words(0.2)),
                k.put("Home", k.big("{Home}", 116.0, Left), [140, 262, 1060, 150], rise(0.25)),
                k.rule("Between", t.accent, [140, 440, 90, 6], 0.4),
                k.put("Versus", k.body("versus", 34.0, t.soft, Left), [250, 418, 300, 50], words(0.45)),
                k.put("Away", k.big("{Away}", 116.0, Left), [140, 476, 1060, 150], rise(0.4)),
                k.put("When card", k.rect(t.panel, k.r(0.5)), [1300, 262, 480, 364], back(Motion::WipeDown, 0.2)),
                k.put("When edge", k.rect(t.highlight, 0.0), [1300, 620, 480, 6], back(Motion::WipeRight, 0.45)),
                k.put("Day", k.body("{Day}", 36.0, t.soft, Center), [1300, 296, 480, 54], words(0.55)),
                k.put("Time", k.head("{Time}", 120.0, t.highlight, Center), [1300, 356, 480, 160], words(0.6)),
                k.put("Where", k.body("{Where}", 30.0, t.soft, Center), [1300, 536, 480, 46], words(0.65)),
            ],
            fields: vec![field("Label", "UP NEXT"), field("Home", "Home"), field("Away", "Away"), field("Day", "Saturday"), field("Time", "15:00"), field("Where", "Kick-off")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("next", "Up next", 1, None, &[("Home", "Lions"), ("Away", "Hawks")]),
        ("scorebug", "Scorebug", 3, None, &[("Home", "LIO"), ("Away", "HAW")]),
        ("player", "Player strap", 2, Some(6.0), &[]),
        ("goal", "Goal", 4, Some(4.0), &[]),
        ("stats", "Player stats", 1, None, &[("Goals", "1"), ("Shots", "3")]),
        ("final", "Final score", 1, None, &[("Home", "LIONS"), ("Away", "HAWKS"), ("Home score", "2"), ("Away score", "1")]),
    ];
    (made, plan)
}

/// Esports: everything leans. Slanted blocks that nest edge to edge, the
/// accent used in big fields, fast slides.
fn esports_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    // The match bar's blocks all lean the same way and nest, so each
    // starts where the last one's slanted end leaves off.
    let bar = |name: &str, x: i32, w: i32, fill: Color, delay: f64| k.put(name, k.slant(fill, 24.0), [x, 40, w, 64], both(Motion::SlideUp, delay));
    let made = vec![
        Made {
            id: "versus",
            name: "Versus",
            layers: vec![
                k.backdrop(),
                // The right half, its edge leaning: a block and a slanted
                // seam in one color.
                k.put("Right half", k.rect(t.accent, 0.0), [1000, 0, 920, 1080], both(Motion::SlideRight, 0.0)),
                k.put("Seam", k.slant(t.accent, 200.0), [800, 0, 400, 1080], both(Motion::SlideRight, 0.0)),
                k.put("Team 1", k.big("{Team 1}", 96.0, Left), [140, 470, 700, 130], (anim(Motion::SlideLeft, 0.45, 0.2), fade(0.2))),
                k.put("Team 2", k.head("{Team 2}", 96.0, t.on_accent, Right), [1080, 470, 700, 130], (anim(Motion::SlideRight, 0.45, 0.2), fade(0.2))),
                // The badge beats slowly while the screen holds.
                k.on(k.put("Versus block", k.slant(t.text, 20.0), [812, 480, 176, 110], pop(0.5)), Rhythm::Pulse, 0.05, 2.0, 0.0, Repeat::Loop),
                k.on(k.put("Versus", k.head("VS", 60.0, t.back_from, Center), [812, 480, 176, 110], pop(0.5)), Rhythm::Pulse, 0.05, 2.0, 0.0, Repeat::Loop),
                k.put("Event block", k.slant(t.panel, 24.0), [96, 880, 700, 64], back(Motion::WipeRight, 0.4)),
                k.put("Event", k.body("{Event}", 30.0, t.text, Left), [150, 880, 620, 64], words(0.65)),
            ],
            fields: vec![field("Team 1", "TEAM ONE"), field("Team 2", "TEAM TWO"), field("Event", "Grand final, best of three")],
        },
        Made {
            id: "scorebug",
            name: "Match bar",
            layers: vec![
                bar("Team 1 block", 444, 300, t.panel, 0.0),
                k.put("Team 1", k.head("{Team 1}", 30.0, t.text, Right), [470, 40, 240, 64], both(Motion::SlideUp, 0.0)),
                bar("Score 1 block", 726, 96, t.accent, 0.05),
                k.put("Score 1", k.head("{Score 1}", 38.0, t.on_accent, Center), [726, 40, 96, 64], both(Motion::SlideUp, 0.05)),
                bar("Map block", 804, 312, t.panel, 0.1),
                k.put("Map", k.body("{Map}", 24.0, t.soft, Center), [828, 40, 264, 64], both(Motion::SlideUp, 0.1)),
                bar("Score 2 block", 1098, 96, t.accent, 0.05),
                k.put("Score 2", k.head("{Score 2}", 38.0, t.on_accent, Center), [1098, 40, 96, 64], both(Motion::SlideUp, 0.05)),
                bar("Team 2 block", 1176, 300, t.panel, 0.0),
                k.put("Team 2", k.head("{Team 2}", 30.0, t.text, Left), [1210, 40, 240, 64], both(Motion::SlideUp, 0.0)),
            ],
            fields: vec![field("Team 1", "TEAM ONE"), field("Score 1", "0"), field("Score 2", "0"), field("Team 2", "TEAM TWO"), field("Map", "MAP 1 OF 3")],
        },
        Made {
            id: "caster",
            name: "Caster strap",
            layers: vec![
                k.put("Chip", k.slant(t.accent, 30.0), [120, 820, 70, 96], back(Motion::SlideLeft, 0.0)),
                k.put("Bar", k.slant(t.panel, 30.0), [168, 820, 700, 96], back(Motion::WipeRight, 0.1)),
                k.put("Name", k.head("{Name}", 48.0, t.text, Left), [222, 820, 620, 96], words(0.35)),
                k.put("Tab", k.slant(t.accent, 14.0), [154, 922, 420, 46], back(Motion::WipeRight, 0.25)),
                k.put("Role", k.body("{Role}", 26.0, t.on_accent, Left), [196, 922, 360, 46], words(0.45)),
            ],
            fields: vec![field("Name", "Caster Name"), field("Role", "Play by play")],
        },
        Made {
            id: "player",
            name: "Player cam tag",
            layers: vec![
                k.put("Team block", k.slant(t.panel, 20.0), [96, 900, 130, 56], back(Motion::WipeRight, 0.0)),
                k.put("Team", k.head("{Team}", 24.0, t.accent, Center), [96, 900, 130, 56], words(0.25)),
                k.put("Tag", k.slant(t.accent, 20.0), [212, 900, 340, 56], back(Motion::WipeRight, 0.1)),
                k.put("Name", k.head("{Player}", 30.0, t.on_accent, Left), [246, 900, 290, 56], words(0.35)),
            ],
            fields: vec![field("Team", "ONE"), field("Player", "PlayerOne")],
        },
        Made {
            id: "break",
            name: "Break",
            layers: vec![
                k.backdrop(),
                // Three leaning bars that drift side to side, out of step.
                k.on(Layer { opacity: 0.85, ..k.put("Bar 1", k.slant(t.accent, 200.0), [1180, 0, 360, 1080], both(Motion::SlideRight, 0.0)) }, Rhythm::Sway, 16.0, 3.0, 0.0, Repeat::Loop),
                k.on(Layer { opacity: 0.55, ..k.put("Bar 2", k.slant(t.accent, 200.0), [1430, 0, 300, 1080], both(Motion::SlideRight, 0.08)) }, Rhythm::Sway, 16.0, 3.0, 0.4, Repeat::Loop),
                k.on(Layer { opacity: 0.3, ..k.put("Bar 3", k.slant(t.accent, 200.0), [1590, 0, 250, 1080], both(Motion::SlideRight, 0.16)) }, Rhythm::Sway, 16.0, 3.0, 0.8, Repeat::Loop),
                k.put("Label block", k.slant(t.accent, 18.0), [140, 290, 220, 52], back(Motion::WipeRight, 0.15)),
                k.put("Label", k.head("{Label}", 26.0, t.on_accent, Center), [140, 290, 220, 52], words(0.35)),
                k.put("Title", k.head("{Title}", 56.0, t.text, Left), [140, 366, 1000, 76], rise(0.3)),
                k.put("Countdown", k.clock(Clock::Countdown { seconds: 600.0, format: "mm:ss".into() }, 260.0, t.title_weight, t.highlight, Left), [130, 450, 1000, 320], words(0.45)),
                k.put("Next", k.body("{Next}", 34.0, t.soft, Left), [140, 790, 1000, 50], words(0.6)),
            ],
            fields: vec![field("Label", "BREAK"), field("Title", "Back after the break"), field("Next", "Next: map two")],
        },
        Made {
            id: "winner",
            name: "Winner",
            layers: vec![
                k.backdrop(),
                k.put("Band", k.slant(t.accent, 110.0), [96, 380, 1728, 300], back(Motion::WipeRight, 0.0)),
                k.put("Label block", k.slant(t.panel, 22.0), [200, 350, 260, 60], back(Motion::WipeRight, 0.2)),
                k.put("Label", k.head("{Label}", 28.0, t.highlight, Center), [200, 350, 260, 60], words(0.4)),
                k.put("Team", k.head("{Team}", 140.0, t.on_accent, Left), [250, 420, 1150, 180], rise(0.25)),
                k.put("Detail", k.body("{Detail}", 38.0, t.on_accent, Left), [256, 600, 1100, 56], words(0.55)),
                // The star beats for as long as the winner is up.
                k.on(k.put("Star", LayerKind::Shape { form: Form::Star { points: 5, inner: 0.45 }, fill: Paint::Solid(t.on_accent), radius: 0.0, stroke: None, shadow: None }, [1470, 440, 180, 180], pop(0.6)), Rhythm::Pulse, 0.06, 1.5, 0.0, Repeat::Loop),
            ],
            fields: vec![field("Label", "WINNER"), field("Team", "TEAM ONE"), field("Detail", "2 maps to 1")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("versus", "Versus", 1, None, &[]),
        ("caster", "Caster", 2, Some(6.0), &[]),
        ("scorebug", "Match bar", 3, None, &[]),
        ("player", "Player cam", 4, None, &[]),
        ("break", "Break", 1, None, &[]),
        ("winner", "Winner", 1, None, &[]),
    ];
    (made, plan)
}

/// Podcast: pills, discs and rings. Everything has fully round ends, a
/// small dot marks who is speaking, and a record-like disc carries the
/// title screens.
fn podcast_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let made = vec![
        Made {
            id: "title",
            name: "Episode title",
            layers: vec![
                k.backdrop(),
                // The ring fades and returns around the disc.
                k.on(k.put("Ring", k.outline(Form::Ellipse, t.accent, 4.0, 0.0), [160, 200, 680, 680], (anim(Motion::Fade, 0.5, 0.3), fade(0.2))), Rhythm::Breathe, 0.6, 3.0, 0.0, Repeat::Loop),
                k.put("Disc", LayerKind::Shape { form: Form::Ellipse, fill: Paint::Gradient { from: t.accent, to: t.highlight, angle: 45.0 }, radius: 0.0, stroke: None, shadow: None }, [200, 240, 600, 600], (anim(Motion::Scale, 0.5, 0.0), fade(0.25))),
                k.put("Centre", k.disc(t.back_from), [440, 480, 120, 120], pop(0.3)),
                k.put("Badge", k.pill(t.accent), [940, 306, 250, 52], back(Motion::WipeRight, 0.25)),
                k.put("Badge text", k.head("EPISODE {Number}", 24.0, t.on_accent, Center), [940, 306, 250, 52], words(0.45)),
                k.put("Show", k.big("{Show}", 110.0, Left), [940, 380, 860, 150], rise(0.35)),
                k.put("Episode", pinned(k.body("{Episode}", 48.0, t.soft, Left), VAlign::Top), [940, 550, 860, 180], words(0.6)),
            ],
            fields: vec![field("Show", "The Show"), field("Number", "1"), field("Episode", "Episode title")],
        },
        Made {
            id: "guest-left",
            name: "Guest, left",
            layers: vec![
                k.put("Pill", k.pill(t.panel), [96, 850, 620, 112], back(Motion::WipeRight, 0.0)),
                k.put("Dot", k.disc(t.accent), [130, 894, 24, 24], pop(0.3)),
                k.put("Name", k.head("{Name}", 40.0, t.text, Left), [178, 862, 500, 54], words(0.3)),
                k.put("About", k.body("{About}", 26.0, t.soft, Left), [178, 914, 500, 38], words(0.4)),
            ],
            fields: vec![field("Name", "Guest Name"), field("About", "What they do")],
        },
        Made {
            id: "guest-right",
            name: "Guest, right",
            layers: vec![
                k.put("Pill", k.pill(t.panel), [1204, 850, 620, 112], back(Motion::WipeLeft, 0.0)),
                k.put("Dot", k.disc(t.accent), [1766, 894, 24, 24], pop(0.3)),
                k.put("Name", k.head("{Name}", 40.0, t.text, Right), [1242, 862, 500, 54], words(0.3)),
                k.put("About", k.body("{About}", 26.0, t.soft, Right), [1242, 914, 500, 38], words(0.4)),
            ],
            fields: vec![field("Name", "Host Name"), field("About", "Host")],
        },
        Made {
            id: "chapter",
            name: "Chapter",
            layers: vec![
                k.put("Pill", k.pill(t.panel), [96, 60, 560, 90], back(Motion::WipeRight, 0.0)),
                k.put("Number disc", k.disc(t.accent), [106, 70, 70, 70], pop(0.2)),
                k.put("Number", k.head("{Chapter}", 30.0, t.on_accent, Center), [106, 70, 70, 70], pop(0.2)),
                k.put("Label", k.body("CHAPTER", 20.0, t.accent, Left), [198, 70, 420, 30], words(0.3)),
                k.put("Title", k.head("{Title}", 32.0, t.text, Left), [198, 98, 430, 44], words(0.4)),
            ],
            fields: vec![field("Chapter", "01"), field("Title", "Chapter title")],
        },
        Made {
            id: "subscribe",
            name: "Subscribe",
            layers: vec![
                k.put("Pill", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(t.panel), radius: 540.0 * k.ky, stroke: Some(Stroke { paint: Paint::Solid(t.accent), width: 3.0 * k.ky }), shadow: None }, [680, 60, 560, 80], both(Motion::SlideUp, 0.0)),
                // The button swells once, a moment after it lands.
                k.on(k.put("Button", k.pill(t.accent), [692, 72, 200, 56], pop(0.3)), Rhythm::Pulse, 0.06, 0.6, 0.4, Repeat::Once),
                k.on(k.put("Ask", k.head("{Ask}", 26.0, t.on_accent, Center), [692, 72, 200, 56], pop(0.3)), Rhythm::Pulse, 0.06, 0.6, 0.4, Repeat::Once),
                k.put("Where", k.body("{Where}", 26.0, t.text, Left), [912, 72, 310, 56], words(0.45)),
            ],
            fields: vec![field("Ask", "Subscribe"), field("Where", "Wherever you listen")],
        },
        Made {
            id: "on-air",
            name: "On air",
            layers: vec![
                k.put("Pill", k.pill(t.panel), [1654, 60, 170, 52], both(Motion::SlideRight, 0.0)),
                // The recording dot beats for as long as it is up.
                k.on(k.put("Dot", k.disc(t.highlight), [1674, 77, 18, 18], pop(0.3)), Rhythm::Pulse, 0.08, 1.4, 0.0, Repeat::Loop),
                k.put("Text", k.head("ON AIR", 24.0, t.text, Left), [1704, 60, 110, 52], words(0.3)),
            ],
            fields: Vec::new(),
        },
        Made {
            id: "end",
            name: "End card",
            layers: vec![
                k.backdrop(),
                // Rings that swell one after another, from the disc out.
                k.on(k.put("Outer ring", k.outline(Form::Ellipse, t.accent, 4.0, 0.0), [1040, 140, 800, 800], (anim(Motion::Scale, 0.5, 0.2), fade(0.2))), Rhythm::Pulse, 0.03, 2.4, 0.6, Repeat::Loop),
                k.on(k.put("Inner ring", k.outline(Form::Ellipse, t.highlight, 3.0, 0.0), [1160, 260, 560, 560], (anim(Motion::Scale, 0.5, 0.1), fade(0.2))), Rhythm::Pulse, 0.03, 2.4, 0.3, Repeat::Loop),
                k.on(k.put("Disc", LayerKind::Shape { form: Form::Ellipse, fill: Paint::Gradient { from: t.accent, to: t.highlight, angle: 45.0 }, radius: 0.0, stroke: None, shadow: None }, [1290, 390, 300, 300], (anim(Motion::Scale, 0.5, 0.0), fade(0.2))), Rhythm::Pulse, 0.03, 2.4, 0.0, Repeat::Loop),
                k.put("Title", pinned(k.big("{Title}", 96.0, Left), VAlign::Bottom), [140, 330, 860, 250], rise(0.3)),
                k.put("Next pill", k.outline(Form::Rectangle, t.accent, 3.0, 540.0 * k.ky), [140, 620, 600, 72], back(Motion::WipeRight, 0.45)),
                k.put("Next", k.body("{Next}", 30.0, t.text, Center), [160, 620, 560, 72], words(0.65)),
            ],
            fields: vec![field("Title", "Thanks for listening"), field("Next", "New episodes every week")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("title", "Episode title", 1, None, &[]),
        ("on-air", "On air", 4, None, &[]),
        ("guest-left", "Guest", 2, Some(6.0), &[]),
        ("guest-right", "Host", 3, Some(6.0), &[]),
        ("chapter", "Chapter 1", 5, Some(5.0), &[]),
        ("subscribe", "Subscribe", 6, Some(8.0), &[]),
        ("end", "End card", 1, None, &[]),
    ];
    (made, plan)
}

/// Conference: type and thin rules. No heavy panels: a hairline, a lot of
/// room, the name set large and everything ranged left on one margin.
fn conference_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let hair = alpha(t.soft, 110);
    // A full screen's heading: a title at the top left over a hairline.
    let heading = |title: &str| vec![k.backdrop(), k.put("Title", k.big(title, 72.0, Left), [140, 110, 1200, 100], rise(0.2)), k.rule("Top rule", hair, [140, 230, 1640, 2], 0.1)];
    let mut agenda = heading("{Title}");
    // The marker beside what is on now fades and returns.
    agenda.push(k.on(k.put("Now dot", k.disc(t.accent), [100, 306, 18, 18], pop(0.5)), Rhythm::Breathe, 0.6, 2.0, 0.0, Repeat::Loop));
    let mut agenda_fields = vec![field("Title", "Today")];
    for (i, (time, session)) in [("09:00", "Welcome"), ("10:30", "Keynote"), ("12:00", "Lunch"), ("13:30", "Workshops"), ("15:00", "Panel and close")].into_iter().enumerate() {
        let (n, y, delay) = (i + 1, 250 + i as i32 * 130, 0.35 + i as f64 * 0.08);
        agenda.push(k.put(&format!("Time {n}"), k.head(&format!("{{Time {n}}}"), 44.0, t.highlight, Left), [140, y + 32, 260, 64], words(delay)));
        agenda.push(k.put(&format!("Session {n}"), k.body(&format!("{{Session {n}}}"), 44.0, t.text, Left), [420, y + 32, 1300, 64], words(delay + 0.05)));
        agenda.push(k.rule(&format!("Rule {n}"), hair, [140, y + 128, 1640, 2], delay));
        agenda_fields.push(field(&format!("Time {n}"), time));
        agenda_fields.push(field(&format!("Session {n}"), session));
    }
    let mut pause = heading("{Title}");
    // The numerals swell a very little, slowly.
    pause.push(k.on(k.put("Countdown", k.clock(Clock::Countdown { seconds: 900.0, format: "mm:ss".into() }, 320.0, 300, t.text, Right), [780, 560, 1000, 400], words(0.4)), Rhythm::Pulse, 0.015, 2.0, 0.0, Repeat::Loop));
    pause.push(k.put("Next label", k.head("NEXT", 26.0, t.accent, Left), [140, 820, 500, 40], words(0.5)));
    pause.push(k.put("Next", k.body("{Next}", 44.0, t.text, Left), [140, 864, 620, 64], words(0.6)));
    let mut thanks = heading("{Title}");
    // Three outlined boxes for the names, each swelling once, a moment
    // after the one before.
    for (i, x) in [140, 700, 1260].into_iter().enumerate() {
        let (n, delay) = (i + 1, 0.3 + i as f64 * 0.12);
        thanks.push(k.on(k.put(&format!("Box {n}"), k.outline(Form::Rectangle, hair, 2.0, k.r(0.5)), [x, 390, 520, 280], (anim(Motion::Fade, 0.4, delay), fade(0.2))), Rhythm::Pulse, 0.03, 0.8, i as f64 * 0.25, Repeat::Once));
        thanks.push(k.put(&format!("Sponsor {n}"), k.head(&format!("{{Sponsor {n}}}"), 44.0, t.text, Center), [x + 20, 390, 480, 280], words(delay + 0.15)));
    }
    thanks.push(k.put("Note", k.body("{Note}", 34.0, t.soft, Left), [140, 730, 1500, 52], words(0.8)));
    let made = vec![
        Made {
            id: "session",
            name: "Session title",
            layers: vec![
                k.backdrop(),
                k.put("Track", k.head("{Track}", 28.0, t.accent, Left), [140, 110, 800, 44], words(0.2)),
                k.put("Time", k.body("{Time}", 28.0, t.soft, Right), [1180, 110, 600, 44], words(0.2)),
                k.rule("Top rule", hair, [140, 170, 1640, 2], 0.1),
                k.put("Session", pinned(k.big("{Session}", 110.0, Left), VAlign::Bottom), [140, 480, 1500, 290], rise(0.3)),
                k.rule("Short rule", t.accent, [140, 806, 120, 6], 0.5),
                k.put("Speaker", k.body("{Speaker}", 44.0, t.soft, Left), [140, 836, 1500, 64], words(0.6)),
            ],
            fields: vec![field("Track", "MAIN STAGE"), field("Time", "10:30"), field("Session", "Session title"), field("Speaker", "Speaker Name, Company")],
        },
        Made {
            id: "speaker",
            name: "Speaker strap",
            layers: vec![
                // No panel: a wash of its color that thins out to the
                // right, so the type reads on any picture.
                k.put("Wash", k.blend(alpha(t.panel, 235), alpha(t.panel, 0), 0.0, 0.0), [96, 800, 1100, 170], (anim(Motion::Fade, 0.4, 0.0), fade(0.3))),
                k.put("Name", k.head("{Name}", 54.0, t.text, Left), [130, 814, 900, 72], rise(0.15)),
                k.rule("Rule", t.accent, [130, 896, 420, 3], 0.3),
                k.put("Role", k.body("{Role}", 30.0, t.soft, Left), [130, 910, 900, 46], words(0.45)),
            ],
            fields: vec![field("Name", "Speaker Name"), field("Role", "Role, Company")],
        },
        Made { id: "agenda", name: "Agenda", layers: agenda, fields: agenda_fields },
        Made {
            id: "qa",
            name: "Questions",
            layers: vec![
                k.put("Box", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(t.panel), radius: k.r(0.5), stroke: Some(Stroke { paint: Paint::Solid(t.accent), width: 3.0 * k.ky }), shadow: None }, [1304, 810, 520, 150], both(Motion::SlideRight, 0.0)),
                k.put("Ask", k.head("{Ask}", 34.0, t.text, Left), [1338, 828, 460, 50], words(0.3)),
                k.put("How", k.body("{How}", 30.0, t.highlight, Left), [1338, 886, 460, 46], words(0.4)),
            ],
            fields: vec![field("Ask", "Questions?"), field("How", "event.example/ask")],
        },
        Made { id: "break", name: "Break", layers: pause, fields: vec![field("Title", "Back in"), field("Next", "Workshops")] },
        Made {
            id: "thanks",
            name: "Thanks",
            layers: thanks,
            fields: vec![field("Title", "Thank you to our sponsors"), field("Sponsor 1", "Sponsor One"), field("Sponsor 2", "Sponsor Two"), field("Sponsor 3", "Sponsor Three"), field("Note", "And to everyone who came")],
        },
        Made {
            id: "wifi",
            name: "Wi-Fi",
            layers: vec![
                k.put("Box", k.rect(t.panel, k.r(0.5)), [96, 930, 600, 84], back(Motion::WipeRight, 0.0)),
                k.put("Network label", k.head("WI-FI", 18.0, t.accent, Left), [122, 938, 250, 28], words(0.25)),
                k.put("Network", k.body("{Network}", 30.0, t.text, Left), [122, 964, 250, 42], words(0.3)),
                k.put("Divider", k.rect(hair, 0.0), [396, 946, 2, 52], back(Motion::WipeDown, 0.25)),
                k.put("Password label", k.head("PASSWORD", 18.0, t.accent, Left), [422, 938, 250, 28], words(0.35)),
                k.put("Password", k.body("{Password}", 30.0, t.text, Left), [422, 964, 250, 42], words(0.4)),
            ],
            fields: vec![field("Network", "Event"), field("Password", "welcome")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("agenda", "Agenda", 1, None, &[]),
        ("wifi", "Wi-Fi", 4, None, &[]),
        ("session", "Keynote", 1, None, &[("Session", "Keynote")]),
        ("speaker", "Keynote speaker", 2, Some(6.0), &[]),
        ("qa", "Questions", 3, None, &[]),
        ("break", "Break", 1, None, &[]),
        ("thanks", "Thanks", 1, None, &[]),
    ];
    (made, plan)
}

/// Worship: centred, soft and quiet. Washes in place of boxes, slow
/// fades, a small ornament between hairlines.
fn worship_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    use Align::{Center, Left, Right};
    let slow = |delay: f64| (anim(Motion::Fade, 0.6, delay), fade(0.3));
    let diamond = LayerKind::Shape { form: Form::Polygon { sides: 4 }, fill: Paint::Solid(t.accent), radius: 0.0, stroke: None, shadow: None };
    let made = vec![
        Made {
            id: "welcome",
            name: "Welcome",
            layers: vec![
                k.backdrop(),
                k.put("Frame", k.outline(Form::Rectangle, alpha(t.soft, 110), 2.0, k.r(1.0)), [80, 80, 1760, 920], slow(0.2)),
                k.put("Title", k.big("{Title}", 120.0, Center), [160, 350, 1600, 170], slow(0.3)),
                // The ornament: a hairline, a diamond, a hairline, each
                // fading and returning a moment after the last.
                k.on(k.put("Left rule", k.rect(t.accent, 0.0), [770, 569, 150, 3], (anim(Motion::WipeLeft, 0.5, 0.6), fade(0.2))), Rhythm::Breathe, 0.5, 3.0, 0.3, Repeat::Loop),
                k.on(k.put("Ornament", diamond.clone(), [948, 558, 24, 24], pop(0.5)), Rhythm::Breathe, 0.5, 3.0, 0.0, Repeat::Loop),
                k.on(k.put("Right rule", k.rect(t.accent, 0.0), [1000, 569, 150, 3], (anim(Motion::WipeRight, 0.5, 0.6), fade(0.2))), Rhythm::Breathe, 0.5, 3.0, 0.3, Repeat::Loop),
                k.put("Subtitle", k.body("{Subtitle}", 46.0, t.soft, Center), [160, 616, 1600, 70], slow(0.7)),
            ],
            fields: vec![field("Title", "Welcome"), field("Subtitle", "We're glad you're here")],
        },
        Made {
            id: "lyrics",
            name: "Lyrics",
            layers: vec![
                k.put("Wash", k.blend(alpha(t.panel, 0), alpha(t.panel, 235), 90.0, 0.0), [0, 680, 1920, 400], (fade(0.4), fade(0.3))),
                k.put("Lines", k.big("{Lines}", 58.0, Center), [160, 800, 1600, 200], (fade(0.3), fade(0.2))),
            ],
            fields: vec![field("Lines", "First line of the verse\nSecond line of the verse")],
        },
        Made {
            id: "scripture",
            name: "Scripture",
            layers: vec![
                k.backdrop(),
                k.put("Reference", k.head("{Reference}", 52.0, t.highlight, Right), [140, 290, 400, 500], slow(0.3)),
                k.put("Tall rule", k.rect(t.accent, 0.0), [580, 290, 3, 500], (anim(Motion::WipeDown, 0.6, 0.2), fade(0.2))),
                k.put("Verse", k.body("{Verse}", 56.0, t.text, Left), [630, 290, 1150, 500], slow(0.5)),
            ],
            fields: vec![field("Verse", "The words of the passage, as read today."), field("Reference", "Book 1:1")],
        },
        Made {
            id: "speaker",
            name: "Speaker strap",
            layers: vec![
                // A wash that thins out to both sides: no box, no edges.
                k.put("Wash, left", k.blend(alpha(t.panel, 0), alpha(t.panel, 235), 0.0, 0.0), [400, 826, 560, 136], slow(0.0)),
                k.put("Wash, right", k.blend(alpha(t.panel, 235), alpha(t.panel, 0), 0.0, 0.0), [960, 826, 560, 136], slow(0.0)),
                k.put("Name", k.head("{Name}", 46.0, t.text, Center), [480, 836, 960, 62], slow(0.2)),
                k.put("Rule", k.rect(t.accent, 0.0), [900, 902, 120, 3], pop(0.4)),
                k.put("Role", k.body("{Role}", 28.0, t.soft, Center), [480, 910, 960, 42], slow(0.4)),
            ],
            fields: vec![field("Name", "Speaker Name"), field("Role", "Message")],
        },
        Made {
            id: "notices",
            name: "Notices ticker",
            layers: vec![
                k.put("Band", k.rect(t.panel, 0.0), [0, 1010, 1920, 70], slow(0.0)),
                k.put("Label pill", k.outline(Form::Rectangle, t.accent, 2.0, 540.0 * k.ky), [96, 1021, 230, 48], slow(0.2)),
                k.put("Label", k.head("{Label}", 22.0, t.text, Center), [96, 1021, 230, 48], slow(0.2)),
                k.put("Items", LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: k.style(28.0, 500, t.text, Left), speed: 100.0 * k.k, separator: "   ◆   ".into() }, [350, 1010, 1570, 70], slow(0.2)),
            ],
            fields: vec![field("Label", "THIS WEEK"), field("Items", "Coffee after the service\nYouth group, Friday 7 pm\nVolunteers welcome")],
        },
        Made {
            id: "countdown",
            name: "Countdown",
            layers: vec![
                k.backdrop(),
                k.put("Title", k.body("{Title}", 50.0, t.soft, Center), [160, 290, 1600, 70], slow(0.2)),
                k.put("Countdown", k.clock(Clock::Countdown { seconds: 600.0, format: "mm:ss".into() }, 260.0, 300, t.text, Center), [460, 380, 1000, 320], slow(0.4)),
                // The hairlines drift out from the numerals and back.
                k.on(k.put("Left rule", k.rect(t.accent, 0.0), [330, 540, 180, 3], (anim(Motion::WipeLeft, 0.5, 0.6), fade(0.2))), Rhythm::Sway, -14.0, 3.0, 0.0, Repeat::Loop),
                k.on(k.put("Right rule", k.rect(t.accent, 0.0), [1410, 540, 180, 3], (anim(Motion::WipeRight, 0.5, 0.6), fade(0.2))), Rhythm::Sway, 14.0, 3.0, 0.0, Repeat::Loop),
                k.put("Note", k.body("{Note}", 36.0, t.soft, Center), [160, 730, 1600, 54], slow(0.7)),
            ],
            fields: vec![field("Title", "The service begins in"), field("Note", "Find a seat and say hello")],
        },
    ];
    let plan: Vec<Planned> = vec![
        ("countdown", "Countdown", 1, None, &[]),
        ("welcome", "Welcome", 1, None, &[]),
        ("notices", "Notices", 4, None, &[]),
        ("lyrics", "Verse 1", 2, None, &[]),
        ("lyrics", "Chorus", 2, None, &[("Lines", "The chorus, first line\nThe chorus, second line")]),
        ("scripture", "Reading", 1, None, &[]),
        ("speaker", "Speaker", 3, Some(6.0), &[]),
    ];
    (made, plan)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(streamer(1920, 1080).templates.len(), 10);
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

    /// Every set shows what layers can do while on air: each has a
    /// template with an on-air animation and one whose layers start theirs
    /// at different times, and between them the sets use every kind, both
    /// repeats, and a pulse in several templates. None is on text to read.
    #[test]
    fn every_set_shows_on_air_animation() {
        let mut kinds = std::collections::BTreeSet::new();
        let mut repeats = std::collections::BTreeSet::new();
        let mut pulsing = 0;
        for set in Set::ALL {
            let p = sample(set, &THEMES[0], 1920, 1080);
            let (mut any, mut staggered) = (false, false);
            for t in &p.templates {
                let on: Vec<&Layer> = t.layers.iter().filter(|l| !l.animate_on.is_none()).collect();
                any |= !on.is_empty();
                let starts: std::collections::BTreeSet<i64> = on.iter().map(|l| ((l.animate_in.length() + l.animate_on.delay) * 1000.0).round() as i64).collect();
                staggered |= on.len() >= 2 && starts.len() >= 2;
                pulsing += on.iter().any(|l| l.animate_on.kind == Rhythm::Pulse) as usize;
                for l in on {
                    let c = l.animate_on;
                    kinds.insert(c.kind.label());
                    repeats.insert(c.repeat == Repeat::Once);
                    assert!((0.4..=3.0).contains(&c.period), "{set:?} {} {}: {c:?}", t.name, l.name);
                    // Small marks and numerals move; words stay still, but
                    // for a label of a word or two that lands with its tab.
                    if let LayerKind::Text { text, style } = &l.kind {
                        assert!(c.repeat == Repeat::Once || text.len() <= 2, "{set:?} {} {}: text does not loop", t.name, l.name);
                        assert!(c.kind == Rhythm::Pulse && c.amount <= 0.08 && (style.size >= 24.0 || text.len() <= 2), "{set:?} {} {}", t.name, l.name);
                    }
                }
            }
            assert!(any, "{set:?} has an on-air animation");
            assert!(staggered, "{set:?} has a template whose on-air animations start apart");
        }
        assert_eq!(kinds.len(), Rhythm::ALL.len() - 1, "{kinds:?}");
        assert_eq!(repeats.len(), 2, "both once and looping");
        assert!(pulsing >= 3, "{pulsing} templates pulse");
    }

    /// Every color in every sample is one of its theme's, at whatever
    /// alpha (or black, for a shadow): so any set can be had in any theme.
    #[test]
    fn every_color_is_the_themes() {
        for set in Set::ALL {
            for th in &THEMES {
                let own = [th.back_from, th.back_to, th.panel, th.text, th.soft, th.accent, th.on_accent, th.highlight];
                let check = |p: &Paint, what: &str| {
                    let colors = match *p {
                        Paint::Solid(c) => vec![c],
                        Paint::Gradient { from, to, .. } => vec![from, to],
                    };
                    for c in colors {
                        assert!(own.iter().any(|o| (o.r, o.g, o.b) == (c.r, c.g, c.b)), "{set:?} in {}: {what} is {}", th.name, c.hex());
                    }
                };
                for t in &sample(set, th, 1920, 1080).templates {
                    for l in &t.layers {
                        let what = format!("{} / {}", t.name, l.name);
                        match &l.kind {
                            LayerKind::Shape { fill, stroke, .. } => {
                                check(fill, &what);
                                if let Some(s) = stroke {
                                    check(&s.paint, &what);
                                }
                            }
                            LayerKind::Text { style, .. } | LayerKind::Clock { style, .. } | LayerKind::Ticker { style, .. } => {
                                check(&style.fill, &what);
                                assert_eq!(style.font, th.font, "{what}");
                            }
                            LayerKind::Image { .. } => {}
                        }
                    }
                }
            }
        }
    }

    /// Text sized to itself draws where the sample laid it out: with its
    /// defaults and every item's values, in every theme, its box stays in
    /// the frame (on a computer with the theme's font).
    #[test]
    fn sample_text_fits_where_it_was_laid_out() {
        let mut r = crate::render::Renderer::new();
        if r.families().is_empty() {
            return;
        }
        let mut over = Vec::new();
        for set in Set::ALL {
            for theme in &THEMES {
                if !theme.font.is_empty() && !r.families().iter().any(|f| f.eq_ignore_ascii_case(theme.font)) {
                    continue;
                }
                let p = sample(set, theme, 1920, 1080);
                for t in &p.templates {
                    let defaults: std::collections::BTreeMap<String, String> = t.fields.iter().map(|f| (f.name.clone(), f.default.clone())).collect();
                    let mut fills = vec![defaults.clone()];
                    for i in p.rundown.iter().filter(|i| i.template == t.id) {
                        let mut m = defaults.clone();
                        m.extend(i.fields.clone());
                        fills.push(m);
                    }
                    for l in &t.layers {
                        let LayerKind::Text { text, style } = &l.kind else { continue };
                        assert!(!style.sizing.is_fixed(), "{set:?} {} {}", t.name, l.name);
                        for f in &fills {
                            let filled = text::fill(text, f, &text::NoData);
                            let b = r.text_frame(&filled, style, l.frame);
                            if b.w > l.frame.w + 1.0 || b.h > l.frame.h + 1.0 {
                                over.push(format!("{set:?} {} / {} in {}: {filled:?} {b:?} in {:?}", t.name, l.name, theme.name, l.frame));
                            }
                        }
                    }
                }
            }
        }
        assert!(over.is_empty(), "{over:#?}");
    }
}
