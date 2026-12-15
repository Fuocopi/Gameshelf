use crate::i18n;
use crate::model::{Game, GamePalette, Lang};
use crate::scanners::emulators;
use crate::state::{GameshelfApp, Message};
use crate::theme;
use iced::widget::canvas::{self, gradient, Fill, Frame, Geometry, Gradient, Path, Program, Stroke};
use iced::widget::{column, container, row, stack, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Size};

fn rgb_color(rgb: [u8; 3], alpha: f32) -> Color {
    Color::from_rgba(
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
        alpha,
    )
}

fn mix_color(a: Color, b: Color, t: f32, alpha: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        alpha,
    )
}

/// Extract a crisp 1-3 character collector monogram from a game title
/// (e.g. `"osu!" -> "O!"`, `"Genshin Impact" -> "GI"`, `"The Legend of Zelda: Tears of the Kingdom" -> "Z"`).
pub fn game_monogram(title: &str) -> String {
    let low = title.to_ascii_lowercase();
    if low.starts_with("osu!") {
        return "O!".to_string();
    }
    if low.contains("zelda") {
        return "Z".to_string();
    }
    let skip = ["the", "of", "a", "an", "and", "to", "in", "for", "edition", "remastered"];
    let words: Vec<&str> = title
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '!')
        .filter(|w| !w.is_empty() && !skip.contains(&w.to_ascii_lowercase().as_str()))
        .collect();
    if words.len() >= 2 {
        let mut out = String::new();
        for w in words.iter().take(2) {
            if let Some(ch) = w.chars().next() {
                out.push(ch.to_ascii_uppercase());
            }
        }
        return out;
    }
    if let Some(first) = words
        .first()
        .copied()
        .or_else(|| title.split_whitespace().next())
    {
        let mut out = String::new();
        for ch in first.chars().take(2) {
            out.push(ch.to_ascii_uppercase());
        }
        if !out.is_empty() {
            return out;
        }
    }
    "G".to_string()
}

pub fn platform_label(game: &Game, lang: Lang) -> String {
    if game.shelf_id == "pc" {
        return i18n::t(lang, "PC STANDALONE", "PC").to_string();
    }
    for (id, name) in emulators::ALL_CONSOLE_SHELVES {
        if *id == game.shelf_id {
            return (*name).to_ascii_uppercase();
        }
    }
    i18n::source_label(lang, game.source).to_ascii_uppercase()
}

pub fn resolve_palette(app: &GameshelfApp, game: &Game) -> GamePalette {
    if let Some(cached) = app.game_meta_cache.get(&game.id) {
        if let Some(pal) = cached.palette {
            return pal;
        }
    }
    crate::media::deterministic_game_palette(&game.title, &game.shelf_id)
}

struct D1CoverBgCanvas {
    palette: GamePalette,
    monogram: String,
    compact: bool,
    opacity: f32,
}

impl Program<Message> for D1CoverBgCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let c1 = rgb_color(self.palette.primary, 1.0);
        let c2 = rgb_color(self.palette.highlight, 1.0);
        let night_top = Color::from_rgb(0.086, 0.063, 0.141);
        let night_mid = Color::from_rgb(0.055, 0.039, 0.090);
        let night_tint = mix_color(night_mid, c1, 0.24, 1.0);

        let bg_grad = Gradient::Linear(
            gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w, h))
                .add_stop(0.0, Color { a: self.opacity, ..night_top })
                .add_stop(0.62, Color { a: self.opacity, ..night_mid })
                .add_stop(1.0, Color { a: self.opacity, ..night_tint }),
        );
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg_grad);

        // Soft corner glow bloom in bottom-right
        frame.fill(
            &Path::circle(Point::new(w * 0.85, h * 0.85), w * 0.65),
            Fill::from(Color::from_rgba(c1.r, c1.g, c1.b, 0.12 * self.opacity)),
        );

        // Left vertical Collector Spine stripe
        let spine_w = if self.compact {
            (w * 0.09).clamp(4.0, 6.0)
        } else {
            (w * 0.045).clamp(6.0, 11.0)
        };
        let spine_grad = Gradient::Linear(
            gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, h))
                .add_stop(0.0, Color { a: self.opacity, ..c1 })
                .add_stop(1.0, Color { a: self.opacity, ..c2 }),
        );
        frame.fill_rectangle(Point::ORIGIN, Size::new(spine_w, h), spine_grad);

        // Oversized subtle watermark monogram
        let mono_sz = if self.compact { h * 0.56 } else { w * 0.66 };
        let mono_pos = if self.compact {
            Point::new(w * 0.54, h * 0.52)
        } else {
            Point::new(w * 0.72, h * 0.30)
        };
        frame.fill_text(canvas::Text {
            content: self.monogram.clone(),
            position: mono_pos,
            color: Color::from_rgba(
                c1.r,
                c1.g,
                c1.b,
                (if self.compact { 0.86 } else { 0.095 }) * self.opacity,
            ),
            size: mono_sz.into(),
            font: theme::font_bold(),
            horizontal_alignment: iced::alignment::Horizontal::Center,
            vertical_alignment: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        });

        vec![frame.into_geometry()]
    }
}

/// D1 · Editorial Collector Spine default 2:3 cover card.
pub fn cover_view<'a>(
    game: &'a Game,
    palette: GamePalette,
    lang: Lang,
    w: f32,
    h: f32,
    radius: f32,
    opacity: f32,
    compact: bool,
) -> Element<'a, Message> {
    let mono = game_monogram(&game.title);
    let bg = canvas::Canvas::new(D1CoverBgCanvas {
        palette,
        monogram: mono,
        compact,
        opacity,
    })
    .width(w)
    .height(h);

    if compact {
        return container(bg)
            .width(w)
            .height(h)
            .clip(true)
            .style(move |_| container::Style {
                border: Border {
                    radius: radius.into(),
                    width: 1.0,
                    color: rgb_color(palette.primary, 0.35),
                },
                ..Default::default()
            })
            .into();
    }

    let c1 = rgb_color(palette.primary, opacity);
    let c2 = rgb_color(palette.highlight, opacity);
    let plat = platform_label(game, lang);
    let year_str = game
        .info
        .year
        .clone()
        .or_else(|| game.info.release.as_ref().and_then(|r| extract_year(r)))
        .unwrap_or_default();

    let scale = (w / 220.0).clamp(0.72, 1.35);
    let pad_l = (20.0 * scale).round() as u16;
    let pad_r = (14.0 * scale).round() as u16;
    let pad_y = (14.0 * scale).round() as u16;

    let top_row = row![
        container(
            text(plat)
                .size((9.5 * scale).clamp(8.5, 12.0))
                .font(theme::font_bold())
                .color(c2),
        )
        .padding([3, 7])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.07))),
            border: Border {
                radius: 5.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            },
            ..Default::default()
        }),
        Space::with_width(Length::Fill),
        text(year_str)
            .size((10.5 * scale).clamp(9.0, 13.0))
            .font(theme::font_bold())
            .color(Color::from_rgba(1.0, 1.0, 1.0, 0.62 * opacity)),
    ]
    .align_y(Alignment::Center);

    let title_sz = if game.title.len() > 26 {
        (16.0 * scale).clamp(13.0, 22.0)
    } else {
        (20.0 * scale).clamp(15.0, 27.0)
    };
    let rule = container(Space::with_width((30.0 * scale).round()).height(3.0)).style(move |_| {
        container::Style {
            background: Some(Background::Color(c1)),
            border: Border {
                radius: 2.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    });

    let mut mid_col = column![
        rule,
        text(&game.title)
            .size(title_sz)
            .line_height(1.12)
            .font(theme::font_bold())
            .color(Color::from_rgba(1.0, 1.0, 1.0, opacity)),
    ]
    .spacing((6.0 * scale).round());

    if let Some(dev) = game.info.dev.as_deref().or(game.info.pub_name.as_deref()) {
        if !dev.trim().is_empty() {
            mid_col = mid_col.push(
                text(truncate_chars(dev.trim(), 28))
                    .size((11.0 * scale).clamp(9.5, 13.5))
                    .font(theme::font_semibold())
                    .color(c2),
            );
        }
    }

    if let Some(ov) = game.info.overview.as_deref() {
        let snippet = truncate_chars(ov.trim(), if w >= 200.0 { 110 } else { 70 });
        if !snippet.is_empty() && h >= 210.0 {
            mid_col = mid_col.push(
                text(snippet)
                    .size((10.0 * scale).clamp(8.5, 12.0))
                    .line_height(1.38)
                    .color(Color::from_rgba(0.95, 0.94, 0.98, 0.68 * opacity)),
            );
        }
    }

    let genre_list: Vec<String> = game
        .info
        .genres
        .as_deref()
        .unwrap_or("")
        .split([';', ',', '/'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(3)
        .map(|s| truncate_chars(s, 14))
        .collect();

    let mut foot_row = row![].spacing(5);
    for g_tag in genre_list {
        foot_row = foot_row.push(
            container(
                text(g_tag)
                    .size((9.0 * scale).clamp(8.0, 11.0))
                    .font(theme::font_semibold())
                    .color(Color::from_rgba(1.0, 1.0, 1.0, 0.80 * opacity)),
            )
            .padding([2, 6])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.06))),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    let mut content = column![top_row, Space::with_height(Length::Fill), mid_col].spacing(8);
    if game.info.genres.is_some() {
        content = content.push(
            container(foot_row)
                .width(Length::Fill)
                .padding(iced::Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .style(|_| container::Style {
                    border: Border {
                        width: 0.0,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }

    let padded = container(content)
        .width(w)
        .height(h)
        .padding(iced::Padding {
            top: pad_y as f32,
            right: pad_r as f32,
            bottom: pad_y as f32,
            left: pad_l as f32,
        });

    container(stack![bg, padded])
        .width(w)
        .height(h)
        .clip(true)
        .style(move |_| container::Style {
            border: Border {
                radius: radius.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.12 * opacity),
            },
            ..Default::default()
        })
        .into()
}

struct D1WallpaperBgCanvas {
    palette: GamePalette,
    monogram: String,
}

impl Program<Message> for D1WallpaperBgCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let c1 = rgb_color(self.palette.primary, 1.0);
        let c2 = rgb_color(self.palette.highlight, 1.0);

        let bg_grad = Gradient::Linear(
            gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w, h))
                .add_stop(0.0, Color::from_rgb(0.071, 0.051, 0.114))
                .add_stop(0.55, Color::from_rgb(0.098, 0.071, 0.161))
                .add_stop(1.0, Color::from_rgb(0.055, 0.039, 0.086)),
        );
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg_grad);

        // Soft layered radial tint circles (c1 upper-right, c2 lower-left)
        for (radius_mul, alpha) in [(0.38f32, 0.07f32), (0.26, 0.10), (0.16, 0.12)] {
            frame.fill(
                &Path::circle(Point::new(w * 0.80, h * 0.28), w * radius_mul),
                Fill::from(Color::from_rgba(c1.r, c1.g, c1.b, alpha)),
            );
        }
        for (radius_mul, alpha) in [(0.34f32, 0.05f32), (0.20, 0.07)] {
            frame.fill(
                &Path::circle(Point::new(w * 0.20, h * 0.86), w * radius_mul),
                Fill::from(Color::from_rgba(c2.r, c2.g, c2.b, alpha)),
            );
        }

        // Angled collector ribbon band on right edge
        let ribbon = Path::new(|b| {
            b.move_to(Point::new(w * 0.74, 0.0));
            b.line_to(Point::new(w * 0.96, 0.0));
            b.line_to(Point::new(w * 0.84, h));
            b.line_to(Point::new(w * 0.62, h));
            b.close();
        });
        let rib_grad = Gradient::Linear(
            gradient::Linear::new(Point::new(w * 0.74, 0.0), Point::new(w * 0.62, h))
                .add_stop(0.0, Color::from_rgba(c1.r, c1.g, c1.b, 0.18))
                .add_stop(1.0, Color::from_rgba(c2.r, c2.g, c2.b, 0.05)),
        );
        frame.fill(&ribbon, rib_grad);

        let edge = Path::line(Point::new(w * 0.74, 0.0), Point::new(w * 0.62, h));
        frame.stroke(
            &edge,
            Stroke::default()
                .with_width(2.0)
                .with_color(Color::from_rgba(c1.r, c1.g, c1.b, 0.42)),
        );

        // Giant watermark monogram in bottom-right
        frame.fill_text(canvas::Text {
            content: self.monogram.clone(),
            position: Point::new(w * 0.80, h * 0.62),
            color: Color::from_rgba(c1.r, c1.g, c1.b, 0.085),
            size: (h * 0.58).clamp(90.0, 420.0).into(),
            font: theme::font_bold(),
            horizontal_alignment: iced::alignment::Horizontal::Center,
            vertical_alignment: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        });

        vec![frame.into_geometry()]
    }
}

/// D1 · Editorial Collector Spine default 16:9 wallpaper.
/// Places metadata cleanly in the upper-left open region so it remains readable above the carousel.
pub fn wallpaper_view<'a>(
    game: &'a Game,
    palette: GamePalette,
    lang: Lang,
    compact_hero: bool,
) -> Element<'a, Message> {
    let mono = game_monogram(&game.title);
    let bg = canvas::Canvas::new(D1WallpaperBgCanvas { palette, monogram: mono })
        .width(Length::Fill)
        .height(Length::Fill);

    if compact_hero {
        return bg.into();
    }

    let c2 = rgb_color(palette.highlight, 1.0);
    let mut kicker_parts = vec![platform_label(game, lang)];
    if let Some(y) = game
        .info
        .year
        .clone()
        .or_else(|| game.info.release.as_ref().and_then(|r| extract_year(r)))
    {
        kicker_parts.push(y);
    }
    if let Some(dev) = game.info.dev.as_deref().or(game.info.pub_name.as_deref()) {
        if !dev.trim().is_empty() {
            kicker_parts.push(truncate_chars(dev.trim(), 30));
        }
    }

    let mut text_col = column![
        text(kicker_parts.join(" · "))
            .size(12.5)
            .font(theme::font_bold())
            .color(c2),
        text(&game.title)
            .size(34)
            .line_height(1.1)
            .font(theme::font_bold())
            .color(Color::from_rgba(1.0, 1.0, 1.0, 0.94)),
    ]
    .spacing(8);

    if let Some(ov) = game.info.overview.as_deref() {
        let clip = truncate_chars(ov.trim(), 220);
        if !clip.is_empty() {
            text_col = text_col.push(
                text(clip)
                    .size(14.5)
                    .line_height(1.45)
                    .color(Color::from_rgba(0.95, 0.94, 0.98, 0.72)),
            );
        }
    }

    if let Some(genres) = game.info.genres.as_deref() {
        let mut chips = row![].spacing(8);
        for g_tag in genres
            .split([';', ',', '/'])
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .take(4)
        {
            chips = chips.push(
                container(
                    text(g_tag.to_string())
                        .size(11.5)
                        .font(theme::font_semibold())
                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.85)),
                )
                .padding([4, 10])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.06, 0.04, 0.09, 0.65))),
                    border: Border {
                        radius: 6.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                    },
                    ..Default::default()
                }),
            );
        }
        text_col = text_col.push(chips);
    }

    let editorial_block = container(container(text_col).max_width(620))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: 96.0,
            right: 54.0,
            bottom: 36.0,
            left: 56.0,
        });

    stack![bg, editorial_block]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn extract_year(s: &str) -> Option<String> {
    s.split(|c: char| !c.is_ascii_digit())
        .find(|tok| tok.len() == 4)
        .map(|t| t.to_string())
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
