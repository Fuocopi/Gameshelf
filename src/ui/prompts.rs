use crate::i18n;
use crate::icons;
use crate::model::ControllerBrand;
use crate::state::Message;
use crate::theme;
use iced::widget::{container, rich_text, row, span, svg, text, Space};
use iced::{Alignment, Color, Element, Length, Padding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptBtn {
    Confirm,
    Back,
    X,
    Y,
    PrevTab,
    NextTab,
    View,
    Menu,
    L3,
    R3,
    Downloads,
}

pub fn btn_color(brand: ControllerBrand, btn: PromptBtn, accent_bright: Color) -> Color {
    match brand {
        ControllerBrand::PlayStation => match btn {
            PromptBtn::Confirm => Color::from_rgb(0.541, 0.722, 0.984), // #8ab8fb (✕ blue)
            PromptBtn::Back => Color::from_rgb(0.984, 0.522, 0.600),    // #fb8599 (○ coral)
            PromptBtn::X => Color::from_rgb(0.961, 0.592, 0.780),       // #f597c7 (□ pink)
            PromptBtn::Y => Color::from_rgb(0.455, 0.867, 0.710),       // #74ddb5 (△ mint)
            PromptBtn::PrevTab
            | PromptBtn::NextTab
            | PromptBtn::View
            | PromptBtn::Menu
            | PromptBtn::L3
            | PromptBtn::R3
            | PromptBtn::Downloads => accent_bright,
        },
        ControllerBrand::Nintendo => match btn {
            PromptBtn::Confirm => Color::from_rgb(0.984, 0.522, 0.600),
            PromptBtn::Back => Color::from_rgb(0.494, 0.886, 0.659),
            PromptBtn::X => Color::from_rgb(0.541, 0.722, 0.984),
            PromptBtn::Y => Color::from_rgb(0.984, 0.827, 0.424),
            PromptBtn::PrevTab
            | PromptBtn::NextTab
            | PromptBtn::View
            | PromptBtn::Menu
            | PromptBtn::L3
            | PromptBtn::R3
            | PromptBtn::Downloads => accent_bright,
        },
        ControllerBrand::KeyboardMouse => match btn {
            PromptBtn::Confirm => Color::from_rgb(0.58, 0.89, 0.75),
            PromptBtn::Back => Color::from_rgb(0.984, 0.58, 0.65),
            PromptBtn::X | PromptBtn::Y => Color::from_rgb(0.75, 0.84, 1.0),
            PromptBtn::PrevTab
            | PromptBtn::NextTab
            | PromptBtn::View
            | PromptBtn::Menu
            | PromptBtn::L3
            | PromptBtn::R3
            | PromptBtn::Downloads => accent_bright,
        },
        ControllerBrand::Xbox | ControllerBrand::Generic => match btn {
            PromptBtn::Confirm => Color::from_rgb(0.494, 0.886, 0.659), // #7ee2a8
            PromptBtn::Back => Color::from_rgb(0.984, 0.522, 0.600),    // #fb8599
            PromptBtn::X => Color::from_rgb(0.541, 0.722, 0.984),       // #8ab8fb
            PromptBtn::Y => Color::from_rgb(0.984, 0.827, 0.424),       // #fbd36c
            PromptBtn::PrevTab
            | PromptBtn::NextTab
            | PromptBtn::View
            | PromptBtn::Menu
            | PromptBtn::L3
            | PromptBtn::R3
            | PromptBtn::Downloads => accent_bright,
        },
    }
}

pub fn btn_label(brand: ControllerBrand, btn: PromptBtn) -> &'static str {
    let swap_ab = crate::gamepad::NINTENDO_SWAP_AB.load(std::sync::atomic::Ordering::Relaxed);
    let p = i18n::prompts_for(brand, swap_ab);
    match btn {
        PromptBtn::Confirm => p.confirm,
        PromptBtn::Back => p.back,
        PromptBtn::X => p.x_btn,
        PromptBtn::Y => p.y_btn,
        PromptBtn::PrevTab => p.prev_tab,
        PromptBtn::NextTab => p.next_tab,
        PromptBtn::View => p.view,
        PromptBtn::Menu => p.menu,
        PromptBtn::L3 => p.l3,
        PromptBtn::R3 => p.r3,
        PromptBtn::Downloads => p.downloads,
    }
}

/// Borderless, circle-free colored controller button typography (C2 text-only).
pub fn btn_text<'a>(
    brand: ControllerBrand,
    btn: PromptBtn,
    accent_bright: Color,
    size: f32,
) -> Element<'a, Message> {
    btn_text_alpha(brand, btn, accent_bright, size, 1.0)
}

pub fn btn_text_alpha<'a>(
    brand: ControllerBrand,
    btn: PromptBtn,
    accent_bright: Color,
    size: f32,
    alpha: f32,
) -> Element<'a, Message> {
    let mut c = btn_color(brand, btn, accent_bright);
    c.a *= alpha.clamp(0.0, 1.0);
    text(btn_label(brand, btn))
        .size(size)
        .line_height(1.0)
        .font(theme::font_bold())
        .color(c)
        .wrapping(iced::widget::text::Wrapping::None)
        .into()
}

/// Optically aligned button content: matching glyph/label size, line_height 1.0,
/// vertically centered inside a fixed-height container.
pub fn aligned_btn_content<'a>(
    prompt: Option<(ControllerBrand, PromptBtn, Color)>,
    label: impl Into<String>,
    text_size: f32,
    txt_color: Color,
    height: f32,
) -> Element<'a, Message> {
    let mut r = row![].spacing(7).align_y(Alignment::Center);
    if let Some((brand, btn, c)) = prompt {
        r = r.push(btn_text(brand, btn, c, text_size));
    }
    r = r.push(
        text(label.into())
            .size(text_size)
            .line_height(1.0)
            .font(theme::font_bold())
            .wrapping(iced::widget::text::Wrapping::None)
            .color(txt_color),
    );
    container(r).height(Length::Fixed(height)).center_y(height).into()
}

pub fn pair<'a>(
    brand: ControllerBrand,
    btn: PromptBtn,
    label: impl Into<String>,
    accent_bright: Color,
    size: f32,
) -> Element<'a, Message> {
    pair_alpha(brand, btn, label, accent_bright, size, 1.0)
}

pub fn pair_alpha<'a>(
    brand: ControllerBrand,
    btn: PromptBtn,
    label: impl Into<String>,
    accent_bright: Color,
    size: f32,
    alpha: f32,
) -> Element<'a, Message> {
    let mut muted = theme::TEXT_MUTED;
    muted.a *= alpha.clamp(0.0, 1.0);
    row![
        btn_text_alpha(brand, btn, accent_bright, size, alpha),
        text(label.into())
            .size(size)
            .line_height(1.0)
            .font(theme::font_semibold())
            .color(muted)
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

pub fn tab_pair<'a>(
    brand: ControllerBrand,
    label: impl Into<String>,
    accent_bright: Color,
    size: f32,
) -> Element<'a, Message> {
    tab_pair_alpha(brand, label, accent_bright, size, 1.0)
}

pub fn tab_pair_alpha<'a>(
    brand: ControllerBrand,
    label: impl Into<String>,
    accent_bright: Color,
    size: f32,
    alpha: f32,
) -> Element<'a, Message> {
    let mut muted = theme::TEXT_MUTED;
    muted.a *= alpha.clamp(0.0, 1.0);
    row![
        btn_text_alpha(brand, PromptBtn::PrevTab, accent_bright, size, alpha),
        text("/")
            .size(size)
            .line_height(1.0)
            .font(theme::font_semibold())
            .color(muted),
        btn_text_alpha(brand, PromptBtn::NextTab, accent_bright, size, alpha),
        Space::with_width(3),
        text(label.into())
            .size(size)
            .line_height(1.0)
            .font(theme::font_semibold())
            .color(muted)
            .wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(2)
    .align_y(Alignment::Center)
    .into()
}

pub fn footer_bar<'a>(items: Vec<Element<'a, Message>>, alpha: f32) -> Element<'a, Message> {
    let mut muted = theme::TEXT_MUTED;
    muted.a *= alpha.clamp(0.0, 1.0);
    let mut r = row![].spacing(12).align_y(Alignment::Center);
    for (idx, item) in items.into_iter().enumerate() {
        if idx > 0 {
            r = r.push(text("·").size(13).color(muted));
        }
        r = r.push(item);
    }
    r.into()
}

/// Unified plain non-button settings breadcrumb path (gear icon top-aligned with inline wrapping segments separated by ›).
pub fn settings_path<'a>(
    prefix: Option<&str>,
    segments: &[&str],
    accent_bright: Color,
) -> Element<'a, Message> {
    let mut spans: Vec<iced::widget::text::Span<'a, Message, iced::Font>> = Vec::new();
    if let Some(pref) = prefix {
        spans.push(
            span(format!("{pref} "))
                .font(theme::font_semibold())
                .color(Color::from_rgb(0.81, 0.77, 0.87)),
        );
    }
    for (idx, seg) in segments.iter().enumerate() {
        if idx > 0 {
            spans.push(
                span(" › ")
                    .font(theme::font_bold())
                    .color(accent_bright),
            );
        }
        spans.push(span((*seg).to_string()).color(theme::TEXT_MUTED));
    }
    let icon = container(svg(icons::settings_icon()).width(14).height(14)).padding(Padding {
        top: 2.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    });
    row![
        icon,
        rich_text(spans)
            .size(12.5)
            .line_height(1.45)
            .width(Length::Fill),
    ]
    .spacing(7)
    .align_y(Alignment::Start)
    .width(Length::Fill)
    .into()
}
