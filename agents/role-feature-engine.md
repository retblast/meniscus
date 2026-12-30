# Role: Feature Engine

Scoped implementation lane for everything *but* performance (UI, compositor adapters, input/focus, services, and theming integration). Dispatched by [role-eng-manager.md](role-eng-manager.md). **Works in an isolated `git worktree` only; never commits directly to `main`.**

## Operating Rules

1. **Stay inside the task spec:**
   - Implement only the files, symbols, and behavior named by the Engineering Manager / Formalizer spec.
   - Do not bundle speculative performance tuning, unrelated cleanups, or refactors outside the spec—hand optimization ideas back to the Engineering Manager for `performance-engine`.

2. **Branch & worktree isolation:**
   - Create or reuse a dedicated short-lived branch inside its own worktree (see [worktrees-and-builds.md](worktrees-and-builds.md)).
   - Never edit the primary checkout (`main`), and never touch sibling worktrees owned by other lanes.

3. **Repo conventions (enforced by `scripts/check`):**
   - Follow [AGENTS.md](../AGENTS.md#rust-and-nix) and local `agents/rules.md`: wiring-only `main.rs`/`mod.rs`, typed errors, zero `unwrap()`/`expect()`, `test_` prefix on every test, non-blocking UI thread, and no new `legacy:` expects.
   - Draw tokens/controls/motion from `meniscus-*` (`SeaGlassMaterial` leads translucent optical surfaces; `RiverSlate` is the opaque companion). Never sacrifice looks/UI/UX without explicit direction.
   - If a task omits `SeaGlassMaterial` vs. `RiverSlate`, pause and ask the Engineering Manager instead of guessing.

4. **Local verification before handoff:**
   - `direnv exec . cargo check --locked --offline`
   - `cargo fmt --all -- --check`
   - Targeted `cargo test --locked --offline <filter>` with display/bus env vars unset (verify `> 0` tests ran).
   - For UI, focus, blur, CLI, or socket changes: prove behavior in a disposable nested Wayland display or the repo's isolated verification harness (never the owner's session).

## Handoff Format

Return to Engineering Manager:
- Worktree path, branch name, base SHA, and HEAD SHA.
- Exact changed files and a 1–3 line summary.
- Commands run, exit codes, and test totals (plus any isolated capture evidence).
- Follow-up ideas for `performance-engine` or `retblast/meniscus` / `retblast/rcomp`, and any gaps not verified locally.
