#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod support;
#[cfg(feature="developer")]
mod developer;
mod download_trace;
mod downloads;
mod epic_flow;
mod provider_core;
mod providers;
mod platform;
mod gamepad;
mod idle;
mod i18n;
mod icons;
mod launcher;
mod media;
mod achievement_icons;
mod model;
mod privacy;
mod net;
mod overlay;
mod patch_notes;
mod scanners;
mod sound;
mod state;
mod storage;
mod theme;
mod ui;
mod updater;

use crate::gamepad::{GamepadMsg, NavButton};
use crate::launcher::LaunchUpdate;
use crate::model::*;
use crate::sound::UiSound;
use crate::state::{
    AppDialog, DialogAction, DialogKind, FeedbackKind, GameshelfApp, Message, PendingWallpaperAdd,
    SettingsActionId, StudioPane,
};
use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyEvent, Key};
use iced::{window, Subscription, Task, Theme};
use std::borrow::Cow;
use std::path::Path;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

pub const DESIGN_WIDTH: f32 = 2560.0;
pub const DESIGN_HEIGHT: f32 = 1440.0;
pub const GITHUB_REPO_URL: &str = "https://github.com/Fuocopi/Gameshelf";

fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn build_feedback_issue_url(
    kind: FeedbackKind,
    version: &str,
    screen: &str,
    win_w: u32,
    win_h: u32,
    lang: Lang,
) -> String {
    let (label, title_prefix, body_prompt) = match kind {
        FeedbackKind::Bug => (
            "bug",
            "[Bug] ",
            "### What happened?\n(Describe the bug briefly)\n\n### Steps to reproduce\n1. \n2. \n",
        ),
        FeedbackKind::Idea => (
            "feedback",
            "[Feedback] ",
            "### Your idea or opinion\n(Share what you liked, found confusing, or want changed)\n",
        ),
    };
    let lang_code = match lang {
        Lang::En => "en",
        Lang::It => "it",
    };
    let body = format!(
        "{body_prompt}\n---\n- **App Version:** `v{version}`\n- **Screen:** `{screen}`\n- **Window Size:** `{win_w}x{win_h}`\n- **Language:** `{lang_code}`\n"
    );
    format!(
        "{GITHUB_REPO_URL}/issues/new?labels={}&title={}&body={}",
        encode_query_component(label),
        encode_query_component(title_prefix),
        encode_query_component(&body),
    )
}

pub fn compute_viewport_scale(phys_w: f32, phys_h: f32, os_dpi: f64) -> f64 {
    let sx = (phys_w.max(320.0) / DESIGN_WIDTH) as f64;
    let sy = (phys_h.max(240.0) / DESIGN_HEIGHT) as f64;
    let target_total = sx.min(sy).clamp(0.50, 3.0);
    let os = os_dpi.max(0.5);
    let app_scale = ((target_total / os) * 200.0).round() / 200.0;
    app_scale.clamp(0.35, 3.0)
}

fn sync_window_metrics_task() -> Task<Message> {
    window::get_oldest().and_then(|id| {
        window::get_size(id).then(move |os_logical| {
            window::get_scale_factor(id).map(move |os_dpi| Message::WindowMetricsSynced {
                os_logical,
                os_dpi,
            })
        })
    })
}

fn main() -> iced::Result {
    let cli_args: Vec<String> = std::env::args().collect();
    #[cfg(all(feature="developer",debug_assertions))]
    if cli_args.iter().any(|a|a=="--verify-tools-window"){return developer::smoke::run()}
    if let Some(provider) = scanners::store_auth::parse_auth_window_args(&cli_args) {
        if net::offline() || scanners::store_auth::run_embedded_auth_window(provider).is_err() {
            std::process::exit(1);
        }
        return Ok(());
    }

    net::start();
    let boot_started = Instant::now();
    let portable_flag = cli_args.iter().any(|a| a == "--portable");
    let mut migration_notice = storage::init_data_dir(portable_flag);
    let protection_failed = privacy::upgrade(&storage::data_dir()).is_err();
    let windowed_flag = std::env::args().any(|a| a == "--windowed");
    let cfg = storage::load_config();
    if storage::settings_locked() {
        migration_notice = Some(i18n::t(cfg.language, "Settings are read-only. Reopen this profile with the original Windows account.", "Impostazioni in sola lettura. Riapri il profilo con l'account Windows originale.").into());
    } else if protection_failed {
        migration_notice = Some(i18n::t(cfg.language, "Windows could not protect an existing sign-in. Check your store connections.", "Windows non ha potuto proteggere un accesso. Controlla gli account collegati.").into());
    } else if net::offline() {
        migration_notice = Some(i18n::t(cfg.language, "Offline mode. Using your local library.", "Modalita offline. Libreria locale in uso.").into());
    }
    let start_fullscreen = cfg.display.start_fullscreen && !windowed_flag;
    download_trace::start(&cfg.steam, cli_args.iter().any(|a| a == "--trace-downloads"));

    storage::log_line(&format!(
        "Starting Gameshelf (fullscreen={}, lang={:?})",
        start_fullscreen, cfg.language
    ));

    let icon = load_window_icon();
    let settings = window::Settings {
        size: iced::Size::new(1440.0, 900.0),
        min_size: Some(iced::Size::new(800.0, 500.0)),
        position: window::Position::Centered,
        visible:true,resizable:true,decorations:true,icon,
        ..Default::default()
    };
    #[cfg(not(feature="developer"))]
    let builder=iced::application(GameshelfApp::title, GameshelfApp::update, GameshelfApp::view)
        .theme(GameshelfApp::theme)
        .scale_factor(GameshelfApp::ui_scale_factor)
        .window(settings);
    #[cfg(feature="developer")]
    let builder=iced::daemon(GameshelfApp::window_title, GameshelfApp::update, GameshelfApp::window_view)
        .theme(|app,id| if app.tools.is_window(id){ Theme::Dark }else{app.theme()})
        .scale_factor(|app,id| if app.tools.is_window(id){1.0}else{app.ui_scale_factor()});
    let mut builder=builder.subscription(GameshelfApp::subscription)
        .default_font(theme::font_regular())
        .antialiasing(true);

    for font_path in [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\segoeuisl.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(font_path) {
            builder = builder.font(Cow::Owned(bytes));
        }
    }

    // iced chooses an adapter during compositor startup, before it dispatches
    // the first update. Do not pass a launcher-specific preference to games.
    let temporary_preference = idle::prefer_efficient_adapter();
    builder.run_with(move || {
        let (app,boot)=GameshelfApp::init(cfg,boot_started,start_fullscreen,migration_notice.clone());
        let boot = Task::done(Message::RendererReady { temporary_preference }).chain(boot);
        #[cfg(not(feature="developer"))]
        { (app,boot) }
        #[cfg(feature="developer")]
        {
            let (id,open)=window::open(settings);
            let mut app=app;
            app.tools.main=Some(id);
            (app,open.map(|_|Message::Noop).chain(boot))
        }
    })
}

// A background pass returns a snapshot that can predate an individual lookup,
// a custom cover or a rename. Only fill the gaps that still exist.
fn merge_steam_details(local: &mut Game, incoming: Game) -> bool {
    fn fill(dst: &mut Option<String>, value: Option<String>) -> bool {
        if dst.as_deref().is_none_or(|v| v.trim().is_empty())
            && value.as_deref().is_some_and(|v| !v.trim().is_empty())
        {
            *dst = value;
            return true;
        }
        false
    }
    let mut changed = fill(&mut local.cover_path, incoming.cover_path);
    changed |= fill(&mut local.hero_path, incoming.hero_path);
    let dst = &mut local.info;
    let src = incoming.info;
    changed |= fill(&mut dst.overview, src.overview);
    changed |= fill(&mut dst.dev, src.dev);
    changed |= fill(&mut dst.pub_name, src.pub_name);
    changed |= fill(&mut dst.genres, src.genres);
    changed |= fill(&mut dst.release, src.release);
    changed |= fill(&mut dst.year, src.year);
    changed |= fill(&mut dst.source_url, src.source_url);
    if dst.shots.is_empty() && !src.shots.is_empty() {
        dst.shots = src.shots;
        changed = true;
    }
    changed
}

impl GameshelfApp {
    fn init(
        config: AppConfig,
        boot_started: Instant,
        start_fullscreen: bool,
        migration_notice: Option<String>,
    ) -> (Self, Task<Message>) {
        let history = storage::load_history();
        let cached_games = storage::load_fast_cache();
        let mut games = if cached_games.is_empty() {
            scanners::stores::build_custom_games(&config)
        } else {
            cached_games
        };

        // Ensure saved renames & custom covers apply immediately on cache
        for g in &mut games {
            scanners::restore_synopsis(g, config.language);
            if let Some(r) = config.ui.renamed.get(&g.id) {
                if !r.trim().is_empty() {
                    g.title = r.clone();
                }
            }
            if let Some(c) = config.ui.custom_covers.get(&g.id) {
                if std::path::Path::new(c).exists() {
                    g.cover_path = Some(c.clone());
                }
            }
        }

        let init_phys = iced::Size::new(1440.0, 900.0);
        let init_ui_scale = compute_viewport_scale(init_phys.width, init_phys.height, 1.0);
        let init_logical = iced::Size::new(
            (init_phys.width / init_ui_scale as f32).max(320.0),
            (init_phys.height / init_ui_scale as f32).max(240.0),
        );

        let mut app = Self {
            epic_connected: scanners::stores::is_epic_connected(),
            gog_connected: scanners::stores::is_gog_connected(),
            epic_owned_count: scanners::stores::owned_snapshot_count(GameSource::Epic),
            gog_owned_count: scanners::stores::owned_snapshot_count(GameSource::Gog),
            xbox_owned_count: scanners::stores::owned_snapshot_count(GameSource::Xbox),
            ubisoft_owned_count: scanners::stores::owned_snapshot_count(GameSource::Ubisoft),
            ea_owned_count: scanners::stores::owned_snapshot_count(GameSource::Ea),
            store_auth_provider: StoreAuthProvider::Epic,
            store_auth_phase: StoreAuthPhase::SigningIn,
            store_auth_code: String::new(),
            store_auth_busy: false,
            store_auth_error: None,
            store_auth_focus: 0,
            store_auth_show_manual: false,
            store_auth_cancel: None,
            onboarding_step2_focus: 0,
            import_stores_focus: 0,
            import_stores_busy: false,
            import_stores_status: None,
            steam_owned_count: scanners::stores::count_steam_owned_files(),
            onboarding_open: !storage::config_exists() || !config.ui.onboarding_completed,
            onboarding_step: 0,
            config: config.clone(),
            history,
            games,
            shelves: Vec::new(),
            detected_emulators: Vec::new(),
            active_shelf_idx: 0,
            selected_game_idx: 0,
            sort_target_shelf_id: "home".to_string(),
            top_bar_focus: TopBarFocus::Library,
            shelf_focus: ShelfFocus::Cover,
            active_modal: ActiveModal::None,
            details_game_id: None,
            intro_visible: config.launch.intro_ms > 0,
            intro_progress: 0.0,
            intro_first_frame_at: None,
            boot_started,
            first_frame_logged: false,
            sleeping: false,
            launch_phase: 0.0,
            launching_title: String::new(),
            launching_cover_id: None,
            window_fullscreen: start_fullscreen,
            os_scale_factor: 1.0,
            physical_window_size: init_phys,
            ui_scale: init_ui_scale,
            window_size: init_logical,
            last_interaction: boot_started,
            anim_last_tick: boot_started,
            carousel_visual_pos: 0.0,
            carousel_anim_from: 0.0,
            carousel_anim_to: 0.0,
            carousel_anim_start: None,
            bar_reveal_t: 1.0,
            bar_anim_start: None,
            bar_to_tools: false,
            lib_pill_pos: 0.0,
            backdrop_fade: 1.0,
            wave_time: 0.0,
            ach_scroll_id: iced::widget::scrollable::Id::new("gameshelf-ach-scroll"),
            ach_filter_pos: 0.0,
            ach_filter_from: 0.0,
            ach_filter_to: 0.0,
            ach_filter_start: None,
            ach_focus_anim_y: 0.0,
            appearance_peek_alpha: 1.0,
            appearance_peek_until: None,
            active_appearance_control: None,
            active_ach_stats_mtime: None,
            ach_sort_menu_open: false,
            ach_sort_focused: false,
            ach_sort_dropdown_idx: 0,
            pill_ach_anim: 0.0,
            pill_det_anim: 0.0,
            held_nav_key: None,
            todo_notice: None,
            active_dialog: None,
            dialog_focus_idx: 0,
            wp_discover_attempts: 0,
            wp_limit_reminded_games: HashSet::new(),
            uncat_empty_tip_shown: false,
            cover_handles: HashMap::new(),
            loading_covers: HashSet::new(),
            failed_covers: HashSet::new(),
            backdrop: None,
            prev_backdrop: None,
            loading_backdrop_for: None,
            hero_banner: None,
            loading_hero_for: None,
            ach_icons: HashMap::new(),
            loading_ach_icons: HashSet::new(),
            active_achievements: None,
            loading_achievements_for: None,
            achievement_source: None,
            achievement_request: 0,
            ach_filter: AchFilter::All,
            ach_sort: AchSort::UnlockedRarest,
            ach_focus_idx: 0,
            details_focus_idx: 0,
            manage_sub: ManageSubView::Root,
            manage_card_idx: 0,
            manage_card_open: false,
            manage_focus_idx: 0,
            manage_hide_confirm: false,
            manage_hide_confirm_idx: 0,
            manage_cover_hovered: false,
            manage_wp_hovered: false,
            manage_thumb_hovered: None,
            kb_return_to_manage: false,
            wallpapers: Vec::new(),
            keep_current_on_delete: true,
            busy_banner: None,
            studio_section: SettingsSection::Covers,
            studio_pane: StudioPane::Categories,
            studio_item_idx: 0,
            studio_stage_idx: 0,
            studio_exit_focused: false,
            studio_preview_game_id: None,
            studio_preview_backdrop: None,
            loading_studio_preview_for: None,
            search_query: String::new(),
            search_focus_idx: 0,
            search_scroll_id: iced::widget::scrollable::Id::new("gameshelf-search-scroll"),
            category_focus_idx: 0,
            kb_buffer: String::new(),
            kb_row: 1,
            kb_col: 0,
            new_custom_title: String::new(),
            new_custom_exe: String::new(),
            new_custom_args: String::new(),
            new_custom_shelf: "pc".to_string(),
            add_owned_query: String::new(),
            add_owned_store: GameSource::Epic,
            add_owned_results: Vec::new(),
            add_owned_loading: false,
            add_owned_focus_idx: 0,
            uninstall_step: UninstallStep::Choose,
            uninstall_focus: 0,
            uninstall_delete_data: false,
            uninstall_data_size: String::new(),
            exe_picker_candidates: Vec::new(),
            exe_picker_focus: 0,
            active_downloads: Vec::new(),
            downloads: downloads::Manager::default(),
            pending_launcher_failed: HashMap::new(),
            epic: Default::default(),
            completed_downloads: Vec::new(),
            downloads_focus_idx: 0,
            install_confirm_drives: Vec::new(),
            install_confirm_drive_idx: 0,
            install_confirm_desktop_shortcut: true,
            install_confirm_start_shortcut: false,
            install_confirm_focus: 0,
            install_confirm_estimated_bytes: 0,
            install_confirm_size_loading: false,
            uninstall_in_progress: None,
            store_auth_inline: None,
            game_meta_cache: storage::load_game_meta_cache(),
            pc_scan_running: false,
            pc_scan_results: Vec::new(),
            pc_scan_focus: 0,
            pending_emu_rom_prompt: None,
            auto_wp_attempted: HashSet::new(),
            info_fetch_in_flight: HashSet::new(),
            cover_crop_editing: false,
            cover_searching: false,
            details_dlc_expanded: false,
            settings_busy: HashMap::new(),
            settings_done: HashMap::new(),
            controller_brand: resolve_brand(
                config.launch.prompt_override,
                ControllerBrand::Xbox,
            ),
            detected_controller_brand: ControllerBrand::Xbox,
            detected_controller_name: None,
            controller_connected: false,
            playing_game_id: None,
            playing_started_at: None,
            playing_initial_unlocked: 0,
            now_playing_tab: NowPlayingTab::Achievements,
            now_playing_ach_idx: 0,
            #[cfg(feature="developer")]
            tools: {
                let mut t = developer::Tools::default();
                let marker = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("Gameshelf.developer").exists()))
                    .unwrap_or(false);
                if marker || std::env::args().any(|a| a == "--developer") {
                    t.enabled = true;
                }
                t
            },
            window_focused: true,
            available_update: None,
            update_download_pct: None,
            update_in_progress: false,
            toast: None,
            power_menu_focus: 0,
            seen_unlocked_achievements: HashMap::new(),
            test_popup_cycle: 0,
            feedback_issues: Vec::new(),
            feedback_loading: false,
            feedback_error: None,
            feedback_filter: FeedbackFilter::All,
            feedback_selected_idx: 0,
            last_non_steam_poll: None,
        };
        updater::cleanup_old_exe_on_startup();
        sound::set_sound_pack(app.config.audio.sound_pack);
        gamepad::NINTENDO_SWAP_AB.store(app.config.launch.nintendo_swap_ab, Ordering::SeqCst);
        gamepad::set_stick_deadzone_pct(app.config.launch.stick_deadzone_pct);
        gamepad::set_rumble_enabled(app.config.launch.rumble_enabled);
        gamepad::set_remap_preset(app.config.launch.controller_remap);

        if !app.config.ui.steam_categories_imported {
            let imported = scanners::steam::load_steam_collections(&app.config.steam);
            if !imported.is_empty() {
                app.config.ui.categories = imported;
            }
            app.config.ui.steam_categories_imported = true;
            let _ = storage::save_config(&app.config);
        }

        let startup_target = match app.config.ui.startup_shelf.as_str() {
            "" | "last" => config.ui.last_shelf.clone(),
            "all" | "home" => "home".to_string(),
            other => other.to_string(),
        };
        app.restore_epic_cards();
        app.rebuild_shelves_inner(false, Some(&startup_target));

        if !app.onboarding_open {
            if app.config.ui.last_seen_version.is_empty() {
                app.config.ui.last_seen_version = updater::APP_VERSION.to_string();
                let _ = storage::save_config(&app.config);
            } else if app.config.ui.last_seen_version != updater::APP_VERSION {
                app.active_modal = ActiveModal::PatchNotes;
                app.config.ui.last_seen_version = updater::APP_VERSION.to_string();
                let _ = storage::save_config(&app.config);
            }
        }
        app.sort_target_shelf_id = app
            .shelves
            .get(app.active_shelf_idx)
            .filter(|s| !s.is_new_games)
            .map(|s| s.id.clone())
            .unwrap_or_else(|| "home".to_string());

        let cache_ms = boot_started.elapsed().as_millis();
        storage::log_line(&format!(
            "Fast cache loaded in {cache_ms} ms ({} games, {} shelves)",
            app.games.len(),
            app.shelves.len()
        ));

        // Pre-decode up to 5 immediately visible local covers synchronously in parallel
        // so frame 1 opens with cached/custom art instead of flashing defaults.
        if let Some(sh) = app.shelves.get(app.active_shelf_idx) {
            if !sh.games.is_empty() {
                let total = sh.games.len();
                let sel = app.selected_game_idx.min(total - 1);
                let mut indices = vec![sel];
                for off in 1isize..=2 {
                    for signed in [off, -off] {
                        let pos = sel as isize + signed;
                        if pos >= 0 && (pos as usize) < total {
                            let idx = pos as usize;
                            if !indices.contains(&idx) {
                                indices.push(idx);
                            }
                        }
                    }
                }
                let mut jobs: Vec<(String, bool, PathBuf, CoverFraming, CoverCrop)> = Vec::new();
                for idx in indices {
                    if let Some(g) = sh.games.get(idx) {
                        if let Some(p) = &g.cover_path {
                            let path = PathBuf::from(p);
                            if path.exists() {
                                let framing = app
                                    .config
                                    .ui
                                    .cover_frames
                                    .get(&g.id)
                                    .copied()
                                    .unwrap_or_default();
                                let crop = app
                                    .config
                                    .ui
                                    .cover_crops
                                    .get(&g.id)
                                    .copied()
                                    .unwrap_or_default();
                                jobs.push((g.id.clone(), !g.installed, path, framing, crop));
                            }
                        }
                    }
                }
                if !jobs.is_empty() {
                    let aspect_pct = app.config.appearance.aspect;
                    let radius_px = app.config.appearance.radius as f32;
                    let decoded: Vec<(String, bool, Option<iced::widget::image::Handle>)> =
                        std::thread::scope(|s| {
                            let handles: Vec<_> = jobs
                                .into_iter()
                                .map(|(id, desat, path, framing, crop)| {
                                    s.spawn(move || {
                                        let h = media::load_cover_handle_cropped(
                                            &path,
                                            aspect_pct,
                                            radius_px,
                                            framing,
                                            crop,
                                            desat,
                                            false,
                                        );
                                        (id, desat, h)
                                    })
                                })
                                .collect();
                            handles.into_iter().filter_map(|t| t.join().ok()).collect()
                        });
                    for (id, desat, h_opt) in decoded {
                        if let Some(h) = h_opt {
                            app.cover_handles.insert((id, desat), h);
                        }
                    }
                }
            }
        }

        let mut tasks = vec![
            Task::perform(
                tokio::task::spawn_blocking(move || {
                    let res = scanners::scan_all(&config);
                    storage::save_fast_cache(&res.games);
                    res
                }),
                |res| match res {
                    Ok(r) => Message::ScanCompleted(r),
                    Err(_) => Message::Noop,
                },
            ),
            app.warmup_visible_media_task(),
            sync_window_metrics_task(),
            Task::perform(
                updater::check_latest_release(),
                Message::UpdateCheckCompleted,
            ),
        ];

        if start_fullscreen {
            tasks.push(
                window::get_oldest()
                    .and_then(|id| window::change_mode(id, window::Mode::Fullscreen))
                    .chain(sync_window_metrics_task()),
            );
        }

        if let Some(msg) = migration_notice {
            storage::log_line(&msg);
            app.show_toast(msg);
        }

        (app, Task::batch(tasks))
    }

    fn title(&self) -> String {
        "Gameshelf".to_string()
    }

    fn theme(&self) -> Theme {
        theme::app_theme(self.config.appearance.accent)
    }

    fn ui_scale_factor(&self) -> f64 {
        self.ui_scale
    }

    fn apply_physical_metrics(&mut self, phys: iced::Size, os_dpi: f64) {
        if phys.width < 100.0 || phys.height < 100.0 {
            return;
        }
        let os = os_dpi.max(0.5);
        self.os_scale_factor = os;
        self.physical_window_size = phys;
        let ui = compute_viewport_scale(phys.width, phys.height, os);
        self.ui_scale = ui;
        let total_scale = (os * ui) as f32;
        self.window_size = iced::Size::new(
            (phys.width / total_scale).max(320.0),
            (phys.height / total_scale).max(240.0),
        );
    }

    fn view(&self) -> iced::Element<'_, Message> {
        ui::view(self)
    }

    fn trigger_appearance_peek(&mut self, ctrl: AppearanceControl) {
        self.active_appearance_control = Some(ctrl);
        self.appearance_peek_until = Some(Instant::now() + Duration::from_millis(850));
        self.anim_last_tick = Instant::now();
    }

    fn sync_studio_preview_media_task(&mut self) -> Task<Message> {
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.sleeping {
            // True Sleep Mode: halt all animation/input subscriptions except low-power gamepad watcher
            let pad=gamepad::subscription().map(Message::Gamepad);
            #[cfg(feature="developer")]
            return Subscription::batch([pad,developer::window_events()]);
            #[cfg(not(feature="developer"))]
            return pad;
        }

        let mut subs = vec![
            gamepad::subscription().map(Message::Gamepad),
            #[cfg(feature="developer")]
            developer::window_events(),
            #[cfg(feature="developer")]
            self.tools.subscription(),
            #[cfg(not(feature="developer"))]
            window::events().map(|(_, ev)| Message::WindowEvent(ev)),
            #[cfg(not(feature="developer"))]
            window::resize_events().map(|(_, size)| Message::WindowResized(size)),
            iced::keyboard::on_key_press(|key, modifiers| {
                Some(Message::KeyboardEvent(KeyEvent::KeyPressed {
                    key: key.clone(),
                    modified_key: key,
                    physical_key: iced::keyboard::key::Physical::Unidentified(
                        iced::keyboard::key::NativeCode::Windows(0),
                    ),
                    location: iced::keyboard::Location::Standard,
                    modifiers,
                    text: None,
                }))
            }),
            iced::keyboard::on_key_release(|key, modifiers| {
                Some(Message::KeyboardEvent(KeyEvent::KeyReleased {
                    key,
                    location: iced::keyboard::Location::Standard,
                    modifiers,
                }))
            }),
        ];

        if self.held_nav_key.is_some() {
            subs.push(iced::time::every(Duration::from_millis(30)).map(Message::KeyRepeatTick));
        }

        if self.intro_visible {
            subs.push(iced::time::every(Duration::from_millis(16)).map(Message::IntroTick));
        }
        if self.window_focused && (matches!(self.active_modal, ActiveModal::Launching)
            || matches!(
                self.active_modal,
                ActiveModal::StoreAuth(_)
                    if matches!(
                        self.store_auth_phase,
                        StoreAuthPhase::SigningIn | StoreAuthPhase::Syncing
                    )
            )
            || (matches!(self.active_modal, ActiveModal::ImportStores) && self.import_stores_busy))
        {
            subs.push(iced::time::every(Duration::from_millis(16)).map(Message::LaunchTick));
        }
        let poll_secs = self.config.launch.ach_poll_secs;
        if poll_secs > 0
            && (self
                .active_details_or_current_game()
                .map(|g| g.source == GameSource::Steam)
                .unwrap_or(false)
                || (matches!(self.active_modal, ActiveModal::NowPlaying)
                    && self
                        .playing_game_id
                        .as_deref()
                        .and_then(|gid| self.games.iter().find(|g| g.id == gid))
                        .map(|g| {
                            matches!(
                                g.source,
                                GameSource::Steam
                                    | GameSource::Emulator
                                    | GameSource::Gog
                                    | GameSource::Xbox
                            )
                        })
                        .unwrap_or(false)))
        {
            subs.push(
                iced::time::every(Duration::from_secs(poll_secs)).map(|_| Message::StatsPollTick),
            );
        }
        if let Some(scan_secs) = self.config.ui.auto_scan_schedule.interval_secs() {
            subs.push(
                iced::time::every(Duration::from_secs(scan_secs)).map(|_| Message::AutoScanTick),
            );
        }
        if matches!(self.active_modal, ActiveModal::Downloads)
            || self.active_downloads.iter().any(|d| d.provider==provider_core::ProviderId::Steam)
        {
            subs.push(
                iced::time::every(Duration::from_millis(if self.active_downloads.iter().any(|d|
                    d.provider==provider_core::ProviderId::Steam && !d.paused && !matches!(d.phase.as_str(), "Missing" | "Unconfirmed" | "Failed" | "Queued" | "Scheduled")
                ) { 500 } else { 1000 })).map(|_| Message::DownloadsPollTick),
            );
        } else if self.config.steam.enabled {
            subs.push(iced::time::every(Duration::from_secs(12)).map(|_|Message::DownloadsPollTick));
        }
        if matches!(self.active_modal, ActiveModal::NowPlaying) {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::ClockTick));
        } else if self.config.appearance.show_clock {
            let interval = if self.config.appearance.clock_show_seconds {
                Duration::from_millis(500)
            } else {
                Duration::from_secs(15)
            };
            subs.push(iced::time::every(interval).map(|_| Message::ClockTick));
        }
        // Only visual subscriptions go idle. Download, launch and stats
        // observers above keep their own cadence when the window loses focus.
        self.subscribe_to_motion(&mut subs);

        Subscription::batch(subs)
    }

    pub fn current_game(&self) -> Option<&Game> {
        self.shelves
            .get(self.active_shelf_idx)
            .and_then(|s| s.games.get(self.selected_game_idx))
    }

    pub fn details_game(&self) -> Option<&Game> {
        if let Some(id) = &self.details_game_id {
            if let Some(g) = self.games.iter().find(|g| &g.id == id) {
                return Some(g);
            }
        }
        self.current_game()
    }

    fn details_game_cloned(&self) -> Option<Game> {
        self.details_game().cloned()
    }

    fn active_details_or_current_game(&self) -> Option<&Game> {
        if matches!(self.active_modal, ActiveModal::NowPlaying) {
            if let Some(id) = &self.playing_game_id {
                return self.games.iter().find(|g| &g.id == id);
            }
        }
        if matches!(self.active_modal, ActiveModal::Details(_))
            || matches!(
                self.active_modal,
                ActiveModal::Keyboard(KeyboardTarget::RenameGame(_))
            )
            || self.kb_return_to_manage
        {
            self.details_game()
        } else {
            self.current_game()
        }
    }

    fn current_game_cloned(&self) -> Option<Game> {
        self.current_game().cloned()
    }

    fn rebuild_shelves(&mut self) {
        self.rebuild_shelves_inner(true, None);
    }

    fn rebuild_shelves_inner(
        &mut self,
        preserve_selection: bool,
        preferred_shelf_id: Option<&str>,
    ) {
        let prev_shelf_idx = self.active_shelf_idx;
        let prev_selected_idx = self.selected_game_idx;
        let current_id = if preserve_selection {
            self.current_game().map(|g| g.id.clone())
        } else {
            None
        };
        let active_shelf_id = preferred_shelf_id
            .map(str::to_string)
            .unwrap_or_else(|| {
                self.shelves
                    .get(self.active_shelf_idx)
                    .map(|s| s.id.clone())
                    .unwrap_or_else(|| "home".to_string())
            });

        let mut shelves = scanners::build_shelves(&self.games, &self.config, &self.history);

        // Apply per-shelf sort & filter preferences
        for sh in &mut shelves {
            if sh.is_new_games {
                continue;
            }
            let filter = self
                .config
                .ui
                .filters
                .get(&sh.id)
                .copied()
                .unwrap_or(FilterMode::All);
            sh.games.retain(|g| match filter {
                FilterMode::All => true,
                FilterMode::Favorites => self.config.ui.favorites.contains(&g.id),
                FilterMode::Played => {
                    scanners::effective_playtime_minutes(g, &self.history) > 0
                }
                FilterMode::Unplayed => {
                    scanners::effective_playtime_minutes(g, &self.history) == 0
                }
            });

            let sort = self
                .config
                .ui
                .sorts
                .get(&sh.id)
                .copied()
                .unwrap_or(if sh.id == "home" {
                    SortMode::Recent
                } else {
                    SortMode::Custom
                });

            match sort {
                SortMode::Recent => {
                    sh.games.sort_by(|a, b| {
                        let la = scanners::effective_last_played(a, &self.history);
                        let lb = scanners::effective_last_played(b, &self.history);
                        lb.cmp(&la)
                            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                    });
                }
                SortMode::Title => {
                    sh.games
                        .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
                }
                SortMode::Playtime => {
                    sh.games.sort_by(|a, b| {
                        let pa = scanners::effective_playtime_minutes(a, &self.history);
                        let pb = scanners::effective_playtime_minutes(b, &self.history);
                        pb.cmp(&pa)
                            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                    });
                }
                SortMode::Release => {
                    sh.games.sort_by(|a, b| {
                        b.info
                            .release
                            .as_deref()
                            .unwrap_or("")
                            .cmp(a.info.release.as_deref().unwrap_or(""))
                    });
                }
                SortMode::Custom => {}
            }

            // Promote strict, unambiguous last-played game to index 0 so the section opens on it
            let mut best_ts = 0u64;
            let mut best_idx = None;
            let mut tie_count = 0usize;
            for (idx, g) in sh.games.iter().enumerate() {
                let ts = scanners::effective_last_played(g, &self.history);
                if ts > best_ts {
                    best_ts = ts;
                    best_idx = Some(idx);
                    tie_count = 1;
                } else if ts > 0 && ts == best_ts {
                    tie_count += 1;
                }
            }
            if best_ts > 0 && tie_count == 1 {
                if let Some(winner_idx) = best_idx {
                    if winner_idx > 0 {
                        let winner = sh.games.remove(winner_idx);
                        sh.games.insert(0, winner);
                    }
                }
            }
        }

        self.shelves = shelves;
        self.active_shelf_idx = self
            .shelves
            .iter()
            .position(|s| s.id == active_shelf_id)
            .unwrap_or(0);
        if preferred_shelf_id.is_some() || self.active_shelf_idx != prev_shelf_idx {
            self.lib_pill_pos = self.active_shelf_idx as f32;
        }

        if let Some(sh) = self.shelves.get(self.active_shelf_idx) {
            if preserve_selection {
                if let Some(cid) = current_id {
                    self.selected_game_idx = sh.games.iter().position(|g| g.id == cid).unwrap_or(0);
                } else if self.selected_game_idx >= sh.games.len() {
                    self.selected_game_idx = 0;
                }
            } else {
                self.selected_game_idx = 0;
            }
        } else {
            self.selected_game_idx = 0;
        }

        if !preserve_selection
            || self.selected_game_idx != prev_selected_idx
            || self.carousel_anim_start.is_none()
        {
            self.carousel_visual_pos = self.selected_game_idx as f32;
            self.carousel_anim_from = self.carousel_visual_pos;
            self.carousel_anim_to = self.carousel_visual_pos;
            self.carousel_anim_start = None;
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn warmup_visible_media_task(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        let Some(sh) = self.shelves.get(self.active_shelf_idx) else {
            return Task::none();
        };
        if sh.games.is_empty() {
            return Task::none();
        }

        let total = sh.games.len();
        let sel = self.selected_game_idx.min(total - 1);
        let radius = self.config.launch.cover_preload_depth.neighbor_radius() as isize;
        let mut indices = vec![sel];
        for off in 1..=radius {
            for signed in [off, -off] {
                let pos = sel as isize + signed;
                if pos >= 0 && (pos as usize) < total {
                    let idx = pos as usize;
                    if !indices.contains(&idx) {
                        indices.push(idx);
                    }
                }
            }
        }

        for idx in indices {
            if let Some(g) = sh.games.get(idx) {
                let desat = !g.installed;
                if !self.cover_handles.contains_key(&(g.id.clone(), desat))
                    && !self.loading_covers.contains(&(g.id.clone(), desat))
                {
                    let framing = self
                        .config
                        .ui
                        .cover_frames
                        .get(&g.id)
                        .copied()
                        .unwrap_or_default();
                    self.loading_covers.insert((g.id.clone(), desat));
                    tasks.push(self.spawn_game_cover(g.clone(), framing, desat, false));
                }
            }
        }

        if let Some(sel_game) = self.active_details_or_current_game().cloned() {
            let need_bg = self
                .backdrop
                .as_ref()
                .map(|(id, _)| id != &sel_game.id)
                .unwrap_or(true);
            if need_bg && self.loading_backdrop_for.as_deref() != Some(&sel_game.id) {
                self.loading_backdrop_for = Some(sel_game.id.clone());
                tasks.push(spawn_backdrop_load(sel_game.clone()));
            }
            if matches!(self.active_modal, ActiveModal::Details(_)) {
                let need_hero = self
                    .hero_banner
                    .as_ref()
                    .map(|(id, _)| id != &sel_game.id)
                    .unwrap_or(true);
                if need_hero && self.loading_hero_for.as_deref() != Some(&sel_game.id) {
                    self.loading_hero_for = Some(sel_game.id.clone());
                    tasks.push(spawn_hero_banner_load(sel_game.clone()));
                }
            }
            tasks.push(self.load_game_data(sel_game));
        }

        Task::batch(tasks)
    }

    pub fn loading_description(&self, game: &Game) -> bool {
        self.info_fetch_in_flight.contains(&game.id)
            || self.info_fetch_in_flight.contains(&Self::synopsis_request(&game.id, self.config.language))
    }

    pub fn achievement_status(&self, game: &Game) -> &str {
        let lang = self.config.language;
        if self.loading_achievements_for.as_ref() == Some(&game.id) {
            return i18n::t(lang, "Loading achievements...", "Caricamento obiettivi...");
        }
        if self.achievements_match(&game.id) {
            if let Some(reason) = self.active_achievements.as_ref().and_then(|s| s.unavailable_reason.as_deref()) {
                return reason;
            }
        }
        if game.source == GameSource::Steam {
            i18n::t(lang,
                "No Steam achievement data yet. If this game supports achievements, sync it in Steam or add a Steam Web API key in Settings.",
                "Dati degli obiettivi Steam non disponibili. Se il gioco li supporta, sincronizzalo su Steam o aggiungi una chiave Steam Web API nelle Impostazioni.")
        } else {
            i18n::t(lang, "No achievement data for this title.", "Nessun dato sugli obiettivi per questo gioco.")
        }
    }

    fn synopsis_request(game_id: &str, lang: Lang) -> String {
        format!("synopsis:{lang:?}:{game_id}")
    }

    fn load_game_data(&mut self, game: Game) -> Task<Message> {
        let lang = self.config.language;
        let mut tasks = Vec::new();
        if game.source != GameSource::Steam {
            tasks.push(self.enqueue_meta_and_wallpaper_enrichment(&game));
        } else if let Some(appid) = game.appid.clone() {
            let game_id = game.id.clone();
            if self.info_fetch_in_flight.insert(Self::synopsis_request(&game_id, lang)) {
                tasks.push(Task::perform(
                    async move { scanners::steam::fetch_store_synopsis(&appid, lang).await },
                    move |text| Message::SynopsisLoaded { game_id: game_id.clone(), lang, text },
                ));
            }
        }
        tasks.push(self.load_achievements(game, false));
        Task::batch(tasks)
    }

    pub fn achievements_match(&self, id: &str) -> bool {
        self.achievement_source.as_ref().is_some_and(|(gid, lang)| {
            gid == id && *lang == self.config.language
        })
    }

    fn load_achievements(&mut self, game: Game, refresh: bool) -> Task<Message> {
        let lang = self.config.language;
        if !self.achievements_match(&game.id) {
            self.achievement_source = Some((game.id.clone(), lang));
            self.active_achievements = None;
        } else if !refresh && self.loading_achievements_for.as_ref() == Some(&game.id) {
            // Details can open while the shelf is still synchronizing unlocks.
            return self.load_visible_icons();
        }
        self.achievement_request += 1;
        let request = self.achievement_request;
        self.loading_achievements_for = Some(game.id.clone());
        let cfg = self.config.clone();
        let mut first = Task::none();
        self.active_ach_stats_mtime = None;
        if game.source == GameSource::Steam {
            if let Some(appid) = game.appid.clone() {
                let steam = cfg.steam.clone();
                self.active_ach_stats_mtime = scanners::steam::local_stats_mtime(&steam, &appid);
                if self.active_achievements.is_none() && !net::offline() {
                    let game_id = game.id.clone();
                    first = Task::perform(
                        async move { scanners::steam::load_local_steam_achievements(&steam, &appid, lang) },
                        move |summary| Message::AchievementsLoaded {
                            game_id: game_id.clone(), request, preview: true, summary,
                        },
                    );
                }
            }
        }
        let game_id = game.id.clone();
        let sync = Task::perform(
            async move { scanners::achievements_multi::fetch_game_achievements(&cfg, &game, lang).await },
            move |summary| Message::AchievementsLoaded {
                game_id: game_id.clone(), request, preview: false, summary,
            },
        );
        Task::batch([self.load_visible_icons(), first.chain(sync)])
    }

    fn load_visible_icons(&mut self) -> Task<Message> {
        use iced::futures::{stream, StreamExt};
        if !matches!(self.active_modal, ActiveModal::Details(_) | ActiveModal::NowPlaying) {
            return Task::none();
        }
        let Some((game_id, _)) = &self.achievement_source else { return Task::none() };
        let Some(summary) = &self.active_achievements else { return Task::none() };
        let mut pending = Vec::new();
        for a in &summary.items {
            let key = achievement_icons::key(game_id, a);
            if !self.ach_icons.contains_key(&key) && self.loading_ach_icons.insert(key.clone()) {
                pending.push((key, a.id.clone(), a.icon_url.clone().unwrap_or_default(), !a.unlocked));
            }
        }
        if pending.is_empty() { return Task::none(); }
        let steam_dir = game_id.strip_prefix("steam-")
            .filter(|id| id.parse::<u32>().is_ok())
            .and_then(|id| scanners::steam::resolve_steam_path(&self.config.steam)
                .map(|dir| dir.join("appcache").join("achievementscache").join(id)));
        let batch = std::sync::Arc::new(achievement_icons::Batch::new(steam_dir));
        let game_id = game_id.clone();
        let icons = stream::iter(pending).map(move |(key, id, url, locked)| {
            let batch = batch.clone();
            let game_id = game_id.clone();
            async move {
                let handle = batch.load(&game_id, &id, &url).await
                    .map(|img| media::achievement_handle(img, locked));
                Message::AchIconLoaded { key, handle }
            }
        }).buffer_unordered(achievement_icons::PARALLEL);
        Task::run(icons, std::convert::identity)
    }

    fn enqueue_meta_and_wallpaper_enrichment(&mut self, game: &Game) -> Task<Message> {
        let mut tasks = Vec::new();
        let needs_info = game.info.overview.as_deref().is_none_or(|t| t.trim().is_empty())
            || !self
                .game_meta_cache
                .get(&game.id)
                .is_some_and(|c| c.palette.is_some());
        if needs_info && self.info_fetch_in_flight.insert(game.id.clone()) {
            let gid = game.id.clone();
            let title = game.title.clone();
            let exe = game.exe_path.clone();
            let cover = game.cover_path.clone();
            let shelf_id = game.shelf_id.clone();
            let lang = self.config.language;
            tasks.push(Task::perform(
                async move {
                    let (info, online_pal) =
                        media::fetch_online_game_info(&title, Some(&shelf_id), lang).await;
                    let pal = online_pal.unwrap_or_else(|| {
                        media::extract_palette_from_exe_or_image(
                            exe.as_deref(),
                            cover.as_deref(),
                            &title,
                            &shelf_id,
                        )
                    });
                    (gid, info, pal)
                },
                |(game_id, info, pal)| Message::GameMetaEnriched {
                    game_id,
                    info,
                    palette: Some(pal),
                },
            ));
        }

        #[cfg(not(test))]
        if game.installed
            && self.auto_wp_attempted.insert(game.id.clone())
            && media::list_wallpapers(&game.id).is_empty()
        {
            let g_clone = game.clone();
            let wp_cfg = self.config.wallpaper_search.clone();
            let gid = game.id.clone();
            tasks.push(Task::perform(
                async move {
                    let res = media::discover_official_wallpaper(&g_clone, &wp_cfg).await;
                    (gid, res)
                },
                |(game_id, res)| Message::AutoWallpaperFetched { game_id, res },
            ));
        }

        Task::batch(tasks)
    }

    fn warmup_search_covers_task(&mut self) -> Task<Message> {
        let games: Vec<Game> = crate::ui::search::matching_games(self)
            .into_iter()
            .take(40)
            .cloned()
            .collect();
        let mut tasks = Vec::new();
        for g in games {
            let desat = !g.installed;
            if !self.cover_handles.contains_key(&(g.id.clone(), desat))
                && !self.loading_covers.contains(&(g.id.clone(), desat))
            {
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                self.loading_covers.insert((g.id.clone(), desat));
                tasks.push(self.spawn_game_cover(g, framing, desat, false));
            }
        }
        Task::batch(tasks)
    }

    fn open_details_for(&mut self, game_id: String, tab: DetailsTab) -> Task<Message> {
        self.details_game_id = Some(game_id.clone());
        self.details_dlc_expanded = false;
        self.wp_discover_attempts = 0;
        self.manage_sub = ManageSubView::Root;
        self.manage_card_idx = 0;
        self.manage_card_open = false;
        self.manage_focus_idx = 0;
        self.manage_hide_confirm = false;
        self.manage_hide_confirm_idx = 0;
        self.manage_cover_hovered = false;
        self.manage_wp_hovered = false;
        self.manage_thumb_hovered = None;
        self.ach_focus_idx = 0;
        self.ach_sort_menu_open = false;
        self.ach_sort_focused = false;
        self.ach_filter = match self.config.ui.default_ach_filter {
            AchFilterMode::All => AchFilter::All,
            AchFilterMode::Unlocked => AchFilter::Unlocked,
            AchFilterMode::Locked => AchFilter::Locked,
        };
        self.ach_sort = match self.config.ui.default_ach_sort {
            AchSortMode::Default | AchSortMode::UnlockedFirst => AchSort::UnlockedRarest,
            AchSortMode::LockedFirst => AchSort::MostCommon,
            AchSortMode::RarestFirst => AchSort::Rarest,
        };
        self.ach_filter_pos = match self.ach_filter {
            AchFilter::All => 0.0,
            AchFilter::Unlocked => 1.0,
            AchFilter::Locked => 2.0,
        };
        self.ach_filter_from = self.ach_filter_pos;
        self.ach_filter_to = self.ach_filter_pos;
        self.ach_filter_start = None;
        self.details_focus_idx = match tab {
            DetailsTab::Info => 0,
            DetailsTab::Achievements => 1,
            DetailsTab::Manage => 2,
        };
        self.active_modal = ActiveModal::Details(tab);

        let mut tasks = Vec::new();
        if let Some(g) = self.games.iter().find(|g| g.id == game_id).cloned() {
            if tab==DetailsTab::Info { tasks.push(scanners::dlc::detail_task(&g,self.config.language)); }
            self.wallpapers = media::list_wallpapers(&g.id);
            let desat = !g.installed;
            if !self.cover_handles.contains_key(&(g.id.clone(), false))
                && !self.loading_covers.contains(&(g.id.clone(), false))
            {
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                self.loading_covers.insert((g.id.clone(), false));
                tasks.push(self.spawn_game_cover(g.clone(), framing, false, false));
            }
            if desat
                && !self.cover_handles.contains_key(&(g.id.clone(), true))
                && !self.loading_covers.contains(&(g.id.clone(), true))
            {
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                self.loading_covers.insert((g.id.clone(), true));
                tasks.push(self.spawn_game_cover(g.clone(), framing, true, false));
            }
            if self
                .backdrop
                .as_ref()
                .map(|(id, _)| id != &g.id)
                .unwrap_or(true)
                && self.loading_backdrop_for.as_deref() != Some(&g.id)
            {
                self.loading_backdrop_for = Some(g.id.clone());
                tasks.push(spawn_backdrop_load(g.clone()));
            }
            if self
                .hero_banner
                .as_ref()
                .map(|(id, _)| id != &g.id)
                .unwrap_or(true)
                && self.loading_hero_for.as_deref() != Some(&g.id)
            {
                self.loading_hero_for = Some(g.id.clone());
                tasks.push(spawn_hero_banner_load(g.clone()));
            }
            tasks.push(self.load_game_data(g));
        }
        Task::batch(tasks)
    }

    fn refresh_visible_covers_in_place(&mut self) -> Task<Message> {
        let Some(sh) = self.shelves.get(self.active_shelf_idx) else {
            return Task::none();
        };
        if sh.games.is_empty() {
            return Task::none();
        }
        let total = sh.games.len();
        let sel = self.selected_game_idx.min(total - 1);
        let mut tasks = Vec::new();
        for off in [-2isize, -1, 0, 1, 2] {
            let idx = ((sel as isize + off).rem_euclid(total as isize)) as usize;
            if let Some(g) = sh.games.get(idx) {
                let desat = !g.installed;
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                tasks.push(self.spawn_game_cover(g.clone(), framing, desat, false));
            }
        }
        Task::batch(tasks)
    }

    fn current_screen_label(&self) -> String {
        if self.onboarding_open {
            return format!("Setup Wizard (Step {}/3)", self.onboarding_step.min(2) + 1);
        }
        match &self.active_modal {
            ActiveModal::None => {
                let sh = self
                    .shelves
                    .get(self.active_shelf_idx)
                    .map(|s| s.id.as_str())
                    .unwrap_or("home");
                format!("Main Shelf ({sh})")
            }
            ActiveModal::Details(tab) => format!("Game Details ({tab:?})"),
            ActiveModal::Studio(tab) => match tab {
                StudioTab::Settings => format!("Settings ({:?})", self.studio_section),
                other => format!("Studio ({other:?})"),
            },
            ActiveModal::Search => "Universal Search".to_string(),
            ActiveModal::PcScan => "PC Games & Emulators Scanner".to_string(),
            ActiveModal::Keyboard(t) => format!("On-Screen Keyboard ({t:?})"),
            ActiveModal::Launching => "Launching Game".to_string(),
            ActiveModal::NowPlaying => "Now Playing Hub".to_string(),
            ActiveModal::PowerMenu => "Power & Session".to_string(),
            ActiveModal::PatchNotes => "Patch Notes".to_string(),
            ActiveModal::AddOwnedGame => "Add Uninstalled Store Game".to_string(),
            ActiveModal::StoreAuth(p) => format!("Connect {p:?} Store"),
            ActiveModal::ImportStores => "Import Ubisoft & EA Libraries".to_string(),
            ActiveModal::Uninstall => "Uninstall Gameshelf".to_string(),
            ActiveModal::Downloads => "Downloads Hub".to_string(),
            ActiveModal::InstallConfirm(_) => "Confirm Game Install".to_string(),
        }
    }

    fn open_dialog(&mut self, dlg: AppDialog) {
        let default_focus = match (&dlg.kind, &dlg.primary_action) {
            (DialogKind::Help, Some(_)) => 1,
            _ => 0,
        };
        self.dialog_focus_idx = default_focus;
        self.active_dialog = Some(dlg);
    }

    fn show_wallpaper_help_dialog(&mut self, game_id: &str, no_matches: bool) {
        let lang = self.config.language;
        if self.config.ui.muted_wp_help_games.iter().any(|id| id == game_id) {
            if no_matches {
                self.show_toast(i18n::t(
                    lang,
                    "No matching wallpapers found — adjust Settings › Wallpaper Search",
                    "Nessuno sfondo trovato — controlla Impostazioni › Ricerca Sfondi",
                ));
            }
            return;
        }
        let opts = &self.config.wallpaper_search;
        let title = if no_matches {
            i18n::t(
                lang,
                "No Matching Wallpapers Found",
                "Nessuno Sfondo Trovato",
            )
        } else {
            i18n::t(
                lang,
                "Customize Wallpaper Search",
                "Personalizza Ricerca Sfondi",
            )
        };
        let lead = if no_matches {
            i18n::t(
                lang,
                "No new images matched your current filters (or all available candidates have already been tried).",
                "Nessuna nuova immagine corrisponde ai filtri attuali (o tutte le immagini disponibili sono già state provate).",
            )
        } else {
            i18n::t(
                lang,
                "Not finding the artwork you want? You can fine-tune what Wallpaper Search accepts.",
                "Non trovi lo sfondo che cerchi? Puoi personalizzare cosa accetta la ricerca sfondi.",
            )
        };
        let mut bullets = vec![
            (
                i18n::t(lang, "Resolution & Aspect:", "Risoluzione e Proporzioni:").to_string(),
                match lang {
                    Lang::En => format!(
                        "Currently requiring {} ({}). Lower the minimum or enable fallback for 1080p/ultrawide screens.",
                        opts.min_resolution.short_label(lang),
                        opts.aspect_ratio.label(lang)
                    ),
                    Lang::It => format!(
                        "Al momento è impostato {} ({}). Abbassa il minimo oppure consenti risoluzioni più basse per schermi 1080p o ultrawide.",
                        opts.min_resolution.short_label(lang),
                        opts.aspect_ratio.label(lang)
                    ),
                },
            ),
            (
                i18n::t(lang, "Sources & History:", "Fonti e Cronologia:").to_string(),
                i18n::t(
                    lang,
                    "Enable Steam screenshots / official gallery artwork or turn off \"Skip previously tried images\".",
                    "Attiva gli screenshot di Steam e le gallerie ufficiali oppure disattiva l'opzione per saltare gli sfondi già scartati.",
                )
                .to_string(),
            ),
        ];
        if !opts.allow_lower_res_fallback {
            bullets.push((
                i18n::t(lang, "Tip:", "Consiglio:").to_string(),
                i18n::t(
                    lang,
                    "Turn on lower-resolution fallback so the best available landscape image still applies.",
                    "Attiva l'opzione per accettare sfondi più piccoli, così verrà scelta comunque la migliore immagine disponibile.",
                )
                .to_string(),
            ));
        }
        self.open_dialog(AppDialog {
            kind: DialogKind::Help,
            eyebrow: i18n::t(lang, "HELP", "AIUTO").to_string(),
            title: title.to_string(),
            lead: lead.to_string(),
            bullets,
            path_prefix: Some(i18n::t(lang, "Path:", "Percorso:").to_string()),
            path_segments: vec![
                i18n::t(lang, "Settings", "Impostazioni").to_string(),
                i18n::t(lang, "Wallpaper Search", "Ricerca Sfondi").to_string(),
            ],
            extra_label: Some(
                i18n::t(lang, "Don't remind me again", "Non mostrare più per questo gioco").to_string(),
            ),
            extra_action: Some(DialogAction::SuppressWallpaperHelpForGame(
                game_id.to_string(),
            )),
            primary_label: Some(
                i18n::t(
                    lang,
                    "Open Wallpaper Search Settings",
                    "Apri Ricerca Sfondi",
                )
                .to_string(),
            ),
            primary_action: Some(DialogAction::OpenSettingsSection(SettingsSection::Wallpapers)),
            cancel_label: i18n::t(lang, "Close", "Chiudi").to_string(),
        });
    }

    fn maybe_prompt_wallpaper_limit(&mut self, g: &Game, kind: PendingWallpaperAdd) -> bool {
        if self.config.ui.muted_wp_limit_games.iter().any(|id| id == &g.id)
            || self.wp_limit_reminded_games.contains(&g.id)
            || self.wallpapers.len() < media::MAX_WALLPAPERS_PER_GAME
        {
            return false;
        }
        let lang = self.config.language;
        self.open_dialog(AppDialog {
            kind: DialogKind::AmberWarning,
            eyebrow: i18n::t(lang, "WALLPAPER LIMIT", "LIMITE SFONDI").to_string(),
            title: i18n::t(
                lang,
                "Max 5 Wallpapers per Game",
                "Massimo 5 Sfondi per Gioco",
            )
            .to_string(),
            lead: match lang {
                Lang::En => format!(
                    "\"{}\" already has 5 saved wallpapers. Adding another replaces the oldest one.",
                    g.title
                ),
                Lang::It => format!(
                    "\"{}\" ha già 5 sfondi salvati. Aggiungendone un altro verrà sostituito quello più vecchio.",
                    g.title
                ),
            },
            bullets: vec![
                (
                    i18n::t(lang, "Auto-cleanup:", "Pulizia automatica:").to_string(),
                    i18n::t(
                        lang,
                        "The oldest non-active wallpaper is deleted automatically unless you remove one yourself first.",
                        "Lo sfondo più vecchio non attivo viene eliminato automaticamente, a meno che tu non ne tolga prima uno a mano.",
                    )
                    .to_string(),
                ),
                (
                    i18n::t(lang, "Protected:", "Protetto:").to_string(),
                    i18n::t(
                        lang,
                        "Your currently active wallpaper is never deleted by automatic cleanup.",
                        "Lo sfondo attivo al momento non viene mai eliminato in automatico.",
                    )
                    .to_string(),
                ),
            ],
            path_prefix: Some(i18n::t(lang, "Reminder setting:", "Impostazione avviso:").to_string()),
            path_segments: vec![
                i18n::t(lang, "Settings", "Impostazioni").to_string(),
                i18n::t(lang, "Wallpaper Search", "Ricerca Sfondi").to_string(),
            ],
            extra_label: Some(
                i18n::t(lang, "Don't remind me again", "Non mostrare più per questo gioco").to_string(),
            ),
            extra_action: Some(DialogAction::ProceedWallpaperAdd {
                kind,
                suppress_forever: true,
            }),
            primary_label: Some(
                match kind {
                    PendingWallpaperAdd::Discover => {
                        i18n::t(lang, "Find New Anyway", "Cerca Comunque")
                    }
                    PendingWallpaperAdd::Import => {
                        i18n::t(lang, "Import Anyway", "Importa Comunque")
                    }
                }
                .to_string(),
            ),
            primary_action: Some(DialogAction::ProceedWallpaperAdd {
                kind,
                suppress_forever: false,
            }),
            cancel_label: i18n::t(lang, "Cancel", "Annulla").to_string(),
        });
        true
    }

    fn start_discover_wallpaper(&mut self) -> Task<Message> {
        let Some(g) = self.details_game_cloned() else {
            return Task::none();
        };
        self.wp_discover_attempts += 1;
        let opts = self.config.wallpaper_search.clone();
        let res_lbl = opts.min_resolution.short_label(self.config.language);
        self.busy_banner = Some(match self.config.language {
            Lang::En => format!("Searching for {res_lbl} official wallpaper…"),
            Lang::It => format!("Ricerca sfondo ufficiale {res_lbl}…"),
        });
        let gid = g.id.clone();
        Task::perform(
            async move { (gid, media::discover_official_wallpaper(&g, &opts).await) },
            |(gid, res)| Message::WallpaperDiscovered(gid, res),
        )
    }

    fn start_import_wallpaper_dialog(&mut self) -> Task<Message> {
        let Some(g) = self.details_game_cloned() else {
            return Task::none();
        };
        let gid = g.id.clone();
        Task::perform(
            tokio::task::spawn_blocking(move || {
                let picked = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                    .pick_file();
                let res = match picked {
                    Some(path) => media::import_wallpaper_file(&g.id, &path),
                    None => Err(String::new()),
                };
                (gid, res)
            }),
            |r| match r {
                Ok((gid, res)) => Message::WallpaperImported(gid, res),
                Err(e) => Message::WallpaperImported(String::new(), Err(e.to_string())),
            },
        )
    }

    fn trigger_dialog_action(&mut self, action: DialogAction) -> Task<Message> {
        match action {
            DialogAction::OpenSettingsSection(sec) => {
                self.details_game_id = None;
                self.manage_card_open = false;
                self.manage_hide_confirm = false;
                self.kb_return_to_manage = false;
                self.wp_discover_attempts = 0;
                self.studio_section = sec;
                self.studio_pane = StudioPane::Items;
                self.studio_item_idx = 0;
                self.studio_stage_idx = 0;
                self.top_bar_focus = TopBarFocus::Tools;
                self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                self.sync_studio_preview_media_task()
            }
            DialogAction::EnableHideUncategorizedWhenEmpty => {
                if !self.config.ui.hide_uncategorized_when_empty {
                    self.config.ui.hide_uncategorized_when_empty = true;
                    let _ = storage::save_config(&self.config);
                    self.rebuild_shelves();
                }
                self.show_toast(i18n::t(
                    self.config.language,
                    "Uncategorized will hide automatically when empty",
                    "Senza categoria verrà nascosta automaticamente quando è vuota",
                ));
                self.warmup_visible_media_task()
            }
            DialogAction::ConfirmDeleteCategory(cid) => {
                self.update(Message::DeleteCategory(cid))
            }
            DialogAction::ConfirmResetAppearance => {
                self.update(Message::ResetAppearance)
            }
            DialogAction::ConfirmScopedAppearanceReset(scope) => {
                self.update(Message::ApplyScopedReset(scope))
            }
            DialogAction::ProceedWallpaperAdd {
                kind,
                suppress_forever,
            } => {
                if let Some(gid) = self.details_game().map(|g| g.id.clone()) {
                    self.wp_limit_reminded_games.insert(gid.clone());
                    if suppress_forever
                        && !self.config.ui.muted_wp_limit_games.iter().any(|id| id == &gid)
                    {
                        self.config.ui.muted_wp_limit_games.push(gid);
                        let _ = storage::save_config(&self.config);
                    }
                }
                match kind {
                    PendingWallpaperAdd::Discover => self.start_discover_wallpaper(),
                    PendingWallpaperAdd::Import => self.start_import_wallpaper_dialog(),
                }
            }
            DialogAction::SuppressWallpaperHelpForGame(gid) => {
                if !self.config.ui.muted_wp_help_games.iter().any(|id| id == &gid) {
                    self.config.ui.muted_wp_help_games.push(gid);
                    let _ = storage::save_config(&self.config);
                }
                Task::none()
            }
            DialogAction::OpenFeedbackIssue(kind) => {
                let url = build_feedback_issue_url(
                    kind,
                    env!("CARGO_PKG_VERSION"),
                    &self.current_screen_label(),
                    self.window_size.width.round() as u32,
                    self.window_size.height.round() as u32,
                    self.config.language,
                );
                launcher::open_url(&url);
                self.show_toast(i18n::t(
                    self.config.language,
                    "Opening GitHub feedback page…",
                    "Apertura pagina feedback GitHub…",
                ));
                Task::none()
            }
            DialogAction::PickRomFolderForPendingEmulator => {
                let Some(ce) = self.pending_emu_rom_prompt.take() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let picked = tokio::task::spawn_blocking(|| {
                            rfd::FileDialog::new()
                                .pick_folder()
                                .map(|p| p.to_string_lossy().to_string())
                        })
                        .await
                        .ok()
                        .flatten();
                        (ce, picked)
                    },
                    |(ce, dir)| Message::EmulatorRomFolderPicked(ce, dir),
                )
            }
            DialogAction::ConfirmExitApp => iced::exit(),
            DialogAction::StartAppUpdate => self.update(Message::StartAppUpdate),
            DialogAction::InstallMissingGame(gid) => {
                if let Some(g) = self.games.iter_mut().find(|g| g.id == gid) {
                    g.installed = false;
                }
                let game_opt = self.games.iter().find(|g| g.id == gid).cloned();
                self.rebuild_shelves();
                if let Some(game) = game_opt {
                    return self.start_launch_game(game);
                }
                Task::none()
            }
            DialogAction::ConfirmUninstallGame(gid) => {
                let Some(game) = self.games.iter().find(|g| g.id == gid).cloned() else {
                    return Task::none();
                };
                if game.source == GameSource::Epic {
                    return self.start_epic(gid, game.appid, providers::epic::Work::Remove);
                }
                if game.source == GameSource::Gog {
                    let lang = self.config.language;
                    if providers::dispatch(game.source,&self.config.steam,providers::Command::Remove{game:&game,config:&self.config}).is_ok() {
                        self.show_toast(i18n::t(lang, "Finish uninstalling there, then rescan.", "Completa la disinstallazione e ripeti la scansione."));
                    } else {
                        self.show_toast(i18n::t(lang, "Could not open the uninstall screen.", "Impossibile aprire la schermata di disinstallazione."));
                    }
                    return Task::none();
                }
                self.uninstall_in_progress = Some(gid.clone());
                let title = game.title.clone();
                let cfg = self.config.clone();
                Task::perform(
                    async move {
                        let res = tokio::task::spawn_blocking(move || {
                            providers::dispatch(game.source,&cfg.steam,providers::Command::Remove{game:&game,config:&cfg}).map(|_|())
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                        (gid, title, res)
                    },
                    |(game_id, title, result)| Message::GameUninstallFinished {
                        game_id,
                        title,
                        result,
                    },
                )
            }
            DialogAction::Epic(id, appid, work) => self.start_epic(id, appid, work),
            DialogAction::DownloadMissingLauncher {
                game_id,
                game_title,
                source,
                appid,
            } => {
                let spawn_res = launcher::open_launcher_download(source);
                let now_ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let opened = spawn_res.is_ok();
                if let Err(e) = spawn_res {
                    self.pending_launcher_failed
                        .insert(game_id.clone(), e.to_string());
                } else {
                    self.pending_launcher_failed.remove(&game_id);
                }
                if !self
                    .config
                    .ui
                    .pending_launcher_installs
                    .iter()
                    .any(|p| p.game_id == game_id)
                {
                    self.config
                        .ui
                        .pending_launcher_installs
                        .push(PendingLauncherInstall {
                            game_id,
                            game_title: game_title.clone(),
                            source,
                            appid,
                            requested_at: now_ts,
                        });
                    let _ = storage::save_config(&self.config);
                }
                let launcher_nm = launcher::store_launcher_info(source)
                    .map(|i| i.name)
                    .unwrap_or("Launcher");
                self.show_toast(match (self.config.language, opened) {
                    (Lang::En, true) => format!("Opening {launcher_nm} download page. Queued {game_title}."),
                    (Lang::It, true) => format!("Apro la pagina di download di {launcher_nm}. In coda {game_title}."),
                    (Lang::En, false) => format!("Could not open the {launcher_nm} download page. Retry in Downloads."),
                    (Lang::It, false) => format!("Impossibile aprire la pagina di {launcher_nm}. Riprova in Download."),
                });
                self.update(Message::OpenDownloads)
            }
        }
    }

    fn resolve_effective_brand(&mut self) {
        self.controller_brand = resolve_brand(
            self.config.launch.prompt_override,
            self.detected_controller_brand,
        );
    }

    fn count_uncategorized_visible(&self) -> usize {
        let categorized: HashSet<&str> = self
            .config
            .ui
            .categories
            .iter()
            .flat_map(|c| c.game_ids.iter().map(|s| s.as_str()))
            .collect();
        self.games
            .iter()
            .filter(|g| !self.config.ui.hidden.contains(&g.id) && !categorized.contains(g.id.as_str()))
            .count()
    }

    fn toggle_top_bars_inner(&mut self) {
        let now = Instant::now();
        self.anim_last_tick = now;
        let entering_tools = !matches!(self.active_modal, ActiveModal::Studio(_));
        self.bar_to_tools = entering_tools;
        if self.config.appearance.reduced_motion {
            self.bar_reveal_t = 1.0;
            self.bar_anim_start = None;
        } else {
            self.bar_reveal_t = 0.0;
            self.bar_anim_start = Some(now);
        }
        if !entering_tools {
            self.active_modal = ActiveModal::None;
            self.top_bar_focus = TopBarFocus::Library;
            self.appearance_peek_alpha = 1.0;
            self.appearance_peek_until = None;
        } else {
            self.studio_pane = StudioPane::Categories;
            self.studio_item_idx = 0;
            self.studio_stage_idx = 0;
            self.top_bar_focus = TopBarFocus::Tools;
            self.active_modal = ActiveModal::Studio(StudioTab::Settings);
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        #[cfg(feature="developer")]
        if let Some(task)=self.tools_input(&message){return task;}
        if matches!(message, Message::KeyboardEvent(_) | Message::KeyRepeatTick(_)
            | Message::Gamepad(GamepadMsg::Nav(_) | GamepadMsg::StickZoom(_))
            | Message::PointerActivity | Message::WindowEvent(window::Event::Focused)) {
            self.last_interaction = Instant::now();
        }
        if net::offline() && matches!(&message, Message::StartStoreWebAuth(_) | Message::SubmitStoreAuth
            | Message::ConnectEpicLegendary | Message::OpenStoreAuthBrowser | Message::OpenStoreAuth(_)
            | Message::ConnectSteamBrowser | Message::RefreshFeedbackIssues
            | Message::RunAddOwnedCatalogSearch
            | Message::SyncGogLibrary | Message::SyncXboxLibrary | Message::CheckForUpdates
            | Message::StartAppUpdate | Message::OpenFeedbackUrl(_)
            | Message::ToggleFeedbackIssueState(..) | Message::OpenInstallConfirm(_)
            | Message::InstallPendingGameNow(_) | Message::RetryPendingLauncher(_)
            | Message::InstallSteamDesktop(_) | Message::ConfirmInstallGame) {
            self.show_toast(i18n::t(self.config.language, "Offline mode. Reopen Gameshelf online for this action.", "Offline. Riapri Gameshelf online per questa operazione."));
            return Task::none();
        }
        match message {
            Message::RendererReady { temporary_preference } => {
                idle::restore_adapter_preference(temporary_preference);
                if self.config.launch.steam_prewarm && !net::offline() {
                    let cfg = self.config.clone();
                    std::thread::spawn(move || platform::windows::prewarm_steam_silent(&cfg));
                }
                Task::none()
            }
            Message::PointerActivity => Task::none(),
            Message::ExportSummary=>support::export(support::summary(self)),
            Message::DiagnosticSaved(saved)=>{
                let lang=self.config.language;
                if let Some(ok)=saved{
                    self.show_toast(if ok { i18n::t(lang,"Diagnostic report saved locally.","Rapporto diagnostico salvato.") }
                    else {i18n::t(lang,"Cannot save. Choose a new file name.","Salvataggio non riuscito. Scegli un nuovo nome.")});
                }
                Task::none()
            }
            #[cfg(feature="developer")]
            Message::Tools(action)=>self.tools_update(action),
            Message::IntroTick(now) => {
                if !self.first_frame_logged {
                    self.first_frame_logged = true;
                    let ms = self.boot_started.elapsed().as_millis();
                    storage::log_line(&format!("First GPU frame rendered in {ms} ms"));
                }
                if self.config.launch.intro_ms == 0 {
                    self.intro_progress = 1.0;
                    self.intro_visible = false;
                    return Task::none();
                }
                let start = *self.intro_first_frame_at.get_or_insert(now);
                let elapsed = now.duration_since(start).as_millis() as f32;
                let target = self.config.launch.intro_ms as f32;
                self.intro_progress = (elapsed / target).clamp(0.0, 1.0);
                if elapsed >= target {
                    self.intro_visible = false;
                }
                Task::none()
            }
            Message::LaunchTick(_) => {
                self.launch_phase = (self.launch_phase + 0.022) % 1.0;
                Task::none()
            }
            Message::WindowResized(logical_size) => {
                let total = (self.os_scale_factor * self.ui_scale) as f32;
                let phys = iced::Size::new(
                    logical_size.width * total,
                    logical_size.height * total,
                );
                self.apply_physical_metrics(phys, self.os_scale_factor);
                sync_window_metrics_task()
            }
            Message::WindowMetricsSynced { os_logical, os_dpi } => {
                let phys = iced::Size::new(
                    os_logical.width * os_dpi,
                    os_logical.height * os_dpi,
                );
                self.apply_physical_metrics(phys, os_dpi as f64);
                Task::none()
            }
            Message::StatsPollTick => {
                if let Some(g) = self.active_details_or_current_game().cloned() {
                    if let Some(appid) = &g.appid {
                        if g.source == GameSource::Steam {
                            let mtime =
                                scanners::steam::local_stats_mtime(&self.config.steam, appid);
                            if mtime.is_some() && mtime != self.active_ach_stats_mtime {
                                self.active_ach_stats_mtime = mtime;
                                return self.load_achievements(g, true);
                            }
                        }
                    }
                    if matches!(self.active_modal, ActiveModal::NowPlaying)
                        && matches!(
                            g.source,
                            GameSource::Emulator | GameSource::Gog | GameSource::Xbox
                        )
                    {
                        let min_gap = Duration::from_secs(self.config.launch.ach_poll_secs.max(10));
                        let due = self
                            .last_non_steam_poll
                            .map(|t| t.elapsed() >= min_gap)
                            .unwrap_or(true);
                        if due {
                            self.last_non_steam_poll = Some(Instant::now());
                            return self.load_achievements(g, true);
                        }
                    }
                }
                Task::none()
            }
            Message::ClockTick => Task::none(),
            Message::AnimTick(now) => {
                let dt = now
                    .saturating_duration_since(self.anim_last_tick)
                    .as_secs_f32()
                    .clamp(0.001, 0.05);
                self.anim_last_tick = now;

                if self.config.appearance.reduced_motion {
                    self.carousel_visual_pos = self.selected_game_idx as f32;
                    self.carousel_anim_from = self.carousel_visual_pos;
                    self.carousel_anim_to = self.carousel_visual_pos;
                    self.carousel_anim_start = None;
                    self.bar_reveal_t = 1.0;
                    self.bar_anim_start = None;
                    self.backdrop_fade = 1.0;
                    self.prev_backdrop = None;
                    self.ach_filter_pos = match self.ach_filter {
                        AchFilter::All => 0.0,
                        AchFilter::Unlocked => 1.0,
                        AchFilter::Locked => 2.0,
                    };
                    self.ach_filter_start = None;
                    self.ach_focus_anim_y = self.ach_focus_idx as f32;
                    self.pill_ach_anim = if self.shelf_focus == ShelfFocus::Achievements { 1.0 } else { 0.0 };
                    self.pill_det_anim = if self.shelf_focus == ShelfFocus::Details { 1.0 } else { 0.0 };
                } else {
                    // Exact 270 ms cubic-bezier(0.2, 0.75, 0.2, 1.0) carousel glide
                    if let Some(start) = self.carousel_anim_start {
                        let p = (now.saturating_duration_since(start).as_secs_f32() / 0.27)
                            .clamp(0.0, 1.0);
                        let eased = cubic_bezier(0.2, 0.75, 0.2, 1.0, p);
                        self.carousel_visual_pos = self.carousel_anim_from
                            + (self.carousel_anim_to - self.carousel_anim_from) * eased;
                        if p >= 1.0 {
                            self.carousel_visual_pos = self.carousel_anim_to;
                            self.carousel_anim_start = None;
                        }
                    }

                    // A3 · PS5 Kinetic Cross-Scale (300 ms cubic-bezier(0.2, 0.85, 0.2, 1.0))
                    if let Some(start) = self.bar_anim_start {
                        let p = (now.saturating_duration_since(start).as_secs_f32() / 0.30)
                            .clamp(0.0, 1.0);
                        self.bar_reveal_t = cubic_bezier(0.2, 0.85, 0.2, 1.0, p);
                        if p >= 1.0 {
                            self.bar_reveal_t = 1.0;
                            self.bar_anim_start = None;
                        }
                    }

                    if self.backdrop_fade < 1.0 {
                        self.backdrop_fade = (self.backdrop_fade + dt / 0.42).min(1.0);
                        if self.backdrop_fade >= 0.998 {
                            self.backdrop_fade = 1.0;
                            self.prev_backdrop = None;
                        }
                    }

                    // Exact 240 ms cubic-bezier(0.2, 0.8, 0.2, 1.0) achievement filter capsule
                    if let Some(start) = self.ach_filter_start {
                        let p = (now.saturating_duration_since(start).as_secs_f32() / 0.24)
                            .clamp(0.0, 1.0);
                        let eased = cubic_bezier(0.2, 0.8, 0.2, 1.0, p);
                        self.ach_filter_pos =
                            self.ach_filter_from + (self.ach_filter_to - self.ach_filter_from) * eased;
                        if p >= 1.0 {
                            self.ach_filter_pos = self.ach_filter_to;
                            self.ach_filter_start = None;
                        }
                    }

                    // Exact ~180 ms gliding left achievement focus bar
                    let target_ach_y = self.ach_focus_idx as f32;
                    let ach_y_alpha = 1.0 - (-dt * 20.0).exp();
                    self.ach_focus_anim_y += (target_ach_y - self.ach_focus_anim_y) * ach_y_alpha;
                    if (self.ach_focus_anim_y - target_ach_y).abs() <= 0.004 {
                        self.ach_focus_anim_y = target_ach_y;
                    }

        let target_ach = if self.shelf_focus == ShelfFocus::Achievements { 1.0 } else { 0.0 };
                    let target_det = if self.shelf_focus == ShelfFocus::Details { 1.0 } else { 0.0 };
                    let pill_alpha = 1.0 - (-dt * 18.0).exp();
                    self.pill_ach_anim += (target_ach - self.pill_ach_anim) * pill_alpha;
                    self.pill_det_anim += (target_det - self.pill_det_anim) * pill_alpha;
                    if (self.pill_ach_anim - target_ach).abs() <= 0.008 {
                        self.pill_ach_anim = target_ach;
                    }
                    if (self.pill_det_anim - target_det).abs() <= 0.008 {
                        self.pill_det_anim = target_det;
                    }

                    let wave_visible = self.config.appearance.backdrop_mode != BackdropMode::Game
                        || self.backdrop.is_none()
                        || !self.settings_busy.is_empty()
                        || (self.config.appearance.show_clock
                            && self.config.appearance.clock_style == ClockStyle::AccentPulse);
                    if wave_visible {
                        self.wave_time = (self.wave_time + dt) % 6283.185;
                    }
                }

                self.settings_done
                    .retain(|_, (_, exp)| now < *exp);

                let peeking = self
                    .appearance_peek_until
                    .map(|u| now < u)
                    .unwrap_or(false);
                let target_peek = if peeking { 0.14 } else { 1.0 };
                let peek_speed = if peeking { 18.0 } else { 8.0 };
                let peek_alpha = 1.0 - (-dt * peek_speed).exp();
                self.appearance_peek_alpha +=
                    (target_peek - self.appearance_peek_alpha) * peek_alpha;
                if (self.appearance_peek_alpha - target_peek).abs() <= 0.005 {
                    self.appearance_peek_alpha = target_peek;
                    if !peeking {
                        self.appearance_peek_until = None;
                        self.active_appearance_control = None;
                    }
                }

                Task::none()
            }
            Message::ScanCompleted(res) => {
                self.failed_covers.clear();
                // A scan started before a description arrived can still return a blank.
                let known: HashMap<_, _> = self.games.iter().filter_map(|g| {
                    Some((&g.id, g.info.overview.as_ref().filter(|s| !s.trim().is_empty())?))
                }).collect();
                let mut scanned = res.games;
                for g in &mut scanned {
                    if g.info.overview.as_deref().is_none_or(|s| s.trim().is_empty()) {
                        g.info.overview = known.get(&g.id).map(|s| (*s).clone());
                    }
                }
                self.games = scanned;
                self.active_downloads.retain(|row| row.provider==provider_core::ProviderId::Epic || row.phase!="Handoff" || !self.games.iter().any(|g|g.installed && (g.id==row.library_id() || providers::application(g)==row.job().installation.application)));
                self.reconcile_epic_cards();
                self.detected_emulators = res.detected_emulators;
                self.refresh_store_sync_status();
                if self.settings_busy.remove(&SettingsActionId::RescanLibrary).is_some() {
                    let hidden = &self.config.ui.hidden;
                    let visible = self.games.iter().filter(|g| !hidden.contains(&g.id)).count();
                    let installed = self
                        .games
                        .iter()
                        .filter(|g| !hidden.contains(&g.id) && g.installed)
                        .count();
                    let uninstalled = visible.saturating_sub(installed);
                    let hidden_count = self.games.len().saturating_sub(visible);
                    let msg = match self.config.language {
                        Lang::En => format!("{visible} games total"),
                        Lang::It => format!("{visible} giochi totali"),
                    };
                    self.mark_action_done(SettingsActionId::RescanLibrary, msg);
                    let toast = match self.config.language {
                        Lang::En if hidden_count > 0 => format!(
                            "Library rescanned: {visible} visible ({installed} installed, {uninstalled} uninstalled, {hidden_count} hidden)"
                        ),
                        Lang::En => format!(
                            "Library rescanned: {visible} games ({installed} installed, {uninstalled} uninstalled)"
                        ),
                        Lang::It if hidden_count > 0 => format!(
                            "Libreria aggiornata: {visible} visibili ({installed} installati, {uninstalled} non installati, {hidden_count} nascosti)"
                        ),
                        Lang::It => format!(
                            "Libreria aggiornata: {visible} giochi ({installed} installati, {uninstalled} non installati)"
                        ),
                    };
                    self.show_toast(toast);
                }
                if self.selected_game_idx == 0
                    && self.boot_started.elapsed() < Duration::from_secs(5)
                {
                    let target_override = match self.config.ui.startup_shelf.as_str() {
                        "" | "last" => None,
                        "all" | "home" => Some("home".to_string()),
                        other => Some(other.to_string()),
                    };
                    self.rebuild_shelves_inner(false, target_override.as_deref());
                } else {
                    self.rebuild_shelves();
                }
                storage::log_line(&format!(
                    "Background scan completed: {} games, {} emulators",
                    self.games.len(),
                    self.detected_emulators.len()
                ));
                let cfg_steam = self.config.steam.clone();
                let games_snapshot = self.games.clone();
                let lang = self.config.language;
                let enrich_task = Task::perform(
                    async move {
                        scanners::steam::enrich_missing_steam_library(cfg_steam, games_snapshot, lang).await
                    },
                    Message::SteamEnrichCompleted,
                );
                let mut tasks = vec![self.warmup_visible_media_task(), enrich_task];
                if matches!(self.active_modal, ActiveModal::Search) {
                    tasks.push(self.warmup_search_covers_task());
                }
                if matches!(self.active_modal, ActiveModal::Studio(_)) {
                    tasks.push(self.sync_studio_preview_media_task());
                }
                Task::batch(tasks)
            }
            Message::SteamEnrichCompleted(enriched) => {
                let mut changed = false;
                for eg in enriched.into_iter().filter(|g| g.source == GameSource::Steam && g.installed) {
                    if let Some(local) = self.games.iter_mut().find(|g| g.id == eg.id && g.installed) {
                        changed |= merge_steam_details(local, eg);
                    }
                }
                if changed {
                    self.rebuild_shelves();
                    storage::save_fast_cache(&self.games);
                    let mut tasks = vec![self.warmup_visible_media_task()];
                    if matches!(self.active_modal, ActiveModal::Search) {
                        tasks.push(self.warmup_search_covers_task());
                    }
                    return Task::batch(tasks);
                }
                Task::none()
            }
            Message::CoverLoaded {
                game_id,
                desaturated,
                handle,
                cached_path,
            } => {
                self.loading_covers.remove(&(game_id.clone(), desaturated));
                self.failed_covers.remove(&(game_id.clone(), desaturated));
                self.cover_handles
                    .insert((game_id.clone(), desaturated), handle);
                if let Some(p) = cached_path {
                    let p_str = p.to_string_lossy().to_string();
                    for g in &mut self.games {
                        if g.id == game_id {
                            g.cover_path = Some(p_str.clone());
                        }
                    }
                    for sh in &mut self.shelves {
                        for g in &mut sh.games {
                            if g.id == game_id {
                                g.cover_path = Some(p_str.clone());
                            }
                        }
                    }
                    storage::save_fast_cache(&self.games);
                }
                Task::none()
            }
            Message::CoverLoadFailed {
                game_id,
                desaturated,
            } => {
                self.loading_covers.remove(&(game_id.clone(), desaturated));
                self.failed_covers.insert((game_id, desaturated));
                Task::none()
            }
            Message::BackdropLoaded { game_id, handle } => {
                self.loading_backdrop_for = None;
                // Only apply backdrop if this game is still the active Details or shelf selection
                if self
                    .active_details_or_current_game()
                    .map(|g| g.id.as_str())
                    != Some(game_id.as_str())
                {
                    return Task::none();
                }
                let changed = self
                    .backdrop
                    .as_ref()
                    .map(|(old_id, _)| old_id != &game_id)
                    .unwrap_or(true)
                    || handle.is_none();
                if changed {
                    self.prev_backdrop = self.backdrop.take();
                    self.backdrop_fade = if self.config.appearance.reduced_motion {
                        1.0
                    } else {
                        0.0
                    };
                    self.anim_last_tick = Instant::now();
                } else {
                    self.backdrop_fade = 1.0;
                    self.prev_backdrop = None;
                }
                self.backdrop = handle.map(|h| (game_id, h));
                Task::none()
            }
            Message::StudioPreviewBackdropLoaded { game_id, handle } => {
                self.loading_studio_preview_for = None;
                if self.studio_preview_game_id.as_deref() == Some(game_id.as_str()) {
                    self.studio_preview_backdrop = handle.map(|h| (game_id, h));
                }
                Task::none()
            }
            Message::HeroBannerLoaded { game_id, handle } => {
                self.loading_hero_for = None;
                self.hero_banner = Some((game_id, handle));
                Task::none()
            }
            Message::SynopsisLoaded {
                game_id,
                lang,
                text,
            } => {
                self.info_fetch_in_flight.remove(&Self::synopsis_request(&game_id, lang));
                if lang == self.config.language {
                    if let Some(desc) = text.filter(|d| !d.trim().is_empty()) {
                        for g in &mut self.games {
                            if g.id == game_id {
                                g.info.overview = Some(desc.clone());
                            }
                        }
                        for sh in &mut self.shelves {
                            for g in &mut sh.games {
                                if g.id == game_id {
                                    g.info.overview = Some(desc.clone());
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::AchievementsLoaded { game_id, request, preview, summary } => {
                if request != self.achievement_request
                    || !self.achievements_match(&game_id)
                {
                    return Task::none();
                }
                if !preview {
                    self.loading_achievements_for = None;
                }
                if preview {
                    if self.active_achievements.is_none() && summary.is_some() {
                        self.active_achievements = summary;
                        return self.load_visible_icons();
                    }
                    return Task::none();
                }
                let mut tasks = Vec::new();

                // Seed or detect newly unlocked achievements for live A1-2 + M3 overlay popups
                if let Some(ref sum) = summary {
                    let is_first = !self.seen_unlocked_achievements.contains_key(&game_id);
                    let seen = self
                        .seen_unlocked_achievements
                        .entry(game_id.clone())
                        .or_default();
                    if is_first {
                        for a in &sum.items {
                            if a.unlocked {
                                seen.insert(a.id.clone());
                            }
                        }
                    } else {
                        let new_unlocks: Vec<Achievement> = sum
                            .items
                            .iter()
                            .filter(|a| a.unlocked && seen.insert(a.id.clone()))
                            .cloned()
                            .collect();
                        if self.config.launch.ach_popups_enabled
                            && self.playing_game_id.as_deref() == Some(&game_id)
                            && !new_unlocks.is_empty()
                        {
                            let platform = self
                                .games
                                .iter()
                                .find(|g| g.id == game_id)
                                .map(|g| match g.source {
                                    GameSource::Steam => "STEAM",
                                    GameSource::Gog => "GOG",
                                    GameSource::Epic => "EPIC",
                                    GameSource::Xbox => "XBOX",
                                    GameSource::Emulator => "RETROACHIEVEMENTS",
                                    GameSource::Ubisoft => "UBISOFT",
                                    GameSource::Ea => "EA",
                                    GameSource::Minecraft => "MINECRAFT",
                                    GameSource::Rockstar => "ROCKSTAR",
                                    GameSource::BattleNet => "BATTLE.NET",
                                    GameSource::Riot => "RIOT",
                                    GameSource::HoyoPlay => "HOYOPLAY",
                                    GameSource::Itch => "ITCH",
                                    GameSource::Custom => "GAMESHELF",
                                })
                                .unwrap_or("STEAM")
                                .to_string();
                            let corner = self.config.launch.ach_popup_corner;
                            let lang = self.config.language;
                            let duration_ms = self.config.launch.ach_popup_duration_ms;
                            let glow = self.config.launch.ach_popup_glow;
                            let show_rarity = self.config.launch.ach_popup_show_rarity;
                            let show_desc = self.config.launch.ach_popup_show_desc;
                            let show_bar = self.config.launch.ach_popup_show_bar;
                            if self.config.launch.ach_popup_sound {
                                sound::play(
                                    UiSound::Achievement,
                                    self.config.audio.sound_enabled,
                                    self.config.audio.volume,
                                );
                            }
                            let unlocked_count = sum.unlocked;
                            let total_count = sum.total;
                            for a in new_unlocks {
                                let gid = game_id.clone();
                                let plat = platform.clone();
                                tasks.push(Task::perform(
                                    async move {
                                        let icon_rgba = if let Some(ref url) = a.icon_url {
                                            overlay::fetch_icon_rgba_for_popup(&gid, &a.id, url).await
                                        } else {
                                            overlay::load_cached_icon_rgba(&gid, &a.id)
                                        };
                                        overlay::show_achievement_popup(overlay::PopupRequest {
                                            title: a.name,
                                            description: a.description,
                                            platform: plat,
                                            rarity_pct: a.rarity_pct,
                                            unlocked_count,
                                            total_count,
                                            corner,
                                            lang,
                                            icon_rgba,
                                            duration_ms,
                                            glow,
                                            show_rarity,
                                            show_desc,
                                            show_bar,
                                        });
                                    },
                                    |_| Message::Noop,
                                ));
                            }
                        }
                    }
                }

                if self
                    .active_details_or_current_game()
                    .map(|g| g.id.as_str())
                    == Some(&game_id)
                {
                    if summary.as_ref().is_some_and(|s| s.total > 0)
                        || !self.active_achievements.as_ref().is_some_and(|s| s.total > 0)
                    {
                        self.active_achievements = summary;
                    }
                    tasks.push(self.load_visible_icons());
                }
                Task::batch(tasks)
            }
            Message::AchIconLoaded { key, handle } => {
                self.loading_ach_icons.remove(&key);
                if let Some(handle) = handle {
                    self.ach_icons.insert(key, handle);
                }
                Task::none()
            }

            Message::SelectShelf(idx) => {
                if idx < self.shelves.len() {
                    sound::play(
                        UiSound::Shelf,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                    self.active_shelf_idx = idx;
                    self.selected_game_idx = 0;
                    self.carousel_visual_pos = 0.0;
                    self.carousel_anim_from = 0.0;
                    self.carousel_anim_to = 0.0;
                    self.carousel_anim_start = None;
                    let now = Instant::now();
                    self.anim_last_tick = now;
                    self.bar_to_tools = false;
                    if self.config.appearance.reduced_motion {
                        self.bar_reveal_t = 1.0;
                        self.bar_anim_start = None;
                    } else {
                        self.bar_reveal_t = 0.0;
                        self.bar_anim_start = Some(now);
                    }
                    self.lib_pill_pos = idx as f32;
                    self.shelf_focus = ShelfFocus::Cover;
                    self.top_bar_focus = TopBarFocus::Library;
                    self.active_modal = ActiveModal::None;
                    self.active_achievements = None;
                    self.achievement_source = None;
                    self.hero_banner = None;
                    self.active_ach_stats_mtime = None;
                    if let Some(sh) = self.shelves.get(idx) {
                        self.config.ui.last_shelf = sh.id.clone();
                        if !sh.is_new_games {
                            self.sort_target_shelf_id = sh.id.clone();
                        }
                    }
                    return self.warmup_visible_media_task();
                }
                Task::none()
            }
            Message::SelectGame(idx) => {
                let len = self
                    .shelves
                    .get(self.active_shelf_idx)
                    .map(|s| s.games.len())
                    .unwrap_or(0);
                if len > 0 && idx < len {
                    sound::play(
                        UiSound::Move,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                    let prev_idx = self.selected_game_idx;
                    self.selected_game_idx = idx;
                    let now = Instant::now();
                    self.anim_last_tick = now;
                    if self.config.appearance.reduced_motion {
                        self.carousel_visual_pos = idx as f32;
                        self.carousel_anim_from = idx as f32;
                        self.carousel_anim_to = idx as f32;
                        self.carousel_anim_start = None;
                    } else {
                        let mut from = self.carousel_visual_pos;
                        if len > 2 && prev_idx.abs_diff(idx) > 1 {
                            if prev_idx + 1 == len && idx == 0 {
                                from -= len as f32;
                            } else if prev_idx == 0 && idx + 1 == len {
                                from += len as f32;
                            }
                        }
                        self.carousel_visual_pos = from;
                        self.carousel_anim_from = from;
                        self.carousel_anim_to = idx as f32;
                        self.carousel_anim_start = Some(now);
                    }
                    self.shelf_focus = ShelfFocus::Cover;
                    self.active_achievements = None;
                    self.achievement_source = None;
                    self.hero_banner = None;
                    self.active_ach_stats_mtime = None;
                    return self.warmup_visible_media_task();
                }
                Task::none()
            }
            Message::StepGame(delta) => {
                let len = self
                    .shelves
                    .get(self.active_shelf_idx)
                    .map(|s| s.games.len())
                    .unwrap_or(0);
                if len == 0 {
                    return Task::none();
                }
                let next = (self.selected_game_idx as isize + delta)
                    .clamp(0, len as isize - 1) as usize;
                if next != self.selected_game_idx {
                    return self.update(Message::SelectGame(next));
                }
                Task::none()
            }
            Message::ToggleTopBars => {
                sound::play(
                    UiSound::Shelf,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.toggle_top_bars_inner();
                Task::none()
            }
            Message::SelectTool(tab) => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let now = Instant::now();
                self.anim_last_tick = now;
                if matches!(self.active_modal, ActiveModal::Studio(_)) {
                    self.bar_reveal_t = 1.0;
                    self.bar_anim_start = None;
                } else {
                    self.bar_to_tools = true;
                    if self.config.appearance.reduced_motion {
                        self.bar_reveal_t = 1.0;
                        self.bar_anim_start = None;
                    } else {
                        self.bar_reveal_t = 0.0;
                        self.bar_anim_start = Some(now);
                    }
                }
                self.studio_pane = StudioPane::Categories;
                self.studio_item_idx = 0;
                self.studio_stage_idx = 0;
                self.studio_exit_focused = false;
                self.top_bar_focus = TopBarFocus::Tools;
                self.active_modal = ActiveModal::Studio(tab);
                self.sync_studio_preview_media_task()
            }
            Message::OpenSearch => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.top_bar_focus = TopBarFocus::Search;
                self.search_focus_idx = 0;
                self.active_modal = ActiveModal::Search;
                Task::batch([
                    iced::widget::scrollable::scroll_to(
                        self.search_scroll_id.clone(),
                        iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                    ),
                    self.warmup_search_covers_task(),
                ])
            }
            Message::LaunchSelected => {
                if !matches!(self.active_modal, ActiveModal::None)
                    || self.todo_notice.is_some()
                    || self.active_dialog.is_some()
                {
                    return Task::none();
                }
                let Some(game) = self.current_game_cloned() else {
                    return Task::none();
                };
                self.start_launch_game(game)
            }
            Message::LaunchGameById(id) => {
                if matches!(self.active_modal,ActiveModal::Downloads) && !self.games.iter().any(|g|g.id==id && g.installed) {
                    self.show_toast(i18n::t(self.config.language,"Refreshing library…","Aggiornamento libreria…"));
                    return self.update(Message::RescanLibrary)
                }
                let Some(game) = self.games.iter().find(|g| g.id == id).cloned() else {
                    return Task::none();
                };
                self.start_launch_game(game)
            }
            Message::DlcLoaded(id,lang,data) => {
                if lang==self.config.language {
                    if let (Some(game),Some(data))=(self.games.iter_mut().find(|g|g.id==id),data){
                        scanners::dlc::apply(game,&data);
                    }
                }
                Task::none()
            }
            Message::OpenDetails(tab) => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let Some(gid) = self.current_game().map(|g| g.id.clone()) else {
                    return Task::none();
                };
                self.open_details_for(gid, tab)
            }
            Message::CloseModal => {
                if matches!(self.active_modal, ActiveModal::Keyboard(_)) {
                    self.kb_buffer.clear();
                }
                self.held_nav_key = None;
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                match &self.active_modal {
                    ActiveModal::Keyboard(KeyboardTarget::Search) => {
                        self.kb_return_to_manage = false;
                        self.active_modal = ActiveModal::Search;
                        Task::none()
                    }
                    ActiveModal::Keyboard(KeyboardTarget::AddOwnedGameQuery) => {
                        self.kb_return_to_manage = false;
                        self.active_modal = ActiveModal::AddOwnedGame;
                        Task::none()
                    }
                    ActiveModal::Keyboard(KeyboardTarget::StoreAuthCode) => {
                        self.kb_return_to_manage = false;
                        self.active_modal = if self.store_auth_inline.is_some() {
                            ActiveModal::Studio(StudioTab::Settings)
                        } else {
                            ActiveModal::StoreAuth(self.store_auth_provider)
                        };
                        Task::none()
                    }
                    ActiveModal::Keyboard(KeyboardTarget::RenameGame(_)) => {
                        self.kb_return_to_manage = false;
                        self.active_modal = ActiveModal::Details(DetailsTab::Manage);
                        Task::none()
                    }
                    ActiveModal::Keyboard(KeyboardTarget::NewCategory)
                        if self.kb_return_to_manage =>
                    {
                        self.kb_return_to_manage = false;
                        self.active_modal = ActiveModal::Details(DetailsTab::Manage);
                        Task::none()
                    }
                    ActiveModal::Keyboard(_) if self.onboarding_open => {
                        self.kb_return_to_manage = false;
                        self.active_modal = ActiveModal::None;
                        Task::none()
                    }
                    ActiveModal::Keyboard(_) => {
                        self.kb_return_to_manage = false;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                        Task::none()
                    }
                    _ => {
                        let was_details = matches!(self.active_modal, ActiveModal::Details(_));
                        self.set_cover_crop_editing(false);
                        self.manage_sub = ManageSubView::Root;
                        self.manage_card_open = false;
                        self.manage_focus_idx = 0;
                        self.manage_hide_confirm = false;
                        self.manage_hide_confirm_idx = 0;
                        self.manage_cover_hovered = false;
                        self.manage_wp_hovered = false;
                        self.manage_thumb_hovered = None;
                        self.kb_return_to_manage = false;
                        self.studio_exit_focused = false;
                        self.details_game_id = None;
                        self.wp_discover_attempts = 0;
                        self.store_auth_inline = None;
                        self.active_modal = ActiveModal::None;
                        self.top_bar_focus = TopBarFocus::Library;
                        if was_details {
                            self.warmup_visible_media_task()
                        } else {
                            Task::none()
                        }
                    }
                }
            }
            Message::SwitchDetailsTab(tab) => {
                sound::play(
                    UiSound::Move,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.set_cover_crop_editing(false);
                self.manage_sub = ManageSubView::Root;
                self.manage_card_idx = 0;
                self.manage_card_open = false;
                self.manage_sub = ManageSubView::Root;
                self.manage_focus_idx = 0;
                self.manage_hide_confirm = false;
                self.manage_hide_confirm_idx = 0;
                self.manage_cover_hovered = false;
                self.manage_wp_hovered = false;
                self.manage_thumb_hovered = None;
                self.ach_sort_menu_open = false;
                self.ach_sort_focused = false;
                self.details_focus_idx = match tab {
                    DetailsTab::Info => 0,
                    DetailsTab::Achievements => 1,
                    DetailsTab::Manage => 2,
                };
                let mut hero_task = Task::none();
                if let Some(g) = self.details_game_cloned() {
                    self.wallpapers = media::list_wallpapers(&g.id);
                    if self
                        .hero_banner
                        .as_ref()
                        .map(|(id, _)| id != &g.id)
                        .unwrap_or(true)
                        && self.loading_hero_for.as_deref() != Some(&g.id)
                    {
                        self.loading_hero_for = Some(g.id.clone());
                        hero_task = spawn_hero_banner_load(g);
                    }
                }
                self.active_modal = ActiveModal::Details(tab);
                if let Some(game) = self.details_game_cloned() {
                    if tab==DetailsTab::Info {
                        hero_task=Task::batch([hero_task,scanners::dlc::detail_task(&game,self.config.language)]);
                    }
                    let missing = match tab {
                        DetailsTab::Info => game.info.overview.as_deref().is_none_or(|s| s.trim().is_empty()),
                        DetailsTab::Achievements => !self.achievements_match(&game.id)
                            || self.active_achievements.as_ref().is_none_or(|s| s.total == 0),
                        _ => false,
                    };
                    if missing {
                        return Task::batch([hero_task, self.load_game_data(game)]);
                    }
                }
                Task::batch([hero_task, self.load_visible_icons()])
            }
            Message::ToggleFavorite(gid) => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if let Some(pos) = self.config.ui.favorites.iter().position(|x| x == &gid) {
                    self.config.ui.favorites.remove(pos);
                } else {
                    self.config.ui.favorites.push(gid);
                }
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetAchFilter(f) => {
                self.ach_filter = f;
                self.ach_focus_idx = 0;
                self.ach_focus_anim_y = 0.0;
                let target = match f {
                    AchFilter::All => 0.0,
                    AchFilter::Unlocked => 1.0,
                    AchFilter::Locked => 2.0,
                };
                let now = Instant::now();
                self.anim_last_tick = now;
                if self.config.appearance.reduced_motion {
                    self.ach_filter_pos = target;
                    self.ach_filter_from = target;
                    self.ach_filter_to = target;
                    self.ach_filter_start = None;
                } else {
                    self.ach_filter_from = self.ach_filter_pos;
                    self.ach_filter_to = target;
                    self.ach_filter_start = Some(now);
                }
                iced::widget::scrollable::scroll_to(
                    self.ach_scroll_id.clone(),
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                )
            }
            Message::SetAchSort(s) => {
                self.ach_sort = s;
                self.ach_focus_idx = 0;
                self.ach_sort_menu_open = false;
                Task::none()
            }
            Message::ToggleAchSortMenu => {
                self.ach_sort_menu_open = !self.ach_sort_menu_open;
                if self.ach_sort_menu_open {
                    self.ach_sort_focused = true;
                    self.ach_sort_dropdown_idx = match self.ach_sort {
                        AchSort::UnlockedRarest => 0,
                        AchSort::Rarest => 1,
                        AchSort::MostCommon => 2,
                        AchSort::Name => 3,
                    };
                }
                Task::none()
            }
            Message::CycleAchSort => {
                self.ach_sort = match self.ach_sort {
                    AchSort::UnlockedRarest => AchSort::Rarest,
                    AchSort::Rarest => AchSort::MostCommon,
                    AchSort::MostCommon => AchSort::Name,
                    AchSort::Name => AchSort::UnlockedRarest,
                };
                self.ach_focus_idx = 0;
                Task::none()
            }
            Message::ShowTodoNotice(msg) => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let lang = self.config.language;
                self.open_dialog(AppDialog {
                    kind: DialogKind::Help,
                    eyebrow: i18n::t(lang, "HELP · ROADMAP", "AIUTO · IN ARRIVO").to_string(),
                    title: i18n::t(lang, "To Be Implemented", "Da implementare").to_string(),
                    lead: msg,
                    bullets: Vec::new(),
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: None,
                    extra_action: None,
                    primary_label: None,
                    primary_action: None,
                    cancel_label: i18n::t(lang, "Close", "Chiudi").to_string(),
                });
                Task::none()
            }
            Message::DismissTodoNotice => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.todo_notice = None;
                Task::none()
            }
            Message::DismissDialog => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.active_dialog = None;
                self.dialog_focus_idx = 0;
                Task::none()
            }
            Message::TriggerDialogPrimary => {
                let Some(dlg) = self.active_dialog.take() else {
                    return Task::none();
                };
                self.dialog_focus_idx = 0;
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let Some(action) = dlg.primary_action else {
                    return Task::none();
                };
                self.trigger_dialog_action(action)
            }
            Message::TriggerDialogExtra => {
                let Some(dlg) = self.active_dialog.take() else {
                    return Task::none();
                };
                self.dialog_focus_idx = 0;
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let Some(action) = dlg.extra_action else {
                    return Task::none();
                };
                self.trigger_dialog_action(action)
            }
            Message::OpenFeedbackDialog => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let lang = self.config.language;
                let screen = self.current_screen_label();
                self.open_dialog(AppDialog {
                    kind: DialogKind::Help,
                    eyebrow: i18n::t(lang, "FEEDBACK", "FEEDBACK").to_string(),
                    title: i18n::t(
                        lang,
                        "Send Feedback on GitHub",
                        "Invia Feedback su GitHub",
                    )
                    .to_string(),
                    lead: i18n::t(
                        lang,
                        "Opens a pre-filled GitHub Issue in your browser so you can report bugs or share ideas quickly.",
                        "Apre una Issue GitHub precompilata nel browser per segnalare bug o condividere idee.",
                    )
                    .to_string(),
                    bullets: vec![
                        (
                            i18n::t(lang, "Included automatically:", "Incluso in automatico:").to_string(),
                            match lang {
                                Lang::En => format!(
                                    "Version v{} and current screen ({screen}). No personal files or game paths are shared.",
                                    env!("CARGO_PKG_VERSION")
                                ),
                                Lang::It => format!(
                                    "Versione v{} e schermata corrente ({screen}). Nessun file personale viene inviato.",
                                    env!("CARGO_PKG_VERSION")
                                ),
                            },
                        ),
                    ],
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: Some(
                        i18n::t(lang, "Share Idea / Opinion", "Condividi Idea").to_string(),
                    ),
                    extra_action: Some(DialogAction::OpenFeedbackIssue(FeedbackKind::Idea)),
                    primary_label: Some(
                        i18n::t(lang, "Report a Bug", "Segnala un Bug").to_string(),
                    ),
                    primary_action: Some(DialogAction::OpenFeedbackIssue(FeedbackKind::Bug)),
                    cancel_label: i18n::t(lang, "Close", "Chiudi").to_string(),
                });
                Task::none()
            }
            Message::OpenOnboarding => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.active_modal = ActiveModal::None;
                self.onboarding_step = 0;
                self.onboarding_step2_focus = 0;
                self.onboarding_open = true;
                Task::none()
            }
            Message::OnboardingSetStep(step) => {
                sound::play(
                    UiSound::Move,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.onboarding_step = step.min(2);
                if self.onboarding_step == 1 {
                    self.onboarding_step2_focus = 0;
                }
                if self.onboarding_step == 2
                    && !self.pc_scan_running
                    && self.pc_scan_results.is_empty()
                {
                    return self.update(Message::StartPcScan);
                }
                Task::none()
            }
            Message::FocusOnboardingStep2(idx) => {
                self.onboarding_step2_focus = idx.min(5);
                Task::none()
            }
            Message::OnboardingSkip => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.onboarding_open = false;
                self.config.ui.onboarding_completed = true;
                self.config.ui.last_seen_version = updater::APP_VERSION.to_string();
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::OnboardingFinish => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let imported = self.import_selected_pc_scan_candidates();
                self.onboarding_open = false;
                self.config.ui.onboarding_completed = true;
                self.config.ui.last_seen_version = updater::APP_VERSION.to_string();
                let _ = storage::save_config(&self.config);
                self.show_toast(if imported > 0 {
                    match self.config.language {
                        Lang::En => format!("Imported {imported} item(s) — scanning library…"),
                        Lang::It => format!("Importati {imported} elementi — scansione libreria…"),
                    }
                } else {
                    i18n::t(
                        self.config.language,
                        "Setup saved — scanning your selected launchers…",
                        "Configurazione salvata — scansione launcher in corso…",
                    )
                    .to_string()
                });
                self.update(Message::RescanLibrary)
            }
            Message::BrowseSteamFolder => Task::perform(
                async {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .pick_folder()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .await
                },
                |r| Message::SteamFolderPicked(r.ok().flatten()),
            ),
            Message::SteamFolderPicked(path) => {
                if let Some(p) = path {
                    self.config.steam.path = p;
                    let _ = storage::save_config(&self.config);
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Steam folder updated",
                        "Cartella Steam aggiornata",
                    ));
                }
                Task::none()
            }
            Message::OpenManageCard(idx) => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.manage_card_idx = idx.min(3);
                self.manage_card_open = true;
                self.manage_sub = ManageSubView::Root;
                self.manage_focus_idx = 0;
                if let Some(g) = self.details_game() {
                    self.wallpapers = media::list_wallpapers(&g.id);
                }
                Task::none()
            }
            Message::CloseManageCard => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.set_cover_crop_editing(false);
                self.manage_card_open = false;
                self.manage_sub = ManageSubView::Root;
                self.manage_focus_idx = 0;
                self.manage_hide_confirm = false;
                self.manage_hide_confirm_idx = 0;
                self.manage_thumb_hovered = None;
                Task::none()
            }
            Message::SetManageSubView(sub) => {
                self.manage_sub = sub;
                self.manage_focus_idx = 0;
                if let Some(g) = self.details_game() {
                    self.wallpapers = media::list_wallpapers(&g.id);
                }
                Task::none()
            }
            Message::SelectWallpaper(key) => {
                if let Some(g) = self.details_game_cloned() {
                    if let Err(e) = media::select_wallpaper(&g.id, &key) {
                        self.show_toast(e);
                    } else {
                        self.wallpapers = media::list_wallpapers(&g.id);
                        self.backdrop = None;
                        self.hero_banner = None;
                        self.show_toast(i18n::t(
                            self.config.language,
                            "Wallpaper updated",
                            "Sfondo aggiornato",
                        ));
                        return Task::batch([
                            spawn_backdrop_load(g.clone()),
                            spawn_hero_banner_load(g),
                        ]);
                    }
                }
                Task::none()
            }
            Message::DiscoverWallpaper => {
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                if self.maybe_prompt_wallpaper_limit(&g, PendingWallpaperAdd::Discover) {
                    return Task::none();
                }
                self.start_discover_wallpaper()
            }
            Message::WallpaperDiscovered(gid, res) => {
                self.busy_banner = None;
                match res {
                    Ok(saved) => {
                        let mut task = Task::none();
                        let lang = self.config.language;
                        let res_lbl = self.config.wallpaper_search.min_resolution.short_label(lang);
                        if let Some(g) = self.games.iter().find(|g| g.id == gid).cloned() {
                            if self.details_game().map(|d| d.id.as_str()) == Some(gid.as_str()) {
                                self.wallpapers = media::list_wallpapers(&g.id);
                                if saved.used_fallback {
                                    let msg = match (lang, saved.became_active) {
                                        (Lang::En, true) => format!(
                                            "No {res_lbl} found — applied {}×{} fallback ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                        (Lang::En, false) => format!(
                                            "No {res_lbl} found — added {}×{} fallback ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                        (Lang::It, true) => format!(
                                            "Nessun {res_lbl} trovato — applicato ripiego {}×{} ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                        (Lang::It, false) => format!(
                                            "Nessun {res_lbl} trovato — aggiunto ripiego {}×{} ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                    };
                                    self.show_toast(msg);
                                } else if saved.became_active {
                                    self.show_toast(match lang {
                                        Lang::En => format!(
                                            "Applied {}×{} wallpaper ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                        Lang::It => format!(
                                            "Sfondo {}×{} applicato ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                    });
                                } else {
                                    self.show_toast(match lang {
                                        Lang::En => format!(
                                            "Added {}×{} wallpaper ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                        Lang::It => format!(
                                            "Sfondo {}×{} aggiunto ({})",
                                            saved.width, saved.height, saved.source_label
                                        ),
                                    });
                                }
                                if saved.became_active {
                                    self.backdrop = None;
                                    self.hero_banner = None;
                                    task = Task::batch([
                                        spawn_backdrop_load(g.clone()),
                                        spawn_hero_banner_load(g),
                                    ]);
                                }
                            }
                        }
                        if self.wp_discover_attempts >= 3 {
                            self.wp_discover_attempts = 0;
                            self.show_wallpaper_help_dialog(&gid, false);
                        }
                        return task;
                    }
                    Err(_) => {
                        self.wp_discover_attempts = 0;
                        self.show_wallpaper_help_dialog(&gid, true);
                    }
                }
                Task::none()
            }
            Message::ImportWallpaperDialog => {
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                if self.maybe_prompt_wallpaper_limit(&g, PendingWallpaperAdd::Import) {
                    return Task::none();
                }
                self.start_import_wallpaper_dialog()
            }
            Message::WallpaperImported(gid, res) => {
                match res {
                    Ok(saved) => {
                        if let Some(g) = self.games.iter().find(|g| g.id == gid).cloned() {
                            if self.details_game().map(|d| d.id.as_str()) == Some(gid.as_str()) {
                                self.wallpapers = media::list_wallpapers(&g.id);
                                if saved.became_active {
                                    self.backdrop = None;
                                    self.hero_banner = None;
                                    self.show_toast(i18n::t(
                                        self.config.language,
                                        "Wallpaper imported & applied",
                                        "Sfondo importato e applicato",
                                    ));
                                    return Task::batch([
                                        spawn_backdrop_load(g.clone()),
                                        spawn_hero_banner_load(g),
                                    ]);
                                } else {
                                    self.show_toast(i18n::t(
                                        self.config.language,
                                        "Wallpaper imported",
                                        "Sfondo importato",
                                    ));
                                }
                            }
                        }
                    }
                    Err(e) if !e.is_empty() => self.show_toast(e),
                    _ => {}
                }
                Task::none()
            }
            Message::ToggleKeepCurrentOnDelete(v) => {
                self.keep_current_on_delete = v;
                Task::none()
            }
            Message::ConfirmDeleteWallpapers => {
                if let Some(g) = self.details_game_cloned() {
                    let _ = media::delete_wallpapers(&g.id, self.keep_current_on_delete);
                    self.wallpapers = media::list_wallpapers(&g.id);
                    self.manage_sub = ManageSubView::Wallpapers;
                    if !self.keep_current_on_delete {
                        self.backdrop = None;
                        self.hero_banner = None;
                    }
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Wallpapers updated",
                        "Sfondi aggiornati",
                    ));
                    return Task::batch([
                        spawn_backdrop_load(g.clone()),
                        spawn_hero_banner_load(g),
                    ]);
                }
                Task::none()
            }
            Message::ManageCoverHover(v) => {
                self.manage_cover_hovered = v;
                Task::none()
            }
            Message::ManageWpHover(v) => {
                self.manage_wp_hovered = v;
                Task::none()
            }
            Message::ManageThumbHover(v) => {
                self.manage_thumb_hovered = v;
                Task::none()
            }
            Message::DeleteWallpaper(key) => {
                if let Some(g) = self.details_game_cloned() {
                    if let Err(e) = media::delete_single_wallpaper(&g.id, &key) {
                        self.show_toast(e);
                        return Task::none();
                    }
                    self.wallpapers = media::list_wallpapers(&g.id);
                    if self.manage_thumb_hovered.as_deref() == Some(key.as_str()) {
                        self.manage_thumb_hovered = None;
                    }
                    let max_idx = self.wallpapers.len() + 1;
                    self.manage_focus_idx = self.manage_focus_idx.min(max_idx);
                    self.backdrop = None;
                    self.hero_banner = None;
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Wallpaper removed",
                        "Sfondo rimosso",
                    ));
                    return Task::batch([
                        spawn_backdrop_load(g.clone()),
                        spawn_hero_banner_load(g),
                    ]);
                }
                Task::none()
            }
            Message::ImportCoverDialog => {
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                Task::perform(
                    tokio::task::spawn_blocking(move || {
                        let picked = rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                            .pick_file();
                        match picked {
                            Some(path) => media::import_custom_cover(&g.id, &path),
                            None => Err(String::new()),
                        }
                    }),
                    |r| match r {
                        Ok(res) => Message::CoverImported(res),
                        Err(e) => Message::CoverImported(Err(e.to_string())),
                    },
                )
            }
            Message::CoverImported(res) => {
                match res {
                    Ok(dest) => {
                        if let Some(g) = self.details_game_cloned() {
                            self.config.ui.custom_covers.insert(g.id.clone(), dest.clone());
                            let _ = storage::save_config(&self.config);
                            for item in &mut self.games {
                                if item.id == g.id {
                                    item.cover_path = Some(dest.clone());
                                }
                            }
                            self.cover_handles.remove(&(g.id.clone(), false));
                            self.cover_handles.remove(&(g.id.clone(), true));
                            self.failed_covers.remove(&(g.id.clone(), false));
                            self.failed_covers.remove(&(g.id.clone(), true));
                            self.rebuild_shelves();
                            self.show_toast(i18n::t(
                                self.config.language,
                                "Cover updated",
                                "Copertina aggiornata",
                            ));
                            let mut updated = g.clone();
                            updated.cover_path = Some(dest);
                            let framing = self
                                .config
                                .ui
                                .cover_frames
                                .get(&g.id)
                                .copied()
                                .unwrap_or_default();
                            return Task::batch([
                                spawn_cover_load(
                                    updated,
                                    self.config.appearance.aspect,
                                    self.config.appearance.radius as f32,
                                    framing,
                                    false,
                                ),
                                self.warmup_visible_media_task(),
                            ]);
                        }
                    }
                    Err(e) if !e.is_empty() => self.show_toast(e),
                    _ => {}
                }
                Task::none()
            }
            Message::DiscoverCover => {
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                if self.cover_searching {
                    return Task::none();
                }
                self.cover_searching = true;
                let sgdb_key = self.config.wallpaper_search.steamgriddb_api_key.clone();
                let aspect = self.config.appearance.aspect;
                let radius = self.config.appearance.radius as f32;
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                let gid = g.id.clone();
                let title = g.title.clone();
                let appid = g.appid.clone();
                let shelf_id = g.shelf_id.clone();
                Task::perform(
                    async move {
                        let res = media::find_next_cover_for_game(
                            &gid,
                            &title,
                            appid.as_deref(),
                            &shelf_id,
                            &sgdb_key,
                            true,
                            aspect,
                            radius,
                            framing,
                            false,
                        )
                        .await;
                        (gid, res)
                    },
                    |(gid, res)| Message::CoverDiscovered(gid, res),
                )
            }
            Message::CoverDiscovered(gid, res) => {
                self.cover_searching = false;
                if let Some((path, handle, src)) = res {
                    let p_str = path.to_string_lossy().to_string();
                    self.config.ui.custom_covers.remove(&gid);
                    let _ = storage::save_config(&self.config);
                    self.cover_handles.insert((gid.clone(), false), handle);
                    self.cover_handles.remove(&(gid.clone(), true));
                    self.loading_covers.remove(&(gid.clone(), false));
                    self.loading_covers.remove(&(gid.clone(), true));
                    self.failed_covers.remove(&(gid.clone(), false));
                    self.failed_covers.remove(&(gid.clone(), true));
                    for item in &mut self.games {
                        if item.id == gid {
                            item.cover_path = Some(p_str.clone());
                        }
                    }
                    self.rebuild_shelves();
                    storage::save_fast_cache(&self.games);
                    self.show_toast(match self.config.language {
                        Lang::En => format!("Cover updated ({src})"),
                        Lang::It => format!("Copertina aggiornata ({src})"),
                    });
                    return self.warmup_visible_media_task();
                } else {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "No better cover found",
                        "Nessuna copertina migliore trovata",
                    ));
                }
                Task::none()
            }
            Message::ClearAutoCoverCache => {
                let removed = media::clear_auto_cover_cache(&self.config.ui.custom_covers);
                self.cover_handles.clear();
                self.loading_covers.clear();
                self.failed_covers.clear();
                for g in &mut self.games {
                    if !self.config.ui.custom_covers.contains_key(&g.id)
                        && g.cover_path
                            .as_deref()
                            .is_some_and(|p| p.to_ascii_lowercase().contains("pc-covers"))
                    {
                        g.cover_path = None;
                    }
                }
                storage::save_fast_cache(&self.games);
                self.show_toast(match self.config.language {
                    Lang::En => format!("Cleared {removed} auto covers — rescanning…"),
                    Lang::It => format!("Rimosse {removed} copertine auto — aggiorno…"),
                });
                self.update(Message::RescanLibrary)
            }
            Message::ResetCustomCover => {
                if let Some(g) = self.details_game_cloned() {
                    if !self.config.ui.custom_covers.contains_key(&g.id) {
                        return Task::none();
                    }
                    self.config.ui.custom_covers.remove(&g.id);
                    let _ = storage::save_config(&self.config);
                    self.cover_handles.remove(&(g.id.clone(), false));
                    self.cover_handles.remove(&(g.id.clone(), true));
                    self.failed_covers.remove(&(g.id.clone(), false));
                    self.failed_covers.remove(&(g.id.clone(), true));
                    if self.manage_card_open && self.manage_card_idx == 0 {
                        self.manage_focus_idx = self.manage_focus_idx.min(3);
                    }
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Custom cover cleared (rescanning)",
                        "Copertina personalizzata rimossa",
                    ));
                    return self.update(Message::RescanLibrary);
                }
                Task::none()
            }
            Message::SetCoverFraming(mode) => {
                if let Some(g) = self.details_game_cloned() {
                    self.config.ui.cover_frames.insert(g.id.clone(), mode);
                    let _ = storage::save_config(&self.config);
                    self.loading_covers.remove(&(g.id.clone(), false));
                    self.loading_covers.remove(&(g.id.clone(), true));
                    self.loading_covers.insert((g.id.clone(), false));
                    return self.spawn_game_cover(g, mode, false, false);
                }
                Task::none()
            }
            Message::ToggleCoverCropEdit => {
                let next = !self.cover_crop_editing;
                self.set_cover_crop_editing(next);
                sound::play(
                    if next { UiSound::Confirm } else { UiSound::Back },
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                Task::none()
            }
            Message::AdjustCoverCrop { dz, dx, dy } => {
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                let mut crop = self
                    .config
                    .ui
                    .cover_crops
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                crop.zoom = (crop.zoom + dz).clamp(1.0, 2.5);
                crop.offset_x = (crop.offset_x + dx).clamp(-1.0, 1.0);
                crop.offset_y = (crop.offset_y + dy).clamp(-1.0, 1.0);
                let crop = crop.clamped();
                if crop.is_default() {
                    self.config.ui.cover_crops.remove(&g.id);
                } else {
                    self.config.ui.cover_crops.insert(g.id.clone(), crop);
                }
                let _ = storage::save_config(&self.config);
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                self.spawn_game_cover(g, framing, false, true)
            }
            Message::ResetCoverCrop => {
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                self.config.ui.cover_crops.remove(&g.id);
                let _ = storage::save_config(&self.config);
                let framing = self
                    .config
                    .ui
                    .cover_frames
                    .get(&g.id)
                    .copied()
                    .unwrap_or_default();
                self.spawn_game_cover(g, framing, false, false)
            }
            Message::OpenKeyboard(target) => {
                self.kb_buffer = match &target {
                    KeyboardTarget::Search => self.search_query.clone(),
                    KeyboardTarget::RenameGame(id) => self
                        .games
                        .iter()
                        .find(|g| &g.id == id)
                        .map(|g| g.title.clone())
                        .unwrap_or_default(),
                    KeyboardTarget::SteamApiKey => self.config.steam.web_api_key.clone(),
                    KeyboardTarget::SteamGridDbApiKey => {
                        self.config.wallpaper_search.steamgriddb_api_key.clone()
                    }
                    KeyboardTarget::CustomGameTitle => self.new_custom_title.clone(),
                    KeyboardTarget::CustomGameExe => self.new_custom_exe.clone(),
                    KeyboardTarget::CustomGameArgs => self.new_custom_args.clone(),
                    KeyboardTarget::NewCategory => String::new(),
                    KeyboardTarget::RenameCategory(cid) => self
                        .config
                        .ui
                        .categories
                        .iter()
                        .find(|c| &c.id == cid)
                        .map(|c| c.name.clone())
                        .unwrap_or_default(),
                    KeyboardTarget::GithubToken => self.config.ui.github_token.clone(),
                    KeyboardTarget::RetroAchUser => {
                        self.config.emulators.retroachievements_user.clone()
                    }
                    KeyboardTarget::RetroAchApiKey => {
                        self.config.emulators.retroachievements_api_key.clone()
                    }
                    KeyboardTarget::XboxOpenXblKey => self.config.stores.xbox_openxbl_key.clone(),
                    KeyboardTarget::AddOwnedGameQuery => self.add_owned_query.clone(),
                    KeyboardTarget::StoreAuthCode => self.store_auth_code.clone(),
                };
                self.kb_return_to_manage =
                    matches!(self.active_modal, ActiveModal::Details(DetailsTab::Manage));
                self.kb_row = 1;
                self.kb_col = 0;
                self.active_modal = ActiveModal::Keyboard(target);
                Task::none()
            }
            Message::OpenInstallFolder => {
                if let Some(g) = self.details_game().cloned() {
                    if let Some(dir) = g.install_dir.filter(|d| !d.trim().is_empty()) {
                        launcher::open_folder(&dir);
                    } else {
                        let lang = self.config.language;
                        self.open_dialog(AppDialog {
                            kind: DialogKind::Help,
                            eyebrow: i18n::t(lang, "HELP · FILES", "AIUTO · FILE").to_string(),
                            title: i18n::t(
                                lang,
                                "Game Not Installed Locally",
                                "Gioco Non Installato",
                            )
                            .to_string(),
                            lead: match lang {
                                Lang::En => format!("\"{}\" does not have a local install folder yet.", g.title),
                                Lang::It => format!("\"{}\" non ha ancora una cartella di installazione locale.", g.title),
                            },
                            bullets: vec![
                                (
                                    i18n::t(lang, "Owned library item:", "Titolo posseduto:").to_string(),
                                    i18n::t(
                                        lang,
                                        "Games shown in New Games are not downloaded on this PC yet.",
                                        "I giochi presenti in Nuovi giochi non sono ancora stati scaricati su questo PC.",
                                    )
                                    .to_string(),
                                ),
                                (
                                    i18n::t(lang, "Download via store:", "Scarica dallo store:").to_string(),
                                    i18n::t(
                                        lang,
                                        "Select the cover on the main shelf to start installing it from its store.",
                                        "Seleziona la copertina nello scaffale principale per avviare il download dallo store.",
                                    )
                                    .to_string(),
                                ),
                            ],
                            path_prefix: None,
                            path_segments: Vec::new(),
                            extra_label: None,
                            extra_action: None,
                            primary_label: None,
                            primary_action: None,
                            cancel_label: i18n::t(lang, "Close", "Chiudi").to_string(),
                        });
                    }
                }
                Task::none()
            }
            Message::BackupSavesNow => {
                if let Some(g) = self.details_game() {
                    match storage::backup_saves(g) {
                        Ok(_) => self.show_toast(i18n::t(
                            self.config.language,
                            "Save snapshot created",
                            "Snapshot salvataggi creato",
                        )),
                        Err(e) => self.show_toast(e),
                    }
                }
                Task::none()
            }
            Message::RequestHideGame => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.manage_hide_confirm = true;
                self.manage_hide_confirm_idx = 0;
                Task::none()
            }
            Message::CancelHideGame => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.manage_hide_confirm = false;
                self.manage_hide_confirm_idx = 0;
                Task::none()
            }
            Message::ConfirmHideGame => {
                self.manage_hide_confirm = false;
                self.manage_hide_confirm_idx = 0;
                if let Some(g) = self.details_game_cloned() {
                    return self.update(Message::ToggleHideGame(g.id));
                }
                Task::none()
            }
            Message::ToggleHideGame(gid) => {
                if let Some(pos) = self.config.ui.hidden.iter().position(|x| x == &gid) {
                    self.config.ui.hidden.remove(pos);
                } else {
                    self.config.ui.hidden.push(gid.clone());
                    self.set_cover_crop_editing(false);
                    self.manage_card_open = false;
                    self.manage_focus_idx = 0;
                    self.manage_hide_confirm = false;
                    self.manage_hide_confirm_idx = 0;
                    if self.details_game_id.as_deref() == Some(gid.as_str()) {
                        self.details_game_id = None;
                    }
                    self.active_modal = ActiveModal::None;
                }
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                self.warmup_visible_media_task()
            }

            // Studio
            Message::SwitchStudioTab(tab) => {
                sound::play(
                    UiSound::Move,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.active_modal = ActiveModal::Studio(tab);
                self.sync_studio_preview_media_task()
            }
            Message::SelectSettingsSection(sec) => {
                self.studio_exit_focused = false;
                self.store_auth_inline = None;
                self.studio_section = sec;
                self.studio_item_idx = 0;
                self.studio_stage_idx = 0;
                self.sync_studio_preview_media_task()
            }
            Message::SelectStudioItem(idx) => {
                let items = ui::studio::section_items(self.studio_section);
                let max = items.len().saturating_sub(1);
                self.store_auth_inline = None;
                self.studio_item_idx = idx.min(max);
                self.studio_stage_idx = 0;
                self.studio_pane = StudioPane::Items;
                if matches!(
                    items.get(self.studio_item_idx),
                    Some(ui::studio::StudioItem::FeedbackManager)
                ) && self.feedback_issues.is_empty()
                    && !self.feedback_loading
                {
                    return self.update(Message::RefreshFeedbackIssues);
                }
                Task::none()
            }
            Message::FocusStudioStage(idx) => {
                let item = ui::studio::selected_item(self);
                let max = ui::studio::stage_control_count(self, item).saturating_sub(1);
                self.studio_stage_idx = idx.min(max);
                self.studio_pane = StudioPane::Stage;
                Task::none()
            }
            Message::CycleClockMode(forward) => {
                let cur = if !self.config.appearance.show_clock {
                    0u8
                } else if !self.config.appearance.clock24 {
                    1u8
                } else {
                    2u8
                };
                let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                match next {
                    0 => self.config.appearance.show_clock = false,
                    1 => {
                        self.config.appearance.show_clock = true;
                        self.config.appearance.clock24 = false;
                    }
                    _ => {
                        self.config.appearance.show_clock = true;
                        self.config.appearance.clock24 = true;
                    }
                }
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetClockMode(show, c24) => {
                self.config.appearance.show_clock = show;
                self.config.appearance.clock24 = c24;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleClockSeconds(v) => {
                self.config.appearance.clock_show_seconds = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetClockDateMode(m) => {
                self.config.appearance.clock_date_mode = m;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetClockSize(sz) => {
                self.config.appearance.clock_size = sz;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetClockPosition(pos) => {
                self.config.appearance.clock_position = pos;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetClockStyle(st) => {
                self.config.appearance.clock_style = st;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetCoverSize(v) => {
                self.config.appearance.cover_size = v;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::CoverSize);
                Task::none()
            }
            Message::SetRadius(v) => {
                self.config.appearance.radius = v;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::Radius);
                self.refresh_visible_covers_in_place()
            }
            Message::SetAspect(v) => {
                self.config.appearance.aspect = v;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::Aspect);
                self.refresh_visible_covers_in_place()
            }
            Message::SetSpacing(v) => {
                self.config.appearance.spacing = v;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::Spacing);
                Task::none()
            }
            Message::SetFocusScale(v) => {
                self.config.appearance.focus_scale = v;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::FocusScale);
                Task::none()
            }
            Message::SetTitleScale(v) => {
                self.config.appearance.title_scale = v;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::TitleScale);
                Task::none()
            }
            Message::SetAccent(a) => {
                self.config.appearance.accent = a;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::Accent);
                Task::none()
            }
            Message::SetBackdropMode(b) => {
                self.config.appearance.backdrop_mode = b;
                let _ = storage::save_config(&self.config);
                self.trigger_appearance_peek(AppearanceControl::BackdropMode);
                Task::none()
            }
            Message::SetThemePreset(tp) => {
                self.config.appearance.theme_preset = tp;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetHomeStyle(h) => {
                self.config.appearance.home_style = h;
                Task::none()
            }
            Message::SetWallpaperMinRes(r) => {
                self.config.wallpaper_search.min_resolution = r;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetWallpaperAspect(a) => {
                self.config.wallpaper_search.aspect_ratio = a;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWallpaperLowerResFallback(v) => {
                self.config.wallpaper_search.allow_lower_res_fallback = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWallpaperSteamShots(v) => {
                self.config.wallpaper_search.include_steam_screenshots = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWallpaperOfficialArt(v) => {
                self.config.wallpaper_search.include_official_artwork = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWallpaperNonSteamSources(v) => {
                self.config.wallpaper_search.include_non_steam_sources = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWallpaperWebSearch(v) => {
                self.config.wallpaper_search.include_web_wallpaper_search = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::UnmuteWallpaperLimitGame(gid) => {
                self.config.ui.muted_wp_limit_games.retain(|id| id != &gid);
                self.wp_limit_reminded_games.remove(&gid);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::UnmuteWallpaperHelpGame(gid) => {
                self.config.ui.muted_wp_help_games.retain(|id| id != &gid);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWallpaperSkipSeen(v) => {
                self.config.wallpaper_search.skip_seen_urls = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ResetWallpaperReminders => {
                self.config.ui.muted_wp_limit_games.clear();
                self.config.ui.muted_wp_help_games.clear();
                self.wp_limit_reminded_games.clear();
                let _ = storage::save_config(&self.config);
                self.show_toast(i18n::t(
                    self.config.language,
                    "Wallpaper reminders reset for all games",
                    "Avvisi sfondi ripristinati per tutti i giochi",
                ));
                Task::none()
            }
            Message::ToggleReducedMotion(v) => {
                self.config.appearance.reduced_motion = v;
                if v {
                    self.carousel_visual_pos = self.selected_game_idx as f32;
                    self.bar_reveal_t = 1.0;
                    self.backdrop_fade = 1.0;
                    self.prev_backdrop = None;
                }
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleWrapAround(v) => {
                self.config.appearance.wrap_around = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleShowClock(v) => {
                self.config.appearance.show_clock = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleClock24(v) => {
                self.config.appearance.clock24 = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::RequestResetAppearance => {
                let lang = self.config.language;
                self.open_dialog(AppDialog {
                    kind: DialogKind::AmberWarning,
                    eyebrow: i18n::t(lang, "RESET TO DEFAULT", "RIPRISTINA PREDEFINITI").to_string(),
                    title: i18n::t(
                        lang,
                        "Reset Appearance to Defaults?",
                        "Ripristinare i valori predefiniti?",
                    )
                    .to_string(),
                    lead: i18n::t(
                        lang,
                        "All visual customizations in Appearance will revert to their original values:",
                        "Tutte le modifiche visive torneranno ai valori originali:",
                    )
                    .to_string(),
                    bullets: vec![
                        (
                            i18n::t(lang, "Reset:", "Azzeramento:").to_string(),
                            i18n::t(
                                lang,
                                "Cover size, corner radius, spacing, aspect ratio, accent preset, and theme backdrop.",
                                "Dimensione copertine, arrotondamento, spaziatura, proporzioni, colore d'accento e sfondo.",
                            )
                            .to_string(),
                        ),
                        (
                            i18n::t(lang, "Preserved:", "Mantenuto:").to_string(),
                            i18n::t(
                                lang,
                                "Your game library, custom covers, custom wallpapers, categories, and playtime stay untouched.",
                                "Libreria giochi, copertine, sfondi personalizzati, categorie e ore di gioco restano intatti.",
                            )
                            .to_string(),
                        ),
                    ],
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(
                        i18n::t(lang, "Reset", "Ripristina").to_string(),
                    ),
                    primary_action: Some(DialogAction::ConfirmResetAppearance),
                    cancel_label: i18n::t(lang, "Cancel", "Annulla").to_string(),
                });
                Task::none()
            }
            Message::RequestScopedReset(scope) => {
                let lang = self.config.language;
                let (title, bullet_what) = match scope {
                    AppearanceResetScope::CoverSize => (
                        i18n::t(lang, "Reset Cover Size?", "Ripristinare dimensione copertine?"),
                        i18n::t(
                            lang,
                            "Sets Cover Scale back to 108%.",
                            "Riporta la scala delle copertine al valore predefinito (108%).",
                        ),
                    ),
                    AppearanceResetScope::CornerRadius => (
                        i18n::t(lang, "Reset Corner Roundness?", "Ripristinare angoli schede?"),
                        i18n::t(
                            lang,
                            "Sets Corner Radius back to 16 px.",
                            "Riporta l'arrotondamento degli angoli a 16 px.",
                        ),
                    ),
                    AppearanceResetScope::CardSpacing => (
                        i18n::t(lang, "Reset Cover Spacing?", "Ripristinare spazio tra schede?"),
                        i18n::t(
                            lang,
                            "Sets Space Between Covers back to 34 px.",
                            "Riporta lo spazio tra le copertine a 34 px.",
                        ),
                    ),
                    AppearanceResetScope::SelectedPopOut => (
                        i18n::t(
                            lang,
                            "Reset Center Pop-Out?",
                            "Ripristinare ingrandimento al centro?",
                        ),
                        i18n::t(
                            lang,
                            "Sets Selected Cover Pop-Out back to 120%.",
                            "Riporta l'ingrandimento della copertina centrale a 120%.",
                        ),
                    ),
                    AppearanceResetScope::CoverShapeAndTitles => (
                        i18n::t(
                            lang,
                            "Reset Proportions & Title Size?",
                            "Ripristinare proporzioni e titoli?",
                        ),
                        i18n::t(
                            lang,
                            "Sets Cover Proportions back to 67% and Game Title Size back to 100%.",
                            "Riporta le proporzioni al 67% e la grandezza dei titoli al 100%.",
                        ),
                    ),
                    AppearanceResetScope::AccentColor => (
                        i18n::t(
                            lang,
                            "Reset Highlight Color?",
                            "Ripristinare colore d'accento?",
                        ),
                        i18n::t(
                            lang,
                            "Sets Highlight Color back to Lavender.",
                            "Riporta il colore d'accento a Lavanda.",
                        ),
                    ),
                    AppearanceResetScope::BackgroundStyle => (
                        i18n::t(
                            lang,
                            "Reset Shelf Background?",
                            "Ripristinare sfondo dello scaffale?",
                        ),
                        i18n::t(
                            lang,
                            "Sets Shelf Background back to Selected game.",
                            "Riporta lo sfondo su Sfondo del gioco.",
                        ),
                    ),
                    AppearanceResetScope::DisplayAndAnimations => (
                        i18n::t(
                            lang,
                            "Reset Screen & Animations?",
                            "Ripristinare schermo e animazioni?",
                        ),
                        i18n::t(
                            lang,
                            "Sets Start in Fullscreen back to Off and re-enables smooth animations.",
                            "Riporta Schermo intero su Disattivo e riattiva le animazioni fluide.",
                        ),
                    ),
                    AppearanceResetScope::ClockTimeFormat => (
                        i18n::t(
                            lang,
                            "Reset Clock Visibility & Format?",
                            "Ripristinare formato orologio?",
                        ),
                        i18n::t(
                            lang,
                            "Resets clock visibility to Off in 24-hour format without seconds.",
                            "Ripristina l'orologio spento in formato 24 ore senza secondi.",
                        ),
                    ),
                    AppearanceResetScope::ClockDateAndStyle => (
                        i18n::t(lang, "Reset Date & Clock Style?", "Ripristinare data e stile?"),
                        i18n::t(
                            lang,
                            "Hides the date and sets Clock Style back to Translucent Pill.",
                            "Nasconde la data e imposta lo stile Pillola traslucida.",
                        ),
                    ),
                    AppearanceResetScope::ClockSizeAndPosition => (
                        i18n::t(
                            lang,
                            "Reset Clock Size & Position?",
                            "Ripristinare grandezza e posizione?",
                        ),
                        i18n::t(
                            lang,
                            "Sets Clock Size to Medium in the Top Right corner.",
                            "Riporta la grandezza su Medio nell'angolo in alto a destra.",
                        ),
                    ),
                };
                self.open_dialog(AppDialog {
                    kind: DialogKind::AmberWarning,
                    eyebrow: i18n::t(lang, "RESET OPTION", "RIPRISTINO").to_string(),
                    title: title.to_string(),
                    lead: i18n::t(
                        lang,
                        "Only this setting will return to its default value:",
                        "Torneranno ai valori predefiniti solo le opzioni di questa schermata:",
                    )
                    .to_string(),
                    bullets: vec![
                        (
                            i18n::t(lang, "Restored:", "Valori predefiniti:").to_string(),
                            bullet_what.to_string(),
                        ),
                        (
                            i18n::t(lang, "Unchanged:", "Non modificato:").to_string(),
                            i18n::t(
                                lang,
                                "All other visual settings, games, covers, and wallpapers remain untouched.",
                                "Tutte le altre impostazioni visive, i giochi, le copertine e gli sfondi restano intatti.",
                            )
                            .to_string(),
                        ),
                    ],
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(i18n::t(lang, "Reset", "Ripristina").to_string()),
                    primary_action: Some(DialogAction::ConfirmScopedAppearanceReset(scope)),
                    cancel_label: i18n::t(lang, "Cancel", "Annulla").to_string(),
                });
                Task::none()
            }
            Message::ApplyScopedReset(scope) => {
                let dap = AppearanceConfig::default();
                let ddisp = DisplayConfig::default();
                let mut clear_covers = false;
                match scope {
                    AppearanceResetScope::CoverSize => {
                        self.config.appearance.cover_size = dap.cover_size;
                    }
                    AppearanceResetScope::CornerRadius => {
                        self.config.appearance.radius = dap.radius;
                        clear_covers = true;
                    }
                    AppearanceResetScope::CardSpacing => {
                        self.config.appearance.spacing = dap.spacing;
                    }
                    AppearanceResetScope::SelectedPopOut => {
                        self.config.appearance.focus_scale = dap.focus_scale;
                    }
                    AppearanceResetScope::CoverShapeAndTitles => {
                        self.config.appearance.aspect = dap.aspect;
                        self.config.appearance.title_scale = dap.title_scale;
                        clear_covers = true;
                    }
                    AppearanceResetScope::AccentColor => {
                        self.config.appearance.accent = dap.accent;
                    }
                    AppearanceResetScope::BackgroundStyle => {
                        self.config.appearance.backdrop_mode = dap.backdrop_mode;
                    }
                    AppearanceResetScope::DisplayAndAnimations => {
                        self.config.display.start_fullscreen = ddisp.start_fullscreen;
                        self.config.appearance.reduced_motion = dap.reduced_motion;
                    }
                    AppearanceResetScope::ClockTimeFormat => {
                        self.config.appearance.show_clock = dap.show_clock;
                        self.config.appearance.clock24 = dap.clock24;
                        self.config.appearance.clock_show_seconds = dap.clock_show_seconds;
                    }
                    AppearanceResetScope::ClockDateAndStyle => {
                        self.config.appearance.clock_date_mode = dap.clock_date_mode;
                        self.config.appearance.clock_style = dap.clock_style;
                    }
                    AppearanceResetScope::ClockSizeAndPosition => {
                        self.config.appearance.clock_size = dap.clock_size;
                        self.config.appearance.clock_position = dap.clock_position;
                    }
                }
                let _ = storage::save_config(&self.config);
                self.show_toast(i18n::t(
                    self.config.language,
                    "Option reset to default",
                    "Impostazione ripristinata ai valori predefiniti",
                ));
                if clear_covers {
                    self.refresh_visible_covers_in_place()
                } else {
                    Task::none()
                }
            }
            Message::CycleStudioPreviewGame(_) => Task::none(),
            Message::ResetAppearance => {
                self.config.appearance = AppearanceConfig::default();
                let _ = storage::save_config(&self.config);
                self.appearance_peek_alpha = 1.0;
                self.appearance_peek_until = None;
                self.active_appearance_control = None;
                self.cover_handles.clear();
                self.loading_covers.clear();
                self.show_toast(i18n::t(
                    self.config.language,
                    "Appearance reset",
                    "Aspetto ripristinato",
                ));
                self.warmup_visible_media_task()
            }
            Message::SaveConfigNow => {
                let _ = storage::save_config(&self.config);
                self.active_modal = ActiveModal::None;
                self.top_bar_focus = TopBarFocus::Library;
                self.appearance_peek_alpha = 1.0;
                self.appearance_peek_until = None;
                self.active_appearance_control = None;
                self.show_toast(i18n::t(
                    self.config.language,
                    "Settings saved",
                    "Impostazioni salvate",
                ));
                Task::none()
            }
            Message::SetSortTargetShelf(sid) => {
                self.sort_target_shelf_id = sid;
                Task::none()
            }
            Message::SetShelfSort(sort) => {
                self.config
                    .ui
                    .sorts
                    .insert(self.sort_target_shelf_id.clone(), sort);
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                self.warmup_visible_media_task()
            }
            Message::SetShelfFilter(filter) => {
                self.config
                    .ui
                    .filters
                    .insert(self.sort_target_shelf_id.clone(), filter);
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                self.warmup_visible_media_task()
            }
            Message::SetLanguage(lang) => {
                self.config.language = lang;
                let _ = storage::save_config(&self.config);
                // Re-load publisher texts & achievements for selected language
                return Task::batch([
                    self.update(Message::RescanLibrary),
                    self.warmup_visible_media_task(),
                ]);
            }
            Message::ToggleSteam(v) => {
                self.config.steam.enabled = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleEpic(v) => {
                self.config.stores.epic = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleGog(v) => {
                self.config.stores.gog = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleUbisoft(v) => {
                self.config.stores.ubisoft = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleEa(v) => {
                self.config.stores.ea = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleXbox(v) => {
                self.config.stores.xbox = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleStore(src, v) => {
                match src {
                    GameSource::Minecraft => self.config.stores.minecraft = v,
                    GameSource::Rockstar => self.config.stores.rockstar = v,
                    GameSource::BattleNet => self.config.stores.battlenet = v,
                    GameSource::Riot => self.config.stores.riot = v,
                    GameSource::HoyoPlay => self.config.stores.hoyoplay = v,
                    GameSource::Itch => self.config.stores.itch = v,
                    GameSource::Epic => self.config.stores.epic = v,
                    GameSource::Gog => self.config.stores.gog = v,
                    GameSource::Ubisoft => self.config.stores.ubisoft = v,
                    GameSource::Ea => self.config.stores.ea = v,
                    GameSource::Xbox => self.config.stores.xbox = v,
                    GameSource::Steam => self.config.steam.enabled = v,
                    GameSource::Custom | GameSource::Emulator => {}
                }
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ToggleAutoEmulators(v) => {
                self.config.emulators.auto_detect = v;
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::ConnectSteamBrowser => {
                self.update(Message::OpenStoreAuth(StoreAuthProvider::Steam))
            }
            Message::SteamConnectFinished(res) => {
                self.settings_busy.remove(&SettingsActionId::ConnectSteam);
                match res {
                    Ok(cnt) => {
                        self.steam_owned_count = cnt;
                        self.mark_action_done(
                            SettingsActionId::ConnectSteam,
                            i18n::t(self.config.language, "Browser opened", "Browser aperto"),
                        );
                        self.show_toast(i18n::t(
                            self.config.language,
                            "Steam browser opened",
                            "Browser Steam aperto",
                        ));
                    }
                    Err(e) => self.show_toast(e),
                }
                Task::none()
            }
            Message::ConnectEpicLegendary => {
                if scanners::stores::is_epic_session_saved() {
                    self.mark_action_busy(SettingsActionId::ConnectEpic);
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Syncing Epic library…",
                        "Sincronizzazione libreria Epic…",
                    ));
                    Task::perform(
                        async { scanners::stores::connect_epic_legendary(None).await },
                        Message::EpicConnectFinished,
                    )
                } else {
                    self.update(Message::OpenStoreAuth(StoreAuthProvider::Epic))
                }
            }
            Message::EpicConnectFinished(res) => {
                self.settings_busy.remove(&SettingsActionId::ConnectEpic);
                self.store_auth_busy = false;
                match res {
                    Ok(cnt) => {
                        if !self.config.stores.epic {
                            self.config.stores.epic = true;
                            let _ = storage::save_config(&self.config);
                        }
                        self.refresh_store_sync_status();
                        let ui_active = matches!(
                            self.active_modal,
                            ActiveModal::StoreAuth(StoreAuthProvider::Epic)
                        ) || self.store_auth_inline == Some(StoreAuthProvider::Epic);
                        if ui_active {
                            self.store_auth_phase = StoreAuthPhase::Done { count: cnt };
                            self.store_auth_focus = 0;
                        }
                        self.store_auth_code.clear();
                        self.store_auth_error = None;
                        self.store_auth_show_manual = false;
                        let done_msg = match self.config.language {
                            Lang::En => format!("Synced {cnt} Epic"),
                            Lang::It => format!("Epic · {cnt} giochi"),
                        };
                        self.mark_action_done(SettingsActionId::ConnectEpic, done_msg);
                        self.show_toast(format!(
                            "{}: {cnt}",
                            i18n::t(
                                self.config.language,
                                "Epic titles synced",
                                "Titoli Epic sincronizzati"
                            )
                        ));
                        self.update(Message::RescanLibrary)
                    }
                    Err(e) => {
                        if let Some(msg) = e.strip_prefix("AUTH_REQUIRED:") {
                            let clean = msg.trim().to_string();
                            self.store_auth_provider = StoreAuthProvider::Epic;
                            self.store_auth_phase = StoreAuthPhase::Error(clean.clone());
                            self.store_auth_error = Some(clean.clone());
                            self.store_auth_focus = 0;
                            if !self.onboarding_open && matches!(self.active_modal, ActiveModal::Studio(_)) {
                                self.store_auth_inline = Some(StoreAuthProvider::Epic);
                            } else {
                                self.active_modal = ActiveModal::StoreAuth(StoreAuthProvider::Epic);
                            }
                            self.show_toast(clean);
                        } else {
                            if matches!(
                                self.active_modal,
                                ActiveModal::StoreAuth(StoreAuthProvider::Epic)
                            ) || self.store_auth_inline == Some(StoreAuthProvider::Epic)
                            {
                                self.store_auth_phase = StoreAuthPhase::Error(e.clone());
                                self.store_auth_error = Some(e.clone());
                                self.store_auth_focus = 0;
                            }
                            self.show_toast(e);
                        }
                        Task::none()
                    }
                }
            }
            Message::OpenStoreAuth(provider) => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let already_linked = match provider {
                    StoreAuthProvider::Epic => self.epic_connected,
                    StoreAuthProvider::Gog => self.gog_connected,
                    StoreAuthProvider::Steam => self.steam_owned_count > 0,
                };
                if already_linked {
                    self.store_auth_provider = provider;
                    self.store_auth_phase = StoreAuthPhase::AccountMenu;
                    self.store_auth_code.clear();
                    self.store_auth_error = None;
                    self.store_auth_busy = false;
                    self.store_auth_show_manual = false;
                    self.store_auth_focus = 0;
                    if !self.onboarding_open && matches!(self.active_modal, ActiveModal::Studio(_)) {
                        self.store_auth_inline = Some(provider);
                    } else {
                        self.store_auth_inline = None;
                        self.active_modal = ActiveModal::StoreAuth(provider);
                    }
                    Task::none()
                } else {
                    self.update(Message::StartStoreWebAuth(provider))
                }
            }
            Message::StartStoreWebAuth(provider) => {
                if let Some(prev) = self.store_auth_cancel.take() {
                    prev.store(true, Ordering::SeqCst);
                }
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.store_auth_cancel = Some(cancel.clone());
                self.store_auth_provider = provider;
                self.store_auth_phase = StoreAuthPhase::SigningIn;
                self.store_auth_code.clear();
                self.store_auth_error = None;
                self.store_auth_busy = false;
                self.store_auth_show_manual = false;
                self.store_auth_focus = 0;
                self.launch_phase = 0.0;
                if !self.onboarding_open && matches!(self.active_modal, ActiveModal::Studio(_)) {
                    self.store_auth_inline = Some(provider);
                } else {
                    self.store_auth_inline = None;
                    self.active_modal = ActiveModal::StoreAuth(provider);
                }
                Task::perform(
                    async move {
                        scanners::store_auth::capture_store_auth_code(provider, cancel).await
                    },
                    move |res| Message::StoreWebAuthCodeCaptured(provider, res),
                )
            }
            Message::StoreWebAuthCodeCaptured(provider, res) => {
                self.store_auth_cancel = None;
                let ui_active = matches!(self.active_modal, ActiveModal::StoreAuth(p) if p == provider)
                    || self.store_auth_inline == Some(provider);
                if !ui_active {
                    return Task::none();
                }
                match res {
                    Ok(code) => {
                        self.store_auth_phase = StoreAuthPhase::Syncing;
                        self.store_auth_busy = true;
                        self.store_auth_error = None;
                        match provider {
                            StoreAuthProvider::Epic => {
                                self.mark_action_busy(SettingsActionId::ConnectEpic);
                                Task::perform(
                                    async move {
                                        scanners::stores::connect_epic_legendary(Some(code)).await
                                    },
                                    Message::EpicConnectFinished,
                                )
                            }
                            StoreAuthProvider::Gog => {
                                self.mark_action_busy(SettingsActionId::ConnectGog);
                                Task::perform(
                                    async move {
                                        scanners::stores::connect_gog_library(Some(code)).await
                                    },
                                    Message::GogConnectFinished,
                                )
                            }
                            StoreAuthProvider::Steam => {
                                match scanners::stores::save_steam_web_owned_snapshot(&code) {
                                    Ok((count, api_key_opt)) => {
                                        if let Some(k) = api_key_opt {
                                            self.config.steam.web_api_key = k;
                                            let _ = storage::save_config(&self.config);
                                        }
                                        self.refresh_store_sync_status();
                                        self.store_auth_phase = StoreAuthPhase::Done {
                                            count: if count > 0 { count } else { self.steam_owned_count },
                                        };
                                        self.store_auth_busy = false;
                                        self.show_toast(format!(
                                            "{}: {count}",
                                            i18n::t(
                                                self.config.language,
                                                "Steam account linked",
                                                "Account Steam collegato",
                                            )
                                        ));
                                        self.update(Message::RescanLibrary)
                                    }
                                    Err(e) => {
                                        self.store_auth_busy = false;
                                        self.store_auth_phase = StoreAuthPhase::Error(e);
                                        self.store_auth_focus = 0;
                                        Task::none()
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        if e == "CANCELLED" {
                            return self.update(Message::CloseStoreAuth);
                        }
                        let clean = e.strip_prefix("CANCELLED:").unwrap_or(&e).trim().to_string();
                        self.store_auth_phase = StoreAuthPhase::Error(clean);
                        self.store_auth_focus = 0;
                        Task::none()
                    }
                }
            }
            Message::ToggleStoreAuthManualFallback => {
                self.store_auth_show_manual = !self.store_auth_show_manual;
                Task::none()
            }
            Message::UnlinkStoreAccount(provider) => {
                self.store_auth_code.clear();
                if let Some(cancel) = self.store_auth_cancel.take() {
                    cancel.store(true, Ordering::SeqCst);
                }
                let removed = scanners::stores::unlink_store_account(provider);
                let cleared = if provider == StoreAuthProvider::Steam {
                    self.config.steam.web_api_key.clear();
                    storage::save_config(&self.config)
                } else { Ok(()) };
                self.refresh_store_sync_status();
                if removed.is_err() || cleared.is_err() {
                    self.show_toast(i18n::t(self.config.language, "Some local account data could not be removed.", "Alcuni dati locali dell'account non sono stati rimossi."));
                    return Task::none();
                }
                self.store_auth_busy = false;
                self.store_auth_error = None;
                self.store_auth_inline = None;
                if matches!(self.active_modal, ActiveModal::StoreAuth(_)) {
                    self.active_modal = if self.onboarding_open {
                        ActiveModal::None
                    } else {
                        ActiveModal::Studio(StudioTab::Settings)
                    };
                }
                self.show_toast(i18n::t(
                    self.config.language,
                    "Account disconnected",
                    "Account scollegato",
                ));
                self.update(Message::RescanLibrary)
            }
            Message::CloseStoreAuth => {
                self.store_auth_code.clear();
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if let Some(cancel) = self.store_auth_cancel.take() {
                    cancel.store(true, Ordering::SeqCst);
                }
                self.store_auth_error = None;
                self.store_auth_busy = false;
                self.store_auth_show_manual = false;
                self.store_auth_inline = None;
                if matches!(self.active_modal, ActiveModal::StoreAuth(_)) {
                    self.active_modal = if self.onboarding_open {
                        ActiveModal::None
                    } else {
                        ActiveModal::Studio(StudioTab::Settings)
                    };
                }
                Task::none()
            }
            Message::OpenStoreAuthBrowser => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let url = match self.store_auth_provider {
                    StoreAuthProvider::Epic => scanners::stores::EPIC_LOGIN_URL,
                    StoreAuthProvider::Gog => scanners::stores::GOG_LOGIN_URL,
                    StoreAuthProvider::Steam => scanners::stores::STEAM_LOGIN_URL,
                };
                launcher::open_url(url);
                self.store_auth_focus = 3;
                self.show_toast(i18n::t(
                    self.config.language,
                    "Browser opened — sign in and enter the code below.",
                    "Browser aperto — accedi e inserisci il codice qui sotto.",
                ));
                Task::none()
            }
            Message::StoreAuthCodeChanged(code) => {
                self.store_auth_code = code;
                self.store_auth_error = None;
                if !self.store_auth_code.trim().is_empty() {
                    self.store_auth_focus = 4;
                }
                Task::none()
            }
            Message::SubmitStoreAuth => {
                if self.store_auth_busy {
                    return Task::none();
                }
                let raw = std::mem::take(&mut self.store_auth_code).trim().to_string();
                if raw.is_empty() {
                    self.store_auth_error = Some(
                        i18n::t(
                            self.config.language,
                            "Enter the authorization code or redirect link first.",
                            "Inserisci prima il codice o il link di ritorno.",
                        )
                        .to_string(),
                    );
                    return Task::none();
                }
                self.store_auth_phase = StoreAuthPhase::Syncing;
                self.store_auth_busy = true;
                self.store_auth_error = None;
                match self.store_auth_provider {
                    StoreAuthProvider::Epic => {
                        self.mark_action_busy(SettingsActionId::ConnectEpic);
                        Task::perform(
                            async move { scanners::stores::connect_epic_legendary(Some(raw)).await },
                            Message::EpicConnectFinished,
                        )
                    }
                    StoreAuthProvider::Gog => {
                        self.mark_action_busy(SettingsActionId::ConnectGog);
                        Task::perform(
                            async move { scanners::stores::connect_gog_library(Some(raw)).await },
                            Message::GogConnectFinished,
                        )
                    }
                    StoreAuthProvider::Steam => {
                        match scanners::stores::save_steam_web_owned_snapshot(&raw) {
                            Ok((count, api_key_opt)) => {
                                if let Some(k) = api_key_opt {
                                    self.config.steam.web_api_key = k;
                                    let _ = storage::save_config(&self.config);
                                }
                                self.refresh_store_sync_status();
                                self.store_auth_phase = StoreAuthPhase::Done {
                                    count: if count > 0 { count } else { self.steam_owned_count },
                                };
                                self.store_auth_busy = false;
                                self.update(Message::RescanLibrary)
                            }
                            Err(e) => {
                                self.store_auth_busy = false;
                                self.store_auth_phase = StoreAuthPhase::Error(e);
                                self.store_auth_focus = 0;
                                Task::none()
                            }
                        }
                    }
                }
            }
            Message::OpenImportStores => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.import_stores_focus = 0;
                self.import_stores_busy = false;
                self.import_stores_status = None;
                self.active_modal = ActiveModal::ImportStores;
                Task::none()
            }
            Message::CloseImportStores => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.import_stores_busy = false;
                if matches!(self.active_modal, ActiveModal::ImportStores) {
                    self.active_modal = if self.onboarding_open {
                        ActiveModal::None
                    } else {
                        ActiveModal::Studio(StudioTab::Settings)
                    };
                }
                Task::none()
            }
            Message::ImportFromPlaynite => {
                if self.import_stores_busy {
                    return Task::none();
                }
                self.import_stores_busy = true;
                self.import_stores_status = None;
                self.mark_action_busy(SettingsActionId::ImportPlaynite);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(scanners::stores::import_from_playnite)
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    |res| Message::ExternalLibraryImportFinished("Playnite".to_string(), res),
                )
            }
            Message::ImportFromGalaxy => {
                if self.import_stores_busy {
                    return Task::none();
                }
                self.import_stores_busy = true;
                self.import_stores_status = None;
                self.mark_action_busy(SettingsActionId::ImportGalaxy);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(scanners::stores::import_from_galaxy)
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    |res| Message::ExternalLibraryImportFinished("GOG Galaxy".to_string(), res),
                )
            }
            Message::ScanLocalStoreCaches => {
                let mut changed = false;
                if !self.config.stores.ubisoft {
                    self.config.stores.ubisoft = true;
                    changed = true;
                }
                if !self.config.stores.ea {
                    self.config.stores.ea = true;
                    changed = true;
                }
                if changed {
                    let _ = storage::save_config(&self.config);
                }
                self.import_stores_status = Some((
                    true,
                    i18n::t(
                        self.config.language,
                        "Scanning local Ubisoft Connect & EA App caches…",
                        "Scansione cache locali di Ubisoft Connect ed EA App…",
                    )
                    .to_string(),
                ));
                self.update(Message::RescanLibrary)
            }
            Message::ExternalLibraryImportFinished(label, res) => {
                self.import_stores_busy = false;
                self.settings_busy.remove(&SettingsActionId::ImportPlaynite);
                self.settings_busy.remove(&SettingsActionId::ImportGalaxy);
                match res {
                    Ok((ubi_added, ea_added)) => {
                        let mut changed = false;
                        if ubi_added > 0 && !self.config.stores.ubisoft {
                            self.config.stores.ubisoft = true;
                            changed = true;
                        }
                        if ea_added > 0 && !self.config.stores.ea {
                            self.config.stores.ea = true;
                            changed = true;
                        }
                        if changed {
                            let _ = storage::save_config(&self.config);
                        }
                        self.refresh_store_sync_status();
                        let total = ubi_added + ea_added;
                        let msg = if total > 0 {
                            match self.config.language {
                                Lang::En => format!(
                                    "Imported from {label}: {ubi_added} Ubisoft, {ea_added} EA"
                                ),
                                Lang::It => format!(
                                    "Importati da {label}: {ubi_added} Ubisoft, {ea_added} EA"
                                ),
                            }
                        } else {
                            match self.config.language {
                                Lang::En => {
                                    format!("{label}: no new Ubisoft or EA titles found")
                                }
                                Lang::It => format!(
                                    "{label}: nessun nuovo titolo Ubisoft o EA trovato"
                                ),
                            }
                        };
                        self.import_stores_status = Some((true, msg.clone()));
                        self.show_toast(msg);
                        self.update(Message::RescanLibrary)
                    }
                    Err(e) => {
                        self.import_stores_status = Some((false, e.clone()));
                        self.show_toast(e);
                        Task::none()
                    }
                }
            }
            Message::SyncGogLibrary => {
                if scanners::stores::is_gog_connected() {
                    self.mark_action_busy(SettingsActionId::ConnectGog);
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Syncing GOG library…",
                        "Sincronizzazione libreria GOG…",
                    ));
                    Task::perform(
                        async { scanners::stores::connect_gog_library(None).await },
                        Message::GogConnectFinished,
                    )
                } else {
                    self.update(Message::OpenStoreAuth(StoreAuthProvider::Gog))
                }
            }
            Message::GogConnectFinished(res) => {
                self.settings_busy.remove(&SettingsActionId::ConnectGog);
                self.store_auth_busy = false;
                match res {
                    Ok(cnt) => {
                        if !self.config.stores.gog {
                            self.config.stores.gog = true;
                            let _ = storage::save_config(&self.config);
                        }
                        self.refresh_store_sync_status();
                        let ui_active = matches!(
                            self.active_modal,
                            ActiveModal::StoreAuth(StoreAuthProvider::Gog)
                        ) || self.store_auth_inline == Some(StoreAuthProvider::Gog);
                        if ui_active {
                            self.store_auth_phase = StoreAuthPhase::Done { count: cnt };
                            self.store_auth_focus = 0;
                        }
                        self.store_auth_code.clear();
                        self.store_auth_error = None;
                        self.store_auth_show_manual = false;
                        let done_msg = match self.config.language {
                            Lang::En => format!("Synced {cnt} GOG"),
                            Lang::It => format!("GOG · {cnt} giochi"),
                        };
                        self.mark_action_done(SettingsActionId::ConnectGog, done_msg);
                        self.show_toast(format!(
                            "{}: {cnt}",
                            i18n::t(
                                self.config.language,
                                "GOG titles synced",
                                "Titoli GOG sincronizzati"
                            )
                        ));
                        self.update(Message::RescanLibrary)
                    }
                    Err(e) => {
                        if let Some(msg) = e.strip_prefix("AUTH_REQUIRED:") {
                            let clean = msg.trim().to_string();
                            self.store_auth_provider = StoreAuthProvider::Gog;
                            self.store_auth_phase = StoreAuthPhase::Error(clean.clone());
                            self.store_auth_error = Some(clean.clone());
                            self.store_auth_focus = 0;
                            if !self.onboarding_open && matches!(self.active_modal, ActiveModal::Studio(_)) {
                                self.store_auth_inline = Some(StoreAuthProvider::Gog);
                            } else {
                                self.active_modal = ActiveModal::StoreAuth(StoreAuthProvider::Gog);
                            }
                            self.show_toast(clean);
                        } else {
                            if matches!(
                                self.active_modal,
                                ActiveModal::StoreAuth(StoreAuthProvider::Gog)
                            ) || self.store_auth_inline == Some(StoreAuthProvider::Gog)
                            {
                                self.store_auth_phase = StoreAuthPhase::Error(e.clone());
                                self.store_auth_error = Some(e.clone());
                                self.store_auth_focus = 0;
                            }
                            self.show_toast(e);
                        }
                        Task::none()
                    }
                }
            }
            Message::SyncXboxLibrary => {
                let key = self.config.stores.xbox_openxbl_key.trim().to_string();
                if key.is_empty() {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Enter your free OpenXBL API key first (xbl.io).",
                        "Inserisci prima la tua chiave OpenXBL gratuita (xbl.io).",
                    ));
                    return self.update(Message::OpenKeyboard(KeyboardTarget::XboxOpenXblKey));
                }
                self.mark_action_busy(SettingsActionId::SyncXbox);
                self.show_toast(i18n::t(
                    self.config.language,
                    "Syncing Xbox played titles…",
                    "Sincronizzazione titoli Xbox…",
                ));
                Task::perform(
                    async move { scanners::stores::sync_xbox_library(key).await },
                    Message::XboxSyncFinished,
                )
            }
            Message::XboxSyncFinished(res) => {
                self.settings_busy.remove(&SettingsActionId::SyncXbox);
                match res {
                    Ok(cnt) => {
                        if !self.config.stores.xbox {
                            self.config.stores.xbox = true;
                            let _ = storage::save_config(&self.config);
                        }
                        self.refresh_store_sync_status();
                        let done_msg = match self.config.language {
                            Lang::En => format!("Synced {cnt} Xbox"),
                            Lang::It => format!("Xbox · {cnt} giochi"),
                        };
                        self.mark_action_done(SettingsActionId::SyncXbox, done_msg);
                        self.show_toast(format!(
                            "{}: {cnt}",
                            i18n::t(
                                self.config.language,
                                "Xbox titles synced",
                                "Titoli Xbox sincronizzati"
                            )
                        ));
                        self.update(Message::RescanLibrary)
                    }
                    Err(e) => {
                        let clean = e.strip_prefix("KEY_REQUIRED:").unwrap_or(&e).trim().to_string();
                        self.show_toast(clean);
                        Task::none()
                    }
                }
            }
            Message::ImportStoreOwnedJson(source) => {
                let picked = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file();
                if let Some(path) = picked {
                    let action_id = match source {
                        GameSource::Ubisoft => Some(SettingsActionId::ImportUbisoft),
                        GameSource::Ea => Some(SettingsActionId::ImportEa),
                        _ => None,
                    };
                    if let Some(id) = action_id {
                        self.mark_action_busy(id);
                    }
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                scanners::stores::import_store_owned_json(source, &path)
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        move |res| Message::StoreJsonImportFinished(source, res),
                    )
                } else {
                    Task::none()
                }
            }
            Message::StoreJsonImportFinished(source, res) => {
                match source {
                    GameSource::Ubisoft => {
                        self.settings_busy.remove(&SettingsActionId::ImportUbisoft);
                    }
                    GameSource::Ea => {
                        self.settings_busy.remove(&SettingsActionId::ImportEa);
                    }
                    _ => {}
                }
                match res {
                    Ok(cnt) => {
                        match source {
                            GameSource::Ubisoft if !self.config.stores.ubisoft => {
                                self.config.stores.ubisoft = true;
                                let _ = storage::save_config(&self.config);
                            }
                            GameSource::Ea if !self.config.stores.ea => {
                                self.config.stores.ea = true;
                                let _ = storage::save_config(&self.config);
                            }
                            _ => {}
                        }
                        self.refresh_store_sync_status();
                        let store_name = match source {
                            GameSource::Ubisoft => "Ubisoft",
                            GameSource::Ea => "EA",
                            _ => "Store",
                        };
                        let done_msg = match self.config.language {
                            Lang::En => format!("Imported {cnt} {store_name}"),
                            Lang::It => format!("{store_name} · {cnt} giochi"),
                        };
                        match source {
                            GameSource::Ubisoft => {
                                self.mark_action_done(SettingsActionId::ImportUbisoft, done_msg);
                            }
                            GameSource::Ea => {
                                self.mark_action_done(SettingsActionId::ImportEa, done_msg);
                            }
                            _ => {}
                        }
                        self.show_toast(format!(
                            "{} ({store_name}): {cnt}",
                            i18n::t(
                                self.config.language,
                                "Imported JSON titles",
                                "Titoli JSON importati"
                            )
                        ));
                        self.update(Message::RescanLibrary)
                    }
                    Err(e) => {
                        self.show_toast(e);
                        Task::none()
                    }
                }
            }
            Message::ToggleFullscreen(v) => {
                self.config.display.start_fullscreen = v;
                self.window_fullscreen = v;
                let _ = storage::save_config(&self.config);
                let mode = if v {
                    window::Mode::Fullscreen
                } else {
                    window::Mode::Windowed
                };
                window::get_oldest()
                    .and_then(move |id| window::change_mode(id, mode))
                    .chain(sync_window_metrics_task())
            }
            Message::ToggleSound(v) => {
                self.config.audio.sound_enabled = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetVolume(v) => {
                self.config.audio.volume = v.clamp(0.0, 1.0);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleRumble(v) => {
                self.config.audio.rumble = v;
                self.config.launch.rumble_enabled = v;
                gamepad::set_rumble_enabled(v);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleSteamSilent(v) => {
                self.config.launch.steam_silent_launch = v;
                self.config.launch.steam_launch_mode = if v {
                    SteamLaunchMode::FastestQuiet
                } else {
                    SteamLaunchMode::Normal
                };
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetSteamLaunchMode(mode) => {
                self.config.launch.steam_launch_mode = mode;
                self.config.launch.steam_silent_launch = mode != SteamLaunchMode::Normal;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleSteamPrewarm(v) => {
                self.config.launch.steam_prewarm = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleTrueSleep(v) => {
                self.config.launch.true_sleep_mode = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetInGameMode(mode) => {
                self.config.launch.in_game_mode = mode;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetPromptOverride(mode) => {
                self.config.launch.prompt_override = mode;
                self.resolve_effective_brand();
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleNintendoSwapAb(v) => {
                self.config.launch.nintendo_swap_ab = v;
                gamepad::NINTENDO_SWAP_AB.store(v, Ordering::SeqCst);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetIntroMs(ms) => {
                self.config.launch.intro_ms = ms;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleAmbientWaves(v) => {
                self.config.launch.ambient_backdrop_waves = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetCoverPreloadDepth(depth) => {
                self.config.launch.cover_preload_depth = depth;
                let _ = storage::save_config(&self.config);
                self.warmup_visible_media_task()
            }
            Message::SetAchPollSecs(secs) => {
                self.config.launch.ach_poll_secs = secs;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleQuitCombo(v) => {
                self.config.launch.quit_combo_l3_r3 = v;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::RefreshDlc => {
                if self.settings_busy.contains_key(&SettingsActionId::RefreshDlc){return Task::none()}
                self.mark_action_busy(SettingsActionId::RefreshDlc);
                let mut ids=Vec::new();
                if self.config.steam.enabled && !net::offline(){
                    ids.extend(self.games.iter().filter(|g|g.source==GameSource::Steam)
                        .filter_map(|g|g.appid.clone()).filter(|k|downloads::valid_id(k)));
                    ids.sort();
                    ids.dedup();
                }
                Task::perform(scanners::dlc::refresh_all(ids,self.config.language),|(n,total)|Message::DlcRefreshed(n,total))
            }
            Message::DlcRefreshed(n,total) => {
                let lang=self.config.language;
                let label=if total==0{i18n::t(lang,"Local DLC","DLC locali").to_owned()}else{format!("Steam {n}/{total}")};
                self.mark_action_done(SettingsActionId::RefreshDlc,label.clone());
                self.show_toast(&format!("DLC · {label}"));
                self.update(Message::RescanLibrary)
            }
            Message::EpicManaged(sent)=>{
                if !sent{
                    self.show_toast(i18n::t(self.config.language,"Epic could not open. Check launcher setup.","Impossibile aprire Epic. Verifica il launcher."));
                }
                Task::none()
            }
            Message::RescanLibrary => {
                self.failed_covers.clear();
                self.mark_action_busy(SettingsActionId::RescanLibrary);
                let cfg = self.config.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let res = scanners::scan_all(&cfg);
                            storage::save_fast_cache(&res.games);
                            res
                        })
                        .await
                    },
                    |r| match r {
                        Ok(res) => Message::ScanCompleted(res),
                        Err(_) => Message::Noop,
                    },
                )
            }
            Message::OpenDataFolder => {
                launcher::open_folder(&storage::data_dir().to_string_lossy());
                Task::none()
            }
            Message::RequestExitApp => {
                let lang = self.config.language;
                self.open_dialog(AppDialog {
                    kind: DialogKind::Danger,
                    eyebrow: i18n::t(lang, "EXIT GAMESHELF", "ESCI DA GAMESHELF").to_string(),
                    title: i18n::t(lang, "Close Gameshelf?", "Vuoi chiudere Gameshelf?").to_string(),
                    lead: i18n::t(
                        lang,
                        "Any running games stay open. Your shelves, categories, and settings are already saved.",
                        "I giochi aperti continueranno a girare. Libreria, categorie e impostazioni sono già salvate.",
                    )
                    .to_string(),
                    bullets: Vec::new(),
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(
                        i18n::t(lang, "EXIT GAMESHELF", "ESCI DA GAMESHELF").to_string(),
                    ),
                    primary_action: Some(DialogAction::ConfirmExitApp),
                    cancel_label: i18n::t(lang, "Cancel", "Annulla").to_string(),
                });
                Task::none()
            }
            Message::MinimizeWindow => {
                window::get_oldest().and_then(|id| window::minimize(id, true))
            }
            Message::ForceCloseActiveGame => {
                if launcher::force_close_active_game() {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Closing running game…",
                        "Chiusura del gioco in corso…",
                    ));
                }
                Task::none()
            }
            Message::ExitNowPlayingView => {
                self.exit_true_sleep();
                gamepad::NOW_PLAYING_ACTIVE.store(false, Ordering::SeqCst);
                self.playing_game_id = None;
                self.playing_started_at = None;
                self.now_playing_ach_idx = 0;
                self.active_modal = ActiveModal::None;
                self.warmup_visible_media_task()
            }
            Message::SetNowPlayingTab(tab) => {
                self.now_playing_tab = tab;
                Task::none()
            }
            Message::TogglePinAchievement(gid, api_name) => {
                let entry = self
                    .config
                    .ui
                    .pinned_achievements
                    .entry(gid)
                    .or_default();
                if let Some(pos) = entry.iter().position(|id| id == &api_name) {
                    entry.remove(pos);
                } else {
                    let cap = self.config.launch.max_pinned_achievements.clamp(1, 5);
                    while entry.len() >= cap {
                        entry.remove(0);
                    }
                    entry.push(api_name);
                }
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::CheckForUpdates => {
                self.mark_action_busy(SettingsActionId::CheckUpdates);
                Task::perform(
                    updater::check_latest_release(),
                    Message::UpdateCheckCompleted,
                )
            }
            Message::UpdateCheckCompleted(res) => {
                let manual = self
                    .settings_busy
                    .remove(&SettingsActionId::CheckUpdates)
                    .is_some();
                match res {
                    Ok(Some(info)) => {
                        let tag = info.tag.clone();
                        self.available_update = Some(info);
                        if manual {
                            let msg = match self.config.language {
                                Lang::En => format!("Found {tag}"),
                                Lang::It => format!("Trovata {tag}"),
                            };
                            self.mark_action_done(SettingsActionId::CheckUpdates, msg);
                            return self.update(Message::OpenUpdateDialog);
                        }
                    }
                    Ok(None) => {
                        if manual {
                            let msg = i18n::t(
                                self.config.language,
                                "Up to date",
                                "Già aggiornato",
                            )
                            .to_string();
                            self.mark_action_done(SettingsActionId::CheckUpdates, msg.clone());
                            self.show_toast(msg);
                        }
                    }
                    Err(e) => {
                        if manual {
                            self.show_toast(format!(
                                "{}: {e}",
                                i18n::t(
                                    self.config.language,
                                    "Update check failed",
                                    "Controllo aggiornamenti fallito",
                                )
                            ));
                        }
                    }
                }
                Task::none()
            }
            Message::OpenUpdateDialog => {
                let Some(upd) = self.available_update.clone() else {
                    return Task::none();
                };
                let lang = self.config.language;
                let summary = updater::summarize_release_notes(&upd.notes, 5);
                let mut bullets = vec![(
                    i18n::t(lang, "Version:", "Versione:").to_string(),
                    format!("v{}  →  {}", updater::APP_VERSION, upd.tag),
                )];
                if !summary.is_empty() {
                    bullets.push((
                        i18n::t(lang, "Highlights:", "Novità:").to_string(),
                        summary,
                    ));
                }
                self.open_dialog(AppDialog {
                    kind: DialogKind::Help,
                    eyebrow: i18n::t(lang, "UPDATE AVAILABLE", "AGGIORNAMENTO DISPONIBILE")
                        .to_string(),
                    title: match lang {
                        Lang::En => format!("Gameshelf {}", upd.tag),
                        Lang::It => format!("Gameshelf {}", upd.tag),
                    },
                    lead: i18n::t(
                        lang,
                        "Download and install directly from GitHub Releases? Your GameshelfData folder, covers, and settings stay untouched.",
                        "Vuoi scaricare e installare subito da GitHub Releases? La tua cartella GameshelfData, copertine e impostazioni restano intatte.",
                    )
                    .to_string(),
                    bullets,
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(
                        i18n::t(lang, "UPDATE NOW", "AGGIORNA ORA").to_string(),
                    ),
                    primary_action: Some(DialogAction::StartAppUpdate),
                    cancel_label: i18n::t(lang, "Later", "Più tardi").to_string(),
                });
                Task::none()
            }
            Message::StartAppUpdate => {
                if self.update_in_progress {
                    return Task::none();
                }
                let Some(upd) = self.available_update.clone() else {
                    return Task::none();
                };
                if upd.asset_url.is_none() {
                    launcher::open_url(&upd.html_url);
                    return Task::none();
                };
                self.update_in_progress = true;
                self.update_download_pct = Some(0);
                Task::run(
                    iced::stream::channel(32, move |mut tx| async move {
                        updater::download_and_apply_update(upd, |ev| {
                            let _ = tx.try_send(ev);
                        })
                        .await;
                    }),
                    Message::AppUpdateProgress,
                )
            }
            Message::AppUpdateProgress(ev) => match ev {
                updater::UpdateProgress::Progress { downloaded, total } => {
                    let pct = if total > 0 {
                        ((downloaded * 100) / total).min(100) as u8
                    } else {
                        0
                    };
                    self.update_download_pct = Some(pct);
                    Task::none()
                }
                updater::UpdateProgress::ReadyToRestart => {
                    self.update_download_pct = Some(100);
                    self.update_in_progress = false;
                    iced::exit()
                }
                updater::UpdateProgress::Failed(err) => {
                    self.update_download_pct = None;
                    self.update_in_progress = false;
                    self.show_toast(err);
                    Task::none()
                }
            },
            Message::BrowseCustomGameExe => Task::perform(
                async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("Games & Shortcuts", &["exe", "lnk", "bat", "cmd"])
                            .pick_file()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .await
                },
                |r| Message::CustomGameExePicked(r.ok().flatten()),
            ),
            Message::RelocateCustom(id,choice) => {
                let Some(path)=choice else{return Task::none()};
                let file=Path::new(&path);
                if !file.is_file() || !file.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("exe")){return Task::none()}
                let Some(cg)=self.config.custom_games.iter_mut().find(|g|g.source==GameSource::Custom && scanners::stores::custom_id(&g.id)==id) else{return Task::none()};
                cg.exe=path;
                cg.uninstalled=false;
                self.config.ui.custom_exes.remove(&id);
                let _=storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::CustomGameExePicked(path) => {
                if let Some(p) = path {
                    let mut chosen_path = p.clone();
                    let raw_stem = std::path::Path::new(&p)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                    if p.to_ascii_lowercase().ends_with(".lnk") {
                        if let Ok(bytes) = std::fs::read(&p) {
                            if let Some(target) = scanners::pc_scan::parse_lnk_target_bytes(&bytes) {
                                chosen_path = target.to_string_lossy().to_string();
                            }
                        }
                    }
                    if self.new_custom_title.trim().is_empty() {
                        if let Some(stem) = raw_stem.or_else(|| {
                            std::path::Path::new(&chosen_path)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .map(|s| s.to_string())
                        }) {
                            self.new_custom_title = stem;
                        }
                    }
                    self.new_custom_exe = chosen_path;
                }
                Task::none()
            }
            Message::CycleNewCustomShelf => {
                let mut choices = vec!["pc".to_string(), "sw".to_string()];
                for cat in &self.config.ui.categories {
                    choices.push(format!("cat:{}", cat.id));
                }
                let pos = choices
                    .iter()
                    .position(|s| s == &self.new_custom_shelf)
                    .unwrap_or(0);
                self.new_custom_shelf = choices[(pos + 1) % choices.len()].clone();
                Task::none()
            }
            Message::SaveNewCustomGame => {
                if self.new_custom_title.trim().is_empty() || self.new_custom_exe.trim().is_empty() {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Enter a title and choose an executable.",
                        "Inserisci un titolo e scegli un eseguibile.",
                    ));
                    return Task::none();
                }
                let title = self.new_custom_title.trim().to_string();
                let exe = self.new_custom_exe.trim().to_string();
                let id = format!(
                    "custom-{}",
                    title
                        .to_ascii_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                        .collect::<String>()
                );
                if self.config.custom_games.iter().any(|g|!g.uninstalled && g.exe.eq_ignore_ascii_case(&exe) && g.args.trim()==self.new_custom_args.trim()){
                    self.show_toast(i18n::t(self.config.language,"This launch profile already exists.","Questo profilo esiste gia."));
                    return Task::none();
                }
                let mut id = id;
                if self.config.custom_games.iter().any(|g|scanners::stores::custom_id(&g.id)==id){
                    let context = format!("{}\\0{}",exe.to_ascii_lowercase(),self.new_custom_args.trim());
                    id.push_str(&format!("-{}",scanners::path_tag(&context)));
                    if self.config.custom_games.iter().any(|g|g.id==id){
                        self.show_toast(i18n::t(self.config.language,"This launch profile already exists.","Questo profilo esiste gia."));
                        return Task::none();
                    }
                }
                let shelf = if let Some(cid) = self.new_custom_shelf.strip_prefix("cat:") {
                    if let Some(cat) = self.config.ui.categories.iter_mut().find(|c| c.id == cid) {
                        if !cat.game_ids.contains(&id) {
                            cat.game_ids.push(id.clone());
                        }
                    }
                    "pc".to_string()
                } else {
                    self.new_custom_shelf.clone()
                };
                self.config.custom_games.push(CustomGameConfig {
                    id: id.clone(),
                    title: title.clone(),
                    exe: exe.clone(),
                    args: self.new_custom_args.trim().to_string(),
                    shelf: shelf.clone(),
                    icon_path: None,
                    source: GameSource::Custom,
                    appid: None,
                    uninstalled: false,
                });
                self.new_custom_title.clear();
                self.new_custom_exe.clear();
                self.new_custom_args.clear();
                let _ = storage::save_config(&self.config);
                self.show_toast(match self.config.language {
                    Lang::En => format!("Added \"{title}\" — fetching info, cover & wallpaper…"),
                    Lang::It => format!("Aggiunto \"{title}\" — scaricamento info e artwork…"),
                });
                let gid_c = id;
                let lang = self.config.language;
                let info_task = Task::perform(
                    async move {
                        let (info, online_pal) =
                            media::fetch_online_game_info(&title, Some(&shelf), lang).await;
                        let pal = online_pal.unwrap_or_else(|| {
                            media::extract_palette_from_exe_or_image(
                                Some(&exe),
                                None,
                                &title,
                                &shelf,
                            )
                        });
                        (gid_c, info, pal)
                    },
                    |(game_id, info, pal)| Message::GameMetaEnriched {
                        game_id,
                        info,
                        palette: Some(pal),
                    },
                );
                Task::batch([self.update(Message::RescanLibrary), info_task])
            }
            Message::OpenPcScanModal => {
                self.active_modal = ActiveModal::PcScan;
                self.pc_scan_focus = 0;
                self.update(Message::StartPcScan)
            }
            Message::StartPcScan => {
                self.mark_action_busy(SettingsActionId::PcScan);
                self.pc_scan_running = true;
                self.pc_scan_focus = 0;
                let cfg = self.config.clone();
                let games = self.games.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            scanners::pc_scan::scan_pc_for_games_and_emulators(&cfg, &games)
                        })
                        .await
                    },
                    |r| Message::PcScanFinished(r.unwrap_or_default()),
                )
            }
            Message::PcScanFinished(list) => {
                self.settings_busy.remove(&SettingsActionId::PcScan);
                let found_msg = match self.config.language {
                    Lang::En => format!("Found {}", list.len()),
                    Lang::It => format!("Trovati {}", list.len()),
                };
                self.mark_action_done(SettingsActionId::PcScan, found_msg);
                self.pc_scan_running = false;
                self.pc_scan_results = list;
                self.pc_scan_focus = 0;
                Task::none()
            }
            Message::TogglePcScanCandidate(cid) => {
                if let Some(c) = self.pc_scan_results.iter_mut().find(|x| x.id == cid) {
                    c.selected = !c.selected;
                }
                Task::none()
            }
            Message::BrowsePcScanEmulatorRomDir(cid) => Task::perform(
                async move {
                    let picked = tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .pick_folder()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .await
                    .ok()
                    .flatten();
                    (cid, picked)
                },
                |(cid, dir)| Message::PcScanEmulatorRomDirPicked(cid, dir),
            ),
            Message::PcScanEmulatorRomDirPicked(cid, dir) => {
                if let Some(folder) = dir {
                    if let Some(c) = self.pc_scan_results.iter_mut().find(|x| x.id == cid) {
                        if !c.rom_dirs.contains(&folder) {
                            c.rom_dirs.insert(0, folder);
                        }
                        if let PcScanKind::Emulator { console_id, .. } = &c.kind {
                            let exts = scanners::emulators::PROFILES
                                .iter()
                                .find(|p| p.id == console_id)
                                .map(|p| {
                                    p.rom_exts.iter().map(|s| (*s).to_string()).collect::<Vec<_>>()
                                })
                                .unwrap_or_default();
                            c.rom_count = scanners::emulators::scan_roms_across_dirs(
                                &c.rom_dirs,
                                &exts,
                                console_id,
                            )
                            .len();
                        }
                        c.selected = true;
                    }
                }
                Task::none()
            }
            Message::ImportPcScanSelection => {
                let imported = self.import_selected_pc_scan_candidates();
                self.active_modal = ActiveModal::None;
                let _ = storage::save_config(&self.config);
                self.show_toast(if imported > 0 {
                    match self.config.language {
                        Lang::En => format!("Imported {imported} item(s) — fetching online info & art…"),
                        Lang::It => format!("Importati {imported} elementi — ricerca info e artwork…"),
                    }
                } else {
                    i18n::t(self.config.language, "Nothing selected", "Nessun elemento selezionato")
                        .to_string()
                });
                self.update(Message::RescanLibrary)
            }
            Message::BrowseAddEmulatorExe => Task::perform(
                async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("Emulator Executable", &["exe"])
                            .pick_file()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .await
                },
                |r| Message::AddEmulatorExePicked(r.ok().flatten()),
            ),
            Message::AddEmulatorExePicked(path) => {
                let Some(exe_str) = path else {
                    return Task::none();
                };
                let exe_path = std::path::PathBuf::from(&exe_str);
                let ce = if let Some(rec) = scanners::emulators::recognize_emulator_exe(&exe_path) {
                    scanners::emulators::custom_emulator_from_recognized(&exe_path, rec, None)
                } else {
                    let stem = exe_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Emulator")
                        .to_string();
                    // An unidentified executable has no verified console or library.
                    // Keep the generic file argument until a console is explicitly configured.
                    let dirs = Vec::new();
                    CustomEmulatorConfig {
                        id: format!("custemu-custom-{}", scanners::path_tag(&exe_str.to_ascii_lowercase())),
                        name: stem,
                        console_id: "pc".into(),
                        exe_path: exe_str.clone(),
                        rom_dirs: dirs,
                        args_template: "\"{rom}\"".into(),
                        rom_exts: ["gba","gb","gbc","sfc","smc","nes","nds","n64","z64","3ds","iso","chd","cue","rvz","gcm","nsp","xci"].into_iter().map(str::to_owned).collect(),
                    }
                };
                let rom_cnt = scanners::emulators::scan_roms_across_dirs(
                    &ce.rom_dirs,
                    &ce.rom_exts,
                    &ce.console_id,
                )
                .len();

                if ce.rom_dirs.is_empty() || rom_cnt == 0 {
                    let lang = self.config.language;
                    let emu_name = ce.name.clone();
                    self.pending_emu_rom_prompt = Some(ce);
                    self.open_dialog(AppDialog {
                        kind: DialogKind::Help,
                        eyebrow: i18n::t(lang, "EMULATOR DETECTED", "EMULATORE RILEVATO").to_string(),
                        title: format!(
                            "{} — {}",
                            emu_name,
                            i18n::t(lang, "Select Games Folder", "Scegli Cartella Giochi")
                        ),
                        lead: i18n::t(
                            lang,
                            "Gameshelf recognized this emulator, but did not find any games automatically in its default folders.",
                            "Gameshelf ha riconosciuto l'emulatore, ma non ha trovato giochi automaticamente nelle cartelle predefinite.",
                        )
                        .to_string(),
                        bullets: vec![(
                            i18n::t(lang, "What happens next:", "Cosa succede dopo:").to_string(),
                            i18n::t(
                                lang,
                                "Select your ROM / games folder now — Gameshelf will import the games, then download metadata, covers, and wallpapers.",
                                "Seleziona la cartella delle ROM — Gameshelf importerà i giochi e scaricherà info, cover e sfondi.",
                            )
                            .to_string(),
                        )],
                        path_prefix: None,
                        path_segments: Vec::new(),
                        extra_label: None,
                        extra_action: None,
                        primary_label: Some(
                            i18n::t(lang, "SELECT GAMES FOLDER", "SCEGLI CARTELLA GIOCHI").to_string(),
                        ),
                        primary_action: Some(DialogAction::PickRomFolderForPendingEmulator),
                        cancel_label: i18n::t(lang, "Cancel", "Annulla").to_string(),
                    });
                    return Task::none();
                }

                self.save_custom_emulator_config(ce);
                self.show_toast(match self.config.language {
                    Lang::En => format!("Recognized emulator — found {rom_cnt} game(s), importing…"),
                    Lang::It => format!("Emulatore riconosciuto — trovati {rom_cnt} giochi, importazione…"),
                });
                self.update(Message::RescanLibrary)
            }
            Message::EmulatorRomFolderPicked(mut ce, folder) => {
                if let Some(dir) = folder {
                    if !ce.rom_dirs.contains(&dir) {
                        ce.rom_dirs.insert(0, dir);
                    }
                    let cnt = scanners::emulators::scan_roms_across_dirs(
                        &ce.rom_dirs,
                        &ce.rom_exts,
                        &ce.console_id,
                    )
                    .len();
                    self.save_custom_emulator_config(ce);
                    self.show_toast(match self.config.language {
                        Lang::En => format!("Emulator added ({cnt} game(s) found) — fetching info & art…"),
                        Lang::It => format!("Emulatore aggiunto ({cnt} giochi trovati) — scaricamento info…"),
                    });
                    return self.update(Message::RescanLibrary);
                }
                Task::none()
            }
            Message::AddRomFolderForEmulator(emu_id) => Task::perform(
                async move {
                    let picked = tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .pick_folder()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .await
                    .ok()
                    .flatten();
                    (emu_id, picked)
                },
                |(emu_id, dir)| Message::AddRomFolderPickedForExisting(emu_id, dir),
            ),
            Message::AddRomFolderPickedForExisting(emu_id, folder) => {
                if let Some(dir) = folder {
                    if let Some(ce) = self
                        .config
                        .emulators
                        .custom_emulators
                        .iter_mut()
                        .find(|e| e.id == emu_id)
                    {
                        if !ce.rom_dirs.contains(&dir) {
                            ce.rom_dirs.push(dir);
                        }
                        let _ = storage::save_config(&self.config);
                        return self.update(Message::RescanLibrary);
                    }
                }
                Task::none()
            }
            Message::RemoveCustomEmulator(emu_id) => {
                self.config
                    .emulators
                    .custom_emulators
                    .retain(|e| e.id != emu_id);
                let _ = storage::save_config(&self.config);
                self.update(Message::RescanLibrary)
            }
            Message::GameMetaEnriched {
                game_id,
                info,
                palette,
            } => {
                self.info_fetch_in_flight.remove(&game_id);
                let entry = self.game_meta_cache.entry(game_id.clone()).or_default();
                if info.overview.is_some() {
                    entry.info.overview = info.overview.clone();
                }
                if info.dev.is_some() {
                    entry.info.dev = info.dev.clone();
                }
                if info.pub_name.is_some() {
                    entry.info.pub_name = info.pub_name.clone();
                }
                if info.year.is_some() {
                    entry.info.year = info.year.clone();
                }
                if info.release.is_some() {
                    entry.info.release = info.release.clone();
                }
                if info.genres.is_some() {
                    entry.info.genres = info.genres.clone();
                }
                if info.source_url.is_some() {
                    entry.info.source_url = info.source_url.clone();
                }
                if let Some(pal) = palette {
                    entry.palette = Some(pal);
                }
                entry.fetched_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let merged_info = entry.info.clone();
                storage::save_game_meta_cache(&self.game_meta_cache);

                for g in &mut self.games {
                    if g.id == game_id {
                        if g.info.overview.as_deref().is_none_or(|s| s.trim().is_empty()) {
                            g.info.overview = merged_info.overview.clone();
                        }
                        if g.info.dev.is_none() {
                            g.info.dev = merged_info.dev.clone();
                        }
                        if g.info.pub_name.is_none() {
                            g.info.pub_name = merged_info.pub_name.clone();
                        }
                        if g.info.year.is_none() {
                            g.info.year = merged_info.year.clone();
                        }
                        if g.info.release.is_none() {
                            g.info.release = merged_info.release.clone();
                        }
                        if g.info.genres.is_none() {
                            g.info.genres = merged_info.genres.clone();
                        }
                        if g.info.source_url.is_none() {
                            g.info.source_url = merged_info.source_url.clone();
                        }
                    }
                }
                for sh in &mut self.shelves {
                    for g in &mut sh.games {
                        if g.id == game_id {
                            if let Some(src) = self.games.iter().find(|x| x.id == game_id) {
                                g.info = src.info.clone();
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::AutoWallpaperFetched { game_id, res } => {
                if res.is_ok() {
                    if let Some(cur) = self.active_details_or_current_game().cloned() {
                        if cur.id == game_id {
                            self.loading_backdrop_for = None;
                            self.loading_hero_for = None;
                            return Task::batch([
                                spawn_backdrop_load(cur.clone()),
                                spawn_hero_banner_load(cur),
                            ]);
                        }
                    }
                }
                Task::none()
            }
            Message::UnhideAllGames => {
                let restored_cnt = self.config.ui.hidden.len();
                self.config.ui.hidden.clear();
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                if restored_cnt > 0 {
                    let msg = match self.config.language {
                        Lang::En => format!("Restored {restored_cnt}"),
                        Lang::It => format!("Ripristinati {restored_cnt}"),
                    };
                    self.mark_action_done(SettingsActionId::RestoreHidden, msg);
                }
                self.warmup_visible_media_task()
            }
            Message::ImportSteamCategories => {
                let imported = scanners::steam::load_steam_collections(&self.config.steam);
                if imported.is_empty() {
                    let lang = self.config.language;
                    self.open_dialog(AppDialog {
                        kind: DialogKind::Help,
                        eyebrow: i18n::t(lang, "HELP · STEAM SYNC", "AIUTO · STEAM").to_string(),
                        title: i18n::t(
                            lang,
                            "No Steam Collections Found",
                            "Nessuna Collezione Steam Trovata",
                        )
                        .to_string(),
                        lead: i18n::t(
                            lang,
                            "Gameshelf could not find any saved Steam user collections on this PC.",
                            "Gameshelf non ha trovato collezioni Steam salvate localmente su questo PC.",
                        )
                        .to_string(),
                        bullets: vec![
                            (
                                i18n::t(lang, "Check Steam path:", "Controlla percorso Steam:").to_string(),
                                i18n::t(
                                    lang,
                                    "Make sure your Steam client folder and account are linked in Library & Accounts.",
                                    "Verifica che cartella e account Steam siano collegati in Libreria e Account.",
                                )
                                .to_string(),
                            ),
                            (
                                i18n::t(lang, "Sync Steam client:", "Sincronizza client Steam:").to_string(),
                                i18n::t(
                                    lang,
                                    "Launch Steam once while signed in so your cloud collections cache locally.",
                                    "Avvia Steam almeno una volta da loggato per salvare in locale la cache delle collezioni.",
                                )
                                .to_string(),
                            ),
                        ],
                        path_prefix: Some(i18n::t(lang, "Path:", "Percorso:").to_string()),
                        path_segments: vec![
                            i18n::t(lang, "Settings", "Impostazioni").to_string(),
                            i18n::t(lang, "Library & Launchers", "Libreria e Launcher").to_string(),
                        ],
                        extra_label: None,
                        extra_action: None,
                        primary_label: Some(
                            i18n::t(
                                lang,
                                "Open Library Settings",
                                "Apri Impostazioni Libreria",
                            )
                            .to_string(),
                        ),
                        primary_action: Some(DialogAction::OpenSettingsSection(
                            SettingsSection::Library,
                        )),
                        cancel_label: i18n::t(lang, "Close", "Chiudi").to_string(),
                    });
                    return Task::none();
                }
                let mut merged = 0usize;
                for imp in imported {
                    if let Some(existing) = self
                        .config
                        .ui
                        .categories
                        .iter_mut()
                        .find(|c| c.steam_collection_id.as_ref() == imp.steam_collection_id.as_ref())
                    {
                        existing.name = imp.name;
                        for gid in imp.game_ids {
                            if !existing.game_ids.contains(&gid) {
                                existing.game_ids.push(gid);
                            }
                        }
                    } else {
                        self.config.ui.categories.push(imp);
                    }
                    merged += 1;
                }
                self.config.ui.steam_categories_imported = true;
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                let sync_msg = match self.config.language {
                    Lang::En => format!("Synced {merged}"),
                    Lang::It => format!("Importate {merged}"),
                };
                self.mark_action_done(SettingsActionId::ImportSteamCategories, sync_msg);
                self.show_toast(format!(
                    "{} ({merged})",
                    i18n::t(
                        self.config.language,
                        "Synced Steam categories",
                        "Categorie Steam sincronizzate",
                    )
                ));
                self.warmup_visible_media_task()
            }
            Message::CreateCategory(name) => {
                let trimmed = name.trim().to_string();
                if !trimmed.is_empty() {
                    let slug: String = trimmed
                        .to_ascii_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                        .collect();
                    let id = format!("cat-{}-{}", slug, chrono::Utc::now().timestamp_millis() % 100_000);
                    let current_gid = if self.manage_card_open
                        || self.manage_sub == ManageSubView::Categories
                        || self.kb_return_to_manage
                    {
                        self.details_game().map(|g| g.id.clone())
                    } else {
                        None
                    };
                    let game_ids = current_gid.into_iter().collect();
                    self.config.ui.categories.push(GameCategory {
                        id,
                        name: trimmed,
                        game_ids,
                        steam_collection_id: None,
                        pinned: true,
                    });
                    let _ = storage::save_config(&self.config);
                    self.rebuild_shelves();
                }
                Task::none()
            }
            Message::RenameCategory(cid, new_name) => {
                let trimmed = new_name.trim().to_string();
                if !trimmed.is_empty() {
                    if let Some(cat) = self.config.ui.categories.iter_mut().find(|c| c.id == cid) {
                        cat.name = trimmed;
                        let _ = storage::save_config(&self.config);
                        self.rebuild_shelves();
                    }
                }
                Task::none()
            }
            Message::RequestDeleteCategory(cid) => {
                let lang = self.config.language;
                let cat_info = self
                    .config
                    .ui
                    .categories
                    .iter()
                    .find(|c| c.id == cid)
                    .map(|c| (c.name.clone(), c.game_ids.len()));
                let Some((cat_name, count)) = cat_info else {
                    return Task::none();
                };
                self.open_dialog(AppDialog {
                    kind: DialogKind::Danger,
                    eyebrow: i18n::t(lang, "WARNING", "ATTENZIONE").to_string(),
                    title: format!(
                        "{} \"{}\"?",
                        i18n::t(lang, "Delete Category", "Eliminare Categoria"),
                        cat_name
                    ),
                    lead: i18n::t(
                        lang,
                        "Removing this category permanently deletes the custom grouping.",
                        "Eliminando questa categoria verrà rimosso il raggruppamento personalizzato.",
                    )
                    .to_string(),
                    bullets: vec![
                        (
                            i18n::t(lang, "Games inside:", "Giochi inclusi:").to_string(),
                            match lang {
                                Lang::En => format!(
                                    "{count} game(s) stay safe in your library and remain visible on Home, platform shelves, or Uncategorized."
                                ),
                                Lang::It => format!(
                                    "{count} giochi restano al sicuro nella libreria su Home, scaffali piattaforma o Senza categoria."
                                ),
                            },
                        ),
                    ],
                    path_prefix: None,
                    path_segments: Vec::new(),
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(
                        i18n::t(lang, "Delete Category", "Elimina Categoria").to_string(),
                    ),
                    primary_action: Some(DialogAction::ConfirmDeleteCategory(cid)),
                    cancel_label: i18n::t(lang, "Cancel", "Annulla").to_string(),
                });
                Task::none()
            }
            Message::DeleteCategory(cid) => {
                self.config.ui.categories.retain(|c| c.id != cid);
                if self.category_focus_idx >= self.config.ui.categories.len() {
                    self.category_focus_idx = self.config.ui.categories.len().saturating_sub(1);
                }
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                self.warmup_visible_media_task()
            }
            Message::MoveCategoryUp(cid) => {
                if let Some(idx) = self.config.ui.categories.iter().position(|c| c.id == cid) {
                    if idx > 0 {
                        self.config.ui.categories.swap(idx, idx - 1);
                        self.category_focus_idx = idx - 1;
                        let _ = storage::save_config(&self.config);
                        self.rebuild_shelves();
                    }
                }
                Task::none()
            }
            Message::MoveCategoryDown(cid) => {
                if let Some(idx) = self.config.ui.categories.iter().position(|c| c.id == cid) {
                    if idx + 1 < self.config.ui.categories.len() {
                        self.config.ui.categories.swap(idx, idx + 1);
                        self.category_focus_idx = idx + 1;
                        let _ = storage::save_config(&self.config);
                        self.rebuild_shelves();
                    }
                }
                Task::none()
            }
            Message::ToggleCategoryPinned(cid) => {
                if let Some(cat) = self.config.ui.categories.iter_mut().find(|c| c.id == cid) {
                    cat.pinned = !cat.pinned;
                    let _ = storage::save_config(&self.config);
                    self.rebuild_shelves();
                }
                self.warmup_visible_media_task()
            }
            Message::ToggleGameInCategory(cid, gid) => {
                let uncat_before = self.count_uncategorized_visible();
                let mut changed = false;
                if let Some(cat) = self.config.ui.categories.iter_mut().find(|c| c.id == cid) {
                    if let Some(pos) = cat.game_ids.iter().position(|x| x == &gid) {
                        cat.game_ids.remove(pos);
                    } else {
                        cat.game_ids.push(gid);
                    }
                    let _ = storage::save_config(&self.config);
                    self.rebuild_shelves();
                    changed = true;
                }
                if changed {
                    let uncat_after = self.count_uncategorized_visible();
                    if uncat_before > 0
                        && uncat_after == 0
                        && !self.config.ui.hide_uncategorized_when_empty
                        && !self.uncat_empty_tip_shown
                    {
                        self.uncat_empty_tip_shown = true;
                        let lang = self.config.language;
                        self.open_dialog(AppDialog {
                            kind: DialogKind::Help,
                            eyebrow: i18n::t(lang, "HELP · TIP", "AIUTO · CONSIGLIO").to_string(),
                            title: i18n::t(
                                lang,
                                "All Games Are Categorized!",
                                "Tutti i Giochi Categorizzati!",
                            )
                            .to_string(),
                            lead: i18n::t(
                                lang,
                                "Your Uncategorized shelf is now empty.",
                                "Lo scaffale Senza categoria ora è vuoto.",
                            )
                            .to_string(),
                            bullets: vec![(
                                i18n::t(lang, "Keep your top bar clean:", "Tieni pulita la barra:").to_string(),
                                i18n::t(
                                    lang,
                                    "You can automatically hide Uncategorized whenever it is empty — and re-enable it anytime in Settings › Shelves & Categories.",
                                    "Puoi nascondere automaticamente Senza categoria quando è vuota — e gestirlo in Impostazioni › Scaffali e Categorie.",
                                )
                                .to_string(),
                            )],
                            path_prefix: Some(i18n::t(lang, "Path:", "Percorso:").to_string()),
                            path_segments: vec![
                                i18n::t(lang, "Settings", "Impostazioni").to_string(),
                                i18n::t(lang, "Shelves & Sort", "Scaffali e Ordine")
                                    .to_string(),
                            ],
                            extra_label: None,
                            extra_action: None,
                            primary_label: Some(
                                i18n::t(
                                    lang,
                                    "Enable \"Hide when empty\"",
                                    "Attiva \"Nascondi se vuota\"",
                                )
                                .to_string(),
                            ),
                            primary_action: Some(DialogAction::EnableHideUncategorizedWhenEmpty),
                            cancel_label: i18n::t(lang, "Keep visible", "Mantieni visibile").to_string(),
                        });
                    }
                }
                Task::none()
            }
            Message::OpenCategoryShelf(cid) => {
                if let Some(cat) = self.config.ui.categories.iter_mut().find(|c| c.id == cid) {
                    if !cat.pinned {
                        cat.pinned = true;
                        let _ = storage::save_config(&self.config);
                    }
                }
                self.rebuild_shelves();
                let target_id = format!("cat:{cid}");
                if let Some(idx) = self.shelves.iter().position(|s| s.id == target_id) {
                    self.details_game_id = None;
                    self.active_modal = ActiveModal::None;
                    self.top_bar_focus = TopBarFocus::Library;
                    return self.update(Message::SelectShelf(idx));
                }
                Task::none()
            }
            Message::ToggleHideUncategorizedWhenEmpty => {
                self.config.ui.hide_uncategorized_when_empty =
                    !self.config.ui.hide_uncategorized_when_empty;
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                self.warmup_visible_media_task()
            }
            Message::ToggleShelfVisible(sid) => {
                if let Some(pos) = self.config.ui.hidden_shelves.iter().position(|x| x == &sid) {
                    self.config.ui.hidden_shelves.remove(pos);
                } else if self.shelves.len() <= 1
                    && self.shelves.first().map(|s| &s.id) == Some(&sid)
                {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Keep at least one top-bar tab visible",
                        "Mantieni visibile almeno una scheda",
                    ));
                    return Task::none();
                } else {
                    self.config.ui.hidden_shelves.push(sid);
                }
                let _ = storage::save_config(&self.config);
                self.rebuild_shelves();
                self.warmup_visible_media_task()
            }
            Message::MoveShelfUp(sid) => {
                let mut order: Vec<String> = scanners::build_all_candidate_shelves(
                    &self.games,
                    &self.config,
                    &self.history,
                )
                .into_iter()
                .map(|s| s.id)
                .collect();
                if let Some(pos) = order.iter().position(|x| x == &sid) {
                    if pos > 0 {
                        order.swap(pos, pos - 1);
                        self.config.ui.shelf_order = order;
                        let _ = storage::save_config(&self.config);
                        self.rebuild_shelves();
                    }
                }
                Task::none()
            }
            Message::MoveShelfDown(sid) => {
                let mut order: Vec<String> = scanners::build_all_candidate_shelves(
                    &self.games,
                    &self.config,
                    &self.history,
                )
                .into_iter()
                .map(|s| s.id)
                .collect();
                if let Some(pos) = order.iter().position(|x| x == &sid) {
                    if pos + 1 < order.len() {
                        order.swap(pos, pos + 1);
                        self.config.ui.shelf_order = order;
                        let _ = storage::save_config(&self.config);
                        self.rebuild_shelves();
                    }
                }
                Task::none()
            }

            // Search & Keyboard
            Message::SearchChanged(q) => {
                self.search_query = q;
                self.search_focus_idx = 0;
                Task::batch([
                    iced::widget::scrollable::scroll_to(
                        self.search_scroll_id.clone(),
                        iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                    ),
                    self.warmup_search_covers_task(),
                ])
            }
            Message::SearchLaunchResult(id) => {
                self.details_game_id = None;
                self.active_modal = ActiveModal::None;
                self.top_bar_focus = TopBarFocus::Library;
                self.jump_to_game_by_id(&id);
                self.update(Message::LaunchGameById(id))
            }
            Message::SearchDetailsResult(id) => {
                self.jump_to_game_by_id(&id);
                self.open_details_for(id, DetailsTab::Info)
            }
            Message::KbKey(k) => {
                self.kb_buffer.push_str(&k);
                Task::none()
            }
            Message::KbBackspace => {
                self.kb_buffer.pop();
                Task::none()
            }
            Message::KbSpace => {
                self.kb_buffer.push(' ');
                Task::none()
            }
            Message::KbClear => {
                self.kb_buffer.clear();
                Task::none()
            }
            Message::KbSubmit => {
                let val = std::mem::take(&mut self.kb_buffer).trim().to_string();
                let target = match &self.active_modal {
                    ActiveModal::Keyboard(t) => t.clone(),
                    _ => return Task::none(),
                };
                match target {
                    KeyboardTarget::Search => {
                        self.search_query = val;
                        self.search_focus_idx = 0;
                        self.active_modal = ActiveModal::Search;
                        return self.warmup_search_covers_task();
                    }
                    KeyboardTarget::RenameGame(gid) => {
                        if !val.is_empty() {
                            self.config.ui.renamed.insert(gid.clone(), val.clone());
                            let _ = storage::save_config(&self.config);
                            for g in &mut self.games {
                                if g.id == gid {
                                    g.title = val.clone();
                                }
                            }
                            self.rebuild_shelves();
                        }
                        self.active_modal = ActiveModal::Details(DetailsTab::Manage);
                    }
                    KeyboardTarget::SteamApiKey => {
                        self.config.steam.web_api_key = val;
                        let _ = storage::save_config(&self.config);
                        self.studio_section = SettingsSection::Library;
                        self.active_modal = if self.onboarding_open {
                            ActiveModal::None
                        } else {
                            ActiveModal::Studio(StudioTab::Settings)
                        };
                    }
                    KeyboardTarget::SteamGridDbApiKey => {
                        self.config.wallpaper_search.steamgriddb_api_key = val;
                        let _ = storage::save_config(&self.config);
                        self.studio_section = SettingsSection::Wallpapers;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::CustomGameTitle => {
                        self.new_custom_title = val;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::CustomGameExe => {
                        self.new_custom_exe = val;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::CustomGameArgs => {
                        self.new_custom_args = val;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::NewCategory => {
                        let returning_to_manage = self.kb_return_to_manage;
                        self.kb_return_to_manage = false;
                        if !val.is_empty() {
                            let _ = self.update(Message::CreateCategory(val));
                            if returning_to_manage {
                                if let Some(cid) = self.config.ui.categories.last().map(|c| c.id.clone()) {
                                    if let Some(gid) = self.details_game().map(|g| g.id.clone()) {
                                        if let Some(cat) = self.config.ui.categories.iter_mut().find(|c| c.id == cid) {
                                            if !cat.game_ids.contains(&gid) {
                                                cat.game_ids.push(gid);
                                                let _ = storage::save_config(&self.config);
                                                self.rebuild_shelves();
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if returning_to_manage {
                            self.active_modal = ActiveModal::Details(DetailsTab::Manage);
                        } else {
                            self.studio_section = SettingsSection::ShelvesSort;
                            self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                        }
                    }
                    KeyboardTarget::RenameCategory(cid) => {
                        let _ = self.update(Message::RenameCategory(cid, val));
                        self.studio_section = SettingsSection::ShelvesSort;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::GithubToken => {
                        self.config.ui.github_token = val;
                        let _ = storage::save_config(&self.config);
                        self.studio_section = SettingsSection::SetupData;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::RetroAchUser => {
                        self.config.emulators.retroachievements_user = val;
                        let _ = storage::save_config(&self.config);
                        self.studio_section = SettingsSection::Emulators;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::RetroAchApiKey => {
                        self.config.emulators.retroachievements_api_key = val;
                        let _ = storage::save_config(&self.config);
                        self.studio_section = SettingsSection::Emulators;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::XboxOpenXblKey => {
                        self.config.stores.xbox_openxbl_key = val;
                        let _ = storage::save_config(&self.config);
                        self.studio_section = SettingsSection::Library;
                        self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                    }
                    KeyboardTarget::AddOwnedGameQuery => {
                        self.add_owned_query = val;
                        self.add_owned_focus_idx = 0;
                        self.active_modal = ActiveModal::AddOwnedGame;
                        return self.update(Message::RunAddOwnedCatalogSearch);
                    }
                    KeyboardTarget::StoreAuthCode => {
                        self.store_auth_code = val;
                        self.store_auth_error = None;
                        self.store_auth_focus = 2;
                        self.active_modal = ActiveModal::StoreAuth(self.store_auth_provider);
                    }
                }
                Task::none()
            }

            // Hardware & Lifecycle
            Message::Gamepad(gp) => match gp {
                GamepadMsg::BrandDetected(b, name) => {
                    self.detected_controller_brand = b;
                    if !name.trim().is_empty() {
                        self.detected_controller_name = Some(name);
                    }
                    self.resolve_effective_brand();
                    Task::none()
                }
                GamepadMsg::ConnectionChanged(c) => {
                    self.controller_connected = c;
                    if !c && self.detected_controller_brand != ControllerBrand::KeyboardMouse {
                        self.detected_controller_brand = ControllerBrand::KeyboardMouse;
                        self.resolve_effective_brand();
                    }
                    Task::none()
                }
                GamepadMsg::QuitComboTriggered => {
                    if self.config.launch.quit_combo_l3_r3 {
                        launcher::force_close_active_game();
                    }
                    Task::none()
                }
                GamepadMsg::StickZoom(dz) => {
                    if self.cover_crop_editing
                        && matches!(self.active_modal, ActiveModal::Details(DetailsTab::Manage))
                        && self.manage_card_open
                        && self.manage_card_idx == 0
                    {
                        self.update(Message::AdjustCoverCrop {
                            dz,
                            dx: 0.0,
                            dy: 0.0,
                        })
                    } else {
                        Task::none()
                    }
                }
                GamepadMsg::Nav(_) if !self.window_focused && matches!(self.active_modal,
                    ActiveModal::Downloads | ActiveModal::InstallConfirm(_)) => Task::none(),
                GamepadMsg::Nav(btn) => self.handle_nav(btn),
            },
            Message::KeyboardEvent(ev) => match ev {
                KeyEvent::KeyReleased { key, .. } => {
                    let released = match key {
                        Key::Named(Named::ArrowLeft) => Some(NavButton::Left),
                        Key::Named(Named::ArrowRight) => Some(NavButton::Right),
                        Key::Named(Named::ArrowUp) => Some(NavButton::Up),
                        Key::Named(Named::ArrowDown) => Some(NavButton::Down),
                        _ => None,
                    };
                    if let Some(dir) = released {
                        if self.held_nav_key.as_ref().map(|(d, _, _)| *d == dir).unwrap_or(false) {
                            self.held_nav_key = None;
                        }
                    }
                    Task::none()
                }
                KeyEvent::KeyPressed { key, text: typed_text, .. } => {
                    if !self.controller_connected
                        && self.detected_controller_brand != ControllerBrand::KeyboardMouse
                    {
                        self.detected_controller_brand = ControllerBrand::KeyboardMouse;
                        self.resolve_effective_brand();
                    }
                    if matches!(self.active_modal, ActiveModal::Launching)
                        && matches!(key, Key::Named(Named::Escape) | Key::Named(Named::Backspace))
                    {
                        return self.update(Message::CancelLaunching);
                    }
                    // Handle custom title text_input synthetic key
                    if matches!(key, Key::Named(Named::F24)) {
                        if let Some(s) = typed_text {
                            self.new_custom_title = s.to_string();
                        }
                        return Task::none();
                    }
                    // When typing inside native text_input in Search or AddOwnedGame, let input capture regular keys
                    if matches!(self.active_modal, ActiveModal::Search) && self.search_focus_idx == 0 {
                        match key {
                            Key::Named(Named::Escape) => return self.update(Message::CloseModal),
                            Key::Named(Named::ArrowDown) => return self.handle_nav(NavButton::Down),
                            Key::Named(Named::Enter) => return self.handle_nav(NavButton::Confirm),
                            _ => return Task::none(),
                        }
                    }
                    if matches!(self.active_modal, ActiveModal::ImportStores) {
                        match key {
                            Key::Named(Named::Escape) => {
                                return self.update(Message::CloseImportStores);
                            }
                            Key::Named(Named::ArrowUp) => return self.handle_nav(NavButton::Up),
                            Key::Named(Named::ArrowDown) => {
                                return self.handle_nav(NavButton::Down);
                            }
                            Key::Named(Named::Enter) => {
                                return self.handle_nav(NavButton::Confirm);
                            }
                            _ => return Task::none(),
                        }
                    }
                    if matches!(self.active_modal, ActiveModal::StoreAuth(_)) {
                        match key {
                            Key::Named(Named::Escape) => {
                                return self.update(Message::CloseStoreAuth);
                            }
                            Key::Named(Named::ArrowUp) => return self.handle_nav(NavButton::Up),
                            Key::Named(Named::ArrowDown) => {
                                return self.handle_nav(NavButton::Down);
                            }
                            Key::Named(Named::ArrowLeft) => {
                                return self.handle_nav(NavButton::Left);
                            }
                            Key::Named(Named::ArrowRight) => {
                                return self.handle_nav(NavButton::Right);
                            }
                            Key::Named(Named::Enter) => {
                                return self.handle_nav(NavButton::Confirm);
                            }
                            _ => return Task::none(),
                        }
                    }
                    if matches!(self.active_modal, ActiveModal::AddOwnedGame)
                        && self.add_owned_focus_idx == 0
                    {
                        match key {
                            Key::Named(Named::Escape) => {
                                return self.update(Message::CloseAddOwnedGame);
                            }
                            Key::Named(Named::ArrowDown) => {
                                return self.handle_nav(NavButton::Down);
                            }
                            Key::Named(Named::Enter) => {
                                return self.update(Message::RunAddOwnedCatalogSearch);
                            }
                            _ => return Task::none(),
                        }
                    }
                    let mapped = match key {
                        Key::Character(c) if c.eq_ignore_ascii_case("x") && matches!(self.active_modal,ActiveModal::Downloads|ActiveModal::InstallConfirm(_)) =>Some(NavButton::ActionX),
                        Key::Named(Named::Space) if matches!(self.active_modal,ActiveModal::Downloads|ActiveModal::InstallConfirm(_)) =>Some(NavButton::ActionY),
                        Key::Named(Named::ArrowLeft) => Some(NavButton::Left),
                        Key::Named(Named::ArrowRight) => Some(NavButton::Right),
                        Key::Named(Named::ArrowUp) => Some(NavButton::Up),
                        Key::Named(Named::ArrowDown) => Some(NavButton::Down),
                        Key::Named(Named::Enter) => Some(NavButton::Confirm),
                        Key::Named(Named::Escape) | Key::Named(Named::Backspace) => {
                            Some(NavButton::Back)
                        }
                        Key::Named(Named::Tab) => Some(NavButton::Menu),
                        Key::Character(c) if c.as_str() == "/" => Some(NavButton::View),
                        Key::Named(Named::F1) => Some(NavButton::Feedback),
                        Key::Named(Named::F2) => Some(NavButton::UpdateCheck),
                        Key::Named(Named::F3) => Some(NavButton::Downloads),
                        Key::Character(c) if c.eq_ignore_ascii_case("q") => {
                            Some(NavButton::PrevTab)
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("e") => {
                            Some(NavButton::NextTab)
                        }
                        _ => None,
                    };
                    if let Some(nav) = mapped {
                        if matches!(
                            nav,
                            NavButton::Up | NavButton::Down | NavButton::Left | NavButton::Right
                        ) {
                            if self
                                .held_nav_key
                                .as_ref()
                                .map(|(d, _, _)| *d == nav)
                                .unwrap_or(false)
                            {
                                return Task::none();
                            }
                            let now = Instant::now();
                            self.held_nav_key =
                                Some((nav, now, now + Duration::from_millis(280)));
                        }
                        return self.handle_nav(nav);
                    }
                    Task::none()
                }
                _ => Task::none(),
            },
            Message::KeyRepeatTick(now) => {
                if let Some((nav, started, next_fire)) = self.held_nav_key {
                    if now >= next_fire {
                        let held_ms = now.saturating_duration_since(started).as_millis();
                        let step_ms = if held_ms > 1200 { 115 } else { 150 };
                        self.held_nav_key =
                            Some((nav, started, now + Duration::from_millis(step_ms)));
                        return self.handle_nav(nav);
                    }
                }
                Task::none()
            }
            Message::LaunchEvent(ev) => match ev {
                LaunchUpdate::Started { pid } => {
                    if pid.is_some() {
                        self.playing_game_id = self.launching_cover_id.clone();
                    }
                    Task::none()
                }
                LaunchUpdate::GameReadyEnterSleep => {
                    self.active_modal = ActiveModal::None;
                    if self.config.launch.in_game_mode == InGameMode::NowPlayingHub {
                        let gid = self.launching_cover_id.clone();
                        self.playing_game_id = gid.clone();
                        self.playing_started_at = Some(Instant::now());
                        self.now_playing_tab = NowPlayingTab::Achievements;
                        self.now_playing_ach_idx = 0;
                        self.playing_initial_unlocked =
                            self.active_achievements.as_ref()
                                .filter(|_| gid.as_deref().is_some_and(|id| self.achievements_match(id)))
                                .map(|s| s.unlocked).unwrap_or(0);
                        // Keep only the active game cover & backdrop in RAM so GPU/RAM stays near 0%
                        if let Some(keep_id) = &gid {
                            self.cover_handles.retain(|(id, _), _| id == keep_id);
                        } else {
                            self.cover_handles.clear();
                        }
                        self.prev_backdrop = None;
                        self.hero_banner = None;
                        self.loading_covers.clear();
                        self.loading_hero_for = None;
                        self.loading_backdrop_for = None;
                        launcher::SLEEPING_FLAG.store(true, Ordering::SeqCst);
                        gamepad::NOW_PLAYING_ACTIVE.store(true, Ordering::SeqCst);
                        self.active_modal = ActiveModal::NowPlaying;
                        if let Some(g) = gid
                            .as_deref()
                            .and_then(|id| self.games.iter().find(|g| g.id == id))
                            .cloned()
                        {
                            return self.load_game_data(g);
                        }
                        return Task::none();
                    } else if self.config.launch.true_sleep_mode {
                        self.enter_true_sleep();
                        return window::get_oldest().and_then(|id| window::minimize(id, true));
                    }
                    Task::none()
                }
                LaunchUpdate::GameExited {
                    game_id,
                    duration_ms,
                } => {
                    let prev_unlocked = self.playing_initial_unlocked;
                    self.playing_game_id = None;
                    self.playing_started_at = None;
                    self.now_playing_ach_idx = 0;
                    gamepad::NOW_PLAYING_ACTIVE.store(false, Ordering::SeqCst);
                    self.active_modal = ActiveModal::None;
                    let was_sleeping = self.sleeping;
                    if was_sleeping {
                        self.exit_true_sleep();
                    } else {
                        launcher::SLEEPING_FLAG.store(false, Ordering::SeqCst);
                    }
                    if duration_ms >= 3_000 {
                        storage::record_session(&mut self.history, &game_id, duration_ms);
                        self.rebuild_shelves();
                    }
                    let mins = (duration_ms / 60_000).max(1);
                    let ach_delta = self
                        .active_achievements
                        .as_ref()
                        .map(|s| s.unlocked.saturating_sub(prev_unlocked))
                        .unwrap_or(0);
                    if duration_ms >= 3_000 {
                        let recap = match (self.config.language, ach_delta > 0) {
                            (Lang::En, true) => {
                                format!("Session complete · +{mins}m · +{ach_delta} achievement(s)")
                            }
                            (Lang::En, false) => format!("Session complete · +{mins}m"),
                            (Lang::It, true) => {
                                format!("Sessione conclusa · +{mins}m · +{ach_delta} nuovi obiettivi")
                            }
                            (Lang::It, false) => format!("Sessione conclusa · +{mins}m"),
                        };
                        self.show_toast(recap);
                    }
                    let mut tasks = vec![self.warmup_visible_media_task()];
                    if was_sleeping {
                        tasks.push(window::get_oldest().and_then(|id| {
                            Task::batch([
                                window::minimize(id, false),
                                window::gain_focus(id),
                            ])
                        }));
                    }
                    if let Some(g) = self.current_game_cloned() {
                        tasks.push(self.load_achievements(g, true));
                    }
                    Task::batch(tasks)
                }
                LaunchUpdate::Failed(err) => {
                    self.playing_game_id = None;
                    self.active_modal = ActiveModal::None;
                    self.exit_true_sleep();
                    let lang = self.config.language;
                    self.open_dialog(AppDialog {
                        kind: DialogKind::AmberWarning,
                        eyebrow: i18n::t(lang, "LAUNCH FAILED", "AVVIO NON RIUSCITO").to_string(),
                        title: i18n::t(lang, "Could Not Start Game", "Impossibile Avviare il Gioco")
                            .to_string(),
                        lead: err,
                        bullets: vec![],
                        path_prefix: None,
                        path_segments: vec![],
                        extra_label: None,
                        extra_action: None,
                        primary_label: None,
                        primary_action: None,
                        cancel_label: i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                    });
                    Task::none()
                }
            },
            Message::WindowEvent(ev) => {
                match ev {
                    window::Event::Focused => {
                        self.window_focused = true;
                        gamepad::WINDOW_FOCUSED.store(true, Ordering::SeqCst);
                    }
                    window::Event::Unfocused => {
                        self.window_focused = false;
                        self.held_nav_key = None;
                        gamepad::WINDOW_FOCUSED.store(false, Ordering::SeqCst);
                    }
                    _ => {}
                }
                Task::none()
            }
            Message::OpenPowerMenu => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.power_menu_focus = 0;
                self.active_modal = ActiveModal::PowerMenu;
                Task::none()
            }
            Message::ClosePowerMenu => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.power_menu_focus = 0;
                self.active_modal = ActiveModal::None;
                Task::none()
            }
            Message::MinimizeApp => {
                self.power_menu_focus = 0;
                self.active_modal = ActiveModal::None;
                window::get_oldest().and_then(|id| window::minimize(id, true))
            }
            Message::ExitApp => iced::exit(),
            Message::ToggleAchPopups => {
                self.config.launch.ach_popups_enabled = !self.config.launch.ach_popups_enabled;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetAchPopupCorner(corner) => {
                self.config.launch.ach_popup_corner = corner;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleSuppressOtherPopups => {
                let target = !self.config.launch.ach_suppress_other_popups;
                self.config.launch.ach_suppress_other_popups = target;
                let _ = storage::save_config(&self.config);
                let steam_cfg = self.config.steam.clone();
                match overlay::apply_suppress_other_store_popups(&steam_cfg, target) {
                    Ok(summary) => self.show_toast(summary),
                    Err(e) => self.show_toast(e),
                }
                Task::none()
            }
            Message::TestAchPopup => {
                let lang = self.config.language;
                let samples: [(&str, &str, &str, f32, usize, usize); 4] = [
                    (
                        "Master of the Realm",
                        "Defeat the ancient guardian without taking damage",
                        "STEAM",
                        1.8,
                        18,
                        42,
                    ),
                    (
                        "Shadow Cartographer",
                        "Uncover every hidden shrine across the kingdom",
                        "RETROACHIEVEMENTS",
                        9.4,
                        27,
                        50,
                    ),
                    (
                        "Speedrunner's Mark",
                        "Complete Act I in under 25 minutes",
                        "GOG",
                        24.6,
                        31,
                        40,
                    ),
                    (
                        "First Steps",
                        "Complete the prologue and step onto the open frontier",
                        "XBOX",
                        74.2,
                        5,
                        30,
                    ),
                ];
                let idx = (self.test_popup_cycle as usize) % samples.len();
                self.test_popup_cycle = self.test_popup_cycle.wrapping_add(1);
                let (title, desc, plat, pct, unl, tot) = samples[idx];
                if self.config.launch.ach_popup_sound {
                    sound::play(
                        UiSound::Achievement,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                }
                overlay::show_achievement_popup(overlay::PopupRequest {
                    title: title.to_string(),
                    description: desc.to_string(),
                    platform: plat.to_string(),
                    rarity_pct: Some(pct),
                    unlocked_count: unl,
                    total_count: tot,
                    corner: self.config.launch.ach_popup_corner,
                    lang,
                    icon_rgba: None,
                    duration_ms: self.config.launch.ach_popup_duration_ms,
                    glow: self.config.launch.ach_popup_glow,
                    show_rarity: self.config.launch.ach_popup_show_rarity,
                    show_desc: self.config.launch.ach_popup_show_desc,
                    show_bar: self.config.launch.ach_popup_show_bar,
                });
                Task::none()
            }
            Message::ToggleShowPerfImpact => {
                self.config.launch.show_perf_impact = !self.config.launch.show_perf_impact;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::AdjustStickDeadzone(delta) => {
                let cur = self.config.launch.stick_deadzone_pct as i16;
                let next = (cur + delta as i16).clamp(15, 75) as u8;
                self.config.launch.stick_deadzone_pct = next;
                gamepad::set_stick_deadzone_pct(next);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::TestRumble => {
                gamepad::set_rumble_enabled(self.config.launch.rumble_enabled);
                gamepad::request_rumble_test();
                self.show_toast(i18n::t(
                    self.config.language,
                    "Sent rumble pulse to connected controllers",
                    "Impulso di vibrazione inviato ai controller collegati",
                ));
                Task::none()
            }
            Message::SetControllerRemap(preset) => {
                self.config.launch.controller_remap = preset;
                gamepad::set_remap_preset(preset);
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::AutoScanTick => {
                if self.sleeping
                    || matches!(
                        self.active_modal,
                        ActiveModal::Launching | ActiveModal::NowPlaying
                    )
                {
                    return Task::none();
                }
                let cfg = self.config.clone();
                Task::perform(
                    tokio::task::spawn_blocking(move || {
                        let res = scanners::scan_all(&cfg);
                        storage::save_fast_cache(&res.games);
                        res
                    }),
                    |res| match res {
                        Ok(r) => Message::ScanCompleted(r),
                        Err(_) => Message::Noop,
                    },
                )
            }
            Message::OpenPatchNotes => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.active_modal = ActiveModal::PatchNotes;
                self.config.ui.last_seen_version = updater::APP_VERSION.to_string();
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ClosePatchNotes => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if matches!(self.active_modal, ActiveModal::PatchNotes) {
                    self.active_modal = ActiveModal::None;
                }
                self.config.ui.last_seen_version = updater::APP_VERSION.to_string();
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::RemoveKnownGame(id) => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if !self.config.ui.removed_known_games.iter().any(|r| r == &id) {
                    self.config.ui.removed_known_games.push(id.clone());
                }
                self.config
                    .custom_games
                    .retain(|cg| !(scanners::stores::custom_id(&cg.id)==id && (cg.source==GameSource::Custom || cg.uninstalled || cg.exe.trim().is_empty())));
                self.config.ui.custom_exes.remove(&id);
                self.games.retain(|g| !(g.id == id && (!g.installed || g.source==GameSource::Custom)));
                let mut known = storage::load_known_owned();
                if known.remove(&id).is_some() {
                    storage::save_known_owned(&known);
                }
                storage::save_fast_cache(&self.games);
                if self.details_game_id.as_deref() == Some(&id) {
                    self.active_modal = ActiveModal::None;
                    self.details_game_id = None;
                }
                self.rebuild_shelves();
                let _ = storage::save_config(&self.config);
                self.show_toast(i18n::t(
                    self.config.language,
                    "Removed uninstalled title from library",
                    "Gioco non installato rimosso dalla libreria",
                ));
                Task::none()
            }
            Message::SetStartupShelf(shelf_id) => {
                self.config.ui.startup_shelf = shelf_id;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetAutoScanSchedule(sched) => {
                self.config.ui.auto_scan_schedule = sched;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetSoundPack(pack) => {
                self.config.audio.sound_pack = pack;
                sound::set_sound_pack(pack);
                sound::play_pack(
                    UiSound::Confirm,
                    Some(pack),
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::PreviewSoundPack(pack) => {
                sound::play_pack(
                    UiSound::Achievement,
                    Some(pack),
                    true,
                    self.config.audio.volume.max(0.45),
                );
                Task::none()
            }
            Message::AdjustAchPopupDuration(delta_ms) => {
                let next = (self.config.launch.ach_popup_duration_ms as i64 + delta_ms)
                    .clamp(2000, 10000) as u64;
                self.config.launch.ach_popup_duration_ms = next;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetAchPopupGlow(glow) => {
                self.config.launch.ach_popup_glow = glow;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleAchPopupSound => {
                self.config.launch.ach_popup_sound = !self.config.launch.ach_popup_sound;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleAchPopupRarity => {
                self.config.launch.ach_popup_show_rarity =
                    !self.config.launch.ach_popup_show_rarity;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleAchPopupDesc => {
                self.config.launch.ach_popup_show_desc = !self.config.launch.ach_popup_show_desc;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::ToggleAchPopupBar => {
                self.config.launch.ach_popup_show_bar = !self.config.launch.ach_popup_show_bar;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::AdjustMaxPinnedAchievements(delta) => {
                let next =
                    (self.config.launch.max_pinned_achievements as i32 + delta).clamp(1, 5) as usize;
                self.config.launch.max_pinned_achievements = next;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetDefaultAchSort(sort) => {
                self.config.ui.default_ach_sort = sort;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::SetDefaultAchFilter(filter) => {
                self.config.ui.default_ach_filter = filter;
                let _ = storage::save_config(&self.config);
                Task::none()
            }
            Message::OpenAddOwnedGame => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.add_owned_query.clear();
                self.add_owned_results.clear();
                self.add_owned_loading = false;
                self.add_owned_focus_idx = 0;
                self.active_modal = ActiveModal::AddOwnedGame;
                Task::none()
            }
            Message::CloseAddOwnedGame => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if matches!(self.active_modal, ActiveModal::AddOwnedGame) {
                    self.active_modal = if self.onboarding_open {
                        ActiveModal::None
                    } else {
                        ActiveModal::Studio(StudioTab::Settings)
                    };
                }
                Task::none()
            }
            Message::AddOwnedQueryChanged(q) => {
                self.add_owned_query = q;
                self.add_owned_focus_idx = 0;
                Task::none()
            }
            Message::SetAddOwnedStore(src) => {
                sound::play(
                    UiSound::Move,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.add_owned_store = src;
                Task::none()
            }
            Message::RunAddOwnedCatalogSearch => {
                let q = self.add_owned_query.trim().to_string();
                if q.len() < 2 {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Type at least 2 letters to search online catalogs.",
                        "Scrivi almeno 2 caratteri per cercare nei cataloghi.",
                    ));
                    return Task::none();
                }
                self.add_owned_loading = true;
                self.add_owned_focus_idx = 0;
                let sgdb = self.config.wallpaper_search.steamgriddb_api_key.clone();
                Task::perform(
                    async move { media::search_online_catalog(&q, &sgdb).await },
                    Message::AddOwnedCatalogLoaded,
                )
            }
            Message::AddOwnedCatalogLoaded(items) => {
                self.add_owned_loading = false;
                self.add_owned_results = items;
                if !self.add_owned_results.is_empty() {
                    self.add_owned_focus_idx = 1;
                }
                Task::none()
            }
            Message::ConfirmAddOwnedGame(picked) => {
                let raw_title = picked
                    .as_ref()
                    .map(|p| p.title.clone())
                    .unwrap_or_else(|| self.add_owned_query.trim().to_string());
                let title = raw_title.trim().to_string();
                if title.is_empty() {
                    return Task::none();
                }
                let src = self.add_owned_store;
                let appid = picked.as_ref().and_then(|p| match src {
                    GameSource::Steam => p.steam_appid.clone(),
                    GameSource::Gog => p.gog_id.clone(),
                    _ => None,
                });
                let slug: String = title
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect();
                let slug_clean = slug.trim_matches('-').to_string();
                let src_tag = format!("{src:?}").to_ascii_lowercase();
                let id = format!(
                    "manual-owned-{}-{}",
                    src_tag,
                    if slug_clean.is_empty() {
                        "game"
                    } else {
                        slug_clean.as_str()
                    }
                );
                self.config
                    .ui
                    .removed_known_games
                    .retain(|r| r != &id);
                self.config.custom_games.retain(|cg| cg.id != id);
                self.config.custom_games.push(CustomGameConfig {
                    id: id.clone(),
                    title: title.clone(),
                    exe: String::new(),
                    args: String::new(),
                    shelf: "new".to_string(),
                    icon_path: None,
                    source: src,
                    appid,
                    uninstalled: true,
                });
                let _ = storage::save_config(&self.config);
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.active_modal = ActiveModal::None;
                self.add_owned_query.clear();
                self.add_owned_results.clear();
                self.add_owned_loading = false;
                self.add_owned_focus_idx = 0;
                self.show_toast(match self.config.language {
                    Lang::En => format!("Added \"{title}\" — fetching info, cover & wallpaper…"),
                    Lang::It => format!("Aggiunto \"{title}\" — scaricamento copertina e dettagli…"),
                });
                let gid_c = id;
                let lang = self.config.language;
                let info_task = Task::perform(
                    async move {
                        let (info, online_pal) =
                            media::fetch_online_game_info(&title, Some("pc"), lang).await;
                        let pal = online_pal.unwrap_or_else(|| {
                            media::extract_palette_from_exe_or_image(None, None, &title, "pc")
                        });
                        (gid_c, info, pal)
                    },
                    |(game_id, info, pal)| Message::GameMetaEnriched {
                        game_id,
                        info,
                        palette: Some(pal),
                    },
                );
                Task::batch([self.update(Message::RescanLibrary), info_task])
            }
            Message::OpenUninstallModal => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let sz = storage::dir_size_bytes(&storage::data_dir());
                self.uninstall_data_size = storage::format_bytes(sz);
                self.uninstall_step = UninstallStep::Choose;
                self.uninstall_focus = 0;
                self.uninstall_delete_data = false;
                self.active_modal = ActiveModal::Uninstall;
                Task::none()
            }
            Message::CloseUninstallModal => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if matches!(self.active_modal, ActiveModal::Uninstall) {
                    self.active_modal = ActiveModal::Studio(StudioTab::Settings);
                }
                Task::none()
            }
            Message::ChooseUninstallKeep => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.uninstall_delete_data = false;
                self.uninstall_step = UninstallStep::Running;
                self.uninstall_focus = 0;
                Task::none()
            }
            Message::ChooseUninstallDeleteAll => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.uninstall_step = UninstallStep::ConfirmDeleteAll;
                self.uninstall_focus = 0;
                Task::none()
            }
            Message::CancelUninstallDeleteConfirm => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.uninstall_step = UninstallStep::Choose;
                self.uninstall_focus = 1;
                Task::none()
            }
            Message::ConfirmUninstallDeleteAll => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.uninstall_delete_data = true;
                self.uninstall_step = UninstallStep::Running;
                self.uninstall_focus = 0;
                Task::none()
            }
            Message::FinishUninstallAndExit => {
                if let Err(e) =
                    launcher::spawn_self_uninstall(self.uninstall_delete_data, &storage::data_dir())
                {
                    self.show_toast(e);
                    return Task::none();
                }
                iced::exit()
            }
            Message::OpenExePicker => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                let dir = self.details_game_cloned().and_then(|g| {
                    g.install_dir
                        .as_deref()
                        .map(PathBuf::from)
                        .filter(|p| p.is_dir())
                        .or_else(|| {
                            g.exe_path
                                .as_deref()
                                .and_then(|e| Path::new(e).parent().map(|p| p.to_path_buf()))
                                .filter(|p| p.is_dir())
                        })
                });
                self.exe_picker_candidates = dir
                    .as_deref()
                    .map(launcher::scan_game_folder_exes)
                    .unwrap_or_default();
                self.exe_picker_focus = 0;
                self.manage_sub = ManageSubView::PickExe;
                Task::none()
            }
            Message::CloseExePicker => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.manage_sub = ManageSubView::Root;
                Task::none()
            }
            Message::BrowseCustomExeForGame => {
                let start_dir = self.details_game_cloned().and_then(|g| {
                    g.install_dir
                        .as_deref()
                        .map(PathBuf::from)
                        .filter(|p| p.is_dir())
                });
                let mut dlg = rfd::FileDialog::new().add_filter("Executable", &["exe"]);
                if let Some(dir) = start_dir {
                    dlg = dlg.set_directory(dir);
                }
                if let Some(picked) = dlg.pick_file() {
                    return self.update(Message::SelectCustomExeForGame(
                        picked.to_string_lossy().to_string(),
                    ));
                }
                Task::none()
            }
            Message::SelectCustomExeForGame(path) => {
                if let Some(g) = self.details_game_cloned() {
                    let fname = Path::new(&path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&path)
                        .to_string();
                    self.config.ui.custom_exes.insert(g.id, path);
                    let _ = storage::save_config(&self.config);
                    self.manage_sub = ManageSubView::Root;
                    sound::play(
                        UiSound::Confirm,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                    self.show_toast(match self.config.language {
                        Lang::En => format!("Launch executable set to {fname}"),
                        Lang::It => format!("Eseguibile impostato su {fname}"),
                    });
                }
                Task::none()
            }
            Message::ResetCustomExeForGame => {
                if let Some(g) = self.details_game_cloned() {
                    self.config.ui.custom_exes.remove(&g.id);
                    let _ = storage::save_config(&self.config);
                    self.manage_sub = ManageSubView::Root;
                    self.manage_focus_idx = self.manage_focus_idx.min(2);
                    sound::play(
                        UiSound::Confirm,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Reset to default executable",
                        "Ripristinato eseguibile predefinito",
                    ));
                }
                Task::none()
            }
            Message::OpenDownloads => {
                sound::play(
                    UiSound::Confirm,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.downloads_focus_idx = 0;
                self.active_modal = ActiveModal::Downloads;
                let mut tasks = vec![self.update(Message::DownloadsPollTick)];
                // Warm cover art for queued games so large A3 posters appear immediately
                let queued_ids: Vec<String> = self
                    .config
                    .ui
                    .pending_launcher_installs
                    .iter()
                    .map(|p| p.game_id.clone())
                    .collect();
                for gid in queued_ids {
                    if let Some(g) = self.games.iter().find(|g| g.id == gid).cloned() {
                        let desat = !g.installed;
                        let key = (g.id.clone(), desat);
                        if !self.cover_handles.contains_key(&key)
                            && !self.loading_covers.contains(&key)
                        {
                            self.loading_covers.insert(key);
                            let framing = self
                                .config
                                .ui
                                .cover_frames
                                .get(&g.id)
                                .copied()
                                .unwrap_or_default();
                            tasks.push(self.spawn_game_cover(g, framing, desat, true));
                        }
                    }
                }
                Task::batch(tasks)
            }
            Message::CloseDownloads => {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                if matches!(self.active_modal, ActiveModal::Downloads) {
                    self.active_modal = ActiveModal::None;
                }
                Task::none()
            }
            Message::DownloadsPollTick => Task::batch([self.poll_downloads(),self.observe_epic()]),
            Message::EpicObserved(token,rows)=>self.apply_epic_observation(token,rows),
            Message::SteamDispatchResult(id, sent) => self.steam_dispatch_result(id, sent),
            Message::DownloadsSample(sample) => self.apply_downloads(*sample),
            Message::DownloadAction(id,action) => self.download_action(id,action),
            Message::ToggleDetailsDlc => {
                self.details_dlc_expanded = !self.details_dlc_expanded;
                sound::play(
                    UiSound::Move,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                Task::none()
            }
            Message::OpenSteamDlcManager(appid) => {
                if downloads::valid_id(&appid) {
                    let _ = crate::platform::windows::steam_protocol(&format!(
                        "steam://nav/games/details/{appid}"
                    ));
                    sound::play(
                        UiSound::Confirm,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                }
                Task::none()
            }
            Message::InstallSteamDesktop(background) => self.begin_steam(background),
            Message::EpicFinished(token,status) => self.finish_epic(token,status),
            Message::RetryPendingLauncher(game_id) => {
                let Some(pending) = self
                    .config
                    .ui
                    .pending_launcher_installs
                    .iter()
                    .find(|p| p.game_id == game_id)
                    .cloned()
                else {
                    return Task::none();
                };
                if pending.source == GameSource::Epic {
                    return self.update(Message::InstallPendingGameNow(game_id));
                }
                if let Some(info) = launcher::store_launcher_info(pending.source) {
                    let res = launcher::open_launcher_download(pending.source);
                    match res {
                        Ok(_) => {
                            self.pending_launcher_failed.remove(&game_id);
                            self.show_toast(match self.config.language {
                                Lang::En => format!("Retrying {} installer…", info.name),
                                Lang::It => format!("Riprovo installer {}…", info.name),
                            });
                        }
                        Err(e) => {
                            self.pending_launcher_failed
                                .insert(game_id, e.to_string());
                            self.show_toast(e.to_string());
                        }
                    }
                }
                Task::none()
            }
            Message::RemovePendingLauncher(game_id) => {
                if self.epic.running(&game_id) {
                    self.show_toast(self.epic.running_label(self.config.language));
                    return Task::none()
                }
                self.epic.last.remove(&game_id);
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.pending_launcher_failed.remove(&game_id);
                self.config
                    .ui
                    .pending_launcher_installs
                    .retain(|p| p.game_id != game_id);
                let _ = storage::save_config(&self.config);
                let total = self.config.ui.pending_launcher_installs.len()
                    + self.active_downloads.len()
                    + self.completed_downloads.len();
                self.downloads_focus_idx = self.downloads_focus_idx.min(total.saturating_sub(1));
                Task::none()
            }
            Message::InstallPendingGameNow(game_id) => {
                let Some(pending) = self
                    .config
                    .ui
                    .pending_launcher_installs
                    .iter()
                    .find(|p| p.game_id == game_id)
                    .cloned()
                else {
                    return Task::none();
                };
                if self.games.iter().any(|g| g.id == game_id && g.source == pending.source && !g.installed && (g.source != GameSource::Epic || g.appid == pending.appid)) {
                    return self.update(Message::OpenInstallConfirm(game_id));
                }
                self.show_toast(i18n::t(self.config.language, "Refresh your library to check this game.", "Aggiorna la libreria per controllare questo gioco."));
                Task::none()
            }
            Message::OpenSteamDownloadsPage => {
                if providers::dispatch(GameSource::Steam,&self.config.steam,providers::Command::Manage).is_err() {
                    self.show_toast(i18n::t(self.config.language,"Could not open Steam.","Impossibile aprire Steam."));
                }
                Task::none()
            }
            Message::RestartSteamAndApplySuppression => {
                let steam_cfg = self.config.steam.clone();
                let target = self.config.launch.ach_suppress_other_popups;
                self.show_toast(i18n::t(
                    self.config.language,
                    "Restarting Steam & applying popup settings…",
                    "Riavvio di Steam per applicare le notifiche…",
                ));
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            overlay::restart_steam_and_apply_suppression_blocking(&steam_cfg, target)
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::SteamSuppressionApplied,
                )
            }
            Message::SteamSuppressionApplied(res) => {
                match res {
                    Ok(msg) | Err(msg) => self.show_toast(msg),
                }
                Task::none()
            }
            Message::CancelLaunching => {
                if matches!(self.active_modal, ActiveModal::Launching) {
                    self.active_modal = ActiveModal::None;
                    self.exit_true_sleep();
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Launch cancelled",
                        "Avvio annullato",
                    ));
                }
                Task::none()
            }
            Message::RefreshFeedbackIssues => {
                if self.feedback_loading {
                    return Task::none();
                }
                self.feedback_loading = true;
                self.feedback_error = None;
                let tok = self.config.ui.github_token.clone();
                Task::perform(
                    async move { updater::fetch_github_issues(Some(tok.as_str())).await },
                    Message::FeedbackIssuesLoaded,
                )
            }
            Message::FeedbackIssuesLoaded(res) => {
                self.feedback_loading = false;
                match res {
                    Ok(issues) => {
                        self.feedback_issues = issues;
                        self.feedback_error = None;
                    }
                    Err(e) => {
                        self.feedback_error = Some(e);
                    }
                }
                Task::none()
            }
            Message::SetFeedbackFilter(filter) => {
                self.feedback_filter = filter;
                Task::none()
            }
            Message::ToggleFeedbackIssueState(num, currently_open) => {
                let tok = self.config.ui.github_token.clone();
                if tok.trim().is_empty() {
                    self.show_toast(i18n::t(
                        self.config.language,
                        "Set a GitHub Token first to close/reopen issues",
                        "Imposta prima un Token GitHub per chiudere/riaprire i ticket",
                    ));
                    return Task::none();
                }
                let next_state = if currently_open { "closed" } else { "open" };
                Task::perform(
                    async move { updater::update_github_issue_state(num, next_state, &tok).await },
                    Message::FeedbackIssueUpdated,
                )
            }
            Message::FeedbackIssueUpdated(res) => {
                match res {
                    Ok(updated) => {
                        if let Some(slot) = self
                            .feedback_issues
                            .iter_mut()
                            .find(|it| it.number == updated.number)
                        {
                            *slot = updated;
                        }
                        self.show_toast(i18n::t(
                            self.config.language,
                            "GitHub issue status updated",
                            "Stato del ticket GitHub aggiornato",
                        ));
                    }
                    Err(e) => self.show_toast(e),
                }
                Task::none()
            }
            Message::OpenFeedbackUrl(url) => {
                launcher::open_url(&url);
                Task::none()
            }
            Message::OpenInstallConfirm(gid) => {
                let Some(game) = self.games.iter().find(|g| g.id == gid).cloned() else {
                    return Task::none();
                };
                if game.source == GameSource::Epic && !game.installed {
                    return self.open_epic(&game)
                }
                if game.installed || self.prompt_for_launcher(&game) {
                    return Task::none();
                }
                if providers::for_game(&game).install==provider_core::Support::Unavailable {
                    self.show_toast(i18n::t(self.config.language,"No installer available. Check the original location or rescan.","Installazione non disponibile. Controlla il percorso o ripeti la scansione."));
                    return Task::none();
                }
                if self.active_downloads.iter().any(|r|r.phase=="Handoff" && r.library_id()==gid) {
                    return self.update(Message::OpenDownloads);
                }
                let drives = launcher::enumerate_install_drives(&self.config, game.source);
                let d_len = drives.len();
                self.install_confirm_drives = drives;
                self.install_confirm_drive_idx = 0;
                self.install_confirm_estimated_bytes = game.size_bytes;
                let need_size_fetch = game.size_bytes == 0
                    && game.source == GameSource::Steam
                    && game.appid.as_deref().map(|s| !s.is_empty()).unwrap_or(false);
                self.install_confirm_size_loading = need_size_fetch;
                self.install_confirm_focus = d_len + if game.source==GameSource::Steam {4} else {3};
                self.active_modal = ActiveModal::InstallConfirm(gid.clone());

                let mut tasks = Vec::new();
                if need_size_fetch {
                    if let Some(appid) = game.appid.clone() {
                        let req_gid = gid;
                        tasks.push(Task::perform(
                            async move {
                                (
                                    req_gid,
                                    scanners::steam::fetch_steam_estimated_size_bytes(&appid).await,
                                )
                            },
                            |(game_id, bytes)| Message::InstallSizeFetched { game_id, bytes },
                        ));
                    }
                }
                let key = (game.id.clone(), false);
                if !self.cover_handles.contains_key(&key) && !self.loading_covers.contains(&key) {
                    self.loading_covers.insert(key);
                    let framing = self
                        .config
                        .ui
                        .cover_frames
                        .get(&game.id)
                        .copied()
                        .unwrap_or_default();
                    tasks.push(self.spawn_game_cover(game, framing, false, true));
                }
                Task::batch(tasks)
            }
            Message::InstallSizeFetched { game_id, bytes } => {
                self.install_confirm_size_loading = false;
                if let Some(b) = bytes.filter(|&v| v > 0) {
                    if matches!(&self.active_modal, ActiveModal::InstallConfirm(id) if id == &game_id)
                    {
                        self.install_confirm_estimated_bytes = b;
                    }
                    if let Some(g) = self.games.iter_mut().find(|g| g.id == game_id && !g.installed) {
                        g.size_bytes = b;
                    }
                }
                Task::none()
            }
            Message::CloseInstallConfirm => {
                if matches!(self.active_modal, ActiveModal::InstallConfirm(_)) {
                    self.active_modal = ActiveModal::None;
                }
                Task::none()
            }
            Message::SelectInstallDrive(idx) => {
                if idx < self.install_confirm_drives.len() {
                    self.install_confirm_drive_idx = idx;
                }
                Task::none()
            }
            Message::ToggleInstallDesktopShortcut(v) => {
                self.install_confirm_desktop_shortcut = v;
                Task::none()
            }
            Message::ToggleInstallStartShortcut(v) => {
                self.install_confirm_start_shortcut = v;
                Task::none()
            }
            Message::ConfirmInstallGame => {
                let ActiveModal::InstallConfirm(gid) = self.active_modal.clone() else {
                    return Task::none();
                };
                let Some(game) = self.games.iter().find(|g| g.id == gid).cloned() else {
                    self.active_modal = ActiveModal::None;
                    return Task::none();
                };
                if game.source == GameSource::Epic && !game.installed {
                    return self.open_epic(&game)
                }
                if game.installed || self.prompt_for_launcher(&game) {
                    self.active_modal = ActiveModal::None;
                    return Task::none();
                }
                let lang = self.config.language;
                if game.source == GameSource::Steam {
                    return self.begin_steam(true);
                }
                let res=providers::dispatch(game.source,&self.config.steam,providers::Command::Handoff{
                    game:&game,desktop:self.install_confirm_desktop_shortcut,start:self.install_confirm_start_shortcut
                });
                if let Err(e) = res {
                    self.open_dialog(AppDialog {
                        kind: DialogKind::AmberWarning,
                        eyebrow: i18n::t(lang, "INSTALL ERROR", "ERRORE INSTALLAZIONE")
                            .to_string(),
                        title: game.title.clone(),
                        lead: e,
                        bullets: vec![],
                        path_prefix: None,
                        path_segments: vec![],
                        extra_label: None,
                        extra_action: None,
                        primary_label: None,
                        primary_action: None,
                        cancel_label: i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                    });
                    return Task::none();
                }
                if self.config.ui.pending_launcher_installs.iter().any(|p| p.game_id == gid) {
                    let _ = self.update(Message::RemovePendingLauncher(gid));
                }
                self.active_modal = ActiveModal::None;
                self.record_handoff(&game);
                self.show_toast(match lang {
                    Lang::En => format!("Install request sent for {}.", game.title),
                    Lang::It => format!("Richiesta di installazione inviata per {}.", game.title),
                });
                Task::none()
            }
            Message::RequestUninstallGame(gid) => {
                if let Some(id) = gid.strip_prefix("steam-") {
                    if self.downloads.requests.contains_key(id)
                        || self.active_downloads.iter().any(|d| d.provider==provider_core::ProviderId::Steam && d.appid == id)
                    {
                        return self.update(Message::OpenDownloads);
                    }
                }
                if self.uninstall_in_progress.is_some() {
                    return Task::none();
                }
                let Some(game) = self.games.iter().find(|g| g.id == gid).cloned() else {
                    return Task::none();
                };
                let lang = self.config.language;
                if providers::for_game(&game).remove==provider_core::Support::Unavailable {
                    self.show_toast(i18n::t(lang,"Uninstall is unavailable for this source.","Disinstallazione non disponibile per questa fonte."));
                    return Task::none();
                }
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.open_dialog(AppDialog {
                    kind: DialogKind::Danger,
                    eyebrow: i18n::t(lang, "UNINSTALL GAME", "DISINSTALLA GIOCO")
                        .to_string(),
                    title: match lang {
                        Lang::En => format!("Uninstall {}?", game.title),
                        Lang::It => format!("Disinstallare {}?", game.title),
                    },
                    lead: if game.source == GameSource::Epic {
                        i18n::t(lang, "Open the Epic Games library. Remove the game there, then rescan in Gameshelf.", "Apri la libreria Epic Games. Disinstalla il gioco e ripeti la scansione in Gameshelf.")
                    } else if game.source == GameSource::Gog {
                        i18n::t(lang, "Open Windows Installed apps. Remove the game there, then rescan in Gameshelf.", "Apri App installate di Windows. Disinstalla il gioco e ripeti la scansione in Gameshelf.")
                    } else if game.source == GameSource::Steam {
                        i18n::t(lang, "Steam will remove this game from this PC. You can reinstall it from your library.", "Steam rimuoverà il gioco da questo PC. Potrai reinstallarlo dalla libreria.")
                    } else { i18n::t(
                        lang,
                        "Removes the game files from your PC right from Gameshelf without opening external launchers. Your library entry stays ready to reinstall later.",
                        "Rimuove i file del gioco dal PC direttamente da Gameshelf senza aprire altri launcher. Il gioco resterà nella libreria pronto da reinstallare.",
                    ) }.to_string(),
                    bullets: game
                        .install_dir
                        .as_ref()
                        .map(|d| {
                            vec![(
                                i18n::t(lang, "Install folder", "Cartella").to_string(),
                                d.clone(),
                            )]
                        })
                        .unwrap_or_default(),
                    path_prefix: None,
                    path_segments: vec![],
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(if matches!(game.source, GameSource::Epic | GameSource::Gog) {
                        i18n::t(lang, "OPEN", "APRI")
                    } else { i18n::t(lang, "UNINSTALL", "DISINSTALLA") }.to_string()),
                    primary_action: Some(DialogAction::ConfirmUninstallGame(game.id)),
                    cancel_label: i18n::t(lang, "CANCEL", "ANNULLA").to_string(),
                });
                Task::none()
            }
            Message::GameUninstallFinished {
                game_id,
                title,
                result,
            } => {
                self.uninstall_in_progress = None;
                let lang = self.config.language;
                match result {
                    Ok(()) => {
                        if let Some(g) = self.games.iter_mut().find(|g| g.id == game_id) {
                            g.installed = false;
                            g.install_dir = None;
                            g.size_bytes = 0;
                        }
                        self.completed_downloads.retain(|d| d.game_id != game_id);
                        let total = self.config.ui.pending_launcher_installs.len() + self.active_downloads.len() + self.completed_downloads.len();
                        self.downloads_focus_idx = self.downloads_focus_idx.min(total.saturating_sub(1));
                        self.rebuild_shelves();
                        self.show_toast(match lang {
                            Lang::En => format!("{title} uninstalled — kept in library"),
                            Lang::It => format!("{title} disinstallato — mantenuto in libreria"),
                        });
                    }
                    Err(e) => {
                        self.open_dialog(AppDialog {
                            kind: DialogKind::AmberWarning,
                            eyebrow: i18n::t(
                                lang,
                                "UNINSTALL FAILED",
                                "DISINSTALLAZIONE NON RIUSCITA",
                            )
                            .to_string(),
                            title,
                            lead: e,
                            bullets: vec![],
                            path_prefix: None,
                            path_segments: vec![],
                            extra_label: None,
                            extra_action: None,
                            primary_label: None,
                            primary_action: None,
                            cancel_label: i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                        });
                    }
                }
                Task::none()
            }
            Message::Noop => Task::none(),
        }
    }

    pub fn enter_true_sleep(&mut self) {
        self.held_nav_key = None;
        self.sleeping = true;
        launcher::SLEEPING_FLAG.store(true, Ordering::SeqCst);
        gamepad::NOW_PLAYING_ACTIVE.store(false, Ordering::SeqCst);
        // Release decoded RGBA image buffers immediately so RAM/VRAM drops to minimum
        self.cover_handles.clear();
        self.backdrop = None;
        self.prev_backdrop = None;
        self.hero_banner = None;
        self.ach_icons.clear();
        self.loading_covers.clear();
        self.loading_backdrop_for = None;
        self.loading_hero_for = None;
        self.loading_ach_icons.clear();
        storage::log_line("Entered True Sleep Mode (GPU loop halted, cached textures freed)");
    }

    pub fn exit_true_sleep(&mut self) {
        self.sleeping = false;
        launcher::SLEEPING_FLAG.store(false, Ordering::SeqCst);
        storage::log_line("Exited True Sleep Mode");
    }

    fn prompt_for_launcher(&mut self, game: &Game) -> bool {
        let lang = self.config.language;
        if let Some(info) = launcher::store_launcher_info(game.source) {
            if !launcher::is_store_launcher_installed(game.source) {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.dialog_focus_idx = 1;
                self.active_dialog = Some(AppDialog {
                    kind: DialogKind::AmberWarning,
                    eyebrow: i18n::t(
                        lang,
                        "LAUNCHER REQUIRED · PREREQUISITE",
                        "LAUNCHER RICHIESTO · PREREQUISITO",
                    )
                    .to_string(),
                    title: match lang {
                        Lang::En => format!("{} Not Installed", info.name),
                        Lang::It => format!("{} non installato", info.name),
                    },
                    lead: match lang {
                        Lang::En => format!(
                            "To install {}, this PC needs {} first. Open the official download page and queue {}?",
                            game.title, info.name, game.title
                        ),
                        Lang::It => format!(
                            "Per installare {}, serve prima {}. Vuoi aprire la pagina ufficiale di download e mettere {} in coda?",
                            game.title, info.name, game.title
                        ),
                    },
                    bullets: vec![],
                    path_prefix: Some(i18n::t(lang, "Flow", "Flusso").to_string()),
                    path_segments: vec![
                        info.name.to_string(),
                        game.title.clone(),
                    ],
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(
                        i18n::t(
                            lang,
                            "DOWNLOAD LAUNCHER & QUEUE GAME",
                            "SCARICA LAUNCHER E METTI IN CODA",
                        )
                        .to_string(),
                    ),
                    primary_action: Some(DialogAction::DownloadMissingLauncher {
                        game_id: game.id.clone(),
                        game_title: game.title.clone(),
                        source: game.source,
                        appid: game.appid.clone(),
                    }),
                    cancel_label: i18n::t(lang, "CANCEL", "ANNULLA").to_string(),
                });
                return true;
            }
        }
        false
    }

    fn start_launch_game(&mut self, game: Game) -> Task<Message> {
        if game.source==GameSource::Steam && game.appid.as_ref().is_some_and(|id|
            self.downloads.requests.contains_key(id) ||
            self.active_downloads.iter().any(|d| d.provider==provider_core::ProviderId::Steam && &d.appid==id && d.phase!="Missing")) {
            return self.update(Message::OpenDownloads)
        }
        if !game.installed {
            let lang = self.config.language;
            if game.source==GameSource::Custom && game.exe_path.is_some(){
                return Task::perform(async move{
                    tokio::task::spawn_blocking(||rfd::FileDialog::new()
                        .add_filter("Executable",&["exe"]).pick_file().map(|p|p.to_string_lossy().to_string())).await.ok().flatten()
                },move |path|Message::RelocateCustom(game.id.clone(),path));
            }
            if game.source == GameSource::Emulator {
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.dialog_focus_idx = 0;
                self.active_dialog = Some(AppDialog {
                    kind: DialogKind::AmberWarning,
                    eyebrow: i18n::t(lang,"MISSING FILES","FILE MANCANTI").to_string(),
                    title: game.title.clone(),
                    lead: i18n::t(lang,"Check the emulator executable and the game file in your configured folders.","Controlla il programma e il file del gioco nelle cartelle configurate.").to_owned(),
                    bullets: vec![(
                        i18n::t(lang, "Manual restore", "Ripristino manuale").to_string(),
                        i18n::t(
                            lang,
                            "Place your dumped ROM/NSP/ISO file back inside your watched ROM folder and press RESCAN NOW.",
                            "Rimetti il file ROM/NSP/ISO nella tua cartella ROM monitorata e premi SCANSIONA ORA.",
                        )
                        .to_string(),
                    )],
                    path_prefix: Some(i18n::t(lang, "Open in", "Apri in").to_string()),
                    path_segments: vec![
                        i18n::t(lang, "Settings", "Impostazioni").to_string(),
                        i18n::t(lang, "Emulators & Scan", "Emulatori e Scansione").to_string(),
                    ],
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(
                        i18n::t(lang, "GO TO EMULATORS", "VAI A EMULATORI").to_string(),
                    ),
                    primary_action: Some(DialogAction::OpenSettingsSection(
                        SettingsSection::Emulators,
                    )),
                    cancel_label: i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                });
                return Task::none();
            }
            return self.update(Message::OpenInstallConfirm(game.id));
        } else {
            let missing_on_disk = match game.source {
                GameSource::Steam => game
                    .appid
                    .as_deref()
                    .map(|id| !scanners::steam::is_steam_game_still_installed(&self.config.steam, id))
                    .unwrap_or(false),
                GameSource::Emulator => scanners::emulators::missing_rom(&game)
                    || game.exe_path.as_deref().is_none_or(|p|!Path::new(p).is_file()),
                _ => game.exe_path.as_deref().is_some_and(|p|!Path::new(p).is_file()),
            };
            if missing_on_disk {
                let lang = self.config.language;
                if let Some(g) = self.games.iter_mut().find(|g| g.id == game.id) {
                    g.installed = false;
                }
                self.rebuild_shelves();
                sound::play(
                    UiSound::Back,
                    self.config.audio.sound_enabled,
                    self.config.audio.volume,
                );
                self.dialog_focus_idx = 1;
                self.open_dialog(AppDialog {
                    kind: DialogKind::AmberWarning,
                    eyebrow: i18n::t(lang, "MISSING FILES", "FILE MANCANTI").to_string(),
                    title: i18n::t(lang, "Game Not Installed", "Gioco Non Installato").to_string(),
                    lead: match lang {
                        Lang::En => format!(
                            "{} appears to have been uninstalled or its files are missing on this PC.",
                            game.title
                        ),
                        Lang::It => format!(
                            "{} sembra essere stato disinstallato oppure i file non sono più presenti su questo PC.",
                            game.title
                        ),
                    },
                    bullets: vec![],
                    path_prefix: None,
                    path_segments: vec![],
                    extra_label: None,
                    extra_action: None,
                    primary_label: Some(i18n::t(lang, "INSTALL", "INSTALLA").to_string()),
                    primary_action: Some(DialogAction::InstallMissingGame(game.id.clone())),
                    cancel_label: i18n::t(lang, "CLOSE", "CHIUDI").to_string(),
                });
                return Task::none();
            }
        }

        sound::play(
            UiSound::Launch,
            self.config.audio.sound_enabled,
            self.config.audio.volume,
        );
        self.launching_title = game.title.clone();
        self.launching_cover_id = Some(game.id.clone());
        self.launch_phase = 0.0;
        if game.installed {
            self.active_modal = ActiveModal::Launching;
        }
        let cfg = self.config.clone();
        Task::run(
            iced::stream::channel(16, move |mut tx| async move {
                let (m_tx, mut m_rx) = tokio::sync::mpsc::unbounded_channel::<LaunchUpdate>();
                std::thread::spawn(move || {
                    let mut emit = |ev| { let _ = m_tx.send(ev); };
                    if let Err(message)=providers::dispatch(game.source,&cfg.steam,providers::Command::Launch{game:&game,config:&cfg,emit:&mut emit}){
                        emit(LaunchUpdate::Failed(message));
                    }
                });
                while let Some(ev) = m_rx.recv().await {
                    let _ = tx.try_send(ev);
                }
            }),
            Message::LaunchEvent,
        )
    }

    fn jump_to_game_by_id(&mut self, id: &str) {
        for (s_idx, sh) in self.shelves.iter().enumerate() {
            if let Some(g_idx) = sh.games.iter().position(|g| g.id == id) {
                if !sh.id.eq("home") || self.shelves.len() == 1 {
                    self.active_shelf_idx = s_idx;
                    self.selected_game_idx = g_idx;
                    return;
                }
            }
        }
        if let Some(sh) = self.shelves.first() {
            if let Some(g_idx) = sh.games.iter().position(|g| g.id == id) {
                self.active_shelf_idx = 0;
                self.selected_game_idx = g_idx;
            }
        }
    }

    pub fn handle_nav(&mut self, btn: NavButton) -> Task<Message> {
        if let Some(dlg) = self.active_dialog.clone() {
            let mut order: Vec<usize> = Vec::with_capacity(3);
            if dlg.extra_action.is_some() {
                order.push(2);
            }
            order.push(0);
            if dlg.primary_action.is_some() {
                order.push(1);
            }
            match btn {
                NavButton::Back => return self.update(Message::DismissDialog),
                NavButton::Left | NavButton::Up => {
                    let pos = order.iter().position(|&id| id == self.dialog_focus_idx).unwrap_or(0);
                    if pos > 0 {
                        self.dialog_focus_idx = order[pos - 1];
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    }
                }
                NavButton::Right | NavButton::Down => {
                    let pos = order.iter().position(|&id| id == self.dialog_focus_idx).unwrap_or(0);
                    if pos + 1 < order.len() {
                        self.dialog_focus_idx = order[pos + 1];
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    }
                }
                NavButton::Confirm => {
                    return if dlg.primary_action.is_some() && self.dialog_focus_idx == 1 {
                        self.update(Message::TriggerDialogPrimary)
                    } else if dlg.extra_action.is_some() && self.dialog_focus_idx == 2 {
                        self.update(Message::TriggerDialogExtra)
                    } else {
                        self.update(Message::DismissDialog)
                    };
                }
                _ => {}
            }
            return Task::none();
        }
        if self.todo_notice.is_some() {
            if matches!(btn, NavButton::Back | NavButton::Confirm) {
                return self.update(Message::DismissTodoNotice);
            }
            return Task::none();
        }
        if btn == NavButton::Feedback
            && !matches!(
                self.active_modal,
                ActiveModal::Launching | ActiveModal::Keyboard(_)
            )
        {
            return self.update(Message::OpenFeedbackDialog);
        }
        if btn == NavButton::UpdateCheck
            && !matches!(
                self.active_modal,
                ActiveModal::Launching | ActiveModal::Keyboard(_) | ActiveModal::NowPlaying
            )
        {
            return if self.available_update.is_some() {
                self.update(Message::OpenUpdateDialog)
            } else {
                self.update(Message::CheckForUpdates)
            };
        }
        if btn == NavButton::Downloads
            && !self.onboarding_open
            && !matches!(
                self.active_modal,
                ActiveModal::Launching
                    | ActiveModal::Keyboard(_)
                    | ActiveModal::NowPlaying
                    | ActiveModal::StoreAuth(_)
                    | ActiveModal::ImportStores
            )
        {
            return if matches!(self.active_modal, ActiveModal::Downloads) {
                self.update(Message::CloseDownloads)
            } else {
                self.update(Message::OpenDownloads)
            };
        }
        if self.onboarding_open
            && !matches!(
                self.active_modal,
                ActiveModal::Keyboard(_)
                    | ActiveModal::StoreAuth(_)
                    | ActiveModal::ImportStores
                    | ActiveModal::AddOwnedGame
            )
        {
            match btn {
                NavButton::Back => {
                    return if self.onboarding_step > 0 {
                        self.update(Message::OnboardingSetStep(self.onboarding_step - 1))
                    } else {
                        self.update(Message::OnboardingSkip)
                    };
                }
                NavButton::Confirm => {
                    return if self.onboarding_step < 2 {
                        self.update(Message::OnboardingSetStep(self.onboarding_step + 1))
                    } else {
                        self.update(Message::OnboardingFinish)
                    };
                }
                NavButton::Left | NavButton::Right if self.onboarding_step == 1 => {
                    self.onboarding_step2_focus ^= 1;
                    sound::play(
                        UiSound::Move,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                }
                NavButton::Up if self.onboarding_step == 1 => {
                    if self.onboarding_step2_focus >= 2 {
                        self.onboarding_step2_focus -= 2;
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                }
                NavButton::Down if self.onboarding_step == 1 => {
                    if self.onboarding_step2_focus < 4 {
                        self.onboarding_step2_focus += 2;
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                }
                NavButton::ActionX if self.onboarding_step == 1 => {
                    return match self.onboarding_step2_focus {
                        0 => self.update(Message::ConnectSteamBrowser),
                        1 => self.update(Message::OpenStoreAuth(StoreAuthProvider::Epic)),
                        2 => self.update(Message::OpenStoreAuth(StoreAuthProvider::Gog)),
                        3 => self.update(Message::ToggleXbox(!self.config.stores.xbox)),
                        4 => self.update(Message::OpenImportStores),
                        _ => self.update(Message::ToggleAutoEmulators(
                            !self.config.emulators.auto_detect,
                        )),
                    };
                }
                NavButton::Up if self.onboarding_step == 2 && !self.pc_scan_results.is_empty() => {
                    self.pc_scan_focus = self.pc_scan_focus.saturating_sub(1);
                }
                NavButton::Down
                    if self.onboarding_step == 2 && !self.pc_scan_results.is_empty() =>
                {
                    self.pc_scan_focus =
                        (self.pc_scan_focus + 1).min(self.pc_scan_results.len() - 1);
                }
                NavButton::ActionX if self.onboarding_step == 2 => {
                    if let Some(c) = self.pc_scan_results.get(self.pc_scan_focus) {
                        let cid = c.id.clone();
                        return self.update(Message::TogglePcScanCandidate(cid));
                    }
                }
                NavButton::ActionY if self.onboarding_step == 2 => {
                    return self.update(Message::StartPcScan);
                }
                NavButton::Left | NavButton::Right if self.onboarding_step == 0 => {
                    let next_lang = match self.config.language {
                        Lang::En => Lang::It,
                        Lang::It => Lang::En,
                    };
                    return self.update(Message::SetLanguage(next_lang));
                }
                _ => {}
            }
            return Task::none();
        }
        match self.active_modal.clone() {
            ActiveModal::None => self.nav_shelf(btn),
            ActiveModal::Details(tab) => self.nav_details(tab, btn),
            ActiveModal::Studio(tab) => self.nav_studio(tab, btn),
            ActiveModal::Search => self.nav_search(btn),
            ActiveModal::PcScan => self.nav_pc_scan(btn),
            ActiveModal::Keyboard(_) => self.nav_keyboard(btn),
            ActiveModal::Launching => match btn {
                NavButton::Back => self.update(Message::CancelLaunching),
                _ => Task::none(),
            },
            ActiveModal::NowPlaying => {
                let playing_game = self
                    .playing_game_id
                    .as_deref()
                    .and_then(|gid| self.games.iter().find(|g| g.id == gid))
                    .or_else(|| self.current_game())
                    .cloned();
                match btn {
                    NavButton::PrevTab => {
                        self.update(Message::SetNowPlayingTab(NowPlayingTab::Achievements))
                    }
                    NavButton::NextTab => {
                        self.update(Message::SetNowPlayingTab(NowPlayingTab::Info))
                    }
                    NavButton::Up if self.now_playing_tab == NowPlayingTab::Achievements => {
                        self.now_playing_ach_idx = self.now_playing_ach_idx.saturating_sub(1);
                        Task::none()
                    }
                    NavButton::Down if self.now_playing_tab == NowPlayingTab::Achievements => {
                        let len = playing_game
                            .as_ref()
                            .map(|g| ui::now_playing::pinnable_achievements(self, g).len())
                            .unwrap_or(0);
                        if len > 0 {
                            self.now_playing_ach_idx = (self.now_playing_ach_idx + 1).min(len - 1);
                        }
                        Task::none()
                    }
                    NavButton::Confirm if self.now_playing_tab == NowPlayingTab::Achievements => {
                        let target = playing_game.as_ref().and_then(|g| {
                            ui::now_playing::pinnable_achievements(self, g)
                                .get(self.now_playing_ach_idx)
                                .map(|a| (g.id.clone(), a.id.clone()))
                        });
                        if let Some((gid, aid)) = target {
                            return self.update(Message::TogglePinAchievement(gid, aid));
                        }
                        Task::none()
                    }
                    NavButton::ActionX => self.update(Message::MinimizeWindow),
                    NavButton::Back => self.update(Message::ExitNowPlayingView),
                    _ => Task::none(),
                }
            }
            ActiveModal::PowerMenu => match btn {
                NavButton::Up => {
                    self.power_menu_focus = if self.power_menu_focus == 0 {
                        2
                    } else {
                        self.power_menu_focus - 1
                    };
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    Task::none()
                }
                NavButton::Down => {
                    self.power_menu_focus = (self.power_menu_focus + 1) % 3;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    Task::none()
                }
                NavButton::Confirm => match self.power_menu_focus {
                    0 => self.update(Message::ClosePowerMenu),
                    1 => self.update(Message::MinimizeApp),
                    _ => self.update(Message::ExitApp),
                },
                NavButton::Back => self.update(Message::ClosePowerMenu),
                _ => Task::none(),
            },
            ActiveModal::PatchNotes => match btn {
                NavButton::Back | NavButton::Confirm | NavButton::Menu => {
                    self.update(Message::ClosePatchNotes)
                }
                _ => Task::none(),
            },
            ActiveModal::AddOwnedGame => {
                let res_len = self.add_owned_results.len();
                let max_idx = if self.add_owned_query.trim().is_empty() {
                    res_len
                } else {
                    res_len + 1
                };
                match btn {
                    NavButton::Back => self.update(Message::CloseAddOwnedGame),
                    NavButton::ActionY => {
                        self.update(Message::OpenKeyboard(KeyboardTarget::AddOwnedGameQuery))
                    }
                    NavButton::Left | NavButton::Right => {
                        let stores = [
                            GameSource::Epic,
                            GameSource::Gog,
                            GameSource::Ubisoft,
                            GameSource::Ea,
                            GameSource::Xbox,
                            GameSource::Steam,
                            GameSource::Custom,
                        ];
                        let cur = stores
                            .iter()
                            .position(|&s| s == self.add_owned_store)
                            .unwrap_or(0);
                        let next = if matches!(btn, NavButton::Right) {
                            (cur + 1) % stores.len()
                        } else {
                            (cur + stores.len() - 1) % stores.len()
                        };
                        self.update(Message::SetAddOwnedStore(stores[next]))
                    }
                    NavButton::Up => {
                        self.add_owned_focus_idx = self.add_owned_focus_idx.saturating_sub(1);
                        Task::none()
                    }
                    NavButton::Down => {
                        if self.add_owned_focus_idx < max_idx {
                            self.add_owned_focus_idx += 1;
                        }
                        Task::none()
                    }
                    NavButton::Confirm => {
                        if self.add_owned_focus_idx == 0 {
                            self.update(Message::RunAddOwnedCatalogSearch)
                        } else if self.add_owned_focus_idx <= res_len {
                            let picked = self
                                .add_owned_results
                                .get(self.add_owned_focus_idx - 1)
                                .cloned();
                            self.update(Message::ConfirmAddOwnedGame(picked))
                        } else {
                            self.update(Message::ConfirmAddOwnedGame(None))
                        }
                    }
                    _ => Task::none(),
                }
            }
            ActiveModal::StoreAuth(provider) => match btn {
                NavButton::Back => self.update(Message::CloseStoreAuth),
                NavButton::ActionY
                    if matches!(self.store_auth_phase, StoreAuthPhase::Error(_))
                        && self.store_auth_show_manual =>
                {
                    self.update(Message::OpenKeyboard(KeyboardTarget::StoreAuthCode))
                }
                NavButton::Up | NavButton::Left => {
                    let count = match &self.store_auth_phase {
                        StoreAuthPhase::SigningIn => 2,
                        StoreAuthPhase::Syncing | StoreAuthPhase::Done { .. } => 1,
                        StoreAuthPhase::AccountMenu => 3,
                        StoreAuthPhase::Error(_) => {
                            if self.store_auth_show_manual { 5 } else { 2 }
                        }
                    };
                    if count > 1 {
                        self.store_auth_focus = if self.store_auth_focus == 0 {
                            count - 1
                        } else {
                            self.store_auth_focus - 1
                        };
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                    Task::none()
                }
                NavButton::Down | NavButton::Right => {
                    let count = match &self.store_auth_phase {
                        StoreAuthPhase::SigningIn => 2,
                        StoreAuthPhase::Syncing | StoreAuthPhase::Done { .. } => 1,
                        StoreAuthPhase::AccountMenu => 3,
                        StoreAuthPhase::Error(_) => {
                            if self.store_auth_show_manual { 5 } else { 2 }
                        }
                    };
                    if count > 1 {
                        self.store_auth_focus = (self.store_auth_focus + 1) % count;
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                    Task::none()
                }
                NavButton::Confirm => match self.store_auth_phase.clone() {
                    StoreAuthPhase::SigningIn => {
                        if self.store_auth_focus == 0 {
                            self.update(Message::CloseStoreAuth)
                        } else {
                            self.update(Message::StartStoreWebAuth(provider))
                        }
                    }
                    StoreAuthPhase::Syncing => self.update(Message::CloseStoreAuth),
                    StoreAuthPhase::Done { .. } => self.update(Message::CloseStoreAuth),
                    StoreAuthPhase::AccountMenu => match self.store_auth_focus {
                        0 => self.update(Message::StartStoreWebAuth(provider)),
                        1 => self.update(Message::UnlinkStoreAccount(provider)),
                        _ => self.update(Message::CloseStoreAuth),
                    },
                    StoreAuthPhase::Error(_) => match self.store_auth_focus {
                        0 => self.update(Message::StartStoreWebAuth(provider)),
                        2 if self.store_auth_show_manual => {
                            self.update(Message::OpenStoreAuthBrowser)
                        }
                        3 if self.store_auth_show_manual => {
                            self.update(Message::OpenKeyboard(KeyboardTarget::StoreAuthCode))
                        }
                        4 if self.store_auth_show_manual => self.update(Message::SubmitStoreAuth),
                        _ => self.update(Message::CloseStoreAuth),
                    },
                },
                _ => Task::none(),
            },
            ActiveModal::ImportStores => match btn {
                NavButton::Back => self.update(Message::CloseImportStores),
                NavButton::Up => {
                    self.import_stores_focus = if self.import_stores_focus == 0 {
                        2
                    } else {
                        self.import_stores_focus - 1
                    };
                    sound::play(
                        UiSound::Move,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                    Task::none()
                }
                NavButton::Down => {
                    self.import_stores_focus = (self.import_stores_focus + 1) % 3;
                    sound::play(
                        UiSound::Move,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                    Task::none()
                }
                NavButton::ActionY if self.import_stores_focus == 2 => {
                    self.update(Message::OpenAddOwnedGame)
                }
                NavButton::Confirm => match self.import_stores_focus {
                    0 => self.update(Message::ImportFromPlaynite),
                    1 => self.update(Message::ImportFromGalaxy),
                    _ => self.update(Message::ScanLocalStoreCaches),
                },
                _ => Task::none(),
            },
            ActiveModal::Uninstall => match btn {
                NavButton::Back => match self.uninstall_step {
                    UninstallStep::ConfirmDeleteAll => {
                        self.update(Message::CancelUninstallDeleteConfirm)
                    }
                    _ => self.update(Message::CloseUninstallModal),
                },
                NavButton::Left | NavButton::Right | NavButton::Up | NavButton::Down => {
                    if !matches!(self.uninstall_step, UninstallStep::Running) {
                        self.uninstall_focus = if self.uninstall_focus == 0 { 1 } else { 0 };
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                    Task::none()
                }
                NavButton::Confirm => match self.uninstall_step {
                    UninstallStep::Choose => {
                        if self.uninstall_focus == 0 {
                            self.update(Message::ChooseUninstallKeep)
                        } else {
                            self.update(Message::ChooseUninstallDeleteAll)
                        }
                    }
                    UninstallStep::ConfirmDeleteAll => {
                        if self.uninstall_focus == 0 {
                            self.update(Message::CancelUninstallDeleteConfirm)
                        } else {
                            self.update(Message::ConfirmUninstallDeleteAll)
                        }
                    }
                    UninstallStep::Running => self.update(Message::FinishUninstallAndExit),
                },
                _ => Task::none(),
            },
            ActiveModal::Downloads => {
                let p_len = self.config.ui.pending_launcher_installs.len();
                let a_len = self.active_downloads.len();
                let c_len = self.completed_downloads.len();
                let total = p_len + a_len + c_len;
                match btn {
                    NavButton::Back => self.update(Message::CloseDownloads),
                    NavButton::PrevTab => {
                        self.active_modal = ActiveModal::None;
                        let last = self.shelves.len().saturating_sub(1);
                        self.update(Message::SelectShelf(last))
                    }
                    NavButton::NextTab => {
                        self.active_modal = ActiveModal::None;
                        self.update(Message::SelectShelf(0))
                    }
                    NavButton::Up => {
                        if total > 0 {
                            self.downloads_focus_idx = if self.downloads_focus_idx == 0 {
                                total - 1
                            } else {
                                self.downloads_focus_idx - 1
                            };
                            sound::play(
                                UiSound::Move,
                                self.config.audio.sound_enabled,
                                self.config.audio.volume,
                            );
                        }
                        iced::widget::scrollable::snap_to(
                            iced::widget::scrollable::Id::new("download-list"),
                            iced::widget::scrollable::RelativeOffset{x:0.,y:self.downloads_focus_idx as f32 / total.saturating_sub(1).max(1) as f32})
                    }
                    NavButton::Down => {
                        if total > 0 {
                            self.downloads_focus_idx = (self.downloads_focus_idx + 1) % total;
                            sound::play(
                                UiSound::Move,
                                self.config.audio.sound_enabled,
                                self.config.audio.volume,
                            );
                        }
                        iced::widget::scrollable::snap_to(
                            iced::widget::scrollable::Id::new("download-list"),
                            iced::widget::scrollable::RelativeOffset{x:0.,y:self.downloads_focus_idx as f32 / total.saturating_sub(1).max(1) as f32})
                    }
                    NavButton::ActionX => {
                        if let Some(c) = self.downloads_focus_idx.checked_sub(p_len + a_len)
                            .and_then(|i| self.completed_downloads.get(i)) {
                            self.update(Message::RequestUninstallGame(c.game_id.clone()))
                        } else {
                            self.download_key(1)
                        }
                    }
                    NavButton::ActionY => {
                        if let Some(p) = self
                            .config
                            .ui
                            .pending_launcher_installs
                            .get(self.downloads_focus_idx)
                        {
                            let gid = p.game_id.clone();
                            self.update(Message::RemovePendingLauncher(gid))
                        } else if self.downloads_focus_idx < p_len + a_len {
                            self.download_key(2)
                        } else if let Some((job, act)) =
                            downloads::steam_queue_action(&self.active_downloads)
                        {
                            self.update(Message::DownloadAction(job, act))
                        } else {
                            Task::none()
                        }
                    }
                    NavButton::Confirm => {
                        let idx = self.downloads_focus_idx;
                        if idx < p_len {
                            let p = self.config.ui.pending_launcher_installs[idx].clone();
                            if p.source==GameSource::Epic {
                                return self.update(Message::InstallPendingGameNow(p.game_id))
                            }
                            if self.pending_launcher_failed.contains_key(&p.game_id)
                                || !launcher::is_store_launcher_installed(p.source)
                            {
                                self.update(Message::RetryPendingLauncher(p.game_id))
                            } else {
                                self.update(Message::InstallPendingGameNow(p.game_id))
                            }
                        } else if idx < p_len + a_len {
                            self.download_key(0)
                        } else if let Some(c) = self.completed_downloads.get(idx - p_len - a_len) {
                            if self.uninstall_in_progress.as_deref() == Some(&c.game_id) {
                                return Task::none();
                            }
                            let gid = c.game_id.clone();
                            self.update(Message::LaunchGameById(gid))
                        } else {
                            Task::none()
                        }
                    }
                    _ => Task::none(),
                }
            }
            ActiveModal::InstallConfirm(_) => {
                let d_len = self.install_confirm_drives.len();
                let steam=matches!(&self.active_modal,ActiveModal::InstallConfirm(id) if self.games.iter().any(|g|&g.id==id && g.source==GameSource::Steam));
                let total = d_len + if steam {5} else {4};
                match btn {
                    NavButton::Back => self.update(Message::CloseInstallConfirm),
                    NavButton::ActionX if steam => self.update(Message::InstallSteamDesktop(false)),
                    NavButton::Up => {
                        self.install_confirm_focus = if self.install_confirm_focus == 0 {
                            total - 1
                        } else {
                            self.install_confirm_focus - 1
                        };
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Down => {
                        self.install_confirm_focus = (self.install_confirm_focus + 1) % total;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Left | NavButton::Right => {
                        if self.install_confirm_focus == d_len {
                            self.install_confirm_focus = d_len + 1;
                        } else if self.install_confirm_focus == d_len + 1 {
                            self.install_confirm_focus = d_len;
                        } else if self.install_confirm_focus >= d_len+2 {
                            let n=total-d_len-2;
                            let step=if btn==NavButton::Right {1} else {n-1};
                            self.install_confirm_focus=d_len+2+(self.install_confirm_focus-d_len-2+step)%n;
                        } else if d_len > 1 {
                            let forward = matches!(btn, NavButton::Right);
                            let next_d = if forward {
                                (self.install_confirm_drive_idx + 1) % d_len
                            } else if self.install_confirm_drive_idx == 0 {
                                d_len - 1
                            } else {
                                self.install_confirm_drive_idx - 1
                            };
                            self.install_confirm_drive_idx = next_d;
                        }
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Confirm => {
                        let idx = self.install_confirm_focus;
                        if idx < d_len {
                            self.update(Message::SelectInstallDrive(idx))
                        } else if idx == d_len {
                            let next = !self.install_confirm_desktop_shortcut;
                            self.update(Message::ToggleInstallDesktopShortcut(next))
                        } else if idx == d_len + 1 {
                            let next = !self.install_confirm_start_shortcut;
                            self.update(Message::ToggleInstallStartShortcut(next))
                        } else if idx == d_len + 2 {
                            self.update(Message::CloseInstallConfirm)
                        } else if steam && idx==d_len+4 {
                            self.update(Message::InstallSteamDesktop(true))
                        } else if steam && idx==d_len+3 {
                            self.update(Message::InstallSteamDesktop(false))
                        } else {
                            self.update(Message::ConfirmInstallGame)
                        }
                    }
                    _ => Task::none(),
                }
            }
        }
    }

    fn nav_shelf(&mut self, btn: NavButton) -> Task<Message> {
        let has_ach = self
            .shelves
            .get(self.active_shelf_idx)
            .map(|s| {
                s.is_new_games
                    || self
                        .active_achievements
                        .as_ref()
                        .map(|a| a.total > 0)
                        .unwrap_or(false)
            })
            .unwrap_or(false);

        match btn {
            NavButton::Left => {
                if self.shelf_focus == ShelfFocus::Achievements {
                    self.shelf_focus = ShelfFocus::Details;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    Task::none()
                } else {
                    self.update(Message::StepGame(-1))
                }
            }
            NavButton::Right => {
                if self.shelf_focus == ShelfFocus::Details && has_ach {
                    self.shelf_focus = ShelfFocus::Achievements;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    Task::none()
                } else {
                    self.update(Message::StepGame(1))
                }
            }
            NavButton::Down => {
                if self.shelf_focus == ShelfFocus::Cover {
                    self.shelf_focus = ShelfFocus::Details;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                }
                Task::none()
            }
            NavButton::Up => {
                if self.shelf_focus != ShelfFocus::Cover {
                    self.shelf_focus = ShelfFocus::Cover;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                }
                Task::none()
            }
            NavButton::PrevTab => {
                let len = self.shelves.len();
                if len > 0 {
                    if self.active_shelf_idx > 0 {
                        return self.update(Message::SelectShelf(self.active_shelf_idx - 1));
                    }
                    return self.update(Message::OpenDownloads);
                }
                Task::none()
            }
            NavButton::NextTab => {
                let len = self.shelves.len();
                if len > 0 {
                    if self.active_shelf_idx + 1 < len {
                        return self.update(Message::SelectShelf(self.active_shelf_idx + 1));
                    }
                    return self.update(Message::OpenDownloads);
                }
                Task::none()
            }
            NavButton::View => self.update(Message::OpenSearch),
            NavButton::Menu => self.update(Message::ToggleTopBars),
            NavButton::Downloads => self.update(Message::OpenDownloads),
            NavButton::Confirm => match self.shelf_focus {
                ShelfFocus::Cover => self.update(Message::LaunchSelected),
                ShelfFocus::Achievements => self.update(Message::OpenDetails(DetailsTab::Achievements)),
                ShelfFocus::Details => self.update(Message::OpenDetails(DetailsTab::Info)),
            },
            NavButton::ActionY => self.update(Message::OpenDetails(DetailsTab::Info)),
            NavButton::ActionX => {
                if let Some(g) = self.current_game() {
                    return self.update(Message::ToggleFavorite(g.id.clone()));
                }
                Task::none()
            }
            NavButton::Back => {
                if self.shelf_focus != ShelfFocus::Cover {
                    self.shelf_focus = ShelfFocus::Cover;
                    Task::none()
                } else {
                    self.update(Message::OpenPowerMenu)
                }
            }
            NavButton::Feedback | NavButton::UpdateCheck => Task::none(),
        }
    }

    fn nav_details(&mut self, tab: DetailsTab, btn: NavButton) -> Task<Message> {
        if tab == DetailsTab::Achievements && self.ach_sort_menu_open {
            match btn {
                NavButton::Back | NavButton::ActionX => {
                    self.ach_sort_menu_open = false;
                    sound::play(UiSound::Back, self.config.audio.sound_enabled, self.config.audio.volume);
                }
                NavButton::Up => {
                    self.ach_sort_dropdown_idx = if self.ach_sort_dropdown_idx == 0 {
                        3
                    } else {
                        self.ach_sort_dropdown_idx - 1
                    };
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                }
                NavButton::Down => {
                    self.ach_sort_dropdown_idx = (self.ach_sort_dropdown_idx + 1) % 4;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                }
                NavButton::Confirm => {
                    let chosen = [
                        AchSort::UnlockedRarest,
                        AchSort::Rarest,
                        AchSort::MostCommon,
                        AchSort::Name,
                    ][self.ach_sort_dropdown_idx.min(3)];
                    sound::play(UiSound::Confirm, self.config.audio.sound_enabled, self.config.audio.volume);
                    return self.update(Message::SetAchSort(chosen));
                }
                _ => {}
            }
            return Task::none();
        }

        if tab == DetailsTab::Manage && self.manage_hide_confirm {
            match btn {
                NavButton::Back => return self.update(Message::CancelHideGame),
                NavButton::Left | NavButton::Up => {
                    if self.manage_hide_confirm_idx != 0 {
                        self.manage_hide_confirm_idx = 0;
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                }
                NavButton::Right | NavButton::Down => {
                    if self.manage_hide_confirm_idx != 1 {
                        self.manage_hide_confirm_idx = 1;
                        sound::play(
                            UiSound::Move,
                            self.config.audio.sound_enabled,
                            self.config.audio.volume,
                        );
                    }
                }
                NavButton::Confirm => {
                    return if self.manage_hide_confirm_idx == 1 {
                        self.update(Message::ConfirmHideGame)
                    } else {
                        self.update(Message::CancelHideGame)
                    };
                }
                _ => {}
            }
            return Task::none();
        }

        if tab == DetailsTab::Manage && self.cover_crop_editing {
            match btn {
                NavButton::Back | NavButton::Confirm | NavButton::ActionX => {
                    return self.update(Message::ToggleCoverCropEdit);
                }
                NavButton::Left => {
                    return self.update(Message::AdjustCoverCrop {
                        dz: 0.0,
                        dx: -0.10,
                        dy: 0.0,
                    });
                }
                NavButton::Right => {
                    return self.update(Message::AdjustCoverCrop {
                        dz: 0.0,
                        dx: 0.10,
                        dy: 0.0,
                    });
                }
                NavButton::Up => {
                    return self.update(Message::AdjustCoverCrop {
                        dz: 0.0,
                        dx: 0.0,
                        dy: -0.10,
                    });
                }
                NavButton::Down => {
                    return self.update(Message::AdjustCoverCrop {
                        dz: 0.0,
                        dx: 0.0,
                        dy: 0.10,
                    });
                }
                NavButton::PrevTab => {
                    return self.update(Message::AdjustCoverCrop {
                        dz: -0.15,
                        dx: 0.0,
                        dy: 0.0,
                    });
                }
                NavButton::NextTab => {
                    return self.update(Message::AdjustCoverCrop {
                        dz: 0.15,
                        dx: 0.0,
                        dy: 0.0,
                    });
                }
                NavButton::ActionY => return self.update(Message::ResetCoverCrop),
                _ => {}
            }
            return Task::none();
        }

        if tab == DetailsTab::Manage
            && self.manage_card_open
            && self.manage_card_idx == 3
            && self.manage_sub == ManageSubView::PickExe
        {
            let total = self.exe_picker_candidates.len() + 1;
            match btn {
                NavButton::Back => return self.update(Message::CloseExePicker),
                NavButton::Up => {
                    self.exe_picker_focus = if self.exe_picker_focus == 0 {
                        total - 1
                    } else {
                        self.exe_picker_focus - 1
                    };
                    sound::play(
                        UiSound::Move,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                }
                NavButton::Down => {
                    self.exe_picker_focus = (self.exe_picker_focus + 1) % total;
                    sound::play(
                        UiSound::Move,
                        self.config.audio.sound_enabled,
                        self.config.audio.volume,
                    );
                }
                NavButton::Confirm => {
                    if let Some((_, full, _)) =
                        self.exe_picker_candidates.get(self.exe_picker_focus).cloned()
                    {
                        return self.update(Message::SelectCustomExeForGame(full));
                    } else {
                        return self.update(Message::BrowseCustomExeForGame);
                    }
                }
                _ => {}
            }
            return Task::none();
        }

        match btn {
            NavButton::Back => {
                if tab == DetailsTab::Manage && self.manage_card_open {
                    return self.update(Message::CloseManageCard);
                }
                self.update(Message::CloseModal)
            }
            NavButton::PrevTab => {
                let next = match tab {
                    DetailsTab::Info => DetailsTab::Manage,
                    DetailsTab::Achievements => DetailsTab::Info,
                    DetailsTab::Manage => DetailsTab::Achievements,
                };
                self.update(Message::SwitchDetailsTab(next))
            }
            NavButton::NextTab => {
                let next = match tab {
                    DetailsTab::Info => DetailsTab::Achievements,
                    DetailsTab::Achievements => DetailsTab::Manage,
                    DetailsTab::Manage => DetailsTab::Info,
                };
                self.update(Message::SwitchDetailsTab(next))
            }
            NavButton::ActionY => {
                if let Some(g) = self.details_game() {
                    return self.update(Message::ToggleFavorite(g.id.clone()));
                }
                Task::none()
            }
            NavButton::ActionX if tab == DetailsTab::Manage => {
                if !self.manage_card_open {
                    match self.manage_card_idx {
                        0 => {
                            if let Some(g) = self.details_game() {
                                let cur = self
                                    .config
                                    .ui
                                    .cover_frames
                                    .get(&g.id)
                                    .copied()
                                    .unwrap_or_default();
                                let next = match cur {
                                    CoverFraming::Cover => CoverFraming::Top,
                                    CoverFraming::Top => CoverFraming::Contain,
                                    CoverFraming::Contain => CoverFraming::Cover,
                                };
                                sound::play(
                                    UiSound::Confirm,
                                    self.config.audio.sound_enabled,
                                    self.config.audio.volume,
                                );
                                return self.update(Message::SetCoverFraming(next));
                            }
                        }
                        1 => {
                            sound::play(
                                UiSound::Confirm,
                                self.config.audio.sound_enabled,
                                self.config.audio.volume,
                            );
                            return self.update(Message::DiscoverWallpaper);
                        }
                        3 => {
                            if self.details_game().is_some() {
                                return self.update(Message::RequestHideGame);
                            }
                        }
                        _ => {}
                    }
                } else if self.manage_card_idx == 0 {
                    return self.update(Message::ToggleCoverCropEdit);
                } else if self.manage_card_idx == 1 && self.manage_focus_idx < self.wallpapers.len() {
                    if let Some(wp) = self.wallpapers.get(self.manage_focus_idx).cloned() {
                        return self.update(Message::DeleteWallpaper(wp.key));
                    }
                }
                Task::none()
            }
            NavButton::ActionX if tab == DetailsTab::Info => {
                if let Some(appid) = self
                    .details_game()
                    .filter(|g| g.source == GameSource::Steam && !g.info.catalog_dlc.is_empty())
                    .and_then(|g| g.appid.clone())
                {
                    return self.update(Message::OpenSteamDlcManager(appid));
                }
                Task::none()
            }
            NavButton::Confirm if tab == DetailsTab::Info => {
                if self
                    .details_game()
                    .is_some_and(|g| !g.info.catalog_dlc.is_empty())
                {
                    return self.update(Message::ToggleDetailsDlc);
                }
                Task::none()
            }
            NavButton::ActionX if tab == DetailsTab::Achievements => {
                sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                self.update(Message::ToggleAchSortMenu)
            }
            NavButton::Confirm if tab == DetailsTab::Achievements && self.ach_sort_focused => {
                sound::play(UiSound::Confirm, self.config.audio.sound_enabled, self.config.audio.volume);
                self.update(Message::ToggleAchSortMenu)
            }
            NavButton::Down => {
                match tab {
                    DetailsTab::Achievements => {
                        if self.ach_sort_focused {
                            self.ach_sort_focused = false;
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                            return Task::none();
                        }
                        let count = self
                            .active_achievements
                            .as_ref()
                            .map(|s| crate::ui::details::filtered_sorted_achievements(self, s).len())
                            .unwrap_or(0);
                        if count > 0 {
                            let next = (self.ach_focus_idx + 1).min(count - 1);
                            if next != self.ach_focus_idx {
                                self.ach_focus_idx = next;
                                self.anim_last_tick = Instant::now();
                                sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                                let y = (self.ach_focus_idx as f32 * 84.0 - 168.0).max(0.0);
                                return iced::widget::scrollable::scroll_to(
                                    self.ach_scroll_id.clone(),
                                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                                );
                            }
                        }
                    }
                    DetailsTab::Manage if self.manage_card_open => {
                        let max_idx = self.manage_open_max_idx();
                        let prev = self.manage_focus_idx;
                        self.manage_focus_idx = (self.manage_focus_idx + 1).min(max_idx);
                        if self.manage_focus_idx != prev {
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        }
                    }
                    DetailsTab::Info => return iced::widget::scrollable::scroll_by(
                        iced::widget::scrollable::Id::new("details-overview"),
                        iced::widget::scrollable::AbsoluteOffset{x:0.,y:100.}),
                    DetailsTab::Manage => {}
                }
                Task::none()
            }
            NavButton::Up => {
                match tab {
                    DetailsTab::Achievements => {
                        if self.ach_focus_idx > 0 {
                            self.ach_focus_idx -= 1;
                            self.anim_last_tick = Instant::now();
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                            let y = (self.ach_focus_idx as f32 * 84.0 - 168.0).max(0.0);
                            return iced::widget::scrollable::scroll_to(
                                self.ach_scroll_id.clone(),
                                iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                            );
                        } else if !self.ach_sort_focused {
                            self.ach_sort_focused = true;
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        }
                    }
                    DetailsTab::Manage if self.manage_card_open => {
                        let prev = self.manage_focus_idx;
                        self.manage_focus_idx = self.manage_focus_idx.saturating_sub(1);
                        if self.manage_focus_idx != prev {
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        }
                    }
                    DetailsTab::Info => return iced::widget::scrollable::scroll_by(
                        iced::widget::scrollable::Id::new("details-overview"),
                        iced::widget::scrollable::AbsoluteOffset{x:0.,y:-100.}),
                    DetailsTab::Manage => {}
                }
                Task::none()
            }
            NavButton::Left if tab == DetailsTab::Manage => {
                if !self.manage_card_open {
                    let prev = self.manage_card_idx;
                    self.manage_card_idx = self.manage_card_idx.saturating_sub(1);
                    if self.manage_card_idx != prev {
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    }
                } else {
                    let prev = self.manage_focus_idx;
                    self.manage_focus_idx = self.manage_focus_idx.saturating_sub(1);
                    if self.manage_focus_idx != prev {
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    }
                }
                Task::none()
            }
            NavButton::Right if tab == DetailsTab::Manage => {
                if !self.manage_card_open {
                    let prev = self.manage_card_idx;
                    self.manage_card_idx = (self.manage_card_idx + 1).min(3);
                    if self.manage_card_idx != prev {
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    }
                } else {
                    let max_idx = self.manage_open_max_idx();
                    let prev = self.manage_focus_idx;
                    self.manage_focus_idx = (self.manage_focus_idx + 1).min(max_idx);
                    if self.manage_focus_idx != prev {
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    }
                }
                Task::none()
            }
            NavButton::Left if tab == DetailsTab::Achievements => {
                if self.ach_sort_focused {
                    self.ach_sort_focused = false;
                    return self.update(Message::SetAchFilter(AchFilter::Locked));
                }
                match self.ach_filter {
                    AchFilter::All => {
                        self.ach_sort_focused = true;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    AchFilter::Unlocked => self.update(Message::SetAchFilter(AchFilter::All)),
                    AchFilter::Locked => self.update(Message::SetAchFilter(AchFilter::Unlocked)),
                }
            }
            NavButton::Right if tab == DetailsTab::Achievements => {
                if self.ach_sort_focused {
                    self.ach_sort_focused = false;
                    return self.update(Message::SetAchFilter(AchFilter::All));
                }
                match self.ach_filter {
                    AchFilter::All => self.update(Message::SetAchFilter(AchFilter::Unlocked)),
                    AchFilter::Unlocked => self.update(Message::SetAchFilter(AchFilter::Locked)),
                    AchFilter::Locked => {
                        self.ach_sort_focused = true;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                }
            }
            NavButton::Confirm if tab == DetailsTab::Manage => {
                if !self.manage_card_open {
                    return self.update(Message::OpenManageCard(self.manage_card_idx));
                }
                let Some(g) = self.details_game_cloned() else {
                    return Task::none();
                };
                let wp_len = self.wallpapers.len();
                let cat_len = self.config.ui.categories.len();
                match (self.manage_card_idx, self.manage_focus_idx) {
                    (0, 0) => self.update(Message::ImportCoverDialog),
                    (0, 1) => self.update(Message::DiscoverCover),
                    (0, 2) => self.update(Message::SetCoverFraming(CoverFraming::Cover)),
                    (0, 3) => self.update(Message::SetCoverFraming(CoverFraming::Top)),
                    (0, 4) => self.update(Message::SetCoverFraming(CoverFraming::Contain)),
                    (0, 5) => self.update(Message::ToggleCoverCropEdit),
                    (0, 6) => self.update(Message::ResetCoverCrop),
                    (0, 7) => self.update(Message::ResetCustomCover),
                    (1, idx) if idx < wp_len => {
                        if let Some(wp) = self.wallpapers.get(idx).cloned() {
                            self.update(Message::SelectWallpaper(wp.key))
                        } else {
                            Task::none()
                        }
                    }
                    (1, idx) if idx == wp_len => self.update(Message::DiscoverWallpaper),
                    (1, idx) if idx == wp_len + 1 => self.update(Message::ImportWallpaperDialog),
                    (2, idx) if idx < cat_len => {
                        if let Some(cat) = self.config.ui.categories.get(idx).cloned() {
                            self.update(Message::ToggleGameInCategory(cat.id, g.id))
                        } else {
                            Task::none()
                        }
                    }
                    (2, idx) if idx == cat_len => {
                        self.update(Message::OpenKeyboard(KeyboardTarget::NewCategory))
                    }
                    (3, 0) => self.update(Message::OpenKeyboard(KeyboardTarget::RenameGame(g.id))),
                    (3, 1) => self.update(Message::OpenInstallFolder),
                    (3, 2) if g.installed => self.update(Message::OpenExePicker),
                    (3, 2) => self.update(Message::RequestHideGame),
                    (3, 3) if g.installed && self.config.ui.custom_exes.contains_key(&g.id) => {
                        self.update(Message::ResetCustomExeForGame)
                    }
                    (3, 3) if g.installed => self.update(Message::RequestHideGame),
                    (3, 3) if !g.installed => self.update(Message::RemoveKnownGame(g.id)),
                    (3, 4) if g.installed && self.config.ui.custom_exes.contains_key(&g.id) => {
                        self.update(Message::RequestHideGame)
                    }
                    (3, 4 | 5) if g.installed && g.source==GameSource::Custom => self.update(Message::RemoveKnownGame(g.id)),
                    (3, 4) if g.installed => self.update(Message::RequestUninstallGame(g.id)),
                    (3, 5) if g.installed && self.config.ui.custom_exes.contains_key(&g.id) => {
                        self.update(Message::RequestUninstallGame(g.id))
                    }
                    _ => Task::none(),
                }
            }
            _ => Task::none(),
        }
    }

    fn manage_open_max_idx(&self) -> usize {
        match self.manage_card_idx {
            0 => {
                let has_custom = self
                    .details_game()
                    .map(|g| self.config.ui.custom_covers.contains_key(&g.id))
                    .unwrap_or(false);
                if has_custom { 7 } else { 6 }
            }
            1 => self.wallpapers.len() + 1,
            2 => self.config.ui.categories.len(),
            _ => {
                let (installed, has_custom_exe) = self
                    .details_game()
                    .map(|g| {
                        (
                            g.installed,
                            self.config.ui.custom_exes.contains_key(&g.id),
                        )
                    })
                    .unwrap_or((false, false));
                if installed {
                    let last = if has_custom_exe { 5 } else { 4 };
                    if self.details_game().is_some_and(|g|g.source!=GameSource::Custom && providers::for_game(g).remove==provider_core::Support::Unavailable) {last-1} else {last}
                } else {
                    3
                }
            }
        }
    }

    fn nav_studio(&mut self, _tab: StudioTab, btn: NavButton) -> Task<Message> {
        use ui::studio::{is_quick_toggle_item, section_items, selected_item, stage_control_count};

        if matches!(btn, NavButton::Menu) {
            return self.update(Message::CloseModal);
        }

        let sections = SettingsSection::ALL;
        let sec_idx = sections
            .iter()
            .position(|&s| s == self.studio_section)
            .unwrap_or(0);

        match btn {
            NavButton::PrevTab => {
                let prev = (sec_idx + sections.len() - 1) % sections.len();
                self.studio_exit_focused = false;
                sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                return self.update(Message::SelectSettingsSection(sections[prev]));
            }
            NavButton::NextTab => {
                let next = (sec_idx + 1) % sections.len();
                self.studio_exit_focused = false;
                sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                return self.update(Message::SelectSettingsSection(sections[next]));
            }
            _ => {}
        }

        match self.studio_pane {
            StudioPane::Categories if self.studio_exit_focused => match btn {
                NavButton::Back => {
                    self.studio_exit_focused = false;
                    self.update(Message::CloseModal)
                }
                NavButton::Up => {
                    self.studio_exit_focused = false;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    self.update(Message::SelectSettingsSection(sections[sections.len() - 1]))
                }
                NavButton::Down => {
                    self.studio_exit_focused = false;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    self.update(Message::SelectSettingsSection(sections[0]))
                }
                NavButton::Right => {
                    self.studio_exit_focused = false;
                    self.studio_pane = StudioPane::Items;
                    self.studio_stage_idx = 0;
                    sound::play(UiSound::Confirm, self.config.audio.sound_enabled, self.config.audio.volume);
                    Task::none()
                }
                NavButton::Confirm => self.update(Message::RequestExitApp),
                _ => Task::none(),
            },
            StudioPane::Categories => match btn {
                NavButton::Back => self.update(Message::CloseModal),
                NavButton::Up => {
                    if sec_idx == 0 {
                        self.studio_exit_focused = true;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    } else {
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        self.update(Message::SelectSettingsSection(sections[sec_idx - 1]))
                    }
                }
                NavButton::Down => {
                    if sec_idx + 1 >= sections.len() {
                        self.studio_exit_focused = true;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    } else {
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        self.update(Message::SelectSettingsSection(sections[sec_idx + 1]))
                    }
                }
                NavButton::Right | NavButton::Confirm => {
                    self.studio_pane = StudioPane::Items;
                    self.studio_stage_idx = 0;
                    sound::play(UiSound::Confirm, self.config.audio.sound_enabled, self.config.audio.volume);
                    Task::none()
                }
                _ => Task::none(),
            },
            StudioPane::Items => {
                let items = section_items(self.studio_section);
                let len = items.len().max(1);
                self.studio_item_idx = self.studio_item_idx.min(len - 1);
                let item = items[self.studio_item_idx];
                match btn {
                    NavButton::Left | NavButton::Back => {
                        self.studio_pane = StudioPane::Categories;
                        sound::play(UiSound::Back, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Up => {
                        self.store_auth_inline = None;
                        self.studio_item_idx = if self.studio_item_idx == 0 {
                            len - 1
                        } else {
                            self.studio_item_idx - 1
                        };
                        self.studio_stage_idx = 0;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Down => {
                        self.store_auth_inline = None;
                        self.studio_item_idx = (self.studio_item_idx + 1) % len;
                        self.studio_stage_idx = 0;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Confirm if is_quick_toggle_item(item) => {
                        self.activate_stage_control(item, 0)
                    }
                    NavButton::Right | NavButton::Confirm => {
                        self.studio_pane = StudioPane::Stage;
                        self.studio_stage_idx = 0;
                        sound::play(UiSound::Confirm, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    _ => Task::none(),
                }
            }
            StudioPane::Stage => {
                let item = selected_item(self);
                let count = stage_control_count(self, item).max(1);
                self.studio_stage_idx = self.studio_stage_idx.min(count - 1);
                let idx = self.studio_stage_idx;
                match btn {
                    NavButton::Back => {
                        if self.store_auth_inline.is_some() {
                            return self.update(Message::CloseStoreAuth);
                        }
                        self.studio_pane = StudioPane::Items;
                        sound::play(UiSound::Back, self.config.audio.sound_enabled, self.config.audio.volume);
                        Task::none()
                    }
                    NavButton::Up => {
                        if count > 1 {
                            self.studio_stage_idx = if idx == 0 { count - 1 } else { idx - 1 };
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        }
                        Task::none()
                    }
                    NavButton::Down => {
                        if count > 1 {
                            self.studio_stage_idx = (idx + 1) % count;
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        }
                        Task::none()
                    }
                    NavButton::Left | NavButton::Right => {
                        let forward = matches!(btn, NavButton::Right);
                        if let Some(task) = self.adjust_stage_control(item, idx, forward) {
                            sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                            return task;
                        }
                        if !forward {
                            self.studio_pane = StudioPane::Items;
                            sound::play(UiSound::Back, self.config.audio.sound_enabled, self.config.audio.volume);
                        }
                        Task::none()
                    }
                    NavButton::Confirm => self.activate_stage_control(item, idx),
                    _ => Task::none(),
                }
            }
        }
    }

    fn adjust_stage_control(
        &mut self,
        item: ui::studio::StudioItem,
        stage_idx: usize,
        forward: bool,
    ) -> Option<Task<Message>> {
        use ui::studio::StudioItem;
        let delta: i16 = if forward { 1 } else { -1 };
        match item {
            StudioItem::CoverSize if stage_idx == 0 => {
                let v = ((self.config.appearance.cover_size as i16) + delta * 5).clamp(75, 135) as u16;
                Some(self.update(Message::SetCoverSize(v)))
            }
            StudioItem::CornerRadius if stage_idx == 0 => {
                let v = ((self.config.appearance.radius as i16) + delta * 2).clamp(4, 30) as u16;
                Some(self.update(Message::SetRadius(v)))
            }
            StudioItem::CardSpacing if stage_idx == 0 => {
                let v = ((self.config.appearance.spacing as i16) + delta * 3).clamp(12, 64) as u16;
                Some(self.update(Message::SetSpacing(v)))
            }
            StudioItem::SelectedPopOut if stage_idx == 0 => {
                let v = ((self.config.appearance.focus_scale as i16) + delta * 5).clamp(105, 140) as u16;
                Some(self.update(Message::SetFocusScale(v)))
            }
            StudioItem::CoverShapeAndTitles => match stage_idx {
                0 => {
                    let v = ((self.config.appearance.aspect as i16) + delta * 2).clamp(65, 100) as u16;
                    Some(self.update(Message::SetAspect(v)))
                }
                1 => {
                    let v = ((self.config.appearance.title_scale as i16) + delta * 5).clamp(80, 130) as u16;
                    Some(self.update(Message::SetTitleScale(v)))
                }
                _ => None,
            },
            StudioItem::AccentColor if stage_idx == 0 => {
                let next = ui::studio::prev_next_accent(self.config.appearance.accent, forward);
                Some(self.update(Message::SetAccent(next)))
            }
            StudioItem::BackgroundStyle if stage_idx == 0 => {
                let next = ui::studio::prev_next_backdrop(self.config.appearance.backdrop_mode, forward);
                Some(self.update(Message::SetBackdropMode(next)))
            }
            StudioItem::ClockTimeFormat if stage_idx == 1 => {
                Some(self.update(Message::ToggleClock24(!self.config.appearance.clock24)))
            }
            StudioItem::ClockDateAndStyle => match stage_idx {
                0 => Some(self.update(Message::SetClockDateMode(ui::studio::prev_next_clock_date(
                    self.config.appearance.clock_date_mode,
                    forward,
                )))),
                1 => Some(self.update(Message::SetClockStyle(ui::studio::prev_next_clock_style(
                    self.config.appearance.clock_style,
                )))),
                _ => None,
            },
            StudioItem::ClockSizeAndPosition => match stage_idx {
                0 => Some(self.update(Message::SetClockSize(ui::studio::prev_next_clock_size(
                    self.config.appearance.clock_size,
                    forward,
                )))),
                1 => Some(self.update(Message::SetClockPosition(ui::studio::prev_next_clock_pos(
                    self.config.appearance.clock_position,
                    forward,
                )))),
                _ => None,
            },
            StudioItem::SortAndFilter => match stage_idx {
                0 => {
                    let all = scanners::build_all_candidate_shelves(
                        &self.games,
                        &self.config,
                        &self.history,
                    );
                    if all.is_empty() {
                        return None;
                    }
                    let cur = all
                        .iter()
                        .position(|s| s.id == self.sort_target_shelf_id)
                        .unwrap_or(0);
                    let len = all.len();
                    let next = if forward { (cur + 1) % len } else { (cur + len - 1) % len };
                    Some(self.update(Message::SetSortTargetShelf(all[next].id.clone())))
                }
                1 => {
                    let cur = self
                        .config
                        .ui
                        .sorts
                        .get(&self.sort_target_shelf_id)
                        .copied()
                        .unwrap_or(SortMode::Recent);
                    Some(self.update(Message::SetShelfSort(ui::studio::prev_next_sort(cur, forward))))
                }
                2 => {
                    let cur = self
                        .config
                        .ui
                        .filters
                        .get(&self.sort_target_shelf_id)
                        .copied()
                        .unwrap_or(FilterMode::All);
                    Some(self.update(Message::SetShelfFilter(ui::studio::prev_next_filter(cur, forward))))
                }
                _ => None,
            },
            StudioItem::StartupShelf => {
                let mut ids = vec![
                    "last".to_string(),
                    "all".to_string(),
                    "favorites".to_string(),
                    "uncategorized".to_string(),
                ];
                for sh in &self.shelves {
                    if !ids.iter().any(|x| x == &sh.id) {
                        ids.push(sh.id.clone());
                    }
                }
                let cur_k = if self.config.ui.startup_shelf.is_empty() {
                    "last"
                } else {
                    self.config.ui.startup_shelf.as_str()
                };
                let cur = ids.iter().position(|id| id == cur_k).unwrap_or(0);
                let next = if forward {
                    (cur + 1) % ids.len()
                } else {
                    (cur + ids.len() - 1) % ids.len()
                };
                Some(self.update(Message::SetStartupShelf(ids[next].clone())))
            }
            StudioItem::AutoScanSchedule if stage_idx == 0 => {
                let opts = ScanSchedule::ALL;
                let cur = opts
                    .iter()
                    .position(|&s| s == self.config.ui.auto_scan_schedule)
                    .unwrap_or(0);
                let next = if forward {
                    (cur + 1) % opts.len()
                } else {
                    (cur + opts.len() - 1) % opts.len()
                };
                Some(self.update(Message::SetAutoScanSchedule(opts[next])))
            }
            StudioItem::SoundPacks if stage_idx == 0 => {
                let opts = SoundPack::ALL;
                let cur = opts
                    .iter()
                    .position(|&p| p == self.config.audio.sound_pack)
                    .unwrap_or(0);
                let next = if forward {
                    (cur + 1) % opts.len()
                } else {
                    (cur + opts.len() - 1) % opts.len()
                };
                Some(self.update(Message::SetSoundPack(opts[next])))
            }
            StudioItem::PauseWhilePlaying => match stage_idx {
                1 => {
                    let opts = [0u64, 650, 1100];
                    let cur = if self.config.launch.intro_ms == 0 {
                        0
                    } else if self.config.launch.intro_ms <= 750 {
                        1
                    } else {
                        2
                    };
                    let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                    Some(self.update(Message::SetIntroMs(opts[next])))
                }
                3 => {
                    let opts = [
                        CoverPreloadDepth::Minimal,
                        CoverPreloadDepth::Balanced,
                        CoverPreloadDepth::Wide,
                    ];
                    let cur = opts
                        .iter()
                        .position(|&x| x == self.config.launch.cover_preload_depth)
                        .unwrap_or(1);
                    let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                    Some(self.update(Message::SetCoverPreloadDepth(opts[next])))
                }
                4 => {
                    let opts = [0u64, 3, 10];
                    let cur = opts
                        .iter()
                        .position(|&x| x == self.config.launch.ach_poll_secs)
                        .unwrap_or(1);
                    let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                    Some(self.update(Message::SetAchPollSecs(opts[next])))
                }
                5 => {
                    let next = match self.config.launch.in_game_mode {
                        InGameMode::NowPlayingHub => InGameMode::DeepSleep,
                        InGameMode::DeepSleep => InGameMode::NowPlayingHub,
                    };
                    Some(self.update(Message::SetInGameMode(next)))
                }
                _ => None,
            },
            StudioItem::ControllerPrompts => match stage_idx {
                0 => {
                    let opts = [
                        PromptStyleOverride::Auto,
                        PromptStyleOverride::Xbox,
                        PromptStyleOverride::PlayStation,
                        PromptStyleOverride::Nintendo,
                        PromptStyleOverride::KeyboardMouse,
                    ];
                    let cur = opts
                        .iter()
                        .position(|&m| m == self.config.launch.prompt_override)
                        .unwrap_or(0);
                    let next = if forward {
                        (cur + 1) % opts.len()
                    } else {
                        (cur + opts.len() - 1) % opts.len()
                    };
                    Some(self.update(Message::SetPromptOverride(opts[next])))
                }
                2 => Some(self.update(Message::AdjustStickDeadzone(if forward { 5 } else { -5 }))),
                3 => Some(self.update(Message::ToggleRumble(!self.config.launch.rumble_enabled))),
                4 => {
                    let opts = ControllerRemapPreset::ALL;
                    let cur = opts
                        .iter()
                        .position(|&r| r == self.config.launch.controller_remap)
                        .unwrap_or(0);
                    let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                    Some(self.update(Message::SetControllerRemap(opts[next])))
                }
                _ => None,
            },
            StudioItem::AchPopupStyle => match stage_idx {
                1 => {
                    let opts = PopupCorner::ALL;
                    let cur = opts
                        .iter()
                        .position(|&c| c == self.config.launch.ach_popup_corner)
                        .unwrap_or(0);
                    let next = if forward { (cur + 1) % 4 } else { (cur + 3) % 4 };
                    Some(self.update(Message::SetAchPopupCorner(opts[next])))
                }
                2 => Some(self.update(Message::AdjustAchPopupDuration(if forward {
                    500
                } else {
                    -500
                }))),
                3 => {
                    let opts = PopupGlowLevel::ALL;
                    let cur = opts
                        .iter()
                        .position(|&g| g == self.config.launch.ach_popup_glow)
                        .unwrap_or(1);
                    let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                    Some(self.update(Message::SetAchPopupGlow(opts[next])))
                }
                _ => None,
            },
            StudioItem::AchPopupElements if stage_idx == 3 => {
                Some(self.update(Message::AdjustMaxPinnedAchievements(if forward {
                    1
                } else {
                    -1
                })))
            }
            StudioItem::AchTracking => match stage_idx {
                1 => {
                    let opts = [0u64, 3, 10];
                    let cur = opts
                        .iter()
                        .position(|&x| x == self.config.launch.ach_poll_secs)
                        .unwrap_or(1);
                    let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                    Some(self.update(Message::SetAchPollSecs(opts[next])))
                }
                2 => {
                    let opts = AchSortMode::ALL;
                    let cur = opts
                        .iter()
                        .position(|&s| s == self.config.ui.default_ach_sort)
                        .unwrap_or(0);
                    let next = if forward {
                        (cur + 1) % opts.len()
                    } else {
                        (cur + opts.len() - 1) % opts.len()
                    };
                    Some(self.update(Message::SetDefaultAchSort(opts[next])))
                }
                3 => {
                    let opts = AchFilterMode::ALL;
                    let cur = opts
                        .iter()
                        .position(|&f| f == self.config.ui.default_ach_filter)
                        .unwrap_or(0);
                    let next = if forward {
                        (cur + 1) % opts.len()
                    } else {
                        (cur + opts.len() - 1) % opts.len()
                    };
                    Some(self.update(Message::SetDefaultAchFilter(opts[next])))
                }
                _ => None,
            },
            StudioItem::FeedbackManager if stage_idx == 0 => {
                let opts = FeedbackFilter::ALL;
                let cur = opts
                    .iter()
                    .position(|&f| f == self.feedback_filter)
                    .unwrap_or(0);
                let next = if forward {
                    (cur + 1) % opts.len()
                } else {
                    (cur + opts.len() - 1) % opts.len()
                };
                Some(self.update(Message::SetFeedbackFilter(opts[next])))
            }
            StudioItem::SteamLaunchBehavior if stage_idx == 0 => {
                let opts = [
                    SteamLaunchMode::FastestQuiet,
                    SteamLaunchMode::QuietOnly,
                    SteamLaunchMode::Normal,
                ];
                let cur = opts
                    .iter()
                    .position(|&m| m == self.config.launch.steam_launch_mode)
                    .unwrap_or(0);
                let next = if forward { (cur + 1) % 3 } else { (cur + 2) % 3 };
                Some(self.update(Message::SetSteamLaunchMode(opts[next])))
            }
            StudioItem::ManageShelves if stage_idx >= 2 => {
                let s_idx = stage_idx - 2;
                let all = scanners::build_all_candidate_shelves(&self.games, &self.config, &self.history);
                if s_idx >= all.len() {
                    return None;
                }
                let sid = all[s_idx].id.clone();
                if forward && s_idx + 1 < all.len() {
                    self.studio_stage_idx = stage_idx + 1;
                    Some(self.update(Message::MoveShelfDown(sid)))
                } else if !forward && s_idx > 0 {
                    self.studio_stage_idx = stage_idx - 1;
                    Some(self.update(Message::MoveShelfUp(sid)))
                } else {
                    Some(Task::none())
                }
            }
            StudioItem::WallpaperQuality => match stage_idx {
                0 => {
                    let next = ui::studio::prev_next_min_res(self.config.wallpaper_search.min_resolution, forward);
                    Some(self.update(Message::SetWallpaperMinRes(next)))
                }
                1 => {
                    let next = ui::studio::prev_next_wp_aspect(self.config.wallpaper_search.aspect_ratio, forward);
                    Some(self.update(Message::SetWallpaperAspect(next)))
                }
                _ => None,
            },
            StudioItem::Language => {
                let next = match self.config.language {
                    Lang::En => Lang::It,
                    Lang::It => Lang::En,
                };
                Some(self.update(Message::SetLanguage(next)))
            }
            StudioItem::AudioAndVolume if stage_idx == 1 => {
                let v = (self.config.audio.volume + delta as f32 * 0.1).clamp(0.0, 1.0);
                Some(self.update(Message::SetVolume(v)))
            }
            StudioItem::EpicStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleEpic(!self.config.stores.epic)))
            }
            StudioItem::GogStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleGog(!self.config.stores.gog)))
            }
            StudioItem::XboxStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleXbox(!self.config.stores.xbox)))
            }
            StudioItem::UbisoftStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleUbisoft(!self.config.stores.ubisoft)))
            }
            StudioItem::EaStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleEa(!self.config.stores.ea)))
            }
            StudioItem::MinecraftStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleStore(GameSource::Minecraft, !self.config.stores.minecraft)))
            }
            StudioItem::RockstarStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleStore(GameSource::Rockstar, !self.config.stores.rockstar)))
            }
            StudioItem::BattleNetStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleStore(GameSource::BattleNet, !self.config.stores.battlenet)))
            }
            StudioItem::RiotStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleStore(GameSource::Riot, !self.config.stores.riot)))
            }
            StudioItem::HoyoPlayStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleStore(GameSource::HoyoPlay, !self.config.stores.hoyoplay)))
            }
            StudioItem::ItchStore if stage_idx == 0 => {
                Some(self.update(Message::ToggleStore(GameSource::Itch, !self.config.stores.itch)))
            }
            _ => None,
        }
    }

    fn activate_stage_control(&mut self, item: ui::studio::StudioItem, stage_idx: usize) -> Task<Message> {
        use ui::studio::StudioItem;
        sound::play(UiSound::Confirm, self.config.audio.sound_enabled, self.config.audio.volume);
        let maybe_reset = |app: &mut GameshelfApp, scope: AppearanceResetScope| {
            if !ui::studio::is_scope_default(app, scope) {
                app.update(Message::RequestScopedReset(scope))
            } else {
                Task::none()
            }
        };
        match item {
            StudioItem::CoverSize if stage_idx == 1 => {
                maybe_reset(self, AppearanceResetScope::CoverSize)
            }
            StudioItem::CornerRadius if stage_idx == 1 => {
                maybe_reset(self, AppearanceResetScope::CornerRadius)
            }
            StudioItem::CardSpacing if stage_idx == 1 => {
                maybe_reset(self, AppearanceResetScope::CardSpacing)
            }
            StudioItem::SelectedPopOut if stage_idx == 1 => {
                maybe_reset(self, AppearanceResetScope::SelectedPopOut)
            }
            StudioItem::CoverShapeAndTitles if stage_idx == 2 => {
                maybe_reset(self, AppearanceResetScope::CoverShapeAndTitles)
            }
            StudioItem::AccentColor => {
                if stage_idx == 1 {
                    maybe_reset(self, AppearanceResetScope::AccentColor)
                } else {
                    let next = ui::studio::prev_next_accent(self.config.appearance.accent, true);
                    self.update(Message::SetAccent(next))
                }
            }
            StudioItem::BackgroundStyle => {
                if stage_idx == 1 {
                    maybe_reset(self, AppearanceResetScope::BackgroundStyle)
                } else {
                    let next = ui::studio::prev_next_backdrop(self.config.appearance.backdrop_mode, true);
                    self.update(Message::SetBackdropMode(next))
                }
            }
            StudioItem::DisplayAndAnimations => match stage_idx {
                0 => self.update(Message::ToggleFullscreen(!self.config.display.start_fullscreen)),
                1 => self.update(Message::ToggleReducedMotion(!self.config.appearance.reduced_motion)),
                _ => maybe_reset(self, AppearanceResetScope::DisplayAndAnimations),
            },
            StudioItem::ClockTimeFormat => match stage_idx {
                0 => self.update(Message::ToggleShowClock(!self.config.appearance.show_clock)),
                1 => self.update(Message::ToggleClock24(!self.config.appearance.clock24)),
                2 => self.update(Message::ToggleClockSeconds(!self.config.appearance.clock_show_seconds)),
                _ => maybe_reset(self, AppearanceResetScope::ClockTimeFormat),
            },
            StudioItem::ClockDateAndStyle => {
                if stage_idx == 2 {
                    maybe_reset(self, AppearanceResetScope::ClockDateAndStyle)
                } else {
                    self.adjust_stage_control(item, stage_idx, true)
                        .unwrap_or_else(Task::none)
                }
            }
            StudioItem::ClockSizeAndPosition => {
                if stage_idx == 2 {
                    maybe_reset(self, AppearanceResetScope::ClockSizeAndPosition)
                } else {
                    self.adjust_stage_control(item, stage_idx, true)
                        .unwrap_or_else(Task::none)
                }
            }
            StudioItem::SortAndFilter => match stage_idx {
                0..=2 => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
                3 => {
                    let tid = self.sort_target_shelf_id.clone();
                    self.update(Message::ToggleShelfVisible(tid))
                }
                4 => {
                    if self.sort_target_shelf_id == "uncategorized" {
                        self.update(Message::ToggleHideUncategorizedWhenEmpty)
                    } else if let Some(cid) = self.sort_target_shelf_id.strip_prefix("cat:") {
                        let owned = cid.to_string();
                        self.update(Message::OpenKeyboard(KeyboardTarget::RenameCategory(owned)))
                    } else {
                        Task::none()
                    }
                }
                _ => {
                    if let Some(cid) = self.sort_target_shelf_id.strip_prefix("cat:") {
                        let owned = cid.to_string();
                        self.update(Message::RequestDeleteCategory(owned))
                    } else {
                        Task::none()
                    }
                }
            },
            StudioItem::ManageShelves => match stage_idx {
                0 => self.update(Message::OpenKeyboard(KeyboardTarget::NewCategory)),
                1 => self.update(Message::ImportSteamCategories),
                _ => {
                    let all = scanners::build_all_candidate_shelves(
                        &self.games,
                        &self.config,
                        &self.history,
                    );
                    if let Some(sh) = all.get(stage_idx - 2) {
                        self.update(Message::ToggleShelfVisible(sh.id.clone()))
                    } else {
                        Task::none()
                    }
                }
            },
            StudioItem::SteamSetup => match stage_idx {
                0 => self.update(Message::ToggleSteam(!self.config.steam.enabled)),
                1 => self.update(Message::OpenStoreAuth(StoreAuthProvider::Steam)),
                2 => self.update(Message::RescanLibrary),
                _ => self.update(Message::BrowseSteamFolder),
            },
            StudioItem::RescanLibrary => match stage_idx {
                0 => self.update(Message::RescanLibrary),
                2 => self.update(Message::RefreshDlc),
                _ => self.update(Message::ClearAutoCoverCache),
            },
            StudioItem::EpicStore => match stage_idx {
                0 => self.update(Message::ToggleEpic(!self.config.stores.epic)),
                1 => self.update(Message::OpenStoreAuth(StoreAuthProvider::Epic)),
                _ => self.update(Message::ConnectEpicLegendary),
            },
            StudioItem::GogStore => match stage_idx {
                0 => self.update(Message::ToggleGog(!self.config.stores.gog)),
                1 => self.update(Message::OpenStoreAuth(StoreAuthProvider::Gog)),
                _ => self.update(Message::SyncGogLibrary),
            },
            StudioItem::XboxStore => match stage_idx {
                0 => self.update(Message::ToggleXbox(!self.config.stores.xbox)),
                1 => self.update(Message::OpenKeyboard(KeyboardTarget::XboxOpenXblKey)),
                _ => self.update(Message::SyncXboxLibrary),
            },
            StudioItem::UbisoftStore => match stage_idx {
                0 => self.update(Message::ToggleUbisoft(!self.config.stores.ubisoft)),
                1 => self.update(Message::OpenImportStores),
                _ => self.update(Message::OpenAddOwnedGame),
            },
            StudioItem::EaStore => match stage_idx {
                0 => self.update(Message::ToggleEa(!self.config.stores.ea)),
                1 => self.update(Message::OpenImportStores),
                _ => self.update(Message::OpenAddOwnedGame),
            },
            StudioItem::MinecraftStore => match stage_idx {
                0 => self.update(Message::ToggleStore(GameSource::Minecraft, !self.config.stores.minecraft)),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::RockstarStore => match stage_idx {
                0 => self.update(Message::ToggleStore(GameSource::Rockstar, !self.config.stores.rockstar)),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::BattleNetStore => match stage_idx {
                0 => self.update(Message::ToggleStore(GameSource::BattleNet, !self.config.stores.battlenet)),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::RiotStore => match stage_idx {
                0 => self.update(Message::ToggleStore(GameSource::Riot, !self.config.stores.riot)),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::HoyoPlayStore => match stage_idx {
                0 => self.update(Message::ToggleStore(GameSource::HoyoPlay, !self.config.stores.hoyoplay)),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::ItchStore => match stage_idx {
                0 => self.update(Message::ToggleStore(GameSource::Itch, !self.config.stores.itch)),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::EmulatorsAndScan => {
                self.update(Message::ToggleAutoEmulators(!self.config.emulators.auto_detect))
            }
            StudioItem::CustomRomFolders => match stage_idx {
                0 => self.update(Message::BrowseAddEmulatorExe),
                1 => self.update(Message::OpenPcScanModal),
                2 => self.update(Message::OpenKeyboard(KeyboardTarget::RetroAchUser)),
                3 => self.update(Message::OpenKeyboard(KeyboardTarget::RetroAchApiKey)),
                n => {
                    if let Some(ce) = self.config.emulators.custom_emulators.get(n - 4) {
                        let id = ce.id.clone();
                        self.update(Message::AddRomFolderForEmulator(id))
                    } else {
                        Task::none()
                    }
                }
            },
            StudioItem::ScanAndManualExe => match stage_idx {
                0 => self.update(Message::OpenPcScanModal),
                1 => self.update(Message::BrowseAddEmulatorExe),
                2 => self.update(Message::OpenKeyboard(KeyboardTarget::CustomGameTitle)),
                3 => self.update(Message::BrowseCustomGameExe),
                4 => self.update(Message::CycleNewCustomShelf),
                5 => self.update(Message::SaveNewCustomGame),
                _ => self.update(Message::OpenAddOwnedGame),
            },
            StudioItem::RestoreHiddenGames => self.update(Message::UnhideAllGames),
            StudioItem::DownloadsTrackerPlanned => self.update(Message::OpenDownloads),
            StudioItem::WallpaperQuality => match stage_idx {
                0 | 1 => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
                _ => self.update(Message::ToggleWallpaperLowerResFallback(
                    !self.config.wallpaper_search.allow_lower_res_fallback,
                )),
            },
            StudioItem::WallpaperSources => match stage_idx {
                0 => self.update(Message::ToggleWallpaperWebSearch(
                    !self.config.wallpaper_search.include_web_wallpaper_search,
                )),
                1 => self.update(Message::ToggleWallpaperSteamShots(
                    !self.config.wallpaper_search.include_steam_screenshots,
                )),
                2 => self.update(Message::ToggleWallpaperOfficialArt(
                    !self.config.wallpaper_search.include_official_artwork,
                )),
                3 => self.update(Message::ToggleWallpaperNonSteamSources(
                    !self.config.wallpaper_search.include_non_steam_sources,
                )),
                _ => self.update(Message::ToggleWallpaperSkipSeen(
                    !self.config.wallpaper_search.skip_seen_urls,
                )),
            },
            StudioItem::SteamGridDbKey => {
                self.update(Message::OpenKeyboard(KeyboardTarget::SteamGridDbApiKey))
            }
            StudioItem::MutedReminders => {
                if stage_idx == 0 {
                    self.update(Message::ResetWallpaperReminders)
                } else {
                    let entries = ui::studio::muted_reminder_entries(self);
                    if let Some((gid, _, is_limit)) = entries.get(stage_idx - 1) {
                        if *is_limit {
                            self.update(Message::UnmuteWallpaperLimitGame(gid.clone()))
                        } else {
                            self.update(Message::UnmuteWallpaperHelpGame(gid.clone()))
                        }
                    } else {
                        Task::none()
                    }
                }
            }
            StudioItem::Language => {
                let next = match self.config.language {
                    Lang::En => Lang::It,
                    Lang::It => Lang::En,
                };
                self.update(Message::SetLanguage(next))
            }
            StudioItem::AudioAndVolume if stage_idx == 0 => {
                self.update(Message::ToggleSound(!self.config.audio.sound_enabled))
            }
            StudioItem::PauseWhilePlaying => match stage_idx {
                0 => self.update(Message::ToggleTrueSleep(!self.config.launch.true_sleep_mode)),
                2 => self.update(Message::ToggleAmbientWaves(
                    !self.config.launch.ambient_backdrop_waves,
                )),
                _ => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
            },
            StudioItem::ControllerAndInGame => {
                self.update(Message::ToggleQuitCombo(!self.config.launch.quit_combo_l3_r3))
            }
            StudioItem::ControllerPrompts => match stage_idx {
                0 => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
                1 => self.update(Message::ToggleNintendoSwapAb(
                    !self.config.launch.nintendo_swap_ab,
                )),
                2 => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
                3 => self.update(Message::TestRumble),
                _ => self
                    .adjust_stage_control(item, 4, true)
                    .unwrap_or_else(Task::none),
            },
            StudioItem::StartupShelf => self
                .adjust_stage_control(item, 0, true)
                .unwrap_or_else(Task::none),
            StudioItem::AutoScanSchedule => match stage_idx {
                0 => self
                    .adjust_stage_control(item, 0, true)
                    .unwrap_or_else(Task::none),
                _ => self.update(Message::RescanLibrary),
            },
            StudioItem::SoundPacks => match stage_idx {
                0 => self
                    .adjust_stage_control(item, 0, true)
                    .unwrap_or_else(Task::none),
                _ => self.update(Message::PreviewSoundPack(self.config.audio.sound_pack)),
            },
            StudioItem::AchPopupStyle => match stage_idx {
                0 => self.update(Message::ToggleAchPopups),
                1 | 2 | 3 => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
                4 => self.update(Message::ToggleAchPopupSound),
                _ => self.update(Message::TestAchPopup),
            },
            StudioItem::AchPopupElements => match stage_idx {
                0 => self.update(Message::ToggleAchPopupRarity),
                1 => self.update(Message::ToggleAchPopupDesc),
                2 => self.update(Message::ToggleAchPopupBar),
                _ => self
                    .adjust_stage_control(item, 3, true)
                    .unwrap_or_else(Task::none),
            },
            StudioItem::AchTracking => match stage_idx {
                0 => self.update(Message::ToggleSuppressOtherPopups),
                _ => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
            },
            StudioItem::AchAccounts => match stage_idx {
                0 => self.update(Message::OpenKeyboard(KeyboardTarget::XboxOpenXblKey)),
                1 => self.update(Message::OpenKeyboard(KeyboardTarget::RetroAchUser)),
                _ => self.update(Message::OpenKeyboard(KeyboardTarget::RetroAchApiKey)),
            },
            StudioItem::PerformanceImpact => self.update(Message::ToggleShowPerfImpact),
            StudioItem::FeedbackManager => match stage_idx {
                0 => self
                    .adjust_stage_control(item, 0, true)
                    .unwrap_or_else(Task::none),
                1 => self.update(Message::RefreshFeedbackIssues),
                2 => self.update(Message::OpenKeyboard(KeyboardTarget::GithubToken)),
                3 => self.update(Message::OpenFeedbackDialog),
                n => {
                    if let Some(iss) = self.feedback_issues.get(n - 4) {
                        let url = iss.html_url.clone();
                        self.update(Message::OpenFeedbackUrl(url))
                    } else {
                        Task::none()
                    }
                }
            },
            StudioItem::SteamLaunchBehavior => match stage_idx {
                0 => self
                    .adjust_stage_control(item, stage_idx, true)
                    .unwrap_or_else(Task::none),
                _ => self.update(Message::ToggleSteamPrewarm(!self.config.launch.steam_prewarm)),
            },
            StudioItem::Troubleshooting => self.update(Message::ExportSummary),
            #[cfg(feature="developer")]
            StudioItem::Developer => self.update(Message::Tools(if stage_idx==0{developer::Action::EnableAndOpen}else{developer::Action::Enable})),
            #[cfg(not(feature="developer"))]
            StudioItem::Developer => self.update(Message::OpenFeedbackUrl("https://github.com/Fuocopi/Gameshelf/releases/latest".to_string())),
            StudioItem::SetupAndBackup => match stage_idx {
                0 => self.update(Message::OpenOnboarding),
                1 => self.update(Message::OpenDataFolder),
                2 => {
                    if self.available_update.is_some() {
                        self.update(Message::OpenUpdateDialog)
                    } else {
                        self.update(Message::CheckForUpdates)
                    }
                }
                3 => self.update(Message::OpenPatchNotes),
                4 => self.update(Message::RescanLibrary),
                _ => self.update(Message::OpenUninstallModal),
            },
            _ => Task::none(),
        }
    }

    fn nav_search(&mut self, btn: NavButton) -> Task<Message> {
        let count = crate::ui::search::matching_games(self).len().min(40);
        match btn {
            NavButton::Back | NavButton::View => self.update(Message::CloseModal),
            NavButton::ActionY => self.update(Message::OpenKeyboard(KeyboardTarget::Search)),
            NavButton::Down => {
                if count > 0 {
                    let next = (self.search_focus_idx + 1).min(count);
                    if next != self.search_focus_idx {
                        self.search_focus_idx = next;
                        sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                        let y = ((next.saturating_sub(1)) as f32 * 104.0 - 156.0).max(0.0);
                        return iced::widget::scrollable::scroll_to(
                            self.search_scroll_id.clone(),
                            iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                        );
                    }
                }
                Task::none()
            }
            NavButton::Up => {
                if self.search_focus_idx > 0 {
                    self.search_focus_idx -= 1;
                    sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                    let y = ((self.search_focus_idx.saturating_sub(1)) as f32 * 104.0 - 156.0).max(0.0);
                    return iced::widget::scrollable::scroll_to(
                        self.search_scroll_id.clone(),
                        iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                    );
                }
                Task::none()
            }
            NavButton::Confirm => {
                if self.search_focus_idx == 0 {
                    return self.update(Message::OpenKeyboard(KeyboardTarget::Search));
                }
                let matches = crate::ui::search::matching_games(self);
                if let Some(g) = matches.get(self.search_focus_idx - 1) {
                    let id = g.id.clone();
                    return self.update(Message::SearchLaunchResult(id));
                }
                Task::none()
            }
            NavButton::ActionX => {
                let matches = crate::ui::search::matching_games(self);
                if self.search_focus_idx > 0 {
                    if let Some(g) = matches.get(self.search_focus_idx - 1) {
                        let id = g.id.clone();
                        return self.update(Message::SearchDetailsResult(id));
                    }
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn nav_keyboard(&mut self, btn: NavButton) -> Task<Message> {
        match btn {
            NavButton::Back => self.update(Message::CloseModal),
            NavButton::ActionX => self.update(Message::KbBackspace),
            NavButton::ActionY => self.update(Message::KbSpace),
            NavButton::Up => {
                self.kb_row = self.kb_row.saturating_sub(1);
                let max_col = if self.kb_row == 4 { 3 } else { 9 };
                self.kb_col = self.kb_col.min(max_col);
                Task::none()
            }
            NavButton::Down => {
                let prev_row = self.kb_row;
                self.kb_row = (self.kb_row + 1).min(4);
                if prev_row < 4 && self.kb_row == 4 {
                    self.kb_col = 3;
                } else {
                    let max_col = if self.kb_row == 4 { 3 } else { 9 };
                    self.kb_col = self.kb_col.min(max_col);
                }
                Task::none()
            }
            NavButton::Left => {
                let max_col = if self.kb_row == 4 { 3 } else { 9 };
                self.kb_col = if self.kb_col == 0 { max_col } else { self.kb_col - 1 };
                Task::none()
            }
            NavButton::Right => {
                let max_col = if self.kb_row == 4 { 3 } else { 9 };
                self.kb_col = if self.kb_col >= max_col { 0 } else { self.kb_col + 1 };
                Task::none()
            }
            NavButton::Confirm => {
                if self.kb_row < 4 {
                    let ch = crate::ui::keyboard::KB_ROWS[self.kb_row][self.kb_col];
                    return self.update(Message::KbKey(ch.to_string()));
                }
                match self.kb_col {
                    0 => self.update(Message::KbSpace),
                    1 => self.update(Message::KbBackspace),
                    2 => self.update(Message::KbClear),
                    _ => self.update(Message::KbSubmit),
                }
            }
            _ => Task::none(),
        }
    }

    fn set_cover_crop_editing(&mut self, on: bool) {
        self.cover_crop_editing = on;
        gamepad::COVER_CROP_MODE.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    fn refresh_store_sync_status(&mut self) {
        self.epic_connected = scanners::stores::is_epic_connected();
        self.gog_connected = scanners::stores::is_gog_connected();
        self.steam_owned_count = scanners::stores::count_steam_owned_files();
        self.epic_owned_count = scanners::stores::owned_snapshot_count(GameSource::Epic);
        self.gog_owned_count = scanners::stores::owned_snapshot_count(GameSource::Gog);
        self.xbox_owned_count = scanners::stores::owned_snapshot_count(GameSource::Xbox);
        self.ubisoft_owned_count = scanners::stores::owned_snapshot_count(GameSource::Ubisoft);
        self.ea_owned_count = scanners::stores::owned_snapshot_count(GameSource::Ea);
    }

    fn mark_action_busy(&mut self, id: SettingsActionId) {
        self.settings_done.remove(&id);
        self.settings_busy.insert(id, Instant::now());
    }

    fn mark_action_done(&mut self, id: SettingsActionId, label: impl Into<String>) {
        self.settings_busy.remove(&id);
        self.settings_done
            .insert(id, (label.into(), Instant::now() + Duration::from_millis(2600)));
    }

    fn spawn_game_cover(
        &self,
        game: Game,
        framing: CoverFraming,
        desaturated: bool,
        fast_filter: bool,
    ) -> Task<Message> {
        let crop = self
            .config
            .ui
            .cover_crops
            .get(&game.id)
            .copied()
            .unwrap_or_default();
        spawn_cover_load_cropped(
            game,
            self.config.appearance.aspect,
            self.config.appearance.radius as f32,
            framing,
            crop,
            desaturated,
            fast_filter,
        )
    }

    fn save_custom_emulator_config(&mut self, ce: CustomEmulatorConfig) {
        if let Some(existing) = self
            .config
            .emulators
            .custom_emulators
            .iter_mut()
            .find(|e| e.exe_path.eq_ignore_ascii_case(&ce.exe_path) && e.console_id==ce.console_id && e.args_template==ce.args_template)
        {
            for d in ce.rom_dirs {
                if !existing.rom_dirs.contains(&d) {
                    existing.rom_dirs.push(d);
                }
            }
        } else {
            self.config.emulators.custom_emulators.push(ce);
        }
        let _ = storage::save_config(&self.config);
    }

    fn import_selected_pc_scan_candidates(&mut self) -> usize {
        let mut count = 0usize;
        let selected: Vec<PcScanCandidate> = self
            .pc_scan_results
            .iter()
            .filter(|c| c.selected)
            .cloned()
            .collect();
        for c in selected {
            match &c.kind {
                PcScanKind::StandaloneGame => {
                    let already = self
                        .config
                        .custom_games
                        .iter()
                        .any(|g| !g.uninstalled && g.exe.eq_ignore_ascii_case(&c.exe_path));
                    if !already {
                        self.config.custom_games.push(CustomGameConfig {
                            id: c.id.clone(),
                            title: c.title.clone(),
                            exe: c.exe_path.clone(),
                            args: c.args.clone(),
                            shelf: "pc".to_string(),
                            icon_path: None,
                            source: GameSource::Custom,
                            appid: None,
                            uninstalled: false,
                        });
                        let pal = media::extract_palette_from_exe_or_image(
                            Some(&c.exe_path),
                            None,
                            &c.title,
                            "pc",
                        );
                        let meta = self.game_meta_cache.entry(scanners::stores::custom_id(&c.id)).or_default();
                        if meta.palette.is_none() {
                            meta.palette = Some(pal);
                        }
                        count += 1;
                    }
                }
                PcScanKind::Emulator { console_id, .. } => {
                    let exe_p = std::path::PathBuf::from(&c.exe_path);
                    let ce = if let Some(rec) = scanners::emulators::recognize_emulator_exe(&exe_p)
                    {
                        scanners::emulators::custom_emulator_from_recognized(
                            &exe_p,
                            rec,
                            c.rom_dirs.first().cloned(),
                        )
                    } else {
                        CustomEmulatorConfig {
                            id: c.id.clone(),
                            name: c.title.clone(),
                            console_id: console_id.clone(),
                            exe_path: c.exe_path.clone(),
                            rom_dirs: c.rom_dirs.clone(),
                            args_template: c.args.clone(),
                            rom_exts: Vec::new(),
                        }
                    };
                    self.save_custom_emulator_config(ce);
                    count += 1;
                }
            }
        }
        storage::save_game_meta_cache(&self.game_meta_cache);
        count
    }

    fn nav_pc_scan(&mut self, btn: NavButton) -> Task<Message> {
        let len = self.pc_scan_results.len();
        match btn {
            NavButton::Back => self.update(Message::CloseModal),
            NavButton::Up if len > 0 => {
                self.pc_scan_focus = self.pc_scan_focus.saturating_sub(1);
                sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                Task::none()
            }
            NavButton::Down if len > 0 => {
                self.pc_scan_focus = (self.pc_scan_focus + 1).min(len - 1);
                sound::play(UiSound::Move, self.config.audio.sound_enabled, self.config.audio.volume);
                Task::none()
            }
            NavButton::Confirm if len > 0 => {
                if let Some(c) = self.pc_scan_results.get(self.pc_scan_focus) {
                    let cid = c.id.clone();
                    return self.update(Message::TogglePcScanCandidate(cid));
                }
                Task::none()
            }
            NavButton::ActionY => self.update(Message::StartPcScan),
            NavButton::ActionX => self.update(Message::ImportPcScanSelection),
            _ => Task::none(),
        }
    }
}

fn cubic_bezier(p1x: f32, p1y: f32, p2x: f32, p2y: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0 || x >= 1.0 {
        return x;
    }
    let sample_x = |t: f32| -> f32 {
        let mt = 1.0 - t;
        3.0 * mt * mt * t * p1x + 3.0 * mt * t * t * p2x + t * t * t
    };
    let sample_y = |t: f32| -> f32 {
        let mt = 1.0 - t;
        3.0 * mt * mt * t * p1y + 3.0 * mt * t * t * p2y + t * t * t
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut t = x;
    for _ in 0..8 {
        let sx = sample_x(t);
        if (sx - x).abs() < 1e-4 {
            break;
        }
        if sx < x {
            lo = t;
        } else {
            hi = t;
        }
        t = 0.5 * (lo + hi);
    }
    sample_y(t)
}

fn spawn_cover_load(
    game: Game,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Task<Message> {
    spawn_cover_load_cropped(
        game,
        aspect_pct,
        radius_px,
        framing,
        CoverCrop::default(),
        desaturated,
        false,
    )
}

fn spawn_cover_load_cropped(
    game: Game,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    crop: CoverCrop,
    desaturated: bool,
    fast_filter: bool,
) -> Task<Message> {
    let failed_id = game.id.clone();
    Task::perform(
        async move {
            if let Some(p) = &game.cover_path {
                let path = PathBuf::from(p);
                let gid = game.id.clone();
                if let Ok(Some(handle)) = tokio::task::spawn_blocking(move || {
                    media::load_cover_handle_cropped(
                        &path,
                        aspect_pct,
                        radius_px,
                        framing,
                        crop,
                        desaturated,
                        fast_filter,
                    )
                })
                .await
                {
                    return Ok((gid, desaturated, handle, None));
                }
                let path = PathBuf::from(p);
                let is_lowres_steam = game.source == GameSource::Steam
                    && media::image_width(&path).unwrap_or(0) < 450;
                if is_lowres_steam {
                    if let Some(appid) = &game.appid {
                        if let Some((hd_path, hd_handle)) = media::upgrade_steam_cover_2x(
                            appid,
                            aspect_pct,
                            radius_px,
                            framing,
                            desaturated,
                        )
                        .await
                        {
                            if crop.is_default() {
                                return Ok((game.id, desaturated, hd_handle, Some(hd_path)));
                            }
                            if let Some(h) = media::load_cover_handle_cropped(
                                &hd_path,
                                aspect_pct,
                                radius_px,
                                framing,
                                crop,
                                desaturated,
                                fast_filter,
                            ) {
                                return Ok((game.id, desaturated, h, Some(hd_path)));
                            }
                        }
                    }
                }
            }
            if game.source == GameSource::Emulator {
                if let Some((path, handle)) = media::fetch_and_cache_emulator_cover(
                    &game.id,
                    &game.title,
                    &game.shelf_id,
                    aspect_pct,
                    radius_px,
                    framing,
                    desaturated,
                )
                .await
                {
                    return Ok((game.id, desaturated, handle, Some(path)));
                }
            }
            if game.source != GameSource::Steam || game.appid.is_none() {
                let sgdb = storage::load_config().wallpaper_search.steamgriddb_api_key;
                if let Some((path, handle)) = media::fetch_and_cache_any_game_cover(
                    &game.id,
                    &game.title,
                    &game.shelf_id,
                    &sgdb,
                    aspect_pct,
                    radius_px,
                    framing,
                    desaturated,
                )
                .await
                {
                    return Ok((game.id, desaturated, handle, Some(path)));
                }
            }
            if let Some(url) = &game.cover_url {
                if let Some((path, handle)) = media::fetch_and_cache_remote_cover(
                    &game.id,
                    url,
                    aspect_pct,
                    radius_px,
                    framing,
                    desaturated,
                )
                .await
                {
                    return Ok((game.id, desaturated, handle, Some(path)));
                }
            }
            if game.source == GameSource::Steam {
                if let Some(appid) = &game.appid {
                    if let Some((hd_path, hd_handle)) = media::upgrade_steam_cover_2x(
                        appid,
                        aspect_pct,
                        radius_px,
                        framing,
                        desaturated,
                    )
                    .await
                    {
                        return Ok((game.id, desaturated, hd_handle, Some(hd_path)));
                    }
                    let header_url =
                        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/header.jpg");
                    if let Some((path, handle)) = media::fetch_and_cache_remote_cover(
                        &game.id,
                        &header_url,
                        aspect_pct,
                        radius_px,
                        framing,
                        desaturated,
                    )
                    .await
                    {
                        return Ok((game.id, desaturated, handle, Some(path)));
                    }
                }
            }
            Err((failed_id, desaturated))
        },
        |res| match res {
            Ok((game_id, desaturated, handle, cached_path)) => Message::CoverLoaded {
                game_id,
                desaturated,
                handle,
                cached_path,
            },
            Err((game_id, desaturated)) => Message::CoverLoadFailed {
                game_id,
                desaturated,
            },
        },
    )
}

fn spawn_backdrop_load(game: Game) -> Task<Message> {
    let gid = game.id.clone();
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                let Some(path) = media::resolve_active_wallpaper_path(&game) else {
                    return Some((game.id, None));
                };
                let handle = media::load_backdrop_handle(&path);
                Some((game.id, handle))
            })
            .await
        },
        move |res| match res {
            Ok(Some((game_id, handle))) => Message::BackdropLoaded { game_id, handle },
            _ => Message::BackdropLoaded {
                game_id: gid.clone(),
                handle: None,
            },
        },
    )
}

fn spawn_hero_banner_load(game: Game) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                let path = media::resolve_active_wallpaper_path(&game)?;
                let handle = media::load_hero_banner_handle(&path)?;
                Some((game.id, handle))
            })
            .await
        },
        |res| match res {
            Ok(Some((game_id, handle))) => Message::HeroBannerLoaded { game_id, handle },
            _ => Message::Noop,
        },
    )
}

fn load_window_icon() -> Option<window::Icon> {
    let bytes = include_bytes!("../assets/gameshelf-icon.png");
    let img = media::decode_bounded(bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    window::icon::from_rgba(img.into_raw(), w, h).ok()
}

#[cfg(any(test,all(feature="developer",debug_assertions)))]
fn test_app() -> GameshelfApp {
        let mut cfg = AppConfig::default();
        cfg.language = Lang::It;
        cfg.launch.intro_ms = 0;
        let games = vec![
            Game {
                id: "custom-botw".into(),
                appid: None,
                title: "Breath of the Wild".into(),
                source: GameSource::Custom,
                shelf_id: "sw".into(),
                installed: true,
                exe_path: Some("savagewind.exe".into()),
                launch_args: None,
                install_dir: None,
                size_bytes: 0,
                steam_minutes: 0,
                last_played: 200,
                cover_path: None,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            },
            Game {
                id: "steam-1245620".into(),
                appid: Some("1245620".into()),
                title: "ELDEN RING".into(),
                source: GameSource::Steam,
                shelf_id: "pc".into(),
                installed: true,
                exe_path: None,
                launch_args: None,
                install_dir: None,
                size_bytes: 70_000_000_000,
                steam_minutes: 2318,
                last_played: 300,
                cover_path: None,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            },
            Game {
                id: "steam-714010".into(),
                appid: Some("714010".into()),
                title: "Aimlabs".into(),
                source: GameSource::Steam,
                shelf_id: "new".into(),
                installed: false,
                exe_path: None,
                launch_args: None,
                install_dir: None,
                size_bytes: 0,
                steam_minutes: 0,
                last_played: 0,
                cover_path: None,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            },
        ];
        let history = HashMap::new();
        let shelves = scanners::build_shelves(&games, &cfg, &history);
        GameshelfApp {
            onboarding_open: false,
            onboarding_step: 0,
            config: cfg,
            history,
            games,
            shelves,
            detected_emulators: Vec::new(),
            active_shelf_idx: 0,
            selected_game_idx: 0,
            sort_target_shelf_id: "home".into(),
            top_bar_focus: TopBarFocus::Library,
            shelf_focus: ShelfFocus::Cover,
            active_modal: ActiveModal::None,
            details_game_id: None,
            intro_visible: false,
            intro_progress: 1.0,
            intro_first_frame_at: None,
            boot_started: Instant::now(),
            first_frame_logged: true,
            sleeping: false,
            launch_phase: 0.0,
            launching_title: String::new(),
            launching_cover_id: None,
            window_fullscreen: false,
            os_scale_factor: 1.0,
            physical_window_size: iced::Size::new(2560.0, 1440.0),
            ui_scale: 1.0,
            window_size: iced::Size::new(2560.0, 1440.0),
            last_interaction: Instant::now(),
            anim_last_tick: Instant::now(),
            carousel_visual_pos: 0.0,
            carousel_anim_from: 0.0,
            carousel_anim_to: 0.0,
            carousel_anim_start: None,
            bar_reveal_t: 1.0,
            bar_anim_start: None,
            bar_to_tools: false,
            lib_pill_pos: 0.0,
            backdrop_fade: 1.0,
            wave_time: 0.0,
            ach_scroll_id: iced::widget::scrollable::Id::new("test-ach-scroll"),
            ach_filter_pos: 0.0,
            ach_filter_from: 0.0,
            ach_filter_to: 0.0,
            ach_filter_start: None,
            ach_focus_anim_y: 0.0,
            appearance_peek_alpha: 1.0,
            appearance_peek_until: None,
            active_appearance_control: None,
            active_ach_stats_mtime: None,
            ach_sort_menu_open: false,
            ach_sort_focused: false,
            ach_sort_dropdown_idx: 0,
            pill_ach_anim: 0.0,
            pill_det_anim: 0.0,
            held_nav_key: None,
            todo_notice: None,
            active_dialog: None,
            dialog_focus_idx: 0,
            wp_discover_attempts: 0,
            wp_limit_reminded_games: HashSet::new(),
            uncat_empty_tip_shown: false,
            cover_handles: HashMap::new(),
            loading_covers: HashSet::new(),
            failed_covers: HashSet::new(),
            backdrop: None,
            prev_backdrop: None,
            loading_backdrop_for: None,
            hero_banner: None,
            loading_hero_for: None,
            ach_icons: HashMap::new(),
            loading_ach_icons: HashSet::new(),
            active_achievements: None,
            loading_achievements_for: None,
            achievement_source: None,
            achievement_request: 0,
            ach_filter: AchFilter::All,
            ach_sort: AchSort::UnlockedRarest,
            ach_focus_idx: 0,
            details_focus_idx: 0,
            manage_sub: ManageSubView::Root,
            manage_card_idx: 0,
            manage_card_open: false,
            manage_focus_idx: 0,
            manage_hide_confirm: false,
            manage_hide_confirm_idx: 0,
            manage_cover_hovered: false,
            manage_wp_hovered: false,
            manage_thumb_hovered: None,
            kb_return_to_manage: false,
            wallpapers: Vec::new(),
            keep_current_on_delete: true,
            busy_banner: None,
            studio_section: SettingsSection::Covers,
            studio_pane: StudioPane::Categories,
            studio_item_idx: 0,
            studio_stage_idx: 0,
            studio_exit_focused: false,
            studio_preview_game_id: None,
            studio_preview_backdrop: None,
            loading_studio_preview_for: None,
            search_query: String::new(),
            search_focus_idx: 0,
            search_scroll_id: iced::widget::scrollable::Id::new("test-search-scroll"),
            category_focus_idx: 0,
            kb_buffer: String::new(),
            kb_row: 1,
            kb_col: 0,
            new_custom_title: String::new(),
            new_custom_exe: String::new(),
            new_custom_args: String::new(),
            new_custom_shelf: "pc".to_string(),
            add_owned_query: String::new(),
            add_owned_store: GameSource::Epic,
            add_owned_results: Vec::new(),
            add_owned_loading: false,
            add_owned_focus_idx: 0,
            uninstall_step: UninstallStep::Choose,
            uninstall_focus: 0,
            uninstall_delete_data: false,
            uninstall_data_size: String::new(),
            exe_picker_candidates: Vec::new(),
            exe_picker_focus: 0,
            active_downloads: Vec::new(),
            downloads: downloads::Manager::default(),
            pending_launcher_failed: HashMap::new(),
            epic: Default::default(),
            completed_downloads: Vec::new(),
            downloads_focus_idx: 0,
            install_confirm_drives: Vec::new(),
            install_confirm_drive_idx: 0,
            install_confirm_desktop_shortcut: true,
            install_confirm_start_shortcut: false,
            install_confirm_focus: 0,
            install_confirm_estimated_bytes: 0,
            install_confirm_size_loading: false,
            uninstall_in_progress: None,
            store_auth_inline: None,
            game_meta_cache: HashMap::new(),
            pc_scan_running: false,
            pc_scan_results: Vec::new(),
            pc_scan_focus: 0,
            pending_emu_rom_prompt: None,
            auto_wp_attempted: HashSet::new(),
            info_fetch_in_flight: HashSet::new(),
            cover_crop_editing: false,
            cover_searching: false,
            details_dlc_expanded: false,
            settings_busy: HashMap::new(),
            settings_done: HashMap::new(),
            controller_brand: ControllerBrand::Xbox,
            detected_controller_brand: ControllerBrand::Xbox,
            detected_controller_name: Some("Xbox Wireless Controller".to_string()),
            controller_connected: true,
            playing_game_id: None,
            playing_started_at: None,
            playing_initial_unlocked: 0,
            now_playing_tab: NowPlayingTab::Achievements,
            now_playing_ach_idx: 0,
            #[cfg(feature="developer")]
            tools: {
                let mut t = developer::Tools::default();
                let marker = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("Gameshelf.developer").exists()))
                    .unwrap_or(false);
                if marker || std::env::args().any(|a| a == "--developer") {
                    t.enabled = true;
                }
                t
            },
            window_focused: true,
            available_update: None,
            update_download_pct: None,
            update_in_progress: false,
            toast: None,
            epic_connected: false,
            gog_connected: false,
            epic_owned_count: 0,
            gog_owned_count: 0,
            xbox_owned_count: 0,
            ubisoft_owned_count: 0,
            ea_owned_count: 0,
            store_auth_provider: StoreAuthProvider::Epic,
            store_auth_phase: StoreAuthPhase::SigningIn,
            store_auth_code: String::new(),
            store_auth_busy: false,
            store_auth_error: None,
            store_auth_focus: 0,
            store_auth_show_manual: false,
            store_auth_cancel: None,
            onboarding_step2_focus: 0,
            import_stores_focus: 0,
            import_stores_busy: false,
            import_stores_status: None,
            steam_owned_count: 1,
            power_menu_focus: 0,
            seen_unlocked_achievements: HashMap::new(),
            test_popup_cycle: 0,
            feedback_issues: Vec::new(),
            feedback_loading: false,
            feedback_error: None,
            feedback_filter: FeedbackFilter::All,
            feedback_selected_idx: 0,
            last_non_steam_poll: None,
        }
    }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn troubleshooting_preview_excludes_personal_values(){
        let mut app=test_app();
        app.config.steam.web_api_key="secret-test".into();
        app.games[0].title="Private Title".into();
        app.games[0].exe_path=Some(r"C:\Private\private-path.exe".into());
        app.studio_section=SettingsSection::Advanced;
        for l in [Lang::En, Lang::It]{
            app.config.language=l;
            let preview=support::summary(&app);
            assert!(preview.contains(support::REVISION));
            for value in ["secret-test","Private Title","private-path"]{assert!(!preview.contains(value));}
            drop(ui::studio::view(&app,StudioTab::Settings));
        }
    }

    #[test]
    fn download_controller_navigation_and_active_install_guard() {
        let mut app = test_app();
        app.config.audio.sound_enabled = false;
        app.config.steam.enabled = false;
        let _ = app.handle_nav(NavButton::Downloads);
        assert!(matches!(app.active_modal, ActiveModal::Downloads));
        for id in ["1245620", "714010"] {
            app.active_downloads.push(crate::model::DownloadSnapshot {
                appid: id.into(),
                phase: "Unconfirmed".into(),
                ..Default::default()
            });
        }
        let _ = app.handle_nav(NavButton::Up);
        assert_eq!(app.downloads_focus_idx, 1);
        let _ = app.handle_nav(NavButton::ActionX);
        assert_eq!(app.active_downloads.len(), 1);
        let _ = app.handle_nav(NavButton::Back);
        assert!(matches!(app.active_modal, ActiveModal::None));
        let _ = app.update(Message::RequestUninstallGame("steam-1245620".into()));
        assert!(matches!(app.active_modal, ActiveModal::Downloads));
        assert!(app.active_dialog.is_none());
    }

    #[test]
    fn discovery_separates_store_ids_and_links_only_matching_dlc(){
        let mut app=test_app();
        app.config.steam.enabled=true;
        app.config.stores.epic=true;
        let make=|source:GameSource,product:&str,installed:bool|{
            let mut g=app.games[0].clone();
            g.id=format!("{source:?}-{product}");
            g.source=source;
            g.appid=Some(product.into());
            g.installed=installed;
            g
        };
        let mut games=vec![make(GameSource::Steam,"1",false),make(GameSource::Epic,"1",true),
            make(GameSource::Steam,"1",true),make(GameSource::Steam,"2",true),make(GameSource::Steam,"3",false)];
        scanners::normalize_library(&mut games,&app.config);
        assert_eq!(games.len(),4);
        assert!(games[0].installed);
        let catalog=HashMap::from([(2,scanners::steam::LocalAppInfo{children:vec![],name:"Music".into(),app_type:"DLC".into(),has_parent:true,parent_id:Some(1)})]);
        scanners::steam::link_addons(&mut games,&catalog);
        assert_eq!(games.len(),3);
        assert_eq!(games[0].info.catalog_dlc,vec![("2".into(),"Music".into())]);
        assert!(games[1].info.catalog_dlc.is_empty());
        assert_eq!(providers::evidence(&games[2]),provider_core::Evidence::Known);
        app.config.stores.epic=false;
        scanners::normalize_library(&mut games,&app.config);
        assert_eq!(games.len(),2);
    }

    #[test]
    fn missing_local_game_relinks_without_losing_metadata(){
        let mut app=test_app();
        app.config.custom_games=vec![CustomGameConfig{id:"example".into(),title:"Local".into(),args:"-w".into(),exe:"missing-file.exe".into(),source:GameSource::Custom,..Default::default()}];
        drop(app.update(Message::RelocateCustom("custom-example".into(),None)));
        assert_eq!(app.config.custom_games[0].exe,"missing-file.exe");
        let path=std::env::current_exe().unwrap().display().to_string();
        drop(app.update(Message::RelocateCustom("custom-example".into(),Some(path))));
        let g=scanners::stores::build_custom_games(&app.config).pop().unwrap();
        assert_eq!(g.id,"custom-example");
        assert!(g.installed);
        assert_eq!(g.launch_args.as_deref(),Some("-w"));
    }

    #[test]
    fn mixed_provider_view_and_controller_are_scoped(){
        use crate::provider_core::ProviderId;
        let mut app=test_app();
        app.config.audio.sound_enabled=false;
        app.config.steam.enabled=false;
        app.active_downloads=crate::providers::tests::mixed_jobs(&mut app.downloads);
        let _=app.handle_nav(NavButton::Downloads);
        assert_eq!(app.active_downloads.len(),2);
        for lang in [Lang::En,Lang::It]{
            app.config.language=lang;
            drop(crate::ui::downloads::view(&app));
        }
        let epic=app.active_downloads.iter().find(|d|d.provider==ProviderId::Epic).unwrap().job();
        drop(app.download_action(epic,downloads::Action::PauseAll));
        let mut game=app.games[0].clone();
        game.installed=false;
        game.source=GameSource::Epic;
        game.id="epic-42".into();
        game.appid=Some("42".into());
        app.record_handoff(&game);
        app.record_handoff(&game);
        assert_eq!(app.active_downloads.len(),2);
        assert_eq!(app.active_downloads[0].phase,"Handoff");
        app.downloads_focus_idx=0;
        assert_eq!(downloads::actions(&app.active_downloads[0]),vec![downloads::Action::Check,downloads::Action::Manage,downloads::Action::Dismiss]);
        drop(app.handle_nav(NavButton::ActionX));
        assert_eq!(app.active_downloads.len(),1);
        assert_eq!(app.active_downloads[0].provider,ProviderId::Steam);
    }

    #[test]
    fn d01_repeated_desktop_install_reuses_a_single_request() {
        let mut app = test_app();
        app.config.audio.sound_enabled = false;
        app.config.steam.enabled = false;
        let req=downloads::Request { title:"Example".into(), root:"C".into(),desktop:false,start:false,since:Instant::now() };
        // Build tasks but never run the executor or send a command.
        for _ in 0..2 {
            drop(app.request_client_install("123".into(),req.clone(),true));
        }
        assert_eq!(app.downloads.requests.len(),1);
        assert_eq!(app.active_downloads.len(),1);
        assert_eq!(app.active_downloads[0].phase,"Awaiting");
    }

    #[test]
    fn steam_install_options_are_reachable_in_both_directions() {
        let mut app = test_app();
        app.config.audio.sound_enabled = false;
        app.active_modal = ActiveModal::InstallConfirm("steam-714010".into());
        let offset = app.install_confirm_drives.len();
        app.install_confirm_focus = offset + 4;
        let _ = app.handle_nav(NavButton::ActionY);
        assert!(matches!(app.active_modal, ActiveModal::InstallConfirm(_)));
        assert!(app.downloads.requests.is_empty());
        let _ = app.handle_nav(NavButton::Right);
        assert_eq!(app.install_confirm_focus, offset + 2);
        let _ = app.handle_nav(NavButton::Left);
        assert_eq!(app.install_confirm_focus, offset + 4);
        let _ = app.handle_nav(NavButton::Up);
        assert_eq!(app.install_confirm_focus, offset + 3);
        let _ = app.handle_nav(NavButton::Left);
        assert_eq!(app.install_confirm_focus, offset + 2);
    }

    #[test]
    fn vdf_and_acf_parsing() {
        let sample = r#"
        "AppState"
        {
            "appid"     "1245620"
            "name"      "ELDEN RING"
            "SizeOnDisk" "71248605883"
            "installdir" "ELDEN RING"
        }"#;
        let tree = scanners::steam::parse_vdf(sample);
        let app = tree.get("AppState").expect("AppState");
        assert_eq!(app.get_str("appid"), Some("1245620"));
        assert_eq!(app.get_str("name"), Some("ELDEN RING"));
        assert_eq!(app.get_str("SizeOnDisk"), Some("71248605883"));
    }

    #[test]
    fn binary_kv_achievement_schema_localization() {
        // Construct minimal Steam UserGameStatsSchema binary KV for appid "1245620"
        let mut b = Vec::new();
        let push_cstr = |buf: &mut Vec<u8>, s: &str| {
            buf.extend_from_slice(s.as_bytes());
            buf.push(0);
        };
        b.push(0); push_cstr(&mut b, "1245620");
        b.push(0); push_cstr(&mut b, "stats");
        b.push(0); push_cstr(&mut b, "1");
        b.push(0); push_cstr(&mut b, "bits");
        b.push(0); push_cstr(&mut b, "0");
        b.push(1); push_cstr(&mut b, "name"); push_cstr(&mut b, "ACH00");
        b.push(0); push_cstr(&mut b, "display");
        b.push(0); push_cstr(&mut b, "name");
        b.push(1); push_cstr(&mut b, "english"); push_cstr(&mut b, "Elden Ring");
        b.push(1); push_cstr(&mut b, "italian"); push_cstr(&mut b, "Anello ancestrale");
        b.push(8); // end name
        b.push(0); push_cstr(&mut b, "desc");
        b.push(1); push_cstr(&mut b, "english"); push_cstr(&mut b, "Obtained all");
        b.push(1); push_cstr(&mut b, "italian"); push_cstr(&mut b, "Tutti gli obiettivi");
        b.push(8); // end desc
        b.push(1); push_cstr(&mut b, "icon"); push_cstr(&mut b, "abc123.jpg");
        b.push(8); // end display
        b.push(8); // end bit 0
        b.push(8); // end bits
        b.push(8); // end stat 1
        b.push(8); // end stats
        b.push(8); // end app
        b.push(8); // end root

        let en = scanners::steam::parse_steam_achievement_schema(&b, "1245620", Lang::En);
        assert_eq!(en.len(), 1);
        assert_eq!(en[0].name, "Elden Ring");
        assert_eq!(en[0].description, "Obtained all");

        let it = scanners::steam::parse_steam_achievement_schema(&b, "1245620", Lang::It);
        assert_eq!(it[0].name, "Anello ancestrale");
        assert_eq!(it[0].description, "Tutti gli obiettivi");
    }

    #[test]
    fn i18n_dates_and_genres() {
        assert_eq!(i18n::format_date(Lang::En, "2022-02-23"), "Feb 23, 2022");
        assert_eq!(i18n::format_date(Lang::It, "2022-02-23"), "23 feb 2022");
        assert_eq!(i18n::translate_genres(Lang::It, "Action; RPG"), "Azione, RPG");
        assert_eq!(i18n::translate_genres(Lang::En, "Action; RPG"), "Action, RPG");
    }

    #[test]
    fn universal_search_includes_installed_and_new_games() {
        let mut app = test_app();
        assert_eq!(ui::search::matching_games(&app).len(), 3);
        app.search_query = "aim".into();
        let hits = ui::search::matching_games(&app);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Aimlabs");
        assert!(!hits[0].installed);
    }

    #[test]
    fn controller_navigation_and_true_sleep() {
        let mut app = test_app();
        // Menu opens A2 3-Pane Focus Stage Settings on Categories pane (Covers)
        let _ = app.handle_nav(NavButton::Menu);
        assert_eq!(app.active_modal, ActiveModal::Studio(StudioTab::Settings));
        assert_eq!(app.studio_section, SettingsSection::Covers);
        assert_eq!(app.studio_pane, StudioPane::Categories);

        // Down switches category to Display; Right enters Items; Right enters Stage
        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.studio_section, SettingsSection::Display);
        let _ = app.handle_nav(NavButton::Right);
        assert_eq!(app.studio_pane, StudioPane::Items);
        let _ = app.handle_nav(NavButton::Right);
        assert_eq!(app.studio_pane, StudioPane::Stage);

        // Right in Stage adjusts AccentColor
        let prev_acc = app.config.appearance.accent;
        let _ = app.handle_nav(NavButton::Right);
        assert_ne!(app.config.appearance.accent, prev_acc);

        // Back steps cleanly Stage -> Items -> Categories
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.studio_pane, StudioPane::Items);
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.studio_pane, StudioPane::Categories);

        // LB / RB switch categories cleanly from anywhere
        let _ = app.handle_nav(NavButton::NextTab);
        assert_eq!(app.studio_section, SettingsSection::Clock);
        let _ = app.handle_nav(NavButton::PrevTab);
        assert_eq!(app.studio_section, SettingsSection::Display);

        // CycleClockMode cycles Off -> 12h -> 24h -> Off
        app.config.appearance.show_clock = false;
        let _ = app.update(Message::CycleClockMode(true));
        assert!(app.config.appearance.show_clock && !app.config.appearance.clock24);
        let _ = app.update(Message::CycleClockMode(true));
        assert!(app.config.appearance.show_clock && app.config.appearance.clock24);
        let _ = app.update(Message::CycleClockMode(true));
        assert!(!app.config.appearance.show_clock);

        // One B press closes Categories back to shelf
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::None);

        // Down -> Details -> Confirm opens Cinematic Info
        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.shelf_focus, ShelfFocus::Details);
        let _ = app.handle_nav(NavButton::Confirm);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Info));
        assert!(!app.details_dlc_expanded);
        // Toggle D3 DLC drawer when DLCs are present
        if let Some(g) = app.games.iter_mut().find(|g| Some(&g.id) == app.details_game_id.as_ref()) {
            g.info.catalog_dlc.push(("999001".into(), "Test Expansion".into()));
        }
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.details_dlc_expanded);
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(!app.details_dlc_expanded);
        // RB -> Achievements -> Manage
        let _ = app.handle_nav(NavButton::NextTab);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Achievements));
        let _ = app.handle_nav(NavButton::NextTab);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Manage));
        // B closes Details
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::None);

        // True Sleep clears texture caches and wakes cleanly
        let dummy = iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        app.cover_handles.insert(("custom-botw".into(), false), dummy.clone());
        app.backdrop = Some(("custom-botw".into(), dummy));
        app.enter_true_sleep();
        assert!(app.sleeping);
        assert!(app.cover_handles.is_empty());
        assert!(app.backdrop.is_none());
        app.exit_true_sleep();
        assert!(!app.sleeping);
    }

    #[test]
    fn animations_and_appearance_peek_settle() {
        let mut app = test_app();
        // No game wallpaper active -> PS4 wave default background animates gently
        assert!(app.has_active_animations());
        let dummy = iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        app.backdrop = Some(("custom-botw".into(), dummy));
        // With active wallpaper settled, GPU drops to 0 FPS at rest
        assert!(!app.has_active_animations());

        // Advancing selection activates demand-driven 270ms cubic-bezier carousel glide
        let _ = app.update(Message::SelectGame(1));
        assert!(app.has_active_animations());
        let settle_t = app.carousel_anim_start.unwrap() + Duration::from_millis(280);
        let _ = app.update(Message::AnimTick(settle_t));
        assert!((app.carousel_visual_pos - 1.0).abs() < 0.01);

        // Adjusting Appearance triggers transparent peek, then settles back to 1.0 after 850ms
        let _ = app.update(Message::SetCoverSize(115));
        assert!(app.appearance_peek_until.is_some());
        for _ in 0..10 {
            let now = app.anim_last_tick + Duration::from_millis(16);
            let _ = app.update(Message::AnimTick(now));
        }
        assert!(app.appearance_peek_alpha < 0.5);

        let after_peek = app.appearance_peek_until.unwrap() + Duration::from_millis(20);
        app.anim_last_tick = after_peek - Duration::from_millis(16);
        for step in 0..60 {
            let _ = app.update(Message::AnimTick(after_peek + Duration::from_millis(step * 16)));
        }
        assert!((app.appearance_peek_alpha - 1.0).abs() < 0.02);

        // Reduced motion snaps immediately instead of running frame animations
        let _ = app.update(Message::ToggleReducedMotion(true));
        let _ = app.update(Message::SelectGame(0));
        assert!((app.carousel_visual_pos - 0.0).abs() < 0.001);
        assert!(!app.has_active_animations());
    }

    #[test]
    fn steam_bitmask_achievements_and_rom_cleanup() {
        assert_eq!(
            scanners::emulators::clean_rom_title("Mario Kart 8 Deluxe v3.0.5-002 (USA) [0100152000022000]"),
            "Mario Kart 8 Deluxe"
        );

        // Minimal valid UserGameStats_<uid>_1874000.bin layout: cache -> "1" (data 0xFFFFFFFF, bit 0 ts) + "2" (data 0x0A, bits 1,3 ts)
        let mut raw = Vec::new();
        raw.extend_from_slice(&[0]);
        raw.extend_from_slice(b"cache\0");
        raw.extend_from_slice(&[0]);
        raw.extend_from_slice(b"1\0");
        raw.push(2);
        raw.extend_from_slice(b"data\0");
        raw.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        raw.push(0);
        raw.extend_from_slice(b"AchievementTimes\0");
        raw.push(2);
        raw.extend_from_slice(b"0\0");
        raw.extend_from_slice(&1_795_000_000u32.to_le_bytes());
        raw.push(8);
        raw.push(8);
        raw.extend_from_slice(&[0]);
        raw.extend_from_slice(b"2\0");
        raw.push(2);
        raw.extend_from_slice(b"data\0");
        raw.extend_from_slice(&0x0000_000Au32.to_le_bytes());
        raw.push(0);
        raw.extend_from_slice(b"AchievementTimes\0");
        raw.push(2);
        raw.extend_from_slice(b"1\0");
        raw.extend_from_slice(&1_795_111_111u32.to_le_bytes());
        raw.push(2);
        raw.extend_from_slice(b"3\0");
        raw.extend_from_slice(&1_795_222_222u32.to_le_bytes());
        raw.push(8);
        raw.push(8);
        raw.push(8);
        raw.push(8);

        let unlocks = scanners::steam::parse_user_game_stats_unlocks(&raw);
        assert_eq!(unlocks.len(), 34);
        assert_eq!(unlocks.get(&("1".to_string(), 0)), Some(&1_795_000_000));
        assert_eq!(unlocks.get(&("2".to_string(), 1)), Some(&1_795_111_111));
        assert_eq!(unlocks.get(&("2".to_string(), 3)), Some(&1_795_222_222));

        // Verify against the actual Steam files on this PC when present
        let cfg = SteamConfig::default();
        if std::path::Path::new(r"C:\Program Files (x86)\Steam\appcache\stats\UserGameStatsSchema_1874000.bin").exists() {
            let sum = scanners::steam::load_local_steam_achievements(&cfg, "1874000", Lang::It)
                .expect("1874000 local achievements");
            println!("Real local 1874000 achievements: {} / {}", sum.unlocked, sum.total);
            assert_eq!(sum.total, 34);
            assert_eq!(sum.unlocked, 34);
        }

        // Verify BackdropLoaded { handle: None } clears previous game wallpaper cleanly (no bleed)
        let mut app = test_app();
        let dummy = iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        app.backdrop = Some(("steam-1245620".into(), dummy));
        let cur_id = app.current_game().unwrap().id.clone();
        let _ = app.update(Message::BackdropLoaded {
            game_id: cur_id,
            handle: None,
        });
        assert!(app.backdrop.is_none());
    }

    #[test]
    fn home_non_wrap_and_store_xml_parsers() {
        let mut app = test_app();
        // Every shelf starts centered at index 0 with zero wrap-around to the left
        for s_idx in 0..app.shelves.len() {
            let _ = app.update(Message::SelectShelf(s_idx));
            assert_eq!(app.selected_game_idx, 0);
            let _ = app.update(Message::StepGame(-1));
            assert_eq!(app.selected_game_idx, 0);
        }
        let _ = app.update(Message::SelectShelf(0));

        let xml = r#"<Game configVersion="1"><Executable Name="Game.exe"/><ShellVisuals DefaultDisplayName="Test Xbox Title" Square150x150Logo="Assets\Logo.png"/></Game>"#;
        assert_eq!(
            scanners::stores::extract_xml_attr(xml, "DefaultDisplayName").as_deref(),
            Some("Test Xbox Title")
        );
        assert_eq!(
            scanners::stores::extract_xml_attr(xml, "Name").as_deref(),
            Some("Game.exe")
        );
        assert_eq!(
            scanners::stores::extract_xml_attr(xml, "Square150x150Logo").as_deref(),
            Some(r"Assets\Logo.png")
        );
    }

    #[test]
    fn achievements_sort_controller_and_resume_sections() {
        let mut app = test_app();
        // Even with wrap_around configured true in legacy JSON, StepGame(-1) does not wrap past 0
        app.config.appearance.wrap_around = true;
        let _ = app.update(Message::StepGame(-1));
        assert_eq!(app.selected_game_idx, 0);

        // Open Achievements and navigate with controller to Sort button -> Dropdown -> Pick Rarest -> Back closes clean
        let _ = app.update(Message::OpenDetails(DetailsTab::Achievements));
        assert_eq!(app.ach_filter, AchFilter::All);
        assert!(!app.ach_sort_focused);
        let _ = app.handle_nav(NavButton::Right); // Unlocked
        let _ = app.handle_nav(NavButton::Right); // Locked
        let _ = app.handle_nav(NavButton::Right); // Sort button
        assert!(app.ach_sort_focused);
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.ach_sort_menu_open);
        let _ = app.handle_nav(NavButton::Down);
        let _ = app.handle_nav(NavButton::Confirm);
        assert_eq!(app.ach_sort, AchSort::Rarest);
        assert!(!app.ach_sort_menu_open);
        // Opening again and pressing Back closes only the dropdown, keeping Details open
        let _ = app.handle_nav(NavButton::ActionX);
        assert!(app.ach_sort_menu_open);
        let _ = app.handle_nav(NavButton::Back);
        assert!(!app.ach_sort_menu_open);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Achievements));
    }

    #[test]
    fn rebuild_shelves_promotes_last_played_and_syncs_carousel() {
        let mut app = test_app();
        // Add a second PC game that sorts alphabetically BEFORE "steam-1245620" ("Alpha PC")
        let mut earlier_alpha = app.games[0].clone();
        earlier_alpha.id = "alpha-pc".into();
        earlier_alpha.title = "Alpha PC".into();
        earlier_alpha.shelf_id = "pc".into();
        earlier_alpha.last_played = 0;
        let mut tied_gamma = app.games[0].clone();
        tied_gamma.id = "gamma-pc".into();
        tied_gamma.title = "Gamma PC".into();
        tied_gamma.shelf_id = "pc".into();
        tied_gamma.last_played = 0;
        app.games.push(earlier_alpha);
        app.games.push(tied_gamma);

        // Even under SortMode::Title, unambiguous last-played ("steam-1245620") promotes to index 0
        app.config.ui.sorts.insert("pc".into(), SortMode::Title);
        app.rebuild_shelves_inner(false, Some("pc"));
        let pc = app.shelves.iter().find(|s| s.id == "pc").unwrap();
        assert_eq!(pc.games[0].id, "steam-1245620");

        // Selecting index 2 and rebuilding syncs carousel_visual_pos whenever selected_game_idx changes
        app.selected_game_idx = 2;
        app.carousel_visual_pos = 2.0;
        app.carousel_anim_to = 2.0;
        app.carousel_anim_start = Some(Instant::now());
        app.games.retain(|g| g.id != "gamma-pc");
        app.rebuild_shelves();
        assert_eq!(app.selected_game_idx, 0);
        assert!((app.carousel_visual_pos - 0.0).abs() < 0.001);
        assert!((app.carousel_anim_to - 0.0).abs() < 0.001);
        assert!(app.carousel_anim_start.is_none());
    }

    #[test]
    fn steam_collections_parsing_and_categories_workflow() {
        let raw_json = r#"[
          ["user-collections.uc-1", {
            "key": "user-collections.uc-1",
            "value": "{\"id\":\"uc-1\",\"name\":\"1| GIOCANDO\",\"added\":[1245620,753640],\"removed\":[753640]}"
          }],
          ["user-collections.uc-2", {
            "key": "user-collections.uc-2",
            "value": "{\"id\":\"uc-2\",\"name\":\"2| \u231B DA GIOCARE\",\"added\":[1874000],\"removed\":[]}"
          }],
          ["user-collections.uc-del", {
            "key": "user-collections.uc-del",
            "is_deleted": true,
            "value": "{\"id\":\"uc-del\",\"name\":\"Deleted\",\"added\":[10],\"removed\":[]}"
          }]
        ]"#;

        let cols = scanners::steam::parse_steam_collections_json(raw_json);
        assert_eq!(cols.len(), 2);
        assert_eq!(cols[0].name, "1| GIOCANDO");
        assert_eq!(cols[0].game_ids, vec!["steam-1245620".to_string()]);
        assert!(!cols[0].pinned);
        assert_eq!(cols[1].name, "2| DA GIOCARE");
        assert_eq!(cols[1].game_ids, vec!["steam-1874000".to_string()]);

        let mut app = test_app();
        let _ = app.update(Message::CreateCategory("Sci-Fi".into()));
        assert_eq!(app.config.ui.categories.len(), 1);
        let cat_id = app.config.ui.categories[0].id.clone();
        assert!(app.shelves.iter().any(|s| s.id == format!("cat:{cat_id}")));

        let _ = app.update(Message::ToggleGameInCategory(cat_id.clone(), "steam-1245620".into()));
        let cat_shelf = app.shelves.iter().find(|s| s.id == format!("cat:{cat_id}")).unwrap();
        assert_eq!(cat_shelf.games.len(), 1);
        assert_eq!(cat_shelf.games[0].id, "steam-1245620");

        // Verify Search Up/Down clamps safely and M5-A Manage flat controller nav traverses all controls
        let _ = app.update(Message::OpenSearch);
        let _ = app.handle_nav(NavButton::Down);
        let _ = app.handle_nav(NavButton::Down);
        let _ = app.handle_nav(NavButton::Down);
        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.search_focus_idx, 3);

        let _ = app.update(Message::OpenDetails(DetailsTab::Manage));
        assert_eq!(app.manage_card_idx, 0);
        assert!(!app.manage_card_open);
        let gid = app.current_game().unwrap().id.clone();

        // Quick ActionX cycles framing on Cover Art card (default Top -> Contain)
        let _ = app.handle_nav(NavButton::ActionX);
        assert_eq!(
            app.config.ui.cover_frames.get(&gid).copied(),
            Some(CoverFraming::Contain)
        );

        // Open Cover Art card -> switch framing to Cover -> Back to 4 cards
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.manage_card_open);
        assert_eq!(app.manage_focus_idx, 0);
        let _ = app.handle_nav(NavButton::Right); // 1: Find New
        let _ = app.handle_nav(NavButton::Right); // 2: Cover
        assert_eq!(app.manage_focus_idx, 2);
        let _ = app.handle_nav(NavButton::Confirm);
        assert_eq!(
            app.config.ui.cover_frames.get(&gid).copied(),
            Some(CoverFraming::Cover)
        );
        let _ = app.handle_nav(NavButton::Back);
        assert!(!app.manage_card_open);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Manage));

        // Move 1D Right across cards to Game & Files (3), open, verify Back collapses open card, then re-open and toggle Visibility -> Hidden
        let _ = app.handle_nav(NavButton::Right); // 1: Wallpapers
        let _ = app.handle_nav(NavButton::Right); // 2: Categories
        let _ = app.handle_nav(NavButton::Right); // 3: Game & Files
        assert_eq!(app.manage_card_idx, 3);
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.manage_card_open);
        let _ = app.handle_nav(NavButton::Back);
        assert!(!app.manage_card_open);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Manage));

        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.manage_card_open);
        let _ = app.handle_nav(NavButton::Right); // 1: Folder
        let _ = app.handle_nav(NavButton::Right); // 2: Change .exe
        let _ = app.handle_nav(NavButton::Right); // 3: Hide button
        assert_eq!(app.manage_focus_idx, 3);
        assert!(!app.config.ui.hidden.contains(&gid));

        // Pressing Confirm on Hide opens confirmation alert with Cancel focused (idx 0)
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.manage_hide_confirm);
        assert_eq!(app.manage_hide_confirm_idx, 0);
        assert!(!app.config.ui.hidden.contains(&gid));

        // Confirming Cancel dismisses alert without hiding
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(!app.manage_hide_confirm);
        assert!(!app.config.ui.hidden.contains(&gid));

        // Re-open alert -> move Right to "Hide game" (idx 1) -> Confirm hides & resets modal
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.manage_hide_confirm);
        let _ = app.handle_nav(NavButton::Right);
        assert_eq!(app.manage_hide_confirm_idx, 1);
        let _ = app.handle_nav(NavButton::Confirm);
        assert!(app.config.ui.hidden.contains(&gid));
        assert!(!app.manage_hide_confirm);
        assert!(!app.manage_card_open);
        assert_eq!(app.active_modal, ActiveModal::None);
    }

    #[test]
    fn removable_reorderable_shelves_swapped_pills_and_modal_launch_guard() {
        let mut app = test_app();
        assert!(app.shelves.iter().any(|s| s.id == "home"));

        // Any shelf including Home can be hidden and reordered
        let _ = app.update(Message::ToggleShelfVisible("home".into()));
        assert!(!app.shelves.iter().any(|s| s.id == "home"));

        let first_before = app.shelves[0].id.clone();
        let second_before = app.shelves[1].id.clone();
        let _ = app.update(Message::MoveShelfUp(second_before.clone()));
        assert_eq!(app.shelves[0].id, second_before);
        assert_eq!(app.shelves[1].id, first_before);

        // Cannot hide the very last remaining top-bar tab
        let remaining: Vec<String> = app.shelves.iter().map(|s| s.id.clone()).collect();
        for sid in remaining {
            let _ = app.update(Message::ToggleShelfVisible(sid));
        }
        assert_eq!(app.shelves.len(), 1);

        // Swapped dock nav: Down -> Details (left), Right -> Achievements (right), Left -> Details
        app.shelf_focus = ShelfFocus::Cover;
        app.active_achievements = Some(AchievementSummary {
            unlocked: 2,
            total: 29,
            items: Vec::new(),
            unavailable_reason: None,
        });
        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.shelf_focus, ShelfFocus::Details);
        let _ = app.handle_nav(NavButton::Right);
        assert_eq!(app.shelf_focus, ShelfFocus::Achievements);
        let _ = app.handle_nav(NavButton::Left);
        assert_eq!(app.shelf_focus, ShelfFocus::Details);

        // Modal guard prevents LaunchSelected while modal is open
        let _ = app.update(Message::OpenDetails(DetailsTab::Info));
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Info));
        let _ = app.update(Message::LaunchSelected);
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Info));
    }

    #[test]
    fn responsive_viewport_scaling_across_resolutions_and_aspects() {
        let mut app = test_app();
        let cases: &[(f32, f32, f64, f64, f32, f32)] = &[
            (2560.0, 1440.0, 1.0, 1.0, 2560.0, 1440.0),
            (2560.0, 1440.0, 1.25, 0.8, 2560.0, 1440.0),
            (1920.0, 1080.0, 1.0, 0.75, 2560.0, 1440.0),
            (3840.0, 2160.0, 1.0, 1.5, 2560.0, 1440.0),
            (1280.0, 720.0, 1.0, 0.5, 2560.0, 1440.0),
            (3440.0, 1440.0, 1.0, 1.0, 3440.0, 1440.0),
            (5120.0, 1440.0, 1.0, 1.0, 5120.0, 1440.0),
            (2560.0, 1600.0, 1.0, 1.0, 2560.0, 1600.0),
            (1280.0, 800.0, 1.0, 0.5, 2560.0, 1600.0),
            (1600.0, 1200.0, 1.0, 0.625, 2560.0, 1920.0),
        ];

        for &(pw, ph, dpi, expected_scale, expected_lw, expected_lh) in cases {
            let s = compute_viewport_scale(pw, ph, dpi);
            assert!(
                (s - expected_scale).abs() < 0.001,
                "scale mismatch for {pw}x{ph}@{dpi}: got {s}, expected {expected_scale}"
            );
            app.apply_physical_metrics(iced::Size::new(pw, ph), dpi);
            assert!(
                (app.window_size.width - expected_lw).abs() < 1.5,
                "logical width mismatch for {pw}x{ph}@{dpi}: got {}",
                app.window_size.width
            );
            assert!(
                (app.window_size.height - expected_lh).abs() < 1.5,
                "logical height mismatch for {pw}x{ph}@{dpi}: got {}",
                app.window_size.height
            );
        }
    }

    #[test]
    fn uncategorized_shelf_includes_all_visible_uncategorized_games() {
        let mut app = test_app();
        // Initially no categories exist: all visible games (both installed & uninstalled) are in Uncategorized
        let uncat = app
            .shelves
            .iter()
            .find(|s| s.id == "uncategorized")
            .expect("Built-in uncategorized shelf must exist");
        assert!(!uncat.id.starts_with("cat:"));
        assert_eq!(uncat.games.len(), 3);
        assert!(uncat.games.iter().any(|g| g.id == "steam-714010" && !g.installed));

        // Assigning one game to a category removes it from Uncategorized; hiding another removes it too
        let _ = app.update(Message::CreateCategory("Favs".into()));
        let cid = app.config.ui.categories[0].id.clone();
        let _ = app.update(Message::ToggleGameInCategory(cid, "steam-1245620".into()));
        let _ = app.update(Message::ToggleHideGame("custom-botw".into()));

        let uncat_after = app
            .shelves
            .iter()
            .find(|s| s.id == "uncategorized")
            .expect("Uncategorized shelf remains");
        let ids: Vec<&str> = uncat_after.games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, vec!["steam-714010"]);
    }

    #[test]
    fn details_modal_stays_pinned_after_removing_from_active_category() {
        let mut app = test_app();
        let _ = app.update(Message::CreateCategory("RPG".into()));
        let cid = app.config.ui.categories[0].id.clone();
        let _ = app.update(Message::ToggleGameInCategory(
            cid.clone(),
            "steam-1245620".into(),
        ));
        let _ = app.update(Message::ToggleGameInCategory(
            cid.clone(),
            "custom-botw".into(),
        ));

        let cat_shelf_idx = app
            .shelves
            .iter()
            .position(|s| s.id == format!("cat:{cid}"))
            .unwrap();
        let _ = app.update(Message::SelectShelf(cat_shelf_idx));

        // Open Details -> Manage for whichever game is selected on the category shelf
        let opened_id = app.current_game().unwrap().id.clone();
        let other_id = if opened_id == "steam-1245620" {
            "custom-botw"
        } else {
            "steam-1245620"
        };
        let _ = app.update(Message::OpenDetails(DetailsTab::Manage));
        assert_eq!(app.details_game().map(|g| g.id.as_str()), Some(opened_id.as_str()));

        // Removing the opened game from this active category removes it from the underlying shelf,
        // yet the Details modal must remain pinned to opened_id (NOT switch to other_id or close)
        let _ = app.update(Message::ToggleGameInCategory(cid.clone(), opened_id.clone()));
        assert_eq!(app.active_modal, ActiveModal::Details(DetailsTab::Manage));
        assert_eq!(app.details_game().map(|g| g.id.as_str()), Some(opened_id.as_str()));
        assert_ne!(app.details_game().map(|g| g.id.as_str()), Some(other_id));

        // Explicitly closing the modal clears details_game_id
        let _ = app.update(Message::CloseModal);
        assert_eq!(app.active_modal, ActiveModal::None);
        assert!(app.details_game_id.is_none());
    }

    #[test]
    fn wallpaper_filter_respects_resolution_and_aspect() {
        assert!(media::matches_wallpaper_filter(
            1920,
            1080,
            WallpaperMinRes::Fhd1080,
            WallpaperAspect::Ratio16x9
        ));
        assert!(!media::matches_wallpaper_filter(
            1920,
            1080,
            WallpaperMinRes::Qhd1440,
            WallpaperAspect::Ratio16x9
        ));
        assert!(media::matches_wallpaper_filter(
            3440,
            1440,
            WallpaperMinRes::Qhd1440,
            WallpaperAspect::Ratio21x9
        ));
        assert!(!media::matches_wallpaper_filter(
            3440,
            1440,
            WallpaperMinRes::Qhd1440,
            WallpaperAspect::Ratio16x9
        ));
        assert!(media::matches_wallpaper_filter(
            1280,
            720,
            WallpaperMinRes::Any,
            WallpaperAspect::AnyLandscape
        ));
        assert!(!media::matches_wallpaper_filter(
            1080,
            1920,
            WallpaperMinRes::Any,
            WallpaperAspect::AnyLandscape
        ));
    }

    #[test]
    fn search_warmup_queues_missing_covers_and_clears_failures() {
        let mut app = test_app();
        assert!(app.loading_covers.is_empty());

        let _ = app.update(Message::OpenSearch);
        assert!(app.loading_covers.contains(&("steam-1245620".into(), false)));
        assert!(app.loading_covers.contains(&("custom-botw".into(), false)));
        assert!(app.loading_covers.contains(&("steam-714010".into(), true)));

        let _ = app.update(Message::CoverLoadFailed {
            game_id: "steam-1245620".into(),
            desaturated: false,
        });
        assert!(!app.loading_covers.contains(&("steam-1245620".into(), false)));

        let _ = app.update(Message::SearchChanged("elden".into()));
        assert!(app.loading_covers.contains(&("steam-1245620".into(), false)));
    }

    #[test]
    fn uncategorized_hide_when_empty_setting_and_auto_tip() {
        let mut app = test_app();
        let _ = app.update(Message::CreateCategory("Everything".into()));
        let cid = app.config.ui.categories[0].id.clone();

        // Categorize 2 of 3 visible games -> Uncategorized still has 1 game
        let _ = app.update(Message::ToggleGameInCategory(cid.clone(), "steam-1245620".into()));
        let _ = app.update(Message::ToggleGameInCategory(cid.clone(), "custom-botw".into()));
        assert!(app.active_dialog.is_none());

        // Categorize final visible game -> triggers one-time Help tip offering "Hide when empty"
        let _ = app.update(Message::ToggleGameInCategory(cid, "steam-714010".into()));
        assert!(app.shelves.iter().any(|s| s.id == "uncategorized" && s.games.is_empty()));
        let dlg = app.active_dialog.as_ref().expect("Empty-uncategorized help tip expected");
        assert_eq!(dlg.kind, DialogKind::Help);
        assert_eq!(
            dlg.primary_action,
            Some(DialogAction::EnableHideUncategorizedWhenEmpty)
        );

        // Activating the fast button enables hide_uncategorized_when_empty and hides shelf when empty
        let _ = app.update(Message::TriggerDialogPrimary);
        assert!(app.active_dialog.is_none());
        assert!(app.config.ui.hide_uncategorized_when_empty);
        assert!(!app.shelves.iter().any(|s| s.id == "uncategorized"));

        // Built-in candidate list (used by Settings -> Shelves & Categories) still keeps Uncategorized row
        let all_candidates =
            scanners::build_all_candidate_shelves(&app.games, &app.config, &app.history);
        assert!(all_candidates.iter().any(|s| s.id == "uncategorized"));
    }

    #[test]
    fn help_and_danger_dialogs_wallpaper_delete_reset_and_uninstalled_folder() {
        let mut app = test_app();

        // 1. Wallpaper discover failure opens Help dialog with fast jump to Settings -> Wallpaper Search
        let _ = app.update(Message::OpenDetails(DetailsTab::Manage));
        let _ = app.update(Message::WallpaperDiscovered(
            "steam-1245620".into(),
            Err("No match".into()),
        ));
        let dlg = app.active_dialog.as_ref().expect("Wallpaper help dialog");
        assert_eq!(dlg.kind, DialogKind::Help);
        assert_eq!(
            dlg.primary_action,
            Some(DialogAction::OpenSettingsSection(SettingsSection::Wallpapers))
        );
        let _ = app.update(Message::TriggerDialogPrimary);
        assert!(app.active_dialog.is_none());
        assert_eq!(app.active_modal, ActiveModal::Studio(StudioTab::Settings));
        assert_eq!(app.studio_section, SettingsSection::Wallpapers);

        // 2. Delete Category confirmation (a) requires explicit confirm before deleting
        let _ = app.update(Message::CreateCategory("TempCat".into()));
        let cid = app.config.ui.categories[0].id.clone();
        let _ = app.update(Message::RequestDeleteCategory(cid.clone()));
        assert_eq!(app.config.ui.categories.len(), 1);
        assert_eq!(app.dialog_focus_idx, 0); // Cancel focused safely by default
        let _ = app.update(Message::TriggerDialogPrimary);
        assert!(app.config.ui.categories.is_empty());

        // 3. Reset Appearance confirmation (b) requires explicit confirm before resetting
        app.config.appearance.cover_size = 128;
        let _ = app.update(Message::RequestResetAppearance);
        assert_eq!(app.config.appearance.cover_size, 128);
        let _ = app.update(Message::TriggerDialogPrimary);
        assert_eq!(
            app.config.appearance.cover_size,
            AppearanceConfig::default().cover_size
        );

        // 4. OpenInstallFolder on uninstalled New Games entry opens Help dialog (e)
        app.details_game_id = Some("steam-714010".into());
        let _ = app.update(Message::OpenInstallFolder);
        let folder_dlg = app.active_dialog.as_ref().expect("Uninstalled folder help");
        assert_eq!(folder_dlg.kind, DialogKind::Help);
    }

    #[test]
    fn wallpaper_max_5_prunes_oldest_inactive_and_reads_dimensions() {
        let gid = "__test_wp_cap_prune__";
        let dir = media::wallpaper_dir(gid);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test wp dir");

        let make_png = |path: &std::path::Path, w: u32, h: u32| {
            let img = image::RgbaImage::from_pixel(w, h, image::Rgba([40, 80, 120, 255]));
            img.save(path).expect("save png");
        };
        for idx in 1..=5u64 {
            let p = dir.join(format!("wp_{idx}.png"));
            make_png(&p, 16 * idx as u32, 9 * idx as u32);
            let secs = 1_700_000_000 + idx * 10;
            let st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
            let f = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
            let _ = f.set_modified(st);
        }
        // Mark wp_3 (middle) as active: adding a 6th wallpaper must keep wp_3 active, prune wp_1 (oldest non-active),
        // and append the new wallpaper at the very end without changing active selection.
        assert!(media::select_wallpaper(gid, "wp_3.png").is_ok());

        let tmp_src = std::env::temp_dir().join("__test_wp_import_src__.png");
        make_png(&tmp_src, 320, 180);

        let saved = media::import_wallpaper_file(gid, &tmp_src).expect("import 6th wallpaper");
        let _ = std::fs::remove_file(&tmp_src);
        assert!(!saved.became_active);

        let items = media::list_wallpapers(gid);
        assert_eq!(items.len(), media::MAX_WALLPAPERS_PER_GAME);
        assert!(!items.iter().any(|w| w.key == "wp_1.png"));
        assert_eq!(items[0].key, "wp_3.png");
        assert!(items[0].selected);
        let last = items.last().expect("new item at end of list");
        assert_eq!(last.key, saved.key);
        assert!(!last.selected);
        assert_eq!((last.width, last.height), (320, 180));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wallpaper_limit_notice_prompts_once_per_game_and_supports_dont_remind() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();
        let _ = app.update(Message::OpenDetails(DetailsTab::Manage));
        app.wallpapers = (1..=5)
            .map(|i| WallpaperItem {
                key: format!("wp_{i}.png"),
                path: PathBuf::from(format!("wp_{i}.png")),
                selected: i == 1,
                width: 1920,
                height: 1080,
            })
            .collect();

        // First Discover attempt at 5 wallpapers opens AmberWarning dialog
        let _ = app.update(Message::DiscoverWallpaper);
        let dlg = app.active_dialog.as_ref().expect("Max-5 amber warning expected");
        assert_eq!(dlg.kind, DialogKind::AmberWarning);
        assert_eq!(
            dlg.primary_action,
            Some(DialogAction::ProceedWallpaperAdd {
                kind: PendingWallpaperAdd::Discover,
                suppress_forever: false,
            })
        );
        assert_eq!(
            dlg.extra_action,
            Some(DialogAction::ProceedWallpaperAdd {
                kind: PendingWallpaperAdd::Discover,
                suppress_forever: true,
            })
        );

        // Confirming proceeds and remembers this game for the session (second attempt skips prompt)
        let _ = app.update(Message::TriggerDialogPrimary);
        assert!(app.active_dialog.is_none());
        assert!(app.wp_limit_reminded_games.contains("steam-1245620"));
        assert!(app.config.ui.muted_wp_limit_games.is_empty());

        let _ = app.update(Message::DiscoverWallpaper);
        assert!(app.active_dialog.is_none());

        // Switch to a second game, seed 5 wallpapers, and trigger "Don't remind me again" -> per-game only!
        app.details_game_id = Some("custom-botw".into());
        app.wallpapers = (1..=5)
            .map(|i| WallpaperItem {
                key: format!("b_{i}.png"),
                path: PathBuf::from(format!("b_{i}.png")),
                selected: i == 1,
                width: 2560,
                height: 1440,
            })
            .collect();
        let _ = app.update(Message::DiscoverWallpaper);
        assert!(app.active_dialog.is_some());
        let _ = app.update(Message::TriggerDialogExtra);
        assert_eq!(
            app.config.ui.muted_wp_limit_games,
            vec!["custom-botw".to_string()]
        );

        // A third game is NOT muted
        app.details_game_id = Some("steam-714010".into());
        let _ = app.update(Message::DiscoverWallpaper);
        assert!(app.active_dialog.is_some());
        let _ = app.update(Message::DismissDialog);

        // ResetWallpaperReminders restores everything
        let _ = app.update(Message::ResetWallpaperReminders);
        assert!(app.config.ui.muted_wp_limit_games.is_empty());
        assert!(app.wp_limit_reminded_games.is_empty());
        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn wallpaper_help_dont_remind_is_per_game_and_steam_url_expands_original() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();
        let _ = app.update(Message::OpenDetails(DetailsTab::Manage));

        let _ = app.update(Message::WallpaperDiscovered(
            "steam-1245620".into(),
            Err("No match".into()),
        ));
        let dlg = app.active_dialog.as_ref().expect("Help dialog expected");
        assert_eq!(dlg.kind, DialogKind::Help);
        assert_eq!(
            dlg.extra_action,
            Some(DialogAction::SuppressWallpaperHelpForGame("steam-1245620".into()))
        );

        // Dismiss with "Don't remind me again" -> mutes only steam-1245620
        let _ = app.update(Message::TriggerDialogExtra);
        assert_eq!(
            app.config.ui.muted_wp_help_games,
            vec!["steam-1245620".to_string()]
        );

        // Same game failure no longer pops the Help dialog
        let _ = app.update(Message::WallpaperDiscovered(
            "steam-1245620".into(),
            Err("No match".into()),
        ));
        assert!(app.active_dialog.is_none());

        // Different game STILL opens the Help dialog
        let _ = app.update(Message::WallpaperDiscovered(
            "custom-botw".into(),
            Err("No match".into()),
        ));
        assert!(app.active_dialog.is_some());

        // Verify un-resized Steam screenshot URL is tried before the 1080p downscale
        let expanded = media::expand_steam_screenshot_urls(
            "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/123/ss_abc.1920x1080.jpg?t=1",
        );
        assert_eq!(
            expanded,
            vec![
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/123/ss_abc.jpg?t=1".to_string(),
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/123/ss_abc.1920x1080.jpg?t=1".to_string(),
            ]
        );
        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn wallpaper_canonical_url_deduplicates_variants_and_timestamps() {
        let base = "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/753640/ss_ec95.jpg";
        assert_eq!(
            media::canonical_wallpaper_url(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/753640/ss_ec95.1920x1080.jpg?t=1785424341"
            ),
            base
        );
        assert_eq!(
            media::canonical_wallpaper_url(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/753640/ss_ec95.1920x1080.jpg?t=1796388068"
            ),
            base
        );
        assert_eq!(
            media::canonical_wallpaper_url(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/753640/ss_ec95.jpg?t=1785424341"
            ),
            base
        );
        assert_eq!(media::canonical_wallpaper_url(base), base);
        assert_eq!(
            media::canonical_wallpaper_url(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/753640/ss_ec95.600x338.jpg?t=1"
            ),
            base
        );
        let non_steam = "https://cdn.example.com/art/wallpaper_01.png";
        assert_eq!(media::canonical_wallpaper_url(non_steam), non_steam);
    }

    #[test]
    fn feedback_issue_url_encodes_context_and_labels() {
        let bug_url = build_feedback_issue_url(
            FeedbackKind::Bug,
            "0.1.0",
            "Game Details (Manage)",
            1920,
            1080,
            Lang::En,
        );
        assert!(bug_url.starts_with("https://github.com/Fuocopi/Gameshelf/issues/new?"));
        assert!(bug_url.contains("labels=bug"));
        assert!(bug_url.contains("v0.1.0"));
        assert!(bug_url.contains("Game%20Details%20%28Manage%29"));
        assert!(bug_url.contains("1920x1080"));
        assert!(!bug_url.contains(' '));

        let idea_url = build_feedback_issue_url(
            FeedbackKind::Idea,
            "0.1.0",
            "Main Shelf (home)",
            2560,
            1440,
            Lang::It,
        );
        assert!(idea_url.contains("labels=feedback"));
        assert!(idea_url.contains("Language%3A%2A%2A%20%60it%60"));
    }

    #[test]
    fn onboarding_wizard_steps_language_and_persists_completion() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();
        assert!(!app.onboarding_open);

        let _ = app.update(Message::OpenOnboarding);
        assert!(app.onboarding_open);
        assert_eq!(app.onboarding_step, 0);

        let _ = app.update(Message::SetLanguage(Lang::En));
        assert_eq!(app.config.language, Lang::En);

        let _ = app.update(Message::OnboardingSetStep(1));
        assert_eq!(app.onboarding_step, 1);

        let _ = app.update(Message::ToggleEpic(false));
        assert!(!app.config.stores.epic);

        let _ = app.update(Message::OnboardingFinish);
        assert!(!app.onboarding_open);
        assert!(app.config.ui.onboarding_completed);

        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn l02_offline_controller_search_details_downloads_and_launch_selection() {
        net::with_offline(|| {
            let mut app = test_app();
            app.config.audio.sound_enabled = false;
            app.config.ui.steam_categories_imported = true;
            let id = "custom-botw";
            let game = app.games.iter_mut().find(|g| g.id == id).unwrap();
            game.exe_path = Some(std::env::current_exe().unwrap().to_string_lossy().into_owned());
            app.rebuild_shelves();
            assert!(net::Client::builder("offline-test").build().is_err());
            let _ = app.handle_nav(NavButton::View);
            assert_eq!(app.active_modal, ActiveModal::Search);
            let _ = app.update(Message::SearchChanged("Breath".into()));
            let _ = app.handle_nav(NavButton::Down);
            let _ = app.handle_nav(NavButton::ActionX);
            assert_eq!(app.details_game().unwrap().id, id);
            let _ = app.handle_nav(NavButton::NextTab);
            assert_eq!(app.details_game().unwrap().id, id);
            let _ = app.handle_nav(NavButton::Back);
            let _ = app.update(Message::OpenDownloads);
            let _ = app.handle_nav(NavButton::Back);
            assert_eq!(app.current_game().unwrap().id, id);
            for msg in [
                Message::OpenInstallConfirm("steam-1245620".into()),
                Message::StartStoreWebAuth(StoreAuthProvider::Epic),
                Message::SyncGogLibrary,
                Message::DownloadsPollTick,
            ] {
                let _ = app.update(msg);
                assert_eq!(app.active_modal, ActiveModal::None);
            }
            assert!(!app.store_auth_busy);
            assert!(!app.downloads.scanning);
            let _ = app.handle_nav(NavButton::View);
            let _ = app.update(Message::SearchChanged("Breath".into()));
            let _ = app.handle_nav(NavButton::Down);
            // The real launch is deferred until the runtime polls the task.
            drop(app.handle_nav(NavButton::Confirm));
            assert_eq!(app.active_modal, ActiveModal::Launching);
            assert_eq!(app.launching_cover_id.as_deref(), Some(id));
        });
    }

    #[test]
    fn feedback_r3_controller_and_inverted_topbar_keys() {
        let mut app = test_app();

        // View button (left-center) opens Search (left pill); closes with View
        let _ = app.handle_nav(NavButton::View);
        assert_eq!(app.active_modal, ActiveModal::Search);
        let _ = app.handle_nav(NavButton::View);
        assert_eq!(app.active_modal, ActiveModal::None);

        // R3 (NavButton::Feedback) opens the 2-choice GitHub Feedback dialog
        let _ = app.handle_nav(NavButton::Feedback);
        let dlg = app.active_dialog.as_ref().expect("Feedback dialog expected on R3");
        assert_eq!(
            dlg.primary_action,
            Some(DialogAction::OpenFeedbackIssue(FeedbackKind::Bug))
        );
        assert_eq!(
            dlg.extra_action,
            Some(DialogAction::OpenFeedbackIssue(FeedbackKind::Idea))
        );
        let _ = app.update(Message::DismissDialog);
        assert!(app.active_dialog.is_none());
    }

    #[test]
    fn non_steam_wallpaper_title_matching_and_gog_formatter() {
        assert!(media::titles_match_closely("Hollow Knight", "Hollow Knight"));
        assert!(media::titles_match_closely(
            "The Legend of Zelda: Breath of the Wild",
            "The Legend of Zelda: Breath of the Wild"
        ));
        assert!(!media::titles_match_closely(
            "Celeste",
            "Celeste Original Soundtrack"
        ));
        assert_eq!(
            media::format_gog_screenshot_url(
                "//images.gog-statics.com/abc123_{formatter}.jpg"
            ),
            Some("https://images.gog-statics.com/abc123_1600.jpg".to_string())
        );

        let wh = media::wallhaven_query_url(
            "The Legend of Zelda: Breath of the Wild",
            WallpaperMinRes::Qhd1440,
            WallpaperAspect::Ratio16x9,
            true,
        );
        assert!(wh.contains("wallhaven.cc/api/v1/search"));
        assert!(wh.contains("atleast=2560x1440"));
        assert!(wh.contains("ratios=16x9"));
        assert!(wh.contains("wallpaper"));
    }

    #[test]
    fn clock_customization_and_per_game_unmute() {
        let mut app = test_app();
        app.config.ui.muted_wp_limit_games = vec!["custom-botw".into(), "steam-1245620".into()];
        app.config.ui.muted_wp_help_games = vec!["custom-botw".into()];
        let _ = app.update(Message::UnmuteWallpaperLimitGame("custom-botw".into()));
        assert_eq!(
            app.config.ui.muted_wp_limit_games,
            vec!["steam-1245620".to_string()]
        );
        assert_eq!(app.config.ui.muted_wp_help_games, vec!["custom-botw".to_string()]);
        let _ = app.update(Message::UnmuteWallpaperHelpGame("custom-botw".into()));
        assert!(app.config.ui.muted_wp_help_games.is_empty());

        use chrono::TimeZone;
        let dt = chrono::Local.with_ymd_and_hms(2026, 12, 14, 20, 45, 9).unwrap();
        app.config.appearance.clock24 = true;
        app.config.appearance.clock_show_seconds = true;
        app.config.appearance.clock_date_mode = ClockDateMode::Short;
        let formatted_en = ui::topbar::format_clock_display(&app.config.appearance, Lang::En, &dt);
        assert!(formatted_en.contains("Dec 14"));
        assert!(formatted_en.contains("20:45:09"));
        let formatted_it = ui::topbar::format_clock_display(&app.config.appearance, Lang::It, &dt);
        assert!(formatted_it.contains("14 dic"));
    }

    #[test]
    fn scoped_appearance_reset_only_touches_target_fields() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();
        app.config.appearance.cover_size = 128;
        app.config.appearance.radius = 24;
        app.config.appearance.accent = AccentPreset::Mint;
        app.config.appearance.show_clock = true;
        app.config.appearance.clock24 = false;
        app.config.appearance.clock_show_seconds = true;
        app.config.appearance.clock_position = ClockPosition::BottomRight;

        // Scoped reset for CoverSize opens AmberWarning dialog and resets ONLY cover_size
        let _ = app.update(Message::RequestScopedReset(AppearanceResetScope::CoverSize));
        let dlg = app.active_dialog.as_ref().expect("Amber reset confirm expected");
        assert_eq!(dlg.kind, DialogKind::AmberWarning);
        let _ = app.update(Message::TriggerDialogPrimary);

        assert_eq!(app.config.appearance.cover_size, AppearanceConfig::default().cover_size);
        assert_eq!(app.config.appearance.radius, 24);
        assert_eq!(app.config.appearance.accent, AccentPreset::Mint);
        assert!(app.config.appearance.show_clock);
        assert_eq!(app.config.appearance.clock_position, ClockPosition::BottomRight);

        // Scoped reset for ClockTimeFormat resets show_clock / clock24 / clock_show_seconds only
        let _ = app.update(Message::ApplyScopedReset(AppearanceResetScope::ClockTimeFormat));
        assert_eq!(
            app.config.appearance.show_clock,
            AppearanceConfig::default().show_clock
        );
        assert!(app.config.appearance.clock24);
        assert!(!app.config.appearance.clock_show_seconds);
        assert_eq!(app.config.appearance.clock_position, ClockPosition::BottomRight);
        assert_eq!(app.config.appearance.radius, 24);
        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn studio_section_wip_badges_and_shelves_rework() {
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Covers), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Display), 1);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::ShelvesSort), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Emulators), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Downloads), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Audio), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Language), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Controller), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Achievements), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Performance), 0);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::SetupData), 1);

        // Shelf & Category Order is #1 first item under Shelves & Sort, Single Category Settings is #2
        let shelves_items = ui::studio::section_items(SettingsSection::ShelvesSort);
        assert_eq!(shelves_items[0], ui::studio::StudioItem::ManageShelves);
        assert_eq!(shelves_items[1], ui::studio::StudioItem::SortAndFilter);
        assert_eq!(shelves_items[2], ui::studio::StudioItem::StartupShelf);
        assert!(!ui::studio::is_planned_item(shelves_items[2]));
        assert!(!ui::studio::is_planned_item(shelves_items[0]));
        assert_eq!(ui::studio::section_items(SettingsSection::Achievements).len(), 4);
    }

    #[test]
    fn steam_launch_mode_and_performance_tuning_controls() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();

        let _ = app.update(Message::SetSteamLaunchMode(SteamLaunchMode::Normal));
        assert_eq!(app.config.launch.steam_launch_mode, SteamLaunchMode::Normal);
        assert!(!app.config.launch.steam_silent_launch);

        let _ = app.update(Message::SetSteamLaunchMode(SteamLaunchMode::QuietOnly));
        assert_eq!(app.config.launch.steam_launch_mode, SteamLaunchMode::QuietOnly);
        assert!(app.config.launch.steam_silent_launch);

        let _ = app.update(Message::SetIntroMs(0));
        assert_eq!(app.config.launch.intro_ms, 0);

        let _ = app.update(Message::ToggleAmbientWaves(false));
        assert!(!app.config.launch.ambient_backdrop_waves);

        let _ = app.update(Message::SetCoverPreloadDepth(CoverPreloadDepth::Wide));
        assert_eq!(app.config.launch.cover_preload_depth.neighbor_radius(), 10);

        let _ = app.update(Message::SetAchPollSecs(10));
        assert_eq!(app.config.launch.ach_poll_secs, 10);

        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn controller_keyboard_y_inserts_space() {
        let mut app = test_app();
        let _ = app.update(Message::OpenKeyboard(KeyboardTarget::Search));
        let _ = app.update(Message::KbKey("A".into()));
        let _ = app.nav_keyboard(NavButton::ActionY);
        let _ = app.update(Message::KbKey("B".into()));
        assert_eq!(app.kb_buffer, "A B");
        let _ = app.nav_keyboard(NavButton::ActionX);
        assert_eq!(app.kb_buffer, "A ");
        let _ = app.nav_keyboard(NavButton::ActionX);
        assert_eq!(app.kb_buffer, "A");
    }

    #[test]
    fn emulator_exe_recognition_and_config_parsers() {
        use std::path::Path;
        let rec_eden =
            scanners::emulators::recognize_emulator_exe(Path::new(r"C:\Emulators\eden\eden.exe"))
                .expect("eden");
        assert_eq!(rec_eden.console_id, "sw");
        assert_eq!(rec_eden.args_template, "-f -g \"{rom}\"");

        let rec_ryu = scanners::emulators::recognize_emulator_exe(Path::new(
            r"D:\Switch\ryujinx.exe",
        ))
        .expect("ryujinx");
        assert_eq!(rec_ryu.console_id, "sw");
        assert_eq!(rec_ryu.args_template, "\"{rom}\"");

        let rec_ps2 = scanners::emulators::recognize_emulator_exe(Path::new(
            r"D:\Emu\PCSX2\pcsx2-qt.exe",
        ))
        .expect("pcsx2");
        assert_eq!(rec_ps2.console_id, "ps2");

        let mut qt_dirs = Vec::new();
        scanners::emulators::parse_qt_ini_game_dirs(
            "Paths\\gamedirs\\1\\path=D:/Roms/Switch\nPaths\\gamedirs\\2\\path=sdmc\n",
            &mut qt_dirs,
        );
        assert_eq!(qt_dirs, vec!["D:/Roms/Switch".to_string()]);

        let mut dol_dirs = Vec::new();
        scanners::emulators::parse_dolphin_ini_paths(
            "ISOPaths = 1\nISOPath0 = E:\\GameCube\n",
            &mut dol_dirs,
        );
        assert_eq!(dol_dirs, vec!["E:\\GameCube".to_string()]);

        let items = scanners::emulators::parse_retroarch_lpl_items(
            r#"{"items":[{"path":"D:\\ROMs\\GBA\\Metroid.gba","label":"Metroid Fusion"}]}"#,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, "Metroid Fusion");

        assert!(scanners::emulators::should_skip_rom_file(
            Path::new(r"D:\ROMs\Zelda [UPD].nsp"),
            "sw",
            false
        ));
        assert!(scanners::emulators::should_skip_rom_file(
            Path::new(r"D:\ROMs\Track01.bin"),
            "ps1",
            true
        ));
        assert!(!scanners::emulators::should_skip_rom_file(
            Path::new(r"D:\ROMs\EBOOT.BIN"),
            "ps3",
            true
        ));
    }

    #[test]
    fn pc_scan_filtering_and_vdf_parser() {
        use std::path::Path;
        assert!(scanners::pc_scan::is_utility_or_non_game(
            "Google Chrome",
            Path::new(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
        ));
        assert!(scanners::pc_scan::is_utility_or_non_game(
            "Uninstall osu!",
            Path::new(r"C:\Users\u\AppData\Local\osu!\unins000.exe")
        ));
        assert!(!scanners::pc_scan::is_utility_or_non_game(
            "osu!",
            Path::new(r"C:\Users\u\AppData\Local\osu!\osu!.exe")
        ));
        assert!(!scanners::pc_scan::is_utility_or_non_game(
            "Genshin Impact",
            Path::new(r"C:\Program Files\HoYoPlay\games\Genshin Impact game\GenshinImpact.exe")
        ));

        let vdf = b"\x00shortcuts\x00\x000\x00\x01AppName\x00osu!\x00\x01Exe\x00C:\\Games\\osu!.exe\x00\x01LaunchOptions\x00-dev\x00\x08\x08";
        let parsed = scanners::pc_scan::parse_binary_shortcuts_vdf(vdf);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "osu!");
        assert_eq!(parsed[0].1, "C:\\Games\\osu!.exe");
        assert_eq!(parsed[0].2, "-dev");
    }

    #[test]
    fn d1_default_art_monogram_and_palette_determinism() {
        assert_eq!(ui::default_art::game_monogram("osu!"), "O!");
        assert_eq!(ui::default_art::game_monogram("Genshin Impact"), "GI");
        assert_eq!(
            ui::default_art::game_monogram("The Legend of Zelda: Tears of the Kingdom"),
            "Z"
        );
        assert_eq!(ui::default_art::game_monogram("Persona 3 FES"), "P3");

        let p1 = media::deterministic_game_palette("osu!", "pc");
        let p2 = media::deterministic_game_palette("osu!", "pc");
        assert_eq!(p1, p2);
    }

    #[test]
    fn onboarding_step3_pc_scan_and_emulator_missing_rom_prompt() {
        let mut app = test_app();
        let _ = app.update(Message::OpenOnboarding);
        let _ = app.update(Message::OnboardingSetStep(2));
        assert_eq!(app.onboarding_step, 2);

        // Selecting an emulator exe with no ROMs found opens the folder-picker prompt dialog
        let unique_missing_exe = r"C:\NonExistentTestDir\totally_unknown_custom_emu.exe";
        let _ = app.update(Message::AddEmulatorExePicked(Some(
            unique_missing_exe.to_string(),
        )));
        assert!(app.pending_emu_rom_prompt.is_some());
        let dlg = app.active_dialog.as_ref().expect("ROM folder prompt dialog");
        assert_eq!(
            dlg.primary_action,
            Some(DialogAction::PickRomFolderForPendingEmulator)
        );
    }

    #[test]
    fn cover_crop_zoom_pan_bounds_and_pixel_crop() {
        let wide = CoverCrop {
            zoom: 1.5,
            offset_x: 0.4,
            offset_y: -0.6,
        }
        .clamped();
        assert!(!wide.is_default());

        let (x, y, w, h) = media::compute_cover_crop_rect(
            1600,
            900,
            640,
            900,
            CoverFraming::Cover,
            wide,
        );
        assert!(x + w <= 1600);
        assert!(y + h <= 900);
        assert!(w < 900 && h < 900);

        let clamped = CoverCrop {
            zoom: 5.0,
            offset_x: 2.0,
            offset_y: -3.0,
        }
        .clamped();
        assert_eq!(clamped.zoom, 2.5);
        assert_eq!(clamped.offset_x, 1.0);
        assert_eq!(clamped.offset_y, -1.0);
    }

    #[test]
    fn cover_crop_controller_stick_zoom_and_dpad_pan() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();
        let _ = app.update(Message::OpenDetails(DetailsTab::Manage));
        let _ = app.update(Message::OpenManageCard(0));
        let gid = app.details_game().unwrap().id.clone();

        // Locked when ZOOM / PAN is inactive: stick zoom does nothing
        assert!(!app.cover_crop_editing);
        let _ = app.update(Message::Gamepad(GamepadMsg::StickZoom(0.45)));
        assert!(!app.config.ui.cover_crops.contains_key(&gid));

        // Pressing dedicated X key toggles cover crop framing mode on
        let _ = app.handle_nav(NavButton::ActionX);
        assert!(app.cover_crop_editing);
        assert!(gamepad::COVER_CROP_MODE.load(std::sync::atomic::Ordering::Relaxed));

        // Controller stick zooms cleanly while active
        let _ = app.update(Message::Gamepad(GamepadMsg::StickZoom(0.45)));
        let crop_after_zoom = app.config.ui.cover_crops.get(&gid).copied().unwrap();
        assert!((crop_after_zoom.zoom - 1.45).abs() < 0.01);

        // Controller D-Pad arrows move position
        let _ = app.handle_nav(NavButton::Up);
        let _ = app.handle_nav(NavButton::Right);
        let crop_after_pan = app.config.ui.cover_crops.get(&gid).copied().unwrap();
        assert!(crop_after_pan.offset_y < 0.0);
        assert!(crop_after_pan.offset_x > 0.0);

        // Y resets crop, X exits crop framing mode and re-locks sticks
        let _ = app.handle_nav(NavButton::ActionY);
        assert!(!app.config.ui.cover_crops.contains_key(&gid));
        let _ = app.handle_nav(NavButton::ActionX);
        assert!(!app.cover_crop_editing);
        let _ = app.update(Message::Gamepad(GamepadMsg::StickZoom(0.45)));
        assert!(!app.config.ui.cover_crops.contains_key(&gid));
        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn six_clock_styles_cycle_and_formatting() {
        let mut style = ClockStyle::Plain;
        let mut seen = Vec::new();
        for _ in 0..6 {
            seen.push(style);
            style = ui::studio::prev_next_clock_style(style);
        }
        assert_eq!(style, ClockStyle::Plain);
        assert_eq!(
            seen,
            vec![
                ClockStyle::Plain,
                ClockStyle::Pill,
                ClockStyle::GlassCard,
                ClockStyle::MonoTech,
                ClockStyle::EditorialSplit,
                ClockStyle::AccentPulse,
            ]
        );
    }

    #[test]
    fn settings_action_button_loader_and_done_transitions() {
        let mut app = test_app();
        assert!(app.settings_busy.is_empty());

        let _ = app.update(Message::RescanLibrary);
        assert!(app.settings_busy.contains_key(&SettingsActionId::RescanLibrary));

        let _ = app.update(Message::ScanCompleted(scanners::ScanResult {
            games: app.games.clone(),
            detected_emulators: Vec::new(),
        }));
        assert!(!app.settings_busy.contains_key(&SettingsActionId::RescanLibrary));
        assert!(app.settings_done.contains_key(&SettingsActionId::RescanLibrary));
    }

    #[test]
    fn keyboard_down_to_action_row_always_focuses_done() {
        let mut app = test_app();
        let _ = app.update(Message::OpenKeyboard(KeyboardTarget::Search));
        for start_col in [0usize, 1, 2, 5, 9] {
            app.kb_row = 3;
            app.kb_col = start_col;
            let _ = app.handle_nav(NavButton::Down);
            assert_eq!(app.kb_row, 4);
            assert_eq!(app.kb_col, 3);
        }
        // Moving Left from Done moves cleanly across action buttons
        let _ = app.handle_nav(NavButton::Left);
        assert_eq!(app.kb_row, 4);
        assert_eq!(app.kb_col, 2);
    }

    #[test]
    fn clock_tick_and_cover_failed_tracking() {
        let mut app = test_app();
        let _ = app.update(Message::ClockTick);
        let _ = app.update(Message::CoverLoadFailed {
            game_id: "steam-1".to_string(),
            desaturated: false,
        });
        assert!(app.failed_covers.contains(&("steam-1".to_string(), false)));
        let _ = app.update(Message::CoverLoaded {
            game_id: "steam-1".to_string(),
            desaturated: false,
            handle: iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]),
            cached_path: None,
        });
        assert!(!app.failed_covers.contains(&("steam-1".to_string(), false)));
    }

    #[test]
    fn controller_vid_pid_and_live_brand_detection() {
        let mut app = test_app();
        assert_eq!(
            gamepad::detect_brand_info(Some(0x054C), None, "Wireless Controller", ""),
            ControllerBrand::PlayStation
        );
        assert_eq!(
            gamepad::detect_brand_info(Some(0x057E), None, "Pro Controller", ""),
            ControllerBrand::Nintendo
        );
        assert_eq!(
            gamepad::detect_brand_info(Some(0x045E), None, "Controller", ""),
            ControllerBrand::Xbox
        );

        let _ = app.update(Message::Gamepad(GamepadMsg::ConnectionChanged(true)));
        let _ = app.update(Message::Gamepad(GamepadMsg::BrandDetected(
            ControllerBrand::PlayStation,
            "DualSense Wireless Controller".to_string(),
        )));
        assert_eq!(app.controller_brand, ControllerBrand::PlayStation);
        assert_eq!(i18n::prompts(app.controller_brand).confirm, "✕");

        // Pressing a keyboard key while controller is connected keeps controller prompts
        let _ = app.update(Message::KeyboardEvent(KeyEvent::KeyPressed {
            key: Key::Named(Named::ArrowRight),
            modified_key: Key::Named(Named::ArrowRight),
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Windows(0),
            ),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::empty(),
            text: None,
        }));
        assert_eq!(app.controller_brand, ControllerBrand::PlayStation);

        // When controller disconnects in Auto mode, keyboard press switches to KeyboardMouse
        let _ = app.update(Message::Gamepad(GamepadMsg::ConnectionChanged(false)));
        assert_eq!(app.controller_brand, ControllerBrand::KeyboardMouse);

        // Manual override locks icons regardless of incoming controller/keyboard events
        let _ = app.update(Message::SetPromptOverride(PromptStyleOverride::Nintendo));
        assert_eq!(app.controller_brand, ControllerBrand::Nintendo);
        let p_default = i18n::prompts_for(ControllerBrand::Nintendo, false);
        let p_swap = i18n::prompts_for(ControllerBrand::Nintendo, true);
        assert_eq!(p_default.confirm, "B");
        assert_eq!(p_swap.confirm, "A");
        assert_eq!(p_swap.back, "B");
    }

    #[test]
    fn exit_app_dialog_and_now_playing_pinned_achievements() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();

        // Exit button opens Danger confirmation with ConfirmExitApp
        let _ = app.update(Message::RequestExitApp);
        let dlg = app.active_dialog.as_ref().expect("Exit dialog expected");
        assert_eq!(dlg.kind, DialogKind::Danger);
        assert_eq!(dlg.primary_action, Some(DialogAction::ConfirmExitApp));
        let _ = app.update(Message::DismissDialog);

        // GameReadyEnterSleep enters NowPlayingHub by default
        app.launching_cover_id = Some("steam-1245620".to_string());
        let _ = app.update(Message::LaunchEvent(LaunchUpdate::GameReadyEnterSleep));
        assert_eq!(app.active_modal, ActiveModal::NowPlaying);
        assert_eq!(app.playing_game_id.as_deref(), Some("steam-1245620"));

        // Pinning achievements caps at 3 and toggles off cleanly
        for id in ["ACH_1", "ACH_2", "ACH_3", "ACH_4"] {
            let _ = app.update(Message::TogglePinAchievement(
                "steam-1245620".to_string(),
                id.to_string(),
            ));
        }
        let pins = app
            .config
            .ui
            .pinned_achievements
            .get("steam-1245620")
            .unwrap();
        assert_eq!(pins, &vec!["ACH_2".to_string(), "ACH_3".to_string(), "ACH_4".to_string()]);
        let _ = app.update(Message::TogglePinAchievement(
            "steam-1245620".to_string(),
            "ACH_3".to_string(),
        ));
        assert_eq!(
            app.config.ui.pinned_achievements.get("steam-1245620").unwrap(),
            &vec!["ACH_2".to_string(), "ACH_4".to_string()]
        );

        let _ = app.update(Message::ExitNowPlayingView);
        assert_eq!(app.active_modal, ActiveModal::None);
        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn semver_prerelease_update_comparison() {
        assert!(updater::is_newer_version("0.1.0-alpha.3", "v0.1.0-alpha.4"));
        assert!(updater::is_newer_version("0.1.0-alpha.9", "v0.1.0-alpha.10"));
        assert!(updater::is_newer_version("0.1.0-alpha.4", "v0.1.0-beta.1"));
        assert!(updater::is_newer_version("0.1.0-alpha.4", "v0.1.0"));
        assert!(!updater::is_newer_version("0.1.0", "v0.1.0-alpha.9"));
        assert!(!updater::is_newer_version("0.1.0-alpha.4", "v0.1.0-alpha.4"));
        assert!(!updater::is_newer_version("0.2.0", "v0.1.9"));
    }

    #[test]
    fn controller_navigation_for_exit_update_and_now_playing() {
        let prev_cfg = storage::load_config();
        let mut app = test_app();

        // Home Back on cover opens P2 Power Blade defaulting to Cancel (index 0)
        app.shelf_focus = ShelfFocus::Cover;
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::PowerMenu);
        assert_eq!(app.power_menu_focus, 0);
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::None);

        // Preserve the Exit shortcut after Setup & Data with Advanced directly above it.
        let _ = app.update(Message::SelectTool(StudioTab::Settings));
        let _ = app.update(Message::SelectSettingsSection(SettingsSection::Advanced));
        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.studio_section, SettingsSection::SetupData);
        let _ = app.handle_nav(NavButton::Down);
        assert!(app.studio_exit_focused);
        let _ = app.handle_nav(NavButton::Confirm);
        assert_eq!(
            app.active_dialog.as_ref().and_then(|d| d.primary_action.as_ref()),
            Some(&DialogAction::ConfirmExitApp)
        );
        let _ = app.update(Message::DismissDialog);
        let _ = app.update(Message::CloseModal);

        // L3 UpdateCheck checks when no update is known, and opens Update dialog when ready
        let _ = app.handle_nav(NavButton::UpdateCheck);
        assert!(app.settings_busy.contains_key(&SettingsActionId::CheckUpdates));
        app.available_update = Some(updater::ReleaseInfo {
            tag: "v0.1.0-alpha.5".to_string(),
            version: "0.1.0-alpha.5".to_string(),
            notes: "- Test note".to_string(),
            html_url: "https://github.com/Fuocopi/Gameshelf/releases".to_string(),
            asset_url: Some("https://example.com/Gameshelf.exe".to_string()),
            asset_size: Some(1_000_000),
            digest: None,
        });
        let _ = app.handle_nav(NavButton::UpdateCheck);
        assert_eq!(
            app.active_dialog.as_ref().and_then(|d| d.primary_action.as_ref()),
            Some(&DialogAction::StartAppUpdate)
        );
        let _ = app.update(Message::DismissDialog);

        // NowPlaying controller navigation: Down -> Confirm pins achievement, NextTab -> Info, Back -> Shelf
        app.launching_cover_id = Some("steam-1245620".to_string());
        let _ = app.update(Message::LaunchEvent(LaunchUpdate::GameReadyEnterSleep));
        app.active_achievements = Some(AchievementSummary {
            total: 2,
            unlocked: 0,
            items: vec![
                Achievement {
                    id: "LOCKED_1".to_string(),
                    name: "Locked 1".to_string(),
                    description: String::new(),
                    unlocked: false,
                    unlock_time: 0,
                    icon_url: None,
                    rarity_pct: Some(50.0),
                },
                Achievement {
                    id: "LOCKED_2".to_string(),
                    name: "Locked 2".to_string(),
                    description: String::new(),
                    unlocked: false,
                    unlock_time: 0,
                    icon_url: None,
                    rarity_pct: Some(25.0),
                },
            ],
            unavailable_reason: None,
        });
        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.now_playing_ach_idx, 1);
        let _ = app.handle_nav(NavButton::Confirm);
        assert_eq!(
            app.config.ui.pinned_achievements.get("steam-1245620"),
            Some(&vec!["LOCKED_2".to_string()])
        );
        let _ = app.handle_nav(NavButton::NextTab);
        assert_eq!(app.now_playing_tab, NowPlayingTab::Info);
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::None);
        let _ = storage::save_config(&prev_cfg);
    }

    #[test]
    fn rarity_tier_classification_matches_thresholds() {
        assert_eq!(overlay::rarity_tier(Some(0.4)), overlay::RarityTier::UltraRare);
        assert_eq!(overlay::rarity_tier(Some(4.9)), overlay::RarityTier::UltraRare);
        assert_eq!(overlay::rarity_tier(Some(5.0)), overlay::RarityTier::Rare);
        assert_eq!(overlay::rarity_tier(Some(14.9)), overlay::RarityTier::Rare);
        assert_eq!(overlay::rarity_tier(Some(15.0)), overlay::RarityTier::Uncommon);
        assert_eq!(overlay::rarity_tier(Some(39.9)), overlay::RarityTier::Uncommon);
        assert_eq!(overlay::rarity_tier(Some(40.0)), overlay::RarityTier::Common);
        assert_eq!(overlay::rarity_tier(None), overlay::RarityTier::Common);
    }

    #[test]
    fn intro_timer_starts_from_first_rendered_frame() {
        let mut app = test_app();
        app.config.launch.intro_ms = 350;
        app.intro_visible = true;
        app.intro_progress = 0.0;
        app.boot_started = Instant::now() - Duration::from_secs(3);
        app.intro_first_frame_at = None;

        let t0 = Instant::now();
        let _ = app.update(Message::IntroTick(t0));
        assert!(app.intro_visible);
        assert_eq!(app.intro_first_frame_at, Some(t0));

        let t_mid = t0 + Duration::from_millis(200);
        let _ = app.update(Message::IntroTick(t_mid));
        assert!(app.intro_visible);
        assert!(app.intro_progress > 0.5 && app.intro_progress < 0.7);

        let t_done = t0 + Duration::from_millis(360);
        let _ = app.update(Message::IntroTick(t_done));
        assert!(!app.intro_visible);
        assert_eq!(app.intro_progress, 1.0);
    }

    #[test]
    fn power_menu_defaults_to_cancel_and_navigates_three_rows() {
        let mut app = test_app();
        app.shelf_focus = ShelfFocus::Cover;
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::PowerMenu);
        assert_eq!(app.power_menu_focus, 0);

        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.power_menu_focus, 1);

        let _ = app.handle_nav(NavButton::Down);
        assert_eq!(app.power_menu_focus, 2);

        let _ = app.handle_nav(NavButton::Up);
        assert_eq!(app.power_menu_focus, 1);

        // Confirm on row 0 closes back to shelf cleanly
        let _ = app.handle_nav(NavButton::Up);
        assert_eq!(app.power_menu_focus, 0);
        let _ = app.handle_nav(NavButton::Confirm);
        assert_eq!(app.active_modal, ActiveModal::None);
    }

    #[test]
    fn pre_push_gate_patch_notes_and_bilingual_integrity() {
        assert!(!patch_notes::PATCH_RELEASES.is_empty());
        for rel in patch_notes::PATCH_RELEASES {
            assert!(!rel.version.trim().is_empty());
            assert!(!rel.date.trim().is_empty());
            assert!(!rel.headline_en.trim().is_empty());
            assert!(!rel.headline_it.trim().is_empty());
            assert!(!rel.entries.is_empty());
            for entry in rel.entries {
                assert!(!entry.title_en.trim().is_empty());
                assert!(!entry.title_it.trim().is_empty());
                assert!(!entry.detail_en.trim().is_empty());
                assert!(!entry.detail_it.trim().is_empty());
            }
        }
        let mut app = test_app();
        let _ = app.update(Message::OpenPatchNotes);
        assert_eq!(app.active_modal, ActiveModal::PatchNotes);
        assert_eq!(app.config.ui.last_seen_version, updater::APP_VERSION);
        let _ = app.handle_nav(NavButton::Back);
        assert_eq!(app.active_modal, ActiveModal::None);
    }

    #[test]
    fn pre_push_gate_store_launcher_info_and_missing_prompt() {
        for src in [
            GameSource::Steam,
            GameSource::Epic,
            GameSource::Gog,
            GameSource::Ubisoft,
            GameSource::Ea,
            GameSource::Xbox,
        ] {
            let info = launcher::store_launcher_info(src).expect("store launcher metadata");
            assert!(!info.name.trim().is_empty());
            assert!(!info.install_url.trim().is_empty());
        }
        assert!(launcher::store_launcher_info(GameSource::Emulator).is_none());

        // Emulator uninstalled game shows AmberWarning WIP prompt
        let mut app = test_app();
        let emu_game = Game {
            id: "emu-test-zelda".to_string(),
            appid: None,
            title: "Zelda TotK".to_string(),
            source: GameSource::Emulator,
            shelf_id: "new".to_string(),
            installed: false,
            exe_path: None,
            launch_args: None,
            install_dir: None,
            size_bytes: 0,
            steam_minutes: 0,
            last_played: 0,
            cover_path: None,
            cover_url: None,
            hero_path: None,
            hero_url: None,
            info: GameInfo::default(),
        };
        let _ = app.start_launch_game(emu_game);
        let dlg = app.active_dialog.as_ref().expect("emulator wip dialog");
        assert_eq!(dlg.kind, DialogKind::AmberWarning);
        assert_eq!(
            dlg.primary_action,
            Some(DialogAction::OpenSettingsSection(SettingsSection::Emulators))
        );
    }

    #[test]
    fn pre_push_gate_achievements_studio_and_roadmap_controls() {
        let mut app = test_app();
        assert_eq!(SettingsSection::ALL.len(), 15);
        assert_eq!(ui::studio::section_wip_count(SettingsSection::Achievements), 0);

        let _ = app.update(Message::SetSoundPack(SoundPack::Retro));
        assert_eq!(app.config.audio.sound_pack, SoundPack::Retro);
        let _ = app.update(Message::SetAutoScanSchedule(ScanSchedule::Every30m));
        assert_eq!(
            app.config.ui.auto_scan_schedule.interval_secs(),
            Some(1800)
        );
        let _ = app.update(Message::SetStartupShelf("favorites".to_string()));
        assert_eq!(app.config.ui.startup_shelf, "favorites");

        let _ = app.update(Message::AdjustAchPopupDuration(10_000));
        assert_eq!(app.config.launch.ach_popup_duration_ms, 10_000);
        let _ = app.update(Message::AdjustAchPopupDuration(-20_000));
        assert_eq!(app.config.launch.ach_popup_duration_ms, 2000);
        let _ = app.update(Message::SetAchPopupGlow(PopupGlowLevel::Bright));
        assert_eq!(app.config.launch.ach_popup_glow, PopupGlowLevel::Bright);
        let _ = app.update(Message::AdjustMaxPinnedAchievements(10));
        assert_eq!(app.config.launch.max_pinned_achievements, 5);
        let _ = app.update(Message::SetDefaultAchSort(AchSortMode::RarestFirst));
        let _ = app.update(Message::SetDefaultAchFilter(AchFilterMode::Unlocked));

        let _ = app.open_details_for("steam-1245620".to_string(), DetailsTab::Achievements);
        assert_eq!(app.ach_sort, AchSort::Rarest);
        assert_eq!(app.ach_filter, AchFilter::Unlocked);
    }

    #[test]
    fn pre_push_gate_remove_known_game_and_config_roundtrip() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.launch.intro_ms, 1100);
        assert_eq!(cfg.audio.sound_pack, SoundPack::Aero);
        assert!(matches!(cfg.ui.startup_shelf.as_str(), "" | "last"));
        let empty_back: AppConfig =
            serde_json::from_str("{\"ui\":{},\"launch\":{}}").expect("legacy empty config");
        assert_eq!(empty_back.ui.startup_shelf, "last");
        assert_eq!(empty_back.launch.intro_ms, 1100);
        let json = serde_json::to_string(&cfg).expect("serialize config");
        let back: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(back.launch.intro_ms, 1100);
        assert_eq!(back.audio.sound_pack, SoundPack::Aero);

        let mut app = test_app();
        app.games.push(Game {
            id: "epic-uninstalled-test".to_string(),
            appid: Some("uninstalled-app".to_string()),
            title: "Remembered Game".to_string(),
            source: GameSource::Epic,
            shelf_id: "new".to_string(),
            installed: false,
            exe_path: None,
            launch_args: None,
            install_dir: None,
            size_bytes: 0,
            steam_minutes: 0,
            last_played: 0,
            cover_path: None,
            cover_url: None,
            hero_path: None,
            hero_url: None,
            info: GameInfo::default(),
        });
        let _ = app.update(Message::RemoveKnownGame("epic-uninstalled-test".to_string()));
        assert!(!app.games.iter().any(|g| g.id == "epic-uninstalled-test"));
        assert!(app
            .config
            .ui
            .removed_known_games
            .contains(&"epic-uninstalled-test".to_string()));
    }

    #[test]
    fn catalog_results_deduplicate_and_merge_ids() {
        let items = vec![
            CatalogSearchResult {
                title: "Alan Wake 2".to_string(),
                year: None,
                catalog: "SteamGridDB".to_string(),
                steam_appid: None,
                gog_id: None,
                cover_url: None,
            },
            CatalogSearchResult {
                title: "Alan Wake II".to_string(),
                year: Some("2023".to_string()),
                catalog: "GOG".to_string(),
                steam_appid: None,
                gog_id: Some("12345".to_string()),
                cover_url: None,
            },
            CatalogSearchResult {
                title: "alan wake 2!".to_string(),
                year: Some("2023".to_string()),
                catalog: "GOG".to_string(),
                steam_appid: Some("999".to_string()),
                gog_id: Some("777".to_string()),
                cover_url: Some("https://example.com/c.jpg".to_string()),
            },
        ];
        let dedup = media::deduplicate_catalog_results(items, 8);
        assert_eq!(dedup.len(), 2);
        assert_eq!(dedup[0].title, "Alan Wake 2");
        assert_eq!(dedup[0].year.as_deref(), Some("2023"));
        assert_eq!(dedup[0].steam_appid.as_deref(), Some("999"));
        assert_eq!(dedup[0].gog_id.as_deref(), Some("777"));
        assert!(dedup[0].cover_url.is_some());
    }

    #[test]
    fn store_install_uri_falls_back_when_no_appid() {
        assert_eq!(
            launcher::store_install_uri(GameSource::Epic, None, None).as_deref(),
            Some("com.epicgames.launcher://library")
        );
        assert_eq!(
            launcher::store_install_uri(GameSource::Gog, Some("1207658691"), None).as_deref(),
            Some("goggalaxy://openGameView/1207658691")
        );
        assert_eq!(
            launcher::store_install_uri(GameSource::Gog, None, None).as_deref(),
            Some("goggalaxy://")
        );
        assert_eq!(
            launcher::store_install_uri(GameSource::Ubisoft, None, None).as_deref(),
            Some("uplay://open")
        );
        assert!(launcher::store_install_uri(GameSource::Custom, None, None).is_none());
    }

    #[test]
    fn custom_game_config_legacy_defaults_and_manual_owned_roundtrip() {
        let legacy: CustomGameConfig = serde_json::from_str(
            r#"{"id":"legacy-1","title":"Breath of the Wild","exe":"C:\\botw.exe","args":"","shelf":"sw"}"#,
        )
        .expect("legacy custom game parse");
        assert_eq!(legacy.source, GameSource::Custom);
        assert!(!legacy.uninstalled);

        let mut app = test_app();
        let _ = app.update(Message::OpenAddOwnedGame);
        assert_eq!(app.active_modal, ActiveModal::AddOwnedGame);
        let _ = app.update(Message::SetAddOwnedStore(GameSource::Epic));
        let _ = app.update(Message::AddOwnedQueryChanged("Alan Wake 2".to_string()));
        let _ = app.update(Message::ConfirmAddOwnedGame(None));
        assert_eq!(app.active_modal, ActiveModal::None);

        let cg = app
            .config
            .custom_games
            .iter()
            .find(|c| c.id == "manual-owned-epic-alan-wake-2")
            .expect("saved manual owned game");
        assert!(cg.uninstalled);
        assert_eq!(cg.source, GameSource::Epic);

        let built = scanners::stores::build_custom_games(&app.config);
        let game = built
            .iter()
            .find(|g| g.id == "manual-owned-epic-alan-wake-2")
            .expect("built uninstalled manual game");
        assert!(!game.installed);
        assert_eq!(game.shelf_id, "new");

        let _ = app.update(Message::RemoveKnownGame("manual-owned-epic-alan-wake-2".to_string()));
        assert!(!app
            .config
            .custom_games
            .iter()
            .any(|c| c.id == "manual-owned-epic-alan-wake-2"));
    }

    #[test]
    fn custom_exes_config_roundtrip() {
        let mut app = test_app();
        let gid = app.games[0].id.clone();
        app.details_game_id = Some(gid.clone());

        let _ = app.update(Message::SelectCustomExeForGame(
            r"D:\Games\MyGame\ModLauncher.exe".to_string(),
        ));
        assert_eq!(
            app.config.ui.custom_exes.get(&gid).map(|s| s.as_str()),
            Some(r"D:\Games\MyGame\ModLauncher.exe")
        );

        let json = serde_json::to_string(&app.config).expect("serialize config");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(
            parsed.ui.custom_exes.get(&gid).map(|s| s.as_str()),
            Some(r"D:\Games\MyGame\ModLauncher.exe")
        );

        let _ = app.update(Message::ResetCustomExeForGame);
        assert!(!app.config.ui.custom_exes.contains_key(&gid));
    }
}

fn resolve_brand(override_mode: PromptStyleOverride, detected: ControllerBrand) -> ControllerBrand {
    match override_mode {
        PromptStyleOverride::Auto => detected,
        PromptStyleOverride::Xbox => ControllerBrand::Xbox,
        PromptStyleOverride::PlayStation => ControllerBrand::PlayStation,
        PromptStyleOverride::Nintendo => ControllerBrand::Nintendo,
        PromptStyleOverride::KeyboardMouse => ControllerBrand::KeyboardMouse,
    }
}

#[cfg(test)]
mod audit_tests;
