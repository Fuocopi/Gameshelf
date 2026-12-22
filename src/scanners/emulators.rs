use crate::model::{
    CustomEmulatorConfig, DetectedEmulator, EmulatorSettings, Game, GameInfo, GameSource,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub struct EmuProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub short_code: &'static str,
    pub exe_names: &'static [&'static str],
    pub rom_exts: &'static [&'static str],
    pub args_template: &'static str,
}

pub const PROFILES: &[EmuProfile] = &[
    EmuProfile {
        id: "sw",
        name: "Switch",
        short_code: "NSW",
        exe_names: &[
            "eden.exe",
            "ryujinx.exe",
            "yuzu.exe",
            "suyu.exe",
            "citron.exe",
            "torzu.exe",
            "sudachi.exe",
        ],
        rom_exts: &["nsp", "xci", "nca", "nro"],
        args_template: "-f -g \"{rom}\"",
    },
    EmuProfile {
        id: "wiiu",
        name: "Wii U",
        short_code: "WIIU",
        exe_names: &["cemu.exe"],
        rom_exts: &["wua", "wux", "wud", "rpx"],
        args_template: "-f -g \"{rom}\"",
    },
    EmuProfile {
        id: "gc",
        name: "GameCube / Wii",
        short_code: "GC",
        exe_names: &["dolphin.exe"],
        rom_exts: &["iso", "rvz", "gcz", "wbfs", "ciso", "wad"],
        args_template: "-b -e \"{rom}\"",
    },
    EmuProfile {
        id: "ps1",
        name: "PS1",
        short_code: "PS1",
        exe_names: &[
            "duckstation-qt-x64-releaseltcg.exe",
            "duckstation-qt.exe",
            "duckstation-nogui-x64-releaseltcg.exe",
            "duckstation.exe",
        ],
        rom_exts: &["chd", "cue", "m3u", "m3u8", "pbp", "bin", "iso"],
        args_template: "-fullscreen -- \"{rom}\"",
    },
    EmuProfile {
        id: "ps2",
        name: "PS2",
        short_code: "PS2",
        exe_names: &["pcsx2-qt.exe", "pcsx2-qtx64.exe", "pcsx2.exe"],
        rom_exts: &["iso", "chd", "cso", "gz", "bin"],
        args_template: "-fullscreen -nogui -batch -- \"{rom}\"",
    },
    EmuProfile {
        id: "ps3",
        name: "PS3",
        short_code: "PS3",
        exe_names: &["rpcs3.exe"],
        rom_exts: &["bin", "iso"],
        args_template: "--no-gui \"{rom}\"",
    },
    EmuProfile {
        id: "psp",
        name: "PSP",
        short_code: "PSP",
        exe_names: &["ppssppwindows64.exe", "ppssppwindows.exe"],
        rom_exts: &["iso", "cso", "chd", "pbp"],
        args_template: "--fullscreen \"{rom}\"",
    },
    EmuProfile {
        id: "n3ds",
        name: "3DS",
        short_code: "3DS",
        exe_names: &["azahar.exe", "citra-qt.exe", "lime3ds.exe", "mandarine.exe"],
        rom_exts: &["3ds", "cci", "cia", "cxi"],
        args_template: "-f \"{rom}\"",
    },
    EmuProfile {
        id: "nds",
        name: "Nintendo DS",
        short_code: "NDS",
        exe_names: &["melonds.exe", "desmume.exe", "desmume_x64.exe"],
        rom_exts: &["nds", "dsi", "zip"],
        args_template: "\"{rom}\"",
    },
    EmuProfile {
        id: "gba",
        name: "GBA / GB",
        short_code: "GBA",
        exe_names: &["mgba.exe", "visualboyadvance-m.exe", "vbam.exe"],
        rom_exts: &["gba", "gbc", "gb", "zip"],
        args_template: "-f \"{rom}\"",
    },
    EmuProfile {
        id: "n64",
        name: "Nintendo 64",
        short_code: "N64",
        exe_names: &["rmg.exe", "simple64.exe", "project64.exe"],
        rom_exts: &["z64", "n64", "v64", "zip"],
        args_template: "\"{rom}\"",
    },
    EmuProfile {
        id: "snes",
        name: "SNES",
        short_code: "SNES",
        exe_names: &["snes9x-x64.exe", "snes9x.exe", "bsnes.exe", "ares.exe"],
        rom_exts: &["sfc", "smc", "fig", "zip"],
        args_template: "-fullscreen \"{rom}\"",
    },
    EmuProfile {
        id: "nes",
        name: "NES",
        short_code: "NES",
        exe_names: &["mesen.exe", "fceux.exe", "fceux64.exe"],
        rom_exts: &["nes", "unf", "fds", "zip"],
        args_template: "\"{rom}\"",
    },
    EmuProfile {
        id: "dc",
        name: "Dreamcast",
        short_code: "DC",
        exe_names: &["flycast.exe", "redream.exe"],
        rom_exts: &["chd", "cdi", "gdi", "cue"],
        args_template: "\"{rom}\"",
    },
    EmuProfile {
        id: "vita",
        name: "PS Vita",
        short_code: "VITA",
        exe_names: &["vita3k.exe"],
        rom_exts: &["vpk", "zip"],
        args_template: "--fullscreen \"{rom}\"",
    },
    EmuProfile {
        id: "x360",
        name: "Xbox 360",
        short_code: "X360",
        exe_names: &["xenia.exe", "xenia_canary.exe"],
        rom_exts: &["iso", "xex", "zar"],
        args_template: "--fullscreen \"{rom}\"",
    },
];

pub const ALL_CONSOLE_SHELVES: &[(&str, &str)] = &[
    ("sw", "Switch"),
    ("wiiu", "Wii U"),
    ("gc", "GameCube / Wii"),
    ("ps1", "PS1"),
    ("ps2", "PS2"),
    ("ps3", "PS3"),
    ("psp", "PSP"),
    ("n3ds", "3DS"),
    ("nds", "Nintendo DS"),
    ("gba", "GBA / GB"),
    ("n64", "Nintendo 64"),
    ("snes", "SNES"),
    ("nes", "NES"),
    ("dc", "Dreamcast"),
    ("vita", "PS Vita"),
    ("x360", "Xbox 360"),
];

pub fn console_display_name(console_id: &str) -> &'static str {
    ALL_CONSOLE_SHELVES
        .iter()
        .find(|(id, _)| *id == console_id)
        .map(|(_, name)| *name)
        .unwrap_or("PC")
}

pub fn console_short_code(console_id: &str) -> &'static str {
    PROFILES
        .iter()
        .find(|p| p.id == console_id)
        .map(|p| p.short_code)
        .unwrap_or(match console_id {
            "sw" => "NSW",
            "pc" => "PC",
            _ => "EMU",
        })
}

#[derive(Debug, Clone)]
pub struct RecognizedEmulator {
    pub emulator_name: String,
    pub console_id: String,
    pub console_name: String,
    pub args_template: String,
    pub rom_exts: Vec<String>,
    pub discovered_rom_dirs: Vec<String>,
}

/// Automatically recognize an emulator executable (e.g. Eden, Ryujinx, Yuzu, Dolphin, PCSX2,
/// RPCS3, Cemu, DuckStation, Azahar, RetroArch...) and search its configs & nearby folders for ROMs.
pub fn recognize_emulator_exe(exe_path: &Path) -> Option<RecognizedEmulator> {
    let fname = exe_path.file_name()?.to_str()?.to_ascii_lowercase();
    if fname == "retroarch.exe" {
        let mut rom_dirs = discover_retroarch_rom_dirs(exe_path);
        dedup_existing_dirs(&mut rom_dirs);
        return Some(RecognizedEmulator {
            emulator_name: "RetroArch".to_string(),
            console_id: "gba".to_string(),
            console_name: "Multi-Console (RetroArch)".to_string(),
            args_template: "-f \"{rom}\"".to_string(),
            rom_exts: vec![
                "gba".into(),
                "gbc".into(),
                "gb".into(),
                "nes".into(),
                "sfc".into(),
                "smc".into(),
                "z64".into(),
                "n64".into(),
                "nds".into(),
                "chd".into(),
                "cue".into(),
                "iso".into(),
                "zip".into(),
            ],
            discovered_rom_dirs: rom_dirs,
        });
    }

    let prof = PROFILES
        .iter()
        .find(|p| p.exe_names.iter().any(|e| *e == fname))
        .or_else(|| {
            // Substring match for nightly/fork exe names like `eden-1.0.exe`, `ryujinx-ava.exe`, `pcsx2-v2.exe`
            PROFILES.iter().find(|p| {
                p.exe_names.iter().any(|e| {
                    let stem = e.trim_end_matches(".exe");
                    stem.len() >= 4 && fname.starts_with(stem)
                })
            })
        })?;

    let emu_name = match fname.as_str() {
        s if s.starts_with("eden") => "Eden",
        s if s.starts_with("ryujinx") => "Ryujinx",
        s if s.starts_with("yuzu") => "Yuzu",
        s if s.starts_with("suyu") => "Suyu",
        s if s.starts_with("citron") => "Citron",
        s if s.starts_with("sudachi") => "Sudachi",
        s if s.starts_with("torzu") => "Torzu",
        s if s.starts_with("cemu") => "Cemu",
        s if s.starts_with("dolphin") => "Dolphin",
        s if s.starts_with("pcsx2") => "PCSX2",
        s if s.starts_with("duckstation") => "DuckStation",
        s if s.starts_with("rpcs3") => "RPCS3",
        s if s.starts_with("ppsspp") => "PPSSPP",
        s if s.starts_with("azahar") => "Azahar",
        s if s.starts_with("citra") => "Citra",
        s if s.starts_with("lime3ds") => "Lime3DS",
        s if s.starts_with("melonds") => "melonDS",
        s if s.starts_with("desmume") => "DeSmuME",
        s if s.starts_with("mgba") => "mGBA",
        s if s.starts_with("rmg") => "RMG",
        s if s.starts_with("simple64") => "simple64",
        s if s.starts_with("project64") => "Project64",
        s if s.starts_with("snes9x") => "Snes9x",
        s if s.starts_with("bsnes") => "bsnes",
        s if s.starts_with("mesen") => "Mesen",
        s if s.starts_with("fceux") => "FCEUX",
        s if s.starts_with("flycast") => "Flycast",
        s if s.starts_with("redream") => "Redream",
        s if s.starts_with("vita3k") => "Vita3K",
        s if s.starts_with("xenia") => "Xenia",
        _ => prof.name,
    };

    let args_template = if fname.starts_with("ryujinx") {
        "\"{rom}\"".to_string()
    } else {
        prof.args_template.to_string()
    };

    let mut rom_dirs = discover_rom_dirs_for_emulator(prof.id, exe_path);
    dedup_existing_dirs(&mut rom_dirs);

    Some(RecognizedEmulator {
        emulator_name: format!("{emu_name} ({})", prof.name),
        console_id: prof.id.to_string(),
        console_name: prof.name.to_string(),
        args_template,
        rom_exts: prof.rom_exts.iter().map(|s| (*s).to_string()).collect(),
        discovered_rom_dirs: rom_dirs,
    })
}

fn dedup_existing_dirs(dirs: &mut Vec<String>) {
    let mut seen = HashSet::new();
    dirs.retain(|d| {
        let p = Path::new(d);
        if !p.is_dir() {
            return false;
        }
        let norm = fs::canonicalize(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .to_string_lossy()
            .to_ascii_lowercase();
        seen.insert(norm)
    });
}

fn collect_config_candidates(exe_path: &Path, sub_names: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(parent) = exe_path.parent() {
        for sub in ["user", "portable", "config", "User", "Config", ""] {
            let base = if sub.is_empty() {
                parent.to_path_buf()
            } else {
                parent.join(sub)
            };
            for f in sub_names {
                out.push(base.join(f));
            }
        }
    }
    for env_key in ["APPDATA", "LOCALAPPDATA", "USERPROFILE"] {
        if let Ok(val) = std::env::var(env_key) {
            let base = PathBuf::from(val);
            for f in sub_names {
                out.push(base.join(f));
                if env_key == "USERPROFILE" {
                    out.push(base.join("Documents").join(f));
                }
            }
        }
    }
    out
}

pub fn discover_rom_dirs_for_emulator(console_id: &str, exe_path: &Path) -> Vec<String> {
    let mut dirs = Vec::new();

    // Only consult emulator-configured locations and explicit user paths.
    match console_id {
        "sw" => {
            // Ryujinx Config.json
            for cfg in collect_config_candidates(exe_path, &["Config.json", "Ryujinx\\Config.json"])
            {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(arr) = json.get("game_dirs").and_then(|v| v.as_array()) {
                            for item in arr {
                                if let Some(s) = item.as_str() {
                                    dirs.push(s.to_string());
                                }
                            }
                        }
                    }
                }
            }
            // Yuzu / Eden / Suyu / Citron / Sudachi qt-config.ini
            let ini_candidates = collect_config_candidates(
                exe_path,
                &[
                    "config\\qt-config.ini",
                    "qt-config.ini",
                    "eden\\config\\qt-config.ini",
                    "yuzu\\config\\qt-config.ini",
                    "suyu\\config\\qt-config.ini",
                    "citron\\config\\qt-config.ini",
                    "sudachi\\config\\qt-config.ini",
                ],
            );
            for cfg in ini_candidates {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    parse_qt_ini_game_dirs(&raw, &mut dirs);
                }
            }
        }
        "n3ds" => {
            let ini_candidates = collect_config_candidates(
                exe_path,
                &[
                    "config\\qt-config.ini",
                    "qt-config.ini",
                    "Azahar\\config\\qt-config.ini",
                    "Citra\\config\\qt-config.ini",
                    "Lime3DS\\config\\qt-config.ini",
                ],
            );
            for cfg in ini_candidates {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    parse_qt_ini_game_dirs(&raw, &mut dirs);
                }
            }
        }
        "gc" => {
            for cfg in collect_config_candidates(
                exe_path,
                &[
                    "Config\\Dolphin.ini",
                    "Dolphin.ini",
                    "Dolphin Emulator\\Config\\Dolphin.ini",
                ],
            ) {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    parse_dolphin_ini_paths(&raw, &mut dirs);
                }
            }
        }
        "ps2" => {
            for cfg in collect_config_candidates(
                exe_path,
                &["inis\\PCSX2.ini", "PCSX2.ini", "PCSX2\\inis\\PCSX2.ini"],
            ) {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    parse_ini_key_paths(&raw, &["RecursivePaths", "Paths"], &mut dirs);
                }
            }
        }
        "ps1" => {
            for cfg in collect_config_candidates(
                exe_path,
                &["settings.ini", "DuckStation\\settings.ini"],
            ) {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    parse_ini_key_paths(&raw, &["RecursivePaths", "Paths"], &mut dirs);
                }
            }
        }
        "wiiu" => {
            for cfg in collect_config_candidates(exe_path, &["settings.xml", "Cemu\\settings.xml"])
            {
                if let Ok(raw) = fs::read_to_string(&cfg) {
                    parse_cemu_settings_xml(&raw, &mut dirs);
                }
            }
        }
        "ps3" => {
            if let Some(parent) = exe_path.parent() {
                let hdd = parent.join("dev_hdd0").join("game");
                if hdd.is_dir() {
                    dirs.push(hdd.to_string_lossy().to_string());
                }
            }
        }
        _ => {}
    }

    dedup_existing_dirs(&mut dirs);
    dirs
}

fn discover_retroarch_rom_dirs(exe_path: &Path) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut roots = Vec::new();
    if let Some(p) = exe_path.parent() {
        roots.push(p.join("playlists"));
        if let Some(downloads) = Some(p.join("downloads")) {
            if downloads.is_dir() {
                dirs.push(downloads.to_string_lossy().to_string());
            }
        }
    }
    if let Ok(app) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(app).join("RetroArch").join("playlists"));
    }
    for pl_dir in roots {
        let Ok(entries) = fs::read_dir(pl_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("lpl") {
                if let Ok(raw) = fs::read_to_string(&p) {
                    for (_, rom_path) in parse_retroarch_lpl_items(&raw) {
                        if let Some(parent) = Path::new(&rom_path).parent() {
                            dirs.push(parent.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
    }
    dedup_existing_dirs(&mut dirs);
    dirs
}

pub fn parse_qt_ini_game_dirs(raw: &str, out: &mut Vec<String>) {
    for line in raw.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if (lower.starts_with("paths\\gamedirs\\") || lower.starts_with("gamedirs\\"))
            && lower.contains("\\path=")
        {
            if let Some((_, val)) = trimmed.split_once('=') {
                let cleaned = val.trim().trim_matches('"').replace("\\\\", "\\");
                if !cleaned.is_empty() && !cleaned.eq_ignore_ascii_case("sdmc") {
                    out.push(cleaned);
                }
            }
        }
    }
}

pub fn parse_dolphin_ini_paths(raw: &str, out: &mut Vec<String>) {
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            let k_low = k.trim().to_ascii_lowercase();
            if k_low.starts_with("isopath") && k_low != "isopaths" {
                let p = v.trim().trim_matches('"').to_string();
                if !p.is_empty() {
                    out.push(p);
                }
            }
        }
    }
}

pub fn parse_ini_key_paths(raw: &str, keys: &[&str], out: &mut Vec<String>) {
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            let k_trim = k.trim();
            if keys.iter().any(|want| k_trim.eq_ignore_ascii_case(want)) {
                for seg in v.split(',') {
                    let p = seg.trim().trim_matches('"').to_string();
                    if !p.is_empty() {
                        out.push(p);
                    }
                }
            }
        }
    }
}

pub fn parse_cemu_settings_xml(raw: &str, out: &mut Vec<String>) {
    let mut cursor = raw;
    while let Some(start) = cursor.find("<Entry>") {
        let rest = &cursor[start + 7..];
        if let Some(end) = rest.find("</Entry>") {
            let entry = rest[..end].trim();
            if entry.contains(':') || entry.starts_with('\\') || entry.starts_with('/') {
                out.push(entry.to_string());
            }
            cursor = &rest[end + 8..];
        } else {
            break;
        }
    }
}

pub fn parse_retroarch_lpl_items(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return out;
    };
    let Some(items) = val.get("items").and_then(|v| v.as_array()) else {
        return out;
    };
    for it in items {
        let Some(path) = it.get("path").and_then(|v| v.as_str()) else {
            continue;
        };
        let label = it
            .get("label")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                Path::new(path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("ROM")
                    .to_string()
            });
        out.push((label, path.to_string()));
    }
    out
}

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
    for sub in [
        r"C:\Emulators",
        r"C:\Games",
        r"C:\ROMs",
        r"D:\Emulators",
        r"D:\Games",
        r"D:\ROMs",
        r"E:\Emulators",
        r"E:\Games",
        r"E:\ROMs",
    ] {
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

fn linked_entry(entry:&fs::DirEntry)->bool{
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        entry.metadata().map_or(true,|m| m.file_attributes() & 0x400 != 0)
    }
    #[cfg(not(windows))] {
        entry.file_type().map_or(true,|t|t.is_symlink())
    }
}

fn find_exe_in_dir(dir: &Path, exe_names: &[&str], depth: u8) -> Option<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        if linked_entry(&entry){continue}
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

pub fn should_skip_rom_file(path: &Path, console_id: &str, referenced_track: bool) -> bool {
    let fname_low = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let ext_low = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Skip cue-paired raw .bin tracks
    if ext_low == "bin" && referenced_track && fname_low != "eboot.bin" {
        return true;
    }

    // Switch updates / DLC shouldn't show up as separate game cards
    if matches!(console_id,"sw"|"pc") {
        if fname_low.contains("[upd]") || fname_low.contains("[update]") || fname_low.contains("(update)")
            || fname_low.contains("[dlc]")
            || fname_low.contains("(upd)")
            || fname_low.contains("(dlc)")
            || fname_low.contains(" update ")
            || fname_low.contains(" dlc ")
        {
            return true;
        }
        if matches!(ext_low.as_str(), "nsp" | "xci") {
            if let Ok(meta) = fs::metadata(path) {
                if meta.len() > 0 && meta.len() < 4 * 1024 * 1024 {
                    return true;
                }
            }
        }
    }

    // Skip common BIOS files
    if fname_low.starts_with("scph") || fname_low.starts_with("bios") {
        return true;
    }

    false
}

pub fn scan_roms_in_dir_recursive(
    dir: &Path,
    exts: &[&str],
    console_id: &str,
    depth: u8,
    out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    let mut subdirs = Vec::new();

    for entry in entries.flatten() {
        if linked_entry(&entry){continue}
        let p = entry.path();
        if p.is_file() {
            files.push(p);
        } else if p.is_dir() && depth < 3 {
            subdirs.push(p);
        }
    }

    for p in files {
        let fname_low = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if console_id == "ps3" && fname_low == "eboot.bin" {
            out.push(p);
            continue;
        }
        if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if exts.iter().any(|x| x.eq_ignore_ascii_case(ext))
                && !should_skip_rom_file(&p, console_id, false)
            {
                out.push(p);
            }
        }
    }

    for sub in subdirs {
        scan_roms_in_dir_recursive(&sub, exts, console_id, depth + 1, out);
    }
}

pub fn scan_roms_across_dirs(
    dirs: &[String],
    exts: &[String],
    console_id: &str,
) -> Vec<PathBuf> {
    let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
    let mut raw = Vec::new();
    for d in dirs {
        let p = Path::new(d);
        if p.is_dir() {
            scan_roms_in_dir_recursive(p, &ext_refs, console_id, 0, &mut raw);
        } else if p.is_file() && p.extension().and_then(|e|e.to_str()).is_some_and(|ext| ext_refs.iter().any(|e|e.eq_ignore_ascii_case(ext))) && !should_skip_rom_file(p,console_id,false){
            raw.push(p.to_owned());
        }
    }
    let mut seen = HashSet::new();
    raw.sort();
    raw.retain(|p| {
        let key = fs::canonicalize(p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .to_ascii_lowercase();
        seen.insert(key)
    });
    discs::group(&mut raw);
    raw
}

mod discs;
pub(crate) use discs::missing_rom;
fn rom_display_title(rom: &Path, console_id: &str) -> String {
    if console_id == "ps3"
        && rom
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("EBOOT.BIN"))
    {
        // .../GameTitle/USRDIR/EBOOT.BIN -> GameTitle
        if let Some(game_dir) = rom.parent().and_then(|p| p.parent()) {
            if let Some(name) = game_dir.file_name().and_then(|s| s.to_str()) {
                return clean_rom_title(name);
            }
        }
    }
    let raw_stem = rom
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ROM");
    clean_rom_title(raw_stem)
}

fn build_game_from_rom(
    rom: &Path,
    exe_path: &Path,
    console_id: &str,
    args_template: &str,
) -> Game {
    let title = rom_display_title(rom, console_id);
    let slug: String = title
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let game_id = format!("emu-{console_id}-{slug}");
    let cover_path = find_cached_emulator_cover(&game_id);
    let quoted=format!("\"{}\"",rom.display());
    let args=args_template.replace("\"{rom}\"","{rom}").replace("{rom}",&quoted);
    Game {
        id: game_id,
        appid: None,
        title,
        source: GameSource::Emulator,
        shelf_id: console_id.to_string(),
        installed: true,
        exe_path: Some(exe_path.to_string_lossy().to_string()),
        launch_args: Some(args),
        install_dir: rom.parent().map(|p| p.to_string_lossy().to_string()),
        size_bytes: fs::metadata(rom).map(|m| m.len()).unwrap_or(0),
        steam_minutes: 0,
        last_played: 0,
        cover_path,
        cover_url: None,
        hero_path: None,
        hero_url: None,
        info: GameInfo::default(),
    }
}

pub fn custom_emulator_from_recognized(
    exe_path: &Path,
    rec: RecognizedEmulator,
    extra_rom_dir: Option<String>,
) -> CustomEmulatorConfig {
    let mut rom_dirs = rec.discovered_rom_dirs;
    if let Some(dir) = extra_rom_dir {
        if !dir.trim().is_empty() && !rom_dirs.contains(&dir) {
            rom_dirs.insert(0, dir);
        }
    }
    let id_slug: String = rec
        .emulator_name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    CustomEmulatorConfig {
        id: format!("custemu-{}-{id_slug}-{}", rec.console_id,super::path_tag(&exe_path.to_string_lossy().to_ascii_lowercase())),
        name: rec.emulator_name,
        console_id: rec.console_id,
        exe_path: exe_path.to_string_lossy().to_string(),
        rom_dirs,
        args_template: rec.args_template,
        rom_exts: rec.rom_exts,
    }
}

fn profile_key(console:&str,exe:&str,args:&str)->String{
    format!("{}\0{}\0{}",console,exe.to_ascii_lowercase(),args)
}

fn emulator_game_key(game:&Game)->String{
    profile_key(&game.shelf_id,game.exe_path.as_deref().unwrap_or_default(),game.launch_args.as_deref().unwrap_or_default())
}

// Use path-based IDs for new entries. Keep the saved ID of an existing
// installation so its artwork, favorites and play history still resolve.
fn collect_emulated(game:&mut Game,seen:&mut HashSet<String>,known:&HashMap<String,String>)->bool{
    let key=emulator_game_key(game);
    if !seen.insert(key.clone()){return false}
    let id=known.get(&key).cloned().unwrap_or_else(||format!("{}-{}",game.id,super::path_tag(&key)));
    game.cover_path=find_cached_emulator_cover(&id).or_else(||game.cover_path.take());
    game.id=id;
    true
}

pub fn detect_emulators_and_games(settings: &EmulatorSettings) -> (Vec<DetectedEmulator>, Vec<Game>) {
    let mut detected = Vec::new();
    let mut games = Vec::new();
    let mut seen_game_ids = HashSet::new();
    let mut seen_console_exes=HashSet::new();
    let mut known=HashMap::new();
    let saved=crate::storage::load_known_owned();
    for entry in saved.values().filter(|e|e.source==GameSource::Emulator){
        if let (Some(console),Some(exe),Some(args))=(entry.console_id.as_deref().or_else(||entry.id.strip_prefix("emu-").and_then(|s|s.split('-').next())),entry.exe_path.as_ref(),entry.launch_args.as_ref()){
            known.insert(profile_key(console,exe,args),entry.id.clone());
        }
    }

    // 1. Always scan user-configured custom emulators & ROM folders
    for ce in &settings.custom_emulators {
        let exe = PathBuf::from(&ce.exe_path);
        if !exe.is_file() || !ce.args_template.contains("{rom}") || ce.args_template.chars().any(char::is_control) {
            continue;
        }
        let roms = scan_roms_across_dirs(&ce.rom_dirs, &ce.rom_exts, &ce.console_id);
        detected.push(DetectedEmulator {
            id: ce.console_id.clone(),
            name: ce.name.clone(),
            exe_path: ce.exe_path.clone(),
            rom_count: roms.len(),
        });
        seen_console_exes.insert((ce.console_id.clone(),ce.exe_path.to_ascii_lowercase()));
        for rom in roms {
            let mut g = build_game_from_rom(&rom, &exe, &ce.console_id, &ce.args_template);
            if collect_emulated(&mut g,&mut seen_game_ids,&known) {
                games.push(g);
            }
        }
    }

    if !settings.auto_detect {
        discs::relink(&mut games,&saved);
        return (detected, games);
    }

    // 2. Auto-detect all built-in console profiles + emulator config ROM folders
    let roots = search_roots(settings);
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

        if seen_console_exes.contains(&(prof.id.to_owned(),exe.to_string_lossy().to_ascii_lowercase())){continue}
        let mut dirs = discover_rom_dirs_for_emulator(prof.id, &exe);
        for extra in &settings.extra_dirs {
            if Path::new(extra).is_dir() && !dirs.contains(extra) {
                dirs.push(extra.clone());
            }
        }
        let exts: Vec<String> = prof.rom_exts.iter().map(|s| (*s).to_string()).collect();
        let roms = scan_roms_across_dirs(&dirs, &exts, prof.id);

        let args_tpl = if exe
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().starts_with("ryujinx"))
        {
            "\"{rom}\""
        } else {
            prof.args_template
        };

        detected.push(DetectedEmulator {
            id: prof.id.to_string(),
            name: prof.name.to_string(),
            exe_path: exe.to_string_lossy().to_string(),
            rom_count: roms.len(),
        });

        for rom in roms {
            let mut g = build_game_from_rom(&rom, &exe, prof.id, args_tpl);
            if collect_emulated(&mut g,&mut seen_game_ids,&known) {
                games.push(g);
            }
        }
    }

    discs::relink(&mut games,&saved);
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
    let cleaned = tokens
        .join(" ")
        .trim_matches(|c| c == '-' || c == ' ')
        .to_string();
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

#[test]
fn disc9_separate_rom_variants_profiles_and_rescan(){
    let root=std::env::temp_dir().join(format!("m3-rom-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut settings=EmulatorSettings{auto_detect:false,..Default::default()};
    for name in ["orbit (EU).gba","orbit (USA).gba","emu1.exe","emu2.exe","other.txt"]{
        fs::write(root.join(name),b"fixture").unwrap();
    }
    for exe in ["emu1.exe","emu2.exe"]{
        settings.custom_emulators.push(CustomEmulatorConfig{
            id:exe.into(),name:exe.into(),console_id:"gba".into(),
            exe_path:root.join(exe).display().to_string(),
            rom_dirs:vec![root.display().to_string(),root.join("orbit (USA).gba").display().to_string()],
            args_template:"-f {rom}".into(),rom_exts:vec!["gba".into()]
        });
    }
    let (_,games)=detect_emulators_and_games(&settings);
    assert_eq!(games.len(),4);
    let ids:HashSet<_>=games.iter().map(|g|g.id.clone()).collect();
    assert_eq!(ids.len(),4);
    assert!(games.iter().all(|g|g.launch_args.as_deref().unwrap().starts_with("-f \"")));
    settings.custom_emulators.reverse();
    fs::remove_file(root.join("orbit (EU).gba")).unwrap();
    let (_,remaining)=detect_emulators_and_games(&settings);
    assert_eq!(remaining.len(),2);
    assert!(remaining.iter().all(|g|ids.contains(&g.id)));
    fs::remove_file(root.join("emu1.exe")).unwrap();
    assert_eq!(detect_emulators_and_games(&settings).1.len(),1);
    assert_eq!(settings.custom_emulators.len(),2);
    assert!(should_skip_rom_file(Path::new("Orbit [Update].nsp"),"sw",false));
    for name in ["orbit (USA).gba","emu2.exe","other.txt"]{fs::remove_file(root.join(name)).unwrap();}
    fs::remove_dir(root).unwrap();
}
