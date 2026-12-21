//! Host-independent shared application patterns (M5).
//!
//! Provides pure-Rust helpers for command dispatch, tab neighbor selection, and
//! user-facing recovery metadata without coupling to a UI toolkit.

/// Command entry metadata for palettes, menus, and shortcut dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandItem {
    pub id: &'static str,
    pub label: &'static str,
    pub enabled: bool,
}

impl CommandItem {
    /// Returns `true` only when the command is allowed to run.
    ///
    /// Both pointer activation and keyboard shortcuts must go through this check.
    pub fn can_execute(&self) -> bool {
        self.enabled
    }
}

/// Choose the predictable neighbor index to select after closing tab `closed`
/// in a strip of `len` tabs. Returns `None` if no tabs remain.
pub fn neighbor_after_close(len: usize, closed: usize) -> Option<usize> {
    if len <= 1 || closed >= len {
        return None;
    }
    if closed + 1 < len {
        Some(closed)
    } else {
        Some(closed - 1)
    }
}

/// Guard against stale async search results overwriting a newer query.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryGate {
    latest: u64,
}

impl QueryGate {
    /// Issue a new query generation identifier.
    pub fn issue(&mut self) -> u64 {
        self.latest = self.latest.wrapping_add(1);
        self.latest
    }

    /// Returns `true` only when `generation` matches the most recent query.
    pub fn is_current(&self, generation: u64) -> bool {
        generation == self.latest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_item_can_execute() {
        let enabled = CommandItem {
            id: "save",
            label: "Save",
            enabled: true,
        };
        let disabled = CommandItem {
            id: "delete",
            label: "Delete",
            enabled: false,
        };
        assert!(enabled.can_execute());
        assert!(!disabled.can_execute());
    }

    #[test]
    fn test_neighbor_after_close() {
        assert_eq!(neighbor_after_close(0, 0), None);
        assert_eq!(neighbor_after_close(1, 0), None);
        assert_eq!(neighbor_after_close(3, 0), Some(0));
        assert_eq!(neighbor_after_close(3, 1), Some(1));
        assert_eq!(neighbor_after_close(3, 2), Some(1));
        assert_eq!(neighbor_after_close(3, 3), None);
    }

    #[test]
    fn test_query_gate_rejects_stale_generation() {
        let mut gate = QueryGate::default();
        let g1 = gate.issue();
        let g2 = gate.issue();
        assert!(!gate.is_current(g1));
        assert!(gate.is_current(g2));
    }
}
