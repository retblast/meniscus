//! Standalone demo of the Meniscus compositor adapter.
//!
//! Run with `cargo run --locked --example compositor_adapter -p meniscus-gallery`.
//! The demo submits generic region hints and uses the optional base/overlay
//! layer split. Without a compositor that supports the protocol extension,
//! the window renders its static tint and rim fallbacks. Pass `--no-overlay`
//! to start with the split disabled and paint everything on the base layer.
use gpui::{prelude::*, *};
use gpui_platform::application;
use meniscus_ui::pebble;
use meniscus_ui::theme::{Preferences, SurfaceTag, Tokens, compositor, materials};

const MARGIN: f32 = 24.;
const TOOLBAR_HEIGHT: f32 = 64.;
const PEBBLE_WIDTH: f32 = 112.;
const PEBBLE_GAP: f32 = 10.;

struct Layout {
    toolbar: Bounds<Pixels>,
    pebbles: [Bounds<Pixels>; 3],
    toggles: [Bounds<Pixels>; 4],
}

impl Layout {
    fn new(window_size: Size<Pixels>, target: f32) -> Self {
        let width = f32::from(window_size.width);
        let height = f32::from(window_size.height);
        let toolbar_width = (width - MARGIN * 2.).max(300.);
        let toolbar = Bounds::new(
            point(px(MARGIN), px(MARGIN)),
            size(px(toolbar_width), px(TOOLBAR_HEIGHT)),
        );
        let pebble_y = MARGIN + (TOOLBAR_HEIGHT - target) / 2.;
        let pebbles = std::array::from_fn(|index| {
            Bounds::new(
                point(
                    px(MARGIN + 16. + index as f32 * (PEBBLE_WIDTH + PEBBLE_GAP)),
                    px(pebble_y),
                ),
                size(px(PEBBLE_WIDTH), px(target)),
            )
        });
        let toggle_gap = 12.;
        let toggle_width = ((width - MARGIN * 2. - toggle_gap * 3.) / 4.).max(120.);
        let toggle_y = (height - MARGIN - target).max(MARGIN + TOOLBAR_HEIGHT + 24.);
        let toggles = std::array::from_fn(|index| {
            Bounds::new(
                point(
                    px(MARGIN + index as f32 * (toggle_width + toggle_gap)),
                    px(toggle_y),
                ),
                size(px(toggle_width), px(target)),
            )
        });
        Self {
            toolbar,
            pebbles,
            toggles,
        }
    }
}

struct AdapterDemo {
    tokens: Tokens,
    preferences: Preferences,
    overlay_enabled: bool,
    note: &'static str,
}

impl AdapterDemo {
    fn new(overlay_enabled: bool) -> Self {
        Self {
            tokens: Tokens::default(),
            preferences: Preferences::default(),
            overlay_enabled,
            note: "Static tint fallback stays visible without a compositor",
        }
    }

    fn base_content(&self, window_size: Size<Pixels>) -> impl IntoElement {
        let width = f32::from(window_size.width);
        let height = f32::from(window_size.height);
        let vertical = (1..12).map(|index| {
            div()
                .absolute()
                .left(px(width * index as f32 / 12.))
                .top_0()
                .w(px(1.))
                .h_full()
                .bg(rgba(0x33527a99))
        });
        let horizontal = (1..8).map(|index| {
            div()
                .absolute()
                .top(px(height * index as f32 / 8.))
                .left_0()
                .w_full()
                .h(px(1.))
                .bg(rgba(0x33527a99))
        });
        let cards = [
            (0.06, 0.24, 0.22, 0.18, rgb(0xff7a45)),
            (0.31, 0.20, 0.14, 0.34, rgb(0x36c5f0)),
            (0.50, 0.34, 0.16, 0.18, rgb(0xe85d9c)),
            (0.70, 0.24, 0.23, 0.22, rgb(0x8dd35f)),
            (0.16, 0.58, 0.26, 0.20, rgb(0xffd166)),
            (0.48, 0.66, 0.28, 0.16, rgb(0x8b7cf6)),
        ]
        .into_iter()
        .map(|(x, y, w, h, color)| {
            div()
                .absolute()
                .left(px(width * x))
                .top(px(height * y))
                .w(px(width * w))
                .h(px(height * h))
                .rounded(px(10.))
                .bg(color)
                .shadow_lg()
                .border_1()
                .border_color(rgba(0xffffff66))
        });

        div()
            .absolute()
            .size_full()
            .bg(rgb(0x0d1726))
            .children(vertical)
            .children(horizontal)
            .children(cards)
            .child(
                div()
                    .absolute()
                    .left(px(MARGIN))
                    .top(px(MARGIN + TOOLBAR_HEIGHT + 16.))
                    .text_xl()
                    .text_color(rgb(0xf1f7ff))
                    .child("BASE LAYER — sharp grid, cards and text"),
            )
            .child(
                div()
                    .absolute()
                    .left(px(MARGIN))
                    .top(px(height * 0.48))
                    .text_sm()
                    .text_color(rgba(0xdbeafecc))
                    .child("Outside tagged overlay regions the base content stays sharp."),
            )
    }

    fn overlay_content(
        &self,
        layout: &Layout,
        window_size: Size<Pixels>,
        cursor_light: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (bar_fill, edge, bar_ink) = (
            materials::bar_background(&self.tokens),
            materials::bar_edge(&self.tokens),
            materials::bar_inks(&self.tokens).0,
        );
        let blur_allowed = SurfaceTag::Glass.effective(self.preferences).wants_blur();
        let toolbar = div()
            .absolute()
            .left(layout.toolbar.origin.x)
            .top(layout.toolbar.origin.y)
            .w(layout.toolbar.size.width)
            .h(layout.toolbar.size.height)
            .rounded_full()
            .bg(bar_fill)
            .border_1()
            .border_color(edge)
            .text_color(bar_ink)
            .child(
                div()
                    .absolute()
                    .left(px(20.))
                    .top_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .text_sm()
                    .child("GLASS CHROME"),
            )
            .child(
                div()
                    .absolute()
                    .right(px(22.))
                    .top_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .text_xs()
                    .child(if blur_allowed {
                        "blur + bevel hints"
                    } else {
                        "static tint + rim fallback"
                    }),
            );

        let pebble_labels = ["Open", "Frost", "Refract"];
        let pebbles = layout
            .pebbles
            .iter()
            .copied()
            .zip(pebble_labels)
            .enumerate()
            .map(|(index, (bounds, label))| {
                div()
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(pebble::button(
                        format!("compositor-pebble-{index}"),
                        label,
                        div().child(label),
                        None,
                        true,
                        &self.tokens,
                        cx.listener(|this, _, _, cx| {
                            this.note = "Nested pebble clicked";
                            cx.notify();
                        }),
                    ))
            });

        let toggle_labels = [
            format!(
                "Transparency: {}",
                on_off(self.preferences.reduced_transparency)
            ),
            format!("Contrast: {}", on_off(self.preferences.high_contrast)),
            format!("Power: {}", on_off(self.preferences.power_saver)),
            format!("Overlay: {}", on_off(self.overlay_enabled)),
        ];
        let toggles = layout
            .toggles
            .iter()
            .copied()
            .zip(toggle_labels)
            .enumerate()
            .map(|(index, (bounds, label))| {
                let selected = match index {
                    0 => self.preferences.reduced_transparency,
                    1 => self.preferences.high_contrast,
                    2 => self.preferences.power_saver,
                    _ => self.overlay_enabled,
                };
                div()
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(pebble::button(
                        format!("compositor-toggle-{index}"),
                        label.clone(),
                        div().child(label),
                        Some(selected),
                        true,
                        &self.tokens,
                        cx.listener(move |this, _, _, cx| {
                            match index {
                                0 => {
                                    this.preferences.reduced_transparency =
                                        !this.preferences.reduced_transparency;
                                }
                                1 => {
                                    this.preferences.high_contrast =
                                        !this.preferences.high_contrast;
                                }
                                2 => {
                                    this.preferences.power_saver = !this.preferences.power_saver;
                                }
                                _ => this.overlay_enabled = !this.overlay_enabled,
                            }
                            this.tokens.set_preferences(this.preferences);
                            cx.notify();
                        }),
                    ))
            });

        let cursor_text = match cursor_light {
            Some(position) => format!(
                "cursor light: {:.1}, {:.1}",
                f32::from(position.x),
                f32::from(position.y)
            ),
            None => "cursor light: unavailable".to_string(),
        };
        let height = f32::from(window_size.height);

        div()
            .absolute()
            .size_full()
            .text_color(bar_ink)
            .child(toolbar)
            .children(pebbles)
            .children(toggles)
            .child(
                div()
                    .absolute()
                    .left(px(MARGIN))
                    .top(px(height * 0.90))
                    .text_sm()
                    .child(self.note),
            )
            .child(
                div()
                    .absolute()
                    .right(px(MARGIN))
                    .top(px(height * 0.90))
                    .text_xs()
                    .child(cursor_text),
            )
            .bg(rgba(0x00000000))
            .child(
                div()
                    .absolute()
                    .left(px(MARGIN))
                    .top(px(height * 0.84))
                    .text_xs()
                    .text_color(rgba(0xdbeafecc))
                    .child(format!(
                        "regions: {} · overlay split: {}",
                        layout.pebbles.len() + layout.toggles.len() + 1,
                        on_off(self.overlay_enabled),
                    )),
            )
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

impl Render for AdapterDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window_size = window.viewport_size();
        let layout = Layout::new(window_size, self.tokens.controls.target);
        compositor::set_overlay_split(window, self.overlay_enabled);

        let mut regions = Vec::new();
        regions.push(compositor::region_from_bounds(
            layout.toolbar,
            TOOLBAR_HEIGHT / 2.,
            SurfaceTag::Glass,
        ));
        for bounds in layout.pebbles {
            regions.push(compositor::pebble_region(bounds, SurfaceTag::Frost));
        }
        for bounds in layout.toggles {
            regions.push(compositor::pebble_region(bounds, SurfaceTag::Frost));
        }
        compositor::apply_regions(window, &regions, self.tokens.preferences());
        let cursor_light = compositor::cursor_light(window);

        let base = self.base_content(window_size);
        let overlay = self.overlay_content(&layout, window_size, cursor_light, cx);
        div()
            .relative()
            .size_full()
            .child(compositor::base_layer(base))
            .child(compositor::overlay_layer(window, overlay))
    }
}

fn main() {
    let overlay_enabled = !std::env::args().any(|arg| arg == "--no-overlay");
    application().run(move |cx: &mut App| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(920.), px(620.)),
                    cx,
                ))),
                window_background: WindowBackgroundAppearance::Transparent,
                titlebar: Some(TitlebarOptions {
                    title: Some("Meniscus compositor adapter".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Meniscus compositor adapter");
                cx.new(|_| AdapterDemo::new(overlay_enabled))
            },
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
