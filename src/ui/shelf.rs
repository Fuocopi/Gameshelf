use crate::i18n;
use crate::icons;
use crate::model::{CoverFraming, CoverOutlineStyle, DetailsTab, ShelfFocus};
use crate::state::{GameshelfApp, Message};
use crate::ui::default_art;
use crate::theme::{self, GradientProgressBar};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{mouse, renderer, Clipboard, Shell, Widget};
use iced::event::{self, Event};
use iced::widget::{button, canvas, column, container, image, row, stack, svg, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Rectangle, Shadow, Size, Vector};

struct RibbonItem<'a, Message> {
    element: Element<'a, Message>,
    x_offset: f32,
    w: f32,
    h: f32,
    z_priority: f32,
}

struct CarouselRibbon<'a, Message> {
    items: Vec<RibbonItem<'a, Message>>,
    max_height: f32,
}

impl<'a, Message> CarouselRibbon<'a, Message> {
    fn new(items: Vec<RibbonItem<'a, Message>>, max_height: f32) -> Self {
        Self { items, max_height }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for CarouselRibbon<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|i| Tree::new(&i.element)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let elements: Vec<&Element<'a, Message>> = self.items.iter().map(|i| &i.element).collect();
        tree.diff_children(&elements);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.max_height))
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.resolve(Length::Fill, Length::Fixed(self.max_height), Size::new(1280.0, self.max_height));
        let cx = size.width * 0.5;
        let cy = size.height * 0.5;

        let nodes = self
            .items
            .iter()
            .zip(tree.children.iter_mut())
            .map(|(item, child_tree)| {
                let child_limits = layout::Limits::new(Size::ZERO, Size::new(item.w, item.h));
                let mut node = item.element.as_widget().layout(child_tree, renderer, &child_limits);
                let x = cx + item.x_offset - item.w * 0.5;
                let y = cy - item.h * 0.5;
                node.move_to_mut(iced::Point::new(x, y));
                node
            })
            .collect();

        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((item, child_tree), child_layout) in self
            .items
            .iter()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.element
                .as_widget()
                .operate(child_tree, child_layout, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by(|&a, &b| {
            self.items[b]
                .z_priority
                .partial_cmp(&self.items[a].z_priority)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let children_layouts: Vec<Layout<'_>> = layout.children().collect();
        for idx in order {
            let status = self.items[idx].element.as_widget_mut().on_event(
                &mut tree.children[idx],
                event.clone(),
                children_layouts[idx],
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if status == event::Status::Captured {
                return event::Status::Captured;
            }
        }
        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by(|&a, &b| {
            self.items[b]
                .z_priority
                .partial_cmp(&self.items[a].z_priority)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let children_layouts: Vec<Layout<'_>> = layout.children().collect();
        for idx in order {
            let interaction = self.items[idx].element.as_widget().mouse_interaction(
                &tree.children[idx],
                children_layouts[idx],
                cursor,
                viewport,
                renderer,
            );
            if interaction != mouse::Interaction::None {
                return interaction;
            }
        }
        mouse::Interaction::None
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(bounds_clip) = layout.bounds().intersection(viewport) else {
            return;
        };
        // Draw back-to-front (outer cards first, center focused tile last on top)
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by(|&a, &b| {
            self.items[a]
                .z_priority
                .partial_cmp(&self.items[b].z_priority)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let children_layouts: Vec<Layout<'_>> = layout.children().collect();
        for idx in order {
            self.items[idx].element.as_widget().draw(
                &tree.children[idx],
                renderer,
                theme,
                style,
                children_layouts[idx],
                cursor,
                &bounds_clip,
            );
        }
    }
}

impl<'a, Message: 'a> From<CarouselRibbon<'a, Message>> for Element<'a, Message> {
    fn from(ribbon: CarouselRibbon<'a, Message>) -> Self {
        Element::new(ribbon)
    }
}

pub fn view(app: &GameshelfApp) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let Some(shelf) = app.shelves.get(app.active_shelf_idx) else {
        return container(
            text(i18n::t(lang, "No games found", "Nessun gioco trovato"))
                .size(20)
                .font(theme::font_semibold()),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    };

    if shelf.games.is_empty() {
        let msg = if shelf.is_new_games {
            i18n::t(
                lang,
                "No uninstalled owned games found. Connect Steam or Epic in Settings.",
                "Nessun gioco non installato trovato. Collega Steam o Epic nelle Impostazioni.",
            )
        } else {
            i18n::t(
                lang,
                "No games match the current filter on this shelf.",
                "Nessun gioco corrisponde al filtro attivo su questo scaffale.",
            )
        };
        return container(
            column![
                text(msg).size(17).color(theme::TEXT_MUTED),
                button(text(i18n::t(lang, "Open Settings", "Apri Impostazioni")).size(14))
                    .padding([10, 20])
                    .style(move |_, _| theme::peer_pill_button(true, false, preset))
                    .on_press(Message::SelectTool(crate::model::StudioTab::Settings)),
            ]
            .spacing(16)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }

    let total = shelf.games.len();
    let sel_idx = app.selected_game_idx.min(total - 1);
    let selected_game = &shelf.games[sel_idx];

    // Cover sizing: +20% larger on screen while preserving 1:1 decoded aspect ratio
    let size_mult = app.config.appearance.cover_size as f32 / 100.0;
    let old_base_h = (app.window_size.width * 0.28)
        .min(app.window_size.height * 0.35)
        .min(350.0)
        .max(210.0)
        * size_mult;
    let target_ratio = ((app.config.appearance.aspect as f32 / 100.0) / 1.10).clamp(0.52, 1.15);
    let base_h = (old_base_h * 1.05 * 1.10 * 1.20)
        .min(app.window_size.height * 0.455)
        .min(455.0);
    let base_w = base_h * target_ratio;
    let focus_mult = (app.config.appearance.focus_scale as f32 / 100.0).clamp(1.05, 1.45);
    let side_scale = 0.88_f32;
    let gap = (app.config.appearance.spacing as f32 * 1.12).max(24.0);
    let radius = app.config.appearance.radius as f32;

    // Continuous eased distance for silky smooth 360 Hz ribbon slide + scale
    let anim_delta = (app.carousel_visual_pos - sel_idx as f32).clamp(-1.5, 1.5);
    let stride = base_w * side_scale + gap;
    let extra_center_clearance = base_w * (focus_mult - side_scale) * 0.56;

    let ribbon_h = (base_h * focus_mult + 36.0).ceil();
    let max_offset = (((app.window_size.width * 0.5) / stride.max(1.0)).ceil() as isize + 1).clamp(3, 8);
    let ach_summary = app.active_achievements.as_ref()
        .filter(|_| app.achievements_match(&selected_game.id));

    let mut ribbon_items: Vec<RibbonItem<'_, Message>> =
        Vec::with_capacity((max_offset * 2 + 1) as usize);
    for offset in -max_offset..=max_offset {
        // Strict linear shelf: index 0 (last played by default) starts centered with nothing on the left
        let pos = sel_idx as isize + offset;
        if pos < 0 || (pos as usize) >= total {
            continue;
        }
        let g_idx = pos as usize;

        let g = &shelf.games[g_idx];
        let rel = offset as f32 - anim_delta;
        let abs_rel = rel.abs();
        let is_center = abs_rel < 0.35 && offset == 0;

        let scale = if abs_rel < 1.0 {
            side_scale + (focus_mult - side_scale) * (1.0 - abs_rel)
        } else if abs_rel < 2.0 {
            0.80 + (side_scale - 0.80) * (2.0 - abs_rel)
        } else {
            0.76
        };

        let w = base_w * scale;
        let h = base_h * scale;
        let spread_push = if abs_rel > 0.01 {
            rel.signum() * extra_center_clearance * abs_rel.min(1.0)
        } else {
            0.0
        };
        let base_x_offset = rel * stride + spread_push;

        let card_radius = radius + (1.0 - abs_rel.min(1.0)) * 3.0;
        let framing = app
            .config
            .ui
            .cover_frames
            .get(&g.id)
            .copied()
            .unwrap_or_default();
        let fit = match framing {
            CoverFraming::Contain => ContentFit::Contain,
            CoverFraming::Cover | CoverFraming::Top => ContentFit::Fill,
        };

        let desaturated = !g.installed;
        let has_img = app.cover_handles.contains_key(&(g.id.clone(), desaturated));
        let cover_opacity: f32 = if abs_rel < 1.0 {
            0.73 + 0.27 * (1.0 - abs_rel)
        } else if abs_rel < 2.0 {
            0.60 + 0.13 * (2.0 - abs_rel)
        } else {
            (0.46 - (abs_rel - 2.0) * 0.06).clamp(0.26, 0.46)
        };

        let cover_el: Element<'_, Message> =
            if let Some(handle) = app.cover_handles.get(&(g.id.clone(), desaturated)) {
                let img = image(handle.clone())
                    .width(w)
                    .height(h)
                    .content_fit(fit)
                    .opacity(cover_opacity);
                if desaturated {
                    let badge = container(svg(icons::download_icon()).width(26).height(26))
                        .width(48)
                        .height(48)
                        .center_x(48)
                        .center_y(48)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                0.11, 0.09, 0.14, 0.88,
                            ))),
                            border: Border {
                                radius: 999.0.into(),
                                width: 1.5,
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.35),
                            },
                            ..Default::default()
                        });
                    stack![
                        img,
                        container(badge).width(w).height(h).center_x(w).center_y(h)
                    ]
                    .into()
                } else {
                    img.into()
                }
            } else if (g.cover_path.is_some()
                && !app.failed_covers.contains(&(g.id.clone(), desaturated)))
                || app.loading_covers.contains(&(g.id.clone(), desaturated))
            {
                // Local cover exists or is currently decoding: keep a quiet dark frame so D1 never flashes
                container(Space::new(w, h))
                    .width(w)
                    .height(h)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            0.071, 0.055, 0.098, cover_opacity,
                        ))),
                        border: Border {
                            radius: card_radius.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
            } else {
                let g_pal = default_art::resolve_palette(app, g);
                default_art::cover_view(g, g_pal, lang, w, h, card_radius, cover_opacity, false)
            };

        let center_focused = is_center && app.shelf_focus == ShelfFocus::Cover;
        let focus_t = (1.0 - abs_rel.min(1.0)).powf(1.2);
        let outline_style = app.config.appearance.outline_style;

        let collar: f32 = match outline_style {
            CoverOutlineStyle::LiquidGlassBezel => 2.0 + focus_t * 2.0,
            CoverOutlineStyle::BoxshelfOffsetRim => {
                if focus_t > 0.2 {
                    5.0 * focus_t
                } else {
                    0.0
                }
            }
        };

        let total_inner_w = w;
        let x_offset = base_x_offset;

        // Match rendered container corner radius 1:1 with pre-rounded bitmap radius so corners never bleed
        let inner_radius = (radius * (w / 280.0)).clamp(4.0, w * 0.42);
        let inner_card: Element<'_, Message> = container(cover_el)
            .width(w)
            .height(h)
            .style(move |_| container::Style {
                background: Some(Background::Color(if has_img {
                    Color::from_rgb(0.075, 0.059, 0.102)
                } else {
                    Color::from_rgb(0.11, 0.09, 0.14)
                })),
                border: Border {
                    radius: inner_radius.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                // Cast drop shadow from the opaque rounded inner card (never from a transparent outer frame)
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.28 + 0.36 * focus_t),
                    offset: Vector::new(0.0, 8.0 + 10.0 * focus_t),
                    blur_radius: 14.0 + 18.0 * focus_t,
                },
                ..Default::default()
            })
            .into();

        let framed = container(inner_card)
            .padding(collar)
            .width(total_inner_w + collar * 2.0)
            .height(h + collar * 2.0)
            .style(move |_| match outline_style {
                // O2 — Apple Liquid Glass Specular Bezel (outer rim only; opaque inner_card prevents corner bleed)
                CoverOutlineStyle::LiquidGlassBezel => container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.96,
                        0.93,
                        1.0,
                        0.03 + focus_t * if center_focused { 0.14 } else { 0.07 },
                    ))),
                    border: Border {
                        radius: (inner_radius + collar).into(),
                        width: 1.0 + focus_t * 0.5,
                        color: Color::from_rgba(
                            0.88 + (pal.accent_bright.r - 0.88) * focus_t,
                            0.84 + (pal.accent_bright.g - 0.84) * focus_t,
                            0.96 + (pal.accent_bright.b - 0.96) * focus_t,
                            0.14 + focus_t * if center_focused { 0.62 } else { 0.34 },
                        ),
                    },
                    shadow: Shadow::default(),
                    ..Default::default()
                },
                // O1 — Boxshelf Floating Offset Rim (no shadow on transparent container -> zero dark band artifacts)
                CoverOutlineStyle::BoxshelfOffsetRim => container::Style {
                    background: None,
                    border: Border {
                        radius: (inner_radius + collar).into(),
                        width: if focus_t > 0.25 { 2.2 * focus_t } else { 0.0 },
                        color: if focus_t > 0.25 {
                            Color::from_rgba(
                                0.92,
                                0.86,
                                1.0,
                                (if center_focused { 0.96 } else { 0.55 }) * focus_t,
                            )
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    shadow: Shadow::default(),
                    ..Default::default()
                },
            });

        let msg = if is_center {
            Message::LaunchSelected
        } else {
            Message::SelectGame(g_idx)
        };

        let btn = button(framed)
            .padding(0)
            .style(|_, _| button::Style {
                background: None,
                ..Default::default()
            })
            .on_press(msg);

        ribbon_items.push(RibbonItem {
            element: btn.into(),
            x_offset,
            w: total_inner_w + collar * 2.0,
            h: h + collar * 2.0,
            z_priority: 10.0 - abs_rel,
        });
    }

    let carousel: Element<'_, Message> = CarouselRibbon::new(ribbon_items, ribbon_h).into();

    let title_size = (app
        .window_size
        .width
        .min(app.window_size.height * (16.0 / 9.0))
        * 0.021)
        .clamp(24.0, 35.0)
        * (app.config.appearance.title_scale as f32 / 100.0);
    let source_upper = i18n::source_label(lang, selected_game.source).to_ascii_uppercase();
    let eyebrow_detail = selected_game
        .info
        .genres
        .as_deref()
        .and_then(|g| g.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|g| format!("{source_upper}  ·  {}", i18n::translate_genres(lang, g).to_ascii_uppercase()))
        .or_else(|| {
            selected_game
                .info
                .release
                .as_deref()
                .map(|r| format!("{source_upper}  ·  {}", i18n::format_date(lang, r).to_ascii_uppercase()))
        })
        .unwrap_or_else(|| {
            format!(
                "{source_upper}  ·  {}",
                crate::providers::status_text(selected_game,lang).to_uppercase()
            )
        });

    let eyebrow_detail=if crate::providers::evidence(selected_game)==crate::provider_core::Evidence::MissingPath {
        crate::providers::status_text(selected_game,lang).to_uppercase()
    }else{eyebrow_detail};

    let title_stack = column![
        text(eyebrow_detail)
            .size(11.5)
            .font(theme::font_bold())
            .color(Color::from_rgba(
                pal.accent_bright.r,
                pal.accent_bright.g,
                pal.accent_bright.b,
                0.88,
            )),
        text(&selected_game.title)
            .size(title_size)
            .font(theme::font_bold())
            .color(theme::TEXT_PRIMARY)
            .align_x(Alignment::Center),
    ]
    .spacing(4)
    .align_x(Alignment::Center);

    // P1 Unified Liquid Glass Dock: Details (left) | Achievements (right), zero vertical shift
    let show_ach_strip = if shelf.is_new_games {
        true
    } else if let Some(sum) = ach_summary {
        sum.total > 0
    } else {
        false
    };

    let ach_anim = app.pill_ach_anim.clamp(0.0, 1.0);
    let det_anim = app.pill_det_anim.clamp(0.0, 1.0);

    let det_icon_hex = theme::color_to_hex(lerp_color(
        Color::from_rgb(0.92, 0.89, 0.97),
        Color::from_rgb(0.11, 0.06, 0.16),
        det_anim,
    ));
    let details_btn = button(
        row![
            svg(icons::info_icon(&det_icon_hex)).width(17).height(17),
            text(i18n::t(lang, "Details", "Dettagli"))
                .size(18.5)
                .font(theme::font_bold()),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([9, 22])
    .style(move |_, status| {
        let hovered = matches!(status, iced::widget::button::Status::Hovered);
        p1_dock_segment_style(det_anim.max(if hovered { 0.45 } else { 0.0 }), preset)
    })
    .on_press(Message::OpenDetails(DetailsTab::Info));

    let mut dock_row = row![details_btn].spacing(6).align_y(Alignment::Center);

    if show_ach_strip {
        let divider = container(Space::with_width(1).height(22)).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.16))),
            ..Default::default()
        });
        let ach_icon_hex = theme::color_to_hex(lerp_color(
            pal.accent_bright,
            Color::from_rgb(0.11, 0.06, 0.16),
            ach_anim,
        ));
        let count_color = lerp_color(pal.accent_bright, Color::from_rgb(0.28, 0.16, 0.42), ach_anim);

        let ach_inner: Element<'_, Message> = if shelf.is_new_games {
            row![
                svg(icons::trophy_icon(&ach_icon_hex)).width(17).height(17),
                text(i18n::t(lang, "Achievements", "Obiettivi"))
                    .size(18.5)
                    .font(theme::font_bold()),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else if let Some(sum) = ach_summary {
            let ratio = if sum.total > 0 {
                sum.unlocked as f32 / sum.total as f32
            } else {
                0.0
            };
            row![
                svg(icons::trophy_icon(&ach_icon_hex)).width(17).height(17),
                text(i18n::t(lang, "Achievements", "Obiettivi"))
                    .size(18.5)
                    .font(theme::font_bold()),
                text(format!("{} / {}", sum.unlocked, sum.total))
                    .size(17.0)
                    .font(theme::font_bold())
                    .color(count_color),
                canvas(GradientProgressBar { ratio, height: 6.5 })
                    .width(78)
                    .height(10),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                svg(icons::trophy_icon(&ach_icon_hex)).width(17).height(17),
                text(i18n::t(lang, "Achievements", "Obiettivi"))
                    .size(18.5)
                    .font(theme::font_bold()),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };

        let ach_btn = button(ach_inner)
            .padding([9, 22])
            .style(move |_, status| {
                let hovered = matches!(status, iced::widget::button::Status::Hovered);
                p1_dock_segment_style(ach_anim.max(if hovered { 0.45 } else { 0.0 }), preset)
            })
            .on_press(Message::OpenDetails(DetailsTab::Achievements));

        dock_row = dock_row.push(divider).push(ach_btn);
    }

    let dock_capsule = container(dock_row)
        .padding([5, 6])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.141, 0.106, 0.200, 0.84))),
            border: Border {
                radius: 999.0.into(),
                width: 1.2,
                color: Color::from_rgba(
                    pal.accent_bright.r,
                    pal.accent_bright.g,
                    pal.accent_bright.b,
                    0.28,
                ),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 22.0,
            },
            ..Default::default()
        });

    let title_h = (title_size * 1.32 + 20.0).ceil();
    let title_box = container(title_stack)
        .height(Length::Fixed(title_h))
        .center_y(title_h);
    let actions_box = container(dock_capsule)
        .height(Length::Fixed(58.0))
        .center_y(58.0);

    column![
        Space::with_height(Length::FillPortion(2)),
        carousel,
        Space::with_height(10),
        title_box,
        Space::with_height(12),
        actions_box,
        Space::with_height(Length::FillPortion(4)),
    ]
    .spacing(2)
    .align_x(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

fn p1_dock_segment_style(focus_t: f32, preset: crate::model::AccentPreset) -> button::Style {
    let t = focus_t.clamp(0.0, 1.0);
    let pal = theme::palette(preset);
    let bg = if t > 0.02 {
        Some(Background::Color(Color::from_rgba(
            0.961 * t + pal.accent.r * (1.0 - t) * 0.25,
            0.937 * t + pal.accent.g * (1.0 - t) * 0.25,
            0.980 * t + pal.accent.b * (1.0 - t) * 0.25,
            0.96 * t,
        )))
    } else {
        None
    };
    let text_color = lerp_color(
        Color::from_rgb(0.93, 0.90, 0.97),
        Color::from_rgb(0.11, 0.06, 0.16),
        t,
    );
    button::Style {
        background: bg,
        text_color,
        border: Border {
            radius: 999.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        shadow: if t > 0.25 {
            Shadow {
                color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.24 * t),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            }
        } else {
            Shadow::default()
        },
    }
}
