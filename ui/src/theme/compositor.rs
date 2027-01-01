//! Bridge from Meniscus surface regions to generic GPUI compositor hints.
//!
//! Meniscus owns the semantic mapping from [`SurfaceTag`] to the opaque tag
//! forwarded to the compositor, plus the preference fallback. GPUI only
//! carries geometry, corner radius and the tag string. Calls are no-ops on
//! compositors without the matching protocol extension, so applications keep
//! their static tint and rim rendering.
//!
//! Region hints follow the window's active effect layer: the overlay while a
//! layer split is enabled, otherwise the base surface. Use [`overlay_layer`]
//! to route glass and pebble chrome to the overlay; it paints the same
//! subtree on the base layer when the split is disabled.
//!
//! ## Optical stacking
//!
//! Meniscus records panels, pebbles and wells in paint order, bottom-to-top.
//! Overlapping translucent sea-glass regions are intentional; rcomp's
//! `meniscus_material_manager_v1` implementation must compound blur and
//! absorption bottom-to-top across every overlapping region so stacked glass
//! reads as optically thicker rather than see-through glass-on-glass.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::materials::SurfaceLight;
use super::{Preferences, SurfaceRegion, SurfaceTag, Tokens};
use gpui::{
    AnyElement, AnyWindowHandle, App, Bounds, CompositorLayer, CompositorLayerElement,
    CompositorLayerSplit, CompositorRegion, CompositorTag, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MAX_COMPOSITOR_REGIONS, Pixels, Point, SharedString,
    Size, Subscription, Window, canvas, compositor_layer, prelude::*,
};

/// Hashable identity key for deduplicating pending regions in O(1).
///
/// The key is geometry and semantic tag only, matching the previous
/// behavior: duplicate paint hints for the same surface collapse while
/// distinct regions stay distinct. Clip rectangles are intentionally not
/// part of the key.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct RegionKey {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    radius: u32,
    tag: SurfaceTag,
}

impl RegionKey {
    fn from_region(region: &SurfaceRegion) -> Self {
        Self {
            x: region.x.to_bits(),
            y: region.y.to_bits(),
            width: region.width.to_bits(),
            height: region.height.to_bits(),
            radius: region.radius.to_bits(),
            tag: region.tag,
        }
    }
}

/// A region recorded during paint, paired with the element id that was active
/// when it was recorded.
///
/// The id is captured during paint because GPUI's element id stack is only
/// valid while element drawing runs; the flush replays it instead of deriving
/// it from the slot, so the compositor region id follows the widget across
/// geometry changes. A `None` id (no identified ancestor) falls back to the
/// region's paint slot at flush.
#[derive(Clone)]
struct PendingRegion {
    region: SurfaceRegion,
    element_id: Option<ElementId>,
}

/// Regions recorded while components paint, flushed once after the frame.
///
/// Regions stay as [`SurfaceRegion`] until the flush so the element id captured
/// during paint can be replayed and preferences resolved once. Converting
/// earlier would require a geometry-derived id.
#[derive(Default)]
struct PendingRegions {
    scheduled: bool,
    regions: Vec<PendingRegion>,
    seen: HashSet<RegionKey>,
}

impl PendingRegions {
    fn push_unique(&mut self, region: SurfaceRegion, element_id: Option<ElementId>) -> bool {
        if self.regions.len() >= MAX_COMPOSITOR_REGIONS {
            return false;
        }
        if !self.seen.insert(RegionKey::from_region(&region)) {
            return false;
        }
        self.regions.push(PendingRegion { region, element_id });
        true
    }
}

thread_local! {
    static FRAME_REGIONS: RefCell<HashMap<AnyWindowHandle, PendingRegions>> =
        RefCell::new(HashMap::new());
}

/// Drop any pending frame-region entries for a closed window immediately.
pub fn clear_window_regions(window: AnyWindowHandle) {
    FRAME_REGIONS.with(|cell| {
        cell.borrow_mut().remove(&window);
    });
}

fn record_compositor_region(
    window: &Window,
    region: Option<SurfaceRegion>,
    element_id: Option<ElementId>,
) {
    let key = window.window_handle();
    let schedule = FRAME_REGIONS.with(|cell| {
        let mut map = cell.borrow_mut();
        let pending = map.entry(key).or_default();
        if let Some(region) = region {
            pending.push_unique(region, element_id);
        }
        let schedule = !pending.scheduled;
        pending.scheduled = true;
        schedule
    });
    if schedule {
        window.on_next_frame(move |window, _| {
            let regions = FRAME_REGIONS.with(|cell| {
                cell.borrow_mut()
                    .remove(&key)
                    .map_or_else(Vec::new, |pending| {
                        // Replay the id captured during paint so the compositor's
                        // per-region state follows the widget across geometry
                        // changes. Regions recorded outside an identified
                        // element fall back to their paint slot.
                        resolve_element_ids(pending.regions)
                            .into_iter()
                            .map(|(region, element_id)| {
                                convert_clipped(
                                    region,
                                    compositor_tag(region.tag),
                                    region.clip_rect,
                                    surface_size(window),
                                    element_id,
                                )
                            })
                            .collect()
                    })
            });
            window.set_compositor_regions(&regions);
        });
    }
}

/// Resolves each pending region to the element id forwarded to the compositor.
///
/// The id captured during paint is the widget's identity, stable across
/// geometry changes. A region recorded without an identified ancestor falls
/// back to its paint slot. A component must not paint two regions under one
/// id: the duplicate check below fails such a component in debug builds and
/// tests, and only falls back to a deterministic child id in release so a
/// release build never emits a colliding id. Multi-region components should
/// pass distinct ids via [`record_region_with_id`].
fn resolve_element_ids(regions: Vec<PendingRegion>) -> Vec<(SurfaceRegion, ElementId)> {
    let mut assigned: Vec<(ElementId, usize)> = Vec::new();
    regions
        .into_iter()
        .enumerate()
        .map(|(index, pending)| {
            let base = pending
                .element_id
                .unwrap_or_else(|| region_element_id(index));
            match assigned.iter().find(|(id, _)| id == &base) {
                None => {
                    assigned.push((base.clone(), 0));
                    (pending.region, base)
                }
                Some((_, count)) => {
                    // Two regions share one element id. A component painted
                    // several regions but did not give each a distinct stable
                    // id; that is a bug in the component. Fail in debug builds
                    // and tests so it is caught, and fall back to a
                    // deterministic child id in release so release never
                    // emits a colliding id.
                    debug_assert!(
                        false,
                        "two compositor regions share element id {base:?}; \
                         a component painting multiple regions must give each \
                         a distinct stable id via record_region_with_id"
                    );
                    let child = ElementId::NamedChild(
                        Arc::new(base.clone()),
                        SharedString::from(format!("region-{count}")),
                    );
                    if let Some((_, slot)) = assigned.iter_mut().find(|(id, _)| id == &base) {
                        *slot += 1;
                    }
                    (pending.region, child)
                }
            }
        })
        .collect()
}

/// Record a component surface hint while it paints, using the identified
/// ancestor's element id.
///
/// Components call this through [`record_bounds`] or [`surface_hint`]. The
/// collector deduplicates in paint order, applies preference and capability
/// fallback, and submits one region list to the window's active effect layer
/// after the frame. Repeated identical regions are ignored; overlapping
/// distinct regions stay in bottom-to-top paint order so the compositor can
/// compound their blur and absorption.
///
/// When the region is recorded inside a [`clip_region`] scope (a clipping or
/// scrolling panel), the region carries the intersected clip so the compositor
/// never paints its backdrop or rim outside the panel.
///
/// The region inherits the nearest identified ancestor's element id. A
/// component that paints more than one region must use
/// [`record_region_with_id`] instead so each region gets a distinct stable id;
/// sharing one id fails the flush in debug builds and tests.
pub fn record_region(window: &Window, region: SurfaceRegion, preferences: Preferences) {
    // Capture the active element id while painting so the flush can reuse the
    // widget's identity instead of a paint slot. Outside element drawing (for
    // example a direct programmatic record) this is `None` and the region
    // falls back to its slot at flush.
    let element_id = window.current_element_id();
    record_region_inner(window, region, element_id, preferences);
}

/// Record a region with an explicit element id, for components that paint more
/// than one region and must give each a distinct stable identity.
///
/// Passing distinct ids here is what keeps a multi-region component from
/// colliding in the compositor. The flush fails any duplicate id in debug
/// builds and tests, so every multi-region painter must supply distinct ids
/// rather than relying on one inherited id.
pub fn record_region_with_id(
    window: &Window,
    region: SurfaceRegion,
    element_id: ElementId,
    preferences: Preferences,
) {
    record_region_inner(window, region, Some(element_id), preferences);
}

fn record_region_inner(
    window: &Window,
    region: SurfaceRegion,
    element_id: Option<ElementId>,
    preferences: Preferences,
) {
    let effective = region.tag.effective(preferences);
    let clipped = if effective.wants_blur() {
        let surface = surface_size(window);
        let clip_rect = combined_clip(region.clip_rect, current_clip());
        region.clipped(surface).map(|clipped| {
            // Store the effective tag so the flush forwards the resolved role,
            // not the raw semantic tag.
            let clipped = SurfaceRegion {
                tag: effective,
                ..clipped
            };
            match clip_rect {
                Some(clip) => clipped.with_clip_rect(clip),
                None => clipped,
            }
        })
    } else {
        // Still schedule a flush so a frame that records only a fallback
        // region clears stale hints from the previous frame.
        None
    };
    record_compositor_region(window, clipped, element_id);
}

/// Record a surface region from window-local paint bounds.
pub fn record_bounds(
    window: &Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    tag: SurfaceTag,
    preferences: Preferences,
) {
    record_region(window, region_from_bounds(bounds, radius, tag), preferences);
}

/// A transparent paint helper that records its own painted bounds as a
/// Meniscus surface region. Components include it automatically; custom
/// Meniscus-like chrome can add it to its own subtree.
pub fn surface_hint(
    radius: f32,
    tag: SurfaceTag,
    preferences: Preferences,
) -> impl IntoElement + use<> {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            record_bounds(window, bounds, radius, tag, preferences);
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

thread_local! {
    /// Clip rectangles pushed by [`clip_region`] scopes, innermost last.
    static CLIP_STACK: RefCell<Vec<[f32; 4]>> = const { RefCell::new(Vec::new()) };
}

/// Intersects two `[x, y, width, height]` rectangles, or returns `None` when
/// they are disjoint.
fn intersect_clip_rects(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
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

/// Combines a region's own clip with the enclosing clip stack.
fn combined_clip(region_clip: Option<[f32; 4]>, stack_clip: Option<[f32; 4]>) -> Option<[f32; 4]> {
    match (region_clip, stack_clip) {
        (Some(region), Some(stack)) => intersect_clip_rects(region, stack),
        (Some(region), None) => Some(region),
        (None, Some(stack)) => Some(stack),
        (None, None) => None,
    }
}

/// The intersection of every clip on the stack, or `None` when unclipped.
fn current_clip() -> Option<[f32; 4]> {
    CLIP_STACK.with(|cell| {
        let mut result: Option<[f32; 4]> = None;
        for &clip in cell.borrow().iter() {
            result = Some(match result {
                None => clip,
                Some(previous) => intersect_clip_rects(previous, clip)?,
            });
        }
        result
    })
}

/// A paint guard that pops the innermost clip when dropped.
///
/// Dropped at the end of [`ClipRegionElement::paint`], including while
/// unwinding, so the clip stack stays balanced even if a child panics.
struct ClipPopGuard;

impl Drop for ClipPopGuard {
    fn drop(&mut self) {
        CLIP_STACK.with(|cell| {
            cell.borrow_mut().pop();
        });
    }
}

/// Wraps a subtree so compositor regions recorded inside it are clipped to the
/// wrapper's bounds.
///
/// Clipping and scrolling panels wrap their content with [`clip_region`] so
/// child pebble and panel regions carry the panel's visible bounds instead of
/// emitting blur or rim past the panel edge while scrolling. Consumers building
/// their own scroll containers can wrap them too. Layout, hit testing and input
/// are unchanged; only the recorded `clip_rect` differs.
pub fn clip_region(child: impl IntoElement) -> ClipRegionElement {
    ClipRegionElement {
        child: child.into_any_element(),
    }
}

/// Element wrapper created by [`clip_region`].
pub struct ClipRegionElement {
    child: AnyElement,
}

impl Element for ClipRegionElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // The child shares this element's LayoutId, so prepaint uses the
        // child's layout bounds directly; descendants register their own focus
        // during this recursive prepaint.
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        CLIP_STACK.with(|cell| {
            cell.borrow_mut().push([
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            ]);
        });
        let _pop = ClipPopGuard;
        self.child.paint(window, cx);
    }
}

/// Configure Meniscus compositor integration for a window.
///
/// The host still owns the window and any layer lifecycle. Meniscus disables
/// the overlay split when blur is unavailable or forced opaque, applies the
/// matching window background appearance, and component paint hints flush
/// automatically to the active effect layer.
///
/// ## Top-level window recipe
///
/// - Pass `overlay_split: true` for windows with translucent sea-glass chrome,
///   rounded corners, and compositor blur/refraction.
/// - Pass `overlay_split: false` only for strictly opaque windows (or when you
///   explicitly opt out of the overlay layer split).
/// - Wrap the window root with [`crate::panel::window_shell`] (or apply
///   `.rounded(px(tokens.radii.container)).overflow_hidden()` plus a root
///   [`surface_hint`] for `SurfaceTag::Glass`) and avoid wrapping `frost_panel`
///   in a square backing `div().bg(...)`.
pub fn configure_window(window: &mut Window, tokens: &Tokens, overlay_split: bool) {
    let enabled = overlay_split && tokens.blur_available();
    set_overlay_split(window, enabled);
    window.set_background_appearance(crate::theme::materials::glass_window_background(tokens));
}

/// Maximum number of regions forwarded for one window surface.
///
/// Mirrors GPUI's limit so callers can budget a scene before submitting it.
pub const MAX_REGIONS: usize = MAX_COMPOSITOR_REGIONS;

/// Maps a Meniscus material role to the opaque tag GPUI forwards.
pub fn compositor_tag(tag: SurfaceTag) -> CompositorTag {
    CompositorTag::new(tag.as_str())
}

/// Converts one logical-pixel region into a clipped GPUI compositor region.
///
/// The surface size is in logical pixels. Invalid, empty and fully clipped
/// regions return `None`. The radius is clamped to half the shorter clipped
/// side. Preferences are not applied here; use [`regions`] for a
/// preference-resolved list. A valid `clip_rect` is forwarded through the
/// version 6 constructor; see `convert_clipped` for validation.
///
/// Pass a stable element id: the compositor derives the protocol region id
/// from it, so it must stay constant across geometry changes. A geometry
/// hash would recreate the region state on every layout change.
pub fn region(
    region: SurfaceRegion,
    surface: [f32; 2],
    element_id: impl Into<ElementId>,
) -> Option<CompositorRegion> {
    let clip_rect = region.clip_rect;
    let clipped = region.clipped(surface)?;
    Some(convert_clipped(
        clipped,
        compositor_tag(clipped.tag),
        clip_rect,
        surface,
        element_id.into(),
    ))
}

/// Fallback identity for a region's slot in the ordered paint list.
///
/// Used when a region was recorded without an identified ancestor (for example
/// a direct programmatic record), so no widget id was captured during paint.
/// The slot is constant across scroll and resize because it does not include
/// geometry, but inserting, removing or reordering a region before it shifts
/// later slots and resets their transient compositor state.
fn region_element_id(index: usize) -> ElementId {
    ElementId::named_usize("meniscus-region", index)
}

/// Builds a compositor region from an already surface-clipped region.
///
/// A present `clip_rect` is validated before forwarding: every value must be
/// finite and both dimensions must be positive. It is then intersected with
/// the surface bounds and with the clipped region bounds. If the intersection
/// is empty or disjoint, the clip rectangle is dropped and the plain
/// constructor is used instead of forwarding an unusable clip.
///
/// A valid clip rectangle is forwarded through `CompositorRegion::new_v6`
/// with `z_order` 0. Paint order (bottom-to-top list order) is preserved by
/// the caller, so `z_order` carries no stacking meaning here.
fn convert_clipped(
    clipped: SurfaceRegion,
    tag: CompositorTag,
    clip_rect: Option<[f32; 4]>,
    surface: [f32; 2],
    element_id: ElementId,
) -> CompositorRegion {
    let Some(clip) = clip_rect.and_then(|clip| validated_clip(clip, clipped, surface)) else {
        return CompositorRegion::new(
            clipped.x,
            clipped.y,
            clipped.width,
            clipped.height,
            clipped.radius,
            tag,
            element_id,
        );
    };
    CompositorRegion::new_v6(
        clipped.x,
        clipped.y,
        clipped.width,
        clipped.height,
        clipped.radius,
        tag,
        Some(clip),
        0,
        element_id,
    )
}

/// Validates and intersects a clip rectangle, or returns `None` to drop it.
fn validated_clip(clip: [f32; 4], clipped: SurfaceRegion, surface: [f32; 2]) -> Option<[f32; 4]> {
    if !clip.iter().all(|value| value.is_finite())
        || clip[2] <= 0.
        || clip[3] <= 0.
        || !surface.iter().all(|side| side.is_finite() && *side > 0.)
    {
        return None;
    }
    let left = clip[0].max(0.).max(clipped.x);
    let top = clip[1].max(0.).max(clipped.y);
    let right = (clip[0] + clip[2])
        .min(surface[0])
        .min(clipped.x + clipped.width);
    let bottom = (clip[1] + clip[3])
        .min(surface[1])
        .min(clipped.y + clipped.height);
    let width = right - left;
    let height = bottom - top;
    if width <= 0. || height <= 0. {
        return None;
    }
    Some([left, top, width, height])
}

/// Converts ordered regions under the given preferences.
///
/// Applies [`SurfaceTag::effective`] so reduced transparency, high contrast
/// and power saver disable blur and refraction. Regions whose effective tag
/// does not request compositor blur are skipped. Bottom-to-top paint order is
/// preserved so overlapping panel, pebble and well regions compound blur and
/// absorption in the compositor. At most [`MAX_REGIONS`] entries are returned.
///
/// This batch path has no window or paint context, so it cannot read an element
/// id and assigns each region its paint slot. Components that record while
/// painting should use [`record_region`] instead, which captures the widget id
/// and keeps the region id stable across geometry changes.
pub fn regions(
    surface_regions: &[SurfaceRegion],
    surface: [f32; 2],
    preferences: Preferences,
) -> Vec<CompositorRegion> {
    surface_regions
        .iter()
        .enumerate()
        .filter_map(|(index, region)| {
            let effective = region.tag.effective(preferences);
            if !effective.wants_blur() {
                return None;
            }
            let clip_rect = region.clip_rect;
            let clipped = region.clipped(surface)?;
            Some(convert_clipped(
                clipped,
                compositor_tag(effective),
                clip_rect,
                surface,
                region_element_id(index),
            ))
        })
        .take(MAX_REGIONS)
        .collect()
}

/// Builds a rounded logical-pixel region from window-local bounds.
pub fn region_from_bounds(bounds: Bounds<Pixels>, radius: f32, tag: SurfaceTag) -> SurfaceRegion {
    SurfaceRegion::new(
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
        radius,
        tag,
    )
}

/// Builds a pill region from window-local pebble bounds.
pub fn pebble_region(bounds: Bounds<Pixels>, tag: SurfaceTag) -> SurfaceRegion {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    SurfaceRegion::pebble(
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        width,
        height,
        tag,
    )
}

/// The window's logical surface size in pixels.
pub fn surface_size(window: &Window) -> [f32; 2] {
    let size: Size<Pixels> = window.viewport_size();
    [f32::from(size.width), f32::from(size.height)]
}

/// Applies the ordered region list to the window's active effect layer.
///
/// GPUI normalizes the list and ignores repeated identical lists, so calling
/// this whenever layout, tags or preferences change is idempotent. An empty
/// list, or a list whose regions all fall back under preferences, clears
/// existing hints.
pub fn apply_regions(
    window: &mut Window,
    surface_regions: &[SurfaceRegion],
    preferences: Preferences,
) {
    let converted = regions(surface_regions, surface_size(window), preferences);
    window.set_compositor_regions(&converted);
}

/// Clears all compositor region hints on the window's active effect layer.
pub fn clear_regions(window: &mut Window) {
    window.set_compositor_regions(&[]);
}

/// The layer app chrome should paint on for the window's current split.
pub fn effect_layer(window: &Window) -> CompositorLayer {
    if window.compositor_layer_split().enabled {
        CompositorLayer::Overlay
    } else {
        CompositorLayer::Base
    }
}

/// Replaces the optional base/overlay compositor layer split configuration.
///
/// Platform calls are no-ops without compositor support. Enable the split
/// only when the window owns overlay chrome; keep it disabled otherwise.
pub fn set_layer_split(window: &mut Window, split: CompositorLayerSplit) {
    window.set_compositor_layer_split(split);
}

/// Enables the input-transparent overlay split, or disables it.
pub fn set_overlay_split(window: &mut Window, enabled: bool) {
    set_layer_split(
        window,
        if enabled {
            CompositorLayerSplit::OVERLAY
        } else {
            CompositorLayerSplit::default()
        },
    );
}

/// Wraps glass and pebble chrome so it paints in the overlay layer when the
/// split is enabled.
///
/// When the split is disabled the same subtree paints in the base layer, so
/// ordinary apps and compositors without overlay support keep the full UI.
/// Layout, hit testing and input stay in the normal window tree.
pub fn overlay_layer(window: &Window, child: impl IntoElement) -> CompositorLayerElement {
    let layer = if window.compositor_layer_split().enabled {
        CompositorLayer::Overlay
    } else {
        CompositorLayer::Base
    };
    compositor_layer(layer, child)
}

/// Wraps ordinary content explicitly in the base compositor layer.
pub fn base_layer(child: impl IntoElement) -> CompositorLayerElement {
    compositor_layer(CompositorLayer::Base, child)
}

/// Wraps chrome so it paints on the window's active effect layer at paint time.
///
/// This is the paint-time counterpart of [`overlay_layer`]: the layer is
/// resolved when the subtree paints, so a split toggled after the element
/// tree is built still routes correctly. With the overlay split enabled the
/// subtree paints on the overlay surface, beneath the compositor's backdrop
/// pass for its `Frost` regions; without it the same subtree paints on the
/// base surface. Use it for pebble faces and frost panel chrome so labels,
/// icons and rims stay sharp while the backdrop blurs what is beneath them.
pub fn chrome_layer(child: impl IntoElement) -> ChromeLayerElement {
    ChromeLayerElement {
        child: child.into_any_element(),
    }
}

/// Element wrapper created by [`chrome_layer`].
pub struct ChromeLayerElement {
    child: AnyElement,
}

impl Element for ChromeLayerElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // The child shares this element's LayoutId, so prepaint uses the
        // child's layout bounds directly.
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let layer = effect_layer(window);
        window.paint_compositor_layer(layer, |window| self.child.paint(window, cx));
    }
}

/// The compositor-owned cursor light in compositor logical coordinates.
///
/// Returns `None` when no compositor supplies a cursor light; static rim and
/// highlight rendering stays valid.
pub fn cursor_light(window: &Window) -> Option<Point<Pixels>> {
    window.cursor_light_position()
}

/// Converts the compositor cursor light into window-local coordinates when
/// the window origin on the compositor output is known.
pub fn cursor_light_in_window(
    window: &Window,
    window_origin: Point<Pixels>,
) -> Option<Point<Pixels>> {
    window
        .cursor_light_position()
        .map(|position| position - window_origin)
}

/// Registers a callback invoked when the compositor cursor light moves or
/// clears.
pub fn observe_cursor_light(
    window: &Window,
    callback: impl FnMut(&mut Window, &mut App) + 'static,
) -> Subscription {
    window.observe_cursor_light(callback)
}

/// Aims a surface rim light from the compositor cursor light.
///
/// Pass the window origin when known to map compositor coordinates to
/// window-local coordinates. Without a position or origin, `SurfaceLight`
/// keeps its static rest highlight.
pub fn follow_cursor_light(
    light: &SurfaceLight,
    card: Bounds<Pixels>,
    window_origin: Option<Point<Pixels>>,
    tokens: &Tokens,
    window: &mut Window,
) {
    let pointer = window_origin.and_then(|origin| {
        window
            .cursor_light_position()
            .map(|position| position - origin)
    });
    light.follow_output(card, pointer, tokens, window);
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use gpui::{Context, Render, TestAppContext, div, point, px, size};

    use super::*;
    use crate::theme::SurfaceOptics;

    fn supported() -> Preferences {
        Preferences {
            compositor_blur: crate::theme::BlurCapability::Supported,
            ..Preferences::default()
        }
    }

    struct EmptyView;

    impl Render for EmptyView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    struct LayerView {
        overlay: bool,
    }

    impl Render for LayerView {
        fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            set_overlay_split(window, self.overlay);
            div()
                .relative()
                .size_full()
                .child(base_layer(div().absolute().size_full().bg(gpui::red())))
                .child(overlay_layer(
                    window,
                    div().absolute().size_full().bg(gpui::blue()),
                ))
        }
    }

    /// A clipping panel at `(0, 0, 16, 16)` recording a surface region, used to
    /// verify [`clip_region`] forwards the panel bounds as the region clip.
    struct ClipPanelView;

    impl Render for ClipPanelView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().relative().size_full().child(clip_region(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(16.))
                    .h(px(16.))
                    .child(surface_hint(4., SurfaceTag::Frost, supported())),
            ))
        }
    }

    #[test]
    fn test_theme_compositor_tags_map_wire_names() -> Result<()> {
        for (tag, wire) in [
            (SurfaceTag::None, "none"),
            (SurfaceTag::Glass, "glass"),
            (SurfaceTag::Frost, "frost"),
            (SurfaceTag::DarkFrost, "dark-frost"),
            (SurfaceTag::Paper, "paper"),
        ] {
            assert_eq!(compositor_tag(tag).as_str(), wire);
        }
        Ok(())
    }

    #[test]
    fn test_theme_compositor_preserves_overlapping_stack_order_bottom_to_top() -> Result<()> {
        let normal = supported();
        let input = [
            SurfaceRegion::new(0., 0., 320., 180., 16., SurfaceTag::Frost),
            SurfaceRegion::new(12., 20., 180., 56., 10., SurfaceTag::Frost),
            SurfaceRegion::pebble(20., 28., 32., 32., SurfaceTag::Frost),
        ];
        let converted = regions(&input, [400., 240.], normal);
        assert_eq!(converted.len(), 3);
        assert_eq!(converted[0].x, 0.);
        assert_eq!(converted[1].x, 12.);
        assert_eq!(converted[2].x, 20.);
        assert_eq!(converted[0].width, 320.);
        assert_eq!(converted[1].width, 180.);
        assert_eq!(converted[2].width, 32.);
        Ok(())
    }

    #[test]
    fn test_theme_compositor_region_converts_clips_and_clamps_radius() -> Result<()> {
        let surface = [64., 40.];
        let id = || ElementId::named_usize("test-region", 7);
        let clipped = region(
            SurfaceRegion::pebble(-4., 6., 80., 30., SurfaceTag::Glass),
            surface,
            id(),
        )
        .ok_or("region should survive clipping")?;
        assert_eq!(
            clipped,
            CompositorRegion::new(0., 6., 64., 30., 15., "glass", id())
        );

        let clamped = region(
            SurfaceRegion::new(0., 0., 20., 10., 99., SurfaceTag::Frost),
            surface,
            id(),
        )
        .ok_or("square should survive clipping")?;
        assert_eq!(clamped.radius, 5.);
        assert_eq!(clamped.tag.as_str(), "frost");

        for invalid in [
            SurfaceRegion::new(0., 0., 0., 10., 0., SurfaceTag::Glass),
            SurfaceRegion::new(f32::NAN, 0., 10., 10., 0., SurfaceTag::Glass),
            SurfaceRegion::new(100., 0., 10., 10., 0., SurfaceTag::Glass),
        ] {
            assert!(region(invalid, surface, id()).is_none());
        }
        Ok(())
    }

    #[test]
    fn test_theme_compositor_regions_preserve_order_skip_invalid_and_bound() -> Result<()> {
        let normal = supported();
        let input = [
            SurfaceRegion::new(10., 10., 20., 20., 99., SurfaceTag::Glass),
            SurfaceRegion::new(-10., 0., 0., 10., 0., SurfaceTag::Frost),
            SurfaceRegion::new(80., 60., 40., 40., 10., SurfaceTag::DarkFrost),
            SurfaceRegion::new(0., 0., 10., 10., 0., SurfaceTag::Paper),
        ];
        assert_eq!(
            regions(&input, [100., 80.], normal),
            vec![
                CompositorRegion::new(
                    10.,
                    10.,
                    20.,
                    20.,
                    10.,
                    "glass",
                    ElementId::named_usize("meniscus-region", 0),
                ),
                CompositorRegion::new(
                    80.,
                    60.,
                    20.,
                    20.,
                    10.,
                    "dark-frost",
                    ElementId::named_usize("meniscus-region", 2),
                ),
            ]
        );

        let many: Vec<_> = (0..MAX_REGIONS + 5)
            .map(|index| SurfaceRegion::new(index as f32, 0., 1., 10., 0., SurfaceTag::Frost))
            .collect();
        let bounded = regions(&many, [1000., 80.], normal);
        assert_eq!(bounded.len(), MAX_REGIONS);
        assert_eq!(bounded[0].x, 0.);
        assert_eq!(bounded[MAX_REGIONS - 1].x, (MAX_REGIONS - 1) as f32);
        Ok(())
    }

    #[test]
    fn test_theme_compositor_regions_batch_assigns_paint_slots() -> Result<()> {
        let normal = supported();
        let first = regions(
            &[
                SurfaceRegion::new(0., 0., 10., 10., 0., SurfaceTag::Glass),
                SurfaceRegion::new(20., 20., 10., 10., 0., SurfaceTag::Glass),
            ],
            [100., 100.],
            normal,
        );
        assert_eq!(
            first[0].element_id,
            ElementId::named_usize("meniscus-region", 0)
        );
        assert_eq!(
            first[1].element_id,
            ElementId::named_usize("meniscus-region", 1)
        );

        // Same widgets moved to new geometry keep their slot ids.
        let moved = regions(
            &[
                SurfaceRegion::new(40., 40., 10., 10., 0., SurfaceTag::Glass),
                SurfaceRegion::new(60., 60., 10., 10., 0., SurfaceTag::Glass),
            ],
            [100., 100.],
            normal,
        );
        assert_eq!(moved[0].element_id, first[0].element_id);
        assert_eq!(moved[1].element_id, first[1].element_id);
        Ok(())
    }

    #[test]
    fn test_theme_compositor_regions_wire_clip_rect_into_new_v6() -> Result<()> {
        let normal = supported();
        let input = [
            SurfaceRegion::new(10., 10., 60., 40., 8., SurfaceTag::Frost)
                .with_clip_rect([2., 2., 20., 20.]),
            SurfaceRegion::new(70., 10., 60., 40., 8., SurfaceTag::Glass),
            SurfaceRegion::pebble(10., 60., 40., 20., SurfaceTag::DarkFrost)
                .with_clip_rect([0., 0., 100., 100.]),
        ];
        let converted = regions(&input, [100., 100.], normal);
        assert_eq!(converted.len(), 3);

        // Clipped regions round-trip their clip rectangle through new_v6.
        assert_eq!(converted[0].clip_rect, Some([10., 10., 12., 12.]));
        assert_eq!(converted[2].clip_rect, Some([10., 60., 40., 20.]));
        // Unclipped regions keep the plain constructor with no clip rect.
        assert_eq!(converted[1].clip_rect, None);
        Ok(())
    }

    #[test]
    fn test_theme_compositor_region_preserves_validated_clip_rect() -> Result<()> {
        let converted = region(
            SurfaceRegion::new(10., 10., 60., 40., 8., SurfaceTag::Frost)
                .with_clip_rect([2., 2., 20., 20.]),
            [100., 100.],
            ElementId::named_usize("test-region", 3),
        )
        .ok_or("clipped region should survive")?;
        assert_eq!(converted.clip_rect, Some([10., 10., 12., 12.]));
        assert_eq!(converted.z_order, 0);
        Ok(())
    }

    #[test]
    fn test_theme_compositor_region_drops_disjoint_clip_rect() -> Result<()> {
        // Clip entirely outside the surface.
        let outside = region(
            SurfaceRegion::new(10., 10., 20., 20., 4., SurfaceTag::Glass)
                .with_clip_rect([200., 200., 10., 10.]),
            [100., 100.],
            ElementId::named_usize("test-region", 3),
        )
        .ok_or("region should survive without its clip")?;
        assert_eq!(outside.clip_rect, None);
        // Clip entirely outside the (in-surface) region.
        let beside = region(
            SurfaceRegion::new(10., 10., 20., 20., 4., SurfaceTag::Glass)
                .with_clip_rect([60., 60., 10., 10.]),
            [100., 100.],
            ElementId::named_usize("test-region", 3),
        )
        .ok_or("region should survive without its clip")?;
        assert_eq!(beside.clip_rect, None);
        Ok(())
    }

    #[test]
    fn test_theme_compositor_region_drops_non_finite_clip_rect() -> Result<()> {
        for clip in [
            [f32::NAN, 0., 10., 10.],
            [0., f32::INFINITY, 10., 10.],
            [0., 0., f32::NAN, 10.],
            [0., 0., 10., f32::NEG_INFINITY],
        ] {
            let converted = region(
                SurfaceRegion::new(10., 10., 20., 20., 4., SurfaceTag::Glass).with_clip_rect(clip),
                [100., 100.],
                ElementId::named_usize("test-region", 3),
            )
            .ok_or("region should survive without its clip")?;
            assert_eq!(converted.clip_rect, None);
        }
        Ok(())
    }

    #[test]
    fn test_theme_compositor_region_drops_non_positive_clip_dims() -> Result<()> {
        for clip in [
            [10., 10., 0., 10.],
            [10., 10., -5., 10.],
            [10., 10., 10., 0.],
            [10., 10., 10., -5.],
        ] {
            let converted = region(
                SurfaceRegion::new(10., 10., 20., 20., 4., SurfaceTag::Glass).with_clip_rect(clip),
                [100., 100.],
                ElementId::named_usize("test-region", 3),
            )
            .ok_or("region should survive without its clip")?;
            assert_eq!(converted.clip_rect, None);
        }
        Ok(())
    }

    #[test]
    fn test_theme_compositor_preferences_disable_hints() -> Result<()> {
        let input = [
            SurfaceRegion::pebble(0., 0., 80., 30., SurfaceTag::Glass),
            SurfaceRegion::pebble(0., 40., 80., 30., SurfaceTag::Frost),
            SurfaceRegion::pebble(0., 80., 80., 30., SurfaceTag::DarkFrost),
        ];
        assert_eq!(regions(&input, [200., 200.], supported()).len(), 3);
        for preferences in [
            Preferences {
                reduced_transparency: true,
                ..supported()
            },
            Preferences {
                high_contrast: true,
                ..supported()
            },
            Preferences {
                power_saver: true,
                ..supported()
            },
            Preferences {
                force_opaque: true,
                ..supported()
            },
            Preferences {
                compositor_blur: crate::theme::BlurCapability::Unsupported,
                ..supported()
            },
            Preferences::default(),
        ] {
            assert!(regions(&input, [200., 200.], preferences).is_empty());
            assert_eq!(SurfaceTag::Glass.optics(preferences), SurfaceOptics::NONE);
        }
        Ok(())
    }

    #[test]
    fn test_theme_compositor_bounds_helpers_preserve_logical_pixels() -> Result<()> {
        let bounds = Bounds::new(point(px(12.), px(18.)), size(px(80.), px(30.)));
        assert_eq!(
            pebble_region(bounds, SurfaceTag::Frost),
            SurfaceRegion::pebble(12., 18., 80., 30., SurfaceTag::Frost)
        );
        assert_eq!(
            region_from_bounds(bounds, 6., SurfaceTag::Glass),
            SurfaceRegion::new(12., 18., 80., 30., 6., SurfaceTag::Glass)
        );
        Ok(())
    }

    #[gpui::test]
    fn test_theme_compositor_apply_clear_and_split_are_idempotent(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let hints = [SurfaceRegion::pebble(10., 10., 80., 30., SurfaceTag::Glass)];

        let result = window.update(cx, |_, window, _| {
            apply_regions(window, &hints, supported());
            let expected = regions(&hints, surface_size(window), supported());
            assert_eq!(expected.len(), 1);
            assert_eq!(window.compositor_regions(), expected.as_slice());

            apply_regions(window, &hints, supported());
            assert_eq!(window.compositor_regions(), expected.as_slice());

            apply_regions(
                window,
                &hints,
                Preferences {
                    high_contrast: true,
                    ..supported()
                },
            );
            assert!(window.compositor_regions().is_empty());

            apply_regions(window, &hints, supported());
            set_overlay_split(window, true);
            assert_eq!(effect_layer(window), CompositorLayer::Overlay);
            assert!(window.compositor_layer_split().enabled);
            apply_regions(window, &hints, supported());
            assert_eq!(window.compositor_regions(), expected.as_slice());

            apply_regions(
                window,
                &hints,
                Preferences {
                    reduced_transparency: true,
                    ..supported()
                },
            );
            assert!(window.compositor_regions().is_empty());
            clear_regions(window);
            assert!(window.compositor_regions().is_empty());

            apply_regions(window, &hints, supported());
            set_overlay_split(window, false);
            assert_eq!(effect_layer(window), CompositorLayer::Base);
            assert!(!window.compositor_layer_split().enabled);
            assert_eq!(window.compositor_regions(), expected.as_slice());
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_cursor_light_is_optional(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let result = window.update(cx, |_, window, _| {
            assert_eq!(cursor_light(window), None);
            assert_eq!(cursor_light_in_window(window, point(px(2.), px(4.))), None);
            let subscription = observe_cursor_light(window, |_, _| {});
            drop(subscription);
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_records_deduped_regions_and_flushes_after_frame(
        cx: &mut TestAppContext,
    ) {
        let window = cx.add_window(|_, _| EmptyView);
        let result = window.update(cx, |_, window, cx| {
            let bounds = Bounds::new(point(px(4.), px(6.)), size(px(80.), px(30.)));
            record_bounds(window, bounds, 15., SurfaceTag::Frost, supported());
            record_bounds(window, bounds, 15., SurfaceTag::Frost, supported());
            record_bounds(
                window,
                Bounds::new(point(px(10.), px(10.)), size(px(40.), px(20.))),
                8.,
                SurfaceTag::Glass,
                supported(),
            );
            assert!(window.compositor_regions().is_empty());
            assert!(window.simulate_next_frame(cx) >= 1);
            assert_eq!(
                window.compositor_regions(),
                &[
                    CompositorRegion::new(
                        4.,
                        6.,
                        80.,
                        30.,
                        15.,
                        "frost",
                        ElementId::named_usize("meniscus-region", 0),
                    ),
                    CompositorRegion::new(
                        10.,
                        10.,
                        40.,
                        20.,
                        8.,
                        "glass",
                        ElementId::named_usize("meniscus-region", 1),
                    ),
                ]
            );

            // A fallback frame clears the previous hints.
            record_bounds(
                window,
                bounds,
                15.,
                SurfaceTag::Frost,
                Preferences::default(),
            );
            assert!(window.simulate_next_frame(cx) >= 1);
            assert!(window.compositor_regions().is_empty());
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    /// A full-window identified panel with one surface hint, used to verify the
    /// region id comes from the identified ancestor instead of the paint slot.
    struct IdentifiedHintView;

    impl Render for IdentifiedHintView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("panel")
                .size_full()
                .child(surface_hint(4., SurfaceTag::Frost, supported()))
        }
    }

    #[gpui::test]
    fn test_theme_compositor_region_id_comes_from_identified_ancestor(cx: &mut TestAppContext) {
        let window = cx.open_window(size(px(200.), px(200.)), |_, _| IdentifiedHintView);
        let result = window.update(cx, |_, window, cx| {
            assert!(window.simulate_next_frame(cx) >= 1);
            let regions = window.compositor_regions();
            assert_eq!(regions.len(), 1, "expected exactly one recorded region");
            // The canvas declares no id, so the region inherits the panel's id
            // instead of falling back to paint slot 0.
            assert_eq!(regions[0].element_id, ElementId::from("panel"));
            assert_eq!(regions[0].tag.as_str(), "frost");
            assert_eq!(regions[0].width, 200.);
            assert_eq!(regions[0].height, 200.);
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    /// Builds a pending region for the id resolver.
    fn pending_region(region: SurfaceRegion, element_id: Option<ElementId>) -> PendingRegion {
        PendingRegion { region, element_id }
    }

    #[test]
    fn test_theme_compositor_resolve_element_ids_keeps_distinct_ids() {
        let base = ElementId::from("folder");
        let sheet = ElementId::NamedChild(
            std::sync::Arc::new(base.clone()),
            SharedString::from("sheet"),
        );
        let ear = ElementId::NamedChild(std::sync::Arc::new(base), SharedString::from("ear"));
        let resolved = resolve_element_ids(vec![
            pending_region(
                SurfaceRegion::new(0., 0., 10., 10., 0., SurfaceTag::Frost),
                Some(sheet.clone()),
            ),
            pending_region(
                SurfaceRegion::new(20., 20., 10., 10., 0., SurfaceTag::Frost),
                Some(ear.clone()),
            ),
        ]);
        assert_eq!(resolved[0].1, sheet);
        assert_eq!(resolved[1].1, ear);
        assert_ne!(resolved[0].1, resolved[1].1);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "share element id")]
    fn test_theme_compositor_resolve_element_ids_duplicate_panics() {
        let id = ElementId::from("folder");
        // Two regions sharing one id is a component bug; the flush must fail
        // in debug builds and tests rather than silently disambiguate.
        let _ = resolve_element_ids(vec![
            pending_region(
                SurfaceRegion::new(0., 0., 10., 10., 0., SurfaceTag::Frost),
                Some(id.clone()),
            ),
            pending_region(
                SurfaceRegion::new(20., 20., 10., 10., 0., SurfaceTag::Frost),
                Some(id),
            ),
        ]);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn test_theme_compositor_resolve_element_ids_duplicate_falls_back_in_release() {
        let id = ElementId::from("folder");
        let resolved = resolve_element_ids(vec![
            pending_region(
                SurfaceRegion::new(0., 0., 10., 10., 0., SurfaceTag::Frost),
                Some(id.clone()),
            ),
            pending_region(
                SurfaceRegion::new(20., 20., 10., 10., 0., SurfaceTag::Frost),
                Some(id),
            ),
        ]);
        // Release keeps a deterministic child id so it never emits a collision.
        assert_ne!(resolved[0].1, resolved[1].1);
        assert!(matches!(resolved[1].1, ElementId::NamedChild(_, _)));
    }

    #[gpui::test]
    fn test_theme_compositor_record_region_with_id_uses_explicit_ids(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let result = window.update(cx, |_, window, cx| {
            // The FolderTabsElement pattern: two regions, each with its own
            // stable id under the widget id. Both must survive the flush.
            let base = ElementId::from("folder");
            let sheet = ElementId::NamedChild(
                std::sync::Arc::new(base.clone()),
                SharedString::from("sheet"),
            );
            let ear = ElementId::NamedChild(std::sync::Arc::new(base), SharedString::from("ear"));
            record_region_with_id(
                window,
                SurfaceRegion::new(0., 0., 100., 100., 4., SurfaceTag::Frost),
                sheet,
                supported(),
            );
            record_region_with_id(
                window,
                SurfaceRegion::new(100., 100., 40., 40., 4., SurfaceTag::Frost),
                ear,
                supported(),
            );
            assert!(window.simulate_next_frame(cx) >= 1);
            let regions = window.compositor_regions();
            assert_eq!(regions.len(), 2, "expected both explicit regions");
            let expected_sheet = ElementId::NamedChild(
                std::sync::Arc::new(ElementId::from("folder")),
                SharedString::from("sheet"),
            );
            let expected_ear = ElementId::NamedChild(
                std::sync::Arc::new(ElementId::from("folder")),
                SharedString::from("ear"),
            );
            assert_eq!(regions[0].element_id, expected_sheet);
            assert_eq!(regions[1].element_id, expected_ear);
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_configure_window_disables_split_without_blur(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let result = window.update(cx, |_, window, _| {
            let unknown = Tokens::default();
            configure_window(window, &unknown, true);
            assert!(!window.compositor_layer_split().enabled);

            let supported_tokens = Tokens::new(crate::theme::Meniscus::default(), supported());
            configure_window(window, &supported_tokens, true);
            assert!(window.compositor_layer_split().enabled);
            configure_window(window, &supported_tokens, false);
            assert!(!window.compositor_layer_split().enabled);
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_overlay_layer_falls_back_without_split(cx: &mut TestAppContext) {
        let unsplit = cx.add_window(|_, _| LayerView { overlay: false });
        let result = unsplit.update(cx, |_, window, _| {
            assert_eq!(window.painted_quads().len(), 2);
            assert!(window.painted_overlay_quads().is_empty());
        });
        assert!(result.is_ok(), "window update should succeed");

        let split = cx.add_window(|_, _| LayerView { overlay: true });
        let result = split.update(cx, |_, window, _| {
            assert_eq!(window.painted_quads().len(), 1);
            assert_eq!(window.painted_overlay_quads().len(), 1);
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_chrome_layer_uses_active_effect_layer(cx: &mut TestAppContext) {
        struct ChromeLayerView {
            split: bool,
        }

        impl Render for ChromeLayerView {
            fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
                set_overlay_split(window, self.split);
                div()
                    .relative()
                    .size_full()
                    .child(chrome_layer(div().absolute().size_full().bg(gpui::red())))
            }
        }

        let unsplit = cx.add_window(|_, _| ChromeLayerView { split: false });
        let result = unsplit.update(cx, |_, window, _| {
            assert_eq!(window.painted_quads().len(), 1);
            assert!(window.painted_overlay_quads().is_empty());
        });
        assert!(result.is_ok(), "window update should succeed");

        let split_build = cx.add_window(|_, _| ChromeLayerView { split: true });
        let result = split_build.update(cx, |_, window, _| {
            assert!(window.painted_quads().is_empty());
            assert_eq!(window.painted_overlay_quads().len(), 1);
        });
        assert!(result.is_ok(), "window update should succeed");

        // Enable the split from a parent's paint, after the chrome element was
        // built: paint-time routing must still send it to the overlay.
        struct EnableSplitOnPaint {
            child: AnyElement,
        }

        impl Element for EnableSplitOnPaint {
            type RequestLayoutState = ();
            type PrepaintState = ();

            fn id(&self) -> Option<ElementId> {
                None
            }

            fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
                None
            }

            fn request_layout(
                &mut self,
                _: Option<&GlobalElementId>,
                _: Option<&InspectorElementId>,
                window: &mut Window,
                cx: &mut App,
            ) -> (LayoutId, ()) {
                (self.child.request_layout(window, cx), ())
            }

            fn prepaint(
                &mut self,
                _: Option<&GlobalElementId>,
                _: Option<&InspectorElementId>,
                _: Bounds<Pixels>,
                _: &mut (),
                window: &mut Window,
                cx: &mut App,
            ) {
                self.child.prepaint(window, cx);
            }

            fn paint(
                &mut self,
                _: Option<&GlobalElementId>,
                _: Option<&InspectorElementId>,
                _: Bounds<Pixels>,
                _: &mut (),
                _: &mut (),
                window: &mut Window,
                cx: &mut App,
            ) {
                set_overlay_split(window, true);
                self.child.paint(window, cx);
            }
        }

        struct LateSplitView;

        impl Render for LateSplitView {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                div().relative().size_full().child(EnableSplitOnPaint {
                    child: chrome_layer(div().absolute().size_full().bg(gpui::red()))
                        .into_any_element(),
                })
            }
        }

        let split_late = cx.add_window(|_, _| LateSplitView);
        let result = split_late.update(cx, |_, window, _| {
            assert!(window.painted_quads().is_empty());
            assert_eq!(window.painted_overlay_quads().len(), 1);
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[test]
    fn test_theme_compositor_clip_stack_intersects_and_combines() -> Result<()> {
        // Overlapping and disjoint rectangle intersection.
        assert_eq!(
            intersect_clip_rects([0., 0., 100., 100.], [10., 10., 20., 20.]),
            Some([10., 10., 20., 20.])
        );
        assert_eq!(
            intersect_clip_rects([0., 0., 10., 10.], [50., 50., 10., 10.]),
            None
        );
        // Touching edges enclose zero area, so they are disjoint.
        assert_eq!(
            intersect_clip_rects([0., 0., 10., 10.], [10., 0., 10., 10.]),
            None
        );

        // combined_clip passes through whichever side is present and intersects
        // when both are.
        assert_eq!(combined_clip(None, None), None);
        assert_eq!(
            combined_clip(Some([1., 2., 3., 4.]), None),
            Some([1., 2., 3., 4.])
        );
        assert_eq!(
            combined_clip(None, Some([1., 2., 3., 4.])),
            Some([1., 2., 3., 4.])
        );
        assert_eq!(
            combined_clip(Some([0., 0., 100., 100.]), Some([10., 10., 20., 20.]),),
            Some([10., 10., 20., 20.])
        );

        // current_clip intersects the whole stack; an empty stack is unclipped.
        CLIP_STACK.with(|cell| cell.borrow_mut().clear());
        assert_eq!(current_clip(), None);
        CLIP_STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            stack.push([0., 0., 100., 100.]);
            stack.push([10., 10., 30., 30.]);
        });
        assert_eq!(current_clip(), Some([10., 10., 30., 30.]));
        CLIP_STACK.with(|cell| cell.borrow_mut().clear());
        Ok(())
    }

    #[test]
    fn test_theme_compositor_convert_clipped_intersects_region_and_clip() {
        let clipped = SurfaceRegion::new(10., 10., 20., 20., 8., SurfaceTag::Frost);
        let converted = convert_clipped(
            clipped,
            compositor_tag(SurfaceTag::Frost),
            Some([10., 10., 10., 10.]),
            [200., 200.],
            ElementId::named_usize("test-region", 4),
        );
        // The region keeps its full bounds; the clip carries the intersection
        // with the enclosing clip_region panel.
        assert_eq!(converted.x, 10.);
        assert_eq!(converted.y, 10.);
        assert_eq!(converted.width, 20.);
        assert_eq!(converted.height, 20.);
        assert_eq!(converted.clip_rect, Some([10., 10., 10., 10.]));

        // A clip disjoint from the region is dropped rather than forwarded.
        let dropped = convert_clipped(
            SurfaceRegion::new(10., 10., 20., 20., 8., SurfaceTag::Frost),
            compositor_tag(SurfaceTag::Frost),
            Some([100., 100., 10., 10.]),
            [200., 200.],
            ElementId::named_usize("test-region", 4),
        );
        assert_eq!(dropped.clip_rect, None);
    }

    #[gpui::test]
    fn test_theme_compositor_record_region_uses_effective_tag(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let result = window.update(cx, |_, window, cx| {
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(40.), px(20.)));
            record_bounds(
                window,
                bounds,
                8.,
                SurfaceTag::Frost,
                Preferences {
                    high_contrast: true,
                    ..supported()
                },
            );
            assert!(window.simulate_next_frame(cx) >= 1);
            assert!(
                window.compositor_regions().is_empty(),
                "an opaque fallback must not forward a blur region"
            );
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_record_region_applies_enclosing_clip(cx: &mut TestAppContext) {
        let window = cx.open_window(size(px(200.), px(200.)), |_, _| EmptyView);
        let result = window.update(cx, |_, window, cx| {
            // Simulate recording inside a clip_region panel of (0, 0, 20, 20).
            CLIP_STACK.with(|cell| cell.borrow_mut().push([0., 0., 20., 20.]));
            let bounds = Bounds::new(point(px(10.), px(10.)), size(px(20.), px(20.)));
            record_bounds(window, bounds, 8., SurfaceTag::Frost, supported());
            CLIP_STACK.with(|cell| cell.borrow_mut().pop());
            assert!(window.simulate_next_frame(cx) >= 1);
            let regions = window.compositor_regions();
            assert_eq!(regions.len(), 1, "expected exactly one recorded region");
            // GPUI normalizes region lists by intersecting each region's geometry
            // with its clip_rect, so the forwarded region is the visible
            // intersection. The region keeps no part past the clip edge.
            assert_eq!(regions[0].x, 10.);
            assert_eq!(regions[0].y, 10.);
            assert_eq!(regions[0].width, 10.);
            assert_eq!(regions[0].height, 10.);
            assert_eq!(regions[0].clip_rect, Some([10., 10., 10., 10.]));
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_theme_compositor_clip_region_clips_child_regions(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| ClipPanelView);
        let result = window.update(cx, |_, window, cx| {
            assert!(window.simulate_next_frame(cx) >= 1);
            let regions = window.compositor_regions();
            assert_eq!(regions.len(), 1, "expected exactly one recorded region");
            // Without the fix the region carries no clip. With clip_region the
            // panel's visible bounds (0, 0, 16, 16) are forwarded as the clip.
            assert_eq!(regions[0].x, 0.);
            assert_eq!(regions[0].y, 0.);
            assert_eq!(regions[0].width, 16.);
            assert_eq!(regions[0].height, 16.);
            assert_eq!(regions[0].clip_rect, Some([0., 0., 16., 16.]));
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[test]
    fn test_theme_compositor_pending_regions_dedupes_preserving_order() -> Result<()> {
        let mut pending = PendingRegions::default();
        let first = SurfaceRegion::new(4., 6., 80., 30., 15., SurfaceTag::Frost);
        let second = SurfaceRegion::new(10., 10., 40., 20., 8., SurfaceTag::Glass);
        assert!(pending.push_unique(first, None));
        assert!(!pending.push_unique(first, None));
        assert!(pending.push_unique(second, None));
        assert_eq!(pending.regions.len(), 2);
        assert_eq!(pending.regions[0].region, first);
        assert_eq!(pending.regions[1].region, second);
        // A programmatic record carries no element id; the flush resolves it to
        // the paint slot.
        assert!(
            pending
                .regions
                .iter()
                .all(|region| region.element_id.is_none())
        );
        Ok(())
    }

    #[gpui::test]
    fn test_theme_compositor_clear_window_regions_drops_pending(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| EmptyView);
        let result = window.update(cx, |_, window, _| {
            let bounds = Bounds::new(point(px(4.), px(6.)), size(px(80.), px(30.)));
            record_bounds(window, bounds, 15., SurfaceTag::Frost, supported());
            let handle = window.window_handle();
            assert!(FRAME_REGIONS.with(|cell| cell.borrow().contains_key(&handle)));
            clear_window_regions(handle);
            assert!(!FRAME_REGIONS.with(|cell| cell.borrow().contains_key(&handle)));
        });
        assert!(result.is_ok(), "window update should succeed");
    }
}
