# Meniscus materials protocol v5

Status: design draft. Supersedes the v4 sketch in rcomp #30 and the
v3 region-list contract in rcomp PR #1. No implementation yet.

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
5. **Graceful fallback.** v1/v2/v3 clients and servers keep working.
   Unknown profiles degrade to tag defaults, never to broken rendering.

## 2. Non-goals

- The client still paints content and one premultiplied tint per layer.
  v5 does not move content rendering into the compositor.
- No per-pixel client shaders. All FX is expressed through profiles.
- No protocol for application-level layout, focus policy, or input.
  The host still owns windows and input regions.

## 3. Versioning and compatibility

`meniscus_material_manager_v1` is bumped to version 5. Servers advertise
the highest version they implement. Clients bind `1..=5`.

| Version | Requests | Notes |
| --- | --- | --- |
| 1 | `set_material` | One rectangle per surface, plain blur. |
| 2 | `cursor_light` event, bevel optics on `set_material` | Global light position, pointer-focused client only. |
| 3 | `clear_regions`, `add_region` (rect + radius + tag) | Ordered region list, double-buffered, 64-entry cap. |
| 4 (planned, rcomp #30) | 4-corner quad per region, surface-local `cursor_light`, animation tags, compositor shadows | Subsumed by v5; v4 requests stay valid where they overlap. |
| 5 | FX profiles, motion profiles, light state, shadow profiles | This document. |

A v5 server accepts v1–v4 requests. A v5 client on a v3 server uses
`add_region` with tag defaults and local rim drawing. A v5 client on a
v2 server uses `set_material` with the largest region only. A v5 client
on a v1 server uses plain blur. Effects degrade; geometry never breaks.

## 4. Core idea: profiles as data

Today the wire carries geometry plus a semantic tag, and the optics are
derived from the tag (`SurfaceTag::optics` in
`core/src/theme/surface_tag.rs`). v5 generalizes this: a client first
registers a **profile**, then regions reference it by id.

```mermaid
flowchart LR
    M[Meniscus tokens] -->|compile at startup / theme change| P[FX profile + motion profile + light profile]
    P -->|set_profile / set_motion_profile / set_light_profile| R[rcomp profile table]
    C[Client paint] -->|add_region rect/quad + profile id + intent| R
    R -->|integrate springs, ease light, Kawase + SDF finish| O[Output frame]
    R -->|cursor_light surface-local + leave| C
```

### 4.1 FX profile

An FX profile describes one material look. Fields:

- `kind`: `glass`, `frost`, `dark-frost`, `droplet`, `panel`, `none`.
- `refraction_px`, `chromatic_fringe`: bevel optics. Glass defaults
  18 px / 0.28, frost 6 px / 0.12 (current `SurfaceTag::optics`).
- `absorption`: Beer–Lambert absorption coefficient for the layer.
  Stacking compounds absorption bottom-to-top.
- `rim_reach`, `halo_radius`, `halo_opacity`, `rim_opacity`,
  `nested_rim_opacity`: lighting response. Defaults come from
  `ControlLighting` (`rim_light_reach` 125 px, `cursor_halo_radius`
  85 px, `cursor_halo` 10%).
- `blur_levels`: `half` for glass, `half+quarter` for frost/dark-frost.
  Preserves distinct per-role pyramid outputs on mixed-role surfaces.

Profiles are keyed by a client-chosen id plus a content hash. Re-sending
an unchanged profile is a no-op. Changing a token in Meniscus re-sends
the profile with a new hash; rcomp swaps it atomically at the next
commit and existing regions pick it up. Table cap: 64 profiles.
Unknown or invalid fields are clamped, not rejected, so a bad profile
cannot break a frame.

### 4.2 Motion profile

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
(`hover_enter`, `hover_leave`, `press`, `release`, `activate`) and a
target quad. rcomp integrates the spring/easing on its own clock and
warps the region's SDF quad accordingly.

### 4.3 Light profile and light state

Lighting is one compositor-owned model per output:

- **Light state (per surface, surface-local):** current light position
  in surface-local logical pixels, plus an explicit `leave` event on
  focus loss or session lock. This replaces the v2 global-position
  event (rcomp #8 gap 5).
- **Light profile:** rest aim, `rim_reach`, `halo_radius`,
  `halo_opacity`, light-travel easing (duration scale `micro` on move,
  `hero` on return to rest, matching `SurfaceLight::follow_output`).
- rcomp draws the rim and halo in the finish pass from the SDF normal,
  so the edge glow follows the tilted quad automatically. The client
  keeps drawing only its static rest highlight as a fallback when no
  v5 server is present.

## 5. Region requests (v5)

`add_region` gains:

- `profile_id`: FX profile to apply. Empty falls back to tag defaults.
- `motion_id`: motion profile for state transitions.
- `quad`: four surface-local corners (top-left, top-right,
  bottom-right, bottom-left) instead of a rect. An axis-aligned rect is
  the degenerate quad, so v3 callers need no change. The SDF, blur
  footprint, and rim light all use the quad, so tilted panels keep
  blur aligned with rendered content.
- `state`: current intent (`idle`, `hover`, `press`, `release`,
  `active`). State changes are events, not per-frame values.

`clear_regions` and the 64-entry cap from v3 carry over unchanged.
Hints remain double-buffered and take effect on the next
`wl_surface.commit`.

## 6. Compositor shadows

Compositor-side SDF shadows for floating and tiled windows, using a
shadow profile sent by the client (offset, sigma, spread, opacity for
focused vs. unfocused states). Skipped for fullscreen windows. This is
the v4 scope item, unchanged, expressed as a profile so Meniscus owns
the numbers and rcomp owns the rasterization. Client shadow margins
are no longer needed when a shadow profile is registered.

## 7. Engine requirements (rcomp side)

1. **One pyramid per output.** Kawase `start`/`down`/`up` passes are
   scissored per region footprint (clustered when footprints overlap),
   never one bounding union over disjoint regions.
2. **Per-role views.** Glass and frost keep separate pyramid views so
   mixed-role surfaces do not overwrite each other's blur level.
3. **Optical stacking.** Overlapping regions compound blur and
   absorption bottom-to-top in paint order, per the existing contract
   in `docs/design-guide.md`.
4. **Backdrop caching.** Filtered tiles are cached keyed by region
   footprint, profile hash, and underlying damage. A frame with no
   damage intersecting a region's footprint reuses the cached tile.
5. **Damage-driven only.** Partial damage is allowed when panels,
   materials, or subsurfaces exist; damage rects are expanded by the
   filter padding of intersecting material regions.
6. **Physics at output rate.** Spring and easing integration runs in
   the compositor's frame loop. Clients send intent, not transforms.

## 8. Preferences and fallback

`SurfaceTag::effective` semantics carry over: `reduced_transparency`,
`high_contrast`, `power_saver`, `force_opaque`, or an unconfirmed
capability resolves blur roles to opaque. The client sends the resolved
preferences with the profile so the server gates optics even if a
stale profile lingers. On a compositor without the protocol, every
call is a no-op and the static tint/rim path stays visible.

## 9. Migration

1. Meniscus: add profile types (`FxProfile`, `MotionProfile`,
   `LightProfile`) derived from existing tokens; compile and send them
   from the GPUI adapter alongside region hints.
2. GPUI: bind `1..=5`; translate `CompositorRegion` into
   `add_region` with quad and profile ids; deliver surface-local
   `cursor_light` events.
3. rcomp: land PR #1 (v3) first, then implement v5 profile table,
   quad SDF, light state, and shadow profiles. Keep v1–v4 paths.
4. Consumers (rterm, rshell, rcode, rweb): no change until the
   adapter sends profiles; existing tag-based rendering continues.

## 10. Open questions

- Profile lifetime: should destroying a surface invalidate its
  profiles, or should profiles be global to the client connection?
  Leaning connection-global (surfaces come and go; themes do not).
- Should `add_region` carry a per-region opacity override, or is
  profile-only sufficient for pressed-state shading? Current
  `press_shade`/`panel_press_shade` tokens suggest a state-dependent
  opacity multiplier on the profile, not a wire override.
- Maximum quad warp: should rcomp reject quads whose aspect ratio
  deviates too far from the rect, or clamp the SDF normal field?
