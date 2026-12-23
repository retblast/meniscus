//! Toggle row widget: a labelled on/off control composed on the shared
//! projective ghost face.
use crate::theme::{ControlState, Tokens, controls};
use gpui::{Role, SharedString, Stateful, div, prelude::*, px};

/// A toggle row with its label and switch as one composed Meniscus surface.
///
/// Wrap the returned control with [`controls::projective_press`] to add the
/// shared press physics, or use it directly when the parent already projects
/// its subtree.
pub fn row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on: bool,
    tokens: &Tokens,
) -> Stateful<gpui::Div> {
    let label = label.into();
    controls::projective_ghost(id, tokens, ControlState::Resting)
        .w_full()
        .gap_2()
        .role(Role::Switch)
        .aria_label(label.clone())
        .aria_toggled(controls::toggled(on))
        .child(controls::press_content(
            div().flex_1().min_w(px(0.)).truncate().child(label),
            tokens,
        ))
        .child(controls::press_content(
            controls::switch(on, tokens),
            tokens,
        ))
}
