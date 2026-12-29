//! Unified Meniscus button and icon-button primitives.
//!
//! Every button uses the pebble interaction: the same shape, focus ring,
//! pointer light and projective press physics. Use [`button`] or
//! [`icon_button`] for clear tools, and [`styled`] with a [`Style`] fill/ink
//! (or the [`Tone`] convenience wrappers) for primary and destructive
//! actions. The former droplet implementation is gone; droplets are filled
//! pebble buttons.
use super::{ControlState, Tokens, pebble};
use crate::icons;
use crate::theme::Color;
use crate::theme::materials;
use gpui::{App, ClickEvent, Role, SharedString, Window, div, prelude::*, px};

pub use super::pebble::{Shape, Style};

/// The tone of a droplet: the colour that tints its glass. §4.2
///
/// A neutral droplet has no tone, so its shine is white. A tinted droplet's
/// shine is the tone lightened toward white, never plain white: a white
/// blob on coloured glass reads as grime, while a coloured shine reads as
/// light coming through the glass.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// No tint: the glass is white.
    Neutral,

    /// The accent in use.
    Accent,

    /// The danger ink.
    Danger,
}

impl Tone {
    /// The tone's ink: the colour its label is drawn in. §4.2
    pub fn ink(self, tokens: &Tokens) -> Color {
        match self {
            Self::Neutral => tokens.colors.ink,
            Self::Accent => tokens.accent_ink,
            Self::Danger => tokens.colors.danger,
        }
    }

    /// The pebble style for this tone: fill and text colour. All tones use the
    /// same pebble shape, press physics and focus ring.
    pub fn style(self, tokens: &Tokens) -> Style {
        let fill = match self {
            Self::Neutral => tokens.fallbacks.frost,
            Self::Accent => tokens.droplet.background,
            Self::Danger => tokens.colors.danger_wash,
        };
        Style::filled(fill, self.ink(tokens))
    }
}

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
///
/// `selected` is `Some(true)` or `Some(false)` for a toggle, and `None` for a
/// momentary action that reports no toggled state to assistive technology.
pub fn button(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    pebble::button(id, aria_label, content, selected, enabled, tokens, on_click)
}

/// Circular 1:1 icon button sharing the same Meniscus sea-glass styling and physics as [`button`].
///
/// Use this Pebble for single-element actions such as play/pause, tray icons
/// and workspace numbers.
pub fn icon_button(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    icon: impl IntoElement,
    selected: Option<bool>,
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
    let style = Style::circle();
    let control = pebble::control_with_face(
        id,
        aria_label,
        content,
        selected,
        selected,
        enabled,
        style,
        Role::Button,
        style.shape.radius(tokens),
        px(0.),
        tokens,
    );
    if enabled {
        control.on_click(on_click)
    } else {
        control
    }
}

/// Like [`icon_button`] but tracks an external focus handle.
#[expect(
    clippy::too_many_arguments,
    reason = "external focus handle is required by rterm's new_terminal_button to avoid a custom tool_focus wrapper"
)]
pub fn icon_button_with_focus(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    icon: impl IntoElement,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    focus_handle: &gpui::FocusHandle,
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
    let style = Style::circle();
    let control = pebble::control_with_face(
        id,
        aria_label,
        content,
        selected,
        selected,
        enabled,
        style,
        Role::Button,
        style.shape.radius(tokens),
        px(0.),
        tokens,
    );
    let control = if enabled {
        control.track_focus(focus_handle)
    } else {
        control
    };
    if enabled {
        control.on_click(on_click)
    } else {
        control
    }
}

/// A pebble button with a custom fill and ink.
#[expect(
    clippy::too_many_arguments,
    reason = "button id, label, content, state, style, tokens and callback are explicit UI inputs"
)]
pub fn styled(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    style: Style,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    pebble::button_with_style(
        id, aria_label, content, selected, enabled, style, tokens, on_click,
    )
}

/// A primary, neutral or destructive action: a filled pebble button.
///
/// This is a convenience wrapper over [`styled`] with [`Tone::style`].
/// Pass `selected: Some(bool)` only for a real toggle and `None` for a
/// momentary action. The button uses the unified pebble interaction and press
/// physics.
#[expect(
    clippy::too_many_arguments,
    reason = "id, label, content, tone, state, tokens and callback are explicit UI inputs"
)]
#[deprecated(note = "Use button::button or pebble::button_with_style instead.")]
pub fn droplet(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    tone: Tone,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    styled(
        id,
        aria_label,
        content,
        tone.style(tokens),
        selected,
        enabled,
        tokens,
        on_click,
    )
}

/// A filled pebble action with a leading theme icon and a label.
#[expect(
    clippy::too_many_arguments,
    reason = "id, label, icon, tone, state, tokens and callback are explicit UI inputs"
)]
#[deprecated(note = "Use button::button or pebble::button_with_style instead.")]
#[allow(deprecated, reason = "internal delegation to the deprecated wrapper")]
pub fn droplet_with_icon(
    id: impl Into<SharedString>,
    label: &'static str,
    icon: icons::IconName,
    tone: Tone,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let ink = materials::to_rgba(tone.ink(tokens));
    let icon_size = tokens.meniscus().droplet.label.icon;
    let content = div()
        .flex()
        .items_center()
        .gap(px(tokens.meniscus().droplet.label.gap))
        .child(icons::sized_icon(icon, icon_size, ink))
        .child(label);
    droplet(
        id, label, content, tone, selected, enabled, tokens, on_click,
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

    #[test]
    #[allow(deprecated, reason = "test covers the deprecated wrappers")]
    fn test_button_wrappers_accept_momentary_and_toggle_selection() {
        let tokens = Tokens::default();
        let _ = button(
            "momentary",
            "Momentary",
            "Go",
            None,
            true,
            &tokens,
            |_, _, _| {},
        );
        let _ = button(
            "toggle",
            "Toggle",
            "Pin",
            Some(true),
            true,
            &tokens,
            |_, _, _| {},
        );
        let _ = icon_button("close", "Close", "x", None, true, &tokens, |_, _, _| {});
        let _ = styled(
            "styled",
            "Styled",
            "Go",
            Style::default(),
            None,
            true,
            &tokens,
            |_, _, _| {},
        );
        let _ = droplet(
            "droplet-toggle",
            "Apply",
            "Apply",
            Tone::Accent,
            Some(true),
            false,
            &tokens,
            |_, _, _| {},
        );
        let _ = droplet_with_icon(
            "droplet-icon",
            "Apply",
            icons::IconName::Info,
            Tone::Accent,
            None,
            true,
            &tokens,
            |_, _, _| {},
        );
    }

    #[test]
    fn test_icon_button_with_focus_builds_with_focus_handle() {
        let tokens = Tokens::default();
        let app = gpui::TestApp::new();
        let focus_handle = app.read(|app| app.focus_handle());
        let _ = icon_button_with_focus(
            "new-terminal",
            "New terminal",
            "plus",
            None,
            true,
            &tokens,
            &focus_handle,
            |_, _, _| {},
        );
    }

    #[test]
    fn test_button_icon_uses_circle_shape() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tokens = Tokens::default();
        assert_eq!(Shape::Circle.radius(&tokens), tokens.controls.target / 2.);
        assert_eq!(
            Style::default().with_shape(Shape::Circle).shape,
            Shape::Circle
        );
        Ok(())
    }
}
