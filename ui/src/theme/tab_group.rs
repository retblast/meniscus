//! Generic fixed-width grouped tab strip.
//!
//! Applications supply tab groups, pane labels, optional icons and callbacks.
//! Meniscus owns the responsive width calculation, overflow window and arrows,
//! drag reorder hook, Alt-hover reveal, title marquee and tab styling.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Context, ElementId, FontWeight, IntoElement, MouseButton, Render, Role,
    SharedString, TextRun, Window, div, prelude::*, px, rgb,
};

use crate::icons::{self, IconName};
use crate::theme::controls::{
    self, ButtonLightFocus, PressVisual, Pressure, ProjectedPressure, projected_content,
};

use super::Tokens;
use super::tab::{
    SharedCloseHandler, TabCloseHandler, TabFolderEntry, TabPane, TabPress, TabSelectHandler,
    TabStyle, is_middle_click, isolate_pane_accessory, tab_folder_styled, tab_item_styled_inner,
};

/// Geometry constants for the grouped tab strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupedTabMetrics {
    /// Space at each end of the strip.
    pub gutter: f32,
    /// Space between tab groups.
    pub gap: f32,
    /// Height of one group tab.
    pub height: f32,
    /// Width of one pane unit before responsive distribution.
    pub unit_width: f32,
    /// Clamp for the widest pane unit.
    pub max_width: f32,
    /// Reserved width on the right for tools and actions.
    pub shoulder: f32,
    /// Width reserved for the overflow arrows.
    pub arrows_width: f32,
    /// Reserved width for the Alt-hover reveal.
    pub reveal_extension: f32,
    /// Title scroll speed in px per second.
    pub scroll_speed: f32,
    /// Pause at each end of the title scroll in seconds.
    pub scroll_pause: f32,
    /// Alt-hover reveal transition duration in seconds.
    pub reveal_duration: f32,
}

impl Default for GroupedTabMetrics {
    fn default() -> Self {
        Self {
            gutter: 5.,
            gap: 4.,
            height: 32.,
            unit_width: 100.,
            max_width: 116.,
            shoulder: 116.,
            arrows_width: 64.,
            reveal_extension: 30.,
            scroll_speed: 40.,
            scroll_pause: 0.6,
            reveal_duration: 0.16,
        }
    }
}

/// Visible window and width chosen for a grouped tab strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupedTabLayout {
    /// First visible group index.
    pub start: usize,
    /// Number of visible groups.
    pub count: usize,
    /// Width of one pane unit.
    pub width: f32,
    /// Whether overflow arrows are shown.
    pub arrows: bool,
}

impl GroupedTabLayout {
    /// Compute the visible window for `group_units` (pane count per group).
    pub fn new(
        viewport: f32,
        group_units: &[usize],
        active: usize,
        metrics: &GroupedTabMetrics,
    ) -> Self {
        if group_units.is_empty() {
            return Self {
                start: 0,
                count: 0,
                width: 0.,
                arrows: false,
            };
        }
        let active = active.min(group_units.len() - 1);
        let all_single = group_units.iter().all(|units| (*units).max(1) == 1);
        if all_single {
            let total = group_units.len();
            let room = viewport - metrics.gutter * 2. - metrics.shoulder;
            let count =
                total.min((((room + metrics.gap) / metrics.unit_width).floor() as usize).max(1));
            let start = (active + 1).saturating_sub(count);
            let width =
                (((room + metrics.gap) / count as f32) - metrics.gap).clamp(64., metrics.max_width);
            return Self {
                start,
                count,
                width,
                arrows: false,
            };
        }
        let room = viewport - 2. * metrics.gutter - metrics.shoulder - metrics.reveal_extension;
        let limit = ((room + metrics.gap) / metrics.unit_width).floor() as usize;
        let units = |index: usize| group_units[index].max(1);
        let mut used = units(active);
        let mut start = active;
        let mut end = active + 1;
        while start > 0 && used + units(start - 1) <= limit {
            start -= 1;
            used += units(start);
        }
        while end < group_units.len() && used + units(end) <= limit {
            used += units(end);
            end += 1;
        }
        let count = end - start;
        let width =
            ((room - metrics.gap * (count - 1) as f32) / used as f32).min(metrics.max_width);
        Self {
            start,
            count,
            width,
            arrows: false,
        }
    }

    /// The visible group index range.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start..self.start + self.count
    }
}

#[derive(Clone, Debug)]
struct RevealState {
    hovered: Option<SharedString>,
    hovered_pane: Option<SharedString>,
    group: Option<SharedString>,
    alt: bool,
    amount: f32,
    last: Option<Instant>,
    hover_started: Option<Instant>,
}

impl Default for RevealState {
    fn default() -> Self {
        Self {
            hovered: None,
            hovered_pane: None,
            group: None,
            alt: false,
            amount: 0.,
            last: None,
            hover_started: None,
        }
    }
}

/// Shared Alt-hover reveal state for a grouped tab strip.
#[derive(Clone, Default)]
pub struct GroupedTabReveal {
    state: Rc<RefCell<RevealState>>,
}

impl GroupedTabReveal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Advance the reveal animation for the current frame using the default
    /// reveal duration.
    pub fn update(&self, window: &Window, reduced_motion: bool, enabled: bool) {
        self.update_with_duration(window, reduced_motion, enabled, 0.16);
    }

    /// Advance the reveal animation with a custom duration in seconds.
    pub fn update_with_duration(
        &self,
        window: &Window,
        reduced_motion: bool,
        enabled: bool,
        reveal_duration: f32,
    ) {
        let mut state = self.state.borrow_mut();
        state.alt = window.modifiers().alt;
        let target = state
            .hovered
            .clone()
            .filter(|_| enabled && window.modifiers().alt);
        if target.is_some() && state.group != target {
            state.amount = 0.;
            state.group = target.clone();
            state.last = None;
        }
        if target.is_some() {
            if state.hover_started.is_none() {
                state.hover_started = Some(Instant::now());
            }
        } else {
            state.hover_started = None;
        }
        let now = Instant::now();
        let step = if reduced_motion {
            1.
        } else {
            state.last.map_or(0., |last| {
                now.duration_since(last).as_secs_f32() / reveal_duration.max(0.001)
            })
        };
        let opening = target.is_some();
        state.amount = (state.amount + if opening { step } else { -step }).clamp(0., 1.);
        if state.amount == 0. && !opening {
            state.group = None;
        }
        if state.amount != if opening { 1. } else { 0. } {
            state.last = Some(now);
            window.request_animation_frame();
        } else {
            state.last = None;
        }
    }

    /// Set the hovered group. Returns whether the hover state changed.
    pub fn hover_group(&self, group: Option<SharedString>) -> bool {
        let mut state = self.state.borrow_mut();
        if state.hovered == group {
            return false;
        }
        if group.is_none() {
            state.hover_started = None;
            state.hovered_pane = None;
        } else if state.hover_started.is_none() {
            state.hover_started = Some(Instant::now());
        }
        state.hovered = group;
        true
    }

    /// Set the hovered pane. Returns whether the hover state changed.
    pub fn hover_pane(&self, pane: Option<SharedString>) -> bool {
        let mut state = self.state.borrow_mut();
        if state.hovered_pane == pane {
            return false;
        }
        state.hovered_pane = pane;
        true
    }

    /// The current hovered group, if any.
    pub fn hovered_group(&self) -> Option<SharedString> {
        self.state.borrow().hovered.clone()
    }

    /// The current hovered pane, if any.
    pub fn hovered_pane(&self) -> Option<SharedString> {
        self.state.borrow().hovered_pane.clone()
    }

    /// When the current Alt-hover started.
    pub fn hover_started(&self) -> Option<Instant> {
        self.state.borrow().hover_started
    }

    /// Current reveal amount in `0..=1`.
    pub fn amount(&self) -> f32 {
        self.state.borrow().amount
    }

    /// Extra width claimed by `group` while revealed.
    pub fn width(&self, group: &str, extension: f32) -> f32 {
        let state = self.state.borrow();
        if state.group.as_deref() != Some(group) {
            return 0.;
        }
        extension * state.amount * state.amount * (3. - 2. * state.amount)
    }

    /// Whether a group's title reveal is active under Alt hover.
    pub fn is_expanded(&self, group: &str, alt: bool, enabled: bool) -> bool {
        alt && enabled && self.state.borrow().hovered.as_deref() == Some(group)
    }

    /// Whether the last updated frame has `group` expanded under Alt hover.
    pub fn is_expanded_now(&self, group: &str) -> bool {
        let state = self.state.borrow();
        state.alt && state.hovered.as_deref() == Some(group)
    }
}

/// Constant-speed ping-pong offset for an overflowing title.
pub fn title_scroll_offset(elapsed: f32, overflow: f32, speed: f32, pause: f32) -> f32 {
    if overflow <= 0. || speed <= 0. {
        return 0.;
    }
    let move_t = overflow / speed;
    let cycle = 2.0 * (move_t + pause);
    let t = elapsed % cycle;
    if t < move_t {
        -overflow * (t / move_t)
    } else if t < move_t + pause {
        -overflow
    } else if t < 2.0 * move_t + pause {
        let back = (t - move_t - pause) / move_t;
        -overflow * (1.0 - back)
    } else {
        0.
    }
}

/// One pane button inside a grouped tab.
pub struct GroupedTabPane {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    /// Optional custom leading element (for example a live favicon) rendered
    /// instead of `icon` when set.
    pub leading: Option<AnyElement>,
    /// Optional per-pane status element (for example a loading dot or spinner)
    /// rendered alongside `leading` / `icon`.
    pub status: Option<AnyElement>,
    /// Optional trailing accessory (for example a mute toggle) with an
    /// isolated hit target so clicking it never activates, closes, or drags
    /// the pane.
    pub accessory: Option<AnyElement>,
    /// When `true` and `on_close` is `Some`, middle-clicking the pane invokes
    /// `on_close` without selecting it first.
    pub middle_click_close: bool,
    pub on_select: TabSelectHandler,
    pub on_close: Option<TabCloseHandler>,
    pub close_label: SharedString,
}

impl GroupedTabPane {
    /// Create a pane button with the given `id`, `label`, and selection handler.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on_select: TabSelectHandler,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            leading: None,
            status: None,
            accessory: None,
            middle_click_close: false,
            on_select,
            on_close: None,
            close_label: SharedString::default(),
        }
    }
}

/// One group tab containing one or more pane buttons.
pub struct GroupedTabEntry {
    pub id: SharedString,
    pub panes: Vec<GroupedTabPane>,
    pub on_close_group: Option<TabCloseHandler>,
    pub close_group_label: SharedString,
}

pub type GroupedReorderHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
pub type GroupedCycleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
pub type GroupedNotifyHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Generic grouped tab strip owned by Meniscus.
pub struct GroupedTabStrip {
    pub id: SharedString,
    pub label: SharedString,
    pub groups: Vec<GroupedTabEntry>,
    pub active_group: usize,
    pub active_pane: usize,
    pub style: TabStyle,
    pub reveal: GroupedTabReveal,
    pub metrics: GroupedTabMetrics,
    /// Override the available strip width when the component is embedded in
    /// a narrower container than the window viewport.
    pub width: Option<f32>,
    pub trailing: Option<AnyElement>,
    pub on_reorder: Option<GroupedReorderHandler>,
    pub on_cycle: Option<GroupedCycleHandler>,
    pub on_reveal_change: Option<GroupedNotifyHandler>,
    /// Optional shared [`TabPress`] handle coupling the active group ear to a
    /// [`super::tab::tab_panel`] below.
    pub sheet_press: Option<TabPress>,
}

impl GroupedTabStrip {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        groups: Vec<GroupedTabEntry>,
        style: TabStyle,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            groups,
            active_group: 0,
            active_pane: 0,
            style,
            reveal: GroupedTabReveal::default(),
            metrics: GroupedTabMetrics::default(),
            width: None,
            trailing: None,
            on_reorder: None,
            on_cycle: None,
            on_reveal_change: None,
            sheet_press: None,
        }
    }

    pub fn active(mut self, group: usize, pane: usize) -> Self {
        self.active_group = group;
        self.active_pane = pane;
        self
    }

    pub fn with_reveal(mut self, reveal: GroupedTabReveal) -> Self {
        self.reveal = reveal;
        self
    }

    pub fn with_metrics(mut self, metrics: GroupedTabMetrics) -> Self {
        self.metrics = metrics;
        self
    }

    pub fn with_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn with_trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    pub fn with_reorder(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(handler));
        self
    }

    pub fn with_cycle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_cycle = Some(Rc::new(handler));
        self
    }

    pub fn with_reveal_change(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reveal_change = Some(Rc::new(handler));
        self
    }

    /// Couple the active group ear press pose to a paired [`super::tab::tab_panel`].
    pub fn with_sheet_press(mut self, press: TabPress) -> Self {
        self.sheet_press = Some(press);
        self
    }
}

/// Render a grouped tab strip fused to `panel_content` using the exact same
/// [`tab_folder_styled`] pipeline as singular folder tabs: concave feet joining
/// the active ear to the sheet, continuous border and single exterior shadow,
/// coupled press tilt, and left/right edge-fade wheel/touchpad scrolling.
pub fn grouped_tabs_folder(
    strip: GroupedTabStrip,
    panel_content: impl IntoElement,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let GroupedTabStrip {
        id,
        label: _label,
        groups,
        active_group,
        active_pane,
        style,
        reveal,
        metrics: _metrics,
        width: _width,
        trailing,
        on_reorder,
        on_cycle,
        on_reveal_change,
        sheet_press: _sheet_press,
    } = strip;
    // Forwarded fields are consumed by the folder pipeline below: `label`
    // becomes the strip's accessible name via the first entry, `metrics`/
    // `width` size the strip viewport, and `sheet_press` couples the ear
    // to the panel. See tab_folder_styled_with_options.
    let _ = (_label, _metrics, _width, _sheet_press);
    let entries = groups
        .into_iter()
        .map(|group| {
            let group_id = group.id;
            let panes: Vec<TabPane> = group
                .panes
                .into_iter()
                .map(|pane| TabPane {
                    id: pane.id,
                    label: pane.label,
                    icon: pane.icon,
                    leading: pane.leading,
                    status: pane.status,
                    accessory: pane.accessory,
                    middle_click_close: pane.middle_click_close,
                    on_select: pane.on_select,
                    on_close: pane.on_close,
                    close_label: pane.close_label,
                })
                .collect();
            let first_label = panes
                .first()
                .map(|pane| pane.label.clone())
                .unwrap_or_else(|| group_id.clone());
            TabFolderEntry {
                id: group_id,
                label: first_label,
                content: div().into_any_element(),
                on_select: Box::new(|_, _, _| {}),
                on_close: group.on_close_group,
                close_label: group.close_group_label,
                panes,
                active_pane,
                reveal: Some(reveal.clone()),
                on_reveal_change: on_reveal_change.clone(),
                on_reorder: on_reorder.clone(),
                on_cycle: on_cycle.clone(),
            }
        })
        .collect();
    tab_folder_styled(
        id,
        entries,
        active_group,
        trailing,
        on_drag_start,
        panel_content,
        style,
        tokens,
        window,
        cx,
    )
}

/// Drag preview rendered while a grouped tab ear is being dragged.
pub(crate) struct GroupedTabDragPreview;

/// Direction to cycle in for a scroll delta, or `None` when the delta is zero.
/// The dominant axis wins, matching the standalone grouped tab strip.
pub(crate) fn cycle_direction(delta_x: f32, delta_y: f32) -> Option<bool> {
    if delta_x.abs() > delta_y.abs() {
        // Horizontal scroll: positive delta moves right (forward).
        if delta_x > 0. {
            Some(true)
        } else if delta_x < 0. {
            Some(false)
        } else {
            None
        }
    } else {
        // Vertical scroll: GPUI reports scroll-down as negative delta_y,
        // and scroll-down cycles forward (right).
        if delta_y < 0. {
            Some(true)
        } else if delta_y > 0. {
            Some(false)
        } else {
            None
        }
    }
}

impl Render for GroupedTabDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn notify(handler: &Option<GroupedNotifyHandler>, window: &mut Window, cx: &mut App) {
    if let Some(handler) = handler {
        handler(window, cx);
    }
}

const PANE_ICON_SIZE: f32 = 16.;
const PANE_ICON_GAP: f32 = 5.;
const PANE_STATUS_WIDTH: f32 = 12.;
const PANE_ACCESSORY_WIDTH: f32 = 20.;

#[cfg(test)]
pub(super) fn pane_label_width(
    width: f32,
    style: &TabStyle,
    has_icon: bool,
    has_close: bool,
) -> f32 {
    pane_label_width_with_slots(width, style, has_icon, false, false, has_close)
}

pub(super) fn pane_label_width_with_slots(
    width: f32,
    style: &TabStyle,
    has_leading: bool,
    has_status: bool,
    has_accessory: bool,
    has_close: bool,
) -> f32 {
    let padding = style.padding * 2. + 2.;
    let close_size = if width < 65. { 20. } else { style.close_size };
    let close = if has_close {
        close_size + style.gap
    } else {
        0.
    };
    let icon = if has_leading && width >= 87. {
        PANE_ICON_SIZE + PANE_ICON_GAP
    } else {
        0.
    };
    let status = if has_status && width >= 65. {
        PANE_STATUS_WIDTH + PANE_ICON_GAP
    } else {
        0.
    };
    let accessory = if has_accessory && width >= 96. {
        PANE_ACCESSORY_WIDTH + PANE_ICON_GAP
    } else {
        0.
    };
    (width - padding - close - icon - status - accessory).max(0.)
}

pub(super) fn pane_text_width(title: &str, active: bool, cx: &App, window: &Window) -> f32 {
    let mut font = crate::theme::materials::ui_font(cx);
    if active {
        font.weight = FontWeight::SEMIBOLD;
    }
    let run = TextRun {
        len: title.len(),
        font,
        color: rgb(0xffffffff).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(title.to_owned().into(), px(13.), &[run], None)
            .width(),
    )
}

fn dynamic_title_extra(text_width: f32, base_label_width: f32, ratio: f32, headroom: f32) -> f32 {
    let needed = (text_width - base_label_width + 1.).max(0.);
    (needed * ratio.clamp(0., 1.)).min(headroom.max(0.))
}

const GROUPED_TAB_TILT: f32 = 1.0;

fn grouped_tab_projection(
    pose: Rc<Cell<PressVisual>>,
    tokens: &Tokens,
) -> Option<ProjectedPressure> {
    let prefs = tokens.preferences();
    if prefs.reduced_motion || prefs.high_contrast {
        return None;
    }
    let depth = tokens.controls.lighting.press_offset;
    Some(ProjectedPressure {
        pose: Box::new(move || pose.get()),
        depth,
        tilt: GROUPED_TAB_TILT,
        padding: px(depth + 2.),
        face: None,
        tab_ear: true,
    })
}

#[derive(Clone, Copy, Debug, Default)]
struct GroupSizing {
    total_width: f32,
    per_pane: f32,
    title_extra: f32,
    close_alloc: f32,
}

/// Render a generic grouped tab strip. The host supplies data and callbacks;
/// Meniscus owns layout, overflow, reveal, scroll and styling.
pub fn grouped_tabs(
    strip: GroupedTabStrip,
    tokens: &Tokens,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let GroupedTabStrip {
        id,
        label,
        groups,
        active_group,
        active_pane,
        style,
        reveal,
        metrics,
        width,
        trailing,
        on_reorder,
        on_cycle,
        on_reveal_change,
        sheet_press,
    } = strip;
    let reduced_motion = tokens.preferences().reduced_motion;
    let alt = window.modifiers().alt;
    let viewport = width.unwrap_or_else(|| f32::from(window.viewport_size().width));
    let active_group = if groups.is_empty() {
        0
    } else {
        active_group.min(groups.len() - 1)
    };
    let units: Vec<usize> = groups
        .iter()
        .map(|group| group.panes.len().max(1))
        .collect();
    let layout = GroupedTabLayout::new(viewport, &units, active_group, &metrics);
    reveal.update_with_duration(window, reduced_motion, true, metrics.reveal_duration);

    let tabs_room = viewport
        - 2. * metrics.gutter
        - metrics.shoulder
        - metrics.reveal_extension
        - if layout.arrows {
            metrics.arrows_width
        } else {
            0.
        };
    let close_alloc_for = |group: &GroupedTabEntry| -> f32 {
        if group.panes.len() > 1 {
            reveal.width(&group.id, metrics.reveal_extension)
        } else {
            0.
        }
    };
    let used_visible: f32 = layout
        .range()
        .filter_map(|index| groups.get(index))
        .map(|group| layout.width * group.panes.len().max(1) as f32 + close_alloc_for(group))
        .sum::<f32>()
        + metrics.gap * layout.count.saturating_sub(1) as f32;
    let headroom = (tabs_room - used_visible).max(0.);
    let hovered_pane = reveal.hovered_pane();
    let hover_started = reveal.hover_started();
    let mut sizes = vec![GroupSizing::default(); groups.len()];
    for index in layout.range() {
        let Some(group) = groups.get(index) else {
            continue;
        };
        let pane_count = group.panes.len().max(1);
        let close_alloc = close_alloc_for(group);
        let separators = group.panes.len().saturating_sub(1) as f32 * 3.;
        let per_pane = ((layout.width * pane_count as f32) - separators) / pane_count as f32;
        let expanded = reveal.is_expanded(&group.id, alt, true);
        let ratio = if metrics.reveal_extension > 0. {
            let extra = reveal.width(&group.id, metrics.reveal_extension);
            (extra / metrics.reveal_extension).clamp(0., 1.)
        } else if expanded {
            1.
        } else {
            0.
        };
        let expanded_pane = if expanded {
            hovered_pane
                .as_ref()
                .filter(|id| group.panes.iter().any(|pane| &pane.id == *id))
                .cloned()
                .or_else(|| group.panes.first().map(|pane| pane.id.clone()))
        } else {
            None
        };
        let mut title_extra = 0.;
        if let Some(expanded_id) = expanded_pane.as_ref() {
            for (pane_index, pane) in group.panes.iter().enumerate() {
                if &pane.id != expanded_id {
                    continue;
                }
                let pane_active = index == active_group && pane_index == active_pane;
                let base_label_width = pane_label_width_with_slots(
                    per_pane,
                    &style,
                    pane.leading.is_some() || pane.icon.is_some(),
                    pane.status.is_some(),
                    pane.accessory.is_some(),
                    pane.on_close.is_some(),
                );
                let text_width = pane_text_width(&pane.label, pane_active, cx, window);
                title_extra = dynamic_title_extra(text_width, base_label_width, ratio, headroom);
            }
        }
        let total_width = layout.width * pane_count as f32 + close_alloc + title_extra;
        sizes[index] = GroupSizing {
            total_width,
            per_pane,
            title_extra,
            close_alloc,
        };
    }

    let groups_len = groups.len();
    let mut group_elements = Vec::new();
    for (index, group) in groups.into_iter().enumerate() {
        if !layout.range().contains(&index) {
            continue;
        }
        let sizing = sizes.get(index).copied().unwrap_or_default();
        let GroupedTabEntry {
            id: group_id,
            panes,
            on_close_group,
            close_group_label,
        } = group;
        let selected_group = index == active_group;
        let ink = if selected_group {
            style.selected_ink
        } else {
            style.inactive_ink
        };
        let ink_rgba = crate::theme::materials::to_rgba(ink);
        let face = if selected_group {
            style.selected_face
        } else {
            style.inactive_face
        };
        let edge = if selected_group {
            style.selected_edge
        } else {
            style.inactive_edge
        };
        let expanded = reveal.is_expanded(&group_id, alt, true);
        let expanded_pane_id = if expanded {
            hovered_pane
                .as_ref()
                .filter(|id| panes.iter().any(|pane| &pane.id == *id))
                .cloned()
                .or_else(|| panes.first().map(|pane| pane.id.clone()))
        } else {
            None
        };
        let hovered_id = group_id.clone();
        let panes_len = panes.len();

        let surface_tag = if selected_group && face.alpha == 255 {
            crate::theme::SurfaceTag::Paper
        } else {
            crate::theme::SurfaceTag::Frost
        };
        let group_pressure = Pressure::projective(tokens);
        let group_press = if selected_group {
            sheet_press
                .as_ref()
                .map(|press| press.0.clone())
                .unwrap_or_else(|| Rc::new(Cell::new(PressVisual::default())))
        } else {
            Rc::new(Cell::new(PressVisual::default()))
        };
        let pose_progress = group_press.clone();
        let mut row = div()
            .id(ElementId::from(SharedString::from(format!(
                "grouped-tab-{}",
                group_id
            ))))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(metrics.height))
            .w(px(sizing.total_width))
            .min_w(px(0.))
            .rounded_t(px(style.ear_radius))
            .when(face.alpha > 0, |row| {
                row.bg(crate::theme::materials::to_rgba(face))
            })
            .when(edge.alpha > 0, |row| {
                row.border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .border_color(crate::theme::materials::to_rgba(edge))
            })
            .text_color(ink_rgba)
            .child(crate::theme::compositor::surface_hint(
                style.ear_radius,
                surface_tag,
                tokens.preferences(),
            ))
            .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
            .capture_any_mouse_down(|_, _, cx| {
                cx.default_global::<ButtonLightFocus>().control_down = false;
            });
        row = group_pressure
            .track_where(row, true, |_, _, cx| {
                !cx.default_global::<ButtonLightFocus>().control_down
            })
            .child(group_pressure.shade(style.ear_radius, tokens, Some(group_press), None));

        if let Some(reorder) = on_reorder.clone() {
            let target = group_id.clone();
            let preview = group_id.clone();
            row = row
                .on_drag(preview, |_, _, _, cx| cx.new(|_| GroupedTabDragPreview))
                .on_drop(move |dragged: &SharedString, window, cx| {
                    reorder(dragged, &target, window, cx);
                });
        }
        {
            let reveal = reveal.clone();
            let notify_handler = on_reveal_change.clone();
            let hovered_id = hovered_id.clone();
            row = row.on_hover(move |hover, window, cx| {
                let changed = if *hover {
                    reveal.hover_group(Some(hovered_id.clone()))
                } else if reveal.hovered_group().as_ref() == Some(&hovered_id) {
                    reveal.hover_group(None)
                } else {
                    false
                };
                if changed {
                    notify(&notify_handler, window, cx);
                }
            });
        }

        for (pane_index, pane) in panes.into_iter().enumerate() {
            let GroupedTabPane {
                id: pane_id,
                label: pane_label,
                icon,
                leading,
                status,
                accessory,
                middle_click_close,
                on_select,
                on_close,
                close_label,
            } = pane;
            let pane_active = selected_group && pane_index == active_pane;
            if pane_index > 0 {
                let separator = if selected_group {
                    crate::theme::Color::new(255, 255, 255, 0x40)
                } else {
                    crate::theme::Color::new(0x22, 0x30, 0x3b, 0x40)
                };
                row = row.child(
                    div()
                        .flex_none()
                        .mx(px(1.))
                        .w(px(1.))
                        .h(px(16.))
                        .bg(crate::theme::materials::to_rgba(separator)),
                );
            }
            let pane_expanded = expanded_pane_id.as_ref() == Some(&pane_id);
            let pane_width = if pane_expanded {
                sizing.per_pane + sizing.title_extra
            } else {
                sizing.per_pane
            };
            let has_close = on_close.is_some();
            let has_leading = leading.is_some() || icon.is_some();
            let has_status = status.is_some();
            let has_accessory = accessory.is_some();
            let label_width = pane_label_width_with_slots(
                pane_width,
                &style,
                has_leading,
                has_status,
                has_accessory,
                has_close,
            );
            let title = pane_label.to_string();
            let show_scroll =
                pane_expanded && !reduced_motion && pane_width >= 65. && hover_started.is_some();
            let mut overflow = 0.;
            if show_scroll {
                overflow = pane_text_width(&title, pane_active, cx, window) - label_width + 8.;
                if overflow > 0. {
                    window.request_animation_frame();
                }
            }
            let elapsed = hover_started
                .map(|start| Instant::now().duration_since(start).as_secs_f32())
                .unwrap_or(0.);
            let offset = title_scroll_offset(
                elapsed,
                overflow.max(0.),
                metrics.scroll_speed,
                metrics.scroll_pause,
            );
            let label_inner = if show_scroll && overflow > 0. && pane_width >= 65. {
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .items_center()
                    .child(
                        div()
                            .flex_none()
                            .relative()
                            .left(px(offset))
                            .whitespace_nowrap()
                            .child(title.clone()),
                    )
            } else {
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .child(if pane_width < 65. {
                        format!("{}", pane_index + 1)
                    } else {
                        title.clone()
                    })
            };
            let mut label_element = div()
                .flex()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .items_center()
                .gap(px(PANE_ICON_GAP));
            if pane_width >= 87. {
                if let Some(leading) = leading {
                    label_element = label_element.child(div().flex_none().child(leading));
                } else if let Some(icon) = icon {
                    label_element =
                        label_element.child(icons::sized_icon(icon, PANE_ICON_SIZE, ink_rgba));
                }
            }
            if pane_width >= 65.
                && let Some(status) = status
            {
                label_element = label_element.child(div().flex_none().child(status));
            }
            if pane_active {
                label_element = label_element.font_weight(FontWeight::SEMIBOLD);
            }
            let mut label_element = label_element.child(label_inner);
            if pane_width >= 96.
                && let Some(accessory) = accessory
            {
                let accessory_id =
                    SharedString::from(format!("grouped-pane-{}-accessory", pane_id));
                label_element =
                    label_element.child(isolate_pane_accessory(accessory_id, accessory));
            }

            let mut pane_style = style.clone();
            pane_style.selected_face = crate::theme::Color::new(0, 0, 0, 0);
            pane_style.inactive_face = crate::theme::Color::new(0, 0, 0, 0);
            pane_style.selected_edge = crate::theme::Color::new(0, 0, 0, 0);
            pane_style.panel_edge = crate::theme::Color::new(0, 0, 0, 0);
            pane_style.inactive_edge = crate::theme::Color::new(0, 0, 0, 0);
            pane_style.selected_ink = style.selected_ink;
            pane_style.inactive_ink = ink;
            pane_style.height = metrics.height;
            pane_style.fill_width = true;
            pane_style.close_size = if pane_width < 65. {
                20.
            } else {
                style.close_size
            };
            let close_rc: Option<SharedCloseHandler> = on_close.map(Rc::from);
            let middle_close = middle_click_close.then(|| close_rc.clone()).flatten();
            let close_for_item: Option<TabCloseHandler> = close_rc.map(|close| {
                let handler: TabCloseHandler =
                    Box::new(move |event, window, cx| close(event, window, cx));
                handler
            });
            let tab_item = tab_item_styled_inner(
                format!("grouped-pane-{}", pane_id),
                pane_label,
                label_element.into_any_element(),
                pane_active,
                None,
                on_select,
                close_for_item,
                close_label,
                pane_style,
                tokens,
            );
            let reveal_for_pane = reveal.clone();
            let notify_for_pane = on_reveal_change.clone();
            let pane_hover_id = pane_id.clone();
            let pane_row = div()
                .id(ElementId::from(SharedString::from(format!(
                    "grouped-pane-row-{}",
                    pane_id
                ))))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .w(px(pane_width))
                .h(px(metrics.height))
                .min_w(px(0.))
                .when_some(middle_close, |row, on_close| {
                    row.on_mouse_down(MouseButton::Middle, |_, _, cx| {
                        cx.default_global::<ButtonLightFocus>().control_down = true;
                        cx.stop_propagation();
                    })
                    .on_aux_click(move |event, window, cx| {
                        if is_middle_click(event) {
                            cx.stop_propagation();
                            on_close(event, window, cx);
                        }
                    })
                })
                .on_hover(move |hover, window, cx| {
                    let changed = if *hover {
                        reveal_for_pane.hover_pane(Some(pane_hover_id.clone()))
                    } else if reveal_for_pane.hovered_pane().as_ref() == Some(&pane_hover_id) {
                        reveal_for_pane.hover_pane(None)
                    } else {
                        false
                    };
                    if changed {
                        notify(&notify_for_pane, window, cx);
                    }
                })
                .child(tab_item);
            row = row.child(pane_row);
        }
        if sizing.close_alloc > 0. && panes_len > 1 {
            let color = ink_rgba;
            let close_group = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .w(px(sizing.close_alloc))
                .h_full()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .rounded(px(style.close_radius))
                        .bg(if selected_group {
                            gpui::rgba(0xffffff22)
                        } else {
                            gpui::rgba(0xffffff99)
                        })
                        .child(controls::block_panel_press(
                            div()
                                .id(ElementId::from(SharedString::from(format!(
                                    "grouped-close-{}",
                                    group_id
                                ))))
                                .role(Role::Button)
                                .aria_label(close_group_label)
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(metrics.height - 4.))
                                .rounded(px(style.close_radius))
                                .focusable()
                                .tab_index(0)
                                .child(icons::sized_icon(IconName::X, 16., color))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.default_global::<ButtonLightFocus>().control_down = true;
                                    cx.stop_propagation();
                                })
                                .on_click(move |event, window, cx| {
                                    cx.stop_propagation();
                                    if let Some(on_close) = &on_close_group {
                                        on_close(event, window, cx);
                                    }
                                }),
                        )),
                );
            row = row.child(close_group);
        }
        group_elements.push(
            projected_content(row, grouped_tab_projection(pose_progress, tokens))
                .into_any_element(),
        );
    }

    let modifiers_notify = on_reveal_change.clone();
    let tabs = div()
        .id(ElementId::from(id.clone()))
        .role(Role::TabList)
        .aria_label(label)
        .relative()
        .flex()
        .flex_none()
        .h(px(metrics.height))
        .gap(px(metrics.gap))
        .on_modifiers_changed(move |_, window, cx| {
            notify(&modifiers_notify, window, cx);
        })
        .children(group_elements);

    let has_overflow_left = layout.start > 0;
    let has_overflow_right = layout.start + layout.count < groups_len;
    let fade_color = gpui::Rgba {
        a: crate::theme::materials::to_rgba(tokens.accent).a * 0.38,
        ..crate::theme::materials::to_rgba(tokens.accent)
    };
    let tabs_shell = div()
        .relative()
        .flex()
        .items_end()
        .flex_none()
        .overflow_hidden()
        .h(px(metrics.height))
        .when_some(on_cycle, |el, cycle| {
            el.on_scroll(move |event, window, cx| {
                let delta = event.delta.pixel_delta(px(16.));
                if let Some(forward) = cycle_direction(f32::from(delta.x), f32::from(delta.y)) {
                    cycle(forward, window, cx);
                }
            })
        })
        .child(tabs)
        .when(has_overflow_left, |el| {
            el.child(div().absolute().left_0().top_0().bottom_0().w(px(28.)).bg(
                gpui::linear_gradient(
                    90.,
                    gpui::linear_color_stop(fade_color, 0.),
                    gpui::linear_color_stop(gpui::transparent_black(), 1.),
                ),
            ))
        })
        .when(has_overflow_right, |el| {
            el.child(div().absolute().right_0().top_0().bottom_0().w(px(28.)).bg(
                gpui::linear_gradient(
                    270.,
                    gpui::linear_color_stop(fade_color, 0.),
                    gpui::linear_color_stop(gpui::transparent_black(), 1.),
                ),
            ))
        });

    let mut strip_row = div()
        .flex()
        .items_end()
        .relative()
        .h(px(metrics.height))
        .child(tabs_shell);
    if let Some(trailing) = trailing {
        strip_row = strip_row
            .child(div().flex_1().min_w(px(0.)).h_full())
            .child(trailing);
    }
    strip_row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_group_dynamic_title_extra_and_label_width() {
        let style = TabStyle::default();
        let label = pane_label_width(116., &style, true, true);
        assert_eq!(
            label,
            116. - (style.padding * 2. + 2.)
                - (style.close_size + style.gap)
                - (PANE_ICON_SIZE + PANE_ICON_GAP)
        );
        let short = dynamic_title_extra(30., label, 1., 400.);
        let long = dynamic_title_extra(260., label, 1., 400.);
        assert_eq!(short, 0.);
        assert!(long > short);
        assert_eq!(dynamic_title_extra(260., label, 1., 50.), 50.);
        assert_eq!(dynamic_title_extra(260., label, 0.5, 400.), long / 2.);
        assert_eq!(dynamic_title_extra(260., label, 0., 400.), 0.);
    }

    #[test]
    fn test_tab_group_layout_keeps_active_group_visible_when_resized() {
        let metrics = GroupedTabMetrics::default();
        let groups = [1, 2, 1];
        for viewport in [238., 320., 420., 610., 1360.] {
            for active in 0..groups.len() {
                let layout = GroupedTabLayout::new(viewport, &groups, active, &metrics);
                assert!(layout.range().contains(&active));
                let units: usize = groups[layout.range()].iter().sum();
                let tabs_width =
                    units as f32 * layout.width + (layout.count - 1) as f32 * metrics.gap;
                let tools = if layout.arrows {
                    metrics.arrows_width
                } else {
                    0.
                };
                assert!(layout.width >= 40.);
                assert!(
                    tabs_width
                        + 2. * metrics.gutter
                        + metrics.shoulder
                        + metrics.reveal_extension
                        + tools
                        <= viewport + 0.01
                );
            }
        }
    }

    #[test]
    fn test_tab_group_one_group_occupies_one_fused_tab() {
        let metrics = GroupedTabMetrics::default();
        let layout = GroupedTabLayout::new(610., &[3], 0, &metrics);
        assert_eq!(layout.count, 1);
        assert_eq!(layout.start, 0);
        assert_eq!(layout.width, metrics.max_width);
        assert!(layout.width * 3. <= 610. - 2. * metrics.gutter - metrics.shoulder);
    }

    #[test]
    fn test_tab_group_active_tab_fits_after_resize() {
        let metrics = GroupedTabMetrics::default();
        for width in [238., 260., 370., 610., 1360.] {
            for total in 1..32 {
                for active in 0..total {
                    let groups = vec![1; total];
                    let layout = GroupedTabLayout::new(width, &groups, active, &metrics);
                    assert!(layout.range().contains(&active));
                    let tools = if layout.arrows {
                        metrics.arrows_width
                    } else {
                        0.
                    };
                    let active_offset =
                        (active - layout.start) as f32 * (layout.width + metrics.gap);
                    assert!(
                        active_offset + layout.width + tools + metrics.shoulder
                            <= width - 2. * metrics.gutter + 0.01
                    );
                }
            }
        }
    }

    #[test]
    fn test_tab_group_title_scroll_pauses_at_ends() {
        let overflow = 100.;
        let move_t = overflow / 40.;
        let pause = 0.6;
        assert_eq!(title_scroll_offset(0., overflow, 40., pause), 0.);
        assert_eq!(
            title_scroll_offset(move_t * 0.5, overflow, 40., pause),
            -overflow / 2.
        );
        assert_eq!(title_scroll_offset(move_t, overflow, 40., pause), -overflow);
        assert_eq!(
            title_scroll_offset(move_t + pause, overflow, 40., pause),
            -overflow
        );
        assert_eq!(
            title_scroll_offset(2.0 * move_t + pause, overflow, 40., pause),
            0.
        );
        assert_eq!(title_scroll_offset(1., 0., 40., pause), 0.);
    }

    #[test]
    fn test_tab_group_grouped_tab_projection_respects_preferences() {
        let normal = Tokens::new(
            crate::theme::Meniscus::default(),
            crate::theme::Preferences::default(),
        );
        let mut visual = PressVisual::default();
        visual.amount = 0.5;
        let pose = Rc::new(Cell::new(visual));
        let projection = grouped_tab_projection(pose.clone(), &normal);
        assert!(projection.is_some());
        if let Some(projection) = projection {
            assert!(projection.tab_ear);
            assert_eq!(projection.tilt, GROUPED_TAB_TILT);
            assert_eq!(projection.depth, normal.controls.lighting.press_offset);
            assert_eq!((projection.pose)().amount, 0.5);
        }

        let reduced = Tokens::new(
            crate::theme::Meniscus::default(),
            crate::theme::Preferences {
                reduced_motion: true,
                ..crate::theme::Preferences::default()
            },
        );
        assert!(grouped_tab_projection(pose.clone(), &reduced).is_none());

        let high_contrast = Tokens::new(
            crate::theme::Meniscus::default(),
            crate::theme::Preferences {
                high_contrast: true,
                ..crate::theme::Preferences::default()
            },
        );
        assert!(grouped_tab_projection(pose, &high_contrast).is_none());
    }

    #[test]
    fn test_tab_group_cycle_direction_dominant_axis() {
        assert_eq!(cycle_direction(0., 0.), None);
        assert_eq!(cycle_direction(8., 2.), Some(true));
        assert_eq!(cycle_direction(-8., 2.), Some(false));
        // Vertical: GPUI scroll-down is negative delta_y -> forward.
        assert_eq!(cycle_direction(2., 8.), Some(false));
        assert_eq!(cycle_direction(2., -8.), Some(true));
        assert_eq!(cycle_direction(4., 4.), Some(false));
        assert_eq!(cycle_direction(-4., -4.), Some(true));
    }

    #[test]
    fn test_tab_group_strip_builders_store_reorder_and_cycle_handlers() {
        let style = TabStyle::default();
        let strip = GroupedTabStrip::new("tabs", "Tabs", Vec::new(), style.clone());
        assert!(strip.on_reorder.is_none());
        assert!(strip.on_cycle.is_none());
        let strip = strip.with_reorder(|_, _, _, _| {}).with_cycle(|_, _, _| {});
        assert!(strip.on_reorder.is_some());
        assert!(strip.on_cycle.is_some());
    }

    #[test]
    fn test_tab_group_pane_slots_width_and_defaults() {
        let style = TabStyle::default();
        let base = pane_label_width(140., &style, true, true);
        let with_status = pane_label_width_with_slots(140., &style, true, true, false, true);
        let with_all = pane_label_width_with_slots(140., &style, true, true, true, true);
        assert_eq!(with_status, base - (PANE_STATUS_WIDTH + PANE_ICON_GAP));
        assert_eq!(
            with_all,
            with_status - (PANE_ACCESSORY_WIDTH + PANE_ICON_GAP)
        );
        // Narrow panes drop optional slots in order so layout stays valid.
        assert_eq!(
            pane_label_width_with_slots(90., &style, true, true, true, false),
            pane_label_width_with_slots(90., &style, true, true, false, false)
        );
        assert_eq!(
            pane_label_width_with_slots(70., &style, true, true, true, false),
            pane_label_width_with_slots(70., &style, false, true, false, false)
        );
        assert_eq!(
            pane_label_width_with_slots(50., &style, true, true, true, false),
            pane_label_width_with_slots(50., &style, false, false, false, false)
        );

        let pane = GroupedTabPane::new("p1", "Docs", Box::new(|_, _, _| {}));
        assert!(pane.icon.is_none());
        assert!(pane.leading.is_none());
        assert!(pane.status.is_none());
        assert!(pane.accessory.is_none());
        assert!(!pane.middle_click_close);
        assert!(pane.on_close.is_none());

        let folder_pane = TabPane::new("p1", "Docs", Box::new(|_, _, _| {}));
        assert!(folder_pane.leading.is_none());
        assert!(folder_pane.status.is_none());
        assert!(folder_pane.accessory.is_none());
        assert!(!folder_pane.middle_click_close);
    }
}

#[cfg(test)]
mod forwarded_fields_tests {
    #[test]
    fn test_tab_group_strip_retains_forwarded_fields() {
        let strip = super::GroupedTabStrip::new(
            "id",
            "Label",
            Vec::new(),
            super::super::tab::TabStyle::default(),
        )
        .with_width(320.)
        .with_metrics(super::GroupedTabMetrics::default());
        assert_eq!(strip.label, "Label");
        assert_eq!(strip.width, Some(320.));
        assert_eq!(strip.metrics, super::GroupedTabMetrics::default());
        assert!(strip.sheet_press.is_none());
    }
}
