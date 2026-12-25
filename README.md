# Meniscus

Meniscus is the shared design system and GPUI component library for R-suite
applications. It provides display-independent design tokens, contrast math,
materials, interactive controls, typography resolution, and a working gallery.

## Workspace layout

| Path | Role |
| --- | --- |
| `core/` (`meniscus-core`) | sRGB color math, contrast floors, backdrop policy, radii, shadows, motion, tokens, preferences, `tokens.toml` manifest parsing, and NixOS policy loading. No GPUI, D-Bus, or Wayland dependency. |
| `client/` (`meniscus-client`) | Optional `org.meniscus.Appearance1` D-Bus subscriber with retry/backoff, signal-then-snapshot ordering and generation filtering. Keeps zbus out of `meniscus-core`. |
| `ui/` (`meniscus-ui`) | GPUI materials, controls, Lucide icons, rows, text input, River pebble buttons, panel geometry/refraction, OSD/tooltip/toast/dock presenters, month-grid calendar, compositor region adapter, focus rings, pressure handling, and Fontconfig/emoji font resolution. |
| `gallery/` (`meniscus-gallery`) | Default executable demonstrating every implemented control, material, overlay, panel region, font role, and appearance preference. |
| `module.nix` | NixOS module exposing `programs.meniscus.reducedMotion` (writes `/etc/meniscus/policy.json` only when set). |
| `docs/design-guide.md` | Adopted material, control, interaction, and consumer-porting rules. |
| `docs/typography.md` | System font-role rules (interface, serif, monospace, emoji). |
| `docs/mocks/gallery.html` | HTML reference mock for the gallery. |
| `docs/mocks/kit/` | Shared HTML/CSS/JS mock kit (`tokens.css` generated from `core/src/theme/css.rs`) for meniscus and consumer apps. See [docs/mocks/kit/README.md](docs/mocks/kit/README.md). |
| `agents/README.md` | Shared agent topic notes and R-suite setup rules. |
| `PLAN.md` | Architecture, milestones, and verification policy. |

## Quick start

Use the Nix development shell or build the packaged gallery directly:

```sh
# Build and run the gallery with Nix
nix build .# --no-link
nix run .#

# Run the gallery from Cargo inside the dev shell
nix develop --command cargo run --locked

# Run the optional compositor adapter demo (works without rcomp)
nix develop --command cargo run --locked --example compositor_adapter -p meniscus-gallery

# Build only the display-independent core crate
nix develop --command cargo build --locked -p meniscus-core
```

## Using Meniscus in another crate

The `retblast/gpui` fork keeps `main` as a mirror of upstream GPUI. Meniscus
and R-suite work lives on its `meniscus` branch, which is rebased onto upstream
`main`. Pin consumers to a commit from that branch; the revision lives in
[`ui/Cargo.toml`](ui/Cargo.toml).

Pin the consuming application to the same `retblast/gpui` revision as
`meniscus-ui`. Two different GPUI revisions compile two incompatible sets of
GPUI types.

```toml
[dependencies]
meniscus-core = { git = "https://github.com/retblast/meniscus.git", rev = "<pin>" }
meniscus-ui = { git = "https://github.com/retblast/meniscus.git", rev = "<pin>" }
gpui = { git = "https://github.com/retblast/gpui.git", rev = "dc69d4533bc5177ff069d9de27ee47779cb5d7db" }
gpui_platform = { git = "https://github.com/retblast/gpui.git", rev = "dc69d4533bc5177ff069d9de27ee47779cb5d7db", features = ["wayland"] }
```

Minimal token and control usage:

```rust
use meniscus_core::theme::{BlurCapability, Meniscus, Preferences, Tokens};
use meniscus_ui::{button, materials, pebble};

let mut tokens = Tokens::new(
    Meniscus::default(),
    Preferences {
        reduced_motion: true,
        ..Preferences::default()
    },
);
// Report the compositor capability after querying it. Unknown or unsupported
// blur uses opaque fallbacks; never expose translucent surfaces over no blur.
tokens.set_compositor_blur(BlurCapability::Supported);
let card = materials::paper_card(&tokens);
let action = button::droplet(
    "apply",
    "Apply",
    "Apply",
    button::Tone::Accent,
    None,
    true,
    &tokens,
    |_, _, _| {},
);
let tile = pebble::button_with_style(
    "terminal-shortcut",
    "Terminal shortcut",
    "Terminal",
    None,
    true,
    pebble::Style::rounded(),
    &tokens,
    |_, _, _| {},
);
```

Resolve suite fonts once at startup and store them as a GPUI global:

```rust
let families = meniscus_ui::fonts::FontPreferences::default().resolve_fontconfig();
cx.set_global(families);
```

See [docs/design-guide.md](docs/design-guide.md) for which material or control
to choose, required states, and boundaries when porting `rshell` or `rterm`.

### Consumer contracts

- **Material invariant:** Panels, Pebbles and raised Wells share one
  translucent sea-glass texture, optical clarity and soft edge absorption.
- **Three primitives:** Pebble is the only button style (`Shape::Circle` 1:1
  for single-element actions, `Shape::Capsule` for single-line text,
  `Shape::Rounded` for multi-line tiles; `Style::rounded()` and
  `Style::circle()` are the ergonomic constructors). `widget::status` builds
  the flush tinted stadium status pill with a circular Pebble and tabular
  metadata. `level::Well` builds the raised Rounded-Rect Pebble Well with a
  quiet `level::header` and fluid slider; interactive Wells tilt through
  `pebble::attach_face`, and the slider stops click propagation.
- **Optical stacking:** Compositor regions are ordered bottom-to-top; rcomp
  compounds blur and absorption across overlapping `meniscus_material_manager_v1`
  regions so stacked sea-glass looks optically thicker.
- **Row:** `row::Row` uses the shared Pebble face with rounded-rectangle
  geometry and only applies projective press physics when `on_click` is set;
  passive rows stay still, and disabled rows keep `block_panel_press`.
  `selected(bool)` also sets default `aria_selected` while explicit
  `aria_selected`/`aria_toggled` overrides win. Use `full_width(false)` and
  `stacked(true)` for fit-content shortcut tiles.
- **Toast motion:** Use `toast::ToastRenderer` with `ToastFrame { data, pose }`,
  `ToastPresenter`, `ToastPresence` and `ToastMotion` on a host-owned surface.
  `toast_card` remains for simple static cards. Meniscus never opens windows or
  layer surfaces.
- **Projective control:** `materials::projective_control` returns the shared
  Pebble face only. Finish it with `materials::finish_projective_control`, or
  use `materials::projective_control_pressed` for a complete pressed control.
  Selected controls keep the high-contrast edge only; disabled controls are not
  focusable and do not draw a flat background.
- **Button ARIA:** `button::button`, `button::icon_button`, `button::styled`,
  `button::droplet` and `button::droplet_with_icon` take `selected: Option<bool>`
  and `enabled: bool`. Use `None` for momentary actions and `Some(bool)` only
  for toggles. `button::icon_button` uses `Style::circle()` (1:1 circle) and
  `pebble::control_with_face`.
- **Tabs:** `tab::TabStyle` owns the paper-tab face, ink, edges, shadow, radii,
  padding and close content (including dark terminal surfaces). `tab_folder`
  and `tab_folder_styled` build one connected sheet whose entries may carry
  grouped panes; `tab::grouped_tabs` remains available for fixed-width grouped
  strips with overflow, drag reorder, Alt-hover reveal and title scrolling.
  `tab_item` and `tab_panel` are deprecated.
- **Blur capability:** Call `tokens.set_compositor_blur(BlurCapability::Supported)`
  only when the compositor blurs this window. Unknown, unsupported,
  `reduced_transparency`, `high_contrast`, `power_saver` and
  `Preferences::force_opaque` all use opaque fallbacks and
  `WindowBackgroundAppearance::Opaque`.
- **Compositor regions:** Components record their own `SurfaceRegion` hints
  while painting and Meniscus flushes one ordered deduplicated list per
  window/frame. Call `compositor::configure_window(window, tokens, split)` for
  layer-split and background integration; the host still owns windows and
  layer-surface lifecycle. Low-level `apply_regions`/`overlay_layer` APIs stay
  available for advanced hosts.

## Verification

Run from the repository root inside `nix develop`:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
    cargo test --workspace --locked
cargo build --locked
scripts/smoke-gallery
scripts/compare-gallery --page Buttons   # also: Inputs, Materials, Type, Tabs, Overlays, Panels
nix flake check --no-update-lock-file
```

## License

MIT. See [LICENSE](LICENSE).
