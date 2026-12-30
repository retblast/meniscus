# Compositor and renderer contract

Invariants for the gpui / wgpu / rcomp boundary. Violating any item below
produces stale, doubled, clobbered, or incorrectly focused output that unit
tests on layout alone will not catch. Check the owning crate before changing
these paths, and report framework gaps upstream instead of working around them.

## Scene revision

- `Scene::revision` is monotonic: it only ever increases for a scene.
- A renderer or compositor must not present a frame whose revision is older
  than the last presented revision for that scene. Drop stale frames.
- Bump the revision on every visible scene change, not only on layout change.
  Reuse of an old revision masks updates as "unchanged".

## Buffer writes across batched passes

- Never write a buffer at offset 0 in a later batched pass if an earlier pass
  in the same batch already wrote that buffer. A second offset-0 write clobbers
  the first pass instead of appending to it.
- Append at the running offset for the buffer, or use a separate buffer per
  pass. Keep one writer accounting per buffer per batch.

## CompositorLayerElement origin

- `CompositorLayerElement` origin is non-doubling: the origin supplied by the
  caller is the final origin. Do not add the parent, window, or layer offset
  a second time.
- `compositor::overlay_layer` places temporary floating overlays at `(0, 0)`
  for this reason; position content inside the child, not by offsetting the
  layer element.

## Focus on panel commit

- `panel_commit` must call `sync_focus` when `keyboard_interactivity` changes.
- Focus state recorded before the change is stale after it. Sync before
  presenting the new panel state, not on the next input event.

## Clips before alpha blending

- Resolve and apply clips first; only blend alpha inside the resolved clip.
- Disjoint clips drop the clip rectangle (see `ui/src/theme/compositor.rs`
  disjoint-clip handling): an empty or disjoint intersection means no clip
  region, not a full-surface or zero-area blend.
- Never alpha-blend outside a clip and then try to erase the spill with a
  second pass; the blend is already composited.

## `last_panel_bounds` pruning

- `last_panel_bounds` is a cache of the last presented panel bounds, used to
  decide whether a repaint is needed.
- Prune entries for panels that no longer exist, and prune entries whose
  bounds no longer match the current layout before comparing. Stale entries
  suppress needed repaints or force repaints for dead panels.
- Do not keep bounds for closed windows, destroyed layer surfaces, or panels
  replaced by a new generation.

## Automatic compositor regions

- Components record semantic tag, bounds, and radius during paint; Meniscus
  collects one ordered, deduplicated list per window/frame with
  `on_next_frame`, and `compositor::configure_window` owns background
  appearance and overlay-split fallback.
- Hosts still own windows, layer surfaces, output routing, and lifecycle.
  Do not make consumers hand-compute bounds for buttons, rows, panels, tabs,
  widgets, wells, or chrome. Low-level `apply_regions` / `overlay_layer`
  stay for advanced hosts.
- Optical stacking (`meniscus_material_manager_v1`): record panels, pebbles,
  and raised wells bottom-to-top in paint order; rcomp compounds blur and
  absorption bottom-to-top across overlapping regions. Clients draw one tint
  per layer and never pre-multiply the stack. See
  `agents/meniscus-internals.md` for the full material contract.

## Blur and opaque fallback

- Report `BlurCapability::Supported` only after confirming the compositor
  blurs the window. Unknown, unsupported, `reduced_transparency`,
  `high_contrast`, `power_saver`, and `Preferences::force_opaque` resolve to
  solid/opaque fallbacks. `force_opaque` is the host override when blur is
  advertised but renders badly.

### Tagged overlay regions on tiled subsurfaces

- Visual effects (blur, refraction, absorption, rim light, and shadows) are
  always owned by the compositor. Meniscus does not add a client-side
  `RefractionPaint` fallback to `pressable_frost_panel`.
- When `overlay_split: true` routes `SurfaceTag::Glass` and
  `SurfaceTag::Frost` hints (for example from `window_shell` and
  `pressable_frost_panel`) to `CompositorLayer::Overlay`, the compositor must
  run a per-region backdrop pass (blur and refraction) for explicitly tagged
  regions even on tiled window overlay subsurfaces. It must not blur base
  window text under unrelated transparent areas.
- Current limitation (retblast/rcomp#61): rcomp currently skips
  `self.backdrop(...)` when `tile.is_some()` on tiled window overlay
  subsurfaces. Menus from `pressable_frost_panel` in apps using
  `overlay_split: true` therefore lose blur and refraction under rcomp.
  Fix this in rcomp; do not work around it with a client-side paint fallback.

## wgpu / gpui pin parity

- GPUI and wgpu are pinned from the `meniscus` branch of their forks
  (`retblast/gpui`, `retblast/wgpu`). Read hashes from `meniscus/Cargo.lock`;
  do not copy pins from sibling apps. Verify consumers with
  `scripts/check-pin-parity --repos <dir>...`.
