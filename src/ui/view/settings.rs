//! Settings: the canvas size, the outputs and how they are named, full
//! screen windows on other displays, and remote control.

use crate::graphic::SIZES;
use crate::output::Kind;

use super::*;

impl Studio {
    pub(super) fn render_settings(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let row = |label: &str, content: AnyElement| {
            div().flex().items_center().gap(px(12.)).child(div().w(px(110.)).flex_none().text_sm().text_color(Theme::text_muted()).child(label.to_string())).child(div().flex_1().min_w_0().child(content))
        };
        let section = |title: &str| div().pt(px(6.)).child(heading(title.to_string()));
        let size = (self.project.width, self.project.height);
        let sizes = div().flex().gap(px(6.)).children(SIZES.map(|s| {
            pill(gpui::SharedString::from(format!("size-{}", s.0)), format!("{} × {}", s.0, s.1), size == s).on_click(cx.listener(move |this, _, _, cx| this.set_canvas(s, cx)))
        }));
        let outputs = div().flex().gap(px(6.)).children(Kind::available().into_iter().map(|k| {
            let id = format!("output-{}", k.label());
            pill(gpui::SharedString::from(id.clone()), k.label(), self.output_on(k)).debug_selector(move || id.clone()).on_click(cx.listener(move |this, _, _, cx| this.toggle_output(k, cx)))
        }));
        let carries = div()
            .flex()
            .gap(px(6.))
            .child(pill("carry-alpha", "With alpha", !self.settings.split).on_click(cx.listener(|this, _, _, cx| {
                if this.settings.split {
                    this.toggle_split(cx)
                }
            })))
            .child(pill("carry-split", "Fill and key", self.settings.split).debug_selector(|| "carry-split".into()).on_click(cx.listener(|this, _, _, cx| {
                if !this.settings.split {
                    this.toggle_split(cx)
                }
            })));
        let displays = self.displays(window, cx);
        let mut screens = Vec::new();
        for d in &displays {
            let mode = self.screen_mode(&d.uuid);
            let mut picks = Vec::new();
            for (id, label, m) in [("screen-off", "Off", None), ("screen-fill", "Fill", Some(Screen::Fill)), ("screen-key", "Fill and key", Some(Screen::FillAndKey))] {
                let uuid = d.uuid.clone();
                picks.push(pill(gpui::SharedString::from(format!("{id}-{}", d.uuid)), label, mode == m).on_click(cx.listener(move |this, _, _, cx| this.set_screen(&uuid, m, cx))));
            }
            screens.push(row(
                &d.label,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(picks)
                    .child(div().text_xs().text_color(Theme::text_placeholder()).child(if d.here { format!("{}, this window's", d.size) } else { d.size.clone() }))
                    .into_any_element(),
            ));
        }
        let s = &self.settings;
        Some(
            div()
                .id("settings-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(60.))
                .bg(gpui::rgba(0x00000066))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.commit_editing(cx);
                    this.settings_open = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("settings")
                        .debug_selector(|| "settings".into())
                        .w(px(600.))
                        .max_h(window.viewport_size().height - px(90.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .p(px(16.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Theme::border())
                        .bg(Theme::elevated_bg())
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.commit_editing(cx);
                        }))
                        .child(
                            div().flex().items_center().justify_between().child(div().font_weight(FontWeight::SEMIBOLD).child("Settings")).child(icon_button("settings-close", Icon::Close, false, cx.listener(|this, _, _, cx| {
                                this.commit_editing(cx);
                                this.settings_open = false;
                                cx.notify();
                            }))),
                        )
                        .child(section("CANVAS"))
                        .child(row("Size", sizes.into_any_element()))
                        .child(section("OUTPUTS"))
                        .child(row("Send over", outputs.into_any_element()))
                        .child(row("Each carries", carries.into_any_element()))
                        .child(row("Listed as", self.field_el(Field::OutputName, &self.output_name(), cx).into_any_element()))
                        .child(section("DISPLAYS"))
                        .children(screens)
                        .child(section("REMOTE CONTROL"))
                        .child(row(
                            "OSC",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(pill("osc-on", if s.osc { "On" } else { "Off" }, s.osc).debug_selector(|| "osc-on".into()).on_click(cx.listener(|this, _, _, cx| this.toggle_osc(cx))))
                                .child(div().text_xs().text_color(Theme::text_muted()).child("Port"))
                                .child(div().w(px(80.)).child(self.field_el(Field::OscPort, "8100", cx)))
                                .into_any_element(),
                        ))
                        .child(row(
                            "MIDI and MSC",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(pill("midi-on", if s.midi { "On" } else { "Off" }, s.midi).on_click(cx.listener(|this, _, _, cx| this.toggle_midi(cx))))
                                .child(div().text_xs().text_color(Theme::text_muted()).child("Device ID"))
                                .child(div().w(px(60.)).child(self.field_el(Field::MscDevice, "1", cx)))
                                .child(pill("msc-any", if s.msc_any_format { "Any format" } else { "Video only" }, false).on_click(cx.listener(|this, _, _, cx| this.toggle_msc_any(cx))))
                                .into_any_element(),
                        ))
                        .into_any_element(),
                )
                .into_any_element(),
        )
    }
}
