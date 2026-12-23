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
}
