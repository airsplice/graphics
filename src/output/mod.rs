//! Drawing and sending: a thread asks the program for its scene at every
//! frame, by the app's clock, and draws it at the canvas size whenever it
//! has changed; it keeps the latest picture for the window and the
//! full-screen outputs, and hands it to each output switched on (OMT,
//! Syphon, Spout), each on a thread of its own behind a short queue, so a
//! slow one drops its own frames and holds nothing else up. Nothing here
//! waits for the window: what is on air keeps its own time.
//!
//! An output sends the picture with its alpha, as one source; or, with
//! fill and key split, as two: the color on black ("Name Fill") and the
//! alpha as grey ("Name Key"), for switchers that key from a pair. The two
//! are one output, on one thread behind one queue, so they always go out
//! as a pair: a frame dropped is dropped from both. While nothing changes
//! the last picture is sent again once a second, so a receiver that
//! connects later gets it.
//!
//! An output that will not open, or stops, is said in `Engine::problems`
//! and opened again after a wait that doubles each time it fails, from a
//! second up to half a minute.

#[cfg(target_os = "macos")]
mod syphon;

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::render::{Measure, Picture, Renderer, Scene};
use crate::time::Clock;

/// The name outputs are shared as, without a project name of its own.
pub const NAME: &str = "Airsplice Graphics";

/// How often the last picture is sent again while nothing changes.
const RESEND: Duration = Duration::from_secs(1);

/// How long an output that failed waits before it is opened again, the
/// first time; the wait doubles each time it fails again, up to
/// `RETRY_MOST`. (Short in tests, which watch it happen.)
const RETRY_FIRST: Duration = if cfg!(test) { Duration::from_millis(40) } else { Duration::from_secs(1) };
const RETRY_MOST: Duration = Duration::from_secs(30);

/// An output that failed, waiting to be opened again.
#[derive(Clone, Debug)]
pub struct Retry {
    /// What went wrong, as the operator is told.
    pub why: String,
    /// The wait before this try.
    wait: Duration,
    /// When it is opened again.
    at: Instant,
}

impl Retry {
    /// The first failure, at `now`.
    pub fn first(why: String, now: Instant) -> Self {
        Retry { why, wait: RETRY_FIRST, at: now + RETRY_FIRST }
    }

    /// It failed again, at `now`: the wait doubles.
    pub fn again(&mut self, why: String, now: Instant) {
        self.wait = (self.wait * 2).min(RETRY_MOST);
        self.why = why;
        self.at = now + self.wait;
    }

    pub fn due(&self, now: Instant) -> bool {
        now >= self.at
    }

    /// What the operator is told at `now`: what went wrong, and when it is
    /// tried again.
    pub fn text(&self, now: Instant) -> String {
        let left = self.at.saturating_duration_since(now).as_secs_f64().ceil() as u64;
        if left == 0 { format!("{}; trying again now", self.why) } else { format!("{}; trying again in {left} s", self.why) }
    }
}

/// Pictures a second: how often the program is asked for its scene, and
/// the rate outputs are told. A picture that takes longer than a frame to
/// draw is followed at once by the next, at the time it is by then.
pub const FPS: f64 = 60.0;

/// The program at one moment: its scene at `at`, seconds on the app's
/// clock, and the canvas it is drawn on.
pub struct Moment {
    pub scene: Scene,
    pub width: u32,
    pub height: u32,
    pub at: f64,
}

/// What the render thread draws. It is asked once a frame, on the render
/// thread, and answers with the scene as it is at that moment when the
/// picture has to be drawn again: something moves, has just stopped, or
/// was changed.
pub trait Program: Send + 'static {
    fn frame(&mut self) -> Option<Moment>;
}

impl<F: FnMut() -> Option<Moment> + Send + 'static> Program for F {
    fn frame(&mut self) -> Option<Moment> {
        self()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Omt,
    Syphon,
    Spout,
}

impl Kind {
    /// The outputs this computer has.
    pub fn available() -> Vec<Kind> {
        let mut out = vec![Kind::Omt];
        if cfg!(target_os = "macos") {
            out.push(Kind::Syphon);
        }
        if cfg!(target_os = "windows") {
            out.push(Kind::Spout);
        }
        out
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Omt => "OMT",
            Kind::Syphon => "Syphon",
            Kind::Spout => "Spout",
        }
    }
}

/// What one source carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signal {
    /// The picture with its alpha.
    Program,
    /// The color on black.
    Fill,
    /// The alpha as grey.
    Key,
}

/// Something that takes pictures.
pub trait Sink: Send {
    /// `alpha`: whether the picture's alpha carries anything; `at`: the
    /// moment the picture is of (its scene's time; for a picture sent
    /// again, when it was sent again).
    fn picture(&mut self, picture: &Picture, alpha: bool, fps: f64, at: Instant);
}

/// What starts an output: `open` in the app; tests put in their own.
pub type Opener = fn(Kind, &str) -> anyhow::Result<Box<dyn Sink>>;

/// Start a real output.
pub fn open(kind: Kind, name: &str) -> anyhow::Result<Box<dyn Sink>> {
    match kind {
        Kind::Omt => Ok(Box::new(Omt(airsplice_omt::Sender::start(name, airsplice_omt::PORTS, true)?))),
        #[cfg(target_os = "macos")]
        Kind::Syphon => Ok(Box::new(syphon::Syphon::start(name)?)),
        #[cfg(target_os = "windows")]
        Kind::Spout => Ok(Box::new(Spout(airsplice_spout::Spout::start(name)?))),
        #[allow(unreachable_patterns)]
        other => anyhow::bail!("{} is not available here", other.label()),
    }
}

struct Omt(airsplice_omt::Sender);

impl Sink for Omt {
    fn picture(&mut self, p: &Picture, alpha: bool, fps: f64, at: Instant) {
        let image = airsplice_omt::Image { alpha, ..airsplice_omt::Image::opaque(p.width as usize, p.height as usize, &p.bgra) };
        self.0.picture(image, fps, at);
    }
}

#[cfg(target_os = "windows")]
struct Spout(airsplice_spout::Spout);

#[cfg(target_os = "windows")]
impl Sink for Spout {
    fn picture(&mut self, p: &Picture, _: bool, _: f64, _: Instant) {
        if let Err(e) = self.0.send(p.width, p.height, &p.bgra) {
            log::warn!("Spout: {e}");
        }
    }
}

/// Which outputs are on, and how they are named.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub on: Vec<Kind>,
    /// Two sources each, fill and key, instead of one with alpha.
    pub split: bool,
    pub name: String,
}

/// The sources `settings` makes: each output's kind, what it carries and
/// its name.
pub fn sources(settings: &Settings) -> Vec<(Kind, Signal, String)> {
    let mut out = Vec::new();
    for &k in &settings.on {
        if settings.split {
            out.push((k, Signal::Fill, format!("{} Fill", settings.name)));
            out.push((k, Signal::Key, format!("{} Key", settings.name)));
        } else {
            out.push((k, Signal::Program, settings.name.clone()));
        }
    }
    out
}

/// A picture the window shows that is not the program: drawn by the
/// render thread too, with the renderer that draws air, so what the window
/// shows is what air would.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shown {
    /// The template in the designer.
    Design,
    /// Playout's preview of the next take.
    Preview,
    /// A sample template in the samples chooser, by its place.
    Sample(usize),
}

/// A picture the window asked for: its scene and canvas, and the count it
/// was asked at, which comes back with the picture.
struct Asked {
    count: u64,
    scene: Scene,
    width: u32,
    height: u32,
}

#[derive(Default)]
struct Shared {
    latest: Option<Arc<Picture>>,
    /// Pictures the window asked for and the render thread has not drawn:
    /// the newest for each, an older one being of no use.
    asked: BTreeMap<Shown, Asked>,
    /// The window's pictures as last drawn, with the count each was asked
    /// at.
    shown: BTreeMap<Shown, (u64, Arc<Picture>)>,
    /// Counts what the window asks for.
    asks: u64,
    /// How long the last of the window's pictures took, in milliseconds:
    /// what one is expected to take, so it is drawn only in time air does
    /// not need.
    shown_ms: f64,
    /// Why an output switched on is not running, by kind, and when it is
    /// opened again.
    problems: BTreeMap<Kind, Retry>,
    /// How long the last frame took to draw, in milliseconds.
    draw_ms: f64,
    /// Why the last frame could not be made, while the one before it
    /// failed too: a panic while building or drawing the scene.
    fault: Option<String>,
}

/// The render thread and the outputs.
pub struct Engine {
    tx: Option<Sender<Settings>>,
    shared: Arc<Mutex<Shared>>,
    /// The render thread's renderer's fonts, for the window to measure
    /// text with.
    measure: Measure,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// Start drawing `program` and sending it, a frame at a time by
    /// `clock`.
    pub fn start(opener: Opener, clock: Clock, program: impl Program) -> Self {
        // Settings wait in a queue with no end, so the window never waits
        // to hand them over.
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s = shared.clone();
        let renderer = Renderer::new();
        let measure = renderer.measure();
        let thread = std::thread::Builder::new().name("graphics-render".into()).spawn(move || run(rx, s, opener, clock, program, renderer)).ok();
        Engine { tx: Some(tx), shared, measure, thread }
    }

    pub fn configure(&self, settings: Settings) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(settings);
        }
    }

    /// Measures text with the fonts air is drawn in.
    pub fn measure(&self) -> Measure {
        self.measure.clone()
    }

    /// Ask for `scene` to be drawn for the window as `shown`, in place of
    /// any asked for before and not yet drawn. The count it is asked at,
    /// which [`Engine::shown`] gives back with the picture. It is drawn
    /// at the render thread's next frame (nothing wakes it sooner, so a
    /// window asking often cannot hold air up).
    pub fn ask(&self, shown: Shown, scene: Scene, width: u32, height: u32) -> u64 {
        let mut s = self.shared.lock().unwrap();
        s.asks += 1;
        let count = s.asks;
        s.asked.insert(shown, Asked { count, scene, width, height });
        count
    }

    /// The window's picture `shown` as last drawn, and the count it was
    /// asked at.
    pub fn shown(&self, shown: Shown) -> Option<(u64, Arc<Picture>)> {
        self.shared.lock().unwrap().shown.get(&shown).cloned()
    }

    /// Let go of `shown`: no longer drawn, and its picture dropped.
    pub fn forget(&self, shown: impl Fn(Shown) -> bool) {
        let mut s = self.shared.lock().unwrap();
        s.asked.retain(|k, _| !shown(*k));
        s.shown.retain(|k, _| !shown(*k));
    }

    /// Whether the window is waiting for a picture.
    pub fn drawing(&self) -> bool {
        !self.shared.lock().unwrap().asked.is_empty()
    }

    /// The last picture drawn.
    pub fn latest(&self) -> Option<Arc<Picture>> {
        self.shared.lock().unwrap().latest.clone()
    }

    /// Why each output switched on and not running is not, and when it
    /// is tried again.
    pub fn problems(&self) -> BTreeMap<Kind, String> {
        let now = Instant::now();
        self.shared.lock().unwrap().problems.iter().map(|(k, r)| (*k, r.text(now))).collect()
    }

    /// Why the picture cannot be drawn, if the last frame panicked. The
    /// thread keeps going and tries the next frame, so this clears by
    /// itself when a frame draws again.
    pub fn fault(&self) -> Option<String> {
        self.shared.lock().unwrap().fault.clone()
    }

    /// How long the last frame took to draw, in milliseconds.
    pub fn draw_ms(&self) -> f64 {
        self.shared.lock().unwrap().draw_ms
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A frame on its way to an output: its pictures, one per source in the
/// order the output has them (the picture, or its fill and key), whether
/// the picture's alpha carries anything, the frame rate, and the moment it
/// is of.
type Sent = (Vec<Arc<Picture>>, bool, f64, Instant);

/// An output on its own thread: one source, or a fill and key pair, which
/// share the thread and the queue so they go out together.
struct Source {
    /// Its sources: what each carries, and its name.
    signals: Vec<(Signal, String)>,
    tx: SyncSender<Sent>,
    /// Why the output's thread ended, when it panicked.
    died: Arc<Mutex<Option<String>>>,
    _thread: JoinHandle<()>,
}

type Sources = BTreeMap<Kind, Source>;

/// What a panic said.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panicked".to_string())
}

/// Hand `picture` to every output. One whose thread has ended is dropped,
/// said in the problems, and opened again later: left alone it would stay
/// listed as on while sending nothing.
fn send(sources: &mut Sources, shared: &Mutex<Shared>, picture: &Arc<Picture>, alpha: bool, at: Instant) {
    // Fill and key made once each, whichever outputs want them.
    let mut fill: Option<Arc<Picture>> = None;
    let mut key: Option<Arc<Picture>> = None;
    let mut gone = Vec::new();
    for (kind, s) in sources.iter() {
        let pictures = s
            .signals
            .iter()
            .map(|(signal, _)| match signal {
                Signal::Program => picture.clone(),
                Signal::Fill => fill.get_or_insert_with(|| Arc::new(picture.fill())).clone(),
                Signal::Key => key.get_or_insert_with(|| Arc::new(picture.key())).clone(),
            })
            .collect();
        // Full: that output is behind, and drops this frame itself.
        match s.tx.try_send((pictures, alpha, FPS, at)) {
            Ok(()) | Err(TrySendError::Full(_)) => {}
            Err(TrySendError::Disconnected(_)) => gone.push(*kind),
        }
    }
    for kind in gone {
        if let Some(source) = sources.remove(&kind) {
            let why = source.died.lock().unwrap().clone().unwrap_or_else(|| "its thread ended".to_string());
            let name = source.signals.first().map(|(_, n)| n.clone()).unwrap_or_default();
            log::warn!("{} output {name} stopped: {why}", kind.label());
            shared.lock().unwrap().problems.entry(kind).or_insert_with(|| Retry::first(format!("{name} stopped ({why})"), Instant::now()));
        }
    }
}

fn run(rx: Receiver<Settings>, shared: Arc<Mutex<Shared>>, opener: Opener, clock: Clock, mut program: impl Program, mut renderer: Renderer) {
    let mut sources = Sources::new();
    // The outputs the settings ask for, to open again one that failed.
    let mut want = BTreeMap::new();
    // The last picture drawn, and when a picture was last sent.
    let mut last: Option<(Arc<Picture>, bool)> = None;
    let mut sent = Instant::now();
    let interval = 1.0 / FPS;
    // When the next frame is due, on the clock.
    let mut due = clock.now();
    loop {
        // Until the frame is due, only settings are waited for. (No longer
        // than a frame, whatever the clock says: a test's clock stands.)
        let wait = (due - clock.now()).clamp(0.0, interval);
        match rx.recv_timeout(Duration::from_secs_f64(wait)) {
            Ok(settings) => {
                configure(&settings, &mut sources, &shared, opener);
                want = sources_of(&settings);
                // An output just opened gets the picture as it is.
                if let Some((p, alpha)) = &last {
                    send(&mut sources, &shared, p, *alpha, clock.instant(clock.now()));
                    sent = Instant::now();
                }
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        // Outputs that failed are opened again when their wait is over, and
        // get the picture as it is.
        if reopen(&want, &mut sources, &shared, opener)
            && let Some((p, alpha)) = &last
        {
            send(&mut sources, &shared, p, *alpha, clock.instant(clock.now()));
        }
        // Frames are due an interval apart, so they do not drift; behind
        // (a picture took longer than that to draw), the next is due now
        // and none is made up for.
        due = (due + interval).max(clock.now());
        // A panic in the program or the renderer must not end the thread,
        // or air freezes with nothing said. The renderer is made again, as
        // it may have been left half way through its work.
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            program.frame().map(|Moment { scene, width, height, at }| {
                let started = Instant::now();
                let picture = Arc::new(renderer.render(&scene, width, height));
                (picture, started, at)
            })
        }));
        let drawn = match drawn {
            Ok(drawn) => {
                shared.lock().unwrap().fault = None;
                drawn
            }
            Err(payload) => {
                let why = panic_text(&*payload);
                let mut s = shared.lock().unwrap();
                if s.fault.as_deref() != Some(&why) {
                    log::error!("drawing a frame panicked: {why}");
                }
                s.fault = Some(why);
                drop(s);
                renderer.reset();
                continue;
            }
        };
        let drew = drawn.is_some();
        match drawn {
            Some((picture, started, at)) => {
                let alpha = picture.has_alpha();
                {
                    let mut s = shared.lock().unwrap();
                    s.latest = Some(picture.clone());
                    s.draw_ms = started.elapsed().as_secs_f64() * 1000.0;
                }
                send(&mut sources, &shared, &picture, alpha, clock.instant(at));
                last = Some((picture, alpha));
                sent = Instant::now();
            }
            None => {
                if sent.elapsed() >= RESEND
                    && let Some((p, alpha)) = &last
                {
                    send(&mut sources, &shared, p, *alpha, clock.instant(clock.now()));
                    sent = Instant::now();
                }
            }
        }
        draw_shown(&shared, drew, due, || clock.now(), |scene, w, h| {
            let picture = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| renderer.render(scene, w, h)));
            if picture.is_err() {
                renderer.reset();
            }
            picture.map_err(|payload| panic_text(&*payload))
        });
    }
}

/// Draw the pictures the window asked for, in the time air does not need:
/// one when air drew nothing this frame (`drew` false), and then as many
/// as the time left before the next frame (`due`, on the clock `now`)
/// is longer than the last one took. So a window picture holds air up by
/// one picture's time at most, and only in a frame air was idle; after
/// an air frame, one is started only when it is expected to end in time.
fn draw_shown(shared: &Mutex<Shared>, drew: bool, due: f64, now: impl Fn() -> f64, mut draw: impl FnMut(&Scene, u32, u32) -> Result<Picture, String>) {
    let mut first = !drew;
    loop {
        let left_ms = (due - now()) * 1000.0;
        let mut s = shared.lock().unwrap();
        if !(first || left_ms > s.shown_ms) {
            break;
        }
        let Some(shown) = s.asked.keys().next().copied() else { break };
        let Some(asked) = s.asked.remove(&shown) else { break };
        drop(s);
        first = false;
        let started = now();
        match draw(&asked.scene, asked.width, asked.height) {
            Ok(picture) => {
                let mut s = shared.lock().unwrap();
                s.shown_ms = (now() - started) * 1000.0;
                s.shown.insert(shown, (asked.count, Arc::new(picture)));
            }
            Err(why) => log::error!("drawing the window's {shown:?} panicked: {why}"),
        }
    }
}

/// Open the outputs `settings` asks for and close the others; why any
/// would not open is kept for the settings to show, and it is opened again
/// later.
fn configure(settings: &Settings, sources: &mut Sources, shared: &Mutex<Shared>, opener: Opener) {
    let want = sources_of(settings);
    sources.retain(|k, s| want.get(k) == Some(&s.signals));
    let mut problems = BTreeMap::new();
    let now = Instant::now();
    for (kind, signals) in want {
        if sources.contains_key(&kind) {
            continue;
        }
        match open_source(kind, &signals, opener) {
            Ok(source) => {
                sources.insert(kind, source);
            }
            Err(e) => {
                problems.insert(kind, Retry::first(e, now));
            }
        }
    }
    shared.lock().unwrap().problems = problems;
}

/// Open again the outputs in `want` that failed and whose wait is over.
/// Whether any opened.
fn reopen(want: &BTreeMap<Kind, Vec<(Signal, String)>>, sources: &mut Sources, shared: &Mutex<Shared>, opener: Opener) -> bool {
    let now = Instant::now();
    let due: Vec<Kind> = shared.lock().unwrap().problems.iter().filter(|(k, r)| r.due(now) && want.contains_key(k) && !sources.contains_key(k)).map(|(k, _)| *k).collect();
    let mut opened = false;
    for kind in due {
        // Opened without the lock held: the window reads the problems.
        let result = open_source(kind, &want[&kind], opener);
        let mut s = shared.lock().unwrap();
        match result {
            Ok(source) => {
                log::info!("{} output opened again", kind.label());
                sources.insert(kind, source);
                s.problems.remove(&kind);
                opened = true;
            }
            Err(e) => {
                if let Some(r) = s.problems.get_mut(&kind) {
                    r.again(e, Instant::now());
                }
            }
        }
    }
    opened
}

/// The outputs `settings` makes, by kind: each one's sources.
fn sources_of(settings: &Settings) -> BTreeMap<Kind, Vec<(Signal, String)>> {
    let mut out: BTreeMap<Kind, Vec<(Signal, String)>> = BTreeMap::new();
    for (k, s, n) in sources(settings) {
        out.entry(k).or_default().push((s, n));
    }
    out
}

/// Open an output's sources and start its thread; what went wrong if any
/// would not open.
fn open_source(kind: Kind, signals: &[(Signal, String)], opener: Opener) -> Result<Source, String> {
    let sinks = signals.iter().map(|(_, name)| opener(kind, name).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
    Ok(start_source(signals.to_vec(), sinks))
}

fn start_source(signals: Vec<(Signal, String)>, mut sinks: Vec<Box<dyn Sink>>) -> Source {
    let (tx, rx) = mpsc::sync_channel::<Sent>(2);
    let died = Arc::new(Mutex::new(None));
    let why = died.clone();
    let carries: Vec<Signal> = signals.iter().map(|(s, _)| *s).collect();
    let thread = std::thread::Builder::new()
        .name("graphics-output".into())
        .spawn(move || {
            while let Ok((pictures, alpha, fps, at)) = rx.recv() {
                // The thread ends on a panic and the render thread finds
                // the queue closed; this is what it will say.
                let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    for ((sink, p), signal) in sinks.iter_mut().zip(&pictures).zip(&carries) {
                        sink.picture(p, alpha && *signal == Signal::Program, fps, at);
                    }
                }));
                if let Err(e) = sent {
                    *why.lock().unwrap() = Some(panic_text(&*e));
                    break;
                }
            }
        })
        .expect("start an output thread");
    Source { signals, tx, died, _thread: thread }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphic::{Color, Frame, Paint};
    use crate::render::{Content, Drawn, Look};

    /// What a recorder was given: its name, what it carries, the middle
    /// pixel, and whether alpha was on.
    type Got = (String, Signal, [u8; 4], bool);

    static GOT: Mutex<Vec<Got>> = Mutex::new(Vec::new());

    struct Recorder(String);

    impl Sink for Recorder {
        fn picture(&mut self, p: &Picture, alpha: bool, _: f64, _: Instant) {
            let i = ((p.height / 2 * p.width + p.width / 2) * 4) as usize;
            let signal = if self.0.ends_with("Fill") {
                Signal::Fill
            } else if self.0.ends_with("Key") {
                Signal::Key
            } else {
                Signal::Program
            };
            GOT.lock().unwrap().push((self.0.clone(), signal, p.bgra[i..i + 4].try_into().unwrap(), alpha));
        }
    }

    fn recorder(_: Kind, name: &str) -> anyhow::Result<Box<dyn Sink>> {
        Ok(Box::new(Recorder(name.to_string())))
    }

    static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    struct Null;

    impl Sink for Null {
        fn picture(&mut self, _: &Picture, _: bool, _: f64, _: Instant) {}
    }

    fn opening(_: Kind, name: &str) -> anyhow::Result<Box<dyn Sink>> {
        OPENED.lock().unwrap().push(name.to_string());
        Ok(Box::new(Null))
    }

    #[test]
    fn settings_waiting_are_all_applied_in_order() {
        // Waiting before the thread runs: two lots of settings. Neither
        // is skipped for the other, and the thread ends once the engine
        // has gone.
        let (tx, rx) = mpsc::channel();
        tx.send(Settings { on: vec![Kind::Omt], split: false, name: "Queued".into() }).unwrap();
        tx.send(Settings { on: vec![Kind::Omt], split: false, name: "Queued again".into() }).unwrap();
        drop(tx);
        run(rx, Arc::new(Mutex::new(Shared::default())), opening, Clock::new(), || None, Renderer::new());
        assert_eq!(*OPENED.lock().unwrap(), ["Queued", "Queued again"]);
    }

    /// The moments the pictures a timing output was given are of.
    static TIMES: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
    static TIMED_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    struct Timed;

    impl Sink for Timed {
        fn picture(&mut self, _: &Picture, _: bool, fps: f64, at: Instant) {
            assert_eq!(fps, FPS);
            TIMES.lock().unwrap().push(at);
        }
    }

    fn timed(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
        TIMED_OPEN.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(Box::new(Timed))
    }

    #[test]
    fn the_program_is_asked_at_every_frame_and_pictures_carry_its_time() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let clock = Clock::new();
        // Asked without anyone pushing; once the output is open it gives
        // three frames, of times of its own choosing, then nothing.
        let asked = Arc::new(AtomicUsize::new(0));
        let (theirs, mut given) = (asked.clone(), 0);
        let engine = Engine::start(timed, clock.clone(), move || {
            theirs.fetch_add(1, Ordering::SeqCst);
            (TIMED_OPEN.load(Ordering::SeqCst) && given < 3).then(|| {
                given += 1;
                Moment { scene: Scene::default(), width: 16, height: 16, at: given as f64 / 100.0 }
            })
        });
        let started = Instant::now();
        std::thread::sleep(Duration::from_millis(500));
        let (frames, elapsed) = (asked.load(Ordering::SeqCst) as f64, started.elapsed().as_secs_f64());
        assert!(frames >= 10.0 && frames <= elapsed * FPS + 3.0, "{frames} frames in {elapsed} s");
        engine.configure(Settings { on: vec![Kind::Omt], split: false, name: "Timed".into() });
        // The three, each stamped with its scene's time, and then the
        // last of them again once a second, stamped with when.
        let deadline = Instant::now() + Duration::from_secs(5);
        while TIMES.lock().unwrap().len() < 4 {
            assert!(Instant::now() < deadline, "{:?}", TIMES.lock().unwrap());
            std::thread::sleep(Duration::from_millis(10));
        }
        let times = TIMES.lock().unwrap().clone();
        assert_eq!(times[..3], [0.01, 0.02, 0.03].map(|at| clock.instant(at)));
        assert!(times[3] > clock.instant(1.0) && times[3] <= clock.instant(clock.now()), "sent again, at its own time");
    }

    struct Dying(usize);

    impl Sink for Dying {
        fn picture(&mut self, _: &Picture, _: bool, _: f64, _: Instant) {
            if self.0 == 0 {
                panic!("the receiver went away");
            }
            self.0 -= 1;
        }
    }

    fn dying(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
        Ok(Box::new(Dying(2)))
    }

    #[test]
    fn an_output_that_dies_is_dropped_and_reported() {
        // Always something new to send, so the output is reached.
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let theirs = asked.clone();
        let engine = Engine::start(dying, Clock::new(), move || {
            theirs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(Moment { scene: Scene::default(), width: 8, height: 8, at: 0.0 })
        });
        engine.configure(Settings { on: vec![Kind::Omt], split: false, name: "Dies".into() });
        let deadline = Instant::now() + Duration::from_secs(5);
        let problem = loop {
            if let Some(p) = engine.problems().remove(&Kind::Omt) {
                break p;
            }
            assert!(Instant::now() < deadline, "a dead output was never reported");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(problem.contains("Dies") && problem.contains("the receiver went away"), "{problem}");
        // The drawing goes on.
        let before = asked.load(std::sync::atomic::Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        assert!(asked.load(std::sync::atomic::Ordering::SeqCst) > before + 2 && engine.latest().is_some());
    }

    static REOPENS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// The first time it opens it dies at its first picture; after that it
    /// works.
    fn dies_once(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
        let n = REOPENS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(if n == 0 { Box::new(Dying(0)) } else { Box::new(Null) })
    }

    #[test]
    fn an_output_that_dies_is_opened_again_and_said_meanwhile() {
        let engine = Engine::start(dies_once, Clock::new(), move || Some(Moment { scene: Scene::default(), width: 8, height: 8, at: 0.0 }));
        engine.configure(Settings { on: vec![Kind::Omt], split: false, name: "Comes back".into() });
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut said = None;
        // Said while it waits, then gone once it is open again.
        while REOPENS.load(std::sync::atomic::Ordering::SeqCst) < 2 || !engine.problems().is_empty() {
            if let Some(p) = engine.problems().remove(&Kind::Omt) {
                said = Some(p);
            }
            assert!(Instant::now() < deadline, "never opened again: {said:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
        let said = said.expect("the dead output was said");
        assert!(said.contains("Comes back") && said.contains("trying again"), "{said}");
    }

    static REFUSALS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// Will not open the first three times.
    fn refuses(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
        let n = REFUSALS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if n < 3 {
            anyhow::bail!("port in use");
        }
        Ok(Box::new(Null))
    }

    #[test]
    fn an_output_that_will_not_open_is_tried_again_until_it_does() {
        let engine = Engine::start(refuses, Clock::new(), || None);
        engine.configure(Settings { on: vec![Kind::Omt], split: false, name: "Busy".into() });
        let deadline = Instant::now() + Duration::from_secs(5);
        while REFUSALS.load(std::sync::atomic::Ordering::SeqCst) < 4 || !engine.problems().is_empty() {
            assert!(Instant::now() < deadline, "tried {} times: {:?}", REFUSALS.load(std::sync::atomic::Ordering::SeqCst), engine.problems());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_wait_before_trying_again_doubles_up_to_a_limit() {
        let t = Instant::now();
        let mut r = Retry::first("gone".into(), t);
        assert!(!r.due(t) && r.due(t + RETRY_FIRST));
        r.again("gone".into(), t);
        assert!(!r.due(t + RETRY_FIRST) && r.due(t + RETRY_FIRST * 2));
        for _ in 0..20 {
            r.again("gone".into(), t);
        }
        assert!(r.due(t + RETRY_MOST) && !r.due(t + RETRY_MOST - Duration::from_millis(1)));
        assert_eq!(r.text(t), "gone; trying again in 30 s");
    }

    /// The moments each half of a pair was given, by its name.
    static PAIRED: Mutex<Vec<(String, f64)>> = Mutex::new(Vec::new());

    /// A fill slower than a frame, so the queue fills; the key is quick.
    struct Half(String, Instant);

    impl Sink for Half {
        fn picture(&mut self, _: &Picture, _: bool, _: f64, at: Instant) {
            if self.0.ends_with("Fill") {
                std::thread::sleep(Duration::from_millis(30));
            }
            PAIRED.lock().unwrap().push((self.0.clone(), at.duration_since(self.1).as_secs_f64()));
        }
    }

    static PAIR_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

    fn halves(_: Kind, name: &str) -> anyhow::Result<Box<dyn Sink>> {
        Ok(Box::new(Half(name.to_string(), *PAIR_START.get().unwrap())))
    }

    #[test]
    fn fill_and_key_go_out_as_a_pair_when_an_output_falls_behind() {
        let clock = Clock::new();
        PAIR_START.set(clock.instant(0.0)).unwrap();
        // A new picture at every frame, each of its own moment.
        let mut n = 0;
        let engine = Engine::start(halves, clock, move || {
            n += 1;
            Some(Moment { scene: Scene::default(), width: 8, height: 8, at: n as f64 })
        });
        engine.configure(Settings { on: vec![Kind::Omt], split: true, name: "Pair".into() });
        std::thread::sleep(Duration::from_millis(400));
        drop(engine);
        // Whatever was dropped was dropped from both: the key got the same
        // frames as the fill, in the same order.
        let got = PAIRED.lock().unwrap().clone();
        let of = |suffix: &str| got.iter().filter(|(n, _)| n.ends_with(suffix)).map(|(_, at)| at.round() as u64).collect::<Vec<_>>();
        let (fill, key) = (of("Fill"), of("Key"));
        assert!(fill.len() >= 3, "{got:?}");
        assert!(key.len() >= fill.len() && key[..fill.len()] == fill[..], "fill {fill:?}, key {key:?}");
        assert!(key.len() <= fill.len() + 1, "the key ran ahead: fill {fill:?}, key {key:?}");
    }

    #[test]
    fn a_panic_while_drawing_is_reported_and_the_thread_goes_on() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let asked = Arc::new(AtomicUsize::new(0));
        let theirs = asked.clone();
        let engine = Engine::start(recorder, Clock::new(), move || {
            let n = theirs.fetch_add(1, Ordering::SeqCst);
            if n == 3 {
                panic!("a layer it could not draw");
            }
            (!(3..=6).contains(&n)).then(|| Moment { scene: Scene::default(), width: 8, height: 8, at: 0.0 })
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        while asked.load(Ordering::SeqCst) < 10 {
            assert!(Instant::now() < deadline, "the thread stopped");
            std::thread::sleep(Duration::from_millis(10));
        }
        // A good frame since clears what was said; the panic was seen.
        assert_eq!(engine.fault(), None);
        assert!(engine.latest().is_some());
    }

    #[test]
    fn a_panic_that_goes_on_is_shown() {
        let engine = Engine::start(recorder, Clock::new(), || -> Option<Moment> { panic!("always") });
        let deadline = Instant::now() + Duration::from_secs(5);
        while engine.fault().is_none() {
            assert!(Instant::now() < deadline, "no fault reported");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(engine.fault().as_deref(), Some("always"));
    }

    /// The window's pictures drawn by `draw_shown` on a clock that moves
    /// only as they are drawn, each taking `cost` seconds: how many were
    /// drawn, and how far past `due` the last ended (how late the next air
    /// frame starts).
    fn window_draws(asks: usize, drew: bool, left: f64, last_ms: f64, cost: f64) -> (usize, f64) {
        let shared = Mutex::new(Shared { shown_ms: last_ms, ..Shared::default() });
        for i in 0..asks {
            shared.lock().unwrap().asked.insert(Shown::Sample(i), Asked { count: i as u64 + 1, scene: Scene::default(), width: 4, height: 4 });
        }
        let clock = std::cell::Cell::new(0.0);
        let mut drawn = 0;
        draw_shown(&shared, drew, left, || clock.get(), |_, w, h| {
            clock.set(clock.get() + cost);
            drawn += 1;
            Ok(Picture::clear(w, h))
        });
        (drawn, (clock.get() - left).max(0.0))
    }

    #[test]
    fn a_slow_window_picture_holds_air_up_by_one_picture_at_most() {
        let frame = 1.0 / FPS;
        // A large designer picture, slower than a frame, ten of them asked.
        let slow = 0.050;
        // A frame where air drew nothing: one is drawn, however slow, and
        // the next air frame is late by that one picture and no more.
        let (n, late) = window_draws(10, false, frame, 0.0, slow);
        assert_eq!(n, 1);
        assert!(late <= slow, "{late}");
        // Once one has been seen to take that long, none starts after an
        // air frame unless it is expected to end before the next is due.
        let (n, late) = window_draws(10, true, frame, slow * 1000.0, slow);
        assert_eq!((n, late), (0, 0.0));
        // Quick ones fill the time left and stop short of the next frame.
        let quick = 0.002;
        let (n, late) = window_draws(10, true, frame, quick * 1000.0, quick);
        assert!(n >= 6 && late <= quick, "{n} drawn, {late} late");
    }

    #[test]
    fn sources_are_named_for_what_they_carry() {
        let s = Settings { on: vec![Kind::Omt, Kind::Syphon], split: true, name: "Show".into() };
        let names: Vec<String> = sources(&s).into_iter().map(|(_, _, n)| n).collect();
        assert_eq!(names, ["Show Fill", "Show Key", "Show Fill", "Show Key"]);
        assert_eq!(sources(&Settings { split: false, ..s })[0], (Kind::Omt, Signal::Program, "Show".into()));
    }

    #[test]
    fn pictures_reach_the_outputs_split_into_fill_and_key() {
        // Half see-through red over the middle of a small canvas.
        let scene = Scene {
            layers: vec![Drawn {
                frame: Frame { x: 0.0, y: 0.0, w: 64.0, h: 36.0 },
                content: Content::Shape { form: crate::graphic::Form::Rectangle, fill: Paint::Solid(Color { r: 255, g: 0, b: 0, a: 128 }), radius: 0.0, stroke: None, shadow: None },
                look: Look::default(),
            }],
        };
        // Drawn once, before or after the outputs open: they get it
        // either way.
        let mut scene = Some(scene);
        let engine = Engine::start(recorder, Clock::new(), move || scene.take().map(|scene| Moment { scene, width: 64, height: 36, at: 0.0 }));
        engine.configure(Settings { on: vec![Kind::Omt], split: true, name: "Test".into() });
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let got = GOT.lock().unwrap().clone();
            let fill = got.iter().find(|g| g.0 == "Test Fill");
            let key = got.iter().find(|g| g.0 == "Test Key");
            if let (Some(f), Some(k)) = (fill, key) {
                assert_eq!(f.2[3], 255, "the fill is opaque");
                assert!(f.2[2].abs_diff(128) <= 1 && f.2[0] == 0, "red on black: {:?}", f.2);
                assert!(k.2[0].abs_diff(128) <= 1 && k.2[3] == 255, "the key is the alpha as grey: {:?}", k.2);
                assert!(!f.3 && !k.3, "neither carries alpha itself");
                break;
            }
            assert!(Instant::now() < deadline, "no pictures arrived: {got:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(engine.latest().is_some());
    }
}
