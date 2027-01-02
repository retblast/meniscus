//! Meniscus material rendering.
//!
//! Pure state-to-style mapping plus GPUI elements for paper, ambient glass,
//! utility glass, frost, droplet, and button controls. Interaction states
//! (resting, hovered, focused, selected, pressed, disabled) are resolved to
//! colors by pure functions so they can be tested without a display. The
//! shapes that say what a control does are in `controls`.
//!
//! Transparency is decoration, never structure. Reduced-transparency,
//! high-contrast, and power-saving preferences resolve to solid colors while
//! keeping the same layout.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Background, Bounds, BoxShadow, ClickEvent, Corners, Div, ElementId,
    IntoElement, PathBuilder, Pixels, Point, RenderImage, Rgba, Role, SharedString, Size, Stateful,
    Window, WindowBackgroundAppearance, canvas, div, linear_color_stop, linear_gradient, point,
    prelude::*, px,
};

use crate::theme::depth::{self, Card};
use crate::theme::materials_v5::{InkPolarity, adaptive_scrim_enabled, apply_adaptive_scrim_alpha};
use crate::theme::meniscus::{Rim, Shadow};
use crate::theme::optics::{
    normalize_cursor_light, reveal_soft_edge_shadows, sea_glass_edge, sea_glass_fill,
    sea_glass_rim_band, sea_glass_veil_for, soft_edge_reveal_for_light, soft_light_alpha,
    soft_light_reach,
};
use crate::theme::tokens::{SelectionToken, Shape};
use crate::theme::{
    Color, ControlState, MaterialType, Opacity, RiverSlate, SeaGlassMaterial, Tokens, controls,
    pebble,
};

/// Use the installed suite roles, or the system UI font before initialization.
pub fn ui_font(cx: &gpui::App) -> gpui::Font {
    let mut font = cx.try_global::<crate::fonts::Families>().map_or_else(
        || gpui::font(".SystemUIFont"),
        crate::fonts::Families::interface_font,
    );
    font.features = tabular_numbers();
    font
}

/// Standard body text size for chrome surfaces, in logical pixels.
pub const BODY_SIZE: f32 = 13.;

pub fn tabular_numbers() -> gpui::FontFeatures {
    static FEATURES: std::sync::LazyLock<gpui::FontFeatures> = std::sync::LazyLock::new(|| {
        gpui::FontFeatures::new([(gpui::FontFeatureTag::expect_valid(*b"tnum"), 1)])
    });
    FEATURES.clone()
}

/// Convert a theme `Color` into a GPUI `Rgba` (0..1 components).
pub fn to_rgba(color: Color) -> Rgba {
    Rgba {
        r: color.red as f32 / 255.0,
        g: color.green as f32 / 255.0,
        b: color.blue as f32 / 255.0,
        a: color.alpha as f32 / 255.0,
    }
}

/// Convert a GPUI `Rgba` back into a theme `Color`.
///
/// Public so consumers can compare resolved render colours with tokens.
pub fn to_color(rgba: Rgba) -> Color {
    Color::from_rgba(rgba.r, rgba.g, rgba.b, rgba.a)
}

/// Linearly blend `base` toward `target` by `factor` (0..1).
pub fn blend_toward(base: Rgba, target: Rgba, factor: f32) -> Rgba {
    Rgba {
        r: base.r + (target.r - base.r) * factor,
        g: base.g + (target.g - base.g) * factor,
        b: base.b + (target.b - base.b) * factor,
        a: base.a + (target.a - base.a) * factor,
    }
}

/// Pure resolution of a control's colors for a given interaction state and
/// material. Returns (background, optional border, text).
///
/// The tokens already hold each material's fill for the preferences, solid
/// or translucent and raised for contrast, so this only applies the state.
///
/// A selection is the hug on any material: its fill, its accent border, and
/// the accent ink. Keyboard focus changes no colour here. It is the ring
/// that [`controls::focus_ring`] draws outside the control.
pub fn resolve_style(
    state: ControlState,
    kind: MaterialType,
    tokens: &Tokens,
) -> (Rgba, Option<Rgba>, Rgba) {
    if state == ControlState::Selected {
        let SelectionToken { fill, border, text } = tokens.selection;
        let border = if tokens.preferences().high_contrast {
            tokens.accent_ink
        } else {
            border
        };
        return (to_rgba(fill), Some(to_rgba(border)), to_rgba(text));
    }
    let base = tokens.material(kind);
    let background = state.fill(base.background, tokens.accent);
    let border = if tokens.preferences().high_contrast {
        Some(if kind == MaterialType::Droplet {
            tokens.accent_ink
        } else {
            tokens.fallbacks.edge
        })
    } else {
        base.border
    };
    let text = if state == ControlState::Disabled {
        base.text.mix(Color::white(), 0.35)
    } else {
        base.text
    };
    (to_rgba(background), border.map(to_rgba), to_rgba(text))
}

/// Corner radius for a material.
pub fn radius(kind: MaterialType, tokens: &Tokens) -> f32 {
    match tokens.material(kind).shape {
        Shape::Rounded => tokens.material(kind).radius,
        Shape::Pill => 9999.0,
    }
}

/// Theme-tuned top-to-bottom stone tonal gradient for River Slate faces.
pub(crate) fn stone_gradient(face: Color, slate: &RiverSlate) -> (Rgba, Rgba) {
    (
        to_rgba(slate.gradient_top(face)),
        to_rgba(slate.gradient_bottom(face)),
    )
}

/// Cached deterministic mineral grain tile for River Slate surfaces.
///
/// The light tile darkens subtly (multiply-like mineral speckle); the dark
/// tile adds faint light/dark micro-variation to break up gradient banding.
fn river_slate_grain_image(dark: bool) -> Option<Arc<RenderImage>> {
    use std::sync::OnceLock;
    static LIGHT: OnceLock<Option<Arc<RenderImage>>> = OnceLock::new();
    static DARK: OnceLock<Option<Arc<RenderImage>>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        const SIZE: u32 = 160;
        let preset = RiverSlate::for_dark(dark);
        let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        let mut seed: u32 = 0x51a7e;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed as f32 / 4_294_967_296.0
        };
        for _ in 0..(SIZE * SIZE) {
            let n = next() * 0.65 + next() * 0.35;
            if dark {
                let is_light = n > 0.5;
                let value = if is_light { 0xFF } else { 0x00 };
                let strength = (n - 0.5).abs() * 2.0;
                let alpha = (strength * preset.grain_intensity * 255.0).round() as u8;
                pixels.extend_from_slice(&[value, value, value, alpha]);
            } else {
                // Monochrome cool slate speckle for light mode (BGRA for #1B262C).
                let alpha = ((1.0 - n) * preset.grain_intensity * 255.0).round() as u8;
                pixels.extend_from_slice(&[0x2C, 0x26, 0x1B, alpha]);
            }
        }
        image::RgbaImage::from_raw(SIZE, SIZE, pixels)
            .map(|img| Arc::new(RenderImage::new(vec![image::Frame::new(img)])))
    })
    .clone()
}

/// Paint the honed River Slate interior: cached mineral grain, broad matte
/// grazing sheen, opposite-side falloff and two-sided chamfer bevels.
///
/// Solid fallbacks (`high_contrast`) keep the plain flat card; `power_saver`
/// skips the mineral grain tile while preserving the calm gradient and bevel.
pub(crate) fn river_slate_surface_layer(
    corner_radius: f32,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let slate = tokens.river_slate;
    let dark = tokens.preferences().dark;
    let high_contrast = tokens.preferences().high_contrast;
    let power_saver = tokens.preferences().power_saver;
    div()
        .absolute()
        .inset_0()
        .size_full()
        .rounded(px(corner_radius))
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    if high_contrast {
                        return;
                    }
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    if w <= 0. || h <= 0. {
                        return;
                    }
                    let corner =
                        px(corner_radius).min(bounds.size.width.min(bounds.size.height) / 2.);
                    if !power_saver
                        && slate.grain_intensity > 0.
                        && let Some(tile) = river_slate_grain_image(dark)
                    {
                        const TILE: f32 = 160.0;
                        let cols = (w / TILE).ceil() as i32;
                        let rows = (h / TILE).ceil() as i32;
                        let clip = gpui::ContentMask { bounds };
                        window.with_content_mask(Some(clip), |window| {
                            for row in 0..rows {
                                for col in 0..cols {
                                    let tile_bounds = Bounds {
                                        origin: point(
                                            bounds.origin.x + px(col as f32 * TILE),
                                            bounds.origin.y + px(row as f32 * TILE),
                                        ),
                                        size: gpui::size(px(TILE), px(TILE)),
                                    };
                                    let _ = window.paint_image(
                                        tile_bounds,
                                        tile_bounds,
                                        Corners::default(),
                                        tile.clone(),
                                        0,
                                        false,
                                    );
                                }
                            }
                        });
                    }
                    // Broad matte top-left grazing sheen. The vertical stone
                    // gradient carries the bottom darkening without an extra
                    // low-alpha dark radial gradient that can band in 8-bit.
                    let sheen_alpha = if dark {
                        (1.0 - slate.surface_roughness) * 0.30 + 0.03
                    } else {
                        (1.0 - slate.surface_roughness) * 0.40 + 0.08
                    };
                    paint_soft_light(
                        window,
                        bounds,
                        f32::from(corner),
                        SEA_GLASS_REST_LIGHT,
                        [w * 0.78, h * 0.66],
                        Rgba {
                            a: sheen_alpha,
                            ..to_rgba(Color::white())
                        },
                    );
                },
            )
            .size_full(),
        )
}

/// Opaque River Slate card for sustained reading or typing. Meniscus §2.2.
pub fn paper_card(tokens: &Tokens) -> Div {
    let paper = tokens.meniscus().paper;
    let prefs = tokens.preferences();
    let slate = tokens.river_slate;
    let (fill, edge, ink) = resolve_style(ControlState::Resting, MaterialType::Paper, tokens);
    let (top, bottom) = stone_gradient(slate.face, &slate);
    let corner = radius(MaterialType::Paper, tokens);
    let mut shadows = vec![
        controls::shadow_layer(paper.shadow.key),
        controls::shadow_layer(paper.shadow.contact),
    ];
    if !prefs.high_contrast {
        shadows.push(BoxShadow {
            color: to_rgba(slate.chamfer_light()).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        });
        shadows.push(BoxShadow {
            color: to_rgba(slate.chamfer_shade()).into(),
            offset: point(px(0.), px(-1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        });
    }
    div()
        .relative()
        .when(prefs.high_contrast, |card| card.bg(fill))
        .when(!prefs.high_contrast, |card| {
            card.bg(linear_gradient(
                180.,
                linear_color_stop(top, 0.),
                linear_color_stop(bottom, 1.),
            ))
            .child(river_slate_surface_layer(corner, tokens))
        })
        .border_1()
        .border_color(edge.unwrap_or_else(|| to_rgba(slate.border)))
        .rounded(px(corner))
        .shadow(shadows)
        .text_color(ink)
}

type ProjectiveHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Builder for a Utility/bar projective control face.
///
/// The face is a rounded Pebble that shares the sea-glass fill, hover and
/// press faces, pointer light and high-contrast edge with every other Pebble.
/// It does not install press physics until [`finish_projective_control`] (or
/// [`projective_control_pressed`]) builds it with `pebble::attach_face`.
pub struct ProjectiveControl {
    id: ElementId,
    state: ControlState,
    label: Option<SharedString>,
    aria_selected: Option<bool>,
    role: Option<Role>,
    full_width: bool,
    gap: Option<Pixels>,
    text_sm: bool,
    interactive: bool,
    children: Vec<AnyElement>,
    on_click: Option<ProjectiveHandler>,
}

/// Start a Utility/bar projective control builder. Call
/// [`finish_projective_control`] after adding content.
///
/// ```ignore
/// let control = materials::projective_control("volume", tokens, ControlState::Resting)
///     .child("Volume");
/// let control = materials::finish_projective_control(control, tokens);
/// ```
pub fn projective_control(
    id: impl Into<gpui::ElementId>,
    _tokens: &Tokens,
    state: ControlState,
) -> ProjectiveControl {
    ProjectiveControl {
        id: id.into(),
        state,
        label: None,
        aria_selected: None,
        role: None,
        full_width: false,
        gap: None,
        text_sm: false,
        interactive: true,
        children: Vec::new(),
        on_click: None,
    }
}

impl ProjectiveControl {
    /// Set whether the control accepts pointer/keyboard interaction.
    ///
    /// Defaults to `true` so callers attaching `.on_click` after building keep
    /// working. Passive controls can set `false` to skip the default
    /// `Role::Button`, focus stop, hover mark, and press tilt while blocking
    /// presses from depressing the panel behind them.
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Set the accessible label.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the accessible selected state.
    pub fn aria_selected(mut self, selected: bool) -> Self {
        self.aria_selected = Some(selected);
        self
    }

    /// Override the accessible role.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Fill the available width.
    pub fn w_full(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Set the gap between children.
    pub fn gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.gap = Some(gap.into());
        self
    }

    /// Use a compact 4 px gap.
    pub fn gap_1(self) -> Self {
        self.gap(px(4.))
    }

    /// Use an 8 px gap.
    pub fn gap_2(self) -> Self {
        self.gap(px(8.))
    }

    /// Use the compact 12 px control text size.
    pub fn text_sm(mut self) -> Self {
        self.text_sm = true;
        self
    }

    /// Add one child.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    /// Add several children.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Click activation handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Apply builder changes conditionally.
    pub fn when(self, condition: bool, then: impl FnOnce(Self) -> Self) -> Self {
        if condition { then(self) } else { self }
    }

    /// Apply builder changes when a value is present.
    pub fn when_some<T>(self, value: Option<T>, then: impl FnOnce(Self, T) -> Self) -> Self {
        if let Some(value) = value {
            then(self, value)
        } else {
            self
        }
    }

    fn build(self, tokens: &Tokens) -> Stateful<Div> {
        let ProjectiveControl {
            id,
            state,
            label,
            aria_selected,
            role,
            full_width,
            gap,
            text_sm,
            interactive,
            children,
            on_click,
        } = self;
        let selected = state == ControlState::Selected;
        let enabled = state != ControlState::Disabled;
        let interactive = enabled && interactive;
        let bar = tokens.draws_on_bar();
        let shape = if bar || selected {
            pebble::Shape::Chip
        } else {
            pebble::Shape::Rounded
        };
        let radius = shape.radius(tokens);
        let (background, _, ink) = resolve_style(state, MaterialType::Utility, tokens);
        let fill = (enabled && !selected && !bar).then(|| to_color(background));
        let style = pebble::Style {
            fill,
            ink: Some(to_color(ink)),
            shape,
            press_tint: true,
        };
        let resolved_role = role.or_else(|| interactive.then_some(Role::Button));
        let mut base = div()
            .id(id)
            .when_some(resolved_role, |control, role| control.role(role))
            .relative()
            .when(full_width, |control| control.w_full())
            .min_h(px(tokens.controls.target))
            .flex()
            .items_stretch()
            .flex_shrink_0()
            .rounded(px(radius))
            .text_color(ink)
            .text_size(px(if !text_sm && bar { 13. } else { 12. }))
            .when(selected, |control| {
                control.font_weight(gpui::FontWeight::SEMIBOLD)
            })
            .when_some(label, |control, label| control.aria_label(label))
            .when_some(aria_selected, |control, selected| {
                control.aria_selected(selected)
            });
        if interactive {
            base = base
                .focusable()
                .tab_index(0)
                .hover(|style| style.text_bg(pebble::HOVER_MARK));
        }
        let control = pebble::attach_face(base, radius, tokens, interactive, move |layer| {
            div()
                .relative()
                .when(full_width, |inner| inner.w_full())
                .min_h(px(tokens.controls.target))
                .px_2()
                .flex()
                .items_center()
                .when_some(gap, |inner, gap| inner.gap(gap))
                .rounded(px(radius))
                .child(pebble::face_layer(
                    Some(selected),
                    enabled,
                    style,
                    radius,
                    tokens,
                ))
                .when_some(layer, |inner, layer| inner.child(layer))
                .children(children)
                .into_any_element()
        });
        if interactive {
            let control = controls::focus_ring(control, radius, tokens);
            if let Some(handler) = on_click {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            } else {
                control
            }
        } else if enabled {
            controls::block_panel_press(control)
        } else {
            controls::block_panel_press(control.opacity(0.5))
        }
    }
}

/// Finish a composed [`projective_control`] with the shared
/// `pebble::attach_face` outer-hit-target + inner-projected-face tilt wrapper.
/// The returned element preserves layout, focus and hit testing.
pub fn finish_projective_control(
    control: ProjectiveControl,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    control.build(tokens)
}

/// Build one complete pressed Utility control with `content` already placed
/// inside the subtree.
///
/// This is the preferred composed helper: it returns an element that already
/// carries the shared `pebble::attach_face` tilt wrapper, so callers cannot
/// forget the second step. Disabled controls keep their block-panel-press
/// guard and do not tilt.
pub fn projective_control_pressed(
    id: impl Into<gpui::ElementId>,
    tokens: &Tokens,
    state: ControlState,
    content: impl IntoElement + 'static,
) -> AnyElement {
    finish_projective_control(projective_control(id, tokens, state).child(content), tokens)
        .into_any_element()
}

/// Which border edges `ambient_chrome_configured` draws.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChromeEdges {
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
}

impl ChromeEdges {
    pub const ALL: Self = Self {
        top: true,
        right: true,
        bottom: true,
        left: true,
    };

    pub const NONE: Self = Self {
        top: false,
        right: false,
        bottom: false,
        left: false,
    };

    pub const BOTTOM: Self = Self {
        top: false,
        right: false,
        bottom: true,
        left: false,
    };

    pub const TOP: Self = Self {
        top: true,
        right: false,
        bottom: false,
        left: false,
    };

    /// Returns `true` when at least one border edge is enabled.
    pub const fn any(self) -> bool {
        self.top || self.right || self.bottom || self.left
    }

    /// Returns `true` when all four border edges are enabled.
    pub const fn is_all(self) -> bool {
        self.top && self.right && self.bottom && self.left
    }
}

/// Configuration for [`ambient_chrome_configured`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AmbientChromeOptions {
    pub edges: ChromeEdges,
    pub paint_fill: bool,
    pub emit_glass_hint: bool,
}

impl Default for AmbientChromeOptions {
    fn default() -> Self {
        Self {
            edges: ChromeEdges::ALL,
            paint_fill: true,
            emit_glass_hint: true,
        }
    }
}

impl AmbientChromeOptions {
    /// Bottom hairline only, with fill and compositor glass hint enabled.
    pub const fn bottom_edge() -> Self {
        Self {
            edges: ChromeEdges::BOTTOM,
            paint_fill: true,
            emit_glass_hint: true,
        }
    }

    /// Override which border edges are drawn.
    pub const fn with_edges(mut self, edges: ChromeEdges) -> Self {
        self.edges = edges;
        self
    }

    /// Toggle whether the sea-glass surface fill layer is painted.
    pub const fn with_fill(mut self, paint_fill: bool) -> Self {
        self.paint_fill = paint_fill;
        self
    }

    /// Toggle whether the compositor glass surface hint is emitted.
    pub const fn with_glass_hint(mut self, emit_glass_hint: bool) -> Self {
        self.emit_glass_hint = emit_glass_hint;
        self
    }
}

/// Ambient glass chrome wrapper for a bar or persistent surface.
///
/// The wrapper paints the resolved ambient fill, edge and ink and records its
/// compositor glass region automatically. The host still owns the window or
/// layer surface lifecycle.
pub fn ambient_chrome(content: impl IntoElement, radius: f32, tokens: &Tokens) -> gpui::Div {
    ambient_chrome_with_id("ambient-chrome", content, radius, tokens)
}

/// Ambient chrome with a caller-supplied scoped id for its surface layer.
pub fn ambient_chrome_with_id(
    id: impl Into<SharedString>,
    content: impl IntoElement,
    radius: f32,
    tokens: &Tokens,
) -> gpui::Div {
    ambient_chrome_configured(id, content, radius, AmbientChromeOptions::default(), tokens)
}

/// Ambient chrome with configurable border edges, fill layer, and glass hint.
pub fn ambient_chrome_configured(
    id: impl Into<SharedString>,
    content: impl IntoElement,
    radius: f32,
    options: AmbientChromeOptions,
    tokens: &Tokens,
) -> gpui::Div {
    let (fill, edge, ink) = resolve_style(ControlState::Resting, MaterialType::Ambient, tokens);
    let border = if tokens.preferences().high_contrast {
        to_rgba(tokens.fallbacks.edge)
    } else {
        edge.unwrap_or_else(|| to_rgba(tokens.hairline))
    };
    let edges = options.edges;
    let mut shell = div().relative().rounded(px(radius)).text_color(ink);
    if edges.is_all() {
        shell = shell.border_1();
    } else {
        shell = shell
            .when(edges.top, |d| d.border_t_1())
            .when(edges.right, |d| d.border_r_1())
            .when(edges.bottom, |d| d.border_b_1())
            .when(edges.left, |d| d.border_l_1());
    }
    if edges.any() {
        shell = shell.border_color(border);
    }
    if options.paint_fill {
        shell = shell.child(sea_glass_surface_layer_with_id(
            id.into(),
            fill,
            radius,
            tokens,
        ));
    }
    if options.emit_glass_hint {
        shell = shell.child(super::compositor::surface_hint(
            radius,
            super::SurfaceTag::Glass,
            tokens.preferences(),
        ));
    }
    shell.child(content)
}

/// Ambient chrome with only the bottom border edge enabled.
pub fn ambient_chrome_bottom_edge(
    id: impl Into<SharedString>,
    content: impl IntoElement,
    radius: f32,
    tokens: &Tokens,
) -> gpui::Div {
    ambient_chrome_configured(
        id,
        content,
        radius,
        AmbientChromeOptions::bottom_edge(),
        tokens,
    )
}

/// The resting light direction shared by every sea-glass surface.
pub(crate) const SEA_GLASS_REST_LIGHT: [f32; 2] = [0.30, 0.10];

/// Quantize a light coordinate to 0.02 steps (pointer deadband).
pub(crate) fn quantize_light(value: f32) -> f32 {
    (value / 0.02).round() * 0.02
}

/// Whether a pointer move outside the surface margin should reset the
/// light to rest. Only the first leave resets; once at rest, distant moves
/// are skipped so they cannot cause a refresh storm.
pub(crate) fn sea_glass_leave_should_reset(at_rest: bool) -> bool {
    !at_rest
}

/// The one translucent sea-glass surface texture used by panels, pebbles and
/// wells: sea-glass gradient, soft inset edge absorption, dark-aware veil and
/// the soft top-left highlight.
///
/// Callers draw their own drop shadow first when the surface needs one. Solid
/// fallbacks keep the flattened fill without absorption or highlight.
#[expect(
    clippy::too_many_arguments,
    reason = "bounds, fill, light, material and fallback flags are explicit paint inputs"
)]
pub(crate) fn paint_sea_glass_texture(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    fill: Rgba,
    light: [f32; 2],
    material: &SeaGlassMaterial,
    solid_fallback: bool,
    reduced_motion: bool,
    high_contrast: bool,
) {
    let corner = px(radius).min(bounds.size.width.min(bounds.size.height) / 2.);
    let (top, bottom) = if solid_fallback {
        (fill, fill)
    } else {
        (
            sea_glass_fill(fill, 0., material),
            sea_glass_fill(fill, 1., material),
        )
    };
    let gradient = linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    );
    window.paint_quad(gpui::fill(bounds, gradient).corner_radii(corner));
    if solid_fallback {
        return;
    }
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    if w <= 0. || h <= 0. {
        return;
    }
    let geometry = w.min(h);
    let reveal = soft_edge_reveal_for_light(
        light,
        material,
        w,
        h,
        1.,
        reduced_motion,
        solid_fallback,
        high_contrast,
    );
    window.paint_inset_shadows(
        bounds,
        Corners::all(corner),
        &reveal_soft_edge_shadows(
            super::pebble::soft_edge_shadows(top, material, geometry),
            reveal,
        ),
    );
    let veil = sea_glass_veil_for(fill, material);
    if veil > 0. {
        paint_soft_light(
            window,
            bounds,
            f32::from(corner),
            [0.5, 0.4],
            [w * 0.72, h * 0.85],
            Rgba {
                a: veil,
                ..to_rgba(Color::white())
            },
        );
    }
    let highlight = soft_light_alpha(material);
    if highlight > 0. {
        paint_soft_light(
            window,
            bounds,
            f32::from(corner),
            light,
            soft_light_reach(material, w, h),
            Rgba {
                a: highlight,
                ..to_rgba(Color::white())
            },
        );
    }
}

/// Paint a rounded sea-glass interior with the shared surface texture.
#[expect(
    clippy::too_many_arguments,
    reason = "bounds, fill, light, material and fallback flags are explicit paint inputs"
)]
fn paint_sea_glass_rounded(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    fill: Rgba,
    light: [f32; 2],
    material: &SeaGlassMaterial,
    reduced_motion: bool,
    high_contrast: bool,
) {
    paint_sea_glass_texture(
        window,
        bounds,
        radius,
        fill,
        light,
        material,
        false,
        reduced_motion,
        high_contrast,
    );
}

/// Paint a rounded sea-glass surface: interior density from transmittance,
/// inset Beer-Lambert edge absorption, backlight lift and a subtle frosted
/// veil. Solid fallbacks and high contrast keep the plain flattened fill.
pub(crate) fn sea_glass_surface_layer(
    fill: Rgba,
    radius: f32,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    sea_glass_surface_layer_with_id(
        SharedString::from("sea-glass-surface"),
        fill,
        radius,
        tokens,
    )
}

/// Sea-glass surface layer with a caller-supplied scoped global id.
pub(crate) fn sea_glass_surface_layer_with_id(
    id: SharedString,
    fill: Rgba,
    radius: f32,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let material = tokens.sea_glass;
    let prefs = tokens.preferences();
    let translucent = !tokens.uses_solid_fallbacks() && !prefs.high_contrast;
    let reduced_motion = prefs.reduced_motion;
    let high_contrast = prefs.high_contrast;
    let follow = tokens.motion.durations.micro;
    let settle = tokens.motion.durations.hero;
    canvas(
        move |_, window, _| {
            window.with_global_id(ElementId::Name(id.clone()), |id, window| {
                window.with_element_state(id, |state: Option<SurfaceLight>, _| {
                    let state = state.unwrap_or_default();
                    if reduced_motion || !translucent {
                        state.motion.set(None);
                    }
                    (state.clone(), state)
                })
            })
        },
        move |bounds, light, window, _| {
            if !translucent {
                let corner = px(radius).min(bounds.size.width.min(bounds.size.height) / 2.);
                window.paint_quad(gpui::fill(bounds, fill).corner_radii(corner));
                return;
            }
            if !reduced_motion {
                let tracking = light.clone();
                window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, _| {
                    if phase != gpui::DispatchPhase::Capture {
                        return;
                    }
                    let margin = px(12.);
                    if event.position.x < bounds.left() - margin
                        || event.position.x > bounds.right() + margin
                        || event.position.y < bounds.top() - margin
                        || event.position.y > bounds.bottom() + margin
                    {
                        let at_rest = tracking
                            .motion
                            .get()
                            .is_none_or(|motion| motion.to == SEA_GLASS_REST_LIGHT);
                        if sea_glass_leave_should_reset(at_rest) {
                            tracking.aim_from(
                                SEA_GLASS_REST_LIGHT,
                                SEA_GLASS_REST_LIGHT,
                                settle,
                                window,
                            );
                        }
                        return;
                    }
                    let raw = normalize_cursor_light(
                        [f32::from(bounds.origin.x), f32::from(bounds.origin.y)],
                        [f32::from(bounds.size.width), f32::from(bounds.size.height)],
                        Some([f32::from(event.position.x), f32::from(event.position.y)]),
                        SEA_GLASS_REST_LIGHT,
                    );
                    let target = [quantize_light(raw[0]), quantize_light(raw[1])];
                    let duration = if target == SEA_GLASS_REST_LIGHT {
                        settle
                    } else {
                        follow
                    };
                    tracking.aim_from(SEA_GLASS_REST_LIGHT, target, duration, window);
                });
            }
            let current_light = if reduced_motion {
                SEA_GLASS_REST_LIGHT
            } else {
                light.position_from(SEA_GLASS_REST_LIGHT, window)
            };
            paint_sea_glass_rounded(
                window,
                bounds,
                radius,
                fill,
                current_light,
                &material,
                reduced_motion,
                high_contrast,
            );
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// The bar's chrome background: ambient glass, with preference fallbacks.
/// The bar control face rule.
///
/// A selected face keeps the utility tint and its contrast-checked ink. An
/// idle chip is clear and uses the bar's ambient ink, so it blends into the
/// bar. High contrast keeps the selected outline and idle edge. Returns
/// `(fill, edge, ink)`.
pub fn bar_face(selected: bool, tokens: &Tokens) -> (Rgba, Rgba, Rgba) {
    let high_contrast = tokens.preferences().high_contrast;
    let state = if high_contrast && selected {
        ControlState::Selected
    } else {
        ControlState::Resting
    };
    let (fill, edge, ink) = resolve_style(state, MaterialType::Utility, tokens);
    if high_contrast {
        return (fill, edge.unwrap_or(fill), ink);
    }
    let clear = Rgba { a: 0., ..fill };
    if selected {
        (fill, clear, ink)
    } else {
        (clear, clear, bar_inks(tokens).0)
    }
}

pub fn bar_background(tokens: &Tokens) -> Rgba {
    resolve_style(ControlState::Resting, MaterialType::Ambient, tokens).0
}

/// The bar's hairline bottom edge.
pub fn bar_edge(tokens: &Tokens) -> Rgba {
    if tokens.preferences().high_contrast {
        to_rgba(tokens.fallbacks.edge)
    } else {
        to_rgba(tokens.hairline)
    }
}

/// The accent in use, opaque: accent marks. A control's keyboard focus is
/// [`controls::focus_ring`], and a text input's is [`controls::field`].
pub fn focus_color(tokens: &Tokens) -> Rgba {
    to_rgba(tokens.focus.color)
}

/// The primary and secondary inks on the bar's glass. Each is its designed
/// glass ink where that reads on the glass over what is behind it, and the
/// darkest ink where it does not, so the glass can stay thin.
pub fn bar_inks(tokens: &Tokens) -> (Rgba, Rgba) {
    (to_rgba(tokens.text.glass), to_rgba(tokens.text.glass_2))
}

/// The frost tint and its primary and secondary inks. The tint is raised
/// until the primary ink reads. The secondary ink is the designed one where
/// that reads on the frost, and the primary ink where it does not.
pub fn frost_palette(tokens: &Tokens) -> (Rgba, Rgba, Rgba) {
    (
        to_rgba(tokens.frost.background),
        to_rgba(tokens.colors.ink),
        to_rgba(tokens.text.frost_2),
    )
}

/// The dark frost tint and the light ink on it, for tooltips. The tint is
/// raised until the ink reads over the lightest backdrop. §2.3
pub fn dark_frost_palette(tokens: &Tokens) -> (Rgba, Rgba) {
    (
        to_rgba(tokens.dark_frost.background),
        to_rgba(tokens.dark_frost.text),
    )
}

/// Apply the adaptive scrim boost to `base`, keeping its RGB channels.
///
/// The boost is skipped under reduced transparency, high contrast, and
/// power saver, matching [`adaptive_scrim_enabled`]; the result alpha is
/// clamped to `0..=1` by [`apply_adaptive_scrim_alpha`].
pub fn adaptive_scrim_fill(base: Rgba, scrim_boost: f32, tokens: &Tokens) -> Rgba {
    let prefs = tokens.preferences();
    let enabled = adaptive_scrim_enabled(
        prefs.reduced_transparency,
        prefs.high_contrast,
        prefs.power_saver,
    );
    Rgba {
        a: apply_adaptive_scrim_alpha(base.a, scrim_boost, enabled),
        ..base
    }
}

/// Contrast-safe `(ink, muted)` foreground pair for `polarity`.
///
/// Light polarity reads on dark backdrops: the dark frost's light text,
/// with the muted tone mixed toward the dark frost background. Dark
/// polarity reads on light backdrops: the frost inks, which token
/// resolution already raises until they read on the frost.
///
/// Under high contrast or reduced transparency the translucent materials
/// are replaced by solid fallbacks, so the pair falls back to the solid
/// ink tokens (`colors.ink` / `colors.ink_2` on the light side, and the
/// inverse ink mixed toward `fallbacks.edge` on the dark side) instead of
/// trusting a translucent tint.
pub fn adaptive_ink_pair(polarity: InkPolarity, tokens: &Tokens) -> (Rgba, Rgba) {
    let prefs = tokens.preferences();
    if prefs.high_contrast || prefs.reduced_transparency {
        return match polarity {
            InkPolarity::Light => (
                to_rgba(tokens.colors.ink_inverse),
                to_rgba(tokens.colors.ink_inverse.mix(tokens.fallbacks.edge, 0.35)),
            ),
            InkPolarity::Dark => (to_rgba(tokens.colors.ink), to_rgba(tokens.colors.ink_2)),
        };
    }
    match polarity {
        InkPolarity::Light => (
            to_rgba(tokens.dark_frost.text),
            to_rgba(
                tokens
                    .dark_frost
                    .text
                    .mix(tokens.dark_frost.background, 0.35),
            ),
        ),
        InkPolarity::Dark => {
            let (_, ink, muted) = frost_palette(tokens);
            (ink, muted)
        }
    }
}

/// The two 1 px lines of a rim: the dark one along a surface's edge and the
/// light one just inside it. High contrast draws one solid `edge` instead
/// (§2.4).
pub fn rim_lines(rim: Rim, edge: Color, tokens: &Tokens) -> (Rgba, Option<Rgba>) {
    if tokens.preferences().high_contrast {
        return (to_rgba(edge), None);
    }
    (to_rgba(rim.dark), Some(to_rgba(rim.light)))
}

/// The rim of an outer panel. The reflection gain is relative to the
/// original 22% reflection used by a frost surface.
pub fn panel_rim_lines(rim: Rim, edge: Color, tokens: &Tokens) -> (Rgba, Option<Rgba>) {
    let (dark, light) = rim_lines(rim, edge, tokens);
    let gain = f32::from(tokens.controls.lighting.panel_rim.percent()) / 22.;
    (
        dark,
        light.map(|light| Rgba {
            a: (light.a * gain).min(1.),
            ..light
        }),
    )
}

/// The inner rim catches light from the supplied direction (§4.1).
fn rim_gloss(light: Rgba, dark: Rgba, angle: f32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(light, 0.),
        linear_color_stop(dark, 1.),
    )
}

/// Keep the reflection inside the tint and let the outside line recede (§2.3).
fn soften_rim((dark, light): (Rgba, Rgba)) -> (Rgba, Rgba) {
    (
        Rgba {
            a: dark.a * 0.5,
            ..dark
        },
        Rgba {
            a: light.a * 0.85,
            ..light
        },
    )
}

/// The normalized position of the highlight at the upper-left edge.
const REST_LIGHT: [f32; 2] = [0.15, 0.];

pub(super) fn light_angle([x, y]: [f32; 2]) -> f32 {
    (0.5 - y).atan2(0.5 - x).to_degrees() + 90.
}

#[derive(Clone, Default)]
pub struct SurfaceLight {
    rim_reach: Option<f32>,
    incident: Rc<Cell<Option<IncidentLight>>>,
    motion: Rc<Cell<Option<LightMove>>>,
    visibility: Rc<Cell<Option<(controls::HoverFade, Duration)>>>,
    halo_visibility: Rc<Cell<Option<(controls::HoverFade, Duration)>>>,
}

#[derive(Clone, Copy)]
struct IncidentLight {
    start: Instant,
    aim: [f32; 2],
}

#[derive(Clone, Copy)]
struct LightMove {
    from: [f32; 2],
    to: [f32; 2],
    start: Instant,
    duration: Duration,
}

impl LightMove {
    fn position(self, now: Instant) -> [f32; 2] {
        if self.duration.is_zero() {
            return self.to;
        }
        let t =
            (now.duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32()).min(1.);
        let eased = 1. - (1. - t).powi(3);
        std::array::from_fn(|axis| self.from[axis] + (self.to[axis] - self.from[axis]) * eased)
    }
}

impl SurfaceLight {
    /// Anchor the incoming light once per press, even while the pointer moves.
    pub(super) fn incident(&self, start: Instant, aim: [f32; 2]) -> [f32; 2] {
        if let Some(previous) = self.incident.get()
            && previous.start == start
        {
            return previous.aim;
        }
        self.incident.set(Some(IncidentLight { start, aim }));
        aim
    }

    pub fn with_rim_reach(mut self, reach: f32) -> Self {
        self.rim_reach = Some(reach);
        self
    }

    /// Follow the cursor sampled on the surface's output without taking input.
    pub fn follow_output(
        &self,
        card: Bounds<Pixels>,
        pointer: Option<Point<Pixels>>,
        tokens: &Tokens,
        window: &mut Window,
    ) {
        if tokens.preferences().reduced_motion || tokens.preferences().high_contrast {
            self.motion.set(None);
        } else if let Some(pointer) = pointer {
            self.aim_at(card, pointer, tokens.motion.durations.micro, window);
        } else {
            self.aim(REST_LIGHT, tokens.motion.durations.hero, window);
        }
    }

    /// A passive surface shines only while its output pointer is over it.
    pub fn follow_hover(
        &self,
        card: Bounds<Pixels>,
        pointer: Option<Point<Pixels>>,
        tokens: &Tokens,
        window: &mut Window,
    ) {
        let pointer = pointer.filter(|pointer| card.contains(pointer));
        let duration = if tokens.preferences().reduced_motion {
            tokens.motion.reduced
        } else {
            tokens.motion.durations.micro
        };
        self.set_visible(pointer.is_some(), duration, window);
        self.follow_output(card, pointer, tokens, window);
    }

    fn set_visible(&self, visible: bool, duration: Duration, window: &mut Window) {
        fade_visibility(&self.visibility, visible, duration, window);
    }

    pub(super) fn opacity(&self, window: &mut Window) -> f32 {
        visibility_amount(self.visibility.get(), 1., window)
    }

    fn aim_at(
        &self,
        bounds: Bounds<Pixels>,
        position: Point<Pixels>,
        duration: Duration,
        window: &mut Window,
    ) {
        let offset = position - bounds.origin;
        let x = f32::from(offset.x) / f32::from(bounds.size.width.max(px(1.)));
        let y = f32::from(offset.y) / f32::from(bounds.size.height.max(px(1.)));
        self.aim([x.clamp(0., 1.), y.clamp(0., 1.)], duration, window);
    }

    fn aim(&self, target: [f32; 2], duration: Duration, window: &mut Window) {
        self.aim_from(REST_LIGHT, target, duration, window);
    }

    pub(super) fn aim_from(
        &self,
        rest: [f32; 2],
        target: [f32; 2],
        duration: Duration,
        window: &mut Window,
    ) {
        let now = Instant::now();
        let previous = self.motion.get();
        if previous.map_or(rest, |motion| motion.to) == target {
            return;
        }
        let from = previous.map_or(rest, |motion| motion.position(now));
        self.motion.set(Some(LightMove {
            from,
            to: target,
            start: now,
            duration,
        }));
        window.refresh();
    }

    pub(super) fn position(&self, window: &mut Window) -> [f32; 2] {
        self.position_from(REST_LIGHT, window)
    }

    pub(super) fn position_from(&self, rest: [f32; 2], window: &mut Window) -> [f32; 2] {
        let Some(motion) = self.motion.get() else {
            return rest;
        };
        let now = Instant::now();
        if now.duration_since(motion.start) < motion.duration {
            window.request_animation_frame();
        }
        motion.position(now)
    }

    pub fn rim(&self, radius: f32, light: Rgba, dark: Rgba) -> impl IntoElement + use<> {
        drawn_surface_rim(radius, light, dark, self.clone())
    }

    pub fn halo(&self, radius: f32, tokens: &Tokens) -> Option<impl IntoElement + use<>> {
        let halo = CursorHalo::from_tokens(tokens)?;
        let direction = self.clone();
        Some(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let card = Card {
                        left: 0.,
                        top: 0.,
                        width: f32::from(bounds.size.width),
                        height: f32::from(bounds.size.height),
                        radius,
                        pointer: None,
                    };
                    let position = direction.position(window);
                    halo.paint(card, bounds.origin, &direction, position, window);
                },
            )
            .absolute()
            .inset_0(),
        )
    }

    pub fn track(
        &self,
        element: Stateful<Div>,
        bounds: Bounds<Pixels>,
        tokens: &Tokens,
    ) -> Stateful<Div> {
        if tokens.preferences().reduced_motion || tokens.preferences().high_contrast {
            self.motion.set(None);
            return element;
        }
        let moving = self.clone();
        let leaving = self.clone();
        let follow = tokens.motion.durations.micro;
        let settle = tokens.motion.durations.hero;
        let has_halo = CursorHalo::from_tokens(tokens).is_some();
        element
            .on_mouse_move(move |event, window, _| {
                moving.aim_at(bounds, event.position, follow, window);
            })
            .on_hover(move |hovered, window, _| {
                if has_halo {
                    let duration = if *hovered { follow } else { settle };
                    fade_visibility(&leaving.halo_visibility, *hovered, duration, window);
                }
                if !*hovered {
                    leaving.aim(REST_LIGHT, settle, window);
                }
            })
    }
}

fn fade_visibility(
    state: &Cell<Option<(controls::HoverFade, Duration)>>,
    visible: bool,
    duration: Duration,
    window: &mut Window,
) {
    let now = Instant::now();
    let target = if visible { 1. } else { 0. };
    let previous = state.get();
    if previous.is_some_and(|(previous, _)| previous.target() == target) {
        return;
    }
    let from = previous.map_or(0., |(fade, duration)| fade.amount(now, duration));
    state.set(Some((
        controls::HoverFade::new(from, target, now),
        duration,
    )));
    window.refresh();
}

fn visibility_amount(
    state: Option<(controls::HoverFade, Duration)>,
    default: f32,
    window: &mut Window,
) -> f32 {
    let Some((fade, duration)) = state else {
        return default;
    };
    let amount = fade.amount(Instant::now(), duration);
    if amount != fade.target() {
        window.request_animation_frame();
    }
    amount
}

pub fn surface_rim(radius: f32, light: Rgba, dark: Rgba) -> impl IntoElement {
    drawn_surface_rim(radius, light, dark, SurfaceLight::default())
}

type LightTarget = Rc<RefCell<Option<(Bounds<Pixels>, SurfaceLight)>>>;

/// A slider listens on its full hit area while the projected thumb paints
/// the reflection. Each instance links only its own bounds and light.
#[derive(Clone, Default)]
pub(super) struct ThumbLight(LightTarget);

impl ThumbLight {
    pub(super) fn track(self, slider: Stateful<Div>, tokens: &Tokens) -> Stateful<Div> {
        let reduced = tokens.preferences().reduced_motion;
        let follow = tokens.motion.durations.micro;
        let fade = if reduced {
            tokens.motion.reduced
        } else {
            follow
        };
        let settle = tokens.motion.durations.hero;
        let moving = self.clone();
        slider
            .when(!reduced, |slider| {
                slider.on_mouse_move(move |event, window, _| {
                    if let Some((bounds, light)) = moving.0.borrow().as_ref() {
                        light.aim_from(
                            THUMB_REST,
                            thumb_aim(*bounds, event.position),
                            follow,
                            window,
                        );
                    }
                })
            })
            .on_hover(move |over, window, _| {
                if let Some((_, light)) = self.0.borrow().as_ref() {
                    light.set_visible(*over, fade, window);
                    if !*over && !reduced {
                        light.aim_from(THUMB_REST, THUMB_REST, settle, window);
                    }
                }
            })
    }
}

pub(super) const THUMB_REST: [f32; 2] = [0.28; 2];

fn thumb_aim(bounds: Bounds<Pixels>, pointer: Point<Pixels>) -> [f32; 2] {
    let diameter = f32::from(bounds.size.width).max(1.);
    let offset = pointer - bounds.center();
    let dx = f32::from(offset.x) / diameter;
    let dy = f32::from(offset.y) / diameter;
    let influence = (1. - dx.abs()).max(0.);
    // The reference moves the highlight four percentage points per px
    // on the default 18 px thumb. Scale that travel with the thumb.
    let target = [0.5 + dx * 0.72, 0.5 + dy];
    std::array::from_fn(|axis| {
        THUMB_REST[axis] + (target[axis].clamp(0.28, 0.72) - THUMB_REST[axis]) * influence
    })
}

pub(super) fn lit_edge(
    element: Stateful<Div>,
    tokens: &Tokens,
    hover_only: bool,
    thumb: Option<ThumbLight>,
    paint: impl Fn(Bounds<Pixels>, &SurfaceLight, f32, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let preferences = tokens.preferences();
    if preferences.high_contrast {
        return element;
    }
    let external = thumb.is_some();
    let link = thumb.unwrap_or_default().0;
    let moving = link.clone();
    let leaving = link.clone();
    let follow = tokens.motion.durations.micro;
    let settle = tokens.motion.durations.hero;
    let fade = if preferences.reduced_motion {
        tokens.motion.reduced
    } else {
        follow
    };
    let edge_id = SharedString::from("lit-edge");
    let reflection_id = SharedString::from("reflection-target");
    let edge = canvas(
        move |bounds, window, _| {
            window.with_global_id(ElementId::Name(edge_id.clone()), |id, window| {
                window.with_element_state(id, |state: Option<SurfaceLight>, _| {
                    let state = state.unwrap_or_default();
                    if preferences.reduced_motion {
                        state.motion.set(None);
                    }
                    link.replace(Some((bounds, state.clone())));
                    (state.clone(), state)
                })
            })
        },
        move |bounds, direction, window, cx| {
            let opacity = if hover_only && direction.visibility.get().is_none() {
                0.
            } else {
                direction.opacity(window)
            };
            paint(bounds, &direction, opacity, window, cx);
        },
    )
    .absolute()
    .inset_0();
    if external {
        return element.child(edge);
    }
    element.child(
        div()
            .id(reflection_id)
            .absolute()
            .inset_0()
            .when(!preferences.reduced_motion, |target| {
                target.on_mouse_move(move |event, window, _| {
                    if let Some((bounds, light)) = moving.borrow().as_ref() {
                        light.aim_at(*bounds, event.position, follow, window);
                    }
                })
            })
            .on_hover(move |hovered, window, _| {
                if let Some((_, light)) = leaving.borrow().as_ref() {
                    if hover_only {
                        light.set_visible(*hovered, fade, window);
                    }
                    if !*hovered && !preferences.reduced_motion {
                        light.aim(REST_LIGHT, settle, window);
                    }
                }
            })
            .child(edge),
    )
}

fn rounded_outline(bounds: Bounds<Pixels>, radius: f32) -> depth::Outline {
    Card {
        left: 0.,
        top: 0.,
        width: f32::from(bounds.size.width),
        height: f32::from(bounds.size.height),
        radius,
        pointer: None,
    }
    .outline()
}

fn drawn_surface_rim(
    radius: f32,
    light: Rgba,
    dark: Rgba,
    direction: SurfaceLight,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let position = direction.position(window);
            let light = Rgba {
                a: light.a * controls::rim_light_scale(window, cx),
                ..light
            };
            let outline = rounded_outline(bounds, radius);
            if let Some(reach) = direction.rim_reach {
                RimLight {
                    origin: bounds.origin,
                    center: [
                        f32::from(bounds.size.width) * position[0],
                        f32::from(bounds.size.height) * position[1],
                    ],
                    reach,
                    color: light,
                }
                .paint(&outline, 1., window);
                return;
            }
            let points: Vec<_> = depth::inset(&outline, 0.5)
                .into_iter()
                .map(|[x, y]| bounds.origin + point(px(x), px(y)))
                .collect();
            let mut path = PathBuilder::stroke(px(1.));
            path.add_polygon(&points, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, rim_gloss(light, dark, light_angle(position)));
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn outline_points(origin: gpui::Point<Pixels>, outline: &[[f32; 2]]) -> Vec<gpui::Point<Pixels>> {
    outline
        .iter()
        .map(|&[x, y]| origin + point(px(x), px(y)))
        .collect()
}

fn outline_path(
    origin: gpui::Point<Pixels>,
    outline: &[[f32; 2]],
    mut path: PathBuilder,
) -> gpui::Result<gpui::Path> {
    path.add_polygon(&outline_points(origin, outline), true);
    path.build()
}

struct RimLight {
    origin: Point<Pixels>,
    center: [f32; 2],
    reach: f32,
    color: Rgba,
}

fn hash_outline_and_width(outline: &[[f32; 2]], width_bits: u32) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let mix = |h: &mut u64, value: u32| {
        *h ^= u64::from(value);
        *h = h.wrapping_mul(0x100000001b3);
    };
    mix(&mut hash, width_bits);
    mix(&mut hash, outline.len() as u32);
    for &[x, y] in outline {
        mix(&mut hash, x.to_bits());
        mix(&mut hash, y.to_bits());
    }
    hash
}

fn outline_bits_eq(a: &[[f32; 2]], b: &[[f32; 2]]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(&[ax, ay], &[bx, by])| {
            ax.to_bits() == bx.to_bits() && ay.to_bits() == by.to_bits()
        })
}

fn with_cached_inset<R>(outline: &[[f32; 2]], width: f32, f: impl FnOnce(&[[f32; 2]]) -> R) -> R {
    use std::cell::RefCell;

    const MAX_ENTRIES: usize = 16;

    type Entry = (u64, u32, Vec<[f32; 2]>, Vec<[f32; 2]>);

    thread_local! {
        static INSET_CACHE: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    }

    let width_bits = width.to_bits();
    let hash = hash_outline_and_width(outline, width_bits);

    INSET_CACHE.with(|cache| {
        let mut entries = cache.borrow_mut();
        if let Some(entry) = entries.iter().find(|(h, wb, key, _)| {
            *h == hash && *wb == width_bits && outline_bits_eq(key, outline)
        }) {
            return f(&entry.3);
        }
        let inset = depth::inset(outline, width);
        if entries.len() >= MAX_ENTRIES {
            entries.remove(0);
        }
        entries.push((hash, width_bits, outline.to_vec(), inset));
        let Some((_, _, _, cached)) = entries.last() else {
            return f(&[]);
        };
        f(cached)
    })
}

impl RimLight {
    /// Follow the outline continuously through the sides, corners, and nub.
    /// Batch strips by brightness so a long edge needs only a few paint calls.
    fn paint(&self, outline: &[[f32; 2]], width: f32, window: &mut Window) {
        const LEVELS: usize = 10;
        if self.reach <= 0. || self.color.a <= 0. {
            return;
        }
        let mut builders: [Option<PathBuilder>; LEVELS] = std::array::from_fn(|_| None);
        let point_at =
            |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        with_cached_inset(outline, width, |inset| {
            for (index, &a) in outline.iter().enumerate() {
                let next = (index + 1) % outline.len();
                let b = outline[next];
                let pieces = ((b[0] - a[0]).hypot(b[1] - a[1]) / 6.).ceil().max(1.) as usize;
                for piece in 0..pieces {
                    let from = piece as f32 / pieces as f32;
                    let to = (piece + 1) as f32 / pieces as f32;
                    let [x, y] = point_at(a, b, (from + to) / 2.);
                    let distance = (x - self.center[0]).hypot(y - self.center[1]);
                    let amount = (1. - distance / self.reach).max(0.).powi(2);
                    let level = (amount * LEVELS as f32).round() as usize;
                    if level == 0 {
                        continue;
                    }
                    let inner = |t| point_at(inset[index], inset[next], t);
                    let polygon = [
                        point_at(a, b, from),
                        point_at(a, b, to),
                        inner(to),
                        inner(from),
                    ];
                    let polygon = polygon.map(|[x, y]| self.origin + point(px(x), px(y)));
                    let builder = builders[level - 1].get_or_insert_with(PathBuilder::fill);
                    builder.add_polygon(&polygon, true);
                }
            }
        });
        for (index, builder) in builders.into_iter().enumerate() {
            if let Some(builder) = builder
                && let Ok(path) = builder.build()
            {
                window.paint_path(
                    path,
                    Rgba {
                        a: self.color.a * (index + 1) as f32 / LEVELS as f32,
                        ..self.color
                    },
                );
            }
        }
    }
}

fn paint_tint(
    window: &mut Window,
    origin: gpui::Point<Pixels>,
    outline: &[[f32; 2]],
    tint: Rgba,
    band: Option<f32>,
    material: Option<&SeaGlassMaterial>,
) {
    let Some(material) = material else {
        if let Some(band) = band {
            // Overlap the tints so the antialiasing at an inset cannot leave a seam.
            let mut previous_alpha = 0.;
            for step in 0..=3 {
                let inset = depth::inset(outline, band * 0.5 * step as f32);
                if let Ok(path) = outline_path(origin, &inset, PathBuilder::fill()) {
                    let target_alpha = tint.a * (step as f32 + 16.) / 19.;
                    let alpha = (target_alpha - previous_alpha) / (1. - previous_alpha);
                    window.paint_path(path, Rgba { a: alpha, ..tint });
                    previous_alpha = target_alpha;
                }
            }
        } else if let Ok(path) = outline_path(origin, outline, PathBuilder::fill()) {
            window.paint_path(path, tint);
        }
        return;
    };
    let center = sea_glass_fill(tint, 0.0, material);
    if let Ok(path) = outline_path(origin, outline, PathBuilder::fill()) {
        window.paint_path(path, center);
    }
    let veil = sea_glass_veil_for(tint, material);
    if veil > 0.
        && let Ok(path) = outline_path(origin, outline, PathBuilder::fill())
    {
        window.paint_path(
            path,
            Rgba {
                a: veil,
                ..to_rgba(Color::white())
            },
        );
    }
    let geometry = {
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        );
        for &[x, y] in outline {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        (max_x - min_x).min(max_y - min_y)
    };
    let band = band.unwrap_or_else(|| sea_glass_rim_band(material, geometry));
    let edge = sea_glass_edge(center, material);
    let overlay = if edge.a > center.a && center.a < 1.0 {
        ((edge.a - center.a) / (1.0 - center.a)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if band > 0. && overlay > 0. {
        const STEPS: usize = 4;
        const ALPHA: [f32; STEPS] = [0.90, 0.62, 0.38, 0.16];
        let stroke = band / STEPS as f32 * 1.08;
        for (step, alpha) in ALPHA.into_iter().enumerate() {
            let inset = depth::inset(outline, band * (step as f32 + 0.5) / STEPS as f32);
            if let Ok(path) = outline_path(origin, &inset, PathBuilder::stroke(px(stroke))) {
                window.paint_path(
                    path,
                    Rgba {
                        a: overlay * alpha,
                        ..edge
                    },
                );
            }
        }
    }
}

/// A rounded box of `fill` with a rim along its edge, for a surface that
/// casts no shadow of its own. The box fills its parent, and `content` sits
/// inside the rim.
#[expect(
    clippy::too_many_arguments,
    reason = "fill, rim, light, edge band, sea-glass material, refraction and content are explicit surface inputs"
)]
pub fn rimmed(
    fill: Rgba,
    radius: f32,
    (dark, light): (Rgba, Option<Rgba>),
    direction: SurfaceLight,
    edge_band: Option<f32>,
    material: Option<SeaGlassMaterial>,
    refraction: Option<Arc<RenderImage>>,
    content: impl IntoElement,
) -> gpui::Div {
    let (dark, light) = match (edge_band, light) {
        (Some(_), Some(light)) => {
            let (dark, light) = soften_rim((dark, light));
            (dark, Some(light))
        }
        _ => (dark, light),
    };
    let sea_glass = material.is_some();
    let painted = edge_band.is_some() || refraction.is_some() || sea_glass;
    div()
        .size_full()
        .relative()
        .rounded(px(radius))
        .when(!painted, |surface| surface.bg(fill))
        .when(!sea_glass, |surface| surface.border_1().border_color(dark))
        .children(refraction.map(refraction_layer))
        .children(painted.then(|| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    if let Some(material) = material {
                        // `rimmed` takes no tokens, so preference fallbacks are
                        // decided by its callers; the rest light is the only
                        // light this surface ever paints.
                        paint_sea_glass_rounded(
                            window,
                            bounds,
                            radius,
                            fill,
                            SEA_GLASS_REST_LIGHT,
                            &material,
                            false,
                            false,
                        );
                    } else {
                        let card = Card {
                            left: 0.,
                            top: 0.,
                            width: f32::from(bounds.size.width),
                            height: f32::from(bounds.size.height),
                            radius,
                            pointer: None,
                        };
                        paint_tint(
                            window,
                            bounds.origin,
                            &card.outline(),
                            fill,
                            edge_band,
                            None,
                        );
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full()
        }))
        .children(
            light
                .filter(|_| !sea_glass)
                .map(|light| drawn_surface_rim(radius, light, dark, direction)),
        )
        .child(content)
}

pub fn refraction_layer(image: Arc<RenderImage>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| paint_refraction(window, bounds, image),
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn paint_refraction(window: &mut Window, bounds: Bounds<Pixels>, image: Arc<RenderImage>) {
    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
}

#[derive(Clone, Copy)]
struct CursorHalo {
    opacity: Opacity,
    radius: f32,
}

impl CursorHalo {
    fn from_tokens(tokens: &Tokens) -> Option<Self> {
        let preferences = tokens.preferences();
        let lighting = tokens.controls.lighting;
        (preferences.cursor_halo
            && !preferences.reduced_motion
            && !tokens.uses_solid_fallbacks()
            && lighting.cursor_halo_radius > 0.)
            .then_some(Self {
                opacity: lighting.cursor_halo,
                radius: lighting.cursor_halo_radius,
            })
    }

    fn paint(
        self,
        card: Card,
        origin: Point<Pixels>,
        direction: &SurfaceLight,
        position: [f32; 2],
        window: &mut Window,
    ) {
        let strength = if direction.visibility.get().is_some() {
            direction.opacity(window)
        } else {
            visibility_amount(direction.halo_visibility.get(), 0., window)
        };
        if strength == 0. || card.width <= 0. || card.height <= 0. {
            return;
        }
        paint_soft_light(
            window,
            Bounds::new(
                origin + point(px(card.left), px(card.top)),
                gpui::size(px(card.width), px(card.height)),
            ),
            card.radius,
            position,
            [self.radius; 2],
            Rgba {
                a: f32::from(self.opacity.percent()) / 100. * strength,
                ..to_rgba(Color::white())
            },
        );
    }
}

/// Paint one soft reflection clipped to the rounded face.
pub fn paint_soft_light(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    position: [f32; 2],
    reach: [f32; 2],
    color: Rgba,
) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if color.a <= 0. || width <= 0. || height <= 0. || reach[0] <= 0. || reach[1] <= 0. {
        return;
    }
    let light = Background::radial_light(color, position, [reach[0] / width, reach[1] / height]);
    let corner = radius.min(width.min(height) / 2.);
    window.paint_quad(gpui::fill(bounds, light).corner_radii(px(corner)));
}

/// The depth of one frost card: its two-stage shadow, its tint, its inner
/// and outer rims, and its nub. §2.3
///
/// A view keeps one for its card and draws [`FrostDepth::element`] behind the
/// card's content, on a surface that is larger than the card by the shadow's
/// [`depth::Margin`]. It holds the image of the shadow between frames.
#[derive(Default)]
pub struct FrostDepth {
    pub light: SurfaceLight,
    shadow: Option<CachedShadow>,
}

struct CachedShadow {
    key: ShadowKey,
    lifetime: Arc<()>,
    image: Rc<RefCell<Option<Arc<RenderImage>>>>,
}

/// What a shadow's image was drawn from.
#[derive(PartialEq)]
struct ShadowKey {
    card: Card,
    size: [u32; 2],
    scale: f32,
    layers: [(f32, f32, Color); 2],
}

impl FrostDepth {
    /// A passive surface starts dark until it receives an output pointer.
    pub fn passive() -> Self {
        let depth = Self::default();
        depth.light.visibility.set(Some((
            controls::HoverFade::new(0., 0., Instant::now()),
            Duration::ZERO,
        )));
        depth
    }

    /// The element that draws `card` on a surface of `surface` px: the
    /// shadow around it and the frost tint with a soft reflection inside
    /// its outline. The element fills its parent, which must be the surface.
    ///
    /// The shadow and reflection stay under reduced transparency. High
    /// contrast uses a solid 1 px edge (§2.4).
    pub fn element<V: 'static>(
        &mut self,
        geometry: (Card, Size<Pixels>),
        tokens: &Tokens,
        window: &mut Window,
        press: Option<Rc<Cell<controls::PressVisual>>>,
        refraction: Option<Arc<RenderImage>>,
        cx: &mut gpui::Context<V>,
    ) -> impl IntoElement + use<V> {
        let (card, surface) = geometry;
        let frost = tokens.meniscus().frost;
        let outline = card.outline();
        let shadow = self.shadow(card, surface, frost.shadow, window, cx);
        let (tint, _, _) = frost_palette(tokens);
        let high_contrast = tokens.preferences().high_contrast;
        let feather_edge = !high_contrast && !tokens.uses_solid_fallbacks() && tint.a < 1.;
        let sea_glass = feather_edge.then_some(tokens.sea_glass);
        let band = tokens
            .meniscus()
            .droplet
            .rim_light
            .width
            .min(card.radius / 4.);
        let paint_band = if sea_glass.is_some() {
            None
        } else {
            feather_edge.then_some(band)
        };
        let edge = to_rgba(tokens.fallbacks.edge);
        let light = to_rgba(frost.rim.light);
        let direction = self.light.clone();
        let gain = f32::from(tokens.controls.lighting.panel_rim.percent()) / 100.;
        let accent_mix = f32::from(tokens.meniscus().glass.accent_mix.percent()) / 100.;
        let wash = to_rgba(
            Color::white()
                .mix(tokens.accent, accent_mix)
                .with_opacity(tokens.controls.lighting.panel_wash),
        );
        let halo = CursorHalo::from_tokens(tokens);
        let sink = if tokens.preferences().reduced_motion {
            0.
        } else {
            tokens.controls.lighting.panel_press_offset
        };

        let lighting = tokens.controls.lighting;
        let preferences = tokens.preferences();
        let light_travel = f32::from(lighting.press_light_travel.percent()) / 100.
            * (sink / lighting.press_offset.max(sink).max(1.));
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                super::compositor::record_bounds(
                    window,
                    Bounds::new(
                        bounds.origin + point(px(card.left), px(card.top)),
                        gpui::size(px(card.width), px(card.height)),
                    ),
                    card.radius,
                    super::SurfaceTag::Frost,
                    preferences,
                );
                let visual = press
                    .as_ref()
                    .map_or_else(controls::PressVisual::default, |press| press.get());
                let outline = outline.as_slice();
                if let Some(shadow) = shadow {
                    let _ =
                        window.paint_image(bounds, bounds, Corners::default(), shadow, 0, false);
                }
                if let Some(image) = refraction {
                    paint_refraction(window, bounds, image);
                }
                paint_tint(
                    window,
                    bounds.origin,
                    outline,
                    tint,
                    paint_band,
                    sea_glass.as_ref(),
                );
                if high_contrast {
                    if let Ok(path) = outline_path(
                        bounds.origin,
                        &depth::inset(outline, 0.5),
                        PathBuilder::stroke(px(1.)),
                    ) {
                        window.paint_path(path, edge);
                    }
                } else {
                    if let Ok(path) = outline_path(bounds.origin, outline, PathBuilder::fill()) {
                        window.paint_path(
                            path,
                            rim_gloss(wash, Rgba { a: 0., ..wash }, light_angle(REST_LIGHT)),
                        );
                    }
                    let position = direction.position(window);
                    let position = if light_travel > 0. {
                        visual.light(
                            &direction,
                            Bounds::new(
                                bounds.origin + point(px(card.left), px(card.top)),
                                gpui::size(px(card.width), px(card.height)),
                            ),
                            position,
                            light_travel,
                        )
                    } else {
                        position
                    };
                    if let Some(halo) = halo {
                        halo.paint(card, bounds.origin, &direction, position, window);
                    }
                    let opacity = direction.opacity(window);
                    if opacity == 0. {
                        return;
                    }
                    let light = Rgba {
                        a: light.a * controls::rim_light_scale(window, cx) * gain * opacity,
                        ..light
                    };
                    let mut rim = RimLight {
                        origin: bounds.origin,
                        center: [
                            card.left + card.width * position[0],
                            card.top + card.height * position[1],
                        ],
                        reach: lighting.rim_light_reach,
                        color: light,
                    };
                    // The narrowest band carries the strongest reflection.
                    for step in 1..=3 {
                        rim.paint(outline, band * step as f32, window);
                        rim.color.a *= 0.5;
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    /// The image of the shadow `card` casts on its surface, drawn again only
    /// when the card, the surface, the scale, or the shadow tokens change.
    /// `None` when the surface leaves the card no room for one.
    fn shadow<V: 'static>(
        &mut self,
        card: Card,
        surface: Size<Pixels>,
        shadow: Shadow,
        window: &mut Window,
        cx: &mut gpui::Context<V>,
    ) -> Option<Arc<RenderImage>> {
        let (wide, tall) = (f32::from(surface.width), f32::from(surface.height));
        let room = card.left > 0.
            || card.top > 0.
            || card.left + card.width < wide
            || card.top + card.height < tall;
        let scale = window.scale_factor();
        let size = [wide, tall].map(|side| (side * scale).ceil().max(0.) as u32);
        if !room || size.contains(&0) {
            self.forget(window);
            return None;
        }
        let key = ShadowKey {
            card,
            size,
            scale,
            layers: [shadow.key, shadow.contact].map(|layer| (layer.sigma, layer.y, layer.color)),
        };
        if let Some(cached) = &self.shadow
            && cached.key == key
        {
            return cached.image.borrow().clone();
        }
        self.forget(window);
        // Blur and convert pixels on a worker. A resize or close drops the
        // cache slot, so a late result cannot replace a newer shadow.
        let image = Rc::new(RefCell::new(None));
        let slot = Rc::downgrade(&image);
        let cached = CachedShadow {
            key,
            image,
            lifetime: Arc::new(()),
        };
        let lifetime = Arc::downgrade(&cached.lifetime);
        let job = cx.background_executor().spawn(async move {
            let needed = || lifetime.strong_count() != 0;
            let mut pixels = depth::shadow_pixels(&card.outline(), size, scale, &shadow, needed)?;
            for row in pixels.chunks_exact_mut(size[0] as usize * 4) {
                needed().then_some(())?;
                for pixel in row.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
            }
            image::RgbaImage::from_raw(size[0], size[1], pixels)
                .map(|pixels| Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        });
        cx.spawn(async move |view, cx| {
            if let Some(result) = job.await
                && let Some(slot) = slot.upgrade()
            {
                *slot.borrow_mut() = Some(result);
                let _ = view.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
        self.shadow = Some(cached);
        None
    }

    /// Release the image of a shadow that is no longer drawn.
    fn forget(&mut self, window: &mut Window) {
        if let Some(cached) = self.shadow.take()
            && let Some(image) = cached.image.borrow_mut().take()
        {
            let _ = window.drop_image(image);
        }
    }
}

/// Use the same corner radius for the frost panel and its compositor blur.
pub fn set_frost_backdrop(window: &mut gpui::Window, tokens: &Tokens) {
    window.set_client_corner_radii(px(radius(MaterialType::Frost, tokens)).into());
    window.set_background_appearance(glass_window_background(tokens));
}

/// The compositor background treatment for a glass surface.
///
/// Only a supported, enabled blur keeps a translucent window background.
/// Unknown or unsupported capabilities, reduced transparency, high contrast,
/// power saver and forced opaque fallbacks all request an opaque window so no
/// translucent surface is exposed over an unknown backdrop.
pub fn glass_window_background(tokens: &Tokens) -> WindowBackgroundAppearance {
    if tokens.uses_solid_fallbacks() {
        WindowBackgroundAppearance::Opaque
    } else {
        WindowBackgroundAppearance::Blurred
    }
}

// region:    --- Tests

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::Backdrop;
    use crate::theme::Preferences;
    use crate::theme::color::MIN_TEXT_CONTRAST;

    fn translucent_tokens() -> Tokens {
        let mut tokens = Tokens::default();
        tokens.set_compositor_blur(crate::theme::BlurCapability::Supported);
        tokens
    }

    #[test]
    fn test_theme_materials_projective_control_requires_finalizer() -> Result<()> {
        let tokens = Tokens::default();
        let raw = projective_control("raw-control", &tokens, ControlState::Resting).child("Raw");
        let finished = finish_projective_control(raw, &tokens);
        let _ = finished;
        let composed = projective_control_pressed(
            "composed-control",
            &tokens,
            ControlState::Resting,
            "Composed",
        );
        let _ = composed;
        Ok(())
    }

    #[test]
    fn test_theme_materials_thumb_aim_follows_the_moving_thumb() -> Result<()> {
        // -- Setup & Fixtures
        let center = point(px(110.), px(30.));
        let bounds = Bounds::centered_at(center, gpui::size(px(18.), px(18.)));

        // -- Exec & Check
        for (offset, expected) in [
            (point(px(-18.), px(0.)), THUMB_REST),
            (point(px(-4.5), px(-9.)), [0.31, 0.28]),
            (point(px(0.), px(0.)), [0.5, 0.5]),
            (point(px(4.5), px(9.)), [0.58, 0.61]),
            (point(px(18.), px(0.)), THUMB_REST),
        ] {
            let actual = thumb_aim(bounds, center + offset);
            for (value, target) in actual.into_iter().zip(expected) {
                assert!((value - target).abs() < 0.00001, "Offset {offset:?}");
            }
        }
        let moved = Bounds::centered_at(center + point(px(100.), px(0.)), bounds.size);
        assert_eq!(thumb_aim(moved, center), THUMB_REST);
        Ok(())
    }

    #[test]
    fn test_theme_materials_frost_palette_secondary_ink_falls_back_where_it_would_not_read()
    -> Result<()> {
        // -- Setup & Fixtures
        let tokens = translucent_tokens();
        let over_white = tokens.over(Backdrop::solid(Color::white()));

        // -- Exec
        let (tint, ink, secondary) = frost_palette(&tokens);
        let (_, _, designed) = frost_palette(&over_white);

        // -- Check
        // Over an unknown backdrop the frost stays thin and the secondary
        // text takes the primary ink. Over white it keeps its own.
        assert!(tint.a < 0.7);
        assert_eq!(to_color(ink), Color::from_rgb(0x2E, 0x34, 0x36));
        assert_eq!(to_color(secondary), Color::from_rgb(0x2E, 0x34, 0x36));
        assert_eq!(to_color(designed), Color::from_rgb(0x65, 0x67, 0x69));
        for behind in [Color::black(), Color::white()] {
            let shown = to_color(tint).over(behind);
            for color in [ink, secondary] {
                assert!(to_color(color).contrast_ratio(shown) >= MIN_TEXT_CONTRAST);
            }
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_resting_uses_base_colors() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();

        // -- Exec
        let (bg, border, text) = resolve_style(ControlState::Resting, MaterialType::Paper, &tokens);

        // -- Check
        assert_eq!(bg, to_rgba(tokens.paper.background));
        assert_eq!(
            border,
            Some(to_rgba(
                tokens.paper.border.ok_or("Should have a paper border")?
            ))
        );
        assert_eq!(text, to_rgba(tokens.paper.text));

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_focused_keeps_the_resting_border() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();
        let (_, resting, _) = resolve_style(ControlState::Resting, MaterialType::Utility, &tokens);

        // -- Exec
        let (_, border, _) = resolve_style(ControlState::Focused, MaterialType::Utility, &tokens);

        // -- Check
        // Focus is a ring outside the control, never a border change.
        assert_eq!(border, resting);
        assert_ne!(border, Some(to_rgba(tokens.focus.color)));

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_selected_draws_the_hug_on_any_material() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();

        // -- Exec & Check
        for kind in [MaterialType::Utility, MaterialType::Frost] {
            let selected = resolve_style(ControlState::Selected, kind, &tokens);
            assert_eq!(
                selected,
                (
                    to_rgba(tokens.selection.fill),
                    Some(to_rgba(tokens.selection.border)),
                    to_rgba(tokens.selection.text),
                )
            );
            // Selection never looks like focus, or like any other state.
            for state in [
                ControlState::Resting,
                ControlState::Hovered,
                ControlState::Focused,
                ControlState::Pressed,
                ControlState::Disabled,
            ] {
                let other = resolve_style(state, kind, &tokens);
                assert_ne!(selected.0, other.0, "{state:?} fill");
                assert_ne!(selected.1, other.1, "{state:?} border");
                assert_ne!(selected.2, other.2, "{state:?} text");
            }
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_selected_high_contrast_borders_in_accent_ink()
    -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::new(
            Default::default(),
            Preferences {
                high_contrast: true,
                ..Preferences::default()
            },
        );

        // -- Exec
        let (fill, border, text) =
            resolve_style(ControlState::Selected, MaterialType::Utility, &tokens);

        // -- Check
        assert_eq!(border, Some(to_rgba(tokens.accent_ink)));
        assert_eq!(fill.a, 1.);
        assert!(to_color(text).contrast_ratio(to_color(fill)) >= MIN_TEXT_CONTRAST);

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_disabled_lightens_and_mutes_text() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();
        let (rest_bg, rest_text) = {
            let (bg, _, text) = resolve_style(ControlState::Resting, MaterialType::Paper, &tokens);
            (bg, text)
        };

        // -- Exec
        let (dis_bg, _, dis_text) =
            resolve_style(ControlState::Disabled, MaterialType::Paper, &tokens);

        // -- Check
        assert!(dis_bg.r >= rest_bg.r && dis_bg.g >= rest_bg.g && dis_bg.b >= rest_bg.b);
        assert!(
            dis_text.r >= rest_text.r && dis_text.g >= rest_text.g && dis_text.b >= rest_text.b
        );

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_pressed_darkens_background() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();
        let (rest_bg, _, _) = resolve_style(ControlState::Resting, MaterialType::Paper, &tokens);

        // -- Exec
        let (pres_bg, _, _) = resolve_style(ControlState::Pressed, MaterialType::Paper, &tokens);

        // -- Check
        assert!(pres_bg.r <= rest_bg.r && pres_bg.g <= rest_bg.g && pres_bg.b <= rest_bg.b);

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_reduced_transparency_draws_solid_fills() -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = Tokens::default();
        tokens.set_preferences(Preferences {
            reduced_transparency: true,
            ..Preferences::default()
        });

        // -- Exec
        let (ambient, _, _) = resolve_style(ControlState::Resting, MaterialType::Ambient, &tokens);
        let (utility, _, _) = resolve_style(ControlState::Resting, MaterialType::Utility, &tokens);
        let (frost, _, _) = resolve_style(ControlState::Resting, MaterialType::Frost, &tokens);

        // -- Check
        // Solid non-high-contrast fills resolve from the subtly accent-tinted
        // tokens and stay fully opaque and readable.
        assert_eq!(to_color(ambient), tokens.ambient.background);
        assert_eq!(to_color(utility), tokens.utility.background);
        assert_eq!(to_color(frost), tokens.frost.background);
        assert_ne!(to_color(utility), tokens.fallbacks.utility);
        assert_ne!(to_color(frost), tokens.fallbacks.frost);
        for fill in [ambient, utility, frost] {
            assert_eq!(fill.a, 1.0);
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_power_saver_keeps_tint_and_asks_for_no_blur() -> Result<()>
    {
        // -- Setup & Fixtures
        let mut tokens = translucent_tokens();
        tokens.set_preferences(Preferences {
            power_saver: true,
            ..Preferences::default()
        });

        // -- Exec
        let (ambient, _, _) = resolve_style(ControlState::Resting, MaterialType::Ambient, &tokens);

        // -- Check
        assert_eq!(ambient.a, tokens.ambient.background.alpha as f32 / 255.0);
        assert_eq!(
            (ambient.r * 255.0).round() as u8,
            tokens.ambient.background.red
        );
        assert_eq!(
            glass_window_background(&tokens),
            WindowBackgroundAppearance::Opaque
        );

        Ok(())
    }

    #[test]
    fn test_theme_materials_glass_window_background_requires_supported_blur() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = translucent_tokens();
        let mut unsupported = Tokens::default();
        unsupported.set_compositor_blur(crate::theme::BlurCapability::Unsupported);

        // -- Exec & Check
        assert_eq!(
            glass_window_background(&tokens),
            WindowBackgroundAppearance::Blurred
        );
        // Unknown, unsupported and forced opaque use the opaque window path.
        assert_eq!(
            glass_window_background(&Tokens::default()),
            WindowBackgroundAppearance::Opaque
        );
        assert_eq!(
            glass_window_background(&unsupported),
            WindowBackgroundAppearance::Opaque
        );
        for preferences in [
            Preferences {
                reduced_transparency: true,
                ..tokens.preferences()
            },
            Preferences {
                high_contrast: true,
                ..tokens.preferences()
            },
            Preferences {
                power_saver: true,
                ..tokens.preferences()
            },
            Preferences {
                force_opaque: true,
                ..tokens.preferences()
            },
        ] {
            let tokens = Tokens::new(crate::theme::Meniscus::default(), preferences);
            assert_eq!(
                glass_window_background(&tokens),
                WindowBackgroundAppearance::Opaque
            );
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_high_contrast_uses_dark_edge() -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = Tokens::default();
        tokens.set_preferences(Preferences {
            high_contrast: true,
            ..Preferences::default()
        });

        // -- Exec
        let (_, border, _) = resolve_style(ControlState::Resting, MaterialType::Paper, &tokens);

        // -- Check
        assert_eq!(border, Some(to_rgba(tokens.fallbacks.edge)));

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_paper_contrast_meets_minimum_in_enabled_states()
    -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();

        // -- Exec & Check
        for state in [
            ControlState::Resting,
            ControlState::Hovered,
            ControlState::Focused,
            ControlState::Pressed,
        ] {
            let (bg, _, text) = resolve_style(state, MaterialType::Paper, &tokens);
            assert!(
                to_color(text).contrast_ratio(to_color(bg)) >= MIN_TEXT_CONTRAST,
                "paper text must stay readable in state {state:?}"
            );
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_resolve_style_disabled_text_is_muted_but_still_present() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();
        let (rest_bg, _, rest_text) =
            resolve_style(ControlState::Resting, MaterialType::Paper, &tokens);

        // -- Exec
        let (dis_bg, _, dis_text) =
            resolve_style(ControlState::Disabled, MaterialType::Paper, &tokens);

        // -- Check
        assert!(
            to_color(dis_text).contrast_ratio(to_color(dis_bg))
                < to_color(rest_text).contrast_ratio(to_color(rest_bg))
        );

        Ok(())
    }

    #[test]
    fn test_theme_materials_bar_inks_fall_back_to_the_darkest_ink_where_glass_ink_would_not_read()
    -> Result<()> {
        // -- Setup & Fixtures
        let tokens = translucent_tokens();
        let over_white = tokens.over(Backdrop::solid(Color::white()));
        let tint = bar_background(&tokens);
        assert!(tint.a < 0.7);

        // -- Exec
        let (primary, secondary) = bar_inks(&tokens);
        let designed = bar_inks(&over_white);

        // -- Check
        // Over an unknown backdrop the glass stays thin and its text takes
        // the darkest ink. Over white it keeps the designed glass inks.
        assert_eq!(to_color(primary), Color::from_rgb(0x2E, 0x34, 0x36));
        assert_eq!(to_color(secondary), Color::from_rgb(0x2E, 0x34, 0x36));
        assert_eq!(to_color(designed.0), Color::from_rgb(0x4B, 0x50, 0x52));
        assert_eq!(to_color(designed.1), Color::from_rgb(0x6E, 0x72, 0x74));
        let shown = to_color(tint).over(Color::black());
        for ink in [primary, secondary] {
            assert!(to_color(ink).contrast_ratio(shown) >= MIN_TEXT_CONTRAST);
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_bar_inks_read_on_every_solid_fallback() -> Result<()> {
        // -- Exec & Check
        for preferences in [
            Preferences {
                reduced_transparency: true,
                ..Preferences::default()
            },
            Preferences {
                high_contrast: true,
                ..Preferences::default()
            },
        ] {
            let tokens = Tokens::new(Default::default(), preferences);
            let (primary, secondary) = bar_inks(&tokens);
            let fill = to_color(bar_background(&tokens));
            assert_eq!(fill.alpha, 255);
            for ink in [primary, secondary] {
                assert!(to_color(ink).contrast_ratio(fill) >= MIN_TEXT_CONTRAST);
            }
        }

        Ok(())
    }

    #[test]
    fn test_theme_materials_tokens_built_in_droplet_text_readable_on_accent_wash() -> Result<()> {
        // -- Exec
        let tokens = Tokens::default();

        // -- Check
        assert!(
            tokens
                .droplet
                .text
                .contrast_ratio(tokens.droplet.background)
                >= 4.5
        );

        Ok(())
    }

    #[test]
    fn test_theme_materials_adaptive_scrim_fill_unchanged_when_disabled_by_preferences()
    -> Result<()> {
        // -- Setup & Fixtures
        let base = Rgba {
            r: 0.1,
            g: 0.2,
            b: 0.3,
            a: 0.4,
        };
        for preferences in [
            Preferences {
                reduced_transparency: true,
                ..Preferences::default()
            },
            Preferences {
                high_contrast: true,
                ..Preferences::default()
            },
            Preferences {
                power_saver: true,
                ..Preferences::default()
            },
        ] {
            let tokens = Tokens::new(crate::theme::Meniscus::default(), preferences);

            // -- Exec & Check
            let filled = adaptive_scrim_fill(base, 0.3, &tokens);
            assert_eq!(filled, base, "preferences {preferences:?}");
        }
        Ok(())
    }

    #[test]
    fn test_theme_materials_adaptive_scrim_fill_increases_alpha_clamped_to_one() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::default();
        let base = Rgba {
            r: 0.1,
            g: 0.2,
            b: 0.3,
            a: 0.4,
        };

        // -- Exec & Check
        let boosted = adaptive_scrim_fill(base, 0.3, &tokens);
        assert!((boosted.a - 0.7).abs() < 1e-6);
        assert_eq!((boosted.r, boosted.g, boosted.b), (base.r, base.g, base.b));
        assert_eq!(adaptive_scrim_fill(base, 2.0, &tokens).a, 1.0);
        Ok(())
    }

    #[test]
    fn test_theme_materials_adaptive_ink_pair_distinct_light_and_dark_from_tokens() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = translucent_tokens();

        // -- Exec
        let (light_ink, light_muted) = adaptive_ink_pair(InkPolarity::Light, &tokens);
        let (dark_ink, dark_muted) = adaptive_ink_pair(InkPolarity::Dark, &tokens);

        // -- Check
        // Light polarity is the dark frost text; dark polarity is the frost ink.
        assert_eq!(light_ink, to_rgba(tokens.dark_frost.text));
        assert_eq!(dark_ink, to_rgba(tokens.colors.ink));
        assert_ne!(light_ink, dark_ink);
        assert_ne!(light_muted, dark_muted);
        assert_ne!(light_ink, light_muted);
        // Light ink is brighter than dark ink on every channel.
        assert!(light_ink.r > dark_ink.r && light_ink.g > dark_ink.g && light_ink.b > dark_ink.b);
        Ok(())
    }

    #[test]
    fn test_theme_materials_adaptive_ink_pair_fallbacks_under_high_contrast_and_reduced_transparency()
    -> Result<()> {
        // -- Setup & Fixtures
        for preferences in [
            Preferences {
                high_contrast: true,
                ..Preferences::default()
            },
            Preferences {
                reduced_transparency: true,
                ..Preferences::default()
            },
        ] {
            let tokens = Tokens::new(crate::theme::Meniscus::default(), preferences);

            // -- Exec & Check
            let (light_ink, light_muted) = adaptive_ink_pair(InkPolarity::Light, &tokens);
            assert_eq!(light_ink, to_rgba(tokens.colors.ink_inverse));
            assert_ne!(light_muted, light_ink);
            let (dark_ink, dark_muted) = adaptive_ink_pair(InkPolarity::Dark, &tokens);
            assert_eq!(dark_ink, to_rgba(tokens.colors.ink));
            assert_eq!(dark_muted, to_rgba(tokens.colors.ink_2));
            assert_ne!(light_ink, dark_ink);
        }
        Ok(())
    }

    #[test]
    fn test_theme_materials_adaptive_ink_pair_contrast_at_least_4_5_on_every_background()
    -> Result<()> {
        // -- Setup & Fixtures
        // `contrast_ratio` ignores alpha, so an opaque background is the
        // token's RGB. A translucent frost is checked composited over both
        // backdrop extremes, which is what token resolution guarantees.
        let check = |ink: Rgba, muted: Rgba, background: Color, label: &str| {
            assert!(
                to_color(ink).contrast_ratio(background) >= MIN_TEXT_CONTRAST,
                "{label} ink contrast"
            );
            assert!(
                to_color(muted).contrast_ratio(background) >= MIN_TEXT_CONTRAST,
                "{label} muted contrast"
            );
        };

        // -- Normal preferences: light polarity on the dark frost.
        let tokens = translucent_tokens();
        let (ink, muted) = adaptive_ink_pair(InkPolarity::Light, &tokens);
        check(ink, muted, tokens.dark_frost.background, "normal light");

        // -- Normal preferences: dark polarity on the frost, composited over
        // a light and a dark backdrop, and on the opaque fallback frost.
        let (ink, muted) = adaptive_ink_pair(InkPolarity::Dark, &tokens);
        for backdrop in [Color::white(), Color::black()] {
            check(
                ink,
                muted,
                tokens.frost.background.over(backdrop),
                "normal dark",
            );
        }
        check(ink, muted, tokens.fallbacks.frost, "normal dark fallback");

        // -- Fallback preferences: light polarity on the (solid) dark frost,
        // dark polarity on the opaque fallback frost.
        for preferences in [
            Preferences {
                high_contrast: true,
                ..Preferences::default()
            },
            Preferences {
                reduced_transparency: true,
                ..Preferences::default()
            },
        ] {
            let tokens = Tokens::new(crate::theme::Meniscus::default(), preferences);
            let (ink, muted) = adaptive_ink_pair(InkPolarity::Light, &tokens);
            check(ink, muted, tokens.dark_frost.background, "fallback light");
            let (ink, muted) = adaptive_ink_pair(InkPolarity::Dark, &tokens);
            check(ink, muted, tokens.fallbacks.frost, "fallback dark");
        }
        Ok(())
    }

    #[test]
    fn test_materials_chrome_edges_and_ambient_options() {
        assert!(ChromeEdges::ALL.is_all());
        assert!(ChromeEdges::ALL.any());
        assert!(!ChromeEdges::NONE.any());
        assert!(!ChromeEdges::NONE.is_all());
        assert_eq!(ChromeEdges::default(), ChromeEdges::NONE);
        assert_eq!(
            ChromeEdges::BOTTOM,
            ChromeEdges {
                top: false,
                right: false,
                bottom: true,
                left: false,
            }
        );
        assert!(ChromeEdges::BOTTOM.any() && !ChromeEdges::BOTTOM.is_all());
        assert_eq!(
            ChromeEdges::TOP,
            ChromeEdges {
                top: true,
                right: false,
                bottom: false,
                left: false,
            }
        );
        assert!(ChromeEdges::TOP.any() && !ChromeEdges::TOP.is_all());

        let defaults = AmbientChromeOptions::default();
        assert_eq!(defaults.edges, ChromeEdges::ALL);
        assert!(defaults.paint_fill);
        assert!(defaults.emit_glass_hint);

        let bottom = AmbientChromeOptions::bottom_edge();
        assert_eq!(bottom.edges, ChromeEdges::BOTTOM);
        assert!(bottom.paint_fill);
        assert!(bottom.emit_glass_hint);

        let custom = AmbientChromeOptions::default()
            .with_edges(ChromeEdges::TOP)
            .with_fill(false)
            .with_glass_hint(false);
        assert_eq!(custom.edges, ChromeEdges::TOP);
        assert!(!custom.paint_fill);
        assert!(!custom.emit_glass_hint);
    }

    #[gpui::test]
    fn test_materials_ambient_chrome_configured_renders(cx: &mut gpui::TestAppContext) {
        let tokens = translucent_tokens();
        let (_window, _cx) = cx.add_window_view(|_window, _cx| {
            struct Host {
                tokens: Tokens,
            }

            impl gpui::Render for Host {
                fn render(
                    &mut self,
                    _window: &mut gpui::Window,
                    _cx: &mut gpui::Context<Self>,
                ) -> impl IntoElement {
                    div()
                        .child(ambient_chrome_configured(
                            "chrome-default",
                            div(),
                            12.0,
                            AmbientChromeOptions::default(),
                            &self.tokens,
                        ))
                        .child(ambient_chrome_bottom_edge(
                            "chrome-bottom",
                            div(),
                            0.0,
                            &self.tokens,
                        ))
                        .child(ambient_chrome_configured(
                            "chrome-bare",
                            div(),
                            8.0,
                            AmbientChromeOptions::default()
                                .with_edges(ChromeEdges::NONE)
                                .with_fill(false)
                                .with_glass_hint(false),
                            &self.tokens,
                        ))
                }
            }

            Host { tokens }
        });
    }
}

// endregion: --- Tests

#[cfg(test)]
mod scoped_id_tests {
    #[test]
    fn test_materials_quantize_light_deadband() {
        assert!((super::quantize_light(0.301) - 0.30).abs() < 1e-6);
        assert!((super::quantize_light(0.311) - 0.32).abs() < 1e-6);
    }

    #[test]
    fn test_theme_materials_sea_glass_leave_resets_to_rest_then_skips_distant_moves() {
        // Start at rest: a distant move is skipped.
        let mut at_rest = true;
        assert!(!super::sea_glass_leave_should_reset(at_rest));
        // Pointer moves inside to a non-rest target.
        at_rest = false;
        assert!(super::sea_glass_leave_should_reset(at_rest));
        // First leave resets to rest.
        at_rest = true;
        assert!(!super::sea_glass_leave_should_reset(at_rest));
        // Further distant moves skip.
        assert!(!super::sea_glass_leave_should_reset(at_rest));
    }
}
