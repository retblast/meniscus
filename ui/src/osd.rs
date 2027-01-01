//! On-screen display presenter, layout and pill visuals.
//!
//! Meniscus owns the OSD presentation and timing: a single-line frost pill
//! under the top bar, the slide from behind the bar, replacement timing,
//! auto-dismiss and reduced-motion crossfade. The application supplies the
//! message, optional icon, tone and the host overlay surface. Failure wording
//! stays in the application, which passes its own sentence through an
//! [`OsdNotice`].
//!
//! The host creates the overlay surface, places it at the bar's output,
//! applies [`OsdLayout`] sizing and blur, and calls [`PillRenderer`] to paint
//! the pill. Meniscus does not create layer surfaces.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Context, IntoElement, Pixels, Role, SharedString, Size, TextRun,
    Window, WindowTextSystem, div, prelude::*, px, size,
};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::materials::FrostDepth;
use crate::theme::panel::{RefractionBackdrop, RefractionPaint};
use crate::theme::{Card, CubicBezier, Margin, Tokens, controls, materials};

/// How long an OSD notice stays on screen.
pub const OSD_DURATION: Duration = Duration::from_secs(2);

/// Width the OSD draws an icon at, in px.
pub const ICON_SIZE: f32 = 15.;

/// Semantic tone of an OSD notice.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum OsdTone {
    #[default]
    Neutral,
    Accent,
    Danger,
}

/// The content of one notice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OsdContent {
    Message(String),
    Level { label: String, percent: u8 },
}

/// One notice shown in the pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsdNotice {
    pub content: OsdContent,
    pub tone: OsdTone,
    pub icon: Option<IconName>,
}

impl OsdNotice {
    /// A neutral message notice.
    pub fn message(message: impl Into<String>) -> Self {
        Self {
            content: OsdContent::Message(message.into()),
            tone: OsdTone::Neutral,
            icon: None,
        }
    }

    /// A neutral level notice; `percent` is clamped to `0..=100`.
    pub fn level(label: impl Into<String>, percent: u8) -> Self {
        Self {
            content: OsdContent::Level {
                label: label.into(),
                percent: percent.min(100),
            },
            tone: OsdTone::Neutral,
            icon: None,
        }
    }

    /// A danger-tone failure sentence with the alert icon by default.
    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            content: OsdContent::Message(message.into()),
            tone: OsdTone::Danger,
            icon: Some(IconName::CircleAlert),
        }
    }

    pub fn tone(mut self, tone: OsdTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, icon: Option<IconName>) -> Self {
        self.icon = icon;
        self
    }

    /// The one line text the pill announces.
    pub fn text(&self) -> String {
        match &self.content {
            OsdContent::Message(message) => message.clone(),
            OsdContent::Level { label, percent } => format!("{label} {percent}%"),
        }
    }
}

/// Holds the current notice, its deadline and a change counter.
#[derive(Debug, Default)]
pub struct OsdPresenter {
    notice: Option<OsdNotice>,
    expires_at: Option<Instant>,
    revision: u64,
    synced_revision: u64,
}

impl OsdPresenter {
    /// Show a neutral message in the pill.
    pub fn show(&mut self, message: impl Into<String>) {
        self.publish(OsdNotice::message(message));
    }

    /// Show a level notice in the pill.
    pub fn show_level(&mut self, label: impl Into<String>, percent: u8) {
        self.publish(OsdNotice::level(label, percent));
    }

    /// Publish a complete notice. Each notice gets its own deadline, so an
    /// earlier deadline never clears a later replacement.
    pub fn publish(&mut self, notice: OsdNotice) {
        self.publish_at(notice, Instant::now());
    }

    /// Publish with an explicit clock for tests and scenario runs.
    pub fn publish_at(&mut self, notice: OsdNotice, now: Instant) {
        self.notice = Some(notice);
        self.expires_at = Some(now + OSD_DURATION);
        self.revision = self.revision.wrapping_add(1);
    }

    /// The current notice.
    pub fn notice(&self) -> Option<&OsdNotice> {
        self.notice.as_ref()
    }

    /// When the current notice expires.
    pub fn deadline(&self) -> Option<Instant> {
        self.expires_at
    }

    /// Drop the notice once its deadline has passed.
    pub fn expire(&mut self, now: Instant) {
        if self.expires_at.is_some_and(|deadline| now >= deadline) {
            self.clear();
        }
    }

    /// Clear the notice immediately.
    pub fn clear(&mut self) {
        self.expires_at = None;
        if self.notice.take().is_some() {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Whether the notice changed since the last call.
    pub fn take_change(&mut self) -> bool {
        let changed = self.revision != self.synced_revision;
        self.synced_revision = self.revision;
        changed
    }
}

/// Shared presence animation state: 0 hidden, 1 visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PresenceState {
    from: f32,
    target: f32,
    started: Instant,
}

impl PresenceState {
    /// Start hidden and head toward visible.
    pub(crate) fn entering(now: Instant) -> Self {
        Self {
            from: 0.,
            target: 1.,
            started: now,
        }
    }

    /// Already resting fully visible.
    pub(crate) fn visible(now: Instant) -> Self {
        Self {
            from: 1.,
            target: 1.,
            started: now,
        }
    }

    /// The presence at `now`, when a full move takes `duration`.
    pub(crate) fn at(&self, now: Instant, duration: Duration) -> f32 {
        let distance = (self.target - self.from).abs();
        let full = duration.as_secs_f32() * distance;
        if full <= 0. {
            return self.target;
        }
        let elapsed = now.saturating_duration_since(self.started).as_secs_f32();
        self.from + (self.target - self.from) * (elapsed / full).min(1.)
    }

    /// Head for `target` from wherever the surface is at `now`.
    pub(crate) fn turn(&mut self, target: f32, now: Instant, duration: Duration) {
        if self.target != target {
            *self = Self {
                from: self.at(now, duration),
                target,
                started: now,
            };
        }
    }

    pub(crate) fn target(&self) -> f32 {
        self.target
    }

    pub(crate) fn leaving(&self) -> bool {
        self.target == 0.
    }
}

/// How far the pill has emerged: 0 behind the bar, 1 in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    state: PresenceState,
}

impl Presence {
    /// A pill that starts behind the bar and comes out.
    pub fn entering(now: Instant) -> Self {
        Self {
            state: PresenceState::entering(now),
        }
    }

    /// The presence at `now`, when a full move takes `duration`.
    pub fn at(&self, now: Instant, duration: Duration) -> f32 {
        self.state.at(now, duration)
    }

    /// Head for `target` from wherever the pill is at `now`.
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

/// Where the pill is drawn: offset from rest and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: f32,
    pub opacity: f32,
}

/// How the pill slides or crossfades, from motion tokens and preferences.
#[derive(Clone, Copy, Debug)]
pub struct PillMotion {
    pub duration: Duration,
    pub reduced: bool,
    pub enter: CubicBezier,
    pub leave: CubicBezier,
}

impl PillMotion {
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

    /// The pose at `presence`, for a pill that travels `travel` px from
    /// behind the bar to its place. Under reduced motion it crossfades in
    /// place.
    pub fn pose(&self, presence: f32, leaving: bool, travel: f32) -> Pose {
        if self.reduced {
            return Pose {
                offset: 0.,
                opacity: presence,
            };
        }
        let ease = if leaving { self.leave } else { self.enter };
        Pose {
            offset: -travel * (1. - ease.ease(presence)),
            opacity: 1.,
        }
    }
}

/// The pill layout on its surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OsdLayout {
    /// The surface size, including room above for the bar gap and below for
    /// the shadow.
    pub surface: Size<Pixels>,
    /// The pill rectangle in surface-local pixels.
    pub pill: Bounds<Pixels>,
}

impl OsdLayout {
    /// Lay out `notice`, hugging its line, never wider than the token or the
    /// bar's output, and never narrower than a circle.
    pub fn new(notice: &OsdNotice, tokens: &Tokens, bar_width: Option<f32>, cx: &App) -> Self {
        let osd = tokens.meniscus().osd;
        let text = SharedString::from(notice.text());
        let run = TextRun {
            len: text.len(),
            font: materials::ui_font(cx),
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = WindowTextSystem::new(cx.text_system().clone())
            .shape_line(text, px(materials::BODY_SIZE), &[run], None)
            .width();
        let icon = if notice.icon.is_some() {
            ICON_SIZE + osd.icon_gap
        } else {
            0.
        };
        let meter = if matches!(notice.content, OsdContent::Level { .. }) {
            osd.height * 2. + 2. * osd.icon_gap
        } else {
            0.
        };
        Self::for_line(f32::from(line) + meter, icon, tokens, bar_width)
    }

    /// Lay out a line `line` px wide after an icon and its gap of `icon` px.
    pub fn for_line(line: f32, icon: f32, tokens: &Tokens, bar_width: Option<f32>) -> Self {
        let osd = tokens.meniscus().osd;
        let room = Margin::from_shadow(&tokens.meniscus().frost.shadow);
        let widest = bar_width.map_or(osd.max_width, |bar| osd.max_width.min(bar - 2. * osd.gap));
        let mut pill = (line.ceil() + 1. + icon + 2. * osd.padding)
            .min(widest)
            .max(osd.height)
            .ceil();
        if let Some(bar) = bar_width
            && (bar - pill).rem_euclid(2.) != 0.
            && pill + 1. <= widest
        {
            pill += 1.;
        }
        let side = bar_width.map_or(room.left, |bar| {
            room.left.min(((bar - pill) / 2.).floor().max(0.))
        });
        Self {
            surface: size(px(pill + 2. * side), px(osd.gap + osd.height + room.bottom)),
            pill: Bounds::new(
                gpui::point(px(side), px(osd.gap)),
                size(px(pill), px(osd.height)),
            ),
        }
    }

    /// The pill as a frost card: a stadium with no nub.
    pub fn card(&self) -> Card {
        let height = f32::from(self.pill.size.height);
        Card {
            left: f32::from(self.pill.left()),
            top: f32::from(self.pill.top()),
            width: f32::from(self.pill.size.width),
            height,
            radius: height / 2.,
            pointer: None,
        }
    }

    /// The outline of the pill in surface-local px, used by compositor blur.
    pub fn blur_outline(&self) -> Vec<[f32; 2]> {
        self.card().outline()
    }

    /// The blur rectangle in surface-local px.
    pub fn blur_region(&self) -> Bounds<Pixels> {
        self.pill
    }
}

/// One frame to paint on the OSD pill surface.
pub struct PillFrame<'a> {
    pub notice: &'a OsdNotice,
    pub layout: &'a OsdLayout,
    pub pose: Pose,
    pub backdrop: Option<RefractionBackdrop>,
}

/// Renderer for the OSD pill on a host-supplied surface.
#[derive(Default)]
pub struct PillRenderer {
    depth: FrostDepth,
    refraction: RefractionPaint,
}

impl PillRenderer {
    pub fn new() -> Self {
        Self {
            depth: FrostDepth::passive(),
            refraction: RefractionPaint::frost(),
        }
    }

    /// Paint the pill on a surface of `frame.layout.surface`. The host
    /// creates and positions the surface; this does not open a window or layer.
    pub fn render<V: 'static>(
        &mut self,
        frame: PillFrame<'_>,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let PillFrame {
            notice,
            layout,
            pose,
            backdrop,
        } = frame;
        let danger = notice.tone == OsdTone::Danger;
        let alert_tokens;
        let pill_tokens = if danger {
            alert_tokens = tokens.for_failure();
            &alert_tokens
        } else {
            tokens
        };
        let (_, ink, _) = materials::frost_palette(pill_tokens);
        let ink = match notice.tone {
            OsdTone::Danger => materials::to_rgba(pill_tokens.colors.danger),
            OsdTone::Accent => materials::to_rgba(pill_tokens.accent_ink),
            OsdTone::Neutral => ink,
        };
        let surface = layout.surface;
        let pill = layout.pill;
        let osd = pill_tokens.meniscus().osd;
        let card = layout.card();
        let refraction = self.refraction.image(
            backdrop.filter(|_| pose.offset == 0. && pose.opacity == 1.),
            card,
            surface,
            pill_tokens,
            window,
            cx,
        );
        let depth = self
            .depth
            .element((card, surface), pill_tokens, window, None, refraction, cx);
        let text = SharedString::from(notice.text());
        let content = match &notice.content {
            OsdContent::Level { label, percent } => div()
                .flex()
                .items_center()
                .gap(px(osd.icon_gap))
                .w_full()
                .child(div().flex_shrink_0().child(label.clone()))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(controls::level_indicator(*percent, pill_tokens)),
                )
                .child(div().flex_shrink_0().child(format!("{percent}%"))),
            OsdContent::Message(_) => div().min_w(px(0.)).truncate().child(text.clone()),
        };
        crate::theme::compositor::chrome_layer(
            div()
                .size_full()
                .overflow_hidden()
                .font(materials::ui_font(cx))
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(pose.offset))
                        .w(surface.width)
                        .h(surface.height)
                        .opacity(pose.opacity)
                        .child(depth)
                        .child(
                            div()
                                .id("osd-pill")
                                .role(Role::Status)
                                .aria_label(text.clone())
                                .absolute()
                                .left(pill.left())
                                .top(pill.top())
                                .w(pill.size.width)
                                .h(pill.size.height)
                                .px(px(osd.padding))
                                .flex()
                                .items_center()
                                .gap(px(osd.icon_gap))
                                .text_size(px(materials::BODY_SIZE))
                                .text_color(ink)
                                .children(
                                    notice
                                        .icon
                                        .map(|name| render_icon(name, ink).flex_shrink_0()),
                                )
                                .child(content),
                        ),
                ),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::{Meniscus, Preferences};

    #[test]
    fn test_ui_osd_presenter_each_notice_has_its_own_deadline() -> Result<()> {
        let start = Instant::now();
        let mut osd = OsdPresenter::default();
        osd.publish_at(OsdNotice::message("first"), start);
        let first = osd.deadline().ok_or("Should have a deadline")?;
        osd.publish_at(
            OsdNotice::message("second"),
            start + Duration::from_millis(2),
        );
        let second = osd.deadline().ok_or("Should have a deadline")?;
        assert!(second > first);
        osd.expire(first);
        assert_eq!(osd.notice().map(OsdNotice::text), Some("second".to_owned()));
        osd.expire(second);
        assert_eq!(osd.notice(), None);
        assert_eq!(osd.deadline(), None);
        Ok(())
    }

    #[test]
    fn test_ui_osd_presenter_take_change_reports_each_change_once() -> Result<()> {
        let mut osd = OsdPresenter::default();
        assert!(!osd.take_change());
        osd.show("saved");
        assert!(osd.take_change());
        assert!(!osd.take_change());
        osd.clear();
        assert!(osd.take_change());
        Ok(())
    }

    #[test]
    fn test_ui_osd_presenter_clear_when_empty_does_not_report_change() -> Result<()> {
        let mut osd = OsdPresenter::default();
        osd.clear();
        assert!(!osd.take_change());
        osd.show("saved");
        assert!(osd.take_change());
        osd.clear();
        assert!(osd.take_change());
        osd.clear();
        assert!(!osd.take_change());
        Ok(())
    }

    #[test]
    fn test_ui_osd_presence_turn_reverses_from_current_pose() -> Result<()> {
        let start = Instant::now();
        let duration = Duration::from_millis(160);
        let mut presence = Presence::entering(start);
        assert_eq!(presence.at(start, duration), 0.);
        assert_eq!(presence.at(start + duration / 2, duration), 0.5);
        let halfway = start + duration / 2;
        presence.turn(0., halfway, duration);
        assert!(presence.leaving());
        assert_eq!(presence.at(halfway, duration), 0.5);
        assert_eq!(presence.at(halfway + duration / 2, duration), 0.);
        Ok(())
    }

    #[test]
    fn test_ui_osd_motion_slides_and_reduced_motion_crossfades() -> Result<()> {
        let tokens = Tokens::default();
        let motion = PillMotion::new(&tokens);
        let travel = 48.;
        assert_eq!(motion.duration, tokens.motion.durations.small);
        let hidden = motion.pose(0., false, travel);
        assert_eq!(hidden.offset, -travel);
        assert_eq!(hidden.opacity, 1.);
        let halfway = motion.pose(0.5, false, travel);
        assert!(-travel < halfway.offset && halfway.offset < 0.);

        let reduced = Tokens::new(
            Meniscus::default(),
            Preferences {
                reduced_motion: true,
                ..Preferences::default()
            },
        );
        let motion = PillMotion::new(&reduced);
        assert_eq!(motion.duration, Duration::from_millis(120));
        for leaving in [false, true] {
            for presence in [0., 0.25, 1.] {
                assert_eq!(
                    motion.pose(presence, leaving, 48.),
                    Pose {
                        offset: 0.,
                        opacity: presence
                    }
                );
            }
        }
        Ok(())
    }

    #[test]
    fn test_ui_osd_layout_and_notice_text() -> Result<()> {
        let tokens = Tokens::default();
        let layout = OsdLayout::for_line(80., 0., &tokens, Some(1280.));
        let osd = tokens.meniscus().osd;
        assert_eq!(layout.pill.size.height, px(osd.height));
        let room = Margin::from_shadow(&tokens.meniscus().frost.shadow);
        assert_eq!(
            layout.surface.height,
            px(osd.gap + osd.height + room.bottom)
        );
        assert_eq!(layout.card().radius, osd.height / 2.);
        assert_eq!(OsdNotice::level("Volume", 130).text(), "Volume 100%");
        assert_eq!(OSD_DURATION, Duration::from_secs(2));
        Ok(())
    }
}
