use crate::model::{AppConfig, CachedGameMeta, Game, GameInfo, GameSource, HistoryEntry, KnownOwnedGame, Lang};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_LOCK: Mutex<()> = Mutex::new(());
static PORTABLE_MODE: OnceLock<bool> = OnceLock::new();
static RESOLVED_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn is_portable_mode() -> bool {
    *PORTABLE_MODE.get().unwrap_or(&false)
}

fn local_appdata_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("GameshelfData"))
}

fn portable_data_dir() -> PathBuf {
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
            return dir.join("data");
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cwd_data = cwd.join("data");
    let _ = fs::create_dir_all(&cwd_data);
    cwd_data
}

fn find_legacy_data_dir() -> Option<PathBuf> {
    let Ok(exe) = std::env::current_exe() else {
        return None;
    };
    let dir = exe.parent()?;
    let mut candidates = vec![dir.join("data")];
    if let Some(root) = dir.parent().and_then(|p| p.parent()) {
        candidates.push(root.join("data"));
    }
    for cand in candidates {
        if cand.is_dir() {
            if let Ok(mut rd) = fs::read_dir(&cand) {
                if rd.next().is_some() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total: u64 = 0;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                total = total.saturating_add(dir_size_bytes(&p));
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn rewrite_data_dir_paths(raw: &str, old_dir: &Path, new_dir: &Path) -> String {
    let old_s = old_dir.to_string_lossy();
    let new_s = new_dir.to_string_lossy();
    let old_escaped = old_s.replace('\\', "\\\\");
    let new_escaped = new_s.replace('\\', "\\\\");
    let step1 = raw.replace(old_escaped.as_str(), new_escaped.as_str());
    step1.replace(old_s.as_ref(), new_s.as_ref())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<usize> {
    fs::create_dir_all(dst)?;
    let mut count = 0usize;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            count += copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
            count += 1;
        }
    }
    Ok(count)
}

pub fn init_data_dir(portable_flag: bool) -> Option<String> {
    let marker = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("portable.txt").is_file()))
        .unwrap_or(false);
    let portable = portable_flag || marker;
    let _ = PORTABLE_MODE.set(portable);

    if portable || cfg!(test) {
        let p = portable_data_dir();
        let _ = fs::create_dir_all(&p);
        let _ = RESOLVED_DATA_DIR.set(p);
        return None;
    }

    let target = local_appdata_data_dir().unwrap_or_else(portable_data_dir);
    let _ = fs::create_dir_all(&target);
    let _ = RESOLVED_DATA_DIR.set(target.clone());

    if !target.join("config.json").is_file() {
        if let Some(legacy) = find_legacy_data_dir() {
            if legacy != target {
                if let Ok(copied) = copy_dir_recursive(&legacy, &target) {
                    if copied > 0 {
                        for fname in ["config.json", "known-owned.json"] {
                            let fpath = target.join(fname);
                            if let Ok(raw) = fs::read_to_string(&fpath) {
                                let rewritten = rewrite_data_dir_paths(&raw, &legacy, &target);
                                if rewritten != raw {
                                    let _ = atomic_write_bytes(&fpath, rewritten.as_bytes());
                                }
                            }
                        }
                        let backup_base = legacy.with_file_name("data.old");
                        let backup_path = if backup_base.exists() {
                            let ts = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            legacy.with_file_name(format!("data.old.{ts}"))
                        } else {
                            backup_base
                        };
                        let _ = fs::rename(&legacy, &backup_path);
                        return Some(format!(
                            "Migrated {copied} files to GameshelfData (backup saved as data.old)"
                        ));
                    }
                }
            }
        }
    }
    None
}

pub fn data_dir() -> PathBuf {
    if let Some(p) = RESOLVED_DATA_DIR.get() {
        return p.clone();
    }
    if cfg!(test) {
        return portable_data_dir();
    }
    let p = local_appdata_data_dir().unwrap_or_else(portable_data_dir);
    let _ = fs::create_dir_all(&p);
    p
}

pub fn log_line(msg: &str) {
    let msg = crate::privacy::diagnostic(msg);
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
    // Windows rename replaces the destination atomically. Keep the original on error.
    let result = fs::rename(&tmp, path);
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

pub fn config_exists() -> bool {
    data_dir().join("config.json").is_file()
}

static SETTINGS_LOCKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn settings_locked() -> bool {
    SETTINGS_LOCKED.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn load_config() -> AppConfig {
    let path = data_dir().join("config.json");
    let raw = fs::read_to_string(&path);
    if raw.as_ref().is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
        SETTINGS_LOCKED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if let Ok(raw) = raw {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
            return cfg;
        }
        // Keep local shelves available if DPAPI cannot decrypt a moved profile.
        if let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(&raw) {
            for path in ["/steam/webApiKey","/stores/xboxOpenxblKey","/emulators/retroachievementsApiKey","/wallpaperSearch/steamgriddbApiKey","/ui/githubToken"] {
                if let Some(value) = doc.pointer_mut(path) { *value = "".into(); }
            }
            SETTINGS_LOCKED.store(true, std::sync::atomic::Ordering::Relaxed);
            return serde_json::from_value(doc).unwrap_or_default();
        }
        SETTINGS_LOCKED.store(true, std::sync::atomic::Ordering::Relaxed);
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
        if settings_locked() { return Err("Settings are read-only on this Windows profile.".into()); }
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
                past_dlc: crate::scanners::dlc::remember(&g.info,prev.map(|p|p.past_dlc.as_slice()).unwrap_or_default()),
                rom_bytes: (g.source==GameSource::Emulator && g.size_bytes>0).then_some(g.size_bytes),
                id: g.id.clone(),
                appid: g.appid.clone(),
                title: g.title.clone(),
                source: g.source,
                install_dir: g.install_dir.clone(),
                exe_path: g.exe_path.clone(),
                launch_args: g.launch_args.clone(),
                console_id: if g.source==GameSource::Emulator {Some(g.shelf_id.clone())} else {prev.and_then(|p|p.console_id.clone())},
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

    // Resolve each previous identity once, including large offline libraries.
    let positions: std::collections::HashMap<_,_> = scanned.iter().enumerate()
        .map(|(i,g)|(g.id.clone(), i)).collect();
    let removed: std::collections::HashSet<_> = removed_known_games.iter().collect();
    known.retain(|id, _| !removed.contains(id) || positions.get(id).is_some_and(|&i| scanned[i].installed));
    for entry in known.values() {
        if let Some(&pos) = positions.get(&entry.id) {
            let game = &mut scanned[pos];
            crate::scanners::dlc::restore(&mut game.info,&entry.past_dlc);
            if game.cover_path.is_none() { game.cover_path=entry.cover_path.clone(); }
            if game.hero_path.is_none() { game.hero_path=entry.hero_path.clone(); }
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
            info: {
                let mut info=GameInfo::default();
                crate::scanners::dlc::restore(&mut info,&entry.past_dlc);
                info
            },
        });
    }

    save_known_owned(&known);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_data_dir_paths_updates_plain_and_json_escaped() {
        let old = Path::new(r"C:\Games\Gameshelf\data");
        let new = Path::new(r"C:\Users\Nic\AppData\Local\GameshelfData");
        let sample = r#"{"cover":"C:\\Games\\Gameshelf\\data\\pc-covers\\elden.jpg","raw":"C:\Games\Gameshelf\data\wp.png"}"#;
        let out = rewrite_data_dir_paths(sample, old, new);
        assert!(out.contains(r"C:\\Users\\Nic\\AppData\\Local\\GameshelfData\\pc-covers\\elden.jpg"));
        assert!(out.contains(r"C:\Users\Nic\AppData\Local\GameshelfData\wp.png"));
        assert!(!out.contains(r"C:\Games\Gameshelf\data"));
    }

    #[test]
    fn format_bytes_formats_kb_mb_gb() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }
}

#[cfg(test)]
pub fn set_audit_profile(dir: PathBuf) {
    RESOLVED_DATA_DIR.set(dir).unwrap();
}
