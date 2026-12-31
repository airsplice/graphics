//! Text for the renderer: shaped with cosmic-text from the system's
//! fonts and the ones the app carries, rasterised once into a pixmap (shadow included) and kept while
//! it is drawn, so a graphic on air costs a blit a frame.

use std::collections::HashMap;

use cosmic_text::{Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, Style, SwashCache, SwashContent, Weight, Wrap};
use tiny_skia::Pixmap;

use crate::graphic::{Align, Color, Frame, Paint, TextStyle, VAlign};

/// Frames an unused entry is kept for.
const KEEP_FRAMES: u64 = 120;
/// Glyph images kept before the glyph cache is emptied and refilled.
const MAX_GLYPHS: usize = 20_000;
/// Largest font size drawn, in pixels.
const MAX_SIZE: f32 = 1024.0;
/// Largest side of a text pixmap.
const MAX_SIDE: u32 = 8192;

/// Laid out text as a premultiplied pixmap, its top left at `x`, `y` from
/// the box it was laid out in.
pub(super) struct Raster {
    pub pixmap: Pixmap,
    pub x: i32,
    pub y: i32,
}

/// What a laid out text is keyed by: everything that changes its pixels.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    text: String,
    font: String,
    size: u32,
    weight: u16,
    italic: bool,
    /// The paint: its colors, and a gradient's angle.
    fill: (Color, Color, u32, bool),
    align: u8,
    valign: u8,
    /// Letter spacing, as the bits of its ems.
    tracking: u32,
    shadow: Option<(Color, u32, u32, u32)>,
    /// Wrapping width; none for a ticker's one line.
    width: Option<u32>,
    /// Box height.
    height: u32,
    /// Largest pixmap allowed.
    max: (u32, u32),
}

#[derive(Clone, Copy)]
struct Glyph {
    key: CacheKey,
    x: i32,
    y: i32,
}

struct Entry {
    glyphs: Vec<Glyph>,
    /// Widest line's advance, and the lines' total height.
    width: f32,
    height: f32,
    /// Rasterised on first draw; none when it has no ink.
    raster: Option<Option<Raster>>,
    used: u64,
}

pub(super) struct Text {
    fonts: FontSystem,
    swash: SwashCache,
    laid: HashMap<Key, Entry>,
    frame: u64,
}

/// A usable font size, or none for one that draws nothing.
pub(super) fn size(style: &TextStyle) -> Option<f32> {
    (style.size.is_finite() && style.size >= 0.5).then(|| style.size.min(MAX_SIZE))
}

impl Text {
    pub fn new() -> Self {
        let mut fonts = FontSystem::new();
        super::fonts::each(|face| fonts.db_mut().load_font_data(face));
        Text { fonts, swash: SwashCache::new(), laid: HashMap::new(), frame: 0 }
    }

    /// Whether any font was found.
    #[cfg(test)]
    pub fn has_fonts(&self) -> bool {
        self.fonts.db().faces().next().is_some()
    }

    /// Text wrapped to `w`, aligned in a `w` by `h` box (at most `max`), as
    /// a pixmap: text that spills out of the box above or below is cut,
    /// but a letter's overhang at its sides and its shadow are not, so the
    /// pixmap reaches past the box by as far as those go.
    pub fn block(&mut self, text: &str, style: &TextStyle, w: f32, h: f32, max: (u32, u32)) -> Option<&Raster> {
        let text = &*style.case.apply(text);
        let max = (max.0.clamp(1, MAX_SIDE), max.1.clamp(1, MAX_SIDE));
        let key = self.key(text, style, Some(w), h, max)?;
        let entry = self.entry(key.clone(), text, style)?;
        if entry.raster.is_none() {
            let voff = valign_offset(style.valign, h, entry.height);
            let bw = (w.ceil() as u32).min(max.0);
            let bh = (h.ceil() as u32).min(max.1);
            // Lines are wrapped to the box, so across it only a letter's
            // overhang can pass its sides (an italic's lean, a heavy round
            // letter set right): that is drawn, not cut, with room for it.
            let lean = (style.size.min(MAX_SIZE) * 0.3).ceil() as u32;
            let mut p = Pads::of(style);
            (p.left, p.right) = (p.left + lean, p.right + lean);
            let rw = (bw + p.left + p.right).min(MAX_SIDE);
            let rh = (bh + p.top + p.bottom).min(MAX_SIDE);
            let (l, t) = (p.left as i32, p.top as i32);
            let clip = ((l as i64 - lean as i64), t as i64, (l as i64 + bw as i64 + lean as i64), (t as i64 + bh as i64));
            let glyphs = std::mem::take(&mut entry.glyphs);
            let across = Frame { x: l as f32, y: t as f32, w, h };
            let raster = rasterise(&mut self.fonts, &mut self.swash, &glyphs, style, across, -l, -voff - t, rw, rh, clip).map(|pixmap| Raster { pixmap, x: -l, y: -t });
            let entry = self.laid.get_mut(&key)?;
            entry.glyphs = glyphs;
            entry.raster = Some(raster);
        }
        self.laid.get(&key)?.raster.as_ref()?.as_ref()
    }

    /// The size of the box `text` fits in: on its lines as typed (none),
    /// or wrapped to a width. A line high when it is empty; a pixel to
    /// spare across, so laying it out again in its width wraps nothing.
    pub fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> (f32, f32) {
        let text = &*style.case.apply(text);
        let Some(size) = size(style) else { return (1.0, 1.0) };
        let line = size * 1.2;
        let Some(key) = self.key(text, style, width, 1.0, (MAX_SIDE, MAX_SIDE)) else { return (width.unwrap_or(1.0), line) };
        let Some(e) = self.entry(key, text, style) else { return (width.unwrap_or(1.0), line) };
        let w = width.unwrap_or(e.width.ceil() + 1.0);
        (w.max(1.0), e.height.max(line))
    }

    /// The advance of `text` on one line.
    pub fn width(&mut self, text: &str, style: &TextStyle, h: f32, max: (u32, u32)) -> f32 {
        let text = &*style.case.apply(text);
        let max = (max.0.clamp(1, MAX_SIDE), max.1.clamp(1, MAX_SIDE));
        let Some(key) = self.key(text, style, None, h, max) else { return 0.0 };
        self.entry(key, text, style).map_or(0.0, |e| e.width)
    }

    /// `text` on one line, aligned vertically in a box `h` high, as a
    /// pixmap from a little left of its start to a little past its
    /// advance, so overhanging glyphs and the shadow are kept. Text is cut
    /// at the box's top and bottom; its shadow reaches past them.
    pub fn line(&mut self, text: &str, style: &TextStyle, h: f32, max: (u32, u32)) -> Option<&Raster> {
        let text = &*style.case.apply(text);
        let max = (max.0.clamp(1, MAX_SIDE), max.1.clamp(1, MAX_SIDE));
        let key = self.key(text, style, None, h, max)?;
        let size = size(style)?;
        let entry = self.entry(key.clone(), text, style)?;
        if entry.raster.is_none() {
            let voff = valign_offset(style.valign, h, entry.height);
            let p = Pads::of(style);
            let pad = (size * 0.5).ceil() as i32 + p.left.max(p.right) as i32;
            let rw = ((entry.width.ceil() as i64 + 2 * pad as i64).max(0) as u32).min(MAX_SIDE);
            let bh = (h.ceil() as u32).min(max.1);
            let rh = (bh + p.top + p.bottom).min(MAX_SIDE);
            let t = p.top as i32;
            let clip = (0, t as i64, rw as i64, t as i64 + bh as i64);
            let glyphs = std::mem::take(&mut entry.glyphs);
            let across = Frame { x: pad as f32, y: t as f32, w: entry.width.max(1.0), h };
            let raster = rasterise(&mut self.fonts, &mut self.swash, &glyphs, style, across, -pad, -voff - t, rw, rh, clip).map(|pixmap| Raster { pixmap, x: -pad, y: -t });
            let entry = self.laid.get_mut(&key)?;
            entry.glyphs = glyphs;
            entry.raster = Some(raster);
        }
        self.laid.get(&key)?.raster.as_ref()?.as_ref()
    }

    /// Forgets what was not drawn for a while.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.laid.retain(|_, e| e.used + KEEP_FRAMES >= frame);
        if self.swash.image_cache.len() > MAX_GLYPHS {
            self.swash.image_cache.clear();
        }
    }

    fn key(&self, text: &str, style: &TextStyle, width: Option<f32>, h: f32, max: (u32, u32)) -> Option<Key> {
        let size = size(style)?;
        if text.trim().is_empty() || !h.is_finite() || h <= 0.0 || width.is_some_and(|w| !w.is_finite() || w <= 0.0) {
            return None;
        }
        let bits = |v: f32| if v.is_finite() { v.to_bits() } else { 0 };
        Some(Key {
            text: text.to_owned(),
            font: style.font.trim().to_owned(),
            size: size.to_bits(),
            weight: style.weight.clamp(100, 900),
            italic: style.italic,
            fill: match style.fill {
                Paint::Solid(c) => (c, c, 0, false),
                Paint::Gradient { from, to, angle } => (from, to, bits(angle), true),
            },
            align: style.align as u8,
            valign: style.valign as u8,
            tracking: style.tracking_em().to_bits(),
            shadow: style.shadow.map(|s| (s.color, bits(s.dx), bits(s.dy), bits(s.blur))),
            width: width.map(|w| w.min(1e6).to_bits()),
            height: h.min(1e6).to_bits(),
            max,
        })
    }

    fn entry(&mut self, key: Key, text: &str, style: &TextStyle) -> Option<&mut Entry> {
        let frame = self.frame;
        if !self.laid.contains_key(&key) {
            let size = size(style)?;
            let width = key.width.map(f32::from_bits);
            let (glyphs, w, h) = shape(&mut self.fonts, text, style, size, width);
            self.laid.insert(key.clone(), Entry { glyphs, width: w, height: h, raster: None, used: frame });
        }
        let entry = self.laid.get_mut(&key)?;
        entry.used = frame;
        Some(entry)
    }
}

fn valign_offset(valign: VAlign, h: f32, text_h: f32) -> i32 {
    let spare = h.min(1e6) - text_h;
    match valign {
        VAlign::Top => 0,
        VAlign::Middle => (spare / 2.0).round() as i32,
        VAlign::Bottom => spare.round() as i32,
    }
}

/// The font families on this computer, by name.
pub(super) fn families(fonts: &FontSystem) -> Vec<String> {
    let mut out: Vec<String> = fonts.db().faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).filter(|n| !n.starts_with('.')).collect();
    out.sort_by_key(|n| n.to_lowercase());
    out.dedup();
    out
}

/// The weights `family` has on this computer, lightest first.
pub(super) fn weights(fonts: &FontSystem, family: &str) -> Vec<u16> {
    let mut out: Vec<u16> = fonts.db().faces().filter(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(family))).map(|f| f.weight.0).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The weight closest to `wanted` that `family` has on this computer, as
/// CSS picks one: without it, a family lacking the exact weight (Georgia
/// has no 500) is passed over for another family altogether. `wanted` as
/// it is when the family is not installed.
pub(super) fn nearest_weight(fonts: &FontSystem, family: &str, wanted: u16) -> u16 {
    let wanted = wanted.clamp(100, 900);
    fonts
        .db()
        .faces()
        .filter(|f| f.families.iter().any(|(name, _)| name.eq_ignore_ascii_case(family)))
        .map(|f| f.weight.0)
        .min_by_key(|w| (w.abs_diff(wanted), *w))
        .unwrap_or(wanted)
}

/// How far right of where it was laid out a line is drawn: letter
/// spacing is room after every letter, the last one too, and a line is
/// centred or set right by its letters, not by that last gap.
fn track_shift(style: &TextStyle, size: f32, width: Option<f32>) -> f32 {
    let t = style.tracking_em() * size;
    match (width, style.align) {
        (None, _) | (_, Align::Left) => 0.0,
        (_, Align::Center) => t / 2.0,
        (_, Align::Right) => t,
    }
}

/// Shapes and lays out `text`: its glyphs placed from the box's top left,
/// the widest line's advance and the total height. The advance is never
/// less than the letters take: letters set closer end past their last
/// advance, and a box as wide as that would cut the last one.
fn shape(fonts: &mut FontSystem, text: &str, style: &TextStyle, size: f32, width: Option<f32>) -> (Vec<Glyph>, f32, f32) {
    let buffer = lay_out(fonts, text, style, size, width);
    let shift = track_shift(style, size, width);
    let closer = (-style.tracking_em() * size).max(0.0);
    let (mut glyphs, mut w, mut h) = (Vec::new(), 0.0f32, 0.0f32);
    for run in buffer.layout_runs() {
        w = w.max(run.line_w + if run.glyphs.is_empty() { 0.0 } else { closer });
        h = h.max(run.line_top + run.line_height);
        for g in run.glyphs {
            let p = g.physical((shift, run.line_y), 1.0);
            glyphs.push(Glyph { key: p.cache_key, x: p.x, y: p.y });
        }
    }
    (glyphs, w, h)
}

/// `text` shaped and laid out as it is drawn: wrapped to `width` and
/// aligned in it, or on one line without one.
fn lay_out(fonts: &mut FontSystem, text: &str, style: &TextStyle, size: f32, width: Option<f32>) -> Buffer {
    let mut buffer = Buffer::new(fonts, Metrics::new(size, size * 1.2));
    buffer.set_wrap(if width.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
    buffer.set_size(width, None);
    let font = style.font.trim();
    let family = if font.is_empty() { Family::SansSerif } else { Family::Name(font) };
    let weight = if font.is_empty() { style.weight.clamp(100, 900) } else { nearest_weight(fonts, font, style.weight) };
    let mut attrs = Attrs::new()
        .family(family)
        .weight(Weight(weight))
        .style(if style.italic { Style::Italic } else { Style::Normal });
    // Figures all one width, where the face has them: a score or a clock
    // that counts does not shuffle sideways as its digits change.
    let mut features = cosmic_text::FontFeatures::new();
    features.enable(cosmic_text::FeatureTag::new(b"tnum"));
    attrs = attrs.font_features(features);
    let em = style.tracking_em();
    if em != 0.0 {
        attrs = attrs.letter_spacing(em);
    }
    let align = match (width, style.align) {
        (None, _) | (_, Align::Left) => cosmic_text::Align::Left,
        (_, Align::Center) => cosmic_text::Align::Center,
        (_, Align::Right) => cosmic_text::Align::Right,
    };
    buffer.set_text(text, &attrs, Shaping::Advanced, Some(align));
    buffer.shape_until_scroll(fonts, false);
    buffer
}

/// Where text laid out in its box puts each character, from the box's
/// top left: for a caret, a selection and finding what was clicked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    pub lines: Vec<Line>,
    /// One line's height.
    pub line_height: f32,
}

/// A line as drawn: wrapped lines of one paragraph are lines each.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub top: f32,
    /// The text on it, as byte offsets into the whole text.
    pub start: usize,
    pub end: usize,
    /// Where it starts: its first character's left, or where a caret goes
    /// on an empty line.
    pub x: f32,
    /// Its characters as shaped: a range of the text and where it is drawn.
    pub clusters: Vec<Cluster>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    pub start: usize,
    pub end: usize,
    pub x: f32,
    pub w: f32,
}

impl Text {
    pub fn families(&self) -> Vec<String> {
        families(&self.fonts)
    }

    pub fn weights(&self, family: &str) -> Vec<u16> {
        weights(&self.fonts, family)
    }

    /// `text` laid out as `block` draws it in a `w` by `h` box. Offsets
    /// are into `text` as it was typed, whatever case it is drawn in.
    pub fn geometry(&mut self, typed: &str, style: &TextStyle, w: f32, h: f32) -> Geometry {
        let Some(size) = size(style) else { return Geometry::default() };
        let cased = style.case.apply(typed);
        let text = &*cased;
        let buffer = lay_out(&mut self.fonts, text, style, size, Some(w.max(1.0)));
        let shift = track_shift(style, size, Some(w));
        // Each paragraph's start in the whole text.
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        let mut lines = Vec::new();
        let mut height = 0.0f32;
        for run in buffer.layout_runs() {
            let para = starts.get(run.line_i).copied().unwrap_or(text.len());
            let para_end = text[para..].find('\n').map_or(text.len(), |e| para + e);
            let clusters: Vec<Cluster> = run.glyphs.iter().map(|g| Cluster { start: para + g.start, end: para + g.end, x: g.x + shift, w: g.w }).collect();
            let (start, end) = match (clusters.iter().map(|c| c.start).min(), clusters.iter().map(|c| c.end).max()) {
                (Some(a), Some(b)) => (a, b),
                _ => (para, para_end),
            };
            let x = clusters.first().map_or(
                match style.align {
                    Align::Left => 0.0,
                    Align::Center => w / 2.0,
                    Align::Right => w,
                },
                |c| c.x,
            );
            height = height.max(run.line_top + run.line_height);
            lines.push(Line { top: run.line_top, start, end, x, clusters });
        }
        // A paragraph's last wrapped line reaches to its end.
        for i in 0..lines.len() {
            let para_end = text[lines[i].start..].find('\n').map_or(text.len(), |e| lines[i].start + e);
            let next_same = lines.get(i + 1).is_some_and(|n| n.start <= para_end && n.start > lines[i].start);
            if !next_same {
                lines[i].end = lines[i].end.max(para_end);
            }
        }
        let voff = valign_offset(style.valign, h, height) as f32;
        for l in &mut lines {
            l.top += voff;
        }
        // Capitals can be longer than what was typed (ß is drawn SS):
        // offsets go back to the typed text.
        if let std::borrow::Cow::Owned(_) = cased {
            let back = typed_offsets(typed);
            let start = |i: usize| back.get(i).map_or(typed.len(), |b| b.0);
            let end = |i: usize| if i == 0 { 0 } else { back.get(i - 1).map_or(typed.len(), |b| b.1) };
            for l in &mut lines {
                (l.start, l.end) = (start(l.start), end(l.end).max(start(l.start)));
                for c in &mut l.clusters {
                    (c.start, c.end) = (start(c.start), end(c.end).max(start(c.start)));
                }
            }
        }
        Geometry { lines, line_height: size * 1.2 }
    }
}

/// For each byte of `typed` in capitals, the bytes of `typed` the
/// character it belongs to was typed as: its start and end.
fn typed_offsets(typed: &str) -> Vec<(usize, usize)> {
    let mut back = Vec::with_capacity(typed.len());
    for (i, c) in typed.char_indices() {
        let drawn: usize = c.to_uppercase().map(char::len_utf8).sum();
        back.extend(std::iter::repeat_n((i, i + c.len_utf8()), drawn));
    }
    back
}

/// How far past its box a style's shadow can fall on each side, in
/// pixels: its offset, and three times the blur's box radius.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pads {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Pads {
    fn of(style: &TextStyle) -> Self {
        let Some(s) = style.shadow.filter(|s| s.color.a > 0 && s.dx.is_finite() && s.dy.is_finite()) else { return Pads::default() };
        let spread = if s.blur.is_finite() { 3.0 * (s.blur.clamp(0.0, 200.0) / 2.0).round() } else { 0.0 };
        let side = |v: f32| (v.clamp(0.0, MAX_SIZE).round() + spread) as u32;
        Pads { left: side(-s.dx), top: side(-s.dy), right: side(s.dx), bottom: side(s.dy) }
    }
}

/// Draws `glyphs` (and the style's shadow) into a new `rw` by `rh`
/// pixmap whose top left pixel is at `ox`, `oy` in layout space. Text
/// shows only inside `clip` (left, top, right, bottom in the pixmap's
/// pixels); its shadow is of that text, wherever it falls. A gradient
/// runs across `across`, the text's box in the pixmap's pixels. None when
/// nothing would show.
#[allow(clippy::too_many_arguments)]
fn rasterise(fonts: &mut FontSystem, swash: &mut SwashCache, glyphs: &[Glyph], style: &TextStyle, across: Frame, ox: i32, oy: i32, rw: u32, rh: u32, clip: Clip) -> Option<Pixmap> {
    if glyphs.is_empty() || rw == 0 || rh == 0 {
        return None;
    }
    let mut pixmap = Pixmap::new(rw, rh)?;
    let (w, h) = (rw as usize, rh as usize);
    if let Some(shadow) = style.shadow.filter(|s| s.color.a > 0 && s.dx.is_finite() && s.dy.is_finite()) {
        let mut alpha = vec![0u8; w * h];
        let (dx, dy) = (shadow.dx.clamp(-1e5, 1e5).round() as i32, shadow.dy.clamp(-1e5, 1e5).round() as i32);
        let (sx, sy) = (ox - dx, oy - dy);
        let moved = (clip.0 + dx as i64, clip.1 + dy as i64, clip.2 + dx as i64, clip.3 + dy as i64);
        each_glyph_pixel(fonts, swash, glyphs, sx, sy, w, h, moved, |i, cov, _| {
            alpha[i] = over(alpha[i], cov);
        });
        let radius = if shadow.blur.is_finite() { (shadow.blur.clamp(0.0, 200.0) / 2.0).round() as usize } else { 0 };
        if radius > 0 {
            blur(&mut alpha, w, h, radius);
        }
        let c = shadow.color;
        for (px, &a) in pixmap.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&alpha) {
            if a > 0 {
                let a = mul(a, c.a);
                px.copy_from_slice(&[mul(c.r, a), mul(c.g, a), mul(c.b, a), a]);
            }
        }
    }
    let fill = style.fill;
    let solid = match fill {
        Paint::Solid(c) => Some(c),
        Paint::Gradient { .. } => None,
    };
    let data = pixmap.data_mut();
    each_glyph_pixel(fonts, swash, glyphs, ox, oy, w, h, clip, |i, cov, rgb| {
        let c = solid.unwrap_or_else(|| fill.at(across, (i % w) as f32 + 0.5, (i / w) as f32 + 0.5));
        let (r, g, b) = rgb.unwrap_or((c.r, c.g, c.b));
        let a = mul(cov, c.a);
        if a > 0 {
            let px = &mut data[i * 4..i * 4 + 4];
            let keep = 255 - a;
            px[0] = mul(r, a).saturating_add(mul(px[0], keep));
            px[1] = mul(g, a).saturating_add(mul(px[1], keep));
            px[2] = mul(b, a).saturating_add(mul(px[2], keep));
            px[3] = a.saturating_add(mul(px[3], keep));
        }
    });
    Some(pixmap)
}

/// A rectangle in a raster's pixels: left, top, right, bottom.
type Clip = (i64, i64, i64, i64);

/// Calls `f(index, coverage, colour)` for every pixel of every glyph that
/// falls in the `w` by `h` raster at `ox`, `oy` and inside `clip`; colour
/// is some for a colour glyph (emoji).
#[allow(clippy::too_many_arguments)]
fn each_glyph_pixel(fonts: &mut FontSystem, swash: &mut SwashCache, glyphs: &[Glyph], ox: i32, oy: i32, w: usize, h: usize, clip: Clip, mut f: impl FnMut(usize, u8, Option<(u8, u8, u8)>)) {
    for g in glyphs {
        let Some(image) = swash.get_image(fonts, g.key) else { continue };
        let p = image.placement;
        let left = g.x as i64 + p.left as i64 - ox as i64;
        let top = g.y as i64 - p.top as i64 - oy as i64;
        let (gw, gh) = (p.width as i64, p.height as i64);
        let bpp = match image.content {
            SwashContent::Mask => 1,
            SwashContent::Color => 4,
            SwashContent::SubpixelMask => continue,
        };
        if image.data.len() < (gw * gh * bpp) as usize {
            continue;
        }
        let x0 = left.max(0).max(clip.0);
        let x1 = (left + gw).min(w as i64).min(clip.2);
        let y0 = top.max(0).max(clip.1);
        let y1 = (top + gh).min(h as i64).min(clip.3);
        for y in y0..y1 {
            let row = (y - top) * gw;
            for x in x0..x1 {
                let s = ((row + x - left) * bpp) as usize;
                let i = y as usize * w + x as usize;
                if bpp == 1 {
                    let cov = image.data[s];
                    if cov > 0 {
                        f(i, cov, None);
                    }
                } else {
                    let d = &image.data[s..s + 4];
                    if d[3] > 0 {
                        f(i, d[3], Some((d[0], d[1], d[2])));
                    }
                }
            }
        }
    }
}

/// `a` times `b`, both 0 to 255, rounded.
pub(super) fn mul(a: u8, b: u8) -> u8 {
    let t = a as u32 * b as u32 + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// Coverage `b` over coverage `a`.
fn over(a: u8, b: u8) -> u8 {
    b.saturating_add(mul(a, 255 - b))
}

/// Three box blurs, near enough a Gaussian.
pub(super) fn blur(alpha: &mut [u8], w: usize, h: usize, radius: usize) {
    let mut tmp = vec![0u8; alpha.len()];
    for _ in 0..3 {
        for y in 0..h {
            box_pass(&alpha[y * w..(y + 1) * w], &mut tmp[y * w..(y + 1) * w], 1, w, radius);
        }
        let mut col = vec![0u8; h];
        let mut out = vec![0u8; h];
        for x in 0..w {
            for y in 0..h {
                col[y] = tmp[y * w + x];
            }
            box_pass(&col, &mut out, 1, h, radius);
            for y in 0..h {
                alpha[y * w + x] = out[y];
            }
        }
    }
}

/// One box blur of `n` samples `stride` apart, edges clear.
fn box_pass(src: &[u8], dst: &mut [u8], stride: usize, n: usize, r: usize) {
    let width = (2 * r + 1) as u32;
    let at = |i: isize| if i < 0 || i as usize >= n { 0 } else { src[i as usize * stride] as u32 };
    let mut sum: u32 = (0..=r as isize).map(at).sum();
    for i in 0..n {
        dst[i * stride] = ((sum + width / 2) / width) as u8;
        sum += at(i as isize + r as isize + 1);
        sum -= at(i as isize - r as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_without_the_weight_asked_for_gives_its_nearest() {
        let fonts = FontSystem::new();
        // The first installed family with a regular face, whatever this
        // computer has.
        let Some(family) = fonts.db().faces().find(|f| f.weight.0 == 400).and_then(|f| f.families.first().map(|(n, _)| n.clone())) else {
            println!("no fonts installed: skipped");
            return;
        };
        let weights: Vec<u16> = fonts.db().faces().filter(|f| f.families.iter().any(|(n, _)| *n == family)).map(|f| f.weight.0).collect();
        let got = nearest_weight(&fonts, &family, 450);
        assert!(weights.contains(&got), "{family}: {got} is one of {weights:?}");
        assert!(weights.iter().all(|w| w.abs_diff(450) >= got.abs_diff(450)));
        assert_eq!(nearest_weight(&fonts, "No Such Family Anywhere", 450), 450);
    }

    #[test]
    fn geometry_puts_every_character_where_it_is_drawn() {
        let mut t = Text::new();
        if !t.has_fonts() {
            return;
        }
        let style = TextStyle { size: 20.0, ..TextStyle::default() };
        let g = t.geometry("ab cd\n\nlast", &style, 400.0, 200.0);
        assert_eq!(g.lines.len(), 3, "{g:?}");
        assert_eq!((g.lines[0].start, g.lines[0].end, g.lines[1].start, g.lines[1].end, g.lines[2].start, g.lines[2].end), (0, 5, 6, 6, 7, 11));
        assert!(g.lines[1].top > g.lines[0].top && g.lines[2].top > g.lines[1].top);
        let c = &g.lines[0].clusters;
        assert!(c.windows(2).all(|w| w[1].x >= w[0].x), "left to right");
        // Wrapped: a narrow box makes more lines than paragraphs.
        let narrow = t.geometry("one two three four", &style, 60.0, 200.0);
        assert!(narrow.lines.len() > 1);
        assert!(narrow.lines.windows(2).all(|w| w[1].start >= w[0].end || w[1].start == w[0].end));
        // Centred and at the bottom.
        let c = TextStyle { align: Align::Center, valign: VAlign::Bottom, ..style };
        let g = t.geometry("x", &c, 400.0, 200.0);
        assert!(g.lines[0].x > 150.0 && g.lines[0].top > 150.0, "{g:?}");
    }

    #[test]
    fn mul_rounds_and_keeps_the_ends() {
        assert_eq!((mul(255, 255), mul(0, 255), mul(255, 128), mul(128, 128)), (255, 0, 128, 64));
        assert_eq!(over(128, 128), 192);
    }

    #[test]
    fn blur_spreads_a_dot_and_keeps_its_total_roughly() {
        let (w, h) = (21, 21);
        let mut a = vec![0u8; w * h];
        for y in 8..13 {
            for x in 8..13 {
                a[y * w + x] = 255;
            }
        }
        blur(&mut a, w, h, 2);
        assert!(a[10 * w + 10] > 100 && a[10 * w + 10] < 255);
        assert!(a[10 * w + 5] > 0);
        assert_eq!(a[0], 0);
        let total: u32 = a.iter().map(|&v| v as u32).sum();
        assert!((total as i64 - 25 * 255).abs() < 25 * 255 / 10, "{total}");
    }
}
