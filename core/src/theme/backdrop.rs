//! Backdrop measurement and selection policy.
//!
//! A translucent surface is checked against a [`Backdrop`] range. Where the
//! host cannot know what lies behind a surface, the policy uses the assumed
//! black-to-white range. Where the host can prove that only the wallpaper is
//! behind a surface, it supplies the measured region and the policy uses
//! that range instead. Blur can widen a measured range with [`BlurTone`].
//!
//! This module is pure Rust. It contains no image decoding, compositor
//! queries or output routing; the host supplies pixels, regions and surface
//! extents.

use crate::theme::color::Color;
use crate::theme::contrast::{Backdrop, BlurTone, Surface};
use crate::theme::meniscus::Meniscus;

/// A rectangle in logical output pixels.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    /// Grow this rectangle by `by` px on every side.
    pub const fn grown(self, by: i32) -> Self {
        Self {
            x: self.x.saturating_sub(by),
            y: self.y.saturating_sub(by),
            width: self.width.saturating_add(by.saturating_mul(2)),
            height: self.height.saturating_add(by.saturating_mul(2)),
        }
    }

    /// Intersect with an output of `size` logical px. `None` when empty.
    pub fn clipped(self, size: [i32; 2]) -> Option<Self> {
        if size.iter().any(|dimension| *dimension <= 0) || self.width <= 0 || self.height <= 0 {
            return None;
        }
        let left = self.x.max(0);
        let top = self.y.max(0);
        let right = self.right().min(size[0]);
        let bottom = self.bottom().min(size[1]);
        (left < right && top < bottom).then_some(Self::new(left, top, right - left, bottom - top))
    }

    /// Whether the two rectangles overlap at all.
    pub fn intersects(self, other: &Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    /// Whether this rectangle completely covers `other`.
    pub fn covers(self, other: &Self) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.right() >= other.right()
            && self.bottom() >= other.bottom()
    }
}

/// A rectangle of image pixels, from `(left, top)` up to but not including
/// `(right, bottom)`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ImageRegion {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// How the wallpaper fills the output.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WallpaperFit {
    /// Stretch the image to the output size.
    #[default]
    Fill,
    /// Scale the image to fit inside the output.
    Fit,
    /// Scale the image to cover the output and crop the overflow.
    Cover,
    /// Keep the image at its own size in the center of the output.
    Center,
}

/// The wallpaper's fit transform on one output, in logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallpaperPlacement {
    size: [f32; 2],
    fitted: [f32; 2],
    clip_origin: [f32; 2],
    overscan: [f32; 2],
}

impl WallpaperPlacement {
    /// Map a position relative to the output into image pixel coordinates.
    /// A point outside the wallpaper can map outside the image.
    pub fn image_point(&self, point: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|axis| {
            let origin = self.clip_origin[axis] - self.overscan[axis] / 2.;
            (point[axis] - origin) * self.scale(axis)
        })
    }

    /// Image pixels per logical output pixel on `axis`.
    pub fn scale(&self, axis: usize) -> f32 {
        self.size[axis] / (self.fitted[axis] + self.overscan[axis])
    }
}

impl WallpaperFit {
    /// The size the image is drawn at on an output, both in logical px. The
    /// drawn image is centred on the output and clipped to it.
    pub fn drawn_size(self, output: [f32; 2], image: [f32; 2]) -> [f32; 2] {
        if image[0] <= 0. || image[1] <= 0. {
            return [0., 0.];
        }
        let horizontal = output[0] / image[0];
        let vertical = output[1] / image[1];
        match self {
            Self::Fill => output,
            Self::Fit => image.map(|dimension| dimension * horizontal.min(vertical)),
            Self::Cover => image.map(|dimension| dimension * horizontal.max(vertical)),
            Self::Center => image,
        }
    }

    /// The position of the drawn image and its scale on this output.
    pub fn placement(self, output: [i32; 2], image: [u32; 2]) -> Option<WallpaperPlacement> {
        if output.iter().any(|&dimension| dimension <= 0) || image.contains(&0) {
            return None;
        }
        let output = output.map(|dimension| dimension as f32);
        let size = image.map(|dimension| dimension as f32);
        let fitted = self.drawn_size(output, size);
        let clip_origin = std::array::from_fn(|axis| (output[axis] - fitted[axis]) / 2.);
        let overscan = wallpaper_overscan(fitted, size);
        Some(WallpaperPlacement {
            size,
            fitted,
            clip_origin,
            overscan,
        })
    }

    /// The image pixels that the output shows in `area`, with the pixels
    /// around them that scaling can blend in. `None` when the image does not
    /// cover the whole of `area` that is on the output.
    pub fn image_region(
        self,
        output: [i32; 2],
        image: [u32; 2],
        area: Area,
    ) -> Option<ImageRegion> {
        let area = area.clipped(output)?;
        let placement = self.placement(output, image)?;
        let start = [area.x as f32, area.y as f32];
        let end = [(area.x + area.width) as f32, (area.y + area.height) as f32];
        let first_pixel = placement.image_point(start);
        let last_pixel = placement.image_point(end);
        let span = |axis: usize| {
            let offset = placement.clip_origin[axis];
            let (start, end) = (start[axis] - offset, end[axis] - offset);
            let slack = if offset > 0. { 1. } else { 0. };
            if start < slack || end > placement.fitted[axis] - slack {
                return None;
            }
            let scale = placement.scale(axis);
            let blend = scale.ceil().max(1.) + 1.;
            let first = (first_pixel[axis].floor() - blend).max(0.);
            let last = (last_pixel[axis].ceil() + blend).min(placement.size[axis]);
            Some((first as u32, last as u32))
        };
        let (left, right) = span(0)?;
        let (top, bottom) = span(1)?;
        Some(ImageRegion {
            left,
            top,
            right,
            bottom,
        })
    }
}

/// The extra extent of a scaled wallpaper that the fitted rectangle clips.
pub fn wallpaper_overscan(fitted: [f32; 2], image: [f32; 2]) -> [f32; 2] {
    std::array::from_fn(|axis| {
        let (fitted, image) = (fitted[axis], image[axis]);
        if image <= 0. || fitted <= image {
            return 0.;
        }
        let side = (fitted / image / 2.).ceil() + 1.;
        let enlarged = if image < 2. {
            fitted * 255.
        } else {
            (fitted / (image - 1.) / 2.).ceil()
        };
        2. * side.max(enlarged)
    })
}

/// The range of the colours in `region` of a BGRA image `width` pixels wide,
/// or `None` when the region is empty, outside the image, or has a pixel that
/// is not opaque.
pub fn measure_backdrop(pixels: &[u8], width: u32, region: ImageRegion) -> Option<Backdrop> {
    let ImageRegion {
        left,
        top,
        right,
        bottom,
    } = region;
    if left >= right || top >= bottom || right > width {
        return None;
    }
    let (width, left, right) = (width as usize, left as usize, right as usize);
    let mut least = [u8::MAX; 3];
    let mut greatest = [u8::MIN; 3];
    for row in top as usize..bottom as usize {
        let start = row.checked_mul(width)?;
        let from = start.checked_add(left)?.checked_mul(4)?;
        let to = start.checked_add(right)?.checked_mul(4)?;
        let line = pixels.get(from..to)?;
        for &[blue, green, red, alpha] in line.as_chunks::<4>().0 {
            if alpha != u8::MAX {
                return None;
            }
            for (index, channel) in [red, green, blue].into_iter().enumerate() {
                least[index] = least[index].min(channel);
                greatest[index] = greatest[index].max(channel);
            }
        }
    }
    let [red, green, blue] = least;
    let darkest = Color::from_rgb(red, green, blue);
    let [red, green, blue] = greatest;
    Some(Backdrop {
        darkest,
        lightest: Color::from_rgb(red, green, blue),
    })
}

/// Choose one surface's backdrop from an assumed range and an optional
/// measured range.
///
/// The measured range wins only when the host can prove that nothing else is
/// behind the surface. An unusable blur tone also falls back to the assumed
/// range.
pub fn select_backdrop(
    assumed: Backdrop,
    measured: Option<Backdrop>,
    unobstructed: bool,
    blur: Option<BlurTone>,
) -> Backdrop {
    if !unobstructed {
        return assumed;
    }
    let Some(range) = measured else {
        return assumed;
    };
    match blur {
        Some(tone) => range.through(tone).unwrap_or(assumed),
        None => range,
    }
}

/// The backdrop rule configured from one Meniscus token set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropPolicy {
    pub assumed: Backdrop,
    pub measure: bool,
    pub blur: Option<BlurTone>,
}

impl BackdropPolicy {
    /// Build the policy from the design tokens.
    pub fn from_meniscus(meniscus: &Meniscus) -> Self {
        Self {
            assumed: meniscus.contrast.backdrop(),
            measure: meniscus.contrast.measure_wallpaper,
            blur: None,
        }
    }

    /// Apply one blur tone to measured ranges.
    pub fn with_blur(mut self, blur: Option<BlurTone>) -> Self {
        self.blur = blur;
        self
    }

    /// The backdrop for a surface with the given measured range.
    pub fn choose(&self, measured: Option<Backdrop>, unobstructed: bool) -> Backdrop {
        if !self.measure {
            return self.assumed;
        }
        select_backdrop(self.assumed, measured, unobstructed, self.blur)
    }

    /// The resolved backdrop and the tint that makes `surface` readable on
    /// it, using the existing [`Surface::readable_opacity`] rule.
    pub fn resolve_surface(
        &self,
        surface: &Surface<'_>,
        floor: crate::theme::color::Opacity,
        measured: Option<Backdrop>,
        unobstructed: bool,
    ) -> (Backdrop, Option<Color>) {
        let backdrop = self.choose(measured, unobstructed);
        let tint = surface.readable_tint(floor, backdrop);
        (backdrop, tint)
    }
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::color::Opacity;
    use crate::theme::contrast::BlurTone;
    use crate::theme::tokens::{ControlState, Tokens};
    // Surface is re-exported from contrast above.

    #[test]
    fn test_theme_backdrop_measure_synthetic_region_colours() -> Result<()> {
        // -- Setup & Fixtures: 2x2 BGRA, one bright and one dark pixel.
        let pixels = [
            10, 20, 30, 255, 200, 150, 100, 255, 40, 60, 80, 255, 250, 240, 230, 255,
        ];
        let region = ImageRegion {
            left: 0,
            top: 0,
            right: 2,
            bottom: 2,
        };

        // -- Exec
        let backdrop = measure_backdrop(&pixels, 2, region).ok_or("Should measure")?;

        // -- Check
        assert_eq!(backdrop.darkest, Color::from_rgb(30, 20, 10));
        assert_eq!(backdrop.lightest, Color::from_rgb(230, 240, 250));
        // A translucent pixel makes the region unmeasurable.
        let mut translucent = pixels;
        translucent[3] = 200;
        assert_eq!(measure_backdrop(&translucent, 2, region), None);
        Ok(())
    }

    #[test]
    fn test_theme_backdrop_policy_chooses_assumed_or_measured_range() -> Result<()> {
        // -- Setup & Fixtures
        let assumed = Backdrop::default();
        let measured = Backdrop {
            darkest: Color::from_rgb(40, 40, 40),
            lightest: Color::from_rgb(180, 180, 180),
        };
        let policy = BackdropPolicy {
            assumed,
            measure: true,
            blur: None,
        };

        // -- Exec & Check
        assert_eq!(policy.choose(Some(measured), true), measured);
        // An obstructed surface must stay on the assumed worst case.
        assert_eq!(policy.choose(Some(measured), false), assumed);
        assert_eq!(policy.choose(None, true), assumed);
        let disabled = BackdropPolicy {
            measure: false,
            ..policy
        };
        assert_eq!(disabled.choose(Some(measured), true), assumed);

        Ok(())
    }

    #[test]
    fn test_theme_backdrop_policy_widens_with_blur_and_raises_tint() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();
        let policy = BackdropPolicy::from_meniscus(tokens.meniscus()).with_blur(Some(BlurTone {
            contrast: 1.,
            brightness: 1.,
            vibrancy: 0.,
            noise: 0.,
        }));
        let measured = Backdrop {
            darkest: Color::from_rgb(64, 64, 64),
            lightest: Color::from_rgb(128, 128, 128),
        };
        let surface = Surface {
            tint: tokens.frost.background,
            inks: &[tokens.colors.ink],
            states: &[ControlState::Resting],
            accent: tokens.accent,
        };

        // -- Exec
        let (backdrop, tint) =
            policy.resolve_surface(&surface, Opacity::from_percent(10), Some(measured), true);

        // -- Check
        assert_eq!(backdrop, measured);
        let tint = tint.ok_or("Should raise the tint")?;
        assert!(tint.alpha >= Opacity::from_percent(10).alpha());
        // Even at full opacity the worst renderer assumption is the fallback.
        let worst = policy.resolve_surface(
            &surface,
            Opacity::from_percent(100),
            Some(Backdrop::default()),
            true,
        );
        assert_eq!(worst.0, Backdrop::default());
        Ok(())
    }

    #[test]
    fn test_theme_backdrop_area_clipping_and_coverage() -> Result<()> {
        // -- Setup & Fixtures
        let area = Area::new(-4, 2, 20, 10);

        // -- Exec & Check
        assert_eq!(area.clipped([8, 8]), Some(Area::new(0, 2, 8, 6)));
        assert_eq!(Area::new(-4, -4, 2, 2).clipped([8, 8]), None);
        assert!(Area::new(0, 0, 10, 10).covers(&Area::new(2, 2, 4, 4)));
        assert!(Area::new(0, 0, 10, 10).intersects(&Area::new(8, 8, 4, 4)));
        assert!(!Area::new(0, 0, 10, 10).intersects(&Area::new(10, 0, 4, 4)));
        Ok(())
    }
}
