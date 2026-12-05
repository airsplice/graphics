//! The window driven on GPUI's test platform: clicks and keys, as a user
//! makes them.

use std::sync::Mutex;
use std::time::Duration;

use gpui::{Modifiers, VisualTestContext};

use super::*;
use crate::graphic::LayerKind;
use crate::output::{Kind, Sink};

fn studio(cx: &mut gpui::TestAppContext, opener: Opener) -> (gpui::Entity<Studio>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut s = Studio::new(None, opener, window, cx);
        s.fake_now = Some(0.0);
        s
    });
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
    view.update(cx, |s, _| s.fake_now = Some(t));
    view.update_in(cx, |s, window, cx| s.tick(window, cx));
}

/// A press and release at `at`: `clicks` in a row.
fn press(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, clicks: usize, modifiers: Modifiers) {
    cx.simulate_mouse_move(at, None, modifiers);
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: at, modifiers, click_count: clicks, first_mouse: false });
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: at, modifiers, click_count: clicks });
    cx.run_until_parked();
}

/// A key with Command on a Mac, Control elsewhere.
fn secondary(key: &str) -> String {
    format!("{}-{key}", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" })
}

fn edited(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext) -> Option<(Field, String, std::ops::Range<usize>)> {
    view.read_with(cx, |s, _| s.editing.as_ref().map(|e| (e.field, e.text.clone(), e.selection.clone())))
}

/// Where the field being typed in drew the place `at` in its text, in
/// the window, halfway down its line.
fn drawn_at(view: &gpui::Entity<Studio>, cx: &mut VisualTestContext, at: usize) -> gpui::Point<gpui::Pixels> {
    view.read_with(cx, |s, _| {
        let l = s.editing.as_ref().and_then(|e| e.layout.clone()).expect("drawn");
        l.origin + l.position(at, false) + gpui::point(gpui::px(0.5), l.line_height / 2.)
    })
}

#[gpui::test]
fn fields_take_clicks_drags_tab_and_the_clipboard(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    click(cx, "new-Lower third");
    click(cx, "layer 2");
    let none = Modifiers::none();
    let b = cx.debug_bounds("field-LayerName").expect("the layer's name");
    // A click puts the caret where it lands: past the end, the end.
    press(cx, gpui::point(b.right() - gpui::px(3.), b.center().y), 1, none);
    cx.simulate_keystrokes(&secondary("a"));
    cx.simulate_input("hello world");
    assert_eq!(edited(&view, cx).map(|e| (e.0, e.1)), Some((Field::LayerName, "hello world".into())));
    press(cx, gpui::point(b.left() + gpui::px(2.), b.center().y), 1, none);
    assert_eq!(edited(&view, cx).unwrap().2, 0..0, "at the left edge, the start");
    let at = drawn_at(&view, cx, 3);
    press(cx, at, 1, none);
    assert_eq!(edited(&view, cx).unwrap().2, 3..3, "on a character, there");
    // Two clicks select a word, three the whole line.
    let at = drawn_at(&view, cx, 8);
    press(cx, at, 2, none);
    assert_eq!(edited(&view, cx).unwrap().2, 6..11);
    press(cx, at, 3, none);
    assert_eq!(edited(&view, cx).unwrap().2, 0..11);
    // A drag selects; Shift-click reaches further.
    let (from, to) = (drawn_at(&view, cx, 1), drawn_at(&view, cx, 4));
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_event(gpui::MouseDownEvent { button: gpui::MouseButton::Left, position: from, modifiers: none, click_count: 1, first_mouse: false });
    cx.simulate_mouse_move(to, Some(gpui::MouseButton::Left), none);
    cx.simulate_event(gpui::MouseUpEvent { button: gpui::MouseButton::Left, position: to, modifiers: none, click_count: 1 });
    cx.run_until_parked();
    assert_eq!(edited(&view, cx).unwrap().2, 1..4, "dragged over");
    let at = drawn_at(&view, cx, 7);
    press(cx, at, 1, Modifiers::shift());
    assert_eq!(edited(&view, cx).unwrap().2, 1..7, "Shift-click");
    // Copy, then paste at the end; the paste undoes on its own.
    cx.simulate_keystrokes(&secondary("c"));
    cx.simulate_keystrokes("end");
    cx.simulate_keystrokes(&secondary("v"));
    assert_eq!(edited(&view, cx).unwrap().1, "hello worldello w");
    cx.simulate_keystrokes(&secondary("z"));
    assert_eq!(edited(&view, cx).map(|e| e.1), Some("hello world".into()), "undone in the field, still typing");
    // Cut takes it out.
    cx.simulate_keystrokes("shift-left shift-left");
    cx.simulate_keystrokes(&secondary("x"));
    assert_eq!(edited(&view, cx).unwrap().1, "hello wor");
    // Tab sets it and goes on to the next field, all of it selected.
    cx.simulate_keystrokes("tab");
    let (next, text, sel) = edited(&view, cx).expect("the next field");
    assert!(next != Field::LayerName && sel == (0..text.len()), "{next:?} {text:?} {sel:?}");
    assert_eq!(view.read_with(cx, |s, _| s.current_layer().map(|l| l.name.clone())), Some("hello wor".into()));
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(edited(&view, cx).map(|e| (e.0, e.2)), Some((Field::LayerName, 0..9)), "Shift-Tab goes back");
    // A long name scrolls, keeping the caret in the field.
    cx.simulate_keystrokes("end");
    cx.simulate_input(&"long ".repeat(30));
    let b = cx.debug_bounds("field-LayerName").unwrap();
    let len = edited(&view, cx).unwrap().1.len();
    let caret = drawn_at(&view, cx, len);
    assert!(view.read_with(cx, |s, _| s.editing.as_ref().unwrap().scroll) > gpui::px(0.), "scrolled");
    assert!(caret.x > b.left() && caret.x < b.right(), "caret {caret:?} in {b:?}");
    cx.simulate_keystrokes("escape");
    assert_eq!(view.read_with(cx, |s, _| s.current_layer().map(|l| l.name.clone())), Some("hello wor".into()), "Escape leaves it as it was");
}

#[gpui::test]
fn a_field_with_several_lines_grows_to_show_them(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    click(cx, "new-Lower third");
    click(cx, "layer 2");
    let one = cx.debug_bounds("field-Text").expect("the text").size.height;
    let at = cx.debug_bounds("field-Text").unwrap().center();
    press(cx, at, 1, Modifiers::none());
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("second line");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input(&"and a third that is long enough to wrap onto another line ".repeat(2));
    let tall = cx.debug_bounds("field-Text").unwrap().size.height;
    let lines = view.read_with(cx, |s, _| s.editing.as_ref().and_then(|e| e.layout.as_ref()).map(|l| l.lines())).unwrap();
    assert!(lines >= 5, "wrapped: {lines} lines");
    assert!(tall >= one + gpui::px(18. * (lines - 1) as f32) - gpui::px(1.), "{one:?} grew to {tall:?}");
    // Up keeps to the column it started from, a line at a time.
    // Up a line at a time, in the column it started from, to the second
    // paragraph: 5 wrapped lines up from the last.
    let row = |view: &gpui::Entity<Studio>, cx: &mut VisualTestContext| {
        view.read_with(cx, |s, _| {
            let e = s.editing.as_ref().unwrap();
            let l = e.layout.as_ref().unwrap();
            let p = l.position(e.cursor(), e.downstream);
            ((p.y / l.line_height) as usize, p.x)
        })
    };
    let (last, x) = row(&view, cx);
    assert_eq!(last, lines - 1);
    for n in 1..lines - 1 {
        cx.simulate_keystrokes("up");
        let (r, rx) = row(&view, cx);
        assert_eq!(r, last - n, "a line at a time");
        assert!((rx - x).abs() < gpui::px(8.), "in the same column: {rx:?} {x:?}");
    }
    let (_, text, sel) = edited(&view, cx).unwrap();
    // Home on a wrapped line: that line's start, not the end of the one
    // above (the same place in the text).
    cx.simulate_keystrokes("down down home");
    assert_eq!(row(&view, cx), (3, gpui::px(0.)));
    cx.simulate_keystrokes("shift-end");
    let picked = edited(&view, cx).unwrap();
    assert!(!picked.2.is_empty() && !picked.1[picked.2.clone()].contains('\n'), "Shift-End selects to the line's end: {:?}", &picked.1[picked.2.clone()]);
    let second = text.find("second").unwrap();
    assert!(sel.start > second && sel.start < second + "second line".len(), "in the second paragraph: {sel:?}");
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |s, _| match &s.current_layer().unwrap().kind {
        LayerKind::Text { text, .. } => text.contains("second line\nand a third"),
        _ => false,
    }));
}

#[gpui::test]
fn the_caret_moves_with_the_arrow_keys(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    click(cx, "new-Lower third");
    click(cx, "layer 2");
    view.update(cx, |s, cx| s.start_editing(Field::Text, cx));
    cx.simulate_keystrokes("cmd-backspace");
    cx.simulate_input("{First} {Last}");
    cx.simulate_keystrokes(if cfg!(target_os = "macos") { "alt-left" } else { "ctrl-left" });
    cx.simulate_keystrokes("left");
    cx.simulate_input("{Middle} ");
    cx.simulate_keystrokes("end");
    cx.simulate_input("!");
    cx.simulate_keystrokes("home right backspace");
    cx.simulate_input("{");
    assert_eq!(view.read_with(cx, |s, _| s.editing.as_ref().map(|e| e.split().0.to_string())), Some("{".into()));
    cx.simulate_keystrokes("enter");
    let text = view.read_with(cx, |s, _| match &s.current_layer().unwrap().kind {
        crate::graphic::LayerKind::Text { text, .. } => text.clone(),
        _ => String::new(),
    });
    let fields: Vec<String> = view.read_with(cx, |s, _| s.current_template().unwrap().fields.iter().map(|f| f.name.clone()).collect());
    if cfg!(target_os = "macos") {
        assert_eq!(text, "{First} {Middle} {Last}!");
    } else {
        // Without Command, Command-Backspace types nothing and removes nothing.
        assert!(text.ends_with("{First} {Middle} {Last}!"), "{text}");
    }
    assert!(fields.contains(&"Middle".to_string()), "{fields:?}");
}

#[gpui::test]
fn a_lower_third_is_made_from_a_starting_template(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    click(cx, "new-Lower third");
    let t = view.read_with(cx, |s, _| s.current_template().cloned()).expect("made and shown");
    assert_eq!((t.name.as_str(), t.layers.len(), t.fields.len()), ("Lower third", 4, 2));
    // The name layer: its text names a new field.
    click(cx, "layer 2");
    view.update(cx, |s, cx| s.start_editing(Field::Text, cx));
    cx.simulate_keystrokes("backspace backspace backspace backspace backspace backspace");
    cx.simulate_input("{First} {Last}");
    cx.simulate_keystrokes("enter");
    let fields: Vec<String> = view.read_with(cx, |s, _| s.current_template().unwrap().fields.iter().map(|f| f.name.clone()).collect());
    assert_eq!(fields, ["First", "Last", "Title"]);
    assert!(view.read_with(cx, |s, _| s.doc.dirty), "a change to save");
    // Dragged on the canvas: 100 window pixels at the canvas's scale.
    let before = view.read_with(cx, |s, _| s.current_layer().unwrap().frame);
    let canvas = cx.debug_bounds("canvas").expect("the canvas");
    let k = view.read_with(cx, |s, _| s.project.width as f32 / f32::from(canvas.size.width));
    let at = gpui::point(canvas.origin.x + gpui::px(before.x / k + 5.0), canvas.origin.y + gpui::px(before.y / k + 5.0));
    cx.simulate_mouse_down(at, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at + gpui::point(gpui::px(100.), gpui::px(0.)), Some(gpui::MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_up(at + gpui::point(gpui::px(100.), gpui::px(0.)), gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let after = view.read_with(cx, |s, _| s.current_layer().unwrap().frame);
    assert!((after.x - before.x - 100.0 * k).abs() <= 1.0 && after.y == before.y, "{before:?} to {after:?}");
    // A layer added on top, and deleted.
    click(cx, "add-clock");
    assert!(view.read_with(cx, |s, _| matches!(s.current_layer().unwrap().kind, LayerKind::Clock { .. })));
    click(cx, "layer-delete");
    assert_eq!(view.read_with(cx, |s, _| s.current_template().unwrap().layers.len()), 4);
    // The designer draws it.
    set_time(&view, cx, 0.1);
    assert!(view.read_with(cx, |s, _| s.design.is_some()));
}

/// What the recording output saw: its name, and whether the picture had
/// anything in it.
static SEEN: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());

struct Recorder(String);

impl Sink for Recorder {
    fn picture(&mut self, p: &crate::render::Picture, _: bool, _: f64) {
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
    click(cx, "new-Lower third");
    cx.simulate_keystrokes("secondary-2");
    click(cx, "add-item Lower third");
    view.update(cx, |s, cx| s.start_editing(Field::ItemField(0), cx));
    cx.simulate_keystrokes("backspace backspace backspace backspace");
    cx.simulate_input("Ada Lovelace");
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |s, _| s.project.rundown[0].fields["Name"].clone()), "Ada Lovelace");
    // An output on: the picture reaches it.
    view.update(cx, |s, cx| {
        s.settings.omt = true;
        s.settings.name = "Studio A".into();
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
    assert!(view.read_with(cx, |s, _| s.program.is_some()), "and the preview shows it");
    // Out; selected, it is cued, and Next takes it; All out clears.
    cx.simulate_keystrokes("shift-enter");
    set_time(&view, cx, 5.0);
    assert!(view.read_with(cx, |s, _| s.playout.is_empty()));
    click(cx, "item 1");
    assert_eq!(view.read_with(cx, |s, _| s.playout.cued), Some(0));
    click(cx, "next");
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
    view.update(cx, |s, cx| {
        s.remote_event(Event::Command(Command::Cue(1)), cx);
        s.remote_event(Event::Command(Command::Next), cx);
    });
    assert_eq!(view.read_with(cx, |s, _| s.playout.on_air()), vec![(1, 1)]);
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
        s.project.rundown[0].fields.insert("Home score".into(), "{Scores:B2}".into());
    });
    assert_eq!(view.read_with(cx, |s, _| s.project.feeds[0].name.clone()), "Scores", "named after its file");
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
    assert!(view.read_with(cx, |s, _| !s.doc.dirty && s.doc.name() == "Match"));
    let saved = view.read_with(cx, |s, _| s.project.clone());
    view.update(cx, |s, cx| s.set_canvas((1280, 720), cx));
    view.update_in(cx, |s, window, cx| {
        s.doc.dirty = false;
        s.open_path(&file, window, cx);
    });
    assert_eq!(view.read_with(cx, |s, _| s.project.clone()), saved);
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn every_view_and_inspector_draws(cx: &mut gpui::TestAppContext) {
    let (view, cx) = studio(cx, no_outputs);
    for preset in crate::graphic::presets::Preset::ALL {
        view.update(cx, |s, cx| s.new_template(preset, cx));
    }
    // A layer of every kind, each inspected.
    for kind in ["text", "shape", "image", "ticker", "clock"] {
        click(cx, &format!("add-{kind}"));
        assert!(cx.debug_bounds("field-LayerName").is_some(), "{kind}'s inspector");
    }
    view.update(cx, |s, cx| {
        s.set_gradient(true, cx);
        s.toggle_shadow(cx);
        s.set_motion(Way::In, crate::graphic::Motion::WipeRight, cx);
    });
    set_time(&view, cx, 0.5);
    cx.simulate_keystrokes("secondary-2");
    click(cx, "add-item Scoreboard");
    cx.simulate_keystrokes("enter");
    set_time(&view, cx, 1.0);
    assert!(cx.debug_bounds("program").is_some());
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
    click(cx, "new-Title");
    click(cx, "layer 1");
    view.update(cx, |s, cx| s.start_editing(Field::Text, cx));
    cx.simulate_keystrokes("backspace backspace backspace backspace backspace backspace backspace");
    cx.simulate_input("Hello");
    cx.simulate_keystrokes("enter");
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
    set_time(&view, cx, 0.1);
    assert_eq!(view.read_with(cx, |s, _| s.samples.as_ref().map(|c| c.previews.len())), Some(10), "the streamer set, drawn small");
    click(cx, "sample-set-Sports");
    click(cx, "sample-theme-Crimson");
    set_time(&view, cx, 0.2);
    assert_eq!(view.read_with(cx, |s, _| s.samples.as_ref().map(|c| c.previews.len())), Some(6));
    click(cx, "samples-open");
    set_time(&view, cx, 0.3);
    let (names, rundown, open) = view.read_with(cx, |s, _| (s.project.templates.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), s.project.rundown.len(), s.samples.is_some()));
    assert!(names.contains(&"Scorebug".to_string()) && rundown == 6 && !open, "{names:?}");
    // Added to the project: new ids, unique names, items on them.
    cx.simulate_keystrokes("secondary-1");
    click(cx, "presets-samples");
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
