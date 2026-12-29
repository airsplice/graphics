//! The window's state and what the user can do to it. `Studio` is the
//! root: it holds the show (`show::Show`: the project, its history, what
//! remotes set, the stage and the render engine), the data feeds and
//! remote control, and the models below.
//!
//! What is on air does not wait for the window. Playout is on the stage
//! (`crate::stage`), moved on and drawn by the render thread at every
//! frame; the window hands the stage the project when it changes
//! (`publish`), takes and takes out through it (`act`), and at each tick
//! takes in what happened there without it (`take_in`): `playout` here is
//! a copy for the window's own display.
//!
//! | Model | Holds |
//! |---|---|
//! | `document` | the project's file, unsaved changes, the working project and this computer's settings, kept between launches |
//! | `field` | which fields can be typed in, and text being edited on the canvas: its text, selection, keys and undo |
//! | `forms` | the panels' inputs and dropdowns, one per field or choice shown |
//! | `timeline` | the designer's timeline: its ruler, its playhead and a bar being dragged |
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
pub mod remotes;
pub mod show;
mod settings;
pub mod timeline;
mod typing;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, AppContext as _, Context, FocusHandle, KeyBinding, RenderImage, Task, Window, actions};

pub use document::{Document, Monitors, Pane, Panes, Screen, Settings};
pub use settings::Display;
pub use files::Samples;
pub use canvas::{Guide, Handle, Tool};
pub use design::{Arrange, LineUp};
pub use field::{CanvasText, Drag, Editing, Field, Held, Hue, PaintOf, Typed, Unit, Way};
pub use forms::{Choice, Pick, Picker, weight_name};
pub use timeline::{Grab, Part, Rehearsal, Spans, Timeline};

use crate::graphic::Item;
use crate::output::{self, Opener, Shown};
use crate::playout::Playout;
use crate::render::{Measure, Picture};
use crate::time::Clock;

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
        PlayTimeline,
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
        // Play the timeline from its playhead, or hold it, as editors do.
        KeyBinding::new("space", PlayTimeline, design),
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

/// A value that counts the times it is reached to be changed, so whether
/// it may have changed is known without comparing it: every `&mut` to it,
/// however it is taken, counts.
#[derive(Default)]
pub struct Counted<T> {
    value: T,
    changes: u64,
}

impl<T> Counted<T> {
    pub fn new(value: T) -> Self {
        Counted { value, changes: 0 }
    }

    /// How many times it has been reached to be changed.
    pub fn changes(&self) -> u64 {
        self.changes
    }
}

impl<T> std::ops::Deref for Counted<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> std::ops::DerefMut for Counted<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.changes = self.changes.wrapping_add(1);
        &mut self.value
    }
}

pub struct Studio {
    /// The project, its history, what remotes set and what is on air: the
    /// model this window draws.
    pub(super) show: gpui::Entity<show::Show>,
    /// What the window draws of the show, as it last was: the project and
    /// what is on air. Taken again whenever the show changes (`sync`, from
    /// the observer, and at once after the window changes it itself).
    pub(super) project: Arc<crate::graphic::Project>,
    pub(super) playout: Playout,
    /// Handles to the show's stage, engine and clock, which are shared.
    pub(super) stage: crate::stage::Stage,
    pub(super) engine: Arc<crate::output::Engine>,
    pub(super) clock: Clock,
    _observe_show: gpui::Subscription,
    /// The show's settings, as it last had them (shared, not copied):
    /// changed only through the show (`set_settings`).
    pub(super) settings: Arc<Settings>,
    /// The cued item with what is being typed in its fields, as the stage
    /// has it, and what it was made for.
    typed: Option<Item>,
    typed_for: Option<(Field, String, Option<usize>)>,
    /// The show's feeds, as the window reads them.
    pub(super) feeds: crate::data::Reader,
    /// The feeds' contents shown, by their count of changes.
    feeds_seen: u64,
    /// Measures text with the fonts air is drawn in (the render thread's
    /// renderer, which also draws the window's pictures).
    measure: Measure,
    /// The count the designer's picture and preview were last asked for
    /// at (none: nothing to show), and the count of the picture shown.
    design_asked: Option<u64>,
    design_seen: u64,
    preview_asked: Option<u64>,
    preview_seen: u64,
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
    /// The template's animation on the canvas, playing or held at a
    /// moment; none shows every layer where it was put.
    pub(super) rehearsal: Option<Rehearsal>,
    /// The designer's timeline.
    pub(super) timeline: Timeline,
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
    /// Something on air moved at the last tick: preview, which shows
    /// program with the next take in it, is drawn once more when it stops.
    was_moving: bool,
    /// A layer being dragged on the canvas.
    pub(super) drag: Option<canvas::Drag>,
    pub(super) canvas_bounds: crate::ui::widgets::BoundsCell,
    /// The full-screen windows, by display id.
    #[cfg_attr(test, allow(dead_code))]
    pub(super) screens: Vec<(String, gpui::AnyWindowHandle)>,
    /// Displays whose full-screen window would not open, by display id,
    /// until it is tried again.
    pub(super) screen_problems: BTreeMap<String, output::Retry>,
    /// What the status bar last said of the outputs, to draw it again when
    /// that changes.
    problems_shown: Option<String>,
    /// Remote control: the listeners, and what the status bar says of them.
    pub(super) remotes: gpui::Entity<remotes::Remotes>,
    _observe_remotes: gpui::Subscription,
    remote_tx: async_channel::Sender<crate::remote::Event>,
    /// A save or open dialog is showing: another is not opened over it.
    pub(super) dialog_open: bool,
    _show_saved: gpui::Subscription,
    _remote_events: Task<()>,
    _ticker: Task<()>,
    _on_quit: gpui::Subscription,
}

/// How often the window wakes: about 60 times a second. Only the window
/// is drawn from here; what is on air has the render thread's time.
const TICK: std::time::Duration = std::time::Duration::from_millis(16);

impl Studio {
    /// `store`: where the working project and settings are kept (none in
    /// tests); `opener`: what starts outputs.
    pub fn new(store: Option<PathBuf>, opener: Opener, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (doc, project, settings, set_aside) = Document::open(store);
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
        let clock = if cfg!(test) { Clock::standing(0.0) } else { Clock::new() };
        let show = show::Show::new(project, doc, settings, opener, clock.clone());
        let feeds = show.feeds();
        let settings = show.settings.clone();
        let (project, stage, engine) = (show.project.clone(), show.stage.clone(), show.engine.clone());
        let show = cx.new(|_| show);
        let observe_show = cx.observe(&show, |this, _, cx| this.sync(cx));
        let show_saved = cx.subscribe(&show, |this, _, saved: &show::Saved, cx| this.saved(saved, cx));
        let remotes = cx.new(|_| remotes::Remotes::default());
        let observe_remotes = cx.observe(&remotes, |_, _, cx| cx.notify());
        // What remotes ask for is carried out on the stage as it arrives;
        // only what they say of themselves comes here, for the status bar.
        let (remote_tx, remote_rx) = async_channel::unbounded();
        let remote_events = cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = remote_rx.recv().await {
                if this.update(cx, |this, cx| this.remote_event(event, cx)).is_err() {
                    break;
                }
            }
        });
        let mut studio = Studio {
            measure: engine.measure(),
            show,
            project,
            playout: Playout::default(),
            stage,
            engine,
            clock,
            _observe_show: observe_show,
            settings,
            typed: None,
            typed_for: None,
            feeds_seen: feeds.version(),
            feeds,
            design_asked: None,
            design_seen: 0,
            preview_asked: None,
            preview_seen: 0,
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
            timeline: Timeline::default(),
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
            // A kept file that was not used: the operator is told, since
            // the project they left is not the one on screen.
            notice: (!set_aside.is_empty()).then(|| (set_aside.join(". "), true)),
            program: None,
            program_key: None,
            design: None,
            design_stale: true,
            was_moving: false,
            drag: None,
            canvas_bounds: Default::default(),
            screens: Vec::new(),
            screen_problems: BTreeMap::new(),
            problems_shown: None,
            remotes,
            _observe_remotes: observe_remotes,
            remote_tx,
            dialog_open: false,
            _show_saved: show_saved,
            _remote_events: remote_events,
            _ticker: ticker,
            // The working project and settings still waiting are written
            // before the app goes. A save that has started gets the moment
            // the app allows on quitting to finish.
            _on_quit: cx.on_app_quit(|this, cx| {
                this.publish(cx);
                let show = this.show.read(cx);
                show.doc.flush();
                let running = show.save_running.clone();
                async move {
                    if let Some(running) = running {
                        let _ = running.recv().await;
                    }
                }
            }),
        };
        studio.template = studio.project.templates.first().map(|t| t.id.clone());
        studio.families = studio.measure.families();
        studio.apply_settings(cx);
        // The stage is handed the project as it was kept.
        let auto_advance = studio.settings.auto_advance;
        studio.with_show(cx, |s| s.start(auto_advance));
        studio
    }

    /// Seconds on the app's clock (a test's own clock in tests).
    pub(super) fn now(&self) -> f64 {
        self.clock.now()
    }

    /// The time of day, in seconds since local midnight, for clocks.
    pub(super) fn local_time() -> f64 {
        crate::time::local_time()
    }

    /// The project changed: keep it, hand it to the stage (what is on air
    /// is drawn again), and redraw.
    pub(super) fn changed(&mut self, cx: &mut Context<Self>) {
        // The one copy an edit makes: kept in history, and then handed to
        // the stage and kept as the working project.
        self.with_show(cx, |s| s.changed());
        self.touched(cx);
    }

    /// The project is not what was kept or saved: keep it, hand it to the
    /// stage and redraw. (A change the user made also goes in history; see
    /// `changed`.)
    pub(super) fn touched(&mut self, cx: &mut Context<Self>) {
        self.with_show(cx, |s| s.touched());
        self.publish(cx);
        self.design_stale = true;
        self.preview_stale = true;
        cx.notify();
    }

    /// Hand the stage what the window has changed since it last did: the
    /// project (kept as the working project too, from the same copy), the
    /// cued item, and what is being typed in its fields. The window's copy
    /// of what is on air is brought up to date.
    pub(super) fn publish(&mut self, cx: &mut Context<Self>) {
        // The cued item as a take would find it once what is typed is
        // kept; made again only when what is typed, or the project, has
        // changed.
        let typing = self.preview.clone().filter(|(f, _)| f.of_item()).map(|(f, text)| (f, text, self.item));
        if typing != self.typed_for || (typing.is_some() && self.show.read(cx).will_hand()) {
            self.typed = typing.as_ref().and_then(|(field, text, ix)| {
                let mut p = (*self.project).clone();
                self.set_field(&mut p, *field, text).ok()?;
                p.rundown.get((*ix)?).cloned()
            });
            self.typed_for = typing;
        }
        // The cue is handed over only when it was changed here: one a
        // remote moved meanwhile is still to be taken in.
        let (item, auto_advance, typed) = (self.item, self.settings.auto_advance, self.typed.clone());
        self.show.update(cx, |s, cx| {
            let cued = (item != s.cue_sent).then_some(item);
            s.cue_sent = item;
            // Said only when something was handed over or came back: this
            // runs at every tick, and the window is drawn again whenever
            // the show says it changed.
            if s.publish(cued, auto_advance, typed) || cued.is_some() || s.on_air_news() {
                cx.notify();
            }
        });
        self.sync(cx);
    }

    /// Change what is on air, as of `now`: the window's own takes and
    /// outs.
    pub(super) fn act(&mut self, now: f64, f: impl FnOnce(&mut Playout), cx: &mut Context<Self>) {
        self.with_show(cx, |s| s.act(now, f));
    }

    /// Change the show, and take what the window draws of it again at
    /// once (the observer would, but only once this call is over).
    pub(super) fn with_show<R>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut show::Show) -> R) -> R {
        let r = self.show.update(cx, |s, cx| {
            let r = f(s);
            cx.notify();
            r
        });
        self.sync(cx);
        r
    }

    /// Take what the window draws of the show again: the project and what
    /// is on air, shared, not copied.
    pub(super) fn sync(&mut self, cx: &App) {
        let s = self.show.read(cx);
        if !Arc::ptr_eq(&self.project, &s.project) {
            self.project = Arc::clone(&s.project);
        }
        if !Arc::ptr_eq(&self.settings, &s.settings) {
            self.settings = Arc::clone(&s.settings);
        }
        self.playout = s.playout.clone();
    }

    /// Change the settings, through the show. Not kept by itself:
    /// `apply_settings` or `keep_settings` write them.
    pub(super) fn set_settings<R>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Settings) -> R) -> R {
        self.with_show(cx, |s| f(s.settings_mut()))
    }

    /// Write the settings where they are kept, off this thread.
    pub(super) fn keep_settings(&self, cx: &App) {
        self.show.read(cx).keep_settings();
    }

    /// The document: the project's file and whether it is saved.
    pub(super) fn doc<'a>(&self, cx: &'a App) -> &'a Document {
        &self.show.read(cx).doc
    }

    /// Change the project: copied first if anything else holds it. Not an
    /// edit by itself: `changed` or `touched` say what it was.
    pub(super) fn edit_project<R>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut crate::graphic::Project) -> R) -> R {
        self.with_show(cx, |s| f(s.project_mut()))
    }

    /// Take in what remotes did on the stage without the window: what is
    /// typed is kept, as before a take from the keyboard; the item they
    /// cued is selected; and the field values they set are put in the
    /// project. Then the stage is handed what the window has changed.
    pub(super) fn take_in(&mut self, cx: &mut Context<Self>) {
        let news = self.stage.news();
        if news.took || news.cued.is_some() {
            self.commit_editing(cx);
            self.keep_typed(cx);
        }
        // Unless another was selected here since: that is the later choice.
        if let Some(cued) = news.cued
            && self.item == self.show.read(cx).cue_sent
        {
            self.show.update(cx, |s, _| s.cue_sent = cued);
            self.item = cued.filter(|i| *i < self.project.rundown.len());
            self.design_stale = true;
            self.preview_stale = true;
            cx.notify();
        }
        // At every tick, and mostly with nothing to put in: said only when there was.
        let set = self.show.update(cx, |s, cx| {
            let set = s.put_sets(&news.sets);
            if set {
                cx.notify();
            }
            set
        });
        if set {
            self.sync(cx);
            self.touched(cx);
        } else {
            self.publish(cx);
        }
    }

    pub(super) fn set_notice(&mut self, text: impl Into<String>, problem: bool) {
        self.notice = Some((text.into(), problem));
    }

    /// The name outputs are listed as.
    pub(super) fn output_name(&self, cx: &App) -> String {
        match self.settings.name.trim() {
            "" if self.doc(cx).file.is_some() => self.doc(cx).name(),
            "" => output::NAME.to_string(),
            n => n.to_string(),
        }
    }

    /// The window's own time: it takes in what happened on air, and draws
    /// its pictures. Nothing on air waits for this: the render thread
    /// moves playout on and draws the program whether it runs or not.
    pub(super) fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.now();
        let mut redraw = false;
        // The feeds are read again on their own thread.
        let feeds = self.feeds.version();
        if feeds != self.feeds_seen {
            self.feeds_seen = feeds;
            self.design_stale = true;
            self.preview_stale = true;
            redraw = true;
        }
        self.take_in(cx);
        // Preview is program with the next take in it: drawn while program
        // moves, once more when it stops, and when what is on air changed.
        let moving = self.playout.is_moving(&self.project, now);
        let changed = self.show.update(cx, |s, _| s.take_on_air_changed());
        if moving || self.was_moving || changed {
            self.was_moving = moving;
            self.preview_stale = true;
        }
        redraw |= changed;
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
        let playing = matches!(self.rehearsal, Some(Rehearsal::Playing { .. }));
        if playing && self.rehearsal_time().is_some_and(|t| t > self.rehearsal_length()) {
            self.rehearsal = None;
            self.design_stale = true;
        }
        // The caret blinks while text is edited.
        if self.editing.is_some() && ((now - self.caret_since) * 2.0).fract() < 0.05 {
            redraw = true;
        }
        if self.view == View::Design && (self.design_stale || self.design_moves() || playing) {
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
        // The render thread draws the window's pictures: the ones it has
        // drawn since are shown.
        if self.take_pictures(window) {
            redraw = true;
        }
        self.sync_screens(window, cx);
        // An output that failed says when it is tried again, counting down.
        let problems = Some(self.output_status(cx)).filter(|(_, problem)| *problem).map(|(text, _)| text);
        if problems != self.problems_shown {
            self.problems_shown = problems;
            redraw = true;
        }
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
    /// taken, what Take puts on air; or the cued item alone. Drawn by the
    /// render thread, with the renderer that draws air.
    fn draw_preview(&mut self, window: &mut Window) {
        let scene = self.item.filter(|i| *i < self.project.rundown.len()).map(|ix| {
            let base = if self.settings.preview_over_program { self.playout.clone() } else { Playout::default() };
            // With what is being typed in the cued item's fields.
            base.after_take(&self.design_project(), ix, &self.feeds, self.now(), Self::local_time())
        });
        match scene {
            Some(scene) => self.preview_asked = Some(self.engine.ask(Shown::Preview, scene, self.project.width, self.project.height)),
            None => {
                self.preview_asked = None;
                self.engine.forget(|s| s == Shown::Preview);
                if let Some(old) = self.preview_image.take() {
                    let _ = window.drop_image(old);
                }
            }
        }
    }

    /// Whether every picture the window asked the render thread for is
    /// drawn and shown (for tests).
    #[cfg(test)]
    pub(super) fn pictures_shown(&self) -> bool {
        let samples = self.samples.as_ref().is_none_or(|s| s.shown());
        // Feeds read again are in, and taken in by a tick.
        let feeds = self.feeds.current() && self.feeds_seen == self.feeds.version();
        feeds && !self.engine.drawing() && self.design_asked.is_none_or(|a| self.design_seen >= a) && self.preview_asked.is_none_or(|a| self.preview_seen >= a) && samples
    }

    /// Show the designer's picture and preview the render thread has drawn
    /// since they were last shown. Whether either changed.
    fn take_pictures(&mut self, window: &mut Window) -> bool {
        let mut changed = false;
        if let Some(asked) = self.design_asked
            && let Some((n, p)) = self.engine.shown(Shown::Design)
            && n > self.design_seen
            && n <= asked
        {
            self.design_seen = n;
            if let Some(old) = self.design.replace(to_render_image(&p)) {
                let _ = window.drop_image(old);
            }
            changed = true;
        }
        if let Some(asked) = self.preview_asked
            && let Some((n, p)) = self.engine.shown(Shown::Preview)
            && n > self.preview_seen
            && n <= asked
        {
            self.preview_seen = n;
            if let Some(old) = self.preview_image.replace(to_render_image(&p)) {
                let _ = window.drop_image(old);
            }
            changed = true;
        }
        changed
    }

    /// A still's tickers as they will be a few seconds in, moving on.
    fn ticker_running(&self, scene: &mut crate::render::Scene) {
        for d in &mut scene.layers {
            if let crate::render::Content::Ticker { elapsed, speed, .. } = &mut d.content {
                *elapsed = (d.frame.w / speed.max(1.0)) as f64 * 0.5 + (self.now() % 30.0);
            }
        }
    }

    /// The designer's picture, asked of the render thread, and the marks
    /// over it.
    fn draw_design(&mut self, window: &mut Window) {
        let Some(t) = self.template.clone() else {
            self.design_asked = None;
            self.engine.forget(|s| s == Shown::Design);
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
        let mut scene = match self.rehearsal_time() {
            Some(at) => Playout::rehearse(&project, &t, item.as_ref(), &self.feeds, at, Self::local_time()),
            None => Playout::still(&project, &t, item.as_ref(), &self.feeds, Self::local_time()),
        };
        // A ticker shows as it will a few seconds in.
        if self.rehearsal.is_none() {
            self.ticker_running(&mut scene);
        }
        self.measure_boxes(&project);
        self.design_asked = Some(self.engine.ask(Shown::Design, scene, project.width, project.height));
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
            let g = self.measure.text_geometry(&filled, style, bx.w, bx.h);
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
    /// while on (a second, or as long as its on-air animations take to go
    /// round once), out.
    fn rehearsal_length(&self) -> f64 {
        self.timeline_spans().map_or(0.0, |s| s.length())
    }

    /// Play the template's animation on the canvas from its start; or,
    /// while it plays or is held at a moment, stop it: the canvas shows
    /// every layer where it was put again.
    pub(super) fn preview_animation(&mut self, _: &PreviewAnimation, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.rehearsal = match self.rehearsal {
            Some(_) => None,
            None => Some(Rehearsal::Playing { since: self.now() }),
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
        let feeds = self.project.feeds.clone();
        if self.with_show(cx, |s| s.undo()) {
            self.restored(feeds, cx);
        }
    }

    pub(super) fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = self.editing.as_mut() {
            if e.redo() {
                cx.notify();
                return;
            }
            self.editing = None;
        }
        let feeds = self.project.feeds.clone();
        if self.with_show(cx, |s| s.redo()) {
            self.restored(feeds, cx);
        }
    }

    /// An earlier (or later) state of the project was put in place (the
    /// feeds were `feeds`): what is selected is kept where it still exists.
    fn restored(&mut self, feeds: Vec<crate::graphic::Feed>, cx: &mut Context<Self>) {
        let feeds_changed = feeds != self.project.feeds;
        if self.template.as_deref().is_none_or(|id| self.project.template(id).is_none()) {
            self.template = self.project.templates.first().map(|t| t.id.clone());
            self.select_only(None);
        }
        let layers = self.current_template().map_or(0, |t| t.layers.len());
        self.layer = self.layer.filter(|l| *l < layers);
        self.also.retain(|l| *l < layers);
        self.item = self.item.filter(|i| *i < self.project.rundown.len());
        if feeds_changed {
            // Read again by the show; drawn when they are in.
            self.design_stale = true;
            self.preview_stale = true;
        }
        self.publish(cx);
        self.design_stale = true;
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
