use gpui::{App, Application, Bounds, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions, point, prelude::*, px, size};

use airsplice_graphics::ui::app::{self, NewProject, OpenProject, OpenSamples, OpenSettings, Quit, Redo, SaveProject, SaveProjectAs, Studio, Undo};
use airsplice_graphics::ui::icons::Assets;
use gpui_component::Root;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    // The project being worked on and this computer's settings are kept
    // here between launches.
    let store = dirs::config_dir().map(|d| d.join("airsplice-graphics"));

    Application::new().with_assets(Assets).run(move |cx: &mut App| {
        airsplice_graphics::ui::theme::install(cx);
        app::bind_keys(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![
            Menu { name: "airsplice-graphics".into(), items: vec![MenuItem::action("Settings…", OpenSettings), MenuItem::separator(), MenuItem::action("Quit", Quit)] },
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
                    title: Some("airsplice-graphics".into()),
                    // macOS draws the traffic lights over our own title bar,
                    // like Zed. Elsewhere the system title bar is kept.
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
