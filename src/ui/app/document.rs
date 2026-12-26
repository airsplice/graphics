//! What is kept between launches: the project being worked on and the file
//! it came from (the working project, so nothing is lost on quitting), and
//! this computer's settings (outputs, windows, remote control).
//!
//! Both are written on a thread of their own (`graphics-keep`): the
//! window hands over what to keep and goes on, since the working project
//! is kept at every change, each step of a drag included, and a big one
//! takes a while to write. Only the newest handed over is written; what
//! waits is written before the app quits ([`Document::flush`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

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

/// The thread that writes what is kept.
struct Keeper {
    waiting: Arc<(Mutex<Waiting>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    fn start(dir: PathBuf) -> Keeper {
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
                        keep_json(&dir.join("working.json"), &Kept { file: &file, project: &project, dirty });
                    }
                    if let Some(settings) = settings {
                        keep_json(&dir.join("settings.json"), &settings);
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
    /// A save or open dialog is showing: another is not opened over it.
    pub dialog_open: bool,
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
}

/// The panels' widths (the templates list's height), in window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panes {
    pub layers: f32,
    pub inspector: f32,
    pub rundown: f32,
    pub item: f32,
    pub templates: f32,
}

impl Default for Panes {
    fn default() -> Self {
        Panes { layers: 248.0, inspector: 300.0, rundown: 288.0, item: 300.0, templates: 200.0 }
    }
}

impl Panes {
    /// The narrowest and widest a pane can be.
    pub fn range(pane: Pane) -> (f32, f32) {
        match pane {
            Pane::Layers | Pane::Rundown => (180.0, 520.0),
            Pane::Inspector | Pane::Item => (260.0, 560.0),
            Pane::Templates => (80.0, 600.0),
        }
    }

    pub fn get(&self, pane: Pane) -> f32 {
        let v = match pane {
            Pane::Layers => self.layers,
            Pane::Inspector => self.inspector,
            Pane::Rundown => self.rundown,
            Pane::Item => self.item,
            Pane::Templates => self.templates,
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

fn keep_json<T: Serialize>(path: &Path, value: &T) {
    let saved = serde_json::to_vec_pretty(value).map_err(anyhow::Error::from).and_then(|bytes| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    });
    if let Err(e) = saved {
        log::warn!("could not keep {}: {e}", path.display());
    }
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: Option<PathBuf>) -> T {
    path.and_then(|p| std::fs::read(&p).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| log::warn!("ignoring an unreadable file: {e}")).ok())
        .unwrap_or_default()
}

impl Document {
    /// What is kept in `dir`: the document, its project, and the settings.
    pub fn open(dir: Option<PathBuf>) -> (Document, Project, Settings) {
        let working: Working = read_json(dir.as_ref().map(|d| d.join("working.json")));
        let settings: Settings = read_json(dir.as_ref().map(|d| d.join("settings.json")));
        (Document { keeper: dir.map(Keeper::start), file: working.file, dirty: working.dirty, dialog_open: false, edits: 0, generation: 0 }, working.project, settings)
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
        let (mut doc, project, settings) = Document::open(Some(dir.clone()));
        assert_eq!((project, settings.osc_port, doc.name()), (Project::default(), 8100, "Untitled".to_string()));
        doc.file = Some(dir.join("Election.airsplice"));
        doc.dirty = true;
        let p = Project { width: 1280, height: 720, ..Project::default() };
        // Older ones still waiting are dropped for the newest.
        for width in [640, 800, 1280] {
            doc.keep(Arc::new(Project { width, ..p.clone() }));
        }
        doc.keep_settings(&Settings { omt: true, screens: vec![("d1".into(), Screen::FillAndKey)], ..Settings::default() });
        doc.flush();
        let (again, project, settings) = Document::open(Some(dir.clone()));
        assert_eq!((project.width, again.dirty, again.name()), (1280, true, "Election".to_string()));
        assert!(settings.omt && settings.screens[0].1 == Screen::FillAndKey);
        // Dropping the document writes what still waits.
        again.keep(Arc::new(Project { width: 1920, ..p }));
        drop(again);
        assert_eq!(Document::open(Some(dir.clone())).1.width, 1920);
        let _ = std::fs::remove_dir_all(dir);
    }
}
