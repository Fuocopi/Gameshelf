pub mod default_art;
pub mod details;
pub mod intro;
pub mod keyboard;
pub mod launch;
pub mod now_playing;
pub mod onboarding;
pub mod prompts;
pub mod search;
pub mod shelf;
pub mod studio;
pub mod topbar;

use crate::i18n;
use crate::icons;
use crate::model::{ActiveModal, BackdropMode, ClockPosition};
use crate::patch_notes::{self, PatchBadgeKind};
use crate::state::{DialogAction, DialogKind, GameshelfApp, Message};
use crate::theme::{self, DefaultThemeBackdrop};
use crate::updater;
use iced::widget::{button, canvas, column, container, image, mouse_area, row, stack, svg, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};
use std::time::Duration;

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    if app.sleeping {
        return container(Space::with_width(0))
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let preset = app.config.appearance.accent;
    let theme_preset = app.config.appearance.theme_preset;
    let lang = app.config.language;

    // 1. Default theme gradient + game wallpaper crossfade (no wallpaper bleed between games)
    let default_theme_bg: Element<'_, Message> = canvas(DefaultThemeBackdrop {
        preset: theme_preset,
        time: app.wave_time,
        parallax: app.carousel_visual_pos,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into();

    let backdrop_layer: Element<'_, Message> = match app.config.appearance.backdrop_mode {
        BackdropMode::Game => {
            let mut bg_stack = if app.backdrop.is_none() && app.prev_backdrop.is_none() {
                if let Some(fg) = app.current_game() {
                    let pal = default_art::resolve_palette(app, fg);
                    stack![default_art::wallpaper_view(fg, pal, lang, false)]
                } else {
                    stack![default_theme_bg]
                }
            } else {
                stack![default_theme_bg]
            };
            let has_next = app.backdrop.is_some();
            if let Some((_, prev_h)) = &app.prev_backdrop {
                bg_stack = bg_stack.push(
                    image(prev_h.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .opacity(if has_next { 1.0 } else { 1.0 - app.backdrop_fade }),
                );
            }
            if let Some((_, handle)) = &app.backdrop {
                bg_stack = bg_stack.push(
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .opacity(app.backdrop_fade),
                );
            }
            bg_stack.width(Length::Fill).height(Length::Fill).into()
        }
        BackdropMode::Dark => stack![
            default_theme_bg,
            container(Space::with_width(0))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.07, 0.45))),
                    ..Default::default()
                }),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        BackdropMode::Pure => default_theme_bg,
    };

    // During Launching or NowPlaying Companion Hub, render focused single-game view
    if matches!(app.active_modal, ActiveModal::Launching) {
        return stack![backdrop_layer, launch::view(app)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }
    if matches!(app.active_modal, ActiveModal::NowPlaying) {
        return stack![backdrop_layer, now_playing::view(app)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    // 2. Main shelf + topbar shell
    let main_shell = column![topbar::view(app), shelf::view(app)]
        .width(Length::Fill)
        .height(Length::Fill);

    let mut layers = stack![backdrop_layer, main_shell];

    // 3. Active modal overlay (non-keyboard modals sit beneath onboarding if active)
    match &app.active_modal {
        ActiveModal::None
        | ActiveModal::Keyboard(_)
        | ActiveModal::Launching
        | ActiveModal::NowPlaying => {}
        ActiveModal::Details(tab) => {
            layers = layers.push(details::view(app, *tab));
        }
        ActiveModal::Studio(tab) => {
            layers = layers.push(studio::view(app, *tab));
        }
        ActiveModal::Search => {
            layers = layers.push(search::view(app));
        }
        ActiveModal::PcScan => {
            layers = layers.push(onboarding::pc_scan_modal(app));
        }
        ActiveModal::PowerMenu => {
            layers = layers.push(render_power_menu_modal(app));
        }
        ActiveModal::PatchNotes => {
            layers = layers.push(render_patch_notes_modal(app));
        }
    }

    // 3b. First-run Setup Wizard (language + launcher linking)
    if app.onboarding_open {
        layers = layers.push(onboarding::view(app));
    }

    // 3c. On-screen Keyboard renders above both Studio/Details and Onboarding
    if let ActiveModal::Keyboard(target) = &app.active_modal {
        layers = layers.push(keyboard::view(app, target));
    }

    // 3d. Subtle bottom-left Feedback + Version/Update pills ONLY on Home Shelf
    if !app.intro_visible && matches!(app.active_modal, ActiveModal::None) && !app.onboarding_open {
        let pal = theme::palette(preset);
        let fb_pill = button(
            row![
                svg(icons::feedback_icon("#d8bcf7")).width(13).height(13),
                text(i18n::t(lang, "Feedback", "Feedback"))
                    .size(12)
                    .font(theme::font_semibold())
                    .color(Color::from_rgb(0.90, 0.87, 0.95)),
                prompts::btn_text(
                    app.controller_brand,
                    prompts::PromptBtn::R3,
                    pal.accent_bright,
                    11.5,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(|_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if hov {
                    Color::from_rgba(0.20, 0.16, 0.27, 0.94)
                } else {
                    Color::from_rgba(0.09, 0.07, 0.12, 0.78)
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: if hov {
                        Color::from_rgba(0.847, 0.737, 0.969, 0.65)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::OpenFeedbackDialog);

        let ver_pill: Element<'_, Message> = if let Some(pct) = app.update_download_pct {
            container(
                row![
                    svg(icons::update_icon("#a9dccc")).width(13).height(13),
                    text(match lang {
                        crate::model::Lang::En => format!("Updating {pct}%"),
                        crate::model::Lang::It => format!("Aggiornamento {pct}%"),
                    })
                    .size(12)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.76, 0.98, 0.88)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.09, 0.24, 0.19, 0.88))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.455, 0.890, 0.678, 0.55),
                },
                ..Default::default()
            })
            .into()
        } else if let Some(upd) = &app.available_update {
            button(
                row![
                    svg(icons::update_icon("#7ee2a8")).width(13).height(13),
                    text(match lang {
                        crate::model::Lang::En => format!("Update {}", upd.tag),
                        crate::model::Lang::It => format!("Aggiorna {}", upd.tag),
                    })
                    .size(12)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.76, 0.98, 0.88)),
                    prompts::btn_text(
                        app.controller_brand,
                        prompts::PromptBtn::L3,
                        pal.accent_bright,
                        11.5,
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(|_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        Color::from_rgba(0.12, 0.34, 0.25, 0.96)
                    } else {
                        Color::from_rgba(0.09, 0.24, 0.19, 0.86)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.2,
                        color: Color::from_rgba(0.455, 0.890, 0.678, 0.65),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OpenUpdateDialog)
            .into()
        } else {
            button(
                row![
                    text(format!("v{}", updater::APP_VERSION))
                        .size(11.5)
                        .font(theme::font_semibold())
                        .color(Color::from_rgba(0.78, 0.74, 0.86, 0.78)),
                    prompts::btn_text(
                        app.controller_brand,
                        prompts::PromptBtn::L3,
                        pal.accent_bright,
                        11.0,
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 11])
            .style(|_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        Color::from_rgba(0.20, 0.16, 0.27, 0.90)
                    } else {
                        Color::from_rgba(0.09, 0.07, 0.12, 0.72)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, if hov { 0.35 } else { 0.12 }),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::CheckForUpdates)
            .into()
        };

        let fb_wrap = column![
            Space::with_height(Length::Fill),
            container(row![fb_pill, ver_pill].spacing(8).align_y(Alignment::Center))
                .width(Length::Fill)
                .align_x(Alignment::Start)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 16.0,
                    left: 20.0,
                }),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers = layers.push(fb_wrap);
    }

    // Optional Bottom-Right clock overlay (when positioned at BottomRight on home shelf)
    if !app.intro_visible
        && app.config.appearance.show_clock
        && app.config.appearance.clock_position == ClockPosition::BottomRight
        && matches!(app.active_modal, ActiveModal::None)
    {
        let clk_wrap = column![
            Space::with_height(Length::Fill),
            container(topbar::render_clock_widget(
                &app.config.appearance,
                lang,
                app.wave_time,
            ))
                .width(Length::Fill)
                .align_x(Alignment::End)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 26.0,
                    bottom: 16.0,
                    left: 0.0,
                }),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers = layers.push(clk_wrap);
    }

    // 4. Unified Contextual Help / Warning Dialog overlay (NO top accent stripe)
    if let Some(dlg) = &app.active_dialog {
        let pal = theme::palette(preset);
        let is_danger = dlg.kind == DialogKind::Danger;
        let is_amber = dlg.kind == DialogKind::AmberWarning;
        let dot_color = if is_danger {
            Color::from_rgb(0.984, 0.443, 0.522) // #fb7185
        } else if is_amber {
            Color::from_rgb(0.984, 0.749, 0.141) // #fbbf24
        } else {
            Color::from_rgb(0.663, 0.863, 0.800) // #a9dccc mint-help
        };
        let eyebrow_icon = if is_danger {
            icons::warning_icon("#fda4af")
        } else if is_amber {
            icons::info_icon("#fcd34d")
        } else {
            icons::info_icon("#a9dccc")
        };
        let eyebrow_text_color = if is_danger {
            Color::from_rgb(0.992, 0.643, 0.686)
        } else if is_amber {
            Color::from_rgb(0.988, 0.827, 0.302)
        } else {
            Color::from_rgb(0.663, 0.863, 0.800)
        };
        let eyebrow_badge = row![
            container(svg(eyebrow_icon).width(16).height(16))
                .width(28)
                .height(28)
                .center_x(28)
                .center_y(28)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if is_danger {
                        Color::from_rgba(0.863, 0.149, 0.267, 0.20)
                    } else if is_amber {
                        Color::from_rgba(0.961, 0.620, 0.043, 0.16)
                    } else {
                        Color::from_rgba(0.663, 0.863, 0.800, 0.16)
                    })),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(
                            eyebrow_text_color.r,
                            eyebrow_text_color.g,
                            eyebrow_text_color.b,
                            0.42,
                        ),
                    },
                    ..Default::default()
                }),
            text(&dlg.eyebrow)
                .size(12.5)
                .font(theme::font_bold())
                .color(eyebrow_text_color),
        ]
        .spacing(9)
        .align_y(Alignment::Center);

        let mut body_col = column![
            eyebrow_badge,
            text(&dlg.title)
                .size(21.5)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text(&dlg.lead)
                .size(14)
                .line_height(1.45)
                .color(Color::from_rgb(0.90, 0.87, 0.95)),
        ]
        .spacing(12);

        if !dlg.bullets.is_empty() {
            let mut bcol = column![].spacing(10);
            for (head, body) in &dlg.bullets {
                let mut item_row = row![
                    text("•")
                        .size(15)
                        .font(theme::font_bold())
                        .color(dot_color),
                ]
                .spacing(9)
                .align_y(Alignment::Start);
                if head.is_empty() {
                    item_row = item_row.push(
                        text(body)
                            .size(13)
                            .line_height(1.42)
                            .color(Color::from_rgb(0.82, 0.78, 0.89)),
                    );
                } else {
                    item_row = item_row.push(
                        column![
                            text(head)
                                .size(13)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            text(body)
                                .size(12.5)
                                .line_height(1.42)
                                .color(Color::from_rgb(0.80, 0.76, 0.88)),
                        ]
                        .spacing(2),
                    );
                }
                bcol = bcol.push(item_row);
            }
            let bullets_box = container(bcol)
                .width(Length::Fill)
                .padding([13, 15])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.038))),
                    border: Border {
                        radius: 12.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                    },
                    ..Default::default()
                });
            body_col = body_col.push(bullets_box);
        }

        if !dlg.path_segments.is_empty() {
            let seg_refs: Vec<&str> = dlg.path_segments.iter().map(|s| s.as_str()).collect();
            body_col = body_col.push(prompts::settings_path(
                dlg.path_prefix.as_deref(),
                &seg_refs,
                pal.accent_bright,
            ));
        }

        let cancel_focused = app.dialog_focus_idx == 0;
        let cancel_btn = button(
            container(
                text(&dlg.cancel_label)
                    .size(12.5)
                    .font(theme::font_bold())
                    .color(if cancel_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgb(0.84, 0.80, 0.90)
                    }),
            )
            .height(Length::Fixed(38.0))
            .center_y(38.0),
        )
        .height(Length::Fixed(38.0))
        .padding([0, 18])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if cancel_focused || hov {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 999.0.into(),
                    width: if cancel_focused { 2.0 } else { 1.0 },
                    color: if cancel_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::DismissDialog);

        let mut btn_row = row![].spacing(10).align_y(Alignment::Center);
        if let Some(ex_lbl) = &dlg.extra_label {
            let ex_focused = app.dialog_focus_idx == 2;
            let ex_btn = button(
                text(ex_lbl)
                    .size(12)
                    .font(theme::font_semibold())
                    .color(if ex_focused {
                        Color::WHITE
                    } else {
                        theme::TEXT_MUTED
                    }),
            )
            .padding([7, 12])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: if ex_focused || hov {
                        Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08)))
                    } else {
                        None
                    },
                    text_color: theme::TEXT_MUTED,
                    border: Border {
                        radius: 999.0.into(),
                        width: if ex_focused { 1.6 } else { 0.0 },
                        color: Color::WHITE,
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::TriggerDialogExtra);
            btn_row = btn_row.push(ex_btn);
        }
        btn_row = btn_row.push(Space::with_width(Length::Fill)).push(cancel_btn);

        if let (Some(p_label), Some(p_action)) = (&dlg.primary_label, &dlg.primary_action) {
            let prim_focused = app.dialog_focus_idx == 1;
            let is_jump = matches!(p_action, DialogAction::OpenSettingsSection(_));
            let mut prim_row = row![].spacing(7).align_y(Alignment::Center);
            if is_danger {
                prim_row = prim_row
                    .push(svg(icons::warning_icon("#fda4af")).width(14).height(14))
                    .push(
                        text(p_label)
                            .size(12.5)
                            .font(theme::font_bold())
                            .color(Color::from_rgb(0.992, 0.643, 0.686)),
                    );
            } else if is_amber {
                prim_row = prim_row.push(
                    text(p_label)
                        .size(12.5)
                        .font(theme::font_bold())
                        .color(Color::from_rgb(0.992, 0.902, 0.541)),
                );
            } else {
                prim_row = prim_row.push(
                    text(p_label)
                        .size(12.5)
                        .font(theme::font_bold())
                        .color(Color::from_rgb(0.10, 0.08, 0.14)),
                );
                if is_jump {
                    prim_row = prim_row.push(
                        svg(icons::arrow_up_right_icon("#1a1423")).width(13).height(13),
                    );
                }
            }
            let prim_btn = button(
                container(prim_row)
                    .height(Length::Fixed(38.0))
                    .center_y(38.0),
            )
            .height(Length::Fixed(38.0))
            .padding([0, 18])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    if is_danger {
                        button::Style {
                            background: Some(Background::Color(if prim_focused || hov {
                                Color::from_rgba(0.863, 0.149, 0.267, 0.34)
                            } else {
                                Color::from_rgba(0.863, 0.149, 0.267, 0.20)
                            })),
                            text_color: Color::from_rgb(0.992, 0.643, 0.686),
                            border: Border {
                                radius: 999.0.into(),
                                width: if prim_focused { 2.0 } else { 1.2 },
                                color: if prim_focused {
                                    Color::WHITE
                                } else {
                                    Color::from_rgba(0.973, 0.443, 0.443, 0.72)
                                },
                            },
                            ..Default::default()
                        }
                    } else if is_amber {
                        button::Style {
                            background: Some(Background::Color(if prim_focused || hov {
                                Color::from_rgba(0.961, 0.620, 0.043, 0.32)
                            } else {
                                Color::from_rgba(0.961, 0.620, 0.043, 0.20)
                            })),
                            text_color: Color::from_rgb(0.992, 0.902, 0.541),
                            border: Border {
                                radius: 999.0.into(),
                                width: if prim_focused { 2.0 } else { 1.2 },
                                color: if prim_focused {
                                    Color::WHITE
                                } else {
                                    Color::from_rgba(0.984, 0.749, 0.141, 0.55)
                                },
                            },
                            ..Default::default()
                        }
                    } else {
                        button::Style {
                            background: Some(Background::Color(if hov || prim_focused {
                                pal.accent_bright
                            } else {
                                Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.88)
                            })),
                            text_color: Color::from_rgb(0.10, 0.08, 0.14),
                            border: Border {
                                radius: 999.0.into(),
                                width: if prim_focused { 2.0 } else { 1.0 },
                                color: Color::WHITE,
                            },
                            ..Default::default()
                        }
                    }
                })
                .on_press(Message::TriggerDialogPrimary);
            btn_row = btn_row.push(prim_btn);
        }

        body_col = body_col.push(Space::with_height(2)).push(btn_row);

        let dlg_card = container(body_col)
            .width((app.window_size.width * 0.86).min(520.0))
            .padding([22, 24])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.118, 0.094, 0.161))),
                border: Border {
                    radius: 20.0.into(),
                    width: 1.4,
                    color: if is_danger {
                        Color::from_rgba(0.973, 0.443, 0.443, 0.52)
                    } else if is_amber {
                        Color::from_rgba(0.984, 0.749, 0.141, 0.48)
                    } else {
                        Color::from_rgba(0.663, 0.863, 0.800, 0.52)
                    },
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.75),
                    offset: Vector::new(0.0, 14.0),
                    blur_radius: 38.0,
                },
                ..Default::default()
            });

        layers = layers.push(modal_backdrop(
            dlg_card.into(),
            Color::from_rgba(0.03, 0.02, 0.05, 0.74),
            Message::DismissDialog,
        ));
    }

    // Legacy notice fallback if triggered directly
    if let Some(msg) = &app.todo_notice {
        let pal = theme::palette(preset);
        let notice_card = container(
            column![
                text(i18n::t(lang, "Help", "Aiuto"))
                    .size(22)
                    .font(theme::font_bold())
                    .color(pal.accent_bright),
                text(msg.as_str())
                    .size(14.5)
                    .color(theme::TEXT_PRIMARY),
                Space::with_height(4),
                button(
                    text(i18n::t(lang, "Close", "Chiudi"))
                        .size(13)
                        .font(theme::font_semibold()),
                )
                .padding([8, 22])
                .style(move |_, _| theme::card_button_style(true, true, preset))
                .on_press(Message::DismissTodoNotice),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width((app.window_size.width * 0.86).min(460.0))
        .padding(24)
        .style(move |_| theme::modal_shell_style(preset));

        layers = layers.push(modal_backdrop(
            notice_card.into(),
            Color::from_rgba(0.03, 0.02, 0.05, 0.72),
            Message::DismissTodoNotice,
        ));
    }

    // 5. Non-overlapping bottom-right toast
    if let Some((msg, when)) = &app.toast {
        if when.elapsed() < Duration::from_secs(3) {
            let pal = theme::palette(preset);
            let toast_pill = container(text(msg).size(13.5).color(theme::TEXT_PRIMARY))
                .padding([10, 18])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.14, 0.11, 0.18, 0.95))),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: pal.accent_bright,
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                        offset: Vector::new(0.0, 8.0),
                        blur_radius: 18.0,
                    },
                    ..Default::default()
                });
            let toast_wrap = column![
                Space::with_height(Length::Fill),
                container(toast_pill)
                    .width(Length::Fill)
                    .align_x(Alignment::End)
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 28.0,
                        bottom: 22.0,
                        left: 0.0,
                    }),
            ]
            .width(Length::Fill)
            .height(Length::Fill);
            layers = layers.push(toast_wrap);
        }
    }

    // 6. Sleek Gameshelf intro overlay (shown on startup for configured duration)
    if app.intro_visible {
        layers = layers.push(intro::view(app));
    }

    layers.width(Length::Fill).height(Length::Fill).into()
}

fn render_power_menu_modal(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let pal = theme::palette(app.config.appearance.accent);
    let focus = app.power_menu_focus;

    let row_item = |idx: usize,
                    label: String,
                    desc: &'static str,
                    danger: bool,
                    msg: Message|
     -> Element<'_, Message> {
        let is_focused = focus == idx;
        let bg = if is_focused {
            if danger {
                Color::from_rgba(0.863, 0.149, 0.267, 0.24)
            } else {
                Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.22)
            }
        } else {
            Color::from_rgba(0.11, 0.09, 0.16, 0.72)
        };
        let border_col = if is_focused {
            if danger {
                Color::from_rgb(0.984, 0.443, 0.522)
            } else {
                pal.accent_bright
            }
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.10)
        };
        let title_col = if danger && is_focused {
            Color::from_rgb(1.0, 0.74, 0.78)
        } else {
            theme::TEXT_PRIMARY
        };

        button(
            column![
                text(label).size(14.5).font(theme::font_bold()).color(title_col),
                text(desc)
                    .size(11.5)
                    .color(Color::from_rgba(0.76, 0.72, 0.86, 0.82)),
            ]
            .spacing(3),
        )
        .width(Length::Fill)
        .padding([12, 16])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if hov {
                    Color::from_rgba(border_col.r, border_col.g, border_col.b, 0.24)
                } else {
                    bg
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 12.0.into(),
                    width: if is_focused { 1.6 } else { 1.0 },
                    color: border_col,
                },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
    };

    let cancel_row = row_item(
        0,
        i18n::t(lang, "CANCEL / BACK TO SHELF", "ANNULLA / TORNA ALLA LIBRERIA").to_string(),
        i18n::t(
            lang,
            "Close this menu and return to your games",
            "Chiude questo menu e torna ai tuoi giochi",
        ),
        false,
        Message::ClosePowerMenu,
    );
    let minimize_row = row_item(
        1,
        i18n::t(lang, "MINIMIZE TO TASKBAR", "RIDUCI A ICONA").to_string(),
        i18n::t(
            lang,
            "Keep Gameshelf running quietly in the taskbar",
            "Lascia Gameshelf aperto nella barra delle applicazioni",
        ),
        false,
        Message::MinimizeApp,
    );
    let exit_row = row_item(
        2,
        i18n::t(lang, "EXIT GAMESHELF", "ESCI DA GAMESHELF").to_string(),
        i18n::t(
            lang,
            "Close Gameshelf completely",
            "Chiude completamente Gameshelf",
        ),
        true,
        Message::ExitApp,
    );

    let blade = container(
        column![
            row![
                svg(icons::power_icon("#f4b8c4")).width(18).height(18),
                text("GAMESHELF")
                    .size(11.5)
                    .font(theme::font_bold())
                    .color(pal.accent_bright),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(i18n::t(lang, "Power & Session", "Chiusura e Sessione"))
                .size(21)
                .font(theme::font_bold())
                .color(theme::TEXT_PRIMARY),
            column![cancel_row, minimize_row, exit_row].spacing(9),
            row![
                prompts::btn_text(app.controller_brand, prompts::PromptBtn::Confirm, pal.accent_bright, 12.0),
                text(i18n::t(lang, "Select", "Seleziona"))
                    .size(12)
                    .color(Color::from_rgba(0.82, 0.78, 0.90, 0.85)),
                Space::with_width(14),
                prompts::btn_text(app.controller_brand, prompts::PromptBtn::Back, pal.accent_bright, 12.0),
                text(i18n::t(lang, "Back to Shelf", "Torna alla Libreria"))
                    .size(12)
                    .color(Color::from_rgba(0.82, 0.78, 0.90, 0.85)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(430.0))
    .padding([20, 22])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.078, 0.059, 0.118, 0.97))),
        border: Border {
            radius: 18.0.into(),
            width: 1.2,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
            offset: Vector::new(0.0, 18.0),
            blur_radius: 42.0,
        },
        ..Default::default()
    });

    modal_backdrop(
        blade.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.72),
        Message::ClosePowerMenu,
    )
}

pub fn modal_backdrop<'a>(
    panel: Element<'a, Message>,
    scrim_color: Color,
    on_outside: Message,
) -> Element<'a, Message> {
    let absorb_inner = mouse_area(panel).on_press(Message::Noop);
    mouse_area(
        container(absorb_inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(scrim_color)),
                ..Default::default()
            }),
    )
    .on_press(on_outside)
    .into()
}

fn render_patch_notes_modal(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let pal = theme::palette(app.config.appearance.accent);

    let header = row![
        column![
            row![
                container(
                    text(i18n::t(lang, "WHAT'S NEW · PATCH NOTES", "NOVITÀ · NOTE DI RILASCIO"))
                        .size(11)
                        .font(theme::font_bold())
                        .color(pal.accent_bright),
                )
                .padding([4, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        pal.accent.r,
                        pal.accent.g,
                        pal.accent.b,
                        0.18,
                    ))),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: pal.accent_bright,
                    },
                    ..Default::default()
                }),
                container(
                    text(format!("v{}", updater::APP_VERSION))
                        .size(11.5)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                )
                .padding([4, 10])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                    },
                    ..Default::default()
                }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(i18n::t(
                lang,
                "Release Timeline & Updates",
                "Cronologia Aggiornamenti",
            ))
            .size(22)
            .font(theme::font_bold())
            .color(Color::WHITE),
        ]
        .spacing(6)
        .width(Length::Fill),
        button(
            container(
                row![
                    prompts::btn_text(
                        app.controller_brand,
                        prompts::PromptBtn::Back,
                        pal.accent_bright,
                        12.0,
                    ),
                    text(i18n::t(lang, "CLOSE", "CHIUDI"))
                        .size(12.5)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(38.0))
            .center_y(38.0),
        )
        .height(Length::Fixed(38.0))
        .padding([0, 18])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if hov {
                    Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.30)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 999.0.into(),
                    width: 1.2,
                    color: if hov {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::ClosePatchNotes),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let mut feed = column![].spacing(18);
    for (r_idx, rel) in patch_notes::PATCH_RELEASES.iter().enumerate() {
        let is_latest = r_idx == 0;
        let headline = match lang {
            crate::model::Lang::En => rel.headline_en,
            crate::model::Lang::It => rel.headline_it,
        };
        let mut cards = column![].spacing(9);
        for entry in rel.entries {
            let (tag_rgb, tag_bg_a) = match entry.kind {
                PatchBadgeKind::New => ((0.55, 0.72, 1.0), 0.18),
                PatchBadgeKind::Improved => ((0.31, 0.89, 0.58), 0.16),
                PatchBadgeKind::Fix => ((0.96, 0.73, 0.26), 0.17),
                PatchBadgeKind::Wip => ((0.99, 0.84, 0.32), 0.16),
            };
            let tag_col = Color::from_rgb(tag_rgb.0, tag_rgb.1, tag_rgb.2);
            let title = match lang {
                crate::model::Lang::En => entry.title_en,
                crate::model::Lang::It => entry.title_it,
            };
            let detail = match lang {
                crate::model::Lang::En => entry.detail_en,
                crate::model::Lang::It => entry.detail_it,
            };
            let card = container(
                column![
                    row![
                        container(
                            text(entry.kind.label(lang))
                                .size(10)
                                .font(theme::font_bold())
                                .color(tag_col),
                        )
                        .padding([3, 8])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                tag_rgb.0, tag_rgb.1, tag_rgb.2, tag_bg_a,
                            ))),
                            border: Border {
                                radius: 6.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(tag_rgb.0, tag_rgb.1, tag_rgb.2, 0.50),
                            },
                            ..Default::default()
                        }),
                        text(title)
                            .size(14)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                    text(detail)
                        .size(12.5)
                        .line_height(1.42)
                        .color(Color::from_rgb(0.80, 0.77, 0.89)),
                ]
                .spacing(5),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(move |_| container::Style {
                background: Some(Background::Color(if is_latest {
                    Color::from_rgba(0.145, 0.118, 0.215, 0.88)
                } else {
                    Color::from_rgba(0.110, 0.092, 0.165, 0.72)
                })),
                border: Border {
                    radius: 11.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, if is_latest { 0.12 } else { 0.07 }),
                },
                ..Default::default()
            });
            cards = cards.push(card);
        }

        let release_block = column![
            row![
                container(
                    text(format!("v{}", rel.version))
                        .size(12.5)
                        .font(theme::font_bold())
                        .color(if is_latest { Color::WHITE } else { pal.accent_bright }),
                )
                .padding([4, 11])
                .style(move |_| container::Style {
                    background: Some(Background::Color(if is_latest {
                        Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.34)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                    })),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: if is_latest {
                            pal.accent_bright
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                        },
                    },
                    ..Default::default()
                }),
                text(rel.date)
                    .size(12)
                    .color(theme::TEXT_MUTED),
                text("—")
                    .size(12)
                    .color(theme::TEXT_MUTED),
                text(headline)
                    .size(14.5)
                    .font(theme::font_semibold())
                    .color(Color::from_rgb(0.92, 0.89, 0.98)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            cards,
        ]
        .spacing(10);
        feed = feed.push(release_block);
    }

    let modal_h = (app.window_size.height * 0.78).clamp(380.0, 620.0);
    let modal_w = (app.window_size.width * 0.88).clamp(480.0, 780.0);

    let panel = container(
        column![
            header,
            studio::hidden_vscroll(feed).height(Length::Fill),
        ]
        .spacing(14),
    )
    .width(Length::Fixed(modal_w))
    .height(Length::Fixed(modal_h))
    .padding([22, 24])
    .style(move |_| theme::modal_shell_style(app.config.appearance.accent));

    modal_backdrop(
        panel.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.78),
        Message::ClosePatchNotes,
    )
}
