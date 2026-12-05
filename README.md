# airsplice-graphics

Broadcast graphics with a Zed-style UI, built on GPUI like
[airsplice-player](../airsplice-player): lower thirds, titles, tickers,
clocks and scoreboards, designed as templates and played from a rundown.
The graphics go out with their transparency over OMT, Syphon and Spout, as
fill and key pairs, or full screen on other displays, and can be played
from show software, a lighting desk or a MIDI controller.

```sh
cargo run --release
```

Building needs airsplice-player checked out beside this repository: the
file format and output crates are used from it by path.

## How it works

**Design** (Cmd-1). A template is layers drawn bottom first: text,
shapes (filled, with a gradient, rounded, outlined), images, tickers and
clocks. Start from a lower third, a title, a ticker, a clock or a
scoreboard, or a blank template. Drag a layer on the canvas to move it,
its corner to resize it; set the rest in the inspector. Each layer comes
in and goes out its own way:

| Motion | Does |
|---|---|
| Cut | appears at once |
| Fade | fades in or out |
| Slide from left, right, top, bottom | moves in from (or out to) that edge of the screen |
| Wipe right, left, down, up | is revealed (or hidden) across its box |
| Scale | grows from (or shrinks to) its centre |

with a length, a delay (to stagger layers) and an easing.

Cmd-Z undoes the last change to the project (a field set, a layer moved,
an item added), up to 200 of them, and Cmd-Shift-Z redoes. What is on air
is not undone.

**Samples.** File > Samples (or Samples under New) opens ready-made sets
to use as they are or change, each with a rundown that plays them in the
order a show runs. Pick a set and a theme, see every graphic drawn small,
then open them as a new project or add them to this one.

| Set | Graphics |
|---|---|
| Streamer | Starting soon (with a countdown), Be right back, Thanks for watching, new follower alert, socials tag, now playing, webcam frame, topic strap, stream timer, schedule ticker |
| News | name strap, breaking, headlines ticker, location bug, full-screen headline, quote, clock |
| Sports | scorebug with a game clock, player strap, goal, final score, player stats, up next |
| Esports | versus, match bar, caster strap, player cam tag, break countdown, winner |
| Podcast | episode title, guest straps left and right, chapter, subscribe, on air, end card |
| Conference | session title, speaker strap, agenda, questions, break countdown, sponsor thanks, Wi-Fi |
| Worship | welcome, lyrics, scripture, speaker strap, notices ticker, countdown |

Themes: Midnight, Daylight, Neon, Mono, Sunset, Forest, Ocean, Crimson,
Gold and Pastel. Every theme's text is checked to read clearly (WCAG
contrast) on its panels and backdrops. Full screens go on layer 1, so each
replaces the last; straps, cards and bugs stack above.

**Fields.** Text with `{Name}` in it shows the value an item gives Name.
A template's fields are the names its text uses; each has a default.
`{Feed:ref}` shows a value from a data feed (below), in text, ticker items
and item fields alike.

Fields work as text does anywhere on the computer: click to put the
caret, drag or Shift-click to select, double-click for a word and
triple-click for a line. The arrow keys move a character, with Option
(Ctrl on Windows and Linux) a word and with Cmd to a line's start or end;
Shift selects as they go. Cut, copy, paste and Select All work, as do
accents and the emoji picker. Text with several lines wraps and the field
grows to show it all; Shift-Enter starts a new line. Enter sets what was
typed, Tab sets it and goes to the next field, Escape leaves the field as
it was, and Cmd-Z takes back typing before it undoes earlier changes.

**Playout** (Cmd-2). The rundown lists items, each a template filled in.
Select one to fill in its fields and cue it, then:

| Key | Does |
|---|---|
| Enter, or Take | takes the selected item to air |
| Space, or Next | takes the cued item (the one selected, else the one after the last taken) |
| Shift-Enter, or Out | takes the selected item out |
| Cmd-Backspace, or All out | takes everything out |
| Double-click | takes an item |

Each item goes on a playout layer (1 at the bottom). Taking an item
replaces what is on its layer, so a new lower third takes over from the
last one while a clock and a ticker on other layers stay. An item can go
out by itself a set number of seconds after it is in. Fields changed while
an item is on air show at once.

**Data** (Cmd-3). A feed is a CSV, JSON, XLSX or ODS file, watched: when
it changes, every graphic reading it changes too. A file being written is
not read until it is whole; until then the last good contents stay.

| Reference | Reads |
|---|---|
| `{Scores:B2}` | cell B2 of a table (CSV or spreadsheet) |
| `{Scores:Score:3}` | row 3 of the column headed Score |
| `{Match:/home/score}` | the value at a JSON pointer |

A ticker can take its items from a feed instead: `Headlines:A` (every
cell of column A), `Headlines:Title` (the column headed Title) or
`News:/items/*/title` (each item's title in a JSON array). The Data tab
shows each table with its column letters and row numbers.

## Outputs

Set in Settings (Cmd-,):

| Output | Reaches |
|---|---|
| OMT | receivers on the network ([Open Media Transport](https://openmediatransport.org)), with alpha |
| Syphon (macOS) | apps on this Mac, such as OBS, Resolume and MadMapper, with alpha |
| Spout (Windows) | apps on this PC, with alpha |
| Displays | a full-screen window on any other display: the fill, or the fill and the key side by side |

Each output carries the graphics with their alpha, or as two sources,
"Name Fill" (the color on black) and "Name Key" (the alpha as grey), for
switchers that key from a pair. Outputs are listed under the project's
name, or a name set in Settings. The canvas is 1280×720, 1920×1080 or
3840×2160.

## Remote control

Off until switched on in Settings. Entries are numbered by their place in
the rundown, from 1.

| Command | OSC (port 8100) | MIDI Show Control | MIDI notes and controllers |
|---|---|---|---|
| Take entry n | `/airsplice/graphics/take/<n>` or `/take n` | GO n | note n on any channel |
| Cue entry n | `/airsplice/graphics/cue/<n>` or `/cue n` | LOAD n | |
| Next | `/airsplice/graphics/next` | GO with no cue | |
| Out on layer n | `/airsplice/graphics/out/<n>` or `/out n` | | |
| All out | `/airsplice/graphics/out` | STOP or GO OFF with no cue, ALL OFF, RESET | note 0, or controller 120 or 123 |
| Set a field | `/airsplice/graphics/set/<n>/<field>` with the value | | |

Control surfaces send 1 when a button is pressed and 0 when it is
released; the 0 is ignored. MIDI Show Control answers its device ID (0 to
111, 1 unless set) and the all-call (127), in any command format or only
video ones. airsplice-lighting can play graphics from its cues over OSC or
MSC.

## Projects

The project being worked on is kept between launches, in the
configuration folder (`~/Library/Application Support/airsplice-graphics`
on macOS), with this computer's settings. **Save** writes an `.airsplice`
file, the YAML format the AirSplice tools share, with the project under
`graphics`; one file can hold a playlist, a lighting show and graphics,
and saving one keeps the others. See [docs/file-format.md](docs/file-format.md).

## Known limitations

- Data feeds are files; URLs are not read yet.
- MIDI input on Windows has been type-checked, not run. On Linux the ALSA
  sequencer path has not received real MIDI.
- Spout has been type-checked for Windows but not run.
- Two copies running on one computer share under the same output name.

## Development

How to build, the checks to run before a push, and how the code is laid
out are in [docs/development.md](docs/development.md) and
[docs/architecture.md](docs/architecture.md).
