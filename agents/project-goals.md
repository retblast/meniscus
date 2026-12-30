# R-Suite Project Goals & Subsystem Scorecard

Use this note to judge whether a change moves `meniscus`, `rcomp`, or a downstream consumer (for example `rshell`, `rterm`) closer to or further from done. Back every claim with real command output.

## Overall Release Gate (Pass/Fail)

- **Central UI kit (`meniscus`):** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, isolated `cargo test --workspace --locked`, `nix flake check --no-update-lock-file`, `meniscus-core` mock-kit checks, and `scripts/check-consumer-ui --repo <consumer>`. Consumer-facing `main` changes update rolling `Sync meniscus pin` issues (`scripts/notify-consumers`).
- **Central compositor (`rcomp`):** `nix-shell --run scripts/check` passes (fmt, strict clippy, locked tests, build) plus both native smoke tests in `rcomp/PLAN.md` after input, rendering, or protocol changes.
- **Consumer repos:** The repo's own `scripts/check` passes (`cargo fmt`, strict `clippy`, isolated `cargo test` with `test_` prefix, structural lint checks, `nix flake check --no-build`), plus `nix build` when manifests, locks, or `cargoLock.outputHashes` change.
- **Live isolation:** Never test against the owner's active seat or desktop session. Use a disposable nested Wayland display or the consumer repo's isolated verification harness (for example, `verify-rshell` in `rshell`).

## Subsystem Goals

### 1. Compositor Integration (`rcomp` + consumer adapters)

- **Success:** `rcomp` remains Vulkan-only with clean buffer lifetimes, output scaling, idle wakeups, and client disconnects. Consumers fail closed without a compositor, handle duplicate events/reconnects/hotplug, exit cleanly on display loss, speak versioned IPC, and fail closed on capture without authoritative window identity.
- **Pass/Fail checks:** `rcomp` smoke tests + consumer state-sync, reconnect, decoy-socket, and isolated lost-display tests pass; zero direct `Connection::connect_to_env` calls where disallowed.

### 2. Input & Focus Components (`meniscus-ui` + consumer panels)

- **Success:** All controls are reachable via Tab/Shift+Tab, activate with Enter/Space, dismiss with Escape, return focus cleanly, scroll focus rings into view, preserve child text-input focus across re-renders, and expose AccessKit names/states.
- **Pass/Fail checks:** Consumer scenario tests pass (open, focus, act, dismiss, reopen, failure); isolated nested-session runs confirm keyboard/pointer paths with zero `ERROR` lines; Orca verification stays tracked in acceptance docs.

### 3. Theming & Cross-App Palette Sync (`meniscus-core`, `meniscus-client`, overrides)

- **Success:** One palette/token source in `retblast/meniscus` synced across `agents/consumers.txt`; `docs/mocks/kit/tokens.css` stays generated and verified; `SeaGlassMaterial` leads translucent optical surfaces with `RiverSlate` as the opaque companion; zero hard-coded colors/radii/durations in consumer UI; >= 4.5:1 contrast over dark and pale backgrounds.
- **Pass/Fail checks:** `meniscus-core` mock-kit/token tests pass; consumer theme/material/control/config tests pass; isolated captures confirm >= 4.5:1 contrast and clean fallback only for `high_contrast` or missing blur capability.

### 4. Rendering & Frame Pacing (Intel Iris Xe / ADL GT2)

- **Success:** Artifact-free hover, press, focus, open, and close on Intel Mesa Vulkan (`VK_DRIVER_FILES` -> `intel_icd.x86_64.json`) **without sacrificing sea-glass/optical visuals or UX**, actively taking advantage of the target GPU's real hardware and driver capabilities (Vulkan/ANV features, memory bandwidth, scanout/planes, caches). Zero blurred ghosts on retract. Headless WGPU tests pass for clipping, target reuse, paint order, and fractional scale. Measure buffer copies and frame timing before claiming speedups.
- **Pass/Fail checks:**
  - Headless WGPU renderer tests (for example `tests_projective_renderer -- --ignored --test-threads=1`) pass where present.
  - Profiling captures `cpu_pct`, `ui_pct`, `render_pct` (Linux DRM fdinfo), wakeup rates, and `WAYLAND_DEBUG=client` median/p95 buffer intervals (`>= 4` alternating pairs for continuous motion).
- **Intel Iris Xe / ADL GT2 budget:**
  - Worst-case busy-scene GPU usage (`render_pct` via DRM fdinfo): **`<= 30%`** (achieved by optimizing pipelines, not cutting visuals).
  - Idle `cpu_pct` / `ui_pct` and p95 buffer submission interval (ms): no hard cap yet—report measured baselines and ask if a regression appears.

### 5. Surface Motion & Window/Tab Physics (`meniscus`, `rcomp`, consumers)

- **Success:** Single-clock open/close animations, blur cleared on retract, `reduced_motion` crossfade, flicker-free edge reveals, accurate compositor-driven thumbnails, and clean `meniscus_ui::tab::tab_folder_styled` tab physics in tabbed apps.
- **Pass/Fail checks:** Consumer motion/panel/dock/tab tests pass with no clipped shadow room or stuck states; `rcomp` shows zero torn/stuck frames during resize, scale change, or output hotplug.

## Subsystem Scorecard

Score each change against the baseline (`+1` closer, `0` neutral, `-1` regression):

| Subsystem | Evidence source | Target | Delta |
| --- | --- | --- | --- |
| Release / Nix gate | `scripts/check` + `nix build` | All green; `legacy_limit` only decreases | `0` |
| Compositor (`rcomp` + adapters) | `rcomp` smoke + consumer lost-display check | Zero contract drift; clean disconnects | `0` |
| Input & focus | Scenario tests + nested harness | Zero focus drops; Orca pass | `0` |
| Theming & Meniscus sync | `meniscus-core` + `check-consumer-ui` | Single source; `SeaGlassMaterial` leading; >= 4.5:1 | `0` |
| Rendering / Intel Xe pacing | Profiler + headless WGPU tests | `render_pct <= 30%` busy scenes, visuals intact | `0` |
| Motion & physics | Motion/tab tests + `rcomp` smoke | Zero retract/blur/hover artifacts | `0` |
