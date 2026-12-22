//! The one clock everything on air is timed by: seconds since the app
//! started, from the computer's monotonic clock. The window stamps what the
//! user does with it, remote listeners stamp what arrives, and the render
//! thread builds each picture's scene at the time it reads, so all three
//! agree on when a take happened and how far in its animation is.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Cloning gives another reader of the same clock.
#[derive(Clone)]
pub struct Clock {
    epoch: Instant,
    /// A clock that stands where it was last set, for tests: its time, and
    /// its time of day.
    set: Option<Arc<Mutex<(f64, f64)>>>,
}

impl Default for Clock {
    fn default() -> Self {
        Clock::new()
    }
}

impl Clock {
    /// A clock starting now, at 0.
    pub fn new() -> Self {
        Clock { epoch: Instant::now(), set: None }
    }

    /// A clock that stands at `now` until it is set again: tests choose
    /// the times things happen at.
    pub fn standing(now: f64) -> Self {
        Clock { epoch: Instant::now(), set: Some(Arc::new(Mutex::new((now, 0.0)))) }
    }

    /// Move a standing clock to `now`. A running clock is left alone.
    pub fn set(&self, now: f64) {
        if let Some(set) = &self.set {
            set.lock().unwrap_or_else(|e| e.into_inner()).0 = now;
        }
    }

    /// Seconds since the app started.
    pub fn now(&self) -> f64 {
        match &self.set {
            Some(set) => set.lock().unwrap_or_else(|e| e.into_inner()).0,
            None => self.epoch.elapsed().as_secs_f64(),
        }
    }

    /// The time of day, in seconds since local midnight, for clocks.
    pub fn local(&self) -> f64 {
        match &self.set {
            Some(set) => set.lock().unwrap_or_else(|e| e.into_inner()).1,
            None => local_time(),
        }
    }

    /// The moment the clock reads (or read, or will read) `at`.
    pub fn instant(&self, at: f64) -> Instant {
        self.epoch + Duration::try_from_secs_f64(at).unwrap_or_default()
    }
}

/// The time of day now, in seconds since local midnight.
pub fn local_time() -> f64 {
    use chrono::Timelike;
    let t = chrono::Local::now();
    t.num_seconds_from_midnight() as f64 + t.nanosecond() as f64 / 1e9
}
