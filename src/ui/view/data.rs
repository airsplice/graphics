//! Data: the feeds fields read from, each with its file, and a look at a
//! table feed's cells, numbered as references write them.

use super::*;

/// Columns and rows of a table shown.
const SHOWN: (usize, usize) = (12, 40);

/// A column's letters: 0 is A, 26 is AA.
fn column(mut n: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            return s;
        }
        n = n / 26 - 1;
    }
}

impl Studio {
    pub(super) fn render_data(&self, cx: &mut Context<Self>) -> AnyElement {
        let problems = self.feeds.problems();
        let feeds = self
            .project
            .feeds
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let problem = problems.get(&f.name).cloned();
                let spreadsheet = f.path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["xlsx", "xlsm", "xlsb", "xls", "ods"].contains(&e.to_ascii_lowercase().as_str()));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if problem.is_some() { Theme::error() } else { Theme::border_variant() })
                    .bg(Theme::panel_bg())
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(8.))
                            .child(self.labeled("Name", Field::FeedName(i), 160., "", cx))
                            .when(spreadsheet, |el| el.child(self.labeled("Sheet", Field::FeedSheet(i), 120., "First", cx)))
                            .child(div().flex_1())
                            .child(icon_button(("feed-remove", i), Icon::Trash, false, cx.listener(move |this, _, _, cx| this.remove_feed(i, cx)))),
                    )
                    .child(one_line(div().text_xs().text_color(Theme::text_placeholder())).child(f.path.display().to_string()))
                    .children(problem.map(|p| div().text_xs().text_color(Theme::error()).child(p)))
                    .children(self.feed_table(&f.name))
            })
            .collect::<Vec<_>>();
        div()
            .id("data")
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(heading("DATA FEEDS"))
                    .child(div().flex_1())
                    .child(button("feed-add", "Add file", Some(Icon::Plus), Tone::Primary, true).debug_selector(|| "feed-add".into()).on_click(cx.listener(|this, _, window, cx| this.add_feed(window, cx)))),
            )
            .when(self.project.feeds.is_empty(), |el| el.child(div().text_sm().text_color(Theme::text_placeholder()).child("No feeds")))
            .children(feeds)
            .into_any_element()
    }

    /// A table feed's first cells, with column letters and row numbers.
    fn feed_table(&self, name: &str) -> Option<AnyElement> {
        let rows = self.feeds.table(name)?;
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0).min(SHOWN.0);
        let cell = |text: String, head: bool| {
            one_line(div().w(px(110.)).flex_none().px(px(6.)).py(px(2.)).text_xs().text_color(if head { Theme::text_placeholder() } else { Theme::text() }).border_r_1().border_color(Theme::border_variant())).child(text)
        };
        let header = div().flex().border_b_1().border_color(Theme::border_variant()).child(mono("").w(px(36.)).flex_none()).children((0..cols).map(|c| cell(column(c), true)));
        let body = rows.iter().take(SHOWN.1).enumerate().map(|(r, row)| {
            div()
                .flex()
                .border_b_1()
                .border_color(Theme::border_variant())
                .child(mono((r + 1).to_string()).w(px(36.)).flex_none().px(px(4.)).text_xs().text_color(Theme::text_placeholder()))
                .children((0..cols).map(|c| cell(row.get(c).cloned().unwrap_or_default(), false)))
        });
        Some(div().id(gpui::SharedString::from(format!("table-{name}"))).mt(px(4.)).max_h(px(260.)).overflow_scroll().flex().flex_col().child(header).children(body).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn columns_are_lettered_as_references_write_them() {
        assert_eq!((super::column(0), super::column(25), super::column(26), super::column(27), super::column(701)), ("A".into(), "Z".into(), "AA".into(), "AB".into(), "ZZ".into()));
    }
}
