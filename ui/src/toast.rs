//! Notification toast presenter, layout and frost card.
//!
//! Meniscus owns the notification card layout, two-line body clamp,
//! optional action buttons, dismiss/timeout motion and accessibility. The
//! application supplies the notification data and the host surface. Domain
//! notification transport, targeting and history stay in the application.
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, FontWeight, Role, Window, div, prelude::*, px};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::{ControlState, CubicBezier, Tokens, controls, materials};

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
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ToastData {
    pub app: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<ToastAction>,
}

impl ToastData {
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

/// A currently presented toast.
#[derive(Clone, Debug)]
pub struct ToastEntry {
    pub data: ToastData,
    pub version: u64,
    pub until: Instant,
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
        self.current = Some(ToastEntry {
            data,
            version,
            until: now + TOAST_DURATION,
        });
        self.revision = self.revision.wrapping_add(1);
    }

    /// Drop the toast once its deadline has passed.
    pub fn expire(&mut self, now: Instant) -> bool {
        if self
            .current
            .as_ref()
            .is_some_and(|toast| now >= toast.until)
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
    from: f32,
    target: f32,
    started: Instant,
}

impl ToastPresence {
    pub fn entering(now: Instant) -> Self {
        Self {
            from: 0.,
            target: 1.,
            started: now,
        }
    }

    pub fn at(&self, now: Instant, duration: Duration) -> f32 {
        let distance = (self.target - self.from).abs();
        let full = duration.as_secs_f32() * distance;
        if full <= 0. {
            return self.target;
        }
        let elapsed = now.saturating_duration_since(self.started).as_secs_f32();
        self.from + (self.target - self.from) * (elapsed / full).min(1.)
    }

    pub fn turn(&mut self, target: f32, now: Instant, duration: Duration) {
        if self.target != target {
            *self = Self {
                from: self.at(now, duration),
                target,
                started: now,
            };
        }
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn leaving(&self) -> bool {
        self.target == 0.
    }
}

/// Offset and opacity for the toast card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastPose {
    pub offset_x: f32,
    pub opacity: f32,
}

/// Dismiss and timeout motion from the motion tokens.
#[derive(Clone, Copy, Debug)]
pub struct ToastMotion {
    pub duration: Duration,
    pub reduced: bool,
    pub enter: CubicBezier,
    pub leave: CubicBezier,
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
        }
    }

    /// The toast slides in from the right and fades; under reduced motion it
    /// crossfades in place.
    pub fn pose(&self, presence: f32, leaving: bool, travel: f32) -> ToastPose {
        if self.reduced {
            return ToastPose {
                offset_x: 0.,
                opacity: presence,
            };
        }
        let ease = if leaving { self.leave } else { self.enter };
        ToastPose {
            offset_x: travel * (1. - ease.ease(presence)),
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
        .size_full()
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
            controls::projective_press(
                controls::projective_ghost(
                    format!("toast-action-{key}"),
                    tokens,
                    ControlState::Resting,
                )
                .min_w(px(0.))
                .flex_1()
                .role(Role::Button)
                .aria_label(action.label.clone())
                .on_click(move |_, window, cx| on_action(&key, window, cx))
                .child(controls::press_content(
                    div().truncate().child(action.label.clone()),
                    tokens,
                )),
                tokens,
            )
        }));
    let body = div()
        .debug_selector(|| "notification-toast-body".to_owned())
        .line_clamp(BODY_LINES)
        .text_ellipsis()
        .child(data.body.clone());
    let open = on_open.clone();
    card.child(div().pt(px(3.)).child(render_icon(IconName::Bell, ink)))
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
        .child(controls::projective_press(
            controls::projective_ghost("notification-toast-close", tokens, ControlState::Resting)
                .role(Role::Button)
                .aria_label("Dismiss notification card")
                .on_click(move |_, window, cx| on_dismiss(window, cx))
                .child(controls::press_content(
                    render_icon(IconName::X, ink),
                    tokens,
                )),
            tokens,
        ))
        .into_any_element()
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
            .map(|entry| entry.until)
            .ok_or("deadline")?;
        presenter.present(data, 2, start + Duration::from_millis(2));
        let second = presenter
            .current()
            .map(|entry| entry.until)
            .ok_or("deadline")?;
        assert!(second > first);
        assert!(!presenter.expire(first));
        assert_eq!(presenter.current().map(|entry| entry.version), Some(2));
        assert!(presenter.expire(second));
        assert!(presenter.current().is_none());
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
                opacity: 0.5
            }
        );
        Ok(())
    }
}
