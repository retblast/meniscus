//! Surface-neutral frost panel geometry, visuals and effects.
//!
//! The panel module owns one panel story:
//!
//! - [`geometry`] resolves popover placement, the card-and-nub outline, the
//!   emerge blob math and the host regions (surface, blur, input, nub
//!   outline). It accepts host geometry and needs no layer-shell API.
//! - [`fx`] holds the refraction backdrop handle, edge-image cache and
//!   blur/refraction enablement rules.
//! - [`PanelRenderer`] paints the resolved visuals in any GPUI surface,
//!   including a normal window such as the gallery. The host still owns
//!   layer creation, output routing and surface lifecycle.
//!
//! Existing in-panel builders [`frost_panel`] and [`pressable_frost_panel`]
//! remain for simple in-window cards and use the same emerge fill and press
//! physics.
//!
//! ## Host boundary
//!
//! The host supplies: the resolved card rectangle, optional trigger anchor,
//! output bounds, emerge progress, reduced-motion preference and an optional
//! [`RefractionBackdrop`] handle. Meniscus returns [`PanelVisuals`] with the
//! surface bounds, blur region, input region and nub outline. The host
//! creates or resizes the layer surface, sets the compositor input region to
//! `regions.input`, asks for blur behind `regions.blur` (or the outline), and
//! closes the surface after retraction. Creating `wlr-layer-shell` surfaces,
//! Hyprland output routing and popup worker threads stay in the host.
use super::controls::{
    ButtonLightFocus, PressVisual, Pressure, ProjectedPressure, outer_drop_shadows,
    project_panel_padding, projected_content, shadow_layer,
};
use super::{SurfaceTag, Tokens, controls, materials};
use gpui::{
    AnyElement, Bounds, Context, ElementId, IntoElement, PathBuilder, Rgba, SharedString, Size,
    Window, canvas, div, point, prelude::*, px, size,
};
use std::cell::Cell;
use std::rc::Rc;

pub mod fx;
pub mod geometry;
pub mod motion;
pub mod scrim;

pub use fx::{RefractionBackdrop, RefractionPaint, refraction_enabled};
pub use geometry::{
    Blob, GAP, Outline, OverlayAnchor, PanelRegions, PanelRequest, PanelVisuals, PopoverPlacement,
    clip_under, frame_outline, lerp, neck_center, page_opacity, phase, resolve_panel, seed_top,
    shadow_room, smooth,
};
pub use motion::{PopoverMotion, cubic_bezier, retract_ease};
pub use scrim::{
    dismiss_scrim, dismiss_scrim_when, dismiss_scrim_with_focus_return, should_mount_scrim,
};

/// Clamp emerge animation progress into `[0.0, 1.0]`, snapping to `1.0` under reduced motion.
pub fn emerge_progress(progress: f32, reduced_motion: bool) -> f32 {
    if reduced_motion {
        1.0
    } else {
        progress.clamp(0.0, 1.0)
    }
}

/// Apply the emerge progress factor to the resolved frost fill alpha without
/// swapping to a different hardcoded color at `progress == 1.0`.
pub fn emerge_frost_fill(frost: Rgba, progress: f32, reduced_motion: bool) -> Rgba {
    let t = emerge_progress(progress, reduced_motion);
    Rgba {
        r: frost.r,
        g: frost.g,
        b: frost.b,
        a: frost.a * t,
    }
}

/// The opacity of the final depth layer during an emerge.
///
/// The blob shape carries the early emerge and cross-dissolves into the final
/// card depth, shadows, rim and refraction as the shape settles. Both layers
/// meet at the final frame without a hard swap.
pub fn emerge_depth_opacity(progress: f32, reduced_motion: bool) -> f32 {
    let t = emerge_progress(progress, reduced_motion);
    smooth(phase(t, 0.0, 0.55))
}

/// Compute the depth layer opacity for a panel frame.
///
/// While an emerge outline blob is present, cross-dissolve through
/// [`emerge_depth_opacity`]. Once no outline is present, follow
/// [`emerge_progress`] directly.
fn panel_depth_opacity(progress: f32, reduced_motion: bool, has_emerge_outline: bool) -> f32 {
    if has_emerge_outline {
        emerge_depth_opacity(progress, reduced_motion)
    } else {
        emerge_progress(progress, reduced_motion)
    }
}

/// Returns whether a rendered panel should install projective press tracking.
///
/// Mid-emerge panels ignore press tilt until the outline is gone and progress
/// has reached `1.0`. High contrast also disables press tilt.
fn panel_press_enabled(
    progress: f32,
    reduced_motion: bool,
    has_emerge_outline: bool,
    high_contrast: bool,
) -> bool {
    !high_contrast && !has_emerge_outline && emerge_progress(progress, reduced_motion) >= 1.0
}

/// Configure a top-level persistent application window root element with
/// rounded outer corners, overflow clipping, resolved sea-glass or opaque
/// fallback fill, and a root [`SurfaceTag::Glass`] compositor hint.
///
/// Use this instead of wrapping [`frost_panel`] in a square backing `div().bg(...)`,
/// which squares off the window corners. Pair it with
/// [`crate::compositor::configure_window`]:
///
/// - Pass `overlay_split: true` for windows that use translucent sea-glass
///   chrome or overlay pebbles so compositor blur/refraction follows the root
///   and child [`SurfaceTag`] hints.
/// - Pass `overlay_split: false` only for strictly opaque windows (or when
///   `tokens.blur_available()` is false, in which case `configure_window`
///   disables the split automatically).
/// - Under `reduced_transparency`, `high_contrast`, `power_saver`, or
///   `force_opaque`, the shell switches to a solid opaque fill while keeping
///   its rounded corners and clip mask intact.
pub fn window_shell(
    id: impl Into<SharedString>,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let prefs = tokens.preferences();
    let radius_f32 = tokens.radii.container;
    let radius = px(radius_f32);
    let translucent = !tokens.uses_solid_fallbacks() && !prefs.high_contrast;
    let (fill, edge, ink) = materials::resolve_style(
        super::ControlState::Resting,
        super::MaterialType::Ambient,
        tokens,
    );
    let border = if prefs.high_contrast {
        materials::to_rgba(tokens.fallbacks.edge)
    } else {
        edge.unwrap_or_else(|| materials::to_rgba(tokens.hairline))
    };

    let shell_id: SharedString = id.into();
    let surface_id = SharedString::from(format!("{shell_id}-surface"));
    div()
        .id(ElementId::from(shell_id))
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .rounded(radius)
        .overflow_hidden()
        .text_color(ink)
        .when(!translucent, |shell| {
            shell.bg(fill).border_1().border_color(border)
        })
        .when(translucent, |shell| {
            shell.child(materials::sea_glass_surface_layer_with_id(
                surface_id, fill, radius_f32, tokens,
            ))
        })
        .child(super::compositor::surface_hint(
            radius_f32,
            SurfaceTag::Glass,
            prefs,
        ))
        .child(content)
}

/// Translucent frost panel that clips content to its emerging card bounds.
pub fn frost_panel(
    id: impl Into<SharedString>,
    progress: f32,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let (frost, ink, _secondary) = materials::frost_palette(tokens);
    let reduced = tokens.preferences().reduced_motion;
    let t = emerge_progress(progress, reduced);
    let fill = emerge_frost_fill(frost, progress, reduced);
    let radius_f32 = tokens.radii.container;
    let radius = px(radius_f32);
    let rim = tokens.meniscus().frost.rim;
    let (dark, light) = (materials::to_rgba(rim.dark), materials::to_rgba(rim.light));
    let scale = |color: Rgba| Rgba {
        a: color.a * t,
        ..color
    };
    let translucent = !tokens.uses_solid_fallbacks() && !tokens.preferences().high_contrast;

    let panel = div()
        .id(ElementId::from(id.into()))
        .relative()
        .when(!translucent, |panel| panel.bg(fill))
        .text_color(ink)
        .rounded(radius)
        .overflow_hidden()
        .when(translucent, |panel| {
            panel.child(materials::sea_glass_surface_layer(fill, radius_f32, tokens))
        })
        .child(super::compositor::surface_hint(
            tokens.radii.container,
            SurfaceTag::Frost,
            tokens.preferences(),
        ))
        .when(!translucent, |panel| {
            panel.child(materials::surface_rim(
                radius_f32,
                scale(light),
                scale(dark),
            ))
        })
        .child(content);
    // Clip child regions to the panel's visible bounds so scrolling content
    // never emits blur or rim past the panel edge (#120). Paint the clipped
    // panel on the active effect layer so the backdrop pass sits under the
    // chrome instead of over it (#121).
    super::compositor::chrome_layer(super::compositor::clip_region(panel))
}

/// Interactive frost panel with shallow projective press physics on empty space.
///
/// Inner controls that mark `ButtonLightFocus::control_down` (such as buttons,
/// switches, projective rows, or `block_panel_press` elements) remain isolated
/// so pressing them never depresses the panel.
pub fn pressable_frost_panel(
    id: impl Into<SharedString>,
    progress: f32,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let prefs = tokens.preferences();
    let t = emerge_progress(progress, prefs.reduced_motion);
    let frost_tokens = tokens.meniscus().frost;
    let (frost, ink, _secondary) = materials::frost_palette(tokens);
    let fill = emerge_frost_fill(frost, progress, prefs.reduced_motion);
    let (border_dark, _border_light) =
        materials::panel_rim_lines(frost_tokens.rim, tokens.fallbacks.edge, tokens);
    let radius_f32 = tokens.radii.container;
    let translucent = !tokens.uses_solid_fallbacks() && !prefs.high_contrast;
    let shadows = if prefs.high_contrast {
        Vec::new()
    } else {
        let mut key = shadow_layer(frost_tokens.shadow.key);
        let mut contact = shadow_layer(frost_tokens.shadow.contact);
        key.color.a *= t;
        contact.color.a *= t;
        vec![key, contact]
    };
    let pressure = Pressure::projective(tokens);
    let press = Rc::new(Cell::new(PressVisual::default()));
    let pose_progress = press.clone();
    let depth = tokens.controls.lighting.panel_press_offset;
    let tilt = 0.75;
    let padding = project_panel_padding(tokens);
    let scale = |color: Rgba| Rgba {
        a: color.a * t,
        ..color
    };
    let panel = div()
        .id(ElementId::from(id.into()))
        .relative()
        .when(!translucent, |panel| {
            panel
                .bg(fill)
                .border_1()
                .border_color(if prefs.high_contrast {
                    materials::to_rgba(tokens.fallbacks.edge)
                } else {
                    // Scale border alpha continuously with emerge progress so the rim fades smoothly.
                    Rgba {
                        a: border_dark.a * t,
                        ..border_dark
                    }
                })
        })
        .text_color(ink)
        .rounded(px(radius_f32))
        .overflow_hidden()
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        });
    let panel = pressure
        .track_where(panel, false, |_, _, cx| {
            !cx.default_global::<ButtonLightFocus>().control_down
        })
        .when(translucent, |panel| {
            panel.child(materials::sea_glass_surface_layer(fill, radius_f32, tokens))
        })
        .child(pressure.shade(radius_f32, tokens, Some(press), None))
        .child(super::compositor::surface_hint(
            radius_f32,
            SurfaceTag::Frost,
            tokens.preferences(),
        ))
        .when(!translucent, |panel| {
            panel.child(materials::surface_rim(
                radius_f32,
                scale(materials::to_rgba(frost_tokens.rim.light)),
                scale(materials::to_rgba(frost_tokens.rim.dark)),
            ))
        })
        .child(content);
    // Clip child regions to the panel's visible bounds; shadows and the press
    // projection wrap outside the clip (#120). Paint the clipped panel on the
    // active effect layer so the backdrop pass sits under the chrome (#121).
    let panel = super::compositor::chrome_layer(super::compositor::clip_region(panel));
    let panel = outer_drop_shadows(panel, radius_f32, shadows);
    projected_content(
        panel,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || pose_progress.get()),
            depth,
            tilt,
            padding,
            face: None,
            tab_ear: false,
        }),
    )
}

/// Docked in-window popover card that emerges smoothly without a host-supplied
/// [`RefractionBackdrop`].
///
/// Scales shadow and rim alpha with [`emerge_depth_opacity`] and fades content
/// with [`page_opacity`] so the card settles without a hard swap.
pub fn emerging_card(
    id: impl Into<SharedString>,
    progress: f32,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let prefs = tokens.preferences();
    let reduced = prefs.reduced_motion;
    let t = emerge_progress(progress, reduced);
    let depth_opacity = emerge_depth_opacity(progress, reduced);
    let content_opacity = page_opacity(t, tokens.motion.popover.page_fade_end, reduced);
    let frost_tokens = tokens.meniscus().frost;
    let (frost, ink, _secondary) = materials::frost_palette(tokens);
    let fill = emerge_frost_fill(frost, progress, reduced);
    let radius_f32 = tokens.radii.container;
    let translucent = !tokens.uses_solid_fallbacks() && !prefs.high_contrast;
    let scale = |color: Rgba| Rgba {
        a: color.a * depth_opacity,
        ..color
    };
    let shadows = if prefs.high_contrast {
        Vec::new()
    } else {
        let mut key = shadow_layer(frost_tokens.shadow.key);
        let mut contact = shadow_layer(frost_tokens.shadow.contact);
        key.color.a *= depth_opacity;
        contact.color.a *= depth_opacity;
        vec![key, contact]
    };
    let card = div()
        .id(ElementId::from(id.into()))
        .relative()
        .when(!translucent, |panel| panel.bg(fill))
        .text_color(ink)
        .rounded(px(radius_f32))
        .overflow_hidden()
        .when(translucent, |panel| {
            panel.child(materials::sea_glass_surface_layer(fill, radius_f32, tokens))
        })
        .child(super::compositor::surface_hint(
            radius_f32,
            SurfaceTag::Frost,
            prefs,
        ))
        .when(!translucent, |panel| {
            panel.child(materials::surface_rim(
                radius_f32,
                scale(materials::to_rgba(frost_tokens.rim.light)),
                scale(materials::to_rgba(frost_tokens.rim.dark)),
            ))
        })
        .child(div().size_full().opacity(content_opacity).child(content));
    // Clip child regions to the card's visible bounds; the drop shadows stay
    // outside the clip so they still fall past the edge (#120). Paint the
    // clipped card on the active effect layer so the backdrop pass sits under
    // the chrome (#121).
    outer_drop_shadows(
        super::compositor::chrome_layer(super::compositor::clip_region(card)),
        radius_f32,
        shadows,
    )
}

/// Paint a resolved panel inside any GPUI surface.
///
/// The element is sized to `visuals.surface.size` in surface-local pixels.
/// The caller places it at `visuals.surface.origin` on the host surface.
/// Reuse one renderer per panel to keep the shadow and refraction caches.
pub struct PanelRenderer {
    depth: materials::FrostDepth,
    refraction: RefractionPaint,
}

impl Default for PanelRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl PanelRenderer {
    pub fn new() -> Self {
        Self {
            depth: materials::FrostDepth::default(),
            refraction: RefractionPaint::frost(),
        }
    }

    /// Render the visuals returned by [`resolve_panel`].
    pub fn render<V: 'static>(
        &mut self,
        visuals: &PanelVisuals,
        tokens: &Tokens,
        window: &mut Window,
        content: impl IntoElement,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let surface = visuals.surface.size;
        let shape = visuals.shape;
        let card = Bounds::new(
            point(px(shape.left), px(shape.top)),
            size(px(shape.width), px(shape.height)),
        );
        let progress = visuals.progress;
        let reduced = visuals.reduced_motion;
        let has_emerge_outline = visuals.emerge_outline.is_some();
        let depth_opacity = panel_depth_opacity(progress, reduced, has_emerge_outline);
        let blob_opacity = 1. - depth_opacity;
        let content_opacity = page_opacity(
            emerge_progress(progress, reduced),
            tokens.motion.popover.page_fade_end,
            reduced,
        );
        let panel_content = content;
        let content_control = div()
            .id("panel-content")
            .absolute()
            .left(card.left())
            .top(card.top())
            .w(card.size.width)
            .h(card.size.height)
            .p(px(1.))
            .occlude();
        let faded_content = div()
            .size_full()
            .opacity(content_opacity)
            .child(panel_content);
        let (content, press) = if panel_press_enabled(
            progress,
            reduced,
            has_emerge_outline,
            tokens.preferences().high_contrast,
        ) {
            let (content, press) =
                controls::press_panel(content_control, faded_content, card, shape.radius, tokens);
            (content, Some(press))
        } else {
            (content_control.child(faded_content), None)
        };
        // Warm the final card shape's refraction while the blob is still
        // emerging. The cache key stays stable, so the settled frame has the
        // image ready and never swaps in a new refraction pass.
        let refraction =
            self.refraction
                .image(visuals.backdrop.clone(), shape, surface, tokens, window, cx);
        // Skip FrostDepth when depth_opacity is zero so it never emits a
        // full-card SurfaceTag::Frost blur hint while hidden or retracted.
        let depth = (depth_opacity > 0.).then(|| {
            self.depth.element(
                (shape, surface),
                tokens,
                window,
                press.clone(),
                refraction,
                cx,
            )
        });
        let mut body = div().size_full().relative();
        if let Some(blob) = &visuals.emerge_outline
            && blob_opacity > 0.
        {
            body = body.child(
                div()
                    .absolute()
                    .inset_0()
                    .size_full()
                    .opacity(blob_opacity)
                    .child(paint_outline(blob.clone(), visuals.fill)),
            );
        }
        let body = body
            .when_some(depth, |body, depth| {
                body.child(
                    div()
                        .absolute()
                        .inset_0()
                        .size_full()
                        .opacity(depth_opacity)
                        .child(depth),
                )
            })
            .child(content);
        let body = if let Some(press) = press {
            controls::project_panel(body, press, card, tokens, |_| {}).into_any_element()
        } else {
            body.into_any_element()
        };
        div()
            .w(surface.width)
            .h(surface.height)
            .overflow_hidden()
            .child(body)
            .into_any_element()
    }
}

fn paint_outline(outline: Vec<gpui::Point<gpui::Pixels>>, fill: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mut path = PathBuilder::fill();
            if let Some((first, rest)) = outline.split_first() {
                path.move_to(bounds.origin + *first);
                for vertex in rest {
                    path.line_to(bounds.origin + *vertex);
                }
                path.close();
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, fill);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

// Keep the size imports used by the renderer signature and tests explicit.
const _: Option<Size<gpui::Pixels>> = None;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext};

    #[gpui::test]
    fn test_frost_panel_clips_regions_to_panel_bounds(cx: &mut TestAppContext) {
        struct PanelView;

        impl Render for PanelView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let mut tokens = Tokens::default();
                let mut prefs = tokens.preferences();
                prefs.compositor_blur = crate::theme::BlurCapability::Supported;
                tokens.set_preferences(prefs);
                div().size_full().child(frost_panel(
                    "frost-clip-test",
                    1.0,
                    div().w(px(120.)).h(px(80.)),
                    &tokens,
                ))
            }
        }

        let window = cx.add_window(|_, _| PanelView);
        let result = window.update(cx, |_, window, cx| {
            assert!(window.simulate_next_frame(cx) >= 1);
            let regions = window.compositor_regions();
            assert!(!regions.is_empty(), "expected at least one panel region");
            // Every region belongs to the panel, so its clip must equal the
            // panel's own visible bounds. Without the clip wrapper these
            // regions would carry no clip_rect at all (#120).
            assert!(
                regions.iter().all(|region| {
                    region.clip_rect == Some([region.x, region.y, region.width, region.height])
                }),
                "every panel region should be clipped to its own visible bounds"
            );
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[test]
    fn test_emerge_progress_clamps_and_respects_reduced_motion() {
        assert_eq!(emerge_progress(-0.5, false), 0.0);
        assert_eq!(emerge_progress(0.4, false), 0.4);
        assert_eq!(emerge_progress(1.5, false), 1.0);
        assert_eq!(emerge_progress(0.2, true), 1.0);
    }

    #[test]
    fn test_emerge_depth_opacity_cross_dissolves_without_a_swap() {
        assert_eq!(emerge_depth_opacity(0.0, false), 0.0);
        assert!(emerge_depth_opacity(0.1, false) > 0.0);
        assert!(emerge_depth_opacity(0.3, false) > emerge_depth_opacity(0.1, false));
        assert_eq!(emerge_depth_opacity(0.55, false), 1.0);
        assert_eq!(emerge_depth_opacity(0.999, false), 1.0);
        assert_eq!(emerge_depth_opacity(1.0, false), 1.0);
        assert_eq!(emerge_depth_opacity(0.4, true), 1.0);
    }

    #[test]
    fn test_emerge_frost_fill_keeps_rgb_continuous() {
        let base = Rgba {
            r: 0.9,
            g: 0.95,
            b: 0.98,
            a: 0.8,
        };
        let mid = emerge_frost_fill(base, 0.5, false);
        let full = emerge_frost_fill(base, 1.0, false);
        assert_eq!((mid.r, mid.g, mid.b), (base.r, base.g, base.b));
        assert_eq!((full.r, full.g, full.b), (base.r, base.g, base.b));
        assert!((mid.a - 0.4).abs() < 1e-6);
        assert!((full.a - 0.8).abs() < 1e-6);
    }

    #[test]
    fn test_panel_depth_opacity_and_press_gate() {
        assert_eq!(panel_depth_opacity(0.25, false, false), 0.25);
        assert_eq!(
            panel_depth_opacity(0.25, false, true),
            emerge_depth_opacity(0.25, false)
        );
        assert_eq!(panel_depth_opacity(0.25, true, false), 1.0);

        assert!(!panel_press_enabled(0.5, false, false, false));
        assert!(!panel_press_enabled(1.0, false, true, false));
        assert!(!panel_press_enabled(1.0, false, false, true));
        assert!(panel_press_enabled(1.0, false, false, false));
        assert!(panel_press_enabled(0.3, true, false, false));
    }

    #[test]
    fn test_emerging_card_across_progress_and_reduced_motion() {
        let mut tokens = Tokens::default();
        let fade_end = tokens.motion.popover.page_fade_end;

        for progress in [0.0_f32, 0.5, 1.0] {
            let _ = emerging_card(format!("card-{progress}"), progress, div(), &tokens);
            let t = emerge_progress(progress, false);
            let depth = emerge_depth_opacity(progress, false);
            let content = page_opacity(t, fade_end, false);
            assert!((0.0..=1.0).contains(&depth));
            assert!((0.0..=1.0).contains(&content));
        }

        let mut prefs = tokens.preferences();
        prefs.reduced_motion = true;
        tokens.set_preferences(prefs);
        let _ = emerging_card("card-reduced", 0.2, div(), &tokens);
        assert_eq!(emerge_depth_opacity(0.2, true), 1.0);
        assert_eq!(
            page_opacity(emerge_progress(0.2, true), fade_end, true),
            1.0
        );
    }
}
