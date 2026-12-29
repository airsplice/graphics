//! Design: templates and layers on the left, the canvas with its tools
//! above it in the middle, the inspector on the right. Lists work as in
//! design apps: "+" menus to add, right-click for more, double-click to
//! rename, drag to reorder, eye and lock on each layer.

use gpui::{CursorStyle, ElementInputHandler, Hsla, Pixels, rgba};
use gpui_component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};

use crate::graphic::LayerKind;
use crate::graphic::presets::Preset;
use crate::graphic::text::placeholders;
use crate::ui::app::canvas;

use super::*;

/// A row of a list, selected or not.
fn list_row(id: impl Into<ElementId>, on: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .rounded(px(5.))
        .text_sm()
        .when(on, |el| el.bg(Theme::selected()))
        .when(!on, |el| el.hover(|s| s.bg(Theme::hover())))
}

pub fn kind_icon(kind: &LayerKind) -> Icon {
    match kind {
        LayerKind::Text { .. } => Icon::Text,
        LayerKind::Shape { form, .. } => form_icon(form),
        LayerKind::Image { .. } => Icon::Image,
        LayerKind::Ticker { .. } => Icon::Ticker,
        LayerKind::Clock { .. } => Icon::Clock,
    }
}

pub fn form_icon(form: &crate::graphic::Form) -> Icon {
    use crate::graphic::Form;
    match form {
        Form::Rectangle => Icon::Shape,
        Form::Ellipse => Icon::Ellipse,
        Form::Line { .. } => Icon::Line,
        Form::Polygon { .. } => Icon::Polygon,
        Form::Star { .. } => Icon::Star,
        Form::Parallelogram { .. } => Icon::Parallelogram,
    }
}

fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Pointer => Icon::Pointer,
        Tool::Text => Icon::Text,
        Tool::Rectangle => Icon::Shape,
        Tool::Ellipse => Icon::Ellipse,
        Tool::Line => Icon::Line,
        Tool::Polygon => Icon::Polygon,
        Tool::Star => Icon::Star,
        Tool::Parallelogram => Icon::Parallelogram,
        Tool::Image => Icon::Image,
        Tool::Ticker => Icon::Ticker,
        Tool::Clock => Icon::Clock,
    }
}

/// A line on the canvas from `a` to `b` (canvas pixels, `k` window pixels
/// each), for a line layer hovered or selected.
fn line_overlay(a: (f32, f32), b: (f32, f32), k: f32, color: Hsla) -> AnyElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let mut path = gpui::PathBuilder::stroke(px(1.5));
            path.move_to(bounds.origin + gpui::point(px(a.0 * k), px(a.1 * k)));
            path.line_to(bounds.origin + gpui::point(px(b.0 * k), px(b.1 * k)));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// What a row being dragged in a list carries: where it was.
#[derive(Clone)]
pub struct Dragged {
    pub from: usize,
    pub label: SharedString,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().px(px(10.)).py(px(4.)).rounded(px(5.)).bg(Theme::selected()).border_1().border_color(Theme::accent()).text_sm().text_color(Theme::text()).child(self.label.clone())
    }
}

/// A snap guide's color, as design apps draw them.
fn guide_color() -> Hsla {
    rgba(0xff3ea5ff).into()
}

impl Studio {
    pub(super) fn render_design(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let side = self.render_design_side(window, cx);
        let toolbar = self.render_toolbar(cx);
        let canvas = self.render_canvas(window, cx);
        let timeline = self.render_timeline(window, cx);
        let inspector = self.render_inspector(window, cx);
        div().flex_1().min_w_0().flex().child(side).child(div().flex_1().min_w_0().flex().flex_col().child(toolbar).child(canvas).child(timeline)).child(inspector).into_any_element()
    }

    /// A name in a list, or its input while it is renamed.
    fn name_or_input(&self, what: Rename, name: String, on: bool) -> AnyElement {
        match &self.renaming {
            Some((w, state, _)) if *w == what => div().flex_1().min_w_0().child(Input::new(state).xsmall()).into_any_element(),
            _ => div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(if on { Theme::text() } else { Theme::text_muted() }).child(name).into_any_element(),
        }
    }

    fn render_design_side(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity();
        let templates = self
            .project
            .templates
            .iter()
            .map(|t| {
                let id = t.id.clone();
                let on = self.template.as_deref() == Some(t.id.as_str());
                let selector = format!("template {}", t.name);
                let (click_id, menu_id) = (id.clone(), id.clone());
                let me = me.clone();
                list_row(ElementId::Name(format!("template-{}", t.id).into()), on)
                    .debug_selector(move || selector.clone())
                    .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                        this.select_template(&click_id, cx);
                        if e.click_count() == 2 {
                            this.start_rename(Rename::Template(click_id.clone()), window, cx);
                        }
                    }))
                    .child(glyph(Icon::Layers).small().text_color(if on { Theme::accent() } else { Theme::text_placeholder() }))
                    .child(self.name_or_input(Rename::Template(id.clone()), t.name.clone(), on))
                    .context_menu(move |menu: PopupMenu, _, _| {
                        let (a, b, c) = (me.clone(), me.clone(), me.clone());
                        let (ia, ib, ic) = (menu_id.clone(), menu_id.clone(), menu_id.clone());
                        menu.item(PopupMenuItem::new("Rename").icon(glyph(Icon::Rename)).on_click(move |_, window, cx| a.update(cx, |s, cx| s.start_rename(Rename::Template(ia.clone()), window, cx))))
                            .item(PopupMenuItem::new("Duplicate").icon(glyph(Icon::Duplicate)).on_click(move |_, _, cx| {
                                b.update(cx, |s, cx| {
                                    s.select_template(&ib, cx);
                                    s.duplicate_template(cx)
                                })
                            }))
                            .separator()
                            .item(PopupMenuItem::new("Delete").icon(glyph(Icon::Trash)).on_click(move |_, _, cx| {
                                c.update(cx, |s, cx| {
                                    s.select_template(&ic, cx);
                                    s.delete_template(cx)
                                })
                            }))
                    })
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        let me2 = me.clone();
        let new_template = tool_button("template-new", Icon::Plus, "New template").debug_selector(|| "template-new".into()).dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for p in Preset::ALL {
                let m = me2.clone();
                let id = format!("new-{}", p.label());
                menu = menu.item(PopupMenuItem::new(p.label()).on_click(move |_, _, cx| m.update(cx, |s, cx| s.new_template(p, cx))));
                let _ = id;
            }
            let m = me2.clone();
            menu.separator().item(PopupMenuItem::new("From samples…").icon(glyph(Icon::Open)).on_click(move |_, window, cx| m.update(cx, |s, cx| s.open_samples(&OpenSamples, window, cx))))
        });
        let layer_rows = self.layer_rows(cx);
        let has_template = self.template.is_some();
        let me3 = me.clone();
        let add_layer = tool_button("layer-add", Icon::Plus, "Add a layer").debug_selector(|| "layer-add".into()).dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for tool in Tool::LAYERS {
                let m = me3.clone();
                let kind = tool.kind().unwrap_or("text");
                if matches!(tool, Tool::Rectangle | Tool::Image) {
                    menu = menu.separator();
                }
                menu = menu.item(PopupMenuItem::new(tool.label()).icon(glyph(tool_icon(tool))).on_click(move |_, _, cx| m.update(cx, |s, cx| s.add_layer(kind, cx))));
            }
            menu
        });
        let templates_list = div()
            .px(px(6.))
            .pb(px(4.))
            .flex()
            .flex_col()
            .when(self.project.templates.is_empty(), |el| {
                el.child(
                    div().px(px(4.)).py(px(8.)).flex().flex_col().gap(px(8.)).text_sm().text_color(Theme::text_placeholder()).child("No templates yet").child(
                        Button::new("open-samples").label("Start from samples").icon(glyph(Icon::Open)).small().debug_selector(|| "open-samples".into()).on_click(cx.listener(|this, _, window, cx| this.open_samples(&OpenSamples, window, cx))),
                    ),
                )
            })
            .children(templates);
        let templates_h = self.pane(Pane::Templates);
        let templates_area = scroll_down("templates", templates_list, window, cx);
        let layers_area = scroll_down("layers", div().px(px(6.)).pb(px(8.)).flex().flex_col().children(layer_rows), window, cx);
        let panel = div()
            .relative()
            .w(px(self.pane(Pane::Layers)))
            .flex_none()
            .flex()
            .flex_col()
            .bg(Theme::panel_bg())
            .border_r_1()
            .border_color(Theme::border_variant())
            .child(div().px(px(10.)).child(section("Templates", vec![new_template.into_any_element()])));
        let panel = if has_template {
            panel
                .child(div().relative().h(px(templates_h)).flex_none().flex().flex_col().border_b_1().border_color(Theme::border_variant()).child(templates_area).child(splitter(Pane::Templates, cx)))
                .child(div().px(px(10.)).child(section("Layers", vec![add_layer.into_any_element()])))
                .child(layers_area)
        } else {
            panel.child(templates_area)
        };
        panel.child(splitter(Pane::Layers, cx)).into_any_element()
    }

    /// The template's layers, the top one first.
    fn layer_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let me = cx.entity();
        let Some(t) = self.current_template() else { return Vec::new() };
        let layers: Vec<_> = t.layers.iter().cloned().enumerate().collect();
        if layers.is_empty() {
            return vec![div().px(px(4.)).py(px(8.)).text_sm().text_color(Theme::text_placeholder()).child("No layers: draw one with a tool above the canvas").into_any_element()];
        }
        layers
            .into_iter()
            .rev()
            .map(|(i, l)| {
                let on = self.is_selected(i);
                let me = me.clone();
                let (hidden, locked) = (l.hidden, l.locked);
                let group = SharedString::from(format!("layer-row-{i}"));
                let label: SharedString = l.name.clone().into();
                let toggle = |id: String, icon: Icon, tip: &'static str, shown: bool, f: fn(&mut Studio, usize, &mut Context<Studio>)| {
                    Button::new(SharedString::from(id))
                        .icon(glyph(icon))
                        .ghost()
                        .xsmall()
                        .tooltip(tip)
                        .when(!shown, |b| b.invisible())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            f(this, i, cx)
                        }))
                };
                list_row(("layer", i), on)
                    .group(group.clone())
                    .debug_selector(move || format!("layer {i}"))
                    .when(hidden, |el| el.opacity(0.5))
                    .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                        let add = e.modifiers().shift || e.modifiers().secondary();
                        this.select_layer(Some(i), add, cx);
                        if e.click_count() == 2 {
                            this.start_rename(Rename::Layer(i), window, cx);
                        }
                    }))
                    .on_drag(Dragged { from: i, label: label.clone() }, |d, _, _, cx| cx.new(|_| d.clone()))
                    .drag_over::<Dragged>(|s, _, _, _| s.border_t_2().border_color(Theme::accent()))
                    .on_drop(cx.listener(move |this, d: &Dragged, _, cx| this.move_layer_to(d.from, i, cx)))
                    .child(glyph(kind_icon(&l.kind)).small().text_color(if on { Theme::accent() } else { Theme::text_placeholder() }))
                    .child(self.name_or_input(Rename::Layer(i), l.name.clone(), on))
                    .child(div().flex().group_hover(group.clone(), |s| s.visible()).child(toggle(format!("layer-lock-{i}"), if locked { Icon::Locked } else { Icon::Unlocked }, if locked { "Unlock" } else { "Lock" }, locked || on, Studio::toggle_locked)))
                    .child(toggle(format!("layer-eye-{i}"), if hidden { Icon::Hidden } else { Icon::Visible }, if hidden { "Show" } else { "Hide" }, true, Studio::toggle_hidden))
                    .context_menu(move |menu: PopupMenu, _, _| {
                        let item = |label: &'static str, icon: Option<Icon>, f: fn(&mut Studio, &mut Window, &mut Context<Studio>)| {
                            let m = me.clone();
                            let it = PopupMenuItem::new(label).on_click(move |_, window, cx| {
                                m.update(cx, |s, cx| {
                                    if !s.is_selected(i) {
                                        s.select_only(Some(i));
                                    }
                                    f(s, window, cx)
                                })
                            });
                            match icon {
                                Some(icon) => it.icon(glyph(icon)),
                                None => it,
                            }
                        };
                        menu.item(item("Rename", Some(Icon::Rename), |s, w, cx| {
                            if let Some(l) = s.layer {
                                s.start_rename(Rename::Layer(l), w, cx)
                            }
                        }))
                        .item(item("Duplicate", Some(Icon::Duplicate), |s, _, cx| s.duplicate_selected_layers(cx)))
                        .item(item("Delete", Some(Icon::Trash), |s, _, cx| s.delete_selected_layers(cx)))
                        .separator()
                        .item(item("Bring to Front", Some(Icon::BringToFront), |s, _, cx| s.arrange(Arrange::Front, cx)))
                        .item(item("Bring Forward", None, |s, _, cx| s.arrange(Arrange::Forward, cx)))
                        .item(item("Send Backward", None, |s, _, cx| s.arrange(Arrange::Backward, cx)))
                        .item(item("Send to Back", Some(Icon::SendToBack), |s, _, cx| s.arrange(Arrange::Back, cx)))
                        .separator()
                        .item(item(if hidden { "Show" } else { "Hide" }, Some(if hidden { Icon::Visible } else { Icon::Hidden }), |s, _, cx| {
                            if let Some(l) = s.layer {
                                s.toggle_hidden(l, cx)
                            }
                        }))
                        .item(item(if locked { "Unlock" } else { "Lock" }, Some(if locked { Icon::Unlocked } else { Icon::Locked }), |s, _, cx| {
                            if let Some(l) = s.layer {
                                s.toggle_locked(l, cx)
                            }
                        }))
                    })
                    .into_any_element()
            })
            .collect()
    }

    /// The tools above the canvas: what a press does, fields, preview and
    /// zoom.
    fn render_toolbar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tool = |t: Tool, on: bool, cx: &mut Context<Self>| {
            let id = format!("tool-{}", t.label());
            Button::new(SharedString::from(id.clone()))
                .icon(glyph(tool_icon(t)))
                .ghost()
                .small()
                .selected(on)
                .tooltip(t.tip())
                .debug_selector(move || id.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.set_tool(t, cx)))
                .into_any_element()
        };
        // The shapes share a button: the last one picked, the others in
        // its menu.
        let shape = self.shape_tool;
        let me_shapes = cx.entity();
        let shapes = Button::new("tool-shapes").icon(glyph(Icon::ChevronDown)).ghost().xsmall().tooltip("Shapes").debug_selector(|| "tool-shapes".into()).dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for t in Tool::SHAPES {
                let m = me_shapes.clone();
                menu = menu.item(PopupMenuItem::new(t.tip()).icon(glyph(tool_icon(t))).checked(t == shape).on_click(move |_, _, cx| m.update(cx, |s, cx| s.set_tool(t, cx))));
            }
            menu
        });
        let tools = vec![
            tool(Tool::Pointer, self.tool == Tool::Pointer, cx),
            tool(Tool::Text, self.tool == Tool::Text, cx),
            div().flex().items_center().child(tool(shape, self.tool.is_shape(), cx)).child(shapes).into_any_element(),
            tool(Tool::Image, self.tool == Tool::Image, cx),
            tool(Tool::Ticker, self.tool == Tool::Ticker, cx),
            tool(Tool::Clock, self.tool == Tool::Clock, cx),
        ];
        let fields: Vec<String> = self.current_template().map(|t| t.fields.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
        let me = cx.entity();
        let text_layer = matches!(self.current_layer().map(|l| &l.kind), Some(LayerKind::Text { .. })) && self.also.is_empty();
        let insert = Button::new("insert-field").icon(glyph(Icon::Field)).label("Insert field").ghost().small().dropdown_caret(true).disabled(!text_layer).tooltip("Put a field's value in the text").debug_selector(|| "insert-field".into()).dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for f in &fields {
                let (m, name) = (me.clone(), f.clone());
                menu = menu.item(PopupMenuItem::new(f.clone()).icon(glyph(Icon::Field)).on_click(move |_, _, cx| m.update(cx, |s, cx| s.insert_field(&name, cx))));
            }
            if !fields.is_empty() {
                menu = menu.separator();
            }
            let m = me.clone();
            menu.item(PopupMenuItem::new("New field…").icon(glyph(Icon::Plus)).on_click(move |_, window, cx| m.update(cx, |s, cx| s.ask_field_name(window, cx))))
        });
        // Justify the selected text in its box, as presentation apps' toolbars do.
        let aligns: Vec<crate::graphic::Align> = self
            .selected()
            .iter()
            .filter_map(|i| self.current_template().and_then(|t| t.layers.get(*i)))
            .filter_map(|l| crate::ui::app::boxes::sized_style(l).map(|s| s.align))
            .collect();
        let justify = {
            let picked = aligns.first().copied().filter(|a| aligns.iter().all(|b| b == a));
            let (l, c, r) = if cfg!(target_os = "macos") { ("Align text left (⌘L)", "Centre text (⌘E)", "Align text right (⌘R)") } else { ("Align text left (Ctrl+L)", "Centre text (Ctrl+E)", "Align text right (Ctrl+R)") };
            let options = [(crate::graphic::Align::Left, Icon::AlignLeft, l, "text-left"), (crate::graphic::Align::Center, Icon::AlignCenter, c, "text-centre"), (crate::graphic::Align::Right, Icon::AlignRight, r, "text-right")];
            let mut group = ButtonGroup::new("text-align").small().ghost();
            for (a, icon, tip, id) in options {
                group = group.child(Button::new(id).icon(glyph(icon)).tooltip(tip).selected(picked == Some(a)).disabled(aligns.is_empty()).debug_selector(move || id.into()));
            }
            let me = cx.entity();
            group.on_click(move |picked: &Vec<usize>, _, cx| {
                if let Some(a) = picked.first().and_then(|i| options.get(*i)).map(|o| o.0) {
                    me.update(cx, |s, cx| s.set_align(a, cx));
                }
            })
        };
        let zoom_label = match self.zoom {
            None => "Fit".to_string(),
            Some(z) => format!("{}%", (z * 100.0).round()),
        };
        let me = cx.entity();
        let zoom_menu = Button::new("zoom").label(zoom_label).ghost().small().dropdown_caret(true).tooltip("Zoom").dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for (label, z) in [("Fit", None), ("50%", Some(0.5)), ("100%", Some(1.0)), ("200%", Some(2.0))] {
                let m = me.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| m.update(cx, |s, cx| s.set_zoom(z, cx))));
            }
            menu
        });
        let rehearsing = self.rehearsal.is_some();
        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .px(px(8.))
            .bg(Theme::panel_bg())
            .border_b_1()
            .border_color(Theme::border_variant())
            .children(tools)
            .child(div().w(px(1.)).h(px(20.)).mx(px(6.)).bg(Theme::border_variant()))
            .child(insert)
            .child(div().w(px(1.)).h(px(20.)).mx(px(6.)).bg(Theme::border_variant()))
            .child(justify)
            .child(div().flex_1())
            .child(
                Button::new("show-fields")
                    .icon(glyph(Icon::Field))
                    .ghost()
                    .small()
                    .selected(self.show_fields)
                    .tooltip("Mark values that come from fields")
                    .debug_selector(|| "show-fields".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_fields = !this.show_fields;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("preview-animation")
                    .icon(glyph(if rehearsing { Icon::Stop } else { Icon::Play }))
                    .ghost()
                    .small()
                    .selected(rehearsing)
                    .tooltip(if rehearsing { "Stop" } else { "Play the animation" })
                    .debug_selector(|| "preview-animation".into())
                    .on_click(cx.listener(|this, _, window, cx| this.preview_animation(&PreviewAnimation, window, cx))),
            )
            .child(div().w(px(1.)).h(px(20.)).mx(px(6.)).bg(Theme::border_variant()))
            .child(tool_button("zoom-out", Icon::ZoomOut, "Zoom out").on_click(cx.listener(|this, _, _, cx| this.zoom_by(false, cx))))
            .child(zoom_menu)
            .child(tool_button("zoom-in", Icon::ZoomIn, "Zoom in").on_click(cx.listener(|this, _, _, cx| this.zoom_by(true, cx))))
            .into_any_element()
    }

    /// The canvas: the template fully in (or at the moment the timeline's
    /// playhead is at), the selection with its handles,
    /// values from fields marked, and text being edited with its caret.
    fn render_canvas(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (cw, ch) = (self.project.width as f32, self.project.height as f32);
        let room_w = (f32::from(window.viewport_size().width) - self.pane(Pane::Layers) - self.pane(Pane::Inspector) - 64.0).max(160.0);
        let room_h = (f32::from(window.viewport_size().height) - 34.0 - 24.0 - 40.0 - 64.0 - self.timeline_height()).max(90.0);
        let fit = (room_w / cw).min(room_h / ch);
        let k = self.zoom.unwrap_or(fit);
        let (w, h) = (cw * k, ch * k);
        if self.template.is_none() {
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .bg(Theme::editor_bg())
                .child(div().text_sm().text_color(Theme::text_placeholder()).child("Make a template from the + in Templates, or start from samples"))
                .child(Button::new("canvas-samples").label("Samples").icon(glyph(Icon::Open)).on_click(cx.listener(|this, _, window, cx| this.open_samples(&OpenSamples, window, cx))))
                .into_any_element();
        }
        // Where the text being edited is drawn, for its caret.
        if let Some(b) = self.canvas_bounds.get() {
            self.lay_out_editing(b.origin, k);
        }
        let at = |f: crate::graphic::Frame| (px(f.x * k), px(f.y * k), px((f.w * k).max(1.0)), px((f.h * k).max(1.0)));
        let frame_of = |s: &Self, i: usize| s.layer_box(i);
        let mut overlay: Vec<AnyElement> = Vec::new();
        let editing = self.editing.is_some();
        // Values from fields: a soft accent behind them, named on hover.
        if self.show_fields && self.rehearsal.is_none() {
            let mut named: Vec<(usize, String)> = Vec::new();
            for (i, f, name) in &self.marks {
                let (x, y, fw, fh) = at(*f);
                overlay.push(div().absolute().left(x).top(y).w(fw).h(fh).bg(Theme::accent().opacity(0.16)).border_b_1().border_color(Theme::accent().opacity(0.8)).into_any_element());
                let show = self.hover == Some(*i) || self.is_selected(*i);
                if show && !named.contains(&(*i, name.clone())) {
                    named.push((*i, name.clone()));
                    overlay.push(
                        div()
                            .absolute()
                            .left(x)
                            .top(y - px(18.))
                            .h(px(16.))
                            .px(px(5.))
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .rounded(px(3.))
                            .bg(Theme::accent())
                            .text_color(Theme::editor_bg())
                            .text_xs()
                            .child(glyph(Icon::Field).xsmall())
                            .child(name.clone())
                            .into_any_element(),
                    );
                }
            }
        }
        // The layer under the pointer.
        // A line is shown as a line, not a box.
        let ends_of = |s: &Self, i: usize| s.current_template().and_then(|t| t.layers.get(i)).and_then(canvas::line_ends);
        if let Some(i) = self.hover.filter(|i| !self.is_selected(*i) && !editing && self.drag.is_none()) {
            if let Some([a, b]) = ends_of(self, i) {
                overlay.push(line_overlay(a, b, k, Theme::accent().opacity(0.6)));
            } else if let Some(f) = frame_of(self, i) {
                let (x, y, fw, fh) = at(f);
                overlay.push(div().absolute().left(x).top(y).w(fw).h(fh).border_1().border_color(Theme::accent().opacity(0.6)).into_any_element());
            }
        }
        // The selection.
        let sel = self.selected();
        for i in &sel {
            if let Some([a, b]) = ends_of(self, *i) {
                overlay.push(line_overlay(a, b, k, Theme::accent()));
            } else if let Some(f) = frame_of(self, *i) {
                let (x, y, fw, fh) = at(f);
                overlay.push(div().absolute().left(x).top(y).w(fw).h(fh).border_1().border_color(Theme::accent()).into_any_element());
            }
        }
        if sel.len() > 1
            && let Some(b) = canvas::bounds(sel.iter().filter_map(|i| frame_of(self, *i)))
        {
            let (x, y, fw, fh) = at(b);
            overlay.push(div().absolute().left(x - px(2.)).top(y - px(2.)).w(fw + px(4.)).h(fh + px(4.)).border_1().border_color(Theme::accent().opacity(0.7)).into_any_element());
        }
        let locked = self.current_layer().is_some_and(|l| l.locked);
        if sel.len() == 1
            && !editing
            && !locked
            && let Some([a, b]) = ends_of(self, sel[0])
        {
            // A line's two ends.
            for (x, y) in [a, b] {
                let r = canvas::HANDLE / 2.0 + 1.0;
                overlay.push(div().absolute().left(px(x * k - r)).top(px(y * k - r)).size(px(r * 2.0)).rounded_full().bg(gpui::white()).border_1().border_color(Theme::accent()).cursor(CursorStyle::Crosshair).into_any_element());
            }
        } else if sel.len() == 1
            && !editing
            && !locked
            && let Some(f) = frame_of(self, sel[0])
        {
            for hd in Handle::ALL {
                let (fx, fy) = hd.at();
                let (hx, hy) = (px(f.x * k + f.w * k * fx - canvas::HANDLE / 2.0), px(f.y * k + f.h * k * fy - canvas::HANDLE / 2.0));
                overlay.push(div().absolute().left(hx).top(hy).size(px(canvas::HANDLE)).bg(gpui::white()).border_1().border_color(Theme::accent()).rounded(px(1.)).cursor(hd.cursor()).into_any_element());
            }
        }
        // Size and place while dragging.
        if let (Some(d), Some(f)) = (&self.drag, self.layer.and_then(|i| frame_of(self, i))) {
            let label = match d {
                canvas::Drag::Resize { .. } => Some(format!("{} × {}", f.w, f.h)),
                // A line: how long, and at what angle.
                canvas::Drag::LineEnd { .. } => self.layer.and_then(|i| ends_of(self, i)).map(|[a, b]| {
                    let (dx, dy) = (b.0 - a.0, a.1 - b.1);
                    format!("{} px, {}°", (dx * dx + dy * dy).sqrt().round(), dy.atan2(dx).to_degrees().round())
                }),
                canvas::Drag::Move { .. } => Some(format!("{}, {}", f.x, f.y)),
                _ => None,
            };
            if let Some(label) = label {
                let (x, y, fw, fh) = at(f);
                overlay.push(div().absolute().left(x + fw / 2.0 - px(40.)).top(y + fh + px(6.)).w(px(80.)).flex().justify_center().child(div().px(px(6.)).py(px(1.)).rounded(px(3.)).bg(Theme::accent()).text_color(Theme::editor_bg()).text_xs().child(label)).into_any_element());
            }
        }
        // A box being dragged out, or a new layer.
        match &self.drag {
            // A shape being drawn shows itself, drawn on the canvas.
            Some(canvas::Drag::Create { tool, .. }) if tool.is_shape() => {}
            Some(canvas::Drag::Marquee { from, to, .. }) | Some(canvas::Drag::Create { from, to, .. }) => {
                let f = crate::graphic::Frame { x: from.0.min(to.0), y: from.1.min(to.1), w: (to.0 - from.0).abs(), h: (to.1 - from.1).abs() };
                let (x, y, fw, fh) = at(f);
                overlay.push(div().absolute().left(x).top(y).w(fw).h(fh).bg(Theme::accent().opacity(0.1)).border_1().border_color(Theme::accent()).into_any_element());
            }
            _ => {}
        }
        for g in &self.guides {
            overlay.push(if g.vertical { div().absolute().left(px(g.at * k)).top_0().w(px(1.)).h_full().bg(guide_color()) } else { div().absolute().top(px(g.at * k)).left_0().h(px(1.)).w_full().bg(guide_color()) }.into_any_element());
        }
        // Text being edited: its placeholders as tokens, the selection, the
        // caret, and the system's text input.
        if let (Some(e), Some(f)) = (&self.editing, self.layer.and_then(|i| frame_of(self, i)))
            && let Some(l) = e.layout.clone()
        {
            let (fx, fy, fw, fh) = at(f);
            let lh = l.line_height();
            let span = |a: usize, b: usize| -> Vec<(Pixels, Pixels, Pixels)> {
                // Each line's piece of a range: x, y and width.
                let mut out = Vec::new();
                for line in l.geometry.lines.iter().filter(|line| line.start <= b && a <= line.end && !(a == b && a != line.start && a == line.end && false)) {
                    let (s, t) = (a.max(line.start), b.min(line.end));
                    if s > t || (s == t && a != b) {
                        continue;
                    }
                    let p0 = l.position(s, s == line.start && s > 0);
                    let p1 = l.position(t, false);
                    if p1.y == p0.y {
                        out.push((p0.x, p0.y, p1.x - p0.x));
                    }
                }
                out
            };
            for t in placeholders(&e.text) {
                for (x, y, wd) in span(t.start, t.end) {
                    overlay.push(div().absolute().left(fx + x - px(1.)).top(fy + y).w(wd + px(2.)).h(lh).rounded(px(3.)).bg(Theme::accent().opacity(0.25)).border_1().border_color(Theme::accent().opacity(0.7)).into_any_element());
                }
            }
            if !e.selection.is_empty() {
                for (x, y, wd) in span(e.selection.start, e.selection.end) {
                    overlay.push(div().absolute().left(fx + x).top(fy + y).w(wd.max(px(2.))).h(lh).bg(Theme::accent().opacity(0.35)).into_any_element());
                }
            } else if ((self.now() - self.caret_since) * 2.0).floor() as i64 % 2 == 0 {
                let p = l.position(e.cursor(), e.downstream);
                overlay.push(div().absolute().left(fx + p.x).top(fy + p.y).w(px(2.)).h(lh).bg(Theme::accent()).into_any_element());
            }
            // The editing box, and where typing arrives.
            overlay.push(div().absolute().left(fx - px(1.)).top(fy - px(1.)).w(fw + px(2.)).h(fh + px(2.)).border_1().border_color(Theme::accent()).cursor(CursorStyle::IBeam).into_any_element());
            let (me, focus) = (cx.entity(), self.focus.clone());
            overlay.push(
                gpui::canvas(|_, _, _| {}, move |bounds, _, window, cx| window.handle_input(&focus, ElementInputHandler::new(bounds, me.clone()), cx))
                    .absolute()
                    .left(fx)
                    .top(fy)
                    .w(fw)
                    .h(fh)
                    .into_any_element(),
            );
        }
        let cursor = if self.tool != Tool::Pointer { CursorStyle::Crosshair } else { CursorStyle::Arrow };
        let me = cx.entity();
        div()
            .id("canvas-area")
            .flex_1()
            .min_h_0()
            .overflow_scroll()
            .bg(Theme::editor_bg())
            .flex()
            .child(
                div().min_w_full().min_h_full().flex().items_center().justify_center().p(px(32.)).child(
                    div()
                        .id("canvas")
                        .debug_selector(|| "canvas".into())
                        .relative()
                        .flex_none()
                        .w(px(w))
                        .h(px(h))
                        .border_1()
                        .border_color(Theme::border_variant())
                        .cursor(cursor)
                        .child(bounds_probe(self.canvas_bounds.clone()))
                        .child(picture(self.design.clone(), "design-picture"))
                        .children(overlay)
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            window.focus(&this.focus);
                            this.canvas_down(e.position, e.click_count, e.modifiers, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, _, cx| this.canvas_right_down(e.position, cx)))
                        .context_menu(move |menu: PopupMenu, _, cx| {
                            let has = me.read(cx).layer.is_some();
                            let item = |label: &'static str, icon: Option<Icon>, f: fn(&mut Studio, &mut Context<Studio>)| {
                                let m = me.clone();
                                let it = PopupMenuItem::new(label).disabled(!has).on_click(move |_, _, cx| m.update(cx, f));
                                match icon {
                                    Some(i) => it.icon(glyph(i)),
                                    None => it,
                                }
                            };
                            let m = me.clone();
                            menu.item(item("Cut", None, |s, cx| s.copy_layers(true, cx)))
                                .item(item("Copy", Some(Icon::Duplicate), |s, cx| s.copy_layers(false, cx)))
                                .item(PopupMenuItem::new("Paste").on_click(move |_, _, cx| m.update(cx, |s, cx| s.paste_layers(cx))))
                                .item(item("Duplicate", None, |s, cx| s.duplicate_selected_layers(cx)))
                                .item(item("Delete", Some(Icon::Trash), |s, cx| s.delete_selected_layers(cx)))
                                .separator()
                                .item(item("Bring to Front", Some(Icon::BringToFront), |s, cx| s.arrange(Arrange::Front, cx)))
                                .item(item("Bring Forward", None, |s, cx| s.arrange(Arrange::Forward, cx)))
                                .item(item("Send Backward", None, |s, cx| s.arrange(Arrange::Backward, cx)))
                                .item(item("Send to Back", Some(Icon::SendToBack), |s, cx| s.arrange(Arrange::Back, cx)))
                        }),
                ),
            )
            .into_any_element()
    }

    /// Ask for a new field's name, then put it in the text.
    pub(super) fn ask_field_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_component::input::InputState;
        let state = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let me = cx.entity();
        let (s1, s2) = (state.clone(), state.clone());
        state.update(cx, |s, cx| s.focus(window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            let (m, st) = (me.clone(), s2.clone());
            dialog
                .title("New field")
                .w(px(360.))
                .child(div().flex().flex_col().gap(px(8.)).child(div().text_sm().text_color(Theme::text_muted()).child("Each item fills it in.")).child(Input::new(&s1)))
                .confirm()
                .on_ok(move |_, _, cx| {
                    let name = st.read(cx).value().to_string();
                    m.update(cx, |s, cx| s.insert_field(&name, cx));
                    true
                })
        });
    }
}
