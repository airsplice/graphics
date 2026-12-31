//! The window driven on GPUI's test platform: clicks and keys, as a user
//! makes them.

use std::sync::Mutex;
use std::time::Duration;

use gpui::{Modifiers, VisualTestContext};

use super::*;
use crate::graphic::LayerKind;
use crate::output::{Kind, Sink};

fn studio(cx: &mut gpui::TestAppContext, opener: Opener) -> (gpui::Entity<Studio>, &mut VisualTestContext) {
    studio_keeping(cx, None, opener)
}

/// A window that keeps its working project and settings in `store`.
fn studio_keeping(cx: &mut gpui::TestAppContext, store: Option<PathBuf>, opener: Opener) -> (gpui::Entity<Studio>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::ui::theme::install(cx);
        bind_keys(cx);
    });
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let put = slot.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let studio = cx.new(|cx| {
            // Its clock stands where the test sets it.
            Studio::new(store, opener, window, cx)
        });
        *put.borrow_mut() = Some(studio.clone());
        gpui_component::Root::new(studio, window, cx)
    });
    let view = slot.borrow_mut().take().expect("the studio");
    // A test window's first frame takes no clicks.
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    (view, cx)
}

fn click(cx: &mut VisualTestContext, selector: &str) {
    let selector: &'static str = Box::leak(selector.to_string().into_boxed_str());
    cx.run_until_parked();
    let at = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not on screen")).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn no_outputs(_: Kind, _: &str) -> anyhow::Result<Box<dyn Sink>> {
    anyhow::bail!("no outputs in this test")
}

fn set_time(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, t: f64) {
    view.update(cx, |s, _| s.clock.set(t));
    view.update_in(cx, |s, window, cx| s.tick(window, cx));
}

/// `set_time`, then ticks until the render thread has drawn every picture
/// the window asked it for and the window shows them.
fn settle(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, t: f64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    set_time(view, cx, t);
    while !view.read_with(cx, |s, _| s.pictures_shown()) {
        assert!(std::time::Instant::now() < deadline, "the window's pictures were never drawn");
        std::thread::sleep(Duration::from_millis(2));
        set_time(view, cx, t);
    }
}

/// A press and release at `at`: `clicks` in a row.
fn press(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, clicks: usize, modifiers: Modifiers) {
    cx.simulate_mouse_move(at, None, modifiers);
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: at, modifiers, click_count: clicks, first_mouse: false });
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: at, modifiers, click_count: clicks });
    cx.run_until_parked();
}

/// A drag from `from` to `to` with the left button.
fn drag(cx: &mut VisualTestContext, from: gpui::Point<gpui::Pixels>, to: gpui::Point<gpui::Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_move(from, None, modifiers);
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: from, modifiers, click_count: 1, first_mouse: false });
    let mid = gpui::point((from.x + to.x) / 2., (from.y + to.y) / 2.);
    cx.simulate_mouse_move(mid, Some(gpui::MouseButton::Left), modifiers);
    cx.simulate_mouse_move(to, Some(gpui::MouseButton::Left), modifiers);
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: to, modifiers, click_count: 1 });
    cx.run_until_parked();
}

/// A renderer of the tests' own, to look at a scene's pixels.
fn renderer() -> std::sync::MutexGuard<'static, crate::render::Renderer> {
    static R: std::sync::OnceLock<Mutex<crate::render::Renderer>> = std::sync::OnceLock::new();
    R.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// A key with Command on a Mac, Control elsewhere.
fn secondary(key: &str) -> String {
    format!("{}-{key}", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" })
}

/// A point on the canvas in the window, from canvas pixels.
fn on_canvas(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, x: f32, y: f32) -> gpui::Point<gpui::Pixels> {
    let canvas = cx.debug_bounds("canvas").expect("the canvas");
    let k = view.read_with(cx, |s, _| s.project.width as f32 / f32::from(canvas.size.width));
    gpui::point(canvas.origin.x + gpui::px(x / k), canvas.origin.y + gpui::px(y / k))
}

fn frame_of(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, i: usize) -> crate::graphic::Frame {
    view.read_with(cx, |s, _| s.current_template().unwrap().layers[i].frame)
}

fn text_of(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, i: usize) -> String {
    view.read_with(cx, |s, _| match &s.current_template().unwrap().layers[i].kind {
        LayerKind::Text { text, .. } => text.clone(),
        _ => String::new(),
    })
}

/// Click into a panel's input and type over what it holds.
fn type_into(cx: &mut VisualTestContext, selector: &str, text: &str) {
    click(cx, selector);
    cx.simulate_keystrokes(&secondary("a"));
    cx.simulate_input(text);
}

#[gpui::test]
fn text_is_edited_on_the_canvas_with_fields_as_tokens(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    set_time(&view, cx, 0.1);
    // A double-click on the name puts the caret in it, where it was.
    let f = frame_of(&view, cx, 2);
    let at = on_canvas(&view, cx, f.x + 60.0, f.y + f.h / 2.0);
    press(cx, at, 1, Modifiers::none());
    press(cx, at, 2, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| (s.layer, s.editing.as_ref().map(|e| e.text.clone()))), (Some(2), Some("{Name}".into())));
    // Typed over: what is typed shows on the canvas as written.
    cx.simulate_keystrokes(&secondary("a"));
    cx.simulate_input("Hi ");
    view.update(cx, |s, cx| s.insert_field("First", cx));
    cx.simulate_input("!");
    assert_eq!(view.read_with(cx, |s, _| s.editing.as_ref().map(|e| e.text.clone())), Some("Hi {First}!".into()));
    let drawn = view.read_with(cx, |s, _| {
        let p = s.design_project();
        match &p.template(s.template.as_deref().unwrap()).unwrap().layers[2].kind {
            LayerKind::Text { text, .. } => text.clone(),
            _ => String::new(),
        }
    });
    assert_eq!(drawn, "Hi {{First}}!", "drawn as written, braces and all");
    // The placeholder is one step for the caret, and one for Backspace.
    cx.simulate_keystrokes("left left");
    assert_eq!(view.read_with(cx, |s, _| s.editing.as_ref().map(|e| e.split().0.to_string())), Some("Hi ".into()));
    cx.simulate_keystrokes("right backspace");
    assert_eq!(view.read_with(cx, |s, _| s.editing.as_ref().map(|e| e.text.clone())), Some("Hi !".into()));
    cx.simulate_keystrokes(&secondary("z"));
    // Enter starts a line; Escape is done, and the text is kept.
    cx.simulate_keystrokes("end enter");
    cx.simulate_input("Two");
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |s, _| s.editing.is_none()));
    assert_eq!(text_of(&view, cx, 2), "Hi {First}!\nTwo");
    let fields: Vec<String> = view.read_with(cx, |s, _| s.current_template().unwrap().fields.iter().map(|f| f.name.clone()).collect());
    assert_eq!(fields, ["First", "Title"], "the template's fields follow");
    // One step to undo all of it.
    cx.simulate_keystrokes(&secondary("z"));
    assert_eq!(text_of(&view, cx, 2), "{Name}");
}

#[gpui::test]
fn values_from_fields_are_marked_on_the_canvas(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    set_time(&view, cx, 0.1);
    let marks: Vec<String> = view.read_with(cx, |s, _| s.marks.iter().map(|(_, _, n)| n.clone()).collect());
    assert!(marks.contains(&"Name".to_string()) && marks.contains(&"Title".to_string()), "{marks:?}");
    let (i, f, _) = view.read_with(cx, |s, _| s.marks[0].clone());
    let layer = frame_of(&view, cx, i);
    assert!(f.x >= layer.x - 1.0 && f.x + f.w <= layer.x + layer.w + 1.0 && f.w > 0.0, "inside its layer: {f:?} in {layer:?}");
    click(cx, "show-fields");
    assert!(!view.read_with(cx, |s, _| s.show_fields));
}

#[gpui::test]
fn layers_are_drawn_moved_resized_snapped_and_arranged(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    // Drawn out with the shape tool.
    cx.simulate_keystrokes("r");
    assert_eq!(view.read_with(cx, |s, _| s.tool), Tool::Rectangle);
    let (a, b) = (on_canvas(&view, cx, 200.0, 200.0), on_canvas(&view, cx, 600.0, 400.0));
    drag(cx, a, b, Modifiers::none());
    let f = frame_of(&view, cx, 0);
    assert!((f.x - 200.0).abs() <= 4.0 && (f.w - 400.0).abs() <= 6.0 && (f.h - 200.0).abs() <= 6.0, "{f:?}");
    assert_eq!(view.read_with(cx, |s, _| (s.tool, s.layer)), (Tool::Pointer, Some(0)), "back to the pointer, the new layer selected");
    // Its right handle widens it.
    let handle = on_canvas(&view, cx, f.x + f.w, f.y + f.h / 2.0);
    drag(cx, handle, handle + gpui::point(gpui::px(20.), gpui::px(30.)), Modifiers::none());
    let g = frame_of(&view, cx, 0);
    assert!(g.w > f.w + 10.0 && g.h == f.h && g.x == f.x, "only across: {f:?} to {g:?}");
    // Dragged close to the canvas's middle, its centre snaps there.
    let (cw, ch) = view.read_with(cx, |s, _| (s.project.width as f32, s.project.height as f32));
    let grab = on_canvas(&view, cx, g.x + g.w / 2.0, g.y + g.h / 2.0);
    let near = on_canvas(&view, cx, cw / 2.0 + 3.0, ch / 2.0 - 2.0);
    cx.simulate_mouse_move(grab, None, Modifiers::none());
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: grab, modifiers: Modifiers::none(), click_count: 1, first_mouse: false });
    cx.simulate_mouse_move(near, Some(gpui::MouseButton::Left), Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.guides.len()), 2, "a guide each way");
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: near, modifiers: Modifiers::none(), click_count: 1 });
    cx.run_until_parked();
    let h = frame_of(&view, cx, 0);
    assert!((h.x + h.w / 2.0 - cw / 2.0).abs() <= 0.5 && (h.y + h.h / 2.0 - ch / 2.0).abs() <= 0.5, "centred: {h:?}");
    assert!(view.read_with(cx, |s, _| s.guides.is_empty()));
    // Nudged with the arrows.
    cx.simulate_keystrokes("right shift-down");
    assert_eq!((frame_of(&view, cx, 0).x, frame_of(&view, cx, 0).y), (h.x + 1.0, h.y + 10.0));
    // A second layer; Shift-click takes both; line them up and duplicate.
    view.update(cx, |s, cx| s.add_layer("shape", cx));
    let second = frame_of(&view, cx, 1);
    let first = frame_of(&view, cx, 0);
    let at = on_canvas(&view, cx, first.x + 2.0, first.y + 2.0);
    if !(second.x <= first.x + 2.0 && first.x + 2.0 <= second.x + second.w && second.y <= first.y + 2.0 && first.y + 2.0 <= second.y + second.h) {
        press(cx, at, 1, Modifiers::shift());
        assert_eq!(view.read_with(cx, |s, _| s.selected()), vec![0, 1]);
        click(cx, "align-left");
        assert_eq!(frame_of(&view, cx, 0).x, frame_of(&view, cx, 1).x);
        cx.simulate_keystrokes(&secondary("d"));
        assert_eq!(view.read_with(cx, |s, _| (s.current_template().unwrap().layers.len(), s.selected())), (4, vec![2, 3]));
        cx.simulate_keystrokes("backspace");
        assert_eq!(view.read_with(cx, |s, _| s.current_template().unwrap().layers.len()), 2);
    }
    // A marquee from empty canvas selects what it touches.
    let (from, to) = (on_canvas(&view, cx, 2.0, 2.0), on_canvas(&view, cx, cw - 2.0, ch - 2.0));
    drag(cx, from, to, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.selected()), vec![0, 1]);
    // Restacked: to the back, then hidden and locked layers are not picked.
    view.update(cx, |s, cx| {
        s.select_only(Some(1));
        s.arrange(Arrange::Back, cx);
    });
    assert_eq!(view.read_with(cx, |s, _| s.layer), Some(0));
    view.update(cx, |s, cx| {
        s.toggle_locked(0, cx);
        s.toggle_hidden(1, cx);
        s.select_only(None);
    });
    let f0 = frame_of(&view, cx, 0);
    let at = on_canvas(&view, cx, f0.x + 1.0, f0.y + 1.0);
    press(cx, at, 1, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.layer), None, "locked and hidden: nothing picked");
}

#[gpui::test]
fn inputs_show_what_is_typed_and_set_it_on_enter(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        s.select_only(Some(0));
    });
    cx.run_until_parked();
    let before = frame_of(&view, cx, 0);
    type_into(cx, "field-X", "123");
    assert_eq!(view.read_with(cx, |s, _| s.preview.clone()), Some((Field::X, "123".into())), "the canvas shows it");
    assert_eq!(frame_of(&view, cx, 0).x, before.x, "not set yet");
    cx.simulate_keystrokes("enter");
    assert_eq!(frame_of(&view, cx, 0).x, 123.0);
    assert!(view.read_with(cx, |s, _| s.preview.is_none()));
    // Escape puts it back.
    type_into(cx, "field-X", "999");
    cx.simulate_keystrokes("escape");
    assert_eq!(frame_of(&view, cx, 0).x, 123.0);
    assert!(view.read_with(cx, |s, _| s.preview.is_none()));
    // A refused value: kept from the layer, the field marked.
    type_into(cx, "field-W", "0");
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |s, _| s.invalid), Some(Field::W));
    assert_eq!(frame_of(&view, cx, 0).w, before.w);
    // Typing in a field: single keys are text, not shortcuts, from the
    // first one.
    click(cx, "field-LayerName");
    cx.simulate_input("r");
    assert_eq!(view.read_with(cx, |s, _| s.tool), Tool::Pointer, "R typed, not the shape tool");
    type_into(cx, "field-LayerName", "v t r");
    assert_eq!(view.read_with(cx, |s, _| s.tool), Tool::Pointer);
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |s, _| s.current_layer().unwrap().name.clone()), "v t r");
    // Dropdowns: a font and weight picked set the style.
    view.update(cx, |s, cx| {
        s.select_only(Some(2));
        s.set_weight(700, cx);
        s.toggle_italic(cx);
    });
    assert_eq!(view.read_with(cx, |s, _| s.current_style().map(|st| (st.weight, st.italic))), Some((700, true)));
}

/// What the recording output saw: its name, and whether the picture had
/// anything in it.
static SEEN: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());

struct Recorder(String);

impl Sink for Recorder {
    fn picture(&mut self, p: &crate::render::Picture, _: bool, _: f64, _: std::time::Instant) {
        let ink = p.bgra.as_chunks::<4>().0.iter().any(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0));
        SEEN.lock().unwrap().push((self.0.clone(), ink));
    }
}

fn recorder(_: Kind, name: &str) -> anyhow::Result<Box<dyn Sink>> {
    Ok(Box::new(Recorder(name.to_string())))
}

#[gpui::test]
fn an_item_is_filled_in_taken_to_air_and_out(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, recorder);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.simulate_keystrokes("secondary-2");
    view.update(cx, |s, cx| {
        let id = s.project.templates[0].id.clone();
        s.add_item(&id, cx)
    });
    type_into(cx, "field-ItemField(0)", "Ada Lovelace");
    let enter = secondary("enter");
    cx.simulate_keystrokes(&enter);
    assert_eq!(view.read_with(cx, |s, _| s.project.rundown[0].fields["Name"].clone()), "Ada Lovelace");
    // An output on: the picture reaches it.
    view.update(cx, |s, cx| {
        s.set_settings(cx, |m| m.omt = true);
        s.set_settings(cx, |m| m.name = "Studio A".into());
        s.apply_settings(cx);
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |s, _| s.playout.on_air()), vec![(1, 1)], "Enter takes the selected item");
    set_time(&view, cx, 2.0);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !SEEN.lock().unwrap().iter().any(|(name, ink)| name == "Studio A" && *ink) {
        assert!(std::time::Instant::now() < deadline, "the output got no picture: {:?}", SEEN.lock().unwrap());
        std::thread::sleep(Duration::from_millis(10));
        set_time(&view, cx, 2.0);
    }
    // The window's next frame shows what was drawn.
    set_time(&view, cx, 2.0);
    assert!(view.read_with(cx, |s, _| s.program.is_some()), "and the program monitor shows it");
    // Out takes out what was taken; selected, an item is cued, and Space
    // takes it; All out clears.
    cx.simulate_keystrokes("shift-enter");
    set_time(&view, cx, 5.0);
    assert!(view.read_with(cx, |s, _| s.playout.is_empty()));
    click(cx, "item 1");
    cx.simulate_keystrokes("space");
    assert_eq!(view.read_with(cx, |s, _| s.playout.on_air().len()), 1);
    click(cx, "all-out");
    set_time(&view, cx, 10.0);
    assert!(view.read_with(cx, |s, _| s.playout.is_empty()));
    // Fill and key: two sources.
    view.update(cx, |s, cx| s.toggle_split(cx));
    view.update(cx, |s, cx| s.take_item(0, cx));
    set_time(&view, cx, 12.0);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let seen = SEEN.lock().unwrap().clone();
        if seen.iter().any(|(n, _)| n == "Studio A Fill") && seen.iter().any(|(n, _)| n == "Studio A Key") {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "no fill and key: {seen:?}");
        std::thread::sleep(Duration::from_millis(10));
        set_time(&view, cx, 12.0);
    }
}

#[gpui::test]
fn an_output_that_will_not_open_says_when_it_is_tried_again(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.set_settings(cx, |m| m.omt = true);
        s.apply_settings(cx);
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        view.update_in(cx, |s, window, cx| s.tick(window, cx));
        let (text, problem) = view.read_with(cx, |s, cx| s.output_status(cx));
        if problem && text.contains("trying again") {
            assert!(text.starts_with("OMT: no outputs in this test"), "{text}");
            // The tick keeps the status bar's countdown as it is now.
            assert!(view.read_with(cx, |s, _| s.problems_shown.is_some()));
            break;
        }
        assert!(std::time::Instant::now() < deadline, "never said: {text}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui::test]
fn the_osc_address_is_a_setting_and_every_address_unless_set(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    let config = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, cx| s.remotes.read(cx).running().cloned());
    // Port 0: any free one, so the test never finds it taken.
    view.update(cx, |s, cx| {
        s.set_settings(cx, |m| m.osc_port = 0);
        s.toggle_osc(cx);
    });
    // Started on the background executor, not by the window.
    assert!(config(&view, cx).is_none());
    cx.run_until_parked();
    assert_eq!(config(&view, cx).map(|c| (c.osc, c.osc_address)), Some((Some(0), None)), "every address, as before");
    view.update(cx, |s, cx| {
        assert!(s.apply_field(Field::OscAddress, "not an address", cx).is_err());
        s.apply_field(Field::OscAddress, " 127.0.0.1 ", cx).unwrap();
    });
    cx.run_until_parked();
    assert_eq!(config(&view, cx).and_then(|c| c.osc_address), Some(std::net::Ipv4Addr::LOCALHOST.into()));
    assert_eq!(view.read_with(cx, |s, _| s.settings.osc_address.clone()), "127.0.0.1");
    view.update(cx, |s, cx| s.apply_field(Field::OscAddress, "", cx).unwrap());
    cx.run_until_parked();
    assert_eq!(config(&view, cx).map(|c| (c.osc, c.osc_address)), Some((Some(0), None)));
    // Off: stopped, and nothing listening.
    view.update(cx, |s, cx| s.toggle_osc(cx));
    cx.run_until_parked();
    assert!(config(&view, cx).is_none());
}

#[gpui::test]
fn remotes_take_cue_and_fill_in_entries(cx: &mut gpui::TestAppContext) {
    use crate::remote::{Command, Event};
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        let id = s.template.clone().unwrap();
        s.add_item(&id, cx);
        s.add_item(&id, cx);
    });
    view.update(cx, |s, cx| s.remote_event(Event::Command(Command::Set { entry: 2, field: "Name".into(), value: "Grace".into() }), cx));
    view.update(cx, |s, cx| s.remote_event(Event::Command(Command::Take(2)), cx));
    assert_eq!(view.read_with(cx, |s, _| (s.playout.on_air(), s.project.rundown[1].fields["Name"].clone())), (vec![(1, 2)], "Grace".to_string()));
    view.update(cx, |s, cx| s.remote_event(Event::Command(Command::Take(9)), cx));
    assert_eq!(view.read_with(cx, |s, _| s.playout.on_air()), vec![(1, 2)], "an entry that is not there does nothing");
    view.update(cx, |s, cx| s.remote_event(Event::Command(Command::Cue(1)), cx));
    assert_eq!(view.read_with(cx, |s, _| s.item), Some(0), "cued as if clicked");
    view.update(cx, |s, cx| s.remote_event(Event::Command(Command::Next), cx));
    assert_eq!(view.read_with(cx, |s, _| (s.playout.on_air(), s.item)), (vec![(1, 1)], Some(1)), "the cued entry taken, the next cued");
    view.update(cx, |s, cx| s.remote_event(Event::Command(Command::OutAll), cx));
    set_time(&view, cx, 5.0);
    assert!(view.read_with(cx, |s, _| s.playout.is_empty()));
}

#[gpui::test]
fn fields_read_data_feeds_and_projects_save(cx: &mut gpui::TestAppContext) {
    let dir = std::env::temp_dir().join(format!("airsplice-graphics-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("Scores.csv");
    std::fs::write(&csv, "Team,Score\nHome,3\nAway,1\n").unwrap();
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Scoreboard, cx);
        let id = s.template.clone().unwrap();
        s.add_item(&id, cx);
        s.add_feed_paths(std::slice::from_ref(&csv), cx);
        s.edit_project(cx, |p| p.rundown[0].fields.insert("Home score".into(), "{Scores:B2}".into()));
    });
    assert_eq!(view.read_with(cx, |s, _| s.project.feeds[0].name.clone()), "Scores", "named after its file");
    // Read on the feeds' thread, not the window's.
    settle(&view, cx, 0.0);
    let texts = view.read_with(cx, |s, _| {
        let scene = Playout::still(&s.project, &s.project.rundown[0].template, s.project.rundown.first(), &s.feeds, 0.0);
        scene.layers.into_iter().filter_map(|d| match d.content {
            crate::render::Content::Text { text, .. } => Some(text),
            _ => None,
        }).collect::<Vec<_>>()
    });
    assert!(texts.contains(&"3".to_string()), "{texts:?}");
    // Saved and opened again.
    let file = dir.join("Match.airsplice");
    view.update(cx, |s, cx| s.save_to(&file, cx));
    cx.run_until_parked();
    assert!(view.read_with(cx, |s, cx| !s.doc(cx).dirty && s.doc(cx).name() == "Match" && !s.saving(cx)));
    assert_eq!(view.read_with(cx, |s, _| s.notice.clone()), Some((format!("Saved {}", file.display()), false)));
    let saved = view.read_with(cx, |s, _| s.project.clone());
    view.update(cx, |s, cx| s.set_canvas((1280, 720), cx));
    view.update_in(cx, |s, window, cx| {
        s.with_show(cx, |m| m.doc.dirty = false);
        s.open_path(&file, window, cx);
        // Read in the background: nothing has changed yet.
        assert_eq!(s.project.width, 1280);
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.project.clone()), saved);
    let _ = std::fs::remove_dir_all(dir);
}

fn save_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("airsplice-graphics-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[gpui::test]
fn save_as_in_another_folder_keeps_finding_the_pictures_and_feeds(cx: &mut gpui::TestAppContext) {
    let dir = save_dir("save-as-pictures");
    std::fs::create_dir_all(dir.join("a/art")).unwrap();
    let (view, cx) = studio(cx, no_outputs);
    let (first, up, away) = (dir.join("a/Show.airsplice"), dir.join("Show.airsplice"), dir.join("b/Show.airsplice"));
    let picture = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| {
        view.read_with(cx, |s, _| match &s.project.templates[0].layers[0].kind {
            LayerKind::Image { path, .. } => path.clone(),
            _ => unreachable!(),
        })
    };
    // A picture beside the first file, stored relative to it.
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        s.edit_project(cx, |p| p.templates[0].layers.insert(0, crate::graphic::Layer { name: "Logo".into(), kind: LayerKind::Image { path: "art/logo.png".into(), fit: Default::default() }, frame: crate::graphic::Frame { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, opacity: 1.0, animate_in: Default::default(), animate_out: Default::default(), animate_on: Default::default(), hidden: false, locked: false, other: Default::default() }));
        s.edit_project(cx, |p| p.feeds.push(crate::graphic::Feed { name: "Scores".into(), path: "data/scores.csv".into(), sheet: String::new(), other: Default::default() }));
        s.changed(cx);
        s.with_show(cx, |m| m.doc.file = Some(first.clone()));
    });
    let feed = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.project.feeds[0].path.clone());
    // Saved in the folder above: the path goes through `a`.
    view.update(cx, |s, cx| s.save_to(&up, cx));
    cx.run_until_parked();
    assert_eq!(picture(&view, cx), PathBuf::from("a/art/logo.png"));
    assert_eq!(feed(&view, cx), PathBuf::from("a/data/scores.csv"), "a feed's path follows as a picture's does");
    assert_eq!(crate::graphic::resolve(Some(&dir), &picture(&view, cx)), dir.join("a/art/logo.png"));
    // Saved beside it: outside the new folder, so written whole.
    view.update(cx, |s, cx| s.save_to(&away, cx));
    cx.run_until_parked();
    let saved = crate::project::load(&away).unwrap();
    let LayerKind::Image { path, .. } = &saved.templates[0].layers[0].kind else { unreachable!() };
    assert_eq!(*path, dir.join("a/art/logo.png"), "the file finds the picture");
    assert_eq!(picture(&view, cx), dir.join("a/art/logo.png"), "and so does the window");
    assert_eq!(saved.feeds[0].path, dir.join("a/data/scores.csv"));
    assert_eq!(feed(&view, cx), dir.join("a/data/scores.csv"));
    assert!(view.read_with(cx, |s, cx| !s.doc(cx).dirty), "not an edit");
    // A state undo puts back finds it too.
    view.update_in(cx, |s, window, cx| s.undo(&Undo, window, cx));
    view.update_in(cx, |s, window, cx| s.redo(&Redo, window, cx));
    assert_eq!(picture(&view, cx), dir.join("a/art/logo.png"));
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn a_save_that_cannot_get_the_lock_fails_with_a_notice_while_the_window_keeps_working(cx: &mut gpui::TestAppContext) {
    let dir = save_dir("save-busy");
    let (view, cx) = studio(cx, no_outputs);
    let file = dir.join("Show.airsplice");
    let held = airsplice_file::Lock::take_within(&file, std::time::Duration::from_secs(1)).unwrap();
    view.update(cx, |s, cx| {
        s.set_canvas((1280, 720), cx);
        s.save_to(&file, cx);
    });
    // Waiting for the lock: the window still takes edits and redraws.
    cx.run_until_parked();
    cx.executor().advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    view.update(cx, |s, cx| s.set_canvas((800, 450), cx));
    view.read_with(cx, |s, cx| assert!(s.saving(cx) && s.notice.is_none(), "still waiting after 2 s"));
    for _ in 0..40 {
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
    }
    view.read_with(cx, |s, cx| {
        assert!(!s.saving(cx));
        assert!(s.doc(cx).dirty && s.doc(cx).file.is_none(), "not saved");
        let (text, problem) = s.notice.clone().expect("a notice");
        assert!(problem && text.starts_with("Not saved: Show.airsplice: another Airsplice tool is saving this show"), "{text}");
    });
    assert!(!file.exists());
    // Once the other tool lets go, saving works again.
    drop(held);
    view.update(cx, |s, cx| s.save_to(&file, cx));
    cx.run_until_parked();
    view.read_with(cx, |s, cx| assert!(!s.saving(cx) && !s.doc(cx).dirty && s.doc(cx).file.as_deref() == Some(file.as_path())));
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn every_view_and_inspector_draws(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    for preset in crate::graphic::presets::Preset::ALL {
        view.update(cx, |s, cx| s.new_template(preset, cx));
    }
    // A layer of every kind, each inspected.
    for kind in ["text", "rectangle", "ellipse", "line", "polygon", "star", "parallelogram", "image", "ticker", "clock"] {
        view.update(cx, |s, cx| s.add_layer(kind, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("field-LayerName").is_some(), "{kind}'s inspector");
    }
    view.update(cx, |s, cx| {
        s.set_gradient((PaintOf::Fill, true), cx);
        s.toggle_shadow(cx);
        s.set_motion(Way::In, crate::graphic::Motion::WipeRight, cx);
    });
    set_time(&view, cx, 0.5);
    cx.simulate_keystrokes("secondary-2");
    view.update(cx, |s, cx| {
        let id = s.project.templates.iter().find(|t| t.name == "Scoreboard").unwrap().id.clone();
        s.add_item(&id, cx)
    });
    cx.simulate_keystrokes("enter");
    set_time(&view, cx, 1.0);
    assert!(cx.debug_bounds("program").is_some() && cx.debug_bounds("preview").is_some());
    cx.simulate_keystrokes("secondary-3");
    assert!(cx.debug_bounds("feed-add").is_some());
    cx.simulate_keystrokes("secondary-,");
    assert!(cx.debug_bounds("settings").is_some());
    click(cx, "carry-split");
    assert!(view.read_with(cx, |s, _| s.settings.split));
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |s, _| s.settings_open));
}

#[gpui::test]
fn changes_undo_and_redo(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Title, cx));
    click(cx, "layer 1");
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes(&secondary("a"));
    cx.simulate_input("Hello");
    cx.simulate_keystrokes("escape");
    let text = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| {
        view.read_with(cx, |s, _| match &s.current_template().unwrap().layers[1].kind {
            LayerKind::Text { text, .. } => text.clone(),
            _ => String::new(),
        })
    };
    assert_eq!(text(&view, cx), "Hello");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&view, cx), "{Title}", "the text back as it was");
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(text(&view, cx), "Hello");
    // Undo past the template's making: it goes, and so does the selection.
    cx.simulate_keystrokes("secondary-z secondary-z");
    assert!(view.read_with(cx, |s, _| s.project.templates.is_empty() && s.template.is_none()));
    cx.simulate_keystrokes("secondary-z");
    assert!(view.read_with(cx, |s, _| s.project.templates.is_empty()), "nothing more to undo");
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(view.read_with(cx, |s, _| s.project.templates.len()), 1);
}

#[gpui::test]
fn samples_are_chosen_by_set_and_theme_opened_and_added(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, recorder);
    click(cx, "open-samples");
    assert!(cx.debug_bounds("samples").is_some());
    settle(&view, cx, 0.1);
    assert_eq!(view.read_with(cx, |s, _| s.samples.as_ref().map(|c| c.previews.len())), Some(12), "the streamer set, drawn small");
    click(cx, "sample-set-Sports");
    click(cx, "sample-theme-Crimson");
    settle(&view, cx, 0.2);
    assert_eq!(view.read_with(cx, |s, _| s.samples.as_ref().map(|c| c.previews.len())), Some(6));
    click(cx, "samples-open");
    set_time(&view, cx, 0.3);
    let (names, rundown, open) = view.read_with(cx, |s, _| (s.project.templates.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), s.project.rundown.len(), s.samples.is_some()));
    assert!(names.contains(&"Scorebug".to_string()) && rundown == 6 && !open, "{names:?}");
    // Added to the project: new ids, unique names, items on them.
    cx.simulate_keystrokes("secondary-1");
    view.update_in(cx, |s, window, cx| s.open_samples(&OpenSamples, window, cx));
    click(cx, "sample-set-Sports");
    click(cx, "samples-add");
    let (templates, items, unique) = view.read_with(cx, |s, _| {
        let names: std::collections::BTreeSet<_> = s.project.templates.iter().map(|t| t.name.clone()).collect();
        (s.project.templates.len(), s.project.rundown.len(), names.len() == s.project.templates.len() && s.project.rundown.iter().all(|i| s.project.template(&i.template).is_some()))
    });
    assert_eq!((templates, items, unique), (12, 12, true));
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(view.read_with(cx, |s, _| s.project.templates.len()), 6, "adding undoes");
    // Everything on air at once draws.
    cx.simulate_keystrokes("secondary-2");
    for n in 0..6 {
        view.update(cx, |s, cx| s.take_item(n, cx));
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    set_time(&view, cx, 3.0);
    while view.read_with(cx, |s, _| s.program.is_none()) {
        assert!(std::time::Instant::now() < deadline, "nothing drawn");
        std::thread::sleep(Duration::from_millis(10));
        set_time(&view, cx, 3.0);
    }
}

#[gpui::test]
fn text_sized_to_itself_is_placed_and_lined_up_by_its_text(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        // The name: left aligned in a wide box.
        s.select_only(Some(2));
        s.set_sizing(crate::graphic::Sizing::AutoWidth, cx);
    });
    set_time(&view, cx, 0.1);
    // Laid out 840 wide from x 160; as wide as its text, from the same left.
    let b = view.read_with(cx, |s, _| s.layer_box(2).unwrap());
    assert!(b.w < 840.0 && b.w > 10.0 && b.x == 160.0, "as wide as its text: {b:?}");
    // Centred on the canvas: its text is, not its old box.
    click(cx, "align-center");
    set_time(&view, cx, 0.2);
    let (cw, b) = view.read_with(cx, |s, _| (s.project.width as f32, s.layer_box(2).unwrap()));
    assert!((b.x + b.w / 2.0 - cw / 2.0).abs() <= 1.0, "centred: {b:?}");
    // The inspector shows the text's box.
    assert_eq!(view.read_with(cx, |s, _| s.field_text(Field::W)), typing::num(b.w));
    // A longer value moves nothing on the left of left-aligned text, and
    // the box follows it.
    view.update(cx, |s, cx| s.apply_field(Field::FieldDefault(0), "A much longer name than before", cx).unwrap());
    set_time(&view, cx, 0.3);
    let c = view.read_with(cx, |s, _| s.layer_box(2).unwrap());
    assert!(c.x == b.x && c.w > b.w + 50.0, "{b:?} to {c:?}");
    // Its side handle wraps it to a width; its height still follows.
    let handle = on_canvas(&view, cx, c.x + c.w, c.y + c.h / 2.0);
    drag(cx, handle, handle - gpui::point(gpui::px(60.), gpui::px(0.)), Modifiers::none());
    let sizing = view.read_with(cx, |s, _| super::boxes::sized_style(&s.current_template().unwrap().layers[2]).unwrap().sizing);
    assert_eq!(sizing, crate::graphic::Sizing::AutoHeight);
    // Text clicked out with the text tool is as wide as typed.
    cx.simulate_keystrokes("escape t");
    let at = on_canvas(&view, cx, 300.0, 300.0);
    press(cx, at, 1, Modifiers::none());
    cx.simulate_keystrokes("escape");
    let sizing = view.read_with(cx, |s, _| super::boxes::sized_style(s.current_layer().unwrap()).unwrap().sizing);
    assert_eq!(sizing, crate::graphic::Sizing::AutoWidth);
}

#[gpui::test]
fn drawing_the_designer_does_not_write_measured_boxes_into_the_project(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        s.select_only(Some(2));
        s.set_sizing(crate::graphic::Sizing::AutoWidth, cx);
    });
    let (saved, edits) = view.read_with(cx, |s, cx| (s.project.clone(), s.doc(cx).edits));
    set_time(&view, cx, 0.1);
    set_time(&view, cx, 0.2);
    let (now, after) = view.read_with(cx, |s, cx| (s.project.clone(), s.doc(cx).edits));
    assert_eq!((now, after), (saved.clone(), edits), "drawing changed the document");
    // Selecting and hit-testing still follow the box the text measured.
    let b = view.read_with(cx, |s, _| s.layer_box(2).unwrap());
    assert!(b.w < 840.0 && b.w > 10.0, "measured: {b:?}");
    // Changing the alignment is an edit, and leaves the text where it is.
    view.update(cx, |s, cx| s.set_align(crate::graphic::Align::Right, cx));
    set_time(&view, cx, 0.3);
    let c = view.read_with(cx, |s, _| s.layer_box(2).unwrap());
    assert!((c.x - b.x).abs() < 0.5 && (c.w - b.w).abs() < 0.5, "{b:?} then {c:?}");
}

#[gpui::test]
fn opening_or_creating_a_project_with_something_on_air_asks_first(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        let id = s.template.clone().unwrap();
        s.add_item(&id, cx);
        // Nothing unsaved: only the air is at stake.
        s.with_show(cx, |m| m.doc.dirty = false);
        s.take_item(0, cx);
    });
    assert!(view.read_with(cx, |s, cx| !s.stage.on_air().0.is_empty() && !s.doc(cx).dirty));
    view.update_in(cx, |s, window, cx| s.new_project(&NewProject, window, cx));
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "asked first");
    assert!(view.read_with(cx, |s, _| !s.stage.on_air().0.is_empty() && !s.project.templates.is_empty()), "nothing happened yet");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(view.read_with(cx, |s, _| !s.stage.on_air().0.is_empty() && !s.project.templates.is_empty()), "cancelled: still on air");
    view.update_in(cx, |s, window, cx| s.new_project(&NewProject, window, cx));
    cx.run_until_parked();
    cx.simulate_prompt_answer("Replace");
    cx.run_until_parked();
    assert!(view.read_with(cx, |s, _| s.stage.on_air().0.is_empty() && s.project.templates.is_empty()), "replaced, and off air");
    // With nothing on air and nothing unsaved there is no question.
    view.update_in(cx, |s, window, cx| s.new_project(&NewProject, window, cx));
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
}

#[gpui::test]
fn shapes_of_every_form_are_drawn_out_and_outlined_with_gradients(cx: &mut gpui::TestAppContext) {
    use crate::graphic::{Form, Paint};
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    // A line drawn up and to the right.
    cx.simulate_keystrokes("l");
    let (a, b) = (on_canvas(&view, cx, 200.0, 600.0), on_canvas(&view, cx, 800.0, 300.0));
    drag(cx, a, b, Modifiers::none());
    let kind = view.read_with(cx, |s, _| s.current_layer().unwrap().kind.clone());
    assert!(matches!(kind, LayerKind::Shape { form: Form::Line { flip: true }, stroke: Some(_), .. }), "{kind:?}");
    // The shapes button keeps the last shape picked.
    cx.simulate_keystrokes("o");
    assert_eq!(view.read_with(cx, |s, _| (s.tool, s.shape_tool)), (Tool::Ellipse, Tool::Ellipse));
    cx.simulate_keystrokes("escape");
    // A star, its points typed; picked again, it keeps them.
    view.update(cx, |s, cx| s.add_layer("star", cx));
    type_into(cx, "field-Sides", "7");
    cx.simulate_keystrokes("enter");
    view.update(cx, |s, cx| s.set_form(Form::Star { points: 5, inner: 0.45 }, cx));
    let form = view.read_with(cx, |s, _| match s.current_layer().unwrap().kind {
        LayerKind::Shape { form, .. } => form,
        _ => Form::Rectangle,
    });
    assert!(matches!(form, Form::Star { points: 7, .. }), "{form:?}");
    // Its outline a gradient, its end colors set apart.
    click(cx, "outline-on");
    view.update(cx, |s, cx| s.set_gradient((PaintOf::Stroke, true), cx));
    view.update(cx, |s, cx| s.apply_field(Field::Color(Hue::PaintTo(PaintOf::Stroke)), "#FF0000", cx).unwrap());
    let stroke = view.read_with(cx, |s, _| match s.current_layer().unwrap().kind {
        LayerKind::Shape { stroke, .. } => stroke,
        _ => None,
    });
    assert!(matches!(stroke.map(|s| s.paint), Some(Paint::Gradient { to: crate::graphic::Color { r: 255, g: 0, b: 0, a: 255 }, .. })), "{stroke:?}");
    set_time(&view, cx, 0.2);
    assert!(cx.debug_bounds("field-Angle(Stroke)").is_some());
}

#[gpui::test]
fn panels_are_resized_by_their_edges(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.run_until_parked();
    let before = view.read_with(cx, |s, _| s.settings.panes);
    let edge = cx.debug_bounds("splitter-Layers").expect("the layers panel's edge").center();
    drag(cx, edge, edge + gpui::point(gpui::px(60.), gpui::px(0.)), Modifiers::none());
    let edge = cx.debug_bounds("splitter-Inspector").expect("the inspector's edge").center();
    drag(cx, edge, edge - gpui::point(gpui::px(40.), gpui::px(0.)), Modifiers::none());
    let after = view.read_with(cx, |s, _| s.settings.panes);
    assert_eq!((after.layers, after.inspector), (before.layers + 60.0, before.inspector + 40.0));
    assert!(view.read_with(cx, |s, _| s.resizing.is_none()));
    // Double-clicked: back to the usual width.
    let edge = cx.debug_bounds("splitter-Layers").unwrap().center();
    press(cx, edge, 2, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.settings.panes.layers), Panes::default().layers);
    // In playout too, within reason.
    cx.simulate_keystrokes(&secondary("2"));
    let edge = cx.debug_bounds("splitter-Rundown").expect("the rundown's edge").center();
    drag(cx, edge, edge + gpui::point(gpui::px(2000.), gpui::px(0.)), Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.settings.panes.rundown), Panes::range(Pane::Rundown).1);
}

#[gpui::test]
fn playout_previews_the_selected_item(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        let id = s.project.templates[0].id.clone();
        s.add_item(&id, cx);
        s.select_item(None, cx);
    });
    cx.simulate_keystrokes(&secondary("2"));
    settle(&view, cx, 0.1);
    assert!(view.read_with(cx, |s, _| s.preview_image.is_none()), "nothing selected, nothing previewed");
    click(cx, "item 1");
    settle(&view, cx, 0.2);
    assert!(view.read_with(cx, |s, _| s.preview_image.is_some()));
    assert!(view.read_with(cx, |s, _| s.playout.on_air().is_empty()), "previewed, not on air");
    // Preview and program are the same size.
    let (p, q) = (cx.debug_bounds("preview").unwrap(), cx.debug_bounds("program").unwrap());
    assert_eq!(p.size, q.size);
}

#[gpui::test]
fn ticker_items_and_animation_timing_have_room(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("ticker", cx);
        s.set_motion(Way::In, crate::graphic::Motion::Fade, cx);
    });
    cx.run_until_parked();
    let items = cx.debug_bounds("field-TickerLines").expect("the ticker's items");
    assert!(f32::from(items.size.height) >= 150.0, "{items:?}");
    // Duration and delay each have a row of their own, wide enough for
    // the number, its unit and its steppers.
    let (d, w) = (cx.debug_bounds("field-Duration(In)").expect("the duration"), cx.debug_bounds("field-Delay(In)").expect("the delay"));
    assert!(d.origin.y != w.origin.y && f32::from(d.size.width) >= 150.0 && f32::from(w.size.width) >= 150.0, "{d:?} {w:?}");
}

#[gpui::test]
fn lines_are_drawn_picked_and_edited_by_their_ends(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    // Shift holds it level: a frame with no height.
    cx.simulate_keystrokes("l");
    let (a, b) = (on_canvas(&view, cx, 200.0, 500.0), on_canvas(&view, cx, 900.0, 530.0));
    drag(cx, a, b, Modifiers::shift());
    let f = frame_of(&view, cx, 0);
    assert!(f.h == 0.0 && (f.w - 700.0).abs() < 8.0 && (f.y - 500.0).abs() < 4.0, "level: {f:?}");
    // Picked along it, not anywhere in its box.
    view.update(cx, |s, _| s.select_only(None));
    let near = on_canvas(&view, cx, 550.0, f.y + 3.0);
    press(cx, near, 1, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.layer), Some(0));
    // Its right end dragged up: the left end stays, and it leans up.
    let end = on_canvas(&view, cx, f.x + f.w, f.y);
    let to = on_canvas(&view, cx, f.x + f.w, f.y - 200.0);
    drag(cx, end, to, Modifiers::none());
    let g = frame_of(&view, cx, 0);
    let ends = view.read_with(cx, |s, _| canvas::line_ends(&s.current_template().unwrap().layers[0]).unwrap());
    assert!((ends[0].0 - f.x).abs() < 1.0 && (ends[0].1 - f.y).abs() < 1.0, "the left end stays: {ends:?}");
    assert!((g.h - 200.0).abs() < 8.0 && ends[1].1 < ends[0].1, "up to the right: {ends:?}");
    // A press inside its box but away from it picks nothing.
    view.update(cx, |s, _| s.select_only(None));
    let off = on_canvas(&view, cx, g.x + 20.0, g.y + 20.0);
    press(cx, off, 1, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.layer), None);
}

#[gpui::test]
fn a_shape_shows_as_it_is_drawn(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    settle(&view, cx, 0.1);
    let before = view.read_with(cx, |s, _| s.design.clone());
    cx.simulate_keystrokes("o");
    let (a, b) = (on_canvas(&view, cx, 300.0, 300.0), on_canvas(&view, cx, 700.0, 600.0));
    cx.simulate_mouse_move(a, None, Modifiers::none());
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: a, modifiers: Modifiers::none(), click_count: 1, first_mouse: false });
    cx.simulate_mouse_move(b, Some(gpui::MouseButton::Left), Modifiers::none());
    settle(&view, cx, 0.2);
    // Drawn again with the ellipse in it, before it is let go.
    let during = view.read_with(cx, |s, _| s.design.clone());
    assert!(during.is_some() && !matches!((&before, &during), (Some(x), Some(y)) if std::sync::Arc::ptr_eq(x, y)));
    let shown = view.read_with(cx, |s, _| match s.drag.clone() {
        Some(canvas::Drag::Create { tool, from, to }) => s.drawn_layer(tool, from, to),
        _ => None,
    });
    assert!(matches!(shown.map(|l| l.kind), Some(LayerKind::Shape { form: crate::graphic::Form::Ellipse, .. })));
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: b, modifiers: Modifiers::none(), click_count: 1 });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |s, _| s.current_template().unwrap().layers.len()), 1);
}

#[gpui::test]
fn changing_the_alignment_of_text_sized_to_itself_keeps_it_in_its_box(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    // Clicked out: as wide as typed, centred where it was clicked.
    cx.simulate_keystrokes("t");
    let at = on_canvas(&view, cx, 600.0, 400.0);
    press(cx, at, 1, Modifiers::none());
    cx.simulate_keystrokes("escape");
    set_time(&view, cx, 0.1);
    let before = view.read_with(cx, |s, _| s.layer_box(0).unwrap());
    assert!((before.x + before.w / 2.0 - 600.0).abs() < 2.0, "{before:?}");
    for align in [crate::graphic::Align::Left, crate::graphic::Align::Right, crate::graphic::Align::Center] {
        view.update(cx, |s, cx| s.set_align(align, cx));
        set_time(&view, cx, 0.2);
        let now = view.read_with(cx, |s, _| s.layer_box(0).unwrap());
        assert!((now.x - before.x).abs() < 0.5 && (now.y - before.y).abs() < 0.5, "{align:?}: {before:?} to {now:?}");
    }
    let (frame, b) = view.read_with(cx, |s, _| (s.current_template().unwrap().layers[0].frame, s.layer_box(0).unwrap()));
    assert_eq!(frame, b, "its frame is the box it shows");
}

#[gpui::test]
fn a_line_sized_to_itself_in_a_wide_box_stays_in_its_box_when_realigned(cx: &mut gpui::TestAppContext) {
    use crate::graphic::Align;
    let (view, cx) = studio(cx, no_outputs);
    // A line of left aligned text laid out in a box most of the canvas
    // wide, sized to itself as ready-made templates are.
    let old = r##"{"templates":[{"id":"t1","name":"Be right back","layers":[{"name":"Second line","text":{"text":"Back soon","style":{"size":50.0,"color":"#FFFFFF","align":"left","valign":"middle"}},"frame":{"x":26.0,"y":813.0,"w":1600.0,"h":80.0}}]}]}"##;
    let mut project: crate::graphic::Project = serde_json::from_str(old).unwrap();
    for t in &mut project.templates {
        crate::graphic::presets::size_to_text(&mut t.layers);
    }
    view.update(cx, |s, cx| s.load_project(project, None, cx));
    view.update(cx, |s, cx| s.select_layer(Some(0), false, cx));
    set_time(&view, cx, 0.1);
    let before = view.read_with(cx, |s, _| s.layer_box(0).unwrap());
    assert!(before.x == 26.0 && before.w < 300.0, "as wide as its text, where it showed: {before:?}");
    for (align, tip) in [(Align::Right, "Right"), (Align::Center, "Centre"), (Align::Left, "Left")] {
        click(cx, &format!("align-{tip}"));
        set_time(&view, cx, 0.2);
        set_time(&view, cx, 0.3);
        let (now, a) = view.read_with(cx, |s, _| {
            let l = &s.current_template().unwrap().layers[0];
            (s.layer_box(0).unwrap(), super::boxes::sized_style(l).unwrap().align)
        });
        assert_eq!(a, align);
        assert!((now.x - before.x).abs() < 0.5 && (now.w - before.w).abs() < 0.5, "{align:?}: {before:?} to {now:?}");
        // What is drawn is in the box.
        let ink = view.update(cx, |s, _| {
            let project = s.design_project().into_owned();
            let scene = crate::playout::Playout::still(&project, "t1", None, &s.feeds, Studio::local_time());
            let pic = renderer().render(&scene, project.width, project.height);
            let xs: Vec<u32> = (0..pic.height).flat_map(|y| (0..pic.width).map(move |x| (x, y))).filter(|(x, y)| pic.bgra[((y * pic.width + x) * 4 + 3) as usize] > 40).map(|(x, _)| x).collect();
            (*xs.iter().min().unwrap() as f32, *xs.iter().max().unwrap() as f32)
        });
        assert!(ink.0 >= now.x - 2.0 && ink.1 <= now.x + now.w + 2.0, "{align:?}: ink {ink:?} outside {now:?}");
    }
}

/// Where layer `i` of the template in the designer is drawn, across.
fn ink_across(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, i: usize) -> (f32, f32) {
    view.update(cx, |s, _| {
        let mut project = s.design_project().into_owned();
        let t = s.template.clone().unwrap();
        let tm = project.templates.iter_mut().find(|x| x.id == t).unwrap();
        for (j, l) in tm.layers.iter_mut().enumerate() {
            l.hidden = j != i;
        }
        let scene = crate::playout::Playout::still(&project, &t, None, &s.feeds, Studio::local_time());
        let pic = renderer().render(&scene, project.width, project.height);
        let xs: Vec<u32> = (0..pic.height).flat_map(|y| (0..pic.width).map(move |x| (x, y))).filter(|(x, y)| pic.bgra[((y * pic.width + x) * 4 + 3) as usize] > 40).map(|(x, _)| x).collect();
        (*xs.iter().min().unwrap() as f32, *xs.iter().max().unwrap() as f32)
    })
}

#[gpui::test]
fn justifying_a_drawn_text_box_moves_its_text_and_never_the_box(cx: &mut gpui::TestAppContext) {
    use crate::graphic::Align;
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    // A wide box, dragged out, typed into.
    cx.simulate_keystrokes("t");
    let (from, to) = (on_canvas(&view, cx, 400.0, 400.0), on_canvas(&view, cx, 1500.0, 520.0));
    drag(cx, from, to, Modifiers::none());
    cx.simulate_input("Hello world");
    set_time(&view, cx, 0.1);
    let b = view.read_with(cx, |s, _| s.layer_box(0).unwrap());
    assert!(b.w > 1000.0, "{b:?}");
    let check = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, align: Align, how: &str| {
        set_time(view, cx, 0.2);
        set_time(view, cx, 0.3);
        let (now, a) = view.read_with(cx, |s, _| {
            let l = &s.current_template().unwrap().layers[0];
            (s.layer_box(0).unwrap(), super::boxes::sized_style(l).unwrap().align)
        });
        assert_eq!(a, align, "{how}");
        assert!((now.x - b.x).abs() < 0.5 && (now.w - b.w).abs() < 0.5, "{how}: the box stays: {b:?} to {now:?}");
        let (l, r) = ink_across(view, cx, 0);
        let side = match align {
            Align::Left => (l - b.x).abs() < 8.0 && r < b.x + b.w / 2.0,
            Align::Right => (b.x + b.w - r).abs() < 8.0 && l > b.x + b.w / 2.0,
            Align::Center => ((l + r) / 2.0 - (b.x + b.w / 2.0)).abs() < 8.0,
        };
        assert!(side, "{how}: {align:?} text drawn at {l}..{r} in {b:?}");
    };
    // While typing, with the keys presentation apps use.
    cx.simulate_keystrokes("secondary-l");
    check(&view, cx, Align::Left, "secondary-l while typing");
    cx.simulate_keystrokes("secondary-r");
    check(&view, cx, Align::Right, "secondary-r while typing");
    cx.simulate_keystrokes("escape");
    // Selected, from the toolbar.
    click(cx, "text-centre");
    check(&view, cx, Align::Center, "toolbar");
    click(cx, "text-left");
    check(&view, cx, Align::Left, "toolbar");
    // And from the Text section of the inspector.
    click(cx, "align-Right");
    check(&view, cx, Align::Right, "inspector");
    cx.simulate_keystrokes("secondary-e");
    check(&view, cx, Align::Center, "secondary-e");
    // Every selected text is justified.
    view.update(cx, |s, cx| {
        s.edit_template(cx, |t| {
            let mut other = t.layers[0].clone();
            other.frame.y += 200.0;
            t.layers.push(other);
        })
    });
    view.update(cx, |s, cx| {
        s.select_layer(Some(0), false, cx);
        s.select_layer(Some(1), true, cx);
    });
    click(cx, "text-right");
    let aligns = view.read_with(cx, |s, _| s.current_template().unwrap().layers.iter().map(|l| super::boxes::sized_style(l).unwrap().align).collect::<Vec<_>>());
    assert_eq!(aligns, [Align::Right, Align::Right]);
}

#[gpui::test]
fn text_shapes_and_outlines_take_a_color_or_a_gradient_with_the_same_control(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("text", cx);
    });
    let fill = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, of: PaintOf| view.read_with(cx, |s, _| super::typing::paint_of(s.current_layer().unwrap(), of).copied());
    // Text: one color, then a gradient set like a shape's fill.
    set_time(&view, cx, 0.1);
    assert!(cx.debug_bounds("color-Paint(Text)").is_some() && cx.debug_bounds("field-Angle(Text)").is_none());
    click(cx, "text-paint-Gradient");
    view.update(cx, |s, cx| s.apply_field(Field::Color(Hue::PaintTo(PaintOf::Text)), "#FF0000", cx).unwrap());
    view.update(cx, |s, cx| s.apply_field(Field::Angle(PaintOf::Text), "90", cx).unwrap());
    assert_eq!(fill(&view, cx, PaintOf::Text), Some(crate::graphic::Paint::Gradient { from: crate::graphic::Color::WHITE, to: crate::graphic::Color { r: 255, g: 0, b: 0, a: 255 }, angle: 90.0 }));
    set_time(&view, cx, 0.2);
    assert!(cx.debug_bounds("color-PaintTo(Text)").is_some() && cx.debug_bounds("field-Angle(Text)").is_some());
    click(cx, "text-paint-Solid");
    assert_eq!(fill(&view, cx, PaintOf::Text), Some(crate::graphic::Paint::Solid(crate::graphic::Color::WHITE)));
    // A clock and a ticker have it too; a shape's fill and outline the same control.
    for kind in ["clock", "ticker"] {
        view.update(cx, |s, cx| s.add_layer(kind, cx));
        set_time(&view, cx, 0.3);
        assert!(cx.debug_bounds("text-paint-Gradient").is_some(), "{kind}");
    }
    view.update(cx, |s, cx| s.add_layer("rectangle", cx));
    set_time(&view, cx, 0.4);
    click(cx, "fill-Gradient");
    assert!(matches!(fill(&view, cx, PaintOf::Fill), Some(crate::graphic::Paint::Gradient { .. })));
    assert!(cx.debug_bounds("field-Angle(Fill)").is_some());
}

#[gpui::test]
fn take_plays_what_preview_shows_and_cues_the_next_item(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.edit_project(cx, |p| *p = crate::graphic::samples::streamer(1920, 1080));
        s.select_template(&s.project.templates[0].id.clone(), cx);
    });
    cx.simulate_keystrokes(&secondary("2"));
    // Webcam frame on layer 5, then the topic bar on layer 2.
    let at = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, id: &str| view.read_with(cx, |s, _| s.project.rundown.iter().position(|i| i.template == id).unwrap());
    let (webcam, topic) = (at(&view, cx, "webcam"), at(&view, cx, "topic"));
    let rundown = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.project.rundown.len());
    click(cx, &format!("item {}", webcam + 1));
    // Preview: what program will be. Take it, and program is that.
    let mut now = 1.0;
    let check = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, now: &mut f64, what: &str| {
        let cued = view.read_with(cx, |s, _| s.item.unwrap());
        let in_length = view.read_with(cx, |s, _| s.project.template(&s.project.rundown[cued].template).unwrap().in_length());
        let done = *now + in_length;
        let preview = view.read_with(cx, |s, _| s.playout.after_take(&s.project, cued, &s.feeds, done, 0.0));
        view.update(cx, |s, _| s.clock.set(*now));
        cx.simulate_keystrokes("enter");
        let program = view.read_with(cx, |s, _| s.playout.scene(&s.project, &s.feeds, done, 0.0));
        assert_eq!(preview, program, "{what}");
        *now = done + 2.0;
        set_time(view, cx, *now);
        cued
    };
    let taken = check(&view, cx, &mut now, "the webcam frame");
    assert_eq!(view.read_with(cx, |s, _| s.item), Some(taken + 1), "the next item is cued");
    click(cx, &format!("item {}", topic + 1));
    check(&view, cx, &mut now, "the topic over the webcam frame");
    // Skip cues the next item without taking it.
    click(cx, "skip");
    assert_eq!(view.read_with(cx, |s, _| (s.item, s.playout.on_air().len())), (Some(topic + 2), 2));
    // Out takes out what was taken last: the topic, not the webcam frame.
    click(cx, "take-out");
    set_time(&view, cx, now + 5.0);
    assert_eq!(view.read_with(cx, |s, _| s.playout.on_air()), vec![(5, s_id(&view, cx, webcam))]);
    // At the end of the rundown nothing is cued.
    let last = rundown(&view, cx) - 1;
    click(cx, &format!("item {}", last + 1));
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |s, _| s.item), None);
    cx.simulate_keystrokes("enter");
    // With advance off, the taken item stays cued.
    click(cx, "auto-advance");
    assert!(!view.read_with(cx, |s, _| s.settings.auto_advance));
    click(cx, &format!("item {}", topic + 1));
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |s, _| s.item), Some(topic));
    // Preview alone: the cued item without what is on air.
    click(cx, "over-program");
    let (alone, wanted) = view.read_with(cx, |s, _| {
        (!s.settings.preview_over_program, crate::playout::Playout::default().after_take(&s.project, topic, &s.feeds, 0.0, 0.0).layers.len())
    });
    assert!(alone && wanted > 0);
}

fn s_id(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, ix: usize) -> u32 {
    view.read_with(cx, |s, _| s.project.rundown[ix].id)
}

#[gpui::test]
fn what_is_typed_in_a_field_shows_on_preview_and_take_puts_it_on_air(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.simulate_keystrokes("secondary-2");
    view.update(cx, |s, cx| {
        let id = s.project.templates[0].id.clone();
        s.add_item(&id, cx);
        s.add_item(&id, cx);
        s.select_item(Some(0), cx);
    });
    // Typed, not set with Enter or by leaving the field.
    type_into(cx, "field-ItemField(0)", "Ada Lovelace");
    let preview = view.read_with(cx, |s, _| s.playout.after_take(&s.design_project(), 0, &s.feeds, 10.0, 0.0));
    let shows = |scene: &crate::render::Scene, what: &str| scene.layers.iter().any(|d| matches!(&d.content, crate::render::Content::Text { text, .. } if text == what));
    assert!(shows(&preview, "Ada Lovelace"), "Preview shows it as it is typed");
    assert!(view.read_with(cx, |s, _| s.preview_stale), "and is drawn again");
    click(cx, "take");
    let (fields, on_air, cued) = view.read_with(cx, |s, _| (s.project.rundown.iter().map(|i| i.fields.get("Name").cloned()).collect::<Vec<_>>(), s.playout.on_air(), s.item));
    assert_eq!(fields[0].as_deref(), Some("Ada Lovelace"), "Take keeps it");
    assert_ne!(fields[1].as_deref(), Some("Ada Lovelace"), "and not in the item cued next");
    assert_eq!((on_air.len(), cued), (1, Some(1)));
    let program = view.read_with(cx, |s, _| s.playout.scene(&s.project, &s.feeds, 10.0, 0.0));
    assert!(shows(&program, "Ada Lovelace"), "Program has what Preview showed");
    // The field shows the item now cued, and leaving it changes nothing.
    cx.run_until_parked();
    click(cx, "item 2");
    let fields = view.read_with(cx, |s, _| s.project.rundown.iter().map(|i| i.fields.get("Name").cloned()).collect::<Vec<_>>());
    assert_ne!(fields[1].as_deref(), Some("Ada Lovelace"), "the typed text stays with its own item");
}

#[gpui::test]
fn the_title_bar_and_window_name_the_app_and_the_project(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    cx.run_until_parked();
    let name = cx.debug_bounds("project-name").expect("the project's name in the title bar");
    let bar = cx.debug_bounds("title-bar-name").expect("the app's name in the title bar");
    assert!(bar.origin.x < name.origin.x && (bar.center().y - name.center().y).abs() < gpui::px(2.), "the app's name, then the project's, on one line");
    assert_eq!(view.read_with(cx, |s, _| s.window_title.clone()), "Untitled - Airsplice Graphics");
}

#[gpui::test]
fn a_live_items_edits_wait_for_update_which_changes_it_in_place(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.simulate_keystrokes("secondary-2");
    view.update(cx, |s, cx| {
        let id = s.project.templates[0].id.clone();
        s.add_item(&id, cx);
        s.set_settings(cx, |m| m.auto_advance = false);
    });
    let shows = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, what: &str| {
        view.read_with(cx, |s, _| s.playout.scene(&s.project, &s.feeds, 10.0, 0.0).layers.iter().any(|d| matches!(&d.content, crate::render::Content::Text { text, .. } if text == what)))
    };
    type_into(cx, "field-ItemField(0)", "Ada");
    click(cx, "take");
    assert!(shows(&view, cx, "Ada"));
    // (GPUI keeps a selector's bounds once drawn, so what drives the tag
    // is checked when it should be gone.)
    assert!(!view.read_with(cx, |s, _| s.can_update(0)), "nothing to update");
    // Typed into while on air: Preview has it, program does not.
    type_into(cx, "field-ItemField(0)", "Grace");
    cx.run_until_parked();
    assert!(shows(&view, cx, "Ada") && !shows(&view, cx, "Grace"), "program keeps what was taken");
    let preview = view.read_with(cx, |s, _| s.playout.after_take(&s.design_project(), 0, &s.feeds, 10.0, 0.0));
    assert!(preview.layers.iter().any(|d| matches!(&d.content, crate::render::Content::Text { text, .. } if text == "Grace")), "Preview shows it updated");
    assert!(cx.debug_bounds("item 1 changed").is_some(), "the row says it has changed");
    let (button, field, take) = (cx.debug_bounds("update").expect("Update Live"), cx.debug_bounds("field-ItemField(0)").unwrap(), cx.debug_bounds("take").unwrap());
    assert!(button.origin.y > field.origin.y && button.right() <= field.right() + gpui::px(1.) && button.origin.x > take.right(), "under the fields, not with Take");
    let taken = view.read_with(cx, |s, _| s.playout.phase(s.project.rundown[0].id, 10.0));
    // Cmd-U while still typing.
    cx.simulate_keystrokes(&secondary("u"));
    cx.run_until_parked();
    assert!(shows(&view, cx, "Grace"), "Update puts it on air");
    assert_eq!(view.read_with(cx, |s, _| s.playout.phase(s.project.rundown[0].id, 10.0)), taken, "in place, not played in again");
    assert!(!view.read_with(cx, |s, _| s.can_update(0)), "nothing left to update");
    assert_eq!(view.read_with(cx, |s, _| s.project.rundown[0].fields["Name"].clone()), "Grace", "and the item keeps it");
}


#[gpui::test]
fn out_after_steps_between_stays_on_and_seconds_and_zero_means_stays_on(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.simulate_keystrokes("secondary-2");
    view.update(cx, |s, cx| {
        let id = s.project.templates[0].id.clone();
        s.add_item(&id, cx);
    });
    let hold = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| (s.project.rundown[0].hold, s.field_text(Field::ItemHold)));
    click(cx, "field-ItemHold");
    cx.simulate_keystrokes("down");
    assert_eq!(hold(&view, cx), (None, String::new()), "down from Stays on stays there, never -1");
    cx.simulate_keystrokes("up");
    assert_eq!(hold(&view, cx), (Some(1.0), "1".into()), "up from Stays on is 1 second");
    cx.simulate_keystrokes("up");
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("down");
    assert_eq!(hold(&view, cx), (None, String::new()), "down from 1 is Stays on");
    type_into(cx, "field-ItemHold", "8");
    cx.simulate_keystrokes("enter");
    assert_eq!(hold(&view, cx), (Some(8.0), "8".into()));
    type_into(cx, "field-ItemHold", "0");
    cx.simulate_keystrokes("enter");
    assert_eq!(hold(&view, cx), (None, String::new()), "0 is Stays on");
    // Steppers elsewhere stop at their range too: the layer stays at 1.
    click(cx, "field-ItemLayer");
    cx.simulate_keystrokes("down");
    assert_eq!(view.read_with(cx, |s, _| (s.project.rundown[0].layer, s.field_text(Field::ItemLayer), s.invalid)), (1, "1".into(), None));
}


#[gpui::test]
fn a_name_layer_or_out_time_typed_is_kept_when_another_item_is_cued_or_taken(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.simulate_keystrokes("secondary-2");
    view.update(cx, |s, cx| {
        let id = s.project.templates[0].id.clone();
        s.add_item(&id, cx);
        s.add_item(&id, cx);
        s.select_item(Some(0), cx);
    });
    let names = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.project.rundown.iter().map(|i| i.name.clone()).collect::<Vec<_>>());
    let before = names(&view, cx);
    // Typed, then another row clicked: no Enter, and rows take no focus.
    type_into(cx, "field-ItemName", "Guest");
    click(cx, "item 2");
    assert_eq!(names(&view, cx), vec!["Guest".to_string(), before[1].clone()], "kept for its own item only");
    // Typed, then Take.
    type_into(cx, "field-ItemName", "Host");
    type_into(cx, "field-ItemLayer", "3");
    click(cx, "take");
    let (names, layer) = view.read_with(cx, |s, _| (s.project.rundown.iter().map(|i| i.name.clone()).collect::<Vec<_>>(), s.project.rundown[1].layer));
    assert_eq!((names, layer), (vec!["Guest".to_string(), "Host".to_string()], 3));
    assert_eq!(view.read_with(cx, |s, _| s.playout.on_air()), vec![(3, s_id(&view, cx, 1))], "taken on the layer typed");
}

#[gpui::test]
fn preview_and_program_sit_side_by_side_or_top_and_bottom_as_set(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    cx.simulate_keystrokes("secondary-2");
    let arranged = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let (p, q) = (cx.debug_bounds("preview").unwrap(), cx.debug_bounds("program").unwrap());
        assert!(p.size.width > gpui::px(100.) && q.size.width > gpui::px(100.));
        if p.origin.y == q.origin.y && p.right() <= q.origin.x {
            "side by side"
        } else if p.origin.x == q.origin.x && p.bottom() <= q.origin.y {
            "top and bottom"
        } else {
            panic!("neither: {p:?} {q:?}")
        }
    };
    for (button, want) in [("monitors-TopAndBottom", "top and bottom"), ("monitors-SideBySide", "side by side"), ("monitors-TopAndBottom", "top and bottom")] {
        view.update(cx, |s, cx| {
            s.settings_open = true;
            cx.notify();
        });
        click(cx, button);
        view.update(cx, |s, cx| {
            s.settings_open = false;
            cx.notify();
        });
        assert_eq!(arranged(cx), want, "{button}");
    }
    assert_eq!(view.read_with(cx, |s, _| s.settings.monitors), Monitors::TopAndBottom, "kept in the settings");
}


#[gpui::test]
fn side_by_side_monitors_sit_near_the_top(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        s.set_settings(cx, |m| m.monitors = Monitors::SideBySide);
    });
    cx.simulate_keystrokes("secondary-2");
    cx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(1000.)));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let (bar, preview, controls) = (cx.debug_bounds("title-bar-name").unwrap(), cx.debug_bounds("preview").unwrap(), cx.debug_bounds("playout-controls").unwrap());
    // The title bar is 38 high: preview starts under it, near the top.
    assert!(preview.origin.y - bar.origin.y < gpui::px(90.), "near the top: {preview:?}");
    assert!(controls.origin.y > preview.bottom() && controls.origin.y - preview.bottom() < gpui::px(40.), "the controls just under them");
}

#[gpui::test]
fn an_animation_ends_on_its_last_frame_however_late_the_tick(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    // A shape fading in over a blank template: no text, so no fonts.
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("shape", cx);
        s.set_motion(Way::In, crate::graphic::Motion::Fade, cx);
        let id = s.current_template().unwrap().id.clone();
        s.add_item(&id, cx);
    });
    let (length, id) = view.read_with(cx, |s, _| {
        let t = s.current_template().unwrap();
        (t.in_length(), t.id.clone())
    });
    let ix = view.read_with(cx, |s, _| s.project.rundown.iter().position(|i| i.template == id).unwrap());
    assert!(length > 0.0, "{id} comes in");
    view.update(cx, |s, cx| {
        s.clock.set(1.0);
        s.take_item(ix, cx);
    });
    // Ticks while it moves, then one long after its end with none between.
    set_time(&view, cx, 1.0 + length / 2.0);
    let end = 1.0 + length + 3.0;
    let (finished, midway) = view.read_with(cx, |s, _| {
        let mut r = crate::render::Renderer::new();
        let (w, h) = (s.project.width, s.project.height);
        (r.render(&s.playout.scene(&s.project, &s.feeds, end, 0.0), w, h), r.render(&s.playout.scene(&s.project, &s.feeds, 1.0 + length / 2.0, 0.0), w, h))
    });
    assert!(finished.bgra != midway.bgra, "the end differs from the middle");
    set_time(&view, cx, end);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while view.read_with(cx, |s, _| s.program.as_ref().is_none_or(|(p, _)| p.bgra != finished.bgra)) {
        assert!(std::time::Instant::now() < deadline, "the finished picture was never drawn");
        std::thread::sleep(Duration::from_millis(10));
        set_time(&view, cx, end);
    }
}

#[gpui::test]
fn a_remotes_take_goes_to_air_and_is_drawn_with_the_window_never_ticking(cx: &mut gpui::TestAppContext) {
    use crate::remote::Command;
    let (view, cx) = studio(cx, no_outputs);
    // A shape fading in over a blank template: no text, so no fonts.
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("shape", cx);
        s.set_motion(Way::In, crate::graphic::Motion::Fade, cx);
        // A remote can only set a field the template has.
        let t = s.template.clone().unwrap();
        s.edit_project(cx, |p| p.templates.iter_mut().find(|x| x.id == t).unwrap().fields.push(crate::graphic::FieldDef { name: "Name".into(), default: String::new(), other: Default::default() }));
        let id = s.current_template().unwrap().id.clone();
        s.add_item(&id, cx);
        s.add_item(&id, cx);
        s.select_item(Some(0), cx);
    });
    let length = view.read_with(cx, |s, _| s.current_template().unwrap().in_length());
    // What a listener does with a remote's messages, on its own thread:
    // a value set, the cued entry taken. The window is not told and does
    // not tick; only the clock moves on, to the animation's end.
    let (stage, clock) = view.read_with(cx, |s, _| (s.stage.clone(), s.clock.clone()));
    let end = 5.0 + length + 1.0;
    std::thread::spawn(move || {
        clock.set(5.0);
        stage.command(Command::Set { entry: 1, field: "Name".into(), value: "Ada".into() });
        stage.command(Command::Next);
        clock.set(end);
    })
    .join()
    .unwrap();
    assert!(view.read_with(cx, |s, _| s.playout.is_empty() && s.item == Some(0)), "the window has not looked yet");
    // The picture as it is once the shape is fully in reaches the engine.
    let finished = view.read_with(cx, |s, _| {
        let mut on_air = Playout::default();
        on_air.take(&s.project, 0, 5.0);
        crate::render::Renderer::new().render(&on_air.scene(&s.project, &s.feeds, end, 0.0), s.project.width, s.project.height)
    });
    assert!(finished.bgra.iter().any(|b| *b != 0), "something is drawn");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while view.read_with(cx, |s, _| s.engine.latest().is_none_or(|p| p.bgra != finished.bgra)) {
        assert!(std::time::Instant::now() < deadline, "the take was never drawn");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(view.read_with(cx, |s, _| s.playout.is_empty() && s.program.as_ref().is_none_or(|(p, _)| p.bgra != finished.bgra)), "and the window still has not looked");
    // At its next tick the window catches up: what is on air, the next
    // entry cued, and the value the remote set, in the project.
    set_time(&view, cx, end);
    let (on_air, cued, name, dirty) = view.read_with(cx, |s, cx| (s.playout.on_air(), s.item, s.project.rundown[0].fields.get("Name").cloned(), s.doc(cx).dirty));
    assert_eq!((on_air.len(), cued, name.as_deref(), dirty), (1, Some(1), Some("Ada"), true));
    assert!(view.read_with(cx, |s, _| s.program.as_ref().is_some_and(|(p, _)| p.bgra == finished.bgra)), "and its program monitor shows the picture");
}

#[gpui::test]
fn kept_files_that_were_set_aside_are_said_in_the_status_bar(cx: &mut gpui::TestAppContext) {
    let dir = std::env::temp_dir().join(format!("airsplice-graphics-set-aside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("working.json"), r#"{"project": {"width": 12"#).unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"version": 2}"#).unwrap();
    let (view, cx) = studio_keeping(cx, Some(dir.clone()), no_outputs);
    let (text, problem) = view.read_with(cx, |s, _| s.notice.clone()).expect("a notice");
    assert!(problem);
    assert!(text.starts_with("The project kept from last time was not opened (") && text.contains("; it is set aside as working.rejected.json. This computer's settings file was not opened (") && text.ends_with("; it is set aside as settings.rejected.json"), "{text}");
    // The window starts from an empty project, and the file it could not
    // read is beside where it was.
    assert!(view.read_with(cx, |s, cx| *s.project == crate::graphic::Project::default() && s.doc(cx).file.is_none()));
    assert!(dir.join("working.rejected.json").exists() && dir.join("settings.rejected.json").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn the_preview_and_the_designer_are_the_picture_that_goes_to_air(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    // A lower third with its text, a gradient and a shadow: fonts and all.
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::LowerThird, cx);
        let id = s.template.clone().unwrap();
        s.add_item(&id, cx);
        s.toggle_shadow(cx);
    });
    let ix = 0;
    // Preview of the item, cued and not taken, over an empty program.
    cx.simulate_keystrokes(&secondary("2"));
    view.update(cx, |s, cx| s.select_item(Some(ix), cx));
    settle(&view, cx, 1.0);
    let preview = view.read_with(cx, |s, _| s.engine.shown(Shown::Preview).map(|(_, p)| p)).expect("a preview");
    // Taken, and long past its animation: the picture air gets. The clock
    // stands, so once nothing moves nothing more is drawn: the picture
    // that stays is the one at 30 s.
    view.update(cx, |s, cx| s.take_item(ix, cx));
    view.update(cx, |s, _| s.clock.set(30.0));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut last: Option<(Arc<Picture>, std::time::Instant)> = None;
    let on_air = loop {
        assert!(std::time::Instant::now() < deadline, "air never settled");
        std::thread::sleep(Duration::from_millis(5));
        let Some(p) = view.read_with(cx, |s, _| s.engine.latest()) else { continue };
        match &last {
            Some((q, since)) if Arc::ptr_eq(q, &p) => {
                if since.elapsed() > Duration::from_millis(200) {
                    break p;
                }
            }
            _ => last = Some((p, std::time::Instant::now())),
        }
    };
    assert_eq!((on_air.width, on_air.height), (preview.width, preview.height));
    assert!(on_air.bgra == preview.bgra, "preview and air differ");
    // The designer shows the template as air shows it with the item's
    // values in.
    cx.simulate_keystrokes(&secondary("1"));
    settle(&view, cx, 30.0);
    let design = view.read_with(cx, |s, _| s.engine.shown(Shown::Design).map(|(_, p)| p)).expect("the designer's picture");
    assert!(design.bgra == on_air.bgra, "the designer and air differ");
}

#[gpui::test]
fn a_tick_with_nothing_new_does_not_say_the_show_changed(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::LowerThird, cx));
    settle(&view, cx, 0.1);
    // The window is drawn again whenever the show says it changed, and the
    // tick runs sixty times a second: an idle one must say nothing.
    let said = std::rc::Rc::new(std::cell::Cell::new(0));
    let show = view.read_with(cx, |s, _| s.show.clone());
    let _watch = cx.update(|_, cx| cx.observe(&show, { let said = said.clone(); move |_, _| said.set(said.get() + 1) }));
    for _ in 0..5 {
        view.update_in(cx, |s, window, cx| s.tick(window, cx));
        cx.run_until_parked();
    }
    assert_eq!(said.get(), 0, "idle ticks said the show changed");
    // An edit is said.
    view.update(cx, |s, cx| s.new_template(crate::graphic::presets::Preset::Blank, cx));
    cx.run_until_parked();
    assert!(said.get() > 0);
}

/// A blank template with two shapes: "Shape" (layer 0), which fades in
/// over half a second, and "Shape 2" above it (layer 1), which cuts.
/// Shape is the one selected.
fn two_shapes(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext) {
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("shape", cx);
        s.set_motion(Way::In, crate::graphic::Motion::Fade, cx);
        s.add_layer("shape", cx);
        // Beside the first, not over it.
        s.edit_template(cx, |t| {
            t.layers[0].frame = crate::graphic::Frame { x: 100.0, y: 100.0, w: 400.0, h: 200.0 };
            t.layers[1].frame = crate::graphic::Frame { x: 900.0, y: 600.0, w: 400.0, h: 200.0 };
        });
        s.select_layer(Some(0), false, cx);
    });
    cx.run_until_parked();
}

/// How many window pixels a second is on the timeline's ruler.
fn pixels_a_second(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext) -> f32 {
    let ruler = cx.debug_bounds("timeline-ruler").expect("the timeline's ruler");
    f32::from(ruler.size.width) / view.read_with(cx, |s, _| s.timeline_spans().unwrap().total()) as f32
}

/// A point on the timeline's ruler: where the rehearsal's moment `t` is.
fn on_ruler(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, t: f64) -> gpui::Point<gpui::Pixels> {
    let ruler = cx.debug_bounds("timeline-ruler").expect("the timeline's ruler");
    let along = view.read_with(cx, |s, _| s.timeline_spans().unwrap().place_of(t)) as f32;
    gpui::point(ruler.origin.x + ruler.size.width * along, ruler.center().y)
}

fn across(by: f32) -> gpui::Point<gpui::Pixels> {
    gpui::point(gpui::px(by), gpui::px(0.))
}

#[gpui::test]
fn the_timeline_lists_the_layers_and_selects_with_the_layers_list(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    two_shapes(&view, cx);
    // A row for each layer under the canvas, the top layer first as in
    // the layers list, on the ruler's own width.
    let (canvas, ruler) = (cx.debug_bounds("canvas").unwrap(), cx.debug_bounds("timeline-ruler").expect("the ruler"));
    let (top, bottom) = (cx.debug_bounds("timeline-row-1").expect("the top layer's row"), cx.debug_bounds("timeline-row-0").expect("the bottom layer's row"));
    assert!(ruler.origin.y > canvas.bottom() && top.origin.y >= ruler.bottom() && bottom.origin.y >= top.bottom(), "{canvas:?} {ruler:?} {top:?} {bottom:?}");
    assert!(cx.debug_bounds("layer 1").unwrap().origin.y < cx.debug_bounds("layer 0").unwrap().origin.y, "as the layers list has them");
    assert!((top.right() - ruler.right()).abs() < gpui::px(1.), "rows end where the ruler does");
    // The fade is a bar with an edge to drag; the cuts are marks.
    let (fade, cut) = (cx.debug_bounds("timeline-bar-0-In").expect("the fade"), cx.debug_bounds("timeline-bar-1-In").expect("the cut"));
    let k = pixels_a_second(&view, cx);
    assert!((f32::from(fade.size.width) - 0.5 * k).abs() < 1.5 && (fade.origin.x - ruler.origin.x).abs() < gpui::px(1.), "half a second from the start: {fade:?}");
    assert!(cut.size.width < gpui::px(8.) && cx.debug_bounds("timeline-edge-0-In").is_some() && cx.debug_bounds("timeline-edge-1-In").is_none());
    assert!(cx.debug_bounds("timeline-bar-0-On").is_none(), "nothing on air yet");
    // The out is drawn after the hold, timed from the take-out.
    let out = cx.debug_bounds("timeline-bar-0-Out").expect("the out");
    let spans = view.read_with(cx, |s, _| s.timeline_spans().unwrap());
    assert_eq!((spans.in_length, spans.on_length, spans.out_length), (0.5, 1.0, 0.0));
    assert!(f32::from(out.center().x - ruler.origin.x) > 1.5 * k, "{out:?}");
    // A row's name selects its layer, and the layers list selects the row's.
    let name = gpui::point(top.origin.x + gpui::px(40.), top.center().y);
    press(cx, name, 1, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.layer), Some(1));
    click(cx, "layer 0");
    assert_eq!(view.read_with(cx, |s, _| s.layer), Some(0));
    // Folded, only its heading is left, and the canvas has the room.
    click(cx, "timeline-toggle");
    assert!(!view.read_with(cx, |s, _| s.timeline.open));
    assert!(cx.debug_bounds("canvas").unwrap().size.height >= canvas.size.height && cx.debug_bounds("timeline-toggle").is_some());
    click(cx, "timeline-toggle");
    assert!(view.read_with(cx, |s, _| s.timeline.open) && cx.debug_bounds("timeline-row-0").is_some());
    // Its top edge makes it taller.
    let edge = cx.debug_bounds("splitter-Timeline").expect("the timeline's edge").center();
    drag(cx, edge, edge - gpui::point(gpui::px(0.), gpui::px(50.)), Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.settings.panes.timeline), Panes::default().timeline + 50.0);
}

#[gpui::test]
fn a_timeline_bar_is_dragged_to_delay_it_and_by_its_edge_to_lengthen_it(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    two_shapes(&view, cx);
    // The cutting layer is the one selected: a bar's drag selects its own.
    view.update(cx, |s, cx| s.select_layer(Some(1), false, cx));
    cx.run_until_parked();
    let fade = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.current_template().unwrap().layers[0].animate_in);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // By its body: later by what it was dragged, to the nearest 0.05 s.
    let at = cx.debug_bounds("timeline-bar-0-In").unwrap().center();
    let k = pixels_a_second(&view, cx);
    drag(cx, at, at + across(0.21 * k), Modifiers::none());
    let a = fade(&view, cx);
    assert!(near(a.delay, 0.2) && near(a.duration, 0.5), "{a:?}");
    assert_eq!(view.read_with(cx, |s, _| (s.layer, s.timeline.grab, s.preview.clone())), (Some(0), None, None));
    assert_eq!(view.read_with(cx, |s, _| s.field_text(Field::Delay(Way::In))), "0.2", "the inspector has the same");
    // The bar is where it was put, on a ruler that is now that much longer.
    let (ruler, moved, k) = (cx.debug_bounds("timeline-ruler").unwrap(), cx.debug_bounds("timeline-bar-0-In").unwrap(), pixels_a_second(&view, cx));
    assert!((f32::from(moved.origin.x - ruler.origin.x) - 0.2 * k).abs() < 1.5 && (f32::from(moved.size.width) - 0.5 * k).abs() < 1.5, "{moved:?}");
    // One step to undo.
    cx.simulate_keystrokes(&secondary("z"));
    assert!(near(fade(&view, cx).delay, 0.0), "{:?}", fade(&view, cx));
    cx.simulate_keystrokes(&secondary("shift-z"));
    assert!(near(fade(&view, cx).delay, 0.2));
    // Shift lets go of the 0.05 s steps; and it stops at the take.
    let (at, k) = (cx.debug_bounds("timeline-bar-0-In").unwrap().center(), pixels_a_second(&view, cx));
    drag(cx, at, at + across(0.13 * k), Modifiers::shift());
    assert!(near(fade(&view, cx).delay, 0.33), "{:?}", fade(&view, cx));
    let at = cx.debug_bounds("timeline-bar-0-In").unwrap().center();
    drag(cx, at, at - across(0.6 * k), Modifiers::none());
    assert!(near(fade(&view, cx).delay, 0.0));
    // By its right edge: longer, and one step to undo.
    let (edge, k) = (cx.debug_bounds("timeline-edge-0-In").unwrap().center(), pixels_a_second(&view, cx));
    drag(cx, edge, edge + across(0.3 * k), Modifiers::none());
    let a = fade(&view, cx);
    assert!(near(a.duration, 0.8) && near(a.delay, 0.0), "{a:?}");
    assert_eq!(view.read_with(cx, |s, _| s.current_template().unwrap().in_length()), 0.8);
    cx.simulate_keystrokes(&secondary("z"));
    assert!(near(fade(&view, cx).duration, 0.5));
    // Never to nothing: there would be no bar left to take hold of.
    let (edge, k) = (cx.debug_bounds("timeline-edge-0-In").unwrap().center(), pixels_a_second(&view, cx));
    drag(cx, edge, edge - across(0.7 * k), Modifiers::none());
    assert!(near(fade(&view, cx).duration, 0.05), "{:?}", fade(&view, cx));
    // Half way through a drag the project is as it was, and the ruler
    // stands still under the bar.
    let ruler = view.read_with(cx, |s, _| s.timeline_spans().unwrap());
    let (edge, k) = (cx.debug_bounds("timeline-edge-0-In").unwrap().center(), pixels_a_second(&view, cx));
    cx.simulate_mouse_move(edge, None, Modifiers::none());
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: edge, modifiers: Modifiers::none(), click_count: 1, first_mouse: false });
    cx.simulate_mouse_move(edge + across(1.0 * k), Some(gpui::MouseButton::Left), Modifiers::none());
    cx.run_until_parked();
    assert!(near(fade(&view, cx).duration, 0.05), "not yet in the project");
    assert_eq!(view.read_with(cx, |s, _| (s.timeline_spans().unwrap(), s.design_project().templates[0].layers[0].animate_in.duration)), (ruler, 1.05));
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: edge + across(1.0 * k), modifiers: Modifiers::none(), click_count: 1 });
    cx.run_until_parked();
    assert!(near(fade(&view, cx).duration, 1.05) && view.read_with(cx, |s, _| s.timeline_spans().unwrap().in_length) == 1.05);
    // A cut's mark is dragged to delay it.
    let (at, k) = (cx.debug_bounds("timeline-bar-1-Out").expect("the top layer's out").center(), pixels_a_second(&view, cx));
    drag(cx, at, at + across(0.25 * k), Modifiers::none());
    let out = view.read_with(cx, |s, _| s.current_template().unwrap().layers[1].animate_out);
    assert!(near(out.delay, 0.25) && out.kind == crate::graphic::Motion::Cut && view.read_with(cx, |s, _| s.layer) == Some(1), "{out:?}");
}

#[gpui::test]
fn the_on_air_animation_is_set_in_the_inspector_and_dragged_in_the_timeline(cx: &mut gpui::TestAppContext) {
    use crate::graphic::{Cycle, Easing, Repeat, Rhythm};
    let (view, cx) = studio(cx, no_outputs);
    two_shapes(&view, cx);
    let on = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.current_template().unwrap().layers[0].animate_on);
    // Its dropdown sits with In and Out; with none picked, nothing more.
    assert!(cx.debug_bounds("pick-Rhythm").is_some() && cx.debug_bounds("field-OnPeriod").is_none());
    // Picked, it starts with the usual amount and two seconds, looping.
    view.update(cx, |s, cx| s.picked(Pick::Rhythm, "1", cx));
    cx.run_until_parked();
    assert_eq!(on(&view, cx), Cycle { kind: Rhythm::Pulse, amount: 0.05, period: 2.0, delay: 0.0, easing: Easing::EaseInOut, repeat: Repeat::Loop });
    for control in ["field-OnAmount", "field-OnPeriod", "field-OnDelay", "pick-OnEasing", "pick-Repeat"] {
        assert!(cx.debug_bounds(control).is_some(), "{control} is not shown");
    }
    assert_eq!(view.read_with(cx, |s, _| (s.field_text(Field::OnAmount), s.field_text(Field::OnPeriod))), ("5".to_string(), "2".to_string()));
    // Typed, as the others are, and undone as they are.
    type_into(cx, "field-OnPeriod", "1.5");
    cx.simulate_keystrokes("enter");
    type_into(cx, "field-OnAmount", "12");
    cx.simulate_keystrokes("enter");
    type_into(cx, "field-OnDelay", "0.25");
    cx.simulate_keystrokes("enter");
    let c = on(&view, cx);
    assert!((c.period, c.delay) == (1.5, 0.25) && (c.amount - 0.12).abs() < 1e-6, "{c:?}");
    cx.simulate_keystrokes(&secondary("z"));
    assert_eq!(on(&view, cx).delay, 0.0);
    view.update(cx, |s, cx| {
        s.picked(Pick::OnEasing, "Linear", cx);
        s.picked(Pick::Repeat, "Once", cx);
    });
    assert_eq!((on(&view, cx).easing, on(&view, cx).repeat), (Easing::Linear, Repeat::Once));
    // A sway is in pixels: the amount starts again, in its own field.
    view.update(cx, |s, cx| s.picked(Pick::Rhythm, "3", cx));
    cx.run_until_parked();
    assert_eq!((on(&view, cx).kind, on(&view, cx).amount, on(&view, cx).period), (Rhythm::Sway, 20.0, 1.5));
    assert!(cx.debug_bounds("field-OnDistance").is_some());
    type_into(cx, "field-OnDistance", "-40");
    cx.simulate_keystrokes("enter");
    assert_eq!(on(&view, cx).amount, -40.0);
    // The timeline has its bar: from when the layer is in (its fade is
    // half a second), one period long, and the hold has grown to show it.
    let (ruler, bar) = (cx.debug_bounds("timeline-ruler").unwrap(), cx.debug_bounds("timeline-bar-0-On").expect("the on-air bar"));
    let k = pixels_a_second(&view, cx);
    assert!((f32::from(bar.origin.x - ruler.origin.x) - 0.5 * k).abs() < 1.5 && (f32::from(bar.size.width) - 1.5 * k).abs() < 1.5, "{bar:?}");
    assert_eq!(view.read_with(cx, |s, _| s.timeline_spans().unwrap().on_length), 1.5);
    // Dragged by its body it starts later; by its edge it takes longer.
    drag(cx, bar.center(), bar.center() + across(0.3 * k), Modifiers::none());
    assert!((on(&view, cx).delay - 0.3).abs() < 1e-9 && on(&view, cx).period == 1.5, "{:?}", on(&view, cx));
    let (edge, k) = (cx.debug_bounds("timeline-edge-0-On").unwrap().center(), pixels_a_second(&view, cx));
    drag(cx, edge, edge + across(0.5 * k), Modifiers::none());
    assert!((on(&view, cx).period - 2.0).abs() < 1e-9, "{:?}", on(&view, cx));
    assert_eq!(view.read_with(cx, |s, _| s.field_text(Field::OnPeriod)), "2", "the inspector has the same");
    cx.simulate_keystrokes(&secondary("z"));
    assert_eq!(on(&view, cx).period, 1.5);
    // None again: the file's key goes with it.
    view.update(cx, |s, cx| s.picked(Pick::Rhythm, "0", cx));
    cx.run_until_parked();
    assert!(!serde_json::to_string(&view.read_with(cx, |s, _| s.current_template().unwrap().layers[0].clone())).unwrap().contains(r#""on""#));
}

#[gpui::test]
fn the_timelines_playhead_shows_its_moment_on_the_canvas(cx: &mut gpui::TestAppContext) {
    use crate::graphic::{Cycle, Repeat, Rhythm};
    let (view, cx) = studio(cx, no_outputs);
    two_shapes(&view, cx);
    // The fading shape also fades out, and bobs while it is on.
    view.update(cx, |s, cx| {
        s.set_motion(Way::Out, crate::graphic::Motion::Fade, cx);
        s.edit_layer(cx, |l| l.animate_on = Cycle { kind: Rhythm::Bob, amount: 200.0, period: 1.0, repeat: Repeat::Loop, ..Cycle::default() });
    });
    settle(&view, cx, 10.0);
    let spans = view.read_with(cx, |s, _| s.timeline_spans().unwrap());
    assert_eq!((spans.in_length, spans.on_length, spans.out_length, spans.length()), (0.5, 1.0, 0.5, 2.0));
    assert_eq!(view.read_with(cx, |s, _| s.rehearsal), None, "at rest");
    // The picture the canvas shows, and the template at a moment.
    let shown = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| {
        settle(view, cx, 10.0);
        view.read_with(cx, |s, _| s.engine.shown(Shown::Design).expect("the designer's picture").1.bgra.clone())
    };
    let moment = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, t: f64| {
        view.read_with(cx, |s, _| {
            let scene = Playout::rehearse(&s.project, s.template.as_deref().unwrap(), None, &s.feeds, t, 0.0);
            renderer().render(&scene, s.project.width, s.project.height).bgra
        })
    };
    let rest = shown(&view, cx);
    let at = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.rehearsal_time().expect("a moment is shown"));
    // A press on the ruler puts the playhead there: half way through the fade.
    let p = on_ruler(&view, cx, 0.25);
    press(cx, p, 1, Modifiers::none());
    assert!((at(&view, cx) - 0.25).abs() < 0.01 && matches!(view.read_with(cx, |s, _| s.rehearsal), Some(Rehearsal::At(_))), "{}", at(&view, cx));
    assert_eq!(spans.says(0.25), "In 0.25 s");
    let fading = shown(&view, cx);
    let t = at(&view, cx);
    assert!(fading != rest && fading == moment(&view, cx, t), "the canvas shows the fade half done");
    // Dragged along, it goes on to the hold, where the bob is.
    let q = on_ruler(&view, cx, 0.75);
    drag(cx, p, q, Modifiers::none());
    assert!((at(&view, cx) - 0.75).abs() < 0.01 && view.read_with(cx, |s, _| s.timeline.grab.is_none()));
    assert_eq!(spans.says(0.75), "On air 0.25 s");
    let bobbing = shown(&view, cx);
    let t = at(&view, cx);
    assert!(bobbing != rest && bobbing != fading && bobbing == moment(&view, cx, t), "and the canvas shows the bob");
    // Past the break the time is counted again from the take-out.
    let r = on_ruler(&view, cx, 1.75);
    press(cx, r, 1, Modifiers::none());
    assert!((at(&view, cx) - 1.75).abs() < 0.01, "{}", at(&view, cx));
    assert_eq!(spans.says(1.75), "Out 0.25 s");
    let t = at(&view, cx);
    assert!(shown(&view, cx) == moment(&view, cx, t));
    assert!(view.read_with(cx, |s, _| s.playout.is_empty() && s.engine.latest().is_none_or(|p| p.bgra.iter().all(|b| *b == 0))), "none of it on air");
    // Play goes on from the playhead to the end, then the canvas is at rest.
    click(cx, "timeline-play");
    assert!(matches!(view.read_with(cx, |s, _| s.rehearsal), Some(Rehearsal::Playing { .. })));
    set_time(&view, cx, 10.1);
    assert!((at(&view, cx) - 1.85).abs() < 0.01, "{}", at(&view, cx));
    // Stopped, it holds where it had got to; Space plays and holds too.
    click(cx, "timeline-play");
    assert!(matches!(view.read_with(cx, |s, _| s.rehearsal), Some(Rehearsal::At(t)) if (t - 1.85).abs() < 0.01));
    cx.simulate_keystrokes("space");
    assert!(matches!(view.read_with(cx, |s, _| s.rehearsal), Some(Rehearsal::Playing { .. })));
    set_time(&view, cx, 10.4);
    assert_eq!(view.read_with(cx, |s, _| s.rehearsal), None, "played out");
    assert!(shown(&view, cx) == rest);
    // The inspector's Play still plays it all from the start, and stops it.
    view.update_in(cx, |s, window, cx| s.preview_animation(&PreviewAnimation, window, cx));
    set_time(&view, cx, 10.2);
    assert!((at(&view, cx) - 0.2).abs() < 0.01 && matches!(view.read_with(cx, |s, _| s.rehearsal), Some(Rehearsal::Playing { .. })));
    view.update_in(cx, |s, window, cx| s.preview_animation(&PreviewAnimation, window, cx));
    assert_eq!(view.read_with(cx, |s, _| s.rehearsal), None);
    // A held moment is let go by a press on the canvas: layers are
    // moved where they were put.
    press(cx, p, 1, Modifiers::none());
    assert!(view.read_with(cx, |s, _| s.rehearsal.is_some()));
    let on = on_canvas(&view, cx, 5.0, 5.0);
    press(cx, on, 1, Modifiers::none());
    assert_eq!(view.read_with(cx, |s, _| s.rehearsal), None);
}

#[gpui::test]
fn letter_spacing_is_typed_and_capitals_switched_for_text(cx: &mut gpui::TestAppContext) {
    use crate::graphic::Case;
    let (view, cx) = studio(cx, no_outputs);
    // A shape has no letters to space. (Looked for before any text is
    // shown: the test window remembers where a control last was.)
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("rectangle", cx);
    });
    set_time(&view, cx, 0.1);
    assert!(cx.debug_bounds("field-LayerName").is_some() && cx.debug_bounds("field-Tracking").is_none() && cx.debug_bounds("case-capitals").is_none());
    view.update(cx, |s, cx| {
        s.delete_selected_layers(cx);
        s.add_layer("text", cx);
    });
    let style = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.current_style().map(|st| (st.tracking, st.case)).unwrap());
    assert_eq!(style(&view, cx), (0.0, Case::AsTyped));
    type_into(cx, "field-Tracking", "80");
    assert_eq!(view.read_with(cx, |s, _| s.preview.clone()), Some((Field::Tracking, "80".into())), "the canvas shows it");
    cx.simulate_keystrokes("enter");
    assert_eq!(style(&view, cx).0, 80.0);
    // Closer than the font sets them: less than nothing.
    type_into(cx, "field-Tracking", "-20");
    cx.simulate_keystrokes("enter");
    assert_eq!(style(&view, cx).0, -20.0);
    // Not a number, or more than can be read: refused, the field marked.
    for bad in ["wide", "5000"] {
        type_into(cx, "field-Tracking", bad);
        cx.simulate_keystrokes("enter");
        assert_eq!(view.read_with(cx, |s, _| s.invalid), Some(Field::Tracking), "{bad}");
        assert_eq!(style(&view, cx).0, -20.0, "{bad}");
    }
    assert_eq!(view.update(cx, |s, cx| s.apply_field(Field::Tracking, "wide", cx)), Err("spacing: -200 to 1000".into()));
    // Each is a step to undo, and to redo.
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(style(&view, cx).0, 80.0);
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(style(&view, cx).0, 0.0);
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(style(&view, cx).0, 80.0);
    // Capitals are how it is drawn: the text stays as typed.
    let typed = text_of(&view, cx, 0);
    click(cx, "case-capitals");
    assert_eq!(style(&view, cx), (80.0, Case::Upper));
    assert_eq!(text_of(&view, cx, 0), typed);
    click(cx, "case-as-typed");
    assert_eq!(style(&view, cx).1, Case::AsTyped);
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(style(&view, cx).1, Case::Upper);
    // A ticker and a clock are set the same way.
    for kind in ["ticker", "clock"] {
        view.update(cx, |s, cx| s.add_layer(kind, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("field-Tracking").is_some() && cx.debug_bounds("case-capitals").is_some(), "{kind}");
        view.update(cx, |s, cx| {
            s.apply_field(Field::Tracking, "40", cx).unwrap();
            s.set_case(Case::Upper, cx);
        });
        assert_eq!(style(&view, cx), (40.0, Case::Upper), "{kind}");
    }
}

#[gpui::test]
fn a_shape_casts_a_shadow_set_like_texts_and_a_line_casts_none(cx: &mut gpui::TestAppContext) {
    use crate::graphic::{Color, Shadow};
    let (view, cx) = studio(cx, no_outputs);
    view.update(cx, |s, cx| {
        s.new_template(crate::graphic::presets::Preset::Blank, cx);
        s.add_layer("line", cx);
    });
    let shadow = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| {
        view.read_with(cx, |s, _| match s.current_layer().unwrap().kind {
            LayerKind::Shape { shadow, .. } => shadow,
            _ => None,
        })
    };
    // A line is only its stroke: no shadow to switch on. (Looked for
    // before a shape that has the switch is shown: the test window
    // remembers where a control last was.)
    set_time(&view, cx, 0.1);
    assert!(cx.debug_bounds("field-StrokeWidth").is_some() && cx.debug_bounds("shadow-on").is_none());
    view.update(cx, |s, cx| s.toggle_shadow(cx));
    assert_eq!(shadow(&view, cx), None);
    view.update(cx, |s, cx| s.add_layer("rectangle", cx));
    set_time(&view, cx, 0.2);
    assert!(cx.debug_bounds("shadow-on").is_some() && cx.debug_bounds("field-ShadowBlur").is_none(), "off, with its switch");
    assert_eq!((shadow(&view, cx), view.read_with(cx, |s, _| s.color(Hue::Shadow))), (None, None));
    // Switched on: a soft drop under it.
    click(cx, "shadow-on");
    let soft = Shadow { color: Color { a: 102, ..Color::BLACK }, dx: 0.0, dy: 8.0, blur: 24.0 };
    assert_eq!(shadow(&view, cx), Some(soft));
    for control in ["color-Shadow", "field-Color(Shadow)", "field-ShadowDx", "field-ShadowDy", "field-ShadowBlur"] {
        assert!(cx.debug_bounds(control).is_some(), "{control} is not shown");
    }
    assert_eq!(view.read_with(cx, |s, _| (s.color(Hue::Shadow), s.field_text(Field::Color(Hue::Shadow)), s.field_text(Field::ShadowDy), s.field_text(Field::ShadowBlur))), (Some(soft.color), soft.color.hex(), "8".into(), "24".into()));
    // Its numbers typed, its color set.
    type_into(cx, "field-ShadowBlur", "40");
    cx.simulate_keystrokes("enter");
    type_into(cx, "field-ShadowDx", "-6");
    cx.simulate_keystrokes("enter");
    type_into(cx, "field-ShadowDy", "12");
    cx.simulate_keystrokes("enter");
    assert_eq!(shadow(&view, cx), Some(Shadow { dx: -6.0, dy: 12.0, blur: 40.0, ..soft }));
    type_into(cx, "field-ShadowBlur", "-1");
    cx.simulate_keystrokes("enter");
    assert_eq!((view.read_with(cx, |s, _| s.invalid), shadow(&view, cx).map(|s| s.blur)), (Some(Field::ShadowBlur), Some(40.0)), "a blur is not less than nothing");
    let red = Color { r: 255, g: 0, b: 0, a: 128 };
    view.update(cx, |s, cx| s.set_color_now(Hue::Shadow, red, cx));
    assert_eq!((shadow(&view, cx).map(|s| s.color), view.read_with(cx, |s, _| s.color(Hue::Shadow))), (Some(red), Some(red)));
    // Undone a step at a time, and done again.
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(shadow(&view, cx), Some(Shadow { dx: -6.0, dy: 12.0, blur: 40.0, ..soft }));
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(shadow(&view, cx).map(|s| s.dy), Some(8.0));
    cx.simulate_keystrokes("secondary-shift-z secondary-shift-z");
    assert_eq!(shadow(&view, cx).map(|s| s.color), Some(red));
    // Switched off: none.
    click(cx, "shadow-on");
    assert_eq!((shadow(&view, cx), view.read_with(cx, |s, _| s.color(Hue::Shadow))), (None, None));
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(shadow(&view, cx).map(|s| s.color), Some(red));
    // Made a line, it has none: a line casts no shadow, and one kept on it
    // could not be seen or taken off.
    view.update(cx, |s, cx| s.set_form(crate::graphic::Form::Line { flip: false }, cx));
    let kept = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.current_layer().map(|l| matches!(l.kind, LayerKind::Shape { shadow: Some(_), .. })));
    assert_eq!(kept(&view, cx), Some(false));
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(kept(&view, cx), Some(true), "and undoing brings the shape and its shadow back");
    // Text keeps the tight shadow it had.
    view.update(cx, |s, cx| {
        s.add_layer("text", cx);
        s.toggle_shadow(cx);
    });
    assert_eq!(view.read_with(cx, |s, _| s.current_style().and_then(|st| st.shadow)), Some(Shadow { color: Color { a: 160, ..Color::BLACK }, dx: 2.0, dy: 2.0, blur: 4.0 }));
}
