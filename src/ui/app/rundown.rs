//! The rundown and playout: adding and arranging items, filling them in,
//! and taking them to air and out.

use super::*;

impl Studio {
    /// Select an item: it is cued, what preview shows and Take puts on air.
    pub(in crate::ui) fn select_item(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.keep_typed(cx);
        self.item = ix.filter(|i| *i < self.show.project.rundown.len());
        self.publish();
        self.design_stale = true;
        self.preview_stale = true;
        cx.notify();
    }

    /// Add an item filling in template `id`, after the selected item (or at
    /// the end), and select it.
    pub(in crate::ui) fn add_item(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.keep_typed(cx);
        let Some(t) = self.show.project.template(id) else { return };
        let mut item = self.show.project.item_for(t);
        // Under the selected item's layer, as a rundown usually runs.
        if let Some(sel) = self.item.and_then(|i| self.show.project.rundown.get(i)) {
            item.layer = sel.layer;
        }
        let at = self.item.map_or(self.show.project.rundown.len(), |i| i + 1);
        self.show.project.rundown.insert(at, item);
        self.item = Some(at);
        self.changed(cx);
    }

    pub(in crate::ui) fn duplicate_item(&mut self, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let Some(ix) = self.item else { return };
        let Some(mut item) = self.show.project.rundown.get(ix).cloned() else { return };
        item.id = self.show.project.next_item_id();
        self.show.project.rundown.insert(ix + 1, item);
        self.item = Some(ix + 1);
        self.changed(cx);
    }

    /// Remove the selected item; on air, it goes at once.
    pub(in crate::ui) fn delete_item(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.item.filter(|i| *i < self.show.project.rundown.len()) else { return };
        self.editing = None;
        self.preview = None;
        self.show.project.rundown.remove(ix);
        self.item = (!self.show.project.rundown.is_empty()).then(|| ix.min(self.show.project.rundown.len() - 1));
        self.changed(cx);
    }

    pub(in crate::ui) fn take(&mut self, _: &Take, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.item else { return };
        self.take_item(ix, cx);
    }

    /// Take item `ix` to air; with auto-advance on, the next item is
    /// cued (none after the last, so nothing is taken twice by mistake).
    pub(in crate::ui) fn take_item(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.keep_typed(cx);
        // With what remotes set a moment ago.
        self.take_in(cx);
        let Some(item) = self.show.project.rundown.get(ix).cloned() else { return };
        let template = self.show.project.template(&item.template).cloned();
        let now = self.now();
        self.act(now, |p| p.take_item(&item, template.as_ref(), now));
        if self.settings.auto_advance {
            self.item = (ix + 1 < self.show.project.rundown.len()).then_some(ix + 1);
            self.design_stale = true;
            // The stage has the new cue before a remote takes the next.
            self.publish();
        }
        self.preview_stale = true;
        cx.notify();
    }

    /// Update: the cued item's changed fields into its graphic on air.
    pub(in crate::ui) fn update_live(&mut self, _: &UpdateLive, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.item else { return };
        self.update_item(ix, cx);
    }

    /// Put item `ix`'s field values, what is typed in them included, into
    /// its graphic on air, in place: it does not play in again.
    pub(in crate::ui) fn update_item(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.keep_typed(cx);
        self.take_in(cx);
        let Some(item) = self.show.project.rundown.get(ix).cloned() else { return };
        let template = self.show.project.template(&item.template).cloned();
        let now = self.now();
        let mut changed = false;
        self.act(now, |p| changed = p.update_item(&item, template.as_ref()));
        if changed {
            self.preview_stale = true;
        }
        cx.notify();
    }

    /// Whether Update would change item `ix` on air: it is on air with
    /// other values, or something is typed in its fields.
    pub(in crate::ui) fn can_update(&self, ix: usize) -> bool {
        let Some(item) = self.show.project.rundown.get(ix) else { return false };
        let live = self.show.playout.on_air().iter().any(|(_, id)| *id == item.id);
        let typing = self.item == Some(ix) && matches!(&self.preview, Some((f @ Field::ItemField(_), t)) if *t != self.field_text(*f));
        live && (typing || self.show.playout.outdated(&self.show.project, item.id))
    }

    /// Out: what was taken last, of what is on air.
    pub(in crate::ui) fn take_out(&mut self, _: &TakeOut, _: &mut Window, cx: &mut Context<Self>) {
        let now = self.now();
        self.act(now, |p| p.take_out_latest(now));
        cx.notify();
    }

    /// Take item `ix` out, wherever it is on air.
    pub(in crate::ui) fn take_out_item(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(id) = self.show.project.rundown.get(ix).map(|i| i.id) else { return };
        let now = self.now();
        self.act(now, |p| p.take_out_item(id, now));
        cx.notify();
    }

    pub(in crate::ui) fn toggle_auto_advance(&mut self, cx: &mut Context<Self>) {
        self.settings.auto_advance = !self.settings.auto_advance;
        self.publish();
        self.doc.keep_settings(&self.settings);
        cx.notify();
    }

    pub(in crate::ui) fn set_monitors(&mut self, monitors: Monitors, cx: &mut Context<Self>) {
        self.settings.monitors = monitors;
        self.doc.keep_settings(&self.settings);
        cx.notify();
    }

    pub(in crate::ui) fn toggle_preview_over_program(&mut self, cx: &mut Context<Self>) {
        self.settings.preview_over_program = !self.settings.preview_over_program;
        self.doc.keep_settings(&self.settings);
        self.preview_stale = true;
        cx.notify();
    }

    pub(in crate::ui) fn all_out(&mut self, _: &AllOut, _: &mut Window, cx: &mut Context<Self>) {
        let now = self.now();
        self.act(now, |p| p.take_out_all(now));
        cx.notify();
    }

    pub(in crate::ui) fn take_out_layer(&mut self, layer: u32, cx: &mut Context<Self>) {
        let now = self.now();
        self.act(now, |p| p.take_out_layer(layer, now));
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
                let len = self.show.project.rundown.len();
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
                    self.select_layer(Some(at), false, cx);
                }
            }
            View::Data => {}
        }
    }

    pub(in crate::ui) fn delete_selected(&mut self, _: &DeleteSelected, _: &mut Window, cx: &mut Context<Self>) {
        self.delete_selected_layers(cx);
    }

    pub(in crate::ui) fn rename_item(&mut self, ix: usize, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if let Some(i) = self.show.project.rundown.get_mut(ix)
            && !name.is_empty()
            && i.name != name
        {
            i.name = name.to_string();
            self.changed(cx);
        }
    }

    /// Move item `from` to `to`, as a drag in the rundown does.
    pub(in crate::ui) fn move_item_to(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from == to || from >= self.show.project.rundown.len() || to >= self.show.project.rundown.len() {
            return;
        }
        let item = self.show.project.rundown.remove(from);
        self.show.project.rundown.insert(to, item);
        self.item = Some(to);
        self.changed(cx);
    }
}
