//! Typed fields: which ones there are, and the one being typed in: its
//! text, selection, keys and undo.

use std::ops::Range;
use std::rc::Rc;

use gpui::{Pixels, Point, point, px};
use unicode_segmentation::UnicodeSegmentation;

/// Which animation of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    In,
    Out,
}

/// Which color of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hue {
    Text,
    Shadow,
    Fill,
    GradientFrom,
    GradientTo,
    Stroke,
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
    /// A text layer's text.
    Text,
    Font,
    FontSize,
    Weight,
    Color(Hue),
    ShadowDx,
    ShadowDy,
    ShadowBlur,
    Radius,
    StrokeWidth,
    Angle,
    ImagePath,
    TickerLines,
    TickerFeed,
    TickerSpeed,
    TickerSeparator,
    ClockFormat,
    ClockSeconds,
    Duration(Way),
    Delay(Way),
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
    MscDevice,
}

impl Field {
    pub fn id(self) -> gpui::SharedString {
        format!("field-{self:?}").into()
    }

    /// Takes several lines: Shift-Enter starts a new one.
    pub fn multiline(self) -> bool {
        matches!(self, Field::Text | Field::TickerLines | Field::ItemField(_) | Field::FieldDefault(_))
    }
}

/// Where a field's text was drawn last, to turn positions into places in
/// the text and back: each paragraph (the text between newlines) wrapped
/// into lines, from the text's top left.
pub struct FieldLayout {
    /// Each paragraph's start in the text, its lines, and its top.
    pub paragraphs: Vec<(usize, gpui::WrappedLine, Pixels)>,
    pub line_height: Pixels,
    /// The text's top left in the window, scrolled.
    pub origin: Point<Pixels>,
    /// The whole text's width and height.
    pub size: gpui::Size<Pixels>,
}

/// Where a paragraph's lines wrap: the place each line after the first
/// starts at.
fn wraps(line: &gpui::WrappedLine) -> Vec<usize> {
    line.wrap_boundaries().iter().filter_map(|b| line.runs().get(b.run_ix).and_then(|r| r.glyphs.get(b.glyph_ix)).map(|g| g.index)).collect()
}

impl FieldLayout {
    /// Where the caret goes at `offset`: its top left, from the text's. A
    /// place where a line wraps is both the end of one line and the start
    /// of the next; `downstream` picks the start of the next.
    pub fn position(&self, offset: usize, downstream: bool) -> Point<Pixels> {
        for (start, line, top) in self.paragraphs.iter().rev() {
            if offset >= *start {
                let local = (offset - start).min(line.len());
                if downstream && let Some(k) = wraps(line).iter().position(|&w| w == local) {
                    return point(Pixels::ZERO, *top + self.line_height * (k + 1) as f32);
                }
                let p = line.position_for_index(local, self.line_height).unwrap_or_else(|| point(line.width(), Pixels::ZERO));
                return point(p.x, p.y + *top);
            }
        }
        Point::default()
    }

    /// The place in the text nearest `p` (from the text's top left): its
    /// start above the text, its end below it. And whether it is the start
    /// of a wrapped line (see `position`).
    pub fn index_at(&self, p: Point<Pixels>, len: usize) -> (usize, bool) {
        if p.y < Pixels::ZERO {
            return (0, false);
        }
        for (start, line, top) in &self.paragraphs {
            let height = line.size(self.line_height).height;
            if p.y < *top + height {
                let local = match line.closest_index_for_position(point(p.x.max(Pixels::ZERO), p.y - *top), self.line_height) {
                    Ok(i) | Err(i) => i,
                };
                let row = ((p.y - *top) / self.line_height) as usize;
                let downstream = row > 0 && wraps(line).get(row - 1) == Some(&local);
                return ((start + local).min(len), downstream);
            }
        }
        (len, false)
    }

    /// How many lines the text takes, wrapped.
    pub fn lines(&self) -> usize {
        self.paragraphs.iter().map(|(_, l, _)| l.wrap_boundaries().len() + 1).sum::<usize>().max(1)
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

/// How many edits to a field can be undone while typing in it.
const FIELD_UNDO: usize = 100;

/// A field being typed in: its text, the selection (empty: the caret),
/// text an input method is composing, and its own undo.
pub struct Editing {
    pub field: Field,
    pub text: String,
    /// Byte offsets on character boundaries.
    pub selection: Range<usize>,
    /// The caret is at the selection's start, not its end.
    pub reversed: bool,
    /// Text an input method is still composing (an accent, a character
    /// built from several keys).
    pub marked: Option<Range<usize>>,
    pub layout: Option<Rc<FieldLayout>>,
    /// How far a one-line field is scrolled to keep the caret in view.
    pub scroll: Pixels,
    /// The x that Up and Down keep to, while they are pressed in a row.
    pub goal_x: Option<Pixels>,
    /// The caret, where a line wraps, is at the next line's start.
    pub downstream: bool,
    pub drag: Option<Drag>,
    undo: Vec<(String, Range<usize>)>,
    redo: Vec<(String, Range<usize>)>,
    last: Kind,
}

/// What a key did to a field being typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Enter: apply what was typed.
    Commit,
    /// Tab: apply it and go to the next field.
    Next,
    /// Shift-Tab: apply it and go to the field before.
    Prev,
    /// Escape: leave the field as it was.
    Cancel,
    Edited,
    /// Not a key for moving or deleting: left to others, and to typing.
    Ignored,
}

/// The modifier keys that change what a key does in a field: a word at a
/// time (Option on a Mac, Control elsewhere), a line at a time (Command).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub word: bool,
    pub line: bool,
    /// Any modifier that keeps a key from typing.
    pub other: bool,
}

impl Held {
    pub fn of(m: &gpui::Modifiers) -> Self {
        let mac = cfg!(target_os = "macos");
        let word = if mac { m.alt } else { m.control };
        let line = mac && m.platform;
        Held { shift: m.shift, word, line, other: m.control || m.platform || m.alt || m.function }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Editing {
    /// Editing `text`, the caret at its end.
    pub fn new(field: Field, text: String) -> Self {
        let end = text.len();
        Editing { field, text, selection: end..end, reversed: false, marked: None, layout: None, scroll: Pixels::ZERO, goal_x: None, downstream: false, drag: None, undo: Vec::new(), redo: Vec::new(), last: Kind::Other }
    }

    /// Editing `text`, all of it selected, as a field Tab goes to.
    pub fn selecting_all(field: Field, text: String) -> Self {
        let mut e = Editing::new(field, text);
        e.selection = 0..e.text.len();
        e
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

    /// The caret to `offset`, nothing selected.
    pub fn move_to(&mut self, offset: usize) {
        let o = self.clamp(offset);
        self.selection = o..o;
        self.reversed = false;
        self.downstream = false;
        self.last = Kind::Other;
    }

    /// The selection's moving end to `offset`, the other end staying.
    pub fn select_to(&mut self, offset: usize) {
        let o = self.clamp(offset);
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

    /// Replace `range` with `new`, the caret after it. One-line fields
    /// take new lines as spaces.
    fn replace(&mut self, range: Range<usize>, new: &str, kind: Kind) {
        let new = if self.field.multiline() { new.replace("\r\n", "\n") } else { new.trim_end_matches(['\r', '\n']).replace("\r\n", " ").replace(['\r', '\n'], " ") };
        let range = self.clamp(range.start)..self.clamp(range.end.max(range.start));
        if kind == Kind::Other || kind != self.last || self.undo.is_empty() {
            self.undo.push((self.text.clone(), self.selection.clone()));
            if self.undo.len() > FIELD_UNDO {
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

    /// Undo the last edit made while typing in this field; false when
    /// there is none.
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

    fn prev(&self, at: usize) -> usize {
        self.text[..at].grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
    }

    fn next(&self, at: usize) -> usize {
        self.text[at..].graphemes(true).next().map_or(at, |g| at + g.len())
    }

    /// The start of the word before `at`: back past what is not a word,
    /// then past the word.
    fn word_back(&self, at: usize) -> usize {
        let before = &self.text[..at];
        let trimmed = before.trim_end_matches(|c: char| !is_word(c));
        trimmed.char_indices().rev().find(|(_, c)| !is_word(*c)).map_or(0, |(i, c)| i + c.len_utf8())
    }

    /// The end of the word after `at`.
    fn word_forward(&self, at: usize) -> usize {
        let after = &self.text[at..];
        let skip = after.len() - after.trim_start_matches(|c: char| !is_word(c)).len();
        let rest = &after[skip..];
        at + skip + rest.find(|c: char| !is_word(c)).unwrap_or(rest.len())
    }

    /// The word (or run of spaces or punctuation) at `at`, as a double
    /// click selects it; at a paragraph's end, the one before.
    pub fn word_at(&self, at: usize) -> Range<usize> {
        let at = self.clamp(at);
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
        let at = self.clamp(at);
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

    /// The start or end of the line the caret is on: the line as drawn
    /// when there is a layout, else the paragraph. And whether it is a
    /// wrapped line's start.
    fn line_edge(&self, at: usize, end: bool) -> (usize, bool) {
        match &self.layout {
            Some(l) => {
                let p = l.position(at, self.downstream);
                let x = if end { l.size.width + px(10_000.) } else { Pixels::ZERO };
                let (i, downstream) = l.index_at(point(x, p.y + l.line_height / 2.), self.text.len());
                (i, downstream && !end)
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
                let y = if up { p.y - l.line_height } else { p.y + l.line_height };
                (y >= Pixels::ZERO && y < l.size.height).then(|| l.index_at(point(x, y + l.line_height / 2.), self.text.len()))
            }
            None => {
                // By characters, without a layout.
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
                Some((self.text[from..to].char_indices().nth(column).map_or(to, |(i, _)| from + i), false))
            }
        }
    }

    /// Put the caret at a place found from the layout (moving the
    /// selection's end when `extend`).
    fn place(&mut self, (to, downstream): (usize, bool), extend: bool) {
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
            "enter" if held.shift && !held.other && self.field.multiline() => {
                self.type_text("\n");
                Typed::Edited
            }
            "enter" if !held.other => Typed::Commit,
            "tab" if !held.other && held.shift => Typed::Prev,
            "tab" if !held.other => Typed::Next,
            "escape" => Typed::Cancel,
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
                    if self.field.multiline() { self.vertical(from, up).unwrap_or(edge) } else { edge }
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

    const NONE: Held = Held { shift: false, word: false, line: false, other: false };
    const SHIFT: Held = Held { shift: true, ..NONE };
    const WORD: Held = Held { word: true, other: true, ..NONE };
    const LINE: Held = Held { line: true, other: true, ..NONE };

    fn typed(e: &mut Editing, s: &str) {
        for ch in s.split("").filter(|c| !c.is_empty()) {
            e.type_text(ch);
        }
    }

    #[test]
    fn typing_in_a_field() {
        let mut e = Editing::new(Field::TemplateName, "Lower".into());
        typed(&mut e, " 3");
        e.key("backspace", NONE);
        assert_eq!(e.text, "Lower ");
        assert_eq!(e.key("enter", SHIFT), Typed::Commit, "one line only");
        let mut t = Editing::new(Field::TickerLines, "One".into());
        assert_eq!(t.key("enter", SHIFT), Typed::Edited);
        typed(&mut t, "T");
        assert_eq!(t.text, "One\nT");
        assert_eq!((t.key("tab", NONE), t.key("tab", SHIFT), t.key("escape", NONE)), (Typed::Next, Typed::Prev, Typed::Cancel));
        assert_eq!(t.key("z", LINE), Typed::Ignored, "Command-Z is left to undo");
        assert_eq!(t.key("a", NONE), Typed::Ignored, "letters are typed by the input handler");
        let other = Held { other: true, ..NONE };
        assert_eq!((t.key("backspace", other), t.text.as_str()), (Typed::Ignored, "One\nT"), "Super-Backspace does nothing");
    }

    #[test]
    fn the_caret_moves_and_typing_goes_where_it_is() {
        let mut e = Editing::new(Field::LayerName, "héllo world".into());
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
        e.key("end", NONE);
        e.key("right", NONE);
        assert_eq!(e.split().1, "", "stops at the end");
        e.key("up", NONE);
        assert_eq!(e.cursor(), 0, "Up in one line goes to the start");
        e.key("down", NONE);
        assert_eq!(e.cursor(), e.text.len(), "and Down to the end");
        // An emoji made of several characters is one step.
        let mut f = Editing::new(Field::LayerName, "a👍🏽".into());
        f.key("left", NONE);
        assert_eq!(f.split(), ("a", "👍🏽"));
    }

    #[test]
    fn shift_selects_and_typing_replaces_the_selection() {
        let mut e = Editing::new(Field::LayerName, "one two three".into());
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
        e.select_all();
        e.key("backspace", NONE);
        assert_eq!(e.text, "");
        // Back past where the selection started: it turns round.
        let mut f = Editing::new(Field::LayerName, "abcdef".into());
        f.move_to(3);
        f.key("right", SHIFT);
        f.key("left", SHIFT);
        f.key("left", SHIFT);
        assert_eq!((f.selected(), f.reversed, f.cursor()), ("c", true, 2));
    }

    #[test]
    fn words_and_lines_at_a_time() {
        let mut e = Editing::new(Field::Text, "one two, three\nfour".into());
        e.key("left", WORD);
        assert_eq!(e.split().1, "four");
        e.key("left", WORD);
        assert_eq!(e.split().1, "three\nfour");
        e.key("left", WORD);
        assert_eq!(e.split().1, "two, three\nfour");
        e.key("right", WORD);
        assert_eq!(e.split().1, ", three\nfour");
        e.key("backspace", WORD);
        assert_eq!(e.text, "one , three\nfour");
        e.key("delete", WORD);
        assert_eq!(e.text, "one \nfour");
        e.key("left", LINE);
        assert_eq!(e.cursor(), 0);
        e.key("right", LINE);
        assert_eq!(e.split(), ("one ", "\nfour"));
        e.key("backspace", LINE);
        assert_eq!(e.text, "\nfour");
    }

    #[test]
    fn up_and_down_keep_the_column_in_several_lines() {
        let mut e = Editing::new(Field::TickerLines, "first line\nab\nthird line".into());
        e.key("up", NONE);
        assert_eq!(e.split().1, "\nthird line", "the line above is shorter: its end");
        e.key("up", NONE);
        assert_eq!(e.split().1, "rst line\nab\nthird line");
        e.key("up", NONE);
        assert_eq!(e.cursor(), 0, "the first line: to the start");
        e.key("down", LINE);
        assert_eq!(e.cursor(), e.text.len());
        e.key("up", Held { shift: true, ..LINE });
        assert_eq!(e.selected(), e.text, "Shift-Command-Up selects to the start");
    }

    #[test]
    fn clicks_select_words_and_paragraphs_and_drags_extend_them() {
        let mut e = Editing::new(Field::Text, "say hello, world\nnext line".into());
        assert_eq!(&e.text[e.word_at(6)], "hello");
        assert_eq!(&e.text[e.word_at(9)], ",");
        assert_eq!(&e.text[e.word_at(16)], "world", "at a paragraph's end, the word before");
        assert_eq!(&e.text[e.paragraph_at(20)], "next line");
        e.drag = Some(Drag { by: Unit::Word, from: e.word_at(6) });
        e.drag_to(13);
        assert_eq!(e.selected(), "hello, world");
        e.drag_to(1);
        assert_eq!((e.selected(), e.reversed), ("say hello", true), "back past the word: from its end");
        e.drag = Some(Drag { by: Unit::Char, from: 4..4 });
        e.drag_to(2);
        assert_eq!(e.selected(), "y ");
    }

    #[test]
    fn typing_undoes_in_runs_and_redoes() {
        let mut e = Editing::new(Field::LayerName, "Name".into());
        typed(&mut e, " one");
        e.key("left", NONE);
        typed(&mut e, "X");
        e.key("backspace", NONE);
        e.key("backspace", NONE);
        e.paste("PASTED");
        assert_eq!(e.text, "Name oPASTEDe");
        assert!(e.undo());
        assert_eq!(e.text, "Name oe", "the paste");
        assert!(e.undo());
        assert_eq!(e.text, "Name onXe", "both backspaces");
        assert!(e.undo());
        assert_eq!(e.text, "Name one", "the X");
        assert!(e.undo());
        assert_eq!(e.text, "Name", "the run of typing");
        assert!(!e.undo());
        assert!(e.redo());
        assert_eq!(e.text, "Name one");
    }

    #[test]
    fn pasting_into_one_line_makes_new_lines_spaces() {
        let mut e = Editing::new(Field::LayerName, String::new());
        e.paste("two\nlines\n");
        assert_eq!(e.text, "two lines");
        let mut m = Editing::new(Field::Text, String::new());
        m.paste("two\r\nlines");
        assert_eq!(m.text, "two\nlines");
    }

    #[test]
    fn an_input_method_composes_then_commits() {
        let mut e = Editing::new(Field::LayerName, "caf".into());
        e.compose(None, "´", Some(1..1));
        assert_eq!((e.text.as_str(), e.marked.clone()), ("caf´", Some(3..5)));
        e.type_text("é");
        assert_eq!((e.text.as_str(), e.marked.clone(), e.cursor()), ("café", None, 5));
        assert!(e.undo());
        assert_eq!(e.text, "caf", "composing and its result are one step");
    }
}
