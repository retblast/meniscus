//! Session client for `org.meniscus.Appearance1`.
//!
//! The client owns the D-Bus connection, retry and backoff, the
//! signal-then-snapshot order and generation filtering. It returns accepted
//! [`AppearanceSnapshot`] values to the application. It has no GPUI or
//! rendering dependency and keeps the system bus off the UI thread.
//!
//! A session bus is optional. While no provider is available the client
//! retries with exponential backoff and never blocks application startup.
//! The application uses its standalone defaults until a snapshot arrives.

use std::time::Duration;

use async_channel::{Receiver, Sender};
use async_io::Timer;
use futures_lite::StreamExt;
use log::{debug, warn};
use meniscus_core::appearance::{
    APPEARANCE_INTERFACE, APPEARANCE_PATH, AppearanceSnapshot, AppearanceState,
};
use zbus::{Connection, MatchRule, MessageStream};

pub mod accent_watch;
pub mod blur_monitor;
pub mod materials;
pub use materials::{
    FlushOutcome, MaterialIntent, MaterialIntentState, MaterialsBridge, MaterialsError,
    MaterialsHandle,
};

/// Initial delay before the first provider connection attempt.
pub const INITIAL_RETRY: Duration = Duration::from_millis(250);

/// Longest delay between provider connection attempts.
pub const MAX_RETRY: Duration = Duration::from_secs(30);

/// Wayland blur/material capability reported by a compositor.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum BlurEffects {
    #[default]
    None,
    Desktop,
    Materials,
}

/// Select the highest-priority blur/material capability from a list of
/// advertised Wayland interfaces.
pub fn select_blur_effects(interfaces: &[&str]) -> BlurEffects {
    if interfaces.contains(&"meniscus_material_manager_v1") {
        BlurEffects::Materials
    } else if interfaces.iter().any(|iface| {
        *iface == "ext_background_effect_manager_v1" || *iface == "org_kde_kwin_blur_manager"
    }) {
        BlurEffects::Desktop
    } else {
        BlurEffects::None
    }
}

/// Detect compositor blur/material capability from Wayland globals.
///
/// Connects to the compositor named by `WAYLAND_DISPLAY`, lists its
/// registry globals once, and maps them through [`select_blur_effects`].
/// Returns [`BlurEffects::None`] when no compositor is reachable or the
/// roundtrip fails, so callers fall back to the opaque path. Call this
/// only on a background thread: it blocks on the socket roundtrip.
pub fn detect_blur_effects() -> BlurEffects {
    let Ok(connection) = wayland_client::Connection::connect_to_env() else {
        return BlurEffects::None;
    };
    let mut state = BlurRegistry::default();
    let mut event_queue = connection.new_event_queue::<BlurRegistry>();
    let qhandle = event_queue.handle();
    let _registry = connection.display().get_registry(&qhandle, ());
    if let Err(error) = event_queue.roundtrip(&mut state) {
        debug!("Wayland registry roundtrip failed: {error}");
        return BlurEffects::None;
    }
    select_blur_effects(
        &state
            .interfaces
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )
}

/// Collects Wayland global interface names from a registry roundtrip.
#[derive(Default)]
struct BlurRegistry {
    interfaces: Vec<String>,
}

impl wayland_client::Dispatch<wayland_client::protocol::wl_registry::WlRegistry, ()>
    for BlurRegistry
{
    fn event(
        state: &mut Self,
        _registry: &wayland_client::protocol::wl_registry::WlRegistry,
        event: wayland_client::protocol::wl_registry::Event,
        _data: &(),
        _connection: &wayland_client::Connection,
        _qhandle: &wayland_client::QueueHandle<Self>,
    ) {
        if let wayland_client::protocol::wl_registry::Event::Global { interface, .. } = event {
            state.interfaces.push(interface);
        }
    }
}

/// Handle for the background `org.meniscus.Appearance1` subscriber.
///
/// Snapshots replace the complete appearance state. The channel keeps only
/// the latest pending snapshot while the application is busy.
pub struct AppearanceClient {
    rx: Receiver<AppearanceSnapshot>,
}

impl AppearanceClient {
    /// Start the background subscriber thread.
    pub fn spawn() -> std::io::Result<Self> {
        let (tx, rx) = async_channel::bounded(1);
        std::thread::Builder::new()
            .name("meniscus-appearance".into())
            .spawn(move || futures_lite::future::block_on(run(tx)))?;
        Ok(Self { rx })
    }

    /// Wait for the next accepted snapshot. Returns `None` when the client
    /// has shut down.
    pub async fn next(&self) -> Option<AppearanceSnapshot> {
        self.rx.recv().await.ok()
    }

    /// Take the latest accepted snapshot if one is waiting.
    pub fn try_next(&self) -> Option<AppearanceSnapshot> {
        self.rx.try_recv().ok()
    }

    /// Wait for the next accepted snapshot on the calling thread.
    pub fn recv_blocking(&self) -> Option<AppearanceSnapshot> {
        self.rx.recv_blocking().ok()
    }

    /// Whether the background subscriber is still running.
    pub fn is_running(&self) -> bool {
        !self.rx.is_closed()
    }
}

/// Run the retry loop until the receiver is dropped.
async fn run(tx: Sender<AppearanceSnapshot>) {
    let mut delay = INITIAL_RETRY;
    let mut state = AppearanceState::default();
    while !tx.is_closed() {
        let outcome = futures_lite::future::or(
            async { Some(listen(&tx, &mut state, &mut delay).await) },
            async {
                tx.closed().await;
                None
            },
        )
        .await;
        let Some(result) = outcome else {
            break;
        };
        state.mark_disconnected();
        if let Err(error) = result {
            debug!("Meniscus appearance bus unavailable: {error}");
        }
        if tx.is_closed() {
            break;
        }
        futures_lite::future::or(
            async {
                Timer::after(delay).await;
            },
            tx.closed(),
        )
        .await;
        delay = (delay * 2).min(MAX_RETRY);
    }
}

/// Subscribe to `Changed`, fetch the current snapshot, then process signals.
///
/// Subscribing before `GetSnapshot` closes the update gap: a change between
/// the two requests reaches the stream. Generation filtering in
/// [`AppearanceState::apply`] rejects stale or duplicate snapshots.
async fn listen(
    tx: &Sender<AppearanceSnapshot>,
    state: &mut AppearanceState,
    delay: &mut Duration,
) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(APPEARANCE_INTERFACE)?
        .path(APPEARANCE_PATH)?
        .member("Changed")?
        .build();
    let mut stream = MessageStream::for_match_rule(rule, &bus, None).await?;

    match bus
        .call_method(
            Some(APPEARANCE_INTERFACE),
            APPEARANCE_PATH,
            Some(APPEARANCE_INTERFACE),
            "GetSnapshot",
            &(),
        )
        .await
    {
        Ok(reply) => match reply.body().deserialize::<String>() {
            Ok(raw) => {
                *delay = INITIAL_RETRY;
                if !ingest_inner(raw.as_str(), state, tx) {
                    return Ok(());
                }
            }
            Err(error) => {
                warn!("Failed to deserialize {APPEARANCE_INTERFACE} GetSnapshot reply: {error}");
            }
        },
        Err(error) => {
            debug!("{APPEARANCE_INTERFACE} GetSnapshot call failed: {error}");
        }
    }

    while let Some(message) = stream.next().await {
        let Ok(message) = message else {
            break;
        };
        match message.body().deserialize::<String>() {
            Ok(raw) => {
                *delay = INITIAL_RETRY;
                if !ingest_inner(raw.as_str(), state, tx) {
                    break;
                }
            }
            Err(error) => {
                warn!("Failed to deserialize {APPEARANCE_INTERFACE} Changed signal: {error}");
            }
        }
    }
    Ok(())
}

/// Parse, validate and publish one snapshot payload.
///
/// Invalid JSON is logged and ignored. Stale or unsupported snapshots are
/// rejected by [`AppearanceState::apply`].
pub fn ingest(raw: &str, state: &mut AppearanceState, tx: &Sender<AppearanceSnapshot>) {
    let _ = ingest_inner(raw, state, tx);
}

/// Returns `false` when the subscriber receiver has been dropped.
fn ingest_inner(raw: &str, state: &mut AppearanceState, tx: &Sender<AppearanceSnapshot>) -> bool {
    if tx.is_closed() {
        debug!("Appearance subscriber dropped");
        return false;
    }
    let snapshot = match serde_json::from_str::<AppearanceSnapshot>(raw) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            warn!("Ignored invalid {APPEARANCE_INTERFACE} snapshot: {error}");
            return true;
        }
    };
    if state.apply(snapshot) && tx.force_send(snapshot).is_err() {
        debug!("Appearance subscriber dropped");
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    fn channel() -> (Sender<AppearanceSnapshot>, Receiver<AppearanceSnapshot>) {
        async_channel::bounded(1)
    }

    #[test]
    fn test_client_appearance_ingest_tracks_generation() -> Result<()> {
        // -- Setup & Fixtures
        let (tx, rx) = channel();
        let mut state = AppearanceState::default();
        let first = r#"{"version":1,"generation":1,"reducedMotion":true,"highContrast":false,"reducedTransparency":false,"powerSaver":false}"#;
        let stale = r#"{"version":1,"generation":1,"reducedMotion":false,"highContrast":true,"reducedTransparency":false,"powerSaver":false}"#;
        let next = r#"{"version":1,"generation":2,"reducedMotion":false,"highContrast":true,"reducedTransparency":false,"powerSaver":true}"#;

        // -- Exec & Check
        ingest(first, &mut state, &tx);
        let received = rx.try_recv()?;
        assert_eq!(received.generation, 1);
        assert!(received.reduced_motion);

        ingest(stale, &mut state, &tx);
        assert!(rx.try_recv().is_err());

        ingest(next, &mut state, &tx);
        let received = rx.try_recv()?;
        assert_eq!(received.generation, 2);
        assert!(received.high_contrast);
        assert!(received.power_saver);
        Ok(())
    }

    #[test]
    fn test_client_appearance_ingest_ignores_invalid_payload() -> Result<()> {
        // -- Setup & Fixtures
        let (tx, rx) = channel();
        let mut state = AppearanceState::default();

        // -- Exec & Check
        ingest("not json", &mut state, &tx);
        assert!(!state.is_connected());
        assert!(rx.try_recv().is_err());
        Ok(())
    }

    #[test]
    fn test_client_appearance_ingest_handles_dropped_receiver() {
        // -- Setup & Fixtures
        let (tx, rx) = channel();
        drop(rx);
        let mut state = AppearanceState::default();
        let payload = r#"{"version":1,"generation":1,"reducedMotion":true,"highContrast":false,"reducedTransparency":false,"powerSaver":false}"#;

        // -- Exec & Check
        assert!(!ingest_inner(payload, &mut state, &tx));
        assert!(!state.is_connected());
        ingest(payload, &mut state, &tx);
        assert!(!state.is_connected());
    }

    #[test]
    fn test_client_appearance_retry_bounds_are_ordered() {
        assert!(INITIAL_RETRY > Duration::ZERO);
        assert!(INITIAL_RETRY < MAX_RETRY);
    }

    #[test]
    fn test_select_blur_effects_materials_priority() {
        assert_eq!(
            select_blur_effects(&[
                "ext_background_effect_manager_v1",
                "meniscus_material_manager_v1"
            ]),
            BlurEffects::Materials
        );
        assert_eq!(
            select_blur_effects(&["org_kde_kwin_blur_manager", "meniscus_material_manager_v1"]),
            BlurEffects::Materials
        );
    }

    #[test]
    fn test_select_blur_effects_desktop() {
        assert_eq!(
            select_blur_effects(&["ext_background_effect_manager_v1"]),
            BlurEffects::Desktop
        );
        assert_eq!(
            select_blur_effects(&["org_kde_kwin_blur_manager"]),
            BlurEffects::Desktop
        );
        assert_eq!(
            select_blur_effects(&[
                "ext_background_effect_manager_v1",
                "org_kde_kwin_blur_manager"
            ]),
            BlurEffects::Desktop
        );
    }

    #[test]
    fn test_select_blur_effects_none() {
        assert_eq!(select_blur_effects(&[]), BlurEffects::None);
        assert_eq!(select_blur_effects(&["wl_compositor"]), BlurEffects::None);
    }
}
