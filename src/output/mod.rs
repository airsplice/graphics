//! Drawing and sending: a thread renders each new scene at the canvas size,
//! keeps the latest picture for the window and the full-screen outputs,
//! and hands it to each output switched on (OMT, Syphon, Spout), each on a
//! thread of its own behind a short queue, so a slow one drops its own
//! frames and holds nothing else up.
//!
//! An output sends the picture with its alpha, as one source; or, with
//! fill and key split, as two: the color on black ("Name Fill") and the
//! alpha as grey ("Name Key"), for switchers that key from a pair. While
//! nothing changes the last picture is sent again once a second, so a
//! receiver that connects later gets it.

#[cfg(target_os = "macos")]
mod syphon;

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::render::{Picture, Renderer, Scene};

/// The name outputs are shared as, without a project name of its own.
pub const NAME: &str = "Airsplice Graphics";

/// How often the last picture is sent again while nothing changes.
const RESEND: Duration = Duration::from_secs(1);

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
    /// `alpha`: whether the picture's alpha carries anything.
    fn picture(&mut self, picture: &Picture, alpha: bool, fps: f64);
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
    fn picture(&mut self, p: &Picture, alpha: bool, fps: f64) {
        let image = airsplice_omt::Image { alpha, ..airsplice_omt::Image::opaque(p.width as usize, p.height as usize, &p.bgra) };
        self.0.picture(image, fps, Instant::now());
    }
}

#[cfg(target_os = "windows")]
struct Spout(airsplice_spout::Spout);

#[cfg(target_os = "windows")]
impl Sink for Spout {
    fn picture(&mut self, p: &Picture, _: bool, _: f64) {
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

enum Job {
    Draw { scene: Scene, width: u32, height: u32, fps: f64 },
    Settings(Settings),
}

#[derive(Default)]
struct Shared {
    latest: Option<Arc<Picture>>,
    /// Why an output switched on is not running, by kind.
    problems: BTreeMap<Kind, String>,
    /// How long the last frame took to draw, in milliseconds.
    draw_ms: f64,
}

/// The render thread and the outputs.
pub struct Engine {
    tx: Option<SyncSender<Job>>,
    shared: Arc<Mutex<Shared>>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(opener: Opener) -> Self {
        // Scenes queue up only a little: the thread takes the newest.
        let (tx, rx) = mpsc::sync_channel(4);
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("graphics-render".into()).spawn(move || run(rx, s, opener)).ok();
        Engine { tx: Some(tx), shared, thread }
    }

    /// Draw `scene` and send it.
    pub fn draw(&self, scene: Scene, width: u32, height: u32, fps: f64) {
        if let Some(tx) = &self.tx {
            // Full: the thread is behind, and will take a newer one.
            let _ = tx.try_send(Job::Draw { scene, width, height, fps });
        }
    }

    pub fn configure(&self, settings: Settings) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Job::Settings(settings));
        }
    }

    /// The last picture drawn.
    pub fn latest(&self) -> Option<Arc<Picture>> {
        self.shared.lock().unwrap().latest.clone()
    }

    pub fn problems(&self) -> BTreeMap<Kind, String> {
        self.shared.lock().unwrap().problems.clone()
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

/// An output source on its own thread.
struct Source {
    signal: Signal,
    tx: SyncSender<(Arc<Picture>, bool, f64)>,
    _thread: JoinHandle<()>,
}

fn run(rx: Receiver<Job>, shared: Arc<Mutex<Shared>>, opener: Opener) {
    let mut renderer = Renderer::new();
    let mut sources: BTreeMap<(Kind, Signal), (String, Source)> = BTreeMap::new();
    let mut last: Option<(Arc<Picture>, bool, f64)> = None;
    let send = |sources: &BTreeMap<(Kind, Signal), (String, Source)>, picture: &Arc<Picture>, alpha: bool, fps: f64| {
        // Fill and key made once each, whichever outputs want them.
        let mut fill: Option<Arc<Picture>> = None;
        let mut key: Option<Arc<Picture>> = None;
        for (_, s) in sources.values() {
            let p = match s.signal {
                Signal::Program => picture.clone(),
                Signal::Fill => fill.get_or_insert_with(|| Arc::new(picture.fill())).clone(),
                Signal::Key => key.get_or_insert_with(|| Arc::new(picture.key())).clone(),
            };
            match s.tx.try_send((p, alpha && s.signal == Signal::Program, fps)) {
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => {}
            }
        }
    };
    loop {
        let job = match rx.recv_timeout(RESEND) {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) => {
                if let Some((p, alpha, fps)) = &last {
                    send(&sources, p, *alpha, *fps);
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match job {
            Job::Settings(settings) => {
                configure(&settings, &mut sources, &shared, opener);
                if let Some((p, alpha, fps)) = &last {
                    send(&sources, p, *alpha, *fps);
                }
            }
            Job::Draw { mut scene, mut width, mut height, mut fps } => {
                // Only the newest scene waiting is drawn.
                while let Ok(job) = rx.try_recv() {
                    match job {
                        Job::Draw { scene: s, width: w, height: h, fps: f } => {
                            (scene, width, height, fps) = (s, w, h, f);
                        }
                        // Settings are never skipped: they apply before
                        // the newest picture is sent.
                        Job::Settings(settings) => configure(&settings, &mut sources, &shared, opener),
                    }
                }
                let started = Instant::now();
                let picture = Arc::new(renderer.render(&scene, width, height));
                let alpha = picture.has_alpha();
                {
                    let mut s = shared.lock().unwrap();
                    s.latest = Some(picture.clone());
                    s.draw_ms = started.elapsed().as_secs_f64() * 1000.0;
                }
                send(&sources, &picture, alpha, fps);
                last = Some((picture, alpha, fps));
            }
        }
    }
}

/// Open the outputs `settings` asks for and close the others; why any
/// would not open is kept for the settings to show.
fn configure(settings: &Settings, sources: &mut BTreeMap<(Kind, Signal), (String, Source)>, shared: &Mutex<Shared>, opener: Opener) {
    let want = sources_of(settings);
    sources.retain(|k, (name, _)| want.get(k) == Some(name));
    let mut problems = BTreeMap::new();
    for (key, name) in want {
        if sources.contains_key(&key) {
            continue;
        }
        match opener(key.0, &name) {
            Ok(sink) => {
                sources.insert(key, (name, start_source(key.1, sink)));
            }
            Err(e) => {
                problems.insert(key.0, e.to_string());
            }
        }
    }
    shared.lock().unwrap().problems = problems;
}

fn sources_of(settings: &Settings) -> BTreeMap<(Kind, Signal), String> {
    sources(settings).into_iter().map(|(k, s, n)| ((k, s), n)).collect()
}

fn start_source(signal: Signal, mut sink: Box<dyn Sink>) -> Source {
    let (tx, rx) = mpsc::sync_channel::<(Arc<Picture>, bool, f64)>(2);
    let thread = std::thread::Builder::new()
        .name("graphics-output".into())
        .spawn(move || {
            while let Ok((p, alpha, fps)) = rx.recv() {
                sink.picture(&p, alpha, fps);
            }
        })
        .expect("start an output thread");
    Source { signal, tx, _thread: thread }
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
        fn picture(&mut self, p: &Picture, alpha: bool, _: f64) {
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
        fn picture(&mut self, _: &Picture, _: bool, _: f64) {}
    }

    fn opening(_: Kind, name: &str) -> anyhow::Result<Box<dyn Sink>> {
        OPENED.lock().unwrap().push(name.to_string());
        Ok(Box::new(Null))
    }

    #[test]
    fn settings_queued_behind_pictures_are_applied_not_skipped() {
        // Waiting before the thread runs: a picture, new settings, a newer
        // picture. The older picture is skipped; the settings are not.
        let (tx, rx) = mpsc::sync_channel(4);
        let draw = || Job::Draw { scene: Scene::default(), width: 8, height: 8, fps: 30.0 };
        tx.send(draw()).unwrap();
        tx.send(Job::Settings(Settings { on: vec![Kind::Omt], split: false, name: "Queued".into() })).unwrap();
        tx.send(draw()).unwrap();
        drop(tx);
        run(rx, Arc::new(Mutex::new(Shared::default())), opening);
        assert_eq!(*OPENED.lock().unwrap(), ["Queued"]);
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
        let engine = Engine::start(recorder);
        engine.configure(Settings { on: vec![Kind::Omt], split: true, name: "Test".into() });
        // Half see-through red over the middle of a small canvas.
        let scene = Scene {
            layers: vec![Drawn {
                frame: Frame { x: 0.0, y: 0.0, w: 64.0, h: 36.0 },
                content: Content::Shape { form: crate::graphic::Form::Rectangle, fill: Paint::Solid(Color { r: 255, g: 0, b: 0, a: 128 }), radius: 0.0, stroke: None },
                look: Look::default(),
            }],
        };
        engine.draw(scene, 64, 36, 60.0);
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
