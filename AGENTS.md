# R-suite engineering guide

Common rules for R-suite projects and all coding tools/models. Sibling repos inherit this guide from `main`; keep only local entry points, architecture rules, and overrides in their own `AGENTS.md` and `agents/`. Keep personal settings, provider details, and machine paths out of the repo.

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

## Hard rules

### Evidence and upstream reporting

- Read nearest instructions and plan before editing.
- Run `git rev-parse --show-toplevel`, `git status --short --branch`, `git rev-parse HEAD`, and `git worktree list`.
- Preserve concurrent work. Change only requested repos. Keep reference apps read-only unless in scope.
- Trace one input source -> state -> visible result. Locate the nearest test before editing.
- Inspect missing APIs instead of inventing them.
- Report limitations upstream (missing API, control, icon, or defect) in the owning repo with revision, minimal repro, observed vs expected, and workaround. Never silently work around them.
- Keep a running list while implementing of taste and design decisions not specified in the prompt. Output the list at the end of the response, with the other options considered for each decision.

### Two-pillar org & sole-writer Merge Queue

- Organize work under two pillars in `agents/`: [`role-researcher.md`](agents/role-researcher.md) (strategy/priorities via [`role-backlog.md`](agents/role-backlog.md), [`role-research.md`](agents/role-research.md), [`role-formalizer.md`](agents/role-formalizer.md)) and [`role-eng-manager.md`](agents/role-eng-manager.md) (execution/audits/landings via [`role-feature-engine.md`](agents/role-feature-engine.md), [`role-performance-engine.md`](agents/role-performance-engine.md), [`role-merge-queue.md`](agents/role-merge-queue.md)). Spawn ephemeral sub-agents on demand per [`swarms.md`](agents/swarms.md).
- **Linear `main` by default (rebase + `--ff-only`, no merge commits); open PRs only when explicitly asked.** Only the Merge Queue advances `main`; build/perf lanes work strictly in isolated worktrees (see [`worktrees-and-builds.md`](agents/worktrees-and-builds.md)).
- Assign exclusive paths and roles. Agree on interfaces first. One integrator owns shared interfaces, manifests, lockfiles, and release metadata.
- Leave a handoff with worktree, branch, `HEAD`, goal, constraints, changed files, verified results, active jobs, and next step. Verify the handoff on resumption.

### HTML-first visual verification and mock kit

- For visible surfaces, build or update the local HTML mock first (source revision, fixtures, viewport, scale, fonts, states).
- Require 1:1 correspondence, stable IDs in both mock and native UI, and matching inputs and frame timing.
- Compare bounds, text, roles, states, colors, shadows, and pixels. A dump alone cannot prove the composited image.
- Fail on missing or unexpected differences. Do not relax thresholds or update goldens silently. Keep private data out of dumps.
- `docs/mocks/kit/` (`tokens.css` generated from `core/src/theme/`, verified by a `meniscus-core` test) implements matte sea-glass / optical clear pebble recipes.
- Do not reintroduce glossy or candy highlights. Regenerate `tokens.css` when editing tokens or controls. Consumers reuse the kit instead of rebuilding control styles.

### Shared behavior and UI

- Inherit UI, serif, monospace, and emoji font families from the shell; scope app fonts to content.
- Reuse shared controls before adding one. Keep visual constants in the owning token or component, and domain logic in the app.
- Separate focus, selection, activation, pending, disabled, and failure states. Provide accessible names, roles, and values.
- Test keyboard, pointer, dismissal, focus restoration, and repeated input. Preserve layout and hit targets through animation. Keep pressure local to the active child.
- Respect reduced motion, high contrast, and reduced transparency. Keep body text at 4.5:1 contrast and meaningful marks at 3:1.
- Write actionable errors and put technical detail in diagnostics. Never log secrets, clipboard data, terminal contents, or user documents.
- Ease wheel notches and key paging everywhere; keep trackpad and touch direct; snap under `reduced_motion`. Never jump on a wheel notch.
- Keep continuous animations and meters resource-smart: gate on active state, keep always-visible ones finite, rate-limit and deadband noisy sensors, and isolate motion to small damaged regions or subsurfaces (see `docs/design-guide.md`).
- Match tab stone-gradient style to content type (see `docs/design-guide.md`).

### Rust and Nix

- Follow `rust10x` (small modules, explicit ownership, narrow public APIs, typed errors, focused tests). Consult rust10x base guides before changing error types, layout, tests, or constructors. Match surrounding style in light legacy edits.
- Sole departure from `rust10x`: error `Display` prints a readable message, not `{self:?}`.
- Constructors and builders: `Default` for zero-arg values, `new` for args, `from_...` for conversions, `with_...(self) -> Self` for consuming builders, `set_...(&mut self)` for setters, and `impl Into<...>` for multiple string or path types.
- Put `Default`, `From`, `FromStr`, and other traits in their own `impl` blocks. Import macros via `use` and call them unqualified.
- Put a blank line before a commented or attributed field/variant unless it is first.
- Delete dead code or gate it with `#[cfg(test)]`. Prefer `forbid(dead_code)` and `forbid(unused_imports)`. Keep `main.rs` items private.
- Keep `main.rs` and `mod.rs` to wiring only (`mod`, `use`, `fn main`); put implementations in sibling files. Modules with children use directories with `mod.rs` (never `x.rs` beside `x/`).
- Suppress lints only with `#[expect(lint, reason = "...")]` on the narrowest item; no file-level `#![allow]` or `#![expect]`.
- Use typed `crate::Result<T>` / `crate::Error` (or `Clone` + `PartialEq` `Failure` for channels and state). Never use `Result<_, String>` or bare `String` error fields.
- Avoid `unwrap()` and `expect()`, including in tests. Use `?`, `let ... else`, or `unwrap_or_else`. Recover poisoned mutexes via `.lock().unwrap_or_else(PoisonError::into_inner)`.
- Strict clippy lints: `uninlined_format_args`, `ref_patterns`, `collapsible_if`, `derivable_impls`, `wrong_self_convention`, `manual_pattern_char_comparison`.
- Emit diagnostics via `log::error!`, `warn!`, `info!`, and `debug!`. Use stdout/stderr only for CLI or test output.
- Apps must not lag: run file, process, D-Bus, socket, font, image, locale, and compositor work async off the UI thread. Bound queues and retries. Handle cancellation, stale replies, lost services, and shutdown.
- Create named threads with `std::thread::Builder::new().name(...)` and propagate `io::Error` instead of panicking with `std::thread::spawn`.
- Call `cx.notify()` after state changes; never repaint at idle. Separate saved from effective settings, respect read-only policy, never edit generated files in place, validate before replacing live state, and test startup without provider, reconnect, invalid input, and recovery.
- Use `direnv` for Cargo loops (root `.envrc` with `use flake`, ignore `.direnv/`, run `direnv allow` once; run `direnv exec . cargo check|test`). Use `nix build` for final packaging and `nix develop --command` only for CI or one-offs.
- Keep Nix reproducible: pin deps, review lockfiles, avoid absolute checkout paths, read versions from `Cargo.toml` in `flake.nix`, and keep dev shells `--locked`. Never activate host config or change system services during verification.
- Expose `overlays.default = final: _prev: { <name> = import ./default.nix { pkgs = final; }; };` (or `callPackage`) so NixOS can use `pkgs.<name>`. Keep `packages.<system>.default` aligned and point `nixosModules.default` to the same package definition against `pkgs`.

### Modified forks: GPUI and wgpu

- `retblast/gpui`: `main` mirrors upstream (`zed-industries/gpui`); fork work lives on `meniscus` (rebased onto upstream `main`).
- `retblast/wgpu`: `main` mirrors upstream (`gfx-rs/wgpu`); fork work lives on `meniscus` (exposing wgpu-hal's DMA-BUF import through public `wgpu`).
- Pin consumers to exact `meniscus` commits and keep the same revision across workspace crates. Re-verify DMA-BUF import and repin `gpui` after any `wgpu` rebase.
- Both forks carry the shared `rsuite-agent-layers` block and follow the general rules in this guide alongside their own repo `AGENTS.md`.

### Consumer apps and pinning

- Resolve `retblast/meniscus` from `main` (and `gpui`/`wgpu` revisions from `meniscus/Cargo.lock`). Do not copy pins from sibling apps that may lag.
- Reuse `meniscus_ui::tab::tab_folder_styled` and `TabStyle::from_tokens` for River Slate tabs and paper sheets.
- Check app docs and `flake.nix` for stale toolkit references (for example GTK4) before choosing a UI stack.
- For consumer-facing changes on `main` (public API, tokens, shared contracts, or visible control behavior — not internals or docs-only), sync the single rolling `Sync meniscus pin` issue per affected repo via `.github/workflows/notify-consumers.yml` or `scripts/notify-consumers` against `agents/consumers.txt`. Update the existing open issue instead of creating duplicates.
- Read `agents/consumer-ui.md` (Golden Path Checklist first) and `agents/compositor-contract.md` before changing consumer chrome or compositor seams.

### Versions and releases

- Use SemVer 2.0.0 with **one SemVer bump commit per landed batch or `CORE_SOLO` task** on `main` (handled by the Merge Queue). On `0.y.z`: breaking -> minor, additive -> minor, fixes/refinements/internals/docs -> patch.
- Keep version only in `[package]` of `Cargo.toml`; run `cargo update -p <crate> --offline` for `--locked`; read version from `Cargo.toml` in `flake.nix`.
- Verify the version is strictly higher than existing tags and `main` before tagging `vX.Y.Z` or publishing a GitHub Release.

### Verification and handoff

- Run a focused regression first, then formatting, strict lint, locked tests, and project build. Check exit status and nonzero test counts (a skipped or empty filter proves nothing).
- Name tests `test_<module_path>_<function>_<variant>`, returning `Result<()>` where practical.
- Isolate displays, session buses, sockets, home, and config: unset `WAYLAND_DISPLAY`, `WAYLAND_SOCKET`, `DISPLAY`, `HYPRLAND_INSTANCE_SIGNATURE`, and `DBUS_SESSION_BUS_ADDRESS`.
- Use a disposable compositor for native input and screenshots; never drive the live desktop. Browser mocks are references; verify native rendering separately at narrow/wide sizes and integer/fractional scales.
- Review the actual staged diff for unrelated edits, credentials, personal data, and scratch files. Keep commits independently buildable and focused. Push or publish only on explicit request.
- Update the plan after each verified milestone (evidence, gaps, next steps). Include branch, `HEAD`, changed paths, and active jobs in handoffs. Distinguish local, pushed, released, and running versions.

## Topic notes (details live here, not in this file)

- Component contracts (Pebble/Widget/Well, Row, Toast, projective controls, buttons, panel emerge, TabStyle, tab rounding, blur/opaque fallback, compositor regions, optical stacking): [`agents/meniscus-internals.md`](agents/meniscus-internals.md) — read before changing controls or porting a consumer. Keep `agents/consumer-ui.md` updated in same PR when a consumer-facing primitive/signature/token field/`IconName`/mock-kit class changes.
- Compositor/renderer invariants (wgpu/gpui/rcomp: monotonic `Scene::revision`, no buffer offset-0 clobber across batched passes, `CompositorLayerElement` origin non-doubling, `panel_commit` `sync_focus` on `keyboard_interactivity` change, disjoint clips before alpha blending, `last_panel_bounds` pruning, automatic regions): [`agents/compositor-contract.md`](agents/compositor-contract.md).
- Consumer UI recipes, signatures, banned shortcuts, field traps: [`agents/consumer-ui.md`](agents/consumer-ui.md).
- Autonomous decisions, pre-flight research, goals, two-pillar roles, and swarms: [`agents/design-principles.md`](agents/design-principles.md), [`agents/project-goals.md`](agents/project-goals.md), [`agents/empirical-research.md`](agents/empirical-research.md), [`agents/role-researcher.md`](agents/role-researcher.md), [`agents/role-eng-manager.md`](agents/role-eng-manager.md), [`agents/role-backlog.md`](agents/role-backlog.md), [`agents/role-research.md`](agents/role-research.md), [`agents/role-formalizer.md`](agents/role-formalizer.md), [`agents/role-feature-engine.md`](agents/role-feature-engine.md), [`agents/role-performance-engine.md`](agents/role-performance-engine.md), [`agents/role-merge-queue.md`](agents/role-merge-queue.md), [`agents/swarms.md`](agents/swarms.md), [`agents/worktrees-and-builds.md`](agents/worktrees-and-builds.md). Index: [`agents/README.md`](agents/README.md).

## Meniscus entry points

Read [PLAN.md](PLAN.md) first. Keep the current milestone inside this repository.

| Task | Entry point | Evidence |
| --- | --- | --- |
| Tokens and contrast | `core/src/theme/` | Numeric tests and manifest validation |
| Policy | `module.nix`, `core/src/policy.rs` | Generated policy and Rust tests |
| GPUI | `ui/src/theme/` | State tests and native gallery captures |
| Gallery | `gallery/src/`, `docs/mocks/gallery.html` | `scripts/smoke-gallery` and `scripts/compare-gallery` |
| Dependencies | `Cargo.toml`, `flake.nix` | Matching GPUI patches and Nix source hash |

Run from root (default Cargo member is gallery; Nix core check covers only display-independent library; use workspace flags for UI changes):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
    cargo test --workspace --locked
nix flake check --no-update-lock-file
git diff --cached --check
```

Keep framework usable without a running shell. Verify downstream Cargo patches in an isolated consumer before claiming compatibility. Do not release from a library-only check.

### Performance reference

Keep [sekka](https://github.com/bitemyapp/sekka) (Rust compositor/toolkit stack Aizome and Sukumo) in mind: app must not lag; keep frame time inside tight budgets (Aizome aims 4 ms/frame); run work async off UI thread, keep callbacks non-blocking, coalesce/cancel stale results; **keep `SeaGlassMaterial` visuals, motion, and UI/UX intact**—hit the Intel Iris Xe / ADL GT2 budget (`render_pct <= 30%` busy scenes) by optimizing pipelines (damage-only redraws, target reuse, culling, cached resolved tokens, device-grid snapping, zero hot-path allocations) and researching target GPU/driver capabilities both online and locally. Fall back to solid `RiverSlate` only for `high_contrast` or missing blur capability.
