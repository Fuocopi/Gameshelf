use crate::scanners::steam;
use std::process::Command;
use std::time::{Duration, Instant};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};
pub fn request_steam_background(cfg: &crate::model::SteamConfig, id: &str, library: &str) -> bool {
    if crate::net::offline() || !crate::downloads::valid_id(id) {
        return false;
    }
    let Some(root) = steam::resolve_steam_path(cfg) else {
        return false;
    };
    let Ok(data) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) else {
        return false;
    };
    let tree = steam::parse_vdf(&data);
    let Some(entries) = tree.get("libraryfolders").and_then(|x| x.as_map()) else {
        return false;
    };
    let Some(volume) = entries.iter().find_map(|(idx, node)| {
        if node
            .get_str("path")?
            .replace("\\\\", "\\")
            .eq_ignore_ascii_case(library)
        {
            idx.parse::<u32>().ok()
        } else {
            None
        }
    }) else {
        return false;
    };
    // A cold client may discard commands during startup. Start it once,
    // wait for its signed-in instance, and only then send the install.
    if !desktop_active(&root) {
        let running = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Valve\Steam\ActiveProcess", winreg::enums::KEY_QUERY_VALUE)
            .ok()
            .and_then(|k| k.get_value::<u32, _>("pid").ok())
            .and_then(process_executable)
            .is_some_and(|p| p.eq_ignore_ascii_case(&root.join("steam.exe").to_string_lossy()));
        if !running {
            crate::download_trace::event("startup", id);
            if Command::new(root.join("steam.exe"))
                .arg("-silent")
                .spawn()
                .is_err()
            {
                return false;
            }
        }
        let started = Instant::now();
        while !desktop_active(&root) {
            if started.elapsed() >= Duration::from_secs(24) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    send_steam_command(&root, &["+app_install", id, &volume.to_string()], false)
}

/// Only query the signed-in desktop instance. A stale registry PID or an offline
/// manifest must never cause a polling tick to launch Steam.
pub fn desktop_active(root: &std::path::Path) -> bool {
    let Ok(key) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Software\Valve\Steam\ActiveProcess", winreg::enums::KEY_QUERY_VALUE)
    else {
        return false;
    };
    let Ok(pid) = key.get_value::<u32, _>("pid") else {
        return false;
    };
    if pid == 0 || key.get_value::<u32, _>("ActiveUser").unwrap_or(0) == 0 {
        return false;
    }
    process_executable(pid)
        .is_some_and(|s| s.eq_ignore_ascii_case(&root.join("steam.exe").to_string_lossy()))
}

fn process_executable(pid: u32) -> Option<String> {
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length);
        windows_sys::Win32::Foundation::CloseHandle(handle);
        (ok != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

pub(crate) fn is_client_window(root: &std::path::Path, pid: u32) -> bool {
    process_executable(pid).is_some_and(|exe| {
        [r"steam.exe", r"bin\cef\cef.win64\steamwebhelper.exe"]
            .iter()
            .any(|name| exe.eq_ignore_ascii_case(&root.join(name).to_string_lossy()))
    })
}

// The running Windows client treats a bare console command as a request
// to show its main window. Supplying an inert URI gives the URL handler
// that job instead. This behavior is client-version dependent. Do not retry
// the command if Steam does not acknowledge it, or interfere with focus.
fn client_command(root: &std::path::Path, args: &[&str]) -> Command {
    let mut client = Command::new(root.join("steam.exe"));
    client.args(["-silent", "steam://noop/"]).args(args);
    client
}

// Only these desktop operations can reach the command line or the trace.
fn desktop_action<'a>(args: &[&'a str], probe: bool) -> Option<(&'static str, &'a str)> {
    use crate::downloads::valid_id;
    match args {
        ["+app_install", id, library]
            if !probe
                && valid_id(id)
                && library
                    .parse::<u32>()
                    .is_ok_and(|n| n.to_string() == *library) =>
        {
            Some(("install", id))
        }
        ["+app_uninstall", id] if !probe && valid_id(id) => Some(("uninstall", id)),
        ["+app_download_enable", "0" | "1"] if !probe => Some(("queue", "")),
        _ if probe
            && (2..=8).contains(&args.len())
            && args
                .chunks(2)
                .all(|pair| matches!(pair, ["+app_update_status", id] if valid_id(id))) =>
        {
            Some(("probe", args[1]))
        }
        _ => None,
    }
}

#[test]
fn s01_desktop_accepts_only_numeric_operations_and_no_credentials() {
    for args in [
        &["+login", "user", "fake-secret", "12345"][..],
        &["+app_install", "123", "0", "synthetic-token"],
        &["+app_install", "123", "0 +quit"],
        &["+app_uninstall", "123 fake-secret"],
        &["+app_download_enable", "12345"],
        &["+app_update_status", "123", "+login", "fake-secret"],
    ] {
        assert!(desktop_action(args, false).is_none());
        assert!(desktop_action(args, true).is_none());
    }
    assert_eq!(
        desktop_action(
            &["+app_update_status", "123", "+app_update_status", "456"],
            true
        ),
        Some(("probe", "123"))
    );
    assert_eq!(
        desktop_action(&["+app_install", "123", "0"], false),
        Some(("install", "123"))
    );
    assert_eq!(
        desktop_action(&["+app_uninstall", "123"], false),
        Some(("uninstall", "123"))
    );
    assert_eq!(
        desktop_action(&["+app_download_enable", "0"], false),
        Some(("queue", ""))
    );
}

pub fn send_steam_command(root: &std::path::Path, args: &[&str], probe: bool) -> bool {
    let Some((code, id)) = desktop_action(args, probe) else {
        return false;
    };
    if crate::net::offline() || (probe && !desktop_active(root)) {
        return false;
    }
    crate::download_trace::event(code, id);
    let ok = client_command(root, args).spawn().is_ok();
    crate::download_trace::event(if ok { "sent" } else { "dispatch-failed" }, id);
    ok
}

#[test]
fn desktop_command_has_one_action_and_no_window_target() {
    let c = client_command(std::path::Path::new("Steam"), &["+app_install", "123", "0"]);
    assert_eq!(
        c.get_args().collect::<Vec<_>>(),
        ["-silent", "steam://noop/", "+app_install", "123", "0"]
    );
}

pub fn steam_protocol(uri: &str) -> bool {
    if crate::net::offline() {
        return false;
    }
    if uri != "steam://open/downloads"
        && !uri
            .strip_prefix("steam://install/")
            .is_some_and(crate::downloads::valid_id)
    {
        return false;
    }
    open_target(
        uri,
        windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
    )
}

pub(crate) fn open_target(uri: &str, show: i32) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let target: Vec<u16> = uri.encode_utf16().chain(Some(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            show,
        ) as usize
            > 32
    }
}

use crate::{
    model::{AppConfig, SteamLaunchMode},
    storage,
};
use std::collections::HashSet;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};

pub fn prewarm_steam_silent(cfg: &AppConfig) {
    if crate::net::offline() || !cfg.launch.steam_prewarm || !cfg.steam.enabled {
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
    if let Ok(key) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Software\Valve\Steam\ActiveProcess", winreg::enums::KEY_QUERY_VALUE)
    {
        if let Ok(pid) = key.get_value::<u32, _>("pid") {
            return pid > 0;
        }
    }
    false
}

pub(crate) fn is_steam_app_running(appid: &str) -> bool {
    let path = format!(r"Software\Valve\Steam\Apps\{appid}");
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(path) {
        if let Ok(running) = key.get_value::<u32, _>("Running") {
            return running == 1;
        }
    }
    false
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

pub(crate) fn snapshot_visible_hwnds() -> HashSet<isize> {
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

pub(crate) fn has_visible_game_window(target_pid: Option<u32>, pre: &HashSet<isize>) -> bool {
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

pub(crate) fn start_steam_game(cfg: &AppConfig, appid: &str) -> bool {
    if !crate::downloads::valid_id(appid) {
        return false;
    }

    let steam_exe = steam::resolve_steam_path(&cfg.steam).map(|r| r.join("steam.exe"));

    let mode = if !cfg.launch.steam_silent_launch
        && cfg.launch.steam_launch_mode == SteamLaunchMode::FastestQuiet
    {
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

    launched
        || open_target(
            &format!("steam://rungameid/{appid}"),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
}

/// Opt-in diagnostics never activate, move or dismiss another window.
pub(crate) fn observe_focus(
    root: std::path::PathBuf,
    event: fn(&'static str, &str),
    active: impl Fn() -> bool,
) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible,
    };
    let started = Instant::now();
    let title: Vec<u16> = "Steam\0".encode_utf16().collect();
    let mut prev = (0usize, 0u32);
    let mut visible = false;
    while active() && started.elapsed() < Duration::from_secs(900) {
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if (hwnd as usize, pid) != prev {
                prev = (hwnd as usize, pid);
                let category = if pid == std::process::id() {
                    "gameshelf-front"
                } else if crate::platform::windows::is_client_window(&root, pid) {
                    let mut buf = [0u16; 12];
                    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                    if buf[..n as usize] == title[..title.len() - 1] {
                        "steam-front"
                    } else {
                        "steam-dialog"
                    }
                } else {
                    "other-front"
                };
                event(category, "");
            }
            let main = FindWindowW(std::ptr::null(), title.as_ptr());
            let seen = !main.is_null() && IsWindowVisible(main) != 0 && IsIconic(main) == 0;
            if visible != seen {
                GetWindowThreadProcessId(main, &mut pid);
                if !seen || crate::platform::windows::is_client_window(&root, pid) {
                    visible = seen;
                    event(
                        if visible {
                            "steam-visible"
                        } else {
                            "steam-hidden"
                        },
                        "",
                    );
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "read-only check of the signed-in Steam desktop and idle library"]
fn desktop_readiness() {
    assert!(std::env::args().any(|arg|arg=="--exact"));
    let cfg=crate::model::SteamConfig::default();
    let root=steam::resolve_steam_path(&cfg).unwrap();
    let active=desktop_active(&root);
    let query=RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Software\Valve\Steam\ActiveProcess", winreg::enums::KEY_QUERY_VALUE);
    let readable=query.is_ok();
    let running=query.ok().and_then(|k|k.get_value::<u32,_>("pid").ok()).is_some_and(|p|p>0);
    let installed=steam::scan_installed_steam(&cfg);
    let addons:usize=installed.iter().map(|g|g.info.installed_dlc.len()).sum();
    println!("Desktop active={active}, registration readable={readable}, running={running}, verified installs={}, installed DLC={addons}",installed.len());
}
