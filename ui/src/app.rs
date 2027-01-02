//! Default R-suite application framework.
//!
//! [`MeniscusApp`] flips ownership so the framework manages window framing,
//! accessibility defaults, compositor blur resolution, focus restoration,
//! [`SmoothResize`] tracking, and font/emoji startup, while applications own
//! domain state and content views.
//!
//! ## UI snapshots
//!
//! UI snapshot capture is opt-in and off by default. The host owns the
//! toggle state through [`Preferences::ui_snapshot_enabled`] and
//! [`AppContext::set_ui_snapshot_enabled`]; the in-window fallback toggle
//! renders only while snapshots are enabled, and `Ctrl+Shift+S` toggles the
//! state in any window, so resting chrome stays clean.
//!
//! [`AppHost::render`] syncs the toggle to
//! `Window::set_ui_snapshot_enabled` and drains requests recorded with
//! [`AppContext::request_ui_snapshot`] through
//! `Window::ui_snapshot_json`, logging each dump. The pinned GPUI
//! revision (`4c7dbb764c9881860b9fbd31472899d16ccba777`) also provides
//! `Window::ui_snapshot`, `Window::start_ui_snapshot_socket`, and
//! `GPUI_UI_SNAPSHOT` startup handling. When `GPUI_UI_SNAPSHOT_SOCKET` is
//! set, [`AppHost`] starts the snapshot socket on window creation through
//! [`start_ui_snapshot_socket_from_env`]; applications that want a custom
//! socket path can start one themselves with
//! `Window::start_ui_snapshot_socket`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;

use gpui::{
    AnyElement, App, AppContext as _, Context, FocusHandle, IntoElement, Pixels, Render, Size,
    Window, WindowBounds, WindowHandle, WindowOptions, div, prelude::*, px, size,
};

use std::sync::Arc;

use meniscus_client::materials::{
    FlushOutcome, MaterialIntent, MaterialIntentState, MaterialsBridge, MaterialsHandle,
};

use crate::fonts;
use crate::icons;
use crate::osd::{OsdNotice, OsdPresenter, PillMotion, PillRenderer};
use crate::theme::materials_v5::{
    BackdropTone, BackdropToneConfig, BackdropToneState, BackdropToneTracker, InkPolarity,
    IntentState, IntentUpdate, MaterialsV5Buffer, MaterialsV5Command, MaterialsV5Emitter,
    adaptive_scrim_enabled,
};
use crate::theme::smooth_resize::SmoothResize;
use crate::theme::{BlurCapability, Meniscus, Preferences, Tokens};
use crate::toast::{ToastData, ToastEntry, ToastPresenter, toast_card, toast_size};

/// Default interval between toast countdown redraw ticks in [`AppHost`].
pub const DEFAULT_TOAST_COUNTDOWN_INTERVAL: Duration = Duration::from_millis(100);

/// Compute the delay until the next toast countdown redraw tick.
///
/// Returns `None` when ticking is disabled, when `interval` is zero, when no
/// toast is active, when the toast is persistent or hover-suspended, or when
/// the deadline has already been reached. Under `reduced_motion`, the tick
/// snaps up to one tenth of the toast duration so wakeups match the discrete
/// 10% wipe steps.
fn next_toast_tick_delay(
    entry: Option<&ToastEntry>,
    interval: Option<Duration>,
    reduced_motion: bool,
    now: Instant,
) -> Option<Duration> {
    let interval = interval.filter(|d| !d.is_zero())?;
    let entry = entry?;
    let deadline = entry.until?;
    let remaining = deadline.checked_duration_since(now)?;
    if remaining.is_zero() {
        return None;
    }
    let step = if reduced_motion {
        entry
            .data
            .duration
            .map(|total| (total / 10).max(interval))
            .unwrap_or(interval)
    } else {
        interval
    };
    Some(step.min(remaining))
}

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

/// Detail level requested for a UI snapshot.
///
/// Mirrors `gpui::UiSnapshotMode`; [`AppHost::render`] maps it when it
/// drains the request through `Window::ui_snapshot_json`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UiSnapshotMode {
    /// Semantic accessibility nodes only.
    #[default]
    Semantic,
    /// Semantic nodes plus layout geometry.
    Layout,
    /// Semantic nodes, layout, hitboxes, text runs and painted quads.
    Full,
}

/// Start the live UI snapshot socket when `GPUI_UI_SNAPSHOT_SOCKET` is set.
///
/// Returns `None` immediately, with no window or socket work, when the
/// variable is unset or empty. When set, enables snapshot capture on
/// `window` and starts the socket at the given path, returning the handle
/// that keeps the server running. A start failure is logged and returns
/// `None` rather than failing window creation.
pub fn start_ui_snapshot_socket_from_env(
    window: &mut Window,
    cx: &mut App,
) -> Option<gpui::UiSnapshotIpcHandle> {
    let path = ui_snapshot_socket_path_from_env()?;
    window.set_ui_snapshot_enabled(true);
    match window.start_ui_snapshot_socket(path, cx) {
        Ok(handle) => {
            log::info!("UI snapshot socket started");
            Some(handle)
        }
        Err(error) => {
            log::warn!("Failed to start UI snapshot socket: {error}");
            None
        }
    }
}

/// Read the socket path from `GPUI_UI_SNAPSHOT_SOCKET`.
///
/// Returns `None` when the variable is unset, empty, or whitespace only.
fn ui_snapshot_socket_path_from_env() -> Option<std::path::PathBuf> {
    std::env::var("GPUI_UI_SNAPSHOT_SOCKET")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(std::path::PathBuf::from)
}

/// A pending UI snapshot request recorded by [`AppContext`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UiSnapshotRequest {
    /// Detail level requested.
    pub mode: UiSnapshotMode,
}

/// Host services and theme state owned by [`AppHost`].
pub struct AppContext {
    pending_snapshot: Option<UiSnapshotRequest>,
    tokens: Tokens,
    preferences: Preferences,
    blur: BlurCapability,
    resize: SmoothResize,
    last_settled_size: Option<Size<Pixels>>,
    focus: FocusHandle,
    toasts: ToastPresenter,
    toast_countdown_interval: Option<Duration>,
    osd: OsdPresenter,
    intents: MaterialsV5Buffer,
    materials_bridge: MaterialsBridge,
    backdrop_tones: BackdropToneTracker,
    backdrop_tone_config: BackdropToneConfig,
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
            toasts: ToastPresenter::default(),
            toast_countdown_interval: Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL),
            osd: OsdPresenter::default(),
            intents: MaterialsV5Buffer::default(),
            materials_bridge: MaterialsBridge::default(),
            backdrop_tones: BackdropToneTracker::default(),
            backdrop_tone_config: BackdropToneConfig::default(),
            pending_snapshot: None,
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

    /// Whether UI snapshot capture is enabled.
    pub fn ui_snapshot_enabled(&self) -> bool {
        self.preferences.ui_snapshot_enabled
    }

    /// Enable or disable UI snapshot capture.
    ///
    /// Updates [`Preferences::ui_snapshot_enabled`] through
    /// [`Self::set_preferences`] so the blur capability stays in sync.
    /// [`AppHost::render`] syncs the state to
    /// `Window::set_ui_snapshot_enabled` on the next render.
    pub fn set_ui_snapshot_enabled(&mut self, enabled: bool) {
        let mut preferences = self.preferences;
        if preferences.ui_snapshot_enabled == enabled {
            return;
        }
        preferences.ui_snapshot_enabled = enabled;
        self.set_preferences(preferences);
    }

    /// Toggle UI snapshot capture and return the new state.
    pub fn toggle_ui_snapshot(&mut self) -> bool {
        let enabled = !self.ui_snapshot_enabled();
        self.set_ui_snapshot_enabled(enabled);
        enabled
    }

    /// Record a snapshot request at `mode`.
    ///
    /// [`AppHost::render`] drains it with
    /// [`Self::take_ui_snapshot_request`] and calls
    /// `Window::ui_snapshot_json` with the mapped `gpui::UiSnapshotMode`.
    pub fn request_ui_snapshot(&mut self, mode: UiSnapshotMode) {
        self.pending_snapshot = Some(UiSnapshotRequest { mode });
    }

    /// Take the pending snapshot request, if any.
    pub fn take_ui_snapshot_request(&mut self) -> Option<UiSnapshotRequest> {
        self.pending_snapshot.take()
    }

    /// Drain a pending snapshot request and log its JSON dump.
    ///
    /// `Window::ui_snapshot_json` captures the last rendered frame, so a
    /// request drained during `render` dumps the previous frame.
    fn dump_pending_ui_snapshot(&mut self, window: &Window) {
        let Some(request) = self.take_ui_snapshot_request() else {
            return;
        };
        let mode = match request.mode {
            UiSnapshotMode::Semantic => gpui::UiSnapshotMode::Semantic,
            UiSnapshotMode::Layout => gpui::UiSnapshotMode::Layout,
            UiSnapshotMode::Full => gpui::UiSnapshotMode::Full,
        };
        log::info!("UI snapshot requested (mode={mode:?})");
        let json = window.ui_snapshot_json(gpui::UiSnapshotOptions {
            mode,
            include_hidden: false,
        });
        log::debug!("UI snapshot JSON: {json}");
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

    /// Queue a toast on the in-window overlay. The host renders it above
    /// content until its [`crate::toast::ToastData::duration`] elapses, or
    /// until dismissed when that duration is `None` (persistent).
    pub fn show_toast(&mut self, data: ToastData) {
        let version = self.toasts.revision().wrapping_add(1);
        self.toasts.present(data, version, Instant::now());
    }

    /// Queue a transient OSD notice on the in-window overlay.
    pub fn show_osd(&mut self, notice: OsdNotice) {
        self.osd.publish(notice);
    }

    /// Connect a live `meniscus_material_manager_v1` handle.
    ///
    /// Queued intents are flushed through it on the next
    /// [`Self::flush_intent_commands`] (called every render by [`AppHost`]).
    /// Until a handle is connected, flushing is a graceful no-op drop.
    pub fn connect_materials_handle(&mut self, handle: Arc<dyn MaterialsHandle>) {
        self.materials_bridge = MaterialsBridge::connect(handle);
    }

    /// Disconnect the live materials handle, if any.
    pub fn disconnect_materials_handle(&mut self) {
        self.materials_bridge.disconnect();
    }

    /// Whether a live materials handle is connected.
    pub fn materials_connected(&self) -> bool {
        self.materials_bridge.is_connected()
    }

    /// Drain queued intent commands and flush `SetIntent` updates through
    /// the connected materials handle.
    ///
    /// When disconnected (headless, or the compositor lacks the protocol)
    /// the queue is drained and every intent is counted as dropped in the
    /// returned [`FlushOutcome`]; this never panics. Non-intent commands
    /// (profiles, regions) have no client send path yet and are drained
    /// and counted as dropped as well.
    pub fn flush_intent_commands(&mut self) -> FlushOutcome {
        let mut outcome = FlushOutcome::default();
        let mut intents = Vec::new();
        for command in self.take_intent_commands() {
            match command {
                MaterialsV5Command::SetIntent(update) => intents.push(MaterialIntent {
                    region_id: update.region_id,
                    state: match update.state {
                        IntentState::Idle => MaterialIntentState::Idle,
                        IntentState::Hover => MaterialIntentState::Hover,
                        IntentState::HoverLeave => MaterialIntentState::HoverLeave,
                        IntentState::Press => MaterialIntentState::Press,
                        IntentState::Release => MaterialIntentState::Release,
                        IntentState::Activate => MaterialIntentState::Activate,
                    },
                    timestamp_ms: update.timestamp_ms,
                    anchor_x: update.anchor_x,
                    anchor_y: update.anchor_y,
                }),
                _ => outcome.dropped += 1,
            }
        }
        let flushed = self.materials_bridge.flush(&intents);
        outcome.sent += flushed.sent;
        outcome.dropped += flushed.dropped;
        outcome.failed += flushed.failed;
        outcome
    }

    /// Record a Materials v5 surface intent in the in-process queue.
    ///
    /// The update is flushed by [`Self::flush_intent_commands`] (called
    /// every render by [`AppHost`]); when no materials handle is
    /// connected the flush drops it gracefully. Drain manually with
    /// [`Self::take_intent_commands`] only for tests or custom hosts.
    pub fn set_surface_intent(&mut self, region_id: u32, state: IntentState) {
        let timestamp_ms = u32::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .as_millis(),
        )
        .unwrap_or(0);
        self.intents
            .queue(MaterialsV5Command::SetIntent(IntentUpdate {
                region_id,
                state,
                timestamp_ms,
                anchor_x: 0.,
                anchor_y: 0.,
            }));
    }

    /// Current toast entry, if any. Expiry is applied by the host render.
    pub fn current_toast(&self) -> Option<&crate::toast::ToastEntry> {
        self.toasts.current()
    }

    /// Configured interval between toast countdown redraw ticks, or `None` when disabled.
    pub fn toast_countdown_interval(&self) -> Option<Duration> {
        self.toast_countdown_interval
    }

    /// Set the interval between toast countdown redraw ticks (`None` or zero disables ticking).
    pub fn set_toast_countdown_interval(&mut self, interval: Option<Duration>) {
        self.toast_countdown_interval = interval.filter(|d| !d.is_zero());
    }

    /// Current OSD notice, if any.
    pub fn current_osd(&self) -> Option<&OsdNotice> {
        self.osd.notice()
    }

    /// Drain queued Materials v5 commands recorded via [`Self::set_surface_intent`].
    pub fn take_intent_commands(&mut self) -> Vec<MaterialsV5Command> {
        self.intents.drain()
    }

    /// Dismiss only the current toast, leaving the OSD untouched.
    pub fn dismiss_toast(&mut self) {
        self.toasts.clear();
    }

    /// Clear the current toast and OSD notice.
    pub fn clear_overlays(&mut self) {
        self.toasts.clear();
        self.osd.clear();
    }

    /// Current backdrop tone hysteresis and timing configuration.
    pub fn backdrop_tone_config(&self) -> &BackdropToneConfig {
        &self.backdrop_tone_config
    }

    /// Replace the backdrop tone hysteresis and timing configuration.
    ///
    /// Existing per-region state is kept; new samples use the new config.
    pub fn set_backdrop_tone_config(&mut self, config: BackdropToneConfig) {
        self.backdrop_tone_config = config;
    }

    /// Apply a backdrop tone sample for `tone.region_id` at `timestamp_ms`.
    ///
    /// Forwards to [`BackdropToneTracker::update`] with the current
    /// config. Returns `true` when the sample was accepted.
    pub fn apply_backdrop_tone(&mut self, tone: BackdropTone, timestamp_ms: u32) -> bool {
        self.backdrop_tones
            .update(tone, timestamp_ms, &self.backdrop_tone_config)
    }

    /// Tracked backdrop tone state for `region_id`, if any sample was accepted.
    pub fn backdrop_tone_state(&self, region_id: u32) -> Option<&BackdropToneState> {
        self.backdrop_tones.state(region_id)
    }

    /// Active ink polarity for `region_id`, or `fallback` when unseen.
    pub fn backdrop_polarity(&self, region_id: u32, fallback: InkPolarity) -> InkPolarity {
        self.backdrop_tones.polarity(region_id, fallback)
    }

    /// Adaptive scrim boost for `region_id` at `spread_weight`.
    ///
    /// Returns `0.0` when adaptive scrim is disabled by preferences
    /// (`reduced_transparency`, `high_contrast`, or `power_saver`), so
    /// accessibility and power preferences automatically disable it.
    pub fn backdrop_scrim_boost(&self, region_id: u32, spread_weight: f32) -> f32 {
        if !adaptive_scrim_enabled(
            self.preferences.reduced_transparency,
            self.preferences.high_contrast,
            self.preferences.power_saver,
        ) {
            return 0.0;
        }
        self.backdrop_tones.scrim_boost(region_id, spread_weight)
    }

    /// Drop tracked backdrop tone state for regions where `keep` returns `false`.
    pub fn retain_backdrop_tone_regions(&mut self, keep: impl Fn(u32) -> bool) {
        self.backdrop_tones.retain_regions(keep);
    }

    /// Remove all tracked backdrop tone state.
    pub fn clear_backdrop_tones(&mut self) {
        self.backdrop_tones.clear();
    }

    /// Open a secondary [`MeniscusApp`] window from within an existing host context.
    pub fn open_window<A: MeniscusApp>(
        cx: &mut App,
    ) -> gpui::Task<gpui::Result<WindowHandle<AppHost<A>>>> {
        open_window::<A>(cx)
    }

    /// Open a secondary window with per-instance initialization state.
    pub fn open_window_with<A: MeniscusApp, I>(
        cx: &mut App,
        init: I,
    ) -> gpui::Task<gpui::Result<WindowHandle<AppHost<A>>>>
    where
        I: 'static,
    {
        open_window_with::<A, I>(cx, init)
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

    /// Initialize with per-instance state passed to `open_window_with`.
    ///
    /// The default ignores `init` and delegates to [`Self::init`], so
    /// existing implementations are unchanged.
    fn init_with(
        ctx: &mut AppContext,
        window: &mut Window,
        cx: &mut Context<AppHost<Self>>,
        _init: Box<dyn std::any::Any>,
    ) -> Self {
        Self::init(ctx, window, cx)
    }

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
    osd_renderer: PillRenderer,
    snapshot_socket: Option<gpui::UiSnapshotIpcHandle>,
    window_handle: gpui::AnyWindowHandle,
    scheduled_expiry: Option<Instant>,
    scheduled_toast_tick: Option<Instant>,
    scheduled_toast_interval: Option<Duration>,
}

impl<A: MeniscusApp> Drop for AppHost<A> {
    fn drop(&mut self) {
        crate::theme::compositor::clear_window_regions(self.window_handle);
    }
}

impl<A: MeniscusApp> AppHost<A> {
    /// Create a new [`AppHost`] for an application window.
    pub fn new(
        preferences: Preferences,
        blur: BlurCapability,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Focus setup lives in new_with; doing it here too created a
        // duplicate FocusHandle setup for the same handle.
        Self::new_with(preferences, blur, window, cx, ())
    }

    /// Create a host, passing per-instance `init` state to [`MeniscusApp::init_with`].
    pub fn new_with<I: 'static>(
        preferences: Preferences,
        blur: BlurCapability,
        window: &mut Window,
        cx: &mut Context<Self>,
        init: I,
    ) -> Self {
        // Install the OOTB stderr logger before any app or framework code
        // logs. Idempotent: an application-provided logger is kept untouched.
        crate::logging::init_logging();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut ctx = AppContext::new(preferences, blur, focus);
        let app = A::init_with(&mut ctx, window, cx, Box::new(init));
        Self::spawn_blur_detection(cx);
        let snapshot_socket = start_ui_snapshot_socket_from_env(window, cx);
        if snapshot_socket.is_some() {
            ctx.set_ui_snapshot_enabled(true);
        }
        let window_handle = window.window_handle();
        Self {
            ctx,
            app,
            osd_renderer: PillRenderer::new(),
            snapshot_socket,
            window_handle,
            scheduled_expiry: None,
            scheduled_toast_tick: None,
            scheduled_toast_interval: None,
        }
    }

    /// Detect compositor blur on a named background thread and apply the
    /// result once. Headless hosts (no `WAYLAND_DISPLAY`) keep `Unknown`.
    /// The one-shot update calls `cx.notify()` only when the capability
    /// actually changes, so detection never causes idle repaints.
    fn spawn_blur_detection(cx: &mut Context<Self>) {
        if std::env::var_os("WAYLAND_DISPLAY").is_none_or(|value| value.is_empty()) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<meniscus_client::BlurEffects>();
        let spawned = std::thread::Builder::new()
            .name("meniscus-blur-detect".into())
            .spawn(move || {
                let _ = tx.send(meniscus_client::detect_blur_effects());
            });
        if let Err(error) = spawned {
            log::warn!("Cannot spawn blur detection thread: {error}");
            return;
        }
        let weak = cx.weak_entity();
        cx.spawn(async move |_, cx| {
            let effects = cx
                .background_executor()
                .spawn(async move { rx.recv().unwrap_or(meniscus_client::BlurEffects::None) })
                .await;
            let capability = match effects {
                meniscus_client::BlurEffects::None => BlurCapability::Unsupported,
                meniscus_client::BlurEffects::Desktop | meniscus_client::BlurEffects::Materials => {
                    BlurCapability::Supported
                }
            };
            let _ = weak.update(cx, |host, cx| {
                if host.ctx.blur_capability() != capability {
                    host.ctx.set_blur_capability(capability);
                    cx.notify();
                }
            });
        })
        .detach();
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

    /// Whether the env-configured UI snapshot socket is running.
    pub fn snapshot_socket_active(&self) -> bool {
        self.snapshot_socket.is_some()
    }
}

impl<A: MeniscusApp> Render for AppHost<A> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_ui_snapshot_enabled(self.ctx.ui_snapshot_enabled());
        self.ctx.dump_pending_ui_snapshot(window);
        if let Some(settled) = self.ctx.update_resize(window.bounds(), Instant::now()) {
            self.app
                .on_resize_settled(settled, &mut self.ctx, window, cx);
        }
        let content = self.app.render_content(&mut self.ctx, window, cx);
        // Flush any intents queued during render; disconnected is a
        // graceful no-op drop, so the outcome needs no handling here.
        let _ = self.ctx.flush_intent_commands();
        let focus = self.ctx.focus_handle().clone();
        let now = Instant::now();
        self.ctx.toasts.expire(now);
        self.ctx.osd.expire(now);
        // Schedule a timer for the earliest overlay deadline so toasts/OSDs
        // disappear without waiting for an unrelated repaint.
        let deadline = self
            .ctx
            .toasts
            .current()
            .and_then(|entry| entry.until)
            .into_iter()
            .chain(self.ctx.osd.deadline())
            .min();
        if deadline != self.scheduled_expiry {
            self.scheduled_expiry = deadline;
            if let Some(deadline) = deadline {
                let delay = deadline.saturating_duration_since(now);
                let weak = cx.weak_entity();
                cx.spawn(async move |_, cx| {
                    cx.background_executor().timer(delay).await;
                    let _ = weak.update(cx, |host, cx| {
                        if host.scheduled_expiry != Some(deadline) {
                            return;
                        }
                        let now = Instant::now();
                        let changed = host.ctx.toasts.expire(now);
                        let osd_before = host.ctx.osd.notice().is_some();
                        host.ctx.osd.expire(now);
                        if changed || osd_before != host.ctx.osd.notice().is_some() {
                            host.scheduled_expiry = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        let interval = self.ctx.toast_countdown_interval;
        if interval != self.scheduled_toast_interval {
            self.scheduled_toast_interval = interval;
            self.scheduled_toast_tick = None;
        }
        let toast_tick = next_toast_tick_delay(
            self.ctx.toasts.current(),
            interval,
            self.ctx.preferences.reduced_motion,
            now,
        )
        .map(|delay| now + delay);
        if toast_tick.is_none() {
            self.scheduled_toast_tick = None;
        } else if self.scheduled_toast_tick.is_none()
            && let Some(tick_at) = toast_tick
        {
            self.scheduled_toast_tick = Some(tick_at);
            let delay = tick_at.saturating_duration_since(now);
            let weak = cx.weak_entity();
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(delay).await;
                let _ = weak.update(cx, |host, cx| {
                    if host.scheduled_toast_tick != Some(tick_at) {
                        return;
                    }
                    host.scheduled_toast_tick = None;
                    if host
                        .ctx
                        .toasts
                        .current()
                        .is_some_and(|entry| entry.until.is_some())
                    {
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        let toast = self.ctx.toasts.current().cloned();
        let osd_notice = self.ctx.osd.notice().cloned();
        let tokens = self.ctx.tokens.clone();
        let mut shell = div()
            .id("meniscus-app-shell")
            .track_focus(&focus)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "s"
                    && event.keystroke.modifiers.control
                    && event.keystroke.modifiers.shift
                {
                    if let Some(Some(root)) = window.root::<Self>() {
                        root.update(cx, |host, cx| {
                            host.ctx.toggle_ui_snapshot();
                            cx.notify();
                        });
                    }
                    cx.stop_propagation();
                    return;
                }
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
            .child(content);
        if self.ctx.ui_snapshot_enabled() {
            let margin = px(tokens.spacing.scale[3]);
            shell = shell.child(div().absolute().left(margin).bottom(margin).child(
                crate::theme::button::button(
                    "meniscus-ui-snapshot-toggle",
                    "Disable UI snapshot",
                    "Snapshot",
                    Some(true),
                    true,
                    &tokens,
                    |_, window, cx| {
                        if let Some(Some(root)) = window.root::<Self>() {
                            root.update(cx, |host, cx| {
                                host.ctx.set_ui_snapshot_enabled(false);
                                cx.notify();
                            });
                        }
                    },
                ),
            ));
        }
        if let Some(entry) = toast {
            let data = entry.data.clone();
            let coverage = self
                .ctx
                .toasts
                .countdown_coverage(std::time::Instant::now());
            let (frost, _, _) = crate::theme::materials::frost_palette(&tokens);
            let margin = px(tokens.spacing.scale[3]);
            shell = shell.child(
                div()
                    .absolute()
                    .right(margin)
                    .bottom(margin)
                    .w(toast_size(&data, &tokens).width)
                    .h(toast_size(&data, &tokens).height)
                    .rounded(px(tokens.radii.container))
                    .child(crate::theme::materials::sea_glass_surface_layer(
                        frost,
                        tokens.radii.container,
                        &tokens,
                    ))
                    .child(toast_card(
                        &data,
                        coverage,
                        &tokens,
                        cx,
                        |_, _| {},
                        |_, _, _| {},
                        |window, cx| {
                            if let Some(Some(root)) = window.root::<Self>() {
                                root.update(cx, |host, cx| {
                                    host.ctx.dismiss_toast();
                                    host.scheduled_expiry = None;
                                    host.scheduled_toast_tick = None;
                                    cx.notify();
                                });
                            }
                        },
                        |hovered, window, cx| {
                            if let Some(Some(root)) = window.root::<Self>() {
                                root.update(cx, |host, cx| {
                                    host.ctx
                                        .toasts
                                        .set_hovered(hovered, std::time::Instant::now());
                                    host.scheduled_expiry = None;
                                    host.scheduled_toast_tick = None;
                                    cx.notify();
                                });
                            }
                        },
                    )),
            );
        }
        if let Some(notice) = osd_notice {
            let layout = crate::osd::OsdLayout::new(&notice, &tokens, None, cx);
            let pose = PillMotion::new(&tokens).pose(1., false, f32::from(layout.pill.top()));
            let frame = crate::osd::PillFrame {
                notice: &notice,
                layout: &layout,
                pose,
                backdrop: None,
            };
            shell = shell.child(
                div()
                    .absolute()
                    .top(px(tokens.spacing.scale[3]))
                    .left(px(tokens.spacing.scale[3]))
                    .child(self.osd_renderer.render(frame, &tokens, window, cx)),
            );
        }
        shell
    }
}

/// Open a typed [`MeniscusApp`] window using its [`AppConfig`].
pub fn open_window<A: MeniscusApp>(
    cx: &mut App,
) -> gpui::Task<gpui::Result<WindowHandle<AppHost<A>>>> {
    open_window_with::<A, ()>(cx, ())
}

/// Open a [`MeniscusApp`] window with per-instance initialization state.
///
/// `init` is passed verbatim to [`MeniscusApp::init_with`], so callers can
/// supply a picker spec, exit slot, or any other per-window state without
/// thread-local or global handoff.
pub fn open_window_with<A: MeniscusApp, I>(
    cx: &mut App,
    init: I,
) -> gpui::Task<gpui::Result<WindowHandle<AppHost<A>>>>
where
    I: 'static,
{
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
        cx.new(|cx| {
            AppHost::new_with(
                Preferences::default(),
                BlurCapability::Unknown,
                window,
                cx,
                init,
            )
        })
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
    use meniscus_client::materials::MaterialsError;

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

    #[gpui::test]
    fn test_app_context_ui_snapshot_default_off_and_toggle(cx: &mut gpui::TestAppContext) {
        let focus = cx.update(|cx| cx.focus_handle());
        let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
        assert!(!ctx.ui_snapshot_enabled());
        assert!(!ctx.preferences().ui_snapshot_enabled);
        assert!(ctx.toggle_ui_snapshot());
        assert!(ctx.ui_snapshot_enabled());
        assert!(ctx.preferences().ui_snapshot_enabled);
        assert!(!ctx.toggle_ui_snapshot());
        assert!(!ctx.ui_snapshot_enabled());
        ctx.set_ui_snapshot_enabled(true);
        assert!(ctx.ui_snapshot_enabled());
        ctx.set_ui_snapshot_enabled(true);
        assert!(ctx.ui_snapshot_enabled());
        ctx.set_ui_snapshot_enabled(false);
        assert!(!ctx.ui_snapshot_enabled());
    }

    #[gpui::test]
    fn test_app_context_ui_snapshot_request_round_trip(cx: &mut gpui::TestAppContext) {
        let focus = cx.update(|cx| cx.focus_handle());
        let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
        assert_eq!(ctx.take_ui_snapshot_request(), None);
        ctx.request_ui_snapshot(UiSnapshotMode::Full);
        assert_eq!(
            ctx.take_ui_snapshot_request(),
            Some(UiSnapshotRequest {
                mode: UiSnapshotMode::Full
            })
        );
        assert_eq!(ctx.take_ui_snapshot_request(), None);
    }

    #[test]
    fn test_ui_snapshot_socket_path_from_env_unset_and_empty() {
        // SAFETY: this test is the only one mutating this variable, and it
        // restores the unset state before returning.
        unsafe {
            std::env::remove_var("GPUI_UI_SNAPSHOT_SOCKET");
        }
        assert_eq!(ui_snapshot_socket_path_from_env(), None);
        // SAFETY: see above.
        unsafe {
            std::env::set_var("GPUI_UI_SNAPSHOT_SOCKET", "");
        }
        assert_eq!(ui_snapshot_socket_path_from_env(), None);
        // SAFETY: see above.
        unsafe {
            std::env::set_var("GPUI_UI_SNAPSHOT_SOCKET", "  ");
        }
        assert_eq!(ui_snapshot_socket_path_from_env(), None);
        // SAFETY: see above.
        unsafe {
            std::env::set_var("GPUI_UI_SNAPSHOT_SOCKET", "/tmp/meniscus-ui-snapshot.sock");
        }
        assert_eq!(
            ui_snapshot_socket_path_from_env(),
            Some(std::path::PathBuf::from("/tmp/meniscus-ui-snapshot.sock"))
        );
        // SAFETY: see above.
        unsafe {
            std::env::remove_var("GPUI_UI_SNAPSHOT_SOCKET");
        }
        assert_eq!(ui_snapshot_socket_path_from_env(), None);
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

    struct PickerSpec {
        label: String,
        slot: ExitSlot<String>,
    }

    struct PickerApp {
        label: String,
        slot: ExitSlot<String>,
    }

    impl MeniscusApp for PickerApp {
        fn init(
            _ctx: &mut AppContext,
            _window: &mut Window,
            _cx: &mut Context<AppHost<Self>>,
        ) -> Self {
            Self {
                label: String::new(),
                slot: ExitSlot::new(),
            }
        }
        fn init_with(
            ctx: &mut AppContext,
            window: &mut Window,
            cx: &mut Context<AppHost<Self>>,
            init: Box<dyn std::any::Any>,
        ) -> Self {
            match init.downcast_ref::<PickerSpec>() {
                Some(PickerSpec { label, slot }) => Self {
                    label: label.clone(),
                    slot: slot.clone(),
                },
                None => Self::init(ctx, window, cx),
            }
        }
        fn render_content(
            &mut self,
            _ctx: &mut AppContext,
            _window: &mut Window,
            _cx: &mut Context<AppHost<Self>>,
        ) -> AnyElement {
            div()
                .child(self.label.clone())
                .child(format!("resolved: {}", self.slot.is_resolved()))
                .into_any_element()
        }
    }

    #[test]
    fn test_app_context_show_toast_osd_and_intent() {
        // Direct presenter checks mirror what AppContext delegates to.
        let mut toasts = ToastPresenter::default();
        let version = toasts.revision().wrapping_add(1);
        toasts.present(
            ToastData {
                app: "Test".into(),
                summary: "Hi".into(),
                ..Default::default()
            },
            version,
            Instant::now(),
        );
        assert_eq!(
            toasts.current().map(|e| e.data.summary.as_str()),
            Some("Hi")
        );
        let mut osd = OsdPresenter::default();
        osd.publish(OsdNotice::message("Volume 50%"));
        assert_eq!(
            osd.notice().map(|n| n.text()),
            Some("Volume 50%".to_string())
        );
        let mut buffer = MaterialsV5Buffer::default();
        buffer.queue(MaterialsV5Command::SetIntent(IntentUpdate {
            region_id: 7,
            state: IntentState::Hover,
            timestamp_ms: 0,
            anchor_x: 0.,
            anchor_y: 0.,
        }));
        assert_eq!(buffer.drain().len(), 1);
    }

    #[gpui::test]
    fn test_app_context_show_toast_osd_and_intent_via_context(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            ctx.show_toast(ToastData { app: "Test".into(), summary: "Hi".into(), ..Default::default() });
            assert_eq!(ctx.current_toast().map(|e| e.data.summary.as_str()), Some("Hi"));
            ctx.show_osd(OsdNotice::message("Volume 50%"));
            assert_eq!(ctx.current_osd().map(|n| n.text()), Some("Volume 50%".to_string()));
            ctx.set_surface_intent(7, IntentState::Hover);
            let commands = ctx.take_intent_commands();
            assert_eq!(commands.len(), 1);
            assert!(matches!(commands.into_iter().next(), Some(MaterialsV5Command::SetIntent(update)) if update.region_id == 7 && update.state == IntentState::Hover));
            ctx.clear_overlays();
            assert!(ctx.current_toast().is_none());
            assert!(ctx.current_osd().is_none());
        });
    }

    struct RecordingMaterialsHandle {
        received: std::sync::Mutex<Vec<MaterialIntent>>,
    }

    impl RecordingMaterialsHandle {
        fn new() -> Self {
            Self {
                received: std::sync::Mutex::new(Vec::new()),
            }
        }
    }

    impl MaterialsHandle for RecordingMaterialsHandle {
        fn set_intent(&self, intent: &MaterialIntent) -> Result<(), MaterialsError> {
            self.received
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(intent.clone());
            Ok(())
        }
    }

    #[gpui::test]
    fn test_app_context_flush_intent_commands_connected(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            let handle = Arc::new(RecordingMaterialsHandle::new());
            ctx.connect_materials_handle(handle.clone());
            assert!(ctx.materials_connected());
            ctx.set_surface_intent(7, IntentState::Hover);
            ctx.set_surface_intent(7, IntentState::Press);
            let outcome = ctx.flush_intent_commands();
            assert!(outcome.is_complete());
            assert_eq!(outcome.sent, 2);
            let received = handle
                .received
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            assert_eq!(received.len(), 2);
            assert_eq!(received[0].region_id, 7);
            assert_eq!(received[0].state, MaterialIntentState::Hover);
            assert_eq!(received[1].state, MaterialIntentState::Press);
            // Queue is drained: a second flush sends nothing.
            assert_eq!(ctx.flush_intent_commands(), FlushOutcome::default());
        });
    }

    #[gpui::test]
    fn test_app_context_flush_intent_commands_disconnected_drops_gracefully(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            assert!(!ctx.materials_connected());
            ctx.set_surface_intent(9, IntentState::Activate);
            let outcome = ctx.flush_intent_commands();
            assert_eq!(
                outcome,
                FlushOutcome {
                    sent: 0,
                    dropped: 1,
                    failed: 0
                }
            );
            // Empty queue flush is a no-op.
            assert_eq!(ctx.flush_intent_commands(), FlushOutcome::default());
        });
    }

    #[gpui::test]
    fn test_app_context_flush_after_disconnect_drops(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            ctx.connect_materials_handle(Arc::new(RecordingMaterialsHandle::new()));
            ctx.disconnect_materials_handle();
            assert!(!ctx.materials_connected());
            ctx.set_surface_intent(3, IntentState::Idle);
            assert_eq!(ctx.flush_intent_commands().dropped, 1);
        });
    }

    #[gpui::test]
    fn test_open_window_with_accepts_per_instance_state(cx: &mut gpui::TestAppContext) {
        // Compile-time signature check: per-instance state (label + slot)
        // flows into open_window_with without any thread-local handoff.
        cx.update(|cx| {
            let spec = PickerSpec {
                label: "Pick a file".into(),
                slot: ExitSlot::new(),
            };
            let task: gpui::Task<gpui::Result<WindowHandle<AppHost<PickerApp>>>> =
                open_window_with::<PickerApp, _>(cx, spec);
            drop(task);
        });
    }

    fn backdrop_tone(region_id: u32, luma: u16, spread: u16) -> BackdropTone {
        BackdropTone {
            region_id,
            luma,
            spread,
            hue: 0,
            chroma: 0,
        }
    }

    #[gpui::test]
    fn test_app_context_apply_backdrop_tone_polarity_and_hysteresis(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            assert_eq!(ctx.backdrop_tone_config(), &BackdropToneConfig::default());
            assert_eq!(
                ctx.backdrop_polarity(1, InkPolarity::Dark),
                InkPolarity::Dark
            );
            assert!(ctx.backdrop_tone_state(1).is_none());

            // Dark backdrop selects light ink.
            assert!(ctx.apply_backdrop_tone(backdrop_tone(1, 300, 100), 0));
            assert_eq!(
                ctx.backdrop_polarity(1, InkPolarity::Dark),
                InkPolarity::Light
            );
            assert!(ctx.backdrop_tone_state(1).is_some());

            // Deadband keeps polarity; small delta inside cooldown is rejected.
            assert!(!ctx.apply_backdrop_tone(backdrop_tone(1, 320, 100), 10));
            assert_eq!(
                ctx.backdrop_polarity(1, InkPolarity::Dark),
                InkPolarity::Light
            );

            // Bright backdrop after cooldown flips to dark ink.
            assert!(ctx.apply_backdrop_tone(backdrop_tone(1, 600, 100), 200));
            assert_eq!(
                ctx.backdrop_polarity(1, InkPolarity::Light),
                InkPolarity::Dark
            );

            // Config round trip.
            let mut config = *ctx.backdrop_tone_config();
            config.cooldown_ms = 42;
            ctx.set_backdrop_tone_config(config);
            assert_eq!(ctx.backdrop_tone_config().cooldown_ms, 42);
        });
    }

    #[gpui::test]
    fn test_app_context_backdrop_scrim_boost_gated_by_preferences(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            assert!(ctx.apply_backdrop_tone(backdrop_tone(1, 300, 500), 0));
            assert!((ctx.backdrop_scrim_boost(1, 0.2) - 0.1).abs() < 1e-6);
            assert_eq!(ctx.backdrop_scrim_boost(99, 0.2), 0.0);

            for field in ["reduced_transparency", "high_contrast", "power_saver"] {
                let mut prefs = Preferences::default();
                match field {
                    "reduced_transparency" => prefs.reduced_transparency = true,
                    "high_contrast" => prefs.high_contrast = true,
                    _ => prefs.power_saver = true,
                }
                ctx.set_preferences(prefs);
                assert_eq!(
                    ctx.backdrop_scrim_boost(1, 0.2),
                    0.0,
                    "adaptive scrim must be disabled by {field}"
                );
            }
        });
    }

    #[gpui::test]
    fn test_app_context_retain_and_clear_backdrop_tones(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            assert!(ctx.apply_backdrop_tone(backdrop_tone(1, 300, 100), 0));
            assert!(ctx.apply_backdrop_tone(backdrop_tone(2, 800, 100), 0));

            ctx.retain_backdrop_tone_regions(|region_id| region_id == 2);
            assert!(ctx.backdrop_tone_state(1).is_none());
            assert!(ctx.backdrop_tone_state(2).is_some());

            ctx.clear_backdrop_tones();
            assert!(ctx.backdrop_tone_state(2).is_none());
            assert_eq!(
                ctx.backdrop_polarity(2, InkPolarity::Light),
                InkPolarity::Light
            );
        });
    }

    #[gpui::test]
    fn test_app_context_toast_countdown_interval_and_tick_delay(cx: &mut gpui::TestAppContext) {
        let now = Instant::now();
        let entry = ToastEntry {
            data: ToastData::default(),
            version: 1,
            until: Some(now + Duration::from_secs(5)),
        };
        assert_eq!(
            next_toast_tick_delay(
                Some(&entry),
                Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL),
                false,
                now
            ),
            Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL)
        );
        assert_eq!(
            next_toast_tick_delay(
                Some(&entry),
                Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL),
                true,
                now
            ),
            Some(Duration::from_millis(500))
        );
        assert_eq!(next_toast_tick_delay(Some(&entry), None, false, now), None);
        assert_eq!(
            next_toast_tick_delay(Some(&entry), Some(Duration::ZERO), false, now),
            None
        );
        let held = ToastEntry {
            until: None,
            ..entry.clone()
        };
        assert_eq!(
            next_toast_tick_delay(
                Some(&held),
                Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL),
                false,
                now
            ),
            None
        );
        let near_end = ToastEntry {
            until: Some(now + Duration::from_millis(40)),
            ..entry
        };
        assert_eq!(
            next_toast_tick_delay(
                Some(&near_end),
                Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL),
                false,
                now
            ),
            Some(Duration::from_millis(40))
        );

        cx.update(|cx| {
            let focus = cx.focus_handle();
            let mut ctx = AppContext::new(Preferences::default(), BlurCapability::Supported, focus);
            assert_eq!(
                ctx.toast_countdown_interval(),
                Some(DEFAULT_TOAST_COUNTDOWN_INTERVAL)
            );
            ctx.set_toast_countdown_interval(Some(Duration::from_millis(250)));
            assert_eq!(
                ctx.toast_countdown_interval(),
                Some(Duration::from_millis(250))
            );
            ctx.set_toast_countdown_interval(Some(Duration::ZERO));
            assert_eq!(ctx.toast_countdown_interval(), None);
        });
    }
}
