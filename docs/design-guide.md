# Meniscus Design Guide

This guide maps adopted design rules to the real public APIs in
`meniscus-core` and `meniscus-ui`. Use it when building or porting an R-suite
application (`rshell`, `rterm`, and future apps).

For full architecture and backlog context, see [PLAN.md](../PLAN.md). For font
roles, see [typography.md](typography.md).

## 1. Snapshot and preferences

Build each surface from one resolved `Tokens` snapshot. Do not read files,
query Fontconfig, or sample wallpaper inside a render callback.

```rust
use meniscus_core::theme::{Meniscus, Preferences, Tokens};

let tokens = Tokens::new(Meniscus::default(), Preferences::default());
```

- Resolve a new snapshot when preferences or backdrop inputs change.
- Use ink roles from the same material call that produced the background.
- Load `tokens.toml` overrides with `meniscus_core::theme::manifest`. Keep the
  last valid snapshot on malformed input.
- Respect `reduced_motion`, `high_contrast`, and `reduced_transparency` via
  `Preferences`. All three preserve the underlying action.
- On NixOS, `meniscus_core::policy::Policy` reads `/etc/meniscus/policy.json`
  for `programs.meniscus.reducedMotion`. Hosts opt into applying it.

## 2. Materials

| Material | Use | API (`meniscus_ui::materials`) | Gallery page |
| --- | --- | --- | --- |
| Ambient glass | Persistent bars and status chrome | `bar_background`, `bar_edge`, `bar_inks`, `glass_window_background` | Materials, Buttons |
| Frost | Temporary panels, menus, popovers | `frost_palette`, `set_frost_backdrop`, `FrostDepth` | Materials |
| Paper | Sustained reading, editing, settings cards (coastal limestone / sea-worn sand `#F7F5F0` in light mode) | `paper_card` | Materials, Inputs, Type |
| Dark frost | High-contrast dark overlays and OSDs | `dark_frost_palette` | Materials |
| Utility | Neutral/accented helper buttons on light surfaces | `projective_control`, `resolve_style` | Materials |

Rules:
- Body text must meet `MIN_TEXT_CONTRAST` (4.5:1). Meaningful marks must meet
  `MIN_MARK_CONTRAST` (3.0:1). Use `core::theme::contrast` to compute readable
  opacity over a backdrop range instead of hard-coding alpha.
- When `reduced_transparency` is enabled, `resolve_style` switches to opaque
  fallback fills automatically.
- `high_contrast` replaces subtle edges with explicit borders.
- Never replace a terminal's ANSI/VT content palette with a chrome accent.

## 3. Controls

| Control | Use | API | Gallery page |
| --- | --- | --- | --- |
| River pebble | Toolbar, new-tab, and footer tool buttons | `pebble::button` | Buttons |
| Droplet | Primary, neutral, and destructive actions | `controls::droplet_button`, `controls::droplet_button_with_icon`, `controls::Tone` | Buttons, footer |
| Ghost | Quiet secondary action clear at rest | `controls::ghost`, `controls::projective_ghost` | Buttons |
| Segmented group | Small exclusive view or mode switch | `controls::segmented` | Header nav |
| Toggle / switch | Persistent boolean preference | `controls::switch`, `controls::projective_toggle`, `controls::toggled` | Appearance |
| Text field | Single-line editable input | `controls::field` | Inputs |
| Slider / ranged slider | Numeric value with drag and keyboard input | `controls::slider`, `controls::ranged_slider` | Inputs |
| Level well / indicator | Framed numeric readout and live bar | `controls::level_well`, `controls::level_indicator` | Inputs |
| Tab / coupled panel | Tab strip items linked to their content panel | `tab::TabPress`, `tab::tab_item`, `tab::tab_panel` | Tabs |

### Tabs (coupled press & close isolation)
- **Coupled press:** Create one `tab::TabPress::default()` handle per tab and
  pass clones to both `tab::tab_item` and its paired `tab::tab_panel`. Pressing
  or dragging anywhere on the tab face recedes and tilts the tab from the
  pointer's interaction point and drives a shallower coupled projection on the
  panel (`tab::panel_press_params`).
- **Close isolation:** When `on_close` is provided, the inner close (`×`) button
  gets its own `Role::Button`, accessible label, and stable id
  (`"{tab_id}-close"`). It blocks the tab's press via `block_panel_press` and
  stops propagation on left `mouse_down` and `click`, so closing a tab never
  selects it or depresses the tab or its panel.
- **Accessibility & motion:** `tab_item` sets `Role::Tab`, `aria_label`,
  `aria_toggled`, `focusable`, `tab_index(0)`, and `controls::focus_ring`.
  Both `tab_item` and `tab_panel` skip projective warping when `reduced_motion`
  or `high_contrast` is enabled while keeping layout and hit targets unchanged.
- **Downstream usage (`rterm`, `rcode`):** Store a `TabPress` alongside each
  tab model entry, render the tab strip entry with `tab::tab_item`, and wrap the
  active tab's content view with `tab::tab_panel(&content, &tab.press, &tokens)`.

### Control invariants
- **River pebble vs. Droplet:** River pebble (`pebble::button`) is clear at rest
  with inset selection and accent-tinted hover/press light. Use it for toolbar
  and footer tools. Droplet (`controls::droplet_button`) is a filled pill with
  `Tone::Neutral`, `Tone::Accent`, or `Tone::Danger`. Use it for primary or
  destructive actions.
- **Stable hit target:** Pressure transforms the projected face inside its
  outer bounds. A press must not shrink or shift the hit target, and must not
  move the parent surface.
- **Focus vs. selection:** Keep keyboard focus rings (`controls::focus_ring`,
  `controls::droplet_focus`) visually distinct from selected state. Reserve
  room for the outermost ring with `controls::ring_room` near clipped edges.
- **Accessibility:** Give every interactive control a `Role`, an accessible
  label, and state (`aria_toggled` via `controls::toggled`, or disabled state).
- **Reduced motion:** Stop transitions and projective tilt when
  `Preferences::reduced_motion` is true. Keep the click/key action identical.
- **Idle cost:** Do not request animation frames at rest.

## 4. Typography

Resolve the four system roles once at startup using
`meniscus_ui::fonts::FontPreferences::default().resolve_fontconfig()` and store
the result with `cx.set_global(families)`.

- Read the interface font with `materials::ui_font(cx)`.
- Use `materials::tabular_numbers()` for changing readouts such as percentages,
  counts, and slider values.
- See [typography.md](typography.md) for content-font override rules in
  terminals, editors, and browsers.

## 5. Porting checklist for `rshell` and `rterm`

Before migrating a component in a consuming app:

1. **Keep domain ownership in the app.**
   - `rshell` keeps compositor IPC, output selection, wallpaper sampling,
     layer-surface blur/input regions, socket CLI, and settings persistence.
   - `rterm` keeps VT/ANSI colors, PTY lifecycle, cell metrics, pane layout,
     keybindings, selection, and scrollback.
2. **Add the matching GPUI `[patch.crates-io]` block** in the consumer's root
   `Cargo.toml` (see [README.md](../README.md#using-meniscus-in-another-crate)).
   Verify there is only one `gpui-pre` version in `cargo tree -d -p gpui-pre`.
3. **Replace one control family at a time.** Do not copy `controls.rs`,
   `materials.rs`, or `pebble.rs` back into the app.
4. **Match existing tests and captures.** Compare before/after screenshots at
   1×, 4/3× (`1920 × 1200`), and 5/3× (`2560 × 1600`) in an isolated headless
   session before deleting the old implementation.

## Shared primitives and compositor tags

Use the shared primitives in `meniscus-ui` instead of local copies:

- **Buttons (`meniscus_ui::button`):** `button` and `icon_button` wrap
  `controls::projective_ghost` and `controls::projective_press` so header,
  toolbar, and statusbar buttons share the same focus ring, lighting, tilt, and
  press physics.
- **Tabs (`meniscus_ui::tab`):** `tab_item` clips its own content with
  `.min_w_0().overflow_hidden()`. `tab_label` ellipsizes overflowing text.
  `tab_strip` clips the strip and attaches `on_drag_start` only to the empty
  spacer `div().flex_1().min_w_0()`, never to an overlay behind the tabs.
- **Emerging frost panels (`meniscus_ui::panel`):** `frost_panel` keeps the
  same resolved translucent frost RGB throughout `0.0..=1.0` via
  `emerge_frost_fill` and clips content with `.overflow_hidden()`. Under
  `reduced_motion`, `emerge_progress` snaps to `1.0`.
- **Compositor blur tags (`meniscus_core::theme::SurfaceTag`):** Attach a
  stable role tag (`None`, `Glass`, `Frost`, `DarkFrost`, `Paper`) instead of
  hand-rolling blur per widget. `as_str()` returns the wire identifier
  (`"none"`, `"glass"`, `"frost"`, `"dark-frost"`, `"paper"`).
  `effective(preferences)` downgrades blur tags to `SurfaceTag::None` when
  `reduced_transparency` or `power_saver` is enabled.
- **Layered preference overlay (`meniscus_core::policy::PreferenceOverlay`):**
  Resolve boolean preferences in order `EnforcedPolicy > Preview > UserOverride
  > ManagedDefault > BuiltIn`. Store only user overrides in a sparse JSON file
  with `save_atomic`. Call `revert_reduced_motion` to fall back to the newest
  managed default or built-in value.

## Tactile sea-glass, global cursor light, and optics

The goal is a tactile UI that invites touch while preserving crisp readability
and stable hit targets.

- **Decouple face from hit target:** Projective press transforms only the
  visual face (`depth`, `tilt`, `recede`). Layout boxes and pointer bounds stay
  stationary.
- **Sea-glass stone pebbles (buttons and inputs):** Replace glossy,
  high-saturation "candy" highlights with a broad matte sheen and a radial
  opacity gradient—denser in the center for readable text (4.5:1+), tapering
  slightly translucent at the rounded rim. Use muted mineral tones (`Slate`,
  `Ocean`, `Sage`, `Amber`, `Rose`, `Plum`, `Graphite`).
- **Recessed paper motif:** Reading and editing surfaces use opaque coastal
  limestone / sea-worn sand (`#F7F5F0` in light mode) or matte dark slate (dark
  mode). Floating composers sit on subtle `Frost` and hold a recessed sea-glass
  input well.
- **Optical clear pebbles and global cursor light:** Borderless toolbar buttons
  stay optically clear at rest instead of showing dark hover boxes. One global
  cursor-light position owned by `rcomp` sweeps seamlessly across windows so
  passing the pointer catches the rim and reveals the pebble. Keyboard focus
  and `reduced_motion` reveal the same rim and fill without pointer motion.
- **Edge refraction and chromatic fringe:** Sample the blurred backdrop with a
  single UV displacement along the rounded-rect edge normal inside a thin bevel
  band, keeping the center undistorted. Add subtle per-channel RGB scale
  dispersion at the bevel for warm/cool optical fringing. Gate both off on
  opaque `Paper`, `reduced_transparency`, and `power_saver`.
- **Interactive mock:** Reference implementation lives in
  [docs/mocks/tactile-pebble.html](mocks/tactile-pebble.html) (includes the
  draggable glass-pebble refraction lab, `Refraction` and `Chromatic fringe`
  sliders, seven-tone sea-glass palette, optical pebbles, and chat composer).

## Native-first suite philosophy

Treat applications from other desktop environments (for example GNOME or KDE)
as temporary placeholders. Long term, every application in the suite should be
built on Meniscus frameworks so visuals, physics, accessibility, and compositor
effects remain cohesive across the entire desktop.
