//! Templates to start from: a lower third, a full-screen title, a ticker,
//! a clock and a scoreboard, laid out for the canvas they are made on.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Blank,
    LowerThird,
    Title,
    Ticker,
    Clock,
    Scoreboard,
}

impl Preset {
    pub const ALL: [Preset; 6] = [Preset::LowerThird, Preset::Title, Preset::Ticker, Preset::Clock, Preset::Scoreboard, Preset::Blank];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Blank => "Blank",
            Preset::LowerThird => "Lower third",
            Preset::Title => "Title",
            Preset::Ticker => "Ticker",
            Preset::Clock => "Clock",
            Preset::Scoreboard => "Scoreboard",
        }
    }
}

fn slide(kind: Motion, duration: f64, delay: f64) -> Animation {
    Animation { kind, duration, delay, easing: Easing::EaseOut }
}

fn fade(duration: f64) -> Animation {
    Animation { kind: Motion::Fade, duration, delay: 0.0, easing: Easing::Linear }
}

fn layer(name: &str, kind: LayerKind, frame: Frame, animate_in: Animation, animate_out: Animation) -> Layer {
    Layer { name: name.into(), kind, frame, opacity: 1.0, animate_in, animate_out, animate_on: Default::default(), hidden: false, locked: false, other: Default::default() }
}

fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
    TextStyle { size, weight, fill: Paint::Solid(color), align, ..TextStyle::default() }
}

const BAR: Color = Color { r: 0x14, g: 0x1a, b: 0x26, a: 0xe6 };
const ACCENT: Color = Color { r: 0x2f, g: 0x7d, b: 0xf6, a: 0xff };
const SOFT: Color = Color { r: 0xd6, g: 0xdd, b: 0xe8, a: 0xff };

/// A new template from `preset`, called `id`, for a `width` by `height`
/// canvas. Positions scale with the canvas (laid out for 1920x1080).
pub fn template(preset: Preset, id: String, width: u32, height: u32) -> Template {
    let k = width as f32 / 1920.0;
    let ky = height as f32 / 1080.0;
    let f = |x: f32, y: f32, w: f32, h: f32| Frame { x: x * k, y: y * ky, w: w * k, h: h * ky };
    let s = |size: f32| size * ky;
    let field = |name: &str, default: &str| FieldDef { name: name.into(), default: default.into(), other: Default::default() };
    let (layers, fields) = match preset {
        Preset::Blank => (Vec::new(), Vec::new()),
        Preset::LowerThird => (
            vec![
                layer("Bar", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(BAR), radius: 6.0 * ky, stroke: None, shadow: None }, f(120.0, 820.0, 900.0, 150.0), slide(Motion::WipeRight, 0.5, 0.0), fade(0.3)),
                layer("Accent", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(ACCENT), radius: 0.0, stroke: None, shadow: None }, f(120.0, 820.0, 12.0, 150.0), slide(Motion::WipeDown, 0.3, 0.0), fade(0.3)),
                layer("Name", LayerKind::Text { text: "{Name}".into(), style: style(s(54.0), 700, Color::WHITE, Align::Left) }, f(160.0, 832.0, 840.0, 70.0), slide(Motion::Fade, 0.4, 0.3), fade(0.2)),
                layer("Title", LayerKind::Text { text: "{Title}".into(), style: style(s(34.0), 400, SOFT, Align::Left) }, f(160.0, 900.0, 840.0, 56.0), slide(Motion::Fade, 0.4, 0.45), fade(0.2)),
            ],
            vec![field("Name", "Name"), field("Title", "Title")],
        ),
        Preset::Title => (
            vec![
                layer(
                    "Backdrop",
                    LayerKind::Shape { form: Form::Rectangle, fill: Paint::Gradient { from: Color { r: 0x0b, g: 0x12, b: 0x20, a: 0xff }, to: Color { r: 0x1d, g: 0x3a, b: 0x6e, a: 0xff }, angle: 90.0 }, radius: 0.0, stroke: None, shadow: None },
                    f(0.0, 0.0, 1920.0, 1080.0),
                    fade(0.5),
                    fade(0.5),
                ),
                layer("Title", LayerKind::Text { text: "{Title}".into(), style: style(s(110.0), 800, Color::WHITE, Align::Center) }, f(160.0, 380.0, 1600.0, 180.0), slide(Motion::Scale, 0.6, 0.2), fade(0.3)),
                layer("Subtitle", LayerKind::Text { text: "{Subtitle}".into(), style: style(s(48.0), 400, SOFT, Align::Center) }, f(160.0, 580.0, 1600.0, 80.0), slide(Motion::Fade, 0.5, 0.5), fade(0.3)),
            ],
            vec![field("Title", "Title"), field("Subtitle", "Subtitle")],
        ),
        Preset::Ticker => (
            vec![
                layer("Band", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(BAR), radius: 0.0, stroke: None, shadow: None }, f(0.0, 1000.0, 1920.0, 80.0), slide(Motion::SlideDown, 0.4, 0.0), slide(Motion::SlideDown, 0.4, 0.0)),
                layer(
                    "Label",
                    LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(ACCENT), radius: 0.0, stroke: None, shadow: None },
                    f(0.0, 1000.0, 220.0, 80.0),
                    slide(Motion::SlideDown, 0.4, 0.0),
                    slide(Motion::SlideDown, 0.4, 0.0),
                ),
                layer("Label text", LayerKind::Text { text: "{Label}".into(), style: style(s(34.0), 700, Color::WHITE, Align::Center) }, f(0.0, 1000.0, 220.0, 80.0), slide(Motion::SlideDown, 0.4, 0.0), slide(Motion::SlideDown, 0.4, 0.0)),
                layer(
                    "Items",
                    LayerKind::Ticker { items: TickerItems::Lines("{Items}".into()), style: style(s(36.0), 400, Color::WHITE, Align::Left), speed: 140.0 * k, separator: "   •   ".into() },
                    f(240.0, 1000.0, 1680.0, 80.0),
                    slide(Motion::SlideDown, 0.4, 0.0),
                    slide(Motion::SlideDown, 0.4, 0.0),
                ),
            ],
            vec![field("Label", "NEWS"), field("Items", "First headline\nSecond headline")],
        ),
        Preset::Clock => (
            vec![
                layer("Box", LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(BAR), radius: 8.0 * ky, stroke: None, shadow: None }, f(1620.0, 60.0, 240.0, 90.0), fade(0.3), fade(0.3)),
                layer(
                    "Time",
                    LayerKind::Clock { clock: Clock::TimeOfDay { format: "HH:mm:ss".into() }, style: style(s(48.0), 600, Color::WHITE, Align::Center) },
                    f(1620.0, 60.0, 240.0, 90.0),
                    fade(0.3),
                    fade(0.3),
                ),
            ],
            Vec::new(),
        ),
        Preset::Scoreboard => {
            let cell = |name: &str, text: &str, x: f32, w: f32, fill: Color, weight: u16| {
                [
                    layer(&format!("{name} box"), LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(fill), radius: 0.0, stroke: None, shadow: None }, f(x, 60.0, w, 70.0), slide(Motion::WipeRight, 0.4, 0.0), fade(0.3)),
                    layer(name, LayerKind::Text { text: text.into(), style: style(s(38.0), weight, Color::WHITE, Align::Center) }, f(x, 60.0, w, 70.0), slide(Motion::Fade, 0.3, 0.3), fade(0.2)),
                ]
            };
            let mut layers = Vec::new();
            layers.extend(cell("Home", "{Home}", 60.0, 200.0, BAR, 600));
            layers.extend(cell("Home score", "{Home score}", 260.0, 90.0, ACCENT, 800));
            layers.extend(cell("Away score", "{Away score}", 350.0, 90.0, ACCENT, 800));
            layers.extend(cell("Away", "{Away}", 440.0, 200.0, BAR, 600));
            layers.extend(cell("Period", "{Period}", 640.0, 120.0, Color { r: 0x2a, g: 0x31, b: 0x3e, a: 0xff }, 400));
            (layers, vec![field("Home", "HOME"), field("Home score", "0"), field("Away score", "0"), field("Away", "AWAY"), field("Period", "1st")])
        }
    };
    let mut layers = layers;
    size_to_text(&mut layers);
    Template { id, name: preset.label().into(), layers, fields, other: Default::default() }
}

/// Text and clocks in ready-made templates take the box their text needs,
/// pinned where it was laid out: a box with room for one line is as wide
/// as its text; one laid out for several lines (a quote, an agenda) wraps
/// to its width and is as high as its lines.
pub(crate) fn size_to_text(layers: &mut [Layer]) {
    for l in layers {
        let (style, lines) = match &mut l.kind {
            LayerKind::Text { text, style } => (style, text.contains('\n')),
            LayerKind::Clock { style, .. } => (style, false),
            _ => continue,
        };
        let one_line = style.size * 1.2;
        style.sizing = if lines || l.frame.h >= one_line * 1.8 { Sizing::AutoHeight } else { Sizing::AutoWidth };
    }
}

/// A new layer of `kind` for the template being designed, in the middle of
/// a `width` by `height` canvas.
pub fn new_layer(kind: &str, width: u32, height: u32) -> Layer {
    let (w, h) = (width as f32, height as f32);
    let frame = Frame { x: w * 0.25, y: h * 0.4, w: w * 0.5, h: h * 0.12 };
    let text = |_: &str| TextStyle { size: h * 0.05, align: Align::Center, ..TextStyle::default() };
    let shape = |form: Form| LayerKind::Shape { form, fill: Paint::Solid(BAR), radius: 0.0, stroke: None, shadow: None };
    let mut frame = frame;
    let (name, kind) = match kind {
        "shape" | "rectangle" => ("Rectangle", shape(Form::Rectangle)),
        "ellipse" => {
            frame = Frame { x: w * 0.4, y: h * 0.35, w: h * 0.3, h: h * 0.3 };
            ("Ellipse", shape(Form::Ellipse))
        }
        "polygon" => {
            frame = Frame { x: w * 0.4, y: h * 0.35, w: h * 0.3, h: h * 0.26 };
            ("Polygon", shape(Form::Polygon { sides: 3 }))
        }
        "star" => {
            frame = Frame { x: w * 0.4, y: h * 0.35, w: h * 0.3, h: h * 0.29 };
            ("Star", shape(Form::Star { points: 5, inner: 0.45 }))
        }
        "parallelogram" => ("Parallelogram", shape(Form::Parallelogram { slant: h * 0.04 })),
        "line" => {
            frame = Frame { x: w * 0.3, y: h * 0.5, w: w * 0.4, h: 1.0 };
            ("Line", LayerKind::Shape { form: Form::Line { flip: false }, fill: Paint::Solid(Color::WHITE), radius: 0.0, stroke: Some(Stroke { paint: Paint::Solid(Color::WHITE), width: (h / 270.0).max(1.0).round() }), shadow: None })
        }
        "image" => {
            // Square, in the middle, until a picture is chosen.
            let side = (h * 0.3).round();
            frame = Frame { x: ((w - side) / 2.0).round(), y: ((h - side) / 2.0).round(), w: side, h: side };
            ("Image", LayerKind::Image { path: PathBuf::new(), fit: Fit::Contain })
        }
        "ticker" => ("Ticker", LayerKind::Ticker { items: TickerItems::Lines("First item\nSecond item".into()), style: text("").clone(), speed: 120.0, separator: "   •   ".into() }),
        "clock" => ("Clock", LayerKind::Clock { clock: Clock::TimeOfDay { format: "HH:mm".into() }, style: text("") }),
        _ => ("Text", LayerKind::Text { text: "Text".into(), style: TextStyle { sizing: Sizing::AutoWidth, ..text("") } }),
    };
    Layer { name: name.into(), kind, frame, opacity: 1.0, animate_in: Animation::default(), animate_out: Animation::default(), animate_on: Default::default(), hidden: false, locked: false, other: Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_made_text_is_sized_to_itself() {
        let t = template(Preset::LowerThird, "t1".into(), 1920, 1080);
        let sizing = |name: &str| match &t.layers.iter().find(|l| l.name == name).unwrap().kind {
            LayerKind::Text { style, .. } => style.sizing,
            _ => Sizing::Fixed,
        };
        assert_eq!((sizing("Name"), sizing("Title")), (Sizing::AutoWidth, Sizing::AutoWidth));
        let clock = template(Preset::Clock, "t2".into(), 1920, 1080);
        assert!(clock.layers.iter().all(|l| !matches!(&l.kind, LayerKind::Clock { style, .. } if style.sizing != Sizing::AutoWidth)));
    }

    #[test]
    fn new_layers_of_every_kind_fit_the_canvas() {
        for kind in ["text", "rectangle", "ellipse", "line", "polygon", "star", "parallelogram", "image", "ticker", "clock"] {
            let l = new_layer(kind, 1920, 1080);
            assert!(l.frame.w >= 1.0 && l.frame.h >= 1.0 && l.frame.x + l.frame.w <= 1920.0 && l.frame.y + l.frame.h <= 1080.0, "{kind}");
        }
        assert!(matches!(new_layer("line", 1920, 1080).kind, LayerKind::Shape { form: Form::Line { .. }, stroke: Some(_), .. }));
        let image = new_layer("image", 1920, 1080).frame;
        assert_eq!(image, Frame { x: 798.0, y: 378.0, w: 324.0, h: 324.0 }, "square, in the middle");
    }

    #[test]
    fn presets_fit_their_canvas_and_name_their_fields() {
        for p in Preset::ALL {
            let t = template(p, "t1".into(), 1280, 720);
            for l in &t.layers {
                assert!(l.frame.x >= 0.0 && l.frame.x + l.frame.w <= 1280.0 + 0.01 && l.frame.y + l.frame.h <= 720.0 + 0.01, "{p:?} {}", l.name);
            }
            // Every field the text uses is a field of the template.
            for l in &t.layers {
                let text = match &l.kind {
                    LayerKind::Text { text, .. } => text.clone(),
                    LayerKind::Ticker { items: TickerItems::Lines(l), .. } => l.clone(),
                    _ => continue,
                };
                for f in text::fields_in(&text) {
                    assert!(t.fields.iter().any(|d| d.name == f), "{p:?}: {f}");
                }
            }
        }
        assert!((template(Preset::LowerThird, "x".into(), 1920, 1080).in_length() - 0.85).abs() < 1e-9);
    }
}
