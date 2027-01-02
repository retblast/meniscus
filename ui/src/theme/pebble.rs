//! Matte sea-glass and optical clear pebble buttons.
//! Reference: docs/design-guide.md, docs/mocks/tactile-pebble.html.
//! The stable outer hit area contains the projected face and its contents.
use super::controls::{
    FOCUS_MARK, HoverFade, Pressure, block_panel_press, button_press, focus_ring, press_position,
    projected_content, toggled,
};
use super::materials::{blend_toward, paint_soft_light, to_rgba};
use super::optics::{
    cursor_light_proximity, reveal_soft_edge_shadows, sea_glass_edge, sea_glass_fill,
    soft_edge_reveal, soft_edge_reveal_for_light, soft_light_alpha, soft_light_reach,
};
use super::{Color, ControlState, SeaGlassMaterial, Tokens};
use gpui::{
    AnyElement, App, BorderStyle, Bounds, BoxShadow, ClickEvent, Corners, Div, ElementId,
    FontWeight, Hsla, Pixels, Rgba, Role, SharedString, Stateful, Window, canvas, div,
    linear_color_stop, linear_gradient, outline, point, prelude::*, px, rgb, rgba,
};
use std::time::{Duration, Instant};

pub(crate) const HOVER_MARK: Hsla = Hsla {
    h: 0.2,
    s: 1.,
    l: 0.5,
    a: 0.,
};

/// The silhouette of a pebble control.
///
/// The shape only changes the geometry. Every shape uses the same sea-glass
/// face, pointer light, focus ring and projective press physics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// A capsule pill for single-line text, radius half the target height.
    #[default]
    Capsule,

    /// A 1:1 circle for single-element actions such as workspace numbers,
    /// play/pause and tray icons.
    Circle,

    /// A rounded rectangle for multi-line and tall tiles at `radii.button`.
    Rounded,

    /// A compact rounded rectangle at `radii.chip`. Retained for compatibility;
    /// prefer `Circle` for 1:1 actions or `Rounded` for tiles.
    Chip,
}

impl Shape {
    /// The corner radius in logical pixels for this shape.
    pub fn radius(self, tokens: &Tokens) -> f32 {
        match self {
            Self::Capsule | Self::Circle => tokens.controls.target / 2.,
            Self::Rounded => tokens.radii.button,
            Self::Chip => tokens.radii.chip,
        }
    }

    /// The fixed 1:1 side length for `Circle`; other shapes size by content.
    pub(crate) fn box_size(self, tokens: &Tokens) -> Option<f32> {
        (self == Self::Circle).then_some(tokens.controls.target)
    }
}

/// Custom fill, ink and shape for a pebble button.
///
/// All buttons use the same pebble interaction, focus ring and projective
/// press physics. A style only changes the resting fill, ink and silhouette;
/// hover, press and selection still use the shared pebble light and depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Opaque or translucent fill. `None` leaves the button optically clear.
    pub fill: Option<Color>,

    /// Text and icon ink. `None` inherits the surrounding ink.
    pub ink: Option<Color>,

    /// The silhouette used for the face, focus ring and press area.
    pub shape: Shape,

    /// Tint the face and content with the accent (or provided tone) on press.
    /// Set to `false` with [`Style::without_press_tint`] for a clear button
    /// that should show no color when pressed.
    pub press_tint: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fill: None,
            ink: None,
            shape: Shape::default(),
            press_tint: true,
        }
    }
}

impl Style {
    /// A filled pebble with an explicit ink.
    pub fn filled(fill: Color, ink: Color) -> Self {
        Self {
            fill: Some(fill),
            ink: Some(ink),
            ..Self::default()
        }
    }

    /// Set the resting fill.
    pub fn with_fill(mut self, fill: Color) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Set the text and icon ink.
    pub fn with_ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Set the control silhouette.
    pub fn with_shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    /// Control whether pressing applies the light accent tint and ink.
    pub fn with_press_tint(mut self, enabled: bool) -> Self {
        self.press_tint = enabled;
        self
    }

    /// Opt out of press color tinting so a clear button keeps no color on press.
    pub fn without_press_tint(self) -> Self {
        self.with_press_tint(false)
    }

    /// A clear Rounded-Rect Pebble for multi-line tiles.
    pub fn rounded() -> Self {
        Self::default().with_shape(Shape::Rounded)
    }

    /// A clear 1:1 Circle Pebble for single-element actions.
    pub fn circle() -> Self {
        Self::default().with_shape(Shape::Circle)
    }

    /// A clear Capsule Pebble for single-line text.
    pub fn capsule() -> Self {
        Self::default().with_shape(Shape::Capsule)
    }

    /// Show the shared sea-glass background and texture at rest to call
    /// attention to this Pebble (for example, Widget actions, workspace
    /// numbers, and today in the calendar).
    pub fn raised(self, tokens: &Tokens) -> Self {
        self.with_fill(
            tokens
                .ambient
                .background
                .with_opacity(tokens.controls.lighting.level_well),
        )
    }
}

/// Resolve the solid opaque fallback fill for a Pebble using the active
/// tint/accent colour. Idle backgroundless Pebbles remain transparent.
pub(super) fn opaque_fallback_fill(
    fill: Option<Rgba>,
    solid_base: Rgba,
    accent: Rgba,
    selected: bool,
    hovered: bool,
    pressed: bool,
    press_tint: bool,
) -> Option<Rgba> {
    if fill.is_none() && !selected && !hovered && !(pressed && press_tint) {
        return None;
    }
    let base = fill
        .map(|color| Rgba { a: 1., ..color })
        .unwrap_or(solid_base);
    let accent = Rgba { a: 1., ..accent };
    let resolved = if selected && pressed && press_tint {
        blend_toward(base, accent, 0.30)
    } else if selected && hovered {
        blend_toward(base, accent, 0.26)
    } else if selected {
        // Keep selection without adding extra press tint when opted out.
        blend_toward(base, accent, 0.22)
    } else if pressed && press_tint {
        blend_toward(base, accent, 0.14)
    } else if hovered {
        blend_toward(base, accent, 0.08)
    } else {
        base
    };
    Some(resolved)
}

/// CSS color-mix in sRGB interpolates premultiplied channels.
pub(super) fn tint(base: Rgba, accent: Rgba, share: f32) -> Rgba {
    let alpha = base.a * (1. - share) + accent.a * share;
    if alpha == 0. {
        return Rgba::default();
    }
    Rgba {
        a: alpha,
        ..blend_toward(base, accent, accent.a * share / alpha)
    }
}

fn shadow(color: Rgba, x: f32, y: f32, blur: f32, spread: f32, inset: bool) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    }
}

/// The absorbed edge of a sea-glass fill: keep the hue, raise saturation and
/// deepen the tone instead of uniformly darkening toward gray.
pub(super) fn edge_fill(fill: Rgba, material: &SeaGlassMaterial) -> Rgba {
    sea_glass_edge(fill, material)
}

/// Soft inset edge shadows for a sea-glass fill. Blur and spread scale with
/// the material's rim thickness and surface geometry.
pub(super) fn soft_edge_shadows(
    base: Rgba,
    material: &SeaGlassMaterial,
    geometry: f32,
) -> Vec<BoxShadow> {
    let dark = edge_fill(base, material);
    let scale = (geometry.max(1.0) * material.rim_thickness).max(0.1);
    let near = (material.edge_absorption * 5.5).clamp(0.08, 0.85);
    let far = (material.edge_absorption * 2.8).clamp(0.04, 0.55);
    vec![
        shadow(
            Rgba {
                a: dark.a * near,
                ..dark
            },
            0.,
            0.,
            (scale * 0.4).clamp(0.75, 6.0),
            (scale * 0.06).clamp(0.0, 1.5),
            true,
        ),
        shadow(
            Rgba {
                a: dark.a * far,
                ..dark
            },
            0.,
            1.,
            (scale * 1.0).clamp(1.5, 12.0),
            (scale * 0.18).clamp(0.0, 3.0),
            true,
        ),
    ]
}

/// Paint the shared pebble fill texture: a sea-glass gradient fill, soft inset
/// edge shadows and the soft top-left highlight. Callers draw their own drop
/// shadow first when the surface needs one.
#[expect(
    clippy::too_many_arguments,
    reason = "bounds, fill, light, material and fallback flags are explicit paint inputs"
)]
pub(crate) fn paint_fill_texture(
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
    super::materials::paint_sea_glass_texture(
        window,
        bounds,
        radius,
        fill,
        light,
        material,
        solid_fallback,
        reduced_motion,
        high_contrast,
    );
}

/// Paint a bright sea-glass bead for a knob or thumb. Keeps a high-opacity
/// body so the track cannot bleed through, then adds the shared soft inset
/// edge absorption and specular sheen.
#[expect(
    clippy::too_many_arguments,
    reason = "bounds, fill, light, material and fallback flags are explicit paint inputs"
)]
pub(crate) fn paint_bead_texture(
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
    if solid_fallback || high_contrast {
        window.paint_quad(gpui::fill(bounds, fill).corner_radii(corner));
        return;
    }
    let body = Rgba {
        a: fill.a.max(0.94),
        ..fill
    };
    let top = blend_toward(
        body,
        Rgba {
            a: body.a,
            ..rgb(0xffffff)
        },
        0.04,
    );
    let gradient = linear_gradient(
        180.,
        linear_color_stop(body, 0.),
        linear_color_stop(top, 1.),
    );
    window.paint_quad(gpui::fill(bounds, gradient).corner_radii(corner));
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    if w <= 0. || h <= 0. {
        return;
    }
    let geometry = w.min(h);
    let edge_base = Rgba {
        a: material.edge_absorption.clamp(0., 1.),
        ..body
    };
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
        &reveal_soft_edge_shadows(soft_edge_shadows(edge_base, material, geometry), reveal),
    );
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
                ..rgb(0xffffff)
            },
        );
    }
}

pub(super) struct Face {
    pub(super) top: Rgba,
    pub(super) bottom: Rgba,
    pub(super) shadows: Vec<BoxShadow>,
    pub(super) highlight: f32,
    material: SeaGlassMaterial,
    edge_tint: Rgba,
}

pub(super) fn face(state: ControlState, tokens: &Tokens) -> Option<Face> {
    use ControlState::*;
    let accent = to_rgba(tokens.accent);
    let material = tokens.sea_glass;
    let edge_tint = tint(to_rgba(tokens.utility.background), accent, 0.14);
    let (base, shadows, highlight) = match state {
        Resting | Disabled => return None,
        Hovered | Focused => (
            Rgba::default(),
            vec![shadow(rgba(0x182a3814), 0., 2., 6., 0., false)],
            0.22,
        ),
        Selected => (
            tint(to_rgba(tokens.utility.background), accent, 0.20),
            vec![shadow(rgba(0x182a3818), 0., 2., 6., 0., false)],
            0.,
        ),
        // Pressing applies a light accent tint by default while keeping the
        // tighter shadow, sheen and projective recess. Clear opt-out buttons
        // use `clear_pressed_face` / `Style::without_press_tint`.
        Pressed => (
            tint(to_rgba(tokens.utility.background), accent, 0.14),
            vec![shadow(rgba(0x182a3824), 0., 1., 3., 0., false)],
            0.14,
        ),
    };
    Some(Face {
        top: sea_glass_fill(base, 0.0, &material),
        bottom: sea_glass_fill(base, 1.0, &material),
        shadows,
        highlight,
        material,
        edge_tint,
    })
}

/// The optically clear pressed face for buttons that opt out of press tinting.
/// It keeps the tighter shadow, sheen and projective recess of `Pressed`
/// without the accent tint.
pub(super) fn clear_pressed_face(tokens: &Tokens) -> Face {
    let material = tokens.sea_glass;
    let accent = to_rgba(tokens.accent);
    let edge_tint = tint(to_rgba(tokens.utility.background), accent, 0.14);
    Face {
        top: sea_glass_fill(Rgba::default(), 0.0, &material),
        bottom: sea_glass_fill(Rgba::default(), 1.0, &material),
        shadows: vec![shadow(rgba(0x182a3824), 0., 1., 3., 0., false)],
        highlight: 0.14,
        material,
        edge_tint,
    }
}

impl Face {
    pub(super) fn paint(
        &self,
        bounds: Bounds<Pixels>,
        light: [f32; 2],
        opacity: f32,
        radius: f32,
        edge_reveal: f32,
        window: &mut Window,
    ) {
        let corner_px = px(radius).min(bounds.size.width.min(bounds.size.height) / 2.);
        let corner = Corners::all(corner_px);
        let fade = |c: Rgba| Rgba {
            a: c.a * opacity,
            ..c
        };
        let mut shadows = self.shadows.clone();
        for shadow in &mut shadows {
            shadow.color.a *= opacity;
        }
        let has_fill = self.top.a > 0. || self.bottom.a > 0.;
        let w = f32::from(bounds.size.width);
        let h = f32::from(bounds.size.height);
        let geometry = w.min(h);
        if has_fill {
            window.paint_drop_shadows(bounds, corner, &shadows);
            let fill = linear_gradient(
                180.,
                linear_color_stop(fade(self.top), 0.),
                linear_color_stop(fade(self.bottom), 1.),
            );
            window.paint_quad(gpui::fill(bounds, fill).corner_radii(corner_px));
            shadows.extend(soft_edge_shadows(fade(self.top), &self.material, geometry));
        } else if self.material.edge_absorption > 0. && self.material.rim_thickness > 0. {
            // Keep the center optically clear while a faint absorbed rim still
            // reveals the tumbled-glass edge on hover and press.
            let edge_base = Rgba {
                a: (self.material.edge_absorption * 2.5).clamp(0.18, 0.55),
                ..self.edge_tint
            };
            let mut edge_shadows = soft_edge_shadows(edge_base, &self.material, geometry);
            for shadow in &mut edge_shadows {
                shadow.color.a *= opacity * edge_reveal;
            }
            shadows.extend(edge_shadows);
        }
        window.paint_inset_shadows(bounds, corner, &shadows);
        if self.highlight > 0. {
            let highlight = self.highlight
                * (soft_light_alpha(&self.material) / soft_light_alpha(&SeaGlassMaterial::light()))
                    .clamp(0.0, 4.0);
            paint_soft_light(
                window,
                bounds,
                radius,
                light,
                soft_light_reach(&self.material, w, h),
                fade(Rgba {
                    a: highlight,
                    ..rgb(0xffffff)
                }),
            );
        }
    }
}

/// Supply a stable ID and an accessible name, including for icon-only tools.
/// Use Some(false) for an unselected toggle and None for a momentary action.
pub fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: Option<bool>,
    enabled: bool,
    tokens: &Tokens,
    activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    button_with_style(
        id,
        label,
        content,
        selected,
        enabled,
        Style::default(),
        tokens,
        activate,
    )
}

/// A pebble button with a custom fill and ink. This is the only button
/// interaction and shape; use [`Style::default`] for an optically clear tool.
#[expect(
    clippy::too_many_arguments,
    reason = "button id, label, content, state, style, tokens and callback are explicit UI inputs"
)]
pub fn button_with_style(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    selected: Option<bool>,
    enabled: bool,
    style: Style,
    tokens: &Tokens,
    activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    button_with_role(
        id,
        label,
        content,
        selected,
        selected,
        enabled,
        style,
        Role::Button,
        tokens,
        activate,
    )
}

/// Build one pebble control with an explicit accessibility role.
#[expect(
    clippy::too_many_arguments,
    reason = "role-aware pebble controls share the same id, state, style, tokens and callback inputs"
)]
pub(crate) fn button_with_role(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    aria_selected: Option<bool>,
    selected: Option<bool>,
    enabled: bool,
    style: Style,
    role: Role,
    tokens: &Tokens,
    activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let radius = style.shape.radius(tokens);
    let padding = match style.shape {
        Shape::Circle => px(0.),
        Shape::Chip => px(tokens.spacing.scale[3]),
        Shape::Capsule | Shape::Rounded => px(tokens.spacing.scale[5]),
    };
    let control = control_with_face(
        id,
        label,
        content,
        aria_selected,
        selected,
        enabled,
        style,
        role,
        radius,
        padding,
        tokens,
    );
    if enabled {
        control.on_click(activate).into_any_element()
    } else {
        control.into_any_element()
    }
}

/// Low-level pebble face controller shared by buttons, segmented choices and
/// dock tiles. The outer control keeps the pointer and keyboard hit target;
/// the inner face and its contents move together under projective press.
#[expect(
    clippy::too_many_arguments,
    reason = "low-level face builder exposes id, state, role, geometry, tokens and content"
)]
pub(crate) fn control_with_face(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    content: impl IntoElement,
    aria_toggled: Option<bool>,
    selected: Option<bool>,
    enabled: bool,
    style: Style,
    role: Role,
    radius: f32,
    padding: Pixels,
    tokens: &Tokens,
) -> Stateful<Div> {
    let ink = style.ink.map(to_rgba);
    let control = div()
        .id(ElementId::from(id.into()))
        .role(role)
        .aria_label(label)
        .when_some(aria_toggled, |d, v| d.aria_toggled(toggled(v)))
        .relative()
        .flex()
        .items_stretch()
        .rounded(px(radius))
        .when_some(style.shape.box_size(tokens), |control, side| {
            control.size(px(side)).flex_shrink_0()
        })
        .min_h(px(tokens.controls.target))
        .min_w(px(tokens.controls.target));
    let press_tint_ink = enabled && style.press_tint && ink.is_none();
    let control = if enabled {
        control
            .focusable()
            .tab_index(0)
            .hover(|s| s.text_bg(HOVER_MARK))
            .when(press_tint_ink, |control| {
                control.active(|s| s.text_color(to_rgba(tokens.accent_ink)))
            })
    } else {
        control
    };
    let control = attach_face(control, radius, tokens, enabled, move |layer| {
        div()
            .relative()
            .w_full()
            .min_h(px(tokens.controls.target))
            .px(padding)
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius))
            .font_weight(FontWeight::SEMIBOLD)
            .when_some(ink, |face, ink| face.text_color(ink))
            .when(selected == Some(true) && ink.is_none(), |face| {
                face.text_color(to_rgba(tokens.accent_ink))
            })
            .child(face_layer(selected, enabled, style, radius, tokens))
            .when_some(layer, |face, layer| face.child(layer))
            .child(content)
            .into_any_element()
    });
    if enabled {
        focus_ring(control, radius, tokens)
    } else {
        block_panel_press(control.opacity(0.5))
    }
}

/// Add the shared projective pressure pipeline to a composed control.
///
/// The caller keeps the outer hit target and accessibility state. The face,
/// pressure layer and content move together inside `build_inner`. Passive
/// controls pass `interactive = false` and receive no pressure tracker.
pub(crate) fn attach_face(
    control: Stateful<Div>,
    radius: f32,
    tokens: &Tokens,
    interactive: bool,
    build_inner: impl FnOnce(Option<AnyElement>) -> AnyElement,
) -> Stateful<Div> {
    if !interactive {
        return control.child(crate::theme::compositor::chrome_layer(build_inner(None)));
    }
    let pressure = Pressure::projective(tokens);
    let layer = pressure.layer(radius, tokens).into_any_element();
    let inner = build_inner(Some(layer));
    let padding = px(tokens.controls.lighting.press_offset + 2.);
    let effect = pressure.projection(tokens, padding);
    let control = pressure.track(control);
    let inner = crate::theme::compositor::chrome_layer(inner);
    control.child(projected_content(inner, effect))
}

/// The painted face layer of a pebble control.
pub(crate) fn face_layer(
    selected: Option<bool>,
    enabled: bool,
    style: Style,
    radius: f32,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let fill = style.fill.map(to_rgba);
    let motion = tokens.motion;
    let material = tokens.sea_glass;
    let prefs = tokens.preferences();
    let duration = if prefs.reduced_motion {
        Duration::ZERO
    } else {
        motion.durations.small
    };
    let selected_face = face(ControlState::Selected, tokens);
    let hover_face = face(ControlState::Hovered, tokens);
    let press_face = if style.press_tint {
        face(ControlState::Pressed, tokens)
    } else {
        Some(clear_pressed_face(tokens))
    };
    let solid_fill = to_rgba(tokens.fallbacks.utility);
    let accent_color = to_rgba(tokens.accent);
    let edge_color = to_rgba(tokens.fallbacks.edge);
    let solid_fallback = tokens.uses_solid_fallbacks();
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            crate::theme::compositor::record_bounds(
                window,
                bounds,
                radius,
                crate::theme::SurfaceTag::Frost,
                prefs,
            );
            if !enabled {
                return;
            }
            let mark = window.text_style().background_color;
            let hovered = mark == Some(HOVER_MARK) || mark == Some(FOCUS_MARK);
            let press = button_press(window, cx, bounds, &motion);
            let rest = [0.30, 0.10];
            let (amount, last_light) =
                window.with_global_id("pebble-hover".into(), |id, window| {
                    window.with_element_state(
                        id,
                        |previous: Option<(HoverFade, [f32; 2])>, window| {
                            let now = Instant::now();
                            let target = if hovered { 1. } else { 0. };
                            let (mut fade, previous_light) =
                                previous.unwrap_or_else(|| (HoverFade::new(0., target, now), rest));
                            if fade.target() != target {
                                fade = HoverFade::new(fade.amount(now, duration), target, now);
                            }
                            let last_light = if mark == Some(HOVER_MARK) {
                                press_position(bounds, window.mouse_position())
                            } else if press.amount > 0. {
                                press_position(bounds, press.position)
                            } else {
                                previous_light
                            };
                            let amount = fade.amount(now, duration);
                            if amount != target {
                                window.request_animation_frame();
                            }
                            ((amount, last_light), (fade, last_light))
                        },
                    )
                });
            let pos = if prefs.reduced_motion || prefs.high_contrast {
                rest
            } else if press.amount > 0. {
                press_position(bounds, press.position)
            } else if amount > 0. {
                last_light
            } else {
                rest
            };
            let active = press.amount.clamp(0., 1.);
            let corner = px(radius).min(bounds.size.width.min(bounds.size.height) / 2.);
            if solid_fallback && !prefs.high_contrast {
                if let Some(resolved) = opaque_fallback_fill(
                    fill,
                    solid_fill,
                    accent_color,
                    selected == Some(true),
                    hovered,
                    active > 0.,
                    style.press_tint,
                ) {
                    window.paint_quad(gpui::fill(bounds, resolved).corner_radii(corner));
                }
                return;
            }
            if let Some(fill) = fill {
                if !solid_fallback {
                    window.paint_drop_shadows(
                        bounds,
                        Corners::all(corner),
                        &[shadow(rgba(0x182a3818), 0., 1., 3., 0., false)],
                    );
                }
                paint_fill_texture(
                    window,
                    bounds,
                    radius,
                    fill,
                    [0.30, 0.10],
                    &material,
                    solid_fallback,
                    prefs.reduced_motion,
                    prefs.high_contrast,
                );
            }
            if prefs.high_contrast {
                if fill.is_some() || selected == Some(true) || hovered || active > 0. {
                    window.paint_quad(
                        outline(bounds, edge_color, BorderStyle::Solid).corner_radii(corner),
                    );
                }
                return;
            }
            for (layer, opacity) in [
                (
                    &selected_face,
                    if selected == Some(true) {
                        (1. - active) * (1. - 0.12 * amount)
                    } else {
                        0.
                    },
                ),
                (
                    &hover_face,
                    if selected == Some(true) {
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
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    let proximity =
                        cursor_light_proximity(pos, w, h, soft_light_reach(&material, w, h));
                    let edge_reveal = soft_edge_reveal(
                        proximity,
                        opacity,
                        prefs.reduced_motion,
                        solid_fallback,
                        prefs.high_contrast,
                    );
                    layer.paint(bounds, pos, opacity, radius, edge_reveal, window);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, Window};

    #[gpui::test]
    fn test_pebble_button_chrome_routes_to_active_effect_layer(cx: &mut TestAppContext) {
        struct ButtonView {
            split: bool,
        }

        impl Render for ButtonView {
            fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
                window.set_compositor_layer_split(if self.split {
                    gpui::CompositorLayerSplit::OVERLAY
                } else {
                    gpui::CompositorLayerSplit::default()
                });
                let tokens = Tokens::default();
                div().size_full().child(button(
                    "routing-button",
                    "Click",
                    div().child("Label"),
                    None,
                    true,
                    &tokens,
                    |_, _, _| {},
                ))
            }
        }

        let split = cx.add_window(|_, _| ButtonView { split: true });
        let result = split.update(cx, |_, window, _| {
            assert!(
                !window.painted_overlay_quads().is_empty(),
                "pebble chrome should paint on the overlay layer"
            );
        });
        assert!(result.is_ok(), "window update should succeed");

        let unsplit = cx.add_window(|_, _| ButtonView { split: false });
        let result = unsplit.update(cx, |_, window, _| {
            assert!(window.painted_overlay_quads().is_empty());
            assert!(!window.painted_quads().is_empty());
        });
        assert!(result.is_ok(), "window update should succeed");
    }

    #[test]
    fn test_pebble_face_states() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tokens = Tokens::default();
        let material = tokens.sea_glass;
        for state in [ControlState::Disabled, ControlState::Resting] {
            assert!(face(state, &tokens).is_none());
        }
        let raised = face(ControlState::Hovered, &tokens).ok_or("Missing hover")?;
        let pressed = face(ControlState::Pressed, &tokens).ok_or("Missing press")?;
        let selected = face(ControlState::Selected, &tokens).ok_or("Missing selection")?;
        assert!(raised.shadows.iter().any(|s| !s.inset));
        assert!(selected.shadows.iter().all(|s| !s.inset));
        assert!(pressed.shadows.iter().all(|s| !s.inset));
        assert_eq!(selected.highlight, 0.);
        // Hover stays optically clear; pressed applies a light accent tint.
        assert_eq!((raised.top.a, raised.bottom.a), (0., 0.));
        assert!(pressed.top.a > 0.);
        assert!(pressed.bottom.a > pressed.top.a);
        assert_eq!(
            pressed.top.a,
            crate::theme::optics::sea_glass_alpha(
                tint(
                    to_rgba(tokens.utility.background),
                    to_rgba(tokens.accent),
                    0.14
                )
                .a,
                0.0,
                &material,
            )
        );
        // The clear pressed face stays optically clear with the same tighter
        // shadow as the tinted pressed face.
        let pressed_clear = clear_pressed_face(&tokens);
        assert_eq!((pressed_clear.top.a, pressed_clear.bottom.a), (0., 0.));
        assert_eq!(pressed_clear.highlight, pressed.highlight);
        assert_eq!(pressed_clear.shadows.len(), pressed.shadows.len());
        assert_eq!(
            pressed_clear.shadows[0].blur_radius,
            pressed.shadows[0].blur_radius
        );
        assert!(pressed.shadows[0].blur_radius < raised.shadows[0].blur_radius);
        // The interior follows 1 - transmittance and the rim absorbs more.
        assert!(selected.bottom.a > selected.top.a);
        assert!(selected.top.a > 0.);
        assert_eq!(
            selected.top.a,
            crate::theme::optics::sea_glass_alpha(
                tint(
                    to_rgba(tokens.utility.background),
                    to_rgba(tokens.accent),
                    0.20
                )
                .a,
                0.0,
                &material,
            )
        );
        assert!(raised.shadows[0].blur_radius > pressed.shadows[0].blur_radius);
        assert!(raised.highlight < 0.35);
        assert!(pressed.highlight < 0.25);
        assert_eq!(
            face(ControlState::Focused, &tokens)
                .ok_or("Missing focus")?
                .top,
            raised.top
        );
        let edge = edge_fill(selected.top, &material);
        let before = selected.top.r.min(selected.top.g).min(selected.top.b)
            / selected.top.r.max(selected.top.g).max(selected.top.b);
        let after = edge.r.min(edge.g).min(edge.b) / edge.r.max(edge.g).max(edge.b);
        assert!(after < before, "edge saturation should rise");
        assert!(edge.a > selected.top.a);
        assert!(edge.r < selected.top.r);
        assert!(edge.g < selected.top.g);
        assert!(edge.b < selected.top.b);
        Ok(())
    }

    #[test]
    fn test_pebble_shape_radii_and_box_sizes() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let tokens = Tokens::default();
        assert_eq!(Shape::Capsule.radius(&tokens), tokens.controls.target / 2.);
        assert_eq!(Shape::Circle.radius(&tokens), tokens.controls.target / 2.);
        assert_eq!(Shape::Rounded.radius(&tokens), tokens.radii.button);
        assert_eq!(Shape::Chip.radius(&tokens), tokens.radii.chip);
        assert_ne!(Shape::Capsule, Shape::Circle);
        assert_ne!(Shape::Circle, Shape::Rounded);
        assert_eq!(Style::default().shape, Shape::Capsule);
        assert_eq!(Style::rounded().shape, Shape::Rounded);
        assert_eq!(Style::circle().shape, Shape::Circle);
        assert_eq!(Style::capsule().shape, Shape::Capsule);
        assert_eq!(
            Shape::Circle.box_size(&tokens),
            Some(tokens.controls.target)
        );
        assert_eq!(Shape::Capsule.box_size(&tokens), None);
        assert_eq!(Shape::Rounded.box_size(&tokens), None);
        Ok(())
    }

    #[test]
    fn test_pebble_soft_edge_shadows_follow_material()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let light_material = SeaGlassMaterial::light();
        let dark_material = SeaGlassMaterial::dark();
        let clear = |material: &SeaGlassMaterial| Rgba {
            a: material.edge_absorption,
            ..rgb(0xffffff)
        };
        let light = soft_edge_shadows(clear(&light_material), &light_material, 32.);
        let dark = soft_edge_shadows(clear(&dark_material), &dark_material, 32.);
        assert_eq!(light.len(), 2);
        assert!(light.iter().all(|shadow| shadow.inset));
        assert!(dark[0].color.a > light[0].color.a);
        let thick_material = SeaGlassMaterial {
            rim_thickness: 0.30,
            ..light_material
        };
        let thick = soft_edge_shadows(clear(&thick_material), &thick_material, 32.);
        assert!(thick[0].blur_radius > light[0].blur_radius);
        assert!(thick[1].spread_radius > light[1].spread_radius);
        Ok(())
    }

    #[test]
    fn test_pebble_raised_style_and_opaque_fallback_use_accent() {
        let tokens = Tokens::default();
        let raised = Style::circle().raised(&tokens);
        assert_eq!(raised.shape, Shape::Circle);
        assert!(raised.fill.is_some());

        let base = to_rgba(tokens.fallbacks.utility);
        let accent = to_rgba(tokens.accent);
        // Idle backgroundless buttons stay transparent even in opaque fallback.
        assert_eq!(
            opaque_fallback_fill(None, base, accent, false, false, false, true),
            None
        );
        let hovered = opaque_fallback_fill(None, base, accent, false, true, false, true);
        let pressed = opaque_fallback_fill(None, base, accent, false, false, true, true);
        let selected = opaque_fallback_fill(None, base, accent, true, false, false, true);
        let selected_pressed = opaque_fallback_fill(None, base, accent, true, false, true, true);
        assert_eq!(
            hovered,
            Some(blend_toward(base, Rgba { a: 1., ..accent }, 0.08))
        );
        assert_eq!(
            pressed,
            Some(blend_toward(base, Rgba { a: 1., ..accent }, 0.14))
        );
        assert_eq!(
            selected,
            Some(blend_toward(base, Rgba { a: 1., ..accent }, 0.22))
        );
        assert_eq!(
            selected_pressed,
            Some(blend_toward(base, Rgba { a: 1., ..accent }, 0.30))
        );
        // Raised buttons keep their opaque base fill at rest and tint on selection.
        let fill = raised.fill.map(to_rgba);
        assert_eq!(
            opaque_fallback_fill(fill, base, accent, false, false, false, true).map(|c| c.a),
            Some(1.)
        );
        assert_ne!(
            opaque_fallback_fill(fill, base, accent, false, false, false, true),
            opaque_fallback_fill(fill, base, accent, true, false, false, true)
        );
        assert!(Style::default().press_tint);
        assert!(!Style::default().without_press_tint().press_tint);
        assert!(!Style::default().with_press_tint(false).press_tint);
        assert!(
            Style::default()
                .without_press_tint()
                .with_press_tint(true)
                .press_tint
        );
        assert_eq!(
            opaque_fallback_fill(None, base, accent, false, false, true, false),
            None
        );
        assert_eq!(
            opaque_fallback_fill(None, base, accent, true, false, true, false),
            Some(blend_toward(base, Rgba { a: 1., ..accent }, 0.22))
        );
        assert_eq!(
            opaque_fallback_fill(fill, base, accent, false, false, true, false).map(|c| c.a),
            Some(1.)
        );
    }
}
