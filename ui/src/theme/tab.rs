//! Shared tab item and coupled content-panel press component.
//!
//! Pressing a tab item recedes and tilts the tab and its paired [`tab_panel`]
//! together using the same [`TabPress`] handle and `(depth, tilt)` plane, so
//! the tab ear and content panel move visually as one folder sheet. An optional
//! close button inside the tab is hit-test isolated so clicking or pressing it
//! never selects or depresses the tab or its panel.
use super::controls::{
    ButtonLightFocus, FOCUS_MARK, HoverFade, PressVisual, Pressure, ProjectedPressure,
    block_panel_press, focus_ring, press_position, project_panel_padding, projected_content,
    shadow_layer,
};
use super::materials::to_rgba;
use super::pebble::face;
use super::{ControlState, Tokens};
use gpui::{
    AlignItems, AnyElement, App, BorderStyle, Bounds, BoxShadow, ClickEvent, Corners, Display,
    Element, ElementId, FlexDirection, FontWeight, GlobalElementId, Hsla, InspectorElementId,
    LayoutId, MouseButton, PathBuilder, Pixels, Rgba, Role, SharedString, Style, Window, canvas,
    div, outline, point, prelude::*, px, relative, rgba, size,
};
use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI};
use std::rc::Rc;
use std::time::{Duration, Instant};

const HOVER_MARK: Hsla = Hsla {
    h: 0.2,
    s: 1.,
    l: 0.5,
    a: 0.,
};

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

/// One tab entry passed to [`tab_folder`].
pub struct TabFolderEntry {
    pub id: SharedString,
    pub label: SharedString,
    pub content: AnyElement,
    pub on_select: TabSelectHandler,
    pub on_close: Option<TabCloseHandler>,
    pub close_label: SharedString,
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

/// Shared tab item matching Meniscus matte sea-glass styling and driving coupled
/// press state through `press`.
///
/// Unselected tabs stay optically clear at rest and reveal a faint sea-glass
/// boundary on hover or focus. Selected tabs wear a matte sea-glass surface.
/// When `on_close` is provided, the inner close button blocks the tab's press
/// and stops click propagation so closing never selects or depresses the tab
/// or its paired panel.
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
    let tab_id: SharedString = id.into();
    let close_id = SharedString::from(format!("{tab_id}-close"));
    let close_label: SharedString = close_label.into();
    let radius = tokens.radii.button;
    let pressure = Pressure::projective(tokens);
    let padding = px(tokens.controls.lighting.press_offset + 2.);
    let close_size = tokens.controls.target.min(24.);
    let close_hover_bg = rgba(0xffffff73);
    let tab_progress = press.0.clone();
    let visual_progress = press.0.clone();
    let (depth, tilt) = panel_press_params(tokens);
    let prefs = tokens.preferences();
    let accent = to_rgba(tokens.accent);
    let solid_fill = to_rgba(tokens.fallbacks.utility);
    let edge_color = to_rgba(tokens.fallbacks.edge);
    let duration = if prefs.reduced_motion {
        Duration::ZERO
    } else {
        tokens.motion.durations.small
    };
    let selected_face = face(ControlState::Selected, accent);
    let hover_face = face(ControlState::Hovered, accent);
    let press_face = face(ControlState::Pressed, accent);

    let bg_layer = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mark = window.text_style().background_color;
            let hovered = mark == Some(HOVER_MARK) || mark == Some(FOCUS_MARK);
            let active = visual_progress.get().amount.clamp(0., 1.);
            let amount = window.with_global_id("tab-sea-glass-hover".into(), |id, window| {
                window.with_element_state(id, |previous: Option<HoverFade>, window| {
                    let now = Instant::now();
                    let target = if hovered { 1. } else { 0. };
                    let mut fade = previous.unwrap_or_else(|| HoverFade::new(0., target, now));
                    if fade.target() != target {
                        fade = HoverFade::new(fade.amount(now, duration), target, now);
                    }
                    let amount = fade.amount(now, duration);
                    if amount != target {
                        window.request_animation_frame();
                    }
                    (amount, fade)
                })
            });
            let rest = [0.30, 0.10];
            let pos = if prefs.reduced_motion || prefs.high_contrast {
                rest
            } else if active > 0. {
                press_position(bounds, visual_progress.get().position)
            } else if mark == Some(HOVER_MARK) {
                press_position(bounds, window.mouse_position())
            } else {
                rest
            };
            if prefs.high_contrast {
                if selected || hovered || active > 0. {
                    window.paint_quad(
                        outline(bounds, edge_color, BorderStyle::Solid).corner_radii(px(radius)),
                    );
                }
                return;
            }
            if prefs.reduced_transparency {
                if selected || hovered || active > 0. {
                    window.paint_quad(gpui::fill(bounds, solid_fill).corner_radii(px(radius)));
                }
                return;
            }
            for (layer, opacity) in [
                (
                    &selected_face,
                    if selected {
                        (1. - active) * (1. - 0.12 * amount)
                    } else {
                        0.
                    },
                ),
                (
                    &hover_face,
                    if selected {
                        amount * (1. - active) * 0.35
                    } else {
                        amount * (1. - active)
                    },
                ),
                (&press_face, active),
            ] {
                if opacity > 0.
                    && let Some(layer) = layer
                {
                    layer.paint(bounds, pos, opacity, radius, window);
                }
            }
        },
    )
    .absolute()
    .inset_0();

    let selected_bg = to_rgba(tokens.paper.background);
    let selected_edge = if prefs.high_contrast {
        edge_color
    } else {
        tokens.paper.border.map_or(rgba(0x00000014), to_rgba)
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
        .overflow_hidden()
        .gap_2()
        .rounded_t(px(radius))
        .min_h(px(tokens.controls.target))
        .px_3()
        .when(selected, |tab| {
            tab.bg(selected_bg)
                .border_t_1()
                .border_l_1()
                .border_r_1()
                .border_color(selected_edge)
                .text_color(to_rgba(tokens.accent_ink))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .focusable()
        .tab_index(0)
        .hover(|s| s.text_bg(HOVER_MARK))
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        })
        .on_click(on_select);

    tab = pressure
        .track_where(tab, false, |_, _, cx| {
            !cx.default_global::<ButtonLightFocus>().control_down
        })
        .when(!selected, |tab| tab.child(bg_layer))
        .child(pressure.shade(radius, tokens, Some(press.0), None))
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
                .rounded(px(radius))
                .hover(move |style| style.bg(close_hover_bg))
                .focusable()
                .tab_index(0)
                .child("×")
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

    let tab = focus_ring(tab, radius, tokens);
    projected_content(
        tab,
        (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
            pose: Box::new(move || tab_progress.get()),
            depth,
            tilt,
            padding,
            face: None,
        }),
    )
}

/// Wraps a tab's content panel with a shallow coupled `ProjectedPressure`
/// driven by the linked tab's [`TabPress`] handle.
///
/// Projective warping is skipped when `reduced_motion` or `high_contrast` is
/// enabled, while layout and hit targets remain unchanged.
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
        }),
    )
}

/// Build a unified folder tab sheet where the active tab ear and its content
/// panel form one continuous polygon, border, shadow, and projective press layer.
///
/// Pressing the active tab ear (outside its close button) or empty space in the
/// panel body tilts and recedes the entire folder sheet around one shared pivot
/// with zero seam splitting. Inactive tabs remain independent optically clear
/// sea-glass pebbles.
pub fn tab_folder(
    id: impl Into<SharedString>,
    entries: Vec<TabFolderEntry>,
    active: usize,
    trailing: Option<AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    panel_content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    let folder_id: SharedString = id.into();
    let prefs = tokens.preferences();
    let ear_radius = tokens.radii.button;
    let panel_radius = tokens.radii.container;
    let paper = tokens.meniscus().paper;
    let paper_bg = to_rgba(tokens.paper.background);
    let paper_edge = if prefs.high_contrast {
        to_rgba(tokens.fallbacks.edge)
    } else {
        tokens.paper.border.map_or(rgba(0x00000014), to_rgba)
    };
    let close_size = tokens.controls.target.min(24.);
    let close_hover_bg = rgba(0xffffff73);
    let accent = to_rgba(tokens.accent);
    let solid_fill = to_rgba(tokens.fallbacks.utility);
    let edge_color = to_rgba(tokens.fallbacks.edge);
    let duration = if prefs.reduced_motion {
        Duration::ZERO
    } else {
        tokens.motion.durations.small
    };
    let shared_pressure = Pressure::projective(tokens);
    let shared_press = Rc::new(Cell::new(PressVisual::default()));
    let active_index = if entries.is_empty() {
        0
    } else {
        active.min(entries.len() - 1)
    };

    let mut strip_tabs = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let selected = index == active_index;
        let close_id = SharedString::from(format!("{}-close", entry.id));
        let mut tab = div()
            .id(ElementId::from(entry.id.clone()))
            .role(Role::Tab)
            .aria_label(entry.label)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .gap_2()
            .rounded_t(px(ear_radius))
            .min_h(px(tokens.controls.target))
            .px_3()
            .focusable()
            .tab_index(0)
            .when(selected, |tab| {
                tab.text_color(to_rgba(tokens.accent_ink))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!selected, |tab| tab.hover(|s| s.text_bg(HOVER_MARK)))
            .capture_any_mouse_down(|_, _, cx| {
                cx.default_global::<ButtonLightFocus>().control_down = false;
            })
            .on_click(entry.on_select);

        let build_close =
            |on_close: TabCloseHandler, close_id: SharedString, label: SharedString| {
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
                        .rounded(px(ear_radius))
                        .hover(move |style| style.bg(close_hover_bg))
                        .focusable()
                        .tab_index(0)
                        .child("×")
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

        if selected {
            tab = shared_pressure
                .track_where(tab, false, |_, _, cx| {
                    !cx.default_global::<ButtonLightFocus>().control_down
                })
                .child(entry.content);
            if let Some(on_close) = entry.on_close {
                tab = tab.child(build_close(on_close, close_id, entry.close_label));
            }
            strip_tabs.push(focus_ring(tab, ear_radius, tokens).into_any_element());
        } else {
            let local_pressure = Pressure::projective(tokens);
            let local_press = Rc::new(Cell::new(PressVisual::default()));
            let pose_progress = local_press.clone();
            let visual_progress = local_press.clone();
            let hover_face = face(ControlState::Hovered, accent);
            let press_face = face(ControlState::Pressed, accent);
            let bg_layer = canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let mark = window.text_style().background_color;
                    let hovered = mark == Some(HOVER_MARK) || mark == Some(FOCUS_MARK);
                    let active = visual_progress.get().amount.clamp(0., 1.);
                    let amount =
                        window.with_global_id("tab-folder-idle-hover".into(), |id, window| {
                            window.with_element_state(id, |previous: Option<HoverFade>, window| {
                                let now = Instant::now();
                                let target = if hovered { 1. } else { 0. };
                                let mut fade =
                                    previous.unwrap_or_else(|| HoverFade::new(0., target, now));
                                if fade.target() != target {
                                    fade = HoverFade::new(fade.amount(now, duration), target, now);
                                }
                                let amount = fade.amount(now, duration);
                                if amount != target {
                                    window.request_animation_frame();
                                }
                                (amount, fade)
                            })
                        });
                    let rest = [0.30, 0.10];
                    let pos = if prefs.reduced_motion || prefs.high_contrast {
                        rest
                    } else if active > 0. {
                        press_position(bounds, visual_progress.get().position)
                    } else if mark == Some(HOVER_MARK) {
                        press_position(bounds, window.mouse_position())
                    } else {
                        rest
                    };
                    if prefs.high_contrast {
                        if hovered || active > 0. {
                            window.paint_quad(
                                outline(bounds, edge_color, BorderStyle::Solid)
                                    .corner_radii(px(ear_radius)),
                            );
                        }
                        return;
                    }
                    if prefs.reduced_transparency {
                        if hovered || active > 0. {
                            window.paint_quad(
                                gpui::fill(bounds, solid_fill).corner_radii(px(ear_radius)),
                            );
                        }
                        return;
                    }
                    for (layer, opacity) in
                        [(&hover_face, amount * (1. - active)), (&press_face, active)]
                    {
                        if opacity > 0.
                            && let Some(layer) = layer
                        {
                            layer.paint(bounds, pos, opacity, ear_radius, window);
                        }
                    }
                },
            )
            .absolute()
            .inset_0();
            tab = local_pressure
                .track_where(tab, false, |_, _, cx| {
                    !cx.default_global::<ButtonLightFocus>().control_down
                })
                .child(bg_layer)
                .child(local_pressure.shade(ear_radius, tokens, Some(local_press), None))
                .child(entry.content);
            if let Some(on_close) = entry.on_close {
                tab = tab.child(build_close(on_close, close_id, entry.close_label));
            }
            let (depth, tilt) = panel_press_params(tokens);
            let padding = px(tokens.controls.lighting.press_offset + 2.);
            let wrapped = projected_content(
                focus_ring(tab, ear_radius, tokens),
                (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
                    pose: Box::new(move || pose_progress.get()),
                    depth,
                    tilt,
                    padding,
                    face: None,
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
    let panel = shared_pressure
        .track_where(panel_div, false, |_, _, cx| {
            !cx.default_global::<ButtonLightFocus>().control_down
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
        tokens_depth: tokens.controls.lighting.press_offset,
        padding: project_panel_padding(tokens),
        ear_radius,
        panel_radius,
        paper_bg,
        paper_edge,
        key_shadow: shadow_layer(paper.shadow.key),
        contact_shadow: shadow_layer(paper.shadow.contact),
        ear_shadow,
        high_contrast: prefs.high_contrast,
        reduced_motion: prefs.reduced_motion,
    }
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
    tokens_depth: f32,
    padding: Pixels,
    ear_radius: f32,
    panel_radius: f32,
    paper_bg: Rgba,
    paper_edge: Rgba,
    key_shadow: BoxShadow,
    contact_shadow: BoxShadow,
    ear_shadow: BoxShadow,
    high_contrast: bool,
    reduced_motion: bool,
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

        let mut paint_sheet = |window: &mut Window, cx: &mut App| {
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
                window.paint_drop_shadows(
                    panel_bounds,
                    panel_corners,
                    &[self.key_shadow.clone(), self.contact_shadow.clone()],
                );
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

            let outline_pts =
                folder_outline(panel_bounds, ear_bounds, self.ear_radius, self.panel_radius);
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
        };

        if !reduced_motion && !high_contrast && visual.amount > 0. {
            let padding = point(padding_px, padding_px);
            let source = Bounds::from_corners(
                sheet_bounds.origin - padding,
                sheet_bounds.bottom_right() + padding,
            );
            let transform = visual.transform(sheet_bounds, tokens_depth, 1.0);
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
        6.0_f32.min(left_gap / 2.).min(eh / 2.).min(pr_clamped)
    };
    let r_fr = if right_gap <= 1. {
        0.
    } else {
        6.0_f32.min(right_gap / 2.).min(eh / 2.).min(pr_clamped)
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

#[cfg(test)]
mod tests {
    use super::*;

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
            let pts = folder_outline(panel, ear, 10., 16.);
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
