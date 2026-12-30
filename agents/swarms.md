# Ephemeral Agent Swarms

Rules for spawning on-demand sub-agents under the 6 specialist roles (`role-backlog`, `role-research`, `role-formalizer`, `role-feature-engine`, `role-performance-engine`, `role-merge-queue`).

## Core Rules

1. **Spawn on demand, tear down cleanly:**
   - Keep swarms ephemeral and scoped to one concrete slice. Never leave idle background workers holding stale assumptions or dirty worktrees.
2. **Parallelize reads; isolate writes:**
   - **Read-only fan-out (safe in parallel):** codebase searches, online Vulkan/Mesa/Intel/DRM doc lookups, log triage, diff review.
   - **Write fan-out:** assign **exclusive file sets** and separate `git worktree` branches per writer. Two writers never edit the same file or share a branch.
3. **Respect laptop build limits:**
   - Serialize heavy Rust builds/links and `nix build` runs to **1 at a time** (see [worktrees-and-builds.md](worktrees-and-builds.md)). Never run profiling or frame-timing checks during any compile or test run.
4. **Keep handoffs tight:**
   - Every worker returns: worktree/branch/SHA (if writing), exact files touched or read, commands run with exit codes and test counts (`> 0`), cited external URLs (if researching), and open gaps.
   - Parents verify actual diffs and command outputs—never trust a summary blindly.
5. **Model sizing guideline (adapt to available tooling):**
   - **High-reasoning tier:** `Researcher`, `Research`, `Formalizer`, `Performance Engine`, and `Engineering Manager` audits.
   - **Fast/medium tier:** `Backlog`, tightly-scoped `Feature Engine` slices, and `Merge Queue` mechanical runs.
