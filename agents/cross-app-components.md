# Cross-app components

R-suite apps share rich UI features instead of duplicating them. For example,
`rterm` can power terminal panels inside `rfiles` and `rcode`, and `rfiles`
can power file lists, grids, and spacebar previews inside media players.

## Embedding models

Two models cover all R-suite embedding cases:

```mermaid
flowchart TD
    Host["Host R-suite app"]
    Slot["meniscus_ui::embed::embed_slot"]
    Tokens["Shared Tokens & TabStyle"]
    M1["Model 1: In-process GPUI crate"]
    M2["Model 2: Out-of-process Wayland surface"]
    IPC["rcomp subsurface + IPC"]
    Fallback["meniscus_ui::embed::unavailable_card"]

    Host -->|"mounts child in"| Slot
    Tokens -->|"single instance injected into"| Slot
    Slot -->|"default for Rust apps"| M1
    Slot -->|"isolation or non-Rust runtime"| M2
    M2 -->|"renders via"| IPC
    Slot -->|"init failure or missing provider"| Fallback
```

*One host slot mounts either an in-process GPUI component crate (default) or an isolated Wayland surface via `rcomp`, falling back to `unavailable_card` on failure.*

### Model 1: In-process GPUI component crate (default)

Use Model 1 for Rust R-suite apps that share the same `gpui`, `wgpu`, and
`meniscus` revision. The guest app exposes its reusable view behind a library
feature flag (for example `embed`). The host mounts the view inside
`embed_slot` and receives `EmbedHostEvent` updates over callbacks or channels.

### Model 2: Out-of-process Wayland surface (isolation)

Use Model 2 when the guest needs crash isolation, privilege separation, or a
non-Rust runtime. The guest runs in a separate process and provides a Wayland
surface composed by `rcomp` with explicit IPC for `EmbedHostEvent`.

## Shared contract (`meniscus_ui::embed`)

| Item | Purpose |
| --- | --- |
| `ComponentId` | Stable identifier for an embedded component instance. |
| `ComponentCapabilities` | Least-privilege capability flags (`clipboard`, `filesystem`, `spawn_process`, `preview_overlay`, `open_external`). Default is all `false`. |
| `EmbedHostEvent` | Events emitted to the host: `CwdChanged`, `SelectionChanged`, `OpenPath`, `RequestPreview`, `DismissPreview`, `TitleChanged`, `Status`, `StatusItemsChanged`. |
| `EmbeddedStatusItem` | Structured status bar entry (`id`, `label`, `tooltip`, `icon`, `alignment`, `tone`, `priority`, `interactive`) with `namespaced_id`. |
| `StatusItemAlignment` | Preferred host status bar side: `Leading` or `Trailing` (default). |
| `StatusItemTone` | Semantic tone mapped by the host to `Tokens`: `Neutral`, `Accent`, `Warning`, `Danger`. |
| `resolve_status_items` | Namespaces guest item IDs, applies host interactivity policy, and sorts by descending `priority` then ascending `id`. |
| `EmbedStatus` | Slot lifecycle state: `Ready`, `Loading`, `Unavailable { summary }`, `Failed { summary }`. |
| `EmbedSlotOptions` | Corner radius, compositor clipping flag, and optional `aria_label`. Use `for_tokens` or `from_tab_radius`. |
| `embed_slot` | Clips the child to `corner_radius`, sets `min_w_0` / `min_h_0`, applies `Role::Region` when labeled, and wraps in `compositor::clip_region` when enabled. |
| `unavailable_card` | Fail-closed River Slate card (`materials::paper_card`) with `IconName::CircleAlert`, summary text, and optional retry button. |

## Required invariants

1. **Single `Tokens` injection:** Pass the host's active `Tokens` into the guest. Do not create a second theme or preference store inside an embedded view.
2. **Focus and Escape return:** Hold a dedicated `FocusHandle` for the slot. Return focus to the host when the guest handles Escape or closes.
3. **`KeyScope` conflict rules:** Scope guest keybindings to the active slot so they do not steal host shortcuts when unfocused.
4. **Corner and compositor clipping:** Match `EmbedSlotOptions::from_tab_radius` to `TabStyle::panel_radius` and keep `clip_compositor_regions: true` so blur and rims never bleed past panel edges.
5. **Fail-closed recovery:** Render `unavailable_card` when the guest returns `EmbedStatus::Unavailable` or `EmbedStatus::Failed`. Never leave a blank area or panic.
6. **Least-privilege capabilities:** Start from `ComponentCapabilities::none()` and grant only the flags the host explicitly approves.
7. **Pin parity:** Run `scripts/check-pin-parity` across workspace crates so `meniscus`, `gpui`, and `wgpu` stay on matching revisions.
8. **Status bar item inheritance:** Guests emit `EmbedHostEvent::StatusItemsChanged(Vec<EmbeddedStatusItem>)` instead of drawing a duplicate inner status bar inside the embedded slot. The host namespaces IDs with `EmbeddedStatusItem::namespaced_id` (or `resolve_status_items`), renders items using host `Tokens`, keeps higher-`priority` items when narrow, may disable guest `interactive` actions via host policy, and clears guest items on unmount, `EmbedStatus::Unavailable`, or `EmbedStatus::Failed`.

## Repo scaffolding checklist

- **`rterm`:** Expose reusable terminal panel view under an `embed` Cargo feature in `lib.rs`.
- **`rfiles`:** Expose embeddable file list/grid and spacebar preview entity for host apps.
- **`rcode`:** Remove the local `src/terminal/` duplicate once `rterm` embedding lands.
- **`rweb`:** Candidate for Model 2 out-of-process embedding in a later milestone.
- **`gpui` / `wgpu` / `rcomp` (Model 2 prerequisites):** Rounded DMA-BUF clip mask, foreign focus delegation, and non-doubling origin per [`compositor-contract.md`](compositor-contract.md).
