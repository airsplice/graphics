//! The dark palette the Airsplice apps share, for this app's own drawing
//! and, by `install`, for gpui-component's controls.

use gpui::{App, px, rgba};

pub use airsplice_ui::theme::{Theme, mono_font};

/// Give gpui-component's controls this palette: dark, with the accent for
/// what is picked and focused.
pub fn install(cx: &mut App) {
    gpui_component::init(cx);
    gpui_component::Theme::change(gpui_component::ThemeMode::Dark, None, cx);
    let t = gpui_component::Theme::global_mut(cx);
    t.font_size = px(16.);
    t.radius = px(4.);
    t.radius_lg = px(6.);
    t.shadow = true;
    // Scroll bars show, so what is below a panel's edge can be seen and
    // reached.
    t.scrollbar_show = gpui_component::scroll::ScrollbarShow::Always;
    let c = &mut t.colors;
    let (bg, panel, raised, border, line) = (Theme::editor_bg(), Theme::panel_bg(), Theme::title_bar_bg(), Theme::border(), Theme::border_variant());
    let (text, muted, accent) = (Theme::text(), Theme::text_muted(), Theme::accent());
    c.background = bg;
    c.foreground = text;
    c.border = border;
    c.input = border;
    c.ring = Theme::border_focused();
    c.caret = accent;
    c.selection = Theme::accent().opacity(0.3);
    c.muted = panel;
    c.muted_foreground = muted;
    c.accent = Theme::hover();
    c.accent_foreground = text;
    c.primary = accent;
    c.primary_hover = accent.opacity(0.9);
    c.primary_active = accent.opacity(0.8);
    c.primary_foreground = bg;
    c.secondary = raised;
    c.secondary_hover = Theme::selected();
    c.secondary_active = Theme::selected();
    c.secondary_foreground = text;
    c.popover = panel;
    c.popover_foreground = text;
    c.list = panel;
    c.list_hover = Theme::hover();
    c.list_active = Theme::selected();
    c.list_active_border = accent;
    c.list_even = panel;
    c.list_head = panel;
    c.danger = Theme::error();
    c.danger_foreground = bg;
    c.success = Theme::success();
    c.warning = Theme::warning();
    c.tab_bar = panel;
    c.tab = panel;
    c.tab_active = bg;
    c.tab_foreground = muted;
    c.tab_active_foreground = text;
    c.tab_bar_segmented = bg;
    c.title_bar = raised;
    c.title_bar_border = line;
    c.sidebar = panel;
    c.sidebar_border = line;
    c.sidebar_foreground = text;
    c.switch = border;
    c.slider_bar = accent;
    c.slider_thumb = text;
    c.scrollbar = Theme::editor_bg().opacity(0.);
    c.scrollbar_thumb = border;
    c.scrollbar_thumb_hover = Theme::text_placeholder();
    c.overlay = rgba(0x00000066).into();
    c.drop_target = accent.opacity(0.15);
    c.drag_border = accent;
    c.window_border = line;
}
