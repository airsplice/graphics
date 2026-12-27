//! Undo and redo: the project as it was before each change. A change is
//! what one action makes (a field typed and set, a layer dragged, an item
//! added), so each undo takes back one of them. What is on air is not
//! undone, and nor are this computer's settings.

use std::sync::Arc;

use crate::graphic::Project;

/// How many changes can be undone.
pub const DEPTH: usize = 200;

/// States are shared, not copied: the one made when the project is handed
/// to the stage and kept is the one kept here, so a change makes one copy
/// of the project and the up to 200 steps are as many `Arc`s.
#[derive(Default)]
pub struct History {
    undo: Vec<Arc<Project>>,
    redo: Vec<Arc<Project>>,
    /// The project as of the last change kept.
    last: Arc<Project>,
}

impl History {
    /// A history starting at `project`, with nothing to undo.
    pub fn new(project: &Arc<Project>) -> Self {
        History { undo: Vec::new(), redo: Vec::new(), last: project.clone() }
    }

    /// The project as of the last change kept.
    pub fn current(&self) -> &Arc<Project> {
        &self.last
    }

    /// The project changed to `now`: the state before can be undone, and
    /// what was undone can no longer be redone. No change, no entry.
    pub fn changed(&mut self, now: &Arc<Project>) {
        if Arc::ptr_eq(now, &self.last) || **now == *self.last {
            return;
        }
        let before = std::mem::replace(&mut self.last, now.clone());
        self.undo.push(before);
        if self.undo.len() > DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The project before the last change, if there is one; `now` can then
    /// be redone.
    pub fn undo(&mut self, now: &Arc<Project>) -> Option<Arc<Project>> {
        let before = self.undo.pop()?;
        self.redo.push(now.clone());
        self.last = before.clone();
        Some(before)
    }

    /// The project the last undo took back.
    pub fn redo(&mut self, now: &Arc<Project>) -> Option<Arc<Project>> {
        let after = self.redo.pop()?;
        self.undo.push(now.clone());
        self.last = after.clone();
        Some(after)
    }

    /// The project is now `now`, by something that is not a change to
    /// undo (a remote set a field): the next change is measured from it,
    /// and no state that can be undone or redone is touched.
    pub fn moved_to(&mut self, now: &Arc<Project>) {
        self.last = now.clone();
    }

    /// Every state, changed by `f` where it gives a new one: for what
    /// changes the meaning of the same project (its file moved), not a
    /// change to undo.
    pub fn map(&mut self, f: impl Fn(&Project) -> Option<Arc<Project>>) {
        for state in self.undo.iter_mut().chain(self.redo.iter_mut()).chain(std::iter::once(&mut self.last)) {
            if let Some(new) = f(state) {
                *state = new;
            }
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sized(w: u32) -> Arc<Project> {
        Arc::new(Project { width: w, ..Project::default() })
    }

    #[test]
    fn changes_undo_and_redo_in_order() {
        let mut h = History::new(&sized(1));
        assert!(!h.can_undo());
        h.changed(&sized(2));
        h.changed(&sized(2));
        h.changed(&sized(3));
        assert_eq!(h.undo(&sized(3)), Some(sized(2)), "the same state twice is one change");
        assert_eq!(h.undo(&sized(2)), Some(sized(1)));
        assert_eq!(h.undo(&sized(1)), None);
        assert_eq!(h.redo(&sized(1)), Some(sized(2)));
        // A new change after undoing: what was undone is gone.
        h.changed(&sized(9));
        assert!(!h.can_redo());
        assert_eq!(h.undo(&sized(9)), Some(sized(2)));
    }

    #[test]
    fn only_so_many_changes_are_kept() {
        let mut h = History::new(&sized(0));
        for w in 1..=(DEPTH as u32 + 50) {
            h.changed(&sized(w));
        }
        let mut n = 0;
        let mut now = sized(DEPTH as u32 + 50);
        while let Some(p) = h.undo(&now) {
            now = p;
            n += 1;
        }
        assert_eq!((n, now.width), (DEPTH, 50));
    }

    #[test]
    fn a_step_shares_the_state_it_was_given_and_does_not_copy_it() {
        let (a, b) = (sized(1), sized(2));
        let mut h = History::new(&a);
        h.changed(&b);
        assert!(Arc::ptr_eq(h.current(), &b), "the state handed over is the one kept");
        let back = h.undo(&b).unwrap();
        assert!(Arc::ptr_eq(&back, &a) && Arc::ptr_eq(&h.redo(&a).unwrap(), &b));
    }

    #[test]
    fn a_move_that_is_not_a_change_makes_no_step_and_copies_nothing() {
        let (a, b, c) = (sized(1), sized(2), sized(3));
        let mut h = History::new(&a);
        h.changed(&b);
        h.moved_to(&c);
        h.changed(&c);
        assert!(Arc::ptr_eq(h.current(), &c));
        assert!(Arc::ptr_eq(&h.undo(&c).unwrap(), &a), "one step, and the state in it is the one handed over");
        assert!(!h.can_undo());
    }
}
