//! Dock tile surface, running indicator and tooltip trigger skin.
//!
//! Meniscus owns the dock tile's visual and interaction skin: the 44 px tile
//! face, app icon or theme fallback, hover/press physics through the shared
//! sea-glass pebble control, active state, running dot and tooltip trigger.
//! The application owns the dock list, launch and activation, pinning, edge
//! reveal and compositor integration.
use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClickEvent, Context, IntoElement, MouseButton, MouseDownEvent, Role,
    SharedString, Stateful, Window, div, img, prelude::*,
};

use crate::icons::{IconName, sized_icon};
use crate::theme::{ControlState, MaterialType, Tokens, materials, pebble};
use crate::tooltip;

/// Width of one dock tile in logical pixels.
pub const TILE_WIDTH: f32 = 44.;

/// Width of a dock symbol in logical pixels.
pub const SYMBOL_SIZE: f32 = 22.;

/// Width of an application image icon in logical pixels.
pub const APP_ICON_SIZE: f32 = 28.;

/// How the dock surface is currently presented.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockSurface {
    /// Persistent utility glass.
    Persistent,
    /// Frost while revealed from the screen edge.
    Revealed,
}

/// The fill, symbol ink and rim of the dock surface.
pub fn dock_palette(
    surface: DockSurface,
    tokens: &Tokens,
) -> (gpui::Rgba, gpui::Rgba, (gpui::Rgba, Option<gpui::Rgba>)) {
    let meniscus = tokens.meniscus();
    let edge = tokens.fallbacks.edge;
    match surface {
        DockSurface::Revealed => {
            let (fill, ink, _) = materials::frost_palette(tokens);
            (
                fill,
                ink,
                materials::panel_rim_lines(meniscus.frost.rim, edge, tokens),
            )
        }
        DockSurface::Persistent => {
            let (fill, _, ink) =
                materials::resolve_style(ControlState::Resting, MaterialType::Utility, tokens);
            (
                fill,
                ink,
                materials::panel_rim_lines(meniscus.glass.rim, edge, tokens),
            )
        }
    }
}

/// The icon shown on a dock tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DockIcon {
    /// An application icon file, supplied by the host's desktop catalog.
    Image(PathBuf),
    /// A theme icon fallback when no application icon is available.
    Icon(IconName),
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type RightClickHandler = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// One dock tile skin.
pub struct DockTile {
    id: SharedString,
    label: SharedString,
    tooltip: String,
    icon: DockIcon,
    running: bool,
    active: bool,
    on_click: Option<ClickHandler>,
    on_right_click: Option<RightClickHandler>,
}

impl DockTile {
    /// Create a tile with a stable `id`, accessible `label` and icon.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: DockIcon,
    ) -> Self {
        let id = id.into();
        let label = label.into();
        Self {
            id,
            tooltip: label.to_string(),
            label,
            icon,
            running: false,
            active: false,
            on_click: None,
            on_right_click: None,
        }
    }

    /// Handle activation of the tile.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Right-click hook, for example to pin or unpin the application.
    pub fn on_right_click(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_right_click = Some(Box::new(handler));
        self
    }

    /// Set the tooltip text. Defaults to the label.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }

    /// Mark the application as running; draws the accent running dot.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Mark the tile as the focused or active application.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    fn icon_element(&self, tokens: &Tokens) -> AnyElement {
        let (_, ink, _) = dock_palette(DockSurface::Persistent, tokens);
        match &self.icon {
            DockIcon::Image(path) => img(gpui::ImageSource::from(path.clone()))
                .size(gpui::px(APP_ICON_SIZE))
                .object_fit(gpui::ObjectFit::Contain)
                .into_any_element(),
            DockIcon::Icon(name) => sized_icon(*name, SYMBOL_SIZE, ink).into_any_element(),
        }
    }

    fn base(self, tokens: &Tokens) -> Stateful<gpui::Div> {
        let icon = self.icon_element(tokens);
        let running = self.running;
        let content = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .size_full()
            .child(icon)
            .when(running, |content| {
                content.child(
                    div()
                        .absolute()
                        .bottom(gpui::px(3.))
                        .left(gpui::px(TILE_WIDTH / 2. - 2.))
                        .size(gpui::px(4.))
                        .rounded_full()
                        .bg(materials::to_rgba(tokens.accent_mark)),
                )
            })
            .into_any_element();
        let active = self.active;
        let tile = pebble::control_with_face(
            self.id.clone(),
            self.label.clone(),
            content,
            None,
            Some(active),
            true,
            pebble::Style::default(),
            Role::Button,
            tokens.radii.button,
            gpui::px(0.),
            tokens,
        )
        .aria_selected(active)
        .size(gpui::px(TILE_WIDTH));
        tile.when_some(self.on_click, |tile, handler| {
            tile.on_click(move |event, window, cx| handler(event, window, cx))
        })
        .when_some(self.on_right_click, |tile, handler| {
            tile.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                handler(event, window, cx)
            })
        })
    }

    /// Render the tile surface without a tooltip host.
    pub fn render(self, tokens: &Tokens) -> AnyElement {
        self.base(tokens).into_any_element()
    }

    /// Render the tile surface and attach its tooltip trigger.
    pub fn render_with_tooltip<V: tooltip::Host>(
        self,
        tokens: &Tokens,
        cx: &Context<V>,
    ) -> AnyElement {
        let id = self.id.clone();
        let tooltip_text = self.tooltip.clone();
        tooltip::attach(self.base(tokens), id, tooltip_text, cx).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

    use super::*;
    use crate::theme::{Backdrop, Color, MIN_MARK_CONTRAST};

    #[test]
    fn test_ui_dock_running_dot_stands_out_at_three_to_one_on_its_tile() -> Result<()> {
        let white = Backdrop::solid(Color::white());
        let mut unknown = Tokens::default();
        unknown.set_compositor_blur(crate::theme::BlurCapability::Supported);
        let over_white = unknown.over(white);
        assert_eq!(unknown.accent_mark, unknown.colors.ink);
        assert_eq!(over_white.accent_mark, over_white.accent);
        for (tokens, backdrop) in [
            (&unknown, [Color::black(), Color::white()]),
            (&over_white, [Color::white(); 2]),
        ] {
            let glass = tokens.utility.background;
            for behind in backdrop {
                let dock = glass.over(behind);
                for state in [ControlState::Resting, ControlState::Hovered] {
                    let tile = state.fill(glass, tokens.accent).over(dock);
                    let ratio = tokens.accent_mark.contrast_ratio(tile);
                    assert!(
                        ratio >= MIN_MARK_CONTRAST,
                        "{state:?} over {behind:?}: {ratio:.2}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn test_ui_dock_palette_distinguishes_persistent_and_revealed() {
        let tokens = Tokens::default();
        let persistent = dock_palette(DockSurface::Persistent, &tokens);
        let revealed = dock_palette(DockSurface::Revealed, &tokens);
        assert_ne!(persistent.0, revealed.0);
    }
}
