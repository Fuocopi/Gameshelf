use crate::i18n;
use crate::icons;
use crate::model::KeyboardTarget;
use crate::state::{GameshelfApp, Message};
use crate::theme;
use crate::ui::{default_art, prompts::{self, PromptBtn}};
use iced::widget::{button, column, container, image, row, scrollable, svg, text, text_input, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

pub fn matching_games<'a>(app: &'a GameshelfApp) -> Vec<&'a crate::model::Game> {
    let q = app.search_query.trim().to_ascii_lowercase();
    let hidden = &app.config.ui.hidden;
    let mut list: Vec<&crate::model::Game> = app
        .games
        .iter()
        .filter(|g| !hidden.contains(&g.id))
        .filter(|g| {
            q.is_empty()
                || g.title.to_ascii_lowercase().contains(&q)
                || i18n::source_label(app.config.language, g.source)
                    .to_ascii_lowercase()
                    .contains(&q)
        })
        .collect();

    list.sort_by(|a, b| {
        b.installed
            .cmp(&a.installed)
            .then_with(|| b.last_played.cmp(&a.last_played))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    list
}

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let matches = matching_games(app);
    let total_visible = app.games.iter().filter(|g| !app.config.ui.hidden.contains(&g.id)).count();

    let modal_w = (app.window_size.width * 0.88).min(1380.0).max(320.0);
    let modal_h = (app.window_size.height * 0.88).min(960.0).max(320.0);

    let header = row![
        column![
            text(i18n::t(lang, "LIBRARY SEARCH", "RICERCA LIBRERIA"))
                .size(11.5)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            text(i18n::t(lang, "Search all games", "Cerca tra tutti i giochi"))
                .size(26)
                .font(theme::font_bold())
                .color(theme::TEXT_PRIMARY),
            text(format!(
                "{} {}",
                total_visible,
                i18n::t(lang, "games across shelves & stores", "giochi tra scaffali e store")
            ))
            .size(13.5)
            .font(theme::font_semibold())
            .color(theme::TEXT_MUTED),
        ]
        .spacing(3),
        Space::with_width(Length::Fill),
        button(
            text(i18n::t(lang, "Controller keyboard", "Tastiera controller"))
                .size(13.5)
                .font(theme::font_bold()),
        )
        .padding([10, 18])
        .style(move |_, _| theme::peer_pill_button(app.search_focus_idx == 0, false, preset))
        .on_press(Message::OpenKeyboard(KeyboardTarget::Search)),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // Single unified rounded Search input bar (zero double box-inside-box)
    let input_focused = app.search_focus_idx == 0;
    let search_bar = container(
        row![
            svg(icons::search_icon()).width(20).height(20),
            text_input(
                i18n::t(
                    lang,
                    "Type a game title or platform…",
                    "Digita il titolo di un gioco o piattaforma…",
                ),
                &app.search_query,
            )
            .on_input(Message::SearchChanged)
            .padding([12, 8])
            .size(17.5)
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: theme::TEXT_MUTED,
                placeholder: theme::TEXT_MUTED,
                value: theme::TEXT_PRIMARY,
                selection: Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.35),
            }),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([4, 16])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.082, 0.068, 0.102))),
        border: Border {
            radius: 14.0.into(),
            width: if input_focused { 1.6 } else { 1.0 },
            color: if input_focused {
                pal.accent_bright
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.16)
            },
        },
        ..Default::default()
    });

    let ratio = ((app.config.appearance.aspect as f32 / 100.0) / 1.10).clamp(0.52, 1.15);
    let thumb_h = 72.0_f32;
    let thumb_w = (thumb_h * ratio).round();

    let mut list_col = column![].spacing(10);
    if matches.is_empty() {
        list_col = list_col.push(
            container(
                text(i18n::t(
                    lang,
                    "No matching games found.",
                    "Nessun gioco trovato.",
                ))
                .size(16)
                .font(theme::font_semibold())
                .color(theme::TEXT_MUTED),
            )
            .padding(28),
        );
    } else {
        for (i, g) in matches.iter().take(40).enumerate() {
            let row_focused = app.search_focus_idx == i + 1;
            let focus_bar = container(Space::with_width(4).height(44)).style(move |_| container::Style {
                background: Some(Background::Color(if row_focused {
                    pal.accent_bright
                } else {
                    Color::TRANSPARENT
                })),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            let cover_thumb: Element<'_, Message> = if let Some(h) = app
                .cover_handles
                .get(&(g.id.clone(), !g.installed))
                .or_else(|| app.cover_handles.get(&(g.id.clone(), g.installed)))
            {
                    container(
                        image(h.clone())
                            .width(thumb_w)
                            .height(thumb_h)
                            .content_fit(ContentFit::Fill),
                    )
                    .width(thumb_w)
                    .height(thumb_h)
                    .clip(true)
                    .style(|_| container::Style {
                        border: Border {
                            radius: 9.0.into(),
                            width: 1.0,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                        },
                        ..Default::default()
                    })
                    .into()
                } else if (g.cover_path.is_some()
                    && !app.failed_covers.contains(&(g.id.clone(), !g.installed)))
                    || app.loading_covers.contains(&(g.id.clone(), !g.installed))
                {
                    container(Space::new(thumb_w, thumb_h))
                        .width(thumb_w)
                        .height(thumb_h)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgb(
                                0.071, 0.055, 0.098,
                            ))),
                            border: Border {
                                radius: 9.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                            },
                            ..Default::default()
                        })
                        .into()
                } else {
                    let g_pal = default_art::resolve_palette(app, g);
                    default_art::cover_view(g, g_pal, lang, thumb_w, thumb_h, 9.0, 1.0, true)
                };

            let shelf_badge = if !g.installed {
                i18n::t(lang, "New Games", "Nuovi giochi")
            } else if g.shelf_id == "sw" {
                "Switch"
            } else {
                i18n::source_label(lang, g.source)
            };

            let status_badge = container(
                text(if g.installed {
                    i18n::t(lang, "Installed", "Installato")
                } else {
                    i18n::t(lang, "Not installed", "Non installato")
                })
                .size(12.5)
                .font(theme::font_bold())
                .color(if g.installed {
                    theme::MINT_PROGRESS
                } else {
                    pal.accent_bright
                }),
            )
            .padding([5, 12])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.07))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                },
                ..Default::default()
            });

            let item_row = row![
                focus_bar,
                cover_thumb,
                column![
                    text(&g.title)
                        .size(17)
                        .font(theme::font_bold())
                        .color(theme::TEXT_PRIMARY),
                    text(shelf_badge).size(13).color(theme::TEXT_MUTED),
                ]
                .spacing(4),
                Space::with_width(Length::Fill),
                status_badge,
            ]
            .spacing(14)
            .align_y(Alignment::Center);

            let btn = button(item_row)
                .width(Length::Fill)
                .padding([11, 16])
                .style(move |_, _| theme::card_button_style(false, row_focused, preset))
                .on_press(Message::SearchLaunchResult(g.id.clone()));
            list_col = list_col.push(btn);
        }
    }

    let hidden_scroll = scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(0)
            .margin(0)
            .scroller_width(0),
    );

    let scroll = container(
        scrollable(container(list_col).padding([2, 4]).width(Length::Fill))
            .id(app.search_scroll_id.clone())
            .direction(hidden_scroll)
            .height(Length::Fill)
            .style(|_, _| theme::invisible_scrollable_style()),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .clip(true);

    let footer = container(prompts::footer_bar(
        vec![
            prompts::pair(
                app.controller_brand,
                PromptBtn::X,
                i18n::t(lang, "Details", "Dettagli"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                app.controller_brand,
                PromptBtn::Y,
                i18n::t(lang, "Keyboard", "Tastiera"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                app.controller_brand,
                PromptBtn::Back,
                i18n::t(lang, "Back", "Indietro"),
                pal.accent_bright,
                13.0,
            ),
        ],
        1.0,
    ))
    .width(Length::Fill)
    .padding([14, 30])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.102, 0.086, 0.125))),
        border: Border {
            radius: iced::border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 22.5,
                bottom_left: 22.5,
            },
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    });

    let top_body = container(
        column![header, search_bar, scroll]
            .spacing(16)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([26, 30])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.129, 0.106, 0.157))),
        border: Border {
            radius: iced::border::Radius {
                top_left: 22.5,
                top_right: 22.5,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    });

    let divider = container(Space::with_height(1))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.10))),
            ..Default::default()
        });

    let panel = container(
        column![top_body, divider, footer]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(modal_w)
    .height(modal_h)
    .padding(1.5)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.129, 0.106, 0.157))),
        border: Border {
            radius: 24.0.into(),
            width: 1.5,
            color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.42),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.72),
            offset: iced::Vector::new(0.0, 22.0),
            blur_radius: 48.0,
        },
        ..Default::default()
    });

    crate::ui::modal_backdrop(
        panel.into(),
        Color::from_rgba(0.04, 0.03, 0.06, 0.84),
        Message::CloseModal,
    )
}
