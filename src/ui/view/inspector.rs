//! The inspector: the template's name and its fields' defaults, or the
//! selected layer's settings and its animations in and out.

use crate::graphic::{Align, Clock, Easing, Fit, LayerKind, Motion, Paint, TickerItems, VAlign};

use super::*;

impl Studio {
    /// A color field with its swatch.
    fn color_el(&self, label: &str, hue: Hue, cx: &mut Context<Self>) -> gpui::Div {
        let swatch = self.color(hue).map(|c| gpui::Rgba { r: c.r as f32 / 255.0, g: c.g as f32 / 255.0, b: c.b as f32 / 255.0, a: c.a as f32 / 255.0 });
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().text_xs().text_color(Theme::text_muted()).child(label.to_string()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().size(px(20.)).flex_none().rounded(px(3.)).border_1().border_color(Theme::border()).children(swatch.map(|c| div().size_full().rounded(px(2.)).bg(c))))
                    .child(div().w(px(110.)).child(self.field_el(Field::Color(hue), "#RRGGBB", cx))),
            )
    }

    /// Choices side by side, one picked.
    fn choices<T: Copy + PartialEq + 'static>(&self, id: &str, options: &[(T, &str)], picked: Option<T>, cx: &mut Context<Self>, on_pick: fn(&mut Self, T, &mut Context<Self>)) -> gpui::Div {
        div().flex().flex_wrap().gap(px(4.)).children(options.iter().map(|&(v, label)| {
            let sel = format!("{id}-{label}");
            pill(ElementId::Name(sel.clone().into()), label.to_string(), picked == Some(v)).debug_selector(move || sel.clone()).on_click(cx.listener(move |this, _, _, cx| on_pick(this, v, cx)))
        }))
    }

    fn section(title: &str) -> gpui::Div {
        div().pt(px(12.)).pb(px(4.)).child(heading(title.to_string()))
    }

    pub(super) fn render_inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let body: Vec<AnyElement> = match (self.current_template(), self.current_layer()) {
            (None, _) => Vec::new(),
            (Some(t), None) => {
                let mut out = vec![Self::section("TEMPLATE").into_any_element(), self.labeled("Name", Field::TemplateName, 280., "", cx).into_any_element(), Self::section("FIELDS").into_any_element()];
                if t.fields.is_empty() {
                    out.push(div().text_sm().text_color(Theme::text_placeholder()).child("No fields").into_any_element());
                }
                for (i, f) in t.fields.iter().enumerate() {
                    out.push(self.labeled(&f.name, Field::FieldDefault(i), 280., "", cx).into_any_element());
                }
                out
            }
            (Some(_), Some(layer)) => self.layer_inspector(layer, cx),
        };
        div()
            .id("inspector")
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
            .children(body)
            .into_any_element()
    }

    fn style_fields(&self, cx: &mut Context<Self>, align: Option<Align>, valign: VAlign) -> Vec<AnyElement> {
        let italic = self.current_layer().and_then(|l| match &l.kind {
            LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => Some(style.italic),
            _ => None,
        });
        let shadow = self.current_layer().is_some_and(|l| match &l.kind {
            LayerKind::Text { style, .. } | LayerKind::Ticker { style, .. } | LayerKind::Clock { style, .. } => style.shadow.is_some(),
            _ => false,
        });
        let mut out = vec![
            self.labeled("Font", Field::Font, 280., "System", cx).into_any_element(),
            div()
                .flex()
                .gap(px(8.))
                .child(self.labeled("Size", Field::FontSize, 80., "", cx))
                .child(self.labeled("Weight", Field::Weight, 80., "400", cx))
                .child(div().pt(px(16.)).child(pill("italic", "Italic", italic == Some(true)).on_click(cx.listener(|this, _, _, cx| this.toggle_italic(cx)))))
                .into_any_element(),
            self.color_el("Color", Hue::Text, cx).into_any_element(),
        ];
        if let Some(a) = align {
            out.push(self.choices("align", &[(Align::Left, "Left"), (Align::Center, "Center"), (Align::Right, "Right")], Some(a), cx, Self::set_align).into_any_element());
        }
        out.push(self.choices("valign", &[(VAlign::Top, "Top"), (VAlign::Middle, "Middle"), (VAlign::Bottom, "Bottom")], Some(valign), cx, Self::set_valign).into_any_element());
        out.push(div().flex().child(pill("shadow", "Shadow", shadow).on_click(cx.listener(|this, _, _, cx| this.toggle_shadow(cx)))).into_any_element());
        if shadow {
            out.push(self.color_el("Shadow color", Hue::Shadow, cx).into_any_element());
            out.push(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(self.labeled("Across", Field::ShadowDx, 72., "", cx))
                    .child(self.labeled("Down", Field::ShadowDy, 72., "", cx))
                    .child(self.labeled("Blur", Field::ShadowBlur, 72., "", cx))
                    .into_any_element(),
            );
        }
        out
    }

    fn animation(&self, way: Way, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let a = self.current_layer().map(|l| if way == Way::In { l.animate_in } else { l.animate_out }).unwrap_or_default();
        let id = if way == Way::In { "in" } else { "out" };
        let motions: Vec<(Motion, &str)> = Motion::ALL.iter().map(|m| (*m, m.label())).collect();
        let pick_motion: fn(&mut Self, Motion, &mut Context<Self>) = if way == Way::In { |s, m, cx| s.set_motion(Way::In, m, cx) } else { |s, m, cx| s.set_motion(Way::Out, m, cx) };
        let pick_easing: fn(&mut Self, Easing, &mut Context<Self>) = if way == Way::In { |s, e, cx| s.set_easing(Way::In, e, cx) } else { |s, e, cx| s.set_easing(Way::Out, e, cx) };
        let mut out = vec![
            Self::section(if way == Way::In { "IN" } else { "OUT" }).into_any_element(),
            self.choices(&format!("{id}-motion"), &motions, Some(a.kind), cx, pick_motion).into_any_element(),
        ];
        if a.kind != Motion::Cut {
            out.push(div().flex().gap(px(8.)).child(self.labeled("Seconds", Field::Duration(way), 80., "", cx)).child(self.labeled("After", Field::Delay(way), 80., "0", cx)).into_any_element());
            out.push(
                self.choices(&format!("{id}-easing"), &[(Easing::EaseOut, "Ease out"), (Easing::EaseIn, "Ease in"), (Easing::EaseInOut, "Ease in and out"), (Easing::Linear, "Linear")], Some(a.easing), cx, pick_easing)
                    .into_any_element(),
            );
        }
        out
    }

    fn layer_inspector(&self, layer: &crate::graphic::Layer, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![
            Self::section("LAYER").into_any_element(),
            self.labeled("Name", Field::LayerName, 280., "", cx).into_any_element(),
            div()
                .flex()
                .gap(px(8.))
                .child(self.labeled("X", Field::X, 60., "", cx))
                .child(self.labeled("Y", Field::Y, 60., "", cx))
                .child(self.labeled("Width", Field::W, 60., "", cx))
                .child(self.labeled("Height", Field::H, 60., "", cx))
                .into_any_element(),
            self.labeled("Opacity %", Field::Opacity, 80., "", cx).into_any_element(),
        ];
        match &layer.kind {
            LayerKind::Text { style, .. } => {
                out.push(Self::section("TEXT").into_any_element());
                out.push(self.labeled("Text", Field::Text, 280., "", cx).into_any_element());
                out.extend(self.style_fields(cx, Some(style.align), style.valign));
            }
            LayerKind::Shape { fill, stroke, .. } => {
                let gradient = matches!(fill, Paint::Gradient { .. });
                out.push(Self::section("SHAPE").into_any_element());
                out.push(self.choices("fill", &[(false, "Color"), (true, "Gradient")], Some(gradient), cx, Self::set_gradient).into_any_element());
                if gradient {
                    out.push(self.color_el("From", Hue::GradientFrom, cx).into_any_element());
                    out.push(self.color_el("To", Hue::GradientTo, cx).into_any_element());
                    out.push(self.labeled("Angle", Field::Angle, 80., "0", cx).into_any_element());
                } else {
                    out.push(self.color_el("Color", Hue::Fill, cx).into_any_element());
                }
                out.push(self.labeled("Corner radius", Field::Radius, 80., "0", cx).into_any_element());
                out.push(div().flex().child(pill("stroke", "Outline", stroke.is_some()).on_click(cx.listener(|this, _, _, cx| this.toggle_stroke(cx)))).into_any_element());
                if stroke.is_some() {
                    out.push(div().flex().gap(px(8.)).items_end().child(self.color_el("Outline color", Hue::Stroke, cx)).child(self.labeled("Width", Field::StrokeWidth, 60., "", cx)).into_any_element());
                }
            }
            LayerKind::Image { fit, .. } => {
                out.push(Self::section("IMAGE").into_any_element());
                out.push(self.labeled("File", Field::ImagePath, 280., "PNG, JPEG, WebP or GIF", cx).into_any_element());
                out.push(div().flex().child(button("choose-image", "Choose", None, Tone::Plain, true).on_click(cx.listener(|this, _, window, cx| this.choose_image(window, cx)))).into_any_element());
                out.push(self.choices("fit", &[(Fit::Contain, "Fit"), (Fit::Cover, "Fill"), (Fit::Stretch, "Stretch")], Some(*fit), cx, Self::set_fit).into_any_element());
            }
            LayerKind::Ticker { items, style, .. } => {
                let feed = matches!(items, TickerItems::Feed(_));
                out.push(Self::section("TICKER").into_any_element());
                out.push(self.choices("ticker-items", &[(false, "Typed"), (true, "From a feed")], Some(feed), cx, Self::set_ticker_from_feed).into_any_element());
                out.push(if feed {
                    self.labeled("Feed and column", Field::TickerFeed, 280., "Headlines:A", cx).into_any_element()
                } else {
                    self.labeled("Items", Field::TickerLines, 280., "", cx).into_any_element()
                });
                out.push(div().flex().gap(px(8.)).child(self.labeled("Speed", Field::TickerSpeed, 80., "", cx)).child(self.labeled("Between items", Field::TickerSeparator, 120., "", cx)).into_any_element());
                out.extend(self.style_fields(cx, None, style.valign));
            }
            LayerKind::Clock { clock, style } => {
                let kind = match clock {
                    Clock::TimeOfDay { .. } => 0,
                    Clock::Countdown { .. } => 1,
                    Clock::CountUp { .. } => 2,
                };
                out.push(Self::section("CLOCK").into_any_element());
                out.push(self.choices("clock", &[(0, "Time of day"), (1, "Countdown"), (2, "Count up")], Some(kind), cx, Self::set_clock).into_any_element());
                out.push(div().flex().gap(px(8.)).child(self.labeled("Format", Field::ClockFormat, 120., "HH:mm", cx)).when(kind == 1, |el| el.child(self.labeled("From seconds", Field::ClockSeconds, 100., "", cx))).into_any_element());
                out.extend(self.style_fields(cx, Some(style.align), style.valign));
            }
        }
        out.extend(self.animation(Way::In, cx));
        out.extend(self.animation(Way::Out, cx));
        out
    }
}
