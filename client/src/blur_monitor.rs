//! Continuous Wayland blur-capability monitor.
//!
//! Spawns a dedicated background thread that connects to `WAYLAND_DISPLAY`
//! (never when `WAYLAND_SOCKET` is set, because that socket belongs to the
//! host GPUI client), watches the Wayland registry and, when the compositor
//! exposes `ext_background_effect_manager_v1`, subscribes to its
//! `capabilities` events. Emits [`BlurEffects::None`] when the tracked global
//! is removed or the monitor exits.

use std::io;

use async_channel::{Receiver, Sender};
use log::debug;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::{
    self, Capability, ExtBackgroundEffectManagerV1,
};

use crate::BlurEffects;

const MENISCUS_MATERIAL_MANAGER: &str = "meniscus_material_manager_v1";
const EXT_BACKGROUND_EFFECT_MANAGER: &str = "ext_background_effect_manager_v1";
const KDE_BLUR_MANAGER: &str = "org_kde_kwin_blur_manager";

/// Return whether the background blur monitor should open its own Wayland connection.
///
/// Never open a second connection when `WAYLAND_SOCKET` is set, because that
/// file descriptor belongs to the host GPUI client.
pub fn should_spawn_blur_monitor(wayland_socket_set: bool, wayland_display_set: bool) -> bool {
    !wayland_socket_set && wayland_display_set
}

/// Map the `ext_background_effect_manager_v1` blur capability flag to [`BlurEffects`].
pub fn capability_flags_to_effects(has_blur: bool) -> BlurEffects {
    if has_blur {
        BlurEffects::Desktop
    } else {
        BlurEffects::None
    }
}

/// Select the highest-priority blur/material global from `(name, interface)` pairs.
///
/// Priority order:
/// 1. `meniscus_material_manager_v1`
/// 2. `ext_background_effect_manager_v1`
/// 3. `org_kde_kwin_blur_manager`
pub fn pick_blur_global<'a>(globals: &[(u32, &'a str)]) -> Option<(u32, &'a str)> {
    let mut best: Option<(u8, u32, &'a str)> = None;
    for &(name, interface) in globals {
        let rank = match interface {
            MENISCUS_MATERIAL_MANAGER => 3,
            EXT_BACKGROUND_EFFECT_MANAGER => 2,
            KDE_BLUR_MANAGER => 1,
            _ => continue,
        };
        if best.is_none_or(|(best_rank, _, _)| rank > best_rank) {
            best = Some((rank, name, interface));
        }
    }
    best.map(|(_, name, interface)| (name, interface))
}

/// Handle for the background Wayland blur-capability monitor.
///
/// The channel keeps only the latest pending [`BlurEffects`] update while the
/// application is busy.
pub struct BlurMonitor {
    rx: Receiver<BlurEffects>,
}

impl BlurMonitor {
    /// Start the background monitor thread.
    pub fn spawn() -> io::Result<Self> {
        let (tx, rx) = async_channel::bounded(1);
        std::thread::Builder::new()
            .name("meniscus-blur-monitor".into())
            .spawn(move || monitor_blur_effects(tx))?;
        Ok(Self { rx })
    }

    /// Receiver yielding updated [`BlurEffects`] values.
    pub fn receiver(&self) -> &Receiver<BlurEffects> {
        &self.rx
    }

    /// Return the latest pending [`BlurEffects`] update, if any.
    pub fn try_recv(&self) -> Option<BlurEffects> {
        self.rx.try_recv().ok()
    }
}

/// Monitor Wayland blur/material capabilities until the global is removed,
/// the receiver closes, or the Wayland connection fails.
///
/// Always emits [`BlurEffects::None`] before returning.
pub fn monitor_blur_effects(tx: Sender<BlurEffects>) {
    let wayland_socket_set = std::env::var_os("WAYLAND_SOCKET").is_some();
    let wayland_display_set = std::env::var_os("WAYLAND_DISPLAY").is_some();
    if !should_spawn_blur_monitor(wayland_socket_set, wayland_display_set) {
        send_latest_force(&tx, BlurEffects::None);
        return;
    }

    let Ok(connection) = Connection::connect_to_env() else {
        send_latest_force(&tx, BlurEffects::None);
        return;
    };

    let mut state = MonitorState::new(tx);
    let mut queue = connection.new_event_queue::<MonitorState>();
    let qhandle = queue.handle();
    let registry = connection.display().get_registry(&qhandle, ());
    state.registry = Some(registry);

    if let Err(error) = queue.roundtrip(&mut state) {
        debug!("Wayland blur monitor roundtrip failed: {error}");
        send_latest_force(&state.tx, BlurEffects::None);
        return;
    }

    state.bind_selected(&qhandle);

    while !state.removed && !state.tx.is_closed() && queue.blocking_dispatch(&mut state).is_ok() {}

    send_latest_force(&state.tx, BlurEffects::None);
}

fn send_latest(tx: &Sender<BlurEffects>, effects: BlurEffects) {
    let _ = tx.try_send(effects);
}

fn send_latest_force(tx: &Sender<BlurEffects>, effects: BlurEffects) {
    let _ = tx.force_send(effects);
}

struct MonitorState {
    tx: Sender<BlurEffects>,
    registry: Option<WlRegistry>,
    globals: Vec<(u32, String)>,
    tracked_name: Option<u32>,
    tracked_interface: Option<String>,
    _manager: Option<ExtBackgroundEffectManagerV1>,
    removed: bool,
}

impl MonitorState {
    fn new(tx: Sender<BlurEffects>) -> Self {
        Self {
            tx,
            registry: None,
            globals: Vec::new(),
            tracked_name: None,
            tracked_interface: None,
            _manager: None,
            removed: false,
        }
    }

    fn bind_selected(&mut self, qhandle: &QueueHandle<Self>) {
        let borrowed: Vec<(u32, &str)> = self
            .globals
            .iter()
            .map(|(name, iface)| (*name, iface.as_str()))
            .collect();
        let Some((name, interface)) = pick_blur_global(&borrowed) else {
            self.removed = true;
            return;
        };

        self.tracked_name = Some(name);
        self.tracked_interface = Some(interface.to_owned());

        match interface {
            MENISCUS_MATERIAL_MANAGER => send_latest(&self.tx, BlurEffects::Materials),
            KDE_BLUR_MANAGER => send_latest(&self.tx, BlurEffects::Desktop),
            EXT_BACKGROUND_EFFECT_MANAGER => {
                if let Some(registry) = self.registry.as_ref() {
                    let manager = registry.bind::<ExtBackgroundEffectManagerV1, (), Self>(
                        name,
                        1,
                        qhandle,
                        (),
                    );
                    self._manager = Some(manager);
                } else {
                    self.removed = true;
                }
            }
            _ => self.removed = true,
        }
    }
}

impl Dispatch<WlRegistry, ()> for MonitorState {
    fn event(
        state: &mut Self,
        _registry: &WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _connection: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } => {
                state.globals.push((name, interface));
            }
            wl_registry::Event::GlobalRemove { name } if state.tracked_name == Some(name) => {
                state.removed = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for MonitorState {
    fn event(
        state: &mut Self,
        _proxy: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _data: &(),
        _connection: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            match flags {
                WEnum::Value(caps) => {
                    let has_blur = caps.contains(Capability::Blur);
                    send_latest(&state.tx, capability_flags_to_effects(has_blur));
                }
                WEnum::Unknown(raw) => {
                    log::warn!(
                        "ignoring unknown ext_background_effect_manager_v1 capability flags: {raw:#x}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blur_monitor_should_spawn_blur_monitor() {
        assert!(!should_spawn_blur_monitor(true, true));
        assert!(!should_spawn_blur_monitor(true, false));
        assert!(!should_spawn_blur_monitor(false, false));
        assert!(should_spawn_blur_monitor(false, true));
    }

    #[test]
    fn test_blur_monitor_capability_flags_to_effects() {
        assert_eq!(capability_flags_to_effects(true), BlurEffects::Desktop);
        assert_eq!(capability_flags_to_effects(false), BlurEffects::None);
    }

    #[test]
    fn test_blur_monitor_pick_blur_global_priority() {
        assert_eq!(pick_blur_global(&[]), None);
        assert_eq!(pick_blur_global(&[(1, "wl_compositor")]), None);
        assert_eq!(
            pick_blur_global(&[(2, KDE_BLUR_MANAGER)]),
            Some((2, KDE_BLUR_MANAGER))
        );
        assert_eq!(
            pick_blur_global(&[(2, KDE_BLUR_MANAGER), (3, EXT_BACKGROUND_EFFECT_MANAGER),]),
            Some((3, EXT_BACKGROUND_EFFECT_MANAGER))
        );
        assert_eq!(
            pick_blur_global(&[
                (2, KDE_BLUR_MANAGER),
                (3, EXT_BACKGROUND_EFFECT_MANAGER),
                (4, MENISCUS_MATERIAL_MANAGER),
            ]),
            Some((4, MENISCUS_MATERIAL_MANAGER))
        );
    }
}
