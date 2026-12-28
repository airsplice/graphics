//! Settings, as a dialog: the canvas size, the outputs and how they are
//! named, full-screen windows on other displays, how playout arranges its
//! monitors, and remote control.

use gpui_component::switch::Switch;

use crate::output::Kind;

use super::*;

impl Studio {
    pub(super) fn render_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let wide = |label: &str, content: AnyElement| {
            div().flex().items_center().gap(px(12.)).min_h(px(32.)).child(div().w(px(130.)).flex_none().text_sm().text_color(Theme::text_muted()).child(label.to_string())).child(div().flex_1().min_w_0().flex().items_center().gap(px(8.)).child(content))
        };
        let heading = |title: &str| div().pt(px(10.)).pb(px(2.)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(Theme::text_muted()).child(title.to_string());
        let canvas = self.dropdown(Pick::Canvas, "", window, cx);
        let outputs = div().flex().gap(px(16.)).children(Kind::available().into_iter().map(|k| {
            let id = format!("output-{}", k.label());
            div().id(SharedString::from(format!("{id}-row"))).debug_selector(move || id.clone()).flex().items_center().gap(px(6.)).child(Switch::new(SharedString::from(format!("switch-{}", k.label()))).checked(self.output_on(k)).small().on_click(cx.listener(move |this, _: &bool, _, cx| this.toggle_output(k, cx)))).child(div().text_sm().child(k.label()))
        }));
        let split = self.settings.split;
        let carries = ButtonGroup::new("carries")
            .small()
            .outline()
            .child(Button::new("carry-alpha").label("With alpha").selected(!split))
            .child(Button::new("carry-split").label("Fill and key").selected(split).debug_selector(|| "carry-split".into()))
            .on_click(cx.listener(move |this, picked: &Vec<usize>, _, cx| {
                if (picked.first() == Some(&1)) != this.settings.split {
                    this.toggle_split(cx)
                }
            }));
        let name = self.output_name(cx);
        let listed = self.field(Field::OutputName, &name, window, cx);
        let mut screens = Vec::new();
        for d in self.displays(window, cx) {
            let mode = self.screen_mode(&d.uuid);
            let modes = [None, Some(Screen::Fill), Some(Screen::FillAndKey)];
            let uuid = d.uuid.clone();
            let group = ButtonGroup::new(SharedString::from(format!("screen-{}", d.uuid)))
                .small()
                .outline()
                .child(Button::new(SharedString::from(format!("screen-off-{}", d.uuid))).label("Off").selected(mode.is_none()))
                .child(Button::new(SharedString::from(format!("screen-fill-{}", d.uuid))).label("Fill").selected(mode == Some(Screen::Fill)))
                .child(Button::new(SharedString::from(format!("screen-key-{}", d.uuid))).label("Fill and key").selected(mode == Some(Screen::FillAndKey)))
                .on_click(cx.listener(move |this, picked: &Vec<usize>, _, cx| {
                    if let Some(m) = picked.first().and_then(|i| modes.get(*i)) {
                        this.set_screen(&uuid, *m, cx);
                    }
                }));
            let size = if d.here { format!("{}, this window's", d.size) } else { d.size.clone() };
            screens.push(wide(&d.label, div().flex().items_center().gap(px(8.)).child(group).child(div().text_xs().text_color(Theme::text_placeholder()).child(size)).into_any_element()));
        }
        let arrangements = [Monitors::Automatic, Monitors::SideBySide, Monitors::TopAndBottom];
        let now = self.settings.monitors;
        let mut monitors = ButtonGroup::new("monitors").small().outline();
        for (m, label) in arrangements.iter().zip(["Automatic", "Side by side", "Top and bottom"]) {
            let id = format!("monitors-{m:?}");
            monitors = monitors.child(Button::new(SharedString::from(id.clone())).label(label).selected(now == *m).debug_selector(move || id.clone()));
        }
        let monitors = monitors.on_click(cx.listener(move |this, picked: &Vec<usize>, _, cx| {
            if let Some(m) = picked.first().and_then(|i| arrangements.get(*i)) {
                this.set_monitors(*m, cx);
            }
        }));
        let (osc, midi, any) = (self.settings.osc, self.settings.midi, self.settings.msc_any_format);
        let osc_port = self.field(Field::OscPort, "8100", window, cx);
        let osc_address = self.field(Field::OscAddress, "Every address", window, cx);
        let device = self.field(Field::MscDevice, "1", window, cx);
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.settings_open = false;
            cx.notify();
        };
        Some(
            div()
                .id("settings-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(60.))
                .bg(gpui::rgba(0x00000080))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                    window.focus(&this.focus);
                    close(this, cx)
                }))
                .child(
                    div()
                        .id("settings")
                        .debug_selector(|| "settings".into())
                        .w(px(620.))
                        .max_h(window.viewport_size().height - px(90.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .p(px(20.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Theme::border())
                        .bg(Theme::elevated_bg())
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(div().flex().items_center().justify_between().pb(px(4.)).child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Settings")).child(tool_button("settings-close", Icon::Close, "Close").on_click(cx.listener(move |this, _, _, cx| close(this, cx)))))
                        .child(heading("CANVAS"))
                        .child(wide("Size", div().w(px(200.)).child(canvas).into_any_element()))
                        .child(heading("OUTPUTS"))
                        .child(wide("Send over", outputs.into_any_element()))
                        .child(wide("Each carries", carries.into_any_element()))
                        .child(wide("Listed as", div().w(px(260.)).child(listed).into_any_element()))
                        .child(heading("DISPLAYS"))
                        .children(screens)
                        .child(heading("PLAYOUT"))
                        .child(wide("Monitors", monitors.into_any_element()))
                        .child(heading("REMOTE CONTROL"))
                        .child(wide(
                            "OSC",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(div().id("osc-switch").debug_selector(|| "osc-on".into()).child(Switch::new("osc-on").checked(osc).small().on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_osc(cx)))))
                                .child(div().text_xs().text_color(Theme::text_muted()).child("Port"))
                                .child(div().w(px(110.)).child(osc_port))
                                .child(div().text_xs().text_color(Theme::text_muted()).child("On"))
                                .child(div().w(px(150.)).child(osc_address))
                                .into_any_element(),
                        ))
                        .child(wide(
                            "MIDI and MSC",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(Switch::new("midi-on").checked(midi).small().on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_midi(cx))))
                                .child(div().text_xs().text_color(Theme::text_muted()).child("Device ID"))
                                .child(div().w(px(90.)).child(device))
                                .child(Switch::new("msc-any").checked(any).small().label("Any format").on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_msc_any(cx))))
                                .into_any_element(),
                        ))
                        .into_any_element(),
                )
                .into_any_element(),
        )
    }
}
