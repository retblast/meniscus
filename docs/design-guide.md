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
| Pebble | The only button style: clear toolbar tools, or filled custom actions | `button::button`, `button::icon_button`, `button::styled`, `pebble::button` | Buttons |
| Filled action | Primary, neutral, and destructive pebble actions | `button::styled`, `button::droplet`, `button::droplet_with_icon`, `button::Tone` | Buttons, footer |
| Row / list item | Selectable launcher, clipboard, settings, menu and dock entry | `row::Row` | Panels |
| Icon | Semantic Lucide icon tinted by the resolved ink | `icons::IconName`, `icons::icon`, `icons::sized_icon` | Overlays |
| Segmented group | Small exclusive view or mode switch | `controls::segmented` (matte sea-glass hover & sliding pill) | Header nav |
| Toggle / switch | Persistent boolean preference | `toggle::row`, `controls::switch`, `controls::toggled` | Appearance |
| Text input | Single-line editable input with real focus, Backspace, paste, clear and mask | `text_input::InputState`, `text_input::Input`, `controls::field` | Inputs |
| Slider / ranged slider | Numeric value with drag and keyboard input | `slider::slider`, `slider::ranged_slider` | Inputs |
| Level well / indicator | Framed numeric readout and live bar | `level::well`, `level::indicator`, `level::loading_bar` | Inputs |
| Unified folder tab | Single-sheet active ear + panel with shared press physics and isolated close | `tab::tab_folder`, `tab::TabFolderEntry` (legacy: `tab::tab_item`, `tab::tab_panel`) | Tabs |
| Pressable frost panel | Translucent emerging card with panel press physics and selectable rows | `panel::pressable_frost_panel`, `panel::frost_panel` | Panels |

### Tabs (unified folder sheet & close isolation)
- **Unified folder sheet:** Use `tab::tab_folder` with `tab::TabFolderEntry` items.
  The active tab ear and content panel share one continuous `folder_outline`
  polygon, outer border, drop shadow, and projective press layer, so pressing
  either the ear or empty panel space moves the entire sheet around one pivot
  with no seam split. Inactive tabs stay clear at rest and reveal matte
  sea-glass on hover.
- **Coupled legacy API:** `tab::TabPress`, `tab::tab_item`, and `tab::tab_panel`
  remain available for consumers that lay out the tab strip separately from the
  content area.
- **Close isolation:** When `on_close` is provided, the inner close (`×`) button
  gets its own `Role::Button`, accessible label, and stable id
  (`"{tab_id}-close"`). It blocks the sheet's press via `block_panel_press` and
  stops propagation on left `mouse_down` and `click`, so closing a tab never
  selects it or depresses the folder sheet.
- **Accessibility & motion:** Tabs set `Role::Tab`, `aria_label`,
  `aria_toggled`, `focusable`, `tab_index(0)`, and `controls::focus_ring`.
  Projective warping is skipped when `reduced_motion` or `high_contrast` is
  enabled while keeping layout and hit targets unchanged.

### Sea-glass rows and switchers
- `controls::segmented` uses matte sea-glass hover/press faces on unselected
  choices and a sea-glass vertical gradient with a white rim on the sliding
  selected pill.
- `row::Row` and `toggle::row` use a calm sea-glass row painter (clear at rest, light mineral film with a hairline edge
  and top sheen on hover, subtle deepened face on press, and settled matte
  sea-glass stone when selected). Avoid interpolating from transparent black or
  painting a hard spotlight on flat rows.

### Control invariants
- **One pebble button:** Every button uses `pebble::button` and the same press
  physics. `button::button`/`icon_button` are clear; `button::styled` customizes
  fill and text colour; `button::droplet` is the filled-action convenience for
  `Tone::Neutral`, `Tone::Accent` or `Tone::Danger`. Do not add another button
  shape.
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

## Compositor region hints and nested pebbles

Meniscus exposes **feature-agnostic region hints** for compositor-owned effects. A surface submits `SurfaceRegion { x, y, width, height, radius, tag }` values in logical surface pixels. The `tag` is the semantic material role (`SurfaceTag`); the request does not name a blur or shader. The compositor decides what special treatment to apply, and may batch all regions on an output into one pass. A pill pebble uses `SurfaceRegion::pebble(...)`, whose radius is half its height. `SurfaceRegion::clipped` clamps the region to the surface and clamps the radius to half the shorter side.

### Stacked pebbles rule

The earlier "never stack glass on glass" rule is replaced for pebble chrome:

- **The chrome is a large pebble and buttons are smaller pebbles.** A toolbar/panel glass face may host pebble buttons on top. It is a single material stack, not a separate ad-hoc shader per control.
- **One blur source per output.** The compositor uses the raw backdrop behind the window/layer for the chrome region and for nested pebbles. A nested pebble requests stronger bevel refraction, chromatic fringe and rim/pointer light over that same source; it must not apply a second blur to the already-blurred chrome. If stronger blur is truly needed, the compositor computes one combined kernel from the raw source.
- **No double tint or saturation.** The client draws only the tint and content for each region; the compositor applies optics once. Contrast is checked on the composed tint, and `reduced_transparency`, `high_contrast` and `power_saver` still disable the compositor effect and use solid fallbacks.
- **App-internal content requires a layer split.** Rcomp only sees what is below a surface. For pebbles refracting an app's own artwork or cards, the app places content on a base layer and pebble/chrome on a transparent overlay layer and submits region hints for the overlay. Region hints still describe only geometry and semantic tag; the compositor owns the effect implementation.

### Meniscus GPUI adapter

`meniscus_ui::compositor` bridges Meniscus region hints to the generic GPUI
compositor API. GPUI never sees Meniscus tag names or shader rules.

- `compositor_tag` maps `SurfaceTag::as_str()` to an opaque `CompositorTag`.
- `region` clips one `SurfaceRegion` with `SurfaceRegion::clipped`, preserves
  the logical pixel geometry and clamps the radius to half the shorter side.
- `regions` applies `SurfaceTag::effective(preferences)`, skips roles that do
  not request blur (including `None`, `Paper`, and blur tags disabled by
  `reduced_transparency`, `high_contrast` or `power_saver`), preserves order
  and keeps at most 64 entries.
- `apply_regions` submits the list to the window's active effect layer. GPUI
  ignores repeated identical lists, so it is idempotent. `clear_regions`
  removes all hints.
- `overlay_layer` wraps glass or pebble chrome through
  `gpui::compositor_layer(CompositorLayer::Overlay, ...)` when
  `set_overlay_split` enabled the split. Otherwise it paints the same subtree
  on the base layer, so the tree works without a split or compositor support.
- `cursor_light`, `cursor_light_in_window`, `observe_cursor_light` and
  `follow_cursor_light` expose the optional compositor cursor light. When no
  position arrives, components keep their static rest highlight.

Minimal integration pattern:

```rust
use meniscus_ui::theme::compositor;

compositor::set_overlay_split(window, split_enabled);
compositor::apply_regions(window, &regions, tokens.preferences());

div()
    .size_full()
    .child(base_content)
    .child(compositor::overlay_layer(window, chrome))
```

`gallery/examples/compositor_adapter.rs` demonstrates a glass toolbar, nested
pebble hints, the four toggles and the optional layer split using only this
adapter and the generic GPUI API. It renders its static tint and rim fallbacks
when the compositor protocol is absent.

## Shared UI extraction (rshell audit)

### Icons

Lucide is the bundled icon theme for now. Components accept `icons::IconName`, never a raw path string. Render through `icons::icon(name, ink)` (15 px chrome size) or `icons::sized_icon(name, size, ink)`. The gallery installs `icons::Assets` with GPUI's `with_assets`.

A future theme slots in by replacing the asset namespace, `IconName::path` and `Assets` together; semantic names stay stable. `button::droplet_with_icon` takes `IconName`.

### Text input and emoji pipeline

`text_input::InputState` owns single-line editing: printable characters, Space, Backspace (key or `text_input::Backspace` action), `Ctrl+V` with newlines stripped, `Ctrl+U`, control-character rejection, placeholder, masked mode, value getters/setters and `InputEvent::Change`. Pair `text_input::Input` with `controls::field` for the field chrome. The caret uses the `controls.text_cursor` token (`#183247` by default) and the placeholder uses `colors.ink_3`, not a literal renderer colour. While focused the caret blinks at 530 ms in a fixed-width slot; an empty focused field draws the caret before the placeholder without moving the placeholder text. Clicking the input focuses it directly.

Emoji font reconstruction moved to `meniscus_ui::fonts`:

- `fonts::emoji_font::{fallback_copy, fallback_copy_of_file}` patch the colour emoji font (blank `m` plus weight axis) with the existing size and offset bounds checks (`MAX_FILE_LEN`).
- `fonts::load_emoji_fallback(text_system, installed, font_file)` performs the `TextSystem::add_fonts` install step.
- `fonts::emoji_font_file()` checks `MENISCUS_EMOJI_FONT` then Fontconfig; `fonts::system_font_file(family)` wraps `fc-list`; `FontPreferences::resolve_fontconfig_with_files()` returns both families and matched file paths.

### Rows

Use `row::Row` for every selectable row/list item. It composes the shared projective ghost face, press content, focus ring and projective press with role, `aria_selected`/`aria_toggled`, optional leading icon or element, primary label, secondary text, trailing hint/label, disabled state and right-click hook. The old `controls::ghost`/`controls::ghost_face`/`projective_ghost`/`control_face_projective` helpers are no longer public. The gallery Panels page shows resting, hover, selected, focused, disabled and pressed rows.

### Buttons

There is one button style: the pebble. `pebble::button` owns the shape, focus ring, pointer light and projective press physics for every button. `button::button` and `button::icon_button` use the clear style; `button::styled` accepts a `Style` with a `fill` and `ink` (text colour) for primary, neutral or destructive emphasis. The former droplet buttons are now filled pebble buttons: `button::droplet`, `button::droplet_with_icon` and `button::Tone::style` are convenience wrappers over `button::styled`. There is no separate droplet button surface.

| Need | Public path | Older primitive |
| --- | --- | --- |
| Toolbar/footer/icon action | `button::button`, `button::icon_button`, `pebble::button` | removed `controls::projective_ghost` composition |
| Custom fill/ink action | `button::styled` with `button::Style { fill, ink }` | former droplet button surface |
| Primary/neutral/destructive action | `button::droplet`, `button::droplet_with_icon`, `button::Tone` | `controls::droplet_button`, `controls::droplet_button_with_icon`, `controls::Tone` |
| Selectable row | `row::Row` | `controls::ghost_face_projective`, `controls::projective_ghost`, hand-built press content |
| Toggle row | `toggle::row` | `controls::projective_toggle` |
| Slider / level well | `slider::slider`, `slider::ranged_slider`, `level::well`, `level::indicator`, `level::loading_bar` | `controls::slider`, `controls::ranged_slider`, `controls::level_well`, `controls::level_indicator`, `controls::loading_bar` |
| Floating row light/press | `button`, `pebble`, `row`, `toggle` | `controls::control_face_projective`, `controls::projective_ghost` |

Buttons are in-window GPUI elements, so per-button backdrop blur and refraction need renderer or compositor support. `optics` exposes `SurfaceOptics` and rcomp owns compositor-level edge refraction and global cursor light; a filled or clear pebble can consume the same rounded silhouette once the renderer supplies a backdrop.

The old compatibility entry points are removed from the public API so consumers upgrade instead of staying on the older `controls` path. Low-level building blocks such as `controls::projective_press`, `press_content`, `focus_ring`, `field`, `segmented`, `switch`, `block_panel_press` and `PageScroll` remain public for composition. `PageScroll::is_animating` is public for scenario tests, and `Color::from_rgba` plus `materials::to_color` replace the old test-only conversion.

### Panel and overlay geometry

`meniscus_ui::theme::panel` is surface-neutral. `geometry` provides `PopoverPlacement`, `OverlayAnchor`, `Blob`, `Outline`, `clip_under`, `neck_center`, `page_opacity`, `phase`, `seed_top`, `lerp`, `smooth`, `shadow_room`, `PanelRequest`, `resolve_panel` and `PanelRegions`. `fx` provides `RefractionBackdrop`, `RefractionPaint` and `refraction_enabled`. `resolve_panel` accepts host geometry (card rect, optional anchor rect, output bounds, progress, reduced motion, optional backdrop handle) and returns `PanelVisuals` plus the host regions: surface bounds, blur region, input region and nub outline. `PanelRenderer` paints those visuals inside any GPUI surface, including the gallery window.

The host still owns layer-surface creation, Hyprland output routing, worker threads for popup blur/refraction surfaces and surface lifecycle. `frost_panel` and `pressable_frost_panel` remain the simple in-window cards on the same emerge fill and press physics.

The panel edge glint/refraction is drawn only when the host supplies a `RefractionBackdrop` (the wallpaper image handle, fitted output/sample region and occlusions). The gallery supplies a synthetic wallpaper backdrop to exercise the shared edge-image path; on a real desktop the host supplies the wallpaper layout and `rcomp` owns compositor-level edge refraction and global cursor light.

### Backdrop policy

`meniscus_core::theme::backdrop` holds the pure policy: `Area`, `WallpaperFit` placement, `measure_backdrop`, `BackdropPolicy`, `select_backdrop`, and `Backdrop::from_colors`/`Surface::readable_tint`. The host supplies sampled pixels/regions and the surface list; wallpaper decoding, output routing and service wiring stay in the consumer. Unknown or obstructed surfaces use the assumed black-to-white range; proven wallpaper-only surfaces use the measured range, widened by `BlurTone` when configured.

### OSD, tooltip, toast and dock tile

- `osd::OsdPresenter`, `Presence`, `PillMotion`, `OsdLayout`, `PillFrame` and `PillRenderer`: pill layout from `osd`/`motion` tokens, slide from the bar, replacement timing, auto-dismiss, reduced-motion crossfade, neutral/accent/danger tone and optional level. Failure wording stays in the application.
- `tooltip::TooltipPresenter`, `TooltipAnchor`, `TooltipEdge`, `Entrance`, `card_size`, `card`, `attach` and `Host`: placement, dark-frost surface, show delay/rise/fade motion, single-tooltip disclosure hooks and accessibility.
- `toast::ToastPresenter`, `ToastData`, `toast_card`, `ToastMotion` and `toast_height`: frost notification card with two-line body clamp, optional actions, dismiss/timeout motion and accessibility.
- `dock::DockTile`, `DockSurface`, `dock_palette`: icon tile, running dot (3:1 checked), hover/press, active state and tooltip trigger. The application owns the dock list, activation, pinning, edge reveal and compositor integration.

All four expose presenters/state plus visuals and never create layer surfaces.

### Month-grid calendar

`meniscus_ui::calendar` owns the reusable month grid, locale lookup and default agenda adapter: `CalendarState`, `CalendarLocale` (`parse` and bounded `read` for POSIX `locale` output), `month_cells`, `shift_month`, `month_grid`, `agenda_list`, `calendar_page`, `parse_khal_agenda`, `read_khal_agenda` and `AgendaState::read_khal`. Applications supply the current clock/date and can use the built-in `khal` reader or provide their own `AgendaState`/`CalendarEvent` data. The gallery Overlays page shows a sample month and agenda.

### Appearance client

`meniscus-client` is a zbus-gated crate (not in `meniscus-core`) with `AppearanceClient::spawn`, async/blocking receive, retry/backoff, signal-then-snapshot order and generation filtering through `AppearanceState`. The session bus stays on its own thread; standalone defaults apply until a snapshot arrives.

## 5. Porting checklist for `rshell` and `rterm`

Before migrating a component in a consuming app:

1. **Keep domain ownership in the app.**
   - `rshell` keeps compositor IPC, output selection, wallpaper sampling,
     layer-surface blur/input regions, socket CLI, and settings persistence.
   - `rterm` keeps VT/ANSI colors, PTY lifecycle, cell metrics, pane layout,
     keybindings, selection, and scrollback.
2. **Pin the same `retblast/gpui` revision** as `meniscus-ui` in the consumer's
   root `Cargo.toml` (see [README.md](../README.md#using-meniscus-in-another-crate)).
   Verify `cargo tree -d` does not list two different `gpui` packages.
3. **Replace one control family at a time.** Do not copy `controls.rs`,
   `materials.rs`, or `pebble.rs` back into the app.
4. **Match existing tests and captures.** Compare before/after screenshots at
   1×, 4/3× (`1920 × 1200`), and 5/3× (`2560 × 1600`) in an isolated headless
   session before deleting the old implementation.

## Shared primitives and compositor tags

Use the shared primitives in `meniscus-ui` instead of local copies:

- **Buttons (`meniscus_ui::button`):** `button` and `icon_button` are the
  public button path (backed by `pebble::button`); see the mapping table above.
  `button::droplet_with_icon` takes `icons::IconName`.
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
  `reduced_transparency`, `high_contrast` or `power_saver` is enabled. The
  compositor adapter skips those fallback regions and leaves static tint and
  rim painting in place.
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
  `Ocean`, `Sage`, `Amber`, `Rose`, `Plum`, `Graphite`). Pebble buttons stay
  optically clear through hover and press: their press feedback is the
  projective recess, tighter shadow and pointer light, never a
  theme-tinted fill. Only an explicit selected state draws the inset stone.
  Pebble buttons do not draw an outline or rim in normal contrast: the
  rounded silhouette, soft sheen, shadow and press light carry the sea-rock
  edge. High contrast keeps an explicit edge for accessibility.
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
  opaque `Paper`, `reduced_transparency`, `high_contrast`, and `power_saver`.
- **Interactive mock:** Reference implementation lives in
  [docs/mocks/tactile-pebble.html](mocks/tactile-pebble.html) (includes the
  draggable glass-pebble refraction lab, `Refraction` and `Chromatic fringe`
  sliders, seven-tone sea-glass palette, optical pebbles, and chat composer).

## Native-first suite philosophy

Treat applications from other desktop environments (for example GNOME or KDE)
as temporary placeholders. Long term, every application in the suite should be
built on Meniscus frameworks so visuals, physics, accessibility, and compositor
effects remain cohesive across the entire desktop.
