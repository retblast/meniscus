//! Sea-glass pebble, optical clear button, and surface-optics helpers.
//!
//! Bridges `meniscus_core::theme::{SurfaceTag, SurfaceOptics}` into GPUI
//! controls without hardcoding candy highlights or dark hover boxes.
use super::{ControlState, SurfaceOptics, SurfaceTag, Tokens, controls};
use gpui::{App, ClickEvent, Rgba, Role, SharedString, Window, prelude::*, px};

/// Resolve compositor optics (`refraction_px`, `chromatic_fringe`) from the
/// active token preferences.
pub fn surface_optics(tag: SurfaceTag, tokens: &Tokens) -> SurfaceOptics {
    tag.optics(tokens.preferences())
}

/// Taper a sea-glass fill alpha softly from the denser center (`0.0`) toward
/// the more translucent rim (`1.0`).
pub fn sea_glass_alpha(center_alpha: f32, edge: f32) -> f32 {
    let t = edge.clamp(0.0, 1.0);
    center_alpha * (1.0 - 0.58 * t)
}

/// Return a sea-glass fill tint with alpha tapered by `edge` (`0.0` center, `1.0` rim).
pub fn sea_glass_fill(base: Rgba, edge: f32) -> Rgba {
    Rgba {
        r: base.r,
        g: base.g,
        b: base.b,
        a: sea_glass_alpha(base.a, edge),
    }
}

/// Borderless optical pebble button: transparent at rest with no dark hover box.
///
/// Uses the shared projective focus ring, lighting, and press physics so
/// hovering or focusing reveals the pebble cleanly.
pub fn optical_pebble(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let radius = px(tokens.radii.button);
    let node = controls::projective_ghost(id.into(), tokens, ControlState::Resting)
        .role(Role::Button)
        .aria_label(aria_label)
        .rounded(radius)
        .min_w_0()
        .overflow_hidden()
        .child(content)
        .on_click(on_click);
    controls::projective_press(node, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sea_glass_alpha_tapers_toward_rim() {
        let center = sea_glass_alpha(0.84, 0.0);
        let rim = sea_glass_alpha(0.84, 1.0);
        assert!((center - 0.84).abs() < 1e-6);
        assert!(rim < center);
        assert!(rim > 0.3);
        assert_eq!(sea_glass_alpha(0.84, -1.0), center);
        assert_eq!(sea_glass_alpha(0.84, 2.0), rim);
    }

    #[test]
    fn test_sea_glass_fill_preserves_rgb() {
        let base = Rgba {
            r: 0.23,
            g: 0.49,
            b: 0.65,
            a: 0.84,
        };
        let rim = sea_glass_fill(base, 1.0);
        assert_eq!((rim.r, rim.g, rim.b), (base.r, base.g, base.b));
        assert!(rim.a < base.a);
    }

    #[test]
    fn test_surface_optics_honors_token_preferences() {
        let mut tokens = Tokens::default();
        assert_eq!(
            surface_optics(SurfaceTag::Glass, &tokens).refraction_px,
            18.0
        );
        let mut prefs = tokens.preferences();
        prefs.power_saver = true;
        tokens.set_preferences(prefs);
        assert_eq!(
            surface_optics(SurfaceTag::Glass, &tokens),
            SurfaceOptics::NONE
        );
    }
}
