# R-suite engineering guide

The common rules apply across R-suite projects and all coding tools/models.
Use the same acceptance criteria for every model.
Sibling R-suite repositories inherit this guide from `main` and keep only
their local entry points, architecture rules, and overrides in their own
`AGENTS.md` and `agents/` notes.
Keep personal settings, provider details, and machine paths outside the
repository.

<!-- rsuite-agent-layers:start -->
## Agent knowledge layers

This guide is one layer of the R-suite instructions. Load the layers in this
order. A later layer adds local rules and overrides an earlier layer only where
it says so.

1. **Shared R-suite guide** — `retblast/meniscus` `AGENTS.md` on `main`. It
   applies to Meniscus and every R-suite application.
2. **Shared topic notes** — `retblast/meniscus` `agents/*.md` on `main`. Read
   `agents/README.md` for the index, then load the notes for the current task.
3. **Repository guide** — `AGENTS.md` in the current repository. It holds entry
   points, local rules, and overrides.
4. **Repository topic notes** — `agents/*.md` in the current repository. Read
   `agents/README.md` for the index, then load the notes for the current task.
5. **Project documents** — `PLAN.md`, `STATUS.md`, `docs/`, and ADRs remain
   canonical for their subjects.

Read shared layers from the `main` branch of `retblast/meniscus`. Use a sibling
checkout at `../meniscus` when it is on `main`. Otherwise read the file from
GitHub `main`:
`https://raw.githubusercontent.com/retblast/meniscus/main/AGENTS.md` and
`https://raw.githubusercontent.com/retblast/meniscus/main/agents/<name>.md`.
Do not use a feature-branch copy or a vendored copy, and do not copy shared
text into another repository.

Shared files can change during a session when `main` moves. Re-read a shared
file when the task touches its topic. Reloading mid-session is safe and
expected.

To add knowledge, put a Markdown file in `agents/` and list it in
`agents/README.md`. Keep the guidance agnostic to the coding tool and model.
<!-- rsuite-agent-layers:end -->

## Start with evidence

- Read the nearest project instructions and the current plan. Run
  `git rev-parse --show-toplevel`, `git status --short --branch`,
  `git rev-parse HEAD` and `git worktree list`. Inspect both staged and unstaged
  changes. Preserve concurrent work. Compare a running binary, a package pin,
  and the current checkout before drawing conclusions.
- Identify the requested outcome, constraints, and one observable acceptance
  check for each behavior. For a bug, trace one input from its source through
  state to the visible result. Locate the nearest existing test before editing.
- If a path or API is missing, inspect its current definition. Do not invent a
  replacement from a previous session.
- Separate investigation from implementation. Change only the requested
  repositories. Keep reference applications read-only unless explicitly in scope.
- **Report limitations upstream:** Whenever you hit a limitation, missing API,
  missing control/icon, or defect in an owning dependency or framework
  repository (for example `retblast/gpui`, `retblast/meniscus`, or `rcomp`),
  file an issue in that corresponding repository with exact revision, minimal
  reproduction, observed vs expected behavior, and any temporary workaround.
  Do not silently work around the gap without reporting it.

## Parallel work, handoff, and PR review

- If work is split, give each contributor exclusive paths and clear roles.
  Agree on interfaces first. One integrator owns shared interfaces, manifests,
  lockfiles, and release metadata. Review the combined diff.
- Before switching models or losing context, leave a concise handoff noting the
  worktree, branch, HEAD, goal, constraints, changed files, verified results,
  active job handles, and next step.
- On resumption, verify the handoff against current files and live job status.
  Check an existing running build before starting another.
- When reviewing a pull request stack, compare each head with its declared base.
  Record dependencies, versions, and open review threads. Check combined
  behavior at the tip. When merging, land dependencies first, then re-check
  the next base, head, and CI. Stop on unexpected commits or conflicts and
  inspect the new diff. Verify the resulting tree on the destination branch.
- When opening a pull request after local checks passed on the head commit,
  put `- [x] Verified locally (<first 7 characters of the head SHA>)` in the PR
  body so CI skips the duplicate pull-request run. A new commit changes the
  head SHA and runs CI again.

## Design and behavior

### HTML reference before implementation

- Before changing a visible surface or interaction, build or update a local HTML
  mock. Name the source revision, fixtures, viewport, scale, fonts and states.
  Review the mock before writing native UI code. Preserve it as the target.
- Require 1:1 correspondence. Give controls stable IDs in both implementations.
  Capture the browser and compiled app with the same inputs and frame timing.
  Compare measured bounds, text, roles, states, colours, shadows and pixels.
  Use an opt-in native dump of actual layout and state. A dump alone cannot
  prove the final composited image. Never substitute the mock for native output.
- Fail on missing controls or unexpected differences. Save the diff and report
  any unresolved mismatch. Do not relax thresholds, silently update a golden
  image or claim parity from a visual estimate. Keep private data out of dumps.

### Shared HTML mock kit

- `docs/mocks/kit/` is the shared HTML/CSS/JS mock kit for meniscus and R-suite
  consumer apps.
- `docs/mocks/kit/tokens.css` is generated from `core/src/theme/` and verified
  by a `meniscus-core` unit test.
- `docs/mocks/kit/` implements the adopted matte sea-glass and optical clear
  pebble recipes from `docs/design-guide.md` and `docs/mocks/tactile-pebble.html`.
  Do not reintroduce the legacy glossy/candy highlights from
  `docs/mocks/gallery.html`.
- When editing shared meniscus tokens or controls, update the kit and regenerate
  `docs/mocks/kit/tokens.css`.
- Consumer apps should reuse `docs/mocks/kit/` (referencing the source meniscus
  revision) instead of rebuilding control styles from scratch.

### Shared behavior

- Inherit the user's interface (system UI or sans), serif, monospace and emoji
  families. The shell owns suite preferences. Keep app-specific font settings
  scoped to content where users need them, such as documents or code. Record
  resolved fonts in visual checks.
- Use the shared design language and HIG. Check which rules are adopted.
  Reuse a shared control before adding another. Keep a visual constant in its
  owning token or component definition. Keep domain logic in the application.
- Separate focus, selection, activation, pending, disabled and failure states.
  Give interactive elements accessible names, roles and values. Test keyboard
  and pointer activation, dismissal, focus restoration and repeated input.
- Preserve layout and hit targets through animation. Keep pressure local to
  the active child. Respect reduced motion, high contrast and reduced transparency.
  Check body text at 4.5:1 and meaningful marks at 3:1 over supported backdrops.
- Show actionable errors and keep technical details in diagnostics. Do not log
  secrets, clipboard data, terminal contents or user documents.
- Smooth scrolling is required on every scrollable surface: pages, lists, tab
  strips, editors and custom viewports. Ease discrete wheel notches and key
  paging through the shared motion duration and ease-out curve; precise
  trackpad and touch input follows the device directly. Under
  `reduced_motion`, snap immediately. Never jump the viewport on a wheel notch.
- Keep continuous animations and live meters resource-smart: gate repeating
  motion on active state, prefer finite animations on always-visible surfaces,
  rate-limit and deadband noisy sensors, and isolate necessary continuous motion
  to a small damaged region or subsurface layer. See `docs/design-guide.md`
  ("Continuous animations and live meters").
- Match tab stone-gradient painting to the content type: paint-on-stone content
  uses one unified ear-plus-sheet gradient; opaque or embedded content fits
  inside `TabStyle::panel_radius` with clipping, and may blend the ear's bottom
  edge into the content's top surface color. See `docs/design-guide.md`
  ("Tab content and stone gradient").

## Implementation (Rust and Nix)

- Follow `rust10x` style for new and rewritten Rust code: small modules with
  explicit ownership, narrow public APIs, typed errors, and focused tests.
  Before writing error types, module layout, tests, or constructors, consult
  the matching guide in `https://github.com/rust10x/rust10x/tree/main/pack/guide/base`:
  `best-practices-error.md`, `best-practices-code-structure.md`,
  `best-practices-test.md`, and `best-practices-general.md`. Match surrounding
  style when editing legacy code lightly so restyles stay in separate commits.
- Depart from `rust10x` in one place: an error's `Display` prints its readable
  message instead of `{self:?}`, because UI surfaces show error text to users.
- Build zero-argument values through `Default` (derived when right). Keep
  `new(...)` for constructors with arguments, `from_...(...)` for conversions,
  `with_...(self, ...) -> Self` for consuming builders, and `set_...(&mut self, ...)`
  for setters. Take `impl Into<...>` when callers pass more than one string or
  path type.
- Implement `Default`, `From`, `FromStr`, and other standard traits in their
  own `impl` blocks, not as inherent methods reusing the trait's method name.
- Import macros with `use` and call them unqualified. Put a blank line before
  a field or variant that carries a comment or attribute, unless it comes first.
- Delete dead code or gate test-only helpers behind `#[cfg(test)]`. Prefer
  `forbid(dead_code)` and `forbid(unused_imports)`. Keep items in `main.rs`
  private so dead code is not hidden at the crate root.
- Keep `main.rs` and every `mod.rs` to module wiring (`mod` / `use` declarations
  and `fn main`). Place implementations in sibling files and make modules with
  children a directory with `mod.rs` (never `x.rs` beside `x/`).
- Suppress lints only with `#[expect(lint, reason = "...")]` on the narrowest
  item. Do not add file-level `#![allow]` or `#![expect]`.
- Return typed `crate::Result<T>` / `crate::Error` (or a `Clone`/`PartialEq`
  `Failure` wrapper for channels and state). Never use `Result<_, String>` or
  carry errors as bare `String` fields. Keep `Display` readable for UI surfaces.
- Avoid `unwrap()` and `expect()`, including in tests. Use `?`, `let ... else`,
  or `unwrap_or_else`. Recover poisoned `Mutex` guards with
  `.lock().unwrap_or_else(PoisonError::into_inner)`.
- Enable and honor strict clippy hygiene where tooling allows:
  `uninlined_format_args`, `ref_patterns`, `collapsible_if`, `derivable_impls`,
  `wrong_self_convention`, and `manual_pattern_char_comparison`.
- Report runtime diagnostics with `log::error!`, `warn!`, `info!`, or `debug!`.
  Reserve stdout/stderr printing for CLI output and test-mode results.
- The app must not lag. Be featureful and fast: do not trade responsiveness
  for features, and do not stall input, layout, or paint.
- Async by default where safe: if file, process, D-Bus, socket, font, image,
  locale, or compositor work can run asynchronously without hurting
  correctness, run it asynchronously off the UI thread. Bound queues and
  retries. Handle cancellation, stale replies, lost services, and shutdown.
  Start threads with `std::thread::Builder::new().name(...)` and propagate
  `io::Error` instead of panicking with `std::thread::spawn`.
- Notify the view (`cx.notify()`) after state changes. Do not repaint at idle.
- Separate saved values from effective settings. Respect read-only policy.
  Never edit generated files in place. Validate before replacing live state.
  Test startup without a provider, reconnect, invalid input, and recovery.
- Use direnv for Cargo work in this repository and every downstream R-suite
  project. Keep a root `.envrc` with `use flake` and ignore `.direnv/`; run
  `direnv allow` once after changing `.envrc`, then run Cargo commands directly
  in the loaded shell so they reuse the project's Cargo environment and keep
  incremental builds. Use `direnv exec . cargo check` / `direnv exec . cargo test`
  for edit-test loops (the dev shell configures `sccache` and `mold`), and save
  `nix build` for final packaging verification. Reserve `nix develop --command ...`
  for CI and one-off fresh environments.
- Keep Nix builds reproducible: pin dependencies, review lockfile changes,
  avoid absolute checkout paths, read package versions from `Cargo.toml` in
  `flake.nix`, and use the project development shell with `--locked`. Do not
  activate a host configuration or change system services during verification.
- Expose `overlays.default = final: _prev: { <name> = import ./default.nix { pkgs = final; }; };`
  (or equivalent `callPackage`) in R-suite flakes so NixOS configs can consume
  `pkgs.<name>` via `nixpkgs.overlays` without threading flake inputs through
  `specialArgs`. Keep `packages.<system>.default` aligned with the same
  package expression. Where a repository ships `nixosModules.default`, default
  its `package` option to that same definition against `pkgs` so it works with
  and without the overlay.

## GPUI fork

Meniscus and R-suite apps consume the `retblast/gpui` fork. Its `main` branch
mirrors upstream `zed-industries/gpui`; fork-specific work lives on the
`meniscus` branch, which is rebased onto upstream `main`. Pin consumers to a
commit from `meniscus` and keep the same revision across workspace crates.
R-suite repositories inherit this guide from `../meniscus/AGENTS.md`.

## Consumer setup

- Resolve `retblast/meniscus` directly from `main` (and read its matching
  `gpui` revision from `meniscus/Cargo.lock`). Do not copy pins from a sibling
  app such as `rterm` or `rshell`, which may lag behind `main`.
- Reuse `meniscus_ui::tab::tab_folder_styled` with `TabStyle::from_tokens` for
  River Slate tabs and paper sheets instead of drawing custom containers.
- Check an app's own docs and `flake.nix` for stale toolkit references (for
  example, outdated GTK4 notes) before selecting a UI stack.
- When a consumer-facing change lands on `main` (public API, tokens, shared
  contracts, or visible control behavior — not internal refactors or docs-only
  edits), sync the single rolling `Sync meniscus pin` issue in each affected
  repo by triggering `.github/workflows/notify-consumers.yml` (which discovers
  repos tagged with the `meniscus-consumer` topic where the consumer-sync
  GitHub App is installed, across accounts)
  or running `scripts/notify-consumers` locally against `agents/consumers.txt`.
  Update the existing open issue instead of opening duplicates.

## Versions and releases

- Follow Semantic Versioning 2.0.0 (`https://semver.org`). Each change landing
  on `main` gets one version increment per pull request (not per commit).
  While on `0.y.z`, breaking public API changes bump minor; additive features
  bump minor; fixes, refinements, internals, and docs bump patch.
- Change the version only in `[package]` of `Cargo.toml`, run
  `cargo update -p <crate> --offline` so `--locked` stays valid, and let
  `flake.nix` read it from `Cargo.toml`.
- Verify every release version is strictly higher than existing tags and `main`
  before tagging `vX.Y.Z` and publishing a GitHub Release.

## Verification and handoff

- Run a focused regression first, then formatting, strict lint, locked tests,
  and the project build. Check exit status and nonzero test counts. A skipped
  test or an empty filter provides no evidence.
- Prefer descriptive test names (`test_<module_path>_<function>_<variant>`)
  returning `Result<()>` where practical.
- Isolate displays, session buses, sockets, home and configuration by unsetting
  `WAYLAND_DISPLAY`, `WAYLAND_SOCKET`, `DISPLAY`, `HYPRLAND_INSTANCE_SIGNATURE`,
  and `DBUS_SESSION_BUS_ADDRESS`. Use a disposable compositor for native input
  and screenshots. Never drive a live desktop. Browser mocks are references.
  Verify the native result separately across narrow/wide layouts and integer
  and fractional scale factors.
- Review the actual staged diff for unrelated edits, credentials, personal data,
  and scratch files. Keep each commit independently buildable and focused.
  Follow the project's release policy. Push or publish only on explicit request.
- Update the plan after each verified milestone. Record evidence, gaps, and next
  steps. On handoff include branch, HEAD, changed paths, and active jobs.
  Distinguish local, pushed, released, and running versions.

## Project — Meniscus

> **Consumer apps:** Before writing GPUI UI code in any R-suite app, load
> [agents/consumer-ui.md](agents/consumer-ui.md) for copy-pasteable signatures,
> banned raw-`div()` shortcuts, and field-name traps. Keep `agents/consumer-ui.md`
> updated in the same PR whenever a consumer-facing primitive, signature, token
> field, `IconName` variant, or HTML mock kit class changes.

### Meniscus component contracts

Read these before changing controls or porting a consumer. Each contract exists
because a workaround previously lived in `rshell` or `rterm`.

- **Unified material invariant (`panel == pebble == well`):** Unless
  explicitly stated otherwise, Meniscus stacks pebbles on pebbles. Translucent
  panels (bar, popovers, toasts), pebbles (all buttons) and raised wells
  (`level::Well`) share the exact same translucent sea-glass texture, optical
  clarity and soft edge absorption from `SeaGlassMaterial` through
  `materials::paint_sea_glass_texture`, `sea_glass_surface_layer` and
  `pebble::face_layer`. Do not reintroduce separate recessed well pockets or
  glass materials.
- **Three primitives (Pebble / Widget / Well):**
  - **Pebble** is the only button style. Use `Shape::Circle` (1:1) for
    single-element actions (workspace numbers, play/pause, tray icons),
    `Shape::Capsule` for single-line text, and `Shape::Rounded`
    (`radii.button`) for multi-line tiles; `Style::circle()` and
    `Style::rounded()` are the ergonomic constructors. `Shape::Circle` enforces
    a fixed 1:1 target square and does not grow into an oval; `button::icon_button`
    uses Circle (use `button::button` / `Shape::Capsule` for multi-element
    content such as an icon plus counter so nothing clips). Ordinary idle
    Pebbles stay transparent/backgroundless; important buttons that should draw
    attention (Widget circular actions, workspace numbers, calendar today) opt
    into the resting sea-glass background and texture with `Style::raised(tokens)`.
    In solid/opaque fallbacks, tint hover, press and selection toward
    `tokens.accent` while leaving idle backgroundless Pebbles transparent. Keep
    one face, pointer light, focus ring and tilt pipeline across shapes; do not
    add a separate Utility, Droplet or Row face.
  - **Widget** is the flush status pill for live ambient readouts on a panel
    or bar (MPRIS, System Sensors). Use `widget::status` / `widget::Widget` /
    `widget::pill`: a flat, slightly darker tinted stadium pill with no carved
    inset border or shadow line, seating a circular Pebble on the left and
    quiet tabular metadata on the right, with an optional inline action.
  - **Well** is built with `level::Well::new(id)` and `.build(tokens)`, a
    raised Rounded-Rect Pebble container pairing a quiet `level::header`
    (icon, title, tabular value, chevron) with a fluid slider below.
    Interactive Wells (`on_click` set and not disabled) use `pebble::attach_face`
    so the outer hit target stays fixed while the face and children tilt; they
    expose `Role::Button` and a focus stop. Passive or disabled Wells expose no
    button role/focus stop and keep `block_panel_press`. Never stack another
    long Pebble button inside a Well. The slider stops mouse-down and click
    propagation so dragging never opens the detail view. Only the Well fluid
    slider keeps gentle liquid bounce; switches and read-only indicators use
    critically damped zero-bounce motion, and hard materials do not bounce.
- **Row press physics and accessibility:** `row::Row` uses the shared Pebble
  face and tilt pipeline with rounded-rectangle geometry (`radii.chip` selected,
  `radii.button` otherwise), replacing `controls::ghost_face_projective` and
  `controls::sea_glass_row_layer`. Only an interactive row with `on_click`
  installs pressure tracking. Passive rows (selected radios, selected list
  entries, unavailable rows without a click) must not animate as pressed.
  Disabled rows keep `block_panel_press` so they consume presses without
  depressing the panel. Keep focus ring, selection stone, layout and hit area.
  `Row::selected(bool)` sets default `aria_selected`; explicit
  `aria_selected`/`aria_toggled` overrides win in any builder order.
  `full_width(false)` and `stacked(true)` support fit-content stacked shortcut
  tiles; full-width single-line remains default.
- **Toast host rendering:** `toast::ToastRenderer` renders `ToastFrame { data,
  pose }` with `ToastLayout`, `ToastPresenter`, `ToastPresence` and
  `ToastMotion` on a host-owned surface. Meniscus never opens windows or layer
  surfaces. Preserve static `toast_card` for simple consumers and gallery use.
- **Projective control:** `materials::projective_control` returns a builder for
  the shared Pebble face with rounded bar/utility geometry (`radii.chip` on bar
  or selected controls, `radii.button` otherwise) and does not add press
  physics. Finish it with `materials::finish_projective_control`, or use
  `materials::projective_control_pressed` for a complete pressed control.
  Never ship a raw `projective_control` without a finalizer. Both finish paths
  use `pebble::attach_face` so the outer hit target stays fixed while the face,
  pressure layer and content tilt like `pebble::button`. `toggle::row` uses the
  same `pebble::attach_face` pipeline directly. Selected controls use the
  Pebble selected stone with an accent border only under high contrast;
  disabled controls are not focusable or tabbable and must not draw a flat
  background. Keep subtle hover and press feedback on selected controls.
- **Momentary vs toggle buttons:** `button::button`, `button::icon_button`,
  `button::styled`, `button::droplet` and `button::droplet_with_icon` take
  `selected: Option<bool>` and `enabled: bool`. `button::button`,
  `button::styled`, `button::droplet` and `button::droplet_with_icon` forward
  them to `pebble::button_with_style`; `button::icon_button` uses
  `Style::circle()` (1:1 circle) and `pebble::control_with_face`. Use `None`
  for momentary actions; `Some(bool)` is only for a real toggle. Toast close is
  momentary.
- **Panel emerge animation:** `PanelRenderer` and the frost panel builders must
  not hard-swap at `progress == 1.0`. Cross-dissolve the emerging blob into
  the final depth, shadows, rim and content; warm refraction for the final card
  shape during the emerge; scale `surface_rim` alpha with the transition
  opacity; keep the shortened popover open/close timing and reduced
  `page_fade_end`/`page_blob_opacity` tokens.
- **Tab ownership:** `tab::TabStyle` owns selected/inactive faces and ink,
  edges, shadow, radii, padding, close content and metrics. Express dark
  terminal `#242424` surfaces with `TabStyle`, never by cloning tokens or
  hiding the paper face. `tab::grouped_tabs` owns fixed-width grouped pane
  tabs, responsive overflow, drag reorder, Alt-hover reveal and title
  scrolling; applications supply generic labels/icons/callbacks. Legacy
  `tab_item`/`tab_panel` are deprecated.
- **Tab content rounding and fit:** Content placed inside a tab panel (such as
  terminal grids, web views, editors, or embedded surfaces) must fit inside the
  tab content area with rounded corners matching `TabStyle::panel_radius` (or
  the container's resolved inner radius) and overflow clipping enabled so sharp
  corners never poke past the folder sheet. When an embedded native/offscreen
  surface cannot be clipped by GPUI directly, apply matching rounded clipping
  at the surface or compositor layer and report any framework limitation
  upstream.
- **Blur capability and opaque fallback:** Report
  `tokens.set_compositor_blur(BlurCapability::Supported)` only after confirming
  the compositor blurs the window. Unknown, unsupported,
  `reduced_transparency`, `high_contrast`, `power_saver` and
  `Preferences::force_opaque` resolve materials, panels, pebbles, rows, tabs,
  OSD/tooltip/toast and `glass_window_background` to solid/opaque fallbacks.
  `force_opaque` is the host override when blur is advertised but renders
  badly.
- **Automatic compositor regions:** Components record semantic tag, bounds and
  radius during paint; Meniscus collects one ordered deduplicated list per
  window/frame with `on_next_frame`, and `compositor::configure_window` owns
  background appearance and overlay-split fallback. Hosts still own windows,
  layer surfaces, output routing and lifecycle. Do not make consumers
  hand-compute bounds for buttons, rows, panels, tabs, widgets, wells or
  chrome. Low-level `apply_regions`/`overlay_layer` stay for advanced hosts.
- **Optical stacking contract (`meniscus_material_manager_v1`):** Meniscus
  records panels, pebbles and raised wells bottom-to-top in paint order.
  Overlapping translucent sea-glass regions are intentional: rcomp must
  compound blur and absorption bottom-to-top across overlapping
  `meniscus_material_manager_v1` regions so stacked glass looks optically
  thicker rather than see-through glass-on-glass. Clients draw one tint per
  layer and never pre-multiply the stack.


Read [PLAN.md](PLAN.md) first. Keep the current milestone inside this repository.

| Task | Entry point | Evidence |
| --- | --- | --- |
| Tokens and contrast | `core/src/theme/` | Numeric tests and manifest validation |
| Policy | `module.nix`, `core/src/policy.rs` | Generated policy and Rust tests |
| GPUI | `ui/src/theme/` | State tests and native gallery captures |
| Gallery | `gallery/src/`, `docs/mocks/gallery.html` | `scripts/smoke-gallery` and `scripts/compare-gallery` |
| Dependencies | `Cargo.toml`, `flake.nix` | Matching GPUI patches and Nix source hash |

Run these checks from the root. The default Cargo member is the gallery. The Nix core check
covers only the display-independent library. Use workspace flags for UI changes.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
    cargo test --workspace --locked
nix flake check --no-update-lock-file
git diff --cached --check
```

Keep the framework usable without a running shell. Verify downstream Cargo
patches in an isolated consumer before claiming compatibility. Do not release
from a library-only check.

### Performance reference

Keep [sekka](https://github.com/bitemyapp/sekka) (and its Rust compositor/toolkit
stack, Aizome and Sukumo) in mind for rendering and system performance ideas:

- The app must not lag: stay featureful and fast, and keep frame time inside
  tight budgets (Aizome aims for 4 ms per frame).
- Run work asynchronously off the UI thread whenever it is safe to do so. Keep
  UI callbacks non-blocking and coalesce or cancel stale background results.
- Prefer opaque surfaces where possible to reduce overdraw and blur cost.
- Use damage-only redraws: do not repaint at idle, and cache resolved token
  snapshots across renders instead of recomputing them every frame.
- Snap geometry cleanly to the device grid and avoid avoidable allocations in
  hot render paths.
