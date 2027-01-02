# Meniscus consumer UI guide

Practical recipe for R-suite application authors (`rweb`, `rterm`, `rshell`,
`rcode`, and future apps). Every signature and field name below is verified
against `meniscus` `main` (`6834cfc`).

Read `AGENTS.md` for invariants and contracts. Read this file before writing
any GPUI UI code in a consumer repository so you call the real Meniscus
components on the first pass instead of hand-rolling raw `div()`s.

## Golden Path Checklist

- [ ] Boot via `MeniscusApp` / `run_app::<A>()`; do not build a raw GPUI host.
- [ ] No hardcoded `rgb(0x...)` / `rgba(0x...)` chrome colors; use `Tokens`.
- [ ] No raw Unicode or inline-SVG icons; use `icons::IconName` via `sized_icon`.
- [ ] Inputs: `Input::new(...).with_tokens(&tokens).w_full()` inside a flex-height `controls::field`.
- [ ] Never wrap `toggle::row` in `projective_press`.
- [ ] Never wrap `ProjectiveControl` / `Widget` in an outer clickable `.bg()` div.
- [ ] Reserve `compositor::overlay_layer` for temporary floating overlays at `(0, 0)`.
- [ ] Never run sync disk, D-Bus, or `join` I/O inside `render()`; use async/spawn.
- [ ] Use `button::`, `row::Row`, `tab::grouped_tabs`, and `panel::frost_panel` primitives.
- [ ] Run `scripts/check-consumer-ui --repo <app> --strict` before submitting.

## 1. Do not hand-roll (banned consumer shortcuts)

- **Never** build clickable tabs, buttons, list items, menu rows, or inline
  toolbar icons from raw `div().cursor_pointer().on_mouse_down(...)`. Use
  `tab::grouped_tabs`, `button::icon_button`, `button::button`, or `row::Row`.
  Raw clickable divs drop pointer light, projective tilt, focus rings,
  accessible roles, and `reduced_motion` / `high_contrast` behavior.
- **Never** paint floating overlays, drawers, context menus, popovers, find
  bars, palettes, or crash cards as a flat `div().bg(frost_bg).border_1()`.
  Use `panel::frost_panel`, `panel::pressable_frost_panel`, or
  `materials::paper_card`.
- **Never** use `button::button` (capsule pebble) for list items in menus,
  drawers, history/bookmark lists, or command palettes. Use `row::Row`.
- **Never** draw a progress/loading bar as a raw `div().h(px(2.)).bg(accent)`.
  Use `level::loading_bar`.
- **Never** stack separate Pebble buttons inside a `level::Well` to fake a
  numeric control. Pair `level::Well` + `level::header` + `slider::slider`.
- **Never** use loose `button::button` elements for an exclusive mode switch
  or a persistent boolean toggle. Use `controls::segmented` for exclusive
  choices and `toggle::row` / `controls::switch` for boolean settings.
- **Never** invent a custom `div()` escape hatch the first time a signature or
  icon is missing. If a control, API, or `IconName` variant is missing, keep
  the gap explicit and file an issue in the owning repository (`retblast/meniscus`,
  `retblast/gpui`, etc.) rather than silently breaking the unified material
  invariant.
- **Round and fit tab content.** Embedded content inside a tab sheet (terminal
  grids, web views, editors) must fit inside the tab content area with rounded
  corners matching `TabStyle::panel_radius` (or the inner sheet radius) and
  `.overflow_hidden()` clipping so sharp corners never bleed past the folder
  sheet. If a renderer/surface cannot clip it directly, report the limitation
  upstream in `retblast/gpui` or `retblast/meniscus`.

## 2. Common field-name traps

| Wrong (does not exist) | Right (current API) |
| --- | --- |
| `tokens.colors.edge` | `tokens.meniscus().paper.edge` or `materials::bar_edge(tokens)` |
| `tokens.radii.panel` | `tokens.radii.container` |
| `SurfaceTag::Panel` | `SurfaceTag::Frost` (temporary overlays) or `SurfaceTag::Glass` (persistent chrome) |
| `color.r`, `color.g`, `color.b` | `color.red`, `color.green`, `color.blue` |
| `ToastData { app_name, .. }` | `ToastData { app, summary, body, actions }` |
| `InputState::new(w, cx).placeholder("...")` | `let mut s = InputState::new(w, cx); s.set_placeholder("...", w, cx);` |
| `Input::new(&state).full_width(true)` | Wrap in `div().flex_1().min_w_0().child(Input::new(&state))` |
| `window.reduce_motion()` | `cx.reduce_motion()` |
| `on_scroll_wheel(...)` / `ScrollWheelEvent` | `on_scroll(...)` / `ScrollEvent` |
| `cx.open_window(...)` returning `Result` | Returns `Task<Result<WindowHandle<_>, _>>` — `.await` it in `cx.spawn` |

## 3. Tokens, radii, surface tags, and window setup

```rust
use meniscus_core::theme::{BlurCapability, Color, Meniscus, Preferences, SurfaceTag, Tokens};
use meniscus_ui::{compositor, materials};

let prefs = Preferences {
    accent: Some(Color::from_rgb(0x35, 0x84, 0xe4)),
    reduced_motion: cx.reduce_motion(),
    high_contrast: false,
    reduced_transparency: false,
    compositor_blur: if blur_supported {
        BlurCapability::Supported
    } else {
        BlurCapability::Unsupported
    },
    ..Default::default()
};
let tokens = Tokens::new(Meniscus::default(), prefs);

// In Render::render:
compositor::configure_window(window, &tokens, true);

// Top-level window root (rounded outer corners, clip mask, root SurfaceTag::Glass hint):
panel::window_shell("app-window", content, &tokens)
```

- **Top-level window rounding and `overlay_split`:**
  - Wrap persistent top-level windows in `panel::window_shell(id, content, &tokens)`. It applies `.rounded(px(tokens.radii.container)).overflow_hidden()`, picks the translucent sea-glass layer or solid opaque fallback fill, and emits the root `SurfaceTag::Glass` compositor hint automatically.
  - For a bar or persistent strip inside an already-rounded window, use `materials::ambient_chrome(content, radius, &tokens)`. For edge-flush bars that only need selected borders (such as a bottom hairline) or want to hide the sea-glass fill or glass hint, use `materials::ambient_chrome_bottom_edge(id, content, radius, &tokens)` or `materials::ambient_chrome_configured(id, content, radius, AmbientChromeOptions::default().with_edges(ChromeEdges::BOTTOM).with_fill(...).with_glass_hint(...), &tokens)`.
  - Pass `overlay_split: true` to `compositor::configure_window(window, &tokens, true)` for windows that use translucent sea-glass chrome, rounded corners, or overlay pebbles so compositor blur/refraction follows the root and child `SurfaceTag` hints. Pass `false` only for strictly opaque windows (when blur is unavailable or `force_opaque` is set, `configure_window` disables the split automatically). Visual effects are always compositor-owned; `pressable_frost_panel` has no client-side `RefractionPaint` fallback. With `overlay_split: true`, the compositor runs per-region backdrop passes for tagged regions on tiled overlay subsurfaces — see `agents/compositor-contract.md` (fixed in `retblast/rcomp@e91b730` and `retblast/rcomp@e18c474`; `rterm` visual verification pending under #113).
  - Never wrap `panel::frost_panel` or `panel::window_shell` inside a square backing `div().bg(...)`; that squares off the outer corners and breaks the rounded opaque/reduced-transparency fallback.
  - Clipping or scrolling containers: wrap their content in
    `compositor::clip_region(child)` so child `Frost`/`Glass` regions carry
    the container's visible bounds as `clip_rect`. Without it, child
    compositor regions can emit blur or rim past the container edge while
    scrolling. Layout, hit testing and input are unchanged. Meniscus panels
    (`frost_panel`, `pressable_frost_panel`, `emerging_card`) apply this
    internally.
  - Frost and glass chrome must paint on the active effect layer: wrap custom
    chrome in `compositor::chrome_layer(child)`. It resolves the overlay
    split at paint time, so with `overlay_split` enabled the chrome paints on
    the overlay surface beneath the compositor's Frost backdrop pass; without
    the split it falls back to the base layer. Without this routing the
    backdrop pass blurs labels, icons and rims. Meniscus applies it
    internally to pebble controls (via `pebble::attach_face`), frost panels,
    toasts, tooltips, tabs, OSD pills and folder tab sheets; hosts building
    their own Frost chrome should wrap it too.
  - Under `reduced_transparency`, `high_contrast`, `power_saver`, or `force_opaque`, `panel::window_shell` switches to a solid opaque fill while preserving rounded corners and overflow clipping.

- `Radii` fields: `chip` (`8.`), `button` (`10.`), `field` (`11.`), `group`, `container`, `minimum`.
- `SurfaceTag` variants: `None`, `Glass`, `Frost`, `DarkFrost`, `Paper`.
- Register bundled icons on app startup:
  ```rust
  gpui_platform::application().with_assets(meniscus_ui::icons::Assets)
  ```
- Listen for live shell preference updates with `meniscus_client::AppearanceClient::spawn()` and `recv_blocking()` on a named background thread.
- Report `BlurCapability::Supported` only after verifying compositor blur support; `Unknown` and `Unsupported` resolve cleanly to solid fallbacks.

## 4. Material helpers (`meniscus_ui::materials`)

| Material | Use | Functions |
| --- | --- | --- |
| Ambient glass | Persistent top bars, tab chrome, status chrome | `bar_background(tokens)`, `bar_edge(tokens)`, `bar_inks(tokens)`, `bar_face(selected, tokens)`, `ambient_chrome(content, radius, tokens)` |
| Frost | Temporary panels, menus, popovers, drawers | `frost_palette(tokens) -> (bg, ink, muted)`, `set_frost_backdrop(window, tokens)` |
| Dark frost | High-contrast dark overlays and OSDs | `dark_frost_palette(tokens) -> (bg, ink)` |
| Paper | Sustained reading, editing, settings cards | `paper_card(tokens)` |

Helpers:
- `to_rgba(color: Color) -> Rgba`
- `to_color(rgba: Rgba) -> Color`
- `blend_toward(base: Rgba, target: Rgba, factor: f32) -> Rgba`
- `focus_color(tokens) -> Rgba`
- `glass_window_background(tokens) -> WindowBackgroundAppearance`
- `ui_font(cx: &App) -> Font` and `tabular_numbers() -> FontFeatures`

## 5. Component recipes (exact current signatures)

### 5.1 Buttons & Pebbles (`meniscus_ui::button`, `meniscus_ui::pebble`)

Every button shares the Pebble face, pointer light, focus ring, and tilt pipeline.
- Pass `selected: None` for **momentary** actions (Back, Forward, Reload, Close, New Tab).
- Pass `selected: Some(bool)` **only** for real toggles (Bookmark, Find open, Drawer open, Mute).
- Use `enabled: false` when unavailable (e.g. Back when `!can_go_back`).

```rust
use meniscus_ui::{button, icons::{self, IconName}};

// 1:1 circular icon button (Shape::Circle)
button::icon_button(
    "nav-back",
    "Back",
    icons::sized_icon(IconName::ArrowLeft, 15., ink),
    None,
    can_go_back,
    &tokens,
    cx.listener(|this, _, _, _| { /* action */ }),
)

// Capsule text/icon button
button::button(
    "apply",
    "Apply changes",
    "Apply",
    None,
    true,
    &tokens,
    cx.listener(|this, _, _, _| { /* action */ }),
)

// Filled semantic tone (Neutral / Accent / Danger): build the icon-plus-
// label content and use `button::button` (or `pebble::button_with_style`
// for a custom `Style`, such as `Tone::style(&tokens)`).
button::button(
    "save",
    "Save",
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(icons::sized_icon(IconName::Info, 15., ink))
        .child("Save"),
    None,
    true,
    &tokens,
    cx.listener(|this, _, _, _| { /* action */ }),
)
```

For multi-line or tall tiles, use `button::styled(..., pebble::Style::rounded(), ...)` or `pebble::button_with_style`.

Press tint: by default, a pressed pebble shows a light `0.14` tint of the active accent or provided tone. It uses `accent_ink` for content. It keeps a tighter shadow and projective recess. For a clear button that shows no color when pressed, use `pebble::Style::without_press_tint()` or `.with_press_tint(false)`.

### 5.2 Tabs (`meniscus_ui::tab`, `meniscus_ui::tab_group`)

Use `tab::grouped_tabs` for app tabs (fixed-width groups, overflow, drag reorder, Alt-hover reveal, title scrolling) and `tab::tab_strip` when you need an isolated empty-space drag handle (`window.start_window_move()`).

```rust
use meniscus_ui::tab::{
    GroupedTabEntry, GroupedTabPane, GroupedTabStrip, TabStyle, grouped_tabs,
};

let style = TabStyle::from_tokens(&tokens);
let strip = GroupedTabStrip::new("app-tabs", "Tabs", entries, style);
// Prefer the builders: strip.active(0, 0), strip.with_reorder(...),
// strip.with_cycle(...), strip.with_reveal_change(...), strip.with_trailing(...).
let el = grouped_tabs(strip, &tokens, window, cx);
```

`grouped_tabs_folder(strip, panel_content, on_drag_start, &tokens, window, cx)` fuses the same strip to a panel and forwards `on_reorder` (drag a group ear onto another) and `on_cycle` (scroll over a group ear) the same way. `TabFolderEntry` also carries `on_reorder` / `on_cycle` (`None` for plain entries).

- Do not clone `Tokens` to theme dark tabs; override fields on `TabStyle` instead.
- Do not use deprecated `tab_item` / `tab_panel`.
- Alt-hover controls: do not use element `on_modifiers_changed` for a
  non-focusable hover target. That handler only fires through the focus
  path, so it misses Alt changes while focus is in another pane. Register
  `window.on_window_modifiers_changed(...)` during paint from an inert
  `canvas(...).absolute().inset_0()` child placed behind the control
  (added in `retblast/gpui@2bc79cd3`). Listeners are cleared at the start
  of the next frame, so re-register on every paint. Guard on hover state
  and call `window.refresh()` only when the state update actually
  changes the target.

### 5.3 Text inputs (`meniscus_ui::controls::field`, `meniscus_ui::text_input`)

```rust
use meniscus_ui::{controls, text_input::{Input, InputEvent, InputState}};

// Create once in constructor:
let omnibox = cx.new(|cx| {
    let mut state = InputState::new(window, cx).default_value("https://example.com");
    state.set_placeholder("Search or enter address", window, cx);
    state
});

// React to changes:
cx.subscribe(&omnibox, |this, entity, event: &InputEvent, cx| {
    if *event == InputEvent::Change {
        let value = entity.read(cx).value();
        // ...
    }
}).detach();

// Render:
controls::field("omnibox".into(), focused, &tokens)
    .flex_1()
    .flex()
    .items_center()
    .gap(px(6.))
    .px(px(8.))
    .h(px(34.))
    .child(leading_icon_button)
    .child(div().flex_1().min_w_0().child(Input::new(&self.omnibox)))
    .child(trailing_icon_button)
```

Inline actions render inside the field height, around the text area:

```rust
Input::new(&state)
    .prefix(leading_icon)              // single static leading element (legacy)
    .leading_action(leading_button)    // appends; repeatable
    .leading_actions([a, b])           // replaces all leading actions
    .trailing_action(trailing_button)  // appends; repeatable
    .trailing_actions([a, b])          // replaces all trailing actions
    .suffix(trailing_icon)             // single static trailing element
```

Order is prefix, leading actions, text, trailing actions, suffix. `Input`
has a 28px minimum height even without `.h_full()` on a flex wrapper, and
pointer press stops propagation so enclosing handlers do not steal focus.

Current `InputState` limitations are tracked in `retblast/meniscus` issue `#22` (caret movement, selection, `Ctrl+C`/`Ctrl+X`, submit/cancel callbacks, IME).

### 5.4 List rows, menus, and palettes (`meniscus_ui::row`)

Use `row::row` / `row::Row` for bookmarks, history, context menus, settings lists, and quick-switcher items.

```rust
use meniscus_ui::row;

row::row(format!("item-{i}"), title)
    .leading_icon(IconName::Info)
    .secondary(url)
    .trailing_hint("Ctrl+1")
    .selected(i == active_index)
    .on_click(cx.listener(move |this, _, window, cx| { /* activate */ }))
    .build(&tokens)
```

Other builders: `.full_width(false)`, `.stacked(true)`, `.role(Role::...)`, `.aria_label(...)`, `.aria_selected(...)`, `.aria_toggled(...)`, `.leading(el)`, `.leading_icon_ink(rgba)`, `.trailing_label(...)`, `.disabled(bool)`, `.focusable(bool)`, `.focus_handle(&handle)`, `.on_right_click(...)`.

Passive rows (no `on_click`) do not animate as pressed. Disabled rows block panel presses and are excluded from focus.

### 5.5 Segmented control (`meniscus_ui::controls::segmented`)

```rust
use meniscus_ui::controls;

controls::segmented("library-tabs", &tokens)
    .with_choice("Bookmarks", active == Tab::Bookmarks, cx.listener(|this, _, _, cx| {
        this.tab = Tab::Bookmarks;
        cx.notify();
    }))
    .with_choice("History", active == Tab::History, cx.listener(|this, _, _, cx| {
        this.tab = Tab::History;
        cx.notify();
    }))
    .finish()
```

### 5.6 Toggles (`meniscus_ui::toggle`)

```rust
use meniscus_ui::toggle;

toggle::row("bookmarks-bar", "Show bookmarks bar", show_bar, &tokens)
    .on_click(cx.listener(|this, _, _, cx| {
        this.toggle_bar(cx);
    }))
```

Use `toggle::row_highlighted` when a keyboard cursor highlights the row separately from `on`.

### 5.7 Wells and sliders (`meniscus_ui::level`, `meniscus_ui::slider`)

```rust
use meniscus_ui::{icons::IconName, level, slider};

level::Well::new("zoom-well")
    .aria_label("Zoom level")
    .child(level::header(IconName::Search, "Zoom", format!("{pct}%"), &tokens))
    .child(slider::slider(
        "zoom-slider",
        "Zoom",
        Some(slider_value),
        cx.listener(|this, val, _, cx| {
            this.set_zoom_from_slider(val, cx);
        }),
        &tokens,
    ))
    .build(&tokens)
```

- `slider::slider` operates on `u8` (`0..=100`); use `slider::ranged_slider` for other integer ranges.
- The slider stops pointer propagation so dragging inside an interactive Well never triggers the Well's `on_click`.
- Do not place separate Pebble buttons inside a Well.

### 5.8 Read-only levels and loading bars (`meniscus_ui::level`)

```rust
level::indicator(percent_u8, &tokens)
level::loading_bar("page-loading", &tokens)
```

### 5.9 Floating panels and overlays (`meniscus_ui::panel`)

```rust
use meniscus_ui::panel;

panel::frost_panel("context-menu", 1.0, content, &tokens)
panel::pressable_frost_panel("quick-switcher", emerge_t, content, &tokens)
panel::emerging_card("site-info", emerge_t, content, &tokens)
```

`progress` is `0.0..=1.0` (`1.0` when already open); under `reduced_motion`, emerge snaps cleanly without cross-fade lag. For animated open/close lifecycles, use `panel::PanelRenderer`.

### 5.10 Status widgets (`meniscus_ui::widget`)

```rust
use meniscus_ui::{icons::IconName, widget};

widget::pill("hover-link", &url, IconName::Info, short_url, &tokens)
```

Use `widget::status(id, label)` for the full builder with optional inline Pebble action.

### 5.11 Toasts (`meniscus_ui::toast`)

```rust
use meniscus_ui::toast::{ToastData, toast_card};

let data = ToastData {
    app: "rweb".into(), // field is `app`, not `app_name`
    summary: "Bookmark saved".into(),
    body: title,
    actions: Vec::new(),
};
toast_card(
    &data,
    coverage, // Option<f32> in 0.0..=1.0 (e.g. presenter.countdown_coverage(now))
    &tokens,
    cx,
    |_, _| {}, // on_open: Fn(&mut Window, &mut App)
    |_, _, _| {}, // on_action: Fn(&str, &mut Window, &mut App)
    move |_, cx| { /* on_dismiss: Fn(&mut Window, &mut App) */ },
    move |hovered, _, cx| { /* on_hover: Fn(bool, &mut Window, &mut App) */ },
)
```

Note that `toast_card` callbacks take `(&mut Window, &mut App)`, not `cx.listener` directly; capture `cx.weak_entity()` inside the closure. For animated slide/fade lifecycles, use `toast::ToastRenderer::render` (same `on_hover` callback, reading `ToastFrame::coverage`).

For countdown accent washes and pointer hover-hold:

- `ToastPresenter::set_hovered(hovered, now)` freezes timed deadlines without bumping `revision`. On pointer leave, it enforces at least `TOAST_RESUME_GRACE` (1500 ms, capped to the toast duration) while preserving longer remaining times. Persistent toasts (`duration: None`) are unaffected.
- `ToastPresenter::remaining(now)` and `ToastPresenter::countdown_coverage(now)` expose the remaining duration and `0.0..=1.0` coverage.
- `ToastFrame::coverage` (plus `ToastFrame::new(data, pose)` and `.with_coverage(coverage)`) passes countdown coverage to `ToastRenderer::render`.
- `toast_card` paints a left-anchored translucent accent wash using `resolve_countdown_wash(tokens)` (keeping `>= 4.5:1` contrast over worst-case dark/light backdrops) and steps discretely in 10% increments under `reduced_motion`.
- `AppHost` drives toast countdown repaints automatically via `AppContext::toast_countdown_interval()` / `set_toast_countdown_interval(Option<Duration>)` (default `DEFAULT_TOAST_COUNTDOWN_INTERVAL` = 100 ms; `None` or zero disables; pauses when empty, persistent, or hovered; matches the 10% step cadence under `reduced_motion`).

### 5.12 Smooth resizing (`meniscus_ui::smooth_resize`)

Use `smooth_resize::SmoothResize` to ease window and surface bounds with the shared motion duration (`tokens.motion.durations.small`) and ease-out curve (`tokens.motion.ease_out`).

```rust
use std::time::Instant;
use meniscus_ui::smooth_resize::SmoothResize;

let mut resize = SmoothResize::from_motion(initial_bounds, &tokens.motion);
if resize.resize_to(target_bounds, Instant::now(), tokens.prefs.reduced_motion) {
    // Request a frame tick while resize.is_animating() is true.
}
let displayed_bounds = resize.tick(Instant::now());
if let Some(size) = resize.settled_size() {
    // Commit the underlying engine resize (e.g. webview or PTY) once settled.
}
```

- While `is_animating()` is `true`, scale the existing backing frame to `displayed_bounds` instead of thrashing the underlying engine on every frame.
- Retargeting mid-animation starts smoothly from the current eased bounds.
- Under `reduced_motion`, `resize_to` snaps immediately and `settled_size()` returns `Some(target.size)`.

## 6. Bundled icons (`meniscus_ui::icons::IconName`)

Currently bundled (2214 icons). The authoritative list is the
`IconName` enum in `ui/src/icons.rs`; do not copy the full list here.
A unit test in `ui/tests/consumer_ui_docs.rs` checks this count
against that enum.

Use `icons::icon(name, ink)` (15 px default) or `icons::sized_icon(name, size, ink)`.
Never pass raw SVG paths into components.

## 7. HTML mock parity

When building or updating `docs/mocks/<app>.html`, link the shared kit in order:

```html
<link rel="stylesheet" href=".../docs/mocks/kit/tokens.css">
<link rel="stylesheet" href=".../docs/mocks/kit/states.css">
<link rel="stylesheet" href=".../docs/mocks/kit/components.css">
```

Use the real kit classes (`mn-card`, `mn-pebble`, `mn-sea-field`, `mn-row`,
`mn-tab-group`/`mn-tab`, `mn-well`, `mn-toggle`, `mn-widget`, `mn-toast`,
`mn-dark-frost`) so the mock matches the native Meniscus primitives 1:1.

## 8. Consumer UI checklist (run before claiming done)

- Every clickable control is a Meniscus primitive (`button::*`, `pebble::*`,
  `row::Row`, `tab::grouped_tabs`, `controls::segmented`, `toggle::row`,
  `level::Well`, `slider::*`, `widget::*`).
- Chrome bar uses `materials::bar_background` / `bar_edge` / `bar_inks` and
  `compositor::surface_hint(..., SurfaceTag::Glass, ...)`.
- Floating overlays use `panel::frost_panel` / `panel::pressable_frost_panel`
  (or `materials::paper_card` for reading/settings surfaces).
- Loading states use `level::loading_bar`.
- All states checked: blur-supported, opaque fallback (`BlurCapability::Unsupported`),
  `high_contrast`, `reduced_transparency`, and `reduced_motion`.
- Keyboard and pointer activation tested; focus rings visible and restored on
  overlay dismissal.
- Run the shared shortcut check against your app repository:
  ```sh
  ../meniscus/scripts/check-consumer-ui --repo . --strict
  ```
  Legitimate exceptions (such as a custom viewport canvas) can opt out on that
  line with a `// meniscus-allow: <reason>` comment.

## 9. App exit and picker results

`meniscus_ui::app::ExitSlot<T>` and `meniscus_ui::app::AppOutcome<T>` are the
public app-lifecycle helpers for typed picker/modal exit values:

- `AppOutcome<T>` is `Accepted(T)` or `Cancelled`.
- `ExitSlot<T>` is a one-shot, single-threaded (`Rc<RefCell<...>>`) result slot
  matching GPUI conventions. `resolve` is idempotent and never panics on
  double-resolve; dropping without resolving yields `Cancelled`.

Use these when a background D-Bus portal listener spawns
`open_window::<PickerApp>` windows on demand and resolves responses on close or
cancel. The host owns the slot, the D-Bus thread sends outcomes over a channel,
and the GPUI thread calls `resolve` exactly once. `resolve` is idempotent:
only the first call takes effect, later calls return `false` and never panic.
`App::on_window_closed` is a global subscription that fires for any window,
so a close handler must filter by the picker's `WindowId` before resolving
`Cancelled`; `into_outcome` on an unresolved slot reports `Cancelled`.
`MeniscusApp` and `run_app::<A>()` are unchanged. See
`docs/design/meniscus-app.md` section 8 for the full recommended pattern.

## 10. Keeping this guide current

Whenever a pull request in `retblast/meniscus` adds, removes, renames, or
changes the signature of any consumer-facing control, material helper, token
field, `SurfaceTag`, `Radii` field, `IconName` variant, or HTML mock kit class,
update this file in the same pull request and refresh the verified commit SHA
in the opening paragraph.

## Batch 1 additions

- `meniscus_client::BlurEffects` and `select_blur_effects(interfaces)` for
  Wayland blur/material capability selection.
- `meniscus_ui::theme::button::icon_button_with_focus(id: impl Into<SharedString>, aria_label: impl Into<SharedString>, icon: impl IntoElement, selected: Option<bool>, enabled: bool, tokens: &Tokens, focus_handle: &FocusHandle, on_click: ...)`.
- `Tokens.colors` is a field (`core::theme::Palette`), not a method: use `tokens.colors.ink`, not `tokens.colors()`.
- `button::toned(id: impl Into<SharedString>, aria_label: impl Into<SharedString>, content: impl IntoElement, tone: Tone, selected: Option<bool>, enabled: bool, tokens: &Tokens, on_click: ...)` and `button::toned_with_icon(id, label: &'static str, icon: icons::IconName, tone: Tone, selected, enabled, tokens, on_click)` are the color-forward wrappers over `button::styled` with `Tone::{Neutral, Accent, Danger}`. `button::droplet` and `button::droplet_with_icon` are deprecated in favour of `button::toned` / `button::toned_with_icon` (not plain `button::button`). `Tone::Neutral` uses a visible resting glass tint (frost mixed toward ink) with 4.5:1 ink contrast, not the washed-out frost fallback.
- `meniscus_core::theme::SurfaceRegion::with_clip_rect(clip)` and
  `intersect_clip(clip)`.
- Static backdrop blur caching is opt-out: `SurfaceRegion` defaults to
  `BackdropRetention::Retained`; use `bypass_backdrop_cache()` (or
  `with_backdrop_retention(BackdropRetention::Bypass)`) for animated or
  continuously changing regions. See the "Static backdrop cache contract"
  section in `docs/design-guide.md` for the invalidation invariants.

## Table and grid primitives (`meniscus_ui`)

- `meniscus_ui::table`: `SortDirection`, `ColumnWidth`, `TableColumn`, `SortState`, `SelectionModel`, `VirtualRange`, `visible_row_range`, `NavKey`, `navigate_list_index`, `sortable_header`, `virtualized_container`.
- `meniscus_ui::grid`: `GridLayout`, `compute_grid_layout`, `visible_grid_range`, `GridNavKey`, `navigate_grid_index`, `virtualized_grid_viewport`.

## Drag and drop (`meniscus_ui::dnd`)
- `DropTargetState { Idle, Active, Valid, Invalid }` — all four states have distinct border and background values in both normal and high-contrast modes.
- `DragGhostSpec::new(label).count(n).icon(IconName)` plus `drag_ghost_card(spec: DragGhostSpec, tokens: &Tokens) -> impl IntoElement` (paints the accent background with `accent_ink` text).
- `drop_target_border_color(state: DropTargetState, tokens: &Tokens) -> Rgba` and `drop_target_background(state: DropTargetState, tokens: &Tokens) -> Rgba`.

## Context menu (`meniscus_ui::menu`)
- `MenuEntry::action`, `MenuEntry::separator`, `MenuEntry::submenu`; builders `.icon(IconName)`, `.shortcut(impl Into<SharedString>)`, `.disabled(bool)`.
- `MenuState`, `MenuKey`, `handle_menu_key(state: &mut MenuState, entries: &[MenuEntry], key: MenuKey) -> MenuKeyOutcome`, `next_enabled_index(entries, current, delta)`, `type_ahead_index(entries, ch, current)`.
- `menu_panel(id: impl Into<SharedString>, entries: &[MenuEntry], open_submenu_index: Option<usize>, active_index: Option<usize>, tokens: &Tokens, on_select: impl Fn(&[usize]) + 'static, on_toggle_submenu: impl Fn(usize) + 'static) -> impl IntoElement`. Non-disabled actions wire `on_select(&[i])`; submenus wire `on_toggle_submenu(i)`; non-disabled submenu child actions wire `on_select(&[i, child_index])`; `shortcut` renders as the trailing hint. `MenuEntry` also has `.selected(bool)` (`Option<bool>`, forwarded to `Row::selected` when `Some`) and `.aria_keyshortcuts(impl Into<SharedString>)` (forwarded to `Row::aria_keyshortcuts` when `Some`), for both top-level and submenu child rows. Top-level rows combine the two selection sources as `active_index == Some(i) || entry.selected.unwrap_or(false)`: the keyboard active highlight always wins and `entry.selected == Some(false)` never erases it. A disabled row with `selected == Some(true)` renders disabled but passes `aria_selected(false)` so screen readers do not announce it as selected. Row IDs use `entry.id` when non-empty and fall back to `{panel_id}-{i}` (children: `{panel_id}-{i}-{child_index}`) only when it is empty.
- Pointer-driven simple menus (no `MenuState`): `SimpleMenuItem::action(id, label)` / `::separator()` with builders `.icon(IconName)`, `.shortcut(...)`, `.aria_keyshortcuts(...)`, `.selected(bool)`, `.disabled(bool)`, `.on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)`, rendered by `simple_menu_panel(id, Vec<SimpleMenuItem>, tokens) -> impl IntoElement` (frost panel, 240 px wide, `Row` per item). `SimpleMenuItem` only constructs `Action`/`Separator` (`kind` is private); separators ignore the `icon`/`shortcut`/`on_click` builders and render as a hairline. Row IDs use `item.id` when non-empty, falling back to `{panel_id}-{i}` only when empty; a disabled item with `selected == Some(true)` passes `aria_selected(false)`. Each row is wrapped in `.occlude()` so presses are captured by the row instead of falling through to elements behind the panel. Use `menu_panel` + `MenuState` only when keyboard navigation or submenus are needed.

## Scrollbars (`meniscus_ui::scrollbar`)

Use a `controls::PageScroll` for the view and wrap content with `scrollbar::scroll_area` for a vertical scrollbar, or `scrollbar::scroll_area_styled` for custom axes and style. For an arbitrary `ScrollHandle`, add `scrollbar::scrollbar` as an overlay inside a relative parent.

```rust
use meniscus_ui::scrollbar::{self, ScrollbarAxes, ScrollbarStyle};
use meniscus_ui::theme::controls::PageScroll;

let scroll = PageScroll::default();
scrollbar::scroll_area("tab-content", &scroll, content, &tokens)
scrollbar::scroll_area_styled(
    "panel",
    &scroll,
    content,
    ScrollbarAxes::Both,
    ScrollbarStyle::from_tokens(&tokens).with_thickness(10.0),
    &tokens,
)
scrollbar::scrollbar("list", &handle, scrollbar::ScrollbarAxis::Vertical, ScrollbarStyle::default(), &tokens)
```

`scrollbar_for_page` cancels eased wheel motion on click and drag. The scrollbar paints from `handle.bounds()`, `handle.max_offset()`, and `handle.offset()` at paint time, so it takes no layout space.

Token defaults come from `tokens.controls.scrollbar` (`ScrollbarTokens`), also exported as `--mn-scrollbar-*` in `tokens.css`. Overlay scrollbars fade out after `idle_dwell_ms` over `fade_duration_ms` by default. `Preferences::always_show_scrollbars` (propagated via `org.meniscus.Appearance1`) or `high_contrast` keeps them visible.

Built-in default wiring: `calendar::calendar_page` and `calendar::calendar_page_with_selection` include a pinned vertical overlay scrollbar by default. For tab content areas, use `tab::tab_panel_scrollable` and `tab::tab_panel_scrollable_styled`.

For virtualized lists and grids, use `scrollbar::virtual_scrollbar` (read-only) and `scrollbar::virtual_scrollbar_interactive`, or the combined helpers `table::virtualized_container_with_scrollbar` and `grid::virtualized_grid_container_with_scrollbar`.

## Accent tint policy, radio pebbles, and cross-app embedding

- **`TintPolicy` (`meniscus_core::theme::TintPolicy`):** `Inherit` (default) or `Untintable { reason: &'static str }` (helper `TintPolicy::untintable(reason)`). Call `tokens.tint_surface(base, share, policy, inks)` to tint custom surfaces safely; contrast clamping steps down via 8-step binary search (`max_readable_mix`) instead of dropping straight to `0%`. Non-high-contrast solid fallbacks retain a subtle `0.6 * glass.accent_mix` tint; `high_contrast` and `TintPolicy::Untintable` stay exact.
- **Radio choice rows (`meniscus_ui::row`):** Use `Row::new(id, label).radio_choice(selected)` (`ChoiceStyle::SeaGlassLens`) for vertical mutually exclusive options instead of circular radio bullseye dots. Selected options sweep a feathered translucent accent wash inward from the right edge with a top glass chamfer and a `6px -> 18px` trailing dewdrop bead, keeping the left side clear even on hover. Use `controls::segmented` for 2–4 horizontal choices.
- **Cross-app embedding (`meniscus_ui::embed`):** Mount reusable R-suite components with `embed_slot(id, content, EmbedSlotOptions::from_tab_radius(radius), &tokens)` and render `unavailable_card` when a guest returns `EmbedStatus::Unavailable` or `EmbedStatus::Failed`. Start from `ComponentCapabilities::none()`. Guests contribute status bar items via `EmbedHostEvent::StatusItemsChanged(Vec<EmbeddedStatusItem>)` instead of drawing duplicate status bars; hosts namespace, gate interactivity, and priority-sort them with `resolve_status_items`. See `agents/cross-app-components.md`.
