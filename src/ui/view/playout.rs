//! Playout: the rundown on the left, the selected item cued; in the
//! middle, preview (program as it will be once Take puts the cued item on
//! air, or the cued item alone) beside program, with Take, Out, Skip and
//! All out; the cued item's fields on the right.

use gpui_component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::switch::Switch;

use crate::graphic::OnTake;
use crate::playout::Phase;

use super::design::Dragged;
use super::*;

impl Studio {
    pub(super) fn render_playout(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let rundown = self.render_rundown(window, cx);
        let program = self.render_program(window, cx);
        let item = self.render_item(window, cx);
        div().flex_1().min_w_0().flex().child(rundown).child(program).child(item).into_any_element()
    }

    fn render_rundown(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let now = self.now();
        let me = cx.entity();
        let rows = self
            .show
            .project
            .rundown
            .clone()
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let on = self.item == Some(i);
                let phase = self.show.playout.phase(item.id, now);
                let changed = self.can_update(i);
                let cued = on;
                let template = self.show.project.template(&item.template).map_or("Template missing".to_string(), |t| t.name.clone());
                let (state_color, state_tip) = match phase {
                    Some(Phase::In | Phase::On) => (Some(Theme::error()), "On air"),
                    Some(Phase::Out) => (Some(Theme::warning()), "Going out"),
                    None if cued => (Some(Theme::success()), "Next"),
                    None => (None, ""),
                };
                let me = me.clone();
                let name = match &self.renaming {
                    Some((Rename::Item(r), state, _)) if *r == i => div().flex_1().min_w_0().child(Input::new(state).xsmall()).into_any_element(),
                    _ => div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_sm().text_color(if on { Theme::text() } else { Theme::text_muted() }).child(item.name.clone()))
                        .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_xs().text_color(Theme::text_placeholder()).child(match item.on_take {
                            OnTake::Replace => format!("{template} · layer {}", item.layer),
                            OnTake::Clear => format!("{template} · layer {} · clears all", item.layer),
                        }))
                        .into_any_element(),
                };
                div()
                    .id(("item", i))
                    .debug_selector(move || format!("item {}", i + 1))
                    .h(px(44.))
                    .px(px(8.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(5.))
                    .when(on, |el| el.bg(Theme::selected()))
                    .when(!on, |el| el.hover(|s| s.bg(Theme::hover())))
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        this.select_item(Some(i), cx);
                        // Double-click takes it.
                        if e.click_count() == 2 {
                            this.take_item(i, cx);
                        }
                    }))
                    .on_drag(Dragged { from: i, label: item.name.clone().into() }, |d, _, _, cx| cx.new(|_| d.clone()))
                    .drag_over::<Dragged>(|s, _, _, _| s.border_t_2().border_color(Theme::accent()))
                    .on_drop(cx.listener(move |this, d: &Dragged, _, cx| this.move_item_to(d.from, i, cx)))
                    .child(div().w(px(20.)).flex_none().text_xs().text_color(Theme::text_placeholder()).child((i + 1).to_string()))
                    .child(div().size(px(8.)).flex_none().rounded_full().when_some(state_color, |el, c| el.bg(c)).when(state_color.is_none(), |el| el.border_1().border_color(Theme::border())).id(("item-state", i)).when(!state_tip.is_empty(), |el| el.tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(state_tip).build(window, cx))))
                    .child(name)
                    // On air with changes not yet updated.
                    .when(changed, |el| el.child(div().debug_selector(move || format!("item {} changed", i + 1)).flex_none().text_xs().text_color(Theme::warning()).child("Changed")))
                    .context_menu(move |menu: PopupMenu, _, _| {
                        let item = |label: &'static str, icon: Option<Icon>, f: fn(&mut Studio, usize, &mut Window, &mut Context<Studio>)| {
                            let m = me.clone();
                            let it = PopupMenuItem::new(label).on_click(move |_, window, cx| m.update(cx, |s, cx| f(s, i, window, cx)));
                            match icon {
                                Some(icon) => it.icon(glyph(icon)),
                                None => it,
                            }
                        };
                        menu.item(item("Take", Some(Icon::Play), |s, i, _, cx| s.take_item(i, cx)))
                            .item(item("Take out", Some(Icon::Stop), |s, i, _, cx| s.take_out_item(i, cx)))
                            .separator()
                            .item(item("Rename", Some(Icon::Rename), |s, i, w, cx| s.start_rename(Rename::Item(i), w, cx)))
                            .item(item("Duplicate", Some(Icon::Duplicate), |s, i, _, cx| {
                                s.select_item(Some(i), cx);
                                s.duplicate_item(cx)
                            }))
                            .item(item("Delete", Some(Icon::Trash), |s, i, _, cx| {
                                s.select_item(Some(i), cx);
                                s.delete_item(cx)
                            }))
                    })
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        let templates: Vec<(String, String)> = self.show.project.templates.iter().map(|t| (t.id.clone(), t.name.clone())).collect();
        let me = cx.entity();
        let add = tool_button("item-add", Icon::Plus, "Add an item").disabled(templates.is_empty()).debug_selector(|| "item-add".into()).dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for (id, name) in &templates {
                let (m, id) = (me.clone(), id.clone());
                menu = menu.item(PopupMenuItem::new(name.clone()).icon(glyph(Icon::Layers)).on_click(move |_, _, cx| m.update(cx, |s, cx| s.add_item(&id, cx))));
            }
            menu
        });
        let list = div()
            .px(px(6.))
            .pb(px(8.))
            .flex()
            .flex_col()
            .when(self.show.project.rundown.is_empty(), |el| el.child(div().px(px(4.)).py(px(8.)).text_sm().text_color(Theme::text_placeholder()).child("Empty")))
            .children(rows);
        div()
            .relative()
            .w(px(self.pane(Pane::Rundown)))
            .flex_none()
            .flex()
            .flex_col()
            .bg(Theme::panel_bg())
            .border_r_1()
            .border_color(Theme::border_variant())
            .child(div().px(px(10.)).child(section("Rundown", vec![add.into_any_element()])))
            .child(scroll_down("rundown", list, window, cx))
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .border_t_1()
                    .border_color(Theme::border_variant())
                    .child(div().id("auto-advance").debug_selector(|| "auto-advance".into()).child(Switch::new("auto-advance-switch").checked(self.settings.auto_advance).small().label("Advance after take").on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_auto_advance(cx))))),
            )
            .child(splitter(Pane::Rundown, cx))
            .into_any_element()
    }

    fn render_program(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (cw, ch) = (self.show.project.width as f32, self.show.project.height as f32);
        let room_w = (f32::from(window.viewport_size().width) - self.pane(Pane::Rundown) - self.pane(Pane::Item) - 64.0).max(160.0);
        let room_h = (f32::from(window.viewport_size().height) - 34.0 - 24.0 - 64.0 - 140.0).max(90.0);
        // Preview and program side by side, or one above the other when
        // that makes them larger.
        let beside = ((room_w - 16.0) / 2.0 / cw).min((room_h - 24.0) / ch);
        let stacked = (room_w / cw).min(((room_h - 24.0) / 2.0 - 24.0) / ch);
        let (k, side_by_side) = match self.settings.monitors {
            Monitors::SideBySide => (beside, true),
            Monitors::TopAndBottom => (stacked, false),
            Monitors::Automatic if beside >= stacked => (beside, true),
            Monitors::Automatic => (stacked, false),
        };
        let k = k.max(0.02);
        let on_air = self.show.playout.on_air();
        let layers = on_air
            .iter()
            .map(|(layer, id)| {
                let layer = *layer;
                let name = self.show.project.item(*id).map_or(String::new(), |i| i.name.clone());
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .text_sm()
                    .child(glyph(Icon::OnAir).small().text_color(Theme::error()))
                    .child(div().w(px(56.)).text_xs().text_color(Theme::text_muted()).child(format!("Layer {layer}")))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                    .child(Button::new(("out-layer", layer as usize)).label("Out").icon(glyph(Icon::Stop)).xsmall().on_click(cx.listener(move |this, _, _, cx| this.take_out_layer(layer, cx))))
            })
            .collect::<Vec<_>>();
        let can_take = self.item.is_some();
        let live = !on_air.is_empty();
        let selected = self.item.and_then(|i| self.show.project.rundown.get(i)).map(|i| i.name.clone());
        let monitor = |id: &'static str, title: String, dot: Option<gpui::Hsla>, edge: gpui::Hsla, image: Option<std::sync::Arc<gpui::RenderImage>>, extra: Option<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .w(px(cw * k))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(dot.unwrap_or(Theme::text_muted()))
                        .child(div().size(px(8.)).flex_none().rounded_full().bg(dot.unwrap_or(Theme::border())))
                        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(title))
                        .children(extra),
                )
                .child(div().id(id).debug_selector(move || id.into()).w(px(cw * k)).h(px(ch * k)).border_2().border_color(edge).child(picture(image, SharedString::from(format!("{id}-picture")))))
        };
        let preview = monitor(
            "preview",
            match &selected {
                Some(name) => format!("PREVIEW · {name}"),
                None => "PREVIEW".to_string(),
            },
            selected.as_ref().map(|_| Theme::success()),
            if selected.is_some() { Theme::success().opacity(0.7) } else { Theme::border_variant() },
            self.preview_image.clone(),
            Some(
                div()
                    .id("over-program")
                    .debug_selector(|| "over-program".into())
                    .flex_none()
                    .font_weight(FontWeight::NORMAL)
                    .child(Switch::new("over-program-switch").checked(self.settings.preview_over_program).xsmall().label("Over program").tooltip("Show the cued item over what is on air").on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_preview_over_program(cx))))
                    .into_any_element(),
            ),
        );
        let program = monitor("program", if live { "PROGRAM · ON AIR".to_string() } else { "PROGRAM".to_string() }, live.then(Theme::error), if live { Theme::error() } else { Theme::border_variant() }, self.program.as_ref().map(|(_, i)| i.clone()), None);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            // Side by side they sit near the top, the controls under them;
            // one above the other, they fill the height, centred.
            .when(side_by_side, |el| el.justify_start().pt(px(24.)))
            .when(!side_by_side, |el| el.justify_center())
            .gap(px(14.))
            .bg(Theme::editor_bg())
            .child(div().flex().when(!side_by_side, |el| el.flex_col()).gap(px(16.)).child(preview).child(program))
            .child(
                div()
                    .id("playout-controls")
                    .debug_selector(|| "playout-controls".into())
                    .max_w_full()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(8.))
                    .child(Button::new("take").label("Take").icon(glyph(Icon::Play)).primary().disabled(!can_take).tooltip("Take the cued item (Enter or Space)").debug_selector(|| "take".into()).on_click(cx.listener(|this, _, window, cx| this.take(&Take, window, cx))))
                    .child(Button::new("take-out").label("Out").icon(glyph(Icon::Stop)).disabled(!live).tooltip("Take out what was taken last (Shift-Enter)").debug_selector(|| "take-out".into()).on_click(cx.listener(|this, _, window, cx| this.take_out(&TakeOut, window, cx))))
                    .child(Button::new("skip").label("Skip").icon(glyph(Icon::Next)).disabled(self.show.project.rundown.is_empty()).tooltip("Cue the next item without taking it (Down)").debug_selector(|| "skip".into()).on_click(cx.listener(|this, _, window, cx| this.select_down(&SelectDown, window, cx))))
                    .child(Button::new("all-out").label("All out").danger().disabled(!live).tooltip("Take everything out (Cmd-Backspace)").debug_selector(|| "all-out".into()).on_click(cx.listener(|this, _, window, cx| this.all_out(&AllOut, window, cx)))),
            )
            .child(div().w(px((cw * k).clamp(320., 520.))).flex().flex_col().children(layers))
            .into_any_element()
    }

    fn render_item(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let item = self.item.and_then(|i| self.show.project.rundown.get(i)).cloned();
        let fields = item.as_ref().and_then(|i| self.show.project.template(&i.template)).map(|t| t.fields.clone()).unwrap_or_default();
        let mut body: Vec<AnyElement> = Vec::new();
        if item.is_some() {
            body.push(section("Item", Vec::new()).into_any_element());
            body.push(row("Name", self.field(Field::ItemName, "", window, cx)).into_any_element());
            body.push(row("Layer", self.field(Field::ItemLayer, "", window, cx)).into_any_element());
            body.push(row("Out after", self.field(Field::ItemHold, "Stays on", window, cx)).into_any_element());
            body.push(row("On take", self.dropdown(Pick::OnTake, "", window, cx)).into_any_element());
            body.push(section("Fields", Vec::new()).into_any_element());
            if fields.is_empty() {
                body.push(div().text_sm().text_color(Theme::text_placeholder()).child("None").into_any_element());
            }
            for (i, f) in fields.iter().enumerate() {
                body.push(row(&f.name, self.field(Field::ItemField(i), "", window, cx)).into_any_element());
            }
            if !fields.is_empty() {
                let can_update = self.item.is_some_and(|i| self.can_update(i));
                body.push(
                    div()
                        .flex()
                        .justify_end()
                        .child(Button::new("update").label("Update Live").small().when(can_update, |b| b.primary()).disabled(!can_update).tooltip("Put the changed fields on air, in place (Cmd-U)").debug_selector(|| "update".into()).on_click(cx.listener(|this, _, window, cx| this.update_live(&UpdateLive, window, cx))))
                        .into_any_element(),
                );
            }
        }
        let w = self.pane(Pane::Item);
        side_panel("item-inspector", w, false, body, window, cx).child(splitter(Pane::Item, cx)).into_any_element()
    }
}
