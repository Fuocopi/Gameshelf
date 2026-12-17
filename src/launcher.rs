use crate::model::{AppConfig, Game, GameSource, SteamLaunchMode};
use crate::scanners::steam;
use crate::storage;
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub static ACTIVE_GAME_PID: AtomicU32 = AtomicU32::new(0);
pub static SLEEPING_FLAG: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub enum LaunchUpdate {
    Started { pid: Option<u32> },
    GameReadyEnterSleep,
    GameExited { game_id: String, duration_ms: u64 },
    InstallDispatched { title: String },
    Failed(String),
}

fn split_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn prewarm_steam_silent(cfg: &AppConfig) {
    if !cfg.launch.steam_prewarm || !cfg.steam.enabled {
        return;
    }
    if is_steam_running() {
        return;
    }
    if let Some(root) = steam::resolve_steam_path(&cfg.steam) {
        let exe = root.join("steam.exe");
        if exe.exists() {
            let _ = Command::new(exe)
                .args([
                    "-silent",
                    "-nobootstrapupdate",
                    "-skipinitialbootstrap",
                    "-nofriendsui",
                    "-nochatui",
                ])
                .spawn();
            storage::log_line("Pre-warmed Steam silently in background");
        }
    }
}

fn is_steam_running() -> bool {
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess") {
        if let Ok(pid) = key.get_value::<u32, _>("pid") {
            return pid > 0;
        }
    }
    false
}

fn is_steam_app_running(appid: &str) -> bool {
    let path = format!(r"Software\Valve\Steam\Apps\{appid}");
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(path) {
        if let Ok(running) = key.get_value::<u32, _>("Running") {
            return running == 1;
        }
    }
    false
}

pub fn force_close_active_game() -> bool {
    let pid = ACTIVE_GAME_PID.swap(0, Ordering::SeqCst);
    if pid == 0 {
        return false;
    }
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .spawn();
    storage::log_line(&format!("Force-closed active game PID {pid} via controller quit combo"));
    true
}

#[derive(Debug, Clone, Copy)]
pub struct StoreLauncherInfo {
    pub name: &'static str,
    pub install_url: &'static str,
}

pub fn store_launcher_info(source: GameSource) -> Option<StoreLauncherInfo> {
    match source {
        GameSource::Steam => Some(StoreLauncherInfo {
            name: "Steam",
            install_url: "https://store.steampowered.com/about/",
        }),
        GameSource::Epic => Some(StoreLauncherInfo {
            name: "Epic Games Launcher",
            install_url: "https://store.epicgames.com/download",
        }),
        GameSource::Gog => Some(StoreLauncherInfo {
            name: "GOG Galaxy",
            install_url: "https://www.gog.com/galaxy",
        }),
        GameSource::Ubisoft => Some(StoreLauncherInfo {
            name: "Ubisoft Connect",
            install_url: "https://ubisoftconnect.com/",
        }),
        GameSource::Ea => Some(StoreLauncherInfo {
            name: "EA App",
            install_url: "https://www.ea.com/ea-app",
        }),
        GameSource::Xbox => Some(StoreLauncherInfo {
            name: "Xbox App",
            install_url: "ms-windows-store://pdp/?ProductId=9MV0B5HZVK9Z",
        }),
        GameSource::Custom | GameSource::Emulator => None,
    }
}

pub fn is_store_launcher_installed(source: GameSource) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match source {
        GameSource::Steam => {
            hkcu.open_subkey(r"Software\Valve\Steam")
                .and_then(|k| k.get_value::<String, _>("SteamExe"))
                .map(|p| PathBuf::from(p).exists())
                .unwrap_or(false)
                || PathBuf::from(r"C:\Program Files (x86)\Steam\steam.exe").exists()
        }
        GameSource::Epic => {
            PathBuf::from(
                r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
            )
            .exists()
                || PathBuf::from(
                    r"C:\Program Files\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
                )
                .exists()
                || PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests")
                    .exists()
        }
        GameSource::Gog => {
            PathBuf::from(r"C:\Program Files (x86)\GOG Galaxy\GalaxyClient.exe").exists()
                || PathBuf::from(r"C:\Program Files\GOG Galaxy\GalaxyClient.exe").exists()
        }
        GameSource::Ubisoft => {
            PathBuf::from(r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\upc.exe")
                .exists()
                || PathBuf::from(r"C:\Program Files\Ubisoft\Ubisoft Game Launcher\upc.exe")
                    .exists()
        }
        GameSource::Ea => {
            PathBuf::from(r"C:\Program Files\Electronic Arts\EA Desktop\EA Desktop\EADesktop.exe")
                .exists()
                || PathBuf::from(
                    r"C:\Program Files (x86)\Electronic Arts\EA Desktop\EA Desktop\EADesktop.exe",
                )
                .exists()
        }
        GameSource::Xbox => {
            std::env::var_os("LOCALAPPDATA")
                .map(|base| PathBuf::from(base).join("Packages"))
                .and_then(|pkgs| std::fs::read_dir(pkgs).ok())
                .map(|rd| {
                    rd.flatten().any(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .starts_with("Microsoft.GamingApp_")
                    })
                })
                .unwrap_or(false)
        }
        GameSource::Custom | GameSource::Emulator => true,
    }
}

pub fn launch_or_install_blocking<F>(game: &Game, cfg: &AppConfig, mut emit: F)
where
    F: FnMut(LaunchUpdate),
{
    if !game.installed {
        match game.source {
            GameSource::Steam => {
                if let Some(appid) = &game.appid {
                    let uri = format!("steam://install/{appid}");
                    let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                    emit(LaunchUpdate::InstallDispatched {
                        title: game.title.clone(),
                    });
                    return;
                }
            }
            GameSource::Epic => {
                if let Some(target) = game.launch_args.as_deref().or(game.appid.as_deref()) {
                    let uri = format!("com.epicgames.launcher://apps/{target}?action=install&silent=true");
                    let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                    emit(LaunchUpdate::InstallDispatched {
                        title: game.title.clone(),
                    });
                    return;
                }
            }
            GameSource::Gog => {
                if let Some(appid) = &game.appid {
                    let uri = format!("goggalaxy://openGameView/{appid}");
                    let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                    emit(LaunchUpdate::InstallDispatched {
                        title: game.title.clone(),
                    });
                    return;
                }
            }
            GameSource::Ubisoft => {
                if let Some(appid) = &game.appid {
                    let uri = format!("uplay://launch/{appid}/0");
                    let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                    emit(LaunchUpdate::InstallDispatched {
                        title: game.title.clone(),
                    });
                    return;
                }
            }
            GameSource::Ea => {
                let uri = game
                    .appid
                    .as_deref()
                    .map(|id| format!("origin2://game/launch?offerIds={id}"))
                    .unwrap_or_else(|| "origin2://open".to_string());
                let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                emit(LaunchUpdate::InstallDispatched {
                    title: game.title.clone(),
                });
                return;
            }
            GameSource::Xbox => {
                let uri = game
                    .appid
                    .as_deref()
                    .map(|id| format!("msxbox://game/?productId={id}"))
                    .unwrap_or_else(|| "msxbox://".to_string());
                let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                emit(LaunchUpdate::InstallDispatched {
                    title: game.title.clone(),
                });
                return;
            }
            _ => {}
        }
        emit(LaunchUpdate::Failed(
            "No store installer target available.".to_string(),
        ));
        return;
    }

    match game.source {
        GameSource::Steam => launch_steam_game(game, cfg, emit),
        GameSource::Epic => launch_epic_game(game, cfg, emit),
        GameSource::Custom
        | GameSource::Emulator
        | GameSource::Gog
        | GameSource::Ea
        | GameSource::Xbox => {
            launch_direct_exe(game, cfg, emit)
        }
        GameSource::Ubisoft => {
            if let Some(appid) = &game.appid {
                let uri = format!("uplay://launch/{appid}/0");
                let _ = Command::new("cmd").args(["/C", "start", "", &uri]).spawn();
                emit(LaunchUpdate::Started { pid: None });
                std::thread::sleep(Duration::from_millis(2500));
                emit(LaunchUpdate::GameReadyEnterSleep);
                std::thread::sleep(Duration::from_secs(3));
                emit(LaunchUpdate::GameExited {
                    game_id: game.id.clone(),
                    duration_ms: 0,
                });
            } else {
                emit(LaunchUpdate::Failed("Missing Ubisoft app ID.".to_string()));
            }
        }
    }
}

struct EnumCollectCtx {
    my_pid: u32,
    entries: Vec<(isize, u32, i32, i32, String)>,
}

unsafe extern "system" fn collect_window_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let ctx = &mut *(lparam as *mut EnumCollectCtx);
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == ctx.my_pid {
        return 1;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return 1;
    }
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w < 240 || h < 160 {
        return 1;
    }
    let mut buf = [0u16; 128];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    let title = if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    };
    ctx.entries.push((hwnd as isize, pid, w, h, title));
    1
}

fn collect_visible_windows() -> Vec<(isize, u32, i32, i32, String)> {
    let mut ctx = EnumCollectCtx {
        my_pid: std::process::id(),
        entries: Vec::new(),
    };
    unsafe {
        EnumWindows(
            Some(collect_window_proc),
            &mut ctx as *mut EnumCollectCtx as LPARAM,
        );
    }
    ctx.entries
}

fn snapshot_visible_hwnds() -> HashSet<isize> {
    collect_visible_windows()
        .into_iter()
        .map(|(h, _, _, _, _)| h)
        .collect()
}

fn is_ignored_helper_title(title: &str) -> bool {
    let low = title.trim().to_ascii_lowercase();
    low.is_empty()
        || low == "steam"
        || low.contains("gameshelf")
        || low.contains("steamwebhelper")
        || low.contains("preparing to launch")
        || low.contains("avvio in corso")
        || low.contains("updating")
}

fn has_visible_game_window(target_pid: Option<u32>, pre: &HashSet<isize>) -> bool {
    for (hwnd, pid, w, h, title) in collect_visible_windows() {
        if let Some(tp) = target_pid {
            if pid == tp && w >= 240 && h >= 160 {
                return true;
            }
        }
        if !pre.contains(&hwnd) && w >= 320 && h >= 200 && !is_ignored_helper_title(&title) {
            return true;
        }
    }
    false
}

fn launch_direct_exe<F>(game: &Game, _cfg: &AppConfig, mut emit: F)
where
    F: FnMut(LaunchUpdate),
{
    let Some(exe_str) = &game.exe_path else {
        emit(LaunchUpdate::Failed("Missing executable path.".to_string()));
        return;
    };
    let exe = PathBuf::from(exe_str);
    if !exe.exists() {
        emit(LaunchUpdate::Failed(format!("Executable not found: {exe_str}")));
        return;
    }
    let pre_windows = snapshot_visible_hwnds();
    let mut cmd = Command::new(&exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    if let Some(args) = &game.launch_args {
        for arg in split_args(args) {
            cmd.arg(arg);
        }
    }
    let started = Instant::now();
    match cmd.spawn() {
        Ok(mut child) => {
            let pid = child.id();
            ACTIVE_GAME_PID.store(pid, Ordering::SeqCst);
            emit(LaunchUpdate::Started { pid: Some(pid) });

            // Wait until the game actually opens a visible window (up to 45s) before True Sleep
            let mut window_seen = false;
            for _ in 0..225 {
                if let Ok(Some(_)) = child.try_wait() {
                    ACTIVE_GAME_PID.store(0, Ordering::SeqCst);
                    emit(LaunchUpdate::GameExited {
                        game_id: game.id.clone(),
                        duration_ms: started.elapsed().as_millis() as u64,
                    });
                    return;
                }
                if has_visible_game_window(Some(pid), &pre_windows) {
                    window_seen = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }

            if window_seen {
                std::thread::sleep(Duration::from_millis(250));
                emit(LaunchUpdate::GameReadyEnterSleep);
            }

            // Kernel wait (0% CPU) until the game closes
            let _ = child.wait();
            ACTIVE_GAME_PID.store(0, Ordering::SeqCst);
            emit(LaunchUpdate::GameExited {
                game_id: game.id.clone(),
                duration_ms: started.elapsed().as_millis() as u64,
            });
        }
        Err(e) => emit(LaunchUpdate::Failed(e.to_string())),
    }
}

fn launch_steam_game<F>(game: &Game, cfg: &AppConfig, mut emit: F)
where
    F: FnMut(LaunchUpdate),
{
    let Some(appid) = &game.appid else {
        emit(LaunchUpdate::Failed("Missing Steam AppID.".to_string()));
        return;
    };
    let pre_windows = snapshot_visible_hwnds();
    let started = Instant::now();
    let steam_exe = steam::resolve_steam_path(&cfg.steam).map(|r| r.join("steam.exe"));

    let mode = if !cfg.launch.steam_silent_launch && cfg.launch.steam_launch_mode == SteamLaunchMode::FastestQuiet {
        SteamLaunchMode::Normal
    } else {
        cfg.launch.steam_launch_mode
    };
    let launched = match mode {
        SteamLaunchMode::FastestQuiet => {
            if let Some(exe) = steam_exe.filter(|p| p.exists()) {
                Command::new(exe)
                    .args([
                        "-silent",
                        "-nobootstrapupdate",
                        "-skipinitialbootstrap",
                        "-noverifyfiles",
                        "-norepairfiles",
                        "-nofriendsui",
                        "-nochatui",
                        "-noshaders",
                        "-applaunch",
                        appid,
                    ])
                    .spawn()
                    .is_ok()
            } else {
                false
            }
        }
        SteamLaunchMode::QuietOnly => {
            if let Some(exe) = steam_exe.filter(|p| p.exists()) {
                Command::new(exe)
                    .args(["-silent", "-nofriendsui", "-nochatui", "-applaunch", appid])
                    .spawn()
                    .is_ok()
            } else {
                false
            }
        }
        SteamLaunchMode::Normal => false,
    };

    if !launched {
        let uri = format!("steam://rungameid/{appid}");
        if let Err(e) = Command::new("cmd").args(["/C", "start", "", &uri]).spawn() {
            emit(LaunchUpdate::Failed(e.to_string()));
            return;
        }
    }

    emit(LaunchUpdate::Started { pid: None });

    // Poll every 50 ms (up to 45s) until Steam marks the game Running=1 AND a visible game window opens
    let mut ever_running = false;
    let mut window_opened = false;
    for _ in 0..900 {
        let running = is_steam_app_running(appid);
        if running {
            ever_running = true;
            if has_visible_game_window(None, &pre_windows) {
                window_opened = true;
                break;
            }
        } else if ever_running {
            // Game closed before opening a visible window — do NOT minimize Gameshelf
            emit(LaunchUpdate::GameExited {
                game_id: game.id.clone(),
                duration_ms: started.elapsed().as_millis() as u64,
            });
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    if !ever_running && !window_opened {
        emit(LaunchUpdate::Failed(
            "Timed out waiting for Steam game window to open.".to_string(),
        ));
        return;
    }

    emit(LaunchUpdate::GameReadyEnterSleep);
    while is_steam_app_running(appid) {
        std::thread::sleep(Duration::from_millis(800));
    }
    emit(LaunchUpdate::GameExited {
        game_id: game.id.clone(),
        duration_ms: started.elapsed().as_millis() as u64,
    });
}

fn launch_epic_game<F>(game: &Game, cfg: &AppConfig, mut emit: F)
where
    F: FnMut(LaunchUpdate),
{
    let leg_exe = storage::data_dir()
        .join("epic-connection")
        .join("legendary.exe");
    let leg_user = storage::data_dir()
        .join("epic-connection")
        .join("config")
        .join("user.json");
    if let Some(app_name) = &game.appid {
        if leg_exe.exists() && leg_user.exists() {
            let started = Instant::now();
            if let Ok(mut child) = Command::new(&leg_exe)
                .args(["launch", app_name])
                .env(
                    "LEGENDARY_CONFIG_PATH",
                    storage::data_dir().join("epic-connection").join("config"),
                )
                .spawn()
            {
                let pid = child.id();
                ACTIVE_GAME_PID.store(pid, Ordering::SeqCst);
                emit(LaunchUpdate::Started { pid: Some(pid) });
                std::thread::sleep(Duration::from_millis(1400));
                emit(LaunchUpdate::GameReadyEnterSleep);
                let _ = child.wait();
                ACTIVE_GAME_PID.store(0, Ordering::SeqCst);
                emit(LaunchUpdate::GameExited {
                    game_id: game.id.clone(),
                    duration_ms: started.elapsed().as_millis() as u64,
                });
                return;
            }
        }
    }
    // Fallback to direct exe if Epic manifest provided one
    launch_direct_exe(game, cfg, emit);
}

pub fn open_folder(path: &str) {
    let _ = Command::new("explorer.exe").arg(path).spawn();
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let target: Vec<u16> = OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
    }
}
