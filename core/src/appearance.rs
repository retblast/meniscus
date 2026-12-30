//! Versioned desktop appearance snapshot contract (`org.meniscus.Appearance1`).
//!
//! Keeps system transport and D-Bus connections out of `meniscus-core`. Hosts
//! subscribe to `org.meniscus.Appearance1`, pass incoming snapshots through
//! [`AppearanceState::apply`], and fall back to standalone defaults when no
//! provider is running.
use crate::theme::{Color, Preferences};
use serde::{Deserialize, Serialize};

/// Well-known D-Bus interface name for Meniscus live appearance updates.
pub const APPEARANCE_INTERFACE: &str = "org.meniscus.Appearance1";
/// Well-known D-Bus object path for Meniscus live appearance updates.
pub const APPEARANCE_PATH: &str = "/org/meniscus/Appearance1";
/// Current schema version for [`AppearanceSnapshot`].
pub const APPEARANCE_SCHEMA_VERSION: u32 = 1;

/// Snapshot published by the desktop appearance authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSnapshot {
    /// Monotonic schema version. Reject snapshots newer than supported if needed.
    pub version: u32,
    /// Monotonic provider generation used to reject stale replies.
    pub generation: u64,
    /// Optional wallpaper-derived or user-chosen accent color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Color>,
    /// Whether reduced motion is active.
    pub reduced_motion: bool,
    /// Whether high contrast is active.
    pub high_contrast: bool,
    /// Whether reduced transparency is active.
    pub reduced_transparency: bool,
    /// Whether power saver mode is active.
    pub power_saver: bool,
    /// Whether scrollbars stay visible whenever content overflows.
    #[serde(default)]
    pub always_show_scrollbars: bool,
}

impl Default for AppearanceSnapshot {
    fn default() -> Self {
        Self {
            version: APPEARANCE_SCHEMA_VERSION,
            generation: 0,
            accent: None,
            reduced_motion: false,
            high_contrast: false,
            reduced_transparency: false,
            power_saver: false,
            always_show_scrollbars: false,
        }
    }
}

impl AppearanceSnapshot {
    /// Apply the snapshot's boolean preference flags onto `preferences`.
    pub fn apply_to(&self, preferences: &mut Preferences) {
        preferences.reduced_motion = self.reduced_motion;
        preferences.high_contrast = self.high_contrast;
        preferences.reduced_transparency = self.reduced_transparency;
        preferences.power_saver = self.power_saver;
        preferences.always_show_scrollbars = self.always_show_scrollbars;
    }
}

/// Client-side state tracking the newest accepted [`AppearanceSnapshot`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppearanceState {
    current: AppearanceSnapshot,
    connected: bool,
}

impl AppearanceState {
    /// Returns the active snapshot (standalone defaults before the first update).
    pub fn snapshot(&self) -> AppearanceSnapshot {
        self.current
    }

    /// Returns `true` while a live provider snapshot is active.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Apply a snapshot only if its generation is strictly newer than the last
    /// accepted one. Returns `true` if the snapshot was accepted.
    pub fn apply(&mut self, incoming: AppearanceSnapshot) -> bool {
        if incoming.version != APPEARANCE_SCHEMA_VERSION {
            return false;
        }
        if self.connected && incoming.generation <= self.current.generation {
            return false;
        }
        self.current = incoming;
        self.connected = true;
        true
    }

    /// Mark the provider disconnected while keeping the last valid snapshot.
    pub fn mark_disconnected(&mut self) {
        self.connected = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_appearance_state_rejects_stale_and_wrong_version() {
        let mut state = AppearanceState::default();
        assert!(!state.is_connected());

        let v1 = AppearanceSnapshot {
            generation: 2,
            reduced_motion: true,
            ..Default::default()
        };
        assert!(state.apply(v1));
        assert!(state.is_connected());
        assert!(state.snapshot().reduced_motion);

        // Stale or duplicate generation is rejected.
        let stale = AppearanceSnapshot {
            generation: 1,
            reduced_motion: false,
            ..Default::default()
        };
        assert!(!state.apply(stale));
        assert!(state.snapshot().reduced_motion);

        // Unsupported schema version is rejected.
        let future = AppearanceSnapshot {
            version: 99,
            generation: 10,
            reduced_motion: false,
            ..Default::default()
        };
        assert!(!state.apply(future));
        assert!(state.snapshot().reduced_motion);
    }

    #[test]
    fn test_appearance_snapshot_apply_to_propagates_always_show_scrollbars() {
        let snap = AppearanceSnapshot {
            always_show_scrollbars: true,
            ..Default::default()
        };
        let mut prefs = Preferences::default();
        assert!(!prefs.always_show_scrollbars);
        snap.apply_to(&mut prefs);
        assert!(prefs.always_show_scrollbars);
    }

    #[test]
    fn test_appearance_snapshot_json_without_always_show_scrollbars_defaults_false()
    -> Result<(), Box<dyn std::error::Error>> {
        let json = r#"{"version":1,"generation":1,"reducedMotion":false,"highContrast":false,"reducedTransparency":false,"powerSaver":false}"#;
        let snap: AppearanceSnapshot = serde_json::from_str(json)?;
        assert!(!snap.always_show_scrollbars);
        Ok(())
    }

    #[test]
    fn test_appearance_state_disconnect_keeps_last_valid_snapshot() {
        let mut state = AppearanceState::default();
        let snap = AppearanceSnapshot {
            generation: 1,
            high_contrast: true,
            ..Default::default()
        };
        assert!(state.apply(snap));
        state.mark_disconnected();
        assert!(!state.is_connected());
        assert!(state.snapshot().high_contrast);
    }

    #[test]
    fn test_appearance_snapshot_apply_to_preferences() {
        let snap = AppearanceSnapshot {
            generation: 3,
            reduced_motion: true,
            high_contrast: true,
            reduced_transparency: false,
            power_saver: true,
            ..Default::default()
        };
        let mut prefs = Preferences::default();
        snap.apply_to(&mut prefs);
        assert!(prefs.reduced_motion);
        assert!(prefs.high_contrast);
        assert!(!prefs.reduced_transparency);
        assert!(prefs.power_saver);
    }
}
