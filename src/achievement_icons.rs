//! One icon source for Details, Now Playing and unlock notifications.
use crate::{media, net, storage};
use image::DynamicImage;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

pub const PARALLEL: usize = 6;
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(PARALLEL);
const MAX_BYTES: u64 = 4 * 1024 * 1024;

pub fn key(game: &str, ach: &crate::model::Achievement) -> String {
    format!("{game}:{}:{}", ach.id, !ach.unlocked)
}

fn cache_path(game: &str, id: &str, url: &str) -> Option<PathBuf> {
    if game.is_empty()
        || game.contains(['/', '\\', ':'])
        || game.ends_with(['.', ' '])
        || id.is_empty()
    {
        return None;
    }
    let mut safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Some providers serve different images before and after the unlock.
    // Preserve existing Steam paths. Never put a remote URL in a file name.
    if !game.starts_with("steam-") && !url.is_empty() {
        let digest = sha2::Sha256::digest(url.split('?').next()?.as_bytes());
        safe.push_str(&format!("-{}", hex::encode(&digest[..10])));
    }
    Some(
        storage::data_dir()
            .join("ach-cache")
            .join(game)
            .join(format!("{safe}.jpg")),
    )
}
fn read_icon(p: &Path) -> Option<Vec<u8>> {
    let meta = p.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    std::fs::read(p).ok()
}
pub fn cached(game: &str, id: &str, url: &str) -> Option<DynamicImage> {
    let bytes = read_icon(&cache_path(game, id, url)?)?;
    media::decode_bounded(&bytes).ok()
}
fn steam_asset<'a>(game: &str, url: &'a str) -> Option<(&'a str, String)> {
    let app = game.strip_prefix("steam-")?;
    if app.parse::<u32>().is_err() {
        return None;
    }
    let file = url.strip_prefix(&format!(
        "https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/{app}/"
    ))?;
    let hash = file.strip_suffix(".jpg")?;
    if hash.len() != 40 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        hash,
        format!("https://shared.steamstatic.com/community_assets/images/apps/{app}/{file}"),
    ))
}

// Steam names files by an internal cache key. The public schema names
// the same JPEG by content. Index just this game, once per batch, on a miss.
fn index(dir: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    if let Ok(files) = std::fs::read_dir(dir) {
        for entry in files.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.len() != 40 || !name.bytes().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            if let Some(b) = read_icon(&entry.path()) {
                out.insert(hex::encode(Sha1::digest(b)), entry.path());
            }
        }
    }
    out
}

#[derive(Default)]
pub struct Batch {
    steam_dir: Option<PathBuf>,
    index: OnceLock<HashMap<String, PathBuf>>,
    client: OnceLock<Option<net::Client>>,
}
impl Batch {
    pub fn new(steam_dir: Option<PathBuf>) -> Self {
        Self {
            steam_dir,
            ..Self::default()
        }
    }
    fn store(&self, path: &Path, bytes: &[u8]) -> Option<DynamicImage> {
        if bytes.len() as u64 > MAX_BYTES {
            return None;
        }
        let image = media::decode_bounded(bytes).ok()?;
        let _ = storage::atomic_write_bytes(path, bytes);
        Some(image)
    }
    pub async fn load(&self, game: &str, id: &str, url: &str) -> Option<DynamicImage> {
        let _permit = SLOTS.acquire().await.ok()?;
        let path = cache_path(game, id, url)?;
        if let Some(img) = cached(game, id, url) {
            return Some(img);
        }
        let asset = steam_asset(game, url);
        if let (Some(dir), Some((hash, _))) = (&self.steam_dir, &asset) {
            let files = self.index.get_or_init(|| index(dir));
            if let Some(b) = files.get(*hash).and_then(|p| read_icon(p)) {
                if let Some(img) = self.store(&path, &b) {
                    return Some(img);
                }
            }
        }
        if !url.is_empty() && !net::offline() {
            let client = self
                .client
                .get_or_init(|| {
                    net::Client::builder("art-and-catalog")
                        .timeout(Duration::from_secs(6))
                        .build()
                        .ok()
                })
                .as_ref()?;
            // Prefer the current community asset host for validated Steam
            // hashes. Keep the provider URL as a fallback on CDN errors.
            for target in asset.as_ref().map(|(_, u)| u.as_str()).into_iter().chain(std::iter::once(url)) {
                let Ok(resp) = client.get(target).send().await else {
                    continue;
                };
                if !resp.status().is_success() {
                    continue;
                }
                let Ok(b) = resp.bytes().await else { continue };
                if let Some(img) = self.store(&path, &b) {
                    return Some(img);
                }
            }
        }
        if !game.starts_with("steam-") && !url.is_empty() {
            cached(game, id, "")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::*, state::Message, test_app};

    #[test]
    fn complete_library_retries_failures_in_both_views() {
        let mut app = test_app();
        let gid = app.games[0].id.clone();
        app.details_game_id = Some(gid.clone());
        app.active_modal = ActiveModal::Details(DetailsTab::Achievements);
        app.achievement_source = Some((gid.clone(), app.config.language));
        app.achievement_request = 5;
        let items = (0..75)
            .map(|id| Achievement {
                id: id.to_string(),
                name: "Example".into(),
                unlocked: false,
                description: String::new(),
                icon_url: Some("https://example.com/ach.png".into()),
                unlock_time: 0,
                rarity_pct: None,
            })
            .collect::<Vec<_>>();
        let mut last = items[74].clone();
        let key_locked = key(&gid, &last);
        let mut summary = AchievementSummary {
            total: items.len(),
            items,
            ..Default::default()
        };
        let _ = app.update(Message::AchievementsLoaded {
            game_id: gid.clone(),
            request: 5,
            preview: false,
            summary: Some(summary.clone()),
        });
        assert_eq!(app.loading_ach_icons.len(), 75);
        assert!(app.loading_ach_icons.contains(&key_locked));
        let _ = app.update(Message::AchIconLoaded {
            key: key_locked.clone(),
            handle: None,
        });
        assert!(!app.loading_ach_icons.contains(&key_locked));
        app.playing_game_id = Some(gid.clone());
        app.active_modal = ActiveModal::NowPlaying;
        let _ = app.load_visible_icons();
        assert!(app.loading_ach_icons.contains(&key_locked));
        let _ = app.update(Message::AchIconLoaded {
            key: key_locked.clone(),
            handle: Some(media::achievement_handle(
                DynamicImage::new_rgba8(2, 2),
                true,
            )),
        });
        assert!(app.ach_icons.contains_key(&key(&gid, &last)));
        last.unlocked = true;
        assert_ne!(key_locked, key(&gid, &last));
        summary.items.clear();
        summary.total = 0;
        for request in [4, 5] {
            let _ = app.update(Message::AchievementsLoaded {
                game_id: gid.clone(),
                request,
                preview: false,
                summary: Some(summary.clone()),
            });
            assert_eq!(app.active_achievements.as_ref().unwrap().total, 75);
        }
        let _ = app.load_achievements(app.games[1].clone(), false);
        assert!(app.active_achievements.is_none());
        assert!(!app.achievements_match(&gid));
    }

    #[test]
    fn cache_does_not_mix_provider_variants_or_escape_game_dir() {
        assert!(cache_path("../private", "id", "").is_none());
        assert!(cache_path("..", "id", "").is_none());
        assert_ne!(
            cache_path("epic-1", "id", "https://example.com/locked"),
            cache_path("epic-1", "id", "https://example.com/open")
        );
        assert!(steam_asset("steam-2","https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/1/0123456789012345678901234567890123456789.jpg").is_none());
    }

    #[test]
    fn stale_scan_preserves_newer_metadata_and_customization() {
        let mut local = test_app().games[1].clone();
        let mut old = local.clone();
        local.title = "Renamed".into();
        local.info.overview = Some("Fresh".into());
        local.info.catalog_dlc = vec![("99".into(), "DLC".into())];
        local.cover_path = Some("custom".into());
        old.info.overview = None;
        old.info.dev = Some("Developer".into());
        old.cover_path = Some("old".into());
        assert!(crate::merge_steam_details(&mut local, old));
        assert_eq!(local.title, "Renamed");
        assert_eq!(local.info.overview.as_deref(), Some("Fresh"));
        assert_eq!(local.info.catalog_dlc.len(), 1);
        assert_eq!(local.info.dev.as_deref(), Some("Developer"));
        assert_eq!(local.cover_path.as_deref(), Some("custom"));
    }
}

#[cfg(test)]
pub(crate) fn available_for_audit(root:&Path,profile:&Path,app:&str,id:&str,url:&str,hashes:&mut Option<HashMap<String, PathBuf>>)->bool{
    let key=format!("steam-{app}");
    if let Some(p)=cache_path(&key,id,url){
        if let Some(name)=p.file_name(){
            if read_icon(&profile.join("ach-cache").join(&key).join(name)).and_then(|b|media::decode_bounded(&b).ok()).is_some(){return true}
        }
    }
    let Some((hash,_))=steam_asset(&key,url) else{return false};
    hashes.get_or_insert_with(||index(&root.join("appcache/achievementscache").join(app))).get(hash).and_then(|p|read_icon(p)).and_then(|b|media::decode_bounded(&b).ok()).is_some()
}

#[cfg(test)]
pub(crate) fn public_steam_icon(game:&str,url:&str)->bool{
    steam_asset(game,url).is_some()
}
