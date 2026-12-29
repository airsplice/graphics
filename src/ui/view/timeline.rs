//! The timeline under the designer's canvas: a row for each layer, top
//! layer first as in the layers list, with a bar for how it comes in,
//! one for what it does on air and one for how it goes out, all on one
//! ruler. See `app::timeline` for what the ruler means and what dragging
//! does.

use gpui::{Hsla, relative};

use crate::graphic::{Motion, Repeat};
use crate::ui::app::timeline::{Part, Spans};

use super::design::kind_icon;
use super::*;

/// The heading's height: all that shows when the timeline is folded.
const HEADING: f32 = 30.;
/// The ruler's height, and a row's.
const RULER: f32 = 34.;
const ROW: f32 = 26.;
/// The column of layer names, left of the ruler.
const NAMES: f32 = 148.;

/// A bar's color: coming in, on air, going out.
fn color_of(part: Part) -> Hsla {
    match part {
        Part::In => Theme::accent(),
        Part::On => Theme::success(),
        Part::Out => Theme::warning(),
    }
}

/// The ruler's parts behind a row or the ruler itself: the hold tinted,
/// since no time on it is real, and the break before the out dark.
fn bands(s: &Spans) -> Vec<AnyElement> {
    let total = s.total();
    vec![
        div().absolute().top_0().bottom_0().left(relative(s.place(s.in_length) as f32)).w(relative((s.on_length / total) as f32)).bg(Theme::success().opacity(0.07)).into_any_element(),
        div().absolute().top_0().bottom_0().left(relative(s.place(s.lead()) as f32)).w(relative((s.gap() / total) as f32)).bg(Theme::editor_bg()).border_l_1().border_r_1().border_color(Theme::border_variant()).into_any_element(),
    ]
}

/// The playhead's line where the rehearsal is.
fn playhead(s: &Spans, at: Option<f64>) -> Option<AnyElement> {
    at.map(|t| div().absolute().top_0().bottom_0().left(relative(s.place_of(t) as f32)).w(px(1.)).bg(Theme::error()).into_any_element())
}

/// A number of seconds, as short as it can be written.
fn secs(t: f64) -> String {
    let r = (t * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

impl Studio {
    /// How much of the window's height the timeline takes: with no
    /// template to show, or folded, only its heading.
    pub(super) fn timeline_height(&self) -> f32 {
        if self.timeline.open && self.current_template().is_some() { self.pane(Pane::Timeline) } else { HEADING }
    }

    pub(super) fn render_timeline(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.timeline.open;
        let spans = self.timeline_spans();
        let at = self.rehearsal_time().zip(spans).map(|(t, s)| t.min(s.length()));
        let playing = matches!(self.rehearsal, Some(Rehearsal::Playing { .. }));
        let says = match (at, spans) {
            (Some(t), Some(s)) => s.says(t),
            (_, Some(_)) => "At rest".to_string(),
            _ => String::new(),
        };
        let heading = div()
            .h(px(HEADING))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(6.))
            .child(
                Button::new("timeline-toggle")
                    .icon(glyph(if open { Icon::ChevronDown } else { Icon::ChevronRight }))
                    .label("Timeline")
                    .ghost()
                    .small()
                    .tooltip(if open { "Hide the timeline" } else { "Show the timeline" })
                    .debug_selector(|| "timeline-toggle".into())
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_timeline(cx))),
            )
            .child(
                Button::new("timeline-play")
                    .icon(glyph(if playing { Icon::Stop } else { Icon::Play }))
                    .ghost()
                    .small()
                    .selected(playing)
                    .disabled(spans.is_none())
                    .tooltip(if playing { "Stop here (Space)" } else { "Play from the playhead (Space)" })
                    .debug_selector(|| "timeline-play".into())
                    .on_click(cx.listener(|this, _, window, cx| this.play_timeline(&PlayTimeline, window, cx))),
            )
            .child(div().id("timeline-time").debug_selector(|| "timeline-time".into()).text_xs().text_color(Theme::text_muted()).child(says));
        let panel = div().relative().h(px(self.timeline_height())).flex_none().flex().flex_col().bg(Theme::panel_bg()).border_t_1().border_color(Theme::border_variant()).child(heading);
        let Some(spans) = spans.filter(|_| open) else { return panel.into_any_element() };
        let ruler = self.timeline_ruler(&spans, at, cx);
        let rows = self.timeline_rows(&spans, at, cx);
        let rows = if rows.is_empty() { vec![div().px(px(10.)).py(px(8.)).text_sm().text_color(Theme::text_placeholder()).child("No layers to animate yet").into_any_element()] } else { rows };
        panel
            .child(div().h(px(RULER)).flex_none().flex().border_t_1().border_b_1().border_color(Theme::border_variant()).child(div().w(px(NAMES)).flex_none().border_r_1().border_color(Theme::border_variant())).child(ruler))
            .child(scroll_down("timeline-rows", div().flex().flex_col().children(rows), window, cx))
            .child(splitter(Pane::Timeline, cx))
            .into_any_element()
    }

    /// The ruler: the parts named, a tick every so often with the seconds
    /// written at the larger ones, and the playhead. A press or a drag
    /// on it moves the playhead.
    fn timeline_ruler(&mut self, s: &Spans, at: Option<f64>, cx: &mut Context<Self>) -> AnyElement {
        let total = s.total();
        // Ticks no closer than the ruler has room for, and the seconds
        // written at about a dozen of them.
        let small = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0].into_iter().find(|step| total / step <= 60.0).unwrap_or(60.0);
        let large = [0.5, 1.0, 2.0, 5.0, 10.0, 30.0].into_iter().find(|step| total / step <= 12.0).unwrap_or(60.0);
        let mut marks: Vec<AnyElement> = bands(s);
        let name = |label: &'static str, from: f64, wide: f64| div().absolute().top(px(1.)).left(relative(from as f32)).w(relative(wide as f32)).h(px(15.)).pl(px(4.)).overflow_hidden().whitespace_nowrap().text_xs().text_color(Theme::text_muted()).child(label).into_any_element();
        if s.in_length / total > 0.03 {
            marks.push(name("In", 0.0, s.in_length / total));
        }
        marks.push(name("On air, until taken out", s.place(s.in_length), s.on_length / total));
        marks.push(name("Out", s.place_out(0.0), s.tail() / total));
        for (length, place) in [(s.lead(), Spans::place as fn(&Spans, f64) -> f64), (s.tail(), Spans::place_out)] {
            for i in 0..=((length / small) + 1e-6).floor() as usize {
                let t = i as f64 * small;
                let x = place(s, t) as f32;
                let whole = ((t / large).round() * large - t).abs() < 1e-6;
                marks.push(div().absolute().bottom_0().left(relative(x)).w(px(1.)).h(px(if whole { 9. } else { 4. })).bg(Theme::border()).into_any_element());
                // Not one that would run off the end of its part.
                if whole && t + large * 0.6 <= length {
                    marks.push(div().absolute().bottom(px(1.)).left(relative(x)).pl(px(3.)).text_size(px(10.)).text_color(Theme::text_placeholder()).child(format!("{} s", secs(t))).into_any_element());
                }
            }
        }
        if let Some(t) = at {
            // The playhead's line, with a head to take hold of.
            marks.push(div().absolute().top(px(16.)).left(relative(s.place_of(t) as f32)).ml(px(-4.)).w(px(9.)).h(px(7.)).rounded(px(2.)).bg(Theme::error()).into_any_element());
        }
        marks.extend(playhead(s, at));
        div()
            .id("timeline-ruler")
            .debug_selector(|| "timeline-ruler".into())
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .cursor(CursorStyle::ResizeLeftRight)
            .child(bounds_probe(self.timeline.ruler.clone()))
            .children(marks)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&this.focus);
                this.timeline_ruler_down(f32::from(e.position.x), cx);
            }))
            .into_any_element()
    }

    /// A row for each layer, the top one first: its name, and its bars.
    fn timeline_rows(&mut self, s: &Spans, at: Option<f64>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // As the canvas draws it: with what is being typed, or dragged.
        let project = self.design_project();
        let Some(t) = self.template.as_deref().and_then(|id| project.template(id)) else { return Vec::new() };
        let layers: Vec<_> = t.layers.iter().cloned().enumerate().collect();
        drop(project);
        let total = s.total();
        let ruler_w = self.timeline.ruler.get().map_or(600.0, |b| f32::from(b.size.width));
        layers
            .into_iter()
            .rev()
            .map(|(i, l)| {
                let on = self.is_selected(i);
                // A bar from `from` along the ruler, `wide` of it: named
                // when there is room, dragged by its body, and by its
                // right edge when it has a length.
                let bar = |part: Part, from: f64, wide: f64, label: &'static str, fixed: bool, looping: bool, cx: &mut Context<Self>| -> AnyElement {
                    let color = color_of(part);
                    let room = wide as f32 * ruler_w;
                    let el = div()
                        .id(SharedString::from(format!("timeline-bar-{i}-{part:?}")))
                        .debug_selector(move || format!("timeline-bar-{i}-{part:?}"))
                        .absolute()
                        .top(px(5.))
                        .h(px(ROW - 10.))
                        .left(relative(from as f32))
                        .rounded(px(3.))
                        .bg(color.opacity(if on { 0.95 } else { 0.7 }))
                        .cursor(CursorStyle::OpenHand)
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            window.focus(&this.focus);
                            this.timeline_bar_down(i, part, false, f32::from(e.position.x), cx);
                        }));
                    if fixed {
                        // A cut: a mark from the moment it happens.
                        return el.w(px(6.)).into_any_element();
                    }
                    let named = room >= label.len() as f32 * 6.5 + if looping { 28. } else { 12. };
                    el.w(relative(wide as f32))
                        .min_w(px(8.))
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .text_size(px(11.))
                        .text_color(Theme::editor_bg())
                        .when(named, |el| el.child(div().flex_1().min_w_0().pl(px(5.)).overflow_hidden().whitespace_nowrap().child(label)))
                        .when(looping && room >= 28., |el| el.child(div().flex_none().pr(px(7.)).when(!named, |el| el.pl(px(4.))).child(glyph(Icon::Loop).xsmall())))
                        .child(
                            div()
                                .id(SharedString::from(format!("timeline-edge-{i}-{part:?}")))
                                .debug_selector(move || format!("timeline-edge-{i}-{part:?}"))
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .right_0()
                                .w(px(6.))
                                .rounded_r(px(3.))
                                .bg(color)
                                .cursor(CursorStyle::ResizeLeftRight)
                                .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    window.focus(&this.focus);
                                    this.timeline_bar_down(i, part, true, f32::from(e.position.x), cx);
                                })),
                        )
                        .into_any_element()
                };
                let mut bars: Vec<AnyElement> = bands(s);
                let (a, b, c) = (l.animate_in, l.animate_out, l.animate_on);
                let cut_in = a.kind == Motion::Cut;
                bars.push(bar(Part::In, s.place(a.delay.max(0.0)), a.duration.max(0.0) / total, a.kind.label(), cut_in, false, cx));
                if !c.is_none() {
                    // From when the layer itself is in, which can be
                    // before the template is.
                    let from = a.length() + c.delay.max(0.0);
                    let looping = c.repeat == Repeat::Loop;
                    if looping {
                        // Round and round from there: on to the take-out,
                        // and through the out.
                        let faint = Theme::success().opacity(0.22);
                        let end = (from + c.period.max(0.0)).min(s.lead());
                        bars.push(div().absolute().top(px(9.)).h(px(ROW - 18.)).left(relative(s.place(end) as f32)).w(relative(((s.lead() - end) / total) as f32)).bg(faint).into_any_element());
                        bars.push(div().absolute().top(px(9.)).h(px(ROW - 18.)).left(relative(s.place_out(0.0) as f32)).w(relative((s.tail() / total) as f32)).bg(faint).into_any_element());
                    }
                    bars.push(bar(Part::On, s.place(from), c.period.max(0.0) / total, c.kind.label(), false, looping, cx));
                }
                let cut_out = b.kind == Motion::Cut;
                bars.push(bar(Part::Out, s.place_out(b.delay.max(0.0)), b.duration.max(0.0) / total, b.kind.label(), cut_out, false, cx));
                bars.extend(playhead(s, at));
                div()
                    .id(("timeline-row", i))
                    .debug_selector(move || format!("timeline-row-{i}"))
                    .h(px(ROW))
                    .flex_none()
                    .flex()
                    .border_b_1()
                    .border_color(Theme::border_variant().opacity(0.5))
                    .when(l.hidden, |el| el.opacity(0.5))
                    .child(
                        div()
                            .id(("timeline-name", i))
                            .w(px(NAMES))
                            .flex_none()
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .border_r_1()
                            .border_color(Theme::border_variant())
                            .text_sm()
                            .when(on, |el| el.bg(Theme::selected()))
                            .when(!on, |el| el.hover(|s| s.bg(Theme::hover())))
                            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| this.select_layer(Some(i), e.modifiers().shift || e.modifiers().secondary(), cx)))
                            .child(glyph(kind_icon(&l.kind)).small().text_color(if on { Theme::accent() } else { Theme::text_placeholder() }))
                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(if on { Theme::text() } else { Theme::text_muted() }).child(l.name.clone())),
                    )
                    .child(
                        div()
                            .id(("timeline-track", i))
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .when(on, |el| el.bg(Theme::selected().opacity(0.35)))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, _, cx| this.select_layer(Some(i), false, cx)))
                            .children(bars),
                    )
                    .into_any_element()
            })
            .collect()
    }
}
