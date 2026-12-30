//! Standalone file-watcher fallback for the rshell accent color.
//!
//! When the `org.meniscus.Appearance1` D-Bus provider is unavailable,
//! applications can resolve the user's accent color from `shell.json` or
//! `tokens.toml` inside the `rshell` config directory and watch for changes
//! on a background thread.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use async_channel::{Receiver, Sender};
use log::debug;
use notify::Watcher;
use serde_json::Value;

/// Default polling interval used by [`AccentWatcher::spawn`].
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(250);

const SHELL_JSON_FILE: &str = "shell.json";
const TOKENS_TOML_FILE: &str = "tokens.toml";

/// Error returned when reading or parsing rshell accent configuration.
#[derive(Debug)]
pub enum AccentParseError {
    /// Accent string is not an exact `#rrggbb` ASCII hex color.
    InvalidHex(String),
    /// `shell.json` could not be parsed as JSON or has an unexpected root shape.
    InvalidShellJson(String),
    /// `appearance.accent` in `shell.json` is not a string or `null`.
    InvalidAccentType(&'static str),
    /// `appearance.wallpaper_accent` in `shell.json` is not a bool or `null`.
    InvalidWallpaperAccentType(&'static str),
    /// `tokens.toml` contains malformed syntax affecting `[colors].accent`.
    InvalidTokensToml(String),
    /// Reading a configuration file failed with an I/O error other than `NotFound`.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl fmt::Display for AccentParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHex(value) => {
                write!(f, "invalid accent hex color '{value}': expected #rrggbb")
            }
            Self::InvalidShellJson(message) => {
                write!(f, "invalid {SHELL_JSON_FILE}: {message}")
            }
            Self::InvalidAccentType(kind) => {
                write!(
                    f,
                    "invalid appearance.accent in {SHELL_JSON_FILE}: expected string or null, got {kind}"
                )
            }
            Self::InvalidWallpaperAccentType(kind) => {
                write!(
                    f,
                    "invalid appearance.wallpaper_accent in {SHELL_JSON_FILE}: expected bool or null, got {kind}"
                )
            }
            Self::InvalidTokensToml(message) => {
                write!(f, "invalid {TOKENS_TOML_FILE}: {message}")
            }
            Self::Io { path, source } => {
                write!(f, "failed to read {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for AccentParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Resolve the `rshell` configuration directory from XDG/HOME inputs.
///
/// Uses `xdg_config_home` only when it is absolute. Otherwise falls back to
/// `home/.config`. Returns `None` when neither yields a base directory.
pub fn rshell_config_dir(xdg_config_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(xdg) = xdg_config_home
        && xdg.is_absolute()
    {
        return Some(xdg.join("rshell"));
    }
    if let Some(home_dir) = home
        && !home_dir.as_os_str().is_empty()
    {
        return Some(home_dir.join(".config").join("rshell"));
    }
    None
}

/// Parse an exact `#rrggbb` ASCII hex color into a `0x00RRGGBB` value.
pub fn parse_hex_rgb(value: &str) -> Result<u32, AccentParseError> {
    let Some(hex) = value.strip_prefix('#') else {
        return Err(AccentParseError::InvalidHex(value.to_owned()));
    };
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(AccentParseError::InvalidHex(value.to_owned()));
    }
    u32::from_str_radix(hex, 16).map_err(|_| AccentParseError::InvalidHex(value.to_owned()))
}

/// Parse an accent color from `shell.json`.
///
/// Checks `appearance.wallpaper_accent` first (returning `wallpaper` when it
/// is `true` and `wallpaper` is `Some`), then falls back to
/// `appearance.accent`. Returns `Ok(None)` when neither applies.
pub fn parse_shell_json_accent(
    content: &str,
    wallpaper: Option<u32>,
) -> Result<Option<u32>, AccentParseError> {
    let root: Value = serde_json::from_str(content)
        .map_err(|err| AccentParseError::InvalidShellJson(err.to_string()))?;
    let Some(appearance) = root.get("appearance") else {
        return Ok(None);
    };
    if appearance.is_null() {
        return Ok(None);
    }
    let Some(map) = appearance.as_object() else {
        return Err(AccentParseError::InvalidShellJson(format!(
            "expected 'appearance' object or null, got {}",
            json_kind(appearance)
        )));
    };

    let use_wallpaper = match map.get("wallpaper_accent") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(other) => {
            return Err(AccentParseError::InvalidWallpaperAccentType(json_kind(
                other,
            )));
        }
    };
    if use_wallpaper && let Some(rgb) = wallpaper {
        return Ok(Some(rgb));
    }

    match map.get("accent") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(hex)) => parse_hex_rgb(hex).map(Some),
        Some(other) => Err(AccentParseError::InvalidAccentType(json_kind(other))),
    }
}

/// Parse `[colors].accent` from `tokens.toml`.
///
/// Returns `Ok(None)` when there is no `[colors].accent`. A malformed
/// document or a non-string accent returns an error so callers keep the
/// last valid color.
pub fn parse_tokens_toml_accent(content: &str) -> Result<Option<u32>, AccentParseError> {
    let table: toml::Table = toml::from_str(content)
        .map_err(|err| AccentParseError::InvalidTokensToml(err.to_string()))?;
    let Some(colors) = table.get("colors") else {
        return Ok(None);
    };
    let toml::Value::Table(colors) = colors else {
        return Err(AccentParseError::InvalidTokensToml(
            "expected 'colors' table".to_owned(),
        ));
    };
    let Some(accent) = colors.get("accent") else {
        return Ok(None);
    };
    let toml::Value::String(hex) = accent else {
        return Err(AccentParseError::InvalidTokensToml(
            "expected 'colors.accent' string".to_owned(),
        ));
    };
    parse_hex_rgb(hex).map(Some)
}

/// Resolve the active accent color from `dir`.
///
/// Checks `shell.json` first, then `tokens.toml`, and falls back to
/// `default_rgb`. Missing files (`NotFound`) fall through cleanly; partial or
/// malformed files return `Err` so callers can keep the last valid color.
pub fn resolve_accent(
    dir: &Path,
    wallpaper: Option<u32>,
    default_rgb: u32,
) -> Result<u32, AccentParseError> {
    if let Some(content) = read_optional_file(&dir.join(SHELL_JSON_FILE))?
        && let Some(rgb) = parse_shell_json_accent(&content, wallpaper)?
    {
        return Ok(rgb);
    }
    if let Some(content) = read_optional_file(&dir.join(TOKENS_TOML_FILE))?
        && let Some(rgb) = parse_tokens_toml_accent(&content)?
    {
        return Ok(rgb);
    }
    Ok(default_rgb)
}

/// Background polling watcher for rshell accent configuration files.
pub struct AccentWatcher {
    rx: Receiver<u32>,
}

impl AccentWatcher {
    /// Start watching the `rshell` config directory resolved from environment.
    ///
    /// If neither `XDG_CONFIG_HOME` (absolute) nor `HOME` is set, emits
    /// `default_rgb` immediately without spawning a background thread.
    pub fn spawn(default_rgb: u32) -> std::io::Result<Self> {
        let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let Some(dir) = rshell_config_dir(xdg.as_deref(), home.as_deref()) else {
            let (tx, rx) = async_channel::bounded(1);
            let _ = tx.force_send(default_rgb);
            return Ok(Self { rx });
        };
        Self::spawn_dir(dir, default_rgb, DEFAULT_POLL_INTERVAL)
    }

    /// Start watching an explicit directory at `poll_interval`.
    ///
    /// Emits the initial resolved accent (or `default_rgb` if initial read
    /// fails), then watches the directory with `notify`. `poll_interval`
    /// bounds the fallback retry interval when a watcher cannot be
    /// installed. Partial or malformed writes keep the last valid color;
    /// removing the files resets to `default_rgb`. The thread exits when
    /// the receiver is dropped.
    pub fn spawn_dir(
        dir: PathBuf,
        default_rgb: u32,
        poll_interval: Duration,
    ) -> std::io::Result<Self> {
        let (tx, rx) = async_channel::bounded(1);
        std::thread::Builder::new()
            .name("meniscus-accent-watch".into())
            .spawn(move || watch_loop(dir, default_rgb, poll_interval, tx))?;
        Ok(Self { rx })
    }

    /// Borrow the bounded receiver carrying the latest resolved accent color.
    pub fn receiver(&self) -> &Receiver<u32> {
        &self.rx
    }

    /// Take the latest resolved accent color if one is waiting.
    pub fn try_recv(&self) -> Option<u32> {
        self.rx.try_recv().ok()
    }
}

fn watch_loop(dir: PathBuf, default_rgb: u32, poll_interval: Duration, tx: Sender<u32>) {
    let initial = match resolve_accent(&dir, None, default_rgb) {
        Ok(rgb) => rgb,
        Err(error) => {
            debug!("Initial accent read failed in {}: {error}", dir.display());
            default_rgb
        }
    };
    let mut last_valid = initial;
    if tx.force_send(initial).is_err() {
        return;
    }
    // Fallback interval when no watcher can be installed; capped by
    // poll_interval so short-interval callers (tests) stay responsive.
    let fallback_timeout = if poll_interval.is_zero() {
        Duration::from_secs(2)
    } else {
        poll_interval.min(Duration::from_secs(2))
    };
    let debounce = if poll_interval >= Duration::from_millis(100) {
        Duration::from_millis(100)
    } else {
        poll_interval
    };

    while !tx.is_closed() {
        let (watcher, rx, active) = subscribe(&dir);
        let timeout = if active {
            Duration::from_secs(60)
        } else {
            fallback_timeout
        };
        match rx.recv_timeout(timeout) {
            Ok(()) => {
                if debounce > Duration::from_millis(0) {
                    std::thread::sleep(debounce);
                }
                // Drain duplicate notifications coalesced by the debounce.
                while rx.try_recv().is_ok() {}
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        drop(watcher);
        if tx.is_closed() {
            break;
        }
        match resolve_accent(&dir, None, default_rgb) {
            Ok(rgb) => {
                if rgb != last_valid {
                    last_valid = rgb;
                    if tx.force_send(rgb).is_err() {
                        break;
                    }
                }
            }
            Err(error) => {
                debug!(
                    "Keeping last valid accent after read error in {}: {error}",
                    dir.display()
                );
            }
        }
    }
}

/// Install a `notify` watcher on `dir` and up to three ancestor levels.
///
/// Watching ancestors (non-recursively) means a deleted and recreated
/// parent directory is detected and re-watched on the next cycle.
/// Returns the watcher (when installed), the wake-up receiver, and
/// whether at least one path was watched. Access events and events
/// unrelated to the config files are filtered out before waking.
fn subscribe(dir: &Path) -> (Option<notify::RecommendedWatcher>, mpsc::Receiver<()>, bool) {
    let (sender, receiver) = mpsc::sync_channel::<()>(16);
    let watched_dir = dir.to_path_buf();
    let watcher = match notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result
            && is_relevant(&watched_dir, &event)
        {
            let _ = sender.send(());
        }
    }) {
        Ok(watcher) => watcher,
        Err(error) => {
            debug!(
                "Failed to create accent watcher for {}: {error}",
                dir.display()
            );
            return (None, receiver, false);
        }
    };
    let mut watcher = watcher;
    let mut watched_any = false;
    let mut current = Some(dir);
    for _ in 0..=3 {
        let Some(path) = current else {
            break;
        };
        if path.exists() {
            match watcher.watch(path, notify::RecursiveMode::NonRecursive) {
                Ok(()) => watched_any = true,
                Err(error) => {
                    debug!("Failed to watch {}: {error}", path.display());
                }
            }
        }
        current = path.parent();
    }
    (Some(watcher), receiver, watched_any)
}

fn is_relevant(dir: &Path, event: &notify::Event) -> bool {
    if event.kind.is_access() {
        return false;
    }
    if event.paths.is_empty() {
        return true;
    }
    event.paths.iter().any(|path| {
        matches!(
            path.file_name().and_then(std::ffi::OsStr::to_str),
            Some(SHELL_JSON_FILE) | Some(TOKENS_TOML_FILE)
        ) || dir.starts_with(path)
    })
}

fn read_optional_file(path: &Path) -> Result<Option<String>, AccentParseError> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(AccentParseError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(name: &str) -> Result<Self> {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)?
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "meniscus-accent-{name}-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path)?;
            Ok(Self { path })
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn wait_for_value(watcher: &AccentWatcher, expected: u32, timeout: Duration) -> Option<u32> {
        let deadline = std::time::Instant::now() + timeout;
        let mut last = None;
        while std::time::Instant::now() < deadline {
            if let Some(value) = watcher.try_recv() {
                last = Some(value);
                if value == expected {
                    return Some(value);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        last
    }

    #[test]
    fn test_accent_watch_rshell_config_dir_resolution() {
        assert_eq!(
            rshell_config_dir(Some(Path::new("/custom/xdg")), Some(Path::new("/home/u"))),
            Some(PathBuf::from("/custom/xdg/rshell"))
        );
        assert_eq!(
            rshell_config_dir(Some(Path::new("relative/xdg")), Some(Path::new("/home/u"))),
            Some(PathBuf::from("/home/u/.config/rshell"))
        );
        assert_eq!(
            rshell_config_dir(None, Some(Path::new("/home/u"))),
            Some(PathBuf::from("/home/u/.config/rshell"))
        );
        assert_eq!(rshell_config_dir(None, None), None);
    }

    #[test]
    fn test_accent_watch_parse_hex_rgb() -> Result<()> {
        assert_eq!(parse_hex_rgb("#00ff0a")?, 0x00ff0a);
        assert_eq!(parse_hex_rgb("#ABCDEF")?, 0xabcdef);
        assert!(parse_hex_rgb("00ff0a").is_err());
        assert!(parse_hex_rgb("#12345").is_err());
        assert!(parse_hex_rgb("#1234567").is_err());
        assert!(parse_hex_rgb("#zzzzzz").is_err());
        assert!(parse_hex_rgb("").is_err());
        Ok(())
    }

    #[test]
    fn test_accent_watch_parse_shell_json_accent() -> Result<()> {
        let wallpaper_on = r##"{"appearance":{"wallpaper_accent":true,"accent":"#112233"}}"##;
        assert_eq!(
            parse_shell_json_accent(wallpaper_on, Some(0x445566))?,
            Some(0x445566)
        );
        assert_eq!(parse_shell_json_accent(wallpaper_on, None)?, Some(0x112233));

        let explicit = r##"{"appearance":{"wallpaper_accent":false,"accent":"#aabbcc"}}"##;
        assert_eq!(
            parse_shell_json_accent(explicit, Some(0x445566))?,
            Some(0xaabbcc)
        );

        assert_eq!(parse_shell_json_accent(r#"{}"#, None)?, None);
        assert_eq!(
            parse_shell_json_accent(r#"{"appearance":{"accent":null}}"#, None)?,
            None
        );

        assert!(parse_shell_json_accent("{bad json", None).is_err());
        assert!(parse_shell_json_accent(r#"{"appearance":{"accent":123}}"#, None).is_err());
        assert!(parse_shell_json_accent(r##"{"appearance":{"accent":"#xyz"}}"##, None).is_err());
        Ok(())
    }

    #[test]
    fn test_accent_watch_parse_tokens_toml_accent() -> Result<()> {
        let doc = r##"
# leading comment
[theme]
accent = "#000000"

[colors] # section comment
bg = "#101010"
accent = "#12ab34" # inline comment

[other]
accent = "#ffffff"
"##;
        assert_eq!(parse_tokens_toml_accent(doc)?, Some(0x12ab34));

        let single_quoted = "[colors]\naccent = '#fedcba'\n";
        assert_eq!(parse_tokens_toml_accent(single_quoted)?, Some(0xfedcba));

        let inline = "colors = { accent = \"#112233\" }\n";
        assert_eq!(parse_tokens_toml_accent(inline)?, Some(0x112233));

        let missing = "[colors]\nbg = \"#101010\"\n";
        assert_eq!(parse_tokens_toml_accent(missing)?, None);

        assert!(parse_tokens_toml_accent("[colors]\naccent = \"#bad\"\n").is_err());
        assert!(parse_tokens_toml_accent("[colors]\naccent = #112233\n").is_err());
        Ok(())
    }

    #[test]
    fn test_accent_watch_resolve_accent_priority_and_errors() -> Result<()> {
        let temp = TempDir::new("resolve")?;
        let default = 0x336699;

        // Neither file exists -> default.
        assert_eq!(resolve_accent(temp.path(), None, default)?, default);

        // tokens.toml used when shell.json is absent.
        fs::write(
            temp.path().join(TOKENS_TOML_FILE),
            "[colors]\naccent = \"#112233\"\n",
        )?;
        assert_eq!(resolve_accent(temp.path(), None, default)?, 0x112233);

        // shell.json takes priority over tokens.toml.
        fs::write(
            temp.path().join(SHELL_JSON_FILE),
            r##"{"appearance":{"accent":"#445566"}}"##,
        )?;
        assert_eq!(resolve_accent(temp.path(), None, default)?, 0x445566);

        // Corrupt shell.json returns Err instead of silently falling through.
        fs::write(temp.path().join(SHELL_JSON_FILE), r#"{"appearance":"#)?;
        assert!(resolve_accent(temp.path(), None, default).is_err());
        Ok(())
    }

    #[test]
    fn test_accent_watch_watcher_lifecycle() -> Result<()> {
        let temp = TempDir::new("lifecycle")?;
        let default = 0x102030;
        let shell_path = temp.path().join(SHELL_JSON_FILE);
        let staging_path = temp.path().join("shell.json.tmp");

        fs::write(&shell_path, r##"{"appearance":{"accent":"#111111"}}"##)?;
        let watcher = AccentWatcher::spawn_dir(
            temp.path().to_path_buf(),
            default,
            Duration::from_millis(15),
        )?;

        // Initial emit.
        assert_eq!(
            wait_for_value(&watcher, 0x111111, Duration::from_millis(300)),
            Some(0x111111)
        );

        // Atomic rename update.
        fs::write(&staging_path, r##"{"appearance":{"accent":"#222222"}}"##)?;
        fs::rename(&staging_path, &shell_path)?;
        assert_eq!(
            wait_for_value(&watcher, 0x222222, Duration::from_millis(300)),
            Some(0x222222)
        );

        // Partial/corrupt write preserves last valid color (no emit).
        fs::write(&shell_path, r##"{"appearance":{"accent":"#"##)?;
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(watcher.try_recv(), None);

        // Removal resets to default.
        fs::remove_file(&shell_path)?;
        assert_eq!(
            wait_for_value(&watcher, default, Duration::from_millis(300)),
            Some(default)
        );

        // Directory deletion and recreation with a new accent.
        fs::remove_dir_all(temp.path())?;
        std::thread::sleep(Duration::from_millis(40));
        fs::create_dir_all(temp.path())?;
        fs::write(&shell_path, r##"{"appearance":{"accent":"#333333"}}"##)?;
        assert_eq!(
            wait_for_value(&watcher, 0x333333, Duration::from_millis(400)),
            Some(0x333333)
        );

        Ok(())
    }
}
