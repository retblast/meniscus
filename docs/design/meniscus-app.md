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
        Resize["SmoothResize\nviewport frame scaling + settled_size()"]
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
| Scroll & resize | `SmoothScroll` wrappers, `SmoothResize` viewport slots | Content tree and `on_resize_settled` commit |
| Overlays | `ToastRenderer`, `OsdPresenter`, command palette slot | Emit toast/OSD notices and register commands |
| Compositor v5 | Profile registration, managed region IDs, `set_intent`, `cursor_light_leave` | Surface intent hints when non-default |

## 2. Core Trait and Host API

The API follows `rust10x` conventions: small types, explicit ownership, `Default` for zero-argument values, `new(...)` for required arguments, typed `crate::Result<T>`, and no `unwrap()` or `expect()`.

```rust
use std::path::PathBuf;
use gpui::{AnyElement, Context, IntoElement, Pixels, Size, Window};
use meniscus_core::theme::{Preferences, Tokens};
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
    /// Queue a toast notification on the host-owned overlay layer.
    pub fn show_toast(&mut self, data: ToastData) { /* ... */ }

    /// Queue a transient OSD notice on the host-owned overlay layer.
    pub fn show_osd(&mut self, notice: OsdNotice) { /* ... */ }

    /// Register a Materials v5 intent for the current frame.
    pub fn set_surface_intent(&mut self, region_id: u64, intent: SurfaceIntent) { /* ... */ }

    /// Mark the root focus handle for restoration after the next render.
    pub fn request_focus_restore(&mut self) { /* ... */ }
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

    /// Optional callback fired once a `SmoothResize` viewport settles.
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
4. **Smooth resizing (`SmoothResize`).** Viewport slots (such as terminal grids or web views) mount inside a host `SmoothResize` wrapper. While the window is actively resizing, the wrapper scales the previous rendered frame smoothly. Once the resize settles, the host invokes `MeniscusApp::on_resize_settled(slot_id, size, window, cx)` so the app commits the final PTY, DOM, or surface resize once.
5. **Tab content and stone gradient rule.** Tabbed views use `tab::tab_folder_styled` with `TabStyle::from_tokens`. Translucent content paints directly on the unified sea-glass ear-and-sheet stone surface. Opaque or embedded native surfaces clip to `TabStyle::panel_radius` so sharp corners never poke past the sheet. An optional top-to-bottom ear blend softens the transition when the app uses a distinct content fill.
6. **Focus restoration, keyboard/pointer parity, and accessibility.** The host owns a persistent root `FocusHandle`. Whenever a page, tab, or overlay switches and drops a previously focused child, the host runs `restore_focus_after_render` on the next two frames. `Tab` and `Shift-Tab` cycle focus cleanly at the root. Interactive elements keep explicit `Role`, accessible name, and state attributes.
7. **Resource-smart animation gating (`#47`).** Ambient animations and pointer-light loops pause automatically when the window is paused, hidden, unfocused, or under `reduced_motion`. Small sub-threshold deltas are deadbanded. Repaints scope damage to the animated subtree instead of redrawing the entire window at idle.
8. **Overlay host (toast, OSD, command palette).** The host owns `toast::ToastRenderer`, `osd::OsdPresenter`, and the command palette surface. It renders them in the overlay layer above `render_content` without the app managing frame timers, presence state machines, or dismissal wiring.
9. **Materials v5 hook point.** When the compositor advertises `meniscus_material_manager_v1` (`docs/design/materials-v5.md`), the host registers the app's material profile, assigns stable managed region IDs, forwards `set_intent` updates from `AppHost`, and emits `cursor_light_leave` on pointer exit. On compositors without v5, all hooks compile to no-ops and static sea-glass rendering remains active.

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

- **`rterm`:** Implement `MeniscusApp` with `overlay_split: true`. Mount the terminal grid inside a `SmoothResize` slot and move PTY `TIOCSWINSZ` commits into `on_resize_settled`. Keep `TabStyle` owned by `meniscus_ui::tab` and clip the terminal surface to `TabStyle::panel_radius`.
- **`rweb`:** Implement `MeniscusApp` with `overlay_split: true`. Mount each embedded web view inside a `SmoothResize` slot and clip opaque/offscreen frames to `TabStyle::panel_radius`. Route download notifications and permission prompts through `host.show_toast`.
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
