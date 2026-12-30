# Empirical Research Pre-Flight

Run this workflow **before** implementing any non-trivial feature ask, refactor, or bug fix in `meniscus`, `rcomp`, or any downstream consumer repo. Never guess GPUI APIs, Wayland protocols, GPU behavior, or test coverage.

## Step 1: Restate, Locate Ownership & Map

1. Restate the ask in 1–2 plain sentences, plus the user-visible outcome.
2. Check git state: `git rev-parse --show-toplevel`, `git status --short --branch`, `git rev-parse HEAD`, `git worktree list`.
3. Assign repo ownership first:
   - Tokens, materials (`SeaGlassMaterial`, `RiverSlate`), controls, icons, motion, HTML mock kit -> **`retblast/meniscus`**.
   - Compositor rendering, protocols, buffer lifetimes, output scaling -> **`retblast/rcomp`**.
   - App/shell policy, layer hosts, services, user config overrides -> **the owning consumer repo** (for example `rshell`, `rterm`).
4. Map which principles in [design-principles.md](design-principles.md) and which subsystem checks in [project-goals.md](project-goals.md) apply.

## Step 2: Read Real Source & Research Constraints (Local + Online)

Inspect actual files and line ranges—never rely on prior-session memory:

- **Shared layers first:** Read `retblast/meniscus` `AGENTS.md` and the relevant notes (`consumer-ui.md`, `meniscus-internals.md`, `compositor-contract.md`) from `main`.
- **API signatures & pins:** Check `Cargo.toml`, `Cargo.lock`, and `meniscus/Cargo.lock` (do not copy pins from lagging sibling apps).
- **Compositor / Wayland limits:** Verify protocol capabilities before depending on them (for example `zwlr_layer_shell_v1`, `ext-data-control-v1`, `meniscus_material_manager_v1`, `ext_background_effect_manager_v1`). Check the repo's compositor adapter and `rcomp/PLAN.md`.
- **Target GPU & driver capabilities (online + local):** Research the specific GPU in full depth—both **online** (Khronos Vulkan specs, Mesa ANV source/MRs, Intel PRMs and Xe-LP optimization guides, Linux `i915`/`xe`/DRM docs, Wayland protocol specs, upstream `wgpu`/Smithay issues) and **locally** (`vulkaninfo`, DRM/KMS planes and modifiers, local hardware notes such as `xelp-lab`). Always verify external claims against installed hardware/drivers and cite source links.
- **Enforcement & rules:** Check `clippy.toml`, local `agents/rules.md`, and `scripts/check` (no `unwrap`/`expect`, no `Result<_, String>`, no disallowed env reads, no new `legacy:` expects).
- **Nearest test or smoke recipe:** Locate the existing unit/scenario test, headless WGPU test, isolated nested-compositor harness, or `rcomp` smoke test before writing a new one.

## Step 3: Run the Smallest Empirical Check

Run the cheapest check that proves or falsifies your key assumption before proposing a large edit:

- **Compile/signature check:** `direnv exec . cargo check --locked --offline` (or `nix develop -c cargo check`).
- **Targeted test:** Run the narrowest test filter with display/bus env vars unset (`WAYLAND_DISPLAY`, `WAYLAND_SOCKET`, `DISPLAY`, `HYPRLAND_INSTANCE_SIGNATURE`, `DBUS_SESSION_BUS_ADDRESS`). Confirm `> 0` tests actually ran.
- **Consumer UI drift check:** `../meniscus/scripts/check-consumer-ui --repo .` when touching UI chrome.
- **GPU check (rendering/clipping/scale):** Run the repo's headless WGPU test suite where present.
- **Isolated live check:** Use a disposable nested Wayland display or the repo's verification harness—never the owner's active seat/session.
- **Perf check (pacing/drag/copies):** Run the repo's profiler (with `WAYLAND_DEBUG=client` off during CPU runs) or `rcomp` frame-timing measurements.

If a required tool, protocol, or fixture is missing, record the exact gap. Never fabricate a pass.

## Step 4: Output a Concise Verdict

```markdown
### Pre-Flight Verdict: <Proceed | Proceed with constraints | Push back>

- **Ask:** <1-sentence restatement>
- **Repo owner:** <meniscus | rcomp | consumer repo>
- **Principles / Goals touched:** <IDs from design-principles.md and project-goals.md>
- **Evidence (paths + sources + checks):**
  - `<path>:<lines>` or `<url>` — <what was confirmed>
  - `<command>` — <exit code, test count, or metric>
- **Constraints / Tradeoffs:** <required boundaries, e.g. land in meniscus first, worker thread only, optimize rather than cut visuals>
- **Open gaps:** <what still needs nested-compositor harness, rcomp smoke, Intel GPU run, or owner decision>
```

### Verdict Criteria

- **Proceed:** Fits all principles, targets the right owner repo, uses verified APIs, smallest check passes, scorecard delta is `0` or `+1`.
- **Proceed with constraints:** Feasible with explicit guards (for example: upstream in `meniscus` first, keep blocking I/O on a worker thread, preserve `SeaGlassMaterial` visuals by optimizing, or run the isolated harness / `rcomp` smoke).
- **Push back:** Violates a binding rule or central-repo boundary (for example: blocking call on GPUI thread, `legacy_limit` bump, app policy inside `rcomp`, duplicated `meniscus-ui` widgets, or cutting UX/visuals as a shortcut). Cite exact evidence and offer the smallest compliant path.
