//! Draw a sample set in a theme as one contact sheet, each graphic fully in
//! over a grey checkerboard, to look at:
//! `cargo run --example samples -- <folder> [set] [theme]` (all of either
//! when left out).

use airsplice_graphics::graphic::samples::{Set, sample};
use airsplice_graphics::graphic::text::NoData;
use airsplice_graphics::graphic::theme::THEMES;
use airsplice_graphics::playout::Playout;
use airsplice_graphics::render::Renderer;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(args.first().cloned().unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).expect("the folder");
    let sets: Vec<Set> = Set::ALL.into_iter().filter(|s| args.get(1).is_none_or(|a| a.eq_ignore_ascii_case(s.label()))).collect();
    let themes: Vec<_> = THEMES.iter().filter(|t| args.get(2).is_none_or(|a| a.eq_ignore_ascii_case(t.name))).collect();
    let mut renderer = Renderer::new();
    let (tw, th) = (640u32, 360u32);
    for set in &sets {
        for theme in &themes {
            let project = sample(*set, theme, 1920, 1080);
            let cols = 3u32;
            let rows = (project.templates.len() as u32).div_ceil(cols);
            let mut sheet = image::RgbaImage::new(tw * cols, th * rows);
            for (n, t) in project.templates.iter().enumerate() {
                let scene = Playout::still(&project, &t.id, None, &NoData, 13.0 * 3600.0);
                let p = renderer.render(&scene, 1920, 1080);
                let mut rgba = image::RgbaImage::new(1920, 1080);
                for (i, px) in rgba.pixels_mut().enumerate() {
                    let (x, y) = (i as u32 % 1920, i as u32 / 1920);
                    let bg = if (x / 48 + y / 48) % 2 == 0 { 90.0 } else { 120.0 };
                    let s = &p.bgra[i * 4..i * 4 + 4];
                    let a = s[3] as f32 / 255.0;
                    let mix = |c: u8| (c as f32 * a + bg * (1.0 - a)) as u8;
                    *px = image::Rgba([mix(s[2]), mix(s[1]), mix(s[0]), 255]);
                }
                let small = image::imageops::resize(&rgba, tw, th, image::imageops::FilterType::Triangle);
                image::imageops::overlay(&mut sheet, &small, ((n as u32 % cols) * tw) as i64, ((n as u32 / cols) * th) as i64);
            }
            sheet.save(dir.join(format!("{}-{}.png", set.label(), theme.name))).expect("written");
        }
    }
}
