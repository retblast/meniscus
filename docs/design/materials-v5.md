# Meniscus materials protocol v5

Status: design, decisions locked 2026-12-26. Supersedes the v4 sketch
in rcomp #30 (v4 is skipped: the R-suite consumers are staging work
on the main branches, so no v4 compatibility layer is needed). No
implementation yet.

## 1. Goals

1. **Meniscus defines looks, rcomp applies them.** UI libraries own the
   visual language: tags, lighting, motion, shadows. The compositor owns
   the expensive, centralized execution: backdrop sampling, blur,
   refraction, absorption, rim light, springs, and shadows.
2. **rcomp stays agnostic.** Changing a UI look must not require a
   compositor change. Looks arrive as named, versioned data profiles.
   rcomp implements one generic engine and one generic lighting model.
3. **Physics and lighting are compositor state, not client frames.**
   Clients send intent (hover, press, release, geometry, target light
   aim). rcomp integrates springs and easing at output refresh rate.
   No client animation loops are needed for compositor effects.
4. **Centralized presentation.** One Kawase pyramid, one finish pass
   per output, backdrop tiles cached by footprint. Damage drives work.
   This closes the full-repaint cost in rcomp #9.
5. **Graceful fallback.** v1–v3 clients and servers keep working.
   Unknown profiles degrade to tag defaults, never to broken rendering.

## 2. The shader question (decided)

Client-supplied shaders are **not** part of v5. The compositor owns a
fixed, generic effect engine (Kawase pyramid, SDF quad, refraction,
rim light, spring integrator). Meniscus expresses looks as data
profiles over that engine's primitives. This keeps rcomp hand-optimizable
(one engine, one finish pass, cacheable tiles) and keeps UI libraries
free to restyle by changing profile parameters. A new *primitive*
(e.g. a new dispersion model) is a compositor change; a new *look* is
not. Shader packs may be revisited in a later version, behind a
whitelist, only if the primitive vocabulary proves insufficient.

## 3. The contract (decided: tight R-suite coupling)

Meniscus, the GPUI fork, and rcomp are one stack for this protocol.
The protocol XML is the single source of truth, hosted in this repo
(`docs/design/meniscus-material-manager.xml`); GPUI and rcomp generate
bindings from it. The header marks the canonical copy and the append-only
rule, and `scripts/check-protocol-sync` (run in CI) compares the wire
definitions of the gpui and rcomp copies with it, so a reordered or inserted
event fails the build instead of shifting opcodes silently. There is no
separate "generic" consumer contract for
materials: non-R-suite clients use v1 `set_material` or the standard
`ext_background_effect` protocol and get plain blur only. Version
negotiation is the advertised interface version (bind `1..=5`); no
feature-flag event is needed because every version's request set is
fixed.

## 4. Versioning and compatibility

`meniscus_material_manager_v1` is bumped to version 5.

| Version | Requests | Notes |
| --- | --- | --- |
| 1 | `set_material` | One rectangle per surface, plain blur. |
| 2 | `cursor_light` event, bevel optics on `set_material` | Global light position, pointer-focused client only. |
| 3 | `clear_regions`, `add_region` (rect + radius + tag) | Ordered region list, double-buffered, 64-entry cap. |
| 5 | FX profiles, motion profiles, light state, shadow profiles, quads | This document. (No v4.) |

A v5 server accepts v1–v3 requests. A v5 client on a v3 server uses
`add_region` with tag defaults and local rim drawing. A v5 client on a
v2 server uses `set_material` with the largest region only. A v5 client
on a v1 server uses plain blur. Effects degrade; geometry never breaks.

## 5. Core idea: profiles as data

Today the wire carries geometry plus a semantic tag, and the optics are
derived from the tag (`SurfaceTag::optics` in
`core/src/theme/surface_tag.rs`). v5 generalizes this: a client first
registers a **profile**, then regions reference it by id.

```mermaid
flowchart LR
    M[Meniscus tokens] -->|compile at startup / theme change| P[FX profile + motion profile + shadow profile]
    P -->|set_profile / set_motion_profile / set_shadow_profile| R[rcomp profile table]
    C[Client paint] -->|add_managed_region quad + radius + profile ids + intent| R
    R -->|integrate springs, ease light, Kawase + SDF finish| O[Output frame]
    R -->|cursor_light surface-local + leave| C
```

### 5.1 FX profile

An FX profile describes one material look, including its light aim and
travel durations (folded in from the earlier separate light profile so
there is no duplication or precedence ambiguity for `rim_reach`,
`halo_radius`, and `halo_opacity`). Fields:

- `kind`: `material_kind` enum (`none`, `glass`, `frost`, `dark_frost`,
  `droplet`, `panel`).
- `refraction_px`, `chromatic_fringe`: bevel optics. Glass defaults
  18 px / 0.28, frost 6 px / 0.12 (current `SurfaceTag::optics`).
- `absorption`: Beer–Lambert absorption coefficient for the layer.
  Stacking compounds absorption bottom-to-top (see §7.3).
- `press_shade`: state-dependent opacity multiplier applied when the
  region is pressed (see §16).
- `rest_x`, `rest_y`: rest aim as normalized coordinates (`0..1` within
  the region). Interactive cursor-light rest aim defaults to
  `[0.15, 0.0]` (`SurfaceLight::REST_LIGHT` in `ui/src/theme/materials.rs`);
  static/resting sea-glass faces default to `[0.30, 0.10]`
  (`SEA_GLASS_REST_LIGHT` in `ui/src/theme/materials.rs`).
- `rim_reach`, `halo_radius`, `halo_opacity`, `rim_opacity`,
  `nested_rim_opacity`: lighting response. Defaults come from
  `ControlLighting` (`rim_light_reach` 125 px, `cursor_halo_radius`
  85 px, `cursor_halo` 10%).
  Soft-pebble lighting parameters (matching issue #56) derive from
  `ui/src/theme/optics.rs`:
  - **Band ratio:** `sea_glass_rim_band(material, geometry)` scales the
    bevel rim width with material roughness and control geometry.
  - **Specular exponent / roll-off:** `soft_light_reach(material, w, h)`
    and `soft_light_alpha(material)` widen the lobe and reduce peak
    opacity as roughness increases (0.15 peak at baseline roughness).
  - **Opposite-side bevel weight:** `glass.rim.dark` shades the side
    opposite the resting or active light vector so raised pebbles keep
    clear directional depth without harsh outlines.
- `move_duration_ms`, `rest_duration_ms`: light-travel easing durations
  (duration scale `micro` on move, `hero` on return to rest, matching
  `SurfaceLight::follow_output`).
- `blur_levels`: `blur_levels` enum (`none`, `half`, `half_and_quarter`).
  Use `half` for glass and `half_and_quarter` for frost/dark-frost to
  preserve distinct per-role pyramid outputs on mixed-role surfaces.
- `prefs`: `profile_prefs` bitfield (`reduced_motion`, `high_contrast`,
  `reduced_transparency`, `power_saver`, `force_opaque`). The server
  gates optics on these even if a stale profile lingers.
- `compositor_owned`: `1` when the compositor applies tilt, press
  physics, and rim light for managed overlay regions using this
  profile, or `0` when the client draws them locally (see §15).

Profiles are immutable by content hash. Re-sending an unchanged
profile is a no-op. Changing a token re-sends the profile under a new
id+hash; regions pick it up only when the client re-sends
`add_managed_region` referencing the new id. This makes updates atomic
by construction: there is no in-place mutation to race with commits.
Table cap: 64 profiles per client connection. Profile lifetime is
connection-global: surfaces come and go, themes do not. Destroying a
surface invalidates its regions, never its profiles.

### 5.2 Motion profile

A motion profile describes how a region moves between states. It is
derived from `core/src/theme/motion.rs` tokens and sent as data:

- `duration_ms`: from the duration scale (micro 90, small 160,
  medium 260, large 420, hero 600).
- Curve: `cubic_bezier(x1, y1, x2, y2)`, `overshoot(k)`, or
  `spring(omega, damping)`. The press-release spring defaults to
  omega 13 rad/s, damping 5.5 /s.
- `reduced_motion`: when true, all durations collapse to the 120 ms
  reduced crossfade and springs become critically damped.

Clients never send per-frame transforms. They send intent events
(`hover_enter`, `hover_leave`, `press`, `release`, `activate`) with a
monotonic timestamp, plus the target quad. rcomp integrates the
spring/easing from that timestamp on its own clock. The client uses
the same motion profile for its own content transform, so content and
backdrop stay in sync without the compositor driving content.

### 5.3 Light state (configured in FX profile)

Lighting is one compositor-owned model per output:

- **Light state (per surface, surface-local):** current light position
  in surface-local logical pixels, plus an explicit `leave` event on
  focus loss or session lock. This replaces the v2 global-position
  event (rcomp #8 gap 5).
- **Light parameters (in `set_profile`):** rest aim (`rest_x`,
  `rest_y`, default `[0.15, 0.0]`, matching `SurfaceLight::REST_LIGHT`),
  `rim_reach`, `halo_radius`, `halo_opacity`, and light-travel easing
  (`move_duration_ms` / `rest_duration_ms`, duration scale `micro` on
  move, `hero` on return to rest, matching
  `SurfaceLight::follow_output`). These live on the FX profile (§5.1)
  rather than a separate `set_light_profile` request.
- **Incident anchoring:** on `press`, the light anchor freezes at the
  press point for the duration of the press (matching
  `SurfaceLight::incident`); on `release` it eases back to rest.
- **Non-pointer input:** touch and keyboard do not move the light; it
  stays at rest aim and the halo stays hidden. Light is a pointer
  affordance only.
- rcomp draws the rim and halo in the finish pass from the SDF normal,
  so the edge glow follows the tilted quad automatically. The client
  keeps drawing only its static rest highlight as a fallback when no
  v5 server is present.

## 6. Region requests (v5)

v5 adds `add_managed_region`, which extends the v3 region model with:

- `region_id`: stable, client-chosen identifier that persists across
  commits for the life of the widget.
- `quad`: four surface-local corners (top-left, top-right,
  bottom-right, bottom-left) instead of a rect. An axis-aligned rect
  is the degenerate quad, so v3 callers using `add_region` need no
  change. The SDF, blur footprint, and rim light all use the quad, so
  tilted panels keep blur aligned with rendered content.
- `radius`: corner radius in surface-local logical pixels, clamped by
  the compositor to half the shorter side.
- `clip_rect` (`clip_x`, `clip_y`, `clip_w`, `clip_h`): optional
  surface-local clip rectangle in logical pixels (`add_managed_region_v6`,
  `since="6"`). Nonpositive `clip_w` or `clip_h` means clipped only to
  the target surface.
- `z_order`: explicit integer elevation/layer index controlling
  compositing order (`add_managed_region_v6`, `since="6"`; higher
  values composite above lower values).
- `profile_id`: FX profile to apply (includes light aim and travel
  durations). Empty falls back to tag defaults.
- `motion_id`: motion profile for state transitions.
- `shadow_id`: optional shadow profile.

Version 6 preserves `add_managed_region` (`since="5"`) with its
original wire signature for compatibility with v5 servers (such as
`rcomp` PR #38). v6 clients send `add_managed_region_v6`.

**Batched commits and idle no-op:** clients batch all
`add_managed_region_v6` (or `add_managed_region`) and `set_intent`
updates for a frame before a single `wl_surface.commit`, so menus and
dense popovers do not emit N separate commits. Unchanged idle frames
emit zero protocol requests.

**Content vs. backdrop (superseded by §15):** the compositor never
warps base-layer content (terminal grids, web views). It *does* warp
overlay-layer regions (see §15): the client renders managed widgets
flat on the overlay subsurface and the compositor applies the tilt
warp, blur, and rim light. The client no longer runs tilt animation
loops for managed regions.

`clear_regions` and the 64-entry cap from v3 carry over unchanged.
Hints remain double-buffered and take effect on the next
`wl_surface.commit`. Intent events take effect at the next commit and
persist until the next intent or surface destroy. A resize or move is
handled by the client re-sending the quad on the next commit; the
server does not infer geometry.

**Managed regions (identity).** Each region carries a stable,
client-chosen `region_id` that persists across commits for the life of
the widget. This is what lets the compositor own per-region state:
spring velocity, light anchor, backdrop cache key, and intent history.
Without an id, every commit would reset physics. The compositor never
owns content pixels for a managed region: it samples only the
backdrop below the region's layer (the base surface when the region
sits on an overlay subsurface, per the Wayland parent chain) and
composites its effect above the client's own tint and content. The
client remains responsible for content, hit testing, and input
regions; the compositor remains responsible for blur, refraction,
rim light, and shadows on the region's shape.

## 7. Engine requirements (rcomp side)

1. **One pyramid per output.** Kawase `start`/`down`/`up` passes are
   scissored per region footprint (clustered when footprints overlap),
   never one bounding union over disjoint regions.
2. **Per-role views.** Glass and frost keep separate pyramid views so
   mixed-role surfaces do not overwrite each other's blur level.
3. **Optical stacking.** Overlapping regions compound bottom-to-top
   in paint order, per the existing contract in `docs/design-guide.md`.
   Each layer samples the pyramid at its own `blur_levels` view and
   attenuates the accumulated stack by transmittance
   `T = exp(-absorption * layer_depth)`, where `layer_depth` is 1.0 for
   the outermost layer and increases by 0.5 per overlapping layer above
   it. Stack transmittance is the product of layer transmittances.
   This replaces the binary `nested_boost` heuristic in PR #1.
4. **Backdrop caching.** Filtered tiles are cached keyed by region
   footprint, profile hash, and underlying damage. A frame with no
   damage intersecting a region's footprint reuses the cached tile.
5. **Damage-driven only.** Partial damage is allowed when panels,
   materials, or subsurfaces exist; damage rects are expanded by the
   filter padding of intersecting material regions.
6. **Physics at output rate.** Spring and easing integration runs in
   the compositor's frame loop. Clients send intent, not transforms.

### 7.1 Scale

Geometry is in surface-local logical units, converted by the surface's
current fractional scale (1/120 units, as in `rcomp/src/scale.rs`).
The R-suite renders UI natively at the display's preferred fractional
scale (rcomp defaults: 200/120 for CRT/HDMI, 160/120 for panels);
no 96 or 72 dpi assumption exists anywhere in the path. Non-R-suite
clients keep using `wp_fractional_scale` / `wp_viewport` exactly as
today. Quads are clipped to the surface, not to the output; a region
crossing an output boundary is rendered per output by clipping the
quad to each output's intersection with the surface.

## 8. Compositor shadows

Compositor-side SDF shadows for floating and tiled windows, and for
per-element/button contact shadows when referenced by a managed
region's `shadow_id`, using a shadow profile sent by the client:

- `offset_x`, `offset_y`, `sigma` (blur radius), `spread`
- `color`: RGB hex string of the form `#rrggbb`. Colored shadows are
  supported: the theme's shadow color is data in the profile, not a
  compositor constant.
- `focused_opacity`, `unfocused_opacity`: opacity values for focused
  and unfocused states.
- Focus transitions ease between focused and unfocused values over
  the motion profile's `small` duration.
- Skipped for fullscreen windows and for layer surfaces that request
  no shadow profile. Client shadow margins are no longer needed when
  a shadow profile is registered.

## 9. Validation (decided: two layers)

The UI library enforces design ranges when compiling profiles; the
server enforces hard safety limits and clamps anything outside them
so a bad profile cannot break a frame:

| Field | Server safety limit |
| --- | --- |
| `refraction_px` | 0..=64 |
| `chromatic_fringe` | 0..=1 |
| `absorption` | 0..=4 |
| `rim_reach`, `halo_radius` | 0..=512 |
| opacities | 0..=1 |
| `omega` | 0..=60 rad/s |
| `damping` | 0.1..=60 /s (always positive: integrator stability) |
| `duration_ms` | 0..=2000 |
| quad corners | finite; radius clamped to half the shorter side |

## 10. Preferences and fallback

`SurfaceTag::effective` semantics carry over: `reduced_transparency`,
`high_contrast`, `power_saver`, `force_opaque`, or an unconfirmed
capability resolves blur roles to opaque. Preferences travel inside
the profile (§5.1) so a stale profile cannot keep optics alive after
a preference change. On a compositor without the protocol, every
call is a no-op and the static tint/rim path stays visible.

## 10.1 Zero corner-artifact invariant

- **Canonical window/container radius.** `Meniscus::radii.container`
  is the single canonical radius for compositor-rounded windows and
  Meniscus containers and panels. `radii.window()` is its alias.
- **Compositor rim-glint tokens.** `WindowRim` carries `width_px`,
  `opacity`, `reach_px`, and `color`. Its opacity is gated off under
  `reduced_transparency`, `power_saver`, and `high_contrast`.
- **Antialiased SDF coverage.** Compositor passes (`blit.wgsl`,
  `kawase.wgsl`, `rim.wgsl`) and Meniscus/GPUI rounded corners must
  use `rounded_box_sdf` coverage: discard outside `dist >= 0.5`, and
  apply premultiplied `cov = clamp(0.5 - dist, 0.0, 1.0)` across the
  1 px AA band. Rounded corners must show no jagged pixels, dark
  halos, or unclipped CSD fringes.

## 11. Testing (decided: complete, graphical)

- **Unit:** profile hash stability, clamp table, spring convergence,
  stacking transmittance math, quad SDF coverage (extend PR #25's
  readback tests).
- **KMS guest:** `RCOMP_TEST_MATERIAL=1 scripts/test-kms` extended to
  v5: multi-region, quad tilt, light leave/clear, shadow profile
  focused/unfocused, high-contrast and reduced-motion gates, mixed
  roles.
- **Local instances:** disposable compositor with isolated `$HOME`
  for rterm/rshell visual checks against `docs/design/` references,
  including a VM with physical-GPU KMS before any release claim.
- **CI gate:** `scripts/check` (fmt, clippy `-D warnings`, tests) on
  every change; graphical checks are manual-but-required per PR, as
  with PR #1.

## 12. Performance (decided: iterative, quality-preserving)

No optimization may reduce blur quality, stacking accuracy, or light
response. Work proceeds as measured iterations against #9: per-region
scissoring, per-role views, backdrop caching, damage-driven
composition, then physics integration cost. Each iteration lands with
its measurement (frame time, pyramid memory, readback pixel diffs)
in the PR description. Quality gates: pixel-identical output for
unchanged scenes before and after each optimization.

## 13. Cost model (why centralize, and when it actually wins)

Centralizing FX does not eliminate client rendering: the client still
paints content and one tint per layer in its existing wgpu pass.
What moves to the compositor is the expensive part — Kawase pyramids,
SDF refraction, rim light, and shadows — which the compositor can
cache by footprint and profile hash and skip on undamaged frames.
Today (rcomp #9) the compositor re-blurs everything every frame, so
centralization alone is a loss; the win comes only from the caching
and damage work in §7. The client-side saving is real but narrower:
no per-frame animation loops for glow/tilt (intent events instead),
and no local blur passes. If a future version wants the compositor to
drive content transforms, that is a different protocol (the
compositor would need layout and input ownership); v5 deliberately
stops at FX over declared regions.

## 14. Migration

1. Meniscus: add profile types (`FxProfile`, `MotionProfile`,
   `ShadowProfile`) derived from existing tokens; publish
   `docs/design/meniscus-material-manager.xml`.
2. GPUI: bind `1..=5`, generate from the XML, translate
   `CompositorRegion` into `add_managed_region` with quad, radius, and
   profile ids; deliver surface-local `cursor_light` events.
3. rcomp: land PR #1 (v3) first, then implement the v5 profile table,
   quad SDF, light state, and shadow profiles. Keep v1–v3 paths.
4. Consumers (rterm, rshell, rcode, rweb): no change until the
   adapter sends profiles; existing tag-based rendering continues.

## 15. Compositor-driven widget animation (decided)

The compositor animates managed widgets on the overlay layer. This is
the point of the design: a browser toolbar button drawn by the client
on the overlay above a web view (e.g. Ladybird in rweb) gets its
tilt, press physics, and rim light applied by rcomp, on top of the
web content, without the client animating anything.

**Mechanics.** GPUI renders the overlay subsurface with a second
renderer; managed widgets are drawn flat (rest pose, no local tilt,
no local rim/glow). The client declares each widget once as a
managed region (§6, `region_id` + `profile_id` + `motion_id`) and
sends intent events. rcomp integrates the motion profile's spring on
its own clock, computes the warped quad, and warps that subrect of
the overlay buffer in the scanout pass, applying backdrop blur and
rim light in the same pass.

**Prerequisites.** This requires zero-copy DMA-BUF import of the
overlay surface in rcomp (rcomp #9 item 4). The current CPU readback
path in PR #1's `subsurface.rs` is too slow for per-frame warping.
Warping is overlay-only: base-layer content (web views, terminal
grids, editors) is never resampled.

**Input stays fixed.** Meniscus already guarantees a stable hit target
while a face tilts (`pebble::attach_face` keeps the outer hit target
fixed). The warp is purely visual; pointer hit testing uses the
unwarped rect and events go to the client exactly as today. The
compositor needs no input mapping for warped shapes.

**Fallback.** On a server without v5, or with the split disabled,
the client draws tilt and rim locally as it does today
(`pebble::attach_face`, `SurfaceLight`). The profile carries a
`compositor_owned` flag so the client knows which path is active.

## 16. Resolved questions (from the earlier draft)

- Profile lifetime: connection-global (§5.1).
- Pressed-state shading: state-dependent opacity multiplier on the
  profile, not a wire override (§5.1, `press_shade`).
- Quad warp limits: server clamps radius and rejects non-finite
  corners; aspect deviation is not rejected, the SDF normal field is
  computed from the quad as given (§9).

## 17. Adaptive backdrop contrast (v7)

`meniscus_material_manager_v1` version 7 adds the optional
`region_backdrop_tone` event so the compositor can report coarse
backdrop tone per managed region without blocking presentation.

- **GPU sampling (B+C hybrid):** a tiny fragment pass samples the
  coarsest Kawase mip for each managed region into a 2-slot async ring
  buffer read back on the next frame. This avoids flip stalls and
  requires no full-resolution readback.
- **Quantization and hysteresis:** `luma`, `spread`, and `chroma` use
  the `0..=1000` wire range; `hue` uses `0..=359` (meaningful only when
  `chroma > 0`). Compositors suppress events whose delta is below `50`
  or that arrive within the `150 ms` settle cooldown, except when
  `|delta| >= 250` (jump bypass). Clients apply a default `0.42` /
  `0.58` luma deadband when switching ink polarity.
- **Color data:** average hue and chroma are computed in Cartesian
  space `(c * cos(h), c * sin(h))` to avoid wraparound discontinuity
  at `359` / `0` degrees.
- **Transitions:** scrim and tint fades run for `180 ms`; ink polarity
  flips/crossfades run for `80-120 ms`. Under `reduced_motion`,
  transitions snap immediately.
- **Accessibility and power fallbacks:** adaptive scrim is disabled
  when `reduced_transparency`, `high_contrast`, or `power_saver` is
  active.
- **Implementation status:** `rcomp` emits v7 `region_backdrop_tone`
  events as of `retblast/rcomp@f4b794f` (including circular hue delta
  when both samples have `chroma > 0` and emitting on polarity flips
  once the `150 ms` cooldown has elapsed). `retblast/gpui@25830eae` binds
  `meniscus_material_manager_v1` at `1..=7` and exposes
  `Window::backdrop_tone` / `Window::observe_backdrop_tone`. Remaining
  check: end-to-end testing with a live `rcomp` and Intel Iris Xe
  `render_pct` measurement.
