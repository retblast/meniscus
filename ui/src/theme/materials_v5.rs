//! Meniscus materials protocol v5 runtime types and emitter surface.
//!
//! This module implements the v6-compatible protocol surface while keeping
//! the module name intact so downstream imports do not break.
//!
//! Thin, GPUI/Wayland-free data layer mirroring
//! `docs/design/meniscus-material-manager.xml`. Apps and Meniscus queue profile
//! and region updates through [`MaterialsV5Emitter`]; a future compositor
//! bridge consumes the queued buffer.

use std::collections::{HashSet, VecDeque};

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
}
