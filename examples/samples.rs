//! Draw a sample set in a theme as one contact sheet, each graphic over a
//! grey checkerboard with its name above it, to look at:
//! `cargo run --example samples -- <folder> [set] [theme] [seconds] [columns]`
//! (all sets or themes when one is left out or `all`). Each graphic is
//! drawn fully in; with `seconds`, that long into playing it once (in, on
//! air, out) instead, to see a moment of its animation. `columns` is how
//! many graphics go side by side (3): the sheet is 1920 pixels wide.

use airsplice_graphics::graphic::samples::{Set, sample};
use airsplice_graphics::graphic::text::NoData;
use airsplice_graphics::graphic::theme::THEMES;
use airsplice_graphics::graphic::{Align, Color, Frame, Paint, TextStyle};
use airsplice_graphics::playout::Playout;
use airsplice_graphics::render::scene::{Content, Drawn, Look, Scene};
use airsplice_graphics::render::{Picture, Renderer};

/// `p` over `bg(x, y)`, opaque.
fn over(p: &Picture, w: u32, h: u32, bg: impl Fn(u32, u32) -> f32) -> image::RgbaImage {
    let mut rgba = image::RgbaImage::new(w, h);
    for (i, px) in rgba.pixels_mut().enumerate() {
        let b = bg(i as u32 % w, i as u32 / w);
        let s = &p.bgra[i * 4..i * 4 + 4];
        let a = s[3] as f32 / 255.0;
        let mix = |c: u8| (c as f32 * a + b * (1.0 - a)) as u8;
        *px = image::Rgba([mix(s[2]), mix(s[1]), mix(s[0]), 255]);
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
    let mut renderer = Renderer::new();
    let (tw, label) = (1920 / cols, 28u32);
    let th = tw * 9 / 16;
    for set in &sets {
        for theme in &themes {
            let project = sample(*set, theme, 1920, 1080);
            let rows = (project.templates.len() as u32).div_ceil(cols);
            let mut sheet = image::RgbaImage::from_pixel(tw * cols, (th + label) * rows, image::Rgba([24, 24, 24, 255]));
            for (n, t) in project.templates.iter().enumerate() {
                let scene = match at {
                    Some(s) => Playout::rehearse(&project, &t.id, None, &NoData, s, 13.0 * 3600.0),
                    None => Playout::still(&project, &t.id, None, &NoData, 13.0 * 3600.0),
                };
                let rgba = over(&renderer.render(&scene, 1920, 1080), 1920, 1080, |x, y| if (x / 48 + y / 48) % 2 == 0 { 90.0 } else { 120.0 });
                let small = image::imageops::resize(&rgba, tw, th, image::imageops::FilterType::Triangle);
                let (x, y) = (((n as u32 % cols) * tw) as i64, ((n as u32 / cols) * (th + label)) as i64);
                image::imageops::overlay(&mut sheet, &small, x, y + label as i64);
                // Its name, drawn by the renderer at the strip's size.
                let style = TextStyle { size: 18.0, fill: Paint::Solid(Color::WHITE), align: Align::Left, ..TextStyle::default() };
                let name = Scene { layers: vec![Drawn { frame: Frame { x: 8.0, y: 0.0, w: tw as f32 - 16.0, h: label as f32 }, content: Content::Text { text: format!("{} ({})", t.name, t.id), style }, look: Look::default() }] };
                image::imageops::overlay(&mut sheet, &over(&renderer.render(&name, tw, label), tw, label, |_, _| 24.0), x, y);
            }
            sheet.save(dir.join(format!("{}-{}.png", set.label(), theme.name))).expect("written");
        }
    }
}
