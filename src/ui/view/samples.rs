//! The samples chooser: a set and a theme, their graphics drawn small,
//! then open them as a project or add them to this one.

use crate::graphic::samples::Set;
use crate::graphic::theme::THEMES;

use super::*;

/// A preview's width, in window pixels.
const THUMB: f32 = 208.;

fn rgba(c: crate::graphic::Color) -> gpui::Rgba {
    gpui::Rgba { r: c.r as f32 / 255.0, g: c.g as f32 / 255.0, b: c.b as f32 / 255.0, a: c.a as f32 / 255.0 }
}

impl Studio {
    pub(super) fn render_samples(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.samples.as_ref()?;
        let sets = Set::ALL.map(|set| {
            let id = format!("sample-set-{}", set.label());
            Button::new(ElementId::Name(id.clone().into())).label(set.label()).small().selected(s.set == set).debug_selector(move || id.clone()).on_click(cx.listener(move |this, _, _, cx| this.choose_sample(Some(set), None, cx)))
        });
        let themes = THEMES.iter().enumerate().map(|(i, t)| {
            let on = s.theme == i;
            let id = format!("sample-theme-{}", t.name);
            div()
                .id(ElementId::Name(id.clone().into()))
                .debug_selector(move || id.clone())
                .w(px(96.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(4.))
                .rounded(px(6.))
                .border_1()
                .border_color(if on { Theme::accent() } else { Theme::border_variant() })
                .when(on, |el| el.bg(Theme::selected()))
                .hover(|st| st.bg(Theme::hover()))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.choose_sample(None, Some(i), cx)))
                .child(
                    // The backdrop, with the panel, accent and highlight.
                    div()
                        .h(px(44.))
                        .rounded(px(4.))
                        .bg(rgba(t.back_from))
                        .relative()
                        .overflow_hidden()
                        .child(div().absolute().right_0().top_0().w(px(44.)).h_full().bg(rgba(t.back_to)))
                        .child(div().absolute().left(px(6.)).bottom(px(6.)).w(px(48.)).h(px(14.)).rounded(px(2.)).bg(rgba(t.panel)))
                        .child(div().absolute().left(px(6.)).bottom(px(6.)).w(px(4.)).h(px(14.)).bg(rgba(t.accent)))
                        .child(div().absolute().right(px(8.)).top(px(8.)).size(px(10.)).rounded_full().bg(rgba(t.highlight))),
                )
                .child(div().text_xs().text_color(if on { Theme::text() } else { Theme::text_muted() }).child(t.name))
        });
        let ratio = self.show.project.height as f32 / self.show.project.width as f32;
        let previews = s.previews.iter().enumerate().map(|(i, image)| {
            div().w(px(THUMB)).h(px(THUMB * ratio)).flex_none().rounded(px(4.)).overflow_hidden().border_1().border_color(Theme::border_variant()).child(picture(Some(image.clone()), ("sample-preview", i)))
        });
        let close = |this: &mut Self, cx: &mut Context<Self>| this.close_samples(cx);
        Some(
            div()
                .id("samples-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(48.))
                .bg(gpui::rgba(0x00000066))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| close(this, cx)))
                .child(
                    div()
                        .id("samples")
                        .debug_selector(|| "samples".into())
                        .w(px(THUMB * 3.0 + 16.0 * 2.0 + 12.0 * 2.0 + 12.0))
                        .max_h(window.viewport_size().height - px(72.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .p(px(16.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Theme::border())
                        .bg(Theme::elevated_bg())
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div().flex().items_center().justify_between().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Samples")).child(tool_button("samples-close", Icon::Close, "Close").on_click(cx.listener(|this, _, _, cx| this.close_samples(cx)))),
                        )
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(Theme::text_muted()).child("SET"))
                        .child(div().flex().flex_wrap().gap(px(6.)).children(sets))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(Theme::text_muted()).child("THEME"))
                        .child(div().flex().flex_wrap().gap(px(6.)).children(themes))
                        .child(div().flex().flex_wrap().gap(px(12.)).children(previews))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(div().flex_1())
                                .child(Button::new("samples-add").label("Add to This Project").icon(glyph(Icon::Plus)).debug_selector(|| "samples-add".into()).on_click(cx.listener(|this, _, _, cx| this.add_chosen_samples(cx))))
                                .child(Button::new("samples-open").label("Open as New Project").primary().debug_selector(|| "samples-open".into()).on_click(cx.listener(|this, _, window, cx| this.open_chosen_samples(window, cx)))),
                        ),
                )
                .into_any_element(),
        )
    }
}
