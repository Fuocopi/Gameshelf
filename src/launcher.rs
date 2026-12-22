use crate::platform::windows::{open_target,desktop_active,send_steam_command};
use crate::model::{AppConfig, Game, GameSource};
use crate::platform::windows::{snapshot_visible_hwnds,has_visible_game_window,is_steam_app_running,start_steam_game};
use crate::scanners::steam;
use crate::storage;
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub static ACTIVE_GAME_PID: AtomicU32 = AtomicU32::new(0);
pub static SLEEPING_FLAG: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub enum LaunchUpdate {
    Started { pid: Option<u32> },
    GameReadyEnterSleep,
    GameExited { game_id: String, duration_ms: u64 },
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
        GameSource::Minecraft => Some(StoreLauncherInfo {
            name: "Minecraft Launcher",
            install_url: "https://www.minecraft.net/download",
        }),
        GameSource::Rockstar => Some(StoreLauncherInfo {
            name: "Rockstar Games Launcher",
            install_url: "https://socialclub.rockstargames.com/rockstar-games-launcher",
        }),
        GameSource::BattleNet => Some(StoreLauncherInfo {
            name: "Battle.net",
            install_url: "https://download.battle.net/",
        }),
        GameSource::Riot => Some(StoreLauncherInfo {
            name: "Riot Client",
            install_url: "https://www.riotgames.com/",
        }),
        GameSource::HoyoPlay => Some(StoreLauncherInfo {
            name: "HoYoPlay",
            install_url: "https://hoyoplay.hoyoverse.com/",
        }),
        GameSource::Itch => Some(StoreLauncherInfo {
            name: "itch.io",
            install_url: "https://itch.io/app",
        }),
        GameSource::Custom | GameSource::Emulator => None,
    }
}

pub(crate) fn epic_protocol_path(command: &str) -> Option<PathBuf> {
    let args = split_args(command);
    let path = PathBuf::from(args.first()?);
    if command.bytes().filter(|&b| b == b'"').count() % 2 != 0
        || args.len()!=2 || !args[1].eq_ignore_ascii_case("%1")
        || !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        || path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return None;
    }
    (path.is_absolute() && path.file_name()?.eq_ignore_ascii_case("EpicGamesLauncher.exe"))
        .then_some(path)
}

fn epic_launcher_installed() -> bool {
    crate::platform::epic::registration().is_some()
}

#[cfg(test)]
fn epic_binary_in(base: &std::path::Path) -> bool {
    ["Win64", "Win32"].iter().any(|arch| base.join(arch).join("EpicGamesLauncher.exe").is_file())
}

#[test]
fn l01_empty_epic_directory_is_not_an_installed_launcher() {
    let base = std::env::temp_dir().join(format!("gs-epic-test-{}", std::process::id()));
    std::fs::create_dir(&base).unwrap();
    let dir = base.join("Win64");
    std::fs::create_dir(&dir).unwrap();
    assert!(!epic_binary_in(&base));
    let binary = dir.join("EpicGamesLauncher.exe");
    std::fs::write(&binary, b"fixture").unwrap();
    assert!(epic_binary_in(&base));
    std::fs::remove_file(binary).unwrap();
    assert!(!epic_binary_in(&base));
    std::fs::remove_dir(dir).unwrap();
    std::fs::remove_dir(base).unwrap();
}

#[cfg(any(test,feature="developer"))]
#[cfg_attr(test,test)]
pub(crate) fn epic_protocol_requires_the_launcher_executable() {
    let exe = r"D:\Custom Location\EpicGamesLauncher.exe";
    assert_eq!(epic_protocol_path(&format!(r#""{exe}" "%1""#)), Some(PathBuf::from(exe)));
    assert_eq!(epic_protocol_path(&format!(r#""{exe}" %1"#)),Some(PathBuf::from(exe)));
    for bad in [format!(r#""{exe}" --bad %1"#),format!(r#""{exe}""#),r#""\\server\dir\EpicGamesLauncher.exe" %1"#.to_string()]{
        assert!(epic_protocol_path(&bad).is_none());
    }
    for bad in [r"C:\Epic\EpicOnlineServices.exe", r"C:\Epic\Data\Manifests", "EpicGamesLauncher.exe", ""] {
        assert!(epic_protocol_path(bad).is_none());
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
        GameSource::Epic => epic_launcher_installed(),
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
        GameSource::Minecraft => {
            PathBuf::from(r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe").exists()
                || PathBuf::from(r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe").exists()
                || std::env::var_os("LOCALAPPDATA")
                    .map(|base| PathBuf::from(base).join("Packages"))
                    .and_then(|pkgs| std::fs::read_dir(pkgs).ok())
                    .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with("Microsoft.4297127D64EC6_")))
                    .unwrap_or(false)
        }
        GameSource::Rockstar => {
            PathBuf::from(r"C:\Program Files\Rockstar Games\Launcher\Launcher.exe").exists()
                || PathBuf::from(r"C:\Program Files (x86)\Rockstar Games\Launcher\Launcher.exe").exists()
        }
        GameSource::BattleNet => {
            PathBuf::from(r"C:\Program Files (x86)\Battle.net\Battle.net Launcher.exe").exists()
                || PathBuf::from(r"C:\Program Files\Battle.net\Battle.net Launcher.exe").exists()
        }
        GameSource::Riot => {
            PathBuf::from(r"C:\ProgramData\Riot Games\RiotClientInstalls.json").exists()
        }
        GameSource::HoyoPlay => {
            PathBuf::from(r"C:\Program Files\HoYoPlay\launcher.exe").exists()
                || hkcu.open_subkey(r"Software\Cognosphere\HYP").is_ok()
                || hkcu.open_subkey(r"Software\miHoYo\HYP").is_ok()
        }
        GameSource::Itch => {
            std::env::var_os("APPDATA")
                .map(|a| PathBuf::from(a).join("itch").join("db").join("butler.db").exists())
                .unwrap_or(false)
        }
        GameSource::Custom | GameSource::Emulator => true,
    }
}

fn valid_store_target(id: &str) -> bool {
    !id.is_empty() && id.len() <= 512 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

#[test]
fn s02_store_handoff_rejects_embedded_parameters() {
    assert!(store_install_uri(GameSource::Epic, None, Some("ns:cat:game")).is_some());
    for id in ["name\r\nURL=another", "app?token=synthetic", "game&extra", "name/other"] {
        assert!(store_install_uri(GameSource::Epic, None, Some(id)).is_none());
        assert!(store_launch_uri(GameSource::Steam, Some(id), None).is_none());
    }
}

pub fn store_install_uri(
    source: GameSource,
    appid: Option<&str>,
    launch_args: Option<&str>,
) -> Option<String> {
    if appid.is_some_and(|id| !valid_store_target(id) || (source == GameSource::Steam && !crate::downloads::valid_id(id)))
        || (source == GameSource::Epic && launch_args.is_some_and(|arg| !valid_store_target(arg))) {
        return None;
    }
    match source {
        GameSource::Steam => Some(
            appid
                .map(|id| format!("steam://install/{id}"))
                .unwrap_or_else(|| "steam://open/games".to_string()),
        ),
        GameSource::Epic => Some(
            match (launch_args, appid) {
                (Some(target), _) if target.split(':').count()==3
                    && target.split(':').all(|s|!s.is_empty())
                    && appid.is_none_or(|id|target.rsplit(':').next()==Some(id)) =>
                    format!("com.epicgames.launcher://apps/{}?action=installer",target.replace(':',"%3A")),
                _ => "com.epicgames.launcher://library".to_owned(),
            },
        ),
        GameSource::Gog => Some(
            appid
                .map(|id| format!("goggalaxy://openGameView/{id}"))
                .unwrap_or_else(|| "goggalaxy://".to_string()),
        ),
        GameSource::Ubisoft => Some(
            appid
                .map(|id| format!("uplay://launch/{id}/0"))
                .unwrap_or_else(|| "uplay://open".to_string()),
        ),
        GameSource::Ea => Some(
            appid
                .map(|id| format!("origin2://game/launch?offerIds={id}"))
                .unwrap_or_else(|| "origin2://open".to_string()),
        ),
        GameSource::Xbox => Some(
            appid
                .map(|id| format!("msxbox://game/?productId={id}"))
                .unwrap_or_else(|| "msxbox://".to_string()),
        ),
        GameSource::Minecraft
        | GameSource::Rockstar
        | GameSource::BattleNet
        | GameSource::Riot
        | GameSource::HoyoPlay
        | GameSource::Itch
        | GameSource::Custom
        | GameSource::Emulator => None,
    }
}

pub(crate) fn launch_installed<F>(game: &Game, cfg: &AppConfig, mut emit: F)
where
    F: FnMut(LaunchUpdate),
{
    if !game.installed {
        emit(LaunchUpdate::Failed("This game is not installed.".into()));
        return;
    }

    if let Some(ov) = cfg
        .ui
        .custom_exes
        .get(&game.id)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let mut overridden = game.clone();
        overridden.exe_path = Some(ov.to_string());
        launch_direct_exe(&overridden, cfg, emit);
        return;
    }

    match game.source {
        GameSource::Steam => launch_steam_game(game, cfg, emit),
        GameSource::Epic => launch_direct_exe(game, cfg, emit),
        GameSource::Custom
        | GameSource::Emulator
        | GameSource::Gog
        | GameSource::Ea
        | GameSource::Xbox
        | GameSource::Minecraft
        | GameSource::Rockstar
        | GameSource::BattleNet
        | GameSource::Riot
        | GameSource::HoyoPlay
        | GameSource::Itch => {
            launch_direct_exe(game, cfg, emit)
        }
        GameSource::Ubisoft => {
            if let Some(appid) = &game.appid {
                let uri = format!("uplay://launch/{appid}/0");
                if !valid_store_target(appid) || !open_target(&uri, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) {
                    emit(LaunchUpdate::Failed("Ubisoft Connect is unavailable.".into()));
                    return;
                }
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

fn launch_direct_exe<F>(game: &Game, _cfg: &AppConfig, mut emit: F)
where
    F: FnMut(LaunchUpdate),
{
    let Some(exe_str) = &game.exe_path else {
        emit(LaunchUpdate::Failed("Missing executable path.".to_string()));
        return;
    };
    if exe_str.starts_with("shell:") || exe_str.starts_with("ms-") {
        let _ = Command::new("explorer.exe").arg(exe_str).spawn();
        emit(LaunchUpdate::Started { pid: None });
        std::thread::sleep(Duration::from_millis(2500));
        emit(LaunchUpdate::GameReadyEnterSleep);
        std::thread::sleep(Duration::from_secs(3));
        emit(LaunchUpdate::GameExited {
            game_id: game.id.clone(),
            duration_ms: 0,
        });
        return;
    }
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
    let Some(appid) = game.appid.as_ref().filter(|id| crate::downloads::valid_id(id)) else {
        emit(LaunchUpdate::Failed("Missing Steam AppID.".to_string()));
        return;
    };
    let pre_windows = snapshot_visible_hwnds();
    let started = Instant::now();
    if !start_steam_game(cfg,appid) {
        emit(LaunchUpdate::Failed("Steam is unavailable.".into()));
        return;
    }

    emit(LaunchUpdate::Started { pid: None });

    // Poll every 50 ms (up to 25s) until Steam marks the game Running=1 AND a visible game window opens
    let mut ever_running = false;
    let mut window_opened = false;
    for _ in 0..500 {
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
            "Timed out waiting for the game to start (25s). If you uninstalled it in Steam, rescan or reinstall it."
                .to_string(),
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

pub fn scan_game_folder_exes(install_dir: &std::path::Path) -> Vec<(String, String, u64)> {
    const EXCLUDE: [&str; 16] = [
        "unins",
        "crash",
        "unitycrashhandler",
        "prereq",
        "vcredist",
        "dxsetup",
        "redist",
        "easyanticheat_eos_setup",
        "battleye",
        "installer",
        "cleanup",
        "helper",
        "reporter",
        "updater",
        "dotnet",
        "directx",
    ];
    let mut stack = vec![(install_dir.to_path_buf(), 0usize)];
    let mut seen = HashSet::new();
    let mut found: Vec<(String, String, u64)> = Vec::new();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten().take(200) {
            let p = entry.path();
            if p.is_dir() {
                if depth < 3 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            if !p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
            {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) else {
                continue;
            };
            let lower_name = fname.to_ascii_lowercase();
            if EXCLUDE.iter().any(|bad| lower_name.contains(bad)) {
                continue;
            }
            let full = p.to_string_lossy().to_string();
            if !seen.insert(full.to_ascii_lowercase()) {
                continue;
            }
            let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
            found.push((fname, full, sz));
        }
    }
    found.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    found.truncate(12);
    found
}

pub fn spawn_self_uninstall(delete_data: bool, data_dir: &std::path::Path) -> Result<(), String> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let start_lnk = PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Gameshelf.lnk");
        let _ = std::fs::remove_file(start_lnk);
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let desk_lnk = PathBuf::from(profile).join("Desktop").join("Gameshelf.lnk");
        let _ = std::fs::remove_file(desk_lnk);
    }

    let cur_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = cur_exe.to_string_lossy().replace('"', "");
    let mut script = format!(
        "@echo off\r\ntimeout /t 2 /nobreak >nul\r\ndel /f /q \"{exe_str}\" >nul 2>&1\r\n"
    );
    if delete_data {
        let data_str = data_dir.to_string_lossy().replace('"', "");
        script.push_str(&format!("rmdir /s /q \"{data_str}\" >nul 2>&1\r\n"));
    }
    script.push_str("(goto) 2>nul & del \"%~f0\"\r\n");

    let script_path = std::env::temp_dir().join(format!("gameshelf-uninstall-{}.cmd", std::process::id()));
    std::fs::write(&script_path, script).map_err(|e| e.to_string())?;

    let mut cmd = Command::new("cmd.exe");
    cmd.arg("/C").arg(&script_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn open_folder(path: &str) {
    let _ = Command::new("explorer.exe").arg(path).spawn();
}

/// Returns `(free_bytes_available, total_bytes)` for the volume containing `path`.
pub fn query_disk_space_bytes(path: &std::path::Path) -> Option<(u64, u64)> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let wide: Vec<u16> = OsStr::new(path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_avail: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok != 0 && total_bytes > 0 {
            return Some((free_avail, total_bytes));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
    None
}

/// Only Steam can honor a GameShelf destination selection.
pub fn enumerate_install_drives(cfg: &AppConfig, source: GameSource) -> Vec<crate::model::InstallDriveOption> {
    let mut options: Vec<crate::model::InstallDriveOption> = Vec::new();
    let mut seen_roots: HashSet<String> = HashSet::new();

    if source == GameSource::Steam {
        if let Some(steam_root) = steam::resolve_steam_path(&cfg.steam) {
            for folder in steam::steam_library_folders(&steam_root) {
                let norm_root = folder
                    .components()
                    .next()
                    .map(|c| {
                        let s = c.as_os_str().to_string_lossy().to_string();
                        if s.ends_with('\\') { s } else { format!("{s}\\") }
                    })
                    .unwrap_or_else(|| "C:\\".to_string());
                let key = folder.to_string_lossy().to_ascii_uppercase();
                if seen_roots.insert(key) {
                    if let Some((free_b, total_b)) = query_disk_space_bytes(&folder) {
                        let letter = norm_root.trim_end_matches('\\');
                        let is_default = options.is_empty();
                        let label = if is_default {
                            format!("{letter} (Steam Default)")
                        } else {
                            format!("{letter} (Steam Library)")
                        };
                        options.push(crate::model::InstallDriveOption {
                            root: folder.to_string_lossy().to_string(),
                            label,
                            free_bytes: free_b,
                            total_bytes: total_b,
                            is_default,
                        });
                    }
                }
            }
        }
    }

    // The launcher selects its own destination for handoffs.
    options
}

/// Validates that a candidate uninstall folder is a real game directory and never a drive root,
/// system directory, user profile root, or shared store library root.
pub fn is_safe_uninstall_dir(path: &std::path::Path) -> bool {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() || trimmed.len() <= 3 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase().replace('/', "\\");
    // Require at least 2 path components beneath drive root (e.g. "C:\Games\MyGame", never "C:\Games" -> wait allow "C:\Games\MyGame" (2 parts) or deeper; disallow single folder under C:\ like "C:\Windows", "C:\Program Files", "C:\Users", or shallow root buckets)
    let after_drive = lower
        .split_once(":\\")
        .map(|(_, rest)| rest)
        .unwrap_or(lower.as_str());
    let parts: Vec<&str> = after_drive.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 {
        return false;
    }
    if lower.contains("\\windows")
        || lower.ends_with("\\program files")
        || lower.ends_with("\\program files (x86)")
        || lower.ends_with("\\programdata")
        || lower.ends_with("\\appdata")
        || lower.ends_with("\\appdata\\local")
        || lower.ends_with("\\appdata\\roaming")
        || lower.ends_with("\\steamapps")
        || lower.ends_with("\\steamapps\\common")
        || lower.ends_with("\\epic games")
        || lower.ends_with("\\gog games")
        || lower.ends_with("\\xboxgames")
        || lower.ends_with("\\desktop")
        || lower.ends_with("\\documents")
        || lower.ends_with("\\downloads")
    {
        return false;
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        let up_norm = up.trim().trim_end_matches(['\\', '/']).to_ascii_lowercase();
        if lower == up_norm {
            return false;
        }
    }
    true
}

/// Silently creates Desktop / Start Menu shortcuts for an internal install request.
pub fn create_game_shortcuts(
    title: &str,
    launch_uri: Option<&str>,
    exe_path: Option<&str>,
    desktop: bool,
    start_menu: bool,
) {
    if !desktop && !start_menu {
        return;
    }
    let Some(target) = launch_uri.or(exe_path).map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return;
    };
    if target.contains(['\r', '\n', '\0']) { return; }
    let safe_name: String = title
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    if safe_name.is_empty() {
        return;
    }

    let write_url_or_lnk = |dir: PathBuf| {
        let _ = std::fs::create_dir_all(&dir);
        if target.contains("://") {
            let url_file = dir.join(format!("{safe_name}.url"));
            let content = format!("[InternetShortcut]\r\nURL={target}\r\n");
            let _ = std::fs::write(url_file, content);
        } else {
            let lnk_file = dir.join(format!("{safe_name}.lnk"));
            let esc = |s: &str| s.replace('\'', "''");
            let ps = format!(
                "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.Save()",
                esc(&lnk_file.to_string_lossy()),
                esc(target)
            );
            let mut cmd = Command::new("powershell");
            cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            let _ = cmd.spawn();
        }
    };

    if desktop {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            write_url_or_lnk(PathBuf::from(profile).join("Desktop"));
        }
    }
    if start_menu {
        if let Ok(appdata) = std::env::var("APPDATA") {
            write_url_or_lnk(
                PathBuf::from(appdata)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
                    .join("Gameshelf Games"),
            );
        }
    }
}

/// Builds the direct launch URI for a store game (used for created Desktop / Start Menu shortcuts).
pub fn store_launch_uri(
    source: GameSource,
    appid: Option<&str>,
    launch_args: Option<&str>,
) -> Option<String> {
    if appid.is_some_and(|id| !valid_store_target(id) || (source == GameSource::Steam && !crate::downloads::valid_id(id)))
        || (source == GameSource::Epic && launch_args.is_some_and(|arg| !valid_store_target(arg))) {
        return None;
    }
    match source {
        GameSource::Steam => appid.map(|id| format!("steam://rungameid/{id}")),
        GameSource::Epic => launch_args
            .or(appid)
            .map(|target| format!("com.epicgames.launcher://apps/{}?action=launch&silent=true",target.replace(':',"%3A"))),
        GameSource::Gog => appid.map(|id| format!("goggalaxy://openGameView/{id}")),
        GameSource::Ubisoft => appid.map(|id| format!("uplay://launch/{id}/0")),
        GameSource::Ea => appid.map(|id| format!("origin2://game/launch?offerIds={id}")),
        GameSource::Xbox => appid.map(|id| format!("msxbox://game/?productId={id}")),
        GameSource::Minecraft
        | GameSource::Rockstar
        | GameSource::BattleNet
        | GameSource::Riot
        | GameSource::HoyoPlay
        | GameSource::Itch
        | GameSource::Custom
        | GameSource::Emulator => None,
    }
}

/// Only hand off to a registered store. No implicit helper executable in user data.
pub fn execute_install_game(
    game: &Game,
    desktop_shortcut: bool,
    start_shortcut: bool,
) -> Result<(), String> {
    if crate::net::offline() { return Err("Offline mode".into()); }
    if game.source == GameSource::Epic && !crate::platform::epic::verified_launcher() {
        return Err("Epic verification failed.".into());
    }
    let uri = store_install_uri(
        game.source,
        game.appid.as_deref(),
        game.launch_args.as_deref(),
    );
    let shortcut_uri = store_launch_uri(
        game.source,
        game.appid.as_deref(),
        game.launch_args.as_deref(),
    )
    .or_else(|| uri.clone());

    if let Some(ref target_uri) = uri {
        let show = if game.source == GameSource::Epic {
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL
        } else {
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWMINNOACTIVE
        };
        if !open_target(target_uri, show) {
            return Err(format!("Could not open {}", store_launcher_info(game.source).map_or("the launcher", |info| info.name)));
        }
        // Epic owns drive and shortcut choices in its installer.
        if game.source == GameSource::Epic { return Ok(()); }
        create_game_shortcuts(
            &game.title,
            shortcut_uri.as_deref(),
            game.exe_path.as_deref(),
            desktop_shortcut,
            start_shortcut,
        );
        Ok(())
    } else {
        Err("No installer target is available for this game.".to_string())
    }
}

// Let the signed-in Steam client remove the files it tracks. A cached game
// directory is not sufficient authorization to delete an arbitrary folder.
fn uninstall_steam(game: &Game, cfg: &AppConfig) -> Result<(), String> {
    use crate::i18n::t;
    let lang = cfg.language;
    let unavailable = || t(lang, "Open Steam and sign in before uninstalling.", "Apri Steam e accedi prima di disinstallare.").to_string();
    let invalid = || t(lang, "Steam could not verify this installation. Refresh your library.", "Steam non ha potuto verificare il gioco. Aggiorna la libreria.").to_string();
    let id = game.appid.as_deref().filter(|id| crate::downloads::valid_id(id)
        && game.id == format!("steam-{id}") && game.installed).ok_or_else(invalid)?;
    let root = steam::resolve_steam_path(&cfg.steam).filter(|r| desktop_active(r)).ok_or_else(unavailable)?;
    let manifests: Vec<_> = steam::steam_library_folders(&root).into_iter()
        .map(|lib| lib.join("steamapps").join(format!("appmanifest_{id}.acf")))
        .filter(|file| file.is_file()).collect();
    let [path] = manifests.as_slice() else { return Err(invalid()); };
    let raw = std::fs::read_to_string(path).map_err(|_| invalid())?;
    if !verified_steam_install(&raw, id) { return Err(invalid()); }
    if !send_steam_command(&root, &["+app_uninstall", id], false) {
        return Err(unavailable());
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(45) {
        std::thread::sleep(Duration::from_millis(250));
        if matches!(path.try_exists(), Ok(false)) {
            std::thread::sleep(Duration::from_millis(250));
            if matches!(path.try_exists(), Ok(false)) && path.parent().is_some_and(|p| p.is_dir()) { return Ok(()); }
        }
        if !desktop_active(&root) { return Err(unavailable()); }
    }
    Err(t(lang, "Steam has not confirmed removal yet. Check Steam before trying again.", "Steam non ha ancora confermato la rimozione. Controlla Steam prima di riprovare.").to_string())
}

fn verified_steam_install(raw: &str, id: &str) -> bool {
    let vdf = steam::parse_vdf(raw);
    let Some(state) = vdf.get("AppState") else { return false };
    state.get_str("appid") == Some(id) && state.get_str("StateFlags") == Some("4")
        && id != "228980" && crate::downloads::valid_id(id)
}

#[test]
fn steam_uninstall_requires_matching_idle_installed_game() {
    for (id, flags, expected) in [("504230","4",true),("504230","8196",false),("504230","1026",false),("504230","1",false),("11","4",false)] {
        let vdf = format!(r#""AppState" {{ "appid" "{id}" "StateFlags" "{flags}" }}"#);
        assert_eq!(verified_steam_install(&vdf, "504230"),expected);
    }
    assert!(!verified_steam_install("", "504230"));
}

// These stores own their manifests. Opening the management UI is not a
// successful uninstall. Only the next scan can establish removal.
pub fn open_removal_ui(source: GameSource) -> bool {
    let target = match source {
        GameSource::Epic if !crate::net::offline() && crate::platform::epic::verified_launcher() => "com.epicgames.launcher://library",
        GameSource::Gog => "ms-settings:appsfeatures",
        _ => return false,
    };
    !crate::net::offline() && open_target(target, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL)
}

pub fn uninstall_game_blocking(game: &Game, cfg: &AppConfig) -> Result<(), String> {
    match game.source {
        GameSource::Steam => uninstall_steam(game, cfg),
        _ => Err("The provider has no verified uninstall command for this item.".into()),
    }
}

pub fn open_url(url: &str) {
    if crate::net::offline() || !crate::net::web_link(url) { return; }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_game_folder_exes_filters_utilities_and_sorts_by_size() {
        let root = std::env::temp_dir().join(format!("gameshelf_exe_scan_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sub = root.join("Game");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("UnityCrashHandler64.exe"), vec![0u8; 5000]).unwrap();
        std::fs::write(sub.join("unins000.exe"), vec![0u8; 4000]).unwrap();
        std::fs::write(sub.join("SmallLauncher.exe"), vec![0u8; 100]).unwrap();
        std::fs::write(sub.join("MainGame.exe"), vec![0u8; 2500]).unwrap();

        let exes = scan_game_folder_exes(&root);
        let names: Vec<String> = exes.into_iter().map(|(n, _, _)| n).collect();
        assert_eq!(names, vec!["MainGame.exe".to_string(), "SmallLauncher.exe".to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn is_safe_uninstall_dir_rejects_roots_and_library_parents() {
        assert!(!is_safe_uninstall_dir(std::path::Path::new("C:\\")));
        assert!(!is_safe_uninstall_dir(std::path::Path::new("C:\\Games")));
        assert!(!is_safe_uninstall_dir(std::path::Path::new("C:\\Windows\\System32")));
        assert!(!is_safe_uninstall_dir(std::path::Path::new(
            "D:\\SteamLibrary\\steamapps\\common"
        )));
        assert!(!is_safe_uninstall_dir(std::path::Path::new(
            "C:\\Program Files (x86)\\Steam\\steamapps"
        )));
        assert!(is_safe_uninstall_dir(std::path::Path::new(
            "D:\\SteamLibrary\\steamapps\\common\\Hades"
        )));
        assert!(is_safe_uninstall_dir(std::path::Path::new(
            "C:\\Games\\Hollow Knight"
        )));
    }
}

// A successful dispatch is only a request. The Downloads worker verifies the
// manifest independently, and never retries a request automatically.
pub fn open_launcher_download(source: GameSource) -> Result<(), String> {
    if crate::net::offline() { return Err("Offline mode".into()); }
    let info = store_launcher_info(source).ok_or("Unknown launcher")?;
    open_target(info.install_url, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL)
        .then_some(()).ok_or_else(|| format!("Cannot open {}", info.install_url))
}
