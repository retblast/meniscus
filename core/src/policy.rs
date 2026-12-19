//! Resolve system policy without overwriting the user's saved preferences.
use crate::theme::Preferences;
use serde::Deserialize;

pub const SYSTEM_POLICY: &str = "/etc/meniscus/policy.json";
pub const REDUCED_MOTION_OPTION: &str = "programs.meniscus.reducedMotion";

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
}
