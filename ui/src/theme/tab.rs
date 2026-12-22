//! Shared tab item and coupled content-panel press component.
//!
//! Pressing a tab item recedes and tilts the tab and its paired [`tab_panel`]
//! together using the same [`TabPress`] handle and `(depth, tilt)` plane, so
//! the tab ear and content panel move visually as one folder sheet. An optional
//! close button inside the tab is hit-test isolated so clicking or pressing it
//! never selects or depresses the tab or its panel.
use super::controls::{
    ButtonLightFocus, FOCUS_MARK, HoverFade, PressVisual, Pressure, ProjectedPressure,
    block_panel_press, focus_ring, press_position, projected_content,
};
use super::materials::to_rgba;
use super::pebble::face;
use super::{ControlState, Tokens};
use gpui::{
    App, BorderStyle, ClickEvent, ElementId, FontWeight, Hsla, MouseButton, Role, SharedString,
    Window, canvas, div, outline, prelude::*, px, rgba,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const HOVER_MARK: Hsla = Hsla {
    h: 0.2,
    s: 1.,
    l: 0.5,
    a: 0.,
};

/// Shared live press state linking a [`tab_item`] to its paired [`tab_panel`].
#[derive(Clone, Default)]
pub struct TabPress(pub(super) Rc<Cell<PressVisual>>);

impl TabPress {
    /// Returns the latest live press visual recorded by the linked tab.
    pub fn visual(&self) -> PressVisual {
        self.0.get()
    }
}

/// Callback invoked when a tab's optional close button is activated.
pub type TabCloseHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Resolve the coupled `(depth, tilt)` press plane shared by a tab and its panel.
pub fn panel_press_params(tokens: &Tokens) -> (f32, f32) {
    let depth = tokens.controls.lighting.panel_press_offset;
    let tilt = depth / tokens.controls.lighting.press_offset.max(depth).max(1.);
    (depth, tilt)
}

/// Map a live tab press visual to the coupled panel visual.
///
/// Returns `None` while idle so panels do not project or repaint at rest.
pub fn coupled_visual(visual: PressVisual) -> Option<PressVisual> {
    (visual.amount > 0.).then_some(visual)
}

/// Shared tab item matching Meniscus matte sea-glass styling and driving coupled
/// press state through `press`.
///
/// Unselected tabs stay optically clear at rest and reveal a faint sea-glass
/// boundary on hover or focus. Selected tabs wear a matte sea-glass surface.
/// When `on_close` is provided, the inner close button blocks the tab's press
/// and stops click propagation so closing never selects or depresses the tab
/// or its paired panel.
#[expect(
    clippy::too_many_arguments,
    reason = "Matches the existing public tab_item API across meniscus consumers"
)]
pub fn tab_item(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: bool,
    press: TabPress,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: Option<TabCloseHandler>,
    close_label: impl Into<SharedString>,
    tokens: &Tokens,
) -> impl IntoElement {
    let tab_id: SharedString = id.into();
    let close_id = SharedString::from(format!("{tab_id}-close"));
    let close_label: SharedString = close_label.into();
    let radius = tokens.radii.button;
    let pressure = Pressure::projective(tokens);
    let padding = px(tokens.controls.lighting.press_offset + 2.);
    let close_size = tokens.controls.target.min(24.);
    let close_hover_bg = rgba(0xffffff73);
    let tab_progress = press.0.clone();
    let visual_progress = press.0.clone();
    let (depth, tilt) = panel_press_params(tokens);
    let prefs = tokens.preferences();
    let accent = to_rgba(tokens.accent);
    let solid_fill = to_rgba(tokens.fallbacks.utility);
    let edge_color = to_rgba(tokens.fallbacks.edge);
    let duration = if prefs.reduced_motion {
        Duration::ZERO
    } else {
        tokens.motion.durations.small
    };
    let selected_face = face(ControlState::Selected, accent);
    let hover_face = face(ControlState::Hovered, accent);
    let press_face = face(ControlState::Pressed, accent);

    let bg_layer = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mark = window.text_style().background_color;
            let hovered = mark == Some(HOVER_MARK) || mark == Some(FOCUS_MARK);
            let active = visual_progress.get().amount.clamp(0., 1.);
            let amount = window.with_global_id("tab-sea-glass-hover".into(), |id, window| {
                window.with_element_state(id, |previous: Option<HoverFade>, window| {
                    let now = Instant::now();
                    let target = if hovered { 1. } else { 0. };
                    let mut fade = previous.unwrap_or_else(|| HoverFade::new(0., target, now));
                    if fade.target() != target {
                        fade = HoverFade::new(fade.amount(now, duration), target, now);
                    }
                    let amount = fade.amount(now, duration);
                    if amount != target {
                        window.request_animation_frame();
                    }
                    (amount, fade)
                })
            });
            let rest = [0.30, 0.10];
            let pos = if prefs.reduced_motion || prefs.high_contrast {
                rest
            } else if active > 0. {
                press_position(bounds, visual_progress.get().position)
            } else if mark == Some(HOVER_MARK) {
                press_position(bounds, window.mouse_position())
            } else {
                rest
            };
            if prefs.high_contrast {
                if selected || hovered || active > 0. {
                    window.paint_quad(
                        outline(bounds, edge_color, BorderStyle::Solid).corner_radii(px(radius)),
                    );
                }
                return;
            }
            if prefs.reduced_transparency {
                if selected || hovered || active > 0. {
                    window.paint_quad(gpui::fill(bounds, solid_fill).corner_radii(px(radius)));
                }
                return;
            }
            for (layer, opacity) in [
                (
                    &selected_face,
                    if selected {
                        (1. - active) * (1. - 0.12 * amount)
                    } else {
                        0.
                    },
                ),
                (
                    &hover_face,
                    if selected {
                        amount * (1. - active) * 0.35
                    } else {
                        amount * (1. - active)
                    },
                ),
                (&press_face, active),
            ] {
                if opacity > 0.
                    && let Some(layer) = layer
                {
                    layer.paint(bounds, pos, opacity, radius, window);
                }
            }
        },
    )
    .absolute()
    .inset_0();

    let selected_bg = to_rgba(tokens.paper.background);
    let selected_edge = if prefs.high_contrast {
        edge_color
    } else {
        tokens.paper.border.map_or(rgba(0x00000014), to_rgba)
    };
    let mut tab = div()
        .id(ElementId::from(tab_id))
        .role(Role::Tab)
        .aria_label(label)
        .aria_toggled(if selected {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .relative()
        .flex()
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .gap_2()
        .rounded_t(px(radius))
        .min_h(px(tokens.controls.target))
        .px_3()
        .when(selected, |tab| {
            tab.bg(selected_bg)
                .border_t_1()
                .border_l_1()
                .border_r_1()
                .border_color(selected_edge)
                .text_color(to_rgba(tokens.accent_ink))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .focusable()
        .tab_index(0)
        .hover(|s| s.text_bg(HOVER_MARK))
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        })
        .on_click(on_select);

    tab = pressure
        .track_where(tab, false, |_, _, cx| {
            !cx.default_global::<ButtonLightFocus>().control_down
        })
        .when(!selected, |tab| tab.child(bg_layer))
        .child(pressure.shade(radius, tokens, Some(press.0), None))
        .child(content);

    if let Some(on_close) = on_close {
        let close = block_panel_press(
            div()
                .id(ElementId::from(close_id))
                .role(Role::Button)
                .aria_label(close_label)
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(close_size))
                .min_h(px(close_size))
                .rounded(px(radius))
                .hover(move |style| style.bg(close_hover_bg))
                .focusable()
                .tab_index(0)
                .child("×")
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = true;
                    cx.stop_propagation();
                })
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_close(event, window, cx);
                }),
        );
        let close = focus_ring(close, radius, tokens);
        tab = tab.child(close);
    }

    let tab = focus_ring(tab, radius, tokens);
    projected_content(
        tab,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || tab_progress.get()),
            depth,
            tilt,
            padding,
            face: None,
        }),
    )
}

/// Wraps a tab's content panel with a shallow coupled `ProjectedPressure`
/// driven by the linked tab's [`TabPress`] handle.
///
/// Projective warping is skipped when `reduced_motion` or `high_contrast` is
/// enabled, while layout and hit targets remain unchanged.
pub fn tab_panel(content: impl IntoElement, press: &TabPress, tokens: &Tokens) -> impl IntoElement {
    let (depth, tilt) = panel_press_params(tokens);
    let progress = press.0.clone();
    let prefs = tokens.preferences();
    projected_content(
        content,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || progress.get()),
            depth,
            tilt,
            padding: px(0.),
            face: None,
        }),
    )
}

/// Ellipsized tab label that shrinks and clips inside its parent tab.
pub fn tab_label(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text.into())
}

/// Horizontal tab strip with overflow clipping and an isolated empty drag spacer.
///
/// `on_drag_start` is attached only to the empty spacer `div().flex_1().min_w_0()`,
/// never to an overlay behind the tabs, so dragging a tab cannot move the window.
pub fn tab_strip(
    id: impl Into<SharedString>,
    tabs: impl IntoElement,
    trailing: Option<gpui::AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let mut row = div()
        .id(ElementId::from(id.into()))
        .flex()
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .min_w_0()
                .overflow_hidden()
                .child(tabs),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .on_mouse_down(MouseButton::Left, on_drag_start),
        );
    if let Some(trailing) = trailing {
        row = row.child(trailing);
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_press_default_is_idle() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let press = TabPress::default();
        assert_eq!(press.visual().amount, 0.);
        Ok(())
    }

    #[test]
    fn test_tab_panel_press_params_bounded() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let tokens = Tokens::default();
        let (depth, tilt) = panel_press_params(&tokens);
        assert!(depth <= tokens.controls.lighting.press_offset);
        assert!((0. ..=1.).contains(&tilt));
        Ok(())
    }

    #[test]
    fn test_tab_coupled_visual_idle_and_active()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let idle = PressVisual::default();
        assert!(coupled_visual(idle).is_none());

        let mut active = PressVisual::default();
        active.amount = 0.5;
        let result = coupled_visual(active).ok_or("expected active visual")?;
        assert_eq!(result.amount, 0.5);
        Ok(())
    }
}
