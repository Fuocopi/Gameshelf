use crate::model::{AppConfig, CachedGameMeta, Game, GameInfo, HistoryEntry, KnownOwnedGame, Lang};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("data");
            if candidate.exists() {
                return candidate;
            }
            if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                let root_data = root.join("data");
                if root_data.exists() {
                    return root_data;
                }
            }
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cwd_data = cwd.join("data");
    let _ = fs::create_dir_all(&cwd_data);
    cwd_data
}

pub fn log_line(msg: &str) {
    let _guard = LOG_LOCK.lock();
    let path = data_dir().join("gameshelf.log");
    let ts = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f");
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "tmp.{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)
}

pub fn config_exists() -> bool {
    data_dir().join("config.json").is_file()
}

pub fn load_config() -> AppConfig {
    let path = data_dir().join("config.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    #[cfg(test)]
    {
        let _ = cfg;
        return Ok(());
    }
    #[cfg(not(test))]
    {
        let path = data_dir().join("config.json");
        let json = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
        atomic_write_bytes(&path, &json).map_err(|e| e.to_string())
    }
}

pub fn load_history() -> HashMap<String, HistoryEntry> {
    let path = data_dir().join("history.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, HistoryEntry>>(&raw) {
            return map;
        }
    }
    HashMap::new()
}

pub fn save_history(history: &HashMap<String, HistoryEntry>) -> Result<(), String> {
    #[cfg(test)]
    {
        let _ = history;
        return Ok(());
    }
    #[cfg(not(test))]
    {
        let path = data_dir().join("history.json");
        let json = serde_json::to_vec_pretty(history).map_err(|e| e.to_string())?;
        atomic_write_bytes(&path, &json).map_err(|e| e.to_string())
    }
}

pub fn record_session(
    history: &mut HashMap<String, HistoryEntry>,
    game_id: &str,
    duration_ms: u64,
) {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let entry = history.entry(game_id.to_string()).or_default();
    entry.count += 1;
    entry.ms += duration_ms;
    entry.last = now_ms;
    if entry.first == 0 {
        entry.first = now_ms;
    }
    if duration_ms > entry.long {
        entry.long = duration_ms;
    }
    let _ = save_history(history);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedGamesPayload {
    pub version: u32,
    pub games: Vec<Game>,
}

pub fn load_fast_cache() -> Vec<Game> {
    let path = data_dir().join("gameshelf-cache.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(payload) = serde_json::from_str::<CachedGamesPayload>(&raw) {
            if payload.version == 1 {
                return payload.games;
            }
        }
    }
    Vec::new()
}

pub fn save_fast_cache(games: &[Game]) {
    #[cfg(test)]
    {
        let _ = games;
        return;
    }
    #[cfg(not(test))]
    {
        let path = data_dir().join("gameshelf-cache.json");
        let payload = CachedGamesPayload {
            version: 1,
            games: games.to_vec(),
        };
        if let Ok(json) = serde_json::to_vec(&payload) {
            let _ = atomic_write_bytes(&path, &json);
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PublisherLocaleText {
    pub text: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PublisherSourceEntry {
    pub year: Option<u32>,
    pub en: Option<PublisherLocaleText>,
    pub it: Option<PublisherLocaleText>,
}

pub fn load_publisher_sources() -> HashMap<String, PublisherSourceEntry> {
    let path = data_dir().join("publisher-sources.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(map) = serde_json::from_str(&raw) {
            return map;
        }
    }
    HashMap::new()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LocalizedCacheEnvelope {
    time: u64,
    value: serde_json::Value,
}

pub fn read_localized_text(key: &str) -> Option<String> {
    let path = data_dir()
        .join("localized-game-text")
        .join(format!("{key}.json"));
    let raw = fs::read_to_string(path).ok()?;
    let env: LocalizedCacheEnvelope = serde_json::from_str(&raw).ok()?;
    env.value.as_str().map(decode_basic_html_entities)
}

pub fn write_localized_text(key: &str, value: &str) {
    let path = data_dir()
        .join("localized-game-text")
        .join(format!("{key}.json"));
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let env = LocalizedCacheEnvelope {
        time: now_ms,
        value: serde_json::Value::String(value.to_string()),
    };
    if let Ok(bytes) = serde_json::to_vec(&env) {
        let _ = atomic_write_bytes(&path, &bytes);
    }
}

pub fn synopsis_cache_key(appid: &str, lang: Lang) -> String {
    let l = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };
    format!("synopsis-{appid}-{l}")
}

pub fn decode_basic_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

pub fn backup_saves(game: &Game) -> Result<PathBuf, String> {
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dest = data_dir()
        .join("save-backups")
        .join(&game.id)
        .join(ts.to_string());
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let meta = serde_json::json!({
        "id": game.id,
        "title": game.title,
        "timestamp": ts.to_string(),
        "installDir": game.install_dir,
        "exePath": game.exe_path,
    });
    atomic_write_bytes(
        &dest.join("backup-meta.json"),
        serde_json::to_string_pretty(&meta)
            .unwrap_or_default()
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(dest)
}

pub fn load_game_meta_cache() -> HashMap<String, CachedGameMeta> {
    let path = data_dir().join("game-meta-cache.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, CachedGameMeta>>(&raw) {
            return map;
        }
    }
    HashMap::new()
}

pub fn save_game_meta_cache(cache: &HashMap<String, CachedGameMeta>) {
    #[cfg(test)]
    {
        let _ = cache;
        return;
    }
    #[cfg(not(test))]
    {
        let path = data_dir().join("game-meta-cache.json");
        if let Ok(json) = serde_json::to_vec_pretty(cache) {
            let _ = atomic_write_bytes(&path, &json);
        }
    }
}

pub fn load_known_owned() -> HashMap<String, KnownOwnedGame> {
    let path = data_dir().join("known-owned.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, KnownOwnedGame>>(&raw) {
            return map;
        }
    }
    HashMap::new()
}

pub fn save_known_owned(map: &HashMap<String, KnownOwnedGame>) {
    #[cfg(test)]
    {
        let _ = map;
        return;
    }
    #[cfg(not(test))]
    {
        let path = data_dir().join("known-owned.json");
        if let Ok(json) = serde_json::to_vec_pretty(map) {
            let _ = atomic_write_bytes(&path, &json);
        }
    }
}

/// Persists all currently installed games in `known-owned.json` and re-hydrates any
/// previously installed games that are no longer present on disk as uninstalled
/// entries (`installed: false`), keeping covers, wallpapers, categories and history.
pub fn merge_known_owned_with_scan(scanned: &mut Vec<Game>, removed_known_games: &[String]) {
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut known = load_known_owned();

    // Update known-owned from any currently installed games discovered in this scan.
    for g in scanned.iter() {
        if !g.installed {
            continue;
        }
        let prev = known.get(&g.id);
        let first_seen = prev.map(|p| p.first_seen_at).filter(|&t| t > 0).unwrap_or(now_ts);
        let cover_path = g
            .cover_path
            .clone()
            .or_else(|| prev.and_then(|p| p.cover_path.clone()));
        let cover_url = g
            .cover_url
            .clone()
            .or_else(|| prev.and_then(|p| p.cover_url.clone()));
        let hero_path = g
            .hero_path
            .clone()
            .or_else(|| prev.and_then(|p| p.hero_path.clone()));
        let hero_url = g
            .hero_url
            .clone()
            .or_else(|| prev.and_then(|p| p.hero_url.clone()));
        known.insert(
            g.id.clone(),
            KnownOwnedGame {
                id: g.id.clone(),
                appid: g.appid.clone(),
                title: g.title.clone(),
                source: g.source,
                install_dir: g.install_dir.clone(),
                exe_path: g.exe_path.clone(),
                launch_args: g.launch_args.clone(),
                console_id: prev.and_then(|p| p.console_id.clone()),
                emulator_id: prev.and_then(|p| p.emulator_id.clone()),
                cover_path,
                cover_url,
                hero_path,
                hero_url,
                first_seen_at: first_seen,
                last_installed_at: now_ts,
            },
        );
    }

    // Purge explicitly forgotten uninstalled entries unless currently installed.
    known.retain(|id, _| {
        let is_installed_now = scanned.iter().any(|g| &g.id == id && g.installed);
        is_installed_now || !removed_known_games.iter().any(|r| r == id)
    });

    // Re-add any remembered owned game absent from the live scan as uninstalled.
    let existing_ids: std::collections::HashSet<String> =
        scanned.iter().map(|g| g.id.clone()).collect();
    for entry in known.values() {
        if let Some(pos) = scanned.iter().position(|g| g.id == entry.id) {
            if !scanned[pos].installed {
                if scanned[pos].cover_path.is_none() {
                    scanned[pos].cover_path = entry.cover_path.clone();
                }
                if scanned[pos].hero_path.is_none() {
                    scanned[pos].hero_path = entry.hero_path.clone();
                }
            }
            continue;
        }
        if existing_ids.contains(&entry.id) {
            continue;
        }
        scanned.push(Game {
            id: entry.id.clone(),
            appid: entry.appid.clone(),
            title: entry.title.clone(),
            source: entry.source,
            shelf_id: "new".to_string(),
            installed: false,
            exe_path: entry.exe_path.clone(),
            launch_args: entry.launch_args.clone(),
            install_dir: entry.install_dir.clone(),
            size_bytes: 0,
            steam_minutes: 0,
            last_played: entry.last_installed_at,
            cover_path: entry.cover_path.clone(),
            cover_url: entry.cover_url.clone(),
            hero_path: entry.hero_path.clone(),
            hero_url: entry.hero_url.clone(),
            info: GameInfo::default(),
        });
    }

    save_known_owned(&known);
}
