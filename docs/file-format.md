# File format

Projects are saved in `.airsplice` files: the versioned YAML documents
AirSplice tools share, described in airsplice-player's
`crates/file/README.md`. The project is the `graphics` section. One file
can hold airsplice-player's playlist (`player`) and airsplice-lighting's
show (`lighting`) too, and each tool keeps the others' sections, and any
key it does not know, when it writes the file back.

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
    - name: Name
      text:
        text: '{Name}'
        style: {size: 54, weight: 700, color: '#FFFFFF', align: left, valign: middle}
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

### Templates

| Key | Meaning |
|---|---|
| `id` | unique in the project; items refer to it |
| `name` | its name |
| `layers` | drawn bottom first |
| `fields` | the names its text uses (`{Name}`), each with a `default` |

A layer has a `name`, a `frame` (`x`, `y`, `w`, `h` in canvas pixels from
the top left), an optional `opacity` (0 to 1), optional `in` and `out`
animations, and one of:

| Key | Holds |
|---|---|
| `text` | `text` (with placeholders) and a `style` |
| `shape` | `fill` (`solid: color`, or `gradient: {from, to, angle}`, angle in degrees, 0 left to right, 90 top to bottom), optional `radius` and `stroke: {color, width}` |
| `image` | `path` and `fit` (`contain`, `cover` or `stretch`) |
| `ticker` | `items` (`lines: text`, one item a line, or `feed: Feed:ref`), a `style`, `speed` (pixels a second) and a `separator` |
| `clock` | `clock` (`time_of_day: {format}`, `countdown: {seconds, format}` or `count_up: {format}`) and a `style` |

A style has `size` (pixels), `weight` (100 to 900), `color`, `align`
(`left`, `center`, `right`), `valign` (`top`, `middle`, `bottom`), and
optionally `font` (a family; absent for the system's sans serif),
`italic` and `shadow: {color, dx, dy, blur}`. Colors are `#RRGGBB` or
`#RRGGBBAA`.

A clock's format uses `HH` or `H` (hours), `hh` or `h` (12-hour), `mm` or
`m`, `ss` or `s`, `f` (tenths) and `a` (AM or PM); anything else is
written as it is.

An animation has a `kind` (`cut`, `fade`, `slide_left`, `slide_right`,
`slide_up`, `slide_down`, `wipe_right`, `wipe_left`, `wipe_down`,
`wipe_up`, `scale`), a `duration` and optional `delay` in seconds, and an
`easing` (`linear`, `ease_out`, `ease_in`, `ease_in_out`).

### Rundown

| Key | Meaning |
|---|---|
| `id` | unique in the project |
| `name` | its name |
| `template` | the template it fills in |
| `fields` | each field's value, with placeholders |
| `layer` | the playout layer it goes on, from 1 |
| `hold` | seconds after it is in that it goes out by itself; optional |

### Feeds

| Key | Meaning |
|---|---|
| `name` | what placeholders call it: `{Scores:B2}` |
| `path` | a CSV, JSON, XLSX or ODS file; relative paths are from the project file's folder |
| `sheet` | a spreadsheet's sheet; absent for the first |
