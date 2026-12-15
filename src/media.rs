use crate::model::{
    CoverCrop, CoverFraming, Game, GameInfo, GamePalette, Lang, WallpaperAspect, WallpaperItem,
    WallpaperMinRes, WallpaperSearchConfig,
};
use crate::storage;
use iced::widget::image as iced_img;
use image::imageops::FilterType;
use image::{GenericImageView, ImageBuffer, Rgba};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_WALLPAPERS_PER_GAME: usize = 5;

#[derive(Debug, Clone)]
pub struct SavedWallpaper {
    pub key: String,
    pub width: u32,
    pub height: u32,
    pub used_fallback: bool,
    pub became_active: bool,
    pub source_label: String,
}

pub fn gallery_key(game_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(game_id.as_bytes());
    let out = hasher.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn wallpaper_dir(game_id: &str) -> PathBuf {
    storage::data_dir()
        .join("game-wallpapers")
        .join(gallery_key(game_id))
}

pub fn list_wallpapers(game_id: &str) -> Vec<WallpaperItem> {
    let dir = wallpaper_dir(game_id);
    if !dir.is_dir() {
        return Vec::new();
    }
    let selected = fs::read_to_string(dir.join("selected.txt"))
        .unwrap_or_default()
        .trim()
        .to_string();

    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp") {
                continue;
            }
            let key = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let (width, height) = image::ImageReader::open(&p)
                .ok()
                .and_then(|r| r.with_guessed_format().ok())
                .and_then(|r| r.into_dimensions().ok())
                .unwrap_or((0, 0));
            items.push(WallpaperItem {
                selected: key == selected,
                key,
                path: p,
                width,
                height,
            });
        }
    }
    items.sort_by(|a, b| {
        b.selected
            .cmp(&a.selected)
            .then_with(|| wallpaper_age_key(a).cmp(&wallpaper_age_key(b)))
            .then_with(|| a.key.cmp(&b.key))
    });
    items
}

fn has_active_wallpaper(game_id: &str) -> bool {
    list_wallpapers(game_id).iter().any(|w| w.selected)
}

pub fn canonical_wallpaper_url(url: &str) -> String {
    let no_query = url.split('?').next().unwrap_or(url).trim();
    no_query
        .replacen(".1920x1080.", ".", 1)
        .replacen(".600x338.", ".", 1)
}

pub fn expand_steam_screenshot_urls(url: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(2);
    if url.contains(".1920x1080.") {
        out.push(url.replacen(".1920x1080.", ".", 1));
    }
    out.push(url.to_string());
    out
}

fn wallpaper_age_key(item: &WallpaperItem) -> u128 {
    let mtime_nanos = fs::metadata(&item.path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    if let Some(stem) = item.key.strip_prefix("wp-") {
        if let Some((num_part, _)) = stem.split_once('.') {
            if let Ok(ms) = num_part.parse::<u128>() {
                return ms * 1_000_000 + (mtime_nanos % 1_000_000);
            }
        }
    }
    mtime_nanos
}

pub fn prune_wallpapers_to_max(game_id: &str, target_max: usize) -> usize {
    let mut items = list_wallpapers(game_id);
    let mut removed = 0usize;
    while items.len() > target_max {
        let pick_idx = items
            .iter()
            .enumerate()
            .filter(|(_, w)| !w.selected)
            .min_by_key(|(_, w)| wallpaper_age_key(w))
            .map(|(i, _)| i)
            .or_else(|| {
                items
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, w)| wallpaper_age_key(w))
                    .map(|(i, _)| i)
            });
        let Some(idx) = pick_idx else {
            break;
        };
        let victim = items.remove(idx);
        let _ = fs::remove_file(&victim.path);
        removed += 1;
    }
    removed
}

pub fn resolve_active_wallpaper_path(game: &Game) -> Option<PathBuf> {
    let items = list_wallpapers(&game.id);
    if let Some(sel) = items.iter().find(|x| x.selected) {
        return Some(sel.path.clone());
    }
    if let Some(first) = items.first() {
        return Some(first.path.clone());
    }
    if let Some(hero) = &game.hero_path {
        let p = PathBuf::from(hero);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn select_wallpaper(game_id: &str, key: &str) -> Result<(), String> {
    let dir = wallpaper_dir(game_id);
    if !dir.join(key).exists() {
        return Err("Wallpaper file not found.".to_string());
    }
    storage::atomic_write_bytes(&dir.join("selected.txt"), key.as_bytes())
        .map_err(|e| e.to_string())
}

pub fn delete_wallpapers(game_id: &str, keep_selected: bool) -> Result<(), String> {
    let dir = wallpaper_dir(game_id);
    if !dir.is_dir() {
        return Ok(());
    }
    let selected = fs::read_to_string(dir.join("selected.txt"))
        .unwrap_or_default()
        .trim()
        .to_string();
    if !keep_selected {
        let _ = storage::atomic_write_bytes(&dir.join("selected.txt"), b"");
    }
    for item in list_wallpapers(game_id) {
        if keep_selected && item.key == selected {
            continue;
        }
        let _ = fs::remove_file(&item.path);
    }
    Ok(())
}

pub fn delete_single_wallpaper(game_id: &str, key: &str) -> Result<(), String> {
    let dir = wallpaper_dir(game_id);
    let target = dir.join(key);
    if target.is_file() {
        fs::remove_file(&target).map_err(|e| e.to_string())?;
    }
    let selected = fs::read_to_string(dir.join("selected.txt"))
        .unwrap_or_default()
        .trim()
        .to_string();
    if selected == key {
        let remaining = list_wallpapers(game_id);
        let next_key = remaining.first().map(|w| w.key.as_bytes()).unwrap_or(b"");
        let _ = storage::atomic_write_bytes(&dir.join("selected.txt"), next_key);
    }
    Ok(())
}

pub fn import_wallpaper_file(game_id: &str, src_path: &Path) -> Result<SavedWallpaper, String> {
    let bytes = fs::read(src_path).map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err("Invalid image dimensions.".to_string());
    }
    let dir = wallpaper_dir(game_id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let had_active = has_active_wallpaper(game_id);
    let _ = prune_wallpapers_to_max(game_id, MAX_WALLPAPERS_PER_GAME.saturating_sub(1));
    let key = format!("wp-{}.jpg", chrono::Utc::now().timestamp_millis());
    let dest = dir.join(&key);
    img.to_rgb8()
        .save_with_format(&dest, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    if !had_active {
        select_wallpaper(game_id, &key)?;
    }
    Ok(SavedWallpaper {
        key,
        width: w,
        height: h,
        used_fallback: false,
        became_active: !had_active,
        source_label: "Local file".to_string(),
    })
}

pub fn matches_wallpaper_filter(
    w: u32,
    h: u32,
    min_res: WallpaperMinRes,
    aspect: WallpaperAspect,
) -> bool {
    let (min_w, min_h) = min_res.min_dims();
    w >= min_w && h >= min_h && aspect.matches(w, h)
}

fn save_discovered_wallpaper(
    game_id: &str,
    dir: &Path,
    sources_file: &Path,
    seen_raw: &str,
    url: &str,
    img: &image::DynamicImage,
    used_fallback: bool,
    source_label: &str,
) -> Result<SavedWallpaper, String> {
    let had_active = has_active_wallpaper(game_id);
    let _ = prune_wallpapers_to_max(game_id, MAX_WALLPAPERS_PER_GAME.saturating_sub(1));
    let key = format!("wp-{}.jpg", chrono::Utc::now().timestamp_millis());
    let dest = dir.join(&key);
    img.to_rgb8()
        .save_with_format(&dest, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    let mut next_seen = seen_raw.to_string();
    if !next_seen.is_empty() && !next_seen.ends_with('\n') {
        next_seen.push('\n');
    }
    next_seen.push_str(&canonical_wallpaper_url(url));
    next_seen.push('\n');
    let _ = storage::atomic_write_bytes(sources_file, next_seen.as_bytes());
    if !had_active {
        select_wallpaper(game_id, &key)?;
    }
    Ok(SavedWallpaper {
        key,
        width: img.width(),
        height: img.height(),
        used_fallback,
        became_active: !had_active,
        source_label: source_label.to_string(),
    })
}

pub fn normalize_title_for_match(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if !prev_space && (ch.is_whitespace() || matches!(ch, ':' | '-' | '_' | '/' | '\'' | '’')) {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

pub fn titles_match_closely(query: &str, candidate: &str) -> bool {
    let a = normalize_title_for_match(query);
    let b = normalize_title_for_match(candidate);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let (shorter, longer) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    longer.starts_with(shorter.as_str())
        && (shorter.len() as f32 / longer.len() as f32) >= 0.65
}

pub fn format_gog_screenshot_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        return None;
    };
    Some(with_scheme.replace("{formatter}", "1600"))
}

async fn collect_steam_appid_art(
    client: &reqwest::Client,
    appid: &str,
    want_shots: bool,
    want_heroes: bool,
    out: &mut Vec<String>,
) {
    if want_shots {
        let api_url = format!("https://store.steampowered.com/api/appdetails?appids={appid}");
        if let Ok(resp) = client.get(api_url).send().await {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(shots) = json[appid]["data"]["screenshots"].as_array() {
                    for sc in shots {
                        if let Some(u) = sc["path_full"].as_str() {
                            out.push(u.to_string());
                        }
                    }
                }
            }
        }
    }
    if want_heroes {
        out.push(format!(
            "https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_hero_2x.jpg"
        ));
        out.push(format!(
            "https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_hero.jpg"
        ));
        out.push(format!(
            "https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/page_bg_raw.jpg"
        ));
    }
}

async fn collect_steam_title_art(client: &reqwest::Client, title: &str, out: &mut Vec<String>) {
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        percent_encode(title)
    );
    let Ok(resp) = client.get(&url).send().await else {
        return;
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return;
    };
    let Some(items) = json["items"].as_array() else {
        return;
    };
    let matched_id = items.iter().find_map(|item| {
        let name = item["name"].as_str()?;
        if titles_match_closely(title, name) {
            item["id"].as_u64().map(|n| n.to_string())
        } else {
            None
        }
    });
    if let Some(appid) = matched_id {
        collect_steam_appid_art(client, &appid, true, true, out).await;
    }
}

async fn collect_gog_art(client: &reqwest::Client, title: &str, out: &mut Vec<String>) {
    let url = format!(
        "https://catalog.gog.com/v1/catalog?limit=5&query=like%3A{}&productType=in%3Agame",
        percent_encode(title)
    );
    let Ok(resp) = client.get(&url).send().await else {
        return;
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return;
    };
    let Some(products) = json["products"].as_array() else {
        return;
    };
    for prod in products {
        let ptitle = prod["title"].as_str().unwrap_or("");
        if !titles_match_closely(title, ptitle) {
            continue;
        }
        if let Some(shots) = prod["screenshots"].as_array() {
            for s in shots {
                if let Some(raw) = s.as_str() {
                    if let Some(u) = format_gog_screenshot_url(raw) {
                        out.push(u);
                    }
                }
            }
        }
        if let Some(cov) = prod["coverHorizontal"].as_str() {
            if let Some(u) = format_gog_screenshot_url(cov) {
                out.push(u);
            }
        }
        break;
    }
}

async fn collect_nintendo_art(client: &reqwest::Client, title: &str, out: &mut Vec<String>) {
    let url = format!(
        "https://searching.nintendo-europe.com/en/select?q={}&rows=4&wt=json",
        percent_encode(title)
    );
    let Ok(resp) = client.get(&url).send().await else {
        return;
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return;
    };
    let Some(docs) = json["response"]["docs"].as_array() else {
        return;
    };
    for doc in docs {
        let dtitle = doc["title"].as_str().unwrap_or("");
        if !titles_match_closely(title, dtitle) {
            continue;
        }
        for key in ["image_url_h2x1_s", "hero_banner_url", "image_url_sq_l"] {
            if let Some(u) = doc[key].as_str() {
                if u.contains("_image500w") {
                    out.push(u.replace("_image500w", "_image1280w"));
                } else {
                    out.push(u.to_string());
                }
            }
        }
        break;
    }
}

pub fn wallhaven_query_url(
    title: &str,
    min_res: WallpaperMinRes,
    aspect: WallpaperAspect,
    with_wallpaper_word: bool,
) -> String {
    let cleaned = normalize_title_for_match(title);
    let base_q = if cleaned.is_empty() {
        title.trim().to_string()
    } else {
        cleaned
    };
    let q = if with_wallpaper_word {
        format!("{base_q} wallpaper")
    } else {
        base_q
    };
    let mut url = format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories=110&purity=100&sorting=relevance",
        percent_encode(&q)
    );
    let atleast = match min_res {
        WallpaperMinRes::Any => None,
        WallpaperMinRes::Hd720 => Some("1280x720"),
        WallpaperMinRes::Fhd1080 => Some("1920x1080"),
        WallpaperMinRes::Qhd1440 => Some("2560x1440"),
        WallpaperMinRes::Uhd4k => Some("3840x2160"),
    };
    if let Some(dim) = atleast {
        url.push_str("&atleast=");
        url.push_str(dim);
    }
    let ratios = match aspect {
        WallpaperAspect::Ratio16x9 => Some("16x9"),
        WallpaperAspect::Ratio16x10 => Some("16x10"),
        WallpaperAspect::Ratio21x9 => Some("21x9"),
        WallpaperAspect::AnyLandscape => Some("landscape"),
        WallpaperAspect::Any => None,
    };
    if let Some(r) = ratios {
        url.push_str("&ratios=");
        url.push_str(r);
    }
    url
}

async fn fetch_wallhaven_urls(client: &reqwest::Client, url: &str, out: &mut Vec<String>) {
    let Ok(resp) = client.get(url).send().await else {
        return;
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return;
    };
    let Some(items) = json["data"].as_array() else {
        return;
    };
    for item in items {
        let w = item["dimension_x"].as_u64().unwrap_or(0);
        if w > 0 && w < 1000 {
            continue;
        }
        if let Some(path) = item["path"].as_str() {
            out.push(path.to_string());
        }
    }
}

async fn collect_wallhaven_art(
    client: &reqwest::Client,
    title: &str,
    opts: &WallpaperSearchConfig,
    out: &mut Vec<String>,
) {
    let start_len = out.len();
    let q1 = wallhaven_query_url(title, opts.min_resolution, opts.aspect_ratio, true);
    fetch_wallhaven_urls(client, &q1, out).await;
    if out.len().saturating_sub(start_len) < 4 {
        let q2 = wallhaven_query_url(title, opts.min_resolution, opts.aspect_ratio, false);
        fetch_wallhaven_urls(client, &q2, out).await;
    }
    if out.len().saturating_sub(start_len) < 3
        && opts.allow_lower_res_fallback
        && opts.min_resolution != WallpaperMinRes::Any
    {
        let q3 = wallhaven_query_url(title, WallpaperMinRes::Any, opts.aspect_ratio, false);
        fetch_wallhaven_urls(client, &q3, out).await;
    }
}

async fn collect_steamgriddb_art(
    client: &reqwest::Client,
    title: &str,
    api_key: &str,
    out: &mut Vec<String>,
) {
    let key = api_key.trim();
    if key.is_empty() {
        return;
    }
    let auth = format!("Bearer {key}");
    let search_url = format!(
        "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
        percent_encode(title)
    );
    let Ok(resp) = client.get(&search_url).header("Authorization", &auth).send().await else {
        return;
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return;
    };
    let Some(results) = json["data"].as_array() else {
        return;
    };
    let game_id = results
        .iter()
        .find(|item| {
            item["name"]
                .as_str()
                .map(|n| titles_match_closely(title, n))
                .unwrap_or(false)
        })
        .or_else(|| results.first())
        .and_then(|item| item["id"].as_u64());
    let Some(gid) = game_id else {
        return;
    };
    let heroes_url = format!(
        "https://www.steamgriddb.com/api/v2/heroes/game/{gid}?nsfw=false&humor=false"
    );
    let Ok(resp) = client.get(&heroes_url).header("Authorization", &auth).send().await else {
        return;
    };
    let Ok(json) = resp.json::<serde_json::Value>().await else {
        return;
    };
    let Some(heroes) = json["data"].as_array() else {
        return;
    };
    let mut ranked: Vec<(u64, String)> = heroes
        .iter()
        .filter_map(|h| {
            let u = h["url"].as_str()?.to_string();
            let w = h["width"].as_u64().unwrap_or(0);
            let ht = h["height"].as_u64().unwrap_or(0);
            Some((w * ht, u))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, u) in ranked {
        out.push(u);
    }
}

pub async fn discover_official_wallpaper(
    game: &Game,
    opts: &WallpaperSearchConfig,
) -> Result<SavedWallpaper, String> {
    const MIN_FALLBACK_WIDTH: u32 = 1000;
    const MIN_FALLBACK_HEIGHT: u32 = 560;

    let client = reqwest::Client::builder()
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let mut tagged_urls: Vec<(String, &'static str)> = Vec::new();
    let is_steam_game =
        game.source == crate::model::GameSource::Steam && game.appid.is_some();

    if opts.include_steam_screenshots {
        for u in &game.info.shots {
            tagged_urls.push((u.clone(), "Steam"));
        }
    }
    if is_steam_game {
        if let Some(appid) = &game.appid {
            let mut steam_urls = Vec::new();
            collect_steam_appid_art(
                &client,
                appid,
                opts.include_steam_screenshots,
                opts.include_official_artwork,
                &mut steam_urls,
            )
            .await;
            for u in steam_urls {
                tagged_urls.push((u, "Steam"));
            }
        }
    }

    if opts.include_official_artwork {
        if let Some(h_url) = &game.hero_url {
            if !h_url.trim().is_empty() {
                tagged_urls.push((h_url.clone(), "Official"));
            }
        }

        // Zelda official wiki gallery for Switch custom titles
        let zelda_gallery = match game.id.as_str() {
            "custom-botw" => Some("Gallery:Breath_of_the_Wild"),
            "custom-totk" => Some("Gallery:Tears_of_the_Kingdom"),
            "custom-oot" => Some("Gallery:Ocarina_of_Time"),
            _ => None,
        };
        if let Some(title) = zelda_gallery {
            let api_url = format!(
                "https://www.zeldadungeon.net/wiki/api.php?action=query&format=json&generator=images&titles={title}&gimlimit=50&prop=imageinfo&iiprop=url|size"
            );
            if let Ok(resp) = client.get(api_url).send().await {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(pages) = json["query"]["pages"].as_object() {
                        for page in pages.values() {
                            let page_title = page["title"].as_str().unwrap_or("").to_ascii_lowercase();
                            if ["logo", "box", "portrait", "amiibo", "sprite", "icon", "cover", "packshot"]
                                .iter()
                                .any(|bad| page_title.contains(bad))
                            {
                                continue;
                            }
                            if let Some(info) = page["imageinfo"].as_array().and_then(|a| a.first()) {
                                let w = info["width"].as_u64().unwrap_or(0) as u32;
                                let h = info["height"].as_u64().unwrap_or(0) as u32;
                                let ok = matches_wallpaper_filter(w, h, opts.min_resolution, opts.aspect_ratio)
                                    || (opts.allow_lower_res_fallback
                                        && w >= MIN_FALLBACK_WIDTH
                                        && h >= MIN_FALLBACK_HEIGHT
                                        && (opts.aspect_ratio.matches(w, h) || w > h));
                                if ok {
                                    if let Some(u) = info["url"].as_str() {
                                        tagged_urls.push((u.to_string(), "Official Gallery"));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if !is_steam_game {
        if opts.include_web_wallpaper_search {
            let mut wh_urls = Vec::new();
            collect_wallhaven_art(&client, &game.title, opts, &mut wh_urls).await;
            for u in wh_urls {
                tagged_urls.push((u, "Wallhaven"));
            }
        }
        if opts.include_non_steam_sources {
            if !opts.steamgriddb_api_key.trim().is_empty() {
                let mut sgdb = Vec::new();
                collect_steamgriddb_art(&client, &game.title, &opts.steamgriddb_api_key, &mut sgdb)
                    .await;
                for u in sgdb {
                    tagged_urls.push((u, "SteamGridDB"));
                }
            }
            let mut gog = Vec::new();
            collect_gog_art(&client, &game.title, &mut gog).await;
            for u in gog {
                tagged_urls.push((u, "GOG"));
            }
            let mut st = Vec::new();
            collect_steam_title_art(&client, &game.title, &mut st).await;
            for u in st {
                tagged_urls.push((u, "Steam"));
            }
            if matches!(
                game.source,
                crate::model::GameSource::Custom | crate::model::GameSource::Emulator
            ) || matches!(game.shelf_id.as_str(), "sw" | "wiiu" | "n3ds" | "gc")
            {
                let mut nin = Vec::new();
                collect_nintendo_art(&client, &game.title, &mut nin).await;
                for u in nin {
                    tagged_urls.push((u, "Nintendo"));
                }
            }
        }
    } else if opts.include_web_wallpaper_search {
        let mut wh_urls = Vec::new();
        collect_wallhaven_art(&client, &game.title, opts, &mut wh_urls).await;
        for u in wh_urls {
            tagged_urls.push((u, "Wallhaven"));
        }
    }

    let dir = wallpaper_dir(&game.id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let sources_file = dir.join("sources.txt");
    let seen_raw = fs::read_to_string(&sources_file).unwrap_or_default();
    let seen_keys: std::collections::HashSet<String> = seen_raw
        .lines()
        .map(canonical_wallpaper_url)
        .filter(|s| !s.is_empty())
        .collect();

    let mut seen_candidates: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut candidate_urls: Vec<(String, &'static str)> = Vec::new();
    for (u, src) in tagged_urls {
        let trimmed = u.trim();
        if trimmed.is_empty() {
            continue;
        }
        let canon = canonical_wallpaper_url(trimmed);
        if canon.is_empty() || !seen_candidates.insert(canon.clone()) {
            continue;
        }
        if opts.skip_seen_urls && seen_keys.contains(&canon) {
            continue;
        }
        candidate_urls.push((trimmed.to_string(), src));
    }

    let mut best_fallback: Option<(u64, String, &'static str, image::DynamicImage)> = None;

    for (url, src) in candidate_urls.into_iter().take(30) {
        let canon = canonical_wallpaper_url(&url);
        for variant in expand_steam_screenshot_urls(&url) {
            let Ok(resp) = client.get(&variant).send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(bytes) = resp.bytes().await else {
                continue;
            };
            let Ok(img) = image::load_from_memory(&bytes) else {
                continue;
            };
            let (w, h) = img.dimensions();
            if matches_wallpaper_filter(w, h, opts.min_resolution, opts.aspect_ratio) {
                return save_discovered_wallpaper(
                    &game.id,
                    &dir,
                    &sources_file,
                    &seen_raw,
                    &canon,
                    &img,
                    false,
                    src,
                );
            }
            if opts.allow_lower_res_fallback
                && w >= MIN_FALLBACK_WIDTH
                && h >= MIN_FALLBACK_HEIGHT
                && (opts.aspect_ratio.matches(w, h) || w > h)
            {
                let area = (w as u64) * (h as u64);
                let replace = best_fallback
                    .as_ref()
                    .map(|(best_area, _, _, _)| area > *best_area)
                    .unwrap_or(true);
                if replace {
                    best_fallback = Some((area, canon.clone(), src, img));
                }
            }
            break;
        }
    }

    if let Some((_, url, src, img)) = best_fallback {
        return save_discovered_wallpaper(
            &game.id,
            &dir,
            &sources_file,
            &seen_raw,
            &url,
            &img,
            true,
            src,
        );
    }

    Err("No new matching wallpaper found. Check Wallpaper Search settings.".to_string())
}

pub fn import_custom_cover(game_id: &str, src_path: &Path) -> Result<String, String> {
    let bytes = fs::read(src_path).map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let dir = storage::data_dir().join("pc-covers");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(format!("{game_id}.jpg"));
    img.to_rgb8()
        .save_with_format(&dest, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

pub fn load_cover_handle(
    path: &Path,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Option<iced_img::Handle> {
    load_cover_handle_cropped(
        path,
        aspect_pct,
        radius_px,
        framing,
        CoverCrop::default(),
        desaturated,
        false,
    )
}

pub fn load_cover_handle_cropped(
    path: &Path,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    crop: CoverCrop,
    desaturated: bool,
    fast_filter: bool,
) -> Option<iced_img::Handle> {
    let bytes = fs::read(path).ok()?;
    decode_cover_bytes_cropped(
        &bytes,
        aspect_pct,
        radius_px,
        framing,
        crop,
        desaturated,
        fast_filter,
    )
}

pub fn compute_cover_crop_rect(
    src_w: u32,
    src_h: u32,
    target_w: u32,
    target_h: u32,
    framing: CoverFraming,
    crop: CoverCrop,
) -> (u32, u32, u32, u32) {
    let c = crop.clamped();
    let target_ratio = target_w as f32 / target_h.max(1) as f32;
    let src_ratio = src_w as f32 / src_h.max(1) as f32;
    let (base_w, base_h) = if src_ratio > target_ratio {
        let bh = src_h as f32;
        let bw = (bh * target_ratio).clamp(1.0, src_w as f32);
        (bw, bh)
    } else {
        let bw = src_w as f32;
        let bh = (bw / target_ratio).clamp(1.0, src_h as f32);
        (bw, bh)
    };
    let cw = (base_w / c.zoom).round().clamp(1.0, src_w as f32) as u32;
    let ch = (base_h / c.zoom).round().clamp(1.0, src_h as f32) as u32;
    let avail_x = src_w.saturating_sub(cw) as f32;
    let avail_y = src_h.saturating_sub(ch) as f32;
    let x_t = (0.5 - c.offset_x * 0.5).clamp(0.0, 1.0);
    let y_t = match framing {
        CoverFraming::Top => (0.0 - c.offset_y).clamp(0.0, 1.0),
        CoverFraming::Cover | CoverFraming::Contain => (0.5 - c.offset_y * 0.5).clamp(0.0, 1.0),
    };
    let cx = (avail_x * x_t).round() as u32;
    let cy = (avail_y * y_t).round() as u32;
    (cx.min(src_w.saturating_sub(cw)), cy.min(src_h.saturating_sub(ch)), cw, ch)
}

pub fn decode_cover_bytes(
    bytes: &[u8],
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Option<iced_img::Handle> {
    decode_cover_bytes_cropped(
        bytes,
        aspect_pct,
        radius_px,
        framing,
        CoverCrop::default(),
        desaturated,
        false,
    )
}

pub fn decode_cover_bytes_cropped(
    bytes: &[u8],
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    crop: CoverCrop,
    desaturated: bool,
    fast_filter: bool,
) -> Option<iced_img::Handle> {
    let img = image::load_from_memory(bytes).ok()?;
    let (src_w, src_h) = img.dimensions();
    if src_w == 0 || src_h == 0 {
        return None;
    }

    let c = crop.clamped();
    let filter = FilterType::Triangle;

    // Match shelf.rs's +10% taller cover proportions so pre-rounded corners align 1:1 with zero side-card clipping
    let ratio = ((aspect_pct as f32 / 100.0) / 1.10).clamp(0.52, 1.15);
    let target_w: u32 = if fast_filter { 360 } else { 480 };
    let target_h: u32 = ((target_w as f32 / ratio).round() as u32).clamp(280, 880);

    let mut rgba: ImageBuffer<Rgba<u8>, Vec<u8>> = match framing {
        CoverFraming::Cover | CoverFraming::Top => {
            let (cx, cy, cw, ch) =
                compute_cover_crop_rect(src_w, src_h, target_w, target_h, framing, c);
            img.crop_imm(cx, cy, cw, ch)
                .resize_exact(target_w, target_h, filter)
                .to_rgba8()
        }
        CoverFraming::Contain => {
            let fit_scale = (target_w as f32 / src_w as f32).min(target_h as f32 / src_h as f32);
            let sw = (src_w as f32 * fit_scale * c.zoom).round().max(1.0) as u32;
            let sh = (src_h as f32 * fit_scale * c.zoom).round().max(1.0) as u32;
            let scaled = img.resize_exact(sw, sh, filter).to_rgba8();
            let mut canvas =
                ImageBuffer::from_pixel(target_w, target_h, Rgba([22, 18, 28, 255]));
            let ox = ((target_w as i64 - sw as i64) / 2)
                + (c.offset_x * (target_w as f32 * 0.40)) as i64;
            let oy = ((target_h as i64 - sh as i64) / 2)
                + (c.offset_y * (target_h as f32 * 0.40)) as i64;
            image::imageops::overlay(&mut canvas, &scaled, ox, oy);
            canvas
        }
    };

    if desaturated {
        for px in rgba.pixels_mut() {
            let luma = (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32) as u8;
            px[0] = ((luma as u16 * 3 + 38) / 4) as u8;
            px[1] = ((luma as u16 * 3 + 32) / 4) as u8;
            px[2] = ((luma as u16 * 3 + 48) / 4) as u8;
        }
    }

    // Scale UI pixel radius cleanly to bitmap pixels so card borders align with 0 clipping artifacts
    let bmp_radius = (radius_px * (target_w as f32 / 260.0)).clamp(0.0, target_w as f32 * 0.42);
    apply_rounded_corners(&mut rgba, bmp_radius);
    Some(iced_img::Handle::from_rgba(
        target_w,
        target_h,
        rgba.into_raw(),
    ))
}

pub fn image_width(path: &Path) -> Option<u32> {
    let reader = image::ImageReader::open(path).ok()?;
    let dims = reader.into_dimensions().ok()?;
    Some(dims.0)
}

fn apply_rounded_corners(buf: &mut ImageBuffer<Rgba<u8>, Vec<u8>>, radius: f32) {
    let (w, h) = buf.dimensions();
    let wf = w as f32;
    let hf = h as f32;
    let r = radius.min(wf * 0.45).min(hf * 0.45);
    let ri = r.ceil() as u32;
    for y in 0..h {
        if y >= ri && y < h.saturating_sub(ri) {
            continue;
        }
        let cy = if y < ri { r } else { hf - r };
        for x in 0..w {
            if x >= ri && x < w.saturating_sub(ri) {
                continue;
            }
            let cx = if x < ri { r } else { wf - r };
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r + 0.7 {
                buf.get_pixel_mut(x, y)[3] = 0;
            } else if dist > r - 0.7 {
                let cov = ((r + 0.7 - dist) / 1.4).clamp(0.0, 1.0);
                let p = buf.get_pixel_mut(x, y);
                p[3] = (p[3] as f32 * cov) as u8;
            }
        }
    }
}

pub fn load_backdrop_handle(path: &Path) -> Option<iced_img::Handle> {
    let bytes = fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let (w, h) = img.dimensions();
    let resized = if w > 2560 || h > 1440 {
        img.resize(2560, 1440, FilterType::Triangle)
    } else {
        img
    };
    let (rw, rh) = resized.dimensions();
    let mut buf: ImageBuffer<Rgba<u8>, Vec<u8>> = resized.to_rgba8();
    // Bake subtle Night Purple atmospheric dimming + soft bottom vignette for high contrast at 360 Hz
    for y in 0..rh {
        let vy = y as f32 / rh.max(1) as f32;
        let dim = 0.42 - (vy * 0.16);
        for x in 0..rw {
            let p = buf.get_pixel_mut(x, y);
            p[0] = (p[0] as f32 * dim + 16.0).min(255.0) as u8;
            p[1] = (p[1] as f32 * dim + 12.0).min(255.0) as u8;
            p[2] = (p[2] as f32 * dim + 22.0).min(255.0) as u8;
        }
    }
    Some(iced_img::Handle::from_rgba(rw, rh, buf.into_raw()))
}

pub fn load_hero_banner_handle(path: &Path) -> Option<iced_img::Handle> {
    let bytes = fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let w = 1440u32;
    let h = 275u32;
    let resized = img.resize_to_fill(w, h, FilterType::Lanczos3);
    let mut buf: ImageBuffer<Rgba<u8>, Vec<u8>> = resized.to_rgba8();

    // Target opaque lower-panel surface #1e1924 -> rgb(30, 25, 36)
    let bg_r = 30.0f32;
    let bg_g = 25.0f32;
    let bg_b = 36.0f32;

    for y in 0..h {
        let vy = y as f32 / h as f32;
        // Decisive dark scrim across lower half so hero title, status & star remain crisp on bright art
        let blend = (vy / 0.92).clamp(0.0, 1.0).powf(1.05);
        let img_keep = (1.0 - blend) * 0.72 + 0.04;
        for x in 0..w {
            let p = buf.get_pixel_mut(x, y);
            p[0] = (p[0] as f32 * img_keep + bg_r * (1.0 - img_keep)).clamp(0.0, 255.0) as u8;
            p[1] = (p[1] as f32 * img_keep + bg_g * (1.0 - img_keep)).clamp(0.0, 255.0) as u8;
            p[2] = (p[2] as f32 * img_keep + bg_b * (1.0 - img_keep)).clamp(0.0, 255.0) as u8;
        }
    }

    // Round ONLY the top-left and top-right corners (22px) so bottom meets the solid divider cleanly
    let r = 22.0f32;
    let ri = r.ceil() as u32;
    let wf = w as f32;
    for y in 0..ri {
        let cy = r;
        for x in 0..w {
            if x >= ri && x < w - ri {
                continue;
            }
            let cx = if x < ri { r } else { wf - r };
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r + 0.7 {
                buf.get_pixel_mut(x, y)[3] = 0;
            } else if dist > r - 0.7 {
                let cov = ((r + 0.7 - dist) / 1.4).clamp(0.0, 1.0);
                let p = buf.get_pixel_mut(x, y);
                p[3] = (p[3] as f32 * cov) as u8;
            }
        }
    }

    Some(iced_img::Handle::from_rgba(w, h, buf.into_raw()))
}

pub async fn fetch_and_cache_remote_cover(
    game_id: &str,
    url: &str,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Option<(PathBuf, iced_img::Handle)> {
    let cache_dir = storage::data_dir().join("cover-cache");
    let _ = fs::create_dir_all(&cache_dir);
    let safe_name: String = game_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let cache_path = cache_dir.join(format!("{safe_name}.jpg"));

    if cache_path.exists() && image_width(&cache_path).unwrap_or(0) >= 420 {
        if let Some(h) = load_cover_handle(&cache_path, aspect_pct, radius_px, framing, desaturated) {
            return Some((cache_path, h));
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let handle = decode_cover_bytes(&bytes, aspect_pct, radius_px, framing, desaturated)?;
    let _ = storage::atomic_write_bytes(&cache_path, &bytes);
    Some((cache_path, handle))
}

pub async fn upgrade_steam_cover_2x(
    appid: &str,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Option<(PathBuf, iced_img::Handle)> {
    let art_dir = storage::data_dir().join("steam-art");
    let _ = fs::create_dir_all(&art_dir);
    let dest = art_dir.join(format!("{appid}_2x.jpg"));
    if dest.exists() {
        if let Some(h) = load_cover_handle(&dest, aspect_pct, radius_px, framing, desaturated) {
            return Some((dest, h));
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
        .ok()?;

    let candidates = [
        format!("https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"),
        format!("https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_capsule_2x.jpg"),
        format!("https://shared.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"),
    ];
    for url in candidates {
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(bytes) = resp.bytes().await else {
            continue;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        if img.width() >= 450 {
            let _ = storage::atomic_write_bytes(&dest, &bytes);
            if let Some(h) = decode_cover_bytes(&bytes, aspect_pct, radius_px, framing, desaturated) {
                return Some((dest, h));
            }
        }
    }
    None
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub async fn fetch_and_cache_emulator_cover(
    game_id: &str,
    title: &str,
    shelf_id: &str,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Option<(PathBuf, iced_img::Handle)> {
    let art_dir = storage::data_dir().join("pc-covers");
    let _ = fs::create_dir_all(&art_dir);
    let dest = art_dir.join(format!("{game_id}.jpg"));
    if dest.exists() {
        if let Some(h) = load_cover_handle(&dest, aspect_pct, radius_px, framing, desaturated) {
            return Some((dest, h));
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
        .ok()?;

    let q = percent_encode(title);
    let mut candidate_urls: Vec<String> = Vec::new();

    // 1. Official Nintendo Europe eShop packshots & key art (Switch / Wii U / 3DS)
    let fq = match shelf_id {
        "sw" => "type:GAME AND system_type:nintendoswitch*",
        "wiiu" => "type:GAME AND system_type:wiiu*",
        "n3ds" => "type:GAME AND system_type:nintendo3ds*",
        _ => "type:GAME",
    };
    let nintendo_url = format!(
        "https://searching.nintendo-europe.com/en/select?q={q}&fq={}&rows=4&wt=json",
        percent_encode(fq)
    );
    if let Ok(resp) = client.get(&nintendo_url).send().await {
        if let Ok(json) = resp.json::<serde_json::Value>().await {
            if let Some(docs) = json["response"]["docs"].as_array() {
                for doc in docs {
                    // Prefer full-bleed square/hero art (`image_url_sq_s`) without white packshot borders
                    if let Some(u) = doc["image_url_sq_s"].as_str() {
                        candidate_urls.push(u.replace("_image500w", "_image800w"));
                        candidate_urls.push(u.to_string());
                    }
                    if let Some(u) = doc["image_url"].as_str() {
                        candidate_urls.push(u.replace("_image500w", "_image800w"));
                        candidate_urls.push(u.to_string());
                    }
                }
            }
        }
    }

    // 2. Fallback: Libretro Boxarts CDN for all major classic/modern console systems
    let libretro_sys = match shelf_id {
        "sw" => Some("Nintendo - Nintendo Switch"),
        "wiiu" => Some("Nintendo - Wii U"),
        "n3ds" => Some("Nintendo - Nintendo 3DS"),
        "nds" => Some("Nintendo - Nintendo DS"),
        "gba" => Some("Nintendo - Game Boy Advance"),
        "n64" => Some("Nintendo - Nintendo 64"),
        "snes" => Some("Nintendo - Super Nintendo Entertainment System"),
        "nes" => Some("Nintendo - Nintendo Entertainment System"),
        "gc" => Some("Nintendo - GameCube"),
        "ps1" => Some("Sony - PlayStation"),
        "ps2" => Some("Sony - PlayStation 2"),
        "ps3" => Some("Sony - PlayStation 3"),
        "psp" => Some("Sony - PlayStation Portable"),
        "vita" => Some("Sony - PlayStation Vita"),
        "dc" => Some("Sega - Dreamcast"),
        "x360" => Some("Microsoft - Xbox 360"),
        _ => None,
    };
    if let Some(sys) = libretro_sys {
        candidate_urls.push(format!(
            "https://thumbnails.libretro.com/{}/Named_Boxarts/{}.png",
            percent_encode(sys),
            percent_encode(title)
        ));
        candidate_urls.push(format!(
            "https://thumbnails.libretro.com/{}/Named_Boxarts/{}%20(USA).png",
            percent_encode(sys),
            percent_encode(title)
        ));
        candidate_urls.push(format!(
            "https://thumbnails.libretro.com/{}/Named_Boxarts/{}%20(Europe).png",
            percent_encode(sys),
            percent_encode(title)
        ));
    }

    for url in candidate_urls {
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(bytes) = resp.bytes().await else {
            continue;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        if img.width() < 250 || img.height() < 250 {
            continue;
        }
        if img.to_rgb8().save_with_format(&dest, image::ImageFormat::Jpeg).is_ok() {
            if let Some(h) = load_cover_handle(&dest, aspect_pct, radius_px, framing, desaturated) {
                return Some((dest, h));
            }
        }
    }

    None
}

/// Download a high-res vertical cover for any non-Steam game (SteamGridDB -> Steam Store -> GOG -> Wikipedia portrait).
pub async fn fetch_and_cache_any_game_cover(
    game_id: &str,
    title: &str,
    shelf_id: &str,
    steamgriddb_key: &str,
    aspect_pct: u16,
    radius_px: f32,
    framing: CoverFraming,
    desaturated: bool,
) -> Option<(PathBuf, iced_img::Handle)> {
    let art_dir = storage::data_dir().join("pc-covers");
    let _ = fs::create_dir_all(&art_dir);
    let safe_name: String = game_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let dest = art_dir.join(format!("{safe_name}.jpg"));
    if dest.exists() && image_width(&dest).unwrap_or(0) >= 260 {
        if let Some(h) = load_cover_handle(&dest, aspect_pct, radius_px, framing, desaturated) {
            return Some((dest, h));
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
        .ok()?;

    let mut urls: Vec<String> = Vec::new();
    let q = percent_encode(title);

    // 1. SteamGridDB vertical grids (600x900) if API key configured
    if !steamgriddb_key.trim().is_empty() {
        let auth = format!("Bearer {}", steamgriddb_key.trim());
        let search_url = format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{q}");
        if let Ok(resp) = client
            .get(&search_url)
            .header("Authorization", &auth)
            .send()
            .await
        {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(gid) = json["data"]
                    .as_array()
                    .and_then(|arr| {
                        arr.iter().find(|g| {
                            g["name"]
                                .as_str()
                                .is_some_and(|n| titles_match_closely(title, n))
                        })
                    })
                    .and_then(|g| g["id"].as_u64())
                {
                    let grids_url = format!(
                        "https://www.steamgriddb.com/api/v2/grids/game/{gid}?dimensions=600x900,660x930&limit=5"
                    );
                    if let Ok(gr) = client
                        .get(&grids_url)
                        .header("Authorization", &auth)
                        .send()
                        .await
                    {
                        if let Ok(gjson) = gr.json::<serde_json::Value>().await {
                            if let Some(items) = gjson["data"].as_array() {
                                for it in items {
                                    if let Some(u) = it["url"].as_str() {
                                        urls.push(u.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Steam Store search -> library_600x900_2x / 600x900
    let steam_search =
        format!("https://store.steampowered.com/api/storesearch/?term={q}&l=english&cc=US");
    if let Ok(resp) = client.get(&steam_search).send().await {
        if let Ok(json) = resp.json::<serde_json::Value>().await {
            if let Some(items) = json["items"].as_array() {
                for it in items.iter().take(4) {
                    let name = it["name"].as_str().unwrap_or("");
                    if !titles_match_closely(title, name) {
                        continue;
                    }
                    if let Some(id_num) = it["id"].as_u64() {
                        let aid = id_num.to_string();
                        urls.push(format!(
                            "https://shared.steamstatic.com/store_item_assets/steam/apps/{aid}/library_600x900_2x.jpg"
                        ));
                        urls.push(format!(
                            "https://shared.steamstatic.com/store_item_assets/steam/apps/{aid}/library_600x900.jpg"
                        ));
                        urls.push(format!(
                            "https://shared.steamstatic.com/store_item_assets/steam/apps/{aid}/header.jpg"
                        ));
                    }
                }
            }
        }
    }

    // 3. GOG Catalog vertical cover
    let gog_url = format!(
        "https://catalog.gog.com/v1/catalog?limit=4&locale=en-US&order=desc:score&productType=in:game,pack&query=like:{q}"
    );
    if let Ok(resp) = client.get(&gog_url).send().await {
        if let Ok(json) = resp.json::<serde_json::Value>().await {
            if let Some(prods) = json["products"].as_array() {
                for p in prods {
                    let p_title = p["title"].as_str().unwrap_or("");
                    if !titles_match_closely(title, p_title) {
                        continue;
                    }
                    if let Some(u) = p["coverVertical"].as_str() {
                        urls.push(u.to_string());
                    }
                }
            }
        }
    }

    // 4. Wikipedia page image (only >= 260px wide so low-res icons are rejected cleanly)
    if let Some(wiki_thumb) = fetch_wikipedia_image_url(&client, title, shelf_id).await {
        urls.push(wiki_thumb);
    }

    for url in urls {
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(bytes) = resp.bytes().await else {
            continue;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        if img.width() < 260 || img.height() < 200 {
            continue;
        }
        if img
            .to_rgb8()
            .save_with_format(&dest, image::ImageFormat::Jpeg)
            .is_ok()
        {
            if let Some(h) = load_cover_handle(&dest, aspect_pct, radius_px, framing, desaturated) {
                return Some((dest, h));
            }
        }
    }

    None
}

async fn fetch_wikipedia_image_url(
    client: &reqwest::Client,
    title: &str,
    shelf_id: &str,
) -> Option<String> {
    let hint = match shelf_id {
        "pc" => "video game",
        "sw" => "Switch video game",
        other => other,
    };
    let search_q = percent_encode(&format!("{title} {hint}"));
    let url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch={search_q}&srlimit=3&format=json"
    );
    let json: serde_json::Value = client.get(&url).send().await.ok()?.json().await.ok()?;
    let results = json["query"]["search"].as_array()?;
    let page_title = results
        .iter()
        .find_map(|r| {
            let t = r["title"].as_str()?;
            titles_match_closely(title, t).then(|| t.to_string())
        })
        .or_else(|| {
            results
                .first()
                .and_then(|r| r["title"].as_str())
                .map(|s| s.to_string())
        })?;

    let summary_url = format!(
        "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
        percent_encode(&page_title.replace(' ', "_"))
    );
    let sum: serde_json::Value = client
        .get(&summary_url)
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    sum["originalimage"]["source"]
        .as_str()
        .or_else(|| sum["thumbnail"]["source"].as_str())
        .map(|s| s.to_string())
}

/// Fetch online game metadata (synopsis, studio/developer, release year, genres, source URL)
/// AND extract dominant colors from found store/thumbnail artwork if available.
pub async fn fetch_online_game_info(
    title: &str,
    console_hint: Option<&str>,
    lang: Lang,
) -> (GameInfo, Option<GamePalette>) {
    let mut info = GameInfo::default();
    let mut palette: Option<GamePalette> = None;

    let Ok(client) = reqwest::Client::builder()
        .user_agent("Gameshelf/1.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()
    else {
        return (info, palette);
    };

    let q = percent_encode(title);
    let l_param = match lang {
        Lang::En => "english",
        Lang::It => "italian",
    };

    // 1. Steam Store Search -> appdetails
    let steam_search =
        format!("https://store.steampowered.com/api/storesearch/?term={q}&l=english&cc=US");
    if let Ok(resp) = client.get(&steam_search).send().await {
        if let Ok(json) = resp.json::<serde_json::Value>().await {
            if let Some(items) = json["items"].as_array() {
                if let Some(id_num) = items
                    .iter()
                    .find(|it| {
                        it["name"]
                            .as_str()
                            .is_some_and(|n| titles_match_closely(title, n))
                    })
                    .and_then(|it| it["id"].as_u64())
                {
                    let app_url = format!(
                        "https://store.steampowered.com/api/appdetails?appids={id_num}&l={l_param}"
                    );
                    if let Ok(app_resp) = client.get(&app_url).send().await {
                        if let Ok(app_json) = app_resp.json::<serde_json::Value>().await {
                            let id_s = id_num.to_string();
                            let entry = &app_json[&id_s];
                            if entry["success"].as_bool() == Some(true) {
                                let d = &entry["data"];
                                info.overview = d["short_description"]
                                    .as_str()
                                    .map(storage::decode_basic_html_entities)
                                    .filter(|s| !s.is_empty());
                                if let Some(rel) = d["release_date"]["date"].as_str() {
                                    let rel = rel.trim();
                                    if !rel.is_empty() {
                                        info.release = Some(rel.to_string());
                                        info.year = rel
                                            .split_whitespace()
                                            .find(|tok| {
                                                tok.len() == 4
                                                    && tok.chars().all(|c| c.is_ascii_digit())
                                            })
                                            .map(|s| s.to_string());
                                    }
                                }
                                if let Some(devs) = d["developers"].as_array() {
                                    let joined = devs
                                        .iter()
                                        .filter_map(|v| v.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    if !joined.is_empty() {
                                        info.dev = Some(joined);
                                    }
                                }
                                if let Some(pubs) = d["publishers"].as_array() {
                                    let joined = pubs
                                        .iter()
                                        .filter_map(|v| v.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    if !joined.is_empty() {
                                        info.pub_name = Some(joined);
                                    }
                                }
                                if let Some(genres) = d["genres"].as_array() {
                                    let joined = genres
                                        .iter()
                                        .filter_map(|v| v["description"].as_str())
                                        .collect::<Vec<_>>()
                                        .join("; ");
                                    if !joined.is_empty() {
                                        info.genres = Some(joined);
                                    }
                                }
                                info.source_url =
                                    Some(format!("https://store.steampowered.com/app/{id_s}/"));
                                if let Some(hdr) = d["header_image"].as_str() {
                                    if let Some(p) =
                                        sample_remote_image_palette(&client, hdr, title).await
                                    {
                                        palette = Some(p);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Wikipedia localized summary (Genshin Impact, osu!, Zelda, PS2/Switch/console exclusives)
    if info.overview.is_none() || info.dev.is_none() || palette.is_none() {
        let wiki_langs: &[&str] = match lang {
            Lang::It => &["it", "en"],
            Lang::En => &["en"],
        };
        let suffix = match console_hint {
            Some("sw") => "Nintendo Switch video game",
            Some("ps2") => "PlayStation 2 video game",
            Some("gc") => "GameCube Wii video game",
            Some("wiiu") => "Wii U video game",
            Some("n3ds") => "Nintendo 3DS video game",
            _ => "video game",
        };
        'wiki_lang: for wl in wiki_langs {
            let search_q = percent_encode(&format!("{title} {suffix}"));
            let search_url = format!(
                "https://{wl}.wikipedia.org/w/api.php?action=query&list=search&srsearch={search_q}&srlimit=3&format=json"
            );
            let Ok(resp) = client.get(&search_url).send().await else {
                continue;
            };
            let Ok(json) = resp.json::<serde_json::Value>().await else {
                continue;
            };
            let Some(results) = json["query"]["search"].as_array() else {
                continue;
            };
            let Some(page_title) = results
                .iter()
                .find_map(|r| {
                    let t = r["title"].as_str()?;
                    titles_match_closely(title, t).then(|| t.to_string())
                })
                .or_else(|| {
                    results
                        .first()
                        .and_then(|r| r["title"].as_str())
                        .map(|s| s.to_string())
                })
            else {
                continue;
            };

            let summary_url = format!(
                "https://{wl}.wikipedia.org/api/rest_v1/page/summary/{}",
                percent_encode(&page_title.replace(' ', "_"))
            );
            if let Ok(sresp) = client.get(&summary_url).send().await {
                if let Ok(sum) = sresp.json::<serde_json::Value>().await {
                    if info.overview.is_none() {
                        if let Some(ex) = sum["extract"].as_str() {
                            let clean = ex.trim();
                            if !clean.is_empty() {
                                info.overview = Some(clean.to_string());
                            }
                        }
                    }
                    if info.year.is_none() {
                        if let Some(ex) = sum["extract"].as_str() {
                            if let Some(y) = extract_year_from_text(ex) {
                                info.year = Some(y.clone());
                                if info.release.is_none() {
                                    info.release = Some(y);
                                }
                            }
                        }
                    }
                    if info.genres.is_none() {
                        if let Some(desc) = sum["description"].as_str() {
                            if !desc.trim().is_empty() {
                                info.genres = Some(desc.trim().to_string());
                            }
                        }
                    }
                    if info.source_url.is_none() {
                        if let Some(u) = sum["content_urls"]["desktop"]["page"].as_str() {
                            info.source_url = Some(u.to_string());
                        }
                    }
                    if palette.is_none() {
                        if let Some(thumb) = sum["thumbnail"]["source"].as_str() {
                            palette = sample_remote_image_palette(&client, thumb, title).await;
                        }
                    }
                    if info.overview.is_some() {
                        break 'wiki_lang;
                    }
                }
            }
        }
    }

    (info, palette)
}

fn extract_year_from_text(s: &str) -> Option<String> {
    for tok in s.split(|c: char| !c.is_ascii_digit()) {
        if tok.len() == 4 {
            if let Ok(y) = tok.parse::<u32>() {
                if (1985..=2030).contains(&y) {
                    return Some(tok.to_string());
                }
            }
        }
    }
    None
}

async fn sample_remote_image_palette(
    client: &reqwest::Client,
    url: &str,
    title: &str,
) -> Option<GamePalette> {
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    dominant_palette_from_dynamic_image(&img, title)
}

/// Extract dominant signature colors from a local artwork image or Windows `.exe` icon,
/// falling back cleanly to a deterministic jewel/neon palette suited to Night Purple.
pub fn extract_palette_from_exe_or_image(
    exe_path: Option<&str>,
    img_path: Option<&str>,
    title: &str,
    platform: &str,
) -> GamePalette {
    if let Some(path_str) = img_path {
        let p = Path::new(path_str);
        if p.is_file() {
            if let Ok(img) = image::open(p) {
                if let Some(pal) = dominant_palette_from_dynamic_image(&img, title) {
                    return pal;
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    if let Some(exe_str) = exe_path {
        let p = Path::new(exe_str);
        if p.is_file() {
            if let Some(pal) = extract_palette_from_windows_exe_icon(p, title) {
                return pal;
            }
        }
    }

    deterministic_game_palette(title, platform)
}

pub fn deterministic_game_palette(title: &str, platform: &str) -> GamePalette {
    let curated: &[([u8; 3], [u8; 3])] = &[
        ([255, 102, 170], [255, 179, 217]), // osu! pink
        ([79, 195, 247], [245, 215, 130]),  // Genshin sky / gold
        ([56, 217, 169], [232, 196, 104]),  // Hyrule emerald / gold
        ([59, 130, 246], [147, 197, 253]),  // Persona / PlayStation azure
        ([166, 124, 255], [220, 198, 255]), // Night Purple lavender
        ([251, 146, 60], [253, 224, 71]),   // Solar amber
        ([244, 63, 94], [253, 164, 175]),   // Crimson rose
        ([34, 211, 238], [165, 243, 252]),  // Cyber cyan
    ];

    let low = title.to_ascii_lowercase();
    if low.contains("osu!") || low.contains("osulazer") {
        return GamePalette {
            primary: curated[0].0,
            highlight: curated[0].1,
        };
    }
    if low.contains("genshin") {
        return GamePalette {
            primary: curated[1].0,
            highlight: curated[1].1,
        };
    }
    if low.contains("zelda") {
        return GamePalette {
            primary: curated[2].0,
            highlight: curated[2].1,
        };
    }
    if low.contains("persona") {
        return GamePalette {
            primary: curated[3].0,
            highlight: curated[3].1,
        };
    }

    let mut hash = 2166136261u32;
    for b in title.bytes().chain(platform.bytes()) {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let idx = (hash as usize) % curated.len();
    GamePalette {
        primary: curated[idx].0,
        highlight: curated[idx].1,
    }
}

fn dominant_palette_from_dynamic_image(
    img: &image::DynamicImage,
    _title: &str,
) -> Option<GamePalette> {
    let small = img.resize(32, 32, FilterType::Triangle).to_rgba8();
    quantize_rgba_palette(small.as_raw())
}

fn quantize_rgba_palette(rgba: &[u8]) -> Option<GamePalette> {
    let mut bucket_score = [0.0f32; 12];
    let mut bucket_r = [0.0f32; 12];
    let mut bucket_g = [0.0f32; 12];
    let mut bucket_b = [0.0f32; 12];

    for px in rgba.chunks_exact(4) {
        let a = px[3] as f32 / 255.0;
        if a < 0.4 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let delta = max_c - min_c;
        if max_c < 0.22 || delta < 0.14 {
            continue;
        }
        let sat = delta / max_c;
        let hue = if (max_c - r).abs() < 1e-4 {
            ((g - b) / delta).rem_euclid(6.0)
        } else if (max_c - g).abs() < 1e-4 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        let b_idx = ((hue * 2.0).floor() as usize).min(11);
        let weight = a * sat * max_c;
        bucket_score[b_idx] += weight;
        bucket_r[b_idx] += r * weight;
        bucket_g[b_idx] += g * weight;
        bucket_b[b_idx] += b * weight;
    }

    let (best_idx, &best_w) = bucket_score
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))?;
    if best_w <= 0.01 {
        return None;
    }

    let pr = ((bucket_r[best_idx] / best_w) * 255.0).clamp(70.0, 255.0) as u8;
    let pg = ((bucket_g[best_idx] / best_w) * 255.0).clamp(70.0, 255.0) as u8;
    let pb = ((bucket_b[best_idx] / best_w) * 255.0).clamp(70.0, 255.0) as u8;

    let hr = (pr as f32 + (255.0 - pr as f32) * 0.45) as u8;
    let hg = (pg as f32 + (255.0 - pg as f32) * 0.45) as u8;
    let hb = (pb as f32 + (255.0 - pb as f32) * 0.45) as u8;

    Some(GamePalette {
        primary: [pr, pg, pb],
        highlight: [hr, hg, hb],
    })
}

#[cfg(target_os = "windows")]
fn extract_palette_from_windows_exe_icon(exe_path: &Path, title: &str) -> Option<GamePalette> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows_sys::Win32::UI::Shell::ExtractIconExW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetIconInfo, HICON, ICONINFO,
    };

    let wide: Vec<u16> = exe_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut hicon: HICON = std::ptr::null_mut();
    let extracted =
        unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut hicon, std::ptr::null_mut(), 1) };
    if extracted == 0 || hicon.is_null() {
        return None;
    }

    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetIconInfo(hicon, &mut info) };
    if ok == 0 || info.hbmColor.is_null() {
        unsafe {
            if !info.hbmMask.is_null() {
                DeleteObject(info.hbmMask as HGDIOBJ);
            }
            DestroyIcon(hicon);
        }
        return None;
    }

    let mut bmp: BITMAP = unsafe { std::mem::zeroed() };
    let obj_sz = unsafe {
        GetObjectW(
            info.hbmColor as HGDIOBJ,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bmp as *mut _ as *mut _,
        )
    };
    let mut out_pal = None;
    if obj_sz > 0 && bmp.bmWidth > 0 && bmp.bmHeight.abs() > 0 && bmp.bmWidth <= 512 {
        let w = bmp.bmWidth;
        let h = bmp.bmHeight.abs();
        let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        };
        let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
        let hdc = unsafe { GetDC(std::ptr::null_mut()) };
        if !hdc.is_null() {
            let lines = unsafe {
                GetDIBits(
                    hdc,
                    info.hbmColor,
                    0,
                    h as u32,
                    pixels.as_mut_ptr() as *mut _,
                    &mut bi,
                    DIB_RGB_COLORS,
                )
            };
            unsafe { ReleaseDC(std::ptr::null_mut(), hdc) };
            if lines > 0 {
                for px in pixels.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                let _ = title;
                out_pal = quantize_rgba_palette(&pixels);
            }
        }
    }

    unsafe {
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor as HGDIOBJ);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask as HGDIOBJ);
        }
        DestroyIcon(hicon);
    }

    out_pal
}

pub async fn fetch_and_cache_ach_icon(
    game_id: &str,
    ach_id: &str,
    url: &str,
    locked: bool,
) -> Option<iced_img::Handle> {
    let cache_dir = storage::data_dir().join("ach-cache").join(game_id);
    let _ = fs::create_dir_all(&cache_dir);
    let safe: String = ach_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let path = cache_dir.join(format!("{safe}.jpg"));
    let bytes = if path.exists() {
        fs::read(&path).ok()?
    } else {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .ok()?;
        let resp = client.get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let b = resp.bytes().await.ok()?.to_vec();
        let _ = storage::atomic_write_bytes(&path, &b);
        b
    };
    let img = image::load_from_memory(&bytes).ok()?;
    let resized = img.resize_exact(64, 64, FilterType::Triangle);
    let mut rgba = resized.to_rgba8();
    if locked {
        for px in rgba.pixels_mut() {
            let luma = (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32) as u8;
            let dimmed = (luma as f32 * 0.65) as u8;
            px[0] = dimmed;
            px[1] = dimmed;
            px[2] = (dimmed as u16 + 8).min(255) as u8;
        }
    }
    Some(iced_img::Handle::from_rgba(64, 64, rgba.into_raw()))
}
