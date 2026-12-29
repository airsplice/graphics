//! Sample graphics, ready to use and change: sets for streamers, news,
//! sports, esports, podcasts, conferences and worship, each in any theme
//! (see `theme`), with a rundown that plays them in the order a show runs.
//! Full screens go on layer 1, so each replaces the last; straps, cards and
//! bugs stack above.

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
/// 1920 by 1080.
struct Kit<'a> {
    t: &'a Theme,
    k: f32,
    ky: f32,
}

impl Kit<'_> {
    fn f(&self, x: f32, y: f32, w: f32, h: f32) -> Frame {
        Frame { x: x * self.k, y: y * self.ky, w: w * self.k, h: h * self.ky }
    }

    fn style(&self, size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { font: self.t.font.into(), size: size * self.ky, weight, fill: Paint::Solid(color), align, ..TextStyle::default() }
    }

    /// A title: the theme's weight, with a soft shadow on dark themes (on
    /// light ones a shadow only greys the edges of dark text).
    fn title(&self, size: f32, color: Color, align: Align) -> TextStyle {
        let dark = super::theme::contrast(self.t.back_from, Color::BLACK) < super::theme::contrast(self.t.back_from, Color::WHITE);
        let shadow = dark.then_some(Shadow { color: Color { a: 120, ..Color::BLACK }, dx: 0.0, dy: 3.0 * self.ky, blur: 8.0 * self.ky });
        TextStyle { shadow, ..self.style(size, self.t.title_weight, color, align) }
    }

    fn r(&self, scale: f32) -> f32 {
        self.t.radius * scale * self.ky
    }

    fn shape(&self, fill: Color, radius: f32) -> LayerKind {
        LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(fill), radius, stroke: None }
    }

    fn text(&self, t: &str, style: TextStyle) -> LayerKind {
        LayerKind::Text { text: t.into(), style }
    }

    fn backdrop(&self) -> Layer {
        let t = self.t;
        layer("Backdrop", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Gradient { from: t.back_from, to: t.back_to, angle: t.back_angle }, radius: 0.0, stroke: None }, self.f(0.0, 0.0, 1920.0, 1080.0), fade(0.6), fade(0.6))
    }

    fn line(&self, x: f32, y: f32, w: f32) -> Layer {
        layer("Line", self.shape(self.t.accent, 2.0 * self.ky), self.f(x, y, w, 6.0), anim(Motion::WipeRight, 0.5, 0.4), fade(0.3))
    }

    /// A strap in the lower third: a panel, an accent edge, two lines.
    fn strap(&self, x: f32, y: f32, w: f32, top: &str, bottom: &str) -> Vec<Layer> {
        let t = self.t;
        vec![
            layer("Bar", self.shape(t.panel, self.r(0.5)), self.f(x, y, w, 140.0), anim(Motion::WipeRight, 0.5, 0.0), fade(0.3)),
            layer("Accent", self.shape(t.accent, 0.0), self.f(x, y, 10.0, 140.0), anim(Motion::WipeDown, 0.3, 0.0), fade(0.3)),
            layer("Top line", self.text(top, self.style(50.0, t.title_weight, t.text, Align::Left)), self.f(x + 36.0, y + 10.0, w - 60.0, 68.0), anim(Motion::Fade, 0.4, 0.3), fade(0.2)),
            layer("Bottom line", self.text(bottom, self.style(32.0, 400, t.soft, Align::Left)), self.f(x + 36.0, y + 76.0, w - 60.0, 52.0), anim(Motion::Fade, 0.4, 0.45), fade(0.2)),
        ]
    }

    /// A full screen: the backdrop, a big title, a line, a second line.
    fn screen(&self, title: &str, second: &str) -> Vec<Layer> {
        let t = self.t;
        vec![
            self.backdrop(),
            layer("Title", self.text(title, self.title(110.0, t.text, Align::Center)), self.f(80.0, 330.0, 1760.0, 170.0), anim(Motion::SlideDown, 0.7, 0.2), fade(0.4)),
            self.line(810.0, 520.0, 300.0),
            layer("Second line", self.text(second, self.style(50.0, 500, t.soft, Align::Center)), self.f(160.0, 570.0, 1600.0, 80.0), anim(Motion::Fade, 0.5, 0.6), fade(0.3)),
        ]
    }

    /// A ticker band along the bottom, its items from a field.
    fn ticker(&self, label: Option<&str>) -> Vec<Layer> {
        let t = self.t;
        let mut out = vec![layer("Band", self.shape(t.panel, 0.0), self.f(0.0, 1030.0, 1920.0, 50.0), anim(Motion::SlideDown, 0.4, 0.0), anim(Motion::SlideDown, 0.4, 0.0))];
        let x = if let Some(label) = label {
            out.push(layer("Label box", self.shape(t.accent, 0.0), self.f(0.0, 1030.0, 220.0, 50.0), anim(Motion::SlideDown, 0.4, 0.0), anim(Motion::SlideDown, 0.4, 0.0)));
            out.push(layer("Label", self.text(label, self.style(26.0, 800, t.on_accent, Align::Center)), self.f(0.0, 1030.0, 220.0, 50.0), anim(Motion::SlideDown, 0.4, 0.0), anim(Motion::SlideDown, 0.4, 0.0)));
            240.0
        } else {
            0.0
        };
        out.push(layer(
            "Items",
            LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: self.style(28.0, 500, t.text, Align::Left), speed: 120.0 * self.k, separator: "   •   ".into() },
            self.f(x, 1030.0, 1920.0 - x, 50.0),
            anim(Motion::SlideDown, 0.4, 0.0),
            anim(Motion::SlideDown, 0.4, 0.0),
        ));
        out
    }

    /// A small corner bug: a panel with one line.
    fn bug(&self, x: f32, y: f32, w: f32, text: &str, color: Color) -> Vec<Layer> {
        let t = self.t;
        vec![
            layer("Box", self.shape(t.panel, self.r(1.0).min(23.0 * self.ky)), self.f(x, y, w, 46.0), fade(0.4), fade(0.4)),
            layer("Text", self.text(text, self.style(26.0, 600, color, Align::Center)), self.f(x, y, w, 46.0), fade(0.4), fade(0.4)),
        ]
    }

    /// A countdown under a title, on a full screen.
    fn countdown_screen(&self, title: &str, seconds: f64) -> Vec<Layer> {
        let t = self.t;
        let mut out = self.screen(title, "");
        out.pop();
        out.push(layer(
            "Countdown",
            LayerKind::Clock { clock: Clock::Countdown { seconds, format: "m:ss".into() }, style: self.style(110.0, 300, t.accent, Align::Center) },
            self.f(560.0, 560.0, 800.0, 150.0),
            anim(Motion::Fade, 0.6, 0.6),
            fade(0.3),
        ));
        out
    }
}

fn anim(kind: Motion, duration: f64, delay: f64) -> Animation {
    Animation { kind, duration, delay, easing: Easing::EaseOut }
}

fn fade(duration: f64) -> Animation {
    Animation { kind: Motion::Fade, duration, delay: 0.0, easing: Easing::Linear }
}

fn layer(name: &str, kind: LayerKind, frame: Frame, animate_in: Animation, animate_out: Animation) -> Layer {
    Layer { name: name.into(), kind, frame, opacity: 1.0, animate_in, animate_out, animate_on: Default::default(), hidden: false, locked: false, other: Default::default() }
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

fn streamer_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let mut starting = k.countdown_screen("{Title}", 300.0);
    starting.push(layer("Handle", k.text("{Handle}", k.style(40.0, 500, t.soft, Align::Center)), k.f(160.0, 880.0, 1600.0, 60.0), anim(Motion::Fade, 0.6, 0.9), fade(0.3)));
    let mut ending = k.screen("{Title}", "Next stream: {Next stream}");
    ending.push(layer("Handle", k.text("{Handle}", k.style(40.0, 500, t.soft, Align::Center)), k.f(160.0, 880.0, 1600.0, 60.0), anim(Motion::Fade, 0.5, 0.9), fade(0.3)));
    let made = vec![
        Made { id: "starting", name: "Starting soon", layers: starting, fields: vec![field("Title", "Starting soon"), field("Handle", "@yourname")] },
        Made { id: "brb", name: "Be right back", layers: k.screen("{Title}", "{Note}"), fields: vec![field("Title", "Be right back"), field("Note", "Grab a drink, we'll be back in a moment")] },
        Made {
            id: "ending",
            name: "Thanks for watching",
            layers: ending,
            fields: vec![field("Title", "Thanks for watching"), field("Next stream", "Friday, 8 pm"), field("Handle", "@yourname")],
        },
        Made {
            id: "follower",
            name: "New follower",
            layers: vec![
                layer("Card", k.shape(t.panel, k.r(3.0).min(55.0 * k.ky)), k.f(610.0, 60.0, 700.0, 110.0), anim(Motion::SlideUp, 0.5, 0.0), anim(Motion::SlideUp, 0.4, 0.0)),
                layer("Badge", k.shape(t.highlight, 35.0 * k.ky), k.f(630.0, 80.0, 70.0, 70.0), anim(Motion::Scale, 0.4, 0.3), anim(Motion::SlideUp, 0.4, 0.0)),
                layer("Star", k.text("★", k.style(42.0, 700, t.on_accent, Align::Center)), k.f(630.0, 80.0, 70.0, 70.0), anim(Motion::Scale, 0.4, 0.35), anim(Motion::SlideUp, 0.4, 0.0)),
                layer("Message", k.text("{Name} just followed", k.style(40.0, 700, t.text, Align::Left)), k.f(720.0, 60.0, 570.0, 110.0), anim(Motion::Fade, 0.4, 0.3), anim(Motion::SlideUp, 0.4, 0.0)),
            ],
            fields: vec![field("Name", "Someone")],
        },
        Made {
            id: "socials",
            name: "Socials",
            layers: vec![
                layer("Tag", k.shape(t.panel, 27.0 * k.ky), k.f(40.0, 980.0, 460.0, 54.0), anim(Motion::WipeRight, 0.5, 0.0), anim(Motion::WipeLeft, 0.4, 0.0)),
                layer("Dot", k.shape(t.accent, 10.0 * k.ky), k.f(58.0, 997.0, 20.0, 20.0), anim(Motion::Scale, 0.3, 0.3), fade(0.2)),
                layer("Handle", k.text("{Handle}", k.style(30.0, 600, t.text, Align::Left)), k.f(92.0, 980.0, 400.0, 54.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
            ],
            fields: vec![field("Handle", "@yourname everywhere")],
        },
        Made {
            id: "playing",
            name: "Now playing",
            layers: vec![
                layer("Card", k.shape(t.panel, k.r(1.0)), k.f(1420.0, 880.0, 460.0, 130.0), anim(Motion::SlideRight, 0.5, 0.0), anim(Motion::SlideRight, 0.4, 0.0)),
                layer("Label", k.text("NOW PLAYING", k.style(20.0, 700, t.accent, Align::Left)), k.f(1450.0, 892.0, 400.0, 30.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
                layer("Song", k.text("{Song}", k.style(34.0, 700, t.text, Align::Left)), k.f(1450.0, 920.0, 400.0, 46.0), anim(Motion::Fade, 0.3, 0.4), fade(0.2)),
                layer("Artist", k.text("{Artist}", k.style(26.0, 400, t.soft, Align::Left)), k.f(1450.0, 964.0, 400.0, 36.0), anim(Motion::Fade, 0.3, 0.5), fade(0.2)),
            ],
            fields: vec![field("Song", "Song title"), field("Artist", "Artist")],
        },
        Made {
            id: "webcam",
            name: "Webcam frame",
            layers: vec![
                layer(
                    "Frame",
                    LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(Color { a: 0, ..t.panel }), radius: k.r(1.3), stroke: Some(Stroke { paint: Paint::Solid(t.accent), width: 6.0 * k.ky }) },
                    k.f(1440.0, 60.0, 440.0, 260.0),
                    anim(Motion::Fade, 0.4, 0.0),
                    fade(0.3),
                ),
                layer("Name tag", k.shape(t.accent, k.r(0.6)), k.f(1460.0, 300.0, 220.0, 40.0), anim(Motion::WipeRight, 0.4, 0.3), fade(0.2)),
                layer("Name", k.text("{Name}", k.style(24.0, 700, t.on_accent, Align::Center)), k.f(1460.0, 300.0, 220.0, 40.0), anim(Motion::Fade, 0.3, 0.5), fade(0.2)),
            ],
            fields: vec![field("Name", "yourname")],
        },
        Made { id: "topic", name: "Topic", layers: k.strap(60.0, 60.0, 760.0, "{Topic}", "{Detail}"), fields: vec![field("Topic", "What we're doing today"), field("Detail", "Come hang out")] },
        Made {
            id: "timer",
            name: "Stream timer",
            layers: {
                let mut l = k.bug(1640.0, 990.0, 240.0, "", t.text);
                l[1] = layer("Live for", LayerKind::Clock { clock: Clock::CountUp { format: "LIVE H:mm:ss".into() }, style: k.style(26.0, 600, t.text, Align::Center) }, k.f(1640.0, 990.0, 240.0, 46.0), fade(0.4), fade(0.4));
                l
            },
            fields: Vec::new(),
        },
        Made { id: "schedule", name: "Schedule ticker", layers: k.ticker(None), fields: vec![field("Items", "Mondays: chill games\nWednesdays: community night\nFridays: big stream, 8 pm\nBe kind in chat")] },
    ];
    let plan: Vec<Planned> = vec![
        ("starting", "Starting soon", 1, None, &[]),
        ("webcam", "Webcam frame", 5, None, &[]),
        ("socials", "Socials", 3, None, &[]),
        ("timer", "Stream timer", 4, None, &[]),
        ("topic", "Topic: just chatting", 2, None, &[("Topic", "Just chatting")]),
        ("playing", "Now playing", 2, Some(10.0), &[]),
        ("follower", "New follower", 6, Some(5.0), &[("Name", "Ada")]),
        ("schedule", "Schedule ticker", 7, None, &[]),
        ("brb", "Be right back", 1, None, &[]),
        ("topic", "Topic: Q and A", 2, None, &[("Topic", "Questions from chat"), ("Detail", "Ask away")]),
        ("ending", "Thanks for watching", 1, None, &[]),
    ];
    (made, plan)
}

fn news_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let made = vec![
        Made { id: "name", name: "Name strap", layers: k.strap(120.0, 820.0, 900.0, "{Name}", "{Title}"), fields: vec![field("Name", "Name Surname"), field("Title", "Title, Organisation")] },
        Made {
            id: "breaking",
            name: "Breaking",
            layers: vec![
                layer("Label box", k.shape(t.accent, 0.0), k.f(120.0, 820.0, 300.0, 60.0), anim(Motion::WipeRight, 0.3, 0.0), fade(0.3)),
                layer("Label", k.text("{Label}", k.style(32.0, 900, t.on_accent, Align::Center)), k.f(120.0, 820.0, 300.0, 60.0), anim(Motion::Fade, 0.2, 0.2), fade(0.2)),
                layer("Bar", k.shape(t.panel, 0.0), k.f(120.0, 880.0, 1400.0, 100.0), anim(Motion::WipeRight, 0.5, 0.15), fade(0.3)),
                layer("Headline", k.text("{Headline}", k.style(52.0, t.title_weight, t.text, Align::Left)), k.f(150.0, 880.0, 1340.0, 100.0), anim(Motion::Fade, 0.4, 0.5), fade(0.2)),
            ],
            fields: vec![field("Label", "BREAKING"), field("Headline", "The headline goes here")],
        },
        Made { id: "ticker", name: "Headlines ticker", layers: k.ticker(Some("{Label}")), fields: vec![field("Label", "LATEST"), field("Items", "First headline\nSecond headline\nThird headline")] },
        Made {
            id: "location",
            name: "Location",
            layers: vec![
                layer("Live box", k.shape(t.accent, 0.0), k.f(60.0, 60.0, 110.0, 50.0), fade(0.3), fade(0.3)),
                layer("Live", k.text("LIVE", k.style(28.0, 900, t.on_accent, Align::Center)), k.f(60.0, 60.0, 110.0, 50.0), fade(0.3), fade(0.3)),
                layer("Place box", k.shape(t.panel, 0.0), k.f(170.0, 60.0, 420.0, 50.0), anim(Motion::WipeRight, 0.4, 0.1), fade(0.3)),
                layer("Place", k.text("{Place}", k.style(28.0, 600, t.text, Align::Left)), k.f(190.0, 60.0, 390.0, 50.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
            ],
            fields: vec![field("Place", "City, Country")],
        },
        Made { id: "headline", name: "Full-screen headline", layers: k.screen("{Headline}", "{Summary}"), fields: vec![field("Headline", "Headline"), field("Summary", "One line on what happened")] },
        Made {
            id: "quote",
            name: "Quote",
            layers: vec![
                k.backdrop(),
                layer("Mark", k.text("“", k.style(240.0, 800, t.accent, Align::Left)), k.f(220.0, 195.0, 200.0, 290.0), anim(Motion::Scale, 0.5, 0.2), fade(0.3)),
                layer("Quote", k.text("{Quote}", k.style(64.0, 500, t.text, Align::Left)), k.f(400.0, 300.0, 1300.0, 360.0), anim(Motion::Fade, 0.6, 0.4), fade(0.3)),
                layer("Who", k.text("{Who}", k.style(40.0, 700, t.highlight, Align::Left)), k.f(400.0, 700.0, 1300.0, 70.0), anim(Motion::Fade, 0.5, 0.8), fade(0.3)),
            ],
            fields: vec![field("Quote", "Words someone said, in full, as they said them."), field("Who", "Name Surname")],
        },
        Made {
            id: "clock",
            name: "Clock",
            layers: {
                let mut l = k.bug(1700.0, 60.0, 160.0, "", t.text);
                l[1] = layer("Time", LayerKind::Clock { clock: Clock::TimeOfDay { format: "HH:mm".into() }, style: k.style(30.0, 700, t.text, Align::Center) }, k.f(1700.0, 60.0, 160.0, 46.0), fade(0.4), fade(0.4));
                l
            },
            fields: Vec::new(),
        },
    ];
    let plan: Vec<Planned> = vec![
        ("headline", "Opening headline", 1, None, &[]),
        ("clock", "Clock", 4, None, &[]),
        ("location", "Location", 3, None, &[]),
        ("ticker", "Headlines ticker", 5, None, &[]),
        ("name", "Presenter", 2, Some(6.0), &[("Name", "Presenter Name"), ("Title", "Presenter")]),
        ("breaking", "Breaking", 2, None, &[]),
        ("name", "Reporter", 2, Some(6.0), &[("Name", "Reporter Name"), ("Title", "Reporting from the scene")]),
        ("quote", "Quote", 1, None, &[]),
    ];
    (made, plan)
}

fn sports_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let cell = |name: &str, text: &str, x: f32, w: f32, fill: Color, color: Color, weight: u16| {
        vec![
            layer(&format!("{name} box"), k.shape(fill, 0.0), k.f(x, 60.0, w, 64.0), anim(Motion::WipeRight, 0.4, 0.0), fade(0.3)),
            layer(name, k.text(text, k.style(34.0, weight, color, Align::Center)), k.f(x, 60.0, w, 64.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
        ]
    };
    let mut scorebug = Vec::new();
    scorebug.extend(cell("Home", "{Home}", 60.0, 170.0, t.panel, t.text, 700));
    scorebug.extend(cell("Home score", "{Home score}", 230.0, 80.0, t.accent, t.on_accent, 900));
    scorebug.extend(cell("Away score", "{Away score}", 310.0, 80.0, t.accent, t.on_accent, 900));
    scorebug.extend(cell("Away", "{Away}", 390.0, 170.0, t.panel, t.text, 700));
    scorebug.extend(cell("Period", "{Period}", 560.0, 90.0, t.panel, t.soft, 500));
    scorebug.push(layer(
        "Game clock",
        LayerKind::Clock { clock: Clock::Countdown { seconds: 20.0 * 60.0, format: "mm:ss".into() }, style: k.style(34.0, 700, t.highlight, Align::Center) },
        k.f(650.0, 60.0, 130.0, 64.0),
        anim(Motion::Fade, 0.3, 0.3),
        fade(0.2),
    ));
    scorebug.insert(scorebug.len() - 1, layer("Clock box", k.shape(t.panel, 0.0), k.f(650.0, 60.0, 130.0, 64.0), anim(Motion::WipeRight, 0.4, 0.0), fade(0.3)));
    let mut final_score = vec![k.backdrop()];
    final_score.push(layer("Label", k.text("{Label}", k.style(40.0, 700, t.soft, Align::Center)), k.f(160.0, 250.0, 1600.0, 70.0), anim(Motion::Fade, 0.4, 0.2), fade(0.3)));
    final_score.push(layer("Home", k.text("{Home}", k.title(80.0, t.text, Align::Right)), k.f(160.0, 420.0, 600.0, 140.0), anim(Motion::SlideLeft, 0.6, 0.3), fade(0.3)));
    final_score.push(layer("Score", k.text("{Home score} - {Away score}", k.title(140.0, t.highlight, Align::Center)), k.f(760.0, 400.0, 400.0, 180.0), anim(Motion::Scale, 0.5, 0.6), fade(0.3)));
    final_score.push(layer("Away", k.text("{Away}", k.title(80.0, t.text, Align::Left)), k.f(1160.0, 420.0, 600.0, 140.0), anim(Motion::SlideRight, 0.6, 0.3), fade(0.3)));
    final_score.push(k.line(810.0, 620.0, 300.0));
    let stat = |label: &str, field_name: &str, x: f32| {
        vec![
            layer(&format!("{label} value"), k.text(&format!("{{{field_name}}}"), k.title(90.0, t.highlight, Align::Center)), k.f(x, 420.0, 440.0, 130.0), anim(Motion::Scale, 0.5, 0.4), fade(0.3)),
            layer(&format!("{label} label"), k.text(label, k.style(36.0, 500, t.soft, Align::Center)), k.f(x, 560.0, 440.0, 60.0), anim(Motion::Fade, 0.4, 0.6), fade(0.3)),
        ]
    };
    let mut stats = vec![k.backdrop(), layer("Player", k.text("{Player}", k.title(80.0, t.text, Align::Center)), k.f(160.0, 220.0, 1600.0, 120.0), anim(Motion::SlideDown, 0.6, 0.2), fade(0.3))];
    stats.extend(stat("Goals", "Goals", 260.0));
    stats.extend(stat("Assists", "Assists", 740.0));
    stats.extend(stat("Minutes", "Minutes", 1220.0));
    let made = vec![
        Made {
            id: "scorebug",
            name: "Scorebug",
            layers: scorebug,
            fields: vec![field("Home", "HOME"), field("Home score", "0"), field("Away score", "0"), field("Away", "AWAY"), field("Period", "1st")],
        },
        Made { id: "player", name: "Player strap", layers: k.strap(120.0, 820.0, 900.0, "{Number}  {Player}", "{Position}, {Team}"), fields: vec![field("Number", "10"), field("Player", "Player Name"), field("Position", "Forward"), field("Team", "Team")] },
        Made {
            id: "goal",
            name: "Goal",
            layers: vec![
                layer("Flash", k.shape(t.accent, 0.0), k.f(0.0, 400.0, 1920.0, 280.0), anim(Motion::WipeRight, 0.35, 0.0), anim(Motion::WipeLeft, 0.35, 0.0)),
                layer("Goal", k.text("{Label}", k.title(160.0, t.on_accent, Align::Center)), k.f(0.0, 400.0, 1920.0, 200.0), anim(Motion::Scale, 0.4, 0.2), fade(0.2)),
                layer("Scorer", k.text("{Player}", k.style(48.0, 700, t.on_accent, Align::Center)), k.f(0.0, 590.0, 1920.0, 80.0), anim(Motion::Fade, 0.3, 0.4), fade(0.2)),
            ],
            fields: vec![field("Label", "GOAL!"), field("Player", "Player Name")],
        },
        Made {
            id: "final",
            name: "Final score",
            layers: final_score,
            fields: vec![field("Label", "FULL TIME"), field("Home", "HOME"), field("Home score", "0"), field("Away score", "0"), field("Away", "AWAY")],
        },
        Made { id: "stats", name: "Player stats", layers: stats, fields: vec![field("Player", "Player Name"), field("Goals", "0"), field("Assists", "0"), field("Minutes", "90")] },
        Made { id: "next", name: "Up next", layers: k.screen("{Title}", "{When}"), fields: vec![field("Title", "Up next: Home v Away"), field("When", "Kick-off at 3 pm")] },
    ];
    let plan: Vec<Planned> = vec![
        ("next", "Up next", 1, None, &[]),
        ("scorebug", "Scorebug", 3, None, &[("Home", "LIONS"), ("Away", "HAWKS")]),
        ("player", "Player strap", 2, Some(6.0), &[]),
        ("goal", "Goal", 4, Some(4.0), &[]),
        ("stats", "Player stats", 1, None, &[]),
        ("final", "Final score", 1, None, &[("Home", "LIONS"), ("Away", "HAWKS"), ("Home score", "2"), ("Away score", "1")]),
    ];
    (made, plan)
}

fn esports_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let versus = vec![
        k.backdrop(),
        layer("Left", k.text("{Team 1}", k.title(100.0, t.text, Align::Right)), k.f(120.0, 430.0, 700.0, 160.0), anim(Motion::SlideLeft, 0.6, 0.2), fade(0.3)),
        layer("Vs", k.text("VS", k.title(90.0, t.accent, Align::Center)), k.f(860.0, 430.0, 200.0, 160.0), anim(Motion::Scale, 0.4, 0.6), fade(0.3)),
        layer("Right", k.text("{Team 2}", k.title(100.0, t.text, Align::Left)), k.f(1100.0, 430.0, 700.0, 160.0), anim(Motion::SlideRight, 0.6, 0.2), fade(0.3)),
        layer("Event", k.text("{Event}", k.style(40.0, 500, t.soft, Align::Center)), k.f(160.0, 650.0, 1600.0, 70.0), anim(Motion::Fade, 0.5, 0.8), fade(0.3)),
    ];
    let side = |name: &str, x: f32, align: Align| {
        vec![
            layer(&format!("{name} box"), k.shape(t.panel, 0.0), k.f(x, 0.0, 380.0, 70.0), anim(Motion::SlideUp, 0.4, 0.0), anim(Motion::SlideUp, 0.4, 0.0)),
            layer(name, k.text(&format!("{{{name}}}"), k.style(34.0, 800, t.text, align)), k.f(x + 20.0, 0.0, 340.0, 70.0), anim(Motion::SlideUp, 0.4, 0.0), anim(Motion::SlideUp, 0.4, 0.0)),
        ]
    };
    let mut bug = Vec::new();
    bug.extend(side("Team 1", 420.0, Align::Left));
    bug.push(layer("Score box", k.shape(t.accent, 0.0), k.f(800.0, 0.0, 320.0, 70.0), anim(Motion::SlideUp, 0.4, 0.0), anim(Motion::SlideUp, 0.4, 0.0)));
    bug.push(layer("Score", k.text("{Score 1}  :  {Score 2}", k.style(40.0, 900, t.on_accent, Align::Center)), k.f(800.0, 0.0, 320.0, 70.0), anim(Motion::SlideUp, 0.4, 0.0), anim(Motion::SlideUp, 0.4, 0.0)));
    bug.extend(side("Team 2", 1120.0, Align::Right));
    bug.push(layer("Map box", k.shape(t.panel, 0.0), k.f(800.0, 70.0, 320.0, 36.0), anim(Motion::SlideUp, 0.4, 0.1), anim(Motion::SlideUp, 0.4, 0.0)));
    bug.push(layer("Map", k.text("{Map}", k.style(22.0, 600, t.soft, Align::Center)), k.f(800.0, 70.0, 320.0, 36.0), anim(Motion::SlideUp, 0.4, 0.1), anim(Motion::SlideUp, 0.4, 0.0)));
    let made = vec![
        Made { id: "versus", name: "Versus", layers: versus, fields: vec![field("Team 1", "TEAM ONE"), field("Team 2", "TEAM TWO"), field("Event", "Grand final, best of three")] },
        Made { id: "scorebug", name: "Match bar", layers: bug, fields: vec![field("Team 1", "TEAM ONE"), field("Score 1", "0"), field("Score 2", "0"), field("Team 2", "TEAM TWO"), field("Map", "Map 1")] },
        Made { id: "caster", name: "Caster strap", layers: k.strap(120.0, 820.0, 820.0, "{Name}", "{Role}"), fields: vec![field("Name", "Caster Name"), field("Role", "Play by play")] },
        Made {
            id: "player",
            name: "Player cam tag",
            layers: vec![
                layer("Tag", k.shape(t.accent, k.r(0.5)), k.f(60.0, 920.0, 360.0, 54.0), anim(Motion::WipeRight, 0.4, 0.0), fade(0.2)),
                layer("Name", k.text("{Player}", k.style(30.0, 800, t.on_accent, Align::Center)), k.f(60.0, 920.0, 360.0, 54.0), anim(Motion::Fade, 0.3, 0.2), fade(0.2)),
            ],
            fields: vec![field("Player", "PlayerOne")],
        },
        Made { id: "break", name: "Break", layers: k.countdown_screen("{Title}", 600.0), fields: vec![field("Title", "Back after the break")] },
        Made { id: "winner", name: "Winner", layers: k.screen("{Team} win", "{Detail}"), fields: vec![field("Team", "TEAM ONE"), field("Detail", "2 maps to 1")] },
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

fn podcast_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let mut title = k.screen("{Show}", "Episode {Number}: {Episode}");
    title.insert(1, layer("Badge", k.shape(t.accent, k.r(1.0)), k.f(810.0, 230.0, 300.0, 56.0), anim(Motion::Scale, 0.4, 0.1), fade(0.3)));
    title.insert(2, layer("Badge text", k.text("PODCAST", k.style(28.0, 800, t.on_accent, Align::Center)), k.f(810.0, 230.0, 300.0, 56.0), anim(Motion::Fade, 0.3, 0.3), fade(0.3)));
    let made = vec![
        Made { id: "title", name: "Episode title", layers: title, fields: vec![field("Show", "The Show"), field("Number", "1"), field("Episode", "Episode title")] },
        Made { id: "guest-left", name: "Guest, left", layers: k.strap(80.0, 860.0, 760.0, "{Name}", "{About}"), fields: vec![field("Name", "Guest Name"), field("About", "What they do")] },
        Made { id: "guest-right", name: "Guest, right", layers: k.strap(1080.0, 860.0, 760.0, "{Name}", "{About}"), fields: vec![field("Name", "Host Name"), field("About", "Host")] },
        Made {
            id: "chapter",
            name: "Chapter",
            layers: vec![
                layer("Box", k.shape(t.panel, k.r(1.0)), k.f(60.0, 60.0, 640.0, 100.0), anim(Motion::SlideLeft, 0.5, 0.0), anim(Motion::SlideLeft, 0.4, 0.0)),
                layer("Number", k.text("{Chapter}", k.style(56.0, 900, t.accent, Align::Center)), k.f(60.0, 60.0, 120.0, 100.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
                layer("Title", k.text("{Title}", k.style(36.0, 700, t.text, Align::Left)), k.f(190.0, 60.0, 490.0, 100.0), anim(Motion::Fade, 0.3, 0.4), fade(0.2)),
            ],
            fields: vec![field("Chapter", "01"), field("Title", "Chapter title")],
        },
        Made {
            id: "subscribe",
            name: "Subscribe",
            layers: vec![
                layer("Card", k.shape(t.panel, k.r(1.5)), k.f(1420.0, 60.0, 440.0, 120.0), anim(Motion::SlideRight, 0.5, 0.0), anim(Motion::SlideRight, 0.4, 0.0)),
                layer("Ask", k.text("{Ask}", k.style(34.0, 800, t.highlight, Align::Center)), k.f(1420.0, 68.0, 440.0, 56.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
                layer("Where", k.text("{Where}", k.style(26.0, 500, t.soft, Align::Center)), k.f(1420.0, 120.0, 440.0, 46.0), anim(Motion::Fade, 0.3, 0.4), fade(0.2)),
            ],
            fields: vec![field("Ask", "Subscribe"), field("Where", "Wherever you listen")],
        },
        Made { id: "on-air", name: "On air", layers: k.bug(1700.0, 990.0, 160.0, "ON AIR", t.highlight), fields: Vec::new() },
        Made { id: "end", name: "End card", layers: k.screen("{Title}", "{Next}"), fields: vec![field("Title", "Thanks for listening"), field("Next", "New episodes every week")] },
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

fn conference_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let mut agenda = vec![k.backdrop(), layer("Title", k.text("{Title}", k.title(80.0, t.text, Align::Left)), k.f(200.0, 150.0, 1500.0, 120.0), anim(Motion::SlideDown, 0.6, 0.2), fade(0.3))];
    agenda.push(k.line(200.0, 290.0, 260.0));
    agenda.push(layer("Times", k.text("{Times}", k.style(44.0, 700, t.highlight, Align::Left)), k.f(200.0, 340.0, 260.0, 600.0), anim(Motion::Fade, 0.5, 0.5), fade(0.3)));
    agenda.push(layer("Sessions", k.text("{Sessions}", k.style(44.0, 500, t.text, Align::Left)), k.f(480.0, 340.0, 1240.0, 600.0), anim(Motion::Fade, 0.5, 0.6), fade(0.3)));
    for l in agenda.iter_mut().skip(3) {
        if let LayerKind::Text { style, .. } = &mut l.kind {
            style.valign = VAlign::Top;
        }
    }
    let made = vec![
        Made { id: "session", name: "Session title", layers: k.screen("{Session}", "{Speaker}"), fields: vec![field("Session", "Session title"), field("Speaker", "Speaker Name, Company")] },
        Made { id: "speaker", name: "Speaker strap", layers: k.strap(120.0, 820.0, 900.0, "{Name}", "{Role}"), fields: vec![field("Name", "Speaker Name"), field("Role", "Role, Company")] },
        Made {
            id: "agenda",
            name: "Agenda",
            layers: agenda,
            fields: vec![field("Title", "Today"), field("Times", "09:00\n10:30\n12:00\n13:30\n15:00"), field("Sessions", "Welcome\nKeynote\nLunch\nWorkshops\nPanel and close")],
        },
        Made {
            id: "qa",
            name: "Questions",
            layers: vec![
                layer("Card", k.shape(t.panel, k.r(1.2)), k.f(1340.0, 820.0, 520.0, 160.0), anim(Motion::SlideRight, 0.5, 0.0), anim(Motion::SlideRight, 0.4, 0.0)),
                layer("Ask", k.text("{Ask}", k.style(36.0, 800, t.text, Align::Center)), k.f(1340.0, 830.0, 520.0, 70.0), anim(Motion::Fade, 0.3, 0.3), fade(0.2)),
                layer("How", k.text("{How}", k.style(30.0, 600, t.highlight, Align::Center)), k.f(1340.0, 900.0, 520.0, 60.0), anim(Motion::Fade, 0.3, 0.4), fade(0.2)),
            ],
            fields: vec![field("Ask", "Questions?"), field("How", "event.example/ask")],
        },
        Made { id: "break", name: "Break", layers: k.countdown_screen("{Title}", 900.0), fields: vec![field("Title", "Back in")] },
        Made { id: "thanks", name: "Thanks", layers: k.screen("{Title}", "{Who}"), fields: vec![field("Title", "Thank you to our sponsors"), field("Who", "Sponsor One, Sponsor Two, Sponsor Three")] },
        Made { id: "wifi", name: "Wi-Fi", layers: k.bug(60.0, 990.0, 520.0, "Wi-Fi: {Network}   Password: {Password}", t.text), fields: vec![field("Network", "Event"), field("Password", "welcome")] },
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

fn worship_set(k: &Kit) -> (Vec<Made>, Vec<Planned>) {
    let t = k.t;
    let made = vec![
        Made { id: "welcome", name: "Welcome", layers: k.screen("{Title}", "{Subtitle}"), fields: vec![field("Title", "Welcome"), field("Subtitle", "We're glad you're here")] },
        Made {
            id: "lyrics",
            name: "Lyrics",
            layers: vec![
                layer("Band", k.shape(Color { a: 0x99, ..t.panel }, 0.0), k.f(0.0, 780.0, 1920.0, 240.0), fade(0.4), fade(0.4)),
                layer("Lines", k.text("{Lines}", k.title(56.0, t.text, Align::Center)), k.f(120.0, 790.0, 1680.0, 220.0), fade(0.3), fade(0.3)),
            ],
            fields: vec![field("Lines", "First line of the verse\nSecond line of the verse")],
        },
        Made {
            id: "scripture",
            name: "Scripture",
            layers: vec![
                k.backdrop(),
                layer("Verse", k.text("{Verse}", k.style(58.0, 500, t.text, Align::Center)), k.f(240.0, 280.0, 1440.0, 400.0), anim(Motion::Fade, 0.6, 0.3), fade(0.4)),
                k.line(810.0, 720.0, 300.0),
                layer("Reference", k.text("{Reference}", k.style(42.0, 700, t.highlight, Align::Center)), k.f(240.0, 760.0, 1440.0, 70.0), anim(Motion::Fade, 0.5, 0.7), fade(0.3)),
            ],
            fields: vec![field("Verse", "The words of the passage, as read today."), field("Reference", "Book 1:1")],
        },
        Made { id: "speaker", name: "Speaker strap", layers: k.strap(120.0, 820.0, 820.0, "{Name}", "{Role}"), fields: vec![field("Name", "Speaker Name"), field("Role", "Message")] },
        Made { id: "notices", name: "Notices ticker", layers: k.ticker(Some("{Label}")), fields: vec![field("Label", "THIS WEEK"), field("Items", "Coffee after the service\nYouth group, Friday 7 pm\nVolunteers welcome")] },
        Made { id: "countdown", name: "Countdown", layers: k.countdown_screen("{Title}", 600.0), fields: vec![field("Title", "The service begins in")] },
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
