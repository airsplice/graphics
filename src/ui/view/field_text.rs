//! A field's text, drawn with the window's own text layout so a click,
//! the caret and a selection fall exactly on the characters: one line
//! scrolled to keep the caret in view, or several wrapped to the field's
//! width, the field growing to fit them. While a field is typed in, this
//! is where the window's input handler is registered, so typing, accents
//! and input methods arrive as the system sends them.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, SharedString, Size, Style, TextAlign, TextRun, TextStyle, UnderlineStyle, Window, WrappedLine, fill, point, px, relative,
    size,
};

use crate::ui::app::{Field, FieldLayout, Studio};
use crate::ui::theme::Theme;

/// Space between a field's edge and its text.
pub const PAD_X: f32 = 6.;
pub const PAD_Y: f32 = 2.;
/// A line of a field's text.
pub const LINE: f32 = 18.;

/// What the field shows while being typed in.
#[derive(Clone)]
pub struct Edit {
    pub selection: Range<usize>,
    pub cursor: usize,
    pub downstream: bool,
    pub marked: Option<Range<usize>>,
    pub scroll: Pixels,
}

pub struct FieldText {
    pub studio: Entity<Studio>,
    pub field: Field,
    pub text: SharedString,
    pub placeholder: SharedString,
    pub multiline: bool,
    pub edit: Option<Edit>,
}

impl IntoElement for FieldText {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// `text` shaped into paragraphs, each wrapped to `wrap`: each paragraph's
/// start in the text, its lines and its top.
fn shape(text: &SharedString, color: Hsla, marked: Option<&Range<usize>>, style: &TextStyle, wrap: Option<Pixels>, window: &mut Window) -> Vec<(usize, WrappedLine, Pixels)> {
    let run = |len: usize, underline: bool| TextRun {
        len,
        font: style.font(),
        color,
        background_color: None,
        underline: underline.then_some(UnderlineStyle { color: Some(color), thickness: px(1.), wavy: false }),
        strikethrough: None,
    };
    let runs: Vec<TextRun> = match marked.filter(|m| m.end <= text.len() && m.start < m.end) {
        Some(m) => [run(m.start, false), run(m.end - m.start, true), run(text.len() - m.end, false)].into_iter().filter(|r| r.len > 0).collect(),
        None => vec![run(text.len(), false)],
    };
    let font_size = style.font_size.to_pixels(window.rem_size());
    let lines = window.text_system().shape_text(text.clone(), font_size, &runs, wrap, None).map(|l| l.into_vec()).unwrap_or_default();
    let (mut start, mut top) = (0, Pixels::ZERO);
    lines
        .into_iter()
        .map(|line| {
            let here = (start, line.clone(), top);
            start += line.len() + 1;
            top += line.size(px(LINE)).height;
            here
        })
        .collect()
}

pub struct Prepainted {
    hitbox: Hitbox,
    /// What is drawn: the text, or the placeholder.
    shown: Vec<(usize, WrappedLine, Pixels)>,
    layout: Rc<FieldLayout>,
    selection: Vec<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
}

impl Element for FieldText {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, _: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let text_style = window.text_style();
        let (text, multiline) = (self.text.clone(), self.multiline);
        let id = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(w) => Some(w),
                _ => None,
            });
            let lines = if multiline && !text.is_empty() {
                let wrap = width.map(|w| (w - px(2. * PAD_X)).max(px(1.)));
                shape(&text, text_style.color, None, &text_style, wrap, window).iter().map(|(_, l, _)| l.wrap_boundaries().len() + 1).sum::<usize>().max(1)
            } else {
                1
            };
            size(width.unwrap_or_default(), px(LINE * lines as f32 + 2. * PAD_Y))
        });
        (id, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, _: &mut App) -> Prepainted {
        let style = window.text_style();
        let lh = px(LINE);
        let area = (bounds.size.width - px(2. * PAD_X)).max(px(1.));
        let wrap = self.multiline.then_some(area);
        let marked = self.edit.as_ref().and_then(|e| e.marked.as_ref());
        let paragraphs = if self.text.is_empty() { Vec::new() } else { shape(&self.text, style.color, marked, &style, wrap, window) };
        let shown = if self.text.is_empty() && !self.placeholder.is_empty() { shape(&self.placeholder, Theme::text_placeholder(), None, &style, wrap, window) } else { paragraphs.clone() };
        let width = paragraphs.iter().map(|(_, l, _)| l.width()).fold(Pixels::ZERO, Pixels::max);
        let height = paragraphs.last().map_or(lh, |(_, l, top)| *top + l.size(lh).height);
        let mut layout = FieldLayout { paragraphs, line_height: lh, origin: bounds.origin + point(px(PAD_X), px(PAD_Y)), size: Size { width, height } };
        let mut caret = None;
        let mut selection = Vec::new();
        if let Some(edit) = &mut self.edit {
            // One line scrolls to keep the caret in view.
            if !self.multiline {
                let x = layout.position(edit.cursor, edit.downstream).x;
                let mut scroll = edit.scroll;
                if x - scroll > area - px(1.) {
                    scroll = x - area + px(1.);
                }
                if x < scroll {
                    scroll = x;
                }
                edit.scroll = scroll.min((width - area + px(1.)).max(Pixels::ZERO)).max(Pixels::ZERO);
                layout.origin.x -= edit.scroll;
            }
            let at = |p: gpui::Point<Pixels>| layout.origin + p;
            if edit.selection.is_empty() {
                let p = at(layout.position(edit.cursor, edit.downstream));
                caret = Some(Bounds::new(p, size(px(1.5), lh)));
            } else {
                let (a, b) = (layout.position(edit.selection.start, true), layout.position(edit.selection.end, false));
                let right = width.max(area) + edit.scroll;
                if a.y == b.y {
                    selection.push(Bounds::from_corners(at(a), at(point(b.x, b.y + lh))));
                } else {
                    selection.push(Bounds::from_corners(at(a), at(point(right, a.y + lh))));
                    if b.y > a.y + lh {
                        selection.push(Bounds::from_corners(at(point(Pixels::ZERO, a.y + lh)), at(point(right, b.y))));
                    }
                    selection.push(Bounds::from_corners(at(point(Pixels::ZERO, b.y)), at(point(b.x, b.y + lh))));
                }
            }
        }
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        Prepainted { hitbox, shown, layout: Rc::new(layout), selection, caret }
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), state: &mut Prepainted, window: &mut Window, cx: &mut App) {
        let studio = self.studio.clone();
        let field = self.field;
        if self.edit.is_some() {
            let focus = studio.read(cx).focus.clone();
            window.handle_input(&focus, ElementInputHandler::new(bounds, studio.clone()), cx);
        }
        window.set_cursor_style(CursorStyle::IBeam, &state.hitbox);
        let layout = state.layout.clone();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for r in &state.selection {
                window.paint_quad(fill(*r, Theme::accent().opacity(0.3)));
            }
            for (_, line, top) in &state.shown {
                let _ = line.paint(layout.origin + point(Pixels::ZERO, *top), layout.line_height, TextAlign::Left, None, window, cx);
            }
            if let Some(c) = state.caret {
                window.paint_quad(fill(c, Theme::accent()));
            }
        });

        let len = self.text.len();
        let (hitbox, l) = (state.hitbox.clone(), layout.clone());
        let s = studio.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !hitbox.is_hovered(window) {
                return;
            }
            let (at, downstream) = l.index_at(e.position - l.origin, len);
            s.update(cx, |s, cx| s.field_mouse_down(field, at, downstream, e.click_count, e.modifiers.shift, cx));
            cx.stop_propagation();
        });
        let (l, s) = (layout.clone(), studio.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Bubble || e.pressed_button != Some(MouseButton::Left) || !s.read(cx).dragging_in(field) {
                return;
            }
            let (at, downstream) = l.index_at(e.position - l.origin, len);
            s.update(cx, |s, cx| s.field_drag(at, downstream, cx));
        });
        let s = studio.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && s.read(cx).dragging_in(field) {
                s.update(cx, |s, _| s.field_mouse_up());
            }
        });

        let scroll = self.edit.as_ref().map(|e| e.scroll);
        studio.update(cx, |s, _| s.field_drawn(field, layout, scroll));
    }
}
