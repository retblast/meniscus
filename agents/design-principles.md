# R-Suite Design Principles

Durable architectural and UI/UX invariants for judgment calls across R-suite work. The two central repos are `retblast/meniscus` (tokens, materials, controls, motion) and `retblast/rcomp` (Vulkan-only Wayland compositor). Downstream consumer repos (for example `rshell`, `rterm`) inherit from them.

Pair with [AGENTS.md](../AGENTS.md) for Rust/Nix/error/blocking enforcement and [compositor-contract.md](compositor-contract.md) for renderer/compositor invariants.

## 1. Stack Discipline: Rust + GPUI + Vulkan + Minimal Dependencies

- **Statement:** Build on Rust, `retblast/gpui` (`meniscus` branch), `retblast/wgpu` (`meniscus` branch), `retblast/meniscus` (`main`), and Vulkan-only Wayland (`rcomp` or compatible compositors). Pin crates exactly (`=x.y.z`) where required. Zero AI boilerplate, zero blind `npx`, and zero unverified third-party scripts.
- **Why it matters:** Extra dependencies bloat `Cargo.lock` and Nix `cargoLock.outputHashes`, slow builds, and widen the failure surface across the whole suite.
- **What violates it:** Adding a crate for logic a few lines of `std` or an existing dependency handles; copying pins from a lagging sibling repo instead of `meniscus/Cargo.lock`; reimplementing `meniscus-ui` controls locally; adding non-Vulkan fallbacks in `rcomp`.
- **Tie-breaker:** Reuse `meniscus-core`, `meniscus-ui`, `meniscus-client`, or existing service adapters before adding a new crate or local widget.

## 2. Material Hierarchy: SeaGlassMaterial Leading, Never Sacrifice Looks

- **Statement:** **`SeaGlassMaterial`** is the leading element type for translucent optical surfaces (matte sea-glass texture, subtle rim highlights, soft edge absorption). `RiverSlate` is its opaque mineral companion for solid surfaces and required fallbacks. Keep body text at >= 4.5:1 contrast. Optimize the renderer and compositor instead of stripping visual quality or UI/UX.
- **Why it matters:** The suite's identity comes from cohesive optical clarity and tactile depth. We can hit performance targets through better rendering (target reuse, culling, single-pass transforms, minimal copies) and by exploiting the target GPU's real hardware/driver capabilities without downgrading surfaces into flat opaque boxes.
- **What violates it:** Glossy/candy highlights; hard-coded RGBA fills instead of `Tokens`; cutting intended sea-glass/motion effects as a shortcut instead of optimizing them; reading weaker ink roles directly instead of contrast-checked helpers; skipping the consumer's backdrop-aware token helper.
- **Tie-breaker:** Keep both looks and speed—optimize rendering/compositing first while holding >= 4.5:1 readability. Fall back to solid `RiverSlate` only when accessibility (`high_contrast` / solid fallbacks) demands it or the compositor lacks blur capability (`!BlurCapability::Supported`).
- **Decision rule:** When implementing a surface and the user does not specify `SeaGlassMaterial` vs. `RiverSlate`, ask before implementing instead of guessing.

## 3. Central Ownership: Meniscus for Tokens, rcomp for Compositor Policy

- **Statement:** `retblast/meniscus` owns palette, tokens, materials, controls, icons, motion, and shared agent notes. `retblast/rcomp` owns compositor rendering, protocols, and buffer lifetimes. Consumer repos keep only app logic, user config overrides (for example `tokens.toml`), and thin compositor adapters.
- **Why it matters:** Cross-app palette sync (`agents/consumers.txt`) breaks the moment a consumer forks colors, radii, or control recipes. Compositor hacks in apps break portability across `rcomp` and other Wayland compositors.
- **What violates it:** Editing tokens/controls in a consumer instead of `retblast/meniscus`; putting app/shell policy inside `rcomp`; hard-coding compositor-specific IPC inside UI views; copying shared `agents/*.md` notes into consumer repos.
- **Tie-breaker:** Land token/control changes in `retblast/meniscus` first (running `scripts/notify-consumers`), and compositor contract changes in `retblast/rcomp` ([compositor-contract.md](compositor-contract.md)), then bump consumer pins.

## 4. Non-Blocking UI Thread & Hardware-Aware Performance

- **Statement:** Never block the GPUI thread (see [AGENTS.md](../AGENTS.md#rust-and-nix)). Put I/O on named worker threads behind GPUI models, never add `legacy:` expects or raise a `legacy_limit`, and research the target GPU's real hardware/driver capabilities before optimizing.
- **Why it matters:** One main-thread stall drops frames across every surface and ruins input/drag fluidity on integrated Intel GPUs.
- **What violates it:** Blocking `std::fs`, D-Bus, `wayland_client` round trips, or `block_on` in handlers/render; bare `std::thread::spawn`; reading `WAYLAND_DISPLAY` directly instead of the repo's resolved display socket; layer-surface-hostile dialog calls (such as `prompt_for_paths` on Hyprland).
- **Tie-breaker:** Preserve responsiveness and frame pacing by offloading work and optimizing pipelines—never by disabling visual features.

## 5. Honest, Confirmed State & Fail-Closed Boundaries

- **Statement:** Views reflect confirmed compositor/service state, never optimistic guesses. Follow the typed-error, zero-`unwrap`/`expect`, and wiring-only `main.rs`/`mod.rs` rules in [AGENTS.md](../AGENTS.md#rust-and-nix).
- **Why it matters:** Optimistic state lies about focus, windows, actions, and captures. Fail-closed display-loss and capture-identity checks prevent stale pixels and silent corruption.
- **What violates it:** Advancing selection before compositor confirmation; adding duplicate reconnect/exit paths; showing raw error strings in user-facing toast/OSD feedback; omitting `cx.notify()` after entity state changes.
- **Tie-breaker:** Fail closed and surface an honest unavailable/error state rather than showing unverified UI.

## 6. Layer-Surface Geometry & Compositor Contract

- **Statement:** Honor [compositor-contract.md](compositor-contract.md) at the `gpui`/`wgpu`/`rcomp` boundary. Route frost/glass panels through the shared panel presenter (clear blur on retract). Respect `reduced_motion`, `high_contrast`, and AccessKit semantics.
- **Why it matters:** Misaligned input/blur regions trap clicks or leave ghost blur frames; contract violations cause flicker, clipped overlays, or focus desync.
- **What violates it:** Custom frost/glass fills bypassing the shared presenter; active blur during retract; skipping reduced-motion or AccessKit checks.
- **Tie-breaker:** Contract invariants and artifact-free open/hover/press/close behavior beat per-surface shortcuts.
