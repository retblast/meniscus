//! Compositor-facing surface material and blur tags.
//!
//! Apps attach a tag to a surface or menu instead of hand-rolling blur and
//! frosting per widget. The compositor consumes the tag to apply matching
//! backdrop effects centrally.
//!
//! ## Optical stacking contract
//!
//! Meniscus stacks pebbles on top of pebbles: translucent panels, pebbles
//! (including circular and capsule buttons), and raised wells can all overlap
//! in one surface. Regions are submitted bottom-to-top in paint order. An rcomp
//! `meniscus_material_manager_v1` server must compound blur and absorption
//! bottom-to-top across overlapping regions, so stacked sea-glass looks
//! optically thicker instead of see-through glass-on-glass. Clients draw one
//! tint per layer and never pre-multiply the stack.
use super::Preferences;

/// What the host knows about the compositor's blur capability.
///
/// A host starts with `Unknown` until it queries or configures the
/// compositor. Both `Unknown` and `Unsupported` resolve as opaque fallbacks:
/// translucent fills over an unblurred backdrop are not safe. Only an explicit
/// `Supported` keeps glass and frost translucent.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BlurCapability {
    /// The host confirmed that the compositor renders blur for this window.
    Supported,

    /// The compositor does not provide a blur protocol or renders it off.
    Unsupported,

    /// The host has not reported a capability yet.
    #[default]
    Unknown,
}

impl BlurCapability {
    /// Whether translucent compositor blur is known to work.
    pub const fn is_supported(self) -> bool {
        matches!(self, Self::Supported)
    }
}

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

    /// Resolve the effective tag after applying accessibility, power and
    /// compositor capability rules.
    ///
    /// Reduced transparency, high contrast, power saver, forced opaque
    /// fallbacks, and unknown or unsupported compositor blur all resolve a
    /// blur role to [`SurfaceTag::None`] while preserving the surface for
    /// opaque styling.
    pub fn effective(self, preferences: Preferences) -> Self {
        let blur_available = preferences.compositor_blur.is_supported()
            && !preferences.force_opaque
            && !preferences.reduced_transparency
            && !preferences.high_contrast
            && !preferences.power_saver;
        if !blur_available && self.wants_blur() {
            Self::None
        } else {
            self
        }
    }

    /// Recommended bevel refraction and chromatic fringe parameters for this role.
    ///
    /// Both values drop to `0.0` for opaque roles or under
    /// `reduced_transparency`, `high_contrast` and `power_saver`.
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

/// Whether a static backdrop blur may be cached for a [`SurfaceRegion`].
///
/// Caching is opt-out: [`BackdropRetention::Retained`] is the default and
/// lets the compositor reuse a sampled, blurred backdrop for a region whose
/// backdrop does not change between frames. Use
/// [`BackdropRetention::Bypass`] for animated or continuously changing
/// regions (live meters, dragging chrome, video-like content) so the
/// compositor re-samples the backdrop every frame instead of serving a
/// stale cached blur.
///
/// A retained entry is valid only while its cache key is unchanged. The
/// compositor must invalidate the cached backdrop when any of these change:
/// overlapping damage within the filter margin, `clip_rect` (a field on
/// [`SurfaceRegion`]), or the compositor-side cache-key inputs `z_order`,
/// glass/pad geometry, output scale, and `params_hash`. Those compositor-side
/// inputs are supplied outside `SurfaceRegion`; they are not fields on
/// `SurfaceRegion`. Wire forwarding of `backdrop_retention` through GPUI's
/// `CompositorRegion` is pending.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum BackdropRetention {
    /// Cache the static backdrop blur; the default.
    #[default]
    Retained,
    /// Bypass the cache and re-sample the backdrop every frame.
    Bypass,
}

/// One logical-pixel region a client exposes to the compositor for optional
/// special treatment.
///
/// The request is deliberately feature-agnostic: it carries only the region
/// geometry, its rounded corner radius and a semantic [`SurfaceTag`]. The
/// compositor decides whether to blur, refract, light or ignore the region,
/// and can batch all regions on an output into one pass. Coordinates are
/// surface-local logical pixels.
///
/// Regions are ordered bottom-to-top in paint order. Overlapping regions from
/// panels, pebbles and wells stack: `meniscus_material_manager_v1` servers
/// compound their blur and absorption bottom-to-top so the combined glass
/// reads as optically thicker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,

    /// Corner radius in logical pixels. A pill pebble uses half its height.
    pub radius: f32,

    /// Semantic material role, not a request for one fixed shader effect.
    pub tag: SurfaceTag,

    /// Optional clip rectangle in surface-local logical pixels: [x, y, width, height].
    pub clip_rect: Option<[f32; 4]>,

    /// Whether the compositor may cache this region's static backdrop blur.
    /// Defaults to [`BackdropRetention::Retained`]; opt out with
    /// [`SurfaceRegion::bypass_backdrop_cache`] for animated regions.
    pub backdrop_retention: BackdropRetention,
}

impl SurfaceRegion {
    /// A rectangular region with a corner radius.
    pub const fn new(
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        tag: SurfaceTag,
    ) -> Self {
        Self {
            x,
            y,
            width,
            height,
            radius,
            tag,
            clip_rect: None,
            backdrop_retention: BackdropRetention::Retained,
        }
    }

    /// A pill-shaped pebble region, with radius half its height.
    pub const fn pebble(x: f32, y: f32, width: f32, height: f32, tag: SurfaceTag) -> Self {
        Self::new(x, y, width, height, height / 2., tag)
    }

    /// Set whether the compositor may cache this region's backdrop blur.
    ///
    /// Use [`BackdropRetention::Bypass`] for animated or continuously
    /// changing regions. See [`BackdropRetention`] for the invalidation
    /// invariants that apply to retained entries.
    pub const fn with_backdrop_retention(self, retention: BackdropRetention) -> Self {
        Self {
            backdrop_retention: retention,
            ..self
        }
    }

    /// Opt out of static backdrop blur caching for this region.
    ///
    /// Equivalent to `with_backdrop_retention(BackdropRetention::Bypass)`.
    /// Use for animated or continuously changing regions.
    pub const fn bypass_backdrop_cache(self) -> Self {
        self.with_backdrop_retention(BackdropRetention::Bypass)
    }

    /// Whether the compositor may cache this region's backdrop blur.
    pub const fn backdrop_retained(self) -> bool {
        matches!(self.backdrop_retention, BackdropRetention::Retained)
    }

    /// Attach a clip rectangle to this region.
    pub fn with_clip_rect(self, clip: [f32; 4]) -> Self {
        Self {
            clip_rect: Some(clip),
            ..self
        }
    }

    /// Intersect this region's clip rectangle with `clip`.
    pub fn intersect_clip(self, clip: [f32; 4]) -> Self {
        let new_clip = match self.clip_rect {
            Some(existing) => intersect_rects(existing, clip),
            None => {
                if clip[2] > 0. && clip[3] > 0. {
                    Some(clip)
                } else {
                    None
                }
            }
        };
        Self {
            clip_rect: new_clip,
            ..self
        }
    }

    /// Clamp the region to a surface of `size` logical pixels and to half its
    /// shorter side for the corner radius. Empty regions return `None`.
    pub fn clipped(self, size: [f32; 2]) -> Option<Self> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
            || size.iter().any(|side| !side.is_finite() || *side <= 0.)
            || self.width <= 0.
            || self.height <= 0.
        {
            return None;
        }
        let left = self.x.max(0.);
        let top = self.y.max(0.);
        let right = (self.x + self.width).min(size[0]);
        let bottom = (self.y + self.height).min(size[1]);
        let width = right - left;
        let height = bottom - top;
        if width <= 0. || height <= 0. {
            return None;
        }
        let radius = if self.radius.is_finite() {
            self.radius.max(0.).min(width.min(height) / 2.)
        } else {
            0.
        };
        // Preserve `backdrop_retention` through clipping. `clip_rect` is
        // not carried over, matching the pre-existing behavior: the
        // clipped region already bounds the surface, and callers re-attach
        // a clip with `with_clip_rect` after clipping when they need one.
        Some(Self::new(left, top, width, height, radius, self.tag))
            .map(|region| region.with_backdrop_retention(self.backdrop_retention))
    }

    /// The compositor's default optics guidance for this semantic tag.
    pub fn optics(self, preferences: Preferences) -> SurfaceOptics {
        self.tag.optics(preferences)
    }
}

fn intersect_rects(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    if a[2] <= 0. || a[3] <= 0. || b[2] <= 0. || b[3] <= 0. {
        return None;
    }
    let left = a[0].max(b[0]);
    let top = a[1].max(b[1]);
    let right = (a[0] + a[2]).min(b[0] + b[2]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    let width = right - left;
    let height = bottom - top;
    if width <= 0. || height <= 0. {
        None
    } else {
        Some([left, top, width, height])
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
    /// Disabled optics for opaque surfaces, `reduced_transparency`,
    /// `high_contrast`, or `power_saver`.
    pub const NONE: Self = Self {
        refraction_px: 0.0,
        chromatic_fringe: 0.0,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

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
        let normal = Preferences {
            compositor_blur: BlurCapability::Supported,
            ..Preferences::default()
        };
        assert_eq!(
            SurfaceTag::Frost.effective(Preferences::default()),
            SurfaceTag::None
        );
        let unsupported = Preferences {
            compositor_blur: BlurCapability::Unsupported,
            ..normal
        };
        assert_eq!(SurfaceTag::Frost.effective(unsupported), SurfaceTag::None);
        let forced = Preferences {
            force_opaque: true,
            ..normal
        };
        assert_eq!(SurfaceTag::Glass.effective(forced), SurfaceTag::None);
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

        let contrast = Preferences {
            high_contrast: true,
            ..normal
        };
        assert_eq!(SurfaceTag::Glass.effective(contrast), SurfaceTag::None);
        assert_eq!(SurfaceTag::DarkFrost.effective(contrast), SurfaceTag::None);
        assert_eq!(SurfaceTag::Paper.effective(contrast), SurfaceTag::Paper);
    }

    #[test]
    fn test_surface_tag_optics_defaults_and_fallbacks() {
        let normal = Preferences {
            compositor_blur: BlurCapability::Supported,
            ..Preferences::default()
        };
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

        let contrast = Preferences {
            high_contrast: true,
            ..normal
        };
        assert_eq!(SurfaceTag::Frost.optics(contrast), SurfaceOptics::NONE);
    }

    #[test]
    fn test_surface_region_clips_pill_and_rejects_empty() {
        let region = SurfaceRegion::pebble(-4., 6., 80., 30., SurfaceTag::Glass);
        assert_eq!(
            region.clipped([64., 40.]),
            Some(SurfaceRegion::new(0., 6., 64., 30., 15., SurfaceTag::Glass))
        );
        // A square region clamps the radius to half its shorter side.
        let square =
            SurfaceRegion::new(0., 0., 20., 10., 99., SurfaceTag::Frost).clipped([20., 10.]);
        assert_eq!(square.map(|r| r.radius), Some(5.));
        assert!(
            SurfaceRegion::new(0., 0., 0., 10., 0., SurfaceTag::Glass)
                .clipped([64., 40.])
                .is_none()
        );
        assert!(
            SurfaceRegion::new(f32::NAN, 0., 10., 10., 0., SurfaceTag::Glass)
                .clipped([64., 40.])
                .is_none()
        );
    }

    #[test]
    fn test_surface_region_clip_rect_with_and_intersect() {
        let base = SurfaceRegion::new(0., 0., 100., 100., 0., SurfaceTag::Glass);
        assert_eq!(base.clip_rect, None);

        let clipped = base.with_clip_rect([10., 10., 60., 60.]);
        assert_eq!(clipped.clip_rect, Some([10., 10., 60., 60.]));
        assert_eq!(clipped.tag, SurfaceTag::Glass);

        let narrowed = clipped.intersect_clip([20., 20., 50., 50.]);
        assert_eq!(narrowed.clip_rect, Some([20., 20., 50., 50.]));

        // Empty/non-positive clips collapse to None.
        let empty = clipped.intersect_clip([90., 90., 0., 60.]);
        assert_eq!(empty.clip_rect, None);
        let nonpositive = clipped.intersect_clip([0., 0., -5., -5.]);
        assert_eq!(nonpositive.clip_rect, None);
        let disjoint = clipped.intersect_clip([90., 90., 10., 10.]);
        assert_eq!(disjoint.clip_rect, None);

        // No existing clip: a valid clip is attached, a bad one is not.
        let from_none = base.intersect_clip([5., 5., 90., 90.]);
        assert_eq!(from_none.clip_rect, Some([5., 5., 90., 90.]));
        let bad_from_none = base.intersect_clip([0., 0., 0., 0.]);
        assert_eq!(bad_from_none.clip_rect, None);
    }

    #[test]
    fn test_surface_tag_backdrop_retention_default_is_retained() -> Result<()> {
        assert_eq!(BackdropRetention::default(), BackdropRetention::Retained);
        assert_ne!(BackdropRetention::Retained, BackdropRetention::Bypass);
        Ok(())
    }

    #[test]
    fn test_surface_region_defaults_to_retained_backdrop() -> Result<()> {
        let region = SurfaceRegion::new(0., 0., 100., 40., 8., SurfaceTag::Glass);
        assert_eq!(region.backdrop_retention, BackdropRetention::Retained);
        assert!(region.backdrop_retained());
        let pebble = SurfaceRegion::pebble(0., 0., 100., 40., SurfaceTag::Frost);
        assert_eq!(pebble.backdrop_retention, BackdropRetention::Retained);
        Ok(())
    }

    #[test]
    fn test_surface_region_bypass_backdrop_cache_opts_out() -> Result<()> {
        let base = SurfaceRegion::new(0., 0., 100., 40., 8., SurfaceTag::Glass);
        let bypassed = base.bypass_backdrop_cache();
        assert_eq!(bypassed.backdrop_retention, BackdropRetention::Bypass);
        assert!(!bypassed.backdrop_retained());
        let explicit = base.with_backdrop_retention(BackdropRetention::Bypass);
        assert_eq!(explicit, bypassed);
        let restored = explicit.with_backdrop_retention(BackdropRetention::Retained);
        assert_eq!(restored, base);
        Ok(())
    }

    #[test]
    fn test_surface_region_clipped_preserves_backdrop_retention() -> Result<()> {
        let bypassed = SurfaceRegion::pebble(-4., 6., 80., 30., SurfaceTag::Glass)
            .bypass_backdrop_cache()
            .clipped([64., 40.])
            .ok_or("bypassed region should survive clipping")?;
        assert_eq!(bypassed.backdrop_retention, BackdropRetention::Bypass);
        assert!(!bypassed.backdrop_retained());
        let retained = SurfaceRegion::pebble(-4., 6., 80., 30., SurfaceTag::Glass)
            .clipped([64., 40.])
            .ok_or("retained region should survive clipping")?;
        assert_eq!(retained.backdrop_retention, BackdropRetention::Retained);
        Ok(())
    }
}
