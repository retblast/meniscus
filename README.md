# Meniscus

Meniscus is the shared design system and GPUI component library for R-suite
applications. It provides display-independent design tokens, contrast math,
materials, interactive controls, typography resolution, and a working gallery.

## Workspace layout

| Path | Role |
| --- | --- |
| `core/` (`meniscus-core`) | sRGB color math, contrast floors, backdrop policy, radii, shadows, motion, tokens, preferences, `tokens.toml` manifest parsing, and NixOS policy loading. No GPUI, D-Bus, or Wayland dependency. |
| `client/` (`meniscus-client`) | Optional `org.meniscus.Appearance1` D-Bus subscriber with retry/backoff, signal-then-snapshot ordering and generation filtering. Keeps zbus out of `meniscus-core`. |
| `ui/` (`meniscus-ui`) | GPUI materials, controls, Lucide icons, rows, text input, River pebble buttons, panel geometry/refraction, OSD/tooltip/toast/dock presenters, month-grid calendar, focus rings, pressure handling, and Fontconfig/emoji font resolution. |
| `gallery/` (`meniscus-gallery`) | Default executable demonstrating every implemented control, material, overlay, panel region, font role, and appearance preference. |
| `module.nix` | NixOS module exposing `programs.meniscus.reducedMotion` (writes `/etc/meniscus/policy.json` only when set). |
| `docs/design-guide.md` | Adopted material, control, interaction, and consumer-porting rules. |
| `docs/typography.md` | System font-role rules (interface, serif, monospace, emoji). |
| `docs/mocks/gallery.html` | HTML reference mock for the gallery. |
| `docs/mocks/kit/` | Shared HTML/CSS/JS mock kit (`tokens.css` generated from `core/src/theme/css.rs`) for meniscus and consumer apps. See [docs/mocks/kit/README.md](docs/mocks/kit/README.md). |
| `PLAN.md` | Architecture, milestones, and verification policy. |

## Quick start

Use the Nix development shell or build the packaged gallery directly:

```sh
# Build and run the gallery with Nix
nix build .# --no-link
nix run .#

# Run the gallery from Cargo inside the dev shell
nix develop --command cargo run --locked

# Build only the display-independent core crate
nix develop --command cargo build --locked -p meniscus-core
```

## Using Meniscus in another crate

Cargo ignores `[patch.crates-io]` inside a dependency's workspace. Add the
matching patch pair to every consuming workspace root until projective
transforms and radial light live in a shared upstream GPUI repository.

```toml
[dependencies]
meniscus-core = { git = "https://github.com/retblast/meniscus.git", rev = "<pin>" }
meniscus-ui = { git = "https://github.com/retblast/meniscus.git", rev = "<pin>" }
gpui-kit = { version = "=0.9.0", default-features = false, features = ["component", "assets"] }

[patch.crates-io]
gpui-pre = { git = "https://github.com/retblast/rshell.git", rev = "1b600c7f22f9bf4f474c39cf8c1b4c48f5d43fd1" }
gpui-pre-wgpu = { git = "https://github.com/retblast/rshell.git", rev = "1b600c7f22f9bf4f474c39cf8c1b4c48f5d43fd1" }
```

Minimal token and control usage:

```rust
use meniscus_core::theme::{Meniscus, Preferences, Tokens};
use meniscus_ui::{controls, materials, pebble};

let tokens = Tokens::new(
    Meniscus::default(),
    Preferences {
        reduced_motion: true,
        ..Preferences::default()
    },
);
let card = materials::paper_card(&tokens);
let action = controls::droplet_button("apply", "Apply", controls::Tone::Accent, &tokens);
```

Resolve suite fonts once at startup and store them as a GPUI global:

```rust
let families = meniscus_ui::fonts::FontPreferences::default().resolve_fontconfig();
cx.set_global(families);
```

See [docs/design-guide.md](docs/design-guide.md) for which material or control
to choose, required states, and boundaries when porting `rshell` or `rterm`.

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
