# Meniscus roadmap

Meniscus defines how R-suite applications look and behave. A user who learns one
application should recognize the same actions, feedback and settings in the next.
The current milestone is a reusable Rust library and a native component gallery.
Keep changes in Meniscus. Application adoption and configuration overlays come later.

## Progress

Update this table after each verified milestone. Record the check and its scope,
the remaining gap and the next action. Check the current tree and running jobs
before resuming. A successful build alone cannot establish visual parity.

| Area | State | Evidence and next action |
| --- | --- | --- |
| Repository | Local development | Public remote created. No release or consumer migration yet. Decide licensing before distribution. |
| Design foundations | Implemented | 271149f and 9d42a69. Core tests cover colour, contrast, geometry, motion, preferences, policy and manifest validation. |
| GPUI materials and controls | Extracted | 03d5c94. Workspace tests passed for 85 core and 42 UI cases. Inspect native output. |
| River pebble | Implemented | State test passed. Compare hover, press, focus and selection with the mock. |
| Gallery | Parity open | 85 core and 44 UI tests passed. Tab then Enter adds a tab in Cage. Nine of 14 initial layout boxes match at 1280 × 720. Inspect text sizing for add, pin, close, count and reset. Pixel comparison also fails. |
| NixOS | Partial | Development shell, core check and reduced-motion lock exist. Verify the gallery build and package it separately. |
| Typography | Implemented in gallery | [Role rules](docs/typography.md). Fontconfig resolves all four roles. Shell preference UI and live propagation remain deferred. |
| Design guide | Planned | Reconcile the two source documents, record adopted rules and link each control to its tests and gallery example. |
| Application adoption | Deferred | Migrate rshell and rterm separately after the library stabilizes and the owner requests integration. |
| Preference overlays | Deferred until last | Define file ownership, precedence and rollback before adding UI or persistence. |

## Design contract

1. Content has priority. Use solid paper for sustained work, glass for ambient
   surfaces, frost for temporary panels and droplets for primary actions.
2. Motion shows origin and continuity. Let a second input interrupt a transition.
   Preserve the hit target during pressure. Reduced motion preserves the action.
3. Users can predict focus, dismissal and recovery across applications. Escape
   dismisses the innermost transient surface and returns focus to its trigger.
4. Preserve user work. Show failures where recovery is possible. Keep optional
   desktop services optional. Applications must work without rshell.
5. Verify contrast, keyboard operation, motion, interaction latency and native
   rendering. Measure performance before promising a budget.

## Sources and boundaries

- The extraction baseline is retblast/rshell at 1b600c7. Compare its theme,
  design language and HIG with the design revision e48ddb1. Keep proposals
  distinct from adopted rules. Do not copy shell-specific behavior into core.
- The River pebble reference is retblast/rterm at 0eea4c3 in
  `docs/design/rcode-rterm.html`, lines 209–266 and the pressure handlers.
  Toolbar, new-tab and footer tools are clear at rest. Selection is inset.
  Hover and keyboard focus raise the face. Pressure reverses the light.
  Keep these separate from the cool-mist primary action in the shell study.
- Core resolves tokens without GPUI. UI draws materials, controls and motion.
  Keep compositor ownership, wallpaper sampling, file locations, terminal
  colours and domain actions in consumers. Accept explicit inputs.
- Both applications patch GPUI. A Cargo dependency cannot impose its workspace
  patches on a consuming root. Test a standalone consumer with the matching
  renderer. Resolve the radial-light difference before migrating rterm.
  Eventually give the renderer a shared upstream independent of the shell.

## Delivery order

For each UI milestone, make the HTML reference first. Verify the compiled
application against it at 1:1 using measured geometry, state and pixel diffs.
Track any mismatch until resolved.

1. Finish materials and interactive controls. Check paper, glass, frost, droplets,
   River pebble, segmented controls, toggles, sliders, fields and focus rings.
   Review exported types and document the minimum consumer setup.
2. Use the native gallery as the acceptance surface. Capture normal and narrow
   layouts, light and dark backdrops, reduced motion, reduced transparency and
   high contrast. Test pointer, keyboard, cancellation and interrupted input.
   Add reproducible Nix builds, CI and visual regression fixtures.
3. Publish a versioned design guide and HIG after review. Tag a release only
   after compatibility and licensing review. Pin consumer upgrades explicitly.
   First migrate rshell behind a compatibility module. Then remove duplicated
   rterm chrome while preserving its terminal palette. Compare before and after.
4. Grow shared application behavior from real use cases. Candidates include
   commands, menus, settings, search, dialogs, shortcuts, recovery messages,
   localization, accessibility and appearance subscriptions. Add an app or
   desktop crate when two clients need the same behavior. Keep optional
   integrations out of the core dependency graph.
5. Finish declarative settings. Separate a locked policy from an organization
   default. A lock wins over all edits. Otherwise resolve a temporary preview,
   saved per-user override, managed default and built-in default in that order.
   Show the source, effective value and management option. Distinguish discard
   preview from revert to managed default. Remove only the relevant override.
   Never rewrite generated files or the Nix store. Test explicit false, absent
   keys, policy changes, stale reads, invalid files, restart and rollback.
   Preserve independent app use on systems without Nix.

## Gallery verification

From the development shell, run `cargo build --locked -p meniscus-ui --example gallery`
then `scripts/compare-gallery`. Provide Chromium or Google Chrome on PATH. Set
`MENISCUS_RENDER_NODE` to a render device if the headless backend requires one.
The script uses a private home, bus and compositor. It records the initial HTML
and native screenshots, measured layout, state and difference image under
`target/parity/`. Use `--compare-only` to recheck those artifacts. A nonzero
result means the reference has not passed. The static check does not verify
transitions or keyboard behavior. Capture those separately.
