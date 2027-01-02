# Handoff: Toast Alt-hover pin

## Status

Deferred in this branch to avoid merge conflicts with active dirty edits to
`ui/src/toast.rs` in the `list_open_issues` worktree (issues `#127` / `#128`).

## Scope when `list_open_issues` lands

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
