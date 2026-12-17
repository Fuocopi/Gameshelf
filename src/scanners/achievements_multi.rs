use crate::model::{Achievement, AchievementSummary, AppConfig, Game, GameSource, Lang};
use crate::scanners::steam;
use crate::storage;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

fn no_achievements(msg_en: &str, msg_it: &str, lang: Lang) -> AchievementSummary {
    AchievementSummary {
        total: 0,
        unlocked: 0,
        items: Vec::new(),
        unavailable_reason: Some(match lang {
            Lang::It => msg_it.to_string(),
            Lang::En => msg_en.to_string(),
        }),
    }
}

/// Maps emulator system / console labels to RetroAchievements console IDs.
pub fn retroachievements_console_id(console_hint: &str) -> Option<u32> {
    let lower = console_hint.to_ascii_lowercase();
    if lower.contains("snes") || lower.contains("super nintendo") || lower.contains("super famicom") {
        Some(3)
    } else if lower.contains("nes") && !lower.contains("genesis") {
        Some(7)
    } else if lower.contains("n64") || lower.contains("nintendo 64") {
        Some(2)
    } else if lower.contains("gamecube") || lower.contains("dolphin") {
        Some(16)
    } else if lower.contains("wii") && !lower.contains("wii u") {
        Some(19)
    } else if lower.contains("gba") || lower.contains("game boy advance") {
        Some(5)
    } else if lower.contains("gbc") || lower.contains("game boy color") {
        Some(6)
    } else if lower.contains("game boy") || lower == "gb" {
        Some(4)
    } else if lower.contains("3ds") {
        Some(62)
    } else if lower.contains("nds") || lower.contains("nintendo ds") {
        Some(18)
    } else if lower.contains("ps2") || lower.contains("playstation 2") || lower.contains("pcsx2") {
        Some(21)
    } else if lower.contains("psp") || lower.contains("ppsspp") {
        Some(41)
    } else if lower.contains("ps1") || lower.contains("psx") || lower.contains("playstation") || lower.contains("duckstation") {
        Some(12)
    } else if lower.contains("genesis") || lower.contains("mega drive") {
        Some(1)
    } else if lower.contains("dreamcast") {
        Some(40)
    } else {
        None
    }
}

fn normalize_title(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Unified multi-platform achievement fetcher supporting Steam, GOG local cache, Epic cache,
/// Xbox local/OpenXBL, and RetroAchievements for emulators.
pub async fn fetch_game_achievements(
    cfg: &AppConfig,
    game: &Game,
    lang: Lang,
) -> Option<AchievementSummary> {
    match game.source {
        GameSource::Steam => {
            let appid = game.appid.as_deref()?;
            steam::fetch_live_steam_achievements(&cfg.steam, appid, lang).await
        }
        GameSource::Gog => Some(fetch_gog_local_achievements(game, lang)),
        GameSource::Epic => Some(fetch_epic_local_achievements(game, lang)),
        GameSource::Xbox => Some(fetch_xbox_achievements(cfg, game, lang).await),
        GameSource::Emulator => Some(fetch_retroachievements(cfg, game, lang).await),
        GameSource::Ubisoft => Some(no_achievements(
            "Ubisoft Connect achievements require live client telemetry and are not cached locally.",
            "Gli obiettivi Ubisoft Connect richiedono telemetria live del client e non sono salvati localmente.",
            lang,
        )),
        GameSource::Ea => Some(no_achievements(
            "EA Desktop does not expose local achievement caches for third-party launchers.",
            "EA Desktop non espone una cache locale degli obiettivi per launcher di terze parti.",
            lang,
        )),
        GameSource::Custom => Some(no_achievements(
            "Custom executables do not track platform achievements.",
            "I giochi aggiunti manualmente non hanno obiettivi di piattaforma.",
            lang,
        )),
    }
}

fn fetch_gog_local_achievements(game: &Game, lang: Lang) -> AchievementSummary {
    let Some(appid) = game.appid.as_deref() else {
        return no_achievements(
            "No GOG product ID found for achievements.",
            "Nessun ID prodotto GOG trovato per gli obiettivi.",
            lang,
        );
    };
    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(pd).join("GOG.com").join("Galaxy").join("storage"));
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        dirs.push(PathBuf::from(la).join("GOG.com").join("Galaxy").join("Configuration"));
    }
    for d in dirs {
        let candidate = d.join(format!("achievements_{appid}.json"));
        if let Ok(raw) = fs::read_to_string(&candidate) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(arr) = val.get("items").and_then(|v| v.as_array()).or_else(|| val.as_array()) {
                    let mut items = Vec::new();
                    for (idx, row) in arr.iter().enumerate() {
                        let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("Achievement").to_string();
                        let desc = row.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let unlocked = row.get("date_unlocked").and_then(|v| v.as_str()).is_some()
                            || row.get("unlocked").and_then(|v| v.as_bool()).unwrap_or(false);
                        let icon = row.get("image_url_unlocked").and_then(|v| v.as_str()).map(|s| s.to_string());
                        let rarity = row.get("rarity").and_then(|v| v.as_f64()).map(|r| r as f32);
                        items.push(Achievement {
                            id: row.get("achievement_id").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| idx.to_string()),
                            name,
                            description: desc,
                            unlocked,
                            unlock_time: 0,
                            icon_url: icon,
                            rarity_pct: rarity,
                        });
                    }
                    let unlocked = items.iter().filter(|a| a.unlocked).count();
                    return AchievementSummary {
                        total: items.len(),
                        unlocked,
                        items,
                        unavailable_reason: None,
                    };
                }
            }
        }
    }
    no_achievements(
        "No local GOG Galaxy achievements cache found for this game yet.",
        "Nessuna cache locale di GOG Galaxy trovata per gli obiettivi di questo gioco.",
        lang,
    )
}

fn fetch_epic_local_achievements(game: &Game, lang: Lang) -> AchievementSummary {
    let appid = game.appid.as_deref().unwrap_or_default();
    let candidate = storage::data_dir()
        .join("epic-connection")
        .join(format!("achievements_{appid}.json"));
    if let Ok(raw) = fs::read_to_string(candidate) {
        if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
            let mut items = Vec::new();
            for (idx, row) in arr.iter().enumerate() {
                items.push(Achievement {
                    id: row.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| idx.to_string()),
                    name: row.get("displayName").or_else(|| row.get("name")).and_then(|v| v.as_str()).unwrap_or("Achievement").to_string(),
                    description: row.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    unlocked: row.get("unlocked").and_then(|v| v.as_bool()).unwrap_or(false),
                    unlock_time: 0,
                    icon_url: row.get("unlockedIconLink").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    rarity_pct: row.get("rarity").and_then(|v| v.as_f64()).map(|n| n as f32),
                });
            }
            let unlocked = items.iter().filter(|a| a.unlocked).count();
            return AchievementSummary {
                total: items.len(),
                unlocked,
                items,
                unavailable_reason: None,
            };
        }
    }
    no_achievements(
        "Epic Games achievements sync is not cached for this title yet (sign in or run from Epic Launcher).",
        "Cache obiettivi Epic Games non ancora disponibile per questo titolo.",
        lang,
    )
}

async fn fetch_xbox_achievements(cfg: &AppConfig, game: &Game, lang: Lang) -> AchievementSummary {
    let key = cfg.stores.xbox_openxbl_key.trim();
    if key.is_empty() {
        return no_achievements(
            "Add your free OpenXBL API Key in Settings › Setup & Data to load Xbox Live achievements.",
            "Inserisci una chiave OpenXBL gratuita in Impostazioni › Configurazione e Dati per caricare gli obiettivi Xbox Live.",
            lang,
        );
    }
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(8)).build() {
        Ok(c) => c,
        Err(_) => {
            return no_achievements(
                "Could not initialize HTTP client for Xbox achievements.",
                "Impossibile avviare la connessione per gli obiettivi Xbox.",
                lang,
            );
        }
    };
    // Query player's recent titles from OpenXBL and match normalized title
    let Ok(resp) = client
        .get("https://xbl.io/api/v2/achievements")
        .header("X-Authorization", key)
        .send()
        .await
    else {
        return no_achievements("OpenXBL request failed.", "Connessione a OpenXBL non riuscita.", lang);
    };
    if !resp.status().is_success() {
        return no_achievements(
            &format!("OpenXBL returned HTTP {}.", resp.status().as_u16()),
            &format!("OpenXBL ha risposto con errore HTTP {}.", resp.status().as_u16()),
            lang,
        );
    }
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return no_achievements("Invalid OpenXBL response.", "Risposta OpenXBL non valida.", lang);
    };
    let target_norm = normalize_title(&game.title);
    let title_id = json
        .get("titles")
        .and_then(|t| t.as_array())
        .and_then(|arr| {
            arr.iter().find(|entry| {
                entry
                    .get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| normalize_title(n) == target_norm || normalize_title(n).contains(&target_norm))
                    .unwrap_or(false)
            })
        })
        .and_then(|entry| entry.get("titleId").and_then(|v| v.as_str()))
        .map(|s| s.to_string());

    let Some(tid) = title_id else {
        return no_achievements(
            "Title not found in recent OpenXBL Xbox Live history.",
            "Gioco non trovato nello storico recente Xbox Live (OpenXBL).",
            lang,
        );
    };

    let Ok(ach_resp) = client
        .get(format!("https://xbl.io/api/v2/achievements/title/{tid}"))
        .header("X-Authorization", key)
        .send()
        .await
    else {
        return no_achievements("Failed to fetch Xbox title achievements.", "Errore nel caricamento degli obiettivi Xbox.", lang);
    };
    let Ok(ach_json) = ach_resp.json::<serde_json::Value>().await else {
        return no_achievements("Invalid Xbox achievements payload.", "Dati obiettivi Xbox non validi.", lang);
    };
    let mut items = Vec::new();
    if let Some(arr) = ach_json.get("achievements").and_then(|a| a.as_array()) {
        for row in arr {
            let id = row.get("id").and_then(|v| v.as_str()).unwrap_or("0").to_string();
            let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("Achievement").to_string();
            let desc = row.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let unlocked = row
                .get("progressState")
                .and_then(|v| v.as_str())
                .map(|s| s.eq_ignore_ascii_case("Achieved"))
                .unwrap_or(false);
            let icon_url = row
                .get("mediaAssets")
                .and_then(|m| m.as_array())
                .and_then(|arr| arr.first())
                .and_then(|m| m.get("url").and_then(|u| u.as_str()))
                .map(|s| s.to_string());
            let rarity_pct = row
                .get("rarity")
                .and_then(|r| r.get("currentPercentage"))
                .and_then(|v| v.as_f64())
                .map(|v| v as f32);
            items.push(Achievement {
                id,
                name,
                description: desc,
                unlocked,
                unlock_time: 0,
                icon_url,
                rarity_pct,
            });
        }
    }
    let unlocked = items.iter().filter(|a| a.unlocked).count();
    AchievementSummary {
        total: items.len(),
        unlocked,
        items,
        unavailable_reason: None,
    }
}

async fn fetch_retroachievements(cfg: &AppConfig, game: &Game, lang: Lang) -> AchievementSummary {
    let user = cfg.emulators.retroachievements_user.trim();
    let api_key = cfg.emulators.retroachievements_api_key.trim();
    if user.is_empty() || api_key.is_empty() {
        return no_achievements(
            "Enter your RetroAchievements Username & Web API Key in Settings › Setup & Data to view achievements for emulated games.",
            "Inserisci Nome Utente e API Key di RetroAchievements in Impostazioni › Configurazione e Dati per vedere gli obiettivi.",
            lang,
        );
    }

    let hint = game
        .info
        .genres
        .as_deref()
        .or(game.launch_args.as_deref())
        .unwrap_or(&game.title);
    if hint.to_ascii_lowercase().contains("switch")
        || game.exe_path.as_deref().map(|p| p.to_ascii_lowercase().contains("ryujinx") || p.to_ascii_lowercase().contains("yuzu") || p.to_ascii_lowercase().contains("eden")).unwrap_or(false)
    {
        return no_achievements(
            "RetroAchievements does not support Nintendo Switch titles yet.",
            "RetroAchievements non supporta ancora i titoli Nintendo Switch.",
            lang,
        );
    }

    let cid = retroachievements_console_id(hint)
        .or_else(|| game.exe_path.as_deref().and_then(retroachievements_console_id));
    let Some(console_id) = cid else {
        return no_achievements(
            "Could not match this emulator console to a RetroAchievements system.",
            "Impossibile associare questo emulatore a un sistema RetroAchievements.",
            lang,
        );
    };

    let client = match reqwest::Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(_) => return no_achievements("HTTP client error.", "Errore di rete.", lang),
    };

    // Load or cache console game list
    let cache_dir = storage::data_dir().join("ra-cache");
    let _ = fs::create_dir_all(&cache_dir);
    let cache_file = cache_dir.join(format!("console_{console_id}.json"));
    let list_json: Option<serde_json::Value> = if cache_file.exists() {
        fs::read_to_string(&cache_file)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
    } else {
        None
    };
    let list_json = match list_json {
        Some(v) => v,
        None => {
            let url = format!(
                "https://retroachievements.org/API/API_GetGameList.php?i={console_id}&y={api_key}"
            );
            let Ok(resp) = client.get(&url).send().await else {
                return no_achievements("Failed to contact RetroAchievements.", "Connessione a RetroAchievements non riuscita.", lang);
            };
            let Ok(bytes) = resp.bytes().await else {
                return no_achievements("Invalid RetroAchievements response.", "Risposta RetroAchievements non valida.", lang);
            };
            let _ = storage::atomic_write_bytes(&cache_file, &bytes);
            match serde_json::from_slice(&bytes) {
                Ok(v) => v,
                Err(_) => return no_achievements("Could not parse RetroAchievements catalog.", "Impossibile leggere il catalogo RetroAchievements.", lang),
            }
        }
    };

    let target = normalize_title(&game.title);
    let ra_id = list_json.as_array().and_then(|arr| {
        arr.iter()
            .find(|g| {
                g.get("Title")
                    .and_then(|t| t.as_str())
                    .map(|t| {
                        let nt = normalize_title(t);
                        nt == target || (target.len() >= 4 && nt.contains(&target))
                    })
                    .unwrap_or(false)
            })
            .and_then(|g| g.get("ID").and_then(|id| id.as_u64()))
    });

    let Some(gid) = ra_id else {
        return no_achievements(
            "No matching game found on RetroAchievements.",
            "Nessuna corrispondenza trovata su RetroAchievements.",
            lang,
        );
    };

    let prog_url = format!(
        "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g={gid}&u={user}&y={api_key}"
    );
    let Ok(resp) = client.get(&prog_url).send().await else {
        return no_achievements("Failed to fetch RetroAchievements progress.", "Errore nel recupero dei progressi RetroAchievements.", lang);
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return no_achievements("Invalid progress response from RetroAchievements.", "Risposta progressi RetroAchievements non valida.", lang);
    };

    let total_players = json
        .get("NumDistinctPlayersCasual")
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0);
    let mut items = Vec::new();
    if let Some(map) = json.get("Achievements").and_then(|a| a.as_object()) {
        for (aid, row) in map {
            let name = row.get("Title").and_then(|v| v.as_str()).unwrap_or("Achievement").to_string();
            let desc = row.get("Description").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let unlocked = row.get("DateEarned").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false)
                || row.get("DateEarnedHardcore").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
            let badge = row.get("BadgeName").and_then(|v| v.as_str()).unwrap_or("");
            let icon_url = if !badge.is_empty() {
                let suffix = if unlocked { "" } else { "_lock" };
                Some(format!("https://media.retroachievements.org/Badge/{badge}{suffix}.png"))
            } else {
                None
            };
            let awarded = row.get("NumAwarded").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
            let rarity_pct = if total_players > 0 {
                Some(((awarded as f32 / total_players as f32) * 100.0).clamp(0.1, 100.0))
            } else {
                None
            };
            items.push(Achievement {
                id: aid.clone(),
                name,
                description: desc,
                unlocked,
                unlock_time: 0,
                icon_url,
                rarity_pct,
            });
        }
    }
    let unlocked = items.iter().filter(|a| a.unlocked).count();
    AchievementSummary {
        total: items.len(),
        unlocked,
        items,
        unavailable_reason: None,
    }
}
