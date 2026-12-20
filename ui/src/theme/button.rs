//! Unified Meniscus button and icon-button primitives.
//!
//! Header, toolbar, and statusbar buttons share the same projective focus,
//! lighting, tilt, and press physics instead of local hover/active helpers.
use super::{ControlState, Tokens, controls};
use gpui::{App, ClickEvent, Role, SharedString, Window, prelude::*, px};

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

/// Shared projective button with consistent Meniscus focus, lighting, and press physics.
pub fn button(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: bool,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let state = button_state(enabled, selected);
    let mut node = controls::projective_ghost(id.into(), tokens, state)
        .role(Role::Button)
        .aria_label(aria_label)
        .aria_toggled(controls::toggled(selected))
        .min_w_0()
        .overflow_hidden()
        .child(content);
    if enabled {
        node = node.on_click(on_click);
    }
    controls::projective_press(node, tokens)
}

/// Square icon button sharing the same Meniscus physics as [`button`].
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
    let state = button_state(enabled, selected);
    let mut node = controls::projective_ghost(id.into(), tokens, state)
        .role(Role::Button)
        .aria_label(aria_label)
        .aria_toggled(controls::toggled(selected))
        .w(size)
        .h(size)
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(icon);
    if enabled {
        node = node.on_click(on_click);
    }
    controls::projective_press(node, tokens)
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
