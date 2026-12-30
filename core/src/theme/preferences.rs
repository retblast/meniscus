//! Appearance preferences: the user's choices that change how tokens resolve.

use crate::theme::color::{Color, Opacity};
use crate::theme::surface_tag::BlurCapability;

/// Runtime appearance preferences.
///
/// Transparency is decoration, never structure. Every preference keeps the
/// same layout and actions; only material solidity, edges, and corners change.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Preferences {
    /// Manual accent when the wallpaper supplies none.
    pub accent: Option<Color>,

    /// Use the dark theme's sea-glass material preset.
    pub dark: bool,

    /// Replace translucent glass with solid tints.
    pub reduced_transparency: bool,

    /// Use solid surfaces with strong edges.
    pub high_contrast: bool,

    /// Prefer solid surfaces and ask the compositor for no blur.
    pub power_saver: bool,

    /// What the host knows about compositor blur support.
    ///
    /// Translucent materials need compositor blur. `Unknown` and `Unsupported`
    /// therefore resolve to the solid fallbacks, so a client never exposes a
    /// translucent surface over an unknown backdrop. Hosts that detect blur
    /// support set this to [`BlurCapability::Supported`].
    pub compositor_blur: BlurCapability,

    /// Force solid opaque surfaces even when the compositor advertises blur.
    ///
    /// A host can set this when blur is advertised but renders badly, without
    /// changing the user's accessibility preferences.
    pub force_opaque: bool,

    /// Suppress non-essential motion.
    pub reduced_motion: bool,

    /// Add a soft halo under the pointer on translucent surfaces.
    pub cursor_halo: bool,

    /// The least glass tint opacity, or `None` for the token's. The contrast
    /// rule raises it as far as the text on glass needs, never lower.
    pub glass_opacity: Option<Opacity>,

    /// The least frost tint opacity, or `None` for the token's. The contrast
    /// rule raises it as far as the text on frost needs, never lower.
    pub frost_opacity: Option<Opacity>,

    /// The least radius of a concentric inner corner in px, or `None` for
    /// the token's.
    pub min_corner_radius: Option<u8>,

    /// Enable UI snapshot capture for agent inspection.
    ///
    /// Off by default. When enabled, the host may capture a semantic/layout
    /// snapshot of the window for inspection. Capture itself requires a
    /// GPUI revision with the UI snapshot API; see `meniscus_ui::app`.
    pub ui_snapshot_enabled: bool,

    /// Keep scrollbars visible whenever content overflows, instead of fading
    /// overlay scrollbars after the idle dwell. Defaults to `false` for the
    /// macOS-style idle-dwell fade-out. The rshell/desktop authority owns
    /// this value via `org.meniscus.Appearance1`.
    pub always_show_scrollbars: bool,
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn test_preferences_always_show_scrollbars_defaults_off() {
        assert!(!Preferences::default().always_show_scrollbars);
    }

    #[test]
    fn test_preferences_ui_snapshot_defaults_off() {
        assert!(!Preferences::default().ui_snapshot_enabled);
    }

    #[test]
    fn test_preferences_ui_snapshot_round_trip_through_copy() {
        // Preferences is `Copy` and has no serde representation in this
        // crate; the round trip is the copy used when hosts pass
        // preferences into `AppContext::new` / `set_preferences`.
        let prefs = Preferences {
            ui_snapshot_enabled: true,
            ..Default::default()
        };
        let copied = prefs;
        assert!(copied.ui_snapshot_enabled);
        let off = Preferences {
            ui_snapshot_enabled: false,
            ..copied
        };
        assert!(!off.ui_snapshot_enabled);
    }
}
