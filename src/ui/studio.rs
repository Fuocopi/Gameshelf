use crate::i18n;
use crate::icons;
use crate::model::{
    AccentPreset, AchFilterMode, AchSortMode, AppearanceConfig, AppearanceResetScope,
    BackdropMode, ClockDateMode, ClockPosition, ClockSize, ClockStyle, ControllerBrand,
    ControllerRemapPreset, CoverPreloadDepth, DisplayConfig, FeedbackFilter, FilterMode,
    InGameMode, KeyboardTarget, Lang, PopupCorner, PopupGlowLevel,
    PromptStyleOverride, ScanSchedule, SettingsSection, SortMode, SoundPack, SteamLaunchMode,
    StoreAuthPhase, StoreAuthProvider, StudioTab, WallpaperAspect, WallpaperMinRes,
};
use crate::overlay::{rarity_label, rarity_rgb, rarity_tier, RarityTier};
use crate::scanners;
use crate::state::{GameshelfApp, Message, StudioPane};
use crate::theme::{self, DefaultThemeBackdrop};
use crate::ui::prompts::{self, PromptBtn};
use crate::ui::topbar;
use crate::updater;
use iced::widget::text::Wrapping;
use iced::widget::{
    button, canvas, column, container, opaque, rich_text, row, scrollable, slider, span, stack,
    svg, text, text_input, Space,
};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer,
    Shadow, Size, Theme, Vector,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioItem {
    // Covers & Cards
    CoverSize,
    CornerRadius,
    CardSpacing,
    SelectedPopOut,
    CoverShapeAndTitles,
    // Theme & Backdrop
    AccentColor,
    BackgroundStyle,
    DisplayAndAnimations,
    Library3dEnvironment,
    // Clock & HUD
    ClockTimeFormat,
    ClockDateAndStyle,
    ClockSizeAndPosition,
    // Shelves & Sort (rearranged: Order #1 first, Single Category/Shelf Settings #2)
    ManageShelves,
    SortAndFilter,
    StartupShelf,
    // Game Stores (Library)
    SteamSetup,
    EpicStore,
    GogStore,
    XboxStore,
    UbisoftStore,
    EaStore,
    MinecraftStore,
    RockstarStore,
    BattleNetStore,
    RiotStore,
    HoyoPlayStore,
    ItchStore,
    RescanLibrary,
    RestoreHiddenGames,
    // Emulators & Scan
    EmulatorsAndScan,
    ScanAndManualExe,
    CustomRomFolders,
    AutoScanSchedule,
    // Downloads
    DownloadsTrackerPlanned,
    // Wallpaper Search
    WallpaperQuality,
    WallpaperSources,
    SteamGridDbKey,
    MutedReminders,
    // Audio
    AudioAndVolume,
    SoundPacks,
    // Language
    Language,
    // Controller & In-Game
    ControllerAndInGame,
    ControllerPrompts,
    // Achievements
    AchPopupStyle,
    AchPopupElements,
    AchTracking,
    AchAccounts,
    // Performance & Launch
    PauseWhilePlaying,
    SteamLaunchBehavior,
    PerformanceImpact,
    // Setup & Data
    SetupAndBackup,
    FeedbackManager,
    LibraryBackupPlanned,
    Troubleshooting,
    Developer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BtnVariant {
    Normal,
    Primary,
    Amber,
    Danger,
}

const COVERS_ITEMS: [StudioItem; 5] = [
    StudioItem::CoverSize,
    StudioItem::CornerRadius,
    StudioItem::CardSpacing,
    StudioItem::SelectedPopOut,
    StudioItem::CoverShapeAndTitles,
];

const DISPLAY_ITEMS: [StudioItem; 4] = [
    StudioItem::AccentColor,
    StudioItem::BackgroundStyle,
    StudioItem::DisplayAndAnimations,
    StudioItem::Library3dEnvironment,
];

const CLOCK_ITEMS: [StudioItem; 3] = [
    StudioItem::ClockTimeFormat,
    StudioItem::ClockDateAndStyle,
    StudioItem::ClockSizeAndPosition,
];

const SHELVES_ITEMS: [StudioItem; 3] = [
    StudioItem::ManageShelves,
    StudioItem::SortAndFilter,
    StudioItem::StartupShelf,
];

const LIBRARY_ITEMS: [StudioItem; 14] = [
    StudioItem::SteamSetup,
    StudioItem::EpicStore,
    StudioItem::GogStore,
    StudioItem::XboxStore,
    StudioItem::UbisoftStore,
    StudioItem::EaStore,
    StudioItem::MinecraftStore,
    StudioItem::RockstarStore,
    StudioItem::BattleNetStore,
    StudioItem::RiotStore,
    StudioItem::HoyoPlayStore,
    StudioItem::ItchStore,
    StudioItem::RescanLibrary,
    StudioItem::RestoreHiddenGames,
];

const EMULATORS_ITEMS: [StudioItem; 4] = [
    StudioItem::EmulatorsAndScan,
    StudioItem::ScanAndManualExe,
    StudioItem::CustomRomFolders,
    StudioItem::AutoScanSchedule,
];

const DOWNLOADS_ITEMS: [StudioItem; 1] = [StudioItem::DownloadsTrackerPlanned];

const WALLPAPER_ITEMS: [StudioItem; 4] = [
    StudioItem::WallpaperQuality,
    StudioItem::WallpaperSources,
    StudioItem::SteamGridDbKey,
    StudioItem::MutedReminders,
];

const AUDIO_ITEMS: [StudioItem; 2] = [StudioItem::AudioAndVolume, StudioItem::SoundPacks];

const LANGUAGE_ITEMS: [StudioItem; 1] = [StudioItem::Language];

const CONTROLLER_ITEMS: [StudioItem; 2] = [
    StudioItem::ControllerAndInGame,
    StudioItem::ControllerPrompts,
];

const ACHIEVEMENTS_ITEMS: [StudioItem; 4] = [
    StudioItem::AchPopupStyle,
    StudioItem::AchPopupElements,
    StudioItem::AchTracking,
    StudioItem::AchAccounts,
];

const PERFORMANCE_ITEMS: [StudioItem; 3] = [
    StudioItem::PauseWhilePlaying,
    StudioItem::SteamLaunchBehavior,
    StudioItem::PerformanceImpact,
];

const SETUP_ITEMS: [StudioItem; 3] = [
    StudioItem::SetupAndBackup,
    StudioItem::FeedbackManager,
    StudioItem::LibraryBackupPlanned,
];

pub fn section_items(sec: SettingsSection) -> &'static [StudioItem] {
    match sec {
        SettingsSection::Covers => &COVERS_ITEMS,
        SettingsSection::Display => &DISPLAY_ITEMS,
        SettingsSection::Clock => &CLOCK_ITEMS,
        SettingsSection::ShelvesSort => &SHELVES_ITEMS,
        SettingsSection::Library => &LIBRARY_ITEMS,
        SettingsSection::Emulators => &EMULATORS_ITEMS,
        SettingsSection::Downloads => &DOWNLOADS_ITEMS,
        SettingsSection::Wallpapers => &WALLPAPER_ITEMS,
        SettingsSection::Audio => &AUDIO_ITEMS,
        SettingsSection::Language => &LANGUAGE_ITEMS,
        SettingsSection::Controller => &CONTROLLER_ITEMS,
        SettingsSection::Achievements => &ACHIEVEMENTS_ITEMS,
        SettingsSection::Performance => &PERFORMANCE_ITEMS,
        SettingsSection::Advanced=>&[StudioItem::Troubleshooting, StudioItem::Developer],
        SettingsSection::SetupData => &SETUP_ITEMS,
    }
}

pub fn section_wip_count(sec: SettingsSection) -> usize {
    section_items(sec)
        .iter()
        .filter(|i| is_planned_item(**i))
        .count()
}

pub fn selected_item(app: &GameshelfApp) -> StudioItem {
    let list = section_items(app.studio_section);
    list.get(app.studio_item_idx).copied().unwrap_or(list[0])
}

/// Returns `(game_id, display_title, is_limit_alert)` for every individually muted reminder.
pub fn muted_reminder_entries(app: &GameshelfApp) -> Vec<(String, String, bool)> {
    let title_for = |gid: &str| -> String {
        app.games
            .iter()
            .find(|g| g.id == gid)
            .map(|g| g.title.clone())
            .unwrap_or_else(|| gid.to_string())
    };
    let mut out = Vec::new();
    for gid in &app.config.ui.muted_wp_limit_games {
        out.push((gid.clone(), title_for(gid), true));
    }
    for gid in &app.config.ui.muted_wp_help_games {
        out.push((gid.clone(), title_for(gid), false));
    }
    out
}

pub fn is_planned_item(item: StudioItem) -> bool {
    matches!(
        item,
        StudioItem::Library3dEnvironment | StudioItem::LibraryBackupPlanned
    )
}

pub fn stage_control_count(app: &GameshelfApp, item: StudioItem) -> usize {
    match item {
        StudioItem::Library3dEnvironment
        | StudioItem::StartupShelf
        | StudioItem::EmulatorsAndScan
        | StudioItem::RestoreHiddenGames
        | StudioItem::DownloadsTrackerPlanned
        | StudioItem::SteamGridDbKey
        | StudioItem::Language
        | StudioItem::ControllerAndInGame
        | StudioItem::PerformanceImpact
        | StudioItem::LibraryBackupPlanned => 1,
        StudioItem::CustomRomFolders => 4 + app.config.emulators.custom_emulators.len(),
        StudioItem::CoverSize
        | StudioItem::CornerRadius
        | StudioItem::CardSpacing
        | StudioItem::SelectedPopOut
        | StudioItem::AccentColor
        | StudioItem::BackgroundStyle
        | StudioItem::AudioAndVolume
        | StudioItem::SoundPacks
        | StudioItem::AutoScanSchedule
        | StudioItem::SteamLaunchBehavior => 2,
        StudioItem::CoverShapeAndTitles
        | StudioItem::DisplayAndAnimations
        | StudioItem::ClockDateAndStyle
        | StudioItem::ClockSizeAndPosition
        | StudioItem::WallpaperQuality
        | StudioItem::AchAccounts => 3,
        StudioItem::SortAndFilter => {
            let all = scanners::build_all_candidate_shelves(&app.games, &app.config, &app.history);
            let target_id = all
                .iter()
                .find(|s| s.id == app.sort_target_shelf_id)
                .or_else(|| all.first())
                .map(|s| s.id.as_str())
                .unwrap_or("home");
            if target_id == "uncategorized" {
                5
            } else if target_id.starts_with("cat:") {
                6
            } else {
                4
            }
        }
        StudioItem::ClockTimeFormat
        | StudioItem::AchPopupElements
        | StudioItem::AchTracking => 4,
        StudioItem::MinecraftStore
        | StudioItem::RockstarStore
        | StudioItem::BattleNetStore
        | StudioItem::RiotStore
        | StudioItem::HoyoPlayStore
        | StudioItem::ItchStore => 2,
        StudioItem::RescanLibrary => 3,
        StudioItem::SteamSetup => 4,
        StudioItem::EpicStore
        | StudioItem::GogStore
        | StudioItem::XboxStore
        | StudioItem::UbisoftStore
        | StudioItem::EaStore => 3,
        StudioItem::Troubleshooting=>1,
        #[cfg(feature="developer")]
        StudioItem::Developer=>2,
        #[cfg(not(feature="developer"))]
        StudioItem::Developer=>1,
        StudioItem::SetupAndBackup => 6,
        StudioItem::ControllerPrompts | StudioItem::WallpaperSources => 5,
        StudioItem::ScanAndManualExe => 7,
        StudioItem::AchPopupStyle
        | StudioItem::PauseWhilePlaying => 6,
        StudioItem::FeedbackManager => 4 + app.feedback_issues.len().min(30),
        StudioItem::ManageShelves => {
            2 + scanners::build_all_candidate_shelves(&app.games, &app.config, &app.history).len()
        }
        StudioItem::MutedReminders => 1 + muted_reminder_entries(app).len(),
    }
}

pub fn is_quick_toggle_item(item: StudioItem) -> bool {
    matches!(
        item,
        StudioItem::EmulatorsAndScan | StudioItem::ControllerAndInGame
    )
}

pub fn prev_next_min_res(cur: WallpaperMinRes, forward: bool) -> WallpaperMinRes {
    let all = [
        WallpaperMinRes::Any,
        WallpaperMinRes::Hd720,
        WallpaperMinRes::Fhd1080,
        WallpaperMinRes::Qhd1440,
        WallpaperMinRes::Uhd4k,
    ];
    let idx = all.iter().position(|&r| r == cur).unwrap_or(2);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_wp_aspect(cur: WallpaperAspect, forward: bool) -> WallpaperAspect {
    let all = [
        WallpaperAspect::Ratio16x9,
        WallpaperAspect::Ratio16x10,
        WallpaperAspect::Ratio21x9,
        WallpaperAspect::AnyLandscape,
        WallpaperAspect::Any,
    ];
    let idx = all.iter().position(|&a| a == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_accent(cur: AccentPreset, forward: bool) -> AccentPreset {
    let all = [
        AccentPreset::Lavender,
        AccentPreset::Violet,
        AccentPreset::Rose,
        AccentPreset::Mint,
    ];
    let idx = all.iter().position(|&a| a == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_backdrop(cur: BackdropMode, forward: bool) -> BackdropMode {
    let all = [BackdropMode::Game, BackdropMode::Dark, BackdropMode::Pure];
    let idx = all.iter().position(|&b| b == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_sort(cur: SortMode, forward: bool) -> SortMode {
    let all = [
        SortMode::Recent,
        SortMode::Title,
        SortMode::Playtime,
        SortMode::Release,
        SortMode::Custom,
    ];
    let idx = all.iter().position(|&s| s == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_filter(cur: FilterMode, forward: bool) -> FilterMode {
    let all = [
        FilterMode::All,
        FilterMode::Favorites,
        FilterMode::Played,
        FilterMode::Unplayed,
    ];
    let idx = all.iter().position(|&f| f == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_clock_date(cur: ClockDateMode, forward: bool) -> ClockDateMode {
    let all = [ClockDateMode::Off, ClockDateMode::Short, ClockDateMode::Weekday];
    let idx = all.iter().position(|&d| d == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_clock_size(cur: ClockSize, forward: bool) -> ClockSize {
    let all = [ClockSize::Small, ClockSize::Medium, ClockSize::Large];
    let idx = all.iter().position(|&s| s == cur).unwrap_or(1);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_clock_pos(cur: ClockPosition, forward: bool) -> ClockPosition {
    let all = [
        ClockPosition::TopRight,
        ClockPosition::TopLeft,
        ClockPosition::BottomRight,
    ];
    let idx = all.iter().position(|&p| p == cur).unwrap_or(0);
    if forward {
        all[(idx + 1) % all.len()]
    } else {
        all[(idx + all.len() - 1) % all.len()]
    }
}

pub fn prev_next_clock_style(cur: ClockStyle) -> ClockStyle {
    match cur {
        ClockStyle::Plain => ClockStyle::Pill,
        ClockStyle::Pill => ClockStyle::GlassCard,
        ClockStyle::GlassCard => ClockStyle::MonoTech,
        ClockStyle::MonoTech => ClockStyle::EditorialSplit,
        ClockStyle::EditorialSplit => ClockStyle::AccentPulse,
        ClockStyle::AccentPulse => ClockStyle::Plain,
    }
}

fn section_label(sec: SettingsSection, lang: Lang) -> &'static str {
    match sec {
        SettingsSection::Covers => i18n::t(lang, "Covers & Cards", "Copertine e Schede"),
        SettingsSection::Display => i18n::t(lang, "Theme & Backdrop", "Tema e Sfondo"),
        SettingsSection::Clock => i18n::t(lang, "Clock & HUD", "Orologio"),
        SettingsSection::ShelvesSort => i18n::t(lang, "Shelves & Sort", "Scaffali e Ordine"),
        SettingsSection::Library => i18n::t(lang, "Game Stores", "Store e Libreria"),
        SettingsSection::Emulators => i18n::t(lang, "Emulators & Scan", "Emulatori e Scansione"),
        SettingsSection::Downloads => i18n::t(lang, "Downloads", "Download"),
        SettingsSection::Wallpapers => i18n::t(lang, "Wallpaper Search", "Ricerca Sfondi"),
        SettingsSection::Audio => i18n::t(lang, "Audio", "Audio"),
        SettingsSection::Language => i18n::t(lang, "Language", "Lingua"),
        SettingsSection::Controller => i18n::t(lang, "Controller & In-Game", "Controller e In-Gioco"),
        SettingsSection::Achievements => i18n::t(lang, "Achievements", "Obiettivi"),
        SettingsSection::Performance => i18n::t(lang, "Performance & Launch", "Prestazioni e Avvio"),
        SettingsSection::Advanced=>i18n::t(lang,"Advanced","Avanzate"),
        SettingsSection::SetupData => i18n::t(lang, "Setup & Data", "Configurazione e Dati"),
    }
}

fn section_icon(sec: SettingsSection, hex: &str) -> svg::Handle {
    match sec {
        SettingsSection::Covers => icons::cover_frame_icon(),
        SettingsSection::Display => icons::palette_icon(hex),
        SettingsSection::Clock => icons::clock_icon(hex),
        SettingsSection::ShelvesSort => icons::category_icon(),
        SettingsSection::Library => icons::library_icon(hex),
        SettingsSection::Emulators => icons::layers_icon(hex),
        SettingsSection::Downloads => icons::download_icon(),
        SettingsSection::Wallpapers => icons::wallpaper_icon(),
        SettingsSection::Audio => icons::volume_icon(hex),
        SettingsSection::Language => icons::globe_icon(hex),
        SettingsSection::Controller => icons::gamepad_icon(),
        SettingsSection::Achievements => icons::trophy_icon(hex),
        SettingsSection::Performance => icons::moon_icon(hex),
        SettingsSection::Advanced=>icons::sliders_icon(hex),
        SettingsSection::SetupData => icons::folder_icon(),
    }
}

fn item_title(item: StudioItem, lang: Lang) -> &'static str {
    match item {
        StudioItem::CoverSize => i18n::t(lang, "Cover Size", "Dimensione copertine"),
        StudioItem::CornerRadius => i18n::t(lang, "Corner Roundness", "Angoli delle schede"),
        StudioItem::CardSpacing => i18n::t(lang, "Space Between Covers", "Spazio tra le schede"),
        StudioItem::SelectedPopOut => i18n::t(lang, "Selected Cover Pop-Out", "Ingrandimento al centro"),
        StudioItem::CoverShapeAndTitles => {
            i18n::t(lang, "Card Shape & Title Size", "Proporzioni e Titoli")
        }
        StudioItem::AccentColor => i18n::t(lang, "Highlight Color", "Colore d'accento"),
        StudioItem::BackgroundStyle => i18n::t(lang, "Shelf Background", "Sfondo dello scaffale"),
        StudioItem::DisplayAndAnimations => {
            i18n::t(lang, "Fullscreen & Animations", "Schermo e Animazioni")
        }
        StudioItem::Library3dEnvironment => {
            i18n::t(lang, "3D Library Room", "Stanza Libreria 3D")
        }
        StudioItem::ClockTimeFormat => i18n::t(lang, "Show & Time Format", "Visibilità e Ora"),
        StudioItem::ClockDateAndStyle => i18n::t(lang, "Date & Style", "Data e Stile"),
        StudioItem::ClockSizeAndPosition => {
            i18n::t(lang, "Size & Screen Corner", "Grandezza e Posizione")
        }
        StudioItem::SortAndFilter => {
            i18n::t(lang, "Single Category Settings", "Opzioni Singola Categoria")
        }
        StudioItem::ManageShelves => {
            i18n::t(lang, "Shelf & Category Order", "Ordine Scaffali e Categorie")
        }
        StudioItem::StartupShelf => {
            i18n::t(lang, "Default Startup Shelf", "Scaffale all'avvio")
        }
        StudioItem::SteamSetup => "Steam",
        StudioItem::EpicStore => "Epic Games",
        StudioItem::GogStore => "GOG Galaxy",
        StudioItem::XboxStore => i18n::t(lang, "Xbox / Game Pass", "Xbox / Game Pass"),
        StudioItem::UbisoftStore => "Ubisoft Connect",
        StudioItem::EaStore => "EA App",
        StudioItem::MinecraftStore => "Minecraft",
        StudioItem::RockstarStore => "Rockstar Games",
        StudioItem::BattleNetStore => "Battle.net",
        StudioItem::RiotStore => "Riot Client",
        StudioItem::HoyoPlayStore => "HoYoPlay",
        StudioItem::ItchStore => "itch.io",
        StudioItem::RescanLibrary => {
            i18n::t(lang, "Rescan & Covers", "Scansione e Copertine")
        }
        StudioItem::ScanAndManualExe => {
            i18n::t(lang, "PC Scan & Custom .exe", "Scansione PC e .exe")
        }
        StudioItem::RestoreHiddenGames => {
            i18n::t(lang, "Restore Hidden Games", "Ripristina giochi nascosti")
        }
        StudioItem::EmulatorsAndScan => i18n::t(lang, "Auto-Detect Emulators", "Rileva Emulatori"),
        StudioItem::CustomRomFolders => {
            i18n::t(lang, "Custom Emulators & ROMs", "Emulatori e Cartelle ROM")
        }
        StudioItem::AutoScanSchedule => {
            i18n::t(lang, "Auto-Scan Schedule", "Scansione Automatica")
        }
        StudioItem::DownloadsTrackerPlanned => {
            i18n::t(lang, "Live Download Progress", "Download in Tempo Reale")
        }
        StudioItem::WallpaperQuality => {
            i18n::t(lang, "Resolution & Aspect Fit", "Risoluzione e Formato")
        }
        StudioItem::WallpaperSources => i18n::t(lang, "Search Sources", "Fonti di Ricerca"),
        StudioItem::SteamGridDbKey => i18n::t(lang, "SteamGridDB API Key", "Chiave SteamGridDB"),
        StudioItem::MutedReminders => {
            i18n::t(lang, "Muted Game Alerts", "Avvisi Disattivati")
        }
        StudioItem::AudioAndVolume => i18n::t(lang, "Sounds & Volume", "Suoni e Volume"),
        StudioItem::SoundPacks => i18n::t(lang, "UI Sound Packs", "Pacchetti Sonori UI"),
        StudioItem::Language => i18n::t(lang, "Interface Language", "Lingua dell'App"),
        StudioItem::ControllerAndInGame => {
            i18n::t(lang, "Force-Close Shortcut (L3+R3)", "Chiusura Rapida (L3+R3)")
        }
        StudioItem::ControllerPrompts => {
            i18n::t(lang, "Button Prompts & Layout", "Icone Tasti e Layout")
        }
        StudioItem::AchPopupStyle => {
            i18n::t(lang, "In-Game Pop-Ups & Style", "Stile Notifiche in Gioco")
        }
        StudioItem::AchPopupElements => {
            i18n::t(lang, "Pop-Up Elements & Pins", "Dettagli Notifica e Fissati")
        }
        StudioItem::AchTracking => {
            i18n::t(lang, "Live Tracking & Polling", "Aggiornamento e Filtri Live")
        }
        StudioItem::AchAccounts => {
            i18n::t(lang, "Achievement Accounts", "Account Obiettivi")
        }
        StudioItem::PauseWhilePlaying => {
            i18n::t(lang, "Speed & Memory Tuning", "Prestazioni e Memoria")
        }
        StudioItem::SteamLaunchBehavior => {
            i18n::t(lang, "Steam Launch Mode", "Modalità Avvio Steam")
        }
        StudioItem::PerformanceImpact => {
            i18n::t(lang, "Performance Impact Labels", "Etichette Impatto Prestazioni")
        }
        StudioItem::Troubleshooting=>i18n::t(lang,"Troubleshooting","Diagnostica"),
        StudioItem::Developer=>i18n::t(lang,"Developer Mode","Modalità sviluppatore"),
        StudioItem::SetupAndBackup => {
            i18n::t(lang, "Setup Wizard & Data Folder", "Configurazione e Cartella Dati")
        }
        StudioItem::FeedbackManager => {
            i18n::t(lang, "GitHub Feedback Manager", "Gestione Feedback GitHub")
        }
        StudioItem::LibraryBackupPlanned => {
            i18n::t(lang, "Backup & Export Library", "Backup ed Esportazione")
        }
    }
}

fn item_value(app: &GameshelfApp, item: StudioItem) -> String {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let wp = &app.config.wallpaper_search;
    let on_off = |b: bool| {
        if b {
            i18n::t(lang, "On", "Attivo").to_string()
        } else {
            i18n::t(lang, "Off", "Disattivo").to_string()
        }
    };
    let tbd = || i18n::t(lang, "WIP", "Presto").to_string();

    match item {
        StudioItem::CoverSize => format!("{}%", ap.cover_size),
        StudioItem::CornerRadius => format!("{} px", ap.radius),
        StudioItem::CardSpacing => format!("{} px", ap.spacing),
        StudioItem::SelectedPopOut => format!("{}%", ap.focus_scale),
        StudioItem::CoverShapeAndTitles => format!("{}% / {}%", ap.aspect, ap.title_scale),
        StudioItem::AccentColor => i18n::accent_label(lang, ap.accent).to_string(),
        StudioItem::BackgroundStyle => i18n::backdrop_label(lang, ap.backdrop_mode).to_string(),
        StudioItem::DisplayAndAnimations => on_off(app.config.display.start_fullscreen),
        StudioItem::Library3dEnvironment => tbd(),
        StudioItem::ClockTimeFormat => {
            if !ap.show_clock {
                i18n::t(lang, "Off", "Spento").to_string()
            } else if ap.clock24 {
                "24h".to_string()
            } else {
                "12h".to_string()
            }
        }
        StudioItem::ClockDateAndStyle => match ap.clock_date_mode {
            ClockDateMode::Off => i18n::t(lang, "Time only", "Solo ora").to_string(),
            ClockDateMode::Short => i18n::t(lang, "Short date", "Data breve").to_string(),
            ClockDateMode::Weekday => i18n::t(lang, "Weekday", "Giorno").to_string(),
        },
        StudioItem::ClockSizeAndPosition => match ap.clock_position {
            ClockPosition::TopRight => i18n::t(lang, "Top R", "Alto D").to_string(),
            ClockPosition::TopLeft => i18n::t(lang, "Top L", "Alto S").to_string(),
            ClockPosition::BottomRight => i18n::t(lang, "Bot R", "Basso D").to_string(),
        },
        StudioItem::SortAndFilter => {
            let s = app
                .config
                .ui
                .sorts
                .get(&app.sort_target_shelf_id)
                .copied()
                .unwrap_or(SortMode::Recent);
            i18n::sort_label(lang, s).to_string()
        }
        StudioItem::ManageShelves => format!(
            "{} {}",
            app.shelves.len(),
            i18n::t(lang, "shelves", "scaffali")
        ),
        StudioItem::StartupShelf => match app.config.ui.startup_shelf.as_str() {
            "" | "last" => i18n::t(lang, "Last Opened", "Ultimo aperto").to_string(),
            "all" | "home" => i18n::t(lang, "All Games", "Tutti i giochi").to_string(),
            "favorites" => i18n::t(lang, "Favorites", "Preferiti").to_string(),
            "uncategorized" => i18n::t(lang, "Uncategorized", "Senza categoria").to_string(),
            other => {
                if let Some(sh) = app.shelves.iter().find(|s| s.id == other) {
                    match lang {
                        Lang::En => sh.name_en.clone(),
                        Lang::It => sh.name_it.clone(),
                    }
                } else {
                    other.to_string()
                }
            }
        },
        StudioItem::SteamSetup => {
            if app.config.steam.enabled {
                let detected = app
                    .games
                    .iter()
                    .filter(|g| {
                        g.source == crate::model::GameSource::Steam
                            && !app.config.ui.hidden.contains(&g.id)
                    })
                    .count()
                    .max(app.steam_owned_count);
                if detected > 0 {
                    format!("{detected} {}", i18n::t(lang, "games", "giochi"))
                } else {
                    i18n::t(lang, "On", "Attivo").to_string()
                }
            } else {
                i18n::t(lang, "Off", "Disattivo").to_string()
            }
        }
        StudioItem::EpicStore => {
            if !app.config.stores.epic {
                i18n::t(lang, "Off", "Disattivo").to_string()
            } else if app.epic_connected {
                format!("{} · {}", i18n::t(lang, "Linked", "Collegato"), app.epic_owned_count)
            } else {
                i18n::t(lang, "Not linked", "Non collegato").to_string()
            }
        }
        StudioItem::GogStore => {
            if !app.config.stores.gog {
                i18n::t(lang, "Off", "Disattivo").to_string()
            } else if app.gog_connected {
                format!("{} · {}", i18n::t(lang, "Linked", "Collegato"), app.gog_owned_count)
            } else {
                i18n::t(lang, "Not linked", "Non collegato").to_string()
            }
        }
        StudioItem::XboxStore => {
            if !app.config.stores.xbox {
                i18n::t(lang, "Off", "Disattivo").to_string()
            } else if app.xbox_owned_count > 0 {
                format!("{}", app.xbox_owned_count)
            } else if app.config.stores.xbox_openxbl_key.trim().is_empty() {
                i18n::t(lang, "Local", "Locale").to_string()
            } else {
                i18n::t(lang, "Key set", "Chiave OK").to_string()
            }
        }
        StudioItem::UbisoftStore => {
            if !app.config.stores.ubisoft {
                i18n::t(lang, "Off", "Disattivo").to_string()
            } else if app.ubisoft_owned_count > 0 {
                format!("{}", app.ubisoft_owned_count)
            } else {
                i18n::t(lang, "Local", "Locale").to_string()
            }
        }
        StudioItem::EaStore => {
            if !app.config.stores.ea {
                i18n::t(lang, "Off", "Disattivo").to_string()
            } else if app.ea_owned_count > 0 {
                format!("{}", app.ea_owned_count)
            } else {
                i18n::t(lang, "Local", "Locale").to_string()
            }
        }
        StudioItem::MinecraftStore => {
            simple_launcher_badge(app, app.config.stores.minecraft, crate::model::GameSource::Minecraft, lang)
        }
        StudioItem::RockstarStore => {
            simple_launcher_badge(app, app.config.stores.rockstar, crate::model::GameSource::Rockstar, lang)
        }
        StudioItem::BattleNetStore => {
            simple_launcher_badge(app, app.config.stores.battlenet, crate::model::GameSource::BattleNet, lang)
        }
        StudioItem::RiotStore => {
            simple_launcher_badge(app, app.config.stores.riot, crate::model::GameSource::Riot, lang)
        }
        StudioItem::HoyoPlayStore => {
            simple_launcher_badge(app, app.config.stores.hoyoplay, crate::model::GameSource::HoyoPlay, lang)
        }
        StudioItem::ItchStore => {
            simple_launcher_badge(app, app.config.stores.itch, crate::model::GameSource::Itch, lang)
        }
        StudioItem::RescanLibrary => {
            let n = app
                .games
                .iter()
                .filter(|g| !app.config.ui.hidden.contains(&g.id))
                .count();
            format!("{n} {}", i18n::t(lang, "games", "giochi"))
        }
        StudioItem::EmulatorsAndScan => on_off(app.config.emulators.auto_detect),
        StudioItem::CustomRomFolders => format!("{}", app.config.emulators.custom_emulators.len()),
        StudioItem::AutoScanSchedule => app.config.ui.auto_scan_schedule.label(lang).to_string(),
        StudioItem::ScanAndManualExe => i18n::t(lang, "Tools", "Strumenti").to_string(),
        StudioItem::RestoreHiddenGames => format!("{}", app.config.ui.hidden.len()),
        StudioItem::DownloadsTrackerPlanned => {
            let n = app.config.ui.pending_launcher_installs.len()
                + app.active_downloads.len();
            if n > 0 {
                format!("{n} active")
            } else {
                i18n::t(lang, "Ready", "Pronto").to_string()
            }
        }
        StudioItem::WallpaperQuality => wp.min_resolution.short_label(lang).to_string(),
        StudioItem::WallpaperSources => {
            if wp.include_web_wallpaper_search {
                "Web + API".to_string()
            } else {
                i18n::t(lang, "Store only", "Solo Store").to_string()
            }
        }
        StudioItem::SteamGridDbKey => {
            if wp.steamgriddb_api_key.trim().is_empty() {
                i18n::t(lang, "Not set", "Assente").to_string()
            } else {
                i18n::t(lang, "Ready", "Attiva").to_string()
            }
        }
        StudioItem::MutedReminders => format!("{}", muted_reminder_entries(app).len()),
        StudioItem::Language => match lang {
            Lang::En => "English".to_string(),
            Lang::It => "Italiano".to_string(),
        },
        StudioItem::AudioAndVolume => {
            if app.config.audio.sound_enabled {
                format!("{}%", (app.config.audio.volume * 100.0).round() as u16)
            } else {
                i18n::t(lang, "Muted", "Muto").to_string()
            }
        }
        StudioItem::SoundPacks => app.config.audio.sound_pack.label(lang).to_string(),
        StudioItem::ControllerAndInGame => on_off(app.config.launch.quit_combo_l3_r3),
        StudioItem::ControllerPrompts => match app.config.launch.prompt_override {
            PromptStyleOverride::Auto => i18n::t(lang, "Auto (Pad)", "Auto (Pad)").to_string(),
            PromptStyleOverride::Xbox => "Xbox".to_string(),
            PromptStyleOverride::PlayStation => "PS5 / PS".to_string(),
            PromptStyleOverride::Nintendo => "Nintendo".to_string(),
            PromptStyleOverride::KeyboardMouse => i18n::t(lang, "KB / Mouse", "Tastiera").to_string(),
        },
        StudioItem::AchPopupStyle => on_off(app.config.launch.ach_popups_enabled),
        StudioItem::AchPopupElements => format!(
            "{} pin",
            app.config.launch.max_pinned_achievements.clamp(1, 5)
        ),
        StudioItem::AchTracking => {
            if app.config.launch.ach_poll_secs == 0 {
                i18n::t(lang, "Off", "Spento").to_string()
            } else {
                format!("{}s", app.config.launch.ach_poll_secs)
            }
        }
        StudioItem::AchAccounts => {
            let n = (!app.config.stores.xbox_openxbl_key.trim().is_empty()) as usize
                + (!app.config.emulators.retroachievements_user.trim().is_empty()) as usize;
            format!("{n}/2")
        }
        StudioItem::PauseWhilePlaying => on_off(app.config.launch.true_sleep_mode),
        StudioItem::SteamLaunchBehavior => match app.config.launch.steam_launch_mode {
            SteamLaunchMode::FastestQuiet => i18n::t(lang, "Fastest", "Rapido").to_string(),
            SteamLaunchMode::QuietOnly => i18n::t(lang, "Quiet", "Silenzioso").to_string(),
            SteamLaunchMode::Normal => i18n::t(lang, "Normal", "Normale").to_string(),
        },
        StudioItem::PerformanceImpact => on_off(app.config.launch.show_perf_impact),
        StudioItem::Troubleshooting=>i18n::t(lang,"Local checks","Verifiche locali").to_owned(),
        #[cfg(feature="developer")]
        StudioItem::Developer=>on_off(app.tools.enabled),
        #[cfg(not(feature="developer"))]
        StudioItem::Developer=>i18n::t(lang,"Developer build","Edizione Dev").to_owned(),
        StudioItem::SetupAndBackup => i18n::t(lang, "Open", "Apri").to_string(),
        StudioItem::FeedbackManager => format!("{}", app.feedback_issues.len()),
        StudioItem::LibraryBackupPlanned => tbd(),
    }
}

pub fn view(app: &GameshelfApp, _tab: StudioTab) -> Element<'_, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let cur_item = selected_item(app);

    // Top Header (clean, no redundant Peek shelf button)
    let top_header = container(
        row![
            container(svg(icons::sliders_icon("#d8bcf7")).width(20).height(20))
                .width(38)
                .height(38)
                .center_x(38)
                .center_y(38)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.19, 0.15, 0.28))),
                    border: Border {
                        radius: 11.0.into(),
                        width: 1.0,
                        color: pal.accent_bright,
                    },
                    ..Default::default()
                }),
            text(i18n::t(lang, "Settings", "Impostazioni"))
                .size(21)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text("›")
                .size(18)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            text(section_label(app.studio_section, lang))
                .size(16.5)
                .font(theme::font_semibold())
                .color(Color::from_rgb(0.86, 0.81, 0.93)),
            text("›")
                .size(16)
                .font(theme::font_bold())
                .color(theme::TEXT_MUTED),
            text(item_title(cur_item, lang))
                .size(16.5)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            Space::with_width(Length::Fill),
            text(i18n::t(
                lang,
                "Changes save automatically",
                "Modifiche salvate automaticamente",
            ))
            .size(13.5)
            .font(theme::font_semibold())
            .color(theme::TEXT_MUTED),
            {
                let (pill_label, pill_msg, has_upd) = if let Some(upd) = &app.available_update {
                    (
                        match lang {
                            Lang::En => format!("UPDATE {}", upd.tag),
                            Lang::It => format!("AGGIORNA {}", upd.tag),
                        },
                        Message::OpenUpdateDialog,
                        true,
                    )
                } else {
                    (
                        format!("v{}", updater::APP_VERSION),
                        Message::CheckForUpdates,
                        false,
                    )
                };
                button(
                    text(pill_label)
                        .size(11.5)
                        .font(theme::font_bold())
                        .color(if has_upd {
                            Color::from_rgb(0.76, 0.98, 0.88)
                        } else {
                            Color::from_rgb(0.84, 0.80, 0.92)
                        }),
                )
                .padding([5, 11])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if has_upd {
                            Color::from_rgba(0.11, 0.29, 0.22, if hov { 0.95 } else { 0.84 })
                        } else {
                            Color::from_rgba(0.16, 0.125, 0.23, if hov { 0.95 } else { 0.82 })
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 999.0.into(),
                            width: 1.0,
                            color: if has_upd {
                                Color::from_rgba(0.455, 0.890, 0.678, 0.65)
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(pill_msg)
            },
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([15, 28])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.078, 0.063, 0.114))), // #14101d
        ..Default::default()
    });

    // COLUMN 1 (24%): Grouped Categories (high readability + yellow WIP badges)
    let groups: &[(&str, &str, &[SettingsSection])] = &[
        (
            "VISUALS",
            "ASPETTO",
            &[
                SettingsSection::Covers,
                SettingsSection::Display,
                SettingsSection::Clock,
            ],
        ),
        (
            "LIBRARY",
            "LIBRERIA",
            &[
                SettingsSection::ShelvesSort,
                SettingsSection::Library,
                SettingsSection::Emulators,
                SettingsSection::Downloads,
            ],
        ),
        ("MEDIA", "MEDIA", &[SettingsSection::Wallpapers]),
        (
            "SYSTEM",
            "SISTEMA",
            &[
                SettingsSection::Audio,
                SettingsSection::Language,
                SettingsSection::Controller,
                SettingsSection::Achievements,
                SettingsSection::Performance,
                SettingsSection::Advanced,
                SettingsSection::SetupData,
            ],
        ),
    ];

    let mut cats_col = column![].spacing(5);
    for (g_idx, (en_hdr, it_hdr, secs)) in groups.iter().enumerate() {
        if g_idx > 0 {
            cats_col = cats_col.push(Space::with_height(8));
        }
        cats_col = cats_col.push(
            container(
                text(i18n::t(lang, en_hdr, it_hdr))
                    .size(11.5)
                    .font(theme::font_bold())
                    .color(if app.studio_pane == StudioPane::Categories {
                        pal.accent_bright
                    } else {
                        theme::TEXT_MUTED
                    }),
            )
            .padding([2, 6]),
        );
        for &sec in *secs {
            let active = app.studio_section == sec;
            let focused = active && app.studio_pane == StudioPane::Categories && !app.studio_exit_focused;
            let ico = section_icon(sec, if active { "#ffffff" } else { "#b0a2c2" });
            let lbl = section_label(sec, lang);
            let wip_cnt = section_wip_count(sec);
            let all_wip = wip_cnt > 0 && wip_cnt >= section_items(sec).len();
            let mut cat_row = row![
                svg(ico).width(18).height(18),
                text(lbl)
                    .size(15.5)
                    .font(theme::font_bold())
                    .color(if active {
                        Color::WHITE
                    } else {
                        Color::from_rgb(0.80, 0.75, 0.87)
                    })
                    .width(Length::Fill),
            ]
            .spacing(11)
            .align_y(Alignment::Center);

            if wip_cnt > 0 {
                let badge_txt = if all_wip {
                    i18n::t(lang, "WIP", "PRESTO").to_string()
                } else {
                    format!("{wip_cnt} {}", i18n::t(lang, "WIP", "PRESTO"))
                };
                cat_row = cat_row.push(
                    container(
                        text(badge_txt)
                            .size(10)
                            .font(theme::font_bold())
                            .color(Color::from_rgb(0.992, 0.855, 0.365)),
                    )
                    .padding([3, 8])
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            0.961, 0.620, 0.043, 0.17,
                        ))),
                        border: Border {
                            radius: 999.0.into(),
                            width: 1.0,
                            color: Color::from_rgba(0.984, 0.749, 0.141, 0.52),
                        },
                        ..Default::default()
                    }),
                );
            }
            if active {
                cat_row = cat_row.push(
                    text("›")
                        .size(18)
                        .font(theme::font_bold())
                        .color(pal.accent_bright),
                );
            }

            cats_col = cats_col.push(
                button(
                    container(cat_row)
                        .height(Length::Fixed(46.0))
                        .center_y(46.0),
                )
                .width(Length::Fill)
                .padding([0, 13])
                .style(move |_, status| {
                    let hov = matches!(status, iced::widget::button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if active {
                            Color::from_rgb(0.18, 0.14, 0.26)
                        } else if hov {
                            Color::from_rgb(0.13, 0.10, 0.19)
                        } else {
                            Color::from_rgb(0.095, 0.075, 0.135)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 13.0.into(),
                            width: if focused { 2.2 } else if active { 1.3 } else { 1.0 },
                            color: if focused {
                                Color::WHITE
                            } else if active {
                                pal.accent_bright
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.06)
                            },
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::SelectSettingsSection(sec)),
            );
        }
    }

    let exit_focused = app.studio_pane == StudioPane::Categories && app.studio_exit_focused;
    let exit_footer = container(
        button(
            row![
                svg(icons::power_icon("#fda4af")).width(16).height(16),
                text(i18n::t(lang, "EXIT GAMESHELF", "ESCI DA GAMESHELF"))
                    .size(13)
                    .font(theme::font_bold())
                    .color(if exit_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgb(0.992, 0.72, 0.76)
                    }),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([11, 14])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    0.863,
                    0.149,
                    0.267,
                    if exit_focused {
                        0.36
                    } else if hov {
                        0.28
                    } else {
                        0.16
                    },
                ))),
                text_color: Color::WHITE,
                border: Border {
                    radius: 12.0.into(),
                    width: if exit_focused { 2.2 } else { 1.0 },
                    color: if exit_focused {
                        Color::WHITE
                    } else {
                        Color::from_rgba(0.984, 0.443, 0.522, if hov { 0.72 } else { 0.36 })
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::RequestExitApp),
    )
    .padding([10, 16])
    .width(Length::Fill);

    let pane1 = container(
        column![
            hidden_vscroll(container(cats_col).padding([18, 16]).width(Length::Fill))
                .height(Length::Fill),
            exit_footer,
        ]
        .height(Length::Fill),
    )
    .width(Length::FillPortion(24))
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.071, 0.055, 0.102))), // #120e1a
        ..Default::default()
    });

    // COLUMN 2 (26%): Fixed-size Setting Options (never resize/jump, yellow WIP pills on upcoming items)
    let items = section_items(app.studio_section);
    let mut items_col = column![
        text(i18n::t(lang, "OPTIONS", "OPZIONI"))
            .size(12)
            .font(theme::font_bold())
            .color(if app.studio_pane == StudioPane::Items {
                pal.accent_bright
            } else {
                theme::TEXT_MUTED
            }),
        Space::with_height(4),
    ]
    .spacing(10);

    for (idx, &it) in items.iter().enumerate() {
        let selected = app.studio_item_idx == idx;
        let focused = selected && app.studio_pane == StudioPane::Items;
        let val = item_value(app, it);
        let planned = is_planned_item(it);
        let badge: Element<'_, Message> = if planned {
            container(
                text(i18n::t(lang, "WIP", "PRESTO"))
                    .size(11.5)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.992, 0.855, 0.365)),
            )
            .padding([5, 11])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    0.961, 0.620, 0.043, 0.17,
                ))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(0.984, 0.749, 0.141, 0.55),
                },
                ..Default::default()
            })
            .into()
        } else {
            let is_dimmed = !selected && it == StudioItem::RestoreHiddenGames;
            container(
                text(val)
                    .size(13)
                    .font(theme::font_bold())
                    .color(if selected {
                        Color::WHITE
                    } else if is_dimmed {
                        Color::from_rgba(0.68, 0.64, 0.76, 0.68)
                    } else {
                        pal.accent_bright
                    })
                    .wrapping(Wrapping::None),
            )
            .padding([5, 11])
            .style(move |_| container::Style {
                background: Some(Background::Color(if selected {
                    Color::from_rgb(0.28, 0.21, 0.40)
                } else if is_dimmed {
                    Color::from_rgb(0.125, 0.098, 0.175)
                } else {
                    Color::from_rgb(0.16, 0.125, 0.23)
                })),
                border: Border {
                    radius: 9.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, if is_dimmed { 0.06 } else { 0.11 }),
                },
                ..Default::default()
            })
            .into()
        };

        let is_dimmed_title = !selected && it == StudioItem::RestoreHiddenGames;
        let mut item_row = row![
            text(item_title(it, lang))
                .size(15.5)
                .font(theme::font_bold())
                .color(if selected {
                    Color::WHITE
                } else if is_dimmed_title {
                    Color::from_rgba(0.66, 0.62, 0.74, 0.70)
                } else {
                    Color::from_rgb(0.86, 0.81, 0.92)
                })
                .wrapping(Wrapping::None)
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if let Some(impact) = perf_impact_badge(it, app.config.launch.show_perf_impact, lang) {
            item_row = item_row.push(impact);
        }
        item_row = item_row.push(badge);

        items_col = items_col.push(
            button(
                container(item_row)
                    .height(Length::Fixed(62.0))
                    .center_y(62.0),
            )
            .width(Length::Fill)
            .padding([0, 17])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgb(0.185, 0.145, 0.265)
                    } else if hov {
                        Color::from_rgb(0.145, 0.115, 0.21)
                    } else {
                        Color::from_rgb(0.115, 0.092, 0.168)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 13.0.into(),
                        width: if focused { 2.2 } else if selected { 1.3 } else { 1.0 },
                        color: if focused {
                            Color::WHITE
                        } else if selected {
                            pal.accent_bright
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.07)
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SelectStudioItem(idx)),
        );
    }

    let pane2 = container(
        hidden_vscroll(container(items_col).padding([20, 18]).width(Length::Fill))
            .height(Length::Fill),
    )
    .width(Length::FillPortion(26))
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.086, 0.067, 0.125))), // #161120
        ..Default::default()
    });

    // COLUMN 3 (50%): Dedicated Giant Control & Custom M1 Preview Stage (Zero visible scrollbar)
    let stage_content = view_stage(app, cur_item);
    let pane3 = container(
        hidden_vscroll(container(stage_content).padding([26, 32]).width(Length::Fill))
            .height(Length::Fill),
    )
    .width(Length::FillPortion(50))
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.063, 0.047, 0.094))), // #100c18
        ..Default::default()
    });

    // Dynamic Contextual Footer (176px left margin keeps Feedback [R3] completely clear)
    let mut footer_items = vec![prompts::tab_pair(
        app.controller_brand,
        i18n::t(lang, "Category", "Categoria"),
        pal.accent_bright,
        13.0,
    )];
    match app.studio_pane {
        StudioPane::Categories => {
            footer_items.push(prompts::pair(
                app.controller_brand,
                PromptBtn::Confirm,
                i18n::t(lang, "Open options", "Apri opzioni"),
                pal.accent_bright,
                13.0,
            ));
            footer_items.push(prompts::pair(
                app.controller_brand,
                PromptBtn::Back,
                i18n::t(lang, "Close", "Chiudi"),
                pal.accent_bright,
                13.0,
            ));
        }
        StudioPane::Items => {
            let act_lbl = if is_quick_toggle_item(cur_item) {
                i18n::t(lang, "Toggle", "Attiva/Disattiva")
            } else {
                i18n::t(lang, "Edit", "Modifica")
            };
            footer_items.push(prompts::pair(
                app.controller_brand,
                PromptBtn::Confirm,
                act_lbl,
                pal.accent_bright,
                13.0,
            ));
            footer_items.push(prompts::pair(
                app.controller_brand,
                PromptBtn::Back,
                i18n::t(lang, "Categories", "Categorie"),
                pal.accent_bright,
                13.0,
            ));
        }
        StudioPane::Stage => {
            footer_items.push(prompts::pair(
                app.controller_brand,
                PromptBtn::Confirm,
                i18n::t(lang, "Select / Toggle", "Conferma"),
                pal.accent_bright,
                13.0,
            ));
            footer_items.push(prompts::pair(
                app.controller_brand,
                PromptBtn::Back,
                i18n::t(lang, "Options list", "Elenco opzioni"),
                pal.accent_bright,
                13.0,
            ));
        }
    }

    let footer = container(
        row![
            prompts::footer_bar(footer_items, 1.0),
            Space::with_width(Length::Fill),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding {
        top: 13.0,
        right: 28.0,
        bottom: 13.0,
        left: 28.0,
    })
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.078, 0.063, 0.114))),
        ..Default::default()
    });

    let root = container(
        column![
            top_header,
            row![pane1, pane2, pane3]
                .width(Length::Fill)
                .height(Length::Fill),
            footer,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.063, 0.047, 0.094))),
        ..Default::default()
    });

    // Block all pointer hit-testing from passing through to the Top Bar / shelf underneath
    opaque(root).into()
}

fn planned_badge<'a>(lang: Lang) -> Element<'a, Message> {
    container(
        text(i18n::t(lang, "TO BE IMPLEMENTED", "DA IMPLEMENTARE"))
            .size(11.5)
            .font(theme::font_bold())
            .color(Color::from_rgb(0.988, 0.827, 0.302)),
    )
    .padding([4, 10])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.961, 0.620, 0.043, 0.15))),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: Color::from_rgba(0.984, 0.749, 0.141, 0.45),
        },
        ..Default::default()
    })
    .into()
}

fn planned_feature_card<'a>(
    title: impl Into<String>,
    subtitle: impl Into<String>,
    lang: Lang,
) -> Element<'a, Message> {
    container(
        row![
            column![
                text(title.into())
                    .size(16)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                text(subtitle.into())
                    .size(13.5)
                    .line_height(1.45)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4)
            .width(Length::Fill),
            planned_badge(lang),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([16, 18])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.112, 0.090, 0.160))),
        border: Border {
            radius: 13.0.into(),
            width: 1.0,
            color: Color::from_rgba(0.984, 0.749, 0.141, 0.28),
        },
        ..Default::default()
    })
    .into()
}

fn stage_row<'a>(
    app: &GameshelfApp,
    ctrl_idx: usize,
    label: impl Into<String>,
    subtitle: Option<String>,
    right_ctrl: Element<'a, Message>,
) -> Element<'a, Message> {
    let focused = app.studio_pane == StudioPane::Stage && app.studio_stage_idx == ctrl_idx;

    let mut left_col = column![
        text(label.into())
            .size(16.5)
            .font(theme::font_bold())
            .color(Color::WHITE),
    ]
    .spacing(4)
    .width(Length::Fill);
    if let Some(sub) = subtitle {
        left_col = left_col.push(
            text(sub)
                .size(13)
                .line_height(1.4)
                .color(theme::TEXT_MUTED),
        );
    }

    container(
        row![left_col, right_ctrl]
            .spacing(16)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([15, 18])
    .style(move |_| container::Style {
        background: Some(Background::Color(if focused {
            Color::from_rgb(0.185, 0.145, 0.265)
        } else {
            Color::from_rgb(0.125, 0.098, 0.175)
        })),
        border: Border {
            radius: 13.0.into(),
            width: if focused { 2.2 } else { 1.0 },
            color: if focused {
                Color::WHITE
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            },
        },
        ..Default::default()
    })
    .into()
}

fn stage_row_stacked<'a>(
    app: &GameshelfApp,
    ctrl_idx: usize,
    label: impl Into<String>,
    subtitle: Option<String>,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let focused = app.studio_pane == StudioPane::Stage && app.studio_stage_idx == ctrl_idx;

    let mut head_col = column![
        text(label.into())
            .size(16.5)
            .font(theme::font_bold())
            .color(Color::WHITE),
    ]
    .spacing(4)
    .width(Length::Fill);
    if let Some(sub) = subtitle {
        head_col = head_col.push(
            text(sub)
                .size(13)
                .line_height(1.4)
                .color(theme::TEXT_MUTED),
        );
    }

    container(
        column![head_col, control]
            .spacing(10)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([15, 18])
    .style(move |_| container::Style {
        background: Some(Background::Color(if focused {
            Color::from_rgb(0.185, 0.145, 0.265)
        } else {
            Color::from_rgb(0.125, 0.098, 0.175)
        })),
        border: Border {
            radius: 13.0.into(),
            width: if focused { 2.2 } else { 1.0 },
            color: if focused {
                Color::WHITE
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            },
        },
        ..Default::default()
    })
    .into()
}

fn toggle_switch<'a>(on: bool, on_press: Message) -> Element<'a, Message> {
    let mint = Color::from_rgb(0.494, 0.886, 0.659);
    let knob = container(Space::with_width(24).height(24)).style(move |_| container::Style {
        background: Some(Background::Color(if on {
            mint
        } else {
            Color::from_rgb(0.86, 0.82, 0.91)
        })),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let inner = if on {
        row![Space::with_width(Length::Fill), knob].align_y(Alignment::Center)
    } else {
        row![knob, Space::with_width(Length::Fill)].align_y(Alignment::Center)
    };

    button(inner)
        .width(62)
        .height(34)
        .padding(4)
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if on {
                    Color::from_rgb(0.14, 0.27, 0.21)
                } else if hov {
                    Color::from_rgb(0.22, 0.19, 0.29)
                } else {
                    Color::from_rgb(0.18, 0.15, 0.23)
                })),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.6,
                    color: if on {
                        mint
                    } else if hov {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.34)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                    },
                },
                ..Default::default()
            }
        })
        .on_press(on_press)
        .into()
}

fn segmented_bar<'a>(
    options: Vec<(String, bool, Message)>,
    preset: AccentPreset,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    let mut r = row![].spacing(4).align_y(Alignment::Center);
    for (lbl, selected, msg) in options {
        r = r.push(
            button(
                container(
                    text(lbl)
                        .size(13.5)
                        .font(theme::font_bold())
                        .wrapping(Wrapping::None)
                        .color(if selected {
                            Color::WHITE
                        } else {
                            theme::TEXT_MUTED
                        }),
                )
                .height(Length::Fixed(30.0))
                .center_y(30.0),
            )
            .padding([0, 13])
            .style(move |_, status| {
                let hov = matches!(status, iced::widget::button::Status::Hovered);
                button::Style {
                    background: if selected {
                        Some(Background::Color(Color::from_rgb(
                            (0.25 + pal.accent.r * 0.28).min(0.64),
                            (0.18 + pal.accent.g * 0.24).min(0.56),
                            (0.38 + pal.accent.b * 0.30).min(0.76),
                        )))
                    } else if hov {
                        Some(Background::Color(Color::from_rgb(0.17, 0.14, 0.23)))
                    } else {
                        None
                    },
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 8.0.into(),
                        width: if selected { 1.1 } else { 0.0 },
                        color: pal.accent_bright,
                    },
                    ..Default::default()
                }
            })
            .on_press(msg),
        );
    }

    container(r)
        .padding(4)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.071, 0.055, 0.102))),
            border: Border {
                radius: 11.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
            },
            ..Default::default()
        })
        .into()
}

struct SpinnerCanvas {
    phase: f32,
    color: Color,
}

impl canvas::Program<Message> for SpinnerCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = iced::Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let r = (bounds.width.min(bounds.height) * 0.5 - 2.0).max(3.0);
        frame.stroke(
            &canvas::Path::circle(center, r),
            canvas::Stroke::default()
                .with_width(2.0)
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.18)),
        );
        let a0 = self.phase;
        let arc = canvas::Path::new(|b| {
            let steps = 10;
            let span = 2.4_f32;
            for i in 0..=steps {
                let a = a0 + span * (i as f32 / steps as f32);
                let pt = iced::Point::new(center.x + r * a.cos(), center.y + r * a.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
        });
        frame.stroke(
            &arc,
            canvas::Stroke::default()
                .with_width(2.2)
                .with_color(self.color),
        );
        vec![frame.into_geometry()]
    }
}

fn action_tactile_button<'a>(
    app: &GameshelfApp,
    action_id: crate::state::SettingsActionId,
    icon: Option<svg::Handle>,
    idle_label: impl Into<String>,
    busy_label: &'a str,
    variant: BtnVariant,
    preset: AccentPreset,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    if app.settings_busy.contains_key(&action_id) {
        let spinner = canvas::Canvas::new(SpinnerCanvas {
            phase: (app.wave_time * 7.5) % std::f32::consts::TAU,
            color: pal.accent_bright,
        })
        .width(15)
        .height(15);
        return button(
            row![
                spinner,
                text(busy_label)
                    .size(14)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([9, 16])
        .style(move |_, _| button::Style {
            background: Some(Background::Color(Color::from_rgba(
                pal.accent.r,
                pal.accent.g,
                pal.accent.b,
                0.22,
            ))),
            text_color: Color::WHITE,
            border: Border {
                radius: 10.0.into(),
                width: 1.2,
                color: pal.accent_bright,
            },
            ..Default::default()
        })
        .into();
    }

    if let Some((done_txt, _)) = app.settings_done.get(&action_id) {
        let mint = Color::from_rgb(0.49, 0.89, 0.77);
        return button(
            row![
                svg(icons::check_small_icon("#7de3c4"))
                    .width(14)
                    .height(14),
                text(done_txt.clone())
                    .size(14)
                    .font(theme::font_bold())
                    .color(mint),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 16])
        .style(move |_, _| button::Style {
            background: Some(Background::Color(Color::from_rgba(0.49, 0.89, 0.77, 0.16))),
            text_color: mint,
            border: Border {
                radius: 10.0.into(),
                width: 1.2,
                color: mint,
            },
            ..Default::default()
        })
        .on_press_maybe(msg)
        .into();
    }

    tactile_button(icon, idle_label, variant, preset, msg)
}

fn tactile_button<'a>(
    icon: Option<svg::Handle>,
    label: impl Into<String>,
    variant: BtnVariant,
    preset: AccentPreset,
    msg: Option<Message>,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    let enabled = msg.is_some();
    let txt_color = match (enabled, variant) {
        (false, _) => Color::from_rgba(
            theme::TEXT_MUTED.r,
            theme::TEXT_MUTED.g,
            theme::TEXT_MUTED.b,
            0.50,
        ),
        (true, BtnVariant::Danger) => Color::from_rgb(1.0, 0.72, 0.77),
        (true, BtnVariant::Amber) => Color::from_rgb(0.992, 0.855, 0.365),
        (true, _) => Color::WHITE,
    };

    let mut content = row![].spacing(8).align_y(Alignment::Center);
    if let Some(ico) = icon {
        content = content.push(svg(ico).width(16).height(16));
    }
    content = content.push(
        text(label.into())
            .size(14)
            .font(theme::font_bold())
            .wrapping(Wrapping::None)
            .color(txt_color),
    );

    let btn = button(
        container(content)
            .height(Length::Fixed(36.0))
            .center_y(36.0),
    )
    .padding([0, 16])
        .style(move |_, status| {
            let hov = enabled && matches!(status, iced::widget::button::Status::Hovered);
            let bg = match (enabled, variant) {
                (false, _) => Color::from_rgb(0.13, 0.11, 0.17),
                (true, BtnVariant::Primary) => Color::from_rgb(
                    (0.25 + pal.accent.r * 0.25).min(0.62),
                    (0.18 + pal.accent.g * 0.22).min(0.55),
                    (0.38 + pal.accent.b * 0.28).min(0.75),
                ),
                (true, BtnVariant::Amber) => {
                    if hov {
                        Color::from_rgb(0.28, 0.21, 0.10)
                    } else {
                        Color::from_rgb(0.21, 0.16, 0.08)
                    }
                }
                (true, BtnVariant::Danger) => {
                    if hov {
                        Color::from_rgb(0.30, 0.14, 0.18)
                    } else {
                        Color::from_rgb(0.23, 0.12, 0.15)
                    }
                }
                (true, BtnVariant::Normal) => {
                    if hov {
                        Color::from_rgb(0.24, 0.19, 0.33)
                    } else {
                        Color::from_rgb(0.18, 0.145, 0.25)
                    }
                }
            };
            let border_c = match (enabled, hov, variant) {
                (false, _, _) => Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                (true, true, BtnVariant::Amber) => Color::from_rgb(0.992, 0.820, 0.280),
                (true, false, BtnVariant::Amber) => Color::from_rgba(0.984, 0.749, 0.141, 0.46),
                (true, true, BtnVariant::Danger) => Color::from_rgb(0.984, 0.522, 0.600),
                (true, false, BtnVariant::Danger) => Color::from_rgba(0.984, 0.522, 0.600, 0.45),
                (true, true, _) => Color::WHITE,
                (true, false, BtnVariant::Primary) => pal.accent_bright,
                (true, false, BtnVariant::Normal) => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: txt_color,
                border: Border {
                    radius: 11.0.into(),
                    width: 1.2,
                    color: border_c,
                },
                ..Default::default()
            }
        });

    match msg {
        Some(m) => btn.on_press(m).into(),
        None => btn.into(),
    }
}

/// Renders rich prose where tuples marked `true` are real pressable app functions/buttons
/// highlighted in **BOLD ALL CAPS**.
fn action_rich_text<'a>(
    segments: &[(&'a str, bool)],
    size: f32,
    line_h: f32,
    normal_color: Color,
) -> Element<'a, Message> {
    let mut spans: Vec<iced::widget::text::Span<'a, Message, iced::Font>> =
        Vec::with_capacity(segments.len());
    for &(txt, is_btn) in segments {
        if is_btn {
            spans.push(
                span(txt.to_string())
                    .font(theme::font_bold())
                    .color(Color::WHITE),
            );
        } else {
            spans.push(span(txt.to_string()).color(normal_color));
        }
    }
    rich_text(spans)
        .size(size)
        .line_height(line_h)
        .into()
}

fn caution_banner<'a>(
    title: impl Into<String>,
    body_segments: &[(&'a str, bool)],
) -> Element<'a, Message> {
    container(
        row![
            container(svg(icons::warning_icon("#fde68a")).width(17).height(17))
                .width(32)
                .height(32)
                .center_x(32)
                .center_y(32)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.961, 0.620, 0.043, 0.18,
                    ))),
                    border: Border {
                        radius: 9.0.into(),
                        width: 1.0,
                        color: Color::from_rgba(0.984, 0.749, 0.141, 0.48),
                    },
                    ..Default::default()
                }),
            column![
                text(title.into())
                    .size(13)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.992, 0.855, 0.365)),
                action_rich_text(
                    body_segments,
                    13.0,
                    1.45,
                    Color::from_rgb(0.90, 0.86, 0.94),
                ),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Start),
    )
    .width(Length::Fill)
    .padding([12, 15])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.961, 0.620, 0.043, 0.09,
        ))),
        border: Border {
            radius: 12.0.into(),
            width: 1.0,
            color: Color::from_rgba(0.984, 0.749, 0.141, 0.38),
        },
        ..Default::default()
    })
    .into()
}

pub fn hidden_vscroll<'a>(
    content: impl Into<Element<'a, Message>>,
) -> scrollable::Scrollable<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(0)
                .margin(0)
                .scroller_width(0),
        ))
        .style(|_, _| theme::invisible_scrollable_style())
}

pub fn is_scope_default(app: &GameshelfApp, scope: AppearanceResetScope) -> bool {
    let ap = &app.config.appearance;
    let dap = AppearanceConfig::default();
    let ddisp = DisplayConfig::default();
    match scope {
        AppearanceResetScope::CoverSize => ap.cover_size == dap.cover_size,
        AppearanceResetScope::CornerRadius => ap.radius == dap.radius,
        AppearanceResetScope::CardSpacing => ap.spacing == dap.spacing,
        AppearanceResetScope::SelectedPopOut => ap.focus_scale == dap.focus_scale,
        AppearanceResetScope::CoverShapeAndTitles => {
            ap.aspect == dap.aspect && ap.title_scale == dap.title_scale
        }
        AppearanceResetScope::AccentColor => ap.accent == dap.accent,
        AppearanceResetScope::BackgroundStyle => ap.backdrop_mode == dap.backdrop_mode,
        AppearanceResetScope::DisplayAndAnimations => {
            app.config.display.start_fullscreen == ddisp.start_fullscreen
                && ap.reduced_motion == dap.reduced_motion
        }
        AppearanceResetScope::ClockTimeFormat => {
            ap.show_clock == dap.show_clock
                && ap.clock24 == dap.clock24
                && ap.clock_show_seconds == dap.clock_show_seconds
        }
        AppearanceResetScope::ClockDateAndStyle => {
            ap.clock_date_mode == dap.clock_date_mode && ap.clock_style == dap.clock_style
        }
        AppearanceResetScope::ClockSizeAndPosition => {
            ap.clock_size == dap.clock_size && ap.clock_position == dap.clock_position
        }
    }
}

fn scope_reset_title(scope: AppearanceResetScope, lang: Lang) -> &'static str {
    match scope {
        AppearanceResetScope::CoverSize => {
            i18n::t(lang, "Reset Cover Size", "Ripristina dimensione copertine")
        }
        AppearanceResetScope::CornerRadius => {
            i18n::t(lang, "Reset Corner Roundness", "Ripristina angoli schede")
        }
        AppearanceResetScope::CardSpacing => {
            i18n::t(lang, "Reset Cover Spacing", "Ripristina spazio tra schede")
        }
        AppearanceResetScope::SelectedPopOut => {
            i18n::t(lang, "Reset Center Pop-Out", "Ripristina ingrandimento al centro")
        }
        AppearanceResetScope::CoverShapeAndTitles => {
            i18n::t(lang, "Reset Proportions & Titles", "Ripristina proporzioni e titoli")
        }
        AppearanceResetScope::AccentColor => {
            i18n::t(lang, "Reset Highlight Color", "Ripristina colore d'accento")
        }
        AppearanceResetScope::BackgroundStyle => {
            i18n::t(lang, "Reset Shelf Background", "Ripristina sfondo scaffale")
        }
        AppearanceResetScope::DisplayAndAnimations => {
            i18n::t(lang, "Reset Screen & Animations", "Ripristina schermo e animazioni")
        }
        AppearanceResetScope::ClockTimeFormat => {
            i18n::t(lang, "Reset Time Format", "Ripristina formato orario")
        }
        AppearanceResetScope::ClockDateAndStyle => {
            i18n::t(lang, "Reset Date & Style", "Ripristina data e stile")
        }
        AppearanceResetScope::ClockSizeAndPosition => {
            i18n::t(lang, "Reset Size & Position", "Ripristina grandezza e posizione")
        }
    }
}

fn scoped_reset_row<'a>(
    app: &GameshelfApp,
    ctrl_idx: usize,
    scope: AppearanceResetScope,
) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let already_default = is_scope_default(app, scope);
    let btn_lbl = if already_default {
        i18n::t(lang, "Already Default", "Già predefinito")
    } else {
        i18n::t(lang, "Reset", "Ripristina")
    };
    stage_row(
        app,
        ctrl_idx,
        scope_reset_title(scope, lang),
        Some(
            i18n::t(
                lang,
                "Resets only this option back to its factory value (asks first)",
                "Ripristina solo le impostazioni di questa scheda ai valori iniziali (con conferma)",
            )
            .to_string(),
        ),
        tactile_button(
            Some(icons::reset_icon(if already_default {
                "#7a7285"
            } else {
                "#fde68a"
            })),
            btn_lbl,
            BtnVariant::Amber,
            preset,
            (!already_default).then_some(Message::RequestScopedReset(scope)),
        ),
    )
}

fn big_slider<'a>(
    val: u16,
    range: std::ops::RangeInclusive<u16>,
    lbl: String,
    preset: AccentPreset,
    on_change: fn(u16) -> Message,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    row![
        container(
            slider(range, val, on_change)
                .style(move |_, _| theme::purple_slider_style(preset, false)),
        )
        .width(Length::Fill),
        container(
            text(lbl)
                .size(16)
                .font(theme::font_bold())
                .color(pal.accent_bright),
        )
        .padding([7, 15])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.157, 0.125, 0.220))),
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: pal.accent_bright,
            },
            ..Default::default()
        }),
    ]
    .spacing(16)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn stepper_pill<'a>(
    value_lbl: impl Into<String>,
    preset: AccentPreset,
    on_prev: Message,
    on_next: Message,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    let step_btn = |sym: &'static str, msg: Message| {
        button(
            text(sym)
                .size(16)
                .font(theme::font_bold())
                .color(pal.accent_bright),
        )
        .padding([5, 12])
        .style(move |_, status| {
            let hov = matches!(status, iced::widget::button::Status::Hovered);
            button::Style {
                background: if hov {
                    Some(Background::Color(Color::from_rgb(0.24, 0.19, 0.33)))
                } else {
                    None
                },
                text_color: Color::WHITE,
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(msg)
    };

    container(
        row![
            step_btn("‹", on_prev),
            text(value_lbl.into())
                .size(14.5)
                .font(theme::font_bold())
                .color(Color::WHITE),
            step_btn("›", on_next),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.071, 0.055, 0.102))),
        border: Border {
            radius: 11.0.into(),
            width: 1.0,
            color: pal.accent_bright,
        },
        ..Default::default()
    })
    .into()
}

fn styled_cover_specimen<'a>(
    w: f32,
    h: f32,
    rad: f32,
    focused: bool,
    preset: AccentPreset,
    center_lbl: Option<String>,
) -> Element<'a, Message> {
    let pal = theme::palette(preset);
    let center_el: Element<'a, Message> = if let Some(lbl) = center_lbl {
        container(
            text(lbl)
                .size(13)
                .font(theme::font_bold())
                .color(Color::WHITE),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .into()
    } else {
        container(Space::with_width(Length::Fill).height(6))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.35))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    };
    let inner_body = if focused {
        column![
            container(Space::with_width(Length::Fill).height(Length::FillPortion(62))).style(
                move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        pal.accent.r,
                        pal.accent.g,
                        pal.accent.b,
                        0.28,
                    ))),
                    border: Border {
                        radius: (rad - 3.0).max(2.0).into(),
                        width: 1.0,
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                    },
                    ..Default::default()
                }
            ),
            Space::with_height(Length::FillPortion(8)),
            center_el,
            Space::with_height(4),
            container(Space::with_width(w * 0.45).height(4)).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.18))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        ]
        .padding(8)
        .align_x(Alignment::Center)
    } else {
        column![
            Space::with_height(Length::Fill),
            container(Space::with_width(w * 0.52).height(4)).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        ]
        .padding(8)
        .align_x(Alignment::Center)
    };

    container(inner_body)
        .width(w)
        .height(h)
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(if focused {
                Color::from_rgb(0.19, 0.145, 0.29)
            } else {
                Color::from_rgb(0.125, 0.098, 0.185)
            })),
            border: Border {
                radius: rad.into(),
                width: if focused { 2.4 } else { 1.1 },
                color: if focused {
                    Color::WHITE
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                },
            },
            shadow: if focused {
                Shadow {
                    color: Color::from_rgba(
                        pal.accent_bright.r,
                        pal.accent_bright.g,
                        pal.accent_bright.b,
                        0.28,
                    ),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 20.0,
                }
            } else {
                Shadow::default()
            },
            ..Default::default()
        })
        .into()
}

fn m1_preview_shell<'a>(
    eyebrow: impl Into<String>,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let accent = Color::from_rgb(0.847, 0.737, 0.969);
    container(
        column![
            text(eyebrow.into())
                .size(11.5)
                .font(theme::font_bold())
                .color(accent),
            body,
        ]
        .spacing(14)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([18, 22])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.086, 0.067, 0.125))),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
        },
        ..Default::default()
    })
    .into()
}

fn m1_cover_size_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);
    let scale = (ap.cover_size as f32 / 100.0).clamp(0.75, 1.35);
    let side_w = (54.0 * scale).clamp(40.0, 74.0);
    let side_h = (side_w * 1.44).clamp(58.0, 108.0);
    let foc_w = (76.0 * scale).clamp(56.0, 104.0);
    let foc_h = (foc_w * 1.46).clamp(82.0, 152.0);
    let rad = ((ap.radius as f32) * 0.75).clamp(4.0, 22.0);

    let stage = row![
        container(
            row![
                styled_cover_specimen(side_w, side_h, rad * 0.85, false, ap.accent, None),
                styled_cover_specimen(
                    foc_w,
                    foc_h,
                    rad,
                    true,
                    ap.accent,
                    Some(format!("{}%", ap.cover_size)),
                ),
                styled_cover_specimen(side_w, side_h, rad * 0.85, false, ap.accent, None),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(166.0))
        .center_x(Length::Fill)
        .center_y(166.0),
        column![
            text(i18n::t(lang, "ACTIVE SCALE", "SCALA ATTIVA"))
                .size(11)
                .font(theme::font_bold())
                .color(theme::TEXT_MUTED),
            text(format!("{}%", ap.cover_size))
                .size(28)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            text(format!("{} × {} px", foc_w.round(), foc_h.round()))
                .size(12.5)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(4)
        .width(Length::Fixed(140.0)),
    ]
    .spacing(18)
    .align_y(Alignment::Center);

    m1_preview_shell(
        i18n::t(lang, "COVER SCALE SPECIMEN", "ANTEPRIMA GRANDEZZA COPERTINE"),
        stage.into(),
    )
}

struct CornerLoupeCanvas {
    radius: f32,
    preset: AccentPreset,
}

impl<M> canvas::Program<M> for CornerLoupeCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path, Stroke};
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = theme::palette(self.preset);

        // Subtle measurement grid
        let grid_col = Color::from_rgba(1.0, 1.0, 1.0, 0.055);
        for step in (20..bounds.width as i32).step_by(24) {
            let x = step as f32;
            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_width(1.0).with_color(grid_col),
            );
        }
        for step in (20..bounds.height as i32).step_by(24) {
            let y = step as f32;
            frame.stroke(
                &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                Stroke::default().with_width(1.0).with_color(grid_col),
            );
        }

        // Sharp 90-deg corner ghost reference (dashed corner ticks)
        let pad_x = 34.0;
        let pad_y = 24.0;
        let scaled_r = (self.radius * 2.35).clamp(8.0, 74.0);
        let ghost = Path::new(|b| {
            b.move_to(Point::new(pad_x, pad_y + 72.0));
            b.line_to(Point::new(pad_x, pad_y));
            b.line_to(Point::new(pad_x + 120.0, pad_y));
        });
        frame.stroke(
            &ghost,
            Stroke::default()
                .with_width(1.2)
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.22)),
        );

        // Zoomed rounded card body
        let card_rect = Path::rounded_rectangle(
            Point::new(pad_x, pad_y),
            Size::new(bounds.width - pad_x + 28.0, bounds.height - pad_y + 28.0),
            scaled_r.into(),
        );
        frame.fill(
            &card_rect,
            Color::from_rgba(pal.accent.r * 0.45 + 0.10, pal.accent.g * 0.40 + 0.08, pal.accent.b * 0.55 + 0.14, 0.92),
        );
        frame.stroke(
            &card_rect,
            Stroke::default().with_width(3.2).with_color(Color::WHITE),
        );

        // Inner glass rim & accent glow arc center marker
        let inner = Path::rounded_rectangle(
            Point::new(pad_x + 10.0, pad_y + 10.0),
            Size::new(bounds.width - pad_x + 18.0, bounds.height - pad_y + 18.0),
            (scaled_r - 8.0).max(2.0).into(),
        );
        frame.stroke(
            &inner,
            Stroke::default()
                .with_width(1.4)
                .with_color(Color::from_rgba(pal.accent_bright.r, pal.accent_bright.g, pal.accent_bright.b, 0.65)),
        );

        // Radius vector from corner arc center to edge
        let cx = pad_x + scaled_r;
        let cy = pad_y + scaled_r;
        let dot = Path::circle(Point::new(cx, cy), 4.0);
        frame.fill(&dot, pal.accent_bright);
        frame.stroke(
            &Path::line(Point::new(cx, cy), Point::new(pad_x + scaled_r * 0.29, pad_y + scaled_r * 0.29)),
            Stroke::default().with_width(1.8).with_color(pal.accent_bright),
        );

        vec![frame.into_geometry()]
    }
}

fn m1_corner_loupe_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);

    let tag = if ap.radius <= 10 {
        i18n::t(lang, "Crisp / Sharp", "Spigoli netti")
    } else if ap.radius <= 20 {
        i18n::t(lang, "Balanced Liquid Glass", "Equilibrato")
    } else {
        i18n::t(lang, "Ultra Soft Pill", "Molto morbido")
    };

    let loupe = container(
        canvas(CornerLoupeCanvas {
            radius: ap.radius as f32,
            preset: ap.accent,
        })
        .width(Length::Fixed(240.0))
        .height(Length::Fixed(152.0)),
    )
    .clip(true)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.055, 0.043, 0.082))),
        border: Border {
            radius: 14.0.into(),
            width: 1.2,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
        },
        ..Default::default()
    });

    m1_preview_shell(
        i18n::t(lang, "MACRO CORNER LOUPE", "LENTE D'INGRANDIMENTO ANGOLI"),
        row![
            loupe,
            column![
                text(format!("{} px", ap.radius))
                    .size(30)
                    .font(theme::font_bold())
                    .color(pal.accent_bright),
                text(tag)
                    .size(14.5)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                text(i18n::t(
                    lang,
                    "Shows the exact top-left corner curve compared against a 90° square corner.",
                    "Mostra la curvatura reale dell'angolo confrontata con uno spigolo vivo a 90°.",
                ))
                .size(13)
                .line_height(1.45)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .width(Length::Fill),
        ]
        .spacing(22)
        .align_y(Alignment::Center)
        .into(),
    )
}

struct GapRulerCanvas {
    gap: f32,
    preset: AccentPreset,
}

impl<M> canvas::Program<M> for GapRulerCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path, Stroke};
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = theme::palette(self.preset);
        let gap_w = (self.gap * 1.45).clamp(14.0, 96.0);
        let y = bounds.height * 0.5;
        let cx = bounds.width * 0.5;
        let x1 = cx - gap_w * 0.5;
        let x2 = cx + gap_w * 0.5;

        frame.stroke(
            &Path::line(Point::new(x1, y), Point::new(x2, y)),
            Stroke::default().with_width(2.4).with_color(pal.accent_bright),
        );
        for tx in [x1, x2] {
            frame.stroke(
                &Path::line(Point::new(tx, y - 8.0), Point::new(tx, y + 8.0)),
                Stroke::default().with_width(2.2).with_color(pal.accent_bright),
            );
        }
        vec![frame.into_geometry()]
    }
}

fn m1_spacing_caliper_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);
    let rad = ((ap.radius as f32) * 0.70).clamp(4.0, 20.0);
    let gap_visual = ((ap.spacing as f32) * 1.45).clamp(16.0, 98.0);

    let stage = column![
        row![
            styled_cover_specimen(84.0, 122.0, rad, true, ap.accent, None),
            column![
                container(
                    text(format!("{} px", ap.spacing))
                        .size(13)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                )
                .padding([4, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.24, 0.18, 0.36))),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: pal.accent_bright,
                    },
                    ..Default::default()
                }),
                canvas(GapRulerCanvas {
                    gap: ap.spacing as f32,
                    preset: ap.accent,
                })
                .width(Length::Fixed(gap_visual))
                .height(Length::Fixed(24.0)),
            ]
            .width(Length::Fixed(gap_visual))
            .align_x(Alignment::Center)
            .spacing(2),
            styled_cover_specimen(84.0, 122.0, rad, true, ap.accent, None),
        ]
        .align_y(Alignment::Center),
    ]
    .width(Length::Fill)
    .align_x(Alignment::Center);

    m1_preview_shell(
        i18n::t(lang, "SPACING CALIPER", "CALIBRO DISTANZA TRA SCHEDE"),
        container(stage)
            .width(Length::Fill)
            .height(Length::Fixed(148.0))
            .center_x(Length::Fill)
            .center_y(148.0)
            .into(),
    )
}

fn m1_popout_stage_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);
    let rad = ((ap.radius as f32) * 0.72).clamp(4.0, 20.0);
    let pop = (ap.focus_scale as f32 / 100.0).clamp(1.05, 1.40);
    let foc_w = (72.0 * pop).clamp(74.0, 106.0);
    let foc_h = (104.0 * pop).clamp(108.0, 148.0);

    let body = row![
        container(
            row![
                styled_cover_specimen(64.0, 94.0, rad * 0.85, false, ap.accent, None),
                styled_cover_specimen(
                    foc_w,
                    foc_h,
                    rad,
                    true,
                    ap.accent,
                    Some(format!("{}%", ap.focus_scale)),
                ),
                styled_cover_specimen(64.0, 94.0, rad * 0.85, false, ap.accent, None),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(164.0))
        .center_x(Length::Fill)
        .center_y(164.0),
        column![
            text(format!("+{}%", ap.focus_scale.saturating_sub(100)))
                .size(28)
                .font(theme::font_bold())
                .color(pal.accent_bright),
            text(i18n::t(lang, "Center elevation", "Rialzo centrale"))
                .size(14)
                .font(theme::font_bold())
                .color(Color::WHITE),
            text(i18n::t(
                lang,
                "Active card pops out cleanly above side neighbors.",
                "La scheda attiva emerge in avanti rispetto alle laterali.",
            ))
            .size(12.5)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(5)
        .width(Length::Fixed(165.0)),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    m1_preview_shell(
        i18n::t(lang, "DEPTH & FOCUS POP-OUT", "ZOOM E RILIEVO AL CENTRO"),
        body.into(),
    )
}

fn m1_shape_titles_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);
    let rad = ((ap.radius as f32) * 0.72).clamp(4.0, 20.0);
    let aspect = (ap.aspect as f32 / 100.0).clamp(0.65, 1.0);
    let card_h = 112.0;
    let card_w = (card_h * aspect).clamp(68.0, 114.0);
    let title_sz = (18.0 * (ap.title_scale as f32 / 100.0)).clamp(14.0, 24.0);

    let shape_label = if ap.aspect <= 74 {
        i18n::t(lang, "Tall Poster Box Art", "Formato Verticale Classico")
    } else if ap.aspect <= 88 {
        i18n::t(lang, "Wide Poster Tile", "Rettangolare Largo")
    } else {
        i18n::t(lang, "Near Square Tile", "Quasi Quadrato")
    };

    let specimen = column![
        styled_cover_specimen(card_w, card_h, rad, true, ap.accent, Some(format!("{}%", ap.aspect))),
        text(i18n::t(lang, "ACTION · ADVENTURE", "AZIONE · AVVENTURA"))
            .size(10.5)
            .font(theme::font_bold())
            .color(pal.accent_bright),
        text(i18n::t(lang, "Sample Game Title", "Titolo di Esempio"))
            .size(title_sz)
            .font(theme::font_bold())
            .color(Color::WHITE),
    ]
    .spacing(5)
    .align_x(Alignment::Center);

    m1_preview_shell(
        i18n::t(lang, "CARD ASPECT & TITLE SPECIMEN", "PROPORZIONI E TESTO TITOLI"),
        row![
            container(specimen)
                .width(Length::Fill)
                .center_x(Length::Fill),
            column![
                text(shape_label)
                    .size(14.5)
                    .font(theme::font_bold())
                    .color(Color::WHITE),
                text(format!(
                    "{}: {}%  ·  {}: {}%",
                    i18n::t(lang, "Ratio", "Proporzioni"),
                    ap.aspect,
                    i18n::t(lang, "Text", "Testo"),
                    ap.title_scale
                ))
                .size(13)
                .color(pal.accent_bright),
            ]
            .spacing(4)
            .width(Length::Fixed(185.0)),
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .into(),
    )
}

fn m1_accent_cluster_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);

    let active_tab = container(
        text(i18n::t(lang, "Active Shelf", "Scaffale Attivo"))
            .size(13)
            .font(theme::font_bold())
            .color(Color::WHITE),
    )
    .padding([7, 16])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(
            (0.24 + pal.accent.r * 0.24).min(0.62),
            (0.18 + pal.accent.g * 0.22).min(0.55),
            (0.36 + pal.accent.b * 0.28).min(0.75),
        ))),
        border: Border {
            radius: 999.0.into(),
            width: 1.5,
            color: pal.accent_bright,
        },
        ..Default::default()
    });

    let focus_card = container(
        text(i18n::accent_label(lang, ap.accent))
            .size(13.5)
            .font(theme::font_bold())
            .color(pal.accent_bright),
    )
    .padding([10, 18])
    .style(move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.16, 0.13, 0.23))),
        border: Border {
            radius: 12.0.into(),
            width: 2.0,
            color: pal.accent_bright,
        },
        ..Default::default()
    });

    let progress_bar = container(
        row![
            container(Space::with_width(Length::FillPortion(68)).height(8)).style(move |_| {
                container::Style {
                    background: Some(Background::Color(pal.accent_bright)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }),
            Space::with_width(Length::FillPortion(32)),
        ]
        .width(Length::Fill),
    )
    .width(Length::Fixed(180.0))
    .height(8)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    m1_preview_shell(
        i18n::t(lang, "LIVE ACCENT UI CLUSTER", "ELEMENTI CON IL COLORE SCELTO"),
        row![active_tab, focus_card, progress_bar]
            .spacing(16)
            .align_y(Alignment::Center)
            .into(),
    )
}

fn m1_backdrop_viewport_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);

    let wave_bg: Element<'_, Message> = canvas(DefaultThemeBackdrop {
        preset: ap.theme_preset,
        time: app.wave_time,
        parallax: 0.0,
    })
    .width(Length::Fill)
    .height(Length::Fixed(148.0))
    .into();

    let mode_overlay: Element<'_, Message> = match ap.backdrop_mode {
        BackdropMode::Game => container(
            row![
                styled_cover_specimen(52.0, 74.0, 10.0, true, ap.accent, None),
                column![
                    text(i18n::t(lang, "Game Wallpaper Layer", "Sfondo del gioco attivo"))
                        .size(15)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                    text(i18n::t(
                        lang,
                        "Fills screen behind covers with the active game's artwork",
                        "Mostra l'artwork del gioco selezionato a tutto schermo dietro le schede",
                    ))
                    .size(12.5)
                    .color(Color::from_rgb(0.86, 0.82, 0.94)),
                ]
                .spacing(4),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(148.0))
        .padding([16, 20])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                pal.accent.r * 0.25,
                pal.accent.g * 0.18,
                pal.accent.b * 0.34,
                0.55,
            ))),
            ..Default::default()
        })
        .into(),
        BackdropMode::Dark => container(
            text(i18n::t(lang, "Dimmed Purple Veil", "Viola scuro attenuato"))
                .size(16)
                .font(theme::font_bold())
                .color(Color::WHITE),
        )
        .width(Length::Fill)
        .height(Length::Fixed(148.0))
        .center_x(Length::Fill)
        .center_y(148.0)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.05, 0.04, 0.07, 0.62))),
            ..Default::default()
        })
        .into(),
        BackdropMode::Pure => container(
            text(i18n::t(lang, "Luminous Theme Waves", "Onde luminose del tema"))
                .size(16)
                .font(theme::font_bold())
                .color(pal.accent_bright),
        )
        .width(Length::Fill)
        .height(Length::Fixed(148.0))
        .center_x(Length::Fill)
        .center_y(148.0)
        .into(),
    };

    let viewport = container(stack![wave_bg, mode_overlay].width(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(148.0))
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 13.0.into(),
                width: 1.2,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            },
            ..Default::default()
        });

    m1_preview_shell(
        i18n::t(lang, "BACKDROP PREVIEW", "ANTEPRIMA SFONDO"),
        viewport.into(),
    )
}

struct MotionMonitorCanvas {
    time: f32,
    reduced_motion: bool,
    fullscreen: bool,
    preset: AccentPreset,
}

impl<M> canvas::Program<M> for MotionMonitorCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path, Stroke};
        let mut frame = Frame::new(renderer, bounds.size());
        let pal = theme::palette(self.preset);

        let track_y = bounds.height * 0.56;
        let phase = if self.reduced_motion {
            0.5
        } else {
            0.5 + 0.42 * (self.time * 2.2).sin()
        };

        // Track
        let track = Path::rounded_rectangle(
            Point::new(24.0, track_y - 3.0),
            Size::new((bounds.width - 48.0).max(20.0), 6.0),
            3.0.into(),
        );
        frame.fill(&track, Color::from_rgba(1.0, 1.0, 1.0, 0.12));

        // Gliding miniature card indicator
        let card_x = 28.0 + (bounds.width - 96.0).max(20.0) * phase;
        let card = Path::rounded_rectangle(
            Point::new(card_x, track_y - 26.0),
            Size::new(40.0, 52.0),
            8.0.into(),
        );
        frame.fill(&card, Color::from_rgb(0.28, 0.21, 0.42));
        frame.stroke(&card, Stroke::default().with_width(2.0).with_color(pal.accent_bright));

        // Fullscreen corner brackets when fullscreen enabled
        if self.fullscreen {
            let b_col = Color::from_rgb(0.494, 0.886, 0.659);
            let st = Stroke::default().with_width(2.2).with_color(b_col);
            let m = 10.0;
            let len = 14.0;
            let w = bounds.width;
            let h = bounds.height;
            for pts in [
                [(m, m + len), (m, m), (m + len, m)],
                [(w - m - len, m), (w - m, m), (w - m, m + len)],
                [(m, h - m - len), (m, h - m), (m + len, h - m)],
                [(w - m - len, h - m), (w - m, h - m), (w - m, h - m - len)],
            ] {
                let p = Path::new(|b| {
                    b.move_to(Point::new(pts[0].0, pts[0].1));
                    b.line_to(Point::new(pts[1].0, pts[1].1));
                    b.line_to(Point::new(pts[2].0, pts[2].1));
                });
                frame.stroke(&p, st);
            }
        }
        vec![frame.into_geometry()]
    }
}

fn m1_motion_monitor_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let full = app.config.display.start_fullscreen;
    let monitor = container(
        canvas(MotionMonitorCanvas {
            time: app.wave_time,
            reduced_motion: ap.reduced_motion,
            fullscreen: full,
            preset: ap.accent,
        })
        .width(Length::Fixed(240.0))
        .height(Length::Fixed(128.0)),
    )
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.055, 0.043, 0.082))),
        border: Border {
            radius: 12.0.into(),
            width: 1.5,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
        },
        ..Default::default()
    });

    m1_preview_shell(
        i18n::t(lang, "SCREEN & MOTION SPECIMEN", "SCHERMO E ANIMAZIONI"),
        row![
            monitor,
            column![
                text(if full {
                    i18n::t(lang, "Borderless Fullscreen", "Schermo Intero")
                } else {
                    i18n::t(lang, "Windowed Mode", "Finestra")
                })
                .size(15)
                .font(theme::font_bold())
                .color(Color::WHITE),
                text(if ap.reduced_motion {
                    i18n::t(lang, "Instant Snaps (Animations Off)", "Passaggi istantanei (Animazioni off)")
                } else {
                    i18n::t(lang, "Smooth 360 Hz Glide Active", "Scorrimento fluido attivo")
                })
                .size(13.5)
                .color(Color::from_rgb(0.494, 0.886, 0.659)),
            ]
            .spacing(6),
        ]
        .spacing(20)
        .align_y(Alignment::Center)
        .into(),
    )
}

fn m1_clock_hero_preview<'a>(app: &'a GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let ap = &app.config.appearance;
    let pal = theme::palette(ap.accent);

    let specimen: Element<'_, Message> = if !ap.show_clock {
        container(
            text(i18n::t(lang, "Clock Hidden", "Orologio Nascosto"))
                .size(20)
                .font(theme::font_bold())
                .color(theme::TEXT_MUTED),
        )
        .padding([12, 20])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
            },
            ..Default::default()
        })
        .into()
    } else {
        let scale = match ap.clock_size {
            ClockSize::Small => ClockStyle::Plain,
            _ => ap.clock_style,
        };
        let _ = scale;
        let scaled_ap = AppearanceConfig {
            clock_size: match ap.clock_size {
                ClockSize::Small => ClockSize::Medium,
                ClockSize::Medium => ClockSize::Large,
                ClockSize::Large => ClockSize::Large,
            },
            ..ap.clone()
        };
        topbar::render_clock_widget(&scaled_ap, lang, app.wave_time)
    };

    // 16:9 Screen Corner Radar showing exact screen corner placement
    let pill_badge = |active: bool| {
        container(
            text(if active { "12:00" } else { "" })
                .size(9.5)
                .font(theme::font_bold())
                .color(Color::from_rgb(0.10, 0.08, 0.14)),
        )
        .width(if active { 46 } else { 1 })
        .height(if active { 18 } else { 1 })
        .center_x(if active { 46 } else { 1 })
        .center_y(if active { 18 } else { 1 })
        .style(move |_| container::Style {
            background: if active {
                Some(Background::Color(pal.accent_bright))
            } else {
                None
            },
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
    };

    let radar = container(
        column![
            row![
                pill_badge(ap.show_clock && ap.clock_position == ClockPosition::TopLeft),
                Space::with_width(Length::Fill),
                pill_badge(ap.show_clock && ap.clock_position == ClockPosition::TopRight),
            ],
            Space::with_height(Length::Fill),
            row![
                Space::with_width(Length::Fill),
                container(Space::with_width(22).height(30)).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.09))),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                container(Space::with_width(28).height(38)).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.18))),
                    border: Border {
                        radius: 5.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                container(Space::with_width(22).height(30)).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.09))),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                Space::with_width(Length::Fill),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            Space::with_height(Length::Fill),
            row![
                Space::with_width(Length::Fill),
                pill_badge(ap.show_clock && ap.clock_position == ClockPosition::BottomRight),
            ],
        ]
        .padding(9)
        .height(Length::Fill),
    )
    .width(Length::Fixed(186.0))
    .height(Length::Fixed(106.0))
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.055, 0.043, 0.082))),
        border: Border {
            radius: 12.0.into(),
            width: 1.5,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
        },
        ..Default::default()
    });

    m1_preview_shell(
        i18n::t(lang, "LIVE CLOCK & SCREEN CORNER", "OROLOGIO DAL VIVO E POSIZIONE"),
        row![
            container(specimen).width(Length::Fill),
            radar,
        ]
        .spacing(18)
        .align_y(Alignment::Center)
        .into(),
    )
}

fn library_3d_preview_diorama<'a>(app: &GameshelfApp) -> Element<'a, Message> {
    let lang = app.config.language;
    let pal = theme::palette(app.config.appearance.accent);
    let sample_titles: Vec<String> = app
        .games
        .iter()
        .filter(|g| !app.config.ui.hidden.contains(&g.id))
        .take(6)
        .map(|g| g.title.chars().take(11).collect())
        .collect();

    let case_box = |idx: usize, tilted_hero: bool| -> Element<'_, Message> {
        let lbl = sample_titles
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Game {}", idx + 1));
        let (w, h) = if tilted_hero { (64.0, 86.0) } else { (28.0, 74.0) };
        container(
            container(
                text(lbl)
                    .size(if tilted_hero { 10.5 } else { 8.5 })
                    .font(theme::font_bold())
                    .color(Color::WHITE)
                    .align_x(Alignment::Center),
            )
            .width(w)
            .height(h)
            .padding(4)
            .center_x(w)
            .center_y(h),
        )
        .width(w)
        .height(h)
        .style(move |_| container::Style {
            background: Some(Background::Color(if tilted_hero {
                Color::from_rgb(0.28, 0.20, 0.42)
            } else {
                Color::from_rgb(
                    0.16 + (idx as f32 * 0.02),
                    0.12,
                    0.24 + ((idx % 3) as f32 * 0.03),
                )
            })),
            border: Border {
                radius: 5.0.into(),
                width: if tilted_hero { 1.8 } else { 1.0 },
                color: if tilted_hero {
                    pal.accent_bright
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                },
            },
            ..Default::default()
        })
        .into()
    };

    let shelf_plank = |cases: Element<'a, Message>| -> Element<'a, Message> {
        column![
            cases,
            container(Space::with_width(Length::Fill).height(8)).style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.23, 0.17, 0.31))),
                border: Border {
                    radius: 4.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                },
                ..Default::default()
            }),
        ]
        .spacing(0)
        .width(Length::Fill)
        .into()
    };

    let tier1 = shelf_plank(
        row![
            case_box(0, false),
            case_box(1, false),
            case_box(2, true),
            case_box(3, false),
        ]
        .spacing(10)
        .align_y(Alignment::End)
        .into(),
    );
    let tier2 = shelf_plank(
        row![
            case_box(4, false),
            case_box(5, false),
            container(
                text(i18n::t(lang, "3D Room View", "Vista Stanza 3D"))
                    .size(11)
                    .font(theme::font_bold())
                    .color(pal.accent_bright),
            )
            .padding([6, 12]),
        ]
        .spacing(12)
        .align_y(Alignment::End)
        .into(),
    );

    container(
        row![
            container(
                column![tier1, tier2]
                    .spacing(16)
                    .width(Length::Fill),
            )
            .width(Length::Fixed(270.0))
            .padding([16, 18])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.068, 0.052, 0.105))),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.2,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                },
                ..Default::default()
            }),
            column![
                text(i18n::t(lang, "CONCEPT · TO BE IMPLEMENTED", "ANTEPRIMA CONCETTO · DA IMPLEMENTARE"))
                    .size(11.5)
                    .font(theme::font_bold())
                    .color(Color::from_rgb(0.992, 0.855, 0.365)),
                text(i18n::t(
                    lang,
                    "Physical Virtual Library Room",
                    "Stanza con Scaffali Fisici",
                ))
                .size(18)
                .font(theme::font_bold())
                .color(Color::WHITE),
                text(i18n::t(
                    lang,
                    "Each shelf tier holds real 3D boxes matching your installed games and categories so you can browse like a real collection.",
                    "Ogni ripiano mostrerà le custodie reali dei tuoi giochi e delle tue categorie, come su una libreria fisica da esplorare.",
                ))
                .size(13.5)
                .line_height(1.45)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .width(Length::Fill),
        ]
        .spacing(22)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([18, 20])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.086, 0.067, 0.125))),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: Color::from_rgba(0.984, 0.749, 0.141, 0.24),
        },
        ..Default::default()
    })
    .into()
}

fn stage_box<'a>(app: &GameshelfApp, body: Element<'a, Message>) -> Element<'a, Message> {
    let pal = theme::palette(app.config.appearance.accent);
    let in_stage = app.studio_pane == StudioPane::Stage;
    container(body)
        .width(Length::Fill)
        .padding([22, 24])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.098, 0.078, 0.141))),
            border: Border {
                radius: 16.0.into(),
                width: if in_stage { 1.6 } else { 1.0 },
                color: if in_stage {
                    pal.accent_bright
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.10)
                },
            },
            ..Default::default()
        })
        .into()
}

fn perf_impact_badge(item: StudioItem, enabled: bool, lang: Lang) -> Option<Element<'static, Message>> {
    if !enabled {
        return None;
    }
    let (label, rgb): (&'static str, (f32, f32, f32)) = match item {
        StudioItem::BackgroundStyle
        | StudioItem::DisplayAndAnimations
        | StudioItem::Library3dEnvironment => (
            i18n::t(lang, "HIGH · GPU", "ALTO · GPU"),
            (0.973, 0.443, 0.443),
        ),
        StudioItem::WallpaperQuality
        | StudioItem::WallpaperSources
        | StudioItem::SteamSetup
        | StudioItem::EpicStore
        | StudioItem::GogStore
        | StudioItem::XboxStore
        | StudioItem::UbisoftStore
        | StudioItem::EaStore
        | StudioItem::MinecraftStore
        | StudioItem::RockstarStore
        | StudioItem::BattleNetStore
        | StudioItem::RiotStore
        | StudioItem::HoyoPlayStore
        | StudioItem::ItchStore
        | StudioItem::EmulatorsAndScan
        | StudioItem::AchPopupStyle
        | StudioItem::AchTracking
        | StudioItem::PauseWhilePlaying
        | StudioItem::SteamLaunchBehavior => (
            i18n::t(lang, "MED · RAM", "MEDIO · RAM"),
            (0.984, 0.749, 0.141),
        ),
        _ => (
            i18n::t(lang, "LOW · 0%", "BASSO · 0%"),
            (0.204, 0.827, 0.600),
        ),
    };
    Some(
        container(
            text(label)
                .size(10)
                .font(theme::font_bold())
                .color(Color::from_rgb(rgb.0, rgb.1, rgb.2)),
        )
        .padding([3, 7])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(rgb.0, rgb.1, rgb.2, 0.14))),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::from_rgba(rgb.0, rgb.1, rgb.2, 0.48),
            },
            ..Default::default()
        })
        .into(),
    )
}

fn view_stage<'a>(app: &'a GameshelfApp, item: StudioItem) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let ap = &app.config.appearance;
    let wp = &app.config.wallpaper_search;
    let in_stage = app.studio_pane == StudioPane::Stage;

    let stage_badge = container(
        text(i18n::t(lang, "DETAILS & CONTROLS", "DETTAGLI E CONTROLLI"))
            .size(12)
            .font(theme::font_bold())
            .color(if in_stage {
                Color::WHITE
            } else {
                pal.accent_bright
            }),
    )
    .padding([5, 13])
    .style(move |_| container::Style {
        background: Some(Background::Color(if in_stage {
            Color::from_rgb(0.28, 0.21, 0.41)
        } else {
            Color::from_rgb(0.15, 0.115, 0.22)
        })),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: pal.accent_bright,
        },
        ..Default::default()
    });

    let desc_el: Element<'_, Message> = match item {
        StudioItem::CoverSize => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Controls how large every game cover appears on your shelves. Larger covers read better from couch distance; smaller covers show more titles at once.",
                    "Regola la grandezza delle copertine sugli scaffali. Più grandi sono più comode dal divano; più piccole mostrano più giochi insieme.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::CornerRadius => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Adjusts how rounded the four corners of every game card appear across the shelf.",
                    "Regola quanto sono arrotondati gli angoli di tutte le copertine sugli scaffali.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::CardSpacing => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Sets the horizontal gap separating neighboring game covers on screen.",
                    "Imposta la distanza orizzontale tra una copertina e l'altra sullo scaffale.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::SelectedPopOut => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Controls how much larger the centered game pops forward compared to adjacent titles.",
                    "Decide quanto si ingrandisce la copertina selezionata al centro rispetto a quelle vicine.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::CoverShapeAndTitles => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Adjusts cover proportions (from tall vertical box art to square tiles) and scales the title text shown underneath.",
                    "Regola le proporzioni delle copertine (da verticale a quadrata) e la grandezza del titolo sotto la scheda.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::AccentColor => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Changes the signature accent color used for focused rims, sliders, pills, and active shelf tabs.",
                    "Cambia il colore principale usato per bordi attivi, cursori, pulsanti e schede selezionate.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::BackgroundStyle => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Switch between each game's real wallpaper behind the shelf, a darker tinted backdrop, or the animated theme background.",
                    "Scegli se mostrare lo sfondo reale del gioco selezionato, una tinta più scura oppure lo sfondo animato del tema.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::DisplayAndAnimations => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Open Gameshelf in borderless fullscreen on startup, or disable smooth carousel glides and crossfades for instant snaps.",
                    "Avvia Gameshelf a schermo intero senza bordi oppure disattiva scorrimenti e dissolvenze per passare subito da una scheda all'altra.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::Library3dEnvironment => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Upcoming interactive view: browse a virtual 3D room where your games sit on physical shelves matching your real library.",
                    "Funzione in arrivo: esplora una stanza 3D con i tuoi giochi disposti su veri scaffali fisici che rispecchiano la tua libreria.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::ClockTimeFormat => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Show or hide the live clock on the main shelf and switch between 12-hour (AM/PM) and 24-hour time with optional seconds.",
                    "Mostra o nascondi l'orologio sullo scaffale principale e scegli tra formato 12 ore, 24 ore e secondi visibili.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::ClockDateAndStyle => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Add today's date next to the clock and pick either a frosted pill frame or clean floating text.",
                    "Aggiungi la data di oggi vicino all'ora e scegli tra il riquadro a pillola o solo testo pulito.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::ClockSizeAndPosition => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Set how large the clock appears and move it to your preferred corner of the shelf screen.",
                    "Imposta la grandezza dell'orologio e scegli in quale angolo dello schermo posizionarlo.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::ManageShelves => match lang {
            Lang::En => action_rich_text(
                &[
                    ("First stop for organizing your top bar: reorder tabs Left/Right, toggle visibility, or add shelves with ", false),
                    ("+ NEW CATEGORY", true),
                    (" and ", false),
                    ("IMPORT STEAM TAGS", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Riordina le schede della barra in alto, scegli quali mostrare oppure aggiungine di nuove con ", false),
                    ("+ NUOVA CATEGORIA", true),
                    (" e ", false),
                    ("IMPORTA DA STEAM", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::SortAndFilter => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Configure every option for a single shelf or category in one place: Sort Order, Quick Filter, Visibility, Auto-Hide Empty (Uncategorized), plus ", false),
                    ("RENAME", true),
                    (" and ", false),
                    ("DELETE", true),
                    (" for custom categories.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Configura tutte le opzioni di un singolo scaffale o categoria in un posto solo: ordine, filtro rapido, visibilità, nascondi automatica se vuota, ", false),
                    ("RINOMINA", true),
                    (" ed ", false),
                    ("ELIMINA", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::StartupShelf => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Choose which shelf opens automatically whenever Gameshelf launches (Last Opened, All Games, Favorites, Uncategorized, or a custom category).",
                    "Scegli quale scaffale aprire automaticamente ogni volta che avvii Gameshelf (Ultimo aperto, Tutti i giochi, Preferiti, Senza categoria o una categoria).",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::SteamSetup => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Installed and cached Steam games are detected automatically offline — no API key needed. Installs use the Steam desktop client. Sign in to sync your cloud list, or press ", false),
                    ("SYNC NOW", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("I giochi Steam installati e presenti nella cache locale vengono rilevati automaticamente offline, senza chiave API. Per installare i giochi serve il client Steam. Accedi per sincronizzare la libreria online, oppure premi ", false),
                    ("SINCRONIZZA", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::EpicStore => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Sync installed Epic Games and your owned cloud library through Gameshelf's built-in sign-in window. Press ", false),
                    ("CONNECT", true),
                    (" once, then ", false),
                    ("SYNC NOW", true),
                    (" anytime.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Sincronizza i giochi Epic installati e la libreria cloud tramite la finestra integrata. Premi ", false),
                    ("COLLEGA", true),
                    (" una volta, poi ", false),
                    ("SINCRONIZZA", true),
                    (" quando vuoi.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::GogStore => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Sync installed GOG Galaxy titles and owned cloud games via Gameshelf's built-in sign-in window. Press ", false),
                    ("CONNECT", true),
                    (" and sign in seamlessly.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Sincronizza i titoli GOG Galaxy installati e la libreria cloud con l'accesso integrato. Premi ", false),
                    ("COLLEGA", true),
                    (" ed effettua il login.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::XboxStore => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Detect installed Xbox / Microsoft Store PC games automatically, and optionally sync your Xbox Live played history using a free ", false),
                    ("OPENXBL KEY", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Rileva automaticamente i giochi Xbox / Microsoft Store installati e sincronizza lo storico Xbox Live con una ", false),
                    ("CHIAVE OPENXBL", true),
                    (" gratuita.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::UbisoftStore => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Scan installed Ubisoft Connect titles automatically and pull owned cloud games from Playnite or GOG Galaxy via ", false),
                    ("IMPORT LIBRARIES", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Rileva automaticamente i giochi Ubisoft Connect installati e importa i titoli posseduti da Playnite o GOG Galaxy con ", false),
                    ("IMPORTA LIBRERIE", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::EaStore => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Scan installed EA App / Origin games and local caches, or import owned games via ", false),
                    ("IMPORT LIBRARIES", true),
                    (" and ", false),
                    ("ADD MANUALLY", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Scansiona i giochi EA App / Origin installati e le cache locali, oppure importa titoli posseduti con ", false),
                    ("IMPORTA LIBRERIE", true),
                    (" e ", false),
                    ("AGGIUNGI A MANO", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::MinecraftStore
        | StudioItem::RockstarStore
        | StudioItem::BattleNetStore
        | StudioItem::RiotStore
        | StudioItem::HoyoPlayStore
        | StudioItem::ItchStore => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Automatically detects installed games locally on every scan. Toggle scanning on/off or press ", false),
                    ("RESCAN LIBRARY", true),
                    (" to refresh.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Rileva automaticamente in locale i giochi installati ad ogni scansione. Attiva o disattiva il launcher oppure premi ", false),
                    ("SCANSIONA ORA", true),
                    (" per aggiornare.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::RescanLibrary => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Run ", false),
                    ("RESCAN LIBRARY", true),
                    (" to detect games across all enabled launchers, or ", false),
                    ("REFRESH COVERS", true),
                    (" to clear auto-fetched covers and download cleaner artwork.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Premi ", false),
                    ("SCANSIONA ORA", true),
                    (" per aggiornare tutti i launcher attivi, oppure ", false),
                    ("AGGIORNA COPERTINE", true),
                    (" per svuotare le copertine automatiche in cache e riscaricarle meglio.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::ScanAndManualExe => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Run ", false),
                    ("SCAN PC", true),
                    (" to detect standalone games & emulators (osu!, HoYoPlay, Start Menu), add any custom game ", false),
                    (".exe", true),
                    (" to any shelf, or click ", false),
                    ("ADD EMULATOR .EXE", true),
                    (" to auto-recognize Switch/console emulators and fetch online art & info.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Avvia ", false),
                    ("RICERCA SUL PC", true),
                    (" per trovare giochi ed emulatori (osu!, HoYoPlay, Menu Start), aggiungi un ", false),
                    (".exe", true),
                    (" in qualsiasi scaffale o premi ", false),
                    ("AGGIUNGI EMULATORE", true),
                    (" per riconoscere Switch/console e scaricare info, cover e sfondi.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::RestoreHiddenGames => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Lists every title you previously removed from your shelves using ", false),
                    ("HIDE", true),
                    (" inside ", false),
                    ("MANAGE GAME", true),
                    (". Pressing ", false),
                    ("RESTORE ALL", true),
                    (" brings them back immediately without changing local files.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Mostra tutti i giochi rimossi dagli scaffali con il tasto ", false),
                    ("NASCONDI", true),
                    (" dentro ", false),
                    ("GESTISCI", true),
                    (". Premendo ", false),
                    ("RIPRISTINA TUTTI", true),
                    (" tornano subito visibili senza toccare i file locali.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::EmulatorsAndScan => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Automatically finds installed console emulators (Dolphin, Cemu, PCSX2, RPCS3, Eden) and adds their detected ROMs as dedicated shelves.",
                    "Cerca automaticamente gli emulatori installati (Dolphin, Cemu, PCSX2, RPCS3, Eden) e crea uno scaffale dedicato per le rispettive ROM.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::CustomRomFolders => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Add any emulator ", false),
                    (".exe", true),
                    (" (Switch, PS1/PS2/PS3, GameCube, 3DS, GBA…) via ", false),
                    ("ADD EMULATOR .EXE", true),
                    (". Gameshelf detects the console and searches its ROM folder automatically, or prompts you if none are found.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Aggiungi l'", false),
                    (".exe", true),
                    (" di qualsiasi emulatore (Switch, PS1/PS2/PS3, GameCube, 3DS, GBA…) con ", false),
                    ("AGGIUNGI EMULATORE", true),
                    (". Gameshelf riconosce la console, cerca le ROM e ti chiede la cartella se non trova giochi.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::AutoScanSchedule => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Set how often Gameshelf refreshes installed stores and ROM folders in the background, or run ", false),
                    ("RESCAN NOW", true),
                    (" immediately.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Imposta ogni quanto Gameshelf aggiorna automaticamente store e cartelle ROM in background, oppure premi ", false),
                    ("SCANSIONA ORA", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::DownloadsTrackerPlanned => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Monitor live Steam downloads and queued store launcher installs in one place. Press ", false),
                    ("OPEN DOWNLOADS HUB", true),
                    (" or use the top-right ", false),
                    ("DOWNLOADS", true),
                    (" button anytime.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Segui i download Steam in corso e i launcher in coda da un'unica schermata. Premi ", false),
                    ("APRI HUB DOWNLOAD", true),
                    (" oppure il pulsante ", false),
                    ("DOWNLOAD", true),
                    (" in alto a destra.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::WallpaperQuality => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Sets the minimum resolution and target aspect ratio applied every time you press ", false),
                    ("FIND NEW", true),
                    (" in ", false),
                    ("WALLPAPERS", true),
                    (". Low-resolution thumbnails under 1000 px wide are always blocked.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Imposta la risoluzione minima e il formato usati quando premi ", false),
                    ("CERCA NUOVO", true),
                    (" nella sezione ", false),
                    ("SFONDI", true),
                    (". Le miniature sotto i 1000 px di larghezza vengono sempre scartate.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::WallpaperSources => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Choose which online catalogs ", false),
                    ("FIND NEW", true),
                    (" searches (including real Internet search on Wallhaven, plus Steam, GOG, Nintendo, and SteamGridDB) and whether previously rejected images stay skipped.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Scegli dove ", false),
                    ("CERCA NUOVO", true),
                    (" cerca gli sfondi (ricerca web su Wallhaven oltre ai cataloghi Steam, GOG, Nintendo e SteamGridDB) e se saltare quelli già scartati.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::SteamGridDbKey => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Add an optional free SteamGridDB API key so ", false),
                    ("FIND NEW", true),
                    (" can pull curated HD hero artwork for Switch, emulator, and non-Steam games.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Inserisci una chiave API gratuita di SteamGridDB per permettere a ", false),
                    ("CERCA NUOVO", true),
                    (" di trovare sfondi ufficiali HD anche per Switch, emulatori e giochi non Steam.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::MutedReminders => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Games where you clicked Don't remind me again appear below, separated by alert type, so you can re-enable single alerts or press ", false),
                    ("UNMUTE ALL", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("I giochi in cui hai disattivato gli avvisi compaiono qui sotto divisi per tipo, così puoi riattivarli uno per uno oppure usare ", false),
                    ("RIATTIVA TUTTI", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::AudioAndVolume => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Turn controller navigation sound effects on or off and control overall UI sound volume.",
                    "Attiva o disattiva gli effetti sonori dei menu e regola il volume generale.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::SoundPacks => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Switch between synthesized UI audio themes (Aero, Console, Minimal, Retro) and test any pack with ", false),
                    ("PREVIEW SOUND", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Cambia stile audio dell'interfaccia (Aero, Console, Minimale, Retro) e ascoltalo subito con ", false),
                    ("PROVA SUONO", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::Language => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Switches all menus, notifications, dates, and store game genres immediately between English and Italiano.",
                    "Cambia subito la lingua di tutta l'interfaccia, delle date, degli avvisi e dei generi dei giochi.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::ControllerAndInGame => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Hold both thumbsticks (L3 + R3) while playing to exit emulators or custom games back to Gameshelf. Does not close Steam or other PC store titles.",
                    "Tieni premuti entrambi gli stick (L3 + R3) mentre giochi per chiudere emulatori o titoli manuali e tornare subito su Gameshelf (non chiude i giochi Steam o di altri store PC).",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::ControllerPrompts => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Auto-detect Xbox, DualSense/DualShock, Switch Pro, and Generic gamepads via USB/Bluetooth IDs and switch button icons live on any press — or lock your favorite style.",
                    "Riconosce automaticamente controller Xbox, PlayStation, Nintendo Switch e generici cambiando subito le icone dei tasti, oppure blocca lo stile preferito.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::AchPopupStyle => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Customize native anti-cheat-safe unlock notifications: corner, display duration, rarity halo glow, chime and ", false),
                    ("TEST POP-UP", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Personalizza le notifiche native di sblocco: angolo, durata, intensita del bagliore rarita, suono e ", false),
                    ("PROVA NOTIFICA", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::AchPopupElements => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Choose which details appear inside each unlock toast (rarity badge, description text, bottom progress bar) and how many achievements can be pinned per game.",
                    "Scegli quali dettagli mostrare nella notifica di sblocco (rarita, descrizione, barra progresso) e quanti obiettivi puoi fissare per gioco.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::AchTracking => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Configure live background polling for Steam, RetroAchievements, GOG & Xbox while playing, or ", false),
                    ("SUPPRESS OTHER STORE POP-UPS", true),
                    (" to prevent overlaps.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Imposta la frequenza di aggiornamento live durante il gioco per Steam, RetroAchievements, GOG e Xbox, oppure attiva ", false),
                    ("DISATTIVA POP-UP ALTRI STORE", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::AchAccounts => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Link your RetroAchievements and Xbox OpenXBL credentials so emulator and Xbox games display live trophy lists and unlock pop-ups.",
                    "Collega RetroAchievements e Xbox OpenXBL per leggere obiettivi reali e ricevere notifiche in gioco anche su emulatori e titoli Xbox.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::PauseWhilePlaying => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Minimizes Gameshelf, stops frame rendering (0% GPU/CPU), and frees cached cover memory while a game is running, then restores instantly on exit.",
                    "Riduce a zero l'uso di GPU e CPU e libera le immagini in memoria mentre stai giocando, poi riapre subito Gameshelf appena esci dal gioco.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::SteamLaunchBehavior => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Starts Steam without pop-up chat/store windows and optionally keeps Steam pre-loaded in the background for noticeably faster game launches.",
                    "Avvia Steam in modo silenzioso evitando chat e finestre inutili, con possibilità di pre-caricarlo all'apertura per avviare i giochi più velocemente.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::PerformanceImpact => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Display a compact Low / Medium / High GPU, CPU, and RAM impact badge next to every Settings option.",
                    "Mostra su ogni opzione delle Impostazioni un'etichetta chiara sull'impatto GPU, CPU e RAM (Basso / Medio / Alto).",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
        StudioItem::FeedbackManager => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Browse, filter, and manage user feedback submitted to ", false),
                    ("Fuocopi/Gameshelf", true),
                    (" on GitHub directly inside the app. Add an optional GitHub Token to close or reopen issues.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Visualizza, filtra e gestisci direttamente dall'app tutte le segnalazioni inviate su ", false),
                    ("Fuocopi/Gameshelf", true),
                    (" su GitHub. Aggiungi un Token GitHub opzionale per chiudere o riaprire i ticket.", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::Troubleshooting=>action_rich_text(&[(i18n::t(lang,"Review the local report before saving it. No names, paths, or account details are included.","Controlla il rapporto prima di salvarlo. Non contiene nomi, percorsi o dati degli account."),false)],15.5,1.5,theme::TEXT_MUTED),
        #[cfg(feature="developer")]
        StudioItem::Developer=>action_rich_text(&[(i18n::t(lang,"Press Ctrl+Shift+D anywhere to open Developer Tools immediately, or launch with --developer (or a Gameshelf.developer file beside the exe).","Premi Ctrl+Maiusc+D ovunque per aprire subito gli Strumenti sviluppatore, oppure avvia con --developer (o un file Gameshelf.developer accanto all'eseguibile)."),false)],15.5,1.5,theme::TEXT_MUTED),
        #[cfg(not(feature="developer"))]
        StudioItem::Developer=>action_rich_text(&[(i18n::t(lang,"Developer Tools (Event Console, Steam Trace, Test Explorer, Performance & Simulation) are included in Gameshelf-Developer.exe on GitHub Releases — no compiling required.","Gli Strumenti sviluppatore (Console Eventi, Traccia Steam, Test, Prestazioni e Simulazione) sono pronti in Gameshelf-Developer.exe su GitHub Releases — senza compilare nulla."),false)],15.5,1.5,theme::TEXT_MUTED),
        StudioItem::SetupAndBackup => match lang {
            Lang::En => action_rich_text(
                &[
                    ("Re-open the initial language & store guide with ", false),
                    ("RUN SETUP WIZARD", true),
                    (", browse saved covers and configs with ", false),
                    ("OPEN FOLDER", true),
                    (", or install GitHub releases directly using ", false),
                    ("CHECK FOR UPDATES", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
            Lang::It => action_rich_text(
                &[
                    ("Riapri la guida iniziale con ", false),
                    ("AVVIA GUIDA", true),
                    (", apri copertine e config con ", false),
                    ("APRI CARTELLA", true),
                    (", oppure aggiorna direttamente da GitHub con ", false),
                    ("CERCA AGGIORNAMENTI", true),
                    (".", false),
                ],
                15.5,
                1.5,
                theme::TEXT_MUTED,
            ),
        },
        StudioItem::LibraryBackupPlanned => action_rich_text(
            &[(
                i18n::t(
                    lang,
                    "Upcoming backup tool: save or restore a single portable archive containing your categories, custom covers, wallpapers, and settings.",
                    "Funzione in arrivo: salva o ripristina in un unico archivio portatile le tue categorie, copertine, sfondi e impostazioni.",
                ),
                false,
            )],
            15.5,
            1.5,
            theme::TEXT_MUTED,
        ),
    };

    let caution_el: Option<Element<'_, Message>> = match item {
        StudioItem::SteamSetup if !app.config.steam.enabled => Some(caution_banner(
            i18n::t(lang, "STEAM DISABLED", "STEAM DISATTIVATO"),
            &[(
                i18n::t(
                    lang,
                    "With Steam scanning turned off, all Steam games remain hidden from Home, PC, and Search until turned back on.",
                    "Con Steam disattivato tutti i giochi Steam restano nascosti dagli scaffali e dalla Ricerca finché non lo riattivi.",
                ),
                false,
            )],
        )),
        StudioItem::SteamSetup => Some(caution_banner(
            i18n::t(lang, "NOTE ON STEAM SCANNING", "NOTA SU STEAM"),
            &[(
                i18n::t(
                    lang,
                    "Turning off Steam hides your Steam games from all shelves without deleting any game files or categories.",
                    "Disattivare Steam nasconde i giochi Steam dagli scaffali senza eliminare salvataggi, file o categorie.",
                ),
                false,
            )],
        )),
        StudioItem::WallpaperQuality => match lang {
            Lang::En => Some(caution_banner(
                "FILTER NOTE",
                &[
                    ("Selecting 4K or a strict ratio while disabling lower-resolution fallback can cause ", false),
                    ("FIND NEW", true),
                    (" to return zero wallpapers for older or indie titles.", false),
                ],
            )),
            Lang::It => Some(caution_banner(
                "NOTA SUI FILTRI",
                &[
                    ("Impostare 4K o proporzioni molto rigide disattivando le risoluzioni più basse può far fallire ", false),
                    ("CERCA NUOVO", true),
                    (" sui titoli più vecchi o indie.", false),
                ],
            )),
        },
        StudioItem::ControllerAndInGame => match lang {
            Lang::En => Some(caution_banner(
                "UNSAVED PROGRESS WARNING",
                &[(
                    "Holding L3 + R3 force-closes the emulator or game immediately — save your game first so unsaved progress is not lost.",
                    false,
                )],
            )),
            Lang::It => Some(caution_banner(
                "ATTENZIONE AI SALVATAGGI",
                &[(
                    "Tenere premuto L3 + R3 chiude subito il gioco o l'emulatore: salva sempre la partita prima di usarlo per non perdere i progressi.",
                    false,
                )],
            )),
        },
        StudioItem::PauseWhilePlaying => Some(caution_banner(
            i18n::t(lang, "WHAT THIS DOES", "EFFETTO DURANTE IL GIOCO"),
            &[(
                i18n::t(
                    lang,
                    "While minimized during gameplay, cached cover thumbnails are cleared and reload cleanly in a few milliseconds when you return.",
                    "Quando il gioco si chiude e Gameshelf torna in primo piano, le copertine vengono ricaricate automaticamente in pochi millisecondi.",
                ),
                false,
            )],
        )),
        _ => None,
    };

    let controls_box: Element<'_, Message> = match item {
        StudioItem::CoverSize => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Cover Scale", "Scala copertine"),
                    None,
                    big_slider(
                        ap.cover_size,
                        75..=135,
                        format!("{}%", ap.cover_size),
                        preset,
                        Message::SetCoverSize,
                    ),
                ),
                row![
                    text(i18n::t(lang, "Quick presets:", "Scelte rapide:"))
                        .size(13)
                        .color(theme::TEXT_MUTED),
                    tactile_button(
                        None,
                        i18n::t(lang, "Compact (85%)", "Compatte (85%)"),
                        if ap.cover_size == 85 { BtnVariant::Primary } else { BtnVariant::Normal },
                        preset,
                        Some(Message::SetCoverSize(85)),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "Default (108%)", "Predefinite (108%)"),
                        if ap.cover_size == 108 { BtnVariant::Primary } else { BtnVariant::Normal },
                        preset,
                        Some(Message::SetCoverSize(108)),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "Large (125%)", "Grandi (125%)"),
                        if ap.cover_size == 125 { BtnVariant::Primary } else { BtnVariant::Normal },
                        preset,
                        Some(Message::SetCoverSize(125)),
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                scoped_reset_row(app, 1, AppearanceResetScope::CoverSize),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::CornerRadius => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Corner Radius", "Raggio angoli"),
                    None,
                    big_slider(
                        ap.radius,
                        4..=30,
                        format!("{} px", ap.radius),
                        preset,
                        Message::SetRadius,
                    ),
                ),
                row![
                    text(i18n::t(lang, "Quick presets:", "Scelte rapide:"))
                        .size(13)
                        .color(theme::TEXT_MUTED),
                    tactile_button(
                        None,
                        i18n::t(lang, "Sharp (6 px)", "Squadrati (6 px)"),
                        if ap.radius == 6 { BtnVariant::Primary } else { BtnVariant::Normal },
                        preset,
                        Some(Message::SetRadius(6)),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "Balanced (16 px)", "Bilanciati (16 px)"),
                        if ap.radius == 16 { BtnVariant::Primary } else { BtnVariant::Normal },
                        preset,
                        Some(Message::SetRadius(16)),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "Soft (26 px)", "Morbido (26 px)"),
                        if ap.radius == 26 { BtnVariant::Primary } else { BtnVariant::Normal },
                        preset,
                        Some(Message::SetRadius(26)),
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                scoped_reset_row(app, 1, AppearanceResetScope::CornerRadius),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::CardSpacing => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Space Between Covers", "Spazio tra le schede"),
                    None,
                    big_slider(
                        ap.spacing,
                        12..=64,
                        format!("{} px", ap.spacing),
                        preset,
                        Message::SetSpacing,
                    ),
                ),
                scoped_reset_row(app, 1, AppearanceResetScope::CardSpacing),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::SelectedPopOut => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Selected Cover Pop-Out", "Ingrandimento al centro"),
                    None,
                    big_slider(
                        ap.focus_scale,
                        105..=140,
                        format!("{}%", ap.focus_scale),
                        preset,
                        Message::SetFocusScale,
                    ),
                ),
                scoped_reset_row(app, 1, AppearanceResetScope::SelectedPopOut),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::CoverShapeAndTitles => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Cover Proportions", "Proporzioni copertine"),
                    Some(
                        i18n::t(
                            lang,
                            "Lower percentages look taller like box art; 100% is square",
                            "Valori più bassi creano copertine più verticali; 100% le rende quadrate",
                        )
                        .to_string(),
                    ),
                    big_slider(
                        ap.aspect,
                        65..=100,
                        format!("{}%", ap.aspect),
                        preset,
                        Message::SetAspect,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Game Title Size", "Dimensione dei titoli"),
                    None,
                    big_slider(
                        ap.title_scale,
                        80..=130,
                        format!("{}%", ap.title_scale),
                        preset,
                        Message::SetTitleScale,
                    ),
                ),
                scoped_reset_row(app, 2, AppearanceResetScope::CoverShapeAndTitles),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::AccentColor => {
            let mut swatches = row![].spacing(10).align_y(Alignment::Center);
            for a_preset in [
                AccentPreset::Lavender,
                AccentPreset::Violet,
                AccentPreset::Rose,
                AccentPreset::Mint,
            ] {
                let selected = ap.accent == a_preset;
                let pal_i = theme::palette(a_preset);
                swatches = swatches.push(
                    button(
                        row![
                            container(Space::with_width(20).height(20)).style(move |_| {
                                container::Style {
                                    background: Some(Background::Color(pal_i.accent)),
                                    border: Border {
                                        radius: 6.0.into(),
                                        width: 1.2,
                                        color: Color::WHITE,
                                    },
                                    ..Default::default()
                                }
                            }),
                            text(i18n::accent_label(lang, a_preset))
                                .size(14)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 14])
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(if selected {
                            Color::from_rgb(0.24, 0.18, 0.34)
                        } else {
                            Color::from_rgb(0.14, 0.11, 0.20)
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 11.0.into(),
                            width: if selected { 1.8 } else { 1.0 },
                            color: if selected {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                            },
                        },
                        ..Default::default()
                    })
                    .on_press(Message::SetAccent(a_preset)),
                );
            }
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Highlight Color", "Colore d'accento"),
                        None,
                        swatches.into(),
                    ),
                    scoped_reset_row(app, 1, AppearanceResetScope::AccentColor),
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::BackgroundStyle => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Shelf Background", "Sfondo dello scaffale"),
                    Some(
                        i18n::t(
                            lang,
                            "Selected game uses each title's active wallpaper; other modes show the Night Purple theme backdrop",
                            "Sfondo del gioco mostra l'immagine del titolo attivo; le altre opzioni usano lo sfondo animato del tema",
                        )
                        .to_string(),
                    ),
                    segmented_bar(
                        vec![
                            (
                                i18n::backdrop_label(lang, BackdropMode::Game).to_string(),
                                ap.backdrop_mode == BackdropMode::Game,
                                Message::SetBackdropMode(BackdropMode::Game),
                            ),
                            (
                                i18n::backdrop_label(lang, BackdropMode::Dark).to_string(),
                                ap.backdrop_mode == BackdropMode::Dark,
                                Message::SetBackdropMode(BackdropMode::Dark),
                            ),
                            (
                                i18n::backdrop_label(lang, BackdropMode::Pure).to_string(),
                                ap.backdrop_mode == BackdropMode::Pure,
                                Message::SetBackdropMode(BackdropMode::Pure),
                            ),
                        ],
                        preset,
                    ),
                ),
                scoped_reset_row(app, 1, AppearanceResetScope::BackgroundStyle),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::DisplayAndAnimations => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Start in Fullscreen", "Avvia a schermo intero"),
                    Some(
                        i18n::t(
                            lang,
                            "Takes effect immediately and saves for the next app launch",
                            "Ha effetto immediato e resta salvato per i prossimi avvii",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        app.config.display.start_fullscreen,
                        Message::ToggleFullscreen(!app.config.display.start_fullscreen),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Disable Animations", "Disattiva animazioni"),
                    Some(
                        i18n::t(
                            lang,
                            "Turns off smooth carousel glides, ambient wave motion, and crossfades",
                            "Disattiva scorrimenti fluidi, onde di sfondo e dissolvenze",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        ap.reduced_motion,
                        Message::ToggleReducedMotion(!ap.reduced_motion),
                    ),
                ),
                scoped_reset_row(app, 2, AppearanceResetScope::DisplayAndAnimations),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::Library3dEnvironment => stage_box(
            app,
            planned_feature_card(
                i18n::t(
                    lang,
                    "3D Real-Library Environment",
                    "Stanza con Libreria 3D Reale",
                ),
                i18n::t(
                    lang,
                    "Walk or pan through a 3D library room with your games displayed on real physical shelves reflecting your actual owned collection.",
                    "Esplora una stanza 3D dove i tuoi giochi sono esposti su scaffali fisici che rispecchiano la tua libreria reale.",
                ),
                lang,
            ),
        ),
        StudioItem::ClockTimeFormat => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Show Clock on Screen", "Mostra orologio sullo schermo"),
                    None,
                    toggle_switch(ap.show_clock, Message::ToggleShowClock(!ap.show_clock)),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Hour Format", "Formato orario"),
                    None,
                    segmented_bar(
                        vec![
                            ("12h (AM/PM)".to_string(), !ap.clock24, Message::ToggleClock24(false)),
                            ("24h".to_string(), ap.clock24, Message::ToggleClock24(true)),
                        ],
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    2,
                    i18n::t(lang, "Show Seconds", "Mostra i secondi"),
                    Some(
                        i18n::t(
                            lang,
                            "Includes live seconds beside hours and minutes",
                            "Mostra anche i secondi accanto a ore e minuti",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        ap.clock_show_seconds,
                        Message::ToggleClockSeconds(!ap.clock_show_seconds),
                    ),
                ),
                scoped_reset_row(app, 3, AppearanceResetScope::ClockTimeFormat),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::ClockDateAndStyle => stage_box(
            app,
            column![
                stage_row_stacked(
                    app,
                    0,
                    i18n::t(lang, "Show Date Beside Time", "Mostra data"),
                    None,
                    segmented_bar(
                        vec![
                            (
                                i18n::t(lang, "Off", "Nascosta").to_string(),
                                ap.clock_date_mode == ClockDateMode::Off,
                                Message::SetClockDateMode(ClockDateMode::Off),
                            ),
                            (
                                i18n::t(lang, "Short (Dec 14)", "Breve (14 dic)").to_string(),
                                ap.clock_date_mode == ClockDateMode::Short,
                                Message::SetClockDateMode(ClockDateMode::Short),
                            ),
                            (
                                i18n::t(lang, "Weekday (Mon, Dec 14)", "Giorno + Data").to_string(),
                                ap.clock_date_mode == ClockDateMode::Weekday,
                                Message::SetClockDateMode(ClockDateMode::Weekday),
                            ),
                        ],
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Clock Style (6 Styles)", "Stile orologio (6 stili)"),
                    None,
                    column![
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "Pill", "Pillola").to_string(),
                                    ap.clock_style == ClockStyle::Pill,
                                    Message::SetClockStyle(ClockStyle::Pill),
                                ),
                                (
                                    i18n::t(lang, "Plain", "Solo testo").to_string(),
                                    ap.clock_style == ClockStyle::Plain,
                                    Message::SetClockStyle(ClockStyle::Plain),
                                ),
                                (
                                    i18n::t(lang, "Glass Card", "Vetro").to_string(),
                                    ap.clock_style == ClockStyle::GlassCard,
                                    Message::SetClockStyle(ClockStyle::GlassCard),
                                ),
                            ],
                            preset,
                        ),
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "Mono Tech", "Tecnico").to_string(),
                                    ap.clock_style == ClockStyle::MonoTech,
                                    Message::SetClockStyle(ClockStyle::MonoTech),
                                ),
                                (
                                    i18n::t(lang, "Split", "Doppia riga").to_string(),
                                    ap.clock_style == ClockStyle::EditorialSplit,
                                    Message::SetClockStyle(ClockStyle::EditorialSplit),
                                ),
                                (
                                    i18n::t(lang, "Accent Pulse", "Con spia").to_string(),
                                    ap.clock_style == ClockStyle::AccentPulse,
                                    Message::SetClockStyle(ClockStyle::AccentPulse),
                                ),
                            ],
                            preset,
                        ),
                    ]
                    .spacing(6)
                    .align_x(Alignment::End)
                    .into(),
                ),
                scoped_reset_row(app, 2, AppearanceResetScope::ClockDateAndStyle),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::ClockSizeAndPosition => stage_box(
            app,
            column![
                stage_row_stacked(
                    app,
                    0,
                    i18n::t(lang, "Clock Size", "Grandezza orologio"),
                    None,
                    segmented_bar(
                        vec![
                            (
                                i18n::t(lang, "Small", "Piccolo").to_string(),
                                ap.clock_size == ClockSize::Small,
                                Message::SetClockSize(ClockSize::Small),
                            ),
                            (
                                i18n::t(lang, "Medium", "Medio").to_string(),
                                ap.clock_size == ClockSize::Medium,
                                Message::SetClockSize(ClockSize::Medium),
                            ),
                            (
                                i18n::t(lang, "Large", "Grande").to_string(),
                                ap.clock_size == ClockSize::Large,
                                Message::SetClockSize(ClockSize::Large),
                            ),
                        ],
                        preset,
                    ),
                ),
                stage_row_stacked(
                    app,
                    1,
                    i18n::t(lang, "Screen Position", "Angolo sullo schermo"),
                    None,
                    segmented_bar(
                        vec![
                            (
                                i18n::t(lang, "Top Right", "In alto a destra").to_string(),
                                ap.clock_position == ClockPosition::TopRight,
                                Message::SetClockPosition(ClockPosition::TopRight),
                            ),
                            (
                                i18n::t(lang, "Top Left", "In alto a sinistra").to_string(),
                                ap.clock_position == ClockPosition::TopLeft,
                                Message::SetClockPosition(ClockPosition::TopLeft),
                            ),
                            (
                                i18n::t(lang, "Bottom Right", "In basso a destra").to_string(),
                                ap.clock_position == ClockPosition::BottomRight,
                                Message::SetClockPosition(ClockPosition::BottomRight),
                            ),
                        ],
                        preset,
                    ),
                ),
                scoped_reset_row(app, 2, AppearanceResetScope::ClockSizeAndPosition),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::SortAndFilter => {
            let all_shelves =
                scanners::build_all_candidate_shelves(&app.games, &app.config, &app.history);
            let target_idx = all_shelves
                .iter()
                .position(|s| s.id == app.sort_target_shelf_id)
                .unwrap_or(0);
            let target_shelf = all_shelves.get(target_idx);
            let target_id = target_shelf
                .map(|s| s.id.clone())
                .unwrap_or_else(|| "home".to_string());
            let target_name = target_shelf
                .map(|s| match lang {
                    Lang::En => s.name_en.as_str(),
                    Lang::It => s.name_it.as_str(),
                })
                .unwrap_or("Home");
            let prev_id = if all_shelves.is_empty() {
                "home".to_string()
            } else {
                all_shelves[(target_idx + all_shelves.len() - 1) % all_shelves.len()]
                    .id
                    .clone()
            };
            let next_id = if all_shelves.is_empty() {
                "home".to_string()
            } else {
                all_shelves[(target_idx + 1) % all_shelves.len()].id.clone()
            };
            let cur_sort = app
                .config
                .ui
                .sorts
                .get(&target_id)
                .copied()
                .unwrap_or(SortMode::Recent);
            let cur_filter = app
                .config
                .ui
                .filters
                .get(&target_id)
                .copied()
                .unwrap_or(FilterMode::All);
            let is_visible = !app.config.ui.hidden_shelves.contains(&target_id);

            let mut rows = column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Selected Shelf / Category", "Scaffale o Categoria"),
                    target_shelf.map(|s| {
                        format!(
                            "{} {}",
                            s.games.len(),
                            i18n::t(lang, "games", "giochi")
                        )
                    }),
                    stepper_pill(
                        target_name,
                        preset,
                        Message::SetSortTargetShelf(prev_id),
                        Message::SetSortTargetShelf(next_id),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Sort Order", "Ordine dei giochi"),
                    (cur_sort == SortMode::Release).then(|| {
                        i18n::t(
                            lang,
                            "Basic: alphabetical on store release date text",
                            "Basilare: alfabetico sulla data di uscita",
                        )
                        .to_string()
                    }),
                    stepper_pill(
                        i18n::sort_label(lang, cur_sort),
                        preset,
                        Message::SetShelfSort(prev_next_sort(cur_sort, false)),
                        Message::SetShelfSort(prev_next_sort(cur_sort, true)),
                    ),
                ),
                stage_row_stacked(
                    app,
                    2,
                    i18n::t(lang, "Filter Games", "Filtra giochi"),
                    None,
                    segmented_bar(
                        vec![
                            (
                                i18n::filter_label(lang, FilterMode::All).to_string(),
                                cur_filter == FilterMode::All,
                                Message::SetShelfFilter(FilterMode::All),
                            ),
                            (
                                i18n::filter_label(lang, FilterMode::Favorites).to_string(),
                                cur_filter == FilterMode::Favorites,
                                Message::SetShelfFilter(FilterMode::Favorites),
                            ),
                            (
                                i18n::filter_label(lang, FilterMode::Played).to_string(),
                                cur_filter == FilterMode::Played,
                                Message::SetShelfFilter(FilterMode::Played),
                            ),
                            (
                                i18n::filter_label(lang, FilterMode::Unplayed).to_string(),
                                cur_filter == FilterMode::Unplayed,
                                Message::SetShelfFilter(FilterMode::Unplayed),
                            ),
                        ],
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    3,
                    i18n::t(lang, "Show on Top Bar", "Mostra nella barra in alto"),
                    None,
                    toggle_switch(is_visible, Message::ToggleShelfVisible(target_id.clone())),
                ),
            ]
            .spacing(12);

            if target_id == "uncategorized" {
                rows = rows.push(stage_row(
                    app,
                    4,
                    i18n::t(
                        lang,
                        "Auto-Hide When Empty",
                        "Nascondi automaticamente se vuota",
                    ),
                    Some(
                        i18n::t(
                            lang,
                            "Hides Uncategorized from your top bar when all games belong to a category",
                            "Nasconde Senza categoria quando tutti i giochi sono già categorizzati",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        app.config.ui.hide_uncategorized_when_empty,
                        Message::ToggleHideUncategorizedWhenEmpty,
                    ),
                ));
            } else if let Some(cid) = target_id.strip_prefix("cat:") {
                let cid_ren = cid.to_string();
                let cid_del = cid.to_string();
                rows = rows
                    .push(stage_row(
                        app,
                        4,
                        i18n::t(lang, "Rename Category", "Rinomina categoria"),
                        None,
                        tactile_button(
                            Some(icons::rename_icon()),
                            i18n::t(lang, "Rename", "Rinomina"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::OpenKeyboard(KeyboardTarget::RenameCategory(cid_ren))),
                        ),
                    ))
                    .push(stage_row(
                        app,
                        5,
                        i18n::t(lang, "Delete Custom Category", "Elimina categoria"),
                        Some(
                            i18n::t(
                                lang,
                                "Asks first; your games remain safely in Home and store shelves",
                                "Chiede conferma prima; i tuoi giochi restano intatti negli altri scaffali",
                            )
                            .to_string(),
                        ),
                        tactile_button(
                            Some(icons::close_x_icon("#ffb6c3")),
                            i18n::t(lang, "Delete", "Elimina"),
                            BtnVariant::Danger,
                            preset,
                            Some(Message::RequestDeleteCategory(cid_del)),
                        ),
                    ));
            }

            stage_box(app, rows.into())
        }
        StudioItem::ManageShelves => {
            let all_shelves =
                scanners::build_all_candidate_shelves(&app.games, &app.config, &app.history);
            let total = all_shelves.len();

            let top_actions = row![
                container(stage_row(
                    app,
                    0,
                    i18n::t(lang, "New Category", "Nuova categoria"),
                    None,
                    tactile_button(
                        None,
                        format!("+ {}", i18n::t(lang, "Create", "Crea")),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::OpenKeyboard(KeyboardTarget::NewCategory)),
                    ),
                ))
                .width(Length::FillPortion(1)),
                container(stage_row(
                    app,
                    1,
                    i18n::t(lang, "Steam Collections", "Collezioni Steam"),
                    None,
                    action_tactile_button(
                        app,
                        crate::state::SettingsActionId::ImportSteamCategories,
                        Some(icons::library_icon("#ffffff")),
                        i18n::t(lang, "Import Steam Tags", "Importa da Steam"),
                        i18n::t(lang, "Syncing tags…", "Sincronizzazione…"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::ImportSteamCategories),
                    ),
                ))
                .width(Length::FillPortion(1)),
            ]
            .spacing(12);

            // Spacious 2-column rearrangement grid with ZERO overlapping scrollbar
            let mut grid_rows = column![top_actions].spacing(10);
            for chunk in all_shelves.chunks(2) {
                let mut pair_row = row![].spacing(10);
                for (offset, sh) in chunk.iter().enumerate() {
                    let base_idx = all_shelves.iter().position(|s| s.id == sh.id).unwrap_or(0);
                    let _ = offset;
                    let focused = app.studio_pane == StudioPane::Stage
                        && app.studio_stage_idx == 2 + base_idx;
                    let lbl = match lang {
                        Lang::En => sh.name_en.clone(),
                        Lang::It => sh.name_it.clone(),
                    };
                    let is_hidden = app.config.ui.hidden_shelves.contains(&sh.id);
                    let is_custom = sh.id.starts_with("cat:");
                    let kind_txt = if is_custom {
                        i18n::t(lang, "Custom", "Personale")
                    } else {
                        i18n::t(lang, "Built-in", "Predefinito")
                    };

                    let tile = container(
                        row![
                            column![
                                text(format!("#{} · {lbl}", base_idx + 1))
                                    .size(14.5)
                                    .font(theme::font_bold())
                                    .color(Color::WHITE)
                                    .wrapping(Wrapping::None),
                                text(format!(
                                    "{kind_txt} · {} {}",
                                    sh.games.len(),
                                    i18n::t(lang, "games", "giochi")
                                ))
                                .size(12)
                                .color(theme::TEXT_MUTED),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            tactile_button(
                                None,
                                if is_hidden {
                                    i18n::t(lang, "Hidden", "Nascosta")
                                } else {
                                    i18n::t(lang, "Visible", "Visibile")
                                },
                                if !is_hidden {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Normal
                                },
                                preset,
                                Some(Message::ToggleShelfVisible(sh.id.clone())),
                            ),
                            tactile_button(
                                None,
                                "↑",
                                BtnVariant::Normal,
                                preset,
                                (base_idx > 0).then(|| Message::MoveShelfUp(sh.id.clone())),
                            ),
                            tactile_button(
                                None,
                                "↓",
                                BtnVariant::Normal,
                                preset,
                                (base_idx + 1 < total)
                                    .then(|| Message::MoveShelfDown(sh.id.clone())),
                            ),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::FillPortion(1))
                    .padding([12, 14])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if focused {
                            Color::from_rgb(0.185, 0.145, 0.265)
                        } else {
                            Color::from_rgb(0.125, 0.098, 0.175)
                        })),
                        border: Border {
                            radius: 13.0.into(),
                            width: if focused { 2.2 } else { 1.0 },
                            color: if focused {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                            },
                        },
                        ..Default::default()
                    });
                    pair_row = pair_row.push(tile);
                }
                if chunk.len() == 1 {
                    pair_row = pair_row.push(Space::with_width(Length::FillPortion(1)));
                }
                grid_rows = grid_rows.push(pair_row);
            }

            stage_box(app, grid_rows.into())
        }
        StudioItem::StartupShelf => {
            let mut choices: Vec<(String, String)> = vec![
                (
                    "last".to_string(),
                    i18n::t(lang, "Last Opened Shelf", "Ultimo Scaffale Aperto").to_string(),
                ),
                (
                    "all".to_string(),
                    i18n::t(lang, "All Games", "Tutti i giochi").to_string(),
                ),
                (
                    "favorites".to_string(),
                    i18n::t(lang, "Favorites", "Preferiti").to_string(),
                ),
                (
                    "uncategorized".to_string(),
                    i18n::t(lang, "Uncategorized", "Senza categoria").to_string(),
                ),
            ];
            for sh in &app.shelves {
                if !choices.iter().any(|(id, _)| id == &sh.id) {
                    let nm = match lang {
                        Lang::En => sh.name_en.clone(),
                        Lang::It => sh.name_it.clone(),
                    };
                    choices.push((sh.id.clone(), nm));
                }
            }
            let cur_key = if app.config.ui.startup_shelf.is_empty() {
                "last"
            } else {
                app.config.ui.startup_shelf.as_str()
            };
            let idx = choices.iter().position(|(id, _)| id == cur_key).unwrap_or(0);
            let prev_id = choices[(idx + choices.len() - 1) % choices.len()].0.clone();
            let next_id = choices[(idx + 1) % choices.len()].0.clone();
            let cur_label = choices[idx].1.clone();
            stage_box(
                app,
                stage_row_stacked(
                    app,
                    0,
                    i18n::t(lang, "Default Startup Shelf", "Scaffale predefinito all'avvio"),
                    Some(
                        i18n::t(
                            lang,
                            "Restores the shelf you last visited or jumps directly to a fixed category each time Gameshelf opens.",
                            "Ripristina l'ultimo scaffale visitato oppure apre subito una categoria fissa a ogni avvio.",
                        )
                        .to_string(),
                    ),
                    stepper_pill(
                        cur_label,
                        preset,
                        Message::SetStartupShelf(prev_id),
                        Message::SetStartupShelf(next_id),
                    ),
                ),
            )
        }
        StudioItem::SteamSetup => {
            let path_sub = scanners::steam::resolve_steam_path(&app.config.steam)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| {
                    i18n::t(lang, "Not found automatically", "Non trovata").to_string()
                });
            let detected_steam = app
                .games
                .iter()
                .filter(|g| {
                    g.source == crate::model::GameSource::Steam
                        && !app.config.ui.hidden.contains(&g.id)
                })
                .count();
            let status_sub = if !app.config.steam.enabled {
                i18n::t(lang, "Disabled", "Disattivo").to_string()
            } else if app.steam_owned_count > 0 {
                let total = detected_steam.max(app.steam_owned_count);
                match lang {
                    Lang::En => format!("Linked · {total} games"),
                    Lang::It => format!("Collegato · {total} giochi"),
                }
            } else if detected_steam > 0 {
                match lang {
                    Lang::En => format!("{detected_steam} games detected offline"),
                    Lang::It => format!("{detected_steam} giochi rilevati offline"),
                }
            } else {
                path_sub.clone()
            };
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Enable Steam", "Attiva Steam"),
                        Some(status_sub),
                        toggle_switch(
                            app.config.steam.enabled,
                            Message::ToggleSteam(!app.config.steam.enabled),
                        ),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "Steam Account", "Account Steam"),
                        Some(i18n::t(
                            lang,
                            "Installed and cached Steam games are detected automatically offline with no API key required. Optional sign-in links your full cloud list.",
                            "I giochi Steam installati e nella cache locale vengono rilevati automaticamente offline senza chiave API. L'accesso è facoltativo per l'intera libreria cloud.",
                        )
                        .to_string()),
                        tactile_button(
                            None,
                            if app.steam_owned_count > 0 {
                                i18n::t(lang, "ACCOUNT", "ACCOUNT")
                            } else {
                                i18n::t(lang, "CONNECT", "COLLEGA")
                            },
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenStoreAuth(StoreAuthProvider::Steam)),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Sync Steam Library", "Sincronizza Libreria Steam"),
                        Some(
                            i18n::t(
                                lang,
                                "Refresh installed games and local Steam cache right now.",
                                "Aggiorna subito i giochi Steam installati e dalla cache locale.",
                            )
                            .to_string(),
                        ),
                        action_tactile_button(
                            app,
                            crate::state::SettingsActionId::RescanLibrary,
                            Some(icons::refresh_icon("#ffffff")),
                            i18n::t(lang, "SYNC NOW", "SINCRONIZZA"),
                            i18n::t(lang, "Syncing…", "Sincronizzo…"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::RescanLibrary),
                        ),
                    ),
                    stage_row(
                        app,
                        3,
                        i18n::t(lang, "Steam Install Folder", "Cartella Steam"),
                        Some(path_sub),
                        tactile_button(
                            Some(icons::folder_icon()),
                            i18n::t(lang, "BROWSE", "SFOGLIA"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::BrowseSteamFolder),
                        ),
                    ),
                    if app.store_auth_inline == Some(StoreAuthProvider::Steam) {
                        render_inline_store_auth_dock(app, StoreAuthProvider::Steam)
                    } else {
                        Space::with_height(0).into()
                    },
                ]
                .spacing(10)
                .into(),
            )
        }
        StudioItem::EpicStore => {
            let st = &app.config.stores;
            let status_txt = if !st.epic {
                i18n::t(lang, "Disabled", "Disattivo").to_string()
            } else if app.epic_connected {
                format!("{} · {} {}", i18n::t(lang, "Linked", "Collegato"), app.epic_owned_count, i18n::t(lang, "games", "giochi"))
            } else {
                i18n::t(lang, "Not linked", "Non collegato").to_string()
            };
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Enable Epic Games", "Attiva Epic Games"),
                        Some(status_txt),
                        toggle_switch(st.epic, Message::ToggleEpic(!st.epic)),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "Epic Account (Built-In Sign-In)", "Account Epic (Accesso Integrato)"),
                        Some(i18n::t(
                            lang,
                            "Opens Gameshelf's embedded Epic sign-in window and captures login automatically.",
                            "Apre la finestra integrata di Epic e completa l'accesso automaticamente.",
                        ).to_string()),
                        tactile_button(
                            None,
                            if app.epic_connected {
                                i18n::t(lang, "ACCOUNT", "ACCOUNT")
                            } else {
                                i18n::t(lang, "CONNECT", "COLLEGA")
                            },
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenStoreAuth(StoreAuthProvider::Epic)),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Sync Owned Cloud Library", "Sincronizza Libreria Cloud"),
                        Some(i18n::t(
                            lang,
                            "Fetch owned Epic titles (installed & uninstalled) into your library.",
                            "Scarica tutti i titoli Epic posseduti (installati e non installati).",
                        ).to_string()),
                        action_tactile_button(
                            app,
                            crate::state::SettingsActionId::ConnectEpic,
                            None,
                            i18n::t(lang, "SYNC NOW", "SINCRONIZZA"),
                            i18n::t(lang, "SYNCING…", "SINCRONIZZO…"),
                            if app.epic_connected { BtnVariant::Primary } else { BtnVariant::Normal },
                            preset,
                            Some(Message::ConnectEpicLegendary),
                        ),
                    ),
                    if app.store_auth_inline == Some(StoreAuthProvider::Epic) {
                        render_inline_store_auth_dock(app, StoreAuthProvider::Epic)
                    } else {
                        Space::with_height(0).into()
                    },
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::GogStore => {
            let st = &app.config.stores;
            let status_txt = if !st.gog {
                i18n::t(lang, "Disabled", "Disattivo").to_string()
            } else if app.gog_connected {
                format!("{} · {} {}", i18n::t(lang, "Linked", "Collegato"), app.gog_owned_count, i18n::t(lang, "games", "giochi"))
            } else {
                i18n::t(lang, "Not linked", "Non collegato").to_string()
            };
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Enable GOG Galaxy", "Attiva GOG Galaxy"),
                        Some(status_txt),
                        toggle_switch(st.gog, Message::ToggleGog(!st.gog)),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "GOG Account (Built-In Sign-In)", "Account GOG (Accesso Integrato)"),
                        Some(i18n::t(
                            lang,
                            "Opens Gameshelf's embedded GOG sign-in window with zero manual copy-paste.",
                            "Apre la finestra integrata di GOG senza copia-incolla manuale.",
                        ).to_string()),
                        tactile_button(
                            None,
                            if app.gog_connected {
                                i18n::t(lang, "ACCOUNT", "ACCOUNT")
                            } else {
                                i18n::t(lang, "CONNECT", "COLLEGA")
                            },
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenStoreAuth(StoreAuthProvider::Gog)),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Sync Owned Cloud Library", "Sincronizza Libreria Cloud"),
                        Some(i18n::t(
                            lang,
                            "Refresh owned GOG games and DRM-free installers.",
                            "Aggiorna i titoli GOG posseduti e gli installer.",
                        ).to_string()),
                        action_tactile_button(
                            app,
                            crate::state::SettingsActionId::ConnectGog,
                            None,
                            i18n::t(lang, "SYNC NOW", "SINCRONIZZA"),
                            i18n::t(lang, "SYNCING…", "SINCRONIZZO…"),
                            if app.gog_connected { BtnVariant::Primary } else { BtnVariant::Normal },
                            preset,
                            Some(Message::SyncGogLibrary),
                        ),
                    ),
                    if app.store_auth_inline == Some(StoreAuthProvider::Gog) {
                        render_inline_store_auth_dock(app, StoreAuthProvider::Gog)
                    } else {
                        Space::with_height(0).into()
                    },
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::XboxStore => {
            let st = &app.config.stores;
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Enable Xbox / Game Pass", "Attiva Xbox / Game Pass"),
                        Some(format!("{} {}", app.xbox_owned_count, i18n::t(lang, "titles synced", "titoli sincronizzati"))),
                        toggle_switch(st.xbox, Message::ToggleXbox(!st.xbox)),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "OpenXBL API Key (xbl.io)", "Chiave API OpenXBL (xbl.io)"),
                        Some(if st.xbox_openxbl_key.trim().is_empty() {
                            i18n::t(
                                lang,
                                "Free key from xbl.io — unlocks Xbox played history & achievements.",
                                "Chiave gratuita da xbl.io — abilita storico titoli Xbox e obiettivi.",
                            ).to_string()
                        } else {
                            i18n::t(lang, "Configured (hidden)", "Configurata (nascosta)").to_string()
                        }),
                        tactile_button(
                            None,
                            i18n::t(lang, "EDIT KEY", "INSERISCI CHIAVE"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::OpenKeyboard(KeyboardTarget::XboxOpenXblKey)),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Sync Xbox Live History", "Sincronizza Storico Xbox Live"),
                        None,
                        action_tactile_button(
                            app,
                            crate::state::SettingsActionId::SyncXbox,
                            None,
                            i18n::t(lang, "SYNC HISTORY", "SINCRONIZZA"),
                            i18n::t(lang, "SYNCING…", "SINCRONIZZO…"),
                            if st.xbox_openxbl_key.trim().is_empty() { BtnVariant::Normal } else { BtnVariant::Primary },
                            preset,
                            Some(Message::SyncXboxLibrary),
                        ),
                    ),
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::UbisoftStore => {
            let st = &app.config.stores;
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Enable Ubisoft Connect", "Attiva Ubisoft Connect"),
                        Some(format!("{} {}", app.ubisoft_owned_count, i18n::t(lang, "imported / local", "importati / locali"))),
                        toggle_switch(st.ubisoft, Message::ToggleUbisoft(!st.ubisoft)),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "Import from Playnite / GOG DB", "Importa da DB Playnite / GOG"),
                        Some(i18n::t(
                            lang,
                            "No public cloud API — auto-reads local cache, Playnite, or GOG Galaxy DB.",
                            "Nessuna API cloud pubblica — legge cache locali, Playnite o GOG Galaxy.",
                        ).to_string()),
                        tactile_button(
                            None,
                            i18n::t(lang, "IMPORT LIBRARIES", "IMPORTA LIBRERIE"),
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenImportStores),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Add Owned Title Manually", "Aggiungi Titolo a Mano"),
                        None,
                        tactile_button(
                            None,
                            i18n::t(lang, "ADD MANUALLY", "AGGIUNGI A MANO"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::OpenAddOwnedGame),
                        ),
                    ),
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::EaStore => {
            let st = &app.config.stores;
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "Enable EA App / Origin", "Attiva EA App / Origin"),
                        Some(format!("{} {}", app.ea_owned_count, i18n::t(lang, "imported / local", "importati / locali"))),
                        toggle_switch(st.ea, Message::ToggleEa(!st.ea)),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "Import from Playnite / GOG DB", "Importa da DB Playnite / GOG"),
                        Some(i18n::t(
                            lang,
                            "No public cloud API — auto-reads local cache, Playnite, or GOG Galaxy DB.",
                            "Nessuna API cloud pubblica — legge cache locali, Playnite o GOG Galaxy.",
                        ).to_string()),
                        tactile_button(
                            None,
                            i18n::t(lang, "IMPORT LIBRARIES", "IMPORTA LIBRERIE"),
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenImportStores),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Add Owned Title Manually", "Aggiungi Titolo a Mano"),
                        None,
                        tactile_button(
                            None,
                            i18n::t(lang, "ADD MANUALLY", "AGGIUNGI A MANO"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::OpenAddOwnedGame),
                        ),
                    ),
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::MinecraftStore => render_simple_launcher_stage(
            app,
            crate::model::GameSource::Minecraft,
            "Enable Minecraft Launchers",
            "Attiva Minecraft",
            "Detects Minecraft Launcher, Dungeons, Legends, Prism, Modrinth & CurseForge.",
            "Rileva Minecraft Launcher, Dungeons, Legends, Prism, Modrinth e CurseForge.",
            app.config.stores.minecraft,
        ),
        StudioItem::RockstarStore => render_simple_launcher_stage(
            app,
            crate::model::GameSource::Rockstar,
            "Enable Rockstar Games",
            "Attiva Rockstar Games",
            "Detects GTA V, RDR2, L.A. Noire, Max Payne 3 and other installed Rockstar titles.",
            "Rileva GTA V, RDR2, L.A. Noire, Max Payne 3 e gli altri titoli Rockstar installati.",
            app.config.stores.rockstar,
        ),
        StudioItem::BattleNetStore => render_simple_launcher_stage(
            app,
            crate::model::GameSource::BattleNet,
            "Enable Battle.net",
            "Attiva Battle.net",
            "Detects installed Blizzard & Battle.net games automatically.",
            "Rileva automaticamente i giochi Blizzard e Battle.net installati.",
            app.config.stores.battlenet,
        ),
        StudioItem::RiotStore => render_simple_launcher_stage(
            app,
            crate::model::GameSource::Riot,
            "Enable Riot Client",
            "Attiva Riot Client",
            "Detects VALORANT, League of Legends, Legends of Runeterra & 2XKO across any drive.",
            "Rileva VALORANT, League of Legends, Legends of Runeterra e 2XKO su qualsiasi disco.",
            app.config.stores.riot,
        ),
        StudioItem::HoyoPlayStore => render_simple_launcher_stage(
            app,
            crate::model::GameSource::HoyoPlay,
            "Enable HoYoPlay",
            "Attiva HoYoPlay",
            "Detects Genshin Impact, Honkai: Star Rail, Zenless Zone Zero & Honkai Impact 3rd.",
            "Rileva Genshin Impact, Honkai: Star Rail, Zenless Zone Zero e Honkai Impact 3rd.",
            app.config.stores.hoyoplay,
        ),
        StudioItem::ItchStore => render_simple_launcher_stage(
            app,
            crate::model::GameSource::Itch,
            "Enable itch.io",
            "Attiva itch.io",
            "Reads local itch app installations (butler.db) automatically.",
            "Legge automaticamente i giochi installati tramite l'app di itch.io.",
            app.config.stores.itch,
        ),
        StudioItem::RescanLibrary => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Rescan Full Library", "Scansiona Tutta la Libreria"),
                    Some(
                        i18n::t(
                            lang,
                            "Detect newly installed or removed games across all enabled launchers.",
                            "Rileva subito giochi aggiunti o rimossi su tutti i launcher attivi.",
                        )
                        .to_string(),
                    ),
                    action_tactile_button(
                        app,
                        crate::state::SettingsActionId::RescanLibrary,
                        Some(icons::refresh_icon("#ffffff")),
                        i18n::t(lang, "RESCAN LIBRARY", "SCANSIONA ORA"),
                        i18n::t(lang, "Rescanning…", "Scansione…"),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::RescanLibrary),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Refresh Auto-Fetched Covers", "Aggiorna Copertine Automatiche"),
                    Some(
                        i18n::t(
                            lang,
                            "Clears wrong/blurry auto-downloaded covers and re-fetches better matches (keeps custom imported covers).",
                            "Rimuove le copertine automatiche errate e scarica versioni migliori (mantiene quelle importate a mano).",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        Some(icons::reset_icon("#ffffff")),
                        i18n::t(lang, "REFRESH COVERS", "AGGIORNA COPERTINE"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::ClearAutoCoverCache),
                    ),
                ),
                stage_row(
                    app,2,i18n::t(lang,"DLC for all games","DLC per tutti i giochi"),
                    Some(i18n::t(lang,"Check installed and uninstalled games using local records and the public Steam catalog. Offline uses saved data.",
                        "Verifica giochi installati e non installati con dati locali e catalogo Steam. Offline usa i dati salvati.").to_owned()),
                    action_tactile_button(
                        app,crate::state::SettingsActionId::RefreshDlc,Some(icons::refresh_icon("#ffffff")),
                        i18n::t(lang,"REFRESH DLC","AGGIORNA DLC"),i18n::t(lang,"Checking DLC...","Verifica DLC..."),
                        BtnVariant::Normal,preset,Some(Message::RefreshDlc),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::EmulatorsAndScan => {
            let sub = if app.detected_emulators.is_empty() {
                "Dolphin, Cemu, PCSX2, RPCS3, Eden".to_string()
            } else {
                app.detected_emulators
                    .iter()
                    .map(|e| format!("{} ({} ROM)", e.name, e.rom_count))
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            stage_box(
                app,
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Auto-Detect Emulators & ROMs", "Rileva automaticamente emulatori e ROM"),
                    Some(sub),
                    toggle_switch(
                        app.config.emulators.auto_detect,
                        Message::ToggleAutoEmulators(!app.config.emulators.auto_detect),
                    ),
                ),
            )
        }
        StudioItem::CustomRomFolders => {
            let mut list = column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Add Custom Emulator (.exe)", "Aggiungi Emulatore (.exe)"),
                    Some(
                        i18n::t(
                            lang,
                            "Auto-recognizes Switch (Eden/Ryujinx/Yuzu/Suyu) & 15 other consoles + searches ROM folders.",
                            "Riconosce Switch (Eden/Ryujinx/Yuzu/Suyu) e 15 altre console + cerca le cartelle ROM.",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        Some(icons::folder_icon()),
                        i18n::t(lang, "ADD EMULATOR .EXE", "AGGIUNGI EMULATORE"),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::BrowseAddEmulatorExe),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Scan PC for Games & Emulators", "Cerca Giochi ed Emulatori sul PC"),
                    None,
                    tactile_button(
                        Some(icons::search_icon()),
                        i18n::t(lang, "SCAN PC", "RICERCA SUL PC"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenPcScanModal),
                    ),
                ),
                stage_row(
                    app,
                    2,
                    "RetroAchievements Username",
                    Some(if app.config.emulators.retroachievements_user.trim().is_empty() {
                        i18n::t(lang, "Not configured — required for emulator trophies", "Non impostato — necessario per gli obiettivi retro").to_string()
                    } else {
                        app.config.emulators.retroachievements_user.clone()
                    }),
                    tactile_button(
                        None,
                        i18n::t(lang, "EDIT USER", "NOME UTENTE"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenKeyboard(KeyboardTarget::RetroAchUser)),
                    ),
                ),
                stage_row(
                    app,
                    3,
                    "RetroAchievements Web API Key",
                    Some(if app.config.emulators.retroachievements_api_key.trim().is_empty() {
                        i18n::t(lang, "Optional — unlocks achievements & rarity in Details", "Opzionale — carica gli obiettivi nei Dettagli").to_string()
                    } else {
                        i18n::t(lang, "Configured (hidden)", "Configurata (nascosta)").to_string()
                    }),
                    tactile_button(
                        None,
                        i18n::t(lang, "EDIT KEY", "API KEY"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenKeyboard(KeyboardTarget::RetroAchApiKey)),
                    ),
                ),
            ]
            .spacing(10);

            for (i, ce) in app.config.emulators.custom_emulators.iter().enumerate() {
                let rom_cnt = scanners::emulators::scan_roms_across_dirs(
                    &ce.rom_dirs,
                    &ce.rom_exts,
                    &ce.console_id,
                )
                .len();
                let dirs_txt = if ce.rom_dirs.is_empty() {
                    i18n::t(lang, "No ROM folder set", "Nessuna cartella ROM").to_string()
                } else {
                    ce.rom_dirs.join(" · ")
                };
                list = list.push(stage_row(
                    app,
                    4 + i,
                    format!("{} ({rom_cnt} ROM)", ce.name),
                    Some(dirs_txt),
                    row![
                        tactile_button(
                            Some(icons::folder_icon()),
                            i18n::t(lang, "+ ROM FOLDER", "+ CARTELLA ROM"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::AddRomFolderForEmulator(ce.id.clone())),
                        ),
                        tactile_button(
                            None,
                            i18n::t(lang, "REMOVE", "RIMUOVI"),
                            BtnVariant::Danger,
                            preset,
                            Some(Message::RemoveCustomEmulator(ce.id.clone())),
                        ),
                    ]
                    .spacing(6)
                    .into(),
                ));
            }
            stage_box(app, list.into())
        }
        StudioItem::AutoScanSchedule => stage_box(
            app,
            column![
                stage_row_stacked(
                    app,
                    0,
                    i18n::t(lang, "Background Refresh Interval", "Intervallo Scansione Automatica"),
                    Some(
                        i18n::t(
                            lang,
                            "Automatically checks stores and emulator ROM folders while idle (never interrupts active gameplay).",
                            "Controlla automaticamente store e cartelle ROM mentre non giochi (sospesa durante le partite).",
                        )
                        .to_string(),
                    ),
                    segmented_bar(
                        ScanSchedule::ALL
                            .into_iter()
                            .map(|sc| {
                                (
                                    sc.label(lang).to_string(),
                                    app.config.ui.auto_scan_schedule == sc,
                                    Message::SetAutoScanSchedule(sc),
                                )
                            })
                            .collect(),
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Run Library Refresh Immediately", "Aggiorna Subito la Libreria"),
                    Some(
                        i18n::t(
                            lang,
                            "Detects newly installed or uninstalled games across all enabled launchers.",
                            "Rileva subito giochi installati o rimossi su tutti i launcher attivi.",
                        )
                        .to_string(),
                    ),
                    action_tactile_button(
                        app,
                        crate::state::SettingsActionId::RescanLibrary,
                        Some(icons::refresh_icon("#ffffff")),
                        i18n::t(lang, "RESCAN NOW", "SCANSIONA ORA"),
                        i18n::t(lang, "Rescanning…", "Scansione…"),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::RescanLibrary),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::ScanAndManualExe => {
            let target_shelf_label = if app.new_custom_shelf == "sw" {
                "Switch".to_string()
            } else if app.new_custom_shelf == "pc" {
                i18n::t(lang, "PC Games", "Giochi PC").to_string()
            } else if let Some(cat) = app
                .config
                .ui
                .categories
                .iter()
                .find(|c| format!("cat:{}", c.id) == app.new_custom_shelf)
            {
                cat.name.clone()
            } else {
                app.new_custom_shelf.clone()
            };
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(
                            lang,
                            "Find Standalone Games & Emulators on PC",
                            "Trova Giochi Autonomi ed Emulatori sul PC",
                        ),
                        Some(
                            i18n::t(
                                lang,
                                "osu!, HoYoPlay (Genshin Impact), Riot, Start Menu shortcuts & installed emulators.",
                                "osu!, HoYoPlay (Genshin Impact), Riot, Menu Start ed emulatori installati.",
                            )
                            .to_string(),
                        ),
                        row![
                            action_tactile_button(
                                app,
                                crate::state::SettingsActionId::PcScan,
                                Some(icons::search_icon()),
                                i18n::t(lang, "SCAN PC", "RICERCA SUL PC"),
                                i18n::t(lang, "Scanning PC…", "Ricerca sul PC…"),
                                BtnVariant::Primary,
                                preset,
                                Some(Message::OpenPcScanModal),
                            ),
                            action_tactile_button(
                                app,
                                crate::state::SettingsActionId::RescanLibrary,
                                Some(icons::refresh_icon("#ffffff")),
                                i18n::t(lang, "RESCAN LIBRARY", "SCANSIONA ORA"),
                                i18n::t(lang, "Rescanning…", "Scansione…"),
                                BtnVariant::Normal,
                                preset,
                                Some(Message::RescanLibrary),
                            ),
                        ]
                        .spacing(8)
                        .into(),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(
                            lang,
                            "Import Emulator & Auto-Scan Games",
                            "Aggiungi Emulatore (Auto-Rilevamento ROM)",
                        ),
                        Some(
                            i18n::t(
                                lang,
                                "Pick Switch (Eden/Ryujinx/Yuzu/Suyu) or any emulator .exe; prompts for folder if 0 ROMs found.",
                                "Scegli Switch (Eden/Ryujinx/Yuzu/Suyu) o altro .exe; chiede la cartella se non trova ROM.",
                            )
                            .to_string(),
                        ),
                        tactile_button(
                            Some(icons::folder_icon()),
                            i18n::t(lang, "ADD EMULATOR .EXE", "AGGIUNGI EMULATORE"),
                            BtnVariant::Primary,
                            preset,
                            Some(Message::BrowseAddEmulatorExe),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Custom Game Title", "Titolo gioco"),
                        None,
                        row![
                            container(
                                text_input(
                                    i18n::t(lang, "Game title", "Titolo gioco"),
                                    &app.new_custom_title,
                                )
                                .on_input(|s| Message::KeyboardEvent(iced::keyboard::Event::KeyPressed {
                                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::F24),
                                    modified_key: iced::keyboard::Key::Named(
                                        iced::keyboard::key::Named::F24
                                    ),
                                    physical_key: iced::keyboard::key::Physical::Unidentified(
                                        iced::keyboard::key::NativeCode::Windows(0),
                                    ),
                                    location: iced::keyboard::Location::Standard,
                                    modifiers: iced::keyboard::Modifiers::empty(),
                                    text: Some(s.into()),
                                }))
                                .padding([8, 12]),
                            )
                            .width(180),
                            tactile_button(
                                Some(icons::rename_icon()),
                                i18n::t(lang, "Keyboard", "Tastiera"),
                                BtnVariant::Normal,
                                preset,
                                Some(Message::OpenKeyboard(KeyboardTarget::CustomGameTitle)),
                            ),
                        ]
                        .spacing(8)
                        .into(),
                    ),
                    stage_row(
                        app,
                        3,
                        i18n::t(lang, "Game Executable (.exe / .lnk)", "Eseguibile (.exe / .lnk)"),
                        Some(if app.new_custom_exe.is_empty() {
                            i18n::t(lang, "No file selected", "Nessun file selezionato").to_string()
                        } else {
                            app.new_custom_exe.clone()
                        }),
                        tactile_button(
                            Some(icons::folder_icon()),
                            i18n::t(lang, "Browse .exe", "Sfoglia .exe"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::BrowseCustomGameExe),
                        ),
                    ),
                    stage_row(
                        app,
                        4,
                        i18n::t(lang, "Target Shelf / Category", "Scaffale / Categoria"),
                        None,
                        tactile_button(
                            None,
                            &target_shelf_label,
                            BtnVariant::Normal,
                            preset,
                            Some(Message::CycleNewCustomShelf),
                        ),
                    ),
                    stage_row(
                        app,
                        5,
                        i18n::t(lang, "Save & Fetch Online Info + Art", "Salva e Scarica Info + Cover"),
                        None,
                        tactile_button(
                            None,
                            i18n::t(lang, "ADD GAME", "AGGIUNGI GIOCO"),
                            BtnVariant::Primary,
                            preset,
                            Some(Message::SaveNewCustomGame),
                        ),
                    ),
                    stage_row(
                        app,
                        6,
                        i18n::t(
                            lang,
                            "Add Owned Uninstalled Game (No .exe)",
                            "Aggiungi Gioco Non Installato (Senza .exe)",
                        ),
                        Some(
                            i18n::t(
                                lang,
                                "Search online catalogs and add a launcher game to New Games without installing it first.",
                                "Cerca nei cataloghi online e aggiungi un titolo del tuo account senza installarlo prima.",
                            )
                            .to_string(),
                        ),
                        tactile_button(
                            None,
                            i18n::t(lang, "ADD UNINSTALLED GAME", "AGGIUNGI NON INSTALLATO"),
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenAddOwnedGame),
                        ),
                    ),
                ]
                .spacing(10)
                .into(),
            )
        }
        StudioItem::RestoreHiddenGames => stage_box(
            app,
            stage_row(
                app,
                0,
                i18n::t(lang, "Restore Hidden Games", "Ripristina giochi nascosti"),
                Some(if app.config.ui.hidden.is_empty() {
                    i18n::t(
                        lang,
                        "No games are currently hidden.",
                        "Al momento non ci sono giochi nascosti.",
                    )
                    .to_string()
                } else {
                    format!(
                        "{}: {}",
                        i18n::t(lang, "Hidden", "Nascosti"),
                        app.config.ui.hidden.join(", ")
                    )
                }),
                action_tactile_button(
                    app,
                    crate::state::SettingsActionId::RestoreHidden,
                    Some(icons::visibility_icon()),
                    format!(
                        "{} ({})",
                        i18n::t(lang, "Restore All", "Ripristina tutti"),
                        app.config.ui.hidden.len()
                    ),
                    i18n::t(lang, "Restoring…", "Ripristino…"),
                    BtnVariant::Primary,
                    preset,
                    (!app.config.ui.hidden.is_empty()).then_some(Message::UnhideAllGames),
                ),
            ),
        ),
        StudioItem::DownloadsTrackerPlanned => stage_box(
            app,
            stage_row(
                app,
                0,
                i18n::t(
                    lang,
                    "Downloads & Installs Hub",
                    "Hub Download e Installazioni",
                ),
                Some(
                    i18n::t(
                        lang,
                        "Track Steam progress, transfer speed and time remaining. Manage queued installs here.",
                        "Segui avanzamento, velocità e tempo residuo su Steam. Gestisci le installazioni in coda.",
                    )
                    .to_string(),
                ),
                tactile_button(
                    Some(icons::download_icon()),
                    i18n::t(lang, "OPEN DOWNLOADS HUB", "APRI HUB DOWNLOAD"),
                    BtnVariant::Primary,
                    preset,
                    Some(Message::OpenDownloads),
                ),
            ),
        ),
        StudioItem::WallpaperQuality => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Minimum Resolution", "Risoluzione minima"),
                    None,
                    segmented_bar(
                        vec![
                            (
                                WallpaperMinRes::Any.short_label(lang).to_string(),
                                wp.min_resolution == WallpaperMinRes::Any,
                                Message::SetWallpaperMinRes(WallpaperMinRes::Any),
                            ),
                            (
                                WallpaperMinRes::Hd720.short_label(lang).to_string(),
                                wp.min_resolution == WallpaperMinRes::Hd720,
                                Message::SetWallpaperMinRes(WallpaperMinRes::Hd720),
                            ),
                            (
                                WallpaperMinRes::Fhd1080.short_label(lang).to_string(),
                                wp.min_resolution == WallpaperMinRes::Fhd1080,
                                Message::SetWallpaperMinRes(WallpaperMinRes::Fhd1080),
                            ),
                            (
                                WallpaperMinRes::Qhd1440.short_label(lang).to_string(),
                                wp.min_resolution == WallpaperMinRes::Qhd1440,
                                Message::SetWallpaperMinRes(WallpaperMinRes::Qhd1440),
                            ),
                            (
                                WallpaperMinRes::Uhd4k.short_label(lang).to_string(),
                                wp.min_resolution == WallpaperMinRes::Uhd4k,
                                Message::SetWallpaperMinRes(WallpaperMinRes::Uhd4k),
                            ),
                        ],
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Target Aspect Ratio", "Proporzioni"),
                    None,
                    stepper_pill(
                        wp.aspect_ratio.label(lang),
                        preset,
                        Message::SetWallpaperAspect(prev_next_wp_aspect(wp.aspect_ratio, false)),
                        Message::SetWallpaperAspect(prev_next_wp_aspect(wp.aspect_ratio, true)),
                    ),
                ),
                stage_row(
                    app,
                    2,
                    i18n::t(
                        lang,
                        "Accept Smaller Wallpapers If Needed",
                        "Accetta sfondi più piccoli se necessario",
                    ),
                    Some(
                        i18n::t(
                            lang,
                            "Still requires at least 1000 px wide (blocks tiny thumbnails)",
                            "Richiede sempre almeno 1000 px di larghezza (blocca le miniature)",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        wp.allow_lower_res_fallback,
                        Message::ToggleWallpaperLowerResFallback(!wp.allow_lower_res_fallback),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::WallpaperSources => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(
                        lang,
                        "Internet Wallpaper Search (Wallhaven)",
                        "Ricerca Internet (Wallhaven)",
                    ),
                    Some(
                        i18n::t(
                            lang,
                            "Searches <Game Name> wallpaper at your chosen resolution & ratio, stepping 1st → 2nd → 3rd",
                            "Cerca <Titolo> wallpaper alla risoluzione scelta, passando dal 1° al 2°, 3° risultato",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        wp.include_web_wallpaper_search,
                        Message::ToggleWallpaperWebSearch(!wp.include_web_wallpaper_search),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Steam Store Screenshots", "Screenshot Store Steam"),
                    None,
                    toggle_switch(
                        wp.include_steam_screenshots,
                        Message::ToggleWallpaperSteamShots(!wp.include_steam_screenshots),
                    ),
                ),
                stage_row(
                    app,
                    2,
                    i18n::t(lang, "Official Hero & Gallery Art", "Hero ufficiali e gallerie"),
                    None,
                    toggle_switch(
                        wp.include_official_artwork,
                        Message::ToggleWallpaperOfficialArt(!wp.include_official_artwork),
                    ),
                ),
                stage_row(
                    app,
                    3,
                    i18n::t(
                        lang,
                        "Non-Steam Game Catalogs",
                        "Cataloghi per giochi non Steam",
                    ),
                    Some("Steam title lookup · GOG · Nintendo · SteamGridDB".to_string()),
                    toggle_switch(
                        wp.include_non_steam_sources,
                        Message::ToggleWallpaperNonSteamSources(!wp.include_non_steam_sources),
                    ),
                ),
                stage_row(
                    app,
                    4,
                    i18n::t(
                        lang,
                        "Don't Repeat Skipped Wallpapers",
                        "Non ripetere sfondi già provati",
                    ),
                    None,
                    toggle_switch(
                        wp.skip_seen_urls,
                        Message::ToggleWallpaperSkipSeen(!wp.skip_seen_urls),
                    ),
                ),
            ]
            .spacing(10)
            .into(),
        ),
        StudioItem::SteamGridDbKey => stage_box(
            app,
            stage_row(
                app,
                0,
                i18n::t(lang, "SteamGridDB API Key", "Chiave API SteamGridDB"),
                Some(if wp.steamgriddb_api_key.trim().is_empty() {
                    i18n::t(lang, "No key configured", "Nessuna chiave configurata").to_string()
                } else {
                    i18n::t(lang, "Configured and active", "Configurata e attiva").to_string()
                }),
                tactile_button(
                    Some(icons::key_icon("#ffffff")),
                    if wp.steamgriddb_api_key.trim().is_empty() {
                        i18n::t(lang, "Enter API Key", "Inserisci chiave")
                    } else {
                        i18n::t(lang, "Edit API Key", "Modifica chiave")
                    },
                    BtnVariant::Primary,
                    preset,
                    Some(Message::OpenKeyboard(KeyboardTarget::SteamGridDbApiKey)),
                ),
            ),
        ),
        StudioItem::MutedReminders => {
            let entries = muted_reminder_entries(app);
            let total = entries.len();
            let mut col = column![stage_row(
                app,
                0,
                i18n::t(lang, "Unmute All Game Alerts", "Riattiva tutti gli avvisi"),
                Some(if total == 0 {
                    i18n::t(
                        lang,
                        "All per-game Max-5 Limit & Search Help reminders are active.",
                        "Tutti gli avvisi dei singoli giochi sono attualmente attivi.",
                    )
                    .to_string()
                } else {
                    format!(
                        "{total} {}",
                        i18n::t(lang, "muted alert(s)", "avvisi disattivati")
                    )
                }),
                tactile_button(
                    Some(icons::reset_icon("#ffffff")),
                    format!("{} ({total})", i18n::t(lang, "Unmute All", "Riattiva tutti")),
                    BtnVariant::Primary,
                    preset,
                    (total > 0).then_some(Message::ResetWallpaperReminders),
                ),
            )]
            .spacing(10);

            for (idx, (gid, title, is_limit)) in entries.into_iter().enumerate() {
                let focused = app.studio_pane == StudioPane::Stage && app.studio_stage_idx == 1 + idx;
                let badge_lbl = if is_limit {
                    i18n::t(lang, "MAX-5 LIMIT", "LIMITE 5 SFONDI")
                } else {
                    i18n::t(lang, "SEARCH HELP", "AIUTO RICERCA")
                };
                let kind_explain = if is_limit {
                    i18n::t(
                        lang,
                        "Skips the warning before replacing the oldest wallpaper when adding a 6th",
                        "Salta l'avviso prima di sostituire lo sfondo più vecchio al 6° salvataggio",
                    )
                } else {
                    i18n::t(
                        lang,
                        "Skips the filter tip when wallpaper search returns no match",
                        "Salta il consiglio sui filtri quando la ricerca non trova sfondi",
                    )
                };
                let badge_pill = container(
                    row![
                        svg(if is_limit {
                            icons::warning_icon("#fde68a")
                        } else {
                            icons::info_icon("#99f6e4")
                        })
                        .width(12)
                        .height(12),
                        text(badge_lbl)
                            .size(10.5)
                            .font(theme::font_bold())
                            .color(if is_limit {
                                Color::from_rgb(0.992, 0.855, 0.365)
                            } else {
                                Color::from_rgb(0.600, 0.965, 0.894)
                            }),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([3, 8])
                .style(move |_| container::Style {
                    background: Some(Background::Color(if is_limit {
                        Color::from_rgba(0.961, 0.620, 0.043, 0.17)
                    } else {
                        Color::from_rgba(0.200, 0.720, 0.620, 0.16)
                    })),
                    border: Border {
                        radius: 999.0.into(),
                        width: 1.0,
                        color: if is_limit {
                            Color::from_rgba(0.984, 0.749, 0.141, 0.48)
                        } else {
                            Color::from_rgba(0.450, 0.900, 0.780, 0.45)
                        },
                    },
                    ..Default::default()
                });
                let msg = if is_limit {
                    Message::UnmuteWallpaperLimitGame(gid)
                } else {
                    Message::UnmuteWallpaperHelpGame(gid)
                };
                col = col.push(
                    container(
                        row![
                            column![
                                row![
                                    text(title)
                                        .size(15.5)
                                        .font(theme::font_bold())
                                        .color(Color::WHITE),
                                    badge_pill,
                                ]
                                .spacing(10)
                                .align_y(Alignment::Center),
                                text(kind_explain)
                                    .size(12.5)
                                    .color(theme::TEXT_MUTED),
                            ]
                            .spacing(4)
                            .width(Length::Fill),
                            tactile_button(
                                None,
                                i18n::t(lang, "Unmute", "Riattiva"),
                                BtnVariant::Normal,
                                preset,
                                Some(msg),
                            ),
                        ]
                        .spacing(14)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([13, 16])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if focused {
                            Color::from_rgb(0.185, 0.145, 0.265)
                        } else {
                            Color::from_rgb(0.125, 0.098, 0.175)
                        })),
                        border: Border {
                            radius: 13.0.into(),
                            width: if focused { 2.2 } else { 1.0 },
                            color: if focused {
                                Color::WHITE
                            } else if is_limit {
                                Color::from_rgba(0.984, 0.749, 0.141, 0.24)
                            } else {
                                Color::from_rgba(0.450, 0.900, 0.780, 0.22)
                            },
                        },
                        ..Default::default()
                    }),
                );
            }
            stage_box(
                app,
                hidden_vscroll(col).height(Length::Fixed(340.0)).into(),
            )
        }
        StudioItem::Language => stage_box(
            app,
            stage_row(
                app,
                0,
                i18n::t(lang, "Interface Language", "Lingua interfaccia"),
                None,
                segmented_bar(
                    vec![
                        ("English".to_string(), lang == Lang::En, Message::SetLanguage(Lang::En)),
                        ("Italiano".to_string(), lang == Lang::It, Message::SetLanguage(Lang::It)),
                    ],
                    preset,
                ),
            ),
        ),
        StudioItem::AudioAndVolume => {
            let vol_pct = (app.config.audio.volume * 100.0).round() as u16;
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(lang, "UI Navigation Sounds", "Suoni di navigazione"),
                        None,
                        toggle_switch(
                            app.config.audio.sound_enabled,
                            Message::ToggleSound(!app.config.audio.sound_enabled),
                        ),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "Master Volume", "Volume audio"),
                        None,
                        big_slider(
                            vol_pct,
                            0..=100,
                            format!("{vol_pct}%"),
                            preset,
                            |v| Message::SetVolume(v as f32 / 100.0),
                        ),
                    ),
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::SoundPacks => stage_box(
            app,
            column![
                stage_row_stacked(
                    app,
                    0,
                    i18n::t(lang, "Synthesized UI Sound Pack", "Pacchetto Suoni Interfaccia"),
                    Some(app.config.audio.sound_pack.desc(lang).to_string()),
                    segmented_bar(
                        SoundPack::ALL
                            .into_iter()
                            .map(|pk| {
                                (
                                    pk.label(lang).to_string(),
                                    app.config.audio.sound_pack == pk,
                                    Message::SetSoundPack(pk),
                                )
                            })
                            .collect(),
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Audition Active Pack", "Ascolta il Pacchetto Scelto"),
                    Some(
                        i18n::t(
                            lang,
                            "Plays a sample navigation and unlock chime using the current sound pack.",
                            "Riproduce un esempio di conferma e obiettivo con il profilo sonoro selezionato.",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "PREVIEW SOUND", "PROVA SUONO"),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::PreviewSoundPack(app.config.audio.sound_pack)),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::PauseWhilePlaying => {
            let lcfg = &app.config.launch;
            stage_box(
                app,
                column![
                    stage_row(
                        app,
                        0,
                        i18n::t(
                            lang,
                            "Pause App & Release Memory While Playing",
                            "Sospendi app e libera memoria in gioco",
                        ),
                        Some(
                            i18n::t(
                                lang,
                                "Drops Gameshelf GPU & CPU usage to 0% while any game runs",
                                "Azzera l'uso di GPU e CPU finché il gioco resta aperto",
                            )
                            .to_string(),
                        ),
                        toggle_switch(
                            lcfg.true_sleep_mode,
                            Message::ToggleTrueSleep(!lcfg.true_sleep_mode),
                        ),
                    ),
                    stage_row_stacked(
                        app,
                        1,
                        i18n::t(lang, "Startup Splash Speed", "Velocità schermata iniziale"),
                        Some(
                            i18n::t(
                                lang,
                                "Switch Library opaque curtain shields cover warming; 1100 ms matches Boxshelf timing.",
                                "Schermata opaca in stile Switch Library che copre il caricamento delle copertine.",
                            )
                            .to_string(),
                        ),
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "INSTANT (0 MS)", "ISTANTANEA (0 MS)").to_string(),
                                    lcfg.intro_ms == 0,
                                    Message::SetIntroMs(0),
                                ),
                                (
                                    i18n::t(lang, "FAST (650 MS)", "RAPIDA (650 MS)").to_string(),
                                    lcfg.intro_ms > 0 && lcfg.intro_ms <= 750,
                                    Message::SetIntroMs(650),
                                ),
                                (
                                    i18n::t(lang, "SWITCH DEFAULT (1100 MS)", "SWITCH DEFAULT (1100 MS)").to_string(),
                                    lcfg.intro_ms > 750,
                                    Message::SetIntroMs(1100),
                                ),
                            ],
                            preset,
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Ambient Background Waves", "Onde animate sullo sfondo"),
                        Some(
                            i18n::t(
                                lang,
                                "Turn off for zero idle GPU draw on battery / handhelds while keeping carousel glides",
                                "Disattiva per risparmiare GPU e batteria mantenendo gli scorrimenti delle schede",
                            )
                            .to_string(),
                        ),
                        toggle_switch(
                            lcfg.ambient_backdrop_waves,
                            Message::ToggleAmbientWaves(!lcfg.ambient_backdrop_waves),
                        ),
                    ),
                    stage_row(
                        app,
                        3,
                        i18n::t(lang, "Cover Pre-Loading Range", "Pre-caricamento copertine"),
                        Some(
                            i18n::t(
                                lang,
                                "Minimal uses less RAM; Wide keeps fast scrolling instant",
                                "Minimo usa meno RAM; Ampio mantiene fluido lo scorrimento veloce",
                            )
                            .to_string(),
                        ),
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "Minimal", "Minimo").to_string(),
                                    lcfg.cover_preload_depth == CoverPreloadDepth::Minimal,
                                    Message::SetCoverPreloadDepth(CoverPreloadDepth::Minimal),
                                ),
                                (
                                    i18n::t(lang, "Balanced", "Bilanciato").to_string(),
                                    lcfg.cover_preload_depth == CoverPreloadDepth::Balanced,
                                    Message::SetCoverPreloadDepth(CoverPreloadDepth::Balanced),
                                ),
                                (
                                    i18n::t(lang, "Wide", "Ampio").to_string(),
                                    lcfg.cover_preload_depth == CoverPreloadDepth::Wide,
                                    Message::SetCoverPreloadDepth(CoverPreloadDepth::Wide),
                                ),
                            ],
                            preset,
                        ),
                    ),
                    stage_row(
                        app,
                        4,
                        i18n::t(lang, "Achievement Auto-Refresh", "Aggiornamento obiettivi"),
                        Some(
                            i18n::t(
                                lang,
                                "How often Gameshelf checks for newly unlocked Steam achievements",
                                "Frequenza con cui Gameshelf controlla i nuovi obiettivi sbloccati",
                            )
                            .to_string(),
                        ),
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "Off", "Spento").to_string(),
                                    lcfg.ach_poll_secs == 0,
                                    Message::SetAchPollSecs(0),
                                ),
                                (
                                    i18n::t(lang, "Every 3s", "Ogni 3s").to_string(),
                                    lcfg.ach_poll_secs == 3,
                                    Message::SetAchPollSecs(3),
                                ),
                                (
                                    i18n::t(lang, "Every 10s", "Ogni 10s").to_string(),
                                    lcfg.ach_poll_secs >= 10,
                                    Message::SetAchPollSecs(10),
                                ),
                            ],
                            preset,
                        ),
                    ),
                    stage_row(
                        app,
                        5,
                        i18n::t(lang, "In-Game Screen Mode", "Schermata mentre giochi"),
                        Some(
                            i18n::t(
                                lang,
                                "Now Playing Hub shows live session timer, info & achievements (~0% idle GPU); Deep Sleep minimizes completely",
                                "Hub In Gioco mostra timer, info e obiettivi (~0% GPU); Sospensione Profonda riduce subito a icona",
                            )
                            .to_string(),
                        ),
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "Now Playing Hub", "Hub In Gioco").to_string(),
                                    lcfg.in_game_mode == InGameMode::NowPlayingHub,
                                    Message::SetInGameMode(InGameMode::NowPlayingHub),
                                ),
                                (
                                    i18n::t(lang, "Deep Sleep", "Sospensione").to_string(),
                                    lcfg.in_game_mode == InGameMode::DeepSleep,
                                    Message::SetInGameMode(InGameMode::DeepSleep),
                                ),
                            ],
                            preset,
                        ),
                    ),
                ]
                .spacing(10)
                .into(),
            )
        }
        StudioItem::ControllerAndInGame => stage_box(
            app,
            stage_row(
                app,
                0,
                i18n::t(
                    lang,
                    "Force-Close Emulator / Custom Game (Hold L3 + R3)",
                    "Chiudi emulatore / gioco manuale (Tieni L3 + R3)",
                ),
                Some(if app.controller_connected {
                    format!(
                        "{:?} · {}",
                        app.controller_brand,
                        i18n::t(
                            lang,
                            "Does not close Steam or PC store games",
                            "Non chiude i giochi Steam o di altri store PC",
                        )
                    )
                } else {
                    i18n::t(
                        lang,
                        "Does not close Steam or PC store games",
                        "Non chiude i giochi Steam o di altri store PC",
                    )
                    .to_string()
                }),
                toggle_switch(
                    app.config.launch.quit_combo_l3_r3,
                    Message::ToggleQuitCombo(!app.config.launch.quit_combo_l3_r3),
                ),
            ),
        ),
        StudioItem::ControllerPrompts => {
            let brand_lbl = match app.detected_controller_brand {
                ControllerBrand::PlayStation => "PlayStation",
                ControllerBrand::Nintendo => "Nintendo",
                ControllerBrand::Xbox => "Xbox",
                ControllerBrand::Generic => i18n::t(lang, "Generic", "Generico"),
                ControllerBrand::KeyboardMouse => i18n::t(lang, "Keyboard / Mouse", "Tastiera / Mouse"),
            };
            let detected_sub = if app.controller_connected {
                let dev = app
                    .detected_controller_name
                    .as_deref()
                    .unwrap_or("Controller");
                match lang {
                    Lang::En => format!("Detected: {dev} ({brand_lbl}) · Pad icons prioritized when connected. Pick PS5/Xbox/Nintendo to force."),
                    Lang::It => format!("Rilevato: {dev} ({brand_lbl}) · Priorità icone pad quando connesso. Scegli PS5/Xbox/Nintendo per forzare."),
                }
            } else {
                match lang {
                    Lang::En => format!("{brand_lbl} · Pick PS5, Xbox, or Nintendo anytime to force controller icons."),
                    Lang::It => format!("{brand_lbl} · Scegli PS5, Xbox o Nintendo per forzare le icone pad."),
                }
            };
            stage_box(
                app,
                column![
                    stage_row_stacked(
                        app,
                        0,
                        i18n::t(lang, "Button Prompt Style", "Stile Icone Tasti"),
                        Some(detected_sub),
                        segmented_bar(
                            vec![
                                (
                                    i18n::t(lang, "Auto", "Auto").to_string(),
                                    app.config.launch.prompt_override == PromptStyleOverride::Auto,
                                    Message::SetPromptOverride(PromptStyleOverride::Auto),
                                ),
                                (
                                    "Xbox".to_string(),
                                    app.config.launch.prompt_override == PromptStyleOverride::Xbox,
                                    Message::SetPromptOverride(PromptStyleOverride::Xbox),
                                ),
                                (
                                    "PS5".to_string(),
                                    app.config.launch.prompt_override == PromptStyleOverride::PlayStation,
                                    Message::SetPromptOverride(PromptStyleOverride::PlayStation),
                                ),
                                (
                                    "Nintendo".to_string(),
                                    app.config.launch.prompt_override == PromptStyleOverride::Nintendo,
                                    Message::SetPromptOverride(PromptStyleOverride::Nintendo),
                                ),
                                (
                                    i18n::t(lang, "KB", "Tast.").to_string(),
                                    app.config.launch.prompt_override == PromptStyleOverride::KeyboardMouse,
                                    Message::SetPromptOverride(PromptStyleOverride::KeyboardMouse),
                                ),
                            ],
                            preset,
                        ),
                    ),
                    stage_row(
                        app,
                        1,
                        i18n::t(lang, "Nintendo A/B Swap (East = Confirm)", "Scambio A/B Nintendo (Destra = Conferma)"),
                        Some(
                            i18n::t(
                                lang,
                                "Use classic Nintendo East (A) confirm / South (B) back when using Nintendo controllers",
                                "Usa il layout classico Nintendo (A a destra per confermare, B in basso per tornare indietro)",
                            )
                            .to_string(),
                        ),
                        toggle_switch(
                            app.config.launch.nintendo_swap_ab,
                            Message::ToggleNintendoSwapAb(!app.config.launch.nintendo_swap_ab),
                        ),
                    ),
                    stage_row(
                        app,
                        2,
                        i18n::t(lang, "Analog Stick Deadzone", "Zona Morta Levetta Analogica"),
                        Some(match lang {
                            Lang::En => format!("{}% threshold before stick moves selection", app.config.launch.stick_deadzone_pct),
                            Lang::It => format!("Soglia al {}% prima di spostare la selezione", app.config.launch.stick_deadzone_pct),
                        }),
                        row![
                            tactile_button(None, "-5%", BtnVariant::Normal, preset, Some(Message::AdjustStickDeadzone(-5))),
                            container(
                                text(format!("{}%", app.config.launch.stick_deadzone_pct))
                                    .size(13)
                                    .font(theme::font_bold())
                                    .color(Color::WHITE),
                            )
                            .padding([6, 12]),
                            tactile_button(None, "+5%", BtnVariant::Normal, preset, Some(Message::AdjustStickDeadzone(5))),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .into(),
                    ),
                    stage_row(
                        app,
                        3,
                        i18n::t(lang, "Controller Vibration (Rumble)", "Vibrazione Controller"),
                        None,
                        row![
                            tactile_button(
                                None,
                                i18n::t(lang, "TEST RUMBLE", "PROVA VIBRAZIONE"),
                                BtnVariant::Normal,
                                preset,
                                Some(Message::TestRumble),
                            ),
                            toggle_switch(
                                app.config.launch.rumble_enabled,
                                Message::ToggleRumble(!app.config.launch.rumble_enabled),
                            ),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .into(),
                    ),
                    stage_row_stacked(
                        app,
                        4,
                        i18n::t(lang, "Quick Remap Preset", "Rimappatura Rapida Tasti"),
                        None,
                        segmented_bar(
                            ControllerRemapPreset::ALL
                                .into_iter()
                                .map(|rp| {
                                    (
                                        rp.label(lang).to_string(),
                                        app.config.launch.controller_remap == rp,
                                        Message::SetControllerRemap(rp),
                                    )
                                })
                                .collect(),
                            preset,
                        ),
                    ),
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::AchPopupStyle => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "ENABLE IN-GAME POP-UPS", "ATTIVA NOTIFICHE IN GIOCO"),
                    Some(
                        i18n::t(
                            lang,
                            "Show a native transparent overlay whenever a game unlocks an achievement.",
                            "Mostra una notifica trasparente in gioco appena sblocchi un obiettivo.",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        app.config.launch.ach_popups_enabled,
                        Message::ToggleAchPopups,
                    ),
                ),
                stage_row_stacked(
                    app,
                    1,
                    i18n::t(lang, "Screen Corner", "Angolo dello Schermo"),
                    None,
                    segmented_bar(
                        PopupCorner::ALL
                            .into_iter()
                            .map(|c| {
                                (
                                    c.label(lang).to_string(),
                                    app.config.launch.ach_popup_corner == c,
                                    Message::SetAchPopupCorner(c),
                                )
                            })
                            .collect(),
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    2,
                    i18n::t(lang, "Display Duration", "Durata sullo Schermo"),
                    Some(match lang {
                        Lang::En => format!(
                            "{:.1}s visible on screen",
                            app.config.launch.ach_popup_duration_ms as f32 / 1000.0
                        ),
                        Lang::It => format!(
                            "{:.1}s visibile sullo schermo",
                            app.config.launch.ach_popup_duration_ms as f32 / 1000.0
                        ),
                    }),
                    row![
                        tactile_button(None, "-0.5s", BtnVariant::Normal, preset, Some(Message::AdjustAchPopupDuration(-500))),
                        container(
                            text(format!("{:.1}s", app.config.launch.ach_popup_duration_ms as f32 / 1000.0))
                                .size(13.5)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                        )
                        .padding([6, 12]),
                        tactile_button(None, "+0.5s", BtnVariant::Normal, preset, Some(Message::AdjustAchPopupDuration(500))),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .into(),
                ),
                stage_row_stacked(
                    app,
                    3,
                    i18n::t(lang, "Rarity Glow Halo", "Intensità Bagliore Rarità"),
                    None,
                    segmented_bar(
                        PopupGlowLevel::ALL
                            .into_iter()
                            .map(|gl| {
                                (
                                    gl.label(lang).to_string(),
                                    app.config.launch.ach_popup_glow == gl,
                                    Message::SetAchPopupGlow(gl),
                                )
                            })
                            .collect(),
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    4,
                    i18n::t(lang, "Play Unlock Chime", "Suono allo Sblocco"),
                    None,
                    toggle_switch(
                        app.config.launch.ach_popup_sound,
                        Message::ToggleAchPopupSound,
                    ),
                ),
                stage_row(
                    app,
                    5,
                    i18n::t(lang, "Preview Live Overlay", "Anteprima Notifica Reale"),
                    Some(
                        i18n::t(
                            lang,
                            "Spawns the actual A1-2 + M3 overlay toast cleanly in your selected corner.",
                            "Mostra dal vivo la vera notifica A1-2 con animazione M3 nell'angolo scelto.",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "TEST POP-UP", "PROVA NOTIFICA"),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::TestAchPopup),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::AchPopupElements => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Show Rarity Pill & %", "Mostra Badge Rarità e %"),
                    None,
                    toggle_switch(
                        app.config.launch.ach_popup_show_rarity,
                        Message::ToggleAchPopupRarity,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "Show Unlock Description", "Mostra Descrizione Obiettivo"),
                    None,
                    toggle_switch(
                        app.config.launch.ach_popup_show_desc,
                        Message::ToggleAchPopupDesc,
                    ),
                ),
                stage_row(
                    app,
                    2,
                    i18n::t(lang, "Show Bottom Progress Bar", "Mostra Barra Progresso"),
                    None,
                    toggle_switch(
                        app.config.launch.ach_popup_show_bar,
                        Message::ToggleAchPopupBar,
                    ),
                ),
                stage_row(
                    app,
                    3,
                    i18n::t(lang, "Pinned Achievements Limit", "Massimo Obiettivi Fissati"),
                    Some(
                        i18n::t(
                            lang,
                            "How many achievements can be pinned on each game's card (1 to 5).",
                            "Quanti obiettivi possono essere fissati per ciascun gioco (da 1 a 5).",
                        )
                        .to_string(),
                    ),
                    row![
                        tactile_button(None, "-", BtnVariant::Normal, preset, Some(Message::AdjustMaxPinnedAchievements(-1))),
                        container(
                            text(format!("{}", app.config.launch.max_pinned_achievements.clamp(1, 5)))
                                .size(13.5)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                        )
                        .padding([6, 12]),
                        tactile_button(None, "+", BtnVariant::Normal, preset, Some(Message::AdjustMaxPinnedAchievements(1))),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .into(),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::AchTracking => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "SUPPRESS OTHER STORE POP-UPS", "DISATTIVA POP-UP ALTRI STORE"),
                    Some(
                        i18n::t(
                            lang,
                            "Mutes Steam (Notification_* + NotifyAchievement, backed up) and Xbox Game Bar. Restart Steam once so Steam reloads the setting.",
                            "Disattiva le notifiche obiettivi di Steam (con backup automatico) e Xbox Game Bar. Riavvia Steam una volta per applicare subito.",
                        )
                        .to_string(),
                    ),
                    row![
                        tactile_button(
                            None,
                            i18n::t(lang, "APPLY & RESTART STEAM", "APPLICA E RIAVVIA STEAM"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::RestartSteamAndApplySuppression),
                        ),
                        toggle_switch(
                            app.config.launch.ach_suppress_other_popups,
                            Message::ToggleSuppressOtherPopups,
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .into(),
                ),
                stage_row_stacked(
                    app,
                    1,
                    i18n::t(lang, "Live Unlock Poll Rate", "Frequenza Controllo Sblocchi"),
                    Some(
                        i18n::t(
                            lang,
                            "Polls Steam locally and RetroAchievements / GOG / Xbox while playing.",
                            "Aggiorna dal vivo obiettivi Steam, RetroAchievements, GOG e Xbox mentre giochi.",
                        )
                        .to_string(),
                    ),
                    segmented_bar(
                        vec![
                            (
                                i18n::t(lang, "Off", "Spento").to_string(),
                                app.config.launch.ach_poll_secs == 0,
                                Message::SetAchPollSecs(0),
                            ),
                            (
                                i18n::t(lang, "Every 3s", "Ogni 3s").to_string(),
                                app.config.launch.ach_poll_secs == 3,
                                Message::SetAchPollSecs(3),
                            ),
                            (
                                i18n::t(lang, "Every 10s", "Ogni 10s").to_string(),
                                app.config.launch.ach_poll_secs >= 10,
                                Message::SetAchPollSecs(10),
                            ),
                        ],
                        preset,
                    ),
                ),
                stage_row_stacked(
                    app,
                    2,
                    i18n::t(lang, "Default Details Sort Order", "Ordine Predefinito nei Dettagli"),
                    None,
                    segmented_bar(
                        AchSortMode::ALL
                            .into_iter()
                            .map(|sm| {
                                (
                                    sm.label(lang).to_string(),
                                    app.config.ui.default_ach_sort == sm,
                                    Message::SetDefaultAchSort(sm),
                                )
                            })
                            .collect(),
                        preset,
                    ),
                ),
                stage_row_stacked(
                    app,
                    3,
                    i18n::t(lang, "Default Details Filter", "Filtro Predefinito nei Dettagli"),
                    None,
                    segmented_bar(
                        AchFilterMode::ALL
                            .into_iter()
                            .map(|fm| {
                                (
                                    fm.label(lang).to_string(),
                                    app.config.ui.default_ach_filter == fm,
                                    Message::SetDefaultAchFilter(fm),
                                )
                            })
                            .collect(),
                        preset,
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::AchAccounts => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "Xbox OpenXBL API Key", "Chiave OpenXBL Xbox"),
                    Some(if app.config.stores.xbox_openxbl_key.trim().is_empty() {
                        i18n::t(lang, "Optional — unlocks live Xbox achievements", "Opzionale — abilita gli obiettivi Xbox Live").to_string()
                    } else {
                        i18n::t(lang, "Configured (hidden)", "Configurata (nascosta)").to_string()
                    }),
                    tactile_button(
                        None,
                        i18n::t(lang, "EDIT KEY", "INSERISCI CHIAVE"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenKeyboard(KeyboardTarget::XboxOpenXblKey)),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    "RetroAchievements Username",
                    Some(if app.config.emulators.retroachievements_user.trim().is_empty() {
                        i18n::t(lang, "Not set — required for emulator trophies", "Non impostato — necessario per trofei retro").to_string()
                    } else {
                        app.config.emulators.retroachievements_user.clone()
                    }),
                    tactile_button(
                        None,
                        i18n::t(lang, "EDIT USER", "NOME UTENTE"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenKeyboard(KeyboardTarget::RetroAchUser)),
                    ),
                ),
                stage_row(
                    app,
                    2,
                    "RetroAchievements Web API Key",
                    Some(if app.config.emulators.retroachievements_api_key.trim().is_empty() {
                        i18n::t(lang, "Optional — loads emulator achievements & rarity", "Opzionale — carica trofei emulatori e rarità").to_string()
                    } else {
                        i18n::t(lang, "Configured (hidden)", "Configurata (nascosta)").to_string()
                    }),
                    tactile_button(
                        None,
                        i18n::t(lang, "EDIT KEY", "API KEY"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenKeyboard(KeyboardTarget::RetroAchApiKey)),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::SteamLaunchBehavior => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(
                        lang,
                        "Steam Launch Speed & Pop-Ups",
                        "Velocità e finestre all'avvio Steam",
                    ),
                    Some(
                        i18n::t(
                            lang,
                            "Fastest skips Steam pop-ups & startup checks; Normal shows full Steam",
                            "Rapido salta pop-up e controlli iniziali; Normale apre Steam normalmente",
                        )
                        .to_string(),
                    ),
                    segmented_bar(
                        vec![
                            (
                                i18n::t(lang, "Fastest & Quiet", "Rapido e silenzioso").to_string(),
                                app.config.launch.steam_launch_mode == SteamLaunchMode::FastestQuiet,
                                Message::SetSteamLaunchMode(SteamLaunchMode::FastestQuiet),
                            ),
                            (
                                i18n::t(lang, "Quiet Only", "Solo silenzioso").to_string(),
                                app.config.launch.steam_launch_mode == SteamLaunchMode::QuietOnly,
                                Message::SetSteamLaunchMode(SteamLaunchMode::QuietOnly),
                            ),
                            (
                                i18n::t(lang, "Normal Steam", "Steam normale").to_string(),
                                app.config.launch.steam_launch_mode == SteamLaunchMode::Normal,
                                Message::SetSteamLaunchMode(SteamLaunchMode::Normal),
                            ),
                        ],
                        preset,
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(
                        lang,
                        "Keep Steam Ready in Background",
                        "Tieni Steam pronto in background",
                    ),
                    Some(
                        i18n::t(
                            lang,
                            "Starts Steam quietly when Gameshelf opens so your first game launches ~10s faster",
                            "Avvia Steam in silenzio all'apertura dell'app per avviare i giochi ~10s più velocemente",
                        )
                        .to_string(),
                    ),
                    toggle_switch(
                        app.config.launch.steam_prewarm,
                        Message::ToggleSteamPrewarm(!app.config.launch.steam_prewarm),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::Troubleshooting=>stage_box(app,column![
            text(crate::support::summary(app)).size(16).color(theme::TEXT_PRIMARY),
            stage_row(app,0,i18n::t(lang,"Save this report","Salva questo rapporto"),None,
                tactile_button(None,i18n::t(lang,"SAVE AS","SALVA CON NOME"),BtnVariant::Primary,preset,Some(Message::ExportSummary)))
        ].spacing(18).into()),
        #[cfg(feature="developer")]
        StudioItem::Developer=>{
            use crate::developer::Action;
            let rows=column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang,"Open Developer Tools","Apri strumenti sviluppatore"),
                    Some("Ctrl+Shift+D".into()),
                    tactile_button(None,i18n::t(lang,"OPEN","APRI"),BtnVariant::Primary,preset,Some(Message::Tools(Action::EnableAndOpen))),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang,"Developer Mode","Modalità sviluppatore"),
                    Some(i18n::t(lang,"Keep active for this session","Attiva per questa sessione").to_owned()),
                    tactile_button(None,if app.tools.enabled{i18n::t(lang,"DISABLE","DISATTIVA")}else{i18n::t(lang,"ENABLE","ATTIVA")},BtnVariant::Normal,preset,Some(Message::Tools(Action::Enable))),
                ),
            ].spacing(16);
            stage_box(app,rows.into())
        }
        #[cfg(not(feature="developer"))]
        StudioItem::Developer=>{
            let rows=column![stage_row(
                app,
                0,
                i18n::t(lang,"Download Gameshelf-Developer.exe","Scarica Gameshelf-Developer.exe"),
                Some(i18n::t(lang,"Ready-to-run build on GitHub Releases","Build pronta all'uso su GitHub Releases").to_owned()),
                tactile_button(
                    None,
                    i18n::t(lang,"OPEN RELEASES","APRI RELEASES"),
                    BtnVariant::Primary,
                    preset,
                    Some(Message::OpenFeedbackUrl("https://github.com/Fuocopi/Gameshelf/releases/latest".to_string())),
                ),
            )].spacing(16);
            stage_box(app,rows.into())
        }
        StudioItem::SetupAndBackup => stage_box(
            app,
            column![
                stage_row(
                    app,
                    0,
                    i18n::t(lang, "First-Time Setup Wizard", "Configurazione iniziale guidata"),
                    Some(
                        i18n::t(
                            lang,
                            "Re-select language and enabled launchers",
                            "Scegli di nuovo lingua e launcher attivi",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        Some(icons::sliders_icon("#ffffff")),
                        i18n::t(lang, "OPEN SETUP", "AVVIA GUIDA"),
                        BtnVariant::Primary,
                        preset,
                        Some(Message::OpenOnboarding),
                    ),
                ),
                stage_row(
                    app,
                    1,
                    i18n::t(lang, "User Data Folder", "Cartella Dati Utente"),
                    Some(format!(
                        "{}{}",
                        crate::storage::data_dir().to_string_lossy(),
                        if crate::storage::is_portable_mode() {
                            i18n::t(lang, " (Portable)", " (Portatile)")
                        } else {
                            ""
                        }
                    )),
                    tactile_button(
                        Some(icons::folder_icon()),
                        i18n::t(lang, "OPEN FOLDER", "APRI CARTELLA"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenDataFolder),
                    ),
                ),
                stage_row(
                    app,
                    2,
                    i18n::t(lang, "GitHub Auto-Update", "Aggiornamento GitHub"),
                    Some(if let Some(pct) = app.update_download_pct {
                        match lang {
                            Lang::En => format!("Downloading update… {pct}%"),
                            Lang::It => format!("Download aggiornamento… {pct}%"),
                        }
                    } else if let Some(upd) = &app.available_update {
                        match lang {
                            Lang::En => format!("v{} ready to install (current v{})", upd.version, updater::APP_VERSION),
                            Lang::It => format!("v{} pronto da installare (attuale v{})", upd.version, updater::APP_VERSION),
                        }
                    } else {
                        match lang {
                            Lang::En => format!("Installed version v{} · Automatic GitHub Releases check", updater::APP_VERSION),
                            Lang::It => format!("Versione installata v{} · Controllo automatico su GitHub", updater::APP_VERSION),
                        }
                    }),
                    if let Some(pct) = app.update_download_pct {
                        tactile_button(
                            Some(icons::update_icon("#ffffff")),
                            &format!("{pct}%"),
                            BtnVariant::Primary,
                            preset,
                            None,
                        )
                    } else if let Some(upd) = &app.available_update {
                        tactile_button(
                            Some(icons::update_icon("#ffffff")),
                            &match lang {
                                Lang::En => format!("UPDATE {}", upd.tag),
                                Lang::It => format!("AGGIORNA {}", upd.tag),
                            },
                            BtnVariant::Primary,
                            preset,
                            Some(Message::OpenUpdateDialog),
                        )
                    } else {
                        action_tactile_button(
                            app,
                            crate::state::SettingsActionId::CheckUpdates,
                            Some(icons::update_icon("#ffffff")),
                            i18n::t(lang, "CHECK UPDATES", "CERCA AGGIORNAMENTI"),
                            i18n::t(lang, "CHECKING…", "CONTROLLO…"),
                            BtnVariant::Normal,
                            preset,
                            Some(Message::CheckForUpdates),
                        )
                    },
                ),
                stage_row(
                    app,
                    3,
                    i18n::t(lang, "Release History & Changelog", "Cronologia Aggiornamenti"),
                    Some(
                        i18n::t(
                            lang,
                            "Review what changed in each build using the structured timeline.",
                            "Consulta le novità introdotte in ogni aggiornamento in formato chiaro.",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        Some(icons::info_icon("#ffffff")),
                        i18n::t(lang, "PATCH NOTES", "NOTE DI RILASCIO"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::OpenPatchNotes),
                    ),
                ),
                stage_row(
                    app,
                    4,
                    i18n::t(lang, "Rescan Library", "Scansiona libreria"),
                    Some(
                        i18n::t(
                            lang,
                            "Refresh games across all enabled stores, local Steam cache, and emulators.",
                            "Aggiorna i giochi da tutti gli store attivi, dalla cache Steam e dagli emulatori.",
                        )
                        .to_string(),
                    ),
                    action_tactile_button(
                        app,
                        crate::state::SettingsActionId::RescanLibrary,
                        Some(icons::refresh_icon("#ffffff")),
                        i18n::t(lang, "RESCAN LIBRARY", "SCANSIONA ORA"),
                        i18n::t(lang, "Rescanning…", "Scansione…"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::RescanLibrary),
                    ),
                ),
                stage_row(
                    app,
                    5,
                    i18n::t(lang, "Uninstall Gameshelf", "Disinstalla Gameshelf"),
                    Some(
                        i18n::t(
                            lang,
                            "Cleanly removes Gameshelf.exe & shortcuts, with a choice to keep or delete GameshelfData.",
                            "Rimuove Gameshelf.exe e collegamenti, scegliendo se mantenere o eliminare GameshelfData.",
                        )
                        .to_string(),
                    ),
                    tactile_button(
                        Some(icons::power_icon("#ffb8c4")),
                        i18n::t(lang, "UNINSTALL", "DISINSTALLA"),
                        BtnVariant::Danger,
                        preset,
                        Some(Message::OpenUninstallModal),
                    ),
                ),
            ]
            .spacing(12)
            .into(),
        ),
        StudioItem::FeedbackManager => {
            let filter_bar = segmented_bar(
                FeedbackFilter::ALL
                    .into_iter()
                    .map(|f| {
                        (
                            f.label(lang).to_string(),
                            app.feedback_filter == f,
                            Message::SetFeedbackFilter(f),
                        )
                    })
                    .collect(),
                preset,
            );
            let tok_set = !app.config.ui.github_token.trim().is_empty();
            let filtered_issues: Vec<&updater::GithubIssue> = app
                .feedback_issues
                .iter()
                .filter(|iss| match app.feedback_filter {
                    FeedbackFilter::All => true,
                    FeedbackFilter::Open => iss.state.eq_ignore_ascii_case("open"),
                    FeedbackFilter::Closed => iss.state.eq_ignore_ascii_case("closed"),
                    FeedbackFilter::Bugs => iss
                        .labels
                        .iter()
                        .any(|l| l.to_ascii_lowercase().contains("bug")),
                    FeedbackFilter::Ideas => iss
                        .labels
                        .iter()
                        .any(|l| l.to_ascii_lowercase().contains("enhancement") || l.to_ascii_lowercase().contains("idea") || l.to_ascii_lowercase().contains("feature")),
                })
                .collect();

            let mut issue_col = column![].spacing(8);
            if app.feedback_loading {
                issue_col = issue_col.push(
                    container(
                        text(i18n::t(lang, "Loading GitHub issues…", "Caricamento segnalazioni GitHub…"))
                            .size(13.5)
                            .color(pal.accent_bright),
                    )
                    .padding([16, 12]),
                );
            } else if let Some(err) = &app.feedback_error {
                issue_col = issue_col.push(
                    container(
                        text(err)
                            .size(13)
                            .color(Color::from_rgb(0.98, 0.56, 0.62)),
                    )
                    .padding([12, 12]),
                );
            } else if filtered_issues.is_empty() {
                issue_col = issue_col.push(
                    container(
                        text(i18n::t(lang, "No issues match this filter yet.", "Nessuna segnalazione trovata con questo filtro."))
                            .size(13.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .padding([16, 12]),
                );
            } else {
                for (i, iss) in filtered_issues.iter().take(24).enumerate() {
                    let is_open = iss.state.eq_ignore_ascii_case("open");
                    let badge_col = if is_open {
                        Color::from_rgb(0.204, 0.827, 0.600)
                    } else {
                        Color::from_rgb(0.655, 0.545, 0.980)
                    };
                    let state_btn = if tok_set {
                        tactile_button(
                            None,
                            if is_open {
                                i18n::t(lang, "CLOSE", "CHIUDI")
                            } else {
                                i18n::t(lang, "REOPEN", "RIAPRI")
                            },
                            BtnVariant::Normal,
                            preset,
                            Some(Message::ToggleFeedbackIssueState(iss.number, is_open)),
                        )
                    } else {
                        Space::with_width(0).into()
                    };
                    let card_row = stage_row(
                        app,
                        4 + i,
                        format!("#{}  {}", iss.number, iss.title),
                        Some(format!(
                            "{} · @{} · {} {}",
                            if is_open { "OPEN" } else { "CLOSED" },
                            iss.author,
                            iss.comments,
                            i18n::t(lang, "comments", "commenti")
                        )),
                        row![
                            container(
                                text(if is_open { "OPEN" } else { "CLOSED" })
                                    .size(10.5)
                                    .font(theme::font_bold())
                                    .color(badge_col),
                            )
                            .padding([4, 9])
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    badge_col.r,
                                    badge_col.g,
                                    badge_col.b,
                                    0.15,
                                ))),
                                border: Border {
                                    radius: 999.0.into(),
                                    width: 1.0,
                                    color: Color::from_rgba(badge_col.r, badge_col.g, badge_col.b, 0.5),
                                },
                                ..Default::default()
                            }),
                            state_btn,
                            tactile_button(
                                None,
                                i18n::t(lang, "OPEN", "APRI"),
                                BtnVariant::Normal,
                                preset,
                                Some(Message::OpenFeedbackUrl(iss.html_url.clone())),
                            ),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into(),
                    );
                    issue_col = issue_col.push(card_row);
                }
            }

            let list_scroll = hidden_vscroll(issue_col).height(Length::Fixed(310.0));

            stage_box(
                app,
                column![
                    stage_row_stacked(
                        app,
                        0,
                        i18n::t(lang, "Filter Issues", "Filtra Segnalazioni"),
                        None,
                        filter_bar,
                    ),
                    stage_row_stacked(
                        app,
                        1,
                        i18n::t(lang, "Sync & Auth", "Sincronizzazione e Token"),
                        Some(if tok_set {
                            i18n::t(lang, "GitHub Token active — close/reopen enabled", "Token GitHub attivo — puoi chiudere/riaprire i ticket").to_string()
                        } else {
                            i18n::t(lang, "Public read-only · Add optional token to close issues", "Lettura pubblica · Token opzionale per chiudere i ticket").to_string()
                        }),
                        row![
                            tactile_button(
                                None,
                                if app.feedback_loading {
                                    i18n::t(lang, "REFRESHING…", "AGGIORNAMENTO…")
                                } else {
                                    i18n::t(lang, "REFRESH", "AGGIORNA")
                                },
                                BtnVariant::Primary,
                                preset,
                                Some(Message::RefreshFeedbackIssues),
                            ),
                            tactile_button(
                                None,
                                i18n::t(lang, "GITHUB TOKEN", "TOKEN GITHUB"),
                                BtnVariant::Normal,
                                preset,
                                Some(Message::OpenKeyboard(KeyboardTarget::GithubToken)),
                            ),
                            tactile_button(
                                None,
                                i18n::t(lang, "NEW FEEDBACK", "NUOVO FEEDBACK"),
                                BtnVariant::Normal,
                                preset,
                                Some(Message::OpenFeedbackDialog),
                            ),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .into(),
                    ),
                    list_scroll,
                ]
                .spacing(12)
                .into(),
            )
        }
        StudioItem::LibraryBackupPlanned => stage_box(
            app,
            planned_feature_card(
                i18n::t(lang, "Backup & Export Library", "Backup ed Esportazione Libreria"),
                i18n::t(
                    lang,
                    "Export or restore your categories, custom covers, wallpapers, and settings in one portable archive.",
                    "Esporta o ripristina categorie, copertine, sfondi e impostazioni in un unico file portatile.",
                ),
                lang,
            ),
        ),
        StudioItem::PerformanceImpact => stage_box(
            app,
            stage_row(
                app,
                0,
                i18n::t(lang, "Show Performance Impact Badges", "Mostra Etichette Impatto Prestazioni"),
                Some(
                    i18n::t(
                        lang,
                        "Displays LOW / MED / HIGH GPU & RAM cost tags on every Settings option.",
                        "Mostra il consumo stimato di GPU e RAM accanto a ogni opzione delle Impostazioni.",
                    )
                    .to_string(),
                ),
                toggle_switch(
                    app.config.launch.show_perf_impact,
                    Message::ToggleShowPerfImpact,
                ),
            ),
        ),
    };

    // Custom setting-specific M1 live preview ONLY where visual/spatial feedback clarifies the option
    let lower_preview: Option<Element<'_, Message>> = match item {
        StudioItem::CoverSize => Some(m1_cover_size_preview(app)),
        StudioItem::CornerRadius => Some(m1_corner_loupe_preview(app)),
        StudioItem::CardSpacing => Some(m1_spacing_caliper_preview(app)),
        StudioItem::SelectedPopOut => Some(m1_popout_stage_preview(app)),
        StudioItem::CoverShapeAndTitles => Some(m1_shape_titles_preview(app)),
        StudioItem::AccentColor => Some(m1_accent_cluster_preview(app)),
        StudioItem::BackgroundStyle => Some(m1_backdrop_viewport_preview(app)),
        StudioItem::DisplayAndAnimations => Some(m1_motion_monitor_preview(app)),
        StudioItem::Library3dEnvironment => Some(library_3d_preview_diorama(app)),
        StudioItem::ClockTimeFormat
        | StudioItem::ClockDateAndStyle
        | StudioItem::ClockSizeAndPosition => Some(m1_clock_hero_preview(app)),
        StudioItem::AchPopupStyle | StudioItem::AchPopupElements => {
            let lcfg = &app.config.launch;
            let tier = rarity_tier(Some(1.8));
            let (rr, rg, rb) = rarity_rgb(tier);
            let rar_col = Color::from_rgb(rr as f32 / 255.0, rg as f32 / 255.0, rb as f32 / 255.0);
            let icon_box = container(
                svg(icons::trophy_icon(match tier {
                    RarityTier::UltraRare => "#fbbf24",
                    _ => "#a78bfa",
                }))
                .width(22)
                .height(22),
            )
            .width(46)
            .height(46)
            .center_x(46)
            .center_y(46)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.11, 0.08, 0.17))),
                border: Border {
                    radius: 10.0.into(),
                    width: 2.0,
                    color: rar_col,
                },
                ..Default::default()
            });
            let rarity_pill = container(
                text(format!("{} · 1.8%", rarity_label(tier, lang)))
                    .size(10)
                    .font(theme::font_bold())
                    .color(rar_col),
            )
            .padding([3, 8])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    rar_col.r, rar_col.g, rar_col.b, 0.16,
                ))),
                border: Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(rar_col.r, rar_col.g, rar_col.b, 0.65),
                },
                ..Default::default()
            });
            let progress_bar = container(
                container(Space::with_width(142).height(3.5)).style(move |_| container::Style {
                    background: Some(Background::Color(pal.accent_bright)),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .height(3.5)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.145, 0.118, 0.22))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

            let mut head_row = row![
                text(i18n::t(lang, "UNLOCKED · STEAM", "SBLOCCATO · STEAM"))
                    .size(10.5)
                    .font(theme::font_bold())
                    .color(rar_col)
                    .width(Length::Fill),
            ]
            .align_y(Alignment::Center);
            if lcfg.ach_popup_show_rarity {
                head_row = head_row.push(rarity_pill);
            }
            let mut text_col = column![
                head_row,
                text("Master of the Realm")
                    .size(14.5)
                    .font(theme::font_semibold())
                    .color(Color::from_rgb(0.957, 0.945, 0.984)),
            ]
            .spacing(3)
            .width(Length::Fill);
            if lcfg.ach_popup_show_desc {
                text_col = text_col.push(
                    text(i18n::t(
                        lang,
                        "Defeat the ancient guardian without taking damage",
                        "Sconfiggi il guardiano antico senza subire danni",
                    ))
                    .size(11.5)
                    .color(Color::from_rgb(0.608, 0.573, 0.702)),
                );
            }
            let mut card_col = column![
                row![icon_box, text_col]
                    .spacing(12)
                    .align_y(Alignment::Center),
            ]
            .spacing(9);
            if lcfg.ach_popup_show_bar {
                card_col = card_col.push(progress_bar);
            }
            let glow_alpha = match lcfg.ach_popup_glow {
                PopupGlowLevel::Off => 0.0,
                PopupGlowLevel::Standard => 0.32,
                PopupGlowLevel::Bright => 0.58,
            };
            let glow_blur = match lcfg.ach_popup_glow {
                PopupGlowLevel::Off => 0.0,
                PopupGlowLevel::Standard => 18.0,
                PopupGlowLevel::Bright => 28.0,
            };
            let preview_card = container(card_col)
            .width(Length::Fixed(388.0))
            .padding([13, 14])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.078, 0.059, 0.118))),
                border: Border {
                    radius: 14.0.into(),
                    width: 1.0,
                    color: Color::from_rgb(0.18, 0.15, 0.267),
                },
                shadow: Shadow {
                    color: Color::from_rgba(rar_col.r, rar_col.g, rar_col.b, glow_alpha),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: glow_blur,
                },
                ..Default::default()
            });
            Some(m1_preview_shell(
                i18n::t(lang, "A1-2 + M3 POP-UP PREVIEW", "ANTEPRIMA NOTIFICA A1-2 + M3"),
                preview_card.into(),
            ))
        }
        StudioItem::WallpaperQuality => {
            let (fw, fh) = match wp.aspect_ratio {
                WallpaperAspect::Ratio21x9 => (290.0, 124.0),
                WallpaperAspect::Ratio16x10 => (240.0, 150.0),
                WallpaperAspect::Any => (210.0, 145.0),
                WallpaperAspect::Ratio16x9 | WallpaperAspect::AnyLandscape => (256.0, 144.0),
            };
            let aspect_bg: Element<'_, Message> = canvas(DefaultThemeBackdrop {
                preset: ap.theme_preset,
                time: app.wave_time,
                parallax: 0.0,
            })
            .width(fw)
            .height(fh)
            .into();
            let frame = container(
                stack![
                    aspect_bg,
                    container(
                        column![
                            text(wp.min_resolution.short_label(lang))
                                .size(24)
                                .font(theme::font_bold())
                                .color(Color::WHITE),
                            text(wp.aspect_ratio.label(lang))
                                .size(13.5)
                                .font(theme::font_semibold())
                                .color(pal.accent_bright),
                        ]
                        .spacing(3)
                        .align_x(Alignment::Center),
                    )
                    .width(fw)
                    .height(fh)
                    .center_x(fw)
                    .center_y(fh),
                ]
                .width(fw)
                .height(fh),
            )
            .width(fw)
            .height(fh)
            .clip(true)
            .style(move |_| container::Style {
                border: Border {
                    radius: 12.0.into(),
                    width: 2.0,
                    color: pal.accent_bright,
                },
                ..Default::default()
            });
            Some(m1_preview_shell(
                i18n::t(lang, "WALLPAPER TARGET FRAME", "FORMATO SFONDO RICHIESTO"),
                row![
                    frame,
                    column![
                        text(format!(
                            "{} · {}",
                            wp.min_resolution.short_label(lang),
                            wp.aspect_ratio.label(lang)
                        ))
                        .size(18)
                        .font(theme::font_bold())
                        .color(Color::WHITE),
                        text(i18n::t(
                            lang,
                            "Shows the exact screen shape and pixel floor searched whenever you look for new artwork.",
                            "Mostra le proporzioni esatte e la risoluzione minima usate quando cerchi nuovi sfondi.",
                        ))
                        .size(13.5)
                        .line_height(1.45)
                        .color(theme::TEXT_MUTED),
                    ]
                    .spacing(6),
                ]
                .spacing(22)
                .align_y(Alignment::Center)
                .into(),
            ))
        }
        _ => None,
    };

    let header_badge_row: Element<'_, Message> = if let Some(imp) = perf_impact_badge(item, app.config.launch.show_perf_impact, lang) {
        row![stage_badge, imp].spacing(10).align_y(Alignment::Center).into()
    } else {
        stage_badge.into()
    };

    let mut stage_col = column![
        header_badge_row,
        text(item_title(item, lang))
            .size(30)
            .font(theme::font_bold())
            .color(Color::WHITE),
        desc_el,
    ]
    .spacing(14)
    .width(Length::Fill);

    if let Some(caut) = caution_el {
        stage_col = stage_col.push(caut);
    }

    stage_col = stage_col.push(controls_box);
    if let Some(prev) = lower_preview {
        stage_col = stage_col.push(prev);
    }
    stage_col.into()
}

fn render_inline_store_auth_dock<'a>(
    app: &'a GameshelfApp,
    provider: StoreAuthProvider,
) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let pal = theme::palette(preset);
    let mint = Color::from_rgb(0.663, 0.863, 0.800);
    let amber = Color::from_rgb(0.992, 0.831, 0.302);

    let store_name = match provider {
        StoreAuthProvider::Steam => "STEAM",
        StoreAuthProvider::Epic => "EPIC GAMES",
        StoreAuthProvider::Gog => "GOG GALAXY",
    };

    let (strip_col, eyebrow, title, sub, actions_row): (Color, String, String, String, Element<'a, Message>) = match &app.store_auth_phase {
        StoreAuthPhase::SigningIn => (
            pal.accent_bright,
            format!("{store_name} · {}", i18n::t(lang, "SIGN IN", "ACCESSO")),
            i18n::t(
                lang,
                "Waiting for sign-in in the floating window…",
                "In attesa di accesso nella finestra dedicata…",
            )
            .to_string(),
            i18n::t(
                lang,
                "Settings stays open behind. Complete sign-in and Gameshelf links automatically.",
                "Le Impostazioni restano aperte dietro. Completa l'accesso e collegheremo tutto in automatico.",
            )
            .to_string(),
            {
                let mut btns = row![tactile_button(
                    None,
                    i18n::t(lang, "REOPEN", "RIAPRI"),
                    BtnVariant::Primary,
                    preset,
                    Some(Message::StartStoreWebAuth(provider)),
                )];
                if provider != StoreAuthProvider::Steam {
                    btns = btns.push(tactile_button(
                        None,
                        i18n::t(lang, "MANUAL CODE", "CODICE MANUALE"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::ToggleStoreAuthManualFallback),
                    ));
                }
                btns.push(tactile_button(
                    None,
                    i18n::t(lang, "CANCEL", "ANNULLA"),
                    BtnVariant::Normal,
                    preset,
                    Some(Message::CloseStoreAuth),
                ))
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }
        ),
        StoreAuthPhase::Syncing => (
            pal.accent_bright,
            format!("{store_name} · {}", i18n::t(lang, "SYNCING", "SINCRONIZZAZIONE")),
            i18n::t(
                lang,
                "Account verified — fetching owned games…",
                "Account verificato — scarico i giochi posseduti…",
            )
            .to_string(),
            i18n::t(
                lang,
                "Pulling titles & artwork natively in Rust.",
                "Importazione diretta di titoli e copertine.",
            )
            .to_string(),
            tactile_button(
                None,
                i18n::t(lang, "HIDE", "NASCONDI"),
                BtnVariant::Normal,
                preset,
                Some(Message::CloseStoreAuth),
            ),
        ),
        StoreAuthPhase::Done { count } => (
            mint,
            format!("{store_name} · {}", i18n::t(lang, "CONNECTED", "COLLEGATO")),
            match lang {
                Lang::En => format!("Account linked — {count} owned titles synced"),
                Lang::It => format!("Account collegato — {count} titoli sincronizzati"),
            },
            i18n::t(
                lang,
                "Owned installed and uninstalled games now appear across your library.",
                "I giochi posseduti (installati e non) sono ora visibili in libreria.",
            )
            .to_string(),
            tactile_button(
                None,
                i18n::t(lang, "DONE", "FATTO"),
                BtnVariant::Primary,
                preset,
                Some(Message::CloseStoreAuth),
            ),
        ),
        StoreAuthPhase::AccountMenu => {
            let count = match provider {
                StoreAuthProvider::Epic => app.epic_owned_count,
                StoreAuthProvider::Gog => app.gog_owned_count,
                StoreAuthProvider::Steam => app.steam_owned_count,
            };
            let sync_msg = match provider {
                StoreAuthProvider::Epic => Message::ConnectEpicLegendary,
                StoreAuthProvider::Gog => Message::SyncGogLibrary,
                StoreAuthProvider::Steam => Message::StartStoreWebAuth(StoreAuthProvider::Steam),
            };
            (
                mint,
                format!("{store_name} · {}", i18n::t(lang, "CONNECTED", "COLLEGATO")),
                match lang {
                    Lang::En => format!("Linked ({count} owned titles)"),
                    Lang::It => format!("Collegato ({count} titoli posseduti)"),
                },
                i18n::t(
                    lang,
                    "Refresh your owned library, switch account, or unlink.",
                    "Aggiorna la libreria posseduta, cambia account o scollega.",
                )
                .to_string(),
                row![
                    tactile_button(
                        None,
                        i18n::t(lang, "SYNC NOW", "SINCRONIZZA"),
                        BtnVariant::Primary,
                        preset,
                        Some(sync_msg),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "SIGN IN AGAIN", "CAMBIA ACCOUNT"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::StartStoreWebAuth(provider)),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "DISCONNECT", "SCOLLEGA"),
                        BtnVariant::Danger,
                        preset,
                        Some(Message::UnlinkStoreAccount(provider)),
                    ),
                    tactile_button(
                        None,
                        i18n::t(lang, "CLOSE", "CHIUDI"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::CloseStoreAuth),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            )
        }
        StoreAuthPhase::Error(err_msg) => (
            amber,
            format!("{store_name} · {}", i18n::t(lang, "ACTION NEEDED", "ATTENZIONE")),
            i18n::t(
                lang,
                "Sign-in interrupted before completing",
                "Accesso interrotto prima del completamento",
            )
            .to_string(),
            err_msg.clone(),
            {
                let mut btns = row![tactile_button(
                    None,
                    i18n::t(lang, "RETRY", "RIPROVA"),
                    BtnVariant::Primary,
                    preset,
                    Some(Message::StartStoreWebAuth(provider)),
                )];
                if provider != StoreAuthProvider::Steam {
                    btns = btns.push(tactile_button(
                        None,
                        i18n::t(lang, "MANUAL CODE", "CODICE MANUALE"),
                        BtnVariant::Normal,
                        preset,
                        Some(Message::ToggleStoreAuthManualFallback),
                    ));
                }
                btns.push(tactile_button(
                    None,
                    i18n::t(lang, "CLOSE", "CHIUDI"),
                    BtnVariant::Normal,
                    preset,
                    Some(Message::CloseStoreAuth),
                ))
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }
        ),
    };

    let mut inner = column![row![
        column![
            text(eyebrow).size(10.5).font(theme::font_bold()).color(strip_col),
            text(title).size(15.5).font(theme::font_bold()).color(Color::WHITE),
            text(sub).size(12.5).color(theme::TEXT_MUTED),
        ]
        .spacing(3)
        .width(Length::Fill),
        actions_row,
    ]
    .spacing(14)
    .align_y(Alignment::Center)]
    .spacing(10);

    if app.store_auth_show_manual {
        let placeholder = match provider {
            StoreAuthProvider::Steam => i18n::t(
                lang,
                "Paste Steam Web API key (32 chars) or games JSON…",
                "Incolla chiave Steam Web API (32 caratteri)…",
            ),
            StoreAuthProvider::Epic => i18n::t(
                lang,
                "Paste authorizationCode or Epic redirect JSON…",
                "Incolla authorizationCode o JSON Epic…",
            ),
            StoreAuthProvider::Gog => i18n::t(
                lang,
                "Paste GOG redirect URL or ?code=…",
                "Incolla URL di ritorno GOG o codice…",
            ),
        };
        inner = inner.push(
            row![
                text_input(placeholder, &app.store_auth_code).secure(true)
                    .on_input(Message::StoreAuthCodeChanged)
                    .on_submit(Message::SubmitStoreAuth)
                    .padding([9, 12])
                    .size(13)
                    .style(move |_, st| theme::purple_text_input_style(
                        preset,
                        matches!(st, text_input::Status::Focused { .. })
                    ))
                    .width(Length::Fill),
                tactile_button(
                    None,
                    i18n::t(lang, "SUBMIT", "INVIA"),
                    BtnVariant::Primary,
                    preset,
                    Some(Message::SubmitStoreAuth),
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }

    container(
        row![
            container(Space::with_width(4).height(64)).style(move |_| container::Style {
                background: Some(Background::Color(strip_col)),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
            container(inner).width(Length::Fill).padding([14, 16]),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.082, 0.062, 0.129))),
        border: Border {
            radius: 13.0.into(),
            width: 1.0,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
        },
        ..Default::default()
    })
    .into()
}

fn simple_launcher_badge(
    app: &GameshelfApp,
    enabled: bool,
    source: crate::model::GameSource,
    lang: Lang,
) -> String {
    if !enabled {
        return i18n::t(lang, "Off", "Disattivo").to_string();
    }
    let count = app
        .games
        .iter()
        .filter(|g| g.source == source && !app.config.ui.hidden.contains(&g.id))
        .count();
    if count > 0 {
        format!("{count} {}", i18n::t(lang, "games", "giochi"))
    } else {
        i18n::t(lang, "On", "Attivo").to_string()
    }
}

fn render_simple_launcher_stage<'a>(
    app: &'a GameshelfApp,
    source: crate::model::GameSource,
    title_en: &'static str,
    title_it: &'static str,
    sub_en: &'static str,
    sub_it: &'static str,
    enabled: bool,
) -> Element<'a, Message> {
    let lang = app.config.language;
    let preset = app.config.appearance.accent;
    let count = app
        .games
        .iter()
        .filter(|g| g.source == source && !app.config.ui.hidden.contains(&g.id))
        .count();
    let status_sub = if !enabled {
        i18n::t(lang, "Disabled", "Disattivo").to_string()
    } else if count > 0 {
        match lang {
            Lang::En => format!("{count} installed games detected · {sub_en}"),
            Lang::It => format!("{count} giochi installati rilevati · {sub_it}"),
        }
    } else {
        i18n::t(lang, sub_en, sub_it).to_string()
    };

    stage_box(
        app,
        column![
            stage_row(
                app,
                0,
                i18n::t(lang, title_en, title_it),
                Some(status_sub),
                toggle_switch(enabled, Message::ToggleStore(source, !enabled)),
            ),
            stage_row(
                app,
                1,
                i18n::t(lang, "Rescan Library", "Scansiona libreria"),
                Some(
                    i18n::t(
                        lang,
                        "Refresh installed games from this launcher right now.",
                        "Aggiorna subito i giochi installati da questo launcher.",
                    )
                    .to_string(),
                ),
                action_tactile_button(
                    app,
                    crate::state::SettingsActionId::RescanLibrary,
                    Some(icons::refresh_icon("#ffffff")),
                    i18n::t(lang, "RESCAN LIBRARY", "SCANSIONA ORA"),
                    i18n::t(lang, "Rescanning…", "Scansione…"),
                    BtnVariant::Normal,
                    preset,
                    Some(Message::RescanLibrary),
                ),
            ),
        ]
        .spacing(12)
        .into(),
    )
}
