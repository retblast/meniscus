//! Deterministic CSS custom property export for the shared HTML mock kit.

use std::fmt::Write as _;

use crate::theme::color::Color;
use crate::theme::meniscus::{Meniscus, Shadow, ShadowLayer};

/// Render the Meniscus token set as CSS custom properties in `:root`.
pub fn render_tokens_css(meniscus: &Meniscus) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "/* Generated from core/src/theme/css.rs — do not edit by hand."
    );
    let _ = writeln!(
        out,
        " * Regenerate with: MENISCUS_UPDATE_TOKENS_CSS=1 cargo test -p meniscus-core --locked test_core_theme_css_tokens_file_matches_generated"
    );
    let _ = writeln!(out, " */");
    let _ = writeln!(out);
    let _ = writeln!(out, ":root {{");

    let c = &meniscus.colors;
    let _ = writeln!(out, "\t/* Palette */");
    write_var(&mut out, "paper", &color_to_css(c.paper));
    write_var(&mut out, "paper-tab", &color_to_css(c.paper_tab));
    write_var(&mut out, "paper-empty", &color_to_css(c.paper_empty));
    write_var(&mut out, "ink", &color_to_css(c.ink));
    write_var(&mut out, "ink-2", &color_to_css(c.ink_2));
    write_var(&mut out, "ink-3", &color_to_css(c.ink_3));
    write_var(&mut out, "ink-glass", &color_to_css(c.ink_glass));
    write_var(&mut out, "ink-glass-2", &color_to_css(c.ink_glass_2));
    write_var(&mut out, "ink-inverse", &color_to_css(c.ink_inverse));
    write_var(&mut out, "accent", &color_to_css(c.accent));
    write_var(&mut out, "accent-ink", &color_to_css(c.accent_ink));
    write_var(&mut out, "selection", &color_to_css(c.selection));
    write_var(&mut out, "current-line", &color_to_css(c.current_line));
    write_var(&mut out, "danger", &color_to_css(c.danger));
    write_var(&mut out, "danger-wash", &color_to_css(c.danger_wash));
    write_var(&mut out, "success", &color_to_css(c.success));
    write_var(&mut out, "warning", &color_to_css(c.warning));
    write_var(&mut out, "terminal", &color_to_css(c.terminal));
    write_var(&mut out, "terminal-text", &color_to_css(c.terminal_text));

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Surfaces and borders */");
    write_var(&mut out, "glass-tint", &color_to_css(meniscus.glass.tint));
    write_var(
        &mut out,
        "glass-opacity",
        &format!("{}%", meniscus.glass.opacity.percent()),
    );
    write_var(
        &mut out,
        "glass-utility-tint",
        &color_to_css(meniscus.glass.utility_tint),
    );
    write_var(
        &mut out,
        "glass-utility-opacity",
        &format!("{}%", meniscus.glass.utility_opacity.percent()),
    );
    write_var(
        &mut out,
        "glass-hairline",
        &color_to_css(meniscus.glass.hairline),
    );
    write_var(&mut out, "paper-edge", &color_to_css(meniscus.paper.edge));
    write_var(
        &mut out,
        "paper-field-fill",
        &color_to_css(meniscus.paper.field_fill),
    );
    write_var(
        &mut out,
        "paper-field-edge",
        &color_to_css(meniscus.paper.field_edge),
    );
    write_var(&mut out, "frost-tint", &color_to_css(meniscus.frost.tint));
    write_var(
        &mut out,
        "frost-menu-opacity",
        &format!("{}%", meniscus.frost.menu_opacity.percent()),
    );
    write_var(
        &mut out,
        "frost-popover-opacity",
        &format!("{}%", meniscus.frost.popover_opacity.percent()),
    );
    write_var(
        &mut out,
        "dark-frost-tint",
        &color_to_css(meniscus.dark_frost.tint),
    );
    write_var(
        &mut out,
        "dark-frost-opacity",
        &format!("{}%", meniscus.dark_frost.opacity.percent()),
    );
    write_var(
        &mut out,
        "droplet-body",
        &color_to_css(meniscus.droplet.body),
    );
    write_var(
        &mut out,
        "droplet-disabled",
        &format!("{}%", meniscus.droplet.disabled.percent()),
    );

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Solid fallbacks */");
    write_var(
        &mut out,
        "fallback-glass",
        &color_to_css(meniscus.fallback.glass),
    );
    write_var(
        &mut out,
        "fallback-utility",
        &color_to_css(meniscus.fallback.utility),
    );
    write_var(
        &mut out,
        "fallback-frost",
        &color_to_css(meniscus.fallback.frost),
    );
    write_var(
        &mut out,
        "fallback-edge",
        &color_to_css(meniscus.fallback.edge),
    );

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Radii */");
    write_var(&mut out, "radius-chip", &px(meniscus.radii.chip));
    write_var(&mut out, "radius-button", &px(meniscus.radii.button));
    write_var(&mut out, "radius-field", &px(meniscus.radii.field));
    write_var(&mut out, "radius-group", &px(meniscus.radii.group));
    write_var(&mut out, "radius-container", &px(meniscus.radii.container));
    write_var(&mut out, "radius-min", &px(meniscus.radii.minimum));

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Spacing */");
    for (idx, step) in meniscus.spacing.scale.iter().enumerate() {
        write_var(&mut out, &format!("space-{}", idx + 1), &px(*step));
    }
    write_var(
        &mut out,
        "panel-padding",
        &px(meniscus.spacing.panel_padding),
    );

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Controls and typography */");
    write_var(&mut out, "control-target", &px(meniscus.controls.target));
    write_var(&mut out, "focus-width", &px(meniscus.controls.focus.width));
    write_var(&mut out, "focus-gap", &px(meniscus.controls.focus.gap));
    write_var(
        &mut out,
        "droplet-label-size",
        &px(meniscus.droplet.label.size),
    );
    write_var(
        &mut out,
        "droplet-icon-size",
        &px(meniscus.droplet.label.icon),
    );
    write_var(&mut out, "droplet-gap", &px(meniscus.droplet.label.gap));
    write_var(
        &mut out,
        "text-cursor",
        &color_to_css(meniscus.controls.text_cursor),
    );
    write_var(
        &mut out,
        "drag-rail",
        &color_to_css(meniscus.drag_rail.rail),
    );
    write_var(
        &mut out,
        "drag-card",
        &color_to_css(meniscus.drag_rail.card),
    );

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Elevation shadows */");
    write_var(
        &mut out,
        "shadow-paper",
        &shadow_to_css(&meniscus.paper.shadow),
    );
    write_var(
        &mut out,
        "shadow-frost",
        &shadow_to_css(&meniscus.frost.shadow),
    );
    write_var(
        &mut out,
        "shadow-droplet",
        &shadow_to_css(&meniscus.droplet.shadow),
    );
    write_var(
        &mut out,
        "shadow-field-inset",
        &format!("inset {}", shadow_layer_to_css(&meniscus.paper.field_inset)),
    );

    let _ = writeln!(out, "}}");
    out
}

/// Render the default Meniscus token set as CSS custom properties.
pub fn default_tokens_css() -> String {
    render_tokens_css(&Meniscus::default())
}

fn write_var(out: &mut String, name: &str, value: &str) {
    let _ = writeln!(out, "\t--mn-{name}: {value};");
}

fn color_to_css(color: Color) -> String {
    if color.alpha == u8::MAX {
        format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
    } else {
        let alpha = f32::from(color.alpha) / 255.0;
        let alpha_str = format!("{alpha:.3}");
        let trimmed = alpha_str.trim_end_matches('0').trim_end_matches('.');
        format!(
            "rgba({}, {}, {}, {})",
            color.red, color.green, color.blue, trimmed
        )
    }
}

fn px(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded.fract()).abs() < f32::EPSILON {
        format!("{}px", rounded as i32)
    } else {
        let s = format!("{rounded:.2}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}px")
    }
}

fn shadow_layer_to_css(layer: &ShadowLayer) -> String {
    let blur = layer.sigma * 2.0;
    format!(
        "0 {} {} {}",
        px(layer.y),
        px(blur),
        color_to_css(layer.color)
    )
}

fn shadow_to_css(shadow: &Shadow) -> String {
    format!(
        "{}, {}",
        shadow_layer_to_css(&shadow.key),
        shadow_layer_to_css(&shadow.contact)
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::default_tokens_css;

    #[test]
    fn test_core_theme_css_tokens_file_matches_generated() -> Result<(), Box<dyn std::error::Error>>
    {
        let expected = default_tokens_css();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/mocks/kit/tokens.css");

        if std::env::var_os("MENISCUS_UPDATE_TOKENS_CSS").is_some() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&path, &expected)?;
        }

        let actual = fs::read_to_string(&path).map_err(|err| {
            format!(
                "failed to read {}: {err}. Regenerate with MENISCUS_UPDATE_TOKENS_CSS=1 cargo test -p meniscus-core --locked test_core_theme_css_tokens_file_matches_generated",
                path.display()
            )
        })?;

        assert_eq!(
            actual, expected,
            "docs/mocks/kit/tokens.css is out of date. Regenerate with: MENISCUS_UPDATE_TOKENS_CSS=1 cargo test -p meniscus-core --locked test_core_theme_css_tokens_file_matches_generated"
        );
        Ok(())
    }
}
