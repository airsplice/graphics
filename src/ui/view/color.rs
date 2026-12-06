//! A color control: a swatch that opens the picker (saturation and
//! brightness square, hue and opacity sliders, the project's colors) and
//! the color's hex beside it.

use gpui::{App, Bounds, Entity, DispatchPhase, Hitbox, HitboxBehavior, Hsla, Pixels, Rgba, fill, linear_color_stop, linear_gradient, point, size};
use gpui_component::popover::Popover;

use crate::graphic::Color;
use crate::ui::app::color::{Hsv, Part};

use super::*;

fn hsla(c: Color) -> Hsla {
    Rgba { r: c.r as f32 / 255.0, g: c.g as f32 / 255.0, b: c.b as f32 / 255.0, a: c.a as f32 / 255.0 }.into()
}

/// A swatch: the color over a checkerboard where it is clear.
fn swatch(c: Option<Color>, size: f32) -> gpui::Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(4.))
        .border_1()
        .border_color(Theme::border())
        .overflow_hidden()
        .relative()
        .child(checker())
        .children(c.map(|c| div().absolute().inset_0().bg(hsla(c))))
}

/// A part of the picker that can be dragged: painted by `paint`, sending
/// where the pointer is (0 to 1 across and down) while pressed, even
/// outside it.
fn draggable(studio: Entity<Studio>, hue: Hue, part: Part, w: f32, h: f32, paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> impl IntoElement {
    gpui::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds: Bounds<Pixels>, hitbox: Hitbox, window: &mut Window, _: &mut App| {
            paint(bounds, window);
            let at = move |p: gpui::Point<Pixels>| (f32::from(p.x - bounds.origin.x) / f32::from(bounds.size.width), f32::from(p.y - bounds.origin.y) / f32::from(bounds.size.height));
            let s = studio.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hitbox.is_hovered(window) {
                    s.update(cx, |s, cx| s.pick_color(hue, part, at(e.position), cx));
                    cx.stop_propagation();
                }
            });
            let s = studio.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && e.pressed_button == Some(MouseButton::Left) && s.read(cx).picking == Some((hue, part)) {
                    s.update(cx, |s, cx| s.pick_color(hue, part, at(e.position), cx));
                }
            });
            let s = studio.clone();
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && s.read(cx).picking == Some((hue, part)) {
                    s.update(cx, |s, cx| s.pick_color_end(cx));
                }
            });
        },
    )
    .w(px(w))
    .h(px(h))
    .flex_none()
}

/// A round handle at `p`.
fn knob(window: &mut Window, p: gpui::Point<Pixels>, color: Hsla) {
    let r = px(7.);
    window.paint_quad(gpui::quad(Bounds::new(p - point(r, r), size(r * 2., r * 2.)), r, color, px(2.), gpui::white(), gpui::BorderStyle::Solid));
}

impl Studio {
    /// A color property: the swatch that opens the picker, and its hex.
    pub(super) fn color_row(&mut self, label: &str, hue: Hue, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let hex = self.field(Field::Color(hue), "#RRGGBBAA", window, cx);
        let shown = self.hsv(hue).map(Hsv::color);
        let me = cx.entity();
        let id = format!("color-{hue:?}");
        let trigger = Button::new(SharedString::from(id.clone())).outline().small().compact().child(swatch(shown, 16.)).debug_selector(move || id.clone());
        let picker = Popover::new(SharedString::from(format!("picker-{hue:?}"))).trigger(trigger).content(move |_, _, cx| {
            let s = me.read(cx);
            let hsv = s.hsv(hue).unwrap_or(Hsv { h: 0.0, s: 0.0, v: 0.0, a: 1.0 });
            let swatches = s.project_colors();
            let pure = hsla(Hsv { h: hsv.h, s: 1.0, v: 1.0, a: 1.0 }.color());
            let opaque = hsla(Color { a: 255, ..hsv.color() });
            let (sq_w, sq_h) = (232.0, 150.0);
            let square = draggable(me.clone(), hue, Part::Square, sq_w, sq_h, move |b, window| {
                window.paint_quad(fill(b, pure));
                window.paint_quad(fill(b, linear_gradient(90., linear_color_stop(gpui::white(), 0.), linear_color_stop(gpui::white().opacity(0.), 1.))));
                window.paint_quad(fill(b, linear_gradient(180., linear_color_stop(gpui::black().opacity(0.), 0.), linear_color_stop(gpui::black(), 1.))));
                let p = b.origin + point(b.size.width * hsv.s, b.size.height * (1.0 - hsv.v));
                knob(window, p, opaque);
            });
            let hue_bar = draggable(me.clone(), hue, Part::Hue, sq_w, 12.0, move |b, window| {
                // Six pieces round the color wheel.
                for i in 0..6 {
                    let at = |k: f32| hsla(Hsv { h: k * 60.0, s: 1.0, v: 1.0, a: 1.0 }.color());
                    let piece = Bounds::new(b.origin + point(b.size.width * (i as f32 / 6.0), px(0.)), size(b.size.width / 6.0 + px(0.5), b.size.height));
                    window.paint_quad(fill(piece, linear_gradient(90., linear_color_stop(at(i as f32), 0.), linear_color_stop(at(i as f32 + 1.0), 1.))));
                }
                knob(window, b.origin + point(b.size.width * (hsv.h / 360.0), b.size.height / 2.0), pure);
            });
            let alpha_bar = draggable(me.clone(), hue, Part::Alpha, sq_w, 12.0, move |b, window| {
                let cell = 6.0;
                let cols = (f32::from(b.size.width) / cell).ceil() as i32;
                for c in 0..cols {
                    for r in 0..2 {
                        let shade: Hsla = if (c + r) % 2 == 0 { rgb(0x9a9a9a).into() } else { rgb(0xd0d0d0).into() };
                        window.paint_quad(fill(Bounds::new(b.origin + point(px(c as f32 * cell), px(r as f32 * cell)), size(px(cell), px(cell))), shade));
                    }
                }
                window.paint_quad(fill(b, linear_gradient(90., linear_color_stop(opaque.opacity(0.), 0.), linear_color_stop(opaque, 1.))));
                knob(window, b.origin + point(b.size.width * hsv.a, b.size.height / 2.0), opaque);
            });
            let me2 = me.clone();
            div()
                .p(px(10.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(div().rounded(px(4.)).overflow_hidden().child(square))
                .child(hue_bar)
                .child(alpha_bar)
                .when(!swatches.is_empty(), |el| {
                    el.child(div().text_xs().text_color(Theme::text_muted()).child("In this project")).child(div().flex().flex_wrap().gap(px(6.)).w(px(sq_w)).children(swatches.into_iter().enumerate().map(|(i, c)| {
                        let m = me2.clone();
                        div().id(("swatch", i)).cursor_pointer().child(swatch(Some(c), 20.)).on_click(move |_, _, cx| m.update(cx, |s, cx| s.set_color_now(hue, c, cx)))
                    })))
                })
        });
        row(label, div().flex().items_center().gap(px(6.)).w_full().child(picker).child(hex))
    }
}
