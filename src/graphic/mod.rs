//! A graphics project: templates (layers of text, shapes, images, tickers
//! and clocks, each animated in and out), the rundown of items to play
//! (a template and the values of its fields), and the data feeds fields can
//! read from.
//!
//! Text can hold placeholders: `{Name}` is the item's value for its
//! template's field `Name`; `{Scores:B2}` is cell B2 of the data feed
//! `Scores` (a CSV or spreadsheet), `{Match:/home/score}` the value at a
//! JSON pointer in a JSON feed. Positions and sizes are in pixels of the
//! project's canvas, from its top left.
//!
//! Nothing here draws, plays or reads files: see `render`, `playout` and
//! `data`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub mod presets;
pub mod samples;
pub mod theme;
pub mod text;

/// Canvas sizes a project can be made at.
pub const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (3840, 2160)];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub width: u32,
    pub height: u32,
    pub templates: Vec<Template>,
    /// In play order.
    pub rundown: Vec<Item>,
    pub feeds: Vec<Feed>,
}

impl Default for Project {
    fn default() -> Self {
        Project { width: 1920, height: 1080, templates: Vec::new(), rundown: Vec::new(), feeds: Vec::new() }
    }
}

/// A graphic to fill in and play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    /// Unique in the project, kept for good: items refer to it.
    pub id: String,
    pub name: String,
    /// Bottom first.
    pub layers: Vec<Layer>,
    /// What an item fills in, in the order the playout shows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldDef>,
}

/// A field a template's text can show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    #[serde(flatten)]
    pub kind: LayerKind,
    pub frame: Frame,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f32,
    #[serde(default, rename = "in", skip_serializing_if = "Animation::is_cut")]
    pub animate_in: Animation,
    #[serde(default, rename = "out", skip_serializing_if = "Animation::is_cut")]
    pub animate_out: Animation,
}

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// A layer's box on the canvas, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerKind {
    /// Text, with placeholders, wrapped to the frame's width.
    Text { text: String, style: TextStyle },
    /// A rectangle, rounded by `radius`, filled and optionally outlined.
    Shape {
        fill: Paint,
        #[serde(default, skip_serializing_if = "is_zero")]
        radius: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke: Option<Stroke>,
    },
    /// A picture file (PNG, JPEG, WebP, GIF's first frame), fitted to the frame.
    Image {
        path: PathBuf,
        #[serde(default)]
        fit: Fit,
    },
    /// Items scrolling right to left through the frame, one after another,
    /// repeating.
    Ticker {
        /// Where the items come from.
        items: TickerItems,
        style: TextStyle,
        /// Pixels a second.
        #[serde(default = "ticker_speed")]
        speed: f32,
        /// Drawn between items.
        #[serde(default = "ticker_separator")]
        separator: String,
    },
    /// The time of day, or a timer counting down or up.
    Clock { clock: Clock, style: TextStyle },
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn ticker_speed() -> f32 {
    120.0
}

fn ticker_separator() -> String {
    "   •   ".into()
}

/// Where a ticker's items come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TickerItems {
    /// One item per line, with placeholders.
    Lines(String),
    /// Every value of a feed's column (`Headlines:A`, from row 1, or a
    /// header row's name `Headlines:Title`) or array (`News:/items`, each
    /// item a string, or `News:/items/*/title`).
    Feed(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clock {
    /// The time of day, as `format` writes it (`HH:mm`, `HH:mm:ss`,
    /// `h:mm a`).
    TimeOfDay { format: String },
    /// Down from `seconds` to 0, then holding 0, started when it is taken.
    Countdown { seconds: f64, format: String },
    /// Up from 0, from when it is taken.
    CountUp { format: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    /// A font family on this computer; empty for the system's sans serif.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub font: String,
    /// Pixels.
    pub size: f32,
    /// 100 (thin) to 900 (black); 400 regular, 700 bold.
    #[serde(default = "regular")]
    pub weight: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    pub color: Color,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: VAlign,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
}

fn regular() -> u16 {
    400
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle { font: String::new(), size: 48.0, weight: 400, italic: false, color: Color::WHITE, align: Align::Left, valign: VAlign::Middle, shadow: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VAlign {
    Top,
    #[default]
    Middle,
    Bottom,
}

/// A drop shadow behind text.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub color: Color,
    pub dx: f32,
    pub dy: f32,
    /// Blur radius in pixels; 0 is a hard shadow.
    #[serde(default)]
    pub blur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paint {
    Solid(Color),
    /// From `from` to `to`, along `angle` degrees (0 left to right, 90 top
    /// to bottom).
    Gradient { from: Color, to: Color, angle: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub color: Color,
    pub width: f32,
}

/// How a picture fills its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// All of it, as large as fits, keeping its shape.
    #[default]
    Contain,
    /// The whole frame, keeping its shape, cut at the edges.
    Cover,
    /// The whole frame, stretched.
    Stretch,
}

/// Straight (not premultiplied) RGBA, written as `#RRGGBB` or `#RRGGBBAA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Color = Color { r: 255, g: 255, b: 255, a: 255 };
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0, a: 255 };

    pub fn hex(self) -> String {
        if self.a == 255 { format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b) } else { format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a) }
    }

    pub fn parse(text: &str) -> Option<Color> {
        let t = text.trim().trim_start_matches('#');
        let byte = |i: usize| u8::from_str_radix(t.get(i..i + 2)?, 16).ok();
        match t.len() {
            6 => Some(Color { r: byte(0)?, g: byte(2)?, b: byte(4)?, a: 255 }),
            8 => Some(Color { r: byte(0)?, g: byte(2)?, b: byte(4)?, a: byte(6)? }),
            _ => None,
        }
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Color::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("not a color: {text} (#RRGGBB or #RRGGBBAA)")))
    }
}

/// How a layer comes in or goes out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Animation {
    pub kind: Motion,
    /// Seconds.
    #[serde(default)]
    pub duration: f64,
    /// Seconds after the take before it starts, to stagger layers.
    #[serde(default, skip_serializing_if = "is_zero64")]
    pub delay: f64,
    #[serde(default)]
    pub easing: Easing,
}

fn is_zero64(v: &f64) -> bool {
    *v == 0.0
}

impl Animation {
    pub fn is_cut(&self) -> bool {
        self.kind == Motion::Cut && self.delay == 0.0
    }

    /// Seconds from the take until it is done.
    pub fn length(&self) -> f64 {
        self.delay.max(0.0) + if self.kind == Motion::Cut { 0.0 } else { self.duration.max(0.0) }
    }

    /// How far through it is `t` seconds after the take, eased: 0 before it
    /// starts, 1 once done.
    pub fn progress(&self, t: f64) -> f32 {
        let t = t - self.delay.max(0.0);
        if t < 0.0 {
            return 0.0;
        }
        if self.kind == Motion::Cut || self.duration <= 0.0 {
            return 1.0;
        }
        self.easing.apply((t / self.duration).clamp(0.0, 1.0) as f32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Cut,
    Fade,
    /// Moving in from (or out to) the left edge of the canvas; likewise.
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    /// Revealed from left to right (or hidden right to left); likewise.
    WipeRight,
    WipeLeft,
    WipeDown,
    WipeUp,
    /// Growing from (or shrinking to) nothing at its centre.
    Scale,
}

impl Motion {
    pub const ALL: [Motion; 11] = [
        Motion::Cut,
        Motion::Fade,
        Motion::SlideLeft,
        Motion::SlideRight,
        Motion::SlideUp,
        Motion::SlideDown,
        Motion::WipeRight,
        Motion::WipeLeft,
        Motion::WipeDown,
        Motion::WipeUp,
        Motion::Scale,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Motion::Cut => "Cut",
            Motion::Fade => "Fade",
            Motion::SlideLeft => "Slide from left",
            Motion::SlideRight => "Slide from right",
            Motion::SlideUp => "Slide from top",
            Motion::SlideDown => "Slide from bottom",
            Motion::WipeRight => "Wipe right",
            Motion::WipeLeft => "Wipe left",
            Motion::WipeDown => "Wipe down",
            Motion::WipeUp => "Wipe up",
            Motion::Scale => "Scale",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    Linear,
    #[default]
    EaseOut,
    EaseIn,
    EaseInOut,
}

impl Easing {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::EaseOut => 1.0 - (1.0 - t).powi(3),
            Easing::EaseIn => t * t * t,
            Easing::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

/// A rundown item: a template, filled in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Unique in the project, kept for good: remotes can take it by id.
    pub id: u32,
    pub name: String,
    pub template: String,
    /// Field name: its value, with placeholders.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
    /// The playout layer it goes on (1 at the bottom): taking an item
    /// replaces the one on its layer, and other layers stay.
    #[serde(default = "first_layer")]
    pub layer: u32,
    /// Seconds after it is fully in that it goes out by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<f64>,
}

fn first_layer() -> u32 {
    1
}

/// A data source fields can read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feed {
    /// What placeholders call it: `{Scores:B2}`.
    pub name: String,
    /// A CSV, JSON, XLSX or ODS file, watched for changes.
    pub path: PathBuf,
    /// For a spreadsheet: the sheet; empty for the first.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sheet: String,
}

impl Project {
    pub fn template(&self, id: &str) -> Option<&Template> {
        self.templates.iter().find(|t| t.id == id)
    }

    pub fn item(&self, id: u32) -> Option<&Item> {
        self.rundown.iter().find(|i| i.id == id)
    }

    /// An id for a new item.
    pub fn next_item_id(&self) -> u32 {
        self.rundown.iter().map(|i| i.id).max().map_or(1, |m| m + 1)
    }

    /// An id for a new template.
    pub fn next_template_id(&self) -> String {
        (1..).map(|n| format!("t{n}")).find(|id| self.template(id).is_none()).expect("a free id")
    }

    /// A new item filling in `template` with its fields' defaults.
    pub fn item_for(&self, template: &Template) -> Item {
        Item {
            id: self.next_item_id(),
            name: template.name.clone(),
            template: template.id.clone(),
            fields: template.fields.iter().map(|f| (f.name.clone(), f.default.clone())).collect(),
            layer: 1,
            hold: None,
        }
    }
}

impl Template {
    /// How long its layers take to come in, and to go out.
    pub fn in_length(&self) -> f64 {
        self.layers.iter().map(|l| l.animate_in.length()).fold(0.0, f64::max)
    }

    pub fn out_length(&self) -> f64 {
        self.layers.iter().map(|l| l.animate_out.length()).fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_written_as_hex() {
        assert_eq!(Color::parse("#ff8000"), Some(Color { r: 255, g: 128, b: 0, a: 255 }));
        assert_eq!(Color::parse("00000080").map(|c| c.a), Some(128));
        assert_eq!(Color::parse("#fff"), None);
        assert_eq!(Color { r: 1, g: 2, b: 3, a: 4 }.hex(), "#01020304");
        assert_eq!(Color::WHITE.hex(), "#FFFFFF");
    }

    #[test]
    fn animations_run_after_their_delay_eased() {
        let a = Animation { kind: Motion::Fade, duration: 1.0, delay: 0.5, easing: Easing::Linear };
        assert_eq!((a.progress(0.25), a.progress(1.0), a.progress(2.0)), (0.0, 0.5, 1.0));
        assert_eq!(a.length(), 1.5);
        let cut = Animation::default();
        assert_eq!((cut.progress(0.0), cut.length()), (1.0, 0.0));
        assert!(Easing::EaseOut.apply(0.5) > 0.5 && Easing::EaseIn.apply(0.5) < 0.5);
        assert!((Easing::EaseInOut.apply(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_project_round_trips_through_json() {
        let mut p = Project::default();
        p.templates.push(Template {
            id: "t1".into(),
            name: "Lower third".into(),
            layers: vec![
                Layer {
                    name: "Bar".into(),
                    kind: LayerKind::Shape { fill: Paint::Gradient { from: Color::BLACK, to: Color { a: 0, ..Color::BLACK }, angle: 0.0 }, radius: 8.0, stroke: None },
                    frame: Frame { x: 100.0, y: 860.0, w: 900.0, h: 120.0 },
                    opacity: 1.0,
                    animate_in: Animation { kind: Motion::SlideLeft, duration: 0.5, delay: 0.0, easing: Easing::EaseOut },
                    animate_out: Animation { kind: Motion::Fade, duration: 0.3, delay: 0.0, easing: Easing::Linear },
                },
                Layer {
                    name: "Name".into(),
                    kind: LayerKind::Text { text: "{Name}".into(), style: TextStyle::default() },
                    frame: Frame { x: 130.0, y: 870.0, w: 840.0, h: 60.0 },
                    opacity: 1.0,
                    animate_in: Animation::default(),
                    animate_out: Animation::default(),
                },
            ],
            fields: vec![FieldDef { name: "Name".into(), default: "Name".into() }],
        });
        let item = p.item_for(&p.templates[0]);
        p.rundown.push(item);
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.contains(r##""fill":{"gradient":{"from":"#000000","to":"#00000000","angle":0.0}}"##), "{text}");
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap(), p);
        assert_eq!((p.templates[0].in_length(), p.templates[0].out_length()), (0.5, 0.3));
        assert_eq!(p.rundown[0].fields["Name"], "Name");
    }
}
