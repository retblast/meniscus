//! Flush status widget primitive for live ambient readouts on bars and panels.
//!
//! A Widget is a flat, slightly darker tinted stadium pill painted directly on
//! its parent panel. It seats a circular Pebble on the left and quiet tabular
//! metadata on the right. It is not a carved or recessed pocket; only the
//! circular Pebble on the left carries the optional inline action.
use crate::icons::{IconName, sized_icon};
use crate::theme::{Tokens, controls, materials, pebble};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, IntoElement, Rgba, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The flat tinted stadium fill of a Widget.
///
/// It is slightly darker than the parent sea-glass panel so the readout reads
/// as one quiet, flush pill with no inset border or shadow line.
pub fn fill(tokens: &Tokens) -> Rgba {
    let ink = materials::to_rgba(tokens.colors.ink);
    if tokens.uses_solid_fallbacks() || tokens.preferences().high_contrast {
        let base = materials::to_rgba(tokens.fallbacks.utility);
        return materials::blend_toward(base, Rgba { a: 1., ..ink }, 0.08);
    }
    let track = materials::to_rgba(tokens.controls.segmented.track);
    materials::blend_toward(track, Rgba { a: track.a, ..ink }, 0.10)
}

/// Quiet ink for the Widget metadata; tabular numerals are applied by the
/// widget helper.
pub fn metadata_ink(tokens: &Tokens) -> Rgba {
    materials::to_rgba(tokens.text.frost_2)
}

pub struct Action {
    label: SharedString,
    icon: Option<IconName>,
    content: Option<AnyElement>,
    on_click: Handler,
}

/// Builder for one flush status Widget.
pub struct Widget {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    icon_content: Option<AnyElement>,
    metadata: Option<AnyElement>,
    action: Option<Action>,
}

impl Widget {
    /// Start a Widget with a stable `id` and accessible `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            icon_content: None,
            metadata: None,
            action: None,
        }
    }

    /// Set the circular Pebble icon when no inline action is present.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self.icon_content = None;
        self
    }

    /// Set custom circular Pebble content when no inline action is present.
    pub fn icon_content(mut self, content: impl IntoElement) -> Self {
        self.icon_content = Some(content.into_any_element());
        self.icon = None;
        self
    }

    /// Set the quiet tabular metadata on the right.
    pub fn metadata(mut self, content: impl IntoElement) -> Self {
        self.metadata = Some(content.into_any_element());
        self
    }

    /// Add the optional inline action as the left circular Pebble.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        icon: IconName,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Action {
            label: label.into(),
            icon: Some(icon),
            content: None,
            on_click: Box::new(on_click),
        });
        self
    }

    /// Add the optional inline action with custom circular Pebble content.
    pub fn action_content(
        mut self,
        label: impl Into<SharedString>,
        content: impl IntoElement,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Action {
            label: label.into(),
            icon: None,
            content: Some(content.into_any_element()),
            on_click: Box::new(on_click),
        });
        self
    }

    /// Build the Widget with resolved tokens.
    pub fn build(self, tokens: &Tokens) -> Stateful<Div> {
        let ink = materials::to_rgba(tokens.colors.ink);
        let muted = metadata_ink(tokens);
        let diameter = tokens.controls.target - 6.;
        let icon_size = (diameter * 0.62).clamp(12., 16.);
        let style = pebble::Style::default();
        let (circle_content, circle_action): (AnyElement, Option<Action>) = match self.action {
            Some(mut action) => {
                let content = action.content.take().unwrap_or_else(|| {
                    sized_icon(action.icon.unwrap_or(IconName::Info), icon_size, ink)
                        .into_any_element()
                });
                (content, Some(action))
            }
            None => {
                let content = self.icon_content.unwrap_or_else(|| {
                    self.icon
                        .map(|icon| sized_icon(icon, icon_size, ink).into_any_element())
                        .unwrap_or_else(|| div().into_any_element())
                });
                (content, None)
            }
        };
        let circle_id = format!("{}-action", self.id);
        let circle_label = circle_action
            .as_ref()
            .map_or_else(|| self.label.clone(), |action| action.label.clone());
        let mut control = div()
            .id(ElementId::from(circle_id))
            .role(if circle_action.is_some() {
                Role::Button
            } else {
                Role::Image
            })
            .aria_label(circle_label)
            .relative()
            .size(px(diameter))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full();
        if circle_action.is_some() {
            control = control
                .focusable()
                .tab_index(0)
                .hover(|style| style.text_bg(pebble::HOVER_MARK));
        }
        let interactive = circle_action.is_some();
        let radius = diameter / 2.;
        let control = pebble::attach_face(control, radius, tokens, interactive, move |layer| {
            div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius))
                .child(pebble::face_layer(Some(false), true, style, radius, tokens))
                .when_some(layer, |circle, layer| circle.child(layer))
                .child(circle_content)
                .into_any_element()
        });
        let control = if let Some(action) = circle_action {
            let control = controls::focus_ring(control, radius_of(diameter), tokens);
            let handler = action.on_click;
            control.on_click(move |event, window, cx| handler(event, window, cx))
        } else {
            control
        };
        let metadata = self.metadata.map(|content| {
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .font_features(materials::tabular_numbers())
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .child(content)
        });
        div()
            .id(ElementId::from(self.id))
            .role(Role::Status)
            .aria_label(self.label)
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .pl(px(3.))
            .pr(px(10.))
            .h(px(tokens.controls.target))
            .flex_shrink_0()
            .rounded_full()
            .bg(fill(tokens))
            .child(control)
            .when_some(metadata, |widget, metadata| widget.child(metadata))
    }
}

fn radius_of(diameter: f32) -> f32 {
    diameter / 2.
}

/// Convenience constructor for a status Widget builder.
pub fn status(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Widget {
    Widget::new(id, label)
}

/// A complete status Widget with one icon, quiet metadata and an optional
/// inline circular Pebble action.
pub fn pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon: IconName,
    metadata: impl IntoElement,
    tokens: &Tokens,
) -> Stateful<Div> {
    status(id, label)
        .icon(icon)
        .metadata(metadata)
        .build(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_widget_fill_is_flat_and_slightly_darker() {
        let tokens = Tokens::default();
        let fallback = fill(&tokens);
        let surface = materials::to_rgba(tokens.fallbacks.utility);
        assert_eq!(fallback.a, 1.);
        assert!(fallback.r <= surface.r && fallback.g <= surface.g && fallback.b <= surface.b);
        let supported = {
            let mut tokens = Tokens::default();
            tokens.set_compositor_blur(crate::theme::BlurCapability::Supported);
            tokens
        };
        let translucent = fill(&supported);
        let track = materials::to_rgba(supported.controls.segmented.track);
        assert!(translucent.a <= 0.2);
        assert!((translucent.a - track.a).abs() < 1e-6);
        assert!(translucent.r <= track.r + 0.05);
        assert!(translucent.g <= track.g + 0.05);
    }

    #[test]
    fn test_ui_widget_builds_without_action_and_with_action() {
        let tokens = Tokens::default();
        let _ = pill(
            "sensors",
            "System sensors",
            IconName::Activity,
            "CPU 12%",
            &tokens,
        );
        let _ = status("media", "Now playing")
            .action("Pause", IconName::Pause, |_, _, _| {})
            .metadata("Track")
            .build(&tokens);
    }
}
