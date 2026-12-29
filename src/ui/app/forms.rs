//! The panels' controls: a gpui-component input for each field shown and
//! a dropdown for each choice, kept while shown. An input shows what its
//! field holds unless it is being typed in; as it is typed the canvas
//! shows the result; Enter (Cmd-Enter in one with several lines) or
//! leaving it sets it, as one step to undo; Escape puts it back.

use std::collections::HashMap;

use gpui::{AppContext as _, Entity, Focusable as _, SharedString, Subscription};
use gpui_component::IndexPath;
use gpui_component::input::{InputEvent, InputState, NumberInputEvent, StepAction};
use gpui_component::select::{SearchableVec, SelectEvent, SelectItem, SelectState};

use crate::graphic::{Clock, Easing, Fit, LayerKind, Motion, Repeat, Rhythm, SIZES, TickerItems};

use super::typing::num;
use super::*;

/// One choice in a dropdown: what it says and what it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: SharedString,
    pub value: SharedString,
    /// Shown in the font it names.
    pub font: bool,
}

impl Choice {
    fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Choice { label: label.into(), value: value.into(), font: false }
    }
}

impl SelectItem for Choice {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn render(&self, _: &mut Window, _: &mut gpui::App) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        let el = gpui::div().child(self.label.clone());
        if self.font && !self.value.is_empty() { el.font_family(self.value.clone()) } else { el }
    }

    fn value(&self) -> &SharedString {
        &self.value
    }
}

/// A dropdown in the panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    Font,
    Weight,
    Motion(Way),
    Easing(Way),
    /// What the layer does while it is on air, how that is eased, and
    /// whether it goes round and round or plays once.
    Rhythm,
    OnEasing,
    Repeat,
    Clock,
    Fit,
    TickerFeed,
    Canvas,
    /// A spreadsheet feed's sheet, by the feed's place.
    FeedSheet(usize),
    /// What taking the selected item does to what is on air.
    OnTake,
}

pub type Picker = SelectState<SearchableVec<Choice>>;

struct Input {
    state: Entity<InputState>,
    _subs: Vec<Subscription>,
}

struct Dropdown {
    state: Entity<Picker>,
    options: Vec<Choice>,
    _sub: Subscription,
}

#[derive(Default)]
pub struct Forms {
    inputs: HashMap<Field, Input>,
    picks: HashMap<Pick, Dropdown>,
}

/// A weight's name, as font menus give it.
pub fn weight_name(w: u16) -> &'static str {
    match w {
        0..=149 => "Thin",
        150..=249 => "Extra Light",
        250..=349 => "Light",
        350..=449 => "Regular",
        450..=549 => "Medium",
        550..=649 => "Semibold",
        650..=749 => "Bold",
        750..=849 => "Extra Bold",
        _ => "Black",
    }
}

impl Studio {
    /// The input for `field`, showing what it holds unless it is being
    /// typed in.
    pub(in crate::ui) fn input(&mut self, field: Field, placeholder: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        #[allow(clippy::map_entry)] // The entry cannot be held across creating the input.
        if !self.forms.inputs.contains_key(&field) {
            let multi = field.multiline();
            let ph = placeholder.to_string();
            let state = cx.new(|cx| {
                let s = InputState::new(window, cx).placeholder(ph);
                match field {
                    // A list to look down: a fixed height, scrolling.
                    Field::TickerLines => s.multi_line(true).rows(8),
                    _ if multi => s.auto_grow(1, 12),
                    _ => s,
                }
            });
            let mut subs = vec![cx.subscribe_in(&state, window, move |this, state, ev: &InputEvent, window, cx| this.input_event(field, state, ev, window, cx))];
            if field.number().is_some() {
                subs.push(cx.subscribe_in(&state, window, move |this, state, ev: &NumberInputEvent, window, cx| this.number_step(field, state, ev, window, cx)));
            }
            self.forms.inputs.insert(field, Input { state, _subs: subs });
        }
        let state = self.forms.inputs[&field].state.clone();
        let focused = state.read(cx).focus_handle(cx).is_focused(window);
        // An item's field still showing what was typed for the item before
        // (kept when it was taken or another was cued): the item's own.
        let stale = focused
            && field.of_item()
            && !self.preview.as_ref().is_some_and(|(f, _)| *f == field)
            && state.read(cx).value().as_ref() != self.field_text(field);
        if stale {
            let text = self.field_text(field);
            state.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        if !focused {
            let text = match &self.preview {
                Some((f, t)) if *f == field => t.clone(),
                _ => self.field_text(field),
            };
            if state.read(cx).value().as_ref() != text {
                state.update(cx, |s, cx| s.set_value(text, window, cx));
            }
            let ph = placeholder.to_string();
            state.update(cx, |s, cx| s.set_placeholder(ph, window, cx));
        }
        state
    }

    fn input_event(&mut self, field: Field, state: &Entity<InputState>, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            InputEvent::Change => {
                if !state.read(cx).focus_handle(cx).is_focused(window) || !field.previews() {
                    return;
                }
                // Typing moved on from another of the item's fields: that
                // one's text is kept first.
                if self.preview.as_ref().is_some_and(|(f, _)| *f != field) {
                    self.keep_typed(cx);
                }
                self.preview = Some((field, state.read(cx).value().to_string()));
                self.design_stale = true;
                self.preview_stale = true;
                cx.notify();
            }
            InputEvent::PressEnter { secondary } => {
                if !field.multiline() || *secondary {
                    self.set_input(field, state, cx);
                    window.focus(&self.focus);
                }
            }
            InputEvent::Blur => self.set_input(field, state, cx),
            InputEvent::Focus => self.commit_editing(cx),
        }
    }

    /// What is typed for the cued item (its name, layer, out time or a
    /// field), kept: before it is taken, or another item is cued, so Take
    /// puts on air what Preview shows.
    pub(in crate::ui) fn keep_typed(&mut self, cx: &mut Context<Self>) {
        let Some((field, text)) = self.preview.clone().filter(|(f, _)| f.of_item()) else { return };
        self.preview = None;
        if let Err(err) = self.apply_field(field, &text, cx) {
            self.set_notice(err, true);
        }
    }

    /// Set `field` from its input.
    fn set_input(&mut self, field: Field, state: &Entity<InputState>, cx: &mut Context<Self>) {
        // An item's field with nothing typed since it was kept: its text
        // may still be the item before's.
        if field.of_item() && !self.preview.as_ref().is_some_and(|(f, _)| *f == field) {
            return;
        }
        let text = state.read(cx).value().to_string();
        if self.preview.as_ref().is_some_and(|(f, _)| *f == field) {
            self.preview = None;
            self.design_stale = true;
        }
        if text == self.field_text(field) {
            if self.invalid == Some(field) {
                self.invalid = None;
            }
            cx.notify();
            return;
        }
        match self.apply_field(field, &text, cx) {
            Ok(()) => {
                if self.invalid == Some(field) {
                    self.invalid = None;
                }
            }
            Err(e) => {
                self.invalid = Some(field);
                self.set_notice(e, true);
            }
        }
        cx.notify();
    }

    /// A number field's stepper (or its Up and Down keys).
    fn number_step(&mut self, field: Field, state: &Entity<InputState>, ev: &NumberInputEvent, window: &mut Window, cx: &mut Context<Self>) {
        let NumberInputEvent::Step(action) = ev;
        let Some((step, _)) = field.number() else { return };
        let now: f32 = state.read(cx).value().trim().trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').parse().unwrap_or(0.0);
        let v = match action {
            StepAction::Increment => now + step,
            StepAction::Decrement => now - step,
        };
        // Out after steps down through 1 to Stays on, and up from there.
        let text = if field == Field::ItemHold && v <= 0.0 { String::new() } else { num(v) };
        // A stepper stops at the end of its range: what it cannot set is
        // left as it was.
        if self.apply_field(field, &text, cx).is_ok() {
            self.invalid = self.invalid.filter(|f| *f != field);
        }
        let shown = self.field_text(field);
        state.update(cx, |s, cx| s.set_value(shown, window, cx));
        cx.notify();
    }

    /// Start changing a number by dragging its label from `x`.
    pub(in crate::ui) fn scrub_start(&mut self, field: Field, x: f32, cx: &mut Context<Self>) {
        let now = self.field_text(field).trim().parse().unwrap_or(0.0);
        self.commit_editing(cx);
        self.scrub = Some((field, x, now));
    }

    /// The drag has reached `x`: a step for every 4 pixels (Shift: ten).
    pub(in crate::ui) fn scrub_move(&mut self, x: f32, fast: bool, cx: &mut Context<Self>) {
        let Some((field, from, start)) = self.scrub else { return };
        let Some((step, _)) = field.number() else { return };
        let steps = ((x - from) / 4.0).round();
        let v = start + steps * step * if fast { 10.0 } else { 1.0 };
        self.preview = Some((field, num(v)));
        self.design_stale = true;
        cx.notify();
    }

    /// The drag is done: the value is kept, as one step to undo.
    pub(in crate::ui) fn scrub_end(&mut self, cx: &mut Context<Self>) {
        let Some((field, ..)) = self.scrub.take() else { return };
        if let Some((f, text)) = self.preview.take().filter(|(f, _)| *f == field)
            && let Err(e) = self.apply_field(f, &text, cx)
        {
            self.set_notice(e, true);
        }
        self.design_stale = true;
        cx.notify();
    }

    /// Cmd-Enter in a field: set it, and leave it.
    pub(in crate::ui) fn commit_field(&mut self, _: &CommitField, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.forms.inputs.iter().find(|(_, i)| i.state.read(cx).focus_handle(cx).is_focused(window)).map(|(f, i)| (*f, i.state.clone()));
        match focused {
            Some((field, state)) => {
                self.set_input(field, &state, cx);
                window.focus(&self.focus);
            }
            None => cx.propagate(),
        }
    }

    /// Escape in a field: what it held comes back, and it is left. True
    /// when one of the panels' inputs was being typed in.
    pub(in crate::ui) fn revert_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let focused = self.forms.inputs.iter().find(|(_, i)| i.state.read(cx).focus_handle(cx).is_focused(window)).map(|(f, i)| (*f, i.state.clone()));
        let Some((field, state)) = focused else { return false };
        let text = self.field_text(field);
        state.update(cx, |s, cx| s.set_value(text, window, cx));
        if self.preview.as_ref().is_some_and(|(f, _)| *f == field) {
            self.preview = None;
            self.design_stale = true;
        }
        window.focus(&self.focus);
        cx.notify();
        true
    }

    /// The dropdown for `pick`, its options and choice as they are now.
    pub(in crate::ui) fn pick(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) -> Entity<Picker> {
        let options = self.pick_options(pick);
        let value: SharedString = self.pick_value(pick).into();
        let index = options.iter().position(|o| o.value == value).map(IndexPath::new);
        match self.forms.picks.get_mut(&pick) {
            None => {
                let opts = options.clone();
                let state = cx.new(|cx| SelectState::new(SearchableVec::new(opts), index, window, cx).searchable(pick == Pick::Font));
                let sub = cx.subscribe_in(&state, window, move |this, _, ev: &SelectEvent<SearchableVec<Choice>>, _, cx| {
                    if let SelectEvent::Confirm(Some(v)) = ev {
                        this.picked(pick, v.as_ref(), cx);
                    }
                });
                self.forms.picks.insert(pick, Dropdown { state, options, _sub: sub });
            }
            Some(d) => {
                if d.options != options {
                    d.options = options.clone();
                    d.state.update(cx, |s, cx| s.set_items(SearchableVec::new(options), window, cx));
                    d.state.update(cx, |s, cx| s.set_selected_index(index, window, cx));
                } else if d.state.read(cx).selected_value() != Some(&value) {
                    d.state.update(cx, |s, cx| s.set_selected_index(index, window, cx));
                }
            }
        }
        self.forms.picks[&pick].state.clone()
    }

    fn pick_options(&self, pick: Pick) -> Vec<Choice> {
        match pick {
            Pick::Font => {
                let mut out = vec![Choice::new("System", "")];
                out.extend(self.families.iter().map(|f| Choice { label: f.clone().into(), value: f.clone().into(), font: true }));
                out
            }
            Pick::Weight => {
                let family = self.current_style().map(|s| s.font.clone()).unwrap_or_default();
                let mut weights = if family.trim().is_empty() { Vec::new() } else { self.measure.weights(family.trim()) };
                if weights.is_empty() {
                    weights = (1..=9).map(|w| w * 100).collect();
                }
                weights.into_iter().map(|w| Choice::new(weight_name(w), w.to_string())).collect()
            }
            Pick::Motion(_) => Motion::ALL.iter().enumerate().map(|(i, m)| Choice::new(m.label(), i.to_string())).collect(),
            Pick::Rhythm => Rhythm::ALL.iter().enumerate().map(|(i, r)| Choice::new(r.label(), i.to_string())).collect(),
            Pick::Repeat => vec![Choice::new("Loop while on air", "Loop"), Choice::new("Once", "Once")],
            Pick::Easing(_) | Pick::OnEasing => [(Easing::EaseOut, "Ease out"), (Easing::EaseIn, "Ease in"), (Easing::EaseInOut, "Ease in and out"), (Easing::Linear, "Linear")].iter().map(|(e, l)| Choice::new(*l, format!("{e:?}"))).collect(),
            Pick::Clock => vec![Choice::new("Time of day", "0"), Choice::new("Countdown", "1"), Choice::new("Count up", "2")],
            Pick::Fit => vec![Choice::new("Fit", "Contain"), Choice::new("Fill", "Cover"), Choice::new("Stretch", "Stretch")],
            Pick::TickerFeed => self.project.feeds.iter().map(|f| Choice::new(f.name.clone(), f.name.clone())).collect(),
            Pick::OnTake => {
                let layer = self.item.and_then(|i| self.project.rundown.get(i)).map_or(1, |i| i.layer);
                vec![Choice::new(format!("Replace layer {layer}"), "Replace"), Choice::new("Clear all", "Clear")]
            }
            Pick::Canvas => SIZES.iter().map(|(w, h)| Choice::new(format!("{w} × {h}"), format!("{w}x{h}"))).collect(),
            Pick::FeedSheet(i) => {
                let mut out = vec![Choice::new("First sheet", "")];
                if let Some(f) = self.project.feeds.get(i) {
                    out.extend(self.feeds.contents().sheets(&f.name).into_iter().map(|n| Choice::new(n.clone(), n)));
                    // A sheet asked for that the file does not have, shown as it is.
                    if !f.sheet.is_empty() && !out.iter().any(|c| c.value.as_ref() == f.sheet) {
                        out.push(Choice::new(format!("{} (missing)", f.sheet), f.sheet.clone()));
                    }
                }
                out
            }
        }
    }

    /// The selected layer's text style.
    pub(in crate::ui) fn current_style(&self) -> Option<&crate::graphic::TextStyle> {
        match &self.current_layer()?.kind {
            LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => Some(style),
            _ => None,
        }
    }

    fn pick_value(&self, pick: Pick) -> String {
        let layer = self.current_layer();
        match pick {
            Pick::Font => self.current_style().map(|s| s.font.trim().to_string()).unwrap_or_default(),
            Pick::Weight => {
                let Some(s) = self.current_style() else { return String::new() };
                // The nearest the family has, as drawn.
                let have = self.pick_options(Pick::Weight);
                have.iter().filter_map(|c| c.value.parse::<u16>().ok()).min_by_key(|w| w.abs_diff(s.weight)).map_or(s.weight.to_string(), |w| w.to_string())
            }
            Pick::Motion(way) => layer.map(|l| if way == Way::In { l.animate_in.kind } else { l.animate_out.kind }).and_then(|m| Motion::ALL.iter().position(|o| *o == m)).map(|i| i.to_string()).unwrap_or_default(),
            Pick::Easing(way) => layer.map(|l| format!("{:?}", if way == Way::In { l.animate_in.easing } else { l.animate_out.easing })).unwrap_or_default(),
            Pick::Rhythm => layer.and_then(|l| Rhythm::ALL.iter().position(|o| *o == l.animate_on.kind)).map(|i| i.to_string()).unwrap_or_default(),
            Pick::OnEasing => layer.map(|l| format!("{:?}", l.animate_on.easing)).unwrap_or_default(),
            Pick::Repeat => layer.map(|l| format!("{:?}", l.animate_on.repeat)).unwrap_or_default(),
            Pick::Clock => match layer.map(|l| &l.kind) {
                Some(LayerKind::Clock { clock: Clock::TimeOfDay { .. }, .. }) => "0".into(),
                Some(LayerKind::Clock { clock: Clock::Countdown { .. }, .. }) => "1".into(),
                Some(LayerKind::Clock { clock: Clock::CountUp { .. }, .. }) => "2".into(),
                _ => String::new(),
            },
            Pick::Fit => match layer.map(|l| &l.kind) {
                Some(LayerKind::Image { fit, .. }) => format!("{fit:?}"),
                _ => String::new(),
            },
            Pick::TickerFeed => match layer.map(|l| &l.kind) {
                Some(LayerKind::Ticker { items: TickerItems::Feed(f), .. }) => f.split_once(':').map_or(f.clone(), |(n, _)| n.to_string()),
                _ => String::new(),
            },
            Pick::Canvas => format!("{}x{}", self.project.width, self.project.height),
            Pick::OnTake => self.item.and_then(|i| self.project.rundown.get(i)).map(|i| format!("{:?}", i.on_take)).unwrap_or_default(),
            Pick::FeedSheet(i) => self.project.feeds.get(i).map(|f| f.sheet.clone()).unwrap_or_default(),
        }
    }

    /// A dropdown's choice was made: set what it is for.
    pub(in crate::ui) fn picked(&mut self, pick: Pick, value: &str, cx: &mut Context<Self>) {
        match pick {
            Pick::Font => self.set_font(value, cx),
            Pick::Weight => {
                if let Ok(w) = value.parse() {
                    self.set_weight(w, cx)
                }
            }
            Pick::Motion(way) => {
                if let Some(m) = value.parse::<usize>().ok().and_then(|i| Motion::ALL.get(i)) {
                    self.set_motion(way, *m, cx)
                }
            }
            Pick::Easing(_) | Pick::OnEasing => {
                let e = match value {
                    "EaseIn" => Easing::EaseIn,
                    "EaseInOut" => Easing::EaseInOut,
                    "Linear" => Easing::Linear,
                    _ => Easing::EaseOut,
                };
                match pick {
                    Pick::Easing(way) => self.set_easing(way, e, cx),
                    _ => self.edit_layer(cx, |l| l.animate_on.easing = e),
                }
            }
            Pick::Rhythm => {
                if let Some(r) = value.parse::<usize>().ok().and_then(|i| Rhythm::ALL.get(i)) {
                    self.set_rhythm(*r, cx)
                }
            }
            Pick::Repeat => {
                let repeat = if value == "Once" { Repeat::Once } else { Repeat::Loop };
                self.edit_layer(cx, |l| l.animate_on.repeat = repeat)
            }
            Pick::Clock => {
                if let Ok(k) = value.parse() {
                    self.set_clock(k, cx)
                }
            }
            Pick::Fit => self.set_fit(
                match value {
                    "Cover" => Fit::Cover,
                    "Stretch" => Fit::Stretch,
                    _ => Fit::Contain,
                },
                cx,
            ),
            Pick::TickerFeed => self.set_ticker_feed(value, cx),
            Pick::Canvas => {
                if let Some((w, h)) = value.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
                    self.set_canvas((w, h), cx)
                }
            }
            Pick::FeedSheet(i) => {
                if let Err(e) = self.apply_field(Field::FeedSheet(i), value, cx) {
                    self.set_notice(e, true);
                }
            }
            Pick::OnTake => {
                let on_take = if value == "Clear" { crate::graphic::OnTake::Clear } else { crate::graphic::OnTake::Replace };
                if let Some(i) = self.item.filter(|i| self.project.rundown.get(*i).is_some_and(|item| item.on_take != on_take)) {
                    self.edit_project(cx, |p| p.rundown[i].on_take = on_take);
                    self.changed(cx);
                }
            }
        }
    }
}
