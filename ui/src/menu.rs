//! Shared context-menu / submenu primitives.

use std::sync::Arc;

use gpui::{IntoElement, SharedString, div, prelude::*};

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
                let mut row = Row::new(format!("{id}-{i}"), entry.label.clone())
                    .selected(active_index == Some(i))
                    .disabled(entry.disabled);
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
                        let mut child_row =
                            Row::new(format!("{id}-{i}-{child_index}"), child.label.clone())
                                .disabled(child.disabled);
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
}
