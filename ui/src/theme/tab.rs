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
use super::materials::{stone_gradient, to_rgba};
use super::{Color, Preferences, SurfaceTag, Tokens, lift_for_hover};
use gpui::{
    AlignItems, AnyElement, App, BorderStyle, Bounds, BoxShadow, ClickEvent, ContentMask, Corners,
    Display, Div, Element, ElementId, FlexDirection, FontWeight, GlobalElementId,
    InspectorElementId, LayoutId, MouseButton, PathBuilder, Pixels, Rgba, Role, SharedString,
    Stateful, Style, Window, canvas, div, point, prelude::*, px, relative, size,
};
use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI};
use std::rc::Rc;
use std::time::{Duration, Instant};

const TAB_REVEAL_EXTENSION: f32 = 30.;
const TAB_SCROLL_SPEED: f32 = 40.;
const TAB_SCROLL_PAUSE: f32 = 0.6;
pub(super) const FOLDER_TAB_TILT: f32 = 0.35;

/// Share of an embedded content surface blended into the selected tab ear
/// by [`TabStyle::with_embedded_surface_blend`].
pub const EMBEDDED_SURFACE_BLEND_RATIO: f32 = 0.35;
const _: () = assert!(
    EMBEDDED_SURFACE_BLEND_RATIO > 0.0 && EMBEDDED_SURFACE_BLEND_RATIO < 1.0,
    "blend ratio must be a partial step"
);

fn next_title_scroll_offset(window: &Window, hover_started: Option<Instant>, overflow: f32) -> f32 {
    window.request_animation_frame();
    let elapsed = hover_started
        .map(|start| Instant::now().duration_since(start).as_secs_f32())
        .unwrap_or(0.);
    crate::theme::tab_group::title_scroll_offset(
        elapsed,
        overflow,
        TAB_SCROLL_SPEED,
        TAB_SCROLL_PAUSE,
    )
}

/// Isolated press state for one inactive tab or grouped tab.
///
/// Inactive tabs must not share `shared_pressure`/`shared_press` with the
/// selected tab and folder panel. `Pressure::shade` writes its own paint
/// state back into `Pressure::state` during prepaint, so a shared instance
/// would be overwritten by the panel's shade and pressing an inactive tab
/// would animate the selected tab and sheet instead. A fresh instance per
/// inactive tab keeps the press local. When the press selects the tab, the
/// inactive branch is replaced by the selected branch, which uses only the
/// shared state; the discarded local state cannot leave stale tilt on the
/// shared sheet.
fn inactive_tab_pressure(tokens: &Tokens) -> (Pressure, Rc<Cell<PressVisual>>) {
    (
        Pressure::projective(tokens),
        Rc::new(Cell::new(PressVisual::default())),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CloseButtonColors {
    rest_ink: Color,
    hover_bg: Color,
    hover_ink: Color,
    focus_bg: Color,
    focus_ink: Color,
}

fn contrasting_close_ink(bg: Color, tab_face: Color, base_ink: Color, tokens: &Tokens) -> Color {
    let surface = if bg.alpha < 255 {
        bg.over(tab_face)
    } else {
        bg
    };
    // `Color::contrast_ratio` ignores alpha. If the composited surface is
    // still mostly transparent (e.g. a faint hover tint over a transparent
    // inactive ear), evaluating contrast against its raw RGB would assume an
    // opaque fill and could invert the glyph ink incorrectly. Keep `base_ink`
    // unless the surface is solid enough to meaningfully mask what is behind.
    if surface.alpha < 128 {
        return base_ink;
    }
    for candidate in [base_ink, tokens.colors.ink, tokens.colors.ink_inverse] {
        if candidate.contrast_ratio(surface) >= crate::core::theme::MIN_TEXT_CONTRAST {
            return candidate;
        }
    }
    let black = Color::black();
    let white = Color::white();
    if black.contrast_ratio(surface) >= white.contrast_ratio(surface) {
        black
    } else {
        white
    }
}

fn resolve_close_button_colors(
    tab_face: Color,
    base_ink: Color,
    rest_bg: Option<Color>,
    hover_bg: Color,
    focus_bg: Color,
    tokens: &Tokens,
) -> CloseButtonColors {
    let rest_ink = rest_bg.map_or(base_ink, |bg| {
        contrasting_close_ink(bg, tab_face, base_ink, tokens)
    });
    CloseButtonColors {
        rest_ink,
        hover_bg,
        hover_ink: contrasting_close_ink(hover_bg, tab_face, base_ink, tokens),
        focus_bg,
        focus_ink: contrasting_close_ink(focus_bg, tab_face, base_ink, tokens),
    }
}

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

    /// Opt into a flat selected face without stone gradient or hover glow.
    pub flat_selected_face: bool,
}

impl Default for TabStyle {
    fn default() -> Self {
        let meniscus = super::Meniscus::default();
        let paper = meniscus.paper;
        let slate = super::RiverSlate::light().with_accent(meniscus.colors.accent);
        Self {
            selected_face: slate.face,
            selected_ink: meniscus.colors.accent_ink,
            inactive_face: slate.inactive_face,
            inactive_ink: slate.inactive_ink,
            selected_edge: slate.border,
            panel_edge: slate.border,
            inactive_edge: slate.inactive_border,
            shadow: Some(paper.shadow),
            ear_radius: meniscus.radii.button,
            panel_radius: meniscus.radii.container,
            foot_radius: 6.,
            padding: 12.,
            gap: 8.,
            height: meniscus.controls.target,
            pane_width: 112.,
            close_size: meniscus.controls.target.min(24.),
            close_radius: meniscus.radii.button,
            close_hover: meniscus.colors.ink_3,
            close_glyph: "×".into(),
            fill_width: false,
            flat_selected_face: false,
        }
    }
}

impl TabStyle {
    /// Resolve the default River Slate tab style from a token snapshot.
    pub fn from_tokens(tokens: &Tokens) -> Self {
        let meniscus = tokens.meniscus();
        let high_contrast = tokens.preferences().high_contrast;
        let slate = tokens.river_slate;
        let edge = if high_contrast {
            tokens.fallbacks.edge
        } else {
            slate.border
        };
        let inactive_edge = if high_contrast {
            tokens.fallbacks.edge
        } else {
            slate.inactive_border
        };
        Self {
            selected_face: slate.face,
            selected_ink: tokens.accent_ink,
            inactive_face: slate.inactive_face,
            inactive_ink: slate.inactive_ink,
            selected_edge: edge,
            panel_edge: edge,
            inactive_edge,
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
            close_hover: tokens.fallbacks.utility.mix(tokens.accent, 0.08),
            close_glyph: "×".into(),
            fill_width: false,
            flat_selected_face: false,
        }
    }

    pub fn with_fill_width(mut self, fill_width: bool) -> Self {
        self.fill_width = fill_width;
        self
    }

    pub fn with_flat_selected_face(mut self, flat: bool) -> Self {
        self.flat_selected_face = flat;
        self
    }

    pub fn with_selected_face(mut self, face: Color) -> Self {
        self.selected_face = face;
        self
    }

    /// Blend the selected tab ear toward an opaque/embedded content surface
    /// (for example a web view or terminal) by
    /// [`EMBEDDED_SURFACE_BLEND_RATIO`], so the ear joins the content top
    /// instead of contrasting with it. The ear's alpha is preserved.
    pub fn with_embedded_surface_blend(mut self, surface: Color) -> Self {
        // `Color::mix` moves alpha too; restore the ear's alpha so the
        // blend changes only its colour, not its opacity.
        let alpha = self.selected_face.alpha;
        self.selected_face = self
            .selected_face
            .mix(surface, EMBEDDED_SURFACE_BLEND_RATIO);
        self.selected_face.alpha = alpha;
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

pub(super) type SharedCloseHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Callback invoked when a tab ear is activated.
pub type TabSelectHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One pane button inside a grouped folder tab.
pub struct TabPane {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<crate::icons::IconName>,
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

impl TabPane {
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

pub(super) fn is_middle_click(event: &ClickEvent) -> bool {
    matches!(event, ClickEvent::Mouse(mouse) if mouse.down.button == MouseButton::Middle)
}

/// Wrap a per-pane trailing accessory so pressing or clicking it stays isolated
/// from pane selection, closing, and drag reorder.
pub(super) fn isolate_pane_accessory(id: SharedString, accessory: AnyElement) -> AnyElement {
    block_panel_press(
        div()
            .id(ElementId::from(id))
            .flex()
            .flex_none()
            .items_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.default_global::<ButtonLightFocus>().control_down = true;
                cx.stop_propagation();
            })
            .on_mouse_down(MouseButton::Middle, |_, _, cx| {
                cx.default_global::<ButtonLightFocus>().control_down = true;
                cx.stop_propagation();
            })
            .on_click(|_, _, cx| {
                cx.stop_propagation();
            })
            .child(accessory),
    )
    .into_any_element()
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
    pub on_reorder: Option<GroupedReorderHandler>,
    pub on_cycle: Option<GroupedCycleHandler>,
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
    tab_item_styled_inner(
        id,
        label,
        content,
        selected,
        Some(press),
        on_select,
        on_close,
        close_label,
        style,
        tokens,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "tab id, label, content, state, optional press, callbacks and style are explicit UI inputs"
)]
pub(super) fn tab_item_styled_inner(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: bool,
    press: Option<TabPress>,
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
    let padding = px(tokens.controls.lighting.press_offset + 2.);
    let close_size = style.close_size;
    let close_glyph = style.close_glyph.clone();
    let close_radius = style.close_radius;
    let selected_ink = to_rgba(style.selected_ink);
    let inactive_ink = to_rgba(style.inactive_ink);
    let inactive_face = to_rgba(style.inactive_face);
    let inactive_edge = to_rgba(style.inactive_edge);
    let padding_x = px(style.padding);
    let tab_gap = px(style.gap);
    let min_height = px(style.height);
    let (_, tilt) = panel_press_params(tokens);
    let prefs = tokens.preferences();

    let river_slate = tokens.river_slate;
    let opaque_face = if selected {
        style.selected_face.alpha == 255
    } else {
        style.inactive_face.alpha == 255
    };
    let surface_tag = if opaque_face {
        SurfaceTag::Paper
    } else {
        SurfaceTag::Frost
    };
    let selected_bg = to_rgba(style.selected_face);
    let accent = to_rgba(tokens.accent);
    let hover_bg = if style.inactive_face.alpha > 0 {
        to_rgba(style.inactive_face.mix(style.selected_face, 0.35))
    } else {
        Rgba {
            a: accent.a * 0.14,
            ..accent
        }
    };
    let bevel_shadow = BoxShadow {
        color: to_rgba(river_slate.chamfer_light_for(style.selected_face)).into(),
        offset: point(px(0.), px(1.)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: true,
    };
    let mut tab = div()
        .id(ElementId::from(tab_id))
        .role(Role::Tab)
        .aria_label(label)
        .aria_selected(selected)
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
            tab.text_color(selected_ink)
                .font_weight(FontWeight::SEMIBOLD)
                .when(!prefs.high_contrast, |tab| tab.shadow(vec![bevel_shadow]))
                .hover(move |style| style.text_bg(crate::theme::pebble::HOVER_MARK))
                .child(tab_face_layer(
                    radius,
                    true,
                    true,
                    Some(selected_bg),
                    Some(hover_bg),
                    None,
                ))
        })
        .when(!selected, |tab| {
            let face = (style.inactive_face.alpha > 0).then_some(inactive_face);
            let edge = (style.inactive_face.alpha > 0).then_some(inactive_edge);
            tab.text_color(inactive_ink)
                .hover(move |style| {
                    style
                        .text_color(selected_ink)
                        .text_bg(crate::theme::pebble::HOVER_MARK)
                })
                .child(tab_face_layer(
                    radius,
                    true,
                    true,
                    face,
                    Some(hover_bg),
                    edge,
                ))
        })
        .focusable()
        .tab_index(0)
        .capture_any_mouse_down(|_, _, cx| {
            cx.default_global::<ButtonLightFocus>().control_down = false;
        })
        .on_click(on_select);

    let tab_progress = if let Some(press) = press {
        let pressure = Pressure::projective(tokens);
        let progress = press.0.clone();
        tab = pressure
            .track_where(tab, false, |_, _, cx| {
                !cx.default_global::<ButtonLightFocus>().control_down
            })
            .child(pressure.shade(radius, tokens, Some(press.0), None));
        Some(progress)
    } else {
        None
    };
    tab = tab
        .child(super::compositor::surface_hint(radius, surface_tag, prefs))
        .child(content);

    if let Some(on_close) = on_close {
        let tab_face = if selected {
            style.selected_face
        } else {
            style.inactive_face
        };
        let base_ink = if selected {
            style.selected_ink
        } else {
            style.inactive_ink
        };
        let focus_bg = if prefs.high_contrast {
            tokens.selection.fill
        } else {
            tab_face.mix(tokens.focus.color, 0.16)
        };
        let close_colors = resolve_close_button_colors(
            tab_face,
            base_ink,
            None,
            style.close_hover,
            focus_bg,
            tokens,
        );
        let close_hover_bg = to_rgba(close_colors.hover_bg);
        let close_hover_ink = to_rgba(close_colors.hover_ink);
        let close_focus_bg = to_rgba(close_colors.focus_bg);
        let close_focus_ink = to_rgba(close_colors.focus_ink);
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
                .text_color(to_rgba(close_colors.rest_ink))
                .text_bg(gpui::transparent_black())
                .hover(move |style| style.bg(close_hover_bg).text_color(close_hover_ink))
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
        // Apply focus_visible after focus_ring so keyboard_focus's FOCUS_MARK
        // refinement does not overwrite the explicit focus bg and text_color.
        let close = focus_ring(close, radius, tokens).focus_visible(move |style| {
            style
                .bg(close_focus_bg)
                .text_color(close_focus_ink)
                .text_bg(FOCUS_MARK)
        });
        tab = tab.child(close);
    }

    let tab = tab_focus_ring(tab, radius, tokens);
    let tab = crate::theme::compositor::chrome_layer(tab);
    projected_content(
        tab,
        tab_progress
            .filter(|_| !prefs.reduced_motion && !prefs.high_contrast)
            .map(|progress| ProjectedPressure {
                pose: Box::new(move || progress.get()),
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

/// Wrap tab panel content in a scrollable viewport with the default
/// Meniscus overlay scrollbar wired to `scroll`.
pub fn tab_panel_scrollable(
    id: impl Into<SharedString>,
    scroll: &crate::theme::controls::PageScroll,
    content: impl IntoElement,
    tokens: &Tokens,
) -> impl IntoElement {
    crate::scrollbar::scroll_area(id, scroll, content, tokens)
}

/// Wrap tab panel content in a scrollable viewport with custom axes
/// and scrollbar style, wired to `scroll`.
pub fn tab_panel_scrollable_styled(
    id: impl Into<SharedString>,
    scroll: &crate::theme::controls::PageScroll,
    content: impl IntoElement,
    axes: crate::scrollbar::ScrollbarAxes,
    style: crate::scrollbar::ScrollbarStyle,
    tokens: &Tokens,
) -> impl IntoElement {
    crate::scrollbar::scroll_area_styled(id, scroll, content, axes, style, tokens)
}

/// Build a unified folder tab sheet where the active tab ear and its content
/// panel form one continuous polygon, border, shadow, and projective press layer.
///
/// Pressing the active tab ear (outside its close button) or empty space in the
/// panel body tilts and recedes the entire folder sheet around one shared pivot
/// with zero seam splitting. Keyboard focus on the active tab draws one ring
/// around the same ear-plus-panel contour. Inactive tabs keep the paper tab
/// style, stay optically clear by default, and tint their ink on hover.
#[expect(
    clippy::too_many_arguments,
    reason = "Tab folder layout, callbacks, style, tokens and text context are explicit UI inputs"
)]
pub fn tab_folder(
    id: impl Into<SharedString>,
    entries: Vec<TabFolderEntry>,
    active: usize,
    trailing: Option<AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    panel_content: impl IntoElement,
    tokens: &Tokens,
    window: &Window,
    cx: &App,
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
        window,
        cx,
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
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    tab_folder_styled_with_scroll(
        id,
        entries,
        active,
        trailing,
        on_drag_start,
        panel_content,
        style,
        tokens,
        window,
        cx,
        None,
    )
}

/// Build a unified folder tab sheet with a caller-owned [`TabStyle`] and an
/// optional shared [`GroupedTabScroll`] handle synced with the strip viewport.
#[expect(
    clippy::too_many_arguments,
    reason = "Tab folder layout, callbacks, style, tokens and optional scroll handle are explicit UI inputs"
)]
pub fn tab_folder_styled_with_scroll(
    id: impl Into<SharedString>,
    entries: Vec<TabFolderEntry>,
    active: usize,
    trailing: Option<AnyElement>,
    on_drag_start: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static,
    panel_content: impl IntoElement,
    style: TabStyle,
    tokens: &Tokens,
    window: &Window,
    cx: &App,
    external_scroll: Option<crate::theme::tab_group::GroupedTabScroll>,
) -> impl IntoElement {
    let folder_id: SharedString = id.into();
    let prefs = tokens.preferences();
    let ear_radius = style.ear_radius;
    let panel_radius = style.panel_radius;
    let foot_radius = style.foot_radius;
    let river_slate = tokens.river_slate;
    let (paper_top, paper_bottom) = if style.flat_selected_face {
        (to_rgba(style.selected_face), to_rgba(style.selected_face))
    } else {
        stone_gradient(style.selected_face, &river_slate)
    };
    let paper_edge = to_rgba(style.panel_edge);
    let close_size = style.close_size;
    let close_glyph = style.close_glyph.clone();
    let close_radius = style.close_radius;
    let selected_ink = to_rgba(style.selected_ink);
    let accent = to_rgba(tokens.accent);
    let inactive_face_color = if style.inactive_face.alpha > 0 {
        style.inactive_face
    } else {
        river_slate.inactive_face
    };
    let inactive_hover_bg = to_rgba(lift_for_hover(
        inactive_face_color,
        tokens.accent,
        style.inactive_ink,
        1.3,
    ));
    let hover_bg = if style.flat_selected_face {
        to_rgba(style.selected_face)
    } else {
        to_rgba(
            style
                .selected_face
                .mix(tokens.accent, 0.06)
                .mix(Color::white(), 0.05),
        )
    };
    let inactive_ink = to_rgba(style.inactive_ink);
    let inactive_face = to_rgba(inactive_face_color);
    let inactive_edge = to_rgba(style.inactive_edge);
    let selected_edge = to_rgba(style.selected_edge);
    let tuck_shadow = BoxShadow {
        color: to_rgba(river_slate.tuck_shadow()).into(),
        offset: point(px(0.), px(-3.)),
        blur_radius: px(6.),
        spread_radius: px(0.),
        inset: true,
    };
    let top_bevel = to_rgba(river_slate.chamfer_light_for(style.selected_face));
    let padding_x = px(style.padding);
    let tab_gap = px(style.gap);
    let tab_height = px(style.height);
    let shared_pressure = Pressure::projective(tokens);
    let shared_press = Rc::new(Cell::new(PressVisual::default()));
    let sheet_focus = Rc::new(Cell::new(false));
    let active_index = if entries.is_empty() {
        0
    } else {
        active.min(entries.len() - 1)
    };

    let build_close =
        |on_close: TabCloseHandler, close_id: SharedString, label: SharedString, selected: bool| {
            let tab_face = if selected {
                style.selected_face
            } else {
                style.inactive_face
            };
            let base_ink = if selected {
                style.selected_ink
            } else {
                style.inactive_ink
            };
            let focus_bg = if prefs.high_contrast {
                tokens.selection.fill
            } else {
                tab_face.mix(tokens.focus.color, 0.16)
            };
            let close_colors = resolve_close_button_colors(
                tab_face,
                base_ink,
                None,
                style.close_hover,
                focus_bg,
                tokens,
            );
            let close_hover_bg = to_rgba(close_colors.hover_bg);
            let close_hover_ink = to_rgba(close_colors.hover_ink);
            let close_focus_bg = to_rgba(close_colors.focus_bg);
            let close_focus_ink = to_rgba(close_colors.focus_ink);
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
                    .text_color(to_rgba(close_colors.rest_ink))
                    .text_bg(gpui::transparent_black())
                    .hover(move |style| style.bg(close_hover_bg).text_color(close_hover_ink))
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
            focus_ring(close, ear_radius, tokens).focus_visible(move |style| {
                style
                    .bg(close_focus_bg)
                    .text_color(close_focus_ink)
                    .text_bg(FOCUS_MARK)
            })
        };

    let mut strip_tabs = Vec::with_capacity(entries.len());
    let active_ear_hover = Rc::new(Cell::new(false));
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
            on_reorder,
            on_cycle,
        } = entry;
        if panes.is_empty() {
            let close_id = SharedString::from(format!("{entry_id}-close"));
            let reveal_ratio = reveal
                .as_ref()
                .map_or(0., |reveal| reveal.width(&entry_id, 1.0));
            let hover_started = reveal.as_ref().and_then(GroupedTabReveal::hover_started);
            let text_width = crate::theme::tab_group::pane_text_width(
                entry_label.as_ref(),
                selected,
                cx,
                window,
            );
            let max_label_width = style.pane_width.max(40.);
            let base_label_width = text_width.min(max_label_width).max(0.);
            let needed = (text_width - base_label_width).clamp(0., TAB_REVEAL_EXTENSION);
            let extra = needed * reveal_ratio;
            let label_width = base_label_width + extra;
            let capped = text_width > max_label_width;
            let raw_overflow = text_width - label_width;
            let overflow = if raw_overflow > 0. {
                raw_overflow + 8.
            } else {
                0.
            };
            let scrolling = reveal_ratio > 0.
                && !prefs.reduced_motion
                && hover_started.is_some()
                && overflow > 0.;
            let mut label = div().flex().items_center().flex_none().min_w(px(0.));
            if capped || scrolling {
                label = label.w(px(label_width)).overflow_hidden();
            }
            if scrolling {
                let offset = next_title_scroll_offset(window, hover_started, overflow);
                label = label.child(
                    div()
                        .flex_none()
                        .relative()
                        .left(px(offset))
                        .whitespace_nowrap()
                        .child(entry_content),
                );
            } else {
                label = label.child(entry_content);
            }
            let mut tab = div()
                .id(ElementId::from(entry_id.clone()))
                .role(Role::Tab)
                .aria_label(entry_label)
                .aria_selected(selected)
                .relative()
                .flex()
                .items_center()
                .flex_none()
                .min_w_0()
                .gap(tab_gap)
                .rounded_t(px(ear_radius))
                .min_h(tab_height)
                .when(!selected, |tab| {
                    tab.h(px(style.height + panel_radius))
                        .pb(px(panel_radius))
                        .mb(px(-panel_radius))
                })
                .px(padding_x)
                .focusable()
                .tab_index(0)
                .when(selected, |tab| {
                    tab.text_color(selected_ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(move |style| style.text_bg(crate::theme::pebble::HOVER_MARK))
                })
                .when(!selected, |tab| {
                    tab.text_color(inactive_ink)
                        .when(!prefs.high_contrast, |tab| {
                            tab.shadow(vec![tuck_shadow.clone()])
                        })
                        .hover(move |style| {
                            style
                                .text_color(selected_ink)
                                .text_bg(crate::theme::pebble::HOVER_MARK)
                        })
                        .child(tab_face_layer(
                            ear_radius,
                            true,
                            true,
                            Some(inactive_face),
                            Some(inactive_hover_bg),
                            Some(inactive_edge),
                        ))
                })
                .capture_any_mouse_down(|_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = false;
                })
                .on_click(entry_on_select);
            if let Some(reveal) = reveal.clone() {
                let notify = on_reveal_change.clone();
                let hovered_id = entry_id.clone();
                tab = tab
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
            if selected {
                tab = attach_focus(tab, sheet_focus.clone());
                tab = tab.child(hover_probe(active_ear_hover.clone()));
                tab = shared_pressure
                    .track_where(tab, false, |_, _, cx| {
                        !cx.default_global::<ButtonLightFocus>().control_down
                    })
                    .child(label);
                if let Some(on_close) = entry_on_close {
                    tab = tab.child(build_close(on_close, close_id, entry_close_label, true));
                }
                strip_tabs.push(tab.into_any_element());
            } else {
                // Isolated pressure: see `inactive_tab_pressure`. The
                // selected branch and panel keep the shared state, so
                // this press cannot animate the selected tab or sheet.
                let (tab_pressure, tab_press) = inactive_tab_pressure(tokens);
                let pose_progress = tab_press.clone();
                tab = tab_pressure
                    .track_where(tab, false, |_, _, cx| {
                        !cx.default_global::<ButtonLightFocus>().control_down
                    })
                    .child(tab_pressure.shade(ear_radius, tokens, Some(tab_press.clone()), None))
                    .child(label);
                if let Some(on_close) = entry_on_close {
                    tab = tab.child(build_close(on_close, close_id, entry_close_label, false));
                }
                let depth = tokens.controls.lighting.panel_press_offset;
                let padding = px(depth + 2.);
                let wrapped = projected_content(
                    crate::theme::compositor::chrome_layer(tab_focus_ring(tab, ear_radius, tokens)),
                    (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
                        pose: Box::new(move || pose_progress.get()),
                        depth,
                        tilt: FOLDER_TAB_TILT,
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
                .then(|| reveal.width(&entry_id, style.close_size + style.gap * 2.))
        });
        let reveal_ratio = reveal
            .as_ref()
            .map_or(0., |reveal| reveal.width(&entry_id, 1.0));
        let hovered_pane = reveal.as_ref().and_then(GroupedTabReveal::hovered_pane);
        let hover_started = reveal.as_ref().and_then(GroupedTabReveal::hover_started);
        let mut group = div()
            .id(ElementId::from(entry_id.clone()))
            .role(Role::TabList)
            .aria_label(SharedString::from(format!("{entry_label} panes")))
            .relative()
            .flex()
            .items_center()
            .min_h(tab_height)
            .rounded_t(px(ear_radius))
            .flex_none()
            .overflow_hidden()
            .when(!selected, |group| {
                group
                    .h(px(style.height + panel_radius))
                    .pb(px(panel_radius))
                    .mb(px(-panel_radius))
            })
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
        // on_drag is attached after pressure tracking below, so a press
        // starts the tilt before a drag can intercept the gesture.
        if let Some(cycle) = on_cycle.clone() {
            group = group.on_scroll(move |event, window, cx| {
                let delta = event.delta.pixel_delta(px(16.));
                if let Some(forward) =
                    crate::theme::tab_group::cycle_direction(f32::from(delta.x), f32::from(delta.y))
                {
                    cycle(forward, window, cx);
                }
            });
        }
        if !selected {
            group = group
                .hover(move |style| style.text_bg(crate::theme::pebble::HOVER_MARK))
                .when(!prefs.high_contrast, |group| {
                    group.shadow(vec![tuck_shadow.clone()])
                })
                .child(tab_face_layer(
                    ear_radius,
                    true,
                    true,
                    Some(inactive_face),
                    Some(inactive_hover_bg),
                    Some(inactive_edge),
                ));
        }
        let has_close_group =
            entry_on_close.is_some() && close_reveal.is_some_and(|width| width > 0.5);
        let selected_sibling_bg = to_rgba(style.selected_face.mix(inactive_face_color, 0.45));
        let mut pane_elements: Vec<AnyElement> = Vec::with_capacity(pane_count * 2);
        for (pane_index, pane) in panes.into_iter().enumerate() {
            let pane_selected = selected && pane_index == active_pane;
            let pane_id = pane.id.clone();
            let close_id = SharedString::from(format!("{}-{}-close", entry_id, pane_id));
            let has_close = pane.on_close.is_some();
            let has_leading = pane.leading.is_some() || pane.icon.is_some();
            let has_status = pane.status.is_some();
            let has_accessory = pane.accessory.is_some();
            let text_width = crate::theme::tab_group::pane_text_width(
                pane.label.as_ref(),
                pane_selected,
                cx,
                window,
            );
            let base_label_width = crate::theme::tab_group::pane_label_width_with_slots(
                style.pane_width,
                &style,
                has_leading,
                has_status,
                has_accessory,
                has_close,
            );
            let needed = (text_width - base_label_width).clamp(0., TAB_REVEAL_EXTENSION);
            let pane_expanded =
                reveal_ratio > 0. && hovered_pane.as_ref().is_some_and(|id| id == &pane_id);
            let pane_extra = if pane_expanded {
                needed * reveal_ratio
            } else {
                0.
            };
            let pane_width = style.pane_width + pane_extra;
            let label_width = crate::theme::tab_group::pane_label_width_with_slots(
                pane_width,
                &style,
                has_leading,
                has_status,
                has_accessory,
                has_close,
            );
            let raw_overflow = text_width - label_width;
            let overflow = if raw_overflow > 0. {
                raw_overflow + 8.
            } else {
                0.
            };
            let scrolling =
                pane_expanded && !prefs.reduced_motion && hover_started.is_some() && overflow > 0.;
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
            if let Some(leading) = pane.leading {
                pane_content = pane_content.child(div().flex_none().child(leading));
            } else if let Some(icon) = pane.icon {
                let ink = if selected { selected_ink } else { inactive_ink };
                pane_content =
                    pane_content.child(div().flex_none().child(crate::icons::icon(icon, ink)));
            }
            if let Some(status) = pane.status {
                pane_content = pane_content.child(div().flex_none().child(status));
            }
            let label_content: AnyElement = if scrolling {
                let offset = next_title_scroll_offset(window, hover_started, overflow);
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
                            .child(pane.label.clone()),
                    )
                    .into_any_element()
            } else {
                tab_label(pane.label.clone()).into_any_element()
            };
            pane_content = pane_content.child(label_content);
            if let Some(accessory) = pane.accessory {
                let accessory_id =
                    SharedString::from(format!("{}-{}-accessory", entry_id, pane_id));
                pane_content = pane_content.child(isolate_pane_accessory(accessory_id, accessory));
            }
            let close_rc: Option<SharedCloseHandler> = pane.on_close.map(Rc::from);
            let middle_close = pane.middle_click_close.then(|| close_rc.clone()).flatten();
            let mut pane_button = div()
                .id(ElementId::from(SharedString::from(format!(
                    "{}-{}",
                    entry_id, pane_id
                ))))
                .role(Role::Tab)
                .aria_label(pane.label.clone())
                .aria_selected(pane_selected)
                .relative()
                .flex()
                .items_center()
                .flex_none()
                .gap(tab_gap)
                .w(px(pane_width))
                .min_w_0()
                .min_h(tab_height)
                .px(padding_x)
                .text_color(if pane_selected {
                    selected_ink
                } else {
                    inactive_ink
                })
                .when(pane_selected, |button| {
                    button
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(move |style| style.text_bg(crate::theme::pebble::HOVER_MARK))
                })
                .when(!pane_selected, |button| {
                    button.hover(move |style| {
                        style
                            .text_color(selected_ink)
                            .text_bg(crate::theme::pebble::HOVER_MARK)
                    })
                })
                .focusable()
                .tab_index(0)
                .capture_any_mouse_down(|_, _, cx| {
                    cx.default_global::<ButtonLightFocus>().control_down = false;
                })
                .when_some(middle_close, |button, on_close| {
                    button
                        .on_mouse_down(MouseButton::Middle, |_, _, cx| {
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
                .on_click(pane.on_select)
                .child(tab_face_layer(
                    ear_radius,
                    pane_index == 0,
                    pane_index + 1 == pane_count && !has_close_group,
                    (selected && !pane_selected).then_some(selected_sibling_bg),
                    (!pane_selected).then_some(inactive_hover_bg),
                    None,
                ))
                .child(pane_content);
            if pane_selected {
                pane_button = pane_button.child(hover_probe(active_ear_hover.clone()));
            }
            if let Some(on_close) = close_rc {
                let close_handler: TabCloseHandler =
                    Box::new(move |event, window, cx| on_close(event, window, cx));
                pane_button = pane_button.child(build_close(
                    close_handler,
                    close_id,
                    pane.close_label,
                    pane_selected,
                ));
            }
            if let Some(reveal) = reveal.clone() {
                let notify = on_reveal_change.clone();
                let pane_hover_id = pane_id.clone();
                pane_button = pane_button
                    .hover_listener_mode(gpui::HoverListenerMode::InputModalityIndependent)
                    .on_hover(move |hover, window, cx| {
                        // Keep the hovered pane sticky while the pointer stays
                        // inside the parent group so moving toward the revealed
                        // close-all button cannot collapse it mid-hover.
                        let changed = *hover && reveal.hover_pane(Some(pane_hover_id.clone()));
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
            let tab_face = if selected {
                style.selected_face
            } else {
                style.inactive_face
            };
            let (
                close_rest_color,
                close_hover_color,
                close_focus_color,
                close_edge,
                close_base_ink,
            ) = if prefs.high_contrast {
                (
                    tokens.selection.fill,
                    tokens.selection.fill,
                    tokens.selection.fill,
                    to_rgba(tokens.accent_ink),
                    tokens.selection.text,
                )
            } else {
                (
                    Color::white().mix(tokens.accent, 0.16),
                    Color::white().mix(tokens.accent, 0.28),
                    tab_face.mix(tokens.focus.color, 0.16),
                    Rgba {
                        a: accent.a * 0.30,
                        ..accent
                    },
                    tokens.accent_ink,
                )
            };
            let close_rest_bg = to_rgba(close_rest_color);
            let close_colors = resolve_close_button_colors(
                tab_face,
                close_base_ink,
                Some(close_rest_color),
                close_hover_color,
                close_focus_color,
                tokens,
            );
            let close_ink = to_rgba(close_colors.rest_ink);
            let close_hover_bg = to_rgba(close_colors.hover_bg);
            let close_hover_ink = to_rgba(close_colors.hover_ink);
            let close_focus_bg = to_rgba(close_colors.focus_bg);
            let close_focus_ink = to_rgba(close_colors.focus_ink);
            let close_glyph = close_glyph.clone();
            let close_id = SharedString::from(format!("{entry_id}-close-group"));
            let close_button = block_panel_press(
                div()
                    .id(ElementId::from(close_id))
                    .role(Role::Button)
                    .aria_label(entry_close_label)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .min_w(px(close_size))
                    .min_h(px(close_size))
                    .rounded(px(close_radius))
                    .bg(close_rest_bg)
                    .border_1()
                    .border_color(close_edge)
                    .text_color(close_ink)
                    .text_bg(gpui::transparent_black())
                    .hover(move |style| style.bg(close_hover_bg).text_color(close_hover_ink))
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
            let close_button =
                focus_ring(close_button, close_radius, tokens).focus_visible(move |style| {
                    style
                        .bg(close_focus_bg)
                        .text_color(close_focus_ink)
                        .text_bg(FOCUS_MARK)
                });
            let close_group = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(px(width))
                .h_full()
                .overflow_hidden()
                .child(close_button);
            pane_elements.push(close_group.into_any_element());
        }
        if selected {
            group = shared_pressure.track_where(group, false, |_, _, cx| {
                !cx.default_global::<ButtonLightFocus>().control_down
            });
            if let Some(reorder) = on_reorder.clone() {
                let target = entry_id.clone();
                let preview = entry_id.clone();
                group = group
                    .on_drag(preview, |_, _, _, cx| {
                        cx.new(|_| crate::theme::tab_group::GroupedTabDragPreview)
                    })
                    .on_drop(move |dragged: &SharedString, window, cx| {
                        reorder(dragged, &target, window, cx);
                    });
            }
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
            // Isolated pressure, as for singular inactive tabs: see
            // `inactive_tab_pressure`.
            let (tab_pressure, tab_press) = inactive_tab_pressure(tokens);
            let pose_progress = tab_press.clone();
            group = tab_pressure.track_where(group, false, |_, _, cx| {
                !cx.default_global::<ButtonLightFocus>().control_down
            });
            if let Some(reorder) = on_reorder.clone() {
                let target = entry_id.clone();
                let preview = entry_id.clone();
                group = group
                    .on_drag(preview, |_, _, _, cx| {
                        cx.new(|_| crate::theme::tab_group::GroupedTabDragPreview)
                    })
                    .on_drop(move |dragged: &SharedString, window, cx| {
                        reorder(dragged, &target, window, cx);
                    });
            }
            for pane in pane_elements {
                group = group.child(pane);
            }
            let group = group.child(group_ring).child(tab_pressure.shade(
                ear_radius,
                tokens,
                Some(tab_press.clone()),
                None,
            ));
            let depth = tokens.controls.lighting.panel_press_offset;
            let padding = px(depth + 2.);
            let wrapped = projected_content(
                group,
                (!prefs.reduced_motion && !prefs.high_contrast).then_some(ProjectedPressure {
                    pose: Box::new(move || pose_progress.get()),
                    depth,
                    tilt: FOLDER_TAB_TILT,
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
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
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
        // Derived from the paper edge so dark/high-contrast themes stay
        // consistent instead of using a hardcoded light-theme shade.
        color: Rgba {
            a: 0.07,
            ..paper_edge
        }
        .into(),
        offset: point(px(0.), px(2.)),
        blur_radius: px(6.),
        spread_radius: px(0.),
        inset: false,
    };

    let fade_color = Rgba {
        a: accent.a * 0.38,
        ..accent
    };
    let active_hover_fill = hover_bg;
    crate::theme::compositor::chrome_layer(FolderTabsElement {
        id: ElementId::from(folder_id),
        active: active_index,
        active_ear_hover,
        active_hover_fill,
        strip_tabs,
        drag_spacer,
        trailing,
        panel,
        shade,
        press: shared_press,
        sheet_focus,
        tokens_depth: tokens.controls.lighting.panel_press_offset,
        padding: project_panel_padding(tokens),
        scroll_duration: tokens.motion.durations.small,
        scroll_curve: tokens.motion.ease_out,
        external_scroll,
        ear_radius,
        panel_radius,
        foot_radius,
        paper_top,
        paper_bottom,
        top_bevel,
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
        fade_color,
    })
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

fn hover_probe(flag: Rc<Cell<bool>>) -> impl IntoElement {
    canvas(
        move |_, window, _| {
            if window.text_style().background_color == Some(crate::theme::pebble::HOVER_MARK) {
                flag.set(true);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

struct EarShape {
    el: f32,
    er: f32,
    et: f32,
    left_gap: f32,
    right_gap: f32,
    r_fl: f32,
    r_fr: f32,
    r_ear: f32,
}

fn ear_shape(
    panel: Bounds<Pixels>,
    ear: Bounds<Pixels>,
    ear_radius: f32,
    panel_radius: f32,
    foot_radius: f32,
) -> EarShape {
    let pl = f32::from(panel.left());
    let pt = f32::from(panel.top());
    let pr = f32::from(panel.right());
    let pb = f32::from(panel.bottom());
    let pw = (pr - pl).max(0.);
    let ph = (pb - pt).max(0.);
    let pr_clamped = panel_radius.max(0.).min(pw / 2.).min(ph / 2.);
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
    let r_ear = ear_radius
        .max(0.)
        .min(ew / 2.)
        .min((eh - r_fl.max(r_fr)).max(0.));
    EarShape {
        el,
        er,
        et,
        left_gap,
        right_gap,
        r_fl,
        r_fr,
        r_ear,
    }
}

#[cfg(test)]
fn ear_hover_polygon(
    panel: Bounds<Pixels>,
    ear: Bounds<Pixels>,
    ear_radius: f32,
    panel_radius: f32,
    foot_radius: f32,
) -> Vec<[f32; 2]> {
    const STEPS: usize = 6;
    let shape = ear_shape(panel, ear, ear_radius, panel_radius, foot_radius);
    let pt = f32::from(panel.top());
    let mut pts = Vec::with_capacity(48);
    if shape.r_fl > 0. {
        push_arc(
            &mut pts,
            shape.el - shape.r_fl,
            pt - shape.r_fl,
            shape.r_fl,
            FRAC_PI_2,
            0.,
            STEPS,
        );
    } else {
        pts.push([shape.el, pt]);
    }
    push_arc(
        &mut pts,
        shape.el + shape.r_ear,
        shape.et + shape.r_ear,
        shape.r_ear,
        PI,
        1.5 * PI,
        STEPS,
    );
    push_arc(
        &mut pts,
        shape.er - shape.r_ear,
        shape.et + shape.r_ear,
        shape.r_ear,
        -FRAC_PI_2,
        0.,
        STEPS,
    );
    if shape.r_fr > 0. {
        push_arc(
            &mut pts,
            shape.er + shape.r_fr,
            pt - shape.r_fr,
            shape.r_fr,
            PI,
            FRAC_PI_2,
            STEPS,
        );
    } else {
        pts.push([shape.er, pt]);
    }
    pts
}

fn rounded_top_points(width: f32, height: f32, top_left: f32, top_right: f32) -> Vec<[f32; 2]> {
    const STEPS: usize = 6;
    let w = width.max(0.);
    let h = height.max(0.);
    let limit = (w / 2.).min(h / 2.);
    let tl = top_left.max(0.).min(limit);
    let tr = top_right.max(0.).min(limit);
    let mut pts = Vec::with_capacity((STEPS + 1) * 2 + 2);
    push_arc(&mut pts, tl, tl, tl, PI, 1.5 * PI, STEPS);
    push_arc(&mut pts, w - tr, tr, tr, -FRAC_PI_2, 0., STEPS);
    pts.push([w, h]);
    pts.push([0., h]);
    pts
}

fn paint_tab_polygon(
    window: &mut Window,
    origin: gpui::Point<Pixels>,
    points: &[[f32; 2]],
    color: Rgba,
    stroke: bool,
) {
    let mut pts: Vec<_> = points
        .iter()
        .map(|&[x, y]| origin + point(px(x), px(y)))
        .collect();
    let mut path = if stroke {
        // Rotate so the open stroke runs bottom-left -> top-left -> top -> top-right -> bottom-right,
        // leaving the bottom edge open where the inactive tab meets the panel.
        if !pts.is_empty() {
            pts.rotate_right(1);
        }
        PathBuilder::stroke(px(1.))
    } else {
        PathBuilder::fill()
    };
    path.add_polygon(&pts, !stroke);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn tab_face_layer(
    radius: f32,
    round_left: bool,
    round_right: bool,
    face: Option<Rgba>,
    hover: Option<Rgba>,
    edge: Option<Rgba>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            if width <= 0. || height <= 0. {
                return;
            }
            let limit = radius.max(0.).min(width / 2.).min(height / 2.);
            let left = if round_left { limit } else { 0. };
            let right = if round_right { limit } else { 0. };
            let points = rounded_top_points(width, height, left, right);
            let mark = window.text_style().background_color;
            let hovered =
                mark == Some(crate::theme::pebble::HOVER_MARK) || mark == Some(FOCUS_MARK);
            let fill = if hovered { hover.or(face) } else { face };
            if let Some(fill) = fill {
                paint_tab_polygon(window, bounds.origin, &points, fill, false);
            }
            if let Some(edge) = edge {
                let inset = meniscus_core::theme::depth::inset(&points, 0.5);
                paint_tab_polygon(window, bounds.origin, &inset, edge, true);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

struct FolderTabsElement {
    id: ElementId,
    active: usize,
    active_ear_hover: Rc<Cell<bool>>,
    active_hover_fill: Rgba,
    strip_tabs: Vec<AnyElement>,
    drag_spacer: AnyElement,
    trailing: Option<AnyElement>,
    panel: AnyElement,
    shade: AnyElement,
    press: Rc<Cell<PressVisual>>,
    sheet_focus: Rc<Cell<bool>>,
    tokens_depth: f32,
    padding: Pixels,
    scroll_duration: Duration,
    scroll_curve: crate::theme::CubicBezier,
    external_scroll: Option<crate::theme::tab_group::GroupedTabScroll>,
    ear_radius: f32,
    panel_radius: f32,
    foot_radius: f32,
    paper_top: Rgba,
    paper_bottom: Rgba,
    top_bevel: Rgba,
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
    fade_color: Rgba,
}

struct FolderTabsLayout {
    tab_ids: Vec<LayoutId>,
    tabs_row_id: LayoutId,
    viewport_id: LayoutId,
    panel_id: LayoutId,
}

#[derive(Default)]
struct FolderScrollState {
    offset: Pixels,
    target: Pixels,
    from: Pixels,
    started: Option<Instant>,
    last_active: Option<usize>,
}

struct FolderTabsPrepaint {
    active_ear_bounds: Option<Bounds<Pixels>>,
    panel_bounds: Bounds<Pixels>,
    tabs_viewport: Bounds<Pixels>,
    scroll: Rc<std::cell::RefCell<FolderScrollState>>,
    scroll_offset: Pixels,
    max_scroll: Pixels,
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
            flex_shrink: 0.,
            ..Default::default()
        };
        let tabs_row_id = window.request_layout(tabs_row_style, tab_ids.iter().copied(), cx);

        let spacer_id = self.drag_spacer.request_layout(window, cx);
        let viewport_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::FlexEnd),
            flex_grow: 1.,
            flex_shrink: 1.,
            flex_basis: relative(0.).into(),
            min_size: size(px(0.).into(), gpui::auto()),
            ..Default::default()
        };
        let viewport_id = window.request_layout(viewport_style, [tabs_row_id, spacer_id], cx);

        let trailing_id = self.trailing.as_mut().map(|t| t.request_layout(window, cx));
        let mut strip_children = vec![viewport_id];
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

        let outer_style = folder_outer_style();
        let outer_id = window.request_layout(outer_style, [strip_id, panel_id, shade_id], cx);

        (
            outer_id,
            FolderTabsLayout {
                tab_ids,
                tabs_row_id,
                viewport_id,
                panel_id,
            },
        )
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let panel_bounds = window.layout_bounds(layout.panel_id);
        let tabs_viewport = window.layout_bounds(layout.viewport_id);
        let tabs_row_bounds = window.layout_bounds(layout.tabs_row_id);
        let tab_bounds: Vec<Bounds<Pixels>> = layout
            .tab_ids
            .iter()
            .map(|&tab_id| window.layout_bounds(tab_id))
            .collect();
        let scroll = window
            .with_optional_element_state::<Rc<std::cell::RefCell<FolderScrollState>>, _>(
                global_id,
                |state, _| {
                    let scroll = state.flatten().unwrap_or_else(|| {
                        Rc::new(std::cell::RefCell::new(FolderScrollState::default()))
                    });
                    (scroll.clone(), Some(scroll))
                },
            );
        let max_scroll = (tabs_row_bounds.size.width - tabs_viewport.size.width).max(px(0.));
        let mut scroll_animating = false;
        let scroll_offset = {
            let mut state = scroll.borrow_mut();
            if state.last_active.is_none()
                && let Some(ext) = &self.external_scroll
            {
                state.offset = px(ext.offset());
                state.target = px(ext.target());
            }
            state.offset = state.offset.clamp(px(0.), max_scroll);
            state.target = state.target.clamp(px(0.), max_scroll);
            if state.last_active != Some(self.active) {
                let initial = state.last_active.is_none();
                if let Some(active) = tab_bounds.get(self.active) {
                    let left = active.left() - tabs_viewport.left();
                    let right = active.right() - tabs_viewport.left();
                    let mut desired = state.target;
                    if left < desired {
                        desired = left;
                    } else if right > desired + tabs_viewport.size.width {
                        desired = right - tabs_viewport.size.width;
                    }
                    let desired = desired.clamp(px(0.), max_scroll);
                    state.target = desired;
                    if initial {
                        state.offset = desired;
                        state.started = None;
                    } else if state.offset != desired {
                        state.from = state.offset;
                        state.started = Some(Instant::now());
                    }
                }
                state.last_active = Some(self.active);
            }
            if self.reduced_motion || self.scroll_duration.is_zero() {
                state.offset = state.target;
                state.started = None;
            } else if let Some(started) = state.started {
                let elapsed = Instant::now().duration_since(started).as_secs_f32();
                let duration = self.scroll_duration.as_secs_f32().max(0.001);
                let progress = (elapsed / duration).clamp(0., 1.);
                state.offset =
                    state.from + (state.target - state.from) * self.scroll_curve.ease(progress);
                if progress >= 1. {
                    state.offset = state.target;
                    state.started = None;
                } else {
                    scroll_animating = true;
                }
            }
            if let Some(ext) = &self.external_scroll {
                ext.sync_from_pixels(f32::from(state.offset), f32::from(state.target));
            }
            state.offset
        };
        if scroll_animating {
            window.request_animation_frame();
        }
        let active_ear_bounds = tab_bounds.get(self.active).and_then(|bounds| {
            let shifted = Bounds::new(bounds.origin - point(scroll_offset, px(0.)), bounds.size);
            let left = shifted.left().max(tabs_viewport.left());
            let right = shifted.right().min(tabs_viewport.right());
            (right > left).then(|| {
                Bounds::new(
                    point(left, shifted.top()),
                    size(right - left, shifted.size.height),
                )
            })
        });
        self.active_ear_hover.set(false);
        let clip = ContentMask {
            bounds: tabs_viewport,
        };
        window.with_content_mask(Some(clip), |window| {
            window.with_element_offset(point(px(0.) - scroll_offset, px(0.)), |window| {
                for tab in &mut self.strip_tabs {
                    tab.prepaint(window, cx);
                }
            });
        });
        self.drag_spacer.prepaint(window, cx);
        if let Some(trailing) = &mut self.trailing {
            trailing.prepaint(window, cx);
        }
        self.panel.prepaint(window, cx);
        self.shade.prepaint(window, cx);

        FolderTabsPrepaint {
            active_ear_bounds,
            panel_bounds,
            tabs_viewport,
            scroll,
            scroll_offset,
            max_scroll,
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
        let tabs_viewport = prepaint.tabs_viewport;
        let scroll = prepaint.scroll.clone();
        let max_scroll = prepaint.max_scroll;
        let reduced_motion = self.reduced_motion;
        let scroll_duration = self.scroll_duration;
        let external_scroll = self.external_scroll.clone();
        if max_scroll > px(0.) {
            window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, window, cx| {
                if phase != gpui::DispatchPhase::Bubble || !tabs_viewport.contains(&event.position)
                {
                    return;
                }
                let pixel = event.delta.pixel_delta(window.line_height());
                let delta = if pixel.x.abs() >= pixel.y.abs() {
                    pixel.x
                } else {
                    pixel.y
                };
                if delta == px(0.) {
                    return;
                }
                let smooth = !event.delta.precise() && event.source != gpui::ScrollSource::Touch;
                let changed = {
                    let mut state = scroll.borrow_mut();
                    if smooth && !reduced_motion && !scroll_duration.is_zero() {
                        let next = (state.target - delta).clamp(px(0.), max_scroll);
                        let changed = next != state.target;
                        if changed {
                            state.target = next;
                            state.from = state.offset;
                            state.started = Some(Instant::now());
                        }
                        changed
                    } else {
                        let next = (state.target - delta).clamp(px(0.), max_scroll);
                        let changed = next != state.target || state.offset != next;
                        state.target = next;
                        state.offset = next;
                        state.started = None;
                        changed
                    }
                };
                if changed {
                    if let Some(ext) = &external_scroll {
                        let state = scroll.borrow();
                        ext.sync_from_pixels(f32::from(state.offset), f32::from(state.target));
                    }
                    cx.stop_propagation();
                    window.refresh();
                }
            });
        }
        let inactive_tab_clip = ContentMask {
            bounds: Bounds::from_corners(
                tabs_viewport.origin,
                point(
                    tabs_viewport.right(),
                    tabs_viewport.bottom() + px(self.panel_radius),
                ),
            ),
        };
        window.with_content_mask(Some(inactive_tab_clip), |window| {
            for (index, tab) in self.strip_tabs.iter_mut().enumerate() {
                if index != self.active {
                    tab.paint(window, cx);
                }
            }
        });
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
        let top_bevel = self.top_bevel;
        let active_tab_clip = (prepaint.max_scroll > px(0.)).then(|| {
            let bleed = if visual.amount > 0. {
                padding_px
            } else {
                px(0.)
            };
            ContentMask {
                bounds: Bounds::from_corners(
                    point(tabs_viewport.left(), tabs_viewport.top() - bleed),
                    point(
                        tabs_viewport.right(),
                        panel_bounds.top() + px(self.panel_radius) + bleed,
                    ),
                ),
            }
        });
        self.sheet_focus.set(false);

        let mut paint_sheet = |window: &mut Window, cx: &mut App| {
            // The sheet and the ear are two distinct surfaces of this widget,
            // so each gets its own stable id under the widget's id. Sharing one
            // id would fail the flush in debug builds and tests.
            let base = self.id.clone();
            let sheet_id = ElementId::NamedChild(
                std::sync::Arc::new(base.clone()),
                SharedString::from("sheet"),
            );
            let ear_id =
                ElementId::NamedChild(std::sync::Arc::new(base), SharedString::from("ear"));
            super::compositor::record_region_with_id(
                window,
                super::compositor::region_from_bounds(panel_bounds, self.panel_radius, surface_tag),
                sheet_id,
                preferences,
            );
            if let Some(ear) = ear_bounds {
                super::compositor::record_region_with_id(
                    window,
                    super::compositor::region_from_bounds(ear, self.ear_radius, surface_tag),
                    ear_id,
                    preferences,
                );
            }
            if !self.high_contrast {
                let panel_corners = Corners::all(px(self.panel_radius));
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
                let fill_background = unified_sheet_fill(
                    self.paper_top,
                    self.paper_bottom,
                    self.active_hover_fill,
                    self.active_ear_hover.get(),
                    self.high_contrast,
                );
                window.paint_path(path, fill_background);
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
            paint_sheet_top_bevel(
                window,
                panel_bounds,
                ear_bounds,
                self.ear_radius,
                self.panel_radius,
                top_bevel,
                self.high_contrast,
            );
            if let Some(active_tab) = self.strip_tabs.get_mut(self.active) {
                if let Some(clip) = active_tab_clip {
                    window.with_content_mask(Some(clip), |window| {
                        active_tab.paint(window, cx);
                    });
                } else {
                    active_tab.paint(window, cx);
                }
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
            let padding = padding_px + px(self.panel_radius + 8.);
            let padding = point(padding, padding);
            let source = Bounds::from_corners(
                sheet_bounds.origin - padding,
                sheet_bounds.bottom_right() + padding,
            );
            let contact = if ear_bounds.is_some_and(|ear| ear.contains(&visual.origin)) {
                ear_bounds.unwrap_or(panel_bounds)
            } else {
                panel_bounds
            };
            let transform =
                visual.transform_with_contact(panel_bounds, contact, tokens_depth, FOLDER_TAB_TILT);
            window.paint_projective_layer(source, panel_bounds.center(), transform, |window| {
                paint_sheet(window, cx);
            });
        } else {
            paint_sheet(window, cx);
        }
        paint_scroll_fades(
            window,
            tabs_viewport,
            prepaint.scroll_offset,
            prepaint.max_scroll,
            self.fade_color,
        );
    }
}

fn unified_sheet_fill(
    paper_top: Rgba,
    paper_bottom: Rgba,
    active_hover_fill: Rgba,
    hovered: bool,
    high_contrast: bool,
) -> gpui::Background {
    if high_contrast {
        paper_top.into()
    } else if hovered {
        active_hover_fill.into()
    } else {
        gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(paper_top, 0.),
            gpui::linear_color_stop(paper_bottom, 1.),
        )
    }
}

fn folder_outer_style() -> Style {
    Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        size: size(relative(1.).into(), gpui::auto()),
        flex_grow: 1.,
        flex_shrink: 1.,
        min_size: size(px(0.).into(), relative(1.).into()),
        flex_basis: relative(1.).into(),
        ..Default::default()
    }
}

fn paint_sheet_top_bevel(
    window: &mut Window,
    panel: Bounds<Pixels>,
    ear: Option<Bounds<Pixels>>,
    ear_radius: f32,
    panel_radius: f32,
    color: Rgba,
    high_contrast: bool,
) {
    if high_contrast || color.a <= 0. {
        return;
    }
    let mut path = PathBuilder::stroke(px(1.));
    let mut drew = false;
    let mut add_line = |x1: Pixels, x2: Pixels, y: Pixels| {
        if x2 > x1 {
            path.move_to(point(x1, y));
            path.line_to(point(x2, y));
            drew = true;
        }
    };
    if let Some(ear) = ear {
        let top = ear.top() + px(1.5);
        let inset = px(ear_radius).min(ear.size.width / 2.);
        add_line(ear.left() + inset, ear.right() - inset, top);
        let panel_top = panel.top() + px(1.5);
        let panel_inset = px(panel_radius).min(panel.size.width / 2.);
        let left_end = ear.left() - px(6.);
        if left_end > panel.left() + panel_inset {
            add_line(panel.left() + panel_inset, left_end, panel_top);
        }
        let right_start = ear.right() + px(6.);
        if panel.right() - panel_inset > right_start {
            add_line(right_start, panel.right() - panel_inset, panel_top);
        }
    } else {
        let top = panel.top() + px(1.5);
        let inset = px(panel_radius).min(panel.size.width / 2.);
        add_line(panel.left() + inset, panel.right() - inset, top);
    }
    if drew && let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_scroll_fades(
    window: &mut Window,
    viewport: Bounds<Pixels>,
    offset: Pixels,
    max_scroll: Pixels,
    color: Rgba,
) {
    const FADE_WIDTH: f32 = 30.;
    let width = px(FADE_WIDTH).min(viewport.size.width / 2.);
    if width <= px(0.) {
        return;
    }
    let transparent = Rgba { a: 0., ..color };
    if offset > px(0.5) {
        let rect = Bounds::new(viewport.origin, size(width, viewport.size.height));
        let fill = gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(color, 0.),
            gpui::linear_color_stop(transparent, 1.),
        );
        window.paint_quad(gpui::fill(rect, fill));
    }
    if offset < max_scroll - px(0.5) {
        let rect = Bounds::new(
            point(viewport.right() - width, viewport.top()),
            size(width, viewport.size.height),
        );
        let fill = gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(transparent, 0.),
            gpui::linear_color_stop(color, 1.),
        );
        window.paint_quad(gpui::fill(rect, fill));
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

    let shape = ear_shape(panel, ear, ear_radius, panel_radius, foot_radius);
    let r_tl = if shape.left_gap <= 1. {
        0.
    } else {
        pr_clamped.min((shape.left_gap - shape.r_fl).max(0.))
    };
    let r_tr = if shape.right_gap <= 1. {
        0.
    } else {
        pr_clamped.min((shape.right_gap - shape.r_fr).max(0.))
    };

    // Left panel top corner and concave fillet into ear left flank.
    if r_tl > 0. {
        push_arc(&mut pts, pl + r_tl, pt + r_tl, r_tl, PI, 1.5 * PI, STEPS);
    } else {
        pts.push([pl, pt]);
    }
    if shape.r_fl > 0. {
        push_arc(
            &mut pts,
            shape.el - shape.r_fl,
            pt - shape.r_fl,
            shape.r_fl,
            FRAC_PI_2,
            0.,
            STEPS,
        );
    } else if shape.left_gap > 0. {
        pts.push([shape.el, pt]);
    }

    // Active tab ear top corners.
    push_arc(
        &mut pts,
        shape.el + shape.r_ear,
        shape.et + shape.r_ear,
        shape.r_ear,
        PI,
        1.5 * PI,
        STEPS,
    );
    push_arc(
        &mut pts,
        shape.er - shape.r_ear,
        shape.et + shape.r_ear,
        shape.r_ear,
        -FRAC_PI_2,
        0.,
        STEPS,
    );

    // Concave fillet from ear right flank onto panel top edge and top-right corner.
    if shape.r_fr > 0. {
        push_arc(
            &mut pts,
            shape.er + shape.r_fr,
            pt - shape.r_fr,
            shape.r_fr,
            PI,
            FRAC_PI_2,
            STEPS,
        );
    } else if shape.right_gap > 0. {
        pts.push([shape.er, pt]);
    }
    if r_tr > 0. {
        push_arc(&mut pts, pr - r_tr, pt + r_tr, r_tr, -FRAC_PI_2, 0., STEPS);
    } else if shape.right_gap > 0. {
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
    use gpui::{Context, Render, TestAppContext, Window};

    #[test]
    fn test_tab_inactive_tab_pressure_each_call_isolated_and_resting()
    -> Result<(), Box<dyn std::error::Error>> {
        let tokens = Tokens::default();
        let (_first_pressure, first_press) = inactive_tab_pressure(&tokens);
        let (_second_pressure, second_press) = inactive_tab_pressure(&tokens);
        assert!(!Rc::ptr_eq(&first_press, &second_press));
        assert_eq!(first_press.get().amount, 0.);
        assert_eq!(second_press.get().amount, 0.);
        Ok(())
    }

    #[test]
    fn test_tab_style_flat_selected_face_default_and_builder() {
        assert!(!TabStyle::default().flat_selected_face);
        assert!(!TabStyle::from_tokens(&Tokens::default()).flat_selected_face);
        assert!(
            TabStyle::default()
                .with_flat_selected_face(true)
                .flat_selected_face
        );
        assert!(
            !TabStyle::default()
                .with_flat_selected_face(true)
                .with_flat_selected_face(false)
                .flat_selected_face
        );
    }

    #[test]
    fn test_tab_style_embedded_surface_blend_moves_toward_surface_preserving_alpha()
    -> Result<(), Box<dyn std::error::Error>> {
        let face = Color::new(0x10, 0x20, 0x30, 0x80);
        let surface = Color::from_rgb(0xF0, 0xF0, 0xF0);
        let blended = TabStyle::default()
            .with_selected_face(face)
            .with_embedded_surface_blend(surface);
        assert_eq!(blended.selected_face.alpha, face.alpha);
        assert_ne!(blended.selected_face, face);
        assert_ne!(blended.selected_face, surface);
        for (blended_channel, from, to) in [
            (blended.selected_face.red, face.red, surface.red),
            (blended.selected_face.green, face.green, surface.green),
            (blended.selected_face.blue, face.blue, surface.blue),
        ] {
            assert!(
                blended_channel > from && blended_channel < to,
                "channel {blended_channel} should move from {from} toward {to}"
            );
        }
        // The blend is a partial step, not a full replacement: with the
        // default ratio the result stays closer to the original face.
        let distance = |color: Color| -> i32 {
            i32::from(color.red) - i32::from(face.red) + i32::from(color.green)
                - i32::from(face.green)
                + i32::from(color.blue)
                - i32::from(face.blue)
        };
        assert!(distance(blended.selected_face).abs() < distance(surface).abs());
        Ok(())
    }

    #[test]
    fn test_tab_style_from_tokens_and_dark_terminal_customization() {
        let tokens = Tokens::default();
        let default_style = TabStyle::from_tokens(&tokens);
        assert_eq!(default_style.selected_face, tokens.river_slate.face);
        assert_eq!(default_style.selected_ink, tokens.accent_ink);
        assert_eq!(
            default_style.inactive_face,
            tokens.river_slate.inactive_face
        );
        assert_eq!(default_style.inactive_ink, tokens.river_slate.inactive_ink);
        assert_eq!(
            default_style.inactive_edge,
            tokens.river_slate.inactive_border
        );
        assert_ne!(default_style.inactive_edge, default_style.selected_edge);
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
    fn test_tab_close_group_accent_wash_keeps_accent_ink_readable() {
        let tokens = Tokens::default();
        for amount in [0.16, 0.28] {
            let wash = Color::white().mix(tokens.accent, amount);
            assert!(
                tokens.accent_ink.contrast_ratio(wash) >= crate::core::theme::MIN_TEXT_CONTRAST,
                "accent wash {amount} must keep accent ink readable"
            );
        }
    }

    #[test]
    fn test_tab_close_focus_contrast_light_and_dark() {
        let light = Tokens::default();
        let dark = Tokens::new(
            crate::theme::Meniscus::default(),
            Preferences {
                dark: true,
                ..Preferences::default()
            },
        );
        let hc = Tokens::new(
            crate::theme::Meniscus::default(),
            Preferences {
                high_contrast: true,
                ..Preferences::default()
            },
        );
        for (name, tokens) in [("light", &light), ("dark", &dark), ("high_contrast", &hc)] {
            let style = TabStyle::from_tokens(tokens);
            let focus_bg = if tokens.preferences().high_contrast {
                tokens.selection.fill
            } else {
                style.selected_face.mix(tokens.focus.color, 0.16)
            };
            let colors = resolve_close_button_colors(
                style.selected_face,
                style.selected_ink,
                None,
                style.close_hover,
                focus_bg,
                tokens,
            );
            let hover_surface = if colors.hover_bg.alpha < 255 {
                colors.hover_bg.over(style.selected_face)
            } else {
                colors.hover_bg
            };
            let focus_surface = if colors.focus_bg.alpha < 255 {
                colors.focus_bg.over(style.selected_face)
            } else {
                colors.focus_bg
            };
            assert!(
                colors.hover_ink.contrast_ratio(hover_surface)
                    >= crate::core::theme::MIN_TEXT_CONTRAST,
                "{name} hover close ink contrast must meet MIN_TEXT_CONTRAST"
            );
            assert!(
                colors.focus_ink.contrast_ratio(focus_surface)
                    >= crate::core::theme::MIN_TEXT_CONTRAST,
                "{name} focus close ink contrast must meet MIN_TEXT_CONTRAST"
            );
        }
    }

    #[test]
    fn test_tab_close_focus_preserves_contrast_with_light_hover_on_dark_tab() {
        let tokens = Tokens::new(
            crate::theme::Meniscus::default(),
            Preferences {
                dark: true,
                ..Preferences::default()
            },
        );
        let dark_face = Color::from_rgb(0x24, 0x24, 0x24);
        let light_ink = Color::from_rgb(0xE4, 0xE4, 0xE0);
        let white = Color::white();
        let colors = resolve_close_button_colors(dark_face, light_ink, None, white, white, &tokens);
        assert!(
            colors.hover_ink.contrast_ratio(white) >= crate::core::theme::MIN_TEXT_CONTRAST,
            "light hover fill on dark tab must flip glyph ink to dark contrasting color"
        );
        assert!(
            colors.focus_ink.contrast_ratio(white) >= crate::core::theme::MIN_TEXT_CONTRAST,
            "light focus fill on dark tab must flip glyph ink to dark contrasting color"
        );
    }

    #[test]
    fn test_tab_close_transparent_face_keeps_base_ink_and_group_rest_contrast() {
        let dark = Tokens::new(
            crate::theme::Meniscus::default(),
            Preferences {
                dark: true,
                ..Preferences::default()
            },
        );
        let transparent_face = Color::new(0, 0, 0, 0);
        let faint_light_tint = Color::new(255, 255, 255, 20);
        let light_ink = Color::from_rgb(0xE4, 0xE4, 0xE0);
        let colors = resolve_close_button_colors(
            transparent_face,
            light_ink,
            None,
            faint_light_tint,
            faint_light_tint,
            &dark,
        );
        assert_eq!(
            colors.hover_ink, light_ink,
            "faint tint over transparent face must not invert ink using raw RGB"
        );
        assert_eq!(colors.focus_ink, light_ink);

        let bright_rest = Color::white().mix(dark.accent, 0.16);
        let group = resolve_close_button_colors(
            Color::from_rgb(0x20, 0x26, 0x2B),
            light_ink,
            Some(bright_rest),
            bright_rest,
            bright_rest,
            &dark,
        );
        assert!(
            group.rest_ink.contrast_ratio(bright_rest) >= crate::core::theme::MIN_TEXT_CONTRAST,
            "group close rest ink must contrast with its light accent wash"
        );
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
            fn render(
                &mut self,
                window: &mut Window,
                cx: &mut gpui::Context<Self>,
            ) -> impl IntoElement {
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
                    on_reorder: None,
                    on_cycle: None,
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
                            leading: None,
                            status: None,
                            accessory: None,
                            middle_click_close: false,
                            on_select: Box::new(|_, _, _| {}),
                            on_close: Some(Box::new(|_, _, _| {})),
                            close_label: "Close Terminal".into(),
                        },
                        TabPane {
                            id: "build".into(),
                            label: "Build output".into(),
                            icon: None,
                            leading: None,
                            status: None,
                            accessory: None,
                            middle_click_close: false,
                            on_select: Box::new(|_, _, _| {}),
                            on_close: Some(Box::new(|_, _, _| {})),
                            close_label: "Close Build".into(),
                        },
                    ],
                    active_pane: 0,
                    reveal: Some(self.reveal.clone()),
                    on_reveal_change: None,
                    on_reorder: None,
                    on_cycle: None,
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
                        0,
                        None,
                        |_, _, _| {},
                        div().p_4().child("Panel"),
                        style,
                        &tokens,
                        window,
                        cx,
                    ))
            }
        }
        let reveal = GroupedTabReveal::default();
        let view_reveal = reveal.clone();
        let mut cx = gpui::HeadlessAppContext::with_platform(
            std::sync::Arc::new(gpui::NoopTextSystem::new()),
            std::sync::Arc::new(crate::icons::Assets),
            || Ok(None),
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
    fn test_tab_hover_polygons_use_clamped_rounded_corners() {
        let points = rounded_top_points(80., 32., 10., 10.);
        for [x, y] in &points {
            assert!(x.is_finite() && y.is_finite());
            assert!((0. ..=80.).contains(x), "x={x} outside tab width");
            assert!((0. ..=32.).contains(y), "y={y} outside tab height");
        }
        let clamped = rounded_top_points(12., 8., 100., 0.);
        for [x, y] in &clamped {
            assert!((0. ..=12.).contains(x));
            assert!((0. ..=8.).contains(y));
        }
        // A square corner keeps the exact corner point instead of rounding it.
        assert!(clamped.iter().any(|&[x, y]| x == 12. && y == 0.));
    }

    #[test]
    fn test_tab_active_ear_hover_polygon_stays_within_panel_and_ear() {
        let panel = Bounds::new(point(px(0.), px(30.)), size(px(592.), px(120.)));
        for ear in [
            Bounds::new(point(px(0.), px(0.)), size(px(120.), px(30.))),
            Bounds::new(point(px(140.), px(0.)), size(px(140.), px(30.))),
            Bounds::new(point(px(472.), px(0.)), size(px(120.), px(30.))),
            Bounds::new(point(px(8.), px(0.)), size(px(18.), px(30.))),
        ] {
            let pts = ear_hover_polygon(panel, ear, 10., 16., 6.);
            assert!(!pts.is_empty());
            let min_x = f32::from(panel.left());
            let max_x = f32::from(panel.right());
            let min_y = f32::from(ear.top());
            let max_y = f32::from(panel.top());
            for [x, y] in pts {
                assert!(x.is_finite() && y.is_finite());
                assert!((min_x..=max_x).contains(&x), "x={x} outside panel");
                assert!((min_y..=max_y).contains(&y), "y={y} outside ear");
            }
        }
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

    #[test]
    fn test_tab_folder_unified_sheet_fill_applies_gradient_and_hover_together() {
        let slate = meniscus_core::theme::RiverSlate::for_dark(true);
        let dark_terminal = Color::new(0x24, 0x24, 0x24, 0xff);
        let (dark_top, dark_bottom) = stone_gradient(dark_terminal, &slate);
        let accent = Color::new(0x4a, 0x90, 0xe2, 0xff);
        let dark_hover = to_rgba(dark_terminal.mix(accent, 0.06).mix(Color::white(), 0.05));

        let idle_bg = unified_sheet_fill(dark_top, dark_bottom, dark_hover, false, false);
        assert_eq!(
            idle_bg,
            gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(dark_top, 0.),
                gpui::linear_color_stop(dark_bottom, 1.),
            )
        );
        let hover_bg = unified_sheet_fill(dark_top, dark_bottom, dark_hover, true, false);
        assert_eq!(hover_bg, dark_hover.into());
        let hc_bg = unified_sheet_fill(dark_top, dark_bottom, dark_hover, true, true);
        assert_eq!(hc_bg, dark_top.into());
    }

    #[test]
    fn test_tab_folder_outer_style_fills_block_parent() {
        // FolderTabsElement must fill height even under a plain block div:
        // relative(1.) min_size/basis, not px(0.).
        let style = folder_outer_style();
        assert_eq!(style.flex_direction, FlexDirection::Column);
        assert_eq!(style.min_size.height, relative(1.).into());
    }

    #[test]
    fn test_tab_folder_outer_style_grows_to_fill_parent() {
        let style = folder_outer_style();
        assert_eq!(style.display, Display::Flex);
        assert_eq!(style.flex_direction, FlexDirection::Column);
        assert_eq!(style.flex_grow, 1.);
        assert_eq!(style.flex_shrink, 1.);
        assert_eq!(style.min_size.height, relative(1.).into());
        assert_eq!(style.flex_basis, relative(1.).into());
    }

    #[gpui::test]
    fn test_tab_folder_chrome_routes_to_active_effect_layer(cx: &mut TestAppContext) {
        struct FolderView {
            split: bool,
        }

        impl Render for FolderView {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                window.set_compositor_layer_split(if self.split {
                    gpui::CompositorLayerSplit::OVERLAY
                } else {
                    gpui::CompositorLayerSplit::default()
                });
                let tokens: &'static Tokens = Box::leak(Box::new(Tokens::default()));
                let entry = TabFolderEntry {
                    id: "folder-tab".into(),
                    label: "Tab".into(),
                    content: div().child("Body").into_any_element(),
                    on_select: Box::new(|_, _, _| {}),
                    on_close: None,
                    close_label: "Close Tab".into(),
                    panes: Vec::new(),
                    active_pane: 0,
                    reveal: None,
                    on_reveal_change: None,
                    on_reorder: None,
                    on_cycle: None,
                };
                tab_folder_styled(
                    "folder",
                    vec![entry],
                    0,
                    None,
                    |_, _, _| {},
                    div()
                        .child("Panel")
                        .child(div().h(gpui::px(12.)).bg(gpui::red())),
                    TabStyle::from_tokens(tokens),
                    tokens,
                    window,
                    cx,
                )
            }
        }

        let split = cx.add_window(|_, _| FolderView { split: true });
        let result = split.update(cx, |_, window, _| {
            assert!(
                !window.painted_overlay_quads().is_empty(),
                "folder sheet chrome should paint on the overlay layer"
            );
        });
        assert!(result.is_ok(), "window update should succeed");

        let unsplit = cx.add_window(|_, _| FolderView { split: false });
        let result = unsplit.update(cx, |_, window, _| {
            assert!(window.painted_overlay_quads().is_empty());
            assert!(!window.painted_quads().is_empty());
        });
        assert!(result.is_ok(), "window update should succeed");
    }
}
