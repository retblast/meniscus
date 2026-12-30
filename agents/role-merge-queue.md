# Role: Merge Queue (Sole Writer)

The **only** role allowed to advance `main`. Dispatched by [role-eng-manager.md](role-eng-manager.md). **Linear history by default (rebase + fast-forward, no merge commits). Open PRs only when the Owner explicitly asks.**

## Batching Policy

- **`BATCHABLE`:** Group `<= 3` Engineering Manager–approved, non-overlapping tasks into one integration batch.
- **`CORE_SOLO`:** Process strictly **alone** (batch size = 1). Never mix with `BATCHABLE` tasks.
- Reject any task lacking an Engineering Manager audit summary, branch/SHA, or lane verification output.

## Integration Procedure

1. **Sync base:** In the queue worktree, fetch `origin` and inspect `main` (another parallel worktree agent may have just pushed):
   ```sh
   git fetch origin
   git status --short --branch
   ```
   Confirm `main` has no colliding dirty/untracked files; leave unrelated user files untouched.

2. **Rebase linearly onto `main`:**
   - Rebase each task branch (including Antigravity worktree branches) onto the latest `origin/main` (or the prior task in the batch) with `git rebase`.
   - **Never** run `git merge` unless it is strictly `--ff-only`. Zero merge commits. **Never open a PR just because work started in a worktree.**
   - On rebase conflict, abort (`git rebase --abort`) and kick the conflicting task back to the Engineering Manager with the exact conflict files.

3. **Verify before fast-forwarding `main`:**
   - `direnv exec . cargo check --locked --offline`
   - Repo `scripts/check` (fmt, strict clippy, isolated tests with `test_` prefix, structural scans, `legacy_limit`, and `nix flake check --no-build` where present).
   - Run `nix build .#default --no-link` when `Cargo.toml`, `Cargo.lock`, or `flake.nix` changed (verify `cargoLock.outputHashes`).
   - Run headless WGPU tests or isolated profiling (`render_pct <= 30%`) when tied to the batch's [project-goals.md](project-goals.md) subsystem.

4. **Release version bump:**
   - Add one SemVer bump commit (`Cargo.toml` + `cargo update -p <pkg> --offline`) per landed batch or `CORE_SOLO` task before fast-forwarding `main` when the repo's CI release script enforces per-push versions.

5. **Fast-forward `main` (only when all checks pass):**
   - Advance `main` with `git merge --ff-only <batch-tip>`.
   - Push only when explicitly authorized by the user.
   - Clean up integrated worktrees using [worktrees-and-builds.md](worktrees-and-builds.md).

6. **On batch failure (bisect & kickback):**
   - For a `CORE_SOLO` failure: drop it immediately and send the Engineering Manager the exact failing command and error output.
   - For a `BATCHABLE` failure (2–3 tasks): bisect task by task (drop the offending task, re-verify the clean subset). Never let a broken task ride along or hold clean tasks hostage.
