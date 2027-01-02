# Meniscus shared agent notes

Shared topic notes for Meniscus and every R-suite application. Read this index
from `main` before loading a note. Load only the notes the task needs.

| File | Read when |
| --- | --- |
| [consumer-ui.md](consumer-ui.md) | Building or refactoring UI in any R-suite consumer app (`rweb`, `rterm`, `rshell`, `rcode`). Contains exact signatures, recipes, banned shortcuts, and field-name traps. |
| [meniscus-internals.md](meniscus-internals.md) | Changing Meniscus controls or porting a consumer: Pebble/Widget/Well, Row, Toast, projective controls, buttons, panel emerge, TabStyle, blur/opaque fallback, compositor regions, optical stacking. |
| [compositor-contract.md](compositor-contract.md) | Touching the gpui/wgpu/rcomp boundary: monotonic `Scene::revision`, buffer offset-0 clobber, `CompositorLayerElement` origin, `panel_commit` focus sync, clips before alpha blending, `last_panel_bounds` pruning. |
| [cross-app-components.md](cross-app-components.md) | Embedding one R-suite app component inside another (`meniscus_ui::embed`, Model 1 in-process vs Model 2 out-of-process, capability and clipping invariants). |
| [design-principles.md](design-principles.md) | Making architectural or UI/UX judgment calls: `SeaGlassMaterial` leading, optimize without sacrificing looks/UX, Meniscus + `rcomp` central ownership, non-blocking UI, confirmed state. |
| [project-goals.md](project-goals.md) | Checking release gates, subsystem pass/fail criteria, Intel Iris Xe `render_pct <= 30%` busy-scene GPU budget, and the change scorecard. |
| [empirical-research.md](empirical-research.md) | Mandatory pre-flight before non-trivial features, refactors, or bug fixes (local source + online/local GPU and driver research + smallest empirical check + verdict). |
| [role-researcher.md](role-researcher.md) | Strategy & priorities pillar overseeing Backlog, Research, and Formalizer. Hands ready specs to Engineering Manager. |
| [role-eng-manager.md](role-eng-manager.md) | Builds, diff audits, and landings pillar overseeing Feature Engine, Performance Engine, and Merge Queue. |
| [role-backlog.md](role-backlog.md) | Lightweight triage, active-worktree/issue collision check, priority, and `BATCHABLE` (`<= 3`) vs `CORE_SOLO` tagging. |
| [role-research.md](role-research.md) | Ephemeral empirical evals and gatekeeping using `empirical-research.md` (local source + online/local GPU and driver research). |
| [role-formalizer.md](role-formalizer.md) | Turns approved research into tight specs, invariants, contracts/TLA+, material choices, and pass/fail checks before coding. |
| [role-feature-engine.md](role-feature-engine.md) | Everything *but* performance: scoped UI, compositor, input, and theming work in an isolated worktree. Never commits to `main`. |
| [role-performance-engine.md](role-performance-engine.md) | All things performance: compile time, GPUI/Vulkan efficiency, online + local GPU research, and before/after pacing on Intel Iris Xe. |
| [role-merge-queue.md](role-merge-queue.md) | Sole writer advancing `main`: linear rebase + `--ff-only` by default (PRs only when asked), one SemVer bump commit per landing. |
| [swarms.md](swarms.md) | Ephemeral on-demand fan-out rules, read vs write isolation, laptop build serialization, and model-tier sizing. |
| [worktrees-and-builds.md](worktrees-and-builds.md) | Isolated `git worktree` layout, cleanup checks, serialized laptop builds, and `sccache` + `mold` hygiene. |

## Shared references

These documents already hold shared rules. Load them as needed:

- [AGENTS.md](../AGENTS.md) — shared R-suite and Meniscus directives.
- [docs/design-guide.md](../docs/design-guide.md) — materials, controls, states, and consumer porting.
- [docs/typography.md](../docs/typography.md) — font roles.
- [docs/mocks/kit/README.md](../docs/mocks/kit/README.md) — shared HTML mock kit.
- [PLAN.md](../PLAN.md) — Meniscus architecture and milestones.

## Adding or updating a note

Create `agents/<topic>.md`, then add a row to the table above. Keep the file
short, concrete, and agnostic to the coding tool and model. Do not copy a
shared note into an application repository.

When a pull request changes any consumer-facing primitive, signature, token
field, `IconName` variant, or HTML mock kit class, update
[consumer-ui.md](consumer-ui.md) in the same pull request so downstream apps
always copy current recipes.

## New application setup

1. Copy the block between `<!-- rsuite-agent-layers:start -->` and
   `<!-- rsuite-agent-layers:end -->` from `AGENTS.md` into the new
   repository's `AGENTS.md`.
2. Add `agents/README.md` with an index table and links to project documents.
3. Add `.github/workflows/agent-docs.yml` that calls
   `retblast/meniscus/.github/workflows/agent-docs.yml@main`.
4. Run `scripts/check-agent-docs` from meniscus against the new repository, or
   let the workflow check the shared layer block.
5. Run `scripts/check-consumer-ui --repo <app-repo>` (add `--strict` in CI) to
   catch raw clickable `div()`s, flat frost overlays, deprecated tab helpers,
   and raw icon SVG paths in consumer chrome.
