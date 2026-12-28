//! Default R-suite application framework.
//!
//! [`MeniscusApp`] flips ownership so the framework manages window framing,
//! accessibility defaults, compositor blur resolution, focus restoration,
//! [`SmoothResize`] tracking, and font/emoji startup, while applications own
//! domain state and content views.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, AppContext as _, Context, FocusHandle, IntoElement, Pixels, Render, Size,
    Window, WindowBounds, WindowHandle, WindowOptions, div, prelude::*, size,
};

use crate::fonts;
use crate::icons;
use crate::theme::smooth_resize::SmoothResize;
use crate::theme::{BlurCapability, Meniscus, Preferences, Tokens};

/// Static metadata declared by an application at startup.
#[derive(Clone, Debug, PartialEq)]
pub struct AppConfig {
    /// Application identifier (e.g., reverse-DNS desktop ID).
    pub app_id: String,

    /// Default window title.
    pub title: String,

    /// Optional initial window size.
    pub default_size: Option<Size<Pixels>>,

    /// Request a standard xdg-toplevel window. Shell hosts set `false`.
    pub open_toplevel: bool,

    /// Optional cgroup slice hint for per-window process grouping.
    pub cgroup_slice: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            app_id: "org.rsuite.app".into(),
            title: "Meniscus App".into(),
            default_size: None,
            open_toplevel: true,
            cgroup_slice: None,
        }
    }
}

impl AppConfig {
    /// Set the default window title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the application identifier.
    pub fn with_app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = app_id.into();
        self
    }

    /// Set the initial window size.
    pub fn with_default_size(mut self, width: Pixels, height: Pixels) -> Self {
        self.default_size = Some(size(width, height));
        self
    }

    /// Set whether to open a standard xdg-toplevel window on startup.
    pub fn with_open_toplevel(mut self, open_toplevel: bool) -> Self {
        self.open_toplevel = open_toplevel;
        self
    }

    /// Set an optional cgroup slice hint for per-window process grouping.
    pub fn with_cgroup_slice(mut self, slice: impl Into<String>) -> Self {
        self.cgroup_slice = Some(slice.into());
        self
    }
}

/// Specification for a single window in a multi-window application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSpec {
    pub title: String,
    pub cgroup_slice: Option<String>,
}

impl WindowSpec {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            cgroup_slice: None,
        }
    }

    pub fn with_cgroup_slice(mut self, slice: impl Into<String>) -> Self {
        self.cgroup_slice = Some(slice.into());
        self
    }
}

/// Per-window controller trait for complex multi-window applications.
pub trait WindowApp: 'static {
    fn window_spec(&self) -> WindowSpec;
}

/// Host services and theme state owned by [`AppHost`].
pub struct AppContext {
    tokens: Tokens,
    preferences: Preferences,
    blur: BlurCapability,
    resize: SmoothResize,
    last_settled_size: Option<Size<Pixels>>,
    focus: FocusHandle,
}

impl AppContext {
    /// Create a new [`AppContext`] with the given preferences, blur capability, and root focus handle.
    pub fn new(mut preferences: Preferences, blur: BlurCapability, focus: FocusHandle) -> Self {
        preferences.compositor_blur = blur;
        let tokens = Tokens::new(Meniscus::default(), preferences);
        Self {
            tokens,
            preferences,
            blur,
            resize: SmoothResize::default(),
            last_settled_size: None,
            focus,
        }
    }

    /// Current resolved design tokens.
    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }

    /// Current accessibility and appearance preferences.
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    /// Current compositor blur capability.
    pub fn blur_capability(&self) -> BlurCapability {
        self.blur
    }

    /// Whether opaque fallbacks are active (unknown/unsupported blur, reduced transparency, or high contrast).
    pub fn is_opaque(&self) -> bool {
        !matches!(self.blur, BlurCapability::Supported)
            || self.preferences.reduced_transparency
            || self.preferences.high_contrast
    }

    /// Whether reduced motion is active.
    pub fn reduced_motion(&self) -> bool {
        self.preferences.reduced_motion
    }

    /// Persistent root focus handle for the hosted window.
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// Current [`SmoothResize`] tracker for the window.
    pub fn resize(&self) -> &SmoothResize {
        &self.resize
    }

    /// Update preferences, keeping the current [`BlurCapability`] in sync with tokens.
    pub fn set_preferences(&mut self, mut preferences: Preferences) {
        preferences.compositor_blur = self.blur;
        self.preferences = preferences;
        self.tokens.set_preferences(self.preferences);
    }

    /// Update compositor blur capability and refresh tokens.
    pub fn set_blur_capability(&mut self, blur: BlurCapability) {
        self.blur = blur;
        self.preferences.compositor_blur = blur;
        self.tokens.set_compositor_blur(blur);
    }

    /// Advance the [`SmoothResize`] tracker toward `bounds` and return the newly settled size, if any.
    pub fn update_resize(
        &mut self,
        bounds: gpui::Bounds<Pixels>,
        now: Instant,
    ) -> Option<Size<Pixels>> {
        self.resize
            .resize_to(bounds, now, self.preferences.reduced_motion);
        self.resize.tick(now);
        let settled = self.resize.settled_size();
        if settled.is_some() && settled != self.last_settled_size {
            self.last_settled_size = settled;
            return settled;
        }
        None
    }

    /// Restore the host's root focus handle after the next two frames if the previously focused
    /// element is no longer rendered.
    pub fn restore_focus_after_render(&self, window: &Window) {
        let focus = self.focus.clone();
        window.on_next_frame(move |window, _| {
            let focus = focus.clone();
            window.on_next_frame(move |window, cx| {
                if window
                    .focused(cx)
                    .is_some_and(|focused| !focused.is_rendered(window))
                {
                    window.focus(&focus, cx);
                }
            });
        });
    }

    /// Open a secondary [`MeniscusApp`] window from within an existing host context.
    pub fn open_window<A: MeniscusApp>(
        cx: &mut App,
    ) -> gpui::Task<gpui::Result<WindowHandle<AppHost<A>>>> {
        open_window::<A>(cx)
    }
}

/// Application trait implemented by R-suite apps hosted by [`AppHost`].
pub trait MeniscusApp: 'static + Sized {
    /// Static startup metadata for the application.
    fn config() -> AppConfig {
        AppConfig::default()
    }

    /// Initialize application state with the host [`AppContext`].
    fn init(ctx: &mut AppContext, window: &mut Window, cx: &mut Context<AppHost<Self>>) -> Self;

    /// Render the application's content inside the host-owned window shell.
    fn render_content(
        &mut self,
        ctx: &mut AppContext,
        window: &mut Window,
        cx: &mut Context<AppHost<Self>>,
    ) -> AnyElement;

    /// Called once after a [`SmoothResize`] transition settles to a new size.
    fn on_resize_settled(
        &mut self,
        _size: Size<Pixels>,
        _ctx: &mut AppContext,
        _window: &mut Window,
        _cx: &mut Context<AppHost<Self>>,
    ) {
    }

    /// Called when preferences change through the host.
    fn on_preferences_changed(
        &mut self,
        _preferences: &Preferences,
        _ctx: &mut AppContext,
        _cx: &mut Context<AppHost<Self>>,
    ) {
    }
}

/// GPUI [`Render`] wrapper that owns window shell framing, focus restoration,
/// blur/opaque resolution, and [`SmoothResize`] ticking.
///
/// Resource-smart animation gating note: ambient animations and pointer-light
/// loops should pause when the window is unfocused, hidden, or under
/// `reduced_motion`, and damage should stay scoped to the animated subtree.
pub struct AppHost<A: MeniscusApp> {
    ctx: AppContext,
    app: A,
}

impl<A: MeniscusApp> AppHost<A> {
    /// Create a new [`AppHost`] for an application window.
    pub fn new(
        preferences: Preferences,
        blur: BlurCapability,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut ctx = AppContext::new(preferences, blur, focus);
        let app = A::init(&mut ctx, window, cx);
        Self { ctx, app }
    }

    /// Borrow the host [`AppContext`].
    pub fn app_context(&self) -> &AppContext {
        &self.ctx
    }

    /// Mutably borrow the host [`AppContext`].
    pub fn app_context_mut(&mut self) -> &mut AppContext {
        &mut self.ctx
    }

    /// Borrow the hosted application state.
    pub fn app(&self) -> &A {
        &self.app
    }

    /// Mutably borrow the hosted application state.
    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }
}

impl<A: MeniscusApp> Render for AppHost<A> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(settled) = self.ctx.update_resize(window.bounds(), Instant::now()) {
            self.app
                .on_resize_settled(settled, &mut self.ctx, window, cx);
        }
        let content = self.app.render_content(&mut self.ctx, window, cx);
        let focus = self.ctx.focus_handle().clone();
        div()
            .id("meniscus-app-shell")
            .track_focus(&focus)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            })
            .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            .size_full()
            .child(content)
    }
}

/// Open a typed [`MeniscusApp`] window using its [`AppConfig`].
pub fn open_window<A: MeniscusApp>(
    cx: &mut App,
) -> gpui::Task<gpui::Result<WindowHandle<AppHost<A>>>> {
    let config = A::config();
    let mut options = WindowOptions::default();
    if let Some(default_size) = config.default_size {
        options.window_bounds = Some(WindowBounds::Windowed(gpui::Bounds::centered(
            None,
            default_size,
            cx,
        )));
    }
    cx.open_window(options, move |window, cx| {
        window.set_window_title(&config.title);
        cx.new(|cx| AppHost::new(Preferences::default(), BlurCapability::Unknown, window, cx))
    })
}

/// Boot a single-window [`MeniscusApp`] process with fontconfig and emoji fallback.
pub fn run_app<A: MeniscusApp>() {
    let config = A::config();
    let (families, font_files) = fonts::FontPreferences::default().resolve_fontconfig_with_files();
    gpui_platform::application()
        .with_assets(icons::Assets)
        .run(move |cx| {
            let text_system = std::sync::Arc::clone(cx.text_system());
            let installed = text_system.all_font_names();
            let font_file = fonts::resolve_emoji_font_file(font_files.emoji.as_deref());
            cx.set_global(families);
            let emoji_task = cx.background_executor().spawn(async move {
                fonts::load_emoji_fallback(&text_system, &installed, font_file.as_deref());
            });
            cx.spawn(async move |cx| {
                emoji_task.await;
                cx.update(|cx| cx.refresh_windows());
            })
            .detach();
            if config.open_toplevel {
                let title = config.title.clone();
                let task = open_window::<A>(cx);
                cx.spawn(async move |_| {
                    if let Err(error) = task.await {
                        eprintln!("Cannot open window '{title}': {error}");
                        std::process::exit(1);
                    }
                })
                .detach();
            }
            cx.activate(true);
        });
}

/// Typed outcome of a picker, modal, or app exit flow.
///
/// A picker window resolves to either a typed value ([`AppOutcome::Accepted`])
/// or to [`AppOutcome::Cancelled`] when the user cancels or the window is
/// dropped without resolving.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppOutcome<T> {
    /// The flow completed successfully with a typed value.
    Accepted(T),
    /// The flow was cancelled (user action, window close, or drop without resolve).
    Cancelled,
}

/// A one-shot exit/result slot for picker and modal windows.
///
/// Resolves exactly once. [`ExitSlot::resolve`] is idempotent: only the first
/// call takes effect and returns `true`; later calls return `false` and never
/// panic. Dropping the slot without resolving reports
/// [`AppOutcome::Cancelled`] when consumed with [`ExitSlot::into_outcome`].
///
/// This is single-threaded (`Rc<RefCell<...>>`) to match GPUI's entity/window
/// model (see [`crate::tab_group::GroupedTabReveal`]). A background D-Bus
/// portal listener must marshal its resolution onto the GPUI thread — for
/// example by sending the outcome over a channel consumed in `cx.spawn` —
/// before calling [`ExitSlot::resolve`].
#[derive(Clone)]
pub struct ExitSlot<T> {
    inner: Rc<RefCell<ExitSlotInner<T>>>,
}

struct ExitSlotInner<T> {
    outcome: Option<AppOutcome<T>>,
}

impl<T> ExitSlot<T> {
    /// Create a new unresolved exit slot.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(ExitSlotInner { outcome: None })),
        }
    }

    /// Resolve the slot exactly once.
    ///
    /// Returns `true` if this call performed the resolution (the first one).
    /// Subsequent calls return `false` and leave the existing outcome untouched.
    /// Never panics, even on double-resolve.
    pub fn resolve(&self, outcome: AppOutcome<T>) -> bool {
        let mut inner = self.inner.borrow_mut();
        if inner.outcome.is_some() {
            return false;
        }
        inner.outcome = Some(outcome);
        true
    }

    /// Whether the slot has been resolved.
    pub fn is_resolved(&self) -> bool {
        self.inner.borrow().outcome.is_some()
    }

    /// Observe the current outcome without consuming the slot.
    ///
    /// Returns `None` until the slot is resolved. Requires `T: Clone` because
    /// the stored outcome is copied out.
    pub fn outcome(&self) -> Option<AppOutcome<T>>
    where
        T: Clone,
    {
        self.inner.borrow().outcome.clone()
    }

    /// Consume the slot and return its outcome, or
    /// [`AppOutcome::Cancelled`] if it was never resolved.
    ///
    /// The `T: Clone` bound is unconditional because the implementation is
    /// one function, not two paths: when this is the last handle, the stored
    /// value is moved out without cloning, but when another handle is still
    /// alive the stored outcome is cloned out for this handle and the other
    /// handle keeps observing the same outcome.
    pub fn into_outcome(self) -> AppOutcome<T>
    where
        T: Clone,
    {
        match Rc::try_unwrap(self.inner) {
            Ok(rc) => rc.into_inner().outcome.unwrap_or(AppOutcome::Cancelled),
            Err(rc) => rc.borrow().outcome.clone().unwrap_or(AppOutcome::Cancelled),
        }
    }
}

impl<T> Default for ExitSlot<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Point, px};

    #[test]
    fn test_app_config_defaults_and_builders() {
        let default = AppConfig::default();
        assert_eq!(default.app_id, "org.rsuite.app");
        assert_eq!(default.title, "Meniscus App");
        assert!(default.default_size.is_none());
        assert!(default.open_toplevel);

        let custom = AppConfig::default()
            .with_app_id("org.rsuite.gallery")
            .with_title("Meniscus Gallery")
            .with_default_size(px(1280.), px(720.))
            .with_open_toplevel(false);

        assert_eq!(custom.app_id, "org.rsuite.gallery");
        assert_eq!(custom.title, "Meniscus Gallery");
        assert_eq!(custom.default_size, Some(size(px(1280.), px(720.))));
        assert!(!custom.open_toplevel);
    }

    #[test]
    fn test_app_config_with_cgroup_slice() {
        assert!(AppConfig::default().cgroup_slice.is_none());
        let config = AppConfig::default().with_cgroup_slice("apps.slice");
        assert_eq!(config.cgroup_slice.as_deref(), Some("apps.slice"));
        assert_eq!(config.title, "Meniscus App");
    }

    #[test]
    fn test_window_spec_new_and_with_cgroup_slice() {
        let spec = WindowSpec::new("Editor");
        assert_eq!(spec.title, "Editor");
        assert!(spec.cgroup_slice.is_none());

        let spec = spec.with_cgroup_slice("apps.slice");
        assert_eq!(spec.title, "Editor");
        assert_eq!(spec.cgroup_slice.as_deref(), Some("apps.slice"));
        assert_eq!(
            spec,
            WindowSpec {
                title: "Editor".into(),
                cgroup_slice: Some("apps.slice".into()),
            }
        );
    }

    #[gpui::test]
    fn test_app_context_opaque_and_blur_resolution(cx: &mut gpui::TestAppContext) {
        let focus = cx.update(|cx| cx.focus_handle());
        let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
        assert!(!ctx.is_opaque());
        assert_eq!(ctx.blur_capability(), BlurCapability::Supported);

        ctx.set_blur_capability(BlurCapability::Unsupported);
        assert!(ctx.is_opaque());
        assert_eq!(
            ctx.preferences().compositor_blur,
            BlurCapability::Unsupported
        );

        ctx.set_blur_capability(BlurCapability::Supported);
        assert!(!ctx.is_opaque());

        let mut prefs = *ctx.preferences();
        prefs.reduced_transparency = true;
        ctx.set_preferences(prefs);
        assert!(ctx.is_opaque());
        assert_eq!(ctx.preferences().compositor_blur, BlurCapability::Supported);
    }

    #[gpui::test]
    fn test_app_context_resize_settled_delivery(cx: &mut gpui::TestAppContext) {
        let focus = cx.update(|cx| cx.focus_handle());
        let prefs = Preferences {
            reduced_motion: true,
            ..Default::default()
        };
        let mut ctx = AppContext::new(prefs, BlurCapability::Supported, focus);

        let now = Instant::now();
        let bounds = gpui::Bounds::new(Point::new(px(0.), px(0.)), size(px(800.), px(600.)));
        assert_eq!(
            ctx.update_resize(bounds, now),
            Some(size(px(800.), px(600.)))
        );
        // Repeated same size does not re-emit settled.
        assert_eq!(ctx.update_resize(bounds, now), None);

        let next = gpui::Bounds::new(Point::new(px(0.), px(0.)), size(px(1024.), px(768.)));
        assert_eq!(
            ctx.update_resize(next, now),
            Some(size(px(1024.), px(768.)))
        );
    }

    #[test]
    fn test_exit_slot_resolve_accepted() {
        let slot = ExitSlot::<i32>::new();
        assert!(!slot.is_resolved());
        assert!(slot.resolve(AppOutcome::Accepted(42)));
        assert!(slot.is_resolved());
        assert_eq!(slot.outcome(), Some(AppOutcome::Accepted(42)));
    }

    #[test]
    fn test_exit_slot_resolve_cancelled() {
        let slot = ExitSlot::<String>::new();
        assert!(slot.resolve(AppOutcome::Cancelled));
        assert!(slot.is_resolved());
        assert_eq!(slot.outcome(), Some(AppOutcome::Cancelled));
    }

    #[test]
    fn test_exit_slot_double_resolve_is_idempotent() {
        let slot = ExitSlot::<i32>::new();
        assert!(slot.resolve(AppOutcome::Accepted(1)));
        assert!(!slot.resolve(AppOutcome::Accepted(2)));
        assert!(!slot.resolve(AppOutcome::Cancelled));
        assert_eq!(slot.outcome(), Some(AppOutcome::Accepted(1)));
    }

    #[test]
    fn test_exit_slot_into_outcome_with_live_clone_returns_resolved() {
        let slot = ExitSlot::<i32>::new();
        let other = slot.clone();
        assert!(slot.resolve(AppOutcome::Accepted(11)));
        // Err branch: another handle is alive, so the outcome is cloned out.
        assert_eq!(slot.into_outcome(), AppOutcome::Accepted(11));
        // The surviving handle still observes the same single outcome.
        assert_eq!(other.outcome(), Some(AppOutcome::Accepted(11)));
        assert!(other.is_resolved());
    }

    #[test]
    fn test_exit_slot_into_outcome_with_live_clone_unresolved_is_cancelled() {
        let slot = ExitSlot::<i32>::new();
        let _other = slot.clone();
        // Err branch with no resolution reports Cancelled.
        assert_eq!(slot.into_outcome(), AppOutcome::Cancelled);
    }

    #[test]
    fn test_exit_slot_drop_without_resolve_is_cancelled() {
        let outcome = {
            let slot = ExitSlot::<i32>::new();
            // Intentionally never resolved.
            slot.into_outcome()
        };
        assert_eq!(outcome, AppOutcome::Cancelled);
    }

    #[test]
    fn test_exit_slot_clone_handle_resolves_once() {
        let slot = ExitSlot::<i32>::new();
        let handle = slot.clone();
        assert!(slot.resolve(AppOutcome::Accepted(7)));
        // The second handle observes the same single resolution.
        assert!(!handle.resolve(AppOutcome::Accepted(8)));
        assert_eq!(slot.outcome(), Some(AppOutcome::Accepted(7)));
        assert_eq!(handle.outcome(), Some(AppOutcome::Accepted(7)));
    }
}
