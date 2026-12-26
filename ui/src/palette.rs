//! Reusable command palette and quick-switcher overlay.
//!
//! [`CommandPalette`] composes existing Meniscus primitives ([`frost_panel`],
//! [`controls::field`], [`text_input::Input`], and [`row::Row`]) into a
//! keyboard-driven floating switcher. Applications supply items, optional
//! filtering, and handle [`PaletteEvent::Select`] / [`PaletteEvent::Dismiss`]
//! (or the convenience callbacks).
//!
//! ```ignore
//! use meniscus_ui::palette::{CommandPalette, CommandPaletteState, PaletteItem};
//!
//! let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
//! palette.update(cx, |state, cx| {
//!     state.open(
//!         vec![PaletteItem::new("new-tab", "New Tab").with_badge("Ctrl+T")],
//!         window,
//!         cx,
//!     );
//! });
//! let element = CommandPalette::new(&palette, tokens).build(tokens, cx);
//! ```

use gpui::{
    AnyElement, App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, Role, SharedString, Subscription, Window, div, prelude::*, px,
};

use crate::icons::{IconName, icon as render_icon};
use crate::row::Row;
use crate::text_input::{Input, InputEvent, InputState};
use crate::theme::{Tokens, controls, materials, panel};

type FilterFn = Box<dyn Fn(&PaletteItem, &str) -> bool>;
type SelectHandler = Box<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type DismissHandler = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// One selectable entry shown inside [`CommandPalette`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaletteItem {
    /// Stable application identifier emitted on selection.
    pub id: SharedString,

    /// Primary row title.
    pub title: SharedString,

    /// Optional secondary description shown beside the title.
    pub subtitle: Option<SharedString>,

    /// Optional trailing badge or keyboard shortcut hint.
    pub badge: Option<SharedString>,

    /// Optional leading icon.
    pub icon: Option<IconName>,

    /// Whether the entry can be navigated to and activated.
    pub enabled: bool,
}

impl PaletteItem {
    /// Create an enabled palette entry with `id` and `title`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            badge: None,
            icon: None,
            enabled: true,
        }
    }

    /// Attach a secondary description.
    pub fn with_subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Attach a trailing badge or shortcut hint.
    pub fn with_badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Attach a leading theme icon.
    pub fn with_icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Enable or disable the entry.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Events emitted by [`CommandPaletteState`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PaletteEvent {
    /// The user activated the item with the given `id`.
    Select(SharedString),

    /// The palette was dismissed via Escape or backdrop click.
    Dismiss,
}

/// State backing a [`CommandPalette`] overlay.
pub struct CommandPaletteState {
    open: bool,
    items: Vec<PaletteItem>,
    selected: usize,
    placeholder: SharedString,
    empty_label: SharedString,
    max_visible: usize,
    query_input: Entity<InputState>,
    restore_focus: Option<FocusHandle>,
    filter: Option<FilterFn>,
    on_select: Option<SelectHandler>,
    on_dismiss: Option<DismissHandler>,
    _input_subscription: Subscription,
}

impl EventEmitter<PaletteEvent> for CommandPaletteState {}

impl Focusable for CommandPaletteState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query_input.focus_handle(cx)
    }
}

impl CommandPaletteState {
    /// Create a closed command palette state with its own filter input.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_placeholder("Search commands...", window, cx);
            input
        });
        let input_subscription = cx.subscribe_in(
            &query_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    let filtered = this.filtered_indices(cx);
                    this.selected = first_enabled_position(&this.items, &filtered);
                    cx.notify();
                }
                InputEvent::Submit => {
                    this.activate_selected(window, cx);
                }
                InputEvent::Cancel => {
                    this.close(window, cx);
                }
            },
        );
        Self {
            open: false,
            items: Vec::new(),
            selected: 0,
            placeholder: "Search commands...".into(),
            empty_label: "No matching items".into(),
            max_visible: 8,
            query_input,
            restore_focus: None,
            filter: None,
            on_select: None,
            on_dismiss: None,
            _input_subscription: input_subscription,
        }
    }

    /// Set the search field placeholder text.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = placeholder.into();
        self.placeholder = text.clone();
        self.query_input.update(cx, |input, cx| {
            input.set_placeholder(text, window, cx);
        });
    }

    /// Set the message shown when no items match the current query.
    pub fn with_empty_label(mut self, label: impl Into<SharedString>) -> Self {
        self.empty_label = label.into();
        self
    }

    /// Set the maximum number of visible result rows.
    pub fn with_max_visible(mut self, max_visible: usize) -> Self {
        self.max_visible = max_visible.max(1);
        self
    }

    /// Override the default case-insensitive substring matcher.
    pub fn with_filter(mut self, filter: impl Fn(&PaletteItem, &str) -> bool + 'static) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// Register a callback invoked when an item is selected.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }

    /// Register a callback invoked when the palette is dismissed.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(handler));
        self
    }

    /// Returns whether the overlay is currently visible.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the current filter query string.
    pub fn query(&self, cx: &App) -> SharedString {
        self.query_input.read(cx).value()
    }

    /// Returns the underlying filter input entity.
    pub fn query_input(&self) -> &Entity<InputState> {
        &self.query_input
    }

    /// Open the palette with `items`, remember the currently focused handle,
    /// clear any previous query, and move keyboard focus to the filter field.
    pub fn open(&mut self, items: Vec<PaletteItem>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            self.restore_focus = window.focused(cx);
        }
        self.items = items;
        self.open = true;
        self.query_input.update(cx, |input, cx| {
            input.clear(window, cx);
            input.focus(window, cx);
        });
        let filtered = self.filtered_indices(cx);
        self.selected = first_enabled_position(&self.items, &filtered);
        cx.notify();
    }

    /// Replace the item list while keeping the palette state intact.
    pub fn set_items(&mut self, items: Vec<PaletteItem>, cx: &mut Context<Self>) {
        self.items = items;
        let filtered = self.filtered_indices(cx);
        if filtered.is_empty() {
            self.selected = 0;
        } else if self.selected >= filtered.len() || !self.items[filtered[self.selected]].enabled {
            self.selected = first_enabled_position(&self.items, &filtered);
        }
        cx.notify();
    }

    /// Dismiss the palette and restore focus to the trigger captured on open.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        let restore = self.restore_focus.take();
        if let Some(handle) = restore {
            handle.focus(window, cx);
        }
        cx.emit(PaletteEvent::Dismiss);
        if let Some(handler) = self.on_dismiss.take() {
            handler(window, cx);
            self.on_dismiss = Some(handler);
        }
        cx.notify();
    }

    /// Move selection by `delta`, wrapping around and skipping disabled items.
    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let filtered = self.filtered_indices(cx);
        if let Some(next) = next_enabled_position(&self.items, &filtered, self.selected, delta) {
            self.selected = next;
            cx.notify();
        }
    }

    /// Activate the currently selected enabled item, close the palette, and
    /// restore focus.
    pub fn activate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filtered = self.filtered_indices(cx);
        let Some(&item_idx) = filtered.get(self.selected) else {
            return;
        };
        let Some(item) = self.items.get(item_idx) else {
            return;
        };
        if !item.enabled {
            return;
        }
        let id = item.id.clone();
        self.activate_id(id, window, cx);
    }

    fn activate_id(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let restore = self.restore_focus.take();
        self.open = false;
        if let Some(handle) = restore {
            handle.focus(window, cx);
        }
        cx.emit(PaletteEvent::Select(id.clone()));
        if let Some(handler) = self.on_select.take() {
            handler(&id, window, cx);
            self.on_select = Some(handler);
        }
        cx.notify();
    }

    fn filtered_indices(&self, cx: &App) -> Vec<usize> {
        let query = self.query_input.read(cx).value();
        let query_str = query.as_ref();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                if let Some(filter) = self.filter.as_ref() {
                    filter(item, query_str)
                } else {
                    default_matches(item, query_str)
                }
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "up" => {
                self.move_selection(-1, cx);
                cx.stop_propagation();
            }
            "down" => {
                self.move_selection(1, cx);
                cx.stop_propagation();
            }
            "enter" => {
                self.activate_selected(window, cx);
                cx.stop_propagation();
            }
            "escape" => {
                self.close(window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

/// Overlay view rendering a [`CommandPaletteState`].
pub struct CommandPalette {
    id: SharedString,
    state: Entity<CommandPaletteState>,
    width: f32,
    progress: f32,
}

impl CommandPalette {
    /// Create a command palette overlay bound to `state`.
    pub fn new(id: impl Into<SharedString>, state: &Entity<CommandPaletteState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: 520.,
            progress: 1.0,
        }
    }

    /// Set the overlay card width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(240.);
        self
    }

    /// Set the emerge animation progress (`0.0..=1.0`). Snaps to `1.0` under
    /// `reduced_motion`.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress;
        self
    }

    /// Build the overlay element using resolved Meniscus tokens.
    pub fn build(self, tokens: &Tokens, cx: &App) -> AnyElement {
        let state = self.state.read(cx);
        if !state.open {
            return div().into_any_element();
        }
        let prefs = tokens.preferences();
        let emerge = panel::emerge_progress(self.progress, prefs.reduced_motion);
        let backdrop_alpha = if prefs.high_contrast {
            0.55
        } else {
            0.28 * emerge
        };
        let filtered = state.filtered_indices(cx);
        let selected_pos = state.selected;
        let query_input = state.query_input.clone();
        let empty_label = state.empty_label.clone();
        let max_visible = state.max_visible;
        let (_, ink, secondary_ink) = materials::frost_palette(tokens);

        let rows: Vec<AnyElement> = if filtered.is_empty() {
            vec![
                div()
                    .w_full()
                    .px_3()
                    .py_3()
                    .text_size(px(13.))
                    .text_color(secondary_ink)
                    .child(empty_label)
                    .into_any_element(),
            ]
        } else {
            filtered
                .iter()
                .take(max_visible)
                .enumerate()
                .filter_map(|(pos, &item_idx)| {
                    let item = state.items.get(item_idx)?;
                    let is_selected = pos == selected_pos && item.enabled;
                    let item_id = item.id.clone();
                    let entity = self.state.clone();
                    let mut row =
                        Row::new(format!("{}-item-{}", self.id, item.id), item.title.clone())
                            .role(Role::ListBoxOption)
                            .focusable(false)
                            .disabled(!item.enabled)
                            .selected(is_selected);
                    if is_selected {
                        row = row.aria_active_descendant();
                    }
                    if let Some(icon) = item.icon {
                        row = row.leading_icon(icon);
                    }
                    if let Some(subtitle) = item.subtitle.clone() {
                        row = row.secondary(subtitle);
                    }
                    if let Some(badge) = item.badge.clone() {
                        row = row.aria_keyshortcuts(badge.clone()).trailing_hint(badge);
                    }
                    if item.enabled {
                        row = row.on_click(move |_, window, cx| {
                            let id = item_id.clone();
                            entity.update(cx, |palette, cx| {
                                palette.activate_id(id, window, cx);
                            });
                        });
                    }
                    Some(row.build(tokens))
                })
                .collect()
        };

        let search_field = controls::field(
            ElementId::from(SharedString::from(format!("{}-search", self.id))),
            true,
            tokens,
        )
        .w_full()
        .h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            Input::new(&query_input)
                .w_full()
                .prefix(render_icon(IconName::Search, ink)),
        );

        let body = div()
            .w(px(self.width))
            .max_w_full()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(search_field)
            .child(
                div()
                    .id(ElementId::from(SharedString::from(format!(
                        "{}-list",
                        self.id
                    ))))
                    .role(Role::ListBox)
                    .aria_label("Command palette results")
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows),
            );

        let card = panel::frost_panel(format!("{}-panel", self.id), emerge, body, tokens);
        let dismiss_entity = self.state.clone();
        let key_entity = self.state.clone();

        div()
            .id(ElementId::from(SharedString::from(format!(
                "{}-backdrop",
                self.id
            ))))
            .absolute()
            .inset_0()
            .size_full()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(72.))
            .px(px(16.))
            .bg(gpui::Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: backdrop_alpha,
            })
            .on_key_down(move |event, window, cx| {
                key_entity.update(cx, |palette, cx| {
                    palette.on_key_down(event, window, cx);
                });
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                dismiss_entity.update(cx, |palette, cx| {
                    palette.close(window, cx);
                });
            })
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(card),
            )
            .into_any_element()
    }
}

/// Default case-insensitive substring matcher across title, subtitle, and badge.
pub fn default_matches(item: &PaletteItem, query: &str) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let needle = trimmed.to_lowercase();
    if item.title.to_lowercase().contains(&needle) {
        return true;
    }
    if item
        .subtitle
        .as_deref()
        .is_some_and(|text| text.to_lowercase().contains(&needle))
    {
        return true;
    }
    item.badge
        .as_deref()
        .is_some_and(|text| text.to_lowercase().contains(&needle))
}

fn first_enabled_position(items: &[PaletteItem], filtered: &[usize]) -> usize {
    filtered
        .iter()
        .position(|&idx| items.get(idx).is_some_and(|item| item.enabled))
        .unwrap_or(0)
}

fn next_enabled_position(
    items: &[PaletteItem],
    filtered: &[usize],
    current: usize,
    delta: isize,
) -> Option<usize> {
    if filtered.is_empty() || delta == 0 {
        return None;
    }
    let len = filtered.len() as isize;
    let step = if delta > 0 { 1 } else { -1 };
    let mut pos = current.min(filtered.len() - 1) as isize;
    for _ in 0..filtered.len() {
        pos = (pos + step).rem_euclid(len);
        let idx = filtered[pos as usize];
        if items.get(idx).is_some_and(|item| item.enabled) {
            return Some(pos as usize);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<PaletteItem> {
        vec![
            PaletteItem::new("new", "New Tab")
                .with_subtitle("Open a blank tab")
                .with_badge("Ctrl+T"),
            PaletteItem::new("disabled", "Locked Action").with_enabled(false),
            PaletteItem::new("prefs", "Preferences")
                .with_subtitle("Configure appearance")
                .with_badge("Ctrl+,"),
        ]
    }

    #[test]
    fn test_ui_palette_default_matches_title_subtitle_and_badge() {
        let items = sample_items();
        assert!(default_matches(&items[0], ""));
        assert!(default_matches(&items[0], "new"));
        assert!(default_matches(&items[0], "BLANK"));
        assert!(default_matches(&items[0], "ctrl+t"));
        assert!(!default_matches(&items[0], "preferences"));
    }

    #[test]
    fn test_ui_palette_selection_skips_disabled_and_wraps() {
        let items = sample_items();
        let filtered = vec![0, 1, 2];
        assert_eq!(first_enabled_position(&items, &filtered), 0);
        assert_eq!(next_enabled_position(&items, &filtered, 0, 1), Some(2));
        assert_eq!(next_enabled_position(&items, &filtered, 2, 1), Some(0));
        assert_eq!(next_enabled_position(&items, &filtered, 0, -1), Some(2));
        assert_eq!(next_enabled_position(&items, &[1], 0, 1), None);
    }
}
