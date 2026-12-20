//! Resolve system policy without overwriting the user's saved preferences.
use crate::theme::Preferences;
use serde::Deserialize;

pub const SYSTEM_POLICY: &str = "/etc/meniscus/policy.json";
pub const REDUCED_MOTION_OPTION: &str = "programs.meniscus.reducedMotion";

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

/// Ignore new keys so older applications can use a newer system policy.
#[derive(Default, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    reduced_motion: Option<bool>,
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
}
