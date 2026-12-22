use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Buttons,
    Inputs,
    Materials,
    Type,
    Tabs,
}

impl Page {
    pub const ALL: [Self; 5] = [
        Self::Buttons,
        Self::Inputs,
        Self::Materials,
        Self::Type,
        Self::Tabs,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Inputs => "Inputs",
            Self::Materials => "Materials",
            Self::Type => "Type",
            Self::Tabs => "Tabs",
        }
    }
    pub fn caption(self) -> &'static str {
        match self {
            Self::Buttons => "Sea-glass pebble / Toolbar on glass",
            Self::Inputs => "Sea-glass field, liquid sliders and tide loading bar",
            Self::Materials => "Surface materials and accent colours",
            Self::Type => "System font families / Edit the sample on Inputs",
            Self::Tabs => "Coupled sea-glass tabs, panel press and isolated close",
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
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            page: Page::Buttons,
            action: "Ready",
            details: false,
            volume: 65,
            steps: 4,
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
        let mut tab_row = div().flex().items_center().gap_1().min_w_0();
        for (index, (tab_id, title, press)) in self.tabs.iter().enumerate() {
            let selected = index == self.active_tab;
            let on_close = can_close.then(|| {
                let close_handler: tab::TabCloseHandler =
                    Box::new(cx.listener(move |this, _, _, cx| {
                        let current_len = this.tabs.len();
                        if current_len <= 1 || index >= current_len {
                            return;
                        }
                        this.tabs.remove(index);
                        if let Some(next) =
                            meniscus_ui::core::patterns::neighbor_after_close(current_len, index)
                        {
                            this.active_tab = next;
                        } else {
                            this.active_tab = 0;
                        }
                        cx.notify();
                    }));
                close_handler
            });
            tab_row = tab_row.child(tab::tab_item(
                format!("demo-tab-{tab_id}"),
                title.clone(),
                tab::tab_label(title.clone()),
                selected,
                press.clone(),
                cx.listener(move |this, _, _, cx| {
                    this.active_tab = index;
                    cx.notify();
                }),
                on_close,
                format!("Close {title}"),
                tokens,
            ));
        }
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
        let strip = tab::tab_strip("gallery-tabs", tab_row, Some(add_btn), |_, _, _| {});
        let active_entry = self.tabs.get(self.active_tab).or_else(|| self.tabs.first());
        let (_, ink, secondary) = materials::frost_palette(tokens);
        let (panel_title, panel_press) = match active_entry {
            Some((_, title, press)) => (title.clone(), press.clone()),
            None => ("No tabs".to_string(), tab::TabPress::default()),
        };
        let panel_body = materials::paper_card(tokens)
            .when(self.active_tab == 0, |panel| panel.rounded_tl(px(0.)))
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
                "Press and hold a tab face to see the coupled panel press. Click × to close a tab without selecting or depressing it.",
            ));
        let panel = tab::tab_panel(panel_body, &panel_press, tokens);
        probe
            .group(
                div().flex().flex_col().gap_0().flex_shrink_0(),
                &["tab-strip", "tab-panel"],
            )
            .child(strip)
            .child(panel)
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
