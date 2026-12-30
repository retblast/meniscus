//! Scrollbars wired to a `ScrollHandle` or `PageScroll`.
//!
//! The math is pure. The elements read the handle only at paint time,
//! so the scrollbar never changes the layout of the content it tracks.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Corners, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Rgba, ScrollHandle, SharedString, Window, canvas, div, point, prelude::*, px,
    quad,
};

use crate::theme::controls::{self, PageScroll};
use crate::theme::materials::to_rgba;
use crate::theme::{Color, Tokens};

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
        }
    }
}

impl ScrollbarStyle {
    /// The default style for the given tokens.
    pub fn from_tokens(_tokens: &Tokens) -> Self {
        Self::default()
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
    if !high_contrast && style.track.is_none() {
        track.a *= 0.35;
    }
    if !high_contrast && !active && style.thumb.is_none() {
        thumb.a *= 0.55;
    }
    (track, thumb, style.show_track || high_contrast)
}

/// Whether the scrollbar should appear.
pub fn should_show(style: &ScrollbarStyle, overflows: bool) -> bool {
    match style.visibility {
        ScrollbarVisibility::Auto => overflows,
        ScrollbarVisibility::Always => true,
        ScrollbarVisibility::Hidden => false,
    }
}

/// Live state shared between the paint and pointer handlers.
struct LiveState {
    handle: ScrollHandle,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: Tokens,
    bounds: Bounds<Pixels>,
    geometry: ScrollbarGeometry,
    dragging: Option<(f32, f32)>,
    cancel: Option<Rc<dyn Fn()>>,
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
    if !should_show(&live.style, live.geometry.overflows) {
        return;
    }
    cx.stop_propagation();
    if let Some(cancel) = live.cancel.as_ref() {
        cancel();
    }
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
        live.dragging = Some((pos, axis_pos(&live.handle, live.axis)));
    } else {
        let target = offset_from_track_click(in_track, live.geometry);
        set_axis(&live.handle, live.axis, target);
        window.refresh();
    }
}

fn on_move(live: Rc<RefCell<LiveState>>, event: &MouseMoveEvent, window: &mut Window) {
    let live = live.borrow();
    let Some((start_pos, start_offset)) = live.dragging else {
        return;
    };
    let pos = match live.axis {
        ScrollbarAxis::Vertical => f32::from(event.position.y),
        ScrollbarAxis::Horizontal => f32::from(event.position.x),
    };
    let target = offset_from_drag(pos - start_pos, start_offset, live.geometry);
    set_axis(&live.handle, live.axis, target);
    window.refresh();
    window.request_animation_frame();
}

fn on_up(live: Rc<RefCell<LiveState>>) {
    live.borrow_mut().dragging = None;
}

fn build(
    id: SharedString,
    handle: &ScrollHandle,
    axis: ScrollbarAxis,
    style: ScrollbarStyle,
    tokens: &Tokens,
    cancel: Option<Rc<dyn Fn()>>,
) -> impl IntoElement {
    // Fallback used until the canvas prepaint persists the shared state.
    // The persisted instance (below) is the one handlers mutate, so a
    // re-render during a drag does not reset `dragging`.
    let fallback = Rc::new(RefCell::new(LiveState {
        handle: handle.clone(),
        axis,
        style,
        tokens: tokens.clone(),
        bounds: Bounds::default(),
        geometry: ScrollbarGeometry::default(),
        dragging: None,
        cancel,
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
                        let fresh = prepaint_fallback.borrow();
                        live.style = fresh.style;
                        live.tokens = fresh.tokens.clone();
                        live.bounds = bounds;
                        let max = axis_max(&live.handle, live.axis);
                        live.geometry = compute_geometry(
                            axis_len(bounds, live.axis),
                            max,
                            axis_pos(&live.handle, live.axis),
                            &live.style,
                        );
                    }
                    prepaint_link.replace(Some(state.clone()));
                    (state.clone(), state)
                })
            })
        },
        move |bounds, live, window, _| {
            let move_live = live.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                on_move(move_live.clone(), event, window);
            });
            let up_live = live.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                on_up(up_live.clone());
            });
            let live = live.borrow();
            if !should_show(&live.style, live.geometry.overflows) {
                return;
            }
            let active = live.dragging.is_some();
            let (track, thumb, draw_track) = resolve_colors(&live.style, &live.tokens, active);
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
    let mut bar = div()
        .id(id)
        .absolute()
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
    build(id.into(), handle, axis, style, tokens, None)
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
    build(
        id.into(),
        scroll,
        axis,
        style,
        tokens,
        Some(scroll.cancel_handle()),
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
