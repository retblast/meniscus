//! Raised sea-glass Well, quiet well header, read-only indicator and loading
//! bar widgets.
//!
//! A Well is a clickable Rounded-Rect Pebble container that shares the exact
//! sea-glass texture, optical clarity and soft edge absorption of panels and
//! Pebbles. Put a quiet [`header`] above a fluid [`crate::slider::slider`];
//! the slider stops click propagation so dragging never opens the Well detail.
use crate::icons::{IconName, sized_icon};
use crate::theme::{Tokens, controls, materials};
use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px};

/// A raised Rounded-Rect Pebble Well for a quiet header and fluid slider.
///
/// The caller adds an accessible label, the [`header`], the slider and the
/// optional click/detail handler. The Well itself is the Pebble surface; do
/// not stack another long Pebble button inside it.
pub fn well(id: impl Into<ElementId>, tokens: &Tokens) -> Stateful<Div> {
    controls::level_well(id, tokens)
}

/// A quiet Well header: icon, title, tabular value and chevron.
///
/// It is plain content for a [`well`], not a nested button. The Well surface
/// owns the click and press feedback.
pub fn header(
    icon: IconName,
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    tokens: &Tokens,
) -> Div {
    let (_, ink, secondary) = materials::frost_palette(tokens);
    div()
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_w(px(0.))
        .text_color(ink)
        .child(
            div()
                .flex_shrink_0()
                .child(sized_icon(icon, 15., secondary)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(title.into()),
        )
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .font_features(materials::tabular_numbers())
                .text_color(secondary)
                .child(value.into()),
        )
        .child(
            div()
                .flex_shrink_0()
                .child(sized_icon(IconName::ChevronRight, 15., secondary)),
        )
}

/// Alias for [`header`] for callers that name the owning primitive.
pub fn well_header(
    icon: IconName,
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    tokens: &Tokens,
) -> Div {
    header(icon, title, value, tokens)
}

/// A read-only level track for a percentage from 0 to 100.
pub fn indicator(percent: u8, tokens: &Tokens) -> Div {
    controls::level_indicator(percent, tokens)
}

/// An indeterminate loading bar.
pub fn loading_bar(id: impl Into<SharedString>, tokens: &Tokens) -> Stateful<Div> {
    controls::loading_bar(id, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_level_well_and_header_build() {
        let tokens = Tokens::default();
        let _ = well("volume-well", &tokens)
            .aria_label("Volume")
            .child(header(IconName::Volume2, "Volume", "65%", &tokens));
        let _ = well_header(IconName::Activity, "Steps", "4 / 8", &tokens);
        let _ = indicator(65, &tokens);
        let _ = loading_bar("loading", &tokens);
    }
}
