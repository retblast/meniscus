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
    let paper = materials::to_rgba(tokens.paper.background);
    // Dark themes darken the track toward black; light themes tint
    // toward ink. Blending toward ink unconditionally lightens dark
    // widgets (ink is near-white there).
    if 0.2126 * paper.r + 0.7152 * paper.g + 0.0722 * paper.b < 0.18 {
        materials::blend_toward(
            track,
            Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: track.a,
            },
            0.10,
        )
    } else {
        materials::blend_toward(track, Rgba { a: track.a, ..ink }, 0.10)
    }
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
    compact: bool,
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
            compact: false,
        }
    }

    /// Use denser footer dimensions when `compact` is `true`.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Set the circular Pebble icon. Calling this clears any previously set
    /// [`Widget::action`] so the decorative icon and inline action are mutually
    /// exclusive; the last call wins.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.action = None;
        self.icon = Some(icon);
        self.icon_content = None;
        self
    }

    /// Set custom circular Pebble content. Calling this clears any previously
    /// set [`Widget::action`]; the last call wins.
    pub fn icon_content(mut self, content: impl IntoElement) -> Self {
        self.action = None;
        self.icon_content = Some(content.into_any_element());
        self.icon = None;
        self
    }

    /// Set the quiet tabular metadata on the right.
    pub fn metadata(mut self, content: impl IntoElement) -> Self {
        self.metadata = Some(content.into_any_element());
        self
    }

    /// Add the optional inline action as the left circular Pebble. Calling this
    /// clears any decorative [`Widget::icon`] / [`Widget::icon_content`]; the
    /// last call wins.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        icon: IconName,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.icon = None;
        self.icon_content = None;
        self.action = Some(Action {
            label: label.into(),
            icon: Some(icon),
            content: None,
            on_click: Box::new(on_click),
        });
        self
    }

    /// Add the optional inline action with custom circular Pebble content.
    /// Calling this clears any decorative [`Widget::icon`] /
    /// [`Widget::icon_content`]; the last call wins.
    pub fn action_content(
        mut self,
        label: impl Into<SharedString>,
        content: impl IntoElement,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.icon = None;
        self.icon_content = None;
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
        let (height, diameter, pr, text_size, gap_px) =
            widget_metrics(self.compact, tokens.controls.target);
        let gap = px(gap_px);
        let radius = diameter / 2.;
        let icon_size = (diameter * 0.62).clamp(12., 16.);
        let style = pebble::Style::circle().raised(tokens);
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
        let interactive = circle_action.is_some();
        let circle_id = if interactive {
            format!("{}-action", self.id)
        } else {
            format!("{}-icon", self.id)
        };
        let mut control = div()
            .id(ElementId::from(circle_id))
            .role(if interactive {
                Role::Button
            } else {
                Role::Image
            })
            .relative()
            .size(px(diameter))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full();
        if interactive {
            control = control
                .aria_label(
                    circle_action
                        .as_ref()
                        .map(|action| action.label.clone())
                        .unwrap_or_default(),
                )
                .focusable()
                .tab_index(0)
                .hover(|style| style.text_bg(pebble::HOVER_MARK));
        }
        let control = pebble::attach_face(control, radius, tokens, interactive, move |layer| {
            div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius))
                .child(pebble::face_layer(None, interactive, style, radius, tokens))
                .when_some(layer, |circle, layer| circle.child(layer))
                .child(circle_content)
                .into_any_element()
        });
        let control = if let Some(action) = circle_action {
            let control = controls::focus_ring(control, radius, tokens);
            let handler = action.on_click;
            control.on_click(move |event, window, cx| {
                cx.stop_propagation();
                handler(event, window, cx);
            })
        } else {
            controls::block_panel_press(control)
        };
        let metadata = self.metadata.map(|content| {
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(text_size))
                .font_features(materials::tabular_numbers())
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .child(content)
        });
        let widget = div()
            .id(ElementId::from(self.id))
            .role(Role::Status)
            .aria_label(self.label)
            .relative()
            .flex()
            .items_center()
            .gap(gap)
            .pl(px(3.))
            .pr(px(pr))
            .h(px(height))
            .flex_shrink_0()
            .rounded_full()
            .bg(fill(tokens))
            .child(control)
            .when_some(metadata, |widget, metadata| widget.child(metadata));
        controls::block_panel_press(widget)
    }
}

fn widget_metrics(compact: bool, target: f32) -> (f32, f32, f32, f32, f32) {
    if compact {
        let height = (target - 6.).max(22.);
        (height, height - 4., 8., 11., 6.)
    } else {
        (target, target - 6., 10., 12., 8.)
    }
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
    fn test_ui_widget_fill_dark_saturated_blue_uses_luminance() {
        let mut tokens = Tokens::default();
        tokens.set_compositor_blur(crate::theme::BlurCapability::Supported);
        // Saturated blue: channel sum is 1.0 (> 0.35) but luminance is 0.0722 (< 0.18).
        tokens.paper.background = crate::theme::Color::from_rgb(0, 0, 255);
        let track = materials::to_rgba(tokens.controls.segmented.track);
        let expected = materials::blend_toward(
            track,
            gpui::Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: track.a,
            },
            0.10,
        );
        assert_eq!(fill(&tokens), expected);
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

    #[test]
    fn test_ui_widget_icon_and_action_are_mutually_exclusive() {
        let action =
            status("a", "A")
                .icon(IconName::Info)
                .action("Play", IconName::Play, |_, _, _| {});
        assert!(action.icon.is_none());
        assert!(action.icon_content.is_none());
        assert!(action.action.is_some());
        let icon = status("b", "B")
            .action("Play", IconName::Play, |_, _, _| {})
            .icon(IconName::Info);
        assert!(icon.action.is_none());
        assert_eq!(icon.icon, Some(IconName::Info));
    }

    #[test]
    fn test_ui_widget_compact_builder() {
        let tokens = Tokens::default();
        let default_metrics = widget_metrics(false, tokens.controls.target);
        let compact_metrics = widget_metrics(true, tokens.controls.target);
        assert_eq!(default_metrics.0, tokens.controls.target);
        assert_eq!(default_metrics.1, tokens.controls.target - 6.);
        assert_eq!(default_metrics.2, 10.);
        assert_eq!(default_metrics.3, 12.);
        assert_eq!(default_metrics.4, 8.);
        assert_eq!(compact_metrics.0, (tokens.controls.target - 6.).max(22.));
        assert_eq!(compact_metrics.1, compact_metrics.0 - 4.);
        assert_eq!(compact_metrics.2, 8.);
        assert_eq!(compact_metrics.3, 11.);
        assert_eq!(compact_metrics.4, 6.);
        assert!(compact_metrics.0 < default_metrics.0);
        assert!(compact_metrics.1 < default_metrics.1);

        let default_widget = status("default-w", "Default").icon(IconName::Activity);
        assert!(!default_widget.compact);
        let compact_widget = status("compact-w", "Compact")
            .compact(true)
            .icon(IconName::Activity)
            .metadata("42%");
        assert!(compact_widget.compact);
        let _ = default_widget.build(&tokens);
        let _ = compact_widget.build(&tokens);
    }

    #[gpui::test]
    fn test_ui_widget_blocks_panel_press_on_status_area_and_static_circle(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::theme::controls;
        use gpui::{Context, Modifiers, MouseButton, Render, div, point, px};
        struct WidgetView;
        impl Render for WidgetView {
            fn render(
                &mut self,
                _window: &mut gpui::Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let tokens = Tokens::default();
                div().relative().size(px(220.)).child(
                    div().absolute().left(px(4.)).top(px(4.)).child(pill(
                        "sensors",
                        "System sensors",
                        IconName::Activity,
                        "CPU 12%",
                        &tokens,
                    )),
                )
            }
        }
        let (_view, visual) = cx.add_window_view(|_, _| WidgetView);
        visual.run_until_parked();
        // Status/metadata area to the right of the circular Pebble.
        visual.simulate_mouse_down(
            point(px(80.), px(19.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert!(visual.update(|_, cx| controls::test_panel_press_blocked(cx)));
        visual.simulate_mouse_up(
            point(px(80.), px(19.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        visual.update(|_, cx| controls::test_reset_panel_press(cx));
        // Static circular Pebble on the left when no action is set.
        visual.simulate_mouse_down(
            point(px(15.), px(19.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert!(visual.update(|_, cx| controls::test_panel_press_blocked(cx)));
    }
}
