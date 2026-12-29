//! What is kept between launches: the project being worked on and the file
//! it came from (the working project, so nothing is lost on quitting), and
//! this computer's settings (outputs, windows, remote control).
//!
//! Both are written on a thread of their own (`graphics-keep`): the
//! window hands over what to keep and goes on, since the working project
//! is kept at every change, each step of a drag included, and a big one
//! takes a while to write. Only the newest handed over is written; what
//! waits is written before the app quits ([`Document::flush`]).
//!
//! Each is one file read and written through a [`Store`], which gives it a
//! version and writes it whole or not at all. A file that cannot be read,
//! or that a newer version of the app wrote, is set aside and not written
//! over: the working project can be the only copy of a show.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use airsplice_file::store::{Loaded, Store};
use serde::{Deserialize, Serialize};

use crate::graphic::Project;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Working {
    file: Option<PathBuf>,
    project: Project,
    /// Changed since it was last saved to its file, or never saved.
    dirty: bool,
}

/// The working project as it is written: `Working`, around a project
/// shared with whoever else holds it.
#[derive(Serialize)]
struct Kept<'a> {
    file: &'a Option<PathBuf>,
    project: &'a Project,
    dirty: bool,
}

/// What waits to be written, the newest of each.
#[derive(Default)]
struct Waiting {
    working: Option<(Option<PathBuf>, Arc<Project>, bool)>,
    settings: Option<Settings>,
    /// The thread is writing what it took.
    writing: bool,
    /// Nothing more will come: the thread ends once nothing waits.
    closed: bool,
}

/// The version of `working.json` and of `settings.json` this build
/// writes. A file with no version, as they were before, is version 1.
const VERSION: u64 = 1;

/// The thread that writes what is kept.
struct Keeper {
    waiting: Arc<(Mutex<Waiting>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    /// The stores are the ones the files were read through: one whose
    /// file could not be moved aside does not write over it.
    fn start(working_store: Store, settings_store: Store) -> Keeper {
        let waiting: Arc<(Mutex<Waiting>, Condvar)> = Arc::default();
        let theirs = waiting.clone();
        let thread = std::thread::Builder::new()
            .name("graphics-keep".into())
            .spawn(move || {
                let (lock, changed) = &*theirs;
                let mut w = lock.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    let (working, settings) = (w.working.take(), w.settings.take());
                    if working.is_none() && settings.is_none() {
                        if w.closed {
                            break;
                        }
                        w = changed.wait(w).unwrap_or_else(|e| e.into_inner());
                        continue;
                    }
                    w.writing = true;
                    drop(w);
                    if let Some((file, project, dirty)) = working {
                        keep(&working_store, &Kept { file: &file, project: &project, dirty });
                    }
                    if let Some(settings) = settings {
                        keep(&settings_store, &settings);
                    }
                    w = lock.lock().unwrap_or_else(|e| e.into_inner());
                    w.writing = false;
                    changed.notify_all();
                }
            })
            .map_err(|e| log::warn!("nothing is kept between launches: {e}"))
            .ok();
        Keeper { waiting, thread }
    }

    fn put(&self, put: impl FnOnce(&mut Waiting)) {
        // No thread: nothing would ever take it.
        if self.thread.is_some() {
            let (lock, changed) = &*self.waiting;
            put(&mut lock.lock().unwrap_or_else(|e| e.into_inner()));
            changed.notify_all();
        }
    }

    /// Wait until everything handed over is written.
    fn flush(&self) {
        if self.thread.is_none() {
            return;
        }
        let (lock, changed) = &*self.waiting;
        let mut w = lock.lock().unwrap_or_else(|e| e.into_inner());
        while w.working.is_some() || w.settings.is_some() || w.writing {
            w = changed.wait(w).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Drop for Keeper {
    /// What waits is written first.
    fn drop(&mut self) {
        self.put(|w| w.closed = true);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub struct Document {
    /// Writes the working project and settings where they are kept; none
    /// in tests that keep nothing.
    keeper: Option<Keeper>,
    /// The project file last opened or saved.
    pub file: Option<PathBuf>,
    /// Changed since last saved to its file.
    pub dirty: bool,
    /// Counts changes to the project, so a save that finishes later can
    /// tell whether more was changed after what it wrote.
    pub edits: u64,
    /// Counts projects put in place (new, opened), so a save that finishes
    /// later can tell the document is no longer the one it wrote.
    pub generation: u64,
}

/// How a full-screen window on a display shows the graphics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    /// The graphics on black.
    Fill,
    /// The fill on the left half, the key (alpha as grey) on the right.
    FillAndKey,
}

/// This computer's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub omt: bool,
    pub syphon: bool,
    pub spout: bool,
    /// Fill and key as two sources each.
    pub split: bool,
    /// What outputs are listed as; empty for the project's name.
    pub name: String,
    /// Displays showing the graphics full screen, by their stable id.
    pub screens: Vec<(String, Screen)>,
    pub osc: bool,
    pub osc_port: u16,
    /// The address of this computer OSC is heard on; empty for every one.
    /// (Settings from before it was asked for have none: every one.)
    pub osc_address: String,
    /// MIDI notes and MIDI Show Control.
    pub midi: bool,
    pub msc_device: u8,
    /// Every MSC command format, or only video ones.
    pub msc_any_format: bool,
    /// The panels' widths, as dragged.
    pub panes: Panes,
    /// After a take, cue the next item in the rundown.
    pub auto_advance: bool,
    /// Preview shows program with the cued item taken; off, the cued item
    /// alone.
    pub preview_over_program: bool,
    /// How playout arranges preview and program.
    pub monitors: Monitors,
}

/// How playout arranges its preview and program monitors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Monitors {
    /// Whichever shows them larger in the room there is.
    #[default]
    Automatic,
    SideBySide,
    TopAndBottom,
}

/// A panel whose width can be dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// The designer's templates and layers.
    Layers,
    /// The designer's inspector.
    Inspector,
    Rundown,
    /// Playout's item panel.
    Item,
    /// The designer's templates list, down.
    Templates,
    /// The designer's timeline, up from the bottom.
    Timeline,
}

/// The panels' widths (the templates list's and the timeline's heights),
/// in window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panes {
    pub layers: f32,
    pub inspector: f32,
    pub rundown: f32,
    pub item: f32,
    pub templates: f32,
    pub timeline: f32,
}

impl Default for Panes {
    fn default() -> Self {
        Panes { layers: 248.0, inspector: 300.0, rundown: 288.0, item: 300.0, templates: 200.0, timeline: 196.0 }
    }
}

impl Panes {
    /// The narrowest and widest a pane can be.
    pub fn range(pane: Pane) -> (f32, f32) {
        match pane {
            Pane::Layers | Pane::Rundown => (180.0, 520.0),
            Pane::Inspector | Pane::Item => (260.0, 560.0),
            Pane::Templates => (80.0, 600.0),
            Pane::Timeline => (96.0, 480.0),
        }
    }

    pub fn get(&self, pane: Pane) -> f32 {
        let v = match pane {
            Pane::Layers => self.layers,
            Pane::Inspector => self.inspector,
            Pane::Rundown => self.rundown,
            Pane::Item => self.item,
            Pane::Templates => self.templates,
            Pane::Timeline => self.timeline,
        };
        let (lo, hi) = Self::range(pane);
        if v.is_finite() { v.clamp(lo, hi) } else { lo }
    }

    pub fn set(&mut self, pane: Pane, v: f32) {
        let (lo, hi) = Self::range(pane);
        let v = v.clamp(lo, hi).round();
        match pane {
            Pane::Layers => self.layers = v,
            Pane::Inspector => self.inspector = v,
            Pane::Rundown => self.rundown = v,
            Pane::Item => self.item = v,
            Pane::Templates => self.templates = v,
            Pane::Timeline => self.timeline = v,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            omt: false,
            syphon: false,
            spout: false,
            split: false,
            name: String::new(),
            screens: Vec::new(),
            osc: false,
            osc_port: 8100,
            osc_address: String::new(),
            midi: false,
            msc_device: 1,
            msc_any_format: true,
            panes: Panes::default(),
            auto_advance: true,
            preview_over_program: true,
            monitors: Monitors::Automatic,
        }
    }
}

fn keep<T: Serialize>(store: &Store, value: &T) {
    if let Err(e) = store.save(value) {
        log::warn!("could not keep {}: {e}", store.path().display());
    }
}

/// What `store` holds, or the default when there is nothing or it could
/// not be used. A file set aside is said in `notices`, as `what`.
fn read<T: serde::de::DeserializeOwned + Default>(store: &Store, what: &str, notices: &mut Vec<String>) -> T {
    match store.load() {
        Loaded::Read(kept) => kept,
        Loaded::Missing => T::default(),
        Loaded::SetAside(aside) => {
            let notice = aside.notice(what);
            log::warn!("{notice}");
            notices.push(notice);
            T::default()
        }
    }
}

impl Document {
    /// What is kept in `dir`: the document, its project, and the settings.
    /// Last, a sentence for the operator for each file that was there and
    /// was set aside, not used; the window shows them once it is there.
    pub fn open(dir: Option<PathBuf>) -> (Document, Project, Settings, Vec<String>) {
        let mut notices = Vec::new();
        let Some(dir) = dir else {
            return (Document { keeper: None, file: None, dirty: false, edits: 0, generation: 0 }, Project::default(), Settings::default(), notices);
        };
        let (working_store, settings_store) = (Store::new(dir.join("working.json"), VERSION), Store::new(dir.join("settings.json"), VERSION));
        let working: Working = read(&working_store, "The project kept from last time", &mut notices);
        let settings: Settings = read(&settings_store, "This computer's settings file", &mut notices);
        (Document { keeper: Some(Keeper::start(working_store, settings_store)), file: working.file, dirty: working.dirty, edits: 0, generation: 0 }, working.project, settings, notices)
    }

    /// Keep `project` as the working project, with the file it is from
    /// and whether it has unsaved changes, as they are now. It is written
    /// off this thread; a project handed over before and not yet written
    /// is dropped for this one.
    pub fn keep(&self, project: Arc<Project>) {
        if let Some(k) = &self.keeper {
            let (file, dirty) = (self.file.clone(), self.dirty);
            k.put(|w| w.working = Some((file, project, dirty)));
        }
    }

    /// Keep the settings, written off this thread as the project is.
    pub fn keep_settings(&self, settings: &Settings) {
        if let Some(k) = &self.keeper {
            let settings = settings.clone();
            k.put(|w| w.settings = Some(settings));
        }
    }

    /// Wait until what was handed over to keep is written: before
    /// quitting.
    pub fn flush(&self) {
        if let Some(k) = &self.keeper {
            k.flush();
        }
    }

    /// The name the title bar shows, and outputs are listed as.
    pub fn name(&self) -> String {
        self.file.as_deref().and_then(Path::file_stem).map_or("Untitled".into(), |s| s.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_working_project_and_settings_are_kept() {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-document-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut doc, project, settings, notices) = Document::open(Some(dir.clone()));
        assert_eq!((project, settings.osc_port, doc.name(), notices), (Project::default(), 8100, "Untitled".to_string(), Vec::new()));
        doc.file = Some(dir.join("Election.airsplice"));
        doc.dirty = true;
        let p = Project { width: 1280, height: 720, ..Project::default() };
        // Older ones still waiting are dropped for the newest.
        for width in [640, 800, 1280] {
            doc.keep(Arc::new(Project { width, ..p.clone() }));
        }
        doc.keep_settings(&Settings { omt: true, screens: vec![("d1".into(), Screen::FillAndKey)], ..Settings::default() });
        doc.flush();
        let (again, project, settings, notices) = Document::open(Some(dir.clone()));
        assert_eq!((project.width, again.dirty, again.name(), notices), (1280, true, "Election".to_string(), Vec::new()));
        assert!(settings.omt && settings.screens[0].1 == Screen::FillAndKey);
        // Dropping the document writes what still waits.
        again.keep(Arc::new(Project { width: 1920, ..p }));
        drop(again);
        assert_eq!(Document::open(Some(dir.clone())).1.width, 1920);
        // Both name their version, first.
        for name in ["working.json", "settings.json"] {
            assert!(std::fs::read_to_string(dir.join(name)).unwrap().starts_with("{\n  \"version\": 1,"), "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An empty folder of its own, for one test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn files_kept_before_they_had_versions_still_open() {
        let dir = folder("unversioned");
        // As the build before this one wrote them: no `version` key.
        let project = Project { width: 1280, height: 720, ..Project::default() };
        let working = serde_json::to_vec_pretty(&Kept { file: &Some(PathBuf::from("/shows/Election.airsplice")), project: &project, dirty: true }).unwrap();
        assert!(!String::from_utf8_lossy(&working).contains("\"version\""));
        std::fs::write(dir.join("working.json"), working).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"omt": true, "osc_port": 9000, "screens": [["d1", "fill_and_key"]], "panes": {"layers": 300.0}}"#).unwrap();
        let (doc, opened, settings, notices) = Document::open(Some(dir.clone()));
        assert_eq!(notices, Vec::<String>::new());
        assert_eq!((opened, doc.dirty, doc.name()), (project, true, "Election".to_string()));
        assert_eq!((settings.omt, settings.osc_port, settings.screens.clone(), settings.panes.layers), (true, 9000, vec![("d1".to_string(), Screen::FillAndKey)], 300.0));
        assert_eq!(settings.osc_address, "", "from before the address was asked for: every one");
        // Nothing was set aside.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        drop(doc);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unreadable_file_is_set_aside_and_said_not_taken_as_empty() {
        let dir = folder("unreadable");
        let cut_short = r#"{"file": "/shows/Election.airsplice", "project": {"width": 12"#;
        std::fs::write(dir.join("working.json"), cut_short).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"osc_port": "eighty"}"#).unwrap();
        let (doc, project, settings, notices) = Document::open(Some(dir.clone()));
        assert_eq!((project, settings, doc.file.clone(), doc.dirty), (Project::default(), Settings::default(), None, false));
        assert_eq!(notices.len(), 2, "{notices:?}");
        assert!(notices[0].starts_with("The project kept from last time was not opened (") && notices[0].ends_with("; it is set aside as working.rejected.json"), "{}", notices[0]);
        assert!(notices[1].starts_with("This computer's settings file was not opened (") && notices[1].ends_with("; it is set aside as settings.rejected.json"), "{}", notices[1]);
        // What is kept from here on does not touch what was set aside.
        doc.keep(Arc::new(Project::default()));
        doc.keep_settings(&Settings::default());
        drop(doc);
        assert_eq!(std::fs::read_to_string(dir.join("working.rejected.json")).unwrap(), cut_short);
        assert_eq!(std::fs::read_to_string(dir.join("settings.rejected.json")).unwrap(), r#"{"osc_port": "eighty"}"#);
        assert!(Document::open(Some(dir.clone())).3.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_from_a_newer_version_is_set_aside_and_said() {
        let dir = folder("newer");
        let newer = r#"{"version": 2, "file": "/shows/Election.airsplice", "project": {"width": 1280}, "dirty": true}"#;
        std::fs::write(dir.join("working.json"), newer).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"version": 7, "omt": true}"#).unwrap();
        let (doc, project, settings, notices) = Document::open(Some(dir.clone()));
        assert_eq!((project, settings, doc.file.clone(), doc.dirty), (Project::default(), Settings::default(), None, false));
        assert_eq!(
            notices,
            [
                "The project kept from last time was not opened (it was written by a newer version of this app (version 2; this reads up to 1)); it is set aside as working.rejected.json",
                "This computer's settings file was not opened (it was written by a newer version of this app (version 7; this reads up to 1)); it is set aside as settings.rejected.json",
            ]
        );
        drop(doc);
        assert_eq!(std::fs::read_to_string(dir.join("working.rejected.json")).unwrap(), newer);
        // Nothing was handed over to keep, so nothing took its place.
        assert!(!dir.join("working.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
