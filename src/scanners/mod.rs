pub mod achievements_multi;
pub mod emulators;
pub mod pc_scan;
pub mod steam;
pub mod stores;

use crate::model::{AppConfig, DetectedEmulator, Game, HistoryEntry, Shelf};
use crate::storage;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub games: Vec<Game>,
    pub detected_emulators: Vec<DetectedEmulator>,
}

pub fn scan_all(cfg: &AppConfig) -> ScanResult {
    let mut games = Vec::new();
    let mut installed_steam_ids = HashSet::new();
    let mut installed_titles = HashSet::new();

    // 1. Custom games (Switch Zelda launchers & user-added shortcuts)
    for cg in stores::build_custom_games(cfg) {
        installed_titles.insert(cg.title.to_ascii_lowercase());
        games.push(cg);
    }

    // 2. Installed Steam games
    for sg in steam::scan_installed_steam(&cfg.steam) {
        if let Some(appid) = &sg.appid {
            installed_steam_ids.insert(appid.clone());
        }
        installed_titles.insert(sg.title.to_ascii_lowercase());
        games.push(sg);
    }

    // 3. Installed Epic, GOG, Ubisoft games
    for eg in stores::scan_installed_epic(&cfg.stores) {
        installed_titles.insert(eg.title.to_ascii_lowercase());
        games.push(eg);
    }
    for gg in stores::scan_installed_gog(&cfg.stores) {
        installed_titles.insert(gg.title.to_ascii_lowercase());
        games.push(gg);
    }
    for ug in stores::scan_installed_ubisoft(&cfg.stores) {
        installed_titles.insert(ug.title.to_ascii_lowercase());
        games.push(ug);
    }
    for eag in stores::scan_installed_ea(&cfg.stores) {
        installed_titles.insert(eag.title.to_ascii_lowercase());
        games.push(eag);
    }
    for xbg in stores::scan_installed_xbox(&cfg.stores) {
        installed_titles.insert(xbg.title.to_ascii_lowercase());
        games.push(xbg);
    }

    // 4. Zero-maintenance auto-detected emulators (only if actually installed + have ROMs)
    let (detected_emulators, emu_games) = emulators::detect_emulators_and_games(&cfg.emulators);
    for em in emu_games {
        games.push(em);
    }

    // 5. Owned uninstalled games -> New Games shelf
    for ug in steam::scan_owned_uninstalled_steam(&cfg.steam, &installed_steam_ids) {
        installed_titles.insert(ug.title.to_ascii_lowercase());
        games.push(ug);
    }
    for eg in stores::scan_owned_uninstalled_epic(&cfg.stores, &installed_titles) {
        installed_titles.insert(eg.title.to_ascii_lowercase());
        games.push(eg);
    }
    for gg in stores::scan_owned_uninstalled_gog(&cfg.stores, &installed_titles) {
        installed_titles.insert(gg.title.to_ascii_lowercase());
        games.push(gg);
    }
    for xg in stores::scan_owned_uninstalled_xbox(&cfg.stores, &installed_titles) {
        installed_titles.insert(xg.title.to_ascii_lowercase());
        games.push(xg);
    }
    for ubg in stores::scan_owned_uninstalled_ubisoft(&cfg.stores, &installed_titles) {
        installed_titles.insert(ubg.title.to_ascii_lowercase());
        games.push(ubg);
    }
    for eag in stores::scan_owned_uninstalled_ea(&cfg.stores, &installed_titles) {
        installed_titles.insert(eag.title.to_ascii_lowercase());
        games.push(eag);
    }

    // Preserve every game ever detected installed as an uninstalled owned entry
    storage::merge_known_owned_with_scan(&mut games, &cfg.ui.removed_known_games);

    // Apply cached online metadata and per-game custom renames/covers from config
    let meta_cache = storage::load_game_meta_cache();
    for g in &mut games {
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
                .then_with(|| effective_last_played(b, history).cmp(&effective_last_played(a, history)))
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
