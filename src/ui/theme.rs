//! Zed's default "One Dark" palette, for this app's own drawing and, by
//! `install`, for gpui-component's controls.

use gpui::{App, Hsla, px, rgb, rgba};

pub struct Theme;

#[allow(dead_code)]
impl Theme {
    pub fn editor_bg() -> Hsla {
        rgb(0x282c33).into()
    }
    pub fn panel_bg() -> Hsla {
        rgb(0x2f343e).into()
    }
    pub fn title_bar_bg() -> Hsla {
        rgb(0x3b414d).into()
    }
    pub fn status_bar_bg() -> Hsla {
        rgb(0x3b414d).into()
    }
    pub fn tab_bar_bg() -> Hsla {
        rgb(0x2f343e).into()
    }
    pub fn tab_active_bg() -> Hsla {
        rgb(0x282c33).into()
    }
    pub fn elevated_bg() -> Hsla {
        rgb(0x2f343e).into()
    }
    pub fn border() -> Hsla {
        rgb(0x464b57).into()
    }
    pub fn border_variant() -> Hsla {
        rgb(0x363c46).into()
    }
    pub fn border_focused() -> Hsla {
        rgb(0x47679e).into()
    }
    pub fn text() -> Hsla {
        rgb(0xdce0e5).into()
    }
    pub fn text_muted() -> Hsla {
        rgb(0xa9afbc).into()
    }
    pub fn text_placeholder() -> Hsla {
        rgb(0x878a98).into()
    }
    pub fn accent() -> Hsla {
        rgb(0x74ade8).into()
    }
    pub fn hover() -> Hsla {
        rgb(0x363c46).into()
    }
    pub fn selected() -> Hsla {
        rgb(0x454a56).into()
    }
    pub fn track() -> Hsla {
        rgb(0x464b57).into()
    }
    pub fn error() -> Hsla {
        rgb(0xd07277).into()
    }
    pub fn success() -> Hsla {
        rgb(0xa1c181).into()
    }
    pub fn warning() -> Hsla {
        rgb(0xdec184).into()
    }
    pub fn shadow() -> Hsla {
        rgba(0x0000004d).into()
    }
}

/// Monospace face for timecodes, per platform.
pub fn mono_font() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "windows") {
        "Consolas"
    } else {
        "DejaVu Sans Mono"
    }
}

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
