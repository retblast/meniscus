//! Meniscus materials protocol v5 runtime types and emitter surface.
//!
//! Thin, GPUI/Wayland-free data layer. Apps and Meniscus queue profile and
//! region updates through [`MaterialsV5Emitter`]; a future compositor bridge
//! consumes the queued buffer.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaterialKind {
    None,
    Glass,
    Frost,
    DarkFrost,
    Droplet,
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlurLevels {
    None,
    Half,
    HalfAndQuarter,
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
pub enum ReducedMotionMode {
    Full,
    Reduced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntentState {
    Idle,
    Hover,
    Pressed,
    Active,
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
        // FNV-1a 32-bit over a stable field encoding.
        let mut hash: u32 = 0x811c_9dc5;
        let bytes = format!("{:?}", self);
        for b in bytes.bytes() {
            hash ^= b as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MotionProfile {
    pub duration_ms: u32,
    pub curve: MotionCurve,
    pub reduced_motion: bool,
}

impl MotionProfile {
    pub fn content_hash(&self) -> u32 {
        let mut hash: u32 = 0x811c_9dc5;
        let bytes = format!("{:?}", self);
        for b in bytes.bytes() {
            hash ^= b as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShadowProfile {
    pub blur: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub opacity: f32,
}

impl ShadowProfile {
    pub fn content_hash(&self) -> u32 {
        let mut hash: u32 = 0x811c_9dc5;
        let bytes = format!("{:?}", self);
        for b in bytes.bytes() {
            hash ^= b as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManagedRegion {
    pub region_id: u64,
    pub quad: [f32; 8],
    pub radius: f32,
    pub profile_id: u64,
    pub motion_id: u64,
    pub shadow_id: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IntentUpdate {
    pub region_id: u64,
    pub intent: IntentState,
}

#[derive(Clone, Debug)]
pub enum MaterialsV5Command {
    SetProfile {
        id: u64,
        profile: MaterialProfile,
        hash: u32,
    },
    SetMotionProfile {
        id: u64,
        profile: MotionProfile,
        hash: u32,
    },
    SetShadowProfile {
        id: u64,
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
    profile_hashes: std::collections::HashSet<u32>,
}

impl MaterialsV5Buffer {
    pub fn new() -> Self {
        Self::default()
    }
}

impl MaterialsV5Emitter for MaterialsV5Buffer {
    fn queue(&mut self, cmd: MaterialsV5Command) {
        let hash = match &cmd {
            MaterialsV5Command::SetProfile { hash, .. }
            | MaterialsV5Command::SetMotionProfile { hash, .. }
            | MaterialsV5Command::SetShadowProfile { hash, .. } => Some(*hash),
            _ => None,
        };
        if let Some(h) = hash
            && !self.profile_hashes.insert(h)
        {
            return;
        }
        self.queue.push_back(cmd);
    }
}

impl MaterialsV5Buffer {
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
            reduced_motion: false,
        }
    }

    fn sample_shadow_profile() -> ShadowProfile {
        ShadowProfile {
            blur: 12.0,
            offset_x: 0.0,
            offset_y: 4.0,
            opacity: 0.3,
        }
    }

    #[test]
    fn test_material_profile_content_hash_deterministic() {
        let profile = sample_material_profile();
        assert_eq!(
            profile.content_hash(),
            sample_material_profile().content_hash()
        );
        assert_eq!(profile.content_hash(), profile.content_hash());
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
        changed_motion.duration_ms = 120;
        assert_ne!(motion.content_hash(), changed_motion.content_hash());

        let shadow = sample_shadow_profile();
        assert_eq!(
            shadow.content_hash(),
            sample_shadow_profile().content_hash()
        );
        let mut changed_shadow = shadow.clone();
        changed_shadow.opacity = 0.4;
        assert_ne!(shadow.content_hash(), changed_shadow.content_hash());
    }

    #[test]
    fn test_emitter_dedupes_already_registered_profile_hash() {
        let mut buf = MaterialsV5Buffer::new();
        let profile = sample_material_profile();
        let hash = profile.content_hash();
        buf.queue(MaterialsV5Command::SetProfile {
            id: 1,
            profile: profile.clone(),
            hash,
        });
        // Same hash under a different id is still already registered.
        buf.queue(MaterialsV5Command::SetProfile {
            id: 2,
            profile,
            hash,
        });
        assert_eq!(buf.len(), 1);
        assert_eq!(buf.drain().len(), 1);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_emitter_dedupes_across_profile_kinds_and_queues_distinct_hashes() {
        let mut buf = MaterialsV5Buffer::new();
        let motion = sample_motion_profile();
        let hash = motion.content_hash();
        buf.queue(MaterialsV5Command::SetMotionProfile {
            id: 1,
            profile: motion.clone(),
            hash,
        });
        buf.queue(MaterialsV5Command::SetMotionProfile {
            id: 1,
            profile: motion,
            hash,
        });
        buf.queue(MaterialsV5Command::SetShadowProfile {
            id: 1,
            profile: sample_shadow_profile(),
            hash,
        });
        assert_eq!(buf.len(), 1);
        buf.queue(MaterialsV5Command::SetShadowProfile {
            id: 1,
            profile: sample_shadow_profile(),
            hash: sample_shadow_profile().content_hash(),
        });
        assert_eq!(buf.len(), 2);
    }

    #[test]
    fn test_emitter_queues_distinct_hashes_and_non_profile_commands() {
        let mut buf = MaterialsV5Buffer::new();
        buf.queue(MaterialsV5Command::SetProfile {
            id: 1,
            profile: sample_material_profile(),
            hash: 0x1111_1111,
        });
        buf.queue(MaterialsV5Command::SetProfile {
            id: 2,
            profile: sample_material_profile(),
            hash: 0x2222_2222,
        });
        let region = ManagedRegion {
            region_id: 1,
            quad: [0.0; 8],
            radius: 8.0,
            profile_id: 1,
            motion_id: 1,
            shadow_id: None,
        };
        buf.queue(MaterialsV5Command::AddManagedRegion(region.clone()));
        buf.queue(MaterialsV5Command::AddManagedRegion(region));
        assert_eq!(buf.len(), 4);
    }
}
