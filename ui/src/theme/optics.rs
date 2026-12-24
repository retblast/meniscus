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
