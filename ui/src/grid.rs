//! Virtualized icon-grid primitives.

use crate::table::VirtualRange;
use gpui::{div, prelude::*, px};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLayout {
    pub columns: usize,
    pub cell_width_px: f32,
    pub cell_height_px: f32,
    pub gap_px: f32,
    pub rows: usize,
    pub item_count: usize,
}

pub fn compute_grid_layout(
    viewport_width_px: f32,
    min_cell_width_px: f32,
    cell_height_px: f32,
    gap_px: f32,
    item_count: usize,
) -> GridLayout {
    let viewport_width_px = if viewport_width_px.is_finite() {
        viewport_width_px.max(0.0)
    } else {
        0.0
    };
    let gap_px = if gap_px.is_finite() {
        gap_px.max(0.0)
    } else {
        0.0
    };
    let columns = if !min_cell_width_px.is_finite() || min_cell_width_px <= 0.0 {
        1usize
    } else {
        let denom = min_cell_width_px + gap_px;
        let cols = ((viewport_width_px + gap_px) / denom).floor() as usize;
        cols.max(1)
    };
    let rows = if item_count == 0 {
        0
    } else {
        item_count.div_ceil(columns)
    };
    let cell_width_px =
        (viewport_width_px - gap_px * columns.saturating_sub(1) as f32) / columns as f32;
    GridLayout {
        columns,
        cell_width_px: cell_width_px.max(0.0),
        cell_height_px: if cell_height_px.is_finite() {
            cell_height_px.max(0.0)
        } else {
            0.0
        },
        gap_px,
        rows,
        item_count,
    }
}

/// Compute the grid rows to render for a virtualized grid.
///
/// Overscan is retained during overscroll past the end of the list.
/// The range is clamped so `end == layout.rows`, but `start` may remain
/// below `end` (for example `start = layout.rows - overscan_rows`).
/// Keeping those trailing rows avoids blank frames while the scroll
/// offset settles back into range.
pub fn visible_grid_range(
    layout: GridLayout,
    viewport_height_px: f32,
    scroll_offset_px: f32,
    overscan_rows: usize,
) -> VirtualRange {
    let total_rows = layout.rows;
    let row_height_px = layout.cell_height_px + layout.gap_px;
    crate::table::visible_row_range(
        total_rows,
        row_height_px,
        viewport_height_px,
        scroll_offset_px,
        overscan_rows,
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GridNavKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

pub fn navigate_grid_index(
    current: Option<usize>,
    key: GridNavKey,
    layout: GridLayout,
    page_rows: usize,
) -> Option<usize> {
    if layout.item_count == 0 || layout.columns == 0 {
        return None;
    }
    let total = layout.item_count;
    let cur = current.unwrap_or(0).min(total.saturating_sub(1));
    let (row, col) = (cur / layout.columns, cur % layout.columns);
    let next = match key {
        GridNavKey::Left => {
            if col == 0 {
                cur
            } else {
                cur - 1
            }
        }
        GridNavKey::Right => {
            let last_in_row = ((row + 1) * layout.columns).min(total) - 1;
            if cur >= last_in_row { cur } else { cur + 1 }
        }
        GridNavKey::Up => if row == 0 {
            cur
        } else {
            (row - 1) * layout.columns + col
        }
        .min(total - 1),
        GridNavKey::Down => {
            let new_row = row + 1;
            if new_row >= layout.rows {
                cur
            } else {
                let idx = new_row * layout.columns + col;
                if idx >= total { cur } else { idx }
            }
        }
        GridNavKey::Home => 0,
        GridNavKey::End => total - 1,
        GridNavKey::PageUp => {
            let new_row = row.saturating_sub(page_rows.max(1));
            new_row * layout.columns + col
        }
        .min(total - 1),
        GridNavKey::PageDown => {
            let new_row = (row + page_rows.max(1)).min(layout.rows - 1);
            let idx = new_row * layout.columns + col;
            if idx >= total { total - 1 } else { idx }
        }
    };
    Some(next.min(total - 1))
}

pub fn virtualized_grid_viewport(
    range: VirtualRange,
    layout: GridLayout,
    render_cell: impl Fn(usize) -> gpui::AnyElement + 'static,
) -> gpui::Div {
    let mut block = div().child(div().h(px(range.top_spacer_px)));
    for r in range.start..range.end {
        let mut row_div = div().flex().gap(px(layout.gap_px));
        for c in 0..layout.columns {
            let idx = r.saturating_mul(layout.columns).saturating_add(c);
            if idx >= layout.item_count {
                break;
            }
            row_div = row_div.child(div().w(px(layout.cell_width_px)).child(render_cell(idx)));
        }
        block = block.child(row_div);
        if r + 1 < layout.rows && layout.gap_px > 0.0 {
            block = block.child(div().h(px(layout.gap_px)));
        }
    }
    block = block.child(div().h(px(range.bottom_spacer_px)));
    // Shift up by the fractional remainder so scrolling down reveals
    // lower rows instead of pushing rendered rows down off-screen.
    div()
        .overflow_hidden()
        .child(crate::table::scrolled_block(range, block))
}

/// Render a virtualized grid viewport with a wired overlay scrollbar.
///
/// `scroll_offset_px` is the current positive vertical offset in px. Track
/// clicks and thumb drags call `on_scroll` with the next clamped offset in px.
pub fn virtualized_grid_container_with_scrollbar(
    id: impl Into<gpui::SharedString>,
    layout: GridLayout,
    range: crate::table::VirtualRange,
    scroll_offset_px: f32,
    render_cell: impl Fn(usize) -> gpui::AnyElement + 'static,
    tokens: &crate::theme::Tokens,
    on_scroll: impl Fn(f32, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Div {
    let id: gpui::SharedString = id.into();
    let content_height_px = layout.rows as f32 * layout.cell_height_px
        + layout.rows.saturating_sub(1) as f32 * layout.gap_px;
    div()
        .relative()
        .size_full()
        .min_h_0()
        .overflow_hidden()
        .child(virtualized_grid_viewport(range, layout, render_cell))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_compute_layout_narrow() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(100.0, 80.0, 40.0, 8.0, 5);
        assert_eq!(l.columns, 1);
        assert_eq!(l.rows, 5);
        Ok(())
    }

    #[test]
    fn test_grid_compute_layout_wide() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(400.0, 80.0, 40.0, 8.0, 10);
        assert!(l.columns >= 2);
        Ok(())
    }

    #[test]
    fn test_grid_compute_layout_empty() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(400.0, 80.0, 40.0, 8.0, 0);
        assert_eq!(l.rows, 0);
        Ok(())
    }

    #[test]
    fn test_grid_navigate() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(200.0, 80.0, 40.0, 8.0, 6);
        assert_eq!(navigate_grid_index(None, GridNavKey::Right, l, 1), Some(1));
        assert_eq!(
            navigate_grid_index(Some(0), GridNavKey::Down, l, 1),
            Some(l.columns)
        );
        assert_eq!(
            navigate_grid_index(Some(0), GridNavKey::Home, l, 1),
            Some(0)
        );
        assert_eq!(navigate_grid_index(Some(0), GridNavKey::End, l, 1), Some(5));
        Ok(())
    }
    #[test]
    fn test_grid_compute_layout_negative_viewport_and_gap() -> Result<(), Box<dyn std::error::Error>>
    {
        let l = compute_grid_layout(-100.0, 80.0, 40.0, -8.0, 5);
        assert_eq!(l.columns, 1);
        assert_eq!(l.rows, 5);
        assert_eq!(l.item_count, 5);
        assert_eq!(l.cell_width_px, 0.0);
        assert_eq!(l.gap_px, 0.0);
        Ok(())
    }

    #[test]
    fn test_grid_compute_layout_zero_viewport() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(0.0, 80.0, 40.0, 8.0, 3);
        assert_eq!(l.columns, 1);
        assert_eq!(l.rows, 3);
        Ok(())
    }

    #[test]
    fn test_grid_navigate_partial_last_row() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(200.0, 80.0, 40.0, 8.0, 5);
        assert_eq!(l.item_count, 5);
        assert_eq!(l.rows, 3);
        assert_eq!(
            navigate_grid_index(Some(4), GridNavKey::Right, l, 1),
            Some(4)
        );
        assert_eq!(navigate_grid_index(Some(4), GridNavKey::End, l, 1), Some(4));
        assert_eq!(
            navigate_grid_index(Some(2), GridNavKey::Down, l, 1),
            Some(4)
        );
        assert_eq!(
            navigate_grid_index(Some(3), GridNavKey::Down, l, 1),
            Some(3)
        );
        assert_eq!(
            navigate_grid_index(Some(4), GridNavKey::Down, l, 1),
            Some(4)
        );
        Ok(())
    }

    #[test]
    fn test_grid_visible_range_scroll_offset_is_negative_shift()
    -> Result<(), Box<dyn std::error::Error>> {
        // Row height 40+8=48: offset 100 -> first row 2, spacer 96, remainder 4.
        let l = compute_grid_layout(200.0, 80.0, 40.0, 8.0, 20);
        let r = visible_grid_range(l, 100.0, 100.0, 0);
        assert_eq!(r.start, 2);
        assert_eq!(r.top_spacer_px, 96.0);
        assert_eq!(r.scroll_offset_px, 4.0);
        Ok(())
    }

    #[test]
    fn test_grid_visible_range_overscan_clamped() -> Result<(), Box<dyn std::error::Error>> {
        let l = compute_grid_layout(200.0, 80.0, 40.0, 8.0, 5);
        let r = visible_grid_range(l, 100.0, -50.0, 10);
        assert_eq!(r.start, 0);
        assert!(r.end <= l.rows);
        assert_eq!(r.top_spacer_px, 0.0);
        Ok(())
    }
}
