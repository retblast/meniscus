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
- Report compositor blur support explicitly with
  `tokens.set_compositor_blur(BlurCapability::Supported)` after confirming the
  compositor blurs the window. `Unknown` and `Unsupported` resolve to solid
  fallbacks, so a default snapshot never exposes translucent fills over an
  unknown backdrop.

## 2. Materials

| Material | Use | API (`meniscus_ui::materials`) | Gallery page |
| --- | --- | --- | --- |
| Ambient glass | Persistent bars and status chrome | `bar_background`, `bar_edge`, `bar_inks`, `glass_window_background` | Materials, Buttons |
| Frost | Temporary panels, menus, popovers | `frost_palette`, `set_frost_backdrop`, `FrostDepth` | Materials |
| Paper | Sustained reading, editing, settings cards (coastal limestone / sea-worn sand `#F7F5F0` in light mode) | `paper_card` | Materials, Inputs, Type |
| Dark frost | High-contrast dark overlays and OSDs; accent-tinted with ~20% stronger accent share than glass/frost, translucent (~72% floor) | `dark_frost_palette` | Materials |

The Utility material tokens remain for contrast and fallback resolution, but
there is no separate Utility button face: buttons, bar chips, rows and
projective controls all use the shared Pebble face.

### Unified material invariant: panel == pebble == well

Unless explicitly stated otherwise, Meniscus stacks **pebbles on top of
pebbles**. Translucent Panels (bar, popovers, toasts), Pebbles (every button)
and Wells (`level::Well`) share the exact same translucent sea-glass texture,
optical clarity and soft edge absorption driven by `SeaGlassMaterial`.
`materials::paint_sea_glass_texture` is the one recipe; `pebble::face_layer`,
`materials::sea_glass_surface_layer` and well faces all use it. Do not add a
recessed matte pocket or a separate glass material for wells or widgets.

- **Raised wells:** `level::Well` builds a raised Rounded-Rect Pebble on top
  of the parent panel. It holds a quiet [`level::header`] (icon, title,
  tabular value, chevron) and a fluid slider below. Do not stack another long
  Pebble button inside a Well; when `on_click` is set, the Well itself is the
  clickable Pebble surface through `pebble::attach_face` (inner face and
  children tilt, outer hit target fixed). Passive or disabled Wells keep
  `block_panel_press` and expose no button role or focus stop. The slider
  stops click propagation so dragging never opens the Well's detail view.
- **Flush widgets:** a Widget is a flat, slightly darker tinted stadium pill
  painted flush on its parent panel, with no carved inset border or shadow
  line. It seats a circular Pebble on the left and quiet tabular metadata on
  the right, with an optional inline action on the circular Pebble.

Rules:
- Body text must meet `MIN_TEXT_CONTRAST` (4.5:1). Meaningful marks must meet
  `MIN_MARK_CONTRAST` (3.0:1). Use `core::theme::contrast` to compute readable
  opacity over a backdrop range instead of hard-coding alpha.
- When `reduced_transparency` is enabled, `resolve_style` switches to opaque
  fallback fills automatically.
- `high_contrast` replaces subtle edges with explicit borders.
- Dark frost follows the active accent with a stronger accent share than
  glass and frost (20% more than the base accent mix), with a translucent 72%
  floor raised only when light text needs it.
- Text fields use the same sea-glass surface family as pebble buttons: an
  accent-tinted fill whose interior clarity follows the shared
  `SeaGlassMaterial` transmittance and whose rim absorbs light with
  Beer-Lambert edge absorption, with the same solid fallback when blur is
  unavailable.
- Toggle switches reuse the slider's liquid accent fill with critically
  damped, zero-bounce motion when toggled; only the Well's fluid slider keeps
  the gentle liquid bounce. Segmented choices are a vector of pebble buttons
  inside the restored track, sharing the exact pill radius, padding,
  hover/press faces and selected stone, with a smooth top-to-bottom gradient
  edge in a slightly darker shade of the fill instead of a white rim.
- Text fields, slider nubs, panels, pebble buttons and raised wells paint the
  same sea-glass fill texture: sea-glass gradient, soft inset edge shadows and
  the soft top-left highlight. Light and dark presets share one
  `SeaGlassMaterial` definition in `meniscus-core`: transmittance (0.75 /
  0.50), edge absorption (0.10 / 0.20), scattering (0.75), surface roughness
  (0.25), rim thickness (0.15) and backlight intensity (0.25). Calendar day
  numbers and panel shortcut buttons use the shared pebble control, so they
  hover, press and tilt like every other button.
- **Blur capability and opaque fallbacks:** glass, frost, panels, pebbles, rows,
  tabs, OSD, tooltips and toast cards only draw translucent fills when the host
  reported `BlurCapability::Supported` and no preference disables blur. Unknown
  or unsupported blur, `power_saver`, `reduced_transparency`, `high_contrast`,
  and `Preferences::force_opaque` all resolve to the solid `fallbacks` and
  `WindowBackgroundAppearance::Opaque`. `Preferences::force_opaque` is the host
  override for a compositor that advertises blur but renders it badly.
- **One Pebble face, three silhouettes:** use `pebble::Style::with_shape` with
  `pebble::Shape::Circle` (1:1) for single-element actions such as workspace
  numbers, play/pause and tray icons, `Shape::Capsule` for single-line text,
  and `Shape::Rounded` (`radii.button`) for multi-line tiles. All shapes share
  the same sea-glass material, pointer light, focus ring and tilt physics; do
  not add a separate Utility, Droplet or Row face.
- Never replace a terminal's ANSI/VT content palette with a chrome accent.

## 3. Controls

| Control | Use | API | Gallery page |
| --- | --- | --- | --- |
| Pebble | The only button style: Circle (1:1) for single-element actions, Capsule for single-line text, Rounded-Rect for multi-line tiles; clear toolbar tools or filled custom actions | `button::button`, `button::icon_button`, `button::styled`, `button::toned`, `button::toned_with_icon`, `button::Tone`, `pebble::button`, `pebble::button_with_style` | Buttons, footer, Panels |
| Widget | Flush status pill on a panel or bar for live ambient readouts with an optional inline action (MPRIS, System Sensors) | `widget::status`, `widget::Widget`, `widget::pill` | — |
| Well | Raised sea-glass Pebble container holding a quiet header and fluid slider; the only control with gentle liquid bounce | `level::Well`, `level::header`, `slider::slider`, `slider::ranged_slider` | Inputs |
| Row / list item | Selectable launcher, clipboard, settings, menu and dock entry on the shared Pebble face with rounded-rectangle geometry | `row::Row` | Panels |
| Icon | Semantic Lucide icon tinted by the resolved ink | `icons::IconName`, `icons::icon`, `icons::sized_icon` | Overlays |
| Segmented group | Small exclusive view or mode switch | `controls::segmented` (vector of pebble buttons in a track) | Header nav |
| Toggle / switch | Persistent boolean preference | `toggle::row`, `controls::switch`, `controls::toggled` | Appearance |
| Text input | Single-line editable input with real focus, Backspace, paste, clear and mask | `text_input::InputState`, `text_input::Input`, `controls::field` | Inputs |
| Slider / ranged slider | Numeric value with drag and keyboard input; stops click propagation inside a Well | `slider::slider`, `slider::ranged_slider` | Inputs |
| Level indicator | Read-only level track with critically damped zero-bounce motion and loading bar | `level::indicator`, `level::loading_bar` | Inputs |
| Unified folder tab | Single-sheet active ear + panel with shared press physics and isolated close | `tab::tab_folder_styled`, `tab::TabStyle`, `tab::TabFolderEntry` (`tab::tab_folder` uses default style; legacy `tab_item`/`tab_panel` remain deprecated) | Tabs |
| Grouped pane tabs | Fixed-width groups holding several pane buttons, responsive overflow, drag reorder, Alt-hover reveal and title scrolling | `tab::grouped_tabs`, `tab::GroupedTabStrip`, `tab::GroupedTabLayout`, `tab::GroupedTabReveal`, `tab::TabStyle` | Tabs |
| Toast card renderer | Host-supplied toast surface with slide/fade motion, reduced-motion crossfade and timeout/replacement lifecycle | `toast::ToastRenderer`, `toast::ToastFrame`, `toast::ToastLayout`, `toast::ToastPresenter`, `toast::ToastMotion` | Overlays |
| Pressable frost panel | Translucent emerging card with panel press physics and selectable rows | `panel::pressable_frost_panel`, `panel::frost_panel` | Panels |

### Three primitives: Pebble / Widget / Well

| Primitive | Role | Rules |
| --- | --- | --- |
| Pebble | The only button style | Circle (1:1) for single-element actions, Capsule for single-line text, Rounded-Rect for multi-line tiles; same face, optics and tilt physics |
| Widget | Live ambient readout on a panel or bar | Flat, slightly darker tinted stadium pill painted flush with no inset border or shadow line; circular Pebble left, quiet tabular metadata right; optional inline action |
| Well | Numeric control with a drill-in detail | Raised Rounded-Rect Pebble container with a quiet `level::header` and fluid slider below; no separate long Pebble button inside; slider stops click propagation |

### Pebble shapes

`pebble::Shape` selects the silhouette while keeping one Pebble face, pointer
light, focus ring and press physics:

| Shape | Geometry | Use |
| --- | --- | --- |
| `Shape::Capsule` (default) | `controls.target / 2` | Single-line text buttons |
| `Shape::Circle` | 1:1, `controls.target / 2` | Single-element actions: workspace numbers, play/pause, tray icons |
| `Shape::Rounded` | `radii.button` | Multi-line or tall tiles |

```rust
let tile = pebble::button_with_style(
    "terminal-shortcut",
    "Terminal shortcut, Ctrl+Alt+T",
    content,
    None,
    true,
    pebble::Style::rounded(),
    tokens,
    on_click,
);
```

`pebble::Style::rounded()` and `pebble::Style::circle()` are the ergonomic
constructors for multi-line tiles and 1:1 actions. Ordinary idle Pebbles stay
transparent and backgroundless; important buttons that should call attention to
themselves (such as Widget circular controls, workspace numbers, and today in
the calendar) are drawn with their sea-glass background and texture using
`pebble::Style::raised(tokens)`. Solid/opaque fallbacks tint hover, press, and
selection toward `tokens.accent` while keeping idle backgroundless Pebbles
transparent. `button::styled` accepts the
same `Style`; `button::icon_button` uses the Circle shape and enforces a 1:1
square hit target (use `button::button` / `Shape::Capsule` when a button shows
both an icon and a counter). A multi-line tile grows its height with its content instead
of being locked to the single-line target height. `Shape::Chip` remains only
as a compatibility alias for the compact chip radius.

### Tabs (style ownership, unified folder sheet & grouped tabs)
- **Tab style ownership:** `tab::TabStyle` owns selected/inactive faces and
  ink, selected/panel/inactive edges, optional shadow, ear/panel/foot radii,
  padding, gap, height, close glyph/content, close size, close hover and close
  radius. Start with `TabStyle::from_tokens(&tokens)` and override fields. A
  dark terminal tab surface such as `#242424` with light `#E4E4E0` ink is
  expressed directly, without cloning `Tokens` or clearing `tokens.paper`:
  ```rust
  let style = tab::TabStyle::from_tokens(tokens)
      .with_selected_face(tokens.colors.terminal)
      .with_selected_ink(tokens.colors.terminal_text)
      .with_inactive_face(Color::from_rgb(0x1E, 0x1E, 0x1E))
      .with_inactive_ink(tokens.colors.terminal_text)
      .with_selected_edge(tokens.colors.terminal)
      .with_panel_edge(tokens.colors.terminal);
  let folder = tab::tab_folder_styled(
      "notebook", entries, active, trailing, on_drag, panel, style, tokens,
      window, cx,
  );
  ```
  `tab::tab_folder` remains the default-style convenience. `tab::tab_item` and
  `tab::tab_panel` are deprecated; migrate them to `tab_folder_styled`, or to
  `tab_item_styled` where a consumer keeps a separate strip and panel.
- **Grouped tabs move into Meniscus:** `tab::grouped_tabs` takes a
  `GroupedTabStrip` with generic `GroupedTabEntry`/`GroupedTabPane` data;
  applications supply labels, optional `IconName` and callbacks. Meniscus owns
  the fixed-width responsive layout (`GroupedTabLayout`), overflow window and
  arrows, drag reorder hook, Alt-hover reveal (`GroupedTabReveal`), title
  marquee (`title_scroll_offset`) and close-group/pane accessibility. Pass
  `with_reveal_change` so the host repaints during reveal animation and
  `with_cycle` for overflow arrows. Because GPUI dispatches modifier changes
  along the focused path, the host view root should also notify on
  `on_modifiers_changed` and keep a rendered focus target: when a page switch
  or removal drops the focused child, restore the root focus after the new
  frame so holding Alt over a group still starts the reveal without a mouse
  move. Grouped hover listeners use `HoverListenerMode::InputModalityIndependent`
  so keyboard input does not clear the hovered group or pane. Reveal expansion
  measures the actual hovered title width instead of using a static extra
  width, and any remaining overflow scrolls far enough to include the final
  glyph. The gallery Tabs page uses the unified folder sheet and includes a
  grouped pane ear, so folder and group behavior share one `TabStyle` and one
  press plane. Folder entries can also carry a `GroupedTabReveal`; holding Alt
  over a singular tab expands its title, while holding Alt over a grouped ear
  expands only the hovered pane and animates the group's close-all chip into
  the ear. Expanded titles scroll when their text still overflows. The folder
  strip clips its tabs, fades both edges when they overflow, and scrolls
  horizontally with a trackpad swipe or the vertical wheel; discrete wheel
  notches ease through the shared smooth-scroll motion while precise trackpad
  and touch deltas follow the device. Inactive single
  tabs use a faint accent wash, inactive grouped ears a slightly stronger wash,
  and inactive panes inside an active group a stronger wash again; the active
  group's sheet ear spans only its active pane so the selected tab reads
  clearly. Tab fills always derive from the active accent colour. The old rterm
  local `Layout::grouped`, `Reveal`, `scroll_offset` and title-width
  calculations are no longer needed.
- **Unified folder sheet:** The active tab ear and content panel share one
  continuous `folder_outline` polygon, outer border, drop shadow, and projective
  press layer, so pressing either the ear or empty panel space moves the entire
  sheet around one pivot with no seam split. Tab press tilt coordinates are
  measured in the pressed ear or panel rather than the whole strip, so pressing
  an ear's centre recedes without unwanted corner tilt. Tabs use paper-tab
  styling, never pebble-button fills: the active ear is part of the sheet
  polygon, inactive ears stay optically clear unless
  `TabStyle::inactive_face` is set, and hover tints their label, icon and close
  glyph toward `selected_ink` over a flat accent wash clipped to the tab ear
  shape. Keyboard focus on the active ear draws one inset ring right on the
  ear-plus-panel contour; inactive ears and grouped ears use the same inset
  contour, and a focused tab never outlines its close button. Grouped ears show
  a faint group wash plus a stronger wash on the hovered pane, so hovering an
  unselected pane inside the selected ear clearly reads while the whole group
  still responds.
- **Close isolation:** When `on_close` is provided, the inner close control gets
  its own `Role::Button`, accessible label and stable id (`"{tab_id}-close"`).
  It blocks the sheet press with `block_panel_press` and stops propagation on
  left `mouse_down` and `click`, so closing never selects or depresses the
  sheet.
- **Accessibility & motion:** Tabs set `Role::Tab`, `aria_label`,
  `aria_toggled`, `focusable`, `tab_index(0)`, and an inset focus contour on
  the tab ear or whole folder sheet; close controls keep their own
  `controls::focus_ring` and never inherit the tab's ring. Projective warping
  is skipped when `reduced_motion` or `high_contrast` is enabled while keeping
  layout and hit targets unchanged. Idle frames are not requested; marquee and
  reveal frames only run while active.

#### Tab content and stone gradient

Choose the tab fill strategy based on whether the content paints on the stone
sheet or replaces it with an opaque surface:

- **Paint-on-stone content** (terminals, code/text/diff editors, logs, native
  lists): paint the stone gradient and hover accent across the unified tab ear
  and sheet polygon together so there is no seam between ear and panel. Skip
  default background cells so the River Slate stone shows through, and blend
  explicit colored fills (selection, syntax, diff, cursor) softly over the stone
  rather than drawing opaque rectangles. Every foreground on such a fill must
  still meet 4.5:1 contrast against the composed fill over the stone; use
  `contrast::ensure_contrast` with token-supplied light/dark endpoints to lift
  a failing foreground instead of hardcoding black or white.
- **Opaque / embedded content** (web browsers like `rweb`, images, video,
  offscreen surfaces): excluded from the paint-on-stone fill rule above. Fit
  the full content inside the tab sheet with rounded corners matching
  `TabStyle::panel_radius` and overflow clipping enabled. Do not let sharp
  corners poke past the folder sheet.
- **Smart ear blend for embedded content:** optionally paint the stone gradient
  top-to-bottom on the tab ears only and blend the ear's bottom edge into the
  embedded content's top surface color. Scrolled content then reads as
  continuous with the tab chrome.

### Sea-glass rows and switchers
- `controls::segmented` renders a vector of pebble buttons inside one tinted
  track with rounded pill ends. Each choice uses the shared pebble face,
  pointer light, projective press physics, selected stone and darker
  fill-coloured edge; the chosen label uses accent ink.
- `row::Row` and `toggle::row` use the same Pebble face and tilt pipeline as
  every button. Rows use rounded-rectangle geometry (`radii.chip` when selected,
  `radii.button` otherwise); passive rows keep the face and hover state but do
  not install pressure tracking, so they never tilt. The old separate row
  painter is removed.

### Control invariants
- **One pebble button:** Every button uses `pebble::button` (or the
  `pebble::button_with_style` wrapper) and the same press physics.
  `button::button`/`icon_button` are clear; `button::styled` customizes fill,
  text colour and shape; `button::toned`/`toned_with_icon` are filled-action
  convenience wrappers over `button::styled` for `Tone::Neutral`,
  `Tone::Accent` or `Tone::Danger`, taking the same `selected` and `enabled`
  flags as every other button. `Tone::Neutral` uses a visible resting glass
  tint (frost mixed toward ink) that keeps 4.5:1 ink contrast. The
  `button::droplet`/`droplet_with_icon` names are deprecated aliases for the
  `toned` wrappers. Do not add another button shape or face.
- **Pebble silhouettes:** Use `Shape::Circle` (1:1) for single-element
  actions, `Shape::Capsule` for single-line text, and `Shape::Rounded` for
  multi-line or tall tiles. All three share the same sea-glass material,
  pointer light, focus ring and tilt physics.
- **Stable hit target:** Pressure transforms the projected face inside its
  outer bounds. A press must not shrink or shift the hit target, and must not
  move the parent surface.
- **Focus vs. selection:** Keep keyboard focus indications
  (`controls::focus_ring`, `field_focus`) visually distinct from selected
  state. Focus contours are drawn inset on each widget's own edge so keyboard
  browsing reads as selecting the widget itself.
- **Accessibility:** Give every interactive control a `Role`, an accessible
  label, and state (`aria_toggled` via `controls::toggled`, or disabled state).
- **Motion damping:** Only the Well's fluid slider keeps gentle liquid bounce.
  Switches, read-only indicators, panes and all hard materials use critically
  damped zero-bounce motion.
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

Meniscus exposes **feature-agnostic region hints** for compositor-owned effects. A surface submits `SurfaceRegion { x, y, width, height, radius, tag, clip_rect, backdrop_retention }` values in logical surface pixels. The `tag` is the semantic material role (`SurfaceTag`); the request does not name a blur or shader. The compositor decides what special treatment to apply, and may batch all regions on an output into one pass. A pill pebble uses `SurfaceRegion::pebble(...)`, whose radius is half its height. `SurfaceRegion::clipped` clamps the region to the surface and clamps the radius to half the shorter side. Wire forwarding of `backdrop_retention` through GPUI's `CompositorRegion` is pending.

### Static backdrop cache contract (opt-out)

Static backdrop blur caching is opt-out. Every `SurfaceRegion` defaults to
`BackdropRetention::Retained`, so a compositor may cache the sampled, blurred
backdrop for a region whose backdrop does not change between frames. Animated
or continuously changing regions opt out with
`SurfaceRegion::bypass_backdrop_cache()` (or
`with_backdrop_retention(BackdropRetention::Bypass)`), and the compositor
re-samples the backdrop every frame for those regions. `SurfaceRegion::clipped`
preserves `backdrop_retention` but not `clip_rect`.

A retained entry is valid only while its cache key is unchanged. The
compositor must invalidate the cached backdrop when any of these change:
overlapping damage within the filter margin, `clip_rect` (a field on
`SurfaceRegion`), or the compositor-side cache-key inputs `z_order` stacking
changes, glass/pad geometry, output scale, or `params_hash`. Those
compositor-side inputs are supplied outside `SurfaceRegion`; they are not
fields on `SurfaceRegion`. rcomp keys the cache by a `BackdropCacheKey`
covering exactly those inputs; a key that omits any of them serves stale blur.

### Optical stacking contract (rcomp `meniscus_material_manager_v1`)

The earlier "never stack glass on glass" rule is replaced. Meniscus stacks
panels, pebbles and wells on top of each other, so the compositor must treat
the stack as optically cumulative:

- **The chrome is a large pebble and controls are smaller pebbles.** A toolbar/panel well or panel glass face may host pebble buttons, wells and widgets. It is one sea-glass stack, not an ad-hoc shader per control.
- **Compound bottom-to-top.** Regions are submitted in paint order, bottom-to-top. An rcomp `meniscus_material_manager_v1` server must compound blur and absorption across every overlapping panel, pebble and well region so stacked sea-glass looks optically thicker rather than see-through glass-on-glass. It can batch the regions in one pass, but each layer contributes its blur and absorption in stack order.
- **No double client tint or saturation.** The client draws one tint and the content for each layer; the compositor owns the cumulative optics. Contrast is checked on the composed stack, and `reduced_transparency`, `high_contrast` and `power_saver` still disable the compositor effect and use solid fallbacks.
- **App-internal content requires a layer split.** Rcomp only sees what is below a surface. For pebbles refracting an app's own artwork or cards, the app places content on a base layer and pebble/chrome on a transparent overlay layer and submits region hints for the overlay. Region hints still describe only geometry and semantic tag; the compositor owns the effect implementation.

### Zero corner-artifact invariant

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

### Meniscus GPUI adapter

`meniscus_ui::compositor` bridges Meniscus region hints to the generic GPUI
compositor API. GPUI never sees Meniscus tag names or shader rules.

**Automatic component regions (default):** Meniscus components record their
semantic `SurfaceTag`, painted bounds and corner radius while they paint.
`pebble::button`, `row::Row`, `materials::projective_control`,
`materials::ambient_chrome`, `level::Well` faces, folder and grouped tabs,
panels, OSD, tooltip and toast cards all emit hints.
`compositor::record_region`/`record_bounds` clips and deduplicates in paint
order (bottom-to-top), applies preference and capability fallback, and submits
one ordered list per window/frame through GPUI's `on_next_frame` hook. No GPUI
fork change is required. Consumers must not hand-compute bounds for these
components. Custom chrome can use `compositor::surface_hint(radius, tag,
tokens.preferences())` as a transparent child.

**Host boundary:** The host still owns windows, layer surfaces, output routing,
input regions and shutdown. Call `compositor::configure_window(window, tokens,
overlay_split)` once per render or preference change to let Meniscus set the
window background appearance and enable or disable the base/overlay split.
When blur is unavailable or forced opaque, the split is disabled and the
opaque fallback path paints. On a compositor without the protocol every call
is a no-op and the static tint/rim path stays visible. `overlay_layer` still
wraps app-internal chrome so it can paint on the overlay when a split is
enabled; without a split it paints on the base layer. A window without an
overlay split still receives base-layer region hints and degrades gracefully.

**Low-level adapter for advanced hosts:** `compositor_tag`, `region`,
`regions`, `apply_regions`, `clear_regions`, `set_overlay_split`,
`set_layer_split`, `base_layer`, `overlay_layer`, `region_from_bounds`,
`pebble_region`, `surface_size` and cursor-light helpers remain public. Use
them only for custom surface composition outside Meniscus components.

Minimal integration pattern:

```rust
use meniscus_ui::theme::{BlurCapability, compositor};

// At startup, after querying the compositor:
tokens.set_compositor_blur(BlurCapability::Supported);

// In window/frame setup:
compositor::configure_window(window, tokens, overlay_split);

// Components record regions automatically; the host owns only its window
// and layer surfaces, and toggles chrome with overlay_layer when split.
div()
    .size_full()
    .child(base_content)
    .child(compositor::overlay_layer(window, chrome))
```

`gallery/examples/compositor_adapter.rs` demonstrates a glass toolbar, nested
pebbles, the four toggles and the optional layer split using automatic
component hints and only this integration. It renders opaque static tint and
rim fallbacks when the compositor protocol is absent or blur is unavailable.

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

Use `row::Row` for every selectable row/list item. It composes the shared Pebble face and tilt pipeline with rounded-rectangle geometry, focus ring and selection stone with role, accessible state, optional leading icon or element, primary label, secondary text, trailing hint/label, disabled state and right-click hook. `controls::ghost_face_projective` and `controls::sea_glass_row_layer` are removed.

- **Press physics contract:** An interactive row with `on_click` gets the
  shared Pebble pressure tracking and tilt. A passive row with no `on_click`
  does **not** install pressure tracking, so selected radios, selected list
  entries and unavailable rows do not animate as pressed. A disabled row keeps
  `block_panel_press` so it still consumes presses and never depresses the
  panel beneath it. Focus ring, selection stone, layout and hit area stay in all
  cases.
- **Accessibility:** `Row::selected(bool)` sets the visual selection and also
  sets `aria_selected(bool)` by default. Explicit `aria_selected(...)` and
  `aria_toggled(...)` calls win regardless of builder order. Use `aria_toggled`
  for radio/check rows that expose toggled state instead of selected state.
- **Fit-content and stacked tiles:** `Row::full_width(false)` makes a
  fit-content tile. `Row::stacked(true)` puts secondary text under the primary
  label for shortcut tiles. Full-width single-line rows remain the default.
- **Gallery coverage:** The Panels page shows resting, hover, selected,
  focused, disabled and pressed rows, plus fit-content stacked shortcut tiles
  with balanced vertical padding and compact key-combo text.
  Every non-disabled row and shortcut tile is interactive, so pressing one
  tilts the control and blocks the surrounding panel press.

### Buttons

There is one button style: the pebble. `pebble::button` owns the face, shape, focus ring, pointer light and projective press physics for every button. `button::button` and `button::icon_button` use the clear style (the icon button uses the 1:1 Circle shape); `button::styled` accepts a `Style` with a `fill`, `ink` (text colour) and `shape` for primary, neutral or destructive emphasis. `button::droplet`, `button::droplet_with_icon` and `button::Tone::style` are filled pebble convenience wrappers over `button::styled`; there is no separate droplet or Utility button face.

- **Shapes:** `Style::with_shape(Shape::Capsule)` is the default single-line
  capsule. Use `Shape::Circle` (1:1, `controls.target / 2`) for single-element
  actions, and `Shape::Rounded` (`radii.button`) for multi-line or tall tiles.
  See [Pebble shapes](#pebble-shapes) for an example.
- **Momentary vs toggle ARIA:** `button::button`, `button::icon_button`,
  `button::styled`, `button::droplet` and `button::droplet_with_icon` take
  `selected: Option<bool>` and `enabled: bool`, matching `pebble::button`.
  Pass `None` for a momentary action (including toast close) so assistive
  technology receives no `aria_toggled(false)`. Pass `Some(true)` or
  `Some(false)` only for an actual toggle.
- **`projective_control` contract:** `materials::projective_control` returns
  the shared Pebble face as a rounded bar/utility control only; it does not
  install press physics. Finish it explicitly with
  `materials::finish_projective_control(control, tokens)` or, preferably, use
  `materials::projective_control_pressed(id, tokens, state, content)` which
  returns a complete pressed control. Selected controls use the Pebble selected
  stone with only the high-contrast edge; disabled controls are not focusable
  or tabbable and use the opaque disabled treatment instead of a flat fill.
  Calling raw `projective_control` without a finalizer is the contract mistake
  rshell hit; the raw face must always be composed and finished. Low-level
  `controls::projective_press` remains available for hand-built controls.
  ```rust
  // Preferred: complete pressed control.
  let action = materials::projective_control_pressed(
      "settings-volume", tokens, ControlState::Resting, "Volume",
  );
  // Builder form: raw face plus explicit finalizer.
  let raw = materials::projective_control("settings-theme", tokens, ControlState::Resting)
      .child("Theme");
  let action = materials::finish_projective_control(raw, tokens);
  // Wrong: raw projective_control without a finalizer has no press physics.
  ```

### Widgets

Use `widget::status` / [`widget::Widget`] for live ambient readouts on a panel
or bar, such as MPRIS playback or System Sensors. A Widget is painted flush on
its parent panel as a flat, slightly darker tinted stadium pill with no carved
inset border or shadow line. It seats a circular Pebble on the left and quiet
metadata with tabular numerals on the right. Pass an action only when the left
Pebble is interactive.

```rust
let media = widget::status("media", "Now playing")
    .action("Pause", icons::IconName::Pause, on_pause)
    .metadata(label)
    .build(tokens);
```

### Wells

Use `level::Well::new` for a raised Rounded-Rect Pebble container holding a
quiet `level::header` and a `slider::slider` or `slider::ranged_slider` below.
With `on_click` set, the Well itself is the clickable Pebble surface for
opening the detail view and tilts through `pebble::attach_face`; do not stack a
separate long Pebble button inside it. Passive or disabled Wells keep
`block_panel_press` and expose no button role or focus stop. The slider stops
mouse-down and click propagation so dragging never opens the detail view.

```rust
level::Well::new("volume-well")
    .aria_label("Volume")
    .on_click(on_open_details)
    .child(level::header(
        icons::IconName::Volume2,
        "Volume",
        format!("{volume}%"),
        tokens,
    ))
    .child(slider::slider("volume", "Volume", Some(volume), on_change, tokens))
    .build(tokens)
```

| Need | Public path | Older primitive |
| --- | --- | --- |
| Toolbar/footer/icon action | `button::button`, `button::icon_button`, `pebble::button`, `pebble::button_with_style` | removed `controls::projective_ghost` composition |
| Flush status widget | `widget::status`, `widget::Widget`, `widget::pill` | local bar status clusters |
| Custom fill/ink/shape action | `button::styled` with `button::Style { fill, ink, shape }` | former droplet button surface |
| Primary/neutral/destructive action | `button::toned`, `button::toned_with_icon`, `button::Tone` | `button::droplet`, `button::droplet_with_icon` (deprecated) |
| Selectable row | `row::Row` | removed `controls::ghost_face_projective`, `controls::sea_glass_row_layer` |
| Toggle row | `toggle::row` | `controls::projective_toggle` |
| Slider / level well | `slider::slider`, `slider::ranged_slider`, `level::Well`, `level::header`, `level::indicator`, `level::loading_bar` | `controls::slider`, `controls::ranged_slider`, `controls::level_well_style`, `controls::level_indicator`, `controls::loading_bar` |
| Bar/utility projective chip | `materials::projective_control`, `materials::finish_projective_control`, `materials::projective_control_pressed` | removed `controls::control_face_projective` fade face |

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
- `toast::ToastPresenter`, `ToastData`, `toast_card`, `ToastMotion`, `toast_height`, `ToastLayout`, `ToastFrame` and `ToastRenderer`: frost notification card with two-line body clamp, optional actions, dismiss/timeout motion and accessibility. `ToastRenderer` is the host-facing motion path: pass `ToastFrame { data, pose }`, resolved tokens and callbacks to render the existing card at the correct offset, opacity and size. `ToastPresenter` owns replacement deadlines; `ToastPresence` + `ToastMotion::pose` own entrance/exit/reduced-motion crossfade; the host owns the layer surface and its lifecycle. Preserve static `toast_card` only for simple in-window consumers and the gallery static fallback.
  ```rust
  let motion = toast::ToastMotion::new(&tokens);
  let pose = motion.pose(presence.at(now, motion.duration), presence.leaving(), 12.);
  let element = renderer.render(
      toast::ToastFrame { data: &data, pose },
      &tokens, cx, on_open, on_action, on_dismiss,
  );
  // Wrong: reimplementing card layout or opening a window inside Meniscus.
  ```
- `dock::DockTile`, `DockSurface`, `dock_palette`: icon tile using the shared sea-glass pebble control, running dot (3:1 checked), hover/press, active state and tooltip trigger. The application owns the dock list, activation, pinning, edge reveal and compositor integration.

All four expose presenters/state plus visuals and never create layer surfaces.

### Month-grid calendar

`meniscus_ui::calendar` owns the reusable month grid, locale lookup and default agenda adapter: `CalendarState`, `CalendarLocale` (`parse` and bounded `read` for POSIX `locale` output), `month_cells`, `shift_month`, `month_grid`, `agenda_list`, `calendar_page`, `calendar_page_with_selection`, `parse_khal_agenda`, `read_khal_agenda` and `AgendaState::read_khal`. Applications supply the current clock/date and can use the built-in `khal` reader or provide their own `AgendaState`/`CalendarEvent` data. `CalendarState::select` and `calendar_page_with_selection` make every day cell clickable and keyboard reachable; the gallery Overlays page selects days in its sample month.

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
5. **Use the three primitives and Pebble shapes.** Port single-element actions
   to `Shape::Circle` (1:1), single-line text buttons to `Shape::Capsule`, and
   multi-line/tall tiles to `Shape::Rounded`. Use `widget::status` for flush
   status readouts and `level::Well` for raised header-plus-slider wells. Do
   not keep a local Utility, Droplet, Row, Widget or Well face.

## Shared primitives and compositor tags

Use the shared primitives in `meniscus-ui` instead of local copies:

- **Buttons (`meniscus_ui::button`):** `button` and `icon_button` are the
  public button path (backed by `pebble::button`; `icon_button` is the 1:1
  Circle Pebble); see the mapping table above.
  `button::droplet_with_icon` takes `icons::IconName`.
- **Status widgets (`meniscus_ui::widget`) and Wells (`meniscus_ui::level`):**
  Use `widget::status` for flush tinted status stadium pills and
  `level::Well` with `level::header` for raised sea-glass header-plus-slider
  containers. Both follow the unified material invariant and three-primitive
  taxonomy above.
- **Tabs (`meniscus_ui::tab`):** Prefer `tab_folder_styled` with `TabStyle` and
  `grouped_tabs` for fixed-width grouped tabs. `tab_label` ellipsizes
  overflowing text. The legacy `tab_strip` clips the strip and attaches
  `on_drag_start` only to the empty spacer `div().flex_1().min_w_0()`, never to
  an overlay behind the tabs.
- **Emerging frost panels (`meniscus_ui::panel`):** `frost_panel` keeps the
  same resolved translucent frost RGB throughout `0.0..=1.0` via
  `emerge_frost_fill`, scales `surface_rim` with the emerge opacity, and clips
  content with `.overflow_hidden()`. `PanelRenderer` cross-dissolves the blob
  into the final depth, shadows, rim and content instead of swapping at
  `progress == 1.0`; the final-shape refraction image is warmed during the
  emerge. Under `reduced_motion`, `emerge_progress` snaps to `1.0`.
- **Compositor blur tags (`meniscus_core::theme::SurfaceTag`):** Attach a
  stable role tag (`None`, `Glass`, `Frost`, `DarkFrost`, `Paper`) instead of
  hand-rolling blur per widget. `as_str()` returns the wire identifier
  (`"none"`, `"glass"`, `"frost"`, `"dark-frost"`, `"paper"`).
  `effective(preferences)` downgrades blur tags to `SurfaceTag::None` when blur
  is unknown or unsupported, `force_opaque` is set, or
  `reduced_transparency`, `high_contrast`, `power_saver` is enabled. Components
  paint opaque fallbacks instead of translucent fills in those cases.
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
- **Sea-glass stone pebbles (buttons, wells and inputs):** Replace glossy,
  high-saturation "candy" highlights with a broad matte sheen and a radial
  opacity profile driven by `SeaGlassMaterial`: the interior stays open so the
  backdrop reads through, while Beer-Lambert edge absorption makes the rounded
  rim more saturated and slightly deeper in hue instead of uniformly gray. Use
  muted mineral tones (`Slate`, `Ocean`, `Sage`, `Amber`, `Rose`, `Plum`,
  `Graphite`). Pebble buttons stay optically clear through hover and press:
  their press feedback is the projective recess, tighter shadow and pointer
  light, never a theme-tinted fill. Only an explicit selected state draws the
  inset stone, with a smooth top-to-bottom gradient edge in a slightly darker
  shade of its fill so the rim reads as glass thickness instead of a white
  outline. Selected toggle labels take accent ink. High contrast keeps an
  explicit edge for accessibility. Wells are raised Pebbles on top of the
  panel, sharing the same sea-glass texture and soft edge absorption.
- **Recessed paper motif:** Reading and editing surfaces use opaque coastal
  limestone / sea-worn sand (`#F7F5F0` in light mode) or matte dark slate (dark
  mode). Floating composers sit on subtle `Frost` and hold a sea-glass input
  field; raised Wells and Pebble controls stay on top of the panel rather than
  being recessed pockets.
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

## Continuous animations and live meters

Small repeating animations and noisy live readouts keep the GPU and compositor
awake even when the desktop is idle. Follow these rules for marquees, spinners,
live sensors, and meters:

- **Gate repeating animations on active state.** Pause continuous animations
  when media is paused, the surface is hidden or unfocused, or
  `reduced_motion` is enabled.
- **Prefer finite animations on always-visible surfaces.** On bars, docks, and
  panels, use event-triggered motion (for example, scroll once on track change
  or on hover) instead of infinite loops.
- **Rate-limit and deadband live meters.** Quantize or deadband sensor values so
  small noisy fluctuations do not force steady 1 Hz full-surface redraws.
- **Scope damage for continuous motion.** When continuous motion is necessary,
  isolate it to a small damaged region or a subsurface/viewport-offset layer.
  Do not invalidate an entire panel or bar surface for one moving child.
- **Measured baseline (`retblast/rshell#85`, `retblast/meniscus#47`).** Under
  `rcomp`, `intel_gpu_top` measured a 30 fps media marquee inside `rshell`'s
  full-width top bar at 16.7%–18.0% `Render/3D` busy time, keeping iGPU RC6
  sleep residency down to 13.6%–18.9%.

## Native-first suite philosophy

Treat applications from other desktop environments (for example GNOME or KDE)
as temporary placeholders. Long term, every application in the suite should be
built on Meniscus frameworks so visuals, physics, accessibility, and compositor
effects remain cohesive across the entire desktop.
