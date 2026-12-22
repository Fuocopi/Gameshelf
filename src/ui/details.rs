use crate::i18n;
use crate::icons;
use crate::model::{
    AchFilter, AchSort, CoverFraming, DetailsTab, Game, GameSource, KeyboardTarget, Lang,
    ManageSubView,
};
use crate::scanners;
use crate::state::{GameshelfApp, Message};
use crate::theme::{self, GradientProgressBar};
use crate::ui::{default_art, prompts::{self, PromptBtn}};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::tree::{State, Tag, Tree};
use iced::advanced::{mouse, renderer, Clipboard, Shell, Widget};
use iced::event::{self, Event};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, canvas, column, container, image, mouse_area, row, scrollable, stack, svg, text, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Point, Rectangle, Renderer, Size, Theme};

#[derive(Debug, Default)]
struct CropDragState {
    dragging: bool,
    last_pos: Point,
}

struct CoverInteractiveFrame<'a> {
    child: Element<'a, Message>,
    w: f32,
    h: f32,
    active: bool,
}

impl<'a> Widget<Message, Theme, Renderer> for CoverInteractiveFrame<'a> {
    fn tag(&self) -> Tag {
        Tag::of::<CropDragState>()
    }

    fn state(&self) -> State {
        State::new(CropDragState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.w), Length::Fixed(self.h))
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(self.w, self.h));
        let child_node = self
            .child
            .as_widget()
            .layout(&mut tree.children[0], renderer, &child_limits);
        layout::Node::with_children(limits.resolve(Length::Fixed(self.w), Length::Fixed(self.h), child_node.size()), vec![child_node])
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let state = tree.state.downcast_mut::<CropDragState>();
        if !self.active {
            state.dragging = false;
            if let Some(child_layout) = layout.children().next() {
                return self.child.as_widget_mut().on_event(
                    &mut tree.children[0],
                    event,
                    child_layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            return event::Status::Ignored;
        }
        match &event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(layout.bounds()) {
                    state.dragging = true;
                    state.last_pos = pos;
                    return event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    return event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let dx_px = position.x - state.last_pos.x;
                let dy_px = position.y - state.last_pos.y;
                state.last_pos = *position;
                if dx_px.abs() > 0.2 || dy_px.abs() > 0.2 {
                    let denom_x = (self.w * 0.45).max(40.0);
                    let denom_y = (self.h * 0.45).max(40.0);
                    shell.publish(Message::AdjustCoverCrop {
                        dz: 0.0,
                        dx: dx_px / denom_x,
                        dy: dy_px / denom_y,
                    });
                }
                return event::Status::Captured;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(layout.bounds()) {
                    let dz = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y * 0.12,
                        mouse::ScrollDelta::Pixels { y, .. } => (y / 120.0) * 0.12,
                    };
                    if dz.abs() > 0.001 {
                        shell.publish(Message::AdjustCoverCrop {
                            dz,
                            dx: 0.0,
                            dy: 0.0,
                        });
                    }
                    return event::Status::Captured;
                }
            }
            _ => {}
        }

        if let Some(child_layout) = layout.children().next() {
            return self.child.as_widget_mut().on_event(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<CropDragState>();
        if !self.active {
            return mouse::Interaction::None;
        }
        if state.dragging {
            return mouse::Interaction::Grabbing;
        }
        if cursor.is_over(layout.bounds()) {
            return mouse::Interaction::Grab;
        }
        if let Some(child_layout) = layout.children().next() {
            return self.child.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                cursor,
                viewport,
                renderer,
            );
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }
}

pub fn filtered_sorted_achievements<'a>(
    app: &'a GameshelfApp,
    summary: &'a crate::model::AchievementSummary,
) -> Vec<&'a crate::model::Achievement> {
    let mut rows: Vec<&crate::model::Achievement> = summary
        .items
        .iter()
        .filter(|a| match app.ach_filter {
            AchFilter::All => true,
            AchFilter::Unlocked => a.unlocked,
            AchFilter::Locked => !a.unlocked,
        })
        .collect();

    rows.sort_by(|a, b| match app.ach_sort {
        AchSort::UnlockedRarest => b
            .unlocked
            .cmp(&a.unlocked)
            .then_with(|| {
                let ra = a.rarity_pct.unwrap_or(100.0);
                let rb = b.rarity_pct.unwrap_or(100.0);
                ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.name.cmp(&b.name)),
        AchSort::Rarest => {
            let ra = a.rarity_pct.unwrap_or(100.0);
            let rb = b.rarity_pct.unwrap_or(100.0);
            ra.partial_cmp(&rb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.cmp(&b.name))
        }
        AchSort::MostCommon => {
            let ra = a.rarity_pct.unwrap_or(0.0);
            let rb = b.rarity_pct.unwrap_or(0.0);
            rb.partial_cmp(&ra)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.cmp(&b.name))
        }
        AchSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });
    rows
}

pub fn view(app: &GameshelfApp, tab: DetailsTab) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let brand = app.controller_brand;

    let Some(game) = app.details_game() else {
        return Space::with_width(0).into();
    };

    let modal_w = (app.window_size.width * 0.90).min(1440.0).max(320.0);
    let modal_h = (app.window_size.height * 0.88).min(1060.0).max(320.0);
    let hero_h = (modal_h * 0.26).clamp(190.0, 275.0);

    let is_fav = app.config.ui.favorites.contains(&game.id);
    let status_text = format!(
        "{} · {}",
        i18n::source_label(lang, game.source),
        crate::providers::status_text(&game,lang)
    );

    // Top-rounded (22px) hero banner with baked anti-aliased top corners so all 4 modal corners are rounded
    let hero_bg: Element<'_, Message> = if let Some((hid, handle)) = &app.hero_banner {
        if hid == &game.id {
            image(handle.clone())
                .width(modal_w)
                .height(hero_h)
                .content_fit(ContentFit::Fill)
                .into()
        } else {
            let g_pal = default_art::resolve_palette(app, game);
            default_art::wallpaper_view(game, g_pal, lang, true)
        }
    } else {
        let g_pal = default_art::resolve_palette(app, game);
        default_art::wallpaper_view(game, g_pal, lang, true)
    };

    // Standalone theme-colored favorite star (filled with theme accent, zero yellow/glow)
    let star_hex = theme::color_to_hex(pal.accent_bright);
    let star_outline_hex = theme::color_to_hex(theme::TEXT_MUTED);
    let star_btn = button(
        container(
            svg(if is_fav {
                icons::star_filled(&star_hex)
            } else {
                icons::star_outline(&star_outline_hex)
            })
            .width(26)
            .height(26),
        )
        .padding(4),
    )
    .padding(0)
    .style(move |_, status| {
        let hovered = matches!(status, iced::widget::button::Status::Hovered);
        let focused = app.details_focus_idx == 99;
        button::Style {
            background: if focused || hovered {
                Some(Background::Color(Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.24)))
            } else {
                None
            },
            text_color: theme::TEXT_PRIMARY,
            border: Border {
                radius: 10.0.into(),
                width: if focused { 1.5 } else { 0.0 },
                color: pal.accent_bright,
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press(Message::ToggleFavorite(game.id.clone()));

    let tabs_row = row![
        tab_pill(
            i18n::t(lang, "Info", "Informazioni"),
            tab == DetailsTab::Info,
            app.details_focus_idx == 0,
            preset,
            Message::SwitchDetailsTab(DetailsTab::Info),
        ),
        tab_pill(
            i18n::t(lang, "Achievements", "Obiettivi"),
            tab == DetailsTab::Achievements,
            app.details_focus_idx == 1,
            preset,
            Message::SwitchDetailsTab(DetailsTab::Achievements),
        ),
        tab_pill(
            i18n::t(lang, "Manage game", "Gestisci gioco"),
            tab == DetailsTab::Manage,
            app.details_focus_idx == 2,
            preset,
            Message::SwitchDetailsTab(DetailsTab::Manage),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let hero_overlay = container(
        column![
            Space::with_height(Length::Fill),
            text(status_text)
                .size(14)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            row![
                text(&game.title)
                    .size(38)
                    .line_height(1.15)
                    .font(theme::font_bold())
                    .color(theme::TEXT_PRIMARY),
                container(star_btn).padding(iced::Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Start),
            Space::with_height(12),
            tabs_row,
        ]
        .spacing(6)
        .width(Length::Fill)
        .height(hero_h),
    )
    .padding([22, 34]);

    let hero = stack![hero_bg, hero_overlay].width(Length::Fill).height(hero_h);

    // Crisp horizontal divider line separating top hero from 100% solid opaque lower section
    let divider = container(Space::with_height(1))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.13))),
            ..Default::default()
        });

    let body: Element<'_, Message> = match tab {
        DetailsTab::Info => view_info(app, game),
        DetailsTab::Achievements => view_achievements(app, game),
        DetailsTab::Manage => view_manage_m2(app, game, modal_w, modal_h),
    };

    let solid_body = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([22, 34]);

    let framing = app
        .config
        .ui
        .cover_frames
        .get(&game.id)
        .copied()
        .unwrap_or_default();

    let footer_items: Vec<Element<'_, Message>> = if tab == DetailsTab::Achievements {
        vec![
            prompts::tab_pair(
                brand,
                i18n::t(lang, "Switch tab", "Cambia scheda"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                brand,
                PromptBtn::X,
                i18n::t(lang, "Sort", "Ordina"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                brand,
                PromptBtn::Y,
                i18n::t(lang, "Favorite", "Preferito"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                brand,
                PromptBtn::Back,
                i18n::t(lang, "Back", "Indietro"),
                pal.accent_bright,
                13.0,
            ),
        ]
    } else if tab == DetailsTab::Manage {
        if app.manage_card_open {
            let wp_thumb_focused =
                app.manage_card_idx == 1 && app.manage_focus_idx < app.wallpapers.len();
            if wp_thumb_focused {
                vec![
                    prompts::pair(
                        brand,
                        PromptBtn::X,
                        i18n::t(lang, "Delete wallpaper", "Elimina sfondo"),
                        pal.accent_bright,
                        13.0,
                    ),
                    prompts::pair(
                        brand,
                        PromptBtn::Back,
                        i18n::t(lang, "Back", "Indietro"),
                        pal.accent_bright,
                        13.0,
                    ),
                ]
            } else {
                vec![prompts::pair(
                    brand,
                    PromptBtn::Back,
                    i18n::t(lang, "Back", "Indietro"),
                    pal.accent_bright,
                    13.0,
                )]
            }
        } else {
            let mut items = vec![prompts::tab_pair(
                brand,
                i18n::t(lang, "Switch tab", "Cambia scheda"),
                pal.accent_bright,
                13.0,
            )];
            match app.manage_card_idx {
                0 => items.push(prompts::pair(
                    brand,
                    PromptBtn::X,
                    format!(
                        "{} ({})",
                        i18n::t(lang, "Crop", "Taglio"),
                        i18n::framing_label(lang, framing)
                    ),
                    pal.accent_bright,
                    13.0,
                )),
                1 => items.push(prompts::pair(
                    brand,
                    PromptBtn::X,
                    i18n::t(lang, "Find new", "Cerca nuovo"),
                    pal.accent_bright,
                    13.0,
                )),
                3 => items.push(prompts::pair(
                    brand,
                    PromptBtn::X,
                    i18n::t(lang, "Hide game", "Nascondi gioco"),
                    pal.accent_bright,
                    13.0,
                )),
                _ => {}
            }
            items.push(prompts::pair(
                brand,
                PromptBtn::Y,
                i18n::t(lang, "Favorite", "Preferito"),
                pal.accent_bright,
                13.0,
            ));
            items.push(prompts::pair(
                brand,
                PromptBtn::Back,
                i18n::t(lang, "Back", "Indietro"),
                pal.accent_bright,
                13.0,
            ));
            items
        }
    } else if tab == DetailsTab::Info {
        let mut items = vec![prompts::tab_pair(
            brand,
            i18n::t(lang, "Switch tab", "Cambia scheda"),
            pal.accent_bright,
            13.0,
        )];
        if !game.info.catalog_dlc.is_empty() {
            items.push(prompts::pair(
                brand,
                PromptBtn::Confirm,
                if app.details_dlc_expanded {
                    i18n::t(lang, "Hide DLC", "Nascondi DLC")
                } else {
                    i18n::t(lang, "View DLC", "Mostra DLC")
                },
                pal.accent_bright,
                13.0,
            ));
            if game.source == GameSource::Steam && game.appid.is_some() {
                items.push(prompts::pair(
                    brand,
                    PromptBtn::X,
                    i18n::t(lang, "Manage DLC in Steam", "Gestisci DLC su Steam"),
                    pal.accent_bright,
                    13.0,
                ));
            }
        }
        items.push(prompts::pair(
            brand,
            PromptBtn::Y,
            i18n::t(lang, "Favorite", "Preferito"),
            pal.accent_bright,
            13.0,
        ));
        items.push(prompts::pair(
            brand,
            PromptBtn::Back,
            i18n::t(lang, "Back", "Indietro"),
            pal.accent_bright,
            13.0,
        ));
        items
    } else {
        vec![
            prompts::tab_pair(
                brand,
                i18n::t(lang, "Switch tab", "Cambia scheda"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                brand,
                PromptBtn::Y,
                i18n::t(lang, "Favorite", "Preferito"),
                pal.accent_bright,
                13.0,
            ),
            prompts::pair(
                brand,
                PromptBtn::Back,
                i18n::t(lang, "Back", "Indietro"),
                pal.accent_bright,
                13.0,
            ),
        ]
    };

    let footer_hint = container(prompts::footer_bar(footer_items, 1.0))
        .width(Length::Fill)
        .padding([12, 34])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.102, 0.086, 0.125))),
            border: Border {
                radius: iced::border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_right: 22.0,
                    bottom_left: 22.0,
                },
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            ..Default::default()
        });

    let modal_content: Element<'_, Message> = if tab == DetailsTab::Manage && app.manage_hide_confirm {
        let cancel_focused = app.manage_hide_confirm_idx == 0;
        let confirm_focused = app.manage_hide_confirm_idx == 1;

        let cancel_btn = button(
            container(
                text(i18n::t(lang, "CANCEL", "ANNULLA"))
                    .size(12.0)
                    .line_height(1.0)
                    .font(theme::font_bold())
                    .color(if cancel_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgb(0.84, 0.80, 0.90)
                    }),
            )
            .height(Length::Fixed(36.0))
            .center_y(36.0),
        )
        .height(Length::Fixed(36.0))
        .padding([0, 18])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if cancel_focused || hov {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 999.0.into(),
                    width: if cancel_focused { 2.0 } else { 1.0 },
                    color: if cancel_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::CancelHideGame);

        let hide_confirm_btn = button(
            container(
                text(i18n::t(lang, "HIDE", "NASCONDI"))
                    .size(12.0)
                    .line_height(1.0)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.992, 0.902, 0.541)),
            )
            .height(Length::Fixed(36.0))
            .center_y(36.0),
        )
        .height(Length::Fixed(36.0))
        .padding([0, 18])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if confirm_focused || hov {
                    Color::from_rgba(0.961, 0.620, 0.043, 0.34)
                } else {
                    Color::from_rgba(0.961, 0.620, 0.043, 0.20)
                })),
                text_color: Color::from_rgb(0.992, 0.902, 0.541),
                border: Border {
                    radius: 999.0.into(),
                    width: if confirm_focused { 2.0 } else { 1.2 },
                    color: if confirm_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgba(0.984, 0.749, 0.141, 0.58)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::ConfirmHideGame);

        // NOTE: Keep restore instructions in sync if Settings -> Restore hidden games changes later
        let warning_lead = i18n::t(
            lang,
            "This game will be hidden from all shelves, categories, and Search. Your local files and saves stay safe.",
            "Questo gioco non comparirà più negli scaffali, nelle categorie e nella Ricerca. I file locali e i salvataggi restano intatti.",
        );
        let restore_path = prompts::settings_path(
            Some(i18n::t(lang, "Restore anytime:", "Per ripristinarlo:")),
            &[
                i18n::t(lang, "Settings", "Impostazioni"),
                i18n::t(lang, "Game Stores", "Store e Libreria"),
                i18n::t(lang, "Restore Hidden Games", "Ripristina giochi nascosti"),
            ],
            pal.accent_bright,
        );

        let amber_medallion = container(
            svg(icons::eye_off_icon("#fcd34d")).width(17).height(17),
        )
        .width(34)
        .height(34)
        .center_x(34)
        .center_y(34)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.961, 0.620, 0.043, 0.16))),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::from_rgba(0.984, 0.749, 0.141, 0.42),
            },
            ..Default::default()
        });

        let alert_card = mouse_area(
            container(
                column![
                    row![
                        amber_medallion,
                        container(
                            text(format!(
                                "{} \"{}\"?",
                                i18n::t(lang, "Hide", "Nascondere"),
                                game.title
                            ))
                            .size(20)
                            .line_height(1.25)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                        )
                        .padding(iced::Padding {
                            top: 4.0,
                            right: 0.0,
                            bottom: 0.0,
                            left: 0.0,
                        }),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Start),
                    text(warning_lead)
                        .size(13.5)
                        .line_height(1.45)
                        .color(Color::from_rgb(0.86, 0.82, 0.91)),
                    restore_path,
                    row![
                        Space::with_width(Length::Fill),
                        cancel_btn,
                        hide_confirm_btn,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                ]
                .spacing(14)
                .width(Length::Fill),
            )
            .width(468)
            .padding([22, 24])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.118, 0.094, 0.161))),
                border: Border {
                    radius: 20.0.into(),
                    width: 1.4,
                    color: Color::from_rgba(0.984, 0.749, 0.141, 0.48),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.72),
                    offset: iced::Vector::new(0.0, 14.0),
                    blur_radius: 36.0,
                },
                ..Default::default()
            }),
        )
        .on_press(Message::Noop);

        let alert_scrim = mouse_area(
            container(alert_card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.04, 0.03, 0.07, 0.72))),
                    ..Default::default()
                }),
        )
        .on_press(Message::CancelHideGame);

        stack![
            column![hero, divider, solid_body, footer_hint]
                .width(Length::Fill)
                .height(Length::Fill),
            alert_scrim,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        column![hero, divider, solid_body, footer_hint]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    let modal = container(modal_content)
        .width(modal_w)
        .height(modal_h)
        .clip(true)
        .style(move |_| theme::details_opaque_shell_style(preset));

    crate::ui::modal_backdrop(
        modal.into(),
        Color::from_rgba(0.04, 0.03, 0.06, 0.80),
        Message::CloseModal,
    )
}

fn tab_pill<'a>(
    label: &'a str,
    selected: bool,
    focused: bool,
    preset: crate::model::AccentPreset,
    msg: Message,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    button(
        container(
            text(label)
                .size(15.0)
                .line_height(1.0)
                .font(theme::font_bold())
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .height(Length::Fixed(36.0))
        .center_y(36.0),
    )
    .height(Length::Fixed(36.0))
    .padding([0, 20])
        .style(move |_, _| button::Style {
            background: Some(Background::Color(if selected {
                pal.pill_fill
            } else if focused {
                theme::CARD_HOVER
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.09)
            })),
            text_color: theme::TEXT_PRIMARY,
            border: Border {
                radius: 999.0.into(),
                width: if focused || selected { 1.5 } else { 1.0 },
                color: if focused || selected {
                    pal.accent_bright
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                },
            },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

fn view_info<'a>(app: &'a GameshelfApp, game: &'a Game) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let synopsis = game
        .info
        .overview
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if app.loading_description(game) {
                return i18n::t(lang, "Loading description...", "Caricamento descrizione...");
            }
            i18n::t(
                lang,
                "No official publisher description is available in the selected language yet.",
                "Nessuna descrizione ufficiale disponibile nella lingua selezionata.",
            )
        });

    // D3 — Collapsible DLC Drawer inside Info
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum DlcState {
        Installed,
        Owned,
        Previous,
        Catalog,
    }
    let mut dlc_items: Vec<(DlcState, &str, &str)> = game
        .info
        .catalog_dlc
        .iter()
        .map(|(id, title)| {
            let local = game.installed && game.info.installed_dlc.contains(id);
            let owned = game.info.owned_dlc.contains(id);
            let state = if local {
                DlcState::Installed
            } else if owned {
                DlcState::Owned
            } else if game.info.past_dlc.contains(id) {
                DlcState::Previous
            } else {
                DlcState::Catalog
            };
            let display = if title.is_empty() { id.as_str() } else { title.as_str() };
            (state, id.as_str(), display)
        })
        .collect();
    dlc_items.sort_by_key(|(state, _, display)| (*state, display.to_ascii_lowercase()));

    let total_dlc = dlc_items.len();
    let installed_dlc_count = dlc_items.iter().filter(|(s, _, _)| *s == DlcState::Installed).count();
    let owned_dlc_count = dlc_items.iter().filter(|(s, _, _)| *s == DlcState::Owned).count();
    let mint = Color::from_rgb(0.494, 0.886, 0.659);
    let amber = Color::from_rgb(0.984, 0.827, 0.424);

    let dlc_pill = |label_txt: String, fg: Color, bg_alpha: f32, bd_alpha: f32| -> Element<'a, Message> {
        container(
            text(label_txt)
                .size(10.5)
                .line_height(1.0)
                .font(theme::font_bold())
                .wrapping(iced::widget::text::Wrapping::None)
                .color(fg),
        )
        .padding([4, 9])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(fg.r, fg.g, fg.b, bg_alpha))),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::from_rgba(fg.r, fg.g, fg.b, bd_alpha),
            },
            ..Default::default()
        })
        .into()
    };

    let dlc_header_text = if total_dlc == 0 {
        if game.info.dlc_checked.is_some() {
            i18n::t(lang, "DLC · NONE LISTED", "DLC · NESSUNO ELENCATO").to_string()
        } else {
            i18n::t(lang, "DLC · NO VERIFIED DATA", "DLC · DATI NON DISPONIBILI").to_string()
        }
    } else {
        match lang {
            Lang::En => format!("DLC & EXPANSIONS · {total_dlc} AVAILABLE"),
            Lang::It => format!("DLC E ESPANSIONI · {total_dlc} DISPONIBILI"),
        }
    };

    let mut header_left = row![
        svg(icons::dlc_box_icon("#c89bff")).width(17).height(17),
        text(dlc_header_text)
            .size(12.5)
            .line_height(1.0)
            .font(theme::font_bold())
            .wrapping(iced::widget::text::Wrapping::None)
            .color(Color::WHITE),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if installed_dlc_count > 0 {
        header_left = header_left.push(dlc_pill(
            match lang {
                Lang::En => format!("{installed_dlc_count} INSTALLED"),
                Lang::It => format!("{installed_dlc_count} INSTALLATI"),
            },
            mint,
            0.13,
            0.34,
        ));
    }
    if owned_dlc_count > 0 {
        header_left = header_left.push(dlc_pill(
            match lang {
                Lang::En => format!("{owned_dlc_count} OWNED"),
                Lang::It => format!("{owned_dlc_count} POSSEDUTI"),
            },
            pal.accent_bright,
            0.13,
            0.36,
        ));
    }

    let expanded = app.details_dlc_expanded && total_dlc > 0;
    let dlc_bar_content = if total_dlc > 0 {
        let toggle_label = if expanded {
            i18n::t(lang, "HIDE LIST", "NASCONDI")
        } else {
            i18n::t(lang, "VIEW LIST", "MOSTRA LISTA")
        };
        let toggle_btn = button(prompts::aligned_btn_content(
            Some((app.controller_brand, PromptBtn::Confirm, mint)),
            toggle_label,
            11.0,
            Color::WHITE,
            30.0,
        ))
        .height(Length::Fixed(30.0))
        .padding([0, 12])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    1.0,
                    1.0,
                    1.0,
                    if hov { 0.14 } else { 0.08 },
                ))),
                text_color: Color::WHITE,
                border: Border {
                    radius: 8.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, if hov { 0.36 } else { 0.18 }),
                },
                ..Default::default()
            }
        })
        .on_press(Message::ToggleDetailsDlc);

        button(
            container(
                row![header_left, Space::with_width(Length::Fill), toggle_btn]
                    .spacing(12)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(52.0))
            .center_y(52.0)
            .padding([0, 16]),
        )
        .width(Length::Fill)
        .padding(0)
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    pal.accent.r,
                    pal.accent.g,
                    pal.accent.b,
                    if hov { 0.16 } else { 0.10 },
                ))),
                text_color: Color::WHITE,
                border: Border::default(),
                ..Default::default()
            }
        })
        .on_press(Message::ToggleDetailsDlc)
        .into()
    } else {
        Element::from(
            container(header_left)
                .width(Length::Fill)
                .height(Length::Fixed(48.0))
                .center_y(48.0)
                .padding([0, 16])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        pal.accent.r,
                        pal.accent.g,
                        pal.accent.b,
                        0.06,
                    ))),
                    ..Default::default()
                }),
        )
    };

    let mut dlc_drawer_col = column![dlc_bar_content].width(Length::Fill);

    if expanded {
        let mut rows_col = column![].width(Length::Fill);
        for (idx, (state, _id, title)) in dlc_items.into_iter().enumerate() {
            if idx > 0 {
                rows_col = rows_col.push(
                    container(Space::with_height(1))
                        .width(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                1.0, 1.0, 1.0, 0.06,
                            ))),
                            ..Default::default()
                        }),
                );
            }
            let (check_border, check_bg, check_el): (Color, Color, Element<'a, Message>) =
                match state {
                    DlcState::Installed => (
                        mint,
                        Color::from_rgba(mint.r, mint.g, mint.b, 0.16),
                        svg(icons::check_small_icon("#7ee2a8")).width(12).height(12).into(),
                    ),
                    DlcState::Owned => (
                        pal.accent_bright,
                        Color::from_rgba(
                            pal.accent_bright.r,
                            pal.accent_bright.g,
                            pal.accent_bright.b,
                            0.10,
                        ),
                        Space::new(0, 0).into(),
                    ),
                    _ => (
                        Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                        Color::TRANSPARENT,
                        Space::new(0, 0).into(),
                    ),
                };
            let check_box = container(check_el)
                .width(20)
                .height(20)
                .center_x(20)
                .center_y(20)
                .style(move |_| container::Style {
                    background: Some(Background::Color(check_bg)),
                    border: Border {
                        radius: 6.0.into(),
                        width: 1.4,
                        color: check_border,
                    },
                    ..Default::default()
                });
            let (pill_label, pill_color) = match state {
                DlcState::Installed => (i18n::t(lang, "INSTALLED", "INSTALLATO"), mint),
                DlcState::Owned => (
                    i18n::t(lang, "OWNED · NOT INSTALLED", "POSSEDUTO · NON INSTALLATO"),
                    pal.accent_bright,
                ),
                DlcState::Previous => (
                    i18n::t(lang, "PREVIOUSLY INSTALLED", "INSTALLATO IN PRECEDENZA"),
                    amber,
                ),
                DlcState::Catalog => (
                    i18n::t(lang, "CATALOG ONLY", "SOLO CATALOGO"),
                    theme::TEXT_MUTED,
                ),
            };
            let row_item = container(
                row![
                    check_box,
                    text(title.to_string())
                        .size(13.5)
                        .line_height(1.1)
                        .font(theme::font_semibold())
                        .color(Color::WHITE)
                        .width(Length::Fill),
                    dlc_pill(pill_label.to_string(), pill_color, 0.12, 0.30),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 16]);
            rows_col = rows_col.push(row_item);
        }

        dlc_drawer_col = dlc_drawer_col
            .push(
                container(Space::with_height(1))
                    .width(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            1.0, 1.0, 1.0, 0.08,
                        ))),
                        ..Default::default()
                    }),
            )
            .push(rows_col);

        if game.source == GameSource::Steam {
            if let Some(appid) = game.appid.clone() {
                let steam_btn = button(prompts::aligned_btn_content(
                    Some((
                        app.controller_brand,
                        PromptBtn::X,
                        Color::from_rgb(0.541, 0.722, 0.984),
                    )),
                    i18n::t(lang, "OPEN STEAM DLC MANAGER", "GESTISCI DLC SU STEAM"),
                    11.0,
                    Color::WHITE,
                    32.0,
                ))
                .height(Length::Fixed(32.0))
                .padding([0, 13])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            pal.accent.r,
                            pal.accent.g,
                            pal.accent.b,
                            if hov { 0.38 } else { 0.24 },
                        ))),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 8.0.into(),
                            width: 1.0,
                            color: if hov { Color::WHITE } else { pal.accent_bright },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::OpenSteamDlcManager(appid));

                let footer_strip = container(
                    row![
                        text(i18n::t(
                            lang,
                            "Toggle individual DLCs in Steam Properties › DLC",
                            "Gestisci i singoli DLC da Steam › Proprietà › DLC",
                        ))
                        .size(11.5)
                        .color(theme::TEXT_MUTED)
                        .width(Length::Fill),
                        steam_btn,
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 16])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.055, 0.043, 0.082, 0.65,
                    ))),
                    border: Border {
                        width: 0.0,
                        ..Default::default()
                    },
                    ..Default::default()
                });

                dlc_drawer_col = dlc_drawer_col
                    .push(
                        container(Space::with_height(1))
                            .width(Length::Fill)
                            .style(|_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    1.0, 1.0, 1.0, 0.07,
                                ))),
                                ..Default::default()
                            }),
                    )
                    .push(footer_strip);
            }
        }
    }

    let dlc_drawer = container(dlc_drawer_col)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.114, 0.090, 0.157))),
            border: Border {
                radius: 14.0.into(),
                width: 1.2,
                color: Color::from_rgba(
                    pal.accent_bright.r,
                    pal.accent_bright.g,
                    pal.accent_bright.b,
                    0.28,
                ),
            },
            ..Default::default()
        });

    let total_mins = scanners::effective_playtime_minutes(game, &app.history);
    let last_ts = scanners::effective_last_played(game, &app.history);
    let sessions = app.history.get(&game.id).map(|h| h.count).unwrap_or(0);

    let release_str = game
        .info
        .release
        .as_deref()
        .map(|r| i18n::format_date(lang, r))
        .unwrap_or_else(|| "—".to_string());
    let dev_str = game.info.dev.as_deref().unwrap_or("—").to_string();
    let pub_str = game.info.pub_name.as_deref().unwrap_or("—").to_string();
    let genre_str = game
        .info
        .genres
        .as_deref()
        .map(|g| i18n::translate_genres(lang, g))
        .unwrap_or_else(|| "—".to_string());

    let copy_label = if game.installed {
        if game.size_bytes > 0 {
            i18n::format_size(game.size_bytes)
        } else if let Some(exe) = &game.exe_path {
            std::path::Path::new(exe)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(exe.as_str())
                .to_string()
        } else {
            i18n::t(lang, "Installed locally", "Installato in locale").to_string()
        }
    } else {
        i18n::t(lang, "Not downloaded", "Non scaricato").to_string()
    };

    // D5 Architectural Hairline Grid: zero heavy boxes, hidden scrollbar (controller-first)
    let overview_col = crate::ui::studio::hidden_vscroll(
        column![
            text(i18n::t(lang, "SYNOPSIS", "TRAMA"))
                .size(12)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            text(synopsis)
                .size(16.5)
                .line_height(1.45)
                .color(theme::TEXT_PRIMARY),
            Space::with_height(6),
            dlc_drawer,
        ]
        .padding([0, 6])
        .spacing(12),
    )
    .id(scrollable::Id::new("details-overview"))
    .height(Length::Fill)
    .width(Length::FillPortion(7));

    let v_hairline = container(Space::with_width(1).height(Length::Fill)).style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.11))),
        ..Default::default()
    });

    let activity_col = column![
        text(i18n::t(lang, "YOUR ACTIVITY", "LA TUA ATTIVITÀ"))
            .size(12)
            .font(theme::font_bold())
            .color(pal.accent_bright),
        d5_stat_line(
            i18n::t(lang, "Play time", "Tempo di gioco"),
            i18n::format_playtime(lang, total_mins),
            24.0,
            theme::TEXT_PRIMARY,
        ),
        d5_stat_line(
            i18n::t(lang, "Last played", "Ultima partita"),
            i18n::format_timestamp(lang, last_ts),
            16.5,
            theme::TEXT_PRIMARY,
        ),
        d5_stat_line(
            i18n::t(lang, "Sessions", "Sessioni"),
            sessions.to_string(),
            16.5,
            theme::MINT_PROGRESS,
        ),
    ]
    .spacing(14)
    .width(Length::FillPortion(4));

    let top_row = row![overview_col, v_hairline, activity_col]
        .spacing(26)
        .height(Length::Fill);

    let h_hairline = container(Space::with_height(1))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.11))),
            ..Default::default()
        });

    let bottom_facts = row![
        d5_fact_col(i18n::t(lang, "Release", "Uscita"), release_str, theme::TEXT_PRIMARY),
        d5_fact_col(i18n::t(lang, "Developer", "Sviluppatore"), dev_str, theme::TEXT_PRIMARY),
        d5_fact_col(i18n::t(lang, "Publisher", "Editore"), pub_str, theme::TEXT_PRIMARY),
        d5_fact_col(i18n::t(lang, "Genres", "Generi"), genre_str, pal.accent_bright),
        d5_fact_col(i18n::t(lang, "Local copy", "Copia locale"), copy_label, theme::TEXT_PRIMARY),
    ]
    .spacing(20)
    .width(Length::Fill);

    column![top_row, h_hairline, bottom_facts]
        .spacing(22)
        .height(Length::Fill)
        .into()
}

fn d5_stat_line<'a>(label: &'a str, val: String, val_size: f32, val_color: Color) -> Element<'a, Message> {
    row![
        text(label)
            .size(13.5)
            .font(theme::font_semibold())
            .color(theme::TEXT_MUTED)
            .width(Length::Fill),
        text(val)
            .size(val_size)
            .font(theme::font_bold())
            .color(val_color),
    ]
    .align_y(Alignment::End)
    .into()
}

fn d5_fact_col<'a>(label: &'a str, val: String, val_color: Color) -> Element<'a, Message> {
    column![
        text(label)
            .size(12.5)
            .font(theme::font_semibold())
            .color(theme::TEXT_MUTED),
        text(val)
            .size(15)
            .font(theme::font_bold())
            .color(val_color),
    ]
    .spacing(5)
    .width(Length::FillPortion(1))
    .into()
}

fn view_achievements<'a>(app: &'a GameshelfApp, game: &'a Game) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let Some(summary) = app.active_achievements.as_ref()
        .filter(|s| app.achievements_match(&game.id) && s.total > 0) else {
        let msg = app.achievement_status(game);
        return container(text(msg).size(15).color(theme::TEXT_MUTED))
            .padding(20)
            .into();
    };

    let ratio = if summary.total > 0 {
        summary.unlocked as f32 / summary.total as f32
    } else {
        0.0
    };
    let pct = (ratio * 100.0).round() as u32;
    let summary_bar = container(
        column![
            row![
                text(i18n::t(lang, "Progress", "Progresso"))
                    .size(16.5)
                    .font(theme::font_bold())
                    .color(theme::TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                text(format!(
                    "{} / {} {}  ·  {pct}%",
                    summary.unlocked,
                    summary.total,
                    i18n::t(lang, "unlocked", "sbloccati")
                ))
                .size(15.5)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            ]
            .align_y(Alignment::Center),
            canvas(GradientProgressBar { ratio, height: 10.0 })
                .width(Length::Fill)
                .height(14),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([13, 18])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.145, 0.122, 0.180, 0.96))),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.24),
        },
        ..Default::default()
    });

    let locked_count = summary.total.saturating_sub(summary.unlocked);
    let filter_w = ((app.window_size.width * 0.90).min(1440.0) * 0.36).clamp(320.0, 480.0);
    let filter_btns = row![
        ach_filter_btn(
            format!("{}  {}", i18n::ach_filter_label(lang, AchFilter::All), summary.total),
            app.ach_filter == AchFilter::All,
            Message::SetAchFilter(AchFilter::All),
        ),
        ach_filter_btn(
            format!("{}  {}", i18n::ach_filter_label(lang, AchFilter::Unlocked), summary.unlocked),
            app.ach_filter == AchFilter::Unlocked,
            Message::SetAchFilter(AchFilter::Unlocked),
        ),
        ach_filter_btn(
            format!("{}  {}", i18n::ach_filter_label(lang, AchFilter::Locked), locked_count),
            app.ach_filter == AchFilter::Locked,
            Message::SetAchFilter(AchFilter::Locked),
        ),
    ]
    .width(filter_w)
    .height(38)
    .align_y(Alignment::Center);

    let filter_bar = container(
        stack![
            canvas(AchFilterCapsule {
                pos: app.ach_filter_pos,
            })
            .width(filter_w)
            .height(38),
            container(filter_btns)
                .width(filter_w)
                .height(38)
                .center_y(38),
        ]
        .width(filter_w)
        .height(38),
    )
    .padding(4)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.098, 0.086, 0.114))),
        border: Border {
            radius: 15.0.into(),
            width: 1.0,
            color: Color::from_rgb(0.329, 0.282, 0.357),
        },
        ..Default::default()
    });

    // Right-side Sort control: pronounced bold "Sort", softer smaller chosen option, SVG chevron
    let sort_active_box = app.ach_sort_focused || app.ach_sort_menu_open;
    let opt_color = if sort_active_box {
        Color::from_rgba(1.0, 1.0, 1.0, 0.82)
    } else {
        theme::TEXT_MUTED
    };
    let sort_btn_label: Element<'_, Message> = match app.ach_sort {
        AchSort::UnlockedRarest => row![
            text(i18n::t(lang, "Sort", "Ordina"))
                .size(14.5)
                .line_height(1.1)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text(i18n::t(lang, "Unlocked", "Sbloccati"))
                .size(13)
                .line_height(1.1)
                .font(theme::font_regular())
                .color(opt_color),
            text(i18n::t(lang, "(rarest first)", "(più rari)"))
                .size(13)
                .line_height(1.1)
                .font(theme::font_italic())
                .color(opt_color),
            container(
                svg(if app.ach_sort_menu_open {
                    icons::chevron_up()
                } else {
                    icons::chevron_down()
                })
                .width(14)
                .height(14),
            )
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 1.5, left: 2.0 }),
        ]
        .spacing(6)
        .align_y(Alignment::End)
        .into(),
        other => row![
            text(i18n::t(lang, "Sort", "Ordina"))
                .size(14.5)
                .line_height(1.1)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text(i18n::ach_sort_label(lang, other))
                .size(13)
                .line_height(1.1)
                .font(theme::font_regular())
                .color(opt_color),
            container(
                svg(if app.ach_sort_menu_open {
                    icons::chevron_up()
                } else {
                    icons::chevron_down()
                })
                .width(14)
                .height(14),
            )
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 1.5, left: 2.0 }),
        ]
        .spacing(7)
        .align_y(Alignment::End)
        .into(),
    };

    let sort_btn = container(
        button(sort_btn_label)
            .height(38)
            .padding([8, 18])
            .style(move |_, _| button::Style {
                background: Some(Background::Color(if sort_active_box {
                    Color::from_rgb(0.337, 0.255, 0.369)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if sort_active_box {
                    Color::WHITE
                } else {
                    theme::TEXT_MUTED
                },
                border: Border {
                    radius: 10.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                ..Default::default()
            })
            .on_press(Message::ToggleAchSortMenu),
    )
    .padding(4)
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.098, 0.086, 0.114))),
        border: Border {
            radius: 15.0.into(),
            width: if sort_active_box { 1.5 } else { 1.0 },
            color: if sort_active_box {
                pal.accent_bright
            } else {
                Color::from_rgb(0.329, 0.282, 0.357)
            },
        },
        ..Default::default()
    });

    let toolbar = row![filter_bar, Space::with_width(Length::Fill), sort_btn]
        .spacing(12)
        .align_y(Alignment::Center);

    // Clean, compact intuitive vertical dropdown (no extra nested borders)
    let sort_drawer: Element<'_, Message> = if app.ach_sort_menu_open {
        let mut s_col = column![].spacing(4);
        for (opt_idx, opt) in [
            AchSort::UnlockedRarest,
            AchSort::Rarest,
            AchSort::MostCommon,
            AchSort::Name,
        ]
        .into_iter()
        .enumerate()
        {
            let selected = app.ach_sort == opt;
            let dd_focused = app.ach_sort_dropdown_idx == opt_idx;
            let dot_color = if selected {
                theme::MINT_PROGRESS
            } else {
                Color::TRANSPARENT
            };
            let dot = container(Space::with_width(7).height(7)).style(move |_| container::Style {
                background: Some(Background::Color(dot_color)),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            let label_el: Element<'_, Message> = match opt {
                AchSort::UnlockedRarest => row![
                    text(i18n::t(lang, "Unlocked", "Sbloccati"))
                        .size(14)
                        .font(if selected || dd_focused {
                            theme::font_bold()
                        } else {
                            theme::font_regular()
                        }),
                    text(i18n::t(lang, "(rarest first)", "(più rari)"))
                        .size(13.5)
                        .font(theme::font_italic()),
                ]
                .spacing(5)
                .align_y(Alignment::Center)
                .into(),
                _ => text(i18n::ach_sort_label(lang, opt))
                    .size(14)
                    .font(if selected || dd_focused {
                        theme::font_bold()
                    } else {
                        theme::font_regular()
                    })
                    .into(),
            };

            s_col = s_col.push(
                button(
                    row![dot, label_el]
                        .spacing(10)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 14])
                .style(move |_, status| {
                    let hovered = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if dd_focused || hovered {
                            Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.34)
                        } else if selected {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                        } else {
                            Color::TRANSPARENT
                        })),
                        text_color: if dd_focused || selected || hovered {
                            Color::WHITE
                        } else {
                            theme::TEXT_MUTED
                        },
                        border: Border {
                            radius: 10.0.into(),
                            width: 0.0,
                            color: Color::TRANSPARENT,
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::SetAchSort(opt)),
            );
        }
        let dd_box = container(s_col)
            .width(275)
            .padding(8)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.106, 0.088, 0.135))),
                border: Border {
                    radius: 14.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.45),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 24.0,
                },
                ..Default::default()
            });
        row![Space::with_width(Length::Fill), dd_box]
            .width(Length::Fill)
            .into()
    } else {
        Space::with_height(0).into()
    };

    let rows = filtered_sorted_achievements(app, summary);
    let has_rows = !rows.is_empty();
    let row_count = rows.len().max(1);
    let mut list_col = column![].spacing(8);

    if !has_rows {
        let empty_msg = match app.ach_filter {
            crate::model::AchFilter::Locked => i18n::t(
                lang,
                "All achievements unlocked! Nothing left locked.",
                "Tutti gli obiettivi sbloccati! Nessun obiettivo bloccato.",
            ),
            crate::model::AchFilter::Unlocked => i18n::t(
                lang,
                "No achievements unlocked yet for this game.",
                "Nessun obiettivo ancora sbloccato per questo gioco.",
            ),
            crate::model::AchFilter::All => i18n::t(
                lang,
                "No achievements to display.",
                "Nessun obiettivo da mostrare.",
            ),
        };
        list_col = list_col.push(
            container(
                text(empty_msg)
                    .size(16)
                    .font(theme::font_semibold())
                    .color(theme::TEXT_MUTED),
            )
            .width(Length::Fill)
            .padding([36, 20])
            .center_x(Length::Fill),
        );
    }

    for (idx, ach) in rows.into_iter().enumerate() {
        let focused = !app.ach_sort_focused && app.ach_focus_idx == idx;
        let icon_key = crate::achievement_icons::key(&game.id, ach);
        let icon_el: Element<'_, Message> = if let Some(h) = app.ach_icons.get(&icon_key) {
            container(image(h.clone()).width(50).height(50).content_fit(ContentFit::Cover))
                .style(|_| container::Style {
                    border: Border {
                        radius: 10.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                    },
                    ..Default::default()
                })
                .into()
        } else {
            container(
                svg(if ach.unlocked {
                    icons::unlock_icon()
                } else {
                    icons::lock_icon()
                })
                .width(22)
                .height(22),
            )
            .width(50)
            .height(50)
            .center_x(50)
            .center_y(50)
            .style(|_| theme::subtle_card_style())
            .into()
        };

        let rarity_el: Element<'_, Message> = if let Some(pct) = ach.rarity_pct {
            let clamped = pct.clamp(0.0, 100.0);
            let txt = match lang {
                crate::model::Lang::En => format!("{clamped:.1}% of players"),
                crate::model::Lang::It => format!("{clamped:.1}% dei giocatori"),
            };
            column![
                text(txt).size(13).color(theme::TEXT_MUTED),
                canvas(GradientProgressBar {
                    ratio: clamped / 100.0,
                    height: 4.5,
                })
                .width(138)
                .height(7),
            ]
            .spacing(5)
            .align_x(Alignment::End)
            .into()
        } else {
            text(i18n::t(lang, "Rarity N/A", "Rarità N/D"))
                .size(13)
                .color(theme::TEXT_MUTED)
                .into()
        };

        let lock_badge = svg(if ach.unlocked {
            icons::unlock_icon()
        } else {
            icons::lock_icon()
        })
        .width(19)
        .height(19);

        let desc = if ach.description.is_empty() {
            i18n::t(lang, "No description available.", "Descrizione non disponibile.")
        } else {
            ach.description.as_str()
        };

        let row_body = row![
            icon_el,
            column![
                text(&ach.name)
                    .size(16)
                    .font(theme::font_bold())
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(if ach.unlocked {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_MUTED
                    }),
                text(desc)
                    .size(13.5)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4)
            .width(Length::Fill),
            rarity_el,
            lock_badge,
        ]
        .spacing(16)
        .align_y(Alignment::Center);

        let card = container(row_body)
            .width(Length::Fill)
            .height(76)
            .center_y(76)
            .padding([0, 16])
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(if focused {
                    theme::CARD_HOVER
                } else if ach.unlocked {
                    Color::from_rgb(0.20, 0.165, 0.245)
                } else {
                    Color::from_rgb(0.155, 0.133, 0.184)
                })),
                border: Border {
                    radius: 15.0.into(),
                    width: if focused { 1.5 } else { 1.0 },
                    color: if focused {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                    },
                },
                ..Default::default()
            });
        list_col = list_col.push(card);
    }

    let list_total_h = (row_count as f32) * 84.0;
    let list_with_rail: Element<'_, Message> = if has_rows && !app.ach_sort_focused {
        row![
            canvas(AchFocusIndicator {
                active_idx: app.ach_focus_anim_y,
                stride: 84.0,
                card_h: 76.0,
            })
            .width(6)
            .height(list_total_h),
            list_col.width(Length::Fill),
        ]
        .spacing(10)
        .width(Length::Fill)
        .into()
    } else {
        list_col.width(Length::Fill).into()
    };

    // Completely hide scrollbar while preserving smooth controller-driven scrolling
    let hidden_scroll = scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(0)
            .margin(0)
            .scroller_width(0),
    );

    let list_scroll = scrollable(list_with_rail)
        .id(app.ach_scroll_id.clone())
        .direction(hidden_scroll)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| theme::invisible_scrollable_style());

    let bottom_fade = container(
        column![
            Space::with_height(Length::Fill),
            canvas(AchBottomEdgeDivider { preset })
                .width(Length::Fill)
                .height(28),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    // Never shift static list layout when opening Sort dropdown: float overlay directly on top
    let mut layered = stack![list_scroll, bottom_fade]
        .width(Length::Fill)
        .height(Length::Fill);
    if app.ach_sort_menu_open {
        let overlay = container(sort_drawer)
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 2.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });
        layered = layered.push(overlay);
    }

    column![
        summary_bar,
        toolbar,
        layered,
    ]
    .spacing(10)
    .height(Length::Fill)
    .into()
}

fn ach_filter_btn<'a>(
    label: String,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    button(
        container(
            text(label)
                .size(13)
                .font(if active {
                    theme::font_semibold()
                } else {
                    theme::font_regular()
                }),
        )
        .width(Length::Fill)
        .center_x(Length::Fill),
    )
    .width(Length::Fill)
    .padding([7, 6])
    .style(move |_, _| button::Style {
        background: None,
        text_color: if active {
            Color::WHITE
        } else {
            theme::TEXT_MUTED
        },
        border: Border::default(),
        ..Default::default()
    })
    .on_press(msg)
    .into()
}

struct AchFilterCapsule {
    pos: f32,
}

impl<Message> iced::widget::canvas::Program<Message> for AchFilterCapsule {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path};
        let mut frame = Frame::new(renderer, bounds.size());
        let p = self.pos.clamp(0.0, 2.0);
        let pill_w = bounds.width / 3.0;
        let x = p * pill_w;

        // Green channel of the middle stop (#34514a).
        const MID_GREEN:f32 = 81.0 / 255.0;
        let color = if p <= 1.0 {
            let t = p;
            Color::from_rgb(
                0.337 + (0.204 - 0.337) * t,
                0.255 + (MID_GREEN - 0.255) * t,
                0.369 + (0.290 - 0.369) * t,
            )
        } else {
            let t = p - 1.0;
            Color::from_rgb(
                0.204 + (0.259 - 0.204) * t,
                MID_GREEN + (0.286 - MID_GREEN) * t,
                0.290 + (0.357 - 0.290) * t,
            )
        };
        // Smooth anti-aliased pill inside container track (no pixely border stroke)
        let r = Path::rounded_rectangle(
            Point::new(x + 3.0, 3.0),
            Size::new((pill_w - 6.0).max(1.0), (bounds.height - 6.0).max(1.0)),
            9.0.into(),
        );
        frame.fill(&r, color);
        vec![frame.into_geometry()]
    }
}

struct AchFocusIndicator {
    active_idx: f32,
    stride: f32,
    card_h: f32,
}

impl<Message> iced::widget::canvas::Program<Message> for AchFocusIndicator {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        use iced::widget::canvas::{gradient, Frame, Path};
        let mut frame = Frame::new(renderer, bounds.size());
        let bar_h = 32.0_f32;
        let bar_w = bounds.width.clamp(4.0, 6.0);
        let r = bar_w * 0.5;
        let y = (self.active_idx * self.stride + (self.card_h - bar_h) * 0.5)
            .clamp(0.0, (bounds.height - bar_h).max(0.0));
        let grad = gradient::Linear::new(Point::new(0.0, y), Point::new(0.0, y + bar_h))
            .add_stop(0.0, Color::from_rgb(0.839, 0.737, 0.945)) // #d6bcf1
            .add_stop(1.0, theme::MINT_PROGRESS); // #b6dfdc
        let top_cap = Path::circle(Point::new(r, y + r), r);
        let bot_cap = Path::circle(Point::new(r, y + bar_h - r), r);
        let body = Path::rectangle(
            Point::new(0.0, y + r),
            Size::new(bar_w, (bar_h - bar_w).max(1.0)),
        );
        frame.fill(&body, grad);
        frame.fill(&top_cap, Color::from_rgb(0.839, 0.737, 0.945));
        frame.fill(&bot_cap, theme::MINT_PROGRESS);
        vec![frame.into_geometry()]
    }
}

/// M5-A · Horizontal Visual Pair + Filmstrip Discovery + Distinct Tactile Controls
fn view_manage_m2<'a>(
    app: &'a GameshelfApp,
    game: &'a Game,
    modal_w: f32,
    modal_h: f32,
) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let framing = app
        .config
        .ui
        .cover_frames
        .get(&game.id)
        .copied()
        .unwrap_or_default();
    let hidden = app.config.ui.hidden.contains(&game.id);
    let has_custom_cover = app.config.ui.custom_covers.contains_key(&game.id);
    let active_card_idx = app.manage_card_idx.min(3);
    let open_tray_h: f32 = 178.0;

    // 1. Top Calm Single-Canvas Gallery (zero interactive buttons cluttering artwork)
    let active_wp_idx = app
        .wallpapers
        .iter()
        .position(|w| w.selected)
        .unwrap_or(0);

    let wp_bg_el: Element<'_, Message> = if let Some(wp) = app.wallpapers.get(active_wp_idx) {
        image(image::Handle::from_path(&wp.path))
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .into()
    } else if let Some((bid, h)) = &app.backdrop {
        if bid == &game.id {
            image(h.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            Space::with_width(Length::Fill).height(Length::Fill).into()
        }
    } else {
        Space::with_width(Length::Fill).height(Length::Fill).into()
    };

    let wp_scrim = canvas(WpHorizontalScrimCanvas)
        .width(Length::Fill)
        .height(Length::Fill);

    let hero_h = (modal_h * 0.26).clamp(190.0, 275.0);
    let dock_h = open_tray_h;
    let gallery_h = (modal_h - hero_h - 1.0 - 46.0 - 44.0 - 16.0 - dock_h).max(160.0);
    let cov_h = (gallery_h - 44.0).clamp(140.0, 360.0);
    let ratio = ((app.config.appearance.aspect as f32 / 100.0) / 1.10).clamp(0.52, 1.15);
    let cov_w = (cov_h * ratio).round();
    let cover_radius = ((app.config.appearance.radius as f32) * (cov_w / 260.0)).clamp(4.0, 28.0);

    let desat = !game.installed;
    let cover_handle = app.cover_handles.get(&(game.id.clone(), desat));
    let has_cover_img = cover_handle.is_some();
    let cover_img: Element<'_, Message> = if let Some(handle) = cover_handle {
        image(handle.clone())
            .width(cov_w)
            .height(cov_h)
            .content_fit(ContentFit::Fill)
            .opacity(if hidden { 0.45 } else { 1.0_f32 })
            .into()
    } else if (game.cover_path.is_some()
        && !app.failed_covers.contains(&(game.id.clone(), desat)))
        || app.loading_covers.contains(&(game.id.clone(), desat))
    {
        container(Space::new(cov_w, cov_h))
            .width(cov_w)
            .height(cov_h)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    0.071,
                    0.055,
                    0.098,
                    if hidden { 0.45 } else { 1.0 },
                ))),
                border: Border {
                    radius: cover_radius.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    } else {
        let g_pal = default_art::resolve_palette(app, game);
        default_art::cover_view(
            game,
            g_pal,
            lang,
            cov_w,
            cov_h,
            cover_radius,
            if hidden { 0.45 } else { 1.0 },
            false,
        )
    };

    let crop = app
        .config
        .ui
        .cover_crops
        .get(&game.id)
        .copied()
        .unwrap_or_default()
        .clamped();
    let cover_border_color = if app.cover_crop_editing {
        pal.accent_bright
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.78)
    };
    let cover_frame_inner = container(cover_img)
        .width(cov_w)
        .height(cov_h)
        .clip(true)
        .style(move |_| container::Style {
            background: if has_cover_img {
                None
            } else {
                Some(Background::Color(Color::from_rgb(0.071, 0.055, 0.098)))
            },
            border: Border {
                radius: cover_radius.into(),
                width: if app.cover_crop_editing { 2.6 } else { 2.0 },
                color: cover_border_color,
            },
            ..Default::default()
        });

    let cover_frame: Element<'_, Message> = if active_card_idx == 0 && app.manage_card_open {
        let interactive: Element<'_, Message> = Element::new(CoverInteractiveFrame {
            child: cover_frame_inner.into(),
            w: cov_w,
            h: cov_h,
            active: app.cover_crop_editing,
        });
        if app.cover_crop_editing {
            let hint_txt = i18n::t(
                lang,
                "Arrows Move · Stick Zoom · Y Reset · X Done",
                "Frecce Muovi · Stick Zoom · Y Reset · X Fine",
            );
            let hint_pill = container(
                text(hint_txt)
                    .size(10.5)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
            )
            .padding([4, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    pal.accent.r * 0.45,
                    pal.accent.g * 0.45,
                    pal.accent.b * 0.55,
                    0.92,
                ))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: pal.accent_bright,
                },
                ..Default::default()
            });
            stack![
                interactive,
                container(hint_pill)
                    .width(cov_w)
                    .height(cov_h)
                    .align_y(Alignment::End)
                    .align_x(Alignment::Center)
                    .padding(iced::Padding { top: 0.0, right: 0.0, bottom: 8.0, left: 0.0 }),
            ]
            .width(cov_w)
            .height(cov_h)
            .into()
        } else {
            interactive
        }
    } else {
        cover_frame_inner.into()
    };

    let active_card_title = match active_card_idx {
        0 => i18n::t(lang, "Cover Art", "Copertina"),
        1 => i18n::t(lang, "Wallpapers", "Sfondi"),
        2 => i18n::t(lang, "Categories", "Categorie"),
        _ => i18n::t(lang, "Game & Files", "Gioco e file"),
    };
    let active_card_upper = match active_card_idx {
        0 => i18n::t(lang, "COVER ART", "COPERTINA"),
        1 => i18n::t(lang, "WALLPAPERS", "SFONDI"),
        2 => i18n::t(lang, "CATEGORIES", "CATEGORIE"),
        _ => i18n::t(lang, "GAME & FILES", "GIOCO E FILE"),
    };

    let cat_count = app
        .config
        .ui
        .categories
        .iter()
        .filter(|c| c.game_ids.contains(&game.id))
        .count();

    let gallery_summary = format!(
        "{}: {}  ·  {} {}  ·  {} {}  ·  {}",
        i18n::t(lang, "Crop", "Taglio"),
        i18n::framing_label(lang, framing),
        app.wallpapers.len(),
        i18n::t(lang, "wallpapers", "sfondi"),
        cat_count,
        i18n::t(lang, "categories", "categorie"),
        if hidden {
            i18n::t(lang, "Hidden", "Nascosto")
        } else {
            i18n::t(lang, "Visible", "Visibile")
        },
    );

    let section_pill = container(
        text(active_card_title)
            .size(12.5)
            .font(theme::font_bold())
            .color(pal.accent_bright),
    )
    .padding([5, 13])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.04, 0.03, 0.06, 0.62))),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
        },
        ..Default::default()
    });

    let gallery_foreground = container(
        row![
            cover_frame,
            column![
                section_pill,
                text(&game.title)
                    .size(26)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                text(gallery_summary)
                    .size(13)
                    .color(Color::from_rgba(0.90, 0.86, 0.94, 0.88)),
            ]
            .spacing(10)
            .align_x(Alignment::Start),
        ]
        .spacing(28)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([20, 28])
    .center_y(Length::Fill);

    let calm_gallery = container(
        stack![wp_bg_el, wp_scrim, gallery_foreground]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .clip(true)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.071, 0.055, 0.102))),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
        },
        ..Default::default()
    });

    // 2. Bottom Area: Strict In-Place Substitution (4-Card Dock OR Inline Substituted Strip)
    let bottom_area: Element<'_, Message> = if !app.manage_card_open {
        let wp_val = if app.wallpapers.is_empty() {
            i18n::t(lang, "Default", "Predefinito").to_string()
        } else {
            format!("{} / {}", active_wp_idx + 1, app.wallpapers.len())
        };
        let wp_sub = if app.busy_banner.is_some() {
            i18n::t(lang, "Searching…", "Ricerca…").to_string()
        } else {
            i18n::t(lang, "Backdrop gallery", "Galleria sfondi").to_string()
        };

        let assigned_names: Vec<&str> = app
            .config
            .ui
            .categories
            .iter()
            .filter(|c| c.game_ids.contains(&game.id))
            .map(|c| c.name.as_str())
            .take(2)
            .collect();
        let cat_sub = if assigned_names.is_empty() {
            i18n::t(lang, "None", "Nessuna").to_string()
        } else {
            assigned_names.join(", ")
        };

        let card_defs = [
            (
                0usize,
                i18n::t(lang, "COVER ART", "COPERTINA"),
                i18n::framing_label(lang, framing).to_string(),
                if has_custom_cover {
                    i18n::t(lang, "Custom cover", "Copertina personalizzata").to_string()
                } else {
                    i18n::t(lang, "Store cover", "Copertina store").to_string()
                },
            ),
            (
                1usize,
                i18n::t(lang, "WALLPAPERS", "SFONDI"),
                wp_val,
                wp_sub,
            ),
            (
                2usize,
                i18n::t(lang, "CATEGORIES", "CATEGORIE"),
                format!("{} {}", cat_count, i18n::t(lang, "active", "attive")),
                cat_sub,
            ),
            (
                3usize,
                i18n::t(lang, "GAME & FILES", "GIOCO E FILE"),
                if hidden {
                    i18n::t(lang, "Hidden", "Nascosto").to_string()
                } else {
                    i18n::t(lang, "Visible", "Visibile").to_string()
                },
                game.title.clone(),
            ),
        ];

        let mut cards_row = row![].spacing(14).height(Length::Fixed(92.0));
        for (idx, title, val, sub) in card_defs {
            let focused = active_card_idx == idx;

            let val_badge = container(
                text(val)
                    .size(12)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
            )
            .padding([3, 9])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.10))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            let card_btn = button(
                container(
                    column![
                        row![
                            text(title)
                                .size(12.5)
                                .font(theme::font_bold())
                                .color(pal.accent_bright),
                            Space::with_width(Length::Fill),
                            val_badge,
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text(sub)
                            .size(12.5)
                            .color(if focused {
                                Color::from_rgb(0.92, 0.89, 0.96)
                            } else {
                                theme::TEXT_MUTED
                            }),
                    ]
                    .spacing(8)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill),
            )
            .width(Length::FillPortion(1))
            .height(Length::Fixed(92.0))
            .padding([16, 18])
            .style(move |_, status| {
                let hovered = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if focused {
                        Color::from_rgb(0.173, 0.137, 0.231)
                    } else if hovered {
                        Color::from_rgb(0.149, 0.122, 0.196)
                    } else {
                        Color::from_rgb(0.125, 0.102, 0.165)
                    })),
                    text_color: theme::TEXT_PRIMARY,
                    border: Border {
                        radius: 16.0.into(),
                        width: if focused { 2.0 } else if hovered { 1.4 } else { 1.0 },
                        color: if focused {
                            Color::WHITE
                        } else if hovered {
                            pal.accent_bright
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                        },
                    },
                    shadow: if focused {
                        iced::Shadow {
                            color: Color::from_rgba(0.847, 0.737, 0.969, 0.28),
                            offset: iced::Vector::new(0.0, 4.0),
                            blur_radius: 16.0,
                        }
                    } else {
                        iced::Shadow::default()
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::OpenManageCard(idx));

            cards_row = cards_row.push(card_btn);
        }

        container(cards_row)
            .width(Length::Fill)
            .height(Length::Fixed(dock_h))
            .center_y(dock_h)
            .into()
    } else {
        let tray_header = row![
            text(active_card_upper)
                .size(12.5)
                .font(theme::font_bold())
                .color(pal.accent_bright),
        ]
        .align_y(Alignment::Center);

        let tray_body: Element<'_, Message> = match active_card_idx {
            // Card 0: Cover Art — Sculpted lavender Import pill + recessed 3-way Crop diagram dial + Reset pill
            0 => {
                let imp_focused = app.manage_focus_idx == 0;
                let import_btn = button(
                    row![
                        svg(icons::upload_icon(if imp_focused {
                            "#1a1423"
                        } else {
                            "#ffffff"
                        }))
                        .width(15)
                        .height(15),
                        text(i18n::t(lang, "Import Cover", "Importa Copertina"))
                            .size(13)
                            .font(theme::font_bold())
                            .color(if imp_focused {
                                Color::from_rgb(0.10, 0.08, 0.14)
                            } else {
                                Color::WHITE
                            }),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 18])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if imp_focused {
                            pal.accent_bright
                        } else if hov {
                            Color::from_rgba(0.714, 0.604, 0.796, 0.45)
                        } else {
                            Color::from_rgba(0.714, 0.604, 0.796, 0.30)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 999.0.into(),
                            width: if imp_focused { 2.0 } else { 1.4 },
                            color: if imp_focused {
                                Color::WHITE
                            } else {
                                pal.accent_bright
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::ImportCoverDialog);

                let find_focused = app.manage_focus_idx == 1;
                let searching_cov = app.cover_searching;
                let find_cover_btn = button(
                    row![
                        svg(icons::search_icon_col(if find_focused && !searching_cov {
                            "#1a1423"
                        } else {
                            "#ffffff"
                        }))
                        .width(14)
                        .height(14),
                        text(if searching_cov {
                            i18n::t(lang, "Searching…", "Ricerca…")
                        } else {
                            i18n::t(lang, "FIND NEW", "CERCA NUOVA")
                        })
                        .size(12.5)
                        .font(theme::font_bold())
                        .color(if find_focused && !searching_cov {
                            Color::from_rgb(0.10, 0.08, 0.14)
                        } else {
                            Color::WHITE
                        }),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([10, 15])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if searching_cov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                        } else if find_focused {
                            pal.accent_bright
                        } else if hov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 999.0.into(),
                            width: if find_focused { 1.8 } else { 1.1 },
                            color: if find_focused {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press_maybe((!searching_cov).then_some(Message::DiscoverCover));

                let crop_dial = container(
                    row![
                        c3_crop_seg_btn(
                            i18n::framing_label(lang, CoverFraming::Cover),
                            CoverFraming::Cover,
                            framing == CoverFraming::Cover,
                            app.manage_focus_idx == 2,
                            preset,
                            Message::SetCoverFraming(CoverFraming::Cover),
                        ),
                        c3_crop_seg_btn(
                            i18n::framing_label(lang, CoverFraming::Top),
                            CoverFraming::Top,
                            framing == CoverFraming::Top,
                            app.manage_focus_idx == 3,
                            preset,
                            Message::SetCoverFraming(CoverFraming::Top),
                        ),
                        c3_crop_seg_btn(
                            i18n::framing_label(lang, CoverFraming::Contain),
                            CoverFraming::Contain,
                            framing == CoverFraming::Contain,
                            app.manage_focus_idx == 4,
                            preset,
                            Message::SetCoverFraming(CoverFraming::Contain),
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding(5)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.075, 0.059, 0.102))),
                    border: Border {
                        radius: 16.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                    },
                    ..Default::default()
                });

                let mut cover_row = row![import_btn, find_cover_btn, crop_dial]
                    .spacing(10)
                    .align_y(Alignment::Center);

                // C1 Minimal Crop Editor toggle (X key · Stick Zoom + Arrow Pan) & Reset Crop
                let crop_focused = app.manage_focus_idx == 5;
                let crop_active = app.cover_crop_editing;
                let crop_zoom_pct = (crop.zoom * 100.0).round() as u32;
                let crop_btn_lbl = if crop_active {
                    format!(
                        "{} · {}%",
                        i18n::t(lang, "FRAMING", "INQUADRA"),
                        crop_zoom_pct
                    )
                } else {
                    format!(
                        "{} · {}%",
                        i18n::t(lang, "ZOOM / PAN", "ZOOM / SPOSTA"),
                        crop_zoom_pct
                    )
                };
                let x_key_el: Element<'_, Message> = if crop_active || crop_focused {
                    text(prompts::btn_label(app.controller_brand, PromptBtn::X))
                        .size(13.0)
                        .font(theme::font_bold())
                        .color(Color::from_rgb(0.10, 0.08, 0.14))
                        .into()
                } else {
                    prompts::btn_text(app.controller_brand, PromptBtn::X, pal.accent_bright, 13.0)
                };
                let crop_edit_btn = button(
                    row![
                        x_key_el,
                        text(crop_btn_lbl)
                            .size(12.5)
                            .font(theme::font_bold())
                            .color(if crop_active || crop_focused {
                                Color::from_rgb(0.10, 0.08, 0.14)
                            } else {
                                Color::from_rgb(0.86, 0.92, 1.0)
                            }),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([9, 15])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if crop_active || crop_focused {
                            pal.accent_bright
                        } else if hov {
                            Color::from_rgba(0.541, 0.722, 0.984, 0.24)
                        } else {
                            Color::from_rgba(0.541, 0.722, 0.984, 0.14)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 999.0.into(),
                            width: if crop_focused || crop_active { 1.8 } else { 1.4 },
                            color: if crop_focused || crop_active {
                                Color::WHITE
                            } else {
                                Color::from_rgba(0.541, 0.722, 0.984, 0.55)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::ToggleCoverCropEdit);

                let has_crop = !crop.is_default();
                let rst_crop_focused = has_crop && app.manage_focus_idx == 6;
                let reset_crop_btn = button(
                    text(i18n::t(lang, "Reset Crop", "Centra"))
                        .size(12.5)
                        .font(theme::font_bold())
                        .color(if !has_crop {
                            Color::from_rgba(0.66, 0.62, 0.74, 0.45)
                        } else if rst_crop_focused {
                            Color::from_rgb(0.10, 0.08, 0.14)
                        } else {
                            Color::from_rgb(0.84, 0.80, 0.90)
                        }),
                )
                .padding([9, 14])
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if !has_crop {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.025)
                    } else if rst_crop_focused {
                        pal.accent_bright
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 999.0.into(),
                        width: if rst_crop_focused { 1.8 } else { 1.0 },
                        color: if rst_crop_focused {
                            Color::WHITE
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                        },
                    },
                    ..Default::default()
                })
                .on_press_maybe(has_crop.then_some(Message::ResetCoverCrop));

                cover_row = cover_row.push(crop_edit_btn).push(reset_crop_btn);

                let rst_focused = has_custom_cover && app.manage_focus_idx == 7;
                let reset_icon_hex = if !has_custom_cover {
                    "#6d6678"
                } else if rst_focused {
                    "#1a1423"
                } else {
                    "#cabfd8"
                };
                let reset_label_color = if !has_custom_cover {
                    Color::from_rgba(0.66, 0.62, 0.74, 0.45)
                } else if rst_focused {
                    Color::from_rgb(0.10, 0.08, 0.14)
                } else {
                    Color::from_rgb(0.79, 0.75, 0.85)
                };
                let reset_btn = button(
                    row![
                        svg(icons::reset_icon(reset_icon_hex)).width(14).height(14),
                        text(i18n::t(lang, "Reset Default", "Ripristina"))
                            .size(12.5)
                            .font(theme::font_bold())
                            .color(reset_label_color),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([9, 15])
                .style(move |_, status| {
                    if !has_custom_cover {
                        return button::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                1.0, 1.0, 1.0, 0.025,
                            ))),
                            text_color: Color::from_rgba(0.66, 0.62, 0.74, 0.45),
                            border: Border {
                                radius: 999.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                            },
                            ..Default::default()
                        };
                    }
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if rst_focused {
                            pal.accent_bright
                        } else if hov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.10)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
                        })),
                        text_color: theme::TEXT_PRIMARY,
                        border: Border {
                            radius: 999.0.into(),
                            width: if rst_focused { 1.8 } else { 1.0 },
                            color: if rst_focused {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press_maybe(if has_custom_cover {
                    Some(Message::ResetCustomCover)
                } else {
                    None
                });

                cover_row = cover_row.push(Space::with_width(Length::Fill)).push(reset_btn);

                container(cover_row)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            }

            // Card 1: Wallpapers — Clean Bordered Previews (Active Left + Divider) & Find new / + Import
            1 => {
                let avail_wp_w = (modal_w - 68.0 - 36.0 - 290.0).max(400.0);
                let thumb_w = ((avail_wp_w - 64.0) / 5.0).clamp(132.0, 188.0).floor();
                let thumb_h = (thumb_w * 9.0 / 16.0).round().clamp(74.0, 106.0);
                let inner_w = (thumb_w - 4.0).max(1.0);
                let inner_h = (thumb_h - 4.0).max(1.0);

                let mut thumbs = row![].spacing(10).align_y(Alignment::Center);
                for (idx, wp) in app.wallpapers.iter().enumerate() {
                    let t_focused = app.manage_focus_idx == idx;
                    let t_hovered = app.manage_thumb_hovered.as_deref() == Some(&wp.key);
                    let selected = wp.selected;
                    let key_select = wp.key.clone();
                    let key_hover = wp.key.clone();
                    let key_del = wp.key.clone();

                    let thumb_btn = button(
                        container(
                            image(image::Handle::from_path(&wp.path))
                                .width(inner_w)
                                .height(inner_h)
                                .content_fit(ContentFit::Cover),
                        )
                        .width(inner_w)
                        .height(inner_h)
                        .clip(true)
                        .style(|_| container::Style {
                            border: Border {
                                radius: 8.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    )
                    .width(thumb_w)
                    .height(thumb_h)
                    .padding(2)
                    .style(move |_, _| button::Style {
                        background: None,
                        border: Border {
                            radius: 10.0.into(),
                            width: if t_focused { 2.4 } else if selected { 2.0 } else { 1.2 },
                            color: if t_focused {
                                Color::WHITE
                            } else if selected {
                                pal.accent_bright
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                            },
                        },
                        shadow: if t_focused {
                            iced::Shadow {
                                color: Color::from_rgba(0.847, 0.737, 0.969, 0.34),
                                offset: iced::Vector::new(0.0, 4.0),
                                blur_radius: 14.0,
                            }
                        } else {
                            iced::Shadow::default()
                        },
                        ..Default::default()
                    })
                    .on_press(Message::SelectWallpaper(key_select));

                    let status_badge = container(
                        text(if selected {
                            i18n::t(lang, "Active", "Attivo").to_string()
                        } else {
                            format!("#{}", idx + 1)
                        })
                        .size(11)
                        .font(theme::font_bold())
                        .color(if selected {
                            Color::from_rgb(0.663, 0.863, 0.800)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.88)
                        }),
                    )
                    .padding([3, 8])
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.08, 0.78))),
                        border: Border {
                            radius: 999.0.into(),
                            width: 1.0,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                        },
                        ..Default::default()
                    });

                    let top_overlay: Element<'_, Message> = if t_hovered || t_focused {
                        let del_btn = button(
                            container(svg(icons::close_x_icon("#ffffff")).width(11).height(11))
                                .width(22)
                                .height(22)
                                .center_x(22)
                                .center_y(22),
                        )
                        .padding(0)
                        .style(|_, status| {
                            let hov = matches!(status, iced::widget::button::Status::Hovered);
                            button::Style {
                                background: Some(Background::Color(if hov {
                                    Color::from_rgb(0.84, 0.24, 0.30)
                                } else {
                                    Color::from_rgba(0.05, 0.04, 0.08, 0.88)
                                })),
                                border: Border {
                                    radius: 999.0.into(),
                                    width: 1.0,
                                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.30),
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(Message::DeleteWallpaper(key_del));

                        container(del_btn)
                            .width(thumb_w)
                            .align_x(Alignment::End)
                            .padding(6)
                            .into()
                    } else {
                        Space::with_height(0).into()
                    };

                    let mut bottom_badges = row![status_badge]
                        .width(thumb_w)
                        .align_y(Alignment::Center)
                        .padding(6);
                    if wp.width > 0 && wp.height > 0 {
                        let res_badge = container(
                            text(format!("{}×{}", wp.width, wp.height))
                                .size(10.5)
                                .font(theme::font_bold())
                                .color(Color::from_rgba(1.0, 1.0, 1.0, 0.88)),
                        )
                        .padding([3, 7])
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.08, 0.78))),
                            border: Border {
                                radius: 999.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                            },
                            ..Default::default()
                        });
                        bottom_badges = bottom_badges
                            .push(Space::with_width(Length::Fill))
                            .push(res_badge);
                    }

                    let thumb_overlay = column![
                        top_overlay,
                        Space::with_height(Length::Fill),
                        bottom_badges,
                    ]
                    .width(thumb_w)
                    .height(thumb_h);

                    let thumb_stack = stack![thumb_btn, thumb_overlay].width(thumb_w).height(thumb_h);

                    let wrapped = mouse_area(thumb_stack)
                        .on_enter(Message::ManageThumbHover(Some(key_hover)))
                        .on_exit(Message::ManageThumbHover(None));
                    thumbs = thumbs.push(wrapped);

                    if idx == 0 && wp.selected && app.wallpapers.len() > 1 {
                        let sep_h = (thumb_h - 26.0).max(44.0);
                        let active_divider = container(
                            container(Space::with_width(1.5).height(sep_h)).style(move |_| {
                                container::Style {
                                    background: Some(Background::Color(Color::from_rgba(
                                        pal.accent_bright.r,
                                        pal.accent_bright.g,
                                        pal.accent_bright.b,
                                        0.34,
                                    ))),
                                    border: Border {
                                        radius: 999.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }
                            }),
                        )
                        .padding([0, 4]);
                        thumbs = thumbs.push(active_divider);
                    }
                }

                let find_focus = app.manage_focus_idx == app.wallpapers.len();
                let searching = app.busy_banner.is_some();
                let find_badge = container(svg(icons::search_icon()).width(18).height(18))
                    .width(34)
                    .height(34)
                    .center_x(34)
                    .center_y(34)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.09, 0.45))),
                        border: Border {
                            radius: 999.0.into(),
                            width: 1.0,
                            color: Color::from_rgba(0.663, 0.863, 0.800, 0.42),
                        },
                        ..Default::default()
                    });
                let find_btn = button(
                    container(
                        column![
                            find_badge,
                            text(if searching {
                                i18n::t(lang, "Searching…", "Ricerca…")
                            } else {
                                i18n::t(lang, "Find new", "Cerca nuovo")
                            })
                            .size(13)
                            .font(theme::font_bold())
                            .color(Color::WHITE),
                            text(app.config.wallpaper_search.min_resolution.short_label(lang))
                                .size(11.5)
                                .color(Color::from_rgb(0.80, 0.76, 0.88)),
                        ]
                        .spacing(5)
                        .align_x(Alignment::Center),
                    )
                    .width(142)
                    .height(thumb_h)
                    .center_x(142)
                    .center_y(thumb_h),
                )
                .padding(0)
                .style(move |_, status| {
                    let hovered = matches!(status, iced::widget::button::Status::Hovered);
                    let active = find_focus || hovered;
                    button::Style {
                        background: Some(Background::Color(if active {
                            Color::from_rgba(0.75, 0.63, 0.86, 0.48)
                        } else {
                            Color::from_rgba(0.66, 0.56, 0.78, 0.30)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 12.0.into(),
                            width: if find_focus { 2.2 } else { 1.4 },
                            color: if find_focus {
                                Color::WHITE
                            } else if hovered {
                                pal.accent_bright
                            } else {
                                Color::from_rgba(0.85, 0.74, 0.97, 0.65)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::DiscoverWallpaper);

                let imp_wp_focus = app.manage_focus_idx == app.wallpapers.len() + 1;
                let upload_badge = container(svg(icons::upload_icon("#e5dcef")).width(17).height(17))
                    .width(34)
                    .height(34)
                    .center_x(34)
                    .center_y(34)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                        border: Border {
                            radius: 999.0.into(),
                            width: 1.0,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                        },
                        ..Default::default()
                    });
                let import_wp_btn = button(
                    container(
                        column![
                            upload_badge,
                            text(format!("+ {}", i18n::t(lang, "Import", "Importa")))
                                .size(13)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            text(i18n::t(lang, "Local file", "File locale"))
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        ]
                        .spacing(5)
                        .align_x(Alignment::Center),
                    )
                    .width(116)
                    .height(thumb_h)
                    .center_x(116)
                    .center_y(thumb_h),
                )
                .padding(0)
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if imp_wp_focus || hov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 12.0.into(),
                            width: if imp_wp_focus { 2.2 } else { 1.2 },
                            color: if imp_wp_focus {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.24)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::ImportWallpaperDialog);

                container(
                    row![thumbs, Space::with_width(Length::Fill), find_btn, import_wp_btn]
                        .spacing(12)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .into()
            }

            // Card 2: Categories — M1-B Solid Inverted Two-Line Pills + Separate White Focus Ring
            2 => {
                let mut cat_row = row![].spacing(8).align_y(Alignment::Center);
                let game_singular = i18n::t(lang, "game", "gioco");
                let games_plural = i18n::t(lang, "games", "giochi");
                for (idx, cat) in app.config.ui.categories.iter().enumerate() {
                    let in_cat = cat.game_ids.contains(&game.id);
                    let c_focused = app.manage_focus_idx == idx;
                    let game_count = cat.game_ids.len();
                    let count_str = format!(
                        "{game_count} {}",
                        if game_count == 1 {
                            game_singular
                        } else {
                            games_plural
                        }
                    );

                    let chip_btn = button(
                        column![
                            text(&cat.name)
                                .size(13)
                                .font(theme::font_bold())
                                .color(if in_cat {
                                    Color::from_rgb(0.102, 0.078, 0.137)
                                } else if c_focused {
                                    Color::WHITE
                                } else {
                                    Color::from_rgb(0.561, 0.510, 0.639)
                                }),
                            text(count_str)
                                .size(12)
                                .font(if in_cat {
                                    theme::font_bold()
                                } else {
                                    theme::font_semibold()
                                })
                                .color(if in_cat {
                                    Color::from_rgb(0.204, 0.153, 0.282)
                                } else {
                                    Color::from_rgb(0.424, 0.380, 0.490)
                                }),
                        ]
                        .spacing(2)
                        .align_x(Alignment::Start),
                    )
                    .height(Length::Fixed(60.0))
                    .padding([10, 18])
                    .style(move |_, status| {
                        let hov = matches!(status, iced::widget::button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if in_cat {
                                pal.accent_bright
                            } else if hov {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.03)
                            })),
                            text_color: Color::WHITE,
                            border: Border {
                                radius: 14.0.into(),
                                width: if in_cat { 1.4 } else { 1.0 },
                                color: if in_cat {
                                    Color::from_rgb(0.941, 0.894, 0.996)
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                                },
                            },
                            shadow: if in_cat {
                                iced::Shadow {
                                    color: Color::from_rgba(
                                        pal.accent_bright.r,
                                        pal.accent_bright.g,
                                        pal.accent_bright.b,
                                        0.26,
                                    ),
                                    offset: iced::Vector::new(0.0, 4.0),
                                    blur_radius: 14.0,
                                }
                            } else {
                                iced::Shadow::default()
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::ToggleGameInCategory(
                        cat.id.clone(),
                        game.id.clone(),
                    ));

                    let chip_wrap = container(chip_btn).padding(3).style(move |_| container::Style {
                        border: Border {
                            radius: 17.0.into(),
                            width: 2.0,
                            color: if c_focused {
                                Color::WHITE
                            } else {
                                Color::TRANSPARENT
                            },
                        },
                        ..Default::default()
                    });
                    cat_row = cat_row.push(chip_wrap);
                }

                let new_cat_focused = app.manage_focus_idx == app.config.ui.categories.len();
                let new_btn = button(
                    column![
                        text(format!("+ {}", i18n::t(lang, "New", "Nuova")))
                            .size(13)
                            .font(theme::font_bold())
                            .color(pal.accent_bright),
                        text(i18n::t(lang, "Category", "Categoria"))
                            .size(12)
                            .font(theme::font_semibold())
                            .color(Color::from_rgb(0.518, 0.471, 0.588)),
                    ]
                    .spacing(2)
                    .align_x(Alignment::Start),
                )
                .height(Length::Fixed(60.0))
                .padding([10, 18])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if new_cat_focused {
                            Color::from_rgb(0.173, 0.137, 0.231)
                        } else if hov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
                        } else {
                            Color::TRANSPARENT
                        })),
                        text_color: pal.accent_bright,
                        border: Border {
                            radius: 14.0.into(),
                            width: 1.2,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.24),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::OpenKeyboard(KeyboardTarget::NewCategory));

                let new_wrap = container(new_btn).padding(3).style(move |_| container::Style {
                    border: Border {
                        radius: 17.0.into(),
                        width: 2.0,
                        color: if new_cat_focused {
                            Color::WHITE
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    ..Default::default()
                });
                cat_row = cat_row.push(new_wrap);

                let cat_scroll = scrollable(cat_row.padding([2, 2]))
                    .direction(iced::widget::scrollable::Direction::Horizontal(
                        iced::widget::scrollable::Scrollbar::new()
                            .width(0)
                            .margin(0)
                            .scroller_width(0),
                    ))
                    .width(Length::Fill)
                    .style(|_, _| theme::invisible_scrollable_style());

                container(cat_scroll)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            }

            // Card 3: Game & Files — R3 Two-Line Compact Action Tiles + Choose .exe + Subtle Danger Hide Tile
            _ => {
                if app.manage_sub == ManageSubView::PickExe {
                    let browse_focused =
                        app.exe_picker_focus >= app.exe_picker_candidates.len();
                    let browse_btn = button(
                        container(
                            text(i18n::t(lang, "BROWSE OTHER…", "SFOGLIA…"))
                                .size(12)
                                .font(theme::font_bold())
                                .wrapping(Wrapping::None)
                                .color(Color::WHITE),
                        )
                        .height(Length::Fixed(30.0))
                        .center_y(30.0),
                    )
                    .height(Length::Fixed(30.0))
                    .padding([0, 12])
                    .style(move |_, status| {
                        let hov = matches!(status, iced::widget::button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if browse_focused || hov {
                                Color::from_rgb(0.24, 0.19, 0.33)
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                            })),
                            text_color: Color::WHITE,
                            border: Border {
                                radius: 999.0.into(),
                                width: if browse_focused { 1.8 } else { 1.0 },
                                color: if browse_focused || hov {
                                    Color::WHITE
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                                },
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::BrowseCustomExeForGame);

                    let cancel_btn = button(
                        container(
                            text(i18n::t(lang, "CANCEL", "ANNULLA"))
                                .size(12)
                                .font(theme::font_bold())
                                .wrapping(Wrapping::None)
                                .color(Color::WHITE),
                        )
                        .height(Length::Fixed(30.0))
                        .center_y(30.0),
                    )
                    .height(Length::Fixed(30.0))
                    .padding([0, 12])
                    .style(|_, status| {
                        let hov = matches!(status, iced::widget::button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                1.0,
                                1.0,
                                1.0,
                                if hov { 0.14 } else { 0.07 },
                            ))),
                            text_color: Color::WHITE,
                            border: Border {
                                radius: 999.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::CloseExePicker);

                    let mut list_col = column![].spacing(5).width(Length::Fill);
                    if app.exe_picker_candidates.is_empty() {
                        list_col = list_col.push(
                            text(i18n::t(
                                lang,
                                "No executables found inside the install folder — click BROWSE OTHER… to pick any .exe.",
                                "Nessun eseguibile trovato nella cartella — premi SFOGLIA… per sceglierne uno.",
                            ))
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                        );
                    } else {
                        for (idx, (fname, full, sz)) in
                            app.exe_picker_candidates.iter().enumerate()
                        {
                            let row_focused = app.exe_picker_focus == idx;
                            let is_active_override = app
                                .config
                                .ui
                                .custom_exes
                                .get(&game.id)
                                .map(|p| p.eq_ignore_ascii_case(full))
                                .unwrap_or(false);
                            let sz_label = crate::storage::format_bytes(*sz);
                            let full_clone = full.clone();
                            let opt_btn = button(
                                row![
                                    text(fname.clone())
                                        .size(12.5)
                                        .font(theme::font_bold())
                                        .wrapping(Wrapping::None)
                                        .color(if is_active_override {
                                            pal.accent_bright
                                        } else {
                                            Color::WHITE
                                        }),
                                    text(full.clone())
                                        .size(11)
                                        .wrapping(Wrapping::None)
                                        .color(theme::TEXT_MUTED)
                                        .width(Length::Fill),
                                    text(sz_label)
                                        .size(11.5)
                                        .wrapping(Wrapping::None)
                                        .color(theme::TEXT_MUTED),
                                ]
                                .spacing(10)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .height(Length::Fixed(30.0))
                            .padding([0, 12])
                            .style(move |_, status| {
                                let hov =
                                    matches!(status, iced::widget::button::Status::Hovered);
                                button::Style {
                                    background: Some(Background::Color(if row_focused || hov {
                                        Color::from_rgb(0.20, 0.16, 0.28)
                                    } else {
                                        Color::from_rgba(1.0, 1.0, 1.0, 0.04)
                                    })),
                                    text_color: Color::WHITE,
                                    border: Border {
                                        radius: 9.0.into(),
                                        width: if row_focused { 1.6 } else { 1.0 },
                                        color: if row_focused || hov {
                                            Color::WHITE
                                        } else {
                                            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                                        },
                                    },
                                    ..Default::default()
                                }
                            })
                            .on_press(Message::SelectCustomExeForGame(full_clone));
                            list_col = list_col.push(opt_btn);
                        }
                    }

                    let vscroll = scrollable(list_col)
                        .direction(iced::widget::scrollable::Direction::Vertical(
                            iced::widget::scrollable::Scrollbar::new()
                                .width(0)
                                .margin(0)
                                .scroller_width(0),
                        ))
                        .height(Length::Fill)
                        .width(Length::Fill)
                        .style(|_, _| theme::invisible_scrollable_style());

                    return column![
                        row![
                            text(i18n::t(
                                lang,
                                "PICK LAUNCH .EXE",
                                "SCEGLI ESEGUIBILE",
                            ))
                            .size(12)
                            .font(theme::font_bold())
                            .color(pal.accent_bright)
                            .width(Length::Fill),
                            browse_btn,
                            cancel_btn,
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        vscroll,
                    ]
                    .spacing(8)
                    .height(Length::Fill)
                    .into();
                }

                let custom_exe_opt = app.config.ui.custom_exes.get(&game.id);
                let has_custom_exe = custom_exe_opt.is_some();

                let rename_focused = app.manage_focus_idx == 0;
                let rename_btn = button(
                    row![
                        svg(icons::rename_icon()).width(16).height(16),
                        column![
                            text(i18n::t(lang, "Rename", "Rinomina"))
                                .size(13)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            text(i18n::t(lang, "Edit display title", "Modifica titolo"))
                                .size(11.5)
                                .color(Color::from_rgb(0.68, 0.63, 0.76)),
                        ]
                        .spacing(2),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .height(Length::Fixed(60.0))
                .padding([10, 18])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if rename_focused {
                            Color::from_rgb(0.173, 0.137, 0.231)
                        } else if hov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.04)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 13.0.into(),
                            width: 1.0,
                            color: if hov {
                                Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.55)
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::OpenKeyboard(KeyboardTarget::RenameGame(
                    game.id.clone(),
                )));
                let rename_tile = container(rename_btn).padding(3).style(move |_| container::Style {
                    border: Border {
                        radius: 16.0.into(),
                        width: 2.0,
                        color: if rename_focused {
                            Color::WHITE
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    ..Default::default()
                });

                let folder_focused = app.manage_focus_idx == 1;
                let folder_sub = if game.installed && game.install_dir.is_some() {
                    i18n::t(lang, "Open game files ↗", "Apri cartella ↗")
                } else {
                    i18n::t(lang, "Not installed", "Non installato")
                };
                let folder_btn = button(
                    row![
                        svg(icons::folder_icon()).width(16).height(16),
                        column![
                            text(i18n::t(lang, "Install Folder", "Cartella"))
                                .size(13)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            text(folder_sub)
                                .size(11.5)
                                .color(Color::from_rgb(0.68, 0.63, 0.76)),
                        ]
                        .spacing(2),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .height(Length::Fixed(60.0))
                .padding([10, 18])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if folder_focused {
                            Color::from_rgb(0.173, 0.137, 0.231)
                        } else if hov {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.04)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 13.0.into(),
                            width: 1.0,
                            color: if hov {
                                Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.55)
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::OpenInstallFolder);
                let folder_tile = container(folder_btn).padding(3).style(move |_| container::Style {
                    border: Border {
                        radius: 16.0.into(),
                        width: 2.0,
                        color: if folder_focused {
                            Color::WHITE
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    ..Default::default()
                });

                let exe_tile: Option<Element<'_, Message>> = if game.installed {
                    let exe_focused = app.manage_focus_idx == 2;
                    let exe_sub = if let Some(p) = custom_exe_opt {
                        std::path::Path::new(p)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Custom .exe")
                            .to_string()
                    } else {
                        i18n::t(lang, "Pick .exe ▾", "Scegli .exe ▾").to_string()
                    };
                    let exe_btn = button(
                        row![
                            svg(icons::sliders_icon(if has_custom_exe {
                                "#d8bcf7"
                            } else {
                                "#ffffff"
                            }))
                            .width(16)
                            .height(16),
                            column![
                                text(i18n::t(lang, "CHANGE .EXE", "CAMBIA .EXE"))
                                    .size(13)
                                    .font(theme::font_bold())
                                    .wrapping(Wrapping::None)
                                    .color(Color::WHITE),
                                text(exe_sub)
                                    .size(11.5)
                                    .wrapping(Wrapping::None)
                                    .color(if has_custom_exe {
                                        pal.accent_bright
                                    } else {
                                        Color::from_rgb(0.68, 0.63, 0.76)
                                    }),
                            ]
                            .spacing(2),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .height(Length::Fixed(60.0))
                    .padding([10, 18])
                    .style(move |_, status| {
                        let hov = matches!(status, iced::widget::button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if exe_focused {
                                Color::from_rgb(0.173, 0.137, 0.231)
                            } else if has_custom_exe {
                                Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.14)
                            } else if hov {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.04)
                            })),
                            text_color: Color::WHITE,
                            border: Border {
                                radius: 13.0.into(),
                                width: 1.0,
                                color: if has_custom_exe || hov {
                                    pal.accent_bright
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                                },
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::OpenExePicker);
                    Some(
                        container(exe_btn)
                            .padding(3)
                            .style(move |_| container::Style {
                                border: Border {
                                    radius: 16.0.into(),
                                    width: 2.0,
                                    color: if exe_focused {
                                        Color::WHITE
                                    } else {
                                        Color::TRANSPARENT
                                    },
                                },
                                ..Default::default()
                            })
                            .into(),
                    )
                } else {
                    None
                };

                let reset_exe_tile: Option<Element<'_, Message>> =
                    if game.installed && has_custom_exe {
                        let rst_focused = app.manage_focus_idx == 3;
                        let rst_btn = button(
                            container(
                                text(i18n::t(lang, "RESET .EXE", "RIPRISTINA .EXE"))
                                    .size(12)
                                    .font(theme::font_bold())
                                    .wrapping(Wrapping::None)
                                    .color(Color::from_rgb(0.992, 0.831, 0.302)),
                            )
                            .height(Length::Fixed(34.0))
                            .center_y(34.0),
                        )
                        .height(Length::Fixed(34.0))
                        .padding([0, 14])
                        .style(move |_, status| {
                            let hov = matches!(status, iced::widget::button::Status::Hovered);
                            button::Style {
                                background: Some(Background::Color(if rst_focused || hov {
                                    Color::from_rgba(0.961, 0.620, 0.043, 0.22)
                                } else {
                                    Color::from_rgba(0.961, 0.620, 0.043, 0.10)
                                })),
                                text_color: Color::from_rgb(0.992, 0.831, 0.302),
                                border: Border {
                                    radius: 999.0.into(),
                                    width: 1.0,
                                    color: Color::from_rgba(0.984, 0.749, 0.141, 0.42),
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(Message::ResetCustomExeForGame);
                        Some(
                            container(rst_btn)
                                .padding(3)
                                .style(move |_| container::Style {
                                    border: Border {
                                        radius: 999.0.into(),
                                        width: 2.0,
                                        color: if rst_focused {
                                            Color::WHITE
                                        } else {
                                            Color::TRANSPARENT
                                        },
                                    },
                                    ..Default::default()
                                })
                                .into(),
                        )
                    } else {
                        None
                    };

                let hide_idx = if game.installed {
                    if has_custom_exe { 4 } else { 3 }
                } else {
                    2
                };
                // Smaller subtle orange/amber Hide pill on the far right
                let hide_focused = app.manage_focus_idx == hide_idx;
                let hide_btn = button(
                    row![
                        svg(icons::eye_off_icon("#fcd34d")).width(14).height(14),
                        text(i18n::t(lang, "Hide", "Nascondi"))
                            .size(12.5)
                            .font(theme::font_bold())
                            .color(Color::from_rgb(0.992, 0.831, 0.302)),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([9, 15])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if hide_focused || hov {
                            Color::from_rgba(0.961, 0.620, 0.043, 0.22)
                        } else {
                            Color::from_rgba(0.961, 0.620, 0.043, 0.10)
                        })),
                        text_color: Color::from_rgb(0.992, 0.831, 0.302),
                        border: Border {
                            radius: 999.0.into(),
                            width: 1.0,
                            color: Color::from_rgba(
                                0.984,
                                0.749,
                                0.141,
                                if hide_focused || hov { 0.65 } else { 0.35 },
                            ),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::RequestHideGame);
                let hide_tile = container(hide_btn).padding(3).style(move |_| container::Style {
                    border: Border {
                        radius: 999.0.into(),
                        width: 2.0,
                        color: if hide_focused {
                            Color::WHITE
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    ..Default::default()
                });

                let mut root_row = row![rename_tile, folder_tile]
                    .spacing(10)
                    .align_y(Alignment::Center);
                if let Some(et) = exe_tile {
                    root_row = root_row.push(et);
                }
                if let Some(rt) = reset_exe_tile {
                    root_row = root_row.push(rt);
                }
                root_row = root_row.push(Space::with_width(Length::Fill)).push(hide_tile);

                if crate::providers::for_game(&game).remove!=crate::provider_core::Support::Unavailable {
                    let uninstall_idx = hide_idx + 1;
                    let uninstall_focused = app.manage_focus_idx == uninstall_idx;
                    let busy = app.uninstall_in_progress.as_deref() == Some(game.id.as_str());
                    let u_gid = game.id.clone();
                    let uninstall_lbl = if busy {
                        i18n::t(lang, "UNINSTALLING…", "DISINSTALLO…")
                    } else {
                        i18n::t(lang, "UNINSTALL", "DISINSTALLA")
                    };
                    let mut uninstall_btn = button(
                        row![
                            svg(icons::warning_icon("#fda4af")).width(14).height(14),
                            text(uninstall_lbl)
                                .size(12.5)
                                .font(theme::font_bold())
                                .wrapping(Wrapping::None)
                                .color(Color::from_rgb(0.996, 0.72, 0.76)),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .padding([9, 15])
                    .style(move |_, status| {
                        let hov = matches!(status, iced::widget::button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if uninstall_focused || hov {
                                Color::from_rgba(0.863, 0.149, 0.267, 0.26)
                            } else {
                                Color::from_rgba(0.863, 0.149, 0.267, 0.12)
                            })),
                            text_color: Color::from_rgb(0.996, 0.72, 0.76),
                            border: Border {
                                radius: 999.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(
                                    0.984,
                                    0.443,
                                    0.522,
                                    if uninstall_focused || hov { 0.75 } else { 0.38 },
                                ),
                            },
                            ..Default::default()
                        }
                    });
                    if !busy {
                        uninstall_btn = uninstall_btn.on_press(Message::RequestUninstallGame(u_gid));
                    }
                    let uninstall_tile = container(uninstall_btn).padding(3).style(move |_| container::Style {
                        border: Border {
                            radius: 999.0.into(),
                            width: 2.0,
                            color: if uninstall_focused {
                                Color::WHITE
                            } else {
                                Color::TRANSPARENT
                            },
                        },
                        ..Default::default()
                    });
                    root_row = root_row.push(uninstall_tile);
                }

                if !game.installed || game.source==GameSource::Custom {
                    let remove_focused = app.manage_focus_idx == if game.installed {hide_idx+1}else{3};
                    let rm_game_id = game.id.clone();
                    let rm_btn = button(
                        text(i18n::t(lang, "REMOVE FROM LIBRARY", "RIMUOVI DALLA LIBRERIA"))
                            .size(12.0)
                            .font(theme::font_bold())
                            .color(Color::from_rgb(0.996, 0.72, 0.76)),
                    )
                    .padding([9, 15])
                    .style(move |_, status| {
                        let hov = matches!(status, iced::widget::button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if remove_focused || hov {
                                Color::from_rgba(0.863, 0.149, 0.267, 0.24)
                            } else {
                                Color::from_rgba(0.863, 0.149, 0.267, 0.11)
                            })),
                            text_color: Color::from_rgb(0.996, 0.72, 0.76),
                            border: Border {
                                radius: 999.0.into(),
                                width: 1.0,
                                color: Color::from_rgba(
                                    0.984,
                                    0.443,
                                    0.522,
                                    if remove_focused || hov { 0.75 } else { 0.38 },
                                ),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::RemoveKnownGame(rm_game_id));
                    let rm_tile = container(rm_btn).padding(3).style(move |_| container::Style {
                        border: Border {
                            radius: 999.0.into(),
                            width: 2.0,
                            color: if remove_focused {
                                Color::WHITE
                            } else {
                                Color::TRANSPARENT
                            },
                        },
                        ..Default::default()
                    });
                    root_row = root_row.push(rm_tile);
                }

                let active_exe_line = if let Some(ov) = custom_exe_opt {
                    let fname = std::path::Path::new(ov)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(ov);
                    match lang {
                        Lang::En => format!("Launch executable: {fname} (Custom override)"),
                        Lang::It => format!("Eseguibile: {fname} (Personalizzato)"),
                    }
                } else if let Some(ex) = game.exe_path.as_deref().filter(|s| !s.trim().is_empty()) {
                    let fname = std::path::Path::new(ex)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(ex);
                    match lang {
                        Lang::En => format!("Launch executable: {fname} (Auto-detected)"),
                        Lang::It => format!("Eseguibile: {fname} (Rilevato automaticamente)"),
                    }
                } else {
                    i18n::t(
                        lang,
                        "Launch executable: managed by store launcher",
                        "Eseguibile: gestito dal launcher dello store",
                    )
                    .to_string()
                };

                column![
                    container(root_row)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_y(Length::Fill),
                    text(active_exe_line)
                        .size(11.5)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(4)
                .height(Length::Fill)
                .into()
            }
        };

        container(
            column![tray_header, tray_body]
                .spacing(10)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(open_tray_h))
        .padding([14, 18])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.133, 0.110, 0.176))),
            border: Border {
                radius: 16.0.into(),
                width: 1.5,
                color: pal.accent_bright,
            },
            ..Default::default()
        })
        .into()
    };

    column![calm_gallery, bottom_area]
        .spacing(16)
        .height(Length::Fill)
        .into()
}

fn c3_crop_seg_btn<'a>(
    label: &'a str,
    mode: CoverFraming,
    selected: bool,
    focused: bool,
    preset: crate::model::AccentPreset,
    msg: Message,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    let icon_hex = if focused || selected {
        "#ffffff"
    } else {
        "#cabfd8"
    };
    let icon = match mode {
        CoverFraming::Cover => icons::crop_cover_icon(icon_hex),
        CoverFraming::Top => icons::crop_top_icon(icon_hex),
        CoverFraming::Contain => icons::crop_contain_icon(icon_hex),
    };
    button(
        row![
            svg(icon).width(14).height(17),
            text(label)
                .size(12.5)
                .font(theme::font_bold())
                .color(if selected || focused {
                    Color::WHITE
                } else {
                    theme::TEXT_MUTED
                }),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([8, 13])
    .style(move |_, status| {
        let hovered = matches!(status, iced::widget::button::Status::Hovered);
        button::Style {
            background: if focused {
                Some(Background::Color(Color::from_rgb(0.173, 0.137, 0.231)))
            } else if selected {
                Some(Background::Color(Color::from_rgba(0.714, 0.604, 0.796, 0.30)))
            } else if hovered {
                Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08)))
            } else {
                None
            },
            text_color: Color::WHITE,
            border: Border {
                radius: 11.0.into(),
                width: if focused { 1.8 } else if selected { 1.2 } else { 0.0 },
                color: if focused { Color::WHITE } else { pal.accent_bright },
            },
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}

struct WpHorizontalScrimCanvas;

impl<Message> canvas::Program<Message> for WpHorizontalScrimCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::widget::canvas::{gradient, Frame};
        let mut frame = Frame::new(renderer, bounds.size());
        let scrim = gradient::Linear::new(Point::ORIGIN, Point::new(bounds.width, 0.0))
            .add_stop(0.0, Color::from_rgba(0.063, 0.047, 0.094, 0.88))
            .add_stop(0.55, Color::from_rgba(0.063, 0.047, 0.094, 0.36))
            .add_stop(1.0, Color::from_rgba(0.063, 0.047, 0.094, 0.68));
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), scrim);
        vec![frame.into_geometry()]
    }
}

struct AchBottomEdgeDivider {
    preset: crate::model::AccentPreset,
}

impl<Message> canvas::Program<Message> for AchBottomEdgeDivider {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::widget::canvas::{gradient, Frame, Path};
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = theme::palette(self.preset);
        let fade = gradient::Linear::new(Point::ORIGIN, Point::new(0.0, bounds.height))
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(0.70, Color::from_rgba(0.075, 0.062, 0.094, 0.82))
            .add_stop(1.0, Color::from_rgba(0.075, 0.062, 0.094, 0.98));
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), fade);

        let line_grad = gradient::Linear::new(Point::ORIGIN, Point::new(bounds.width, 0.0))
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(0.20, Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.36))
            .add_stop(0.80, Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.36))
            .add_stop(1.0, Color::TRANSPARENT);
        let rule = Path::rectangle(
            Point::new(0.0, (bounds.height - 1.5).max(0.0)),
            Size::new(bounds.width, 1.5),
        );
        frame.fill(&rule, line_grad);
        vec![frame.into_geometry()]
    }
}
