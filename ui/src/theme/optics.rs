//! Sea-glass pebble, optical clear button, and surface-optics helpers.
//!
//! Bridges `meniscus_core::theme::{SurfaceTag, SurfaceOptics}` and the shared
//! [`SeaGlassMaterial`] optics into GPUI controls without hardcoding candy
//! highlights or dark hover boxes.
use super::{SeaGlassMaterial, SurfaceOptics, SurfaceTag, Tokens, pebble};
use gpui::{App, ClickEvent, Rgba, SharedString, Window, prelude::*};

/// Resolve compositor optics (`refraction_px`, `chromatic_fringe`) from the
/// active token preferences.
pub fn surface_optics(tag: SurfaceTag, tokens: &Tokens) -> SurfaceOptics {
    tag.optics(tokens.preferences())
}

/// Sea-glass opacity at `edge` (`0.0` interior, `1.0` rim) for the shared
/// material. Beer-Lambert absorption adds optical depth toward the rim while
/// the interior stays open according to `transmittance`.
pub fn sea_glass_density(material: &SeaGlassMaterial, edge: f32) -> f32 {
    let t = edge.clamp(0.0, 1.0);
    let transmittance = material.transmittance.clamp(0.0, 1.0);
    let absorption = material.edge_absorption.max(0.0);
    (1.0 - transmittance * (-absorption * t).exp()).clamp(0.0, 1.0)
}

/// Return the sea-glass fill alpha for `base_alpha` at `edge` (`0.0`
/// center, `1.0` rim), driven by the shared material's transmittance and
/// edge absorption.
pub fn sea_glass_alpha(base_alpha: f32, edge: f32, material: &SeaGlassMaterial) -> f32 {
    (base_alpha * sea_glass_density(material, edge)).clamp(0.0, 1.0)
}

/// Return a sea-glass fill tint with interior density from `transmittance`,
/// Beer-Lambert absorption at `edge`, and the subtle internal backlight lift.
pub fn sea_glass_fill(base: Rgba, edge: f32, material: &SeaGlassMaterial) -> Rgba {
    let alpha = sea_glass_alpha(base.a, edge, material);
    let lift = material.backlight_intensity.clamp(0.0, 1.0) * 0.12;
    let channel = |value: f32| (value + (1.0 - value) * lift).clamp(0.0, 1.0);
    Rgba {
        r: channel(base.r),
        g: channel(base.g),
        b: channel(base.b),
        a: alpha,
    }
}

/// Beer-Lambert edge absorption: keep the hue, raise saturation and deepen
/// the tone slightly instead of scaling every channel uniformly toward gray.
pub fn sea_glass_edge(base: Rgba, material: &SeaGlassMaterial) -> Rgba {
    let absorption = material.edge_absorption.clamp(0.0, 1.0);
    let alpha = (1.0 - (1.0 - base.a) * (-absorption).exp()).clamp(0.0, 1.0);
    let max = base.r.max(base.g).max(base.b);
    let (r, g, b) = if max > 0.0 {
        let exponent = 1.0 + absorption * 2.0;
        let deepen = 1.0 - absorption * 0.35;
        let channel = |value: f32| (max * (value / max).powf(exponent) * deepen).clamp(0.0, 1.0);
        (channel(base.r), channel(base.g), channel(base.b))
    } else {
        (0.0, 0.0, 0.0)
    };
    Rgba { r, g, b, a: alpha }
}

/// Specular highlight reach for `paint_soft_light`, driven by the material's
/// surface roughness. Higher roughness spreads the sheen more widely.
pub fn soft_light_reach(material: &SeaGlassMaterial, width: f32, height: f32) -> [f32; 2] {
    let roughness = material.surface_roughness.clamp(0.0, 1.0);
    [
        width * (0.55 + 1.4 * roughness),
        height * (0.65 + 1.8 * roughness),
    ]
}

/// Normalize a pointer position to element bounds, falling back to `rest` when
/// there is no pointer, the pointer is outside the bounds, or the bounds are
/// empty.
pub(crate) fn normalize_cursor_light(
    origin: [f32; 2],
    size: [f32; 2],
    pointer: Option<[f32; 2]>,
    rest: [f32; 2],
) -> [f32; 2] {
    let Some([px, py]) = pointer else {
        return rest;
    };
    let [ox, oy] = origin;
    let [w, h] = size;
    if w <= 0. || h <= 0. {
        return rest;
    }
    let rx = (px - ox) / w;
    let ry = (py - oy) / h;
    if !(0. ..=1.).contains(&rx) || !(0. ..=1.).contains(&ry) {
        return rest;
    }
    [rx, ry]
}

/// Proximity of a cursor light to the nearest edge of a `width` by `height`
/// face, using the same reach as the soft-light glow pass.
///
/// `light` is normalized to the face bounds. Returns 0 when the light is at
/// least one reach away from every edge and 1 on an edge. The falloff is a
/// smoothstep, so reveal grows continuously as the light approaches.
pub(crate) fn cursor_light_proximity(
    light: [f32; 2],
    width: f32,
    height: f32,
    reach: [f32; 2],
) -> f32 {
    if width <= 0. || height <= 0. || reach[0] <= 0. || reach[1] <= 0. {
        return 0.;
    }
    let clamped = [light[0].clamp(0., 1.), light[1].clamp(0., 1.)];
    let dx = clamped[0].min(1. - clamped[0]) * width;
    let dy = clamped[1].min(1. - clamped[1]) * height;
    let falloff = (dx / reach[0]).max(dy / reach[1]).clamp(0., 1.);
    let t = 1. - falloff;
    t * t * (3. - 2. * t)
}

/// Soft-edge reveal driven by cursor-light proximity.
///
/// The edge fades in only where the cursor light reaches, scaled by the
/// layer's own fade/press amount so the reveal never exceeds the glow.
/// Solid and high-contrast fallbacks paint their own fill or outline and
/// never use the translucent edge. Reduced motion snaps to the layer
/// amount instead of smoothing through the falloff.
pub(crate) fn soft_edge_reveal(
    proximity: f32,
    amount: f32,
    reduced_motion: bool,
    solid_fallback: bool,
    high_contrast: bool,
) -> f32 {
    if solid_fallback || high_contrast {
        return 0.;
    }
    let amount = amount.clamp(0., 1.);
    if reduced_motion {
        return amount;
    }
    amount * proximity.clamp(0., 1.)
}

/// Soft-edge reveal for a cursor light on a translucent surface.
///
/// Single entry point shared by pebbles, sea-glass surfaces, tracks and
/// beads: derives reach from `material` and delegates to [`soft_edge_reveal`].
#[expect(
    clippy::too_many_arguments,
    reason = "light, material, geometry, amount and fallback flags are explicit surface inputs"
)]
pub(crate) fn soft_edge_reveal_for_light(
    light: [f32; 2],
    material: &SeaGlassMaterial,
    width: f32,
    height: f32,
    amount: f32,
    reduced_motion: bool,
    solid_fallback: bool,
    high_contrast: bool,
) -> f32 {
    let proximity = cursor_light_proximity(
        light,
        width,
        height,
        soft_light_reach(material, width, height),
    );
    soft_edge_reveal(
        proximity,
        amount,
        reduced_motion,
        solid_fallback,
        high_contrast,
    )
}

/// Scale inset edge shadows by a soft-edge reveal factor.
pub(crate) fn reveal_soft_edge_shadows(
    mut shadows: Vec<gpui::BoxShadow>,
    reveal: f32,
) -> Vec<gpui::BoxShadow> {
    for shadow in &mut shadows {
        shadow.color.a *= reveal.clamp(0., 1.);
    }
    shadows
}

/// Specular highlight opacity for `paint_soft_light`, driven by the material's
/// roughness and backlight intensity.
pub fn soft_light_alpha(material: &SeaGlassMaterial) -> f32 {
    (material.backlight_intensity * (1.0 - material.surface_roughness).max(0.0) * 0.8)
        .clamp(0.0, 1.0)
}

/// Subtle internal frosted veil alpha for panels and fill textures.
pub fn sea_glass_veil(material: &SeaGlassMaterial) -> f32 {
    (material.scattering * material.backlight_intensity * 0.10).clamp(0.0, 1.0)
}

/// Scale the white frosted veil down on dark glass so dark frost stays dark.
/// Luminance below 0.15 skips the veil; light surfaces keep the full amount.
pub fn sea_glass_veil_for(base: Rgba, material: &SeaGlassMaterial) -> f32 {
    let luminance = 0.2126 * base.r + 0.7152 * base.g + 0.0722 * base.b;
    let light = ((luminance - 0.15) / 0.50).clamp(0.0, 1.0);
    sea_glass_veil(material) * light
}

/// Inset absorption band in px, scaled by the material's rim thickness and
/// the surface geometry.
pub fn sea_glass_rim_band(material: &SeaGlassMaterial, geometry: f32) -> f32 {
    (geometry * material.rim_thickness * 0.35).clamp(0.75, 6.0)
}

/// Borderless optical pebble button: transparent at rest with no dark hover box.
///
/// Delegates to [`pebble::button`] so hovering or focusing reveals a faint
/// sea-glass boundary and pressing runs the shared inner-face press motion.
pub fn optical_pebble(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    content: impl IntoElement,
    tokens: &Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    pebble::button(id, aria_label, content, None, true, tokens, on_click)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sea_glass_fill_uses_transmittance_and_absorbs_at_rim() {
        let base = Rgba {
            r: 0.23,
            g: 0.49,
            b: 0.65,
            a: 0.84,
        };
        for material in [SeaGlassMaterial::light(), SeaGlassMaterial::dark()] {
            let center = sea_glass_fill(base, 0.0, &material);
            let rim = sea_glass_fill(base, 1.0, &material);
            // Interior density follows 1 - transmittance.
            let interior = 1.0 - material.transmittance;
            assert!((center.a - base.a * interior).abs() < 1e-6);
            // Beer-Lambert absorption raises edge density above the interior.
            assert!(rim.a > center.a);
            assert!(sea_glass_density(&material, 1.0) > sea_glass_density(&material, 0.0));
            // Backlight lift raises channels slightly toward white.
            assert!(center.r > base.r && center.g > base.g && center.b > base.b);
            // Alpha clamps at the edge parameter bounds.
            assert_eq!(sea_glass_alpha(0.84, -1.0, &material), center.a);
            assert_eq!(sea_glass_alpha(0.84, 2.0, &material), rim.a);
        }
        let light_center = sea_glass_fill(base, 0.0, &SeaGlassMaterial::light());
        let dark_center = sea_glass_fill(base, 0.0, &SeaGlassMaterial::dark());
        assert!(dark_center.a > light_center.a);
    }

    #[test]
    fn test_sea_glass_fill_preserves_rgb_relationship() {
        let base = Rgba {
            r: 0.23,
            g: 0.49,
            b: 0.65,
            a: 0.84,
        };
        let rim = sea_glass_fill(base, 1.0, &SeaGlassMaterial::light());
        assert!(rim.r < rim.g && rim.g < rim.b);
        assert!(rim.a < base.a);
    }

    #[test]
    fn test_sea_glass_edge_preserves_hue_and_raises_saturation() {
        let base = Rgba {
            r: 0.23,
            g: 0.49,
            b: 0.65,
            a: 0.35,
        };
        for material in [SeaGlassMaterial::light(), SeaGlassMaterial::dark()] {
            let edge = sea_glass_edge(base, &material);
            let before = base.r.min(base.g).min(base.b) / base.r.max(base.g).max(base.b);
            let after = edge.r.min(edge.g).min(edge.b) / edge.r.max(edge.g).max(edge.b);
            assert!(after < before, "saturation should rise at the rim");
            assert_eq!(edge.b, edge.b.max(edge.r).max(edge.g));
            assert!(edge.a > base.a, "absorption adds optical depth");
        }
    }

    #[test]
    fn test_sea_glass_veil_scales_down_on_dark_glass() {
        let material = SeaGlassMaterial::light();
        let light = Rgba {
            r: 0.96,
            g: 0.97,
            b: 0.98,
            a: 0.8,
        };
        let dark = Rgba {
            r: 0.08,
            g: 0.10,
            b: 0.12,
            a: 0.8,
        };
        assert!((sea_glass_veil_for(light, &material) - sea_glass_veil(&material)).abs() < 1e-6);
        assert_eq!(sea_glass_veil_for(dark, &material), 0.0);
    }

    #[test]
    fn test_soft_light_profile_follows_roughness_and_backlight() {
        let material = SeaGlassMaterial::light();
        let reach = soft_light_reach(&material, 100.0, 40.0);
        assert!((reach[0] - 90.0).abs() < 1e-4);
        assert!((reach[1] - 44.0).abs() < 1e-4);
        assert!((soft_light_alpha(&material) - 0.15).abs() < 1e-6);
        let rough = SeaGlassMaterial {
            surface_roughness: 0.75,
            ..material
        };
        let wider = soft_light_reach(&rough, 100.0, 40.0);
        assert!(wider[0] > reach[0] && wider[1] > reach[1]);
        assert!(soft_light_alpha(&rough) < soft_light_alpha(&material));
    }

    #[test]
    fn test_optics_soft_edge_reveal_follows_cursor_light_proximity()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tokens = Tokens::default();
        let reach = soft_light_reach(&tokens.sea_glass, 100., 40.);
        let centre = cursor_light_proximity([0.5, 0.5], 100., 40., [10., 10.]);
        assert_eq!(centre, 0.);
        assert_eq!(soft_edge_reveal(centre, 1., false, false, false), 0.);
        let edge = cursor_light_proximity([0., 0.], 100., 40., reach);
        assert_eq!(edge, 1.);
        assert_eq!(soft_edge_reveal(edge, 1., false, false, false), 1.);
        let mut previous = 0.;
        for step in 1..=10 {
            let at = 0.5 - 0.05 * step as f32;
            let proximity = cursor_light_proximity([at, at], 100., 40., reach);
            let reveal = soft_edge_reveal(proximity, 1., false, false, false);
            assert!(
                proximity > previous,
                "proximity should increase toward the edge"
            );
            assert!(reveal >= previous);
            previous = proximity;
        }
        assert_eq!(soft_edge_reveal(1., 0., false, false, false), 0.);
        assert_eq!(soft_edge_reveal(1., 0.5, false, false, false), 0.5);
        Ok(())
    }

    #[test]
    fn test_optics_soft_edge_reveal_respects_fallbacks() {
        assert_eq!(soft_edge_reveal(1., 1., false, true, false), 0.);
        assert_eq!(soft_edge_reveal(1., 1., false, false, true), 0.);
        assert_eq!(soft_edge_reveal(0., 1., true, false, false), 1.);
        assert_eq!(soft_edge_reveal(0.25, 0.5, true, false, false), 0.5);
        assert_eq!(cursor_light_proximity([0., 0.], 0., 40., [10., 10.]), 0.);
        assert_eq!(cursor_light_proximity([0., 0.], 100., 40., [0., 10.]), 0.);
    }

    #[test]
    fn test_optics_soft_edge_reveal_for_light_matches_panel_and_pebble_callers() {
        // Panel/surface and pebble callers pass the same light, material and
        // bounds; the shared helper must give identical results for both.
        let material = SeaGlassMaterial::light();
        for light in [[0., 0.], [0.3, 0.1], [0.5, 0.5], [1., 1.]] {
            let via_helper =
                soft_edge_reveal_for_light(light, &material, 120., 48., 1., false, false, false);
            let manual = soft_edge_reveal(
                cursor_light_proximity(light, 120., 48., soft_light_reach(&material, 120., 48.)),
                1.,
                false,
                false,
                false,
            );
            assert_eq!(via_helper, manual);
        }
        assert_eq!(
            soft_edge_reveal_for_light([0., 0.], &material, 120., 48., 1., false, true, false),
            0.
        );
        assert_eq!(
            soft_edge_reveal_for_light([0.5, 0.5], &material, 120., 48., 1., true, false, false),
            1.
        );
    }

    #[test]
    fn test_optics_normalize_cursor_light_and_reveal_round_trip() {
        let rest = [0.30, 0.10];
        let material = SeaGlassMaterial::light();
        // Unhovered / absent pointer uses rest light.
        assert_eq!(
            normalize_cursor_light([10., 20.], [100., 50.], None, rest),
            rest
        );
        // Pointer outside bounds returns to rest light.
        assert_eq!(
            normalize_cursor_light([10., 20.], [100., 50.], Some([5., 30.]), rest),
            rest
        );
        assert_eq!(
            normalize_cursor_light([10., 20.], [100., 50.], Some([120., 30.]), rest),
            rest
        );
        // Empty bounds fall back to rest light.
        assert_eq!(
            normalize_cursor_light([0., 0.], [0., 50.], Some([0., 25.]), rest),
            rest
        );
        // Pointer near an edge increases reveal compared to the interior.
        let near_edge = normalize_cursor_light([10., 20.], [100., 50.], Some([11., 21.]), rest);
        let center = normalize_cursor_light([10., 20.], [100., 50.], Some([60., 45.]), rest);
        let edge_reveal =
            soft_edge_reveal_for_light(near_edge, &material, 100., 50., 1., false, false, false);
        let center_reveal =
            soft_edge_reveal_for_light(center, &material, 100., 50., 1., false, false, false);
        assert!(edge_reveal > center_reveal);
        // Leaving returns to the exact rest-light reveal.
        let left = normalize_cursor_light([10., 20.], [100., 50.], None, rest);
        let left_reveal =
            soft_edge_reveal_for_light(left, &material, 100., 50., 1., false, false, false);
        let rest_reveal =
            soft_edge_reveal_for_light(rest, &material, 100., 50., 1., false, false, false);
        assert_eq!(left_reveal, rest_reveal);
    }

    #[test]
    fn test_surface_optics_honors_token_preferences() {
        let mut tokens = Tokens::default();
        assert_eq!(
            surface_optics(SurfaceTag::Glass, &tokens),
            SurfaceOptics::NONE
        );
        tokens.set_compositor_blur(crate::theme::BlurCapability::Supported);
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
