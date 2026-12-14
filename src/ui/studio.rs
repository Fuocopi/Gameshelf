use crate::i18n;
use crate::model::{
    AccentPreset, AppearanceControl, BackdropMode, FilterMode, HomeStyle, KeyboardTarget, Lang,
    SettingsSection, SortMode, StudioTab, ThemePreset, WallpaperAspect, WallpaperMinRes,
};
use crate::state::{GameshelfApp, Message};
use crate::theme;
use crate::ui::prompts::{self, PromptBtn};
use iced::widget::{
    button, checkbox, column, container, row, scrollable, slider, text, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

pub fn view(app: &GameshelfApp, tab: StudioTab) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    // Selective live-peek: when editing a visual Appearance control, the modal shell & all other controls
    // fade completely (0.0) while ONLY the active setting stays at ~15% opacity so you see the shelf unobstructed.
    let is_selective_peek = tab == StudioTab::Appearance
        && app.active_appearance_control.is_some()
        && app.appearance_peek_alpha < 0.995;
    let shell_alpha = if is_selective_peek {
        ((app.appearance_peek_alpha - 0.14) / 0.86).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let active_alpha = if is_selective_peek {
        app.appearance_peek_alpha.clamp(0.15, 1.0)
    } else {
        1.0
    };

    let title_str = match tab {
        StudioTab::Appearance => i18n::t(lang, "Appearance", "Aspetto"),
        StudioTab::SortFilter => i18n::t(lang, "Sort & filter", "Ordina e filtra"),
        StudioTab::Settings => i18n::t(lang, "Settings", "Impostazioni"),
    };

    let header = container(
        row![
            column![
                text(format!("GAMESHELF STUDIO  ·  {}", title_str.to_ascii_uppercase()))
                    .size(11.5)
                    .font(theme::font_bold())
                    .color(Color::from_rgba(
                        pal.accent_bright.r,
                        pal.accent_bright.g,
                        pal.accent_bright.b,
                        0.90 * shell_alpha,
                    )),
                text(title_str)
                    .size(24)
                    .font(theme::font_bold())
                    .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, shell_alpha)),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            if tab == StudioTab::Appearance {
                text(i18n::t(
                    lang,
                    "Editing hides modal so you can preview live",
                    "Le modifiche nascondono il menu per l'anteprima dal vivo",
                ))
                .size(13)
                .color(Color::from_rgba(theme::TEXT_MUTED.r, theme::TEXT_MUTED.g, theme::TEXT_MUTED.b, shell_alpha))
            } else {
                text("").size(12)
            },
        ]
        .align_y(Alignment::Center),
    )
    .padding([18, 28])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.15, 0.13, 0.18, 0.92 * shell_alpha))),
        border: Border {
            radius: iced::border::Radius {
                top_left: 22.0,
                top_right: 22.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    });

    let left_nav = container(
        column![
            nav_item_alpha(
                i18n::t(lang, "Appearance", "Aspetto"),
                tab == StudioTab::Appearance,
                preset,
                shell_alpha,
                Message::SwitchStudioTab(StudioTab::Appearance),
            ),
            nav_item_alpha(
                i18n::t(lang, "Sort & filter", "Ordina e filtra"),
                tab == StudioTab::SortFilter,
                preset,
                shell_alpha,
                Message::SwitchStudioTab(StudioTab::SortFilter),
            ),
            nav_item_alpha(
                i18n::t(lang, "Settings", "Impostazioni"),
                tab == StudioTab::Settings,
                preset,
                shell_alpha,
                Message::SwitchStudioTab(StudioTab::Settings),
            ),
        ]
        .spacing(8),
    )
    .width(((app.window_size.width * 0.86).min(1360.0).max(320.0) * 0.22).clamp(170.0, 245.0))
    .height(Length::Fill)
    .padding(18)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.105, 0.090, 0.129, 0.92 * shell_alpha))),
        ..Default::default()
    });

    let right_body: Element<'_, Message> = match tab {
        StudioTab::Appearance => view_appearance_controls(app, shell_alpha, active_alpha),
        StudioTab::SortFilter => view_sort_filter(app),
        StudioTab::Settings => view_settings(app),
    };

    let right_pane = container(
        scrollable(container(right_body).padding([22, 28]).width(Length::Fill))
            .height(Length::Fill)
            .style(move |_, _| {
                if shell_alpha < 0.05 {
                    theme::invisible_scrollable_style()
                } else {
                    theme::slim_scrollable_style(preset)
                }
            }),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let footer = container(
        row![
            prompts::footer_bar(
                vec![
                    prompts::tab_pair_alpha(
                        app.controller_brand,
                        i18n::t(lang, "Switch section", "Cambia sezione"),
                        pal.accent_bright,
                        12.0,
                        shell_alpha,
                    ),
                    prompts::pair_alpha(
                        app.controller_brand,
                        PromptBtn::Back,
                        i18n::t(lang, "Back", "Indietro"),
                        pal.accent_bright,
                        12.0,
                        shell_alpha,
                    ),
                ],
                shell_alpha,
            ),
            Space::with_width(Length::Fill),
            button(
                text(i18n::t(lang, "Save", "Salva"))
                    .size(14)
                    .font(theme::font_semibold())
                    .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, shell_alpha)),
            )
            .padding([9, 24])
            .style(move |_, _| alpha_card_btn(true, preset, shell_alpha))
            .on_press(Message::SaveConfigNow),
        ]
        .align_y(Alignment::Center),
    )
    .padding([14, 28])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.125, 0.108, 0.149, 0.92 * shell_alpha))),
        border: Border {
            radius: iced::border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 22.0,
                bottom_left: 22.0,
            },
            width: if shell_alpha > 0.02 { 1.0 } else { 0.0 },
            color: Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.18 * shell_alpha),
        },
        ..Default::default()
    });

    let studio_w = (app.window_size.width * 0.86).min(1360.0).max(320.0);
    let studio_h = (app.window_size.height * 0.86).min(940.0).max(320.0);
    let panel = container(
        column![
            header,
            row![left_nav, right_pane].height(Length::Fill),
            footer,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(studio_w)
    .height(studio_h)
    .clip(true)
    .style(move |_| theme::modal_shell_style_peek(preset, shell_alpha));

    crate::ui::modal_backdrop(
        panel.into(),
        Color::from_rgba(0.04, 0.03, 0.06, 0.68 * shell_alpha),
        Message::CloseModal,
    )
}

fn alpha_card_btn(selected: bool, preset: AccentPreset, alpha: f32) -> iced::widget::button::Style {
    let mut st = theme::card_button_style(selected, false, preset);
    let a = alpha.clamp(0.0, 1.0);
    if let Some(Background::Color(ref mut c)) = st.background {
        c.a *= a;
    }
    st.text_color.a *= a;
    st.border.color.a *= a;
    if a < 0.02 {
        st.border.width = 0.0;
    }
    st
}

fn alpha_slider_style(preset: AccentPreset, alpha: f32) -> iced::widget::slider::Style {
    let mut st = theme::purple_slider_style(preset, false);
    let a = alpha.clamp(0.0, 1.0);
    if let Background::Color(ref mut c) = st.rail.backgrounds.0 {
        c.a *= a;
    }
    if let Background::Color(ref mut c) = st.rail.backgrounds.1 {
        c.a *= a;
    }
    if let Background::Color(ref mut c) = st.handle.background {
        c.a *= a;
    }
    st.handle.border_color.a *= a;
    st
}

fn nav_item_alpha<'a>(
    label: &'a str,
    active: bool,
    preset: AccentPreset,
    alpha: f32,
    msg: Message,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(14.5)
            .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, alpha)),
    )
    .width(Length::Fill)
    .padding([11, 16])
    .style(move |_, _| alpha_card_btn(active, preset, alpha))
    .on_press(msg)
    .into()
}

fn group_card<'a>(title: &'a str, body: Element<'a, Message>) -> Element<'a, Message> {
    container(
        column![
            text(title).size(14).color(theme::TEXT_PRIMARY),
            body,
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .padding(16)
    .width(Length::Fill)
    .style(|_| theme::subtle_card_style())
    .into()
}

fn peek_group_card<'a>(
    title: &'a str,
    card_alpha: f32,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    container(
        column![
            text(title)
                .size(13.5)
                .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, card_alpha)),
            body,
        ]
        .spacing(10)
        .width(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .style(move |_| theme::appearance_card_style(card_alpha))
    .into()
}

fn slider_row_alpha<'a>(
    label: &'a str,
    val_label: String,
    val: u16,
    range: std::ops::RangeInclusive<u16>,
    preset: AccentPreset,
    ctrl_alpha: f32,
    on_change: impl Fn(u16) -> Message + 'a,
) -> Element<'a, Message> {
    let a = ctrl_alpha.clamp(0.0, 1.0);
    column![
        row![
            text(label)
                .size(13)
                .color(Color::from_rgba(theme::TEXT_MUTED.r, theme::TEXT_MUTED.g, theme::TEXT_MUTED.b, a)),
            Space::with_width(Length::Fill),
            text(val_label)
                .size(13)
                .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, a)),
        ],
        slider(range, val, on_change).style(move |_, _| alpha_slider_style(preset, a)),
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

fn view_appearance_controls(
    app: &GameshelfApp,
    shell_alpha: f32,
    active_alpha: f32,
) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let ap = &app.config.appearance;
    let ctrl_alpha = |ctrl: AppearanceControl| -> f32 {
        if app.active_appearance_control == Some(ctrl) {
            active_alpha
        } else {
            shell_alpha
        }
    };

    let covers_group = peek_group_card(
        i18n::t(lang, "Covers", "Copertine"),
        shell_alpha,
        column![
            row![
                slider_row_alpha(
                    i18n::t(lang, "Size", "Dimensione"),
                    format!("{}%", ap.cover_size),
                    ap.cover_size,
                    75..=135,
                    preset,
                    ctrl_alpha(AppearanceControl::CoverSize),
                    Message::SetCoverSize,
                ),
                slider_row_alpha(
                    i18n::t(lang, "Corner radius", "Arrotondamento"),
                    format!("{}px", ap.radius),
                    ap.radius,
                    4..=30,
                    preset,
                    ctrl_alpha(AppearanceControl::Radius),
                    Message::SetRadius,
                ),
            ]
            .spacing(14),
            row![
                slider_row_alpha(
                    i18n::t(lang, "Aspect width", "Larghezza / altezza"),
                    format!("{}%", ap.aspect),
                    ap.aspect,
                    65..=100,
                    preset,
                    ctrl_alpha(AppearanceControl::Aspect),
                    Message::SetAspect,
                ),
                slider_row_alpha(
                    i18n::t(lang, "Spacing", "Spaziatura"),
                    format!("{}px", ap.spacing),
                    ap.spacing,
                    12..=64,
                    preset,
                    ctrl_alpha(AppearanceControl::Spacing),
                    Message::SetSpacing,
                ),
            ]
            .spacing(14),
            row![
                slider_row_alpha(
                    i18n::t(lang, "Focus zoom", "Dimensione alla selezione"),
                    format!("{}%", ap.focus_scale),
                    ap.focus_scale,
                    105..=140,
                    preset,
                    ctrl_alpha(AppearanceControl::FocusScale),
                    Message::SetFocusScale,
                ),
                slider_row_alpha(
                    i18n::t(lang, "Title size", "Dimensione titolo"),
                    format!("{}%", ap.title_scale),
                    ap.title_scale,
                    80..=130,
                    preset,
                    ctrl_alpha(AppearanceControl::TitleScale),
                    Message::SetTitleScale,
                ),
            ]
            .spacing(14),
        ]
        .spacing(10)
        .into(),
    );

    let acc_a = ctrl_alpha(AppearanceControl::Accent);
    let mut accent_btns = row![].spacing(6);
    for a in [
        AccentPreset::Lavender,
        AccentPreset::Violet,
        AccentPreset::Rose,
        AccentPreset::Mint,
    ] {
        accent_btns = accent_btns.push(
            button(
                text(i18n::accent_label(lang, a))
                    .size(12)
                    .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, acc_a)),
            )
            .padding([7, 10])
            .style(move |_, _| alpha_card_btn(ap.accent == a, preset, acc_a))
            .on_press(Message::SetAccent(a)),
        );
    }

    let bg_a = ctrl_alpha(AppearanceControl::BackdropMode);
    let mut bg_btns = row![].spacing(6);
    for b in [BackdropMode::Game, BackdropMode::Dark, BackdropMode::Pure] {
        bg_btns = bg_btns.push(
            button(
                text(i18n::backdrop_label(lang, b))
                    .size(12)
                    .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, bg_a)),
            )
            .padding([7, 10])
            .style(move |_, _| alpha_card_btn(ap.backdrop_mode == b, preset, bg_a))
            .on_press(Message::SetBackdropMode(b)),
        );
    }

    let mut home_btns = row![].spacing(6);
    for h in [
        HomeStyle::Carousel,
        HomeStyle::ContinueHero,
        HomeStyle::QuickPills,
    ] {
        let msg = if h == HomeStyle::Carousel {
            Message::SetHomeStyle(h)
        } else {
            Message::ShowTodoNotice(
                i18n::t(
                    lang,
                    "Alternate Home Resume Playing layouts are pending mockup selection and will be implemented next.",
                    "I layout alternativi di Continua a giocare per Home saranno implementati dopo la scelta del mockup.",
                )
                .to_string(),
            )
        };
        home_btns = home_btns.push(
            button(
                text(i18n::home_style_label(lang, h))
                    .size(12)
                    .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, shell_alpha)),
            )
            .padding([7, 10])
            .style(move |_, _| alpha_card_btn(ap.home_style == h, preset, shell_alpha))
            .on_press(msg),
        );
    }

    let theme_group = peek_group_card(
        i18n::t(lang, "Theme & Backdrop", "Tema e sfondo"),
        shell_alpha,
        column![
            text(i18n::t(lang, "Accent color", "Colore di risalto"))
                .size(12)
                .color(Color::from_rgba(theme::TEXT_MUTED.r, theme::TEXT_MUTED.g, theme::TEXT_MUTED.b, acc_a)),
            accent_btns,
            text(i18n::t(lang, "Background scene", "Scena di sfondo"))
                .size(12)
                .color(Color::from_rgba(theme::TEXT_MUTED.r, theme::TEXT_MUTED.g, theme::TEXT_MUTED.b, bg_a)),
            bg_btns,
            text(i18n::t(lang, "Home layout (alternate styles not implemented yet)", "Stile Home (stili alternativi non ancora implementati)"))
                .size(12)
                .color(Color::from_rgba(theme::TEXT_MUTED.r, theme::TEXT_MUTED.g, theme::TEXT_MUTED.b, shell_alpha)),
            home_btns,
        ]
        .spacing(8)
        .into(),
    );

    let motion_group = peek_group_card(
        i18n::t(lang, "Behavior & Clock", "Comportamento e orologio"),
        shell_alpha,
        column![
            checkbox(
                i18n::t(lang, "Reduce motion", "Riduci animazioni"),
                ap.reduced_motion,
            )
            .on_toggle(Message::ToggleReducedMotion),
            row![
                checkbox(
                    i18n::t(lang, "Show clock", "Mostra orologio"),
                    ap.show_clock,
                )
                .on_toggle(Message::ToggleShowClock),
                checkbox(
                    i18n::t(lang, "24h", "24h"),
                    ap.clock24,
                )
                .on_toggle(Message::ToggleClock24),
            ]
            .spacing(20),
            button(
                text(i18n::t(lang, "Reset defaults", "Ripristina predefiniti"))
                    .size(12)
                    .color(Color::from_rgba(theme::TEXT_PRIMARY.r, theme::TEXT_PRIMARY.g, theme::TEXT_PRIMARY.b, shell_alpha)),
            )
            .padding([7, 12])
            .style(move |_, _| alpha_card_btn(false, preset, shell_alpha))
            .on_press(Message::RequestResetAppearance),
        ]
        .spacing(8)
        .into(),
    );

    column![covers_group, theme_group, motion_group]
        .spacing(12)
        .into()
}

fn view_sort_filter(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;

    let mut shelf_pills = row![].spacing(8);
    for sh in app.shelves.iter().filter(|s| !s.is_new_games) {
        let label = match lang {
            Lang::En => sh.name_en.as_str(),
            Lang::It => sh.name_it.as_str(),
        };
        let active = app.sort_target_shelf_id == sh.id;
        shelf_pills = shelf_pills.push(
            button(text(label).size(13))
                .padding([8, 15])
                .style(move |_, _| theme::card_button_style(active, false, preset))
                .on_press(Message::SetSortTargetShelf(sh.id.clone())),
        );
    }

    let current_sort = app
        .config
        .ui
        .sorts
        .get(&app.sort_target_shelf_id)
        .copied()
        .unwrap_or(if app.sort_target_shelf_id == "home" {
            SortMode::Recent
        } else {
            SortMode::Title
        });
    let current_filter = app
        .config
        .ui
        .filters
        .get(&app.sort_target_shelf_id)
        .copied()
        .unwrap_or(FilterMode::All);

    let mut sort_btns = row![].spacing(8);
    for s in [
        SortMode::Recent,
        SortMode::Title,
        SortMode::Playtime,
        SortMode::Release,
        SortMode::Custom,
    ] {
        sort_btns = sort_btns.push(
            button(text(i18n::sort_label(lang, s)).size(12.5))
                .padding([8, 13])
                .style(move |_, _| theme::card_button_style(current_sort == s, false, preset))
                .on_press(Message::SetShelfSort(s)),
        );
    }

    let mut filter_btns = row![].spacing(8);
    for f in [
        FilterMode::All,
        FilterMode::Favorites,
        FilterMode::Played,
        FilterMode::Unplayed,
    ] {
        filter_btns = filter_btns.push(
            button(text(i18n::filter_label(lang, f)).size(12.5))
                .padding([8, 13])
                .style(move |_, _| theme::card_button_style(current_filter == f, false, preset))
                .on_press(Message::SetShelfFilter(f)),
        );
    }

    let mut cats_jump_row = row![].spacing(8);
    if !app.config.ui.categories.is_empty() {
        for cat in &app.config.ui.categories {
            cats_jump_row = cats_jump_row.push(
                button(text(format!("{} ({})", cat.name, cat.game_ids.len())).size(12.5))
                    .padding([8, 13])
                    .style(move |_, _| theme::card_button_style(cat.pinned, false, preset))
                    .on_press(Message::OpenCategoryShelf(cat.id.clone())),
            );
        }
    }

    let mut cards = column![
        group_card(
            i18n::t(lang, "Target shelf", "Scaffale da ordinare"),
            shelf_pills.into(),
        ),
        group_card(
            i18n::t(lang, "Sort by", "Ordina per"),
            column![
                sort_btns,
                text(i18n::t(
                    lang,
                    "Note: Release date sorting is basic (alphabetical on store date text).",
                    "Nota: l'ordinamento per data di uscita è basilare (alfabetico sul testo della data).",
                ))
                .size(11.5)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(8)
            .into(),
        ),
        group_card(
            i18n::t(lang, "Filter", "Mostra"),
            filter_btns.into(),
        ),
    ]
    .spacing(14);

    if !app.config.ui.categories.is_empty() {
        cards = cards.push(group_card(
            i18n::t(lang, "Categories", "Categorie"),
            scrollable(cats_jump_row)
                .direction(scrollable::Direction::Horizontal(Default::default()))
                .style(move |_, _| theme::slim_scrollable_style(preset))
                .into(),
        ));
    }

    cards.into()
}

fn view_settings(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let sections = [
        (
            SettingsSection::LibraryAccounts,
            i18n::t(lang, "Library & Accounts", "Libreria e Account"),
        ),
        (
            SettingsSection::Categories,
            i18n::t(lang, "Shelves & Categories", "Scaffali e Categorie"),
        ),
        (SettingsSection::Display, i18n::t(lang, "Display", "Schermo")),
        (
            SettingsSection::Wallpapers,
            i18n::t(lang, "Wallpaper Search", "Ricerca Sfondi"),
        ),
        (SettingsSection::Audio, i18n::t(lang, "Audio", "Audio")),
        (SettingsSection::Controller, "Controller"),
        (SettingsSection::System, i18n::t(lang, "System", "Sistema")),
    ];

    let mut sec_row = row![].spacing(6);
    for (sec, lbl) in sections {
        let active = app.studio_section == sec;
        sec_row = sec_row.push(
            button(text(lbl).size(12.5))
                .padding([7, 12])
                .style(move |_, _| theme::card_button_style(active, false, preset))
                .on_press(Message::SelectSettingsSection(sec)),
        );
    }
    let sec_bar = scrollable(sec_row)
        .direction(iced::widget::scrollable::Direction::Horizontal(
            iced::widget::scrollable::Scrollbar::new()
                .width(0)
                .margin(0)
                .scroller_width(0),
        ))
        .width(Length::Fill)
        .style(|_, _| theme::invisible_scrollable_style());

    let body: Element<'_, Message> = match app.studio_section {
        SettingsSection::LibraryAccounts => {
            let steam_status = if app.steam_owned_count > 0 {
                format!(
                    "{} ({} {})",
                    i18n::t(lang, "Connected", "Connesso"),
                    app.steam_owned_count,
                    i18n::t(lang, "owned titles", "giochi posseduti")
                )
            } else {
                i18n::t(lang, "Local Steam client detected", "Client Steam locale rilevato")
                    .to_string()
            };
            let epic_status = if app.epic_connected {
                i18n::t(lang, "Epic Legendary connected", "Epic Legendary connesso")
            } else {
                i18n::t(lang, "Epic not linked", "Epic non collegato")
            };

            let accounts_card = group_card(
                i18n::t(lang, "Store accounts", "Account dei negozi"),
                column![
                    row![
                        button(text(i18n::t(lang, "Connect Steam (browser)", "Collega Steam (browser)")).size(13))
                            .padding([9, 15])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::ConnectSteamBrowser),
                        button(text(i18n::t(lang, "Connect Epic (Legendary)", "Collega Epic (Legendary)")).size(13))
                            .padding([9, 15])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::ConnectEpicLegendary),
                    ]
                    .spacing(10),
                    text(i18n::t(
                        lang,
                        "Connect Steam (browser) is incomplete (opens Steam account page only — use the Web API key below for sync). Connect Epic (Legendary) is experimental (uses console sign-in).",
                        "Collega Steam (browser) è incompleto (apre solo la pagina Steam — usa la chiave Web API sotto per sincronizzare). Collega Epic (Legendary) è sperimentale.",
                    ))
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                    text(format!("Steam: {steam_status}  ·  Epic: {epic_status}"))
                        .size(12.5)
                        .color(pal.accent_bright),
                    row![
                        checkbox(i18n::t(lang, "Steam games", "Giochi Steam"), app.config.steam.enabled)
                            .on_toggle(Message::ToggleSteam),
                        checkbox("Epic Games", app.config.stores.epic)
                            .on_toggle(Message::ToggleEpic),
                        checkbox("GOG", app.config.stores.gog)
                            .on_toggle(Message::ToggleGog),
                        checkbox("Ubisoft", app.config.stores.ubisoft)
                            .on_toggle(Message::ToggleUbisoft),
                        checkbox("EA App", app.config.stores.ea)
                            .on_toggle(Message::ToggleEa),
                        checkbox("Xbox", app.config.stores.xbox)
                            .on_toggle(Message::ToggleXbox),
                    ]
                    .spacing(16),
                    text(i18n::t(
                        lang,
                        "Non-Steam stores (Epic, GOG, Ubisoft, EA, Xbox) are partial: they scan locally installed games only, without achievements or full owned-library sync.",
                        "I negozi non-Steam (Epic, GOG, Ubisoft, EA, Xbox) sono parziali: scansionano solo i giochi installati in locale, senza obiettivi o libreria completa.",
                    ))
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                    row![
                        button(text(i18n::t(lang, "Edit Steam Web API key", "Modifica chiave Steam Web API")).size(12.5))
                            .padding([8, 14])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::OpenKeyboard(KeyboardTarget::SteamApiKey)),
                        text(if app.config.steam.web_api_key.is_empty() {
                            i18n::t(lang, "Not set", "Non impostata")
                        } else {
                            i18n::t(lang, "Configured", "Configurata")
                        })
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                ]
                .spacing(10)
                .into(),
            );

            let emu_summary = if app.detected_emulators.is_empty() {
                i18n::t(
                    lang,
                    "Auto-detection active. Any installed emulator (Dolphin, Cemu, PCSX2, RPCS3, Eden…) appears automatically.",
                    "Rilevamento automatico attivo. Gli emulatori installati (Dolphin, Cemu, PCSX2, RPCS3, Eden…) appariranno da soli.",
                )
                .to_string()
            } else {
                app.detected_emulators
                    .iter()
                    .map(|e| format!("{} ({} ROM)", e.name, e.rom_count))
                    .collect::<Vec<_>>()
                    .join(" · ")
            };

            let library_tools = group_card(
                i18n::t(lang, "Zero-maintenance library & emulators", "Libreria automatica ed emulatori"),
                column![
                    checkbox(
                        i18n::t(
                            lang,
                            "Automatically detect installed emulators & ROM folders",
                            "Rileva automaticamente emulatori e cartelle ROM installate",
                        ),
                        app.config.emulators.auto_detect,
                    )
                    .on_toggle(Message::ToggleAutoEmulators),
                    text(emu_summary).size(12.5).color(theme::TEXT_MUTED),
                    row![
                        button(text(i18n::t(lang, "Rescan library now", "Scansiona libreria ora")).size(13))
                            .padding([9, 16])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::RescanLibrary),
                        button(text(format!(
                            "{} ({})",
                            i18n::t(lang, "Restore hidden games", "Mostra giochi nascosti"),
                            app.config.ui.hidden.len()
                        )).size(13))
                            .padding([9, 16])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::UnhideAllGames),
                    ]
                    .spacing(10),
                    text(if app.config.ui.hidden.is_empty() {
                        i18n::t(lang, "Hidden titles: none", "Titoli nascosti: nessuno").to_string()
                    } else {
                        format!(
                            "{}: {}",
                            i18n::t(lang, "Hidden", "Nascosti"),
                            app.config.ui.hidden.join(", ")
                        )
                    })
                    .size(12)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(10)
                .into(),
            );

            let add_custom = group_card(
                i18n::t(lang, "Add custom / Switch game", "Aggiungi gioco Switch / personalizzato"),
                column![
                    row![
                        text_input(
                            i18n::t(lang, "Game title", "Titolo gioco"),
                            &app.new_custom_title,
                        )
                        .on_input(|s| Message::KeyboardEvent(iced::keyboard::Event::KeyPressed {
                            key: iced::keyboard::Key::Named(iced::keyboard::key::Named::F24),
                            modified_key: iced::keyboard::Key::Named(iced::keyboard::key::Named::F24),
                            physical_key: iced::keyboard::key::Physical::Unidentified(iced::keyboard::key::NativeCode::Windows(0)),
                            location: iced::keyboard::Location::Standard,
                            modifiers: iced::keyboard::Modifiers::empty(),
                            text: Some(s.into()),
                        }))
                        .padding([8, 12]),
                        button(text(i18n::t(lang, "Type title", "Scrivi titolo")).size(12.5))
                            .padding([8, 12])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::OpenKeyboard(KeyboardTarget::CustomGameTitle)),
                    ]
                    .spacing(8),
                    row![
                        text(if app.new_custom_exe.is_empty() {
                            i18n::t(lang, "No executable selected", "Nessun eseguibile selezionato")
                        } else {
                            app.new_custom_exe.as_str()
                        })
                        .size(12.5)
                        .color(theme::TEXT_MUTED)
                        .width(Length::Fill),
                        button(text(i18n::t(lang, "Browse .exe", "Sfoglia .exe")).size(12.5))
                            .padding([8, 14])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press(Message::BrowseCustomGameExe),
                        button(text(i18n::t(lang, "Add to Switch", "Aggiungi a Switch")).size(12.5))
                            .padding([8, 14])
                            .style(move |_, _| theme::card_button_style(true, false, preset))
                            .on_press(Message::SaveNewCustomGame),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(i18n::t(
                        lang,
                        "Basic: adds custom shortcuts to the Switch shelf only (shelf selection and custom launch args UI are not implemented yet).",
                        "Basilare: aggiunge scorciatoie solo nello scaffale Switch (selezione scaffale e parametri di avvio non ancora presenti).",
                    ))
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(10)
                .into(),
            );

            column![accounts_card, library_tools, add_custom]
                .spacing(14)
                .into()
        }
        SettingsSection::Categories => {
            let all_shelves = crate::scanners::build_all_candidate_shelves(&app.games, &app.config, &app.history);
            let mut topbar_col = column![].spacing(8);
            let total_shelves = all_shelves.len();
            for (s_idx, sh) in all_shelves.iter().enumerate() {
                let sh_label = match lang {
                    Lang::En => sh.name_en.clone(),
                    Lang::It => sh.name_it.clone(),
                };
                let is_hidden = app.config.ui.hidden_shelves.contains(&sh.id);
                let kind_badge = if sh.id.starts_with("cat:") {
                    i18n::t(lang, "Category", "Categoria")
                } else {
                    i18n::t(lang, "Built-in", "Predefinito")
                };
                let mut row_items = row![
                    column![
                        text(sh_label)
                            .size(15)
                            .font(theme::font_bold())
                            .color(if is_hidden { theme::TEXT_MUTED } else { theme::TEXT_PRIMARY }),
                        text(format!("{} · {} {}", kind_badge, sh.games.len(), i18n::t(lang, "games", "giochi")))
                            .size(12)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center);

                if sh.id == "uncategorized" {
                    let hide_empty = app.config.ui.hide_uncategorized_when_empty;
                    row_items = row_items.push(
                        button(
                            text(i18n::t(lang, "Hide when empty", "Nascondi se vuota"))
                                .size(12.5)
                                .font(theme::font_bold()),
                        )
                        .padding([6, 13])
                        .style(move |_, _| theme::card_button_style(hide_empty, false, preset))
                        .on_press(Message::ToggleHideUncategorizedWhenEmpty),
                    );
                }

                row_items = row_items
                    .push(
                        button(
                            text(if is_hidden {
                                i18n::t(lang, "Show", "Mostra")
                            } else {
                                i18n::t(lang, "Visible", "Visibile")
                            })
                            .size(12.5)
                            .font(theme::font_bold()),
                        )
                        .padding([6, 13])
                        .style(move |_, _| theme::card_button_style(!is_hidden, false, preset))
                        .on_press(Message::ToggleShelfVisible(sh.id.clone())),
                    )
                    .push(
                        button(text("↑").size(14).font(theme::font_bold()))
                            .padding([6, 11])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press_maybe(if s_idx > 0 {
                                Some(Message::MoveShelfUp(sh.id.clone()))
                            } else {
                                None
                            }),
                    )
                    .push(
                        button(text("↓").size(14).font(theme::font_bold()))
                            .padding([6, 11])
                            .style(move |_, _| theme::card_button_style(false, false, preset))
                            .on_press_maybe(if s_idx + 1 < total_shelves {
                                Some(Message::MoveShelfDown(sh.id.clone()))
                            } else {
                                None
                            }),
                    );

                let sh_row = container(row_items)
                .padding([10, 14])
                .style(|_| container::Style {
                    background: Some(Background::Color(theme::CARD_SURFACE)),
                    border: Border {
                        radius: 12.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                    },
                    ..Default::default()
                });
                topbar_col = topbar_col.push(sh_row);
            }

            let topbar_card = group_card(
                i18n::t(lang, "Top Bar Tabs (Removable & Reorderable)", "Schede Barra Superiore (Rimovibili e Riordinabili)"),
                column![
                    text(i18n::t(
                        lang,
                        "Hide or reorder every top-bar tab — including Home, Switch, PC, Uncategorized, New Games, or pinned categories.",
                        "Nascondi o riordina ogni scheda della barra superiore, incluse Home, Switch, PC, Senza categoria e Nuovi giochi.",
                    ))
                    .size(12.5)
                    .color(theme::TEXT_MUTED),
                    topbar_col,
                ]
                .spacing(10)
                .into(),
            );

            let top_actions = group_card(
                i18n::t(lang, "Categories & Steam Collections", "Categorie e Collezioni Steam"),
                column![
                    text(i18n::t(
                        lang,
                        "Import your Steam library collections, create custom categories, reorder them, or pin any category to the top bar.",
                        "Importa le collezioni da Steam, crea categorie personalizzate, riordinale o fissale nella barra superiore.",
                    ))
                    .size(13)
                    .color(theme::TEXT_MUTED),
                    row![
                        button(
                            text(format!("+  {}", i18n::t(lang, "New Category", "Nuova Categoria")))
                                .size(13)
                                .font(theme::font_semibold())
                                .color(pal.accent_bright),
                        )
                        .padding([9, 16])
                        .style(move |_, status| {
                            let hovered = matches!(status, iced::widget::button::Status::Hovered);
                            button::Style {
                                background: if hovered {
                                    Some(Background::Color(Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.16)))
                                } else {
                                    None
                                },
                                text_color: pal.accent_bright,
                                border: Border {
                                    radius: 999.0.into(),
                                    width: 1.0,
                                    color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.35),
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(Message::OpenKeyboard(KeyboardTarget::NewCategory)),
                        button(
                            text(i18n::t(lang, "Import / Sync from Steam", "Importa / Sincronizza da Steam"))
                                .size(13)
                                .font(theme::font_bold()),
                        )
                        .padding([9, 16])
                        .style(move |_, _| theme::card_button_style(false, false, preset))
                        .on_press(Message::ImportSteamCategories),
                    ]
                    .spacing(10),
                ]
                .spacing(10)
                .into(),
            );

            let mut list_col = column![].spacing(10);
            if app.config.ui.categories.is_empty() {
                list_col = list_col.push(
                    text(i18n::t(
                        lang,
                        "No categories yet. Click New Category or Import / Sync from Steam above.",
                        "Nessuna categoria. Clicca Nuova Categoria o Importa / Sincronizza da Steam qui sopra.",
                    ))
                    .size(14)
                    .color(theme::TEXT_MUTED),
                );
            } else {
                let total_cats = app.config.ui.categories.len();
                for (idx, cat) in app.config.ui.categories.iter().enumerate() {
                    let focused = app.category_focus_idx == idx;
                    let card = container(
                        row![
                            column![
                                row![
                                    text(&cat.name)
                                        .size(15.5)
                                        .font(theme::font_bold())
                                        .color(theme::TEXT_PRIMARY),
                                    if cat.steam_collection_id.is_some() {
                                        container(
                                            text("Steam")
                                                .size(11.5)
                                                .font(theme::font_bold())
                                                .color(pal.accent_bright),
                                        )
                                        .padding([2, 8])
                                        .style(|_| theme::subtle_card_style())
                                    } else {
                                        container(Space::with_width(0))
                                    },
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                text(format!(
                                    "{} {}{}",
                                    cat.game_ids.len(),
                                    i18n::t(lang, "games", "giochi"),
                                    if cat.pinned {
                                        i18n::t(lang, " · Pinned to Top Bar", " · Nella barra in alto")
                                    } else {
                                        ""
                                    }
                                ))
                                .size(12.5)
                                .color(theme::TEXT_MUTED),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            button(
                                text(if cat.pinned {
                                    i18n::t(lang, "Pinned", "Fissata")
                                } else {
                                    i18n::t(lang, "Pin", "Fissa")
                                })
                                .size(12.5)
                                .font(theme::font_bold()),
                            )
                            .padding([7, 13])
                            .style(move |_, _| theme::card_button_style(cat.pinned, focused, preset))
                            .on_press(Message::ToggleCategoryPinned(cat.id.clone())),
                            button(text("↑").size(14).font(theme::font_bold()))
                                .padding([7, 11])
                                .style(move |_, _| theme::card_button_style(false, false, preset))
                                .on_press_maybe(if idx > 0 {
                                    Some(Message::MoveCategoryUp(cat.id.clone()))
                                } else {
                                    None
                                }),
                            button(text("↓").size(14).font(theme::font_bold()))
                                .padding([7, 11])
                                .style(move |_, _| theme::card_button_style(false, false, preset))
                                .on_press_maybe(if idx + 1 < total_cats {
                                    Some(Message::MoveCategoryDown(cat.id.clone()))
                                } else {
                                    None
                                }),
                            button(text(i18n::t(lang, "Rename", "Rinomina")).size(12.5))
                                .padding([7, 12])
                                .style(move |_, _| theme::card_button_style(false, false, preset))
                                .on_press(Message::OpenKeyboard(KeyboardTarget::RenameCategory(cat.id.clone()))),
                            button(text(i18n::t(lang, "Delete", "Elimina")).size(12.5))
                                .padding([7, 12])
                                .style(move |_, _| theme::card_button_style(false, false, preset))
                                .on_press(Message::RequestDeleteCategory(cat.id.clone())),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([12, 16])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if focused {
                            theme::CARD_HOVER
                        } else {
                            theme::CARD_SURFACE
                        })),
                        border: Border {
                            radius: 14.0.into(),
                            width: if focused { 1.8 } else { 1.0 },
                            color: if focused {
                                pal.accent_bright
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                            },
                        },
                        ..Default::default()
                    });
                    list_col = list_col.push(card);
                }
            }

            let hint = prompts::footer_bar(
                vec![
                    prompts::pair(
                        app.controller_brand,
                        PromptBtn::X,
                        i18n::t(lang, "Move Up", "Sposta su"),
                        pal.accent_bright,
                        12.0,
                    ),
                    prompts::pair(
                        app.controller_brand,
                        PromptBtn::Y,
                        i18n::t(lang, "Sync Steam", "Sincronizza Steam"),
                        pal.accent_bright,
                        12.0,
                    ),
                ],
                1.0,
            );

            column![
                topbar_card,
                top_actions,
                group_card(
                    i18n::t(lang, "Your Categories (order = Top Bar order)", "Le tue Categorie (ordine = barra superiore)"),
                    column![list_col, hint].spacing(12).into(),
                ),
            ]
            .spacing(14)
            .into()
        }
        SettingsSection::Display => {
            let mut theme_row = row![].spacing(8);
            for tp in [
                ThemePreset::NightPurple,
                ThemePreset::MidnightIndigo,
                ThemePreset::ObsidianRose,
                ThemePreset::DeepEmerald,
                ThemePreset::GraphiteGlass,
            ] {
                let selected = app.config.appearance.theme_preset == tp;
                theme_row = theme_row.push(
                    button(text(i18n::theme_preset_label(lang, tp)).size(12.5))
                        .padding([8, 12])
                        .style(move |_, _| theme::card_button_style(selected, false, preset))
                        .on_press(Message::SetThemePreset(tp)),
                );
            }

            column![
                group_card(
                    i18n::t(lang, "Launcher Theme", "Tema predefinito"),
                    column![
                        text(i18n::t(
                            lang,
                            "Fallback ambient theme shown when a game has no custom wallpaper (or in Theme Background mode).",
                            "Tema mostrato quando un gioco non ha uno sfondo proprio (o in modalità Sfondo tema).",
                        ))
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                        theme_row,
                    ]
                    .spacing(10)
                    .into(),
                ),
                group_card(
                    i18n::t(lang, "Display & Window", "Schermo e finestra"),
                    column![
                        checkbox(
                            i18n::t(lang, "Start in fullscreen", "Avvia a schermo intero"),
                            app.config.display.start_fullscreen,
                        )
                        .on_toggle(Message::ToggleFullscreen),
                        text(i18n::t(
                            lang,
                            "Native DirectX 12 / wgpu rendering adapts automatically up to 360 Hz.",
                            "Rendering nativo DirectX 12 / wgpu con adattamento automatico fino a 360 Hz.",
                        ))
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                    ]
                    .spacing(12)
                    .into(),
                ),
            ]
            .spacing(14)
            .into()
        }
        SettingsSection::Wallpapers => {
            let wp_cfg = &app.config.wallpaper_search;
            let mut res_row = row![].spacing(8);
            for r in [
                WallpaperMinRes::Any,
                WallpaperMinRes::Hd720,
                WallpaperMinRes::Fhd1080,
                WallpaperMinRes::Qhd1440,
                WallpaperMinRes::Uhd4k,
            ] {
                let selected = wp_cfg.min_resolution == r;
                res_row = res_row.push(
                    button(text(r.short_label(lang)).size(12.5).font(theme::font_bold()))
                        .padding([8, 13])
                        .style(move |_, _| theme::card_button_style(selected, false, preset))
                        .on_press(Message::SetWallpaperMinRes(r)),
                );
            }

            let mut asp_row = row![].spacing(8);
            for a in [
                WallpaperAspect::Ratio16x9,
                WallpaperAspect::Ratio16x10,
                WallpaperAspect::Ratio21x9,
                WallpaperAspect::AnyLandscape,
                WallpaperAspect::Any,
            ] {
                let selected = wp_cfg.aspect_ratio == a;
                asp_row = asp_row.push(
                    button(text(a.label(lang)).size(12.5).font(theme::font_bold()))
                        .padding([8, 13])
                        .style(move |_, _| theme::card_button_style(selected, false, preset))
                        .on_press(Message::SetWallpaperAspect(a)),
                );
            }

            column![
                group_card(
                    i18n::t(lang, "Resolution & Aspect Ratio", "Risoluzione e Proporzioni"),
                    column![
                        text(i18n::t(
                            lang,
                            "Choose which wallpaper resolutions and aspect ratios \"Find new\" accepts (so 1080p or ultrawide displays are not locked out).",
                            "Scegli quali risoluzioni e proporzioni accetta \"Cerca nuovo\" (per non escludere schermi 1080p o ultrawide).",
                        ))
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                        column![
                            text(i18n::t(lang, "Minimum resolution", "Risoluzione minima"))
                                .size(12.5)
                                .font(theme::font_bold())
                                .color(pal.accent_bright),
                            res_row,
                        ]
                        .spacing(6),
                        column![
                            text(i18n::t(lang, "Aspect ratio", "Proporzioni"))
                                .size(12.5)
                                .font(theme::font_bold())
                                .color(pal.accent_bright),
                            asp_row,
                        ]
                        .spacing(6),
                        checkbox(
                            i18n::t(
                                lang,
                                "Fallback to best available lower resolution if no exact match is found",
                                "Usa la migliore risoluzione disponibile se nessuna soddisfa il minimo",
                            ),
                            wp_cfg.allow_lower_res_fallback,
                        )
                        .on_toggle(Message::ToggleWallpaperLowerResFallback),
                    ]
                    .spacing(12)
                    .into(),
                ),
                group_card(
                    i18n::t(lang, "Sources & History", "Fonti e Cronologia"),
                    column![
                        checkbox(
                            i18n::t(
                                lang,
                                "Include Steam store screenshots",
                                "Includi screenshot dello store Steam",
                            ),
                            wp_cfg.include_steam_screenshots,
                        )
                        .on_toggle(Message::ToggleWallpaperSteamShots),
                        checkbox(
                            i18n::t(
                                lang,
                                "Include official hero & gallery artwork",
                                "Includi hero ufficiali e illustrazioni di galleria",
                            ),
                            wp_cfg.include_official_artwork,
                        )
                        .on_toggle(Message::ToggleWallpaperOfficialArt),
                        checkbox(
                            i18n::t(
                                lang,
                                "Skip previously tried images when clicking Find new",
                                "Salta immagini già provate quando premi Cerca nuovo",
                            ),
                            wp_cfg.skip_seen_urls,
                        )
                        .on_toggle(Message::ToggleWallpaperSkipSeen),
                        {
                            let muted_limit = app.config.ui.muted_wp_limit_games.len();
                            let muted_help = app.config.ui.muted_wp_help_games.len();
                            let total_muted = muted_limit + muted_help;
                            let summary = if total_muted == 0 {
                                i18n::t(
                                    lang,
                                    "Wallpaper reminders: active for all games",
                                    "Avvisi sfondi: attivi per tutti i giochi",
                                )
                                .to_string()
                            } else {
                                match lang {
                                    Lang::En => format!(
                                        "Dismissed reminders: {muted_limit} game(s) max-5 limit · {muted_help} game(s) search help"
                                    ),
                                    Lang::It => format!(
                                        "Avvisi disattivati: {muted_limit} giochi limite 5 · {muted_help} giochi aiuto ricerca"
                                    ),
                                }
                            };
                            row![
                                text(summary).size(12.5).color(theme::TEXT_MUTED),
                                Space::with_width(Length::Fill),
                                button(
                                    text(i18n::t(lang, "Reset reminders", "Ripristina avvisi"))
                                        .size(12)
                                        .font(theme::font_bold()),
                                )
                                .padding([6, 12])
                                .style(move |_, _| theme::card_button_style(false, false, preset))
                                .on_press_maybe(
                                    (total_muted > 0).then_some(Message::ResetWallpaperReminders),
                                ),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center)
                        },
                    ]
                    .spacing(10)
                    .into(),
                ),
            ]
            .spacing(14)
            .into()
        }
        SettingsSection::Audio => group_card(
            i18n::t(lang, "UI Sounds & Haptics", "Suoni interfaccia e vibrazione"),
            column![
                checkbox(
                    i18n::t(lang, "Enable navigation sound effects", "Attiva suoni di navigazione"),
                    app.config.audio.sound_enabled,
                )
                .on_toggle(Message::ToggleSound),
                column![
                    row![
                        text(i18n::t(lang, "Volume", "Volume")).size(13).color(theme::TEXT_MUTED),
                        Space::with_width(Length::Fill),
                        text(format!("{}%", (app.config.audio.volume * 100.0).round() as u32))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                    ],
                    slider(0..=100, (app.config.audio.volume * 100.0).round() as u16, |v| {
                        Message::SetVolume(v as f32 / 100.0)
                    })
                    .style(move |_, _| theme::purple_slider_style(preset, false)),
                ]
                .spacing(6),
                checkbox(
                    i18n::t(
                        lang,
                        "Controller rumble feedback (To be implemented)",
                        "Vibrazione controller (Da implementare)",
                    ),
                    app.config.audio.rumble,
                )
                .on_toggle(move |_| {
                    Message::ShowTodoNotice(
                        i18n::t(
                            lang,
                            "Controller rumble haptics are not implemented yet and will be added in a future update.",
                            "La vibrazione aptica del controller è ancora da implementare e sarà aggiunta in un prossimo aggiornamento.",
                        )
                        .to_string(),
                    )
                }),
            ]
            .spacing(12)
            .into(),
        ),
        SettingsSection::Controller => group_card(
            i18n::t(lang, "Universal Controller Navigation", "Navigazione universale controller"),
            column![
                text(if app.controller_connected {
                    format!(
                        "{}: {:?}",
                        i18n::t(lang, "Active controller", "Controller attivo"),
                        app.controller_brand
                    )
                } else {
                    i18n::t(
                        lang,
                        "No controller detected yet (Xbox, PlayStation, Switch Pro, and generic gamepads work automatically).",
                        "Nessun controller rilevato (Xbox, PlayStation, Switch Pro e gamepad generici funzionano in automatico).",
                    )
                    .to_string()
                })
                .size(13.5)
                .color(pal.accent_bright),
                checkbox(
                    i18n::t(
                        lang,
                        "Hold L3 + R3 in-game to close custom/emulator games (Partial: custom & emulator titles only)",
                        "Tieni premuto L3 + R3 in gioco per chiudere giochi personalizzati/emulatori (Parziale: solo giochi personalizzati ed emulatori)",
                    ),
                    app.config.launch.quit_combo_l3_r3,
                )
                .on_toggle(Message::ToggleQuitCombo),
                text(i18n::t(
                    lang,
                    "Note: Steam, Epic, GOG, Ubisoft, EA, and Xbox games are not force-closed by L3 + R3.",
                    "Nota: i giochi Steam, Epic, GOG, Ubisoft, EA e Xbox non vengono chiusi da L3 + R3.",
                ))
                .size(11.5)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(12)
            .into(),
        ),
        SettingsSection::System => group_card(
            i18n::t(lang, "Language, Speed & Sleep Mode", "Lingua, velocità e sospensione"),
            column![
                row![
                    text(i18n::t(lang, "Language", "Lingua"))
                        .size(13.5)
                        .color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    button(text("English").size(13))
                        .padding([7, 16])
                        .style(move |_, _| theme::card_button_style(lang == Lang::En, false, preset))
                        .on_press(Message::SetLanguage(Lang::En)),
                    button(text("Italiano").size(13))
                        .padding([7, 16])
                        .style(move |_, _| theme::card_button_style(lang == Lang::It, false, preset))
                        .on_press(Message::SetLanguage(Lang::It)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                checkbox(
                    i18n::t(
                        lang,
                        "Fast silent Steam launch (-silent -nofriendsui -nochatui)",
                        "Avvio rapido Steam silenzioso (-silent -nofriendsui -nochatui)",
                    ),
                    app.config.launch.steam_silent_launch,
                )
                .on_toggle(Message::ToggleSteamSilent),
                checkbox(
                    i18n::t(
                        lang,
                        "Pre-warm Steam silently in background on Gameshelf startup",
                        "Pre-carica Steam in silenzio all'avvio di Gameshelf",
                    ),
                    app.config.launch.steam_prewarm,
                )
                .on_toggle(Message::ToggleSteamPrewarm),
                checkbox(
                    i18n::t(
                        lang,
                        "True Sleep Mode while playing (0% GPU/CPU & release cached textures)",
                        "Sospensione totale in gioco (0% GPU/CPU e rilascio texture dalla memoria)",
                    ),
                    app.config.launch.true_sleep_mode,
                )
                .on_toggle(Message::ToggleTrueSleep),
                row![
                    button(text(i18n::t(lang, "Open portable data folder", "Apri cartella dati portatile")).size(13))
                        .padding([9, 16])
                        .style(move |_, _| theme::card_button_style(false, false, preset))
                        .on_press(Message::OpenDataFolder),
                    button(text(i18n::t(lang, "Run first-time setup", "Avvia configurazione iniziale")).size(13))
                        .padding([9, 16])
                        .style(move |_, _| theme::card_button_style(false, false, preset))
                        .on_press(Message::OpenOnboarding),
                ]
                .spacing(10),
            ]
            .spacing(12)
            .into(),
        ),
    };

    column![sec_bar, body].spacing(14).into()
}
