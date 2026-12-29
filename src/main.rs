use gpui::{App, Application, Bounds, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions, point, prelude::*, px, size};

use airsplice_graphics::ui::app::{self, NewProject, OpenProject, OpenSamples, OpenSettings, Quit, Redo, SaveProject, SaveProjectAs, Studio, Undo};
use airsplice_graphics::ui::icons::Assets;
use gpui_component::Root;

/// What people see the app called.
const TITLE: &str = "Airsplice Graphics";

/// The Dock icon when run outside an app bundle, as with `cargo run`; a
/// bundle has its own.
#[cfg(target_os = "macos")]
fn dock_icon() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    const ICON: &[u8] = include_bytes!("../assets/icon.png");
    // SAFETY: AppKit and Foundation calls on the main thread, with the
    // types they take; the image lives as long as the app.
    unsafe {
        let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
        let id: *mut AnyObject = msg_send![bundle, bundleIdentifier];
        if !id.is_null() {
            return;
        }
        let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: ICON.as_ptr().cast::<std::ffi::c_void>(), length: ICON.len()];
        let image: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![image, initWithData: data];
        if image.is_null() {
            return;
        }
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setApplicationIconImage: image];
    }
}

fn main() {
    airsplice_memory::return_large_blocks();
    airsplice_omt::limit_workers();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    // The project being worked on and this computer's settings are kept
    // here between launches.
    let store = airsplice_file::store::config_dir(dirs::config_dir()).map(|d| d.join("airsplice-graphics"));

    Application::new().with_assets(Assets).run(move |cx: &mut App| {
        #[cfg(target_os = "macos")]
        dock_icon();
        airsplice_graphics::ui::theme::install(cx);
        app::bind_keys(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![
            Menu { name: TITLE.into(), items: vec![MenuItem::action("Settings…", OpenSettings), MenuItem::separator(), MenuItem::action("Quit", Quit)] },
            Menu {
                name: "File".into(),
                items: vec![
                    MenuItem::action("New Project", NewProject),
                    MenuItem::action("Open…", OpenProject),
                    MenuItem::action("Samples…", OpenSamples),
                    MenuItem::separator(),
                    MenuItem::action("Save", SaveProject),
                    MenuItem::action("Save As…", SaveProjectAs),
                ],
            },
            Menu {
                name: "Edit".into(),
                items: vec![
                    MenuItem::action("Undo", Undo),
                    MenuItem::action("Redo", Redo),
                    MenuItem::separator(),
                    MenuItem::action("Cut", app::CutText),
                    MenuItem::action("Copy", app::CopyText),
                    MenuItem::action("Paste", app::PasteText),
                    MenuItem::action("Duplicate", app::DuplicateSelected),
                    MenuItem::action("Delete", app::DeleteSelected),
                    MenuItem::action("Select All", app::SelectAll),
                ],
            },
            Menu {
                name: "Format".into(),
                items: vec![
                    MenuItem::action("Align Text Left", app::AlignTextLeft),
                    MenuItem::action("Centre Text", app::AlignTextCenter),
                    MenuItem::action("Align Text Right", app::AlignTextRight),
                ],
            },
            Menu {
                name: "Arrange".into(),
                items: vec![
                    MenuItem::action("Bring to Front", app::BringToFront),
                    MenuItem::action("Bring Forward", app::BringForward),
                    MenuItem::action("Send Backward", app::SendBackward),
                    MenuItem::action("Send to Back", app::SendToBack),
                ],
            },
            Menu {
                name: "View".into(),
                items: vec![
                    MenuItem::action("Design", app::ShowDesign),
                    MenuItem::action("Playout", app::ShowPlayout),
                    MenuItem::action("Data", app::ShowData),
                    MenuItem::separator(),
                    MenuItem::action("Zoom In", app::ZoomIn),
                    MenuItem::action("Zoom Out", app::ZoomOut),
                    MenuItem::action("Zoom to Fit", app::ZoomFit),
                    MenuItem::separator(),
                    MenuItem::action("Play the Animation", app::PreviewAnimation),
                ],
            },
        ]);
        let bounds = Bounds::centered(None, size(px(1440.), px(860.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(TITLE.into()),
                    // macOS draws the traffic lights over our own title bar,
                    // Elsewhere the system title bar is kept.
                    appears_transparent: cfg!(target_os = "macos"),
                    traffic_light_position: Some(point(px(12.), px(11.))),
                }),
                window_min_size: Some(size(px(1100.), px(640.))),
                app_id: Some("airsplice-graphics".into()),
                focus: true,
                ..Default::default()
            },
            |window, cx| {
                let studio = cx.new(|cx| Studio::new(store, airsplice_graphics::output::open, window, cx));
                cx.new(|cx| Root::new(studio, window, cx))
            },
        )
        .expect("failed to open the main window");
        cx.on_window_closed(|cx| {
            // The full-screen windows close with the main one.
            if !cx.windows().iter().any(|w| w.downcast::<Root>().is_some()) {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
