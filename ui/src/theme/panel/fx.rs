//! Blur and refraction effects for surface-neutral panels.
//!
//! The host supplies the wallpaper image handle and the sampled surface
//! layout. [`RefractionPaint`] caches one edge image per panel and drops
//! stale work when the backdrop changes. The compositor-specific blur
//! surface lifecycle stays with the host.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Context, RenderImage, Size, Window};

use crate::theme::Tokens;
use crate::theme::backdrop::{Area, WallpaperFit};
use crate::theme::depth::Card;

/// An unobstructed wallpaper handle and the position of a surface over it.
#[derive(Clone)]
pub struct RefractionBackdrop {
    pub wallpaper: Arc<RenderImage>,
    pub wallpaper_size: [u32; 2],
    pub fit: WallpaperFit,
    pub output: [i32; 2],
    pub surface: Area,
    pub sample: Area,
    pub occlusions: Vec<Area>,
}

impl PartialEq for RefractionBackdrop {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.wallpaper, &other.wallpaper)
            && self.wallpaper_size == other.wallpaper_size
            && self.fit == other.fit
            && self.output == other.output
            && self.surface == other.surface
            && self.sample == other.sample
            && self.occlusions == other.occlusions
    }
}

impl RefractionBackdrop {
    /// Prepare the transparent edge image off the UI thread. The shared
    /// outline supplies the same corners and nub as the tint and shadow.
    pub fn edge_image(
        &self,
        outline: &[[f32; 2]],
        size: [u32; 2],
        scale: f32,
        optics: [f32; 4],
    ) -> Option<Arc<RenderImage>> {
        let [width, height] = size;
        let [band, shift, opacity, detail] = optics;
        if !band.is_finite() || band <= 0. || !scale.is_finite() || scale <= 0. {
            return None;
        }
        // Do not draw a sharp wallpaper behind another client. Fall back to
        // compositor blur across the whole face if any window overlaps it.
        let detail = if self.occlusions.is_empty() {
            detail.min(opacity)
        } else {
            0.
        };
        let [image_width, image_height] = self.wallpaper_size;
        let placement = self
            .fit
            .placement(self.output, [image_width, image_height])?;
        self.fit
            .image_region(self.output, [image_width, image_height], self.sample)?;
        let wallpaper = self.wallpaper.as_bytes(0)?;
        let covered = |[x, y]: [f32; 2]| {
            self.occlusions.iter().any(|area| {
                x >= area.x as f32
                    && x < (area.x + area.width) as f32
                    && y >= area.y as f32
                    && y < (area.y + area.height) as f32
            })
        };
        let mut image = image::RgbaImage::new(width, height);
        let mut crossings = Vec::new();
        let mut nearest = vec![(band * band, [0., 0.]); width as usize];
        // Bucket edges by their Y-interval expanded by `band` so each row only
        // visits edges that can produce a crossing or fall within `band`.
        let mut row_edges: Vec<Vec<usize>> = vec![Vec::new(); height as usize];
        if height > 0 {
            for (edge_index, (&[_ax, ay], &[_bx, by])) in outline
                .iter()
                .zip(outline.iter().cycle().skip(1))
                .enumerate()
            {
                let low = (ay.min(by) - band) * scale - 0.5;
                let high = (ay.max(by) + band) * scale - 0.5;
                if high < 0. {
                    continue;
                }
                let start_row = low.floor().max(0.) as usize;
                let end_row = (high.ceil().max(0.) as usize).min(height as usize - 1);
                if start_row <= end_row {
                    for bucket in &mut row_edges[start_row..=end_row] {
                        bucket.push(edge_index);
                    }
                }
            }
        }
        let edge_count = outline.len();
        for (y, bucket) in row_edges.iter().enumerate() {
            let y = y as u32;
            let py = (y as f32 + 0.5) / scale;
            crossings.clear();
            nearest.fill((band * band, [0., 0.]));
            for &edge_index in bucket {
                let [ax, ay] = outline[edge_index];
                let [bx, by] = outline[(edge_index + 1) % edge_count];
                let (dx, dy) = (bx - ax, by - ay);
                if (ay <= py && py < by) || (by <= py && py < ay) {
                    crossings.push(ax + (py - ay) / dy * dx);
                }
                if py < ay.min(by) - band || py > ay.max(by) + band {
                    continue;
                }
                let squared_length = dx * dx + dy * dy;
                if squared_length == 0. {
                    continue;
                }
                let start = ((ax.min(bx) - band) * scale).floor() as usize;
                let end = (((ax.max(bx) + band) * scale).ceil() as usize).min(nearest.len());
                for (x, (distance, normal)) in nearest.iter_mut().enumerate().take(end).skip(start)
                {
                    let px = (x as f32 + 0.5) / scale;
                    let along = (((px - ax) * dx + (py - ay) * dy) / squared_length).clamp(0., 1.);
                    let (nx, ny) = (ax + along * dx - px, ay + along * dy - py);
                    let squared_distance = nx * nx + ny * ny;
                    if squared_distance < *distance {
                        *distance = squared_distance;
                        *normal = if squared_distance > 0. {
                            let length = squared_distance.sqrt();
                            [nx / length, ny / length]
                        } else {
                            let length = squared_length.sqrt();
                            [dy / length, -dx / length]
                        };
                    }
                }
            }
            crossings.sort_unstable_by(f32::total_cmp);
            for (x, &(distance, [nx, ny])) in nearest.iter().enumerate() {
                if detail == 0. && distance >= band * band {
                    continue;
                }
                let px = (x as f32 + 0.5) / scale;
                if crossings.partition_point(|edge| *edge <= px) % 2 == 0 {
                    continue;
                }
                let weight = (1. - distance.sqrt() / band).powi(2);
                let ray = shift * weight;
                let point = [self.surface.x as f32 + px, self.surface.y as f32 + py];
                let sample = [point[0] + nx * ray, point[1] + ny * ray];
                let sample = std::array::from_fn(|axis| {
                    sample[axis].clamp(0., self.output[axis] as f32 - 0.5)
                });
                if covered(point) || covered(sample) {
                    continue;
                }
                let [sx, sy] = placement.image_point(sample);
                let sx = sx.floor().clamp(0., (image_width - 1) as f32) as usize;
                let sy = sy.floor().clamp(0., (image_height - 1) as f32) as usize;
                let index = (sy * image_width as usize + sx) * 4;
                let [b, g, r, alpha] = *wallpaper.get(index..index + 4)?.first_chunk::<4>()?;
                if alpha == 255 {
                    let alpha = ((detail + (opacity - detail) * weight) * 255.).round() as u8;
                    image.put_pixel(x as u32, y, image::Rgba([b, g, r, alpha]));
                }
            }
        }
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(image)])))
    }
}

/// Whether refraction is allowed under the current preferences and tokens.
pub fn refraction_enabled(tokens: &Tokens) -> bool {
    let lighting = tokens.controls.lighting;
    tokens.blur_available()
        && tokens.meniscus().contrast.measure_wallpaper
        && lighting.refraction_width > 0.
        && lighting.refraction_shift > 0.
        && lighting.refraction_opacity.percent() > 0
}

/// The cached edge image and the parameters it was drawn for.
#[derive(Default)]
pub struct RefractionPaint {
    edge: Option<CachedRefraction>,
    frost: bool,
}

struct CachedRefraction {
    key: RefractionKey,
    image: Rc<RefCell<Option<Arc<RenderImage>>>>,
}

#[derive(PartialEq)]
struct RefractionKey {
    backdrop: RefractionBackdrop,
    card: Card,
    size: [u32; 2],
    scale: f32,
    optics: [f32; 4],
}

impl RefractionPaint {
    /// A paint cache for a frost card detail level.
    pub fn frost() -> Self {
        Self {
            edge: None,
            frost: true,
        }
    }

    /// Cache one edge image. A previous worker keeps only a weak reference,
    /// so it cannot publish an image after the backdrop changes.
    pub fn image<V: 'static>(
        &mut self,
        backdrop: Option<RefractionBackdrop>,
        card: Card,
        surface: Size<gpui::Pixels>,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Option<Arc<RenderImage>> {
        let scale = window.scale_factor();
        let logical = [f32::from(surface.width), f32::from(surface.height)];
        let size = logical.map(|side| (side * scale).ceil() as u32);
        let lighting = tokens.controls.lighting;
        let request = backdrop
            .filter(|backdrop| {
                let reported = [
                    backdrop.surface.width as f32,
                    backdrop.surface.height as f32,
                ];
                !size.contains(&0)
                    && logical
                        .into_iter()
                        .zip(reported)
                        .all(|(a, b)| (a - b).abs() <= 1.)
            })
            .map(|backdrop| RefractionKey {
                backdrop,
                card,
                size,
                scale,
                optics: [
                    lighting.refraction_width,
                    lighting.refraction_shift,
                    f32::from(lighting.refraction_opacity.percent()) / 100.,
                    if self.frost {
                        f32::from(lighting.panel_detail.percent()) / 100.
                    } else {
                        0.
                    },
                ],
            });
        if let Some(cached) = &self.edge
            && Some(&cached.key) == request.as_ref()
        {
            return cached.image.borrow().clone();
        }
        if let Some(cached) = self.edge.take()
            && let Some(image) = cached.image.borrow_mut().take()
        {
            let _ = window.drop_image(image);
        }
        let key = request?;
        let outline = key.card.outline();
        let backdrop = key.backdrop.clone();
        let optics = key.optics;
        let worker = cx
            .background_executor()
            .spawn(async move { backdrop.edge_image(&outline, size, scale, optics) });
        let image = Rc::new(RefCell::new(None));
        let weak = Rc::downgrade(&image);
        cx.spawn(async move |view, cx| {
            let result = worker.await;
            if let Some(image) = weak.upgrade() {
                *image.borrow_mut() = result;
                let _ = view.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
        self.edge = Some(CachedRefraction { key, image });
        None
    }
}

/// Drop cached images when a surface closes.
impl Drop for RefractionPaint {
    fn drop(&mut self) {
        self.edge = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_panel_refraction_follows_preferences() {
        let mut tokens = Tokens::default();
        assert!(!refraction_enabled(&tokens));
        tokens.set_compositor_blur(crate::theme::BlurCapability::Supported);
        assert!(refraction_enabled(&tokens));
        let mut prefs = tokens.preferences();
        prefs.reduced_transparency = true;
        tokens.set_preferences(prefs);
        assert!(!refraction_enabled(&tokens));
    }

    #[test]
    fn test_ui_panel_refraction_backdrop_equality_tracks_image_identity() {
        let image = Arc::new(RenderImage::new(Vec::new()));
        let backdrop = RefractionBackdrop {
            wallpaper: image.clone(),
            wallpaper_size: [16, 16],
            fit: WallpaperFit::Cover,
            output: [16, 16],
            surface: Area::new(0, 0, 8, 8),
            sample: Area::new(0, 0, 8, 8),
            occlusions: Vec::new(),
        };
        assert!(backdrop == backdrop.clone());
        let other = RefractionBackdrop {
            wallpaper: Arc::new(RenderImage::new(Vec::new())),
            ..backdrop.clone()
        };
        assert!(backdrop != other);
    }

    #[test]
    fn test_ui_panel_refraction_edge_image_from_synthetic_wallpaper() {
        let mut pixels = Vec::new();
        for index in 0..16 {
            pixels.extend_from_slice(&[index as u8, 40, 80, 255]);
        }
        let wallpaper = image::RgbaImage::from_raw(4, 4, pixels).expect("pixels");
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(wallpaper)]));
        let backdrop = RefractionBackdrop {
            wallpaper: image,
            wallpaper_size: [4, 4],
            fit: WallpaperFit::Fill,
            output: [40, 30],
            surface: Area::new(0, 0, 40, 30),
            sample: Area::new(0, 0, 40, 30),
            occlusions: Vec::new(),
        };
        let outline = [[0., 0.], [40., 0.], [40., 30.], [0., 30.]];
        let edge = backdrop.edge_image(&outline, [8, 8], 1., [3., 2., 0.5, 0.4]);
        let edge = edge.expect("edge image");
        assert_eq!(edge.size(0).width.0, 8);
        assert_eq!(edge.size(0).height.0, 8);
    }

    #[test]
    fn test_ui_panel_refraction_edge_image_rejects_invalid_band_or_scale() {
        let mut pixels = Vec::new();
        for index in 0..16 {
            pixels.extend_from_slice(&[index as u8, 40, 80, 255]);
        }
        let Some(wallpaper) = image::RgbaImage::from_raw(4, 4, pixels) else {
            panic!("synthetic wallpaper pixels should match 4x4 RGBA");
        };
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(wallpaper)]));
        let backdrop = RefractionBackdrop {
            wallpaper: image,
            wallpaper_size: [4, 4],
            fit: WallpaperFit::Fill,
            output: [40, 30],
            surface: Area::new(0, 0, 40, 30),
            sample: Area::new(0, 0, 40, 30),
            occlusions: Vec::new(),
        };
        let outline = [[0., 0.], [40., 0.], [40., 30.], [0., 30.]];
        assert!(
            backdrop
                .edge_image(&outline, [8, 8], 1., [0., 2., 0.5, 0.4])
                .is_none()
        );
        assert!(
            backdrop
                .edge_image(&outline, [8, 8], 1., [-1., 2., 0.5, 0.4])
                .is_none()
        );
        assert!(
            backdrop
                .edge_image(&outline, [8, 8], 1., [f32::NAN, 2., 0.5, 0.4])
                .is_none()
        );
        assert!(
            backdrop
                .edge_image(&outline, [8, 8], 0., [3., 2., 0.5, 0.4])
                .is_none()
        );
        assert!(
            backdrop
                .edge_image(&outline, [8, 8], f32::NAN, [3., 2., 0.5, 0.4])
                .is_none()
        );
    }
}
