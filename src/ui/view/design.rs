//! Design: the templates and their layers on the left, the canvas in the
//! middle (drag a layer to move it, its corner to resize it), the
//! inspector on the right.

use crate::graphic::LayerKind;
use crate::graphic::presets::Preset;

use super::*;

/// A row of a list, selected or not.
fn row(id: impl Into<ElementId>, on: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .rounded(px(4.))
        .text_sm()
        .when(on, |el| el.bg(Theme::selected()))
        .hover(|s| s.bg(Theme::hover()))
        .cursor_pointer()
}

fn kind_icon(kind: &LayerKind) -> Icon {
    match kind {
        LayerKind::Text { .. } => Icon::Info,
        LayerKind::Shape { .. } => Icon::Grid,
        LayerKind::Image { .. } => Icon::Bulb,
        LayerKind::Ticker { .. } => Icon::Move,
        LayerKind::Clock { .. } => Icon::Play,
    }
}

impl Studio {
    pub(super) fn render_design(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        div().flex_1().min_w_0().flex().child(self.render_design_side(cx)).child(self.render_canvas(window, cx)).child(self.render_inspector(cx)).into_any_element()
    }

    fn render_design_side(&self, cx: &mut Context<Self>) -> AnyElement {
        let templates = self
            .project
            .templates
            .iter()
            .map(|t| {
                let id = t.id.clone();
                let on = self.template.as_deref() == Some(t.id.as_str());
                let selector = format!("template {}", t.name);
                row(ElementId::Name(format!("template-{}", t.id).into()), on)
                    .debug_selector(move || selector.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.select_template(&id, cx)))
                    .child(one_line(div().text_color(if on { Theme::text() } else { Theme::text_muted() })).child(t.name.clone()))
            })
            .collect::<Vec<_>>();
        let presets = Preset::ALL
            .iter()
            .map(|&p| {
                let id = format!("new-{}", p.label());
                pill(ElementId::Name(id.clone().into()), p.label(), false).debug_selector(move || id.clone()).on_click(cx.listener(move |this, _, _, cx| this.new_template(p, cx)))
            })
            .collect::<Vec<_>>();
        let layers = self.current_template().map(|t| {
            t.layers
                .iter()
                .enumerate()
                .rev()
                .map(|(i, l)| {
                    let on = self.layer == Some(i);
                    row(("layer", i), on)
                        .debug_selector(move || format!("layer {i}"))
                        .on_click(cx.listener(move |this, _, _, cx| this.select_layer(Some(i), cx)))
                        .child(icon(kind_icon(&l.kind), px(13.), if on { Theme::accent() } else { Theme::text_placeholder() }))
                        .child(one_line(div().text_color(if on { Theme::text() } else { Theme::text_muted() })).child(l.name.clone()))
                })
                .collect::<Vec<_>>()
        });
        let add = ["text", "shape", "image", "ticker", "clock"]
            .into_iter()
            .map(|k| {
                let label = match k {
                    "text" => "Text",
                    "shape" => "Shape",
                    "image" => "Image",
                    "ticker" => "Ticker",
                    _ => "Clock",
                };
                let id = format!("add-{k}");
                pill(ElementId::Name(id.clone().into()), label, false).debug_selector(move || id.clone()).on_click(cx.listener(move |this, _, _, cx| this.add_layer(k, cx)))
            })
            .collect::<Vec<_>>();
        let has_template = self.template.is_some();
        let has_layer = self.layer.is_some();
        div()
            .w(px(SIDE))
            .flex_none()
            .flex()
            .flex_col()
            .bg(Theme::panel_bg())
            .border_r_1()
            .border_color(Theme::border_variant())
            .child(div().px(px(10.)).pt(px(10.)).pb(px(4.)).child(heading("TEMPLATES")))
            .child(
                div()
                    .id("templates")
                    .max_h(px(220.))
                    .overflow_y_scroll()
                    .px(px(6.))
                    .flex()
                    .flex_col()
                    .when(self.project.templates.is_empty(), |el| el.child(div().px(px(4.)).py(px(4.)).text_sm().text_color(Theme::text_placeholder()).child("No templates")))
                    .children(templates),
            )
            .child(div().px(px(10.)).pt(px(8.)).text_xs().text_color(Theme::text_muted()).child("New"))
            .child(div().px(px(10.)).pt(px(4.)).flex().flex_wrap().gap(px(4.)).children(presets).child(
                pill("presets-samples", "Samples…", false).debug_selector(|| "presets-samples".into()).on_click(cx.listener(|this, _, window, cx| this.open_samples(&OpenSamples, window, cx))),
            ))
            .when(has_template, |el| {
                el.child(
                    div()
                        .px(px(10.))
                        .pt(px(8.))
                        .flex()
                        .gap(px(4.))
                        .child(button("template-duplicate", "Duplicate", None, Tone::Plain, true).on_click(cx.listener(|this, _, _, cx| this.duplicate_template(cx))))
                        .child(button("template-delete", "Delete", None, Tone::Plain, true).debug_selector(|| "template-delete".into()).on_click(cx.listener(|this, _, _, cx| this.delete_template(cx)))),
                )
                .child(div().mt(px(12.)).border_t_1().border_color(Theme::border_variant()))
                .child(div().px(px(10.)).pt(px(10.)).pb(px(4.)).child(heading("LAYERS")))
                .child(div().px(px(10.)).pb(px(6.)).flex().flex_wrap().gap(px(4.)).children(add))
                .child(div().id("layers").flex_1().min_h_0().overflow_y_scroll().px(px(6.)).flex().flex_col().children(layers.unwrap_or_default()))
                .child(
                    div()
                        .p(px(8.))
                        .flex()
                        .gap(px(4.))
                        .border_t_1()
                        .border_color(Theme::border_variant())
                        .child(button("layer-up", "Up", None, Tone::Plain, has_layer).on_click(cx.listener(|this, _, _, cx| this.move_layer(1, cx))))
                        .child(button("layer-down", "Down", None, Tone::Plain, has_layer).on_click(cx.listener(|this, _, _, cx| this.move_layer(-1, cx))))
                        .child(div().flex_1())
                        .child(icon_button("layer-delete", Icon::Trash, false, cx.listener(|this, _, _, cx| this.delete_layer(cx))).debug_selector(|| "layer-delete".into())),
                )
            })
            .into_any_element()
    }

    /// The canvas: the template as it looks fully in, fitted to the space,
    /// with the selected layer outlined.
    fn render_canvas(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (cw, ch) = (self.project.width as f32, self.project.height as f32);
        // The space between the panels, less a margin.
        let room_w = (f32::from(window.viewport_size().width) - SIDE - INSPECTOR - 48.0).max(160.0);
        let room_h = (f32::from(window.viewport_size().height) - 34.0 - 24.0 - 48.0).max(90.0);
        let k = (room_w / cw).min(room_h / ch);
        let (w, h) = (cw * k, ch * k);
        let selected = self.current_layer().map(|l| l.frame);
        let outline = selected.map(|f| {
            div()
                .absolute()
                .left(px(f.x * k))
                .top(px(f.y * k))
                .w(px((f.w * k).max(1.0)))
                .h(px((f.h * k).max(1.0)))
                .border_1()
                .border_color(Theme::accent())
                .child(div().absolute().right(px(-canvas::HANDLE / 2.0)).bottom(px(-canvas::HANDLE / 2.0)).size(px(canvas::HANDLE)).bg(Theme::accent()))
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(Theme::editor_bg())
            .child(match self.template {
                None => div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child(div().text_sm().text_color(Theme::text_placeholder()).child("No template"))
                    .child(button("open-samples", "Samples", None, Tone::Plain, true).debug_selector(|| "open-samples".into()).on_click(cx.listener(|this, _, window, cx| this.open_samples(&OpenSamples, window, cx))))
                    .into_any_element(),
                Some(_) => div()
                    .id("canvas")
                    .debug_selector(|| "canvas".into())
                    .relative()
                    .w(px(w))
                    .h(px(h))
                    .border_1()
                    .border_color(Theme::border_variant())
                    .child(bounds_probe(self.canvas_bounds.clone()))
                    .child(Self::picture(self.design.clone(), "design-picture"))
                    .children(outline)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.canvas_down(e.position, cx);
                    }))
                    .into_any_element(),
            })
            .into_any_element()
    }
}

use crate::ui::app::canvas;
