//! The show: the project and its history, what remotes have set, the data
//! feeds, the document (its file, unsaved changes, saves, and the writer
//! of the working project), this computer's settings, and what is on air
//! (the stage and the render engine). A GPUI entity, but with no window:
//! the window (`Studio`) draws it and turns what the user does into calls
//! on it, and tests drive it with no window at all.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Context, EventEmitter};

use super::Counted;
use super::document::{Document, Settings};
use super::history::History;
use crate::data::{Live, Reader};
use crate::graphic::{Item, Project};
use crate::output::{Engine, Opener};
use crate::playout::Playout;
use crate::stage::{Desk, Set, Stage};
use crate::time::Clock;

pub struct Show {
    /// Counted, so handing it to the stage at each tick knows whether it
    /// changed without comparing the whole of it; shared, so the window,
    /// history and the stage hold the same copy until it is changed
    /// (`project_mut`).
    pub project: Counted<Arc<Project>>,
    /// Changes to the project, to undo and redo.
    pub history: History,
    /// What is on air, as the stage last had it: for the window to show.
    pub playout: Playout,
    /// What is on air: playout, moved on and drawn by the render thread.
    pub stage: Stage,
    /// Shared with the window, which shows its pictures.
    pub engine: Arc<Engine>,
    /// The clock everything on air is timed by (in tests, one that stands
    /// where the test sets it).
    pub clock: Clock,
    /// The stage's count of changes to what is on air, as last seen, and
    /// whether it has changed since it was last asked.
    on_air_seen: u64,
    pub(super) on_air_changed: bool,
    /// The project has changed and is to be kept as the working project.
    pub project_stale: bool,
    /// The project's count of changes when the stage was last handed it.
    sent: Option<u64>,
    /// The cued item as the stage last had it from here, or here from it.
    pub(super) cue_sent: Option<usize>,
    /// The last of the remotes' sets put in the project.
    sets_through: u64,
    /// The field values remotes have set, by item and field: live data,
    /// kept apart from the states undo holds and laid over whichever of
    /// them undo or redo puts back. A value the user has since changed is
    /// theirs, and leaves.
    pub(super) fed: BTreeMap<(u32, String), String>,
    /// The data feeds the project lists, read on their own thread, for the
    /// stage and the window.
    feeds: Live,
    /// The project's file, whether it is saved, and the writer of the
    /// working project and the settings.
    pub doc: Document,
    /// This computer's settings: shared, so the window holds the same copy
    /// until they change (`settings_mut`).
    pub settings: Arc<Settings>,
    /// Saves asked for and not yet started, in order.
    saves: VecDeque<SaveJob>,
    /// Closed when the save writing now has finished; none when no save is
    /// writing. Waited for when the app quits.
    pub(super) save_running: Option<async_channel::Receiver<()>>,
}

/// A save asked for: the project as it was then, where to, and which
/// state of the document it came from.
struct SaveJob {
    project: Project,
    path: PathBuf,
    edits: u64,
    generation: u64,
}

/// A save has finished, written or not; the show is up to date with it
/// (moved to its folder and marked saved, unless it was edited meanwhile
/// or another project was put in place).
pub struct Saved {
    pub path: PathBuf,
    pub result: Result<(), String>,
    /// The document's file is now in another place: what is named after
    /// it, or reads from beside it, follows.
    pub moved: bool,
}

impl EventEmitter<Saved> for Show {}

impl Show {
    /// `project` with nothing on air, of `doc` (its feeds' relative paths
    /// are from its folder), with `settings`, drawn and sent by an engine
    /// that opens outputs with `opener`, timed by `clock`.
    pub fn new(project: Project, doc: Document, settings: Settings, opener: Opener, clock: Clock) -> Self {
        let feeds = Live::new(&project.feeds, doc.file.as_deref().and_then(Path::parent));
        let stage = Stage::new(clock.clone());
        stage.set_feeds(feeds.reader());
        let engine = Arc::new(Engine::start(opener, clock.clone(), stage.clone()));
        let project = Arc::new(project);
        Show {
            history: History::new(&project),
            project: Counted::new(project),
            playout: Playout::default(),
            stage,
            engine,
            clock,
            on_air_seen: 0,
            on_air_changed: false,
            project_stale: false,
            sent: None,
            cue_sent: None,
            sets_through: 0,
            fed: BTreeMap::new(),
            feeds,
            doc,
            settings: Arc::new(settings),
            saves: VecDeque::new(),
            save_running: None,
        }
    }

    /// The settings, to change; `keep_settings` writes them.
    pub fn settings_mut(&mut self) -> &mut Settings {
        Arc::make_mut(&mut self.settings)
    }

    /// Write the settings where they are kept, off this thread.
    pub fn keep_settings(&self) {
        self.doc.keep_settings(&self.settings);
    }

    /// The project is not what was kept or saved: it is kept, and handed
    /// to the stage, at the next `publish`.
    pub fn touched(&mut self) {
        self.doc.dirty = true;
        self.doc.edits += 1;
        self.project_stale = true;
    }

    /// The folder relative paths are read from: the project file's.
    pub fn folder(&self) -> Option<PathBuf> {
        self.doc.file.as_deref().and_then(Path::parent).map(Path::to_path_buf)
    }

    /// Write the project to `path` (with the extension added) on the
    /// background executor: what is saved is the project as it is now,
    /// and the document is marked saved (and moved to `path`) when that
    /// finishes, unless it was edited meanwhile. Saves run one after
    /// another, in the order asked for. Saved to another folder, relative
    /// paths of pictures and feeds are written for the new one, and
    /// become those once the save is done. `Saved` says when it is over.
    pub fn save_to(&mut self, path: &Path, cx: &mut Context<Self>) {
        let path = crate::project::with_extension(path);
        let from = self.folder();
        let project = match path.parent() {
            Some(to) => self.project.moved(from.as_deref(), to).into_owned(),
            None => (**self.project).clone(),
        };
        self.saves.push_back(SaveJob { project, path, edits: self.doc.edits, generation: self.doc.generation });
        self.start_save(cx);
    }

    /// Whether a save is writing or waiting its turn.
    pub fn saving(&self) -> bool {
        self.save_running.is_some() || !self.saves.is_empty()
    }

    /// Start the next queued save, unless one is writing.
    fn start_save(&mut self, cx: &mut Context<Self>) {
        if self.save_running.is_some() {
            return;
        }
        let Some(SaveJob { project, path, edits, generation }) = self.saves.pop_front() else { return };
        let (done, running) = async_channel::bounded::<()>(1);
        self.save_running = Some(running);
        let executor = cx.background_executor().clone();
        let target = path.clone();
        let written = executor.clone().spawn(async move {
            // Closed when the write is over, however it ends.
            let _done = done;
            let timer = executor.clone();
            crate::project::save_within(&project, &target, crate::project::LOCK_WAIT, move |d| timer.timer(d)).await
        });
        cx.spawn(async move |this, cx| {
            let result = written.await;
            let _ = this.update(cx, |this, cx| {
                this.save_running = None;
                this.saved(path, edits, generation, result, cx);
                this.start_save(cx);
            });
        })
        .detach();
    }

    /// A save finished, as it was asked for at `edits` of `generation`.
    fn saved(&mut self, path: PathBuf, edits: u64, generation: u64, result: anyhow::Result<()>, cx: &mut Context<Self>) {
        let mut moved = false;
        // Another project put in place meanwhile is not the one that was
        // saved: it keeps its own file and mark.
        if result.is_ok() && generation == self.doc.generation {
            moved = self.doc.file.as_deref() != Some(path.as_path());
            if moved && let Some(to) = path.parent() {
                self.moved_to_folder(to);
            }
            self.doc.file = Some(path.clone());
            // Edits made while it was written are not in the file.
            self.doc.dirty = self.doc.edits != edits;
            // Relative feed paths follow the file.
            if moved {
                self.reload_feeds();
            }
        }
        // Kept again, with its file and whether it is saved as they are now.
        self.project_stale = true;
        cx.emit(Saved { path, result: result.map_err(|e| format!("{e:#}")), moved });
        cx.notify();
    }

    /// The project file is now in `to`: relative paths of pictures and
    /// feeds, in the project and in every state undo and redo can put
    /// back, are made for it, so they find the same files. Not an edit.
    fn moved_to_folder(&mut self, to: &Path) {
        let from = self.folder();
        let from = from.as_deref();
        if let std::borrow::Cow::Owned(p) = self.project.moved(from, to) {
            *self.project_mut() = p;
        }
        self.history.map(|p| match p.moved(from, to) {
            std::borrow::Cow::Owned(p) => Some(Arc::new(p)),
            std::borrow::Cow::Borrowed(_) => None,
        });
    }

    /// The feeds' contents, for the window to draw with.
    pub fn feeds(&self) -> Reader {
        self.feeds.reader()
    }

    /// Read the feeds again, as the project lists them now, with relative
    /// paths from the project file's folder, on the feeds' own thread: this
    /// does not wait. The stage and the window read the same contents,
    /// which stay as they were until the new ones have been read.
    pub fn reload_feeds(&mut self) {
        let folder = self.folder();
        self.feeds.read_again(&self.project.feeds, folder.as_deref());
    }

    /// Hand the stage the project as it was kept (not kept again: it has
    /// not changed), at the start.
    pub fn start(&mut self, auto_advance: bool) {
        let project = self.history.current().clone();
        self.sent = Some(self.project.changes());
        let on_air = self.stage.publish(Desk { project: Some(project), auto_advance, ..Desk::default() });
        self.on_air(on_air);
    }

    /// The project, to change: copied first if the window, history or the
    /// stage holds it.
    pub fn project_mut(&mut self) -> &mut Project {
        Arc::make_mut(&mut self.project)
    }

    /// Seconds on the show's clock.
    pub fn now(&self) -> f64 {
        self.clock.now()
    }

    /// The user changed the project: one step to undo, and the copy made
    /// for it is the one handed to the stage and kept.
    pub fn changed(&mut self) {
        let now = Arc::clone(&self.project);
        // A fed value the user has changed is no longer the remote's.
        self.fed.retain(|(item, field), value| now.rundown.iter().find(|i| i.id == *item).is_none_or(|i| i.fields.get(field) == Some(value)));
        self.history.changed(&now);
    }

    /// Put `project` in place, from `file` (none: not saved to one), with
    /// nothing on air and nothing to undo, and read its feeds.
    pub fn load(&mut self, project: Project, file: Option<PathBuf>) {
        self.doc.file = file;
        self.doc.dirty = false;
        self.doc.edits += 1;
        self.doc.generation += 1;
        let now = self.now();
        self.act(now, |p| p.clear());
        let first = Arc::new(project);
        self.history = History::new(&first);
        self.fed.clear();
        *self.project = first;
        self.reload_feeds();
        self.project_stale = true;
    }

    /// Whether the next `publish` hands the stage the project.
    pub fn will_hand(&self) -> bool {
        self.project_stale || self.sent != Some(self.project.changes())
    }

    /// Hand the stage what has changed since it was last handed anything:
    /// the project (kept in `doc` as the working project too, from the
    /// same copy) when it may have changed, the cued item when `cued` says
    /// so, and the cued item with what is being typed in it. The copy of
    /// what is on air is brought up to date. Whether the project was
    /// handed over.
    pub fn publish(&mut self, cued: Option<Option<usize>>, auto_advance: bool, typed: Option<Item>) -> bool {
        // The stage's project is never other than this one: handed over
        // whenever it may have changed, whatever changed it. (Counted, not
        // compared: this runs at every tick.)
        let keep = std::mem::take(&mut self.project_stale);
        let project = (keep || self.sent != Some(self.project.changes())).then(|| Arc::clone(&self.project));
        let handed = project.is_some();
        if let Some(p) = &project {
            if keep {
                self.doc.keep(p.clone());
            }
            self.sent = Some(self.project.changes());
        }
        let on_air = self.stage.publish(Desk { project, cued, auto_advance, typed, through: self.sets_through });
        self.on_air(on_air);
        handed
    }

    /// What is on air, from the stage: the copy here.
    pub fn on_air(&mut self, (playout, revision): (Playout, u64)) {
        self.playout = playout;
        if revision != self.on_air_seen {
            self.on_air_seen = revision;
            self.on_air_changed = true;
        }
    }

    /// Whether what is on air has changed and nobody has asked yet.
    pub fn on_air_news(&self) -> bool {
        self.on_air_changed
    }

    /// Whether what is on air changed since this was last asked.
    pub fn take_on_air_changed(&mut self) -> bool {
        std::mem::take(&mut self.on_air_changed)
    }

    /// Change what is on air, as of `now`: the window's own takes and
    /// outs.
    pub fn act(&mut self, now: f64, f: impl FnOnce(&mut Playout)) {
        let on_air = self.stage.act(now, f);
        self.on_air(on_air);
    }

    /// Put the field values remotes set in the project: kept and saved
    /// with it, but not as an undo step (a score feed would push the
    /// user's own steps out). They are remembered apart (`fed`), so an
    /// undo or redo, which puts a whole older state back, does not take
    /// them back. Whether any changed the project.
    pub fn put_sets(&mut self, sets: &[Set]) -> bool {
        let mut set = false;
        let through = self.sets_through;
        for s in sets.iter().filter(|s| s.seq > through) {
            let has = |p: &Project, i: &Item| i.id == s.item && p.template(&i.template).is_some_and(|t| t.fields.iter().any(|f| f.name == s.field));
            let project = Arc::clone(&self.project);
            if let Some(ix) = project.rundown.iter().position(|i| has(&project, i))
                && project.rundown[ix].fields.get(&s.field) != Some(&s.value)
            {
                self.project_mut().rundown[ix].fields.insert(s.field.clone(), s.value.clone());
                self.fed.insert((s.item, s.field.clone()), s.value.clone());
                set = true;
            }
        }
        self.sets_through = sets.iter().map(|s| s.seq).fold(self.sets_through, u64::max);
        if set {
            // The copy the stage is handed is the one the next change is
            // measured from.
            let now = Arc::clone(&self.project);
            self.history.moved_to(&now);
            self.project_stale = true;
        }
        set
    }

    /// The project as it is now, shared with history when nothing has
    /// changed since its last state.
    fn project_arc(&self) -> Arc<Project> {
        let last = self.history.current();
        if Arc::ptr_eq(last, &self.project) || **last == **self.project { last.clone() } else { Arc::clone(&self.project) }
    }

    /// Undo the last change; whether there was one.
    pub fn undo(&mut self) -> bool {
        let now = self.project_arc();
        let Some(before) = self.history.undo(&now) else { return false };
        self.restore(before);
        true
    }

    /// Redo what the last undo took back; whether there was one.
    pub fn redo(&mut self) -> bool {
        let now = self.project_arc();
        let Some(after) = self.history.redo(&now) else { return false };
        self.restore(after);
        true
    }

    /// Put an earlier (or later) state of the project in place, with what
    /// remotes have set since laid over it.
    fn restore(&mut self, project: Arc<Project>) {
        let feeds_changed = project.feeds != self.project.feeds;
        *self.project = project;
        for ((item, field), value) in &self.fed {
            let known = |p: &Project, i: &Item| p.template(&i.template).is_some_and(|t| t.fields.iter().any(|f| f.name == *field));
            let project = &*self.project;
            if let Some(ix) = project.rundown.iter().position(|i| i.id == *item && known(project, i))
                && project.rundown[ix].fields.get(field) != Some(value)
            {
                Arc::make_mut(&mut *self.project).rundown[ix].fields.insert(field.clone(), value.clone());
            }
        }
        // The state history holds is the one handed to the stage.
        let now = Arc::clone(&self.project);
        self.history.moved_to(&now);
        if feeds_changed {
            self.reload_feeds();
        }
        // Not what was saved. Items no longer in the rundown go from air
        // at once.
        self.touched();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::graphic::presets::{self, Preset};
    use crate::output::{Kind, Sink};
    use crate::remote::Command;

    fn no_outputs(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
        anyhow::bail!("no outputs in this test")
    }

    /// A lower third (field `Name`) and one item filling it in.
    fn project() -> Project {
        let mut p = Project::default();
        p.templates.push(presets::template(Preset::LowerThird, "t1".into(), p.width, p.height));
        let item = p.item_for(&p.templates[0]);
        p.rundown.push(item);
        p
    }

    #[test]
    fn a_show_is_edited_undone_set_by_remotes_and_played_with_no_window() {
        let clock = Clock::standing(0.0);
        let mut show = Show::new(project(), Document::open(None).0, Settings::default(), no_outputs, clock.clone());
        show.start(false);
        // An edit is a step to undo, and the stage has it.
        let name = show.project.rundown[0].name.clone();
        show.project_mut().rundown[0].name = "Renamed".into();
        show.changed();
        assert!(show.publish(None, false, None));
        assert_eq!(show.stage.project().rundown[0].name, "Renamed");
        assert!(!show.publish(None, false, None), "nothing changed, nothing handed over");
        // A remote's set is in the project, not a step to undo, and stays
        // through an undo.
        show.stage.command(Command::Set { entry: 1, field: "Name".into(), value: "Ada".into() });
        assert!(show.put_sets(&show.stage.news().sets));
        show.publish(None, false, None);
        assert!(show.undo());
        show.publish(None, false, None);
        let item = &show.project.rundown[0];
        assert_eq!((item.name.as_str(), item.fields["Name"].as_str()), (name.as_str(), "Ada"));
        assert!(!show.undo(), "the set was not a step");
        assert_eq!(show.stage.project().rundown[0].fields["Name"], "Ada");
        // Taken: on air, and drawn by the engine.
        let item = show.project.rundown[0].clone();
        let template = show.project.template("t1").cloned();
        show.act(0.0, |p| p.take_item(&item, template.as_ref(), 0.0));
        assert!(show.take_on_air_changed() && !show.playout.is_empty());
        clock.set(10.0);
        let deadline = Instant::now() + Duration::from_secs(5);
        while show.engine.latest().is_none_or(|p| !p.has_alpha() && p.bgra.iter().all(|b| *b == 0)) {
            assert!(Instant::now() < deadline, "never drawn");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Out.
        show.act(10.0, |p| p.take_out_all(10.0));
        clock.set(20.0);
        show.publish(None, false, None);
        assert!(show.playout.is_empty());
    }

    /// A show with no window, started.
    fn show() -> Show {
        let mut show = Show::new(project(), Document::open(None).0, Settings::default(), no_outputs, Clock::standing(0.0));
        show.start(false);
        show
    }

    /// What a remote's set does: the set handed to the stage, then taken in.
    fn remote_set(show: &mut Show, field: &str, value: &str) -> bool {
        show.stage.command(Command::Set { entry: 1, field: field.into(), value: value.into() });
        let sets = show.stage.news().sets;
        show.put_sets(&sets)
    }

    /// A user's edit of the item's `Name` field, as typing into it makes.
    fn type_name(show: &mut Show, value: &str) {
        show.project_mut().rundown[0].fields.insert("Name".into(), value.into());
        show.changed();
    }

    #[test]
    fn a_remote_set_of_a_field_the_template_lacks_is_ignored_and_a_set_is_not_an_undo_step() {
        let mut show = show();
        assert!(!remote_set(&mut show, "Nonsense", "x"));
        assert!(!show.project.rundown[0].fields.contains_key("Nonsense"), "not stored");
        // A user's change, then a remote's sets, then undo: the user's change
        // goes, the remote's value stays, and the sets took no undo steps.
        let name = show.project.rundown[0].name.clone();
        show.project_mut().rundown[0].name = "Renamed".into();
        show.changed();
        for i in 0..300 {
            remote_set(&mut show, "Name", &format!("v{i}"));
            show.publish(None, false, None);
        }
        assert_eq!(*show.stage.project(), **show.project, "handed to the stage with the project");
        assert!(show.undo());
        let item = &show.project.rundown[0];
        assert_eq!((item.name.as_str(), item.fields["Name"].as_str()), (name.as_str(), "v299"), "undo took back the rename, not the set");
        assert!(!show.undo());
        assert!(show.redo());
        let item = &show.project.rundown[0];
        assert_eq!((item.name.as_str(), item.fields["Name"].as_str()), ("Renamed", "v299"));
    }

    #[test]
    fn a_value_typed_over_a_remotes_is_the_users_and_undo_and_redo_treat_it_so() {
        let mut show = show();
        let name = |show: &Show| show.project.rundown[0].fields["Name"].clone();
        remote_set(&mut show, "Name", "fed");
        type_name(&mut show, "typed");
        assert!(show.undo());
        assert_eq!(name(&show), "fed", "undo takes the typing back to what the remote had set");
        assert!(show.redo());
        assert_eq!(name(&show), "typed", "and redo brings the typing back: the remote's value does not cover it");
        // A set after the typing is the remote's again, and outlasts an undo.
        remote_set(&mut show, "Name", "fed again");
        assert!(show.undo());
        assert_eq!(name(&show), "fed again");
        show.publish(None, false, None);
        assert!(Arc::ptr_eq(&show.stage.project(), show.history.current()) && *show.stage.project() == **show.project, "the copy handed to the stage is the one history holds");
    }

    #[test]
    fn an_edit_makes_one_copy_that_history_the_stage_and_the_project_share() {
        let mut show = show();
        show.project_mut().rundown[0].name = "Renamed".into();
        show.changed();
        show.publish(None, false, None);
        assert!(Arc::ptr_eq(&show.stage.project(), show.history.current()) && Arc::ptr_eq(show.history.current(), &show.project), "the copy handed to the stage is the one history holds");
        assert!(show.undo());
        show.publish(None, false, None);
        assert!(show.project.rundown[0].name != "Renamed" && Arc::ptr_eq(&show.stage.project(), show.history.current()) && Arc::ptr_eq(show.history.current(), &show.project));
    }

    #[test]
    fn the_stage_is_handed_the_project_when_it_is_changed_however_and_not_when_idle() {
        let mut show = show();
        show.publish(None, false, None);
        let handed = show.stage.project();
        // Publishing with nothing changed hands nothing over.
        assert!(!show.publish(None, false, None));
        assert!(!show.publish(None, false, None));
        assert!(Arc::ptr_eq(&show.stage.project(), &handed));
        // Changed without an edit (a layer while it is dragged): handed over
        // all the same.
        show.project_mut().width = 1280;
        assert!(show.publish(None, false, None));
        assert_eq!(show.stage.project().width, 1280);
    }

    #[test]
    fn feeds_are_read_from_the_projects_folder_for_the_stage_and_again_when_changed() {
        use crate::graphic::text::Data as _;
        let dir = std::env::temp_dir().join(format!("airsplice-show-feeds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(dir.join("data/scores.csv"), "Team,Score\nHome,3\n").unwrap();
        std::fs::write(dir.join("data/other.csv"), "Team,Score\nAway,1\n").unwrap();
        let feed = |path: &str| crate::graphic::Feed { name: "Scores".into(), path: path.into(), sheet: String::new(), other: Default::default() };
        let mut p = project();
        p.feeds.push(feed("data/scores.csv"));
        let mut doc = Document::open(None).0;
        doc.file = Some(dir.join("Show.airsplice"));
        let mut show = Show::new(p, doc, Settings::default(), no_outputs, Clock::standing(0.0));
        assert_eq!(show.feeds().value("Scores", "B2").as_deref(), Some("3"), "read from the folder given");
        let reader = show.feeds();
        show.project_mut().feeds[0] = feed("data/other.csv");
        show.reload_feeds();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !reader.current() {
            assert_eq!(reader.value("Scores", "A2").as_deref(), Some("Home"), "what was read stands until the new contents are in");
            assert!(Instant::now() < deadline, "never read again");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(reader.value("Scores", "A2").as_deref(), Some("Away"), "read again as the project lists them now");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An edit as the window makes one: the canvas resized.
    fn resize(show: &mut Show, w: u32, h: u32) {
        (show.project_mut().width, show.project_mut().height) = (w, h);
        show.changed();
        show.touched();
    }

    fn save_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("airsplice-show-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// What the saves said when they ended, in order.
    fn heard(show: &gpui::Entity<Show>, cx: &mut gpui::TestAppContext) -> Arc<std::sync::Mutex<Vec<(PathBuf, bool, bool)>>> {
        let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
        let theirs = heard.clone();
        cx.update(|cx| {
            cx.subscribe(show, move |_, saved: &Saved, _| theirs.lock().unwrap().push((saved.path.clone(), saved.result.is_ok(), saved.moved))).detach();
        });
        heard
    }

    #[gpui::test]
    fn a_save_is_written_in_the_background_and_leaves_the_project_saved(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let dir = save_dir("save-clears");
        let file = dir.join("Show.airsplice");
        let show = cx.new(|_| show());
        let heard = heard(&show, cx);
        show.update(cx, |s, cx| {
            resize(s, 1280, 720);
            assert!(s.doc.dirty);
            s.save_to(&dir.join("Show"), cx);
            // Nothing is written until the background task runs.
            assert!(s.saving() && s.doc.dirty && s.doc.file.is_none() && !file.exists());
        });
        cx.run_until_parked();
        assert!(file.exists());
        show.read_with(cx, |s, _| assert!(!s.saving() && !s.doc.dirty && s.doc.file == Some(file.clone())));
        assert_eq!(*heard.lock().unwrap(), [(file, true, true)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[gpui::test]
    fn an_edit_while_a_save_is_pending_stays_dirty_and_the_save_has_what_was_snapshotted(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let dir = save_dir("save-edit");
        let file = dir.join("Show.airsplice");
        let show = cx.new(|_| show());
        show.update(cx, |s, cx| {
            resize(s, 1280, 720);
            s.save_to(&file, cx);
            resize(s, 640, 360);
        });
        cx.run_until_parked();
        show.read_with(cx, |s, _| assert!(s.doc.dirty && s.doc.file == Some(file.clone()), "edited after what was written"));
        assert_eq!(crate::project::load(&file).unwrap().width, 1280, "the project as it was when saved");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[gpui::test]
    fn saves_asked_for_in_quick_succession_are_all_written_in_order(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let dir = save_dir("save-queue");
        let (a, b) = (dir.join("A.airsplice"), dir.join("B.airsplice"));
        let show = cx.new(|_| show());
        let heard = heard(&show, cx);
        show.update(cx, |s, cx| {
            resize(s, 1280, 720);
            s.save_to(&a, cx);
            resize(s, 640, 360);
            s.save_to(&b, cx);
            s.save_to(&a, cx);
        });
        cx.run_until_parked();
        assert_eq!(crate::project::load(&b).unwrap().width, 640);
        assert_eq!(crate::project::load(&a).unwrap().width, 640, "the later save to A won");
        show.read_with(cx, |s, _| assert!(!s.saving() && !s.doc.dirty && s.doc.file == Some(a.clone())));
        assert_eq!(*heard.lock().unwrap(), [(a.clone(), true, true), (b, true, true), (a, true, true)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[gpui::test]
    fn settings_are_changed_without_copying_until_then(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let show = cx.new(|_| show());
        let before = show.read_with(cx, |s, _| s.settings.clone());
        show.update(cx, |s, _| s.settings_mut().osc_port = 9000);
        show.read_with(cx, |s, _| {
            assert_eq!((before.osc_port, s.settings.osc_port), (Settings::default().osc_port, 9000));
            assert!(!Arc::ptr_eq(&before, &s.settings));
        });
    }

    #[test]
    fn a_counted_value_counts_every_reach_to_change_it() {
        let mut c = super::Counted::new(vec![1]);
        let _ = c.len();
        assert_eq!(c.changes(), 0, "reading is not counted");
        c.push(2);
        c[0] = 3;
        *c = vec![4];
        assert_eq!((c.changes(), c.as_slice()), (3, &[4][..]));
    }
}
