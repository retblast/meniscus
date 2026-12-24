//! Toggle row widget: a labelled on/off control composed on the shared
//! Pebble face and `pebble::attach_face` tilt pipeline.
use crate::theme::{Tokens, controls, materials, pebble};
use gpui::{ElementId, Role, SharedString, Stateful, div, prelude::*, px};

/// A toggle row with its label and switch as one interactive Pebble surface.
///
/// The outer hit target stays fixed while the face and contents tilt together
/// under press through `pebble::attach_face`.
pub fn row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on: bool,
    tokens: &Tokens,
) -> Stateful<gpui::Div> {
    let label = label.into();
    let id = id.into();
    let radius = pebble::Shape::Rounded.radius(tokens);
    let ink = materials::frost_palette(tokens).1;
    let base = div()
        .id(ElementId::from(id.clone()))
        .debug_selector(move || id.to_string())
        .role(Role::Switch)
        .aria_label(label.clone())
        .aria_toggled(controls::toggled(on))
        .relative()
        .w_full()
        .min_h(px(tokens.controls.target))
        .flex()
        .items_stretch()
        .flex_shrink_0()
        .rounded(px(radius))
        .text_color(ink)
        .focusable()
        .tab_index(0)
        .hover(|style| style.text_bg(pebble::HOVER_MARK));
    let control = pebble::attach_face(base, radius, tokens, true, move |layer| {
        div()
            .relative()
            .w_full()
            .min_h(px(tokens.controls.target))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(radius))
            .child(pebble::face_layer(
                Some(false),
                true,
                pebble::Style::default(),
                radius,
                tokens,
            ))
            .when_some(layer, |row, layer| row.child(layer))
            .child(div().flex_1().min_w(px(0.)).truncate().child(label))
            .child(controls::switch(on, tokens))
            .into_any_element()
    });
    controls::focus_ring(control, radius, tokens)
}
