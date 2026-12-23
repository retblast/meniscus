//! Surface-neutral panel geometry: placement, nub outline, emerge math and
//! the regions a host must create.
//!
//! All bounds are in output logical pixels unless a name says `local`.
//! `PanelVisuals::shape` and `outline` are surface-local for painting; the
//! `PanelRegions` values are in output pixels for the host compositor or
//! window.
use gpui::{Bounds, Edges, Pixels, Point, Size, point, px, size};

use crate::theme::depth::{Card, Margin, Pointer};
use crate::theme::meniscus::Nub;
use crate::theme::{ControlState, MaterialType, Tokens, materials};

use super::fx::RefractionBackdrop;

/// The gap between a panel and the output edge, and between a control and
/// the panel that opens from it.
pub const GAP: Pixels = px(12.);

/// The top bar's height in logical pixels. A popover opening downward from
/// a control in the top bar starts below this clearance so it never covers
/// the bar.
pub const BAR_HEIGHT: f32 = 36.;

/// The room a frost card's shadow needs around it.
pub fn shadow_room(tokens: &Tokens) -> Edges<Pixels> {
    let Margin {
        top,
        right,
        bottom,
        left,
    } = Margin::from_shadow(&tokens.meniscus().frost.shadow);
    Edges {
        top: px(top),
        right: px(right),
        bottom: px(bottom),
        left: px(left),
    }
}

/// A trigger's bounds on an output, used to anchor a popover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayAnchor {
    /// The trigger control's bounds on the output.
    pub button: Bounds<Pixels>,
    /// The output size.
    pub output: Size<Pixels>,
}

impl OverlayAnchor {
    pub fn new(button: Bounds<Pixels>, output: Size<Pixels>) -> Self {
        Self { button, output }
    }

    /// Shift the trigger bounds by an offset from the output size.
    pub fn offset(mut self, offset: impl FnOnce(Size<Pixels>) -> Point<Pixels>) -> Self {
        self.button.origin += offset(self.output);
        self
    }

    /// Place a popover of `desired` size from this trigger.
    pub fn place(&self, desired: Size<Pixels>, shadow: Edges<Pixels>) -> PopoverPlacement {
        PopoverPlacement::new(self.button, self.output, desired, shadow)
    }
}

/// Where a frost card and the surface that carries it sit on their output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopoverPlacement {
    /// The card rectangle on the output.
    pub card: Bounds<Pixels>,
    /// The card plus shadow room (and the control-side gutter).
    pub surface: Bounds<Pixels>,
    /// The trigger centre relative to the card's left edge, on the seed
    /// line.
    pub origin: Point<Pixels>,
    /// The gutter between the control-side surface edge and the card.
    pub top_inset: Pixels,
    /// Whether the card opens upward (the trigger is below the card).
    pub opens_up: bool,
}

impl PopoverPlacement {
    /// Place a card of `desired` size above or below `button`, clamped to
    /// the output with room for the shadow.
    pub fn new(
        button: Bounds<Pixels>,
        output: Size<Pixels>,
        desired: Size<Pixels>,
        shadow: Edges<Pixels>,
    ) -> Self {
        let center = button.center().x;
        let margin = if desired.width + GAP * 2. <= output.width {
            GAP
        } else {
            px(0.)
        };
        let width = if margin == px(0.) {
            output.width.max(px(1.))
        } else {
            desired.width
        };
        let left = (center - width / 2.).clamp(margin, (output.width - width - margin).max(margin));
        let below = output.height - button.bottom();
        let above = button.top();
        let opens_up = below < desired.height + GAP * 2. && above > below;
        let edge = if opens_up {
            button.top()
        } else {
            button.bottom()
        };
        let top_inset = if opens_up {
            GAP
        } else {
            px(BAR_HEIGHT).max(edge) + GAP - edge
        };
        let available = if opens_up { above } else { below };
        let height = desired
            .height
            .min((available - top_inset - GAP).max(px(1.)));
        let top = if opens_up {
            edge - top_inset - height
        } else {
            edge + top_inset
        };
        let card = Bounds::new(point(left, top), size(width, height));
        // A card that opens downward ends its surface at the control's edge
        // where the emerge seed hides, so on that side the gutter is all the
        // room the shadow gets. A card that opens upward keeps the whole
        // room under it and the emerge is cut off at the control's edge.
        let room = if opens_up {
            Edges {
                bottom: shadow.bottom.max(top_inset),
                ..shadow
            }
        } else {
            Edges {
                top: top_inset,
                ..shadow
            }
        };
        Self {
            card,
            surface: Self::surface(card, output, room),
            origin: point(center - left, px(0.)),
            top_inset,
            opens_up,
        }
    }

    /// A card with no control to grow from.
    pub fn unanchored(card: Bounds<Pixels>, output: Size<Pixels>, shadow: Edges<Pixels>) -> Self {
        Self {
            card,
            surface: Self::surface(card, output, shadow),
            origin: point(px(0.), px(0.)),
            top_inset: px(0.),
            opens_up: false,
        }
    }

    /// The surface that carries `card`: the card with `room` around it, as
    /// far as the output reaches.
    pub fn surface(
        card: Bounds<Pixels>,
        output: Size<Pixels>,
        room: Edges<Pixels>,
    ) -> Bounds<Pixels> {
        let within = |room: Pixels, space: Pixels| room.min(space).max(px(0.));
        Bounds::from_corners(
            point(
                card.left() - within(room.left, card.left()),
                card.top() - within(room.top, card.top()),
            ),
            point(
                card.right() + within(room.right, output.width - card.right()),
                card.bottom() + within(room.bottom, output.height - card.bottom()),
            ),
        )
    }

    /// The card margin inside [`PopoverPlacement::surface`].
    pub fn margin(&self) -> Margin {
        Margin {
            top: f32::from(self.card.top() - self.surface.top()),
            right: f32::from(self.surface.right() - self.card.right()),
            bottom: f32::from(self.surface.bottom() - self.card.bottom()),
            left: f32::from(self.card.left() - self.surface.left()),
        }
    }

    /// The card rectangle relative to the surface origin.
    pub fn local_card(&self) -> Bounds<Pixels> {
        Bounds::new(
            point(
                self.card.left() - self.surface.left(),
                self.card.top() - self.surface.top(),
            ),
            self.card.size,
        )
    }
}

/// A panel's resolved surface geometry plus the regions the host must
/// create.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelRegions {
    /// The surface bounds on the output (card plus shadow room).
    pub surface: Bounds<Pixels>,
    /// The rectangle the compositor should blur, covering the card and nub.
    pub blur: Bounds<Pixels>,
    /// The rectangle that accepts input, the card itself.
    pub input: Bounds<Pixels>,
    /// The final card-and-nub outline in output pixels.
    pub nub_outline: Vec<[f32; 2]>,
}

/// The resolved visuals for one frame of a panel.
#[derive(Clone)]
pub struct PanelVisuals {
    /// The card rectangle in output pixels.
    pub card: Bounds<Pixels>,
    /// The surface bounds in output pixels.
    pub surface: Bounds<Pixels>,
    /// The frost card shape in surface-local pixels, including the nub.
    pub shape: Card,
    /// The flattened card-and-nub outline in surface-local pixels.
    pub outline: Vec<Point<Pixels>>,
    /// The emerging blob outline in surface-local pixels, when mid-emerge.
    pub emerge_outline: Option<Vec<Point<Pixels>>>,
    /// Resolved frost fill at this progress.
    pub fill: gpui::Rgba,
    /// Clamped emerge progress (`1.0` at rest and under reduced motion).
    pub progress: f32,
    /// Whether reduced motion was requested.
    pub reduced_motion: bool,
    /// The regions the host must create.
    pub regions: PanelRegions,
    /// Optional wallpaper/backdrop handle for refraction.
    pub backdrop: Option<RefractionBackdrop>,
}

/// The host-supplied geometry for one panel frame.
#[derive(Clone)]
pub struct PanelRequest {
    /// The card rectangle in output pixels.
    pub card: Bounds<Pixels>,
    /// The trigger rectangle in output pixels, when anchored.
    pub anchor: Option<Bounds<Pixels>>,
    /// The output size.
    pub output: Size<Pixels>,
    /// The host-resolved surface bounds; computed from the card and shadow
    /// room when absent.
    pub surface: Option<Bounds<Pixels>>,
    /// Emerge progress in `0.0..=1.0`.
    pub progress: f32,
    /// Reduced motion preference.
    pub reduced_motion: bool,
    /// Whether the card opens upward.
    pub opens_up: bool,
    /// The control-side gutter.
    pub top_inset: Pixels,
    /// Optional wallpaper/backdrop handle for refraction.
    pub backdrop: Option<RefractionBackdrop>,
}

impl PanelRequest {
    /// A panel with no trigger.
    pub fn unanchored(
        card: Bounds<Pixels>,
        output: Size<Pixels>,
        progress: f32,
        reduced_motion: bool,
    ) -> Self {
        Self {
            card,
            anchor: None,
            output,
            surface: None,
            progress,
            reduced_motion,
            opens_up: false,
            top_inset: px(0.),
            backdrop: None,
        }
    }

    /// A panel anchored to `anchor` (trigger bounds), placed in the card
    /// rectangle `card`.
    pub fn anchored(
        anchor: Bounds<Pixels>,
        card: Bounds<Pixels>,
        output: Size<Pixels>,
        progress: f32,
        reduced_motion: bool,
    ) -> Self {
        let opens_up = anchor.center().y >= card.bottom();
        let top_inset = if opens_up {
            (anchor.top() - card.bottom()).max(px(0.))
        } else {
            (card.top() - anchor.bottom()).max(px(0.))
        };
        Self {
            card,
            anchor: Some(anchor),
            output,
            surface: None,
            progress,
            reduced_motion,
            opens_up,
            top_inset,
            backdrop: None,
        }
    }

    /// A panel from a resolved [`PopoverPlacement`].
    pub fn from_placement(
        placement: &PopoverPlacement,
        anchor: Bounds<Pixels>,
        output: Size<Pixels>,
        progress: f32,
        reduced_motion: bool,
    ) -> Self {
        Self {
            card: placement.card,
            anchor: Some(anchor),
            output,
            surface: Some(placement.surface),
            progress,
            reduced_motion,
            opens_up: placement.opens_up,
            top_inset: placement.top_inset,
            backdrop: None,
        }
    }

    /// Attach a wallpaper/backdrop handle for refraction.
    pub fn with_backdrop(mut self, backdrop: Option<RefractionBackdrop>) -> Self {
        self.backdrop = backdrop;
        self
    }
}

/// Resolve a panel frame's visuals and host regions.
pub fn resolve_panel(request: &PanelRequest, tokens: &Tokens) -> PanelVisuals {
    let reduced_motion = request.reduced_motion;
    let progress = super::emerge_progress(request.progress, reduced_motion);
    let surface = request.surface.unwrap_or_else(|| {
        let room = shadow_room(tokens);
        let room = if request.opens_up {
            Edges {
                bottom: room.bottom.max(request.top_inset),
                ..room
            }
        } else {
            Edges {
                top: request.top_inset,
                ..room
            }
        };
        PopoverPlacement::surface(request.card, request.output, room)
    });
    let local_card = Bounds::new(
        point(
            request.card.left() - surface.left(),
            request.card.top() - surface.top(),
        ),
        request.card.size,
    );
    let anchored = request.top_inset > px(0.);
    let pointer = if anchored {
        request.anchor.map(|anchor| {
            let at = f32::from(anchor.center().x - request.card.left());
            Pointer::new(at, tokens.meniscus().frost.nub, request.opens_up)
        })
    } else {
        None
    };
    let shape = Card {
        left: f32::from(local_card.left()),
        top: f32::from(local_card.top()),
        width: f32::from(local_card.size.width),
        height: f32::from(local_card.size.height),
        radius: materials::radius(MaterialType::Frost, tokens),
        pointer,
    };
    let outline = shape
        .outline()
        .into_iter()
        .map(|[x, y]| point(px(x), px(y)))
        .collect::<Vec<_>>();
    let nub_outline = shape
        .outline()
        .into_iter()
        .map(|[x, y]| [x + f32::from(surface.left()), y + f32::from(surface.top())])
        .collect::<Vec<_>>();
    let blur = bounds_of_outline(&nub_outline, request.card);
    let stage = stage_bounds(local_card, request.top_inset, request.opens_up);
    let origin = request
        .anchor
        .map(|anchor| point(anchor.center().x - (surface.left() + stage.left()), px(0.)));
    let emerge_outline = if progress >= 1.0 || reduced_motion {
        None
    } else {
        frame_outline(
            stage.size,
            tokens,
            progress,
            request.top_inset,
            request.opens_up,
            origin,
        )
        .map(|outline| {
            outline
                .into_iter()
                .map(|vertex| vertex + stage.origin)
                .collect::<Vec<_>>()
        })
        .map(|outline| {
            if request.opens_up {
                clip_under(outline, stage.bottom())
            } else {
                outline
            }
        })
    };
    let (frost, _, _) = materials::frost_palette(tokens);
    let fill = super::emerge_frost_fill(frost, progress, reduced_motion);
    PanelVisuals {
        card: request.card,
        surface,
        shape,
        outline,
        emerge_outline,
        fill,
        progress,
        reduced_motion,
        regions: PanelRegions {
            surface,
            blur,
            input: request.card,
            nub_outline,
        },
        backdrop: request.backdrop.clone(),
    }
}

fn bounds_of_outline(outline: &[[f32; 2]], fallback: Bounds<Pixels>) -> Bounds<Pixels> {
    let Some(first) = outline.first() else {
        return fallback;
    };
    let mut bounds = Bounds::new(point(px(first[0]), px(first[1])), size(px(0.), px(0.)));
    for [x, y] in outline.iter().skip(1) {
        bounds = bounds.union(&Bounds::new(point(px(*x), px(*y)), size(px(0.), px(0.))));
    }
    bounds
}

fn stage_bounds(local_card: Bounds<Pixels>, top_inset: Pixels, opens_up: bool) -> Bounds<Pixels> {
    let top = if opens_up {
        local_card.top()
    } else {
        local_card.top() - top_inset
    };
    Bounds::new(
        point(local_card.left(), top),
        size(local_card.size.width, local_card.size.height + top_inset),
    )
}

/// The emerged blob outline for `stage` at `progress`, in stage-local
/// pixels. Returns `None` at rest, under reduced motion, or with no area.
pub fn frame_outline(
    stage_size: Size<Pixels>,
    tokens: &Tokens,
    progress: f32,
    top_inset: Pixels,
    opens_up: bool,
    origin: Option<Point<Pixels>>,
) -> Option<Vec<Point<Pixels>>> {
    let from_bar = top_inset > px(0.);
    if progress == 1.
        || tokens.preferences().reduced_motion
        || stage_size.width <= px(0.)
        || stage_size.height <= top_inset
    {
        return None;
    }
    let wide = f32::from(stage_size.width);
    let tall = f32::from(stage_size.height);
    let panel_top = f32::from(top_inset);
    let seed = tokens.motion.popover.seed;
    let origin = origin.unwrap_or(point(stage_size.width / 2., px(8.)));
    let (x, y) = if from_bar {
        (f32::from(origin.x), f32::from(origin.y))
    } else {
        (
            f32::from(origin.x).clamp(seed / 2., (wide - seed / 2.).max(seed / 2.)),
            f32::from(origin.y).clamp(4., tall.max(4.)),
        )
    };
    let expansion = phase(progress, 0.12, 1.);
    let growth = smooth(expansion);
    let width = lerp(seed.min(wide), wide, growth);
    let left = (lerp(x, wide / 2., growth) - width / 2.).clamp(0., (wide - width).max(0.));
    let seed_top = seed_top(y, seed, from_bar, progress);
    let top = lerp(seed_top, panel_top, growth).min(tall);
    let height = lerp(seed.min(tall), tall - panel_top, growth).min(tall - top);
    let radius = lerp(
        seed / 2.,
        materials::radius(MaterialType::Frost, tokens),
        growth,
    );
    let neck_strength =
        smooth(phase(top - y, 0., seed / 2.)) * (1. - smooth(phase(progress, 0.46, 0.80)));
    let neck =
        (!tokens.preferences().power_saver && neck_strength > 0.).then_some((x, y, neck_strength));
    let blob = Blob {
        left,
        top,
        width,
        height,
        radius,
    };
    Some(blob.outline(neck, |x, y| {
        point(px(x), px(if opens_up { tall - y } else { y }))
    }))
}

/// The rounded body of an emerging blob.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

impl Blob {
    /// The neck forms part of the top edge so the tint is drawn only once.
    pub fn outline(
        &self,
        neck: Option<(f32, f32, f32)>,
        at: impl Fn(f32, f32) -> Point<Pixels>,
    ) -> Vec<Point<Pixels>> {
        let Self {
            left,
            top,
            width,
            height,
            radius,
        } = *self;
        let right = left + width;
        let bottom = top + height;
        let shoulder = neck.map_or(0., |(_, _, pinch)| (width * 0.32).min(28.) * pinch);
        let radius = radius.min((width / 2. - shoulder).max(0.)).min(height / 2.);
        let tangent = 0.552_284_8 * radius;
        let mut path = Outline::new(at(left + radius, top));
        if let Some((x, y, pinch)) = neck {
            let center = neck_center(x, left, width, radius + shoulder);
            let stem = 6.5 * pinch;
            let rise = top - y;
            path.line_to(at(center - shoulder, top));
            path.cubic_bezier_to(
                at(x - stem, y),
                at(center - shoulder + shoulder * 0.7, top),
                at(x - stem, y + rise * 0.52),
            );
            path.line_to(at(x + stem, y));
            path.cubic_bezier_to(
                at(center + shoulder, top),
                at(x + stem, y + rise * 0.52),
                at(center + shoulder - shoulder * 0.7, top),
            );
        }
        path.line_to(at(right - radius, top));
        path.cubic_bezier_to(
            at(right, top + radius),
            at(right - radius + tangent, top),
            at(right, top + radius - tangent),
        );
        path.line_to(at(right, bottom - radius));
        path.cubic_bezier_to(
            at(right - radius, bottom),
            at(right, bottom - radius + tangent),
            at(right - radius + tangent, bottom),
        );
        path.line_to(at(left + radius, bottom));
        path.cubic_bezier_to(
            at(left, bottom - radius),
            at(left + radius - tangent, bottom),
            at(left, bottom - radius + tangent),
        );
        path.line_to(at(left, top + radius));
        path.cubic_bezier_to(
            at(left + radius, top),
            at(left, top + radius - tangent),
            at(left + radius - tangent, top),
        );
        path.points
    }
}

/// A flattened outline path used for paint and compositor masks.
#[derive(Clone, Debug)]
pub struct Outline {
    pub points: Vec<Point<Pixels>>,
    last: Point<Pixels>,
}

impl Outline {
    pub fn new(start: Point<Pixels>) -> Self {
        Self {
            points: vec![start],
            last: start,
        }
    }

    pub fn line_to(&mut self, point: Point<Pixels>) {
        self.points.push(point);
        self.last = point;
    }

    pub fn cubic_bezier_to(&mut self, end: Point<Pixels>, a: Point<Pixels>, b: Point<Pixels>) {
        let start = self.last;
        for step in 1..=12 {
            let t = step as f32 / 12.;
            let u = 1. - t;
            self.line_to(
                start * u.powi(3) + a * (3. * u * u * t) + b * (3. * u * t * t) + end * t.powi(3),
            );
        }
    }
}

/// The part of `outline` that is not under the horizontal line `edge`.
pub fn clip_under(outline: Vec<Point<Pixels>>, edge: Pixels) -> Vec<Point<Pixels>> {
    let Some(mut previous) = outline.last().copied() else {
        return outline;
    };
    let mut clipped = Vec::with_capacity(outline.len() + 2);
    for vertex in outline {
        let inside = vertex.y <= edge;
        if inside != (previous.y <= edge) {
            let crossing = (edge - previous.y) / (vertex.y - previous.y);
            clipped.push(point(previous.x + (vertex.x - previous.x) * crossing, edge));
        }
        if inside {
            clipped.push(vertex);
        }
        previous = vertex;
    }
    clipped
}

/// Clamp a neck centre to the straight edge, in local coordinates so a
/// zero-width interval stays valid at fractional positions.
pub fn neck_center(x: f32, left: f32, width: f32, inset: f32) -> f32 {
    let inset = inset.min(width / 2.);
    left + (x - left).clamp(inset, width - inset)
}

/// A page's content fades in until the emerge reaches `fade_end`. Reduced
/// motion replaces the emerge with a crossfade across the whole duration.
pub fn page_opacity(progress: f32, fade_end: f32, reduced: bool) -> f32 {
    if reduced {
        progress
    } else {
        phase(progress, 0., fade_end)
    }
}

/// Progress of `progress` between `start` and `end`, clamped to `0..=1`.
pub fn phase(progress: f32, start: f32, end: f32) -> f32 {
    ((progress - start) / (end - start)).clamp(0., 1.)
}

/// The blob's top coordinate as its seed tucks behind a control edge and
/// then opens.
pub fn seed_top(anchor: f32, seed: f32, at_surface_edge: bool, progress: f32) -> f32 {
    let depth = if at_surface_edge { seed } else { seed / 2. };
    lerp(
        anchor - depth,
        anchor + 14.,
        smooth(phase(progress, 0., 0.22)),
    )
}

pub fn lerp(from: f32, to: f32, u: f32) -> f32 {
    from + (to - from) * u
}

pub fn smooth(u: f32) -> f32 {
    u * u * (3. - 2. * u)
}

/// Read the state-dependent fill, border and ink of a control for hosts that
/// build a card from `PanelRequest`.
pub fn panel_tint(tokens: &Tokens) -> gpui::Rgba {
    let (fill, _, _) =
        materials::resolve_style(ControlState::Focused, MaterialType::Utility, tokens);
    fill
}

/// The token nub for a card, for hosts that build their own `Card`.
pub fn nub_for(tokens: &Tokens) -> Nub {
    tokens.meniscus().frost.nub
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::Tokens;

    fn room() -> Edges<Pixels> {
        shadow_room(&Tokens::default())
    }

    #[test]
    fn test_ui_panel_placement_bar_keeps_button_anchor_at_edge() -> Result<()> {
        let output = size(px(1536.), px(864.));
        for x in [px(44.), px(630.), px(1400.)] {
            let button = Bounds::new(point(x, px(4.)), size(px(32.), px(28.)));
            let popover = PopoverPlacement::new(button, output, size(px(520.), px(440.)), room());
            assert_eq!(
                point(popover.card.left(), popover.surface.top()) + popover.origin,
                button.bottom_center()
            );
            assert_eq!(popover.card.top(), px(48.));
            assert!(popover.card.left() >= px(12.));
            assert!(popover.card.right() <= output.width - px(12.));
        }
        Ok(())
    }

    #[test]
    fn test_ui_panel_placement_dock_opens_above_button() -> Result<()> {
        let output = size(px(1536.), px(864.));
        let button = Bounds::new(point(px(780.), px(800.)), size(px(44.), px(44.)));
        let popover = PopoverPlacement::new(button, output, size(px(520.), px(440.)), room());
        assert!(popover.opens_up);
        assert_eq!(popover.card.bottom() + popover.top_inset, button.top());
        assert_eq!(popover.card.left() + popover.origin.x, button.center().x);
        Ok(())
    }

    #[test]
    fn test_ui_panel_placement_surface_stops_at_output_edge() -> Result<()> {
        let output = size(px(1536.), px(864.));
        let card = Bounds::new(point(px(1004.), px(394.)), size(px(520.), px(440.)));
        let placement = PopoverPlacement::unanchored(card, output, room());
        assert_eq!(placement.surface.right(), output.width);
        assert_eq!(placement.surface.bottom(), output.height);
        assert_eq!(placement.surface.left(), card.left() - px(32.));
        assert_eq!(placement.surface.top(), card.top() - px(20.));
        Ok(())
    }

    #[test]
    fn test_ui_panel_resolve_regions_include_nub_and_input_only_card() -> Result<()> {
        let tokens = Tokens::default();
        let output = size(px(1536.), px(864.));
        let button = Bounds::new(point(px(630.), px(4.)), size(px(32.), px(28.)));
        let placement = PopoverPlacement::new(button, output, size(px(520.), px(440.)), room());
        let request = PanelRequest::from_placement(&placement, button, output, 1.0, false);
        let visuals = resolve_panel(&request, &tokens);
        assert_eq!(visuals.regions.input, placement.card);
        assert_eq!(visuals.regions.surface, placement.surface);
        assert!(visuals.regions.blur.top() < placement.card.top());
        assert!(visuals.shape.nub_tip().is_some());
        let nub = visuals.shape.pointer.ok_or("Should have a nub")?;
        assert_eq!((nub.width, nub.height, nub.below), (22., 9., false));
        // Output-space nub outline reaches above the card.
        assert!(
            visuals
                .regions
                .nub_outline
                .iter()
                .any(|[_, y]| *y < f32::from(placement.card.top()))
        );
        Ok(())
    }

    #[test]
    fn test_ui_panel_clip_under_cuts_outline_at_edge() -> Result<()> {
        let square = vec![
            point(px(10.), px(10.)),
            point(px(30.), px(10.)),
            point(px(30.), px(30.)),
            point(px(10.), px(30.)),
        ];
        let clipped = clip_under(square.clone(), px(20.));
        assert_eq!(
            clipped,
            vec![
                point(px(10.), px(20.)),
                point(px(10.), px(10.)),
                point(px(30.), px(10.)),
                point(px(30.), px(20.)),
            ]
        );
        assert_eq!(clip_under(square.clone(), px(40.)), square);
        assert_eq!(clip_under(square, px(5.)), Vec::new());
        Ok(())
    }

    #[test]
    fn test_ui_panel_neck_center_and_seed_top() -> Result<()> {
        assert_eq!(neck_center(704., 677.5, 23.999_94, 12.), 689.5);
        let seed = Tokens::default().motion.popover.seed;
        assert_eq!(seed_top(0., seed, true, 0.) + seed, 0.);
        assert!(seed_top(0., seed, true, 0.07) + seed > 0.);
        assert_eq!(seed_top(0., seed, true, 0.22), 14.);
        assert_eq!(seed_top(32., seed, false, 0.) + seed / 2., 32.);
        Ok(())
    }

    #[test]
    fn test_ui_panel_page_opacity_and_blob_outline() -> Result<()> {
        let fade_end = Tokens::default().motion.popover.page_fade_end;
        assert_eq!(page_opacity(0.5, fade_end, true), 0.5);
        assert!(page_opacity(0.9, fade_end, true) < 1.);
        assert_eq!(page_opacity(fade_end, fade_end, false), 1.);
        let blob = Blob {
            left: 12.,
            top: 20.,
            width: 76.,
            height: 48.,
            radius: 12.,
        };
        let outline = blob.outline(Some((50., 0., 1.)), |x, y| point(px(x), px(y)));
        assert!(outline.iter().any(|p| p.x > px(50.) && p.y < px(20.)));
        Ok(())
    }

    #[test]
    fn test_ui_panel_reduced_motion_skips_emerge_outline() -> Result<()> {
        let tokens = Tokens::default();
        let card = Bounds::new(point(px(100.), px(100.)), size(px(200.), px(120.)));
        let request = PanelRequest::unanchored(card, size(px(800.), px(600.)), 0.4, true);
        let visuals = resolve_panel(&request, &tokens);
        assert_eq!(visuals.progress, 1.0);
        assert!(visuals.emerge_outline.is_none());
        let request = PanelRequest::unanchored(card, size(px(800.), px(600.)), 0.4, false);
        let visuals = resolve_panel(&request, &tokens);
        assert!(visuals.emerge_outline.is_some());
        Ok(())
    }
}
