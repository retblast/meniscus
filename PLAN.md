# Meniscus design, architecture and delivery plan

Meniscus defines how R-suite applications look and behave. A user who learns one
application should recognize the same actions, feedback and settings in the next.
The current milestone is a reusable Rust library and a native component gallery.
Keep changes in Meniscus. Application adoption and configuration overlays come later.

## Start here

- [Progress](#progress) records implemented work and the next checks.
- [What we are building](#what-we-are-building) explains the product and decisions.
- [Architecture](#architecture-and-public-contracts) maps the crates and extraction boundaries.
- [Interaction and materials](#interaction-and-material-specification) describes the design rules.
- [Shared application behavior](#shared-application-behavior) lists patterns and their owners.
- [Suite appearance and NixOS](#suite-appearance-and-nixos) covers live settings, locks and overrides.
- [Gallery inventory](#gallery-inventory-and-verification) defines coverage and quality gates.
- [Adoption and releases](#adoption-distribution-and-release-policy) describes migration and milestones.
- [Gallery verification](#gallery-verification) gives local commands.

## Progress

Update this table after each verified milestone. Record the check and its scope,
the remaining gap and the next action. Check the current tree and running jobs
before resuming. A successful build alone cannot establish visual parity.

| Area | State | Evidence and next action |
| --- | --- | --- |
| Repository | Published source | Initial history pushed to [GitHub](https://github.com/retblast/meniscus). Licensed under MIT (`LICENSE`). No release or consumer migration yet. |
| Design foundations | Implemented | 271149f and 9d42a69. Core tests cover colour, contrast, geometry, motion, preferences, policy and manifest validation. |
| Sea-glass optics | Implemented | Shared `SeaGlassMaterial` presets in `core` (`light`/`dark` transmittance, edge absorption, scattering, roughness, rim thickness, backlight) exposed on `Tokens` and consumed by `optics`, `pebble`, `materials`, fields, rims, panels, toast, tooltip and `ambient_chrome`. Fields and slider nubs route through the shared fill texture. Raised level wells, projective fade fills, switch knob/off track, segmented track and slider/loading tracks use the shared fills and edge absorption; clear pebble hover/press draws an absorbed inset rim while keeping the center transparent, with panel drop shadows clipped outside their bounds and clear-pebble hover/press drop shadows suppressed. Unified folder presses pivot around `panel_bounds.center()` with a calm 0.35 panel tilt; inactive tabs and groups tilt gently from panel press depth and tuck downward behind the rounded active sheet, with column-expanded clipping during projection. Solid cards, active sheets and inactive tabs use River Slate presets with subtle stone gradients, accent active-tab ink, softer inactive borders, top bevels inside the border and recessed inactive tuck shadows. Active-ear presses normalize tilt contact against the ear while pivoting the sheet on the panel; selected grouped tabs stay one unified ear with a centered accent close-all chip, Alt reveal sizing is dynamic, and pane hover stays sticky. Gallery tabs track stable IDs and panes so closing Overview, a pane or a group removes only the intended target. Verified: fmt, strict clippy, 106 core + 142 UI + 3 client + 3 gallery tests, gallery build, `scripts/smoke-gallery`, `nix flake check --no-update-lock-file`. Next: refresh HTML mock material recipe when parity comparison is updated. |
| GPUI materials and controls | Extracted | 03d5c94, 046cd6e, 0fd4eb0. The workspace has 103 core, 120 UI and 3 client tests (`cargo fmt`, strict `clippy`, headless `cargo test --workspace --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc`, `scripts/smoke-gallery`, `scripts/compare-gallery` on all seven pages, and `nix flake check --no-build` pass on the `dc69d453` pin; the full `nix flake check` passes after that gpui commit was pushed to `retblast/gpui`). Added `button`/`icon_button`, `tab_strip`/`tab_label` (overflow-clipped, isolated drag spacer), `frost_panel` (continuous emerge alpha, clipped bounds), and `optics` (`surface_optics`, `sea_glass_alpha`, `sea_glass_fill`, `optical_pebble`). Keep visual and behavioral evidence separate. |
| Compositor adapter | Implemented | `dc69d453` pin across workspace crates and `Cargo.lock`; `ui/src/theme/compositor.rs` maps ordered `SurfaceRegion` lists to `CompositorRegion` with clipping, radius clamping, 64-region cap, clear/idempotent apply helpers, overlay-layer fallback helpers and cursor-light observation; `SurfaceTag::effective`/`optics` gate `high_contrast` with reduced transparency and power saver; `gallery/examples/compositor_adapter.rs` demo runs under a headless compositor without rcomp. Verification: fmt, strict clippy, 103 core + 120 UI + 3 client tests, build, `scripts/smoke-gallery`, all seven `scripts/compare-gallery` pages and full `nix flake check`. rcomp v3 server region list and overlay composition are implemented in rcomp `0a1186f`; next: app opt-in to the split. |
| River pebble | Implemented | State test passed. Compare hover, press, focus and selection with the mock. |
| Gallery | Parity passing | Default Cargo app since ad8bc92. `616a37e` matches `Inputs` field height to 34 px. All four pages pass `scripts/compare-gallery --page` with 0 geometry mismatches (pixel delta 0.36–0.89%, budget 2%). `ed56938` fixes the slider tab count in `scripts/smoke-gallery`, which passes end to end. `scripts/compare-gallery` accepts `--width`, `--height`, and `--scale`. |
| NixOS | Packaged + Home Manager | Development shell, core check, NixOS policy module (`module.nix`: `reducedMotion`, `highContrast`, `reducedTransparency`), Home Manager module (`home-manager.nix`: `homeManagerModules.default` writing `xdg.configFile."meniscus/overlay.json"`), and packaged gallery (`nix build .#`, `nix run .#`). `nix flake check` passes. |
| Typography | Implemented in gallery | [Role rules](docs/typography.md). Fontconfig resolves all four roles. Shell preference UI and live propagation remain deferred. |
| Design guide | Updated | [docs/design-guide.md](docs/design-guide.md) and [docs/mocks/tactile-pebble.html](docs/mocks/tactile-pebble.html) (`f0616fa`) capture the sea-glass pebble recipe, recessed paper motif, optical clear pebbles + global cursor light, `SurfaceOptics` edge refraction + chromatic fringe, liquid slider/loading bar, and native-first suite philosophy. Required for `rcomp` v0.5.0 (`../rcomp/PLAN.md`). |
| CI | Configured | [.github/workflows/ci.yml](.github/workflows/ci.yml) runs `cargo fmt`, strict `clippy`, `meniscus-core` independence tests, headless workspace tests, and `nix flake check --no-update-lock-file` on push/PR to `main`. Not yet executed on a remote runner. |
| Shared UI extraction | Implemented | Icons (`icons::IconName`/`Assets`), real text input, emoji font pipeline (`fonts::emoji_font`, `load_emoji_fallback`, file resolution), rows (`row::Row`), surface-neutral panel geometry/fx (`panel::{resolve_panel, PanelRenderer, RefractionPaint}`), backdrop policy (`core::theme::backdrop`), OSD/tooltip/toast/dock presenters, month-grid calendar (`calendar::{CalendarState, CalendarLocale, AgendaState, month_grid, calendar_page}`, including bounded locale and khal agenda readers), feature-agnostic `SurfaceRegion` hints and the stacked-pebble compositor rule and `meniscus-client`. Removed legacy public `controls` entry points (droplet/ghost/toggle/slider/level helpers) in favour of `button`, `row`, `toggle`, `slider` and `level` modules. All buttons now use the single pebble interaction with custom fill/ink styles; former droplet actions are filled pebbles. Gallery adds real Inputs entry, row states on Panels and an Overlays page; `compare-gallery` passes all seven pages. |
| Application adoption | In progress | `retblast/rterm` PR [#12](https://github.com/retblast/rterm/pull/12) bumps `meniscus` to `20e6873` (PR #11 merged `8f1b29c` + `notebook.rs`/`popup.rs` fixes). `retblast/rshell` `origin/main` is at `a3bfdf4` (`meniscus@20e6873` + `0.25.2`). Remaining local widget call sites still need swapping onto `meniscus_ui::{button, tab, panel, optics}`. |
| M5 / M6 foundations | Contract complete (daemon in `rcomp`) | `20e6873` and `804204e` provide `core/src/appearance.rs` (`org.meniscus.Appearance1`, `AppearanceSnapshot`, `AppearanceState`, `apply_to`) and `core/src/patterns.rs` (`CommandItem`, `neighbor_after_close`, `QueryGate`). **`rcomp` owns and publishes `org.meniscus.Appearance1`** so appearance state works without `rshell`; `meniscus-core` remains the pure-Rust schema/client contract. |
| Consumer API contracts | Implemented | Row press/ARIA contract (`full_width`, `stacked`), host-facing `toast::ToastRenderer`, `materials::finish_projective_control`/`projective_control_pressed`, momentary `Option<bool>` buttons, `tab::TabStyle` + `tab::grouped_tabs`, `BlurCapability` opaque fallbacks (`Preferences::force_opaque`), and automatic component compositor region recording with `compositor::configure_window`. Tests cover rows, toast motion/timeout/replacement/reduced motion, tabs and grouped layout/reveal/scroll, blur capabilities, and deduplicated region flush. Gallery Panels/Tabs/Overlays and HTML mock updated. Follow-up: the Tabs page uses one connected folder sheet with a grouped pane ear and Alt-hover close-all reveal, paper tabs have ear-clipped hover washes and inset focus contours, grouped Alt-hover titles stay visible while scrolling, switcher choices are pebble buttons in one track with darker fill edges, dock tiles use the shared pebble control, calendar days are selectable, fields use an inset 82% sea-glass fill, stacked shortcut rows have balanced padding, and dark frost uses a 20% stronger accent share. Latest polish: inset focus contours, soft inset sea-glass/field edges, width-independent tab-ear press tilt, active-tab hover fill, grouped ear hover washes, grouped ears fixed against flex shrink, InputModalityIndependent reveal hover, a rounded close-all chip, and gallery root focus restoration after page switches so Alt reveal needs no mouse move. Verified: fmt, strict clippy, 104 core + 136 UI + 3 client tests, smoke gallery, all seven parity pages with 0 layout mismatches (0.22–1.40% pixel delta), `nix flake check --no-update-lock-file`. Second polish: folder tabs clip and scroll horizontally with edge fades (trackpad horizontal and vertical wheel), inactive tab/group/pane fills derive from the active accent, the active grouped ear spans only its active pane, Alt-hover expands only the hovered singular tab or grouped pane with title scrolling plus the close-all chip, hover fills cover the ear foot fillets and panel corner wedges, tab press pivots on the pressed face, text fields and slider nubs share the pebble fill texture, calendar days use the shared pebble control, and panel shortcut buttons are pebble buttons. Polish follow-up: inactive tab washes raised by 25%, inactive grouped panes use rounded ear shapes, selected groups no longer darken their active pane when another pane is hovered, tab-strip wheel scrolling eases through the shared motion duration/ease-out curve, and the AGENTS smooth-scrolling rule is recorded. Verified: fmt, strict clippy, 104 core + 136 UI + 3 client tests, smoke gallery, all seven parity pages with 0 layout mismatches (0.22–1.40% pixel delta), `nix flake check --no-update-lock-file`. Next: consumer migrations remain separate work. |
| Unified Pebble controls | Implemented | One Pebble face (`pebble::face_layer` + `Pressure::projective`) with `Shape::Capsule` for single-line buttons, `Shape::Rounded` for multi-line/tall tiles and `Shape::Chip` for compact/square chips. `materials::projective_control` and `row::Row` share the face and tilt pipeline; `button::droplet`/`droplet_with_icon` accept `selected`/`enabled`; legacy `DropletStyle`, `Tone::tint`/`wash`, `FocusShape::Droplet`, `sea_glass_row_layer`, `ghost_face_projective` and the old fade face are removed. Panel emerge cross-dissolves the blob into final depth/shadows/rim/content, warms final-shape refraction, scales `surface_rim` with emerge opacity and uses shorter popover timings. `tab_group` is re-exported, calendar today uses an accent-ink dot instead of a static border, and dock tiles expose selected state consistently. Gallery shortcut tiles use the rounded shape with regression coverage. Verified: fmt, strict clippy, 106 core + 143 UI + 3 client + 4 gallery tests, `scripts/smoke-gallery`, all seven `scripts/compare-gallery` pages (0 layout mismatches, 0.80–1.80% pixel delta). Version 0.3.0. Next: port consumers to the unified API. |
| Finalized primitives | Implemented | Unified material invariant documented and shared through `materials::paint_sea_glass_texture`: panels, pebbles and raised `level::Well` containers use the same translucent sea-glass texture, clarity and soft edge absorption. `level::Well::new(id)` is a builder using `pebble::attach_face` so interactive wells tilt with a fixed hit target while passive/disabled wells keep `block_panel_press` and drop button/focus ARIA; the quiet `level::header` and fluid slider follow, and slider mouse-down/click propagation stops. Added `pebble::Shape::Circle` with enforced 1:1 square sizing for `button::icon_button`, `pebble::Style::rounded()`/`circle()`, and `widget::{status, Widget, pill}` flush tinted status stadium with circular Pebble, tabular metadata, mutually exclusive icon/action and press-blocking. Projective controls and `toggle::row` use `pebble::attach_face` through the `ProjectiveControl` builder/finalizer. Panel depth cross-dissolve starts immediately (0–55% emerge) and popover close is 150 ms. Sea-glass panels and rimmed surfaces keep straight borders and rims only for high contrast or solid fallback; `paint_sea_glass_texture` is the sole edge renderer for normal translucent panels, pebbles and wells. Tab faces, hover fills, grouped pane fills and soft edges paint through clamped rounded-top polygons, with one continuous active-ear hover polygon. Only the Well slider keeps gentle liquid bounce; switches and read-only indicators use critically damped zero-bounce motion. Documented the rcomp `meniscus_material_manager_v1` optical stacking contract in crate docs, `docs/design-guide.md` and `AGENTS.md`. Verified: fmt, strict clippy, 106 core + 160 UI + 3 client + 4 gallery tests, `scripts/smoke-gallery` (smooth rounded corners on `demo-frost-panel` verified in `Panels.png`; `Tabs.png` clean). Next: port consumers and implement rcomp stacking. |
| Preference overlays | Core & Nix modules complete | `3d27e46`, `4fec898`, and `804204e` implement `Source`, `Resolved<T>`, `resolve_bool`, `PreferenceOverlay` (`load`, `save_atomic`, `resolve_*`, `revert_*`), and `Policy` for `reducedMotion`, `highContrast`, and `reducedTransparency`. `module.nix` and `home-manager.nix` emit matching sparse JSON files. UI settings integration remains in consuming apps. |
| Issue fixes #120, #121, #122 | Implemented | #120 adds a paint-time clip stack and `compositor::clip_region`, wraps the frost panel, pressable panel and emerging card builders, and forwards the combined clip through the v6 region constructor. #121 adds paint-time `compositor::chrome_layer` and routes all pebble controls (via `pebble::attach_face`), frost panel/card builders, toasts, tooltips, tabs, OSD pills and folder tab sheets to the active effect layer. #122 adds idempotent `init_logging` with per-target quieting wired into `AppHost::new_with`. Verified: fmt, strict workspace clippy, locked workspace tests all green (including new clip, chrome and logging tests), full `nix flake check`, leak scan clean. Commits are unsigned on `fix/issues-120-121-122`; the owner signs and lands. Next: bump consumer pins in rterm and rshell, then verify frost chrome and clipped scroll spill under rcomp with the overlay split. |
| Per-element ink hints (#130) | Implemented | Contrast-based dark/light glass ink selection. Unified `Tokens::resolve_element_ink` API with explicit `InkInsufficient` errors (no opaque fallback). Default 0.14 pressed accent tint + `accent_ink` content, with `Style::without_press_tint()` opt-out; custom-tone `Selected` mixes `selection.fill` toward `tone` at 0.20. Verified: fmt, strict workspace clippy, isolated workspace tests (21 client, 145 core, 4 gallery, 353 UI, 2 consumer-ui-docs = 525 passed, 0 failed, 3 ignored). Next steps: `nix flake check --no-update-lock-file`, v8 protocol + `rcomp` #70 + UI ElementId bridge + `rterm` #38 pilot. |
| Issue fixes #123, #124 | Implemented | #123: `docs/design/meniscus-material-manager.xml` is marked canonical (CANONICAL COPY + APPEND-ONLY RULE header), `scripts/check-protocol-sync` and `protocol/pins.txt` are added, and CI runs the check. It compares declaration order, versions, argument signatures and enum entries of the gpui copy (Cargo.lock rev) and the rcomp copy (pins rev) with the canonical file; comments/prose may differ, wire drift fails. A deliberate event reorder exits 1 with the differing declarations. #124: the gpui pin is refreshed to `ef6b4aaf` and all `CompositorRegion::new`/`new_v6` call sites pass an element id (`region()` gains the same parameter). Regions now carry the region's paint-slot id (`ElementId::named_usize("meniscus-region", index)`) instead of a geometry hash, so scroll/resize keep compositor per-region state; a record that resolves to opaque still flushes and clears stale hints. Verified: protocol check, fmt, strict clippy, locked workspace tests (21 client + 128 core + 4 gallery + 349 UI + 2 docs), gallery smoke (seven pages plus appearance/reset/toolbar/droplets/row/slider interactions), `nix flake check --no-update-lock-file`. Follow-up resolved by #125 below (widget id from `current_element_id`); consumer copies still differ in comments/prose only. |

| Issue fixes #125 | Implemented | #125 sources each compositor region's element id from `Window::current_element_id()` captured during paint instead of the paint slot, so the protocol region id follows the widget across geometry changes. `PendingRegion` stores the captured id and the flush replays it, falls back to the paint slot when no identified ancestor exists. Duplicate ids are a bug now: `resolve_element_ids` fails via `debug_assert` in debug builds and tests, and only falls back to a deterministic `NamedChild` id in release so release never emits a collision. `FolderTabsElement` paints sheet and ear with distinct explicit ids via a new `record_region_with_id` (each a `NamedChild` of the widget id). The gpui pin moves to `31ca515a` (the `current_element_id` commit that also carries #124's `element_id` requirement). Verified: compositor tests incl. new ones (distinct ids preserved; duplicate panics in debug / falls back in release; explicit-id record keeps both ids), full locked workspace suite 21+128+4+353+2 green, strict clippy `-D warnings`, fmt, protocol sync (gpui@31ca515a wire matches canonical, prose-only noted), `nix flake check --no-build`, gallery smoke (seven pages). Signed commit on `fix/issues-123-124`, not pushed. Next: bump consumer pins in rterm/rshell to this commit and re-run their gallery smoke. |
| Issue fixes #126–#129 (v0.5.0) | Implemented | #126 adds `resolve_close_button_colors` with `>= 4.5:1` contrast-picked glyph ink across plain/grouped tab close buttons (plus transparent-face alpha guard and `close_group` rest check) and chains `.focus_visible` after `focus_ring` keeping `FOCUS_MARK`. #128 adds `ToastPresenter` hover-hold (`set_hovered`, `TOAST_RESUME_GRACE = 1500 ms`, `remaining`, `countdown_coverage`, replacement-stays-held). #127 adds the translucent contrast-resolved accent wash wipe (`resolve_countdown_wash`, `step_coverage`, `ToastFrame::coverage`, breaking `toast_card` / `ToastRenderer::render` signatures, `AppHost` customizable countdown ticker with sea-glass layer, gallery animation loop, `.mn-toast-countdown` mock CSS). #129 adds `ChromeEdges`, `AmbientChromeOptions`, `ambient_chrome_configured`, and `ambient_chrome_bottom_edge`. All crates bumped to `0.5.0` with `Cargo.lock` updated; `agents/consumer-ui.md` and `agents/meniscus-internals.md` updated. Follow-up compositor-driven animation/Hz/VRR architecture filed as `#132` / `retblast/rcomp#74`. Verified: fmt, strict workspace clippy, isolated tests (`21+145+4+364+2 = 536` passed, 0 failed, 3 ignored), `nix flake check --no-update-lock-file` on `0.5.0`, leak scan clean. Remaining: `scripts/smoke-gallery` / `scripts/compare-gallery` captures and isolated nested Wayland pointer/focus verification. |

## What we are building

Meniscus is the design system and application framework for the R-suite.
The goal is transfer of learning. Someone who uses the shell should know how
to find a command, edit an unfamiliar setting, dismiss a panel and recover
from a failure in another R-suite app. Apps keep their own purpose and content.

The default application is a working catalogue. It is the first place to try
a component, understand its behavior and reproduce a defect. The libraries,
human interface guidelines (HIG), HTML references, gallery and verification
tools are all parts of the product. Ship them together.

The comparison with Apple's platform is about the division of responsibilities.
A design language describes materials and hierarchy. A HIG describes decisions
and behavior. A component framework makes the ordinary implementation follow
those rules. The renderer provides graphics primitives. GPUI already supplies
the last layer. Build a renderer extension only for a demonstrated gap.
Keep the visual language original and the integration native to Linux and NixOS.

### Decisions and proposals

| Decision | Reason | Revisit when |
| --- | --- | --- |
| One repository and Cargo workspace | One change can update a token, a control, the reference and its tests | A separately maintained backend needs an independent release cycle |
| Pure Rust foundations with a separate GPUI crate | A parser, validator or service can resolve a theme without a display | A second backend needs a clearer rendering interface |
| Gallery as the default executable | New controls have a place to run before any consumer upgrade | Keep a display-free library build for CI and tools |
| NixOS as a first-class target | Package dependencies and setting ownership can be declared and tested | Keep other Linux environments functional |
| One shell preference authority with standalone fallback | An app can share the desktop appearance and still launch independently | Verify live updates in two clients |
| Explicit version upgrades | A design change must be reviewable in every consumer | Review stability once two independent applications have shipped |
| Applications remain out of scope for the current phase | Integration would entangle the extraction with unrelated application work | Start only when the owner requests migration |

Names and interfaces marked proposed are design guidance. Check a real use
case before adding a crate, service, dependency or public API. Changes to the
source applications require separate work in those repositories.


## Design contract

1. Content has priority. Use solid paper for sustained work, glass for ambient
   surfaces, frost for temporary panels and droplets for primary actions.
2. Motion shows origin and continuity. Let a second input interrupt a transition.
   Preserve the hit target during pressure. Reduced motion preserves the action.
3. Users can predict focus, dismissal and recovery across applications. Escape
   dismisses the innermost transient surface and returns focus to its trigger.
4. Preserve user work. Show failures where recovery is possible. Keep optional
   desktop services optional. Applications must work without rshell.
5. Verify contrast, keyboard operation, motion, interaction latency and native
   rendering. Measure performance before promising a budget.

## Sources and boundaries

- The extraction baseline is retblast/rshell at 1b600c7. Compare its theme,
  design language and HIG with the design revision e48ddb1. Keep proposals
  distinct from adopted rules. Do not copy shell-specific behavior into core.
- The River pebble reference is retblast/rterm at 0eea4c3 in
  `docs/design/rcode-rterm.html`, lines 209–266 and the pressure handlers.
  Toolbar, new-tab and footer tools are clear at rest. Selection is inset.
  Hover and keyboard focus raise the face. Pressure reverses the light.
  Keep these separate from the cool-mist primary action in the shell study.
- Core resolves tokens without GPUI. UI draws materials, controls and motion.
  Keep compositor ownership, wallpaper sampling, file locations, terminal
  colours and domain actions in consumers. Accept explicit inputs.
- Both applications patch GPUI. A Cargo dependency cannot impose its workspace
  patches on a consuming root. Test a standalone consumer with the matching
  renderer. Resolve the radial-light difference before migrating rterm.
  Eventually give the renderer a shared upstream independent of the shell.

## Architecture and public contracts

Read the diagram from consumers to dependencies. Dashed edges are future work.

```mermaid
flowchart TD
    Gallery["meniscus-gallery"] -->|exercises| UI["meniscus-ui"]
    Shell["rshell"] -.->|renders with| UI
    Terminal["rterm"] -.->|renders with| UI
    Other["Future R-suite apps"] -.->|use patterns| App["Application patterns"]
    App -.->|composes| UI
    UI -->|resolves values through| Core["meniscus-core"]
    UI -->|draws through| GPUI["GPUI Kit and renderer patches"]
    Desktop["Optional desktop client"] -.->|provides snapshots to| App
    Shell -.->|publishes appearance to| Desktop
    Nix["NixOS module"] -->|generates system policy for| Core
```

| Package or layer | Responsibility | Public boundary |
| --- | --- | --- |
| `meniscus-core` | sRGB colour, opacity, contrast, geometry, shadows, motion, token schema, preferences and policy | Values, pure calculations and explicit parsing or loading. No GPUI, D-Bus or Wayland requirement |
| `meniscus-client` | Optional appearance-service client (`org.meniscus.Appearance1`) | Connection, retry/backoff, signal-then-snapshot ordering and generation filtering. No GPUI or core dependency on zbus |
| `meniscus-ui` | Materials, typography, icons, controls, rows, text input, panel geometry/fx and overlay presenters | GPUI elements built from resolved tokens. Accept stable IDs, values and callbacks; no layer-shell dependency |
| `meniscus-gallery` | Demonstrations, fixtures and layout output | Real public library calls. Demo data stays inside the executable |
| `meniscus` facade, proposed | Convenient prelude and feature selection | Re-export a small supported API once consumer imports settle |
| `meniscus-motion`, proposed | Shared timeline, spring and interpolation tools | Extract only if motion needs independent reuse. Curves and durations live in core today |
| `meniscus-app`, proposed | Commands, settings descriptions, navigation, validation and recovery | Host-independent models and patterns with application callbacks |
| `meniscus-desktop`, proposed | Optional appearance client, portal and desktop adapters | Keep system calls and reconnection away from rendering. No dependency on a running shell |

### Extraction map

| Original responsibility | Shared owner | Consumer responsibility |
| --- | --- | --- |
| `color.rs` and `contrast.rs` | Core colour math and minimum readable opacity | Supply the backdrop or request a conservative fallback |
| `meniscus.rs`, `motion.rs` and `depth.rs` | Default values, provenance, curves, geometry and shadow pixels | Supply output dimensions, scale and surface placement |
| `preferences.rs` and `tokens.rs` | Resolve preferences, wallpaper accent and backdrop into drawing values | Obtain settings, map outputs and request redraws |
| `manifest.rs` | Parse and validate partial `tokens.toml` overrides | Choose paths, watch replacement and retain the last valid result |
| `materials.rs` and `controls.rs` | Paint, interaction feedback and accessibility | Supply application state, accessible names and actions |
| Font selection and emoji | Resolve roles and files; rebuild and install the colour emoji fallback (`fonts::load_emoji_fallback`) | Choose system font paths/overrides (`MENISCUS_EMOJI_FONT`) and provide content overrides |
| Shell-specific error handling | Give library failures useful typed messages | Route feedback to the host's recovery UI and diagnostics |

A minimal consumer can resolve values with the existing API.

```rust
use meniscus_core::theme::{Meniscus, Preferences, Tokens};

let preferences = Preferences {
    reduced_motion: true,
    ..Preferences::default()
};
let tokens = Tokens::new(Meniscus::default(), preferences);
```

Build a surface from one resolved snapshot. Use its text roles on the same
material that supplied them. Resolve a new snapshot on a preference or backdrop
change. Avoid reading files or fetching wallpaper inside a render callback.
The host knows which output is behind a window. The library knows how to make
the chosen text readable there.

### How a host uses a pattern

A volume control receives a percentage and a change callback. Meniscus handles
focus, pointer capture, drag, numeric accessibility actions and the visual level.
The host sends a PipeWire command and handles permission, delay or device loss.
A missing reading is different from zero. Reconcile a late reply with the newest
request before restoring the displayed value.

A future settings page should declare a title, sections and typed settings.
Each setting supplies a stable key, label, help, valid range, default and edit
callback. Meniscus provides layout, keyboard navigation, search, source labels,
validation and reset. The host owns the meaning and persistence of the setting.
A future close-tabs confirmation should similarly supply the count, consequence
and action. The framework manages the initial safe focus, cancellation, failure
and focus return. Only the terminal can decide which processes to close.

## Interaction and material specification

The design language owns visual values and the HIG owns interaction rules.
A documented proposal becomes a rule only after review. Capture why a change
was adopted, where its tokens live and which fixtures demonstrate it.

| Surface or action | Presentation | Required behavior |
| --- | --- | --- |
| Ambient status | Thin glass with readable inks | Adapt to the measured output. Keep meaningful edges visible |
| Temporary panel or menu | Frost, depth, rim and optional attachment nub | Emerge from the trigger, bound blur and input to the visible surface, return focus on dismissal |
| Long reading, editing and configuration | Opaque paper and inset fields | Preserve selection, cursor visibility and scroll position |
| Secondary command | Ghost tool or River pebble where the reference calls for it | Distinguish resting, hover, keyboard focus, press, selected and disabled states |
| Primary and destructive actions | Droplet with a clear label and tone | Preserve the hit target. Keep icon and text on the same projected face. Explain destructive consequences |
| Persistent switch | Toggle track and knob | Announce label and on/off state. Handle pointer, Enter and Space |
| A small exclusive choice | Segmented group | Keep widths stable and move a single highlight between choices |
| Selected list item or tab | Selection hug | Preserve a separate visible keyboard focus ring |
| Numeric value | Slider, range, level well or read-only indicator | Support dragging, keyboard adjustment, limits, unavailable data and accessible values |
| Failure | Danger ink, icon, explanation and recovery | Keep raw errors in diagnostics. Do not rely on colour alone |

Depth expresses a relationship. A button press should not also move its parent.
Keep application windows stationary. A floating panel may respond to empty
space at reduced strength. A child owns its pressure until release or cancellation.
Light follows the surface and moves away from the contact point. Reversals
continue from the current pose. Test leaving the bounds, losing focus, repeated
activation and destruction during a transition. Stop frame requests at rest.

For River pebble, inspect the broad light, second highlight, accent gradient,
inner edges and raised shadow independently. Check the 160 ms hover and 90 ms
press reference, inset selection, keyboard focus and reduced motion. Compare
the footer and toolbar geometries separately. A cool-mist droplet remains a
distinct primary action. The shell study proposes a stadium body, a single
coupled glint, blue, rose and sage tones, pressed depth and a reduced-motion
alternative. Record gaps between that study and the extracted controls before
claiming adoption.

For accessibility, check body text at 4.5:1 and meaningful marks at 3:1 over
the supported backdrop range. Test opaque fallback, high contrast, reduced
motion, reduced transparency, power saving and absent compositor blur. Keep
text and actions available when decoration is removed. Check magnification,
font fallback, long labels, localized numerals, bidirectional text and focus
rings near clipped edges. Use the [typography rules](docs/typography.md) for
system UI, serif, monospace and emoji. Most apps inherit all four. Browsers,
editors and terminals may override content fonts independently of chrome.

## Shared application behavior

These are the intended patterns and their ownership boundaries. This inventory
is a backlog. A row does not imply that a corresponding API already exists.
Build the smallest pattern that removes duplication in a real workflow. Prove
it in the gallery and in independent clients before making it stable.

| Pattern | Meniscus supplies | Application supplies | Acceptance example |
| --- | --- | --- | --- |
| Settings | Sections, search, descriptions, validation, source labels and reset | Schema, valid ranges, side effects and persistence | Find, change, reject an invalid value, reset and reopen |
| Commands and palette | Registration, discovery, enabled state and dispatch | Stable IDs, labels, availability and handlers | Disabled action cannot run through a shortcut |
| Keyboard shortcuts | Scopes, formatting, conflict detection and remapping UI | Application bindings and reserved combinations | Text input and terminal keystrokes reach their intended owner |
| Menus and popovers | Trigger anchoring, nesting, dismissal and focus return | Commands and data | Open near an edge, traverse a submenu, Escape twice |
| Navigation and tabs | Selection, history, focus transfer and overflow | Pages, documents and lifetime decisions | Close the selected tab and preserve a predictable neighbor |
| Search and lists | Matching, highlighting, selection and empty states | Search data and cancellation | An older response cannot replace a newer query |
| Dialogs and confirmation | Clear consequence, safe initial focus and cancel | Permission to perform the operation | Cancel leaves files and processes untouched |
| Feedback and notifications | Severity, status, progress, actions and accessible announcements | Operation state and notification transport | A slow action reports pending, success or recoverable failure |
| Error recovery | Concise explanation, retry and sanitized details | Typed failure, retry semantics and logging policy | Broken provider leaves unrelated features usable |
| Accessibility | Semantic roles, names, values, tab order, visible focus and motion policy | Content descriptions and special input semantics | Complete the task with keyboard and inspect the accessibility tree |
| Localization | Message parameters, plural forms, direction and formatting | Translated strings and domain terms | Long translations wrap without clipping or loss of actions |
| Appearance | Token resolution and live updates | Backdrop context and optional preference source | Launch with no shell and recover when the provider returns |
| Window chrome | Title treatment, standard controls and saved geometry conventions | Window purpose, session state and compositor negotiation | Restore a window after its previous display disappears |
| Drag and drop | Target feedback, insertion point, cancellation and keyboard alternatives | Payload validation and final operation | Cancel across surfaces without losing the item |
| Clipboard | Common actions, feedback and unavailable states | Data, permissions and sensitive-content rules | Fail safely with no clipboard provider |
| File selection | Consistent request and cancellation behavior | Allowed formats, portal parent and file processing | A layer surface opens a chooser without exporting an invalid parent |
| About and diagnostics | Version, licenses, capability status and redaction | Product metadata and provider health | Copy diagnostics without exposing user content |

Keep terminal emulation, PTYs, VT colours, compositor IPC, wallpaper acquisition,
Bluetooth, audio routing, service ownership, business validation and privileged
writes outside Meniscus. A general library with no user experience responsibility
belongs elsewhere in the suite.

## Suite appearance and NixOS

### Live preferences

The shell is the suite preference authority. It supplies an optional desktop
service. The existing `org.rshell.Appearance1` accent service is a baseline.
Additional settings require a versioned contract and capability discovery.
Do not assume the current interface publishes the entire preference set.

The arrows show how the same source reaches two independent applications.

```mermaid
flowchart TD
    System["NixOS policy"] -->|declares managed keys| Shell["Shell settings and appearance service"]
    User["User preferences"] -->|provides editable values| Shell
    Wallpaper["Wallpaper provider"] -->|offers optional accent| Shell
    Shell -->|publishes versioned snapshot| Client["Optional appearance client"]
    Standalone["System and built-in defaults"] -->|supply fallback| Client
    Client -->|updates resolved roles| A["Application A tokens"]
    Client -->|updates resolved roles| B["Application B tokens"]
    A -->|styles chrome| Terminal["Terminal"]
    B -->|styles controls| Editor["Editor"]
    Local["Terminal profile"] -->|sets content palette| Terminal
```

1. Resolve local defaults, system font roles and valid policy before drawing.
   A session bus, wallpaper provider or shell must never be a startup requirement.
2. Subscribe before requesting an initial snapshot. Associate a reply with the
   provider generation and request that produced it. Reject stale replies.
3. Parse, validate and watch off the UI thread. Handle rename-based replacement,
   deletion, recreation and incomplete writes. Preserve the last valid snapshot
   on malformed input and report the source of the error.
4. Recompute only affected values. Refresh style and layout when required.
   Never change a terminal's ANSI colours when updating its toolbar accent.
5. Test duplicate events, disconnect, new owner, reconnect, fallback and
   cancellation with a private bus. Compare two clients before declaring sync.

Candidate shared values include accent, font families, motion, transparency,
contrast, corner preference, material opacity, blur and custom tokens.
Document which settings are defaults, which constrain a value and which are
locked. A colour or opacity override must still pass readability validation.

### Nix delivery

Keep the flake pinned. Provide an x86_64-linux development shell, default
gallery package, runnable app, named checks and an importable NixOS module.
A build must bring its headers, binaries, renderer dependencies, runtime paths
and Fontconfig support. Respect the user's font map and avoid a hard-coded GPU.
Validate a clean build with the committed Cargo and flake locks. Exercise the
installed wrapper separately from a Cargo build. Check installation without
activating a host configuration.

The current module exposes one option. Import the module from a pinned flake
input in a test configuration. This fragment illustrates the contract.

```nix
{
  imports = [ inputs.meniscus.nixosModules.default ];
  programs.meniscus.reducedMotion = true;
}
```

The module writes `/etc/meniscus/policy.json` only when the option is set.
Both true and false are managed values. An omitted option leaves control to
the user. `core/src/policy.rs` resolves this one lock. Hosts must opt into
loading and applying it. The gallery's appearance switches are demo state.
They do not change desktop settings. The richer model below remains deferred.

### Managed defaults, overrides and previews

The goal is to support both a personal declarative machine and a fleet with
organization defaults. A read-only generated file does not by itself imply
that every key is locked. Carry an explicit mode and source per key.

| Precedence, highest first | Lifetime and owner | Display and available actions |
| --- | --- | --- |
| Enforced policy | System administrator or NixOS module | Show value, lock, provider and option path. Explain where to edit. Block changes from UI, commands and persistence |
| Temporary preview | Current test session | Mark as temporary. Discard restores the saved choice. Save creates or updates an allowed override |
| Personal override | Sparse user-owned overlay | Show the effective value and underlying default. Revert removes just this key |
| Managed default | Organization or declarative configuration | Show the provider and allow customization. New defaults apply to users who have no override |
| Built-in or system fallback | Library and desktop platform | Show the resolved default when no higher layer provides a value |

Resolve each key independently. Keep provenance, requested value, effective
value, fallback reason and edit capability together. A lock always wins,
including over a preview already in progress. Preserve any earlier personal
choice separately so removing a lock can reveal it again. Decide how to handle
an organization revoking a formerly allowed choice before declaring that
behavior stable. A UI lock is not a security boundary for privileged operations.

Examples to verify when this phase begins:

- An organization recommends reduced motion. A user turns it off. A later
  default change leaves the personal override intact. Revert follows the
  newest managed default rather than the value at the time of the edit.
- A user previews a different accent. Discarding the preview restores the
  saved accent. Closing or restarting never promotes a preview to disk.
- A NixOS configuration explicitly locks a value to false. Render the false
  state, show the option name and explain why the switch is unavailable.
  A keyboard command must reach the same edit check as a pointer action.
- A policy reload arrives while a settings panel is open. Resolve it before
  committing an edit. Show a conflict if the key is no longer editable.

Use separate machine-generated and user-owned files. Never write to a Nix store
path, follow a generated symlink for mutation or rewrite a whole policy to
persist one preference. Plan a versioned sparse overlay, atomic replacement,
invalid-file diagnostics, conflict detection, migration and rollback. Keep
unrelated keys on reset. Test managed defaults, lock arrival and removal,
explicit false, absence, invalid files, unknown future keys and old clients.
Evaluate Home Manager as an optional user-level source after the core contract
works. Avoid two competing writers. Exact overlay paths, schema and provider
precedence require a design review before implementation.

## Delivery order

For each UI milestone, make the HTML reference first. Verify the compiled
application against it at 1:1 using measured geometry, state and pixel diffs.
Track any mismatch until resolved.

1. Finish materials and interactive controls. Check paper, glass, frost, droplets,
   River pebble, segmented controls, toggles, sliders, fields and focus rings.
   Review exported types and document the minimum consumer setup.
2. Use the native gallery as the acceptance surface. Capture normal and narrow
   layouts, light and dark backdrops, reduced motion, reduced transparency and
   high contrast. Test pointer, keyboard, cancellation and interrupted input.
   Add reproducible Nix builds, CI and visual regression fixtures.
3. Publish a versioned design guide and HIG after review. Tag a release only
   after compatibility and licensing review. Pin consumer upgrades explicitly.
   First migrate rshell behind a compatibility module. Then remove duplicated
   rterm chrome while preserving its terminal palette. Compare before and after.
4. Grow shared application behavior from real use cases. Candidates include
   commands, menus, settings, search, dialogs, shortcuts, recovery messages,
   localization, accessibility and appearance subscriptions. Add an app or
   desktop crate when two clients need the same behavior. Keep optional
   integrations out of the core dependency graph.
5. Finish declarative settings. Separate a locked policy from an organization
   default. A lock wins over all edits. Otherwise resolve a temporary preview,
   saved per-user override, managed default and built-in default in that order.
   Show the source, effective value and management option. Distinguish discard
   preview from revert to managed default. Remove only the relevant override.
   Never rewrite generated files or the Nix store. Test explicit false, absent
   keys, policy changes, stale reads, invalid files, restart and rollback.
   Preserve independent app use on systems without Nix.

## Gallery inventory and verification

The default app is a permanent part of the framework. Every user-facing
widget, material, state and shared interaction needs an example using the
public implementation. Keep the catalogue useful for designers, developers
and someone evaluating the suite for the first time. A screenshot of a control
is insufficient. Let the user operate it and see the resulting state.

The current example list is below. Extend the inventory when a new control or
behavior lands. A demo is implemented when it can be operated. It is verified
only for the inputs and captures actually checked.

| Area | Live example | Remaining coverage |
| --- | --- | --- |
| Navigation | Vector of pebble buttons in one track with equal geometry | Verify press/hover, narrow windows and all focus states |
| River pebble | Add a tab, pin a tab and close it. Close starts disabled | Capture press, hover, drag outside, cancellation and restored state |
| Droplets | Preview, Apply, Remove and Reset gallery | Add icon combinations, size variants, loading, unavailable and reviewed cool-mist finish |
| Ghost and selection | Show details toggles an inset selection and explanation | Verify focus ring and selection independently on multiple backgrounds |
| Inputs | Real single-line text input carried into Type, volume slider, numeric range, wells and level indicator | Inspect caret, selection, unavailable reading, increment, decrement, drag and endpoint behavior |
| Surface materials | Ambient glass, frost, paper, dark frost and utility accent choices | Add live backdrop variation, pressure, directional light and blur fallback |
| Overlays | Icons, OSD tones/level, dark-frost tooltip, toast card, dock tiles, anchored panel regions and month-grid calendar | Add live backdrop/refraction handles and host-surface lifecycle demos |
| Panels | Pressable frost panel and selectable row states (resting, hover, selected, focused, pressed, disabled) | Add more row content combinations and keyboard list navigation |
| Typography | Four resolved families, editable sample and numeric content | Verify fallback glyphs, emoji sequences, weights, truncation, scaling and long text |
| Appearance | Reduced motion, high contrast and reduced transparency apply across pages | Add power saving, cursor halo, opacity controls and a token inspector |
| Motion | Live press, segment transition and switches | Add replay, interruption, timing markers and a reduced-motion comparison |
| Desktop patterns | Planned | Add settings, palette, menus, dialogs, navigation, lists, recovery, unavailable services and a simulated policy provider as each API lands |

The gallery must stay safe. Use simulated operations and local fixtures. The
Remove button only demonstrates feedback. Avoid touching the user's workspace,
clipboard, notifications, configuration or host services. Keep examples usable
offline. A future component detail view should link the rule, anatomy, Rust
usage, token names, accessibility semantics and verification fixture. Provide
search when the catalogue grows beyond direct category navigation.

### HTML first, native evidence second

1. Identify the source revision, expected outcomes and relevant HIG rule.
   Build the HTML mock first. Use stable names, fixtures and deterministic state.
   Review its behavior at the requested viewport, scale and fonts. Keep the
   HTML independent of native measurements so it can catch a regression.
2. Implement the example with shared controls. Avoid gallery-only copies of the
   renderer. Capture the compiled app in a disposable compositor with private
   configuration, home, sockets and session bus. Never use the owner's desktop.
3. Record actual layout after the window settles. The gallery's `--dump` emits
   newline-delimited JSON with logical bounds, scale and demo values. The
   probe covers child controls on all four pages (`Buttons`, `Inputs`,
   `Materials`, `Type`). It omits entered text. Extend it to
   stable semantic roles, clipping, focus and resolved style as needed. Keep
   output opt-in, bounded and free of private data.
4. Compare the same frame in both implementations. Require the same IDs,
   measured geometry and composited pixels. A missing control, unmatched state,
   stale capture or changed pixel is a failure. Compare focus, selection,
   hover, press, disabled, loading, error and recovery where applicable.
   Save the native image, browser image, JSON and diff. Never move a reference
   to match an implementation without reviewing the design change first.
5. Test the full interaction. Open, focus, act, interrupt, cancel or commit,
   dismiss and reopen. Compare before, during and after motion. Test mouse,
   keyboard, repeated input, drag leaving the control and service loss.
   Confirm both visual feedback and the resulting domain event.
6. Repeat at narrow and wide sizes, 1×, 4/3×, 5/3× and 2×. Primary target
   displays are 2560 × 1600 at 5/3× (logical 1536 × 960, 14 in external) and
   1920 × 1200 at 4/3× (logical 1440 × 900, 16 in laptop). Test different
   fonts and light, dark, patterned and unknown backdrops. Record font files,
   renderer, application revision and output settings with evidence.
7. Measure idle CPU, frame time, dropped frames, allocation rate, startup cost
   and input latency on a stated workload. Compare against a saved baseline.
   Record hardware and software rendering separately. Do not infer hardware
   performance from a headless run.

The comparison covers all four pages at 1280 × 720 and scale 1. All four
pages pass geometry: 0 mismatches. Two effects made exact equality
impossible and are documented here:

- Chromium reports fractional CSS pixels and GPUI snaps every measured size
  up to the device grid, so a control and everything after it can drift by
  the summed rounding of its predecessors. The comparison allows up to 2
  device pixels per edge; real regressions observed so far are 3 px and
  larger.
- Chromium and GPUI rasterise text differently, so every glyph edge differs
  by a few percent. The pixel check counts pixels that change by more than
  5% per channel and fails above 2% of the frame. Measured deltas are
  0.36–0.89%. The geometry check is the primary gate; the pixel check is a
  backstop for missing or re-coloured elements.

The earlier Inputs and Type offsets came from two real bugs now fixed: the
emoji canvas was 24 px tall inside a 21 px line box, and the HTML mock still
described the pre-implementation Inputs page (a bare progress bar) instead of
the shipped field, level wells and level indicator. The mock was updated to
describe the shipped layout, which is the mock's role going forward. A
passing keyboard smoke test remains independent evidence; it cannot close a
visual parity issue on its own.

### Automated quality gates

| Gate | Run or collect | Failure condition |
| --- | --- | --- |
| Core independence | `cargo test --locked -p meniscus-core` | Design math requires a display or a valid old manifest stops loading |
| Workspace | Formatting, strict Clippy and locked tests in [AGENTS.md](AGENTS.md) | Warnings, failing tests, empty intended filter or stale lock |
| Protocol sync | `scripts/check-protocol-sync` in CI | Canonical and both consumer wire definitions match; reordered or inserted requests/events fail |
| Nix | Flake checks, default package build and isolated wrapper startup | Undeclared inputs, missing runtime libraries, unavailable fonts or wrong policy output |
| Native interaction | `scripts/smoke-gallery` plus page-specific scenarios | Missing transition, wrong output state, unexpected crash or duplicate capture |
| Visual | `scripts/compare-gallery` and timed state captures | Missing IDs, geometry mismatch or differing pixels |
| Accessibility | Keyboard traversal, role tree, contrast math and actual captures | Unreachable control, missing value, clipped focus or unreadable text |
| Consumers | Clean external fixture and both application builds during adoption | Missing patches, duplicate incompatible GPUI types or host dependency in core |
| Release | Changelog, licenses, tag, reference revision and migration notes | Unreviewed API change or undocumented compatibility gap |

Run these checks in CI as the required runners become available. Record local
checks separately. A workflow file alone is not evidence that a check passed.

## Adoption, distribution and release policy

### Before the first consumer

1. Inventory the dependency graph and the actual APIs used in both applications.
   The extraction used GPUI Kit 0.9.0 and GPUI pre 0.3.11. Both applications
   started with local patches. They differ in rendering and accessibility.
2. Keep the renderer and GPU backend on the same revision. Meniscus now pins
   [`retblast/gpui`](https://github.com/retblast/gpui) directly, with the
   projective transforms and radial light patches in that fork. Verify the
   Nix output hash whenever that source changes.
3. Build a fresh external crate against the intended release. Pin the same
   `retblast/gpui` revision as `meniscus-ui`. Check the graph for duplicate
   GPUI types and compile a real control.
4. Review which types are truly public. Keep stable constructors for common
   cases, explicit escape hatches for composition and private renderer details.
   Define behavior for invalid tokens, missing providers and unsupported
   capabilities before promising compatibility.
5. Decide licensing and attribution for extracted code, design sources, icons,
   fonts and renderer dependencies. Keep any redistribution restrictions with
   the affected assets. Review the public README, examples and design wording.

### Consumer rollout

| Stage | Work | Preserve and verify |
| --- | --- | --- |
| Baselines | Record revisions, dependency pins, screenshots, tests and timing on each app | Compare under identical config, display, scale and fonts |
| rshell | Introduce a temporary theme re-export layer, then move one family at a time | `ShellApp::surface_tokens`, output selection, wallpaper sampling, diagnostics, panel input and blur, socket, CLI and config compatibility |
| rshell acceptance | Run its repository checks, before/after CLI matrix and nested shell scenarios | Open, focus, act, dismiss and reopen. Test startup, reconnect, output changes and unavailable services |
| rterm | Replace copied Meniscus controls and popup motion with shared builders | Preserve VT and ANSI palette, PTY lifecycle, cell metrics, shortcuts, selection, Unicode and independent panes |
| rterm acceptance | Run its tests, isolated terminal smoke, keyboard and native screenshot checks | Verify standalone use, embedding, live appearance, input latency and high-output workloads |
| Cleanup | Remove duplicate implementations and temporary adapters after feature parity | Search both trees for stale token copies, compare gallery and consumers, document intentional differences |

Use versioned Git dependencies first. Consumers pin a reviewed tag or revision
and commit their lockfiles. Give Meniscus its own semantic version and release
notes. The workspace version 0.1.0 is a development version until tagged.
A patch can correct a rendering defect. A new component can justify a minor
release. Treat incompatible signatures, token keys, semantics and setting
ownership changes as migration work. During 0.x, record breaks in the next
minor release. After 1.0, use a major release for incompatible changes.
Document deprecations and a migration path before removing an API.

Upgrade each app in its own reviewed change. Keep the previous pin available
for rollback. Do not assume the first integration's version bump still applies
when the app has advanced. A local commit, a remote branch, an annotated tag,
a published release, a package pin and a running binary are separate facts.

### Milestones and exit criteria

| Milestone | Exit evidence |
| --- | --- |
| M0 — Charter | Agreed principles, boundaries, source inventory and adoption decisions |
| M1 — Foundations | Independent token, contrast, depth, manifest, motion and preference tests |
| M2 — Controls | Shared accessible components, stable inputs, tested state transitions and documented renderer requirements |
| M3 — Gallery | Default app, complete widget inventory, adopted HTML references, native parity, interaction checks and Nix packaging |
| M4 — Adoption | Two consumers use pinned releases with before/after evidence and no copied control implementations |
| M5 — Shared behavior | Reusable settings, commands, navigation, dialogs and recovery patterns exercised in real workflows |
| M6 — Desktop integration | Versioned appearance snapshots, standalone fallback, reconnect and live multi-app validation |
| M7 — Declarative settings and stabilization | Managed defaults, locks, overlay safety, preview rollback, compatibility matrix and complete documentation |
| 1.0 — Stable framework | Independent applications exercise the supported API. Release, migration, performance, accessibility and rollback checks pass |

Do not mark an entire milestone complete because one example works. Record
which tests ran, what remains and the next smallest change that closes a gap.

## Gallery verification

The repository root selects the gallery for `cargo run --locked`. The flake
provides `nix run .` and `nix build . --no-link`. The core library remains
available with `cargo build --locked -p meniscus-core`.

For automated verification use the project development shell.

```sh
cargo build --locked
scripts/smoke-gallery
# Verify the packaged binary with no development library path:
LD_LIBRARY_PATH= nix develop --command scripts/smoke-gallery \
  "$(nix build --no-link --print-out-paths)/bin/meniscus-gallery"
scripts/compare-gallery --page Buttons   # also: Inputs, Materials, Type
```

The smoke script also accepts a packaged binary path as its first argument.
Run interactive checks in a disposable graphical session.
Provide Chromium or Google Chrome on PATH. Set
`MENISCUS_RENDER_NODE` to a render device if the headless backend requires one.
The script uses a private home, bus and compositor. It records the initial HTML
and native screenshots, measured layout, state and difference image under
`target/parity/`. Use `--compare-only` to recheck those artifacts. A nonzero
result means the reference has not passed. The static check does not verify
transitions or keyboard behavior. Capture those separately.
