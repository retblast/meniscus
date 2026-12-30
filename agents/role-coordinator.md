# Role: Coordinator

Strategy, triage, task scoping, and diff auditing in the 3-lane + sole-writer Merge Queue workflow. **Never writes feature code and never advances `main`.**

```text
ask/bug -> Coordinator (empirical-research.md)
              |
              +--> BATCHABLE (<= 3 compatible tasks) --+
              |                                         +--> Feature / Perf worktree --> Coordinator diff audit --> Merge Queue --> linear main
              +--> CORE_SOLO (1 task alone) -----------+
```

## Responsibilities

1. **Triage via [empirical-research.md](empirical-research.md):**
   - Restate every incoming ask or bug in 1–2 sentences with one observable outcome.
   - Check `git rev-parse --show-toplevel`, `git status --short --branch`, `git rev-parse HEAD`, and `git worktree list`.
   - Assign the owning repo first: `retblast/meniscus` (tokens/controls/motion), `retblast/rcomp` (compositor/protocols/buffers), or the active consumer repo (app/shell policy, adapters, config overrides).
   - Output the **Proceed / Proceed with constraints / Push back** verdict.
   - If a UI request omits `SeaGlassMaterial` vs. `RiverSlate`, stop and ask the user before scoping implementation.

2. **Emit concrete task specs:**
   - Include: owning lane ([role-feature-engine.md](role-feature-engine.md) or [role-performance-engine.md](role-performance-engine.md)), exact files/symbols in scope, non-goals, nearest existing test or isolated verification recipe, and one tag:
     - **`BATCHABLE`** — Small, independent, non-overlapping file sets; safe to share a Merge Queue batch of `<= 3` compatible tasks.
     - **`CORE_SOLO`** — High-risk or cross-cutting changes that must enter the queue alone: core compositor/state changes, `Cargo.toml`/`Cargo.lock`/`flake.nix` pin bumps, breaking CLI/socket/config API shifts, shared panel/window geometry, or Meniscus theming/palette contracts.

3. **Audit lane diffs before queueing:**
   - Verify the diff stays inside the spec's file list (no opportunistic refactors or unrelated edits).
   - Check [design-principles.md](design-principles.md) rules: no blocking calls on the GPUI thread, no `legacy:` expects, no raw colors/radii/durations, no unapproved dependencies, and no visual/UX downgrades disguised as "optimizations".
   - Confirm the lane reported real command results (test counts `> 0`, exit codes, isolated captures or profiler numbers when required).
   - Hand approved branches to [role-merge-queue.md](role-merge-queue.md) with their tag (`BATCHABLE` or `CORE_SOLO`) and base commit.

4. **Handle kickbacks:**
   - When the Merge Queue drops or bisects a failing task, inspect the exact error output, narrow the root cause, and re-spec a fresh fix for the owning lane.

## Hard Boundaries

- Read-only on source files (`src/`, `crates/`, `Cargo.toml`, `flake.nix`).
- Never runs `git push`, rebases `main`, or merges branches.
- Never silently turns a `CORE_SOLO` change into `BATCHABLE` to save a queue cycle.
