//! Single-line text input backed by GPUI focus, keyboard and clipboard APIs.
//!
//! Pair [`Input`] with [`crate::controls::field`] for the recessed Meniscus
//! field chrome. The input itself draws the text, placeholder, mask and
//! focus caret. The caret colour comes from `tokens.controls.text_cursor`
//! (`Tokens` carries `controls`) by default; pass another token colour with
//! [`InputState::cursor_color`].
//!
//! Supported editing: printable text, Space, Backspace (key or
//! [`Backspace`] action), `Ctrl+V` paste with line breaks stripped, and
//! `Ctrl+U` clear. Control characters are rejected. Masked mode renders one
//! dot per character.

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, Render, SharedString, Task, Window, actions, div, prelude::*, px,
};

use crate::theme::{Color, Tokens, materials};

/// How long each blink phase stays visible or hidden while focused.
const BLINK_PERIOD: Duration = Duration::from_millis(530);

actions!(meniscus_input, [Backspace]);

/// Events emitted by [`InputState`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputEvent {
    /// The text value changed.
    Change,
}

/// Editable single-line text state.
pub struct InputState {
    value: String,
    placeholder: SharedString,
    placeholder_color: Color,
    masked: bool,
    cursor_color: Color,
    blink_visible: bool,
    blink_active: bool,
    blink_task: Option<Task<()>>,
    focus_handle: FocusHandle,
}

impl EventEmitter<InputEvent> for InputState {}

impl Focusable for InputState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl InputState {
    /// Creates an empty single-line input state.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tokens = Tokens::default();
        Self {
            value: String::new(),
            placeholder: SharedString::default(),
            placeholder_color: tokens.colors.ink_3,
            masked: false,
            cursor_color: tokens.controls.text_cursor,
            blink_visible: true,
            blink_active: false,
            blink_task: None,
            focus_handle: cx.focus_handle().tab_index(0).tab_stop(true),
        }
    }

    fn wake_cursor(&mut self) {
        self.blink_visible = true;
    }

    fn start_blink(&mut self, cx: &mut Context<Self>) {
        if self.blink_active {
            return;
        }
        self.blink_active = true;
        self.blink_visible = true;
        let weak = cx.weak_entity();
        let executor = cx.background_executor().clone();
        self.blink_task = Some(cx.spawn(async move |_, cx| {
            loop {
                executor.timer(BLINK_PERIOD).await;
                let keep = weak
                    .update(cx, |state, cx| {
                        if !state.blink_active {
                            return false;
                        }
                        state.blink_visible = !state.blink_visible;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        }));
    }

    fn stop_blink(&mut self) {
        self.blink_active = false;
        self.blink_visible = true;
        self.blink_task = None;
    }

    /// Sets the initial text value.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into().to_string();
        self
    }

    /// Sets the focus caret colour, normally `tokens.controls.text_cursor`.
    pub fn cursor_color(mut self, color: Color) -> Self {
        self.cursor_color = color;
        self
    }

    /// Updates the focus caret colour.
    pub fn set_cursor_color(&mut self, color: Color, cx: &mut Context<Self>) {
        if self.cursor_color != color {
            self.cursor_color = color;
            cx.notify();
        }
    }

    /// Sets the placeholder ink, normally `tokens.colors.ink_3`.
    pub fn placeholder_color(mut self, color: Color) -> Self {
        self.placeholder_color = color;
        self
    }

    /// Updates the placeholder ink.
    pub fn set_placeholder_color(&mut self, color: Color, cx: &mut Context<Self>) {
        if self.placeholder_color != color {
            self.placeholder_color = color;
            cx.notify();
        }
    }

    /// Updates placeholder text shown when empty.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// Appends single-line text to the current value and emits [`InputEvent::Change`].
    pub fn insert(&mut self, text: impl AsRef<str>, _window: &mut Window, cx: &mut Context<Self>) {
        let text = single_line(text.as_ref());
        if !text.is_empty() {
            self.value.push_str(&text);
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    /// Masks visible characters for secret fields.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Returns the current text value.
    pub fn value(&self) -> SharedString {
        SharedString::from(self.value.clone())
    }

    /// Replaces the text value and emits [`InputEvent::Change`] if it differs.
    pub fn set_value(
        &mut self,
        value: impl Into<SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = single_line(&value.into());
        if self.value != next {
            self.value = next;
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    /// Clears the text value.
    pub fn clear(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.value.is_empty() {
            self.value.clear();
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    /// Moves keyboard focus to this input.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    fn backspace(&mut self, cx: &mut Context<Self>) {
        if self.value.pop().is_some() {
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if modifiers.control && key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                let single = single_line(&text);
                if !single.is_empty() {
                    self.value.push_str(&single);
                    self.wake_cursor();
                    cx.emit(InputEvent::Change);
                    cx.notify();
                }
            }
            cx.stop_propagation();
            return;
        }
        if modifiers.control && key.eq_ignore_ascii_case("u") {
            if !self.value.is_empty() {
                self.value.clear();
                self.wake_cursor();
                cx.emit(InputEvent::Change);
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        match key {
            "backspace" => {
                self.backspace(cx);
                cx.stop_propagation();
            }
            "space" if plain(&modifiers) => {
                self.value.push(' ');
                self.wake_cursor();
                cx.emit(InputEvent::Change);
                cx.notify();
                cx.stop_propagation();
            }
            _ => {
                if plain(&modifiers)
                    && let Some(ch) = event.keystroke.key_char.as_deref()
                    && is_printable(ch)
                {
                    self.value.push_str(ch);
                    self.wake_cursor();
                    cx.emit(InputEvent::Change);
                    cx.notify();
                    cx.stop_propagation();
                }
            }
        }
    }
}

impl Render for InputState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        if focused {
            self.start_blink(cx);
        } else {
            self.stop_blink();
        }
        let empty = self.value.is_empty();
        let display: SharedString = if self.masked {
            "•".repeat(self.value.chars().count()).into()
        } else {
            self.value.clone().into()
        };
        let cursor = materials::to_rgba(self.cursor_color);
        let placeholder_ink = materials::to_rgba(self.placeholder_color);
        let show_cursor = focused && self.blink_visible;
        let cursor_slot = |show: bool| {
            div()
                .w(px(3.))
                .h(px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .when(show, |slot| {
                    slot.child(div().w(px(2.)).h(px(16.)).rounded_full().bg(cursor))
                })
        };
        let content = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .when(empty, |row| row.child(cursor_slot(show_cursor)))
            .when(empty, |row| {
                row.child(
                    div()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_color(placeholder_ink)
                        .child(self.placeholder.clone()),
                )
            })
            .when(!empty, |row| {
                row.child(
                    div()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(display),
                )
            })
            .when(!empty && show_cursor, |row| {
                row.child(
                    div()
                        .w(px(3.))
                        .h(px(16.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().w(px(2.)).h(px(16.)).rounded_full().bg(cursor)),
                )
            });
        div()
            .id(("text-input", cx.entity_id()))
            .track_focus(&self.focus_handle)
            .tab_stop(true)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_action(cx.listener(|this, _: &Backspace, _window, cx| {
                this.backspace(cx);
            }))
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .cursor_text()
            .child(content)
    }
}

/// View element wrapping an [`InputState`].
pub struct Input {
    state: Entity<InputState>,
    prefix: Option<AnyElement>,
    full_width: bool,
}

impl Input {
    /// Creates an input view bound to `state`.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            prefix: None,
            full_width: false,
        }
    }

    /// Kept for compatibility with styled containers; outer fields own chrome.
    pub fn appearance(self, _appearance: bool) -> Self {
        self
    }

    /// Renders a leading element before the text field.
    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    /// Expands the input to fill its container width.
    pub fn w_full(mut self) -> Self {
        self.full_width = true;
        self
    }
}

impl IntoElement for Input {
    type Element = gpui::Div;

    fn into_element(self) -> Self::Element {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .when(self.full_width, |el| el.w_full())
            .when_some(self.prefix, |el, prefix| el.child(prefix))
            .child(self.state)
    }
}

fn plain(modifiers: &gpui::Modifiers) -> bool {
    !modifiers.control && !modifiers.alt && !modifiers.platform
}

fn is_printable(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

fn single_line(text: &str) -> String {
    text.chars()
        .filter(|ch| *ch != '\n' && *ch != '\r' && !ch.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_text_input_single_line_strips_newlines_and_controls() {
        assert_eq!(single_line("one\r\ntwo\nthree"), "onetwothree");
        assert_eq!(single_line("keep\t? no"), "keep? no");
        assert_eq!(single_line("plain text"), "plain text");
    }

    #[test]
    fn test_ui_text_input_rejects_empty_and_control_characters() {
        assert!(!is_printable(""));
        assert!(!is_printable("\u{7}"));
        assert!(!is_printable("\n"));
        assert!(is_printable("a"));
        assert!(is_printable("é"));
        assert!(is_printable(" "));
    }
}
