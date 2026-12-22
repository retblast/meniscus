use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Buttons,
    Inputs,
    Materials,
    Type,
    Tabs,
    Panels,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Buttons,
        Self::Inputs,
        Self::Materials,
        Self::Type,
        Self::Tabs,
        Self::Panels,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Inputs => "Inputs",
            Self::Materials => "Materials",
            Self::Type => "Type",
            Self::Tabs => "Tabs",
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
    pub audio_output: usize,
    pub panel_pings: usize,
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
            audio_output: 0,
            panel_pings: 0,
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
        let focused = self.sample_focus.is_focused(window);
        let (_, ink, secondary) = materials::frost_palette(tokens);
        let empty = self.sample.is_empty();
        let display = if empty {
            "Type a sample for the Type page".to_string()
        } else {
            self.sample.clone()
        };
        let make_cursor = || {
            div()
                .w(px(2.))
                .h(px(16.))
                .rounded_full()
                .flex_shrink_0()
                .bg(materials::to_rgba(tokens.accent))
        };
        let field_content = div()
            .w_full()
            .flex()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .when(focused && empty, |row| row.child(make_cursor()))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(if empty { secondary } else { ink })
                    .child(display),
            )
            .when(focused && !empty, |row| row.child(make_cursor()));
        let field = controls::field("sample-input".into(), focused, tokens)
            .w_full()
            .h(px(34.))
            .flex()
            .items_center()
            .focusable()
            .tab_index(0)
            .role(Role::TextInput)
            .aria_label("Sample text")
            .track_focus(&self.sample_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.sample_focus.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "backspace" => {
                        this.sample.pop();
                        cx.notify();
                        cx.stop_propagation();
                    }
                    "escape" | "tab" => {}
                    _ => {
                        let mods = &event.keystroke.modifiers;
                        if !mods.control
                            && !mods.alt
                            && !mods.platform
                            && let Some(ch) = &event.keystroke.key_char
                            && !ch.is_empty()
                            && !ch.chars().any(char::is_control)
                        {
                            this.sample.push_str(ch);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }
                }
            }))
            .child(field_content);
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
        let text = self.sample.clone();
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

        let mut rows = div().flex().flex_col().gap_1();
        for (index, label) in ["Studio Headphones", "Built-in Speakers"]
            .into_iter()
            .enumerate()
        {
            let selected = self.demo.audio_output == index;
            let state = if selected {
                meniscus_ui::theme::ControlState::Selected
            } else {
                meniscus_ui::theme::ControlState::Resting
            };
            rows = rows.child(controls::maybe_projective_press(
                controls::projective_ghost(format!("panel-audio-{index}"), tokens, state)
                    .w_full()
                    .gap_2()
                    .aria_toggled(controls::toggled(selected))
                    .aria_label(label)
                    .child(controls::press_content(
                        div().flex_1().min_w(px(0.)).truncate().child(label),
                        tokens,
                    ))
                    .children(selected.then_some("Default"))
                    .when(!selected, |button| {
                        button.on_click(cx.listener(move |this, _, _, cx| {
                            this.demo.audio_output = index;
                            cx.notify();
                        }))
                    }),
                tokens,
                !selected,
            ));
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
                            .child("Audio output"),
                    )
                    .child(div().text_color(secondary).child("Press empty space")),
            )
            .child(rows)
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
