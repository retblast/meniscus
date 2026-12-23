# Meniscus shared agent notes

Shared topic notes for Meniscus and every R-suite application. Read this index
from `main` before loading a note. Load only the notes the task needs.

| File | Read when |
| --- | --- |
| _(none yet)_ | Add a shared topic note here and a row in this table. |

## Shared references

These documents already hold shared rules. Load them as needed:

- [AGENTS.md](../AGENTS.md) — shared R-suite and Meniscus directives.
- [docs/design-guide.md](../docs/design-guide.md) — materials, controls, states, and consumer porting.
- [docs/typography.md](../docs/typography.md) — font roles.
- [docs/mocks/kit/README.md](../docs/mocks/kit/README.md) — shared HTML mock kit.
- [PLAN.md](../PLAN.md) — Meniscus architecture and milestones.

## Adding a note

Create `agents/<topic>.md`, then add a row to the table above. Keep the file
short, concrete, and agnostic to the coding tool and model. Do not copy a
shared note into an application repository.

## New application setup

1. Copy the block between `<!-- rsuite-agent-layers:start -->` and
   `<!-- rsuite-agent-layers:end -->` from `AGENTS.md` into the new
   repository's `AGENTS.md`.
2. Add `agents/README.md` with an index table and links to project documents.
3. Add `.github/workflows/agent-docs.yml` that calls
   `retblast/meniscus/.github/workflows/agent-docs.yml@main`.
4. Add pull-request CI with the verified locally gate described in `AGENTS.md`.
   Copy the gate step from `.github/workflows/ci.yml`.
5. Run `scripts/check-agent-docs` from meniscus against the new repository, or
   let the workflow check the shared layer block.
