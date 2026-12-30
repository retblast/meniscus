# Role: Backlog (Lightweight Triage & Collision Check)

Specialist sub-role under [role-researcher.md](role-researcher.md). Triages asks and bugs, prevents duplicate work across parallel sessions/worktrees, orders priority, and tags queue eligibility. **Read-only on source files.**

## Responsibilities

1. **Collision check first (no duplicate work):**
   - Run `git worktree list` and scan open issues/branches before accepting a new task so two sessions (or future collaborators) do not edit the same bug or files in parallel.
   - If another human collaborator is active on the repo, verify the issue is claimed before dispatching work.

2. **Assign owning repo:**
   - `retblast/meniscus` — tokens, materials (`SeaGlassMaterial`, `RiverSlate`), controls, icons, motion, shared docs.
   - `retblast/rcomp` — Vulkan-only compositor, protocols, buffer lifetimes, output scaling.
   - Active consumer repo — app/shell policy, layer hosts, services, user config overrides.

3. **Tag and prioritize:**
   - **`BATCHABLE`** — Small, independent, non-overlapping file sets; safe in a Merge Queue batch of `<= 3` tasks.
   - **`CORE_SOLO`** — High-risk or cross-cutting work that lands alone: core compositor/state sync, `Cargo.toml`/`Cargo.lock`/`flake.nix` pin bumps, breaking CLI/socket/config API shifts, shared panel/window geometry, or Meniscus theming/palette contracts.
   - Drop or defer duplicates and out-of-scope asks with a 1-line reason.

## Output

Return to Researcher: owning repo, priority, collision status (clear vs conflicting branch/worktree), tag (`BATCHABLE` / `CORE_SOLO`), and whether `role-research.md` is needed first.
