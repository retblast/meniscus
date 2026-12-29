//! Materials intent bridge.
//!
//! This module is the `meniscus-client` seam for the
//! `meniscus_material_manager_v1` Wayland protocol (v5/v6). It owns the
//! protocol-agnostic intent types and the flush logic. A concrete Wayland
//! backend implements [`MaterialsHandle`] and sends the requests; no
//! Wayland bindings are generated or linked here, so the client still
//! builds headless and on compositors that lack the protocol.
//!
//! When no handle is connected, [`MaterialsBridge::flush`] drains and
//! drops queued intents and reports them as dropped. Callers must treat
//! that as a graceful no-op, not an error.

use std::sync::Arc;

/// Intent state values, matching `IntentState` in `meniscus-ui`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum MaterialIntentState {
    /// Region is at rest.
    Idle = 0,
    /// Pointer is hovering the region.
    Hover = 1,
    /// Pointer left the region.
    HoverLeave = 2,
    /// Region is pressed.
    Press = 3,
    /// Region was released.
    Release = 4,
    /// Region was activated.
    Activate = 5,
}

/// One compositor intent update for a managed region.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialIntent {
    /// Stable managed region identifier.
    pub region_id: u32,
    /// New intent state.
    pub state: MaterialIntentState,
    /// Client-side timestamp in milliseconds since the Unix epoch.
    pub timestamp_ms: u32,
    /// Anchor x in region-local coordinates.
    pub anchor_x: f32,
    /// Anchor y in region-local coordinates.
    pub anchor_y: f32,
}

/// Error returned by a live [`MaterialsHandle`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaterialsError {
    /// The compositor disconnected or rejected the request.
    Disconnected,
    /// The request failed for another reason.
    Failed(String),
}

impl std::fmt::Display for MaterialsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disconnected => write!(f, "materials compositor disconnected"),
            Self::Failed(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for MaterialsError {}

/// Live compositor materials handle.
///
/// Implemented by a Wayland backend once `meniscus_material_manager_v1`
/// bindings exist. Implementations must not panic on disconnect; return
/// [`MaterialsError::Disconnected`] instead.
pub trait MaterialsHandle: Send + Sync {
    /// Send one intent update to the compositor.
    fn set_intent(&self, intent: &MaterialIntent) -> Result<(), MaterialsError>;
}

/// Outcome of flushing a batch of intents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlushOutcome {
    /// Intents accepted by a live handle.
    pub sent: usize,
    /// Intents dropped because no handle is connected.
    pub dropped: usize,
    /// Intents rejected by a live handle.
    pub failed: usize,
}

impl FlushOutcome {
    /// Whether every intent was accepted.
    pub fn is_complete(&self) -> bool {
        self.failed == 0 && self.dropped == 0
    }
}

/// Connection state for the materials intent bridge.
#[derive(Default)]
pub enum MaterialsBridge {
    /// No live compositor handle. Flushes drop intents gracefully.
    #[default]
    Disconnected,
    /// Live handle connected. Flushes send through it.
    Connected(Arc<dyn MaterialsHandle>),
}

impl MaterialsBridge {
    /// Connect a live handle, replacing any previous handle.
    pub fn connect(handle: Arc<dyn MaterialsHandle>) -> Self {
        Self::Connected(handle)
    }

    /// Disconnect the live handle, if any.
    pub fn disconnect(&mut self) {
        *self = Self::Disconnected;
    }

    /// Whether a live handle is connected.
    pub fn is_connected(&self) -> bool {
        matches!(self, Self::Connected(_))
    }

    /// Flush intents in order.
    ///
    /// Disconnected: every intent is counted as dropped and none is sent.
    /// Connected: each intent is sent; a failure stops the batch and
    /// counts the remaining intents (including the failed one) as failed,
    /// so stale intents are not sent after the handle has died.
    pub fn flush(&self, intents: &[MaterialIntent]) -> FlushOutcome {
        let Self::Connected(handle) = self else {
            return FlushOutcome {
                sent: 0,
                dropped: intents.len(),
                failed: 0,
            };
        };
        let mut outcome = FlushOutcome::default();
        for (index, intent) in intents.iter().enumerate() {
            match handle.set_intent(intent) {
                Ok(()) => outcome.sent += 1,
                Err(_) => {
                    outcome.failed = intents.len() - index;
                    return outcome;
                }
            }
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct RecordingHandle {
        received: Mutex<Vec<MaterialIntent>>,
        fail_after: Option<usize>,
    }

    impl RecordingHandle {
        fn new(fail_after: Option<usize>) -> Self {
            Self {
                received: Mutex::new(Vec::new()),
                fail_after,
            }
        }
    }

    impl MaterialsHandle for RecordingHandle {
        fn set_intent(&self, intent: &MaterialIntent) -> Result<(), MaterialsError> {
            let mut received = self
                .received
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(limit) = self.fail_after
                && received.len() >= limit
            {
                return Err(MaterialsError::Disconnected);
            }
            received.push(intent.clone());
            Ok(())
        }
    }

    fn intent(region_id: u32, state: MaterialIntentState) -> MaterialIntent {
        MaterialIntent {
            region_id,
            state,
            timestamp_ms: 42,
            anchor_x: 1.0,
            anchor_y: 2.0,
        }
    }

    #[test]
    fn test_materials_bridge_disconnected_flush_drops_gracefully() {
        let bridge = MaterialsBridge::default();
        assert!(!bridge.is_connected());
        let outcome = bridge.flush(&[intent(1, MaterialIntentState::Hover)]);
        assert_eq!(
            outcome,
            FlushOutcome {
                sent: 0,
                dropped: 1,
                failed: 0
            }
        );
    }

    #[test]
    fn test_materials_bridge_connected_flush_sends_all_in_order() {
        let handle = Arc::new(RecordingHandle::new(None));
        let bridge = MaterialsBridge::connect(handle.clone());
        let batch = vec![
            intent(1, MaterialIntentState::Hover),
            intent(1, MaterialIntentState::Press),
        ];
        let outcome = bridge.flush(&batch);
        assert!(outcome.is_complete());
        assert_eq!(outcome.sent, 2);
        let received = handle
            .received
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        assert_eq!(received, batch);
    }

    #[test]
    fn test_materials_bridge_flush_stops_after_handle_failure() {
        let handle = Arc::new(RecordingHandle::new(Some(1)));
        let mut bridge = MaterialsBridge::connect(handle.clone());
        let outcome = bridge.flush(&[
            intent(1, MaterialIntentState::Hover),
            intent(1, MaterialIntentState::Press),
            intent(1, MaterialIntentState::Release),
        ]);
        assert_eq!(
            outcome,
            FlushOutcome {
                sent: 1,
                dropped: 0,
                failed: 2
            }
        );
        bridge.disconnect();
        assert!(!bridge.is_connected());
    }

    #[test]
    fn test_materials_bridge_disconnect_then_flush_drops() {
        let handle = Arc::new(RecordingHandle::new(None));
        let mut bridge = MaterialsBridge::connect(handle);
        bridge.disconnect();
        assert_eq!(
            bridge
                .flush(&[intent(2, MaterialIntentState::Idle)])
                .dropped,
            1
        );
    }

    #[test]
    fn test_materials_error_display() {
        assert_eq!(
            MaterialsError::Disconnected.to_string(),
            "materials compositor disconnected"
        );
        assert_eq!(MaterialsError::Failed("nope".into()).to_string(), "nope");
    }
}
