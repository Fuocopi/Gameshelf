use crate::icons;
use crate::model::{
    ActiveModal, AppearanceConfig, ClockDateMode, ClockPosition, ClockSize, ClockStyle, Lang,
    StudioTab, TopBarFocus,
};
use crate::state::{GameshelfApp, Message};
use crate::theme;
use crate::ui::prompts::{self, PromptBtn};
use iced::widget::{button, column, container, row, stack, svg, text, Space};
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

pub fn render_clock_widget<'a>(
    ap: &AppearanceConfig,
    lang: Lang,
    wave_time: f32,
) -> Element<'a, Message> {
    let dt = chrono::Local::now();
    let now_str = format_clock_display(ap, lang, &dt);
    let pal = theme::palette(ap.accent);
    let font_sz = match ap.clock_size {
        ClockSize::Small => 13.5,
        ClockSize::Medium => 16.5,
        ClockSize::Large => 21.0,
    };
    let time_only = format_clock_display(
        &AppearanceConfig {
            clock_date_mode: ClockDateMode::Off,
            ..ap.clone()
        },
        lang,
        &dt,
    );
    let date_only = if ap.clock_date_mode == ClockDateMode::Off {
        String::new()
    } else {
        now_str
            .split("  ·  ")
            .next()
            .unwrap_or("")
            .to_string()
    };

    match ap.clock_style {
        ClockStyle::Plain => container(
            text(now_str)
                .size(font_sz)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.95, 0.92, 0.98)),
        )
        .padding([6, 10])
        .into(),
        ClockStyle::Pill => container(
            text(now_str)
                .size(font_sz)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.92, 0.89, 0.96)),
        )
        .padding([8, 16])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.13, 0.11, 0.16, 0.62))),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
            },
            ..Default::default()
        })
        .into(),
        ClockStyle::GlassCard => {
            let bar = container(Space::with_width(3.5).height(if date_only.is_empty() {
                font_sz + 4.0
            } else {
                font_sz + 18.0
            }))
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.accent_bright)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
            let mut txt_col = column![text(time_only)
                .size(font_sz + 1.5)
                .font(theme::font_bold())
                .color(Color::WHITE)]
            .spacing(1);
            if !date_only.is_empty() {
                txt_col = txt_col.push(
                    text(date_only)
                        .size((font_sz - 5.0).max(10.0))
                        .font(theme::font_semibold())
                        .color(pal.accent_bright),
                );
            }
            container(row![bar, txt_col].spacing(9).align_y(Alignment::Center))
                .padding([7, 14])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.10, 0.08, 0.15, 0.78))),
                    border: Border {
                        radius: 10.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(
                            pal.accent_bright.r,
                            pal.accent_bright.g,
                            pal.accent_bright.b,
                            0.36,
                        ),
                    },
                    ..Default::default()
                })
                .into()
        }
        ClockStyle::MonoTech => {
            let line = if date_only.is_empty() {
                time_only
            } else {
                format!("{time_only} // {}", date_only.to_ascii_uppercase())
            };
            container(
                text(line)
                    .size((font_sz - 1.0).max(12.0))
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.49, 0.89, 0.77)),
            )
            .padding([6, 13])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.08, 0.88))),
                border: Border {
                    radius: 6.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.49, 0.89, 0.77, 0.45),
                },
                ..Default::default()
            })
            .into()
        }
        ClockStyle::EditorialSplit => {
            let (hh, rest) = time_only
                .split_once(':')
                .map(|(h, r)| (h.to_string(), format!(":{r}")))
                .unwrap_or((time_only.clone(), String::new()));
            let rhs = if date_only.is_empty() {
                column![text(rest)
                    .size((font_sz - 2.0).max(11.0))
                    .font(theme::font_bold())
                    .color(Color::WHITE)]
            } else {
                column![
                    text(rest)
                        .size((font_sz - 2.0).max(11.0))
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    text(date_only)
                        .size((font_sz - 5.5).max(9.5))
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(1)
            };
            container(
                row![
                    text(hh)
                        .size(font_sz + 8.0)
                        .font(theme::font_bold())
                        .color(pal.accent_bright),
                    rhs,
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 14])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.08, 0.06, 0.13, 0.72))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                },
                ..Default::default()
            })
            .into()
        }
        ClockStyle::AccentPulse => {
            let pulse = 0.45 + 0.55 * ((wave_time * 3.0).sin() * 0.5 + 0.5);
            let dot = container(Space::with_width(8).height(8)).style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.49, 0.89, 0.77, pulse))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
            container(
                row![
                    dot,
                    text(now_str)
                        .size(font_sz)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([7, 15])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.09, 0.06, 0.14, 0.84))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(
                        pal.accent_bright.r,
                        pal.accent_bright.g,
                        pal.accent_bright.b,
                        0.42,
                    ),
                },
                ..Default::default()
            })
            .into()
        }
    }
}

fn utility_icon_pill<'a>(
    icon: svg::Handle,
    btn: PromptBtn,
    active: bool,
    app: &GameshelfApp,
    msg: Message,
) -> Element<'a, Message> {
    let pal = theme::palette(app.config.appearance.accent);
    let shell_style = theme::bar_shell_style(active, app.config.appearance.accent);

    button(
        container(
            row![
                svg(icon).width(17).height(17),
                prompts::btn_text(
                    app.controller_brand,
                    btn,
                    pal.accent_bright,
                    12.0,
                ),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(42.0))
        .center_y(42.0),
    )
    .height(Length::Fixed(42.0))
    .padding([0, 14])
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

    let downloads_active = matches!(app.active_modal, ActiveModal::Downloads);
    let lib_active = app.top_bar_focus == TopBarFocus::Library
        && !matches!(app.active_modal, ActiveModal::Studio(_) | ActiveModal::Downloads);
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

    // Top-left T4 compact utility icons: Search (View) + Settings (Menu)
    let search_pill = utility_icon_pill(
        icons::search_icon(),
        PromptBtn::View,
        search_active,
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
        let is_selected = idx == app.active_shelf_idx && !downloads_active;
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
        .max_width((app.window_size.width - 430.0).max(240.0))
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

    let settings_msg = if matches!(app.active_modal, ActiveModal::Studio(_)) {
        Message::ToggleTopBars
    } else {
        Message::SelectTool(StudioTab::Settings)
    };
    let settings_pill = utility_icon_pill(
        icons::settings_icon(),
        PromptBtn::Menu,
        tools_active,
        app,
        settings_msg,
    );

    let clock_el = || render_clock_widget(&app.config.appearance, lang, app.wave_time);
    let left_badge: Element<'_, Message> =
        if app.config.appearance.show_clock && app.config.appearance.clock_position == ClockPosition::TopLeft {
            row![clock_el(), search_pill, settings_pill]
                .spacing(10)
                .align_y(Alignment::Center)
                .into()
        } else {
            row![search_pill, settings_pill]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        };

    // Compact T4+T3 Downloads progress chip inside right capsule (no "DL" text)
    let dl_total =
        app.active_downloads.len() + app.config.ui.pending_launcher_installs.len();
    let (sum_done, sum_need) = app.active_downloads.iter().fold((0u64, 0u64), |acc, d| {
        (acc.0.saturating_add(d.bytes_downloaded), acc.1.saturating_add(d.bytes_to_download))
    });
    let overall_pct = if sum_need > 0 {
        ((sum_done as f64 / sum_need as f64) * 100.0).floor().clamp(0.0, 100.0) as u32
    } else {
        0
    };
    let dl_chip_row: Element<'_, Message> = if dl_total > 0 {
        let lbl = if sum_need==0 || app.active_downloads.iter().any(|d|d.bytes_to_download==0) {
            format!("{dl_total}")
        } else if dl_total > 1 {
            format!("{overall_pct}% · {dl_total}")
        } else {
            format!("{}%", crate::downloads::percent(sum_done, sum_need))
        };
        row![
            svg(icons::download_icon()).width(14).height(14),
            text(lbl)
                .size(12.5)
                .font(theme::font_bold())
                .wrapping(iced::widget::text::Wrapping::None)
                .color(if downloads_active {
                    Color::WHITE
                } else {
                    Color::from_rgb(0.663, 0.863, 0.800)
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            svg(icons::download_icon()).width(14).height(14),
            prompts::btn_text(app.controller_brand, PromptBtn::Downloads, pal.accent_bright, 12.0),
        ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
    };

    let dl_chip = button(
        container(dl_chip_row)
            .height(Length::Fixed(32.0))
            .center_y(32.0),
    )
    .height(Length::Fixed(32.0))
    .padding([0, if dl_total > 0 { 11 } else { 9 }])
    .style(move |_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if downloads_active {
                pal.bar_fill
            } else if dl_total > 0 {
                Color::from_rgba(0.663, 0.863, 0.800, if hov { 0.24 } else { 0.14 })
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, if hov { 0.12 } else { 0.05 })
            })),
            text_color: Color::WHITE,
            border: Border {
                radius: 999.0.into(),
                width: if downloads_active { 1.8 } else { 1.0 },
                color: if downloads_active || hov {
                    Color::WHITE
                } else if dl_total > 0 {
                    Color::from_rgba(0.663, 0.863, 0.800, 0.45)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                },
            },
            ..Default::default()
        }
    })
    .on_press(if downloads_active {
        Message::CloseDownloads
    } else {
        Message::OpenDownloads
    });

    // Unified T2 top-right glass capsule ([ DownloadsChip | Clock | ⏻ BackKey ], height 40px)
    let power_trigger = button(
        container(
            row![
                svg(icons::power_icon("#f4b8c4")).width(15).height(15),
                prompts::btn_text(
                    app.controller_brand,
                    PromptBtn::Back,
                    Color::from_rgb(0.976, 0.565, 0.635),
                    12.0,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(38.0))
        .center_y(38.0),
    )
    .padding([0, 12])
    .height(Length::Fixed(38.0))
    .style(|_, status| {
        let hov = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if hov {
                Color::from_rgba(0.863, 0.149, 0.267, 0.34)
            } else {
                Color::TRANSPARENT
            })),
            text_color: Color::WHITE,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(Message::OpenPowerMenu);

    let show_top_right_clock =
        app.config.appearance.show_clock && app.config.appearance.clock_position == ClockPosition::TopRight;

    let divider = || {
        container(Space::with_width(1.0).height(18.0)).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
            ..Default::default()
        })
    };

    let right_capsule_inner: Element<'_, Message> = if show_top_right_clock {
        let now_local = chrono::Local::now();
        let clk_str = format_clock_display(&app.config.appearance, lang, &now_local);
        let single_line = clk_str.replace('\n', " · ");
        row![
            dl_chip,
            divider(),
            container(
                text(single_line)
                    .size(13.5)
                    .font(theme::font_semibold())
                    .color(theme::TEXT_PRIMARY),
            )
            .height(Length::Fixed(38.0))
            .center_y(38.0)
            .padding([0, 10]),
            divider(),
            power_trigger,
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![dl_chip, divider(), power_trigger]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
    };

    let right_badge: Element<'_, Message> = container(right_capsule_inner)
        .height(Length::Fixed(40.0))
        .center_y(40.0)
        .padding([0, 4])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.086, 0.071, 0.129, 0.86))),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            },
            ..Default::default()
        })
        .into();

    let center_cluster = row![lib_pill]
        .spacing(12)
        .align_y(Alignment::Center);

    let bar = stack![
        container(center_cluster)
            .width(Length::Fill)
            .height(Length::Fixed(48.0))
            .center_x(Length::Fill)
            .center_y(48.0),
        container(
            row![
                left_badge,
                Space::with_width(Length::Fill),
                right_badge,
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(48.0))
        .center_y(48.0),
    ]
    .width(Length::Fill)
    .height(Length::Fixed(48.0));

    container(bar)
        .width(Length::Fill)
        .padding(iced::Padding {
            top: (app.window_size.height * 0.0264).clamp(16.0, 38.0),
            right: 26.0,
            bottom: 8.0,
            left: 26.0,
        })
        .into()
}
