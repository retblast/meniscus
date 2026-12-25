# Meniscus HTML Mock Kit

Shared HTML, CSS, and optional JavaScript for Meniscus and R-suite consumer mocks.

The kit implements the adopted **matte sea-glass** and **optical clear pebble** recipes from [docs/design-guide.md](../../design-guide.md) and [docs/mocks/tactile-pebble.html](../tactile-pebble.html). Do not use the legacy glossy/candy highlights from `docs/mocks/gallery.html`.

## Files

- `tokens.css` — Generated CSS custom properties (`--mn-*`) from `core/src/theme/css.rs`. Do not edit by hand.
- `galaxy.png` — Shared galaxy backdrop used by the gallery and consumer blur/refraction previews.
- `states.css` — State modifiers (`body.contrast`, `body.solid`, `body.reduced`, `body.reduced-motion`, focus-visible ring, disabled opacity).
- `components.css` — Reusable layout and control classes:
  - Layout: `.mn-frame`, `.mn-tools`, `.mn-actions`, `.mn-card`, `.mn-dark-frost`.
  - Sea-glass buttons: `.mn-pebble` is the one button style; `.mn-pebble.rounded` (`radii.button`) selects the multi-line/tall tile silhouette and `.mn-pebble.optical` is clear at rest; `.mn-pebble.primary` / `.mn-pebble.accent` / `.mn-pebble.danger` are filled style variants and `.mn-pill` is the filled-pill customization recipe.
  - Three primitives: `.mn-widget` is the flush tinted status stadium pill with a circular `.mn-pebble` and `.mn-widget-meta` tabular metadata; `.mn-well` is the raised sea-glass Rounded-Rect Pebble holding a quiet header and fluid slider. Panels, pebbles and wells share the same sea-glass texture and soft edge absorption.
  - Mineral tones: `.mn-tone-slate`, `.mn-tone-ocean`, `.mn-tone-sage`, `.mn-tone-amber`, `.mn-tone-rose`, `.mn-tone-plum`, `.mn-tone-graphite`.
  - Inputs and switches: `.mn-field` / `.mn-sea-field` (recessed sea-glass input well), `.mn-toggle`, `.mn-tabs`, `.mn-well`.
  - Rows: `.mn-row` (hover, `.selected` via `aria-selected`/`aria-pressed`, disabled via `aria-disabled`, focus-visible ring). `.mn-row-tile` holds a compact stacked shortcut with `.mn-row-secondary`.
  - Grouped tabs: `.mn-tab-group` / `.mn-tab` / `.mn-tab-pane` and the `.terminal` dark-surface variant (`#242424` with light ink) mirror `meniscus_ui::tab::grouped_tabs` and `TabStyle`.
  - Overlays and dock: `.mn-osd`, `.mn-tooltip`, `.mn-toast`, `.mn-dock-tile`, `.mn-dock-dot`.
- Token additions for new surfaces live in `tokens.css` (`--mn-text-cursor`, `--mn-drag-rail`, `--mn-drag-card`).
- `controls.js` — Optional ES module helper for global cursor light (`--lx`, `--ly`), sea-glass pebble pointer tilt/recede (`--mx`, `--my`, `--tz`, `--rx`, `--ry`), and accessible toggle/tab state switching.

## Usage

Link the stylesheets in order from your mock HTML:

```html
<link rel="stylesheet" href="path/to/docs/mocks/kit/tokens.css">
<link rel="stylesheet" href="path/to/docs/mocks/kit/states.css">
<link rel="stylesheet" href="path/to/docs/mocks/kit/components.css">
```

For stationary hit targets during projective tilt, wrap the button label in `<span class="face">`:

```html
<button class="mn-pebble primary" type="button">
	<span class="face">Apply</span>
</button>
```

Optional interaction helper:

```html
<script type="module">
	import { bindPressLight, bindToggles, bindTabs } from "./path/to/docs/mocks/kit/controls.js";
	bindPressLight();
	bindToggles();
	bindTabs();
</script>
```

## Pinning a Meniscus Revision

Consumer apps should record the exact Meniscus commit SHA their mock targets in the mock header comment or README.

## Regenerating `tokens.css`

When shared tokens in `core/src/theme/` change, regenerate `tokens.css` and run the verification test:

```sh
MENISCUS_UPDATE_TOKENS_CSS=1 cargo test -p meniscus-core --locked test_core_theme_css_tokens_file_matches_generated
```
