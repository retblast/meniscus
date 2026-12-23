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

/// Initial delay before the first provider connection attempt.
pub const INITIAL_RETRY: Duration = Duration::from_millis(250);

/// Longest delay between provider connection attempts.
pub const MAX_RETRY: Duration = Duration::from_secs(30);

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
        if let Err(error) = listen(&tx, &mut state, &mut delay).await {
            state.mark_disconnected();
            debug!("Meniscus appearance bus unavailable: {error}");
        }
        Timer::after(delay).await;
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

    if let Ok(reply) = bus
        .call_method(
            Some(APPEARANCE_INTERFACE),
            APPEARANCE_PATH,
            Some(APPEARANCE_INTERFACE),
            "GetSnapshot",
            &(),
        )
        .await
        && let Ok(raw) = reply.body().deserialize::<String>()
    {
        ingest(raw.as_str(), state, tx);
    }

    *delay = INITIAL_RETRY;
    while let Some(message) = stream.next().await {
        let Ok(message) = message else {
            break;
        };
        if let Ok(raw) = message.body().deserialize::<String>() {
            ingest(raw.as_str(), state, tx);
        }
    }
    Ok(())
}

/// Parse, validate and publish one snapshot payload.
///
/// Invalid JSON is logged and ignored. Stale or unsupported snapshots are
/// rejected by [`AppearanceState::apply`].
pub fn ingest(raw: &str, state: &mut AppearanceState, tx: &Sender<AppearanceSnapshot>) {
    let snapshot = match serde_json::from_str::<AppearanceSnapshot>(raw) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            warn!("Ignored invalid {APPEARANCE_INTERFACE} snapshot: {error}");
            return;
        }
    };
    if state.apply(snapshot) && tx.force_send(snapshot).is_err() {
        debug!("Appearance subscriber dropped");
    }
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
    fn test_client_appearance_retry_bounds_are_ordered() {
        assert!(INITIAL_RETRY > Duration::ZERO);
        assert!(INITIAL_RETRY < MAX_RETRY);
    }
}
