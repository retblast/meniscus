//! Level well, read-only indicator and loading bar widgets.
use crate::theme::{Tokens, controls};
use gpui::{Div, ElementId, SharedString, Stateful};

/// A framed container for a labelled numeric control and its slider.
pub fn well(id: impl Into<ElementId>, tokens: &Tokens) -> Stateful<Div> {
    controls::level_well(id, tokens)
}

/// A read-only level track for a percentage from 0 to 100.
pub fn indicator(percent: u8, tokens: &Tokens) -> Div {
    controls::level_indicator(percent, tokens)
}

/// An indeterminate loading bar.
pub fn loading_bar(id: impl Into<SharedString>, tokens: &Tokens) -> Stateful<Div> {
    controls::loading_bar(id, tokens)
}
