use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    #[default]
    It,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccentPreset {
    #[default]
    Lavender,
    Violet,
    Rose,
    Mint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackdropMode {
    #[default]
    Game,
    Dark,
    Pure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreset {
    #[default]
    NightPurple,
    MidnightIndigo,
    ObsidianRose,
    DeepEmerald,
    GraphiteGlass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CoverOutlineStyle {
    LiquidGlassBezel,
    #[default]
    BoxshelfOffsetRim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceControl {
    CoverSize,
    Radius,
    Aspect,
    Spacing,
    FocusScale,
    TitleScale,
    Accent,
    BackdropMode,
    ThemePreset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CoverFraming {
    Cover,
    Contain,
    #[default]
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CoverCrop {
    pub zoom: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl Default for CoverCrop {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

impl CoverCrop {
    pub fn clamped(self) -> Self {
        Self {
            zoom: self.zoom.clamp(1.0, 2.5),
            offset_x: self.offset_x.clamp(-1.0, 1.0),
            offset_y: self.offset_y.clamp(-1.0, 1.0),
        }
    }

    pub fn is_default(self) -> bool {
        (self.zoom - 1.0).abs() < 0.01
            && self.offset_x.abs() < 0.01
            && self.offset_y.abs() < 0.01
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortMode {
    #[default]
    Recent,
    Title,
    Playtime,
    Release,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
    #[default]
    All,
    Favorites,
    Played,
    Unplayed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AchFilter {
    #[default]
    All,
    Unlocked,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AchSort {
    #[default]
    UnlockedRarest,
    Rarest,
    MostCommon,
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControllerBrand {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
    KeyboardMouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PromptStyleOverride {
    #[default]
    Auto,
    Xbox,
    PlayStation,
    Nintendo,
    KeyboardMouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum InGameMode {
    #[default]
    NowPlayingHub,
    DeepSleep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NowPlayingTab {
    #[default]
    Achievements,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HomeStyle {
    #[default]
    Carousel,
    ContinueHero,
    QuickPills,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WallpaperMinRes {
    Any,
    Hd720,
    #[default]
    Fhd1080,
    Qhd1440,
    Uhd4k,
}

impl WallpaperMinRes {
    pub fn min_dims(self) -> (u32, u32) {
        match self {
            WallpaperMinRes::Any => (0, 0),
            WallpaperMinRes::Hd720 => (1280, 720),
            WallpaperMinRes::Fhd1080 => (1920, 1080),
            WallpaperMinRes::Qhd1440 => (2560, 1440),
            WallpaperMinRes::Uhd4k => (3840, 2160),
        }
    }

    pub fn short_label(self, lang: Lang) -> &'static str {
        match self {
            WallpaperMinRes::Any => match lang {
                Lang::En => "Any res",
                Lang::It => "Qualsiasi ris.",
            },
            WallpaperMinRes::Hd720 => "720p+",
            WallpaperMinRes::Fhd1080 => "1080p+",
            WallpaperMinRes::Qhd1440 => "1440p+",
            WallpaperMinRes::Uhd4k => "4K",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WallpaperAspect {
    Any,
    AnyLandscape,
    #[default]
    Ratio16x9,
    Ratio16x10,
    Ratio21x9,
}

impl WallpaperAspect {
    pub fn matches(self, w: u32, h: u32) -> bool {
        if w == 0 || h == 0 {
            return false;
        }
        let r = w as f32 / h as f32;
        match self {
            WallpaperAspect::Any => true,
            WallpaperAspect::AnyLandscape => w >= h,
            WallpaperAspect::Ratio16x9 => (r - 16.0 / 9.0).abs() <= 0.08,
            WallpaperAspect::Ratio16x10 => (r - 16.0 / 10.0).abs() <= 0.08,
            WallpaperAspect::Ratio21x9 => (r - 21.0 / 9.0).abs() <= 0.12,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            WallpaperAspect::Any => match lang {
                Lang::En => "Any aspect",
                Lang::It => "Qualsiasi formato",
            },
            WallpaperAspect::AnyLandscape => match lang {
                Lang::En => "Any landscape",
                Lang::It => "Orizzontale",
            },
            WallpaperAspect::Ratio16x9 => "16:9",
            WallpaperAspect::Ratio16x10 => "16:10",
            WallpaperAspect::Ratio21x9 => "21:9",
        }
    }
}

fn default_true_bool() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WallpaperSearchConfig {
    pub min_resolution: WallpaperMinRes,
    pub aspect_ratio: WallpaperAspect,
    pub allow_lower_res_fallback: bool,
    pub include_steam_screenshots: bool,
    pub include_official_artwork: bool,
    #[serde(default = "default_true_bool")]
    pub include_non_steam_sources: bool,
    #[serde(default = "default_true_bool")]
    pub include_web_wallpaper_search: bool,
    #[serde(default)]
    #[serde(with = "crate::privacy")]
    pub steamgriddb_api_key: String,
    pub skip_seen_urls: bool,
}

impl Default for WallpaperSearchConfig {
    fn default() -> Self {
        Self {
            min_resolution: WallpaperMinRes::Fhd1080,
            aspect_ratio: WallpaperAspect::Ratio16x9,
            allow_lower_res_fallback: true,
            include_steam_screenshots: true,
            include_official_artwork: true,
            include_non_steam_sources: true,
            include_web_wallpaper_search: true,
            steamgriddb_api_key: String::new(),
            skip_seen_urls: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub language: Lang,
    pub steam: SteamConfig,
    pub stores: StoresConfig,
    pub custom_games: Vec<CustomGameConfig>,
    pub emulators: EmulatorSettings,
    pub appearance: AppearanceConfig,
    pub launch: LaunchConfig,
    pub audio: AudioConfig,
    pub display: DisplayConfig,
    #[serde(default)]
    pub wallpaper_search: WallpaperSearchConfig,
    pub ui: UiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Lang::It,
            steam: SteamConfig::default(),
            stores: StoresConfig::default(),
            custom_games: Vec::new(),
            emulators: EmulatorSettings::default(),
            appearance: AppearanceConfig::default(),
            launch: LaunchConfig::default(),
            audio: AudioConfig::default(),
            display: DisplayConfig::default(),
            wallpaper_search: WallpaperSearchConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SteamConfig {
    pub enabled: bool,
    pub path: String,
    pub hide_tools: bool,
    #[serde(with = "crate::privacy")]
    pub web_api_key: String,
}

impl Default for SteamConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            path: r"C:\Program Files (x86)\Steam".to_string(),
            hide_tools: true,
            web_api_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StoresConfig {
    pub epic: bool,
    pub gog: bool,
    pub ubisoft: bool,
    pub ea: bool,
    pub xbox: bool,
    #[serde(default = "default_true_bool")]
    pub minecraft: bool,
    #[serde(default = "default_true_bool")]
    pub rockstar: bool,
    #[serde(default = "default_true_bool")]
    pub battlenet: bool,
    #[serde(default = "default_true_bool")]
    pub riot: bool,
    #[serde(default = "default_true_bool")]
    pub hoyoplay: bool,
    #[serde(default = "default_true_bool")]
    pub itch: bool,
    #[serde(default)]
    #[serde(with = "crate::privacy")]
    pub xbox_openxbl_key: String,
}

impl Default for StoresConfig {
    fn default() -> Self {
        Self {
            epic: true,
            gog: true,
            ubisoft: true,
            ea: false,
            xbox: false,
            minecraft: true,
            rockstar: true,
            battlenet: true,
            riot: true,
            hoyoplay: true,
            itch: true,
            xbox_openxbl_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomGameConfig {
    pub id: String,
    pub title: String,
    pub exe: String,
    pub args: String,
    pub shelf: String,
    #[serde(default)]
    pub icon_path: Option<String>,
    pub source: GameSource,
    pub appid: Option<String>,
    pub uninstalled: bool,
}

impl Default for CustomGameConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            exe: String::new(),
            args: String::new(),
            shelf: "pc".to_string(),
            icon_path: None,
            source: GameSource::Custom,
            appid: None,
            uninstalled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogSearchResult {
    pub title: String,
    pub year: Option<String>,
    pub catalog: String,
    pub steam_appid: Option<String>,
    pub gog_id: Option<String>,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomEmulatorConfig {
    pub id: String,
    pub name: String,
    pub console_id: String,
    pub exe_path: String,
    pub rom_dirs: Vec<String>,
    pub args_template: String,
    pub rom_exts: Vec<String>,
}

impl Default for CustomEmulatorConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            console_id: "sw".to_string(),
            exe_path: String::new(),
            rom_dirs: Vec::new(),
            args_template: "\"{rom}\"".to_string(),
            rom_exts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EmulatorSettings {
    pub auto_detect: bool,
    pub extra_dirs: Vec<String>,
    #[serde(default)]
    pub custom_emulators: Vec<CustomEmulatorConfig>,
    #[serde(default)]
    pub retroachievements_user: String,
    #[serde(default)]
    #[serde(with = "crate::privacy")]
    pub retroachievements_api_key: String,
}

impl Default for EmulatorSettings {
    fn default() -> Self {
        Self {
            auto_detect: true,
            extra_dirs: Vec::new(),
            custom_emulators: Vec::new(),
            retroachievements_user: String::new(),
            retroachievements_api_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClockDateMode {
    #[default]
    Off,
    Short,
    Weekday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClockSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClockPosition {
    #[default]
    TopRight,
    TopLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClockStyle {
    Plain,
    #[default]
    Pill,
    GlassCard,
    MonoTech,
    EditorialSplit,
    AccentPulse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceConfig {
    pub cover_size: u16,
    pub radius: u16,
    pub aspect: u16,
    pub spacing: u16,
    pub focus_scale: u16,
    pub title_scale: u16,
    pub accent: AccentPreset,
    pub backdrop_mode: BackdropMode,
    pub reduced_motion: bool,
    pub wrap_around: bool,
    pub clock24: bool,
    pub show_clock: bool,
    #[serde(default)]
    pub clock_show_seconds: bool,
    #[serde(default)]
    pub clock_date_mode: ClockDateMode,
    #[serde(default)]
    pub clock_size: ClockSize,
    #[serde(default)]
    pub clock_position: ClockPosition,
    #[serde(default)]
    pub clock_style: ClockStyle,
    pub home_style: HomeStyle,
    #[serde(default)]
    pub theme_preset: ThemePreset,
    #[serde(default)]
    pub outline_style: CoverOutlineStyle,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            cover_size: 108,
            radius: 16,
            aspect: 67,
            spacing: 34,
            focus_scale: 120,
            title_scale: 100,
            accent: AccentPreset::Lavender,
            backdrop_mode: BackdropMode::Game,
            reduced_motion: false,
            wrap_around: false,
            clock24: true,
            show_clock: false,
            clock_show_seconds: false,
            clock_date_mode: ClockDateMode::Off,
            clock_size: ClockSize::Medium,
            clock_position: ClockPosition::TopRight,
            clock_style: ClockStyle::Pill,
            home_style: HomeStyle::Carousel,
            theme_preset: ThemePreset::NightPurple,
            outline_style: CoverOutlineStyle::LiquidGlassBezel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SteamLaunchMode {
    #[default]
    FastestQuiet,
    QuietOnly,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CoverPreloadDepth {
    Minimal,
    #[default]
    Balanced,
    Wide,
}

impl CoverPreloadDepth {
    pub fn neighbor_radius(self) -> usize {
        match self {
            Self::Minimal => 2,
            Self::Balanced => 6,
            Self::Wide => 10,
        }
    }
}

fn default_ach_poll_secs() -> u64 {
    3
}

fn default_ach_popup_duration_ms() -> u64 {
    4200
}

fn default_max_pinned() -> usize {
    3
}

fn default_intro_ms() -> u64 {
    1100
}

fn default_startup_shelf() -> String {
    "last".to_string()
}

fn default_stick_deadzone_pct() -> u8 {
    35
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SoundPack {
    #[default]
    Aero,
    Console,
    Minimal,
    Retro,
}

impl SoundPack {
    pub const ALL: [Self; 4] = [Self::Aero, Self::Console, Self::Minimal, Self::Retro];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Aero, _) => "Aero",
            (Self::Console, Lang::It) => "Console",
            (Self::Console, Lang::En) => "Console",
            (Self::Minimal, Lang::It) => "Minimale",
            (Self::Minimal, Lang::En) => "Minimal",
            (Self::Retro, _) => "Retro",
        }
    }

    pub fn desc(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Aero, Lang::It) => "Tono vetro morbido e brillante",
            (Self::Aero, Lang::En) => "Soft bright glass tones",
            (Self::Console, Lang::It) => "Click deciso da console moderna",
            (Self::Console, Lang::En) => "Crisp modern console clicks",
            (Self::Minimal, Lang::It) => "Impulsi brevi e discreti",
            (Self::Minimal, Lang::En) => "Subtle ultra-short pulses",
            (Self::Retro, Lang::It) => "Onde chiptune 8-bit",
            (Self::Retro, Lang::En) => "8-bit chiptune chimes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ScanSchedule {
    #[default]
    Manual,
    Every30m,
    Every1h,
    Every6h,
}

impl ScanSchedule {
    pub const ALL: [Self; 4] = [Self::Manual, Self::Every30m, Self::Every1h, Self::Every6h];

    pub fn interval_secs(self) -> Option<u64> {
        match self {
            Self::Manual => None,
            Self::Every30m => Some(1800),
            Self::Every1h => Some(3600),
            Self::Every6h => Some(21600),
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Manual, Lang::It) => "Solo manuale",
            (Self::Manual, Lang::En) => "Manual only",
            (Self::Every30m, Lang::It) => "Ogni 30 min",
            (Self::Every30m, Lang::En) => "Every 30m",
            (Self::Every1h, Lang::It) => "Ogni ora",
            (Self::Every1h, Lang::En) => "Every 1h",
            (Self::Every6h, Lang::It) => "Ogni 6 ore",
            (Self::Every6h, Lang::En) => "Every 6h",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PopupGlowLevel {
    Off,
    #[default]
    Standard,
    Bright,
}

impl PopupGlowLevel {
    pub const ALL: [Self; 3] = [Self::Off, Self::Standard, Self::Bright];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Off, Lang::It) => "Spento",
            (Self::Off, Lang::En) => "Off",
            (Self::Standard, Lang::It) => "Normale",
            (Self::Standard, Lang::En) => "Standard",
            (Self::Bright, Lang::It) => "Intenso",
            (Self::Bright, Lang::En) => "Bright",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AchSortMode {
    #[default]
    Default,
    UnlockedFirst,
    LockedFirst,
    RarestFirst,
}

impl AchSortMode {
    pub const ALL: [Self; 4] = [
        Self::Default,
        Self::UnlockedFirst,
        Self::LockedFirst,
        Self::RarestFirst,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Default, Lang::It) => "Predefinito",
            (Self::Default, Lang::En) => "Default",
            (Self::UnlockedFirst, Lang::It) => "Prima sbloccati",
            (Self::UnlockedFirst, Lang::En) => "Unlocked first",
            (Self::LockedFirst, Lang::It) => "Prima bloccati",
            (Self::LockedFirst, Lang::En) => "Locked first",
            (Self::RarestFirst, Lang::It) => "Prima i rari",
            (Self::RarestFirst, Lang::En) => "Rarest first",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AchFilterMode {
    #[default]
    All,
    Unlocked,
    Locked,
}

impl AchFilterMode {
    pub const ALL: [Self; 3] = [Self::All, Self::Unlocked, Self::Locked];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::All, Lang::It) => "Tutti",
            (Self::All, Lang::En) => "All",
            (Self::Unlocked, Lang::It) => "Sbloccati",
            (Self::Unlocked, Lang::En) => "Unlocked",
            (Self::Locked, Lang::It) => "Bloccati",
            (Self::Locked, Lang::En) => "Locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PopupCorner {
    #[default]
    BottomRight,
    TopRight,
    TopLeft,
    BottomLeft,
}

impl PopupCorner {
    pub const ALL: [Self; 4] = [
        Self::BottomRight,
        Self::TopRight,
        Self::TopLeft,
        Self::BottomLeft,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::BottomRight => Self::TopRight,
            Self::TopRight => Self::TopLeft,
            Self::TopLeft => Self::BottomLeft,
            Self::BottomLeft => Self::BottomRight,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::BottomRight, Lang::It) => "In basso a destra",
            (Self::BottomRight, Lang::En) => "Bottom Right",
            (Self::TopRight, Lang::It) => "In alto a destra",
            (Self::TopRight, Lang::En) => "Top Right",
            (Self::TopLeft, Lang::It) => "In alto a sinistra",
            (Self::TopLeft, Lang::En) => "Top Left",
            (Self::BottomLeft, Lang::It) => "In basso a sinistra",
            (Self::BottomLeft, Lang::En) => "Bottom Left",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ControllerRemapPreset {
    #[default]
    Standard,
    SwapXY,
    SwapLbRb,
}

impl ControllerRemapPreset {
    pub const ALL: [Self; 3] = [Self::Standard, Self::SwapXY, Self::SwapLbRb];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Standard, Lang::It) => "Standard",
            (Self::Standard, Lang::En) => "Standard",
            (Self::SwapXY, Lang::It) => "Scambia X / Y",
            (Self::SwapXY, Lang::En) => "Swap X / Y",
            (Self::SwapLbRb, Lang::It) => "Scambia LB / RB",
            (Self::SwapLbRb, Lang::En) => "Swap LB / RB",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedbackFilter {
    #[default]
    All,
    Open,
    Closed,
    Bugs,
    Ideas,
}

impl FeedbackFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Open,
        Self::Closed,
        Self::Bugs,
        Self::Ideas,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::All, Lang::It) => "TUTTE",
            (Self::All, Lang::En) => "ALL",
            (Self::Open, Lang::It) => "APERTE",
            (Self::Open, Lang::En) => "OPEN",
            (Self::Closed, Lang::It) => "CHIUSE",
            (Self::Closed, Lang::En) => "CLOSED",
            (Self::Bugs, Lang::It) => "BUG",
            (Self::Bugs, Lang::En) => "BUGS",
            (Self::Ideas, Lang::It) => "IDEE",
            (Self::Ideas, Lang::En) => "IDEAS",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchConfig {
    pub steam_silent_launch: bool,
    #[serde(default)]
    pub steam_launch_mode: SteamLaunchMode,
    pub steam_prewarm: bool,
    pub true_sleep_mode: bool,
    #[serde(default)]
    pub in_game_mode: InGameMode,
    #[serde(default)]
    pub prompt_override: PromptStyleOverride,
    #[serde(default)]
    pub nintendo_swap_ab: bool,
    pub quit_combo_l3_r3: bool,
    #[serde(default = "default_intro_ms")]
    pub intro_ms: u64,
    #[serde(default = "default_true_bool")]
    pub ambient_backdrop_waves: bool,
    #[serde(default)]
    pub cover_preload_depth: CoverPreloadDepth,
    #[serde(default = "default_ach_poll_secs")]
    pub ach_poll_secs: u64,
    #[serde(default = "default_true_bool")]
    pub ach_popups_enabled: bool,
    #[serde(default)]
    pub ach_popup_corner: PopupCorner,
    #[serde(default)]
    pub ach_suppress_other_popups: bool,
    #[serde(default = "default_ach_popup_duration_ms")]
    pub ach_popup_duration_ms: u64,
    #[serde(default)]
    pub ach_popup_glow: PopupGlowLevel,
    #[serde(default = "default_true_bool")]
    pub ach_popup_sound: bool,
    #[serde(default = "default_true_bool")]
    pub ach_popup_show_rarity: bool,
    #[serde(default)]
    pub ach_popup_show_desc: bool,
    #[serde(default = "default_true_bool")]
    pub ach_popup_show_bar: bool,
    #[serde(default = "default_max_pinned")]
    pub max_pinned_achievements: usize,
    #[serde(default)]
    pub show_perf_impact: bool,
    #[serde(default = "default_stick_deadzone_pct")]
    pub stick_deadzone_pct: u8,
    #[serde(default = "default_true_bool")]
    pub rumble_enabled: bool,
    #[serde(default)]
    pub controller_remap: ControllerRemapPreset,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            steam_silent_launch: true,
            steam_launch_mode: SteamLaunchMode::FastestQuiet,
            steam_prewarm: false,
            true_sleep_mode: true,
            in_game_mode: InGameMode::NowPlayingHub,
            prompt_override: PromptStyleOverride::Auto,
            nintendo_swap_ab: false,
            quit_combo_l3_r3: true,
            intro_ms: 1100,
            ambient_backdrop_waves: true,
            cover_preload_depth: CoverPreloadDepth::Balanced,
            ach_poll_secs: 3,
            ach_popups_enabled: true,
            ach_popup_corner: PopupCorner::BottomRight,
            ach_suppress_other_popups: false,
            ach_popup_duration_ms: 4200,
            ach_popup_glow: PopupGlowLevel::Standard,
            ach_popup_sound: true,
            ach_popup_show_rarity: true,
            ach_popup_show_desc: false,
            ach_popup_show_bar: true,
            max_pinned_achievements: 3,
            show_perf_impact: false,
            stick_deadzone_pct: 35,
            rumble_enabled: true,
            controller_remap: ControllerRemapPreset::Standard,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioConfig {
    pub sound_enabled: bool,
    pub volume: f32,
    pub rumble: bool,
    #[serde(default)]
    pub sound_pack: SoundPack,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            volume: 0.7,
            rumble: true,
            sound_pack: SoundPack::Aero,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplayConfig {
    pub start_fullscreen: bool,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            start_fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameCategory {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub game_ids: Vec<String>,
    #[serde(default)]
    pub steam_collection_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UiConfig {
    pub favorites: Vec<String>,
    pub hidden: Vec<String>,
    pub renamed: HashMap<String, String>,
    pub cover_frames: HashMap<String, CoverFraming>,
    #[serde(default)]
    pub cover_crops: HashMap<String, CoverCrop>,
    pub custom_covers: HashMap<String, String>,
    #[serde(default)]
    pub custom_exes: HashMap<String, String>,
    pub sorts: HashMap<String, SortMode>,
    pub filters: HashMap<String, FilterMode>,
    pub last_shelf: String,
    pub categories: Vec<GameCategory>,
    pub steam_categories_imported: bool,
    pub hidden_shelves: Vec<String>,
    pub shelf_order: Vec<String>,
    #[serde(default)]
    pub hide_uncategorized_when_empty: bool,
    #[serde(default)]
    pub muted_wp_limit_games: Vec<String>,
    #[serde(default)]
    pub muted_wp_help_games: Vec<String>,
    #[serde(default)]
    pub pinned_achievements: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    #[serde(with = "crate::privacy")]
    pub github_token: String,
    #[serde(default)]
    pub default_ach_sort: AchSortMode,
    #[serde(default)]
    pub default_ach_filter: AchFilterMode,
    #[serde(default = "default_startup_shelf")]
    pub startup_shelf: String,
    #[serde(default)]
    pub auto_scan_schedule: ScanSchedule,
    #[serde(default)]
    pub last_seen_version: String,
    #[serde(default)]
    pub pending_launcher_installs: Vec<PendingLauncherInstall>,
    #[serde(default)]
    pub epic_handoffs: Vec<PendingLauncherInstall>,
    #[serde(default)]
    pub removed_known_games: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownOwnedGame {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub rom_bytes: Option<u64>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub past_dlc: Vec<(String,String)>,
    pub id: String,
    #[serde(default)]
    pub appid: Option<String>,
    pub title: String,
    pub source: GameSource,
    #[serde(default)]
    pub install_dir: Option<String>,
    #[serde(default)]
    pub exe_path: Option<String>,
    #[serde(default)]
    pub launch_args: Option<String>,
    #[serde(default)]
    pub console_id: Option<String>,
    #[serde(default)]
    pub emulator_id: Option<String>,
    #[serde(default)]
    pub cover_path: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub hero_path: Option<String>,
    #[serde(default)]
    pub hero_url: Option<String>,
    #[serde(default)]
    pub first_seen_at: u64,
    #[serde(default)]
    pub last_installed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PendingLauncherInstall {
    pub game_id: String,
    pub game_title: String,
    pub source: GameSource,
    #[serde(default)]
    pub appid: Option<String>,
    pub requested_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GameSource {
    #[default]
    Steam,
    Epic,
    Gog,
    Ubisoft,
    Ea,
    Xbox,
    Minecraft,
    Rockstar,
    BattleNet,
    Riot,
    HoyoPlay,
    Itch,
    Custom,
    Emulator,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameInfo {
    /// Provider-linked catalog entries. Presence does not imply entitlement.
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub catalog_dlc: Vec<(String,String)>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub installed_dlc: Vec<String>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub owned_dlc: Vec<String>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub past_dlc: Vec<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub dlc_checked: Option<i64>,
    pub overview: Option<String>,
    pub release: Option<String>,
    pub year: Option<String>,
    pub dev: Option<String>,
    pub pub_name: Option<String>,
    pub genres: Option<String>,
    pub shots: Vec<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub appid: Option<String>,
    pub title: String,
    pub source: GameSource,
    pub shelf_id: String,
    pub installed: bool,
    pub exe_path: Option<String>,
    pub launch_args: Option<String>,
    pub install_dir: Option<String>,
    pub size_bytes: u64,
    pub steam_minutes: u64,
    pub last_played: u64,
    pub cover_path: Option<String>,
    pub cover_url: Option<String>,
    pub hero_path: Option<String>,
    pub hero_url: Option<String>,
    pub info: GameInfo,
}

#[derive(Debug, Clone)]
pub struct Shelf {
    pub id: String,
    pub name_en: String,
    pub name_it: String,
    pub is_new_games: bool,
    pub games: Vec<Game>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoryEntry {
    pub count: u64,
    pub ms: u64,
    pub last: u64,
    pub first: u64,
    pub long: u64,
}

#[derive(Debug, Clone)]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub unlocked: bool,
    pub unlock_time: u64,
    pub icon_url: Option<String>,
    pub rarity_pct: Option<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct AchievementSummary {
    pub total: usize,
    pub unlocked: usize,
    pub items: Vec<Achievement>,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WallpaperItem {
    pub key: String,
    pub path: PathBuf,
    pub selected: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct DetectedEmulator {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    pub rom_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TopBarFocus {
    #[default]
    Library,
    Tools,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShelfFocus {
    #[default]
    Cover,
    Achievements,
    Details,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailsTab {
    #[default]
    Info,
    Achievements,
    Manage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    #[default]
    Appearance,
    SortFilter,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSection {
    #[default]
    Covers,
    Display,
    Clock,
    ShelvesSort,
    Library,
    Emulators,
    Downloads,
    Wallpapers,
    Audio,
    Language,
    Controller,
    Achievements,
    Performance,
    SetupData,
    Advanced,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 15] = [
        Self::Covers,
        Self::Display,
        Self::Clock,
        Self::ShelvesSort,
        Self::Library,
        Self::Emulators,
        Self::Downloads,
        Self::Wallpapers,
        Self::Audio,
        Self::Language,
        Self::Controller,
        Self::Achievements,
        Self::Performance,
        Self::Advanced,
        Self::SetupData,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceResetScope {
    CoverSize,
    CornerRadius,
    CardSpacing,
    SelectedPopOut,
    CoverShapeAndTitles,
    AccentColor,
    BackgroundStyle,
    DisplayAndAnimations,
    ClockTimeFormat,
    ClockDateAndStyle,
    ClockSizeAndPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ManageSubView {
    #[default]
    Root,
    Wallpapers,
    ConfirmDeleteWallpapers,
    CoverFrame,
    Categories,
    PickExe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UninstallStep {
    #[default]
    Choose,
    ConfirmDeleteAll,
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreAuthProvider {
    #[default]
    Epic,
    Gog,
    Steam,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StoreAuthPhase {
    #[default]
    SigningIn,
    Syncing,
    Done {
        count: usize,
    },
    AccountMenu,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyboardTarget {
    Search,
    RenameGame(String),
    SteamApiKey,
    SteamGridDbApiKey,
    CustomGameTitle,
    CustomGameExe,
    CustomGameArgs,
    NewCategory,
    RenameCategory(String),
    GithubToken,
    RetroAchUser,
    RetroAchApiKey,
    XboxOpenXblKey,
    AddOwnedGameQuery,
    StoreAuthCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePalette {
    pub primary: [u8; 3],
    pub highlight: [u8; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CachedGameMeta {
    pub info: GameInfo,
    pub palette: Option<GamePalette>,
    pub fetched_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PcScanKind {
    StandaloneGame,
    Emulator {
        console_id: String,
        console_name: String,
    },
}

#[derive(Debug, Clone)]
pub struct PcScanCandidate {
    pub id: String,
    pub title: String,
    pub exe_path: String,
    pub args: String,
    pub kind: PcScanKind,
    pub source_label: String,
    pub rom_dirs: Vec<String>,
    pub rom_count: usize,
    pub selected: bool,
}

pub use crate::provider_core::DownloadSnapshot;

#[derive(Debug, Clone)]
pub struct CompletedDownload {
    pub transferred: Option<u64>,
    pub peak_bps: Option<u64>,
    pub game_id: String,
    pub title: String,
    pub source: GameSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallDriveOption {
    pub root: String,
    pub label: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Details(DetailsTab),
    Studio(StudioTab),
    Search,
    PcScan,
    Keyboard(KeyboardTarget),
    Launching,
    NowPlaying,
    PowerMenu,
    PatchNotes,
    AddOwnedGame,
    StoreAuth(StoreAuthProvider),
    ImportStores,
    Uninstall,
    Downloads,
    InstallConfirm(String),
}
