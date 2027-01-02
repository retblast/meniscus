# Handoff: per-element ink hints (rcomp #70)

Status: working, not pushed. Base HEAD when written: `b426436`.

## Purpose

This handoff covers the per-element ink hint work. The goal is to keep Meniscus in charge of ink while window chrome stays translucent. Apps supply structure, content, stable element ids and bounds. They do not choose or apply ink.

It answers three questions:

- Why the rterm memory button and hovered hamburger menu item are blue.
- What is implemented, what is missing, and what to do next.
- Which repo owns each part of the contract.

## Current state

- Branch: `handoff_per_element_ink_plan` (rebased onto `origin/main` `0424453`; `feat/per-element-ink-hints` will be deleted together with this branch after merge).
- Base: `origin/main` `0424453`.
- `origin/main` `0424453` already landed canonical `meniscus-v1.xml` + `protocol/pins.txt` + `scripts/check-protocol-sync` (#123), gpui `ef6b4aaf` + stable `ElementId` region IDs (#124), and distinct element IDs for multi-region surfaces (#125).

Commits on the branch:

1. `90e3c85` fix(theme): pick dark or light glass ink by contrast
   - Chooses the glass ink by measured contrast against the resolved backdrop instead of a fixed dark fallback.
2. `efbeb0b` feat(theme): resolve per-element chrome ink from a compositor hint
   - Adds `InkHint`, `InkInsufficient`, `InkInsufficientReason`, `Tokens::resolve_ink_for_fill`, and `Tokens::resolve_element_ink`, plus core tests.
3. `b426436` test(theme): keep selected ink through the per-element hint path
   - Documents the neutral-chrome boundary and adds the selected-ink guard test.

This document updates the handoff for the rebased branch. It does not change code.

## The rule in one paragraph

Meniscus owns material choice, ink, and the component painting path. An app supplies structure and content, stable element ids and bounds, and consumes the resolved tokens. Accent is for fills, selection, focus rings, edges, and marks. Normal text on a neutral surface uses neutral ink. Selected and toggled elements use the selection stone and the accent ink (`accent_ink`), which is contrast-safe for that surface. By default, a pressed button gets a light 0.14 tint of the active accent (or its provided tone color) and its content (text and icon/glyph) uses `accent_ink` (or the contrast-safe ink for that tone), while keeping the tighter shadow, sheen, and projective recess for physical depth. A clear button stays clear at rest. If it wants no color when pressed, it must explicitly opt out with `Style::without_press_tint()`.

This is why the rterm memory button and the hovered hamburger menu row are blue. Both are selected states, not pressed states. The memory button is selected while the memory panel is open. The menu row is marked selected while it is the hovered choice. Both paint `accent_ink` (`#1A5FB4`) on the selection stone. The blue is the ink for the accent, not the accent fill (`#3584E4`). Do not "fix" this blue to neutral; it is the selected path.

## Contract (rcomp #70)

`rcomp` must supply a hint fine enough and explicit enough that Meniscus can always pick a contrast-safe ink while the material stays translucent. The current v7 `region_backdrop_tone` is per managed region and uses mean luma, spread, hue, and chroma. That is not enough for per-element ink: a region can contain light and dark areas, a mean plus spread does not prove the min and max range, and there is no element mapping.

The v8 contract:

- One hint per element or text run, tied to a revision.
- `Backdrop { darkest, lightest }`: the effective sRGB range behind the element after blur and stacked layers.
- `SafeInk { ink, min_ratio }`: the compositor's commitment that a specific ink meets a ratio.
- Opaque sRGB effective composite. The hint is the shown color, not the raw color.
- Per-element or per-revision granularity. Absence or failure is not a normal `valid=false` result. It is an error or a request for a finer sample.
- No opaque fallback. If a range cannot hold a valid ink, sample finer on demand or apply a minimal local scrim or tint. The chrome stays translucent.
- Fine sampling only when a region tone cannot guarantee an ink.
- Text needs 4.5:1. Meaningful marks need 3:1.
- Stable element ids and bounds across frames. Hints follow the element revision.
- Partial coverage is allowed. Unhinted elements use the designed token ink, and the host reports what is not covered.

Responsibilities:

- `rcomp`: sampling, the v8 wire contract, element and region mapping, performance, and partial coverage.
- `meniscus-core`: contrast math, candidate order, explicit errors, and the selected-ink guard.
- `meniscus-ui`: components paint the resolved ink and do not expose a public chrome ink override.
- Apps: thin wiring and smoke tests. They map ids and bounds, mark selected states, and consume tokens. They do not run contrast matrices or choose ink.

Decision path:

```text
rcomp sample -> InkHint (Backdrop range or SafeInk)
                     |
                     v
Meniscus resolve -> candidate order, worst case over states and both ends
                     |
                     v
             ink or InkInsufficient
                     |
                     v
    component paints ink; material stays translucent
```

The diagram shows the handoff. `rcomp` supplies evidence. Meniscus chooses the ink. The component paints it. No step falls back to an opaque material.

## Meniscus implementation

### API

- `InkHint` in `core/src/theme/tokens.rs`:
  - `Backdrop(Backdrop)` with `darkest` and `lightest`.
  - `SafeInk { ink: Color, min_ratio: f32 }`.
- `InkInsufficient` and `InkInsufficientReason`:
  - `NoCandidate`: no candidate met the ratio on the hinted backdrop.
  - `NotTranslucent`: the material is opaque, so a chrome hint does not apply.
  - `GuaranteeTooLow`: the safe-ink guarantee is below the required ratio.
  - Implements `std::error::Error` and a readable `Display`. The message says to request a finer hint or a minimal local adjustment.
- `Tokens::resolve_element_ink(&self, material, states, tone, hint, min_ratio) -> Result<Color, InkInsufficient>`: the single unified public API.
  - `resolve_ink_for_fill` is now an internal helper.
  - `SafeInk` is checked before empty candidates.
  - `ControlState::Pressed` mixes the resting fill toward the accent at 0.14.
  - Selected, pressed, custom tone, and `MIN_MARK_CONTRAST` cases all go through `resolve_element_ink`.
  - Tries candidates in order. The caller puts the designed ink first and the inverse second.
  - For each candidate, checks every state and both backdrop ends. It composites the filled material over each end and takes the worst ratio.
  - Returns the first candidate that meets `min_ratio` in every case.
  - With `SafeInk`, accepts the ink only when the guarantee is at least `min_ratio`; otherwise returns `GuaranteeTooLow`.
  - Empty candidates return `NoCandidate`. There is no opaque fallback.
  - Returns `NotTranslucent` for `Paper` and `Droplet`.
- `Tokens::over(backdrop)` derives the token set for a known backdrop so fill opacity matches the hint.

The selected-ink guard test uses a light backdrop, the selection fill, `ControlState::Selected`, and `[selection.text]` through `resolve_element_ink`. It asserts the result is `selection.text` and `accent_ink`. This prevents the neutral resolver from replacing the selected ink.

### UI behavior

- `pebble::control_with_face` and `pebble::face`: selected with no explicit ink paints `tokens.accent_ink`. The selected face uses an accent tint, about 20% at rest, 26% selected and hovered, and 30% selected and pressed in the opaque fallback.
- `ghost_style`: `Selected` resolves the selection stone and its ink. `Resting` and `Focused` are clear with normal ink. `Hovered` uses the utility fill with normal ink. `Pressed` uses a 0.14 tint of the active accent (or the provided tone color) with `accent_ink` (or the contrast-safe ink for that tone), unless `Style::without_press_tint()` opts out. `Disabled` uses `ink_3`.
- `row::Row`: selected uses the selection stone and `Tokens::selection.text`. Hover only adds a hover mark.
- `materials::bar_inks` returns the neutral glass and glass-2 inks. `frost_palette` returns the frost background, ink, and secondary ink. `dark_frost_palette` returns the dark frost and its light ink.
- These are neutral chrome paths. They do not override a selected ink.

### Tests

Core: 140 passed. Relevant cases include:

- Worst backdrop end: a mid grey fill over black and white returns `NoCandidate`, proving the worst case, not a mean.
- Safe ink accepted when the guarantee holds; rejected with `GuaranteeTooLow` when it does not.
- Opaque `Paper` and `Droplet` rejected with `NotTranslucent`.
- A wide dark and light backdrop with no valid ink returns `NoCandidate`.
- The selection guard above.

Workspace: 514 passed, 0 failed, 3 ignored. `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.

## Remaining work, in order

1. Rebase the branch onto `origin/main` (4 commits ahead of local main). Run fmt, clippy, and locked workspace tests again. Land through the Merge Queue. Expect one SemVer bump commit. The public API addition is additive, which maps to a minor bump on 0.y.z per the versions rule. The Merge Queue owns the bump.
2. `rcomp`: implement the v8 hint, per-element and revision mapping, partial coverage, and the no-opaque-fallback policy. Keep sampling performance inside the existing budget. `rcomp` owns the wire and the sampling. Meniscus owns the decision. v8 protocol work must update canonical `docs/design/meniscus-material-manager.xml`, `rcomp`, `gpui`, `Cargo.lock`, and `protocol/pins.txt` and pass `scripts/check-protocol-sync`.
3. Meniscus: add the app bridge that maps stable ids and bounds to hints and consumes resolved ink. Enforce it in chrome components so they paint the resolved ink. Remove or gate any public chrome ink override. Raw drawing stays an explicit escape hatch flagged by the consumer-ui check.
4. `rterm`: expose the first elements as sampled elements. Start with the memory button as a selected toggle and the hamburger rows as selected on the hovered choice. Apply ink through Meniscus components. Keep materials translucent. Keep app tests thin: mapping, component and token use, no literal ink.
5. Update the issue bodies when the patches land. Issue tracker correction: `retblast/meniscus` #130 tracks per-element ink hints. `meniscus` #126 is the focused tab close button X contrast bug. `rterm` #38 and `rcomp` #70 are the trackers. `rcomp` #62, `rcomp` #69, and `meniscus` #114 are supporting.

Do not start with global per-element sampling. Start with per-region hints and request finer samples only where needed.

## Decisions and alternatives

| Decision | Why | Other option considered |
| --- | --- | --- |
| Pressed uses a 0.14 accent tint with accent ink, plus depth cues; selected and toggled keep the selection stone and accent ink | Press needs a clear color signal and physical depth. Selection keeps its own stone. | Keep pressed neutral. It loses the press signal. Use a full accent fill on press. It loses depth and confuses press with selection. |
| Minimal local scrim ownership: `meniscus-core` computes minimal alpha, `meniscus-ui` paints it locally on the element's translucent fill | The core owns contrast math. The UI owns painting. The compositor stays policy-free. | Let `rcomp` apply a scrim. It adds policy to the compositor. Let the app apply a scrim. It puts ink choice in the app. |
| Use accent ink, not the accent hue, for selected text | The ink must meet contrast on the selection stone. The accent fill is a separate value. | Use the accent fill as text. It usually fails 4.5:1 on tinted glass. |
| Hover leaks a little accent into fill, edge, and the ring; text stays neutral | Hover is emphasis, not selection. | Use a full accent fill on hover. Too strong. It competes with selection. |
| Ghost fill on hover and press is utility glass, darkened or lifted per state | It keeps the control readable on frost and preserves depth. | Use solid fills. It breaks the translucent chrome look. |
| Return an error instead of an opaque fallback | An opaque fallback violates the translucency contract and hides the sampling gap. | Use an opaque fallback. It is faster, but it uses the wrong material and hides the real gap. |
| Use finer sampling on demand, not global | Sampling cost is local. Global sampling is too slow and too broad. | Use global fine sampling. It is too expensive and unnecessary. |
| Use a minimal local scrim or tint only when no valid ink exists; `meniscus-core` computes the minimal alpha and `meniscus-ui` paints it locally | It keeps the chrome translucent while restoring a valid ink. `rcomp` stays policy-free and supplies evidence and optics only. | Always add a scrim. It changes the material and the look everywhere. Let `rcomp` or the app apply it. It splits ink ownership. |
| First bridge element: memory button as a selected toggle | It is a real selected state and exercises the guard. | Hamburger rows first. They need hover-to-selected mapping and are more interactive. |
| Handoff lives on the feature branch | It travels with the ink work and lands with it. | Handoff on main. It would not move with the feature branch and would need a separate landing. |

## Open questions

- Memory button closed state: verified. `rterm` `src/ui/status.rs` passes `Some(self.memory_panel.is_some() && self.footer_motion.target() > 0.)`, so closed is `Some(false)`. Remaining mismatch: `Icon::Memory.draw(16., ink)` still passes the neutral bar ink directly instead of sharing the resolved selection/pressed ink.
- What exact v8 opcode and encoding does `rcomp` use? The issue describes the contract. The wire detail is still to be implemented.
- Scrim owner: decided. `meniscus-core` computes the minimal scrim alpha and `meniscus-ui` paints it locally on the translucent element fill. `rcomp` stays policy-free and supplies evidence and optics only.
- How does `rcomp` map a region to element ids and bounds, and how does it handle element moves and resizes within a region? The hint needs a stable revision.
- General states parameter: decided. It is folded into `Tokens::resolve_element_ink`.
- Which SemVer bump and Merge Queue sequencing applies when the branch lands? The Merge Queue owns it.

## Verification and handoff checklist

- Worktree: `handoff_per_element_ink_plan`.
- Branch: `handoff_per_element_ink_plan`.
- Base: `origin/main` `0424453`.
- Goal: land the per-element ink API, pressed accent tint with opt-out, and selected-ink guard, then wire the v8 protocol and first real element.
- Constraints: Meniscus owns ink and material choice. Apps do not choose ink. No opaque fallback. No public chrome ink override. Do not touch rterm's unrelated uncommitted edits.
- Changed files: `core/src/theme/tokens.rs` (API, docs, tests), `core/src/theme/mod.rs` (re-exports), `ui/src/theme/pebble.rs`, `ui/src/theme/materials.rs`, `docs/handoff-per-element-ink.md`, and `PLAN.md`.
- Verified: fmt, strict clippy, 525 workspace tests passing (21 client, 145 core, 4 gallery, 353 UI, 2 consumer-ui-docs), 0 failed, 3 ignored.
- Active jobs: none on this branch. `rterm` has 5 modified uncommitted files on `chore/sync-meniscus-0424453` (`src/core.rs`, `src/main.rs`, `src/pane.rs`, `src/ui.rs`, `src/ui/popup.rs`). Leave them alone.
- Next step: land through the Merge Queue, then implement the `rcomp` v8 contract and the first `rterm` bridge element. The `PLAN.md` Progress row is added in this update.

## Hygiene

- Do not commit agent-mode names, session paths, scratch files, or personal data. Run the staged-diff leak scan before committing; it must return no matches.
- Do not commit `scripts/__pycache__/` or other untracked scratch.
- Keep commits independently buildable and focused. Run `git diff --cached --check` before committing.