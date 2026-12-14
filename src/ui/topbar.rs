use crate::i18n;
use crate::icons;
use crate::model::{
    ActiveModal, AppearanceConfig, ClockDateMode, ClockPosition, ClockSize, ClockStyle, Lang,
    StudioTab, TopBarFocus,
};
use crate::state::{GameshelfApp, Message};
use crate::theme;
use crate::ui::prompts::{self, PromptBtn};
use iced::widget::{button, container, row, svg, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};

pub fn format_clock_display<Tz: chrono::TimeZone>(
    ap: &AppearanceConfig,
    lang: Lang,
    dt: &chrono::DateTime<Tz>,
) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let time_fmt = match (ap.clock24, ap.clock_show_seconds) {
        (true, false) => "%H:%M",
        (true, true) => "%H:%M:%S",
        (false, false) => "%I:%M %p",
        (false, true) => "%I:%M:%S %p",
    };
    let time_str = dt.format(time_fmt).to_string();
    match ap.clock_date_mode {
        ClockDateMode::Off => time_str,
        ClockDateMode::Short => {
            let short_date = match lang {
                Lang::En => dt.format("%b %d").to_string(),
                Lang::It => {
                    use chrono::Datelike;
                    const IT_MONTHS: [&str; 12] = [
                        "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov",
                        "dic",
                    ];
                    let m = IT_MONTHS
                        .get(dt.month0() as usize)
                        .copied()
                        .unwrap_or("gen");
                    format!("{} {m}", dt.day())
                }
            };
            format!("{short_date}  ·  {time_str}")
        }
        ClockDateMode::Weekday => {
            let wd = match lang {
                Lang::En => dt.format("%a, %b %d").to_string(),
                Lang::It => {
                    use chrono::Datelike;
                    let day_it = match dt.weekday() {
                        chrono::Weekday::Mon => "Lun",
                        chrono::Weekday::Tue => "Mar",
                        chrono::Weekday::Wed => "Mer",
                        chrono::Weekday::Thu => "Gio",
                        chrono::Weekday::Fri => "Ven",
                        chrono::Weekday::Sat => "Sab",
                        chrono::Weekday::Sun => "Dom",
                    };
                    format!("{day_it}, {}", dt.format("%d/%m"))
                }
            };
            format!("{wd}  ·  {time_str}")
        }
    }
}

pub fn render_clock_widget<'a>(ap: &AppearanceConfig, lang: Lang) -> Element<'a, Message> {
    let now_str = format_clock_display(ap, lang, &chrono::Local::now());
    let font_sz = match ap.clock_size {
        ClockSize::Small => 13.5,
        ClockSize::Medium => 16.5,
        ClockSize::Large => 21.0,
    };
    let label = text(now_str)
        .size(font_sz)
        .font(theme::font_bold())
        .color(match ap.clock_style {
            ClockStyle::Pill => Color::from_rgb(0.92, 0.89, 0.96),
            ClockStyle::Plain => Color::from_rgb(0.95, 0.92, 0.98),
        });
    match ap.clock_style {
        ClockStyle::Pill => container(label)
            .padding([8, 16])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.13, 0.11, 0.16, 0.56))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                },
                ..Default::default()
            })
            .into(),
        ClockStyle::Plain => container(label).padding([6, 10]).into(),
    }
}

fn utility_pill<'a>(
    icon: svg::Handle,
    label: &'a str,
    btn: PromptBtn,
    active: bool,
    bar_font: f32,
    app: &GameshelfApp,
    msg: Message,
) -> Element<'a, Message> {
    let pal = theme::palette(app.config.appearance.accent);
    let shell_style = theme::bar_shell_style(active, app.config.appearance.accent);

    button(
        row![
            svg(icon).width(18).height(18),
            text(label)
                .size(bar_font)
                .font(theme::font_bold())
                .wrapping(iced::widget::text::Wrapping::None),
            prompts::btn_text(app.controller_brand, btn, pal.accent_bright, 13.0),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([14, 18])
    .style(move |_, status| {
        let hovered = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: if active || hovered {
                Some(Background::Color(Color::from_rgba(
                    pal.bar_fill.r,
                    pal.bar_fill.g,
                    pal.bar_fill.b,
                    0.82,
                )))
            } else {
                shell_style.background
            },
            text_color: if active {
                Color::WHITE
            } else {
                theme::TEXT_PRIMARY
            },
            border: if hovered && !active {
                Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(
                        pal.accent_bright.r,
                        pal.accent_bright.g,
                        pal.accent_bright.b,
                        0.45,
                    ),
                }
            } else {
                shell_style.border
            },
            shadow: shell_style.shadow,
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let lib_active = app.top_bar_focus == TopBarFocus::Library
        && !matches!(app.active_modal, ActiveModal::Studio(_));
    let tools_active = app.top_bar_focus == TopBarFocus::Tools
        || matches!(app.active_modal, ActiveModal::Studio(_));
    let search_active =
        app.top_bar_focus == TopBarFocus::Search || matches!(app.active_modal, ActiveModal::Search);

    // Bold +15% larger top bar typography so active switches have zero width jitter
    let many_shelves = app.shelves.len() > 5;
    let base_bar_font = (app
        .window_size
        .width
        .min(app.window_size.height * (16.0 / 9.0))
        * 0.0129)
        .clamp(15.0, 19.0);
    let bar_font = if many_shelves {
        (base_bar_font - 2.0).max(13.5)
    } else {
        base_bar_font
    };
    let bar_pad = if many_shelves { [9, 13] } else { [10, 20] };
    let reveal = app.bar_reveal_t.clamp(0.0, 1.0);

    // Left Search pill (uses View / left-center button, matching left position)
    let search_pill = utility_pill(
        icons::search_icon(),
        i18n::t(lang, "Search", "Cerca"),
        PromptBtn::View,
        search_active,
        bar_font,
        app,
        Message::OpenSearch,
    );

    // Center Main Library Shelf Bar (Home, Switch, PC, Uncategorized, [Auto-Emulators], New Games)
    let mut lib_tabs = row![].spacing(4).align_y(Alignment::Center);
    for (idx, shelf) in app.shelves.iter().enumerate() {
        let label = match lang {
            crate::model::Lang::En => shelf.name_en.as_str(),
            crate::model::Lang::It => shelf.name_it.as_str(),
        };
        let is_selected = idx == app.active_shelf_idx;
        let tab_btn = button(
            text(label)
                .size(bar_font)
                .font(theme::font_bold())
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .padding(bar_pad)
        .style(move |_, _| theme::bar_tab_button(is_selected, lib_active, false, preset))
        .on_press(Message::SelectShelf(idx));
        lib_tabs = lib_tabs.push(tab_btn);
    }

    let lib_content: Element<'_, Message> = if many_shelves || app.window_size.width < 1650.0 {
        container(
            iced::widget::scrollable(lib_tabs)
                .direction(iced::widget::scrollable::Direction::Horizontal(
                    iced::widget::scrollable::Scrollbar::new()
                        .width(0)
                        .margin(0)
                        .scroller_width(0),
                ))
                .style(|_, _| theme::invisible_scrollable_style()),
        )
        .max_width((app.window_size.width - 460.0).max(240.0))
        .into()
    } else {
        lib_tabs.into()
    };

    let lib_pill = container(lib_content)
        .padding([5, 7])
        .style(move |_| {
            let t = if lib_active { reveal } else { (1.0 - reveal) * 0.45 };
            let mut s = theme::bar_shell_style_t(lib_active, t, preset);
            if lib_active && reveal < 0.999 {
                let glow = 0.30 + 0.55 * reveal;
                s.border = Border {
                    radius: 999.0.into(),
                    width: 1.0 + 0.8 * (1.0 - reveal),
                    color: Color::from_rgba(
                        pal.accent_bright.r,
                        pal.accent_bright.g,
                        pal.accent_bright.b,
                        glow,
                    ),
                };
            }
            s
        });

    // Right Settings pill (uses Menu / right-center button, matching right position)
    let settings_msg = if matches!(app.active_modal, ActiveModal::Studio(_)) {
        Message::ToggleTopBars
    } else {
        Message::SelectTool(StudioTab::Settings)
    };
    let settings_pill = utility_pill(
        icons::settings_icon(),
        i18n::t(lang, "Settings", "Impostazioni"),
        PromptBtn::Menu,
        tools_active,
        bar_font,
        app,
        settings_msg,
    );

    let clock_el = || render_clock_widget(&app.config.appearance, lang);
    let left_badge: Element<'_, Message> =
        if app.config.appearance.show_clock && app.config.appearance.clock_position == ClockPosition::TopLeft {
            clock_el()
        } else {
            Space::with_width(0).into()
        };
    let right_badge: Element<'_, Message> =
        if app.config.appearance.show_clock && app.config.appearance.clock_position == ClockPosition::TopRight {
            clock_el()
        } else {
            Space::with_width(0).into()
        };

    let center_cluster = row![search_pill, lib_pill, settings_pill]
        .spacing(12)
        .align_y(Alignment::Center);

    let bar = row![
        left_badge,
        Space::with_width(Length::Fill),
        center_cluster,
        Space::with_width(Length::Fill),
        right_badge,
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(bar)
        .width(Length::Fill)
        .padding(iced::Padding {
            top: (app.window_size.height * 0.0264).clamp(16.0, 38.0),
            right: 28.0,
            bottom: 8.0,
            left: 28.0,
        })
        .into()
}
