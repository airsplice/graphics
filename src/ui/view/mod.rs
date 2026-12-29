//! Drawing the window: one module per region, each an `impl Studio` that
//! renders from its state and sends what the user does back to it. The
//! root (`Render for Studio`) lays them out and binds the actions. The
//! controls are gpui-component's, so they look and behave as desktop
//! controls do; this module holds the few patterns the panels share.

mod color;
mod data;
mod design;
mod inspector;
mod playout;
mod samples;
mod settings;
mod status_bar;
mod timeline;
mod title_bar;

use gpui::{
    AnyElement, ClickEvent, Context, CursorStyle, ElementId, FontWeight, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Render, SharedString, Window, div, img, prelude::*, px, rgb,
};
use gpui_component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_component::input::{Input, NumberInput};
use gpui_component::select::Select;
use gpui_component::{Disableable as _, Selectable as _, Sizable as _, WindowExt as _};


use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::*;

/// A property's label, in a panel row.
const LABEL: f32 = 72.;

/// An icon from this app's set, at a panel's size.
pub fn glyph(icon: Icon) -> gpui_component::Icon {
    gpui_component::Icon::new(icon)
}

/// A small icon button: ghost, with a tooltip saying what it does.
pub fn tool_button(id: impl Into<ElementId>, icon: Icon, tip: &str) -> Button {
    Button::new(id).icon(glyph(icon)).ghost().small().tooltip(tip.to_string())
}

/// A panel's section heading, with what it can do on the right.
fn section(title: &str, actions: Vec<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .h(px(32.))
        .mt(px(6.))
        .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(Theme::text_muted()).child(title.to_string()))
        .children(actions)
}

/// A property: its label on the left, its controls on the right.
fn row(label: &str, content: impl IntoElement) -> gpui::Div {
    div().flex().items_center().gap(px(8.)).min_h(px(30.)).child(div().w(px(LABEL)).flex_none().text_xs().text_color(Theme::text_muted()).child(label.to_string())).child(div().flex_1().min_w_0().flex().items_center().gap(px(6.)).child(content))
}

/// `content` scrolling down in the space it is given, with a scroll bar.
fn scroll_down(id: &str, content: gpui::Div, window: &mut Window, cx: &mut gpui::App) -> gpui::Div {
    let handle = window.use_keyed_state(SharedString::from(format!("{id}-scroll")), cx, |_, _| gpui::ScrollHandle::new()).read(cx).clone();
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(content.id(SharedString::from(id.to_string())).size_full().overflow_y_scroll().track_scroll(&handle))
        .child(div().absolute().top_0().left_0().right_0().bottom_0().child(gpui_component::scroll::Scrollbar::vertical(&handle)))
}

/// A panel of properties at the side, `w` wide, scrolling down: on the
/// left of the window or (not `left`) the right.
fn side_panel(id: &str, w: f32, left: bool, body: Vec<AnyElement>, window: &mut Window, cx: &mut gpui::App) -> gpui::Div {
    let content = div().px(px(12.)).pb(px(24.)).flex().flex_col().gap(px(4.)).children(body);
    div()
        .relative()
        .w(px(w))
        .flex_none()
        .flex()
        .flex_col()
        .bg(Theme::panel_bg())
        .border_color(Theme::border_variant())
        .when(left, |el| el.border_r_1())
        .when(!left, |el| el.border_l_1())
        .child(scroll_down(id, content, window, cx))
}

/// A panel's edge: drag it to make the panel wider or narrower (the
/// templates list or the timeline taller or shorter), double-click it for the usual size.
/// Goes in the panel, which is `relative`.
fn splitter(pane: Pane, cx: &mut Context<Studio>) -> gpui::Stateful<gpui::Div> {
    let down = matches!(pane, Pane::Templates | Pane::Timeline);
    let el = div().id(SharedString::from(format!("splitter-{pane:?}"))).debug_selector(move || format!("splitter-{pane:?}")).absolute();
    let el = match pane {
        Pane::Layers | Pane::Rundown => el.top_0().bottom_0().right(px(-3.)).w(px(6.)).cursor(CursorStyle::ResizeLeftRight),
        Pane::Inspector | Pane::Item => el.top_0().bottom_0().left(px(-3.)).w(px(6.)).cursor(CursorStyle::ResizeLeftRight),
        Pane::Templates => el.left_0().right_0().bottom(px(-3.)).h(px(6.)).cursor(CursorStyle::ResizeUpDown),
        Pane::Timeline => el.left_0().right_0().top(px(-3.)).h(px(6.)).cursor(CursorStyle::ResizeUpDown),
    };
    el.hover(|s| s.bg(Theme::accent().opacity(0.5))).on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, e: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            window.focus(&this.focus);
            if e.click_count >= 2 {
                this.pane_reset(pane, cx);
            } else {
                this.pane_start(pane, f32::from(if down { e.position.y } else { e.position.x }), cx);
            }
        }),
    )
}

impl Studio {
    /// A panel's width (the templates list's height), as dragged.
    pub(super) fn pane(&self, pane: Pane) -> f32 {
        self.settings.panes.get(pane)
    }

    /// A field's input: a number's with its stepper and unit, others plain.
    /// Edged in red when what was typed last was refused.
    fn field(&mut self, field: Field, placeholder: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = self.input(field, placeholder, window, cx);
        let invalid = self.invalid == Some(field);
        let el: AnyElement = match field.number() {
            Some((_, unit)) => NumberInput::new(&state).small().when(!unit.is_empty(), |el| el.suffix(div().text_xs().text_color(Theme::text_placeholder()).child(unit))).into_any_element(),
            None if field == Field::TickerLines => Input::new(&state).small().h(px(184.)).into_any_element(),
            None => Input::new(&state).small().into_any_element(),
        };
        div().id(field.id()).debug_selector(move || field.id().to_string()).flex_1().min_w_0().rounded(px(5.)).when(invalid, |el| el.border_1().border_color(Theme::error())).child(el).into_any_element()
    }

    /// A number with a short label before it (X, Y, W, H): drag the label
    /// across to change the number, as design apps do.
    fn number(&mut self, label: &'static str, field: Field, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = self.input(field, "", window, cx);
        let invalid = self.invalid == Some(field);
        let grip = div()
            .id(SharedString::from(format!("scrub-{field:?}")))
            .px(px(2.))
            .text_xs()
            .text_color(Theme::text_placeholder())
            .cursor(CursorStyle::ResizeLeftRight)
            .child(label)
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&this.focus);
                this.scrub_start(field, f32::from(e.position.x), cx);
            }));
        let unit = field.number().map_or("", |(_, u)| u);
        div()
            .id(field.id())
            .debug_selector(move || field.id().to_string())
            .flex_1()
            .min_w_0()
            .rounded(px(5.))
            .when(invalid, |el| el.border_1().border_color(Theme::error()))
            .child(Input::new(&state).small().prefix(grip).when(!unit.is_empty() && unit != "px", |el| el.suffix(div().text_xs().text_color(Theme::text_placeholder()).child(unit))))
            .into_any_element()
    }

    /// A dropdown.
    fn dropdown(&mut self, pick: Pick, placeholder: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = self.pick(pick, window, cx);
        let id = format!("pick-{pick:?}");
        div().id(SharedString::from(id.clone())).debug_selector(move || id.clone()).flex_1().min_w_0().child(Select::new(&state).small().placeholder(placeholder.to_string()).menu_width(px(240.))).into_any_element()
    }
}

/// Icon buttons side by side, the picked one held down: a segmented
/// control.
fn segmented<T: Copy + PartialEq + 'static>(id: &str, options: &[(T, Icon, &str)], picked: Option<T>, cx: &mut Context<Studio>, on_pick: fn(&mut Studio, T, &mut Context<Studio>)) -> AnyElement {
    let values: Vec<T> = options.iter().map(|o| o.0).collect();
    let mut group = ButtonGroup::new(SharedString::from(id.to_string())).small().outline();
    for (v, icon, tip) in options {
        let sel = format!("{id}-{tip}");
        group = group.child(Button::new(SharedString::from(sel.clone())).icon(glyph(*icon)).tooltip(tip.to_string()).selected(picked == Some(*v)).debug_selector(move || sel.clone()));
    }
    let entity = cx.entity();
    group
        .on_click(move |picked: &Vec<usize>, _, cx| {
            if let Some(v) = picked.first().and_then(|i| values.get(*i)).copied() {
                entity.update(cx, |this, cx| on_pick(this, v, cx));
            }
        })
        .into_any_element()
}

/// A picture fitted in its box, over a checkerboard where it is clear.
fn picture(image: Option<std::sync::Arc<gpui::RenderImage>>, id: impl Into<ElementId>) -> gpui::Stateful<gpui::Div> {
    div().id(id).relative().size_full().bg(rgb(0x1b1e24)).child(checker()).children(image.map(|i| img(i).absolute().inset_0().size_full().object_fit(ObjectFit::Fill)))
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
        let mut context = KeyContext::new_with_defaults();
        context.add(STUDIO_CONTEXT);
        context.add(match self.view {
            View::Design => "Design",
            View::Playout => "Playout",
            View::Data => "Data",
        });
        // Single-key shortcuts work while the window itself has the focus:
        // not while text is edited on the canvas, nor while an input, a
        // dropdown or a menu has it.
        let elsewhere = window.focused(cx).is_some_and(|f| f != self.focus);
        if self.editing.is_some() || elsewhere || self.renaming.is_some() {
            context.add("editing");
        }
        let center = match self.view {
            View::Design => self.render_design(window, cx),
            View::Playout => self.render_playout(window, cx),
            View::Data => self.render_data(window, cx),
        };
        let settings = self.render_settings(window, cx);
        let samples = self.render_samples(window, cx);
        let title = self.render_title_bar(window, cx);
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
            .capture_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                // Escape in a panel's field puts back what it held.
                if e.keystroke.key == "escape" && e.keystroke.modifiers.number_of_modifiers() == 0 {
                    if let Some(what) = this.renaming.as_ref().map(|(w, ..)| w.clone()) {
                        this.finish_rename(&what, None, cx);
                        window.focus(&this.focus);
                        cx.stop_propagation();
                    } else if this.revert_input(window, cx) {
                        cx.stop_propagation();
                    }
                }
            }))
            .on_key_down(cx.listener(Self::editing_key))
            .on_action(cx.listener(Self::take))
            .on_action(cx.listener(Self::update_live))
            .on_action(cx.listener(Self::take_out))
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
            .on_action(cx.listener(Self::preview_animation))
            .on_action(cx.listener(Self::play_timeline))
            .on_action(cx.listener(Self::commit_field))
            .on_action(cx.listener(|this, _: &DuplicateSelected, _, cx| this.duplicate_selected_layers(cx)))
            .on_action(cx.listener(|this, _: &EditText, _, cx| this.edit_text(None, cx)))
            .on_action(cx.listener(|this, _: &AlignTextLeft, _, cx| this.set_align(crate::graphic::Align::Left, cx)))
            .on_action(cx.listener(|this, _: &AlignTextCenter, _, cx| this.set_align(crate::graphic::Align::Center, cx)))
            .on_action(cx.listener(|this, _: &AlignTextRight, _, cx| this.set_align(crate::graphic::Align::Right, cx)))
            .on_action(cx.listener(|this, _: &NudgeLeft, _, cx| this.nudge(-1.0, 0.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeRight, _, cx| this.nudge(1.0, 0.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeUp, _, cx| this.nudge(0.0, -1.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeDown, _, cx| this.nudge(0.0, 1.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeLeftFar, _, cx| this.nudge(-10.0, 0.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeRightFar, _, cx| this.nudge(10.0, 0.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeUpFar, _, cx| this.nudge(0.0, -10.0, cx)))
            .on_action(cx.listener(|this, _: &NudgeDownFar, _, cx| this.nudge(0.0, 10.0, cx)))
            .on_action(cx.listener(|this, _: &BringToFront, _, cx| this.arrange(Arrange::Front, cx)))
            .on_action(cx.listener(|this, _: &BringForward, _, cx| this.arrange(Arrange::Forward, cx)))
            .on_action(cx.listener(|this, _: &SendBackward, _, cx| this.arrange(Arrange::Backward, cx)))
            .on_action(cx.listener(|this, _: &SendToBack, _, cx| this.arrange(Arrange::Back, cx)))
            .on_action(cx.listener(|this, _: &PointerTool, _, cx| this.set_tool(Tool::Pointer, cx)))
            .on_action(cx.listener(|this, _: &TextTool, _, cx| this.set_tool(Tool::Text, cx)))
            .on_action(cx.listener(|this, _: &RectangleTool, _, cx| this.set_tool(Tool::Rectangle, cx)))
            .on_action(cx.listener(|this, _: &EllipseTool, _, cx| this.set_tool(Tool::Ellipse, cx)))
            .on_action(cx.listener(|this, _: &LineTool, _, cx| this.set_tool(Tool::Line, cx)))
            .on_action(cx.listener(|this, _: &ImageTool, _, cx| this.set_tool(Tool::Image, cx)))
            .on_action(cx.listener(|this, _: &TickerTool, _, cx| this.set_tool(Tool::Ticker, cx)))
            .on_action(cx.listener(|this, _: &ClockTool, _, cx| this.set_tool(Tool::Clock, cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom_by(true, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom_by(false, cx)))
            .on_action(cx.listener(|this, _: &ZoomFit, _, cx| this.set_zoom(None, cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.commit_editing(cx);
                this.settings_open = !this.settings_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowDesign, _, cx| this.show_view(View::Design, cx)))
            .on_action(cx.listener(|this, _: &ShowPlayout, _, cx| this.show_view(View::Playout, cx)))
            .on_action(cx.listener(|this, _: &ShowData, _, cx| this.show_view(View::Data, cx)))
            // A press anywhere first leaves what was being typed in (set as
            // it leaves); an input pressed on then takes the focus itself.
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, _| {
                if e.button == MouseButton::Left && this.editing.is_none() {
                    window.focus(&this.focus);
                }
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if this.resizing.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.pane_move(f32::from(e.position.x), f32::from(e.position.y), cx);
                    } else {
                        this.pane_end(cx);
                    }
                    return;
                }
                if this.scrub.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.scrub_move(f32::from(e.position.x), e.modifiers.shift, cx);
                    } else {
                        this.scrub_end(cx);
                    }
                    return;
                }
                if this.timeline.grab.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.timeline_move(f32::from(e.position.x), e.modifiers.shift, cx);
                    } else {
                        this.timeline_up(cx);
                    }
                    return;
                }
                if e.pressed_button == Some(MouseButton::Left) {
                    this.canvas_move(e.position, e.modifiers, cx);
                } else if this.drag.is_some() {
                    this.canvas_up(cx);
                } else if this.view == View::Design {
                    this.canvas_move(e.position, e.modifiers, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, _, cx| {
                if this.resizing.is_some() {
                    this.pane_end(cx);
                } else if this.scrub.is_some() {
                    this.scrub_end(cx);
                } else if this.timeline.grab.is_some() {
                    this.timeline_move(f32::from(e.position.x), e.modifiers.shift, cx);
                    this.timeline_up(cx);
                } else if this.drag.is_some() {
                    this.canvas_move(e.position, e.modifiers, cx);
                    this.canvas_up(cx);
                }
            }))
            .child(title)
            .child(div().flex_1().min_h_0().flex().child(center))
            .child(self.render_status_bar(cx))
            .children(settings)
            .children(samples)
            .children(gpui_component::Root::render_sheet_layer(window, cx))
            .children(gpui_component::Root::render_dialog_layer(window, cx))
            .children(gpui_component::Root::render_notification_layer(window, cx))
    }
}
