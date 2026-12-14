use crate::model::{DetectedEmulator, EmulatorSettings, Game, GameInfo, GameSource};
use std::fs;
use std::path::{Path, PathBuf};

struct EmuProfile {
    id: &'static str,
    name: &'static str,
    exe_names: &'static [&'static str],
    rom_exts: &'static [&'static str],
    rom_folder_hints: &'static [&'static str],
    args_template: &'static str,
}

const PROFILES: &[EmuProfile] = &[
    EmuProfile {
        id: "sw",
        name: "Switch",
        exe_names: &["eden.exe", "ryujinx.exe", "yuzu.exe", "suyu.exe"],
        rom_exts: &["nsp", "xci"],
        rom_folder_hints: &["Switch", "Switch Games", "ROMS\\Switch"],
        args_template: "-f -g \"{rom}\"",
    },
    EmuProfile {
        id: "wiiu",
        name: "Wii U",
        exe_names: &["cemu.exe"],
        rom_exts: &["wua", "wux", "rpx"],
        rom_folder_hints: &["WiiU", "Wii U", "ROMS\\WiiU"],
        args_template: "-f -g \"{rom}\"",
    },
    EmuProfile {
        id: "gc",
        name: "GameCube / Wii",
        exe_names: &["dolphin.exe"],
        rom_exts: &["iso", "rvz", "gcz", "wbfs"],
        rom_folder_hints: &["GameCube", "Wii", "ROMS\\GameCube", "ROMS\\Wii"],
        args_template: "-b -e \"{rom}\"",
    },
    EmuProfile {
        id: "ps2",
        name: "PS2",
        exe_names: &["pcsx2-qt.exe", "pcsx2.exe"],
        rom_exts: &["iso", "chd", "cso"],
        rom_folder_hints: &["PS2", "ROMS\\PS2"],
        args_template: "-fullscreen -nogui -batch -- \"{rom}\"",
    },
    EmuProfile {
        id: "psp",
        name: "PSP",
        exe_names: &["ppssppwindows64.exe", "ppssppwindows.exe"],
        rom_exts: &["iso", "cso", "chd"],
        rom_folder_hints: &["PSP", "ROMS\\PSP"],
        args_template: "--fullscreen \"{rom}\"",
    },
    EmuProfile {
        id: "n3ds",
        name: "3DS",
        exe_names: &["azahar.exe", "citra-qt.exe", "lime3ds.exe"],
        rom_exts: &["3ds", "cci", "cia"],
        rom_folder_hints: &["3DS", "ROMS\\3DS"],
        args_template: "-f \"{rom}\"",
    },
];

fn search_roots(settings: &EmulatorSettings) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile);
        for sub in ["Desktop", "Documents", "Downloads", "Games", "Emulators", "ROMs"] {
            let d = p.join(sub);
            if d.exists() {
                roots.push(d);
            }
        }
    }
    for sub in [r"C:\Emulators", r"C:\Games", r"C:\ROMs", r"D:\Emulators", r"D:\Games", r"D:\ROMs"] {
        let d = PathBuf::from(sub);
        if d.exists() {
            roots.push(d);
        }
    }
    for extra in &settings.extra_dirs {
        let d = PathBuf::from(extra);
        if d.exists() {
            roots.push(d);
        }
    }
    roots
}

fn find_exe_in_dir(dir: &Path, exe_names: &[&str], depth: u8) -> Option<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if exe_names.iter().any(|e| e.eq_ignore_ascii_case(name)) {
                    return Some(p);
                }
            }
        } else if p.is_dir() && depth < 2 {
            subdirs.push(p);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_exe_in_dir(&sub, exe_names, depth + 1) {
            return Some(found);
        }
    }
    None
}

fn scan_roms_in_dir(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if exts.iter().any(|x| x.eq_ignore_ascii_case(ext)) {
                    out.push(p);
                }
            }
        }
    }
}

pub fn detect_emulators_and_games(settings: &EmulatorSettings) -> (Vec<DetectedEmulator>, Vec<Game>) {
    if !settings.auto_detect {
        return (Vec::new(), Vec::new());
    }
    let roots = search_roots(settings);
    let mut detected = Vec::new();
    let mut games = Vec::new();

    for prof in PROFILES {
        let mut found_exe: Option<PathBuf> = None;
        for r in &roots {
            if let Some(exe) = find_exe_in_dir(r, prof.exe_names, 0) {
                found_exe = Some(exe);
                break;
            }
        }
        let Some(exe) = found_exe else {
            continue;
        };

        let mut roms = Vec::new();
        for r in &roots {
            for hint in prof.rom_folder_hints {
                let candidate = r.join(hint);
                if candidate.is_dir() {
                    scan_roms_in_dir(&candidate, prof.rom_exts, &mut roms);
                }
            }
        }
        if let Some(exe_parent) = exe.parent() {
            for sub in ["games", "roms"] {
                let candidate = exe_parent.join(sub);
                if candidate.is_dir() {
                    scan_roms_in_dir(&candidate, prof.rom_exts, &mut roms);
                }
            }
        }

        detected.push(DetectedEmulator {
            id: prof.id.to_string(),
            name: prof.name.to_string(),
            exe_path: exe.to_string_lossy().to_string(),
            rom_count: roms.len(),
        });

        for rom in roms {
            let raw_stem = rom
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("ROM");
            let title = clean_rom_title(raw_stem);
            let slug: String = title
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .split('-')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            let game_id = format!("emu-{}-{slug}", prof.id);
            let cover_path = find_cached_emulator_cover(&game_id);
            let args = prof
                .args_template
                .replace("{rom}", &rom.to_string_lossy());
            games.push(Game {
                id: game_id,
                appid: None,
                title,
                source: GameSource::Emulator,
                shelf_id: prof.id.to_string(),
                installed: true,
                exe_path: Some(exe.to_string_lossy().to_string()),
                launch_args: Some(args),
                install_dir: rom.parent().map(|p| p.to_string_lossy().to_string()),
                size_bytes: fs::metadata(&rom).map(|m| m.len()).unwrap_or(0),
                steam_minutes: 0,
                last_played: 0,
                cover_path,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            });
        }
    }

    (detected, games)
}

pub fn clean_rom_title(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            _ if paren_depth == 0 && bracket_depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let normalized = out.replace('_', " ");
    let mut tokens: Vec<&str> = normalized.split_whitespace().collect();
    while let Some(last) = tokens.last() {
        let low = last.to_ascii_lowercase();
        let is_ver = low.starts_with('v')
            && low.len() >= 2
            && low.as_bytes()[1].is_ascii_digit();
        let is_tag = matches!(
            low.as_str(),
            "nsp" | "xci" | "upd" | "dlc" | "usa" | "eur" | "jpn" | "rev" | "-"
        );
        if is_ver || is_tag {
            tokens.pop();
        } else {
            break;
        }
    }
    let cleaned = tokens.join(" ").trim_matches(|c| c == '-' || c == ' ').to_string();
    if cleaned.is_empty() {
        raw.trim().to_string()
    } else {
        cleaned
    }
}

fn find_cached_emulator_cover(game_id: &str) -> Option<String> {
    let dir = crate::storage::data_dir().join("pc-covers");
    for ext in ["jpg", "jpeg", "png", "webp"] {
        let p = dir.join(format!("{game_id}.{ext}"));
        if p.exists() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}
