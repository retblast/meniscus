//! River pebble tool buttons. Reference: rterm 0eea4c3, rcode-rterm.html.
//! The stable outer hit area contains the projected face and its contents.
use super::controls::{
    FOCUS_MARK, HoverFade, button_press, focus_ring, maybe_projective_press, press_position,
    toggled,
};
use super::materials::{blend_toward, paint_soft_light, to_rgba};
use super::{ControlState, Tokens};
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, BoxShadow, ClickEvent, Corners, ElementId, Hsla, Pixels,
    Rgba, Role, SharedString, Window, canvas, div, linear_color_stop, linear_gradient, outline,
    point, prelude::*, px, rgb, rgba,
};
use std::time::{Duration, Instant};

const RADIUS: f32 = 10.;
const HOVER_MARK: Hsla = Hsla {
    h: 0.2,
    s: 1.,
    l: 0.5,
    a: 0.,
};

/// CSS color-mix in sRGB interpolates premultiplied channels.
fn tint(base: Rgba, accent: Rgba, share: f32) -> Rgba {
    let alpha = base.a * (1. - share) + accent.a * share;
    if alpha == 0. {
        return Rgba::default();
    }
    Rgba {
        a: alpha,
        ..blend_toward(base, accent, accent.a * share / alpha)
    }
}

fn shadow(color: Rgba, x: f32, y: f32, blur: f32, spread: f32, inset: bool) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    }
}

struct Face {
    top: Rgba,
    bottom: Rgba,
    shadows: Vec<BoxShadow>,
    highlight: f32,
}

fn face(state: ControlState, a: Rgba) -> Option<Face> {
    use ControlState::*;
    let (top, bottom, shadows, highlight) = match state {
        Resting | Disabled => return None,
        Selected => (
            tint(rgba(0xffffff8c), a, 0.12),
            tint(rgba(0xd5e0ea80), a, 0.20),
            vec![
                shadow(tint(rgba(0x66829b8c), a, 0.30), 0., 1., 1.5, 0., true),
                shadow(rgba(0xffffff99), 0., -1., 0.5, 0., true),
            ],
            0.,
        ),
        Hovered | Focused => (
            tint(rgba(0xffffff73), a, 0.14),
            tint(rgba(0xdbe5f066), a, 0.24),
            vec![
                shadow(rgba(0x12283a1f), 0., 1., 2., 0., false),
                shadow(tint(rgba(0x12283a38), a, 0.30), 0., 4., 8., -4., false),
                shadow(rgba(0xffffffb3), 0., 1., 0.5, 0., true),
                shadow(tint(rgba(0x6d879e80), a, 0.30), 0., -1., 1., 0., true),
            ],
            0.85,
        ),
        Pressed => (
            tint(rgba(0xdfe8f0a6), a, 0.12),
            tint(rgba(0xc3d2e099), a, 0.26),
            vec![
                shadow(tint(rgba(0x4c6880b3), a, 0.34), 0., 1.5, 2.5, 0., true),
                shadow(rgba(0xffffffb3), 0., -1., 0.5, 0., true),
                shadow(tint(rgba(0x6d879eb3), a, 0.22), 1., 0., 1.5, 0., true),
                shadow(rgba(0xffffff8c), -1., 0., 1.5, 0., true),
            ],
            0.35,
        ),
    };
    Some(Face {
        top,
        bottom,
        shadows,
        highlight,
    })
}

impl Face {
    fn paint(&self, bounds: Bounds<Pixels>, light: [f32; 2], opacity: f32, window: &mut Window) {
        let corner = Corners::all(px(RADIUS));
        let fade = |c: Rgba| Rgba {
            a: c.a * opacity,
            ..c
        };
        let mut shadows = self.shadows.clone();
        for shadow in &mut shadows {
            shadow.color.a *= opacity;
        }
        window.paint_drop_shadows(bounds, corner, &shadows);
        let fill = linear_gradient(
            172.,
            linear_color_stop(fade(self.top), 0.),
            linear_color_stop(fade(self.bottom), 1.),
        );
        window.paint_quad(gpui_kit::fill(bounds, fill).corner_radii(px(RADIUS)));
        window.paint_inset_shadows(bounds, corner, &shadows);
        if self.highlight > 0. {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            for (reach, strength) in [
                ([w * 0.84, h * 1.12], 0.7),
                ([w * 0.40, h * 0.37], 0.65 * self.highlight),
            ] {
                paint_soft_light(
                    window,
                    bounds,
                    RADIUS,
                    light,
                    reach,
                    fade(Rgba {
                        a: strength,
                        ..rgb(0xffffff)
                    }),
                );
            }
        }
    }
}

/// Supply a stable ID and an accessible name, including for icon-only tools.
/// Use Some(false) for an unselected toggle and None for a momentary action.
pub fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let accent = to_rgba(tokens.accent);
    let motion = tokens.motion;
    let prefs = tokens.preferences();
    let duration = if prefs.reduced_motion {
        Duration::ZERO
    } else {
        motion.durations.small
    };
    let selected_face = face(ControlState::Selected, accent);
    let hover_face = face(ControlState::Hovered, accent);
    let press_face = face(ControlState::Pressed, accent);
    let layer = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            if !enabled {
                return;
            }
            let mark = window.text_style().background_color;
            let hovered = mark == Some(HOVER_MARK) || mark == Some(FOCUS_MARK);
            let press = button_press(window, cx, bounds, &motion);
            let amount = window.with_global_id("pebble-hover".into(), |id, window| {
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
            } else if press.amount > 0. {
                press_position(bounds, press.position)
            } else if mark == Some(HOVER_MARK) {
                press_position(bounds, window.mouse_position())
            } else {
                rest
            };
            let active = press.amount.clamp(0., 1.);
            if prefs.high_contrast {
                if selected == Some(true) || hovered || active > 0. {
                    window.paint_quad(
                        outline(bounds, accent, BorderStyle::Solid).corner_radii(px(RADIUS)),
                    );
                }
                return;
            }
            for (layer, opacity) in [
                (
                    &selected_face,
                    if selected == Some(true) {
                        0.55 * (1. - amount) * (1. - active)
                    } else {
                        0.
                    },
                ),
                (&hover_face, amount * (1. - active)),
                (&press_face, active),
            ] {
                if opacity > 0.
                    && let Some(layer) = layer
                {
                    layer.paint(bounds, pos, opacity, window);
                }
            }
        },
    )
    .absolute()
    .inset_0();
    let control = div()
        .id(ElementId::from(id.into()))
        .role(Role::Button)
        .aria_label(label)
        .when_some(selected, |d, v| d.aria_toggled(toggled(v)))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .min_h(px(tokens.controls.target))
        .min_w(px(tokens.controls.target))
        .px_2()
        .child(layer)
        .child(content);
    let control = if enabled {
        focus_ring(
            control
                .focusable()
                .tab_index(0)
                .hover(|s| s.text_bg(HOVER_MARK))
                .on_click(activate),
            RADIUS,
            tokens,
        )
    } else {
        control.opacity(0.5)
    };
    maybe_projective_press(control, tokens, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_pebble_face_states() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let accent = rgb(0x3584e4);
        for state in [ControlState::Disabled, ControlState::Resting] {
            assert!(face(state, accent).is_none());
        }
        let raised = face(ControlState::Hovered, accent).ok_or("Missing hover")?;
        let pressed = face(ControlState::Pressed, accent).ok_or("Missing press")?;
        let selected = face(ControlState::Selected, accent).ok_or("Missing selection")?;
        assert!(raised.shadows.iter().any(|s| !s.inset));
        assert!(pressed.shadows.iter().all(|s| s.inset));
        assert_eq!(selected.highlight, 0.);
        assert!(raised.highlight > pressed.highlight);
        assert_eq!(
            face(ControlState::Focused, accent)
                .ok_or("Missing focus")?
                .top,
            raised.top
        );
        Ok(())
    }
}
