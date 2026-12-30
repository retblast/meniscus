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
    write_color_var(&mut out, "paper", c.paper);
    write_color_var(&mut out, "paper-tab", c.paper_tab);
    write_color_var(&mut out, "paper-empty", c.paper_empty);
    write_color_var(&mut out, "ink", c.ink);
    write_color_var(&mut out, "ink-2", c.ink_2);
    write_color_var(&mut out, "ink-3", c.ink_3);
    write_color_var(&mut out, "ink-glass", c.ink_glass);
    write_color_var(&mut out, "ink-glass-2", c.ink_glass_2);
    write_color_var(&mut out, "ink-inverse", c.ink_inverse);
    write_color_var(&mut out, "accent", c.accent);
    write_color_var(&mut out, "accent-ink", c.accent_ink);
    write_color_var(&mut out, "selection", c.selection);
    write_color_var(&mut out, "current-line", c.current_line);
    write_color_var(&mut out, "danger", c.danger);
    write_color_var(&mut out, "danger-wash", c.danger_wash);
    write_color_var(&mut out, "success", c.success);
    write_color_var(&mut out, "warning", c.warning);
    write_color_var(&mut out, "terminal", c.terminal);
    write_color_var(&mut out, "terminal-text", c.terminal_text);

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Surfaces and borders */");
    write_color_var(&mut out, "glass-tint", meniscus.glass.tint);
    write_percent_var(&mut out, "glass-opacity", meniscus.glass.opacity.percent());
    write_color_var(&mut out, "glass-utility-tint", meniscus.glass.utility_tint);
    write_percent_var(
        &mut out,
        "glass-utility-opacity",
        meniscus.glass.utility_opacity.percent(),
    );
    write_color_var(&mut out, "glass-hairline", meniscus.glass.hairline);
    write_color_var(&mut out, "paper-edge", meniscus.paper.edge);
    write_color_var(&mut out, "paper-field-fill", meniscus.paper.field_fill);
    write_color_var(&mut out, "paper-field-edge", meniscus.paper.field_edge);
    write_color_var(&mut out, "frost-tint", meniscus.frost.tint);
    write_percent_var(
        &mut out,
        "frost-menu-opacity",
        meniscus.frost.menu_opacity.percent(),
    );
    write_percent_var(
        &mut out,
        "frost-popover-opacity",
        meniscus.frost.popover_opacity.percent(),
    );
    write_color_var(&mut out, "dark-frost-tint", meniscus.dark_frost.tint);
    write_percent_var(
        &mut out,
        "dark-frost-opacity",
        meniscus.dark_frost.opacity.percent(),
    );
    write_color_var(&mut out, "droplet-body", meniscus.droplet.body);
    write_percent_var(
        &mut out,
        "droplet-disabled",
        meniscus.droplet.disabled.percent(),
    );

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Solid fallbacks */");
    write_color_var(&mut out, "fallback-glass", meniscus.fallback.glass);
    write_color_var(&mut out, "fallback-utility", meniscus.fallback.utility);
    write_color_var(&mut out, "fallback-frost", meniscus.fallback.frost);
    write_color_var(&mut out, "fallback-edge", meniscus.fallback.edge);

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Radii */");
    write_px_var(&mut out, "radius-chip", meniscus.radii.chip);
    write_px_var(&mut out, "radius-button", meniscus.radii.button);
    write_px_var(&mut out, "radius-field", meniscus.radii.field);
    write_px_var(&mut out, "radius-group", meniscus.radii.group);
    write_px_var(&mut out, "radius-container", meniscus.radii.container);
    write_px_var(&mut out, "radius-window", meniscus.radii.window());
    write_px_var(&mut out, "radius-min", meniscus.radii.minimum);

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Window rim glint */");
    write_px_var(&mut out, "window-rim-width", meniscus.window_rim.width_px);
    write_percent_var(
        &mut out,
        "window-rim-opacity",
        meniscus.window_rim.opacity.percent(),
    );
    write_px_var(&mut out, "window-rim-reach", meniscus.window_rim.reach_px);
    write_color_var(&mut out, "window-rim-color", meniscus.window_rim.color);

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Spacing */");
    for (idx, step) in meniscus.spacing.scale.iter().enumerate() {
        let _ = write!(out, "\t--mn-space-{}: ", idx + 1);
        write_px(&mut out, *step);
        let _ = writeln!(out, ";");
    }
    write_px_var(&mut out, "panel-padding", meniscus.spacing.panel_padding);

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Controls and typography */");
    write_px_var(&mut out, "control-target", meniscus.controls.target);
    write_px_var(&mut out, "focus-width", meniscus.controls.focus.width);
    write_px_var(&mut out, "focus-gap", meniscus.controls.focus.gap);
    write_px_var(&mut out, "droplet-label-size", meniscus.droplet.label.size);
    write_px_var(&mut out, "droplet-icon-size", meniscus.droplet.label.icon);
    write_px_var(&mut out, "droplet-gap", meniscus.droplet.label.gap);
    write_color_var(&mut out, "text-cursor", meniscus.controls.text_cursor);
    write_color_var(&mut out, "drag-rail", meniscus.drag_rail.rail);
    write_color_var(&mut out, "drag-card", meniscus.drag_rail.card);

    let _ = writeln!(out);
    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Scrollbars */");
    write_px_var(
        &mut out,
        "scrollbar-thickness",
        meniscus.controls.scrollbar.thickness,
    );
    write_px_var(
        &mut out,
        "scrollbar-inset",
        meniscus.controls.scrollbar.inset,
    );
    write_px_var(
        &mut out,
        "scrollbar-min-thumb",
        meniscus.controls.scrollbar.min_thumb,
    );
    write_percent_var(
        &mut out,
        "scrollbar-rest-opacity",
        meniscus.controls.scrollbar.rest_opacity.percent(),
    );
    write_percent_var(
        &mut out,
        "scrollbar-track-opacity",
        meniscus.controls.scrollbar.track_opacity.percent(),
    );
    let _ = writeln!(
        out,
        "\t--mn-scrollbar-idle-dwell-ms: {};",
        meniscus.controls.scrollbar.idle_dwell_ms
    );
    let _ = writeln!(
        out,
        "\t--mn-scrollbar-fade-duration-ms: {};",
        meniscus.controls.scrollbar.fade_duration_ms
    );

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Elevation shadows */");
    write_shadow_var(&mut out, "shadow-paper", &meniscus.paper.shadow);
    write_shadow_var(&mut out, "shadow-frost", &meniscus.frost.shadow);
    write_shadow_var(&mut out, "shadow-droplet", &meniscus.droplet.shadow);
    let _ = out.write_str("\t--mn-shadow-field-inset: inset ");
    write_shadow_layer(&mut out, &meniscus.paper.field_inset);
    let _ = writeln!(out, ";");
    let _ = out.write_str("\t--mn-shadow-contact: ");
    write_shadow_layer(&mut out, &meniscus.controls.lighting.contact_shadow);
    let _ = writeln!(out, ";");

    let _ = writeln!(out);
    let _ = writeln!(out, "\t/* Soft-pebble lighting */");
    write_percent_var(
        &mut out,
        "rim-dark-weight",
        meniscus.controls.lighting.rim_dark_weight.percent(),
    );
    write_percent_var(
        &mut out,
        "soft-light-band-ratio",
        meniscus.controls.lighting.soft_light_band_ratio.percent(),
    );
    let _ = writeln!(
        out,
        "\t--mn-soft-light-exponent: {:.2};",
        meniscus.controls.lighting.soft_light_exponent
    );

    let _ = writeln!(out, "}}");
    out
}

/// Render the default Meniscus token set as CSS custom properties.
pub fn default_tokens_css() -> String {
    render_tokens_css(&Meniscus::default())
}

fn write_color_var(out: &mut String, name: &str, color: Color) {
    let _ = write!(out, "\t--mn-{name}: ");
    write_color(out, color);
    let _ = writeln!(out, ";");
}

fn write_percent_var(out: &mut String, name: &str, percent: u8) {
    let _ = writeln!(out, "\t--mn-{name}: {percent}%;");
}

fn write_px_var(out: &mut String, name: &str, value: f32) {
    let _ = write!(out, "\t--mn-{name}: ");
    write_px(out, value);
    let _ = writeln!(out, ";");
}

fn write_shadow_var(out: &mut String, name: &str, shadow: &Shadow) {
    let _ = write!(out, "\t--mn-{name}: ");
    write_shadow(out, shadow);
    let _ = writeln!(out, ";");
}

fn write_color(out: &mut String, color: Color) {
    if color.alpha == u8::MAX {
        let _ = write!(
            out,
            "#{:02x}{:02x}{:02x}",
            color.red, color.green, color.blue
        );
    } else {
        let alpha = f32::from(color.alpha) / 255.0;
        let _ = write!(out, "rgba({}, {}, {}, ", color.red, color.green, color.blue);
        let start = out.len();
        let _ = write!(out, "{alpha:.3}");
        let trimmed_len = out[start..]
            .trim_end_matches('0')
            .trim_end_matches('.')
            .len();
        out.truncate(start + trimmed_len);
        let _ = out.write_str(")");
    }
}

fn write_px(out: &mut String, value: f32) {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded.fract()).abs() < f32::EPSILON {
        let _ = write!(out, "{}px", rounded as i32);
    } else {
        let start = out.len();
        let _ = write!(out, "{rounded:.2}");
        let trimmed_len = out[start..]
            .trim_end_matches('0')
            .trim_end_matches('.')
            .len();
        out.truncate(start + trimmed_len);
        let _ = out.write_str("px");
    }
}

fn write_shadow_layer(out: &mut String, layer: &ShadowLayer) {
    let blur = layer.sigma * 2.0;
    let _ = out.write_str("0 ");
    write_px(out, layer.y);
    let _ = out.write_str(" ");
    write_px(out, blur);
    let _ = out.write_str(" ");
    write_color(out, layer.color);
}

fn write_shadow(out: &mut String, shadow: &Shadow) {
    write_shadow_layer(out, &shadow.key);
    let _ = out.write_str(", ");
    write_shadow_layer(out, &shadow.contact);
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
