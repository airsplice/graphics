//! What is kept between launches: the project being worked on and the file
//! it came from (the working project, so nothing is lost on quitting), and
//! this computer's settings (outputs, windows, remote control).

use std::path::{Path, PathBuf};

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
        (Document { dir, file: working.file, dirty: working.dirty, dialog_open: false }, working.project, settings)
    }

    /// Keep `project` as the working project.
    pub fn keep(&self, project: &Project) {
        if let Some(dir) = &self.dir {
            keep_json(&dir.join("working.json"), &Working { file: self.file.clone(), project: project.clone(), dirty: self.dirty });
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
}
