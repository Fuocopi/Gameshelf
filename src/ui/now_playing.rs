use crate::i18n;
use crate::icons;
use crate::launcher;
use crate::model::{Achievement, Game, GameSource, Lang, NowPlayingTab};
use crate::state::{GameshelfApp, Message};
use crate::theme::{self, GradientProgressBar};
use crate::ui::default_art;
use crate::ui::prompts::{self, PromptBtn};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, canvas, column, container, image, row, scrollable, svg, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};
use std::sync::atomic::Ordering;

fn format_session_elapsed(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn format_session_label(secs: u64, lang: Lang) -> String {
    let clock = format_session_elapsed(secs);
    match lang {
        Lang::En => format!("Session · {clock}"),
        Lang::It => format!("Sessione · {clock}"),
    }
}

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let game_opt: Option<&Game> = app
        .playing_game_id
        .as_deref()
        .and_then(|gid| app.games.iter().find(|g| g.id == gid))
        .or_else(|| app.current_game());

    let Some(game) = game_opt else {
        return container(
            button(
                text(i18n::t(lang, "RETURN TO SHELF", "TORNA ALLA LIBRERIA"))
                    .size(15)
                    .font(theme::font_bold()),
            )
            .padding([12, 22])
            .on_press(Message::ExitNowPlayingView),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    };

    let elapsed_secs = app
        .playing_started_at
        .map(|s| s.elapsed().as_secs())
        .unwrap_or(0);

    let ratio = ((app.config.appearance.aspect as f32 / 100.0) / 1.10).clamp(0.52, 1.15);
    let cov_h = (app.window_size.height * 0.42).clamp(210.0, 350.0);
    let cov_w = (cov_h * ratio).round();
    let cov_radius = ((app.config.appearance.radius as f32) * (cov_w / 260.0)).clamp(10.0, 26.0);

    let cover_el: Element<'_, Message> = if let Some(h) = app
        .cover_handles
        .get(&(game.id.clone(), !game.installed))
        .or_else(|| app.cover_handles.get(&(game.id.clone(), false)))
    {
        image(h.clone())
            .width(cov_w)
            .height(cov_h)
            .content_fit(ContentFit::Fill)
            .into()
    } else {
        let g_pal = default_art::resolve_palette(app, game);
        default_art::cover_view(game, g_pal, lang, cov_w, cov_h, cov_radius, 1.0, false)
    };

    let cover_box = container(cover_el)
        .padding(4)
        .style(move |_| container::Style {
            background: None,
            border: Border {
                radius: (cov_radius + 4.0).into(),
                width: 1.6,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
                offset: Vector::new(0.0, 16.0),
                blur_radius: 34.0,
            },
            ..Default::default()
        });

    let live_pill = container(
        row![
            container(Space::with_width(0))
                .width(8)
                .height(8)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.455, 0.890, 0.678))),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            text(i18n::t(lang, "NOW PLAYING", "IN GIOCO"))
                .size(12)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.76, 0.98, 0.88)),
            text("·").size(12).color(Color::from_rgba(1.0, 1.0, 1.0, 0.45)),
            text(format_session_label(elapsed_secs, lang))
                .size(12)
                .font(theme::font_bold())
                .color(Color::WHITE),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([7, 14])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.09, 0.24, 0.19, 0.78))),
        border: Border {
            radius: 999.0.into(),
            width: 1.2,
            color: Color::from_rgba(0.455, 0.890, 0.678, 0.55),
        },
        ..Default::default()
    });

    let hist_mins = app.history.get(&game.id).map(|h| h.ms / 60_000).unwrap_or(0);
    let playtime_str = i18n::format_playtime(lang, game.steam_minutes.max(hist_mins));
    let sub_parts: Vec<String> = [
        Some(i18n::source_label(lang, game.source).to_string()),
        game.info.dev.clone(),
        Some(playtime_str),
    ]
    .into_iter()
    .flatten()
    .collect();

    let mut actions_row = row![
        companion_btn(
            i18n::t(lang, "MINIMIZE", "RIDUCI A ICONA"),
            false,
            false,
            pal.accent_bright,
            Message::MinimizeWindow,
        ),
        companion_btn(
            i18n::t(lang, "RETURN TO SHELF", "TORNA ALLA LIBRERIA"),
            false,
            true,
            pal.accent_bright,
            Message::ExitNowPlayingView,
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if launcher::ACTIVE_GAME_PID.load(Ordering::Relaxed) != 0 {
        actions_row = row![
            companion_btn(
                i18n::t(lang, "MINIMIZE", "RIDUCI A ICONA"),
                false,
                false,
                pal.accent_bright,
                Message::MinimizeWindow,
            ),
            companion_btn(
                i18n::t(lang, "FORCE CLOSE", "CHIUDI GIOCO"),
                true,
                false,
                pal.accent_bright,
                Message::ForceCloseActiveGame,
            ),
            companion_btn(
                i18n::t(lang, "RETURN TO SHELF", "TORNA ALLA LIBRERIA"),
                false,
                true,
                pal.accent_bright,
                Message::ExitNowPlayingView,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
    }

    let left_panel = container(
        column![
            live_pill,
            cover_box,
            text(&game.title)
                .size(26)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text(sub_parts.join("  ·  "))
                .size(13.5)
                .font(theme::font_semibold())
                .color(theme::TEXT_MUTED),
            Space::with_height(4),
            actions_row,
        ]
        .spacing(14)
        .align_x(Alignment::Center),
    )
    .width(Length::FillPortion(36))
    .height(Length::Fill)
    .padding(24)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.075, 0.058, 0.11, 0.86))),
        border: Border {
            radius: 22.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
        },
        ..Default::default()
    });

    // Right panel: ACHIEVEMENTS vs GAME INFO tabs
    let ach_selected = app.now_playing_tab == NowPlayingTab::Achievements;
    let info_selected = app.now_playing_tab == NowPlayingTab::Info;

    let tab_bar = row![
        tab_pill(
            i18n::t(lang, "ACHIEVEMENTS", "OBIETTIVI"),
            ach_selected,
            pal.accent_bright,
            Message::SetNowPlayingTab(NowPlayingTab::Achievements),
        ),
        tab_pill(
            i18n::t(lang, "GAME INFO", "INFO GIOCO"),
            info_selected,
            pal.accent_bright,
            Message::SetNowPlayingTab(NowPlayingTab::Info),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let right_body: Element<'_, Message> = if info_selected {
        build_info_pane(game, lang, pal)
    } else {
        build_achievements_pane(app, game, lang, pal)
    };

    let brand = app.controller_brand;
    let mut footer_items = vec![
        prompts::tab_pair(
            brand,
            i18n::t(lang, "Achievements / Info", "Obiettivi / Info"),
            pal.accent_bright,
            12.5,
        ),
    ];
    if ach_selected {
        footer_items.push(prompts::pair(
            brand,
            PromptBtn::Confirm,
            i18n::t(lang, "Pin / Unpin", "Fissa / Rimuovi"),
            pal.accent_bright,
            12.5,
        ));
    }
    footer_items.push(prompts::pair(
        brand,
        PromptBtn::X,
        i18n::t(lang, "Minimize", "Riduci"),
        pal.accent_bright,
        12.5,
    ));
    footer_items.push(prompts::pair(
        brand,
        PromptBtn::Back,
        i18n::t(lang, "Return to Shelf", "Torna alla Libreria"),
        pal.accent_bright,
        12.5,
    ));
    let companion_footer = container(prompts::footer_bar(footer_items, 1.0))
        .padding(iced::Padding {
            top: 6.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

    let right_panel = container(
        column![
            row![
                tab_bar,
                Space::with_width(Length::Fill),
                text(i18n::t(
                    lang,
                    "0% background waves · Hub stays light",
                    "Onde spente · Schermata leggera",
                ))
                .size(11.5)
                .font(theme::font_semibold())
                .color(Color::from_rgba(0.75, 0.70, 0.84, 0.65)),
            ]
            .align_y(Alignment::Center),
            container(Space::with_height(1))
                .width(Length::Fill)
                .height(1)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                    ..Default::default()
                }),
            right_body,
            companion_footer,
        ]
        .spacing(14)
        .height(Length::Fill),
    )
    .width(Length::FillPortion(64))
    .height(Length::Fill)
    .padding(24)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.082, 0.064, 0.118, 0.88))),
        border: Border {
            radius: 22.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
        },
        ..Default::default()
    });

    let layout = row![left_panel, right_panel]
        .spacing(22)
        .width(Length::Fill)
        .height(Length::Fill);

    container(layout)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(32)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.035, 0.025, 0.055, 0.76))),
            ..Default::default()
        })
        .into()
}

fn build_achievements_pane<'a>(
    app: &'a GameshelfApp,
    game: &'a Game,
    lang: Lang,
    pal: theme::Palette,
) -> Element<'a, Message> {
    let Some(summary) = &app.active_achievements else {
        let msg = if game.source == GameSource::Steam {
            i18n::t(
                lang,
                "Syncing local Steam achievement status…",
                "Sincronizzazione degli obiettivi Steam locali…",
            )
        } else {
            i18n::t(
                lang,
                "Live achievement tracking is currently available for Steam games. Switch to GAME INFO to read details & quick tips.",
                "Il monitoraggio obiettivi è disponibile per i giochi Steam. Apri INFO GIOCO per dettagli e suggerimenti.",
            )
        };
        return container(
            text(msg)
                .size(15)
                .font(theme::font_semibold())
                .color(theme::TEXT_MUTED),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    };

    if summary.total == 0 {
        return container(
            text(i18n::t(
                lang,
                "This title has no tracked achievements.",
                "Questo titolo non ha obiettivi registrati.",
            ))
            .size(15)
            .font(theme::font_semibold())
            .color(theme::TEXT_MUTED),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    let pct = (summary.unlocked as f32 / summary.total.max(1) as f32).clamp(0.0, 1.0);
    let session_delta = summary.unlocked.saturating_sub(app.playing_initial_unlocked);
    let header_stats = row![
        text(format!(
            "{} / {}  ·  {}%",
            summary.unlocked,
            summary.total,
            (pct * 100.0).round() as u32
        ))
        .size(16)
        .font(theme::font_bold())
        .color(Color::WHITE),
        Space::with_width(Length::Fill),
        if session_delta > 0 {
            container(
                text(match lang {
                    Lang::En => format!("+{session_delta} unlocked this session"),
                    Lang::It => format!("+{session_delta} sbloccati in questa sessione"),
                })
                .size(12)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.455, 0.890, 0.678)),
            )
            .padding([4, 10])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.11, 0.28, 0.20, 0.72))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        } else {
            Element::from(
                text(i18n::t(
                    lang,
                    "Click any locked achievement to pin up to 3 targets",
                    "Clicca un obiettivo bloccato per fissare fino a 3 traguardi",
                ))
                .size(12)
                .color(theme::TEXT_MUTED),
            )
        },
    ]
    .align_y(Alignment::Center);

    let bar = canvas(GradientProgressBar {
        ratio: pct,
        height: 9.0,
    })
    .width(Length::Fill)
    .height(9);

    let (pinned, unlocked, locked) = split_achievements_for_hub(app, game, summary);
    let mut list_col = column![].spacing(8);
    let mut lock_focus_counter: usize = 0;

    if !pinned.is_empty() {
        list_col = list_col.push(
            text(i18n::t(lang, "PINNED TARGETS", "OBIETTIVI FISSATI"))
                .size(11.5)
                .font(theme::font_bold())
                .color(pal.accent_bright),
        );
        for a in pinned {
            let focused = app.window_focused && lock_focus_counter == app.now_playing_ach_idx;
            lock_focus_counter += 1;
            list_col = list_col.push(ach_row_card(app, game, a, true, focused, lang, pal));
        }
    }

    if !unlocked.is_empty() {
        list_col = list_col.push(
            text(i18n::t(lang, "RECENTLY UNLOCKED", "SBLOCCATI DI RECENTE"))
                .size(11.5)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.455, 0.890, 0.678)),
        );
        for a in unlocked.into_iter().take(6) {
            list_col = list_col.push(ach_row_card(app, game, a, false, false, lang, pal));
        }
    }

    if !locked.is_empty() {
        list_col = list_col.push(
            text(i18n::t(lang, "NEXT TO UNLOCK", "PROSSIMI DA SBLOCCARE"))
                .size(11.5)
                .font(theme::font_bold())
                .color(theme::TEXT_MUTED),
        );
        for a in locked.into_iter().take(24) {
            let focused = app.window_focused && lock_focus_counter == app.now_playing_ach_idx;
            lock_focus_counter += 1;
            list_col = list_col.push(ach_row_card(app, game, a, false, focused, lang, pal));
        }
    }

    let scroll = scrollable(list_col)
        .direction(Direction::Vertical(
            Scrollbar::new().width(0).margin(0).scroller_width(0),
        ))
        .style(|_, _| theme::invisible_scrollable_style())
        .height(Length::Fill);

    column![header_stats, bar, scroll]
        .spacing(12)
        .height(Length::Fill)
        .into()
}

fn split_achievements_for_hub<'a>(
    app: &'a GameshelfApp,
    game: &'a Game,
    summary: &'a crate::model::AchievementSummary,
) -> (Vec<&'a Achievement>, Vec<&'a Achievement>, Vec<&'a Achievement>) {
    let pinned_ids = app
        .config
        .ui
        .pinned_achievements
        .get(&game.id)
        .cloned()
        .unwrap_or_default();

    let mut pinned: Vec<&Achievement> = Vec::new();
    let mut unlocked: Vec<&Achievement> = Vec::new();
    let mut locked: Vec<&Achievement> = Vec::new();

    for a in &summary.items {
        if !a.unlocked && pinned_ids.iter().any(|p| p == &a.id) {
            pinned.push(a);
        } else if a.unlocked {
            unlocked.push(a);
        } else {
            locked.push(a);
        }
    }

    unlocked.sort_by(|a, b| b.unlock_time.cmp(&a.unlock_time));
    locked.sort_by(|a, b| {
        b.rarity_pct
            .unwrap_or(0.0)
            .partial_cmp(&a.rarity_pct.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    (pinned, unlocked, locked)
}

pub fn pinnable_achievements<'a>(app: &'a GameshelfApp, game: &'a Game) -> Vec<&'a Achievement> {
    let Some(summary) = &app.active_achievements else {
        return Vec::new();
    };
    let (pinned, _, locked) = split_achievements_for_hub(app, game, summary);
    let mut out = pinned;
    out.extend(locked.into_iter().take(24));
    out
}

fn ach_row_card<'a>(
    app: &'a GameshelfApp,
    game: &'a Game,
    ach: &'a Achievement,
    is_pinned: bool,
    focused: bool,
    lang: Lang,
    pal: theme::Palette,
) -> Element<'a, Message> {
    let rarity_txt = ach
        .rarity_pct
        .map(|r| format!("{r:.1}%"))
        .unwrap_or_default();

    let icon_box: Element<'_, Message> = if let Some(url) = &ach.icon_url {
        if let Some(h) = app.ach_icons.get(url) {
            image(h.clone())
                .width(38)
                .height(38)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            placeholder_ach_badge(ach.unlocked)
        }
    } else {
        placeholder_ach_badge(ach.unlocked)
    };

    let pin_ctrl: Element<'_, Message> = if ach.unlocked {
        text(i18n::t(lang, "Unlocked", "Sbloccato"))
            .size(11.5)
            .font(theme::font_bold())
            .color(Color::from_rgb(0.455, 0.890, 0.678))
            .into()
    } else {
        let lbl = if is_pinned {
            i18n::t(lang, "PINNED", "FISSATO")
        } else {
            i18n::t(lang, "PIN", "FISSA")
        };
        button(
            row![
                svg(icons::pin_icon(if is_pinned { "#171121" } else { "#d8bcf7" }))
                    .width(12)
                    .height(12),
                text(lbl)
                    .size(11)
                    .font(theme::font_bold())
                    .color(if is_pinned {
                        Color::from_rgb(0.09, 0.06, 0.13)
                    } else {
                        Color::from_rgb(0.88, 0.83, 0.95)
                    }),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([5, 10])
        .style(move |_, _| button::Style {
            background: Some(Background::Color(if is_pinned {
                pal.accent_bright
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
            })),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            text_color: Color::WHITE,
            ..Default::default()
        })
        .on_press(Message::TogglePinAchievement(
            game.id.clone(),
            ach.id.clone(),
        ))
        .into()
    };

    container(
        row![
            container(icon_box)
                .width(38)
                .height(38)
                .clip(true)
                .style(|_| container::Style {
                    border: Border {
                        radius: 8.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            column![
                row![
                    text(&ach.name)
                        .size(14.5)
                        .font(theme::font_bold())
                        .color(if ach.unlocked {
                            Color::WHITE
                        } else {
                            Color::from_rgb(0.86, 0.82, 0.92)
                        }),
                    if !rarity_txt.is_empty() {
                        text(format!("  ·  {rarity_txt}"))
                            .size(12)
                            .color(theme::TEXT_MUTED)
                    } else {
                        text("")
                    },
                ]
                .align_y(Alignment::Center),
                if !ach.description.is_empty() {
                    text(&ach.description)
                        .size(12.5)
                        .color(theme::TEXT_MUTED)
                } else {
                    text("").size(11)
                },
            ]
            .spacing(3)
            .width(Length::Fill),
            pin_ctrl,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(if is_pinned {
            Color::from_rgba(0.20, 0.14, 0.30, 0.78)
        } else if ach.unlocked {
            Color::from_rgba(0.11, 0.18, 0.15, 0.45)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.04)
        })),
        border: Border {
            radius: 12.0.into(),
            width: if focused { 2.0 } else { 1.0 },
            color: if focused {
                Color::WHITE
            } else if is_pinned {
                pal.accent_bright
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            },
        },
        ..Default::default()
    })
    .into()
}

fn placeholder_ach_badge<'a>(unlocked: bool) -> Element<'a, Message> {
    container(svg(icons::trophy_icon("#d8bcf7")).width(18).height(18))
        .width(38)
        .height(38)
        .center_x(38)
        .center_y(38)
        .style(move |_| container::Style {
            background: Some(Background::Color(if unlocked {
                Color::from_rgba(0.455, 0.890, 0.678, 0.22)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            })),
            ..Default::default()
        })
        .into()
}

fn build_info_pane<'a>(game: &'a Game, lang: Lang, _pal: theme::Palette) -> Element<'a, Message> {
    let overview = game
        .info
        .overview
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            i18n::t(
                lang,
                "No synopsis cached yet for this title.",
                "Nessuna descrizione salvata per questo titolo.",
            )
        });

    let mut meta_rows = column![].spacing(10);
    let entries: [(&'static str, &'static str, Option<&str>); 6] = [
        ("Platform", "Piattaforma", Some(i18n::source_label(lang, game.source))),
        ("Developer", "Sviluppatore", game.info.dev.as_deref()),
        ("Publisher", "Editore", game.info.pub_name.as_deref()),
        ("Release Date", "Uscita", game.info.release.as_deref()),
        ("Genres", "Generi", game.info.genres.as_deref()),
        ("Install Path", "Percorso", game.install_dir.as_deref()),
    ];
    for (k_en, k_it, val) in entries {
        if let Some(v) = val.filter(|s| !s.trim().is_empty()) {
            meta_rows = meta_rows.push(
                row![
                    text(i18n::t(lang, k_en, k_it))
                        .size(13)
                        .font(theme::font_bold())
                        .color(theme::TEXT_MUTED)
                        .width(Length::Fixed(130.0)),
                    text(v.to_string())
                        .size(13.5)
                        .font(theme::font_semibold())
                        .color(Color::WHITE),
                ]
                .spacing(10),
            );
        }
    }

    let content = column![
        text(i18n::t(lang, "SYNOPSIS", "TRAMA"))
            .size(12)
            .font(theme::font_bold())
            .color(theme::TEXT_MUTED),
        text(overview)
            .size(15)
            .line_height(1.5)
            .color(Color::from_rgb(0.92, 0.89, 0.96)),
        Space::with_height(8),
        text(i18n::t(lang, "DETAILS", "DETTAGLI"))
            .size(12)
            .font(theme::font_bold())
            .color(theme::TEXT_MUTED),
        container(meta_rows)
            .padding(14)
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.07),
                },
                ..Default::default()
            }),
    ]
    .spacing(10);

    scrollable(content)
        .direction(Direction::Vertical(
            Scrollbar::new().width(0).margin(0).scroller_width(0),
        ))
        .style(|_, _| theme::invisible_scrollable_style())
        .height(Length::Fill)
        .into()
}

fn tab_pill<'a>(
    label: &'a str,
    selected: bool,
    accent_bright: Color,
    msg: Message,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(13)
            .font(theme::font_bold())
            .color(if selected {
                Color::from_rgb(0.09, 0.06, 0.13)
            } else {
                Color::WHITE
            }),
    )
    .padding([8, 16])
    .style(move |_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if selected {
                accent_bright
            } else if hov {
                Color::from_rgba(1.0, 1.0, 1.0, 0.12)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.06)
            })),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            text_color: Color::WHITE,
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}

fn companion_btn<'a>(
    label: &'a str,
    danger: bool,
    primary: bool,
    accent_bright: Color,
    msg: Message,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(12.5)
            .font(theme::font_bold())
            .color(if primary {
                Color::from_rgb(0.09, 0.06, 0.13)
            } else if danger {
                Color::from_rgb(0.992, 0.643, 0.686)
            } else {
                Color::WHITE
            }),
    )
    .padding([9, 14])
    .style(move |_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if primary {
                accent_bright
            } else if danger {
                Color::from_rgba(0.863, 0.149, 0.267, if hov { 0.34 } else { 0.22 })
            } else if hov {
                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            })),
            border: Border {
                radius: 999.0.into(),
                width: if danger { 1.0 } else { 0.0 },
                color: Color::from_rgba(0.984, 0.443, 0.522, 0.55),
            },
            text_color: Color::WHITE,
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}
