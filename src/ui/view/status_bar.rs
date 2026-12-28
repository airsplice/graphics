//! The status bar: the outputs, data feeds and remote control, and the
//! last notice.

use super::*;

impl Studio {
    /// What the status bar says of the outputs, and whether it is a
    /// problem: drawing failing, an output or a display that is not
    /// running (and when it is tried again), or what is on.
    pub(in crate::ui) fn output_status(&self, cx: &gpui::App) -> (String, bool) {
        let outputs: Vec<&str> = crate::output::Kind::available().into_iter().filter(|k| self.output_on(*k)).map(|k| k.label()).collect();
        let problems = self.engine.problems();
        let screen = self.screen_problems.values().next();
        match problems.iter().next() {
            _ if self.engine.fault().is_some() => (format!("Not drawing: {}", self.engine.fault().unwrap_or_default()), true),
            Some((k, e)) => (format!("{}: {e}", k.label()), true),
            None if screen.is_some() => (format!("Display: {}", screen.map(|r| r.text(std::time::Instant::now())).unwrap_or_default()), true),
            None if outputs.is_empty() => ("No outputs".to_string(), false),
            None => (format!("{} as {}{}", outputs.join(", "), self.output_name(cx), if self.settings.split { ", fill and key" } else { "" }), false),
        }
    }

    pub(super) fn render_status_bar(&self, cx: &gpui::App) -> AnyElement {
        let item = |text: String, problem: bool| div().flex_none().text_color(if problem { Theme::error() } else { Theme::text_muted() }).child(text);
        let output = self.output_status(cx);
        let feeds = self.feeds.contents().problems();
        div()
            .h(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(10.))
            .bg(Theme::status_bar_bg())
            .border_t_1()
            .border_color(Theme::border_variant())
            .text_xs()
            .child(item(format!("{} × {}", self.project.width, self.project.height), false))
            .child(item(output.0, output.1))
            .children(feeds.iter().next().map(|(name, e)| item(format!("{name}: {e}"), true)))
            .children(self.remotes.read(cx).status().map(|s| item(s, false)))
            .child(div().flex_1())
            .children(self.notice.as_ref().map(|(text, problem)| one_line(div().text_color(if *problem { Theme::error() } else { Theme::text_muted() })).flex_initial().child(text.clone())))
            .into_any_element()
    }
}
