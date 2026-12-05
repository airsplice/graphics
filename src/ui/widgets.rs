//! The few drawing helpers the views share that gpui-component does not
//! give: where an element was laid out, and text that is cut off rather
//! than wrapped.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Div, Pixels, SharedString, canvas, div, prelude::*};

use super::theme::mono_font;

pub type BoundsCell = Rc<Cell<Option<Bounds<Pixels>>>>;

/// `text` on one line, filling the rest of its row and cut off at its edge
/// when it does not fit: no ellipsis.
pub fn one_line(text: Div) -> Div {
    text.flex_1().min_w_0().overflow_hidden().whitespace_nowrap()
}

pub fn mono(text: impl Into<SharedString>) -> Div {
    div().font_family(mono_font()).child(text.into())
}

/// Records the bounds of the element it fills, as laid out.
pub fn bounds_probe(bounds: BoundsCell) -> impl IntoElement {
    canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
}
