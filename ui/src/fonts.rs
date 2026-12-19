//! Resolve these roles once at startup or on a preference worker.
use gpui_kit::{Font, FontFallbacks, Global, font};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontPreferences {
    pub interface: Option<String>,
    pub serif: Option<String>,
    pub monospace: Option<String>,
    pub emoji: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Families {
    pub interface: String,
    pub serif: String,
    pub monospace: String,
    pub emoji: String,
}

impl Global for Families {}

impl FontPreferences {
    /// The supplied resolver returns None for a missing family.
    pub fn resolve(&self, lookup: impl Fn(&str) -> Option<String>) -> Families {
        let choose = |choice: &Option<String>, alias: &str| {
            choice
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(&lookup)
                .or_else(|| lookup(alias))
                .unwrap_or_else(|| alias.to_owned())
        };
        Families {
            interface: choose(&self.interface, "system-ui"),
            serif: choose(&self.serif, "serif"),
            monospace: choose(&self.monospace, "monospace"),
            emoji: choose(&self.emoji, "emoji"),
        }
    }

    /// Blocking. Call before starting GPUI or on a worker.
    pub fn resolve_fontconfig(&self) -> Families {
        self.resolve(|name| {
            let output = std::process::Command::new("fc-match")
                .args(["-f", "%{family[0]}", "--", name])
                .output()
                .ok()?;
            let family = String::from_utf8(output.stdout).ok()?;
            let generic = matches!(
                name,
                "system-ui" | "sans-serif" | "serif" | "monospace" | "emoji"
            );
            (output.status.success()
                && !family.is_empty()
                && (generic || family.eq_ignore_ascii_case(name)))
            .then_some(family)
        })
    }
}

impl Families {
    pub fn interface_font(&self) -> Font {
        let mut result = font(self.interface.clone());
        result.fallbacks = Some(FontFallbacks::from_fonts(vec![self.emoji.clone()]));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fonts_resolve_each_role_independently() {
        let prefs = FontPreferences {
            interface: Some("Missing".into()),
            monospace: Some("Code".into()),
            emoji: Some(" ".into()),
            ..Default::default()
        };
        let fonts = prefs.resolve(|name| (name != "Missing").then(|| format!("Resolved {name}")));
        assert_eq!(fonts.interface, "Resolved system-ui");
        assert_eq!(fonts.monospace, "Resolved Code");
        assert_eq!(fonts.serif, "Resolved serif");
        assert_eq!(fonts.emoji, "Resolved emoji");
    }
}
