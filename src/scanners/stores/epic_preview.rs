//! Epic's Windows preview keeps an append-only versioned index separate from
//! the legacy .item files. Read only product and installation fields.
use super::{verified_epic_exe, Game, GameInfo, GameSource};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Header {
    version: u32,
    entries: usize,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    installation_id: String,
    #[serde(default)]
    complete: bool,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    removed: bool,
    artifact_id: Option<String>,
    namespace: Option<String>,
    item_id: Option<String>,
    platform: Option<String>,
    dir: Option<PathBuf>,
    launch_executable: Option<String>,
}
#[derive(Default)]
pub(crate) struct Index {
    pub games: Vec<Game>,
    pub incomplete: HashSet<String>,
}
pub(crate) fn load() -> Index {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return Index::default();
    };
    let path = PathBuf::from(local).join(r"com.epicgames.eglv2\installations.jsonl");
    load_at(
        &path,
        &crate::storage::data_dir().join("epic-connection/owned.json"),
    )
}
fn load_at(path: &Path, catalog: &Path) -> Index {
    if !path
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 16 * 1024 * 1024)
    {
        return Index::default();
    }
    let Ok(data) = fs::read_to_string(path) else {
        return Index::default();
    };
    let owned = fs::read_to_string(catalog).unwrap_or_default();
    parse(&data, &owned).unwrap_or_default()
}
fn parse(raw: &str, owned: &str) -> Option<Index> {
    let mut lines = raw
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|s| !s.trim().is_empty());
    let h: Header = serde_json::from_str(lines.next()?).ok()?;
    if h.version != 1 {
        return None;
    }
    let mut latest = HashMap::new();
    let mut count = 0;
    for line in lines {
        // Fail closed on a torn write. Never revive the previous ready state.
        let e: Entry = serde_json::from_str(line).ok()?;
        if e.installation_id.is_empty() {
            return None;
        }
        latest.insert(e.installation_id.clone(), e);
        count += 1;
    }
    if count < h.entries {
        return None;
    }
    let mut catalog: HashMap<_, _> = super::epic_owned_rows(owned, &HashSet::new())
        .into_iter()
        .filter_map(|g| Some((g.appid.clone()?, g)))
        .collect();
    let mut index = Index::default();
    let mut entries: Vec<_> = latest.into_iter().collect();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let mut seen = HashSet::new();
    for (_, e) in entries {
        if e.deleted || e.removed || e.platform.as_deref() != Some("Windows") {
            continue;
        }
        let Some(id) = e.artifact_id.filter(|s| part(s) && !s.starts_with("UE_")) else {
            continue;
        };
        if !e.complete {
            index.incomplete.insert(id);
            continue;
        }
        let (Some(dir), Some(exe)) = (e.dir, e.launch_executable) else {
            continue;
        };
        if !local_path(&dir)
            || !Path::new(&exe)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            continue;
        }
        let Some(path) = verified_epic_exe(&dir, Some(&exe)) else {
            continue;
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        let target = match (e.namespace, e.item_id) {
            (Some(ns), Some(item)) if part(&ns) && part(&item) => Some(format!("{ns}:{item}:{id}")),
            _ => None,
        };
        let mut game = catalog.remove(&id).unwrap_or_else(|| Game {
            id: format!("epic-{id}"),
            appid: Some(id.clone()),
            source: GameSource::Epic,
            title: dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            launch_args: None,
            installed: false,
            shelf_id: "pc".into(),
            install_dir: None,
            exe_path: None,
            size_bytes: 0,
            steam_minutes: 0,
            last_played: 0,
            cover_path: None,
            cover_url: None,
            hero_path: None,
            hero_url: None,
            info: GameInfo::default(),
        });
        game.installed = true;
        game.shelf_id = "pc".into();
        game.install_dir = Some(dir.to_string_lossy().into_owned());
        game.exe_path = Some(path);
        game.launch_args = target.or(game.launch_args);
        index.games.push(game);
    }
    for id in seen {
        index.incomplete.remove(&id);
    }
    Some(index)
}
fn local_path(dir: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(dir.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
        && dir.is_absolute()
}
fn part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versioned_index_uses_last_record_and_a_contained_executable() {
        let exe = std::env::current_exe().unwrap();
        let data = serde_json::json!({"installationId":"a","complete":true,"platform":"Windows","dir":exe.parent().unwrap(),"launchExecutable":exe.file_name().unwrap().to_string_lossy(),"artifactId":"product","namespace":"sandbox","itemId":"cat"});
        let header = r#"{"version":1,"entries":0}"#;
        let catalog =
            r#"{"rows":[{"title":"Test","id":"product","namespace":"sandbox","catalog":"cat"}]}"#;
        let good = format!("{header}\n{data}");
        let mut row = data.clone();
        row["complete"] = false.into();
        let incomplete = format!("{good}\n{row}");
        let i = parse(&incomplete, catalog).unwrap();
        assert!(i.games.is_empty() && i.incomplete.contains("product"));
        let i = parse(&format!("{incomplete}\n{data}"), catalog).unwrap();
        assert!(i.incomplete.is_empty());
        assert_eq!(i.games.len(), 1);
        assert!(i.games[0].installed && i.games[0].title == "Test");
        for bad in [
            "../other.exe",
            "missing.exe",
            "not-a-game.txt",
            "C:\\Windows\\System32\\cmd.exe",
        ] {
            row["complete"] = true.into();
            row["launchExecutable"] = bad.into();
            assert!(parse(&format!("{good}\n{row}"), catalog)
                .unwrap()
                .games
                .is_empty());
        }
        assert!(parse(&format!("{good}\n{{"), catalog).is_none());
        assert!(parse("{\"version\":2,\"entries\":0}", catalog).is_none());
        assert!(parse(
            &format!("{good}\n{{\"installationId\":\"a\",\"deleted\":true}}"),
            catalog
        )
        .unwrap()
        .games
        .is_empty());
    }
    #[test]
    #[ignore = "explicit handoff to Epic's library, never deletes files"]
    fn open_removal() {
        let root = PathBuf::from(std::env::var_os("GAMESHELF_EPIC_TEST_LOCAL").unwrap());
        let index = load_at(
            &root.join(r"com.epicgames.eglv2\installations.jsonl"),
            &root.join("GameshelfData/epic-connection/owned.json"),
        );
        let id = std::env::var("GAMESHELF_EPIC_TEST_GAME").unwrap();
        let g = index
            .games
            .iter()
            .find(|g| g.appid.as_ref() == Some(&id))
            .unwrap();
        use crate::providers::epic::{perform, ResultState, Work};
        assert_eq!(
            perform(Work::Remove, g, &crate::model::AppConfig::default()),
            ResultState::Manage
        );
    }
    #[test]
    #[ignore = "explicit read-only live product check"]
    fn check_product() {
        let root = PathBuf::from(std::env::var_os("GAMESHELF_EPIC_TEST_LOCAL").unwrap());
        let index = load_at(
            &root.join(r"com.epicgames.eglv2\installations.jsonl"),
            &root.join("GameshelfData/epic-connection/owned.json"),
        );
        let id = std::env::var("GAMESHELF_EPIC_TEST_GAME").unwrap();
        let count = index
            .games
            .iter()
            .filter(|g| g.appid.as_ref() == Some(&id) && g.installed)
            .count();
        println!(
            "verified product count {count}, incomplete {}",
            index.incomplete.contains(&id)
        );
        assert_eq!(
            count,
            std::env::var("GAMESHELF_EXPECT_COUNT")
                .unwrap()
                .parse::<usize>()
                .unwrap()
        );
        assert!(!index.incomplete.contains(&id));
    }
}
