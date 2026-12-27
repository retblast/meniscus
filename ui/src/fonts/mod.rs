//! Font role resolution, emoji font installation and Fontconfig lookup.
//!
//! Resolve the four typography roles once at startup or on a preference
//! worker and store [`Families`] as a GPUI global. Call
//! [`load_emoji_fallback`] on the worker before drawing text so GPUI keeps
//! the colour emoji font as a fallback for every weight.
//!
//! The emoji font is rebuilt by [`emoji_font::fallback_copy_of_file`]: the
//! copy maps `m` to a blank glyph and adds a weight axis to work around the
//! renderer's fallback selection rules. Hosts can override the installed
//! font path with `MENISCUS_EMOJI_FONT`, or pass a path directly to
//! [`load_emoji_fallback`].

use std::path::{Path, PathBuf};

use gpui::{Font, FontFallbacks, Global, TextSystem, font};
use log::warn;

pub mod emoji_font;

#[cfg(test)]
mod test_log;

/// The colour emoji family that UI text falls back to.
pub const EMOJI_FONT_FAMILY: &str = "Noto Color Emoji";

/// Environment variable naming an explicit emoji font file.
pub const EMOJI_FONT_ENV: &str = "MENISCUS_EMOJI_FONT";

/// Role choices before resolution.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontPreferences {
    pub interface: Option<String>,
    pub serif: Option<String>,
    pub monospace: Option<String>,
    pub emoji: Option<String>,
}

/// Resolved family names for the four typography roles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Families {
    pub interface: String,
    pub serif: String,
    pub monospace: String,
    pub emoji: String,
}

impl Global for Families {}

/// Resolved file paths for the four typography roles, when Fontconfig gives
/// them. Consumers no longer need to shell out to `fc-list` themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontFiles {
    pub interface: Option<PathBuf>,
    pub serif: Option<PathBuf>,
    pub monospace: Option<PathBuf>,
    pub emoji: Option<PathBuf>,
}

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
        self.resolve_fontconfig_with_files().0
    }

    /// Resolve family names and matched file paths through Fontconfig.
    pub fn resolve_fontconfig_with_files(&self) -> (Families, FontFiles) {
        let lookup = |name: &str| {
            let output = std::process::Command::new("fc-match")
                .args(["-f", "%{family[0]}\t%{file}", "--", name])
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            let stdout = String::from_utf8(output.stdout).ok()?;
            parse_fc_match_output(&stdout, name)
        };
        let choose = |choice: &Option<String>, alias: &str| {
            let matched = choice
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(lookup)
                .or_else(|| lookup(alias));
            match matched {
                Some((family, file)) => (family, file),
                None => (alias.to_owned(), None),
            }
        };
        let (interface, interface_file) = choose(&self.interface, "system-ui");
        let (serif, serif_file) = choose(&self.serif, "serif");
        let (monospace, monospace_file) = choose(&self.monospace, "monospace");
        let (emoji, emoji_file) = choose(&self.emoji, "emoji");
        let families = Families {
            interface,
            serif,
            monospace,
            emoji,
        };
        let files = FontFiles {
            interface: interface_file,
            serif: serif_file,
            monospace: monospace_file,
            emoji: emoji_file.or_else(|| system_font_file(EMOJI_FONT_FAMILY)),
        };
        (families, files)
    }
}

fn parse_fc_match_output(output: &str, name: &str) -> Option<(String, Option<PathBuf>)> {
    let line = output.lines().next()?;
    let (family, file) = match line.split_once('\t') {
        Some((family, file)) => {
            let file = file.trim();
            (family, (!file.is_empty()).then(|| PathBuf::from(file)))
        }
        None => (line, None),
    };
    let generic = matches!(
        name,
        "system-ui" | "sans-serif" | "serif" | "monospace" | "emoji"
    );
    (!family.is_empty() && (generic || family.eq_ignore_ascii_case(name)))
        .then(|| (family.to_owned(), file))
}

impl Families {
    pub fn interface_font(&self) -> Font {
        let mut result = font(self.interface.clone());
        result.fallbacks = Some(FontFallbacks::from_fonts(vec![self.emoji.clone()]));
        result
    }
}

/// Find the file of an installed font family through Fontconfig.
pub fn system_font_file(family: &str) -> Option<PathBuf> {
    let output = std::process::Command::new("fc-list")
        .args(["-f", "%{file}\n", &format!(":family={family}")])
        .output()
        .ok()?;
    let files = String::from_utf8(output.stdout).ok()?;
    let file = files.lines().next()?;
    (output.status.success() && !file.is_empty()).then(|| file.into())
}

/// Resolve the emoji font file: `MENISCUS_EMOJI_FONT`, then the installed
/// family through Fontconfig.
pub fn emoji_font_file() -> Option<PathBuf> {
    resolve_emoji_font_file(
        std::env::var_os(EMOJI_FONT_ENV)
            .map(PathBuf::from)
            .as_deref(),
    )
}

/// Resolve an emoji font file with an explicit override path.
pub fn resolve_emoji_font_file(override_path: Option<&Path>) -> Option<PathBuf> {
    override_path
        .map(Path::to_path_buf)
        .or_else(|| system_font_file(EMOJI_FONT_FAMILY))
}

/// Install the rebuilt colour emoji font into `text_system`.
///
/// Returns whether the emoji family can be used: the fallback copy loaded,
/// or the family is already installed. Only the copy draws every emoji in
/// colour at every weight. A path that cannot be copied is logged once and
/// counts as absent: not a regular file, above
/// [`emoji_font::MAX_FILE_LEN`], or not a copyable font.
pub fn load_emoji_fallback(
    text_system: &TextSystem,
    installed: &[String],
    font_file: Option<&Path>,
) -> bool {
    let installed = installed.iter().any(|family| family == EMOJI_FONT_FAMILY);
    let Some(path) = font_file else {
        if installed {
            warn_font("could not find the emoji font's file, so some emoji draw in monochrome");
        }
        return installed;
    };
    let result = emoji_font::fallback_copy_of_file(path).and_then(|font| {
        text_system
            .add_fonts(vec![font.into()])
            .map_err(|error| meniscus_core::Error::custom(error.to_string()))
    });
    if let Err(error) = result {
        warn_font(&format!("could not load the emoji font: {error}"));
        return installed;
    }
    true
}

fn warn_font(message: &str) {
    warn!("{message}");
    #[cfg(test)]
    test_log::record(log::Level::Warn, message.to_owned());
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

    #[test]
    fn test_fonts_resolve_emoji_font_file_prefers_override() {
        let override_path = PathBuf::from("/tmp/custom-emoji.ttf");
        assert_eq!(
            resolve_emoji_font_file(Some(&override_path)),
            Some(override_path)
        );
    }

    #[test]
    fn test_fonts_parse_fc_match_output() {
        assert_eq!(
            parse_fc_match_output("Inter\t/usr/share/fonts/Inter.ttf\n", "Inter"),
            Some((
                "Inter".to_owned(),
                Some(PathBuf::from("/usr/share/fonts/Inter.ttf"))
            ))
        );
        assert_eq!(
            parse_fc_match_output("Noto Sans\t", "system-ui"),
            Some(("Noto Sans".to_owned(), None))
        );
        assert_eq!(
            parse_fc_match_output("Noto Sans", "system-ui"),
            Some(("Noto Sans".to_owned(), None))
        );
        assert_eq!(
            parse_fc_match_output("Fallback\t/usr/share/fonts/Fallback.ttf", "Missing"),
            None
        );
    }
}
