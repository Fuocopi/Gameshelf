use crate::state::{GameshelfApp, Message};
use crate::theme::{self, SwitchEmblemCanvas, SwitchIntroBackdrop};
use iced::widget::{canvas, column, container, stack, text, Space};
use iced::{Alignment, Color, Element, Length};

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    // Hold 100% opaque across cover preload & Switch right-half drop, then fade smoothly over the last 22%
    let fade = if app.intro_progress <= 0.78 {
        1.0
    } else {
        (1.0 - ((app.intro_progress - 0.78) / 0.22)).clamp(0.0, 1.0)
    };

    let bg = canvas(SwitchIntroBackdrop { fade })
        .width(Length::Fill)
        .height(Length::Fill);

    let emblem = canvas(SwitchEmblemCanvas {
        progress: app.intro_progress,
        fade,
    })
    .width(Length::Fixed(210.0))
    .height(Length::Fixed(180.0));

    let wordmark = text("G A M E S H E L F")
        .size(28)
        .font(theme::font_semibold())
        .color(Color::from_rgba8(0xd9, 0xc1, 0xed, fade));

    let foreground = container(
        column![emblem, Space::with_height(26), wordmark]
            .align_x(Alignment::Center)
            .width(Length::Shrink),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill);

    stack![bg, foreground]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
