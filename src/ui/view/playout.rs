//! Playout: the rundown on the left, the program picture with Take, Out,
//! Next and All out in the middle, the selected item's fields on the
//! right.

use crate::playout::Phase;

use super::*;

impl Studio {
    pub(super) fn render_playout(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        div().flex_1().min_w_0().flex().child(self.render_rundown(cx)).child(self.render_program(window, cx)).child(self.render_item(cx)).into_any_element()
    }

    fn render_rundown(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = self.now();
        let rows = self
            .project
            .rundown
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let on = self.item == Some(i);
                let phase = self.playout.phase(&self.project, item.id, now);
                let cued = self.playout.cued == Some(i);
                let template = self.project.template(&item.template).map_or("Template missing".to_string(), |t| t.name.clone());
                div()
                    .id(("item", i))
                    .debug_selector(move || format!("item {}", i + 1))
                    .h(px(40.))
                    .px(px(8.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(4.))
                    .when(on, |el| el.bg(Theme::selected()))
                    .hover(|s| s.bg(Theme::hover()))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        this.select_item(Some(i), cx);
                        // Double-click takes it.
                        if e.click_count() == 2 {
                            this.take_item(i, cx);
                        }
                    }))
                    .child(mono((i + 1).to_string()).w(px(22.)).flex_none().text_xs().text_color(Theme::text_muted()))
                    .child(div().size(px(8.)).flex_none().rounded_full().bg(match phase {
                        Some(Phase::In | Phase::On) => Theme::error(),
                        Some(Phase::Out) => Theme::warning(),
                        None if cued => Theme::success(),
                        None => gpui::transparent_black(),
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(one_line(div().text_sm().text_color(if on { Theme::text() } else { Theme::text_muted() })).child(item.name.clone()))
                            .child(one_line(div().text_xs().text_color(Theme::text_placeholder())).child(format!("{template}, layer {}", item.layer))),
                    )
            })
            .collect::<Vec<_>>();
        let add = self
            .project
            .templates
            .iter()
            .map(|t| {
                let id = t.id.clone();
                let sel = format!("add-item {}", t.name);
                pill(ElementId::Name(format!("add-item-{}", t.id).into()), t.name.clone(), false).debug_selector(move || sel.clone()).on_click(cx.listener(move |this, _, _, cx| this.add_item(&id, cx)))
            })
            .collect::<Vec<_>>();
        let has = self.item.is_some();
        div()
            .w(px(SIDE + 40.))
            .flex_none()
            .flex()
            .flex_col()
            .bg(Theme::panel_bg())
            .border_r_1()
            .border_color(Theme::border_variant())
            .child(div().px(px(10.)).pt(px(10.)).pb(px(4.)).child(heading("RUNDOWN")))
            .child(
                div()
                    .id("rundown")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(6.))
                    .flex()
                    .flex_col()
                    .when(self.project.rundown.is_empty(), |el| el.child(div().px(px(4.)).py(px(4.)).text_sm().text_color(Theme::text_placeholder()).child("Nothing in the rundown")))
                    .children(rows),
            )
            .child(
                div()
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .border_t_1()
                    .border_color(Theme::border_variant())
                    .child(div().text_xs().text_color(Theme::text_muted()).child("Add"))
                    .child(div().flex().flex_wrap().gap(px(4.)).children(add).when(self.project.templates.is_empty(), |el| el.child(div().text_xs().text_color(Theme::text_placeholder()).child("No templates"))))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(button("item-up", "Up", None, Tone::Plain, has).on_click(cx.listener(|this, _, _, cx| this.move_item(-1, cx))))
                            .child(button("item-down", "Down", None, Tone::Plain, has).on_click(cx.listener(|this, _, _, cx| this.move_item(1, cx))))
                            .child(button("item-duplicate", "Duplicate", None, Tone::Plain, has).on_click(cx.listener(|this, _, _, cx| this.duplicate_item(cx))))
                            .child(div().flex_1())
                            .child(icon_button("item-delete", Icon::Trash, false, cx.listener(|this, _, _, cx| this.delete_item(cx))).debug_selector(|| "item-delete".into())),
                    ),
            )
            .into_any_element()
    }

    fn render_program(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (cw, ch) = (self.project.width as f32, self.project.height as f32);
        let room_w = (f32::from(window.viewport_size().width) - SIDE - 40.0 - INSPECTOR - 48.0).max(160.0);
        let room_h = (f32::from(window.viewport_size().height) - 34.0 - 24.0 - 48.0 - 120.0).max(90.0);
        let k = (room_w / cw).min(room_h / ch);
        let on_air = self.playout.on_air();
        let layers = on_air
            .iter()
            .map(|(layer, id)| {
                let layer = *layer;
                let name = self.project.item(*id).map_or(String::new(), |i| i.name.clone());
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_xs()
                    .child(div().size(px(7.)).rounded_full().bg(Theme::error()))
                    .child(div().text_color(Theme::text_muted()).child(format!("Layer {layer}")))
                    .child(one_line(div().text_color(Theme::text())).child(name))
                    .child(button(("out-layer", layer as usize), "Out", None, Tone::Plain, true).h(px(20.)).on_click(cx.listener(move |this, _, _, cx| this.take_out_layer(layer, cx))))
            })
            .collect::<Vec<_>>();
        let can_take = self.item.is_some();
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .bg(Theme::editor_bg())
            .child(div().id("program").debug_selector(|| "program".into()).w(px(cw * k)).h(px(ch * k)).border_1().border_color(if on_air.is_empty() { Theme::border_variant() } else { Theme::error() }).child(Self::picture(self.program.as_ref().map(|(_, i)| i.clone()), "program-picture")))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button("take", "Take", Some(Icon::Play), Tone::Primary, can_take).debug_selector(|| "take".into()).on_click(cx.listener(|this, _, window, cx| this.take(&Take, window, cx))))
                    .child(button("take-out", "Out", None, Tone::Plain, can_take).debug_selector(|| "take-out".into()).on_click(cx.listener(|this, _, window, cx| this.take_out(&TakeOut, window, cx))))
                    .child(button("next", "Next", Some(Icon::SkipBack), Tone::Plain, !self.project.rundown.is_empty()).debug_selector(|| "next".into()).on_click(cx.listener(|this, _, window, cx| this.next(&Next, window, cx))))
                    .child(button("all-out", "All out", Some(Icon::Stop), Tone::Plain, !on_air.is_empty()).debug_selector(|| "all-out".into()).on_click(cx.listener(|this, _, window, cx| this.all_out(&AllOut, window, cx)))),
            )
            .child(div().w(px((cw * k).min(520.))).flex().flex_col().gap(px(4.)).children(layers))
            .into_any_element()
    }

    fn render_item(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = self.item.and_then(|i| self.project.rundown.get(i));
        let fields = item.and_then(|i| self.project.template(&i.template)).map(|t| t.fields.clone()).unwrap_or_default();
        div()
            .id("item-inspector")
            .w(px(INSPECTOR))
            .flex_none()
            .overflow_y_scroll()
            .bg(Theme::panel_bg())
            .border_l_1()
            .border_color(Theme::border_variant())
            .px(px(12.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .when_some(item, |el, _| {
                el.child(div().pt(px(12.)).pb(px(4.)).child(heading("ITEM")))
                    .child(self.labeled("Name", Field::ItemName, 280., "", cx))
                    .child(div().flex().gap(px(8.)).child(self.labeled("Layer", Field::ItemLayer, 80., "", cx)).child(self.labeled("Out after (seconds)", Field::ItemHold, 140., "Stays", cx)))
                    .child(div().pt(px(12.)).pb(px(4.)).child(heading("FIELDS")))
                    .when(fields.is_empty(), |el| el.child(div().text_sm().text_color(Theme::text_placeholder()).child("No fields")))
                    .children(fields.iter().enumerate().map(|(i, f)| self.labeled(&f.name, Field::ItemField(i), 280., "", cx)))
            })
            .into_any_element()
    }
}
