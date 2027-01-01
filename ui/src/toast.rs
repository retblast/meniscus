//! Notification toast presenter, layout and frost card.
//!
//! Meniscus owns the notification card layout, two-line body clamp,
//! optional action buttons, dismiss/timeout motion and accessibility. The
//! application supplies the notification data and the host surface. Domain
//! notification transport, targeting and history stay in the application.
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, FontWeight, Pixels, Role, Size, Window, div, point, prelude::*, px,
    size,
};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::{CubicBezier, Tokens, controls, materials, pebble};

/// How long a toast stays on screen before timing out.
pub const TOAST_DURATION: Duration = Duration::from_secs(5);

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
}

impl ToastPresenter {
    /// Replace the current toast with `data`. Each toast carries its own
    /// deadline so an earlier timeout cannot clear a later replacement.
    pub fn present(&mut self, data: ToastData, version: u64, now: Instant) {
        let until = data.duration.map(|duration| now + duration);
        self.current = Some(ToastEntry {
            data,
            version,
            until,
        });
        self.revision = self.revision.wrapping_add(1);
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

/// Render the notification card. `on_open` activates the body default
/// action or opens the notification's target; `on_action` receives the
/// action key; `on_dismiss` closes the card.
pub fn toast_card(
    data: &ToastData,
    tokens: &Tokens,
    cx: &App,
    on_open: impl Fn(&mut Window, &mut App) + 'static,
    on_action: impl Fn(&str, &mut Window, &mut App) + 'static,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let (_, ink, muted) = materials::frost_palette(tokens);
    let on_open = Rc::new(on_open);
    let on_action = Rc::new(on_action);
    let on_dismiss = Rc::new(on_dismiss);
    let card = div()
        .id("notification-toast")
        .role(Role::Alert)
        .aria_label(format!("{}: {}", data.app, data.summary))
        .relative()
        .size_full()
        .child(crate::theme::compositor::surface_hint(
            tokens.radii.container,
            crate::theme::SurfaceTag::Frost,
            tokens.preferences(),
        ))
        .p_3()
        .flex()
        .items_start()
        .gap_2()
        .text_color(ink)
        .text_size(px(materials::BODY_SIZE))
        .font(materials::ui_font(cx));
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
}

/// Renderer for the toast card with Meniscus slide/fade motion on a
/// host-supplied surface.
///
/// The host owns the window or layer surface, its lifecycle, timeout driving
/// and input routing. Meniscus renders the card at the resolved pose and keeps
/// the static [`toast_card`] API available for simple in-window consumers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ToastRenderer;

impl ToastRenderer {
    pub fn new() -> Self {
        Self
    }

    /// Render one toast frame. The element fills `ToastLayout::surface`.
    pub fn render(
        &mut self,
        frame: ToastFrame<'_>,
        tokens: &Tokens,
        cx: &App,
        on_open: impl Fn(&mut Window, &mut App) + 'static,
        on_action: impl Fn(&str, &mut Window, &mut App) + 'static,
        on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let ToastFrame { data, pose } = frame;
        let layout = ToastLayout::new(data, tokens);
        let (frost, _, _) = materials::frost_palette(tokens);
        let card = toast_card(data, tokens, cx, on_open, on_action, on_dismiss);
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
                    },
                    &tokens,
                    cx,
                    |_, _| {},
                    |_, _, _| {},
                    |_, _| {},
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
}
