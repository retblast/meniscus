//! Bundled icon theme for R-suite applications.
//!
//! Lucide is the icon theme for now. The semantic [`IconName`] values stay
//! stable when the theme changes; only [`IconName::path`] and [`Assets`]
//! know the file layout. A future theme replaces those two pieces and keeps
//! the same `icons/<name>.svg` asset namespace, or routes paths through its
//! own `AssetSource`.
//!
//! Icons are monochrome SVGs tinted by the caller. Use [`icon`] for the
//! standard 15 px chrome size or [`sized_icon`] where a view needs another
//! size. Both take the resolved ink so the icon follows Meniscus contrast
//! tokens.
//!
//! Components accept [`IconName`], never a raw path string.

use gpui::{AssetSource, Rgba, SharedString, Svg, prelude::*, svg};
use std::borrow::Cow;

/// Icon identifiers for the bundled theme.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum IconName {
    Accessibility,
    Activity,
    AppWindow,
    ArrowLeft,
    BatteryCharging,
    BatteryFull,
    BatteryLow,
    BatteryMedium,
    Bell,
    Bluetooth,
    Calendar,
    Camera,
    ChevronRight,
    CircleAlert,
    Clipboard,
    Coffee,
    EthernetPort,
    Grid2x2,
    Image,
    Info,
    Joystick,
    Keyboard,
    LayoutDashboard,
    Lock,
    Monitor,
    Network,
    Palette,
    Pause,
    Play,
    Power,
    Search,
    Settings,
    Sun,
    Unplug,
    Volume,
    Volume1,
    Volume2,
    VolumeX,
    Wifi,
    WifiHigh,
    WifiLow,
    WifiOff,
    WifiSync,
    WifiZero,
    X,
}

impl IconName {
    /// Every icon in the bundled set, in enum order.
    pub const ALL: [Self; 45] = [
        Self::Accessibility,
        Self::Activity,
        Self::AppWindow,
        Self::ArrowLeft,
        Self::BatteryCharging,
        Self::BatteryFull,
        Self::BatteryLow,
        Self::BatteryMedium,
        Self::Bell,
        Self::Bluetooth,
        Self::Calendar,
        Self::Camera,
        Self::ChevronRight,
        Self::CircleAlert,
        Self::Clipboard,
        Self::Coffee,
        Self::EthernetPort,
        Self::Grid2x2,
        Self::Image,
        Self::Info,
        Self::Joystick,
        Self::Keyboard,
        Self::LayoutDashboard,
        Self::Lock,
        Self::Monitor,
        Self::Network,
        Self::Palette,
        Self::Pause,
        Self::Play,
        Self::Power,
        Self::Search,
        Self::Settings,
        Self::Sun,
        Self::Unplug,
        Self::Volume,
        Self::Volume1,
        Self::Volume2,
        Self::VolumeX,
        Self::Wifi,
        Self::WifiHigh,
        Self::WifiLow,
        Self::WifiOff,
        Self::WifiSync,
        Self::WifiZero,
        Self::X,
    ];

    /// Asset path passed to `gpui::svg().path(...)`.
    ///
    /// The path is part of the asset namespace, not a public styling input.
    /// Views use [`icon`] or [`sized_icon`] instead of passing this string to
    /// GPUI directly.
    pub const fn path(self) -> &'static str {
        match self {
            Self::Accessibility => "icons/accessibility.svg",
            Self::Activity => "icons/activity.svg",
            Self::AppWindow => "icons/app-window.svg",
            Self::ArrowLeft => "icons/arrow-left.svg",
            Self::BatteryCharging => "icons/battery-charging.svg",
            Self::BatteryFull => "icons/battery-full.svg",
            Self::BatteryLow => "icons/battery-low.svg",
            Self::BatteryMedium => "icons/battery-medium.svg",
            Self::Bell => "icons/bell.svg",
            Self::Bluetooth => "icons/bluetooth.svg",
            Self::Calendar => "icons/calendar.svg",
            Self::Camera => "icons/camera.svg",
            Self::ChevronRight => "icons/chevron-right.svg",
            Self::CircleAlert => "icons/circle-alert.svg",
            Self::Clipboard => "icons/clipboard.svg",
            Self::Coffee => "icons/coffee.svg",
            Self::EthernetPort => "icons/ethernet-port.svg",
            Self::Grid2x2 => "icons/grid-2x2.svg",
            Self::Image => "icons/image.svg",
            Self::Info => "icons/info.svg",
            Self::Joystick => "icons/joystick.svg",
            Self::Keyboard => "icons/keyboard.svg",
            Self::LayoutDashboard => "icons/layout-dashboard.svg",
            Self::Lock => "icons/lock.svg",
            Self::Monitor => "icons/monitor.svg",
            Self::Network => "icons/network.svg",
            Self::Palette => "icons/palette.svg",
            Self::Pause => "icons/pause.svg",
            Self::Play => "icons/play.svg",
            Self::Power => "icons/power.svg",
            Self::Search => "icons/search.svg",
            Self::Settings => "icons/settings.svg",
            Self::Sun => "icons/sun.svg",
            Self::Unplug => "icons/unplug.svg",
            Self::Volume => "icons/volume.svg",
            Self::Volume1 => "icons/volume-1.svg",
            Self::Volume2 => "icons/volume-2.svg",
            Self::VolumeX => "icons/volume-x.svg",
            Self::Wifi => "icons/wifi.svg",
            Self::WifiHigh => "icons/wifi-high.svg",
            Self::WifiLow => "icons/wifi-low.svg",
            Self::WifiOff => "icons/wifi-off.svg",
            Self::WifiSync => "icons/wifi-sync.svg",
            Self::WifiZero => "icons/wifi-zero.svg",
            Self::X => "icons/x.svg",
        }
    }
}

/// Render `name` at `size` px in `ink`.
pub fn sized_icon(name: IconName, size: f32, ink: impl Into<Rgba>) -> Svg {
    let ink: Rgba = ink.into();
    svg().path(name.path()).size(gpui::px(size)).text_color(ink)
}

/// Render `name` at the standard 15 px chrome size.
pub fn icon(name: IconName, ink: impl Into<Rgba>) -> Svg {
    sized_icon(name, 15., ink)
}

/// Embedded asset source serving the bundled icon theme.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "icons/accessibility.svg" => {
                include_bytes!("../assets/icons/accessibility.svg")
            }
            "icons/activity.svg" => include_bytes!("../assets/icons/activity.svg"),
            "icons/app-window.svg" => include_bytes!("../assets/icons/app-window.svg"),
            "icons/arrow-left.svg" => include_bytes!("../assets/icons/arrow-left.svg"),
            "icons/battery-charging.svg" => {
                include_bytes!("../assets/icons/battery-charging.svg")
            }
            "icons/battery-full.svg" => include_bytes!("../assets/icons/battery-full.svg"),
            "icons/battery-low.svg" => include_bytes!("../assets/icons/battery-low.svg"),
            "icons/battery-medium.svg" => {
                include_bytes!("../assets/icons/battery-medium.svg")
            }
            "icons/bell.svg" => include_bytes!("../assets/icons/bell.svg"),
            "icons/bluetooth.svg" => include_bytes!("../assets/icons/bluetooth.svg"),
            "icons/calendar.svg" => include_bytes!("../assets/icons/calendar.svg"),
            "icons/camera.svg" => include_bytes!("../assets/icons/camera.svg"),
            "icons/chevron-right.svg" => {
                include_bytes!("../assets/icons/chevron-right.svg")
            }
            "icons/circle-alert.svg" => {
                include_bytes!("../assets/icons/circle-alert.svg")
            }
            "icons/clipboard.svg" => include_bytes!("../assets/icons/clipboard.svg"),
            "icons/coffee.svg" => include_bytes!("../assets/icons/coffee.svg"),
            "icons/ethernet-port.svg" => {
                include_bytes!("../assets/icons/ethernet-port.svg")
            }
            "icons/grid-2x2.svg" => include_bytes!("../assets/icons/grid-2x2.svg"),
            "icons/image.svg" => include_bytes!("../assets/icons/image.svg"),
            "icons/info.svg" => include_bytes!("../assets/icons/info.svg"),
            "icons/joystick.svg" => include_bytes!("../assets/icons/joystick.svg"),
            "icons/keyboard.svg" => include_bytes!("../assets/icons/keyboard.svg"),
            "icons/layout-dashboard.svg" => {
                include_bytes!("../assets/icons/layout-dashboard.svg")
            }
            "icons/lock.svg" => include_bytes!("../assets/icons/lock.svg"),
            "icons/monitor.svg" => include_bytes!("../assets/icons/monitor.svg"),
            "icons/network.svg" => include_bytes!("../assets/icons/network.svg"),
            "icons/palette.svg" => include_bytes!("../assets/icons/palette.svg"),
            "icons/pause.svg" => include_bytes!("../assets/icons/pause.svg"),
            "icons/play.svg" => include_bytes!("../assets/icons/play.svg"),
            "icons/power.svg" => include_bytes!("../assets/icons/power.svg"),
            "icons/search.svg" => include_bytes!("../assets/icons/search.svg"),
            "icons/settings.svg" => include_bytes!("../assets/icons/settings.svg"),
            "icons/sun.svg" => include_bytes!("../assets/icons/sun.svg"),
            "icons/unplug.svg" => include_bytes!("../assets/icons/unplug.svg"),
            "icons/volume.svg" => include_bytes!("../assets/icons/volume.svg"),
            "icons/volume-1.svg" => include_bytes!("../assets/icons/volume-1.svg"),
            "icons/volume-2.svg" => include_bytes!("../assets/icons/volume-2.svg"),
            "icons/volume-x.svg" => include_bytes!("../assets/icons/volume-x.svg"),
            "icons/wifi.svg" => include_bytes!("../assets/icons/wifi.svg"),
            "icons/wifi-high.svg" => include_bytes!("../assets/icons/wifi-high.svg"),
            "icons/wifi-low.svg" => include_bytes!("../assets/icons/wifi-low.svg"),
            "icons/wifi-off.svg" => include_bytes!("../assets/icons/wifi-off.svg"),
            "icons/wifi-sync.svg" => include_bytes!("../assets/icons/wifi-sync.svg"),
            "icons/wifi-zero.svg" => include_bytes!("../assets/icons/wifi-zero.svg"),
            "icons/x.svg" => include_bytes!("../assets/icons/x.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        if path.is_empty() || path == "icons" || path == "icons/" {
            Ok(IconName::ALL
                .iter()
                .map(|name| SharedString::from(name.path()))
                .collect())
        } else {
            Ok(Vec::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_icons_every_name_has_an_asset_and_unique_path() {
        let mut paths: Vec<_> = IconName::ALL.iter().map(|name| name.path()).collect();
        paths.sort_unstable();
        paths.dedup();
        assert_eq!(paths.len(), IconName::ALL.len());
        for name in IconName::ALL {
            let bytes = Assets
                .load(name.path())
                .expect("asset lookup")
                .expect("asset exists");
            assert!(
                std::str::from_utf8(&bytes)
                    .expect("svg text")
                    .contains("<svg")
            );
        }
    }
}
