//! A full-screen window on another display showing the graphics: on black
//! (the fill), or the fill on the left half and the key (the alpha as
//! grey) on the right, for a switcher fed from one display output.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyWindowHandle, App, Bounds, Context, DisplayId, Entity, MouseButton, ObjectFit, RenderImage, Subscription, WeakEntity, Window, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, img, rgb};

use super::app::{Screen, Studio};

pub struct ScreenView {
    studio: WeakEntity<Studio>,
    uuid: String,
    main: AnyWindowHandle,
    /// The images last drawn here: each window uploads its own copies, so
    /// this one frees them when the picture changes.
    shown: Vec<Arc<RenderImage>>,
    _observe: Subscription,
}

/// Open the window full screen on `display` (`uuid`, for its mode).
pub fn open(display: DisplayId, uuid: String, studio: Entity<Studio>, main: AnyWindowHandle, cx: &mut App) -> anyhow::Result<WindowHandle<ScreenView>> {
    let options = WindowOptions {
        // macOS: a plain window on the display, then `cover_when_open`.
        // Elsewhere the system's full screen.
        window_bounds: Some(if cfg!(target_os = "macos") {
            WindowBounds::Windowed(cx.find_display(display).map_or_else(|| Bounds::maximized(Some(display), cx), |d| d.bounds()))
        } else {
            WindowBounds::Fullscreen(Bounds::maximized(Some(display), cx))
        }),
        display_id: Some(display),
        titlebar: None,
        // The main window keeps the keyboard.
        focus: false,
        show: true,
        kind: WindowKind::Normal,
        is_movable: false,
        is_minimizable: false,
        app_id: Some("airsplice-graphics".into()),
        ..Default::default()
    };
    cx.open_window(options, |window, cx| {
        // Not in tests: GPUI's test windows have no native window and
        // panic when asked for one.
        #[cfg(not(test))]
        airsplice_ui::screen::cover_when_open(window, cx);
        #[cfg(test)]
        let _ = window;
        cx.new(|cx| ScreenView { studio: studio.downgrade(), uuid, main, shown: Vec::new(), _observe: cx.observe(&studio, |_, _, cx| cx.notify()) })
    })
}

impl Render for ScreenView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (fill, key, mode) = match self.studio.upgrade() {
            Some(s) => {
                let s = s.read(cx);
                (s.program.as_ref().map(|(_, i)| i.clone()), s.program_key.clone(), s.screen_mode(&self.uuid).unwrap_or(Screen::Fill))
            }
            None => (None, None, Screen::Fill),
        };
        let now: Vec<Arc<RenderImage>> = fill.iter().chain(key.iter().filter(|_| mode == Screen::FillAndKey)).cloned().collect();
        for old in std::mem::take(&mut self.shown) {
            if !now.iter().any(|n| Arc::ptr_eq(n, &old)) {
                let _ = window.drop_image(old);
            }
        }
        self.shown = now;
        let main = self.main;
        let half = |image: Option<Arc<RenderImage>>| div().flex_1().h_full().relative().children(image.map(|i| img(i).absolute().inset_0().size_full().object_fit(ObjectFit::Contain)));
        div()
            .id("screen")
            .size_full()
            .flex()
            .bg(rgb(0x000000))
            // Keys go to the controls: a click here hands the keyboard back.
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let _ = main.update(cx, |_, window, _| window.activate_window());
            })
            .child(half(fill))
            .when(mode == Screen::FillAndKey, |el| el.child(half(key)))
    }
}
