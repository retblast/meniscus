//! Notification toast presenter, layout and frost card.
//!
//! Meniscus owns the notification card layout, two-line body clamp,
//! optional action buttons, dismiss/timeout motion and accessibility. The
//! application supplies the notification data and the host surface. Domain
//! notification transport, targeting and history stay in the application.
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, FontWeight, Pixels, Rgba, Role, Size, Window, div, point, prelude::*,
    px, relative, size,
};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::color::{Color, MIN_TEXT_CONTRAST};
use crate::theme::{CubicBezier, Tokens, controls, materials, pebble};

/// How long a toast stays on screen before timing out.
pub const TOAST_DURATION: Duration = Duration::from_secs(5);

/// Minimum time remaining after pointer leaves a hovered toast.
pub const TOAST_RESUME_GRACE: Duration = Duration::from_millis(1500);

/// Toast card width in logical pixels.
pub const TOAST_WIDTH: f32 = 352.;

/// Baseline toast card height in logical pixels.
pub const TOAST_HEIGHT: f32 = 132.;

/// The visible lines of the body.
pub const BODY_LINES: usize = 2;

/// One toast action button.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToastAction {
    pub key: String,
    pub label: String,
}

/// Application-supplied notification data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToastData {
    pub app: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<ToastAction>,
    /// How long the toast stays visible before timing out. `None` keeps it
    /// visible until dismissed with [`ToastPresenter::clear`] (or the host
    /// equivalent, such as `AppContext::clear_overlays`).
    pub duration: Option<Duration>,
}

impl Default for ToastData {
    fn default() -> Self {
        Self {
            app: String::new(),
            summary: String::new(),
            body: String::new(),
            actions: Vec::new(),
            duration: Some(TOAST_DURATION),
        }
    }
}

impl ToastData {
    /// Whether this toast stays visible until explicitly dismissed.
    pub fn is_persistent(&self) -> bool {
        self.duration.is_none()
    }

    /// Return this toast with `duration`; `None` makes it persistent.
    pub fn with_duration(mut self, duration: Option<Duration>) -> Self {
        self.duration = duration;
        self
    }

    /// Return this toast as persistent: it never auto-expires.
    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }
    /// The visible actions: the implicit `"default"` action is attached to
    /// the body and is not shown as a button.
    pub fn visible_actions(&self) -> impl Iterator<Item = &ToastAction> {
        self.actions
            .iter()
            .filter(|action| action.key != "default")
            .take(2)
    }

    /// Whether the body has an implicit default action.
    pub fn has_default_action(&self) -> bool {
        self.actions.iter().any(|action| action.key == "default")
    }
}

/// The card height for `data`.
pub fn toast_height(data: &ToastData, tokens: &Tokens) -> f32 {
    if data.visible_actions().next().is_some() {
        TOAST_HEIGHT + tokens.controls.target + tokens.spacing.scale[2]
    } else {
        TOAST_HEIGHT
    }
}

/// The toast card size in logical pixels.
pub fn toast_size(data: &ToastData, tokens: &Tokens) -> Size<Pixels> {
    size(px(TOAST_WIDTH), px(toast_height(data, tokens)))
}

/// The toast layout on its host surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastLayout {
    /// Surface size the host presents for the toast.
    pub surface: Size<Pixels>,

    /// Card rectangle in surface-local pixels.
    pub card: Bounds<Pixels>,
}

impl ToastLayout {
    /// Lay out the toast card for `data` on a host surface.
    pub fn new(data: &ToastData, tokens: &Tokens) -> Self {
        let size = toast_size(data, tokens);
        Self {
            surface: size,
            card: Bounds::new(point(px(0.), px(0.)), size),
        }
    }
}

/// A currently presented toast.
#[derive(Clone, Debug)]
pub struct ToastEntry {
    pub data: ToastData,
    pub version: u64,
    /// Expiry deadline, or `None` for a persistent toast.
    pub until: Option<Instant>,
}

/// Holds the current toast, its version and timeout.
#[derive(Debug, Default)]
pub struct ToastPresenter {
    current: Option<ToastEntry>,
    revision: u64,
    hovered: bool,
    suspended_remaining: Option<Duration>,
}

impl ToastPresenter {
    /// Replace the current toast with `data`. Each toast carries its own
    /// deadline so an earlier timeout cannot clear a later replacement.
    ///
    /// While hovered, a replacement timed toast starts held with its full
    /// duration suspended so its countdown restarts at full coverage.
    pub fn present(&mut self, data: ToastData, version: u64, now: Instant) {
        let (until, suspended) = if self.hovered {
            (None, data.duration)
        } else {
            (data.duration.map(|duration| now + duration), None)
        };
        self.suspended_remaining = suspended;
        self.current = Some(ToastEntry {
            data,
            version,
            until,
        });
        self.revision = self.revision.wrapping_add(1);
    }

    /// Update pointer hover state for the current toast.
    ///
    /// Entering hover freezes the remaining timeout without bumping
    /// [`Self::revision`]. Leaving hover resumes the deadline with at least
    /// [`TOAST_RESUME_GRACE`] (capped to the toast's total duration).
    /// Persistent toasts are unaffected.
    pub fn set_hovered(&mut self, hovered: bool, now: Instant) {
        if hovered == self.hovered {
            return;
        }
        self.hovered = hovered;
        if let Some(entry) = self.current.as_mut() {
            if entry.data.duration.is_none() {
                self.suspended_remaining = None;
                return;
            }
            if hovered {
                if let Some(deadline) = entry.until.take() {
                    self.suspended_remaining = Some(deadline.saturating_duration_since(now));
                }
            } else if let Some(rem) = self.suspended_remaining.take() {
                let grace = entry
                    .data
                    .duration
                    .map_or(TOAST_RESUME_GRACE, |d| TOAST_RESUME_GRACE.min(d));
                entry.until = Some(now + rem.max(grace));
            }
        }
    }

    /// Whether the pointer is currently hovering the toast.
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Remaining timeout duration at `now`, or `None` when empty or persistent.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        let entry = self.current.as_ref()?;
        entry.data.duration?;
        if let Some(rem) = self.suspended_remaining {
            return Some(rem);
        }
        entry
            .until
            .map(|deadline| deadline.saturating_duration_since(now))
    }

    /// Fraction of timeout remaining in `0.0..=1.0`, or `None` when empty or persistent.
    pub fn countdown_coverage(&self, now: Instant) -> Option<f32> {
        let entry = self.current.as_ref()?;
        countdown_coverage(self.remaining(now), entry.data.duration)
    }

    /// Drop the toast once its deadline has passed. Persistent toasts have
    /// no deadline and never expire here.
    pub fn expire(&mut self, now: Instant) -> bool {
        if self
            .current
            .as_ref()
            .is_some_and(|toast| toast.until.is_some_and(|deadline| now >= deadline))
        {
            self.clear();
            true
        } else {
            false
        }
    }

    /// Clear the current toast immediately.
    pub fn clear(&mut self) {
        self.hovered = false;
        self.suspended_remaining = None;
        if self.current.take().is_some() {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn current(&self) -> Option<&ToastEntry> {
        self.current.as_ref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
}

/// How far the toast has appeared: 0 away, 1 in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastPresence {
    state: crate::osd::PresenceState,
}

impl ToastPresence {
    pub fn entering(now: Instant) -> Self {
        Self {
            state: crate::osd::PresenceState::entering(now),
        }
    }

    /// A presence already resting fully visible, for a restored card.
    pub fn visible(now: Instant) -> Self {
        Self {
            state: crate::osd::PresenceState::visible(now),
        }
    }

    pub fn at(&self, now: Instant, duration: Duration) -> f32 {
        self.state.at(now, duration)
    }

    pub fn turn(&mut self, target: f32, now: Instant, duration: Duration) {
        self.state.turn(target, now, duration);
    }

    pub fn target(&self) -> f32 {
        self.state.target()
    }

    pub fn leaving(&self) -> bool {
        self.state.leaving()
    }
}

/// Direction a toast slides in from (and exits toward).
///
/// The hosting application chooses the direction matching where it anchors
/// the toast surface on screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ToastDirection {
    /// Slide in from the right edge (default).
    #[default]
    FromRight,

    /// Slide in from the left edge.
    FromLeft,

    /// Slide up from the bottom edge.
    FromBottom,

    /// Slide down from the top edge.
    FromTop,
}

/// Offset and opacity for the toast card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastPose {
    pub offset_x: f32,
    pub offset_y: f32,
    pub opacity: f32,
}

/// Dismiss and timeout motion from the motion tokens.
#[derive(Clone, Copy, Debug)]
pub struct ToastMotion {
    pub duration: Duration,
    pub reduced: bool,
    pub enter: CubicBezier,
    pub leave: CubicBezier,
    pub direction: ToastDirection,
}

impl ToastMotion {
    pub fn new(tokens: &Tokens) -> Self {
        let motion = tokens.motion;
        let reduced = tokens.preferences().reduced_motion;
        Self {
            duration: if reduced {
                motion.reduced
            } else {
                motion.durations.small
            },
            reduced,
            enter: motion.ease_out,
            leave: motion.ease_in_out,
            direction: ToastDirection::default(),
        }
    }

    /// Set the slide direction supplied by the hosting application.
    pub fn with_direction(mut self, direction: ToastDirection) -> Self {
        self.direction = direction;
        self
    }

    /// The toast slides along [`Self::direction`] and fades; under reduced
    /// motion it crossfades in place.
    pub fn pose(&self, presence: f32, leaving: bool, travel: f32) -> ToastPose {
        if self.reduced {
            return ToastPose {
                offset_x: 0.,
                offset_y: 0.,
                opacity: presence,
            };
        }
        let ease = if leaving { self.leave } else { self.enter };
        let offset = travel * (1. - ease.ease(presence));
        let (offset_x, offset_y) = match self.direction {
            ToastDirection::FromRight => (offset, 0.),
            ToastDirection::FromLeft => (-offset, 0.),
            ToastDirection::FromBottom => (0., offset),
            ToastDirection::FromTop => (0., -offset),
        };
        ToastPose {
            offset_x,
            offset_y,
            opacity: presence,
        }
    }
}

/// Fraction of remaining toast duration in `0.0..=1.0`, or `None` for
/// persistent or zero-duration toasts.
pub fn countdown_coverage(remaining: Option<Duration>, total: Option<Duration>) -> Option<f32> {
    let (rem, total) = (remaining?, total?);
    if total.is_zero() {
        return None;
    }
    Some((rem.as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0))
}

/// Clamp `coverage` to `0.0..=1.0`; under reduced motion, snap upward in
/// discrete 10% steps while preserving exact `0.0`.
pub fn step_coverage(coverage: f32, reduced_motion: bool) -> f32 {
    let clamped = coverage.clamp(0.0, 1.0);
    if reduced_motion && clamped > 0.0 {
        (clamped * 10.0).ceil() / 10.0
    } else {
        clamped
    }
}

/// Contrast-resolved colors for the toast countdown accent wash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CountdownPalette {
    pub wash: Rgba,
    pub ink: Rgba,
    pub muted: Rgba,
}

fn color_with_alpha(color: Color, alpha: f32) -> Color {
    Color::from_rgba(
        color.red as f32 / 255.0,
        color.green as f32 / 255.0,
        color.blue as f32 / 255.0,
        alpha.clamp(0.0, 1.0),
    )
}

fn min_contrast_over(ink: Color, surfaces: &[Color]) -> f64 {
    surfaces
        .iter()
        .map(|surface| ink.contrast_ratio(*surface))
        .fold(f64::INFINITY, f64::min)
}

/// Resolve the translucent accent wash and text colors for a toast countdown
/// wipe so ink and muted text keep at least [`MIN_TEXT_CONTRAST`] (4.5:1) over
/// worst-case dark/light backdrops.
pub fn resolve_countdown_wash(tokens: &Tokens) -> CountdownPalette {
    let (frost_rgba, ink_rgba, muted_rgba) = materials::frost_palette(tokens);
    let frost = materials::to_color(frost_rgba);
    let ink = materials::to_color(ink_rgba);
    let muted = materials::to_color(muted_rgba);
    let accent = tokens.accent;
    let hc = tokens.preferences().high_contrast;

    let bases: Vec<Color> = if tokens.uses_solid_fallbacks() {
        vec![frost]
    } else {
        vec![
            frost.over(Color::from_rgb(0x18, 0x1D, 0x21)),
            frost.over(Color::from_rgb(0xF5, 0xF7, 0xF9)),
        ]
    };

    let target_alpha = if hc { 0.36_f32 } else { 0.24_f32 };
    let min_alpha = 0.06_f32;
    let blended = |alpha: f32| -> Vec<Color> {
        let wash = color_with_alpha(accent, alpha);
        bases.iter().map(|base| wash.over(*base)).collect()
    };

    let chosen_alpha = if min_contrast_over(ink, &blended(target_alpha)) >= MIN_TEXT_CONTRAST {
        target_alpha
    } else if min_contrast_over(ink, &blended(min_alpha)) >= MIN_TEXT_CONTRAST {
        let mut lo = min_alpha;
        let mut hi = target_alpha;
        for _ in 0..16 {
            let mid = (lo + hi) * 0.5;
            if min_contrast_over(ink, &blended(mid)) >= MIN_TEXT_CONTRAST {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    } else {
        if hc { 0.28_f32 } else { 0.14_f32 }
    };

    let surfaces = blended(chosen_alpha);
    let resolved_ink = if min_contrast_over(ink, &surfaces) >= MIN_TEXT_CONTRAST {
        ink
    } else {
        [
            tokens.colors.ink,
            tokens.colors.ink_inverse,
            tokens.accent_ink,
            Color::black(),
            Color::white(),
        ]
        .into_iter()
        .max_by(|a, b| {
            min_contrast_over(*a, &surfaces).total_cmp(&min_contrast_over(*b, &surfaces))
        })
        .unwrap_or(ink)
    };

    let resolved_muted = if min_contrast_over(muted, &surfaces) >= MIN_TEXT_CONTRAST {
        muted
    } else {
        resolved_ink
    };

    CountdownPalette {
        wash: materials::to_rgba(color_with_alpha(accent, chosen_alpha)),
        ink: materials::to_rgba(resolved_ink),
        muted: materials::to_rgba(resolved_muted),
    }
}

/// Render the notification card with an optional countdown accent wash wipe
/// (`coverage` in `0.0..=1.0`) and pointer hover callback.
///
/// `on_open` activates the body default action or opens the notification's
/// target; `on_action` receives the action key; `on_dismiss` closes the card;
/// `on_hover` reports pointer enter/leave for hover-hold.
#[expect(
    clippy::too_many_arguments,
    reason = "toast data, coverage, tokens, context and callbacks are explicit inputs"
)]
pub fn toast_card(
    data: &ToastData,
    coverage: Option<f32>,
    tokens: &Tokens,
    cx: &App,
    on_open: impl Fn(&mut Window, &mut App) + 'static,
    on_action: impl Fn(&str, &mut Window, &mut App) + 'static,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
    on_hover: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let prefs = tokens.preferences();
    let (_, base_ink, base_muted) = materials::frost_palette(tokens);
    let palette = coverage.map(|_| resolve_countdown_wash(tokens));
    let (ink, muted) = palette
        .map(|p| (p.ink, p.muted))
        .unwrap_or((base_ink, base_muted));
    let on_open = Rc::new(on_open);
    let on_action = Rc::new(on_action);
    let on_dismiss = Rc::new(on_dismiss);
    let stepped_cov = coverage
        .map(|raw| step_coverage(raw, prefs.reduced_motion))
        .filter(|cov| *cov > 0.0);
    let mut card = div()
        .id("notification-toast")
        .role(Role::Alert)
        .aria_label(format!("{}: {}", data.app, data.summary))
        .relative()
        .size_full()
        .rounded(px(tokens.radii.container))
        .overflow_hidden()
        .on_hover(move |hovered, window, cx| on_hover(*hovered, window, cx))
        .child(crate::theme::compositor::surface_hint(
            tokens.radii.container,
            crate::theme::SurfaceTag::Frost,
            prefs,
        ))
        .p_3()
        .flex()
        .items_start()
        .gap_2()
        .text_color(ink)
        .text_size(px(materials::BODY_SIZE))
        .font(materials::ui_font(cx));
    if let (Some(cov), Some(p)) = (stepped_cov, palette) {
        card = card.child(
            div()
                .debug_selector(|| "notification-toast-countdown".to_owned())
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(relative(cov))
                .bg(p.wash),
        );
        if prefs.high_contrast {
            card = card.child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .h(px(2.))
                    .w(relative(cov))
                    .bg(materials::to_rgba(tokens.accent)),
            );
        }
    }
    let actions = div()
        .debug_selector(|| "notification-toast-actions".to_owned())
        .flex_none()
        .flex()
        .gap_1()
        .children(data.visible_actions().map(|action| {
            let on_action = on_action.clone();
            let key = action.key.clone();
            div().flex_1().min_w(px(0.)).child(pebble::button(
                format!("toast-action-{key}"),
                action.label.clone(),
                div().truncate().child(action.label.clone()),
                None,
                true,
                tokens,
                move |_, window, cx| on_action(&key, window, cx),
            ))
        }));
    let body = div()
        .debug_selector(|| "notification-toast-body".to_owned())
        .line_clamp(BODY_LINES)
        .text_ellipsis()
        .child(data.body.clone());
    let open = on_open.clone();
    let toast = card
        .child(div().pt(px(3.)).child(render_icon(IconName::Bell, ink)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .flex_col()
                .gap(px(tokens.spacing.scale[2]))
                .child(
                    controls::block_panel_press(div().id("notification-toast-open"))
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(muted)
                                .truncate()
                                .child(data.app.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(data.summary.clone()),
                        )
                        .when(!data.body.is_empty(), |card| card.child(body))
                        .on_click(move |_, window, cx| open(window, cx))
                        .flex_1()
                        .min_h(px(0.)),
                )
                .when(data.visible_actions().next().is_some(), |column| {
                    column.child(actions)
                }),
        )
        .child(crate::button::icon_button(
            "notification-toast-close",
            "Dismiss notification card",
            render_icon(IconName::X, ink),
            None,
            true,
            tokens,
            move |_, window, cx| on_dismiss(window, cx),
        ));

    crate::theme::compositor::chrome_layer(toast).into_any_element()
}

/// One frame to paint on a host-supplied toast surface.
pub struct ToastFrame<'a> {
    pub data: &'a ToastData,
    pub pose: ToastPose,
    /// Remaining countdown coverage in `0.0..=1.0`, or `None` for no wipe.
    pub coverage: Option<f32>,
}

impl<'a> ToastFrame<'a> {
    pub fn new(data: &'a ToastData, pose: ToastPose) -> Self {
        Self {
            data,
            pose,
            coverage: None,
        }
    }

    pub fn with_coverage(mut self, coverage: Option<f32>) -> Self {
        self.coverage = coverage;
        self
    }
}

/// Renderer for the toast card with Meniscus slide/fade motion on a
/// host-supplied surface.
///
/// The host owns the window or layer surface, its lifecycle, timeout driving
/// and input routing. Meniscus renders the card at the resolved pose;
/// [`toast_card`] is available directly for in-window hosts that pass countdown
/// coverage and hover callbacks.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ToastRenderer;

impl ToastRenderer {
    pub fn new() -> Self {
        Self
    }

    /// Render one toast frame with pointer hover forwarding. The element fills
    /// `ToastLayout::surface`.
    #[expect(
        clippy::too_many_arguments,
        reason = "frame, tokens, context and callbacks are explicit inputs"
    )]
    pub fn render(
        &mut self,
        frame: ToastFrame<'_>,
        tokens: &Tokens,
        cx: &App,
        on_open: impl Fn(&mut Window, &mut App) + 'static,
        on_action: impl Fn(&str, &mut Window, &mut App) + 'static,
        on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
        on_hover: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let ToastFrame {
            data,
            pose,
            coverage,
        } = frame;
        let layout = ToastLayout::new(data, tokens);
        let (frost, _, _) = materials::frost_palette(tokens);
        let card = toast_card(
            data, coverage, tokens, cx, on_open, on_action, on_dismiss, on_hover,
        );
        div()
            .relative()
            .w(layout.surface.width)
            .h(layout.surface.height)
            .font(materials::ui_font(cx))
            .child(
                div()
                    .absolute()
                    .left(px(f32::from(layout.card.left()) + pose.offset_x))
                    .top(px(f32::from(layout.card.top()) + pose.offset_y))
                    .w(layout.card.size.width)
                    .h(layout.card.size.height)
                    .opacity(pose.opacity)
                    .rounded(px(tokens.radii.container))
                    .child(materials::sea_glass_surface_layer(
                        frost,
                        tokens.radii.container,
                        tokens,
                    ))
                    .child(card),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;

    #[test]
    fn test_ui_toast_presenter_deadlines_and_replacement() -> Result<()> {
        let start = Instant::now();
        let mut presenter = ToastPresenter::default();
        let data = ToastData {
            app: "Editor".into(),
            summary: "Saved".into(),
            ..ToastData::default()
        };
        presenter.present(data.clone(), 1, start);
        assert_eq!(presenter.current().map(|entry| entry.version), Some(1));
        let first = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("deadline")?;
        presenter.present(data, 2, start + Duration::from_millis(2));
        let second = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("deadline")?;
        assert!(second > first);
        assert!(!presenter.expire(first));
        assert_eq!(presenter.current().map(|entry| entry.version), Some(2));
        assert!(presenter.expire(second));
        assert!(presenter.current().is_none());
        Ok(())
    }

    #[test]
    fn test_ui_toast_presenter_persistent_never_expires_and_timed_expires() -> Result<()> {
        let start = Instant::now();
        let mut presenter = ToastPresenter::default();

        let persistent = ToastData {
            app: "Editor".into(),
            summary: "Still open".into(),
            ..ToastData::default()
        }
        .persistent();
        assert!(persistent.is_persistent());
        assert_eq!(persistent.duration, None);
        presenter.present(persistent, 1, start);
        assert_eq!(presenter.current().and_then(|entry| entry.until), None);
        assert!(!presenter.expire(start + Duration::from_secs(60 * 60)));
        assert_eq!(presenter.current().map(|entry| entry.version), Some(1));
        presenter.clear();
        assert!(presenter.current().is_none());

        let timed = ToastData {
            app: "Editor".into(),
            summary: "Saved".into(),
            ..ToastData::default()
        }
        .with_duration(Some(Duration::from_secs(2)));
        assert!(!timed.is_persistent());
        presenter.present(timed, 2, start);
        let deadline = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("deadline")?;
        assert_eq!(deadline, start + Duration::from_secs(2));
        assert!(!presenter.expire(deadline - Duration::from_millis(1)));
        assert!(presenter.expire(deadline));
        assert!(presenter.current().is_none());

        // The default duration is unchanged.
        assert_eq!(ToastData::default().duration, Some(TOAST_DURATION));
        Ok(())
    }

    #[test]
    fn test_ui_toast_height_and_visible_actions() -> Result<()> {
        let tokens = Tokens::default();
        let mut data = ToastData {
            app: "Editor".into(),
            summary: "Unsaved".into(),
            body: "Changes".into(),
            actions: vec![
                ToastAction {
                    key: "default".into(),
                    label: "Open".into(),
                },
                ToastAction {
                    key: "save".into(),
                    label: "Save".into(),
                },
            ],
            ..Default::default()
        };
        assert_eq!(data.visible_actions().count(), 1);
        assert_eq!(
            toast_height(&data, &tokens),
            TOAST_HEIGHT + tokens.controls.target + tokens.spacing.scale[2]
        );
        data.actions.retain(|action| action.key == "default");
        assert_eq!(toast_height(&data, &tokens), TOAST_HEIGHT);
        Ok(())
    }

    #[test]
    fn test_ui_toast_motion_slides_and_reduced_motion_crossfades() -> Result<()> {
        let tokens = Tokens::default();
        let motion = ToastMotion::new(&tokens);
        let start = Instant::now();
        let mut presence = ToastPresence::entering(start);
        assert_eq!(presence.at(start, motion.duration), 0.);
        assert_eq!(
            motion.pose(0., false, 12.),
            ToastPose {
                offset_x: 12.,
                offset_y: 0.,
                opacity: 0.
            }
        );
        presence.turn(0., start + motion.duration / 2, motion.duration);
        assert!(presence.leaving());
        let mut prefs = tokens.preferences();
        prefs.reduced_motion = true;
        let reduced = Tokens::new(crate::theme::Meniscus::default(), prefs);
        let motion = ToastMotion::new(&reduced);
        assert_eq!(
            motion.pose(0.5, true, 12.),
            ToastPose {
                offset_x: 0.,
                offset_y: 0.,
                opacity: 0.5
            }
        );
        // App-supplied slide directions map travel to the matching axis/sign.
        for (direction, expected_x, expected_y) in [
            (ToastDirection::FromRight, 12., 0.),
            (ToastDirection::FromLeft, -12., 0.),
            (ToastDirection::FromBottom, 0., 12.),
            (ToastDirection::FromTop, 0., -12.),
        ] {
            let dir_motion = ToastMotion::new(&tokens).with_direction(direction);
            assert_eq!(
                dir_motion.pose(0., false, 12.),
                ToastPose {
                    offset_x: expected_x,
                    offset_y: expected_y,
                    opacity: 0.
                }
            );
            assert_eq!(
                ToastMotion::new(&reduced)
                    .with_direction(direction)
                    .pose(0.5, true, 12.),
                ToastPose {
                    offset_x: 0.,
                    offset_y: 0.,
                    opacity: 0.5
                }
            );
        }
        Ok(())
    }

    #[test]
    fn test_ui_toast_renderer_entrance_exit_timeout_replacement_and_reduced_motion() -> Result<()> {
        let tokens = Tokens::default();
        let motion = ToastMotion::new(&tokens);
        let start = Instant::now();
        let data = ToastData {
            app: "Editor".into(),
            summary: "Saved".into(),
            ..ToastData::default()
        };

        // Entrance moves in from the right and fades in.
        let presence = ToastPresence::entering(start);
        let entering = motion.pose(presence.at(start, motion.duration), false, 12.);
        assert_eq!(
            entering,
            ToastPose {
                offset_x: 12.,
                offset_y: 0.,
                opacity: 0.
            }
        );
        let settled = motion.pose(
            presence.at(start + motion.duration, motion.duration),
            false,
            12.,
        );
        assert_eq!(
            settled,
            ToastPose {
                offset_x: 0.,
                offset_y: 0.,
                opacity: 1.
            }
        );

        // Dismissal reverses from the current presence.
        let mut leaving = ToastPresence::entering(start);
        let halfway = start + motion.duration / 2;
        leaving.turn(0., halfway, motion.duration);
        let exit = motion.pose(leaving.at(halfway, motion.duration), true, 12.);
        assert!(exit.offset_x > 0. && exit.offset_x < 12.);
        assert!(exit.opacity > 0. && exit.opacity < 1.);

        // Timeout expiry clears the presenter and drives a leaving presence.
        let mut presenter = ToastPresenter::default();
        presenter.present(data.clone(), 1, start);
        let deadline = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("deadline")?;
        assert!(!presenter.expire(deadline - Duration::from_millis(1)));
        assert!(presenter.expire(deadline));
        assert!(presenter.current().is_none());

        // Replacement updates the version and deadline without letting the old
        // deadline clear the new card.
        presenter.present(data.clone(), 2, start);
        let first = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("deadline")?;
        presenter.present(data, 3, start + Duration::from_millis(10));
        assert_eq!(presenter.current().map(|entry| entry.version), Some(3));
        assert!(!presenter.expire(first));
        assert!(presenter.current().is_some());

        // Reduced motion crossfades in place without horizontal travel.
        let reduced_tokens = Tokens::new(
            crate::theme::Meniscus::default(),
            crate::theme::Preferences {
                reduced_motion: true,
                compositor_blur: crate::theme::BlurCapability::Supported,
                ..crate::theme::Preferences::default()
            },
        );
        let reduced = ToastMotion::new(&reduced_tokens);
        assert_eq!(
            reduced.pose(0.5, true, 12.),
            ToastPose {
                offset_x: 0.,
                offset_y: 0.,
                opacity: 0.5
            }
        );
        Ok(())
    }

    #[gpui::test]
    fn test_ui_toast_renderer_paints_card_at_pose(cx: &mut gpui::TestAppContext) {
        struct ToastView {
            pose: ToastPose,
        }
        impl gpui::Render for ToastView {
            fn render(
                &mut self,
                _window: &mut Window,
                cx: &mut gpui::Context<Self>,
            ) -> impl IntoElement {
                let tokens = Tokens::default();
                let data = ToastData {
                    app: "Editor".into(),
                    summary: "Saved".into(),
                    body: "All changes were written to disk.".into(),
                    actions: vec![ToastAction {
                        key: "later".into(),
                        label: "Later".into(),
                    }],
                    ..Default::default()
                };
                let mut renderer = ToastRenderer::new();
                div().w(px(TOAST_WIDTH)).h(px(200.)).child(renderer.render(
                    ToastFrame {
                        data: &data,
                        pose: self.pose,
                        coverage: Some(0.6),
                    },
                    &tokens,
                    cx,
                    |_, _| {},
                    |_, _, _| {},
                    |_, _| {},
                    |_, _, _| {},
                ))
            }
        }
        let window = cx.add_window(|_, _| ToastView {
            pose: ToastPose {
                offset_x: 12.,
                offset_y: 0.,
                opacity: 0.5,
            },
        });
        let result = window.update(cx, |_, window, _| {
            assert!(!window.painted_quads().is_empty());
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[gpui::test]
    fn test_ui_toast_countdown_wash_quad_presence(cx: &mut gpui::TestAppContext) {
        struct ToastView {
            coverage: Option<f32>,
        }
        impl gpui::Render for ToastView {
            fn render(
                &mut self,
                _window: &mut Window,
                cx: &mut gpui::Context<Self>,
            ) -> impl IntoElement {
                let tokens = Tokens::default();
                let data = ToastData::default();
                let mut renderer = ToastRenderer::new();
                div().w(px(TOAST_WIDTH)).h(px(200.)).child(renderer.render(
                    ToastFrame {
                        data: &data,
                        pose: ToastPose {
                            offset_x: 0.,
                            offset_y: 0.,
                            opacity: 1.,
                        },
                        coverage: self.coverage,
                    },
                    &tokens,
                    cx,
                    |_, _| {},
                    |_, _, _| {},
                    |_, _| {},
                    |_, _, _| {},
                ))
            }
        }
        let with_wash = cx.add_window(|_, _| ToastView {
            coverage: Some(0.6),
        });
        let without_wash = cx.add_window(|_, _| ToastView { coverage: None });
        let mut with_count = 0usize;
        let mut without_count = 0usize;
        assert!(
            with_wash
                .update(cx, |_, window, _| {
                    with_count = window.painted_quads().len();
                })
                .is_ok()
        );
        assert!(
            without_wash
                .update(cx, |_, window, _| {
                    without_count = window.painted_quads().len();
                })
                .is_ok()
        );
        assert!(
            with_count > without_count,
            "countdown wash should paint an extra quad (with={with_count}, without={without_count})"
        );
    }

    #[test]
    fn test_ui_toast_layout_and_action_sizes() -> Result<()> {
        let tokens = Tokens::default();
        let mut data = ToastData {
            app: "Editor".into(),
            summary: "Saved".into(),
            ..ToastData::default()
        };
        let plain = ToastLayout::new(&data, &tokens);
        assert_eq!(plain.card.size.width, px(TOAST_WIDTH));
        assert_eq!(plain.card.size.height, px(TOAST_HEIGHT));
        assert_eq!(plain.surface, plain.card.size);
        assert_eq!(ToastRenderer::new(), ToastRenderer);

        data.actions = vec![
            ToastAction {
                key: "default".into(),
                label: "Open".into(),
            },
            ToastAction {
                key: "later".into(),
                label: "Later".into(),
            },
            ToastAction {
                key: "extra".into(),
                label: "Extra".into(),
            },
        ];
        let with_actions = ToastLayout::new(&data, &tokens);
        assert_eq!(data.visible_actions().count(), 2);
        assert_eq!(
            with_actions.card.size.height,
            px(TOAST_HEIGHT + tokens.controls.target + tokens.spacing.scale[2])
        );
        Ok(())
    }

    #[test]
    fn test_ui_toast_presenter_hover_suspend_and_resume_with_grace() -> Result<()> {
        let start = Instant::now();
        let mut presenter = ToastPresenter::default();
        let data = ToastData {
            app: "Editor".into(),
            summary: "Saved".into(),
            ..ToastData::default()
        };
        presenter.present(data, 1, start);
        let initial_rev = presenter.revision();
        let original_deadline = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("deadline")?;

        // Hover 4s in (1s remaining < TOAST_RESUME_GRACE).
        let hover_at = start + Duration::from_secs(4);
        presenter.set_hovered(true, hover_at);
        assert!(presenter.is_hovered());
        assert_eq!(presenter.revision(), initial_rev);
        assert_eq!(presenter.current().and_then(|entry| entry.until), None);
        assert!(!presenter.expire(original_deadline + Duration::from_secs(10)));
        assert_eq!(
            presenter.remaining(hover_at + Duration::from_secs(10)),
            Some(Duration::from_secs(1))
        );

        // Leave hover: minimum 1.5s grace applies.
        let leave_at = hover_at + Duration::from_secs(3);
        presenter.set_hovered(false, leave_at);
        assert!(!presenter.is_hovered());
        let resumed_deadline = presenter
            .current()
            .and_then(|entry| entry.until)
            .ok_or("resumed deadline")?;
        assert_eq!(resumed_deadline, leave_at + TOAST_RESUME_GRACE);
        assert!(!presenter.expire(resumed_deadline - Duration::from_millis(1)));
        assert!(presenter.expire(resumed_deadline));
        assert!(presenter.current().is_none());

        // Hover early (4s remaining > TOAST_RESUME_GRACE): preserves longer remaining.
        let timed = ToastData {
            app: "Editor".into(),
            summary: "Long".into(),
            ..ToastData::default()
        };
        presenter.present(timed, 2, start);
        presenter.set_hovered(true, start + Duration::from_secs(1));
        let leave_early = start + Duration::from_secs(2);
        presenter.set_hovered(false, leave_early);
        assert_eq!(
            presenter.current().and_then(|entry| entry.until),
            Some(leave_early + Duration::from_secs(4))
        );
        Ok(())
    }

    #[test]
    fn test_ui_toast_presenter_replace_while_hovered_and_persistent() -> Result<()> {
        let start = Instant::now();
        let mut presenter = ToastPresenter::default();
        let first = ToastData {
            app: "Editor".into(),
            summary: "First".into(),
            ..ToastData::default()
        };
        presenter.present(first, 1, start);
        presenter.set_hovered(true, start + Duration::from_secs(3));
        assert_eq!(
            presenter.remaining(start + Duration::from_secs(3)),
            Some(Duration::from_secs(2))
        );

        // Replacing while hovered stays held with full duration suspended.
        let second = ToastData {
            app: "Editor".into(),
            summary: "Second".into(),
            ..ToastData::default()
        }
        .with_duration(Some(Duration::from_secs(4)));
        presenter.present(second, 2, start + Duration::from_secs(4));
        assert!(presenter.is_hovered());
        assert_eq!(presenter.current().and_then(|entry| entry.until), None);
        assert_eq!(
            presenter.remaining(start + Duration::from_secs(10)),
            Some(Duration::from_secs(4))
        );
        assert_eq!(
            presenter.countdown_coverage(start + Duration::from_secs(10)),
            Some(1.0)
        );

        // Persistent toast is unaffected by hover.
        let persistent = ToastData {
            app: "Editor".into(),
            summary: "Sticky".into(),
            ..ToastData::default()
        }
        .persistent();
        presenter.present(persistent, 3, start);
        presenter.set_hovered(true, start + Duration::from_secs(1));
        presenter.set_hovered(false, start + Duration::from_secs(2));
        assert_eq!(presenter.current().and_then(|entry| entry.until), None);
        assert_eq!(presenter.remaining(start + Duration::from_secs(2)), None);
        assert_eq!(
            presenter.countdown_coverage(start + Duration::from_secs(2)),
            None
        );
        Ok(())
    }

    #[test]
    fn test_ui_toast_countdown_coverage_freeze_resume_and_reduced_motion() -> Result<()> {
        assert_eq!(countdown_coverage(None, Some(Duration::from_secs(5))), None);
        assert_eq!(countdown_coverage(Some(Duration::from_secs(2)), None), None);
        assert_eq!(
            countdown_coverage(Some(Duration::from_secs(2)), Some(Duration::ZERO)),
            None
        );
        assert_eq!(
            countdown_coverage(Some(Duration::from_secs(10)), Some(Duration::from_secs(5))),
            Some(1.0)
        );
        assert_eq!(
            countdown_coverage(Some(Duration::ZERO), Some(Duration::from_secs(5))),
            Some(0.0)
        );
        let half = countdown_coverage(
            Some(Duration::from_millis(2500)),
            Some(Duration::from_secs(5)),
        )
        .ok_or("half coverage")?;
        assert!((half - 0.5).abs() < 1e-5);

        // Discrete 10% steps under reduced motion, preserving exact 0.0.
        assert_eq!(step_coverage(0.0, true), 0.0);
        assert!((step_coverage(0.01, true) - 0.1).abs() < 1e-5);
        assert!((step_coverage(0.43, true) - 0.5).abs() < 1e-5);
        assert!((step_coverage(1.2, true) - 1.0).abs() < 1e-5);
        assert!((step_coverage(0.43, false) - 0.43).abs() < 1e-5);

        // Presenter coverage freezes while hovered and restarts on replacement.
        let start = Instant::now();
        let mut presenter = ToastPresenter::default();
        presenter.present(ToastData::default(), 1, start);
        presenter.set_hovered(true, start + Duration::from_millis(2500));
        let frozen_a = presenter
            .countdown_coverage(start + Duration::from_secs(3))
            .ok_or("frozen coverage")?;
        let frozen_b = presenter
            .countdown_coverage(start + Duration::from_secs(8))
            .ok_or("frozen coverage later")?;
        assert!((frozen_a - 0.5).abs() < 1e-4);
        assert_eq!(frozen_a, frozen_b);
        presenter.present(ToastData::default(), 2, start + Duration::from_secs(9));
        assert_eq!(
            presenter.countdown_coverage(start + Duration::from_secs(9)),
            Some(1.0)
        );
        Ok(())
    }

    #[test]
    fn test_ui_toast_countdown_wash_keeps_contrast() -> Result<()> {
        let cases = [
            ("default", Tokens::default()),
            (
                "high_contrast",
                Tokens::new(
                    crate::theme::Meniscus::default(),
                    crate::theme::Preferences {
                        high_contrast: true,
                        ..crate::theme::Preferences::default()
                    },
                ),
            ),
            (
                "dark_theme",
                Tokens::new(
                    crate::theme::Meniscus::default(),
                    crate::theme::Preferences {
                        dark: true,
                        ..crate::theme::Preferences::default()
                    },
                ),
            ),
            (
                "dark_high_contrast",
                Tokens::new(
                    crate::theme::Meniscus::default(),
                    crate::theme::Preferences {
                        dark: true,
                        high_contrast: true,
                        ..crate::theme::Preferences::default()
                    },
                ),
            ),
            (
                "opaque_fallback",
                Tokens::new(
                    crate::theme::Meniscus::default(),
                    crate::theme::Preferences {
                        compositor_blur: crate::theme::BlurCapability::Unsupported,
                        ..crate::theme::Preferences::default()
                    },
                ),
            ),
        ];
        for (label, tokens) in cases {
            let palette = resolve_countdown_wash(&tokens);
            let (frost_rgba, _, _) = materials::frost_palette(&tokens);
            let frost = materials::to_color(frost_rgba);
            let wash = materials::to_color(palette.wash);
            let ink = materials::to_color(palette.ink);
            let muted = materials::to_color(palette.muted);
            let surfaces = if tokens.uses_solid_fallbacks() {
                vec![wash.over(frost)]
            } else {
                vec![
                    wash.over(frost.over(Color::from_rgb(0x18, 0x1D, 0x21))),
                    wash.over(frost.over(Color::from_rgb(0xF5, 0xF7, 0xF9))),
                ]
            };
            for surface in surfaces {
                assert!(
                    ink.contrast_ratio(surface) >= MIN_TEXT_CONTRAST,
                    "{label}: ink contrast {:.2}",
                    ink.contrast_ratio(surface)
                );
                assert!(
                    muted.contrast_ratio(surface) >= MIN_TEXT_CONTRAST,
                    "{label}: muted contrast {:.2}",
                    muted.contrast_ratio(surface)
                );
            }
        }
        Ok(())
    }
}
