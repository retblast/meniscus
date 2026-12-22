//! Selectable row and list-item component.
//!
//! [`Row`] is the recommended path for launcher results, clipboard entries,
//! settings options, system-menu rows and dock/sidebar items. It composes the
//! shared projective ghost face, press content, keyboard focus ring and
//! selection hug, so views do not hand-build that pattern.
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
//! The older `controls::ghost` and `controls::ghost_face` helpers are
//! retired. Use [`Row`] for rows and list items, and
//! [`controls::projective_ghost`] directly only for a non-row ghost control.

use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, IntoElement, MouseButton,
    MouseDownEvent, Role, SharedString, Toggled, Window, div, prelude::*, px,
};

use crate::icons::{IconName, icon as render_icon};
use crate::theme::{ControlState, Tokens, controls, materials};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type RightClickHandler = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Builder for one selectable row or list item.
pub struct Row {
    id: SharedString,
    label: SharedString,
    state: ControlState,
    role: Option<Role>,
    aria_label: Option<SharedString>,
    aria_selected: Option<bool>,
    aria_toggled: Option<bool>,
    leading_icon: Option<IconName>,
    leading_icon_ink: Option<gpui::Rgba>,
    leading: Option<AnyElement>,
    secondary: Option<SharedString>,
    trailing_hint: Option<SharedString>,
    trailing_label: Option<SharedString>,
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
            aria_selected: None,
            aria_toggled: None,
            leading_icon: None,
            leading_icon_ink: None,
            leading: None,
            secondary: None,
            trailing_hint: None,
            trailing_label: None,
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

    /// Mark the row selected. Selection draws the shared hug.
    pub fn selected(mut self, selected: bool) -> Self {
        self.state = if selected {
            ControlState::Selected
        } else {
            ControlState::Resting
        };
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

    /// Build the row element with resolved tokens.
    pub fn build(self, tokens: &Tokens) -> AnyElement {
        let state = if self.disabled {
            ControlState::Disabled
        } else {
            self.state
        };
        let selected = state == ControlState::Selected;
        let radius = if selected {
            tokens.radii.chip
        } else {
            tokens.radii.button
        };
        let (_, _, ink) = controls::ghost_style(state, tokens);
        let secondary_ink = materials::to_rgba(tokens.text.frost_2);
        let role = self.role.unwrap_or(Role::Button);
        let aria_label = self.aria_label.unwrap_or_else(|| self.label.clone());
        let focus_handle = self.focus_handle;
        let has_pointer_click = self.on_click.is_some();

        let base = div()
            .id(ElementId::from(self.id.clone()))
            .debug_selector({
                let id = self.id.clone();
                move || id.to_string()
            })
            .role(role)
            .aria_label(aria_label)
            .w_full()
            .px_2()
            .min_h(px(tokens.controls.target))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(13.))
            .when_some(self.aria_selected, |row, value| row.aria_selected(value))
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

        let mut base = controls::ghost_face_projective(base, radius, tokens, state);
        if state != ControlState::Disabled {
            if let Some(handle) = focus_handle {
                base = base.track_focus(&handle);
            } else if self.focusable {
                base = base.focusable().tab_index(0);
            }
            if state == ControlState::Focused {
                base = controls::focus_ring_forced(base, radius, tokens);
            } else if self.focusable {
                base = controls::focus_ring(base, radius, tokens);
            }
        }

        let icon_ink = self.leading_icon_ink.unwrap_or(ink);
        let leading = self
            .leading
            .map(|element| controls::press_content(element, tokens));
        let icon = self
            .leading_icon
            .map(|name| controls::press_content(render_icon(name, icon_ink), tokens));
        let label = controls::press_content(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .when(selected, |label| label.font_weight(FontWeight::SEMIBOLD))
                .child(self.label.clone()),
            tokens,
        );
        let secondary = self.secondary.map(|text| {
            controls::press_content(
                div()
                    .max_w(px(190.))
                    .truncate()
                    .text_size(px(11.))
                    .text_color(secondary_ink)
                    .child(text),
                tokens,
            )
        });
        let hint = self.trailing_hint.map(|text| {
            controls::press_content(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(secondary_ink)
                    .child(text),
                tokens,
            )
        });
        let trailing = self.trailing_label.map(|text| {
            controls::press_content(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(secondary_ink)
                    .child(text),
                tokens,
            )
        });

        let content = div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .min_w(px(0.))
            .when_some(leading, |row, element| row.child(element))
            .when_some(icon, |row, element| row.child(element))
            .child(label)
            .when_some(secondary, |row, text| row.child(text))
            .when_some(hint, |row, text| row.child(text))
            .when_some(trailing, |row, text| row.child(text));
        let built = base.child(content);
        let built: AnyElement = if state == ControlState::Disabled || !has_pointer_click {
            // Disabled rows still consume presses, so the panel beneath them
            // does not depress.
            if state == ControlState::Disabled {
                controls::block_panel_press(built).into_any_element()
            } else {
                controls::projective_press(built, tokens).into_any_element()
            }
        } else {
            controls::projective_press(built, tokens).into_any_element()
        };
        built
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
    fn test_ui_row_resolves_state_and_selection() {
        let tokens = Tokens::default();
        let _ = row("id", "Label")
            .selected(true)
            .disabled(false)
            .build(&tokens);
        // The builder is pure state; this test guards the construction path.
        let disabled = Row::new("disabled", "Label").selected(true).disabled(true);
        assert!(disabled.disabled);
    }
}
