# Meniscus component internals

Moved from root `AGENTS.md` (Batch 7). Read before changing controls or porting a consumer. Root `AGENTS.md` holds the hard-rule summary; this file holds implementation detail.

### Meniscus component contracts

Read these before changing controls or porting a consumer. Each contract exists
because a workaround previously lived in `rshell` or `rterm`.

- **Unified material invariant (`panel == pebble == well`):** Unless
  explicitly stated otherwise, Meniscus stacks pebbles on pebbles. Translucent
  panels (bar, popovers, toasts), pebbles (all buttons) and raised wells
  (`level::Well`) share the exact same translucent sea-glass texture, optical
  clarity and soft edge absorption from `SeaGlassMaterial` through
  `materials::paint_sea_glass_texture`, `sea_glass_surface_layer` and
  `pebble::face_layer`. Do not reintroduce separate recessed well pockets or
  glass materials.
- **Three primitives (Pebble / Widget / Well):**
  - **Pebble** is the only button style. Use `Shape::Circle` (1:1) for
    single-element actions (workspace numbers, play/pause, tray icons),
    `Shape::Capsule` for single-line text, and `Shape::Rounded`
    (`radii.button`) for multi-line tiles; `Style::circle()` and
    `Style::rounded()` are the ergonomic constructors. `Shape::Circle` enforces
    a fixed 1:1 target square and does not grow into an oval; `button::icon_button`
    uses Circle (use `button::button` / `Shape::Capsule` for multi-element
    content such as an icon plus counter so nothing clips). Ordinary idle
    Pebbles stay transparent/backgroundless; important buttons that should draw
    attention (Widget circular actions, workspace numbers, calendar today) opt
    into the resting sea-glass background and texture with `Style::raised(tokens)`.
    In solid/opaque fallbacks, tint hover, press and selection toward
    `tokens.accent` while leaving idle backgroundless Pebbles transparent. Keep
    one face, pointer light, focus ring and tilt pipeline across shapes; do not
    add a separate Utility, Droplet or Row face.
  - **Widget** is the flush status pill for live ambient readouts on a panel
    or bar (MPRIS, System Sensors). Use `widget::status` / `widget::Widget` /
    `widget::pill`: a flat, slightly darker tinted stadium pill with no carved
    inset border or shadow line, seating a circular Pebble on the left and
    quiet tabular metadata on the right, with an optional inline action.
  - **Well** is built with `level::Well::new(id)` and `.build(tokens)`, a
    raised Rounded-Rect Pebble container pairing a quiet `level::header`
    (icon, title, tabular value, chevron) with a fluid slider below.
    Interactive Wells (`on_click` set and not disabled) use `pebble::attach_face`
    so the outer hit target stays fixed while the face and children tilt; they
    expose `Role::Button` and a focus stop. Passive or disabled Wells expose no
    button role/focus stop and keep `block_panel_press`. Never stack another
    long Pebble button inside a Well. The slider stops mouse-down and click
    propagation so dragging never opens the detail view. Only the Well fluid
    slider keeps gentle liquid bounce; switches and read-only indicators use
    critically damped zero-bounce motion, and hard materials do not bounce.
- **Row press physics and accessibility:** `row::Row` uses the shared Pebble
  face and tilt pipeline with rounded-rectangle geometry (`radii.chip` selected,
  `radii.button` otherwise), replacing `controls::ghost_face_projective` and
  `controls::sea_glass_row_layer`. Only an interactive row with `on_click`
  installs pressure tracking. Passive rows (selected radios, selected list
  entries, unavailable rows without a click) must not animate as pressed.
  Disabled rows keep `block_panel_press` so they consume presses without
  depressing the panel. Keep focus ring, selection stone, layout and hit area.
  `Row::selected(bool)` sets default `aria_selected`; explicit
  `aria_selected`/`aria_toggled` overrides win in any builder order.
  `full_width(false)` and `stacked(true)` support fit-content stacked shortcut
  tiles; full-width single-line remains default.
- **Toast host rendering:** `toast::ToastRenderer` renders `ToastFrame { data,
  pose, coverage }` with `ToastLayout`, `ToastPresenter`, `ToastPresence` and
  `ToastMotion` on a host-owned surface. Meniscus never opens windows or layer
  surfaces. `toast::toast_card` takes explicit `coverage` and `on_hover` inputs
  matching `ToastRenderer::render`.
- **Projective control:** `materials::projective_control` returns a builder for
  the shared Pebble face with rounded bar/utility geometry (`radii.chip` on bar
  or selected controls, `radii.button` otherwise) and does not add press
  physics. Finish it with `materials::finish_projective_control`, or use
  `materials::projective_control_pressed` for a complete pressed control.
  Never ship a raw `projective_control` without a finalizer. Both finish paths
  use `pebble::attach_face` so the outer hit target stays fixed while the face,
  pressure layer and content tilt like `pebble::button`. `toggle::row` uses the
  same `pebble::attach_face` pipeline directly. Selected controls use the
  Pebble selected stone with an accent border only under high contrast;
  disabled controls are not focusable or tabbable and must not draw a flat
  background. Keep subtle hover and press feedback on selected controls.
- **Momentary vs toggle buttons:** `button::button`, `button::icon_button`,
  `button::styled`, `button::droplet` and `button::droplet_with_icon` take
  `selected: Option<bool>` and `enabled: bool`. `button::button`,
  `button::styled`, `button::droplet` and `button::droplet_with_icon` forward
  them to `pebble::button_with_style`; `button::icon_button` uses
  `Style::circle()` (1:1 circle) and `pebble::control_with_face`. Use `None`
  for momentary actions; `Some(bool)` is only for a real toggle. Toast close is
  momentary.
- **Panel emerge animation:** `PanelRenderer` and the frost panel builders must
  not hard-swap at `progress == 1.0`. Cross-dissolve the emerging blob into
  the final depth, shadows, rim and content; warm refraction for the final card
  shape during the emerge; scale `surface_rim` alpha with the transition
  opacity; keep the shortened popover open/close timing and reduced
  `page_fade_end`/`page_blob_opacity` tokens.
- **Tab ownership:** `tab::TabStyle` owns selected/inactive faces and ink,
  edges, shadow, radii, padding, close content and metrics. Express dark
  terminal `#242424` surfaces with `TabStyle`, never by cloning tokens or
  hiding the paper face. `tab::grouped_tabs` owns fixed-width grouped pane
  tabs, responsive overflow, drag reorder, Alt-hover reveal and title
  scrolling; applications supply generic labels/icons/callbacks. Legacy
  `tab_item`/`tab_panel` are deprecated.
- **Tab content rounding and fit:** Content placed inside a tab panel (such as
  terminal grids, web views, editors, or embedded surfaces) must fit inside the
  tab content area with rounded corners matching `TabStyle::panel_radius` (or
  the container's resolved inner radius) and overflow clipping enabled so sharp
  corners never poke past the folder sheet. When an embedded native/offscreen
  surface cannot be clipped by GPUI directly, apply matching rounded clipping
  at the surface or compositor layer and report any framework limitation
  upstream.
- **Blur capability and opaque fallback:** Report
  `tokens.set_compositor_blur(BlurCapability::Supported)` only after confirming
  the compositor blurs the window. Unknown, unsupported,
  `reduced_transparency`, `high_contrast`, `power_saver` and
  `Preferences::force_opaque` resolve materials, panels, pebbles, rows, tabs,
  OSD/tooltip/toast and `glass_window_background` to solid/opaque fallbacks.
  `force_opaque` is the host override when blur is advertised but renders
  badly.
- **Automatic compositor regions:** Components record semantic tag, bounds and
  radius during paint; Meniscus collects one ordered deduplicated list per
  window/frame with `on_next_frame`, and `compositor::configure_window` owns
  background appearance and overlay-split fallback. Hosts still own windows,
  layer surfaces, output routing and lifecycle. Do not make consumers
  hand-compute bounds for buttons, rows, panels, tabs, widgets, wells or
  chrome. Low-level `apply_regions`/`overlay_layer` stay for advanced hosts.
- **Optical stacking contract (`meniscus_material_manager_v1`):** Meniscus
  records panels, pebbles and raised wells bottom-to-top in paint order.
  Overlapping translucent sea-glass regions are intentional: rcomp must
  compound blur and absorption bottom-to-top across overlapping
  `meniscus_material_manager_v1` regions so stacked glass looks optically
  thicker rather than see-through glass-on-glass. Clients draw one tint per
  layer and never pre-multiply the stack.
