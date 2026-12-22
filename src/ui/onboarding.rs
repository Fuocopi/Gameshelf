use crate::i18n;
use crate::icons;
use crate::model::{Lang, PcScanKind, StoreAuthProvider};
use crate::scanners;
use crate::state::{GameshelfApp, Message};
use crate::theme;
use crate::ui::prompts;
use iced::widget::text::Wrapping;
use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, svg, text, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};

pub fn view<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let step = app.onboarding_step.min(2);

    let step_chip = |idx: usize, label: String| {
        let is_done = idx < step;
        let is_active = idx == step;
        let fg = if is_done {
            Color::from_rgb(0.663, 0.863, 0.800)
        } else if is_active {
            Color::WHITE
        } else {
            theme::TEXT_MUTED
        };
        let chip_content: iced::Element<'_, Message> = if is_done {
            row![
                svg(icons::check_small_icon("#a9dccc"))
                    .width(12)
                    .height(12),
                text(label)
                    .size(12.5)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(label)
                .size(12.5)
                .font(theme::font_bold())
                .wrapping(Wrapping::None)
                .color(fg)
                .into()
        };
        container(chip_content)
        .padding([6, 14])
        .style(move |_| container::Style {
            background: Some(Background::Color(if is_done {
                Color::from_rgba(0.663, 0.863, 0.800, 0.14)
            } else if is_active {
                Color::from_rgb(0.322, 0.251, 0.388)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.04)
            })),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: if is_done {
                    Color::from_rgba(0.663, 0.863, 0.800, 0.45)
                } else if is_active {
                    pal.accent_bright
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                },
            },
            ..Default::default()
        })
    };

    let sep_line = || {
        container(text("").size(1))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                ..Default::default()
            })
    };

    let stepper = row![
        step_chip(0, i18n::t(lang, "1 · Language", "1 · Lingua").to_string()),
        sep_line(),
        step_chip(
            1,
            i18n::t(lang, "2 · Connect Accounts", "2 · Collega Account").to_string(),
        ),
        sep_line(),
        step_chip(
            2,
            i18n::t(
                lang,
                "3 · Scan PC & Emulators",
                "3 · Scansiona PC ed Emulatori",
            )
            .to_string(),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let wiz_btn = |label: String,
                   prompt: Option<(prompts::PromptBtn, Color)>,
                   primary: bool,
                   mint: bool,
                   msg: Message|
     -> Element<'_, Message> {
        let fg = if primary {
            Color::WHITE
        } else if mint {
            Color::from_rgb(0.663, 0.863, 0.800)
        } else {
            Color::WHITE
        };
        let mut r = row![].spacing(7).align_y(Alignment::Center);
        if matches!(prompt, Some((prompts::PromptBtn::Back | prompts::PromptBtn::Y, _))) {
            if let Some((btn, col)) = prompt {
                r = r.push(prompts::btn_text(app.controller_brand, btn, col, 12.0));
            }
            r = r.push(
                text(label)
                    .size(12.5)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(fg),
            );
        } else {
            r = r.push(
                text(label)
                    .size(12.5)
                    .font(theme::font_bold())
                    .wrapping(Wrapping::None)
                    .color(fg),
            );
            if let Some((btn, col)) = prompt {
                r = r.push(prompts::btn_text(app.controller_brand, btn, col, 12.0));
            }
        }
        button(
            container(r)
                .height(Length::Fixed(36.0))
                .center_y(36.0),
        )
        .height(Length::Fixed(36.0))
        .padding([0, 16])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if mint {
                    Color::from_rgba(0.663, 0.863, 0.800, if hov { 0.22 } else { 0.14 })
                } else if primary {
                    if hov {
                        Color::from_rgb(0.380, 0.298, 0.459)
                    } else {
                        Color::from_rgb(0.322, 0.251, 0.388)
                    }
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, if hov { 0.14 } else { 0.07 })
                })),
                text_color: fg,
                border: Border {
                    radius: 10.0.into(),
                    width: if hov || primary || mint { 1.3 } else { 1.0 },
                    color: if hov {
                        Color::WHITE
                    } else if mint {
                        Color::from_rgba(0.663, 0.863, 0.800, 0.50)
                    } else if primary {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
    };

    let body: Element<'_, Message> = if step == 0 {
        let head = column![
            text(i18n::t(lang, "Welcome to Gameshelf", "Benvenuto su Gameshelf"))
                .size(27)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text(i18n::t(
                lang,
                "Choose your preferred interface language. You can switch anytime in Settings.",
                "Scegli la lingua dell'interfaccia. Puoi cambiarla in qualsiasi momento nelle Impostazioni.",
            ))
            .size(14.5)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(6);

        let lang_card = |code: &'static str, name: &'static str, sub: &'static str, selected: bool, target: Lang| {
            button(
                column![
                    text(code)
                        .size(12)
                        .font(theme::font_bold())
                        .color(pal.accent_bright),
                    text(name)
                        .size(25)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    text(sub).size(13.5).color(theme::TEXT_MUTED),
                ]
                .spacing(6)
                .align_x(Alignment::Start),
            )
            .width(Length::FillPortion(1))
            .padding([26, 24])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgb(0.180, 0.141, 0.255)
                    } else if hov {
                        Color::from_rgb(0.160, 0.125, 0.220)
                    } else {
                        Color::from_rgb(0.137, 0.110, 0.188)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 18.0.into(),
                        width: if selected { 2.2 } else { 1.4 },
                        color: if selected {
                            Color::WHITE
                        } else if hov {
                            pal.accent_bright
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SetLanguage(target))
        };

        let lang_row = row![
            lang_card(
                "ENGLISH · EN",
                "English",
                "Keep menus, controller tips, and metadata in English.",
                lang == Lang::En,
                Lang::En,
            ),
            lang_card(
                "ITALIANO · IT",
                "Italiano",
                "Imposta menu, controlli e descrizioni in italiano.",
                lang == Lang::It,
                Lang::It,
            ),
        ]
        .spacing(16);

        let footer = row![
            wiz_btn(
                i18n::t(lang, "SKIP SETUP", "SALTA").to_string(),
                None,
                false,
                false,
                Message::OnboardingSkip,
            ),
            Space::with_width(Length::Fill),
            wiz_btn(
                i18n::t(lang, "CONTINUE", "CONTINUA").to_string(),
                Some((
                    prompts::PromptBtn::Confirm,
                    Color::from_rgb(0.494, 0.886, 0.722),
                )),
                true,
                false,
                Message::OnboardingSetStep(1),
            ),
        ]
        .align_y(Alignment::Center);

        column![stepper, head, lang_row, Space::with_height(4), footer]
            .spacing(18)
            .into()
    } else if step == 1 {
        let head = column![
            text(i18n::t(
                lang,
                "Link Your Game Launchers",
                "Collega i tuoi Launcher",
            ))
            .size(25)
            .font(theme::font_bold())
            .color(Color::WHITE),
            text(i18n::t(
                lang,
                "Installed games are detected automatically. Press CONNECT to sign in cleanly with no JSON or URL copy-paste.",
                "I giochi installati vengono rilevati da soli. Premi COLLEGA per accedere in un clic, senza copiare codici o file JSON.",
            ))
            .size(13.5)
            .line_height(1.4)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(5);

        let acct_card = |idx: usize,
                         title: &'static str,
                         sub: String,
                         sub_mint: bool,
                         right: Element<'a, Message>|
            -> iced::widget::Container<'a, Message> {
            let focused = app.onboarding_step2_focus == idx;
            container(
                row![
                    column![
                        text(title)
                            .size(15)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                        text(sub).size(12).color(if sub_mint {
                            Color::from_rgb(0.663, 0.863, 0.800)
                        } else {
                            theme::TEXT_MUTED
                        }),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    right,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::FillPortion(1))
            .padding([13, 16])
            .style(move |_| container::Style {
                background: Some(Background::Color(if focused {
                    Color::from_rgb(0.173, 0.137, 0.235)
                } else {
                    Color::from_rgb(0.133, 0.106, 0.184)
                })),
                border: Border {
                    radius: 14.0.into(),
                    width: if focused { 1.8 } else { 1.0 },
                    color: if focused {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.13)
                    },
                },
                ..Default::default()
            })
        };

        let small_toggle = |on: bool, msg: Message| -> Element<'_, Message> {
            let knob_bg = if on {
                Color::from_rgb(0.663, 0.863, 0.800)
            } else {
                Color::from_rgb(0.77, 0.74, 0.83)
            };
            let knob = container(text("").size(1))
                .width(Length::Fixed(19.0))
                .height(Length::Fixed(19.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(knob_bg)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            let inner = if on {
                row![Space::with_width(Length::Fill), knob]
            } else {
                row![knob, Space::with_width(Length::Fill)]
            };
            button(inner.align_y(Alignment::Center))
                .width(Length::Fixed(50.0))
                .height(Length::Fixed(28.0))
                .padding(3)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if on {
                        Color::from_rgb(0.141, 0.275, 0.220)
                    } else {
                        Color::from_rgb(0.165, 0.141, 0.208)
                    })),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.5,
                        color: if on {
                            Color::from_rgb(0.663, 0.863, 0.800)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                        },
                    },
                    ..Default::default()
                })
                .on_press(msg)
                .into()
        };

        let linked_badge = |count: usize| -> Element<'_, Message> {
            let lbl = match lang {
                Lang::En if count > 0 => format!("Linked · {count}"),
                Lang::En => "Linked".to_string(),
                Lang::It if count > 0 => format!("Collegato · {count}"),
                Lang::It => "Collegato".to_string(),
            };
            button(
                container(
                    text(lbl)
                        .size(11.5)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(Color::from_rgb(0.663, 0.863, 0.800)),
                )
                .height(Length::Fixed(30.0))
                .center_y(30.0),
            )
            .height(Length::Fixed(30.0))
            .padding([0, 12])
            .style(|_, _| button::Style {
                background: Some(Background::Color(Color::from_rgba(0.663, 0.863, 0.800, 0.14))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.663, 0.863, 0.800, 0.45),
                },
                ..Default::default()
            })
            .into()
        };

        let detected_steam = scanners::steam::resolve_steam_path(&app.config.steam);
        let steam_card = acct_card(
            0,
            "Steam",
            if detected_steam.is_some() {
                i18n::t(lang, "Detected on this PC", "Rilevato su questo PC").to_string()
            } else {
                i18n::t(lang, "Browse folder or link account", "Seleziona cartella o account")
                    .to_string()
            },
            detected_steam.is_some(),
            wiz_btn(
                i18n::t(lang, "CONNECT", "COLLEGA").to_string(),
                None,
                true,
                false,
                Message::ConnectSteamBrowser,
            ),
        );

        let epic_card = acct_card(
            1,
            "Epic Games",
            if app.epic_connected {
                match lang {
                    Lang::En => format!("{} owned games synced", app.epic_owned_count),
                    Lang::It => format!("{} giochi Epic sincronizzati", app.epic_owned_count),
                }
            } else {
                i18n::t(lang, "Sync owned Epic library", "Sincronizza libreria Epic").to_string()
            },
            app.epic_connected,
            if app.epic_connected {
                linked_badge(app.epic_owned_count)
            } else {
                wiz_btn(
                    i18n::t(lang, "CONNECT", "COLLEGA").to_string(),
                    None,
                    true,
                    false,
                    Message::OpenStoreAuth(StoreAuthProvider::Epic),
                )
            },
        );

        let gog_card = acct_card(
            2,
            "GOG Galaxy",
            if app.gog_connected {
                match lang {
                    Lang::En => format!("{} owned GOG games synced", app.gog_owned_count),
                    Lang::It => format!("{} giochi GOG sincronizzati", app.gog_owned_count),
                }
            } else {
                i18n::t(lang, "Sync owned GOG library", "Sincronizza libreria GOG").to_string()
            },
            app.gog_connected,
            if app.gog_connected {
                linked_badge(app.gog_owned_count)
            } else {
                wiz_btn(
                    i18n::t(lang, "CONNECT", "COLLEGA").to_string(),
                    None,
                    true,
                    false,
                    Message::OpenStoreAuth(StoreAuthProvider::Gog),
                )
            },
        );

        let xbox_card = acct_card(
            3,
            "Xbox / Game Pass",
            if app.config.stores.xbox {
                i18n::t(lang, "Installed PC titles enabled", "Titoli PC installati attivi")
                    .to_string()
            } else {
                i18n::t(lang, "Xbox App scan disabled", "Scansione Xbox disattivata")
                    .to_string()
            },
            false,
            small_toggle(app.config.stores.xbox, Message::ToggleXbox(!app.config.stores.xbox)),
        );

        let ubi_ea_card = acct_card(
            4,
            "Ubisoft & EA App",
            i18n::t(
                lang,
                "Scan installed + Playnite/Galaxy DB",
                "Cache locali + Playnite o Galaxy DB",
            )
            .to_string(),
            app.ubisoft_owned_count + app.ea_owned_count > 0,
            wiz_btn(
                i18n::t(lang, "IMPORT", "IMPORTA").to_string(),
                None,
                false,
                false,
                Message::OpenImportStores,
            ),
        );

        let emu_card = acct_card(
            5,
            i18n::t(lang, "Console Emulators", "Emulatori Console"),
            i18n::t(
                lang,
                "Auto-detect on next step",
                "Rilevamento automatico al passo 3",
            )
            .to_string(),
            app.config.emulators.auto_detect,
            small_toggle(
                app.config.emulators.auto_detect,
                Message::ToggleAutoEmulators(!app.config.emulators.auto_detect),
            ),
        );

        let grid = column![
            row![steam_card, epic_card].spacing(12),
            row![gog_card, xbox_card].spacing(12),
            row![ubi_ea_card, emu_card].spacing(12),
        ]
        .spacing(12);

        let footer = row![
            wiz_btn(
                i18n::t(lang, "BACK", "INDIETRO").to_string(),
                Some((
                    prompts::PromptBtn::Back,
                    Color::from_rgb(0.992, 0.643, 0.686),
                )),
                false,
                false,
                Message::OnboardingSetStep(0),
            ),
            Space::with_width(Length::Fill),
            prompts::pair(
                app.controller_brand,
                prompts::PromptBtn::X,
                i18n::t(lang, "Select / Toggle", "Seleziona"),
                Color::from_rgb(0.490, 0.827, 0.988),
                12.5,
            ),
            Space::with_width(Length::Fill),
            wiz_btn(
                i18n::t(lang, "SCAN MY PC", "CERCA GIOCHI").to_string(),
                Some((
                    prompts::PromptBtn::Confirm,
                    Color::from_rgb(0.494, 0.886, 0.722),
                )),
                true,
                false,
                Message::OnboardingSetStep(2),
            ),
        ]
        .align_y(Alignment::Center);

        column![stepper, head, grid, footer].spacing(16).into()
    } else {
        let header_row = row![
            column![
                text(i18n::t(
                    lang,
                    "Found Standalone Games & Emulators",
                    "Giochi Autonomi ed Emulatori Rilevati",
                ))
                .size(24)
                .font(theme::font_bold())
                .color(Color::WHITE),
                text(i18n::t(
                    lang,
                    "Select what to import into Gameshelf. Covers, wallpapers, and game info download automatically.",
                    "Scegli cosa importare in Gameshelf. Copertine, sfondi e informazioni verranno scaricati in automatico.",
                ))
                .size(13.5)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(5)
            .width(Length::Fill),
            wiz_btn(
                i18n::t(lang, "RESCAN", "RICERCA").to_string(),
                Some((
                    prompts::PromptBtn::Y,
                    Color::from_rgb(0.988, 0.827, 0.302),
                )),
                false,
                false,
                Message::StartPcScan,
            ),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let checklist = render_pc_scan_list(app, 290.0);
        let selected_count = app.pc_scan_results.iter().filter(|c| c.selected).count();
        let finish_label = if selected_count > 0 {
            match lang {
                Lang::En => format!("IMPORT {selected_count} SELECTED & FINISH"),
                Lang::It => format!("IMPORTA ({selected_count}) E FINE"),
            }
        } else {
            i18n::t(
                lang,
                "FINISH & SCAN LIBRARY",
                "FINE E SCANSIONA LIBRERIA",
            )
            .to_string()
        };

        let footer = row![
            wiz_btn(
                i18n::t(lang, "BACK", "INDIETRO").to_string(),
                Some((
                    prompts::PromptBtn::Back,
                    Color::from_rgb(0.992, 0.643, 0.686),
                )),
                false,
                false,
                Message::OnboardingSetStep(1),
            ),
            Space::with_width(Length::Fill),
            wiz_btn(
                finish_label,
                Some((
                    prompts::PromptBtn::Confirm,
                    Color::from_rgb(0.663, 0.863, 0.800),
                )),
                false,
                true,
                Message::OnboardingFinish,
            ),
        ]
        .align_y(Alignment::Center);

        column![stepper, header_row, checklist, footer]
            .spacing(16)
            .into()
    };

    let card_w = (app.window_size.width * 0.90).min(900.0);

    let card = mouse_area(
        container(body)
            .width(card_w)
            .padding([28, 32])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.102, 0.082, 0.141))),
                border: Border {
                    radius: 22.0.into(),
                    width: 1.5,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.78),
                    offset: Vector::new(0.0, 22.0),
                    blur_radius: 56.0,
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
                background: Some(Background::Color(Color::from_rgb(0.071, 0.059, 0.098))),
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
