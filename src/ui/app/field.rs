//! Typed fields: which ones there are and what they hold. And text being
//! edited on the canvas: its text, selection, keys and undo, with each
//! placeholder (`{Name}`) one token the caret steps over whole.

use std::ops::Range;
use std::rc::Rc;

use gpui::{Pixels, Point, point};
use unicode_segmentation::UnicodeSegmentation;

use crate::graphic::text::placeholders;
use crate::render::Geometry;

/// Which animation of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    In,
    Out,
}

/// Which paint of a layer: a shape's fill or outline, or the color of
/// text. Each is set with the same control: one color, or a gradient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaintOf {
    Fill,
    Stroke,
    Text,
}

/// Which color of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hue {
    Shadow,
    /// A paint's color, or where its gradient starts.
    Paint(PaintOf),
    /// Where a paint's gradient goes to.
    PaintTo(PaintOf),
}

/// Something that can be typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    TemplateName,
    LayerName,
    X,
    Y,
    W,
    H,
    Opacity,
    /// A text layer's text: edited on the canvas.
    Text,
    FontSize,
    /// Room after each letter, in thousandths of the font's size.
    Tracking,
    Color(Hue),
    ShadowDx,
    ShadowDy,
    ShadowBlur,
    Radius,
    StrokeWidth,
    /// A gradient's angle.
    Angle(PaintOf),
    /// A polygon's sides, or a star's points.
    Sides,
    /// How far out a star's inner corners are, in percent.
    Inner,
    /// How far a parallelogram's top is moved across.
    Slant,
    TickerLines,
    /// The column (or JSON pointer) a ticker reads from its feed.
    TickerColumn,
    TickerSpeed,
    TickerSeparator,
    ClockFormat,
    ClockSeconds,
    Duration(Way),
    Delay(Way),
    /// How far the on-air animation goes, in percent: a pulse's growth,
    /// or how much a breathe fades.
    OnAmount,
    /// How far it goes in pixels: a sway, or a bob.
    OnDistance,
    /// The seconds it takes to go there and back.
    OnPeriod,
    /// The seconds after the layer is in before it starts.
    OnDelay,
    /// A template field's default, by its place.
    FieldDefault(usize),
    ItemName,
    ItemLayer,
    ItemHold,
    /// The selected item's value for its template's field, by its place.
    ItemField(usize),
    FeedName(usize),
    FeedSheet(usize),
    OutputName,
    OscPort,
    OscAddress,
    MscDevice,
}

impl Field {
    pub fn id(self) -> gpui::SharedString {
        format!("field-{self:?}").into()
    }

    /// Takes several lines: Enter starts a new one, Cmd-Enter sets it.
    pub fn multiline(self) -> bool {
        matches!(self, Field::Text | Field::TickerLines | Field::ItemField(_) | Field::FieldDefault(_))
    }

    /// Part of the rundown item selected: what is typed in it is kept
    /// before that item is taken or another is selected.
    pub fn of_item(self) -> bool {
        matches!(self, Field::ItemName | Field::ItemLayer | Field::ItemHold | Field::ItemField(_))
    }

    /// A number: what one step of its stepper is, and its unit.
    pub fn number(self) -> Option<(f32, &'static str)> {
        Some(match self {
            Field::X | Field::Y | Field::W | Field::H | Field::ShadowDx | Field::ShadowDy | Field::ShadowBlur | Field::Radius | Field::StrokeWidth | Field::Slant => (1.0, "px"),
            Field::Sides => (1.0, ""),
            Field::Inner => (5.0, "%"),
            Field::FontSize => (1.0, "px"),
            Field::Tracking => (10.0, ""),
            Field::Opacity => (5.0, "%"),
            Field::Angle(_) => (15.0, "°"),
            Field::TickerSpeed => (10.0, "px/s"),
            Field::ClockSeconds => (10.0, "s"),
            Field::Duration(_) | Field::Delay(_) | Field::OnPeriod | Field::OnDelay => (0.1, "s"),
            Field::OnAmount => (1.0, "%"),
            Field::OnDistance => (1.0, "px"),
            Field::ItemLayer => (1.0, ""),
            Field::ItemHold => (1.0, "s"),
            Field::OscPort | Field::MscDevice => (1.0, ""),
            _ => return None,
        })
    }

    /// Changes what the designer or Preview draws, so it shows there as
    /// it is typed.
    pub fn previews(self) -> bool {
        !matches!(self, Field::FeedName(_) | Field::FeedSheet(_) | Field::OutputName | Field::OscPort | Field::OscAddress | Field::MscDevice | Field::TemplateName | Field::LayerName)
    }
}

/// Where a text layer being edited is drawn on the canvas, from the
/// renderer's own layout: the caret and selection land on the pixels that
/// go to air.
pub struct CanvasText {
    /// In canvas pixels, from the layer's top left.
    pub geometry: Geometry,
    /// Window pixels per canvas pixel.
    pub scale: f32,
    /// The layer's top left in the window.
    pub origin: Point<Pixels>,
}

impl CanvasText {
    pub fn line_height(&self) -> Pixels {
        Pixels::from(self.geometry.line_height * self.scale)
    }

    /// Where the caret goes at `offset`: its top left, from the layer's,
    /// in window pixels. Where a line wraps, the end of one line is the
    /// start of the next; `downstream` picks the next.
    pub fn position(&self, offset: usize, downstream: bool) -> Point<Pixels> {
        let lines = &self.geometry.lines;
        let found = lines.iter().position(|l| l.start <= offset && offset <= l.end);
        let Some(mut i) = found else {
            return lines.last().map_or(Point::default(), |l| point(Pixels::from(l.x * self.scale), Pixels::from(l.top * self.scale)));
        };
        if downstream && let Some(n) = lines.get(i + 1).filter(|n| n.start == offset) {
            let _ = n;
            i += 1;
        }
        let l = &lines[i];
        let x = l
            .clusters
            .iter()
            .find_map(|c| {
                if c.start == offset {
                    Some(c.x)
                } else if c.start < offset && offset < c.end {
                    // Within a ligature: shared out by bytes.
                    Some(c.x + c.w * (offset - c.start) as f32 / (c.end - c.start) as f32)
                } else {
                    None
                }
            })
            .or_else(|| l.clusters.iter().filter(|c| c.end <= offset).map(|c| c.x + c.w).reduce(f32::max))
            .unwrap_or(l.x);
        point(Pixels::from(x * self.scale), Pixels::from(l.top * self.scale))
    }

    /// The place in the text nearest `p` (from the layer's top left, in
    /// window pixels), and whether it is a wrapped line's start.
    pub fn index_at(&self, p: Point<Pixels>, len: usize) -> (usize, bool) {
        let (x, y) = (f32::from(p.x) / self.scale, f32::from(p.y) / self.scale);
        let lines = &self.geometry.lines;
        if lines.is_empty() {
            return (len, false);
        }
        let h = self.geometry.line_height;
        let i = lines.iter().rposition(|l| y >= l.top).unwrap_or(0);
        let l = &lines[i];
        if i == lines.len() - 1 && y > l.top + h * 1.5 {
            return (len, false);
        }
        let at = l.clusters.iter().find(|c| x < c.x + c.w / 2.0).map_or(l.end, |c| c.start).clamp(l.start, l.end);
        let downstream = i > 0 && at == l.start && lines[i - 1].end == at;
        (at.min(len), downstream)
    }

    /// The whole text's height, in window pixels.
    pub fn height(&self) -> Pixels {
        Pixels::from(self.geometry.lines.last().map_or(0.0, |l| l.top + self.geometry.line_height) * self.scale)
    }
}

/// How a drag selects: by character, word or paragraph (one, two or
/// three clicks), from what the click selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drag {
    pub by: Unit,
    pub from: Range<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Char,
    Word,
    Paragraph,
}

/// What an edit was, so a run of typing undoes in one go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Typing,
    Deleting,
    Other,
}

/// How many edits can be undone while editing.
const UNDO: usize = 100;

/// A text layer being edited on the canvas: its text, the selection
/// (empty: the caret), text an input method is composing, and its own
/// undo.
pub struct Editing {
    pub field: Field,
    pub text: String,
    /// Byte offsets on character boundaries.
    pub selection: Range<usize>,
    /// The caret is at the selection's start, not its end.
    pub reversed: bool,
    /// Text an input method is still composing.
    pub marked: Option<Range<usize>>,
    pub layout: Option<Rc<CanvasText>>,
    /// The x that Up and Down keep to, while they are pressed in a row.
    pub goal_x: Option<Pixels>,
    /// The caret, where a line wraps, is at the next line's start.
    pub downstream: bool,
    pub drag: Option<Drag>,
    undo: Vec<(String, Range<usize>)>,
    redo: Vec<(String, Range<usize>)>,
    last: Kind,
}

/// What a key did to the text being edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Escape or Cmd-Enter: done editing.
    Done,
    Edited,
    /// Not a key for moving or deleting: left to others, and to typing.
    Ignored,
}

/// The modifier keys that change what a key does: a word at a time
/// (Option on a Mac, Control elsewhere), a line at a time (Command).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub word: bool,
    pub line: bool,
    /// Command on a Mac, Control elsewhere: Cmd-Enter.
    pub secondary: bool,
    /// Any modifier that keeps a key from typing.
    pub other: bool,
}

impl Held {
    pub fn of(m: &gpui::Modifiers) -> Self {
        let mac = cfg!(target_os = "macos");
        let word = if mac { m.alt } else { m.control };
        let line = mac && m.platform;
        Held { shift: m.shift, word, line, secondary: m.secondary(), other: m.control || m.platform || m.alt || m.function }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Editing {
    /// Editing `text`, the caret at its end.
    pub fn new(field: Field, text: String) -> Self {
        let end = text.len();
        Editing { field, text, selection: end..end, reversed: false, marked: None, layout: None, goal_x: None, downstream: false, drag: None, undo: Vec::new(), redo: Vec::new(), last: Kind::Other }
    }

    /// Where the caret is: the selection's moving end.
    pub fn cursor(&self) -> usize {
        if self.reversed { self.selection.start } else { self.selection.end }
    }

    /// The text before and after the caret.
    pub fn split(&self) -> (&str, &str) {
        self.text.split_at(self.cursor().min(self.text.len()))
    }

    pub fn selected(&self) -> &str {
        &self.text[self.selection.clone()]
    }

    /// The placeholders in the text: tokens the caret steps over whole.
    pub fn tokens(&self) -> Vec<Range<usize>> {
        placeholders(&self.text)
    }

    /// `offset` moved out of any token it falls inside, to the nearer edge.
    pub fn snap(&self, offset: usize) -> usize {
        let o = self.clamp(offset);
        match self.tokens().into_iter().find(|t| t.start < o && o < t.end) {
            Some(t) if o - t.start <= t.end - o => t.start,
            Some(t) => t.end,
            None => o,
        }
    }

    /// The caret to `offset`, nothing selected.
    pub fn move_to(&mut self, offset: usize) {
        let o = self.snap(offset);
        self.selection = o..o;
        self.reversed = false;
        self.downstream = false;
        self.last = Kind::Other;
    }

    /// The selection's moving end to `offset`, the other end staying.
    pub fn select_to(&mut self, offset: usize) {
        let o = self.snap(offset);
        let anchor = if self.reversed { self.selection.end } else { self.selection.start };
        self.selection = anchor.min(o)..anchor.max(o);
        self.reversed = o < anchor;
        self.downstream = false;
        self.last = Kind::Other;
    }

    pub fn select_all(&mut self) {
        self.selection = 0..self.text.len();
        self.reversed = false;
        self.last = Kind::Other;
    }

    /// `offset` within the text, on a character boundary.
    fn clamp(&self, offset: usize) -> usize {
        let mut o = offset.min(self.text.len());
        while !self.text.is_char_boundary(o) {
            o -= 1;
        }
        o
    }

    /// Replace `range` with `new`, the caret after it.
    fn replace(&mut self, range: Range<usize>, new: &str, kind: Kind) {
        let new = new.replace("\r\n", "\n").replace('\r', "\n");
        let range = self.clamp(range.start)..self.clamp(range.end.max(range.start));
        if kind == Kind::Other || kind != self.last || self.undo.is_empty() {
            self.undo.push((self.text.clone(), self.selection.clone()));
            if self.undo.len() > UNDO {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.text.replace_range(range.clone(), &new);
        let end = range.start + new.len();
        self.selection = end..end;
        self.reversed = false;
        self.marked = None;
        self.goal_x = None;
        self.downstream = false;
        self.last = kind;
    }

    /// Type `new` over the selection (or what is being composed).
    pub fn type_text(&mut self, new: &str) {
        let range = self.marked.clone().unwrap_or(self.selection.clone());
        self.replace(range, new, Kind::Typing);
    }

    /// Put `new` (a placeholder) over the selection, as one step to undo.
    pub fn insert(&mut self, new: &str) {
        let range = self.selection.clone();
        self.replace(range, new, Kind::Other);
    }

    /// Text an input method is composing, put over `range` (else what was
    /// being composed, else the selection), with `selected` within it.
    pub fn compose(&mut self, range: Option<Range<usize>>, new: &str, selected: Option<Range<usize>>) {
        let range = range.or(self.marked.clone()).unwrap_or(self.selection.clone());
        self.replace(range.clone(), new, Kind::Typing);
        self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        if let Some(sel) = selected {
            let (a, b) = (self.clamp(range.start + sel.start), self.clamp(range.start + sel.end));
            self.selection = a.min(b)..a.max(b);
        }
    }

    /// Paste `new` over the selection: one step to undo.
    pub fn paste(&mut self, new: &str) {
        let range = self.selection.clone();
        self.replace(range, new, Kind::Other);
    }

    /// Delete the selection: one step to undo.
    pub fn cut(&mut self) {
        let range = self.selection.clone();
        self.replace(range, "", Kind::Other);
    }

    /// Undo the last edit made while editing; false when there is none.
    pub fn undo(&mut self) -> bool {
        let Some((text, sel)) = self.undo.pop() else { return false };
        self.redo.push((std::mem::replace(&mut self.text, text), self.selection.clone()));
        self.selection = sel;
        self.reversed = false;
        self.marked = None;
        self.last = Kind::Other;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some((text, sel)) = self.redo.pop() else { return false };
        self.undo.push((std::mem::replace(&mut self.text, text), self.selection.clone()));
        self.selection = sel;
        self.reversed = false;
        self.marked = None;
        self.last = Kind::Other;
        true
    }

    /// One character (or token) back from `at`.
    fn prev(&self, at: usize) -> usize {
        if let Some(t) = self.tokens().into_iter().find(|t| t.end == at) {
            return t.start;
        }
        self.text[..at].grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
    }

    /// One character (or token) on from `at`.
    fn next(&self, at: usize) -> usize {
        if let Some(t) = self.tokens().into_iter().find(|t| t.start == at) {
            return t.end;
        }
        self.text[at..].graphemes(true).next().map_or(at, |g| at + g.len())
    }

    /// The start of the word before `at`: back past what is not a word,
    /// then past the word.
    fn word_back(&self, at: usize) -> usize {
        let before = &self.text[..at];
        let trimmed = before.trim_end_matches(|c: char| !is_word(c));
        let to = trimmed.char_indices().rev().find(|(_, c)| !is_word(*c)).map_or(0, |(i, c)| i + c.len_utf8());
        self.snap(to)
    }

    /// The end of the word after `at`.
    fn word_forward(&self, at: usize) -> usize {
        let after = &self.text[at..];
        let skip = after.len() - after.trim_start_matches(|c: char| !is_word(c)).len();
        let rest = &after[skip..];
        self.snap(at + skip + rest.find(|c: char| !is_word(c)).unwrap_or(rest.len()))
    }

    /// The word (or token, or run of spaces or punctuation) at `at`, as a
    /// double click selects it; at a paragraph's end, the one before.
    pub fn word_at(&self, at: usize) -> Range<usize> {
        let at = self.clamp(at);
        if let Some(t) = self.tokens().into_iter().find(|t| t.start <= at && at < t.end || (at == t.end && self.text[at..].starts_with(['\n', ' ']) || at == self.text.len() && at == t.end)) {
            return t;
        }
        let kind = |c: char| if is_word(c) { 0 } else if c.is_whitespace() { 1 } else { 2 };
        let (probe, c) = match self.text[at..].chars().next() {
            Some(c) if c != '\n' => (at, c),
            _ => match self.text[..at].chars().next_back() {
                Some(c) if c != '\n' => (at - c.len_utf8(), c),
                _ => return at..at,
            },
        };
        let k = kind(c);
        let same = |c: &char| kind(*c) == k && *c != '\n';
        let start = self.text[..probe].char_indices().rev().take_while(|(_, c)| same(c)).last().map_or(probe, |(i, _)| i);
        let end = self.text[probe..].char_indices().take_while(|(_, c)| same(c)).last().map_or(probe, |(i, c)| probe + i + c.len_utf8());
        start..end
    }

    fn para_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    fn para_end(&self, at: usize) -> usize {
        self.text[at..].find('\n').map_or(self.text.len(), |i| at + i)
    }

    /// The paragraph at `at`, as a triple click selects it.
    pub fn paragraph_at(&self, at: usize) -> Range<usize> {
        let at = self.clamp(at);
        self.para_start(at)..self.para_end(at)
    }

    /// The range a drag covers when it has reached `at`.
    pub fn drag_to(&mut self, at: usize) {
        let Some(drag) = self.drag.clone() else { return };
        let at = self.snap(at);
        let here = match drag.by {
            Unit::Char => at..at,
            Unit::Word => self.word_at(at),
            Unit::Paragraph => self.paragraph_at(at),
        };
        let (start, end) = (drag.from.start.min(here.start), drag.from.end.max(here.end));
        self.selection = start..end;
        self.reversed = here.start < drag.from.start;
        self.last = Kind::Other;
    }

    /// The start or end of the line the caret is on, as drawn (else the
    /// paragraph's), and whether it is a wrapped line's start.
    fn line_edge(&self, at: usize, end: bool) -> (usize, bool) {
        match &self.layout {
            Some(l) => {
                let p = l.position(at, self.downstream);
                let x = if end { Pixels::from(1e6) } else { Pixels::from(-1e6) };
                let (i, downstream) = l.index_at(point(x, p.y + l.line_height() / 2.), self.text.len());
                (self.snap(i), downstream && !end)
            }
            None if end => (self.para_end(at), false),
            None => (self.para_start(at), false),
        }
    }

    /// The place a line up or down from the caret, keeping to `goal_x`;
    /// none past the first or last line.
    fn vertical(&mut self, at: usize, up: bool) -> Option<(usize, bool)> {
        match self.layout.clone() {
            Some(l) => {
                let p = l.position(at, self.downstream);
                let x = *self.goal_x.get_or_insert(p.x);
                let y = if up { p.y - l.line_height() } else { p.y + l.line_height() };
                (y >= Pixels::ZERO && y < l.height()).then(|| {
                    let (i, d) = l.index_at(point(x, y + l.line_height() / 2.), self.text.len());
                    (self.snap(i), d)
                })
            }
            None => {
                let start = self.para_start(at);
                let column = self.text[start..at].chars().count();
                let (from, to) = if up {
                    let end = start.checked_sub(1)?;
                    (self.para_start(end), end)
                } else {
                    let end = self.para_end(at);
                    if end == self.text.len() {
                        return None;
                    }
                    (end + 1, self.para_end(end + 1))
                };
                Some((self.snap(self.text[from..to].char_indices().nth(column).map_or(to, |(i, _)| from + i)), false))
            }
        }
    }

    /// Put the caret at a place found from the layout (moving the
    /// selection's end when `extend`).
    pub fn place(&mut self, (to, downstream): (usize, bool), extend: bool) {
        if extend { self.select_to(to) } else { self.move_to(to) }
        self.downstream = downstream;
    }

    /// Apply a key: its name (`enter`, `backspace`, `left`) and the
    /// modifiers held. Keys that type are left to the input handler.
    pub fn key(&mut self, key: &str, held: Held) -> Typed {
        let at = self.cursor().min(self.text.len());
        let sel = self.selection.clone();
        let go = |this: &mut Self, to: (usize, bool)| {
            this.place(to, held.shift);
            Typed::Edited
        };
        if !matches!(key, "up" | "down") {
            self.goal_x = None;
        }
        match key {
            "escape" => Typed::Done,
            "enter" if held.secondary => Typed::Done,
            "enter" if !held.other => {
                self.type_text("\n");
                Typed::Edited
            }
            "left" | "right" => {
                let left = key == "left";
                let to = if held.line {
                    self.line_edge(at, !left)
                } else if held.word {
                    (if left { self.word_back(at) } else { self.word_forward(at) }, false)
                } else if !held.shift && !sel.is_empty() {
                    (if left { sel.start } else { sel.end }, false)
                } else if left {
                    (self.prev(at), false)
                } else {
                    (self.next(at), false)
                };
                go(self, to)
            }
            "home" | "end" => {
                let to = self.line_edge(at, key == "end");
                go(self, to)
            }
            "up" | "down" => {
                let up = key == "up";
                let edge = (if up { 0 } else { self.text.len() }, false);
                let to = if held.line {
                    edge
                } else {
                    let from = if !held.shift && !sel.is_empty() { if up { sel.start } else { sel.end } } else { at };
                    self.vertical(from, up).unwrap_or(edge)
                };
                let goal = self.goal_x;
                let r = go(self, to);
                self.goal_x = goal;
                r
            }
            "backspace" | "delete" if held.other && !held.word && !held.line => Typed::Ignored,
            "backspace" | "delete" => {
                let range = if !sel.is_empty() {
                    sel
                } else {
                    let forward = key == "delete";
                    let to = match (forward, held.line, held.word) {
                        (false, true, _) => self.line_edge(at, false).0,
                        (false, _, true) => self.word_back(at),
                        (false, ..) => self.prev(at),
                        (true, true, _) => self.line_edge(at, true).0,
                        (true, _, true) => self.word_forward(at),
                        (true, ..) => self.next(at),
                    };
                    at.min(to)..at.max(to)
                };
                self.replace(range, "", Kind::Deleting);
                Typed::Edited
            }
            _ => Typed::Ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { shift: false, word: false, line: false, secondary: false, other: false };
    const SHIFT: Held = Held { shift: true, ..NONE };
    const WORD: Held = Held { word: true, other: true, ..NONE };
    const LINE: Held = Held { line: true, secondary: true, other: true, ..NONE };

    fn typed(e: &mut Editing, s: &str) {
        for ch in s.split("").filter(|c| !c.is_empty()) {
            e.type_text(ch);
        }
    }

    #[test]
    fn enter_starts_a_line_and_escape_or_cmd_enter_finish() {
        let mut e = Editing::new(Field::Text, "One".into());
        assert_eq!(e.key("enter", NONE), Typed::Edited);
        typed(&mut e, "Two");
        assert_eq!(e.text, "One\nTwo");
        assert_eq!((e.key("escape", NONE), e.key("enter", LINE)), (Typed::Done, Typed::Done));
        assert_eq!(e.key("a", NONE), Typed::Ignored, "letters come through the input handler");
        assert_eq!(e.key("z", LINE), Typed::Ignored, "Cmd-Z is left to undo");
        let other = Held { other: true, ..NONE };
        assert_eq!((e.key("backspace", other), e.text.as_str()), (Typed::Ignored, "One\nTwo"), "Super-Backspace does nothing");
    }

    #[test]
    fn the_caret_moves_and_typing_goes_where_it_is() {
        let mut e = Editing::new(Field::Text, "héllo world".into());
        e.key("left", NONE);
        e.key("left", NONE);
        typed(&mut e, "X");
        assert_eq!(e.split(), ("héllo worX", "ld"));
        e.key("home", NONE);
        e.key("right", NONE);
        e.key("right", NONE);
        assert_eq!(e.split(), ("hé", "llo worXld"), "a character, not a byte");
        e.key("backspace", NONE);
        e.key("delete", NONE);
        assert_eq!(e.split(), ("h", "lo worXld"));
        let mut f = Editing::new(Field::Text, "a👍🏽".into());
        f.key("left", NONE);
        assert_eq!(f.split(), ("a", "👍🏽"), "an emoji with a skin tone is one step");
    }

    #[test]
    fn a_placeholder_is_one_token() {
        let mut e = Editing::new(Field::Text, "Hi {First Name}!".into());
        e.key("left", NONE);
        e.key("left", NONE);
        assert_eq!(e.split(), ("Hi ", "{First Name}!"), "stepped over whole");
        e.key("right", NONE);
        assert_eq!(e.split().1, "!");
        e.key("backspace", NONE);
        assert_eq!(e.text, "Hi !", "deleted whole");
        let mut f = Editing::new(Field::Text, "a {Name} b".into());
        assert_eq!((f.snap(4), f.snap(7)), (2, 8), "a click inside goes to the nearer edge");
        assert_eq!(&f.text[f.word_at(4)], "{Name}", "a double click takes it whole");
        f.move_to(5);
        assert_eq!(f.cursor(), 2);
        f.key("right", Held { shift: true, ..WORD });
        assert_eq!(f.selected(), "{Name}");
    }

    #[test]
    fn shift_selects_and_typing_replaces_the_selection() {
        let mut e = Editing::new(Field::Text, "one two three".into());
        e.key("left", Held { shift: true, ..WORD });
        assert_eq!(e.selected(), "three");
        e.key("left", Held { shift: true, ..WORD });
        assert_eq!(e.selected(), "two three");
        e.key("right", SHIFT);
        assert_eq!(e.selected(), "wo three", "the moving end moves");
        e.key("left", NONE);
        assert_eq!((e.selected(), e.cursor()), ("", 5), "Left with a selection goes to its start");
        e.key("right", Held { shift: true, ..LINE });
        typed(&mut e, "X");
        assert_eq!(e.text, "one tX");
    }

    #[test]
    fn up_and_down_keep_the_column_in_several_lines() {
        let mut e = Editing::new(Field::Text, "first line\nab\nthird line".into());
        e.key("up", NONE);
        assert_eq!(e.split().1, "\nthird line", "the line above is shorter: its end");
        e.key("up", NONE);
        assert_eq!(e.split().1, "rst line\nab\nthird line");
        e.key("up", NONE);
        assert_eq!(e.cursor(), 0, "the first line: to the start");
    }

    #[test]
    fn clicks_select_words_and_paragraphs_and_drags_extend_them() {
        let mut e = Editing::new(Field::Text, "say hello, world\nnext line".into());
        assert_eq!(&e.text[e.word_at(6)], "hello");
        assert_eq!(&e.text[e.paragraph_at(20)], "next line");
        e.drag = Some(Drag { by: Unit::Word, from: e.word_at(6) });
        e.drag_to(13);
        assert_eq!(e.selected(), "hello, world");
        e.drag_to(1);
        assert_eq!((e.selected(), e.reversed), ("say hello", true));
    }

    #[test]
    fn typing_undoes_in_runs_and_redoes() {
        let mut e = Editing::new(Field::Text, "Name".into());
        typed(&mut e, " one");
        e.key("left", NONE);
        typed(&mut e, "X");
        e.key("backspace", NONE);
        e.key("backspace", NONE);
        e.paste("PASTED");
        assert_eq!(e.text, "Name oPASTEDe");
        assert!(e.undo());
        assert_eq!(e.text, "Name oe");
        assert!(e.undo());
        assert_eq!(e.text, "Name onXe");
        assert!(e.undo());
        assert_eq!(e.text, "Name one");
        assert!(e.undo());
        assert_eq!(e.text, "Name");
        assert!(e.redo());
        assert_eq!(e.text, "Name one");
    }

    #[test]
    fn an_input_method_composes_then_commits() {
        let mut e = Editing::new(Field::Text, "caf".into());
        e.compose(None, "´", Some(1..1));
        assert_eq!((e.text.as_str(), e.marked.clone()), ("caf´", Some(3..5)));
        e.type_text("é");
        assert_eq!((e.text.as_str(), e.marked.clone(), e.cursor()), ("café", None, 5));
        assert!(e.undo());
        assert_eq!(e.text, "caf");
    }

    #[test]
    fn the_canvas_layout_maps_places_and_points() {
        use crate::render::{Cluster, Line};
        // "ab cd" wrapped after "ab ", drawn at twice the size.
        let c = |start, x| Cluster { start, end: start + 1, x, w: 10.0 };
        let g = Geometry {
            lines: vec![Line { top: 0.0, start: 0, end: 3, x: 0.0, clusters: vec![c(0, 0.0), c(1, 10.0), c(2, 20.0)] }, Line { top: 20.0, start: 3, end: 5, x: 0.0, clusters: vec![c(3, 0.0), c(4, 10.0)] }],
            line_height: 20.0,
        };
        let l = CanvasText { geometry: g, scale: 2.0, origin: Point::default() };
        let px = |v: f32| Pixels::from(v);
        assert_eq!(l.position(1, false), point(px(20.), px(0.)));
        assert_eq!(l.position(3, false), point(px(60.), px(0.)), "the wrap: end of the first line");
        assert_eq!(l.position(3, true), point(px(0.), px(40.)), "or the next line's start");
        assert_eq!(l.index_at(point(px(1.), px(50.)), 5), (3, true));
        assert_eq!(l.index_at(point(px(500.), px(5.)), 5), (3, false));
        assert_eq!(l.index_at(point(px(31.), px(45.)), 5), (5, false), "past the middle of the last character");
        assert_eq!(l.index_at(point(px(5.), px(400.)), 5), (5, false), "below the text: its end");
    }
}
