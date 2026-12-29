//! Single-line text input backed by GPUI focus, keyboard, clipboard and IME APIs.
//!
//! Pair [`Input`] with [`crate::controls::field`] for the recessed Meniscus
//! field chrome. The input itself draws the text, selection highlight, IME
//! composition underline, placeholder, mask and focus caret. The caret colour
//! comes from `tokens.controls.text_cursor` (`Tokens` carries `controls`) by
//! default; pass another token colour with [`InputState::cursor_color`].
//!
//! Supported editing: printable text, Space, Backspace, Delete, caret movement
//! (`Left`, `Right`, `Home`, `End`, `Ctrl+Left`, `Ctrl+Right`), selection
//! (`Shift+` movement, `Ctrl+A`, pointer click/drag), clipboard (`Ctrl+C`,
//! `Ctrl+X`, `Ctrl+V` with line breaks stripped), `Ctrl+U` clear, `Enter`
//! submit, `Escape` cancel, and IME composition/preedit via
//! [`EntityInputHandler`]. Control characters are rejected. Masked mode
//! renders one dot per character and blocks copy/cut.

use std::ops::Range;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render, ShapedLine, SharedString,
    Task, TextRun, UTF16Selection, Window, actions, canvas, div, point, prelude::*, px, size,
};

use crate::theme::{Color, Tokens, materials};

/// How long each blink phase stays visible or hidden while focused.
const BLINK_PERIOD: Duration = Duration::from_millis(530);

/// Default line height for the single-line caret and selection box.
const CARET_HEIGHT: f32 = 16.;

actions!(meniscus_input, [Backspace, Delete]);

type SubmitHandler = Box<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type CancelHandler = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// Events emitted by [`InputState`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputEvent {
    /// The text value changed.
    Change,

    /// The user pressed Enter to submit the field.
    Submit,

    /// The user pressed Escape to cancel editing.
    Cancel,
}

/// Editable single-line text state.
pub struct InputState {
    value: String,
    caret: usize,
    selection_anchor: Option<usize>,
    marked_range: Option<Range<usize>>,
    selecting_with_pointer: bool,
    last_text_bounds: Option<Bounds<Pixels>>,
    last_line: Option<ShapedLine>,
    tokens: Option<Tokens>,
    placeholder: SharedString,
    placeholder_color: Color,
    masked: bool,
    cursor_color: Color,
    selection_color: Color,
    text_color: Option<Color>,
    blink_visible: bool,
    blink_active: bool,
    /// Horizontal scroll offset in pixels; text/caret are drawn at `x - scroll_x`.
    scroll_x: Pixels,
    blink_task: Option<Task<()>>,
    focus_handle: FocusHandle,
    on_submit: Option<SubmitHandler>,
    on_cancel: Option<CancelHandler>,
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
        let selection_color = Color::new(
            tokens.colors.accent.red,
            tokens.colors.accent.green,
            tokens.colors.accent.blue,
            72,
        );
        Self {
            value: String::new(),
            caret: 0,
            selection_anchor: None,
            marked_range: None,
            selecting_with_pointer: false,
            last_text_bounds: None,
            last_line: None,
            tokens: None,
            placeholder: SharedString::default(),
            placeholder_color: tokens.colors.ink_3,
            masked: false,
            cursor_color: tokens.controls.text_cursor,
            selection_color,
            text_color: None,
            blink_visible: true,
            blink_active: false,
            scroll_x: px(0.),
            blink_task: None,
            focus_handle: cx.focus_handle().tab_index(0).tab_stop(true),
            on_submit: None,
            on_cancel: None,
        }
    }

    /// Stores live `tokens` and re-derives the token-owned colours.
    pub fn tokens(mut self, tokens: &Tokens) -> Self {
        self.apply_tokens(tokens);
        self
    }

    /// Stores live `tokens` and re-derives the token-owned colours.
    pub fn set_tokens(&mut self, tokens: &Tokens, cx: &mut Context<Self>) {
        let before = (
            self.placeholder_color,
            self.cursor_color,
            self.selection_color,
        );
        self.apply_tokens(tokens);
        if before
            != (
                self.placeholder_color,
                self.cursor_color,
                self.selection_color,
            )
        {
            cx.notify();
        }
    }

    fn apply_tokens(&mut self, tokens: &Tokens) {
        self.tokens = Some(tokens.clone());
        self.placeholder_color = tokens.colors.ink_3;
        self.cursor_color = tokens.controls.text_cursor;
        self.selection_color = Color::new(
            tokens.colors.accent.red,
            tokens.colors.accent.green,
            tokens.colors.accent.blue,
            72,
        );
    }

    /// Current horizontal scroll offset (pixels).
    pub fn scroll_x(&self) -> Pixels {
        self.scroll_x
    }

    fn wake_cursor(&mut self) {
        self.blink_visible = true;
    }

    fn start_blink(&mut self, cx: &mut Context<Self>) {
        if resolve_tokens(&self.tokens).preferences().reduced_motion {
            self.blink_visible = true;
            return;
        }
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

    /// Sets the initial text value and places the caret at the end.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = single_line(&value.into());
        self.caret = self.value.len();
        self.selection_anchor = None;
        self.marked_range = None;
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

    /// Sets the selection highlight colour.
    pub fn selection_color(mut self, color: Color) -> Self {
        self.selection_color = color;
        self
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

    /// Sets an explicit text ink override. When unset, inherits from the parent container.
    pub fn text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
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

    /// Sets a callback invoked when the user presses Enter.
    pub fn on_submit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Box::new(handler));
        self
    }

    /// Sets a callback invoked when the user presses Escape.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Box::new(handler));
        self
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

    /// Returns the current caret byte offset in `value`.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Returns the active ordered selection range in byte offsets, if non-empty.
    pub fn selected_range(&self) -> Option<Range<usize>> {
        let anchor = self.selection_anchor?;
        let start = anchor.min(self.caret);
        let end = anchor.max(self.caret);
        (start != end).then_some(start..end)
    }

    /// Returns the active IME composition/preedit byte range, if any.
    pub fn marked_range(&self) -> Option<Range<usize>> {
        self.marked_range.clone()
    }

    /// Replaces the text value and places the caret at the end, emitting
    /// [`InputEvent::Change`] if it differs.
    pub fn set_value(
        &mut self,
        value: impl Into<SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = single_line(&value.into());
        if self.value != next {
            self.value = next;
            self.caret = self.value.len();
            self.selection_anchor = None;
            self.marked_range = None;
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    /// Clears the text value.
    pub fn clear(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.value.is_empty() {
            self.value.clear();
            self.caret = 0;
            self.selection_anchor = None;
            self.marked_range = None;
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    /// Inserts single-line text at the caret, replacing any active selection,
    /// and emits [`InputEvent::Change`].
    pub fn insert(&mut self, text: impl AsRef<str>, _window: &mut Window, cx: &mut Context<Self>) {
        let text = single_line(text.as_ref());
        if text.is_empty() {
            return;
        }
        let range = self.edit_range();
        self.replace_bytes(range, &text);
        self.wake_cursor();
        cx.emit(InputEvent::Change);
        cx.notify();
    }

    /// Selects the entire text value.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.value.is_empty() {
            self.selection_anchor = None;
            self.caret = 0;
        } else {
            self.selection_anchor = Some(0);
            self.caret = self.value.len();
        }
        self.wake_cursor();
        cx.notify();
    }

    /// Moves keyboard focus to this input.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    fn edit_range(&self) -> Range<usize> {
        if let Some(range) = self.selected_range() {
            range
        } else {
            let caret = clamp_char_boundary(&self.value, self.caret);
            caret..caret
        }
    }

    fn replace_bytes(&mut self, range: Range<usize>, text: &str) {
        let start = clamp_char_boundary(&self.value, range.start);
        let end = clamp_char_boundary(&self.value, range.end.max(start));
        self.value.replace_range(start..end, text);
        self.caret = start + text.len();
        self.selection_anchor = None;
        self.marked_range = None;
    }

    fn move_caret(&mut self, target: usize, extend_selection: bool, cx: &mut Context<Self>) {
        let clamped = clamp_char_boundary(&self.value, target);
        if extend_selection {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(self.caret);
            }
            self.caret = clamped;
            if self.selection_anchor == Some(self.caret) {
                self.selection_anchor = None;
            }
        } else {
            self.caret = clamped;
            self.selection_anchor = None;
        }
        self.wake_cursor();
        cx.notify();
    }

    fn delete_selection(&mut self) -> bool {
        let Some(range) = self.selected_range() else {
            return false;
        };
        self.replace_bytes(range, "");
        true
    }

    fn backspace(&mut self, word: bool, cx: &mut Context<Self>) {
        if self.delete_selection() {
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
            return;
        }
        let target = if word {
            prev_word_boundary(&self.value, self.caret)
        } else {
            prev_char_boundary(&self.value, self.caret)
        };
        if target < self.caret {
            self.replace_bytes(target..self.caret, "");
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    fn delete_forward(&mut self, word: bool, cx: &mut Context<Self>) {
        if self.delete_selection() {
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
            return;
        }
        let target = if word {
            next_word_boundary(&self.value, self.caret)
        } else {
            next_char_boundary(&self.value, self.caret)
        };
        if target > self.caret {
            self.replace_bytes(self.caret..target, "");
            self.wake_cursor();
            cx.emit(InputEvent::Change);
            cx.notify();
        }
    }

    fn copy_selection(&self, cx: &mut Context<Self>) {
        if self.masked {
            return;
        }
        if let Some(range) = self.selected_range() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.value[range].to_string()));
        }
    }

    fn cut_selection(&mut self, cx: &mut Context<Self>) {
        let Some(range) = self.selected_range() else {
            return;
        };
        if !self.masked {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.value[range.clone()].to_string(),
            ));
        }
        self.replace_bytes(range, "");
        self.wake_cursor();
        cx.emit(InputEvent::Change);
        cx.notify();
    }

    fn byte_index_from_display_index(&self, display_idx: usize) -> usize {
        if !self.masked {
            return clamp_char_boundary(&self.value, display_idx);
        }
        let dot_len = '•'.len_utf8();
        let char_count = display_idx / dot_len;
        self.value
            .char_indices()
            .nth(char_count)
            .map_or(self.value.len(), |(idx, _)| idx)
    }

    fn display_index_from_byte_index(&self, byte_idx: usize) -> usize {
        let clamped = clamp_char_boundary(&self.value, byte_idx);
        if !self.masked {
            return clamped;
        }
        self.value[..clamped].chars().count() * '•'.len_utf8()
    }

    fn display_text(&self) -> String {
        if self.masked {
            "•".repeat(self.value.chars().count())
        } else {
            self.value.clone()
        }
    }

    fn index_for_pointer(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.last_text_bounds, self.last_line.as_ref()) else {
            return self.value.len();
        };
        let local_x = (position.x - bounds.origin.x + self.scroll_x).max(px(0.));
        let display_idx = line.closest_index_for_x(local_x);
        self.byte_index_from_display_index(display_idx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus(window, cx);
        let idx = self.index_for_pointer(event.position);
        if event.modifiers.shift {
            self.move_caret(idx, true, cx);
        } else {
            self.caret = idx;
            self.selection_anchor = None;
            self.selecting_with_pointer = true;
            self.wake_cursor();
            cx.notify();
        }
        // Keep enclosing panel/dialog mouse-down handlers from stealing
        // focus back after this input focused itself.
        cx.stop_propagation();
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.selecting_with_pointer || !event.dragging() {
            return;
        }
        let idx = self.index_for_pointer(event.position);
        if self.selection_anchor.is_none() && idx != self.caret {
            self.selection_anchor = Some(self.caret);
        }
        if self.caret != idx {
            self.caret = idx;
            if self.selection_anchor == Some(self.caret) {
                self.selection_anchor = None;
            }
            self.wake_cursor();
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;

        if modifiers.control && !modifiers.alt && !modifiers.platform {
            if key.eq_ignore_ascii_case("a") {
                self.select_all(cx);
                cx.stop_propagation();
                return;
            }
            if key.eq_ignore_ascii_case("c") {
                self.copy_selection(cx);
                cx.stop_propagation();
                return;
            }
            if key.eq_ignore_ascii_case("x") {
                self.cut_selection(cx);
                cx.stop_propagation();
                return;
            }
            if key.eq_ignore_ascii_case("v") {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let single = single_line(&text);
                    if !single.is_empty() {
                        let range = self.edit_range();
                        self.replace_bytes(range, &single);
                        self.wake_cursor();
                        cx.emit(InputEvent::Change);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
                return;
            }
            if key.eq_ignore_ascii_case("u") {
                if !self.value.is_empty() {
                    self.value.clear();
                    self.caret = 0;
                    self.selection_anchor = None;
                    self.marked_range = None;
                    self.wake_cursor();
                    cx.emit(InputEvent::Change);
                    cx.notify();
                }
                cx.stop_propagation();
                return;
            }
            match key {
                "left" => {
                    let target = prev_word_boundary(&self.value, self.caret);
                    self.move_caret(target, modifiers.shift, cx);
                    cx.stop_propagation();
                    return;
                }
                "right" => {
                    let target = next_word_boundary(&self.value, self.caret);
                    self.move_caret(target, modifiers.shift, cx);
                    cx.stop_propagation();
                    return;
                }
                "backspace" => {
                    self.backspace(true, cx);
                    cx.stop_propagation();
                    return;
                }
                "delete" => {
                    self.delete_forward(true, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        match key {
            "left" if !modifiers.alt && !modifiers.platform => {
                let target = if !modifiers.shift && self.selected_range().is_some() {
                    self.selected_range()
                        .map_or(self.caret, |range| range.start)
                } else {
                    prev_char_boundary(&self.value, self.caret)
                };
                self.move_caret(target, modifiers.shift, cx);
                cx.stop_propagation();
            }
            "right" if !modifiers.alt && !modifiers.platform => {
                let target = if !modifiers.shift && self.selected_range().is_some() {
                    self.selected_range().map_or(self.caret, |range| range.end)
                } else {
                    next_char_boundary(&self.value, self.caret)
                };
                self.move_caret(target, modifiers.shift, cx);
                cx.stop_propagation();
            }
            "home" if !modifiers.alt && !modifiers.platform => {
                self.move_caret(0, modifiers.shift, cx);
                cx.stop_propagation();
            }
            "end" if !modifiers.alt && !modifiers.platform => {
                let end = self.value.len();
                self.move_caret(end, modifiers.shift, cx);
                cx.stop_propagation();
            }
            "backspace" => {
                self.backspace(false, cx);
                cx.stop_propagation();
            }
            "delete" => {
                self.delete_forward(false, cx);
                cx.stop_propagation();
            }
            "enter" => {
                let value = self.value();
                cx.emit(InputEvent::Submit);
                if let Some(handler) = self.on_submit.take() {
                    handler(&value, window, cx);
                    self.on_submit = Some(handler);
                }
                cx.stop_propagation();
            }
            "escape" => {
                cx.emit(InputEvent::Cancel);
                if let Some(handler) = self.on_cancel.take() {
                    handler(window, cx);
                    self.on_cancel = Some(handler);
                }
                cx.stop_propagation();
            }
            "space" if plain(&modifiers) => {
                let range = self.edit_range();
                self.replace_bytes(range, " ");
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
                    let range = self.edit_range();
                    self.replace_bytes(range, ch);
                    self.wake_cursor();
                    cx.emit(InputEvent::Change);
                    cx.notify();
                    cx.stop_propagation();
                }
            }
        }
    }

    fn resolved_replace_range(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        if let Some(range) = range_utf16 {
            range_from_utf16(&self.value, &range)
        } else if let Some(marked) = self.marked_range.clone() {
            marked
        } else {
            self.edit_range()
        }
    }
}

impl EntityInputHandler for InputState {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = range_from_utf16(&self.value, &range_utf16);
        *actual_range = Some(range_to_utf16(&self.value, &range));
        Some(self.value[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (start, end, reversed) = if let Some(anchor) = self.selection_anchor {
            if anchor > self.caret {
                (self.caret, anchor, true)
            } else {
                (anchor, self.caret, false)
            }
        } else {
            (self.caret, self.caret, false)
        };
        Some(UTF16Selection {
            range: range_to_utf16(&self.value, &(start..end)),
            reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| range_to_utf16(&self.value, range))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_range.take().is_some() {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.resolved_replace_range(range_utf16);
        let text = single_line(new_text);
        self.replace_bytes(range, &text);
        self.wake_cursor();
        cx.emit(InputEvent::Change);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.resolved_replace_range(range_utf16);
        let text = single_line(new_text);
        let start = clamp_char_boundary(&self.value, range.start);
        let end = clamp_char_boundary(&self.value, range.end.max(start));
        self.value.replace_range(start..end, &text);
        if text.is_empty() {
            self.marked_range = None;
            self.caret = start;
            self.selection_anchor = None;
        } else {
            let mark_end = start + text.len();
            self.marked_range = Some(start..mark_end);
            if let Some(sel) = new_selected_range_utf16 {
                let rel = range_from_utf16(&text, &sel);
                let sel_start = start + rel.start;
                let sel_end = start + rel.end;
                self.caret = sel_end;
                self.selection_anchor = (sel_start != sel_end).then_some(sel_start);
            } else {
                self.caret = mark_end;
                self.selection_anchor = None;
            }
        }
        self.wake_cursor();
        cx.emit(InputEvent::Change);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = range_from_utf16(&self.value, &range_utf16);
        let line = self.last_line.as_ref()?;
        let start_x = line.x_for_index(self.display_index_from_byte_index(range.start));
        let end_x = line.x_for_index(self.display_index_from_byte_index(range.end));
        let origin = self.last_text_bounds.unwrap_or(bounds).origin;
        Some(Bounds::new(
            point(origin.x + start_x - self.scroll_x, origin.y),
            size((end_x - start_x).max(px(1.)), px(CARET_HEIGHT)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let byte_idx = self.index_for_pointer(position);
        Some(offset_to_utf16(&self.value, byte_idx))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_from_utf16(&self.value, &range_utf16);
        self.caret = range.end;
        self.selection_anchor = (range.start != range.end).then_some(range.start);
        self.wake_cursor();
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(offset_to_utf16(&self.value, self.value.len()))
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
        let display = self.display_text();
        let font = window.text_style().font();
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let text_ink = self
            .text_color
            .map(materials::to_rgba)
            .unwrap_or_else(|| window.text_style().color.into());
        let cursor = materials::to_rgba(self.cursor_color);
        let selection_bg = materials::to_rgba(self.selection_color);
        let placeholder_ink = materials::to_rgba(self.placeholder_color);
        let show_cursor = focused && self.blink_visible;

        let line = if empty {
            None
        } else {
            let mut runs = Vec::new();
            let marked_display = self.marked_range.as_ref().map(|range| {
                self.display_index_from_byte_index(range.start)
                    ..self.display_index_from_byte_index(range.end)
            });
            if let Some(mark) = marked_display
                && mark.start < mark.end
                && mark.end <= display.len()
            {
                if mark.start > 0 {
                    runs.push(TextRun {
                        len: mark.start,
                        font: font.clone(),
                        color: text_ink.into(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    });
                }
                runs.push(TextRun {
                    len: mark.end - mark.start,
                    font: font.clone(),
                    color: text_ink.into(),
                    background_color: None,
                    underline: Some(gpui::UnderlineStyle {
                        thickness: px(1.),
                        color: Some(text_ink.into()),
                        wavy: false,
                    }),
                    strikethrough: None,
                });
                if mark.end < display.len() {
                    runs.push(TextRun {
                        len: display.len() - mark.end,
                        font,
                        color: text_ink.into(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    });
                }
            } else {
                runs.push(TextRun {
                    len: display.len(),
                    font,
                    color: text_ink.into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                });
            }
            Some(window.text_system().shape_line(
                SharedString::from(display.clone()),
                font_size,
                &runs,
                None,
            ))
        };
        let caret_display_idx = self.display_index_from_byte_index(self.caret);
        let selection_display = self.selected_range().map(|range| {
            self.display_index_from_byte_index(range.start)
                ..self.display_index_from_byte_index(range.end)
        });
        let caret_x = line
            .as_ref()
            .map_or(px(0.), |shaped| shaped.x_for_index(caret_display_idx));
        // Keep caret visible: scroll so caret is inside last known viewport.
        if let (Some(shaped), Some(bounds)) = (line.as_ref(), self.last_text_bounds) {
            self.scroll_x = ensure_caret_visible(
                self.scroll_x,
                f32::from(bounds.size.width),
                f32::from(shaped.width()),
                caret_x,
            );
        }
        let scroll_x = self.scroll_x;
        let sel_rect = line.as_ref().zip(selection_display).map(|(shaped, range)| {
            (
                shaped.x_for_index(range.start),
                shaped.x_for_index(range.end),
            )
        });
        self.last_line = line.clone();

        let entity = cx.entity().clone();
        let focus_handle = self.focus_handle.clone();
        let weak = cx.weak_entity();
        let input_canvas = canvas(
            move |bounds, _, cx| {
                let _ = weak.update(cx, |state, _| {
                    state.last_text_bounds = Some(bounds);
                });
                bounds
            },
            move |bounds, _, window, cx| {
                window.handle_input(
                    &focus_handle,
                    ElementInputHandler::new(bounds, entity.clone()),
                    cx,
                );
                if let Some((start_x, end_x)) = sel_rect {
                    let y = bounds.origin.y + (bounds.size.height - px(CARET_HEIGHT)) / 2.;
                    window.paint_quad(gpui::fill(
                        Bounds::new(
                            point(bounds.origin.x + start_x - scroll_x, y),
                            size((end_x - start_x).max(px(1.)), px(CARET_HEIGHT)),
                        ),
                        selection_bg,
                    ));
                }
                if let Some(shaped) = line.as_ref() {
                    let y = bounds.origin.y + (bounds.size.height - px(CARET_HEIGHT)) / 2.;
                    let _ = shaped.paint(
                        point(bounds.origin.x - scroll_x, y),
                        px(CARET_HEIGHT),
                        gpui::TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                if show_cursor {
                    let y = bounds.origin.y + (bounds.size.height - px(CARET_HEIGHT)) / 2.;
                    window.paint_quad(
                        gpui::fill(
                            Bounds::new(
                                point(bounds.origin.x + caret_x - scroll_x, y),
                                size(px(2.), px(CARET_HEIGHT)),
                            ),
                            cursor,
                        )
                        .corner_radii(px(1.)),
                    );
                }
            },
        )
        .min_h(px(CARET_HEIGHT))
        .size_full();

        let content = div()
            .relative()
            .flex()
            .items_center()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .overflow_hidden()
            .when(empty, |row| {
                row.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_color(placeholder_ink)
                        .child(self.placeholder.clone()),
                )
            })
            .child(input_canvas);

        div()
            .id(("text-input", cx.entity_id()))
            .track_focus(&self.focus_handle)
            .tab_stop(true)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.selecting_with_pointer = false;
                }),
            )
            .on_action(cx.listener(|this, _: &Backspace, _window, cx| {
                this.backspace(false, cx);
            }))
            .on_action(cx.listener(|this, _: &Delete, _window, cx| {
                this.delete_forward(false, cx);
            }))
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h(px(input_min_height(&resolve_tokens(&self.tokens))))
            .cursor_text()
            .child(content)
    }
}

/// View element wrapping an [`InputState`].
pub struct Input {
    state: Entity<InputState>,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    leading_actions: Vec<AnyElement>,
    trailing_actions: Vec<AnyElement>,
    full_width: bool,
    tokens: Option<Tokens>,
}

impl Input {
    /// Creates an input view bound to `state`.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            prefix: None,
            suffix: None,
            leading_actions: Vec::new(),
            trailing_actions: Vec::new(),
            full_width: false,
            tokens: None,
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

    /// Renders a trailing element after the text field.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// Appends an inline action element before the text area.
    ///
    /// Actions render inside the field height, after any [`Input::prefix`].
    pub fn leading_action(mut self, action: impl IntoElement) -> Self {
        self.leading_actions.push(action.into_any_element());
        self
    }

    /// Replaces the inline actions rendered before the text area.
    pub fn leading_actions(mut self, actions: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.leading_actions = actions
            .into_iter()
            .map(IntoElement::into_any_element)
            .collect();
        self
    }

    /// Appends an inline action element after the text area.
    ///
    /// Actions render inside the field height, before any [`Input::suffix`].
    pub fn trailing_action(mut self, action: impl IntoElement) -> Self {
        self.trailing_actions.push(action.into_any_element());
        self
    }

    /// Replaces the inline actions rendered after the text area.
    pub fn trailing_actions(mut self, actions: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.trailing_actions = actions
            .into_iter()
            .map(IntoElement::into_any_element)
            .collect();
        self
    }

    /// Uses live `tokens` for the row's min height and inline gap.
    ///
    /// Without this, [`Input`] and [`InputState`] fall back to
    /// [`Tokens::default`]. Pair with [`InputState::tokens`] to keep the
    /// inner field's colours and min height on the same live tokens.
    pub fn with_tokens(mut self, tokens: &Tokens) -> Self {
        self.tokens = Some(tokens.clone());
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
        let tokens = resolve_tokens(&self.tokens);
        let mut el = div()
            .flex()
            .items_center()
            .gap(px(tokens.spacing.scale[1]))
            .min_w_0()
            .h_full()
            .min_h(px(input_min_height(&tokens)))
            .when(self.full_width, |el| el.w_full());
        if let Some(prefix) = self.prefix {
            el = el.child(prefix);
        }
        for action in self.leading_actions {
            el = el.child(action);
        }
        el = el.child(self.state);
        for action in self.trailing_actions {
            el = el.child(action);
        }
        if let Some(suffix) = self.suffix {
            el = el.child(suffix);
        }
        el
    }
}

/// Minimum height for the input row, so it keeps a usable target in flex
/// wrappers that do not set `.h_full()`.
///
/// Derived from the caret height plus one vertical spacing step on each
/// side, floored at the control target height, so it tracks token
/// spacing and density instead of a fixed pixel value.
/// Scroll offset keeping `caret_x` visible in a viewport of `visible_width`
/// when content is `content_width` wide. Clamps to `[0, content - visible]`
/// (or 0 when content fits). Pure, for tests.
pub fn ensure_caret_visible(
    current: Pixels,
    visible_width: f32,
    content_width: f32,
    caret_x: Pixels,
) -> Pixels {
    let visible = visible_width.max(0.);
    let max_scroll = (content_width - visible).max(0.);
    let caret = f32::from(caret_x);
    let mut scroll = f32::from(current);
    if caret < scroll {
        scroll = caret;
    } else if caret + 2. > scroll + visible {
        scroll = caret + 2. - visible;
    }
    px(scroll.clamp(0., max_scroll))
}

fn resolve_tokens(tokens: &Option<Tokens>) -> Tokens {
    tokens.clone().unwrap_or_default()
}

fn input_min_height(tokens: &Tokens) -> f32 {
    (CARET_HEIGHT + 2. * tokens.spacing.scale[2]).max(tokens.controls.target)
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

fn clamp_char_boundary(text: &str, idx: usize) -> usize {
    let mut clamped = idx.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

fn prev_char_boundary(text: &str, idx: usize) -> usize {
    let clamped = clamp_char_boundary(text, idx);
    text[..clamped]
        .char_indices()
        .next_back()
        .map_or(0, |(pos, _)| pos)
}

fn next_char_boundary(text: &str, idx: usize) -> usize {
    let clamped = clamp_char_boundary(text, idx);
    text[clamped..]
        .chars()
        .next()
        .map_or(text.len(), |ch| clamped + ch.len_utf8())
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn prev_word_boundary(text: &str, idx: usize) -> usize {
    let clamped = clamp_char_boundary(text, idx);
    let mut chars = text[..clamped].char_indices().rev().peekable();
    while let Some((_, ch)) = chars.peek().copied() {
        if ch.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
    let Some((pos, first)) = chars.next() else {
        return 0;
    };
    let mut boundary = pos;
    let first_word = is_word_char(first);
    for (p, ch) in chars {
        if is_word_char(ch) != first_word || ch.is_whitespace() {
            break;
        }
        boundary = p;
    }
    boundary
}

fn next_word_boundary(text: &str, idx: usize) -> usize {
    let clamped = clamp_char_boundary(text, idx);
    let mut chars = text[clamped..].char_indices().peekable();
    while let Some((_, ch)) = chars.peek().copied() {
        if ch.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
    let Some((rel, first)) = chars.next() else {
        return text.len();
    };
    let mut boundary = clamped + rel + first.len_utf8();
    let first_word = is_word_char(first);
    for (p, ch) in chars {
        if is_word_char(ch) != first_word || ch.is_whitespace() {
            break;
        }
        boundary = clamped + p + ch.len_utf8();
    }
    boundary
}

fn offset_to_utf16(text: &str, byte_offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, byte_offset);
    text[..clamped].encode_utf16().count()
}

fn utf16_to_offset(text: &str, utf16_offset: usize) -> usize {
    let mut units = 0;
    for (idx, ch) in text.char_indices() {
        if units >= utf16_offset {
            return idx;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn range_to_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    offset_to_utf16(text, range.start)..offset_to_utf16(text, range.end)
}

fn range_from_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    let start = utf16_to_offset(text, range.start);
    let end = utf16_to_offset(text, range.end.max(range.start));
    start..end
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

    #[test]
    fn test_ui_text_input_char_and_word_boundaries() {
        let s = "hello  world_1!";
        assert_eq!(prev_char_boundary(s, 0), 0);
        assert_eq!(prev_char_boundary(s, 5), 4);
        assert_eq!(next_char_boundary(s, 5), 6);
        assert_eq!(next_char_boundary(s, s.len()), s.len());

        assert_eq!(prev_word_boundary(s, s.len()), 14);
        assert_eq!(prev_word_boundary(s, 14), 7);
        assert_eq!(prev_word_boundary(s, 7), 0);
        assert_eq!(next_word_boundary(s, 0), 5);
        assert_eq!(next_word_boundary(s, 5), 14);
        assert_eq!(next_word_boundary(s, 14), s.len());
    }

    #[test]
    fn test_ui_text_input_ensure_caret_visible_includes_caret_width_at_right_edge() {
        // Caret at 99 in a 100px viewport: 2px caret would clip, so scroll by 1.
        assert_eq!(ensure_caret_visible(px(0.), 100., 300., px(99.)), px(1.));
        assert_eq!(ensure_caret_visible(px(0.), 100., 300., px(98.)), px(0.));
        assert_eq!(ensure_caret_visible(px(0.), 100., 300., px(100.)), px(2.));
        // Resized narrower: stale scroll clamps into the new range.
        assert_eq!(ensure_caret_visible(px(200.), 50., 300., px(10.)), px(10.));
        assert_eq!(ensure_caret_visible(px(200.), 50., 80., px(70.)), px(30.));
    }

    #[test]
    fn test_ui_text_input_ensure_caret_visible_scrolls_and_clamps() {
        assert_eq!(ensure_caret_visible(px(0.), 100., 300., px(50.)), px(0.));
        assert_eq!(ensure_caret_visible(px(0.), 100., 300., px(150.)), px(52.));
        assert_eq!(ensure_caret_visible(px(50.), 100., 300., px(10.)), px(10.));
        assert_eq!(ensure_caret_visible(px(0.), 100., 300., px(999.)), px(200.));
        assert_eq!(ensure_caret_visible(px(0.), 100., 80., px(70.)), px(0.));
    }

    #[gpui::test]
    fn test_ui_text_input_nonempty_value_inside_auto_height_field(cx: &mut gpui::TestAppContext) {
        // InputState keeps a non-empty value and a min-height guard even
        // when its parent is an auto-height controls::field (no h_full).
        struct Probe;
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let tokens = Tokens::default();
                let state = cx.new(|cx| InputState::new(window, cx).default_value("hello"));
                div().child(
                    crate::theme::controls::field(
                        gpui::ElementId::from("test-field"),
                        false,
                        &tokens,
                    )
                    .child(state),
                )
            }
        }
        let _window = cx.add_window_view(|_, _| Probe);
        // Pure guard: field min height is at least the control target.
        assert!(Tokens::default().controls.target > 0.);
        assert!(input_min_height(&Tokens::default()) >= Tokens::default().controls.target);
    }

    #[test]
    fn test_ui_text_input_min_height_exceeds_caret_height() {
        let default_height = input_min_height(&Tokens::default());
        assert!(default_height > CARET_HEIGHT);
        assert!(default_height >= Tokens::default().controls.target);

        let mut spaced = Tokens::default();
        spaced.spacing.scale[2] += 4.;
        assert!(input_min_height(&spaced) > default_height);

        let mut targeted = Tokens::default();
        targeted.controls.target = default_height + 8.;
        assert_eq!(input_min_height(&targeted), targeted.controls.target);
    }

    #[gpui::test]
    fn test_ui_text_input_with_tokens_uses_live_tokens_for_min_height(
        cx: &mut gpui::TestAppContext,
    ) {
        let mut live = Tokens::default();
        live.controls.target = 64.;
        live.spacing.scale[2] = 12.;

        let default_height = input_min_height(&Tokens::default());
        assert_ne!(input_min_height(&live), default_height);

        struct Probe {
            live: Tokens,
        }
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let state = cx.new(|cx| InputState::new(window, cx).tokens(&self.live));
                assert!(state.read(cx).tokens.is_some());
                assert_eq!(state.read(cx).cursor_color, self.live.controls.text_cursor);
                assert_eq!(state.read(cx).placeholder_color, self.live.colors.ink_3);

                let input = Input::new(&state).with_tokens(&self.live);
                assert!(input.tokens.is_some());
                assert_eq!(
                    input_min_height(&resolve_tokens(&input.tokens)),
                    input_min_height(&self.live)
                );
                assert_ne!(
                    input_min_height(&resolve_tokens(&input.tokens)),
                    input_min_height(&Tokens::default())
                );

                let plain = Input::new(&state);
                assert_eq!(
                    input_min_height(&resolve_tokens(&plain.tokens)),
                    input_min_height(&Tokens::default())
                );
                div().child(input).child(plain)
            }
        }
        let _ = cx.add_window_view(|_, _| Probe { live });
    }

    #[gpui::test]
    fn test_ui_text_input_action_builders_append_and_replace(cx: &mut gpui::TestAppContext) {
        struct Probe;
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let state = cx.new(|cx| InputState::new(window, cx));
                let appended = Input::new(&state)
                    .leading_action(div().id("lead-1"))
                    .leading_action(div().id("lead-2"))
                    .trailing_action(div().id("trail-1"));
                assert_eq!(appended.leading_actions.len(), 2);
                assert_eq!(appended.trailing_actions.len(), 1);
                assert!(appended.prefix.is_none());
                assert!(appended.suffix.is_none());

                let replaced = Input::new(&state)
                    .leading_action(div().id("lead-old"))
                    .leading_actions([div().id("lead-new")])
                    .trailing_actions([div().id("trail-a"), div().id("trail-b")]);
                assert_eq!(replaced.leading_actions.len(), 1);
                assert_eq!(replaced.trailing_actions.len(), 2);
                div().child(appended).child(replaced)
            }
        }
        let _ = cx.add_window_view(|_, _| Probe);
    }

    #[gpui::test]
    fn test_ui_text_input_prefix_suffix_coexist_with_actions(cx: &mut gpui::TestAppContext) {
        struct Probe;
        impl Render for Probe {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let state = cx.new(|cx| InputState::new(window, cx));
                let input = Input::new(&state)
                    .prefix(div().id("prefix"))
                    .leading_action(div().id("lead"))
                    .trailing_action(div().id("trail"))
                    .suffix(div().id("suffix"));
                assert!(input.prefix.is_some());
                assert!(input.suffix.is_some());
                assert_eq!(input.leading_actions.len(), 1);
                assert_eq!(input.trailing_actions.len(), 1);
                div().child(input)
            }
        }
        let _ = cx.add_window_view(|_, _| Probe);
    }

    #[test]
    fn test_ui_text_input_utf16_conversions_with_multibyte_chars() {
        let s = "aé😀z";
        assert_eq!(offset_to_utf16(s, 0), 0);
        assert_eq!(offset_to_utf16(s, 1), 1);
        assert_eq!(offset_to_utf16(s, 3), 2);
        assert_eq!(offset_to_utf16(s, 7), 4);
        assert_eq!(offset_to_utf16(s, 8), 5);

        assert_eq!(utf16_to_offset(s, 0), 0);
        assert_eq!(utf16_to_offset(s, 1), 1);
        assert_eq!(utf16_to_offset(s, 2), 3);
        assert_eq!(utf16_to_offset(s, 4), 7);
        assert_eq!(utf16_to_offset(s, 5), 8);

        let range = range_from_utf16(s, &(2..4));
        assert_eq!(&s[range], "😀");
    }
}
