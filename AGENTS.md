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

## Hard rules (summary)

- **Evidence first:** read nearest instructions and plan; run `git rev-parse --show-toplevel`, `git status --short --branch`, `git rev-parse HEAD`, `git worktree list`; preserve concurrent work; trace one input source → state → visible result; locate nearest test before editing; inspect missing APIs instead of inventing them; change only requested repos; keep reference apps read-only unless in scope. Report limitations upstream (missing API/control/icon/defect) in the owning repo with revision, minimal repro, observed vs expected, workaround — never silently work around it.
- **Parallel work:** exclusive paths/roles, agree interfaces first, one integrator owns shared interfaces/manifests/lockfiles/release metadata; leave handoff (worktree, branch, HEAD, goal, constraints, changed files, verified results, active jobs, next step); verify handoff on resumption; PR stacks: compare head vs declared base, land dependencies first, re-check base/head/CI, stop on unexpected commits/conflicts. After local checks on head, PR body: `- [x] Verified locally (<first 7 chars of head SHA>)`. Update this SHA after every follow-up push once you re-verify locally; editing the PR body re-runs the CI gate job, and a stale SHA runs full CI with a warning annotation.
- **HTML first for visible surfaces:** build/update local HTML mock first (source revision, fixtures, viewport, scale, fonts, states); require 1:1 correspondence, stable IDs in both, same inputs/frame timing, compare bounds/text/roles/states/colours/shadows/pixels; dump alone cannot prove composited image; fail on missing/unexpected differences, do not relax thresholds or update goldens silently; keep private data out of dumps.
- **Mock kit:** `docs/mocks/kit/` (tokens.css generated from `core/src/theme/`, verified by `meniscus-core` test) implements matte sea-glass / optical clear pebble recipes; do not reintroduce glossy/candy highlights; regenerate tokens.css when editing tokens/controls; consumers reuse the kit, do not rebuild control styles.
- **Shared behavior:** inherit user interface/serif/monospace/emoji families (shell owns suite prefs; app fonts scoped to content); reuse shared controls before adding one; keep visual constants in owning token/component, domain logic in app; separate focus/selection/activation/pending/disabled/failure; accessible names/roles/values; test keyboard, pointer, dismissal, focus restoration, repeated input; preserve layout/hit targets through animation; pressure local to active child; respect reduced motion/high contrast/reduced transparency; body text 4.5:1, meaningful marks 3:1; actionable errors, technical detail in diagnostics; never log secrets/clipboard/terminal contents/user documents; smooth scrolling everywhere (ease wheel notches/key paging, trackpad/touch direct, snap under `reduced_motion`, never jump on a wheel notch); continuous animation/meters resource-smart (gate on active, finite where always-visible, rate-limit/deadband noisy sensors, isolate continuous motion to small damaged region/subsurface — see `docs/design-guide.md`); tab stone-gradient matches content type (see `docs/design-guide.md`).
- **Rust/Nix:** follow `rust10x` (small modules, explicit ownership, narrow public APIs, typed errors, focused tests; consult rust10x base guides before error types/layout/tests/constructors; match surrounding style in light legacy edits). Sole departure: error `Display` prints readable message, not `{self:?}`. `Default` for zero-arg values; `new` for args, `from_...` conversions, `with_...(self) -> Self` consuming builders, `set_...(&mut self)` setters; `impl Into<...>` for multiple string/path types. `Default`/`From`/`FromStr`/traits in own `impl` blocks. Macros via `use`, unqualified. Blank line before commented/attributed field/variant (unless first). Delete dead code or gate `#[cfg(test)]`; prefer `forbid(dead_code)`/`forbid(unused_imports)`; keep `main.rs` items private. `main.rs`/`mod.rs` only wiring (`mod`/`use`/`fn main`); implementations in sibling files; modules with children are directories with `mod.rs` (never `x.rs` beside `x/`). Suppress lints only with `#[expect(lint, reason = "...")]` narrowest item; no file-level `#![allow]`/`#![expect]`. Typed `crate::Result<T>`/`crate::Error` (or `Clone`/`PartialEq` `Failure` for channels/state); never `Result<_, String>` or bare `String` error fields. Avoid `unwrap()`/`expect()` including tests; use `?`, `let ... else`, `unwrap_or_else`; recover poisoned mutex via `.lock().unwrap_or_else(PoisonError::into_inner)`. Strict clippy: `uninlined_format_args`, `ref_patterns`, `collapsible_if`, `derivable_impls`, `wrong_self_convention`, `manual_pattern_char_comparison`. Diagnostics via `log::error!`/`warn!`/`info!`/`debug!`; stdout/stderr only for CLI/test output. App must not lag: featureful and fast, never stall input/layout/paint. Async by default where safe (file/process/D-Bus/socket/font/image/locale/compositor off UI thread; bound queues/retries; handle cancellation/stale replies/lost services/shutdown); named threads via `std::thread::Builder::new().name(...)`, propagate `io::Error` instead of panicking with `std::thread::spawn`. `cx.notify()` after state changes; never repaint at idle. Separate saved from effective settings; respect read-only policy; never edit generated files in place; validate before replacing live state; test startup without provider, reconnect, invalid input, recovery. direnv for Cargo (root `.envrc` `use flake`, ignore `.direnv/`, `direnv allow` once; run Cargo directly in loaded shell; `direnv exec . cargo check|test` for loops; `nix build` for final packaging; `nix develop --command` only for CI/one-offs). Nix reproducible: pin deps, review lockfiles, no absolute checkout paths, versions from `Cargo.toml` in `flake.nix`, dev shell `--locked`; never activate host config/change system services in verification. Expose `overlays.default = final: _prev: { <name> = import ./default.nix { pkgs = final; }; };` (or `callPackage`) so NixOS can use `pkgs.<name>`; keep `packages.<system>.default` aligned; `nixosModules.default` package defaults to same definition against `pkgs`.
- **GPUI fork:** `retblast/gpui` `main` mirrors upstream; fork work on `meniscus` (rebased onto upstream `main`). Pin consumers to a `meniscus` commit; same revision across workspace crates.
- **Consumers:** resolve `retblast/meniscus` from `main` (gpui revision from `meniscus/Cargo.lock`); do not copy pins from sibling apps (`rterm`/`rshell` may lag). Reuse `meniscus_ui::tab::tab_folder_styled` + `TabStyle::from_tokens` for River Slate tabs/paper sheets. Check app docs/`flake.nix` for stale toolkit refs (e.g. GTK4) before choosing a UI stack. Consumer-facing change on `main` (public API/tokens/shared contracts/visible control behavior — not internals/docs-only): sync single rolling `Sync meniscus pin` issue per affected repo via `.github/workflows/notify-consumers.yml` or `scripts/notify-consumers` against `agents/consumers.txt`; update existing open issue, never duplicates. See `agents/consumer-ui.md` (Golden Path Checklist first) and `agents/compositor-contract.md`.
- **Versions:** SemVer 2.0.0; one increment per PR on `main`. On `0.y.z`: breaking → minor, additive → minor, fixes/refinements/internals/docs → patch. Version only in `[package]` of `Cargo.toml`; `cargo update -p <crate> --offline` for `--locked`; `flake.nix` reads from `Cargo.toml`. Verify strictly higher than existing tags and `main` before tagging `vX.Y.Z` / publishing GitHub Release.
- **Verification/handoff:** focused regression first, then formatting, strict lint, locked tests, project build; check exit status and nonzero test counts (skipped/empty filter proves nothing). Descriptive tests `test_<module_path>_<function>_<variant>` returning `Result<()>` where practical. Isolate displays/session buses/sockets/home/config: unset `WAYLAND_DISPLAY`, `WAYLAND_SOCKET`, `DISPLAY`, `HYPRLAND_INSTANCE_SIGNATURE`, `DBUS_SESSION_BUS_ADDRESS`; disposable compositor for native input/screenshots; never drive live desktop; browser mocks are references; verify native separately at narrow/wide and integer/fractional scale. Review actual staged diff for unrelated edits/credentials/personal data/scratch; independently buildable, focused commits; follow release policy; push/publish only on explicit request. Update plan after each verified milestone (evidence, gaps, next steps); handoff includes branch/HEAD/changed paths/active jobs; distinguish local/pushed/released/running versions.

## Topic notes (details live here, not in this file)

- Component contracts (Pebble/Widget/Well, Row, Toast, projective controls, buttons, panel emerge, TabStyle, tab rounding, blur/opaque fallback, compositor regions, optical stacking): [`agents/meniscus-internals.md`](agents/meniscus-internals.md) — read before changing controls or porting a consumer. Keep `agents/consumer-ui.md` updated in same PR when a consumer-facing primitive/signature/token field/`IconName`/mock-kit class changes.
- Compositor/renderer invariants (wgpu/gpui/rcomp: monotonic `Scene::revision`, no buffer offset-0 clobber across batched passes, `CompositorLayerElement` origin non-doubling, `panel_commit` `sync_focus` on `keyboard_interactivity` change, disjoint clips before alpha blending, `last_panel_bounds` pruning, automatic regions): [`agents/compositor-contract.md`](agents/compositor-contract.md).
- Consumer UI recipes, signatures, banned shortcuts, field traps: [`agents/consumer-ui.md`](agents/consumer-ui.md). Index: [`agents/README.md`](agents/README.md).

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

Keep [sekka](https://github.com/bitemyapp/sekka) (Rust compositor/toolkit stack Aizome and Sukumo) in mind: app must not lag; keep frame time inside tight budgets (Aizome aims 4 ms/frame); run work async off UI thread, keep callbacks non-blocking, coalesce/cancel stale results; prefer opaque surfaces to reduce overdraw/blur cost; damage-only redraws, cache resolved token snapshots across renders; snap geometry to device grid, avoid avoidable allocations in hot render paths.
