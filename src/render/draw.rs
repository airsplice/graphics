//! Drawing a scene: tiny-skia for shapes, gradients and pictures, cosmic-text
//! for text, into a premultiplied canvas turned into straight BGRA at the
//! end.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use std::sync::{Arc, Mutex, MutexGuard};

use rayon::prelude::*;
use tiny_skia::{FillRule, FilterQuality, GradientStop, IntSize, LinearGradient, Mask, Paint, PathBuilder, Pattern, Pixmap, Point, Rect, Shader, SpreadMode, Transform};

use super::scene::{Content, Drawn, Picture, Scene};
use super::text::{self, Text};
use crate::graphic::{self, Color, Fit, Form, Frame, Sizing, TextStyle};

/// Frames an unused picture is kept for.
const KEEP_FRAMES: u64 = 600;

/// How long a picture file's size and time are trusted before they are
/// looked at again: a stat for every image layer at every frame would be
/// file work on the thread that draws air.
const RECHECK: Duration = Duration::from_secs(1);
/// Coordinates beyond this are treated as nonsense and not drawn.
const FAR: f32 = 1e7;

pub struct Renderer {
    /// The fonts and the text laid out, shared with [`Measure`] so the
    /// window measures text with the very fonts it is drawn in. Locked for
    /// one text at a time.
    text: Arc<Mutex<Text>>,
    images: HashMap<PathBuf, Image>,
    canvas: Option<Pixmap>,
    mask: Option<Mask>,
    /// For keeping an outline inside its shape.
    inside: Option<Mask>,
    frame: u64,
    /// How often a picture file is looked at for a change.
    recheck: Duration,
}

/// A decoded picture, with what its file was when read.
struct Image {
    /// The file's modified time and size, none when it was not there.
    stamp: Option<(Option<SystemTime>, u64)>,
    /// When the stamp was last looked at.
    checked: Instant,
    /// None when the file would not decode.
    source: Option<Source>,
    used: u64,
}

enum Source {
    Raster(Pixmap),
    /// Drawn at the size it is shown, and kept at that size.
    Svg { tree: Box<resvg::usvg::Tree>, drawn: Option<Pixmap> },
}

/// The size a picture `w` by `h` is drawn at in `f`, fitted as `fit` says.
fn fitted(w: f32, h: f32, f: Frame, fit: Fit) -> (f32, f32) {
    match fit {
        Fit::Stretch => (f.w, f.h),
        Fit::Contain => {
            let s = (f.w / w).min(f.h / h);
            (w * s, h * s)
        }
        Fit::Cover => {
            let s = (f.w / w).max(f.h / h);
            (w * s, h * s)
        }
    }
}

/// Measures text as a [`Renderer`] draws it, with its fonts: where each
/// character goes, and the box text sized to itself takes. Cloning gives
/// another handle to the same fonts.
#[derive(Clone)]
pub struct Measure(Arc<Mutex<Text>>);

impl Measure {
    fn text(&self) -> MutexGuard<'_, Text> {
        // A panic while drawing leaves only caches half done.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The font families text can be drawn in.
    pub fn families(&self) -> Vec<String> {
        self.text().families()
    }

    /// The weights `family` comes in, lightest first.
    pub fn weights(&self, family: &str) -> Vec<u16> {
        self.text().weights(family)
    }

    /// Where `text` in `style`, drawn in a `w` by `h` box, puts each
    /// character.
    pub fn text_geometry(&self, text: &str, style: &crate::graphic::TextStyle, w: f32, h: f32) -> text::Geometry {
        self.text().geometry(text, style, w, h)
    }

    /// The box `text` takes in `frame` as its style sizes it: the frame
    /// itself unless it is sized to the text.
    pub fn text_frame(&self, text: &str, style: &TextStyle, frame: Frame) -> Frame {
        match self.text_size(text, style, frame.w) {
            Some(measured) => graphic::text_box(frame, style, measured),
            None => frame,
        }
    }

    /// The size text sized to itself needs (`w` the frame's width, for
    /// text wrapped to it); none for text in a fixed box.
    pub fn text_size(&self, text: &str, style: &TextStyle, w: f32) -> Option<(f32, f32)> {
        match style.sizing {
            Sizing::Fixed => None,
            Sizing::AutoWidth => Some(self.text().measure(text, style, None)),
            Sizing::AutoHeight => Some(self.text().measure(text, style, Some(w))),
        }
    }
}

impl Renderer {
    pub fn new() -> Self {
        Renderer { text: Arc::new(Mutex::new(Text::new())), images: HashMap::new(), canvas: None, mask: None, inside: None, frame: 0, recheck: RECHECK }
    }

    /// Measures text with this renderer's fonts, from any thread.
    pub fn measure(&self) -> Measure {
        Measure(self.text.clone())
    }

    /// Start again from nothing, after a panic part way through drawing,
    /// keeping the fonts' handle: what measures with it goes on doing so.
    pub fn reset(&mut self) {
        *self.measure().text() = Text::new();
        *self = Renderer { text: self.text.clone(), recheck: self.recheck, ..Renderer::new() };
    }

    /// The font families text can be drawn in.
    pub fn families(&self) -> Vec<String> {
        self.measure().families()
    }

    /// The weights `family` comes in, lightest first.
    pub fn weights(&self, family: &str) -> Vec<u16> {
        self.measure().weights(family)
    }

    /// Where `text` in `style`, drawn in a `w` by `h` box, puts each
    /// character.
    pub fn text_geometry(&mut self, text: &str, style: &crate::graphic::TextStyle, w: f32, h: f32) -> text::Geometry {
        self.measure().text_geometry(text, style, w, h)
    }

    /// The box `text` takes in `frame` as its style sizes it: the frame
    /// itself unless it is sized to the text.
    pub fn text_frame(&mut self, text: &str, style: &TextStyle, frame: Frame) -> Frame {
        self.measure().text_frame(text, style, frame)
    }

    /// The size text sized to itself needs (`w` the frame's width, for
    /// text wrapped to it); none for text in a fixed box.
    pub fn text_size(&mut self, text: &str, style: &TextStyle, w: f32) -> Option<(f32, f32)> {
        self.measure().text_size(text, style, w)
    }

    fn text(&self) -> MutexGuard<'_, Text> {
        self.text.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn render(&mut self, scene: &Scene, width: u32, height: u32) -> Picture {
        self.frame += 1;
        let picture = self.draw(scene, width, height).unwrap_or_else(|| Picture::clear(width, height));
        self.text().end_frame();
        let frame = self.frame;
        self.images.retain(|_, i| i.used + KEEP_FRAMES >= frame);
        picture
    }

    fn draw(&mut self, scene: &Scene, width: u32, height: u32) -> Option<Picture> {
        if scene.layers.is_empty() {
            return None;
        }
        let mut canvas = match self.canvas.take() {
            Some(c) if c.width() == width && c.height() == height => c,
            _ => Pixmap::new(width, height)?,
        };
        canvas.data_mut().fill(0);
        let mut drew = false;
        for layer in &scene.layers {
            drew |= self.layer(&mut canvas, layer);
        }
        let picture = drew.then(|| to_bgra(&canvas));
        self.canvas = Some(canvas);
        picture
    }

    /// Draws one layer; false when it was skipped.
    fn layer(&mut self, canvas: &mut Pixmap, layer: &Drawn) -> bool {
        // A line's frame can be flat: it reaches as far as its width either side.
        let line = match &layer.content {
            Content::Shape { form, stroke, .. } if form.is_line() => Some(stroke.map_or(0.0, |s| if s.width.is_finite() { s.width.clamp(0.0, FAR) } else { 0.0 }) / 2.0 + 1.0),
            _ => None,
        };
        let raw = layer.frame;
        let reach = match line {
            Some(p) => Frame { x: raw.x - p, y: raw.y - p, w: raw.w + p * 2.0, h: raw.h + p * 2.0 },
            None => raw,
        };
        let Some(mut f) = sane_frame(reach) else { return false };
        if line.is_some() && !(raw.w >= 0.0 && raw.h >= 0.0) {
            return false;
        }
        let mut look = layer.look;
        // Text sized to itself: its own box, and a wipe across that.
        if let Content::Text { text, style } = &layer.content
            && !style.sizing.is_fixed()
        {
            let Some(b) = sane_frame(self.text_frame(text, style, f)) else { return false };
            look.clip = look.clip.map(|c| Frame { x: b.x + (c.x - f.x) / f.w * b.w, y: b.y + (c.y - f.y) / f.h * b.h, w: c.w / f.w * b.w, h: c.h / f.h * b.h });
            f = b;
        }
        let (dx, dy, s) = (look.dx, look.dy, look.scale);
        if !(dx.is_finite() && dy.is_finite() && dx.abs() < FAR && dy.abs() < FAR && s.is_finite() && s > 0.0 && s < 1e4) {
            return false;
        }
        if look.opacity.is_nan() || look.opacity <= 0.0 {
            return false;
        }
        let opacity = look.opacity.min(1.0);
        let (cx, cy) = (f.x + f.w / 2.0, f.y + f.h / 2.0);
        let transform = Transform::from_row(s, 0.0, 0.0, s, cx * (1.0 - s) + dx, cy * (1.0 - s) + dy);
        let (cw, ch) = (canvas.width() as f32, canvas.height() as f32);
        // Everything a layer draws is inside its frame: skip it off canvas.
        let visible = Rect::from_xywh(cx + dx - f.w * s / 2.0, cy + dy - f.h * s / 2.0, f.w * s, f.h * s).and_then(|r| r.intersect(&Rect::from_xywh(0.0, 0.0, cw, ch)?));
        let Some(visible) = visible else { return false };
        let mut use_mask = false;
        if let Some(clip) = look.clip {
            let Some(c) = sane_frame(clip).and_then(|c| Rect::from_xywh(c.x, c.y, c.w, c.h)) else { return false };
            let Some(c) = c.intersect(&visible) else { return false };
            if c.width() < 1.0 / 256.0 || c.height() < 1.0 / 256.0 {
                return false;
            }
            if !(c.left() <= visible.left() && c.top() <= visible.top() && c.right() >= visible.right() && c.bottom() >= visible.bottom()) {
                let Some(mask) = self.clip_mask(canvas.width(), canvas.height(), c) else { return false };
                self.mask = Some(mask);
                use_mask = true;
            }
        }
        let mask = if use_mask { self.mask.as_ref() } else { None };
        let max = (canvas.width().saturating_mul(2), canvas.height().saturating_mul(2));
        let blit = Blit { transform, opacity, mask, crisp: s == 1.0, dx, dy };
        match &layer.content {
            Content::Shape { form, fill, radius, stroke } => shape(canvas, &mut self.inside, if line.is_some() { raw } else { f }, *form, *fill, *radius, *stroke, &blit),
            Content::Image { path, fit } => {
                if let Some(pixmap) = image(&mut self.images, self.frame, self.recheck, path, f, *fit) {
                    picture(canvas, f, pixmap, *fit, &blit);
                }
            }
            Content::Text { text, style } => {
                let mut t = self.text.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(r) = t.block(text, style, f.w, f.h, max) {
                    // The text is cut at its box already; the shadow may
                    // fall outside it.
                    let (x, y) = (f.x + r.x as f32, f.y + r.y as f32);
                    blit.draw(canvas, &r.pixmap, x, y, Frame { x, y, w: r.pixmap.width() as f32, h: r.pixmap.height() as f32 });
                }
            }
            Content::Ticker { items, separator, style, speed, elapsed } => ticker(canvas, &mut self.text.lock().unwrap_or_else(|e| e.into_inner()), f, items, separator, style, *speed, *elapsed, max, &blit),
        }
        true
    }

    /// A mask letting through `clip` (canvas pixels), reusing the last one.
    fn clip_mask(&mut self, w: u32, h: u32, clip: Rect) -> Option<Mask> {
        let mut mask = match self.mask.take() {
            Some(m) if m.width() == w && m.height() == h => m,
            _ => Mask::new(w, h)?,
        };
        mask.clear();
        mask.fill_path(&PathBuilder::from_rect(clip), FillRule::Winding, true, Transform::identity());
        Some(mask)
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

/// A frame with finite, positive size, its numbers kept in reach; none
/// for one that cannot be drawn.
fn sane_frame(f: Frame) -> Option<Frame> {
    let ok = [f.x, f.y, f.w, f.h].iter().all(|v| v.is_finite()) && f.w > 0.0 && f.h > 0.0 && f.x.abs() < FAR && f.y.abs() < FAR;
    ok.then(|| Frame { w: f.w.min(FAR), h: f.h.min(FAR), ..f })
}

/// How a layer goes onto the canvas.
struct Blit<'a> {
    transform: Transform,
    opacity: f32,
    mask: Option<&'a Mask>,
    /// Unscaled: pixmaps go on whole pixels, unfiltered, staying sharp.
    crisp: bool,
    dx: f32,
    dy: f32,
}

impl Blit<'_> {
    /// Draws a pixmap with its top left at `x`, `y` (layer space), only
    /// inside `within`.
    fn draw(&self, canvas: &mut Pixmap, pixmap: &Pixmap, x: f32, y: f32, within: Frame) {
        let (x, y, quality) = if self.crisp { ((x + self.dx).round() - self.dx, (y + self.dy).round() - self.dy, FilterQuality::Nearest) } else { (x, y, FilterQuality::Bilinear) };
        let Some(area) = Rect::from_xywh(x, y, pixmap.width() as f32, pixmap.height() as f32).and_then(|r| r.intersect(&Rect::from_xywh(within.x, within.y, within.w, within.h)?)) else { return };
        let paint = Paint { shader: Pattern::new(pixmap.as_ref(), SpreadMode::Pad, quality, self.opacity, Transform::from_translate(x, y)), ..Paint::default() };
        canvas.fill_rect(area, &paint, self.transform, self.mask);
    }
}

fn color(c: Color, opacity: f32) -> tiny_skia::Color {
    let mut color = tiny_skia::Color::from_rgba8(c.r, c.g, c.b, 255);
    color.set_alpha((c.a as f32 / 255.0 * opacity).clamp(0.0, 1.0));
    color
}

/// A rectangle with corners rounded by `r`.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let rect = Rect::from_xywh(x, y, w, h)?;
    let r = if r.is_finite() { r.clamp(0.0, w.min(h) / 2.0) } else { 0.0 };
    if r < 0.01 {
        return Some(PathBuilder::from_rect(rect));
    }
    // Control point distance for a quarter circle from cubics.
    let k = r * 0.552_284_8;
    let (l, t, rt, b) = (x, y, x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(l + r, t);
    p.line_to(rt - r, t);
    p.cubic_to(rt - r + k, t, rt, t + r - k, rt, t + r);
    p.line_to(rt, b - r);
    p.cubic_to(rt, b - r + k, rt - r + k, b, rt - r, b);
    p.line_to(l + r, b);
    p.cubic_to(l + r - k, b, l, b - r + k, l, b - r);
    p.line_to(l, t + r);
    p.cubic_to(l, t + r - k, l + r - k, t, l + r, t);
    p.close();
    p.finish()
}

/// A paint as a shader across `f`.
fn shader(paint: graphic::Paint, f: Frame, opacity: f32) -> Shader<'static> {
    match paint {
        graphic::Paint::Solid(c) => Shader::SolidColor(color(c, opacity)),
        graphic::Paint::Gradient { from, to, angle } => {
            let a = if angle.is_finite() { angle.to_radians() } else { 0.0 };
            let (cos, sin) = (a.cos(), a.sin());
            // Half the frame's extent along the gradient's direction.
            let half = ((f.w * cos.abs() + f.h * sin.abs()) / 2.0).max(0.5);
            let (cx, cy) = (f.x + f.w / 2.0, f.y + f.h / 2.0);
            let stops = vec![GradientStop::new(0.0, color(from, opacity)), GradientStop::new(1.0, color(to, opacity))];
            LinearGradient::new(Point::from_xy(cx - cos * half, cy - sin * half), Point::from_xy(cx + cos * half, cy + sin * half), stops, SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(color(from, opacity)))
        }
    }
}

/// A shape's outline as a path: its edge, or a line's length.
fn form_path(form: Form, f: Frame, radius: f32) -> Option<tiny_skia::Path> {
    match form {
        Form::Rectangle => rounded(f.x, f.y, f.w, f.h, radius),
        Form::Ellipse => PathBuilder::from_oval(Rect::from_xywh(f.x, f.y, f.w, f.h)?),
        _ => {
            let pts = form.points(f)?;
            let mut p = PathBuilder::new();
            let (first, rest) = pts.split_first()?;
            p.move_to(first.0, first.1);
            for q in rest {
                p.line_to(q.0, q.1);
            }
            if !form.is_line() {
                p.close();
            }
            p.finish()
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn shape(canvas: &mut Pixmap, inside: &mut Option<Mask>, f: Frame, form: Form, fill: graphic::Paint, radius: f32, stroke: Option<graphic::Stroke>, blit: &Blit) {
    let radius = if radius.is_finite() { radius.clamp(0.0, f.w.min(f.h) / 2.0) } else { 0.0 };
    let Some(path) = form_path(form, f, radius) else { return };
    let stroke = stroke.filter(|s| s.width.is_finite() && s.width > 0.0);
    if form.is_line() {
        // A line is its outline, centred on it.
        let Some(s) = stroke else { return };
        let paint = Paint { shader: shader(s.paint, f, blit.opacity), ..Paint::default() };
        canvas.stroke_path(&path, &paint, &tiny_skia::Stroke { width: s.width.min(FAR), ..tiny_skia::Stroke::default() }, blit.transform, blit.mask);
        return;
    }
    canvas.fill_path(&path, &Paint { shader: shader(fill, f, blit.opacity), ..Paint::default() }, FillRule::Winding, blit.transform, blit.mask);
    let Some(stroke) = stroke else { return };
    let paint = Paint { shader: shader(stroke.paint, f, blit.opacity), ..Paint::default() };
    let half = f.w.min(f.h) / 2.0;
    if stroke.width >= half - 0.01 {
        // The outline meets in the middle: it covers the whole shape.
        canvas.fill_path(&path, &paint, FillRule::Winding, blit.transform, blit.mask);
        return;
    }
    let sw = stroke.width;
    match form {
        // Inset by half the width, so it stays inside.
        Form::Rectangle | Form::Ellipse => {
            let inset = Frame { x: f.x + sw / 2.0, y: f.y + sw / 2.0, w: f.w - sw, h: f.h - sw };
            let Some(inner) = form_path(form, inset, (radius - sw / 2.0).max(0.0)) else { return };
            canvas.stroke_path(&inner, &paint, &tiny_skia::Stroke { width: sw, ..tiny_skia::Stroke::default() }, blit.transform, blit.mask);
        }
        // Twice as wide on the edge, the outer half masked off.
        _ => {
            let (w, h) = (canvas.width(), canvas.height());
            let mut m = match inside.take() {
                Some(m) if m.width() == w && m.height() == h => m,
                _ => match Mask::new(w, h) {
                    Some(m) => m,
                    None => return,
                },
            };
            match blit.mask {
                Some(clip) => m.data_mut().copy_from_slice(clip.data()),
                None => m.data_mut().fill(255),
            }
            m.intersect_path(&path, FillRule::Winding, true, blit.transform);
            let join = tiny_skia::Stroke { width: sw * 2.0, line_join: tiny_skia::LineJoin::Miter, miter_limit: 10.0, ..tiny_skia::Stroke::default() };
            canvas.stroke_path(&path, &paint, &join, blit.transform, Some(&m));
            *inside = Some(m);
        }
    }
}

/// The decoded picture at `path`, read again when the file changes; none
/// when it is missing or will not decode.
/// The picture at `path`, read again when the file changes, to draw in
/// `f`; none when it is missing or will not decode. An SVG is drawn at the
/// size it is shown.
fn image<'a>(images: &'a mut HashMap<PathBuf, Image>, frame: u64, recheck: Duration, path: &Path, f: Frame, fit: Fit) -> Option<&'a Pixmap> {
    if images.get(path).is_none_or(|i| i.checked.elapsed() >= recheck) {
        let stamp = std::fs::metadata(path).ok().map(|m| (m.modified().ok(), m.len()));
        match images.get_mut(path) {
            Some(i) if i.stamp == stamp => i.checked = Instant::now(),
            _ => {
                let source = match stamp {
                    None => None,
                    Some(_) if is_svg(path) => svg(path).map(|tree| Source::Svg { tree: Box::new(tree), drawn: None }),
                    Some(_) => decode(path).map(Source::Raster),
                };
                images.insert(path.to_owned(), Image { stamp, checked: Instant::now(), source, used: frame });
            }
        }
    }
    let image = images.get_mut(path)?;
    image.used = frame;
    match image.source.as_mut()? {
        Source::Raster(p) => Some(p),
        Source::Svg { tree, drawn } => {
            let size = tree.size();
            let (dw, dh) = fitted(size.width(), size.height(), f, fit);
            let (w, h) = ((dw.round() as u32).clamp(1, 8192), (dh.round() as u32).clamp(1, 8192));
            if drawn.as_ref().is_none_or(|p| p.width() != w || p.height() != h) {
                *drawn = draw_svg(tree, w, h);
            }
            drawn.as_ref()
        }
    }
}

fn is_svg(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"))
}

/// Text in SVGs is drawn in the system's fonts, loaded once.
fn svg_fonts() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            std::sync::Arc::new(db)
        })
        .clone()
}

fn svg(path: &Path) -> Option<resvg::usvg::Tree> {
    let bytes = std::fs::read(path).ok()?;
    let options = resvg::usvg::Options { resources_dir: path.parent().map(Path::to_path_buf), fontdb: svg_fonts(), ..Default::default() };
    match resvg::usvg::Tree::from_data(&bytes, &options) {
        Ok(t) => Some(t),
        Err(e) => {
            log::warn!("cannot read the picture {}: {e}", path.display());
            None
        }
    }
}

/// An SVG drawn `w` by `h`, premultiplied as the canvas is.
fn draw_svg(tree: &resvg::usvg::Tree, w: u32, h: u32) -> Option<Pixmap> {
    let size = tree.size();
    let mut p = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut p.as_mut());
    Pixmap::from_vec(p.take(), IntSize::from_wh(w, h)?)
}

fn decode(path: &Path) -> Option<Pixmap> {
    let decoded = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode();
    let rgba = match decoded {
        Ok(d) => d.into_rgba8(),
        Err(e) => {
            log::warn!("cannot read the picture {}: {e}", path.display());
            return None;
        }
    };
    let (w, h) = rgba.dimensions();
    let mut data = rgba.into_raw();
    data.par_chunks_exact_mut(4).for_each(|p| {
        let a = p[3] as u32;
        if a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    });
    Pixmap::from_vec(data, IntSize::from_wh(w, h)?)
}

fn picture(canvas: &mut Pixmap, f: Frame, pixmap: &Pixmap, fit: Fit, blit: &Blit) {
    let (iw, ih) = (pixmap.width() as f32, pixmap.height() as f32);
    let (dw, dh) = fitted(iw, ih, f, fit);
    let (sx, sy) = (dw / iw, dh / ih);
    let (x, y) = (f.x + (f.w - dw) / 2.0, f.y + (f.h - dh) / 2.0);
    let Some(area) = Rect::from_xywh(x, y, dw, dh).and_then(|r| r.intersect(&Rect::from_xywh(f.x, f.y, f.w, f.h)?)) else { return };
    let exact = blit.crisp && sx == 1.0 && sy == 1.0 && (x + blit.dx).fract() == 0.0 && (y + blit.dy).fract() == 0.0;
    let quality = if exact { FilterQuality::Nearest } else { FilterQuality::Bilinear };
    let paint = Paint { shader: Pattern::new(pixmap.as_ref(), SpreadMode::Pad, quality, blit.opacity, Transform::from_row(sx, 0.0, 0.0, sy, x, y)), ..Paint::default() };
    canvas.fill_rect(area, &paint, blit.transform, blit.mask);
}

/// Items scrolling right to left through the frame: item, separator, item,
/// separator, and round again; the first item starts at the right edge.
#[allow(clippy::too_many_arguments)]
fn ticker(canvas: &mut Pixmap, text: &mut Text, f: Frame, items: &[String], separator: &str, style: &TextStyle, speed: f32, elapsed: f64, max: (u32, u32), blit: &Blit) {
    let Some(size) = text::size(style) else { return };
    let items: Vec<&str> = items.iter().map(String::as_str).filter(|i| !i.trim().is_empty()).collect();
    if items.is_empty() {
        return;
    }
    let sep_w = if separator.is_empty() { 0.0 } else { separator_width(text, separator, style, f.h, max) };
    let widths: Vec<f32> = items.iter().map(|i| text.width(i, style, f.h, max)).collect();
    let cycle: f64 = widths.iter().map(|w| (w + sep_w) as f64).sum();
    let offset = elapsed * speed as f64;
    if cycle.is_nan() || cycle < 1.0 || !offset.is_finite() {
        return;
    }
    let (left, right) = (f.x as f64, (f.x + f.w) as f64);
    let start = right - offset;
    if start >= right {
        return;
    }
    // Whole cycles already gone past the left edge.
    let gone = if start + cycle < left { ((left - start) / cycle).floor() - 1.0 } else { 0.0 };
    let mut x = start + gone.max(0.0) * cycle;
    let slack = size as f64 * 2.0;
    // Enough pieces to cross the frame, whatever their widths.
    let mut budget = 100_000;
    'cycles: while x < right {
        for (item, &w) in items.iter().zip(&widths) {
            for (piece, w) in [(*item, w), (separator, sep_w)] {
                if x >= right || budget == 0 {
                    break 'cycles;
                }
                budget -= 1;
                if w > 0.0
                    && x + w as f64 + slack > left
                    && let Some(r) = text.line(piece, style, f.h, max)
                {
                    // Cut at the frame's sides, where it scrolls in and
                    // out; above and below, its shadow may fall outside.
                    let y = f.y + r.y as f32;
                    blit.draw(canvas, &r.pixmap, (x as f32) + r.x as f32, y, Frame { y, h: r.pixmap.height() as f32, ..f });
                }
                x += w as f64;
            }
        }
    }
}

/// A separator's advance; one of only spaces still takes room.
fn separator_width(text: &mut Text, separator: &str, style: &TextStyle, h: f32, max: (u32, u32)) -> f32 {
    if !separator.trim().is_empty() {
        return text.width(separator, style, h, max);
    }
    // Spaces have no ink to draw but do have width: measure between marks.
    let marked = format!("|{separator}|");
    (text.width(&marked, style, h, max) - text.width("||", style, h, max)).max(0.0)
}

/// Premultiplied RGBA to straight BGRA.
fn to_bgra(canvas: &Pixmap) -> Picture {
    let (w, h) = (canvas.width(), canvas.height());
    let mut bgra = vec![0u8; w as usize * h as usize * 4];
    let row = w as usize * 4;
    bgra.par_chunks_mut(row).zip(canvas.data().par_chunks(row)).for_each(|(out, src)| {
        for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
            let a = p[3];
            if a == 255 {
                o.copy_from_slice(&[p[2], p[1], p[0], 255]);
            } else if a > 0 {
                let a32 = a as u32;
                let un = |c: u8| ((c as u32 * 255 + a32 / 2) / a32).min(255) as u8;
                o.copy_from_slice(&[un(p[2]), un(p[1]), un(p[0]), a]);
            }
        }
    });
    Picture { width: w, height: h, bgra }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, MutexGuard, OnceLock};

    use super::*;
    use crate::graphic::{Align, Paint as Fill, Shadow, Stroke, VAlign};
    use crate::render::scene::Look;

    /// One renderer for every test: loading the system's fonts is slow.
    fn renderer() -> MutexGuard<'static, Renderer> {
        static R: OnceLock<Mutex<Renderer>> = OnceLock::new();
        // Files are looked at every time here: tests edit them in place.
        R.get_or_init(|| Mutex::new(Renderer { recheck: Duration::ZERO, ..Renderer::new() })).lock().unwrap_or_else(|e| e.into_inner())
    }

    const RED: Color = Color { r: 255, g: 0, b: 0, a: 255 };
    const BLUE: Color = Color { r: 0, g: 0, b: 255, a: 255 };

    fn frame(x: f32, y: f32, w: f32, h: f32) -> Frame {
        Frame { x, y, w, h }
    }

    fn layer(frame: Frame, content: Content) -> Drawn {
        Drawn { frame, content, look: Look::default() }
    }

    fn solid(c: Color) -> Content {
        Content::Shape { form: Form::Rectangle, fill: Fill::Solid(c), radius: 0.0, stroke: None }
    }

    fn render(layers: Vec<Drawn>, w: u32, h: u32) -> Picture {
        renderer().render(&Scene { layers }, w, h)
    }

    fn px(p: &Picture, x: u32, y: u32) -> [u8; 4] {
        let i = (y * p.width + x) as usize * 4;
        p.bgra[i..i + 4].try_into().unwrap()
    }

    /// Bounding box of pixels with any alpha: (left, top, right, bottom),
    /// inclusive.
    fn ink(p: &Picture) -> Option<(u32, u32, u32, u32)> {
        let mut b: Option<(u32, u32, u32, u32)> = None;
        for y in 0..p.height {
            for x in 0..p.width {
                if px(p, x, y)[3] > 0 {
                    b = Some(b.map_or((x, y, x, y), |(l, t, r, bt)| (l.min(x), t.min(y), r.max(x), bt.max(y))));
                }
            }
        }
        b
    }

    /// Alpha-weighted centre of the ink.
    fn ink_centre(p: &Picture) -> (f32, f32) {
        let (mut sx, mut sy, mut sum) = (0.0, 0.0, 0.0);
        for y in 0..p.height {
            for x in 0..p.width {
                let a = px(p, x, y)[3] as f32;
                sx += a * x as f32;
                sy += a * y as f32;
                sum += a;
            }
        }
        (sx / sum, sy / sum)
    }

    fn has_fonts() -> bool {
        let ok = renderer().text().has_fonts();
        if !ok {
            println!("no system font found: text test skipped");
        }
        ok
    }

    fn style(size: f32, align: Align, valign: VAlign) -> TextStyle {
        TextStyle { size, align, valign, ..TextStyle::default() }
    }

    #[test]
    fn empty_scene_is_clear() {
        let p = render(vec![], 8, 4);
        assert_eq!((p.width, p.height, p.bgra.len()), (8, 4, 128));
        assert!(p.bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn solid_shape_is_straight_bgra_inside_and_clear_outside() {
        let p = render(vec![layer(frame(10.0, 10.0, 20.0, 10.0), solid(RED))], 40, 30);
        assert_eq!(px(&p, 15, 15), [0, 0, 255, 255]);
        assert_eq!(px(&p, 29, 19), [0, 0, 255, 255]);
        assert_eq!(px(&p, 9, 15), [0, 0, 0, 0]);
        assert_eq!(px(&p, 30, 15), [0, 0, 0, 0]);
        assert_eq!(px(&p, 15, 20), [0, 0, 0, 0]);
        assert_eq!(ink(&p), Some((10, 10, 29, 19)));
    }

    #[test]
    fn layers_go_bottom_first_source_over() {
        let mut top = layer(frame(0.0, 0.0, 10.0, 10.0), solid(BLUE));
        top.look.opacity = 0.5;
        let p = render(vec![layer(frame(0.0, 0.0, 10.0, 10.0), solid(RED)), top], 10, 10);
        let [b, g, r, a] = px(&p, 5, 5);
        assert_eq!((g, a), (0, 255));
        assert!((b as i32 - 128).abs() <= 1 && (r as i32 - 127).abs() <= 1, "{b} {r}");
    }

    #[test]
    fn opacity_scales_alpha_and_keeps_the_color() {
        let mut l = layer(frame(0.0, 0.0, 10.0, 10.0), solid(RED));
        l.look.opacity = 0.5;
        let [b, g, r, a] = px(&render(vec![l], 10, 10), 5, 5);
        assert!((a as i32 - 128).abs() <= 1, "alpha {a}");
        assert_eq!((b, g), (0, 0));
        assert!(r >= 253, "red {r}");
        // The color's own alpha multiplies too.
        let mut l = layer(frame(0.0, 0.0, 10.0, 10.0), solid(Color { a: 128, ..RED }));
        l.look.opacity = 0.5;
        let a = px(&render(vec![l], 10, 10), 5, 5)[3];
        assert!((a as i32 - 64).abs() <= 1, "alpha {a}");
    }

    #[test]
    fn opacity_zero_and_empty_clip_skip_the_layer() {
        let mut l = layer(frame(0.0, 0.0, 10.0, 10.0), solid(RED));
        l.look.opacity = 0.0;
        assert!(render(vec![l.clone()], 10, 10).bgra.iter().all(|&b| b == 0));
        l.look.opacity = 1.0;
        l.look.clip = Some(frame(2.0, 2.0, 0.0, 5.0));
        assert!(render(vec![l.clone()], 10, 10).bgra.iter().all(|&b| b == 0));
        l.look.clip = Some(frame(20.0, 20.0, 5.0, 5.0));
        assert!(render(vec![l], 10, 10).bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn gradient_runs_along_its_angle() {
        let g = |angle| Content::Shape { form: Form::Rectangle, fill: Fill::Gradient { from: RED, to: BLUE, angle }, radius: 0.0, stroke: None };
        let p = render(vec![layer(frame(0.0, 0.0, 100.0, 50.0), g(0.0))], 100, 50);
        let (l, r) = (px(&p, 1, 25), px(&p, 98, 25));
        assert!(l[2] > 240 && l[0] < 15, "left {l:?}");
        assert!(r[0] > 240 && r[2] < 15, "right {r:?}");
        assert_eq!(px(&p, 50, 1), px(&p, 50, 48));
        let p = render(vec![layer(frame(0.0, 0.0, 100.0, 50.0), g(90.0))], 100, 50);
        let (t, b) = (px(&p, 50, 0), px(&p, 50, 49));
        assert!(t[2] > 230 && b[0] > 230, "top {t:?} bottom {b:?}");
        assert_eq!(px(&p, 1, 25), px(&p, 98, 25));
    }

    #[test]
    fn radius_rounds_the_corners_and_stroke_stays_inside() {
        let c = Content::Shape { form: Form::Rectangle, fill: Fill::Solid(RED), radius: 1000.0, stroke: Some(Stroke { paint: Fill::Solid(BLUE), width: 4.0 }) };
        let p = render(vec![layer(frame(10.0, 10.0, 40.0, 20.0), c)], 60, 40);
        // Radius clamped to 10: the corner is clear, the middle filled.
        assert_eq!(px(&p, 10, 10)[3], 0);
        assert_eq!(px(&p, 30, 20), [0, 0, 255, 255]);
        // Stroke inside the frame: blue at the edge, nothing past it.
        assert_eq!(px(&p, 30, 11), [255, 0, 0, 255]);
        assert_eq!(px(&p, 30, 9)[3], 0);
        assert_eq!(ink(&p).map(|b| (b.1, b.3)), Some((10, 29)));
    }

    #[test]
    fn clip_limits_drawing_in_canvas_space() {
        let mut l = layer(frame(0.0, 0.0, 40.0, 10.0), solid(RED));
        l.look.clip = Some(frame(10.0, 0.0, 10.0, 10.0));
        l.look.dx = 5.0;
        let p = render(vec![l], 40, 10);
        assert_eq!(ink(&p), Some((10, 0, 19, 9)));
    }

    #[test]
    fn dx_and_dy_move_the_layer() {
        let mut l = layer(frame(0.0, 0.0, 10.0, 10.0), solid(RED));
        l.look.dx = 7.0;
        l.look.dy = 3.0;
        assert_eq!(ink(&render(vec![l], 30, 20)), Some((7, 3, 16, 12)));
    }

    #[test]
    fn scale_shrinks_about_the_centre() {
        let mut l = layer(frame(10.0, 10.0, 20.0, 20.0), solid(RED));
        l.look.scale = 0.5;
        assert_eq!(ink(&render(vec![l], 40, 40)), Some((15, 15, 24, 24)));
    }

    #[test]
    fn odd_input_does_not_panic() {
        let nan = f32::NAN;
        let odd = [frame(nan, 0.0, 10.0, 10.0), frame(0.0, 0.0, -5.0, 10.0), frame(0.0, 0.0, 0.0, 0.0), frame(-1e30, -1e30, 1e30, 1e30), frame(0.0, 0.0, f32::INFINITY, 10.0), frame(0.0, 0.0, 1e9, 1e9)];
        let mut layers = Vec::new();
        for f in odd {
            layers.push(layer(f, Content::Shape { form: Form::Rectangle, fill: Fill::Gradient { from: RED, to: BLUE, angle: nan }, radius: nan, stroke: Some(Stroke { paint: Fill::Solid(BLUE), width: nan }) }));
            layers.push(layer(f, Content::Text { text: String::new(), style: TextStyle::default() }));
            layers.push(layer(f, Content::Text { text: "Hi".into(), style: TextStyle { size: nan, ..TextStyle::default() } }));
            layers.push(layer(f, Content::Text { text: "Hi".into(), style: TextStyle { size: 1e9, shadow: Some(Shadow { color: RED, dx: nan, dy: 1e9, blur: 1e9 }), ..TextStyle::default() } }));
            layers.push(layer(f, Content::Image { path: "/nonexistent/picture.png".into(), fit: Fit::Cover }));
            layers.push(layer(f, Content::Ticker { items: vec!["a".into(), String::new()], separator: String::new(), style: TextStyle::default(), speed: nan, elapsed: f64::INFINITY }));
            layers.push(layer(f, Content::Ticker { items: vec!["a".into()], separator: " ".into(), style: TextStyle::default(), speed: 1e30, elapsed: 1e30 }));
        }
        let mut weird = layer(frame(0.0, 0.0, 10.0, 10.0), solid(RED));
        weird.look = Look { dx: nan, dy: 0.0, scale: nan, opacity: nan, clip: Some(frame(nan, nan, nan, nan)) };
        layers.push(weird);
        let mut weird = layer(frame(0.0, 0.0, 10.0, 10.0), solid(RED));
        weird.look = Look { dx: 0.0, dy: 0.0, scale: -1.0, opacity: 7.0, clip: None };
        layers.push(weird);
        for (w, h) in [(0, 0), (0, 10), (10, 0), (64, 32)] {
            let p = render(layers.clone(), w, h);
            assert_eq!(p.bgra.len(), w as usize * h as usize * 4);
        }
    }

    /// A picture `w` by `h`, left half red and right half blue, written as
    /// a PNG to a fresh temporary file.
    fn png(name: &str, w: u32, h: u32) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-render-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let img = image::RgbaImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) });
        img.save(&path).unwrap();
        path
    }

    #[test]
    fn images_fit_contain_cover_and_stretch() {
        let path = png("fit.png", 20, 10);
        let draw = |fit| render(vec![layer(frame(0.0, 0.0, 40.0, 40.0), Content::Image { path: path.clone(), fit })], 40, 40);
        // Contain: 40 by 20, centred vertically.
        let p = draw(Fit::Contain);
        assert_eq!(ink(&p), Some((0, 10, 39, 29)));
        assert_eq!(px(&p, 5, 20), [0, 0, 255, 255]);
        assert_eq!(px(&p, 35, 20), [255, 0, 0, 255]);
        // Cover: 80 by 40 centred, cut to the frame: the middle of the
        // picture, red on the left, blue on the right.
        let p = draw(Fit::Cover);
        assert_eq!(ink(&p), Some((0, 0, 39, 39)));
        assert_eq!(px(&p, 5, 5), [0, 0, 255, 255]);
        assert_eq!(px(&p, 35, 35), [255, 0, 0, 255]);
        // Stretch: the whole frame, the halves 20 wide.
        let p = draw(Fit::Stretch);
        assert_eq!(ink(&p), Some((0, 0, 39, 39)));
        assert_eq!(px(&p, 17, 2), [0, 0, 255, 255]);
        assert_eq!(px(&p, 22, 37), [255, 0, 0, 255]);
    }

    #[test]
    fn svg_pictures_draw_sharp_at_the_size_shown() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-draw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("halves.svg");
        // 20 by 10: red on the left, blue on the right.
        std::fs::write(&path, r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="10" height="10" fill="#f00"/><rect x="10" width="10" height="10" fill="#00f"/></svg>"##).unwrap();
        let draw = |fit, w: f32| render(vec![layer(frame(0.0, 0.0, w, w), Content::Image { path: path.clone(), fit })], w as u32, w as u32);
        let p = draw(Fit::Contain, 40.0);
        assert_eq!(ink(&p), Some((0, 10, 39, 29)));
        assert_eq!((px(&p, 5, 20), px(&p, 35, 20)), ([0, 0, 255, 255], [255, 0, 0, 255]));
        // Ten times larger: drawn at that size, so the edge between the
        // halves stays a hard one.
        let p = draw(Fit::Contain, 400.0);
        assert_eq!((px(&p, 198, 200), px(&p, 201, 200)), ([0, 0, 255, 255], [255, 0, 0, 255]));
        std::fs::write(&path, b"<svg broken").unwrap();
        assert!(draw(Fit::Contain, 40.0).bgra.iter().all(|&b| b == 0));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn an_edited_image_reloads_and_a_missing_one_draws_nothing() {
        let path = png("edit.png", 4, 4);
        let draw = || render(vec![layer(frame(0.0, 0.0, 4.0, 4.0), Content::Image { path: path.clone(), fit: Fit::Stretch })], 4, 4);
        assert_eq!(px(&draw(), 0, 0), [0, 0, 255, 255]);
        // A different size, so the edit shows even within the same second.
        image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 255, 0, 255])).save(&path).unwrap();
        assert_eq!(px(&draw(), 0, 0), [0, 255, 0, 255]);
        std::fs::write(&path, b"not a picture").unwrap();
        assert!(draw().bgra.iter().all(|&b| b == 0));
        std::fs::remove_file(&path).unwrap();
        assert!(draw().bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn a_picture_file_is_looked_at_once_in_a_while_and_not_at_every_frame() {
        let path = png("stamped.png", 4, 4);
        let scene = Scene { layers: vec![layer(frame(0.0, 0.0, 4.0, 4.0), Content::Image { path: path.clone(), fit: Fit::Stretch })] };
        let mut r = Renderer::new();
        assert_eq!(px(&r.render(&scene, 4, 4), 0, 0), [0, 0, 255, 255]);
        // Changed on disk: not seen at the next frame, the file's stamp
        // being trusted for a while, nor was the file touched to find out.
        image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 255, 0, 255])).save(&path).unwrap();
        assert_eq!(px(&r.render(&scene, 4, 4), 0, 0), [0, 0, 255, 255]);
        r.recheck = Duration::ZERO;
        assert_eq!(px(&r.render(&scene, 4, 4), 0, 0), [0, 255, 0, 255], "seen once it is looked at again");
        // A file that is not there is not looked for at every frame either.
        std::fs::remove_file(&path).unwrap();
        r.recheck = RECHECK;
        assert_eq!(px(&r.render(&scene, 4, 4), 0, 0), [0, 255, 0, 255]);
        r.recheck = Duration::ZERO;
        assert!(r.render(&scene, 4, 4).bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn text_draws_inside_its_frame_only() {
        if !has_fonts() {
            return;
        }
        let f = frame(20.0, 10.0, 100.0, 30.0);
        let long = "A very long line of text that wraps and overflows the frame many times over";
        let p = render(vec![layer(f, Content::Text { text: long.into(), style: style(24.0, Align::Left, VAlign::Top) })], 160, 60);
        let (l, t, r, b) = ink(&p).expect("text draws");
        assert!(l >= 20 && t >= 10 && r < 120 && b < 40, "{:?}", (l, t, r, b));
        assert!(r > 80, "wraps to the frame width {r}");
    }

    #[test]
    fn text_sized_to_itself_keeps_to_one_line_pinned_by_its_alignment() {
        if !has_fonts() {
            return;
        }
        // A frame too narrow for the text: sized to it, it does not wrap or cut.
        let f = frame(100.0, 20.0, 40.0, 40.0);
        let text = "Wider than the frame";
        let draw = |align| {
            let s = TextStyle { sizing: Sizing::AutoWidth, ..style(24.0, align, VAlign::Middle) };
            render(vec![layer(f, Content::Text { text: text.into(), style: s })], 400, 80)
        };
        let (l, t, r, b) = ink(&draw(Align::Left)).expect("text draws");
        assert!(l >= 100 && r > 200 && b - t < 40, "one line from the left {:?}", (l, t, r, b));
        let (cx, _) = ink_centre(&draw(Align::Center));
        assert!((cx - 120.0).abs() < 6.0, "centred on the frame's centre {cx}");
        let (.., r, _) = ink(&draw(Align::Right)).unwrap();
        assert!((r as f32 - 140.0).abs() < 4.0, "ending at its right {r}");
        // The box the renderer gives matches.
        let s = TextStyle { sizing: Sizing::AutoWidth, ..style(24.0, Align::Left, VAlign::Middle) };
        let b = renderer().text_frame(text, &s, f);
        assert!(b.x == f.x && b.w > 100.0 && b.h < 40.0, "{b:?}");
        // Wrapped to the width, as high as its lines.
        let s = TextStyle { sizing: Sizing::AutoHeight, ..s };
        let b = renderer().text_frame(text, &s, f);
        assert!(b.w == f.w && b.h > 60.0, "{b:?}");
    }

    #[test]
    fn every_form_fills_its_frame_and_a_line_is_its_outline() {
        let f = frame(10.0, 10.0, 80.0, 60.0);
        let shape = |form| layer(f, Content::Shape { form, fill: Fill::Solid(RED), radius: 0.0, stroke: None });
        // An ellipse: the middle, not the corners.
        let p = render(vec![shape(Form::Ellipse)], 100, 80);
        assert_eq!(px(&p, 50, 40)[3], 255);
        assert_eq!(px(&p, 12, 12)[3], 0);
        assert_eq!(ink(&p), Some((10, 10, 89, 69)));
        // A triangle, point up, its base the frame's bottom.
        let p = render(vec![shape(Form::Polygon { sides: 3 })], 100, 80);
        assert_eq!((px(&p, 50, 14)[3], px(&p, 14, 14)[3], px(&p, 12, 68)[3]), (255, 0, 255));
        // A star's middle, not its notches.
        let p = render(vec![shape(Form::Star { points: 5, inner: 0.4 })], 100, 80);
        assert_eq!(px(&p, 50, 42)[3], 255);
        // A parallelogram leaning right: its top left and bottom right clear.
        let p = render(vec![shape(Form::Parallelogram { slant: 20.0 })], 100, 80);
        assert_eq!((px(&p, 12, 12)[3], px(&p, 87, 67)[3], px(&p, 50, 40)[3]), (0, 0, 255));
        // A line: nothing without an outline, its outline from corner to corner.
        assert!(render(vec![shape(Form::Line { flip: false })], 100, 80).bgra.iter().all(|&b| b == 0));
        let line = layer(f, Content::Shape { form: Form::Line { flip: true }, fill: Fill::Solid(RED), radius: 0.0, stroke: Some(Stroke { paint: Fill::Solid(BLUE), width: 4.0 }) });
        let p = render(vec![line], 100, 80);
        assert_eq!(px(&p, 50, 40), [255, 0, 0, 255], "blue across the middle");
        assert_eq!(px(&p, 12, 12)[3], 0, "not the other diagonal");
        // Flat: a frame with no height.
        let flat = layer(frame(10.0, 40.0, 80.0, 0.0), Content::Shape { form: Form::Line { flip: false }, fill: Fill::Solid(RED), radius: 0.0, stroke: Some(Stroke { paint: Fill::Solid(BLUE), width: 4.0 }) });
        let p = render(vec![flat], 100, 80);
        assert_eq!(ink(&p), Some((10, 38, 89, 41)), "level, as wide as its outline");
    }

    #[test]
    fn outlines_take_gradients_and_stay_inside_any_form() {
        let f = frame(10.0, 10.0, 80.0, 60.0);
        let stroke = Stroke { paint: Fill::Gradient { from: RED, to: BLUE, angle: 0.0 }, width: 6.0 };
        for form in [Form::Rectangle, Form::Polygon { sides: 6 }, Form::Parallelogram { slant: 10.0 }] {
            let p = render(vec![layer(f, Content::Shape { form, fill: Fill::Solid(Color { a: 0, ..RED }), radius: 0.0, stroke: Some(stroke) })], 100, 80);
            let (l, t, r, b) = ink(&p).expect("an outline");
            assert!(l >= 10 && t >= 10 && r <= 89 && b <= 69, "{form:?} inside: {:?}", (l, t, r, b));
            // Redder on the left, bluer on the right.
            let row = (t + b) / 2;
            let left = (0..100).map(|x| px(&p, x, row)).find(|q| q[3] > 0).unwrap();
            let right = (0..100).rev().map(|x| px(&p, x, row)).find(|q| q[3] > 0).unwrap();
            assert!(left[2] > left[0] && right[0] > right[2], "{form:?}: {left:?} {right:?}");
        }
    }

    #[test]
    fn text_aligns_in_its_frame() {
        if !has_fonts() {
            return;
        }
        let f = frame(0.0, 0.0, 200.0, 100.0);
        let draw = |align, valign| render(vec![layer(f, Content::Text { text: "Hello".into(), style: style(24.0, align, valign) })], 200, 100);
        let (cx, cy) = ink_centre(&draw(Align::Center, VAlign::Middle));
        assert!((cx - 100.0).abs() < 6.0 && (cy - 50.0).abs() < 8.0, "centre {cx} {cy}");
        let (l, ..) = ink(&draw(Align::Left, VAlign::Top)).unwrap();
        let (.., r, b) = ink(&draw(Align::Right, VAlign::Bottom)).unwrap();
        assert!(l < 6 && r > 192 && b > 85, "{l} {r} {b}");
    }

    #[test]
    fn text_color_alpha_and_shadow() {
        if !has_fonts() {
            return;
        }
        let f = frame(0.0, 0.0, 120.0, 60.0);
        let plain = TextStyle { fill: graphic::Paint::Solid(Color { a: 128, ..RED }), ..style(40.0, Align::Left, VAlign::Top) };
        let p = render(vec![layer(f, Content::Text { text: "I".into(), style: plain.clone() })], 120, 60);
        let max_a = p.bgra.as_chunks::<4>().0.iter().map(|c| c[3]).max().unwrap();
        assert!((max_a as i32 - 128).abs() <= 2, "alpha {max_a}");
        let shadowed = TextStyle { shadow: Some(Shadow { color: BLUE, dx: 10.0, dy: 0.0, blur: 0.0 }), ..plain };
        let s = render(vec![layer(f, Content::Text { text: "I".into(), style: shadowed })], 120, 60);
        let (pl, _, pr, _) = ink(&p).unwrap();
        let (sl, _, sr, _) = ink(&s).unwrap();
        assert_eq!(sl, pl);
        assert!(sr >= pr + 9, "shadow to the right: {pr} {sr}");
        assert_eq!(px(&s, sr, 20)[0], 255, "shadow is blue");
    }

    #[test]
    fn text_takes_a_gradient_across_its_box() {
        if !has_fonts() {
            return;
        }
        let f = frame(0.0, 0.0, 400.0, 80.0);
        let fill = graphic::Paint::Gradient { from: RED, to: BLUE, angle: 0.0 };
        let text = TextStyle { fill, ..style(60.0, Align::Left, VAlign::Top) };
        let p = render(vec![layer(f, Content::Text { text: "IIIIIIIIIIIIIIIIIIII".into(), style: text.clone() })], 400, 80);
        let (l, _, r, _) = ink(&p).unwrap();
        let reddest = |x: u32| (0..80).map(|y| px(&p, x, y)).filter(|c| c[3] > 200).map(|c| c[2] as i32 - c[0] as i32).max();
        let left = (l..l + 20).filter_map(reddest).max().unwrap();
        let right = (r - 20..=r).filter_map(reddest).min().unwrap();
        assert!(left > 150 && right < -50, "red on the left ({left}), towards blue on the right ({right})");
        // A solid paint is as it was.
        let solid = render(vec![layer(f, Content::Text { text: "I".into(), style: TextStyle { fill: graphic::Paint::Solid(RED), ..text } })], 400, 80);
        assert!(solid.bgra.as_chunks::<4>().0.iter().filter(|c| c[3] == 255).all(|c| c[2] == 255 && c[0] == 0));
    }

    /// Rows (top, bottom) where a pixel is mostly `channel` (0 blue, 2 red).
    fn rows_of(p: &Picture, channel: usize) -> Option<(u32, u32)> {
        let rows: Vec<u32> = p.bgra.as_chunks::<4>().0.iter().enumerate().filter(|(_, c)| c[3] > 40 && c[channel] > 200 && c[2 - channel] < 60).map(|(i, _)| i as u32 / p.width).collect();
        Some((*rows.iter().min()?, *rows.iter().max()?))
    }

    #[test]
    fn a_shadow_falls_past_its_box_and_the_text_is_still_cut() {
        if !has_fonts() {
            return;
        }
        // Text filling its box to the bottom, a shadow 12 pixels below.
        let f = frame(10.0, 10.0, 100.0, 40.0);
        let shadow = Some(Shadow { color: BLUE, dx: 0.0, dy: 12.0, blur: 0.0 });
        let text = TextStyle { fill: graphic::Paint::Solid(RED), shadow, ..style(40.0, Align::Left, VAlign::Bottom) };
        let p = render(vec![layer(f, Content::Text { text: "Hg".into(), style: text.clone() })], 140, 90);
        let (_, red_bottom) = rows_of(&p, 2).expect("red text");
        let (_, blue_bottom) = rows_of(&p, 0).expect("blue shadow");
        assert!(red_bottom < 50, "the text is cut at its box: {red_bottom}");
        assert!(blue_bottom >= 55, "the shadow falls below it: {blue_bottom}");
        // Text overflowing its box: what is cut casts no shadow either.
        let long = TextStyle { valign: VAlign::Top, ..text.clone() };
        let p = render(vec![layer(f, Content::Text { text: "One\nTwo\nThree\nFour".into(), style: long })], 140, 90);
        let (_, blue_bottom) = rows_of(&p, 0).expect("blue shadow");
        assert!(blue_bottom < 50 + 12 + 2, "the shadow of the visible text only: {blue_bottom}");
        // A ticker: the shadow falls below the band, the sides still cut.
        let band = frame(20.0, 10.0, 100.0, 30.0);
        let ticker = Content::Ticker { items: vec!["Hg Hg Hg Hg Hg Hg".into()], separator: String::new(), style: TextStyle { size: 30.0, ..text }, speed: 100.0, elapsed: 2.0 };
        let p = render(vec![layer(band, ticker)], 140, 90);
        let (_, blue_bottom) = rows_of(&p, 0).expect("blue shadow");
        let (l, _, r, _) = ink(&p).expect("ink");
        assert!(blue_bottom >= 42, "below the band: {blue_bottom}");
        assert!(l >= 20 && r < 120, "inside the band's sides: {l} {r}");
    }

    #[test]
    fn weight_and_family_change_the_text() {
        if !has_fonts() {
            return;
        }
        let f = frame(0.0, 0.0, 300.0, 60.0);
        let coverage = |style: TextStyle| render(vec![layer(f, Content::Text { text: "Weight".into(), style })], 300, 60).bgra.as_chunks::<4>().0.iter().map(|c| c[3] as u32).sum::<u32>();
        let regular = coverage(style(40.0, Align::Left, VAlign::Top));
        let bold = coverage(TextStyle { weight: 900, ..style(40.0, Align::Left, VAlign::Top) });
        assert!(bold > regular * 11 / 10, "bold {bold} regular {regular}");
        // A family that is not installed falls back to one that is.
        let missing = coverage(TextStyle { font: "No Such Family 12345".into(), ..style(40.0, Align::Left, VAlign::Top) });
        assert!(missing > 0);
    }

    fn ticker_at(elapsed: f64) -> Picture {
        let content = Content::Ticker { items: vec!["One".into(), "Two".into()], separator: " | ".into(), style: style(20.0, Align::Left, VAlign::Middle), speed: 100.0, elapsed };
        render(vec![layer(frame(50.0, 10.0, 200.0, 30.0), content)], 300, 50)
    }

    #[test]
    fn ticker_starts_at_the_right_edge_and_moves_left() {
        if !has_fonts() {
            return;
        }
        assert_eq!(ink(&ticker_at(0.0)), None);
        let (l1, t, r1, b) = ink(&ticker_at(0.5)).expect("ink after half a second");
        assert!(l1 >= 200 && r1 < 250 && t >= 10 && b < 40, "{:?}", (l1, t, r1, b));
        let (l2, ..) = ink(&ticker_at(0.8)).unwrap();
        assert!((l1 as i32 - l2 as i32 - 30).abs() <= 1, "moves 30 px: {l1} {l2}");
        // Long after, it fills the frame and stays clipped to it.
        let (l, _, r, _) = ink(&ticker_at(1000.0)).unwrap();
        assert!((50..70).contains(&l) && (231..250).contains(&r), "{l} {r}");
    }

    #[test]
    fn ticker_repeats_seamlessly() {
        if !has_fonts() {
            return;
        }
        let r = renderer();
        let st = style(20.0, Align::Left, VAlign::Middle);
        let max = (600, 100);
        let mut t = r.text();
        let cycle = ["One", "Two"].iter().map(|i| t.width(i, &st, 30.0, max)).sum::<f32>() + 2.0 * separator_width(&mut t, " | ", &st, 30.0, max);
        drop(t);
        drop(r);
        // A whole number of cycles later, after it has filled the frame,
        // the picture is the same.
        let t = 10.0;
        let a = ticker_at(t);
        let b = ticker_at(t + 3.0 * cycle as f64 / 100.0);
        let diff = a.bgra.iter().zip(&b.bgra).filter(|(x, y)| x.abs_diff(**y) > 8).count();
        assert!(diff < 40, "{diff} bytes differ");
    }

    #[test]
    fn ticker_with_no_items_draws_nothing() {
        let content = Content::Ticker { items: vec![], separator: " | ".into(), style: TextStyle::default(), speed: 100.0, elapsed: 5.0 };
        assert!(render(vec![layer(frame(0.0, 0.0, 100.0, 30.0), content)], 100, 30).bgra.iter().all(|&b| b == 0));
    }

    /// Times for typical scenes at 1080p:
    /// `cargo test --lib render::draw::tests::timings -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn timings() {
        let (w, h) = (1920, 1080);
        let mut r = Renderer::new();
        let path = {
            let dir = std::env::temp_dir().join(format!("airsplice-graphics-render-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("full.png");
            image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])).save(&path).unwrap();
            path
        };
        let name = TextStyle { size: 56.0, weight: 700, shadow: Some(Shadow { color: Color::BLACK, dx: 2.0, dy: 2.0, blur: 6.0 }), ..TextStyle::default() };
        let lower = vec![
            layer(frame(100.0, 860.0, 900.0, 140.0), Content::Shape { form: Form::Rectangle, fill: Fill::Gradient { from: Color { r: 20, g: 40, b: 120, a: 255 }, to: Color { r: 20, g: 40, b: 120, a: 0 }, angle: 0.0 }, radius: 12.0, stroke: None }),
            layer(frame(130.0, 870.0, 840.0, 70.0), Content::Text { text: "Jane Example".into(), style: name }),
            layer(frame(130.0, 940.0, 840.0, 50.0), Content::Text { text: "Correspondent, somewhere".into(), style: TextStyle { size: 36.0, ..TextStyle::default() } }),
        ];
        let mut sliding = lower.clone();
        for l in &mut sliding {
            l.look.dx = 0.0;
        }
        let image = vec![layer(frame(0.0, 0.0, w as f32, h as f32), Content::Image { path, fit: Fit::Cover })];
        let items: Vec<String> = (1..=10).map(|i| format!("Headline number {i}: something happened today")).collect();
        let ticker = |t: f64| vec![
            layer(frame(0.0, 1000.0, w as f32, 60.0), solid(Color { r: 0, g: 0, b: 0, a: 200 })),
            layer(frame(0.0, 1000.0, w as f32, 60.0), Content::Ticker { items: items.clone(), separator: "   •   ".into(), style: TextStyle { size: 36.0, ..TextStyle::default() }, speed: 120.0, elapsed: t }),
        ];
        let time = |label: &str, r: &mut Renderer, scene: &dyn Fn(usize) -> Vec<Drawn>| {
            let first = std::time::Instant::now();
            r.render(&Scene { layers: scene(0) }, w, h);
            let first = first.elapsed();
            let n = 60;
            let start = std::time::Instant::now();
            for i in 1..=n {
                r.render(&Scene { layers: scene(i) }, w, h);
            }
            println!("{label}: first {:.2} ms, then {:.2} ms a frame", first.as_secs_f64() * 1e3, start.elapsed().as_secs_f64() * 1e3 / n as f64);
        };
        time("empty", &mut r, &|_| vec![]);
        time("lower third", &mut r, &|_| lower.clone());
        time("lower third sliding, fading and wiping in", &mut r, &|i| {
            let mut s = sliding.clone();
            for l in &mut s {
                l.look.dx = -(60 - i as i32) as f32 * 10.0;
                l.look.opacity = i as f32 / 60.0;
                l.look.clip = Some(frame(100.0, 0.0, 15.0 * i as f32, 1080.0));
            }
            s
        });
        time("full screen image", &mut r, &|_| image.clone());
        time("ticker", &mut r, &|i| ticker(i as f64 / 60.0 + 30.0));
    }
}
