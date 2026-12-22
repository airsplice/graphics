//! The window's state and what the user can do to it. `Studio` is the
//! root: it owns the project, playout, the render thread and outputs, the
//! data feeds and remote control, and the models below.
//!
//! | Model | Holds |
//! |---|---|
//! | `document` | the project's file, unsaved changes, the working project and this computer's settings, kept between launches |
//! | `field` | which fields can be typed in, and text being edited on the canvas: its text, selection, keys and undo |
//! | `forms` | the panels' inputs and dropdowns, one per field or choice shown |
//!
//! The rest are `impl Studio` by area: `design` (templates and layers),
//! `rundown` (items and playout), `typing` (fields, and text edited on
//! the canvas), `files`, `settings` and `canvas` (selecting, moving,
//! resizing and drawing layers in the designer).

pub(in crate::ui) mod boxes;
pub mod canvas;
pub mod color;
mod design;
pub mod document;
pub mod field;
mod files;
pub mod forms;
pub mod history;
mod rundown;
mod settings;
mod typing;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gpui::{App, Context, FocusHandle, KeyBinding, RenderImage, Task, Window, actions};

pub use document::{Document, Monitors, Pane, Panes, Screen, Settings};
pub use settings::Display;
pub use files::Samples;
pub use canvas::{Guide, Handle, Tool};
pub use design::{Arrange, LineUp};
pub use field::{CanvasText, Drag, Editing, Field, Held, Hue, PaintOf, Typed, Unit, Way};
pub use forms::{Choice, Pick, Picker, weight_name};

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
        UpdateLive,
        TakeOut,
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
        DuplicateSelected,
        EditText,
        NudgeLeft,
        NudgeRight,
        NudgeUp,
        NudgeDown,
        NudgeLeftFar,
        NudgeRightFar,
        NudgeUpFar,
        NudgeDownFar,
        BringToFront,
        BringForward,
        SendBackward,
        SendToBack,
        PointerTool,
        TextTool,
        RectangleTool,
        EllipseTool,
        LineTool,
        ImageTool,
        TickerTool,
        ClockTool,
        ZoomIn,
        ZoomOut,
        ZoomFit,
        PreviewAnimation,
        CommitField,
        AlignTextLeft,
        AlignTextCenter,
        AlignTextRight,
    ]
);

pub const STUDIO_CONTEXT: &str = "Studio";

pub fn bind_keys(cx: &mut App) {
    // Single keys only while nothing is being typed: "editing" is set
    // while text is edited on the canvas or any input has the focus.
    let playout = Some("Studio && Playout && !editing");
    let design = Some("Studio && Design && !editing");
    let keys = Some("Studio && !editing");
    let typing = Some("Studio && editing");
    cx.bind_keys([
        KeyBinding::new("secondary-1", ShowDesign, None),
        KeyBinding::new("secondary-2", ShowPlayout, None),
        KeyBinding::new("secondary-3", ShowData, None),
        KeyBinding::new("enter", Take, playout),
        KeyBinding::new("space", Take, playout),
        KeyBinding::new("shift-enter", TakeOut, playout),
        // Also while a field is being typed in: what Update is for.
        KeyBinding::new("secondary-u", UpdateLive, Some("Studio && Playout")),
        KeyBinding::new("secondary-backspace", AllOut, playout),
        KeyBinding::new("up", SelectUp, playout),
        KeyBinding::new("down", SelectDown, playout),
        KeyBinding::new("backspace", DeleteSelected, design),
        KeyBinding::new("delete", DeleteSelected, design),
        KeyBinding::new("secondary-backspace", DeleteSelected, design),
        KeyBinding::new("secondary-d", DuplicateSelected, design),
        KeyBinding::new("enter", EditText, design),
        KeyBinding::new("left", NudgeLeft, design),
        KeyBinding::new("right", NudgeRight, design),
        KeyBinding::new("up", NudgeUp, design),
        KeyBinding::new("down", NudgeDown, design),
        KeyBinding::new("shift-left", NudgeLeftFar, design),
        KeyBinding::new("shift-right", NudgeRightFar, design),
        KeyBinding::new("shift-up", NudgeUpFar, design),
        KeyBinding::new("shift-down", NudgeDownFar, design),
        KeyBinding::new("secondary-shift-]", BringToFront, design),
        KeyBinding::new("secondary-]", BringForward, design),
        KeyBinding::new("secondary-[", SendBackward, design),
        KeyBinding::new("secondary-shift-[", SendToBack, design),
        KeyBinding::new("v", PointerTool, design),
        KeyBinding::new("t", TextTool, design),
        KeyBinding::new("r", RectangleTool, design),
        KeyBinding::new("o", EllipseTool, design),
        KeyBinding::new("l", LineTool, design),
        KeyBinding::new("i", ImageTool, design),
        KeyBinding::new("k", TickerTool, design),
        KeyBinding::new("c", ClockTool, design),
        KeyBinding::new("secondary-=", ZoomIn, design),
        KeyBinding::new("secondary--", ZoomOut, design),
        KeyBinding::new("secondary-0", ZoomFit, design),
        // Justify text, selected or being typed, as presentation apps do.
        KeyBinding::new("secondary-l", AlignTextLeft, Some("Studio && Design")),
        KeyBinding::new("secondary-e", AlignTextCenter, Some("Studio && Design")),
        KeyBinding::new("secondary-r", AlignTextRight, Some("Studio && Design")),
        KeyBinding::new("escape", Escape, keys),
        KeyBinding::new("secondary-,", OpenSettings, None),
        KeyBinding::new("secondary-n", NewProject, None),
        KeyBinding::new("secondary-o", OpenProject, None),
        KeyBinding::new("secondary-s", SaveProject, None),
        KeyBinding::new("secondary-shift-s", SaveProjectAs, None),
        KeyBinding::new("secondary-z", Undo, None),
        KeyBinding::new("secondary-shift-z", Redo, None),
        KeyBinding::new("secondary-q", Quit, None),
        // Cut, copy, paste and select all: the text being edited on the
        // canvas, else the selected layers. Inputs keep their own.
        KeyBinding::new("secondary-x", CutText, Some("Studio")),
        KeyBinding::new("secondary-c", CopyText, Some("Studio")),
        KeyBinding::new("secondary-v", PasteText, Some("Studio")),
        KeyBinding::new("secondary-a", SelectAll, Some("Studio")),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, typing),
        // Cmd-Enter sets a field with several lines (Enter starts a line).
        KeyBinding::new("secondary-enter", CommitField, Some("Input")),
    ]);
}

/// What a name typed in a list renames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rename {
    Template(String),
    Layer(usize),
    Item(usize),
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
    /// The layer selected in the designer: the one the inspector shows.
    pub(super) layer: Option<usize>,
    /// Other layers selected with it.
    pub(super) also: Vec<usize>,
    /// What a press on the canvas does.
    pub(super) tool: Tool,
    /// The canvas's zoom, window pixels per canvas pixel; none to fit.
    pub(super) zoom: Option<f32>,
    /// Placeholders' values are marked on the canvas.
    pub(super) show_fields: bool,
    /// Where values from placeholders are drawn, in canvas pixels: each
    /// layer, rectangle and field.
    pub(super) marks: Vec<(usize, crate::graphic::Frame, String)>,
    /// The layer under the pointer.
    pub(super) hover: Option<usize>,
    /// Where a dragged edge snapped to.
    pub(super) guides: Vec<Guide>,
    /// What is being typed in a panel's field, shown on the canvas.
    pub(super) preview: Option<(Field, String)>,
    pub(super) forms: forms::Forms,
    /// A name being typed in a list: what it renames, and its input.
    pub(super) renaming: Option<(Rename, gpui::Entity<gpui_component::input::InputState>, gpui::Subscription)>,
    /// When the caret last moved, for its blink.
    pub(super) caret_since: f64,
    /// The template's animation playing on the canvas: since when.
    pub(super) rehearsal: Option<f64>,
    /// The font families text can be in.
    pub(super) families: Vec<String>,
    /// A number being changed by dragging its label: the field, where the
    /// drag started across, and the value then.
    pub(super) scrub: Option<(Field, f32, f32)>,
    /// The color picker: which color, and what part of it is being
    /// dragged.
    pub(super) picking: Option<(Hue, color::Part)>,
    /// Each color's hue as last picked, kept while it is grey or black
    /// (which have no hue of their own).
    pub(super) hues: std::collections::HashMap<Hue, f32>,
    /// The shape the toolbar's shape button draws: the last one picked.
    pub(super) shape_tool: Tool,
    /// The size each layer's text needs, by layer, for text sized to
    /// itself in the template in the designer, as last drawn.
    pub(super) measured: std::collections::HashMap<usize, (f32, f32)>,
    /// A panel's edge being dragged: which, where the drag started across
    /// and the width then.
    pub(super) resizing: Option<(Pane, f32, f32)>,
    /// Playout's preview: the selected item fully in, and what it was drawn
    /// for.
    pub(super) preview_image: Option<Arc<RenderImage>>,
    preview_stale: bool,
    /// The rundown item selected, by its place.
    pub(super) item: Option<usize>,
    pub(super) editing: Option<Editing>,
    /// The field whose last typed value was refused.
    pub(super) invalid: Option<Field>,
    pub(super) settings_open: bool,
    /// The window's title as last set: the project's name and the app's.
    pub(super) window_title: String,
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
    /// Something moved at the last tick: when it stops, its last frame is
    /// still to be drawn, however late the tick that finds it stopped.
    was_moving: bool,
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
    /// Saves to the project file asked for and not yet started, in order.
    save_queue: std::collections::VecDeque<files::SaveJob>,
    /// Closed when the save writing now has finished; none when no save is
    /// writing.
    save_running: Option<async_channel::Receiver<()>>,
    _remote_events: Task<()>,
    _ticker: Task<()>,
    _on_quit: gpui::Subscription,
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
            also: Vec::new(),
            tool: Tool::Pointer,
            zoom: None,
            show_fields: true,
            marks: Vec::new(),
            hover: None,
            guides: Vec::new(),
            preview: None,
            forms: Default::default(),
            renaming: None,
            caret_since: 0.0,
            rehearsal: None,
            families: Vec::new(),
            scrub: None,
            picking: None,
            hues: Default::default(),
            shape_tool: Tool::Rectangle,
            measured: Default::default(),
            resizing: None,
            preview_image: None,
            preview_stale: true,
            item: None,
            editing: None,
            invalid: None,
            settings_open: false,
            window_title: String::new(),
            samples: None,
            samples_closing: false,
            notice: None,
            program: None,
            program_key: None,
            design: None,
            design_stale: true,
            program_stale: true,
            was_moving: false,
            drag: None,
            canvas_bounds: Default::default(),
            screens: Vec::new(),
            remote: None,
            remote_tx,
            receiving: Default::default(),
            save_queue: Default::default(),
            save_running: None,
            _remote_events: remote_events,
            _ticker: ticker,
            // A save that has started gets the moment the app allows on
            // quitting to finish; the working project is kept anyway.
            _on_quit: cx.on_app_quit(|this, _| {
                let running = this.save_running.clone();
                async move {
                    if let Some(running) = running {
                        let _ = running.recv().await;
                    }
                }
            }),
        };
        studio.template = studio.project.templates.first().map(|t| t.id.clone());
        studio.families = studio.renderer.families();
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
        self.doc.edits += 1;
        self.doc.keep(&self.project);
        self.design_stale = true;
        self.program_stale = true;
        self.preview_stale = true;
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
            self.preview_stale = true;
            redraw = true;
        }
        if self.playout.tick(&self.project, now) {
            self.program_stale = true;
            redraw = true;
        }
        // Playout's picture: drawn while anything moves, once more on the
        // tick that finds it still (the last frame of an animation is
        // drawn at its end, not at the last tick before it), and once
        // after a change.
        let moving = self.playout.is_moving(&self.project, now);
        if moving || self.was_moving || self.program_stale {
            self.was_moving = moving;
            self.program_stale = false;
            // Preview is program with the next take in it.
            self.preview_stale = true;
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
        if self.rehearsal.is_some_and(|since| now - since > self.rehearsal_length()) {
            self.rehearsal = None;
            self.design_stale = true;
        }
        // The caret blinks while text is edited.
        if self.editing.is_some() && ((now - self.caret_since) * 2.0).fract() < 0.05 {
            redraw = true;
        }
        if self.view == View::Design && (self.design_stale || self.design_moves() || self.rehearsal.is_some()) {
            self.design_stale = false;
            self.draw_design(window);
            redraw = true;
        }
        if self.view == View::Playout && (self.preview_stale || self.preview_moves()) {
            self.preview_stale = false;
            self.draw_preview(window);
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

    /// The selected item's template, if it has a clock or ticker.
    fn preview_moves(&self) -> bool {
        use crate::graphic::LayerKind;
        self.item.and_then(|i| self.project.rundown.get(i)).and_then(|i| self.project.template(&i.template)).is_some_and(|t| t.layers.iter().any(|l| matches!(l.kind, LayerKind::Clock { .. } | LayerKind::Ticker { .. })))
    }

    /// Playout's preview: program as it will be once the cued item is
    /// taken, what Take puts on air; or the cued item alone.
    fn draw_preview(&mut self, window: &mut Window) {
        let image = self.item.filter(|i| *i < self.project.rundown.len()).map(|ix| {
            let base = if self.settings.preview_over_program { self.playout.clone() } else { Playout::default() };
            // With what is being typed in the cued item's fields.
            let scene = base.after_take(&self.design_project(), ix, &self.feeds, self.now(), Self::local_time());
            to_render_image(&self.renderer.render(&scene, self.project.width, self.project.height))
        });
        if let Some(old) = std::mem::replace(&mut self.preview_image, image) {
            let _ = window.drop_image(old);
        }
    }

    /// A still's tickers as they will be a few seconds in, moving on.
    fn ticker_running(&self, scene: &mut crate::render::Scene) {
        for d in &mut scene.layers {
            if let crate::render::Content::Ticker { elapsed, speed, .. } = &mut d.content {
                *elapsed = (d.frame.w / speed.max(1.0)) as f64 * 0.5 + (self.now() % 30.0);
            }
        }
    }

    fn draw_design(&mut self, window: &mut Window) {
        let Some(t) = self.template.clone() else {
            if let Some(old) = self.design.take() {
                let _ = window.drop_image(old);
            }
            return;
        };
        let mut project = self.design_project().into_owned();
        // A shape being drawn out shows as it will be.
        if let Some(canvas::Drag::Create { tool, from, to }) = self.drag.clone()
            && tool.is_shape()
            && let Some(l) = self.drawn_layer(tool, from, to)
            && let Some(tm) = project.templates.iter_mut().find(|tm| tm.id == t)
        {
            tm.layers.push(l);
        }
        // The selected item's fields when it fills this template in.
        let item = self.item.and_then(|i| project.rundown.get(i)).filter(|i| i.template == t).cloned();
        let mut scene = match self.rehearsal {
            Some(since) => Playout::rehearse(&project, &t, item.as_ref(), &self.feeds, self.now() - since, Self::local_time()),
            None => Playout::still(&project, &t, item.as_ref(), &self.feeds, Self::local_time()),
        };
        // A ticker shows as it will a few seconds in.
        if self.rehearsal.is_none() {
            self.ticker_running(&mut scene);
        }
        self.measure_boxes(&project);
        let picture = self.renderer.render(&scene, project.width, project.height);
        if let Some(old) = self.design.replace(to_render_image(&picture)) {
            let _ = window.drop_image(old);
        }
        self.marks = self.field_marks();
    }

    /// Where values from placeholders are drawn: each text layer's filled
    /// in values, by line.
    fn field_marks(&mut self) -> Vec<(usize, crate::graphic::Frame, String)> {
        use crate::graphic::LayerKind;
        let Some(t) = self.current_template().cloned() else { return Vec::new() };
        let mut out = Vec::new();
        for (i, layer) in t.layers.iter().enumerate() {
            let LayerKind::Text { style, .. } = &layer.kind else { continue };
            if layer.hidden || (self.editing.is_some() && self.layer == Some(i)) {
                continue;
            }
            let (filled, spans) = self.layer_fill(layer);
            if spans.is_empty() {
                continue;
            }
            let bx = self.box_of(i, layer);
            let g = self.renderer.text_geometry(&filled, style, bx.w, bx.h);
            let l = CanvasText { geometry: g, scale: 1.0, origin: gpui::Point::default() };
            for s in spans.iter().filter(|s| !s.out.is_empty()) {
                for line in l.geometry.lines.iter().filter(|line| line.start < s.out.end && s.out.start < line.end) {
                    let (a, b) = (s.out.start.max(line.start), s.out.end.min(line.end));
                    let x0 = f32::from(l.position(a, a == line.start && a > 0).x);
                    let x1 = f32::from(l.position(b, false).x);
                    if x1 > x0 {
                        let f = crate::graphic::Frame { x: bx.x + x0, y: bx.y + line.top, w: x1 - x0, h: l.geometry.line_height };
                        out.push((i, f, s.name.clone()));
                    }
                }
            }
        }
        out
    }

    /// How long the template's animation plays for on the canvas: in, a
    /// second on, out.
    fn rehearsal_length(&self) -> f64 {
        self.current_template().map_or(0.0, |t| t.in_length() + 1.0 + t.out_length())
    }

    /// Play the template's animation on the canvas, or stop it.
    pub(super) fn preview_animation(&mut self, _: &PreviewAnimation, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.rehearsal = match self.rehearsal {
            Some(_) => None,
            None => Some(self.now()),
        };
        self.design_stale = true;
        cx.notify();
    }

    pub(super) fn show_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.view = view;
        self.design_stale = true;
        self.preview_stale = true;
        cx.notify();
    }

    /// Start typing a new name in a list: the name's input takes the
    /// focus, all of it selected. Enter or leaving it sets it, Escape
    /// leaves it as it was.
    pub(super) fn start_rename(&mut self, what: Rename, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::AppContext as _;
        use gpui_component::input::{InputEvent, InputState};
        self.commit_editing(cx);
        let name = match &what {
            Rename::Template(id) => self.project.template(id).map(|t| t.name.clone()),
            Rename::Layer(i) => self.current_template().and_then(|t| t.layers.get(*i)).map(|l| l.name.clone()),
            Rename::Item(i) => self.project.rundown.get(*i).map(|i| i.name.clone()),
        }
        .unwrap_or_default();
        let state = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let target = what.clone();
        let sub = cx.subscribe_in(&state, window, move |this, state, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => {
                let name = state.read(cx).value().to_string();
                this.finish_rename(&target, Some(name), cx);
                window.focus(&this.focus);
            }
            InputEvent::Blur => {
                let name = state.read(cx).value().to_string();
                this.finish_rename(&target, Some(name), cx);
            }
            _ => {}
        });
        state.update(cx, |s, cx| s.focus(window, cx));
        // All of it selected, to type over.
        cx.defer_in(window, |_, window, cx| window.dispatch_action(Box::new(gpui_component::input::SelectAll), cx));
        self.renaming = Some((what, state, sub));
        cx.notify();
    }

    /// Set (or, with none, drop) the name being typed.
    pub(super) fn finish_rename(&mut self, what: &Rename, name: Option<String>, cx: &mut Context<Self>) {
        if self.renaming.as_ref().is_none_or(|(w, ..)| w != what) {
            return;
        }
        self.renaming = None;
        if let Some(name) = name {
            match what {
                Rename::Template(id) => self.rename_template(id, &name, cx),
                Rename::Layer(i) => self.rename_layer(*i, &name, cx),
                Rename::Item(i) => self.rename_item(*i, &name, cx),
            }
        }
        cx.notify();
    }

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
            self.select_only(None);
        }
        let layers = self.current_template().map_or(0, |t| t.layers.len());
        self.layer = self.layer.filter(|l| *l < layers);
        self.also.retain(|l| *l < layers);
        self.item = self.item.filter(|i| *i < self.project.rundown.len());
        if feeds_changed {
            self.reload_feeds();
        }
        let now = self.now();
        self.playout.tick(&self.project, now);
        self.doc.dirty = true;
        self.doc.edits += 1;
        self.doc.keep(&self.project);
        self.design_stale = true;
        self.program_stale = true;
        self.preview_stale = true;
        cx.notify();
    }

    pub(super) fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if self.settings_open {
            self.settings_open = false;
        } else if self.samples.is_some() {
            self.close_samples(cx);
        } else if self.view == View::Design {
            if self.tool != Tool::Pointer {
                self.tool = Tool::Pointer;
            } else {
                self.select_only(None);
            }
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
