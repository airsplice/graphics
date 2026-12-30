//! The inspector: the selected layer's properties, grouped as design apps
//! group them (layout, text, fill, effects, animation); for several
//! layers, lining them up; with none, the template and its fields.

use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::switch::Switch;

use crate::graphic::{Align, Case, Clock, Form, LayerKind, Motion, Paint, Sizing, TickerItems, VAlign};
use crate::ui::app::{Arrange, LineUp};

use super::*;

impl Studio {
    pub(super) fn render_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let count = self.selected().len();
        let body: Vec<AnyElement> = match (self.current_template().is_some(), self.current_layer().cloned()) {
            (false, _) => Vec::new(),
            (true, _) if count > 1 => self.many_inspector(count, cx),
            (true, None) => self.template_inspector(window, cx),
            (true, Some(layer)) => self.layer_inspector(&layer, window, cx),
        };
        let w = self.pane(Pane::Inspector);
        side_panel("inspector", w, false, body, window, cx).child(splitter(Pane::Inspector, cx)).into_any_element()
    }

    fn template_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let fields = self.current_template().map(|t| t.fields.clone()).unwrap_or_default();
        let mut out = vec![
            section("Template", Vec::new()).into_any_element(),
            row("Name", self.field(Field::TemplateName, "", window, cx)).into_any_element(),
            row("Canvas", self.dropdown(Pick::Canvas, "", window, cx)).into_any_element(),
            section("Fields", Vec::new()).into_any_element(),
        ];
        if fields.is_empty() {
            out.push(div().text_sm().text_color(Theme::text_placeholder()).child("None").into_any_element());
        }
        for (i, f) in fields.iter().enumerate() {
            out.push(row(&f.name, self.field(Field::FieldDefault(i), "", window, cx)).into_any_element());
        }
        out
    }

    /// Several layers: line them up, space them out.
    fn many_inspector(&mut self, count: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![section(&format!("{count} layers"), vec![self.arrange_buttons(cx)]).into_any_element(), row("Align", self.align_row(cx)).into_any_element()]
    }

    fn arrange_buttons(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .child(tool_button("bring-front", Icon::BringToFront, "Bring to front").on_click(cx.listener(|this, _, _, cx| this.arrange(Arrange::Front, cx))))
            .child(tool_button("send-back", Icon::SendToBack, "Send to back").on_click(cx.listener(|this, _, _, cx| this.arrange(Arrange::Back, cx))))
            .child(tool_button("duplicate-layers", Icon::Duplicate, "Duplicate").on_click(cx.listener(|this, _, _, cx| this.duplicate_selected_layers(cx))))
            .child(tool_button("delete-layers", Icon::Trash, "Delete").debug_selector(|| "layer-delete".into()).on_click(cx.listener(|this, _, _, cx| this.delete_selected_layers(cx))))
            .into_any_element()
    }

    /// A paint, set the same way wherever it is (a shape's fill or outline,
    /// text): a section with Solid or Gradient beside `actions`, then its
    /// color, or its gradient's two colors and angle. None for a paint
    /// that is off.
    fn paint_rows(&mut self, title: &str, of: PaintOf, paint: Option<Paint>, mut actions: Vec<AnyElement>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let gradient = matches!(paint, Some(Paint::Gradient { .. }));
        if paint.is_some() {
            let id = match of {
                PaintOf::Fill => "fill",
                PaintOf::Stroke => "stroke-paint",
                PaintOf::Text => "text-paint",
            };
            actions.insert(0, segmented(id, &[((of, false), Icon::Fill, "Solid"), ((of, true), Icon::Gradient, "Gradient")], Some((of, gradient)), cx, Self::set_gradient));
        }
        let mut out = vec![section(title, actions).into_any_element()];
        if paint.is_none() {
            return out;
        }
        if gradient {
            out.push(self.color_row("From", Hue::Paint(of), window, cx).into_any_element());
            out.push(self.color_row("To", Hue::PaintTo(of), window, cx).into_any_element());
            out.push(row("Angle", self.field(Field::Angle(of), "0", window, cx)).into_any_element());
        } else {
            out.push(self.color_row("Color", Hue::Paint(of), window, cx).into_any_element());
        }
        out
    }

    /// Line up on the canvas (one layer) or the selection (several), and
    /// space out three or more. This moves layers; justifying text in its
    /// box is in the toolbar and the Text section.
    fn align_row(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let one = self.selected().len() < 2;
        let many = self.selected().len() > 2;
        let b = |id: &'static str, icon: Icon, tip: &'static str, to: LineUp, cx: &mut Context<Self>| tool_button(id, icon, tip).debug_selector(move || id.into()).on_click(cx.listener(move |this, _, _, cx| this.align_layers(to, cx)));
        let tip = |canvas: &'static str, selection: &'static str| if one { canvas } else { selection };
        div()
            .flex()
            .items_center()
            .child(b("align-left", Icon::LayerAlignLeft, tip("Move to the canvas's left edge", "Align left edges"), LineUp::Left, cx))
            .child(b("align-center", Icon::LayerAlignCenter, tip("Centre across the canvas", "Align centres across"), LineUp::Center, cx))
            .child(b("align-right", Icon::LayerAlignRight, tip("Move to the canvas's right edge", "Align right edges"), LineUp::Right, cx))
            .child(div().w(px(1.)).h(px(16.)).mx(px(2.)).bg(Theme::border_variant()))
            .child(b("align-top", Icon::LayerAlignTop, tip("Move to the canvas's top edge", "Align top edges"), LineUp::Top, cx))
            .child(b("align-middle", Icon::LayerAlignMiddle, tip("Centre down the canvas", "Align centres down"), LineUp::Middle, cx))
            .child(b("align-bottom", Icon::LayerAlignBottom, tip("Move to the canvas's bottom edge", "Align bottom edges"), LineUp::Bottom, cx))
            .child(div().w(px(1.)).h(px(16.)).mx(px(2.)).bg(Theme::border_variant()))
            .child(tool_button("distribute-across", Icon::DistributeAcross, "Space evenly across").disabled(!many).on_click(cx.listener(|this, _, _, cx| this.distribute_layers(true, cx))))
            .child(tool_button("distribute-down", Icon::DistributeDown, "Space evenly down").disabled(!many).on_click(cx.listener(|this, _, _, cx| this.distribute_layers(false, cx))))
    }

    fn layer_inspector(&mut self, layer: &crate::graphic::Layer, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let arrange = self.arrange_buttons(cx);
        let mut out = vec![
            section(match &layer.kind {
                LayerKind::Text { .. } => "Text layer",
                LayerKind::Shape { form, .. } => form.label(),
                LayerKind::Image { .. } => "Image",
                LayerKind::Ticker { .. } => "Ticker",
                LayerKind::Clock { .. } => "Clock",
            }, vec![arrange])
            .into_any_element(),
            row("Name", self.field(Field::LayerName, "", window, cx)).into_any_element(),
            row("Position", div().flex().gap(px(6.)).w_full().child(self.number("X", Field::X, window, cx)).child(self.number("Y", Field::Y, window, cx))).into_any_element(),
            row("Size", div().flex().gap(px(6.)).w_full().child(self.number("W", Field::W, window, cx)).child(self.number("H", Field::H, window, cx))).into_any_element(),
            row("Align", self.align_row(cx)).into_any_element(),
            row("Opacity", self.field(Field::Opacity, "", window, cx)).into_any_element(),
        ];
        match &layer.kind {
            LayerKind::Text { text, style } => {
                let edit = tool_button("edit-text", Icon::Rename, "Edit the text on the canvas (Enter)").debug_selector(|| "edit-text".into()).on_click(cx.listener(|this, _, _, cx| this.edit_text(None, cx)));
                out.push(section("Text", vec![edit.into_any_element()]).into_any_element());
                out.extend(self.type_rows(Some(style.align), style.valign, window, cx));
                out.push(self.sizing_row(style.sizing, cx));
                // The fields this text uses, with what they show by default.
                let names = crate::graphic::text::fields_in(text);
                if !names.is_empty() {
                    out.push(section("Fields", Vec::new()).into_any_element());
                    let defs = self.current_template().map(|t| t.fields.clone()).unwrap_or_default();
                    for name in names {
                        if let Some(i) = defs.iter().position(|d| d.name == name) {
                            out.push(row(&name, self.field(Field::FieldDefault(i), "", window, cx)).into_any_element());
                        }
                    }
                }
                out.extend(self.shadow_rows(style.shadow.is_some(), window, cx));
            }
            LayerKind::Shape { form, fill, stroke, shadow, .. } => {
                let form = *form;
                let forms = [
                    (Form::Rectangle, Icon::Shape, "Rectangle"),
                    (Form::Ellipse, Icon::Ellipse, "Ellipse"),
                    (Form::Line { flip: false }, Icon::Line, "Line"),
                    (Form::Polygon { sides: 3 }, Icon::Polygon, "Polygon"),
                    (Form::Star { points: 5, inner: 0.45 }, Icon::Star, "Star"),
                    (Form::Parallelogram { slant: (layer.frame.h * 0.35).round() }, Icon::Parallelogram, "Parallelogram"),
                ];
                // Picked by what it is, whatever its numbers.
                let picked = forms.iter().map(|f| f.0).find(|f| std::mem::discriminant(f) == std::mem::discriminant(&form));
                out.push(row("Shape", segmented("form", &forms, picked, cx, Self::set_form)).into_any_element());
                match form {
                    Form::Rectangle => out.push(row("Corners", self.field(Field::Radius, "0", window, cx)).into_any_element()),
                    Form::Polygon { .. } => out.push(row("Sides", self.field(Field::Sides, "3", window, cx)).into_any_element()),
                    Form::Star { .. } => {
                        out.push(row("Points", self.field(Field::Sides, "5", window, cx)).into_any_element());
                        out.push(row("Inner", self.field(Field::Inner, "45", window, cx)).into_any_element());
                    }
                    Form::Parallelogram { .. } => out.push(row("Slant", self.field(Field::Slant, "0", window, cx)).into_any_element()),
                    Form::Ellipse | Form::Line { .. } => {}
                }
                if !form.is_line() {
                    out.extend(self.paint_rows("Fill", PaintOf::Fill, Some(*fill), Vec::new(), window, cx));
                }
                // A line is its outline: always on.
                let on = stroke.is_some();
                let mut actions = Vec::new();
                if !form.is_line() {
                    actions.push(div().id("outline-switch").debug_selector(|| "outline-on".into()).child(Switch::new("outline-on").checked(on).small().on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_stroke(cx)))).into_any_element());
                }
                out.extend(self.paint_rows(if form.is_line() { "Line" } else { "Outline" }, PaintOf::Stroke, stroke.map(|s| s.paint), actions, window, cx));
                if on {
                    out.push(row("Width", self.field(Field::StrokeWidth, "", window, cx)).into_any_element());
                } else if form.is_line() {
                    out.push(Button::new("line-stroke").label("Draw the line").small().on_click(cx.listener(|this, _, _, cx| this.toggle_stroke(cx))).into_any_element());
                }
                // A line is only its stroke: it casts none.
                if !form.is_line() {
                    out.extend(self.shadow_rows(shadow.is_some(), window, cx));
                }
            }
            LayerKind::Image { path, .. } => {
                out.push(section("Image", Vec::new()).into_any_element());
                let name = path.file_name().map_or("None".to_string(), |n| n.to_string_lossy().into_owned());
                out.push(
                    row(
                        "File",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .w_full()
                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_sm().child(name))
                            .child(Button::new("choose-image").label("Choose…").small().on_click(cx.listener(|this, _, window, cx| this.choose_image(window, cx)))),
                    )
                    .into_any_element(),
                );
                out.push(row("Fit", self.dropdown(Pick::Fit, "", window, cx)).into_any_element());
            }
            LayerKind::Ticker { items, style, .. } => {
                let feed = matches!(items, TickerItems::Feed(_));
                let source = ButtonGroup::new("ticker-source")
                    .small()
                    .outline()
                    .child(Button::new("ticker-typed").label("Typed").selected(!feed))
                    .child(Button::new("ticker-feed").label("From a feed").selected(feed).disabled(self.project.feeds.is_empty()))
                    .on_click(cx.listener(|this, picked: &Vec<usize>, _, cx| this.set_ticker_from_feed(picked.first() == Some(&1), cx)));
                out.push(section("Ticker", Vec::new()).into_any_element());
                out.push(row("Items", source).into_any_element());
                if feed {
                    out.push(row("Feed", self.dropdown(Pick::TickerFeed, "", window, cx)).into_any_element());
                    out.push(row("Column", self.field(Field::TickerColumn, "A, or a heading", window, cx)).into_any_element());
                } else {
                    out.push(div().flex().flex_col().gap(px(4.)).child(self.field(Field::TickerLines, "One item a line", window, cx)).into_any_element());
                }
                out.push(row("Speed", self.field(Field::TickerSpeed, "", window, cx)).into_any_element());
                out.push(row("Between", self.field(Field::TickerSeparator, "", window, cx)).into_any_element());
                out.push(section("Type", Vec::new()).into_any_element());
                out.extend(self.type_rows(None, style.valign, window, cx));
                out.extend(self.shadow_rows(style.shadow.is_some(), window, cx));
            }
            LayerKind::Clock { clock, style } => {
                let countdown = matches!(clock, Clock::Countdown { .. });
                let kind = match clock {
                    Clock::TimeOfDay { .. } => 0,
                    Clock::Countdown { .. } => 1,
                    Clock::CountUp { .. } => 2,
                };
                out.push(section("Clock", Vec::new()).into_any_element());
                out.push(row("Shows", self.dropdown(Pick::Clock, "", window, cx)).into_any_element());
                let formats: &[(&str, &str)] = if kind == 0 { &[("HH:mm", "13:05"), ("HH:mm:ss", "13:05:09"), ("h:mm a", "1:05 pm")] } else { &[("m:ss", "4:59"), ("mm:ss", "04:59"), ("H:mm:ss", "0:04:59")] };
                let me = cx.entity();
                let presets: Vec<(String, String)> = formats.iter().map(|(f, e)| (f.to_string(), e.to_string())).collect();
                let pick = tool_button("clock-formats", Icon::ChevronDown, "Formats").dropdown_menu(move |menu: PopupMenu, _, _| {
                    let mut menu = menu;
                    for (f, example) in &presets {
                        let (m, f2) = (me.clone(), f.clone());
                        menu = menu.item(PopupMenuItem::new(format!("{f}   {example}")).on_click(move |_, _, cx| {
                            m.update(cx, |s, cx| {
                                if let Err(e) = s.apply_field(Field::ClockFormat, &f2, cx) {
                                    s.set_notice(e, true);
                                }
                            })
                        }));
                    }
                    menu
                });
                out.push(row("Format", div().flex().items_center().gap(px(4.)).w_full().child(self.field(Field::ClockFormat, "HH:mm", window, cx)).child(pick)).into_any_element());
                if countdown {
                    out.push(row("From", self.field(Field::ClockSeconds, "", window, cx)).into_any_element());
                }
                out.push(section("Type", Vec::new()).into_any_element());
                out.extend(self.type_rows(Some(style.align), style.valign, window, cx));
                out.push(self.sizing_row(style.sizing, cx));
                out.extend(self.shadow_rows(style.shadow.is_some(), window, cx));
            }
        }
        out.extend(self.animation_rows(layer, window, cx));
        out
    }

    /// Font, weight and size, bold and italic, alignment, letter spacing,
    /// capitals and color.
    fn type_rows(&mut self, align: Option<Align>, valign: VAlign, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (bold, italic, upper) = self.current_style().map_or((false, false, false), |s| (s.weight >= 600, s.italic, s.case == Case::Upper));
        let case = ButtonGroup::new("case")
            .small()
            .outline()
            .child(Button::new("case-as-typed").label("As typed").selected(!upper).debug_selector(|| "case-as-typed".into()))
            .child(Button::new("case-capitals").label("Capitals").selected(upper).debug_selector(|| "case-capitals".into()))
            .on_click(cx.listener(|this, picked: &Vec<usize>, _, cx| {
                if let Some(i) = picked.first() {
                    this.set_case(if *i == 1 { Case::Upper } else { Case::AsTyped }, cx);
                }
            }));
        let mut tools = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                ButtonGroup::new("style-toggles")
                    .small()
                    .outline()
                    .multiple(true)
                    .child(Button::new("bold").icon(glyph(Icon::Bold)).tooltip("Bold").selected(bold).debug_selector(|| "bold".into()))
                    .child(Button::new("italic").icon(glyph(Icon::Italic)).tooltip("Italic").selected(italic).debug_selector(|| "italic".into()))
                    .on_click(cx.listener(move |this, picked: &Vec<usize>, _, cx| {
                        if picked.contains(&0) != bold {
                            this.toggle_bold(cx);
                        }
                        if picked.contains(&1) != italic {
                            this.toggle_italic(cx);
                        }
                    })),
            );
        if let Some(a) = align {
            tools = tools.child(segmented("align", &[(Align::Left, Icon::AlignLeft, "Left"), (Align::Center, Icon::AlignCenter, "Centre"), (Align::Right, Icon::AlignRight, "Right")], Some(a), cx, Self::set_align));
        }
        tools = tools.child(segmented("valign", &[(VAlign::Top, Icon::AlignTop, "Top"), (VAlign::Middle, Icon::AlignMiddle, "Middle"), (VAlign::Bottom, Icon::AlignBottom, "Bottom")], Some(valign), cx, Self::set_valign));
        vec![
            row("Font", self.dropdown(Pick::Font, "System", window, cx)).into_any_element(),
            row("Style", div().flex().gap(px(6.)).w_full().child(self.dropdown(Pick::Weight, "", window, cx)).child(div().w(px(84.)).flex_none().child(self.field(Field::FontSize, "", window, cx)))).into_any_element(),
            div().pl(px(LABEL + 8.)).py(px(2.)).child(tools).into_any_element(),
            row("Spacing", self.field(Field::Tracking, "0", window, cx)).into_any_element(),
            row("Case", case).into_any_element(),
        ]
        .into_iter()
        .chain(self.current_style().map(|s| s.fill).map(|fill| self.paint_rows("Color", PaintOf::Text, Some(fill), Vec::new(), window, cx)).unwrap_or_default())
        .collect()
    }

    /// How the text's box follows it: as wide as the text, as high as the
    /// text (wrapping to the box's width), or the box as drawn.
    fn sizing_row(&mut self, sizing: Sizing, cx: &mut Context<Self>) -> AnyElement {
        let options = [(Sizing::AutoWidth, Icon::AutoWidth, "Auto width"), (Sizing::AutoHeight, Icon::AutoHeight, "Auto height"), (Sizing::Fixed, Icon::FixedSize, "Fixed size")];
        row("Box", segmented("sizing", &options, Some(sizing), cx, Self::set_sizing)).into_any_element()
    }

    /// A shadow, switched on or off.
    fn shadow_rows(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![section("Shadow", vec![div().id("shadow-switch").debug_selector(|| "shadow-on".into()).child(Switch::new("shadow-on").checked(on).small().on_click(cx.listener(|this, _: &bool, _, cx| this.toggle_shadow(cx)))).into_any_element()]).into_any_element()];
        if on {
            out.push(self.color_row("Color", Hue::Shadow, window, cx).into_any_element());
            out.push(row("Offset", div().flex().gap(px(6.)).w_full().child(self.number("X", Field::ShadowDx, window, cx)).child(self.number("Y", Field::ShadowDy, window, cx))).into_any_element());
            out.push(row("Blur", self.field(Field::ShadowBlur, "", window, cx)).into_any_element());
        }
        out
    }

    /// How the layer comes in and goes out.
    fn animation_rows(&mut self, layer: &crate::graphic::Layer, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rehearsing = self.rehearsal.is_some();
        let play = Button::new("animation-play")
            .icon(glyph(if rehearsing { Icon::Stop } else { Icon::Play }))
            .ghost()
            .small()
            .tooltip(if rehearsing { "Stop" } else { "Play the animation" })
            .on_click(cx.listener(|this, _, window, cx| this.preview_animation(&PreviewAnimation, window, cx)));
        let mut out = vec![section("Animation", vec![play.into_any_element()]).into_any_element()];
        for (way, label, a) in [(Way::In, "In", layer.animate_in), (Way::Out, "Out", layer.animate_out)] {
            out.push(row(label, self.dropdown(Pick::Motion(way), "", window, cx)).into_any_element());
            if a.kind != Motion::Cut {
                out.push(row("Duration", self.field(Field::Duration(way), "", window, cx)).into_any_element());
                out.push(row("Delay", self.field(Field::Delay(way), "", window, cx)).into_any_element());
                out.push(row("Easing", self.dropdown(Pick::Easing(way), "", window, cx)).into_any_element());
            }
            // Between the two, what it does while it is on air.
            if way == Way::In {
                let on = layer.animate_on;
                out.push(row("On air", self.dropdown(Pick::Rhythm, "", window, cx)).into_any_element());
                if !on.is_none() {
                    out.push(row("Amount", self.field(if on.kind.in_pixels() { Field::OnDistance } else { Field::OnAmount }, "", window, cx)).into_any_element());
                    out.push(row("Period", self.field(Field::OnPeriod, "", window, cx)).into_any_element());
                    out.push(row("Delay", self.field(Field::OnDelay, "", window, cx)).into_any_element());
                    out.push(row("Easing", self.dropdown(Pick::OnEasing, "", window, cx)).into_any_element());
                    out.push(row("Repeat", self.dropdown(Pick::Repeat, "", window, cx)).into_any_element());
                }
            }
        }
        out
    }
}
