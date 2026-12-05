# Architecture

airsplice-graphics is one crate in layers. Each depends only on the layers
below it.

| Layer | Path | Does |
|---|---|---|
| UI | `src/ui/` | the window: state, what the user does, drawing; full-screen windows on other displays |
| Output | `src/output/` | the render thread, and the OMT, Syphon and Spout outputs, fill and key |
| Playout | `src/playout/` | what is on air, and the scene it makes at each moment; clocks |
| Render | `src/render/` | drawing a scene off screen at the canvas size, with alpha |
| Data | `src/data/` | data feeds: CSV, JSON and spreadsheet files, watched |
| Remote | `src/remote/` | OSC, MIDI and MIDI Show Control listeners turning messages into commands |
| Project | `src/graphic/`, `src/project.rs` | the project (templates, layers, animations, the rundown, feeds), placeholders, starting templates, the sample sets and their themes, and the `.airsplice` file |

Rules that hold the layers apart:

- `graphic` draws, plays and reads nothing.
- `playout` takes the time (`now`, in seconds) as an argument and reads no
  clock, so playout is exact and testable. It reads feeds through
  `graphic::text::Data`, which `data::Feeds` implements.
- `render` knows nothing of templates or playout: it draws a `Scene`, the
  layers showing at one moment, each with its content filled in and its
  animation applied (`Look`: moved, scaled, faded, clipped).
- `output` knows nothing of the UI: it draws the scenes it is handed and
  sends the pictures.
- Only `src/ui/` uses GPUI.
- The `.airsplice` format belongs to airsplice-player's `crates/file`;
  `project` only fills in the `graphics` section. OMT, Syphon and Spout are
  airsplice-player's crates, as airsplice-display uses them.

## Threads

| Thread | Runs |
|---|---|
| UI (GPUI's main thread) | the window, and a 16 ms ticker: polls the feeds, moves playout on, builds the scene while anything moves (or once after a change) and hands it to the render thread; draws the designer's canvas itself |
| `graphics-render` | draws the newest scene waiting, keeps the latest picture for the window and the displays, and hands it to each output; sends the last picture again once a second while nothing changes |
| `graphics-output` | one per output source, behind a queue of two: a slow one drops its own frames |
| remote listeners | OSC, and one MIDI thread for MSC and notes, sending events to the UI |
| feed watcher | `notify` watches the feeds' folders; `Feeds::poll` reads a file again only when it changed |

## From a take to the outputs

1. Enter runs `Take`; `Studio::take` calls `Playout::take` with the time.
2. Each tick, `Playout::scene` lists the layers showing: each item's
   template's layers, with placeholders filled from the item's fields and
   the feeds, clocks read, and each layer's in or out animation turned
   into a `Look`.
3. The render thread draws the scene (tiny-skia for shapes, gradients and
   pictures, cosmic-text for text), as straight BGRA with alpha.
4. Each output gets the picture with its alpha, or its fill and key; the
   window shows it over a checkerboard, and full-screen displays show the
   fill, or the fill and key side by side.

## The UI (`src/ui/`)

`Studio` (`ui/app/mod.rs`) is the root entity. It owns the project,
playout, the render engine, the feeds and remote control, and these
models, each with plain unit tests:

| Model | Holds |
|---|---|
| `document` | the project's file, unsaved changes, the working project and this computer's settings |
| `field` | the fields that can be typed in, and the one being typed in: its text, selection, keys and its own undo |
| `history` | the project before each change, to undo, and what was undone, to redo |

What acts across them is `impl Studio`, one module per area: `design`
(templates and layers; a template's fields follow the placeholders its
text uses), `rundown` (items, take, out, next), `typing` (fields: keys,
mouse, Tab, the clipboard, and the system's text input), `files`,
`settings` (outputs, displays, remote) and `canvas` (dragging layers).
Views are in `ui/view/`, one module per region: `title_bar`, `design`,
`inspector`, `playout`, `data`, `settings` and `status_bar`.
`ui/view/field_text.rs` draws a field's text with GPUI's text layout, so
clicks, the caret and selections land on the characters drawn, and
registers the window's input handler for the field being typed in.
`ui/screen.rs` is a full-screen window on another display.

`theme.rs`, `icons.rs` and `widgets.rs` are copies of airsplice-lighting's,
which copied airsplice-player's: change them in every repository together.
`widgets::field` is the exception: here it boxes `field_text`, which the
other tools do not have yet.

## Tests

| Where | What |
|---|---|
| beside the code, `#[cfg(test)] mod tests` | the project, placeholders, playout and clocks, the renderer (pixels), outputs, feeds, remote parsing and listeners, the file |
| `src/ui/app/tests.rs` | the whole window on GPUI's test platform, by clicks and keys |
