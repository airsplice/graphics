//! Embedded stroke icons, in the AirSplice apps' one style (a 24-unit
//! square, 2-unit round strokes, white): those airsplice-player,
//! airsplice-lighting and airsplice-display have are drawn as they draw
//! them, and the rest for graphics in the same hand. gpui-component's
//! controls (a dropdown's chevron, a menu's check, a stepper's plus and
//! minus) get the same drawings, served at the paths they ask for.

use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};
use gpui_component::IconNamed;

macro_rules! icons {
    ($($name:ident => $file:literal, $body:literal;)*) => {
        /// An icon, by what it shows.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($name,)*
        }

        impl Icon {
            pub const ALL: &[Icon] = &[$(Icon::$name,)*];

            fn file(self) -> &'static str {
                match self {
                    $(Icon::$name => $file,)*
                }
            }

            fn body(self) -> &'static str {
                match self {
                    $(Icon::$name => $body,)*
                }
            }
        }
    };
}

icons! {
    // As airsplice-player, airsplice-lighting and airsplice-display draw them.
    Play => "play", r##"<path d="M7 4.5v15l12-7.5z" fill="#fff" stroke-linejoin="round"/>"##;
    Next => "skip-forward", r##"<path d="M6 5v14l10-7z" fill="#fff"/><path d="M18 5v14"/>"##;
    Stop => "stop", r##"<rect x="6" y="6" width="12" height="12" rx="1.5" fill="#fff"/>"##;
    OnAir => "record", r##"<circle cx="12" cy="12" r="6.5" fill="#fff"/>"##;
    Plus => "plus", r##"<path d="M12 5v14M5 12h14"/>"##;
    Close => "close", r##"<path d="M6 6l12 12M18 6L6 18"/>"##;
    ChevronDown => "chevron-down", r##"<path d="M6 9l6 6 6-6"/>"##;
    Open => "folder-open", r##"<path d="M3 17.5V6.5A1.5 1.5 0 0 1 4.5 5h4.6l2 2h7.4A1.5 1.5 0 0 1 20 8.5V10"/><path d="M3.3 18.4l2.4-6.7A1.5 1.5 0 0 1 7.1 10.7h13.3a1 1 0 0 1 .95 1.3l-2.1 6a1.5 1.5 0 0 1-1.4 1H4.5a1.2 1.2 0 0 1-1.2-.6z"/>"##;
    Trash => "trash", r##"<path d="M4 7h16M10 7V4.5h4V7M6.5 7l1 13h9l1-13"/>"##;
    Warning => "warning", r##"<path d="M12 3.5L2.5 20h19z"/><path d="M12 10v4.5M12 17.5h.01"/>"##;
    Settings => "settings", r##"<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="6.5"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"##;
    // For graphics, in the same hand. Layers and the tools that draw them.
    Pointer => "pointer", r##"<path d="M6 3.5v15l4-4 3 6 2.5-1.2-3-5.8H18z"/>"##;
    Text => "text", r##"<path d="M5 6.5v-2h14v2M12 4.5v15M9 19.5h6"/>"##;
    Shape => "shape", r##"<rect x="4" y="4" width="16" height="16" rx="2"/>"##;
    Ellipse => "ellipse", r##"<circle cx="12" cy="12" r="8"/>"##;
    Line => "line", r##"<path d="M5 19L19 5"/>"##;
    Polygon => "polygon", r##"<path d="M12 4l8.5 15h-17z"/>"##;
    Star => "star", r##"<path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.8-5.2-2.8-5.2 2.8 1-5.8-4.3-4.1 5.9-.8z"/>"##;
    Parallelogram => "parallelogram", r##"<path d="M8 6h13l-5 12H3z"/>"##;
    AutoWidth => "auto-width", r##"<path d="M3 12h18M6 9l-3 3 3 3M18 9l3 3-3 3"/>"##;
    AutoHeight => "auto-height", r##"<path d="M5 4h14M12 8v12M9 17l3 3 3-3"/>"##;
    FixedSize => "fixed-size", r##"<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M8 9h8M8 12h8M8 15h5"/>"##;
    Image => "image", r##"<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="M21 15.5l-5-5-9 9.5"/>"##;
    // A band with words going left.
    Ticker => "ticker", r##"<rect x="2.5" y="7.5" width="19" height="9" rx="1.5"/><path d="M9 12h8M10.5 9.5L8 12l2.5 2.5"/>"##;
    Clock => "clock", r##"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"##;
    Layers => "layers", r##"<path d="M12 3.5l9 5-9 5-9-5z"/><path d="M3 13l9 5 9-5"/>"##;
    // Text.
    Bold => "bold", r##"<path d="M7 5h6a3.5 3.5 0 0 1 0 7H7zM7 12h7a3.5 3.5 0 0 1 0 7H7z"/>"##;
    Italic => "italic", r##"<path d="M10 5h8M6 19h8M14 5l-4 14"/>"##;
    AlignLeft => "align-left", r##"<path d="M4 6h16M4 10h10M4 14h16M4 18h10"/>"##;
    AlignCenter => "align-center", r##"<path d="M4 6h16M7 10h10M4 14h16M7 18h10"/>"##;
    AlignRight => "align-right", r##"<path d="M4 6h16M10 10h10M4 14h16M10 18h10"/>"##;
    // Where text sits in its box.
    AlignTop => "align-top", r##"<rect x="3.5" y="3.5" width="17" height="17" rx="2"/><path d="M8 8h8M8 11.5h5"/>"##;
    AlignMiddle => "align-middle", r##"<rect x="3.5" y="3.5" width="17" height="17" rx="2"/><path d="M8 10.25h8M8 13.75h5"/>"##;
    AlignBottom => "align-bottom", r##"<rect x="3.5" y="3.5" width="17" height="17" rx="2"/><path d="M8 12.5h8M8 16h5"/>"##;
    // A placeholder: braces.
    Field => "field", r##"<path d="M8 4c-2 0-2.5 1-2.5 2.5v3c0 1.5-.5 2.5-2 2.5 1.5 0 2 1 2 2.5v3C5.5 19 6 20 8 20M16 4c2 0 2.5 1 2.5 2.5v3c0 1.5.5 2.5 2 2.5-1.5 0-2 1-2 2.5v3c0 1.5-.5 2.5-2.5 2.5"/>"##;
    // Lining layers up and stacking them.
    LayerAlignLeft => "layer-align-left", r##"<path d="M4 3v18"/><rect x="7" y="6" width="12" height="4" rx="1"/><rect x="7" y="14" width="7" height="4" rx="1"/>"##;
    LayerAlignCenter => "layer-align-center", r##"<path d="M12 3v18"/><rect x="5" y="6" width="14" height="4" rx="1"/><rect x="8" y="14" width="8" height="4" rx="1"/>"##;
    LayerAlignRight => "layer-align-right", r##"<path d="M20 3v18"/><rect x="5" y="6" width="12" height="4" rx="1"/><rect x="10" y="14" width="7" height="4" rx="1"/>"##;
    LayerAlignTop => "layer-align-top", r##"<path d="M3 4h18"/><rect x="6" y="7" width="4" height="12" rx="1"/><rect x="14" y="7" width="4" height="7" rx="1"/>"##;
    LayerAlignMiddle => "layer-align-middle", r##"<path d="M3 12h18"/><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="8" width="4" height="8" rx="1"/>"##;
    LayerAlignBottom => "layer-align-bottom", r##"<path d="M3 20h18"/><rect x="6" y="5" width="4" height="12" rx="1"/><rect x="14" y="10" width="4" height="7" rx="1"/>"##;
    DistributeAcross => "distribute-across", r##"<path d="M4 3v18M20 3v18"/><rect x="9.5" y="7" width="5" height="10" rx="1"/>"##;
    DistributeDown => "distribute-down", r##"<path d="M3 4h18M3 20h18"/><rect x="7" y="9.5" width="10" height="5" rx="1"/>"##;
    // Two squares: the filled one in front, or behind.
    BringToFront => "bring-to-front", r##"<rect x="10.5" y="10.5" width="10" height="10" rx="1.5"/><rect x="3.5" y="3.5" width="10" height="10" rx="1.5" fill="#fff"/>"##;
    SendToBack => "send-to-back", r##"<rect x="10.5" y="10.5" width="10" height="10" rx="1.5" fill="#fff"/><rect x="3.5" y="3.5" width="10" height="10" rx="1.5"/>"##;
    Visible => "visible", r##"<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>"##;
    Hidden => "hidden", r##"<path d="M2.5 12S6 5.5 12 5.5c2 0 3.7.7 5 1.6M21.5 12s-3.5 6.5-9.5 6.5c-2 0-3.7-.7-5-1.6"/><path d="M4 20L20 4"/>"##;
    Locked => "locked", r##"<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7.5a4 4 0 0 1 8 0V11"/>"##;
    Unlocked => "unlocked", r##"<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7.5a4 4 0 0 1 7.5-2"/>"##;
    // Filling a shape: one color, or one fading out.
    Fill => "fill", r##"<rect x="4" y="4" width="16" height="16" rx="2" fill="#fff"/>"##;
    Gradient => "gradient", r##"<defs><linearGradient id="g"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><rect x="4" y="4" width="16" height="16" rx="2" fill="url(#g)"/>"##;
    // Editing.
    Duplicate => "duplicate", r##"<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5.5A1.5 1.5 0 0 0 14.5 4h-9A1.5 1.5 0 0 0 4 5.5v9A1.5 1.5 0 0 0 5.5 16H8"/>"##;
    Rename => "rename", r##"<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>"##;
    Undo => "undo", r##"<path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"##;
    Redo => "redo", r##"<path d="M15 14l5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>"##;
    ZoomIn => "zoom-in", r##"<circle cx="11" cy="11" r="7"/><path d="M21 21l-4.3-4.3M11 8v6M8 11h6"/>"##;
    ZoomOut => "zoom-out", r##"<circle cx="11" cy="11" r="7"/><path d="M21 21l-4.3-4.3M8 11h6"/>"##;
    // The views.
    Design => "design", r##"<path d="M12 19.5l7-7-3-3-7 7z"/><path d="M18 13l-1.5-7.5L5 3l2.5 11.5L12 19.5"/><circle cx="11" cy="11" r="2"/>"##;
    Rundown => "rundown", r##"<path d="M3 6h12M3 12h12M3 18h7"/><path d="M15 15v6l5-3z" fill="#fff"/>"##;
    Data => "data", r##"<ellipse cx="12" cy="5.5" rx="8" ry="3"/><path d="M4 5.5v13c0 1.7 3.6 3 8 3s8-1.3 8-3v-13M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/>"##;
    // Feed files.
    Table => "table", r##"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9.5h18M3 15h18M9 4v16"/>"##;
    Spreadsheet => "spreadsheet", r##"<path d="M14 3H6.5A1.5 1.5 0 0 0 5 4.5v15A1.5 1.5 0 0 0 6.5 21h11a1.5 1.5 0 0 0 1.5-1.5V8z"/><path d="M14 3v5h5M8.5 12.5h7M8.5 16h7M12 11v7"/>"##;
    Json => "json", r##"<path d="M14 3H6.5A1.5 1.5 0 0 0 5 4.5v15A1.5 1.5 0 0 0 6.5 21h11a1.5 1.5 0 0 0 1.5-1.5V8z"/><path d="M14 3v5h5M10 12c-1 0-1.5.5-1.5 1.25s-.5 1.25-1 1.5c.5.25 1 .5 1 1.25s.5 1.5 1.5 1.5M14 12c1 0 1.5.5 1.5 1.25s.5 1.25 1 1.5c-.5.25-1 .5-1 1.25s-.5 1.5-1.5 1.5"/>"##;
}

/// gpui-component's own controls' icons, by the path each asks for, in
/// the same style.
const CONTROLS: &[(&str, &str)] = &[
    ("icons/check.svg", r##"<path d="M5 12.5l4.5 4.5L19 7"/>"##),
    ("icons/chevron-down.svg", r##"<path d="M6 9l6 6 6-6"/>"##),
    ("icons/chevron-right.svg", r##"<path d="M9 6l6 6-6 6"/>"##),
    ("icons/chevron-left.svg", r##"<path d="M15 6l-6 6 6 6"/>"##),
    ("icons/close.svg", r##"<path d="M6 6l12 12M18 6L6 18"/>"##),
    ("icons/plus.svg", r##"<path d="M12 5v14M5 12h14"/>"##),
    ("icons/minus.svg", r##"<path d="M5 12h14"/>"##),
    ("icons/search.svg", r##"<circle cx="11" cy="11" r="7"/><path d="M21 21l-4.3-4.3"/>"##),
    ("icons/info.svg", r##"<circle cx="12" cy="12" r="9"/><path d="M12 16v-5M12 8h.01"/>"##),
    ("icons/triangle-alert.svg", r##"<path d="M12 3.5L2.5 20h19z"/><path d="M12 10v4.5M12 17.5h.01"/>"##),
    ("icons/circle-check.svg", r##"<circle cx="12" cy="12" r="9"/><path d="M8 12.5l2.5 2.5L16 9.5"/>"##),
    ("icons/circle-x.svg", r##"<circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/>"##),
    ("icons/eye.svg", r##"<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>"##),
    ("icons/external-link.svg", r##"<path d="M14 4h6v6M20 4l-9 9"/><path d="M18 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18.5v-11A1.5 1.5 0 0 1 5.5 6H10"/>"##),
    ("icons/inbox.svg", r##"<path d="M3 13l3-8h12l3 8v5.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"/><path d="M3 13h5l1.5 2.5h5L16 13h5"/>"##),
    ("icons/asterisk.svg", r##"<path d="M12 5v14M6 8.5l12 7M18 8.5l-12 7"/>"##),
    ("icons/case-sensitive.svg", r##"<path d="M3 17l4-10 4 10M4.5 13.5h5"/><circle cx="17" cy="14" r="3"/><path d="M20 11v6"/>"##),
    ("icons/replace.svg", r##"<path d="M4 9a5 5 0 0 1 9-3l1.5 1.5M14.5 3v4.5H10"/><rect x="11" y="13" width="9" height="7" rx="1.5"/>"##),
];

impl IconNamed for Icon {
    fn path(self) -> SharedString {
        format!("icons/airsplice/{}.svg", self.file()).into()
    }
}

fn svg(body: &str) -> Vec<u8> {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
    .into_bytes()
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(icon) = Icon::ALL.iter().find(|i| i.path().as_ref() == path) {
            return Ok(Some(Cow::Owned(svg(icon.body()))));
        }
        Ok(CONTROLS.iter().find(|(p, _)| *p == path).map(|(_, body)| Cow::Owned(svg(body))))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Icon::ALL.iter().map(|i| i.path()).chain(CONTROLS.iter().map(|(p, _)| SharedString::from(*p))).filter(|p| p.starts_with(path)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parses(data: &[u8], what: &str) {
        let tree = usvg::Tree::from_data(data, &usvg::Options::default());
        assert!(tree.is_ok(), "{what}: {:?}", tree.err());
        assert!(tree.unwrap().root().has_children(), "{what} is empty");
    }

    #[test]
    fn every_icon_parses_with_the_renderer_gpui_uses() {
        for &icon in Icon::ALL {
            parses(&Assets.load(&icon.path()).unwrap().expect("icon served"), &format!("{icon:?}"));
        }
        assert!(Assets.load("icons/missing.svg").unwrap().is_none());
    }

    #[test]
    fn the_controls_icons_are_drawn_in_the_same_style() {
        use gpui_component::IconName;
        // Every icon the controls this app uses show.
        let used = [
            IconName::Check,
            IconName::ChevronDown,
            IconName::ChevronRight,
            IconName::ChevronLeft,
            IconName::Close,
            IconName::Plus,
            IconName::Minus,
            IconName::Search,
            IconName::Info,
            IconName::TriangleAlert,
            IconName::CircleCheck,
            IconName::CircleX,
            IconName::Eye,
            IconName::ExternalLink,
            IconName::Inbox,
            IconName::Asterisk,
            IconName::CaseSensitive,
            IconName::Replace,
        ];
        for name in used {
            let path = name.path();
            parses(&Assets.load(&path).unwrap().unwrap_or_else(|| panic!("{path} not served")), &path);
        }
    }

    #[test]
    fn icons_the_other_apps_have_are_drawn_as_they_draw_them() {
        // As in airsplice-player's and airsplice-lighting's icons.rs.
        assert_eq!(Icon::Play.body(), r##"<path d="M7 4.5v15l12-7.5z" fill="#fff" stroke-linejoin="round"/>"##);
        assert_eq!(Icon::Trash.body(), r##"<path d="M4 7h16M10 7V4.5h4V7M6.5 7l1 13h9l1-13"/>"##);
        assert_eq!(Icon::Settings.body(), r##"<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="6.5"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"##);
        // The same wrapper: size, stroke and caps.
        assert_eq!(String::from_utf8(svg("X")).unwrap(), r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">X</svg>"##);
    }
}
