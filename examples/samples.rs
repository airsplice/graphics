//! Draw the samples to look at:
//! `cargo run --example samples -- <folder> [set] [theme] [seconds] [columns] [plate] [id]`
//! (all sets or themes when one is left out or `all`).
//!
//! Without an `id`, each set in each theme is one contact sheet, every
//! graphic with its name above it. Each graphic is drawn fully in; with
//! `seconds` (a number; anything else for none), that long into playing
//! it once (in, on air, out) instead, to see a moment of its animation.
//! `columns` is how many graphics go side by side (3): the sheet is 1920
//! pixels wide.
//!
//! `plate` is what the graphics are drawn over: `checker` (a grey
//! checkerboard, to see the alpha), or `bright` or `dark`, two pictures
//! made here that stand in for the video a graphic is keyed over: one
//! bright and busy, one dark. A lower third has to read over both.
//!
//! With an `id` (or `each` for every graphic), graphics are written one
//! to a file at the full 1920 by 1080, as `<Set>-<Theme>-<id>-<plate>.png`;
//! `both` as the plate writes one over each.

use airsplice_graphics::graphic::samples::{Set, sample};
use airsplice_graphics::graphic::text::NoData;
use airsplice_graphics::graphic::theme::THEMES;
use airsplice_graphics::graphic::{Align, Color, Frame, LayerKind, Paint, TextStyle};
use airsplice_graphics::playout::Playout;
use airsplice_graphics::render::scene::{Content, Drawn, Look, Scene};
use airsplice_graphics::render::{Picture, Renderer};

const W: u32 = 1920;
const H: u32 = 1080;

/// What graphics are drawn over: red, green and blue for every pixel of
/// the canvas.
type Plate = Vec<[f32; 3]>;

/// Numbers that look random and are the same every run.
struct Dice(u64);

impl Dice {
    /// From 0 up to 1.
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// A grey checkerboard.
fn checker() -> Plate {
    (0..W * H).map(|i| if ((i % W) / 48 + (i / W) / 48).is_multiple_of(2) { [90.0; 3] } else { [120.0; 3] }).collect()
}

/// A picture out of focus, as the back of a studio or a stadium is: soft
/// patches of colour over a slope of light, and small bright lights.
/// Bright, it is a daylight studio with strong colour and near-white
/// areas, the hardest thing to read a graphic over; dark, a night stadium
/// with a few lights.
fn plate(bright: bool) -> Plate {
    let mut dice = Dice(if bright { 7 } else { 99 });
    // Patches: where, how wide, what colour, how strong.
    let colours: &[[f32; 3]] = if bright {
        &[[255.0, 250.0, 240.0], [250.0, 200.0, 90.0], [90.0, 170.0, 250.0], [240.0, 90.0, 80.0], [120.0, 220.0, 150.0], [255.0, 255.0, 255.0], [200.0, 120.0, 230.0]]
    } else {
        &[[20.0, 40.0, 90.0], [70.0, 30.0, 80.0], [10.0, 60.0, 50.0], [90.0, 60.0, 20.0], [30.0, 30.0, 40.0]]
    };
    let patches: Vec<(f32, f32, f32, [f32; 3], f32)> = (0..26).map(|i| (dice.roll() * W as f32, dice.roll() * H as f32, 120.0 + dice.roll() * 420.0, colours[i % colours.len()], 0.5 + dice.roll() * 0.5)).collect();
    // Lights: small and hard edged, some of them in the lower third where
    // straps sit.
    let lights: Vec<(f32, f32, f32, f32)> = (0..if bright { 60 } else { 36 }).map(|_| (dice.roll() * W as f32, dice.roll() * H as f32, 6.0 + dice.roll() * 26.0, 0.4 + dice.roll() * 0.6)).collect();
    let mut out = Vec::with_capacity((W * H) as usize);
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32, y as f32);
            let slope = fy / H as f32;
            let mut c = if bright { [205.0 - 40.0 * slope, 212.0 - 30.0 * slope, 222.0 - 20.0 * slope] } else { [10.0 + 14.0 * slope, 12.0 + 12.0 * slope, 20.0 + 10.0 * slope] };
            for (px, py, r, colour, strength) in &patches {
                let d2 = ((fx - px) * (fx - px) + (fy - py) * (fy - py)) / (r * r);
                if d2 < 9.0 {
                    let k = (-d2).exp() * strength;
                    for i in 0..3 {
                        c[i] += (colour[i] - c[i]) * k;
                    }
                }
            }
            for (px, py, r, strength) in &lights {
                let d = ((fx - px) * (fx - px) + (fy - py) * (fy - py)).sqrt();
                if d < r + 2.0 {
                    let k = ((r + 2.0 - d) / 2.0).clamp(0.0, 1.0) * strength * if bright { 0.7 } else { 0.55 };
                    for v in &mut c {
                        *v += (255.0 - *v) * k;
                    }
                }
            }
            // Upright bands, as set pieces and crowds make: something
            // busy for an edge to get lost in.
            let band = ((fx / 37.0).sin() * (fx / 11.0 + fy / 190.0).sin()) * if bright { 16.0 } else { 7.0 };
            out.push(c.map(|v| (v + band).clamp(0.0, 255.0)));
        }
    }
    out
}

/// `p` over `bg`, opaque; `bg` is as large as `p` or one colour.
fn over(p: &Picture, bg: &[[f32; 3]]) -> image::RgbaImage {
    let mut rgba = image::RgbaImage::new(p.width, p.height);
    for (i, px) in rgba.pixels_mut().enumerate() {
        let b = bg[i % bg.len()];
        let s = &p.bgra[i * 4..i * 4 + 4];
        let a = s[3] as f32 / 255.0;
        let mix = |c: u8, b: f32| (c as f32 * a + b * (1.0 - a)) as u8;
        *px = image::Rgba([mix(s[2], b[0]), mix(s[1], b[1]), mix(s[0], b[2]), 255]);
    }
    rgba
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(args.first().cloned().unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).expect("the folder");
    let wanted = |n: usize, name: &str| args.get(n).is_none_or(|a| a.eq_ignore_ascii_case("all") || a.eq_ignore_ascii_case(name));
    let sets: Vec<Set> = Set::ALL.into_iter().filter(|s| wanted(1, s.label())).collect();
    let themes: Vec<_> = THEMES.iter().filter(|t| wanted(2, t.name)).collect();
    let at: Option<f64> = args.get(3).and_then(|a| a.parse().ok());
    let cols: u32 = args.get(4).and_then(|a| a.parse().ok()).filter(|c| (1..=6).contains(c)).unwrap_or(3);
    let plates: Vec<(&str, Plate)> = match args.get(5).map(|a| a.to_lowercase()).as_deref() {
        Some("bright") => vec![("bright", plate(true))],
        Some("dark") => vec![("dark", plate(false))],
        Some("both") => vec![("bright", plate(true)), ("dark", plate(false))],
        _ => vec![("checker", checker())],
    };
    let only = args.get(6).map(|a| a.to_lowercase());
    let mut renderer = Renderer::new();
    let (tw, label) = (W / cols, 28u32);
    let th = tw * 9 / 16;
    for set in &sets {
        for theme in &themes {
            let project = sample(*set, theme, W, H);
            let draw = |renderer: &mut Renderer, id: &str| {
                // A ticker has nothing to show as it comes in: one is drawn
                // as it is well into its run on air, with its band full.
                let runs = project.template(id).filter(|t| t.layers.iter().any(|l| matches!(l.kind, LayerKind::Ticker { .. })));
                let scene = match (at, runs) {
                    (Some(s), _) => Playout::rehearse(&project, id, None, &NoData, s, 13.0 * 3600.0),
                    (None, Some(t)) => {
                        let mut with = project.clone();
                        with.rundown.push(project.item_for(t));
                        let mut on = Playout::default();
                        on.take(&with, with.rundown.len() - 1, 0.0);
                        on.scene(&with, &NoData, 14.0, 13.0 * 3600.0)
                    }
                    (None, None) => Playout::still(&project, id, None, &NoData, 13.0 * 3600.0),
                };
                renderer.render(&scene, W, H)
            };
            // One graphic to a file, at full size.
            if let Some(only) = &only {
                for t in project.templates.iter().filter(|t| only == "each" || *only == t.id.to_lowercase()) {
                    let picture = draw(&mut renderer, &t.id);
                    for (name, plate) in &plates {
                        over(&picture, plate).save(dir.join(format!("{}-{}-{}-{name}.png", set.label(), theme.name, t.id))).expect("written");
                    }
                }
                continue;
            }
            let (name, plate) = &plates[0];
            let rows = (project.templates.len() as u32).div_ceil(cols);
            let mut sheet = image::RgbaImage::from_pixel(tw * cols, (th + label) * rows, image::Rgba([24, 24, 24, 255]));
            for (n, t) in project.templates.iter().enumerate() {
                let rgba = over(&draw(&mut renderer, &t.id), plate);
                let small = image::imageops::resize(&rgba, tw, th, image::imageops::FilterType::Triangle);
                let (x, y) = (((n as u32 % cols) * tw) as i64, ((n as u32 / cols) * (th + label)) as i64);
                image::imageops::overlay(&mut sheet, &small, x, y + label as i64);
                // Its name, drawn by the renderer at the strip's size.
                let style = TextStyle { font: "Barlow".into(), size: 18.0, fill: Paint::Solid(Color::WHITE), align: Align::Left, ..TextStyle::default() };
                let title = Scene { layers: vec![Drawn { frame: Frame { x: 8.0, y: 0.0, w: tw as f32 - 16.0, h: label as f32 }, content: Content::Text { text: format!("{} ({})", t.name, t.id), style }, look: Look::default() }] };
                image::imageops::overlay(&mut sheet, &over(&renderer.render(&title, tw, label), &[[24.0; 3]]), x, y);
            }
            let suffix = if *name == "checker" { String::new() } else { format!("-{name}") };
            sheet.save(dir.join(format!("{}-{}{suffix}.png", set.label(), theme.name))).expect("written");
        }
    }
}
