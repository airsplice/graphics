# File format

Projects are saved in `.airsplice` files: the versioned YAML documents
Airsplice tools share, described in airsplice-common's
`crates/file/README.md`. The project is the `graphics` section. One file
can hold the whole show: airsplice-player's playlist (`player`),
airsplice-lighting's show (`lighting`) and airsplice-display's monitors
(`display`) too. Each tool opens its own section and keeps the others, and
any key it does not know, when it writes the file back. A save takes the
file's lock (`<file>.lock`) and gives up after 5 seconds, from a background
task, so another tool holding it never freezes the window.

```yaml
version: 1
graphics:
  version: 1
  width: 1920
  height: 1080
  templates:
  - id: t1
    name: Lower third
    layers:
    - name: Bar
      shape:
        fill:
          solid: '#141A26E6'
        radius: 6
      frame: {x: 120, y: 820, w: 900, h: 150}
      in: {kind: wipe_right, duration: 0.5, easing: ease_out}
      out: {kind: fade, duration: 0.3, easing: linear}
      on: {kind: breathe, amount: 0.2, period: 3, easing: ease_in_out}
    - name: Name
      text:
        text: '{Name}'
        style: {size: 54, weight: 700, color: '#FFFFFFFF', align: left, valign: middle}
      frame: {x: 160, y: 832, w: 840, h: 70}
    fields:
    - name: Name
      default: Name
  rundown:
  - id: 1
    name: Ada Lovelace
    template: t1
    fields:
      Name: Ada Lovelace
    layer: 1
    hold: 8
  feeds:
  - name: Scores
    path: scores.csv
```

## `graphics`

| Key | Meaning |
|---|---|
| `version` | the section's version, 1 |
| `width`, `height` | the canvas, in pixels |
| `templates` | the graphics to fill in |
| `rundown` | the items to play, in order |
| `feeds` | data files fields can read |

The section's `version` changes only when one of its keys changes meaning
or shape; adding an optional key does not change it. A project from a
newer version is refused before anything else in it is read.

A key this version does not know is kept as it was, and written back, on
the section itself and on each template, layer, field definition, rundown
item and feed (an older build opening a newer build's file does not strip
what it cannot use). So is one inside what a layer holds: its `frame`,
`style`, animations, paints and shape forms. One inside an object the
layer no longer writes, because it was changed into another kind of
layer or another kind of paint, goes with it.

### Templates

| Key | Meaning |
|---|---|
| `id` | unique in the project; items refer to it |
| `name` | its name |
| `layers` | drawn bottom first |
| `fields` | the names its text uses (`{Name}`), each with a `default` |

A layer has a `name`, a `frame` (`x`, `y`, `w`, `h` in canvas pixels from
the top left), an optional `opacity` (0 to 1), optional `hidden` and
`locked` (true when the layer is not drawn, or not picked on the canvas), optional `in` and `out`
animations, an optional `on` animation played while it is on air, and one of:

| Key | Holds |
|---|---|
| `text` | `text` (with placeholders) and a `style` |
| `shape` | `fill` (a paint: `solid: color`, or `gradient: {from, to, angle}`, angle in degrees, 0 left to right, 90 top to bottom), and optionally `form`, `radius` (a rectangle's corners), `stroke: {paint, width}` (inside the edge; files from before gradient outlines have `color` in place of `paint`, read as solid) and `shadow: {color, dx, dy, blur}` (below) |
| `image` | `path` (a PNG, JPEG, WebP, GIF or SVG file; a relative path is from the project file's folder, and a picture in that folder or under it is saved that way, written with `/`, so the folder can be moved to another computer; an absolute path is read as written. Saved to another folder, a relative path is written for the new folder, so the picture is still found) and `fit` (`contain`, `cover` or `stretch`) |
| `ticker` | `items` (`lines: text`, one item a line, or `feed: Feed:ref`), a `style`, `speed` (pixels a second) and a `separator` |
| `clock` | `clock` (`time_of_day: {format}`, `countdown: {seconds, format}` or `count_up: {format}`) and a `style` |

A shape's `form` is `rectangle` when absent, `ellipse`, `line` (from the
frame's top left to its bottom right, or with `{flip: true}` from its
bottom left to its top right; drawn with its `stroke`), `polygon: {sides}`
(pointing up), `star: {points, inner}` (`inner` 0 to 1, how far out the
inner corners are) or `parallelogram: {slant}` (pixels its top edge sits
right of its bottom, left when negative). Each fills its frame.

A shape's `shadow` is drawn under it, in its form and with its corners:
`color`, `dx` and `dy` (pixels it is moved right and down, left and up
when negative) and `blur` (pixels, 0 for a hard edge). It is absent when
the shape casts none. A shape whose fill is clear, with a blurred shadow,
is a glow. A line draws no shadow.

A style has `size` (pixels), `weight` (100 to 900), `color` (a color, or
`gradient: {from, to, angle}` across the text's box), `align`
(`left`, `center`, `right`), `valign` (`top`, `middle`, `bottom`), and
optionally `font` (a family; absent for the system's sans serif),
`italic`, `shadow: {color, dx, dy, blur}`, `tracking`, `case` and, for
text and clocks, `sizing`: absent for a fixed box (the frame: text wraps to its width and
is cut at its edges), `auto_width` (on its lines as typed, as wide and
high as the text, pinned in the frame by `align` and `valign`) or
`auto_height` (wrapped to the frame's width, as high as the text, pinned
by `valign`). Colors are written
`#RRGGBBAA`; `#RRGGBB` is read as opaque.

`tracking` is the room added after each letter, in thousandths of the
style's `size`: 80 is 0.08 em, and a number below 0 sets letters closer.
It is absent for 0, and drawn within -500 to 2000. `case` is `upper` to
draw the text in capitals, and absent (or `as_typed`) to draw it as
typed; the `text` in the file, and a field's value, stay as typed. Both
count when text is measured, so a box sized to its text fits what is
drawn. Figures are drawn at one width where the font has such figures
(OpenType `tnum`), so a clock or a score keeps its place as it changes.

A `font` can name a family on the computer or one built into the app:
`Barlow` (weights 400, 500, 600, 700), `Barlow Condensed` (500, 600, 700,
800, and 700 and 800 in italic) or `Spectral` (400, 500, 600, and 400 in
italic). The built-in families are drawn the same on macOS, Windows and
Linux.

A clock's format uses `HH` or `H` (hours), `hh` or `h` (12-hour), `mm` or
`m`, `ss` or `s`, `f` (tenths) and `a` (AM or PM); anything else is
written as it is.

An animation has a `kind` (`cut`, `fade`, `slide_left`, `slide_right`,
`slide_up`, `slide_down`, `wipe_right`, `wipe_left`, `wipe_down`,
`wipe_up`, `scale`), a `duration` and optional `delay` in seconds, and an
`easing` (`linear`, `ease_out`, `ease_in`, `ease_in_out`).

A layer's `on` is what it does while it is on air, between its `in` and
its `out`. It is absent when the layer does nothing.

| Key | Meaning |
|---|---|
| `kind` | `pulse` (grows about its centre and comes back), `breathe` (fades part of the way out and comes back), `sway` (moves right and comes back) or `bob` (moves down and comes back); `none` does nothing |
| `amount` | how far it goes: for `pulse` a part of its size (0.05 grows it by a twentieth; below 0 shrinks it), for `breathe` a part of its opacity (0 to 1), for `sway` and `bob` canvas pixels (below 0 for left, or up) |
| `period` | seconds to go there and back |
| `delay` | optional: seconds after the layer's own `in` is done before it starts |
| `easing` | how it goes there, as for `in` and `out`; it comes back the same way, mirrored. `ease_in_out` when absent |
| `repeat` | absent to go round and round for as long as the layer is on air, or `once` |

It starts from the layer as it is and comes back to it, and goes on
through the layer's `out` (sizes and opacities multiply, moves add), so
taking the graphic out does not make it jump. A build from before `on`
keeps the key as it found it and plays the layer without it.

### Rundown

| Key | Meaning |
|---|---|
| `id` | unique in the project |
| `name` | its name |
| `template` | the template it fills in |
| `fields` | each field's value, with placeholders |
| `layer` | the playout layer it goes on, from 1 |
| `hold` | seconds after it is in that it goes out by itself; optional |
| `on_take` | `clear` to take everything else out when it is taken; left out, it replaces what is on its layer |

### Feeds

| Key | Meaning |
|---|---|
| `name` | what placeholders call it: `{Scores:B2}` |
| `path` | a CSV, JSON, XLSX or ODS file; relative paths are from the project file's folder, and saved to another folder a relative path is written for the new folder, as a picture's is |
| `sheet` | a spreadsheet's sheet; absent for the first |
