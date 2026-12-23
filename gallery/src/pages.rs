use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Buttons,
    Inputs,
    Materials,
    Type,
    Tabs,
    Overlays,
    Panels,
}

impl Page {
    pub const ALL: [Self; 7] = [
        Self::Buttons,
        Self::Inputs,
        Self::Materials,
        Self::Type,
        Self::Tabs,
        Self::Overlays,
        Self::Panels,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Inputs => "Inputs",
            Self::Materials => "Materials",
            Self::Type => "Type",
            Self::Tabs => "Tabs",
            Self::Overlays => "Overlays",
            Self::Panels => "Panels",
        }
    }
    pub fn caption(self) -> &'static str {
        match self {
            Self::Buttons => "Sea-glass pebble / Toolbar on glass",
            Self::Inputs => "Sea-glass field, liquid sliders and tide loading bar",
            Self::Materials => "Surface materials and accent colours",
            Self::Type => "System font families / Edit the sample on Inputs",
            Self::Tabs => "Unified folder tab sheet with shared press physics and isolated close",
            Self::Overlays => "Icons, OSD, tooltip, toast, dock tile and anchored panel regions",
            Self::Panels => "Frosted emerging panels, panel press physics and selectable rows",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Demo {
    pub page: Page,
    pub action: &'static str,
    pub details: bool,
    pub volume: u8,
    pub steps: u8,
    pub panel_emerge: u8,
    pub panel_pings: usize,
    pub osd_notices: usize,
    pub overlay_note: &'static str,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            page: Page::Buttons,
            action: "Ready",
            details: false,
            volume: 65,
            steps: 4,
            panel_emerge: 100,
            panel_pings: 0,
            osd_notices: 0,
            overlay_note: "Overlay ready",
        }
    }
}

fn stack() -> Div {
    div().flex().flex_col().gap_3().flex_shrink_0()
}

impl Gallery {
    pub(super) fn buttons(&self, probe: &Probe, tokens: &Tokens, cx: &mut Context<Self>) -> Div {
        let toolbar = probe
            .group(row(), &["add", "pin", "close", "", "count"])
            .rounded_lg()
            .p_3()
            .bg(materials::bar_background(tokens))
            .text_color(materials::bar_inks(tokens).0)
            .child(pebble::button(
                "add",
                "Add a tab",
                "+ New tab",
                None,
                true,
                tokens,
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
                tokens,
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
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.count = this.count.saturating_sub(1);
                    cx.notify();
                }),
            ))
            .child(div().flex_1())
            .child(format!("Tabs {}", self.count));
        let mut actions = row();
        for (label, tone) in [
            ("Preview", controls::Tone::Neutral),
            ("Apply", controls::Tone::Accent),
            ("Remove", controls::Tone::Danger),
        ] {
            actions = actions.child(
                controls::droplet_button(label, label, tone, tokens)
                    .aria_label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.demo.action = label;
                        cx.notify();
                    })),
            );
        }
        let details = pebble::button(
            "details",
            "Show details",
            "Show details",
            Some(self.demo.details),
            true,
            tokens,
            cx.listener(|this, _, _, cx| {
                this.demo.details = !this.demo.details;
                cx.notify();
            }),
        );
        probe
            .group(stack(), &["toolbar", "droplets", "ghost"])
            .child(toolbar)
            .child(
                row()
                    .justify_between()
                    .child(actions)
                    .child(self.demo.action),
            )
            .child(
                row()
                    .justify_between()
                    .child(details)
                    .child(if self.demo.details {
                        "Optical sea-glass"
                    } else {
                        "Clear until hover"
                    }),
            )
    }

    pub(super) fn inputs(
        &self,
        probe: &Probe,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let focused = self
            .sample_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let field = controls::field("sample-input".into(), focused, tokens)
            .w_full()
            .h(px(34.))
            .flex()
            .items_center()
            .role(Role::TextInput)
            .aria_label("Sample text")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.sample_input
                        .update(cx, |state, cx| state.focus(window, cx));
                    cx.notify();
                }),
            )
            .child(
                text_input::Input::new(&self.sample_input)
                    .appearance(false)
                    .w_full(),
            );
        let entity = cx.weak_entity();
        let volume = controls::slider(
            "volume",
            "Volume",
            Some(self.demo.volume),
            move |value, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.demo.volume = value;
                    cx.notify();
                });
            },
            tokens,
        );
        let entity = cx.weak_entity();
        let steps = controls::ranged_slider(
            "steps",
            "Steps",
            Some(self.demo.steps),
            1..=8,
            move |value, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.demo.steps = value;
                    cx.notify();
                });
            },
            tokens,
        );
        probe
            .group(
                stack(),
                &[
                    "field",
                    "volume-well",
                    "volume-level",
                    "tide-loading",
                    "steps-well",
                ],
            )
            .child(field)
            .child(
                controls::level_well("volume-well", tokens)
                    .child(
                        row()
                            .justify_between()
                            .child("Volume")
                            .child(format!("{}%", self.demo.volume)),
                    )
                    .child(volume),
            )
            .child(controls::level_indicator(self.demo.volume, tokens))
            .child(controls::loading_bar("tide-loading", tokens))
            .child(
                controls::level_well("steps-well", tokens)
                    .child(
                        row()
                            .justify_between()
                            .child("Steps")
                            .child(format!("{} / 8", self.demo.steps)),
                    )
                    .child(steps),
            )
    }

    pub(super) fn materials(&self, probe: &Probe, tokens: &Tokens, cx: &mut Context<Self>) -> Div {
        let (frost, ink, _) = materials::frost_palette(tokens);
        let (dark, light) = materials::dark_frost_palette(tokens);
        let surface = |name: &'static str, fill: Rgba, text: Rgba| {
            div()
                .bg(fill)
                .text_color(text)
                .rounded_lg()
                .p_3()
                .child(name)
        };
        let mut colors = probe
            .group(
                row(),
                &["", "accent-ocean", "accent-forest", "accent-berry"],
            )
            .child("Accent");
        for (label, accent) in [
            ("Ocean", Color::from_rgb(53, 132, 228)),
            ("Forest", Color::from_rgb(33, 132, 85)),
            ("Berry", Color::from_rgb(172, 55, 107)),
        ] {
            let selected = self.preferences.accent.unwrap_or(tokens.accent) == accent;
            let swatch = row()
                .text_size(px(12.))
                .child(
                    div()
                        .size(px(14.))
                        .rounded_full()
                        .bg(materials::to_rgba(accent)),
                )
                .child(label);
            colors = colors.child(pebble::button(
                label,
                label,
                swatch,
                Some(selected),
                true,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.preferences.accent = Some(accent);
                    this.tokens.set_preferences(this.preferences);
                    cx.notify();
                }),
            ));
        }
        probe
            .group(
                stack(),
                &[
                    "ambient-glass",
                    "frost-sample",
                    "paper-sample",
                    "dark-frost",
                    "accent-row",
                ],
            )
            .child(surface(
                "Ambient glass",
                materials::bar_background(tokens),
                materials::bar_inks(tokens).0,
            ))
            .child(surface("Frost", frost, ink))
            .child(materials::paper_card(tokens).p_4().child("Paper"))
            .child(surface("Dark frost", dark, light))
            .child(colors)
    }

    pub(super) fn typography(&self, probe: &Probe, tokens: &Tokens, cx: &App) -> Div {
        let families = cx.global::<meniscus_ui::fonts::Families>();
        let text = self.sample_input.read(cx).value().to_string();
        let mut card = probe
            .group(
                materials::paper_card(tokens),
                &[
                    "type-interface",
                    "type-serif",
                    "type-monospace",
                    "type-emoji",
                ],
            )
            .p_4()
            .flex()
            .flex_col()
            .gap_3();
        for (role, family) in [
            ("Interface", &families.interface),
            ("Serif", &families.serif),
            ("Monospace", &families.monospace),
            ("Emoji", &families.emoji),
        ] {
            let preview = if role == "Emoji" {
                emoji_preview(family.clone()).into_any_element()
            } else {
                let sample = if text.is_empty() {
                    "The quick brown fox 0123".into()
                } else {
                    text.clone()
                };
                div()
                    .font_family(family.clone())
                    .text_size(px(17.))
                    .child(sample)
                    .into_any_element()
            };
            card = card.child(
                row()
                    .justify_between()
                    .child(format!("{role} · {family}"))
                    .child(preview),
            );
        }
        card
    }

    pub(super) fn tabs_page(&self, probe: &Probe, tokens: &Tokens, cx: &mut Context<Self>) -> Div {
        let len = self.tabs.len();
        let can_close = len > 1;
        let entries = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, (tab_id, title, _))| {
                let on_close = can_close.then(|| {
                    let close_handler: tab::TabCloseHandler =
                        Box::new(cx.listener(move |this, _, _, cx| {
                            let current_len = this.tabs.len();
                            if current_len <= 1 || index >= current_len {
                                return;
                            }
                            this.tabs.remove(index);
                            if let Some(next) = meniscus_ui::core::patterns::neighbor_after_close(
                                current_len,
                                index,
                            ) {
                                this.active_tab = next;
                            } else {
                                this.active_tab = 0;
                            }
                            cx.notify();
                        }));
                    close_handler
                });
                tab::TabFolderEntry {
                    id: format!("demo-tab-{tab_id}").into(),
                    label: title.clone().into(),
                    content: tab::tab_label(title.clone()).into_any_element(),
                    on_select: Box::new(cx.listener(move |this, _, _, cx| {
                        this.active_tab = index;
                        cx.notify();
                    })),
                    on_close,
                    close_label: format!("Close {title}").into(),
                }
            })
            .collect();
        let add_btn = pebble::button(
            "add-demo-tab",
            "Add tab",
            "+",
            None,
            true,
            tokens,
            cx.listener(|this, _, _, cx| {
                let id = this.next_tab_id;
                this.next_tab_id += 1;
                this.tabs
                    .push((id, format!("Tab {}", id + 1), tab::TabPress::default()));
                this.active_tab = this.tabs.len() - 1;
                cx.notify();
            }),
        );
        let (_, ink, secondary) = materials::frost_palette(tokens);
        let panel_title = self
            .tabs
            .get(self.active_tab)
            .or_else(|| self.tabs.first())
            .map_or_else(|| "No tabs".to_string(), |(_, title, _)| title.clone());
        let panel_body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(panel_title),
            )
            .child(div().text_color(secondary).child(
                "Press either the active tab ear or card background to move the unified folder sheet. Click × to close a tab without selecting or depressing it.",
            ));
        let folder = tab::tab_folder(
            "gallery-tabs",
            entries,
            self.active_tab,
            Some(add_btn),
            |_, _, _| {},
            panel_body,
            tokens,
        );
        probe
            .group(div().flex().flex_col().flex_shrink_0(), &["tab-folder"])
            .child(folder)
    }

    pub(super) fn overlays_page(
        &self,
        probe: &Probe,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (_, ink, secondary) = materials::frost_palette(tokens);
        let controls_row = row()
            .justify_between()
            .child(pebble::button(
                "show-osd",
                "Show OSD notice",
                format!("Show OSD ({})", self.demo.osd_notices),
                None,
                true,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.demo.osd_notices += 1;
                    this.demo.overlay_note = "OSD notice shown";
                    cx.notify();
                }),
            ))
            .child(div().text_color(secondary).child(self.demo.overlay_note));

        let icons_panel = div()
            .p_3()
            .rounded_lg()
            .bg(materials::frost_palette(tokens).0)
            .flex()
            .flex_wrap()
            .gap_2()
            .text_color(ink)
            .children(
                icons::IconName::ALL
                    .iter()
                    .map(|name| icons::sized_icon(*name, 16., ink)),
            );

        let notices = [
            osd::OsdNotice::level("Volume", self.demo.volume),
            osd::OsdNotice::message(format!("Saved · {}", self.demo.osd_notices))
                .tone(osd::OsdTone::Accent)
                .icon(Some(icons::IconName::Info)),
            osd::OsdNotice::failure("Couldn't save the document"),
        ];
        let mut renderers = self.osd_renderers.borrow_mut();
        let mut osd_row = row();
        for (index, notice) in notices.iter().enumerate() {
            let layout = osd::OsdLayout::new(notice, tokens, None, cx);
            let pose = osd::Pose {
                offset: 0.,
                opacity: 1.,
            };
            if let Some(renderer) = renderers.get_mut(index) {
                let pill = renderer.render(
                    osd::PillFrame {
                        notice,
                        layout: &layout,
                        pose,
                        backdrop: None,
                    },
                    tokens,
                    window,
                    cx,
                );
                osd_row = osd_row.child(
                    div()
                        .w(layout.surface.width)
                        .h(layout.surface.height)
                        .child(pill),
                );
            }
        }
        drop(renderers);

        let tooltip_label: SharedString = "Tooltip on dark frost".into();
        let tooltip_size = tooltip::card_size(&tooltip_label, tokens, Some(300.), cx);
        let tooltip_wrap = div().p_3().rounded_lg().bg(rgb(0xa8c0ce)).child(
            div()
                .w(tooltip_size.width)
                .h(tooltip_size.height)
                .child(tooltip::card(
                    tooltip_label,
                    tokens,
                    materials::SurfaceLight::default(),
                    cx,
                )),
        );

        let toast_data = toast::ToastData {
            app: "Editor".into(),
            summary: "Saved".into(),
            body: "All changes were written to disk. The previous revision remains available."
                .into(),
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
        };
        let toast_height = toast::toast_height(&toast_data, tokens);
        let weak_open = cx.weak_entity();
        let weak_action = cx.weak_entity();
        let weak_dismiss = cx.weak_entity();
        let toast_card = toast::toast_card(
            &toast_data,
            tokens,
            cx,
            move |_, cx| {
                let _ = weak_open.update(cx, |this, cx| {
                    this.demo.overlay_note = "Toast opened";
                    cx.notify();
                });
            },
            move |key, _, cx| {
                let _ = weak_action.update(cx, |this, cx| {
                    this.demo.overlay_note = if key == "later" {
                        "Toast: later"
                    } else {
                        "Toast action"
                    };
                    cx.notify();
                });
            },
            move |_, cx| {
                let _ = weak_dismiss.update(cx, |this, cx| {
                    this.demo.overlay_note = "Toast dismissed";
                    cx.notify();
                });
            },
        );
        let toast_wrap = div()
            .w(px(toast::TOAST_WIDTH))
            .h(px(toast_height))
            .rounded(px(tokens.radii.container))
            .bg(materials::frost_palette(tokens).0)
            .child(toast_card);

        let dock_row = div()
            .p_2()
            .rounded(px(tokens.radii.container))
            .bg(materials::resolve_style(
                meniscus_ui::theme::ControlState::Resting,
                meniscus_ui::theme::MaterialType::Utility,
                tokens,
            )
            .0)
            .flex()
            .items_center()
            .gap_2()
            .child(
                dock::DockTile::new(
                    "dock-studio",
                    "Studio",
                    dock::DockIcon::Icon(icons::IconName::Monitor),
                )
                .tooltip("Studio · running")
                .running(true)
                .active(true)
                .render(tokens),
            )
            .child(
                dock::DockTile::new(
                    "dock-palette",
                    "Palette",
                    dock::DockIcon::Icon(icons::IconName::Palette),
                )
                .tooltip("Palette")
                .running(false)
                .render(tokens),
            );

        let output = size(px(560.), px(160.));
        let button = Bounds::new(point(px(240.), px(12.)), size(px(80.), px(24.)));
        let desired = size(px(340.), px(96.));
        let placement =
            panel::PopoverPlacement::new(button, output, desired, panel::shadow_room(tokens));
        let base_request = panel::PanelRequest::from_placement(
            &placement,
            button,
            output,
            f32::from(self.demo.panel_emerge) / 100.,
            tokens.preferences().reduced_motion,
        );
        let surface = placement.surface;
        let request = base_request.with_backdrop(Some(panel::RefractionBackdrop {
            wallpaper: self.wallpaper.clone(),
            wallpaper_size: [32, 32],
            fit: meniscus_ui::theme::WallpaperFit::Fill,
            output: [
                f32::from(output.width) as i32,
                f32::from(output.height) as i32,
            ],
            surface: meniscus_ui::theme::Area::new(
                f32::from(surface.left()) as i32,
                f32::from(surface.top()) as i32,
                f32::from(surface.size.width) as i32,
                f32::from(surface.size.height) as i32,
            ),
            sample: meniscus_ui::theme::Area::new(
                0,
                0,
                f32::from(output.width) as i32,
                f32::from(output.height) as i32,
            ),
            occlusions: Vec::new(),
        }));
        let visuals = panel::resolve_panel(&request, tokens);
        let region_text = format!(
            "surface {}×{} · blur {}×{} · input {}×{}",
            f32::from(visuals.regions.surface.size.width) as i32,
            f32::from(visuals.regions.surface.size.height) as i32,
            f32::from(visuals.regions.blur.size.width) as i32,
            f32::from(visuals.regions.blur.size.height) as i32,
            f32::from(visuals.regions.input.size.width) as i32,
            f32::from(visuals.regions.input.size.height) as i32,
        );
        let content = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Anchored frost panel"),
            )
            .child(
                div()
                    .text_color(secondary)
                    .text_size(px(11.))
                    .child(region_text),
            );
        let rendered = self
            .panel_renderer
            .clone()
            .borrow_mut()
            .render(&visuals, tokens, window, content, cx);
        let panel_stage = div()
            .relative()
            .w(output.width)
            .h(output.height)
            .rounded_xl()
            .bg(rgb(0xa8c0ce))
            .child(
                div()
                    .absolute()
                    .left(visuals.surface.left())
                    .top(visuals.surface.top())
                    .child(rendered),
            );

        let today =
            calendar::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap_or(calendar::NaiveDate::MIN);
        let agenda = calendar::AgendaState::Ready(vec![
            calendar::CalendarEvent {
                title: "Harbour planning".into(),
                uid: "harbour".into(),
                start: "2026-12-22 09:00".into(),
                all_day: false,
            },
            calendar::CalendarEvent {
                title: "Winter holiday".into(),
                uid: "holiday".into(),
                start: "2026-12-25".into(),
                all_day: true,
            },
        ]);
        let calendar_entity = cx.weak_entity();
        let calendar_page = calendar::calendar_page(
            &self.calendar,
            today,
            &agenda,
            tokens,
            move |months, _window, cx| {
                let _ = calendar_entity.update(cx, |this, cx| {
                    this.calendar.move_month(months, today);
                    cx.notify();
                });
            },
        );
        let calendar_wrap = div()
            .w_full()
            .h(px(420.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(calendar_page);

        probe
            .group(
                stack(),
                &[
                    "overlay-controls",
                    "overlay-icons",
                    "overlay-osd",
                    "overlay-tooltip",
                    "overlay-toast",
                    "overlay-dock",
                    "overlay-panel",
                    "overlay-calendar",
                ],
            )
            .child(controls_row)
            .child(icons_panel)
            .child(osd_row)
            .child(tooltip_wrap)
            .child(toast_wrap)
            .child(dock_row)
            .child(panel_stage)
            .child(calendar_wrap)
    }

    pub(super) fn panels_page(
        &self,
        probe: &Probe,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Div {
        let (_, ink, secondary) = materials::frost_palette(tokens);
        let emerge_btn = pebble::button(
            "panel-emerge",
            "Toggle frost emerge",
            format!("Emerge {}%", self.demo.panel_emerge),
            Some(self.demo.panel_emerge < 100),
            true,
            tokens,
            cx.listener(|this, _, _, cx| {
                this.demo.panel_emerge = if this.demo.panel_emerge == 100 {
                    55
                } else {
                    100
                };
                cx.notify();
            }),
        );
        let controls_row = row()
            .justify_between()
            .child(emerge_btn)
            .child(format!("Inner pings: {}", self.demo.panel_pings));

        let state_entries = [
            ("Resting", meniscus_ui::theme::ControlState::Resting, false),
            ("Hovered", meniscus_ui::theme::ControlState::Hovered, false),
            ("Selected", meniscus_ui::theme::ControlState::Selected, true),
            ("Focused", meniscus_ui::theme::ControlState::Focused, false),
            ("Pressed", meniscus_ui::theme::ControlState::Pressed, false),
            ("Disabled", meniscus_ui::theme::ControlState::Disabled, true),
        ];
        let mut state_rows = div().flex().flex_wrap().gap_1();
        for (label, state, disabled) in state_entries {
            let selected = state == meniscus_ui::theme::ControlState::Selected;
            let mut item = row_component::Row::new(format!("row-{}", label.to_lowercase()), label)
                .state(state)
                .disabled(disabled)
                .focusable(false)
                .role(Role::ListBoxOption)
                .aria_label(label)
                .aria_selected(selected)
                .leading_icon(if selected {
                    icons::IconName::Volume2
                } else {
                    icons::IconName::Volume
                });
            if selected {
                item = item.trailing_label("Default");
            }
            state_rows = state_rows.child(div().w(px(172.)).child(item.build(tokens)));
        }

        let ping_btn = pebble::button(
            "panel-ping",
            "Ping inner button",
            "Ping",
            None,
            true,
            tokens,
            cx.listener(|this, _, _, cx| {
                this.demo.panel_pings += 1;
                cx.notify();
            }),
        );
        let inner = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink)
                            .child("Selectable row states"),
                    )
                    .child(div().text_color(secondary).child("Press empty space")),
            )
            .child(state_rows)
            .child(
                row()
                    .justify_between()
                    .child(div().text_color(secondary).child("Isolated inner control"))
                    .child(ping_btn),
            );
        let stage = div()
            .rounded_xl()
            .p_4()
            .bg(rgb(0xa8c0ce))
            .child(panel::pressable_frost_panel(
                "demo-frost-panel",
                f32::from(self.demo.panel_emerge) / 100.,
                inner,
                tokens,
            ));
        probe
            .group(stack(), &["panel-controls", "panel-stage"])
            .child(controls_row)
            .child(stage)
    }
}

// The renderer only detects NotoColorEmoji automatically. This specimen
// contains only emoji, so request colour strikes for every shaped glyph.
fn emoji_preview(family: String) -> impl IntoElement {
    const SAMPLE: &str = "🌊🌙🌿🎨";
    div()
        .id("emoji-preview")
        .role(Role::Image)
        .aria_label("Wave, moon, herb and palette")
        .child(
            canvas(
                move |_, window, _| {
                    let mut run = window.text_style().to_run(SAMPLE.len());
                    run.font = font(family.clone());
                    window
                        .text_system()
                        .layout_line(SAMPLE, px(18.), &[run], None)
                },
                |bounds, line, window, _| {
                    let baseline =
                        (bounds.size.height - line.ascent - line.descent) / 2. + line.ascent;
                    for run in &line.runs {
                        for glyph in &run.glyphs {
                            let at = bounds.origin + glyph.position + point(px(0.), baseline);
                            if let Err(error) =
                                window.paint_emoji(at, run.font_id, glyph.id, line.font_size)
                            {
                                eprintln!("Cannot paint the configured emoji sample: {error}");
                            }
                        }
                    }
                },
            )
            .w(px(104.))
            .h(px(21.)),
        )
}
