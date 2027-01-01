//! Runtime diagnostics through the [`log`] facade.
//!
//! Meniscus installs a conservative stderr logger out of the box so consumers
//! receive framework and application diagnostics without any wiring. [`AppHost::new_with`]
//! calls [`init_logging`] for `MeniscusApp` consumers; apps that build on
//! `gpui_platform::application()` directly should call [`init_logging`] once at
//! the top of `main`.
//!
//! The call is idempotent and non-intrusive: it installs a logger only when
//! none is set yet and never overrides an application-provided logger.

use env_logger::{Builder, Env};
use log::LevelFilter;

/// Coarse default filter applied when `RUST_LOG` is unset.
///
/// Every crate reports warnings and errors; the Meniscus crates additionally
/// report info-level lifecycle events. `RUST_LOG` replaces this whole filter.
const BASE_FILTER: &str = "warn,meniscus_core=info,meniscus_ui=info,meniscus_client=info";

/// Noisy framework targets held back by default.
///
/// These crates log chatty info-level handshakes and spans. They stay quiet
/// under [`init_logging`]'s default filter; setting `RUST_LOG` replaces the
/// default filter and can ask for more.
const QUIET_TARGETS: &[(&str, LevelFilter)] = &[
    ("zbus", LevelFilter::Error),
    ("tracing", LevelFilter::Error),
    ("wayland_backend", LevelFilter::Warn),
];

/// Assemble the default filter: the base filter plus per-target quieting.
fn default_filter() -> String {
    let mut filter = String::from(BASE_FILTER);
    for (target, level) in QUIET_TARGETS {
        filter.push(',');
        filter.push_str(target);
        filter.push('=');
        // `LevelFilter::as_str` is uppercase; RUST_LOG convention is lowercase.
        filter.push_str(&level.as_str().to_ascii_lowercase());
    }
    filter
}

/// Install the Meniscus stderr logger unless one is already set.
///
/// Idempotent: returns `true` when this call installed the logger and `false`
/// when a logger was already installed (by the application or an earlier
/// call), in which case nothing changes. Honors `RUST_LOG`; see
/// [`BASE_FILTER`] and [`QUIET_TARGETS`] for the default.
///
/// Call this once at startup, before anything logs.
pub fn init_logging() -> bool {
    // The global max level gates records before they reach the logger, so it
    // must not be narrower than the effective filter. An explicit `RUST_LOG`
    // defines its own filter, so leave the gate open and let the filter
    // decide; otherwise the default filter's coarsest level is `info`.
    let rust_log_active = std::env::var_os("RUST_LOG").is_some_and(|value| !value.is_empty());
    let max_level = if rust_log_active {
        LevelFilter::Trace
    } else {
        LevelFilter::Info
    };

    let mut builder = Builder::from_env(Env::default().default_filter_or(default_filter()));
    if log::set_boxed_logger(Box::new(builder.build())).is_err() {
        // A logger is already installed (application-provided or an earlier
        // call); keep it untouched.
        return false;
    }
    log::set_max_level(max_level);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logging_default_filter_quiets_noisy_targets() {
        let filter = default_filter();
        assert!(filter.starts_with("warn,"));
        assert!(filter.contains("meniscus_ui=info"));
        assert!(filter.contains("zbus=error"));
        assert!(filter.contains("tracing=error"));
        assert!(filter.contains("wayland_backend=warn"));
    }

    #[test]
    fn test_logging_init_logging_is_idempotent() {
        // The global logger is one-shot per process. After any
        // `init_logging` call a logger is installed (either by this call or an
        // earlier one), so a following call must report `false` and must never
        // panic or override the installed logger.
        let _ = init_logging();
        assert!(
            !init_logging(),
            "a second call must not re-install the logger"
        );
    }
}
