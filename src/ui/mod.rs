pub mod default_art;
pub mod details;
pub mod downloads;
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
use crate::model::{
    ActiveModal, BackdropMode, CatalogSearchResult, ClockPosition, GameSource, KeyboardTarget,
    Lang, StoreAuthPhase, StoreAuthProvider, UninstallStep,
};
use crate::patch_notes::{self, PatchBadgeKind};
use crate::state::{DialogAction, DialogKind, GameshelfApp, Message};
use crate::theme::{self, DefaultThemeBackdrop, GradientProgressBar, LaunchPulseBar};
use crate::updater;
use iced::widget::text::Wrapping;
use iced::widget::{
    button, canvas, column, container, image, mouse_area, row, stack, svg, text, text_input, Space,
};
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

    // 2. Main shelf or inline Downloads + persistent Top Bar shell
    let main_content: Element<'_, Message> = if matches!(app.active_modal, ActiveModal::Downloads) {
        downloads::view(app)
    } else {
        shelf::view(app)
    };
    let main_shell = column![topbar::view(app), main_content]
        .width(Length::Fill)
        .height(Length::Fill);

    let mut layers = stack![backdrop_layer, main_shell];

    // 3. Active modal overlay (non-keyboard modals sit beneath onboarding if active)
    match &app.active_modal {
        ActiveModal::None
        | ActiveModal::Downloads
        | ActiveModal::Keyboard(_)
        | ActiveModal::StoreAuth(_)
        | ActiveModal::ImportStores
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
        ActiveModal::AddOwnedGame => {
            layers = layers.push(render_add_owned_game_modal(app));
        }
        ActiveModal::Uninstall => {
            layers = layers.push(render_uninstall_modal(app));
        }
        ActiveModal::InstallConfirm(gid) => {
            layers = layers.push(render_install_confirm_modal(app, gid));
        }
    }

    // 3b. First-run Setup Wizard (language + launcher linking)
    if app.onboarding_open {
        layers = layers.push(onboarding::view(app));
    }

    // 3c. Store sign-in / local library import overlay (can launch from Settings or Onboarding)
    if let ActiveModal::StoreAuth(provider) = &app.active_modal {
        layers = layers.push(render_store_auth_modal(app, *provider));
    } else if matches!(app.active_modal, ActiveModal::ImportStores) {
        layers = layers.push(render_import_stores_modal(app));
    }

    // 3d. On-screen Keyboard renders above both Studio/Details/StoreAuth and Onboarding
    if let ActiveModal::Keyboard(target) = &app.active_modal {
        layers = layers.push(keyboard::view(app, target));
    }

    // 3d. Subtle bottom-left Feedback + Version/Update pills ONLY on Home Shelf
    if !app.intro_visible && matches!(app.active_modal, ActiveModal::None) && !app.onboarding_open {
        let pal = theme::palette(preset);
        let fb_pill = button(
            container(
                row![
                    svg(icons::feedback_icon("#d8bcf7")).width(13).height(13),
                    text(i18n::t(lang, "Feedback", "Feedback"))
                        .size(12)
                        .line_height(1.0)
                        .font(theme::font_semibold())
                        .color(Color::from_rgb(0.90, 0.87, 0.95)),
                    prompts::btn_text(
                        app.controller_brand,
                        prompts::PromptBtn::R3,
                        pal.accent_bright,
                        12.0,
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(28.0))
            .center_y(28.0),
        )
        .height(Length::Fixed(28.0))
        .padding([0, 12])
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
                container(
                    row![
                        svg(icons::update_icon("#7ee2a8")).width(13).height(13),
                        text(match lang {
                            crate::model::Lang::En => format!("Update {}", upd.tag),
                            crate::model::Lang::It => format!("Aggiorna {}", upd.tag),
                        })
                        .size(12)
                        .line_height(1.0)
                        .font(theme::font_bold())
                        .color(Color::from_rgb(0.76, 0.98, 0.88)),
                        prompts::btn_text(
                            app.controller_brand,
                            prompts::PromptBtn::L3,
                            pal.accent_bright,
                            12.0,
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .height(Length::Fixed(28.0))
                .center_y(28.0),
            )
            .height(Length::Fixed(28.0))
            .padding([0, 12])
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
                container(
                    row![
                        text(format!("v{}", updater::APP_VERSION))
                            .size(11.5)
                            .line_height(1.0)
                            .font(theme::font_semibold())
                            .color(Color::from_rgba(0.78, 0.74, 0.86, 0.78)),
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
                .height(Length::Fixed(28.0))
                .center_y(28.0),
            )
            .height(Length::Fixed(28.0))
            .padding([0, 11])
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

fn render_add_owned_game_modal(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let stores: [(GameSource, &str); 7] = [
        (GameSource::Epic, "Epic Games"),
        (GameSource::Gog, "GOG"),
        (GameSource::Ubisoft, "Ubisoft"),
        (GameSource::Ea, "EA App"),
        (GameSource::Xbox, "Xbox"),
        (GameSource::Steam, "Steam"),
        (GameSource::Custom, i18n::t(lang, "Other", "Altro")),
    ];

    let mut store_row = row![].spacing(6).align_y(Alignment::Center);
    for (src, lbl) in stores {
        let selected = app.add_owned_store == src;
        store_row = store_row.push(
            button(
                container(
                    text(lbl)
                        .size(12)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(if selected {
                            Color::WHITE
                        } else {
                            theme::TEXT_MUTED
                        }),
                )
                .height(Length::Fixed(34.0))
                .center_y(34.0),
            )
            .height(Length::Fixed(34.0))
            .padding([0, 12])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.34)
                    } else if hov {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.10)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.04)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 999.0.into(),
                        width: if selected { 1.4 } else { 1.0 },
                        color: if selected {
                            pal.accent_bright
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SetAddOwnedStore(src)),
        );
    }

    let header = row![
        column![
            container(
                text(i18n::t(
                    lang,
                    "OWNED LIBRARY · MANUAL ADD",
                    "LIBRERIA POSSEDUTA · AGGIUNTA MANUALE",
                ))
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
            text(i18n::t(
                lang,
                "Add Uninstalled Store Game",
                "Aggiungi Gioco Non Installato",
            ))
            .size(21)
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
                        .wrapping(Wrapping::None)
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
        .on_press(Message::CloseAddOwnedGame),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let search_input = text_input(
        i18n::t(
            lang,
            "Type game title (e.g. Alan Wake 2, Assassin's Creed)…",
            "Scrivi il titolo del gioco (es. Alan Wake 2, Assassin's Creed)…",
        ),
        &app.add_owned_query,
    )
    .on_input(Message::AddOwnedQueryChanged)
    .on_submit(Message::RunAddOwnedCatalogSearch)
    .padding([9, 14])
    .size(14.5)
    .width(Length::Fill);

    let kb_btn = button(
        container(
            row![
                prompts::btn_text(
                    app.controller_brand,
                    prompts::PromptBtn::Y,
                    pal.accent_bright,
                    12.0,
                ),
                text(i18n::t(lang, "KEYBOARD", "TASTIERA"))
                    .size(12)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(Color::WHITE),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(38.0))
        .center_y(38.0),
    )
    .height(Length::Fixed(38.0))
    .padding([0, 14])
    .style(|_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                if hov { 0.14 } else { 0.08 },
            ))),
            text_color: Color::WHITE,
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
            },
            ..Default::default()
        }
    })
    .on_press(Message::OpenKeyboard(KeyboardTarget::AddOwnedGameQuery));

    let search_btn = button(
        container(
            text(if app.add_owned_loading {
                i18n::t(lang, "SEARCHING…", "CERCO…")
            } else {
                i18n::t(lang, "SEARCH", "CERCA")
            })
            .size(12.5)
            .font(theme::font_bold())
            .wrapping(Wrapping::None)
            .color(Color::from_rgb(0.10, 0.08, 0.14)),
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
                Color::WHITE
            } else {
                pal.accent_bright
            })),
            text_color: Color::from_rgb(0.10, 0.08, 0.14),
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: pal.accent_bright,
            },
            ..Default::default()
        }
    })
    .on_press(Message::RunAddOwnedCatalogSearch);

    let search_row = row![search_input, kb_btn, search_btn]
        .spacing(8)
        .align_y(Alignment::Center);

    let mut results_col = column![].spacing(8);
    if app.add_owned_loading {
        results_col = results_col.push(
            container(
                text(i18n::t(
                    lang,
                    "Searching SteamGridDB, Steam, GOG & Wikipedia…",
                    "Ricerca in corso su SteamGridDB, Steam, GOG e Wikipedia…",
                ))
                .size(13.5)
                .color(pal.accent_bright),
            )
            .padding([18, 12]),
        );
    } else if app.add_owned_results.is_empty() {
        results_col = results_col.push(
            container(
                text(if app.add_owned_query.trim().len() < 2 {
                    i18n::t(
                        lang,
                        "Choose your launcher above, type a game title and press SEARCH — Gameshelf will match it and fetch artwork automatically.",
                        "Scegli il launcher qui sopra, scrivi il titolo e premi CERCA: Gameshelf lo riconoscerà scaricando copertina e info.",
                    )
                } else {
                    i18n::t(
                        lang,
                        "No catalog match shown yet. Press SEARCH or use ADD AS TYPED below.",
                        "Nessun risultato ancora. Premi CERCA oppure usa AGGIUNGI COME SCRITTO qui sotto.",
                    )
                })
                .size(13)
                .line_height(1.42)
                .color(theme::TEXT_MUTED),
            )
            .padding([14, 12]),
        );
    } else {
        for (i, item) in app.add_owned_results.iter().enumerate() {
            let focused = app.add_owned_focus_idx == i + 1;
            let meta_line = match &item.year {
                Some(y) => format!("{} · {}", item.catalog, y),
                None => item.catalog.clone(),
            };
            let picked: CatalogSearchResult = item.clone();
            results_col = results_col.push(
                button(
                    container(
                        row![
                            column![
                                text(&item.title)
                                    .size(14.5)
                                    .font(theme::font_bold())
                                    .color(Color::WHITE),
                                text(meta_line)
                                    .size(12)
                                    .color(theme::TEXT_MUTED),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            container(
                                text(i18n::t(lang, "ADD TO LIBRARY", "AGGIUNGI"))
                                    .size(11.5)
                                    .font(theme::font_bold())
                                    .wrapping(Wrapping::None)
                                    .color(pal.accent_bright),
                            )
                            .padding([5, 11])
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
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .padding([11, 14]),
                )
                .width(Length::Fill)
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if focused || hov {
                            Color::from_rgb(0.185, 0.145, 0.265)
                        } else {
                            Color::from_rgb(0.125, 0.098, 0.175)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 11.0.into(),
                            width: if focused { 2.0 } else { 1.0 },
                            color: if focused {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::ConfirmAddOwnedGame(Some(picked))),
            );
        }
    }

    let can_add_typed = !app.add_owned_query.trim().is_empty();
    let add_typed_focused =
        app.add_owned_focus_idx == app.add_owned_results.len() + 1 && can_add_typed;
    let mut add_typed_btn = button(
        container(
            text(i18n::t(lang, "ADD AS TYPED", "AGGIUNGI COME SCRITTO"))
                .size(12)
                .font(theme::font_bold())
                .wrapping(Wrapping::None)
                .color(if can_add_typed {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.35)
                }),
        )
        .height(Length::Fixed(38.0))
        .center_y(38.0),
    )
    .height(Length::Fixed(38.0))
    .padding([0, 16])
    .style(move |_, status| {
        let hov = can_add_typed && matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if !can_add_typed {
                Color::from_rgba(1.0, 1.0, 1.0, 0.04)
            } else if add_typed_focused || hov {
                Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.30)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.09)
            })),
            text_color: Color::WHITE,
            border: Border {
                radius: 999.0.into(),
                width: if add_typed_focused { 2.0 } else { 1.0 },
                color: if add_typed_focused {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, if can_add_typed { 0.20 } else { 0.08 })
                },
            },
            ..Default::default()
        }
    });
    if can_add_typed {
        add_typed_btn = add_typed_btn.on_press(Message::ConfirmAddOwnedGame(None));
    }

    let modal_w = (app.window_size.width * 0.86).clamp(480.0, 720.0);
    let modal_h = (app.window_size.height * 0.78).clamp(390.0, 610.0);

    let panel = container(
        column![
            header,
            store_row,
            search_row,
            studio::hidden_vscroll(results_col).height(Length::Fill),
            row![
                text(i18n::t(
                    lang,
                    "Games added here appear in New Games and upgrade automatically once installed.",
                    "I giochi aggiunti vanno in Nuovi Giochi e diventano giocabili appena li installi.",
                ))
                .size(12)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill),
                add_typed_btn,
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(13),
    )
    .width(Length::Fixed(modal_w))
    .height(Length::Fixed(modal_h))
    .padding([22, 24])
    .style(move |_| theme::modal_shell_style(preset));

    modal_backdrop(
        panel.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.78),
        Message::CloseAddOwnedGame,
    )
}

fn render_store_auth_modal<'a>(
    app: &'a GameshelfApp,
    provider: StoreAuthProvider,
) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let focus = app.store_auth_focus;

    let (store_name, host_url, linked_count) = match provider {
        StoreAuthProvider::Epic => (
            "Epic Games",
            "https://epicgames.com/id/login",
            app.epic_owned_count,
        ),
        StoreAuthProvider::Gog => ("GOG", "https://auth.gog.com/auth", app.gog_owned_count),
        StoreAuthProvider::Steam => (
            "Steam",
            "https://steamcommunity.com/my/games/?tab=all",
            app.steam_owned_count,
        ),
    };

    let pill_btn = |label: String,
                    focused: bool,
                    primary: bool,
                    danger: bool,
                    msg: Option<Message>|
     -> Element<'a, Message> {
        let has_msg = msg.is_some();
        let mut b = button(
            container(
                text(label)
                    .size(13)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(if primary && has_msg {
                        Color::from_rgb(0.10, 0.08, 0.14)
                    } else if danger {
                        Color::from_rgb(0.992, 0.643, 0.686)
                    } else if !has_msg {
                        theme::TEXT_MUTED
                    } else {
                        Color::WHITE
                    }),
            )
            .height(Length::Fixed(38.0))
            .center_y(38.0),
        )
        .height(Length::Fixed(38.0))
        .padding([0, 18])
        .style(move |_, status| {
            let hov = has_msg && matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if primary && has_msg {
                    if hov || focused {
                        Color::WHITE
                    } else {
                        pal.accent_bright
                    }
                } else if danger {
                    Color::from_rgba(
                        0.957,
                        0.247,
                        0.369,
                        if hov || focused { 0.24 } else { 0.14 },
                    )
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, if hov || focused { 0.16 } else { 0.08 })
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 10.0.into(),
                    width: if focused { 2.0 } else { 1.0 },
                    color: if focused || hov {
                        Color::WHITE
                    } else if danger {
                        Color::from_rgba(0.992, 0.643, 0.686, 0.45)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                    },
                },
                ..Default::default()
            }
        });
        if let Some(m) = msg {
            b = b.on_press(m);
        }
        b.into()
    };

    let close_pill = button(
        container(
            row![
                prompts::btn_text(
                    app.controller_brand,
                    prompts::PromptBtn::Back,
                    Color::from_rgb(0.95, 0.45, 0.55),
                    12.5,
                ),
                text(i18n::t(lang, "CANCEL", "ANNULLA"))
                    .size(12.5)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(Color::WHITE),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(34.0))
        .center_y(34.0),
    )
    .height(Length::Fixed(34.0))
    .padding([0, 14])
    .style(move |_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                if hov { 0.16 } else { 0.08 },
            ))),
            text_color: Color::WHITE,
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: if hov {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                },
            },
            ..Default::default()
        }
    })
    .on_press(Message::CloseStoreAuth);

    let panel_inner: Element<'a, Message> = match &app.store_auth_phase {
        StoreAuthPhase::SigningIn => {
            let url_pill = container(
                row![
                    svg(icons::lock_icon()).width(12).height(12),
                    text(host_url)
                        .size(12)
                        .color(Color::from_rgb(0.663, 0.863, 0.800))
                        .wrapping(Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.05))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                },
                ..Default::default()
            });

            let chrome = row![
                text(match lang {
                    Lang::En => format!("Sign in with {store_name}"),
                    Lang::It => format!("Accedi con {store_name}"),
                })
                .size(18)
                .font(theme::font_bold())
                .color(Color::WHITE),
                url_pill,
                Space::with_width(Length::Fill),
                close_pill,
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            let pulse = canvas(LaunchPulseBar {
                phase: app.launch_phase,
                preset,
            })
            .width(Length::Fill)
            .height(Length::Fixed(8.0));

            let body_copy = text(i18n::t(
                lang,
                "A secure sign-in window has opened. Sign in normally (email, password, 2FA, or passkey). Gameshelf will capture the link automatically and close the window.",
                "Si è aperta una finestra di accesso sicura. Accedi normalmente (email, password, 2FA o passkey): Gameshelf completerà il collegamento da solo.",
            ))
            .size(14)
            .line_height(1.45)
            .color(theme::TEXT_MUTED);

            let trust_box = container(
                row![
                    svg(icons::lock_icon()).width(14).height(14),
                    text(i18n::t(
                        lang,
                        "Gameshelf never sees your password. The window closes the moment sign-in finishes.",
                        "Gameshelf non vede mai la tua password. La finestra si chiude automaticamente appena accedi.",
                    ))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.11, 0.09, 0.16))),
                border: Border {
                    radius: 10.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                },
                ..Default::default()
            });

            let actions = row![
                Space::with_width(Length::Fill),
                pill_btn(
                    i18n::t(lang, "CANCEL", "ANNULLA").to_string(),
                    focus == 0,
                    false,
                    false,
                    Some(Message::CloseStoreAuth),
                ),
                pill_btn(
                    i18n::t(lang, "REOPEN WINDOW", "RIAPRI FINESTRA").to_string(),
                    focus == 1,
                    true,
                    false,
                    Some(Message::StartStoreWebAuth(provider)),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            column![chrome, pulse, body_copy, trust_box, actions]
                .spacing(16)
                .into()
        }
        StoreAuthPhase::Syncing => {
            let kicker = row![
                svg(icons::check_small_icon("#a9dccc"))
                    .width(13)
                    .height(13),
                text(i18n::t(lang, "SIGN-IN CAPTURED", "ACCESSO COMPLETATO"))
                    .size(12)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.663, 0.863, 0.800)),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            let headline = text(match lang {
                Lang::En => format!("Syncing {store_name} Library…"),
                Lang::It => format!("Sincronizzazione libreria {store_name}…"),
            })
            .size(21)
            .font(theme::font_bold())
            .color(Color::WHITE);

            let sub = text(i18n::t(
                lang,
                "Sign-in window closed automatically. Fetching owned games, covers, and launcher metadata…",
                "La finestra di accesso si è chiusa automaticamente. Recupero giochi posseduti, copertine e dati…",
            ))
            .size(13.5)
            .line_height(1.45)
            .color(theme::TEXT_MUTED);

            let pulse = canvas(LaunchPulseBar {
                phase: app.launch_phase,
                preset,
            })
            .width(Length::Fill)
            .height(Length::Fixed(9.0));

            column![
                kicker,
                headline,
                sub,
                pulse,
                row![
                    Space::with_width(Length::Fill),
                    pill_btn(
                        i18n::t(lang, "CANCEL", "ANNULLA").to_string(),
                        true,
                        false,
                        false,
                        Some(Message::CloseStoreAuth),
                    ),
                ],
            ]
            .spacing(14)
            .into()
        }
        StoreAuthPhase::Done { count } => {
            let badge = container(
                svg(icons::check_small_icon("#a9dccc"))
                    .width(18)
                    .height(18),
            )
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .center_x(36.0)
            .center_y(36.0)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.663, 0.863, 0.800, 0.14))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.663, 0.863, 0.800, 0.45),
                },
                ..Default::default()
            });

            let head = row![
                badge,
                column![
                    text(match lang {
                        Lang::En => format!("{store_name} Linked!"),
                        Lang::It => format!("{store_name} collegato!"),
                    })
                    .size(22)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "Session saved · Future syncs take 1 press",
                        "Sessione salvata · I prossimi aggiornamenti richiedono 1 clic",
                    ))
                    .size(13)
                    .color(Color::from_rgb(0.663, 0.863, 0.800)),
                ]
                .spacing(2),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            let summary = container(
                column![
                    text(match lang {
                        Lang::En => format!("{count} owned games synced cleanly to your library"),
                        Lang::It => format!("{count} giochi posseduti sincronizzati nella libreria"),
                    })
                    .size(14)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "• Covers and store launch links cached locally",
                        "• Copertine e collegamenti di avvio salvati in locale",
                    ))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                    text(i18n::t(
                        lang,
                        "• Installed games matched without duplicates",
                        "• Giochi già installati abbinati senza duplicati",
                    ))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding([15, 18])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.137, 0.110, 0.188))),
                border: Border {
                    radius: 14.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.085),
                },
                ..Default::default()
            });

            let done_btn = button(
                container(
                    row![
                        text(i18n::t(lang, "DONE", "FATTO"))
                            .size(13)
                            .font(theme::font_bold())
                            .wrapping(Wrapping::None)
                            .color(Color::from_rgb(0.10, 0.08, 0.14)),
                        prompts::btn_text(
                            app.controller_brand,
                            prompts::PromptBtn::Confirm,
                            Color::from_rgb(0.10, 0.08, 0.14),
                            12.0,
                        ),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .height(Length::Fixed(38.0))
                .center_y(38.0),
            )
            .height(Length::Fixed(38.0))
            .padding([0, 20])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        Color::WHITE
                    } else {
                        pal.accent_bright
                    })),
                    text_color: Color::from_rgb(0.10, 0.08, 0.14),
                    border: Border {
                        radius: 10.0.into(),
                        width: 1.5,
                        color: Color::WHITE,
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::CloseStoreAuth);

            column![
                head,
                summary,
                row![Space::with_width(Length::Fill), done_btn],
            ]
            .spacing(16)
            .into()
        }
        StoreAuthPhase::AccountMenu => {
            let head = row![
                column![
                    text(match lang {
                        Lang::En => format!("{store_name} Account"),
                        Lang::It => format!("Account {store_name}"),
                    })
                    .size(21)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(match lang {
                        Lang::En => format!("Connected · {linked_count} owned games synced"),
                        Lang::It => format!("Collegato · {linked_count} giochi sincronizzati"),
                    })
                    .size(13)
                    .color(Color::from_rgb(0.663, 0.863, 0.800)),
                ]
                .spacing(3)
                .width(Length::Fill),
                close_pill,
            ]
            .align_y(Alignment::Center);

            let info_card = container(
                text(i18n::t(
                    lang,
                    "Switch to a different account via sign-in window, or disconnect your saved session from Gameshelf.",
                    "Accedi di nuovo per cambiare account, oppure scollega la sessione salvata da Gameshelf.",
                ))
                .size(13.5)
                .line_height(1.45)
                .color(theme::TEXT_MUTED),
            )
            .width(Length::Fill)
            .padding([14, 16])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.137, 0.110, 0.188))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.085),
                },
                ..Default::default()
            });

            let actions = row![
                pill_btn(
                    i18n::t(lang, "SIGN IN AGAIN", "ACCEDI DI NUOVO").to_string(),
                    focus == 0,
                    true,
                    false,
                    Some(Message::StartStoreWebAuth(provider)),
                ),
                pill_btn(
                    i18n::t(lang, "DISCONNECT", "SCOLLEGA").to_string(),
                    focus == 1,
                    false,
                    true,
                    Some(Message::UnlinkStoreAccount(provider)),
                ),
                Space::with_width(Length::Fill),
                pill_btn(
                    i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                    focus == 2,
                    false,
                    false,
                    Some(Message::CloseStoreAuth),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            column![head, info_card, actions].spacing(16).into()
        }
        StoreAuthPhase::Error(err_msg) => {
            let head = row![
                column![
                    text(match lang {
                        Lang::En => format!("{store_name} Sign-In"),
                        Lang::It => format!("Accesso {store_name}"),
                    })
                    .size(21)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "Could not complete sign-in automatically",
                        "Impossibile completare l'accesso automatico",
                    ))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(3)
                .width(Length::Fill),
                close_pill,
            ]
            .align_y(Alignment::Center);

            let warn_box = container(
                text(err_msg)
                    .size(13)
                    .line_height(1.45)
                    .color(Color::from_rgb(0.992, 0.820, 0.360)),
            )
            .width(Length::Fill)
            .padding([12, 14])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.984, 0.749, 0.141, 0.13))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.984, 0.749, 0.141, 0.42),
                },
                ..Default::default()
            });

            let actions = row![
                pill_btn(
                    i18n::t(lang, "TRY AGAIN", "RIPROVA").to_string(),
                    focus == 0,
                    true,
                    false,
                    Some(Message::StartStoreWebAuth(provider)),
                ),
                pill_btn(
                    i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                    focus == 1,
                    false,
                    false,
                    Some(Message::CloseStoreAuth),
                ),
                Space::with_width(Length::Fill),
                button(
                    text(if app.store_auth_show_manual {
                        i18n::t(lang, "HIDE MANUAL ENTRY", "NASCONDI MANUALE")
                    } else {
                        i18n::t(lang, "ENTER CODE MANUALLY", "INSERISCI CODICE")
                    })
                    .size(12)
                    .font(theme::font_semibold())
                    .wrapping(Wrapping::None)
                    .color(theme::TEXT_MUTED),
                )
                .padding([6, 10])
                .style(|_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: if hov {
                            Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.07)))
                        } else {
                            None
                        },
                        text_color: theme::TEXT_MUTED,
                        border: Border {
                            radius: 8.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::ToggleStoreAuthManualFallback),
            ]
            .spacing(10)
            .align_y(Alignment::Center);

            let mut col = column![head, warn_box, actions].spacing(14);
            if app.store_auth_show_manual {
                let code_input = text_input(
                    i18n::t(
                        lang,
                        "Paste redirect link or authorization code…",
                        "Incolla link di ritorno o codice di autorizzazione…",
                    ),
                    &app.store_auth_code,
                ).secure(true)
                .on_input(Message::StoreAuthCodeChanged)
                .on_submit(Message::SubmitStoreAuth)
                .padding([9, 14])
                .size(14)
                .width(Length::Fill);

                let can_submit = !app.store_auth_busy && !app.store_auth_code.trim().is_empty();
                col = col.push(
                    column![
                        row![
                            pill_btn(
                                i18n::t(lang, "OPEN BROWSER", "APRI BROWSER").to_string(),
                                focus == 2,
                                false,
                                false,
                                Some(Message::OpenStoreAuthBrowser),
                            ),
                            pill_btn(
                                i18n::t(lang, "KEYBOARD", "TASTIERA").to_string(),
                                focus == 3,
                                false,
                                false,
                                Some(Message::OpenKeyboard(KeyboardTarget::StoreAuthCode)),
                            ),
                            Space::with_width(Length::Fill),
                            pill_btn(
                                i18n::t(lang, "SYNC & LINK", "SINCRONIZZA").to_string(),
                                focus == 4,
                                can_submit,
                                false,
                                can_submit.then_some(Message::SubmitStoreAuth),
                            ),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        code_input,
                    ]
                    .spacing(10),
                );
            }
            col.into()
        }
    };

    let card_w = match app.store_auth_phase {
        StoreAuthPhase::SigningIn => 600.0,
        _ => 560.0,
    };

    let panel = container(panel_inner)
        .width(Length::Fixed(card_w))
        .max_width(card_w)
        .padding([24, 26])
        .style(move |_| theme::modal_shell_style(preset));

    modal_backdrop(
        panel.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.84),
        Message::CloseStoreAuth,
    )
}

fn render_import_stores_modal<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let focus = app.import_stores_focus;
    let playnite_found = crate::scanners::stores::detect_playnite_library_dir().is_some();
    let galaxy_found = crate::scanners::stores::detect_galaxy_db_path().is_some();

    let status_pill = |label: &'a str, mint: bool, amber: bool| {
        let (fg, bg, bd) = if mint {
            (
                Color::from_rgb(0.663, 0.863, 0.800),
                Color::from_rgba(0.663, 0.863, 0.800, 0.14),
                Color::from_rgba(0.663, 0.863, 0.800, 0.42),
            )
        } else if amber {
            (
                Color::from_rgb(0.992, 0.820, 0.360),
                Color::from_rgba(0.984, 0.749, 0.141, 0.14),
                Color::from_rgba(0.984, 0.749, 0.141, 0.42),
            )
        } else {
            (
                theme::TEXT_MUTED,
                Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            )
        };
        container(
            text(label)
                .size(11)
                .font(theme::font_bold())
                .wrapping(Wrapping::None)
                .color(fg),
        )
        .padding([4, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: bd,
            },
            ..Default::default()
        })
    };

    let action_btn = |label: &'a str, primary: bool, enabled: bool, msg: Message| -> Element<'a, Message> {
        let mut b = button(
            container(
                text(label)
                    .size(12.5)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(if primary && enabled {
                        Color::from_rgb(0.10, 0.08, 0.14)
                    } else if enabled {
                        Color::WHITE
                    } else {
                        theme::TEXT_MUTED
                    }),
            )
            .height(Length::Fixed(36.0))
            .center_y(36.0),
        )
        .height(Length::Fixed(36.0))
        .padding([0, 16])
        .style(move |_, status| {
            let hov = enabled && matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if primary && enabled {
                    if hov {
                        Color::WHITE
                    } else {
                        pal.accent_bright
                    }
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.08 })
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 10.0.into(),
                    width: 1.0,
                    color: if hov {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                    },
                },
                ..Default::default()
            }
        });
        if enabled {
            b = b.on_press(msg);
        }
        b.into()
    };

    let row_card = |idx: usize,
                    title: &'a str,
                    badge: Element<'a, Message>,
                    sub: &'a str,
                    right: Element<'a, Message>| {
        let is_focused = focus == idx;
        container(
            row![
                column![
                    row![
                        text(title)
                            .size(15.5)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                        badge,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(sub).size(12.5).color(theme::TEXT_MUTED),
                ]
                .spacing(4)
                .width(Length::Fill),
                right,
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([15, 18])
        .style(move |_| container::Style {
            background: Some(Background::Color(if is_focused {
                Color::from_rgb(0.173, 0.137, 0.235)
            } else {
                Color::from_rgb(0.133, 0.106, 0.184)
            })),
            border: Border {
                radius: 14.0.into(),
                width: if is_focused { 1.8 } else { 1.0 },
                color: if is_focused {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.085)
                },
            },
            ..Default::default()
        })
    };

    let back_btn = button(
        container(
            row![
                prompts::btn_text(
                    app.controller_brand,
                    prompts::PromptBtn::Back,
                    Color::from_rgb(0.95, 0.45, 0.55),
                    12.5,
                ),
                text(i18n::t(lang, "BACK", "INDIETRO"))
                    .size(12.5)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(Color::WHITE),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(34.0))
        .center_y(34.0),
    )
    .height(Length::Fixed(34.0))
    .padding([0, 14])
    .style(|_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                if hov { 0.16 } else { 0.08 },
            ))),
            text_color: Color::WHITE,
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: if hov {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                },
            },
            ..Default::default()
        }
    })
    .on_press(Message::CloseImportStores);

    let header = row![
        column![
            text(i18n::t(
                lang,
                "UBISOFT CONNECT & EA APP · ZERO RAW JSON",
                "UBISOFT CONNECT & EA APP · ZERO FILE JSON",
            ))
            .size(11.5)
            .font(theme::font_bold())
            .color(Color::from_rgb(0.992, 0.820, 0.360)),
            text(i18n::t(
                lang,
                "Import Owned Ubisoft & EA Libraries",
                "Importa Librerie Ubisoft ed EA",
            ))
            .size(22)
            .font(theme::font_bold())
            .color(Color::WHITE),
            text(i18n::t(
                lang,
                "Ubisoft and EA do not offer a public OAuth API like Epic or GOG, so Gameshelf reads apps you may already have on this PC.",
                "Ubisoft ed EA non offrono API OAuth pubbliche come Epic o GOG: Gameshelf legge direttamente le librerie già presenti su questo PC.",
            ))
            .size(13)
            .line_height(1.4)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill),
        back_btn,
    ]
    .spacing(16)
    .align_y(Alignment::Start);

    let enabled = !app.import_stores_busy;
    let r0 = row_card(
        0,
        i18n::t(lang, "Import from Playnite Database", "Importa da Database Playnite"),
        status_pill(
            if playnite_found {
                i18n::t(lang, "DETECTED ON PC", "RILEVATO")
            } else {
                i18n::t(lang, "NOT FOUND", "NON TROVATO")
            },
            playnite_found,
            false,
        )
        .into(),
        i18n::t(
            lang,
            "Reads your existing Playnite library directly and imports Ubisoft & EA titles automatically.",
            "Legge la tua libreria Playnite locale e importa automaticamente i giochi Ubisoft ed EA.",
        ),
        action_btn(
            i18n::t(lang, "IMPORT FROM PLAYNITE", "IMPORTA DA PLAYNITE"),
            playnite_found,
            enabled && playnite_found,
            Message::ImportFromPlaynite,
        ),
    );

    let r1 = row_card(
        1,
        i18n::t(lang, "Import from GOG Galaxy 2.0", "Importa da GOG Galaxy 2.0"),
        status_pill(
            if galaxy_found {
                i18n::t(lang, "DETECTED ON PC", "RILEVATO")
            } else {
                i18n::t(lang, "NOT FOUND", "NON TROVATO")
            },
            galaxy_found,
            false,
        )
        .into(),
        i18n::t(
            lang,
            "Reads GOG Galaxy's local database (galaxy-2.0.db) if you linked Ubisoft or EA there before.",
            "Legge il database locale di GOG Galaxy (galaxy-2.0.db) se avevi già collegato Ubisoft o EA.",
        ),
        action_btn(
            i18n::t(lang, "IMPORT FROM GALAXY", "IMPORTA DA GALAXY"),
            galaxy_found && !playnite_found,
            enabled && galaxy_found,
            Message::ImportFromGalaxy,
        ),
    );

    let r2 = row_card(
        2,
        i18n::t(
            lang,
            "Scan Local Launcher Cache + Manual Add",
            "Scansione Cache Locale + Aggiunta Manuale",
        ),
        status_pill(
            i18n::t(lang, "ALWAYS AVAILABLE", "SEMPRE DISPONIBILE"),
            false,
            true,
        )
        .into(),
        i18n::t(
            lang,
            "Reads local Ubisoft/EA launcher caches automatically, or pick any game by name from our online search.",
            "Scansiona le cache locali di Ubisoft/EA o aggiungi qualsiasi titolo per nome dalla ricerca online.",
        ),
        row![
            action_btn(
                i18n::t(lang, "SCAN CACHE", "SCANSIONA CACHE"),
                false,
                enabled,
                Message::ScanLocalStoreCaches,
            ),
            action_btn(
                i18n::t(lang, "ADD MANUALLY", "AGGIUNGI A MANO"),
                true,
                enabled,
                Message::OpenAddOwnedGame,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    );

    let mut content = column![header, r0, r1, r2].spacing(12);
    if app.import_stores_busy {
        content = content.push(
            canvas(LaunchPulseBar {
                phase: app.launch_phase,
                preset,
            })
            .width(Length::Fill)
            .height(Length::Fixed(6.0)),
        );
    }
    if let Some((ok, msg)) = &app.import_stores_status {
        let fg = if *ok {
            Color::from_rgb(0.663, 0.863, 0.800)
        } else {
            Color::from_rgb(0.992, 0.820, 0.360)
        };
        let bg = if *ok {
            Color::from_rgba(0.663, 0.863, 0.800, 0.12)
        } else {
            Color::from_rgba(0.984, 0.749, 0.141, 0.12)
        };
        let bd = if *ok {
            Color::from_rgba(0.663, 0.863, 0.800, 0.42)
        } else {
            Color::from_rgba(0.984, 0.749, 0.141, 0.42)
        };
        content = content.push(
            container(text(msg).size(13).color(fg))
                .width(Length::Fill)
                .padding([10, 14])
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        radius: 10.0.into(),
                        width: 1.0,
                        color: bd,
                    },
                    ..Default::default()
                }),
        );
    }

    let panel = container(content)
        .width(Length::Fixed(860.0))
        .max_width(860.0)
        .padding([26, 28])
        .style(move |_| theme::modal_shell_style(preset));

    modal_backdrop(
        panel.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.84),
        Message::CloseImportStores,
    )
}

fn render_uninstall_modal<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let data_path = crate::storage::data_dir().to_string_lossy().to_string();
    let data_sz = if app.uninstall_data_size.is_empty() {
        "0 B".to_string()
    } else {
        app.uninstall_data_size.clone()
    };

    let close_pill = |msg: Message, label: &'a str| {
        button(
            container(
                row![
                    prompts::btn_text(
                        app.controller_brand,
                        prompts::PromptBtn::Back,
                        Color::from_rgb(0.95, 0.45, 0.55),
                        12.5,
                    ),
                    text(label)
                        .size(12.5)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(Color::WHITE),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(34.0))
            .center_y(34.0),
        )
        .height(Length::Fixed(34.0))
        .padding([0, 14])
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
        .on_press(msg)
    };

    let danger_fg = Color::from_rgb(0.996, 0.643, 0.686);
    let danger_bg = Color::from_rgba(0.957, 0.247, 0.369, 0.16);
    let danger_bd = Color::from_rgba(0.996, 0.643, 0.686, 0.45);

    let content: Element<'_, Message> = match app.uninstall_step {
        UninstallStep::Choose => {
            let keep_focus = app.uninstall_focus == 0;
            let delete_focus = app.uninstall_focus == 1;

            let keep_pill = container(
                text(i18n::t(
                    lang,
                    "RECOMMENDED · KEEP DATA",
                    "CONSIGLIATO · MANTIENI DATI",
                ))
                .size(11)
                .font(theme::font_bold())
                .wrapping(Wrapping::None)
                .color(pal.accent_bright),
            )
            .padding([3, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    pal.accent.r,
                    pal.accent.g,
                    pal.accent.b,
                    0.16,
                ))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: pal.accent_bright,
                },
                ..Default::default()
            });

            let keep_btn = button(
                container(
                    text(i18n::t(
                        lang,
                        "UNINSTALL & KEEP DATA",
                        "DISINSTALLA E MANTIENI DATI",
                    ))
                    .size(13)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(Color::WHITE),
                )
                .width(Length::Fill)
                .height(Length::Fixed(38.0))
                .center_x(Length::Fill)
                .center_y(38.0),
            )
            .width(Length::Fill)
            .height(Length::Fixed(38.0))
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(Color::from_rgb(
                        (0.25 + pal.accent.r * 0.25).min(0.62),
                        (0.18 + pal.accent.g * 0.22).min(0.55),
                        (0.38 + pal.accent.b * 0.28).min(0.75),
                    ))),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 10.0.into(),
                        width: if keep_focus || hov { 1.8 } else { 1.2 },
                        color: if keep_focus || hov {
                            Color::WHITE
                        } else {
                            pal.accent_bright
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::ChooseUninstallKeep);

            let keep_card = container(
                column![
                    keep_pill,
                    text(i18n::t(
                        lang,
                        "Uninstall & Keep My Data",
                        "Disinstalla mantenendo i dati",
                    ))
                    .size(18)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(match lang {
                        Lang::En => format!(
                            "• Removes Gameshelf.exe & shortcuts\n• Keeps GameshelfData ({data_sz}): settings, categories, covers, wallpapers & playtime\n• Reinstalling later restores your shelf automatically"
                        ),
                        Lang::It => format!(
                            "• Rimuove Gameshelf.exe e collegamenti\n• Mantiene GameshelfData ({data_sz}): impostazioni, categorie, copertine, sfondi e ore di gioco\n• Reinstallando ritrovi subito tutta la libreria"
                        ),
                    })
                    .size(13)
                    .line_height(1.45)
                    .color(theme::TEXT_MUTED),
                    Space::with_height(Length::Fill),
                    keep_btn,
                ]
                .spacing(10),
            )
            .width(Length::FillPortion(1))
            .height(Length::Fixed(242.0))
            .padding(18)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(
                    (0.14 + pal.accent.r * 0.08).min(0.28),
                    (0.11 + pal.accent.g * 0.07).min(0.25),
                    (0.21 + pal.accent.b * 0.09).min(0.36),
                ))),
                border: Border {
                    radius: 16.0.into(),
                    width: if keep_focus { 2.0 } else { 1.4 },
                    color: if keep_focus { Color::WHITE } else { pal.accent_bright },
                },
                ..Default::default()
            });

            let del_pill = container(
                text(i18n::t(lang, "FULL REMOVAL", "RIMOZIONE COMPLETA"))
                    .size(11)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(danger_fg),
            )
            .padding([3, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(danger_bg)),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: danger_bd,
                },
                ..Default::default()
            });

            let del_btn = button(
                container(
                    text(i18n::t(lang, "DELETE EVERYTHING", "ELIMINA TUTTO"))
                        .size(13)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(danger_fg),
                )
                .width(Length::Fill)
                .height(Length::Fixed(38.0))
                .center_x(Length::Fill)
                .center_y(38.0),
            )
            .width(Length::Fill)
            .height(Length::Fixed(38.0))
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov || delete_focus {
                        Color::from_rgba(0.957, 0.247, 0.369, 0.26)
                    } else {
                        danger_bg
                    })),
                    text_color: danger_fg,
                    border: Border {
                        radius: 10.0.into(),
                        width: if delete_focus || hov { 1.8 } else { 1.2 },
                        color: if delete_focus || hov {
                            Color::WHITE
                        } else {
                            danger_bd
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::ChooseUninstallDeleteAll);

            let del_card = container(
                column![
                    del_pill,
                    text(i18n::t(
                        lang,
                        "Uninstall & Delete Everything",
                        "Disinstalla ed elimina tutto",
                    ))
                    .size(18)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(match lang {
                        Lang::En => format!(
                            "• Removes Gameshelf.exe & shortcuts\n• Permanently deletes GameshelfData ({data_sz}): config, playtime history, known games, covers, wallpapers & logs"
                        ),
                        Lang::It => format!(
                            "• Rimuove Gameshelf.exe e collegamenti\n• Elimina definitivamente GameshelfData ({data_sz}): configurazione, cronologia, giochi salvati, copertine, sfondi e log"
                        ),
                    })
                    .size(13)
                    .line_height(1.45)
                    .color(theme::TEXT_MUTED),
                    Space::with_height(Length::Fill),
                    del_btn,
                ]
                .spacing(10),
            )
            .width(Length::FillPortion(1))
            .height(Length::Fixed(242.0))
            .padding(18)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.141, 0.114, 0.188))),
                border: Border {
                    radius: 16.0.into(),
                    width: if delete_focus { 2.0 } else { 1.2 },
                    color: if delete_focus {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                    },
                },
                ..Default::default()
            });

            let reassure = container(
                text(i18n::t(
                    lang,
                    "Your actual games and Steam, Epic, GOG, Ubisoft, EA, or Xbox libraries are never touched or deleted.",
                    "I tuoi giochi reali e le librerie Steam, Epic, GOG, Ubisoft, EA o Xbox non vengono mai toccati.",
                ))
                .size(13)
                .color(theme::TEXT_MUTED),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                },
                ..Default::default()
            });

            let panel = container(
                column![
                    row![
                        column![
                            text(i18n::t(lang, "CLEAN UNINSTALL", "DISINSTALLAZIONE PULITA"))
                                .size(11.5)
                                .font(theme::font_bold())
                                .color(pal.accent_bright),
                            text(i18n::t(
                                lang,
                                "How would you like to uninstall Gameshelf?",
                                "Come vuoi disinstallare Gameshelf?",
                            ))
                            .size(22)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                            text(i18n::t(
                                lang,
                                "Choose whether to keep your saved library data for a future reinstall or remove everything.",
                                "Scegli se conservare i dati della libreria per il futuro o rimuovere tutto dal PC.",
                            ))
                            .size(13.5)
                            .color(theme::TEXT_MUTED),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        close_pill(
                            Message::CloseUninstallModal,
                            i18n::t(lang, "CLOSE", "CHIUDI"),
                        ),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Start),
                    row![keep_card, del_card].spacing(16),
                    reassure,
                ]
                .spacing(16),
            )
            .width(Length::Fixed(780.0))
            .max_width(780.0)
            .padding([24, 26])
            .style(move |_| theme::modal_shell_style(preset));
            panel.into()
        }
        UninstallStep::ConfirmDeleteAll => {
            let cancel_focus = app.uninstall_focus == 0;
            let confirm_focus = app.uninstall_focus == 1;

            let cancel_btn = button(
                container(
                    text(i18n::t(lang, "CANCEL", "ANNULLA"))
                        .size(13)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(Color::WHITE),
                )
                .height(Length::Fixed(38.0))
                .center_y(38.0),
            )
            .height(Length::Fixed(38.0))
            .padding([0, 18])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        1.0,
                        1.0,
                        1.0,
                        if cancel_focus || hov { 0.16 } else { 0.08 },
                    ))),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 10.0.into(),
                        width: if cancel_focus { 2.0 } else { 1.0 },
                        color: if cancel_focus || hov {
                            Color::WHITE
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.20)
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::CancelUninstallDeleteConfirm);

            let confirm_btn = button(
                container(
                    text(i18n::t(
                        lang,
                        "DELETE EVERYTHING & UNINSTALL",
                        "ELIMINA TUTTO E DISINSTALLA",
                    ))
                    .size(13)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(danger_fg),
                )
                .height(Length::Fixed(38.0))
                .center_y(38.0),
            )
            .height(Length::Fixed(38.0))
            .padding([0, 18])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if confirm_focus || hov {
                        Color::from_rgba(0.957, 0.247, 0.369, 0.28)
                    } else {
                        danger_bg
                    })),
                    text_color: danger_fg,
                    border: Border {
                        radius: 10.0.into(),
                        width: if confirm_focus { 2.0 } else { 1.2 },
                        color: if confirm_focus || hov {
                            Color::WHITE
                        } else {
                            danger_bd
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::ConfirmUninstallDeleteAll);

            let details_box = container(
                column![
                    row![
                        text(i18n::t(lang, "Folder: ", "Cartella: "))
                            .size(13)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                        text(data_path).size(13).color(danger_fg),
                    ],
                    text(match lang {
                        Lang::En => format!(
                            "Includes: config.json, history.json, known-owned.json, covers & wallpapers ({data_sz}), linked store sessions, logs"
                        ),
                        Lang::It => format!(
                            "Include: config.json, history.json, known-owned.json, copertine e sfondi ({data_sz}), sessioni store, log"
                        ),
                    })
                    .size(13)
                    .color(theme::TEXT_MUTED),
                    text(i18n::t(
                        lang,
                        "Also removes: Gameshelf.exe and Gameshelf shortcuts.",
                        "Rimuove inoltre: Gameshelf.exe e collegamenti di Gameshelf.",
                    ))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(7),
            )
            .width(Length::Fill)
            .padding([14, 16])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.28))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                },
                ..Default::default()
            });

            let panel = container(
                column![
                    text(i18n::t(
                        lang,
                        "CONFIRM FULL DELETION",
                        "CONFERMA ELIMINAZIONE COMPLETA",
                    ))
                    .size(11.5)
                    .font(theme::font_bold())
                    .color(danger_fg),
                    text(i18n::t(
                        lang,
                        "Delete all Gameshelf data permanently?",
                        "Eliminare tutti i dati di Gameshelf definitivamente?",
                    ))
                    .size(22)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "This cannot be undone. Everything inside your GameshelfData folder will be removed right after closing.",
                        "Questa operazione è irreversibile. Tutto il contenuto di GameshelfData verrà rimosso alla chiusura.",
                    ))
                    .size(13.5)
                    .color(theme::TEXT_MUTED),
                    details_box,
                    row![Space::with_width(Length::Fill), cancel_btn, confirm_btn]
                        .spacing(12)
                        .align_y(Alignment::Center),
                ]
                .spacing(14),
            )
            .width(Length::Fixed(590.0))
            .max_width(590.0)
            .padding([24, 26])
            .style(move |_| theme::modal_shell_style(preset));
            panel.into()
        }
        UninstallStep::Running => {
            let mint = Color::from_rgb(0.663, 0.863, 0.800);
            let finish_btn = button(
                container(
                    text(i18n::t(lang, "FINISH & CLOSE", "TERMINA E CHIUDI"))
                        .size(13)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(Color::WHITE),
                )
                .height(Length::Fixed(38.0))
                .center_y(38.0),
            )
            .height(Length::Fixed(38.0))
            .padding([0, 20])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(Color::from_rgb(
                        (0.25 + pal.accent.r * 0.25).min(0.62),
                        (0.18 + pal.accent.g * 0.22).min(0.55),
                        (0.38 + pal.accent.b * 0.28).min(0.75),
                    ))),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 10.0.into(),
                        width: if hov { 2.0 } else { 1.4 },
                        color: if hov { Color::WHITE } else { pal.accent_bright },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::FinishUninstallAndExit);

            let bar = canvas(GradientProgressBar {
                ratio: 1.0,
                height: 10.0,
            })
            .width(Length::Fill)
            .height(10);

            let data_line = if app.uninstall_delete_data {
                match lang {
                    Lang::En => format!("2. Remove GameshelfData ({data_sz}) — Queued on exit"),
                    Lang::It => format!("2. Rimuovi GameshelfData ({data_sz}) — In coda alla chiusura"),
                }
            } else {
                match lang {
                    Lang::En => format!("2. Keep GameshelfData ({data_sz}) — Preserved safely"),
                    Lang::It => format!("2. Mantieni GameshelfData ({data_sz}) — Conservato"),
                }
            };

            let steps_box = container(
                column![
                    text(i18n::t(
                        lang,
                        "1. Remove Start Menu / Desktop shortcuts — Done",
                        "1. Rimuovi collegamenti Desktop / Start — Fatto",
                    ))
                    .size(13)
                    .color(mint),
                    text(data_line).size(13).color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "3. Delete Gameshelf.exe after process closes — Queued on exit",
                        "3. Elimina Gameshelf.exe dopo l'uscita — In coda alla chiusura",
                    ))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(7),
            )
            .width(Length::Fill)
            .padding([14, 16])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.28))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                },
                ..Default::default()
            });

            let panel = container(
                column![
                    text(i18n::t(lang, "UNINSTALL READY", "DISINSTALLAZIONE PRONTA"))
                        .size(11.5)
                        .font(theme::font_bold())
                        .color(mint),
                    text(i18n::t(
                        lang,
                        "Cleaning up Gameshelf…",
                        "Pulizia di Gameshelf…",
                    ))
                    .size(22)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "Gameshelf will close now and a brief silent cleanup will remove the executable and selected files.",
                        "Gameshelf si chiuderà ora e completerà in silenzio la rimozione dei file selezionati.",
                    ))
                    .size(13.5)
                    .color(theme::TEXT_MUTED),
                    bar,
                    steps_box,
                    row![Space::with_width(Length::Fill), finish_btn]
                        .align_y(Alignment::Center),
                ]
                .spacing(14),
            )
            .width(Length::Fixed(580.0))
            .max_width(580.0)
            .padding([24, 26])
            .style(move |_| theme::modal_shell_style(preset));
            panel.into()
        }
    };

    modal_backdrop(
        content,
        Color::from_rgba(0.03, 0.02, 0.05, 0.84),
        Message::CloseUninstallModal,
    )
}

fn render_install_confirm_modal<'a>(app: &'a GameshelfApp, gid: &'a str) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let Some(game) = app.games.iter().find(|g| g.id == gid) else {
        return modal_backdrop(
            Space::with_width(0).into(),
            Color::from_rgba(0.03, 0.02, 0.05, 0.84),
            Message::CloseInstallConfirm,
        );
    };

    let def_pal = default_art::resolve_palette(app, game);
    let cover_key_norm = (game.id.clone(), false);
    let cover_key_desat = (game.id.clone(), true);
    let cover_inner: Element<'a, Message> = if let Some(handle) = app
        .cover_handles
        .get(&cover_key_norm)
        .or_else(|| app.cover_handles.get(&cover_key_desat))
    {
        image(handle.clone())
            .width(Length::Fixed(104.0))
            .height(Length::Fixed(148.0))
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        default_art::cover_view(game, def_pal, lang, 104.0, 148.0, 10.0, 1.0, true)
    };
    let cover_box = container(cover_inner)
        .width(Length::Fixed(104.0))
        .height(Length::Fixed(148.0))
        .clip(true)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.09, 0.07, 0.14))),
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            },
            ..Default::default()
        });

    let est_bytes = app.install_confirm_estimated_bytes;
    let size_txt = if est_bytes > 0 {
        format!("{} {}",i18n::t(lang,"Estimated storage","Spazio stimato"),crate::storage::format_bytes(est_bytes))
    } else if app.install_confirm_size_loading {
        i18n::t(lang, "Checking size…", "Verifica dimensione…").to_string()
    } else {
        i18n::t(
            lang,
            "Size calculated by store on install",
            "Dimensione calcolata dallo store all'avvio",
        )
        .to_string()
    };

    let store_name = match game.source {
        GameSource::Steam => "STEAM",
        GameSource::Epic => "EPIC GAMES",
        GameSource::Gog => "GOG GALAXY",
        GameSource::Ubisoft => "UBISOFT",
        GameSource::Ea => "EA APP",
        GameSource::Xbox => "XBOX",
        GameSource::Minecraft => "MINECRAFT",
        GameSource::Rockstar => "ROCKSTAR",
        GameSource::BattleNet => "BATTLE.NET",
        GameSource::Riot => "RIOT",
        GameSource::HoyoPlay => "HOYOPLAY",
        GameSource::Itch => "ITCH.IO",
        GameSource::Custom => "PC",
        GameSource::Emulator => "EMULATOR",
    };

    let store_pill = container(
        text(store_name)
            .size(11.5)
            .font(theme::font_bold())
            .wrapping(Wrapping::None)
            .color(Color::WHITE),
    )
    .padding([4, 10])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            pal.accent.r,
            pal.accent.g,
            pal.accent.b,
            0.25,
        ))),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: pal.accent_bright,
        },
        ..Default::default()
    });

    let header = row![
        cover_box,
        column![
            text(i18n::t(lang, "INSTALL GAME", "INSTALLA GIOCO"))
                .size(11.5)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            text(&game.title)
                .size(22)
                .font(theme::font_bold())
                .color(Color::WHITE),
            row![
                store_pill,
                text(size_txt)
                    .size(13.5)
                    .font(theme::font_semibold())
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::Fill),
    ]
    .spacing(18)
    .align_y(Alignment::Center);

    let drives = &app.install_confirm_drives;
    let d_len = drives.len();
    let sel_idx = app.install_confirm_drive_idx.min(d_len.saturating_sub(1));

    let mut drives_col = column![
        text(if game.source==GameSource::Steam {i18n::t(lang, "INSTALL LOCATION", "PERCORSO DI INSTALLAZIONE")}else{i18n::t(lang,"CHOOSE LOCATION IN THE LAUNCHER","SCEGLI IL PERCORSO NEL LAUNCHER")})
            .size(11.5)
            .font(theme::font_bold())
            .color(theme::TEXT_MUTED),
    ]
    .spacing(8);

    for (i, d) in drives.iter().enumerate() {
        let is_selected = i == sel_idx;
        let is_focused = app.install_confirm_focus == i;
        let free_str = crate::storage::format_bytes(d.free_bytes);
        let total_str = crate::storage::format_bytes(d.total_bytes);
        let row_elem = button(
            container(
                row![
                    container(Space::with_width(0))
                        .width(Length::Fixed(10.0))
                        .height(Length::Fixed(10.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if is_selected {
                                pal.accent_bright
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                            })),
                            border: Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    text(&d.label)
                        .size(14.5)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(Color::WHITE)
                        .width(Length::Fill),
                    text(match lang {
                        Lang::En => format!("{free_str} free / {total_str}"),
                        Lang::It => format!("{free_str} liberi / {total_str}"),
                    })
                    .size(13)
                    .wrapping(Wrapping::None)
                    .color(if is_selected { pal.accent_bright } else { theme::TEXT_MUTED }),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(42.0))
            .center_y(42.0),
        )
        .width(Length::Fill)
        .padding([0, 14])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if is_selected || is_focused || hov {
                    Color::from_rgb(0.18, 0.14, 0.26)
                } else {
                    Color::from_rgb(0.125, 0.098, 0.175)
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 10.0.into(),
                    width: if is_focused { 2.0 } else { 1.0 },
                    color: if is_focused {
                        Color::WHITE
                    } else if is_selected {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::SelectInstallDrive(i));
        drives_col = drives_col.push(row_elem);
    }

    // S2 — Breathing Aurora Storage Allocation Bar (true rounded ends, subtle internal ticks, NO vertical divider)
    let storage_bar_block: Element<'a, Message> = if let Some(sel) = drives.get(sel_idx) {
        let total = sel.total_bytes.max(1);
        let used = sel.total_bytes.saturating_sub(sel.free_bytes);
        let alloc = est_bytes.min(sel.free_bytes);
        let remain_free = sel.free_bytes.saturating_sub(alloc);

        let used_ratio = if sel.total_bytes == 0 {
            0.0
        } else {
            (used as f64 / total as f64) as f32
        };
        let alloc_ratio = if sel.total_bytes == 0 || est_bytes == 0 {
            0.0
        } else {
            (alloc as f64 / total as f64) as f32
        };

        let track = container(
            canvas(theme::StorageAllocationBar {
                used_ratio,
                alloc_ratio,
                phase: app.wave_time * 0.38,
                preset,
            })
            .width(Length::Fill)
            .height(Length::Fixed(20.0)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(20.0))
        .clip(true);

        let summary_txt = if est_bytes > 0 {
            match lang {
                Lang::En => format!(
                    "After install: {} free of {}",
                    crate::storage::format_bytes(remain_free),
                    crate::storage::format_bytes(sel.total_bytes),
                ),
                Lang::It => format!(
                    "Dopo l'installazione: {} liberi su {}",
                    crate::storage::format_bytes(remain_free),
                    crate::storage::format_bytes(sel.total_bytes),
                ),
            }
        } else {
            match lang {
                Lang::En => format!(
                    "Available on drive: {} free of {}",
                    crate::storage::format_bytes(sel.free_bytes),
                    crate::storage::format_bytes(sel.total_bytes),
                ),
                Lang::It => format!(
                    "Disponibile sul disco: {} liberi su {}",
                    crate::storage::format_bytes(sel.free_bytes),
                    crate::storage::format_bytes(sel.total_bytes),
                ),
            }
        };

        column![
            track,
            text(summary_txt).size(12.5).color(theme::TEXT_MUTED),
        ]
        .spacing(8)
        .into()
    } else {
        Space::with_height(0).into()
    };

    let shortcut_toggle = |focus_idx: usize, label: &'a str, active: bool, msg: Message| -> Element<'a, Message> {
        let focused = app.install_confirm_focus == focus_idx;
        let pill = container(
            text(if active {
                i18n::t(lang, "ON", "SI")
            } else {
                i18n::t(lang, "OFF", "NO")
            })
            .size(11.5)
            .font(theme::font_bold())
            .wrapping(Wrapping::None)
            .color(if active { Color::WHITE } else { theme::TEXT_MUTED }),
        )
        .padding([4, 11])
        .style(move |_| container::Style {
            background: Some(Background::Color(if active {
                pal.accent
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
            })),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

        button(
            container(
                row![
                    text(label)
                        .size(14)
                        .font(theme::font_semibold())
                        .wrapping(Wrapping::None)
                        .color(Color::WHITE)
                        .width(Length::Fill),
                    pill,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(42.0))
            .center_y(42.0),
        )
        .width(Length::Fill)
        .padding([0, 14])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if focused || hov {
                    Color::from_rgb(0.18, 0.14, 0.26)
                } else {
                    Color::from_rgb(0.125, 0.098, 0.175)
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 10.0.into(),
                    width: if focused { 2.0 } else { 1.0 },
                    color: if focused {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
    };

    let desk_btn = shortcut_toggle(
        d_len,
        i18n::t(lang, "Create Desktop shortcut", "Crea collegamento sul Desktop"),
        app.install_confirm_desktop_shortcut,
        Message::ToggleInstallDesktopShortcut(!app.install_confirm_desktop_shortcut),
    );
    let start_btn = shortcut_toggle(
        d_len + 1,
        i18n::t(lang, "Create Start Menu shortcut", "Crea collegamento nel Menu Start"),
        app.install_confirm_start_shortcut,
        Message::ToggleInstallStartShortcut(!app.install_confirm_start_shortcut),
    );

    let cancel_focused = app.install_confirm_focus == d_len + 2;
    let is_steam=game.source==GameSource::Steam;
    let install_focused = app.install_confirm_focus == d_len + if is_steam {4} else {3};

    let cancel_btn = button(prompts::aligned_btn_content(
        Some((app.controller_brand, prompts::PromptBtn::Back, theme::TEXT_MUTED)),
        i18n::t(lang, "CANCEL", "ANNULLA"),
        13.5,
        Color::WHITE,
        46.0,
    ))
    .height(Length::Fixed(46.0))
    .padding([0, 22])
    .style(move |_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if cancel_focused || hov {
                Color::from_rgb(0.22, 0.18, 0.30)
            } else {
                Color::from_rgb(0.14, 0.11, 0.20)
            })),
            text_color: Color::WHITE,
            border: Border {
                radius: 11.0.into(),
                width: if cancel_focused { 2.2 } else { 1.0 },
                color: if cancel_focused {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                },
            },
            ..Default::default()
        }
    })
    .on_press(Message::CloseInstallConfirm);

    let queue=is_steam && app.active_downloads.iter().any(|r|r.provider==crate::provider_core::ProviderId::Steam);
    let install_btn = button(prompts::aligned_btn_content(
        Some((app.controller_brand, prompts::PromptBtn::Confirm, Color::WHITE)),
        if !is_steam {
            i18n::t(lang, "OPEN LAUNCHER", "APRI LAUNCHER")
        } else if queue {
            i18n::t(lang, "QUEUE", "IN CODA")
        } else {
            i18n::t(lang, "INSTALL", "INSTALLA")
        },
        13.5,
        Color::WHITE,
        46.0,
    ))
    .height(Length::Fixed(46.0))
    .padding([0, 24])
    .style(move |_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if install_focused || hov {
                pal.accent_bright
            } else {
                pal.accent
            })),
            text_color: Color::WHITE,
            border: Border {
                radius: 11.0.into(),
                width: if install_focused { 2.2 } else { 1.0 },
                color: if install_focused {
                    Color::WHITE
                } else {
                    pal.accent_bright
                },
            },
            ..Default::default()
        }
    })
    .on_press(if is_steam {Message::InstallSteamDesktop(true)} else {Message::ConfirmInstallGame});
    let mut buttons=row![cancel_btn,Space::with_width(Length::Fill)].spacing(8).align_y(Alignment::Center);
    let mut hint=i18n::t(lang,"Continue in the launcher. Rescan your library after installation.","Continua nel launcher. Ripeti la scansione dopo aver installato il gioco.").to_owned();
    if is_steam {
        let alternative = |idx, label: &'static str, prompt, msg| {
            let focus = app.install_confirm_focus == d_len + idx;
            button(prompts::aligned_btn_content(
                Some((app.controller_brand, prompt, pal.accent_bright)),
                label,
                13.0,
                Color::WHITE,
                46.0,
            ))
            .height(Length::Fixed(46.0))
            .padding([0, 14])
            .on_press(msg)
            .style(move|_,status|button::Style{
                background:Some(Background::Color(Color::from_rgb(0.16,0.13,0.21))),
                border:Border{width:if focus{2.0}else{1.0},radius:11.0.into(),
                    color:if focus||matches!(status,button::Status::Hovered){Color::WHITE}else{pal.accent}},
                text_color:Color::WHITE,..Default::default()
            })
        };
        buttons=buttons.push(alternative(3,"STEAM",prompts::PromptBtn::X,Message::InstallSteamDesktop(false)));
        hint=if queue {
            i18n::t(lang,"QUEUE keeps this game in Gameshelf until the current install finishes. Keep Gameshelf open. STEAM opens its dialog.",
                "IN CODA attende la fine dell’installazione. Tieni aperto Gameshelf. STEAM apre la finestra del client.")
        }else{
            i18n::t(lang,"INSTALL sends the game to Steam in the background. STEAM opens its install dialog.",
                "INSTALLA invia il gioco a Steam in background. STEAM apre la finestra di installazione.")
        }.to_string();
    }
    let buttons=buttons.push(install_btn);

    let panel = container(
        column![
            header,
            drives_col,
            storage_bar_block,
            row![desk_btn, start_btn].spacing(10).align_y(Alignment::Center),
            text(hint).size(12.5).color(theme::TEXT_MUTED),
            buttons,
        ]
        .spacing(16),
    )
    .width(Length::Fixed(640.0))
    .max_width(640.0)
    .padding([24, 26])
    .style(move |_| theme::modal_shell_style(preset));

    modal_backdrop(
        panel.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.84),
        Message::CloseInstallConfirm,
    )
}
