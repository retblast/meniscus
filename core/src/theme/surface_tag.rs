//! Compositor-facing surface material and blur tags.
//!
//! Apps attach a tag to a surface or menu instead of hand-rolling blur and
//! frosting per widget. The compositor consumes the tag to apply matching
//! backdrop effects centrally.
use super::Preferences;

/// Stable material role tag exported for compositor-managed blur and frosting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceTag {
    /// Opaque or undecorated surface with no compositor blur.
    None,
    /// Ambient translucent glass surface.
    Glass,
    /// Temporary elevated panel, menu, or popover.
    Frost,
    /// Dark translucent floating panel.
    DarkFrost,
    /// Opaque content surface for sustained reading or editing.
    Paper,
}

impl SurfaceTag {
    /// Stable wire identifier for IPC or compositor protocols.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Glass => "glass",
            Self::Frost => "frost",
            Self::DarkFrost => "dark-frost",
            Self::Paper => "paper",
        }
    }

    /// Returns `true` when the compositor should blur behind this surface.
    pub fn wants_blur(self) -> bool {
        matches!(self, Self::Glass | Self::Frost | Self::DarkFrost)
    }

    /// Resolve the effective tag after applying accessibility and power preferences.
    ///
    /// Reduced transparency and power saver both disable compositor blur while
    /// preserving the surface role for opaque styling.
    pub fn effective(self, preferences: Preferences) -> Self {
        if (preferences.reduced_transparency || preferences.power_saver) && self.wants_blur() {
            Self::None
        } else {
            self
        }
    }

    /// Recommended bevel refraction and chromatic fringe parameters for this role.
    ///
    /// Both values drop to `0.0` for opaque roles or under `reduced_transparency`
    /// and `power_saver`.
    pub fn optics(self, preferences: Preferences) -> SurfaceOptics {
        match self.effective(preferences) {
            Self::Glass => SurfaceOptics {
                refraction_px: 18.0,
                chromatic_fringe: 0.28,
            },
            Self::Frost | Self::DarkFrost => SurfaceOptics {
                refraction_px: 6.0,
                chromatic_fringe: 0.12,
            },
            Self::None | Self::Paper => SurfaceOptics::NONE,
        }
    }
}

/// Bevel edge-refraction and chromatic-aberration parameters exported for compositors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceOptics {
    /// Maximum UV displacement in logical pixels along the rounded bevel normal.
    pub refraction_px: f32,
    /// Fractional per-channel RGB scale delta at the bevel (`0.0` disables fringing).
    pub chromatic_fringe: f32,
}

impl SurfaceOptics {
    /// Disabled optics for opaque surfaces, `reduced_transparency`, or `power_saver`.
    pub const NONE: Self = Self {
        refraction_px: 0.0,
        chromatic_fringe: 0.0,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_surface_tag_wire_names_and_blur() {
        assert_eq!(SurfaceTag::None.as_str(), "none");
        assert_eq!(SurfaceTag::Glass.as_str(), "glass");
        assert_eq!(SurfaceTag::Frost.as_str(), "frost");
        assert_eq!(SurfaceTag::DarkFrost.as_str(), "dark-frost");
        assert_eq!(SurfaceTag::Paper.as_str(), "paper");

        assert!(!SurfaceTag::None.wants_blur());
        assert!(SurfaceTag::Glass.wants_blur());
        assert!(SurfaceTag::Frost.wants_blur());
        assert!(SurfaceTag::DarkFrost.wants_blur());
        assert!(!SurfaceTag::Paper.wants_blur());
    }

    #[test]
    fn test_surface_tag_effective_respects_preferences() {
        let normal = Preferences::default();
        assert_eq!(SurfaceTag::Frost.effective(normal), SurfaceTag::Frost);

        let power_saver = Preferences {
            power_saver: true,
            ..normal
        };
        assert_eq!(SurfaceTag::Frost.effective(power_saver), SurfaceTag::None);
        assert_eq!(SurfaceTag::Paper.effective(power_saver), SurfaceTag::Paper);

        let opaque = Preferences {
            reduced_transparency: true,
            ..normal
        };
        assert_eq!(SurfaceTag::Glass.effective(opaque), SurfaceTag::None);
    }

    #[test]
    fn test_surface_tag_optics_defaults_and_fallbacks() {
        let normal = Preferences::default();
        assert_eq!(
            SurfaceTag::Glass.optics(normal),
            SurfaceOptics {
                refraction_px: 18.0,
                chromatic_fringe: 0.28,
            }
        );
        assert_eq!(
            SurfaceTag::Frost.optics(normal),
            SurfaceOptics {
                refraction_px: 6.0,
                chromatic_fringe: 0.12,
            }
        );
        assert_eq!(SurfaceTag::Paper.optics(normal), SurfaceOptics::NONE);

        let power_saver = Preferences {
            power_saver: true,
            ..normal
        };
        assert_eq!(SurfaceTag::Glass.optics(power_saver), SurfaceOptics::NONE);
    }
}
