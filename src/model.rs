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
}

impl Default for StoresConfig {
    fn default() -> Self {
        Self {
            epic: true,
            gog: true,
            ubisoft: true,
            ea: false,
            xbox: false,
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
        }
    }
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
}

impl Default for EmulatorSettings {
    fn default() -> Self {
        Self {
            auto_detect: true,
            extra_dirs: Vec::new(),
            custom_emulators: Vec::new(),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchConfig {
    pub steam_silent_launch: bool,
    #[serde(default)]
    pub steam_launch_mode: SteamLaunchMode,
    pub steam_prewarm: bool,
    pub true_sleep_mode: bool,
    pub quit_combo_l3_r3: bool,
    pub intro_ms: u64,
    #[serde(default = "default_true_bool")]
    pub ambient_backdrop_waves: bool,
    #[serde(default)]
    pub cover_preload_depth: CoverPreloadDepth,
    #[serde(default = "default_ach_poll_secs")]
    pub ach_poll_secs: u64,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            steam_silent_launch: true,
            steam_launch_mode: SteamLaunchMode::FastestQuiet,
            steam_prewarm: false,
            true_sleep_mode: true,
            quit_combo_l3_r3: true,
            intro_ms: 180,
            ambient_backdrop_waves: true,
            cover_preload_depth: CoverPreloadDepth::Balanced,
            ach_poll_secs: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioConfig {
    pub sound_enabled: bool,
    pub volume: f32,
    pub rumble: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            volume: 0.7,
            rumble: true,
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
    pub onboarding_completed: bool,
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
    Custom,
    Emulator,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameInfo {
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
    Performance,
    SetupData,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 13] = [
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
        Self::Performance,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Details(DetailsTab),
    Studio(StudioTab),
    Search,
    PcScan,
    Keyboard(KeyboardTarget),
    Launching,
}
