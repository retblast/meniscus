//! Resolve system policy without overwriting the user's saved preferences.
use crate::theme::Preferences;
use serde::{Deserialize, Serialize};

pub const SYSTEM_POLICY: &str = "/etc/meniscus/policy.json";
pub const REDUCED_MOTION_OPTION: &str = "programs.meniscus.reducedMotion";
pub const HIGH_CONTRAST_OPTION: &str = "programs.meniscus.highContrast";
pub const REDUCED_TRANSPARENCY_OPTION: &str = "programs.meniscus.reducedTransparency";

/// Precedence layer that supplied an effective preference value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    ManagedDefault,
    UserOverride,
    Preview,
    EnforcedPolicy,
}

/// Effective value paired with the layer that produced it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved<T> {
    pub value: T,
    pub source: Source,
    pub option: Option<&'static str>,
}

impl<T> Resolved<T> {
    /// Returns `false` when an enforced policy locks this key.
    pub fn editable(&self) -> bool {
        self.source != Source::EnforcedPolicy
    }
}

/// Resolve a boolean preference using the M7 precedence order:
/// enforced policy > temporary preview > user override > managed default > built-in.
pub fn resolve_bool(
    enforced: Option<bool>,
    preview: Option<bool>,
    user_override: Option<bool>,
    managed_default: Option<bool>,
    built_in: bool,
    option: &'static str,
) -> Resolved<bool> {
    if let Some(value) = enforced {
        return Resolved {
            value,
            source: Source::EnforcedPolicy,
            option: Some(option),
        };
    }
    if let Some(value) = preview {
        return Resolved {
            value,
            source: Source::Preview,
            option: None,
        };
    }
    if let Some(value) = user_override {
        return Resolved {
            value,
            source: Source::UserOverride,
            option: None,
        };
    }
    if let Some(value) = managed_default {
        return Resolved {
            value,
            source: Source::ManagedDefault,
            option: Some(option),
        };
    }
    Resolved {
        value: built_in,
        source: Source::BuiltIn,
        option: None,
    }
}

/// Sparse user-owned preference overlay. Only keys set by the user are stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceOverlay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduced_motion: Option<bool>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_contrast: Option<bool>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduced_transparency: Option<bool>,
}

impl PreferenceOverlay {
    /// Load a sparse overlay file. A missing file produces an empty overlay.
    pub fn load(path: &std::path::Path) -> std::io::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Save the sparse overlay atomically via a sibling temp file and rename.
    pub fn save_atomic(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

        let json = serde_json::to_vec_pretty(self)?;
        let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
        std::fs::create_dir_all(parent)?;
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("overlay.json");
        let tmp = parent.join(format!("{file_name}.{}.{seq}.tmp", std::process::id()));
        let result = (|| -> std::io::Result<()> {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            file.write_all(&json)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&tmp, path)?;
            Ok(())
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(&tmp);
            return Err(error);
        }
        Ok(())
    }

    /// Resolve `reduced_motion` across enforced policy, preview, user overlay,
    /// managed default, and built-in fallback.
    pub fn resolve_reduced_motion(
        &self,
        policy: &Policy,
        preview: Option<bool>,
        managed_default: Option<bool>,
        built_in: bool,
    ) -> Resolved<bool> {
        resolve_bool(
            policy.reduced_motion,
            preview,
            self.reduced_motion,
            managed_default,
            built_in,
            REDUCED_MOTION_OPTION,
        )
    }

    /// Clear only the user's `reduced_motion` override so it reverts to the
    /// newest managed default or built-in fallback.
    pub fn revert_reduced_motion(&mut self) {
        self.reduced_motion = None;
    }

    /// Resolve `high_contrast` across enforced policy, preview, user overlay,
    /// managed default, and built-in fallback.
    pub fn resolve_high_contrast(
        &self,
        policy: &Policy,
        preview: Option<bool>,
        managed_default: Option<bool>,
        built_in: bool,
    ) -> Resolved<bool> {
        resolve_bool(
            policy.high_contrast,
            preview,
            self.high_contrast,
            managed_default,
            built_in,
            HIGH_CONTRAST_OPTION,
        )
    }

    /// Clear only the user's `high_contrast` override so it reverts to the
    /// newest managed default or built-in fallback.
    pub fn revert_high_contrast(&mut self) {
        self.high_contrast = None;
    }

    /// Resolve `reduced_transparency` across enforced policy, preview, user overlay,
    /// managed default, and built-in fallback.
    pub fn resolve_reduced_transparency(
        &self,
        policy: &Policy,
        preview: Option<bool>,
        managed_default: Option<bool>,
        built_in: bool,
    ) -> Resolved<bool> {
        resolve_bool(
            policy.reduced_transparency,
            preview,
            self.reduced_transparency,
            managed_default,
            built_in,
            REDUCED_TRANSPARENCY_OPTION,
        )
    }

    /// Clear only the user's `reduced_transparency` override so it reverts to the
    /// newest managed default or built-in fallback.
    pub fn revert_reduced_transparency(&mut self) {
        self.reduced_transparency = None;
    }
}

/// Ignore new keys so older applications can use a newer system policy.
#[derive(Default, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    #[serde(default)]
    reduced_motion: Option<bool>,

    #[serde(default)]
    high_contrast: Option<bool>,

    #[serde(default)]
    reduced_transparency: Option<bool>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Managed {
    pub option: &'static str,
}

impl Policy {
    pub fn load(path: &std::path::Path) -> std::io::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn effective(&self, mut local: Preferences) -> Preferences {
        if let Some(value) = self.reduced_motion {
            local.reduced_motion = value;
        }
        if let Some(value) = self.high_contrast {
            local.high_contrast = value;
        }
        if let Some(value) = self.reduced_transparency {
            local.reduced_transparency = value;
        }
        local
    }

    /// Use the same check for the control and for every edit command.
    pub fn can_edit_reduced_motion(&self) -> Result<(), Managed> {
        match self.reduced_motion {
            Some(_) => Err(Managed {
                option: REDUCED_MOTION_OPTION,
            }),
            None => Ok(()),
        }
    }

    pub fn set_reduced_motion(&self, local: &mut Preferences, value: bool) -> Result<(), Managed> {
        self.can_edit_reduced_motion()?;
        local.reduced_motion = value;
        Ok(())
    }

    /// Use the same check for the control and for every edit command.
    pub fn can_edit_high_contrast(&self) -> Result<(), Managed> {
        match self.high_contrast {
            Some(_) => Err(Managed {
                option: HIGH_CONTRAST_OPTION,
            }),
            None => Ok(()),
        }
    }

    pub fn set_high_contrast(&self, local: &mut Preferences, value: bool) -> Result<(), Managed> {
        self.can_edit_high_contrast()?;
        local.high_contrast = value;
        Ok(())
    }

    /// Use the same check for the control and for every edit command.
    pub fn can_edit_reduced_transparency(&self) -> Result<(), Managed> {
        match self.reduced_transparency {
            Some(_) => Err(Managed {
                option: REDUCED_TRANSPARENCY_OPTION,
            }),
            None => Ok(()),
        }
    }

    pub fn set_reduced_transparency(
        &self,
        local: &mut Preferences,
        value: bool,
    ) -> Result<(), Managed> {
        self.can_edit_reduced_transparency()?;
        local.reduced_transparency = value;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_policy_reduced_motion_release() -> Result<(), Box<dyn std::error::Error>> {
        let policy: Policy = serde_json::from_str(
            option_env!("MENISCUS_TEST_POLICY").unwrap_or(r#"{"reducedMotion":false}"#),
        )?;
        let mut local = Preferences {
            reduced_motion: true,
            high_contrast: true,
            ..Default::default()
        };
        assert!(!policy.effective(local).reduced_motion);
        assert!(policy.effective(local).high_contrast);
        assert_eq!(
            policy.set_reduced_motion(&mut local, false),
            Err(Managed {
                option: REDUCED_MOTION_OPTION
            })
        );
        let released = Policy::default();
        assert!(released.effective(local).reduced_motion);
        assert!(released.set_reduced_motion(&mut local, false).is_ok());
        assert!(!local.reduced_motion);
        Ok(())
    }

    #[test]
    fn test_policy_reduced_motion_input() -> Result<(), Box<dyn std::error::Error>> {
        let policy: Policy = serde_json::from_str(r#"{"reducedMotion":true,"future":1}"#)?;
        assert!(policy.effective(Preferences::default()).reduced_motion);
        assert!(policy.can_edit_reduced_motion().is_err());
        assert!(serde_json::from_str::<Policy>(r#"{"reducedMotion":"yes"}"#).is_err());
        Ok(())
    }

    #[test]
    fn test_policy_resolve_bool_precedence() {
        let opt = REDUCED_MOTION_OPTION;

        // Enforced policy wins over preview, override, managed default, and built-in.
        let r = resolve_bool(Some(false), Some(true), Some(true), Some(true), true, opt);
        assert!(!r.value);
        assert_eq!(r.source, Source::EnforcedPolicy);
        assert_eq!(r.option, Some(opt));
        assert!(!r.editable());

        // Without enforcement, preview wins over override, managed default, and built-in.
        let r = resolve_bool(None, Some(true), Some(false), Some(false), false, opt);
        assert!(r.value);
        assert_eq!(r.source, Source::Preview);
        assert!(r.editable());

        // Discarding preview reveals the user override; changing managed default keeps it intact.
        let r = resolve_bool(None, None, Some(false), Some(true), false, opt);
        assert!(!r.value);
        assert_eq!(r.source, Source::UserOverride);
        assert!(r.editable());

        // Reverting the user override follows the newest managed default.
        let r = resolve_bool(None, None, None, Some(true), false, opt);
        assert!(r.value);
        assert_eq!(r.source, Source::ManagedDefault);
        assert_eq!(r.option, Some(opt));
        assert!(r.editable());

        // With no layers set, fall back to built-in default.
        let r = resolve_bool(None, None, None, None, false, opt);
        assert!(!r.value);
        assert_eq!(r.source, Source::BuiltIn);
        assert_eq!(r.option, None);
        assert!(r.editable());
    }

    #[test]
    fn test_policy_overlay_round_trip_and_revert() -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            std::env::temp_dir().join(format!("meniscus-overlay-test-{}", std::process::id()));
        let path = dir.join("overlay.json");
        let _ = std::fs::remove_dir_all(&dir);

        // Missing file loads as empty overlay.
        assert_eq!(
            PreferenceOverlay::load(&path)?,
            PreferenceOverlay::default()
        );

        let mut overlay = PreferenceOverlay {
            reduced_motion: Some(false),
            ..Default::default()
        };
        overlay.save_atomic(&path)?;
        let loaded = PreferenceOverlay::load(&path)?;
        assert_eq!(loaded, overlay);

        // Overlay overrides managed default until reverted.
        let open = Policy::default();
        let r = loaded.resolve_reduced_motion(&open, None, Some(true), false);
        assert!(!r.value);
        assert_eq!(r.source, Source::UserOverride);

        // Enforced policy wins over overlay and preview.
        let locked: Policy = serde_json::from_str(r#"{"reducedMotion":true}"#)?;
        let r = loaded.resolve_reduced_motion(&locked, Some(false), Some(false), false);
        assert!(r.value);
        assert_eq!(r.source, Source::EnforcedPolicy);
        assert!(!r.editable());

        // Reverting reveals the newest managed default.
        overlay.revert_reduced_motion();
        assert_eq!(overlay.reduced_motion, None);
        let r = overlay.resolve_reduced_motion(&open, None, Some(true), false);
        assert!(r.value);
        assert_eq!(r.source, Source::ManagedDefault);

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn test_policy_overlay_additional_keys_and_revert() -> Result<(), Box<dyn std::error::Error>> {
        let mut overlay = PreferenceOverlay {
            high_contrast: Some(true),
            reduced_transparency: Some(false),
            ..Default::default()
        };
        let policy: Policy = serde_json::from_str(r#"{"highContrast":false}"#)?;

        // Enforced highContrast wins over user override.
        let hc = overlay.resolve_high_contrast(&policy, Some(true), Some(true), false);
        assert!(!hc.value);
        assert_eq!(hc.source, Source::EnforcedPolicy);
        assert_eq!(hc.option, Some(HIGH_CONTRAST_OPTION));
        assert!(!hc.editable());

        // User override for reducedTransparency wins over managed default.
        let rt = overlay.resolve_reduced_transparency(&policy, None, Some(true), false);
        assert!(!rt.value);
        assert_eq!(rt.source, Source::UserOverride);
        assert!(rt.editable());

        // Reverting only one key leaves the other intact.
        overlay.revert_reduced_transparency();
        assert_eq!(overlay.reduced_transparency, None);
        assert_eq!(overlay.high_contrast, Some(true));
        let rt = overlay.resolve_reduced_transparency(&policy, None, Some(true), false);
        assert!(rt.value);
        assert_eq!(rt.source, Source::ManagedDefault);
        assert_eq!(rt.option, Some(REDUCED_TRANSPARENCY_OPTION));

        overlay.revert_high_contrast();
        assert_eq!(overlay.high_contrast, None);
        Ok(())
    }

    #[test]
    fn test_policy_high_contrast_and_reduced_transparency() -> Result<(), Box<dyn std::error::Error>>
    {
        let policy: Policy =
            serde_json::from_str(r#"{"highContrast":true,"reducedTransparency":false}"#)?;
        let mut local = Preferences {
            high_contrast: false,
            reduced_transparency: true,
            ..Default::default()
        };
        let effective = policy.effective(local);
        assert!(effective.high_contrast);
        assert!(!effective.reduced_transparency);

        assert_eq!(
            policy.can_edit_high_contrast(),
            Err(Managed {
                option: HIGH_CONTRAST_OPTION
            })
        );
        assert_eq!(
            policy.set_high_contrast(&mut local, true),
            Err(Managed {
                option: HIGH_CONTRAST_OPTION
            })
        );
        assert_eq!(
            policy.can_edit_reduced_transparency(),
            Err(Managed {
                option: REDUCED_TRANSPARENCY_OPTION
            })
        );
        assert_eq!(
            policy.set_reduced_transparency(&mut local, false),
            Err(Managed {
                option: REDUCED_TRANSPARENCY_OPTION
            })
        );

        let open = Policy::default();
        assert!(open.can_edit_high_contrast().is_ok());
        assert!(open.set_high_contrast(&mut local, true).is_ok());
        assert!(local.high_contrast);
        assert!(open.can_edit_reduced_transparency().is_ok());
        assert!(open.set_reduced_transparency(&mut local, false).is_ok());
        assert!(!local.reduced_transparency);
        Ok(())
    }
}
