# MeniscusApp: Default R-suite Application Framework

- **Status:** Design draft
- **Source revision:** `6af6f7d2` (`retblast/meniscus`)
- **Audience:** Meniscus maintainers and R-suite application authors (`gallery`, `rterm`, `rweb`, `rshell`)

## 1. Goal and Inversion of Control

Today, every R-suite application manually wires the same shell setup: font resolution, emoji fallback, `Preferences` and `Tokens`, compositor blur probing, `overlay_split` configuration, `panel::window_shell`, focus restoration, smooth scrolling, and overlay hosts. When an app forgets one call, a Meniscus invariant breaks silently.

`MeniscusApp` flips ownership. The framework owns the window shell, lifecycle, accessibility defaults, compositor integration, and motion gating. The application owns only domain state, commands, and content views.

```mermaid
flowchart TD
    subgraph Host["MeniscusApp Host (owns invariants)"]
        Boot["run_app::<A>()\nfontconfig + emoji fallback"]
        Win["configure_window()\noverlay_split + blur probe"]
        Shell["panel::window_shell()\nrounded clip + Glass hint"]
        Prefs["Preferences & Tokens\nopaque fallback + contrast"]
        Input["Focus restore\nTab/Shift-Tab + pointer parity"]
        Motion["Motion gate (#47)\nidle pause + deadband + reduced_motion"]
        Scroll["SmoothScroll\nframework scroll containers"]
        Resize["Resize\nframe-locked by default; opt-in SmoothResize frame scaling"]
        Overlay["Overlay host\ntoast + OSD + command palette"]
        Mat5["Materials v5 hook\nprofile + region IDs + intent + leave"]
    end

    subgraph App["Application (impl MeniscusApp)"]
        State["Domain state\n(tabs, panes, docs, PTY)"]
        Content["render_content()\nviews & pages"]
        Actions["on_command()\napp actions"]
        Hook["on_resize_settled()\ncommit engine resize"]
    end

    Boot --> Win --> Shell
    Prefs --> Shell
    Prefs --> Motion
    Shell --> Content
    Input --> Content
    Scroll --> Content
    Resize --> Hook
    Overlay --> Actions
    Mat5 --> Shell
    State <--> Content
    State <--> Actions
```

*Caption: Control flows from `run_app::<A>()` through the host layers into the application's content view, while domain state and commands stay inside `A`.*

### Ownership split

| Concern | `MeniscusApp` (Host) | Application (`A`) |
| --- | --- | --- |
| Startup & assets | Icon assets, fontconfig resolution, async emoji fallback | App-specific assets and initial state |
| Window chrome | `configure_window`, `panel::window_shell`, corner clip | Window title and optional min/default size |
| Tokens & fallback | `Preferences`, `Tokens`, `BlurCapability` probing | Optional preference overrides (e.g. dev flags) |
| Focus & keyboard | Persistent root `FocusHandle`, `restore_focus_after_render`, Tab cycle | Focused child controls inside content |
| Scroll & resize | `SmoothScroll` wrappers, frame-locked resize by default, opt-in `SmoothResize` viewport slots | Content tree and opt-in `on_resize_settled` commit |
| Overlays | `ToastRenderer`, `OsdPresenter`, command palette slot | Emit toast/OSD notices and register commands |
| Compositor v5 | Profile registration, managed region IDs, `set_intent`, `cursor_light_leave` | Surface intent hints when non-default |

## 2. Core Trait and Host API

The API follows `rust10x` conventions: small types, explicit ownership, `Default` for zero-argument values, `new(...)` for required arguments, typed `crate::Result<T>`, and no `unwrap()` or `expect()`.

```rust
use std::path::PathBuf;
use gpui::{AnyElement, Context, IntoElement, Pixels, Size, Window};
use meniscus_core::theme::{Preferences, Tokens};
use meniscus_ui::theme::materials_v5::IntentState;
use meniscus_ui::{osd::OsdNotice, toast::ToastData};

/// Static metadata declared by an application at startup.
#[derive(Clone, Debug)]
pub struct AppConfig {
    pub app_id: &'static str,
    pub title: &'static str,

    /// Enable the compositor overlay layer split when blur is available.
    pub overlay_split: bool,

    /// Request a standard xdg-toplevel window. Shell hosts set `false`.
    pub open_toplevel: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            app_id: "org.rsuite.app",
            title: "Meniscus App",
            overlay_split: true,
            open_toplevel: true,
        }
    }
}

/// Host services passed to the application on each frame or callback.
pub struct AppHost<'a> {
    pub tokens: &'a Tokens,
    pub preferences: &'a Preferences,
    pub reduced_motion: bool,
    pub dump_enabled: bool,
}

impl<'a> AppHost<'a> {
    /// Queue a toast notification on the in-window overlay.
    pub fn show_toast(&mut self, data: ToastData) { /* ... */ }

    /// Queue a transient OSD notice on the in-window overlay.
    pub fn show_osd(&mut self, notice: OsdNotice) { /* ... */ }

    /// Record a Materials v5 intent (region ids are `u32`; see
    /// `theme::materials_v5::IntentState`). The update is queued
    /// in-process and flushed through the connected `meniscus-client`
    /// materials handle by `AppHost` on the next render. With no handle
    /// connected (headless, or the compositor lacks
    /// `meniscus_material_manager_v1`), the flush drops the intent
    /// gracefully and reports it in `FlushOutcome::dropped`.
    pub fn set_surface_intent(&mut self, region_id: u32, intent: IntentState) { /* ... */ }

    /// Mark the root focus handle for restoration after the next render.
    pub fn request_focus_restore(&mut self) { /* ... */ }
}

impl AppContext {
    // The shipped API is `AppContext` (owned, not borrowed): `show_toast`,
    // `show_osd`, `set_surface_intent`, `connect_materials_handle`,
    // `disconnect_materials_handle`, `materials_connected`,
    // `flush_intent_commands`, `current_toast`, `current_osd`,
    // `take_intent_commands`, and `clear_overlays`. `AppHost` renders the
    // queued toast/OSD in-window above content. There is no separate
    // compositor overlay layer in the shipped host; layer-surface delivery
    // is planned for shell hosts.
}

/// Typed context available when initializing an application.
pub struct AppContext<'a> {
    pub window: &'a mut Window,
    pub tokens: &'a Tokens,
    pub preferences: &'a Preferences,
    pub config_dir: Option<PathBuf>,
}

/// Core inversion-of-control trait implemented by R-suite applications.
pub trait MeniscusApp: 'static + Sized {
    /// Error type returned by initialization or command handlers.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Return static shell configuration.
    fn config() -> AppConfig;

    /// Construct application state inside the initialized host window.
    fn init(ctx: &mut AppContext<'_>, cx: &mut Context<Self>) -> Result<Self, Self::Error>;

    /// Render the application content inside `panel::window_shell`.
    fn render_content(
        &mut self,
        host: &mut AppHost<'_>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement;

    /// Optional callback fired once an opt-in `SmoothResize` viewport settles.
    /// Use this only for expensive reflows. Normal UI chrome resizes on each frame.
    fn on_resize_settled(
        &mut self,
        _slot_id: &'static str,
        _size: Size<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    /// Optional hook to update preferences from app-level controls.
    fn on_preferences_changed(
        &mut self,
        _prefs: Preferences,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }
}

/// Entry point for standard desktop applications.
pub fn run_app<A: MeniscusApp>() -> Result<(), A::Error> {
    // 1. Resolve fontconfig families and emoji font path.
    // 2. Start gpui_platform::application().with_assets(icons::Assets).
    // 3. Install font globals and spawn async emoji fallback load.
    // 4. Probe compositor blur capability and resolve initial Preferences + Tokens.
    // 5. Open the root window (when AppConfig::open_toplevel is true).
    // 6. Call compositor::configure_window(window, &tokens, config.overlay_split).
    // 7. Create the persistent host view wrapping A inside panel::window_shell.
    // 8. Run the event loop; clear window regions on close.
    Ok(())
}
```

## 3. Mandated Invariants

Every `MeniscusApp` host enforces these invariants without opt-in boilerplate:

1. **Root window chrome and opaque fallback.** The host calls `compositor::configure_window(window, &tokens, config.overlay_split)` and wraps `A::render_content` in `panel::window_shell`. It probes `BlurCapability` and forces solid opaque fallbacks whenever `compositor_blur` is `Unknown`/`Unsupported`, or when `reduced_transparency`, `high_contrast`, `power_saver`, or `force_opaque` is set. Rounded corners and overflow clipping stay intact in both translucent and opaque modes.
2. **Font inheritance and fractional scale.** `run_app` resolves system UI, serif, monospace, and emoji families via `fonts::FontPreferences::default().resolve_fontconfig_with_files()`. It loads emoji fallback asynchronously off the UI thread and calls `cx.refresh_windows()` once ready. The host reads `window.scale_factor()` so borders, radii, and layout dumps track integer and fractional scales cleanly.
3. **Smooth scrolling.** Every framework-owned scrollable surface wraps its child with `controls::reveal_focus` and `SmoothScroll`. Discrete wheel notches and key paging ease with the shared motion duration and ease-out curve. Precise trackpad input tracks the device directly. Under `reduced_motion`, scrolling snaps immediately.
4. **Resizing.** Use an instantaneous, frame-locked resize for lightweight and native surfaces and for apps we control. Reflow the surface on each frame during active `xdg_toplevel::State::Resizing`. Treat `SmoothResize` as opt-in only. Use it for expensive engines where a synchronous per-frame reflow drops below the target refresh rate. In that case, the wrapper scales the previous rendered frame while the resize stays active. The host invokes `MeniscusApp::on_resize_settled(slot_id, size, window, cx)` once the resize settles, so the app commits the final PTY, DOM, or surface resize once. Keep `on_resize_settled()` available for genuinely expensive reflows, such as PTY `TIOCSWINSZ` bursts or heavy web layouts. Do not force a multi-frame visual settle delay on normal UI chrome. Even when a client scales transiently, the outer Wayland buffer and `ack_configure` must still match the configured size promptly. This keeps compositor-side rounded corners, rim glints, and shadows locked to the window silhouette. See rcomp PR #38, which locks shadows to the committed buffer footprint.
5. **Tab content and stone gradient rule.** Tabbed views use `tab::tab_folder_styled` with `TabStyle::from_tokens`. Translucent content paints directly on the unified sea-glass ear-and-sheet stone surface. Opaque or embedded native surfaces clip to `TabStyle::panel_radius` so sharp corners never poke past the sheet. An optional top-to-bottom ear blend softens the transition when the app uses a distinct content fill.
6. **Focus restoration, keyboard/pointer parity, and accessibility.** The host owns a persistent root `FocusHandle`. Whenever a page, tab, or overlay switches and drops a previously focused child, the host runs `restore_focus_after_render` on the next two frames. `Tab` and `Shift-Tab` cycle focus cleanly at the root. Interactive elements keep explicit `Role`, accessible name, and state attributes.
7. **Resource-smart animation gating (`#47`).** Ambient animations and pointer-light loops pause automatically when the window is paused, hidden, unfocused, or under `reduced_motion`. Small sub-threshold deltas are deadbanded. Repaints scope damage to the animated subtree instead of redrawing the entire window at idle.
8. **Overlay host (toast, OSD, command palette).** The host owns a `ToastPresenter` and an `OsdPresenter` and renders them in-window above `render_content` (toast via `toast::toast_card`, OSD via `osd::PillRenderer`) without the app managing frame timers, presence state machines, or dismissal wiring. A separate compositor overlay layer is planned, not implemented; the command palette surface is not yet part of `AppHost`.
9. **Materials v5 intent bridge.** Wired for intents: `AppContext::set_surface_intent` queues `IntentUpdate` values in a `MaterialsV5Buffer`; `AppHost` calls `AppContext::flush_intent_commands` every render, which converts `SetIntent` commands to `meniscus_client::materials::MaterialIntent` and flushes them through a connected `MaterialsHandle`. The handle is a protocol-agnostic seam in `meniscus-client` (`MaterialsBridge`); a Wayland backend implementing it for `meniscus_material_manager_v1` (v5/v6) is the remaining protocol-only gap, so no Wayland bindings are generated or linked yet. When disconnected, the flush drains and drops intents and reports them in `FlushOutcome::dropped` (graceful no-op, no panic). Still not implemented: profile/motion/shadow registration, managed-region assignment, and `cursor_light_leave` on pointer exit — non-intent commands drained by the flush are counted as dropped until a send path exists.

## 4. Gallery Port Plan

Porting `gallery/src/main.rs` deletes its manual shell setup while leaving `gallery/src/pages.rs` untouched.

| Current `gallery/src/main.rs` section | Lines | Replacement in `MeniscusApp` |
| --- | --- | --- |
| `main()` fontconfig + emoji fallback + `gpui_platform::application()` | 574–590 | `meniscus_app::run_app::<Gallery>()` |
| `gallery_preferences()`, `gallery_tokens()` | 106–115 | Host `Preferences` + `Tokens` (auto-probed blur) |
| `restore_focus_after_render()` | 53–66 | `host.request_focus_restore()` |
| `ToastDemo` / `toast_renderer` / `OsdDemo` / `osd_renderers` | 117–155, 257–260 | `host.show_toast(...)` / `host.show_osd(...)` |
| Root `div().id("gallery").track_focus(...).on_key_down(...)` | 486–509 | `panel::window_shell` + host `Tab` handler |
| `controls::reveal_focus(..., &self.scroll, tokens)` | 486–505 | Framework-owned `SmoothScroll` wrapper |
| `dump_channel()` + `Probe` (optional) | 17–86, 465–485 | Keep as a small dev-only feature flag or gallery helper |
| `galaxy_backdrop()` animation check (`!reduced_motion`) | 178–227, 561 | Host motion gate (`host.reduced_motion`) |
| `gallery/src/pages.rs` | all | **Unchanged** (receives `tokens` and `cx` as today) |

## 5. Migration Path for `rterm`, `rweb`, and `rshell`

- **`rterm`:** Implement `MeniscusApp` with `overlay_split: true`. Use a frame-locked resize by default. Use an opt-in `SmoothResize` slot only when per-frame PTY reflow drops below the target refresh rate. Move PTY `TIOCSWINSZ` commits into `on_resize_settled` only for that opt-in case. Keep `TabStyle` owned by `meniscus_ui::tab` and clip the terminal surface to `TabStyle::panel_radius`.
- **`rweb`:** Implement `MeniscusApp` with `overlay_split: true`. Use a frame-locked resize by default. Use an opt-in `SmoothResize` slot only when per-frame web reflow drops below the target refresh rate. Clip opaque/offscreen frames to `TabStyle::panel_radius`. Route download notifications and permission prompts through `host.show_toast`.
- **`rshell`:** `rshell` is a shell and layer-surface host, not a normal `xdg-toplevel` app. It sets `AppConfig::open_toplevel = false` and reuses the shared host core (`Preferences`, `Tokens`, `BlurCapability`, font globals, motion gate, `OverlayHost`, and Materials v5 bridge) directly inside its own layer-shell window lifecycle.

## 6. Open Questions and Tradeoffs

1. **Crate placement: `meniscus_ui::app` vs new `meniscus-app` crate.**
   - *`ui::app` module:* Simpler dependency graph, no extra workspace crate, and immediate access to `panel`, `compositor`, `fonts`, `osd`, and `toast`. Risk: adds app-lifecycle opinions to the widget crate.
   - *New `meniscus-app` crate:* Clean separation between reusable widgets (`meniscus-ui`) and the opinionated shell (`meniscus-app`). Better if `rshell` wants to depend on `meniscus-ui` without pulling in `gpui_platform::application()`. Tradeoff: one extra crate to version and release.
   - *Recommendation:* Start in `meniscus-ui::app` behind a default-enabled feature flag, and extract `meniscus-app` only if `rshell` or build times justify it.
2. **Multi-window applications.**
   - `AppConfig` currently assumes one root window. Apps like `rterm` and `rweb` can open secondary windows. We need to decide whether `MeniscusApp` represents a *process* that spawns typed `WindowView` instances (`open_window<W>`) or a *per-window* trait where a shared `AppState` entity holds cross-window state.

## 7. Follow-up Design Decisions

- **Crate placement:** Keep `meniscus_ui::app` in `meniscus-ui` for now. Extract it to a separate `meniscus-app` crate once the API and host invariants stabilize.
- **Multi-window model:** Support per-window `MeniscusApp` instances for complex multi-window apps, while keeping simple process-level `run_app::<A>()` ergonomics for single-window apps.
- **Resource grouping (cgroups):** Account for cgroup placement so apps and windows map cleanly to process/resource groups for isolation, memory limits, and scheduling.
- **Tab surface default:** Keep the stone gradient enabled by default on `TabStyle`, and provide an opt-in flat flag on `TabStyle` for surfaces that need a uniform fill.

## 8. Typed exit values and on-demand picker flows

Some applications need a modal or picker window that returns a typed value to a
background service. Examples:

- A D-Bus desktop-portal listener opens a file picker on demand and returns the
  selected file to the requesting caller.
- A chooser dialog returns `Accepted(option)` when confirmed and `Cancelled`
  when dismissed.

### 8.1 Exit slot

`meniscus_ui::app::ExitSlot<T>` is a one-shot, single-threaded result slot that
matches GPUI's `Rc<RefCell<...>>` convention (the same convention used by
`tab_group::GroupedTabReveal`). A host creates one slot per picker flow, clones
the handle into the picker window and any resolution bridge, and calls
`resolve(AppOutcome::Accepted(value))` or `resolve(AppOutcome::Cancelled)` once.

`resolve` is idempotent: only the first call takes effect and returns `true`;
later calls return `false` and never panic. Dropping the slot without resolving
reports `AppOutcome::Cancelled` via `into_outcome`.

```rust
use meniscus_ui::app::{AppOutcome, ExitSlot};

let slot: ExitSlot<SelectedFile> = ExitSlot::new();
let bridge = slot.clone();

// Resolve on accept.
bridge.resolve(AppOutcome::Accepted(selected));

// Resolve on cancel or close. If accept already resolved the slot, this
// second call is a no-op and returns false; resolve is idempotent.
bridge.resolve(AppOutcome::Cancelled);

// Drop without resolving -> Cancelled.
let outcome = slot.into_outcome(); // AppOutcome::Cancelled if never resolved
```

### 8.2 Recommended D-Bus portal-host pattern

The recommended pattern for a background D-Bus portal listener that spawns
`open_window::<PickerApp>` windows on demand:

1. **Host owns the slot.** Create one `ExitSlot<PickerResult>` per request and
   keep it on the GPUI thread.
2. **D-Bus thread never touches GPUI state.** `ExitSlot` is `Rc<RefCell<...>>`
   and is `!Send`, so the background D-Bus listener sends the outcome over a
   channel instead of holding the slot.
3. **GPUI thread resolves.** Drain the channel in a `cx.spawn` task and call
   `slot.resolve(...)`. The first resolution wins; later ones are ignored.
4. **Open the picker on demand.** Call `open_window_with::<PickerApp, _>(cx, spec)`
   when a request arrives, passing the per-instance spec (including the exit
   slot) directly to `MeniscusApp::init_with`. `open_window::<PickerApp>(cx)`
   remains available for apps that need no per-instance state, and
   `run_app::<PickerApp>()` stays unchanged.
5. **Resolve Cancelled on close.** `App::on_window_closed` is a global
   subscription that fires for any closed window with its `WindowId`, not a
   per-window callback. Register one handler, capture the picker's `WindowId`,
   and only when the closed id matches resolve `AppOutcome::Cancelled`. The
   call is idempotent, so a close arriving after an accept (or a duplicate
   close) is a harmless no-op.
6. **Keep `run_app::<A>()` backward compatible.** `MeniscusApp` and
   `run_app::<A>()` are untouched; the exit slot is an opt-in helper, not a
   trait change.

Schematic:

```rust
let slot = ExitSlot::<PickerResult>::new();
let slot_bridge = slot.clone();
let (tx, rx) = std::sync::mpsc::channel::<AppOutcome<PickerResult>>();

// Background D-Bus portal listener: sends outcomes, never touches GPUI.
std::thread::Builder::new()
    .name("dbus-portal".into())
    .spawn(move || {
        for request in portal_requests() {
            let outcome = handle_portal_request(&request);
            let _ = tx.send(outcome);
        }
    })?;

// GPUI thread: drain the channel and resolve exactly once.
cx.spawn(async move |mut cx| {
    for outcome in rx.iter() {
        if slot_bridge.resolve(outcome) {
            cx.notify();
        }
    }
})
.detach();

// Picker window opened on demand; resolve Cancelled if it closes unanswered.
// `on_window_closed` is global, so filter by the picker's WindowId.
let picker_id = /* WindowId returned when the picker window opens */;
let close_slot = slot_bridge.clone();
cx.on_window_closed(move |_cx, closed_id| {
    if closed_id == picker_id {
        // Idempotent: no-op if accept/cancel already resolved the slot.
        let _ = close_slot.resolve(AppOutcome::Cancelled);
    }
})
.detach();
```

`AppOutcome<T>` and `ExitSlot<T>` are `pub` in `meniscus_ui::app` and require no
changes to `MeniscusApp` or `run_app::<A>()`.
