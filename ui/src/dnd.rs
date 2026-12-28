//! Shared drag-and-drop visual affordances.
//!
//! Pure styling helpers plus a small ghost card element. Reusable across
//! R-suite consumers.

use gpui::{IntoElement, Rgba, SharedString, div, prelude::*, px};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::{Tokens, materials};

/// Visual state of a drop target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DropTargetState {
    Idle,
    Active,
    Valid,
    Invalid,
}

/// Spec for the ghost card shown while dragging.
#[derive(Clone, Debug)]
pub struct DragGhostSpec {
    pub label: SharedString,
    pub count: usize,
    pub icon: Option<IconName>,
}

impl DragGhostSpec {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            count: 1,
            icon: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Border color for a drop target in the given state.
fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}

pub fn drop_target_border_color(state: DropTargetState, tokens: &Tokens) -> Rgba {
    let prefs = tokens.preferences();
    if prefs.high_contrast {
        return match state {
            DropTargetState::Idle => materials::to_rgba(tokens.fallbacks.edge),
            DropTargetState::Active => with_alpha(materials::to_rgba(tokens.accent), 0.55),
            DropTargetState::Valid => materials::to_rgba(tokens.accent),
            DropTargetState::Invalid => materials::to_rgba(tokens.colors.danger),
        };
    }
    match state {
        DropTargetState::Idle => materials::to_rgba(tokens.hairline),
        DropTargetState::Active => with_alpha(materials::to_rgba(tokens.accent), 0.55),
        DropTargetState::Valid => materials::to_rgba(tokens.accent),
        DropTargetState::Invalid => materials::to_rgba(tokens.colors.danger),
    }
}

/// Background for a drop target in the given state.
pub fn drop_target_background(state: DropTargetState, tokens: &Tokens) -> Rgba {
    let prefs = tokens.preferences();
    if prefs.high_contrast {
        return match state {
            DropTargetState::Idle => Rgba::default(),
            DropTargetState::Active => materials::to_rgba(tokens.colors.selection),
            DropTargetState::Valid => materials::to_rgba(tokens.accent),
            DropTargetState::Invalid => materials::to_rgba(tokens.colors.danger_wash),
        };
    }
    match state {
        DropTargetState::Idle => Rgba::default(),
        DropTargetState::Active => with_alpha(materials::to_rgba(tokens.accent), 0.25),
        DropTargetState::Valid => materials::to_rgba(tokens.accent),
        DropTargetState::Invalid => with_alpha(materials::to_rgba(tokens.colors.danger), 0.15),
    }
}

/// Render a matte sea-glass ghost card for an in-flight drag.
pub fn drag_ghost_card(spec: DragGhostSpec, tokens: &Tokens) -> impl IntoElement {
    let mut card = div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .rounded(px(tokens.radii.button))
        .bg(materials::to_rgba(tokens.accent))
        .text_color(materials::to_rgba(tokens.accent_ink));
    if let Some(icon) = spec.icon {
        card =
            card.child(render_icon(icon, materials::to_rgba(tokens.accent_ink)).into_any_element());
    }
    card = card.child(div().child(spec.label.clone()));
    if spec.count > 1 {
        card = card.child(div().child(format!("{}", spec.count)));
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dnd_drop_target_state_colors() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tokens = Tokens::default();
        let idle = drop_target_border_color(DropTargetState::Idle, &tokens);
        let valid = drop_target_border_color(DropTargetState::Valid, &tokens);
        let invalid = drop_target_border_color(DropTargetState::Invalid, &tokens);
        assert_ne!(valid, invalid);
        assert_ne!(idle, valid);
        Ok(())
    }

    #[test]
    fn test_dnd_drop_target_state_high_contrast()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut tokens = Tokens::default();
        let mut prefs = tokens.preferences();
        prefs.high_contrast = true;
        tokens.set_preferences(prefs);
        let valid = drop_target_border_color(DropTargetState::Valid, &tokens);
        let invalid = drop_target_border_color(DropTargetState::Invalid, &tokens);
        assert_ne!(valid, invalid);
        Ok(())
    }

    #[test]
    fn test_dnd_drop_target_states_are_distinct() {
        for high_contrast in [false, true] {
            let mut tokens = Tokens::default();
            let mut prefs = tokens.preferences();
            prefs.high_contrast = high_contrast;
            tokens.set_preferences(prefs);
            let states = [
                DropTargetState::Idle,
                DropTargetState::Active,
                DropTargetState::Valid,
                DropTargetState::Invalid,
            ];
            let borders: Vec<_> = states
                .iter()
                .map(|s| drop_target_border_color(*s, &tokens))
                .collect();
            let backgrounds: Vec<_> = states
                .iter()
                .map(|s| drop_target_background(*s, &tokens))
                .collect();
            for (i, a) in borders.iter().enumerate() {
                for b in &borders[i + 1..] {
                    assert_ne!(a, b);
                }
            }
            for (i, a) in backgrounds.iter().enumerate() {
                for b in &backgrounds[i + 1..] {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn test_dnd_drag_ghost_spec_builders() {
        let spec = DragGhostSpec::new("File").count(3).icon(IconName::Archive);
        assert_eq!(spec.label.as_ref(), "File");
        assert_eq!(spec.count, 3);
        assert!(spec.icon.is_some());
        let _ = drag_ghost_card(spec, &Tokens::default());
    }
}
