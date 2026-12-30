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

/// Keys a newer version wrote that this one does not know, kept as they
/// were so that saving does not strip them.
pub type Other = BTreeMap<String, serde_json::Value>;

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
    /// Keys this version does not know, kept.
    #[serde(flatten)]
    pub other: Other,
}

impl Default for Project {
    fn default() -> Self {
        Project { width: 1920, height: 1080, templates: Vec::new(), rundown: Vec::new(), feeds: Vec::new(), other: Other::new() }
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
    /// Keys this version does not know, kept.
    #[serde(flatten)]
    pub other: Other,
}

/// A field a template's text can show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default: String,
    /// Keys this version does not know, kept.
    #[serde(flatten)]
    pub other: Other,
}

// `remote = "Self"` derives the plain (de)serializers as functions, which
// the impls below wrap to keep unknown keys inside the layer's objects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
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
    /// What it does while it is on air, between coming in and going out.
    #[serde(default, rename = "on", skip_serializing_if = "Cycle::is_none")]
    pub animate_on: Cycle,
    /// Not drawn, on the canvas or on air.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Not picked or moved on the canvas.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Keys this version does not know, kept: the layer's own, and those
    /// in its frame, its animations, its style, its paints and the rest of
    /// what it holds.
    #[serde(flatten)]
    pub other: Kept,
}

/// A layer's keys this version does not know. Its own are a map, as in
/// every other part of the project; those inside the objects it holds
/// (`frame`, `in`, `out`, `on`, a text's `style`, a gradient) are found by
/// reading the layer and writing it back, and are what did not come back.
/// That keeps the small value types (`Frame`, `Animation`, `Cycle`,
/// `Paint`) plain and `Copy`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// The layer's own unknown keys.
    pub keys: Other,
    /// Keys inside objects the layer still writes, by the path to them.
    inner: Other,
    /// Objects the layer did not write back as they were read (an
    /// animation that is a cut, or none while on air), whole: written again while it still
    /// does not write them, and their unknown keys kept if it does.
    whole: Other,
}

impl std::ops::Deref for Kept {
    type Target = Other;
    fn deref(&self) -> &Other {
        &self.keys
    }
}

impl std::ops::DerefMut for Kept {
    fn deref_mut(&mut self) -> &mut Other {
        &mut self.keys
    }
}

impl Serialize for Kept {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.keys.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Kept {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Kept { keys: Other::deserialize(d)?, ..Kept::default() })
    }
}

type Object = serde_json::Map<String, serde_json::Value>;

/// The keys in `read` that are not in `written`, and inside objects in
/// both: what reading dropped.
fn dropped(read: &Object, written: &Object) -> Object {
    let mut out = Object::new();
    for (k, v) in read {
        match (v, written.get(k)) {
            (_, None) => {
                out.insert(k.clone(), v.clone());
            }
            (serde_json::Value::Object(r), Some(serde_json::Value::Object(w))) => {
                let inner = dropped(r, w);
                if !inner.is_empty() {
                    out.insert(k.clone(), serde_json::Value::Object(inner));
                }
            }
            _ => {}
        }
    }
    out
}

/// Put `kept` back into `into`: a key it already has stays as written.
fn put_back(into: &mut Object, kept: &Object) {
    for (k, v) in kept {
        match (into.get_mut(k), v) {
            (None, _) => {
                into.insert(k.clone(), v.clone());
            }
            (Some(serde_json::Value::Object(w)), serde_json::Value::Object(r)) => put_back(w, r),
            _ => {}
        }
    }
}

impl<'de> Deserialize<'de> for Layer {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let read = serde_json::Value::deserialize(d)?;
        let mut layer = Layer::deserialize(&read).map_err(D::Error::custom)?;
        let written = Layer::serialize(&layer, serde_json::value::Serializer).map_err(D::Error::custom)?;
        if let (serde_json::Value::Object(read), serde_json::Value::Object(written)) = (&read, &written) {
            // The layer's own unknown keys are in `keys` already, and one it
            // knows but did not write (a default) is not kept: only what is
            // inside its objects.
            for (k, v) in read {
                let serde_json::Value::Object(r) = v else { continue };
                match written.get(k) {
                    Some(serde_json::Value::Object(w)) => {
                        let inner = dropped(r, w);
                        if !inner.is_empty() {
                            layer.other.inner.insert(k.clone(), serde_json::Value::Object(inner));
                        }
                    }
                    None if !layer.other.keys.contains_key(k) => {
                        layer.other.whole.insert(k.clone(), v.clone());
                    }
                    _ => {}
                }
            }
        }
        Ok(layer)
    }
}

impl Serialize for Layer {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.other.inner.is_empty() && self.other.whole.is_empty() {
            return Layer::serialize(self, s);
        }
        use serde::ser::Error;
        let mut written = Layer::serialize(self, serde_json::value::Serializer).map_err(S::Error::custom)?;
        if let serde_json::Value::Object(w) = &mut written {
            // Only inside an object the layer writes: never a new one at
            // its top, where it could be another kind of layer's.
            for (k, v) in &self.other.inner {
                if let (Some(serde_json::Value::Object(into)), serde_json::Value::Object(kept)) = (w.get_mut(k), v) {
                    put_back(into, kept);
                }
            }
            let whole: Object = self.other.whole.clone().into_iter().collect();
            put_back(w, &whole);
        }
        written.serialize(s)
    }
}

fn is_false(b: &bool) -> bool {
    !*b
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
    /// A shape filling the frame (a rectangle rounded by `radius`, an
    /// ellipse, a polygon, a star, a parallelogram) or a line across it,
    /// filled and optionally outlined; a line is drawn with its outline.
    Shape {
        #[serde(default, skip_serializing_if = "Form::is_rectangle")]
        form: Form,
        fill: Paint,
        #[serde(default, skip_serializing_if = "is_zero")]
        radius: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke: Option<Stroke>,
        /// A shadow under it, following its form and corners. With a
        /// fill that is clear, the shadow alone is a soft glow.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shadow: Option<Shadow>,
    },
    /// A picture file (PNG, JPEG, WebP, GIF's first frame, or SVG, drawn at
    /// the size it is shown), fitted to the frame.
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

/// A shape's form, filling its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Rectangle,
    Ellipse,
    /// From the frame's top left to its bottom right; `flip`ped, from its
    /// bottom left to its top right.
    Line {
        #[serde(default, skip_serializing_if = "is_false")]
        flip: bool,
    },
    /// Regular, pointing up, stretched to the frame: 3 sides a triangle.
    Polygon { sides: u32 },
    /// `points` points, pointing up; the inner corners `inner` (0 to 1) of
    /// the way out.
    Star { points: u32, inner: f32 },
    /// Its top edge moved `slant` pixels right of its bottom edge (left
    /// when less than 0), within the frame.
    Parallelogram { slant: f32 },
}

impl Form {
    pub fn is_rectangle(&self) -> bool {
        *self == Form::Rectangle
    }

    pub fn is_line(&self) -> bool {
        matches!(self, Form::Line { .. })
    }

    pub fn label(&self) -> &'static str {
        match self {
            Form::Rectangle => "Rectangle",
            Form::Ellipse => "Ellipse",
            Form::Line { .. } => "Line",
            Form::Polygon { .. } => "Polygon",
            Form::Star { .. } => "Star",
            Form::Parallelogram { .. } => "Parallelogram",
        }
    }

    /// The corners of a polygon, star or parallelogram in `f`, or the ends
    /// of a line; none for a rectangle or ellipse.
    pub fn points(&self, f: Frame) -> Option<Vec<(f32, f32)>> {
        let ring = |n: u32, inner: Option<f32>| -> Vec<(f32, f32)> {
            let n = n.clamp(3, 100);
            let count = if inner.is_some() { n * 2 } else { n };
            let pts: Vec<(f32, f32)> = (0..count)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / count as f32;
                    let r = match inner {
                        Some(k) if i % 2 == 1 => k.clamp(0.05, 1.0),
                        _ => 1.0,
                    };
                    (a.cos() * r, a.sin() * r)
                })
                .collect();
            // Stretched so its own bounds fill the frame.
            let (x0, x1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
            let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
            pts.into_iter().map(|(x, y)| (f.x + (x - x0) / (x1 - x0).max(1e-6) * f.w, f.y + (y - y0) / (y1 - y0).max(1e-6) * f.h)).collect()
        };
        match *self {
            Form::Rectangle | Form::Ellipse => None,
            Form::Line { flip: false } => Some(vec![(f.x, f.y), (f.x + f.w, f.y + f.h)]),
            Form::Line { flip: true } => Some(vec![(f.x, f.y + f.h), (f.x + f.w, f.y)]),
            Form::Polygon { sides } => Some(ring(sides, None)),
            Form::Star { points, inner } => Some(ring(points, Some(if inner.is_finite() { inner } else { 0.5 }))),
            Form::Parallelogram { slant } => {
                let s = if slant.is_finite() { slant.clamp(-f.w, f.w) } else { 0.0 };
                let (r, l) = (s.max(0.0), (-s).max(0.0));
                Some(vec![(f.x + r, f.y), (f.x + f.w - l, f.y), (f.x + f.w - r, f.y + f.h), (f.x + l, f.y + f.h)])
            }
        }
    }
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
    /// The text's color, or a gradient across its box: in files `color`,
    /// a color when it is one.
    #[serde(rename = "color", with = "color_or_paint")]
    pub fill: Paint,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: VAlign,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
    /// How the text's box follows it (text and clock layers).
    #[serde(default, skip_serializing_if = "Sizing::is_fixed")]
    pub sizing: Sizing,
    /// Room added after each letter, in thousandths of the font's size
    /// (80 is 0.08 em); less than 0 sets letters closer.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tracking: f32,
    /// Drawn in capitals or as typed: the text itself is not changed.
    #[serde(default, skip_serializing_if = "Case::is_as_typed")]
    pub case: Case,
}

/// How text's letters are drawn, whatever was typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Case {
    #[default]
    AsTyped,
    /// All capitals.
    Upper,
}

impl Case {
    pub fn is_as_typed(&self) -> bool {
        *self == Case::AsTyped
    }

    /// `text` as this case draws it.
    pub fn apply(self, text: &str) -> std::borrow::Cow<'_, str> {
        match self {
            Case::Upper if text.chars().any(|c| c.is_lowercase()) => text.to_uppercase().into(),
            _ => text.into(),
        }
    }
}

impl TextStyle {
    /// The room added after each letter, in ems: 0 for a tracking that
    /// is not a number, and kept within what can be read.
    pub fn tracking_em(&self) -> f32 {
        if self.tracking.is_finite() { self.tracking.clamp(-500.0, 2000.0) / 1000.0 } else { 0.0 }
    }
}

/// How a text's box follows its text, as in design apps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sizing {
    /// The frame as drawn: text wraps to its width and is cut at its edges.
    #[default]
    Fixed,
    /// As wide and high as the text, on lines as typed: the frame says
    /// where it is pinned (its left, centre or right by the alignment,
    /// its top, middle or bottom by the vertical alignment).
    AutoWidth,
    /// The frame's width, wrapped, and as high as the text: pinned by the
    /// vertical alignment.
    AutoHeight,
}

impl Sizing {
    pub fn is_fixed(&self) -> bool {
        *self == Sizing::Fixed
    }
}

/// The box text takes in `frame` as `style` sizes it, `measured` being
/// the text's own width and height (for `AutoHeight`, wrapped to the
/// frame's width).
pub fn text_box(frame: Frame, style: &TextStyle, (w, h): (f32, f32)) -> Frame {
    let y = |h: f32| match style.valign {
        VAlign::Top => frame.y,
        VAlign::Middle => frame.y + (frame.h - h) / 2.0,
        VAlign::Bottom => frame.y + frame.h - h,
    };
    match style.sizing {
        Sizing::Fixed => frame,
        Sizing::AutoHeight => Frame { y: y(h), h, ..frame },
        Sizing::AutoWidth => {
            let x = match style.align {
                Align::Left => frame.x,
                Align::Center => frame.x + (frame.w - w) / 2.0,
                Align::Right => frame.x + frame.w - w,
            };
            Frame { x, y: y(h), w, h }
        }
    }
}

fn regular() -> u16 {
    400
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle { font: String::new(), size: 48.0, weight: 400, italic: false, fill: Paint::Solid(Color::WHITE), align: Align::Left, valign: VAlign::Middle, shadow: None, sizing: Sizing::Fixed, tracking: 0.0, case: Case::AsTyped }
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

/// A drop shadow behind text, or under a shape.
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

impl Paint {
    /// Its color at `x`, `y` when it covers `f`: a gradient runs across
    /// `f` along its angle, as shapes draw it.
    pub fn at(&self, f: Frame, x: f32, y: f32) -> Color {
        match *self {
            Paint::Solid(c) => c,
            Paint::Gradient { from, to, angle } => {
                let a = if angle.is_finite() { angle.to_radians() } else { 0.0 };
                let (cos, sin) = (a.cos(), a.sin());
                let half = ((f.w * cos.abs() + f.h * sin.abs()) / 2.0).max(0.5);
                let (cx, cy) = (f.x + f.w / 2.0, f.y + f.h / 2.0);
                let t = (((x - cx) * cos + (y - cy) * sin) / (2.0 * half) + 0.5).clamp(0.0, 1.0);
                let mix = |p: u8, q: u8| (p as f32 + (q as f32 - p as f32) * t).round() as u8;
                Color { r: mix(from.r, to.r), g: mix(from.g, to.g), b: mix(from.b, to.b), a: mix(from.a, to.a) }
            }
        }
    }

    /// Its first color: a solid's, or where a gradient starts.
    pub fn first(&self) -> Color {
        match *self {
            Paint::Solid(c) | Paint::Gradient { from: c, .. } => c,
        }
    }
}

/// A paint written as a color when it is one, so text files from before
/// gradients read, and are written, as they were.
mod color_or_paint {
    use super::{Color, Paint};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum File {
        Color(Color),
        Paint(Paint),
    }

    pub fn serialize<S: Serializer>(p: &Paint, s: S) -> Result<S::Ok, S::Error> {
        match p {
            Paint::Solid(c) => c.serialize(s),
            p => p.serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Paint, D::Error> {
        Ok(match File::deserialize(d)? {
            File::Color(c) => Paint::Solid(c),
            File::Paint(p) => p,
        })
    }
}

/// An outline, inside the shape's edge (along a line, centred on it).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "StrokeFile")]
pub struct Stroke {
    pub paint: Paint,
    pub width: f32,
}

/// An outline as files hold it: early ones have a `color`.
#[derive(Deserialize)]
struct StrokeFile {
    #[serde(default)]
    paint: Option<Paint>,
    #[serde(default)]
    color: Option<Color>,
    width: f32,
}

impl From<StrokeFile> for Stroke {
    fn from(s: StrokeFile) -> Self {
        Stroke { paint: s.paint.or(s.color.map(Paint::Solid)).unwrap_or(Paint::Solid(Color::WHITE)), width: s.width }
    }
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

/// Straight (not premultiplied) RGBA, written as `#RRGGBBAA`; `#RRGGBB`
/// is read as opaque.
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

    /// Always with its alpha: `#RRGGBBAA`.
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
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

/// What a layer does while it is on air: a small move there and back,
/// once or for as long as it is on. It starts from the layer as it is and
/// comes back to it, so it begins and ends without a jump, and it goes on
/// through the out animation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cycle {
    pub kind: Rhythm,
    /// How far it goes: a part of its size (a pulse) or of its opacity
    /// (a breathe), 1 being all of it; or canvas pixels (a sway, a bob).
    #[serde(default)]
    pub amount: f32,
    /// Seconds to go there and back.
    #[serde(default)]
    pub period: f64,
    /// Seconds after the layer has come in before it starts.
    #[serde(default, skip_serializing_if = "is_zero64")]
    pub delay: f64,
    /// How it goes there; it comes back the same way, mirrored.
    #[serde(default = "ease_in_out")]
    pub easing: Easing,
    #[serde(default, skip_serializing_if = "Repeat::is_loop")]
    pub repeat: Repeat,
}

fn ease_in_out() -> Easing {
    Easing::EaseInOut
}

impl Default for Cycle {
    fn default() -> Self {
        Cycle { kind: Rhythm::None, amount: 0.0, period: 0.0, delay: 0.0, easing: Easing::EaseInOut, repeat: Repeat::Loop }
    }
}

impl Cycle {
    pub fn is_none(&self) -> bool {
        self.kind == Rhythm::None
    }

    /// Whether it changes the picture at all: one with no time to happen
    /// in, or that goes nowhere, does not.
    fn moves(&self) -> bool {
        self.kind != Rhythm::None && self.period > 0.0 && self.amount != 0.0 && self.amount.is_finite()
    }

    /// Seconds from when the layer has come in until it has gone round
    /// once.
    pub fn length(&self) -> f64 {
        if self.is_none() { 0.0 } else { self.delay.max(0.0) + self.period.max(0.0) }
    }

    /// How far out it is `t` seconds after the layer has come in: 0 as
    /// the layer is, 1 at its furthest. A function of the time alone, so
    /// any frame can be drawn without the ones before it.
    pub fn swing(&self, t: f64) -> f32 {
        let t = t - self.delay.max(0.0);
        if !self.moves() || t <= 0.0 {
            return 0.0;
        }
        let rounds = t / self.period;
        if self.repeat == Repeat::Once && rounds >= 1.0 {
            return 0.0;
        }
        let u = rounds.fract() as f32;
        self.easing.apply(if u < 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 })
    }

    /// Whether the picture still changes with time `t` seconds after the
    /// layer has come in: always while it loops, until it has gone round
    /// when it plays once.
    pub fn runs_at(&self, t: f64) -> bool {
        self.moves() && (self.repeat == Repeat::Loop || t < self.length())
    }
}

/// What a layer does while it is on air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rhythm {
    #[default]
    None,
    /// Grows about its centre and comes back (shrinks when the amount is
    /// less than 0).
    Pulse,
    /// Fades part of the way out and comes back.
    Breathe,
    /// Moves right and comes back (left when the amount is less than 0).
    Sway,
    /// Moves down and comes back (up when the amount is less than 0).
    Bob,
}

impl Rhythm {
    pub const ALL: [Rhythm; 5] = [Rhythm::None, Rhythm::Pulse, Rhythm::Breathe, Rhythm::Sway, Rhythm::Bob];

    pub fn label(self) -> &'static str {
        match self {
            Rhythm::None => "None",
            Rhythm::Pulse => "Pulse",
            Rhythm::Breathe => "Breathe",
            Rhythm::Sway => "Sway",
            Rhythm::Bob => "Bob",
        }
    }

    /// Whether its amount is in canvas pixels (a move) and not a part of
    /// the layer's size or opacity.
    pub fn in_pixels(self) -> bool {
        matches!(self, Rhythm::Sway | Rhythm::Bob)
    }

    /// The amount one starts with when it is picked.
    pub fn usual_amount(self) -> f32 {
        match self {
            Rhythm::None => 0.0,
            Rhythm::Pulse => 0.05,
            Rhythm::Breathe => 0.3,
            Rhythm::Sway | Rhythm::Bob => 20.0,
        }
    }
}

/// How many times a layer's on-air animation plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    /// Round and round for as long as the layer is on air.
    #[default]
    Loop,
    Once,
}

impl Repeat {
    fn is_loop(&self) -> bool {
        *self == Repeat::Loop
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
    /// What taking it does to what is already on air.
    #[serde(default, skip_serializing_if = "OnTake::is_replace")]
    pub on_take: OnTake,
    /// Keys this version does not know, kept.
    #[serde(flatten)]
    pub other: Other,
}

fn first_layer() -> u32 {
    1
}

/// What taking an item does to the graphics already on air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnTake {
    /// The graphic on its layer goes out; other layers stay.
    #[default]
    Replace,
    /// Every other graphic goes out: for a full-screen.
    Clear,
}

impl OnTake {
    fn is_replace(&self) -> bool {
        *self == OnTake::Replace
    }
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
    /// Keys this version does not know, kept.
    #[serde(flatten)]
    pub other: Other,
}

/// A picture's path as it is read: one written relative is from the
/// project file's `folder`; an absolute one, or any when the project has no
/// file yet, is as written.
pub fn resolve(folder: Option<&std::path::Path>, path: &std::path::Path) -> PathBuf {
    match folder {
        Some(folder) if path.is_relative() => folder.join(path),
        _ => path.to_path_buf(),
    }
}

/// A picture's path as it is stored: relative to the project file's
/// `folder`, written with `/` so the file moves between computers, when
/// the picture is in that folder or under it; otherwise as it is.
pub fn stored(folder: &std::path::Path, path: &std::path::Path) -> PathBuf {
    match path.strip_prefix(folder) {
        Ok(rest) if path.is_absolute() && !rest.as_os_str().is_empty() => rest.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/").into(),
        _ => path.to_path_buf(),
    }
}

impl Project {
    /// This project with its pictures' paths as [`stored`] for a file in
    /// `folder`, when any would change.
    pub fn with_stored_paths(&self, folder: &std::path::Path) -> std::borrow::Cow<'_, Project> {
        let changes = |l: &Layer| matches!(&l.kind, LayerKind::Image { path, .. } if stored(folder, path) != *path);
        if !self.templates.iter().any(|t| t.layers.iter().any(changes)) {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut p = self.clone();
        for l in p.templates.iter_mut().flat_map(|t| t.layers.iter_mut()) {
            if let LayerKind::Image { path, .. } = &mut l.kind {
                *path = stored(folder, path);
            }
        }
        std::borrow::Cow::Owned(p)
    }

    /// This project for a file in `to`, when it was in `from` (none: no
    /// file yet), when any picture's or feed's path would change: a
    /// relative path is read from `from` and stored for `to`, so a project
    /// saved to another folder still finds its pictures and data.
    pub fn moved(&self, from: Option<&std::path::Path>, to: &std::path::Path) -> std::borrow::Cow<'_, Project> {
        let path = |p: &PathBuf| if p.is_relative() { stored(to, &resolve(from, p)) } else { p.clone() };
        let changes = |l: &Layer| matches!(&l.kind, LayerKind::Image { path: p, .. } if path(p) != *p);
        let feed_changes = |f: &Feed| path(&f.path) != f.path;
        if from == Some(to) || !(self.templates.iter().any(|t| t.layers.iter().any(changes)) || self.feeds.iter().any(feed_changes)) {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut p = self.clone();
        for l in p.templates.iter_mut().flat_map(|t| t.layers.iter_mut()) {
            if let LayerKind::Image { path: at, .. } = &mut l.kind {
                *at = path(at);
            }
        }
        for f in &mut p.feeds {
            f.path = path(&f.path);
        }
        std::borrow::Cow::Owned(p)
    }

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
            on_take: OnTake::Replace,
            other: Other::new(),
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

    /// How long a rehearsal holds it on air between its in and its out: a
    /// second, or as long as it takes every layer's on-air animation to
    /// go round once.
    pub fn on_length(&self) -> f64 {
        let all_in = self.in_length();
        self.layers.iter().filter(|l| !l.animate_on.is_none()).map(|l| l.animate_in.length() + l.animate_on.length() - all_in).fold(1.0, f64::max)
    }

    /// Whether its picture still changes with time `t` seconds after it
    /// was taken, apart from its in and out: a layer's on-air animation
    /// is running, or has yet to.
    pub fn moves_on_air(&self, t: f64) -> bool {
        self.layers.iter().any(|l| !l.hidden && l.animate_on.runs_at(t - l.animate_in.length()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_case_and_a_shapes_shadow_are_left_out_of_files_until_set() {
        let plain = TextStyle::default();
        let json = serde_json::to_value(&plain).unwrap();
        assert!(json.get("tracking").is_none() && json.get("case").is_none(), "{json}");
        assert_eq!(serde_json::from_value::<TextStyle>(json).unwrap(), plain);
        let set = TextStyle { tracking: -20.0, case: Case::Upper, ..TextStyle::default() };
        let json = serde_json::to_value(&set).unwrap();
        assert_eq!((json["tracking"].as_f64(), json["case"].as_str()), (Some(-20.0), Some("upper")));
        assert_eq!(serde_json::from_value::<TextStyle>(json).unwrap(), set);
        // The text is not changed: only how it is drawn.
        assert_eq!((&*Case::Upper.apply("Straße 9"), &*Case::AsTyped.apply("Straße 9")), ("STRASSE 9", "Straße 9"));
        assert_eq!((TextStyle { tracking: f32::NAN, ..TextStyle::default() }.tracking_em(), TextStyle { tracking: 80.0, ..TextStyle::default() }.tracking_em()), (0.0, 0.08));

        let shape = |shadow| LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(Color::WHITE), radius: 0.0, stroke: None, shadow };
        let json = serde_json::to_value(shape(None)).unwrap();
        assert!(json["shape"].get("shadow").is_none(), "{json}");
        assert_eq!(serde_json::from_value::<LayerKind>(json).unwrap(), shape(None));
        let soft = Some(Shadow { color: Color { a: 100, ..Color::BLACK }, dx: 0.0, dy: 8.0, blur: 24.0 });
        let json = serde_json::to_value(shape(soft)).unwrap();
        assert_eq!(json["shape"]["shadow"]["blur"].as_f64(), Some(24.0));
        assert_eq!(serde_json::from_value::<LayerKind>(json).unwrap(), shape(soft));
    }


    #[test]
    fn pictures_are_stored_relative_to_the_project_file_when_they_are_in_its_folder() {
        use std::path::Path;
        let folder = Path::new("/shows/election");
        assert_eq!(stored(folder, Path::new("/shows/election/logo.png")), Path::new("logo.png"), "beside it");
        assert_eq!(stored(folder, Path::new("/shows/election/art/bugs/logo.png")), Path::new("art/bugs/logo.png"), "under it, with / between");
        assert_eq!(stored(folder, Path::new("/shows/other/logo.png")), Path::new("/shows/other/logo.png"), "elsewhere: as it was");
        assert_eq!(stored(folder, Path::new("/shows/election-2/logo.png")), Path::new("/shows/election-2/logo.png"), "a folder that only starts the same");
        assert_eq!(stored(folder, Path::new("art/logo.png")), Path::new("art/logo.png"), "already relative");
        assert_eq!(resolve(Some(folder), Path::new("art/logo.png")), Path::new("/shows/election/art/logo.png"));
        assert_eq!(resolve(Some(folder), Path::new("/x/logo.png")), Path::new("/x/logo.png"));
        assert_eq!(resolve(None, Path::new("art/logo.png")), Path::new("art/logo.png"));
    }

    #[test]
    fn colors_are_written_as_hex() {
        assert_eq!(Color::parse("#ff8000"), Some(Color { r: 255, g: 128, b: 0, a: 255 }));
        assert_eq!(Color::parse("00000080").map(|c| c.a), Some(128));
        assert_eq!(Color::parse("#fff"), None);
        assert_eq!(Color { r: 1, g: 2, b: 3, a: 4 }.hex(), "#01020304");
        assert_eq!(Color::WHITE.hex(), "#FFFFFFFF", "alpha always written");
        assert_eq!(Color::parse("#FFFFFF"), Some(Color::WHITE), "six digits read as opaque");
    }

    #[test]
    fn outlines_and_forms_read_from_files() {
        let old: Stroke = serde_json::from_str(r##"{"color":"#FF0000","width":2.0}"##).unwrap();
        assert_eq!(old, Stroke { paint: Paint::Solid(Color { r: 255, g: 0, b: 0, a: 255 }), width: 2.0 });
        let s = Stroke { paint: Paint::Gradient { from: Color::WHITE, to: Color::BLACK, angle: 90.0 }, width: 3.0 };
        assert_eq!(serde_json::from_str::<Stroke>(&serde_json::to_string(&s).unwrap()).unwrap(), s);
        let star: LayerKind = serde_json::from_str(r##"{"shape":{"form":{"star":{"points":5,"inner":0.4}},"fill":{"solid":"#FFFFFF"}}}"##).unwrap();
        assert!(matches!(star, LayerKind::Shape { form: Form::Star { points: 5, .. }, .. }));
        let rect: LayerKind = serde_json::from_str(r##"{"shape":{"fill":{"solid":"#FFFFFF"}}}"##).unwrap();
        assert!(matches!(rect, LayerKind::Shape { form: Form::Rectangle, .. }));
        let f = Frame { x: 10.0, y: 20.0, w: 100.0, h: 50.0 };
        let tri = Form::Polygon { sides: 3 }.points(f).unwrap();
        assert_eq!(tri.len(), 3);
        // Stretched to fill the frame.
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(tri[0].0, 60.0) && near(tri[0].1, 20.0), "{tri:?}");
        assert!(tri.iter().all(|p| p.1 <= 70.0 + 1e-3) && tri.iter().any(|p| near(p.1, 70.0)) && tri.iter().any(|p| near(p.0, 10.0)));
        assert_eq!(Form::Star { points: 5, inner: 0.5 }.points(f).unwrap().len(), 10);
        assert_eq!(Form::Parallelogram { slant: 20.0 }.points(f).unwrap(), vec![(30.0, 20.0), (110.0, 20.0), (90.0, 70.0), (10.0, 70.0)]);
        assert_eq!(Form::Line { flip: true }.points(f).unwrap(), vec![(10.0, 70.0), (110.0, 20.0)]);
    }

    #[test]
    fn auto_sized_text_is_pinned_by_its_alignment() {
        let f = Frame { x: 100.0, y: 100.0, w: 200.0, h: 60.0 };
        let mut s = TextStyle { sizing: Sizing::AutoWidth, align: Align::Center, valign: VAlign::Middle, ..TextStyle::default() };
        assert_eq!(text_box(f, &s, (80.0, 40.0)), Frame { x: 160.0, y: 110.0, w: 80.0, h: 40.0 });
        s.align = Align::Right;
        s.valign = VAlign::Top;
        assert_eq!(text_box(f, &s, (80.0, 40.0)), Frame { x: 220.0, y: 100.0, w: 80.0, h: 40.0 });
        s.sizing = Sizing::AutoHeight;
        s.valign = VAlign::Bottom;
        assert_eq!(text_box(f, &s, (999.0, 100.0)), Frame { x: 100.0, y: 60.0, w: 200.0, h: 100.0 });
        s.sizing = Sizing::Fixed;
        assert_eq!(text_box(f, &s, (1.0, 1.0)), f);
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
    fn an_on_air_animation_goes_there_and_back_from_rest() {
        let c = Cycle { kind: Rhythm::Sway, amount: 30.0, period: 2.0, delay: 1.0, easing: Easing::Linear, repeat: Repeat::Loop };
        assert_eq!((c.swing(0.0), c.swing(1.0), c.swing(1.5), c.swing(2.0), c.swing(2.5), c.swing(3.0), c.swing(3.5)), (0.0, 0.0, 0.5, 1.0, 0.5, 0.0, 0.5));
        assert_eq!(c.length(), 3.0);
        assert!(c.runs_at(0.0) && c.runs_at(1e6), "a loop always has more to do");
        let once = Cycle { repeat: Repeat::Once, ..c };
        assert_eq!((once.swing(2.0), once.swing(3.0), once.swing(3.5), once.swing(4.0)), (1.0, 0.0, 0.0, 0.0));
        assert!(once.runs_at(2.9) && !once.runs_at(3.0));
        // Eased the same way out and back: as far at a quarter as at three.
        let eased = Cycle { easing: Easing::EaseInOut, delay: 0.0, ..c };
        assert!(eased.swing(0.25) < 0.25 && (eased.swing(0.25) - eased.swing(1.75)).abs() < 1e-6 && eased.swing(1.0) == 1.0);
        // None, no time or no distance: nothing, and no frames wanted.
        for still in [Cycle::default(), Cycle { period: 0.0, ..c }, Cycle { amount: 0.0, ..c }, Cycle { kind: Rhythm::None, ..c }] {
            assert!(still.swing(1.7) == 0.0 && !still.runs_at(1.7), "{still:?}");
        }
        assert_eq!(Cycle::default().length(), 0.0);
    }

    #[test]
    fn an_on_air_animation_is_written_only_when_a_layer_has_one() {
        let layer = |on: Cycle| Layer {
            name: "Bug".into(),
            kind: LayerKind::Shape { form: Form::Ellipse, fill: Paint::Solid(Color::WHITE), radius: 0.0, stroke: None, shadow: None },
            frame: Frame { x: 0.0, y: 0.0, w: 10.0, h: 10.0 },
            opacity: 1.0,
            animate_in: Animation::default(),
            animate_out: Animation::default(),
            animate_on: on,
            hidden: false,
            locked: false,
            other: Default::default(),
        };
        let plain = layer(Cycle::default());
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains(r#""on""#), "as files before it were: {json}");
        assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), plain);
        let pulsing = layer(Cycle { kind: Rhythm::Pulse, amount: 0.05, period: 2.0, delay: 0.0, easing: Easing::EaseInOut, repeat: Repeat::Loop });
        let json = serde_json::to_string(&pulsing).unwrap();
        assert!(json.contains(r#""on":{"kind":"pulse","amount":0.05,"period":2.0,"easing":"ease_in_out"}"#), "{json}");
        assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), pulsing);
        let once = layer(Cycle { kind: Rhythm::Bob, amount: -12.0, period: 0.8, delay: 0.25, easing: Easing::Linear, repeat: Repeat::Once });
        let json = serde_json::to_string(&once).unwrap();
        assert!(json.contains(r#""delay":0.25"#) && json.contains(r#""repeat":"once""#), "{json}");
        assert_eq!(serde_json::from_str::<Layer>(&json).unwrap(), once);
        // Only its kind need be written: it loops, eased both ways.
        let short: Layer = serde_json::from_str(r##"{"name":"Bug","shape":{"fill":{"solid":"#FFFFFFFF"}},"frame":{"x":0,"y":0,"w":1,"h":1},"on":{"kind":"breathe","amount":0.3,"period":3}}"##).unwrap();
        assert_eq!(short.animate_on, Cycle { kind: Rhythm::Breathe, amount: 0.3, period: 3.0, delay: 0.0, easing: Easing::EaseInOut, repeat: Repeat::Loop });
    }

    #[test]
    fn on_take_is_written_only_when_an_item_clears() {
        let p = Project::default();
        let t = Template { id: "t".into(), name: "T".into(), layers: Vec::new(), fields: Vec::new(), other: Default::default() };
        let mut item = p.item_for(&t);
        let json = serde_json::to_string(&item).unwrap();
        assert!(!json.contains("on_take"), "replacing its layer, as files before it did: {json}");
        assert_eq!(serde_json::from_str::<Item>(&json).unwrap().on_take, OnTake::Replace);
        item.on_take = OnTake::Clear;
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains(r#""on_take":"clear""#), "{json}");
        assert_eq!(serde_json::from_str::<Item>(&json).unwrap(), item);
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
                    kind: LayerKind::Shape { form: Form::Rectangle, fill: Paint::Gradient { from: Color::BLACK, to: Color { a: 0, ..Color::BLACK }, angle: 0.0 }, radius: 8.0, stroke: None, shadow: None },
                    frame: Frame { x: 100.0, y: 860.0, w: 900.0, h: 120.0 },
                    opacity: 1.0,
                    animate_in: Animation { kind: Motion::SlideLeft, duration: 0.5, delay: 0.0, easing: Easing::EaseOut },
                    animate_out: Animation { kind: Motion::Fade, duration: 0.3, delay: 0.0, easing: Easing::Linear },
                    animate_on: Default::default(),
                    hidden: false,
                    locked: false,
                    other: Default::default(),
                },
                Layer {
                    name: "Name".into(),
                    kind: LayerKind::Text { text: "{Name}".into(), style: TextStyle::default() },
                    frame: Frame { x: 130.0, y: 870.0, w: 840.0, h: 60.0 },
                    opacity: 1.0,
                    animate_in: Animation::default(),
                    animate_out: Animation::default(),
                    animate_on: Default::default(),
                    hidden: false,
                    locked: false,
                    other: Default::default(),
                },
            ],
            fields: vec![FieldDef { name: "Name".into(), default: "Name".into(), other: Default::default() }],
            other: Default::default(),
        });
        let item = p.item_for(&p.templates[0]);
        p.rundown.push(item);
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.contains(r##""fill":{"gradient":{"from":"#000000FF","to":"#00000000","angle":0.0}}"##), "{text}");
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap(), p);
        assert_eq!((p.templates[0].in_length(), p.templates[0].out_length()), (0.5, 0.3));
        assert_eq!(p.rundown[0].fields["Name"], "Name");
    }

    #[test]
    fn a_text_color_is_written_as_a_color_and_may_be_a_gradient() {
        let solid = TextStyle::default();
        let text = serde_json::to_string(&solid).unwrap();
        assert!(text.contains(r##""color":"#FFFFFFFF""##), "{text}");
        assert_eq!(serde_json::from_str::<TextStyle>(&text).unwrap(), solid);
        let gradient = TextStyle { fill: Paint::Gradient { from: Color::WHITE, to: Color::BLACK, angle: 90.0 }, ..TextStyle::default() };
        let text = serde_json::to_string(&gradient).unwrap();
        assert!(text.contains(r##""color":{"gradient":{"from":"#FFFFFFFF","to":"#000000FF","angle":90.0}}"##), "{text}");
        assert_eq!(serde_json::from_str::<TextStyle>(&text).unwrap(), gradient);
        assert_eq!(Paint::Gradient { from: Color::WHITE, to: Color::BLACK, angle: 0.0 }.at(Frame { x: 0.0, y: 0.0, w: 100.0, h: 10.0 }, 50.0, 5.0), Color { r: 128, g: 128, b: 128, a: 255 });
    }
}
