//! The window's state and what the user can do to it. `Studio` is the
//! root: it owns the project, playout, the render thread and outputs, the
//! data feeds and remote control, and the models below.
//!
//! | Model | Holds |
//! |---|---|
//! | `document` | the project's file, unsaved changes, the working project and this computer's settings, kept between launches |
//! | `field` | which fields can be typed in, and the one being typed in: its text, selection, keys and undo |
//!
//! The rest are `impl Studio` by area: `design` (templates and layers),
//! `rundown` (items and playout), `typing`, `files`, `settings` and
//! `canvas` (dragging layers in the designer).

pub mod canvas;
mod design;
pub mod document;
pub mod field;
mod files;
pub mod history;
mod rundown;
mod settings;
mod typing;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gpui::{App, Context, FocusHandle, KeyBinding, RenderImage, Task, Window, actions};

pub use document::{Document, Screen, Settings};
pub use settings::Display;
pub use files::Samples;
pub use field::{Drag, Editing, Field, FieldLayout, Held, Hue, Typed, Unit, Way};

use crate::data::Feeds;
use crate::graphic::Project;
use crate::output::{self, Engine, Opener};
use crate::playout::Playout;
use crate::render::{Picture, Renderer};

actions!(
    graphics,
    [
        ShowDesign,
        ShowPlayout,
        ShowData,
        Take,
        TakeOut,
        Next,
        AllOut,
        SelectUp,
        SelectDown,
        DeleteSelected,
        Escape,
        OpenSettings,
        NewProject,
        OpenProject,
        SaveProject,
        SaveProjectAs,
        Undo,
        Redo,
        CutText,
        CopyText,
        PasteText,
        SelectAll,
        ShowCharacterPalette,
        OpenSamples,
        Quit,
    ]
);

pub const STUDIO_CONTEXT: &str = "Studio";

pub fn bind_keys(cx: &mut App) {
    // Single keys only while not typing in a field.
    let playout = Some("Studio && Playout && !editing");
    let design = Some("Studio && Design && !editing");
    let keys = Some("Studio && !editing");
    let typing = Some("Studio && editing");
    cx.bind_keys([
        KeyBinding::new("secondary-1", ShowDesign, None),
        KeyBinding::new("secondary-2", ShowPlayout, None),
        KeyBinding::new("secondary-3", ShowData, None),
        KeyBinding::new("enter", Take, playout),
        KeyBinding::new("space", Next, playout),
        KeyBinding::new("shift-enter", TakeOut, playout),
        KeyBinding::new("secondary-backspace", AllOut, playout),
        KeyBinding::new("up", SelectUp, keys),
        KeyBinding::new("down", SelectDown, keys),
        KeyBinding::new("secondary-backspace", DeleteSelected, design),
        KeyBinding::new("escape", Escape, keys),
        KeyBinding::new("secondary-,", OpenSettings, None),
        KeyBinding::new("secondary-n", NewProject, None),
        KeyBinding::new("secondary-o", OpenProject, None),
        KeyBinding::new("secondary-s", SaveProject, None),
        KeyBinding::new("secondary-shift-s", SaveProjectAs, None),
        KeyBinding::new("secondary-z", Undo, None),
        KeyBinding::new("secondary-shift-z", Redo, None),
        KeyBinding::new("secondary-q", Quit, None),
        KeyBinding::new("secondary-x", CutText, typing),
        KeyBinding::new("secondary-c", CopyText, typing),
        KeyBinding::new("secondary-v", PasteText, typing),
        KeyBinding::new("secondary-a", SelectAll, typing),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, typing),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Design,
    Playout,
    Data,
}

pub struct Studio {
    pub(super) project: Project,
    pub(super) doc: Document,
    /// Changes to the project, to undo and redo.
    pub(super) history: history::History,
    pub(super) settings: Settings,
    pub(super) playout: Playout,
    pub(super) engine: Engine,
    pub(super) feeds: Feeds,
    /// Draws the designer's canvas and the samples' previews, on the
    /// window's thread.
    renderer: Renderer,
    epoch: Instant,
    #[cfg(test)]
    pub(super) fake_now: Option<f64>,
    pub(super) focus: FocusHandle,
    pub(super) view: View,
    /// The template shown in the designer, by id.
    pub(super) template: Option<String>,
    /// The layer selected in the designer.
    pub(super) layer: Option<usize>,
    /// The rundown item selected, by its place.
    pub(super) item: Option<usize>,
    pub(super) editing: Option<Editing>,
    /// The fields drawn last, in order: where Tab goes next.
    pub(in crate::ui) field_order: Vec<Field>,
    /// The field whose last typed value was refused.
    pub(super) invalid: Option<Field>,
    pub(super) settings_open: bool,
    /// The samples chooser, while it is open.
    pub(super) samples: Option<Samples>,
    /// The chooser is closing: its previews go on the next tick.
    samples_closing: bool,
    /// A message for the status bar, and whether it is a problem.
    pub(super) notice: Option<(String, bool)>,
    /// The program picture and the designer's, as the window draws them.
    pub(super) program: Option<(Arc<Picture>, Arc<RenderImage>)>,
    /// The program's key (its alpha as grey), while a display shows it.
    pub(in crate::ui) program_key: Option<Arc<RenderImage>>,
    pub(super) design: Option<Arc<RenderImage>>,
    /// The designer's picture needs drawing again.
    design_stale: bool,
    /// Playout's scene needs drawing again even if nothing moves.
    program_stale: bool,
    /// A layer being dragged on the canvas.
    pub(super) drag: Option<canvas::Drag>,
    pub(super) canvas_bounds: crate::ui::widgets::BoundsCell,
    /// The full-screen windows, by display id.
    #[cfg_attr(test, allow(dead_code))]
    pub(super) screens: Vec<(String, gpui::AnyWindowHandle)>,
    /// Remote control running, as configured.
    pub(super) remote: Option<(crate::remote::Config, crate::remote::Remote)>,
    remote_tx: async_channel::Sender<crate::remote::Event>,
    /// Sources sending now.
    receiving: std::collections::BTreeSet<String>,
    _remote_events: Task<()>,
    _ticker: Task<()>,
}

/// How often the window wakes: about 60 times a second.
const TICK: std::time::Duration = std::time::Duration::from_millis(16);

impl Studio {
    /// `store`: where the working project and settings are kept (none in
    /// tests); `opener`: what starts outputs.
    pub fn new(store: Option<PathBuf>, opener: Opener, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (doc, project, settings) = Document::open(store);
        let focus = cx.focus_handle();
        window.focus(&focus);
        let ticker = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update_in(cx, |this, window, cx| this.tick(window, cx)).is_err() {
                    break;
                }
            }
        });
        let feeds = Feeds::new(&project.feeds, doc.file.as_deref().and_then(|f| f.parent()));
        // What remotes send is carried out as soon as it arrives.
        let (remote_tx, remote_rx) = async_channel::unbounded();
        let remote_events = cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = remote_rx.recv().await {
                if this.update(cx, |this, cx| this.remote_event(event, cx)).is_err() {
                    break;
                }
            }
        });
        let mut studio = Studio {
            history: history::History::new(&project),
            project,
            doc,
            settings,
            playout: Playout::default(),
            engine: Engine::start(opener),
            feeds,
            renderer: Renderer::new(),
            epoch: Instant::now(),
            #[cfg(test)]
            fake_now: None,
            focus,
            view: View::Design,
            template: None,
            layer: None,
            item: None,
            editing: None,
            field_order: Vec::new(),
            invalid: None,
            settings_open: false,
            samples: None,
            samples_closing: false,
            notice: None,
            program: None,
            program_key: None,
            design: None,
            design_stale: true,
            program_stale: true,
            drag: None,
            canvas_bounds: Default::default(),
            screens: Vec::new(),
            remote: None,
            remote_tx,
            receiving: Default::default(),
            _remote_events: remote_events,
            _ticker: ticker,
        };
        studio.template = studio.project.templates.first().map(|t| t.id.clone());
        studio.apply_settings(cx);
        studio
    }

    /// Seconds since the window opened (a test's own clock in tests).
    pub(super) fn now(&self) -> f64 {
        #[cfg(test)]
        if let Some(t) = self.fake_now {
            return t;
        }
        self.epoch.elapsed().as_secs_f64()
    }

    /// The time of day, in seconds since local midnight, for clocks.
    pub(super) fn local_time() -> f64 {
        use chrono::Timelike;
        let t = chrono::Local::now();
        t.num_seconds_from_midnight() as f64 + t.nanosecond() as f64 / 1e9
    }

    /// The project changed: keep it, draw again, and redraw.
    pub(super) fn changed(&mut self, cx: &mut Context<Self>) {
        self.history.changed(&self.project);
        self.doc.dirty = true;
        self.doc.keep(&self.project);
        self.design_stale = true;
        self.program_stale = true;
        cx.notify();
    }

    pub(super) fn set_notice(&mut self, text: impl Into<String>, problem: bool) {
        self.notice = Some((text.into(), problem));
    }

    /// The name outputs are listed as.
    pub(super) fn output_name(&self) -> String {
        match self.settings.name.trim() {
            "" if self.doc.file.is_some() => self.doc.name(),
            "" => output::NAME.to_string(),
            n => n.to_string(),
        }
    }

    pub(super) fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.now();
        let mut redraw = false;
        if self.feeds.poll() {
            self.design_stale = true;
            self.program_stale = true;
            redraw = true;
        }
        if self.playout.tick(&self.project, now) {
            self.program_stale = true;
            redraw = true;
        }
        // Playout's picture: drawn while anything moves, or once after a
        // change.
        let moving = self.playout.is_moving(&self.project, now);
        if moving || self.program_stale {
            self.program_stale = false;
            let scene = self.playout.scene(&self.project, &self.feeds, now, Self::local_time());
            self.engine.draw(scene, self.project.width, self.project.height, 60.0);
        }
        if let Some(p) = self.engine.latest()
            && self.program.as_ref().is_none_or(|(old, _)| !Arc::ptr_eq(old, &p))
        {
            let image = to_render_image(&p);
            // The key only while a display shows it.
            let key = self.settings.screens.iter().any(|(_, m)| *m == Screen::FillAndKey).then(|| to_render_image(&p.key()));
            if let Some(old) = std::mem::replace(&mut self.program_key, key) {
                let _ = window.drop_image(old);
            }
            if let Some((_, old)) = self.program.replace((p, image)) {
                let _ = window.drop_image(old);
            }
            redraw = true;
        }
        // The designer's picture, drawn here when the template changes (or
        // keeps changing: a clock or ticker in it).
        if self.view == View::Design && (self.design_stale || self.design_moves()) {
            self.design_stale = false;
            self.draw_design(window);
            redraw = true;
        }
        if self.draw_sample_previews(window) {
            redraw = true;
        }
        self.sync_screens(window, cx);
        if redraw {
            cx.notify();
        }
    }

    /// Whether the template in the designer has a clock or ticker.
    fn design_moves(&self) -> bool {
        use crate::graphic::LayerKind;
        self.current_template().is_some_and(|t| t.layers.iter().any(|l| matches!(l.kind, LayerKind::Clock { .. } | LayerKind::Ticker { .. })))
    }

    fn draw_design(&mut self, window: &mut Window) {
        let Some(t) = self.template.clone() else {
            if let Some(old) = self.design.take() {
                let _ = window.drop_image(old);
            }
            return;
        };
        // The selected item's fields when it fills this template in.
        let item = self.item.and_then(|i| self.project.rundown.get(i)).filter(|i| i.template == t).cloned();
        let mut scene = Playout::still(&self.project, &t, item.as_ref(), &self.feeds, Self::local_time());
        // A ticker shows as it will a few seconds in.
        for d in &mut scene.layers {
            if let crate::render::Content::Ticker { elapsed, speed, .. } = &mut d.content {
                *elapsed = (d.frame.w / speed.max(1.0)) as f64 * 0.5 + (self.now() % 30.0);
            }
        }
        let picture = self.renderer.render(&scene, self.project.width, self.project.height);
        if let Some(old) = self.design.replace(to_render_image(&picture)) {
            let _ = window.drop_image(old);
        }
    }

    pub(super) fn show_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.view = view;
        self.design_stale = true;
        cx.notify();
    }

    /// Take back the last change to the project.
    /// Undo: while typing in a field, what was typed there; then the
    /// project's last change.
    pub(super) fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            if e.undo() {
                cx.notify();
                return;
            }
            // Nothing typed to take back: let the field go, as it was.
            self.editing = None;
        }
        let Some(before) = self.history.undo(&self.project) else { return };
        self.restore(before, cx);
    }

    pub(super) fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            if e.redo() {
                cx.notify();
                return;
            }
            self.editing = None;
        }
        let Some(after) = self.history.redo(&self.project) else { return };
        self.restore(after, cx);
    }

    /// Put an earlier (or later) state of the project in place, keeping
    /// what is selected where it still exists.
    fn restore(&mut self, project: Project, cx: &mut Context<Self>) {
        let feeds_changed = project.feeds != self.project.feeds;
        self.project = project;
        if self.template.as_deref().is_none_or(|id| self.project.template(id).is_none()) {
            self.template = self.project.templates.first().map(|t| t.id.clone());
            self.layer = None;
        }
        let layers = self.current_template().map_or(0, |t| t.layers.len());
        self.layer = self.layer.filter(|l| *l < layers);
        self.item = self.item.filter(|i| *i < self.project.rundown.len());
        if feeds_changed {
            self.reload_feeds();
        }
        let now = self.now();
        self.playout.tick(&self.project, now);
        self.doc.dirty = true;
        self.doc.keep(&self.project);
        self.design_stale = true;
        self.program_stale = true;
        cx.notify();
    }

    pub(super) fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if self.settings_open {
            self.settings_open = false;
        } else if self.samples.is_some() {
            self.close_samples(cx);
        } else if self.view == View::Design {
            self.layer = None;
        }
        cx.notify();
    }
}

/// A picture as GPUI draws it.
pub fn to_render_image(p: &Picture) -> Arc<RenderImage> {
    // GPUI treats the buffer as BGRA regardless of the image type's name.
    let buffer = image::RgbaImage::from_raw(p.width, p.height, p.bgra.clone()).unwrap_or_else(|| image::RgbaImage::new(1, 1));
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}

#[cfg(test)]
mod tests;
