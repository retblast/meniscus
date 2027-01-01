//! Tooltip placement, motion, disclosure presenter and dark-frost visuals.
//!
//! The application supplies the content and the host overlay surface.
//! Meniscus owns the placement math, dark-frost card, show delay, rise and
//! fade motion, single-tooltip disclosure state and accessible card. The
//! host creates or closes its overlay surface and blocks tooltips while a
//! panel, launcher or menu is open.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, App, Bounds, Context, Div, Pixels, Role, SharedString, Size, Stateful,
    TextRun, Window, WindowTextSystem, canvas, div, prelude::*, px, size,
};

use crate::theme::{CubicBezier, SeaGlassMaterial, Tokens, materials};

/// A trigger's identity on its host surface.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TooltipTarget {
    pub surface: AnyWindowHandle,
    pub id: SharedString,
}

/// The edge of an output a trigger's surface is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TooltipEdge {
    /// The top bar; the tooltip opens under it from the bar's height.
    Top { height: f32 },
    /// The bottom dock, centred with `margin` px to the output edge.
    Bottom { margin: f32 },
}

/// A trigger's place on its output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipAnchor {
    pub output: Size<Pixels>,
    /// Trigger centre across the output.
    pub center: Pixels,
    /// The surface edge the tooltip opens from.
    pub edge: Pixels,
    pub above: bool,
}

impl TooltipEdge {
    /// Build an anchor for a trigger at `center` on a surface of `surface`
    /// size, on an output of `output` size.
    pub fn anchor(
        self,
        center: Pixels,
        output: Size<Pixels>,
        surface: Size<Pixels>,
    ) -> TooltipAnchor {
        match self {
            Self::Top { height } => TooltipAnchor {
                output,
                center,
                edge: px(height),
                above: false,
            },
            Self::Bottom { margin } => TooltipAnchor {
                output,
                center: (output.width - surface.width) / 2. + center,
                edge: output.height - px(margin) - surface.height,
                above: true,
            },
        }
    }
}

impl TooltipAnchor {
    /// A direct anchor for hosts that already resolved output coordinates.
    pub fn new(output: Size<Pixels>, center: Pixels, edge: Pixels, above: bool) -> Self {
        Self {
            output,
            center,
            edge,
            above,
        }
    }

    /// The tooltip card rectangle in output coordinates for a card of
    /// `card` size.
    pub fn card_bounds(&self, card: Size<Pixels>, tokens: &Tokens) -> Bounds<Pixels> {
        let gap = px(tokens.meniscus().tooltip.gap);
        let rise = px(tokens.motion.tooltip.rise);
        let left = (self.center - card.width / 2.)
            .clamp(rise, (self.output.width - card.width - rise).max(rise));
        let top = if self.above {
            self.edge - gap - card.height
        } else {
            self.edge + gap
        };
        Bounds::new(
            gpui::point(left.round(), top.round()),
            size(card.width, card.height),
        )
    }

    /// The overlay surface bounds, including the rise on each side.
    pub fn surface(&self, card: Size<Pixels>, tokens: &Tokens) -> Bounds<Pixels> {
        let rise = px(tokens.motion.tooltip.rise);
        let card = self.card_bounds(card, tokens);
        Bounds::new(
            gpui::point(card.origin.x - rise, card.origin.y - rise),
            size(card.size.width + rise * 2., card.size.height + rise * 2.),
        )
    }
}

/// How a tooltip appears, from motion tokens and preferences.
#[derive(Clone, Copy, Debug)]
pub struct Entrance {
    pub duration: Duration,
    pub rise: f32,
    pub ease: CubicBezier,
    pub reduced: bool,
}

/// Where the tooltip card is drawn relative to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: f32,
    pub opacity: f32,
}

impl Entrance {
    pub fn new(tokens: &Tokens) -> Self {
        let motion = tokens.motion;
        let reduced = tokens.preferences().reduced_motion;
        Self {
            duration: if reduced {
                motion.reduced
            } else {
                motion.tooltip.fade
            },
            rise: motion.tooltip.rise,
            ease: motion.ease_out,
            reduced,
        }
    }

    /// Presence after `elapsed`: 0 unseen, 1 in place.
    pub fn presence(&self, elapsed: Duration) -> f32 {
        if self.duration.is_zero() {
            return 1.;
        }
        (elapsed.as_secs_f32() / self.duration.as_secs_f32()).min(1.)
    }

    /// Pose at `presence`. The tooltip fades in while rising; reduced motion
    /// crossfades in place.
    pub fn pose(&self, presence: f32) -> Pose {
        if self.reduced {
            return Pose {
                offset: 0.,
                opacity: presence,
            };
        }
        let eased = self.ease.ease(presence);
        Pose {
            offset: self.rise * (1. - eased),
            opacity: eased,
        }
    }
}

/// A tooltip waiting to show.
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipRequest {
    pub label: String,
    pub anchor: TooltipAnchor,
}

#[derive(Clone, Debug)]
struct Pending {
    generation: u64,
    target: TooltipTarget,
    label: String,
    anchor: TooltipAnchor,
    due: Instant,
}

/// Single-tooltip disclosure state and delay hooks.
#[derive(Clone, Debug, Default)]
pub struct TooltipPresenter {
    target: Option<TooltipTarget>,
    generation: u64,
    pending: Option<Pending>,
}

impl TooltipPresenter {
    pub fn new() -> Self {
        Self::default()
    }

    /// The trigger the pointer currently rests on, including after a press
    /// until the pointer leaves.
    pub fn target(&self) -> Option<&TooltipTarget> {
        self.target.as_ref()
    }

    /// Begin or restart a dwell for `target`.
    pub fn schedule(
        &mut self,
        target: TooltipTarget,
        label: String,
        anchor: TooltipAnchor,
        now: Instant,
        delay: Duration,
    ) {
        if self.target.as_ref() != Some(&target) {
            self.target = Some(target.clone());
            self.generation = self.generation.wrapping_add(1);
        }
        self.pending = Some(Pending {
            generation: self.generation,
            target,
            label,
            anchor,
            due: now + delay,
        });
    }

    /// The pointer left `target`; cancel its tooltip.
    pub fn leave(&mut self, target: &TooltipTarget) {
        if self.target.as_ref() == Some(target) {
            self.target = None;
            self.generation = self.generation.wrapping_add(1);
            self.pending = None;
        }
    }

    /// The trigger was pressed; close any tooltip until the pointer leaves.
    pub fn press(&mut self, target: TooltipTarget) {
        if self.target.as_ref() == Some(&target) {
            self.pending = None;
        } else {
            self.target = Some(target);
            self.generation = self.generation.wrapping_add(1);
            self.pending = None;
        }
    }

    /// Cancel any pending disclosure, for example while a panel is open.
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// Take the request if its dwell has elapsed at `now`.
    pub fn take_due(&mut self, now: Instant) -> Option<TooltipRequest> {
        let pending = self.pending.as_ref()?;
        if pending.generation != self.generation
            || pending.due > now
            || self.target.as_ref() != Some(&pending.target)
        {
            return None;
        }
        let pending = self.pending.take()?;
        Some(TooltipRequest {
            label: pending.label,
            anchor: pending.anchor,
        })
    }

    /// The pending delay, when a tooltip is waiting.
    pub fn pending_due(&self) -> Option<Instant> {
        self.pending.as_ref().map(|pending| pending.due)
    }
}

/// A view whose controls carry tooltips.
pub trait Host: Sized + 'static {
    /// The edge of its output the view's surface is on.
    fn edge(&self) -> TooltipEdge;

    /// The logical size of the view's output.
    fn output_size(&self, window: &Window, cx: &App) -> Size<Pixels>;

    /// Schedule a tooltip for `target` at `anchor`.
    fn schedule_tooltip(
        &mut self,
        target: TooltipTarget,
        label: String,
        anchor: TooltipAnchor,
        cx: &mut Context<Self>,
    );

    /// The pointer left `target`.
    fn leave_tooltip(&mut self, target: &TooltipTarget, cx: &mut Context<Self>);

    /// `target` was pressed.
    fn press_tooltip(&mut self, target: TooltipTarget, cx: &mut Context<Self>);

    /// The host drew a frame that painted the trigger; hosts use this to
    /// close a tooltip when its trigger disappears.
    fn count_trigger(&mut self, target: &TooltipTarget, cx: &mut Context<Self>);
}

/// Give `control` a tooltip that says `label`. `id` names the control on its
/// surface.
pub fn attach<V: Host>(
    control: Stateful<Div>,
    id: impl Into<SharedString>,
    label: String,
    cx: &Context<V>,
) -> Stateful<Div> {
    let id = id.into();
    let selector = id.clone();
    let bounds = Rc::new(Cell::new(None));
    let laid_out = bounds.clone();
    let host = cx.weak_entity();
    let painted = id.clone();
    let control = control
        .debug_selector(move || format!("tooltip-trigger-{selector}"))
        .child(
            canvas(
                move |bounds, _, _| laid_out.set(Some(bounds)),
                move |_, _, window, cx| {
                    let surface = window.window_handle();
                    let target = TooltipTarget {
                        surface,
                        id: painted.clone(),
                    };
                    let _ = host.update(cx, |host, cx| host.count_trigger(&target, cx));
                },
            )
            .absolute()
            .inset_0(),
        )
        .on_any_mouse_down(cx.listener({
            let id = id.clone();
            move |host, _, window, cx| {
                let target = TooltipTarget {
                    surface: window.window_handle(),
                    id: id.clone(),
                };
                host.press_tooltip(target, cx);
            }
        }));
    on_pointer(
        control,
        cx,
        {
            let id = id.clone();
            move |host: &mut V, window, cx| {
                let target = TooltipTarget {
                    surface: window.window_handle(),
                    id: id.clone(),
                };
                let center = bounds
                    .get()
                    .map_or(window.mouse_position().x, |bounds: Bounds<Pixels>| {
                        bounds.center().x
                    });
                let edge = host.edge();
                let output = host.output_size(window, cx);
                let anchor = edge.anchor(center, output, window.viewport_size());
                host.schedule_tooltip(target, label.clone(), anchor, cx);
            }
        },
        move |host: &mut V, window, cx| {
            let target = TooltipTarget {
                surface: window.window_handle(),
                id: id.clone(),
            };
            host.leave_tooltip(&target, cx);
        },
    )
}

/// Tell a view when the pointer is over `control`.
pub fn on_pointer<V: 'static>(
    control: Stateful<Div>,
    cx: &Context<V>,
    moved: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    left: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    control
        .on_mouse_move(cx.listener(move |view, _, window, cx| moved(view, window, cx)))
        .on_hover(cx.listener(move |view, hovered: &bool, window, cx| {
            if !*hovered {
                left(view, window, cx);
            }
        }))
}

/// The radius of the tooltip's corners, never more than half its height.
pub fn corner_radius(tokens: &Tokens) -> f32 {
    tokens
        .dark_frost
        .radius
        .min(tokens.meniscus().tooltip.height / 2.)
}

/// The card's size for `label`: it hugs its line, is never narrower than it
/// is tall, and is never wider than the token or `widest` allows.
pub fn card_size(
    label: &SharedString,
    tokens: &Tokens,
    widest: Option<f32>,
    cx: &App,
) -> Size<Pixels> {
    let tooltip = tokens.meniscus().tooltip;
    let run = TextRun {
        len: label.len(),
        font: materials::ui_font(cx),
        color: Default::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = WindowTextSystem::new(cx.text_system().clone())
        .shape_line(label.clone(), px(materials::BODY_SIZE), &[run], None)
        .width();
    let widest = widest.map_or(tooltip.max_width, |widest| tooltip.max_width.min(widest));
    let width = (f32::from(line).ceil() + 1. + 2. * tooltip.padding)
        .min(widest)
        .max(tooltip.height);
    size(px(width), px(tooltip.height))
}

/// The tooltip card, which fills its parent: `label` in light ink on dark
/// frost, inside the dark frost rim.
pub fn card(
    label: SharedString,
    tokens: &Tokens,
    light: materials::SurfaceLight,
    cx: &App,
) -> impl IntoElement {
    let (tint, ink) = materials::dark_frost_palette(tokens);
    let rim = materials::rim_lines(
        tokens.meniscus().dark_frost.rim,
        tokens.colors.ink_inverse,
        tokens,
    );
    let sea_glass = (!tokens.uses_solid_fallbacks() && !tokens.preferences().high_contrast)
        .then_some(SeaGlassMaterial::dark());
    crate::theme::compositor::chrome_layer(materials::rimmed(
        tint,
        corner_radius(tokens),
        rim,
        light,
        None,
        sea_glass,
        None,
        div()
            .id("tooltip")
            .role(Role::Tooltip)
            .aria_label(label.clone())
            .debug_selector(|| "tooltip".to_owned())
            .relative()
            .size_full()
            .child(crate::theme::compositor::surface_hint(
                corner_radius(tokens),
                crate::theme::SurfaceTag::DarkFrost,
                tokens.preferences(),
            ))
            .px(px(tokens.meniscus().tooltip.padding - 1.))
            .flex()
            .items_center()
            .justify_center()
            .font(materials::ui_font(cx))
            .text_size(px(materials::BODY_SIZE))
            .text_color(ink)
            .child(div().min_w(px(0.)).truncate().child(label)),
    ))
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::{Meniscus, Preferences};

    fn anchor(center: f32, edge: f32, above: bool) -> TooltipAnchor {
        TooltipAnchor::new(size(px(1280.), px(720.)), px(center), px(edge), above)
    }

    #[test]
    fn test_ui_tooltip_anchor_surface_opens_under_the_bar_and_clamps() -> Result<()> {
        let tokens = Tokens::default();
        let card = size(px(60.), px(30.));
        let surface = anchor(640., 36., false).surface(card, &tokens);
        assert_eq!(
            surface,
            Bounds::new(gpui::point(px(606.), px(38.)), size(px(68.), px(38.)))
        );
        let card = size(px(120.), px(30.));
        let left = anchor(10., 36., false).surface(card, &tokens);
        let right = anchor(1275., 36., false).surface(card, &tokens);
        assert_eq!(left.left(), px(0.));
        assert_eq!(right.right(), px(1280.));
        Ok(())
    }

    #[test]
    fn test_ui_tooltip_anchor_surface_opens_over_the_dock() -> Result<()> {
        let tokens = Tokens::default();
        let card = size(px(60.), px(30.));
        let dock_top = 720. - 12. - 60.;
        let surface = anchor(640., dock_top, true).surface(card, &tokens);
        assert_eq!(surface.origin.y + px(4.) + card.height, px(dock_top - 6.));
        assert!(surface.bottom() < px(dock_top));
        assert_eq!(surface.origin.x, px(606.));
        Ok(())
    }

    #[test]
    fn test_ui_tooltip_edge_anchor_placement() -> Result<()> {
        let edge = TooltipEdge::Bottom { margin: 12. };
        let anchor = edge.anchor(px(100.), size(px(1280.), px(720.)), size(px(400.), px(60.)));
        assert!(anchor.above);
        assert_eq!(anchor.center, px(540.));
        assert_eq!(anchor.edge, px(648.));
        Ok(())
    }

    #[test]
    fn test_ui_tooltip_corner_radius_and_entrance_motion() -> Result<()> {
        let mut wide_corners = Meniscus::default();
        wide_corners.radii.chip = 16.;
        assert_eq!(corner_radius(&Tokens::default()), 8.);
        let tokens = Tokens::new(wide_corners, Preferences::default());
        assert_eq!(corner_radius(&tokens), 15.);

        let tokens = Tokens::default();
        let entrance = Entrance::new(&tokens);
        assert_eq!(entrance.duration, Duration::from_millis(90));
        assert_eq!(
            entrance.pose(0.),
            Pose {
                offset: 4.,
                opacity: 0.
            }
        );
        let halfway = entrance.pose(entrance.presence(Duration::from_millis(45)));
        assert!(0. < halfway.offset && halfway.offset < 4.);
        assert!(0. < halfway.opacity && halfway.opacity < 1.);

        let reduced = Tokens::new(
            Meniscus::default(),
            Preferences {
                reduced_motion: true,
                ..Preferences::default()
            },
        );
        let entrance = Entrance::new(&reduced);
        assert_eq!(entrance.duration, Duration::from_millis(120));
        assert_eq!(
            entrance.pose(0.25),
            Pose {
                offset: 0.,
                opacity: 0.25
            }
        );
        Ok(())
    }

    #[gpui::test]
    fn test_ui_tooltip_presenter_dwell_disclosure_and_press(cx: &mut gpui::TestAppContext) {
        let window = cx.add_window(|_, _| gpui::Empty);
        let surface = window
            .update(cx, |_, window, _| window.window_handle())
            .expect("window should be open");
        let target = TooltipTarget {
            surface,
            id: "row".into(),
        };
        let anchor = anchor(100., 36., false);
        let now = Instant::now();
        let delay = Duration::from_millis(450);
        let mut presenter = TooltipPresenter::default();
        presenter.schedule(target.clone(), "Pin".into(), anchor, now, delay);
        assert_eq!(presenter.pending_due(), Some(now + delay));
        assert!(presenter.take_due(now + delay / 2).is_none());
        let request = presenter
            .take_due(now + delay)
            .expect("dwell should finish");
        assert_eq!(request.label, "Pin");
        assert_eq!(request.anchor, anchor);
        // Pressing closes the tooltip until the pointer leaves and returns.
        presenter.schedule(target.clone(), "Pin".into(), anchor, now, delay);
        presenter.press(target.clone());
        assert!(presenter.take_due(now + delay * 2).is_none());
        presenter.schedule(target.clone(), "Pin".into(), anchor, now, delay);
        presenter.leave(&target);
        assert!(presenter.take_due(now + delay * 2).is_none());
        assert!(presenter.target().is_none());
    }
}
