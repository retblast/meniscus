//! Shared context-menu / submenu primitives.

use std::sync::Arc;

use gpui::{App, ClickEvent, IntoElement, SharedString, Window, div, prelude::*, px};

use crate::icons::IconName;
use crate::row::Row;
use crate::theme::{Tokens, panel};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuItemKind {
    Action,
    Separator,
    Submenu,
}

#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub shortcut: Option<SharedString>,
    pub disabled: bool,
    pub selected: Option<bool>,
    pub aria_keyshortcuts: Option<SharedString>,
    pub children: Vec<MenuEntry>,
    pub kind: MenuItemKind,
}

impl MenuEntry {
    pub fn action(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
            selected: None,
            aria_keyshortcuts: None,
            children: Vec::new(),
            kind: MenuItemKind::Action,
        }
    }

    pub fn separator() -> Self {
        Self {
            id: SharedString::default(),
            label: SharedString::default(),
            icon: None,
            shortcut: None,
            disabled: true,
            selected: None,
            aria_keyshortcuts: None,
            children: Vec::new(),
            kind: MenuItemKind::Separator,
        }
    }

    pub fn submenu(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        children: Vec<MenuEntry>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
            selected: None,
            aria_keyshortcuts: None,
            children,
            kind: MenuItemKind::Submenu,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn aria_keyshortcuts(mut self, shortcuts: impl Into<SharedString>) -> Self {
        self.aria_keyshortcuts = Some(shortcuts.into());
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuKey {
    Up,
    Down,
    Right,
    Left,
    Enter,
    Escape,
    Char(char),
}

#[derive(Clone, Debug, Default)]
pub struct MenuState {
    pub open_path: Vec<usize>,
    pub active_index: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MenuKeyOutcome {
    None,
    Select(usize),
    OpenSubmenu(usize),
    CloseSubmenu,
    Dismiss,
    Move(usize),
}

pub fn next_enabled_index(
    entries: &[MenuEntry],
    current: Option<usize>,
    delta: i32,
) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    if delta == 0 {
        return current.filter(|i| {
            entries
                .get(*i)
                .is_some_and(|e| !e.disabled && e.kind != MenuItemKind::Separator)
        });
    }
    let len = entries.len() as i32;
    let start = current
        .map(|i| i as i32)
        .unwrap_or(if delta > 0 { -1 } else { len });
    let step = if delta > 0 { 1 } else { -1 };
    let mut i = (start + delta).rem_euclid(len);
    for _ in 0..entries.len() {
        let entry = &entries[i as usize];
        if !entry.disabled && entry.kind != MenuItemKind::Separator {
            return Some(i as usize);
        }
        i = (i + step).rem_euclid(len);
    }
    None
}

pub fn type_ahead_index(entries: &[MenuEntry], ch: char, current: Option<usize>) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    let lower = ch.to_lowercase().next().unwrap_or(ch);
    let start = current.map(|i| i + 1).unwrap_or(0);
    let n = entries.len();
    for offset in 0..n {
        let idx = (start + offset) % n;
        let entry = &entries[idx];
        if entry.disabled || entry.kind == MenuItemKind::Separator {
            continue;
        }
        let first = entry
            .label
            .chars()
            .next()
            .map(|c| c.to_lowercase().next().unwrap_or(c));
        if first == Some(lower) {
            return Some(idx);
        }
    }
    None
}

fn try_open_submenu(state: &mut MenuState, entries: &[MenuEntry], index: usize) -> bool {
    let Some(entry) = entries.get(index) else {
        return false;
    };
    if entry.disabled || entry.kind != MenuItemKind::Submenu || entry.children.is_empty() {
        return false;
    }
    if state.open_path.last() == Some(&index) {
        return false;
    }
    state.open_path.push(index);
    true
}

pub fn handle_menu_key(
    state: &mut MenuState,
    entries: &[MenuEntry],
    key: MenuKey,
) -> MenuKeyOutcome {
    match key {
        MenuKey::Escape => {
            state.open_path.clear();
            state.active_index = None;
            MenuKeyOutcome::Dismiss
        }
        MenuKey::Up => {
            let idx = next_enabled_index(entries, state.active_index, -1);
            if let Some(i) = idx {
                state.active_index = Some(i);
                MenuKeyOutcome::Move(i)
            } else {
                MenuKeyOutcome::None
            }
        }
        MenuKey::Down => {
            let idx = next_enabled_index(entries, state.active_index, 1);
            if let Some(i) = idx {
                state.active_index = Some(i);
                MenuKeyOutcome::Move(i)
            } else {
                MenuKeyOutcome::None
            }
        }
        MenuKey::Right => {
            if let Some(i) = state.active_index
                && try_open_submenu(state, entries, i)
            {
                MenuKeyOutcome::OpenSubmenu(i)
            } else {
                MenuKeyOutcome::None
            }
        }
        MenuKey::Left => {
            if !state.open_path.is_empty() {
                state.open_path.pop();
                return MenuKeyOutcome::CloseSubmenu;
            }
            MenuKeyOutcome::None
        }
        MenuKey::Enter => {
            if let Some(i) = state.active_index {
                if entries
                    .get(i)
                    .is_some_and(|e| e.kind == MenuItemKind::Submenu)
                {
                    if try_open_submenu(state, entries, i) {
                        return MenuKeyOutcome::OpenSubmenu(i);
                    }
                    return MenuKeyOutcome::None;
                }
                if !entries.get(i).map(|e| e.disabled).unwrap_or(true) {
                    return MenuKeyOutcome::Select(i);
                }
            }
            MenuKeyOutcome::None
        }
        MenuKey::Char(c) => {
            if let Some(i) = type_ahead_index(entries, c, state.active_index) {
                state.active_index = Some(i);
                MenuKeyOutcome::Move(i)
            } else {
                MenuKeyOutcome::None
            }
        }
    }
}

fn entry_row_id(entry_id: &SharedString, fallback: String) -> SharedString {
    if entry_id.is_empty() {
        fallback.into()
    } else {
        entry_id.clone()
    }
}

pub fn menu_panel(
    id: impl Into<SharedString>,
    entries: &[MenuEntry],
    open_submenu_index: Option<usize>,
    active_index: Option<usize>,
    tokens: &Tokens,
    on_select: impl Fn(&[usize]) + 'static,
    on_toggle_submenu: impl Fn(usize) + 'static,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let on_select = Arc::new(on_select);
    let on_toggle_submenu = Arc::new(on_toggle_submenu);
    let separator_color = if tokens.preferences().high_contrast {
        crate::theme::materials::to_rgba(tokens.fallbacks.edge)
    } else {
        crate::theme::materials::to_rgba(tokens.hairline)
    };
    let mut content = div().flex().flex_col();
    for (i, entry) in entries.iter().enumerate() {
        match entry.kind {
            MenuItemKind::Separator => {
                content = content.child(div().h_px().bg(separator_color));
            }
            _ => {
                let expanded = open_submenu_index == Some(i);
                let is_submenu = entry.kind == MenuItemKind::Submenu;
                // Keyboard active highlight wins over (and combines with)
                // entry.selected: `entry.selected == Some(false)` must not
                // erase an active_index highlight.
                let selected = active_index == Some(i) || entry.selected.unwrap_or(false);
                let mut row = Row::new(
                    entry_row_id(&entry.id, format!("{id}-{i}")),
                    entry.label.clone(),
                )
                .selected(selected)
                .disabled(entry.disabled);
                if entry.disabled && selected {
                    row = row.aria_selected(false);
                }
                if let Some(shortcuts) = &entry.aria_keyshortcuts {
                    row = row.aria_keyshortcuts(shortcuts.clone());
                }
                if let Some(icon) = entry.icon {
                    row = row.leading_icon(icon);
                } else if is_submenu {
                    row = row.leading_icon(IconName::ChevronRight);
                }
                if let Some(shortcut) = &entry.shortcut {
                    row = row.trailing_hint(shortcut.clone());
                } else if is_submenu {
                    row = row.trailing_hint("›");
                }
                if !entry.disabled {
                    if is_submenu {
                        let callback = on_toggle_submenu.clone();
                        row = row.on_click(move |_, _, _| callback(i));
                    } else {
                        let callback = on_select.clone();
                        row = row.on_click(move |_, _, _| callback(&[i]));
                    }
                }
                content = content.child(row.build(tokens));
                if expanded {
                    for (child_index, child) in entry.children.iter().enumerate() {
                        if child.kind == MenuItemKind::Separator {
                            content = content.child(div().h_px().bg(separator_color));
                            continue;
                        }
                        let mut child_row = Row::new(
                            entry_row_id(&child.id, format!("{id}-{i}-{child_index}")),
                            child.label.clone(),
                        )
                        .disabled(child.disabled);
                        if let Some(selected) = child.selected {
                            child_row = child_row.selected(selected);
                        }
                        if child.disabled && child.selected == Some(true) {
                            child_row = child_row.aria_selected(false);
                        }
                        if let Some(shortcuts) = &child.aria_keyshortcuts {
                            child_row = child_row.aria_keyshortcuts(shortcuts.clone());
                        }
                        if let Some(icon) = child.icon {
                            child_row = child_row.leading_icon(icon);
                        }
                        if let Some(shortcut) = &child.shortcut {
                            child_row = child_row.trailing_hint(shortcut.clone());
                        }
                        if !child.disabled && child.kind == MenuItemKind::Action {
                            let callback = on_select.clone();
                            child_row =
                                child_row.on_click(move |_, _, _| callback(&[i, child_index]));
                        }
                        content = content.child(child_row.build(tokens));
                    }
                }
            }
        }
    }
    panel::frost_panel(id, 1.0, content, tokens)
}

/// Click handler for a [`SimpleMenuItem`].
pub type MenuClickHandler = Arc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One pointer-driven menu item. No [`MenuState`] or keyboard handling.
///
/// Separator items ignore the `action`/`icon`/`shortcut`/`on_click`
/// builders: [`simple_menu_panel`] renders them as a hairline and drops
/// any label, icon, shortcut, selection, or handler set on the item.
/// Only [`MenuItemKind::Action`] and [`MenuItemKind::Separator`] can be
/// constructed; `kind` is private so callers cannot build a `Submenu`
/// variant that `simple_menu_panel` does not render.
#[derive(Clone)]
pub struct SimpleMenuItem {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub shortcut: Option<SharedString>,
    pub aria_keyshortcuts: Option<SharedString>,
    pub selected: Option<bool>,
    pub disabled: bool,
    kind: MenuItemKind,
    pub on_click: Option<MenuClickHandler>,
}

impl std::fmt::Debug for SimpleMenuItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimpleMenuItem")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("icon", &self.icon)
            .field("shortcut", &self.shortcut)
            .field("aria_keyshortcuts", &self.aria_keyshortcuts)
            .field("selected", &self.selected)
            .field("disabled", &self.disabled)
            .field("kind", &self.kind)
            .field("on_click", &self.on_click.as_ref().map(|_| "..."))
            .finish()
    }
}

impl SimpleMenuItem {
    pub fn action(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            aria_keyshortcuts: None,
            selected: None,
            disabled: false,
            kind: MenuItemKind::Action,
            on_click: None,
        }
    }

    pub fn separator() -> Self {
        Self {
            id: SharedString::default(),
            label: SharedString::default(),
            icon: None,
            shortcut: None,
            aria_keyshortcuts: None,
            selected: None,
            disabled: true,
            kind: MenuItemKind::Separator,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn aria_keyshortcuts(mut self, shortcuts: impl Into<SharedString>) -> Self {
        self.aria_keyshortcuts = Some(shortcuts.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Arc::new(handler));
        self
    }
}

/// Pointer-driven menu panel. Use for simple menus with per-item closures.
///
/// Each non-separator row is wrapped in `.occlude()` so a pointer press on
/// the row is captured by that row (and its `on_click` handler) instead of
/// falling through to elements behind the panel.
pub fn simple_menu_panel(
    id: impl Into<SharedString>,
    items: Vec<SimpleMenuItem>,
    tokens: &Tokens,
) -> impl IntoElement {
    let id: SharedString = id.into();
    let separator_color = if tokens.preferences().high_contrast {
        crate::theme::materials::to_rgba(tokens.fallbacks.edge)
    } else {
        crate::theme::materials::to_rgba(tokens.hairline)
    };
    let mut content = div().flex().flex_col().w(px(240.)).p(px(8.)).gap(px(2.));
    for (i, item) in items.into_iter().enumerate() {
        if item.kind == MenuItemKind::Separator {
            content = content.child(div().h_px().bg(separator_color));
            continue;
        }
        let row_id = entry_row_id(&item.id, format!("{id}-{i}"));
        let mut row = Row::new(row_id, item.label).disabled(item.disabled);
        if let Some(selected) = item.selected {
            row = row.selected(selected);
        }
        if item.disabled && item.selected == Some(true) {
            row = row.aria_selected(false);
        }
        if let Some(icon) = item.icon {
            row = row.leading_icon(icon);
        }
        if let Some(shortcut) = item.shortcut {
            row = row.trailing_hint(shortcut);
        }
        if let Some(shortcuts) = item.aria_keyshortcuts {
            row = row.aria_keyshortcuts(shortcuts);
        }
        if !item.disabled
            && let Some(handler) = item.on_click
        {
            row = row.on_click(move |event, window, cx| handler(event, window, cx));
        }
        content = content.child(div().occlude().child(row.build(tokens)));
    }
    panel::frost_panel(id, 1.0, content, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<MenuEntry> {
        vec![
            MenuEntry::action("a", "Apple"),
            MenuEntry::separator(),
            MenuEntry::action("b", "Banana").disabled(true),
            MenuEntry::submenu("s", "Settings", vec![MenuEntry::action("x", "X")]),
        ]
    }

    #[test]
    fn test_menu_next_enabled_index_skips() {
        let entries = sample();
        assert_eq!(next_enabled_index(&entries, None, 1), Some(0));
        assert_eq!(next_enabled_index(&entries, Some(0), 1), Some(3));
        assert_eq!(next_enabled_index(&entries, Some(3), 1), Some(0));
    }

    #[test]
    fn test_menu_type_ahead_index() {
        let entries = sample();
        assert_eq!(type_ahead_index(&entries, 's', Some(0)), Some(3));
        assert_eq!(type_ahead_index(&entries, 'S', Some(0)), Some(3));
    }

    #[test]
    fn test_menu_handle_key() {
        let mut state = MenuState::default();
        let entries = sample();
        let out = handle_menu_key(&mut state, &entries, MenuKey::Down);
        assert_eq!(out, MenuKeyOutcome::Move(0));
        let out = handle_menu_key(&mut state, &entries, MenuKey::Right);
        // active 0 is action, not submenu
        assert_eq!(out, MenuKeyOutcome::None);
        // move to submenu
        state.active_index = Some(3);
        let out = handle_menu_key(&mut state, &entries, MenuKey::Right);
        assert_eq!(out, MenuKeyOutcome::OpenSubmenu(3));
        assert_eq!(state.open_path, vec![3]);
        let out = handle_menu_key(&mut state, &entries, MenuKey::Left);
        assert_eq!(out, MenuKeyOutcome::CloseSubmenu);
        assert!(state.open_path.is_empty());
        let out = handle_menu_key(&mut state, &entries, MenuKey::Escape);
        assert_eq!(out, MenuKeyOutcome::Dismiss);
    }

    #[test]
    fn test_menu_next_enabled_index_all_disabled() {
        let entries = vec![
            MenuEntry::action("a", "Apple").disabled(true),
            MenuEntry::separator(),
        ];
        assert_eq!(next_enabled_index(&entries, None, 1), None);
        assert_eq!(next_enabled_index(&entries, Some(0), -1), None);
        assert_eq!(next_enabled_index(&[], None, 1), None);
    }

    #[test]
    fn test_menu_next_enabled_index_delta_larger_than_len() {
        let entries = sample();
        assert_eq!(next_enabled_index(&entries, Some(0), 101), Some(3));
        assert_eq!(next_enabled_index(&entries, Some(0), -101), Some(3));
        assert_eq!(next_enabled_index(&entries, None, 7), Some(3));
    }

    #[test]
    fn test_menu_handle_key_empty_submenu_and_disabled_submenu() {
        let entries = vec![
            MenuEntry::submenu("empty", "Empty", Vec::new()),
            MenuEntry::submenu("d", "Disabled", vec![MenuEntry::action("x", "X")]).disabled(true),
        ];
        let mut state = MenuState {
            active_index: Some(0),
            ..Default::default()
        };
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Right),
            MenuKeyOutcome::None
        );
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Enter),
            MenuKeyOutcome::None
        );
        assert!(state.open_path.is_empty());
        state.active_index = Some(1);
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Right),
            MenuKeyOutcome::None
        );
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Enter),
            MenuKeyOutcome::None
        );
        assert!(state.open_path.is_empty());
    }

    #[test]
    fn test_menu_handle_key_duplicate_right_does_not_push() {
        let entries = sample();
        let mut state = MenuState {
            active_index: Some(3),
            ..Default::default()
        };
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Right),
            MenuKeyOutcome::OpenSubmenu(3)
        );
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Right),
            MenuKeyOutcome::None
        );
        assert_eq!(state.open_path, vec![3]);
    }

    #[test]
    fn test_menu_handle_key_escape_clears_state() {
        let entries = sample();
        let mut state = MenuState {
            active_index: Some(3),
            open_path: vec![3],
        };
        assert_eq!(
            handle_menu_key(&mut state, &entries, MenuKey::Escape),
            MenuKeyOutcome::Dismiss
        );
        assert!(state.open_path.is_empty());
        assert_eq!(state.active_index, None);
    }

    #[test]
    fn test_menu_type_ahead_wraps_from_last_entry() {
        let entries = sample();
        assert_eq!(type_ahead_index(&entries, 'a', Some(3)), Some(0));
        assert_eq!(type_ahead_index(&[], 'a', None), None);
    }

    #[test]
    fn test_menu_panel_builds_with_active_and_open_submenu() {
        let tokens = Tokens::default();
        let entries = sample();
        let _ = menu_panel("m", &entries, Some(3), Some(3), &tokens, |_| {}, |_| {});
        let _ = menu_panel("m", &entries, None, None, &tokens, |_| {}, |_| {});
    }

    #[test]
    fn test_menu_entry_selected_and_aria_keyshortcuts_builders() {
        let entry = MenuEntry::action("a", "Apple")
            .selected(true)
            .aria_keyshortcuts("a");
        assert_eq!(entry.selected, Some(true));
        assert_eq!(entry.aria_keyshortcuts.as_deref(), Some("a"));
        let entry = MenuEntry::action("b", "Banana").selected(false);
        assert_eq!(entry.selected, Some(false));
        assert_eq!(entry.aria_keyshortcuts, None);
        assert_eq!(MenuEntry::action("c", "Cherry").selected, None);
    }

    #[test]
    fn test_menu_entry_selected_and_aria_keyshortcuts_forwarded_in_panel() {
        let tokens = Tokens::default();
        let entries = vec![
            MenuEntry::action("a", "Apple")
                .selected(true)
                .aria_keyshortcuts("a"),
            MenuEntry::submenu(
                "s",
                "Settings",
                vec![
                    MenuEntry::action("x", "X")
                        .selected(false)
                        .aria_keyshortcuts("x"),
                ],
            ),
        ];
        let _ = menu_panel("m", &entries, Some(1), None, &tokens, |_| {}, |_| {});
    }

    #[test]
    fn test_simple_menu_item_builders() {
        let item = SimpleMenuItem::action("a", "Apple")
            .icon(IconName::Info)
            .shortcut("Ctrl+A")
            .aria_keyshortcuts("ctrl+a")
            .selected(true)
            .disabled(false)
            .on_click(|_, _, _| {});
        assert_eq!(item.id.as_ref(), "a");
        assert_eq!(item.label.as_ref(), "Apple");
        assert_eq!(item.icon, Some(IconName::Info));
        assert_eq!(item.shortcut.as_deref(), Some("Ctrl+A"));
        assert_eq!(item.aria_keyshortcuts.as_deref(), Some("ctrl+a"));
        assert_eq!(item.selected, Some(true));
        assert!(!item.disabled);
        assert_eq!(item.kind, MenuItemKind::Action);
        assert!(item.on_click.is_some());
        let sep = SimpleMenuItem::separator();
        assert_eq!(sep.kind, MenuItemKind::Separator);
        assert!(sep.disabled);
        assert!(sep.on_click.is_none());
        assert!(
            SimpleMenuItem::action("b", "Banana")
                .disabled(true)
                .disabled
        );
    }

    #[test]
    fn test_simple_menu_panel_builds() {
        let tokens = Tokens::default();
        let items = vec![
            SimpleMenuItem::action("a", "Apple").on_click(|_, _, _| {}),
            SimpleMenuItem::separator(),
            SimpleMenuItem::action("b", "Banana")
                .selected(true)
                .aria_keyshortcuts("b")
                .shortcut("Ctrl+B")
                .on_click(|_, _, _| {}),
            SimpleMenuItem::action("c", "Cherry")
                .selected(false)
                .disabled(true),
            SimpleMenuItem::action("d", "Date"),
        ];
        let _ = simple_menu_panel("simple", items, &tokens);
        let _ = simple_menu_panel("empty", Vec::new(), &tokens);
    }

    #[test]
    fn test_menu_entry_row_id_explicit_and_fallback() {
        assert_eq!(
            entry_row_id(&SharedString::from("open"), "sm-0".to_string()),
            SharedString::from("open")
        );
        assert_eq!(
            entry_row_id(&SharedString::from(""), "sm-0".to_string()),
            SharedString::from("sm-0")
        );
    }
}
