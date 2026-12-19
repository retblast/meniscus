//! Run with cargo run --locked -p meniscus-ui --example gallery.
use gpui_kit::{prelude::*, *};
use meniscus_ui::{
    controls, materials, pebble,
    theme::{Preferences, Tokens},
};

use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::mpsc::SyncSender};

type Boxes = BTreeMap<&'static str, [f32; 4]>;

#[derive(Clone, Default)]
struct Probe(Rc<RefCell<Boxes>>);

impl Probe {
    fn group(&self, node: Div, names: &'static [&'static str]) -> Div {
        let boxes = self.0.clone();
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

struct Gallery {
    focus: FocusHandle,
    dump: Option<SyncSender<serde_json::Value>>,
    preferences: Preferences,
    pinned: bool,
    count: usize,
}

fn row() -> Div {
    div().flex().items_center().gap_3().flex_wrap()
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let probe = Probe::default();
        let mut tokens = Tokens::default();
        tokens.set_preferences(self.preferences);
        let (frost, ink, secondary) = materials::frost_palette(&tokens);
        let toolbar = probe
            .group(row(), &["add", "pin", "close", "", "count"])
            .rounded_lg()
            .p_3()
            .bg(materials::bar_background(&tokens))
            .text_color(materials::bar_inks(&tokens).0)
            .child(pebble::button(
                "add",
                "Add a tab",
                "+ New tab",
                None,
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.count += 1;
                    cx.notify();
                }),
            ))
            .child(pebble::button(
                "pin",
                "Pin tab",
                "Pin",
                Some(self.pinned),
                true,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.pinned = !this.pinned;
                    cx.notify();
                }),
            ))
            .child(pebble::button(
                "close",
                "Close tab",
                "Close",
                None,
                self.count > 0,
                &tokens,
                cx.listener(|this, _, _, cx| {
                    this.count = this.count.saturating_sub(1);
                    cx.notify();
                }),
            ))
            .child(div().flex_1())
            .child(format!("Tabs {}", self.count));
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
            let toggle =
                controls::projective_toggle(id, label, *field(&mut self.preferences), &tokens)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let value = field(&mut this.preferences);
                        *value = !*value;
                        cx.notify();
                    }));
            options = options.child(controls::projective_press(toggle, &tokens));
        }
        let action =
            controls::droplet_button("reset", "Reset gallery", controls::Tone::Accent, &tokens)
                .aria_label("Reset gallery")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.count = 0;
                    this.pinned = false;
                    this.preferences = Preferences::default();
                    cx.notify();
                }));
        let dump = self.dump.clone();
        let state = (self.count, self.pinned, self.preferences);
        let boxes = probe.0.clone();
        div().on_children_prepainted(move |bounds, window, _| {
            if let Some(tx) = &dump && let [b] = bounds.as_slice() {
                let mut layout = boxes.take();
                layout.insert("frame", [b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into()]);
                let (count, pinned, prefs) = state;
                let _ = tx.try_send(serde_json::json!({
                    "boxes":layout,"scale":window.scale_factor(),"count":count,"pinned":pinned,
                    "motion":prefs.reduced_motion,"transparency":prefs.reduced_transparency,"contrast":prefs.high_contrast
                }));
            }
        })
            .id("gallery").track_focus(&self.focus)
            .on_key_down(|event,window,cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                    cx.stop_propagation();
                }
            })
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(0xc8dce6))
            .font(materials::ui_font(cx))
            .text_size(px(14.))
            .line_height(px(21.))
            .text_color(ink)
            .p_8()
            .child(
                probe.group(div(), &["title","caption","toolbar","paper","actions"])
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
                            .child("Meniscus"),
                    )
                    .child(
                        div()
                            .text_color(secondary)
                            .child("River pebble  /  Toolbar on glass"),
                    )
                    .child(toolbar)
                    .child(
                        materials::paper_card(&tokens)
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Appearance"))
                            .child(options),
                    )
                    .child(
                        probe.group(row(), &["","reset"])
                            .justify_between()
                            .child("Droplet  /  Primary action")
                            .child(action),
                    ),
            )
    }
}

fn main() {
    let families = meniscus_ui::fonts::FontPreferences::default().resolve_fontconfig();
    gpui_kit::application().run(move |cx| {
        cx.set_global(families);
        gpui_kit::init(cx);
        if let Err(error) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            window.set_window_title("Meniscus Gallery");
            cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                Gallery {
                    focus,
                    dump: dump_channel(),
                    preferences: Preferences::default(),
                    pinned: false,
                    count: 0,
                }
            })
        }) {
            eprintln!("Cannot open the gallery: {error}");
            std::process::exit(1);
        }
        cx.activate(true);
    });
}
