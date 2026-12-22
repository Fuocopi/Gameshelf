use crate::model::{AppConfig, Game, PcScanCandidate, PcScanKind};
use crate::scanners::emulators;
use crate::scanners::steam;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

fn normalize_exe_key(p: &Path) -> String {
    fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_ascii_lowercase()
}

fn normalize_title_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Filter out non-game utilities, browsers, runtimes, installers, and crash handlers.
pub fn is_utility_or_non_game(title: &str, exe_path: &Path) -> bool {
    let low_title = title.trim().to_ascii_lowercase();
    let fname = exe_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let full_low = exe_path.to_string_lossy().to_ascii_lowercase();

    if low_title.is_empty() || fname.is_empty() {
        return true;
    }

    const BLOCK_EXACT_OR_SUBSTR: &[&str] = &[
        "unins0",
        "uninstall",
        "setup.exe",
        "installer",
        "vcredist",
        "dxsetup",
        "directx",
        "dotnet",
        "crashhandler",
        "crashreport",
        "unitycrashhandler",
        "ue4prereq",
        "ueprereq",
        "gameshelf",
        "microsoft edge",
        "google chrome",
        "firefox",
        "opera",
        "brave",
        "discord",
        "spotify",
        "telegram",
        "whatsapp",
        "visual studio",
        "vscode",
        "code.exe",
        "notepad",
        "7-zip",
        "winrar",
        "vlc",
        "obs64",
        "obs32",
        "nvidia",
        "geforce experience",
        "amd software",
        "radeon",
        "realtek",
        "intel",
        "logitech",
        "razer",
        "corsair",
        "icue",
        "steam.exe",
        "epicgameslauncher",
        "galaxyclient",
        "upc.exe",
        "ubisoftconnect",
        "eadesktop",
        "xboxapp",
        "python",
        "nodejs",
        "git-bash",
        "cmd.exe",
        "powershell",
        "explorer.exe",
        "msiexec",
        "rundll32",
        "updater.exe",
        "update.exe",
        "helper.exe",
        "redist",
        "onedrive",
        "dropbox",
        "teams",
        "zoom",
        "adobe",
        "photoshop",
        "blender",
        "rustup",
        "cargo",
    ];

    if BLOCK_EXACT_OR_SUBSTR
        .iter()
        .any(|b| low_title.contains(b) || fname.contains(b))
    {
        return true;
    }

    // System OS folders rarely hold real user games
    if full_low.contains(r"\windows\system32")
        || full_low.contains(r"\windows\syswow64")
        || full_low.contains(r"\microsoft\edge")
        || full_low.contains(r"\google\chrome")
    {
        return true;
    }

    false
}

/// Detect common game-engine files or game launcher markers inside an install directory.
pub fn has_game_engine_signals(install_dir: &Path) -> bool {
    let dir_low = install_dir.to_string_lossy().to_ascii_lowercase();
    if dir_low.contains(r"\games\")
        || dir_low.ends_with(r"\games")
        || dir_low.contains(r"\osu!")
        || dir_low.contains("hoyoverse")
        || dir_low.contains("hoyoplay")
        || dir_low.contains("genshin")
        || dir_low.contains("riot games")
        || dir_low.contains("itch")
    {
        return true;
    }

    let Ok(entries) = fs::read_dir(install_dir) else {
        return false;
    };
    const SIGNALS: &[&str] = &[
        "unityplayer.dll",
        "gameassembly.dll",
        "steam_api.dll",
        "steam_api64.dll",
        "fmod.dll",
        "fmod64.dll",
        "sdl2.dll",
        "d3d11.dll",
        "xinput1_3.dll",
        "xinput1_4.dll",
        "osu!.db",
        "osu!auth.dll",
        "unrealeditor",
        "engine",
    ];
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if SIGNALS.iter().any(|s| name.contains(s))
            || name.ends_with("_data")
            || name.ends_with(".pck")
        {
            return true;
        }
    }
    false
}

/// Pure-Rust parser for Windows `.lnk` (MS-SHLLINK) shortcuts to recover local target executable path.
pub fn parse_lnk_target_bytes(data: &[u8]) -> Option<PathBuf> {
    if data.len() < 76 {
        return None;
    }
    let header_size = u32::from_le_bytes(data[0..4].try_into().ok()?);
    if header_size != 0x4C {
        return None;
    }
    let flags = u32::from_le_bytes(data[20..24].try_into().ok()?);
    let has_id_list = (flags & 0x01) != 0;
    let has_link_info = (flags & 0x02) != 0;

    let mut pos = 76usize;
    if has_id_list {
        if pos + 2 > data.len() {
            return None;
        }
        let id_size = u16::from_le_bytes(data[pos..pos + 2].try_into().ok()?) as usize;
        pos = pos.saturating_add(2 + id_size);
    }

    if has_link_info && pos + 28 <= data.len() {
        let link_info_start = pos;
        let link_info_size =
            u32::from_le_bytes(data[link_info_start..link_info_start + 4].try_into().ok()?)
                as usize;
        let link_info_hdr_size =
            u32::from_le_bytes(data[link_info_start + 4..link_info_start + 8].try_into().ok()?)
                as usize;
        let info_flags =
            u32::from_le_bytes(data[link_info_start + 8..link_info_start + 12].try_into().ok()?)
                as usize;

        if (info_flags & 0x01) != 0 && link_info_start + 28 <= data.len() {
            // Try Unicode LocalBasePathOffset first when header >= 0x24
            if link_info_hdr_size >= 0x24 && link_info_start + 36 <= data.len() {
                let uni_off = u32::from_le_bytes(
                    data[link_info_start + 28..link_info_start + 32]
                        .try_into()
                        .ok()?,
                ) as usize;
                let suf_uni_off = u32::from_le_bytes(
                    data[link_info_start + 32..link_info_start + 36]
                        .try_into()
                        .ok()?,
                ) as usize;
                if let Some(base) = read_utf16z_at(data, link_info_start + uni_off) {
                    let suffix = read_utf16z_at(data, link_info_start + suf_uni_off)
                        .unwrap_or_default();
                    let full = format!("{base}{suffix}");
                    if !full.is_empty() {
                        return Some(PathBuf::from(full));
                    }
                }
            }

            let base_off = u32::from_le_bytes(
                data[link_info_start + 16..link_info_start + 20]
                    .try_into()
                    .ok()?,
            ) as usize;
            let suffix_off = u32::from_le_bytes(
                data[link_info_start + 24..link_info_start + 28]
                    .try_into()
                    .ok()?,
            ) as usize;
            if let Some(base) = read_cstr_at(data, link_info_start + base_off) {
                let suffix =
                    read_cstr_at(data, link_info_start + suffix_off).unwrap_or_default();
                let full = format!("{base}{suffix}");
                if !full.is_empty() {
                    return Some(PathBuf::from(full));
                }
            }
        }
        let _ = link_info_size;
    }

    None
}

fn read_cstr_at(data: &[u8], start: usize) -> Option<String> {
    if start >= data.len() {
        return None;
    }
    let slice = &data[start..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    if end == 0 {
        return None;
    }
    Some(String::from_utf8_lossy(&slice[..end]).to_string())
}

fn read_utf16z_at(data: &[u8], start: usize) -> Option<String> {
    if start + 2 > data.len() {
        return None;
    }
    let mut u16s = Vec::new();
    let mut i = start;
    while i + 1 < data.len() {
        let code = u16::from_le_bytes([data[i], data[i + 1]]);
        if code == 0 {
            break;
        }
        u16s.push(code);
        i += 2;
    }
    if u16s.is_empty() {
        None
    } else {
        Some(String::from_utf16_lossy(&u16s))
    }
}

fn push_candidate(
    raw_title: &str,
    exe_path: &Path,
    args: &str,
    source_label: &str,
    high_confidence: bool,
    existing_exes: &HashSet<String>,
    existing_titles: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<PcScanCandidate>,
) {
    if !exe_path.is_file() {
        return;
    }
    if exe_path
        .extension()
        .and_then(|e| e.to_str())
        .is_none_or(|e| !e.eq_ignore_ascii_case("exe"))
    {
        return;
    }

    let exe_key = normalize_exe_key(exe_path);
    if existing_exes.contains(&exe_key) || !seen_exes.insert(exe_key.clone()) {
        return;
    }

    // Check if it is an emulator first!
    if let Some(rec) = emulators::recognize_emulator_exe(exe_path) {
        let rom_count =
            emulators::scan_roms_across_dirs(&rec.discovered_rom_dirs, &rec.rom_exts, &rec.console_id)
                .len();
        let slug = normalize_title_key(&rec.emulator_name);
        out.push(PcScanCandidate {
            id: format!("scan-emu-{}-{slug}-{}", rec.console_id,super::path_tag(&exe_key)),
            title: rec.emulator_name,
            exe_path: exe_path.to_string_lossy().to_string(),
            args: rec.args_template,
            kind: PcScanKind::Emulator {
                console_id: rec.console_id,
                console_name: rec.console_name,
            },
            source_label: source_label.to_string(),
            rom_dirs: rec.discovered_rom_dirs,
            rom_count,
            selected: true,
        });
        return;
    }

    let title = raw_title.trim();
    if title.is_empty() || is_utility_or_non_game(title, exe_path) {
        return;
    }
    let title_key = normalize_title_key(title);
    let same_title=existing_titles.contains(&title_key);

    let dir_signal = exe_path
        .parent()
        .is_some_and(has_game_engine_signals);
    if !high_confidence && !dir_signal {
        return;
    }

    out.push(PcScanCandidate {
        id: format!("scan-pc-{title_key}-{}",super::path_tag(&exe_key)),
        title: title.to_string(),
        exe_path: exe_path.to_string_lossy().to_string(),
        args: args.to_string(),
        kind: PcScanKind::StandaloneGame,
        source_label: source_label.to_string(),
        rom_dirs: Vec::new(),
        rom_count: 0,
        selected: !same_title && (high_confidence || dir_signal),
    });
}

fn scan_known_standalone_games(
    existing_exes: &HashSet<String>,
    existing_titles: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<PcScanCandidate>,
) {
    // 1. osu! & osu!lazer
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let l = PathBuf::from(&local);
        let osu = l.join("osu!").join("osu!.exe");
        push_candidate(
            "osu!",
            &osu,
            "",
            "osu!",
            true,
            existing_exes,
            existing_titles,
            seen_exes,
            out,
        );
        let lazer = l.join("osulazer").join("current").join("osu!.exe");
        push_candidate(
            "osu!lazer",
            &lazer,
            "",
            "osu!lazer",
            true,
            existing_exes,
            existing_titles,
            seen_exes,
            out,
        );
    }

    // 2. HoYoPlay / miHoYo registry & common install folders (Genshin Impact, Honkai: Star Rail, ZZZ, HI3)
    let hoyo_games = [
        ("Genshin Impact", &["Genshin Impact game\\GenshinImpact.exe", "GenshinImpact.exe"][..]),
        ("Honkai: Star Rail", &["StarRail.exe", "Games\\Star Rail\\StarRail.exe"][..]),
        ("Zenless Zone Zero", &["ZenlessZoneZero.exe", "Games\\ZenlessZoneZero\\ZenlessZoneZero.exe"][..]),
        ("Honkai Impact 3rd", &["BH3.exe"][..]),
    ];
    for root in [
        r"C:\Program Files\HoYoPlay\games",
        r"C:\Program Files\Genshin Impact",
        r"C:\Program Files\Star Rail",
        r"D:\Games",
        r"C:\Games",
        r"D:\HoYoPlay\games",
    ] {
        let base = Path::new(root);
        if !base.is_dir() {
            continue;
        }
        for (title, rels) in &hoyo_games {
            for rel in *rels {
                let p = base.join(rel);
                if p.is_file() {
                    push_candidate(
                        title,
                        &p,
                        "",
                        "HoYoPlay",
                        true,
                        existing_exes,
                        existing_titles,
                        seen_exes,
                        out,
                    );
                }
                if let Ok(entries) = fs::read_dir(base) {
                    for e in entries.flatten() {
                        let sub_p = e.path().join(rel);
                        if sub_p.is_file() {
                            push_candidate(
                                title,
                                &sub_p,
                                "",
                                "HoYoPlay",
                                true,
                                existing_exes,
                                existing_titles,
                                seen_exes,
                                out,
                            );
                        }
                    }
                }
            }
        }
    }

    // Check HoYoPlay local uninstall / Cognosphere keys
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for sub in [r"Software\Cognosphere\HYP", r"Software\miHoYo\HYP"] {
        if let Ok(key) = hkcu.open_subkey(sub) {
            if let Ok(path_str) = key.get_value::<String, _>("InstallPath") {
                let games_dir = Path::new(&path_str).join("games");
                if games_dir.is_dir() {
                    if let Ok(entries) = fs::read_dir(games_dir) {
                        for e in entries.flatten() {
                            for (title, rels) in &hoyo_games {
                                for rel in *rels {
                                    let p = e.path().join(rel);
                                    push_candidate(
                                        title,
                                        &p,
                                        "",
                                        "HoYoPlay",
                                        true,
                                        existing_exes,
                                        existing_titles,
                                        seen_exes,
                                        out,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Riot Client (Valorant, League of Legends)
    let riot_json = Path::new(r"C:\ProgramData\Riot Games\RiotClientInstalls.json");
    if let Ok(raw) = fs::read_to_string(riot_json) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            let client_exe = v
                .get("rc_live")
                .or_else(|| v.get("rc_default"))
                .and_then(|x| x.as_str())
                .map(PathBuf::from);
            if let Some(rc) = client_exe.filter(|p| p.is_file()) {
                for (folder_hint, title, launch_id) in [
                    (r"C:\Riot Games\VALORANT", "VALORANT", "valorant"),
                    (r"C:\Riot Games\League of Legends", "League of Legends", "league_of_legends"),
                ] {
                    if Path::new(folder_hint).is_dir() {
                        push_candidate(
                            title,
                            &rc,
                            &format!("--launch-product={launch_id} --launch-patchline=live"),
                            "Riot Client",
                            true,
                            existing_exes,
                            existing_titles,
                            seen_exes,
                            out,
                        );
                    }
                }
            }
        }
    }

    // 4. Minecraft Launcher & Roblox
    let mc = Path::new(r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe");
    push_candidate(
        "Minecraft",
        mc,
        "",
        "Minecraft",
        true,
        existing_exes,
        existing_titles,
        seen_exes,
        out,
    );
}

fn scan_lnk_folders(
    existing_exes: &HashSet<String>,
    existing_titles: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<PcScanCandidate>,
) {
    let mut folders = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        folders.push((
            PathBuf::from(pd)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
            "Start Menu",
        ));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        folders.push((
            PathBuf::from(ad)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
            "Start Menu",
        ));
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        folders.push((PathBuf::from(up).join("Desktop"), "Desktop"));
    }

    fn walk_lnk(dir: &Path, depth: u8, out_paths: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                {
                    out_paths.push(p);
                }
            } else if p.is_dir() && depth < 3 {
                walk_lnk(&p, depth + 1, out_paths);
            }
        }
    }

    for (folder, label) in folders {
        if !folder.is_dir() {
            continue;
        }
        let mut lnks = Vec::new();
        walk_lnk(&folder, 0, &mut lnks);
        for lnk in lnks {
            let title = lnk
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if let Ok(bytes) = fs::read(&lnk) {
                if let Some(target) = parse_lnk_target_bytes(&bytes) {
                    push_candidate(
                        &title,
                        &target,
                        "",
                        label,
                        false,
                        existing_exes,
                        existing_titles,
                        seen_exes,
                        out,
                    );
                }
            }
        }
    }
}

fn scan_uninstall_registry(
    existing_exes: &HashSet<String>,
    existing_titles: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<PcScanCandidate>,
) {
    let roots = [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    for (hive, sub) in roots {
        let Ok(uninstall) = RegKey::predef(hive).open_subkey(sub) else {
            continue;
        };
        for name in uninstall.enum_keys().flatten() {
            let Ok(app) = uninstall.open_subkey(name) else {
                continue;
            };
            let Ok(title) = app.get_value::<String, _>("DisplayName") else {
                continue;
            };
            let raw_icon = app
                .get_value::<String, _>("DisplayIcon")
                .unwrap_or_default();
            let exe_str = raw_icon
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches('"')
                .to_string();
            if exe_str.is_empty() {
                continue;
            }
            let publisher = app
                .get_value::<String, _>("Publisher")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let high_conf = publisher.contains("blizzard")
                || publisher.contains("cognosphere")
                || publisher.contains("hoyoverse")
                || publisher.contains("riot games")
                || publisher.contains("ppy")
                || publisher.contains("rockstar");
            push_candidate(
                &title,
                Path::new(&exe_str),
                "",
                "Windows Apps",
                high_conf,
                existing_exes,
                existing_titles,
                seen_exes,
                out,
            );
        }
    }
}

fn scan_steam_non_steam_shortcuts(
    cfg: &AppConfig,
    existing_exes: &HashSet<String>,
    existing_titles: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<PcScanCandidate>,
) {
    let Some(steam_root) = steam::resolve_steam_path(&cfg.steam) else {
        return;
    };
    let userdata = steam_root.join("userdata");
    let Ok(users) = fs::read_dir(userdata) else {
        return;
    };
    for u in users.flatten() {
        let vdf = u.path().join("config").join("shortcuts.vdf");
        let Ok(bytes) = fs::read(vdf) else {
            continue;
        };
        for (name, exe, args) in parse_binary_shortcuts_vdf(&bytes) {
            let clean_exe = exe.trim().trim_matches('"').to_string();
            push_candidate(
                &name,
                Path::new(&clean_exe),
                &args,
                "Steam Shortcut",
                true,
                existing_exes,
                existing_titles,
                seen_exes,
                out,
            );
        }
    }
}

/// Extract `(AppName, Exe, LaunchOptions)` tuples from Steam's binary `shortcuts.vdf`.
pub fn parse_binary_shortcuts_vdf(data: &[u8]) -> Vec<(String, String, String)> {
    let mut results = Vec::new();
    let lower: Vec<u8> = data.iter().map(|b| b.to_ascii_lowercase()).collect();

    fn find_str_field(data: &[u8], lower: &[u8], start: usize, end: usize, key: &[u8]) -> String {
        let mut pat = Vec::with_capacity(key.len() + 2);
        pat.push(0x01);
        pat.extend_from_slice(key);
        pat.push(0x00);
        if end <= start || start + pat.len() > lower.len() {
            return String::new();
        }
        let hay = &lower[start..end];
        if let Some(rel) = hay.windows(pat.len()).position(|w| w == pat.as_slice()) {
            let val_start = start + rel + pat.len();
            let val_slice = &data[val_start..end];
            let z = val_slice
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(val_slice.len());
            return String::from_utf8_lossy(&val_slice[..z]).to_string();
        }
        String::new()
    }

    // Find every `\x01appname\0` occurrence and read until the next appname or +512 bytes
    let marker = b"\x01appname\0";
    let mut positions = Vec::new();
    let mut pos = 0usize;
    while pos + marker.len() <= lower.len() {
        if let Some(rel) = lower[pos..].windows(marker.len()).position(|w| w == marker) {
            positions.push(pos + rel);
            pos = pos + rel + marker.len();
        } else {
            break;
        }
    }

    for (idx, &start) in positions.iter().enumerate() {
        let end = positions
            .get(idx + 1)
            .copied()
            .unwrap_or(data.len())
            .min(start + 2048);
        let name = find_str_field(data, &lower, start, end, b"appname");
        let exe = find_str_field(data, &lower, start, end, b"exe");
        let opts = find_str_field(data, &lower, start, end, b"launchoptions");
        if !name.trim().is_empty() && !exe.trim().is_empty() {
            results.push((name, exe, opts));
        }
    }
    results
}

/// Scan the user's PC (Start Menu, Desktop, Registry, Known Launchers, Steam shortcuts)
/// for standalone games (osu!, Genshin Impact, Valorant...) and installed emulators.
pub fn scan_pc_for_games_and_emulators(
    cfg: &AppConfig,
    existing_games: &[Game],
) -> Vec<PcScanCandidate> {
    let mut existing_exes = HashSet::new();
    let mut existing_titles = HashSet::new();

    for g in existing_games {
        existing_titles.insert(normalize_title_key(&g.title));
        if let Some(exe) = &g.exe_path {
            existing_exes.insert(normalize_exe_key(Path::new(exe)));
        }
    }
    for cg in &cfg.custom_games {
        existing_titles.insert(normalize_title_key(&cg.title));
        existing_exes.insert(normalize_exe_key(Path::new(&cg.exe)));
    }
    for ce in &cfg.emulators.custom_emulators {
        existing_exes.insert(normalize_exe_key(Path::new(&ce.exe_path)));
    }

    let mut seen_exes = HashSet::new();
    let mut out = Vec::new();

    scan_known_standalone_games(&existing_exes, &existing_titles, &mut seen_exes, &mut out);
    scan_steam_non_steam_shortcuts(cfg, &existing_exes, &existing_titles, &mut seen_exes, &mut out);
    scan_lnk_folders(&existing_exes, &existing_titles, &mut seen_exes, &mut out);
    scan_uninstall_registry(&existing_exes, &existing_titles, &mut seen_exes, &mut out);

    // Emulators first, then standalone games sorted alphabetically
    out.sort_by(|a, b| {
        let a_emu = matches!(a.kind, PcScanKind::Emulator { .. });
        let b_emu = matches!(b.kind, PcScanKind::Emulator { .. });
        b_emu
            .cmp(&a_emu)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    out
}

#[cfg(test)]
pub(crate) fn fixture_candidate(path:&Path, args:&str)->Vec<PcScanCandidate>{
    let mut out=Vec::new();
    let mut seen=HashSet::new();
    for _ in 0..2 {
        push_candidate("Orbit Fixture",path,args,"Start Menu",true,&HashSet::new(),&HashSet::new(),&mut seen,&mut out);
    }
    out
}
