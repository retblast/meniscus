# Handoff: Toast Alt-hover pin

## Status

Ready to implement on top of `origin/main` (`e9fb52d`, `v0.5.0`). The earlier
`list_open_issues` toast refactor (`#127` / `#128`) has now merged into `main`,
so `ui/src/toast.rs` no longer has active branch conflicts.

## Scope

Implement Alt-hover pin/unpin on the toast dismiss button in `ui/src/toast.rs`:

1. **Icons:** Reuse `IconName::Pin` and `IconName::PinOff` (`ui/src/icons.rs:1515-1516`).
2. **State:** Reuse `ToastData::persistent()` to mark a toast pinned or unpinned.
3. **Alt-modifier probe:** Copy the inert `canvas` + `window.on_window_modifiers_changed` pattern from `ui/src/theme/tab_group.rs:1166-1195` so hovering the dismiss button while focus is elsewhere still updates on Alt press/release.
4. **Interaction:**
   - While hovered with Alt held, swap the `X` dismiss icon to `IconName::Pin` (or `IconName::PinOff` when the toast is already persistent).
   - Clicking while armed toggles the toast's persistent state instead of dismissing it.
   - Preserve hover-hold freeze so the toast does not auto-dismiss while the pointer stays over it.
   - Provide a keyboard-accessible pin/unpin path alongside the pointer interaction.
5. **Docs and gallery:**
   - Update `agents/consumer-ui.md` with the updated toast behavior.
   - Add or update a toast pin demonstration in `gallery/src/pages.rs`.

## Verification

Run the standard workspace checks after applying the patch:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY \
    -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
    cargo test --workspace --locked
```
