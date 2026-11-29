//! The rundown and playout: adding and arranging items, filling them in,
//! and taking them to air and out.

use super::*;

impl Studio {
    /// Select an item; it is cued, so Next takes it.
    pub(in crate::ui) fn select_item(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.item = ix.filter(|i| *i < self.project.rundown.len());
        if let Some(i) = self.item {
            self.playout.cue(&self.project, i);
        }
        self.design_stale = true;
        cx.notify();
    }

    /// Add an item filling in template `id`, after the selected item (or at
    /// the end), and select it.
    pub(in crate::ui) fn add_item(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some(t) = self.project.template(id) else { return };
        let mut item = self.project.item_for(t);
        // Under the selected item's layer, as a rundown usually runs.
        if let Some(sel) = self.item.and_then(|i| self.project.rundown.get(i)) {
            item.layer = sel.layer;
        }
        let at = self.item.map_or(self.project.rundown.len(), |i| i + 1);
        self.project.rundown.insert(at, item);
        self.item = Some(at);
        self.changed(cx);
    }

    pub(in crate::ui) fn duplicate_item(&mut self, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some(ix) = self.item else { return };
        let Some(mut item) = self.project.rundown.get(ix).cloned() else { return };
        item.id = self.project.next_item_id();
        self.project.rundown.insert(ix + 1, item);
        self.item = Some(ix + 1);
        self.changed(cx);
    }

    /// Remove the selected item; on air, it goes at once.
    pub(in crate::ui) fn delete_item(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.item.filter(|i| *i < self.project.rundown.len()) else { return };
        self.editing = None;
        self.project.rundown.remove(ix);
        let now = self.now();
        self.playout.tick(&self.project, now);
        self.playout.cued = self.playout.cued.and_then(|c| if c == ix { None } else if c > ix { Some(c - 1) } else { Some(c) });
        self.playout.last = self.playout.last.and_then(|c| if c == ix { None } else if c > ix { Some(c - 1) } else { Some(c) });
        self.item = (!self.project.rundown.is_empty()).then(|| ix.min(self.project.rundown.len() - 1));
        self.changed(cx);
    }

    /// Move the selected item up the rundown (`by` -1) or down.
    pub(in crate::ui) fn move_item(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(ix) = self.item else { return };
        let to = ix as isize + by;
        if to < 0 || to as usize >= self.project.rundown.len() {
            return;
        }
        self.project.rundown.swap(ix, to as usize);
        self.item = Some(to as usize);
        self.changed(cx);
    }

    pub(in crate::ui) fn take(&mut self, _: &Take, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.item else { return };
        self.take_item(ix, cx);
    }

    pub(in crate::ui) fn take_item(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let now = self.now();
        self.playout.take(&self.project, ix, now);
        self.program_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn take_out(&mut self, _: &TakeOut, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.item.and_then(|i| self.project.rundown.get(i)).map(|i| i.id) else { return };
        let now = self.now();
        self.playout.take_out_item(id, now);
        self.program_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let now = self.now();
        self.playout.next(&self.project, now);
        // The selection follows what went to air.
        self.item = self.playout.last;
        self.program_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn all_out(&mut self, _: &AllOut, _: &mut Window, cx: &mut Context<Self>) {
        let now = self.now();
        self.playout.take_out_all(now);
        self.program_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn take_out_layer(&mut self, layer: u32, cx: &mut Context<Self>) {
        let now = self.now();
        self.playout.take_out_layer(layer, now);
        self.program_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step_selection(-1, cx);
    }

    pub(in crate::ui) fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step_selection(1, cx);
    }

    /// Up and Down: through the rundown in playout, the layers in the
    /// designer (top of the list first, as they are drawn).
    fn step_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        match self.view {
            View::Playout => {
                let len = self.project.rundown.len();
                if len > 0 {
                    let at = self.item.map_or(if by > 0 { 0 } else { len - 1 }, |i| (i as isize + by).clamp(0, len as isize - 1) as usize);
                    self.select_item(Some(at), cx);
                }
            }
            View::Design => {
                let len = self.current_template().map_or(0, |t| t.layers.len());
                if len > 0 {
                    // The list shows the top layer first.
                    let at = self.layer.map_or(len - 1, |l| (l as isize - by).clamp(0, len as isize - 1) as usize);
                    self.select_layer(Some(at), cx);
                }
            }
            View::Data => {}
        }
    }

    pub(in crate::ui) fn delete_selected(&mut self, _: &DeleteSelected, _: &mut Window, cx: &mut Context<Self>) {
        self.delete_layer(cx);
    }
}
