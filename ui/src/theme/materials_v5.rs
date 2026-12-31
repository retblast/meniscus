//! Meniscus materials protocol v5 runtime types and emitter surface.
//!
//! This module implements the v6-compatible protocol surface while keeping
//! the module name intact so downstream imports do not break.
//!
//! Thin, GPUI/Wayland-free data layer mirroring
//! `docs/design/meniscus-material-manager.xml`. Apps and Meniscus queue profile
//! and region updates through [`MaterialsV5Emitter`]; a future compositor
//! bridge consumes the queued buffer.

use std::collections::{HashMap, HashSet, VecDeque};

struct Fnv1a(u32);

impl Fnv1a {
    const OFFSET_BASIS: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;

    fn new() -> Self {
        Self(Self::OFFSET_BASIS)
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u32::from(b);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_f32(&mut self, v: f32) {
        let bits = if v.is_nan() {
            f32::NAN.to_bits()
        } else if v == 0.0 {
            0.0_f32.to_bits()
        } else {
            v.to_bits()
        };
        self.write_bytes(&bits.to_le_bytes());
    }

    fn write_str(&mut self, s: &str) {
        let bytes = s.as_bytes();
        self.write_u32(bytes.len() as u32);
        self.write_bytes(bytes);
    }

    fn finish(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum MaterialKind {
    None = 0,
    Glass = 1,
    Frost = 2,
    DarkFrost = 3,
    Droplet = 4,
    Panel = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum BlurLevels {
    None = 0,
    Half = 1,
    HalfAndQuarter = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProfilePrefs(pub u32);

impl ProfilePrefs {
    pub const REDUCED_MOTION: u32 = 1 << 0;
    pub const HIGH_CONTRAST: u32 = 1 << 1;
    pub const REDUCED_TRANSPARENCY: u32 = 1 << 2;
    pub const POWER_SAVER: u32 = 1 << 3;
    pub const FORCE_OPAQUE: u32 = 1 << 4;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionCurve {
    CubicBezier(f32, f32, f32, f32),
    Overshoot(f32),
    Spring { omega: f32, damping: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ReducedMotionMode {
    Normal = 0,
    Reduced = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum IntentState {
    Idle = 0,
    Hover = 1,
    HoverLeave = 2,
    Press = 3,
    Release = 4,
    Activate = 5,
}

/// A material look profile.
///
/// `rim_reach` (125.0 in the sample profile) matches
/// `WindowRim::reach_px` and `ControlLighting::rim_light_reach`.
/// The sample profile uses `rim_opacity: 0.5` for local preview;
/// `WindowRim::default().opacity` is 14% (`0.14`) for compositor
/// window glints. The two values serve different surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialProfile {
    pub kind: MaterialKind,
    pub refraction_px: f32,
    pub chromatic_fringe: f32,
    pub absorption: f32,
    pub press_shade: f32,
    pub rest_x: f32,
    pub rest_y: f32,
    pub rim_reach: f32,
    pub halo_radius: f32,
    pub halo_opacity: f32,
    pub rim_opacity: f32,
    pub nested_rim_opacity: f32,
    pub move_duration_ms: u32,
    pub rest_duration_ms: u32,
    pub blur_levels: BlurLevels,
    pub prefs: ProfilePrefs,
    pub compositor_owned: bool,
}

impl MaterialProfile {
    pub fn content_hash(&self) -> u32 {
        let mut h = Fnv1a::new();
        h.write_u8(1);
        h.write_u32(self.kind as u32);
        h.write_f32(self.refraction_px);
        h.write_f32(self.chromatic_fringe);
        h.write_f32(self.absorption);
        h.write_f32(self.press_shade);
        h.write_f32(self.rest_x);
        h.write_f32(self.rest_y);
        h.write_f32(self.rim_reach);
        h.write_f32(self.halo_radius);
        h.write_f32(self.halo_opacity);
        h.write_f32(self.rim_opacity);
        h.write_f32(self.nested_rim_opacity);
        h.write_u32(self.move_duration_ms);
        h.write_u32(self.rest_duration_ms);
        h.write_u32(self.blur_levels as u32);
        h.write_u32(self.prefs.0);
        h.write_bool(self.compositor_owned);
        h.finish()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MotionProfile {
    pub duration_ms: u32,
    pub curve: MotionCurve,
    pub reduced_motion: ReducedMotionMode,
}

impl MotionProfile {
    pub fn content_hash(&self) -> u32 {
        let mut h = Fnv1a::new();
        h.write_u8(2);
        h.write_u32(self.duration_ms);
        match self.curve {
            MotionCurve::CubicBezier(x1, y1, x2, y2) => {
                h.write_u32(0);
                h.write_f32(x1);
                h.write_f32(y1);
                h.write_f32(x2);
                h.write_f32(y2);
            }
            MotionCurve::Overshoot(k) => {
                h.write_u32(1);
                h.write_f32(k);
            }
            MotionCurve::Spring { omega, damping } => {
                h.write_u32(2);
                h.write_f32(omega);
                h.write_f32(damping);
            }
        }
        h.write_u32(self.reduced_motion as u32);
        h.finish()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShadowProfile {
    pub offset_x: f32,
    pub offset_y: f32,
    pub sigma: f32,
    pub spread: f32,
    pub color: String,
    pub focused_opacity: f32,
    pub unfocused_opacity: f32,
}

impl ShadowProfile {
    pub fn content_hash(&self) -> u32 {
        let mut h = Fnv1a::new();
        h.write_u8(3);
        h.write_f32(self.offset_x);
        h.write_f32(self.offset_y);
        h.write_f32(self.sigma);
        h.write_f32(self.spread);
        h.write_str(&self.color);
        h.write_f32(self.focused_opacity);
        h.write_f32(self.unfocused_opacity);
        h.finish()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManagedRegion {
    pub region_id: u32,
    pub tag: String,
    pub quad: [f32; 8],
    pub radius: f32,
    pub clip_rect: [f32; 4],
    pub z_order: i32,
    pub profile_id: String,
    pub motion_id: String,
    pub shadow_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IntentUpdate {
    pub region_id: u32,
    pub state: IntentState,
    pub timestamp_ms: u32,
    pub anchor_x: f32,
    pub anchor_y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MaterialsV5Command {
    SetProfile {
        id: String,
        profile: MaterialProfile,
        hash: u32,
    },
    SetMotionProfile {
        id: String,
        profile: MotionProfile,
        hash: u32,
    },
    SetShadowProfile {
        id: String,
        profile: ShadowProfile,
        hash: u32,
    },
    AddManagedRegion(ManagedRegion),
    SetIntent(IntentUpdate),
}

pub trait MaterialsV5Emitter {
    fn queue(&mut self, cmd: MaterialsV5Command);
}

#[derive(Default)]
pub struct MaterialsV5Buffer {
    queue: VecDeque<MaterialsV5Command>,
    material_hashes: HashSet<u32>,
    motion_hashes: HashSet<u32>,
    shadow_hashes: HashSet<u32>,
    last_regions: Vec<ManagedRegion>,
}

impl MaterialsV5Buffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a batched frame of managed regions, skipping emission when the
    /// region list is identical to the previous committed frame.
    ///
    /// Returns `true` when commands were queued.
    pub fn commit_frame(&mut self, regions: &[ManagedRegion]) -> bool {
        if self.last_regions == regions {
            return false;
        }
        self.last_regions.clear();
        self.last_regions.extend_from_slice(regions);
        for region in regions {
            self.queue
                .push_back(MaterialsV5Command::AddManagedRegion(region.clone()));
        }
        true
    }

    pub fn drain(&mut self) -> Vec<MaterialsV5Command> {
        self.queue.drain(..).collect()
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

impl MaterialsV5Emitter for MaterialsV5Buffer {
    fn queue(&mut self, cmd: MaterialsV5Command) {
        let inserted = match &cmd {
            MaterialsV5Command::SetProfile { hash, .. } => self.material_hashes.insert(*hash),
            MaterialsV5Command::SetMotionProfile { hash, .. } => self.motion_hashes.insert(*hash),
            MaterialsV5Command::SetShadowProfile { hash, .. } => self.shadow_hashes.insert(*hash),
            MaterialsV5Command::AddManagedRegion(_) | MaterialsV5Command::SetIntent(_) => true,
        };
        if !inserted {
            return;
        }
        self.queue.push_back(cmd);
    }
}

/// Wire-quantized backdrop tone sample emitted by v7 `region_backdrop_tone`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackdropTone {
    pub region_id: u32,
    pub luma: u16,
    pub spread: u16,
    pub hue: u16,
    pub chroma: u16,
}

impl BackdropTone {
    /// Returns a copy with luma, spread, and chroma clamped to `0..=1000`
    /// and hue clamped to `0..=359`. Achromatic tones (chroma `0`)
    /// normalize hue to `0`.
    pub fn clamped(self) -> Self {
        let chroma = self.chroma.min(1000);
        Self {
            luma: self.luma.min(1000),
            spread: self.spread.min(1000),
            hue: if chroma == 0 { 0 } else { self.hue.min(359) },
            chroma,
            ..self
        }
    }

    /// Returns luma clamped to `0..=1000` and normalized to `0.0..=1.0`.
    pub fn normalized_luma(&self) -> f32 {
        f32::from(self.luma.min(1000)) / 1000.0
    }

    /// Returns spread clamped to `0..=1000` and normalized to `0.0..=1.0`.
    pub fn normalized_spread(&self) -> f32 {
        f32::from(self.spread.min(1000)) / 1000.0
    }

    /// Returns chroma clamped to `0..=1000` and normalized to `0.0..=1.0`.
    pub fn normalized_chroma(&self) -> f32 {
        f32::from(self.chroma.min(1000)) / 1000.0
    }

    /// Returns hue clamped to `0..=359` and normalized to `0.0..=1.0`.
    pub fn normalized_hue(&self) -> f32 {
        f32::from(self.hue.min(359)) / 359.0
    }

    /// Returns `true` when chroma is zero (hue is ignored).
    pub fn is_achromatic(&self) -> bool {
        self.chroma == 0
    }
}

/// Foreground ink polarity chosen from backdrop luminance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InkPolarity {
    Light,
    Dark,
}

/// Hysteresis and timing parameters for adaptive backdrop contrast (v7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropToneConfig {
    pub dark_threshold: f32,
    pub light_threshold: f32,
    pub min_delta: u16,
    pub cooldown_ms: u32,
    pub jump_bypass_delta: u16,
    pub scrim_fade_ms: u32,
    pub ink_fade_ms: u32,
}

impl Default for BackdropToneConfig {
    fn default() -> Self {
        Self {
            dark_threshold: 0.42,
            light_threshold: 0.58,
            min_delta: 50,
            cooldown_ms: 150,
            jump_bypass_delta: 250,
            scrim_fade_ms: 180,
            ink_fade_ms: 100,
        }
    }
}

/// Per-region adaptive backdrop tone state with deadband and cooldown gating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackdropToneState {
    last_tone: Option<BackdropTone>,
    last_timestamp_ms: Option<u32>,
    polarity: InkPolarity,
}

impl Default for BackdropToneState {
    fn default() -> Self {
        Self {
            last_tone: None,
            last_timestamp_ms: None,
            polarity: InkPolarity::Light,
        }
    }
}

impl BackdropToneState {
    /// Creates a new state starting with `initial_polarity`.
    pub fn new(initial_polarity: InkPolarity) -> Self {
        Self {
            last_tone: None,
            last_timestamp_ms: None,
            polarity: initial_polarity,
        }
    }

    /// Returns the last accepted tone, if any.
    pub fn last_tone(&self) -> Option<BackdropTone> {
        self.last_tone
    }

    /// Returns the timestamp of the last accepted tone update, if any.
    pub fn last_timestamp_ms(&self) -> Option<u32> {
        self.last_timestamp_ms
    }

    /// Returns the current ink polarity.
    pub fn polarity(&self) -> InkPolarity {
        self.polarity
    }

    /// Applies an incoming tone sample if it passes delta and cooldown checks.
    ///
    /// Matches `rcomp` server hysteresis: clamps incoming values, includes
    /// circular hue delta when both samples have `chroma > 0`, bypasses the
    /// settle cooldown on jumps `>= jump_bypass_delta`, and accepts a polarity
    /// flip once the cooldown has elapsed.
    ///
    /// Returns `true` when the state accepted the sample.
    pub fn update(
        &mut self,
        incoming: BackdropTone,
        timestamp_ms: u32,
        config: &BackdropToneConfig,
    ) -> bool {
        let incoming = incoming.clamped();
        let luma = incoming.normalized_luma();
        let next_polarity = if luma <= config.dark_threshold {
            InkPolarity::Light
        } else if luma >= config.light_threshold {
            InkPolarity::Dark
        } else {
            self.polarity
        };
        let polarity_flipped = next_polarity != self.polarity;

        if let (Some(prev), Some(prev_ts)) = (self.last_tone, self.last_timestamp_ms) {
            let mut max_delta = prev
                .luma
                .abs_diff(incoming.luma)
                .max(prev.spread.abs_diff(incoming.spread))
                .max(prev.chroma.abs_diff(incoming.chroma));
            if prev.chroma > 0 && incoming.chroma > 0 {
                let diff = prev.hue.abs_diff(incoming.hue);
                let min_deg = diff.min(360 - diff);
                let hue_delta = (u32::from(min_deg) * 1000 / 360) as u16;
                max_delta = max_delta.max(hue_delta);
            }
            let elapsed = timestamp_ms.wrapping_sub(prev_ts);
            let accepted = max_delta >= config.jump_bypass_delta
                || (elapsed >= config.cooldown_ms
                    && (max_delta >= config.min_delta || polarity_flipped));
            if !accepted {
                return false;
            }
        }

        self.polarity = next_polarity;
        self.last_tone = Some(incoming);
        self.last_timestamp_ms = Some(timestamp_ms);
        true
    }

    /// Returns additional scrim opacity derived from backdrop spread,
    /// clamped to `0.0..=1.0`.
    pub fn scrim_boost(&self, spread_weight: f32) -> f32 {
        self.last_tone
            .map_or(0.0, |tone| {
                tone.normalized_spread() * spread_weight.clamp(0.0, 1.0)
            })
            .clamp(0.0, 1.0)
    }
}

/// Per-region table of [`BackdropToneState`] entries keyed by `region_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackdropToneTracker {
    regions: HashMap<u32, BackdropToneState>,
}

impl Default for BackdropToneTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl BackdropToneTracker {
    /// Creates an empty per-region backdrop tone tracker.
    pub fn new() -> Self {
        Self {
            regions: HashMap::new(),
        }
    }

    /// Updates the tracked state for `incoming.region_id`.
    ///
    /// Returns `true` when the sample was accepted.
    pub fn update(
        &mut self,
        incoming: BackdropTone,
        timestamp_ms: u32,
        config: &BackdropToneConfig,
    ) -> bool {
        self.regions
            .entry(incoming.region_id)
            .or_default()
            .update(incoming, timestamp_ms, config)
    }

    /// Returns the tracked state for `region_id`, if present.
    pub fn state(&self, region_id: u32) -> Option<&BackdropToneState> {
        self.regions.get(&region_id)
    }

    /// Returns the active ink polarity for `region_id`, or `fallback` when unseen.
    pub fn polarity(&self, region_id: u32, fallback: InkPolarity) -> InkPolarity {
        self.regions
            .get(&region_id)
            .map_or(fallback, BackdropToneState::polarity)
    }

    /// Returns the adaptive scrim boost for `region_id`, or `0.0` when unseen.
    pub fn scrim_boost(&self, region_id: u32, spread_weight: f32) -> f32 {
        self.regions
            .get(&region_id)
            .map_or(0.0, |state| state.scrim_boost(spread_weight))
    }

    /// Drops any tracked region for which `keep` returns `false`.
    pub fn retain_regions(&mut self, keep: impl Fn(u32) -> bool) {
        self.regions.retain(|&region_id, _| keep(region_id));
    }

    /// Removes all tracked region entries.
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    /// Returns the number of tracked regions.
    pub fn len(&self) -> usize {
        self.regions.len()
    }

    /// Returns `true` when no regions are tracked.
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }
}

/// Hybrid transition state for adaptive backdrop scrim opacity and ink polarity.
///
/// Scrim boost interpolates over `config.scrim_fade_ms` (default 180 ms) while
/// ink polarity crossfades over `config.ink_fade_ms` (default 100 ms). Under
/// `reduced_motion`, all changes snap immediately and [`Self::is_animating`]
/// returns `false`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropToneTransition {
    scrim_from: f32,
    scrim_to: f32,
    scrim_started_ms: u32,
    ink_from: InkPolarity,
    ink_to: InkPolarity,
    ink_started_ms: u32,
}

impl Default for BackdropToneTransition {
    fn default() -> Self {
        Self::new(InkPolarity::Light)
    }
}

impl BackdropToneTransition {
    /// Creates a settled transition at `initial_polarity` with zero scrim boost.
    pub fn new(initial_polarity: InkPolarity) -> Self {
        Self {
            scrim_from: 0.0,
            scrim_to: 0.0,
            scrim_started_ms: 0,
            ink_from: initial_polarity,
            ink_to: initial_polarity,
            ink_started_ms: 0,
        }
    }

    /// Retargets scrim boost and ink polarity from the current interpolated state.
    pub fn set_target(
        &mut self,
        scrim_boost: f32,
        polarity: InkPolarity,
        timestamp_ms: u32,
        config: &BackdropToneConfig,
        reduced_motion: bool,
    ) {
        let target_scrim = scrim_boost.clamp(0.0, 1.0);
        if reduced_motion {
            self.scrim_from = target_scrim;
            self.scrim_to = target_scrim;
            self.scrim_started_ms = timestamp_ms;
            self.ink_from = polarity;
            self.ink_to = polarity;
            self.ink_started_ms = timestamp_ms;
            return;
        }

        if (target_scrim - self.scrim_to).abs() > 1e-4 {
            self.scrim_from = self.current_scrim_boost(timestamp_ms, config, false);
            self.scrim_to = target_scrim;
            self.scrim_started_ms = timestamp_ms;
        }

        if polarity != self.ink_to {
            self.ink_from = self.ink_to;
            self.ink_to = polarity;
            self.ink_started_ms = timestamp_ms;
        }
    }

    /// Returns the interpolated scrim boost in `0.0..=1.0` at `timestamp_ms`.
    pub fn current_scrim_boost(
        &self,
        timestamp_ms: u32,
        config: &BackdropToneConfig,
        reduced_motion: bool,
    ) -> f32 {
        if reduced_motion || config.scrim_fade_ms == 0 {
            return self.scrim_to;
        }
        let elapsed = timestamp_ms.wrapping_sub(self.scrim_started_ms);
        if elapsed >= config.scrim_fade_ms {
            return self.scrim_to;
        }
        let t = (elapsed as f32 / config.scrim_fade_ms as f32).clamp(0.0, 1.0);
        (self.scrim_from + (self.scrim_to - self.scrim_from) * t).clamp(0.0, 1.0)
    }

    /// Returns `(from_polarity, to_polarity, progress)` with `progress` in `0.0..=1.0`.
    pub fn ink_mix(
        &self,
        timestamp_ms: u32,
        config: &BackdropToneConfig,
        reduced_motion: bool,
    ) -> (InkPolarity, InkPolarity, f32) {
        if reduced_motion || self.ink_from == self.ink_to || config.ink_fade_ms == 0 {
            return (self.ink_to, self.ink_to, 1.0);
        }
        let elapsed = timestamp_ms.wrapping_sub(self.ink_started_ms);
        if elapsed >= config.ink_fade_ms {
            return (self.ink_to, self.ink_to, 1.0);
        }
        let t = (elapsed as f32 / config.ink_fade_ms as f32).clamp(0.0, 1.0);
        (self.ink_from, self.ink_to, t)
    }

    /// Returns `true` only while a scrim or ink fade is still in progress.
    pub fn is_animating(
        &self,
        timestamp_ms: u32,
        config: &BackdropToneConfig,
        reduced_motion: bool,
    ) -> bool {
        if reduced_motion {
            return false;
        }
        let scrim_active = (self.scrim_to - self.scrim_from).abs() > 1e-4
            && config.scrim_fade_ms > 0
            && timestamp_ms.wrapping_sub(self.scrim_started_ms) < config.scrim_fade_ms;
        let ink_active = self.ink_from != self.ink_to
            && config.ink_fade_ms > 0
            && timestamp_ms.wrapping_sub(self.ink_started_ms) < config.ink_fade_ms;
        scrim_active || ink_active
    }
}

/// Applies `scrim_boost` to `base_alpha` when `enabled`, clamping to `0.0..=1.0`.
pub fn apply_adaptive_scrim_alpha(base_alpha: f32, scrim_boost: f32, enabled: bool) -> f32 {
    let base = base_alpha.clamp(0.0, 1.0);
    if !enabled {
        return base;
    }
    (base + scrim_boost.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

/// Returns `true` when adaptive scrim adjustment is allowed by active prefs.
pub fn adaptive_scrim_enabled(
    reduced_transparency: bool,
    high_contrast: bool,
    power_saver: bool,
) -> bool {
    !(reduced_transparency || high_contrast || power_saver)
}

/// Computes mean hue (0..=359) and chroma (0..=1000) using Cartesian averaging
/// to avoid wraparound discontinuity at 359/0 degrees.
pub fn mean_hue_chroma_cartesian(samples: &[(f32, f32)]) -> (u16, u16) {
    if samples.is_empty() {
        return (0, 0);
    }

    let mut sum_x = 0.0_f32;
    let mut sum_y = 0.0_f32;
    for &(hue_deg, chroma) in samples {
        let c = chroma.clamp(0.0, 1.0);
        let rad = hue_deg.to_radians();
        sum_x += c * rad.cos();
        sum_y += c * rad.sin();
    }

    let count = samples.len() as f32;
    let mx = sum_x / count;
    let my = sum_y / count;
    let mean_chroma = (mx * mx + my * my).sqrt().clamp(0.0, 1.0);
    let chroma_u16 = (mean_chroma * 1000.0).round() as u16;
    if chroma_u16 == 0 {
        return (0, 0);
    }

    let mut deg = my.atan2(mx).to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    let hue_u16 = (deg.round() as u16) % 360;
    (hue_u16, chroma_u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_material_profile() -> MaterialProfile {
        MaterialProfile {
            kind: MaterialKind::Glass,
            refraction_px: 18.0,
            chromatic_fringe: 0.28,
            absorption: 0.1,
            press_shade: 0.2,
            rest_x: 0.15,
            rest_y: 0.0,
            rim_reach: 125.0,
            halo_radius: 85.0,
            halo_opacity: 0.1,
            rim_opacity: 0.5,
            nested_rim_opacity: 0.3,
            move_duration_ms: 90,
            rest_duration_ms: 600,
            blur_levels: BlurLevels::Half,
            prefs: ProfilePrefs(0),
            compositor_owned: true,
        }
    }

    fn sample_motion_profile() -> MotionProfile {
        MotionProfile {
            duration_ms: 90,
            curve: MotionCurve::Overshoot(1.2),
            reduced_motion: ReducedMotionMode::Normal,
        }
    }

    fn sample_shadow_profile() -> ShadowProfile {
        ShadowProfile {
            offset_x: 0.0,
            offset_y: 4.0,
            sigma: 12.0,
            spread: 0.0,
            color: "#000000".to_string(),
            focused_opacity: 0.3,
            unfocused_opacity: 0.15,
        }
    }

    fn sample_region(region_id: u32, z_order: i32) -> ManagedRegion {
        ManagedRegion {
            region_id,
            tag: "glass.pebble".to_string(),
            quad: [0.0, 0.0, 120.0, 0.0, 120.0, 40.0, 0.0, 40.0],
            radius: 12.0,
            clip_rect: [0.0, 0.0, 400.0, 300.0],
            z_order,
            profile_id: "glass".to_string(),
            motion_id: "micro".to_string(),
            shadow_id: "pebble-contact".to_string(),
        }
    }

    #[test]
    fn test_material_profile_content_hash_deterministic() {
        let profile = sample_material_profile();
        assert_eq!(
            profile.content_hash(),
            sample_material_profile().content_hash()
        );
        // Signed zero normalizes to positive zero for canonical hashing.
        let mut neg_zero = sample_material_profile();
        neg_zero.rest_y = -0.0;
        assert_eq!(profile.content_hash(), neg_zero.content_hash());
    }

    #[test]
    fn test_write_f32_canonicalizes_nan_payloads_and_signed_zero() {
        let mut nan_one = Fnv1a::new();
        nan_one.write_f32(f32::from_bits(0x7fc0_0001));
        let mut nan_two = Fnv1a::new();
        nan_two.write_f32(f32::from_bits(0x7fc0_0002));
        assert_eq!(nan_one.finish(), nan_two.finish());

        let mut negative_zero = Fnv1a::new();
        negative_zero.write_f32(-0.0);
        let mut positive_zero = Fnv1a::new();
        positive_zero.write_f32(0.0);
        assert_eq!(negative_zero.finish(), positive_zero.finish());

        // Canonicalization also applies through a profile content hash.
        let mut nan_payload_one = sample_material_profile();
        nan_payload_one.absorption = f32::from_bits(0x7fc0_0001);
        let mut nan_payload_two = sample_material_profile();
        nan_payload_two.absorption = f32::from_bits(0x7fc0_0002);
        assert_eq!(
            nan_payload_one.content_hash(),
            nan_payload_two.content_hash()
        );
    }

    #[test]
    fn test_material_profile_content_hash_changed_field_differs() {
        let base = sample_material_profile();
        let mut changed = sample_material_profile();
        changed.absorption = 0.25;
        assert_ne!(base.content_hash(), changed.content_hash());
        let mut changed_kind = sample_material_profile();
        changed_kind.kind = MaterialKind::Frost;
        assert_ne!(base.content_hash(), changed_kind.content_hash());
    }

    #[test]
    fn test_motion_and_shadow_content_hash_deterministic_and_sensitive() {
        let motion = sample_motion_profile();
        assert_eq!(
            motion.content_hash(),
            sample_motion_profile().content_hash()
        );
        let mut changed_motion = motion.clone();
        changed_motion.reduced_motion = ReducedMotionMode::Reduced;
        assert_ne!(motion.content_hash(), changed_motion.content_hash());

        let shadow = sample_shadow_profile();
        assert_eq!(
            shadow.content_hash(),
            sample_shadow_profile().content_hash()
        );
        let mut changed_color = shadow.clone();
        changed_color.color = "#112233".to_string();
        assert_ne!(shadow.content_hash(), changed_color.content_hash());
        let mut changed_opacity = shadow.clone();
        changed_opacity.focused_opacity = 0.4;
        assert_ne!(shadow.content_hash(), changed_opacity.content_hash());
    }

    #[test]
    fn test_emitter_dedupes_per_profile_kind() {
        let mut buf = MaterialsV5Buffer::new();
        let shared_hash = 0xdead_beef;
        buf.queue(MaterialsV5Command::SetProfile {
            id: "glass".to_string(),
            profile: sample_material_profile(),
            hash: shared_hash,
        });
        // Duplicate within the same kind is dropped.
        buf.queue(MaterialsV5Command::SetProfile {
            id: "glass-alt".to_string(),
            profile: sample_material_profile(),
            hash: shared_hash,
        });
        // Same hash in different profile kinds is kept.
        buf.queue(MaterialsV5Command::SetMotionProfile {
            id: "micro".to_string(),
            profile: sample_motion_profile(),
            hash: shared_hash,
        });
        buf.queue(MaterialsV5Command::SetShadowProfile {
            id: "contact".to_string(),
            profile: sample_shadow_profile(),
            hash: shared_hash,
        });
        assert_eq!(buf.len(), 3);
        assert_eq!(buf.drain().len(), 3);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_commit_frame_batches_and_skips_unchanged_idle_frame() {
        let mut buf = MaterialsV5Buffer::new();
        let frame = vec![sample_region(1, 0), sample_region(2, 1)];

        assert!(buf.commit_frame(&frame));
        assert_eq!(buf.len(), 2);
        buf.drain();

        // Identical idle frame emits zero requests.
        assert!(!buf.commit_frame(&frame));
        assert!(buf.is_empty());

        // Changing clip_rect or z_order emits a new batch.
        let mut moved = frame.clone();
        moved[1].z_order = 5;
        assert!(buf.commit_frame(&moved));
        assert_eq!(buf.len(), 2);
        buf.drain();

        let mut clipped = moved.clone();
        clipped[0].clip_rect = [10.0, 10.0, 200.0, 100.0];
        assert!(buf.commit_frame(&clipped));
        assert_eq!(buf.len(), 2);
    }

    #[test]
    fn test_intent_update_fields_match_xml() {
        let mut buf = MaterialsV5Buffer::new();
        buf.queue(MaterialsV5Command::SetIntent(IntentUpdate {
            region_id: 7,
            state: IntentState::Press,
            timestamp_ms: 1234,
            anchor_x: 16.0,
            anchor_y: 8.0,
        }));
        assert_eq!(buf.len(), 1);
    }

    fn tone(luma: u16, spread: u16, hue: u16, chroma: u16) -> BackdropTone {
        BackdropTone {
            region_id: 1,
            luma,
            spread,
            hue,
            chroma,
        }
    }

    #[test]
    fn test_backdrop_tone_hysteresis_deadband() {
        let cfg = BackdropToneConfig::default();
        let mut state = BackdropToneState::new(InkPolarity::Light);

        // Dark backdrop selects light ink.
        assert!(state.update(tone(300, 100, 0, 0), 0, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Light);

        // Inside 0.42..0.58 deadband keeps current polarity.
        assert!(state.update(tone(500, 100, 0, 0), 200, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Light);

        // Bright backdrop (>= 0.58) flips to dark ink.
        assert!(state.update(tone(600, 100, 0, 0), 400, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Dark);

        // Returning inside deadband keeps dark ink.
        assert!(state.update(tone(450, 100, 0, 0), 600, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Dark);

        // Dropping to <= 0.42 (delta >= min_delta) flips back to light ink.
        assert!(state.update(tone(400, 100, 0, 0), 800, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Light);
    }

    #[test]
    fn test_backdrop_tone_min_delta_and_cooldown() {
        let cfg = BackdropToneConfig::default();
        let mut state = BackdropToneState::default();

        assert!(state.update(tone(500, 200, 0, 100), 1000, &cfg));

        // Delta < min_delta (50) is suppressed even after cooldown.
        assert!(!state.update(tone(549, 200, 0, 100), 2000, &cfg));
        assert_eq!(state.last_timestamp_ms(), Some(1000));

        // Delta >= 50 but within cooldown (150 ms) and < jump_bypass (250) is suppressed.
        assert!(!state.update(tone(600, 200, 0, 100), 1100, &cfg));
        assert_eq!(state.last_timestamp_ms(), Some(1000));

        // Jump >= 250 bypasses cooldown immediately.
        assert!(state.update(tone(800, 200, 0, 100), 1120, &cfg));
        assert_eq!(state.last_timestamp_ms(), Some(1120));
        assert_eq!(state.polarity(), InkPolarity::Dark);
    }

    #[test]
    fn test_mean_hue_chroma_cartesian_red_wraparound() {
        let (hue, chroma) = mean_hue_chroma_cartesian(&[(359.0, 0.8), (1.0, 0.8)]);
        assert_eq!(hue, 0);
        assert!((790..=810).contains(&chroma));

        assert_eq!(mean_hue_chroma_cartesian(&[]), (0, 0));
        assert_eq!(mean_hue_chroma_cartesian(&[(120.0, 0.0)]), (0, 0));
    }

    #[test]
    fn test_backdrop_tone_clamping_and_normalization() {
        let clamped = tone(1200, 2000, 400, 1500).clamped();
        assert_eq!(clamped.luma, 1000);
        assert_eq!(clamped.spread, 1000);
        assert_eq!(clamped.hue, 359);
        assert_eq!(clamped.chroma, 1000);

        // Achromatic tones normalize hue to 0.
        assert_eq!(
            BackdropTone {
                region_id: 1,
                luma: 500,
                spread: 100,
                hue: 240,
                chroma: 0,
            }
            .clamped()
            .hue,
            0
        );

        // Normalization clamps even without calling `clamped` first.
        let raw = tone(2000, 500, 720, 1000);
        assert_eq!(raw.normalized_luma(), 1.0);
        assert_eq!(raw.normalized_spread(), 0.5);
        assert_eq!(raw.normalized_hue(), 1.0);
        assert_eq!(raw.normalized_chroma(), 1.0);
        assert!(!raw.is_achromatic());
        assert!(tone(0, 0, 0, 0).is_achromatic());
    }

    #[test]
    fn test_backdrop_tone_config_defaults() {
        let cfg = BackdropToneConfig::default();
        assert_eq!(cfg.dark_threshold, 0.42);
        assert_eq!(cfg.light_threshold, 0.58);
        assert_eq!(cfg.min_delta, 50);
        assert_eq!(cfg.cooldown_ms, 150);
        assert_eq!(cfg.jump_bypass_delta, 250);
        assert_eq!(cfg.scrim_fade_ms, 180);
        assert_eq!(cfg.ink_fade_ms, 100);
        assert!((80..=120).contains(&cfg.ink_fade_ms));
    }

    #[test]
    fn test_backdrop_tone_scrim_boost_and_prefs() {
        let cfg = BackdropToneConfig::default();
        let mut state = BackdropToneState::default();
        assert_eq!(state.scrim_boost(0.2), 0.0);

        assert!(state.update(tone(300, 500, 0, 0), 0, &cfg));
        assert!((state.scrim_boost(0.2) - 0.1).abs() < 1e-6);

        assert!(adaptive_scrim_enabled(false, false, false));
        assert!(!adaptive_scrim_enabled(true, false, false));
        assert!(!adaptive_scrim_enabled(false, true, false));
        assert!(!adaptive_scrim_enabled(false, false, true));
    }

    #[test]
    fn test_backdrop_tone_hue_delta_and_clamping_parity() {
        let cfg = BackdropToneConfig::default();
        let mut state = BackdropToneState::default();

        // Chromatic sample at 359 deg.
        assert!(state.update(tone(500, 100, 359, 400), 0, &cfg));

        // Wraparound to 1 deg is 2 deg (~5/1000) -> suppressed.
        assert!(!state.update(tone(500, 100, 1, 400), 500, &cfg));

        // Moving 30 deg (~83/1000) passes min_delta after cooldown.
        assert!(state.update(tone(500, 100, 29, 400), 500, &cfg));

        // Unclamped input clamps safely (hue 400 -> 359) without underflow.
        assert!(state.update(tone(500, 100, 400, 400), 1000, &cfg));
        assert_eq!(state.last_tone().map(|t| t.hue), Some(359));

        // Achromatic samples ignore hue changes.
        let mut neutral = BackdropToneState::default();
        assert!(neutral.update(tone(500, 100, 10, 0), 0, &cfg));
        assert!(!neutral.update(tone(500, 100, 190, 0), 500, &cfg));
    }

    #[test]
    fn test_backdrop_tone_polarity_flip_accepted_after_cooldown() {
        let cfg = BackdropToneConfig::default();
        let mut state = BackdropToneState::new(InkPolarity::Light);
        assert!(state.update(tone(540, 100, 0, 0), 100, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Light);

        // Delta is 40 (< min_delta 50), but crossing 0.58 flips polarity.
        // Suppressed inside cooldown, accepted once cooldown elapses.
        assert!(!state.update(tone(580, 100, 0, 0), 200, &cfg));
        assert!(state.update(tone(580, 100, 0, 0), 250, &cfg));
        assert_eq!(state.polarity(), InkPolarity::Dark);
    }

    #[test]
    fn test_backdrop_tone_tracker_multi_region_and_retain() {
        let cfg = BackdropToneConfig::default();
        let mut tracker = BackdropToneTracker::new();
        assert!(tracker.is_empty());
        assert_eq!(tracker.polarity(9, InkPolarity::Light), InkPolarity::Light);
        assert_eq!(tracker.scrim_boost(9, 0.25), 0.0);

        let r1 = BackdropTone {
            region_id: 1,
            luma: 250,
            spread: 400,
            hue: 0,
            chroma: 0,
        };
        let r2 = BackdropTone {
            region_id: 2,
            luma: 800,
            spread: 600,
            hue: 120,
            chroma: 300,
        };
        assert!(tracker.update(r1, 0, &cfg));
        assert!(tracker.update(r2, 0, &cfg));
        assert_eq!(tracker.len(), 2);
        assert_eq!(tracker.polarity(1, InkPolarity::Dark), InkPolarity::Light);
        assert_eq!(tracker.polarity(2, InkPolarity::Light), InkPolarity::Dark);
        assert!((tracker.scrim_boost(1, 0.5) - 0.2).abs() < 1e-6);
        assert!(tracker.state(2).is_some());

        tracker.retain_regions(|id| id == 2);
        assert_eq!(tracker.len(), 1);
        assert!(tracker.state(1).is_none());

        tracker.clear();
        assert!(tracker.is_empty());
    }

    #[test]
    fn test_backdrop_tone_transition_hybrid_and_reduced_motion() {
        let cfg = BackdropToneConfig::default();
        let mut tr = BackdropToneTransition::new(InkPolarity::Light);
        assert!(!tr.is_animating(0, &cfg, false));

        tr.set_target(0.2, InkPolarity::Dark, 1000, &cfg, false);
        assert!(tr.is_animating(1000, &cfg, false));
        assert!((tr.current_scrim_boost(1090, &cfg, false) - 0.1).abs() < 1e-5);
        let (from, to, ink_t) = tr.ink_mix(1050, &cfg, false);
        assert_eq!((from, to), (InkPolarity::Light, InkPolarity::Dark));
        assert!((ink_t - 0.5).abs() < 1e-5);

        // Ink finishes at 100 ms; scrim continues to 180 ms.
        assert_eq!(
            tr.ink_mix(1100, &cfg, false),
            (InkPolarity::Dark, InkPolarity::Dark, 1.0)
        );
        assert!(tr.is_animating(1100, &cfg, false));

        // Interrupt mid-flight scrim transition preserves continuity.
        tr.set_target(0.0, InkPolarity::Dark, 1090, &cfg, false);
        assert!((tr.current_scrim_boost(1090, &cfg, false) - 0.1).abs() < 1e-5);
        assert!((tr.current_scrim_boost(1180, &cfg, false) - 0.05).abs() < 1e-5);
        assert!(!tr.is_animating(1270, &cfg, false));
        assert_eq!(tr.current_scrim_boost(1270, &cfg, false), 0.0);

        // Reduced motion snaps immediately and never animates.
        tr.set_target(0.3, InkPolarity::Light, 2000, &cfg, true);
        assert!(!tr.is_animating(2000, &cfg, true));
        assert!((tr.current_scrim_boost(2000, &cfg, true) - 0.3).abs() < 1e-6);
        assert_eq!(
            tr.ink_mix(2000, &cfg, true),
            (InkPolarity::Light, InkPolarity::Light, 1.0)
        );
    }

    #[test]
    fn test_apply_adaptive_scrim_alpha() {
        assert!((apply_adaptive_scrim_alpha(0.5, 0.2, false) - 0.5).abs() < 1e-6);
        assert!((apply_adaptive_scrim_alpha(0.5, 0.2, true) - 0.7).abs() < 1e-6);
        assert_eq!(apply_adaptive_scrim_alpha(0.9, 0.4, true), 1.0);
        assert_eq!(apply_adaptive_scrim_alpha(-0.2, -0.5, true), 0.0);
    }
}
