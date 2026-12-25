//! Raised sea-glass Well builder, quiet well header, read-only indicator and
//! loading bar widgets.
//!
//! A Well is a clickable Rounded-Rect Pebble container that shares the exact
//! sea-glass texture, optical clarity and soft edge absorption of panels and
//! Pebbles. Put a quiet [`header`] above a fluid [`crate::slider::slider`];
//! the slider stops click propagation so dragging never opens the Well detail.
use crate::icons::{IconName, sized_icon};
use crate::theme::{Tokens, controls, materials, pebble};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, IntoElement, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Builder for one raised Rounded-Rect Pebble Well.
///
/// The Well is interactive only when [`Well::on_click`] is set and it is not
/// disabled. Interactive Wells use `pebble::attach_face` so the outer hit
/// target stays fixed while the face and children tilt together under press.
/// Passive or disabled Wells keep `block_panel_press` and expose no button
/// role or focus stop.
pub struct Well {
    id: SharedString,
    label: Option<SharedString>,
    role: Option<Role>,
    disabled: bool,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl Well {
    /// Start a Well with a stable `id`.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: None,
            role: None,
            disabled: false,
            on_click: None,
            children: Vec::new(),
        }
    }

    /// Set the accessible label.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Override the accessible role of an interactive Well. Defaults to
    /// `Role::Button`; non-interactive Wells expose no `Role::Button`.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Mark the Well disabled: no interaction, no focus, and blocked press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Make the Well clickable to open its detail view.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Add one child to the Well interior.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    /// Add several children to the Well interior.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }

    fn interactive(&self) -> bool {
        self.on_click.is_some() && !self.disabled
    }

    fn resolved_role(&self) -> Option<Role> {
        match (self.interactive(), self.role) {
            (true, Some(role)) => Some(role),
            (true, None) => Some(Role::Button),
            (false, Some(Role::Button)) => None,
            (false, role) => role,
        }
    }

    /// Build the Well with resolved tokens.
    pub fn build(self, tokens: &Tokens) -> Stateful<Div> {
        let interactive = self.interactive();
        let role = self.resolved_role();
        let Well {
            id,
            label,
            disabled,
            on_click,
            children,
            ..
        } = self;
        let (style, radius) = controls::level_well_style(tokens);
        let slider = tokens.controls.slider;
        let mut base = div()
            .id(ElementId::from(id.clone()))
            .debug_selector(move || id.to_string())
            .relative()
            .flex()
            .flex_shrink_0()
            .w_full()
            .rounded(px(radius))
            .text_size(px(slider.label_size))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(materials::to_rgba(tokens.frost.text))
            .when_some(role, |well, role| well.role(role))
            .when_some(label, |well, label| well.aria_label(label))
            .when(disabled, |well| well.aria_disabled(true));
        if interactive {
            base = base
                .focusable()
                .tab_index(0)
                .hover(|style| style.text_bg(pebble::HOVER_MARK));
        }
        let control = pebble::attach_face(base, radius, tokens, interactive, move |layer| {
            div()
                .relative()
                .w_full()
                .px(px(slider.well_inset))
                .pt(px(slider.well_top))
                .pb(px(slider.well_top))
                .flex()
                .flex_col()
                .rounded(px(radius))
                .child(pebble::face_layer(Some(false), true, style, radius, tokens))
                .when_some(layer, |well, layer| well.child(layer))
                .children(children)
                .into_any_element()
        });
        let control = if interactive {
            let control = controls::focus_ring(control, radius, tokens);
            if let Some(handler) = on_click {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            } else {
                control
            }
        } else {
            controls::block_panel_press(control)
        };
        if disabled {
            control.opacity(0.5)
        } else {
            control
        }
    }
}

/// A quiet Well header: icon, title, tabular value and chevron.
///
/// It is plain content for a [`Well`], not a nested button. The Well surface
/// owns the click and press feedback.
pub fn header(
    icon: IconName,
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    tokens: &Tokens,
) -> Div {
    let (_, ink, secondary) = materials::frost_palette(tokens);
    div()
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_w(px(0.))
        .text_color(ink)
        .child(
            div()
                .flex_shrink_0()
                .child(sized_icon(icon, 15., secondary)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(title.into()),
        )
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .font_features(materials::tabular_numbers())
                .text_color(secondary)
                .child(value.into()),
        )
        .child(
            div()
                .flex_shrink_0()
                .child(sized_icon(IconName::ChevronRight, 15., secondary)),
        )
}

/// Alias for [`header`] for callers that name the owning primitive.
pub fn well_header(
    icon: IconName,
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    tokens: &Tokens,
) -> Div {
    header(icon, title, value, tokens)
}

/// A read-only level track for a percentage from 0 to 100.
pub fn indicator(percent: u8, tokens: &Tokens) -> Div {
    controls::level_indicator(percent, tokens)
}

/// An indeterminate loading bar.
pub fn loading_bar(id: impl Into<SharedString>, tokens: &Tokens) -> Stateful<Div> {
    controls::loading_bar(id, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_level_well_builder_passive_and_interactive_aria() {
        let tokens = Tokens::default();
        let passive = Well::new("volume-well").aria_label("Volume");
        assert!(!passive.interactive());
        assert_eq!(passive.resolved_role(), None);
        let active = Well::new("volume-well")
            .aria_label("Volume")
            .on_click(|_, _, _| {});
        assert!(active.interactive());
        assert_eq!(active.resolved_role(), Some(Role::Button));
        let disabled = Well::new("volume-well")
            .on_click(|_, _, _| {})
            .disabled(true);
        assert!(!disabled.interactive());
        assert_eq!(disabled.resolved_role(), None);
        let _ = passive
            .child(header(IconName::Volume2, "Volume", "65%", &tokens))
            .build(&tokens);
        let _ = active
            .child(header(IconName::Volume2, "Volume", "65%", &tokens))
            .build(&tokens);
        let _ = disabled.build(&tokens);
        let _ = well_header(IconName::Activity, "Steps", "4 / 8", &tokens);
        let _ = indicator(65, &tokens);
        let _ = loading_bar("loading", &tokens);
    }

    #[gpui::test]
    fn test_ui_level_well_tilt_and_press_blocking(cx: &mut gpui::TestAppContext) {
        use crate::theme::controls;
        use gpui::{Context, Modifiers, MouseButton, Render, div, point, px};
        struct WellView;
        impl Render for WellView {
            fn render(
                &mut self,
                _window: &mut gpui::Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let tokens = Tokens::default();
                let body = || div().w(px(140.)).h(px(30.));
                let interactive = Well::new("interactive-well")
                    .aria_label("Volume")
                    .on_click(|_, _, _| {})
                    .child(body())
                    .build(&tokens);
                let passive = Well::new("passive-well")
                    .aria_label("Steps")
                    .child(body())
                    .build(&tokens);
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .top(px(10.))
                            .child(interactive),
                    )
                    .child(div().absolute().left(px(10.)).top(px(60.)).child(passive))
            }
        }
        let (_view, visual) = cx.add_window_view(|_, _| WellView);
        visual.run_until_parked();
        visual.simulate_mouse_down(
            point(px(50.), px(20.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert!(visual.update(|_, cx| controls::test_panel_press_blocked(cx)));
        assert!(visual.update(|_, cx| controls::test_projective_press(cx)));
        visual.simulate_mouse_up(
            point(px(50.), px(20.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        visual.update(|_, cx| controls::test_reset_panel_press(cx));
        visual.simulate_mouse_down(
            point(px(50.), px(75.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        assert!(visual.update(|_, cx| controls::test_panel_press_blocked(cx)));
        assert!(!visual.update(|_, cx| controls::test_projective_press(cx)));
    }
}
