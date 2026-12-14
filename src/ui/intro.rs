use crate::state::{GameshelfApp, Message};
use crate::theme::{self, IntroCanvas};
use iced::widget::{canvas, column, container, text};
use iced::{Alignment, Background, Color, Element, Length};

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let pal = theme::palette(app.config.appearance.accent);
    let emblem = canvas(IntroCanvas {
        preset: app.config.appearance.accent,
        progress: app.intro_progress,
    })
    .width(104)
    .height(104);

    let title = text("Gameshelf")
        .size(30)
        .color(theme::TEXT_PRIMARY);
    let sub = text(crate::i18n::t(
        app.config.language,
        "Loading library…",
        "Caricamento libreria…",
    ))
    .size(13)
    .color(pal.accent_bright);

    let box_col = column![emblem, title, sub]
        .spacing(10)
        .align_x(Alignment::Center);

    container(box_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.067, 0.059, 0.078, 0.96))),
            ..Default::default()
        })
        .into()
}
