# Architecture

airsplice-graphics is one crate in layers. Each depends only on the layers
below it.

| Layer | Path | Does |
|---|---|---|
| UI | `src/ui/` | the window: state, what the user does, drawing; full-screen windows on other displays |
| Output | `src/output/` | the render thread, and the OMT, Syphon and Spout outputs, fill and key |
| Stage | `src/stage.rs`, `src/time.rs` | playout kept in time by the render thread and not by the window: what the window hands it, what remotes ask of it, the program's scene at each frame; the one clock all of them read |
| Playout | `src/playout/` | what is on air, and the scene it makes at each moment; clocks |
| Render | `src/render/` | drawing a scene off screen at the canvas size, with alpha |
| Data | `src/data/` | data feeds: CSV, JSON and spreadsheet files, watched |
| Remote | `src/remote/` | OSC, MIDI and MIDI Show Control listeners turning messages into commands; the messages are read by airsplice-common's `crates/remote` (OSC, MSC) and `crates/midi` (the MIDI inputs) |
| Project | `src/graphic/`, `src/project.rs` | the project (templates, layers, animations, the rundown, feeds), placeholders, starting templates, the sample sets and their themes, and the `.airsplice` file |

Rules that hold the layers apart:

- `graphic` draws, plays and reads nothing.
- `playout` takes the time (`now`, in seconds) as an argument and reads no
  clock, so playout is exact and testable. It reads feeds through
  `graphic::text::Data`, which `data::Contents` (the feeds as last read)
  implements.
- `stage` decides nothing about the pictures: it calls `Playout::tick` and
  `Playout::scene` with the clock's time, so the scene for a given time is
  the one playout makes.
- `render` knows nothing of templates or playout: it draws a `Scene`, the
  layers showing at one moment, each with its content filled in and its
  animation applied (`Look`: moved, scaled, faded, clipped).
- `output` knows nothing of the UI or of playout: once a frame it asks its
  `Program` for a scene, draws it and sends the picture.
- Only `src/ui/` in the library uses GPUI; `src/main.rs`, which starts the
  app, uses it too.
- The `.airsplice` format belongs to airsplice-common's `crates/file`;
  `project` only fills in the `graphics` section. OMT, Syphon and Spout are
  airsplice-common's crates too, as the other tools use them, and so are
  OSC, MSC and MIDI in: `remote` keeps only what each address, command
  and note does.

## Threads

What is on air keeps its own time: nothing that reaches the outputs waits
for the window's thread. A slow redraw, a dialog or a long edit holds the
window up and nothing else.

| Thread | Runs | Ends |
|---|---|---|
| UI (GPUI's main thread) | the window, and a 16 ms ticker for the window's own pictures: it takes in what happened on the stage without it (what is on air, what remotes cued and set), hands the stage the project when it changes and the cued item, and builds the scenes of the designer's canvas, playout's preview and the samples' previews, which the render thread draws. Takes and outs from keys and buttons go to the stage at once, with the time they were pressed | with the app |
| `graphics-render` | 60 times a second, by the app's clock (`output::FPS`): moves playout on to that moment (holds run out, graphics that have gone are let go), and while anything moves, when it has just stopped, or after a change, builds the scene and draws it; keeps the latest picture for the window and the displays, and hands it to each output; sends the last picture again once a second while nothing changes. A picture that takes longer than a frame to draw is followed at once by the next, at the time it is by then. A panic in a frame is caught and reported (`Engine::fault`) and the thread goes on. In the time air does not need it also draws the pictures the window asks for (`Engine::ask`, `output::Shown`): one in a frame that drew nothing for air, and more while the time left before the next frame is longer than the last took, so air is held up by one of them at most (`output::draw_shown`, whose test runs it on a clock that moves only as pictures are drawn) | joined when the engine is dropped, which the UI thread waits for |
| `graphics-output` | one per output, behind a queue of two: a slow one drops its own frames. A fill and key pair is one output, so a frame dropped is dropped from both and the two never go out a frame apart. One that panics ends; the render thread finds its queue closed, drops it and reports why in `Engine::problems`. The render thread opens an output that stopped or would not open again, after a wait that doubles each time from a second to half a minute (`output::Retry`), and the status bar says when | detached, never joined: it ends when its queue is dropped, or when the output gives the thread back, so an output stuck inside its send is left behind |
| remote listeners | `remote-osc`, and one MIDI thread for MSC and notes. Each carries its commands out on the stage itself, as they arrive, timed from then; only what a listener says of itself (receiving, MIDI inputs) is sent to the UI, on a queue with no bound | `remote-osc` is told to stop when `Remote` is dropped and ends within 50 ms on its own; when the settings change, the old listeners are stopped and joined, and the new ones started, on GPUI's background executor, never on the UI thread; `remote-midi` is started once and never ends. The first time MIDI is switched on it is opened on `remote-midi-open`, which waits up to 5 s for it, so the window does not; that thread ends once it has |
| `graphics-feeds` | reads the feeds' files, and reads one again when `notify` says it changed (`data::Live`); the window and the stage read the contents as last read. The file watcher's events reach it on a queue with no bound. The UI thread waits for the first reading only when the app starts; when the feeds change (one added, removed, renamed or moved, or the project opened or saved elsewhere) `Live::read_again` stops this thread and starts another, without waiting, and the contents read so far stand for the window and air until the new thread has read every file. A thread told to stop is no longer heard, even if it is still reading | detached: it ends within a moment of being told to stop or of the `Live` being dropped, and is not waited for |
| `graphics-keep` | writes the working project and the settings (`working.json`, `settings.json`), each through an `airsplice_file::store::Store`, which names the file's version and replaces it whole: the newest handed over, and what waits before the app quits. The files are read once, as the window is made; one that cannot be read or is from a newer version is set aside by the store and said in the status bar | joined when the document is dropped, which writes what waits first |

rayon's pool, which draws a layer's pixels in parallel, is used from the
render thread; it is not one of this app's threads.

There is one renderer (`render::Renderer`), the render thread's: it draws
air, and the designer's canvas, playout's preview and the samples'
previews, so what the window shows is what goes to air, with the same
fonts and pictures. The window measures text (where each character is,
the box of text sized to itself) through `render::Measure`, a handle to
that renderer's fonts, locked for one text at a time: air waits for a
measurement, or the window for one text layer being drawn, and no more.

Saving a project to its file is written on GPUI's background executor,
and opening one is read there.

### The stage

`Stage` (`src/stage.rs`) holds playout behind a lock that is only ever
held for a moment: nobody draws, reads a file or waits with it held.

- The render thread calls `Stage::frame` at every frame. The clock is read
  with the lock held, so a frame's time is never earlier than a take
  already made.
- The window calls `Stage::act` for its own takes and outs and
  `Stage::publish` to hand over the project (an `Arc`, the same copy that
  is kept as the working project), the cued item and what is being typed
  in its fields. Both give back what is on air, which the window keeps a
  copy of (`Show::playout`) for its rundown, its title bar and preview.
- A remote listener calls `Stage::command`. A take or an out is in the
  next frame. A set (`/set/<n>/<field>`) is held on the stage, so a take
  or update right behind it uses the new value, until the window has put
  it in the project (`Stage::news`, `Desk::through`).

What still needs the window after a remote's command: selecting the cued
item in the rundown, putting set values in the project (and so in the working
project and a save; they are not undo steps, and are kept beside the
history so undo and redo leave them as set), and keeping what is being typed. None of
it holds the picture up. One thing is as fresh as the window's last tick:
what is being typed in the cued item's fields, which a remote's take of
that item uses as it was then.

## From a take to the outputs

1. Enter runs `Take`; `Studio::take_item` hands the item to the stage
   with the time (`Stage::act`, `Playout::take_item`). A remote's take
   goes straight from its listener (`Stage::command`).
2. At each frame the render thread asks the stage, and `Playout::scene`
   lists the layers showing: each item's template's layers, with
   placeholders filled from the item's fields and the feeds, clocks read,
   and each layer's in or out animation turned into a `Look`, with its
   on-air animation (`Cycle`) put on top from when the layer is in. A
   looping one keeps the picture moving (`Playout::is_moving`), so a
   frame is drawn at every tick for as long as it is on air.
3. The render thread draws the scene (tiny-skia for shapes, gradients and
   pictures, cosmic-text for text), as straight BGRA with alpha.
4. Each output gets the picture with its alpha, or its fill and key, and
   the time its scene was made for (OMT sends it as the frame's
   timestamp); the window shows it over a checkerboard, and full-screen
   displays show the fill, or the fill and key side by side.

## The UI (`src/ui/`)

`Studio` (`ui/app/mod.rs`) is the root entity: the window. What it shows
is in two models, each a GPUI entity that `Studio` observes:

- `Show` (`ui/app/show.rs`, `Entity<Show>`): the project, its undo
  history, the field values remotes have set (`fed`), the data feeds, the
  document (the file, unsaved changes, the writer of the working project
  and the settings), this computer's settings, the queue of saves, the
  stage, the render engine and the clock, with what is handed to the
  stage. Its methods are what can be done to the show: edits, undo and
  redo with remotes' values laid over, remotes' sets, takes and outs,
  loading a project, saving one (on the background executor, one after
  another; `Saved` is emitted when each ends, after the document is
  marked and relative paths moved), feeds read again, and handing the
  stage what changed (`publish`). It needs no window, and its tests
  drive it with none (the save tests on GPUI's test app).
- `Remotes` (`ui/app/remotes.rs`, `Entity<Remotes>`): the OSC and MIDI
  listeners the settings ask for, started, changed and stopped on the
  background executor in the order asked, and what the status bar says
  of them. Its test drives it with no window.

`Studio` changes the show only through `Entity::update` (`with_show`,
`edit_project`, `set_settings`), which notifies; after each change, and
when the observer fires, it takes again what it draws of it (`sync`):
the project and the settings, each shared as an `Arc` and not copied,
and what is on air. It reads the document through the show (`doc`), and
subscribes to `Saved` for the notice it shows and, when the file moved,
the outputs' new name. It also holds handles to the stage, the engine
and the clock, which are shared, and a reader of the feeds. The project
and the settings in `Show` are `Arc`s changed with `Arc::make_mut`, so
the window, history and the stage share one copy until the next change.
Dialogs (open, save, the question before replacing a project) are the
window's, and call the show with the answer.
`Studio` still keeps what is selected and being typed in the designer
and panels (the template, layers, item, text being edited, drags and
guides, field inputs), the pictures it has asked for and shows, and
these models, most with plain unit tests (`forms` has none; the window
tests cover it):

| Model | Holds |
|---|---|
| `show` | the project, its history, what remotes set, the feeds, the stage and the engine (see above) |
| `remotes` | remote control's listeners and its status (see above) |
| `document` | the project's file, whether it has unsaved changes, and the writer of the working project and this computer's settings (`graphics-keep`); `Show`'s, as are the project and the settings |
| `field` | the fields that can be typed in, and text being edited on the canvas: its text, selection, keys, placeholders as tokens and its own undo |
| `forms` | the panels' gpui-component inputs and dropdowns: one per field or choice shown, kept in step with the project |
| `color` | the color picker's hue, saturation and value |
| `history` | the project before each change, to undo, and what was undone, to redo: shared `Arc<Project>` states, the same copy that is handed to the stage and kept as the working project; `Show`'s |

The window is still drawn as one view: `Studio::render` builds every
panel, and any notify of `Studio` (a tick with something new, an edit, a
change in either model) draws the whole window again. The panels are
methods on `Studio` that read its selection, typing and forms state as
well as the models, so making each a child view that observes only what
it draws would mean moving that state into entities of its own first.

What acts across them is `impl Studio`, one module per area: `design`
(templates and layers, arranging and lining up; a template's fields
follow the placeholders its text uses), `rundown` (items, take, out,
next), `typing` (applying a field to the project, or to a copy the
designer draws while it is typed; text edited on the canvas and the
system's text input), `files`, `settings` (outputs, displays, remote,
the panels' sizes), `canvas` (tools, selecting, moving, resizing,
snapping) and `boxes` (where each layer is on the canvas).
A layer is its frame, except text and clocks sized to their text: the
renderer measures them (`Measure::text_frame`, `graphic::text_box`) and
they take that box, pinned in the frame by their alignment. The renderer
does the same on air, so a longer value grows the way the text is
aligned, and a wipe crosses the text rather than the frame. The designer
measures as it draws and keeps the sizes in the window (`Studio::measured`),
never in the project, so the saved file does not depend on this computer's
fonts; selecting, handles, snapping, lining up and the inspector's
position and size use the box, and moving or resizing a box moves or
resizes the frame by as much (`boxes::place`). Changing the alignment of
text sized to itself first puts its frame on its box, so it stays where it
is seen.
Views are in `ui/view/`, one module per region: `title_bar`, `design`,
`inspector`, `timeline`, `playout`, `data`, `settings` and `status_bar`.
The timeline's playhead is the canvas's rehearsal (`app::timeline`:
`Rehearsal`, playing or held at a moment of `Playout::rehearse`), and its
bars are dragged through the fields the inspector types into, shown
while they move by `Studio::preview` and kept on release as one step to
undo. Nothing of it goes to the stage. Panels
scroll with a scroll bar and their edges drag (`splitter`); playout shows
its preview (`Playout::after_take`: program with the selected item taken
and in), drawn by the render thread as the designer's canvas is, and
program from the render engine.
The controls are gpui-component's (0.5.1, the last release for GPUI
0.2.2), so they look and behave as desktop controls do; `ui/theme.rs`
gives them this app's palette. Text edited on the canvas is drawn by the
renderer, as it goes to air: `Measure::text_geometry` says where each
character is, so the caret, selection and placeholder tokens are drawn
over the very pixels, and the canvas registers the window's input
handler. Single-key shortcuts work only while the window itself has the
focus, not while an input, a dropdown or a menu has it.
`ui/screen.rs` is a full-screen window on another display.

Icons are drawn in the Airsplice apps' one style, in `icons.rs`: those
airsplice-player, airsplice-lighting and airsplice-display have, as they
draw them; the rest in the same hand. gpui-component's controls ask for
their icons by path (`icons/chevron-down.svg`), and get the same style
from there: a control that starts using one not drawn yet shows nothing,
so add it to `CONTROLS`. The palette, the icons' frame and the plain
drawing helpers are `airsplice-ui`'s, in the airsplice-common repository,
shared with the other apps; `ui/theme.rs` adds `install`, which gives the
palette to gpui-component's controls.

## Tests

| Where | What |
|---|---|
| beside the code, `#[cfg(test)] mod tests` | the project, placeholders, playout and clocks, the stage (animations, holds, tickers and remotes' takes with the window never ticking, against the scenes playout makes), the renderer (pixels), outputs, feeds, remote parsing and listeners, the file |
| `src/ui/app/show.rs`, `src/ui/app/remotes.rs` | the models with no window: edits, undo and redo with remotes' sets, the copy shared with the stage, feeds read and read again, saves in the background and in order, settings, takes and outs drawn by the engine; listeners changed in order off the window |
| `src/ui/app/tests.rs` | the whole window on GPUI's test platform, by clicks and keys |
