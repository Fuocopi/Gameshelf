use crate::model::{AppConfig, CustomGameConfig, Game, GameInfo, GameSource, StoresConfig};
use crate::storage;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicManifest {
    app_name: Option<String>,
    display_name: Option<String>,
    install_location: Option<String>,
    launch_executable: Option<String>,
    install_size: Option<u64>,
    #[serde(default)]
    is_incomplete_install: bool,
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

pub fn scan_installed_epic(stores: &StoresConfig) -> Vec<Game> {
    if !stores.epic {
        return Vec::new();
    }
    let mut games = Vec::new();
    let mut seen = HashSet::new();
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
            if m.is_incomplete_install {
                continue;
            }
            let (Some(app_name), Some(title)) = (m.app_name, m.display_name) else {
                continue;
            };
            if title.to_ascii_lowercase().contains("unreal engine") {
                continue;
            }
            if !seen.insert(app_name.clone()) {
                continue;
            }
            let exe_path = m.install_location.as_ref().and_then(|loc| {
                m.launch_executable.as_ref().map(|exe| {
                    PathBuf::from(loc).join(exe).to_string_lossy().to_string()
                })
            });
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
                if app_name.starts_with("UE_") || !seen.insert(app_name.clone()) {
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
                let exe_path = find_primary_exe_in_dir(&loc_pb);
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
    games
}

#[derive(Debug, Deserialize)]
struct EpicOwnedSnapshot {
    #[serde(default)]
    rows: Vec<EpicOwnedRow>,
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
    installed_titles: &HashSet<String>,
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
    let Ok(snap) = serde_json::from_str::<EpicOwnedSnapshot>(&raw) else {
        return Vec::new();
    };
    snap.rows
        .into_iter()
        .filter(|r| !installed_titles.contains(&r.title.to_ascii_lowercase()))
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

pub fn is_epic_connected() -> bool {
    storage::data_dir()
        .join("epic-connection")
        .join("config")
        .join("user.json")
        .exists()
        || storage::data_dir()
            .join("epic-connection")
            .join("owned.json")
            .exists()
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
            if !seen.insert(key_name.clone()) {
                continue;
            }
            let Ok(sub) = root.open_subkey(&key_name) else {
                continue;
            };
            let Ok(title) = sub.get_value::<String, _>("gameName") else {
                continue;
            };
            let exe: Option<String> = sub.get_value("exe").ok();
            let path: Option<String> = sub.get_value("path").ok();
            if exe.as_deref().map(|e| PathBuf::from(e).exists()).unwrap_or(false) {
                games.push(Game {
                    id: format!("gog-{key_name}"),
                    appid: Some(key_name),
                    title,
                    source: GameSource::Gog,
                    shelf_id: "pc".to_string(),
                    installed: true,
                    exe_path: exe,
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
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(sub) = root.open_subkey(&id) else {
                continue;
            };
            let Ok(dir) = sub.get_value::<String, _>("InstallDir") else {
                continue;
            };
            let pb = PathBuf::from(&dir);
            if !pb.exists() {
                continue;
            }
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
                exe_path: None,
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
            if !pb.exists() || !seen_dirs.insert(dir.to_ascii_lowercase()) {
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
            let exe_path = find_primary_exe_in_dir(&pb);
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
            let exe_rel = extract_xml_attr(&xml, "Executable")
                .or_else(|| extract_xml_attr(&xml, "Name"));
            let exe_path = exe_rel
                .as_deref()
                .map(|rel| content_dir.join(rel))
                .filter(|p| p.exists())
                .map(|p| p.to_string_lossy().to_string())
                .or_else(|| find_primary_exe_in_dir(&content_dir));
            let cover_path = ["Square150x150Logo", "StoreLogo", "SplashScreenImage"]
                .iter()
                .find_map(|attr| {
                    let rel = extract_xml_attr(&xml, attr)?;
                    let p = content_dir.join(rel);
                    p.exists().then(|| p.to_string_lossy().to_string())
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

fn find_primary_exe_in_dir(dir: &std::path::Path) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    let mut best: Option<(u64, String)> = None;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() && p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("exe")).unwrap_or(false) {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            if name.contains("unins") || name.contains("crash") || name.contains("redist") {
                continue;
            }
            let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            if best.as_ref().map(|(bs, _)| sz > *bs).unwrap_or(true) {
                best = Some((sz, p.to_string_lossy().to_string()));
            }
        }
    }
    best.map(|(_, path)| path)
}

pub fn extract_xml_attr(xml: &str, attr: &str) -> Option<String> {
    let pat = format!("{attr}=\"");
    let pos = xml.find(&pat)? + pat.len();
    let end = xml[pos..].find('"')? + pos;
    Some(xml[pos..end].trim().to_string())
}

pub fn build_custom_games(cfg: &AppConfig) -> Vec<Game> {
    let pub_sources = storage::load_publisher_sources();
    let mut games = Vec::new();
    for cg in &cfg.custom_games {
        let gid = if cg.id.starts_with("custom-") {
            cg.id.clone()
        } else {
            format!("custom-{}", cg.id)
        };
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
        let install_dir = PathBuf::from(&cg.exe)
            .parent()
            .map(|p| p.to_string_lossy().to_string());

        let shelf_id = if cg.shelf.is_empty() {
            "pc".to_string()
        } else {
            cg.shelf.clone()
        };
        let t_low = cg.title.to_ascii_lowercase();
        let is_legacy_nintendo = shelf_id == "sw"
            && (t_low.contains("zelda") || t_low.contains("mario") || t_low.contains("metroid"));
        games.push(Game {
            id: gid,
            appid: None,
            title: cg.title.clone(),
            source: GameSource::Custom,
            shelf_id,
            installed: true,
            exe_path: Some(cg.exe.clone()),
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
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", "https://store.steampowered.com/account/"])
        .spawn();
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
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with("owned-") && name.ends_with(".json") {
            if let Ok(raw) = fs::read_to_string(e.path()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(arr) = v.get("games").and_then(|g| g.as_array()) {
                        return arr.len();
                    }
                }
            }
        }
    }
    0
}

pub async fn connect_epic_legendary() -> Result<usize, String> {
    let root = storage::data_dir().join("epic-connection");
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let exe = root.join("legendary.exe");

    if !exe.exists() {
        let client = reqwest::Client::builder()
            .user_agent("Gameshelf/1.0")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?;
        let release: serde_json::Value = client
            .get("https://api.github.com/repos/legendary-gl/legendary/releases/latest")
            .send()
            .await
            .map_err(|_| "Could not reach Legendary release service.".to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;

        let asset = release["assets"]
            .as_array()
            .and_then(|arr| arr.iter().find(|a| a["name"].as_str() == Some("legendary.exe")))
            .ok_or_else(|| "legendary.exe release asset not found.".to_string())?;
        let dl_url = asset["browser_download_url"]
            .as_str()
            .ok_or_else(|| "Missing download URL.".to_string())?;
        let bytes = client
            .get(dl_url)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        storage::atomic_write_bytes(&exe, &bytes).map_err(|e| e.to_string())?;
    }

    let cfg_dir = root.join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;

    let status = tokio::process::Command::new(&exe)
        .arg("auth")
        .current_dir(&root)
        .env("LEGENDARY_CONFIG_PATH", &cfg_dir)
        .env("PYTHONIOENCODING", "utf-8")
        .status()
        .await
        .map_err(|e| e.to_string())?;

    if !status.success() {
        return Err("Epic sign-in did not complete.".to_string());
    }

    let output = tokio::process::Command::new(&exe)
        .args(["list-games", "--json"])
        .current_dir(&root)
        .env("LEGENDARY_CONFIG_PATH", &cfg_dir)
        .env("PYTHONIOENCODING", "utf-8")
        .output()
        .await
        .map_err(|e| e.to_string())?;

    let list: Vec<serde_json::Value> =
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let rows: Vec<serde_json::Value> = list
        .into_iter()
        .filter(|g| g["app_name"].is_string() && g["app_title"].is_string() && g["metadata"]["mainGameItem"].is_null())
        .map(|g| {
            let cover = g["metadata"]["keyImages"]
                .as_array()
                .and_then(|imgs| {
                    imgs.iter()
                        .find(|x| x["type"].as_str().map(|t| t.to_ascii_lowercase().contains("tall")).unwrap_or(false))
                        .or_else(|| imgs.first())
                })
                .and_then(|x| x["url"].as_str())
                .map(|s| s.to_string());
            serde_json::json!({
                "id": g["app_name"],
                "title": g["app_title"],
                "store": "epic",
                "namespace": g["asset_info"]["namespace"].as_str().or_else(|| g["metadata"]["namespace"].as_str()),
                "catalog": g["asset_info"]["catalog_item_id"].as_str().or_else(|| g["metadata"]["id"].as_str()),
                "cover": cover,
            })
        })
        .collect();
    let count = rows.len();
    let payload = serde_json::json!({
        "at": chrono::Utc::now().timestamp_millis(),
        "rows": rows,
    });
    storage::atomic_write_bytes(
        &root.join("owned.json"),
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
    let key = trimmed.to_ascii_lowercase();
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

fn scan_json_owned_snapshot(path: &PathBuf) -> Vec<SimpleOwnedEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    if let Ok(list) = serde_json::from_str::<Vec<SimpleOwnedEntry>>(&raw) {
        return list;
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
        if let Some(arr) = val.get("rows").or_else(|| val.get("games")).and_then(|v| v.as_array()) {
            let mut out = Vec::new();
            for item in arr {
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

/// Scans GOG Galaxy local webcache/manifest JSON caches and custom snapshot for owned uninstalled games.
pub fn scan_owned_uninstalled_gog(
    stores: &StoresConfig,
    installed_titles: &HashSet<String>,
) -> Vec<Game> {
    if !stores.gog {
        return Vec::new();
    }
    let mut seen = installed_titles.clone();
    let mut out = Vec::new();

    for e in scan_json_owned_snapshot(&storage::data_dir().join("gog-owned.json")) {
        push_uninstalled_owned(&mut out, &mut seen, "gog", e.id, e.title, GameSource::Gog, e.cover);
    }

    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(&pd).join("GOG.com").join("Galaxy").join("webcache"));
        dirs.push(PathBuf::from(pd).join("GOG.com").join("Galaxy").join("storage"));
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(la).join("GOG.com").join("Galaxy").join("Configuration"));
    }
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten().take(80) {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                for item in scan_json_owned_snapshot(&p) {
                    push_uninstalled_owned(&mut out, &mut seen, "gog", item.id, item.title, GameSource::Gog, item.cover);
                }
            }
        }
    }
    out
}

/// Scans local Xbox / GamingApp LocalState caches for owned uninstalled Xbox PC titles.
pub fn scan_owned_uninstalled_xbox(
    stores: &StoresConfig,
    installed_titles: &HashSet<String>,
) -> Vec<Game> {
    if !stores.xbox {
        return Vec::new();
    }
    let mut seen = installed_titles.clone();
    let mut out = Vec::new();
    for e in scan_json_owned_snapshot(&storage::data_dir().join("xbox-owned.json")) {
        push_uninstalled_owned(&mut out, &mut seen, "xbox", e.id, e.title, GameSource::Xbox, e.cover);
    }

    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        let state_dir = PathBuf::from(la)
            .join("Packages")
            .join("Microsoft.GamingApp_8wekyb3d8bbwe")
            .join("LocalState");
        if let Ok(entries) = fs::read_dir(state_dir) {
            for entry in entries.flatten().take(40) {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("json") {
                    for item in scan_json_owned_snapshot(&p) {
                        push_uninstalled_owned(&mut out, &mut seen, "xbox", item.id, item.title, GameSource::Xbox, item.cover);
                    }
                }
            }
        }
    }
    out
}

/// Scans Ubisoft Connect local cache/configurations for owned uninstalled titles.
pub fn scan_owned_uninstalled_ubisoft(
    stores: &StoresConfig,
    installed_titles: &HashSet<String>,
) -> Vec<Game> {
    if !stores.ubisoft {
        return Vec::new();
    }
    let mut seen = installed_titles.clone();
    let mut out = Vec::new();
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        let cfg_dir = PathBuf::from(la)
            .join("Ubisoft Game Launcher")
            .join("cache")
            .join("configuration");
        if let Ok(entries) = fs::read_dir(cfg_dir) {
            for entry in entries.flatten().take(120) {
                let p = entry.path();
                let Ok(raw) = fs::read(&p) else {
                    continue;
                };
                let text = String::from_utf8_lossy(&raw);
                for line in text.lines() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("name:") {
                        let clean = rest.trim().trim_matches('"').trim_matches('\'');
                        if clean.len() >= 3 && clean.is_ascii() && !clean.contains('{') {
                            let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or(clean).to_string();
                            push_uninstalled_owned(&mut out, &mut seen, "uplay", id, clean.to_string(), GameSource::Ubisoft, None);
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Scans EA Desktop local cache manifests for owned uninstalled titles.
pub fn scan_owned_uninstalled_ea(
    stores: &StoresConfig,
    installed_titles: &HashSet<String>,
) -> Vec<Game> {
    if !stores.ea {
        return Vec::new();
    }
    let mut seen = installed_titles.clone();
    let mut out = Vec::new();
    let mut dirs = Vec::new();
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(la).join("Electronic Arts").join("EA Desktop").join("cache"));
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(pd).join("EA Desktop"));
    }
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten().take(60) {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                for item in scan_json_owned_snapshot(&p) {
                    push_uninstalled_owned(&mut out, &mut seen, "ea", item.id, item.title, GameSource::Ea, item.cover);
                }
            }
        }
    }
    out
}
