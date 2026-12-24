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
use crate::theme::color::Opacity;
use crate::theme::materials;
use gpui::{App, ClickEvent, SharedString, Window, div, prelude::*, px};

pub use super::pebble::Style;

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

    /// The tone's colour: the accent in use or the danger ink. The neutral
    /// tone has none.
    pub(crate) fn tint(self, tokens: &Tokens) -> Option<Color> {
        match self {
            Self::Neutral => None,
            Self::Accent => Some(tokens.accent),
            Self::Danger => Some(tokens.colors.danger),
        }
    }

    /// The tone's wash over the droplet's body, at rest or on hover.
    ///
    /// The accent takes the droplet's own wash, and the danger ink the
    /// lighter one, because a wash strong enough for the accent would dull
    /// the red (section 4.1).
    pub(crate) fn wash(self, tokens: &Tokens, hovered: bool) -> Option<(Color, Opacity)> {
        let droplet = tokens.meniscus().droplet;
        let tint = self.tint(tokens)?;
        let wash = match self {
            Self::Accent => droplet.wash,
            Self::Danger => droplet.tone_wash,
            Self::Neutral => return None,
        };
        let percent = if hovered {
            (f32::from(wash.percent()) * droplet.hover_wash_scale).min(100.) as u8
        } else {
            wash.percent()
        };
        Some((tint, Opacity::from_percent(percent)))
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

/// Square icon button sharing the same Meniscus sea-glass styling and physics as [`button`].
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
    pebble::button(id, aria_label, content, selected, enabled, tokens, on_click)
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
/// The button uses the unified pebble interaction and press physics.
pub fn droplet(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    tone: Tone,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    styled(
        id,
        aria_label,
        content,
        tone.style(tokens),
        None,
        true,
        tokens,
        on_click,
    )
}

/// A filled pebble action with a leading theme icon and a label.
pub fn droplet_with_icon(
    id: impl Into<SharedString>,
    label: &'static str,
    icon: icons::IconName,
    tone: Tone,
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
    droplet(id, label, content, tone, tokens, on_click)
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
    }
}
