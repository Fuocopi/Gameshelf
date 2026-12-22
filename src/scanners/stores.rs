use crate::model::{
    AppConfig, CustomGameConfig, Game, GameInfo, GameSource, StoreAuthProvider, StoresConfig,
};
use crate::storage;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

pub(crate) mod epic_preview;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicManifest {
    app_name: Option<String>,
    display_name: Option<String>,
    install_location: Option<String>,
    launch_executable: Option<String>,
    install_size: Option<u64>,
    #[serde(default, alias="bIsIncompleteInstall")]
    is_incomplete_install: bool,
    #[serde(default)]
    main_game_app_name: Option<String>,
    #[serde(default,alias="CatalogItemID")]
    catalog_item_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicLauncherInstalled {
    #[serde(default)]
    installation_list: Vec<EpicInstalledEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicInstalledEntry {
    install_location: Option<String>,
    app_name: Option<String>,
}

mod installed;
use installed::{verified_exe, find_primary_exe_in_dir};
use verified_exe as verified_epic_exe;


pub fn scan_installed_epic(stores: &StoresConfig) -> Vec<Game> {
    epic_status(stores).games
}

pub(crate) fn epic_status(stores:&StoresConfig)->epic_preview::Index {
    if !stores.epic {
        return Default::default();
    }
    let index=epic_preview::load();
    let mut games = index.games;
    let mut seen: HashSet<_> = games.iter().filter_map(|g|g.appid.clone()).collect();
    let mut incomplete=index.incomplete;
    let mut rejected=incomplete.clone();
    let mut installed_dlc=Vec::new();
    let dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("item") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&p) else {
                continue;
            };
            let Ok(m) = serde_json::from_str::<EpicManifest>(&raw) else {
                continue;
            };
            if let Some(id)=&m.app_name {
                if m.is_incomplete_install {incomplete.insert(id.clone());}
                if let Some(parent)=m.main_game_app_name.as_ref().filter(|p|!p.is_empty() && *p!=id){
                    if !m.is_incomplete_install && m.install_location.as_ref().is_some_and(|p|PathBuf::from(p).is_dir()) {
                        installed_dlc.push((parent.clone(),m.catalog_item_id.clone().unwrap_or_else(||id.clone()),m.display_name.clone().unwrap_or_default()));
                    }
                }
                if rejected.contains(id) || m.is_incomplete_install || m.main_game_app_name.as_ref().is_some_and(|parent| !parent.is_empty() && parent!=id) {
                    rejected.insert(id.clone());
                    continue;
                }
            }
            let (Some(app_name), Some(title)) = (m.app_name, m.display_name) else {
                continue;
            };
            if title.to_ascii_lowercase().contains("unreal engine") {
                continue;
            }
            let Some(loc)=m.install_location.as_deref() else{continue};
            let Some(exe_path)=verified_epic_exe(std::path::Path::new(loc),m.launch_executable.as_deref()) else{continue};
            if !seen.insert(app_name.clone()){continue}
            let exe_path=Some(exe_path);
            games.push(Game {
                id: format!("epic-{app_name}"),
                appid: Some(app_name),
                title,
                source: GameSource::Epic,
                shelf_id: "pc".to_string(),
                installed: true,
                exe_path,
                launch_args: None,
                install_dir: m.install_location,
                size_bytes: m.install_size.unwrap_or(0),
                steam_minutes: 0,
                last_played: 0,
                cover_path: None,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            });
        }
    }

    // Fallback: Epic UnrealEngineLauncher\LauncherInstalled.dat (covers installs without .item or custom paths)
    let dat_path = PathBuf::from(r"C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat");
    if let Ok(raw) = fs::read_to_string(dat_path) {
        if let Ok(list) = serde_json::from_str::<EpicLauncherInstalled>(&raw) {
            for item in list.installation_list {
                let (Some(app_name), Some(loc)) = (item.app_name, item.install_location) else {
                    continue;
                };
                if app_name.starts_with("UE_") || rejected.contains(&app_name) || !seen.insert(app_name.clone()) {
                    continue;
                }
                let loc_pb = PathBuf::from(&loc);
                if !loc_pb.exists() {
                    continue;
                }
                let title = loc_pb
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&app_name)
                    .to_string();
                let Some(exe)=verified_epic_exe(&loc_pb,None) else{continue};
                let exe_path=Some(exe);
                games.push(Game {
                    id: format!("epic-{app_name}"),
                    appid: Some(app_name),
                    title,
                    source: GameSource::Epic,
                    shelf_id: "pc".to_string(),
                    installed: true,
                    exe_path,
                    launch_args: None,
                    install_dir: Some(loc),
                    size_bytes: 0,
                    steam_minutes: 0,
                    last_played: 0,
                    cover_path: None,
                    cover_url: None,
                    hero_path: None,
                    hero_url: None,
                    info: GameInfo::default(),
                });
            }
        }
    }
    incomplete.retain(|id|!games.iter().any(|g|g.appid.as_ref()==Some(id)));
    for (parent,id,title) in installed_dlc{
        if let Some(g)=games.iter_mut().find(|g|g.appid.as_ref()==Some(&parent)){
            super::dlc::add(&mut g.info,&id,&title,false,true);
        }
    }
    epic_preview::Index{games,incomplete}
}

#[derive(Debug, Deserialize)]
struct EpicOwnedRow {
    id: String,
    title: String,
    namespace: Option<String>,
    catalog: Option<String>,
    cover: Option<String>,
}

pub fn scan_owned_uninstalled_epic(
    stores: &StoresConfig,
    installed_ids: &HashSet<String>,
) -> Vec<Game> {
    if !stores.epic {
        return Vec::new();
    }
    let path = storage::data_dir()
        .join("epic-connection")
        .join("owned.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    epic_owned_rows(&raw, installed_ids)
}

pub(crate) fn epic_owned_rows(raw:&str, installed_ids:&HashSet<String>) -> Vec<Game> {
    let Ok(snapshot) = serde_json::from_str::<serde_json::Value>(raw) else { return Vec::new() };
    let Some(rows) = snapshot.get("rows").and_then(|v| v.as_array()) else {return Vec::new()};
    let mut seen = HashSet::new();
    rows.iter()
        .filter(|r| !is_addon_record(r))
        .filter_map(|r| serde_json::from_value::<EpicOwnedRow>(r.clone()).ok())
        .filter(|r| !r.id.trim().is_empty() && !r.title.trim().is_empty()
            && !installed_ids.contains(&format!("epic-{}",r.id)) && seen.insert(r.id.to_ascii_lowercase()))
        .map(|r| {
            let target = [
                r.namespace.unwrap_or_default(),
                r.catalog.unwrap_or_default(),
                r.id.clone(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(":");
            Game {
                id: format!("epic-{}", r.id),
                appid: Some(r.id),
                title: r.title,
                source: GameSource::Epic,
                shelf_id: "new".to_string(),
                installed: false,
                exe_path: None,
                launch_args: Some(target),
                install_dir: None,
                size_bytes: 0,
                steam_minutes: 0,
                last_played: 0,
                cover_path: None,
                cover_url: r.cover,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            }
        })
        .collect()
}

pub const EPIC_LOGIN_URL: &str = "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode";
pub const GOG_LOGIN_URL: &str = "https://auth.gog.com/auth?client_id=46899977096215655&redirect_uri=https%3A%2F%2Fembed.gog.com%2Fon_login_success%3Forigin%3Dclient&response_type=code&layout=client2";
pub const STEAM_LOGIN_URL: &str = "https://steamcommunity.com/login/home/?goto=my%2Fgames%2F%3Ftab%3Dall";
const GOG_CLIENT_ID: &str = "46899977096215655";
const GOG_REDIRECT_URI: &str = "https://embed.gog.com/on_login_success?origin=client";

#[cfg(windows)]
fn hide_console(cmd: &mut tokio::process::Command) {
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_console(_cmd: &mut tokio::process::Command) {}

pub fn extract_epic_auth_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.contains("://") && !trimmed.starts_with('{') {
        if !super::store_auth::trusted_origin(crate::model::StoreAuthProvider::Epic, trimmed) {
            return None;
        }
        let url = reqwest::Url::parse(trimmed).ok()?;
        return url.query_pairs().find(|(k, v)| matches!(k.as_ref(), "code" | "authorizationCode") && !v.is_empty())
            .map(|(_, v)| v.into_owned());
    }
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(code) = val.get("authorizationCode").and_then(|v| v.as_str()) {
            let clean = code.trim().trim_matches('"');
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    if trimmed.contains(['?', '#', '&']) { return None; }
    let clean = trimmed.trim_matches('"').trim();
    if !clean.is_empty()
        && !clean.chars().any(|c| c.is_whitespace() || c == '{' || c == '}')
    {
        Some(clean.to_string())
    } else {
        None
    }
}

pub fn extract_gog_auth_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.contains("://") && !trimmed.starts_with('{') {
        if !super::store_auth::trusted_origin(crate::model::StoreAuthProvider::Gog, trimmed) {
            return None;
        }
        let url = reqwest::Url::parse(trimmed).ok()?;
        return url.query_pairs().find(|(k, v)| matches!(k.as_ref(), "code" | "authorizationCode") && !v.is_empty())
            .map(|(_, v)| v.into_owned());
    }
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains(['?', '#', '&']) { return None; }
    let clean = trimmed.trim_matches('"').trim();
    if !clean.is_empty() && !clean.chars().any(|c| c.is_whitespace()) {
        Some(clean.to_string())
    } else {
        None
    }
}

pub fn parse_openxbl_titles(val: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    let mut seen_titles = HashSet::new();
    let Some(arr) = val.get("titles").and_then(|t| t.as_array()) else {
        return rows;
    };
    for entry in arr {
        if let Some(kind) = entry.get("type").and_then(|v| v.as_str()) {
            if !kind.trim().eq_ignore_ascii_case("game") {
                continue;
            }
        }
        let id = entry
            .get("titleId")
            .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_u64().map(|n| n.to_string())))
            .unwrap_or_default();
        let title = entry
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if id.trim().is_empty() || title.is_empty() {
            continue;
        }
        if !seen_titles.insert(id.trim().to_owned()) {
            continue;
        }
        let cover = entry
            .get("displayImage")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        rows.push(serde_json::json!({
            "id": id.trim(),
            "title": title,
            "cover": cover,
        }));
    }
    rows
}

fn title_slug_id(title: &str, idx: usize) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        format!("item-{idx}")
    } else {
        format!("{slug}-{idx}")
    }
}

pub fn parse_imported_owned_json(raw: &str) -> Result<Vec<serde_json::Value>, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid JSON file: {e}"))?;
    let arr = val
        .as_array()
        .or_else(|| val.get("rows").and_then(|v| v.as_array()))
        .or_else(|| val.get("games").and_then(|v| v.as_array()))
        .ok_or_else(|| {
            "Expected a JSON array of titles or an object with a \"games\" or \"rows\" array."
                .to_string()
        })?;

    let mut rows = Vec::new();
    let mut seen_titles = HashSet::new();
    for (idx, item) in arr.iter().enumerate() {
        let (id, title, cover) = if let Some(s) = item.as_str() {
            let t = s.trim().to_string();
            (title_slug_id(&t, idx), t, None)
        } else {
            let t = item
                .get("title")
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let raw_id = item
                .get("id")
                .or_else(|| item.get("appid"))
                .or_else(|| item.get("productId"))
                .or_else(|| item.get("titleId"))
                .and_then(|v| {
                    v.as_str()
                        .map(|s| s.trim().to_string())
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| title_slug_id(&t, idx));
            let c = item
                .get("cover")
                .or_else(|| item.get("coverUrl"))
                .or_else(|| item.get("displayImage"))
                .or_else(|| item.get("image"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            (raw_id, t, c)
        };
        if title.is_empty() || is_addon_record(item) || !seen_titles.insert(id.clone()) {
            continue;
        }
        rows.push(serde_json::json!({
            "id": id,
            "title": title,
            "dlc": super::dlc::children(item,false),
            "cover": cover,
        }));
    }

    if rows.is_empty() {
        return Err("No valid game titles were found in this JSON file.".to_string());
    }
    Ok(rows)
}

pub fn is_epic_session_saved() -> bool {
    storage::data_dir()
        .join("epic-connection")
        .join("config")
        .join("user.json")
        .exists()
}

pub fn is_epic_connected() -> bool {
    is_epic_session_saved()
}

pub fn is_gog_connected() -> bool {
    storage::data_dir()
        .join("gog-connection")
        .join("token.json")
        .exists()
}

pub fn owned_snapshot_count(source: GameSource) -> usize {
    let path = match source {
        GameSource::Epic => storage::data_dir().join("epic-connection").join("owned.json"),
        GameSource::Gog => storage::data_dir().join("gog-owned.json"),
        GameSource::Xbox => storage::data_dir().join("xbox-owned.json"),
        GameSource::Ubisoft => storage::data_dir().join("ubisoft-owned.json"),
        GameSource::Ea => storage::data_dir().join("ea-owned.json"),
        _ => return 0,
    };
    scan_json_owned_snapshot(&path).len()
}

pub fn scan_installed_gog(stores: &StoresConfig) -> Vec<Game> {
    if !stores.gog {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    for reg_path in [
        r"SOFTWARE\WOW6432Node\GOG.com\Games",
        r"SOFTWARE\GOG.com\Games",
    ] {
        let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(reg_path) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            let Ok(sub) = root.open_subkey(&key_name) else {
                continue;
            };
            let Ok(title) = sub.get_value::<String, _>("gameName") else {
                continue;
            };
            let exe: Option<String> = sub.get_value("exe").ok();
            let path: Option<String> = sub.get_value("path").ok();
            let Some(exe) = installed::gog_exe(path.as_deref(), exe.as_deref()) else { continue };
            if seen.insert(key_name.clone()) {
                games.push(Game {
                    id: format!("gog-{key_name}"),
                    appid: Some(key_name),
                    title,
                    source: GameSource::Gog,
                    shelf_id: "pc".to_string(),
                    installed: true,
                    exe_path: Some(exe),
                    launch_args: None,
                    install_dir: path,
                    size_bytes: 0,
                    steam_minutes: 0,
                    last_played: 0,
                    cover_path: None,
                    cover_url: None,
                    hero_path: None,
                    hero_url: None,
                    info: GameInfo::default(),
                });
            }
        }
    }
    games
}

pub fn scan_installed_ubisoft(stores: &StoresConfig) -> Vec<Game> {
    if !stores.ubisoft {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    for reg_path in [
        r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
        r"SOFTWARE\Ubisoft\Launcher\Installs",
    ] {
        let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(reg_path) else {
            continue;
        };
        for id in root.enum_keys().flatten() {
            let Ok(sub) = root.open_subkey(&id) else {
                continue;
            };
            let Ok(dir) = sub.get_value::<String, _>("InstallDir") else {
                continue;
            };
            let pb = PathBuf::from(&dir);
            let Some(exe) = verified_exe(&pb, None) else { continue };
            if !seen.insert(id.clone()) { continue; }
            let title = pb
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Ubisoft Game")
                .to_string();
            games.push(Game {
                id: format!("uplay-{id}"),
                appid: Some(id),
                title,
                source: GameSource::Ubisoft,
                shelf_id: "pc".to_string(),
                installed: true,
                exe_path: Some(exe),
                launch_args: None,
                install_dir: Some(dir),
                size_bytes: 0,
                steam_minutes: 0,
                last_played: 0,
                cover_path: None,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            });
        }
    }
    games
}

pub fn scan_installed_ea(stores: &StoresConfig) -> Vec<Game> {
    if !stores.ea {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_dirs = HashSet::new();
    for reg_path in [
        r"SOFTWARE\WOW6432Node\Electronic Arts",
        r"SOFTWARE\Electronic Arts",
        r"SOFTWARE\EA Games",
    ] {
        let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(reg_path) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            if key_name.eq_ignore_ascii_case("EA Desktop")
                || key_name.eq_ignore_ascii_case("EA App")
                || key_name.eq_ignore_ascii_case("Origin")
            {
                continue;
            }
            let Ok(sub) = root.open_subkey(&key_name) else {
                continue;
            };
            let dir = sub
                .get_value::<String, _>("Install Dir")
                .or_else(|_| sub.get_value::<String, _>("InstallDir"))
                .or_else(|_| sub.get_value::<String, _>("InstallLocation"))
                .ok();
            let Some(dir) = dir else {
                continue;
            };
            let pb = PathBuf::from(&dir);
            if !pb.is_absolute() || !pb.is_dir() || !seen_dirs.insert(dir.to_ascii_lowercase()) {
                continue;
            }
            let title = sub
                .get_value::<String, _>("DisplayName")
                .unwrap_or_else(|_| key_name.clone());
            let slug = title
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>();
            let Some(exe)=verified_exe(&pb,None) else{continue};
            let exe_path=Some(exe);
            games.push(Game {
                id: format!("ea-{slug}"),
                appid: None,
                title,
                source: GameSource::Ea,
                shelf_id: "pc".to_string(),
                installed: true,
                exe_path,
                launch_args: None,
                install_dir: Some(dir),
                size_bytes: 0,
                steam_minutes: 0,
                last_played: 0,
                cover_path: None,
                cover_url: None,
                hero_path: None,
                hero_url: None,
                info: GameInfo::default(),
            });
        }
    }
    games
}

pub fn scan_installed_xbox(stores: &StoresConfig) -> Vec<Game> {
    if !stores.xbox {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_ids = HashSet::new();
    for letter in b'C'..=b'Z' {
        let drive = letter as char;
        let root = PathBuf::from(format!(r"{drive}:\XboxGames"));
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let game_dir = entry.path();
            if !game_dir.is_dir() {
                continue;
            }
            let folder_name = game_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if folder_name.eq_ignore_ascii_case("GameSave") || folder_name.is_empty() {
                continue;
            }
            let content_dir = game_dir.join("Content");
            let cfg_path = content_dir.join("MicrosoftGame.config");
            if !cfg_path.exists() {
                continue;
            }
            let Ok(xml) = fs::read_to_string(&cfg_path) else {
                continue;
            };
            let title = extract_xml_attr(&xml, "DefaultDisplayName")
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| folder_name.clone());
            let Some(exe) = installed::xbox_exe(&content_dir, &xml) else { continue };
            let exe_path = Some(exe);
            let cover_path = ["Square150x150Logo", "StoreLogo", "SplashScreenImage"]
                .iter()
                .find_map(|attr| {
                    let rel = extract_xml_attr(&xml, attr)?;
                    installed::local_file(&content_dir, &rel)
                });
            let id = format!(
                "xbox-{}",
                folder_name
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>()
            );
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            games.push(Game {
                id,
                appid: None,
                title,
                source: GameSource::Xbox,
                shelf_id: "pc".to_string(),
                installed: true,
                exe_path,
                launch_args: None,
                install_dir: Some(game_dir.to_string_lossy().to_string()),
                size_bytes: 0,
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
    games
}

pub fn slugify_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "game".to_string()
    } else {
        out
    }
}

fn make_installed_game(
    prefix: &str,
    slug_or_id: &str,
    title: String,
    source: GameSource,
    exe_path: Option<String>,
    launch_args: Option<String>,
    install_dir: Option<String>,
    cover_url: Option<String>,
) -> Game {
    Game {
        id: format!("{prefix}-{slug_or_id}"),
        appid: None,
        title,
        source,
        shelf_id: "pc".to_string(),
        installed: true,
        exe_path,
        launch_args,
        install_dir,
        size_bytes: 0,
        steam_minutes: 0,
        last_played: 0,
        cover_path: None,
        cover_url,
        hero_path: None,
        hero_url: None,
        info: GameInfo::default(),
    }
}

pub fn parse_riot_product_install_path(yaml: &str) -> Option<String> {
    for line in yaml.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("product_install_full_path:") {
            let val = rest.trim().trim_matches('"').trim_matches('\'').trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

pub fn scan_installed_minecraft(stores: &StoresConfig) -> Vec<Game> {
    if !stores.minecraft {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_titles = HashSet::new();
    let mut mc_found = false;

    for letter in b'C'..=b'Z' {
        let drive = letter as char;
        let xbox_mc = PathBuf::from(format!(r"{drive}:\XboxGames\Minecraft Launcher\Content\Minecraft.exe"));
        if xbox_mc.exists() {
            if seen_titles.insert("minecraft".to_string()) {
                games.push(make_installed_game(
                    "mc",
                    "minecraft",
                    "Minecraft".to_string(),
                    GameSource::Minecraft,
                    Some(xbox_mc.to_string_lossy().to_string()),
                    None,
                    Some(format!(r"{drive}:\XboxGames\Minecraft Launcher")),
                    None,
                ));
                mc_found = true;
            }
            break;
        }
    }
    if !mc_found {
        for p in [
            r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe",
            r"C:\Program Files\Minecraft Launcher\MinecraftLauncher.exe",
        ] {
            let pb = PathBuf::from(p);
            if pb.exists() && seen_titles.insert("minecraft".to_string()) {
                games.push(make_installed_game(
                    "mc",
                    "minecraft",
                    "Minecraft".to_string(),
                    GameSource::Minecraft,
                    Some(p.to_string()),
                    None,
                    pb.parent().map(|d| d.to_string_lossy().to_string()),
                    None,
                ));
                mc_found = true;
                break;
            }
        }
    }
    if !mc_found {
        if let Some(la) = std::env::var_os("LOCALAPPDATA") {
            let pkgs = PathBuf::from(la).join("Packages");
            if let Ok(rd) = fs::read_dir(pkgs) {
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("Microsoft.4297127D64EC6_")
                        && seen_titles.insert("minecraft".to_string())
                    {
                        games.push(make_installed_game(
                            "mc",
                            "minecraft",
                            "Minecraft".to_string(),
                            GameSource::Minecraft,
                            Some(format!("shell:AppsFolder\\{name}!Minecraft")),
                            None,
                            None,
                            None,
                        ));
                        break;
                    }
                }
            }
        }
    }

    let mut push_unique = |slug: &str,
                           title: &str,
                           exe: Option<String>,
                           install_dir: Option<String>| {
        if seen_titles.insert(title.to_ascii_lowercase()) {
            games.push(make_installed_game(
                "mc",
                slug,
                title.to_string(),
                GameSource::Minecraft,
                exe,
                None,
                install_dir,
                None,
            ));
        }
    };

    for (folder, title, slug) in [
        ("Minecraft Dungeons", "Minecraft Dungeons", "minecraft-dungeons"),
        ("Minecraft Legends", "Minecraft Legends", "minecraft-legends"),
    ] {
        for letter in b'C'..=b'Z' {
            let drive = letter as char;
            let content = PathBuf::from(format!(r"{drive}:\XboxGames\{folder}\Content"));
            if content.exists() {
                if let Some(exe) = find_primary_exe_in_dir(&content) {
                    push_unique(
                        slug,
                        title,
                        Some(exe),
                        Some(format!(r"{drive}:\XboxGames\{folder}")),
                    );
                    break;
                }
            }
        }
    }

    let la = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut mod_candidates: Vec<(&str, &str, PathBuf)> = vec![
        (
            "prism-launcher",
            "Prism Launcher",
            PathBuf::from(r"C:\Program Files\PrismLauncher\prismlauncher.exe"),
        ),
    ];
    if let Some(ref base) = la {
        mod_candidates.push((
            "prism-launcher",
            "Prism Launcher",
            base.join("Programs").join("PrismLauncher").join("prismlauncher.exe"),
        ));
        mod_candidates.push((
            "modrinth-app",
            "Modrinth App",
            base.join("Modrinth App").join("Modrinth App.exe"),
        ));
        mod_candidates.push((
            "curseforge",
            "CurseForge",
            base.join("Programs").join("CurseForge Windows").join("CurseForge.exe"),
        ));
    }
    for (slug, title, path) in mod_candidates {
        if path.exists() {
            // Keep install_dir None so uninstalling doesn't remove shared mod launchers unexpectedly.
            push_unique(slug, title, Some(path.to_string_lossy().to_string()), None);
        }
    }

    games
}

fn find_rockstar_exe(dir: &std::path::Path) -> Option<String> {
    for preferred in [
        "PlayGTAV.exe",
        "GTA5_Enhanced.exe",
        "GTA5.exe",
        "RDR2.exe",
        "RDR.exe",
        "PlayGTAIV.exe",
        "GTAIV.exe",
        "LANoire.exe",
        "MaxPayne3.exe",
        "Bully.exe",
    ] {
        let candidate = dir.join(preferred);
        if candidate.exists() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    find_primary_exe_in_dir(dir)
}

pub fn scan_installed_rockstar(stores: &StoresConfig) -> Vec<Game> {
    if !stores.rockstar {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_dirs = HashSet::new();
    let mut seen_titles = HashSet::new();

    for reg_path in [
        r"SOFTWARE\WOW6432Node\Rockstar Games",
        r"SOFTWARE\Rockstar Games",
    ] {
        let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(reg_path) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            let kl = key_name.to_ascii_lowercase();
            if kl.contains("launcher") || kl.contains("social club") || kl.contains("sdk") {
                continue;
            }
            let Ok(sub) = root.open_subkey(&key_name) else {
                continue;
            };
            let dir = sub
                .get_value::<String, _>("InstallFolder")
                .or_else(|_| sub.get_value::<String, _>("InstallLocation"))
                .or_else(|_| sub.get_value::<String, _>("Install Dir"))
                .ok()
                .map(|s| s.trim().trim_end_matches('\\').to_string())
                .filter(|s| !s.is_empty());
            let Some(dir) = dir else {
                continue;
            };
            let pb = PathBuf::from(&dir);
            if !pb.is_absolute() || !pb.is_dir() || !seen_dirs.insert(dir.to_ascii_lowercase()) {
                continue;
            }
            let title = sub
                .get_value::<String, _>("DisplayName")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| key_name.clone());
            if !seen_titles.insert(title.to_ascii_lowercase()) {
                continue;
            }
            let exe_path = find_rockstar_exe(&pb);
            let slug = slugify_title(&title);
            games.push(make_installed_game(
                "rstar",
                &slug,
                title,
                GameSource::Rockstar,
                exe_path,
                None,
                Some(dir),
                None,
            ));
        }
    }

    let known_folders = [
        "Grand Theft Auto V",
        "Grand Theft Auto V Enhanced",
        "Red Dead Redemption 2",
        "Red Dead Redemption",
        "Grand Theft Auto IV",
        "GTA III - Definitive Edition",
        "GTA Vice City - Definitive Edition",
        "GTA San Andreas - Definitive Edition",
        "L.A. Noire",
        "Max Payne 3",
        "Bully - Scholarship Edition",
    ];
    for letter in b'C'..=b'Z' {
        let drive = letter as char;
        for base in [
            format!(r"{drive}:\Program Files\Rockstar Games"),
            format!(r"{drive}:\Rockstar Games"),
        ] {
            for folder in &known_folders {
                let pb = PathBuf::from(&base).join(folder);
                if !pb.exists() {
                    continue;
                }
                let dir = pb.to_string_lossy().to_string();
                if !seen_dirs.insert(dir.to_ascii_lowercase())
                    || !seen_titles.insert(folder.to_ascii_lowercase())
                {
                    continue;
                }
                let exe_path = find_rockstar_exe(&pb);
                if exe_path.is_none() {
                    continue;
                }
                let slug = slugify_title(folder);
                games.push(make_installed_game(
                    "rstar",
                    &slug,
                    (*folder).to_string(),
                    GameSource::Rockstar,
                    exe_path,
                    None,
                    Some(dir),
                    None,
                ));
            }
        }
    }

    games
}

pub fn scan_installed_battlenet(stores: &StoresConfig) -> Vec<Game> {
    if !stores.battlenet {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_dirs = HashSet::new();
    let mut seen_titles = HashSet::new();
    let known_keys = [
        "overwatch",
        "diablo iv",
        "diablo iii",
        "diablo ii",
        "world of warcraft",
        "hearthstone",
        "starcraft",
        "heroes of the storm",
        "call of duty",
        "warcraft",
    ];

    for (hive, path) in [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ] {
        let Ok(root) = RegKey::predef(hive).open_subkey(path) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            let Ok(sub) = root.open_subkey(&key_name) else {
                continue;
            };
            let title = sub
                .get_value::<String, _>("DisplayName")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_default();
            if title.is_empty() {
                continue;
            }
            let title_low = title.to_ascii_lowercase();
            if title_low == "battle.net" || title_low.contains("battle.net desktop") || title_low.contains("agent") {
                continue;
            }
            let pub_low = sub
                .get_value::<String, _>("Publisher")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let key_low = key_name.to_ascii_lowercase();
            let is_blizzard = pub_low.contains("blizzard")
                || pub_low.contains("battle.net")
                || known_keys.iter().any(|k| key_low.contains(k) || title_low == *k);
            if !is_blizzard {
                continue;
            }
            let dir = sub
                .get_value::<String, _>("InstallLocation")
                .ok()
                .map(|s| s.trim().trim_matches('"').trim_end_matches('\\').to_string())
                .filter(|s| !s.is_empty());
            let Some(dir) = dir else {
                continue;
            };
            let pb = PathBuf::from(&dir);
            if !pb.is_absolute() || !pb.is_dir() || !seen_dirs.insert(dir.to_ascii_lowercase()) {
                continue;
            }
            if !seen_titles.insert(title_low) {
                continue;
            }
            let exe_path = find_primary_exe_in_dir(&pb);
            let slug = slugify_title(&title);
            games.push(make_installed_game(
                "bnet",
                &slug,
                title,
                GameSource::BattleNet,
                exe_path,
                None,
                Some(dir),
                None,
            ));
        }
    }

    games
}

pub fn scan_installed_riot(stores: &StoresConfig) -> Vec<Game> {
    if !stores.riot {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_titles = HashSet::new();

    let riot_json = PathBuf::from(r"C:\ProgramData\Riot Games\RiotClientInstalls.json");
    let rc_exe = fs::read_to_string(&riot_json)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| {
            v.get("rc_default")
                .or_else(|| v.get("rc_live"))
                .and_then(|s| s.as_str())
                .map(str::to_string)
        })
        .filter(|p| PathBuf::from(p).exists());

    let products = [
        ("valorant.live", "VALORANT", "VALORANT", "valorant"),
        (
            "league_of_legends.live",
            "League of Legends",
            "League of Legends",
            "league_of_legends",
        ),
        ("bacon.live", "LoR", "Legends of Runeterra", "bacon"),
        ("lion.live", "2XKO", "2XKO", "lion"),
    ];

    for (meta_dir, folder_name, title, product_id) in products {
        let mut install_dir: Option<PathBuf> = None;
        for cfg_name in [
            format!("{meta_dir}.product_settings.yaml"),
            format!("{product_id}.live.product_settings.yaml"),
        ] {
            let meta_path = PathBuf::from(r"C:\ProgramData\Riot Games\Metadata")
                .join(meta_dir)
                .join(cfg_name);
            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Some(p) = parse_riot_product_install_path(&raw) {
                    let pb = PathBuf::from(&p);
                    if pb.exists() {
                        install_dir = Some(pb);
                        break;
                    }
                }
            }
        }
        if install_dir.is_none() {
            for letter in b'C'..=b'Z' {
                let drive = letter as char;
                let pb = PathBuf::from(format!(r"{drive}:\Riot Games\{folder_name}"));
                if pb.exists() {
                    install_dir = Some(pb);
                    break;
                }
            }
        }
        let Some(dir_pb) = install_dir else {
            continue;
        };
        if !seen_titles.insert(title.to_ascii_lowercase()) {
            continue;
        }
        let (exe_path, launch_args) = if let Some(ref rc) = rc_exe {
            (
                Some(rc.clone()),
                Some(format!("--launch-product={product_id} --launch-patchline=live")),
            )
        } else {
            (find_primary_exe_in_dir(&dir_pb), None)
        };
        games.push(make_installed_game(
            "riot",
            product_id,
            title.to_string(),
            GameSource::Riot,
            exe_path,
            launch_args,
            Some(dir_pb.to_string_lossy().to_string()),
            None,
        ));
    }

    games
}

pub fn scan_installed_hoyoplay(stores: &StoresConfig) -> Vec<Game> {
    if !stores.hoyoplay {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen_titles = HashSet::new();

    let specs: &[(&str, &[&str])] = &[
        (
            "Genshin Impact",
            &["Genshin Impact game/GenshinImpact.exe", "GenshinImpact.exe"],
        ),
        ("Honkai: Star Rail", &["StarRail.exe", "Games/StarRail.exe"]),
        ("Zenless Zone Zero", &["ZenlessZoneZero.exe"]),
        ("Honkai Impact 3rd", &["BH3.exe", "Games/BH3.exe"]),
    ];

    let mut try_base_dir = |base: &std::path::Path| {
        for (title, rels) in specs {
            if seen_titles.contains(&title.to_ascii_lowercase()) {
                continue;
            }
            for rel in *rels {
                let exe = base.join(rel);
                if exe.exists() {
                    seen_titles.insert(title.to_ascii_lowercase());
                    let slug = slugify_title(title);
                    games.push(make_installed_game(
                        "hoyo",
                        &slug,
                        (*title).to_string(),
                        GameSource::HoyoPlay,
                        Some(exe.to_string_lossy().to_string()),
                        None,
                        Some(base.to_string_lossy().to_string()),
                        None,
                    ));
                    break;
                }
            }
        }
    };

    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for reg_root in [
            r"Software\Cognosphere\HYP",
            r"Software\miHoYo\HYP",
            r"Software\Cognosphere\Star Rail",
            r"Software\miHoYo\Genshin Impact",
        ] {
            let Ok(root) = RegKey::predef(hive).open_subkey(reg_root) else {
                continue;
            };
            if let Ok(p) = root
                .get_value::<String, _>("GameInstallPath")
                .or_else(|_| root.get_value::<String, _>("InstallPath"))
            {
                let pb = PathBuf::from(&p);
                if pb.exists() {
                    try_base_dir(&pb);
                }
            }
            for key_name in root.enum_keys().flatten() {
                if let Ok(sub) = root.open_subkey(&key_name) {
                    if let Ok(p) = sub
                        .get_value::<String, _>("GameInstallPath")
                        .or_else(|_| sub.get_value::<String, _>("InstallPath"))
                    {
                        let pb = PathBuf::from(&p);
                        if pb.exists() {
                            try_base_dir(&pb);
                        }
                    }
                }
            }
        }
    }

    for letter in b'C'..=b'Z' {
        let drive = letter as char;
        for base_dir in [
            format!(r"{drive}:\HoYoPlay\games"),
            format!(r"{drive}:\Program Files\HoYoPlay\games"),
            format!(r"{drive}:\Program Files\Genshin Impact"),
            format!(r"{drive}:\Program Files\Star Rail"),
            format!(r"{drive}:\Program Files\ZenlessZoneZero Game"),
        ] {
            let base = PathBuf::from(&base_dir);
            if !base.exists() {
                continue;
            }
            try_base_dir(&base);
            if let Ok(rd) = fs::read_dir(&base) {
                for sub in rd.flatten() {
                    if sub.path().is_dir() {
                        try_base_dir(&sub.path());
                    }
                }
            }
        }
    }

    games
}

pub fn scan_installed_itch(stores: &StoresConfig) -> Vec<Game> {
    if !stores.itch {
        return Vec::new();
    }
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return Vec::new();
    };
    let db_path = PathBuf::from(appdata).join("itch").join("db").join("butler.db");
    if !db_path.exists() {
        return Vec::new();
    }
    let rows = read_itch_butler_sqlite_rows(&db_path).unwrap_or_default();
    let mut games = Vec::new();
    let mut seen_dirs = HashSet::new();
    for (id, title, cover_url, loc_path, folder) in rows {
        let folder_pb = PathBuf::from(&folder);
        let dir_pb = if folder_pb.is_absolute() {
            folder_pb
        } else {
            PathBuf::from(&loc_path).join(&folder)
        };
        if !dir_pb.exists() {
            continue;
        }
        let dir_str = dir_pb.to_string_lossy().to_string();
        if !seen_dirs.insert(dir_str.to_ascii_lowercase()) {
            continue;
        }
        let exe_path = find_primary_exe_in_dir(&dir_pb);
        let cov = if cover_url.starts_with("http://") || cover_url.starts_with("https://") {
            Some(cover_url)
        } else {
            None
        };
        games.push(make_installed_game(
            "itch",
            &id,
            title,
            GameSource::Itch,
            exe_path,
            None,
            Some(dir_str),
            cov,
        ));
    }
    games
}

pub fn extract_xml_attr(xml: &str, attr: &str) -> Option<String> {
    let pat = format!("{attr}=\"");
    let pos = xml.find(&pat)? + pat.len();
    let end = xml[pos..].find('"')? + pos;
    Some(xml[pos..end].trim().to_string())
}

pub fn custom_id(id:&str)->String{
    if id.starts_with("custom-") || id.starts_with("manual-owned-"){id.to_owned()}else{format!("custom-{id}")}
}
pub fn build_custom_games(cfg: &AppConfig) -> Vec<Game> {
    let pub_sources = storage::load_publisher_sources();
    let mut games = Vec::new();
    for cg in &cfg.custom_games {
        let gid = custom_id(&cg.id);
        let is_uninstalled = cg.uninstalled || cg.exe.trim().is_empty();
        let executable=cfg.ui.custom_exes.get(&gid).filter(|s|!s.trim().is_empty()).unwrap_or(&cg.exe);
        let present=!is_uninstalled && std::path::Path::new(executable).is_file();
        let cover = find_custom_cover(&gid, cg);
        let pub_meta = pub_sources.get(&gid);
        let overview = pub_meta.and_then(|p| match cfg.language {
            crate::model::Lang::En => p.en.as_ref().map(|x| x.text.clone()),
            crate::model::Lang::It => p.it.as_ref().map(|x| x.text.clone()),
        });
        let source_url = pub_meta.and_then(|p| match cfg.language {
            crate::model::Lang::En => p.en.as_ref().and_then(|x| x.url.clone()),
            crate::model::Lang::It => p.it.as_ref().and_then(|x| x.url.clone()),
        });
        let year = pub_meta.and_then(|p| p.year).map(|y| y.to_string());
        let install_dir = (!is_uninstalled)
            .then(|| {
                PathBuf::from(executable)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
            })
            .flatten();

        let shelf_id = if is_uninstalled {
            if cg.shelf.is_empty() || cg.shelf == "pc" {
                "new".to_string()
            } else {
                cg.shelf.clone()
            }
        } else if cg.shelf.is_empty() {
            "pc".to_string()
        } else {
            cg.shelf.clone()
        };
        let t_low = cg.title.to_ascii_lowercase();
        let is_legacy_nintendo = shelf_id == "sw"
            && (t_low.contains("zelda") || t_low.contains("mario") || t_low.contains("metroid"));
        games.push(Game {
            id: gid,
            appid: cg.appid.clone(),
            title: cg.title.clone(),
            source: cg.source,
            shelf_id,
            installed: present,
            exe_path: (!is_uninstalled).then(|| executable.clone()),
            launch_args: if cg.args.trim().is_empty() {
                None
            } else {
                Some(cg.args.clone())
            },
            install_dir,
            size_bytes: 0,
            steam_minutes: 0,
            last_played: 0,
            cover_path: cover,
            cover_url: None,
            hero_path: None,
            hero_url: None,
            info: GameInfo {
                overview,
                release: year.clone(),
                year,
                dev: is_legacy_nintendo.then(|| "Nintendo".to_string()),
                pub_name: is_legacy_nintendo.then(|| "Nintendo".to_string()),
                genres: is_legacy_nintendo.then(|| "Action; Adventure".to_string()),
                shots: Vec::new(),
                source_url,
                ..Default::default()
            },
        });
    }
    games
}

fn find_custom_cover(gid: &str, cg: &CustomGameConfig) -> Option<String> {
    let dir = storage::data_dir().join("pc-covers");
    for ext in ["jpg", "jpeg", "png", "webp"] {
        let p = dir.join(format!("{gid}.{ext}"));
        if p.exists() {
            return Some(p.to_string_lossy().to_string());
        }
        let p2 = dir.join(format!("{}.{ext}", cg.id));
        if p2.exists() {
            return Some(p2.to_string_lossy().to_string());
        }
    }
    None
}

pub async fn connect_steam_browser(steam_path: &str) -> Result<usize, String> {
    // Open user's normal browser to Steam store login/account page, and check local owned snapshot.
    crate::launcher::open_url("https://store.steampowered.com/account/");
    let owned_count = count_steam_owned_files();
    let _ = steam_path;
    if owned_count > 0 {
        Ok(owned_count)
    } else {
        Ok(0)
    }
}

pub fn count_steam_owned_files() -> usize {
    let Ok(entries) = fs::read_dir(storage::data_dir()) else {
        return 0;
    };
    let mut seen = HashSet::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with("owned-") && name.ends_with(".json") {
            if let Ok(raw) = fs::read_to_string(e.path()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(arr) = v.get("games").and_then(|g| g.as_array()) {
                        for item in arr {
                            let id_opt = item
                                .get("id")
                                .or_else(|| item.get("appid"))
                                .and_then(|id| {
                                    id.as_str()
                                        .map(|s| s.trim().to_string())
                                        .or_else(|| id.as_u64().map(|n| n.to_string()))
                                })
                                .filter(|s| !s.is_empty());
                            if let Some(id) = id_opt {
                                seen.insert(id);
                            }
                        }
                    }
                }
            }
        }
    }
    seen.len()
}

pub fn find_legendary_windows_asset(release: &serde_json::Value) -> Option<&str> {
    let assets = release.get("assets")?.as_array()?;
    let find_match = |pred: fn(&str) -> bool| -> Option<&str> {
        assets.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            if pred(&name.to_ascii_lowercase()) {
                a.get("browser_download_url")?.as_str()
            } else {
                None
            }
        })
    };
    find_match(|n| n == "legendary_windows_x64.exe")
        .or_else(|| find_match(|n| n.contains("windows") && n.contains("x64") && n.ends_with(".exe")))
        .or_else(|| find_match(|n| n == "legendary.exe"))
}

pub fn save_steam_web_owned_snapshot(raw_payload: &str) -> Result<(usize, Option<String>), String> {
    let trimmed = raw_payload.trim().strip_prefix("STEAM:").unwrap_or(raw_payload.trim());
    if trimmed.len() == 32 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok((0, Some(trimmed.to_string())));
    }
    let val: serde_json::Value = serde_json::from_str(trimmed)
        .map_err(|_| "Invalid Steam library payload.".to_string())?;
    let api_key = val
        .get("api_key")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit()));
    let steamid = val
        .get("steamid")
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .map(|s| {
            let clean: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            if clean.is_empty() { "local".to_string() } else { clean }
        })
        .unwrap_or_else(|| "local".to_string());

    let Some(arr) = val
        .get("games")
        .or_else(|| val.get("rgGames"))
        .and_then(|g| g.as_array())
    else {
        if api_key.is_some() {
            return Ok((0, api_key));
        }
        return Err("No games found in Steam library response.".to_string());
    };

    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for item in arr {
        let appid = item
            .get("appid")
            .or_else(|| item.get("id"))
            .and_then(|v| {
                v.as_str()
                    .map(|s| s.trim().to_string())
                    .or_else(|| v.as_u64().map(|n| n.to_string()))
            })
            .filter(|s| !s.is_empty());
        let title = item
            .get("name")
            .or_else(|| item.get("title"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let (Some(id), Some(name)) = (appid, title) {
            if crate::downloads::valid_id(&id) && seen.insert(id.clone()) {
                entries.push(serde_json::json!({ "id": id, "title": name }));
            }
        }
    }

    let count = entries.len();
    if count == 0 && api_key.is_none() {
        return Err(
            "Signed in to Steam, but no games were visible. Make sure your Steam profile's Game Details are not private, or rely on automatic offline scanning."
                .to_string(),
        );
    }
    if count > 0 {
        let payload = serde_json::json!({
            "at": chrono::Utc::now().timestamp_millis(),
            "games": entries,
            "source": "webview-sync"
        });
        let out_path = storage::data_dir().join(format!("owned-{steamid}.json"));
        storage::atomic_write_bytes(&out_path, serde_json::to_vec(&payload).unwrap_or_default().as_slice())
            .map_err(|e| e.to_string())?;
    }
    Ok((count, api_key))
}

pub async fn connect_epic_legendary(auth_code: Option<String>) -> Result<usize, String> {
    let root = storage::data_dir().join("epic-connection");
    let cfg_dir = root.join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;
    let user_path = cfg_dir.join("user.json");

    let client = crate::net::Client::builder("store-sync")
        .user_agent("UELauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let mut form_params: Vec<(&str, String)> = vec![("token_type", "eg1".to_string())];
    if let Some(raw_code) = auth_code {
        let code = extract_epic_auth_code(&raw_code).ok_or_else(|| {
            "AUTH_REQUIRED: Epic sign-in failed. Please try signing in again.".to_string()
        })?;
        form_params.push(("grant_type", "authorization_code".to_string()));
        form_params.push(("code", code));
    } else {
        let refresh = crate::privacy::read_session(&user_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| v.get("refresh_token").and_then(|r| r.as_str()).map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "AUTH_REQUIRED: Sign in to Epic Games first.".to_string())?;
        form_params.push(("grant_type", "refresh_token".to_string()));
        form_params.push(("refresh_token", refresh));
    }

    let token_resp = client
        .post("https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/token")
        .header("Authorization", crate::privacy::store_client("epic")?)
        .form(&form_params)
        .send()
        .await
        .map_err(|e| format!("Could not reach Epic account service: {e}"))?;

    if !token_resp.status().is_success() {
        return Err(
            "AUTH_REQUIRED: Epic sign-in expired or failed. Please try signing in again."
                .to_string(),
        );
    }

    let token_json: serde_json::Value = token_resp
        .json()
        .await
        .map_err(|e| format!("Invalid Epic token response: {e}"))?;
    let access_token = token_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "AUTH_REQUIRED: Epic token missing access_token.".to_string())?
        .to_string();
    crate::privacy::save_session(
        &user_path,
        serde_json::to_vec_pretty(&token_json).unwrap_or_default().as_slice(),
    )
    .map_err(|e| e.to_string())?;

    // Paginate Epic Library Service directly in Rust (no external legendary.exe needed)
    let mut library_records: Vec<(String, String, String)> = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..30 {
        let mut req = client
            .get("https://library-service.live.use1a.on.epicgames.com/library/api/public/items?includeMetadata=true")
            .bearer_auth(&access_token);
        if let Some(ref c) = cursor {
            req = req.query(&[("cursor", c.as_str())]);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Epic library fetch failed: {e}"))?;
        if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
            return Err("AUTH_REQUIRED: Epic session expired. Please sign in again.".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("Epic library service returned HTTP {}", resp.status()));
        }
        let page: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(records) = page.get("records").and_then(|r| r.as_array()) {
            for rec in records {
                let app_name = rec
                    .get("appName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let ns = rec
                    .get("namespace")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let cat_id = rec
                    .get("catalogItemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if app_name.is_empty() || ns.is_empty() || cat_id.is_empty() || ns == "ue" {
                    continue;
                }
                library_records.push((app_name.to_string(), ns.to_string(), cat_id.to_string()));
            }
        }
        cursor = page
            .get("responseMetadata")
            .and_then(|m| m.get("nextCursor"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        if cursor.is_none() {
            break;
        }
    }

    // Resolve titles & covers in batches per namespace from Epic Catalog API
    let epic_parents: HashMap<_,_> = library_records.iter().map(|(app,ns,cid)|((ns.clone(),cid.clone()),app.clone())).collect();
    let mut addons=Vec::new();
    let mut by_ns: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (app_name, ns, cat_id) in library_records {
        by_ns.entry(ns).or_default().push((app_name, cat_id));
    }

    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut seen_ids = HashSet::new();
    for (ns, items) in by_ns {
        for chunk in items.chunks(25) {
            let mut pairs: Vec<(&str, &str)> = vec![
                ("includeDLCDetails", "true"),
                ("includeMainGameDetails", "true"),
                ("country", "US"),
                ("locale", "en"),
            ];
            for (_, cid) in chunk {
                pairs.push(("id", cid.as_str()));
            }
            let url = format!(
                "https://catalog-public-service-prod06.ol.epicgames.com/catalog/api/shared/namespace/{ns}/bulk/items"
            );
            let Ok(cat_resp) = client
                .get(&url)
                .query(&pairs)
                .bearer_auth(&access_token)
                .send()
                .await
            else {
                continue;
            };
            let Ok(cat_json) = cat_resp.json::<serde_json::Value>().await else {
                continue;
            };
            for (app_name, cid) in chunk {
                let Some(meta) = cat_json.get(cid) else {
                    continue;
                };
                if let Some(main)=meta.get("mainGameItem").filter(|v|!v.is_null()){
                    if let Some(parent)=main.get("id").and_then(|v|v.as_str())
                        .and_then(|p|epic_parents.get(&(main.get("namespace").and_then(|v|v.as_str()).unwrap_or(&ns).to_owned(),p.to_owned()))){
                        if let Some(title)=meta.get("title").and_then(|v|v.as_str()){
                            addons.push(serde_json::json!({"parentId":parent,"id":cid,"artifact":app_name,"title":title,"owned":true}));
                        }
                    }
                    continue;
                }
                let Some(title) = meta.get("title").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) else {
                    continue;
                };
                let cover = meta
                    .get("keyImages")
                    .and_then(|v| v.as_array())
                    .and_then(|imgs| {
                        imgs.iter()
                            .find(|x| {
                                x["type"]
                                    .as_str()
                                    .map(|t| t == "DieselGameBoxTall" || t == "OfferImageTall" || t.to_ascii_lowercase().contains("tall"))
                                    .unwrap_or(false)
                            })
                            .or_else(|| imgs.first())
                    })
                    .and_then(|x| x.get("url").and_then(|u| u.as_str()))
                    .map(|s| s.to_string());
                if seen_ids.insert(app_name.clone()) {
                    rows.push(serde_json::json!({
                        "id": app_name,
                        "title": title,
                        "store": "epic",
                        "namespace": ns,
                        "catalog": cid,
                        "dlc": super::dlc::children(meta,false),
                        "cover": cover,
                    }));
                }
            }
        }
    }

    let count = rows.len();
    let payload = serde_json::json!({
        "at": chrono::Utc::now().timestamp_millis(),
        "rows": rows,
        "addons": addons,
    });
    storage::atomic_write_bytes(
        &root.join("owned.json"),
        serde_json::to_vec(&payload).unwrap_or_default().as_slice(),
    )
    .map_err(|e| e.to_string())?;
    Ok(count)
}

pub async fn get_epic_access_token() -> Result<(String, String), String> {
    let user_path = storage::data_dir()
        .join("epic-connection")
        .join("config")
        .join("user.json");
    let raw = crate::privacy::read_session(&user_path)
        .map_err(|_| "Sign in to Epic Games in Settings › Game Stores first.".to_string())?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|_| "Epic session file is invalid. Please re-link Epic Games.".to_string())?;
    let account_id = val
        .get("account_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_default();
    let access_ok = val
        .get("expires_at")
        .and_then(|v| v.as_str())
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp() > chrono::Utc::now().timestamp() + 120)
        .unwrap_or(false);
    if access_ok && !account_id.is_empty() {
        if let Some(tok) = val.get("access_token").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            return Ok((tok.to_string(), account_id));
        }
    }
    let refresh = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Epic session expired. Sign in to Epic Games again.".to_string())?
        .to_string();

    let client = crate::net::Client::builder("store-sync")
        .user_agent("UELauncher/11.0.1-14907503+++Portal+Release-Live Windows/10.0.19041.1.256.64bit")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .post("https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/token")
        .header("Authorization", crate::privacy::store_client("epic")?)
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.as_str()),
            ("token_type", "eg1"),
        ])
        .send()
        .await
        .map_err(|e| format!("Could not refresh Epic token: {e}"))?;
    if !resp.status().is_success() {
        return Err("Epic session expired. Please re-link Epic Games in Settings.".to_string());
    }
    let new_val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let tok = new_val
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Epic token refresh did not return access_token.".to_string())?
        .to_string();
    let aid = new_val
        .get("account_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or(account_id);
    if aid.is_empty() {
        return Err("Epic account ID missing from session.".to_string());
    }
    crate::privacy::save_session(
        &user_path,
        serde_json::to_vec_pretty(&new_val).unwrap_or_default().as_slice(),
    ).map_err(|_| "Could not protect the refreshed Epic session.")?;
    Ok((tok, aid))
}

pub fn find_epic_namespace_for_game(appid: Option<&str>, title: &str) -> Option<String> {
    let owned_path = storage::data_dir().join("epic-connection").join("owned.json");
    if let Ok(raw) = fs::read_to_string(&owned_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(rows) = val.get("rows").and_then(|r| r.as_array()) {
                if let Some(aid) = appid {
                    if let Some(ns) = rows.iter().find_map(|r| {
                        let id = r.get("id").and_then(|v| v.as_str())?;
                        if id.eq_ignore_ascii_case(aid) {
                            r.get("namespace").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
                        } else {
                            None
                        }
                    }) {
                        return Some(ns);
                    }
                }
                if let Some(ns) = rows.iter().find_map(|r| {
                    let t = r.get("title").and_then(|v| v.as_str())?;
                    if t.eq_ignore_ascii_case(title) {
                        r.get("namespace").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
                    } else {
                        None
                    }
                }) {
                    return Some(ns);
                }
            }
        }
    }

    let manifest_dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if let Ok(entries) = fs::read_dir(manifest_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("item") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&p) else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
                continue;
            };
            let m_app = v.get("AppName").and_then(|x| x.as_str()).unwrap_or("");
            let m_title = v.get("DisplayName").and_then(|x| x.as_str()).unwrap_or("");
            let matched = appid.is_some_and(|a| m_app.eq_ignore_ascii_case(a))
                || (!title.is_empty() && m_title.eq_ignore_ascii_case(title));
            if matched {
                if let Some(ns) = v
                    .get("CatalogNamespace")
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return Some(ns.to_string());
                }
            }
        }
    }
    None
}

fn normalize_gog_cover(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_string()
    };
    let lower = with_scheme.to_ascii_lowercase();
    if lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
        || lower.ends_with(".webp")
    {
        Some(with_scheme)
    } else {
        Some(format!("{with_scheme}_product_card_v2_mobile_slider_639.jpg"))
    }
}

pub async fn connect_gog_library(auth_code: Option<String>) -> Result<usize, String> {
    let conn_dir = storage::data_dir().join("gog-connection");
    fs::create_dir_all(&conn_dir).map_err(|e| e.to_string())?;
    let token_path = conn_dir.join("token.json");

    let client = crate::net::Client::builder("store-sync")
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let prior_refresh: Option<String> = crate::privacy::read_session(&token_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| {
            v.get("refresh_token")
                .and_then(|r| r.as_str())
                .map(|s| s.to_string())
        })
        .filter(|s| !s.trim().is_empty());

    let client_secret = crate::privacy::store_client("gog")?;
    let token_resp = if let Some(raw_code) = auth_code {
        let code = extract_gog_auth_code(&raw_code).ok_or_else(|| {
            "AUTH_REQUIRED: Invalid GOG sign-in code. Please try signing in again.".to_string()
        })?;
        client
            .post("https://auth.gog.com/token")
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code.as_str()),
                ("redirect_uri", GOG_REDIRECT_URI),
                ("client_id", GOG_CLIENT_ID),
                ("client_secret", client_secret.as_str()),
            ])
            .send()
            .await
            .map_err(|_| "Could not reach GOG authentication service.".to_string())?
    } else {
        let refresh = prior_refresh
            .as_deref()
            .ok_or_else(|| "AUTH_REQUIRED: Sign in to GOG first.".to_string())?;
        client
            .post("https://auth.gog.com/token")
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh),
                ("client_id", GOG_CLIENT_ID),
                ("client_secret", client_secret.as_str()),
            ])
            .send()
            .await
            .map_err(|_| "Could not reach GOG authentication service.".to_string())?
    };

    if !token_resp.status().is_success() {
        return Err(
            "AUTH_REQUIRED: GOG sign-in expired or code is invalid. Please sign in again."
                .to_string(),
        );
    }

    let token_json: serde_json::Value = token_resp
        .json()
        .await
        .map_err(|_| "AUTH_REQUIRED: Invalid GOG token response.".to_string())?;
    let access_token = token_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "AUTH_REQUIRED: GOG sign-in did not return an access token. Please sign in again."
                .to_string()
        })?;
    let refresh_token = token_json
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(prior_refresh);

    let saved_token = serde_json::json!({
        "access_token": access_token,
        "refresh_token": refresh_token,
        "at": chrono::Utc::now().timestamp_millis(),
    });
    crate::privacy::save_session(
        &token_path,
        serde_json::to_vec(&saved_token).unwrap_or_default().as_slice(),
    )
    .map_err(|e| e.to_string())?;

    let games_resp = client
        .get("https://embed.gog.com/user/data/games")
        .bearer_auth(&access_token)
        .send()
        .await
        .map_err(|_| "Could not fetch GOG owned game IDs.".to_string())?;
    if !games_resp.status().is_success() {
        if games_resp.status().as_u16() == 401 || games_resp.status().as_u16() == 403 {
            return Err("AUTH_REQUIRED: GOG session expired. Please sign in again.".to_string());
        }
        return Err(format!("GOG library request failed (HTTP {}).", games_resp.status().as_u16()));
    }

    let games_json: serde_json::Value = games_resp.json().await.map_err(|e| e.to_string())?;
    let owned_ids: Vec<u64> = games_json
        .get("owned")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
    let mut set = tokio::task::JoinSet::new();
    for id in owned_ids {
        let client_c = client.clone();
        let token_c = access_token.clone();
        let sem_c = sem.clone();
        set.spawn(async move {
            let _permit = sem_c.acquire_owned().await.ok()?;
            let url = format!("https://embed.gog.com/account/gameDetails/{id}.json");
            let resp = client_c.get(url).bearer_auth(&token_c).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let detail: serde_json::Value = resp.json().await.ok()?;
            let title = detail
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())?;
            let cover = detail
                .get("image")
                .and_then(|v| v.as_str())
                .and_then(normalize_gog_cover);
            Some(serde_json::json!({
                "id": id.to_string(),
                "title": title,
                "dlc": super::dlc::children(&detail,true),
                "cover": cover,
            }))
        });
    }

    let mut rows = Vec::new();
    while let Some(joined) = set.join_next().await {
        if let Ok(Some(row)) = joined {
            rows.push(row);
        }
    }
    rows.sort_by(|a, b| {
        let ta = a.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let tb = b.get("title").and_then(|v| v.as_str()).unwrap_or("");
        ta.to_ascii_lowercase().cmp(&tb.to_ascii_lowercase())
    });

    let count = rows.len();
    let payload = serde_json::json!({
        "at": chrono::Utc::now().timestamp_millis(),
        "rows": rows,
    });
    storage::atomic_write_bytes(
        &storage::data_dir().join("gog-owned.json"),
        serde_json::to_vec(&payload).unwrap_or_default().as_slice(),
    )
    .map_err(|e| e.to_string())?;
    Ok(count)
}

pub async fn sync_xbox_library(openxbl_key: String) -> Result<usize, String> {
    let key = openxbl_key.trim().to_string();
    if key.is_empty() {
        return Err("KEY_REQUIRED: Enter your free OpenXBL API key first.".to_string());
    }
    let client = crate::net::Client::builder("store-sync")
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get("https://xbl.io/api/v2/player/titleHistory")
        .header("X-Authorization", key)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|_| "Could not reach OpenXBL service.".to_string())?;

    let code = resp.status().as_u16();
    if code == 401 || code == 403 {
        return Err("KEY_REQUIRED: OpenXBL rejected this API key. Please check it at xbl.io.".to_string());
    }
    if !resp.status().is_success() {
        return Err(format!("OpenXBL returned HTTP {code}."));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|_| "Invalid OpenXBL response.".to_string())?;
    let rows = parse_openxbl_titles(&json);
    let count = rows.len();
    let payload = serde_json::json!({
        "at": chrono::Utc::now().timestamp_millis(),
        "rows": rows,
    });
    storage::atomic_write_bytes(
        &storage::data_dir().join("xbox-owned.json"),
        serde_json::to_vec(&payload).unwrap_or_default().as_slice(),
    )
    .map_err(|e| e.to_string())?;
    Ok(count)
}

#[allow(dead_code)]
pub fn import_store_owned_json(
    source: GameSource,
    path: &std::path::Path,
) -> Result<usize, String> {
    let filename = match source {
        GameSource::Ubisoft => "ubisoft-owned.json",
        GameSource::Ea => "ea-owned.json",
        _ => return Err("JSON import is only configured for Ubisoft and EA.".to_string()),
    };
    let raw = fs::read_to_string(path).map_err(|e| format!("Could not read JSON file: {e}"))?;
    let rows = parse_imported_owned_json(&raw)?;
    let addons = super::dlc::imported_children(&raw);
    let count = rows.len();
    let payload = serde_json::json!({
        "at": chrono::Utc::now().timestamp_millis(),
        "rows": rows,
        "addons": addons,
    });
    storage::atomic_write_bytes(
        &storage::data_dir().join(filename),
        serde_json::to_vec(&payload).unwrap_or_default().as_slice(),
    )
    .map_err(|e| e.to_string())?;
    Ok(count)
}

#[derive(Debug, Deserialize)]
struct SimpleOwnedEntry {
    id: String,
    title: String,
    cover: Option<String>,
}

fn push_uninstalled_owned(
    out: &mut Vec<Game>,
    seen_titles: &mut HashSet<String>,
    prefix: &str,
    id: String,
    title: String,
    source: GameSource,
    cover_url: Option<String>,
) {
    let trimmed = title.trim();
    if trimmed.is_empty() || id.trim().is_empty() {
        return;
    }
    let key = format!("{prefix}-{id}");
    if !seen_titles.insert(key) {
        return;
    }
    out.push(Game {
        id: format!("{prefix}-{id}"),
        appid: Some(id),
        title: trimmed.to_string(),
        source,
        shelf_id: "new".to_string(),
        installed: false,
        exe_path: None,
        launch_args: None,
        install_dir: None,
        size_bytes: 0,
        steam_minutes: 0,
        last_played: 0,
        cover_path: None,
        cover_url,
        hero_path: None,
        hero_url: None,
        info: GameInfo::default(),
    });
}

pub(super) fn is_addon_record(item:&serde_json::Value)->bool{
    item.get("mainGameItem").is_some_and(|v| !v.is_null()) ||
    ["isDlc","isDLC","isAddon"].iter().any(|k|item.get(k).and_then(|v|v.as_bool())==Some(true)) ||
    ["type","productType","appType"].iter().filter_map(|k|item.get(k)?.as_str()).any(|s|matches!(s.to_ascii_lowercase().as_str(),"dlc"|"addon"|"add-on"|"expansion"|"downloadable_content"))
}

fn scan_json_owned_snapshot(path: &PathBuf) -> Vec<SimpleOwnedEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
        if let Some(arr) = val.as_array().or_else(||val.get("rows").or_else(|| val.get("games")).and_then(|v| v.as_array())) {
            let mut out = Vec::new();
            for item in arr {
                if is_addon_record(item){continue}
                let id = item
                    .get("id")
                    .or_else(|| item.get("productId"))
                    .or_else(|| item.get("titleId"))
                    .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_u64().map(|n| n.to_string())))
                    .unwrap_or_default();
                let title = item
                    .get("title")
                    .or_else(|| item.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let cover = item
                    .get("cover")
                    .or_else(|| item.get("displayImage"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if !id.is_empty() && !title.is_empty() {
                    out.push(SimpleOwnedEntry { id, title, cover });
                }
            }
            return out;
        }
    }
    Vec::new()
}

/// Use only the linked or explicitly imported snapshot. Arbitrary cache files can be store listings.
pub fn scan_owned_uninstalled_gog(
    stores: &StoresConfig,
    installed_ids: &HashSet<String>,
) -> Vec<Game> {
    if !stores.gog {
        return Vec::new();
    }
    let mut seen = installed_ids.clone();
    let mut out = Vec::new();

    for e in scan_json_owned_snapshot(&storage::data_dir().join("gog-owned.json")) {
        push_uninstalled_owned(&mut out, &mut seen, "gog", e.id, e.title, GameSource::Gog, e.cover);
    }
    out
}

/// Use only the linked or explicitly imported snapshot. Arbitrary cache files can be store listings.
pub fn scan_owned_uninstalled_xbox(
    stores: &StoresConfig,
    installed_ids: &HashSet<String>,
) -> Vec<Game> {
    if !stores.xbox {
        return Vec::new();
    }
    let mut seen = installed_ids.clone();
    let mut out = Vec::new();
    for e in scan_json_owned_snapshot(&storage::data_dir().join("xbox-owned.json")) {
        push_uninstalled_owned(&mut out, &mut seen, "xbox", e.id, e.title, GameSource::Xbox, e.cover);
    }
    out
}

/// Use only the linked or explicitly imported snapshot. Arbitrary cache files can be store listings.
pub fn scan_owned_uninstalled_ubisoft(
    stores: &StoresConfig,
    installed_ids: &HashSet<String>,
) -> Vec<Game> {
    if !stores.ubisoft {
        return Vec::new();
    }
    let mut seen = installed_ids.clone();
    let mut out = Vec::new();
    for e in scan_json_owned_snapshot(&storage::data_dir().join("ubisoft-owned.json")) {
        push_uninstalled_owned(
            &mut out,
            &mut seen,
            "uplay",
            e.id,
            e.title,
            GameSource::Ubisoft,
            e.cover,
        );
    }
    out
}

/// Use only the linked or explicitly imported snapshot. Arbitrary cache files can be store listings.
pub fn scan_owned_uninstalled_ea(
    stores: &StoresConfig,
    installed_ids: &HashSet<String>,
) -> Vec<Game> {
    if !stores.ea {
        return Vec::new();
    }
    let mut seen = installed_ids.clone();
    let mut out = Vec::new();
    for e in scan_json_owned_snapshot(&storage::data_dir().join("ea-owned.json")) {
        push_uninstalled_owned(&mut out, &mut seen, "ea", e.id, e.title, GameSource::Ea, e.cover);
    }
    out
}

/// Clears saved OAuth credentials and synced snapshot for a linked store.
pub fn unlink_store_account(provider: StoreAuthProvider) -> Result<(), String> {
    let dir = storage::data_dir();
    match provider {
        StoreAuthProvider::Epic => {
            for p in [
                dir.join("epic-connection").join("config").join("user.json"),
                dir.join("epic-connection").join("owned.json"),
            ] {
                if let Err(e) = fs::remove_file(&p) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return Err(e.to_string());
                    }
                }
            }
        }
        StoreAuthProvider::Gog => {
            for p in [
                dir.join("gog-connection").join("token.json"),
                dir.join("gog-owned.json"),
            ] {
                if let Err(e) = fs::remove_file(&p) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return Err(e.to_string());
                    }
                }
            }
        }
        StoreAuthProvider::Steam => {
            if let Ok(entries) = fs::read_dir(&dir) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with("owned-") && name.ends_with(".json") {
                        fs::remove_file(e.path()).map_err(|_| "Cannot remove local Steam snapshot.")?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn merge_and_save_owned_snapshot(
    source: GameSource,
    new_rows: Vec<(String, String, Option<String>)>,
) -> Result<usize, String> {
    let filename = match source {
        GameSource::Ubisoft => "ubisoft-owned.json",
        GameSource::Ea => "ea-owned.json",
        _ => return Err("Unsupported store snapshot target.".to_string()),
    };
    let path = storage::data_dir().join(filename);
    let existing = scan_json_owned_snapshot(&path);
    let mut seen_titles: HashSet<String> = existing
        .iter()
        .map(|e| e.id.trim().to_owned())
        .collect();
    let mut rows: Vec<serde_json::Value> = existing
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "title": e.title,
                "cover": e.cover,
            })
        })
        .collect();

    let mut added = 0usize;
    for (id, title, cover) in new_rows {
        let clean_title = title.trim().to_string();
        let clean_id = id.trim().to_string();
        if clean_title.is_empty() || clean_id.is_empty() {
            continue;
        }
        if seen_titles.insert(clean_id.clone()) {
            rows.push(serde_json::json!({
                "id": clean_id,
                "title": clean_title,
                "cover": cover,
            }));
            added += 1;
        }
    }

    if added > 0 || !path.exists() {
        let payload = serde_json::json!({
            "at": chrono::Utc::now().timestamp_millis(),
            "rows": rows,
        });
        storage::atomic_write_bytes(
            &path,
            serde_json::to_vec(&payload).unwrap_or_default().as_slice(),
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(added)
}

/// Locates Playnite's local library directory on Windows (`%APPDATA%\Playnite\library`
/// or `%LOCALAPPDATA%\Playnite\library`).
pub fn detect_playnite_library_dir() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(ap) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(ap).join("Playnite").join("library"));
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(la).join("Playnite").join("library"));
    }
    roots
        .into_iter()
        .find(|p| p.join("games").is_dir() || p.join("games.db").is_file())
}

pub fn parse_playnite_library_dir(
    lib_dir: &std::path::Path,
) -> Result<
    (
        Vec<(String, String, Option<String>)>,
        Vec<(String, String, Option<String>)>,
    ),
    String,
> {
    let games_dir = lib_dir.join("games");
    if !games_dir.is_dir() {
        if lib_dir.join("games.db").is_file() {
            return Err(
                "Playnite legacy database detected — open Playnite once or update to Playnite 9/10."
                    .to_string(),
            );
        }
        return Err("Playnite library folder not found.".to_string());
    }

    let mut source_names: HashMap<String, String> = HashMap::new();
    if let Ok(entries) = fs::read_dir(lib_dir.join("sources")) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let (Some(id), Some(name)) = (
                        v.get("Id").and_then(|x| x.as_str()),
                        v.get("Name").and_then(|x| x.as_str()),
                    ) {
                        source_names.insert(id.to_ascii_lowercase(), name.to_ascii_lowercase());
                    }
                }
            }
        }
    }

    const PLAYNITE_UBISOFT_PLUGIN: &str = "c2f038e5-8b92-4877-91f1-da9094155fc5";
    const PLAYNITE_EA_PLUGIN: &str = "85dd7072-2f20-4e76-a007-41035e390724";

    let mut ubi_rows = Vec::new();
    let mut ea_rows = Vec::new();
    let entries = fs::read_dir(&games_dir)
        .map_err(|e| format!("Could not read Playnite games folder: {e}"))?;

    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&p) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if v.get("Hidden").and_then(|x| x.as_bool()).unwrap_or(false) {
            continue;
        }
        let title = v
            .get("Name")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if title.is_empty() {
            continue;
        }

        let plugin_id = v
            .get("PluginId")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let src_name = v
            .get("SourceId")
            .and_then(|x| x.as_str())
            .map(|id| id.trim().to_ascii_lowercase())
            .and_then(|id| source_names.get(&id))
            .map(String::as_str)
            .unwrap_or("");

        let target_store = if plugin_id == PLAYNITE_UBISOFT_PLUGIN
            || src_name.contains("ubisoft")
            || src_name.contains("uplay")
        {
            Some(GameSource::Ubisoft)
        } else if plugin_id == PLAYNITE_EA_PLUGIN
            || src_name == "ea"
            || src_name.contains("ea app")
            || src_name.contains("origin")
            || src_name.contains("electronic arts")
        {
            Some(GameSource::Ea)
        } else {
            None
        };

        let Some(store) = target_store else {
            continue;
        };
        let gid = v
            .get("GameId")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                p.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("playnite")
                    .to_string()
            });
        let cover = v
            .get("CoverImage")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .map(|s| s.to_string());

        match store {
            GameSource::Ubisoft => ubi_rows.push((gid, title, cover)),
            GameSource::Ea => ea_rows.push((gid, title, cover)),
            _ => {}
        }
    }

    Ok((ubi_rows, ea_rows))
}

pub fn import_from_playnite_dir(lib_dir: &std::path::Path) -> Result<(usize, usize), String> {
    let (ubi_rows, ea_rows) = parse_playnite_library_dir(lib_dir)?;
    let ubi_added = if ubi_rows.is_empty() {
        0
    } else {
        merge_and_save_owned_snapshot(GameSource::Ubisoft, ubi_rows)?
    };
    let ea_added = if ea_rows.is_empty() {
        0
    } else {
        merge_and_save_owned_snapshot(GameSource::Ea, ea_rows)?
    };
    Ok((ubi_added, ea_added))
}

pub fn import_from_playnite() -> Result<(usize, usize), String> {
    let dir = detect_playnite_library_dir()
        .ok_or_else(|| "Playnite library folder was not detected on this PC.".to_string())?;
    import_from_playnite_dir(&dir)
}

/// Locates GOG Galaxy 2.0's SQLite database (`galaxy-2.0.db`).
pub fn detect_galaxy_db_path() -> Option<PathBuf> {
    let mut cands = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        cands.push(
            PathBuf::from(pd)
                .join("GOG.com")
                .join("Galaxy")
                .join("storage")
                .join("galaxy-2.0.db"),
        );
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        cands.push(
            PathBuf::from(la)
                .join("GOG.com")
                .join("Galaxy")
                .join("storage")
                .join("galaxy-2.0.db"),
        );
    }
    cands.into_iter().find(|p| p.is_file())
}

/// Maps a GOG Galaxy `GamePieces` row (`releaseKey` + JSON `value`) into `(GameSource, id, title)`.
pub fn classify_galaxy_release_row(
    release_key: &str,
    value_json: &str,
) -> Option<(GameSource, String, String)> {
    let key = release_key.trim();
    let (source, id) = if let Some(rest) = key.strip_prefix("uplay_") {
        (GameSource::Ubisoft, rest.trim())
    } else if let Some(rest) = key
        .strip_prefix("origin_")
        .or_else(|| key.strip_prefix("ea_"))
    {
        (GameSource::Ea, rest.trim())
    } else {
        return None;
    };
    if id.is_empty() {
        return None;
    }

    let val: serde_json::Value = serde_json::from_str(value_json).ok()?;
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .or_else(|| val.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    Some((source, id.to_string(), title))
}

/// Imports Ubisoft Connect and EA App titles from GOG Galaxy 2.0 (`galaxy-2.0.db`)
/// using Windows' built-in `winsqlite3.dll` (zero external crates).
pub fn import_from_galaxy_db(db_path: &std::path::Path) -> Result<(usize, usize), String> {
    if !db_path.is_file() {
        return Err("GOG Galaxy database file not found.".to_string());
    }
    let ts = chrono::Utc::now().timestamp_millis();
    let tmp_base = std::env::temp_dir().join(format!("gameshelf-galaxy-{ts}.db"));
    fs::copy(db_path, &tmp_base)
        .map_err(|e| format!("Could not read GOG Galaxy database: {e}"))?;
    let mut temp_files = vec![tmp_base.clone()];
    for ext in ["-wal", "-shm"] {
        let src_sidecar = PathBuf::from(format!("{}{}", db_path.to_string_lossy(), ext));
        if src_sidecar.is_file() {
            let dst_sidecar = PathBuf::from(format!("{}{}", tmp_base.to_string_lossy(), ext));
            if fs::copy(&src_sidecar, &dst_sidecar).is_ok() {
                temp_files.push(dst_sidecar);
            }
        }
    }

    let res = read_galaxy_sqlite_titles(&tmp_base);
    for f in temp_files {
        let _ = fs::remove_file(f);
    }
    let (ubi_rows, ea_rows) = res?;
    let ubi_added = if ubi_rows.is_empty() {
        0
    } else {
        merge_and_save_owned_snapshot(GameSource::Ubisoft, ubi_rows)?
    };
    let ea_added = if ea_rows.is_empty() {
        0
    } else {
        merge_and_save_owned_snapshot(GameSource::Ea, ea_rows)?
    };
    Ok((ubi_added, ea_added))
}

pub fn import_from_galaxy() -> Result<(usize, usize), String> {
    let path = detect_galaxy_db_path()
        .ok_or_else(|| "GOG Galaxy 2.0 database was not detected on this PC.".to_string())?;
    import_from_galaxy_db(&path)
}

#[cfg(windows)]
fn read_galaxy_sqlite_titles(
    db_file: &std::path::Path,
) -> Result<
    (
        Vec<(String, String, Option<String>)>,
        Vec<(String, String, Option<String>)>,
    ),
    String,
> {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type SqliteOpenV2 = unsafe extern "C" fn(
        filename: *const c_char,
        pp_db: *mut *mut c_void,
        flags: c_int,
        z_vfs: *const c_char,
    ) -> c_int;
    type SqlitePrepareV2 = unsafe extern "C" fn(
        db: *mut c_void,
        z_sql: *const c_char,
        n_byte: c_int,
        pp_stmt: *mut *mut c_void,
        pz_tail: *mut *const c_char,
    ) -> c_int;
    type SqliteStep = unsafe extern "C" fn(p_stmt: *mut c_void) -> c_int;
    type SqliteColumnText =
        unsafe extern "C" fn(p_stmt: *mut c_void, i_col: c_int) -> *const c_char;
    type SqliteFinalize = unsafe extern "C" fn(p_stmt: *mut c_void) -> c_int;
    type SqliteClose = unsafe extern "C" fn(db: *mut c_void) -> c_int;

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;

    let wide_dll: Vec<u16> = "winsqlite3.dll\0".encode_utf16().collect();
    let module = unsafe { LoadLibraryW(wide_dll.as_ptr()) };
    if module.is_null() {
        return Err("Windows SQLite runtime (winsqlite3.dll) is unavailable.".to_string());
    }

    let result = (|| -> Result<_, String> {
        macro_rules! load_sym {
            ($name:literal, $ty:ty) => {{
                let cname = CString::new($name).map_err(|e| e.to_string())?;
                let proc = unsafe { GetProcAddress(module, cname.as_ptr() as *const u8) }
                    .ok_or_else(|| format!("Missing SQLite symbol: {}", $name))?;
                unsafe { std::mem::transmute::<_, $ty>(proc) }
            }};
        }

        let open_v2 = load_sym!("sqlite3_open_v2", SqliteOpenV2);
        let prepare_v2 = load_sym!("sqlite3_prepare_v2", SqlitePrepareV2);
        let step = load_sym!("sqlite3_step", SqliteStep);
        let column_text = load_sym!("sqlite3_column_text", SqliteColumnText);
        let finalize = load_sym!("sqlite3_finalize", SqliteFinalize);
        let close = load_sym!("sqlite3_close", SqliteClose);

        let c_path = CString::new(db_file.to_string_lossy().as_bytes())
            .map_err(|e| format!("Invalid database path: {e}"))?;
        let mut db: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { open_v2(c_path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, std::ptr::null()) };
        if rc != SQLITE_OK || db.is_null() {
            if !db.is_null() {
                unsafe { close(db) };
            }
            return Err("Could not open GOG Galaxy SQLite database.".to_string());
        }

        let sql_titles = CString::new(
            "SELECT gp.releaseKey, gp.value \
             FROM GamePieces gp \
             JOIN GamePieceTypes gpt ON gp.gamePieceTypeId = gpt.id \
             WHERE gpt.type = 'title' \
               AND (gp.releaseKey LIKE 'uplay_%' OR gp.releaseKey LIKE 'origin_%' OR gp.releaseKey LIKE 'ea_%')",
        )
        .unwrap();

        let sql_covers = CString::new(
            "SELECT gp.releaseKey, gp.value \
             FROM GamePieces gp \
             JOIN GamePieceTypes gpt ON gp.gamePieceTypeId = gpt.id \
             WHERE gpt.type = 'originalImages' \
               AND (gp.releaseKey LIKE 'uplay_%' OR gp.releaseKey LIKE 'origin_%' OR gp.releaseKey LIKE 'ea_%')",
        )
        .unwrap();

        let mut covers: HashMap<String, String> = HashMap::new();
        let mut stmt_cov: *mut c_void = std::ptr::null_mut();
        if unsafe {
            prepare_v2(
                db,
                sql_covers.as_ptr(),
                -1,
                &mut stmt_cov,
                std::ptr::null_mut(),
            )
        } == SQLITE_OK
            && !stmt_cov.is_null()
        {
            while unsafe { step(stmt_cov) } == SQLITE_ROW {
                let k_ptr = unsafe { column_text(stmt_cov, 0) };
                let v_ptr = unsafe { column_text(stmt_cov, 1) };
                if !k_ptr.is_null() && !v_ptr.is_null() {
                    let key = unsafe { CStr::from_ptr(k_ptr) }
                        .to_string_lossy()
                        .into_owned();
                    let val_raw = unsafe { CStr::from_ptr(v_ptr) }.to_string_lossy();
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&val_raw) {
                        if let Some(url) = json
                            .get("verticalCover")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                        {
                            covers.insert(key, url.to_string());
                        }
                    }
                }
            }
            unsafe { finalize(stmt_cov) };
        }

        let mut stmt: *mut c_void = std::ptr::null_mut();
        let prep_rc = unsafe {
            prepare_v2(db, sql_titles.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if prep_rc != SQLITE_OK || stmt.is_null() {
            unsafe { close(db) };
            return Err("GOG Galaxy database schema did not match expected tables.".to_string());
        }

        let mut ubi_rows = Vec::new();
        let mut ea_rows = Vec::new();
        while unsafe { step(stmt) } == SQLITE_ROW {
            let k_ptr = unsafe { column_text(stmt, 0) };
            let v_ptr = unsafe { column_text(stmt, 1) };
            if k_ptr.is_null() || v_ptr.is_null() {
                continue;
            }
            let rkey = unsafe { CStr::from_ptr(k_ptr) }
                .to_string_lossy()
                .into_owned();
            let vraw = unsafe { CStr::from_ptr(v_ptr) }.to_string_lossy();
            if let Some((source, id, title)) = classify_galaxy_release_row(&rkey, &vraw) {
                let cov = covers.get(&rkey).cloned();
                match source {
                    GameSource::Ubisoft => ubi_rows.push((id, title, cov)),
                    GameSource::Ea => ea_rows.push((id, title, cov)),
                    _ => {}
                }
            }
        }

        unsafe {
            finalize(stmt);
            close(db);
        }
        Ok((ubi_rows, ea_rows))
    })();

    unsafe { FreeLibrary(module) };
    result
}

#[cfg(not(windows))]
fn read_galaxy_sqlite_titles(
    _db_file: &std::path::Path,
) -> Result<
    (
        Vec<(String, String, Option<String>)>,
        Vec<(String, String, Option<String>)>,
    ),
    String,
> {
    Err("GOG Galaxy SQLite import is only available on Windows.".to_string())
}

#[cfg(windows)]
fn read_itch_butler_sqlite_rows(
    db_file: &std::path::Path,
) -> Result<Vec<(String, String, String, String, String)>, String> {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type SqliteOpenV2 = unsafe extern "C" fn(
        filename: *const c_char,
        pp_db: *mut *mut c_void,
        flags: c_int,
        z_vfs: *const c_char,
    ) -> c_int;
    type SqlitePrepareV2 = unsafe extern "C" fn(
        db: *mut c_void,
        z_sql: *const c_char,
        n_byte: c_int,
        pp_stmt: *mut *mut c_void,
        pz_tail: *mut *const c_char,
    ) -> c_int;
    type SqliteStep = unsafe extern "C" fn(p_stmt: *mut c_void) -> c_int;
    type SqliteColumnText =
        unsafe extern "C" fn(p_stmt: *mut c_void, i_col: c_int) -> *const c_char;
    type SqliteFinalize = unsafe extern "C" fn(p_stmt: *mut c_void) -> c_int;
    type SqliteClose = unsafe extern "C" fn(db: *mut c_void) -> c_int;

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;

    let wide_dll: Vec<u16> = "winsqlite3.dll\0".encode_utf16().collect();
    let module = unsafe { LoadLibraryW(wide_dll.as_ptr()) };
    if module.is_null() {
        return Err("winsqlite3.dll unavailable".to_string());
    }

    let result = (|| -> Result<Vec<(String, String, String, String, String)>, String> {
        macro_rules! load_sym {
            ($name:literal, $ty:ty) => {{
                let cname = CString::new($name).map_err(|e| e.to_string())?;
                let proc = unsafe { GetProcAddress(module, cname.as_ptr() as *const u8) }
                    .ok_or_else(|| format!("Missing SQLite symbol: {}", $name))?;
                unsafe { std::mem::transmute::<_, $ty>(proc) }
            }};
        }

        let open_v2 = load_sym!("sqlite3_open_v2", SqliteOpenV2);
        let prepare_v2 = load_sym!("sqlite3_prepare_v2", SqlitePrepareV2);
        let step = load_sym!("sqlite3_step", SqliteStep);
        let column_text = load_sym!("sqlite3_column_text", SqliteColumnText);
        let finalize = load_sym!("sqlite3_finalize", SqliteFinalize);
        let close = load_sym!("sqlite3_close", SqliteClose);

        let c_path = CString::new(db_file.to_string_lossy().as_bytes())
            .map_err(|e| format!("Invalid butler.db path: {e}"))?;
        let mut db: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { open_v2(c_path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, std::ptr::null()) };
        if rc != SQLITE_OK || db.is_null() {
            if !db.is_null() {
                unsafe { close(db) };
            }
            return Err("Could not open itch butler.db".to_string());
        }

        let mut stmt: *mut c_void = std::ptr::null_mut();
        let sql_a = CString::new(
            "SELECT CAST(g.id AS TEXT), COALESCE(g.title, ''), COALESCE(g.cover_url, ''), COALESCE(il.path, ''), COALESCE(c.install_folder_name, '') \
             FROM caves c \
             JOIN games g ON c.game_id = g.id \
             JOIN install_locations il ON c.install_location_id = il.id",
        )
        .unwrap();
        let sql_b = CString::new(
            "SELECT CAST(g.id AS TEXT), COALESCE(g.title, ''), COALESCE(g.cover_url, ''), COALESCE(il.path, ''), COALESCE(c.install_folder, '') \
             FROM caves c \
             JOIN games g ON c.game_id = g.id \
             JOIN install_locations il ON c.install_location_id = il.id",
        )
        .unwrap();

        let mut prep_rc = unsafe {
            prepare_v2(db, sql_a.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if prep_rc != SQLITE_OK || stmt.is_null() {
            stmt = std::ptr::null_mut();
            prep_rc = unsafe {
                prepare_v2(db, sql_b.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
            };
        }
        if prep_rc != SQLITE_OK || stmt.is_null() {
            unsafe { close(db) };
            return Err("butler.db schema did not match".to_string());
        }

        let read_col = |st: *mut c_void, col: c_int| -> String {
            let ptr = unsafe { column_text(st, col) };
            if ptr.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
            }
        };

        let mut out = Vec::new();
        while unsafe { step(stmt) } == SQLITE_ROW {
            let id = read_col(stmt, 0);
            let title = read_col(stmt, 1);
            let cover = read_col(stmt, 2);
            let loc_path = read_col(stmt, 3);
            let folder = read_col(stmt, 4);
            if !id.is_empty() && !title.trim().is_empty() && !folder.trim().is_empty() {
                out.push((id, title.trim().to_string(), cover, loc_path, folder));
            }
        }

        unsafe {
            finalize(stmt);
            close(db);
        }
        Ok(out)
    })();

    unsafe { FreeLibrary(module) };
    result
}

#[cfg(not(windows))]
fn read_itch_butler_sqlite_rows(
    _db_file: &std::path::Path,
) -> Result<Vec<(String, String, String, String, String)>, String> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_epic_auth_code_handles_raw_json_and_redirect_url() {
        assert!(extract_epic_auth_code("https://other.invalid/?code=fake").is_none());
        assert_eq!(extract_epic_auth_code("abc123def"), Some("abc123def".to_string()));
        assert_eq!(
            extract_epic_auth_code(r#"{"redirectUrl":null,"authorizationCode":"epic9988","sid":null}"#),
            Some("epic9988".to_string())
        );
        assert_eq!(
            extract_epic_auth_code("https://www.epicgames.com/id/api/redirect?code=u7766&state=xyz"),
            Some("u7766".to_string())
        );
        assert_eq!(extract_epic_auth_code("   "), None);
        assert_eq!(extract_epic_auth_code("not a valid code"), None);
    }

    #[test]
    fn extract_gog_auth_code_handles_raw_and_redirect_url() {
        assert!(extract_gog_auth_code("https://other.invalid/?code=fake").is_none());
        assert_eq!(extract_gog_auth_code("gog_code_42"), Some("gog_code_42".to_string()));
        assert_eq!(
            extract_gog_auth_code("https://embed.gog.com/on_login_success?origin=client&code=xyz789&other=1"),
            Some("xyz789".to_string())
        );
        assert_eq!(extract_gog_auth_code(""), None);
    }

    #[test]
    fn parse_openxbl_titles_filters_non_games_and_deduplicates() {
        let sample = serde_json::json!({
            "titles": [
                { "titleId": 123456, "name": "Forza Horizon 5", "type": "Game", "displayImage": "https://img/fh5.jpg" },
                { "titleId": "999", "name": "Xbox Accessories", "type": "App", "displayImage": "https://img/app.jpg" },
                { "titleId": "123456", "name": "forza horizon 5", "type": "Game" },
                { "titleId": "777", "name": "Halo Infinite", "type": "Game" }
            ]
        });
        let rows = parse_openxbl_titles(&sample);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["id"], "123456");
        assert_eq!(rows[0]["title"], "Forza Horizon 5");
        assert_eq!(rows[0]["cover"], "https://img/fh5.jpg");
        assert_eq!(rows[1]["title"], "Halo Infinite");
    }

    #[test]
    fn parse_imported_owned_json_accepts_multiple_shapes() {
        let raw_list = r#"["Rayman Legends", "Assassin's Creed II"]"#;
        let parsed_list = parse_imported_owned_json(raw_list).expect("string array should parse");
        assert_eq!(parsed_list.len(), 2);
        assert_eq!(parsed_list[0]["title"], "Rayman Legends");

        let raw_games = r#"{"games":[{"id":"ub1","title":"Far Cry 3","cover":"https://c/fc3.jpg"}]}"#;
        let parsed_games = parse_imported_owned_json(raw_games).expect("games object should parse");
        assert_eq!(parsed_games.len(), 1);
        assert_eq!(parsed_games[0]["id"], "ub1");

        let raw_rows = r#"{"rows":[{"productId":55,"name":"Mass Effect Legendary Edition"}]}"#;
        let parsed_rows = parse_imported_owned_json(raw_rows).expect("rows object should parse");
        assert_eq!(parsed_rows.len(), 1);
        assert_eq!(parsed_rows[0]["id"], "55");

        assert!(parse_imported_owned_json("{not valid").is_err());
        assert!(parse_imported_owned_json("[]").is_err());
    }

    #[test]
    fn parse_playnite_library_dir_reads_ubisoft_and_ea_and_skips_hidden() {
        let base = std::env::temp_dir().join(format!(
            "gameshelf-playnite-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let games = base.join("games");
        let sources = base.join("sources");
        fs::create_dir_all(&games).unwrap();
        fs::create_dir_all(&sources).unwrap();

        fs::write(
            sources.join("src-ea.json"),
            r#"{"Id":"ea-src-1","Name":"EA App"}"#,
        )
        .unwrap();
        fs::write(
            games.join("g1.json"),
            r#"{"PluginId":"c2f038e5-8b92-4877-91f1-da9094155fc5","GameId":"123","Name":"Assassin's Creed Mirage","Hidden":false}"#,
        )
        .unwrap();
        fs::write(
            games.join("g2.json"),
            r#"{"PluginId":"00000000-0000-0000-0000-000000000000","SourceId":"ea-src-1","GameId":"ea-99","Name":"Dead Space","Hidden":false,"CoverImage":"https://cdn.example/ds.jpg"}"#,
        )
        .unwrap();
        fs::write(
            games.join("g3.json"),
            r#"{"PluginId":"c2f038e5-8b92-4877-91f1-da9094155fc5","GameId":"999","Name":"Hidden Trial","Hidden":true}"#,
        )
        .unwrap();
        fs::write(
            games.join("g4.json"),
            r#"{"PluginId":"cbf91d3b-42ab-4c4b-9e08-000000000000","GameId":"st1","Name":"Portal 2","Hidden":false}"#,
        )
        .unwrap();

        let (ubi, ea) = parse_playnite_library_dir(&base).expect("playnite parse succeeds");
        let _ = fs::remove_dir_all(&base);

        assert_eq!(ubi.len(), 1);
        assert_eq!(ubi[0].0, "123");
        assert_eq!(ubi[0].1, "Assassin's Creed Mirage");
        assert_eq!(ea.len(), 1);
        assert_eq!(ea[0].0, "ea-99");
        assert_eq!(ea[0].1, "Dead Space");
        assert_eq!(ea[0].2.as_deref(), Some("https://cdn.example/ds.jpg"));
    }

    #[test]
    fn classify_galaxy_release_row_handles_uplay_origin_ea_and_ignores_others() {
        assert_eq!(
            classify_galaxy_release_row("uplay_4200", r#"{"title":"Far Cry 6"}"#),
            Some((GameSource::Ubisoft, "4200".to_string(), "Far Cry 6".to_string()))
        );
        assert_eq!(
            classify_galaxy_release_row("origin_OFR:123", r#"{"title":"Mass Effect"}"#),
            Some((GameSource::Ea, "OFR:123".to_string(), "Mass Effect".to_string()))
        );
        assert_eq!(
            classify_galaxy_release_row("ea_777", r#"{"title":"It Takes Two"}"#),
            Some((GameSource::Ea, "777".to_string(), "It Takes Two".to_string()))
        );
        assert_eq!(
            classify_galaxy_release_row("steam_620", r#"{"title":"Portal 2"}"#),
            None
        );
        assert_eq!(
            classify_galaxy_release_row("uplay_4200", r#"{"title":"   "}"#),
            None
        );
    }

    #[test]
    fn find_legendary_windows_asset_matches_renamed_x64_binary() {
        let rel = serde_json::json!({
            "assets": [
                { "name": "legendary_mac_arm64", "browser_download_url": "https://example.com/mac" },
                { "name": "legendary_windows_x64.exe", "browser_download_url": "https://example.com/win64.exe" }
            ]
        });
        assert_eq!(
            find_legendary_windows_asset(&rel),
            Some("https://example.com/win64.exe")
        );
        let fallback_rel = serde_json::json!({
            "assets": [
                { "name": "legendary.exe", "browser_download_url": "https://example.com/legacy.exe" }
            ]
        });
        assert_eq!(
            find_legendary_windows_asset(&fallback_rel),
            Some("https://example.com/legacy.exe")
        );
    }

    #[test]
    fn save_steam_web_owned_snapshot_errors_clearly_when_empty_and_no_key() {
        let err = save_steam_web_owned_snapshot(r#"{"steamid":"76561198000000000","games":[]}"#)
            .expect_err("empty Steam snapshot without API key should return helpful error");
        assert!(err.contains("Game Details are not private"));
    }

    #[test]
    fn slugify_title_and_riot_yaml_parser_work() {
        assert_eq!(slugify_title("Grand Theft Auto V"), "grand-theft-auto-v");
        assert_eq!(slugify_title("Honkai: Star Rail!"), "honkai-star-rail");
        let yaml = "product_install_full_path: \"D:/Riot Games/VALORANT/live\"\nproduct_install_root: \"D:/Riot Games\"";
        assert_eq!(
            parse_riot_product_install_path(yaml).as_deref(),
            Some("D:/Riot Games/VALORANT/live")
        );
    }
}

#[test]
fn discovery_epic_missing_moved_and_outside_manifest(){
    let root=std::env::temp_dir().join(format!("m3-epic-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    let old=root.join("old");
    let new=root.join("new");
    fs::create_dir(&old).unwrap();
    assert!(verified_epic_exe(&old,None).is_none());
    fs::write(old.join("Play.exe"),b"fixture").unwrap();
    assert!(verified_epic_exe(&old,Some("Play.exe")).is_some());
    fs::rename(&old,&new).unwrap();
    assert!(verified_epic_exe(&old,Some("Play.exe")).is_none());
    assert!(verified_epic_exe(&new,Some("Play.exe")).is_some());
    assert!(verified_epic_exe(&new,std::env::current_exe().unwrap().to_str()).is_none());
    fs::remove_file(new.join("Play.exe")).unwrap();
    fs::remove_dir(new).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn discovery_import_filters_addons_and_preserves_distinct_ids(){
    let rows=parse_imported_owned_json(r#"[{"id":"a","title":"Orbit"},{"id":"a","title":"Alias"},
        {"id":"b","title":"Orbit"},{"id":"c","title":"Bonus","type":"dlc"},{"id":"d","title":"Soundtrack","isDlc":true}]"#).unwrap();
    assert_eq!(rows.len(),2);
    assert_eq!(rows[1]["id"],"b");
}
