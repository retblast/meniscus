//! Virtualized, sortable table primitives.

use gpui::{Role, SharedString, div, prelude::*, px};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

impl SortDirection {
    pub fn toggled(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    Fixed(f32),
    Flex(f32),
}

#[derive(Clone, Debug)]
pub struct TableColumn {
    pub id: SharedString,
    pub label: SharedString,
    pub width: ColumnWidth,
    pub sortable: bool,
    pub align: SharedString,
    pub min_width: f32,
}

impl TableColumn {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            width: ColumnWidth::Flex(1.0),
            sortable: false,
            align: SharedString::from("left"),
            min_width: 0.0,
        }
    }

    pub fn width(mut self, width: ColumnWidth) -> Self {
        self.width = width;
        self
    }

    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    pub fn align(mut self, align: impl Into<SharedString>) -> Self {
        self.align = align.into();
        self
    }

    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }
}

#[derive(Clone, Debug)]
pub struct SortState {
    pub column_id: SharedString,
    pub direction: SortDirection,
}

impl SortState {
    pub fn next_for(&self, column_id: &str) -> Self {
        if self.column_id.as_str() == column_id {
            SortState {
                column_id: self.column_id.clone(),
                direction: self.direction.toggled(),
            }
        } else {
            SortState {
                column_id: SharedString::from(column_id),
                direction: SortDirection::Ascending,
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SelectionModel {
    single: bool,
    selected: Vec<usize>,
}

impl SelectionModel {
    pub fn new_single() -> Self {
        Self {
            single: true,
            selected: Vec::new(),
        }
    }

    pub fn new_multi() -> Self {
        Self {
            single: false,
            selected: Vec::new(),
        }
    }

    pub fn select_only(&mut self, index: usize) {
        self.selected.clear();
        self.selected.push(index);
    }

    pub fn toggle(&mut self, index: usize) {
        if self.single {
            if self.is_selected(index) {
                self.selected.clear();
            } else {
                self.select_only(index);
            }
            return;
        }
        if let Some(pos) = self.selected.iter().position(|&i| i == index) {
            self.selected.remove(pos);
        } else {
            self.selected.push(index);
        }
    }

    pub fn select_range(&mut self, from: usize, to: usize) {
        let (a, b) = if from <= to { (from, to) } else { (to, from) };
        self.selected.clear();
        for i in a..=b {
            self.selected.push(i);
        }
        if self.single && !self.selected.is_empty() {
            let last = *self.selected.last().unwrap_or(&a);
            self.selected.clear();
            self.selected.push(last);
        }
    }

    pub fn select_all(&mut self, count: usize) {
        if self.single {
            return;
        }
        self.selected.clear();
        for i in 0..count {
            self.selected.push(i);
        }
    }

    pub fn clear(&mut self) {
        self.selected.clear();
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    pub fn selected_indices(&self) -> &[usize] {
        &self.selected
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualRange {
    pub start: usize,
    pub end: usize,
    pub top_spacer_px: f32,
    pub bottom_spacer_px: f32,
    /// Fractional remainder of `scroll_offset_px` past the first rendered
    /// row. Renderers shift the rendered block up by this amount so the
    /// first visible row sits at the viewport top instead of below it.
    pub scroll_offset_px: f32,
}

/// Compute the rows to render for a virtualized list.
///
/// Overscan is retained during overscroll past the end of the list.
/// The range is clamped so `end == total_rows`, but `start` may remain
/// below `end` (for example `start = total_rows - overscan_rows`).
/// Keeping those trailing rows avoids blank frames while the scroll
/// offset settles back into range.
pub fn visible_row_range(
    total_rows: usize,
    row_height_px: f32,
    viewport_height_px: f32,
    scroll_offset_px: f32,
    overscan_rows: usize,
) -> VirtualRange {
    let empty = VirtualRange {
        start: 0,
        end: 0,
        top_spacer_px: 0.0,
        bottom_spacer_px: 0.0,
        scroll_offset_px: 0.0,
    };
    if total_rows == 0
        || !row_height_px.is_finite()
        || row_height_px <= 0.0
        || !viewport_height_px.is_finite()
        || viewport_height_px <= 0.0
        || !scroll_offset_px.is_finite()
    {
        return empty;
    }
    let scroll_offset_px = scroll_offset_px.max(0.0);
    let first = (scroll_offset_px / row_height_px).floor() as usize;
    let first = first.min(total_rows);
    let visible_count = (viewport_height_px / row_height_px).ceil() as usize;
    let start = first.saturating_sub(overscan_rows).min(total_rows);
    let end = first
        .saturating_add(visible_count)
        .saturating_add(overscan_rows)
        .min(total_rows)
        .max(start);
    let top_spacer_px = start as f32 * row_height_px;
    let total_height = total_rows as f32 * row_height_px;
    let bottom_spacer_px = (total_height - end as f32 * row_height_px).max(0.0);
    // Remainder past the first rendered row: e.g. offset 175 with 20px
    // rows and start 8 leaves 15px to shift up, not 175px of spacer.
    let scroll_offset_px = (scroll_offset_px - top_spacer_px).max(0.0);
    VirtualRange {
        start,
        end,
        top_spacer_px,
        bottom_spacer_px,
        scroll_offset_px,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavKey {
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

pub fn navigate_list_index(
    current: Option<usize>,
    key: NavKey,
    total_rows: usize,
    page_size: usize,
) -> Option<usize> {
    if total_rows == 0 {
        return None;
    }
    let cur = current.unwrap_or(0).min(total_rows.saturating_sub(1));
    let next = match key {
        NavKey::Up => cur.saturating_sub(1),
        NavKey::Down => cur.saturating_add(1).min(total_rows.saturating_sub(1)),
        NavKey::Home => 0,
        NavKey::End => total_rows.saturating_sub(1),
        NavKey::PageUp => cur.saturating_sub(page_size.max(1)),
        NavKey::PageDown => cur
            .saturating_add(page_size.max(1))
            .min(total_rows.saturating_sub(1)),
    };
    Some(next)
}

// GPUI primitives
pub fn sortable_header(
    label: impl Into<SharedString>,
    sorted: bool,
    direction: SortDirection,
    on_click: impl Fn() + 'static,
) -> gpui::Stateful<gpui::Div> {
    let label: SharedString = label.into();
    let indicator = if sorted {
        match direction {
            SortDirection::Ascending => "▲",
            SortDirection::Descending => "▼",
        }
    } else {
        ""
    };
    let aria_label = if sorted {
        format!("{}: sorted {}", label, direction)
    } else {
        format!("{}: not sorted", label)
    };
    div()
        .id(label.clone())
        .role(Role::Button)
        .aria_label(aria_label)
        .focusable()
        .tab_index(0)
        .flex()
        .items_center()
        .gap_1()
        .cursor_pointer()
        .on_click(move |_, _, _| on_click())
        .child(label)
        .child(indicator)
}

/// Shift a rendered block up by `top_spacer_px + scroll_offset_px`.
///
/// The block keeps `top_spacer_px` above the first rendered row so total
/// content height stays accurate; shifting by both cancels the spacer and
/// positions the scroll offset at the viewport top, so scrolling down
/// reveals lower rows instead of pushing rows down off-screen.
pub fn scrolled_block(range: VirtualRange, block: gpui::Div) -> gpui::Div {
    let shift = range.top_spacer_px + range.scroll_offset_px;
    block.relative().top(px(-shift))
}

pub fn virtualized_container(
    range: VirtualRange,
    render_row: impl Fn(usize) -> gpui::AnyElement + 'static,
) -> gpui::Div {
    let mut block = div().child(div().h(px(range.top_spacer_px)));
    for i in range.start..range.end {
        block = block.child(render_row(i));
    }
    block = block.child(div().h(px(range.bottom_spacer_px)));
    div().overflow_hidden().child(scrolled_block(range, block))
}

/// Render a virtualized row viewport with a wired overlay scrollbar.
///
/// `scroll_offset_px` is the current positive vertical offset in px, and
/// `content_height_px` is the total virtualized height in px. Track clicks
/// and thumb drags call `on_scroll` with the next clamped offset in px.
pub fn virtualized_container_with_scrollbar(
    id: impl Into<gpui::SharedString>,
    range: VirtualRange,
    scroll_offset_px: f32,
    content_height_px: f32,
    render_row: impl Fn(usize) -> gpui::AnyElement + 'static,
    tokens: &crate::theme::Tokens,
    on_scroll: impl Fn(f32, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Div {
    let id: gpui::SharedString = id.into();
    div()
        .relative()
        .size_full()
        .min_h_0()
        .overflow_hidden()
        .child(virtualized_container(range, render_row))
        .child(crate::scrollbar::virtual_scrollbar_interactive(
            format!("{id}-scrollbar"),
            scroll_offset_px,
            content_height_px,
            crate::scrollbar::ScrollbarAxis::Vertical,
            crate::scrollbar::ScrollbarStyle::from_tokens(tokens),
            tokens,
            on_scroll,
        ))
}

impl fmt::Display for SortDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SortDirection::Ascending => write!(f, "ascending"),
            SortDirection::Descending => write!(f, "descending"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_table_visible_row_range_empty() -> Result<(), Box<dyn std::error::Error>> {
        let r = visible_row_range(0, 20.0, 100.0, 0.0, 2);
        assert_eq!(r.start, 0);
        assert_eq!(r.end, 0);
        Ok(())
    }

    #[test]
    fn test_table_sort_state_toggle() -> Result<(), Box<dyn std::error::Error>> {
        let s = SortState {
            column_id: SharedString::from("name"),
            direction: SortDirection::Ascending,
        };
        let s2 = s.next_for("name");
        assert_eq!(s2.direction, SortDirection::Descending);
        let s3 = s2.next_for("size");
        assert_eq!(s3.column_id.as_str(), "size");
        assert_eq!(s3.direction, SortDirection::Ascending);
        Ok(())
    }

    #[test]
    fn test_table_selection_model() -> Result<(), Box<dyn std::error::Error>> {
        let mut m = SelectionModel::new_multi();
        m.select_only(1);
        m.toggle(2);
        assert!(m.is_selected(1));
        assert!(m.is_selected(2));
        m.select_range(3, 5);
        assert_eq!(m.selected_indices(), &[3, 4, 5]);
        m.select_all(4);
        assert_eq!(m.selected_indices(), &[0, 1, 2, 3]);
        m.clear();
        assert!(m.selected_indices().is_empty());
        Ok(())
    }

    #[test]
    fn test_table_navigate_list_index() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(navigate_list_index(None, NavKey::Down, 5, 2), Some(1));
        assert_eq!(navigate_list_index(Some(4), NavKey::Down, 5, 2), Some(4));
        assert_eq!(navigate_list_index(Some(2), NavKey::Home, 5, 2), Some(0));
        assert_eq!(navigate_list_index(Some(2), NavKey::End, 5, 2), Some(4));
        assert_eq!(
            navigate_list_index(Some(2), NavKey::PageDown, 5, 2),
            Some(4)
        );
        Ok(())
    }
    #[test]
    fn test_table_visible_row_range_negative_offset() -> Result<(), Box<dyn std::error::Error>> {
        let r = visible_row_range(10, 20.0, 100.0, -50.0, 1);
        assert_eq!(r.start, 0);
        assert!(r.end <= 10);
        assert_eq!(r.top_spacer_px, 0.0);
        Ok(())
    }

    #[test]
    fn test_table_visible_row_range_overscrolled_offset() -> Result<(), Box<dyn std::error::Error>>
    {
        let r = visible_row_range(10, 20.0, 100.0, 10_000.0, 2);
        assert_eq!(r.start, 8);
        assert_eq!(r.end, 10);
        assert_eq!(r.top_spacer_px, 160.0);
        assert_eq!(r.bottom_spacer_px, 0.0);
        Ok(())
    }

    #[test]
    fn test_table_visible_row_range_zero_viewport() -> Result<(), Box<dyn std::error::Error>> {
        let r = visible_row_range(10, 20.0, 0.0, 40.0, 1);
        assert_eq!(r.start, 0);
        assert_eq!(r.end, 0);
        assert_eq!(r.top_spacer_px, 0.0);
        assert_eq!(r.bottom_spacer_px, 0.0);
        let r = visible_row_range(10, 20.0, f32::NAN, 0.0, 0);
        assert_eq!((r.start, r.end), (0, 0));
        Ok(())
    }

    #[test]
    fn test_table_visible_row_range_scroll_offset_is_negative_shift()
    -> Result<(), Box<dyn std::error::Error>> {
        // Offset 175 with 20px rows: first row 8, spacer 160, remainder 15.
        // The renderer offsets by -15px (scrolled_block), not +175px.
        let r = visible_row_range(20, 20.0, 100.0, 175.0, 0);
        assert_eq!(r.start, 8);
        assert_eq!(r.top_spacer_px, 160.0);
        assert_eq!(r.scroll_offset_px, 15.0);
        assert_eq!(-r.scroll_offset_px, -15.0);
        // Aligned offsets leave no shift.
        let aligned = visible_row_range(20, 20.0, 100.0, 160.0, 0);
        assert_eq!(aligned.scroll_offset_px, 0.0);
        Ok(())
    }

    #[test]
    fn test_table_navigate_list_index_stale_current() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(navigate_list_index(Some(99), NavKey::Down, 5, 2), Some(4));
        assert_eq!(navigate_list_index(Some(99), NavKey::Up, 5, 2), Some(3));
        assert_eq!(navigate_list_index(Some(99), NavKey::PageUp, 5, 2), Some(2));
        Ok(())
    }
}
