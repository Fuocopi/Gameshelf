pub mod achievements_multi;
pub mod emulators;
pub mod dlc;
pub mod pc_scan;
pub mod steam;
pub mod store_auth;
pub mod stores;

use crate::model::{AppConfig, DetectedEmulator, Game, GameSource, HistoryEntry, Shelf};
use crate::storage;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub games: Vec<Game>,
    pub detected_emulators: Vec<DetectedEmulator>,
}

pub(crate) fn path_tag(value: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(&Sha256::digest(value.as_bytes())[..8])
}

pub(crate) fn normalize_library(games: &mut Vec<Game>, cfg: &AppConfig) {
    use crate::model::GameSource::*;
    let st = &cfg.stores;
    let mut found = HashMap::new();
    let mut normalized: Vec<Game> = Vec::with_capacity(games.len());
    for mut game in games.drain(..) {
        let enabled = match game.source {
            Steam => cfg.steam.enabled,
            Epic => st.epic,
            Gog => st.gog,
            Ubisoft => st.ubisoft,
            Ea => st.ea,
            Xbox => st.xbox,
            Minecraft => st.minecraft,
            Rockstar => st.rockstar,
            BattleNet => st.battlenet,
            Riot => st.riot,
            HoyoPlay => st.hoyoplay,
            Itch => st.itch,
            Custom | Emulator => true,
        };
        if !enabled && !game.id.starts_with("manual-owned-") {
            continue;
        }
        if game.source == Custom
            && !game.installed
            && !cfg
                .custom_games
                .iter()
                .any(|g| stores::custom_id(&g.id) == game.id)
        {
            continue;
        }
        if !game.installed && cfg.ui.removed_known_games.contains(&game.id) {
            continue;
        }
        let key = crate::providers::application(&game);
        let pos = found.entry(key).or_insert(normalized.len());
        if let Some(current) = normalized.get_mut(*pos) {
            // Preserve a manual entry's artwork when a real installation is found.
            if game.installed && !current.installed {
                std::mem::swap(current, &mut game);
            }
            if current.cover_path.is_none() {
                current.cover_path = game.cover_path
            }
            if current.hero_path.is_none() {
                current.hero_path = game.hero_path
            }
            if current.cover_url.is_none() {
                current.cover_url = game.cover_url
            }
            if current.hero_url.is_none() {
                current.hero_url = game.hero_url
            }
        } else {
            normalized.push(game)
        }
    }
    *games = normalized;
}

pub fn scan_all(cfg: &AppConfig) -> ScanResult {
    let mut games = stores::build_custom_games(cfg);
    let st = &cfg.stores;
    games.extend(steam::scan_installed_steam(&cfg.steam));
    for scan in [
        stores::scan_installed_epic,
        stores::scan_installed_gog,
        stores::scan_installed_ubisoft,
        stores::scan_installed_ea,
        stores::scan_installed_xbox,
        stores::scan_installed_minecraft,
        stores::scan_installed_rockstar,
        stores::scan_installed_battlenet,
        stores::scan_installed_riot,
        stores::scan_installed_hoyoplay,
        stores::scan_installed_itch,
    ] {
        games.extend(scan(st));
    }
    let (detected_emulators, emu_games) = emulators::detect_emulators_and_games(&cfg.emulators);
    games.extend(emu_games);

    // Keep a provider's opaque IDs. A matching display name proves nothing
    // about ownership, edition or installation in a different store.
    let ids: HashSet<_> = games
        .iter()
        .filter(|g| g.installed)
        .map(|g| g.id.clone())
        .collect();
    let steam_ids = games
        .iter()
        .filter(|g| g.installed && g.source == crate::model::GameSource::Steam)
        .filter_map(|g| g.appid.clone())
        .collect();
    let catalog = steam::catalog_for_scan(&cfg.steam);
    games.extend(steam::scan_owned_with_catalog(
        &cfg.steam, &steam_ids, &catalog,
    ));
    for scan in [
        stores::scan_owned_uninstalled_epic,
        stores::scan_owned_uninstalled_gog,
        stores::scan_owned_uninstalled_xbox,
        stores::scan_owned_uninstalled_ubisoft,
        stores::scan_owned_uninstalled_ea,
    ] {
        games.extend(scan(st, &ids));
    }
    dlc::installed_files(&mut games);
    storage::merge_known_owned_with_scan(&mut games, &cfg.ui.removed_known_games);
    normalize_library(&mut games, cfg);
    steam::link_addons(&mut games, &catalog);
    dlc::resolve(&mut games,cfg);

    // Apply cached online metadata and per-game custom renames/covers from config
    let meta_cache = storage::load_game_meta_cache();
    for g in &mut games {
        restore_synopsis(g, cfg.language);
        if let Some(cached) = meta_cache.get(&g.id) {
            if g.info.overview.is_none() {
                g.info.overview = cached.info.overview.clone();
            }
            if g.info.dev.is_none() {
                g.info.dev = cached.info.dev.clone();
            }
            if g.info.pub_name.is_none() {
                g.info.pub_name = cached.info.pub_name.clone();
            }
            if g.info.year.is_none() {
                g.info.year = cached.info.year.clone();
            }
            if g.info.release.is_none() {
                g.info.release = cached.info.release.clone();
            }
            if g.info.genres.is_none() {
                g.info.genres = cached.info.genres.clone();
            }
            if g.info.source_url.is_none() {
                g.info.source_url = cached.info.source_url.clone();
            }
        }
        if let Some(renamed) = cfg.ui.renamed.get(&g.id) {
            if !renamed.trim().is_empty() {
                g.title = renamed.clone();
            }
        }
        if let Some(cov) = cfg.ui.custom_covers.get(&g.id) {
            if std::path::Path::new(cov).exists() {
                g.cover_path = Some(cov.clone());
            }
        }
    }

    ScanResult {
        games,
        detected_emulators,
    }
}

pub fn restore_synopsis(game: &mut Game, lang: crate::model::Lang) {
    if game.source != GameSource::Steam { return; }
    if let Some(text) = game.appid.as_deref()
        .filter(|id| id.parse::<u32>().is_ok())
        .and_then(|id| steam::read_cached_synopsis(id, lang))
    {
        game.info.overview = Some(text);
    }
}

pub fn build_all_candidate_shelves(
    games: &[Game],
    cfg: &AppConfig,
    history: &HashMap<String, HistoryEntry>,
) -> Vec<Shelf> {
    let hidden: HashSet<&str> = cfg.ui.hidden.iter().map(|s| s.as_str()).collect();
    let visible: Vec<Game> = games
        .iter()
        .filter(|g| !hidden.contains(g.id.as_str()))
        .cloned()
        .collect();

    let sort_recent_first = |list: &mut Vec<Game>| {
        list.sort_by(|a, b| {
            let la = effective_last_played(a, history);
            let lb = effective_last_played(b, history);
            lb.cmp(&la)
                .then_with(|| {
                    effective_playtime_minutes(b, history)
                        .cmp(&effective_playtime_minutes(a, history))
                })
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
    };

    // Home shelf: all installed games sorted by most recently played
    let mut home_games: Vec<Game> = visible.iter().filter(|g| g.installed).cloned().collect();
    sort_recent_first(&mut home_games);

    let mut shelves = vec![Shelf {
        id: "home".to_string(),
        name_en: "Home".to_string(),
        name_it: "Home".to_string(),
        is_new_games: false,
        games: home_games,
    }];

    // Switch shelf (always present if Switch games exist)
    let mut switch_games: Vec<Game> = visible
        .iter()
        .filter(|g| g.installed && g.shelf_id == "sw")
        .cloned()
        .collect();
    sort_recent_first(&mut switch_games);
    if !switch_games.is_empty() {
        shelves.push(Shelf {
            id: "sw".to_string(),
            name_en: "Switch".to_string(),
            name_it: "Switch".to_string(),
            is_new_games: false,
            games: switch_games,
        });
    }

    // PC shelf
    let mut pc_games: Vec<Game> = visible
        .iter()
        .filter(|g| g.installed && g.shelf_id == "pc")
        .cloned()
        .collect();
    sort_recent_first(&mut pc_games);
    shelves.push(Shelf {
        id: "pc".to_string(),
        name_en: "PC".to_string(),
        name_it: "PC".to_string(),
        is_new_games: false,
        games: pc_games,
    });

    // Any extra auto-detected or custom emulator shelves that actually have games
    for (sid, label) in emulators::ALL_CONSOLE_SHELVES {
        if *sid == "sw" {
            continue;
        }
        let mut list: Vec<Game> = visible
            .iter()
            .filter(|g| g.installed && g.shelf_id == *sid)
            .cloned()
            .collect();
        if !list.is_empty() {
            sort_recent_first(&mut list);
            shelves.push(Shelf {
                id: (*sid).to_string(),
                name_en: (*label).to_string(),
                name_it: (*label).to_string(),
                is_new_games: false,
                games: list,
            });
        }
    }

    // Custom & Steam-imported categories pinned to top bar
    for cat in &cfg.ui.categories {
        if !cat.pinned {
            continue;
        }
        let ids: HashSet<&str> = cat.game_ids.iter().map(|s| s.as_str()).collect();
        let mut cat_games: Vec<Game> = visible
            .iter()
            .filter(|g| ids.contains(g.id.as_str()))
            .cloned()
            .collect();
        cat_games.sort_by(|a, b| {
            b.installed
                .cmp(&a.installed)
                .then_with(|| {
                    effective_last_played(b, history).cmp(&effective_last_played(a, history))
                })
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        shelves.push(Shelf {
            id: format!("cat:{}", cat.id),
            name_en: cat.name.clone(),
            name_it: cat.name.clone(),
            is_new_games: false,
            games: cat_games,
        });
    }

    // Uncategorized built-in shelf (non-deletable; includes all visible games not in any category)
    let categorized_ids: HashSet<&str> = cfg
        .ui
        .categories
        .iter()
        .flat_map(|c| c.game_ids.iter().map(|s| s.as_str()))
        .collect();
    let mut uncategorized_games: Vec<Game> = visible
        .iter()
        .filter(|g| !categorized_ids.contains(g.id.as_str()))
        .cloned()
        .collect();
    uncategorized_games.sort_by(|a, b| {
        b.installed
            .cmp(&a.installed)
            .then_with(|| effective_last_played(b, history).cmp(&effective_last_played(a, history)))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    shelves.push(Shelf {
        id: "uncategorized".to_string(),
        name_en: "Uncategorized".to_string(),
        name_it: "Senza categoria".to_string(),
        is_new_games: false,
        games: uncategorized_games,
    });

    // New Games shelf (owned uninstalled)
    let mut new_games: Vec<Game> = visible.iter().filter(|g| !g.installed).cloned().collect();
    new_games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    shelves.push(Shelf {
        id: "new".to_string(),
        name_en: "New Games".to_string(),
        name_it: "Nuovi giochi".to_string(),
        is_new_games: true,
        games: new_games,
    });

    // Apply custom top-bar shelf ordering across all shelves (built-in + categories)
    if !cfg.ui.shelf_order.is_empty() {
        let mut ordered: Vec<Shelf> = Vec::with_capacity(shelves.len());
        for sid in &cfg.ui.shelf_order {
            if let Some(pos) = shelves.iter().position(|s| &s.id == sid) {
                ordered.push(shelves.remove(pos));
            }
        }
        ordered.extend(shelves);
        shelves = ordered;
    }

    shelves
}

pub fn build_shelves(
    games: &[Game],
    cfg: &AppConfig,
    history: &HashMap<String, HistoryEntry>,
) -> Vec<Shelf> {
    let all = build_all_candidate_shelves(games, cfg, history);
    let filtered: Vec<Shelf> = all
        .iter()
        .filter(|s| {
            let user_hidden = cfg.ui.hidden_shelves.contains(&s.id);
            let empty_uncat_hidden = cfg.ui.hide_uncategorized_when_empty
                && s.id == "uncategorized"
                && s.games.is_empty();
            !user_hidden && !empty_uncat_hidden
        })
        .cloned()
        .collect();
    if filtered.is_empty() {
        all.into_iter().take(1).collect()
    } else {
        filtered
    }
}

pub fn effective_last_played(g: &Game, history: &HashMap<String, HistoryEntry>) -> u64 {
    let h = history.get(&g.id).map(|e| e.last).unwrap_or(0);
    let h_secs = if h > 10_000_000_000 { h / 1000 } else { h };
    h_secs.max(g.last_played)
}

pub fn effective_playtime_minutes(g: &Game, history: &HashMap<String, HistoryEntry>) -> u64 {
    let h_mins = history.get(&g.id).map(|e| e.ms / 60_000).unwrap_or(0);
    g.steam_minutes.max(h_mins)
}
