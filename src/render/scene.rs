//! What to draw: the layers showing at one moment, each resolved (its
//! placeholders filled, its clock read, its ticker's items listed) and
//! with how its animation has it now. Playout builds a scene each frame;
//! the renderer draws it.

use std::path::PathBuf;

use crate::graphic::{Fit, Form, Frame, Paint, Shadow, Stroke, TextStyle};

/// The layers showing, bottom first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub layers: Vec<Drawn>,
}

/// A layer as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Its box on the canvas, in pixels, before `look` moves it.
    pub frame: Frame,
    pub content: Content,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// Text already filled in, wrapped to the frame's width and aligned in
    /// it.
    /// Text already filled in, in its box as `style.sizing` makes it.
    Text { text: String, style: TextStyle },
    /// A shape, over its shadow when it has one.
    Shape { form: Form, fill: Paint, radius: f32, stroke: Option<Stroke>, shadow: Option<Shadow> },
    Image { path: PathBuf, fit: Fit },
    /// Items scrolling right to left, one after another with `separator`
    /// between, repeating: the first item starts at the frame's right edge
    /// when `elapsed` is 0 and moves `speed` pixels a second. One line,
    /// clipped to the frame.
    Ticker { items: Vec<String>, separator: String, style: TextStyle, speed: f32, elapsed: f64 },
}

/// How an animation has a layer at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Moved by, in pixels.
    pub dx: f32,
    pub dy: f32,
    /// Scaled about the frame's centre.
    pub scale: f32,
    /// 0 to 1, multiplying the colors' own alpha.
    pub opacity: f32,
    /// Only what falls inside this box (canvas pixels, after `dx`/`dy`
    /// are applied to the layer but not to the box) is drawn.
    pub clip: Option<Frame>,
}

impl Default for Look {
    fn default() -> Self {
        Look { dx: 0.0, dy: 0.0, scale: 1.0, opacity: 1.0, clip: None }
    }
}

/// A drawn frame: BGRA, rows packed, top row first, straight (not
/// premultiplied) alpha, as Syphon, Spout, OMT and GPUI take it.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl Picture {
    pub fn clear(width: u32, height: u32) -> Self {
        Picture { width, height, bgra: vec![0; width as usize * height as usize * 4] }
    }

    /// Whether any pixel is less than opaque.
    pub fn has_alpha(&self) -> bool {
        self.bgra.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
    }

    /// Its alpha as a grey picture, opaque: white where it is solid, black
    /// where it is clear, for switchers that key from a separate signal.
    pub fn key(&self) -> Picture {
        let mut bgra = vec![0u8; self.bgra.len()];
        for (out, p) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(self.bgra.as_chunks::<4>().0) {
            *out = [p[3], p[3], p[3], 255];
        }
        Picture { width: self.width, height: self.height, bgra }
    }

    /// Its color on black, opaque: the fill a key goes with.
    pub fn fill(&self) -> Picture {
        let mut bgra = vec![0u8; self.bgra.len()];
        for (out, p) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(self.bgra.as_chunks::<4>().0) {
            let a = p[3] as u32;
            *out = [(p[0] as u32 * a / 255) as u8, (p[1] as u32 * a / 255) as u8, (p[2] as u32 * a / 255) as u8, 255];
        }
        Picture { width: self.width, height: self.height, bgra }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_and_key_split_a_picture() {
        let p = Picture { width: 2, height: 1, bgra: vec![200, 100, 50, 128, 10, 20, 30, 0] };
        assert!(p.has_alpha());
        assert_eq!(p.key().bgra, vec![128, 128, 128, 255, 0, 0, 0, 255]);
        assert_eq!(p.fill().bgra, vec![100, 50, 25, 255, 0, 0, 0, 255]);
        assert!(!Picture { width: 1, height: 1, bgra: vec![0, 0, 0, 255] }.has_alpha());
    }
}
