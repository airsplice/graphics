//! Undo and redo: the project as it was before each change. A change is
//! what one action makes (a field typed and set, a layer dragged, an item
//! added), so each undo takes back one of them. What is on air is not
//! undone, and nor are this computer's settings.

use crate::graphic::Project;

/// How many changes can be undone.
pub const DEPTH: usize = 200;

#[derive(Default)]
pub struct History {
    undo: Vec<Project>,
    redo: Vec<Project>,
    /// The project as of the last change kept.
    last: Project,
}

impl History {
    /// A history starting at `project`, with nothing to undo.
    pub fn new(project: &Project) -> Self {
        History { undo: Vec::new(), redo: Vec::new(), last: project.clone() }
    }

    /// The project changed to `now`: the state before can be undone, and
    /// what was undone can no longer be redone. No change, no entry.
    pub fn changed(&mut self, now: &Project) {
        if *now == self.last {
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
    pub fn undo(&mut self, now: &Project) -> Option<Project> {
        let before = self.undo.pop()?;
        self.redo.push(now.clone());
        self.last = before.clone();
        Some(before)
    }

    /// The project the last undo took back.
    pub fn redo(&mut self, now: &Project) -> Option<Project> {
        let after = self.redo.pop()?;
        self.undo.push(now.clone());
        self.last = after.clone();
        Some(after)
    }

    /// A field set from outside (a remote's `/set`) is not a change to
    /// undo, but an undo must not lose it either: it is put in the state
    /// kept, and in every state that can be undone or redone, wherever the
    /// item still has the field. A state that already has the value is
    /// left alone.
    pub fn amend_field(&mut self, item: u32, field: &str, value: &str) {
        for p in self.undo.iter_mut().chain(self.redo.iter_mut()).chain(std::iter::once(&mut self.last)) {
            if let Some(i) = p.rundown.iter().position(|i| i.id == item)
                && p.rundown[i].fields.get(field).map(String::as_str) != Some(value)
                && p.template(&p.rundown[i].template).is_some_and(|t| t.fields.iter().any(|f| f.name == field))
            {
                p.rundown[i].fields.insert(field.to_string(), value.to_string());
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

    fn sized(w: u32) -> Project {
        Project { width: w, ..Project::default() }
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
}
