//! Cross-app embedded component contract for R-suite GPUI applications.
//!
//! Host applications use these types and wrappers to embed another R-suite
//! component (for example an `rterm` terminal panel inside `rfiles` or `rcode`,
//! or an `rfiles` file list inside a media player) with consistent clipping,
//! accessibility roles, least-privilege capabilities, and fail-closed fallback
//! rendering.

use std::fmt;
use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::icons::{self, IconName};
use crate::theme::{Tokens, button, compositor, materials};

/// Stable identifier for an embedded component instance.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ComponentId(SharedString);

impl ComponentId {
    /// Create a new component identifier from a string-like value.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self(id.into())
    }

    /// Borrow the identifier as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_ref()
    }
}

impl fmt::Display for ComponentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_ref())
    }
}

impl From<&'static str> for ComponentId {
    fn from(value: &'static str) -> Self {
        Self(SharedString::from(value))
    }
}

impl From<String> for ComponentId {
    fn from(value: String) -> Self {
        Self(SharedString::from(value))
    }
}

impl From<SharedString> for ComponentId {
    fn from(value: SharedString) -> Self {
        Self(value)
    }
}

/// Explicit capabilities granted by a host app to an embedded component.
///
/// Defaults to least privilege with every capability disabled.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ComponentCapabilities {
    /// Read or write the system clipboard.
    pub clipboard: bool,

    /// Read or modify host filesystem paths.
    pub filesystem: bool,

    /// Spawn child processes or shells.
    pub spawn_process: bool,

    /// Request a host-managed preview overlay.
    pub preview_overlay: bool,

    /// Open paths or URLs in external applications.
    pub open_external: bool,
}

impl ComponentCapabilities {
    /// Return a capability set with every permission disabled.
    pub const fn none() -> Self {
        Self {
            clipboard: false,
            filesystem: false,
            spawn_process: false,
            preview_overlay: false,
            open_external: false,
        }
    }
}

/// Events emitted by an embedded component to its host application.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EmbedHostEvent {
    /// The embedded component changed its working directory.
    CwdChanged(PathBuf),

    /// The embedded component changed its active item selection.
    SelectionChanged(Vec<PathBuf>),

    /// The embedded component asks the host to open a path.
    OpenPath(PathBuf),

    /// The embedded component asks the host to show a preview for a path.
    RequestPreview(PathBuf),

    /// The embedded component asks the host to dismiss the active preview.
    DismissPreview,

    /// The embedded component updated its display title.
    TitleChanged(SharedString),

    /// The embedded component emitted a short status message for host chrome.
    Status(SharedString),
}

/// Lifecycle status of an embedded component slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EmbedStatus {
    /// The embedded component is mounted and interactive.
    Ready,

    /// The embedded component is starting up or loading state.
    Loading,

    /// The embedded component is unavailable in the current environment.
    Unavailable { summary: SharedString },

    /// The embedded component failed to initialize or stopped unexpectedly.
    Failed { summary: SharedString },
}

/// Layout, clipping, and accessibility options for [`embed_slot`].
#[derive(Clone, Debug, PartialEq)]
pub struct EmbedSlotOptions {
    /// Corner radius applied to the clipping container, in logical pixels.
    pub corner_radius: f32,

    /// Whether to wrap the child in [`compositor::clip_region`].
    pub clip_compositor_regions: bool,

    /// Optional accessible name for the slot region.
    pub aria_label: Option<SharedString>,
}

impl Default for EmbedSlotOptions {
    fn default() -> Self {
        Self {
            corner_radius: 0.0,
            clip_compositor_regions: true,
            aria_label: None,
        }
    }
}

impl EmbedSlotOptions {
    /// Create options using the token theme's container corner radius.
    pub fn for_tokens(tokens: &Tokens) -> Self {
        Self {
            corner_radius: tokens.radii.container,
            clip_compositor_regions: true,
            aria_label: None,
        }
    }

    /// Create options matching a tab panel's rounded corner radius.
    pub fn from_tab_radius(radius: f32) -> Self {
        Self {
            corner_radius: radius.max(0.0),
            clip_compositor_regions: true,
            aria_label: None,
        }
    }

    /// Override the slot corner radius in logical pixels.
    pub fn with_corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = radius.max(0.0);
        self
    }

    /// Enable or disable compositor region clipping for nested surfaces.
    pub fn with_clip_compositor_regions(mut self, enabled: bool) -> Self {
        self.clip_compositor_regions = enabled;
        self
    }

    /// Set the accessible region label announced to assistive technology.
    pub fn with_aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }
}

/// Wrap an embedded component in a clipped, full-size slot container.
///
/// The container clips overflowing pixels to `options.corner_radius`, allows
/// flex shrinking via `min_w_0` and `min_h_0`, applies `Role::Region` when an
/// accessible label is supplied, and optionally clips nested compositor
/// regions with [`compositor::clip_region`].
pub fn embed_slot(
    id: impl Into<SharedString>,
    content: impl IntoElement,
    options: EmbedSlotOptions,
    _tokens: &Tokens,
) -> AnyElement {
    let id = id.into();
    let radius = options.corner_radius.max(0.0);
    let mut frame = div()
        .id(ElementId::Name(id))
        .size_full()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(radius));

    if let Some(label) = options.aria_label {
        frame = frame.role(Role::Region).aria_label(label);
    }

    let inner: AnyElement = if options.clip_compositor_regions {
        compositor::clip_region(content).into_any_element()
    } else {
        content.into_any_element()
    };

    frame.child(inner).into_any_element()
}

/// Optional retry callback type for [`unavailable_card`].
pub type RetryHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Render a fail-closed River Slate fallback card when an embedded component
/// is unavailable or failed to initialize.
pub fn unavailable_card(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    summary: impl Into<SharedString>,
    on_retry: Option<RetryHandler>,
    tokens: &Tokens,
) -> AnyElement {
    let id = id.into();
    let title = title.into();
    let summary = summary.into();
    let ink = materials::to_rgba(tokens.paper.text);
    let muted = materials::to_rgba(tokens.river_slate.inactive_ink);

    let mut card = materials::paper_card(tokens)
        .id(ElementId::Name(id.clone()))
        .role(Role::Status)
        .aria_label(title.clone())
        .size_full()
        .min_w_0()
        .min_h_0()
        .p(px(16.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .child(icons::icon(IconName::CircleAlert, muted).size(px(20.0)))
        .child(div().text_size(px(14.0)).text_color(ink).child(title))
        .child(div().text_size(px(12.0)).text_color(muted).child(summary));

    if let Some(handler) = on_retry {
        let retry_id = SharedString::from(format!("{id}-retry"));
        let retry_label = div().text_size(px(12.0)).text_color(ink).child("Retry");
        card = card.child(button::button(
            retry_id,
            "Retry embedded component",
            retry_label,
            None,
            true,
            tokens,
            move |event, window, cx| handler(event, window, cx),
        ));
    }

    card.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embed_capabilities_default_least_privilege() {
        let caps = ComponentCapabilities::default();
        assert_eq!(caps, ComponentCapabilities::none());
        assert!(!caps.clipboard);
        assert!(!caps.filesystem);
        assert!(!caps.spawn_process);
        assert!(!caps.preview_overlay);
        assert!(!caps.open_external);
    }

    #[test]
    fn test_embed_slot_options_builders() {
        let defaults = EmbedSlotOptions::default();
        assert_eq!(defaults.corner_radius, 0.0);
        assert!(defaults.clip_compositor_regions);
        assert_eq!(defaults.aria_label, None);

        let built = EmbedSlotOptions::from_tab_radius(-4.0)
            .with_corner_radius(12.0)
            .with_clip_compositor_regions(false)
            .with_aria_label("Embedded terminal");
        assert_eq!(built.corner_radius, 12.0);
        assert!(!built.clip_compositor_regions);
        assert_eq!(
            built.aria_label,
            Some(SharedString::from("Embedded terminal"))
        );
    }

    #[test]
    fn test_embed_component_id_and_status() {
        let id = ComponentId::new("rterm-pane");
        assert_eq!(id.as_str(), "rterm-pane");
        assert_eq!(id.to_string(), "rterm-pane");
        assert_eq!(ComponentId::from("rterm-pane"), id);

        let status = EmbedStatus::Unavailable {
            summary: SharedString::from("Service offline"),
        };
        assert_eq!(
            status,
            EmbedStatus::Unavailable {
                summary: SharedString::from("Service offline"),
            }
        );
    }
}
