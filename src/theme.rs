use crate::model::{AccentPreset, ThemePreset};
use iced::mouse;
use iced::widget::canvas::{self, gradient, Frame, Geometry, Path};
use iced::widget::{button, container, scrollable, slider, text_input};
use iced::{Background, Border, Color, Point, Rectangle, Renderer, Shadow, Theme, Vector};

pub const BG_NIGHT: Color = Color::from_rgb(0.075, 0.067, 0.086); // #131116
pub const PANEL_DARK: Color = Color::from_rgb(0.118, 0.098, 0.141); // #1e1924
pub const PANEL_SURFACE: Color = Color::from_rgb(0.145, 0.125, 0.165); // #25202a
pub const CARD_SURFACE: Color = Color::from_rgb(0.184, 0.157, 0.216); // #2f2837
pub const CARD_HOVER: Color = Color::from_rgb(0.243, 0.200, 0.290); // #3e334a
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.961, 0.937, 0.980); // #f5effa
pub const TEXT_MUTED: Color = Color::from_rgb(0.710, 0.663, 0.749); // #b5a9bf
pub const MINT_PROGRESS: Color = Color::from_rgb(0.663, 0.863, 0.800); // #a9dccc
pub const HELP_RED: Color = Color::from_rgb(0.84, 0.42, 0.46); // muted red accent for Help/Warn

pub fn font_regular() -> iced::Font {
    iced::Font::with_name("Segoe UI")
}

pub fn font_semibold() -> iced::Font {
    iced::Font {
        weight: iced::font::Weight::Semibold,
        ..iced::Font::with_name("Segoe UI")
    }
}

pub fn font_bold() -> iced::Font {
    iced::Font {
        weight: iced::font::Weight::Bold,
        ..iced::Font::with_name("Segoe UI")
    }
}

pub fn font_italic() -> iced::Font {
    iced::Font {
        style: iced::font::Style::Italic,
        ..iced::Font::with_name("Segoe UI")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Color,
    pub accent_bright: Color,
    pub pill_fill: Color,
    pub bar_fill: Color,
    pub glow: Color,
}

pub fn palette(preset: AccentPreset) -> Palette {
    match preset {
        AccentPreset::Lavender => Palette {
            accent: Color::from_rgb(0.714, 0.604, 0.796),        // #b69acb
            accent_bright: Color::from_rgb(0.847, 0.737, 0.969), // #d8bcf7
            pill_fill: Color::from_rgb(0.322, 0.251, 0.388),     // #524063
            bar_fill: Color::from_rgba(0.243, 0.192, 0.306, 0.86),
            glow: Color::from_rgba(0.714, 0.604, 0.796, 0.26),
        },
        AccentPreset::Violet => Palette {
            accent: Color::from_rgb(0.580, 0.447, 0.851),
            accent_bright: Color::from_rgb(0.761, 0.659, 0.988),
            pill_fill: Color::from_rgb(0.275, 0.204, 0.420),
            bar_fill: Color::from_rgba(0.212, 0.161, 0.337, 0.88),
            glow: Color::from_rgba(0.580, 0.447, 0.851, 0.28),
        },
        AccentPreset::Rose => Palette {
            accent: Color::from_rgb(0.788, 0.565, 0.725),
            accent_bright: Color::from_rgb(0.941, 0.757, 0.886),
            pill_fill: Color::from_rgb(0.365, 0.235, 0.329),
            bar_fill: Color::from_rgba(0.278, 0.180, 0.255, 0.88),
            glow: Color::from_rgba(0.788, 0.565, 0.725, 0.26),
        },
        AccentPreset::Mint => Palette {
            accent: Color::from_rgb(0.663, 0.863, 0.800),
            accent_bright: Color::from_rgb(0.820, 0.949, 0.906),
            pill_fill: Color::from_rgb(0.220, 0.341, 0.314),
            bar_fill: Color::from_rgba(0.169, 0.259, 0.239, 0.88),
            glow: Color::from_rgba(0.663, 0.863, 0.800, 0.24),
        },
    }
}

pub fn app_theme(preset: AccentPreset) -> Theme {
    let pal = palette(preset);
    Theme::custom(
        "NightPurple".to_string(),
        iced::theme::Palette {
            background: BG_NIGHT,
            text: TEXT_PRIMARY,
            primary: pal.accent,
            success: MINT_PROGRESS,
            danger: HELP_RED,
        },
    )
}

pub fn bar_shell_style(active: bool, preset: AccentPreset) -> container::Style {
    bar_shell_style_t(active, if active { 1.0 } else { 0.0 }, preset)
}

pub fn bar_shell_style_t(active: bool, reveal_t: f32, preset: AccentPreset) -> container::Style {
    let pal = palette(preset);
    let t = reveal_t.clamp(0.0, 1.0);
    let bg = if active {
        Color::from_rgba(
            0.135 + (pal.bar_fill.r - 0.135) * t,
            0.112 + (pal.bar_fill.g - 0.112) * t,
            0.165 + (pal.bar_fill.b - 0.165) * t,
            0.56 + 0.22 * t,
        )
    } else {
        Color::from_rgba(0.135, 0.112, 0.165, 0.54)
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: if active {
                Color::from_rgba(
                    pal.accent_bright.r,
                    pal.accent_bright.g,
                    pal.accent_bright.b,
                    0.20 + 0.28 * t,
                )
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.15)
            },
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if active { 0.34 } else { 0.22 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    }
}

pub fn bar_tab_button(selected: bool, active_bar: bool, focused: bool, preset: AccentPreset) -> button::Style {
    let pal = palette(preset);
    let bg = if selected {
        Color::from_rgba(0.96, 0.93, 0.99, 0.96)
    } else if focused {
        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
    } else {
        Color::TRANSPARENT
    };
    let fg = if selected {
        Color::from_rgb(0.13, 0.10, 0.17)
    } else if active_bar {
        TEXT_PRIMARY
    } else {
        Color::from_rgba(0.79, 0.75, 0.84, 0.82)
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            radius: 999.0.into(),
            width: if focused && !selected { 1.0 } else { 0.0 },
            color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.65),
        },
        shadow: if selected {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.22),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

pub fn peer_pill_button(focused: bool, disabled: bool, preset: AccentPreset) -> button::Style {
    peer_pill_button_anim(if focused { 1.0 } else { 0.0 }, disabled, preset)
}

pub fn peer_pill_button_anim(focus_t: f32, disabled: bool, preset: AccentPreset) -> button::Style {
    let pal = palette(preset);
    let t = focus_t.clamp(0.0, 1.0);
    let bg = if disabled {
        Color::from_rgba(0.12, 0.10, 0.16, 0.36)
    } else {
        Color::from_rgba(
            0.18 + (0.40 - 0.18) * t,
            0.14 + (0.29 - 0.14) * t,
            0.26 + (0.55 - 0.26) * t,
            0.80 + 0.14 * t,
        )
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if disabled {
            TEXT_MUTED
        } else if t > 0.45 {
            Color::WHITE
        } else {
            Color::from_rgba(0.97, 0.95, 1.0, 0.98)
        },
        border: Border {
            radius: 999.0.into(),
            width: 1.4 + 0.8 * t,
            color: Color::from_rgba(
                0.88 + (pal.accent_bright.r - 0.88) * t,
                0.78 + (pal.accent_bright.g - 0.78) * t,
                1.0 + (pal.accent_bright.b - 1.0) * t,
                0.34 + 0.60 * t,
            ),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.32 + 0.16 * t),
            offset: Vector::new(0.0, 6.0 + 3.0 * t),
            blur_radius: 18.0 + 8.0 * t,
        },
    }
}

pub fn modal_shell_style(preset: AccentPreset) -> container::Style {
    modal_shell_style_peek(preset, 1.0)
}

pub fn modal_shell_style_peek(preset: AccentPreset, shell_alpha: f32) -> container::Style {
    let pal = palette(preset);
    let a = shell_alpha.clamp(0.0, 1.0);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.125, 0.106, 0.149, 0.92 * a))),
        border: Border {
            radius: 22.0.into(),
            width: if a > 0.02 { 1.0 } else { 0.0 },
            color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.26 * a),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.68 * a),
            offset: Vector::new(0.0, 18.0),
            blur_radius: 48.0,
        },
        text_color: Some(Color::from_rgba(TEXT_PRIMARY.r, TEXT_PRIMARY.g, TEXT_PRIMARY.b, a.max(0.01))),
    }
}

pub fn details_opaque_shell_style(preset: AccentPreset) -> container::Style {
    let pal = palette(preset);
    container::Style {
        background: Some(Background::Color(PANEL_DARK)), // 100% solid opaque #1e1924
        border: Border {
            radius: 22.0.into(),
            width: 1.0,
            color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.26),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.78),
            offset: Vector::new(0.0, 20.0),
            blur_radius: 54.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn appearance_shell_style(preset: AccentPreset, peek_alpha: f32) -> container::Style {
    let pal = palette(preset);
    let a = peek_alpha.clamp(0.08, 1.0);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.118, 0.098, 0.145, 0.74 * a))),
        border: Border {
            radius: 20.0.into(),
            width: 1.0,
            color: Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.30 * a),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45 * a),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 36.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn appearance_card_style(card_alpha: f32) -> container::Style {
    let a = card_alpha.clamp(0.0, 1.0);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.165, 0.141, 0.196, 0.85 * a))),
        border: Border {
            radius: 15.0.into(),
            width: if a > 0.02 { 1.0 } else { 0.0 },
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10 * a),
        },
        text_color: Some(Color::from_rgba(TEXT_PRIMARY.r, TEXT_PRIMARY.g, TEXT_PRIMARY.b, a)),
        ..Default::default()
    }
}

pub struct DefaultThemeBackdrop {
    pub preset: ThemePreset,
    pub time: f32,
    pub parallax: f32,
}

impl<Message> canvas::Program<Message> for DefaultThemeBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let (top, mid, bottom, ribbon_rgb, ridge_rgb) = match self.preset {
            ThemePreset::NightPurple => (
                Color::from_rgb(0.118, 0.071, 0.184),
                Color::from_rgb(0.165, 0.094, 0.259),
                Color::from_rgb(0.055, 0.039, 0.082),
                Color::from_rgb(0.62, 0.42, 0.86),
                Color::from_rgb(0.87, 0.75, 0.99),
            ),
            ThemePreset::MidnightIndigo => (
                Color::from_rgb(0.078, 0.102, 0.196),
                Color::from_rgb(0.106, 0.145, 0.278),
                Color::from_rgb(0.043, 0.051, 0.094),
                Color::from_rgb(0.42, 0.56, 0.92),
                Color::from_rgb(0.75, 0.84, 1.0),
            ),
            ThemePreset::ObsidianRose => (
                Color::from_rgb(0.165, 0.075, 0.129),
                Color::from_rgb(0.212, 0.098, 0.169),
                Color::from_rgb(0.059, 0.039, 0.055),
                Color::from_rgb(0.82, 0.44, 0.64),
                Color::from_rgb(0.98, 0.76, 0.88),
            ),
            ThemePreset::DeepEmerald => (
                Color::from_rgb(0.063, 0.133, 0.125),
                Color::from_rgb(0.082, 0.184, 0.165),
                Color::from_rgb(0.039, 0.063, 0.059),
                Color::from_rgb(0.38, 0.78, 0.66),
                Color::from_rgb(0.70, 0.95, 0.88),
            ),
            ThemePreset::GraphiteGlass => (
                Color::from_rgb(0.118, 0.118, 0.137),
                Color::from_rgb(0.149, 0.149, 0.173),
                Color::from_rgb(0.059, 0.059, 0.071),
                Color::from_rgb(0.70, 0.72, 0.82),
                Color::from_rgb(0.90, 0.91, 0.96),
            ),
        };

        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let t = self.time;
        let px = self.parallax * 0.22;

        // Deep PS4-inspired Night Purple gradient canvas
        let bg = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w * 0.35, h))
            .add_stop(0.0, top)
            .add_stop(0.46, mid)
            .add_stop(1.0, bottom);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg);

        // Soft upper ambient veil for depth
        let glow_wash = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w, h * 0.62))
            .add_stop(0.0, Color::from_rgba(ribbon_rgb.r, ribbon_rgb.g, ribbon_rgb.b, 0.11))
            .add_stop(0.60, Color::from_rgba(ribbon_rgb.r, ribbon_rgb.g, ribbon_rgb.b, 0.02))
            .add_stop(1.0, Color::TRANSPARENT);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), glow_wash);

        // W2 — Twin Hairline Filaments: 2 whisper-thin undulating luminous waves (minimal, zero clutter)
        const STEPS: usize = 96;
        let filaments = [
            (0.50_f32, 0.082_f32, 1.05_f32, 0.48_f32, 0.2_f32, 1.65_f32, 0.36_f32, true),
            (0.59_f32, 0.068_f32, 0.90_f32, -0.37_f32, 2.1_f32, 1.15_f32, 0.24_f32, false),
        ];

        for (base_y, amp, freq, speed, phase, stroke_w, stroke_a, with_fill) in filaments {
            let par = px * if with_fill { 0.38 } else { 0.52 };
            let mut pts = Vec::with_capacity(STEPS + 1);
            for i in 0..=STEPS {
                let u = i as f32 / STEPS as f32;
                let x = u * w;
                let tilt = (u - 0.5) * -0.09;
                let y = (base_y + tilt + (u * std::f32::consts::TAU * freq + t * speed + phase + par).sin() * amp) * h;
                pts.push(Point::new(x, y));
            }

            if with_fill {
                let veil = Path::new(|b| {
                    b.move_to(pts[0]);
                    for p in &pts[1..] {
                        b.line_to(*p);
                    }
                    b.line_to(Point::new(w, h));
                    b.line_to(Point::new(0.0, h));
                    b.close();
                });
                let veil_grad = gradient::Linear::new(Point::new(0.0, h * 0.42), Point::new(0.0, h))
                    .add_stop(0.0, Color::from_rgba(ribbon_rgb.r, ribbon_rgb.g, ribbon_rgb.b, 0.09))
                    .add_stop(1.0, Color::TRANSPARENT);
                frame.fill(&veil, veil_grad);
            }

            let line = Path::new(|b| {
                b.move_to(pts[0]);
                for p in &pts[1..] {
                    b.line_to(*p);
                }
            });
            // Multi-pass soft Gaussian-like feathered halo so lines look blurred and smooth (never pixely)
            let glow_passes: [(f32, f32); 5] = [
                (28.0, 0.016),
                (18.0, 0.028),
                (10.0, 0.052),
                (4.8, 0.115),
                (stroke_w * 1.15, stroke_a * 0.72),
            ];
            for (pass_w, pass_a) in glow_passes {
                frame.stroke(
                    &line,
                    canvas::Stroke::default()
                        .with_width(pass_w)
                        .with_line_cap(canvas::LineCap::Round)
                        .with_line_join(canvas::LineJoin::Round)
                        .with_color(Color::from_rgba(ridge_rgb.r, ridge_rgb.g, ridge_rgb.b, pass_a)),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn color_to_hex(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn card_button_style(selected: bool, focused: bool, preset: AccentPreset) -> button::Style {
    let pal = palette(preset);
    let bg = if focused {
        CARD_HOVER
    } else if selected {
        pal.pill_fill
    } else {
        CARD_SURFACE
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 14.0.into(),
            width: if focused { 2.0 } else { 1.0 },
            color: if focused {
                pal.accent_bright
            } else if selected {
                Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.45)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.10)
            },
        },
        ..Default::default()
    }
}

pub fn subtle_card_style() -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.165, 0.141, 0.196, 0.85))),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn slim_scrollable_style(preset: AccentPreset) -> scrollable::Style {
    let pal = palette(preset);
    let rail = scrollable::Rail {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.03))),
        border: Border {
            radius: 999.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        scroller: scrollable::Scroller {
            color: Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.45),
            border: Border {
                radius: 999.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

pub fn purple_slider_style(preset: AccentPreset, focused: bool) -> slider::Style {
    let pal = palette(preset);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(pal.accent),
                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14)),
            ),
            width: 6.0,
            border: Border {
                radius: 999.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: if focused { 9.0 } else { 7.5 } },
            background: Background::Color(if focused { Color::WHITE } else { pal.accent_bright }),
            border_width: if focused { 2.0 } else { 0.0 },
            border_color: pal.accent,
        },
    }
}

pub fn purple_text_input_style(preset: AccentPreset, focused: bool) -> text_input::Style {
    let pal = palette(preset);
    text_input::Style {
        background: Background::Color(Color::from_rgb(0.10, 0.086, 0.122)),
        border: Border {
            radius: 12.0.into(),
            width: if focused { 2.0 } else { 1.0 },
            color: if focused {
                pal.accent_bright
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
            },
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(pal.accent.r, pal.accent.g, pal.accent.b, 0.35),
    }
}

pub fn invisible_scrollable_style() -> scrollable::Style {
    let rail = scrollable::Rail {
        background: None,
        border: Border {
            radius: 0.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        scroller: scrollable::Scroller {
            color: Color::TRANSPARENT,
            border: Border {
                radius: 0.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

pub struct IntroCanvas {
    pub preset: AccentPreset,
    pub progress: f32,
}

impl<Message> canvas::Program<Message> for IntroCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = palette(self.preset);
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let r = 34.0 + self.progress * 10.0;

        // Outer soft ring
        let ring = Path::circle(Point::new(cx, cy), r);
        frame.stroke(
            &ring,
            canvas::Stroke::default()
                .with_width(2.5)
                .with_color(Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.75)),
        );

        // Inner twin shelf emblem (inspired by Switch/Gameshelf duality, clean Night Purple)
        let left = Path::rounded_rectangle(Point::new(cx - 18.0, cy - 16.0), iced::Size::new(15.0, 32.0), 6.0.into());
        let right = Path::rounded_rectangle(Point::new(cx + 3.0, cy - 16.0), iced::Size::new(15.0, 32.0), 6.0.into());
        frame.fill(&left, pal.accent_bright);
        frame.stroke(
            &right,
            canvas::Stroke::default()
                .with_width(2.5)
                .with_color(pal.accent_bright),
        );
        vec![frame.into_geometry()]
    }
}

pub struct SwitchIntroBackdrop {
    pub fade: f32,
}

impl<Message> canvas::Program<Message> for SwitchIntroBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let a = self.fade.clamp(0.0, 1.0);
        if a <= 0.002 {
            return vec![frame.into_geometry()];
        }
        // Plain solid Night Purple opaque backdrop (zero banded circles)
        frame.fill_rectangle(
            Point::ORIGIN,
            bounds.size(),
            Color::from_rgba8(0x1f, 0x1a, 0x28, a),
        );
        vec![frame.into_geometry()]
    }
}

pub struct SwitchEmblemCanvas {
    pub progress: f32,
    pub fade: f32,
}

impl<Message> canvas::Program<Message> for SwitchEmblemCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let a = self.fade.clamp(0.0, 1.0);
        if a <= 0.002 {
            return vec![frame.into_geometry()];
        }
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;

        // Twin Joy-Con halves scaled ~1.55x in Switch Library lavender #d9c1ed matching #1f1a28 backdrop
        let lav = Color::from_rgba8(0xd9, 0xc1, 0xed, a);
        let dark = Color::from_rgba8(0x1f, 0x1a, 0x28, a);

        // Right half plays `controller-seat` drop (-20px -> +1.8px -> 0) over initial ~38%
        let seat_t = (self.progress / 0.38).clamp(0.0, 1.0);
        let right_dy = if seat_t < 0.68 {
            let u = seat_t / 0.68;
            let ease = 1.0 - (1.0 - u).powi(3);
            -20.0 * (1.0 - ease) + 1.8 * ease
        } else {
            let u = (seat_t - 0.68) / 0.32;
            1.8 * (1.0 - u)
        };

        // Left fixed Joy-Con body (46 x 112)
        let left_radii = iced::border::Radius {
            top_left: 30.0,
            top_right: 8.0,
            bottom_right: 8.0,
            bottom_left: 30.0,
        };
        let left_body = Path::rounded_rectangle(
            Point::new(cx - 52.0, cy - 56.0),
            iced::Size::new(46.0, 112.0),
            left_radii,
        );
        frame.fill(&left_body, lav);
        let left_stick = Path::circle(Point::new(cx - 29.0, cy - 22.0), 9.5);
        frame.fill(&left_stick, dark);

        // Right animated Joy-Con body (hollow bezel + solid circle stick)
        let right_radii = iced::border::Radius {
            top_left: 8.0,
            top_right: 30.0,
            bottom_right: 30.0,
            bottom_left: 8.0,
        };
        let right_y = cy - 56.0 + right_dy;
        let right_outer = Path::rounded_rectangle(
            Point::new(cx + 6.0, right_y),
            iced::Size::new(46.0, 112.0),
            right_radii,
        );
        frame.fill(&right_outer, lav);
        let right_inner_radii = iced::border::Radius {
            top_left: 3.0,
            top_right: 20.0,
            bottom_right: 20.0,
            bottom_left: 3.0,
        };
        let right_inner = Path::rounded_rectangle(
            Point::new(cx + 14.0, right_y + 8.0),
            iced::Size::new(30.0, 96.0),
            right_inner_radii,
        );
        frame.fill(&right_inner, dark);
        let right_stick = Path::circle(Point::new(cx + 29.0, right_y + 65.0), 9.5);
        frame.fill(&right_stick, lav);

        vec![frame.into_geometry()]
    }
}

pub struct GradientProgressBar {
    pub ratio: f32,
    pub height: f32,
}

impl<Message> canvas::Program<Message> for GradientProgressBar {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let h = self.height.min(bounds.height);
        let y = (bounds.height - h) * 0.5;
        let track = Path::rounded_rectangle(
            Point::new(0.0, y),
            iced::Size::new(bounds.width, h),
            (h * 0.5).into(),
        );
        frame.fill(&track, Color::from_rgb(0.23, 0.21, 0.25));

        let clamped = self.ratio.clamp(0.0, 1.0);
        if clamped > 0.005 {
            let w = (bounds.width * clamped).max(h);
            let fill = Path::rounded_rectangle(
                Point::new(0.0, y),
                iced::Size::new(w, h),
                (h * 0.5).into(),
            );
            let grad = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(bounds.width, 0.0))
                .add_stop(0.0, Color::from_rgb(0.553, 0.408, 0.722)) // #8d68b8
                .add_stop(0.6, Color::from_rgb(0.808, 0.694, 0.910)) // #ceb1e8
                .add_stop(1.0, MINT_PROGRESS); // #a9dccc
            frame.fill(&fill, grad);
        }
        vec![frame.into_geometry()]
    }
}

pub struct LaunchPulseBar {
    pub phase: f32,
    pub preset: AccentPreset,
}

impl<Message> canvas::Program<Message> for LaunchPulseBar {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = palette(self.preset);
        let track = Path::rounded_rectangle(Point::ORIGIN, bounds.size(), (bounds.height * 0.5).into());
        frame.fill(&track, Color::from_rgba(1.0, 1.0, 1.0, 0.12));

        let seg_w = bounds.width * 0.34;
        let travel = bounds.width + seg_w;
        let x = ((self.phase % 1.0) * travel) - seg_w;
        let x0 = x.max(0.0);
        let x1 = (x + seg_w).min(bounds.width);
        if x1 > x0 {
            let bar = Path::rounded_rectangle(
                Point::new(x0, 0.0),
                iced::Size::new(x1 - x0, bounds.height),
                (bounds.height * 0.5).into(),
            );
            let grad = gradient::Linear::new(Point::new(x0, 0.0), Point::new(x1, 0.0))
                .add_stop(0.0, pal.accent)
                .add_stop(0.5, pal.accent_bright)
                .add_stop(1.0, MINT_PROGRESS);
            frame.fill(&bar, grad);
        }
        vec![frame.into_geometry()]
    }
}

/// Builds a pill segment with strictly positive arc radii only on requested ends.
/// Avoids iced_graphics 0.13's `Path::rounded_rectangle` bug where `0.0` corner radii
/// generate degenerate lyon arcs that tessellate across neighboring text.
fn pill_segment(x: f32, y: f32, w: f32, h: f32, round_left: bool, round_right: bool) -> Path {
    if w <= 0.1 || h <= 0.1 {
        return Path::new(|_| {});
    }
    let r = (h * 0.5).min(w * 0.5);
    match (round_left, round_right) {
        (true, true) => {
            Path::rounded_rectangle(Point::new(x, y), iced::Size::new(w, h), r.into())
        }
        (false, false) => Path::rectangle(Point::new(x, y), iced::Size::new(w, h)),
        (true, false) => Path::new(|b| {
            b.move_to(Point::new(x + r, y));
            b.line_to(Point::new(x + w, y));
            b.line_to(Point::new(x + w, y + h));
            b.line_to(Point::new(x + r, y + h));
            b.arc_to(Point::new(x, y + h), Point::new(x, y + h - r), r);
            b.line_to(Point::new(x, y + r));
            b.arc_to(Point::new(x, y), Point::new(x + r, y), r);
            b.close();
        }),
        (false, true) => Path::new(|b| {
            b.move_to(Point::new(x, y));
            b.line_to(Point::new(x + w - r, y));
            b.arc_to(Point::new(x + w, y), Point::new(x + w, y + r), r);
            b.line_to(Point::new(x + w, y + h - r));
            b.arc_to(Point::new(x + w, y + h), Point::new(x + w - r, y + h), r);
            b.line_to(Point::new(x, y + h));
            b.close();
        }),
    }
}

/// S2 — Breathing Aurora Glow + subtle internal capacity ticks pill bar.
/// Uses clean positive-radius pill geometry on both ends and NO vertical divider line.
pub struct StorageAllocationBar {
    pub used_ratio: f32,
    pub alloc_ratio: f32,
    pub phase: f32,
    pub preset: AccentPreset,
}

impl<Message> canvas::Program<Message> for StorageAllocationBar {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        if bounds.width <= 4.0 || bounds.height <= 4.0 {
            return vec![frame.into_geometry()];
        }

        let h = bounds.height.min(20.0);
        let y = (bounds.height - h) * 0.5;
        let r = h * 0.5;

        // Outer pill track + subtle border
        let track = Path::rounded_rectangle(
            Point::new(0.0, y),
            iced::Size::new(bounds.width, h),
            r.into(),
        );
        frame.fill(&track, Color::from_rgba(0.055, 0.043, 0.086, 0.85));
        frame.stroke(
            &track,
            canvas::Stroke::default()
                .with_width(1.0)
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.16)),
        );

        let ix = 1.0;
        let iy = y + 1.0;
        let iw = (bounds.width - 2.0).max(0.0);
        let ih = (h - 2.0).max(0.0);

        let used_clamped = self.used_ratio.clamp(0.0, 1.0);
        let alloc_clamped = self.alloc_ratio.clamp(0.0, 1.0 - used_clamped);
        let mut alloc_w = iw * alloc_clamped;
        if self.alloc_ratio > 0.0005 && iw > 0.0 {
            alloc_w = alloc_w.max(ih.min(iw));
        }
        let used_w = (iw * used_clamped).min((iw - alloc_w).max(0.0));

        // Currently used space (twilight purple, truly rounded left cap only)
        if used_w > 0.5 {
            let round_right = alloc_w <= 0.5 && used_w >= iw - 1.0;
            let used_path = pill_segment(ix, iy, used_w, ih, true, round_right);
            frame.fill(&used_path, Color::from_rgb(0.208, 0.169, 0.290));
        }

        // New game allocation slice (breathing themed aurora gradient, NO vertical separator line)
        if alloc_w > 0.5 {
            let pal = palette(self.preset);
            let breath = 0.5 + 0.5 * (self.phase * std::f32::consts::TAU).sin();
            let boost = 0.94 + 0.16 * breath;
            let brighten = |c: Color, lift: f32| {
                Color::from_rgba(
                    (c.r * boost + lift).clamp(0.0, 1.0),
                    (c.g * boost + lift).clamp(0.0, 1.0),
                    (c.b * boost + lift).clamp(0.0, 1.0),
                    1.0,
                )
            };

            let ax0 = ix + used_w;
            let ax1 = (ax0 + alloc_w).min(ix + iw);
            let aw = (ax1 - ax0).max(0.0);
            let round_left = used_w < 1.0;
            let alloc_path = pill_segment(ax0, iy, aw, ih, round_left, true);

            let grad = gradient::Linear::new(Point::new(ax0, iy), Point::new(ax1, iy))
                .add_stop(0.0, brighten(pal.accent, 0.0))
                .add_stop(0.55, brighten(pal.accent_bright, 0.03 * breath))
                .add_stop(1.0, brighten(Color::from_rgb(0.882, 0.769, 1.0), 0.05 * breath));
            frame.fill(&alloc_path, grad);

            // Soft luminous aurora glow at the leading (right) rounded edge
            let glow_w = aw.min(28.0);
            if glow_w > 2.0 {
                let gx0 = ax1 - glow_w;
                let glow_round_left = round_left && gx0 <= ax0 + 0.5;
                let glow_path = pill_segment(gx0, iy, glow_w, ih, glow_round_left, true);
                let glow_grad = gradient::Linear::new(Point::new(gx0, iy), Point::new(ax1, iy))
                    .add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.0))
                    .add_stop(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.24 + 0.30 * breath));
                frame.fill(&glow_path, glow_grad);
            }
        }

        // Subtle internal 25% / 50% / 75% capacity tick marks (no axis labels below)
        for frac in [0.25_f32, 0.50, 0.75] {
            let tx = (bounds.width * frac).round();
            let tick = Path::rectangle(
                Point::new(tx, y + 3.0),
                iced::Size::new(1.0, (h - 6.0).max(0.0)),
            );
            frame.fill(&tick, Color::from_rgba(1.0, 1.0, 1.0, 0.13));
        }

        vec![frame.into_geometry()]
    }
}
