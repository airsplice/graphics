//! Project files: new, open, save, and replacing the project being worked
//! on; data feeds, which are files too.

use std::path::Path;

use gpui::{PathPromptOptions, PromptLevel};

use crate::graphic::samples::{self, Set};
use crate::graphic::theme::THEMES;
use crate::graphic::{Feed, Project};
use crate::project;

use super::*;

/// The samples chooser: the set and theme chosen, and their templates
/// drawn small.
pub struct Samples {
    pub set: Set,
    /// Into `THEMES`.
    pub theme: usize,
    pub previews: Vec<std::sync::Arc<gpui::RenderImage>>,
    /// What the previews show.
    drawn: Option<Chosen>,
    /// What was asked of the render thread, and the count each preview
    /// was asked at: shown once all have been drawn.
    asked: Option<(Chosen, Vec<u64>)>,
}

/// What the samples chooser shows: set, theme and canvas.
type Chosen = (Set, usize, u32, u32);

impl Samples {
    /// Whether the previews asked for are shown (for tests).
    #[cfg(test)]
    pub(super) fn shown(&self) -> bool {
        self.asked.as_ref().is_some_and(|(want, _)| self.drawn == Some(*want))
    }
}

impl Studio {
    fn is_empty(&self) -> bool {
        self.project.templates.is_empty() && self.project.rundown.is_empty()
    }

    /// Put `project` in place, with nothing on air.
    pub(super) fn load_project(&mut self, project: Project, file: Option<PathBuf>, cx: &mut Context<Self>) {
        self.with_show(cx, |s| s.load(project, file));
        self.template = self.project.templates.first().map(|t| t.id.clone());
        self.layer = None;
        self.item = None;
        self.editing = None;
        self.publish(cx);
        self.design_stale = true;
        self.preview_stale = true;
    }

    /// Replace the project, asking first unless there is nothing to lose.
    fn replace_project(&mut self, project: Project, file: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        // Loading takes everything off air, which is a loss too, saved or not.
        let on_air = !self.stage.on_air().0.is_empty();
        let unsaved = !self.is_empty() && self.doc(cx).dirty;
        if !on_air && !unsaved {
            self.load_project(project, file, cx);
            self.apply_settings(cx);
            cx.notify();
            return;
        }
        let mut detail = match (&self.doc(cx).file, unsaved) {
            (_, false) => String::new(),
            (Some(f), true) => format!("Changes not saved to {} are lost.", f.display()),
            (None, true) => "This project has not been saved to a file.".into(),
        };
        if on_air {
            if !detail.is_empty() {
                detail.push(' ');
            }
            detail.push_str("Everything on air goes off air.");
        }
        let answer = window.prompt(PromptLevel::Warning, "Replace the current project?", Some(&detail), &["Replace", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update(cx, |this, cx| {
                    this.load_project(project, file, cx);
                    this.apply_settings(cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(in crate::ui) fn new_project(&mut self, _: &NewProject, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_project(Project::default(), None, window, cx);
    }

    /// Open the samples chooser (or close it).
    pub(in crate::ui) fn open_samples(&mut self, _: &OpenSamples, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.settings_open = false;
        self.samples = match self.samples.take() {
            Some(_) => None,
            None => Some(Samples { set: Set::Streamer, theme: 0, previews: Vec::new(), drawn: None, asked: None }),
        };
        cx.notify();
    }

    pub(in crate::ui) fn close_samples(&mut self, cx: &mut Context<Self>) {
        // The previews' images are let go of on the next tick.
        if let Some(s) = self.samples.as_mut() {
            s.drawn = None;
        }
        self.samples_closing = true;
        cx.notify();
    }

    pub(in crate::ui) fn choose_sample(&mut self, set: Option<Set>, theme: Option<usize>, cx: &mut Context<Self>) {
        if let Some(s) = self.samples.as_mut() {
            s.set = set.unwrap_or(s.set);
            s.theme = theme.unwrap_or(s.theme).min(THEMES.len() - 1);
        }
        cx.notify();
    }

    /// The chosen samples, made for this project's canvas.
    fn chosen_samples(&self) -> Option<(Project, String)> {
        let s = self.samples.as_ref()?;
        let theme = &THEMES[s.theme];
        Some((samples::sample(s.set, theme, self.project.width, self.project.height), format!("{} in {}", s.set.label(), theme.name)))
    }

    /// Open the chosen samples as a new, unsaved project.
    pub(in crate::ui) fn open_chosen_samples(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, _)) = self.chosen_samples() else { return };
        self.close_samples(cx);
        self.replace_project(project, None, window, cx);
    }

    /// Add the chosen samples' templates and rundown to this project.
    pub(in crate::ui) fn add_chosen_samples(&mut self, cx: &mut Context<Self>) {
        let Some((samples, what)) = self.chosen_samples() else { return };
        let mut ids = std::collections::BTreeMap::new();
        for mut t in samples.templates {
            let id = self.project.next_template_id();
            ids.insert(t.id.clone(), id.clone());
            t.id = id;
            // Names stay unique: "Name strap 2".
            let base = t.name.clone();
            let mut n = 1;
            while self.project.templates.iter().any(|o| o.name == t.name) {
                n += 1;
                t.name = format!("{base} {n}");
            }
            self.edit_project(cx, |p| p.templates.push(t));
        }
        for mut item in samples.rundown {
            item.id = self.project.next_item_id();
            item.template = ids.get(&item.template).cloned().unwrap_or(item.template);
            self.edit_project(cx, |p| p.rundown.push(item));
        }
        self.close_samples(cx);
        self.template = ids.values().next().cloned().or(self.template.take());
        self.layer = None;
        self.set_notice(format!("Added {what}"), false);
        self.changed(cx);
    }

    /// Ask the render thread for the chooser's previews when its choice
    /// changes, and show them once it has drawn them all; let go of them
    /// when it closes. Whether anything changed.
    pub(super) fn draw_sample_previews(&mut self, window: &mut Window) -> bool {
        if self.samples_closing {
            self.samples_closing = false;
            self.engine.forget(|s| matches!(s, Shown::Sample(_)));
            if let Some(s) = self.samples.take() {
                for old in s.previews {
                    let _ = window.drop_image(old);
                }
            }
            return true;
        }
        let Some(s) = self.samples.as_ref() else { return false };
        let want = (s.set, s.theme, self.project.width, self.project.height);
        if s.drawn == Some(want) {
            return false;
        }
        if s.asked.as_ref().is_none_or(|(w, _)| *w != want) {
            let Some((project, _)) = self.chosen_samples() else { return false };
            let local = Self::local_time();
            let counts = project
                .templates
                .iter()
                .enumerate()
                .map(|(i, t)| self.engine.ask(Shown::Sample(i), Playout::still(&project, &t.id, None, &crate::graphic::text::NoData, local), project.width, project.height))
                .collect();
            if let Some(s) = self.samples.as_mut() {
                s.asked = Some((want, counts));
            }
            return false;
        }
        let Some((_, counts)) = s.asked.as_ref() else { return false };
        let drawn: Option<Vec<_>> = counts.iter().enumerate().map(|(i, n)| self.engine.shown(Shown::Sample(i)).filter(|(m, _)| m == n).map(|(_, p)| p)).collect();
        let Some(drawn) = drawn else { return false };
        let previews = drawn.iter().map(|p| super::to_render_image(p)).collect();
        if let Some(s) = self.samples.as_mut() {
            for old in std::mem::replace(&mut s.previews, previews) {
                let _ = window.drop_image(old);
            }
            s.drawn = Some(want);
        }
        true
    }

    pub(in crate::ui) fn open_project(&mut self, _: &OpenProject, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_open {
            return;
        }
        self.dialog_open = true;
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = rx.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.dialog_open = false;
                let Ok(Ok(Some(paths))) = chosen else { return };
                let Some(path) = paths.into_iter().next() else { return };
                this.open_path(&path, window, cx);
            });
        })
        .detach();
    }

    /// Read the project at `path` on the background executor (a big file,
    /// or one on a slow disk, does not hold the window up), then put it in
    /// place as Open does.
    pub(in crate::ui) fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let path = path.to_path_buf();
        let read = cx.background_executor().spawn({
            let path = path.clone();
            async move { project::load(&path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let loaded = read.await;
            let _ = this.update_in(cx, |this, window, cx| match loaded {
                Ok(p) => this.replace_project(p, Some(path), window, cx),
                Err(e) => {
                    this.set_notice(format!("Not opened: {e:#}"), true);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::ui) fn save_project(&mut self, _: &SaveProject, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        match self.doc(cx).file.clone() {
            Some(file) => self.save_to(&file, cx),
            None => self.save_project_as(&SaveProjectAs, window, cx),
        }
    }

    pub(in crate::ui) fn save_project_as(&mut self, _: &SaveProjectAs, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_open {
            return;
        }
        self.commit_editing(cx);
        self.dialog_open = true;
        let folder = self.doc(cx).file.as_deref().and_then(Path::parent).map(Path::to_path_buf).filter(|f| f.is_dir()).or_else(dirs::document_dir).or_else(dirs::home_dir).unwrap_or_default();
        let name = format!("{}.{}", self.doc(cx).name(), project::EXTENSION);
        let rx = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let chosen: Result<Option<PathBuf>, String> = match rx.await {
                Ok(Ok(path)) => Ok(path),
                Ok(Err(e)) => Err(format!("{e:#}")),
                Err(_) => Err("the save dialog closed".into()),
            };
            let _ = this.update(cx, |this, cx| {
                this.dialog_open = false;
                match chosen {
                    Ok(Some(path)) => this.save_to(&path, cx),
                    Ok(None) => cx.notify(),
                    Err(e) => {
                        this.set_notice(format!("Not saved: {e}"), true);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// Save the project to `path`, in the background (`Show::save_to`);
    /// `saved` hears how it went.
    pub(in crate::ui) fn save_to(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.show.update(cx, |s, cx| s.save_to(path, cx));
    }

    /// Whether a save is writing or waiting its turn (for tests).
    #[cfg(test)]
    pub(in crate::ui) fn saving(&self, cx: &App) -> bool {
        self.show.read(cx).saving()
    }

    /// A save finished: say so, and if the file moved, outputs take its
    /// name. The show has already marked it saved and moved its paths.
    pub(super) fn saved(&mut self, saved: &super::show::Saved, cx: &mut Context<Self>) {
        match &saved.result {
            Ok(()) => self.set_notice(format!("Saved {}", saved.path.display()), false),
            Err(e) => self.set_notice(format!("Not saved: {e}"), true),
        }
        self.sync(cx);
        if saved.moved {
            self.design_stale = true;
            self.preview_stale = true;
            self.apply_settings(cx);
        }
        self.publish(cx);
        cx.notify();
    }

    /// Read the feeds again, as the project lists them (off this thread;
    /// drawn when they are in).
    pub(in crate::ui) fn reload_feeds(&mut self, cx: &mut Context<Self>) {
        self.with_show(cx, |s| s.reload_feeds());
        self.design_stale = true;
        self.preview_stale = true;
    }

    pub(in crate::ui) fn add_feed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Add".into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this, cx| this.add_feed_paths(&paths, cx));
            }
        })
        .detach();
    }

    /// Add feeds reading `paths`, each named after its file.
    pub(in crate::ui) fn add_feed_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            let stem = path.file_stem().map_or("Feed".into(), |s| s.to_string_lossy().replace([':', '{', '}'], " "));
            let mut name = stem.clone();
            let mut n = 1;
            while self.project.feeds.iter().any(|f| f.name == name) {
                n += 1;
                name = format!("{stem} {n}");
            }
            self.edit_project(cx, |p| p.feeds.push(Feed { name, path: path.clone(), sheet: String::new(), other: Default::default() }));
        }
        self.reload_feeds(cx);
        self.changed(cx);
    }

    pub(in crate::ui) fn remove_feed(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.project.feeds.len() {
            self.edit_project(cx, |p| p.feeds.remove(ix));
            self.editing = None;
            self.reload_feeds(cx);
            self.changed(cx);
        }
    }

    /// Change the canvas size; templates keep their layout in pixels.
    pub(in crate::ui) fn set_canvas(&mut self, (w, h): (u32, u32), cx: &mut Context<Self>) {
        self.edit_project(cx, |p| (p.width, p.height) = (w, h));
        self.changed(cx);
    }
}
