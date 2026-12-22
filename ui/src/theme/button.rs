//! Unified Meniscus button and icon-button primitives.
//!
//! Header, toolbar, and statusbar buttons share the same matte sea-glass and
//! optical clear pebble surface, focus ring, lighting, and inner-face press physics.
use super::{ControlState, Tokens, pebble};
use gpui::{App, ClickEvent, SharedString, Window, prelude::*, px};

/// Resolve the [`ControlState`] for a button from its enabled and selected flags.
pub fn button_state(enabled: bool, selected: bool) -> ControlState {
    if !enabled {
        ControlState::Disabled
    } else if selected {
        ControlState::Selected
    } else {
        ControlState::Resting
    }
}

/// Shared sea-glass button with consistent Meniscus focus, lighting, and press physics.
pub fn button(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: bool,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    pebble::button(
        id,
        aria_label,
        content,
        Some(selected),
        enabled,
        tokens,
        on_click,
    )
}

/// Square icon button sharing the same Meniscus sea-glass styling and physics as [`button`].
pub fn icon_button(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    icon: impl IntoElement,
    selected: bool,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let size = px(tokens.controls.target);
    let content = gpui::div()
        .w(size)
        .h(size)
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(icon);
    pebble::button(
        id,
        aria_label,
        content,
        Some(selected),
        enabled,
        tokens,
        on_click,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_state_precedence() {
        assert_eq!(button_state(false, true), ControlState::Disabled);
        assert_eq!(button_state(false, false), ControlState::Disabled);
        assert_eq!(button_state(true, true), ControlState::Selected);
        assert_eq!(button_state(true, false), ControlState::Resting);
    }
}
