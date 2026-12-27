//! The show: the project and its history, what remotes have set, and what
//! is on air (the stage and the render engine). No GPUI here: the window
//! (`Studio`) draws it and turns what the user does into calls on it, and
//! tests drive it with no window at all.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Counted;
use super::document::Document;
use super::history::History;
use crate::graphic::{Item, Project};
use crate::output::{Engine, Opener};
use crate::playout::Playout;
use crate::stage::{Desk, Set, Stage};
use crate::time::Clock;

pub struct Show {
    /// Counted, so handing it to the stage at each tick knows whether it
    /// changed without comparing the whole of it.
    pub project: Counted<Project>,
    /// Changes to the project, to undo and redo.
    pub history: History,
    /// What is on air, as the stage last had it: for the window to show.
    pub playout: Playout,
    /// What is on air: playout, moved on and drawn by the render thread.
    pub stage: Stage,
    pub engine: Engine,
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
    /// The copy a change has just made for history, for `publish` to hand
    /// over rather than make another.
    pub(super) fresh: Option<Arc<Project>>,
    /// The cued item as the stage last had it from here, or here from it.
    pub(super) cue_sent: Option<usize>,
    /// The last of the remotes' sets put in the project.
    sets_through: u64,
    /// The field values remotes have set, by item and field: live data,
    /// kept apart from the states undo holds and laid over whichever of
    /// them undo or redo puts back. A value the user has since changed is
    /// theirs, and leaves.
    pub(super) fed: BTreeMap<(u32, String), String>,
}

impl Show {
    /// `project` with nothing on air, drawn and sent by an engine that
    /// opens outputs with `opener`, timed by `clock`.
    pub fn new(project: Project, opener: Opener, clock: Clock) -> Self {
        let stage = Stage::new(clock.clone());
        let engine = Engine::start(opener, clock.clone(), stage.clone());
        Show {
            history: History::new(&Arc::new(project.clone())),
            project: Counted::new(project),
            playout: Playout::default(),
            stage,
            engine,
            clock,
            on_air_seen: 0,
            on_air_changed: false,
            project_stale: false,
            sent: None,
            fresh: None,
            cue_sent: None,
            sets_through: 0,
            fed: BTreeMap::new(),
        }
    }

    /// Hand the stage the project as it was kept (not kept again: it has
    /// not changed), at the start.
    pub fn start(&mut self, auto_advance: bool) {
        let project = self.history.current().clone();
        self.sent = Some(self.project.changes());
        let on_air = self.stage.publish(Desk { project: Some(project), auto_advance, ..Desk::default() });
        self.on_air(on_air);
    }

    /// Seconds on the show's clock.
    pub fn now(&self) -> f64 {
        self.clock.now()
    }

    /// The user changed the project: one step to undo, and the copy made
    /// for it is the one handed to the stage and kept.
    pub fn changed(&mut self) {
        let now = Arc::new((*self.project).clone());
        // A fed value the user has changed is no longer the remote's.
        self.fed.retain(|(item, field), value| now.rundown.iter().find(|i| i.id == *item).is_none_or(|i| i.fields.get(field) == Some(value)));
        self.history.changed(&now);
        self.fresh = Some(now);
    }

    /// Put `project` in place, with nothing on air and nothing to undo.
    pub fn load(&mut self, project: Project) {
        let now = self.now();
        self.act(now, |p| p.clear());
        let first = Arc::new(project.clone());
        self.history = History::new(&first);
        self.fed.clear();
        self.fresh = Some(first);
        *self.project = project;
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
    pub fn publish(&mut self, doc: &Document, cued: Option<Option<usize>>, auto_advance: bool, typed: Option<Item>) -> bool {
        // The stage's project is never other than this one: handed over
        // whenever it may have changed, whatever changed it. (Counted, not
        // compared: this runs at every tick.)
        let keep = std::mem::take(&mut self.project_stale);
        let fresh = self.fresh.take();
        let project = (keep || self.sent != Some(self.project.changes())).then(|| fresh.unwrap_or_else(|| Arc::new((*self.project).clone())));
        let handed = project.is_some();
        if let Some(p) = &project {
            if keep {
                doc.keep(p.clone());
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
        for s in sets.iter().filter(|s| s.seq > self.sets_through) {
            let has = |p: &Project, i: &Item| i.id == s.item && p.template(&i.template).is_some_and(|t| t.fields.iter().any(|f| f.name == s.field));
            let project = &*self.project;
            if let Some(ix) = project.rundown.iter().position(|i| has(project, i))
                && project.rundown[ix].fields.get(&s.field) != Some(&s.value)
            {
                self.project.rundown[ix].fields.insert(s.field.clone(), s.value.clone());
                self.fed.insert((s.item, s.field.clone()), s.value.clone());
                set = true;
            }
        }
        self.sets_through = sets.iter().map(|s| s.seq).fold(self.sets_through, u64::max);
        if set {
            // The copy the stage is handed is the one the next change is
            // measured from.
            let now = Arc::new((*self.project).clone());
            self.history.moved_to(&now);
            self.fresh = Some(now);
            self.project_stale = true;
        }
        set
    }

    /// The project as it is now, shared with history when nothing has
    /// changed since its last state.
    fn project_arc(&self) -> Arc<Project> {
        let last = self.history.current();
        if **last == *self.project { last.clone() } else { Arc::new((*self.project).clone()) }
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
        *self.project = (*project).clone();
        let mut fed = false;
        for ((item, field), value) in &self.fed {
            let known = |p: &Project, i: &Item| p.template(&i.template).is_some_and(|t| t.fields.iter().any(|f| f.name == *field));
            let project = &*self.project;
            if let Some(ix) = project.rundown.iter().position(|i| i.id == *item && known(project, i))
                && project.rundown[ix].fields.get(field) != Some(value)
            {
                self.project.rundown[ix].fields.insert(field.clone(), value.clone());
                fed = true;
            }
        }
        // The state history holds is the one handed to the stage.
        let project = if fed { Arc::new((*self.project).clone()) } else { project };
        self.history.moved_to(&project);
        self.fresh = Some(project);
        // Items no longer in the rundown go from air at once.
        self.project_stale = true;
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
        let (doc, ..) = Document::open(None);
        let mut show = Show::new(project(), no_outputs, clock.clone());
        show.start(false);
        // An edit is a step to undo, and the stage has it.
        let name = show.project.rundown[0].name.clone();
        show.project.rundown[0].name = "Renamed".into();
        show.changed();
        assert!(show.publish(&doc, None, false, None));
        assert_eq!(show.stage.project().rundown[0].name, "Renamed");
        assert!(!show.publish(&doc, None, false, None), "nothing changed, nothing handed over");
        // A remote's set is in the project, not a step to undo, and stays
        // through an undo.
        show.stage.command(Command::Set { entry: 1, field: "Name".into(), value: "Ada".into() });
        assert!(show.put_sets(&show.stage.news().sets));
        show.publish(&doc, None, false, None);
        assert!(show.undo());
        show.publish(&doc, None, false, None);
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
        show.publish(&doc, None, false, None);
        assert!(show.playout.is_empty());
    }
}
