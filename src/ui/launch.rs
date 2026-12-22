use crate::i18n;
use crate::state::{GameshelfApp, Message};
use crate::theme::{self, LaunchPulseBar};
use iced::widget::{canvas, column, container, image, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let ratio = ((app.config.appearance.aspect as f32 / 100.0) / 1.10).clamp(0.52, 1.15);
    let cover_h = (app.window_size.height * 0.40).clamp(220.0, 396.0);
    let cover_w = (cover_h * ratio).round();
    let bar_w = (app.window_size.width * 0.55).clamp(260.0, 510.0);
    let card_radius = (app.config.appearance.radius as f32 * 1.15).max(16.0);
    let collar = 6.0_f32;

    let cover_widget: Element<'_, Message> = if let Some(cid) = &app.launching_cover_id {
        if let Some(handle) = app.cover_handles.get(&(cid.clone(), false)) {
            let inner = image(handle.clone())
                .width(cover_w)
                .height(cover_h)
                .content_fit(iced::ContentFit::Fill);
            // O1 floating offset rim matched 1:1 to decoded cover aspect — zero border clipping
            container(inner)
                .padding(collar)
                .width(cover_w + collar * 2.0)
                .height(cover_h + collar * 2.0)
                .style(move |_| container::Style {
                    background: None,
                    border: Border {
                        radius: (card_radius + collar).into(),
                        width: 2.2,
                        color: Color::from_rgba(0.94, 0.88, 1.0, 0.94),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(
                            pal.accent.r * 0.4,
                            pal.accent.g * 0.25,
                            pal.accent.b * 0.5,
                            0.65,
                        ),
                        offset: Vector::new(0.0, 22.0),
                        blur_radius: 48.0,
                    },
                    ..Default::default()
                })
                .into()
        } else {
            container(text(&app.launching_title).size(26).font(theme::font_bold()))
                .width(cover_w)
                .height(cover_h)
                .center_x(cover_w)
                .center_y(cover_h)
                .style(|_| theme::subtle_card_style())
                .into()
        }
    } else {
        container(iced::widget::Space::with_width(0)).into()
    };

    let title = text(&app.launching_title)
        .size(42)
        .font(theme::font_bold())
        .color(theme::TEXT_PRIMARY);

    let bar = canvas(LaunchPulseBar {
        phase: app.launch_phase,
        preset,
    })
    .width(bar_w)
    .height(11);

    let subtitle = text(
        if app.playing_game_id.is_some() && app.playing_game_id == app.launching_cover_id {
            i18n::t(
                lang,
                "Running - waiting for the game window",
                "In esecuzione - attendo la finestra del gioco",
            )
        } else {
            i18n::t(
                lang,
                "Launching game… Gameshelf will sleep once the game window opens.",
                "Avvio del gioco… Gameshelf andrà in sospensione all'apertura della finestra.",
            )
        },
    )
    .size(20)
    .font(theme::font_semibold())
    .color(theme::TEXT_MUTED);

    let content = column![cover_widget, title, bar, subtitle]
        .spacing(24)
        .align_x(Alignment::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.08, 0.78))),
            ..Default::default()
        })
        .into()
}
