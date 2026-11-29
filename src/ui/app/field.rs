//! Typed fields: which ones there are, and the text of the one being typed
//! in.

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

/// A field being typed in: its text, edited at the end.
pub struct Editing {
    pub field: Field,
    pub text: String,
}

/// What a key did to a field being typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Enter: apply what was typed.
    Commit,
    /// Tab: apply it.
    Next,
    /// Escape: leave the field as it was.
    Cancel,
    Edited,
    /// Not a key for typing: left to others.
    Ignored,
}

impl Editing {
    pub fn new(field: Field, text: String) -> Self {
        Editing { field, text }
    }

    /// Apply a key: its name (`enter`, `backspace`, `a`), whether Shift is
    /// held, and the text it types, if any.
    pub fn key(&mut self, key: &str, shift: bool, typed: Option<&str>) -> Typed {
        match key {
            "enter" if shift && self.field.multiline() => {
                self.text.push('\n');
                Typed::Edited
            }
            "enter" => Typed::Commit,
            "tab" => Typed::Next,
            "escape" => Typed::Cancel,
            "backspace" => {
                self.text.pop();
                Typed::Edited
            }
            _ => match typed.filter(|c| !c.chars().any(char::is_control)) {
                Some(ch) => {
                    self.text.push_str(ch);
                    Typed::Edited
                }
                None => Typed::Ignored,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_in_a_field() {
        let mut e = Editing::new(Field::TemplateName, "Lower".into());
        assert_eq!(e.key("space", false, Some(" ")), Typed::Edited);
        e.key("3", false, Some("3"));
        e.key("backspace", false, None);
        assert_eq!(e.text, "Lower ");
        assert_eq!(e.key("enter", true, None), Typed::Commit, "one line only");
        let mut t = Editing::new(Field::TickerLines, "One".into());
        assert_eq!(t.key("enter", true, None), Typed::Edited);
        t.key("t", false, Some("T"));
        assert_eq!(t.text, "One\nT");
        assert_eq!((t.key("tab", false, None), t.key("escape", false, None), t.key("up", false, None)), (Typed::Next, Typed::Cancel, Typed::Ignored));
    }
}
