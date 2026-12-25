//! Slider and ranged-slider widgets.
//!
//! The fluid slider is the only control with gentle liquid bounce. It also
//! stops mouse-down and click propagation so a slider inside a clickable Well
//! never opens the Well's detail view while dragging.
use crate::theme::{Tokens, controls};
use gpui::{App, Div, SharedString, Stateful, Window};

/// A slider from 0 to 100. `value` is `None` when the control cannot be read.
pub fn slider(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: Option<u8>,
    on_change: impl Fn(u8, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> Stateful<Div> {
    controls::slider(id, label, value, on_change, tokens)
}

/// A slider over an integer range other than 0..=100.
pub fn ranged_slider(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: Option<u8>,
    range: std::ops::RangeInclusive<u8>,
    on_change: impl Fn(u8, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> Stateful<Div> {
    controls::ranged_slider(id, label, value, range, on_change, tokens)
}
