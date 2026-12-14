use crate::model::{Achievement, AchievementSummary, Game, GameInfo, GameSource, Lang, SteamConfig};
use crate::storage;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

#[derive(Debug, Clone)]
pub enum VdfNode {
    Map(Vec<(String, VdfNode)>),
    Str(String),
}

impl VdfNode {
    pub fn as_map(&self) -> Option<&[(String, VdfNode)]> {
        match self {
            VdfNode::Map(m) => Some(m),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&VdfNode> {
        self.as_map()?
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            VdfNode::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

pub fn parse_vdf(input: &str) -> VdfNode {
    fn lex(input: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let chars: Vec<char> = input.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            if c == '{' || c == '}' {
                tokens.push(c.to_string());
                i += 1;
                continue;
            }
            if c == '"' {
                i += 1;
                let mut s = String::new();
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        match chars[i] {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            '\\' => s.push('\\'),
                            '"' => s.push('"'),
                            other => s.push(other),
                        }
                    } else {
                        s.push(chars[i]);
                    }
                    i += 1;
                }
                i += 1;
                tokens.push(s);
                continue;
            }
            let mut s = String::new();
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '{' && chars[i] != '}' {
                s.push(chars[i]);
                i += 1;
            }
            tokens.push(s);
        }
        tokens
    }

    fn parse_map(tokens: &[String], pos: &mut usize) -> Vec<(String, VdfNode)> {
        let mut entries = Vec::new();
        while *pos < tokens.len() {
            let tok = &tokens[*pos];
            if tok == "}" {
                *pos += 1;
                break;
            }
            let key = tok.clone();
            *pos += 1;
            if *pos >= tokens.len() {
                break;
            }
            if tokens[*pos] == "{" {
                *pos += 1;
                let sub = parse_map(tokens, pos);
                entries.push((key, VdfNode::Map(sub)));
            } else {
                let val = tokens[*pos].clone();
                *pos += 1;
                entries.push((key, VdfNode::Str(val)));
            }
        }
        entries
    }

    let tokens = lex(input);
    let mut pos = 0;
    VdfNode::Map(parse_map(&tokens, &mut pos))
}

pub fn resolve_steam_path(cfg: &SteamConfig) -> Option<PathBuf> {
    if !cfg.path.trim().is_empty() {
        let p = PathBuf::from(cfg.path.trim());
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
        if let Ok(p) = hkcu.get_value::<String, _>("SteamPath") {
            let pb = PathBuf::from(p.replace('/', "\\"));
            if pb.exists() {
                return Some(pb);
            }
        }
    }
    let default = PathBuf::from(r"C:\Program Files (x86)\Steam");
    if default.exists() {
        Some(default)
    } else {
        None
    }
}

pub fn steam_library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(raw) = fs::read_to_string(vdf_path) {
        let tree = parse_vdf(&raw);
        if let Some(root) = tree.get("libraryfolders").and_then(|n| n.as_map()) {
            for (_, val) in root {
                if let Some(p) = val.get_str("path") {
                    let pb = PathBuf::from(p.replace("\\\\", "\\"));
                    if pb.exists() && !libs.iter().any(|x| x.eq_ignore_ascii_case(&pb)) {
                        libs.push(pb);
                    }
                }
            }
        }
    }
    libs
}

fn is_steam_tool(appid: &str, name: &str) -> bool {
    if appid == "228980" {
        return true; // Steamworks Common Redistributables
    }
    let lower = name.to_ascii_lowercase();
    lower.contains("steamworks common")
        || lower.contains("proton ")
        || lower.contains("steam linux runtime")
        || lower.ends_with(" dedicated server")
        || lower.ends_with(" soundtrack")
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}

impl PathEqIgnoreCase for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

pub fn active_steam_user_id(steam_root: &Path) -> Option<String> {
    // Prefer matching owned-*.json in data dir
    if let Ok(entries) = fs::read_dir(storage::data_dir()) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(rest) = name.strip_prefix("owned-") {
                if let Some(id64) = rest.strip_suffix(".json") {
                    if let Ok(v) = id64.parse::<u64>() {
                        if v > 76561197960265728 {
                            return Some((v - 76561197960265728).to_string());
                        }
                    }
                }
            }
        }
    }
    let userdata = steam_root.join("userdata");
    if let Ok(entries) = fs::read_dir(userdata) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && p.join("config").join("localconfig.vdf").exists() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.chars().all(|c| c.is_ascii_digit()) {
                        return Some(name.to_string());
                    }
                }
            }
        }
    }
    None
}

fn read_localconfig_stats(steam_root: &Path, user_id: &str) -> HashMap<String, (u64, u64)> {
    let mut map = HashMap::new();
    let path = steam_root
        .join("userdata")
        .join(user_id)
        .join("config")
        .join("localconfig.vdf");
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    let tree = parse_vdf(&raw);
    let apps = tree
        .get("UserLocalConfigStore")
        .and_then(|n| n.get("Software"))
        .and_then(|n| n.get("Valve"))
        .and_then(|n| n.get("Steam"))
        .and_then(|n| n.get("apps"))
        .and_then(|n| n.as_map());
    if let Some(apps) = apps {
        for (appid, node) in apps {
            let playtime = node
                .get_str("Playtime")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let last_played = node
                .get_str("LastPlayed")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if playtime > 0 || last_played > 0 {
                map.insert(appid.clone(), (playtime, last_played));
            }
        }
    }
    map
}

pub fn find_steam_cover(steam_root: &Path, appid: &str) -> Option<String> {
    let art_2x = storage::data_dir()
        .join("steam-art")
        .join(format!("{appid}_2x.jpg"));
    if art_2x.exists() {
        return Some(art_2x.to_string_lossy().to_string());
    }

    let dir = steam_root.join("appcache").join("librarycache").join(appid);
    let direct_candidates = [
        dir.join("library_600x900_2x.jpg"),
        dir.join("library_capsule_2x.jpg"),
        dir.join("library_600x900.jpg"),
        dir.join("library_capsule.jpg"),
    ];
    for c in &direct_candidates {
        if c.exists() {
            return Some(c.to_string_lossy().to_string());
        }
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let sub = entry.path();
            if sub.is_dir() {
                for name in [
                    "library_600x900_2x.jpg",
                    "library_capsule_2x.jpg",
                    "library_600x900.jpg",
                    "library_capsule.jpg",
                ] {
                    let p = sub.join(name);
                    if p.exists() {
                        return Some(p.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    let cached = storage::data_dir()
        .join("steam-art")
        .join(format!("{appid}_cover.jpg"));
    if cached.exists() {
        return Some(cached.to_string_lossy().to_string());
    }
    None
}

pub fn find_steam_hero(steam_root: &Path, appid: &str) -> Option<String> {
    let dir = steam_root.join("appcache").join("librarycache").join(appid);
    let direct = dir.join("library_hero.jpg");
    if direct.exists() {
        return Some(direct.to_string_lossy().to_string());
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let sub = entry.path();
            if sub.is_dir() {
                let p = sub.join("library_hero.jpg");
                if p.exists() {
                    return Some(p.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SteamInfoEntry {
    name: Option<String>,
    release: Option<String>,
    year: Option<String>,
    dev: Option<String>,
    #[serde(rename = "pub")]
    pub_name: Option<String>,
    genres: Option<String>,
    overview: Option<String>,
    #[serde(default)]
    shots: Vec<String>,
}

fn load_steam_info_map() -> HashMap<String, SteamInfoEntry> {
    let path = storage::data_dir().join("steam-info.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(map) = serde_json::from_str(&raw) {
            return map;
        }
    }
    HashMap::new()
}

pub fn scan_installed_steam(cfg: &SteamConfig) -> Vec<Game> {
    if !cfg.enabled {
        return Vec::new();
    }
    let Some(steam_root) = resolve_steam_path(cfg) else {
        return Vec::new();
    };
    let stats = active_steam_user_id(&steam_root)
        .map(|uid| read_localconfig_stats(&steam_root, &uid))
        .unwrap_or_default();
    let info_map = load_steam_info_map();

    let mut games = Vec::new();
    let mut seen_ids = HashSet::new();

    for lib in steam_library_folders(&steam_root) {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let tree = parse_vdf(&raw);
            let Some(app_state) = tree.get("AppState") else {
                continue;
            };
            let Some(appid) = app_state.get_str("appid").map(|s| s.trim().to_string()) else {
                continue;
            };
            let title = app_state
                .get_str("name")
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| format!("Steam {appid}"));
            if cfg.hide_tools && is_steam_tool(&appid, &title) {
                continue;
            }
            if !seen_ids.insert(appid.clone()) {
                continue;
            }
            let installdir = app_state
                .get_str("installdir")
                .map(|d| steamapps.join("common").join(d).to_string_lossy().to_string());
            let size_bytes = app_state
                .get_str("SizeOnDisk")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let (steam_minutes, last_played) = stats.get(&appid).copied().unwrap_or((0, 0));
            let cover_path = find_steam_cover(&steam_root, &appid);
            let hero_path = find_steam_hero(&steam_root, &appid);

            let meta = info_map.get(&appid);
            let info = GameInfo {
                overview: meta.and_then(|m| m.overview.clone()),
                release: meta.and_then(|m| m.release.clone()),
                year: meta.and_then(|m| m.year.clone()),
                dev: meta.and_then(|m| m.dev.clone()),
                pub_name: meta.and_then(|m| m.pub_name.clone()),
                genres: meta.and_then(|m| m.genres.clone()),
                shots: meta.map(|m| m.shots.clone()).unwrap_or_default(),
                source_url: None,
            };

            games.push(Game {
                id: format!("steam-{appid}"),
                appid: Some(appid.clone()),
                title: meta
                    .and_then(|m| m.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(title),
                source: GameSource::Steam,
                shelf_id: "pc".to_string(),
                installed: true,
                exe_path: None,
                launch_args: None,
                install_dir: installdir,
                size_bytes,
                steam_minutes,
                last_played,
                cover_path,
                cover_url: Some(format!(
                    "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                )),
                hero_path,
                hero_url: None,
                info,
            });
        }
    }

    games
}

#[derive(Debug, Deserialize)]
struct OwnedSnapshot {
    #[serde(default)]
    games: Vec<OwnedEntry>,
}

#[derive(Debug, Deserialize)]
struct OwnedEntry {
    id: String,
    title: String,
}

pub fn scan_owned_uninstalled_steam(
    cfg: &SteamConfig,
    installed_appids: &HashSet<String>,
) -> Vec<Game> {
    if !cfg.enabled {
        return Vec::new();
    }
    let steam_root = resolve_steam_path(cfg);
    let info_map = load_steam_info_map();
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(storage::data_dir()) else {
        return out;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.starts_with("owned-") || !fname.ends_with(".json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(snap) = serde_json::from_str::<OwnedSnapshot>(&raw) else {
            continue;
        };
        for item in snap.games {
            if installed_appids.contains(&item.id) {
                continue;
            }
            if cfg.hide_tools && is_steam_tool(&item.id, &item.title) {
                continue;
            }
            let cover_path = steam_root
                .as_deref()
                .and_then(|r| find_steam_cover(r, &item.id));
            let hero_path = steam_root
                .as_deref()
                .and_then(|r| find_steam_hero(r, &item.id));
            let meta = info_map.get(&item.id);
            out.push(Game {
                id: format!("steam-{}", item.id),
                appid: Some(item.id.clone()),
                title: item.title,
                source: GameSource::Steam,
                shelf_id: "new".to_string(),
                installed: false,
                exe_path: None,
                launch_args: None,
                install_dir: None,
                size_bytes: 0,
                steam_minutes: 0,
                last_played: 0,
                cover_path,
                cover_url: Some(format!(
                    "https://shared.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900_2x.jpg",
                    item.id
                )),
                hero_path,
                hero_url: Some(format!(
                    "https://shared.steamstatic.com/store_item_assets/steam/apps/{}/library_hero.jpg",
                    item.id
                )),
                info: GameInfo {
                    overview: meta.and_then(|m| m.overview.clone()),
                    release: meta.and_then(|m| m.release.clone()),
                    year: meta.and_then(|m| m.year.clone()),
                    dev: meta.and_then(|m| m.dev.clone()),
                    pub_name: meta.and_then(|m| m.pub_name.clone()),
                    genres: meta.and_then(|m| m.genres.clone()),
                    shots: meta.map(|m| m.shots.clone()).unwrap_or_default(),
                    source_url: None,
                },
            });
        }
        break;
    }
    out
}

// --- Binary KeyValues (UserGameStatsSchema_<appid>.bin) parser ---

#[derive(Debug, Clone)]
enum BinKv {
    Obj(HashMap<String, BinKv>),
    Str(String),
    U32(u32),
    U64(u64),
}

fn parse_bin_kv(bytes: &[u8]) -> Result<BinKv, ()> {
    let mut off = 0usize;

    fn read_cstr(bytes: &[u8], off: &mut usize) -> Result<String, ()> {
        let Some(rel_end) = bytes[*off..].iter().position(|&b| b == 0) else {
            return Err(());
        };
        let s = String::from_utf8_lossy(&bytes[*off..*off + rel_end]).to_string();
        *off += rel_end + 1;
        Ok(s)
    }

    fn read_obj(bytes: &[u8], off: &mut usize, depth: usize) -> Result<HashMap<String, BinKv>, ()> {
        if depth > 32 {
            return Err(());
        }
        let mut map = HashMap::new();
        while *off < bytes.len() {
            let t = bytes[*off];
            *off += 1;
            if t == 8 {
                break;
            }
            let key = read_cstr(bytes, off)?;
            let val = match t {
                0 => BinKv::Obj(read_obj(bytes, off, depth + 1)?),
                1 => BinKv::Str(read_cstr(bytes, off)?),
                2 | 3 | 4 | 6 => {
                    if *off + 4 > bytes.len() {
                        return Err(());
                    }
                    let v = u32::from_le_bytes(bytes[*off..*off + 4].try_into().unwrap());
                    *off += 4;
                    BinKv::U32(v)
                }
                7 | 10 => {
                    if *off + 8 > bytes.len() {
                        return Err(());
                    }
                    let v = u64::from_le_bytes(bytes[*off..*off + 8].try_into().unwrap());
                    *off += 8;
                    BinKv::U64(v)
                }
                _ => return Err(()),
            };
            map.insert(key, val);
        }
        Ok(map)
    }

    Ok(BinKv::Obj(read_obj(bytes, &mut off, 0)?))
}

#[derive(Debug, Clone)]
pub struct SchemaAchievement {
    pub id: String,
    pub stat_id: String,
    pub bit_index: u32,
    pub name: String,
    pub description: String,
    pub icon_url: Option<String>,
}

pub fn parse_steam_achievement_schema(bytes: &[u8], appid: &str, lang: Lang) -> Vec<SchemaAchievement> {
    let Ok(BinKv::Obj(root)) = parse_bin_kv(bytes) else {
        return Vec::new();
    };
    let Some(BinKv::Obj(app_obj)) = root.get(appid) else {
        return Vec::new();
    };
    let Some(BinKv::Obj(stats_obj)) = app_obj.get("stats") else {
        return Vec::new();
    };
    let lang_key = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };

    fn pick_localized(node: Option<&BinKv>, lang_key: &str) -> String {
        match node {
            Some(BinKv::Str(s)) => s.clone(),
            Some(BinKv::Obj(m)) => {
                if let Some(BinKv::Str(s)) = m.get(lang_key) {
                    if !s.is_empty() {
                        return s.clone();
                    }
                }
                if let Some(BinKv::Str(s)) = m.get("english") {
                    return s.clone();
                }
                String::new()
            }
            _ => String::new(),
        }
    }

    let mut items = Vec::new();
    for (stat_id, stat) in stats_obj {
        let BinKv::Obj(stat_map) = stat else {
            continue;
        };
        let Some(BinKv::Obj(bits)) = stat_map.get("bits") else {
            continue;
        };
        let mut sorted_bits: Vec<(&String, &BinKv)> = bits.iter().collect();
        sorted_bits.sort_by_key(|(k, _)| k.parse::<u32>().unwrap_or(u32::MAX));
        for (bit_key, bit) in sorted_bits {
            let BinKv::Obj(bit_map) = bit else {
                continue;
            };
            let bit_index = bit_key.parse::<u32>().unwrap_or(0);
            let Some(BinKv::Str(id)) = bit_map.get("name") else {
                continue;
            };
            let Some(BinKv::Obj(display)) = bit_map.get("display") else {
                continue;
            };
            let name = pick_localized(display.get("name"), lang_key);
            let description = pick_localized(display.get("desc"), lang_key);
            let icon_url = match display.get("icon") {
                Some(BinKv::Str(icon)) if !icon.is_empty() => Some(format!(
                    "https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/{appid}/{icon}"
                )),
                _ => None,
            };
            items.push(SchemaAchievement {
                id: id.clone(),
                stat_id: stat_id.clone(),
                bit_index,
                name: if name.is_empty() { id.clone() } else { name },
                description,
                icon_url,
            });
        }
    }
    items
}

#[derive(Debug, Deserialize)]
struct RarityFile {
    #[serde(default)]
    values: HashMap<String, f32>,
}

fn load_cached_rarity(appid: &str) -> HashMap<String, f32> {
    let path = storage::data_dir()
        .join("steam-art")
        .join(format!("rarity-{appid}.json"));
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(rf) = serde_json::from_str::<RarityFile>(&raw) {
            return rf.values;
        }
    }
    HashMap::new()
}

pub fn local_stats_mtime(cfg: &SteamConfig, appid: &str) -> Option<std::time::SystemTime> {
    let steam_root = resolve_steam_path(cfg)?;
    let uid = active_steam_user_id(&steam_root)?;
    let path = steam_root
        .join("appcache")
        .join("stats")
        .join(format!("UserGameStats_{uid}_{appid}.bin"));
    fs::metadata(path).ok()?.modified().ok()
}

pub fn parse_user_game_stats_unlocks(bytes: &[u8]) -> HashMap<(String, u32), u64> {
    let mut unlocks: HashMap<(String, u32), u64> = HashMap::new();
    let Ok(BinKv::Obj(root)) = parse_bin_kv(bytes) else {
        return unlocks;
    };

    let stats_map = match root.get("cache") {
        Some(BinKv::Obj(c)) => c,
        _ => &root,
    };

    for (stat_id, entry) in stats_map {
        let BinKv::Obj(stat_obj) = entry else {
            continue;
        };
        if let Some(BinKv::U32(mask)) = stat_obj.get("data") {
            if *mask != 0 {
                for bit in 0..32u32 {
                    if (mask & (1u32 << bit)) != 0 {
                        unlocks.entry((stat_id.clone(), bit)).or_insert(1);
                    }
                }
            }
        }
        if let Some(BinKv::Obj(times)) = stat_obj.get("AchievementTimes") {
            for (bit_key, ts_node) in times {
                if let (Ok(bit), BinKv::U32(ts)) = (bit_key.parse::<u32>(), ts_node) {
                    if *ts > 0 {
                        unlocks.insert((stat_id.clone(), bit), *ts as u64);
                    }
                }
            }
        }
    }

    unlocks
}

fn read_local_steam_unlocks(
    steam_root: &Path,
    user_id: &str,
    appid: &str,
) -> HashMap<(String, u32), u64> {
    let path = steam_root
        .join("appcache")
        .join("stats")
        .join(format!("UserGameStats_{user_id}_{appid}.bin"));
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    parse_user_game_stats_unlocks(&bytes)
}

pub fn load_local_steam_achievements(
    cfg: &SteamConfig,
    appid: &str,
    lang: Lang,
) -> Option<AchievementSummary> {
    let steam_root = resolve_steam_path(cfg)?;
    let schema_path = steam_root
        .join("appcache")
        .join("stats")
        .join(format!("UserGameStatsSchema_{appid}.bin"));
    let bytes = fs::read(schema_path).ok()?;
    let schema = parse_steam_achievement_schema(&bytes, appid, lang);
    if schema.is_empty() {
        return None;
    }
    let unlocks = active_steam_user_id(&steam_root)
        .map(|uid| read_local_steam_unlocks(&steam_root, &uid, appid))
        .unwrap_or_default();
    let rarity = load_cached_rarity(appid);

    let mut unlocked_count = 0usize;
    let items: Vec<Achievement> = schema
        .into_iter()
        .map(|s| {
            let unlock_time = unlocks
                .get(&(s.stat_id.clone(), s.bit_index))
                .copied()
                .unwrap_or(0);
            let unlocked = unlock_time > 0;
            if unlocked {
                unlocked_count += 1;
            }
            Achievement {
                rarity_pct: rarity.get(&s.id).copied(),
                id: s.id,
                name: s.name,
                description: s.description,
                unlocked,
                unlock_time,
                icon_url: s.icon_url,
            }
        })
        .collect();

    Some(AchievementSummary {
        total: items.len(),
        unlocked: unlocked_count,
        items,
        unavailable_reason: None,
    })
}

pub fn read_cached_synopsis(appid: &str, lang: Lang) -> Option<String> {
    let key = storage::synopsis_cache_key(appid, lang);
    if let Some(s) = storage::read_localized_text(&key) {
        return Some(s);
    }
    let l = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };
    let pub_path = storage::data_dir()
        .join("localized-game-text")
        .join(format!("publisher-copy-{appid}-{l}.json"));
    if let Ok(raw) = fs::read_to_string(pub_path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(short) = v
                .get("value")
                .and_then(|x| x.get("short"))
                .and_then(|x| x.as_str())
            {
                return Some(storage::decode_basic_html_entities(short));
            }
        }
    }
    None
}

pub async fn fetch_store_synopsis(appid: &str, lang: Lang) -> Option<String> {
    if let Some(cached) = read_cached_synopsis(appid, lang) {
        return Some(cached);
    }
    let l = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={l}");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let entry = json.get(appid)?;
    if entry.get("success")?.as_bool() != Some(true) {
        return None;
    }
    let desc = entry
        .get("data")?
        .get("short_description")?
        .as_str()?
        .trim();
    if desc.is_empty() {
        return None;
    }
    let clean = storage::decode_basic_html_entities(desc);
    let key = storage::synopsis_cache_key(appid, lang);
    storage::write_localized_text(&key, &clean);
    Some(clean)
}

pub async fn fetch_live_steam_achievements(
    cfg: &SteamConfig,
    appid: &str,
    lang: Lang,
) -> Option<AchievementSummary> {
    let mut summary = load_local_steam_achievements(cfg, appid, lang).unwrap_or_default();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .ok()?;

    // Fetch global rarity percentages if missing
    if summary.items.iter().any(|a| a.rarity_pct.is_none()) {
        let rarity_url = format!(
            "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={appid}"
        );
        if let Ok(resp) = client.get(rarity_url).send().await {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(list) = json
                    .get("achievementpercentages")
                    .and_then(|x| x.get("achievements"))
                    .and_then(|x| x.as_array())
                {
                    let mut map = HashMap::new();
                    for item in list {
                        if let (Some(name), Some(pct)) = (
                            item.get("name").and_then(|x| x.as_str()),
                            item.get("percent").and_then(|x| x.as_f64()),
                        ) {
                            map.insert(name.to_string(), pct as f32);
                        }
                    }
                    for a in &mut summary.items {
                        if let Some(p) = map.get(&a.id) {
                            a.rarity_pct = Some(*p);
                        }
                    }
                    let cache_path = storage::data_dir()
                        .join("steam-art")
                        .join(format!("rarity-{appid}.json"));
                    let payload = serde_json::json!({
                        "at": chrono::Utc::now().timestamp_millis(),
                        "values": map,
                    });
                    if let Ok(bytes) = serde_json::to_vec(&payload) {
                        let _ = storage::atomic_write_bytes(&cache_path, &bytes);
                    }
                }
            }
        }
    }

    // Online sync: use Web API if configured, else public Steam Community XML feed
    if let Some(steam_root) = resolve_steam_path(cfg) {
        if let Some(uid3) = active_steam_user_id(&steam_root) {
            if let Ok(u3) = uid3.parse::<u64>() {
                let steamid64 = u3 + 76561197960265728;
                if !cfg.web_api_key.trim().is_empty() {
                    let l = match lang {
                        Lang::En => "english",
                        Lang::It => "italian",
                    };
                    let url = format!(
                        "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?appid={appid}&key={}&steamid={steamid64}&l={l}",
                        cfg.web_api_key.trim()
                    );
                    if let Ok(resp) = client.get(url).send().await {
                        if let Ok(json) = resp.json::<serde_json::Value>().await {
                            if let Some(achs) = json
                                .get("playerstats")
                                .and_then(|x| x.get("achievements"))
                                .and_then(|x| x.as_array())
                            {
                                let mut unlock_map = HashMap::new();
                                for a in achs {
                                    if let (Some(apiname), Some(achieved)) = (
                                        a.get("apiname").and_then(|x| x.as_str()),
                                        a.get("achieved").and_then(|x| x.as_u64()),
                                    ) {
                                        if achieved == 1 {
                                            let ts = a
                                                .get("unlocktime")
                                                .and_then(|x| x.as_u64())
                                                .unwrap_or(1);
                                            unlock_map.insert(apiname.to_string(), ts);
                                        }
                                    }
                                }
                                apply_unlock_map(&mut summary, &unlock_map);
                            }
                        }
                    }
                } else {
                    let url = format!(
                        "https://steamcommunity.com/profiles/{steamid64}/stats/{appid}/?xml=1"
                    );
                    if let Ok(resp) = client.get(url).send().await {
                        if resp.status().is_success() {
                            if let Ok(xml) = resp.text().await {
                                let unlock_map = parse_community_xml_unlocks(&xml);
                                if !unlock_map.is_empty() {
                                    apply_unlock_map(&mut summary, &unlock_map);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if summary.items.is_empty() {
        None
    } else {
        Some(summary)
    }
}

fn apply_unlock_map(summary: &mut AchievementSummary, unlock_map: &HashMap<String, u64>) {
    let mut cnt = 0usize;
    for item in &mut summary.items {
        if let Some(&ts) = unlock_map.get(&item.id) {
            item.unlocked = true;
            if item.unlock_time <= 1 {
                item.unlock_time = ts;
            }
        }
        if item.unlocked {
            cnt += 1;
        }
    }
    summary.unlocked = cnt;
}

pub fn parse_community_xml_unlocks(xml: &str) -> HashMap<String, u64> {
    let mut map = HashMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<achievement ") {
        let after = &rest[start..];
        let Some(end) = after.find("</achievement>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + "</achievement>".len()..];
        if !block.contains("closed=\"1\"") {
            continue;
        }
        if let Some(apiname) = extract_xml_tag(block, "apiname") {
            let ts = extract_xml_tag(block, "unlockTimestamp")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(1);
            map.insert(apiname, ts);
        }
    }
    map
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = block.find(&open)? + open.len();
    let e = block[s..].find(&close)? + s;
    let raw = block[s..e].trim();
    let cleaned = raw
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(raw);
    Some(cleaned.to_string())
}

pub async fn enrich_missing_steam_library(
    cfg: SteamConfig,
    mut games: Vec<Game>,
    lang: Lang,
) -> Vec<Game> {
    if !cfg.enabled {
        return games;
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return games;
    };

    let l_str = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };

    let mut info_map = load_steam_info_map();
    let mut info_dirty = false;

    // Auto-import/refresh installed Steam games missing Store metadata, HD cover, or wallpaper
    for g in &mut games {
        if g.source != GameSource::Steam || !g.installed {
            continue;
        }
        let Some(appid) = g.appid.clone() else {
            continue;
        };

        let needs_meta = g.info.overview.as_deref().unwrap_or("").is_empty()
            || g.info.dev.as_deref().unwrap_or("").is_empty()
            || g.info.genres.as_deref().unwrap_or("").is_empty()
            || g.info.release.as_deref().unwrap_or("").is_empty();

        if needs_meta {
            let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&l={l_str}");
            if let Ok(resp) = client.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if let Some(entry) = json.get(&appid) {
                            if entry.get("success").and_then(|x| x.as_bool()) == Some(true) {
                                if let Some(data) = entry.get("data") {
                                    let name = data.get("name").and_then(|x| x.as_str()).map(|s| s.trim().to_string());
                                    let release_raw = data.get("release_date").and_then(|r| r.get("date")).and_then(|x| x.as_str()).map(|s| s.trim().to_string());
                                    let year = release_raw.as_deref().and_then(|r| {
                                        r.split(|c: char| !c.is_ascii_digit())
                                            .find(|p| p.len() == 4)
                                            .map(|y| y.to_string())
                                    });
                                    let dev = data.get("developers").and_then(|x| x.as_array()).map(|arr| {
                                        arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")
                                    }).filter(|s| !s.is_empty());
                                    let pub_name = data.get("publishers").and_then(|x| x.as_array()).map(|arr| {
                                        arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")
                                    }).filter(|s| !s.is_empty());
                                    let genres = data.get("genres").and_then(|x| x.as_array()).map(|arr| {
                                        arr.iter()
                                            .filter_map(|v| v.get("description").and_then(|d| d.as_str()))
                                            .collect::<Vec<_>>()
                                            .join("; ")
                                    }).filter(|s| !s.is_empty());
                                    let overview = data.get("short_description").and_then(|x| x.as_str())
                                        .map(storage::decode_basic_html_entities)
                                        .filter(|s| !s.is_empty());
                                    let shots: Vec<String> = data.get("screenshots")
                                        .and_then(|x| x.as_array())
                                        .map(|arr| {
                                            arr.iter()
                                                .take(5)
                                                .filter_map(|s| s.get("path_full").and_then(|u| u.as_str()).map(|u| u.to_string()))
                                                .collect()
                                        })
                                        .unwrap_or_default();

                                    if let Some(ref ov) = overview {
                                        let key = storage::synopsis_cache_key(&appid, lang);
                                        storage::write_localized_text(&key, ov);
                                    }

                                    let mut merged = info_map.get(&appid).cloned().unwrap_or_default();
                                    if name.is_some() { merged.name = name.clone(); }
                                    if release_raw.is_some() { merged.release = release_raw.clone(); }
                                    if year.is_some() { merged.year = year.clone(); }
                                    if dev.is_some() { merged.dev = dev.clone(); }
                                    if pub_name.is_some() { merged.pub_name = pub_name.clone(); }
                                    if genres.is_some() { merged.genres = genres.clone(); }
                                    if overview.is_some() { merged.overview = overview.clone(); }
                                    if !shots.is_empty() { merged.shots = shots.clone(); }
                                    info_map.insert(appid.clone(), merged);
                                    info_dirty = true;

                                    if let Some(n) = name.filter(|s| !s.is_empty()) {
                                        g.title = n;
                                    }
                                    if g.info.overview.as_deref().unwrap_or("").is_empty() { g.info.overview = overview; }
                                    if g.info.release.as_deref().unwrap_or("").is_empty() { g.info.release = release_raw; }
                                    if g.info.year.as_deref().unwrap_or("").is_empty() { g.info.year = year; }
                                    if g.info.dev.as_deref().unwrap_or("").is_empty() { g.info.dev = dev; }
                                    if g.info.pub_name.as_deref().unwrap_or("").is_empty() { g.info.pub_name = pub_name; }
                                    if g.info.genres.as_deref().unwrap_or("").is_empty() { g.info.genres = genres; }
                                    if g.info.shots.is_empty() && !shots.is_empty() { g.info.shots = shots; }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Download HD Steam cover locally if missing
        let art_dir = storage::data_dir().join("steam-art");
        let art_2x = art_dir.join(format!("{appid}_2x.jpg"));
        if !art_2x.exists() && g.cover_path.is_none() {
            let cover_url = format!(
                "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
            );
            if let Ok(resp) = client.get(&cover_url).send().await {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        if bytes.len() > 2048 && storage::atomic_write_bytes(&art_2x, &bytes).is_ok() {
                            g.cover_path = Some(art_2x.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }

        // Download Steam library_hero.jpg if game has no local hero/wallpaper
        if g.hero_path.is_none() && crate::media::list_wallpapers(&g.id).is_empty() {
            let wp_dir = storage::data_dir().join("game-wallpapers").join(&g.id);
            let wp_file = wp_dir.join("hero.jpg");
            if !wp_file.exists() {
                let hero_url = format!(
                    "https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                );
                if let Ok(resp) = client.get(&hero_url).send().await {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            if bytes.len() > 4096 && storage::atomic_write_bytes(&wp_file, &bytes).is_ok() {
                                g.hero_path = Some(wp_file.to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    if info_dirty {
        if let Ok(bytes) = serde_json::to_vec_pretty(&info_map) {
            let _ = storage::atomic_write_bytes(&storage::data_dir().join("steam-info.json"), &bytes);
        }
    }

    // Refresh owned Steam list in background so newly bought PC titles appear under New Games
    if let Some(steam_root) = resolve_steam_path(&cfg) {
        if let Some(uid3) = active_steam_user_id(&steam_root) {
            if let Ok(u3) = uid3.parse::<u64>() {
                let steamid64 = u3 + 76561197960265728;
                let owned_url = if !cfg.web_api_key.trim().is_empty() {
                    Some(format!(
                        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={}&steamid={steamid64}&include_appinfo=1&include_played_free_games=1",
                        cfg.web_api_key.trim()
                    ))
                } else {
                    Some(format!(
                        "https://steamcommunity.com/profiles/{steamid64}/games/?tab=all&xml=1"
                    ))
                };
                if let Some(url) = owned_url {
                    if let Ok(resp) = client.get(url).send().await {
                        if resp.status().is_success() {
                            if let Ok(body) = resp.text().await {
                                let parsed_entries: Vec<serde_json::Value> = if !cfg.web_api_key.trim().is_empty() {
                                    serde_json::from_str::<serde_json::Value>(&body)
                                        .ok()
                                        .and_then(|j| j.get("response")?.get("games")?.as_array().cloned())
                                        .unwrap_or_default()
                                        .into_iter()
                                        .filter_map(|item| {
                                            let id = item.get("appid")?.as_u64()?.to_string();
                                            let title = item.get("name")?.as_str()?.to_string();
                                            Some(serde_json::json!({ "id": id, "title": title }))
                                        })
                                        .collect()
                                } else {
                                    parse_community_games_xml(&body)
                                };
                                if !parsed_entries.is_empty() {
                                    let payload = serde_json::json!({
                                        "at": chrono::Utc::now().timestamp_millis(),
                                        "games": parsed_entries,
                                        "source": "auto-sync"
                                    });
                                    if let Ok(bytes) = serde_json::to_vec(&payload) {
                                        let _ = storage::atomic_write_bytes(
                                            &storage::data_dir().join(format!("owned-{steamid64}.json")),
                                            &bytes,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    games
}

fn parse_community_games_xml(xml: &str) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<game>") {
        let after = &rest[start..];
        let Some(end) = after.find("</game>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + "</game>".len()..];
        if let (Some(id), Some(title)) = (
            extract_xml_tag(block, "appID"),
            extract_xml_tag(block, "name"),
        ) {
            if !id.is_empty() && !title.is_empty() {
                out.push(serde_json::json!({ "id": id, "title": title }));
            }
        }
    }
    out
}

pub fn sanitize_category_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| c < '\u{2190}' && c != '\u{200D}')
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_steam_collections_json(raw: &str) -> Vec<crate::model::GameCategory> {
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in arr {
        let Some(pair) = entry.as_array() else {
            continue;
        };
        if pair.len() < 2 {
            continue;
        }
        let Some(key) = pair[0].as_str() else {
            continue;
        };
        if !key.starts_with("user-collections.uc-") {
            continue;
        }
        let meta = &pair[1];
        if meta.get("is_deleted").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let Some(val_str) = meta.get("value").and_then(|v| v.as_str()) else {
            continue;
        };
        if val_str.trim().is_empty() {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<serde_json::Value>(val_str) else {
            continue;
        };
        let raw_name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let name = sanitize_category_name(raw_name);
        if name.is_empty() {
            continue;
        }
        let steam_id = obj
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| key.trim_start_matches("user-collections.").to_string());
        let removed: HashSet<u64> = obj
            .get("removed")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
            .unwrap_or_default();
        let mut game_ids = Vec::new();
        if let Some(added) = obj.get("added").and_then(|v| v.as_array()) {
            for item in added {
                if let Some(appid) = item.as_u64() {
                    if !removed.contains(&appid) {
                        let gid = format!("steam-{appid}");
                        if !game_ids.contains(&gid) {
                            game_ids.push(gid);
                        }
                    }
                }
            }
        }
        out.push(crate::model::GameCategory {
            id: format!("steam-col-{steam_id}"),
            name,
            game_ids,
            steam_collection_id: Some(steam_id),
            pinned: false,
        });
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn load_steam_collections(cfg: &SteamConfig) -> Vec<crate::model::GameCategory> {
    let Some(steam_root) = resolve_steam_path(cfg) else {
        return Vec::new();
    };
    let Some(uid3) = active_steam_user_id(&steam_root) else {
        return Vec::new();
    };
    let path = steam_root
        .join("userdata")
        .join(&uid3)
        .join("config")
        .join("cloudstorage")
        .join("cloud-storage-namespace-1.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_steam_collections_json(&raw)
}
