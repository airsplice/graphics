//! This computer's settings: which outputs are on and how they are named,
//! full-screen windows on other displays, and remote control.

use gpui::{App, DisplayId};

use crate::output::{Kind, Settings as OutputSettings};

use super::*;

/// A connected display.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// Stable across launches.
    pub uuid: String,
    pub label: String,
    pub size: String,
    /// The one the window is on.
    pub here: bool,
}

fn display_for(uuid: &str, cx: &App) -> Option<DisplayId> {
    cx.displays().into_iter().find(|d| d.uuid().is_ok_and(|u| u.to_string() == uuid)).map(|d| d.id())
}

impl Studio {
    /// Hand the outputs and remote control what the settings say, and keep
    /// the settings.
    pub(in crate::ui) fn apply_settings(&mut self, cx: &mut Context<Self>) {
        let s = &self.settings;
        let on = Kind::available()
            .into_iter()
            .filter(|k| match k {
                Kind::Omt => s.omt,
                Kind::Syphon => s.syphon,
                Kind::Spout => s.spout,
            })
            .collect();
        self.engine.configure(OutputSettings { on, split: s.split, name: self.output_name() });
        self.apply_remote();
        self.doc.keep_settings(&self.settings);
        self.program_stale = true;
        cx.notify();
    }

    /// Start dragging a panel's edge, the pointer at `at` (across, or
    /// down for the templates list).
    pub(in crate::ui) fn pane_start(&mut self, pane: Pane, at: f32, cx: &mut Context<Self>) {
        self.resizing = Some((pane, at, self.settings.panes.get(pane)));
        cx.notify();
    }

    /// The panel's edge dragged to `(x, y)`.
    pub(in crate::ui) fn pane_move(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some((pane, from, size)) = self.resizing else { return };
        let v = match pane {
            Pane::Layers | Pane::Rundown => size + (x - from),
            Pane::Inspector | Pane::Item => size - (x - from),
            Pane::Templates => size + (y - from),
        };
        self.settings.panes.set(pane, v);
        cx.notify();
    }

    /// Done dragging: the width is kept.
    pub(in crate::ui) fn pane_end(&mut self, cx: &mut Context<Self>) {
        if self.resizing.take().is_some() {
            self.doc.keep_settings(&self.settings);
            cx.notify();
        }
    }

    /// A panel back to its usual width.
    pub(in crate::ui) fn pane_reset(&mut self, pane: Pane, cx: &mut Context<Self>) {
        self.resizing = None;
        let v = Panes::default().get(pane);
        self.settings.panes.set(pane, v);
        self.doc.keep_settings(&self.settings);
        cx.notify();
    }

    pub(in crate::ui) fn toggle_output(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let s = &mut self.settings;
        match kind {
            Kind::Omt => s.omt = !s.omt,
            Kind::Syphon => s.syphon = !s.syphon,
            Kind::Spout => s.spout = !s.spout,
        }
        self.apply_settings(cx);
    }

    pub(in crate::ui) fn output_on(&self, kind: Kind) -> bool {
        match kind {
            Kind::Omt => self.settings.omt,
            Kind::Syphon => self.settings.syphon,
            Kind::Spout => self.settings.spout,
        }
    }

    pub(in crate::ui) fn toggle_split(&mut self, cx: &mut Context<Self>) {
        self.settings.split = !self.settings.split;
        self.apply_settings(cx);
    }

    /// Connected displays, the primary one first.
    pub(in crate::ui) fn displays(&self, window: &Window, cx: &App) -> Vec<Display> {
        let mut displays = cx.displays();
        let primary = cx.primary_display().map(|d| d.id());
        displays.sort_by_key(|d| Some(d.id()) != primary);
        let here = window.display(cx).map(|d| d.id());
        displays
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let uuid = d.uuid().ok()?;
                let size = d.bounds().size;
                Some(Display {
                    uuid: uuid.to_string(),
                    label: format!("Display {}", i + 1),
                    size: format!("{} × {}", f32::from(size.width).round(), f32::from(size.height).round()),
                    here: Some(d.id()) == here,
                })
            })
            .collect()
    }

    /// How display `uuid` shows the graphics, if it does.
    pub(in crate::ui) fn screen_mode(&self, uuid: &str) -> Option<Screen> {
        self.settings.screens.iter().find(|(u, _)| u == uuid).map(|(_, m)| *m)
    }

    /// Show the graphics on display `uuid` as `mode`, or stop (None).
    pub(in crate::ui) fn set_screen(&mut self, uuid: &str, mode: Option<Screen>, cx: &mut Context<Self>) {
        self.settings.screens.retain(|(u, _)| u != uuid);
        if let Some(m) = mode {
            self.settings.screens.push((uuid.to_string(), m));
        }
        self.doc.keep_settings(&self.settings);
        cx.notify();
    }

    /// Open full-screen windows on the displays chosen and connected, and
    /// close the rest.
    pub(super) fn sync_screens(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        {
            let _ = (window, cx);
        }
        #[cfg(not(test))]
        {
            let wanted: Vec<(String, DisplayId)> = self.settings.screens.iter().filter_map(|(u, _)| Some((u.clone(), display_for(u, cx)?))).collect();
            let here = window.display(cx).map(|d| d.id());
            let main = window.window_handle();
            self.screens.retain(|(uuid, handle)| {
                let keep = wanted.iter().any(|(u, _)| u == uuid);
                if !keep {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                }
                keep
            });
            for (uuid, display) in wanted {
                // Not over the controls.
                if Some(display) == here || self.screens.iter().any(|(u, _)| *u == uuid) {
                    continue;
                }
                let studio = cx.entity();
                match crate::ui::screen::open(display, uuid.clone(), studio, main, cx) {
                    Ok(handle) => self.screens.push((uuid, handle.into())),
                    Err(e) => self.set_notice(format!("No window on that display: {e:#}"), true),
                }
            }
        }
        let _ = display_for;
    }
}

impl Studio {
    /// Start, change or stop remote control as the settings say.
    pub(super) fn apply_remote(&mut self) {
        let s = &self.settings;
        let config = crate::remote::Config {
            osc: s.osc.then_some(s.osc_port),
            msc: s.midi.then_some(crate::remote::msc::Filter { device: s.msc_device, any_format: s.msc_any_format }),
            midi: s.midi,
        };
        if self.remote.as_ref().is_some_and(|(c, _)| *c == config) {
            return;
        }
        // The old listeners let go of their ports before new ones open.
        self.remote = None;
        self.receiving.clear();
        if config != crate::remote::Config::default() {
            let remote = crate::remote::Remote::start(&config, self.remote_tx.clone());
            self.remote = Some((config, remote));
        }
    }

    /// Carry out what a remote sent.
    pub(super) fn remote_event(&mut self, event: crate::remote::Event, cx: &mut Context<Self>) {
        use crate::remote::{Command, Event};
        let now = self.now();
        match event {
            Event::Command(c) => {
                // Entries are numbered by their place in the rundown, from 1.
                let entry = |n: usize| n.checked_sub(1).filter(|i| *i < self.project.rundown.len());
                match c {
                    // As from the keyboard: a take cues the next item.
                    Command::Take(n) => {
                        if let Some(ix) = entry(n) {
                            self.take_item(ix, cx);
                        }
                    }
                    Command::Cue(n) => {
                        if let Some(ix) = entry(n) {
                            self.select_item(Some(ix), cx);
                        }
                    }
                    Command::Next => {
                        if let Some(ix) = self.item {
                            self.take_item(ix, cx);
                        }
                    }
                    Command::OutLayer(l) => self.playout.take_out_layer(l, now),
                    Command::OutAll => self.playout.take_out_all(now),
                    Command::Set { entry: n, field, value } => {
                        if let Some(item) = entry(n).and_then(|ix| self.project.rundown.get_mut(ix)) {
                            item.fields.insert(field, value);
                            self.changed(cx);
                        }
                    }
                    Command::Update(n) => {
                        if let Some(ix) = n.map_or(self.item, entry) {
                            self.update_item(ix, cx);
                        }
                    }
                }
                self.program_stale = true;
            }
            Event::Receiving(source, on) => {
                if on {
                    self.receiving.insert(format!("{source:?}"));
                } else {
                    self.receiving.remove(&format!("{source:?}"));
                }
            }
            Event::MidiInputs(_) | Event::Msc(_) => {}
        }
        cx.notify();
    }

    /// What the status bar says of remote control: listening, receiving,
    /// or why a listener could not start.
    pub(in crate::ui) fn remote_status(&self) -> Option<String> {
        let (config, remote) = self.remote.as_ref()?;
        if let Some((_, problem)) = remote.problems().first() {
            return Some(problem.clone());
        }
        let mut parts = Vec::new();
        if let Some(port) = config.osc {
            parts.push(if self.receiving.contains("Osc") { format!("OSC {port}, receiving") } else { format!("OSC {port}") });
        }
        if config.midi {
            parts.push(if self.receiving.contains("Midi") || self.receiving.contains("Msc") { "MIDI, receiving".to_string() } else { "MIDI".to_string() });
        }
        Some(parts.join(", "))
    }

    pub(in crate::ui) fn toggle_osc(&mut self, cx: &mut Context<Self>) {
        self.settings.osc = !self.settings.osc;
        self.apply_settings(cx);
    }

    pub(in crate::ui) fn toggle_midi(&mut self, cx: &mut Context<Self>) {
        self.settings.midi = !self.settings.midi;
        self.apply_settings(cx);
    }

    pub(in crate::ui) fn toggle_msc_any(&mut self, cx: &mut Context<Self>) {
        self.settings.msc_any_format = !self.settings.msc_any_format;
        self.apply_settings(cx);
    }
}
