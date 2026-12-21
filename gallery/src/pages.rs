use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Buttons,
    Inputs,
    Materials,
    Type,
}

impl Page {
    pub const ALL: [Self; 4] = [Self::Buttons, Self::Inputs, Self::Materials, Self::Type];
    pub fn label(self) -> &'static str {
        match self {
            Self::Buttons => "Buttons",
            Self::Inputs => "Inputs",
            Self::Materials => "Materials",
            Self::Type => "Type",
        }
    }
    pub fn caption(self) -> &'static str {
        match self {
            Self::Buttons => "Sea-glass pebble / Toolbar on glass",
            Self::Inputs => "Fields, sliders and a live level indicator",
            Self::Materials => "Surface materials and accent colours",
            Self::Type => "System font families / Edit the sample on Inputs",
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
        let state = if self.demo.details {
            ControlState::Selected
        } else {
            ControlState::Resting
        };
        let ghost = controls::projective_ghost("details", tokens, state)
            .role(Role::Button)
            .aria_label("Show details")
            .aria_toggled(controls::toggled(self.demo.details))
            .child("Show details")
            .on_click(cx.listener(|this, _, _, cx| {
                this.demo.details = !this.demo.details;
                cx.notify();
            }));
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
                    .child(controls::projective_press(ghost, tokens))
                    .child(if self.demo.details {
                        "Clear until hover"
                    } else {
                        "Ghost button"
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
        let display = if self.sample.is_empty() {
            "Type a sample for the Type page".to_string()
        } else {
            self.sample.clone()
        };
        let field = controls::field("sample-input".into(), focused, tokens)
            .w_full()
            .h(px(34.))
            .flex()
            .items_center()
            .track_focus(&self.sample_focus)
            .child(div().w_full().child(display));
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
                &["field", "volume-well", "volume-level", "steps-well"],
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
            let state = if selected {
                ControlState::Selected
            } else {
                ControlState::Resting
            };
            let button = materials::projective_control(label, tokens, state)
                .role(Role::Button)
                .aria_label(label)
                .aria_toggled(controls::toggled(selected))
                .child(
                    row()
                        .child(
                            div()
                                .size(px(14.))
                                .rounded_full()
                                .bg(materials::to_rgba(accent)),
                        )
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.preferences.accent = Some(accent);
                    cx.notify();
                }));
            colors = colors.child(controls::projective_press(button, tokens));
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
