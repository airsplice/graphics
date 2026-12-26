//! Syphon (macOS): other apps on this Mac take the picture from a server.

use super::Sink;
use crate::render::Picture;

pub struct Syphon(airsplice_syphon::Server);

impl Syphon {
    pub fn start(name: &str) -> anyhow::Result<Syphon> {
        Ok(Syphon(airsplice_syphon::Server::start(name)?))
    }
}

impl Sink for Syphon {
    fn picture(&mut self, p: &Picture, _: bool, _: f64, _: std::time::Instant) {
        self.0.publish(p.width, p.height, &p.bgra);
    }
}
