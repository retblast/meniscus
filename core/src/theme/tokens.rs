//! The resolved tokens views draw with: the Meniscus token set under the
//! user's appearance preferences and the wallpaper accent.
//!
//! Resolution applies two of the design language's rules. Each translucent
//! material's tint opacity starts at its floor, the user's setting or the
//! token, and rises until the darkest ink reads on it, and text whose
//! designed ink would not read there takes a darker one (sections 7.1 and 8,
//! see `contrast` and [`TextInks`]). And the least concentric corner radius
//! comes from the user's setting or the token (section 3, see
//! [`Radii::concentric`]).

use crate::theme::color::{Color, MIN_MARK_CONTRAST, MIN_TEXT_CONTRAST, Opacity};
use crate::theme::contrast::{Backdrop, Surface};
use crate::theme::meniscus::{Controls, Fallbacks, Meniscus, Palette, Radii, Spacing, WindowRim};
use crate::theme::motion::Motion;
use crate::theme::preferences::Preferences;
use crate::theme::surface_tag::BlurCapability;

/// Shared optical parameters for every translucent sea-glass surface.
///
/// The values are normalized presets. Light and dark mode differ only in
/// transmittance and edge absorption; the remaining optics stay the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaGlassMaterial {
    /// Fraction of backdrop light passing through the interior, `0..=1`.
    /// The complement, `1.0 - transmittance`, drives the base interior density.
    pub transmittance: f32,

    /// Extra absorption optical depth at the perimeter, `0..=1`.
    pub edge_absorption: f32,

    /// Internal frosted diffusion strength, `0..=1`.
    pub scattering: f32,

    /// Specular highlight spread and softness, `0..=1`.
    pub surface_roughness: f32,

    /// Fractional rim thickness for inset edge shadows, `0..=1`.
    pub rim_thickness: f32,

    /// Internal light lift and backlight bleed, `0..=1`.
    pub backlight_intensity: f32,
}

impl SeaGlassMaterial {
    /// The light-mode preset.
    pub const fn light() -> Self {
        Self {
            transmittance: 0.75,
            edge_absorption: 0.10,
            scattering: 0.75,
            surface_roughness: 0.25,
            rim_thickness: 0.15,
            backlight_intensity: 0.25,
        }
    }

    /// The dark-mode preset.
    pub const fn dark() -> Self {
        Self {
            transmittance: 0.50,
            edge_absorption: 0.20,
            scattering: 0.75,
            surface_roughness: 0.25,
            rim_thickness: 0.15,
            backlight_intensity: 0.25,
        }
    }

    /// Resolve the preset for the active light or dark theme.
    pub const fn for_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

/// River Slate: the opaque mineral companion to sea glass for solid surfaces.
///
/// The presets are the light and dark bases before the active accent is
/// lightly mixed in. Tabs and cards share the same stone so active sheets,
/// inactive tabs and paper cards read as one material family.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverSlate {
    /// Active primary solid surface face.
    pub face: Color,

    /// Crisp cool-slate border for active solids.
    pub border: Color,

    /// High-contrast slate ink on the active face.
    pub ink: Color,

    /// Subtle top-edge light bevel.
    pub bevel: Color,

    /// Recessed solid face for inactive folder tabs.
    pub inactive_face: Color,

    /// Softer border for recessed inactive tabs.
    pub inactive_border: Color,

    /// Muted slate ink on inactive tabs.
    pub inactive_ink: Color,

    /// Soft bottom inset tuck shadow for inactive tabs.
    pub tuck: Color,

    /// Matte honed roughness, `0..=1` (higher = softer, broader sheen).
    pub surface_roughness: f32,

    /// Subtle mineral grain tile opacity, `0..=1`.
    pub grain_intensity: f32,

    /// Fractional white mix for the top edge of the stone gradient.
    pub top_lift: f32,

    /// Fractional black mix for the bottom edge of the stone gradient.
    pub bottom_shade: f32,

    /// Strength of the top chamfer bevel and bottom inner edge shade, `0..=1`.
    pub bevel_strength: f32,

    /// Alpha strength of the recessed inactive tab tuck shadow, `0..=1`.
    pub tuck_depth: f32,
}

impl RiverSlate {
    /// The light-mode River Slate preset.
    pub const fn light() -> Self {
        Self {
            face: Color::from_rgb(0xE9, 0xEE, 0xF0),
            border: Color::from_rgb(0xC5, 0xD1, 0xD8),
            ink: Color::from_rgb(0x23, 0x2B, 0x30),
            bevel: Color::new(0xFF, 0xFF, 0xFF, 0x99),
            inactive_face: Color::from_rgb(0xDC, 0xE3, 0xE7),
            inactive_border: Color::from_rgb(0xCF, 0xD8, 0xDD),
            inactive_ink: Color::from_rgb(0x4E, 0x5B, 0x64),
            tuck: Color::new(0x1B, 0x26, 0x2C, 0x30),
            surface_roughness: 0.58,
            grain_intensity: 0.055,
            top_lift: 0.35,
            bottom_shade: 0.09,
            bevel_strength: 0.78,
            tuck_depth: 0.24,
        }
    }

    /// The dark-mode River Slate preset.
    pub const fn dark() -> Self {
        Self {
            face: Color::from_rgb(0x20, 0x26, 0x2B),
            border: Color::from_rgb(0x32, 0x3D, 0x45),
            ink: Color::from_rgb(0xE6, 0xEC, 0xEF),
            bevel: Color::new(0xFF, 0xFF, 0xFF, 0x2E),
            inactive_face: Color::from_rgb(0x18, 0x1D, 0x21),
            inactive_border: Color::from_rgb(0x26, 0x2F, 0x36),
            inactive_ink: Color::from_rgb(0x9A, 0xA8, 0xB2),
            tuck: Color::new(0x00, 0x00, 0x00, 0x66),
            surface_roughness: 0.72,
            grain_intensity: 0.036,
            top_lift: 0.04,
            bottom_shade: 0.07,
            bevel_strength: 0.26,
            tuck_depth: 0.40,
        }
    }

    /// Resolve the preset for the active light or dark theme.
    pub const fn for_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    /// Top stop of the stone tonal gradient for `face`.
    pub fn gradient_top(&self, face: Color) -> Color {
        face.mix(Color::white(), self.top_lift)
    }

    /// Bottom stop of the stone tonal gradient for `face`.
    pub fn gradient_bottom(&self, face: Color) -> Color {
        face.mix(Color::black(), self.bottom_shade)
    }

    /// Top inset highlight bevel color scaled by `bevel_strength`.
    pub fn chamfer_light(&self) -> Color {
        let alpha = (self.bevel_strength.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::new(0xFF, 0xFF, 0xFF, alpha)
    }

    /// Top inset highlight bevel color tuned for `face`.
    ///
    /// Dark custom faces (such as a `#242424` terminal tab) rendered under a
    /// light theme scale the white bevel down so it stays subtle.
    pub fn chamfer_light_for(&self, face: Color) -> Color {
        let base = if face.luminance() < 0.35 && self.face.luminance() >= 0.35 {
            self.bevel_strength / 3.0
        } else {
            self.bevel_strength
        };
        let alpha = (base.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::new(0xFF, 0xFF, 0xFF, alpha)
    }

    /// Bottom inset edge shade color scaled by `bevel_strength`.
    pub fn chamfer_shade(&self) -> Color {
        let scale = if self.face.luminance() < 0.35 {
            0.58
        } else {
            0.22
        };
        let alpha = (self.bevel_strength.clamp(0.0, 1.0) * scale * 255.0).round() as u8;
        Color::new(0x1B, 0x26, 0x2C, alpha)
    }

    /// Recessed inactive tab tuck shadow color scaled by `tuck_depth`.
    pub fn tuck_shadow(&self) -> Color {
        let alpha = (self.tuck_depth.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::new(self.tuck.red, self.tuck.green, self.tuck.blue, alpha)
    }

    /// Tint the stone faces lightly with the active accent while keeping the
    /// borders, ink and bevel neutral slate.
    pub fn with_accent(self, accent: Color) -> Self {
        const ACCENT_MIX: f32 = 0.05;
        Self {
            face: self.face.mix(accent, ACCENT_MIX),
            inactive_face: self.inactive_face.mix(accent, ACCENT_MIX),
            ..self
        }
    }
}

/// Shape density for borders and corners.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shape {
    /// Slightly rounded.
    Rounded,

    /// Fully rounded / pill-shaped.
    Pill,
}

/// Material type: the role a surface plays.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MaterialType {
    /// Background dock frame, quiet indicators.
    Ambient,

    /// Launcher navigation and quick-setting lists.
    Utility,

    /// Search fields, sustained reading, detailed configuration.
    Paper,

    /// One main action in the current panel.
    Droplet,

    /// Toasts, menus, popovers, OSD.
    Frost,
}

/// Controls whether a surface inherits the active accent tint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TintPolicy {
    /// Apply the role's accent tint share, clamped for text contrast.
    #[default]
    Inherit,

    /// Preserve the exact base color for an explicit reason (for example
    /// `"semantic danger"`, `"media viewport"`, `"color swatch"`, or
    /// `"terminal palette"`).
    Untintable { reason: &'static str },
}

impl TintPolicy {
    /// Construct an untintable policy with a short technical reason.
    pub const fn untintable(reason: &'static str) -> Self {
        Self::Untintable { reason }
    }

    /// Return the opt-out reason when untintable.
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Inherit => None,
            Self::Untintable { reason } => Some(reason),
        }
    }
}

/// Interaction state of a control.
///
/// Each state has its own signal (section 5.1: colour is never the only
/// one). `Focused` is where the keyboard is and nothing else: it draws the
/// focus ring. `Selected` is the chosen row or tab: it draws the selection
/// hug. A control that is on is a toggle, and a failure is danger ink with
/// an icon, so neither is a state here.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum ControlState {
    #[default]
    Resting,
    Hovered,

    /// Keyboard focus.
    Focused,

    /// The chosen one of a set, such as a list's selected row.
    Selected,
    Pressed,
    Disabled,
}

/// One resolved material.
#[derive(Clone, Copy, Debug)]
pub struct MaterialToken {
    pub shape: Shape,
    pub radius: f32,
    pub background: Color,
    pub border: Option<Color>,
    pub text: Color,
}

/// Focus token: the accent in use, and the ring keyboard focus draws.
#[derive(Clone, Copy, Debug)]
pub struct FocusToken {
    /// The accent in use, for an input's focused border.
    pub color: Color,

    /// The ring's colour: the accent at the ring's opacity.
    pub ring: Color,

    /// The ring's width in px.
    pub width: f32,

    /// The gap between a control and its ring in px.
    pub gap: f32,
}

/// The selection hug, resolved: what a selected row or tab draws.
#[derive(Clone, Copy, Debug)]
pub struct SelectionToken {
    /// The hug's fill, raised until `text` reads on it over frost.
    pub fill: Color,

    /// The hug's border, the accent at the token's opacity.
    pub border: Color,

    /// The label's ink, the accent ink. The label is bold.
    pub text: Color,
}

/// The tint opacities the translucent materials are drawn at, after the
/// contrast rule raised them from their floors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Opacities {
    pub glass: Opacity,
    pub frost: Opacity,
}

/// The inks text is drawn in on the translucent materials.
///
/// A material's tint rises only until its inks read on it. Each role below
/// is its designed ink where that reads at 4.5:1 on the material over what
/// is behind it. Where it does not, primary text takes whichever of the
/// theme's dark or light ink reads better (black or white), and secondary
/// text takes its material's primary text. Text therefore always reads, and
/// the material stays as thin as its darkest text allows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextInks {
    /// Primary text on ambient glass, such as the bar's window title.
    /// Designed: `colors.ink_glass`.
    pub glass: Color,

    /// Secondary text on ambient glass. Designed: `colors.ink_glass_2`.
    pub glass_2: Color,

    /// Secondary text on frost. Designed: `colors.ink_2`.
    pub frost_2: Color,
}

/// A compositor hint about what is behind one chrome element.
///
/// Meniscus owns the ink choice; the hint supplies the evidence. A
/// [`InkHint::Backdrop`] is the effective range behind the element after blur
/// and stacked layers, and Meniscus picks the candidate ink that reads on it.
/// [`InkHint::SafeInk`] is the compositor's commitment that a particular ink
/// meets a contrast ratio; Meniscus accepts it only when the guarantee meets
/// the required ratio.
#[derive(Clone, Copy, Debug)]
pub enum InkHint {
    /// The effective darkest and lightest colors behind the element.
    Backdrop(Backdrop),

    /// The compositor guarantees `ink` meets `min_ratio` on the element.
    SafeInk {
        /// The guaranteed ink.
        ink: Color,

        /// The guaranteed contrast ratio, e.g. `MIN_TEXT_CONTRAST`.
        min_ratio: f32,
    },
}

/// Why an element could not be given an ink from a hint.
///
/// This is not an opaque-material fallback. The caller should request a finer
/// hint or a minimal local adjustment, or use a material that is already
/// opaque by design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkInsufficient {
    /// The contrast ratio that was required.
    pub min_ratio: f32,

    /// Why no ink was chosen.
    pub reason: InkInsufficientReason,
}

/// The reason an element could not be given an ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InkInsufficientReason {
    /// No candidate met the required ratio on the hinted backdrop.
    NoCandidate,

    /// The material is opaque, so a chrome hint does not apply.
    NotTranslucent,

    /// The compositor's safe-ink guarantee is below the required ratio.
    GuaranteeTooLow,
}

impl InkInsufficient {
    fn new(min_ratio: f32, reason: InkInsufficientReason) -> Self {
        Self { min_ratio, reason }
    }
}

impl core::fmt::Display for InkInsufficient {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.reason {
            InkInsufficientReason::NoCandidate => write!(
                f,
                "no chrome ink reaches {} on the hinted backdrop; request a finer hint",
                self.min_ratio
            ),
            InkInsufficientReason::NotTranslucent => write!(
                f,
                "this material is opaque; a per-element chrome hint does not apply"
            ),
            InkInsufficientReason::GuaranteeTooLow => write!(
                f,
                "the compositor ink guarantee is below {}: request a finer hint",
                self.min_ratio
            ),
        }
    }
}

impl std::error::Error for InkInsufficient {}

/// The complete resolved token set.
///
/// The fields are the values views draw with. They are derived from the
/// Meniscus tokens, the preferences, and the wallpaper accent, so they change
/// only through [`Tokens::set_preferences`] and [`Tokens::set_wallpaper_accent`].
/// [`Tokens::over`] derives the set for a surface whose backdrop is known.
#[derive(Clone, Debug)]
pub struct Tokens {
    pub ambient: MaterialToken,
    pub utility: MaterialToken,
    pub paper: MaterialToken,
    pub droplet: MaterialToken,
    pub frost: MaterialToken,

    /// Dark frost, the tooltip's material: a dark tint with light text.
    pub dark_frost: MaterialToken,

    /// Shared sea-glass optics for every translucent surface in the active theme.
    pub sea_glass: SeaGlassMaterial,

    /// River Slate faces, borders, inks and bevels for opaque solid surfaces.
    pub river_slate: RiverSlate,
    pub focus: FocusToken,
    pub selection: SelectionToken,
    pub fallbacks: Fallbacks,

    /// The designed colours. Text on a translucent material takes its ink
    /// from [`Tokens::text`], which falls back to `colors.ink` where the
    /// designed ink would not read.
    pub colors: Palette,

    /// The inks text is drawn in on glass and frost.
    pub text: TextInks,

    /// The frost fill under a failure written in the danger ink, such as the
    /// OSD pill's: frost raised until that ink reads. Red has no darker ink
    /// to fall back to, so here the tint rises instead.
    pub alert_frost: Color,

    /// The colour of a small mark on a utility control that sits on utility
    /// glass, such as the dock's running dot: the accent where it stands out
    /// at 3:1 on the control at rest and hovered, and `colors.ink` where it
    /// does not.
    pub accent_mark: Color,

    /// The accent in use: the token's, or the wallpaper's.
    pub accent: Color,

    /// The ink for the accent in use.
    pub accent_ink: Color,

    /// The hairline under the bar and around panels.
    pub hairline: Color,

    /// The fill of a pane the compositor draws a window below, such as the
    /// workspace drag pane: frost thinned so that window shows, or solid
    /// frost when transparency is not wanted. Text on it needs a frost
    /// backing.
    pub see_through: Color,

    /// The tint opacities drawn, after the contrast rule.
    pub opacity: Opacities,

    /// The radii, with the least concentric radius the user chose.
    pub radii: Radii,

    /// Compositor rim-glint tokens, with opacity gated off under solid preferences.
    pub window_rim: WindowRim,
    pub spacing: Spacing,

    /// The sizes of the control shapes.
    pub controls: Controls,
    pub motion: Motion,
    preferences: Preferences,
    meniscus: Meniscus,
    wallpaper_accent: Option<Color>,
    backdrop: Backdrop,
    bar_lighting: bool,
}

struct Inks {
    items: [Color; 2],
    len: usize,
}

impl Inks {
    const fn from_single(color: Color) -> Self {
        Self {
            items: [color, color],
            len: 1,
        }
    }

    fn push(&mut self, color: Color) {
        if self.len < self.items.len() {
            self.items[self.len] = color;
            self.len += 1;
        }
    }

    fn as_slice(&self) -> &[Color] {
        &self.items[..self.len]
    }
}

/// A translucent material before the contrast rule: its tint, its solid
/// fallback, the opacity it may not go below, and the inks its tint must
/// carry.
pub struct Translucent {
    /// The token key of the tint, for errors.
    pub key: &'static str,

    tint: Color,
    fallback: Color,
    floor: Opacity,

    /// The inks the tint rises for. Glass and frost carry the darkest ink,
    /// `colors.ink`; where its designed ink would not read, text falls back
    /// to whichever of the theme's dark or light ink reads better, see
    /// [`TextInks`].
    inks: Inks,
    states: &'static [ControlState],
}

// region:    --- ControlState

impl ControlState {
    /// The states a control is drawn in with its material's own text. A
    /// disabled control's text is muted on purpose, and WCAG exempts it. A
    /// selected control draws the hug and the accent ink instead, which
    /// [`translucents`] checks on its own.
    pub const ENABLED: [Self; 4] = [Self::Resting, Self::Hovered, Self::Focused, Self::Pressed];

    /// A control's fill in this state, from its resting fill. Hovering
    /// lightens it with a trace of the accent, focus washes it with the
    /// accent, pressing tints it lightly with the accent, and disabling
    /// fades it toward white. A selection keeps the resting fill here,
    /// because its fill is the hug in [`Tokens::selection`], which does not
    /// depend on the material.
    pub fn fill(self, resting: Color, accent: Color) -> Color {
        match self {
            Self::Resting | Self::Selected => resting,
            Self::Hovered => resting.mix(Color::white(), 0.10).mix(accent, 0.04),
            Self::Focused => resting.mix(accent, 0.10),
            Self::Pressed => resting.mix(accent, 0.14),
            Self::Disabled => resting.mix(Color::white(), 0.30),
        }
    }
}

// endregion: --- ControlState

// region:    --- Tokens

impl Tokens {
    /// Session colour before per-surface contrast adjustments.
    pub fn session_accent(&self) -> (u32, &'static str) {
        let source = if self.wallpaper_accent.is_some() {
            "wallpaper"
        } else if self.preferences.accent.is_some() {
            "manual"
        } else {
            "theme"
        };
        let color = self.accent;
        (
            u32::from_be_bytes([0, color.red, color.green, color.blue]),
            source,
        )
    }

    /// Resolve a token set under preferences, with the built-in accent.
    pub fn new(meniscus: Meniscus, preferences: Preferences) -> Self {
        Self::resolve(meniscus, preferences, None, meniscus.contrast.backdrop())
    }

    /// The same tokens with their translucent tints raised against
    /// `backdrop`, for a surface whose backdrop is known.
    pub fn over(&self, backdrop: Backdrop) -> Self {
        if backdrop == self.backdrop {
            return self.clone();
        }
        Self::resolve(
            self.meniscus,
            self.preferences,
            self.wallpaper_accent,
            backdrop,
        )
    }

    /// Choose the ink for one chrome element from its fill and a compositor
    /// hint.
    ///
    /// Candidates are tried in the order given. The first candidate that
    /// meets `min_ratio` in every state and over both ends of the hint wins.
    /// With a safe-ink hint it accepts the compositor's ink only when the
    /// guarantee meets `min_ratio`. It never falls back to an opaque
    /// material; when no candidate qualifies it returns [`InkInsufficient`].
    ///
    /// `selection_fill` replaces the state fill for
    /// [`ControlState::Selected`] when given, so the selection hug is
    /// checked as drawn instead of as the resting material fill.
    fn resolve_ink_for_fill(
        fill: Color,
        states: &[ControlState],
        accent: Color,
        candidates: &[Color],
        hint: &InkHint,
        min_ratio: f32,
        selection_fill: Option<Color>,
    ) -> Result<Color, InkInsufficient> {
        let backdrop = match hint {
            InkHint::Backdrop(backdrop) => *backdrop,
            InkHint::SafeInk {
                ink,
                min_ratio: guarantee,
            } => {
                if *guarantee < min_ratio {
                    return Err(InkInsufficient::new(
                        min_ratio,
                        InkInsufficientReason::GuaranteeTooLow,
                    ));
                }
                return Ok(*ink);
            }
        };
        if candidates.is_empty() {
            return Err(InkInsufficient::new(
                min_ratio,
                InkInsufficientReason::NoCandidate,
            ));
        }

        for &ink in candidates {
            let mut worst = f64::INFINITY;
            for state in states {
                let filled = match (state, selection_fill) {
                    (ControlState::Selected, Some(selection_fill)) => selection_fill,
                    _ => state.fill(fill, accent),
                };
                for behind in [backdrop.darkest, backdrop.lightest] {
                    let shown = filled.over(behind);
                    worst = worst.min(ink.contrast_ratio(shown));
                }
            }
            if worst >= min_ratio as f64 {
                return Ok(ink);
            }
        }
        Err(InkInsufficient::new(
            min_ratio,
            InkInsufficientReason::NoCandidate,
        ))
    }

    /// The theme's two inks ordered by contrast against `tone`, best first.
    fn inks_for_tone(&self, tone: Color) -> [Color; 2] {
        let ink = self.colors.ink;
        let inverse = self.colors.ink_inverse;
        if inverse.contrast_ratio(tone) > ink.contrast_ratio(tone) {
            [inverse, ink]
        } else {
            [ink, inverse]
        }
    }

    /// Resolve the ink for one chrome element.
    ///
    /// The element is drawn from `material`'s fill in each of `states`.
    /// A custom `tone` replaces the accent for state fills. A selected
    /// state without a tone uses the selection hug fill; with a tone it
    /// uses that tone at the hug's opacity. The chosen ink must meet
    /// `min_ratio` in every state over both ends of the hint. Paper and
    /// droplet are opaque and do not take a chrome hint, and an empty
    /// state list has no candidate fill to check. It never falls back to
    /// an opaque material; when no candidate qualifies it returns
    /// [`InkInsufficient`]. Resolve the token set for the surface's
    /// backdrop (for example with [`Tokens::over`]) so the fill opacity
    /// matches the hint; this function only chooses the ink.
    pub fn resolve_element_ink(
        &self,
        material: MaterialType,
        states: &[ControlState],
        tone: Option<Color>,
        hint: &InkHint,
        min_ratio: f32,
    ) -> Result<Color, InkInsufficient> {
        let fill = match material {
            MaterialType::Ambient => self.ambient.background,
            MaterialType::Utility => self.utility.background,
            MaterialType::Frost => self.frost.background,
            MaterialType::Paper | MaterialType::Droplet => {
                return Err(InkInsufficient::new(
                    min_ratio,
                    InkInsufficientReason::NotTranslucent,
                ));
            }
        };
        if states.is_empty() {
            return Err(InkInsufficient::new(
                min_ratio,
                InkInsufficientReason::NoCandidate,
            ));
        }
        let accent = tone.unwrap_or(self.accent);
        let selection_fill = if tone.is_none() && states.contains(&ControlState::Selected) {
            Some(self.selection.fill)
        } else if let Some(tone) = tone {
            if states.contains(&ControlState::Selected) {
                Some(self.selection.fill.mix(tone, 0.20))
            } else {
                None
            }
        } else {
            None
        };
        let candidates: Vec<Color> = if let Some(tone) = tone {
            self.inks_for_tone(tone).to_vec()
        } else if states == [ControlState::Selected] {
            vec![
                self.selection.text,
                self.colors.ink,
                self.colors.ink_inverse,
            ]
        } else if states.contains(&ControlState::Selected)
            || states.contains(&ControlState::Pressed)
        {
            vec![self.accent_ink, self.colors.ink, self.colors.ink_inverse]
        } else {
            vec![self.colors.ink, self.colors.ink_inverse]
        };
        Self::resolve_ink_for_fill(
            fill,
            states,
            accent,
            &candidates,
            hint,
            min_ratio,
            selection_fill,
        )
    }

    /// The same tokens for a surface that writes a failure in the danger
    /// ink, such as the OSD pill: its frost is [`Tokens::alert_frost`].
    pub fn for_failure(&self) -> Self {
        let mut tokens = self.clone();
        tokens.frost.background = self.alert_frost;
        tokens
    }

    /// Use the ambient-glass rim when lighting controls on the thin bar.
    pub fn with_bar_lighting(mut self) -> Self {
        self.bar_lighting = true;
        self
    }

    /// The share of the surrounding rim carried by a control's highlight.
    pub fn draws_on_bar(&self) -> bool {
        self.bar_lighting
    }

    pub fn control_light(&self) -> f32 {
        let lighting = self.controls.lighting;
        let (rim, share) = if self.bar_lighting {
            (self.meniscus.glass.rim, lighting.bar_button_share)
        } else {
            (self.meniscus.frost.rim, lighting.button_share)
        };
        f32::from(rim.light.alpha) * f32::from(share.percent()) / 25_500.
    }

    /// The preferences the tokens are resolved under.
    pub fn preferences(&self) -> Preferences {
        self.preferences
    }

    /// The compositor blur capability the host reported.
    pub fn compositor_blur(&self) -> BlurCapability {
        self.preferences.compositor_blur
    }

    /// Report the compositor blur capability and re-resolve the tokens.
    ///
    /// Hosts set [`BlurCapability::Supported`] only after confirming that the
    /// compositor blurs this window. `Unknown`, `Unsupported` and forced
    /// opaque preferences all resolve to solid fallbacks.
    pub fn set_compositor_blur(&mut self, capability: BlurCapability) {
        let mut preferences = self.preferences;
        preferences.compositor_blur = capability;
        self.set_preferences(preferences);
    }

    /// Whether glass and frost may draw translucent fills over a compositor
    /// blur. False when blur is unknown, unsupported, disabled by preferences,
    /// or forced opaque by the host.
    pub fn blur_available(&self) -> bool {
        self.preferences.compositor_blur.is_supported()
            && !self.preferences.force_opaque
            && !self.preferences.reduced_transparency
            && !self.preferences.high_contrast
            && !self.preferences.power_saver
    }

    /// Whether materials resolve to opaque fallbacks instead of translucent
    /// compositor-backed fills. Components use this instead of checking only
    /// accessibility flags, so unknown or unsupported blur behaves the same.
    pub fn uses_solid_fallbacks(&self) -> bool {
        !self.blur_available()
    }

    /// The token set before preferences, as `tokens.toml` left it.
    pub fn meniscus(&self) -> &Meniscus {
        &self.meniscus
    }

    pub fn set_preferences(&mut self, preferences: Preferences) {
        if self.preferences == preferences {
            return;
        }
        *self = Self::resolve(
            self.meniscus,
            preferences,
            self.wallpaper_accent,
            self.backdrop,
        );
    }

    /// Take the accent from the wallpaper, or restore the token accent with `None`.
    pub fn set_wallpaper_accent(&mut self, accent: Option<Color>) {
        if self.wallpaper_accent == accent {
            return;
        }
        *self = Self::resolve(self.meniscus, self.preferences, accent, self.backdrop);
    }

    /// Apply the active accent tint to `base` according to `policy`, clamped so
    /// every ink in `inks` meets [`MIN_TEXT_CONTRAST`].
    pub fn tint_surface(
        &self,
        base: Color,
        share: f32,
        policy: TintPolicy,
        inks: &[Color],
    ) -> Color {
        if matches!(policy, TintPolicy::Untintable { .. })
            || self.preferences.high_contrast
            || !share.is_finite()
            || share <= 0.0
        {
            return base;
        }
        let mix = max_readable_mix(
            base,
            self.accent,
            share.clamp(0.0, 1.0),
            inks,
            &[ControlState::Resting],
        );
        if mix > 0.0 {
            base.mix(self.accent, mix)
        } else {
            base
        }
    }

    pub fn material(&self, kind: MaterialType) -> MaterialToken {
        match kind {
            MaterialType::Ambient => self.ambient,
            MaterialType::Utility => self.utility,
            MaterialType::Paper => self.paper,
            MaterialType::Droplet => self.droplet,
            MaterialType::Frost => self.frost,
        }
    }

    /// The canonical window and container corner radius.
    pub fn window_radius(&self) -> f32 {
        self.radii.window()
    }

    /// The corner radius of anything placed directly in a frost panel's
    /// padding, by the concentric rule.
    pub fn inset_radius(&self) -> f32 {
        self.radii
            .concentric(self.radii.container, self.spacing.panel_padding)
    }

    fn resolve(
        meniscus: Meniscus,
        preferences: Preferences,
        wallpaper_accent: Option<Color>,
        backdrop: Backdrop,
    ) -> Self {
        let Meniscus {
            colors,
            glass,
            frost,
            dark_frost,
            droplet,
            fallback,
            mut radii,
            window_rim,
            spacing,
            controls,
            motion,
            ..
        } = meniscus;
        let selected = wallpaper_accent.or(preferences.accent);
        let accent = selected.unwrap_or(colors.accent);
        let mut colors = colors;
        let mut controls = controls;
        let (accent_ink, droplet_body) = match selected {
            Some(color) => {
                accent_droplet(color, colors.paper).unwrap_or((colors.accent_ink, droplet.body))
            }
            None => (colors.accent_ink, droplet.body),
        };
        // Derive related roles from the original palette on every change.
        // Preserve semantic inks and keep the original theme for a reset.
        if selected.is_some() {
            colors.accent = accent;
            colors.accent_ink = accent_ink;
            colors.selection = droplet_body;
            colors.current_line = colors.paper.mix(accent, 0.06);
            if !preferences.high_contrast {
                let segment = &mut controls.segmented;
                let face = Color::white().mix(accent, 0.08);
                segment.chosen = Color {
                    alpha: segment.chosen.alpha,
                    ..face
                };
                let candidate = accent_ink.mix(colors.ink, 0.45);
                segment.ink = if candidate.contrast_ratio(segment.chosen.over(Color::black()))
                    >= MIN_TEXT_CONTRAST
                {
                    candidate
                } else {
                    colors.ink
                };
            }
        }
        if let Some(minimum) = preferences.min_corner_radius {
            radii.minimum = f32::from(minimum);
        }

        // Transparency is decoration. When it is not wanted, unavailable, or
        // the host has not confirmed compositor blur, each material becomes
        // its solid fallback, still lifted by its tint if its inks need it.
        let solid = preferences.reduced_transparency
            || preferences.high_contrast
            || preferences.power_saver
            || preferences.force_opaque
            || !preferences.compositor_blur.is_supported();
        let mut window_rim = window_rim;
        if solid {
            window_rim.opacity = Opacity::from_percent(0);
        }
        let [
            mut ambient,
            mut utility,
            mut frost_material,
            mut hug,
            mut dark_frost_material,
        ] = translucents(&meniscus, preferences);
        if !preferences.high_contrast {
            let mix = f32::from(glass.accent_mix.percent()) / 100.;
            let active_mix = if solid { mix * 0.6 } else { mix };
            ambient.tint_with(accent, active_mix, &[colors.ink]);
            utility.tint_with(accent, active_mix, &[colors.ink]);
            frost_material.tint_with(accent, active_mix, &[colors.ink, colors.danger]);
            dark_frost_material.tint_with(
                accent,
                (active_mix * 1.20).min(0.35),
                &[colors.ink_inverse],
            );
            if solid {
                ambient.tint_fallback(accent, active_mix, &[colors.ink]);
                utility.tint_fallback(accent, active_mix, &[colors.ink]);
                frost_material.tint_fallback(accent, active_mix, &[colors.ink, colors.danger]);
                dark_frost_material.tint_fallback(
                    accent,
                    (active_mix * 1.20).min(0.35),
                    &[colors.ink_inverse],
                );
            }
        }
        let (ambient_fill, glass_opacity) = ambient.resolve(solid, backdrop, accent);
        let (utility_fill, utility_opacity) = utility.resolve(solid, backdrop, accent);
        let (frost_fill, frost_opacity) = frost_material.resolve(solid, backdrop, accent);
        // Each text role keeps its designed ink where that reads on its
        // material. Primary text falls back to the darkest ink, and
        // secondary text to its material's primary text.
        let reads = |material: &Translucent, ink: Color, opacity: Opacity| {
            material.carries(ink, solid, opacity, backdrop, accent)
        };
        let glass_text = if reads(&ambient, colors.ink_glass, glass_opacity) {
            colors.ink_glass
        } else {
            ambient.best_ink(
                &[colors.ink, colors.ink_inverse],
                glass_opacity,
                backdrop,
                accent,
                solid,
            )
        };
        let text = TextInks {
            glass: glass_text,
            glass_2: if reads(&ambient, colors.ink_glass_2, glass_opacity) {
                colors.ink_glass_2
            } else {
                glass_text
            },
            frost_2: if reads(&frost_material, colors.ink_2, frost_opacity) {
                colors.ink_2
            } else {
                frost_material.best_ink(
                    &[colors.ink_2, colors.ink, colors.ink_inverse],
                    frost_opacity,
                    backdrop,
                    accent,
                    solid,
                )
            },
        };
        let utility_text = if reads(&utility, colors.ink_glass, utility_opacity) {
            colors.ink_glass
        } else {
            utility.best_ink(
                &[colors.ink, colors.ink_inverse],
                utility_opacity,
                backdrop,
                accent,
                solid,
            )
        };
        let frost_tint = frost_material.tint;
        let (alert_frost, _) = frost_material
            .carrying(colors.danger)
            .resolve(solid, backdrop, accent);
        // A mark on a control is seen against that control over the glass
        // the control sits on, over what is behind the glass.
        let mark_stands_out = [backdrop.darkest, backdrop.lightest]
            .into_iter()
            .all(|behind| {
                let glass = utility_fill.over(behind);
                [ControlState::Resting, ControlState::Hovered]
                    .into_iter()
                    .all(|state| {
                        let control = state.fill(utility_fill, accent).over(glass);
                        accent.contrast_ratio(control) >= MIN_MARK_CONTRAST
                    })
            });
        let accent_mark = if mark_stands_out {
            accent
        } else {
            utility.best_ink(
                &[colors.ink, colors.ink_inverse],
                utility_opacity,
                backdrop,
                accent,
                solid,
            )
        };
        let focus_color = if accent.contrast_ratio(colors.paper) >= MIN_MARK_CONTRAST {
            accent
        } else {
            accent_ink
        };
        // A selection hug is drawn on frost, so the frost over the backdrop
        // is what shows through it. Its tint rises until the accent ink in
        // use reads, and it turns solid with the frost under it.
        if selected.is_some() && !preferences.high_contrast {
            let hug_mix = if solid { 0.04 } else { 0.06 };
            hug.tint_with(accent, hug_mix, &[accent_ink]);
        }
        hug.inks = Inks::from_single(accent_ink);
        let on_frost = Backdrop {
            darkest: frost_fill.over(backdrop.darkest),
            lightest: frost_fill.over(backdrop.lightest),
        };
        let (hug_fill, _) = hug.resolve(false, on_frost, accent);
        let hug_fill = if solid {
            hug_fill.over(frost_fill)
        } else {
            hug_fill
        };
        let (dark_frost_fill, _) = dark_frost_material.resolve(solid, backdrop, accent);
        // A see-through pane carries no text of its own, so the contrast rule
        // leaves its tint alone, but it never takes more tint than frost. It
        // turns solid with frost.
        let see_through = if solid {
            frost_fill
        } else {
            frost_tint.with_opacity(frost.see_through_opacity.min(frost_opacity))
        };
        let sea_glass = SeaGlassMaterial::for_dark(preferences.dark);
        let river_slate = RiverSlate::for_dark(preferences.dark).with_accent(accent);

        Self {
            ambient: MaterialToken {
                shape: Shape::Rounded,
                radius: radii.group,
                background: ambient_fill,
                border: Some(glass.rim.dark),
                text: text.glass,
            },
            utility: MaterialToken {
                shape: Shape::Rounded,
                radius: radii.field,
                background: utility_fill,
                border: Some(glass.hairline),
                text: utility_text,
            },
            paper: MaterialToken {
                shape: Shape::Rounded,
                radius: radii.container,
                background: river_slate.face,
                border: Some(river_slate.border),
                text: river_slate.ink,
            },
            droplet: MaterialToken {
                shape: Shape::Pill,
                radius: 9999.,
                background: droplet_body,
                border: Some(accent_ink.with_opacity(droplet.refraction.opacity)),
                text: accent_ink,
            },
            frost: MaterialToken {
                shape: Shape::Rounded,
                radius: radii.container,
                background: frost_fill,
                border: Some(frost.rim.dark),
                text: colors.ink,
            },
            dark_frost: MaterialToken {
                shape: Shape::Rounded,
                radius: radii.chip,
                background: dark_frost_fill,
                border: Some(dark_frost.rim.dark),
                text: colors.ink_inverse,
            },
            sea_glass,
            river_slate,
            focus: FocusToken {
                color: focus_color,
                ring: focus_color.with_opacity(controls.focus.opacity),
                width: controls.focus.width,
                gap: controls.focus.gap,
            },
            selection: SelectionToken {
                fill: hug_fill,
                border: accent.with_opacity(controls.selection.border),
                text: accent_ink,
            },
            fallbacks: fallback,
            colors,
            text,
            alert_frost,
            accent_mark,
            accent,
            accent_ink,
            hairline: glass.hairline,
            see_through,
            opacity: Opacities {
                glass: glass_opacity,
                frost: frost_opacity,
            },
            radii,
            window_rim,
            spacing,
            controls,
            motion,
            preferences,
            meniscus,
            wallpaper_accent,
            backdrop,
            bar_lighting: false,
        }
    }
}

impl Default for Tokens {
    /// The built-in Meniscus tokens under default preferences.
    fn default() -> Self {
        Self::new(Meniscus::default(), Preferences::default())
    }
}

// endregion: --- Tokens

// region:    --- Translucent

/// The translucent materials, ambient glass, utility glass, frost, the
/// selection hug, and dark frost, with their floors under `preferences`.
pub fn translucents(meniscus: &Meniscus, preferences: Preferences) -> [Translucent; 5] {
    let Meniscus {
        colors,
        glass,
        frost,
        dark_frost,
        fallback,
        controls,
        ..
    } = *meniscus;
    let glass_floor = preferences.glass_opacity.unwrap_or(glass.opacity);
    [
        Translucent {
            key: "glass.tint",
            tint: glass.tint,
            fallback: fallback.glass,
            floor: glass_floor,
            inks: Inks::from_single(colors.ink),
            states: &[ControlState::Resting],
        },
        // Controls are drawn on utility glass, so every enabled state reads.
        Translucent {
            key: "glass.utility_tint",
            tint: glass.utility_tint,
            fallback: fallback.utility,
            floor: glass_floor.stacked(glass.utility_opacity),
            inks: Inks::from_single(colors.ink),
            states: &ControlState::ENABLED,
        },
        Translucent {
            key: "frost.tint",
            tint: frost.tint,
            fallback: fallback.frost,
            floor: preferences.frost_opacity.unwrap_or(frost.popover_opacity),
            inks: Inks::from_single(colors.ink),
            states: &[ControlState::Resting],
        },
        // A selected label is bold accent ink on the hug.
        Translucent {
            key: "controls.selection.tint",
            tint: controls.selection.tint,
            fallback: fallback.frost,
            floor: controls.selection.opacity,
            inks: Inks::from_single(colors.accent_ink),
            states: &[ControlState::Selected],
        },
        // A tooltip's light text is hardest to read over the lightest
        // backdrop. §2.4 names no solid dark frost, so without transparency
        // the tint itself is the fill.
        Translucent {
            key: "dark_frost.tint",
            tint: dark_frost.tint,
            fallback: dark_frost.tint,
            floor: dark_frost.opacity,
            inks: Inks::from_single(colors.ink_inverse),
            states: &[ControlState::Resting],
        },
    ]
}

fn is_readable_mix(
    base: Color,
    accent: Color,
    mix: f32,
    inks: &[Color],
    states: &[ControlState],
) -> bool {
    let tint = base.mix(accent, mix);
    states.iter().all(|state| {
        let fill = state.fill(tint, accent);
        inks.iter()
            .all(|ink| ink.contrast_ratio(fill) >= MIN_TEXT_CONTRAST)
    })
}

fn max_readable_mix(
    base: Color,
    accent: Color,
    target: f32,
    inks: &[Color],
    states: &[ControlState],
) -> f32 {
    if !target.is_finite() || target <= 0.0 {
        return 0.0;
    }
    let target = target.clamp(0.0, 1.0);
    if is_readable_mix(base, accent, target, inks, states) {
        return target;
    }
    if !is_readable_mix(base, accent, 0.0, inks, states) {
        return 0.0;
    }
    let mut low = 0.0_f32;
    let mut high = target;
    for _ in 0..8 {
        let mid = (low + high) * 0.5;
        if is_readable_mix(base, accent, mid, inks, states) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

impl Translucent {
    // Step down to the strongest readable tint when the requested mix would
    // drop text contrast below MIN_TEXT_CONTRAST.
    fn tint_with(&mut self, accent: Color, amount: f32, inks: &[Color]) {
        let mix = max_readable_mix(self.tint, accent, amount, inks, self.states);
        if mix > 0.0 {
            self.tint = self.tint.mix(accent, mix);
        }
    }

    // Apply the same contrast-clamped accent mix to the opaque fallback face
    // used in non-high-contrast solid mode.
    fn tint_fallback(&mut self, accent: Color, amount: f32, inks: &[Color]) {
        let mix = max_readable_mix(self.fallback, accent, amount, inks, self.states);
        if mix > 0.0 {
            self.fallback = self.fallback.mix(accent, mix);
        }
    }

    /// The material's text on its tint, for the contrast rule.
    pub fn surface(&self, accent: Color) -> Surface<'_> {
        Surface {
            tint: self.tint,
            inks: self.inks.as_slice(),
            states: self.states,
            accent,
        }
    }

    /// The fill to draw and the tint opacity in it, after the contrast rule.
    ///
    /// A translucent material rises from its floor until its inks read over
    /// the worst `backdrop`. A solid one is its fallback, with its tint laid
    /// over that fallback only as far as its inks need. The tokens are
    /// validated so that every ink reads on its solid tint, so the search
    /// ends below full opacity unless a wallpaper accent darkens the focused
    /// fill; then the tint is drawn opaque.
    fn resolve(&self, solid: bool, backdrop: Backdrop, accent: Color) -> (Color, Opacity) {
        let surface = self.surface(accent);
        let full = Opacity::from_percent(100);
        if solid {
            let behind = Backdrop::solid(self.fallback);
            let opacity = surface
                .readable_opacity(Opacity::from_percent(0), behind)
                .unwrap_or(full);
            return (self.tint.with_opacity(opacity).over(self.fallback), opacity);
        }
        let opacity = surface
            .readable_opacity(self.floor, backdrop)
            .unwrap_or(full);
        (self.tint.with_opacity(opacity), opacity)
    }

    /// Whether `ink` reads on this material at `opacity` over `backdrop`, in
    /// every state the material is drawn in.
    ///
    /// `solid` and `opacity` are what [`Translucent::resolve`] was given and
    /// what it returned, so the answer is for the fill that is drawn.
    fn carries(
        &self,
        ink: Color,
        solid: bool,
        opacity: Opacity,
        backdrop: Backdrop,
        accent: Color,
    ) -> bool {
        let behind = if solid {
            Backdrop::solid(self.fallback)
        } else {
            backdrop
        };
        let surface = Surface {
            tint: self.tint,
            inks: &[ink],
            states: self.states,
            accent,
        };
        surface.worst_ratio(opacity, behind) >= MIN_TEXT_CONTRAST
    }

    /// The ink in `candidates` with the highest contrast at `opacity` over
    /// `backdrop`, in every state.
    ///
    /// Callers pass the theme's own dark and light inks, so this only chooses
    /// between colours the theme already provides; it never invents black or
    /// white. A tie keeps the first candidate.
    fn best_ink(
        &self,
        candidates: &[Color],
        opacity: Opacity,
        backdrop: Backdrop,
        accent: Color,
        solid: bool,
    ) -> Color {
        let behind = if solid {
            Backdrop::solid(self.fallback)
        } else {
            backdrop
        };
        let mut best = candidates[0];
        let mut best_ratio = f64::NEG_INFINITY;
        for &ink in candidates {
            let surface = Surface {
                tint: self.tint,
                inks: &[ink],
                states: self.states,
                accent,
            };
            let ratio = surface.worst_ratio(opacity, behind);
            if ratio > best_ratio {
                best = ink;
                best_ratio = ratio;
            }
        }
        best
    }

    /// This material with one more ink for its tint to carry.
    fn carrying(mut self, ink: Color) -> Self {
        self.inks.push(ink);
        self
    }
}

// endregion: --- Translucent

// region:    --- Support

/// The droplet body and accent ink for a wallpaper accent.
///
/// The body is the accent lifted toward white. The ink starts as the accent
/// and darkens until it reads on both the body and paper.
fn accent_droplet(accent: Color, paper: Color) -> Option<(Color, Color)> {
    let tint = |channel| (u16::from(channel) / 5 + 204) as u8;
    let body = Color::from_rgb(tint(accent.red), tint(accent.green), tint(accent.blue));
    let mut ink = accent;
    while ink.contrast_ratio(body) < MIN_TEXT_CONTRAST
        || ink.contrast_ratio(paper) < MIN_TEXT_CONTRAST
    {
        if ink == Color::black() {
            return None;
        }
        let darken = |channel| (u16::from(channel) * 3 / 4) as u8;
        ink = Color::from_rgb(darken(ink.red), darken(ink.green), darken(ink.blue));
    }
    Some((ink, body))
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::{SurfaceOptics, SurfaceTag};

    fn supported() -> Preferences {
        Preferences {
            compositor_blur: BlurCapability::Supported,
            ..Preferences::default()
        }
    }

    fn test_tokens() -> Tokens {
        Tokens::new(Meniscus::default(), supported())
    }

    fn dark_translucent() -> Translucent {
        Translucent {
            key: "test.dark",
            tint: Color::from_rgb(24, 24, 28),
            fallback: Color::black(),
            floor: Opacity::from_percent(0),
            inks: Inks::from_single(Color::from_rgb(0x2E, 0x34, 0x36)),
            states: &ControlState::ENABLED,
        }
    }

    #[test]
    fn test_translucent_best_ink_picks_light_ink_on_a_dark_fill() -> Result<()> {
        let ink = Color::from_rgb(0x2E, 0x34, 0x36);
        let inverse = Color::white();
        let chosen = dark_translucent().best_ink(
            &[ink, inverse],
            Opacity::from_percent(100),
            Backdrop::solid(Color::black()),
            Color::from_rgb(0x35, 0x84, 0xE4),
            false,
        );
        assert_eq!(chosen, inverse);
        Ok(())
    }

    #[test]
    fn test_translucent_best_ink_picks_dark_ink_on_a_light_fill() -> Result<()> {
        let ink = Color::from_rgb(0x2E, 0x34, 0x36);
        let inverse = Color::white();
        let light = Translucent {
            key: "test.light",
            tint: Color::from_rgb(244, 244, 240),
            fallback: Color::white(),
            floor: Opacity::from_percent(0),
            inks: Inks::from_single(ink),
            states: &ControlState::ENABLED,
        };
        let chosen = light.best_ink(
            &[ink, inverse],
            Opacity::from_percent(100),
            Backdrop::solid(Color::white()),
            Color::from_rgb(0x35, 0x84, 0xE4),
            false,
        );
        assert_eq!(chosen, ink);
        Ok(())
    }

    fn light_hint() -> InkHint {
        InkHint::Backdrop(Backdrop::new(
            Color::from_rgb(245, 245, 245),
            Color::from_rgb(252, 252, 252),
        ))
    }

    fn err_reason(
        result: std::result::Result<Color, InkInsufficient>,
    ) -> Result<InkInsufficientReason> {
        match result {
            Ok(_) => Err("expected an InkInsufficient error".into()),
            Err(err) => Ok(err.reason),
        }
    }

    #[test]
    fn test_resolve_element_ink_picks_dark_ink_over_a_light_backdrop() -> Result<()> {
        let tokens = test_tokens();
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Resting, ControlState::Hovered],
            None,
            &light_hint(),
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert_eq!(ink, tokens.colors.ink);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_picks_light_ink_over_a_dark_backdrop() -> Result<()> {
        let mut tokens = test_tokens();
        tokens.frost.background =
            Color::from_rgb(24, 28, 34).with_opacity(Opacity::from_percent(65));
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Resting, ControlState::Hovered],
            None,
            &InkHint::Backdrop(Backdrop::solid(Color::black())),
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert_eq!(ink, tokens.colors.ink_inverse);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_uses_the_worst_backdrop_end() -> Result<()> {
        let mut tokens = test_tokens();
        tokens.frost.background =
            Color::from_rgb(128, 128, 128).with_opacity(Opacity::from_percent(50));
        let reason = err_reason(tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Resting],
            None,
            &InkHint::Backdrop(Backdrop::new(Color::black(), Color::white())),
            MIN_TEXT_CONTRAST as f32,
        ))?;
        assert_eq!(reason, InkInsufficientReason::NoCandidate);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_accepts_a_safe_ink_when_the_guarantee_holds() -> Result<()> {
        let tokens = test_tokens();
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Resting],
            None,
            &InkHint::SafeInk {
                ink: Color::white(),
                min_ratio: MIN_TEXT_CONTRAST as f32,
            },
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert_eq!(ink, Color::white());
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_rejects_a_safe_ink_below_the_required_ratio() -> Result<()> {
        let tokens = test_tokens();
        let reason = err_reason(tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Resting],
            None,
            &InkHint::SafeInk {
                ink: Color::white(),
                min_ratio: (MIN_TEXT_CONTRAST - 1.0) as f32,
            },
            MIN_TEXT_CONTRAST as f32,
        ))?;
        assert_eq!(reason, InkInsufficientReason::GuaranteeTooLow);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_rejects_empty_states() -> Result<()> {
        let tokens = test_tokens();
        let reason = err_reason(tokens.resolve_element_ink(
            MaterialType::Frost,
            &[],
            None,
            &InkHint::SafeInk {
                ink: Color::white(),
                min_ratio: MIN_TEXT_CONTRAST as f32,
            },
            MIN_TEXT_CONTRAST as f32,
        ))?;
        assert_eq!(reason, InkInsufficientReason::NoCandidate);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_rejects_opaque_materials() -> Result<()> {
        let tokens = test_tokens();
        for material in [MaterialType::Paper, MaterialType::Droplet] {
            let reason = err_reason(tokens.resolve_element_ink(
                material,
                &ControlState::ENABLED,
                None,
                &InkHint::Backdrop(Backdrop::solid(Color::white())),
                MIN_TEXT_CONTRAST as f32,
            ))?;
            assert_eq!(reason, InkInsufficientReason::NotTranslucent);
        }
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_meets_minimum_over_the_hint() -> Result<()> {
        let tokens = test_tokens();
        let hint = light_hint();
        let (darkest, lightest) = match &hint {
            InkHint::Backdrop(backdrop) => (backdrop.darkest, backdrop.lightest),
            InkHint::SafeInk { .. } => {
                return Err("light_hint is a backdrop hint".into());
            }
        };
        let materials = [
            (MaterialType::Ambient, tokens.ambient.background),
            (MaterialType::Utility, tokens.utility.background),
            (MaterialType::Frost, tokens.frost.background),
        ];
        for (material, fill) in materials {
            let ink = tokens.resolve_element_ink(
                material,
                &ControlState::ENABLED,
                None,
                &hint,
                MIN_TEXT_CONTRAST as f32,
            )?;
            let mut worst = f64::INFINITY;
            for state in ControlState::ENABLED {
                for behind in [darkest, lightest] {
                    worst =
                        worst.min(ink.contrast_ratio(state.fill(fill, tokens.accent).over(behind)));
                }
            }
            assert!(
                worst >= MIN_TEXT_CONTRAST,
                "{material:?} ink {ink:?} failed with {worst}"
            );
        }
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_keeps_the_selection_ink_for_a_selected_state() -> Result<()> {
        let tokens = test_tokens();
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Selected],
            None,
            &light_hint(),
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert_eq!(ink, tokens.selection.text);
        assert_eq!(ink, tokens.accent_ink);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_pressed_prefers_accent_ink() -> Result<()> {
        let tokens = test_tokens();
        let pressed = ControlState::Pressed.fill(tokens.frost.background, tokens.accent);
        assert_ne!(pressed, tokens.frost.background);
        assert!(pressed.blue > pressed.red);
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Pressed],
            None,
            &light_hint(),
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert_eq!(ink, tokens.accent_ink);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_custom_tone_tints_pressed_and_picks_safe_ink() -> Result<()> {
        let tokens = test_tokens();
        let tone = Color::from_rgb(0x35, 0x84, 0xE4);
        let resting = tokens.frost.background;
        let pressed = ControlState::Pressed.fill(resting, tone);
        assert!(
            i16::from(pressed.blue) - i16::from(pressed.red)
                > i16::from(resting.blue) - i16::from(resting.red)
        );
        assert!(pressed.red < resting.red);
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Pressed],
            Some(tone),
            &light_hint(),
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert!(
            ink == tokens.colors.ink || ink == tokens.colors.ink_inverse,
            "custom tone ink {ink:?} is not a theme ink"
        );
        let worst = [
            Color::from_rgb(245, 245, 245),
            Color::from_rgb(252, 252, 252),
        ]
        .into_iter()
        .map(|behind| ink.contrast_ratio(pressed.over(behind)))
        .fold(f64::INFINITY, f64::min);
        assert!(worst >= MIN_TEXT_CONTRAST, "{worst}");
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_custom_tone_selected_uses_tone_fill() -> Result<()> {
        let tokens = test_tokens();
        let tone = Color::from_rgb(0x35, 0x84, 0xE4);
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Selected],
            Some(tone),
            &light_hint(),
            MIN_TEXT_CONTRAST as f32,
        )?;
        assert!(ink == tokens.colors.ink || ink == tokens.colors.ink_inverse);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_mark_contrast_uses_the_same_api() -> Result<()> {
        let tokens = test_tokens();
        let ink = tokens.resolve_element_ink(
            MaterialType::Frost,
            &[ControlState::Resting, ControlState::Hovered],
            None,
            &light_hint(),
            MIN_MARK_CONTRAST as f32,
        )?;
        assert!(ink == tokens.colors.ink || ink == tokens.colors.ink_inverse);
        Ok(())
    }

    #[test]
    fn test_resolve_element_ink_rejects_a_hint_that_cannot_hold_an_ink() -> Result<()> {
        let mut tokens = test_tokens();
        tokens.frost.background = tokens
            .frost
            .background
            .with_opacity(Opacity::from_percent(35));
        let hint = InkHint::Backdrop(Backdrop::new(
            Color::from_rgb(20, 20, 24),
            Color::from_rgb(240, 240, 240),
        ));
        let reason = err_reason(tokens.resolve_element_ink(
            MaterialType::Frost,
            &ControlState::ENABLED,
            None,
            &hint,
            MIN_TEXT_CONTRAST as f32,
        ))?;
        assert_eq!(reason, InkInsufficientReason::NoCandidate);
        Ok(())
    }

    #[test]
    fn test_theme_tokens_dark_wallpaper_accent_picks_light_glass_ink() -> Result<()> {
        let mut meniscus = Meniscus::default();
        meniscus.glass.tint = Color::from_rgb(20, 20, 24);
        let tokens = Tokens::new(
            meniscus,
            Preferences {
                accent: Some(Color::black()),
                dark: true,
                ..supported()
            },
        )
        .over(Backdrop::solid(Color::black()));
        assert_eq!(tokens.text.glass, Color::white());
        assert_eq!(tokens.text.glass_2, Color::white());
        Ok(())
    }

    #[test]
    fn test_theme_tokens_sea_glass_material_light_and_dark_presets() -> Result<()> {
        // -- Setup & Fixtures
        let light = SeaGlassMaterial::light();
        let dark = SeaGlassMaterial::dark();
        let light_tokens = test_tokens();
        let dark_tokens = Tokens::new(
            Meniscus::default(),
            Preferences {
                dark: true,
                ..supported()
            },
        );

        // -- Exec & Check
        assert_eq!(light.transmittance, 0.75);
        assert_eq!(light.edge_absorption, 0.10);
        assert_eq!(light.scattering, 0.75);
        assert_eq!(light.surface_roughness, 0.25);
        assert_eq!(light.rim_thickness, 0.15);
        assert_eq!(light.backlight_intensity, 0.25);
        assert_eq!(dark.transmittance, 0.50);
        assert_eq!(dark.edge_absorption, 0.20);
        assert_eq!(dark.scattering, 0.75);
        assert_eq!(dark.surface_roughness, 0.25);
        assert_eq!(dark.rim_thickness, 0.15);
        assert_eq!(dark.backlight_intensity, 0.25);
        assert_eq!(SeaGlassMaterial::for_dark(false), light);
        assert_eq!(SeaGlassMaterial::for_dark(true), dark);
        assert_eq!(light_tokens.sea_glass, light);
        assert_eq!(dark_tokens.sea_glass, dark);
        assert_eq!(light_tokens.sea_glass, SeaGlassMaterial::for_dark(false));
        assert_eq!(dark_tokens.sea_glass, SeaGlassMaterial::for_dark(true));

        Ok(())
    }

    #[test]
    fn test_theme_tokens_river_slate_presets_and_contrast() -> Result<()> {
        // -- Setup & Fixtures
        let light = RiverSlate::light();
        let dark = RiverSlate::dark();
        let light_tokens = test_tokens();
        let dark_tokens = Tokens::new(
            Meniscus::default(),
            Preferences {
                dark: true,
                ..supported()
            },
        );

        // -- Check Light and dark presets
        assert_eq!(light.face, Color::from_rgb(0xE9, 0xEE, 0xF0));
        assert_eq!(light.border, Color::from_rgb(0xC5, 0xD1, 0xD8));
        assert_eq!(light.ink, Color::from_rgb(0x23, 0x2B, 0x30));
        assert_eq!(light.inactive_face, Color::from_rgb(0xDC, 0xE3, 0xE7));
        assert_eq!(light.inactive_border, Color::from_rgb(0xCF, 0xD8, 0xDD));
        assert_eq!(light.inactive_ink, Color::from_rgb(0x4E, 0x5B, 0x64));
        assert_eq!(dark.face, Color::from_rgb(0x20, 0x26, 0x2B));
        assert_eq!(dark.border, Color::from_rgb(0x32, 0x3D, 0x45));
        assert_eq!(dark.ink, Color::from_rgb(0xE6, 0xEC, 0xEF));
        assert_eq!(dark.inactive_face, Color::from_rgb(0x18, 0x1D, 0x21));
        assert_eq!(dark.inactive_border, Color::from_rgb(0x26, 0x2F, 0x36));
        assert_eq!(dark.inactive_ink, Color::from_rgb(0x9A, 0xA8, 0xB2));
        // A 4-6% accent mix keeps the stone close to the preset.
        for (tokens, preset) in [(&light_tokens, light), (&dark_tokens, dark)] {
            let face = tokens.river_slate.face;
            let distance = (i16::from(face.red) - i16::from(preset.face.red)).abs()
                + (i16::from(face.green) - i16::from(preset.face.green)).abs()
                + (i16::from(face.blue) - i16::from(preset.face.blue)).abs();
            assert!(distance > 0 && distance <= 40, "accent tint {face:?}");
            assert_eq!(tokens.river_slate.border, preset.border);
            assert!(tokens.paper.text.contrast_ratio(tokens.paper.background) >= MIN_TEXT_CONTRAST);
            let top = tokens.river_slate.gradient_top(face);
            let bottom = tokens.river_slate.gradient_bottom(face);
            assert!(
                tokens.paper.text.contrast_ratio(top) >= MIN_TEXT_CONTRAST,
                "ink contrast on river slate top stop {top:?}"
            );
            assert!(
                tokens.paper.text.contrast_ratio(bottom) >= MIN_TEXT_CONTRAST,
                "ink contrast on river slate bottom stop {bottom:?}"
            );
            assert!(
                tokens
                    .river_slate
                    .inactive_ink
                    .contrast_ratio(tokens.river_slate.inactive_face)
                    >= MIN_TEXT_CONTRAST
            );
        }
        assert_eq!(light_tokens.paper.background, light_tokens.river_slate.face);
        assert_eq!(light_tokens.paper.border, Some(light.border));
        assert_eq!(light_tokens.paper.text, light.ink);
        assert_eq!(dark_tokens.paper.background, dark_tokens.river_slate.face);
        assert_eq!(dark_tokens.paper.border, Some(dark.border));
        assert_eq!(dark_tokens.paper.text, dark.ink);

        // Optical helper invariants: light bevel exceeds dark bevel, tuck is
        // deeper in dark mode, and dark custom faces under light theme soften
        // the white chamfer.
        assert!(light.chamfer_light().alpha > dark.chamfer_light().alpha);
        assert!(dark.tuck_shadow().alpha > light.tuck_shadow().alpha);
        let dark_tab_on_light = light.chamfer_light_for(Color::from_rgb(0x24, 0x24, 0x24));
        assert!(dark_tab_on_light.alpha < light.chamfer_light().alpha);
        assert!(light.chamfer_shade().alpha > 0);
        assert!(dark.chamfer_shade().alpha > 0);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_over_lighter_backdrop_draws_thinner_tints() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = test_tokens();
        let dark = Backdrop::solid(Color::from_rgb(0x10, 0x14, 0x18));
        let light = Backdrop::solid(Color::from_rgb(0xF4, 0xF4, 0xF0));

        // -- Exec
        let (over_dark, over_light) = (tokens.over(dark), tokens.over(light));

        // -- Check
        assert!(over_light.opacity.glass < over_dark.opacity.glass);
        assert!(over_light.opacity.frost < over_dark.opacity.frost);
        // The floors still hold: the tokens' 52% glass and 54% frost.
        assert_eq!(over_light.opacity.glass.percent(), 52);
        assert_eq!(
            over_light.opacity.frost,
            tokens.meniscus().frost.popover_opacity
        );
        for (tokens, behind) in [(&over_dark, dark), (&over_light, light)] {
            let shown = tokens.ambient.background.over(behind.darkest);
            for ink in [tokens.text.glass, tokens.text.glass_2] {
                assert!(ink.contrast_ratio(shown) >= MIN_TEXT_CONTRAST);
            }
            // The palette keeps the designed inks over any backdrop.
            assert_eq!(tokens.colors.ink_glass_2, test_tokens().colors.ink_glass_2);
        }
        // Over the light backdrop only the primary glass ink reads. The text
        // uses it for both roles. Over the dark backdrop it uses the darkest ink.
        assert_eq!(over_light.text.glass, tokens.colors.ink_glass);
        assert_eq!(over_light.text.glass_2, tokens.colors.ink_glass);
        assert_eq!(over_dark.text.glass_2, tokens.colors.ink);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_over_keeps_the_opacity_setting_as_a_floor() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = Tokens::new(
            Meniscus::default(),
            Preferences {
                glass_opacity: Some(Opacity::from_percent(80)),
                ..supported()
            },
        );

        // -- Exec
        let over_white = tokens.over(Backdrop::solid(Color::white()));

        // -- Check
        assert_eq!(over_white.opacity.glass.percent(), 80);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_over_solid_preferences_ignore_the_backdrop() -> Result<()> {
        // -- Setup & Fixtures
        let white = Backdrop::solid(Color::white());

        // -- Exec & Check
        for preferences in [
            Preferences {
                reduced_transparency: true,
                ..supported()
            },
            Preferences {
                high_contrast: true,
                ..supported()
            },
        ] {
            let tokens = Tokens::new(Meniscus::default(), preferences);
            let over_white = tokens.over(white);
            assert_eq!(over_white.ambient.background, tokens.ambient.background);
            assert_eq!(over_white.frost.background, tokens.frost.background);
            assert_eq!(over_white.ambient.background.alpha, 255);
        }

        Ok(())
    }

    #[test]
    fn test_theme_tokens_for_failure_raises_frost_until_the_danger_ink_reads() -> Result<()> {
        // -- Setup & Fixtures
        let tokens = test_tokens();

        // -- Exec
        let failure = tokens.for_failure();

        // -- Check
        // The OSD pill writes a failure on frost in danger ink. Red has no
        // darker ink to fall back to, so that pill's frost rises instead.
        assert!(failure.frost.background.alpha > tokens.frost.background.alpha);
        for behind in [Color::black(), Color::white()] {
            let frost = failure.frost.background.over(behind);
            assert!(tokens.colors.danger.contrast_ratio(frost) >= MIN_TEXT_CONTRAST);
            assert!(tokens.colors.ink.contrast_ratio(frost) >= MIN_TEXT_CONTRAST);
        }

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_dark_frost_keeps_its_light_text_readable_over_white() -> Result<()>
    {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        // The designed floor reads over white, the worst backdrop for light
        // text, so the tint stays translucent instead of nearly solid.
        let dark_frost = tokens.dark_frost;
        // The accent tint is 20% stronger than the glass/frost mix: #2f3c47 at 72%.
        assert_eq!(dark_frost.background, Color::new(47, 60, 71, 184));
        assert_eq!(dark_frost.background.alpha, 184);
        assert_eq!(dark_frost.text, Color::white());
        assert_eq!(dark_frost.radius, 8.);
        let over = |behind: Color| {
            dark_frost
                .text
                .contrast_ratio(dark_frost.background.over(behind))
        };
        assert!(
            over(Color::white()) >= MIN_TEXT_CONTRAST,
            "{}",
            over(Color::white())
        );
        assert!(over(Color::black()) > over(Color::white()));

        Ok(())
    }

    #[test]
    fn test_theme_tokens_new_thin_dark_frost_rises_until_its_text_reads_over_white() -> Result<()> {
        // -- Setup & Fixtures
        let mut meniscus = Meniscus::default();
        meniscus.dark_frost.opacity = Opacity::from_percent(30);

        // -- Exec
        let tokens = Tokens::new(meniscus, supported());
        let solid = Tokens::new(
            meniscus,
            Preferences {
                reduced_transparency: true,
                ..supported()
            },
        );

        // -- Check
        let fill = tokens.dark_frost.background;
        assert!(fill.alpha > Opacity::from_percent(30).alpha());
        assert!(fill.alpha < 255);
        assert!(
            tokens
                .dark_frost
                .text
                .contrast_ratio(fill.over(Color::white()))
                >= MIN_TEXT_CONTRAST
        );
        // Without transparency (non-high-contrast), the tint carries a subtle
        // accent mix while staying fully opaque and readable.
        assert_eq!(solid.dark_frost.background.alpha, 255);
        assert_ne!(solid.dark_frost.background, meniscus.dark_frost.tint);
        assert!(
            solid
                .dark_frost
                .text
                .contrast_ratio(solid.dark_frost.background)
                >= MIN_TEXT_CONTRAST
        );

        Ok(())
    }

    #[test]
    fn test_theme_tokens_manual_accent_coordinates_selection_and_restores_after_wallpaper()
    -> Result<()> {
        // -- Setup & Fixtures
        let theme = Meniscus::default();
        assert_eq!(accent_droplet(Color::white(), Color::black()), None);
        for (_, accent) in Palette::ACCENTS {
            let mut tokens = Tokens::new(
                theme,
                Preferences {
                    accent: Some(accent),
                    ..supported()
                },
            );
            let manual = tokens.controls.segmented;

            // -- Exec & Check
            assert_eq!(tokens.accent, accent);
            assert_eq!(tokens.colors.selection, tokens.droplet.background);
            assert_eq!(tokens.colors.danger, theme.colors.danger);
            assert!(
                manual
                    .ink
                    .contrast_ratio(manual.chosen.over(Color::black()))
                    >= MIN_TEXT_CONTRAST
            );
            tokens.set_wallpaper_accent(Some(Color::white()));
            assert_eq!(tokens.accent, Color::white());
            tokens.set_wallpaper_accent(None);
            assert_eq!(tokens.controls.segmented, manual);
            assert_eq!(tokens.accent, accent);
        }
        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_wallpaper_accent_keeps_ink_readable_and_restores_default() -> Result<()>
    {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();
        let color = Color::from_rgb(250, 240, 20);

        // -- Exec & Check
        tokens.set_wallpaper_accent(Some(color));
        assert_eq!(tokens.accent, color);
        assert!(tokens.focus.color.contrast_ratio(tokens.paper.background) >= MIN_MARK_CONTRAST);
        let base = test_tokens();
        assert_ne!(tokens.ambient.background, base.ambient.background);
        assert_ne!(tokens.utility.background, base.utility.background);
        assert_ne!(tokens.frost.background, base.frost.background);
        assert_ne!(tokens.see_through, base.see_through);
        assert_ne!(tokens.paper.background, base.paper.background);
        assert!(tokens.paper.text.contrast_ratio(tokens.paper.background) >= MIN_TEXT_CONTRAST);
        assert_ne!(tokens.dark_frost.background, base.dark_frost.background);
        assert!(tokens.accent_ink.contrast_ratio(tokens.droplet.background) >= MIN_TEXT_CONTRAST);
        assert!(tokens.accent_ink.contrast_ratio(tokens.paper.background) >= MIN_TEXT_CONTRAST);
        tokens.set_wallpaper_accent(None);
        let default = test_tokens();
        assert_eq!(tokens.accent, default.accent);
        assert_eq!(tokens.frost.background, default.frost.background);
        assert_eq!(tokens.dark_frost.background, default.dark_frost.background);
        assert_eq!(tokens.droplet.background, default.droplet.background);
        assert_eq!(tokens.droplet.text, default.droplet.text);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_preferences_keeps_the_wallpaper_accent() -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();
        let color = Color::from_rgb(200, 100, 50);
        tokens.set_wallpaper_accent(Some(color));

        // -- Exec
        tokens.set_preferences(Preferences {
            reduced_motion: true,
            ..supported()
        });

        // -- Check
        assert!(tokens.preferences().reduced_motion);
        assert_eq!(tokens.accent, color);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_keeps_the_designed_colours_and_edges() -> Result<()> {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        assert_eq!(tokens.droplet.shape, Shape::Pill);
        assert_eq!(tokens.colors.ink_glass, Color::from_rgb(0x4B, 0x50, 0x52));
        assert_eq!(tokens.ambient.text, tokens.text.glass);
        assert_eq!(tokens.frost.text, Color::from_rgb(0x2E, 0x34, 0x36));
        assert_eq!(tokens.paper.border, Some(Color::from_rgb(0xC5, 0xD1, 0xD8)));
        assert_eq!(
            tokens.droplet.border,
            Some(Color::new(0x1A, 0x5F, 0xB4, 31))
        );
        assert_eq!(tokens.hairline, Color::new(0, 0, 0, 26));

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_raises_translucent_tints_until_the_darkest_ink_reads() -> Result<()>
    {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        // The tints keep their colours and only gain opacity, and only as
        // far as the darkest ink, #2E3436, needs over a black backdrop.
        assert_eq!(tokens.opacity.glass.percent(), 65);
        assert_eq!(tokens.opacity.frost.percent(), 63);
        let tint = |color: Color| Color {
            alpha: 255,
            ..color
        };
        assert_eq!(
            tint(tokens.ambient.background),
            Color::from_rgb(0xEA, 0xF1, 0xF7)
        );
        assert_eq!(
            tint(tokens.frost.background),
            Color::from_rgb(0xED, 0xF5, 0xFB)
        );
        // Nothing is known about the backdrop, so every text role takes the
        // darkest ink, which reads over black and over white.
        let ink = tokens.colors.ink;
        assert_eq!(tokens.text.glass, ink);
        assert_eq!(tokens.text.glass_2, ink);
        assert_eq!(tokens.text.frost_2, ink);
        for (fill, inks) in [
            (
                tokens.ambient.background,
                [tokens.text.glass, tokens.text.glass_2],
            ),
            (tokens.frost.background, [ink, tokens.text.frost_2]),
        ] {
            for ink in inks {
                for behind in [Color::black(), Color::white()] {
                    assert!(ink.contrast_ratio(fill.over(behind)) >= MIN_TEXT_CONTRAST);
                }
            }
        }

        Ok(())
    }

    #[test]
    fn test_theme_tokens_over_white_backdrop_keeps_the_designed_inks() -> Result<()> {
        // -- Setup & Fixtures
        let white = Backdrop::solid(Color::white());

        // -- Exec
        let tokens = test_tokens().over(white);

        // -- Check
        // Over white every designed ink reads at the floors, so no text
        // falls back.
        assert_eq!(tokens.text.glass, tokens.colors.ink_glass);
        assert_eq!(tokens.text.glass_2, tokens.colors.ink_glass_2);
        assert_eq!(tokens.text.frost_2, tokens.colors.ink_2);
        assert_eq!(tokens.utility.text, tokens.colors.ink_glass);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_utility_text_reads_in_every_enabled_state() -> Result<()> {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        for state in ControlState::ENABLED {
            let fill = state.fill(tokens.utility.background, tokens.accent);
            let shown = fill.over(Color::black());
            assert!(
                tokens.utility.text.contrast_ratio(shown) >= MIN_TEXT_CONTRAST,
                "{state:?}"
            );
        }

        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_preferences_opacity_setting_is_a_floor_contrast_may_raise()
    -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();

        // -- Exec & Check
        // Below what the text needs, the setting is raised.
        tokens.set_preferences(Preferences {
            glass_opacity: Some(Opacity::from_percent(20)),
            frost_opacity: Some(Opacity::from_percent(20)),
            ..supported()
        });
        assert_eq!(tokens.opacity, test_tokens().opacity);
        // Above it, the setting holds.
        tokens.set_preferences(Preferences {
            frost_opacity: Some(Opacity::from_percent(97)),
            ..supported()
        });
        assert_eq!(tokens.opacity.frost.percent(), 97);
        assert_eq!(
            tokens.frost.background.alpha,
            Opacity::from_percent(97).alpha()
        );

        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_preferences_reduced_transparency_draws_the_solid_fallbacks()
    -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();

        // -- Exec
        tokens.set_preferences(Preferences {
            reduced_transparency: true,
            ..supported()
        });

        // -- Check
        // Non-high-contrast solid fallbacks stay opaque and keep a subtle
        // accent tint while maintaining text contrast. Solid glass reads
        // #6E7274 at only 4.18:1, so secondary text on it takes the primary
        // glass ink.
        assert_eq!(tokens.frost.background.alpha, 255);
        assert_eq!(tokens.ambient.background.alpha, 255);
        assert_ne!(tokens.frost.background, tokens.fallbacks.frost);
        assert_ne!(tokens.ambient.background, tokens.fallbacks.glass);
        assert!(tokens.colors.ink.contrast_ratio(tokens.frost.background) >= MIN_TEXT_CONTRAST);
        assert_eq!(tokens.text.glass, tokens.colors.ink_glass);
        assert_eq!(tokens.text.glass_2, tokens.colors.ink_glass);
        assert!(
            tokens
                .text
                .glass_2
                .contrast_ratio(tokens.ambient.background)
                >= MIN_TEXT_CONTRAST
        );

        Ok(())
    }

    #[test]
    fn test_theme_tokens_compositor_blur_capability_controls_solid_fallbacks() -> Result<()> {
        // Supported keeps the translucent glass and frost.
        let supported = test_tokens();
        assert!(supported.blur_available());
        assert!(!supported.uses_solid_fallbacks());
        assert!(supported.ambient.background.alpha < 255);
        assert!(supported.frost.background.alpha < 255);

        // Unknown, unsupported and forced opaque all draw solid fallbacks.
        for preferences in [
            Preferences::default(),
            Preferences {
                compositor_blur: BlurCapability::Unsupported,
                ..supported.preferences()
            },
            Preferences {
                force_opaque: true,
                ..supported.preferences()
            },
            Preferences {
                power_saver: true,
                ..supported.preferences()
            },
            Preferences {
                high_contrast: true,
                ..supported.preferences()
            },
            Preferences {
                reduced_transparency: true,
                ..supported.preferences()
            },
        ] {
            let tokens = Tokens::new(Meniscus::default(), preferences);
            assert!(tokens.uses_solid_fallbacks(), "{preferences:?}");
            assert_eq!(tokens.ambient.background.alpha, 255, "{preferences:?}");
            assert_eq!(tokens.frost.background.alpha, 255, "{preferences:?}");
            assert_eq!(tokens.dark_frost.background.alpha, 255, "{preferences:?}");
            assert_eq!(tokens.selection.fill.alpha, 255, "{preferences:?}");
            assert_eq!(SurfaceTag::Glass.optics(preferences), SurfaceOptics::NONE);
        }

        // The host can report a capability after construction.
        let mut tokens = Tokens::new(Meniscus::default(), Preferences::default());
        assert!(tokens.uses_solid_fallbacks());
        tokens.set_compositor_blur(BlurCapability::Supported);
        assert!(!tokens.uses_solid_fallbacks());
        assert_eq!(tokens.compositor_blur(), BlurCapability::Supported);

        Ok(())
    }

    #[test]
    fn test_core_theme_window_radius_matches_container() -> Result<()> {
        let radii = Radii::default();
        assert_eq!(radii.window(), radii.container);
        let tokens = test_tokens();
        assert_eq!(tokens.window_radius(), tokens.radii.container);
        Ok(())
    }

    #[test]
    fn test_core_theme_window_rim_gated_by_solid_prefs() -> Result<()> {
        let supported = test_tokens();
        assert_eq!(supported.window_rim.opacity, Opacity::from_percent(14));
        for preferences in [
            Preferences {
                reduced_transparency: true,
                ..supported.preferences()
            },
            Preferences {
                power_saver: true,
                ..supported.preferences()
            },
            Preferences {
                high_contrast: true,
                ..supported.preferences()
            },
        ] {
            let tokens = Tokens::new(Meniscus::default(), preferences);
            assert_eq!(
                tokens.window_rim.opacity,
                Opacity::from_percent(0),
                "{preferences:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_preferences_min_corner_radius_sets_the_concentric_minimum()
    -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();

        // -- Exec
        tokens.set_preferences(Preferences {
            min_corner_radius: Some(9),
            ..supported()
        });

        // -- Check
        assert_eq!(tokens.radii.minimum, 9.);
        assert_eq!(tokens.inset_radius(), 9.);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_new_lighter_backdrop_needs_less_tint() -> Result<()> {
        // -- Setup & Fixtures
        let mut meniscus = Meniscus::default();
        meniscus.contrast.darkest = Color::from_rgb(0x80, 0x80, 0x80);

        // -- Exec
        let tokens = Tokens::new(meniscus, supported());

        // -- Check
        // A user who knows nothing darker than mid grey sits behind the
        // shell gets lighter glass, still readable over that grey.
        let default = test_tokens();
        assert!(tokens.opacity.glass < default.opacity.glass);
        assert!(tokens.opacity.frost < default.opacity.frost);
        let shown = tokens.ambient.background.over(meniscus.contrast.darkest);
        assert!(tokens.text.glass_2.contrast_ratio(shown) >= MIN_TEXT_CONTRAST);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_new_see_through_never_takes_more_tint_than_frost() -> Result<()> {
        // -- Setup & Fixtures
        // Over a white backdrop frost needs no lift, so it stays at the
        // user's 10%, below the see-through token.
        let mut meniscus = Meniscus::default();
        meniscus.contrast.darkest = Color::white();
        let preferences = Preferences {
            frost_opacity: Some(Opacity::from_percent(10)),
            ..supported()
        };

        // -- Exec
        let tokens = Tokens::new(meniscus, preferences);

        // -- Check
        assert_eq!(tokens.opacity.frost.percent(), 10);
        assert!(tokens.opacity.frost < meniscus.frost.see_through_opacity);
        assert_eq!(tokens.see_through, tokens.frost.background);
        let default = test_tokens();
        assert_eq!(
            default.see_through.alpha,
            meniscus.frost.see_through_opacity.alpha()
        );

        Ok(())
    }

    #[test]
    fn test_theme_tokens_inset_radius_inside_a_frost_panel_takes_the_minimum() -> Result<()> {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        // 14 px container less 16 px padding leaves nothing, so 6 px holds.
        assert_eq!(tokens.inset_radius(), 6.);
        assert_eq!(tokens.inset_radius(), tokens.radii.minimum);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_paper_text_meets_minimum_contrast() -> Result<()> {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        assert!(tokens.paper.text.contrast_ratio(tokens.paper.background) >= MIN_TEXT_CONTRAST);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_selection_is_the_hug_and_its_ink_reads_on_frost() -> Result<()> {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        // Section 6.3, study 5: white 82%, an accent border at 38%, and the
        // accent ink.
        let SelectionToken { fill, border, text } = tokens.selection;
        assert_eq!(fill, Color::white().with_opacity(Opacity::from_percent(82)));
        assert_eq!(
            border,
            tokens.accent.with_opacity(Opacity::from_percent(38))
        );
        assert_eq!(text, tokens.accent_ink);
        for behind in [Color::black(), Color::white()] {
            let shown = fill.over(tokens.frost.background.over(behind));
            assert!(text.contrast_ratio(shown) >= MIN_TEXT_CONTRAST);
        }

        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_wallpaper_accent_keeps_the_selection_ink_readable() -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();

        // -- Exec & Check
        for accent in [
            Color::from_rgb(250, 240, 20),
            Color::from_rgb(200, 100, 50),
            Color::from_rgb(20, 20, 30),
        ] {
            tokens.set_wallpaper_accent(Some(accent));
            let SelectionToken { fill, border, text } = tokens.selection;
            assert_eq!(text, tokens.accent_ink);
            assert_eq!(
                Color {
                    alpha: 255,
                    ..border
                },
                accent
            );
            for behind in [Color::black(), Color::white()] {
                let shown = fill.over(tokens.frost.background.over(behind));
                assert!(text.contrast_ratio(shown) >= MIN_TEXT_CONTRAST, "{accent}");
            }
        }

        Ok(())
    }

    #[test]
    fn test_theme_tokens_set_preferences_solid_frost_draws_a_solid_selection() -> Result<()> {
        // -- Setup & Fixtures
        let mut tokens = test_tokens();
        assert!(tokens.selection.fill.alpha < 255);

        // -- Exec
        tokens.set_preferences(Preferences {
            reduced_transparency: true,
            ..supported()
        });

        // -- Check
        assert_eq!(tokens.selection.fill.alpha, 255);
        assert_ne!(tokens.selection.fill, tokens.frost.background);
        assert!(tokens.selection.text.contrast_ratio(tokens.selection.fill) >= MIN_TEXT_CONTRAST);

        Ok(())
    }

    #[test]
    fn test_theme_tokens_default_focus_ring_is_the_accent_at_60_with_a_gap() -> Result<()> {
        // -- Exec
        let tokens = test_tokens();

        // -- Check
        // Section 8: a 2 px accent ring at 60% with a 3 px gap.
        let FocusToken {
            color,
            ring,
            width,
            gap,
        } = tokens.focus;
        assert_eq!(color, tokens.accent);
        assert_eq!(ring, tokens.accent.with_opacity(Opacity::from_percent(60)));
        assert_eq!((width, gap), (2., 3.));

        Ok(())
    }

    #[test]
    fn test_theme_tokens_control_state_fill_moves_each_state_its_own_way() -> Result<()> {
        // -- Setup & Fixtures
        let resting = Color::from_rgb(0xDD, 0xE6, 0xF1).with_opacity(Opacity::from_percent(65));
        let accent = Color::from_rgb(0x35, 0x84, 0xE4);
        let fill = |state: ControlState| state.fill(resting, accent);
        let shown = |state: ControlState| fill(state).over(Color::black()).luminance();

        // -- Exec & Check
        // Each state is judged as drawn over a dark backdrop: hovering mixes
        // in white and adds opacity, so the drawn fill is lighter. Pressing
        // tints the fill toward the accent, so blue rises relative to red
        // and the fill differs from the resting and hovered fills.
        assert_eq!(fill(ControlState::Resting), resting);
        assert!(shown(ControlState::Hovered) > shown(ControlState::Resting));
        assert!(fill(ControlState::Pressed).blue > fill(ControlState::Pressed).red);
        assert_ne!(fill(ControlState::Pressed), fill(ControlState::Resting));
        assert_ne!(fill(ControlState::Pressed), fill(ControlState::Hovered));
        assert!(fill(ControlState::Focused).blue > fill(ControlState::Focused).red);
        assert!(shown(ControlState::Disabled) > shown(ControlState::Hovered));

        Ok(())
    }

    #[test]
    fn test_theme_tokens_tint_with_binary_search_keeps_partial_tint() -> Result<()> {
        let base = Color::from_rgb(0xF5, 0xF5, 0xF5);
        let accent = Color::from_rgb(0x10, 0x10, 0x10);
        let ink = Color::from_rgb(0x20, 0x20, 0x20);
        let mut material = Translucent {
            key: "test.partial_tint",
            tint: base,
            fallback: base,
            floor: Opacity::from_percent(100),
            inks: Inks::from_single(ink),
            states: &[ControlState::Resting],
        };

        material.tint_with(accent, 0.80, &[ink]);

        assert_ne!(
            material.tint, base,
            "binary search should keep a partial readable tint"
        );
        assert_ne!(
            material.tint,
            base.mix(accent, 0.80),
            "full 0.80 mix should be clamped for dark-on-dark contrast"
        );
        assert!(ink.contrast_ratio(material.tint) >= MIN_TEXT_CONTRAST);
        Ok(())
    }

    #[test]
    fn test_theme_tokens_tint_surface_policy_and_high_contrast() -> Result<()> {
        let base = Color::from_rgb(0xEE, 0xF2, 0xF5);
        let tokens = test_tokens();
        let inks = [tokens.colors.ink];

        let tinted = tokens.tint_surface(base, 0.08, TintPolicy::Inherit, &inks);
        assert_ne!(tinted, base);
        let untintable = TintPolicy::untintable("semantic danger");
        assert_eq!(untintable.reason(), Some("semantic danger"));
        assert_eq!(TintPolicy::Inherit.reason(), None);
        assert_eq!(tokens.tint_surface(base, 0.08, untintable, &inks), base);
        assert_eq!(
            tokens.tint_surface(base, 0.0, TintPolicy::Inherit, &inks),
            base
        );
        assert_eq!(
            tokens.tint_surface(base, f32::NAN, TintPolicy::Inherit, &inks),
            base
        );

        let hc_prefs = Preferences {
            high_contrast: true,
            ..supported()
        };
        let hc_tokens = Tokens::new(Meniscus::default(), hc_prefs);
        assert_eq!(
            hc_tokens.tint_surface(base, 0.08, TintPolicy::Inherit, &inks),
            base
        );
        Ok(())
    }

    #[test]
    fn test_theme_tokens_solid_mode_tints_non_high_contrast_only() -> Result<()> {
        let meniscus = Meniscus::default();
        let red = Color::from_rgb(0xE0, 0x20, 0x20);
        let blue = Color::from_rgb(0x20, 0x40, 0xE0);

        let solid_prefs = Preferences {
            compositor_blur: BlurCapability::Unsupported,
            ..Preferences::default()
        };
        let mut solid_red = Tokens::new(meniscus, solid_prefs);
        solid_red.set_wallpaper_accent(Some(red));
        let mut solid_blue = Tokens::new(meniscus, solid_prefs);
        solid_blue.set_wallpaper_accent(Some(blue));
        assert_ne!(
            solid_red.ambient.background, solid_blue.ambient.background,
            "solid non-high-contrast ambient should tint with accent"
        );
        assert_ne!(
            solid_red.frost.background, solid_blue.frost.background,
            "solid non-high-contrast frost should tint with accent"
        );
        assert_ne!(
            solid_red.dark_frost.background, solid_blue.dark_frost.background,
            "solid non-high-contrast dark_frost should tint with accent"
        );

        let hc_prefs = Preferences {
            high_contrast: true,
            compositor_blur: BlurCapability::Unsupported,
            ..Preferences::default()
        };
        let mut hc_red = Tokens::new(meniscus, hc_prefs);
        hc_red.set_wallpaper_accent(Some(red));
        let mut hc_blue = Tokens::new(meniscus, hc_prefs);
        hc_blue.set_wallpaper_accent(Some(blue));
        assert_eq!(
            hc_red.ambient.background, hc_blue.ambient.background,
            "high-contrast ambient should skip accent tinting"
        );
        assert_eq!(
            hc_red.frost.background, hc_blue.frost.background,
            "high-contrast frost should skip accent tinting"
        );
        assert_eq!(
            hc_red.dark_frost.background, hc_blue.dark_frost.background,
            "high-contrast dark_frost should skip accent tinting"
        );
        Ok(())
    }
}

// endregion: --- Tests
