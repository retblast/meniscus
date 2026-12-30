//! Scrollbars wired to a `ScrollHandle` or `PageScroll`.
//!
//! The math is pure. The elements read the handle only at paint time,
//! so the scrollbar never changes the layout of the content it tracks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, Bounds, Corners, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Rgba, ScrollHandle, SharedString, Window, canvas, div, point, prelude::*, px,
    quad,
};

use crate::theme::controls::{self, PageScroll};
use crate::theme::materials::to_rgba;
use crate::theme::{Color, Opacity, Tokens};

/// The direction a scrollbar moves.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScrollbarAxis {
    /// Scroll up and down. The scrollbar sits on the right edge.
    #[default]
    Vertical,

    /// Scroll left and right. The scrollbar sits on the bottom edge.
    Horizontal,
}

/// The axes a scrollable area supports.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScrollbarAxes {
    /// Vertical scrolling only.
    #[default]
    Vertical,

    /// Horizontal scrolling only.
    Horizontal,

    /// Vertical and horizontal scrolling.
    Both,
}

/// When a scrollbar appears.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScrollbarVisibility {
    /// Show only when the content overflows.
    #[default]
    Auto,

    /// Always show.
    Always,

    /// Never show.
    Hidden,
}

/// The look of a scrollbar. `None` colours resolve from tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarStyle {
    /// Thumb thickness in px.
    pub thickness: f32,

    /// Space kept inside each end of the track in px.
    pub inset: f32,

    /// Smallest thumb length in px.
    pub min_thumb: f32,

    /// Thumb corner radius in px. `None` uses a pill: `thickness / 2.0`.
    pub radius: Option<f32>,

    /// Track colour. `None` resolves from tokens.
    pub track: Option<Color>,

    /// Resting thumb colour. `None` resolves from tokens.
    pub thumb: Option<Color>,

    /// Thumb colour while dragging. `None` resolves from tokens.
    pub thumb_active: Option<Color>,

    /// When the scrollbar appears.
    pub visibility: ScrollbarVisibility,

    /// Draw the track. High contrast always draws it.
    pub show_track: bool,

    /// Resting thumb opacity. `None` uses `tokens.controls.scrollbar.rest_opacity`.
    pub rest_opacity: Option<Opacity>,

    /// Track opacity. `None` uses `tokens.controls.scrollbar.track_opacity`.
    pub track_opacity: Option<Opacity>,

    /// Idle dwell in ms before fading out. `None` uses the token value.
    pub idle_dwell_ms: Option<u32>,

    /// Fade-out duration in ms. `None` uses the token value.
    pub fade_duration_ms: Option<u32>,

    /// Auto-hide on idle. `None` derives from preferences and visibility.
    pub auto_hide: Option<bool>,
}

impl Default for ScrollbarStyle {
    fn default() -> Self {
        Self {
            thickness: 8.0,
            inset: 3.0,
            min_thumb: 28.0,
            radius: None,
            track: None,
            thumb: None,
            thumb_active: None,
            visibility: ScrollbarVisibility::Auto,
            show_track: false,
            rest_opacity: None,
            track_opacity: None,
            idle_dwell_ms: None,
            fade_duration_ms: None,
            auto_hide: None,
        }
    }
}

impl ScrollbarStyle {
    /// The default style for the given tokens.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        let scrollbar = tokens.controls.scrollbar;
        Self {
            thickness: scrollbar.thickness,
            inset: scrollbar.inset,
            min_thumb: scrollbar.min_thumb,
            rest_opacity: Some(scrollbar.rest_opacity),
            track_opacity: Some(scrollbar.track_opacity),
            idle_dwell_ms: Some(scrollbar.idle_dwell_ms),
            fade_duration_ms: Some(scrollbar.fade_duration_ms),
            ..Self::default()
        }
    }

    /// Set the thumb thickness.
    pub fn with_thickness(mut self, thickness: f32) -> Self {
        self.thickness = thickness;
        self
    }

    /// Set the end inset.
    pub fn with_inset(mut self, inset: f32) -> Self {
        self.inset = inset;
        self
    }

    /// Set the smallest thumb length.
    pub fn with_min_thumb(mut self, min_thumb: f32) -> Self {
        self.min_thumb = min_thumb;
        self
    }

    /// Set the thumb corner radius.
    pub fn with_radius(mut self, radius: Option<f32>) -> Self {
        self.radius = radius;
        self
    }

    /// Set the track colour.
    pub fn with_track(mut self, track: Option<Color>) -> Self {
        self.track = track;
        self
    }

    /// Set the resting thumb colour.
    pub fn with_thumb(mut self, thumb: Option<Color>) -> Self {
        self.thumb = thumb;
        self
    }

    /// Set the active thumb colour.
    pub fn with_thumb_active(mut self, thumb_active: Option<Color>) -> Self {
        self.thumb_active = thumb_active;
        self
    }

    /// Set the visibility.
    pub fn with_visibility(mut self, visibility: ScrollbarVisibility) -> Self {
        self.visibility = visibility;
        self
    }

    /// Set whether the track is drawn.
    pub fn with_show_track(mut self, show_track: bool) -> Self {
        self.show_track = show_track;
        self
    }

    /// Set the resting thumb opacity override.
    pub fn with_rest_opacity(mut self, rest_opacity: Option<Opacity>) -> Self {
        self.rest_opacity = rest_opacity;
        self
    }

    /// Set the track opacity override.
    pub fn with_track_opacity(mut self, track_opacity: Option<Opacity>) -> Self {
        self.track_opacity = track_opacity;
        self
    }

    /// Set the idle dwell in ms override.
    pub fn with_idle_dwell_ms(mut self, idle_dwell_ms: Option<u32>) -> Self {
        self.idle_dwell_ms = idle_dwell_ms;
        self
    }

    /// Set the fade duration in ms override.
    pub fn with_fade_duration_ms(mut self, fade_duration_ms: Option<u32>) -> Self {
        self.fade_duration_ms = fade_duration_ms;
        self
    }

    /// Set the auto-hide override.
    pub fn with_auto_hide(mut self, auto_hide: Option<bool>) -> Self {
        self.auto_hide = auto_hide;
        self
    }

    /// The resolved thumb corner radius.
    pub fn radius_or_pill(self) -> f32 {
        self.radius.unwrap_or_else(|| self.thickness / 2.0)
    }
}

/// Where the thumb sits inside the track.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollbarGeometry {
    /// Usable track length in px.
    pub track_len: f32,

    /// Thumb length in px.
    pub thumb_len: f32,

    /// Distance from the track start to the thumb start in px.
    pub thumb_offset: f32,

    /// Largest scroll position in px.
    pub max_offset: f32,

    /// Whether the content overflows the viewport.
    pub overflows: bool,
}

/// Convert a handle offset to a scroll position.
///
/// `ScrollHandle::offset()` is negative when scrolled. The scroll
/// position is positive.
pub fn offset_from_handle(handle_offset: f32) -> f32 {
    (-handle_offset).max(0.0)
}

/// Convert a scroll position to a handle offset, clamped to the range.
pub fn handle_offset_from_scroll(scroll_pos: f32, max_offset: f32) -> f32 {
    -(scroll_pos.clamp(0.0, max_offset.max(0.0)))
}

/// Compute the thumb position for a viewport, scroll range, and style.
pub fn compute_geometry(
    viewport_len: f32,
    max_offset: f32,
    scroll_pos: f32,
    style: &ScrollbarStyle,
) -> ScrollbarGeometry {
    let track_len = (viewport_len - style.inset * 2.0).max(0.0);
    let overflows = max_offset > 0.5 && track_len > 0.0;
    if !overflows {
        return ScrollbarGeometry {
            track_len,
            thumb_len: track_len,
            thumb_offset: 0.0,
            max_offset: max_offset.max(0.0),
            overflows: false,
        };
    }
    let content_len = viewport_len + max_offset.max(0.0);
    let thumb_len =
        (track_len * (viewport_len / content_len)).clamp(style.min_thumb.min(track_len), track_len);
    let travel = (track_len - thumb_len).max(0.0);
    let thumb_offset = (scroll_pos.clamp(0.0, max_offset) / max_offset) * travel;
    ScrollbarGeometry {
        track_len,
        thumb_len,
        thumb_offset,
        max_offset,
        overflows: true,
    }
}

/// Map a drag delta in track px to a scroll position.
pub fn offset_from_drag(drag_delta: f32, start_offset: f32, geometry: ScrollbarGeometry) -> f32 {
    let travel = geometry.track_len - geometry.thumb_len;
    if !geometry.overflows || travel <= 0.0 {
        return 0.0;
    }
    (start_offset + drag_delta * (geometry.max_offset / travel)).clamp(0.0, geometry.max_offset)
}

/// Map a pointer position inside the track to a scroll position.
///
/// The thumb centre is placed on the pointer.
pub fn offset_from_track_click(pointer_in_track: f32, geometry: ScrollbarGeometry) -> f32 {
    let travel = geometry.track_len - geometry.thumb_len;
    if !geometry.overflows || travel <= 0.0 {
        return 0.0;
    }
    let centre = pointer_in_track - geometry.thumb_len / 2.0;
    (centre / travel).clamp(0.0, 1.0) * geometry.max_offset
}

/// Largest scroll offset for virtualized content, in px.
///
/// Zero when the content fits the viewport.
pub fn virtual_max_offset(content_len: f32, viewport_len: f32) -> f32 {
    (content_len - viewport_len).max(0.0)
}

/// Resolve track and thumb colours. Returns `(track, thumb, draw_track)`.
pub fn resolve_colors(style: &ScrollbarStyle, tokens: &Tokens, active: bool) -> (Rgba, Rgba, bool) {
    let high_contrast = tokens.preferences().high_contrast;
    let track = style.track.unwrap_or(if high_contrast {
        tokens.fallbacks.edge
    } else {
        tokens.colors.ink_3
    });
    let thumb = if active {
        style.thumb_active.unwrap_or(tokens.accent)
    } else {
        style.thumb.unwrap_or(if high_contrast {
            tokens.fallbacks.edge
        } else {
            tokens.colors.ink_2
        })
    };
    let mut track = to_rgba(track);
    let mut thumb = to_rgba(thumb);
    if !high_contrast {
        let track_opacity = style
            .track_opacity
            .unwrap_or(tokens.controls.scrollbar.track_opacity);
        track.a *= f32::from(track_opacity.alpha()) / 255.0;
    }
    if !high_contrast && !active {
        let rest_opacity = style
            .rest_opacity
            .unwrap_or(tokens.controls.scrollbar.rest_opacity);
        thumb.a *= f32::from(rest_opacity.alpha()) / 255.0;
    }
    (track, thumb, style.show_track || high_contrast)
}

/// Whether idle-dwell auto-hide applies for this style and tokens.
pub fn effective_auto_hide(style: &ScrollbarStyle, tokens: &Tokens) -> bool {
    style.auto_hide.unwrap_or(
        !tokens.preferences().always_show_scrollbars
            && !tokens.preferences().high_contrast
            && style.visibility == ScrollbarVisibility::Auto,
    )
}

/// Opacity after `elapsed_ms` idle, fading from 1.0 to 0.0 after the dwell.
pub fn idle_opacity(
    elapsed_ms: f32,
    dwell_ms: u32,
    fade_ms: u32,
    auto_hide: bool,
    reduced_motion: bool,
) -> f32 {
    if !auto_hide || elapsed_ms <= dwell_ms as f32 {
        return 1.0;
    }
    if reduced_motion || fade_ms == 0 {
        return 0.0;
    }
    let t = ((elapsed_ms - dwell_ms as f32) / fade_ms as f32).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Whether the scrollbar should appear.
pub fn should_show(style: &ScrollbarStyle, overflows: bool) -> bool {
    match style.visibility {
        ScrollbarVisibility::Auto => overflows,
        ScrollbarVisibility::Always => true,
        ScrollbarVisibility::Hidden => false,
    }
}

/// Callback invoked with a clamped scroll offset in px.
type VirtualScrollCallback = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Where a scrollbar's scroll position lives.
enum ScrollSource {
    /// A GPUI handle. `cancel` stops eased wheel motion on press.
    Handle(ScrollHandle, Option<Rc<dyn Fn()>>),
    /// A virtualized container's `f32` offset. `None` is read-only.
    Virtual(Option<VirtualScrollCallback>),
}

/// Live state shared between the paint and pointer handlers.
struct LiveState {
    source: ScrollSource,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: Tokens,
    bounds: Bounds<Pixels>,
    geometry: ScrollbarGeometry,
    dragging: Option<(f32, f32)>,
    virtual_pos: f32,
    virtual_content_len: f32,
    last_active: Instant,
    last_pos: f32,
    hovered: bool,
    opacity: f32,
}

fn axis_len(bounds: Bounds<Pixels>, axis: ScrollbarAxis) -> f32 {
    match axis {
        ScrollbarAxis::Vertical => f32::from(bounds.size.height),
        ScrollbarAxis::Horizontal => f32::from(bounds.size.width),
    }
}

fn axis_pos(handle: &ScrollHandle, axis: ScrollbarAxis) -> f32 {
    let offset = handle.offset();
    offset_from_handle(match axis {
        ScrollbarAxis::Vertical => f32::from(offset.y),
        ScrollbarAxis::Horizontal => f32::from(offset.x),
    })
}

fn axis_max(handle: &ScrollHandle, axis: ScrollbarAxis) -> f32 {
    let max = handle.max_offset();
    match axis {
        ScrollbarAxis::Vertical => f32::from(max.y).max(0.0),
        ScrollbarAxis::Horizontal => f32::from(max.x).max(0.0),
    }
}

fn source_pos(live: &LiveState) -> f32 {
    match &live.source {
        ScrollSource::Handle(handle, _) => axis_pos(handle, live.axis),
        ScrollSource::Virtual(_) => live
            .virtual_pos
            .clamp(0.0, live.geometry.max_offset.max(0.0)),
    }
}

fn source_max(live: &LiveState, viewport_len: f32) -> f32 {
    match &live.source {
        ScrollSource::Handle(handle, _) => axis_max(handle, live.axis),
        ScrollSource::Virtual(_) => virtual_max_offset(live.virtual_content_len, viewport_len),
    }
}

fn source_cancel(live: &LiveState) {
    if let ScrollSource::Handle(_, Some(cancel)) = &live.source {
        cancel();
    }
}

fn apply_scroll(live: &LiveState, target: f32, window: &mut Window, cx: &mut App) {
    let target = target.clamp(0.0, live.geometry.max_offset.max(0.0));
    match &live.source {
        ScrollSource::Handle(handle, _) => {
            set_axis(handle, live.axis, target);
            window.refresh();
        }
        ScrollSource::Virtual(Some(callback)) => {
            callback(target, window, cx);
            window.refresh();
        }
        ScrollSource::Virtual(None) => {}
    }
}

fn set_axis(handle: &ScrollHandle, axis: ScrollbarAxis, scroll_pos: f32) {
    let offset = handle.offset();
    let value = px(handle_offset_from_scroll(
        scroll_pos,
        axis_max(handle, axis),
    ));
    handle.set_offset(match axis {
        ScrollbarAxis::Vertical => point(offset.x, value),
        ScrollbarAxis::Horizontal => point(value, offset.y),
    });
}

fn in_thumb(live: &LiveState, position: Point<Pixels>) -> bool {
    let origin = match live.axis {
        ScrollbarAxis::Vertical => f32::from(live.bounds.origin.y),
        ScrollbarAxis::Horizontal => f32::from(live.bounds.origin.x),
    };
    let pos = match live.axis {
        ScrollbarAxis::Vertical => f32::from(position.y),
        ScrollbarAxis::Horizontal => f32::from(position.x),
    };
    let in_track = pos - origin - live.style.inset;
    (live.geometry.thumb_offset..=live.geometry.thumb_offset + live.geometry.thumb_len)
        .contains(&in_track)
}

fn on_down(
    link: &Rc<RefCell<Option<Rc<RefCell<LiveState>>>>>,
    fallback: Rc<RefCell<LiveState>>,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let live = link.borrow().clone().unwrap_or(fallback);
    let mut live = live.borrow_mut();
    if !should_show(&live.style, live.geometry.overflows) || live.opacity <= 0.01 {
        return;
    }
    if matches!(live.source, ScrollSource::Virtual(None)) {
        return;
    }
    cx.stop_propagation();
    source_cancel(&live);
    let origin = match live.axis {
        ScrollbarAxis::Vertical => f32::from(live.bounds.origin.y),
        ScrollbarAxis::Horizontal => f32::from(live.bounds.origin.x),
    };
    let pos = match live.axis {
        ScrollbarAxis::Vertical => f32::from(event.position.y),
        ScrollbarAxis::Horizontal => f32::from(event.position.x),
    };
    let in_track = pos - origin - live.style.inset;
    if in_thumb(&live, event.position) {
        let start = source_pos(&live);
        live.dragging = Some((pos, start));
    } else {
        let target = offset_from_track_click(in_track, live.geometry);
        apply_scroll(&live, target, window, cx);
    }
}

fn on_move(
    live: Rc<RefCell<LiveState>>,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let live = live.borrow();
    let Some((start_pos, start_offset)) = live.dragging else {
        return;
    };
    let pos = match live.axis {
        ScrollbarAxis::Vertical => f32::from(event.position.y),
        ScrollbarAxis::Horizontal => f32::from(event.position.x),
    };
    let target = offset_from_drag(pos - start_pos, start_offset, live.geometry);
    apply_scroll(&live, target, window, cx);
    window.request_animation_frame();
}

fn on_up(live: Rc<RefCell<LiveState>>) {
    live.borrow_mut().dragging = None;
}

fn build_inner(
    id: SharedString,
    source: ScrollSource,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: &Tokens,
    virtual_pos: f32,
    virtual_content_len: f32,
) -> impl IntoElement {
    // Fallback used until the canvas prepaint persists the shared state.
    // The persisted instance (below) is the one handlers mutate, so a
    // re-render during a drag does not reset `dragging`.
    let fallback = Rc::new(RefCell::new(LiveState {
        source,
        axis,
        style,
        tokens: tokens.clone(),
        bounds: Bounds::default(),
        geometry: ScrollbarGeometry::default(),
        dragging: None,
        virtual_pos,
        virtual_content_len,
        last_active: Instant::now(),
        last_pos: 0.0,
        hovered: false,
        opacity: 1.0,
    }));
    let link: Rc<RefCell<Option<Rc<RefCell<LiveState>>>>> = Rc::new(RefCell::new(None));
    let prepaint_link = link.clone();
    let prepaint_fallback = fallback.clone();
    let state_id = id.clone();
    let layer = canvas(
        move |bounds, window, _| {
            let prepaint_link = prepaint_link.clone();
            let prepaint_fallback = prepaint_fallback.clone();
            window.with_global_id(state_id.clone().into(), |id, window| {
                window.with_element_state(id, |state: Option<Rc<RefCell<LiveState>>>, _| {
                    let state = state.unwrap_or_else(|| prepaint_fallback.clone());
                    {
                        let mut live = state.borrow_mut();
                        if !Rc::ptr_eq(&state, &prepaint_fallback) {
                            let fresh = prepaint_fallback.borrow();
                            live.style = fresh.style;
                            live.tokens = fresh.tokens.clone();
                            live.virtual_pos = fresh.virtual_pos;
                            live.virtual_content_len = fresh.virtual_content_len;
                        }
                        live.bounds = bounds;
                        let max = source_max(&live, axis_len(bounds, live.axis));
                        let pos = source_pos(&live);
                        live.geometry =
                            compute_geometry(axis_len(bounds, live.axis), max, pos, &live.style);
                        if pos != live.last_pos || live.dragging.is_some() || live.hovered {
                            live.last_active = Instant::now();
                            live.last_pos = pos;
                        }
                        let scrollbar = live.tokens.controls.scrollbar;
                        live.opacity = idle_opacity(
                            live.last_active.elapsed().as_secs_f32() * 1000.0,
                            live.style.idle_dwell_ms.unwrap_or(scrollbar.idle_dwell_ms),
                            live.style
                                .fade_duration_ms
                                .unwrap_or(scrollbar.fade_duration_ms),
                            effective_auto_hide(&live.style, &live.tokens),
                            live.tokens.preferences().reduced_motion,
                        );
                    }
                    prepaint_link.replace(Some(state.clone()));
                    (state.clone(), state)
                })
            })
        },
        move |bounds, live, window, _| {
            let move_live = live.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                on_move(move_live.clone(), event, window, cx);
            });
            let up_live = live.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                on_up(up_live.clone());
            });
            let live = live.borrow();
            if !should_show(&live.style, live.geometry.overflows) || live.opacity <= 0.01 {
                return;
            }
            if effective_auto_hide(&live.style, &live.tokens)
                && live.geometry.overflows
                && live.opacity > 0.01
                && !live.hovered
                && live.dragging.is_none()
            {
                window.request_animation_frame();
            }
            let active = live.dragging.is_some();
            let (mut track, mut thumb, draw_track) =
                resolve_colors(&live.style, &live.tokens, active);
            track.a *= live.opacity;
            thumb.a *= live.opacity;
            let radius = px(live.style.radius_or_pill());
            let thickness = px(live.style.thickness);
            let inset = px(live.style.inset);
            let corners = Corners::all(radius);
            match live.axis {
                ScrollbarAxis::Vertical => {
                    let track_bounds = Bounds {
                        origin: point(bounds.origin.x + inset, bounds.origin.y + inset),
                        size: gpui::size(thickness, px(live.geometry.track_len)),
                    };
                    if draw_track {
                        window.paint_quad(quad(
                            track_bounds,
                            corners,
                            track,
                            px(0.),
                            track,
                            gpui::BorderStyle::default(),
                        ));
                    }
                    let thumb_bounds = Bounds {
                        origin: point(
                            bounds.origin.x + inset,
                            bounds.origin.y + inset + px(live.geometry.thumb_offset),
                        ),
                        size: gpui::size(thickness, px(live.geometry.thumb_len)),
                    };
                    window.paint_quad(quad(
                        thumb_bounds,
                        corners,
                        thumb,
                        px(0.),
                        thumb,
                        gpui::BorderStyle::default(),
                    ));
                }
                ScrollbarAxis::Horizontal => {
                    let track_bounds = Bounds {
                        origin: point(bounds.origin.x + inset, bounds.origin.y + inset),
                        size: gpui::size(px(live.geometry.track_len), thickness),
                    };
                    if draw_track {
                        window.paint_quad(quad(
                            track_bounds,
                            corners,
                            track,
                            px(0.),
                            track,
                            gpui::BorderStyle::default(),
                        ));
                    }
                    let thumb_bounds = Bounds {
                        origin: point(
                            bounds.origin.x + inset + px(live.geometry.thumb_offset),
                            bounds.origin.y + inset,
                        ),
                        size: gpui::size(px(live.geometry.thumb_len), thickness),
                    };
                    window.paint_quad(quad(
                        thumb_bounds,
                        corners,
                        thumb,
                        px(0.),
                        thumb,
                        gpui::BorderStyle::default(),
                    ));
                }
            }
        },
    )
    .absolute()
    .inset_0();
    let hover_link = link.clone();
    let hover_fallback = fallback.clone();
    let mut bar = div()
        .id(id)
        .absolute()
        .on_hover(move |hovered, _, _| {
            let live = hover_link
                .borrow()
                .clone()
                .unwrap_or_else(|| hover_fallback.clone());
            let mut live = live.borrow_mut();
            live.hovered = *hovered;
            if *hovered {
                live.last_active = Instant::now();
            }
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            on_down(&link, fallback.clone(), event, window, cx);
        })
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(layer);
    match axis {
        ScrollbarAxis::Vertical => {
            bar = bar
                .right_0()
                .top_0()
                .bottom_0()
                .w(px(style.thickness + style.inset * 2.0));
        }
        ScrollbarAxis::Horizontal => {
            bar = bar
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(style.thickness + style.inset * 2.0));
        }
    }
    controls::block_panel_press(bar)
}

/// A scrollbar wired to any `ScrollHandle`.
pub fn scrollbar(
    id: impl Into<SharedString>,
    handle: &ScrollHandle,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    build_inner(
        id.into(),
        ScrollSource::Handle(handle.clone(), None),
        axis,
        style,
        tokens,
        0.0,
        0.0,
    )
}

/// A scrollbar wired to a `PageScroll`. Clicks and drags cancel eased
/// wheel motion so the thumb never fights the scroll position.
pub fn scrollbar_for_page(
    id: impl Into<SharedString>,
    scroll: &PageScroll,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    build_inner(
        id.into(),
        ScrollSource::Handle((*scroll).clone(), Some(scroll.cancel_handle())),
        axis,
        style,
        tokens,
        0.0,
        0.0,
    )
}

/// A read-only scrollbar for a virtualized container tracking `scroll_pos`
/// and `content_len` in px. Clicks and drags pass through.
pub fn virtual_scrollbar(
    id: impl Into<SharedString>,
    scroll_pos: f32,
    content_len: f32,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    build_inner(
        id.into(),
        ScrollSource::Virtual(None),
        axis,
        style,
        tokens,
        scroll_pos,
        content_len,
    )
}

/// An interactive scrollbar for a virtualized container tracking `scroll_pos`
/// and `content_len` in px. Track clicks and thumb drags call `on_scroll`
/// with the next offset clamped to `0.0..=max_offset`.
pub fn virtual_scrollbar_interactive(
    id: impl Into<SharedString>,
    scroll_pos: f32,
    content_len: f32,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: &Tokens,
    on_scroll: impl Fn(f32, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    build_inner(
        id.into(),
        ScrollSource::Virtual(Some(Rc::new(on_scroll))),
        axis,
        style,
        tokens,
        scroll_pos,
        content_len,
    )
}

/// A scrollable area with a vertical scrollbar, wired to a `PageScroll`.
pub fn scroll_area(
    id: impl Into<SharedString>,
    scroll: &PageScroll,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    scroll_area_styled(
        id,
        scroll,
        content,
        ScrollbarAxes::Vertical,
        ScrollbarStyle::from_tokens(tokens),
        tokens,
    )
}

/// A scrollable area with custom axes and scrollbar style.
pub fn scroll_area_styled(
    id: impl Into<SharedString>,
    scroll: &PageScroll,
    content: impl IntoElement,
    axes: ScrollbarAxes,
    style: ScrollbarStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let scrollable = match axes {
        ScrollbarAxes::Vertical => div().id(format!("{id}-scroll")).overflow_y_scroll(),
        ScrollbarAxes::Horizontal => div().id(format!("{id}-scroll")).overflow_x_scroll(),
        ScrollbarAxes::Both => div().id(format!("{id}-scroll")).overflow_scroll(),
    };
    let scrollable = controls::reveal_focus(
        scrollable
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .child(content),
        scroll,
        tokens,
    );
    let id_str = id.to_string();
    let mut container = div()
        .id(id)
        .relative()
        .flex()
        .size_full()
        .min_h_0()
        .min_w_0()
        .child(scrollable);
    match axes {
        ScrollbarAxes::Vertical => {
            container = container.child(scrollbar_for_page(
                SharedString::from(format!("{id_str}-scrollbar")),
                scroll,
                ScrollbarAxis::Vertical,
                style,
                tokens,
            ));
        }
        ScrollbarAxes::Horizontal => {
            container = container.child(scrollbar_for_page(
                SharedString::from(format!("{id_str}-scrollbar")),
                scroll,
                ScrollbarAxis::Horizontal,
                style,
                tokens,
            ));
        }
        ScrollbarAxes::Both => {
            container = container
                .child(scrollbar_for_page(
                    SharedString::from(format!("{id_str}-scrollbar-v")),
                    scroll,
                    ScrollbarAxis::Vertical,
                    style,
                    tokens,
                ))
                .child(scrollbar_for_page(
                    SharedString::from(format!("{id_str}-scrollbar-h")),
                    scroll,
                    ScrollbarAxis::Horizontal,
                    style,
                    tokens,
                ));
        }
    }
    container
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Meniscus, Preferences};

    fn tokens(high_contrast: bool) -> Tokens {
        Tokens::new(
            Meniscus::default(),
            Preferences {
                high_contrast,
                ..Preferences::default()
            },
        )
    }

    #[test]
    fn test_scrollbar_from_tokens_derives_scrollbar_tokens()
    -> Result<(), Box<dyn std::error::Error>> {
        let t = tokens(false);
        let s = t.controls.scrollbar;
        let style = ScrollbarStyle::from_tokens(&t);
        assert_eq!(style.thickness, s.thickness);
        assert_eq!(style.inset, s.inset);
        assert_eq!(style.min_thumb, s.min_thumb);
        assert_eq!(style.rest_opacity, Some(s.rest_opacity));
        assert_eq!(style.track_opacity, Some(s.track_opacity));
        assert_eq!(style.idle_dwell_ms, Some(s.idle_dwell_ms));
        assert_eq!(style.fade_duration_ms, Some(s.fade_duration_ms));
        Ok(())
    }

    #[test]
    fn test_scrollbar_idle_opacity_cases() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(idle_opacity(10_000.0, 900, 200, false, false), 1.0);
        assert_eq!(idle_opacity(900.0, 900, 200, true, false), 1.0);
        assert_eq!(idle_opacity(0.0, 900, 200, true, false), 1.0);
        let mid = idle_opacity(1000.0, 900, 200, true, false);
        assert!((mid - 0.5).abs() < f32::EPSILON, "mid fade: {mid}");
        assert_eq!(idle_opacity(1100.0, 900, 200, true, false), 0.0);
        assert_eq!(idle_opacity(10_000.0, 900, 200, true, false), 0.0);
        assert_eq!(idle_opacity(901.0, 900, 200, true, true), 0.0);
        assert_eq!(idle_opacity(901.0, 900, 0, true, false), 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_effective_auto_hide_cases() -> Result<(), Box<dyn std::error::Error>> {
        let style = ScrollbarStyle::default();
        assert!(effective_auto_hide(&style, &tokens(false)));
        let always_show = Tokens::new(
            Meniscus::default(),
            Preferences {
                always_show_scrollbars: true,
                ..Preferences::default()
            },
        );
        assert!(!effective_auto_hide(&style, &always_show));
        assert!(!effective_auto_hide(&style, &tokens(true)));
        assert!(effective_auto_hide(
            &style.with_auto_hide(Some(true)),
            &always_show
        ));
        assert!(!effective_auto_hide(
            &style.with_auto_hide(Some(false)),
            &tokens(false)
        ));
        assert!(!effective_auto_hide(
            &style.with_visibility(ScrollbarVisibility::Always),
            &tokens(false)
        ));
        assert!(!effective_auto_hide(
            &style.with_visibility(ScrollbarVisibility::Hidden),
            &tokens(false)
        ));
        Ok(())
    }

    #[test]
    fn test_scrollbar_resolve_colors_token_and_custom_opacities()
    -> Result<(), Box<dyn std::error::Error>> {
        let t = tokens(false);
        let s = t.controls.scrollbar;
        let (track, thumb, _) = resolve_colors(&ScrollbarStyle::default(), &t, false);
        assert!((track.a - f32::from(s.track_opacity.alpha()) / 255.0).abs() < f32::EPSILON);
        assert!((thumb.a - f32::from(s.rest_opacity.alpha()) / 255.0).abs() < f32::EPSILON);
        let custom = ScrollbarStyle::default()
            .with_track_opacity(Some(Opacity::from_percent(20)))
            .with_rest_opacity(Some(Opacity::from_percent(80)));
        let (track, thumb, _) = resolve_colors(&custom, &t, false);
        assert!((track.a - 20.0 / 100.0).abs() < 0.01);
        assert!((thumb.a - 80.0 / 100.0).abs() < 0.01);
        // Active thumb is not dimmed by rest opacity.
        let (_, thumb, _) = resolve_colors(&ScrollbarStyle::default(), &t, true);
        assert_eq!(thumb.a, 1.0);
        // High contrast ignores opacities.
        let (track, thumb, _) = resolve_colors(&ScrollbarStyle::default(), &tokens(true), false);
        assert_eq!(track.a, 1.0);
        assert_eq!(thumb.a, 1.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_offset_from_handle_sign_and_clamp() -> Result<(), Box<dyn std::error::Error>>
    {
        assert_eq!(offset_from_handle(-40.0), 40.0);
        assert_eq!(offset_from_handle(0.0), 0.0);
        assert_eq!(offset_from_handle(12.0), 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_handle_offset_from_scroll_sign_and_clamp()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(handle_offset_from_scroll(40.0, 100.0), -40.0);
        assert_eq!(handle_offset_from_scroll(-5.0, 100.0), 0.0);
        assert_eq!(handle_offset_from_scroll(200.0, 100.0), -100.0);
        assert_eq!(handle_offset_from_scroll(10.0, -1.0), 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_compute_geometry_no_overflow() -> Result<(), Box<dyn std::error::Error>> {
        let g = compute_geometry(200.0, 0.0, 0.0, &ScrollbarStyle::default());
        assert!(!g.overflows);
        assert_eq!(g.track_len, 194.0);
        assert_eq!(g.thumb_len, 194.0);
        assert_eq!(g.thumb_offset, 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_compute_geometry_normal_overflow_mid_and_end()
    -> Result<(), Box<dyn std::error::Error>> {
        let style = ScrollbarStyle::default();
        let start = compute_geometry(200.0, 200.0, 0.0, &style);
        assert!(start.overflows);
        assert!((start.thumb_len - 97.0).abs() < f32::EPSILON);
        let mid = compute_geometry(200.0, 200.0, 100.0, &style);
        assert_eq!(mid.thumb_offset, (194.0 - 97.0) / 2.0);
        let end = compute_geometry(200.0, 200.0, 200.0, &style);
        assert_eq!(end.thumb_offset, 194.0 - 97.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_compute_geometry_tiny_viewport_clamps_to_min_thumb()
    -> Result<(), Box<dyn std::error::Error>> {
        let g = compute_geometry(20.0, 1000.0, 0.0, &ScrollbarStyle::default());
        assert!(g.overflows);
        assert_eq!(g.track_len, 14.0);
        assert_eq!(g.thumb_len, 14.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_compute_geometry_negative_and_zero_inputs()
    -> Result<(), Box<dyn std::error::Error>> {
        let g = compute_geometry(0.0, -5.0, -1.0, &ScrollbarStyle::default());
        assert!(!g.overflows);
        assert_eq!(g.track_len, 0.0);
        assert_eq!(g.max_offset, 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_offset_from_drag_proportional_and_clamped()
    -> Result<(), Box<dyn std::error::Error>> {
        let g = compute_geometry(200.0, 200.0, 0.0, &ScrollbarStyle::default());
        assert!((offset_from_drag(48.5, 0.0, g) - 100.0).abs() < 0.01);
        assert_eq!(offset_from_drag(1000.0, 0.0, g), 200.0);
        assert_eq!(offset_from_drag(-1000.0, 100.0, g), 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_offset_from_drag_non_overflowing_noop()
    -> Result<(), Box<dyn std::error::Error>> {
        let g = compute_geometry(200.0, 0.0, 0.0, &ScrollbarStyle::default());
        assert_eq!(offset_from_drag(50.0, 0.0, g), 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_offset_from_track_click_positions() -> Result<(), Box<dyn std::error::Error>>
    {
        let g = compute_geometry(200.0, 200.0, 0.0, &ScrollbarStyle::default());
        assert_eq!(offset_from_track_click(g.thumb_len / 2.0, g), 0.0);
        assert_eq!(offset_from_track_click(g.track_len / 2.0, g), 100.0);
        assert_eq!(
            offset_from_track_click(g.track_len - g.thumb_len / 2.0, g),
            200.0
        );
        Ok(())
    }

    #[test]
    fn test_scrollbar_offset_from_track_click_non_overflowing()
    -> Result<(), Box<dyn std::error::Error>> {
        let g = compute_geometry(200.0, 0.0, 0.0, &ScrollbarStyle::default());
        assert_eq!(offset_from_track_click(100.0, g), 0.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_should_show_visibilities() -> Result<(), Box<dyn std::error::Error>> {
        assert!(should_show(&ScrollbarStyle::default(), true));
        assert!(!should_show(&ScrollbarStyle::default(), false));
        let always = ScrollbarStyle::default().with_visibility(ScrollbarVisibility::Always);
        assert!(should_show(&always, false));
        let hidden = ScrollbarStyle::default().with_visibility(ScrollbarVisibility::Hidden);
        assert!(!should_show(&hidden, true));
        Ok(())
    }

    #[test]
    fn test_scrollbar_style_defaults_from_tokens_and_builders()
    -> Result<(), Box<dyn std::error::Error>> {
        let style = ScrollbarStyle::default();
        assert_eq!(style.thickness, 8.0);
        assert_eq!(style.inset, 3.0);
        assert_eq!(style.min_thumb, 28.0);
        assert_eq!(style.radius, None);
        assert_eq!(style.visibility, ScrollbarVisibility::Auto);
        assert!(!style.show_track);
        assert_eq!(style.radius_or_pill(), 4.0);
        let built = ScrollbarStyle::from_tokens(&tokens(false))
            .with_thickness(12.0)
            .with_inset(2.0)
            .with_min_thumb(20.0)
            .with_radius(Some(6.0))
            .with_show_track(true)
            .with_visibility(ScrollbarVisibility::Always);
        assert_eq!(built.thickness, 12.0);
        assert_eq!(built.inset, 2.0);
        assert_eq!(built.min_thumb, 20.0);
        assert_eq!(built.radius, Some(6.0));
        assert!(built.show_track);
        assert_eq!(built.visibility, ScrollbarVisibility::Always);
        Ok(())
    }

    #[test]
    fn test_scrollbar_virtual_max_offset_clamps() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(virtual_max_offset(400.0, 200.0), 200.0);
        assert_eq!(virtual_max_offset(200.0, 200.0), 0.0);
        assert_eq!(virtual_max_offset(100.0, 200.0), 0.0);
        assert_eq!(virtual_max_offset(-10.0, 200.0), 0.0);
        assert_eq!(virtual_max_offset(400.0, -10.0), 410.0);
        Ok(())
    }

    #[test]
    fn test_scrollbar_cancel_handle_is_safe_after_drop() -> Result<(), Box<dyn std::error::Error>> {
        let cancel = {
            let scroll = PageScroll::default();
            assert!(!scroll.is_animating());
            let cancel = scroll.cancel_handle();
            drop(scroll);
            cancel
        };
        cancel();
        Ok(())
    }

    #[test]
    fn test_scrollbar_resolve_colors_high_contrast_forces_track()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_, _, draw) = resolve_colors(&ScrollbarStyle::default(), &tokens(true), false);
        assert!(draw);
        let (_, _, draw) = resolve_colors(&ScrollbarStyle::default(), &tokens(false), false);
        assert!(!draw);
        let (_, _, draw) = resolve_colors(
            &ScrollbarStyle::default().with_show_track(true),
            &tokens(false),
            false,
        );
        assert!(draw);
        Ok(())
    }
}
