//! Emerging frost panel primitive.
//!
//! Uses the same resolved translucent frost stack throughout the entire
//! emerge animation (`0.0..=1.0`) and clips its content to the growing card
//! bounds so menus never snap brightness or reveal items early.
use super::controls::{
    ButtonLightFocus, PressVisual, Pressure, ProjectedPressure, project_panel_padding,
    projected_content, shadow_layer,
};
use super::{Tokens, materials};
use gpui::{ElementId, Rgba, SharedString, div, prelude::*, px};
use std::cell::Cell;
use std::rc::Rc;

/// Clamp emerge animation progress into `[0.0, 1.0]`, snapping to `1.0` under reduced motion.
pub fn emerge_progress(progress: f32, reduced_motion: bool) -> f32 {
    if reduced_motion {
        1.0
    } else {
        progress.clamp(0.0, 1.0)
    }
}

/// Apply the emerge progress factor to the resolved frost fill alpha without
/// swapping to a different hardcoded color at `progress == 1.0`.
pub fn emerge_frost_fill(frost: Rgba, progress: f32, reduced_motion: bool) -> Rgba {
    let t = emerge_progress(progress, reduced_motion);
    Rgba {
        r: frost.r,
        g: frost.g,
        b: frost.b,
        a: frost.a * t,
    }
}

/// Translucent frost panel that clips content to its emerging card bounds.
pub fn frost_panel(
    id: impl Into<SharedString>,
    progress: f32,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let (frost, ink, _secondary) = materials::frost_palette(tokens);
    let reduced = tokens.preferences().reduced_motion;
    let fill = emerge_frost_fill(frost, progress, reduced);
    let radius = px(tokens.radii.container);

    div()
        .id(ElementId::from(id.into()))
        .bg(fill)
        .text_color(ink)
        .rounded(radius)
        .overflow_hidden()
        .child(content)
}

/// Interactive frost panel with shallow projective press physics on empty space.
///
/// Inner controls that mark `ButtonLightFocus::control_down` (such as buttons,
/// switches, projective rows, or `block_panel_press` elements) remain isolated
/// so pressing them never depresses the panel.
pub fn pressable_frost_panel(
    id: impl Into<SharedString>,
    progress: f32,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let prefs = tokens.preferences();
    let frost_tokens = tokens.meniscus().frost;
    let (frost, ink, _secondary) = materials::frost_palette(tokens);
    let fill = emerge_frost_fill(frost, progress, prefs.reduced_motion);
    let (border_dark, _border_light) =
        materials::panel_rim_lines(frost_tokens.rim, tokens.fallbacks.edge, tokens);
    let radius_f32 = tokens.radii.container;
    let pressure = Pressure::projective(tokens);
    let press = Rc::new(Cell::new(PressVisual::default()));
    let pose_progress = press.clone();
    let depth = tokens.controls.lighting.panel_press_offset;
    let tilt = 0.75;
    let padding = project_panel_padding(tokens);
    let panel = div()
        .id(ElementId::from(id.into()))
        .relative()
        .bg(fill)
        .text_color(ink)
        .rounded(px(radius_f32))
        .border_1()
        .border_color(materials::to_rgba(if prefs.high_contrast {
            tokens.fallbacks.edge
        } else {
            // Scale border alpha with emerge progress so the rim fades in smoothly.
            let t = emerge_progress(progress, prefs.reduced_motion);
            let mut rim = frost_tokens.rim.dark;
            if border_dark.a > 0. {
                rim = rim.with_opacity(super::color::Opacity::from_percent(
                    ((border_dark.a * t) * 100.).round() as u8,
                ));
            }
            rim
        }))
        .when(!prefs.high_contrast, |panel| {
            let t = emerge_progress(progress, prefs.reduced_motion);
            let mut key = shadow_layer(frost_tokens.shadow.key);
            let mut contact = shadow_layer(frost_tokens.shadow.contact);
            key.color.a *= t;
            contact.color.a *= t;
            panel.shadow(vec![key, contact])
        })
        .overflow_hidden()
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        });
    let panel = pressure
        .track_where(panel, false, |_, _, cx| {
            !cx.default_global::<ButtonLightFocus>().control_down
        })
        .child(pressure.shade(radius_f32, tokens, Some(press), None))
        .child(content);
    projected_content(
        panel,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || pose_progress.get()),
            depth,
            tilt,
            padding,
            face: None,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_emerge_progress_clamps_and_respects_reduced_motion() {
        assert_eq!(emerge_progress(-0.5, false), 0.0);
        assert_eq!(emerge_progress(0.4, false), 0.4);
        assert_eq!(emerge_progress(1.5, false), 1.0);
        assert_eq!(emerge_progress(0.2, true), 1.0);
    }

    #[test]
    fn test_emerge_frost_fill_keeps_rgb_continuous() {
        let base = Rgba {
            r: 0.9,
            g: 0.95,
            b: 0.98,
            a: 0.8,
        };
        let mid = emerge_frost_fill(base, 0.5, false);
        let full = emerge_frost_fill(base, 1.0, false);
        assert_eq!((mid.r, mid.g, mid.b), (base.r, base.g, base.b));
        assert_eq!((full.r, full.g, full.b), (base.r, base.g, base.b));
        assert!((mid.a - 0.4).abs() < 1e-6);
        assert!((full.a - 0.8).abs() < 1e-6);
    }
}
