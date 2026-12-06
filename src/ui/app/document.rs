//! What is kept between launches: the project being worked on and the file
//! it came from (the working project, so nothing is lost on quitting), and
//! this computer's settings (outputs, windows, remote control).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::graphic::Project;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Working {
    /// The version of the `graphics` section the project was kept as;
    /// absent before there was one, version 1.
    #[serde(default = "first_version")]
    version: u64,
    file: Option<PathBuf>,
    project: Project,
    /// Changed since it was last saved to its file, or never saved.
    dirty: bool,
}

pub struct Document {
    /// Where the working project and settings are kept; none in tests that
    /// keep nothing.
    dir: Option<PathBuf>,
    /// The project file last opened or saved.
    pub file: Option<PathBuf>,
    /// Changed since last saved to its file.
    pub dirty: bool,
    /// A save or open dialog is showing: another is not opened over it.
    pub dialog_open: bool,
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

fn first_version() -> u64 {
    1
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: Option<PathBuf>) -> T {
    path.and_then(|p| std::fs::read(&p).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| log::warn!("ignoring an unreadable file: {e}")).ok())
        .unwrap_or_default()
}

impl Document {
    /// What is kept in `dir`: the document, its project, and the settings.
    pub fn open(dir: Option<PathBuf>) -> (Document, Project, Settings) {
        let mut working: Working = read_json(dir.as_ref().map(|d| d.join("working.json")));
        working.project.upgrade(working.version);
        let settings: Settings = read_json(dir.as_ref().map(|d| d.join("settings.json")));
        (Document { dir, file: working.file, dirty: working.dirty, dialog_open: false }, working.project, settings)
    }

    /// Keep `project` as the working project.
    pub fn keep(&self, project: &Project) {
        if let Some(dir) = &self.dir {
            keep_json(&dir.join("working.json"), &Working { version: crate::project::SECTION_VERSION, file: self.file.clone(), project: project.clone(), dirty: self.dirty });
        }
    }

    pub fn keep_settings(&self, settings: &Settings) {
        if let Some(dir) = &self.dir {
            keep_json(&dir.join("settings.json"), settings);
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
        doc.keep(&p);
        doc.keep_settings(&Settings { omt: true, screens: vec![("d1".into(), Screen::FillAndKey)], ..Settings::default() });
        let (again, project, settings) = Document::open(Some(dir.clone()));
        assert_eq!((project.width, again.dirty, again.name()), (1280, true, "Election".to_string()));
        assert!(settings.omt && settings.screens[0].1 == Screen::FillAndKey);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_working_project_from_before_sizing_is_brought_forward_and_one_kept_now_is_not() {
        use crate::graphic::{LayerKind, Sizing};
        let dir = std::env::temp_dir().join(format!("airsplice-graphics-working-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = r##"{"project":{"templates":[{"id":"t1","name":"T","layers":[{"name":"Line","text":{"text":"Back soon","style":{"size":50.0,"color":"#FFFFFF","align":"left"}},"frame":{"x":26.0,"y":813.0,"w":1600.0,"h":80.0}}]}]}}"##;
        std::fs::write(dir.join("working.json"), old).unwrap();
        let sizing = |p: &Project| match &p.templates[0].layers[0].kind {
            LayerKind::Text { style, .. } => style.sizing,
            _ => unreachable!(),
        };
        let (doc, mut project, _) = Document::open(Some(dir.clone()));
        assert_eq!(sizing(&project), Sizing::AutoWidth);
        if let LayerKind::Text { style, .. } = &mut project.templates[0].layers[0].kind {
            style.sizing = Sizing::Fixed;
        }
        doc.keep(&project);
        let (_, again, _) = Document::open(Some(dir.clone()));
        assert_eq!(sizing(&again), Sizing::Fixed);
        let _ = std::fs::remove_dir_all(dir);
    }
}
