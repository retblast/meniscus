# Worktrees & Local Rust Build Hygiene

Ground rules for keeping the 3 lanes physically isolated and avoiding RAM/CPU thrashing on constrained laptops (for example, 12 CPU threads / 23 GiB RAM).

## Worktree Layout & Commands

Keep one worktree per active lane task under `~/.gemini/antigravity/worktrees/<repo>/` (or an equivalent isolated sibling root). Worktrees are strictly for **parallel isolation** so concurrent agents do not trample each other—they do **not** mean opening a PR by default. Land finished work linearly onto `main` (rebase onto latest `origin/main` + `--ff-only`, pushing `main` when authorized); open a PR only when the Owner explicitly asks.

```sh
# Create an isolated lane worktree (replace <repo>, <lane>, and <slug>)
git worktree add \
  ~/.gemini/antigravity/worktrees/<repo>/<lane>-<slug> \
  -b <lane>/<slug> main

# Example branches:
#   feat/focus-guard        (feature-engine)
#   perf/blur-churn         (performance-engine)
#   queue/batch-20261229-a  (merge-queue integration tip)
```

Cleanup **only after** `main` contains the commit (`git merge-base --is-ancestor <sha> main`) and the worktree is clean (`git status --short` empty):

```sh
git worktree remove ~/.gemini/antigravity/worktrees/<repo>/<lane>-<slug>
git worktree prune
git branch -d <lane>/<slug>
```

Never delete a worktree with uncommitted edits, and never use `git branch -D` without explicit confirmation.

## Local Build Hygiene

1. **Serialize heavy builds:** Never run 3 concurrent full Rust compiles/links or `nix build` jobs on laptop RAM. Run at most **1 heavy build** at a time (or cap jobs with `-j 6` if a second lightweight `cargo check` must run).
2. **Stay inside the dev shell:** Run `direnv exec . cargo check --locked --offline` (or `nix develop -c ...`) so library paths, `VK_DRIVER_FILES`, and font env vars match CI and the Nix package.
3. **Target directory hygiene:**
   - Do not wipe `target/` between routine edit-test loops; incremental rebuilds matter most when `sccache` is absent.
   - Keep `CARGO_TARGET_DIR` separate per active worktree only if concurrent `cargo check` runs would fight the target lock—otherwise avoid duplicating full `target/` trees across stale worktrees.
   - Prune already-merged worktrees regularly so stale build dirs do not pile up.
4. **Shared build cache (`CORE_SOLO` where missing):**
   - Add `sccache` (shared `RUSTC_WRAPPER`) and `mold` to any repo's `flake.nix` `devShells.default` that lacks them so worktrees share compiled dependency artifacts and link faster.
5. **Perf measurement rule:** Never run profiling or `WAYLAND_DEBUG=client` timing while any compile, `cargo test`, or `nix build` is running.
