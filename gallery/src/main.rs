//! Run with cargo run --locked.
use gpui::{prelude::*, *};
use meniscus_ui::theme::Color;
mod pages;
use meniscus_ui::{
    button, calendar, controls, dock, fonts, icons, level, materials, osd, panel, pebble,
    row as row_component, slider, tab, text_input,
    theme::{BlurCapability, Meniscus, Preferences, Tokens},
    toast, toggle, tooltip,
};
use pages::{Demo, Page};

use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::mpsc::SyncSender, time::Instant};

type Boxes = BTreeMap<&'static str, [f32; 4]>;

#[derive(Clone, Default)]
struct Probe(Option<Rc<RefCell<Boxes>>>);

impl Probe {
    fn new(enabled: bool) -> Self {
        Self(enabled.then(Default::default))
    }

    fn group(&self, node: Div, names: &'static [&'static str]) -> Div {
        let Some(boxes) = self.0.clone() else {
            return node;
        };
        node.on_children_prepainted(move |bounds, _, _| {
            assert_eq!(names.len(), bounds.len(), "Gallery probe is out of sync");
            let mut boxes = boxes.borrow_mut();
            for (&name, b) in names.iter().zip(bounds) {
                if !name.is_empty() {
                    boxes.insert(
                        name,
                        [
                            b.origin.x.into(),
                            b.origin.y.into(),
                            b.size.width.into(),
                            b.size.height.into(),
                        ],
                    );
                }
            }
        })
    }
}

// Focus stays on the last widget the keyboard reached. When that widget is
// removed by a page switch or a layout change, modifier events fall back to the
// view root, so restore the gallery's persistent focus handle after the new
// frame has been published.
fn restore_focus_after_render(window: &Window, focus: &FocusHandle) {
    let focus = focus.clone();
    window.on_next_frame(move |window, _| {
        let focus = focus.clone();
        window.on_next_frame(move |window, cx| {
            if window
                .focused(cx)
                .is_some_and(|focused| !focused.is_rendered(window))
            {
                window.focus(&focus, cx);
            }
        });
    });
}

// Only emit fixture values. The bounded channel keeps output off the render thread.
fn dump_channel() -> Option<SyncSender<serde_json::Value>> {
    if !std::env::args().any(|arg| arg == "--dump") {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(4);
    if let Err(error) = std::thread::Builder::new()
        .name("gallery-dump".into())
        .spawn(move || {
            for frame in rx {
                println!("{frame}");
            }
        })
    {
        eprintln!("Cannot start the layout dumper: {error}");
        std::process::exit(1);
    }
    Some(tx)
}

fn demo_toast_data() -> toast::ToastData {
    toast::ToastData {
        app: "Editor".into(),
        summary: "Saved".into(),
        body: "All changes were written to disk. The previous revision remains available.".into(),
        actions: vec![
            toast::ToastAction {
                key: "default".into(),
                label: "Open".into(),
            },
            toast::ToastAction {
                key: "later".into(),
                label: "Later".into(),
            },
        ],
    }
}

fn gallery_preferences() -> Preferences {
    Preferences {
        compositor_blur: BlurCapability::Supported,
        ..Preferences::default()
    }
}

fn gallery_tokens() -> Tokens {
    Tokens::new(Meniscus::default(), gallery_preferences())
}

struct ToastDemo {
    presenter: toast::ToastPresenter,
    presence: toast::ToastPresence,
    data: toast::ToastData,
    version: u64,
}

impl Default for ToastDemo {
    fn default() -> Self {
        let now = Instant::now();
        let data = demo_toast_data();
        let mut presenter = toast::ToastPresenter::default();
        presenter.present(data.clone(), 1, now);
        Self {
            presenter,
            presence: toast::ToastPresence::visible(now),
            data,
            version: 1,
        }
    }
}

struct OsdDemo {
    presenter: osd::OsdPresenter,
    presence: osd::Presence,
    notice: Option<osd::OsdNotice>,
    cycle: usize,
}

impl Default for OsdDemo {
    fn default() -> Self {
        Self {
            presenter: osd::OsdPresenter::default(),
            presence: osd::Presence::entering(Instant::now()),
            notice: None,
            cycle: 0,
        }
    }
}

const GALAXY_PNG: &[u8] = include_bytes!("../../docs/mocks/kit/galaxy.png");

fn galaxy_background() -> std::sync::Arc<RenderImage> {
    let decoded = image::load_from_memory(GALAXY_PNG).unwrap_or_else(|_| {
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            1280,
            720,
            image::Rgba([7, 11, 24, 255]),
        ))
    });
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut pixels = rgba.into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let bgra = image::RgbaImage::from_raw(width, height, pixels)
        .unwrap_or_else(|| image::RgbaImage::new(width, height));
    std::sync::Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]))
}

fn galaxy_backdrop(
    image: std::sync::Arc<RenderImage>,
    start: Instant,
    animated: bool,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let _ = window.paint_image(bounds, bounds, Corners::default(), image.clone(), 0, false);
            if !animated {
                return;
            }
            let elapsed = Instant::now().duration_since(start).as_secs_f32();
            let glows = [
                (
                    [
                        0.5 + 0.34 * (elapsed * 0.23).sin(),
                        0.46 + 0.26 * (elapsed * 0.17).cos(),
                    ],
                    [0.42, 0.42],
                    rgba(0x6f72e866),
                ),
                (
                    [
                        0.5 + 0.30 * (elapsed * 0.19 + 2.1).sin(),
                        0.52 + 0.28 * (elapsed * 0.13 + 1.3).cos(),
                    ],
                    [0.36, 0.36],
                    rgba(0x3cc6c866),
                ),
                (
                    [
                        0.5 + 0.26 * (elapsed * 0.29 + 4.0).sin(),
                        0.44 + 0.24 * (elapsed * 0.21 + 3.2).cos(),
                    ],
                    [0.30, 0.30],
                    rgba(0xe06cc060),
                ),
            ];
            for (center, radius, color) in glows {
                let light = Background::radial_light(color, center, radius);
                window.paint_quad(gpui::fill(bounds, light));
            }
            window.request_animation_frame();
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

struct GalleryPane {
    id: String,
    label: String,
    icon: icons::IconName,
}

struct GalleryTab {
    id: usize,
    title: String,
    panes: Vec<GalleryPane>,
}

struct Gallery {
    demo: Demo,
    sample_input: Entity<text_input::InputState>,
    focus: FocusHandle,
    scroll: controls::PageScroll,
    dump: Option<SyncSender<serde_json::Value>>,
    preferences: Preferences,
    tokens: Tokens,
    pinned: bool,
    count: usize,
    tabs: Vec<GalleryTab>,
    active_tab: usize,
    tab_active_pane: usize,
    grouped_reveal: tab::GroupedTabReveal,
    next_tab_id: usize,
    panel_renderer: Rc<RefCell<panel::PanelRenderer>>,
    osd_renderers: RefCell<Vec<osd::PillRenderer>>,
    toast_renderer: Rc<RefCell<toast::ToastRenderer>>,
    toast_demo: RefCell<ToastDemo>,
    osd_demo: RefCell<OsdDemo>,
    galaxy: std::sync::Arc<RenderImage>,
    animation_start: Instant,
    calendar: calendar::CalendarState,
    wallpaper: std::sync::Arc<RenderImage>,
}

fn synthetic_wallpaper() -> std::sync::Arc<RenderImage> {
    let (width, height) = (32_u32, 32_u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let blue = 170 + ((x + y) % 48) as u8;
            let green = 135 + ((x * 2 + y) % 56) as u8;
            let red = 105 + ((x + y * 2) % 64) as u8;
            pixels.extend_from_slice(&[blue, green, red, 255]);
        }
    }
    let image = image::RgbaImage::from_raw(width, height, pixels)
        .unwrap_or_else(|| image::RgbaImage::new(width, height));
    std::sync::Arc::new(RenderImage::new(vec![image::Frame::new(image)]))
}

fn default_tabs() -> Vec<GalleryTab> {
    vec![
        GalleryTab {
            id: 0,
            title: "Overview".into(),
            panes: Vec::new(),
        },
        GalleryTab {
            id: 1,
            title: "Terminal — zsh".into(),
            panes: vec![
                GalleryPane {
                    id: "zsh".into(),
                    label: "Terminal".into(),
                    icon: icons::IconName::Monitor,
                },
                GalleryPane {
                    id: "build".into(),
                    label: "Build output".into(),
                    icon: icons::IconName::Activity,
                },
            ],
        },
        GalleryTab {
            id: 2,
            title: "Notes".into(),
            panes: Vec::new(),
        },
    ]
}

fn close_gallery_tab(
    tabs: &mut Vec<GalleryTab>,
    active_tab: &mut usize,
    tab_active_pane: &mut usize,
    tab_id: usize,
) -> bool {
    let current_len = tabs.len();
    let Some(index) = tabs.iter().position(|tab| tab.id == tab_id) else {
        return false;
    };
    if current_len <= 1 {
        return false;
    }
    tabs.remove(index);
    *active_tab =
        meniscus_ui::core::patterns::neighbor_after_close(current_len, index).unwrap_or(0);
    *tab_active_pane = 0;
    true
}

fn close_gallery_pane(
    tabs: &mut Vec<GalleryTab>,
    active_tab: &mut usize,
    tab_active_pane: &mut usize,
    tab_id: usize,
    pane_id: &str,
) -> bool {
    let Some(tab_index) = tabs.iter().position(|tab| tab.id == tab_id) else {
        return false;
    };
    let Some(pane_index) = tabs[tab_index]
        .panes
        .iter()
        .position(|pane| pane.id == pane_id)
    else {
        return false;
    };
    if tabs[tab_index].panes.len() <= 1 && tabs.len() <= 1 {
        return false;
    }
    tabs[tab_index].panes.remove(pane_index);
    if tabs[tab_index].panes.len() == 1 {
        let remaining = tabs[tab_index].panes.remove(0);
        tabs[tab_index].title = remaining.label;
    } else if tabs[tab_index].panes.is_empty() {
        let current_len = tabs.len();
        if current_len <= 1 {
            return false;
        }
        tabs.remove(tab_index);
        *active_tab =
            meniscus_ui::core::patterns::neighbor_after_close(current_len, tab_index).unwrap_or(0);
        *tab_active_pane = 0;
        return true;
    }
    let max_pane = tabs
        .get(*active_tab)
        .map_or(0, |tab| tab.panes.len().saturating_sub(1));
    *tab_active_pane = (*tab_active_pane).min(max_pane);
    true
}

fn row() -> Div {
    div().flex().items_center().gap_3().flex_wrap()
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let probe = Probe::new(self.dump.is_some());
        let tokens = &self.tokens;
        let (frost, ink, secondary) = materials::frost_palette(tokens);
        let mut nav = controls::segmented("navigation", tokens);
        for page in Page::ALL {
            nav = nav.with_choice(
                page.label(),
                page.label(),
                self.demo.page == page,
                cx.listener(move |this, _, window, cx| {
                    this.demo.page = page;
                    restore_focus_after_render(window, &this.focus);
                    cx.notify();
                }),
            );
        }
        let examples = match self.demo.page {
            Page::Buttons => self.buttons(&probe, tokens, cx),
            Page::Inputs => self.inputs(&probe, tokens, window, cx),
            Page::Materials => self.materials(&probe, tokens, cx),
            Page::Type => self.typography(&probe, tokens, cx),
            Page::Tabs => self.tabs_page(&probe, tokens, window, cx),
            Page::Overlays => self.overlays_page(&probe, tokens, window, cx),
            Page::Panels => self.panels_page(&probe, tokens, cx),
        };
        let mut options = probe
            .group(div(), &["motion", "contrast", "transparency"])
            .flex()
            .flex_col()
            .gap_2();
        for (id, label, field) in [
            (
                "motion",
                "Reduce motion",
                (|p: &mut Preferences| &mut p.reduced_motion) as fn(&mut Preferences) -> &mut bool,
            ),
            ("contrast", "High contrast", |p: &mut Preferences| {
                &mut p.high_contrast
            }),
            (
                "transparency",
                "Reduce transparency",
                |p: &mut Preferences| &mut p.reduced_transparency,
            ),
        ] {
            let toggle = toggle::row(id, label, *field(&mut self.preferences), tokens).on_click(
                cx.listener(move |this, _, _, cx| {
                    let value = field(&mut this.preferences);
                    *value = !*value;
                    this.tokens.set_preferences(this.preferences);
                    cx.notify();
                }),
            );
            options = options.child(toggle);
        }
        let action = button::droplet(
            "reset",
            "Reset gallery",
            "Reset gallery",
            button::Tone::Accent,
            None,
            true,
            tokens,
            cx.listener(|this, _, window, cx| {
                this.demo = Demo::default();
                this.sample_input
                    .update(cx, |state, cx| state.set_value("", window, cx));
                this.count = 0;
                this.pinned = false;
                this.tabs = default_tabs();
                this.active_tab = 0;
                this.next_tab_id = 3;
                this.calendar = calendar::CalendarState::default();
                this.preferences = gallery_preferences();
                this.tokens.set_preferences(this.preferences);
                this.toast_demo = RefCell::new(ToastDemo::default());
                this.osd_demo = RefCell::new(OsdDemo::default());
                this.tab_active_pane = 0;
                this.grouped_reveal = tab::GroupedTabReveal::default();
                restore_focus_after_render(window, &this.focus);
                cx.notify();
            }),
        );
        let dump = self.dump.clone();
        let demo = self.demo;
        let state = (self.count, self.pinned, self.preferences);
        let boxes = probe.0.clone();
        let frame_wrap = if let (Some(tx), Some(boxes)) = (dump, boxes) {
            div()
                .w_full()
                .on_children_prepainted(move |bounds, window, _| {
                    if let [b] = bounds.as_slice() {
                        let mut layout = boxes.take();
                        layout.insert("frame", [b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into()]);
                        let (count, pinned, prefs) = state;
                        let _ = tx.try_send(serde_json::json!({
                            "page":demo.page.label(),"volume":demo.volume,"steps":demo.steps,"details":demo.details,"action":demo.action,"boxes":layout,"scale":window.scale_factor(),"count":count,"pinned":pinned,
                            "motion":prefs.reduced_motion,"transparency":prefs.reduced_transparency,"contrast":prefs.high_contrast
                        }));
                    }
                })
        } else {
            div().w_full()
        };
        let page = controls::reveal_focus(
            div()
                .id("gallery")
                .track_focus(&self.focus)
                .on_key_down(|event, window, cx| {
                    if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        cx.stop_propagation();
                    }
                })
                .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
                .size_full()
                .overflow_y_scroll(),
            &self.scroll,
            tokens,
        )
        .font(materials::ui_font(cx))
        .text_size(px(14.))
        .line_height(px(21.))
        .text_color(ink)
        .p_8()
        .child(
            frame_wrap.child(
                probe
                    .group(
                        div(),
                        &[
                            "title",
                            "navigation",
                            "caption",
                            "examples",
                            "paper",
                            "actions",
                        ],
                    )
                    .mx_auto()
                    .max_w(px(640.))
                    .flex()
                    .flex_col()
                    .gap_5()
                    .bg(frost)
                    .rounded_xl()
                    .p_6()
                    .child(
                        div()
                            .text_size(px(26.))
                            .line_height(px(39.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Meniscus Gallery"),
                    )
                    .child(nav.finish().w_full())
                    .child(div().text_color(secondary).child(self.demo.page.caption()))
                    .child(examples)
                    .child(
                        materials::paper_card(tokens)
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Appearance"))
                            .child(options),
                    )
                    .child(
                        probe
                            .group(row(), &["", "reset"])
                            .justify_between()
                            .child("Sea-glass  /  Primary action")
                            .child(action),
                    ),
            ),
        );
        let animated = self.dump.is_none() && !self.preferences.reduced_motion;
        div()
            .relative()
            .size_full()
            .child(galaxy_backdrop(
                self.galaxy.clone(),
                self.animation_start,
                animated,
            ))
            .child(page)
    }
}

fn main() {
    let (families, font_files) = fonts::FontPreferences::default().resolve_fontconfig_with_files();
    gpui_platform::application()
        .with_assets(icons::Assets)
        .run(move |cx| {
            let text_system = std::sync::Arc::clone(cx.text_system());
            let installed = text_system.all_font_names();
            let font_file = fonts::resolve_emoji_font_file(font_files.emoji.as_deref());
            cx.set_global(families);
            let emoji_task = cx.background_executor().spawn(async move {
                fonts::load_emoji_fallback(&text_system, &installed, font_file.as_deref());
            });
            cx.spawn(async move |cx| {
                emoji_task.await;
                cx.update(|cx| cx.refresh_windows());
            })
            .detach();
            let task = cx.open_window(WindowOptions::default(), |window, cx| {
                window.set_window_title("Meniscus Gallery");
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(window, cx);
                    let sample_input = cx.new(|cx| {
                        let defaults = Tokens::default();
                        let mut state = text_input::InputState::new(window, cx)
                            .cursor_color(defaults.controls.text_cursor)
                            .placeholder_color(defaults.colors.ink_3);
                        state.set_placeholder("Type a sample for the Type page", window, cx);
                        state
                    });
                    Gallery {
                        demo: Demo::default(),
                        sample_input,
                        focus,
                        scroll: controls::PageScroll::default(),
                        dump: dump_channel(),
                        preferences: gallery_preferences(),
                        tokens: gallery_tokens(),
                        pinned: false,
                        count: 0,
                        tabs: default_tabs(),
                        active_tab: 0,
                        next_tab_id: 3,
                        panel_renderer: Rc::new(RefCell::new(panel::PanelRenderer::new())),
                        osd_renderers: RefCell::new(vec![
                            osd::PillRenderer::new(),
                            osd::PillRenderer::new(),
                            osd::PillRenderer::new(),
                        ]),
                        toast_renderer: Rc::new(RefCell::new(toast::ToastRenderer::new())),
                        toast_demo: RefCell::new(ToastDemo::default()),
                        osd_demo: RefCell::new(OsdDemo::default()),
                        galaxy: galaxy_background(),
                        animation_start: Instant::now(),
                        tab_active_pane: 0,
                        grouped_reveal: tab::GroupedTabReveal::default(),
                        calendar: calendar::CalendarState::default(),
                        wallpaper: synthetic_wallpaper(),
                    }
                })
            });
            cx.spawn(async move |_| {
                if let Err(error) = task.await {
                    eprintln!("Cannot open the gallery: {error}");
                    std::process::exit(1);
                }
            })
            .detach();
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::{
        Tokens, close_gallery_pane, close_gallery_tab, default_tabs, pages::rounded_pebble_style,
        pebble,
    };

    #[test]
    fn test_gallery_shortcut_tiles_use_rounded_pebble_shape() {
        let tokens = Tokens::default();
        let style = rounded_pebble_style();
        assert_eq!(style.shape, pebble::Shape::Rounded);
        assert_eq!(style.shape.radius(&tokens), tokens.radii.button);
        assert_ne!(
            style.shape.radius(&tokens),
            pebble::Shape::Capsule.radius(&tokens)
        );
    }

    #[test]
    fn test_gallery_closing_overview_removes_only_overview() {
        let mut tabs = default_tabs();
        let (mut active, mut pane) = (0, 0);
        assert!(close_gallery_tab(&mut tabs, &mut active, &mut pane, 0));
        assert_eq!(
            tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!((active, pane), (0, 0));
        assert!(!tabs[0].panes.is_empty(), "the group must keep its panes");
    }

    #[test]
    fn test_gallery_closing_pane_keeps_group_and_converts_last_pane() {
        let mut tabs = default_tabs();
        let (mut active, mut pane) = (1, 1);
        assert!(close_gallery_pane(
            &mut tabs,
            &mut active,
            &mut pane,
            1,
            "build"
        ));
        assert_eq!(
            tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(tabs[1].panes.is_empty());
        assert_eq!(tabs[1].title, "Terminal");
        assert_eq!((active, pane), (1, 0));
        assert!(!close_gallery_pane(
            &mut tabs,
            &mut active,
            &mut pane,
            1,
            "missing"
        ));
    }

    #[test]
    fn test_gallery_closing_group_removes_only_group() {
        let mut tabs = default_tabs();
        let (mut active, mut pane) = (1, 0);
        assert!(close_gallery_tab(&mut tabs, &mut active, &mut pane, 1));
        assert_eq!(
            tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert_eq!((active, pane), (1, 0));
        assert_eq!(tabs[1].title, "Notes");
    }
}
