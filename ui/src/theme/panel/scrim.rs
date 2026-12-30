//! Shared in-window dismiss scrim helpers for popovers and floating panels.
//!
//! Callers should guard mounting with [`should_mount_scrim`] (or use
//! [`dismiss_scrim_when`]) so pointer events are never swallowed while a panel
//! is retracting after its target returns to `0.0`.

use gpui::{App, Div, ElementId, FocusHandle, SharedString, Stateful, Window, div, prelude::*};

/// Return `true` only when a popover is open and targeting a visible state.
///
/// Once the target reaches `0.0` (during retract animation or when closed), the
/// scrim must not mount so clicks pass through to underlying controls.
pub fn should_mount_scrim(open: bool, target: f32) -> bool {
    open && target > 0.0
}

/// Build a full-viewport invisible scrim that intercepts pointer-down events,
/// stops propagation, and invokes `on_dismiss`.
pub fn dismiss_scrim(
    id: impl Into<SharedString>,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    dismiss_scrim_with_focus_return(id, None, on_dismiss)
}

/// Build a full-viewport dismiss scrim that optionally restores focus to
/// `return_focus` before invoking `on_dismiss`.
pub fn dismiss_scrim_with_focus_return(
    id: impl Into<SharedString>,
    return_focus: Option<FocusHandle>,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(ElementId::from(id.into()))
        .absolute()
        .inset_0()
        .occlude()
        .on_any_mouse_down(move |_, window, cx| {
            cx.stop_propagation();
            if let Some(handle) = return_focus.as_ref() {
                window.focus(handle, cx);
            }
            on_dismiss(window, cx);
        })
}

/// Build a dismiss scrim only when [`should_mount_scrim`] returns `true`.
pub fn dismiss_scrim_when(
    id: impl Into<SharedString>,
    open: bool,
    target: f32,
    return_focus: Option<FocusHandle>,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> Option<Stateful<Div>> {
    should_mount_scrim(open, target)
        .then(|| dismiss_scrim_with_focus_return(id, return_focus, on_dismiss))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_panel_scrim_should_mount_matrix() {
        assert!(!should_mount_scrim(false, 0.0));
        assert!(!should_mount_scrim(false, 1.0));
        assert!(!should_mount_scrim(true, 0.0));
        assert!(!should_mount_scrim(true, -0.5));
        assert!(should_mount_scrim(true, 0.5));
        assert!(should_mount_scrim(true, 1.0));
    }

    #[test]
    fn test_panel_scrim_when_returns_none_when_retracting_or_closed() {
        assert!(dismiss_scrim_when("scrim-closed", false, 0.0, None, |_, _| {}).is_none());
        assert!(dismiss_scrim_when("scrim-retract", true, 0.0, None, |_, _| {}).is_none());
        assert!(dismiss_scrim_when("scrim-open", true, 1.0, None, |_, _| {}).is_some());
    }
}
