use crate::i18n;
use crate::model::{KeyboardTarget, Lang, PcScanKind};
use crate::scanners;
use crate::state::{GameshelfApp, Message};
use crate::theme;
use iced::widget::{button, checkbox, column, container, mouse_area, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let step = app.onboarding_step.min(2);

    let step_badge = container(
        text(match step {
            0 => i18n::t(lang, "SETUP · STEP 1 OF 3", "CONFIGURAZIONE · PASSO 1 DI 3"),
            1 => i18n::t(lang, "SETUP · STEP 2 OF 3", "CONFIGURAZIONE · PASSO 2 DI 3"),
            _ => i18n::t(lang, "SETUP · STEP 3 OF 3", "CONFIGURAZIONE · PASSO 3 DI 3"),
        })
        .size(11.5)
        .font(theme::font_bold())
        .color(Color::from_rgb(0.663, 0.863, 0.800)),
    )
    .padding([4, 10])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.663, 0.863, 0.800, 0.14))),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: Color::from_rgba(0.663, 0.863, 0.800, 0.36),
        },
        ..Default::default()
    });

    let title = match step {
        0 => i18n::t(lang, "Welcome to Gameshelf", "Benvenuto su Gameshelf"),
        1 => i18n::t(lang, "Link Your Game Launchers", "Collega i tuoi Launcher"),
        _ => i18n::t(
            lang,
            "PC Games & Emulators Found",
            "Giochi PC ed Emulatori Rilevati",
        ),
    };

    let body: Element<'_, Message> = if step == 0 {
        let lead = i18n::t(
            lang,
            "Choose the language for menus, game details, and controller prompts. You can change it anytime in Settings.",
            "Scegli la lingua per menu, dettagli dei giochi e controlli. Puoi cambiarla in qualsiasi momento nelle Impostazioni.",
        );

        let lang_card = |label: &'static str, sub: &'static str, selected: bool, target: Lang| {
            button(
                column![
                    text(label)
                        .size(16)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    text(sub).size(12).color(if selected {
                        Color::from_rgb(0.663, 0.863, 0.800)
                    } else {
                        theme::TEXT_MUTED
                    }),
                ]
                .spacing(4)
                .align_x(Alignment::Start),
            )
            .padding([14, 22])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.28)
                    } else if hov {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.10)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.05)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 14.0.into(),
                        width: if selected { 2.0 } else { 1.0 },
                        color: if selected {
                            pal.accent_bright
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SetLanguage(target))
        };

        let lang_row = row![
            lang_card(
                "English",
                i18n::t(lang, "Interface & game metadata", "Interfaccia e testi"),
                lang == Lang::En,
                Lang::En,
            ),
            lang_card(
                "Italiano",
                i18n::t(lang, "Interfaccia e testi", "Interfaccia e testi"),
                lang == Lang::It,
                Lang::It,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let footer = row![
            button(
                text(i18n::t(lang, "Skip", "Salta"))
                    .size(12.5)
                    .font(theme::font_semibold())
                    .color(theme::TEXT_MUTED),
            )
            .padding([8, 14])
            .style(|_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: if hov {
                        Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08)))
                    } else {
                        None
                    },
                    text_color: theme::TEXT_MUTED,
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OnboardingSkip),
            Space::with_width(Length::Fill),
            button(
                text(i18n::t(lang, "Next ›", "Avanti ›"))
                    .size(13)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.10, 0.08, 0.14)),
            )
            .padding([9, 20])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(
                            pal.accent_bright.r,
                            pal.accent_bright.g,
                            pal.accent_bright.b,
                            0.90,
                        )
                    })),
                    text_color: Color::from_rgb(0.10, 0.08, 0.14),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::WHITE,
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OnboardingSetStep(1)),
        ]
        .align_y(Alignment::Center);

        column![
            text(lead)
                .size(13.5)
                .line_height(1.45)
                .color(Color::from_rgb(0.88, 0.85, 0.94)),
            Space::with_height(4),
            lang_row,
            Space::with_height(6),
            footer,
        ]
        .spacing(12)
        .into()
    } else if step == 1 {
        let detected_steam = scanners::steam::resolve_steam_path(&app.config.steam);
        let steam_status = match &detected_steam {
            Some(p) => format!(
                "{}: {}",
                i18n::t(lang, "Detected", "Rilevato"),
                p.display()
            ),
            None => i18n::t(
                lang,
                "Steam folder not found automatically",
                "Cartella Steam non trovata automaticamente",
            )
            .to_string(),
        };
        let steam_status_color = if detected_steam.is_some() {
            Color::from_rgb(0.663, 0.863, 0.800)
        } else {
            theme::TEXT_MUTED
        };

        let mut steam_col = column![
            row![
                checkbox("Steam", app.config.steam.enabled).on_toggle(Message::ToggleSteam),
                Space::with_width(Length::Fill),
                text(steam_status).size(11.5).color(steam_status_color),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if app.config.steam.enabled {
            let api_status = if app.config.steam.web_api_key.trim().is_empty() {
                i18n::t(
                    lang,
                    "Optional: set Web API key to include uninstalled owned games",
                    "Opzionale: imposta chiave Web API per includere giochi posseduti non installati",
                )
            } else {
                i18n::t(lang, "Web API key configured", "Chiave Web API configurata")
            };
            steam_col = steam_col.push(
                row![
                    button(
                        text(i18n::t(lang, "Browse folder", "Sfoglia cartella"))
                            .size(12)
                            .font(theme::font_semibold()),
                    )
                    .padding([6, 12])
                    .style(move |_, _| theme::card_button_style(false, false, preset))
                    .on_press(Message::BrowseSteamFolder),
                    button(
                        text(i18n::t(lang, "Steam Web API key", "Chiave Web API Steam"))
                            .size(12)
                            .font(theme::font_semibold()),
                    )
                    .padding([6, 12])
                    .style(move |_, _| theme::card_button_style(false, false, preset))
                    .on_press(Message::OpenKeyboard(KeyboardTarget::SteamApiKey)),
                    text(api_status).size(11.5).color(theme::TEXT_MUTED),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        let steam_box = container(steam_col)
            .width(Length::Fill)
            .padding([12, 14])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                },
                ..Default::default()
            });

        let store_pill = |label: &'static str, active: bool, msg: Message| {
            button(
                text(label)
                    .size(12)
                    .font(theme::font_bold())
                    .color(if active {
                        Color::WHITE
                    } else {
                        theme::TEXT_MUTED
                    }),
            )
            .padding([7, 13])
            .style(move |_, _| theme::card_button_style(active, false, preset))
            .on_press(msg)
        };

        let mut stores_col = column![
            text(i18n::t(
                lang,
                "Select any other PC launchers you use:",
                "Seleziona gli altri launcher PC che usi:",
            ))
            .size(12.5)
            .font(theme::font_semibold())
            .color(Color::WHITE),
            row![
                store_pill(
                    "Epic Games",
                    app.config.stores.epic,
                    Message::ToggleEpic(!app.config.stores.epic),
                ),
                store_pill(
                    "GOG",
                    app.config.stores.gog,
                    Message::ToggleGog(!app.config.stores.gog),
                ),
                store_pill(
                    "Ubisoft",
                    app.config.stores.ubisoft,
                    Message::ToggleUbisoft(!app.config.stores.ubisoft),
                ),
                store_pill(
                    "EA App",
                    app.config.stores.ea,
                    Message::ToggleEa(!app.config.stores.ea),
                ),
                store_pill(
                    "Xbox",
                    app.config.stores.xbox,
                    Message::ToggleXbox(!app.config.stores.xbox),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if app.config.stores.epic {
            let epic_lbl = if app.epic_connected {
                i18n::t(lang, "Epic linked via Legendary", "Epic collegato via Legendary")
            } else {
                i18n::t(
                    lang,
                    "Optional: link Epic via Legendary (experimental)",
                    "Opzionale: collega Epic via Legendary (sperimentale)",
                )
            };
            stores_col = stores_col.push(
                row![
                    button(
                        text(i18n::t(
                            lang,
                            "Connect Epic (Legendary)",
                            "Collega Epic (Legendary)",
                        ))
                        .size(12)
                        .font(theme::font_semibold()),
                    )
                    .padding([6, 12])
                    .style(move |_, _| theme::card_button_style(false, false, preset))
                    .on_press(Message::ConnectEpicLegendary),
                    text(epic_lbl).size(11.5).color(if app.epic_connected {
                        Color::from_rgb(0.663, 0.863, 0.800)
                    } else {
                        theme::TEXT_MUTED
                    }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        stores_col = stores_col.push(
            text(i18n::t(
                lang,
                "Non-Steam stores currently scan locally installed games only.",
                "Gli store non-Steam scansionano solo i giochi installati in locale.",
            ))
            .size(11.5)
            .color(theme::TEXT_MUTED),
        );

        let stores_box = container(stores_col)
            .width(Length::Fill)
            .padding([12, 14])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                },
                ..Default::default()
            });

        let emu_toggle = checkbox(
            i18n::t(
                lang,
                "Auto-detect installed emulators & ROM folders",
                "Rileva automaticamente emulatori e cartelle ROM",
            ),
            app.config.emulators.auto_detect,
        )
        .on_toggle(Message::ToggleAutoEmulators);

        let footer = row![
            button(
                text(i18n::t(lang, "‹ Back", "‹ Indietro"))
                    .size(12.5)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.84, 0.80, 0.90)),
            )
            .padding([8, 15])
            .style(|_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OnboardingSetStep(0)),
            Space::with_width(Length::Fill),
            button(
                text(i18n::t(
                    lang,
                    "Next: Scan Other Games & Emulators ›",
                    "Avanti: Cerca Giochi ed Emulatori ›",
                ))
                .size(13)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.10, 0.08, 0.14)),
            )
            .padding([9, 20])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(
                            pal.accent_bright.r,
                            pal.accent_bright.g,
                            pal.accent_bright.b,
                            0.90,
                        )
                    })),
                    text_color: Color::from_rgb(0.10, 0.08, 0.14),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::WHITE,
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OnboardingSetStep(2)),
        ]
        .align_y(Alignment::Center);

        column![steam_box, stores_box, emu_toggle, Space::with_height(2), footer]
            .spacing(12)
            .into()
    } else {
        let checklist = render_pc_scan_list(app, 320.0);
        let selected_count = app.pc_scan_results.iter().filter(|c| c.selected).count();
        let finish_label = if selected_count > 0 {
            match lang {
                Lang::En => format!("Finish & Import ({selected_count})"),
                Lang::It => format!("Fine e Importa ({selected_count})"),
            }
        } else {
            i18n::t(
                lang,
                "Finish & Scan Library",
                "Fine e Scansiona Libreria",
            )
            .to_string()
        };

        let footer = row![
            button(
                text(i18n::t(lang, "‹ Back", "‹ Indietro"))
                    .size(12.5)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.84, 0.80, 0.90)),
            )
            .padding([8, 15])
            .style(move |_, _| theme::card_button_style(false, false, preset))
            .on_press(Message::OnboardingSetStep(1)),
            button(
                text(i18n::t(lang, "RESCAN PC", "RICERCA SUL PC"))
                    .size(12.5)
                    .font(theme::font_bold()),
            )
            .padding([8, 14])
            .style(move |_, _| theme::card_button_style(false, false, preset))
            .on_press(Message::StartPcScan),
            Space::with_width(Length::Fill),
            button(
                text(finish_label)
                    .size(13)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.10, 0.08, 0.14)),
            )
            .padding([9, 20])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hov {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(
                            pal.accent_bright.r,
                            pal.accent_bright.g,
                            pal.accent_bright.b,
                            0.90,
                        )
                    })),
                    text_color: Color::from_rgb(0.10, 0.08, 0.14),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: Color::WHITE,
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OnboardingFinish),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        column![checklist, Space::with_height(2), footer]
            .spacing(12)
            .into()
    };

    let card_w = if step == 2 {
        (app.window_size.width * 0.90).min(780.0)
    } else {
        (app.window_size.width * 0.88).min(640.0)
    };

    let card = mouse_area(
        container(
            column![
                step_badge,
                text(title).size(22).font(theme::font_bold()).color(Color::WHITE),
                body,
            ]
            .spacing(10),
        )
        .width(card_w)
        .padding([24, 26])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.118, 0.094, 0.161))),
            border: Border {
                radius: 20.0.into(),
                width: 1.4,
                color: Color::from_rgba(0.663, 0.863, 0.800, 0.42),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.78),
                offset: Vector::new(0.0, 16.0),
                blur_radius: 40.0,
            },
            ..Default::default()
        }),
    )
    .on_press(Message::Noop);

    mouse_area(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.03, 0.02, 0.05, 0.78))),
                ..Default::default()
            }),
    )
    .on_press(Message::Noop)
    .into()
}

pub fn render_pc_scan_list(app: &GameshelfApp, max_h: f32) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;

    let lead = text(i18n::t(
        lang,
        "Gameshelf checked Start Menu, Desktop, Windows Apps, Steam shortcuts, and standalone launchers (osu!, HoYoPlay, Riot, Emulators). Pick what to add:",
        "Gameshelf ha cercato tra Menu Start, Desktop, App di Windows, scorciatoie Steam e launcher autonomi (osu!, HoYoPlay, Riot, Emulatori). Scegli cosa aggiungere:",
    ))
    .size(13)
    .line_height(1.45)
    .color(theme::TEXT_MUTED);

    if app.pc_scan_running {
        return column![
            lead,
            container(
                text(i18n::t(
                    lang,
                    "Scanning your PC for standalone games & emulators…",
                    "Ricerca di giochi autonomi ed emulatori in corso…",
                ))
                .size(14.5)
                .font(theme::font_semibold())
                .color(Color::from_rgb(0.663, 0.863, 0.800)),
            )
            .width(Length::Fill)
            .padding([36, 20])
            .center_x(Length::Fill)
            .style(|_| theme::subtle_card_style()),
        ]
        .spacing(12)
        .into();
    }

    if app.pc_scan_results.is_empty() {
        return column![
            lead,
            container(
                column![
                    text(i18n::t(
                        lang,
                        "No new standalone games or emulators found automatically.",
                        "Nessun nuovo gioco autonomo o emulatore trovato automaticamente.",
                    ))
                    .size(14.5)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "You can always add any .exe or emulator folder manually from Settings › Game Stores.",
                        "Puoi sempre aggiungere a mano qualsiasi file .exe o cartella emulatore da Impostazioni › Store e Libreria.",
                    ))
                    .size(12.5)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([28, 20])
            .center_x(Length::Fill)
            .style(|_| theme::subtle_card_style()),
        ]
        .spacing(12)
        .into();
    }

    let mut list_col = column![].spacing(8);
    for (idx, item) in app.pc_scan_results.iter().enumerate() {
        let focused = app.pc_scan_focus == idx;
        let badge_txt = match &item.kind {
            PcScanKind::Emulator { console_name, .. } => {
                if item.rom_count > 0 {
                    format!("{console_name} · {} ROMs", item.rom_count)
                } else {
                    format!("{console_name} · {}", i18n::t(lang, "0 ROMs found", "0 ROM trovate"))
                }
            }
            PcScanKind::StandaloneGame => item.source_label.clone(),
        };

        let mut right_row = row![
            container(
                text(badge_txt)
                    .size(11)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.663, 0.863, 0.800)),
            )
            .padding([4, 9])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.663, 0.863, 0.800, 0.14))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.663, 0.863, 0.800, 0.32),
                },
                ..Default::default()
            }),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if matches!(item.kind, PcScanKind::Emulator { .. }) {
            let pick_lbl = if item.rom_count == 0 {
                i18n::t(lang, "PICK ROM FOLDER", "SCEGLI CARTELLA ROM")
            } else {
                i18n::t(lang, "+ ROM FOLDER", "+ CARTELLA ROM")
            };
            right_row = right_row.push(
                button(text(pick_lbl).size(11).font(theme::font_bold()))
                    .padding([5, 10])
                    .style(move |_, _| theme::card_button_style(item.rom_count == 0, false, preset))
                    .on_press(Message::BrowsePcScanEmulatorRomDir(item.id.clone())),
            );
        }

        let card_row = button(
            row![
                checkbox("", item.selected).on_toggle({
                    let cid = item.id.clone();
                    move |_| Message::TogglePcScanCandidate(cid.clone())
                }),
                column![
                    text(&item.title)
                        .size(14)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    text(truncate_path(&item.exe_path, 52))
                        .size(11)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                right_row,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 12])
        .style(move |_, _| theme::card_button_style(item.selected, focused, preset))
        .on_press(Message::TogglePcScanCandidate(item.id.clone()));

        list_col = list_col.push(card_row);
    }

    let hidden_scroll = scrollable(list_col)
        .height(Length::Fixed(max_h))
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(0).margin(0).scroller_width(0),
        ))
        .style(|_, _| theme::invisible_scrollable_style());

    column![lead, hidden_scroll].spacing(10).into()
}

/// Standalone modal for `ActiveModal::PcScan` opened anytime from Settings.
pub fn pc_scan_modal(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let selected_count = app.pc_scan_results.iter().filter(|c| c.selected).count();

    let import_lbl = match lang {
        Lang::En => format!("IMPORT SELECTED ({selected_count})"),
        Lang::It => format!("IMPORTA SELEZIONATI ({selected_count})"),
    };

    let footer = row![
        button(
            text(i18n::t(lang, "Close", "Chiudi"))
                .size(13)
                .font(theme::font_bold()),
        )
        .padding([9, 16])
        .style(move |_, _| theme::card_button_style(false, false, preset))
        .on_press(Message::CloseModal),
        button(
            text(i18n::t(lang, "RESCAN PC", "RICERCA SUL PC"))
                .size(13)
                .font(theme::font_bold()),
        )
        .padding([9, 16])
        .style(move |_, _| theme::card_button_style(false, false, preset))
        .on_press(Message::StartPcScan),
        button(
            text(i18n::t(lang, "+ ADD EMULATOR .EXE", "+ AGGIUNGI EMULATORE"))
                .size(13)
                .font(theme::font_bold()),
        )
        .padding([9, 16])
        .style(move |_, _| theme::card_button_style(false, false, preset))
        .on_press(Message::BrowseAddEmulatorExe),
        Space::with_width(Length::Fill),
        button(
            text(import_lbl)
                .size(13)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.10, 0.08, 0.14)),
        )
        .padding([10, 20])
        .style(move |_, _| button::Style {
            background: Some(Background::Color(pal.accent_bright)),
            text_color: Color::from_rgb(0.10, 0.08, 0.14),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::WHITE,
            },
            ..Default::default()
        })
        .on_press(Message::ImportPcScanSelection),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let card = container(
        column![
            text(i18n::t(
                lang,
                "PC GAMES & EMULATORS SCANNER",
                "SCANSIONE GIOCHI PC ED EMULATORI",
            ))
            .size(11.5)
            .font(theme::font_bold())
            .color(Color::from_rgb(0.663, 0.863, 0.800)),
            text(i18n::t(
                lang,
                "Import Standalone Games & Emulators",
                "Importa Giochi Autonomi ed Emulatori",
            ))
            .size(22)
            .font(theme::font_bold())
            .color(Color::WHITE),
            render_pc_scan_list(app, (app.window_size.height * 0.52).clamp(240.0, 440.0)),
            footer,
        ]
        .spacing(12),
    )
    .width((app.window_size.width * 0.90).min(820.0))
    .padding([24, 28])
    .style(move |_| theme::modal_shell_style(preset));

    crate::ui::modal_backdrop(
        card.into(),
        Color::from_rgba(0.03, 0.02, 0.05, 0.80),
        Message::CloseModal,
    )
}

fn truncate_path(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let tail: String = s
        .chars()
        .skip(count.saturating_sub(max_chars.saturating_sub(1)))
        .collect();
    format!("…{tail}")
}
