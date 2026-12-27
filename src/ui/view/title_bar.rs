//! The title bar: the app's name and the project's (and whether it has
//! unsaved changes), the Design, Playout and Data switch, undo and redo, what is
//! on air, settings.

use super::*;

impl Studio {
    pub(super) fn render_title_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let title = format!("{} - Airsplice Graphics", self.doc(cx).name());
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }
        let views = [(View::Design, "Design", Icon::Design), (View::Playout, "Playout", Icon::Rundown), (View::Data, "Data", Icon::Data)];
        let mut switch = ButtonGroup::new("views").small().outline();
        for (v, label, icon) in views {
            let id = format!("tab-{}", label.to_lowercase());
            switch = switch.child(Button::new(SharedString::from(id.clone())).label(label).icon(glyph(icon)).selected(self.view == v).debug_selector(move || id.clone()));
        }
        let switch = switch.on_click(cx.listener(move |this, picked: &Vec<usize>, _, cx| {
            if let Some((v, ..)) = picked.first().and_then(|i| views.get(*i)) {
                this.show_view(*v, cx);
            }
        }));
        // What is on air, at a glance from any view.
        let on_air = self.playout.on_air().len();
        let (can_undo, can_redo) = {
            let h = &self.show.read(cx).history;
            (h.can_undo() || self.editing.is_some(), h.can_redo())
        };
        div()
            .id("title-bar")
            .h(px(38.))
            .flex_none()
            .flex()
            .items_center()
            .bg(Theme::title_bar_bg())
            .border_b_1()
            .border_color(Theme::border_variant())
            .pl(if cfg!(target_os = "macos") { px(80.) } else { px(12.) })
            .pr(px(8.))
            .on_click(|e: &ClickEvent, window, _| {
                if e.click_count() == 2 {
                    window.titlebar_double_click();
                }
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_sm()
                    .min_w_0()
                    .child(div().debug_selector(|| "title-bar-name".into()).text_color(Theme::text()).font_weight(FontWeight::MEDIUM).whitespace_nowrap().flex_none().child("Airsplice Graphics"))
                    .child(gpui_component::Icon::new(gpui_component::IconName::ChevronRight).xsmall().text_color(Theme::text_placeholder()).flex_none())
                    .child(div().debug_selector(|| "project-name".into()).text_color(Theme::text_muted()).overflow_hidden().whitespace_nowrap().child(self.doc(cx).name()))
                    .when(self.doc(cx).dirty, |el| el.child(div().debug_selector(|| "unsaved".into()).text_xs().text_color(Theme::text_placeholder()).child("Edited")))
                    .child(tool_button("tb-undo", Icon::Undo, "Undo").disabled(!can_undo).on_click(cx.listener(|this, _, window, cx| this.undo(&Undo, window, cx))))
                    .child(tool_button("tb-redo", Icon::Redo, "Redo").disabled(!can_redo).on_click(cx.listener(|this, _, window, cx| this.redo(&Redo, window, cx)))),
            )
            .child(switch)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .when(on_air > 0, |el| {
                        el.child(div().flex().items_center().gap(px(6.)).px(px(8.)).h(px(22.)).rounded(px(11.)).bg(Theme::error().opacity(0.15)).text_xs().text_color(Theme::error()).child(glyph(Icon::OnAir).xsmall()).child(format!("On air: {on_air}")))
                    })
                    .child(tool_button("tb-settings", Icon::Settings, "Settings").selected(self.settings_open).on_click(cx.listener(|this, _, _, cx| {
                        this.commit_editing(cx);
                        this.settings_open = !this.settings_open;
                        cx.notify();
                    }))),
            )
            .into_any_element()
    }
}
