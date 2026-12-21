# Meniscus HTML Mock Kit

Shared HTML, CSS, and optional JavaScript for Meniscus and R-suite consumer mocks.

## Files

- `tokens.css` — Generated CSS custom properties (`--mn-*`) from `core/src/theme/css.rs`. Do not edit by hand.
- `states.css` — State modifiers (`body.contrast`, `body.solid`, `body.reduced`, focus-visible ring, disabled opacity).
- `components.css` — Reusable layout and control classes (`.mn-frame`, `.mn-tools`, `.mn-actions`, `.mn-card`, `.mn-btn`, `.mn-pill`, `.mn-toggle`, `.mn-tabs`, `.mn-field`, `.mn-well`, `.mn-pebble`).
- `controls.js` — Optional ES module helper for pointer press-light tracking and accessible toggle/tab state switching.

## Usage

Link the stylesheets in order from your mock HTML:

```html
<link rel="stylesheet" href="path/to/docs/mocks/kit/tokens.css">
<link rel="stylesheet" href="path/to/docs/mocks/kit/states.css">
<link rel="stylesheet" href="path/to/docs/mocks/kit/components.css">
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
