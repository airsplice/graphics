//! What is on air, kept in time by the render thread and not by the window.
//!
//! The window owns the project and everything that edits it. What goes to
//! air must not wait for the window, though: a slow redraw, a dialog or a
//! long edit would freeze an animation and start an out late. So playout
//! lives here, shared: the render thread asks for the program's scene at
//! every frame ([`Stage::frame`], through [`Program`]), which moves playout
//! on to that moment (holds run out, graphics that have gone are let go)
//! and builds the scene there, from the project as the window last handed
//! it over and the data feeds as last read.
//!
//! - The window hands over the project whenever it changes, and which item
//!   is cued ([`Stage::publish`]); it takes and takes out through
//!   [`Stage::act`], and reads back what is on air for its own display.
//! - Remote listeners carry their commands out here, on their own threads,
//!   as they arrive ([`Stage::command`]): a take is timed from then and is
//!   in the next frame, whatever the window is doing. The window learns of
//!   it afterwards ([`Stage::news`]) and catches its own state up: the cued
//!   item, and field values a remote set, which it puts in the project.
//!
//! Everyone reads one clock ([`Clock`]), and everything here takes its
//! time from it, so the scene for a given time is the one
//! [`Playout::scene`] makes: nothing about the pictures is decided here.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::data::{Contents, Reader};
use crate::graphic::{Item, Project};
use crate::output::{Moment, Program};
use crate::playout::Playout;
use crate::remote::{Command, Event, Events};
use crate::time::Clock;

/// A field value a remote set, until the window has put it in the project:
/// takes and updates here use it meanwhile.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    /// Counts the sets, in the order they arrived.
    pub seq: u64,
    /// The item's id.
    pub item: u32,
    pub field: String,
    pub value: String,
}

/// What the window hands over.
#[derive(Default)]
pub struct Desk {
    /// The project, when it has changed since it was last handed over.
    pub project: Option<Arc<Project>>,
    /// The cued item, by its place, when the window has changed it.
    pub cued: Option<Option<usize>>,
    /// After a take, the next item is cued.
    pub auto_advance: bool,
    /// The cued item with what is being typed in its fields, while
    /// something is: what a take or an update of it uses.
    pub typed: Option<Item>,
    /// The window has put the remotes' sets up to this one in the project.
    pub through: u64,
}

/// What happened here without the window, since it last asked.
#[derive(Debug, Default, PartialEq)]
pub struct News {
    /// A remote took or updated an item: what is typed in the window is
    /// kept, as it is before a take from the keyboard.
    pub took: bool,
    /// The cued item, when a remote moved it (a cue, or a take that cued
    /// the next).
    pub cued: Option<Option<usize>>,
    /// Sets the window has not said it has put in the project.
    pub sets: Vec<Set>,
}

struct Inner {
    playout: Playout,
    project: Arc<Project>,
    feeds: Reader,
    /// The feeds' contents as last taken from `feeds`, and their version.
    data: Arc<Contents>,
    data_version: u64,
    cued: Option<usize>,
    auto_advance: bool,
    typed: Option<Item>,
    sets: Vec<Set>,
    seq: u64,
    took: bool,
    cue_moved: bool,
    /// Counts the changes to what is on air.
    revision: u64,
    /// The scene needs drawing again even if nothing moves.
    stale: bool,
    /// Something moved at the last frame: when it stops, its last frame is
    /// still to be drawn.
    was_moving: bool,
    /// The time the last scene was made for.
    drawn_at: Option<f64>,
}

/// The program's playout. Cloning gives another handle to the same.
#[derive(Clone)]
pub struct Stage {
    inner: Arc<Mutex<Inner>>,
    clock: Clock,
}

impl Stage {
    /// An empty stage timed by `clock`.
    pub fn new(clock: Clock) -> Self {
        let feeds = Reader::default();
        let inner = Inner {
            playout: Playout::default(),
            project: Arc::default(),
            data: feeds.contents(),
            data_version: feeds.version(),
            feeds,
            cued: None,
            auto_advance: false,
            typed: None,
            sets: Vec::new(),
            seq: 0,
            took: false,
            cue_moved: false,
            revision: 0,
            stale: true,
            was_moving: false,
            drawn_at: None,
        };
        Stage { inner: Arc::new(Mutex::new(inner)), clock }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The window's side: hand over what it has changed. What is on air
    /// afterwards, moved on to now, for the window to show, and the count
    /// of its changes (the same count, the same playout).
    pub fn publish(&self, desk: Desk) -> (Playout, u64) {
        let mut s = self.lock();
        // The project it had is let go of once the lock is: freeing a big
        // one is not for the render thread to wait on.
        let mut old = None;
        if let Some(project) = desk.project {
            old = Some(std::mem::replace(&mut s.project, project));
            s.stale = true;
        }
        // Items deleted from the rundown go at once.
        let now = self.clock.now();
        s.settle(now);
        s.sets.retain(|set| set.seq > desk.through);
        if let Some(cued) = desk.cued {
            s.cued = cued;
            // The window's choice is the later one.
            s.cue_moved = false;
        }
        s.auto_advance = desk.auto_advance;
        s.typed = desk.typed;
        let on_air = (s.playout.clone(), s.revision);
        drop(s);
        drop(old);
        on_air
    }

    /// Read data from `feeds` from now on.
    pub fn set_feeds(&self, feeds: Reader) {
        let mut s = self.lock();
        s.data = feeds.contents();
        s.data_version = feeds.version();
        s.feeds = feeds;
        s.stale = true;
    }

    /// Draw the program again at the next frame, though nothing changed.
    pub fn redraw(&self) {
        self.lock().stale = true;
    }

    /// The window's own takes and outs: `f` changes playout as of `now`
    /// (the clock's time when the key was pressed). What is on air
    /// afterwards, and the count of its changes.
    pub fn act(&self, now: f64, f: impl FnOnce(&mut Playout)) -> (Playout, u64) {
        let mut s = self.lock();
        s.settle(now);
        f(&mut s.playout);
        s.revision += 1;
        s.stale = true;
        (s.playout.clone(), s.revision)
    }

    /// The project as the window last handed it over.
    pub fn project(&self) -> Arc<Project> {
        self.lock().project.clone()
    }

    /// What is on air, and the count of its changes.
    pub fn on_air(&self) -> (Playout, u64) {
        let s = self.lock();
        (s.playout.clone(), s.revision)
    }

    /// What remotes did since the window last asked. The sets stay until
    /// the window says it has them ([`Desk::through`]).
    pub fn news(&self) -> News {
        let mut s = self.lock();
        let cued = std::mem::take(&mut s.cue_moved).then_some(s.cued);
        News { took: std::mem::take(&mut s.took), cued, sets: s.sets.clone() }
    }

    /// Carry out what a remote asks for, timed from now: called on the
    /// listener's thread as the message arrives.
    pub fn command(&self, command: Command) {
        // Read before waiting for the lock: when it arrived.
        let at = self.clock.now();
        self.lock().command(command, at);
    }

    /// Where remote listeners hand their events: commands are carried out
    /// here, on the listener's thread, and the rest (what a listener says
    /// of itself) goes on to `others`, the window.
    pub fn listener(&self, others: async_channel::Sender<Event>) -> Events {
        let stage = self.clone();
        Events::new(move |event| match event {
            Event::Command(c) => {
                stage.command(c);
                !others.is_closed()
            }
            other => others.try_send(other).is_ok(),
        })
    }

    /// Carry out a remote's command as of `at`.
    pub fn command_at(&self, command: Command, at: f64) {
        self.lock().command(command, at);
    }

    /// The program at `now`, with `local` the time of day: playout moved
    /// on to then, and its scene if the picture has to be drawn again.
    pub fn frame_at(&self, now: f64, local: f64) -> Option<Moment> {
        self.lock().frame(now, local)
    }
}

impl Program for Stage {
    /// The program now. The clock is read once nothing can change under
    /// it, so the time is never earlier than one playout was changed at.
    fn frame(&mut self) -> Option<Moment> {
        let mut s = self.lock();
        let (now, local) = (self.clock.now(), self.clock.local());
        s.frame(now, local)
    }
}

impl Inner {
    /// Move playout on to `now`.
    fn settle(&mut self, now: f64) {
        if self.playout.tick(&self.project, now) {
            self.revision += 1;
            self.stale = true;
        }
    }

    /// Rundown entry `ix` as a take or an update uses it: with what is
    /// typed in the window, and what remotes have set since the window
    /// last handed the project over.
    fn item(&self, ix: usize) -> Option<Item> {
        let item = self.project.rundown.get(ix)?;
        let mut item = self.typed.as_ref().filter(|t| t.id == item.id).unwrap_or(item).clone();
        for set in self.sets.iter().filter(|s| s.item == item.id) {
            item.fields.insert(set.field.clone(), set.value.clone());
        }
        Some(item)
    }

    /// Take entry `ix` to air; with auto-advance on, the next is cued (none
    /// after the last, so nothing is taken twice by mistake).
    fn take(&mut self, ix: usize, at: f64) {
        let Some(item) = self.item(ix) else { return };
        self.playout.take_item(&item, self.project.template(&item.template), at);
        self.took = true;
        if self.auto_advance {
            self.cued = (ix + 1 < self.project.rundown.len()).then_some(ix + 1);
            self.cue_moved = true;
        }
    }

    fn command(&mut self, command: Command, at: f64) {
        // A hold that ran out before this goes out at its own time.
        self.settle(at);
        // Entries are numbered by their place in the rundown, from 1.
        let len = self.project.rundown.len();
        let entry = |n: usize| n.checked_sub(1).filter(|i| *i < len);
        match command {
            // As from the keyboard: a take cues the next item.
            Command::Take(n) => {
                if let Some(ix) = entry(n) {
                    self.take(ix, at);
                }
            }
            Command::Cue(n) => {
                if let Some(ix) = entry(n) {
                    self.cued = Some(ix);
                    self.cue_moved = true;
                }
            }
            Command::Next => {
                if let Some(ix) = self.cued {
                    self.take(ix, at);
                }
            }
            Command::OutLayer(l) => self.playout.take_out_layer(l, at),
            Command::OutAll => self.playout.take_out_all(at),
            Command::Set { entry: n, field, value } => {
                // A field its template does not have is not set: it would be
                // stored and saved as a key nothing shows.
                let known = |i: &&Item| self.project.template(&i.template).is_some_and(|t| t.fields.iter().any(|f| f.name == field));
                if let Some(id) = entry(n).and_then(|ix| self.project.rundown.get(ix)).filter(known).map(|i| i.id) {
                    // The newest value of a field is the only one kept, so
                    // a flood of sets takes no more room than the fields.
                    self.sets.retain(|s| s.item != id || s.field != field);
                    self.seq += 1;
                    self.sets.push(Set { seq: self.seq, item: id, field, value });
                }
            }
            Command::Update(n) => {
                if let Some(item) = n.map_or(self.cued, entry).and_then(|ix| self.item(ix)) {
                    self.playout.update_item(&item, self.project.template(&item.template));
                    self.took = true;
                }
            }
        }
        self.revision += 1;
        self.stale = true;
    }

    fn frame(&mut self, now: f64, local: f64) -> Option<Moment> {
        // A feed read again shows in the next frame.
        let version = self.feeds.version();
        if version != self.data_version {
            self.data = self.feeds.contents();
            self.data_version = version;
            self.stale = true;
        }
        self.settle(now);
        // Drawn while anything moves, once more on the frame that finds it
        // still (the last frame of an animation is drawn at its end, not at
        // the last frame before it), and once after a change.
        let moving = self.playout.is_moving(&self.project, now);
        if !(moving || self.was_moving || self.stale) {
            return None;
        }
        // The same time and nothing changed: the same picture. (A clock
        // that stands, in tests; a running one never reads the same twice.)
        if !self.stale && self.drawn_at == Some(now) {
            return None;
        }
        self.was_moving = moving;
        self.stale = false;
        self.drawn_at = Some(now);
        let scene = self.playout.scene(&self.project, &*self.data, now, local);
        Some(Moment { scene, width: self.project.width, height: self.project.height, at: now })
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::graphic::text::NoData;
    use crate::graphic::*;
    use crate::output::{Engine, Kind, Settings, Sink};
    use crate::render::{Content, Look, Picture, Renderer, Scene};
    use crate::time::Clock;

    /// A 64 by 36 canvas and two templates: `t1`, a white bar that fades
    /// in over a second and out over half, with a name that cuts; and
    /// `bar`, the bar alone, fading in and out over `fade` seconds (no
    /// text, so it draws without fonts). Entries 1 and 2 fill in `t1`,
    /// entry 3 is the bar.
    fn project(fade: f64) -> Project {
        let bar = |seconds_in: f64, seconds_out: f64| Layer {
            name: "Bar".into(),
            kind: LayerKind::Shape { form: Form::Rectangle, fill: Paint::Solid(Color { r: 255, g: 255, b: 255, a: 255 }), radius: 0.0, stroke: None, shadow: None },
            frame: Frame { x: 0.0, y: 0.0, w: 64.0, h: 36.0 },
            opacity: 1.0,
            animate_in: Animation { kind: Motion::Fade, duration: seconds_in, delay: 0.0, easing: Easing::Linear },
            animate_out: Animation { kind: Motion::Fade, duration: seconds_out, delay: 0.0, easing: Easing::Linear },
            animate_on: Default::default(),
            hidden: false,
            locked: false,
            other: Default::default(),
        };
        let name = Layer {
            name: "Name".into(),
            kind: LayerKind::Text { text: "{Name}".into(), style: TextStyle::default() },
            frame: Frame { x: 4.0, y: 4.0, w: 56.0, h: 28.0 },
            opacity: 1.0,
            animate_in: Animation::default(),
            animate_out: Animation::default(),
            animate_on: Default::default(),
            hidden: false,
            locked: false,
            other: Default::default(),
        };
        let mut p = Project { width: 64, height: 36, ..Project::default() };
        p.templates.push(Template { id: "t1".into(), name: "Strap".into(), layers: vec![bar(1.0, 0.5), name], fields: vec![FieldDef { name: "Name".into(), default: "Name".into(), other: Default::default() }], other: Default::default() });
        p.templates.push(Template { id: "bar".into(), name: "Bar".into(), layers: vec![bar(fade, fade)], fields: Vec::new(), other: Default::default() });
        for (template, who) in [(0, "Ada"), (0, "Grace"), (1, "")] {
            let mut item = p.item_for(&p.templates[template]);
            if template == 0 {
                item.fields.insert("Name".into(), who.into());
            }
            p.rundown.push(item);
        }
        p
    }

    /// A stage with `p` handed over and nobody at the window: nothing is
    /// published again, nothing ticks. Its clock stands; frames are asked
    /// for at times chosen here.
    fn stage(p: &Project) -> Stage {
        let stage = Stage::new(Clock::standing(0.0));
        stage.publish(Desk { project: Some(Arc::new(p.clone())), auto_advance: true, ..Desk::default() });
        stage
    }

    fn texts(scene: &Scene) -> Vec<String> {
        scene.layers.iter().filter_map(|d| match &d.content {
            Content::Text { text, .. } => Some(text.clone()),
            _ => None,
        }).collect()
    }

    /// The bar's opacity, if it is drawn.
    fn bar(scene: &Scene) -> Option<f32> {
        scene.layers.iter().find(|d| matches!(d.content, Content::Shape { .. })).map(|d| d.look.opacity)
    }

    #[test]
    fn an_in_animation_moves_at_every_frame_and_ends_on_its_last_with_the_window_never_ticking() {
        let p = project(1.0);
        let stage = stage(&p);
        stage.act(10.0, |po| po.take(&p, 0, 10.0));
        // The scenes as they were made before: playout ticked and asked
        // for its scene at each time.
        let mut book = Playout::default();
        book.take(&p, 0, 10.0);
        let mut seen = Vec::new();
        for i in 1..60 {
            let now = 10.0 + i as f64 / 60.0;
            let frame = stage.frame_at(now, 0.0).expect("drawn at every frame while it moves");
            book.tick(&p, now);
            assert_eq!(frame.scene, book.scene(&p, &NoData, now, 0.0), "frame {i}");
            assert_eq!((frame.at, frame.width, frame.height), (now, 64, 36));
            seen.push(bar(&frame.scene).unwrap());
        }
        assert!(seen.windows(2).all(|w| w[1] > w[0]), "further in at every frame: {seen:?}");
        assert!((seen[0] - 1.0 / 60.0).abs() < 1e-4 && (seen[58] - 59.0 / 60.0).abs() < 1e-4, "{seen:?}");
        // Its last frame is drawn at the frame that finds it finished,
        // however late that is, and then there is nothing more to draw.
        let end = stage.frame_at(14.0, 0.0).expect("the last frame is drawn");
        assert_eq!(end.scene.layers.iter().map(|d| d.look).collect::<Vec<_>>(), [Look::default(); 2], "fully in");
        assert_eq!(end.scene, book.scene(&p, &NoData, 14.0, 0.0));
        assert!(stage.frame_at(14.0 + 1.0 / 60.0, 0.0).is_none(), "still: nothing to draw until something changes");
        // Asked to, it is drawn again.
        stage.redraw();
        assert!(stage.frame_at(15.0, 0.0).is_some() && stage.frame_at(15.1, 0.0).is_none());
    }

    #[test]
    fn a_hold_runs_out_on_time_and_its_out_starts_from_the_start() {
        let mut p = project(1.0);
        // In for 1 s, held for 2: going out from 3 s, gone at 3.5.
        p.rundown[0].hold = Some(2.0);
        let stage = stage(&p);
        stage.act(0.0, |po| po.take(&p, 0, 0.0));
        let revision = stage.on_air().1;
        // What someone taking it out at exactly 3 s would get.
        let mut book = Playout::default();
        book.take(&p, 0, 0.0);
        let mut going = Vec::new();
        for i in 1..=240 {
            let now = i as f64 / 60.0;
            if i == 180 {
                book.take_out_all(3.0);
            }
            let before = book.clone();
            book.tick(&p, now);
            match stage.frame_at(now, 0.0) {
                Some(frame) => {
                    assert_eq!(frame.scene, book.scene(&p, &NoData, now, 0.0), "frame {i}");
                    if i >= 180 {
                        going.push(bar(&frame.scene));
                    }
                }
                None => assert!(!book.is_moving(&p, now) && book == before && i != 60, "frame {i} was not drawn"),
            }
        }
        // The out started at the frame it was due, from its start, moved
        // at every frame of its half second, and then the picture was
        // drawn once more, empty.
        assert_eq!(going.len(), 31, "{going:?}");
        assert_eq!((going[0], going[30]), (Some(1.0), None), "{going:?}");
        assert!((going[1].unwrap() - (1.0 - 1.0 / 30.0)).abs() < 1e-4 && going[..30].windows(2).all(|w| w[1] < w[0]), "{going:?}");
        let (on_air, after) = stage.on_air();
        assert!(on_air.is_empty() && after != revision, "gone, and the window can tell something changed");

        // A frame that comes late finds the out as far on as it is by
        // then: it started when the hold ran out, not when it was seen to.
        let late = self::stage(&p);
        late.act(0.0, |po| po.take(&p, 0, 0.0));
        assert!(late.frame_at(2.9, 0.0).is_some() && late.frame_at(2.95, 0.0).is_none());
        let frame = late.frame_at(3.3, 0.0).unwrap();
        assert!((bar(&frame.scene).unwrap() - 0.4).abs() < 1e-4, "0.3 s into a 0.5 s fade: {:?}", bar(&frame.scene));
        let mut taken_out = Playout::default();
        taken_out.take(&p, 0, 0.0);
        taken_out.take_out_all(3.0);
        assert_eq!(frame.scene, taken_out.scene(&p, &NoData, 3.3, 0.0));
    }

    #[test]
    fn an_on_air_animation_is_drawn_at_every_frame_while_it_runs() {
        use crate::graphic::{Cycle, Repeat, Rhythm};
        // The bar alone, in after 1 s, pulsing over 1 s from then.
        let mut p = project(1.0);
        p.templates[1].layers[0].animate_on = Cycle { kind: Rhythm::Pulse, amount: 0.5, period: 1.0, delay: 0.0, easing: Easing::Linear, repeat: Repeat::Loop };
        let scale = |scene: &Scene| scene.layers[0].look.scale;
        let looping = stage(&p);
        looping.act(0.0, |po| po.take(&p, 2, 0.0));
        // An hour on, it is still drawn at every frame, as far round as
        // the time says.
        for (now, want) in [(1.25, 1.25), (1.5, 1.5), (3600.75, 1.25), (3601.0, 1.0), (3601.5, 1.5)] {
            let frame = looping.frame_at(now, 0.0).unwrap_or_else(|| panic!("no frame at {now}"));
            assert!((scale(&frame.scene) - want).abs() < 1e-4, "at {now}: {}", scale(&frame.scene));
        }
        // Played once, it is drawn until it is back where it started,
        // and then the picture is still.
        p.templates[1].layers[0].animate_on.repeat = Repeat::Once;
        let once = stage(&p);
        once.act(0.0, |po| po.take(&p, 2, 0.0));
        assert!((scale(&once.frame_at(1.5, 0.0).unwrap().scene) - 1.5).abs() < 1e-4);
        assert!((scale(&once.frame_at(1.9, 0.0).unwrap().scene) - 1.1).abs() < 1e-4);
        assert_eq!(scale(&once.frame_at(2.1, 0.0).expect("its last frame").scene), 1.0);
        assert!(once.frame_at(2.2, 0.0).is_none() && once.frame_at(60.0, 0.0).is_none(), "nothing more to draw");
    }

    #[test]
    fn a_ticker_scrolls_and_a_clock_counts_at_every_frame() {
        let p = samples::streamer(1920, 1080);
        let at = |id: &str| p.rundown.iter().position(|i| i.template == id).unwrap();
        let stage = stage(&p);
        stage.act(0.0, |po| {
            po.take(&p, at("schedule"), 0.0);
            po.take(&p, at("timer"), 0.0);
        });
        let mut book = Playout::default();
        book.take(&p, at("schedule"), 0.0);
        book.take(&p, at("timer"), 0.0);
        let (mut scrolled, mut read) = (Vec::new(), Vec::new());
        for i in 1..=180 {
            let (now, local) = (i as f64 / 60.0, 3600.0 + i as f64 / 60.0);
            let frame = stage.frame_at(now, local).expect("a ticker and a clock are drawn at every frame");
            book.tick(&p, now);
            assert_eq!(frame.scene, book.scene(&p, &NoData, now, local), "frame {i}");
            scrolled.extend(frame.scene.layers.iter().find_map(|d| match &d.content {
                Content::Ticker { elapsed, .. } => Some(*elapsed),
                _ => None,
            }));
            read.push(texts(&frame.scene).into_iter().find(|t| t.starts_with("LIVE")).unwrap_or_default());
        }
        assert!(scrolled.len() >= 170, "{}", scrolled.len());
        assert!(scrolled.windows(2).all(|w| (w[1] - w[0] - 1.0 / 60.0).abs() < 1e-9), "a frame's worth further at every frame");
        let live = |secs: f64| crate::playout::format("LIVE H:mm:ss", secs, false);
        assert_eq!([&read[89], &read[149], &read[179]], [&live(1.0), &live(2.0), &live(3.0)], "the timer reads its time at each frame");
    }

    #[test]
    fn a_set_of_a_field_the_template_does_not_have_is_dropped() {
        let p = project(1.0);
        let stage = stage(&p);
        stage.command_at(Command::Set { entry: 2, field: "Nonsense".into(), value: "x".into() }, 1.0);
        assert_eq!(stage.news().sets, []);
        stage.command_at(Command::Set { entry: 2, field: "Name".into(), value: "y".into() }, 1.0);
        assert_eq!(stage.news().sets.len(), 1);
    }

    #[test]
    fn remotes_take_set_cue_and_take_out_with_the_window_never_ticking() {
        let p = project(1.0);
        let stage = stage(&p);
        // A value set and its entry taken in one go: the take has it,
        // though the window has not put it in the project.
        stage.command_at(Command::Set { entry: 2, field: "Name".into(), value: "Grace Hopper".into() }, 5.0);
        stage.command_at(Command::Take(2), 5.0);
        let frame = stage.frame_at(5.5, 0.0).expect("on air at the next frame");
        assert_eq!(texts(&frame.scene), ["Grace Hopper"]);
        assert!(bar(&frame.scene).is_some_and(|o| (o - 0.5).abs() < 1e-4), "half a second in: timed from when it arrived");
        let mut book = Playout::default();
        book.take_item(&Item { fields: [("Name".to_string(), "Grace Hopper".to_string())].into(), ..p.rundown[1].clone() }, p.template(&p.rundown[1].template), 5.0);
        assert_eq!(frame.scene, book.scene(&p, &NoData, 5.5, 0.0));
        stage.command_at(Command::Take(9), 5.6);
        assert_eq!(stage.on_air().0, book, "an entry that is not there does nothing");
        // The window, back, is told once: a take, entry 3 cued after it,
        // and the set to put in its project.
        let news = stage.news();
        assert_eq!((news.took, news.cued), (true, Some(Some(2))));
        assert_eq!(news.sets, [Set { seq: 1, item: p.rundown[1].id, field: "Name".into(), value: "Grace Hopper".into() }]);
        assert_eq!(stage.news(), News { sets: news.sets.clone(), ..News::default() }, "the set stays until the window has it");
        let mut mine = p.clone();
        mine.rundown[1].fields.insert("Name".into(), "Grace Hopper".into());
        stage.publish(Desk { project: Some(Arc::new(mine.clone())), auto_advance: true, through: 1, ..Desk::default() });
        assert_eq!(stage.news(), News::default());
        // Cue and Next: the cued entry goes, in place of what is on its
        // layer, and the one after is cued.
        stage.command_at(Command::Cue(1), 7.0);
        assert_eq!(stage.news().cued, Some(Some(0)));
        stage.command_at(Command::Next, 8.0);
        book.take(&mine, 0, 8.0);
        assert_eq!((stage.on_air().0, stage.news().cued), (book.clone(), Some(Some(1))));
        assert_eq!(texts(&stage.frame_at(8.5, 0.0).unwrap().scene), ["Ada"]);
        // The window's own choice of cue is the later one.
        stage.command_at(Command::Cue(3), 8.6);
        stage.publish(Desk { cued: Some(Some(0)), auto_advance: true, through: 1, ..Desk::default() });
        assert_eq!(stage.news().cued, None);
        // What is typed in the cued entry at the window goes with an
        // update, in place.
        stage.publish(Desk { auto_advance: true, through: 1, typed: Some(Item { fields: [("Name".to_string(), "Ada L".to_string())].into(), ..mine.rundown[0].clone() }), ..Desk::default() });
        stage.command_at(Command::Update(None), 12.0);
        let frame = stage.frame_at(12.0, 0.0).unwrap();
        assert_eq!((texts(&frame.scene), bar(&frame.scene)), (vec!["Ada L".to_string()], Some(1.0)), "in place: not played in again");
        assert!(stage.news().took, "the window keeps what is typed");
        // Out, from then.
        stage.command_at(Command::OutLayer(1), 20.0);
        assert!(bar(&stage.frame_at(20.25, 0.0).unwrap().scene).is_some_and(|o| (o - 0.5).abs() < 1e-4));
        assert!(stage.frame_at(20.5, 0.0).unwrap().scene.layers.is_empty() && stage.on_air().0.is_empty());
        stage.command_at(Command::Take(3), 21.0);
        stage.command_at(Command::OutAll, 22.0);
        assert!(stage.frame_at(23.5, 0.0).unwrap().scene.layers.is_empty());
    }

    #[test]
    fn a_flood_of_sets_keeps_only_the_newest_of_each_field() {
        let p = project(1.0);
        let stage = stage(&p);
        for i in 0..1000 {
            stage.command_at(Command::Set { entry: 1 + i % 2, field: "Name".into(), value: format!("v{i}") }, 1.0);
        }
        let sets = stage.news().sets;
        assert_eq!(sets.iter().map(|s| (s.seq, s.item, s.value.as_str())).collect::<Vec<_>>(), [(999, 1, "v998"), (1000, 2, "v999")]);
        // The window has the first: only the later one still waits.
        stage.publish(Desk { through: 999, ..Desk::default() });
        assert_eq!(stage.news().sets.len(), 1);
    }

    #[test]
    fn a_feed_read_again_shows_on_air_with_the_window_never_ticking() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("s.csv"), "1,2\n").unwrap();
        let live = crate::data::Live::new(&[Feed { name: "S".into(), path: "s.csv".into(), sheet: String::new(), other: Default::default() }], Some(&dir));
        let mut p = project(1.0);
        p.rundown[0].fields.insert("Name".into(), "{S:A1}".into());
        let stage = stage(&p);
        stage.set_feeds(live.reader());
        stage.act(0.0, |po| po.take(&p, 0, 0.0));
        assert_eq!(texts(&stage.frame_at(2.0, 0.0).unwrap().scene), ["1"]);
        assert!(stage.frame_at(2.1, 0.0).is_none());
        std::fs::write(dir.join("s.csv"), "5,2\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let frame = loop {
            if let Some(frame) = stage.frame_at(2.2, 0.0) {
                break frame;
            }
            assert!(Instant::now() < deadline, "the change never reached the air");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(texts(&frame.scene), ["5"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_osc_message_is_on_air_with_no_window_to_carry_it_out() {
        use crate::remote::{Config, Remote};
        use airsplice_remote::osc::OscType;
        let p = project(1.0);
        let clock = Clock::new();
        let stage = Stage::new(clock.clone());
        stage.publish(Desk { project: Some(Arc::new(p.clone())), auto_advance: true, ..Desk::default() });
        // Listening as the app does, on a port of this test's own. Nobody
        // reads what is sent on to the window.
        let (tx, others) = async_channel::unbounded();
        let (remote, port) = (46500..46550)
            .find_map(|port| Some((Remote::start(&Config { osc: Some(port), ..Default::default() }, stage.listener(tx.clone())), port)).filter(|(r, _)| r.problems().is_empty()))
            .expect("a free port");
        let send = |addr: &str, args: Vec<OscType>| {
            let packet = airsplice_remote::osc::message(addr, &args);
            std::net::UdpSocket::bind("127.0.0.1:0").unwrap().send_to(&packet, ("127.0.0.1", port)).unwrap();
        };
        let before = clock.now();
        send("/airsplice/graphics/set/2/Name", vec![OscType::String("Grace Hopper".into())]);
        send("/airsplice/graphics/take/2", Vec::new());
        let deadline = Instant::now() + Duration::from_secs(5);
        while stage.on_air().0.is_empty() {
            assert!(Instant::now() < deadline, "the take never arrived");
            std::thread::sleep(Duration::from_millis(1));
        }
        let after = clock.now();
        // Taken with the value set just before it, and timed from when it
        // arrived: by the bar's fade, between the sending and now.
        let frame = stage.frame_at(after + 0.5, 0.0).unwrap();
        assert_eq!(texts(&frame.scene), ["Grace Hopper"]);
        let since = bar(&frame.scene).unwrap() as f64;
        assert!(since >= 0.5 - 1e-4 && since <= 0.5 + (after - before) + 1e-4, "{since} of the way in, {} s after it was sent", after - before + 0.5);
        assert_eq!(stage.news().cued, Some(Some(2)), "and the next entry is cued");
        // What the listener says of itself still goes to the window.
        assert_eq!(others.try_recv(), Ok(Event::Receiving(crate::remote::Source::Osc, true)));
        drop(remote);
    }

    /// What the output was given: the moment each picture is of, and the
    /// alpha of its middle pixel.
    static AIR: Mutex<Vec<(Instant, u8)>> = Mutex::new(Vec::new());

    struct Air;

    impl Sink for Air {
        fn picture(&mut self, p: &Picture, _: bool, _: f64, at: Instant) {
            let i = ((p.height / 2 * p.width + p.width / 2) * 4) as usize;
            AIR.lock().unwrap().push((at, p.bgra[i + 3]));
        }
    }

    fn air(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
        Ok(Box::new(Air))
    }

    #[test]
    fn the_render_thread_plays_a_remote_take_and_its_hold_out_with_no_window_at_all() {
        // The bar fades in over 0.4 s, holds 0.4 s, and fades out over
        // 0.4 s by itself.
        const PART: f64 = 0.4;
        let mut p = project(PART);
        p.rundown[2].hold = Some(PART);
        let clock = Clock::new();
        let stage = Stage::new(clock.clone());
        stage.publish(Desk { project: Some(Arc::new(p.clone())), ..Desk::default() });
        // The render thread, a real clock, an output: and the scenes it
        // was given, with their times.
        let given: Arc<Mutex<Vec<(f64, Scene)>>> = Arc::default();
        let (mut theirs, kept) = (stage.clone(), given.clone());
        let engine = Engine::start(air, clock.clone(), move || {
            let frame = theirs.frame()?;
            kept.lock().unwrap().push((frame.at, frame.scene.clone()));
            Some(frame)
        });
        engine.configure(Settings { on: vec![Kind::Omt], split: false, name: "Air".into() });
        let deadline = Instant::now() + Duration::from_secs(5);
        while AIR.lock().unwrap().is_empty() {
            assert!(Instant::now() < deadline, "the output never opened");
            std::thread::sleep(Duration::from_millis(5));
        }
        // A remote's take, as its listener hands it over. After it this
        // thread does nothing but wait: there is no window to tick.
        let before = clock.now();
        stage.command(Command::Take(3));
        let after = clock.now();
        let book = stage.on_air().0;
        while clock.now() < after + 3.0 * PART + 0.5 {
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(engine);
        std::thread::sleep(Duration::from_millis(50));
        assert!(stage.on_air().0.is_empty(), "the hold took it out and it went");

        // Every scene drawn is the one playout makes for its time, and
        // every picture is the one the renderer makes of it.
        let given = given.lock().unwrap().clone();
        let mut playout = book.clone();
        let mut renderer = Renderer::new();
        let mut pictures = std::collections::HashMap::new();
        for (at, scene) in given.iter().filter(|(at, _)| *at >= after) {
            playout.tick(&p, *at);
            assert_eq!(*scene, playout.scene(&p, &NoData, *at, 0.0), "at {at}");
            let i = (18 * 64 + 32) * 4;
            pictures.insert(clock.instant(*at), renderer.render(scene, 64, 36).bgra[i + 3]);
        }
        // What reached the output, by the time each picture is of: where
        // its time says it should be, to within the moment the take took
        // to hand over.
        let air: Vec<(f64, u8)> = AIR.lock().unwrap().iter().filter(|(at, _)| *at >= clock.instant(after)).map(|(at, alpha)| (at.duration_since(clock.instant(0.0)).as_secs_f64(), *alpha)).collect();
        let level = |since: f64| if since < PART { since / PART } else if since < 2.0 * PART { 1.0 } else { (1.0 - (since - 2.0 * PART) / PART).max(0.0) };
        let slack = 2.0 + (after - before + 1e-6) / PART * 255.0;
        for (at, alpha) in &air {
            let (early, late) = (level(at - after) * 255.0, level(at - before) * 255.0);
            assert!(*alpha as f64 >= early.min(late) - slack && *alpha as f64 <= early.max(late) + slack, "at {:.3} s after the take: {alpha}, for {early:.0} to {late:.0}", at - before);
        }
        for (at, alpha) in AIR.lock().unwrap().iter() {
            if let Some(drawn) = pictures.get(at) {
                assert_eq!(alpha, drawn, "the picture sent is the one drawn for its scene");
            }
        }
        // It moved frame by frame: in, held, out from when the hold ran
        // out (not late, and from the top), and gone.
        let part = |from: f64, to: f64| air.iter().filter(|(at, _)| (from..to).contains(&(*at - after))).map(|(_, a)| *a).collect::<Vec<u8>>();
        let (coming, held, going) = (part(0.0, PART), part(PART + 0.02, 2.0 * PART - 0.02), part(2.0 * PART, 3.0 * PART));
        assert!(coming.len() >= 6 && coming.windows(2).all(|w| w[1] >= w[0]), "in: {coming:?}");
        assert!(coming.windows(2).filter(|w| w[1] > w[0]).count() >= 5 && coming.windows(2).all(|w| w[1] - w[0] < 128), "in, a step at a time: {coming:?}");
        assert!(held.iter().all(|a| *a == 255), "held: {held:?}");
        assert!(going.len() >= 6 && going.windows(2).all(|w| w[1] <= w[0]) && going.windows(2).all(|w| w[0] - w[1] < 128), "out: {going:?}");
        assert!(going[0] >= 128, "the out started at its start: {going:?}");
        assert_eq!(air.last().map(|(_, a)| *a), Some(0), "and ends on an empty picture");
    }
}
