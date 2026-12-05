//! Drawing the window: one module per region, each an `impl Studio` that
//! renders from its state and sends what the user does back to it. The
//! root (`Render for Studio`) lays them out and binds the actions.

mod data;
mod design;
mod field_text;
mod inspector;
mod playout;
mod samples;
mod settings;
mod status_bar;
mod title_bar;

use gpui::{
    AnyElement, ClickEvent, Context, ElementId, FontWeight, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Render, Window,
    div, img, prelude::*, px, rgb,
};

use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::*;

pub use field_text::LINE as FIELD_LINE;

/// The side panels' width.
const SIDE: f32 = 260.;
/// The inspector's width.
const INSPECTOR: f32 = 320.;

impl Studio {
    /// A typed field: what it holds, or what is being typed, with the
    /// caret or selection.
    fn field_el(&self, field: Field, placeholder: &str, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let editing = self.editing_in(field);
        let text = editing.map_or_else(|| self.field_text(field), |e| e.text.clone());
        let edit = editing.map(|e| field_text::Edit { selection: e.selection.clone(), cursor: e.cursor(), downstream: e.downstream, marked: e.marked.clone(), scroll: e.scroll });
        let el = field_text::FieldText { studio: cx.entity(), field, text: text.into(), placeholder: placeholder.to_string().into(), multiline: field.multiline(), edit };
        crate::ui::widgets::field(field.id(), el, editing.is_some(), self.invalid == Some(field)).debug_selector(move || field.id().to_string())
    }

    /// A field with a small label over it.
    fn labeled(&self, label: &str, field: Field, width: f32, placeholder: &str, cx: &mut Context<Self>) -> gpui::Div {
        div().w(px(width)).flex().flex_col().gap(px(2.)).child(div().text_xs().text_color(Theme::text_muted()).child(label.to_string())).child(self.field_el(field, placeholder, cx))
    }

    /// A picture fitted in its box, over a checkerboard where it is clear.
    fn picture(image: Option<std::sync::Arc<gpui::RenderImage>>, id: impl Into<ElementId>) -> gpui::Stateful<gpui::Div> {
        div().id(id).relative().size_full().bg(rgb(0x1b1e24)).child(checker()).children(image.map(|i| img(i).absolute().inset_0().size_full().object_fit(ObjectFit::Fill)))
    }
}

/// A checkerboard, as image editors show transparency.
fn checker() -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        |bounds, _, window, _| {
            let size = 12.0;
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let (cols, rows) = ((w / size).ceil() as i32, (h / size).ceil() as i32);
            for r in 0..rows {
                for c in (0..cols).filter(|c| (c + r) % 2 == 0) {
                    let x = bounds.origin.x + px(c as f32 * size);
                    let y = bounds.origin.y + px(r as f32 * size);
                    let cell = gpui::Bounds::new(gpui::point(x, y), gpui::size(px(size.min(w - c as f32 * size)), px(size.min(h - r as f32 * size))));
                    window.paint_quad(gpui::fill(cell, rgb(0x262a32)));
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Fields add themselves as they are drawn.
        self.field_order.clear();
        let mut context = KeyContext::new_with_defaults();
        context.add(STUDIO_CONTEXT);
        context.add(match self.view {
            View::Design => "Design",
            View::Playout => "Playout",
            View::Data => "Data",
        });
        if self.editing.is_some() {
            context.add("editing");
        }
        let center = match self.view {
            View::Design => self.render_design(window, cx),
            View::Playout => self.render_playout(window, cx),
            View::Data => self.render_data(cx),
        };
        let settings = self.render_settings(window, cx);
        let samples = self.render_samples(window, cx);
        div()
            .id("root")
            .key_context(context)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(Theme::editor_bg())
            .text_color(Theme::text())
            .on_key_down(cx.listener(Self::editing_key))
            .on_action(cx.listener(Self::take))
            .on_action(cx.listener(Self::take_out))
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::all_out))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::delete_selected))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::new_project))
            .on_action(cx.listener(Self::open_project))
            .on_action(cx.listener(Self::save_project))
            .on_action(cx.listener(Self::save_project_as))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::character_palette))
            .on_action(cx.listener(Self::open_samples))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.commit_editing(cx);
                this.settings_open = !this.settings_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowDesign, _, cx| this.show_view(View::Design, cx)))
            .on_action(cx.listener(|this, _: &ShowPlayout, _, cx| this.show_view(View::Playout, cx)))
            .on_action(cx.listener(|this, _: &ShowData, _, cx| this.show_view(View::Data, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.commit_editing(cx);
                window.focus(&this.focus);
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    this.canvas_move(e.position, cx);
                } else if this.drag.is_some() {
                    this.canvas_up(cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, _, cx| {
                if this.drag.is_some() {
                    this.canvas_move(e.position, cx);
                    this.canvas_up(cx);
                }
            }))
            .child(self.render_title_bar(cx))
            .child(div().flex_1().min_h_0().flex().child(center))
            .child(self.render_status_bar())
            .children(settings)
            .children(samples)
    }
}
