//! Shared tab item and coupled content-panel press component.
//!
//! Pressing a tab item recedes and tilts the tab and its paired [`tab_panel`]
//! together using the same [`TabPress`] handle and `(depth, tilt)` plane, so
//! the tab ear and content panel move visually as one folder sheet. An optional
//! close button inside the tab is hit-test isolated so clicking or pressing it
//! never selects or depresses the tab or its panel.
use super::controls::{
    ButtonLightFocus, FOCUS_MARK, PressVisual, Pressure, ProjectedPressure, block_panel_press,
    focus_ring, project_panel_padding, projected_content, shadow_layer,
};
use super::materials::to_rgba;
use super::{Color, Preferences, SurfaceTag, Tokens};
use gpui::{
    AlignItems, AnyElement, App, BorderStyle, Bounds, BoxShadow, ClickEvent, Corners, Display, Div,
    Element, ElementId, FlexDirection, FontWeight, GlobalElementId, InspectorElementId, LayoutId,
    MouseButton, PathBuilder, Pixels, Rgba, Role, SharedString, Stateful, Style, Window, canvas,
    div, point, prelude::*, px, relative, rgba, size,
};
use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

/// Visual ownership for Meniscus folder tabs and grouped tabs.
///
/// `TabStyle` carries every surface decision so an application can style a
/// dark terminal notebook or an editor surface without cloning `Tokens` or
/// hiding the paper face. Start from [`TabStyle::from_tokens`] and override
/// the fields you need.
#[derive(Clone, Debug)]
pub struct TabStyle {
    /// Face of the selected tab ear and folder sheet.
    pub selected_face: Color,

    /// Ink on the selected tab ear.
    pub selected_ink: Color,

    /// Face of an inactive tab ear. Transparent keeps the ear optically clear.
    pub inactive_face: Color,

    /// Ink on an inactive tab ear.
    pub inactive_ink: Color,

    /// Edge line of the selected ear and sheet.
    pub selected_edge: Color,

    /// Edge line of the content panel.
    pub panel_edge: Color,

    /// Optional edge line for inactive ears.
    pub inactive_edge: Color,

    /// Drop shadow cast by the sheet; `None` removes it.
    pub shadow: Option<super::meniscus::Shadow>,

    /// Top corner radius of a tab ear.
    pub ear_radius: f32,

    /// Outer corner radius of the folder panel.
    pub panel_radius: f32,

    /// Concave fillet radius where the active ear joins the panel.
    pub foot_radius: f32,

    /// Horizontal padding inside a tab.
    pub padding: f32,

    /// Gap between a tab's icon, label and close control.
    pub gap: f32,

    /// Least height of a tab ear.
    pub height: f32,

    /// Fixed width of one pane button inside a grouped folder tab.
    pub pane_width: f32,

    /// Square size of the close control.
    pub close_size: f32,

    /// Corner radius of the close control.
    pub close_radius: f32,

    /// Hover fill of the close control.
    pub close_hover: Color,

    /// Visible glyph or content of the close control.
    pub close_glyph: SharedString,

    /// Fill the available width when placed in a sized parent.
    pub fill_width: bool,
}

impl Default for TabStyle {
    fn default() -> Self {
        let meniscus = super::Meniscus::default();
        let paper = meniscus.paper;
        Self {
            selected_face: meniscus.colors.paper,
            selected_ink: meniscus.colors.accent_ink,
            inactive_face: Color::new(0, 0, 0, 0),
            inactive_ink: meniscus.colors.ink,
            selected_edge: paper.edge,
            panel_edge: paper.edge,
            inactive_edge: Color::new(0, 0, 0, 0),
            shadow: Some(paper.shadow),
            ear_radius: meniscus.radii.button,
            panel_radius: meniscus.radii.container,
            foot_radius: 6.,
            padding: 12.,
            gap: 8.,
            height: meniscus.controls.target,
            pane_width: 112.,
            close_size: meniscus.controls.target.min(24.),
            close_radius: meniscus.radii.chip,
            close_hover: Color::new(0x2e, 0x34, 0x36, 0x1f),
            close_glyph: "×".into(),
            fill_width: false,
        }
    }
}

impl TabStyle {
    /// Resolve the default tab style from a token snapshot.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        let meniscus = tokens.meniscus();
        let high_contrast = tokens.preferences().high_contrast;
        let edge = if high_contrast {
            tokens.fallbacks.edge
        } else {
            tokens.paper.border.unwrap_or(meniscus.paper.edge)
        };
        Self {
            selected_face: tokens.paper.background,
            selected_ink: tokens.accent_ink,
            inactive_face: Color::new(0, 0, 0, 0),
            inactive_ink: tokens.colors.ink,
            selected_edge: edge,
            panel_edge: edge,
            inactive_edge: Color::new(0, 0, 0, 0),
            shadow: (!high_contrast).then_some(meniscus.paper.shadow),
            ear_radius: tokens.radii.button,
            panel_radius: tokens.radii.container,
            foot_radius: 6.,
            padding: 12.,
            gap: 8.,
            height: tokens.controls.target,
            pane_width: 112.,
            close_size: tokens.controls.target.min(24.),
            close_radius: tokens.radii.button,
            close_hover: Color::new(0x2e, 0x34, 0x36, 0x1f),
            close_glyph: "×".into(),
            fill_width: false,
        }
    }

    pub fn with_fill_width(mut self, fill_width: bool) -> Self {
        self.fill_width = fill_width;
        self
    }

    pub fn with_selected_face(mut self, face: Color) -> Self {
        self.selected_face = face;
        self
    }

    pub fn with_selected_ink(mut self, ink: Color) -> Self {
        self.selected_ink = ink;
        self
    }

    pub fn with_inactive_face(mut self, face: Color) -> Self {
        self.inactive_face = face;
        self
    }

    pub fn with_inactive_ink(mut self, ink: Color) -> Self {
        self.inactive_ink = ink;
        self
    }

    pub fn with_selected_edge(mut self, edge: Color) -> Self {
        self.selected_edge = edge;
        self
    }

    pub fn with_panel_edge(mut self, edge: Color) -> Self {
        self.panel_edge = edge;
        self
    }

    pub fn with_inactive_edge(mut self, edge: Color) -> Self {
        self.inactive_edge = edge;
        self
    }

    pub fn with_shadow(mut self, shadow: Option<super::meniscus::Shadow>) -> Self {
        self.shadow = shadow;
        self
    }

    pub fn with_radii(mut self, ear: f32, panel: f32, foot: f32) -> Self {
        self.ear_radius = ear;
        self.panel_radius = panel;
        self.foot_radius = foot;
        self
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn with_height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn with_close(
        mut self,
        glyph: impl Into<SharedString>,
        size: f32,
        radius: f32,
        hover: Color,
    ) -> Self {
        self.close_glyph = glyph.into();
        self.close_size = size;
        self.close_radius = radius;
        self.close_hover = hover;
        self
    }
}

/// Shared live press state linking a [`tab_item`] to its paired [`tab_panel`].
#[derive(Clone, Default)]
pub struct TabPress(pub(super) Rc<Cell<PressVisual>>);

impl TabPress {
    /// Returns the latest live press visual recorded by the linked tab.
    pub fn visual(&self) -> PressVisual {
        self.0.get()
    }
}

/// Callback invoked when a tab's optional close button is activated.
pub type TabCloseHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Callback invoked when a tab ear is activated.
pub type TabSelectHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One pane button inside a grouped folder tab.
pub struct TabPane {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<crate::icons::IconName>,
    pub on_select: TabSelectHandler,
    pub on_close: Option<TabCloseHandler>,
    pub close_label: SharedString,
}

/// One tab entry passed to [`tab_folder`].
///
/// An entry with a non-empty `panes` list renders one grouped tab ear with a
/// clickable button per pane. Single tabs leave `panes` empty and use
/// `label`, `content`, `on_select` and `on_close`.
pub struct TabFolderEntry {
    pub id: SharedString,
    pub label: SharedString,
    pub content: AnyElement,
    pub on_select: TabSelectHandler,
    pub on_close: Option<TabCloseHandler>,
    pub close_label: SharedString,
    pub panes: Vec<TabPane>,
    pub active_pane: usize,
    pub reveal: Option<GroupedTabReveal>,
    pub on_reveal_change: Option<GroupedNotifyHandler>,
}

/// Resolve the coupled `(depth, tilt)` press plane shared by a tab and its panel.
pub fn panel_press_params(tokens: &Tokens) -> (f32, f32) {
    let depth = tokens.controls.lighting.panel_press_offset;
    (depth, 0.75)
}

/// Map a live tab press visual to the coupled panel visual.
///
/// Returns `None` while idle so panels do not project or repaint at rest.
pub fn coupled_visual(visual: PressVisual) -> Option<PressVisual> {
    (visual.amount > 0.).then_some(visual)
}

/// Standalone tab item with a caller-owned [`TabStyle`] and coupled press
/// state through `press`.
///
/// Tabs use their own surface style, not pebble-button fill. Unselected tabs
/// stay optically clear unless `TabStyle::inactive_face` is visible, and tint
/// their label, icon and close glyph to `selected_ink` on hover. Selected tabs
/// use `selected_face` and `selected_ink`. When `on_close` is provided, the
/// inner close button blocks the tab press and stops click propagation so
/// closing never selects or depresses the tab or its paired panel.
///
/// Legacy standalone tab item. Prefer [`tab_folder_styled`] or
/// [`tab_item_styled`] with a [`TabStyle`].
#[deprecated(note = "use tab_folder_styled or tab_item_styled with a TabStyle")]
#[expect(
    clippy::too_many_arguments,
    reason = "Matches the existing public tab_item API across meniscus consumers"
)]
pub fn tab_item(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: bool,
    press: TabPress,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: Option<TabCloseHandler>,
    close_label: impl Into<SharedString>,
    tokens: &Tokens,
) -> impl IntoElement {
    let style = TabStyle::from_tokens(tokens);
    tab_item_styled(
        id,
        label,
        content,
        selected,
        press,
        on_select,
        on_close,
        close_label,
        style,
        tokens,
    )
}

/// Standalone tab item with a caller-owned [`TabStyle`].
#[expect(
    clippy::too_many_arguments,
    reason = "tab id, label, content, state, press, callbacks and style are explicit UI inputs"
)]
pub fn tab_item_styled(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: bool,
    press: TabPress,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: Option<TabCloseHandler>,
    close_label: impl Into<SharedString>,
    style: TabStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    let tab_id: SharedString = id.into();
    let close_id = SharedString::from(format!("{tab_id}-close"));
    let close_label: SharedString = close_label.into();
    let radius = style.ear_radius;
    let pressure = Pressure::projective(tokens);
    let padding = px(tokens.controls.lighting.press_offset + 2.);
    let close_size = style.close_size;
    let close_hover_bg = to_rgba(style.close_hover);
    let close_glyph = style.close_glyph.clone();
    let close_radius = style.close_radius;
    let selected_ink = to_rgba(style.selected_ink);
    let inactive_ink = to_rgba(style.inactive_ink);
    let inactive_face = to_rgba(style.inactive_face);
    let inactive_edge = to_rgba(style.inactive_edge);
    let padding_x = px(style.padding);
    let tab_gap = px(style.gap);
    let min_height = px(style.height);
    let tab_progress = press.0.clone();
    let (_, tilt) = panel_press_params(tokens);
    let prefs = tokens.preferences();

    let surface_tag = if selected && style.selected_face.alpha == 255 {
        SurfaceTag::Paper
    } else {
        SurfaceTag::Frost
    };
    let selected_bg = to_rgba(style.selected_face);
    let hover_bg = Rgba {
        a: selected_ink.a * 0.14,
        ..selected_ink
    };
    let mut tab = div()
        .id(ElementId::from(tab_id))
        .role(Role::Tab)
        .aria_label(label)
        .aria_toggled(if selected {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .relative()
        .flex()
        .items_center()
        .min_w_0()
        .gap(tab_gap)
        .rounded_t(px(radius))
        .min_h(min_height)
        .px(padding_x)
        .when(style.fill_width, |tab| tab.w_full())
        .when(selected, |tab| {
            tab.bg(selected_bg)
                .text_color(selected_ink)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!selected, |tab| {
            tab.text_color(inactive_ink)
                .when(style.inactive_face.alpha > 0, |tab| {
                    tab.bg(inactive_face)
                        .border_t_1()
                        .border_l_1()
                        .border_r_1()
                        .border_color(inactive_edge)
                })
        })
        .focusable()
        .tab_index(0)
        .when(!selected, |tab| {
            tab.hover(move |style| style.bg(hover_bg).text_color(selected_ink))
        })
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        })
        .on_click(on_select);

    tab = pressure
        .track_where(tab, false, |_, _, cx| {
            !cx.default_global::<ButtonLightFocus>().control_down
        })
        .child(pressure.shade(radius, tokens, Some(press.0), None))
        .child(super::compositor::surface_hint(radius, surface_tag, prefs))
        .child(content);

    if let Some(on_close) = on_close {
        let close = block_panel_press(
            div()
                .id(ElementId::from(close_id))
                .role(Role::Button)
                .aria_label(close_label)
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(close_size))
                .min_h(px(close_size))
                .rounded(px(close_radius))
                .text_bg(gpui::transparent_black())
                .hover(move |style| style.bg(close_hover_bg))
                .focusable()
                .tab_index(0)
                .child(close_glyph)
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = true;
                    cx.stop_propagation();
                })
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_close(event, window, cx);
                }),
        );
        let close = focus_ring(close, radius, tokens);
        tab = tab.child(close);
    }

    let tab = tab_focus_ring(tab, radius, tokens);
    projected_content(
        tab,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || tab_progress.get()),
            depth: tokens.controls.lighting.press_offset,
            tilt,
            padding,
            face: None,
            tab_ear: true,
        }),
    )
}

/// Wraps a tab's content panel with a shallow coupled `ProjectedPressure`
/// driven by the linked tab's [`TabPress`] handle.
///
/// Projective warping is skipped when `reduced_motion` or `high_contrast` is
/// enabled, while layout and hit targets remain unchanged.
#[deprecated(note = "prefer tab_folder_styled for unified folder sheets")]
pub fn tab_panel(content: impl IntoElement, press: &TabPress, tokens: &Tokens) -> impl IntoElement {
    let (depth, tilt) = panel_press_params(tokens);
    let progress = press.0.clone();
    let prefs = tokens.preferences();
    projected_content(
        content,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || progress.get()),
            depth,
            tilt,
            padding: project_panel_padding(tokens),
            face: None,
            tab_ear: false,
        }),
    )
}

/// Build a unified folder tab sheet where the active tab ear and its content
/// panel form one continuous polygon, border, shadow, and projective press layer.
///
/// Pressing the active tab ear (outside its close button) or empty space in the
/// panel body tilts and recedes the entire folder sheet around one shared pivot
/// with zero seam splitting. Keyboard focus on the active tab draws one ring
/// around the same ear-plus-panel contour. Inactive tabs keep the paper tab
/// style, stay optically clear by default, and tint their ink on hover.
pub fn tab_folder(
    id: impl Into<SharedString>,
    entries: Vec<TabFolderEntry>,
    active: usize,
    trailing: Option<AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    panel_content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let style = TabStyle::from_tokens(tokens);
    tab_folder_styled(
        id,
        entries,
        active,
        trailing,
        on_drag_start,
        panel_content,
        style,
        tokens,
    )
}

/// Build a unified folder tab sheet with a caller-owned [`TabStyle`].
#[expect(
    clippy::too_many_arguments,
    reason = "Tab folder layout, callbacks, style and tokens are explicit UI inputs"
)]
pub fn tab_folder_styled(
    id: impl Into<SharedString>,
    entries: Vec<TabFolderEntry>,
    active: usize,
    trailing: Option<AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    panel_content: impl IntoElement,
    style: TabStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    let folder_id: SharedString = id.into();
    let prefs = tokens.preferences();
    let ear_radius = style.ear_radius;
    let panel_radius = style.panel_radius;
    let foot_radius = style.foot_radius;
    let paper_bg = to_rgba(style.selected_face);
    let paper_edge = to_rgba(style.panel_edge);
    let close_size = style.close_size;
    let close_hover_bg = to_rgba(style.close_hover);
    let close_glyph = style.close_glyph.clone();
    let close_radius = style.close_radius;
    let selected_ink = to_rgba(style.selected_ink);
    let hover_bg = Rgba {
        a: selected_ink.a * 0.14,
        ..selected_ink
    };
    let group_hover_bg = Rgba {
        a: selected_ink.a * 0.06,
        ..selected_ink
    };
    let inactive_ink = to_rgba(style.inactive_ink);
    let inactive_face = to_rgba(style.inactive_face);
    let inactive_edge = to_rgba(style.inactive_edge);
    let selected_edge = to_rgba(style.selected_edge);
    let padding_x = px(style.padding);
    let tab_gap = px(style.gap);
    let tab_height = px(style.height);
    let shared_pressure = Pressure::projective(tokens);
    let shared_press = Rc::new(Cell::new(PressVisual::default()));
    let press_ear = Rc::new(Cell::new(false));
    let sheet_focus = Rc::new(Cell::new(false));
    let active_index = if entries.is_empty() {
        0
    } else {
        active.min(entries.len() - 1)
    };

    let build_close = |on_close: TabCloseHandler, close_id: SharedString, label: SharedString| {
        let close = block_panel_press(
            div()
                .id(ElementId::from(close_id))
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(close_size))
                .min_h(px(close_size))
                .rounded(px(close_radius))
                .text_bg(gpui::transparent_black())
                .hover(move |style| style.bg(close_hover_bg))
                .focusable()
                .tab_index(0)
                .child(close_glyph.clone())
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = true;
                    cx.stop_propagation();
                })
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_close(event, window, cx);
                }),
        );
        focus_ring(close, ear_radius, tokens)
    };

    let mut strip_tabs = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let selected = index == active_index;
        let TabFolderEntry {
            id: entry_id,
            label: entry_label,
            content: entry_content,
            on_select: entry_on_select,
            on_close: entry_on_close,
            close_label: entry_close_label,
            panes,
            active_pane,
            reveal,
            on_reveal_change,
        } = entry;
        if panes.is_empty() {
            let close_id = SharedString::from(format!("{entry_id}-close"));
            let mut tab = div()
                .id(ElementId::from(entry_id))
                .role(Role::Tab)
                .aria_label(entry_label)
                .aria_toggled(if selected {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .relative()
                .flex()
                .items_center()
                .min_w_0()
                .gap(tab_gap)
                .rounded_t(px(ear_radius))
                .min_h(tab_height)
                .px(padding_x)
                .focusable()
                .tab_index(0)
                .when(selected, |tab| {
                    tab.text_color(selected_ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(move |style| style.bg(hover_bg))
                })
                .when(!selected, |tab| {
                    tab.text_color(inactive_ink)
                        .when(style.inactive_face.alpha > 0, |tab| {
                            tab.bg(inactive_face)
                                .border_t_1()
                                .border_l_1()
                                .border_r_1()
                                .border_color(inactive_edge)
                        })
                        .hover(move |style| style.bg(hover_bg).text_color(selected_ink))
                })
                .capture_any_mouse_down(|_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = false;
                })
                .on_click(entry_on_select);
            if selected {
                tab = attach_focus(tab, sheet_focus.clone());
                let press_in_ear = press_ear.clone();
                tab = shared_pressure
                    .track_where(tab, false, move |_, _, cx| {
                        let accepts = !cx.default_global::<ButtonLightFocus>().control_down;
                        if accepts {
                            press_in_ear.set(true);
                        }
                        accepts
                    })
                    .child(entry_content);
                if let Some(on_close) = entry_on_close {
                    tab = tab.child(build_close(on_close, close_id, entry_close_label));
                }
                strip_tabs.push(tab.into_any_element());
            } else {
                let local_pressure = Pressure::projective(tokens);
                let local_press = Rc::new(Cell::new(PressVisual::default()));
                let pose_progress = local_press.clone();
                tab = local_pressure
                    .track_where(tab, false, |_, _, cx| {
                        !cx.default_global::<ButtonLightFocus>().control_down
                    })
                    .child(local_pressure.shade(ear_radius, tokens, Some(local_press), None))
                    .child(entry_content);
                if let Some(on_close) = entry_on_close {
                    tab = tab.child(build_close(on_close, close_id, entry_close_label));
                }
                let (_, tilt) = panel_press_params(tokens);
                let padding = px(tokens.controls.lighting.press_offset + 2.);
                let wrapped = projected_content(
                    tab_focus_ring(tab, ear_radius, tokens),
                    (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
                        pose: Box::new(move || pose_progress.get()),
                        depth: tokens.controls.lighting.press_offset,
                        tilt,
                        padding,
                        face: None,
                        tab_ear: true,
                    }),
                );
                strip_tabs.push(wrapped.into_any_element());
            }
            continue;
        }

        let active_pane = active_pane.min(panes.len().saturating_sub(1));
        let pane_count = panes.len();
        let group_focus = Rc::new(Cell::new(false));
        let close_reveal = reveal.as_ref().and_then(|reveal| {
            entry_on_close
                .is_some()
                .then(|| reveal.width(&entry_id, style.close_size + style.gap))
        });
        let mut group = div()
            .id(ElementId::from(entry_id.clone()))
            .role(Role::TabList)
            .aria_label(entry_label)
            .relative()
            .flex()
            .items_center()
            .min_h(tab_height)
            .rounded_t(px(ear_radius))
            .flex_none()
            .overflow_hidden()
            .capture_any_mouse_down(|_, _, cx| {
                cx.default_global::<ButtonLightFocus>().control_down = false;
            });
        if let Some(reveal) = reveal.clone() {
            let notify = on_reveal_change.clone();
            let hovered_id = entry_id.clone();
            group = group
                .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                .on_hover(move |hover, window, cx| {
                    let changed = if *hover {
                        reveal.hover_group(Some(hovered_id.clone()))
                    } else if reveal.hovered_group().as_ref() == Some(&hovered_id) {
                        reveal.hover_group(None)
                    } else {
                        false
                    };
                    if changed && let Some(notify) = &notify {
                        notify(window, cx);
                    }
                });
        }
        group = group.hover(move |style| style.bg(group_hover_bg));
        if !selected && inactive_face.a > 0. {
            group = group
                .bg(inactive_face)
                .border_t_1()
                .border_l_1()
                .border_r_1()
                .border_color(inactive_edge);
        }
        let mut pane_elements: Vec<AnyElement> = Vec::with_capacity(pane_count * 2);
        for (pane_index, pane) in panes.into_iter().enumerate() {
            let pane_selected = selected && pane_index == active_pane;
            let close_id = SharedString::from(format!("{}-{}-close", entry_id, pane.id));
            if pane_index > 0 {
                let separator = if selected {
                    selected_edge
                } else {
                    inactive_edge
                };
                pane_elements.push(
                    div()
                        .flex_none()
                        .mx(px(1.))
                        .w(px(1.))
                        .h(px(16.))
                        .bg(separator)
                        .into_any_element(),
                );
            }
            let mut pane_content = div()
                .flex()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .items_center()
                .gap(px(5.));
            if let Some(icon) = pane.icon {
                let ink = if selected { selected_ink } else { inactive_ink };
                pane_content =
                    pane_content.child(div().flex_none().child(crate::icons::icon(icon, ink)));
            }
            pane_content = pane_content.child(tab_label(pane.label.clone()));
            let mut pane_button = div()
                .id(ElementId::from(SharedString::from(format!(
                    "{}-{}",
                    entry_id, pane.id
                ))))
                .role(Role::Tab)
                .aria_label(pane.label.clone())
                .aria_toggled(if pane_selected {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .relative()
                .flex()
                .items_center()
                .flex_none()
                .gap(tab_gap)
                .w(px(style.pane_width))
                .min_w_0()
                .min_h(tab_height)
                .px(padding_x)
                .rounded_t(px(ear_radius))
                .text_color(if selected { selected_ink } else { inactive_ink })
                .when(pane_selected, |button| {
                    button.font_weight(FontWeight::SEMIBOLD)
                })
                .when(!pane_selected, |button| {
                    button.hover(move |style| style.bg(hover_bg).text_color(selected_ink))
                })
                .focusable()
                .tab_index(0)
                .capture_any_mouse_down(|_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = false;
                })
                .on_click(pane.on_select)
                .child(pane_content);
            if let Some(on_close) = pane.on_close {
                pane_button = pane_button.child(build_close(on_close, close_id, pane.close_label));
            }
            if let Some(reveal) = reveal.clone() {
                let notify = on_reveal_change.clone();
                let pane_hover_id = pane.id.clone();
                pane_button = pane_button
                    .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                    .on_hover(move |hover, window, cx| {
                        let changed = if *hover {
                            reveal.hover_pane(Some(pane_hover_id.clone()))
                        } else if reveal.hovered_pane().as_ref() == Some(&pane_hover_id) {
                            reveal.hover_pane(None)
                        } else {
                            false
                        };
                        if changed && let Some(notify) = &notify {
                            notify(window, cx);
                        }
                    });
            }
            if selected {
                pane_button = attach_focus(pane_button, sheet_focus.clone());
            } else {
                pane_button = attach_focus(pane_button, group_focus.clone());
            }
            pane_elements.push(pane_button.into_any_element());
        }
        if let (Some(on_close), Some(width)) = (entry_on_close, close_reveal)
            && width > 0.5
        {
            let close_group = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .w(px(width))
                .h_full()
                .pr(px(style.gap))
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(px(style.close_radius))
                        .bg(close_hover_bg)
                        .child(build_close(
                            on_close,
                            SharedString::from(format!("{entry_id}-close-group")),
                            entry_close_label,
                        )),
                );
            pane_elements.push(close_group.into_any_element());
        }
        if selected {
            let press_in_ear = press_ear.clone();
            group = shared_pressure.track_where(group, false, move |_, _, cx| {
                let accepts = !cx.default_global::<ButtonLightFocus>().control_down;
                if accepts {
                    press_in_ear.set(true);
                }
                accepts
            });
            for pane in pane_elements {
                group = group.child(pane);
            }
            strip_tabs.push(group.into_any_element());
        } else {
            let focus_color = to_rgba(tokens.focus.ring);
            let focus_width = tokens.focus.width;
            let ring_radius = ear_radius;
            let group_ring = canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let focused = group_focus.get();
                    group_focus.set(false);
                    if !focused {
                        return;
                    }
                    let corners = Corners {
                        top_left: px(ring_radius).min(bounds.size.width / 2.),
                        top_right: px(ring_radius).min(bounds.size.width / 2.),
                        bottom_right: px(0.),
                        bottom_left: px(0.),
                    };
                    window.paint_quad(gpui::quad(
                        bounds,
                        corners,
                        gpui::transparent_black(),
                        px(focus_width),
                        focus_color,
                        BorderStyle::default(),
                    ));
                },
            )
            .absolute()
            .inset_0();
            let local_pressure = Pressure::projective(tokens);
            let local_press = Rc::new(Cell::new(PressVisual::default()));
            let pose_progress = local_press.clone();
            group = local_pressure.track_where(group, false, |_, _, cx| {
                !cx.default_global::<ButtonLightFocus>().control_down
            });
            for pane in pane_elements {
                group = group.child(pane);
            }
            let group = group.child(group_ring).child(local_pressure.shade(
                ear_radius,
                tokens,
                Some(local_press),
                None,
            ));
            let (_, tilt) = panel_press_params(tokens);
            let padding = px(tokens.controls.lighting.press_offset + 2.);
            let wrapped = projected_content(
                group,
                (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
                    pose: Box::new(move || pose_progress.get()),
                    depth: tokens.controls.lighting.press_offset,
                    tilt,
                    padding,
                    face: None,
                    tab_ear: true,
                }),
            );
            strip_tabs.push(wrapped.into_any_element());
        }
    }

    let drag_spacer = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .on_mouse_down(MouseButton::Left, on_drag_start)
        .into_any_element();

    let panel_div = div()
        .id(ElementId::from(format!("{folder_id}-panel")))
        .relative()
        .w_full()
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        });
    let press_in_panel = press_ear.clone();
    let panel = shared_pressure
        .track_where(panel_div, false, move |_, _, cx| {
            let accepts = !cx.default_global::<ButtonLightFocus>().control_down;
            if accepts {
                press_in_panel.set(false);
            }
            accepts
        })
        .child(panel_content)
        .into_any_element();

    let shade = shared_pressure
        .shade(panel_radius, tokens, Some(shared_press.clone()), None)
        .into_any_element();

    let ear_shadow = BoxShadow {
        color: rgba(0x182a3812).into(),
        offset: point(px(0.), px(2.)),
        blur_radius: px(6.),
        spread_radius: px(0.),
        inset: false,
    };

    FolderTabsElement {
        id: ElementId::from(folder_id),
        active: active_index,
        strip_tabs,
        drag_spacer,
        trailing,
        panel,
        shade,
        press: shared_press,
        press_ear,
        sheet_focus,
        tokens_depth: tokens.controls.lighting.press_offset,
        padding: project_panel_padding(tokens),
        ear_radius,
        panel_radius,
        foot_radius,
        paper_bg,
        paper_edge,
        key_shadow: style.shadow.map(|shadow| shadow_layer(shadow.key)),
        contact_shadow: style.shadow.map(|shadow| shadow_layer(shadow.contact)),
        ear_shadow,
        high_contrast: prefs.high_contrast,
        reduced_motion: prefs.reduced_motion,
        preferences: prefs,
        surface_tag: if style.selected_face.alpha == 255 {
            SurfaceTag::Paper
        } else {
            SurfaceTag::Frost
        },
        focus_width: tokens.focus.width,
        focus_color: to_rgba(tokens.focus.ring),
    }
}

fn tab_focus_ring(control: Stateful<Div>, radius: f32, tokens: &Tokens) -> Stateful<Div> {
    let width = tokens.focus.width;
    let color = to_rgba(tokens.focus.ring);
    control
        .focus_visible(|style| style.text_bg(FOCUS_MARK))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    if window.text_style().background_color != Some(FOCUS_MARK) {
                        return;
                    }
                    let corners = Corners {
                        top_left: px(radius).min(bounds.size.width / 2.),
                        top_right: px(radius).min(bounds.size.width / 2.),
                        bottom_right: px(0.),
                        bottom_left: px(0.),
                    };
                    window.paint_quad(gpui::quad(
                        bounds,
                        corners,
                        gpui::transparent_black(),
                        px(width),
                        color,
                        BorderStyle::default(),
                    ));
                },
            )
            .absolute()
            .inset_0(),
        )
}

fn attach_focus(control: Stateful<Div>, flag: Rc<Cell<bool>>) -> Stateful<Div> {
    control
        .focus_visible(|style| style.text_bg(FOCUS_MARK))
        .child(focus_probe(flag))
}

fn focus_probe(flag: Rc<Cell<bool>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            if window.text_style().background_color == Some(FOCUS_MARK) {
                flag.set(true);
            }
        },
    )
    .absolute()
    .inset_0()
}

struct FolderTabsElement {
    id: ElementId,
    active: usize,
    strip_tabs: Vec<AnyElement>,
    drag_spacer: AnyElement,
    trailing: Option<AnyElement>,
    panel: AnyElement,
    shade: AnyElement,
    press: Rc<Cell<PressVisual>>,
    press_ear: Rc<Cell<bool>>,
    sheet_focus: Rc<Cell<bool>>,
    tokens_depth: f32,
    padding: Pixels,
    ear_radius: f32,
    panel_radius: f32,
    foot_radius: f32,
    paper_bg: Rgba,
    paper_edge: Rgba,
    key_shadow: Option<BoxShadow>,
    contact_shadow: Option<BoxShadow>,
    ear_shadow: BoxShadow,
    high_contrast: bool,
    reduced_motion: bool,
    preferences: Preferences,
    surface_tag: SurfaceTag,
    focus_width: f32,
    focus_color: Rgba,
}

struct FolderTabsLayout {
    tab_ids: Vec<LayoutId>,
    panel_id: LayoutId,
}

struct FolderTabsPrepaint {
    active_ear_bounds: Option<Bounds<Pixels>>,
    panel_bounds: Bounds<Pixels>,
}

impl Element for FolderTabsElement {
    type RequestLayoutState = FolderTabsLayout;
    type PrepaintState = FolderTabsPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut tab_ids = Vec::with_capacity(self.strip_tabs.len());
        for tab in &mut self.strip_tabs {
            tab_ids.push(tab.request_layout(window, cx));
        }
        let tabs_row_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::FlexEnd),
            gap: size(px(4.).into(), px(0.).into()),
            min_size: size(px(0.).into(), gpui::auto()),
            flex_shrink: 1.,
            ..Default::default()
        };
        let tabs_row_id = window.request_layout(tabs_row_style, tab_ids.iter().copied(), cx);

        let spacer_id = self.drag_spacer.request_layout(window, cx);
        let trailing_id = self.trailing.as_mut().map(|t| t.request_layout(window, cx));

        let mut strip_children = vec![tabs_row_id, spacer_id];
        if let Some(id) = trailing_id {
            strip_children.push(id);
        }
        let strip_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::FlexEnd),
            size: size(relative(1.).into(), gpui::auto()),
            min_size: size(px(0.).into(), gpui::auto()),
            flex_shrink: 0.,
            ..Default::default()
        };
        let strip_id = window.request_layout(strip_style, strip_children, cx);

        let panel_id = self.panel.request_layout(window, cx);
        let shade_id = self.shade.request_layout(window, cx);

        let outer_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            size: size(relative(1.).into(), gpui::auto()),
            flex_shrink: 0.,
            ..Default::default()
        };
        let outer_id = window.request_layout(outer_style, [strip_id, panel_id, shade_id], cx);

        (outer_id, FolderTabsLayout { tab_ids, panel_id })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let panel_bounds = window.layout_bounds(layout.panel_id);
        let mut active_ear_bounds = None;
        for (index, (tab, &tab_id)) in self.strip_tabs.iter_mut().zip(&layout.tab_ids).enumerate() {
            let tab_bounds = window.layout_bounds(tab_id);
            if index == self.active {
                active_ear_bounds = Some(tab_bounds);
            }
            tab.prepaint(window, cx);
        }
        self.drag_spacer.prepaint(window, cx);
        if let Some(trailing) = &mut self.trailing {
            trailing.prepaint(window, cx);
        }
        self.panel.prepaint(window, cx);
        self.shade.prepaint(window, cx);

        FolderTabsPrepaint {
            active_ear_bounds,
            panel_bounds,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (index, tab) in self.strip_tabs.iter_mut().enumerate() {
            if index != self.active {
                tab.paint(window, cx);
            }
        }
        self.drag_spacer.paint(window, cx);
        if let Some(trailing) = &mut self.trailing {
            trailing.paint(window, cx);
        }

        let panel_bounds = prepaint.panel_bounds;
        let ear_bounds = prepaint.active_ear_bounds;
        let sheet_bounds = ear_bounds.map_or(panel_bounds, |ear| ear.union(&panel_bounds));
        let visual = self.press.get();
        let reduced_motion = self.reduced_motion;
        let high_contrast = self.high_contrast;
        let padding_px = self.padding;
        let tokens_depth = self.tokens_depth;
        let preferences = self.preferences;
        let surface_tag = self.surface_tag;
        let focus_width = self.focus_width;
        let focus_color = self.focus_color;
        self.sheet_focus.set(false);

        let mut paint_sheet = |window: &mut Window, cx: &mut App| {
            super::compositor::record_bounds(
                window,
                panel_bounds,
                self.panel_radius,
                surface_tag,
                preferences,
            );
            if let Some(ear) = ear_bounds {
                super::compositor::record_bounds(
                    window,
                    ear,
                    self.ear_radius,
                    surface_tag,
                    preferences,
                );
            }
            if !self.high_contrast {
                let top_left = if ear_bounds
                    .is_some_and(|ear| f32::from(ear.left() - panel_bounds.left()) <= 1.)
                {
                    px(0.)
                } else {
                    px(self.panel_radius)
                };
                let top_right = if ear_bounds
                    .is_some_and(|ear| f32::from(panel_bounds.right() - ear.right()) <= 1.)
                {
                    px(0.)
                } else {
                    px(self.panel_radius)
                };
                let panel_corners = Corners {
                    top_left,
                    top_right,
                    bottom_right: px(self.panel_radius),
                    bottom_left: px(self.panel_radius),
                };
                let shadows: Vec<BoxShadow> =
                    [self.key_shadow.clone(), self.contact_shadow.clone()]
                        .into_iter()
                        .flatten()
                        .collect();
                if !shadows.is_empty() {
                    window.paint_drop_shadows(panel_bounds, panel_corners, &shadows);
                }
                if let Some(ear) = ear_bounds {
                    let ear_corners = Corners {
                        top_left: px(self.ear_radius),
                        top_right: px(self.ear_radius),
                        bottom_right: px(0.),
                        bottom_left: px(0.),
                    };
                    window.paint_drop_shadows(
                        ear,
                        ear_corners,
                        std::slice::from_ref(&self.ear_shadow),
                    );
                }
            }

            let outline_pts = folder_outline(
                panel_bounds,
                ear_bounds,
                self.ear_radius,
                self.panel_radius,
                self.foot_radius,
            );
            let fill_pts: Vec<_> = outline_pts
                .iter()
                .map(|&[x, y]| point(px(x), px(y)))
                .collect();
            let mut fill_path = PathBuilder::fill();
            fill_path.add_polygon(&fill_pts, true);
            if let Ok(path) = fill_path.build() {
                window.paint_path(path, self.paper_bg);
            }

            let inset_pts: Vec<_> = meniscus_core::theme::depth::inset(&outline_pts, 0.5)
                .into_iter()
                .map(|[x, y]| point(px(x), px(y)))
                .collect();
            let mut stroke_path = PathBuilder::stroke(px(1.));
            stroke_path.add_polygon(&inset_pts, true);
            if let Ok(path) = stroke_path.build() {
                window.paint_path(path, self.paper_edge);
            }

            if let Some(active_tab) = self.strip_tabs.get_mut(self.active) {
                active_tab.paint(window, cx);
            }
            self.panel.paint(window, cx);
            self.shade.paint(window, cx);

            if self.sheet_focus.get() {
                let offset = focus_width * 0.5;
                let ring_pts: Vec<_> = meniscus_core::theme::depth::inset(&outline_pts, offset)
                    .into_iter()
                    .map(|[x, y]| point(px(x), px(y)))
                    .collect();
                let mut ring_path = PathBuilder::stroke(px(focus_width));
                ring_path.add_polygon(&ring_pts, true);
                if let Ok(path) = ring_path.build() {
                    window.paint_path(path, focus_color);
                }
            }
        };

        if !reduced_motion && !high_contrast && visual.amount > 0. {
            let padding = point(padding_px, padding_px);
            let source = Bounds::from_corners(
                sheet_bounds.origin - padding,
                sheet_bounds.bottom_right() + padding,
            );
            let transform = if self.press_ear.get() {
                visual.transform_tab_ear(ear_bounds.unwrap_or(panel_bounds), tokens_depth)
            } else {
                visual.transform(panel_bounds, tokens_depth, 1.0)
            };
            window.paint_projective_layer(source, sheet_bounds.center(), transform, |window| {
                paint_sheet(window, cx);
            });
        } else {
            paint_sheet(window, cx);
        }
    }
}

fn push_arc(pts: &mut Vec<[f32; 2]>, cx: f32, cy: f32, r: f32, start: f32, end: f32, steps: usize) {
    if r <= 0. {
        pts.push([cx, cy]);
        return;
    }
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let angle = start + (end - start) * t;
        pts.push([cx + r * angle.cos(), cy + r * angle.sin()]);
    }
}

/// Build one continuous clockwise polygon uniting the content panel and active tab ear.
pub(super) fn folder_outline(
    panel: Bounds<Pixels>,
    ear: Option<Bounds<Pixels>>,
    ear_radius: f32,
    panel_radius: f32,
    foot_radius: f32,
) -> Vec<[f32; 2]> {
    const STEPS: usize = 6;
    let pl = f32::from(panel.left());
    let pt = f32::from(panel.top());
    let pr = f32::from(panel.right());
    let pb = f32::from(panel.bottom());
    let pw = (pr - pl).max(0.);
    let ph = (pb - pt).max(0.);
    let pr_clamped = panel_radius.max(0.).min(pw / 2.).min(ph / 2.);
    let mut pts = Vec::with_capacity(64);

    let Some(ear) = ear else {
        push_arc(
            &mut pts,
            pr - pr_clamped,
            pt + pr_clamped,
            pr_clamped,
            -FRAC_PI_2,
            0.,
            STEPS,
        );
        push_arc(
            &mut pts,
            pr - pr_clamped,
            pb - pr_clamped,
            pr_clamped,
            0.,
            FRAC_PI_2,
            STEPS,
        );
        push_arc(
            &mut pts,
            pl + pr_clamped,
            pb - pr_clamped,
            pr_clamped,
            FRAC_PI_2,
            PI,
            STEPS,
        );
        push_arc(
            &mut pts,
            pl + pr_clamped,
            pt + pr_clamped,
            pr_clamped,
            PI,
            1.5 * PI,
            STEPS,
        );
        return pts;
    };

    let el = f32::from(ear.left()).clamp(pl, pr);
    let er = f32::from(ear.right()).clamp(el, pr);
    let et = f32::from(ear.top()).min(pt);
    let ew = (er - el).max(0.);
    let eh = (pt - et).max(0.);

    let left_gap = (el - pl).max(0.);
    let right_gap = (pr - er).max(0.);
    let r_fl = if left_gap <= 1. {
        0.
    } else {
        foot_radius
            .max(0.)
            .min(left_gap / 2.)
            .min(eh / 2.)
            .min(pr_clamped)
    };
    let r_fr = if right_gap <= 1. {
        0.
    } else {
        foot_radius
            .max(0.)
            .min(right_gap / 2.)
            .min(eh / 2.)
            .min(pr_clamped)
    };
    let r_tl = if left_gap <= 1. {
        0.
    } else {
        pr_clamped.min((left_gap - r_fl).max(0.))
    };
    let r_tr = if right_gap <= 1. {
        0.
    } else {
        pr_clamped.min((right_gap - r_fr).max(0.))
    };
    let r_ear = ear_radius
        .max(0.)
        .min(ew / 2.)
        .min((eh - r_fl.max(r_fr)).max(0.));

    // Left panel top corner and concave fillet into ear left flank.
    if r_tl > 0. {
        push_arc(&mut pts, pl + r_tl, pt + r_tl, r_tl, PI, 1.5 * PI, STEPS);
    } else {
        pts.push([pl, pt]);
    }
    if r_fl > 0. {
        push_arc(&mut pts, el - r_fl, pt - r_fl, r_fl, FRAC_PI_2, 0., STEPS);
    } else if left_gap > 0. {
        pts.push([el, pt]);
    }

    // Active tab ear top corners.
    push_arc(&mut pts, el + r_ear, et + r_ear, r_ear, PI, 1.5 * PI, STEPS);
    push_arc(
        &mut pts,
        er - r_ear,
        et + r_ear,
        r_ear,
        -FRAC_PI_2,
        0.,
        STEPS,
    );

    // Concave fillet from ear right flank onto panel top edge and top-right corner.
    if r_fr > 0. {
        push_arc(&mut pts, er + r_fr, pt - r_fr, r_fr, PI, FRAC_PI_2, STEPS);
    } else if right_gap > 0. {
        pts.push([er, pt]);
    }
    if r_tr > 0. {
        push_arc(&mut pts, pr - r_tr, pt + r_tr, r_tr, -FRAC_PI_2, 0., STEPS);
    } else if right_gap > 0. {
        pts.push([pr, pt]);
    }

    // Panel bottom corners.
    push_arc(
        &mut pts,
        pr - pr_clamped,
        pb - pr_clamped,
        pr_clamped,
        0.,
        FRAC_PI_2,
        STEPS,
    );
    push_arc(
        &mut pts,
        pl + pr_clamped,
        pb - pr_clamped,
        pr_clamped,
        FRAC_PI_2,
        PI,
        STEPS,
    );
    pts
}

/// Ellipsized tab label that shrinks and clips inside its parent tab.
pub fn tab_label(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text.into())
}

/// Horizontal tab strip with overflow clipping and an isolated empty drag spacer.
///
/// `on_drag_start` is attached only to the empty spacer `div().flex_1().min_w_0()`,
/// never to an overlay behind the tabs, so dragging a tab cannot move the window.
pub fn tab_strip(
    id: impl Into<SharedString>,
    tabs: impl IntoElement,
    trailing: Option<gpui::AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let mut row = div()
        .id(ElementId::from(id.into()))
        .flex()
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .min_w_0()
                .overflow_hidden()
                .child(tabs),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .on_mouse_down(MouseButton::Left, on_drag_start),
        );
    if let Some(trailing) = trailing {
        row = row.child(trailing);
    }
    row
}

pub use super::tab_group::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_style_from_tokens_and_dark_terminal_customization() {
        let tokens = Tokens::default();
        let default_style = TabStyle::from_tokens(&tokens);
        assert_eq!(default_style.selected_face, tokens.paper.background);
        assert_eq!(default_style.selected_ink, tokens.accent_ink);
        assert_eq!(default_style.ear_radius, tokens.radii.button);
        assert_eq!(default_style.panel_radius, tokens.radii.container);
        assert_eq!(default_style.pane_width, 112.);
        assert_eq!(default_style.close_glyph.as_ref(), "×");

        let dark = default_style
            .clone()
            .with_selected_face(tokens.colors.terminal)
            .with_selected_ink(tokens.colors.terminal_text)
            .with_inactive_face(tokens.colors.terminal)
            .with_inactive_ink(tokens.colors.terminal_text)
            .with_selected_edge(tokens.colors.terminal)
            .with_panel_edge(tokens.colors.terminal)
            .with_radii(8., 8., 10.)
            .with_padding(6.)
            .with_close("✕", 20., 6., Color::new(0, 0, 0, 40));
        assert_eq!(dark.selected_face, Color::from_rgb(0x24, 0x24, 0x24));
        assert_eq!(dark.selected_ink, Color::from_rgb(0xE4, 0xE4, 0xE0));
        assert_eq!(dark.padding, 6.);
        assert_eq!(dark.foot_radius, 10.);
        assert_eq!(dark.close_glyph.as_ref(), "✕");
        assert!(dark.selected_face.contrast_ratio(dark.selected_ink) >= 4.5);
    }

    #[test]
    fn test_tab_press_default_is_idle() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let press = TabPress::default();
        assert_eq!(press.visual().amount, 0.);
        Ok(())
    }

    #[test]
    fn test_tab_panel_press_params_bounded() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let tokens = Tokens::default();
        let (depth, tilt) = panel_press_params(&tokens);
        assert!(depth <= tokens.controls.lighting.press_offset);
        assert!((0. ..=1.).contains(&tilt));
        Ok(())
    }

    #[test]
    fn test_tab_coupled_visual_idle_and_active()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let idle = PressVisual::default();
        assert!(coupled_visual(idle).is_none());

        let mut active = PressVisual::default();
        active.amount = 0.5;
        let result = coupled_visual(active).ok_or("expected active visual")?;
        assert_eq!(result.amount, 0.5);
        Ok(())
    }

    #[test]
    fn test_tab_folder_grouped_pane_keeps_hover_when_strip_overflows()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        struct OverflowView {
            reveal: GroupedTabReveal,
        }
        impl gpui::Render for OverflowView {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                let tokens = Tokens::default();
                let single = |id: &str| TabFolderEntry {
                    id: id.into(),
                    label: id.into(),
                    content: div()
                        .w(px(60.))
                        .h(px(20.))
                        .bg(gpui::rgb(0x3366cc))
                        .into_any_element(),
                    on_select: Box::new(|_, _, _| {}),
                    on_close: Some(Box::new(|_, _, _| {})),
                    close_label: format!("Close {id}").into(),
                    panes: Vec::new(),
                    active_pane: 0,
                    reveal: None,
                    on_reveal_change: None,
                };
                let group = TabFolderEntry {
                    id: "group".into(),
                    label: "group".into(),
                    content: tab_label("g").into_any_element(),
                    on_select: Box::new(|_, _, _| {}),
                    on_close: Some(Box::new(|_, _, _| {})),
                    close_label: "Close group".into(),
                    panes: vec![
                        TabPane {
                            id: "zsh".into(),
                            label: "Terminal".into(),
                            icon: None,
                            on_select: Box::new(|_, _, _| {}),
                            on_close: Some(Box::new(|_, _, _| {})),
                            close_label: "Close Terminal".into(),
                        },
                        TabPane {
                            id: "build".into(),
                            label: "Build output".into(),
                            icon: None,
                            on_select: Box::new(|_, _, _| {}),
                            on_close: Some(Box::new(|_, _, _| {})),
                            close_label: "Close Build".into(),
                        },
                    ],
                    active_pane: 0,
                    reveal: Some(self.reveal.clone()),
                    on_reveal_change: None,
                };
                let entries = vec![group, single("a"), single("b"), single("c"), single("d")];
                let mut style = TabStyle::from_tokens(&tokens);
                style.pane_width = 100.;
                div()
                    .size_full()
                    .bg(gpui::rgb(0x808080))
                    .p(px(20.))
                    .child(tab_folder_styled(
                        "overflow-test",
                        entries,
                        4,
                        None,
                        |_, _, _| {},
                        div().p_4().child("Panel"),
                        style,
                        &tokens,
                    ))
            }
        }
        let reveal = GroupedTabReveal::default();
        let view_reveal = reveal.clone();
        let mut cx = gpui::HeadlessAppContext::with_platform(
            std::sync::Arc::new(gpui::NoopTextSystem::new()),
            std::sync::Arc::new(crate::icons::Assets),
            || {
                gpui_wgpu::WgpuHeadlessRenderer::new()
                    .map(|r| Some(Box::new(r) as Box<dyn gpui::PlatformHeadlessRenderer>))
            },
        );
        let window = cx.open_window(gpui::size(px(500.), px(200.)), |_, cx| {
            cx.new(|_| OverflowView {
                reveal: view_reveal,
            })
        })?;
        let any: gpui::AnyWindowHandle = window.into();
        cx.update_window(any, |_, window, cx| window.simulate_next_frame(cx))?;
        cx.update_window(any, |_, window, cx| {
            window.simulate_mouse_move(gpui::point(px(160.), px(35.)), cx);
        })?;
        assert_eq!(reveal.hovered_group().as_deref(), Some("group"));
        assert_eq!(reveal.hovered_pane().as_deref(), Some("build"));
        Ok(())
    }

    #[test]
    fn test_tab_folder_outline_leftmost_middle_and_rightmost_stay_within_bounds()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let panel = Bounds::new(point(px(0.), px(30.)), size(px(592.), px(120.)));
        for ear in [
            None,
            Some(Bounds::new(point(px(0.), px(0.)), size(px(120.), px(30.)))),
            Some(Bounds::new(
                point(px(140.), px(0.)),
                size(px(140.), px(30.)),
            )),
            Some(Bounds::new(
                point(px(472.), px(0.)),
                size(px(120.), px(30.)),
            )),
            Some(Bounds::new(point(px(8.), px(0.)), size(px(18.), px(30.)))),
        ] {
            let pts = folder_outline(panel, ear, 10., 16., 6.);
            assert!(!pts.is_empty());
            let min_x = f32::from(panel.left());
            let max_x = f32::from(panel.right());
            let min_y = ear.map_or(f32::from(panel.top()), |e| f32::from(e.top()));
            let max_y = f32::from(panel.bottom());
            for [x, y] in pts {
                assert!(x.is_finite() && y.is_finite());
                assert!(
                    (min_x - 0.01..=max_x + 0.01).contains(&x),
                    "x={x} outside [{min_x}, {max_x}]"
                );
                assert!(
                    (min_y - 0.01..=max_y + 0.01).contains(&y),
                    "y={y} outside [{min_y}, {max_y}]"
                );
            }
        }
        Ok(())
    }
}
