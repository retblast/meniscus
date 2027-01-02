//! Selectable row and list-item component.
//!
//! [`Row`] is the recommended path for launcher results, clipboard entries,
//! settings options, system-menu rows and dock/sidebar items. It composes the
//! shared Pebble face and tilt pipeline with rounded-rectangle geometry,
//! keyboard focus ring and selection stone, so views do not hand-build that
//! pattern.
//!
//! ```ignore
//! use meniscus_ui::row::Row;
//!
//! let element = Row::new("studio-headphones", "Studio Headphones")
//!     .role(gpui::Role::ListBoxOption)
//!     .selected(selected)
//!     .leading_icon(IconName::Volume2)
//!     .secondary("Output")
//!     .trailing_label(selected.then_some("Default"))
//!     .on_click(cx.listener(|this, _, _, cx| { /* ... */ }))
//!     .build(tokens);
//! ```
//!
//! The older ghost helpers are retired. Use [`Row`] for rows and list items,
//! [`crate::button::button`] or [`crate::pebble::button`] for actions, and
//! [`crate::toggle::row`] for switch rows.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Corners, ElementId, FocusHandle, FontWeight, IntoElement,
    MouseButton, MouseDownEvent, Pixels, Rgba, Role, SharedString, Toggled, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, quad, size, transparent_black,
};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::{ControlState, CubicBezier, Tokens, controls, materials, pebble};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type RightClickHandler = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Maximum horizontal reach of the feathered right-side sea-glass lens wash.
const LENS_MAX_WIDTH_RATIO: f32 = 0.72;

/// Width bounds (logical pixels) for the trailing sea-glass dewdrop bead.
const BEAD_MIN_WIDTH: f32 = 6.0;
const BEAD_MAX_WIDTH: f32 = 18.0;
const BEAD_HEIGHT: f32 = 6.0;
const BEAD_TRAILING_INSET: f32 = 12.0;

/// Selection indicator style for mutually exclusive choice rows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChoiceStyle {
    /// Standard row hug selection without a radio indicator.
    #[default]
    None,

    /// Sea-glass lens radio pebble: a feathered translucent accent wash glides
    /// smoothly inward from the right edge with a top glass chamfer highlight
    /// and a trailing sea-glass bead that elongates from a quiet `6px` dewdrop
    /// into a luminous `18px` capsule. The left side stays clear even on hover.
    SeaGlassLens,
}

/// Pure eased animation state for [`ChoiceStyle::SeaGlassLens`].
///
/// Position `0.0` is fully retracted (unselected) and `1.0` is fully settled
/// (selected). Reversing mid-flight starts smoothly from the current eased
/// position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceLensState {
    from: f32,
    target: f32,
    started: Instant,
}

impl ChoiceLensState {
    /// Create a state starting at `from` and easing toward `target`.
    pub fn new(from: f32, target: f32, started: Instant) -> Self {
        Self {
            from: from.clamp(0., 1.),
            target: target.clamp(0., 1.),
            started,
        }
    }

    /// Return the target position (`0.0` unselected, `1.0` selected).
    pub fn target(self) -> f32 {
        self.target
    }

    /// Return the eased lens progress in `0.0..=1.0` at `now`.
    pub fn position(self, now: Instant, duration: Duration, ease: CubicBezier) -> f32 {
        if self.from == self.target || duration.is_zero() {
            return self.target;
        }
        let progress =
            (now.duration_since(self.started).as_secs_f32() / duration.as_secs_f32()).clamp(0., 1.);
        self.from + (self.target - self.from) * ease.ease(progress)
    }

    /// Retarget the animation from its current eased position.
    pub fn retarget(
        self,
        next_target: f32,
        now: Instant,
        duration: Duration,
        ease: CubicBezier,
    ) -> Self {
        let clamped = next_target.clamp(0., 1.);
        if (self.target - clamped).abs() < f32::EPSILON {
            return self;
        }
        Self::new(self.position(now, duration, ease), clamped, now)
    }
}

/// Compute `(wash_left_fraction, wash_width_fraction, bead_width_px)` for the
/// sea-glass lens at normalized progress `pos`.
fn choice_lens_geometry(pos: f32) -> (f32, f32, f32) {
    let clamped = pos.clamp(0., 1.);
    let wash_w = LENS_MAX_WIDTH_RATIO * clamped;
    let wash_left = 1. - wash_w;
    let bead_w = BEAD_MIN_WIDTH + (BEAD_MAX_WIDTH - BEAD_MIN_WIDTH) * clamped;
    (wash_left, wash_w, bead_w)
}

fn sea_glass_lens_layer(
    id: SharedString,
    selected: bool,
    enabled: bool,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let target = if selected { 1. } else { 0. };
    let high_contrast = tokens.preferences().high_contrast;
    let duration = if high_contrast || tokens.preferences().reduced_motion {
        Duration::ZERO
    } else {
        tokens.motion.durations.small
    };
    let ease = tokens.motion.ease_out;
    let accent = if enabled {
        materials::to_rgba(tokens.accent)
    } else {
        materials::to_rgba(tokens.colors.ink_3)
    };
    let accent_mark = if enabled {
        materials::to_rgba(if high_contrast {
            tokens.accent_ink
        } else {
            tokens.accent_mark
        })
    } else {
        materials::to_rgba(tokens.colors.ink_3)
    };
    let resting_bead = materials::to_rgba(
        tokens
            .colors
            .ink_3
            .with_opacity(meniscus_core::theme::Opacity::from_percent(42)),
    );
    let chamfer = Rgba {
        r: 1.,
        g: 1.,
        b: 1.,
        a: 0.42,
    };
    let hc_border = materials::to_rgba(tokens.accent_ink);
    let radius = tokens.radii.button;
    let element_key = ElementId::Name(SharedString::from(format!("{id}-sea-glass-lens")));
    canvas(
        move |_, window, _| {
            window.with_global_id(element_key.clone(), |state_id, window| {
                window.with_element_state(state_id, |state: Option<ChoiceLensState>, window| {
                    let now = Instant::now();
                    let next = match state {
                        Some(current) => current.retarget(target, now, duration, ease),
                        None => ChoiceLensState::new(target, target, now),
                    };
                    let pos = next.position(now, duration, ease);
                    if (pos - target).abs() > 0.001 {
                        window.request_animation_frame();
                    }
                    (pos, next)
                })
            })
        },
        move |bounds: Bounds<Pixels>, pos, window, _| {
            let total_w = f32::from(bounds.size.width);
            let total_h = f32::from(bounds.size.height);
            if total_w <= 0. || total_h <= 0. {
                return;
            }
            let (wash_left, wash_w, bead_w) = choice_lens_geometry(pos);
            let clamped = pos.clamp(0., 1.);

            // Feathered right-to-left liquid accent wash.
            if wash_w > 0.001 {
                let wash_bounds = Bounds::new(
                    point(bounds.origin.x + px(total_w * wash_left), bounds.origin.y),
                    size(px(total_w * wash_w), bounds.size.height),
                );
                let mut left_stop = accent;
                left_stop.a = 0.;
                let mut right_stop = accent;
                right_stop.a = (if high_contrast { 0.24 } else { 0.16 }) * clamped;
                window.paint_quad(quad(
                    wash_bounds,
                    Corners::all(
                        px(radius).min(wash_bounds.size.width.min(wash_bounds.size.height) / 2.),
                    ),
                    linear_gradient(
                        90.,
                        linear_color_stop(left_stop, 0.0),
                        linear_color_stop(right_stop, 1.0),
                    ),
                    px(0.),
                    transparent_black(),
                    gpui::BorderStyle::Solid,
                ));

                // Top inner glass chamfer highlight for sea-glass depth.
                if !high_contrast && enabled {
                    let bevel_bounds = Bounds::new(
                        point(
                            bounds.origin.x + px(total_w * wash_left + 4.),
                            bounds.origin.y + px(1.),
                        ),
                        size(px((total_w * wash_w - 8.).max(0.)), px(1.)),
                    );
                    let mut bevel_left = chamfer;
                    bevel_left.a = 0.;
                    let mut bevel_right = chamfer;
                    bevel_right.a = chamfer.a * clamped;
                    window.paint_quad(quad(
                        bevel_bounds,
                        Corners::all(px(0.)),
                        linear_gradient(
                            90.,
                            linear_color_stop(bevel_left, 0.0),
                            linear_color_stop(bevel_right, 1.0),
                        ),
                        px(0.),
                        transparent_black(),
                        gpui::BorderStyle::Solid,
                    ));
                }
            }

            // High-contrast crisp border on selected choice.
            if high_contrast && clamped > 0.5 {
                window.paint_quad(quad(
                    bounds,
                    Corners::all(px(radius).min(bounds.size.height / 2.)),
                    transparent_black(),
                    px(1.5),
                    hc_border,
                    gpui::BorderStyle::Solid,
                ));
            }

            // Trailing sea-glass dewdrop bead (6px quiet droplet -> 18px luminous capsule).
            let bead_x = f32::from(bounds.origin.x) + total_w - BEAD_TRAILING_INSET - bead_w;
            let bead_y = f32::from(bounds.origin.y) + (total_h - BEAD_HEIGHT) * 0.5;
            let bead_bounds = Bounds::new(
                point(px(bead_x), px(bead_y)),
                size(px(bead_w), px(BEAD_HEIGHT)),
            );
            let bead_fill = Rgba {
                r: resting_bead.r + (accent_mark.r - resting_bead.r) * clamped,
                g: resting_bead.g + (accent_mark.g - resting_bead.g) * clamped,
                b: resting_bead.b + (accent_mark.b - resting_bead.b) * clamped,
                a: resting_bead.a + (accent_mark.a - resting_bead.a) * clamped,
            };
            window.paint_quad(quad(
                bead_bounds,
                Corners::all(px(BEAD_HEIGHT * 0.5)),
                bead_fill,
                px(0.),
                transparent_black(),
                gpui::BorderStyle::Solid,
            ));
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RowPress {
    None,
    Block,
    Projective,
}

/// Builder for one selectable row or list item.
pub struct Row {
    id: SharedString,
    label: SharedString,
    state: ControlState,
    role: Option<Role>,
    aria_label: Option<SharedString>,
    aria_keyshortcuts: Option<SharedString>,
    aria_active_descendant: bool,
    aria_selected: Option<bool>,
    aria_toggled: Option<bool>,
    selected: Option<bool>,
    choice_style: ChoiceStyle,
    leading_icon: Option<IconName>,
    leading_icon_ink: Option<gpui::Rgba>,
    leading: Option<AnyElement>,
    secondary: Option<SharedString>,
    trailing_hint: Option<SharedString>,
    trailing_label: Option<SharedString>,
    full_width: bool,
    stacked: bool,
    disabled: bool,
    focusable: bool,
    focus_handle: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
    on_right_click: Option<RightClickHandler>,
}

impl Row {
    /// Start a row with a stable `id` and primary `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: ControlState::Resting,
            role: None,
            aria_label: None,
            aria_keyshortcuts: None,
            aria_active_descendant: false,
            aria_selected: None,
            aria_toggled: None,
            selected: None,
            choice_style: ChoiceStyle::None,
            leading_icon: None,
            leading_icon_ink: None,
            leading: None,
            secondary: None,
            trailing_hint: None,
            trailing_label: None,
            full_width: true,
            stacked: false,
            disabled: false,
            focusable: true,
            focus_handle: None,
            on_click: None,
            on_right_click: None,
        }
    }

    /// Set the visual interaction state explicitly.
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = state;
        self
    }

    /// Mark the row selected. Selection draws the shared hug and sets the
    /// default accessible selected state.
    ///
    /// Explicit [`Row::aria_selected`] and [`Row::aria_toggled`] calls win
    /// regardless of builder order.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self.state = if selected {
            ControlState::Selected
        } else {
            ControlState::Resting
        };
        self
    }

    /// Choose how mutually exclusive selection is indicated inside the row.
    pub fn choice_style(mut self, style: ChoiceStyle) -> Self {
        self.choice_style = style;
        self
    }

    /// Configure this row as a sea-glass lens radio pebble: a feathered accent
    /// wash glides inward from the right edge with a top glass chamfer and a
    /// trailing dewdrop bead that elongates when selected.
    ///
    /// Explicit [`Row::aria_selected`] and [`Row::aria_toggled`] calls win
    /// regardless of builder order.
    pub fn radio_choice(mut self, selected: bool) -> Self {
        self.role = Some(Role::RadioButton);
        self.choice_style = ChoiceStyle::SeaGlassLens;
        if self.aria_selected.is_none() && self.aria_toggled.is_none() {
            self.aria_toggled = Some(selected);
        }
        self.selected(selected)
    }

    /// Draw a full-width row (the default) or a fit-content tile.
    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    /// Stack secondary text under the primary label for compact shortcut
    /// tiles. The default keeps primary and secondary inline.
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    /// Set the accessibility role.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Override the accessible label. Defaults to the primary label.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Expose keyboard shortcut hints to assistive technology.
    pub fn aria_keyshortcuts(mut self, shortcuts: impl Into<SharedString>) -> Self {
        self.aria_keyshortcuts = Some(shortcuts.into());
        self
    }

    /// Mark this row as the active descendant of its owning list or menu.
    pub fn aria_active_descendant(mut self) -> Self {
        self.aria_active_descendant = true;
        self
    }

    /// Announce selected state.
    pub fn aria_selected(mut self, selected: bool) -> Self {
        self.aria_selected = Some(selected);
        self
    }

    /// Announce toggled state for radio/check rows.
    pub fn aria_toggled(mut self, toggled: bool) -> Self {
        self.aria_toggled = Some(toggled);
        self
    }

    /// Show a leading theme icon.
    pub fn leading_icon(mut self, icon: IconName) -> Self {
        self.leading_icon = Some(icon);
        self
    }

    /// Override the leading icon ink.
    pub fn leading_icon_ink(mut self, ink: impl Into<gpui::Rgba>) -> Self {
        self.leading_icon_ink = Some(ink.into());
        self
    }

    /// Show a custom leading element instead of an icon (for example an app
    /// avatar or letter tile).
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// Add secondary text after the primary label.
    pub fn secondary(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary = Some(text.into());
        self
    }

    /// Add a trailing hint, such as a shortcut or chevron label.
    pub fn trailing_hint(mut self, text: impl Into<SharedString>) -> Self {
        self.trailing_hint = Some(text.into());
        self
    }

    /// Add a trailing label or badge, such as "Default" or "Pinned".
    pub fn trailing_label(mut self, text: impl Into<SharedString>) -> Self {
        self.trailing_label = Some(text.into());
        self
    }

    /// Disable the row.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the row joins the keyboard tab order. Defaults to `true`.
    ///
    /// Static previews and virtualised rows can set this false while still
    /// drawing the explicit `Focused` catalogue ring.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// Bind the row to a caller-owned focus handle for list navigation.
    pub fn focus_handle(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Click activation handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Right-click handler hook, for context menus and pinning.
    pub fn on_right_click(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_right_click = Some(Box::new(handler));
        self
    }

    fn resolved_aria_selected(&self) -> Option<bool> {
        self.aria_selected.or_else(|| {
            if self.aria_toggled.is_some() {
                None
            } else {
                self.selected
            }
        })
    }

    fn press_wrap(&self, state: ControlState) -> RowPress {
        if state == ControlState::Disabled {
            RowPress::Block
        } else if self.on_click.is_some() {
            RowPress::Projective
        } else {
            RowPress::None
        }
    }

    fn hover_mark(interactive: bool) -> bool {
        interactive
    }

    fn face_selected(interactive: bool, selected: bool) -> Option<bool> {
        if interactive || selected {
            Some(selected)
        } else {
            None
        }
    }

    /// Build the row element with resolved tokens.
    pub fn build(self, tokens: &Tokens) -> AnyElement {
        let state = if self.disabled {
            ControlState::Disabled
        } else {
            self.state
        };
        let enabled = state != ControlState::Disabled;
        let selected = state == ControlState::Selected;
        let radius = if selected {
            tokens.radii.chip
        } else {
            tokens.radii.button
        };
        let (_, _, ink) = controls::ghost_style(state, tokens);
        let secondary_ink = materials::to_rgba(tokens.text.frost_2);
        let full_width = self.full_width;
        let stacked = self.stacked;
        let aria_selected = self.resolved_aria_selected();
        let press_wrap = self.press_wrap(state);
        let role = self.role.unwrap_or(Role::Button);
        let aria_label = self.aria_label.unwrap_or_else(|| self.label.clone());
        let focus_handle = self.focus_handle;

        let base = div()
            .id(ElementId::from(self.id.clone()))
            .debug_selector({
                let id = self.id.clone();
                move || id.to_string()
            })
            .role(role)
            .aria_label(aria_label)
            .relative()
            .when(full_width, |row| row.w_full())
            .min_h(px(tokens.controls.target))
            .flex_shrink_0()
            .flex()
            .items_center()
            .rounded(px(radius))
            .text_size(px(13.))
            .text_color(ink)
            .when(selected, |row| row.font_weight(FontWeight::SEMIBOLD))
            .when_some(self.aria_keyshortcuts, |row, shortcuts| {
                row.aria_keyshortcuts(shortcuts)
            })
            .when(self.aria_active_descendant, |row| {
                row.aria_active_descendant()
            })
            .when_some(aria_selected, |row, value| row.aria_selected(value))
            .when_some(self.aria_toggled, |row, value| {
                row.aria_toggled(if value { Toggled::True } else { Toggled::False })
            })
            .when(self.disabled, |row| row.aria_disabled(true))
            .when_some(self.on_click, |row, handler| {
                row.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .when_some(self.on_right_click, |row, handler| {
                row.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    handler(event, window, cx)
                })
            });

        let interactive = press_wrap == RowPress::Projective;
        let mut base = if enabled {
            let base = if Self::hover_mark(interactive) {
                base.hover(|style| style.text_bg(pebble::HOVER_MARK))
            } else {
                base
            };
            if let Some(handle) = focus_handle {
                base.track_focus(&handle)
            } else if self.focusable {
                base.focusable().tab_index(0)
            } else {
                base
            }
        } else {
            base
        };
        if enabled {
            if state == ControlState::Focused {
                base = controls::focus_ring_forced(base, radius, tokens);
            } else if self.focusable {
                base = controls::focus_ring(base, radius, tokens);
            }
        }

        let icon_ink = self.leading_icon_ink.unwrap_or(ink);
        let leading = self.leading;
        let icon = self
            .leading_icon
            .map(|name| render_icon(name, icon_ink).into_any_element());
        let label_text = div()
            .min_w(px(0.))
            .truncate()
            .when(stacked, |label| label.line_height(px(15.)))
            .when(selected, |label| label.font_weight(FontWeight::SEMIBOLD))
            .child(self.label.clone());
        let label = if stacked {
            label_text.into_any_element()
        } else {
            label_text.flex_1().into_any_element()
        };
        let secondary = self.secondary.map(|text| {
            div()
                .when(!stacked, |text| text.max_w(px(190.)))
                .when(stacked, |text| text.w_full().line_height(px(12.)))
                .truncate()
                .text_size(px(11.))
                .text_color(secondary_ink)
                .child(text)
                .into_any_element()
        });
        let hint = self.trailing_hint.map(|text| {
            div()
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(secondary_ink)
                .child(text)
                .into_any_element()
        });
        let trailing = self.trailing_label.map(|text| {
            div()
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(secondary_ink)
                .child(text)
                .into_any_element()
        });

        let mut content = div()
            .flex()
            .items_center()
            .gap_2()
            .when(stacked, |row| row.gap(px(6.)))
            .when(full_width, |row| row.w_full())
            .min_w(px(0.))
            .when_some(leading, |row, element| row.child(element))
            .when_some(icon, |row, element| row.child(element));
        if stacked {
            content = content.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(label)
                    .when_some(secondary, |column, text| column.child(text)),
            );
        } else {
            content = content
                .child(label)
                .when_some(secondary, |row, text| row.child(text));
        }
        let is_lens_choice = self.choice_style == ChoiceStyle::SeaGlassLens;
        let choice_tint = is_lens_choice
            .then(|| sea_glass_lens_layer(self.id.clone(), selected, enabled, tokens));
        let face_selected = if is_lens_choice {
            None
        } else {
            Self::face_selected(interactive, selected)
        };
        let face_style = if is_lens_choice {
            pebble::Style::rounded().without_press_tint()
        } else {
            pebble::Style::rounded()
        };
        let content = content
            .when_some(hint, |row, text| row.child(text))
            .when_some(trailing, |row, text| row.child(text))
            // Reserve clean breathing room for the trailing sea-glass dewdrop bead.
            .when(is_lens_choice, |row| row.pr(px(30.)));
        let built = pebble::attach_face(base, radius, tokens, interactive, move |pressure_layer| {
            div()
                .relative()
                .when(is_lens_choice, |row| {
                    row.overflow_hidden().rounded(px(radius))
                })
                .when(full_width, |row| row.w_full())
                .min_h(px(tokens.controls.target))
                .px_2()
                .when(stacked, |row| row.px(px(6.)).py(px(4.)))
                .flex()
                .items_center()
                .gap_2()
                .when(stacked, |row| row.gap(px(6.)))
                .child(pebble::face_layer(
                    face_selected,
                    enabled,
                    face_style,
                    radius,
                    tokens,
                ))
                .when_some(choice_tint, |row, tint| row.child(tint))
                .when_some(pressure_layer, |row, layer| row.child(layer))
                .child(content)
                .into_any_element()
        });
        match press_wrap {
            RowPress::Block => {
                // Disabled rows still consume presses, so the panel beneath
                // them does not depress.
                controls::block_panel_press(built.opacity(0.5)).into_any_element()
            }
            RowPress::Projective | RowPress::None => built.into_any_element(),
        }
    }
}

/// Convenience constructor for [`Row::new`].
pub fn row(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Row {
    Row::new(id, label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_row_without_on_click_uses_no_press_physics() {
        let tokens = Tokens::default();
        let passive = Row::new("passive", "Passive");
        assert_eq!(
            passive.press_wrap(ControlState::Resting),
            RowPress::None,
            "a row without on_click must not use projective press"
        );
        let clickable = Row::new("clickable", "Clickable").on_click(|_, _, _| {});
        assert_eq!(
            clickable.press_wrap(ControlState::Resting),
            RowPress::Projective,
            "a clickable row keeps projective press"
        );
        let disabled = Row::new("disabled", "Disabled")
            .on_click(|_, _, _| {})
            .disabled(true);
        assert_eq!(
            disabled.press_wrap(ControlState::Disabled),
            RowPress::Block,
            "a disabled row must keep block_panel_press"
        );
        let _ = passive.build(&tokens);
    }

    #[test]
    fn test_ui_row_selected_sets_default_accessibility_and_preserves_overrides() {
        let selected = Row::new("a", "A").selected(true);
        assert_eq!(selected.resolved_aria_selected(), Some(true));
        let unselected = Row::new("b", "B").selected(false);
        assert_eq!(unselected.resolved_aria_selected(), Some(false));

        let explicit_after = Row::new("c", "C").selected(true).aria_selected(false);
        assert_eq!(explicit_after.resolved_aria_selected(), Some(false));
        let explicit_before = Row::new("d", "D").aria_selected(false).selected(true);
        assert_eq!(explicit_before.resolved_aria_selected(), Some(false));
        let toggled_after = Row::new("e", "E").selected(true).aria_toggled(false);
        assert_eq!(toggled_after.resolved_aria_selected(), None);
        assert_eq!(toggled_after.aria_toggled, Some(false));
        let toggled_before = Row::new("f", "F").aria_toggled(true).selected(true);
        assert_eq!(toggled_before.resolved_aria_selected(), None);
        assert_eq!(toggled_before.aria_toggled, Some(true));
    }

    #[test]
    fn test_ui_row_full_width_fit_content_and_stacked_layout() {
        let tokens = Tokens::default();
        let fit = Row::new("tile", "Terminal")
            .full_width(false)
            .stacked(true)
            .secondary("Ctrl+Alt+T");
        assert!(!fit.full_width);
        assert!(fit.stacked);
        assert_eq!(fit.secondary.as_deref(), Some("Ctrl+Alt+T"));
        let _ = fit.build(&tokens);

        let default = Row::new("full", "Full");
        assert!(default.full_width);
        assert!(!default.stacked);
        let _ = default.build(&tokens);
    }

    #[test]
    fn test_ui_row_aria_keyshortcuts_and_active_descendant() {
        let tokens = Tokens::default();
        let default = Row::new("plain", "Plain");
        assert!(default.aria_keyshortcuts.is_none());
        assert!(!default.aria_active_descendant);
        assert_eq!(default.resolved_aria_selected(), None);
        let _ = default.build(&tokens);

        let annotated = Row::new("item", "New Tab")
            .selected(true)
            .aria_keyshortcuts("Control+T")
            .aria_active_descendant();
        assert_eq!(annotated.aria_keyshortcuts.as_deref(), Some("Control+T"));
        assert!(annotated.aria_active_descendant);
        assert_eq!(annotated.resolved_aria_selected(), Some(true));
        let _ = annotated.build(&tokens);
    }

    #[test]
    fn test_ui_row_passive_skips_hover_and_unselected_face() {
        assert!(!Row::hover_mark(false));
        assert!(Row::hover_mark(true));
        assert_eq!(Row::face_selected(false, false), None);
        assert_eq!(Row::face_selected(false, true), Some(true));
        assert_eq!(Row::face_selected(true, false), Some(false));
        assert_eq!(Row::face_selected(true, true), Some(true));
    }

    #[test]
    fn test_row_radio_choice_defaults_and_style() {
        let tokens = Tokens::default();
        let default = Row::new("plain", "Plain");
        assert_eq!(default.choice_style, ChoiceStyle::None);

        let selected = Row::new("opt-a", "Option A").radio_choice(true);
        assert_eq!(selected.role, Some(Role::RadioButton));
        assert_eq!(selected.choice_style, ChoiceStyle::SeaGlassLens);
        assert_eq!(selected.selected, Some(true));
        assert_eq!(selected.state, ControlState::Selected);
        assert_eq!(selected.aria_toggled, Some(true));
        assert_eq!(selected.resolved_aria_selected(), None);
        assert_eq!(
            selected.press_wrap(ControlState::Selected),
            RowPress::None,
            "passive selected radio choice must not install pressure tracking"
        );
        let _ = selected.build(&tokens);

        let unselected = Row::new("opt-b", "Option B").radio_choice(false);
        assert_eq!(unselected.role, Some(Role::RadioButton));
        assert_eq!(unselected.choice_style, ChoiceStyle::SeaGlassLens);
        assert_eq!(unselected.selected, Some(false));
        assert_eq!(unselected.state, ControlState::Resting);
        assert_eq!(unselected.aria_toggled, Some(false));
        let _ = unselected.build(&tokens);
    }

    #[test]
    fn test_row_choice_lens_motion_and_geometry() -> Result<(), meniscus_core::Error> {
        let start = Instant::now();
        let duration = Duration::from_millis(200);
        let ease = CubicBezier::new(0.22, 1.0, 0.36, 1.0)?;

        let state = ChoiceLensState::new(0., 1., start);
        assert_eq!(state.position(start, duration, ease), 0.);
        let mid = state.position(start + Duration::from_millis(100), duration, ease);
        assert!(mid > 0. && mid < 1.);
        assert_eq!(
            state.position(start + Duration::from_millis(250), duration, ease),
            1.
        );

        // Reversing mid-flight starts from the current eased position.
        let reversed = state.retarget(0., start + Duration::from_millis(100), duration, ease);
        assert_eq!(reversed.target(), 0.);
        assert!((reversed.from - mid).abs() < 1e-5);

        // Reduced motion (Duration::ZERO) snaps immediately.
        assert_eq!(state.position(start, Duration::ZERO, ease), 1.);

        let (off_left, off_w, off_bead) = choice_lens_geometry(0.);
        let (on_left, on_w, on_bead) = choice_lens_geometry(1.);
        assert!((off_left - 1.).abs() < 1e-5);
        assert_eq!(off_w, 0.);
        assert_eq!(off_bead, BEAD_MIN_WIDTH);
        assert!((on_left + on_w - 1.).abs() < 1e-5);
        assert!((on_w - LENS_MAX_WIDTH_RATIO).abs() < 1e-5);
        assert_eq!(on_bead, BEAD_MAX_WIDTH);
        assert!(on_left > 0.25, "selected lens leaves left side colorless");
        Ok(())
    }

    #[test]
    fn test_row_radio_choice_aria_override_and_disabled() {
        let tokens = Tokens::default();
        let toggled_before = Row::new("a", "A").aria_toggled(false).radio_choice(true);
        assert_eq!(toggled_before.aria_toggled, Some(false));
        assert_eq!(toggled_before.resolved_aria_selected(), None);

        let toggled_after = Row::new("b", "B").radio_choice(true).aria_toggled(false);
        assert_eq!(toggled_after.aria_toggled, Some(false));
        assert_eq!(toggled_after.resolved_aria_selected(), None);

        let selected_before = Row::new("c", "C").aria_selected(false).radio_choice(true);
        assert_eq!(selected_before.aria_toggled, None);
        assert_eq!(selected_before.resolved_aria_selected(), Some(false));

        let selected_after = Row::new("d", "D").radio_choice(true).aria_selected(false);
        assert_eq!(selected_after.resolved_aria_selected(), Some(false));

        let disabled = Row::new("e", "E").radio_choice(true).disabled(true);
        assert_eq!(disabled.press_wrap(ControlState::Disabled), RowPress::Block);
        let _ = disabled.build(&tokens);
    }
}
