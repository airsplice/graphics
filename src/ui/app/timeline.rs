//! The designer's timeline: the template's animations laid out on one
//! ruler, in two parts. On the left the In, timed from the take, running
//! on into a hold that stands for the graphic being on air (which lasts
//! until the operator takes it out, so it is only as long as it needs to
//! be to show the layers' on-air animations going round once); on the
//! right the Out, timed again from the moment it is taken out.
//!
//! The playhead is the canvas's rehearsal: a moment of the template
//! played once, held where it was put or running. Bars are dragged
//! through the same fields the inspector types into, so the two always
//! agree and a drag is one step to undo. None of it reaches the outputs.

use gpui::Context;

use crate::graphic::{Motion, Template};

use super::typing::num;
use super::*;

/// What a dragged bar keeps to, in seconds; with Shift, a hundredth.
pub const SNAP: f64 = 0.05;

/// The shortest a bar can be dragged, so it can still be taken hold of.
const SHORTEST: f64 = 0.05;

/// The template's animation on the canvas: running since a time on the
/// window's clock, or held at a moment (seconds from the take, the out
/// starting when the in and the hold are over).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rehearsal {
    Playing { since: f64 },
    At(f64),
}

/// Which of a layer's animations a bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    In,
    On,
    Out,
}

/// The seconds the timeline shows for a template.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spans {
    /// Until every layer is in.
    pub in_length: f64,
    /// The hold: the template's stand-in for being on air.
    pub on_length: f64,
    /// From the take-out until every layer is gone.
    pub out_length: f64,
}

impl Spans {
    /// Room after the last out, so a bar can be dragged longer. (The
    /// hold is the room after the last in.)
    pub const SPARE: f64 = 0.5;

    pub fn of(t: &Template) -> Spans {
        Spans { in_length: t.in_length(), on_length: t.on_length(), out_length: t.out_length() }
    }

    /// The first part: the in and the hold, which is when the out starts
    /// in a rehearsal.
    pub fn lead(&self) -> f64 {
        self.in_length + self.on_length
    }

    /// The second part: the out and its spare room.
    pub fn tail(&self) -> f64 {
        self.out_length + Self::SPARE
    }

    /// The break between the two parts, as wide as this many seconds.
    pub fn gap(&self) -> f64 {
        (self.lead() + self.tail()) * 0.03
    }

    /// Everything across the ruler, in seconds.
    pub fn total(&self) -> f64 {
        self.lead() + self.gap() + self.tail()
    }

    /// How long a rehearsal plays for.
    pub fn length(&self) -> f64 {
        self.lead() + self.out_length
    }

    /// Where along the ruler (0 to 1) the first part's time `t` is.
    pub fn place(&self, t: f64) -> f64 {
        t / self.total()
    }

    /// Where along the ruler the time `t` after the take-out is.
    pub fn place_out(&self, t: f64) -> f64 {
        (self.lead() + self.gap() + t) / self.total()
    }

    /// Where the rehearsal's moment `t` is.
    pub fn place_of(&self, t: f64) -> f64 {
        if t < self.lead() { self.place(t.max(0.0)) } else { self.place_out((t - self.lead()).min(self.tail())) }
    }

    /// The rehearsal's moment at `x` of the way along the ruler: in the
    /// break, the take-out itself.
    pub fn moment_at(&self, x: f64) -> f64 {
        let t = x * self.total();
        if t <= self.lead() { t.max(0.0) } else { (t - self.gap()).clamp(self.lead(), self.length()) }
    }

    /// The moment `t` in words: which part it is in, and how far in.
    pub fn says(&self, t: f64) -> String {
        if t < self.in_length {
            format!("In {t:.2} s")
        } else if t < self.lead() {
            format!("On air {:.2} s", t - self.in_length)
        } else {
            format!("Out {:.2} s", t - self.lead())
        }
    }
}

/// What is being dragged in the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    Playhead,
    /// A layer's bar, by its body (its delay) or its right `edge` (how
    /// long it is): where the drag started across, the value then, and
    /// the ruler as it was, which stands while the bar moves.
    Bar { layer: usize, part: Part, edge: bool, from: f32, was: f64, spans: Spans },
}

/// The timeline panel's own state.
pub struct Timeline {
    /// Shown, or folded down to its heading.
    pub open: bool,
    pub grab: Option<Grab>,
    /// Where the ruler was drawn, to tell times from where the pointer is.
    pub ruler: crate::ui::widgets::BoundsCell,
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline { open: true, grab: None, ruler: Default::default() }
    }
}

/// The field a bar's drag changes.
fn field_of(part: Part, edge: bool) -> Field {
    match (part, edge) {
        (Part::In, false) => Field::Delay(Way::In),
        (Part::In, true) => Field::Duration(Way::In),
        (Part::Out, false) => Field::Delay(Way::Out),
        (Part::Out, true) => Field::Duration(Way::Out),
        (Part::On, false) => Field::OnDelay,
        (Part::On, true) => Field::OnPeriod,
    }
}

impl Studio {
    /// The ruler for the template in the designer, as it is drawn now:
    /// while a bar is dragged, as it was when the drag started.
    pub(in crate::ui) fn timeline_spans(&self) -> Option<Spans> {
        if let Some(Grab::Bar { spans, .. }) = self.timeline.grab {
            return Some(spans);
        }
        let project = self.design_project();
        project.template(self.template.as_deref()?).map(Spans::of)
    }

    /// The moment of the rehearsal the canvas shows, if it shows one.
    pub(in crate::ui) fn rehearsal_time(&self) -> Option<f64> {
        match self.rehearsal? {
            Rehearsal::Playing { since } => Some((self.now() - since).max(0.0)),
            Rehearsal::At(t) => Some(t),
        }
    }

    /// The timeline's Play: from where the playhead is (from the start
    /// when it is at the end, or nowhere); while playing, hold it there.
    pub(in crate::ui) fn play_timeline(&mut self, _: &PlayTimeline, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        let length = self.timeline_spans().map_or(0.0, |s| s.length());
        self.rehearsal = match self.rehearsal {
            Some(Rehearsal::Playing { since }) => Some(Rehearsal::At((self.now() - since).clamp(0.0, length))),
            Some(Rehearsal::At(t)) if t < length => Some(Rehearsal::Playing { since: self.now() - t }),
            _ => Some(Rehearsal::Playing { since: self.now() }),
        };
        self.design_stale = true;
        cx.notify();
    }

    /// Fold the timeline down to its heading, or open it again.
    pub(in crate::ui) fn toggle_timeline(&mut self, cx: &mut Context<Self>) {
        self.timeline.open = !self.timeline.open;
        self.design_stale = true;
        cx.notify();
    }

    /// Put the playhead where the pointer is, `x` across the window: the
    /// canvas shows that moment.
    fn scrub_timeline(&mut self, x: f32, cx: &mut Context<Self>) {
        let (Some(spans), Some(ruler)) = (self.timeline_spans(), self.timeline.ruler.get()) else { return };
        let w = f32::from(ruler.size.width).max(1.0);
        let along = ((x - f32::from(ruler.origin.x)) / w).clamp(0.0, 1.0);
        self.rehearsal = Some(Rehearsal::At(spans.moment_at(along as f64)));
        self.design_stale = true;
        cx.notify();
    }

    /// A press on the ruler: the playhead goes there, and follows the
    /// pointer until it is let go.
    pub(in crate::ui) fn timeline_ruler_down(&mut self, x: f32, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.timeline.grab = Some(Grab::Playhead);
        self.scrub_timeline(x, cx);
    }

    /// A press on a layer's bar, on its body or its right `edge`: the
    /// layer is selected, and the bar follows the pointer.
    pub(in crate::ui) fn timeline_bar_down(&mut self, layer: usize, part: Part, edge: bool, x: f32, cx: &mut Context<Self>) {
        self.commit_editing(cx);
        self.select_only(Some(layer));
        let Some(l) = self.current_layer() else { return };
        // A cut has no length to drag, and nor has no animation.
        let fixed = match part {
            Part::In => l.animate_in.kind == Motion::Cut,
            Part::Out => l.animate_out.kind == Motion::Cut,
            Part::On => l.animate_on.is_none(),
        };
        if (edge && fixed) || (part == Part::On && fixed) {
            cx.notify();
            return;
        }
        let was = match (part, edge) {
            (Part::In, false) => l.animate_in.delay,
            (Part::In, true) => l.animate_in.duration,
            (Part::Out, false) => l.animate_out.delay,
            (Part::Out, true) => l.animate_out.duration,
            (Part::On, false) => l.animate_on.delay,
            (Part::On, true) => l.animate_on.period,
        };
        let Some(spans) = self.timeline_spans() else { return };
        self.preview = None;
        self.timeline.grab = Some(Grab::Bar { layer, part, edge, from: x, was, spans });
        cx.notify();
    }

    /// The pointer has moved to `x` with the button down: the playhead
    /// or the bar goes with it. A bar keeps to steps of 0.05 s; `free`
    /// (Shift) lets it go by hundredths.
    pub(in crate::ui) fn timeline_move(&mut self, x: f32, free: bool, cx: &mut Context<Self>) {
        match self.timeline.grab {
            None => {}
            Some(Grab::Playhead) => self.scrub_timeline(x, cx),
            Some(Grab::Bar { part, edge, from, was, spans, .. }) => {
                let w = self.timeline.ruler.get().map_or(600.0, |b| f32::from(b.size.width)).max(1.0);
                let v = was + ((x - from) / w) as f64 * spans.total();
                let step = if free { 0.01 } else { SNAP };
                let v = ((v / step).round() * step).clamp(if edge { SHORTEST } else { 0.0 }, 60.0);
                self.preview = Some((field_of(part, edge), num(v as f32)));
                self.design_stale = true;
                cx.notify();
            }
        }
    }

    /// The button is up: a dragged bar's new time is kept, as one step
    /// to undo.
    pub(in crate::ui) fn timeline_up(&mut self, cx: &mut Context<Self>) {
        let Some(grab) = self.timeline.grab.take() else { return };
        if let Grab::Bar { part, edge, .. } = grab {
            let field = field_of(part, edge);
            if let Some((f, text)) = self.preview.take_if(|(f, _)| *f == field)
                && let Err(e) = self.apply_field(f, &text, cx)
            {
                self.set_notice(e, true);
            }
        }
        self.design_stale = true;
        cx.notify();
    }
}
