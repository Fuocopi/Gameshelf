use crate::i18n;
use crate::model::KeyboardTarget;
use crate::state::{GameshelfApp, Message};
use crate::theme;
use crate::ui::prompts::{self, PromptBtn};
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Color, Element, Length};

pub const KB_ROWS: [&[&str]; 4] = [
    &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
    &["A", "S", "D", "F", "G", "H", "J", "K", "L", "-"],
    &["Z", "X", "C", "V", "B", "N", "M", "_", ".", ":"],
];

pub fn view<'a>(app: &'a GameshelfApp, target: &'a KeyboardTarget) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);

    let heading = match target {
        KeyboardTarget::Search => i18n::t(lang, "Controller keyboard · Search", "Tastiera controller · Cerca"),
        KeyboardTarget::RenameGame(_) => i18n::t(lang, "Rename game", "Rinomina gioco"),
        KeyboardTarget::SteamApiKey => i18n::t(lang, "Steam Web API key", "Chiave Steam Web API"),
        KeyboardTarget::SteamGridDbApiKey => {
            i18n::t(lang, "SteamGridDB API key", "Chiave API SteamGridDB")
        }
        KeyboardTarget::CustomGameTitle => i18n::t(lang, "Game title", "Titolo gioco"),
        KeyboardTarget::CustomGameExe => i18n::t(lang, "Executable path", "Percorso eseguibile"),
        KeyboardTarget::CustomGameArgs => i18n::t(lang, "Launch arguments", "Argomenti di avvio"),
        KeyboardTarget::NewCategory => i18n::t(lang, "New category", "Nuova categoria"),
        KeyboardTarget::RenameCategory(_) => i18n::t(lang, "Rename category", "Rinomina categoria"),
        KeyboardTarget::GithubToken => i18n::t(lang, "GitHub Personal Access Token", "Token GitHub personale"),
        KeyboardTarget::RetroAchUser => i18n::t(lang, "RetroAchievements Username", "Nome utente RetroAchievements"),
        KeyboardTarget::RetroAchApiKey => i18n::t(lang, "RetroAchievements Web API Key", "Chiave API RetroAchievements"),
        KeyboardTarget::XboxOpenXblKey => i18n::t(lang, "Xbox OpenXBL API Key", "Chiave API Xbox OpenXBL"),
        KeyboardTarget::AddOwnedGameQuery => i18n::t(lang, "Search game to add", "Cerca gioco da aggiungere"),
        KeyboardTarget::StoreAuthCode => {
            i18n::t(lang, "Paste authorization code or link", "Incolla codice o link di accesso")
        }
    };

    let display_val = if app.kb_buffer.is_empty() {
        i18n::t(lang, "Type with D-pad or keyboard…", "Scrivi con croce direzionale o tastiera…")
    } else {
        if matches!(target, KeyboardTarget::SteamApiKey | KeyboardTarget::SteamGridDbApiKey | KeyboardTarget::XboxOpenXblKey | KeyboardTarget::RetroAchApiKey | KeyboardTarget::GithubToken | KeyboardTarget::StoreAuthCode) {
            "********"
        } else { app.kb_buffer.as_str() }
    };

    let card_w = (app.window_size.width * 0.92).min(880.0);
    let key_gap = if card_w >= 720.0 { 10.0 } else { 6.0 };
    let pad_x = if card_w >= 720.0 { 32.0 } else { 20.0 };
    let key_w = ((card_w - pad_x * 2.0 - key_gap * 9.0) / 10.0).clamp(44.0, 74.0);
    let key_h = (key_w * 0.80).clamp(42.0, 58.0);
    let key_font: u16 = if key_w >= 62.0 { 20 } else { 16 };

    let preview_box = container(
        text(format!("{display_val}_"))
            .size(22)
            .color(if app.kb_buffer.is_empty() {
                theme::TEXT_MUTED
            } else {
                theme::TEXT_PRIMARY
            }),
    )
    .width(Length::Fill)
    .padding([16, 20])
    .style(|_| theme::subtle_card_style());

    let mut grid = column![].spacing(key_gap);
    for (r_idx, keys) in KB_ROWS.iter().enumerate() {
        let mut r = row![].spacing(key_gap);
        for (c_idx, k) in keys.iter().enumerate() {
            let focused = app.kb_row == r_idx && app.kb_col == c_idx;
            let s = (*k).to_string();
            let btn = button(
                container(text(*k).size(key_font).font(theme::font_bold()))
                    .width(key_w)
                    .height(key_h)
                    .center_x(key_w)
                    .center_y(key_h),
            )
            .padding(0)
            .style(move |_, _| theme::card_button_style(false, focused, preset))
            .on_press(Message::KbKey(s));
            r = r.push(btn);
        }
        grid = grid.push(r);
    }

    // Action row (row index 4): Space (0), Backspace (1), Clear (2), Done (3)
    let action_btns = [
        (0, i18n::t(lang, "Space", "Spazio"), Message::KbSpace),
        (1, i18n::t(lang, "Backspace", "Cancella"), Message::KbBackspace),
        (2, i18n::t(lang, "Clear", "Svuota"), Message::KbClear),
        (3, i18n::t(lang, "Done", "Conferma"), Message::KbSubmit),
    ];
    let mut actions = row![].spacing(12);
    for (col_idx, label, msg) in action_btns {
        let focused = app.kb_row == 4 && app.kb_col == col_idx;
        let selected = col_idx == 3;
        let b = button(text(label).size(16).font(theme::font_bold()))
            .padding([14, 24])
            .style(move |_, _| theme::card_button_style(selected, focused, preset))
            .on_press(msg);
        actions = actions.push(b);
    }

    let hint = prompts::footer_bar(
        vec![
            prompts::pair(
                app.controller_brand,
                PromptBtn::Y,
                i18n::t(lang, "Space", "Spazio"),
                pal.accent_bright,
                14.0,
            ),
            prompts::pair(
                app.controller_brand,
                PromptBtn::X,
                i18n::t(lang, "Backspace", "Cancella"),
                pal.accent_bright,
                14.0,
            ),
            prompts::pair(
                app.controller_brand,
                PromptBtn::Back,
                i18n::t(lang, "Back", "Indietro"),
                pal.accent_bright,
                14.0,
            ),
        ],
        1.0,
    );

    let card = container(
        column![
            text(heading)
                .size(24)
                .font(theme::font_bold())
                .color(theme::TEXT_PRIMARY),
            preview_box,
            grid,
            actions,
            hint,
        ]
        .spacing(18)
        .align_x(Alignment::Center),
    )
    .width(card_w)
    .padding(pad_x as u16)
    .style(move |_| theme::modal_shell_style(preset));

    crate::ui::modal_backdrop(
        card.into(),
        Color::from_rgba(0.04, 0.03, 0.06, 0.78),
        Message::CloseModal,
    )
}
