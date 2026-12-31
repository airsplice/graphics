# airsplice-graphics

Broadcast graphics with a dark, GPU-rendered UI, built on GPUI like
[airsplice-player](https://github.com/airsplice/player): lower thirds,
titles, tickers, clocks and scoreboards, designed as templates and played
from a rundown.
The graphics go out with their transparency over OMT, Syphon and Spout, as
fill and key pairs, or full screen on other displays, and can be played
from show software, a lighting desk or a MIDI controller.

```sh
cargo run --release
```

The file format and output crates come from
[airsplice-common](https://github.com/airsplice/common), which Cargo fetches.

## How it works

**Design** (Cmd-1). A template is layers drawn bottom first: text,
shapes (rectangles, ellipses, lines, polygons, stars and parallelograms,
filled and outlined in a color or a gradient), images (PNG, JPEG, WebP,
GIF, and SVG drawn sharp at any size), tickers and clocks. Make one from the + beside Templates (a lower third, a title, a
ticker, a clock, a scoreboard, blank, or from the samples). The canvas
works as design apps do:

| Do | To |
|---|---|
| Pick a tool above the canvas (V, T, R, O, L, I, K, C; the other shapes from the arrow beside the shape tool), then drag | draw a new layer |
| Click, Shift-click, or drag across empty canvas | select layers |
| Drag a layer, or one of its eight handles (Shift keeps the shape) | move or resize it; edges and centres snap to the canvas and other layers |
| Drag either end of a line (Shift: in steps of 45 degrees) | move that end; a line is picked along its length |
| Arrow keys (Shift: ten pixels) | nudge |
| Double-click text, or press Enter | edit it where it is |
| Cmd-L, Cmd-E, Cmd-R (Ctrl on Linux and Windows), the toolbar, or Format | align the selected text left, centre or right in its box; the box stays |
| Delete, Cmd-D, Cmd-C, Cmd-V | delete, duplicate, copy, paste layers |
| Cmd-] and Cmd-[ (with Shift: all the way) | bring forward, send back |
| Right-click | the same, from a menu |

Text works as in design apps. Clicked out with the text tool, its box is
as wide as what is typed; drawn out, it wraps to the width drawn and is as
high as its lines. The inspector's Box row switches between auto width,
auto height and a fixed box. Text in the ready-made templates and samples
is sized the same way: as wide as one line, or wrapping where it was laid
out for several. A box sized to its text stays pinned by the
text's alignment (left, centre or right; top, middle or bottom), so a
longer value grows the way the text is aligned, on the canvas and on air.
Selecting, snapping, lining up and the inspector's position and size all
use the text's own box. The inspector's Align row moves layers: one layer
to the canvas's edges or centre, several to each other. Dragging a side handle of auto-width text wraps it
to that width; dragging its top or bottom fixes the box.

The panels' edges drag to make them wider or narrower, and the line under
the templates list drags to give it more or less room; double-click an
edge for its usual size. The sizes are kept.

The layers list shows each layer's kind, with an eye to hide it and a
lock to keep it from being picked; drag to restack, double-click to
rename. The inspector sets the rest: position and size (drag a label such
as X across to change it), the font from those built in and those on the
computer in its own face, weight and size, bold, italic and alignment,
letter spacing and capitals, colors from a picker (text, a shape's fill
and its outline each one color or a gradient, set the same way),
shadow and outline, and how the layer comes in and goes out:

| Motion | Does |
|---|---|
| Cut | appears at once |
| Fade | fades in or out |
| Slide from left, right, top, bottom | moves in from (or out to) that edge of the screen |
| Wipe right, left, down, up | is revealed (or hidden) across its box |
| Scale | grows from (or shrinks to) its centre |

with a length, a delay (to stagger layers) and an easing.

**Type.** Three typefaces are built into the app, so a graphic set in them
looks the same on macOS, Windows and Linux with nothing installed. They
are in the font menu with the computer's own fonts:

| Family | Weights |
|---|---|
| Barlow | Regular, Medium, Semibold, Bold |
| Barlow Condensed | Medium, Semibold, Bold, Extra Bold; Bold and Extra Bold in italic |
| Spectral | Regular, Medium, Semibold; Regular in italic |

Text, tickers and clocks have a Spacing and a Case row in the inspector.
Spacing is the room added after each letter, in thousandths of the font's
size: 80 opens capitals out as a strap's label wants, and a number below
0 sets letters closer. It takes -200 to 1000. Case draws the text in
capitals or as typed; the text itself, and what a field or a feed gives
it, is not changed. Figures are drawn at one width wherever the font has
such figures, so a clock or a score does not shift as its numbers change.

**Shadows.** Text and shapes cast a shadow, switched on in the inspector's
Shadow section, with a color, an offset across and down, and a blur. A
shape's shadow follows its form and its corners, and starts as a soft
drop under it. A shape with a clear fill and a blurred shadow is a glow.
A line casts none.

Between the two, a layer can do something while it is on air, picked in
the inspector's On air row:

| On air | Does |
|---|---|
| None | stays as it is |
| Pulse | grows about its centre and comes back |
| Breathe | fades part of the way out and comes back |
| Sway | moves right and comes back (left with an amount below 0) |
| Bob | moves down and comes back (up with an amount below 0) |

with an amount (percent for a pulse or a breathe, pixels for a sway or a
bob), a period (the seconds there and back), a delay after the layer has
come in, an easing, and whether it loops for as long as the graphic is on
air or plays once. It starts from the layer as it is and goes on through
the out, so the graphic never jumps when it is taken out.

Play the template's animation on the canvas from the toolbar (or View >
Play the Animation): in, a while on, out. Pressed again it stops, and the
canvas shows every layer where it was put.

**Timeline.** Under the canvas, the timeline shows the template's
animations on one ruler, a row for each layer in the layers list's order.
The ruler has two parts. On the left, In, timed from the take, runs on
into a tinted stretch marked "On air, until taken out": the graphic stays
on air for as long as you leave it there, so the stretch is only a second
long, or as long as the layers' on-air animations take to go round once.
On the right, after a break, Out is timed again from the moment the
graphic is taken out.

Each row has a bar for how its layer comes in, one for what it does on
air (starting when that layer is in, with a loop mark and a faint band
running on when it loops) and one for how it goes out, each named when
there is room. A cut is a small mark. Drag a bar to change its delay, and
its right edge to change how long it takes; it keeps to steps of 0.05 s,
or hundredths with Shift held. A drag is one step to undo, and the
inspector shows the same numbers. Click a row's name to select its layer.

Click or drag in the ruler to move the playhead: the canvas shows the
template at that moment, and the time is written beside the Play button
(In 0.35 s, On air 0.20 s, Out 0.10 s). Play, or Space, plays on from the
playhead, and holds it there when pressed again. A press on the canvas
lets the moment go. None of this goes to the outputs. The timeline's top
edge drags to make it taller, and the arrow beside its name folds it away.

Cmd-Z undoes the last change to the project (a field set, a layer moved,
an item added), up to 200 of them, and Cmd-Shift-Z redoes. What is on air
is not undone, and nor is a field value a remote has set: it stays as the
remote set it until you type over it.

**Samples.** File > Samples (or From samples under +) opens ready-made sets
to use as they are or change, each with a rundown that plays them in the
order a show runs. Pick a set and a theme, see every graphic drawn small,
then open them as a new project or add them to this one.

The samples are made the way a network's graphics are: on a 4 pixel grid
inside the title-safe area, in the typefaces the app carries (heavy
condensed headlines against small, widely spaced capital labels, nothing
under 24 pixels, figures all one width), on panels that run from light to
dark with a line of light on their top edge and a soft shadow under them,
so they read over a bright, busy picture and over a dark one. Tabs ride
the edge of the bar they flag, and every text is on a panel at a contrast
of 4.5 to 1 or better. Tests hold every sample to those rules.

| Set | Its look | Graphics |
|---|---|---|
| Streamer | round and friendly: pills, discs, soft cards with a key shape riding their edge | Starting soon (a countdown on a card), Be right back, Thanks for watching, new follower alert, new subscriber alert, socials tag, now playing with level bars, webcam frame, topic card, stream timer with a live dot, schedule ticker, chat box frame |
| News | dense and square: a key down the left of every strap, tabs riding the top edge of their bar | two-line name strap, breaking bar with its tab, headlines ticker with a cap and a clock cell, location bug with a live dot, full-screen headline beside a field of the key color, quote card, clock, two-way with matched tags |
| Sports | bold condensed capitals and big numerals: score cells cut out of light, a chip of each side's color | scorebug with a period, a game clock and a flag that hangs under it, player strap with a number block taller than its bar, goal sting, full-time board, match stats with bars each way from the middle, up next |
| Esports | everything leans: italic capitals, parallelograms with hard cuts, glows | versus split on the diagonal, match bar with series pips, caster strap, player cam tag, break with a countdown, winner |
| Podcast | warm and editorial: serif names, a disc overlapping the end of each strap, thin rules | episode title, guest straps left and right, topic bar, quote card, sponsor read card, on air with a recording light and a timer, end card |
| Conference | restrained and typographic: a serif, hairline rules and one thin key line, generous space | session title, speaker strap with the company in its own cell, agenda (times in a column), holding slide with a countdown, questions prompt, sponsors in tiers |
| Worship | calm and centred: a serif, a small diamond and a short rule, light behind the words | welcome, lyrics as a lower third and full screen, scripture (a long verse stays readable), reading strap, speaker strap, giving and notices card, countdown |

Every set also shows what layers can do while on air, so a sample opened
in Design has In, On air and Out bars in its timeline: a live dot or a
recording light that beats, a Breaking tab and a flag that breathe, a
score and a follower badge that swell once as they land, waiting dots and
level bars that bob one after another, stripes that sway, rings and light
that breathe. Words to be read never move.

Themes: Midnight, Daylight, Neon, Mono, Sunset, Forest, Ocean, Crimson,
Gold and Pastel. A theme is a package and not a change of color: a
neutral for panels (near black or near white, lighter at the top), the
line of light on their edge and the shadow under them, one key color
running between two shades of one hue, one highlight for the thing to
look at and what is written on it, how heavy headlines are, how widely
small labels are spaced, and how round corners are. Every theme's text is
checked to read clearly (WCAG contrast, 4.5 to 1) on its panels, its key,
its highlight and its backdrops. Full screens go on layer 1, so each
replaces the last; straps, cards and bugs stack above.

Some samples changed what they are, and with it their fields: the sports
stats table now compares the two sides (`Stat 1` to `Stat 4`, `Home 1` to
`Home 4`, `Away 1` to `Away 4`), the podcast chapter is `topic`, the
conference break is a holding slide with a countdown and its sponsor
thanks is in tiers (`Tier 1` to `Tier 3`, `Sponsors 1` to `Sponsors 3`),
and the worship notices ticker became the giving and notices card.

**Fields.** Text with `{Name}` in it shows the value an item gives Name.
A template's fields are the names its text uses; each has a default.
`{Feed:ref}` shows a value from a data feed (below), in text, ticker items
and item fields alike. On the canvas, values that come from fields are
marked (the field button above the canvas turns this off) and named when
the pointer is over them. While text is edited, each `{Name}` is a token:
the caret and Backspace take it whole. Insert field, above the canvas,
puts one in, or makes a new field.

Editing text on the canvas and typing in the panels work as text does
anywhere on the computer: click, drag, Shift-click, double- and
triple-click to select; Option (Ctrl on Windows and Linux) for words and
Cmd for lines; cut, copy, paste; accents and the emoji picker. On the
canvas, Enter starts a new line and Escape or Cmd-Enter finishes. In the
panels, the canvas shows a value as it is typed; Enter (Cmd-Enter where a
field takes several lines) or leaving the field sets it, Escape puts back
what it held.

**Playout** (Cmd-2). The rundown lists items, each a template filled in.
The selected item is cued (a green light; red is on air, amber going
out): fill in its fields there. Preview shows them as they are typed,
and Take puts on air what Preview shows, typed values included. Preview
shows what program will be once Take puts it on air: everything on air
stays, except what is going out, and the item takes the place of
whatever is on its layer. With Over program off, preview shows the cued
item alone. Program, beside it, shows what is on air. Settings, under
Monitors, puts them side by side or top and bottom; Automatic picks
whichever shows them larger. Then:

| Key | Does |
|---|---|
| Enter, Space, or Take | takes the cued item to air, and cues the next one |
| Down, or Skip | cues the next item without taking it |
| Cmd-U, or Update Live (under the item's fields) | puts the cued item's changed fields, and its template if that was edited, into its graphic on air |
| Shift-Enter, or Out | takes out what was taken last |
| Out beside a layer, or Take out from an item's menu | takes out that layer, or that item |
| Cmd-Backspace, or All out | takes everything out |
| Double-click | takes an item |

With Advance after take off (at the foot of the rundown), the item taken
stays cued. After the last item nothing is cued, so nothing goes to air
twice by mistake.

A graphic on air stays as it was taken. Editing its item or its template,
in the designer included, changes what the next take shows; Update Live
puts the changes into the graphic on air, in place.

Each item goes on a playout layer (1 at the bottom). Taking an item
replaces what is on its layer, so a new lower third takes over from the
last one while a clock and a ticker on other layers stay. An item set to
Clear all on take (On take, in its fields) takes everything else out
instead, as a full-screen does. An item can go out by itself a set number
of seconds after it is in (Out after; empty or 0, it stays on).

A graphic on air keeps the values it was taken with. Editing a live
item's fields shows in Preview and marks its row Changed; Update Live puts
the new values on air in place, without playing it in again. Values from a
data feed change on air as the feed does.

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
| Syphon (macOS) | apps on this Mac, with alpha |
| Spout (Windows) | apps on this PC, with alpha |
| Displays | a full-screen window on any other display: the fill, or the fill and the key side by side |

Each output carries the graphics with their alpha, or as two sources,
"Name Fill" (the color on black) and "Name Key" (the alpha as grey), for
switchers that key from a pair; the two always go out together, frame
for frame. Outputs are listed under the project's
name, or a name set in Settings. An output that will not open or stops,
or a display window that will not open, is said in the status bar and
tried again, after a wait that doubles each time from a second to half
a minute. The canvas is 1280×720, 1920×1080 or
3840×2160.

## Remote control

Off until switched on in Settings. Entries are numbered by their place in
the rundown, from 1.

| Command | OSC (port 8100) | MIDI Show Control | MIDI notes and controllers |
|---|---|---|---|
| Take entry n | `/airsplice/graphics/take/<n>` or `/take n` | GO n | note n on any channel |
| Cue entry n (select it) | `/airsplice/graphics/cue/<n>` or `/cue n` | LOAD n | |
| Take the cued entry | `/airsplice/graphics/next` | GO with no cue | |
| Out on layer n | `/airsplice/graphics/out/<n>` or `/out n` | | |
| All out | `/airsplice/graphics/out` | STOP or GO OFF with no cue, ALL OFF, RESET | note 0, or controller 120 or 123 |
| Set a field | `/airsplice/graphics/set/<n>/<field>` with the value | | |
| Update entry n on air | `/airsplice/graphics/update/<n>`, or `/update` for the cued entry | | |

OSC is heard on every address of this computer unless Settings names one
(`127.0.0.1` for this computer alone, or the address it has on the show
network).

Control surfaces send 1 when a button is pressed and 0 when it is
released; the 0 is ignored. MIDI Show Control answers its device ID (0 to
111, 1 unless set) and the all-call (127), in any command format or only
video ones. airsplice-lighting can play graphics from its cues over OSC or
MSC.

A remote's take, out or update is timed from when its message arrived and
is in the next picture, whatever the window is doing. What is on air keeps
its own time altogether: animations, holds, tickers and clocks are moved
on and drawn 60 times a second on a thread of their own, so a busy window
never freezes a graphic or makes one go out late.

## Projects

The project being worked on is kept between launches, in the
configuration folder (`~/Library/Application Support/airsplice-graphics`
on macOS), with this computer's settings, written in the background as
it changes and before the app quits. If either file cannot be read, or was
written by a newer version of the app, it is not opened and not written
over: it is set aside beside where it was (`working.rejected.json`,
`settings.rejected.json`), the app starts with an empty project or its
usual settings, and the status bar says so. **Save** writes an `.airsplice`
file with the project under `graphics`. The file is written in the
background, so the window never waits on it; the title bar shows Edited
until it is written, and edits made while it is being written still count
as unsaved. If another Airsplice tool is saving the same file for more than
5 seconds, the save stops with a notice and can be tried again.

**One file for the whole show.** Every Airsplice tool reads and writes
`.airsplice` files: the player's playlist under `player`, this project
under `graphics`, the lighting show under `lighting` and the monitors
under `display`. Each tool opens its own section and keeps the others
(and any key it does not know) when it saves, so one file carries the
whole show and can be opened in every tool. The file and each section
have a `version`; a section from a newer version is refused rather than
misread, and a file without graphics in it is not opened. See
[docs/file-format.md](docs/file-format.md).

## Known limitations

- Data feeds are files; URLs are not read yet.
- MIDI input on Windows has been type-checked, not run. On Linux the ALSA
  sequencer path has not received real MIDI.
- Spout has been type-checked for Windows but not run.
- Two copies running on one computer share under the same output name.

## Typefaces

Barlow and Barlow Condensed (Copyright 2017 The Barlow Project Authors)
and Spectral (Copyright 2017 The Spectral Project Authors) are built into
the app under the SIL Open Font License 1.1. Each family's licence is
beside its files in `assets/fonts`, and
[assets/fonts/README.md](assets/fonts/README.md) says where they came
from.

## Development

How to build, the checks to run before a push, and how the code is laid
out are in [docs/development.md](docs/development.md) and
[docs/architecture.md](docs/architecture.md).
